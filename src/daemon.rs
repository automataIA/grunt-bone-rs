use std::borrow::Cow;
use std::io::Write;
use std::process::{Child, ChildStdin, Command as ProcessCommand, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use global_hotkey::hotkey::{Code, HotKey};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use rust_i18n::t;
use tao::event::{Event, StartCause};
use tao::event_loop::{ControlFlow, EventLoop};
use tracing::{error, info, warn};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use crate::audio::Recorder;
use crate::commands;
use crate::config::{self, Config, DictationMode};
use crate::cues::{self, Cue};
use crate::inject::{self, InjectMode};
use crate::stt::{Transcriber, Transcription};

/// How often the event loop polls the hotkey/menu channels.
const POLL_INTERVAL: Duration = Duration::from_millis(50);
/// How often the heartbeat looks for work to do when there is none.
const IDLE_TICK: Duration = Duration::from_millis(500);
/// A press shorter than this is a "tap": it locks hands-free dictation
/// instead of stopping (Wispr Flow-style lock).
const TAP_THRESHOLD: Duration = Duration::from_millis(400);
/// How often the live (partial) transcription refreshes while capturing
/// a Grunt.
const GRUNT_PARTIAL_EVERY: Duration = Duration::from_millis(1500);
/// Stop refreshing partials past this much audio: re-transcribing the
/// whole take gets linearly slower, and a note this long is edited at
/// the end anyway.
const GRUNT_LIVE_MAX_SECS: f32 = 60.0;
/// How often a dictation in progress is examined for a place to cut.
const COMMIT_EVERY: Duration = Duration::from_secs(2);
/// Streaming only starts once a take is this long: a short one is
/// transcribed in a single pass faster than it could be split.
const STREAMING_MIN_TAKE: Duration = Duration::from_secs(6);
/// The microphone stays open this long after a stop is requested, so the
/// words said while reaching for the key still make it into the take.
const STOP_HOLD: Duration = Duration::from_secs(1);

/// Messages handled by the STT worker thread.
enum WorkerMsg {
    Transcribe(Vec<f32>),
    /// A finished slice of a dictation still being recorded: transcribed
    /// now and kept as the prefix of the next `Transcribe`.
    Commit(Vec<f32>),
    /// The dictation those commits belonged to was cancelled.
    DiscardCommits,
    PasteLast,
    /// Live re-transcription of the audio captured so far; the text goes
    /// to the capture window as a `partial` line.
    GruntPartial(Vec<f32>),
    /// Full take of a Grunt; the text goes to that window's own stdin as
    /// a `final` line (moved out of the shared pipe so a new capture
    /// can start without stealing it).
    GruntFinal(Vec<f32>, ChildStdin),
}

/// Shared handle to the current capture window's stdin.
type GruntPipe = Arc<Mutex<Option<ChildStdin>>>;

fn grunt_send(pipe: &GruntPipe, msg: &str) {
    if let Some(stdin) = pipe.lock().unwrap().as_mut() {
        let _ = writeln!(stdin, "{msg}");
        let _ = stdin.flush();
    }
}

/// One-line-safe encoding for transcript text on the stdin protocol.
fn escape_line(text: &str) -> String {
    text.replace('\\', "\\\\").replace('\n', "\\n")
}

/// Apply the explicit 9 dB preset immediately before STT. If preprocessing
/// fails, keep the application usable by transcribing the untouched capture.
fn transcribe_microphone_audio(
    transcriber: &mut Transcriber,
    samples: &[f32],
    reduce_stationary_noise: bool,
) -> Result<Transcription> {
    transcriber.transcribe(prepare_microphone_audio(samples, reduce_stationary_noise).as_ref())
}

fn prepare_microphone_audio(samples: &[f32], reduce_stationary_noise: bool) -> Cow<'_, [f32]> {
    match crate::noise_reduction::prepare_for_stt(samples, reduce_stationary_noise) {
        Ok(prepared) => prepared,
        Err(error) => {
            warn!(
                error = %error,
                "stationary-noise reduction failed; transcribing original audio"
            );
            Cow::Borrowed(samples)
        }
    }
}

fn spawn_settings() {
    match std::env::current_exe().map(|exe| ProcessCommand::new(exe).arg("ui").spawn()) {
        Ok(Ok(_)) => info!("settings window launched"),
        Ok(Err(e)) => error!("cannot launch settings: {e}"),
        Err(e) => error!("cannot resolve current executable: {e}"),
    }
}

/// Launch a `ui --<flag>` list window (grunts / history).
fn spawn_list(flag: &'static str) {
    match std::env::current_exe().map(|exe| ProcessCommand::new(exe).args(["ui", flag]).spawn()) {
        Ok(Ok(_)) => info!("{flag} list window launched"),
        Ok(Err(e)) => error!("cannot launch {flag} list: {e}"),
        Err(e) => error!("cannot resolve current executable: {e}"),
    }
}

/// Spawn the Grunt capture window (`<exe> ui --grunt`), handing its
/// stdin to `pipe`.
fn spawn_grunt_capture(pipe: &GruntPipe) -> Option<Child> {
    let exe = std::env::current_exe().ok()?;
    match ProcessCommand::new(exe)
        .args(["ui", "--grunt"])
        .env("RUST_LOG", "grunt_bone_rs=info")
        .stdin(Stdio::piped())
        .spawn()
    {
        Ok(mut child) => {
            *pipe.lock().unwrap() = child.stdin.take();
            info!("grunt capture window started");
            Some(child)
        }
        Err(e) => {
            warn!("cannot start grunt capture window: {e}");
            None
        }
    }
}

pub fn run(config: Config, first_run: bool, acceleration: crate::stt::Acceleration) -> Result<()> {
    // Live-toggleable options (tray menu flips them without a restart).
    let voice_commands = Arc::new(AtomicBool::new(config.voice_commands));
    let clipboard_only = Arc::new(AtomicBool::new(config.clipboard_only));
    let audio_cues = Arc::new(AtomicBool::new(config.audio_cues));
    let stationary_noise_reduction = Arc::new(AtomicBool::new(config.stationary_noise_reduction));
    let auto_stop_ms = Arc::new(AtomicU32::new(config.auto_stop_silence_ms));
    let streaming_commit = Arc::new(AtomicBool::new(config.streaming_commit));
    let input_device = Arc::new(Mutex::new(config.input_device.clone()));
    // Personal dictionary, shared with the worker and hot-reloaded.
    let dictionary = Arc::new(Mutex::new(config.dictionary.clone()));
    // Transcript cleanup passes, likewise shared and hot-reloaded.
    let cleanup_options = Arc::new(Mutex::new(config.cleanup_options()));
    let detected_inject = inject::detect_mode();
    inject::set_terminal_apps(config.terminal_apps.clone());

    // On the very first run open the settings window so the user sees
    // the shortcuts and options without hunting for the tray icon.
    if first_run {
        spawn_settings();
    }

    // Set while a transcription is in flight; drives the tray badge.
    let processing = Arc::new(AtomicBool::new(false));

    // Stdin of the current Grunt capture window (shared with the worker,
    // which streams partial transcripts into it).
    let grunt_pipe: GruntPipe = Arc::new(Mutex::new(None));

    // STT + injection worker: keeps the heavy model off the UI thread.
    let (worker_tx, worker_rx) = mpsc::channel::<WorkerMsg>();
    let worker_voice = Arc::clone(&voice_commands);
    let worker_clip = Arc::clone(&clipboard_only);
    let worker_processing = Arc::clone(&processing);
    let worker_grunt_pipe = Arc::clone(&grunt_pipe);
    let worker_dict = Arc::clone(&dictionary);
    let worker_cleanup = Arc::clone(&cleanup_options);
    let worker_noise_reduction = Arc::clone(&stationary_noise_reduction);
    std::thread::spawn(move || {
        let mut transcriber = match Transcriber::load_best(acceleration) {
            Ok(t) => t,
            Err(e) => {
                error!("cannot load model: {e:#}");
                return;
            }
        };
        info!("transcriber ready");
        let mut last_transcript = String::new();
        // Transcript of the slices already committed by the dictation
        // currently being recorded; empty outside streaming mode.
        let mut committed = String::new();
        // Everything a fresh transcript goes through before it is used:
        // disfluency cleanup on the raw ASR text, then the personal
        // dictionary (whose replacements must survive the cleanup).
        let polish = |text: &str| {
            let cleaned = crate::cleanup::apply(text, *worker_cleanup.lock().unwrap());
            commands::apply_dictionary(&cleaned, &worker_dict.lock().unwrap())
        };
        let inject_mode = |clip: &AtomicBool| {
            if clip.load(Ordering::Relaxed) {
                InjectMode::ClipboardOnly
            } else {
                detected_inject
            }
        };
        while let Ok(msg) = worker_rx.recv() {
            // Drain whatever queued up while we were transcribing, so
            // stale Grunt partials collapse into the newest one (and are
            // dropped entirely once the final take is in the queue).
            let mut batch = vec![msg];
            while let Ok(next) = worker_rx.try_recv() {
                batch.push(next);
            }
            let last_partial = batch
                .iter()
                .rposition(|m| matches!(m, WorkerMsg::GruntPartial(_)));
            let has_final = batch.iter().any(|m| matches!(m, WorkerMsg::GruntFinal(..)));
            for (i, msg) in batch.into_iter().enumerate() {
                match msg {
                    WorkerMsg::GruntPartial(samples) => {
                        if has_final || Some(i) != last_partial {
                            continue; // superseded
                        }
                        match transcribe_microphone_audio(
                            &mut transcriber,
                            &samples,
                            worker_noise_reduction.load(Ordering::Relaxed),
                        ) {
                            Ok(result) => grunt_send(
                                &worker_grunt_pipe,
                                &format!("partial {}", escape_line(&polish(&result.text))),
                            ),
                            Err(e) => error!("partial transcription failed: {e:#}"),
                        }
                    }
                    WorkerMsg::GruntFinal(samples, mut stdin) => {
                        match transcribe_microphone_audio(
                            &mut transcriber,
                            &samples,
                            worker_noise_reduction.load(Ordering::Relaxed),
                        ) {
                            Ok(result) => {
                                info!(
                                    rtf = format!("{:.3}", result.rtf()),
                                    text = result.text,
                                    "grunt transcribed"
                                );
                                let _ =
                                    writeln!(stdin, "final {}", escape_line(&polish(&result.text)));
                                let _ = stdin.flush();
                            }
                            Err(e) => {
                                error!("grunt transcription failed: {e:#}");
                                let _ = writeln!(stdin, "quit");
                            }
                        }
                        worker_processing.store(false, Ordering::Relaxed);
                        // stdin drops here; the capture window ignores
                        // EOF once it has the final text.
                    }
                    WorkerMsg::Commit(samples) => {
                        match transcribe_microphone_audio(
                            &mut transcriber,
                            &samples,
                            worker_noise_reduction.load(Ordering::Relaxed),
                        ) {
                            Ok(result) => {
                                info!(text = result.text, "committed while recording");
                                committed = crate::streaming::join(&committed, &result.text);
                            }
                            // The audio is gone either way; the take just
                            // falls back to being transcribed in one pass.
                            Err(e) => error!("commit transcription failed: {e:#}"),
                        }
                    }
                    WorkerMsg::DiscardCommits => committed.clear(),
                    WorkerMsg::Transcribe(samples) => {
                        // The tail can be shorter than one inference is
                        // worth (or empty) when everything was already
                        // committed; the take is then the prefix alone.
                        let tail = if samples.len() > audio_min_samples() {
                            match transcribe_microphone_audio(
                                &mut transcriber,
                                &samples,
                                worker_noise_reduction.load(Ordering::Relaxed),
                            ) {
                                Ok(result) => {
                                    info!(
                                        rtf = format!("{:.3}", result.rtf()),
                                        text = result.text,
                                        "transcribed"
                                    );
                                    result.text
                                }
                                Err(e) => {
                                    error!("transcription failed: {e:#}");
                                    String::new()
                                }
                            }
                        } else {
                            String::new()
                        };
                        let whole = crate::streaming::join(&committed, &tail);
                        committed.clear();
                        if !whole.is_empty() {
                            let fixed = polish(&whole);
                            let (text, action) = if worker_voice.load(Ordering::Relaxed) {
                                commands::extract(&fixed)
                            } else {
                                (fixed, commands::PostAction::None)
                            };
                            if action == commands::PostAction::Discard {
                                info!("voice command: dictation discarded");
                            } else {
                                if !text.is_empty() {
                                    last_transcript = text.clone();
                                    // Best-effort dictation history.
                                    if let Err(e) = crate::history::add(&text) {
                                        warn!("cannot save history: {e:#}");
                                    }
                                }
                                if let Err(e) = inject::inject(&text, inject_mode(&worker_clip)) {
                                    error!("text injection failed: {e:#}");
                                } else if action == commands::PostAction::PressEnter
                                    && let Err(e) = inject::press_enter()
                                {
                                    error!("press enter failed: {e:#}");
                                }
                            }
                        }
                        worker_processing.store(false, Ordering::Relaxed);
                    }
                    WorkerMsg::PasteLast => {
                        if last_transcript.is_empty() {
                            info!("no transcript to re-paste yet");
                        } else if let Err(e) =
                            inject::inject(&last_transcript, inject_mode(&worker_clip))
                        {
                            error!("re-paste failed: {e:#}");
                        }
                    }
                }
            }
        }
    });

    // Note: on first run under WSLg/fresh GTK sessions this can take
    // several seconds (at-spi/dbus timeouts inside gtk_init).
    let event_loop: EventLoop<()> = EventLoop::new();

    // Register the global hotkeys (keep the manager alive for the whole run).
    let mut hotkey: HotKey = config
        .hotkey
        .parse()
        .with_context(|| format!("invalid hotkey \"{}\"", config.hotkey))?;
    let mut paste_hotkey: Option<HotKey> = match config.hotkey_paste_last.parse() {
        Ok(hk) => Some(hk),
        Err(e) => {
            warn!(
                "invalid hotkey_paste_last \"{}\": {e}",
                config.hotkey_paste_last
            );
            None
        }
    };
    let mut grunt_hotkey: Option<HotKey> = match config.hotkey_grunt.parse() {
        Ok(hk) => Some(hk),
        Err(e) => {
            warn!("invalid hotkey_grunt \"{}\": {e}", config.hotkey_grunt);
            None
        }
    };
    let esc_hotkey = HotKey::new(None, Code::Escape);
    let hotkey_manager = GlobalHotKeyManager::new().context("cannot create hotkey manager")?;
    if let Err(e) = hotkey_manager.register(hotkey) {
        warn!(
            "cannot register hotkey \"{}\": {e} (ignoring for Wayland IPC)",
            config.hotkey
        );
    }
    if let Some(hk) = paste_hotkey
        && let Err(e) = hotkey_manager.register(hk)
    {
        warn!("cannot register paste-last hotkey: {e}");
    }
    if let Some(hk) = grunt_hotkey
        && let Err(e) = hotkey_manager.register(hk)
    {
        warn!("cannot register grunt hotkey: {e}");
    }
    info!(hotkey = config.hotkey, mode = ?config.mode, inject = ?detected_inject, "daemon ready");

    // Tray menu (the tray icon itself is created once the loop starts,
    // as required on Linux/macOS). Option toggles apply immediately and
    // are persisted to the config file.
    let pause_item = CheckMenuItem::new(t!("tray.pause"), true, false, None);
    let paste_item = MenuItem::new(t!("tray.paste_last"), true, None);
    let history_item = MenuItem::new(t!("tray.history"), true, None);
    let grunts_item = MenuItem::new(t!("tray.grunts"), true, None);
    let voice_item =
        CheckMenuItem::new(t!("tray.voice_commands"), true, config.voice_commands, None);
    let toggle_item = CheckMenuItem::new(
        t!("tray.toggle_mode"),
        true,
        config.mode == DictationMode::Toggle,
        None,
    );
    let clip_item =
        CheckMenuItem::new(t!("tray.clipboard_only"), true, config.clipboard_only, None);
    let settings_item = MenuItem::new(t!("tray.settings"), true, None);
    let quit_item = MenuItem::new(t!("tray.quit"), true, None);
    let menu = Menu::new();
    menu.append_items(&[
        &pause_item,
        &paste_item,
        &history_item,
        &grunts_item,
        &PredefinedMenuItem::separator(),
        &voice_item,
        &toggle_item,
        &clip_item,
        &PredefinedMenuItem::separator(),
        &settings_item,
        &PredefinedMenuItem::separator(),
        &quit_item,
    ])?;

    // Hot-reload: when the settings window rewrites the config file the
    // daemon re-registers hotkeys and updates the toggles on the fly.
    let config_path = config::config_path().ok();
    let file_mtime =
        |p: &std::path::Path| std::fs::metadata(p).ok().and_then(|m| m.modified().ok());
    let mut config_mtime = config_path.as_deref().and_then(file_mtime);
    let mut reload_check = Instant::now();
    let mut cfg = config.clone();

    let mut tray: Option<TrayIcon> = None;
    let mut icon_state = IconState::Idle;
    let mut mode = config.mode;
    let mut dictation = Dictation {
        recorder: None,
        started: Instant::now(),
        hands_free: false,
        processing: Arc::clone(&processing),
        cues: Arc::clone(&audio_cues),
        input_device: Arc::clone(&input_device),
        auto_stop_ms: Arc::clone(&auto_stop_ms),
        silence: SilenceWatch::new(0, Instant::now()),
        streaming: Arc::clone(&streaming_commit),
        committed: 0,
        last_commit_check: Instant::now(),
        stop_at: None,
    };
    let mut grunt = GruntCapture {
        recorder: None,
        started: Instant::now(),
        hands_free: false,
        last_partial: Instant::now(),
        pipe: Arc::clone(&grunt_pipe),
        child: None,
        processing: Arc::clone(&processing),
        cues: Arc::clone(&audio_cues),
        input_device: Arc::clone(&input_device),
        auto_stop_ms: Arc::clone(&auto_stop_ms),
        silence: SilenceWatch::new(0, Instant::now()),
    };

    let (ipc_tx, ipc_rx) = std::sync::mpsc::channel();
    #[cfg(unix)]
    {
        let proxy = event_loop.create_proxy();
        let waker = Box::new(move || {
            let _ = proxy.send_event(());
        });
        if let Err(e) = crate::ipc::start_listener(ipc_tx, waker) {
            warn!("failed to start ipc listener: {e}");
        }
    }

    // The loop below does not run on its own: measured on cosmic-comp, tao's
    // `ControlFlow::WaitUntil` never fires without an incoming event, so
    // everything the body defers — the stop hold, auto-stop on silence,
    // streaming commits, clearing the tray badge when the worker is done —
    // would wait for the next keystroke instead. Wake it from here while
    // there is something in flight.
    let ticking = Arc::new(AtomicBool::new(false));
    {
        let proxy = event_loop.create_proxy();
        let ticking = Arc::clone(&ticking);
        std::thread::spawn(move || {
            loop {
                let active = ticking.load(Ordering::Relaxed);
                std::thread::sleep(if active { POLL_INTERVAL } else { IDLE_TICK });
                if active && proxy.send_event(()).is_err() {
                    break; // the event loop is gone: so is the daemon
                }
            }
        });
    }

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::WaitUntil(Instant::now() + POLL_INTERVAL);

        if let Event::NewEvents(StartCause::Init) = event {
            match TrayIconBuilder::new()
                .with_menu(Box::new(menu.clone()))
                .with_tooltip("grunt-bone dictation")
                .with_icon(tray_icon_image(IconState::Idle))
                .build()
            {
                Ok(t) => tray = Some(t),
                Err(e) => error!("cannot create tray icon: {e}"),
            }
        }

        let ui = UiCtx {
            hotkeys: &hotkey_manager,
            esc: esc_hotkey,
        };

        // Stream the mic level to the capture window and refresh the
        // live transcription while a Grunt is being recorded.
        if let Some(r) = &grunt.recorder {
            grunt_send(&grunt.pipe, &format!("level {:.3}", r.level()));
            if grunt.last_partial.elapsed() >= GRUNT_PARTIAL_EVERY {
                grunt.last_partial = Instant::now();
                match r.snapshot() {
                    Ok(samples)
                        if samples.len() > audio_min_samples()
                            && (samples.len() as f32 / crate::stt::SAMPLE_RATE as f32)
                                < GRUNT_LIVE_MAX_SECS =>
                    {
                        let _ = worker_tx.send(WorkerMsg::GruntPartial(samples));
                    }
                    Ok(_) => {}
                    Err(e) => warn!("audio snapshot failed: {e:#}"),
                }
            }
        }

        // Transcribe what is already finished of a long dictation, so the
        // stop only has to wait for the tail.
        dictation.commit_ready_audio(Instant::now(), &worker_tx);

        // Close a take whose stop hold has run out.
        dictation.finish_pending(Instant::now(), &ui, &worker_tx);

        // Auto-stop: close a hands-free take once it ends in silence.
        // A held key still decides for itself, so only hands-free and
        // toggle takes (every Wayland trigger is one) are watched.
        let now = Instant::now();
        if let Some(level) = dictation.recorder.as_ref().map(Recorder::level)
            && (dictation.hands_free || mode == DictationMode::Toggle)
            && dictation.silence.poll(level, now)
        {
            info!("auto-stop: dictation ended on silence");
            dictation.finish(&ui, &worker_tx);
        }
        if let Some(level) = grunt.recorder.as_ref().map(Recorder::level)
            && (grunt.hands_free || mode == DictationMode::Toggle)
            && grunt.silence.poll(level, now)
        {
            info!("auto-stop: grunt ended on silence");
            grunt.finish(&ui, &worker_tx);
        }

        // Hot-reload the config when the file changes (settings Save).
        // Skipped while recording so an in-flight take keeps its keys.
        if reload_check.elapsed() >= Duration::from_secs(1) {
            reload_check = Instant::now();
            if let Some(path) = config_path.as_deref()
                && !dictation.recording()
                && !grunt.recording()
            {
                let mtime = file_mtime(path);
                if mtime != config_mtime {
                    config_mtime = mtime;
                    match config::load() {
                        Ok(new) => {
                            if new.hotkey != cfg.hotkey {
                                match new.hotkey.parse::<HotKey>() {
                                    Ok(hk) => {
                                        let _ = hotkey_manager.unregister(hotkey);
                                        if let Err(e) = hotkey_manager.register(hk) {
                                            error!(
                                                "cannot register hotkey \"{}\": {e}",
                                                new.hotkey
                                            );
                                        }
                                        hotkey = hk;
                                    }
                                    Err(e) => warn!("invalid hotkey \"{}\": {e}", new.hotkey),
                                }
                            }
                            if new.hotkey_paste_last != cfg.hotkey_paste_last {
                                if let Some(old) = paste_hotkey.take() {
                                    let _ = hotkey_manager.unregister(old);
                                }
                                paste_hotkey = match new.hotkey_paste_last.parse::<HotKey>() {
                                    Ok(hk) => hotkey_manager
                                        .register(hk)
                                        .map_err(|e| warn!("cannot register paste-last: {e}"))
                                        .ok()
                                        .map(|_| hk),
                                    Err(e) => {
                                        warn!(
                                            "invalid hotkey_paste_last \"{}\": {e}",
                                            new.hotkey_paste_last
                                        );
                                        None
                                    }
                                };
                            }
                            if new.hotkey_grunt != cfg.hotkey_grunt {
                                if let Some(old) = grunt_hotkey.take() {
                                    let _ = hotkey_manager.unregister(old);
                                }
                                grunt_hotkey = match new.hotkey_grunt.parse::<HotKey>() {
                                    Ok(hk) => hotkey_manager
                                        .register(hk)
                                        .map_err(|e| warn!("cannot register grunt hotkey: {e}"))
                                        .ok()
                                        .map(|_| hk),
                                    Err(e) => {
                                        warn!("invalid hotkey_grunt \"{}\": {e}", new.hotkey_grunt);
                                        None
                                    }
                                };
                            }
                            mode = new.mode;
                            toggle_item.set_checked(mode == DictationMode::Toggle);
                            voice_commands.store(new.voice_commands, Ordering::Relaxed);
                            voice_item.set_checked(new.voice_commands);
                            clipboard_only.store(new.clipboard_only, Ordering::Relaxed);
                            clip_item.set_checked(new.clipboard_only);
                            audio_cues.store(new.audio_cues, Ordering::Relaxed);
                            stationary_noise_reduction
                                .store(new.stationary_noise_reduction, Ordering::Relaxed);
                            auto_stop_ms.store(new.auto_stop_silence_ms, Ordering::Relaxed);
                            streaming_commit.store(new.streaming_commit, Ordering::Relaxed);
                            *input_device.lock().unwrap() = new.input_device.clone();
                            *dictionary.lock().unwrap() = new.dictionary.clone();
                            *cleanup_options.lock().unwrap() = new.cleanup_options();
                            info!(
                                hotkey = new.hotkey,
                                grunt = new.hotkey_grunt,
                                "config reloaded"
                            );
                            cfg = new;
                        }
                        Err(e) => warn!("config reload failed: {e:#}"),
                    }
                }
            }
        }

        // The tray icon is the only status display: red badge while
        // recording, amber badge while transcribing.
        let wanted = if dictation.recording() || grunt.recording() {
            IconState::Recording
        } else if processing.load(Ordering::Relaxed) {
            IconState::Processing
        } else {
            IconState::Idle
        };
        if wanted != icon_state {
            icon_state = wanted;
            if let Some(t) = &tray {
                let _ = t.set_icon(Some(tray_icon_image(wanted)));
                let _ = t.set_tooltip(Some(match wanted {
                    IconState::Idle => "grunt-bone dictation",
                    IconState::Recording => "grunt-bone — recording…",
                    IconState::Processing => "grunt-bone — transcribing…",
                }));
            }
        }

        while let Ok(cmd) = ipc_rx.try_recv() {
            match cmd {
                #[cfg(unix)]
                crate::ipc::IpcCommand::Dictation => {
                    tracing::info!("IPC trigger: dictation");
                    if !dictation.recording() {
                        dictation.start(&ui);
                        // No key is held: a desktop shortcut delivers the
                        // press only, so the take is hands-free by nature.
                        dictation.hands_free = dictation.recording();
                    } else {
                        dictation.finish(&ui, &worker_tx);
                    }
                }
                #[cfg(unix)]
                crate::ipc::IpcCommand::PasteLast => {
                    tracing::info!("IPC trigger: paste_last");
                    let _ = worker_tx.send(WorkerMsg::PasteLast);
                }
                #[cfg(unix)]
                crate::ipc::IpcCommand::Grunt => {
                    tracing::info!("IPC trigger: grunt");
                    if !grunt.recording() {
                        grunt.start(&ui);
                        grunt.hands_free = grunt.recording();
                    } else {
                        grunt.finish(&ui, &worker_tx);
                    }
                }
                #[cfg(not(unix))]
                _ => {}
            }
        }

        while let Ok(hk_event) = GlobalHotKeyEvent::receiver().try_recv() {
            if pause_item.is_checked() {
                continue;
            }

            // Escape cancels an in-flight recording without pasting.
            if hk_event.id == esc_hotkey.id() {
                if hk_event.state == HotKeyState::Pressed {
                    if dictation.recording() {
                        dictation.cancel(&ui, &worker_tx);
                        info!("dictation cancelled");
                    } else if grunt.recording() {
                        grunt.cancel(&ui);
                        info!("grunt cancelled");
                    }
                }
                continue;
            }

            // Grunt hotkey: same hold/tap-lock semantics as dictation,
            // but the transcript goes to the capture window, not the
            // focused app. The two recordings are mutually exclusive.
            if grunt_hotkey.is_some_and(|hk| hk_event.id == hk.id()) {
                if dictation.recording() {
                    continue;
                }
                match hk_event.state {
                    HotKeyState::Pressed => {
                        if !grunt.recording() {
                            grunt.start(&ui);
                        } else if grunt.hands_free {
                            grunt.finish(&ui, &worker_tx);
                        }
                        // else: key auto-repeat while holding — ignore.
                    }
                    HotKeyState::Released => {
                        if grunt.recording() && !grunt.hands_free {
                            if grunt.started.elapsed() < TAP_THRESHOLD {
                                grunt.hands_free = true;
                                info!("grunt hands-free lock");
                            } else {
                                grunt.finish(&ui, &worker_tx);
                            }
                        }
                    }
                }
                continue;
            }

            if paste_hotkey.is_some_and(|hk| hk_event.id == hk.id()) {
                if hk_event.state == HotKeyState::Pressed {
                    let _ = worker_tx.send(WorkerMsg::PasteLast);
                }
                continue;
            }

            if hk_event.id != hotkey.id() || grunt.recording() {
                continue;
            }

            match (mode, hk_event.state) {
                (DictationMode::PushToTalk, HotKeyState::Pressed) => {
                    if !dictation.recording() {
                        dictation.start(&ui);
                    } else if dictation.hands_free {
                        dictation.finish(&ui, &worker_tx);
                    }
                    // else: key auto-repeat while holding — ignore.
                }
                (DictationMode::PushToTalk, HotKeyState::Released) => {
                    if dictation.recording() && !dictation.hands_free {
                        if dictation.started.elapsed() < TAP_THRESHOLD {
                            // Quick tap: lock into hands-free dictation.
                            dictation.hands_free = true;
                            info!("hands-free lock");
                        } else {
                            dictation.finish(&ui, &worker_tx);
                        }
                    }
                }
                (DictationMode::Toggle, HotKeyState::Pressed) => {
                    if dictation.recording() {
                        dictation.finish(&ui, &worker_tx);
                    } else {
                        dictation.start(&ui);
                    }
                }
                (DictationMode::Toggle, HotKeyState::Released) => {}
            }
        }

        while let Ok(menu_event) = MenuEvent::receiver().try_recv() {
            if menu_event.id == quit_item.id() {
                grunt_send(&grunt.pipe, "quit");
                *control_flow = ControlFlow::Exit;
            } else if menu_event.id == settings_item.id() {
                spawn_settings();
            } else if menu_event.id == grunts_item.id() {
                spawn_list("--grunts");
            } else if menu_event.id == history_item.id() {
                spawn_list("--history");
            } else if menu_event.id == pause_item.id() {
                // Drop an in-flight recording when pausing.
                if pause_item.is_checked() {
                    if dictation.recording() {
                        dictation.cancel(&ui, &worker_tx);
                    }
                    if grunt.recording() {
                        grunt.cancel(&ui);
                    }
                }
                info!(paused = pause_item.is_checked(), "pause toggled");
            } else if menu_event.id == paste_item.id() {
                let _ = worker_tx.send(WorkerMsg::PasteLast);
            } else if menu_event.id == voice_item.id() {
                let on = voice_item.is_checked();
                voice_commands.store(on, Ordering::Relaxed);
                persist(|c| c.voice_commands = on);
                info!(voice_commands = on, "voice commands toggled");
            } else if menu_event.id == toggle_item.id() {
                mode = if toggle_item.is_checked() {
                    DictationMode::Toggle
                } else {
                    DictationMode::PushToTalk
                };
                persist(move |c| c.mode = mode);
                info!(?mode, "dictation mode toggled");
            } else if menu_event.id == clip_item.id() {
                let on = clip_item.is_checked();
                clipboard_only.store(on, Ordering::Relaxed);
                persist(|c| c.clipboard_only = on);
                info!(clipboard_only = on, "clipboard-only toggled");
            }
        }

        // Keep the heartbeat running only while the body still has deferred
        // work: a capture in progress, a stop waiting out its hold, or a
        // transcription whose end has to clear the tray badge.
        ticking.store(
            dictation.recording() || grunt.recording() || processing.load(Ordering::Relaxed),
            Ordering::Relaxed,
        );
    });
}

/// Persist a tray-menu toggle to the config file (best effort).
fn persist(apply: impl FnOnce(&mut Config)) {
    if let Err(e) = config::update(apply) {
        warn!("cannot save config: {e:#}");
    }
}

#[cfg(test)]
mod tests {
    use super::{AUTO_STOP_MIN_MS, SilenceWatch, prepare_microphone_audio};
    use std::borrow::Cow;
    use std::time::{Duration, Instant};

    #[test]
    fn noise_reduction_failure_falls_back_to_original_audio() {
        let samples = [0.1, f32::NAN, -0.1];
        let prepared = prepare_microphone_audio(&samples, true);
        assert!(matches!(prepared, Cow::Borrowed(_)));
        assert_eq!(prepared.as_ptr(), samples.as_ptr());
    }

    #[test]
    fn auto_stop_is_off_by_default_and_below_the_floor() {
        let now = Instant::now();
        for configured in [0, AUTO_STOP_MIN_MS - 1] {
            let mut watch = SilenceWatch::new(configured, now);
            assert!(!watch.poll(0.5, now));
            assert!(!watch.poll(0.0, now + Duration::from_secs(60)));
        }
    }

    #[test]
    fn auto_stop_fires_only_after_speech_then_silence() {
        let now = Instant::now();
        let mut watch = SilenceWatch::new(1500, now);
        // Silence from the start (muted mic) never closes the take.
        assert!(!watch.poll(0.0, now + Duration::from_secs(10)));
        // Speech arms it, and only the configured tail closes it.
        assert!(!watch.poll(0.4, now + Duration::from_secs(11)));
        assert!(!watch.poll(0.0, now + Duration::from_millis(12_400)));
        assert!(watch.poll(0.0, now + Duration::from_millis(12_500)));
    }

    #[test]
    fn a_pause_inside_speech_restarts_the_tail() {
        let now = Instant::now();
        let mut watch = SilenceWatch::new(1000, now);
        assert!(!watch.poll(0.4, now));
        assert!(!watch.poll(0.0, now + Duration::from_millis(900)));
        assert!(!watch.poll(0.4, now + Duration::from_millis(950)));
        assert!(!watch.poll(0.0, now + Duration::from_millis(1900)));
        assert!(watch.poll(0.0, now + Duration::from_millis(1950)));
    }

    #[test]
    fn quiet_room_noise_under_a_loud_take_counts_as_silence() {
        let now = Instant::now();
        let mut watch = SilenceWatch::new(1000, now);
        assert!(!watch.poll(0.5, now)); // speech peak
        // 2% of the peak is noise, not voice, even though it is audible.
        assert!(watch.poll(0.01, now + Duration::from_secs(2)));
    }

    #[test]
    fn a_take_quieter_than_the_floor_never_auto_stops() {
        let now = Instant::now();
        let mut watch = SilenceWatch::new(1000, now);
        // Nothing here clears VOICE_FLOOR, so the watchdog stays disarmed
        // rather than cutting a take on a barely-audible input: the cost
        // of the absolute floor is a missed auto-stop, never a lost take.
        assert!(!watch.poll(0.008, now));
        assert!(!watch.poll(0.001, now + Duration::from_secs(5)));
    }
}

/// UI handles a dictation state change needs to touch.
struct UiCtx<'a> {
    hotkeys: &'a GlobalHotKeyManager,
    esc: HotKey,
}

/// In-flight dictation state.
struct Dictation {
    recorder: Option<Recorder>,
    started: Instant,
    hands_free: bool,
    /// Shared with the worker: true while a transcription is in flight.
    processing: Arc<AtomicBool>,
    /// Play audible start/stop/cancel cues (live-toggleable).
    cues: Arc<AtomicBool>,
    /// Exact configured CPAL device name; empty means system default.
    input_device: Arc<Mutex<String>>,
    /// Silence tail that ends a hands-free take (live-reloaded, 0 = off).
    auto_stop_ms: Arc<AtomicU32>,
    silence: SilenceWatch,
    /// Transcribe finished slices while still recording (live-reloaded).
    streaming: Arc<AtomicBool>,
    /// How much of the take the worker already has, in 16 kHz samples.
    committed: usize,
    /// When the recording was last examined for a place to cut.
    last_commit_check: Instant,
    /// When a requested stop actually closes the take, [`STOP_HOLD`] later.
    stop_at: Option<Instant>,
}

impl Dictation {
    fn recording(&self) -> bool {
        self.recorder.is_some()
    }

    fn cue(&self, cue: Cue) {
        if self.cues.load(Ordering::Relaxed) {
            cues::play(cue);
        }
    }

    fn start(&mut self, ui: &UiCtx) {
        let input_device = self.input_device.lock().unwrap().clone();
        match Recorder::start(&input_device) {
            Ok(r) => {
                self.recorder = Some(r);
                self.started = Instant::now();
                self.hands_free = false;
                self.silence =
                    SilenceWatch::new(self.auto_stop_ms.load(Ordering::Relaxed), self.started);
                self.committed = 0;
                self.last_commit_check = self.started;
                self.stop_at = None;
                self.cue(Cue::Start);
                // Escape is only grabbed while dictating.
                if let Err(e) = ui.hotkeys.register(ui.esc) {
                    warn!("cannot register Escape for cancel: {e}");
                }
            }
            Err(e) => error!("cannot start recording: {e:#}"),
        }
    }

    /// Ask for the take to end. The microphone stays open for [`STOP_HOLD`]
    /// first: the words spoken while reaching for the key are part of the
    /// dictation, and reaching for it takes about that long.
    fn finish(&mut self, _ui: &UiCtx, _worker_tx: &mpsc::Sender<WorkerMsg>) {
        if self.recorder.is_some() && self.stop_at.is_none() {
            self.stop_at = Some(Instant::now() + STOP_HOLD);
        }
    }

    /// Close the take once the hold has elapsed. Called from the poll loop.
    fn finish_pending(&mut self, now: Instant, ui: &UiCtx, worker_tx: &mpsc::Sender<WorkerMsg>) {
        if self.stop_at.is_some_and(|at| now >= at) {
            self.stop_now(ui, worker_tx);
        }
    }

    fn stop_now(&mut self, ui: &UiCtx, worker_tx: &mpsc::Sender<WorkerMsg>) {
        self.stop_at = None;
        let Some(r) = self.recorder.take() else {
            return;
        };
        let _ = ui.hotkeys.unregister(ui.esc);
        self.cue(Cue::Stop);
        match r.stop() {
            Ok(samples) if samples.len() > audio_min_samples() => {
                // Only what has not been committed yet is left to do.
                let tail = samples.get(self.committed..).unwrap_or(&[]).to_vec();
                self.committed = 0;
                self.processing.store(true, Ordering::Relaxed);
                let _ = worker_tx.send(WorkerMsg::Transcribe(tail));
            }
            Ok(_) => {
                info!("recording too short, ignored");
                self.discard_commits(worker_tx);
            }
            Err(e) => {
                error!("cannot finish recording: {e:#}");
                self.discard_commits(worker_tx);
            }
        }
    }

    fn cancel(&mut self, ui: &UiCtx, worker_tx: &mpsc::Sender<WorkerMsg>) {
        self.stop_at = None;
        self.recorder = None; // drop the stream, discard audio
        let _ = ui.hotkeys.unregister(ui.esc);
        self.discard_commits(worker_tx);
        self.cue(Cue::Cancel);
    }

    /// Throw away the text of a take that will never be pasted, so it
    /// cannot resurface as the prefix of the next one.
    fn discard_commits(&mut self, worker_tx: &mpsc::Sender<WorkerMsg>) {
        if self.committed > 0 {
            self.committed = 0;
            let _ = worker_tx.send(WorkerMsg::DiscardCommits);
        }
    }

    /// Send the finished part of a long take to the worker while the rest
    /// is still being recorded, so only the tail is left at stop.
    fn commit_ready_audio(&mut self, now: Instant, worker_tx: &mpsc::Sender<WorkerMsg>) {
        if !self.streaming.load(Ordering::Relaxed)
            || now.duration_since(self.last_commit_check) < COMMIT_EVERY
        {
            return;
        }
        self.last_commit_check = now;
        // Under this, one pass at stop is already fast enough that
        // splitting the take would only cost punctuation.
        if now.duration_since(self.started) < STREAMING_MIN_TAKE {
            return;
        }
        let Some(r) = self.recorder.as_ref() else {
            return;
        };
        let samples = match r.snapshot() {
            Ok(samples) => samples,
            Err(e) => {
                warn!("audio snapshot failed: {e:#}");
                return;
            }
        };
        if let Some(cut) = crate::streaming::next_cut(&samples, self.committed) {
            let slice = samples[self.committed..cut].to_vec();
            self.committed = cut;
            let _ = worker_tx.send(WorkerMsg::Commit(slice));
        }
    }
}

/// In-flight Grunt (voice note) capture: recording plus the capture
/// window child that shows the live transcription.
struct GruntCapture {
    recorder: Option<Recorder>,
    started: Instant,
    hands_free: bool,
    /// When the last live-transcription snapshot was sent.
    last_partial: Instant,
    pipe: GruntPipe,
    child: Option<Child>,
    /// Shared with the worker: true while a transcription is in flight.
    processing: Arc<AtomicBool>,
    /// Play audible start/stop/cancel cues (live-toggleable).
    cues: Arc<AtomicBool>,
    /// Exact configured CPAL device name; empty means system default.
    input_device: Arc<Mutex<String>>,
    /// Silence tail that ends a hands-free take (live-reloaded, 0 = off).
    auto_stop_ms: Arc<AtomicU32>,
    silence: SilenceWatch,
}

impl GruntCapture {
    fn recording(&self) -> bool {
        self.recorder.is_some()
    }

    fn cue(&self, cue: Cue) {
        if self.cues.load(Ordering::Relaxed) {
            cues::play(cue);
        }
    }

    fn start(&mut self, ui: &UiCtx) {
        // Reap the previous capture window if it already exited; if it
        // is still open (a note under review), replacing the pipe drops
        // its stdin — the window ignores EOF once it has its text.
        if let Some(child) = &mut self.child
            && matches!(child.try_wait(), Ok(Some(_)))
        {
            self.child = None;
        }
        let Some(child) = spawn_grunt_capture(&self.pipe) else {
            return;
        };
        self.child = Some(child);
        let input_device = self.input_device.lock().unwrap().clone();
        match Recorder::start(&input_device) {
            Ok(r) => {
                self.recorder = Some(r);
                self.started = Instant::now();
                self.hands_free = false;
                self.last_partial = Instant::now();
                self.silence =
                    SilenceWatch::new(self.auto_stop_ms.load(Ordering::Relaxed), self.started);
                self.cue(Cue::Start);
                // Escape is only grabbed while dictating.
                if let Err(e) = ui.hotkeys.register(ui.esc) {
                    warn!("cannot register Escape for cancel: {e}");
                }
            }
            Err(e) => {
                error!("cannot start recording: {e:#}");
                grunt_send(&self.pipe, "quit");
            }
        }
    }

    fn finish(&mut self, ui: &UiCtx, worker_tx: &mpsc::Sender<WorkerMsg>) {
        let Some(r) = self.recorder.take() else {
            return;
        };
        let _ = ui.hotkeys.unregister(ui.esc);
        self.cue(Cue::Stop);
        // Hand this window's stdin to the worker so the final text
        // reaches it even if a new capture starts meanwhile.
        let stdin = self.pipe.lock().unwrap().take();
        match (r.stop(), stdin) {
            (Ok(samples), Some(mut stdin)) if samples.len() > audio_min_samples() => {
                let _ = writeln!(stdin, "proc"); // window shows "transcribing…"
                self.processing.store(true, Ordering::Relaxed);
                let _ = worker_tx.send(WorkerMsg::GruntFinal(samples, stdin));
            }
            (Ok(_), stdin) => {
                info!("grunt too short, ignored");
                if let Some(mut stdin) = stdin {
                    let _ = writeln!(stdin, "quit");
                }
            }
            (Err(e), stdin) => {
                error!("cannot finish grunt recording: {e:#}");
                if let Some(mut stdin) = stdin {
                    let _ = writeln!(stdin, "quit");
                }
            }
        }
    }

    fn cancel(&mut self, ui: &UiCtx) {
        self.recorder = None; // drop the stream, discard audio
        let _ = ui.hotkeys.unregister(ui.esc);
        self.cue(Cue::Cancel);
        grunt_send(&self.pipe, "quit");
        *self.pipe.lock().unwrap() = None;
    }
}

/// Discard recordings shorter than ~250 ms — accidental taps.
fn audio_min_samples() -> usize {
    (crate::stt::SAMPLE_RATE as usize) / 4
}

/// Shortest silence tail accepted by the auto-stop watchdog: anything
/// quicker cuts on the pauses inside a normal sentence.
const AUTO_STOP_MIN_MS: u32 = 500;
/// A chunk counts as speech at this fraction of the loudest chunk so far.
const VOICE_RATIO: f32 = 0.15;
/// …but never below this absolute RMS, so room noise alone never arms
/// the watchdog on a hot input gain.
const VOICE_FLOOR: f32 = 0.01;

/// Ends a hands-free recording after a silent tail.
///
/// Wayland gives us no key release (no `GlobalShortcuts` portal), so a
/// dictation costs two presses; this closes it on silence instead. The
/// speech gate is relative to the loudest chunk of the current take,
/// because input gains differ by an order of magnitude between hosts.
struct SilenceWatch {
    /// Configured tail; `None` disables the watchdog entirely.
    after: Option<Duration>,
    peak: f32,
    /// Set once the take contains speech: a recording that never had any
    /// must not close itself (muted or missing microphone).
    voice_seen: bool,
    last_voice: Instant,
}

impl SilenceWatch {
    fn new(after_ms: u32, now: Instant) -> Self {
        Self {
            after: (after_ms >= AUTO_STOP_MIN_MS).then(|| Duration::from_millis(after_ms.into())),
            peak: 0.0,
            voice_seen: false,
            last_voice: now,
        }
    }

    /// True when the recording should stop now.
    fn poll(&mut self, level: f32, now: Instant) -> bool {
        let Some(after) = self.after else {
            return false;
        };
        self.peak = self.peak.max(level);
        if level >= (self.peak * VOICE_RATIO).max(VOICE_FLOOR) {
            self.voice_seen = true;
            self.last_voice = now;
            return false;
        }
        self.voice_seen && now.duration_since(self.last_voice) >= after
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum IconState {
    Idle,
    Recording,
    Processing,
}

/// App logo, pre-resized to 64x64 raw RGBA at build time — white variant
/// for dark taskbars/trays, near-black for light ones (Fluent guidance:
/// #FFFFFF on dark, #1A1A1A on light).
const TRAY_RGBA_WHITE: &[u8] = include_bytes!("../assets/tray-icon-64.rgba");
const TRAY_RGBA_DARK: &[u8] = include_bytes!("../assets/tray-icon-64-light.rgba");
const TRAY_SIZE: u32 = 64;

/// True when the OS taskbar/tray uses a light theme. Only Windows exposes
/// this cheaply (SystemUsesLightTheme covers the taskbar, unlike
/// AppsUseLightTheme); elsewhere assume the common dark tray.
#[cfg(windows)]
fn tray_theme_is_light() -> bool {
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|k| k.get_value::<u32, _>("SystemUsesLightTheme"))
        .is_ok_and(|v| v != 0)
}

#[cfg(not(windows))]
fn tray_theme_is_light() -> bool {
    false
}

/// The logo as tray icon, with a colored badge in the bottom-right
/// corner while recording (red) or transcribing (amber).
fn tray_icon_image(state: IconState) -> Icon {
    let base = if tray_theme_is_light() {
        TRAY_RGBA_DARK
    } else {
        TRAY_RGBA_WHITE
    };
    let mut rgba = base.to_vec();
    let badge = match state {
        IconState::Idle => None,
        IconState::Recording => Some([0xe5, 0x39, 0x35]),
        IconState::Processing => Some([0xff, 0xb3, 0x00]),
    };
    if let Some([r, g, b]) = badge {
        let radius = TRAY_SIZE as f32 * 0.22;
        let center = TRAY_SIZE as f32 - radius - 2.0;
        for y in 0..TRAY_SIZE {
            for x in 0..TRAY_SIZE {
                let dist = ((x as f32 - center).powi(2) + (y as f32 - center).powi(2)).sqrt();
                let alpha = (radius + 0.5 - dist).clamp(0.0, 1.0);
                if alpha > 0.0 {
                    let i = ((y * TRAY_SIZE + x) * 4) as usize;
                    for (c, new) in [r, g, b].into_iter().enumerate() {
                        let old = rgba[i + c] as f32;
                        rgba[i + c] = (new as f32 * alpha + old * (1.0 - alpha)) as u8;
                    }
                    rgba[i + 3] = rgba[i + 3].max((alpha * 255.0) as u8);
                }
            }
        }
    }
    Icon::from_rgba(rgba, TRAY_SIZE, TRAY_SIZE).expect("static icon dimensions are valid")
}
