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
use tracing::{error, info, warn};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};
use winit::application::ApplicationHandler;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::WindowId;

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
/// How long quitting waits for the worker to finish and free the model.
const WORKER_EXIT_TIMEOUT: Duration = Duration::from_secs(5);
/// How often the live (partial) transcription refreshes while capturing
/// a Grunt.
const GRUNT_PARTIAL_EVERY: Duration = Duration::from_millis(1500);
const DICTATION_PARTIAL_EVERY: Duration = Duration::from_millis(550);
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

/// Time for the keyboard focus to return once the pill is gone.
const FOCUS_RETURN: Duration = Duration::from_millis(100);

/// Messages handled by the STT worker thread.
enum WorkerMsg {
    /// The tail of a finished dictation. The preview pill's stdin comes
    /// along when the text has to be confirmed there before pasting.
    Transcribe(
        Vec<f32>,
        Option<ChildStdin>,
        Option<u32>,
        Option<PreviewTarget>,
    ),
    /// The pill accepted the suggestion: paste it.
    #[cfg_attr(not(feature = "ui"), allow(dead_code))]
    Deliver,
    /// A finished slice of a dictation still being recorded: transcribed
    /// now and kept as the prefix of the next `Transcribe`.
    Commit(Vec<f32>),
    /// The dictation those commits belonged to was cancelled.
    DiscardCommits,
    PasteLast,
    /// Live re-transcription of the audio captured so far; the text goes
    /// to the capture window as a `partial` line.
    GruntPartial(Vec<f32>),
    /// Provisional F8 transcription for the pill or the inline composition.
    DictationPartial(Vec<f32>, u32),
    /// Full take of a Grunt; the text goes to that window's own stdin as
    /// a `final` line (moved out of the shared pipe so a new capture
    /// can start without stealing it).
    GruntFinal(Vec<f32>, ChildStdin),
}

struct PreviewTarget {
    #[cfg(target_os = "linux")]
    window: Option<wayland_backend::client::ObjectId>,
}

impl PreviewTarget {
    #[cfg(feature = "ui")]
    fn focused() -> Self {
        Self {
            #[cfg(target_os = "linux")]
            window: crate::toplevel::active_window(),
        }
    }

    fn wait_for_focus(&self) -> bool {
        #[cfg(target_os = "linux")]
        if let Some(window) = &self.window {
            let deadline = Instant::now() + FOCUS_RETURN;
            loop {
                if crate::toplevel::active_window().as_ref() == Some(window) {
                    return true;
                }
                let remaining = deadline.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    return false;
                }
                std::thread::sleep(remaining.min(Duration::from_millis(10)));
            }
        }
        std::thread::sleep(FOCUS_RETURN);
        true
    }
}

#[cfg(target_os = "linux")]
enum InlineMessage {
    Start(u32, Option<wayland_backend::client::ObjectId>),
    Preview(u32, String),
    EndCapture(u32),
    Finish(u32, String),
    Cancel(u32),
}

#[cfg(target_os = "linux")]
fn spawn_inline_input(
    proxy: winit::event_loop::EventLoopProxy<DaemonEvent>,
    take_generation: Arc<AtomicU32>,
) -> mpsc::Sender<InlineMessage> {
    use crate::inline_wayland::Session;

    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut session = match Session::connect() {
            Ok(session) => session,
            Err(e) => {
                warn!("cannot register inline input method: {e:#}");
                return;
            }
        };
        let _ = crate::toplevel::active_window();
        let mut active = None;
        let mut capture_open = false;
        let mut window = None;
        loop {
            let current = |generation| take_generation.load(Ordering::Acquire) == generation;
            if active.is_some_and(|generation| !current(generation)) {
                active = None;
                capture_open = false;
                if let Err(e) = session.cancel() {
                    warn!("cannot cancel stale inline dictation: {e:#}");
                }
            }
            if let Err(e) = session.dispatch_idle() {
                warn!("inline input method disconnected: {e:#}");
                break;
            }
            if let Some(key) = session.take_capture_key()
                && capture_open
                && let Some(generation) = active
                && current(generation)
            {
                capture_open = false;
                if proxy
                    .send_event(DaemonEvent::InlineKey(generation, key))
                    .is_err()
                {
                    break;
                }
            }
            let msg = match rx.recv_timeout(Duration::from_millis(10)) {
                Ok(msg) => msg,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            };
            let focused = |window: &Option<_>| {
                window.is_some() && crate::toplevel::active_window().as_ref() == window.as_ref()
            };
            let result = match msg {
                InlineMessage::Start(generation, target) if current(generation) => {
                    active = None;
                    capture_open = false;
                    window = target;
                    session.cancel().and_then(|()| {
                        if focused(&window) && session.begin()? {
                            active = Some(generation);
                            capture_open = true;
                        }
                        Ok(())
                    })
                }
                InlineMessage::Preview(generation, text)
                    if capture_open && active == Some(generation) && current(generation) =>
                {
                    if focused(&window) {
                        session.preview(&text).map(|_| ())
                    } else {
                        active = None;
                        capture_open = false;
                        session.cancel()
                    }
                }
                InlineMessage::EndCapture(generation) if active == Some(generation) => {
                    capture_open = false;
                    session.end_capture()
                }
                InlineMessage::Finish(generation, text) if current(generation) => {
                    let target = active.take();
                    capture_open = false;
                    let result =
                        if target == Some(generation) && focused(&window) && current(generation) {
                            session.finish(&text)
                        } else {
                            session.cancel().map(|()| false)
                        };
                    if matches!(result, Ok(true)) {
                        info!("inline dictation committed");
                    } else if current(generation) {
                        dictation_error_notice(None, true, &t!("error.inline_suggestion"));
                    }
                    result.map(|_| ())
                }
                InlineMessage::Cancel(generation) if active == Some(generation) => {
                    active = None;
                    capture_open = false;
                    session.cancel()
                }
                _ => Ok(()),
            };
            if let Err(e) = result {
                warn!("inline dictation failed: {e:#}");
            }
        }
        let _ = session.cancel();
    });
    tx
}

/// Shared handle to the current capture window's stdin.
type GruntPipe = Arc<Mutex<Option<ChildStdin>>>;

fn grunt_send(pipe: &GruntPipe, msg: &str) {
    if let Some(stdin) = pipe.lock().unwrap().as_mut() {
        let _ = writeln!(stdin, "{msg}");
        let _ = stdin.flush();
    }
}

/// Write one protocol line; false when the window is gone.
fn send_line(stdin: &mut ChildStdin, msg: &str) -> bool {
    writeln!(stdin, "{msg}")
        .and_then(|()| stdin.flush())
        .is_ok()
}

/// Dismiss the pill holding a suggestion, if any. The text stays in the
/// history.
fn close_suggestion(pipe: &GruntPipe) {
    if let Some(mut stdin) = pipe.lock().unwrap().take() {
        send_line(&mut stdin, "quit");
    }
}

/// What the worker does with a finished dictation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Route {
    /// Leave the text in the pill, waiting for Tab.
    Suggest,
    /// Paste (or copy) right away.
    Deliver,
    /// A voice command threw the dictation away.
    Drop,
}

/// Any pill not chosen for `Suggest` has to be closed by the caller.
fn route(has_pill: bool, mode: InjectMode, text: &str, action: commands::PostAction) -> Route {
    if action == commands::PostAction::Discard {
        Route::Drop
    } else if has_pill && mode == InjectMode::Paste && !text.is_empty() {
        Route::Suggest
    } else {
        Route::Deliver
    }
}

/// One-line-safe encoding for transcript text on the stdin protocol.
fn escape_line(text: &str) -> String {
    text.replace('\\', "\\\\").replace('\n', "\\n")
}

fn error_line(message: &str) -> String {
    format!("error {}", escape_line(message))
}

/// Make a failure visible in a pill of its own. Without the `ui` feature
/// the log written by the caller is all there is.
fn show_error(message: &str) {
    #[cfg(feature = "ui")]
    match spawn_pill(false) {
        Ok(mut child) => {
            if let Some(mut stdin) = child.stdin.take() {
                send_line(&mut stdin, &error_line(message));
            }
            // Reap it once it leaves.
            std::thread::spawn(move || child.wait());
        }
        Err(e) => warn!("cannot show the error pill: {e}"),
    }
    #[cfg(not(feature = "ui"))]
    let _ = message;
}

/// Show a failure in the window that already belongs to the take, or in a
/// new pill when there is none (or it is gone).
fn report_error(stdin: Option<ChildStdin>, message: &str) {
    let sent = stdin.is_some_and(|mut stdin| send_line(&mut stdin, &error_line(message)));
    if !sent {
        show_error(message);
    }
}

fn dictation_error_notice(stdin: Option<ChildStdin>, inline: bool, message: &str) {
    #[cfg(target_os = "linux")]
    if inline {
        let notify = || -> zbus::Result<()> {
            let connection = zbus::blocking::Connection::session()?;
            connection.call_method(
                Some("org.freedesktop.Notifications"),
                "/org/freedesktop/Notifications",
                Some("org.freedesktop.Notifications"),
                "Notify",
                &(
                    "Grunt Bone",
                    0u32,
                    "",
                    "Grunt Bone",
                    message,
                    Vec::<&str>::new(),
                    std::collections::HashMap::<&str, zbus::zvariant::Value<'_>>::new(),
                    -1i32,
                ),
            )?;
            Ok(())
        };
        if let Err(e) = notify() {
            warn!("cannot show dictation notification: {e}");
        }
        return;
    }
    let _ = inline;
    report_error(stdin, message);
}

/// Hand a finished take to the worker; `processing` stays set until it
/// answers, unless there is no worker left to answer.
fn send_take(worker_tx: &mpsc::Sender<WorkerMsg>, processing: &AtomicBool, take: WorkerMsg) {
    processing.store(true, Ordering::Relaxed);
    let Err(mpsc::SendError(take)) = worker_tx.send(take) else {
        return;
    };
    processing.store(false, Ordering::Relaxed);
    error!("the transcription worker is gone");
    match take {
        WorkerMsg::Transcribe(_, pill, inline, _) => {
            dictation_error_notice(pill, inline.is_some(), &t!("error.transcription"));
        }
        WorkerMsg::GruntFinal(_, stdin) => {
            report_error(Some(stdin), &t!("error.transcription_note"));
        }
        _ => {}
    }
}

/// The model in `slot`, loading it first if an earlier attempt failed.
fn ensure_loaded<T>(slot: &mut Option<T>, load: impl FnOnce() -> Result<T>) -> Option<&mut T> {
    if slot.is_none() {
        match load() {
            Ok(model) => {
                info!("transcriber ready");
                *slot = Some(model);
            }
            Err(e) => error!("cannot load model: {e:#}"),
        }
    }
    slot.as_mut()
}

/// Message key to show for a dictation: only a failure that leaves nothing
/// to deliver is one the user has to hear about.
fn dictation_error(failed: Option<&'static str>, whole: &str) -> Option<&'static str> {
    failed.filter(|_| whole.is_empty())
}

/// Whether a release ends a tap (locks hands-free) rather than a hold.
/// `opened` is when the microphone was ready, which can be seconds after
/// the press.
fn is_tap(pressed: Instant, released: Instant, opened: Instant) -> bool {
    // macOS delivers hotkey events on the main loop, which `start()` blocks:
    // the release timestamp is unreliable there, so keep measuring from when
    // the microphone opened.
    let from = if cfg!(target_os = "macos") {
        opened
    } else {
        pressed
    };
    released.saturating_duration_since(from) < TAP_THRESHOLD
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

/// Start a pill process (`<exe> ui --live-pill`) with a piped stdin.
#[cfg(feature = "ui")]
fn spawn_pill(capture_keys: bool) -> std::io::Result<Child> {
    let mut command = ProcessCommand::new(std::env::current_exe()?);
    command.args(["ui", "--live-pill"]).stdin(Stdio::piped());
    if capture_keys {
        command.arg("--capture-keys");
    }
    command.spawn()
}

#[cfg(feature = "ui")]
fn spawn_capture_preview(
    pipe: &GruntPipe,
    proxy: winit::event_loop::EventLoopProxy<DaemonEvent>,
    generation: u32,
) -> std::io::Result<()> {
    let mut child = spawn_pill(true)?;
    *pipe.lock().unwrap() = child.stdin.take();
    std::thread::spawn(move || {
        let accepted = match child.wait() {
            Ok(status) => status.code() == Some(crate::live_pill::ACCEPTED),
            Err(e) => {
                warn!("cannot wait for the capture preview: {e}");
                false
            }
        };
        let _ = proxy.send_event(DaemonEvent::PreviewClosed(generation, accepted));
    });
    Ok(())
}

/// Spawn the live dictation preview pill (`<exe> ui --live-pill`),
/// handing its stdin to `pipe`. Its exit code is the answer to a
/// suggestion, so a thread waits for it (which also reaps the process).
#[cfg(feature = "ui")]
fn spawn_live_preview(pipe: &GruntPipe, worker_tx: &mpsc::Sender<WorkerMsg>) -> bool {
    match spawn_pill(false) {
        Ok(mut child) => {
            *pipe.lock().unwrap() = child.stdin.take();
            let worker_tx = worker_tx.clone();
            std::thread::spawn(move || match child.wait() {
                Ok(status) if status.code() == Some(crate::live_pill::ACCEPTED) => {
                    let _ = worker_tx.send(WorkerMsg::Deliver);
                }
                Ok(_) => {}
                Err(e) => warn!("cannot wait for the preview pill: {e}"),
            });
            true
        }
        Err(e) => {
            warn!("cannot start live preview pill: {e}");
            false
        }
    }
}

#[cfg(not(feature = "ui"))]
fn spawn_live_preview(_pipe: &GruntPipe, _worker_tx: &mpsc::Sender<WorkerMsg>) -> bool {
    false
}

pub fn run(
    config: Config,
    first_run: bool,
    acceleration: crate::stt::Acceleration,
    inline_suggestion: bool,
) -> Result<()> {
    anyhow::ensure!(
        !inline_suggestion || std::env::var_os("WAYLAND_DISPLAY").is_some(),
        "--inline-suggestion requires a Wayland session"
    );
    // Hotkey events are stamped as they arrive: the loop that reads them can
    // be blocked for seconds while a microphone opens. Must be set before the
    // hotkey manager exists.
    let (hotkey_tx, hotkey_rx) = mpsc::channel::<(GlobalHotKeyEvent, Instant)>();
    GlobalHotKeyEvent::set_event_handler(Some(move |event| {
        let _ = hotkey_tx.send((event, Instant::now()));
    }));

    // Live-toggleable options (tray menu flips them without a restart).
    let voice_commands = Arc::new(AtomicBool::new(config.voice_commands));
    let clipboard_only = Arc::new(AtomicBool::new(config.clipboard_only));
    let confirm_with_tab = Arc::new(AtomicBool::new(config.confirm_with_tab));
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
    let take_generation = Arc::new(AtomicU32::new(0));
    let event_loop: EventLoop<DaemonEvent> = EventLoop::with_user_event()
        .build()
        .context("cannot create winit event loop")?;
    // Let COSMIC deliver its initial toplevel states before the first hotkey.
    // The preview still refreshes the current target when a take starts.
    #[cfg(all(target_os = "linux", feature = "ui"))]
    if !inline_suggestion && std::env::var_os("WAYLAND_DISPLAY").is_some() {
        std::thread::spawn(|| {
            let _ = crate::toplevel::active_window();
        });
    }
    #[cfg(target_os = "linux")]
    let inline_tx = inline_suggestion
        .then(|| spawn_inline_input(event_loop.create_proxy(), Arc::clone(&take_generation)));
    #[cfg(target_os = "linux")]
    let worker_inline_tx = inline_tx.clone();
    let worker_take_generation = Arc::clone(&take_generation);

    // Stdin of the current Grunt capture window (shared with the worker,
    // which streams partial transcripts into it).
    let grunt_pipe: GruntPipe = Arc::new(Mutex::new(None));

    // STT + injection worker: keeps the heavy model off the UI thread.
    let (worker_tx, worker_rx) = mpsc::channel::<WorkerMsg>();
    let worker_voice = Arc::clone(&voice_commands);
    let worker_clip = Arc::clone(&clipboard_only);
    let worker_processing = Arc::clone(&processing);
    let worker_grunt_pipe = Arc::clone(&grunt_pipe);
    let live_pipe: GruntPipe = Arc::new(Mutex::new(None));
    let worker_live_pipe = Arc::clone(&live_pipe);
    // Stdin of the pill that is waiting for Tab / Esc.
    let suggestion: GruntPipe = Arc::new(Mutex::new(None));
    let worker_suggestion = Arc::clone(&suggestion);
    let worker_dict = Arc::clone(&dictionary);
    let worker_cleanup = Arc::clone(&cleanup_options);
    let worker_noise_reduction = Arc::clone(&stationary_noise_reduction);
    let (done_tx, worker_done) = mpsc::channel::<()>();
    std::thread::spawn(move || {
        // Declared first so it drops last, after the model.
        let _done = done_tx;
        // A failed load is retried by the next take that needs the model.
        let load = || Transcriber::load_best(acceleration);
        let mut transcriber = None;
        if ensure_loaded(&mut transcriber, load).is_none() {
            dictation_error_notice(None, inline_suggestion, &t!("error.model"));
        }
        // Audio of commits that found no model, kept for the next attempt.
        let mut untranscribed: Vec<f32> = Vec::new();
        let mut last_transcript = String::new();
        // Transcript of the slices already committed by the dictation
        // currently being recorded; empty outside streaming mode.
        let mut committed = String::new();
        // Text and action of the suggestion waiting in the pill.
        let mut pending: Option<(String, commands::PostAction)> = None;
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
        let deliver = |text: &str, action: commands::PostAction| {
            if let Err(e) = inject::inject(text, inject_mode(&worker_clip)) {
                error!("text injection failed: {e:#}");
            } else if action == commands::PostAction::PressEnter
                && let Err(e) = inject::press_enter()
            {
                error!("press enter failed: {e:#}");
            }
        };
        loop {
            let Ok(msg) = worker_rx.recv() else { break };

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
            let last_dict_partial = batch
                .iter()
                .rposition(|m| matches!(m, WorkerMsg::DictationPartial(..)));
            // A final dictation take in the batch means its tail is
            // already being transcribed for pasting: drop stale partials.
            let has_dict_final = batch.iter().any(|m| matches!(m, WorkerMsg::Transcribe(..)));
            for (i, msg) in batch.into_iter().enumerate() {
                match msg {
                    WorkerMsg::GruntPartial(samples) => {
                        if has_final || Some(i) != last_partial {
                            continue; // superseded
                        }
                        let Some(transcriber) = transcriber.as_mut() else {
                            continue;
                        };
                        match transcribe_microphone_audio(
                            transcriber,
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
                    WorkerMsg::DictationPartial(samples, generation) => {
                        if has_dict_final
                            || Some(i) != last_dict_partial
                            || worker_take_generation.load(Ordering::Acquire) != generation
                        {
                            continue; // superseded
                        }
                        let Some(transcriber) = transcriber.as_mut() else {
                            continue;
                        };
                        match transcribe_microphone_audio(
                            transcriber,
                            &samples,
                            worker_noise_reduction.load(Ordering::Relaxed),
                        ) {
                            Ok(result) => {
                                let whole = crate::streaming::join(&committed, &result.text);
                                #[cfg(target_os = "linux")]
                                if let Some(tx) = &worker_inline_tx {
                                    if !whole.is_empty()
                                        && worker_take_generation.load(Ordering::Acquire)
                                            == generation
                                    {
                                        let _ = tx.send(InlineMessage::Preview(
                                            generation,
                                            polish(&whole),
                                        ));
                                    }
                                    continue;
                                }
                                let mut pipe = worker_live_pipe.lock().unwrap();
                                if worker_take_generation.load(Ordering::Acquire) == generation
                                    && let Some(stdin) = pipe.as_mut()
                                {
                                    send_line(
                                        stdin,
                                        &format!("partial {}", escape_line(&polish(&whole))),
                                    );
                                }
                            }
                            Err(e) => error!("live dictation partial failed: {e:#}"),
                        }
                    }
                    WorkerMsg::GruntFinal(samples, mut stdin) => {
                        match ensure_loaded(&mut transcriber, load) {
                            None => report_error(Some(stdin), &t!("error.model")),
                            Some(transcriber) => match transcribe_microphone_audio(
                                transcriber,
                                &samples,
                                worker_noise_reduction.load(Ordering::Relaxed),
                            ) {
                                Ok(result) => {
                                    info!(
                                        rtf = format!("{:.3}", result.rtf()),
                                        "grunt transcribed"
                                    );
                                    let _ = writeln!(
                                        stdin,
                                        "final {}",
                                        escape_line(&polish(&result.text))
                                    );
                                    let _ = stdin.flush();
                                }
                                Err(e) => {
                                    error!("grunt transcription failed: {e:#}");
                                    report_error(Some(stdin), &t!("error.transcription_note"));
                                }
                            },
                        }
                        worker_processing.store(false, Ordering::Relaxed);
                        // stdin drops here; the capture window ignores
                        // EOF once it has the final text.
                    }
                    WorkerMsg::Commit(samples) => {
                        untranscribed.extend(samples);
                        let Some(transcriber) = ensure_loaded(&mut transcriber, load) else {
                            continue;
                        };
                        match transcribe_microphone_audio(
                            transcriber,
                            &std::mem::take(&mut untranscribed),
                            worker_noise_reduction.load(Ordering::Relaxed),
                        ) {
                            Ok(result) => {
                                info!("committed while recording");
                                committed = crate::streaming::join(&committed, &result.text);
                            }
                            // The audio is gone either way; the take just
                            // falls back to being transcribed in one pass.
                            Err(e) => error!("commit transcription failed: {e:#}"),
                        }
                    }
                    WorkerMsg::DiscardCommits => {
                        committed.clear();
                        untranscribed.clear();
                    }
                    WorkerMsg::Transcribe(samples, stdin, inline, confirmed) => {
                        // A newer take replaces an unanswered suggestion.
                        close_suggestion(&worker_suggestion);
                        pending = None;
                        // The tail can be shorter than one inference is
                        // worth (or empty) when everything was already
                        // committed; the take is then the prefix alone.
                        untranscribed.extend(samples);
                        let samples = std::mem::take(&mut untranscribed);
                        let mut failed = None;
                        let tail = if samples.len() > audio_min_samples() {
                            match ensure_loaded(&mut transcriber, load) {
                                None => {
                                    failed = Some("error.model");
                                    String::new()
                                }
                                Some(transcriber) => match transcribe_microphone_audio(
                                    transcriber,
                                    &samples,
                                    worker_noise_reduction.load(Ordering::Relaxed),
                                ) {
                                    Ok(result) => {
                                        info!(rtf = format!("{:.3}", result.rtf()), "transcribed");
                                        result.text
                                    }
                                    Err(e) => {
                                        error!("transcription failed: {e:#}");
                                        failed = Some("error.transcription");
                                        String::new()
                                    }
                                },
                            }
                        } else {
                            String::new()
                        };
                        let whole = crate::streaming::join(&committed, &tail);
                        committed.clear();
                        if let Some(key) = dictation_error(failed, &whole) {
                            #[cfg(target_os = "linux")]
                            if let (Some(generation), Some(tx)) = (inline, &worker_inline_tx) {
                                let _ = tx.send(InlineMessage::Cancel(generation));
                            }
                            dictation_error_notice(stdin, inline.is_some(), &t!(key));
                            worker_processing.store(false, Ordering::Relaxed);
                            continue;
                        }
                        let (text, action) = if whole.is_empty() {
                            (String::new(), commands::PostAction::None)
                        } else {
                            let fixed = polish(&whole);
                            if worker_voice.load(Ordering::Relaxed) {
                                commands::extract(&fixed)
                            } else {
                                (fixed, commands::PostAction::None)
                            }
                        };
                        if action == commands::PostAction::Discard {
                            info!("voice command: dictation discarded");
                        } else if !text.is_empty() {
                            last_transcript = text.clone();
                            // Best-effort dictation history.
                            if let Err(e) = crate::history::add(&text) {
                                warn!("cannot save history: {e:#}");
                            }
                        }
                        #[cfg(target_os = "linux")]
                        if let Some(generation) = inline {
                            worker_processing.store(false, Ordering::Relaxed);
                            if let Some(tx) = &worker_inline_tx {
                                let message =
                                    if text.is_empty() || action == commands::PostAction::Discard {
                                        InlineMessage::Cancel(generation)
                                    } else {
                                        InlineMessage::Finish(generation, text)
                                    };
                                if tx.send(message).is_err() {
                                    dictation_error_notice(
                                        None,
                                        true,
                                        &t!("error.inline_suggestion"),
                                    );
                                }
                            }
                            continue;
                        }
                        let mode = inject_mode(&worker_clip);
                        let next = route(stdin.is_some(), mode, &text, action);
                        match stdin {
                            Some(mut stdin) if next == Route::Suggest => {
                                let line = format!("final {}", escape_line(&text));
                                if send_line(&mut stdin, &line) {
                                    *worker_suggestion.lock().unwrap() = Some(stdin);
                                    pending = Some((text, action));
                                } else {
                                    deliver(&text, action);
                                }
                            }
                            stdin => {
                                if let Some(mut stdin) = stdin {
                                    send_line(&mut stdin, "quit");
                                }
                                if next == Route::Deliver {
                                    if let Some(target) = confirmed {
                                        if mode == InjectMode::Paste && !target.wait_for_focus() {
                                            info!(
                                                "dictation target lost focus, copying transcript"
                                            );
                                            if let Err(e) =
                                                inject::inject(&text, InjectMode::ClipboardOnly)
                                            {
                                                error!("cannot copy dictation: {e:#}");
                                            }
                                        } else {
                                            deliver(&text, action);
                                        }
                                    } else {
                                        deliver(&text, action);
                                    }
                                }
                            }
                        }
                        worker_processing.store(false, Ordering::Relaxed);
                    }
                    WorkerMsg::Deliver => {
                        if let Some((text, action)) = pending.take() {
                            worker_suggestion.lock().unwrap().take();
                            // Let the keyboard go back to the application.
                            std::thread::sleep(FOCUS_RETURN);
                            deliver(&text, action);
                        }
                    }
                    WorkerMsg::PasteLast => {
                        // With a suggestion open the paste would land in
                        // the pill: accept it instead. Dropping stdin right
                        // after is fine, `accept` is read before the EOF.
                        let open = worker_suggestion.lock().unwrap().take();
                        if open.is_some_and(|mut stdin| send_line(&mut stdin, "accept")) {
                            continue;
                        }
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

    // Register the global hotkeys (keep the manager alive for the whole run).
    let hotkey: HotKey = config
        .hotkey
        .parse()
        .with_context(|| format!("invalid hotkey \"{}\"", config.hotkey))?;
    let paste_hotkey: Option<HotKey> = match config.hotkey_paste_last.parse() {
        Ok(hk) => Some(hk),
        Err(e) => {
            warn!(
                "invalid hotkey_paste_last \"{}\": {e}",
                config.hotkey_paste_last
            );
            None
        }
    };
    let grunt_hotkey: Option<HotKey> = match config.hotkey_grunt.parse() {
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
    info!(hotkey = config.hotkey, mode = ?config.mode, inject = ?detected_inject, inline_suggestion, "daemon ready");

    // Tray menu (the tray icon itself is created in `resumed` once the
    // event loop is running on the main thread). Option toggles apply
    // immediately and are persisted to the config file.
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
    let config_mtime = config_path
        .as_deref()
        .and_then(|p| std::fs::metadata(p).ok().and_then(|m| m.modified().ok()));

    let dictation = Dictation {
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
        pressed_at: Instant::now(),
        live_pipe: Arc::clone(&live_pipe),
        confirm: Arc::clone(&confirm_with_tab),
        inline_suggestion,
        take_generation: Arc::clone(&take_generation),
        preview_target: None,
        #[cfg(feature = "ui")]
        preview_proxy: event_loop.create_proxy(),
        #[cfg(target_os = "linux")]
        inline_tx,
    };
    let grunt = GruntCapture {
        recorder: None,
        started: Instant::now(),
        pressed_at: Instant::now(),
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
            let _ = proxy.send_event(DaemonEvent::Wake);
        });
        if let Err(e) = crate::ipc::start_listener(ipc_tx, waker) {
            warn!("failed to start ipc listener: {e}");
        }
    }
    #[cfg(not(unix))]
    drop(ipc_tx);

    // Route tray menu events through the winit proxy. On Linux `ksni`
    // delivers them from its own worker thread: registering a handler
    // (rather than polling `MenuEvent::receiver()`) wakes the event loop
    // directly and never races the muda channel.
    {
        let proxy = event_loop.create_proxy();
        MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
            let _ = proxy.send_event(DaemonEvent::Menu(e));
        })));
    }

    // Heartbeat thread poking the winit loop: `ControlFlow::WaitUntil`
    // alone is not trusted to wake reliably on every compositor while a
    // stop hold (STOP_HOLD), silence auto-stop, streaming commit or amber
    // processing badge is pending. It pokes the loop via the winit proxy
    // only while `ticking` is set; at rest it sleeps for IDLE_TICK.
    let ticking = Arc::new(AtomicBool::new(false));
    {
        let proxy = event_loop.create_proxy();
        let ticking = Arc::clone(&ticking);
        std::thread::spawn(move || {
            loop {
                let active = ticking.load(Ordering::Relaxed);
                std::thread::sleep(if active { POLL_INTERVAL } else { IDLE_TICK });
                if active && proxy.send_event(DaemonEvent::Wake).is_err() {
                    break; // the event loop is gone: so is the daemon
                }
            }
        });
    }

    let mut app = DaemonApp {
        menu: Some(menu),
        hotkey_manager,
        hotkey,
        paste_hotkey,
        grunt_hotkey,
        esc_hotkey,
        pause_item,
        paste_item,
        history_item,
        grunts_item,
        voice_item,
        toggle_item,
        clip_item,
        settings_item,
        quit_item,
        config_path,
        config_mtime,
        cfg: config.clone(),
        tray: None,
        icon_state: IconState::Idle,
        mode: config.mode,
        dictation,
        grunt,
        voice_commands,
        clipboard_only,
        audio_cues,
        stationary_noise_reduction,
        auto_stop_ms,
        streaming_commit,
        input_device,
        dictionary,
        cleanup_options,
        processing,
        worker_tx,
        ipc_rx,
        hotkey_rx,
        ticking,
        live_pipe,
        suggestion,
        confirm_with_tab,
        last_live_partial: Instant::now(),
        reload_check: Instant::now(),
        was_dictating: false,
    };
    let result = event_loop.run_app(&mut app);
    take_generation.fetch_add(1, Ordering::AcqRel);
    MenuEvent::set_event_handler(None);
    app.tray.take();
    // Closing the channel ends the worker, which then frees the model.
    // Exiting meanwhile crashes: `exit` tears the GPU driver down under it.
    drop(app);
    let _ = worker_done.recv_timeout(WORKER_EXIT_TIMEOUT);
    result.context("winit event loop failed")?;
    Ok(())
}

enum DaemonEvent {
    Wake,
    Menu(MenuEvent),
    #[cfg(feature = "ui")]
    PreviewClosed(u32, bool),
    #[cfg(target_os = "linux")]
    InlineKey(u32, crate::inline_wayland::CaptureKey),
}

struct DaemonApp {
    menu: Option<Menu>,
    hotkey_manager: GlobalHotKeyManager,
    hotkey: HotKey,
    paste_hotkey: Option<HotKey>,
    grunt_hotkey: Option<HotKey>,
    esc_hotkey: HotKey,
    pause_item: CheckMenuItem,
    paste_item: MenuItem,
    history_item: MenuItem,
    grunts_item: MenuItem,
    voice_item: CheckMenuItem,
    toggle_item: CheckMenuItem,
    clip_item: CheckMenuItem,
    settings_item: MenuItem,
    quit_item: MenuItem,
    config_path: Option<std::path::PathBuf>,
    config_mtime: Option<std::time::SystemTime>,
    cfg: Config,
    tray: Option<TrayIcon>,
    icon_state: IconState,
    mode: DictationMode,
    dictation: Dictation,
    grunt: GruntCapture,
    voice_commands: Arc<AtomicBool>,
    clipboard_only: Arc<AtomicBool>,
    audio_cues: Arc<AtomicBool>,
    stationary_noise_reduction: Arc<AtomicBool>,
    auto_stop_ms: Arc<AtomicU32>,
    streaming_commit: Arc<AtomicBool>,
    input_device: Arc<Mutex<String>>,
    dictionary: Arc<Mutex<std::collections::BTreeMap<String, String>>>,
    cleanup_options: Arc<Mutex<crate::cleanup::Options>>,
    processing: Arc<AtomicBool>,
    worker_tx: mpsc::Sender<WorkerMsg>,
    ipc_rx: mpsc::Receiver<crate::ipc::IpcCommand>,
    hotkey_rx: mpsc::Receiver<(GlobalHotKeyEvent, Instant)>,
    ticking: Arc<AtomicBool>,
    live_pipe: GruntPipe,
    suggestion: GruntPipe,
    confirm_with_tab: Arc<AtomicBool>,
    last_live_partial: Instant,
    reload_check: Instant,
    was_dictating: bool,
}

impl DaemonApp {
    fn tick(&mut self, event_loop: &ActiveEventLoop) {
        event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now() + POLL_INTERVAL));

        let ui = UiCtx {
            hotkeys: &self.hotkey_manager,
            esc: self.esc_hotkey,
        };

        // A new take replaces an unanswered suggestion.
        if self.dictation.recording() || self.grunt.recording() {
            close_suggestion(&self.suggestion);
        }

        // The preview pill belongs only to the non-inline dictation path.
        let is_dictating = self.dictation.recording();
        if !self.was_dictating && is_dictating {
            self.last_live_partial = self.dictation.started;
            if !self.dictation.inline_suggestion
                && self.dictation.preview_target.is_none()
                && spawn_live_preview(&self.live_pipe, &self.worker_tx)
            {
                grunt_send(&self.live_pipe, "level 0.000");
            }
        } else if self.was_dictating && !is_dictating {
            grunt_send(&self.live_pipe, "quit");
            // Drop ChildStdin to send EOF to the pill process.
            self.live_pipe.lock().unwrap().take();
        }
        self.was_dictating = is_dictating;

        // Stream the mic level to the capture window and refresh the
        // live transcription while a Grunt is being recorded.
        if let Some(r) = &self.grunt.recorder {
            grunt_send(&self.grunt.pipe, &format!("level {:.3}", r.level()));
            if self.grunt.last_partial.elapsed() >= GRUNT_PARTIAL_EVERY {
                self.grunt.last_partial = Instant::now();
                match r.snapshot() {
                    Ok(samples)
                        if samples.len() > audio_min_samples()
                            && (samples.len() as f32 / crate::stt::SAMPLE_RATE as f32)
                                < GRUNT_LIVE_MAX_SECS =>
                    {
                        let _ = self.worker_tx.send(WorkerMsg::GruntPartial(samples));
                    }
                    Ok(_) => {}
                    Err(e) => warn!("audio snapshot failed: {e:#}"),
                }
            }
        }

        // Refresh the composition with audio from this take only. Any
        // earlier slices already transcribed by the worker form its prefix.
        let inline = self.dictation.inline_suggestion;
        if let Some(r) = &self.dictation.recorder
            && (inline
                || (self.dictation.stop_at.is_none() && self.live_pipe.lock().unwrap().is_some()))
        {
            if !inline {
                grunt_send(&self.live_pipe, &format!("level {:.3}", r.level()));
            }
            let fast_preview = inline || self.dictation.preview_target.is_some();
            let interval = if fast_preview {
                DICTATION_PARTIAL_EVERY
            } else {
                GRUNT_PARTIAL_EVERY
            };
            if self.last_live_partial.elapsed() >= interval {
                self.last_live_partial = Instant::now();
                match r.snapshot() {
                    Ok(mut samples) => {
                        samples.drain(..self.dictation.committed.min(samples.len()));
                        let generation = self.dictation.take_generation.load(Ordering::Acquire);
                        if samples.len() > audio_min_samples()
                            && (fast_preview
                                || (samples.len() as f32 / crate::stt::SAMPLE_RATE as f32)
                                    < GRUNT_LIVE_MAX_SECS)
                        {
                            let _ = self
                                .worker_tx
                                .send(WorkerMsg::DictationPartial(samples, generation));
                        }
                    }
                    Err(e) => warn!("audio snapshot failed: {e:#}"),
                }
            }
        }

        // Transcribe what is already finished of a long dictation, so the
        // stop only has to wait for the tail.
        self.dictation
            .commit_ready_audio(Instant::now(), &self.worker_tx);

        // Close a take whose stop hold has run out.
        self.dictation
            .finish_pending(Instant::now(), &ui, &self.worker_tx);

        // Auto-stop: close a hands-free take once it ends in silence.
        // A held key still decides for itself, so only hands-free and
        // toggle takes (every Wayland trigger is one) are watched.
        let now = Instant::now();
        if let Some(level) = self.dictation.recorder.as_ref().map(Recorder::level)
            && self.dictation.preview_target.is_none()
            && (self.dictation.hands_free || self.mode == DictationMode::Toggle)
            && self.dictation.silence.poll(level, now)
        {
            info!("auto-stop: dictation ended on silence");
            self.dictation.finish(&ui, &self.worker_tx);
        }
        if let Some(level) = self.grunt.recorder.as_ref().map(Recorder::level)
            && (self.grunt.hands_free || self.mode == DictationMode::Toggle)
            && self.grunt.silence.poll(level, now)
        {
            info!("auto-stop: grunt ended on silence");
            self.grunt.finish(&ui, &self.worker_tx);
        }

        // Hot-reload the config when the file changes (settings Save).
        // Skipped while recording so an in-flight take keeps its keys.
        if self.reload_check.elapsed() >= Duration::from_secs(1) {
            self.reload_check = Instant::now();
            let file_mtime =
                |p: &std::path::Path| std::fs::metadata(p).ok().and_then(|m| m.modified().ok());
            if let Some(path) = self.config_path.as_deref()
                && !self.dictation.recording()
                && !self.grunt.recording()
            {
                let mtime = file_mtime(path);
                if mtime != self.config_mtime {
                    self.config_mtime = mtime;
                    match config::load() {
                        Ok(new) => {
                            if new.hotkey != self.cfg.hotkey {
                                match new.hotkey.parse::<HotKey>() {
                                    Ok(hk) => {
                                        let _ = self.hotkey_manager.unregister(self.hotkey);
                                        if let Err(e) = self.hotkey_manager.register(hk) {
                                            error!(
                                                "cannot register hotkey \"{}\": {e}",
                                                new.hotkey
                                            );
                                        }
                                        self.hotkey = hk;
                                    }
                                    Err(e) => warn!("invalid hotkey \"{}\": {e}", new.hotkey),
                                }
                            }
                            if new.hotkey_paste_last != self.cfg.hotkey_paste_last {
                                if let Some(old) = self.paste_hotkey.take() {
                                    let _ = self.hotkey_manager.unregister(old);
                                }
                                self.paste_hotkey = match new.hotkey_paste_last.parse::<HotKey>() {
                                    Ok(hk) => self
                                        .hotkey_manager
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
                            if new.hotkey_grunt != self.cfg.hotkey_grunt {
                                if let Some(old) = self.grunt_hotkey.take() {
                                    let _ = self.hotkey_manager.unregister(old);
                                }
                                self.grunt_hotkey = match new.hotkey_grunt.parse::<HotKey>() {
                                    Ok(hk) => self
                                        .hotkey_manager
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
                            self.mode = new.mode;
                            self.toggle_item
                                .set_checked(self.mode == DictationMode::Toggle);
                            self.voice_commands
                                .store(new.voice_commands, Ordering::Relaxed);
                            self.voice_item.set_checked(new.voice_commands);
                            self.clipboard_only
                                .store(new.clipboard_only, Ordering::Relaxed);
                            self.clip_item.set_checked(new.clipboard_only);
                            self.confirm_with_tab
                                .store(new.confirm_with_tab, Ordering::Relaxed);
                            self.audio_cues.store(new.audio_cues, Ordering::Relaxed);
                            self.stationary_noise_reduction
                                .store(new.stationary_noise_reduction, Ordering::Relaxed);
                            self.auto_stop_ms
                                .store(new.auto_stop_silence_ms, Ordering::Relaxed);
                            self.streaming_commit
                                .store(new.streaming_commit, Ordering::Relaxed);
                            *self.input_device.lock().unwrap() = new.input_device.clone();
                            *self.dictionary.lock().unwrap() = new.dictionary.clone();
                            *self.cleanup_options.lock().unwrap() = new.cleanup_options();
                            info!(
                                hotkey = new.hotkey,
                                grunt = new.hotkey_grunt,
                                "config reloaded"
                            );
                            self.cfg = new;
                        }
                        Err(e) => warn!("config reload failed: {e:#}"),
                    }
                }
            }
        }

        // The tray icon is the only status display: red badge while
        // recording, amber badge while transcribing.
        let wanted = if self.dictation.recording() || self.grunt.recording() {
            IconState::Recording
        } else if self.processing.load(Ordering::Relaxed) {
            IconState::Processing
        } else {
            IconState::Idle
        };
        if wanted != self.icon_state {
            self.icon_state = wanted;
            if let Some(t) = &mut self.tray {
                let _ = t.set_icon(Some(tray_icon_image(wanted)));
                let _ = t.set_tooltip(Some(match wanted {
                    IconState::Idle => "grunt-bone dictation",
                    IconState::Recording => "grunt-bone — recording…",
                    IconState::Processing => "grunt-bone — transcribing…",
                }));
            }
        }

        while let Ok(cmd) = self.ipc_rx.try_recv() {
            match cmd {
                #[cfg(unix)]
                crate::ipc::IpcCommand::Dictation => {
                    if self.pause_item.is_checked() || self.grunt.recording() {
                        continue;
                    }
                    tracing::info!("IPC trigger: dictation");
                    if !self.dictation.recording() {
                        self.dictation.start(&ui);
                        // No key is held: a desktop shortcut delivers the
                        // press only, so the take is hands-free by nature.
                        self.dictation.hands_free = self.dictation.recording();
                    } else {
                        self.dictation.finish(&ui, &self.worker_tx);
                    }
                }
                #[cfg(unix)]
                crate::ipc::IpcCommand::PasteLast => {
                    if self.dictation.preview_target.is_some() {
                        continue;
                    }
                    tracing::info!("IPC trigger: paste_last");
                    let _ = self.worker_tx.send(WorkerMsg::PasteLast);
                }
                #[cfg(unix)]
                crate::ipc::IpcCommand::Grunt => {
                    if self.pause_item.is_checked() || self.dictation.recording() {
                        continue;
                    }
                    tracing::info!("IPC trigger: grunt");
                    if !self.grunt.recording() {
                        self.grunt.start(&ui);
                        self.grunt.hands_free = self.grunt.recording();
                    } else {
                        self.grunt.finish(&ui, &self.worker_tx);
                    }
                }
                #[cfg(not(unix))]
                _ => {}
            }
        }

        while let Ok((hk_event, at)) = self.hotkey_rx.try_recv() {
            if self.pause_item.is_checked() {
                continue;
            }

            // Escape cancels an in-flight recording without pasting.
            if hk_event.id == self.esc_hotkey.id() {
                if hk_event.state == HotKeyState::Pressed {
                    if self.dictation.recording() {
                        self.dictation.cancel(&ui, &self.worker_tx);
                        info!("dictation cancelled");
                    } else if self.grunt.recording() {
                        self.grunt.cancel(&ui);
                        info!("grunt cancelled");
                    }
                }
                continue;
            }

            // Grunt hotkey: same hold/tap-lock semantics as dictation,
            // but the transcript goes to the capture window, not the
            // focused app. The two recordings are mutually exclusive.
            if self.grunt_hotkey.is_some_and(|hk| hk_event.id == hk.id()) {
                if self.dictation.recording() {
                    continue;
                }
                match hk_event.state {
                    HotKeyState::Pressed => {
                        if !self.grunt.recording() {
                            self.grunt.start(&ui);
                            self.grunt.pressed_at = at;
                        } else if self.grunt.hands_free {
                            self.grunt.finish(&ui, &self.worker_tx);
                        }
                        // else: key auto-repeat while holding — ignore.
                    }
                    HotKeyState::Released => {
                        if self.grunt.recording() && !self.grunt.hands_free {
                            if is_tap(self.grunt.pressed_at, at, self.grunt.started) {
                                self.grunt.hands_free = true;
                                info!("grunt hands-free lock");
                            } else {
                                self.grunt.finish(&ui, &self.worker_tx);
                            }
                        }
                    }
                }
                continue;
            }

            if self.paste_hotkey.is_some_and(|hk| hk_event.id == hk.id()) {
                if hk_event.state == HotKeyState::Pressed && self.dictation.preview_target.is_none()
                {
                    let _ = self.worker_tx.send(WorkerMsg::PasteLast);
                }
                continue;
            }

            if hk_event.id != self.hotkey.id() || self.grunt.recording() {
                continue;
            }

            match (self.mode, hk_event.state) {
                (DictationMode::PushToTalk, HotKeyState::Pressed) => {
                    if !self.dictation.recording() {
                        self.dictation.start(&ui);
                        self.dictation.pressed_at = at;
                    } else if self.dictation.hands_free {
                        self.dictation.finish(&ui, &self.worker_tx);
                    }
                    // else: key auto-repeat while holding — ignore.
                }
                (DictationMode::PushToTalk, HotKeyState::Released) => {
                    if self.dictation.recording()
                        && self.dictation.preview_target.is_none()
                        && !self.dictation.hands_free
                    {
                        if is_tap(self.dictation.pressed_at, at, self.dictation.started) {
                            // Quick tap: lock into hands-free dictation.
                            self.dictation.hands_free = true;
                            info!("hands-free lock");
                        } else {
                            self.dictation.finish(&ui, &self.worker_tx);
                        }
                    }
                }
                (DictationMode::Toggle, HotKeyState::Pressed) => {
                    if self.dictation.recording() {
                        self.dictation.finish(&ui, &self.worker_tx);
                    } else {
                        self.dictation.start(&ui);
                    }
                }
                (DictationMode::Toggle, HotKeyState::Released) => {}
            }
        }

        // Keep the heartbeat running only while the body still has deferred
        // work: a capture in progress, a stop waiting out its hold, or a
        // transcription whose end has to clear the tray badge.
        self.ticking.store(
            self.dictation.recording()
                || self.grunt.recording()
                || self.processing.load(Ordering::Relaxed),
            Ordering::Relaxed,
        );
    }

    fn handle_menu_event(&mut self, event_loop: &ActiveEventLoop, menu_event: &MenuEvent) {
        if menu_event.id == self.quit_item.id() {
            grunt_send(&self.grunt.pipe, "quit");
            grunt_send(&self.live_pipe, "quit");
            self.live_pipe.lock().unwrap().take();
            close_suggestion(&self.suggestion);
            self.tray.take();
            MenuEvent::set_event_handler(None);
            event_loop.exit();
        } else if menu_event.id == self.settings_item.id() {
            spawn_settings();
        } else if menu_event.id == self.grunts_item.id() {
            spawn_list("--grunts");
        } else if menu_event.id == self.history_item.id() {
            spawn_list("--history");
        } else if menu_event.id == self.pause_item.id() {
            // Drop an in-flight recording when pausing.
            if self.pause_item.is_checked() {
                self.dictation
                    .take_generation
                    .fetch_add(1, Ordering::AcqRel);
                let ui = UiCtx {
                    hotkeys: &self.hotkey_manager,
                    esc: self.esc_hotkey,
                };
                if self.dictation.recording() {
                    self.dictation.cancel(&ui, &self.worker_tx);
                }
                if self.grunt.recording() {
                    self.grunt.cancel(&ui);
                }
            }
            info!(paused = self.pause_item.is_checked(), "pause toggled");
        } else if menu_event.id == self.paste_item.id() && self.dictation.preview_target.is_none() {
            let _ = self.worker_tx.send(WorkerMsg::PasteLast);
        } else if menu_event.id == self.voice_item.id() {
            let on = self.voice_item.is_checked();
            self.voice_commands.store(on, Ordering::Relaxed);
            persist(|c| c.voice_commands = on);
            info!(voice_commands = on, "voice commands toggled");
        } else if menu_event.id == self.toggle_item.id() {
            self.mode = if self.toggle_item.is_checked() {
                DictationMode::Toggle
            } else {
                DictationMode::PushToTalk
            };
            let mode = self.mode;
            persist(move |c| c.mode = mode);
            info!(?mode, "dictation mode toggled");
        } else if menu_event.id == self.clip_item.id() {
            let on = self.clip_item.is_checked();
            self.clipboard_only.store(on, Ordering::Relaxed);
            persist(|c| c.clipboard_only = on);
            info!(clipboard_only = on, "clipboard-only toggled");
        }
    }
}

impl ApplicationHandler<DaemonEvent> for DaemonApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.tray.is_none()
            && let Some(menu) = &self.menu
        {
            match TrayIconBuilder::new()
                .with_menu(Box::new(menu.clone()))
                .with_tooltip("grunt-bone dictation")
                .with_icon(tray_icon_image(IconState::Idle))
                .build()
            {
                Ok(t) => self.tray = Some(t),
                Err(e) => error!("cannot create tray icon: {e}"),
            }
        }
        self.tick(event_loop);
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: DaemonEvent) {
        match event {
            DaemonEvent::Wake => self.tick(event_loop),
            #[cfg(feature = "ui")]
            DaemonEvent::PreviewClosed(generation, accepted) => {
                if self.dictation.take_generation.load(Ordering::Acquire) == generation
                    && self.dictation.preview_target.is_some()
                {
                    let ui = UiCtx {
                        hotkeys: &self.hotkey_manager,
                        esc: self.esc_hotkey,
                    };
                    if accepted {
                        info!("dictation confirmed with Tab");
                        self.dictation.stop_now(&ui, &self.worker_tx);
                    } else {
                        info!("dictation preview dismissed");
                        self.dictation.cancel(&ui, &self.worker_tx);
                    }
                    self.tick(event_loop);
                }
            }
            #[cfg(target_os = "linux")]
            DaemonEvent::InlineKey(generation, key) => {
                use crate::inline_wayland::CaptureKey;

                if self.dictation.recording()
                    && self.dictation.take_generation.load(Ordering::Acquire) == generation
                {
                    let ui = UiCtx {
                        hotkeys: &self.hotkey_manager,
                        esc: self.esc_hotkey,
                    };
                    match key {
                        CaptureKey::Confirm => {
                            info!("inline dictation confirmed with Tab");
                            self.dictation.stop_now(&ui, &self.worker_tx);
                        }
                        CaptureKey::Cancel => {
                            info!("inline dictation cancelled with Escape");
                            self.dictation.cancel(&ui, &self.worker_tx);
                        }
                    }
                    self.tick(event_loop);
                }
            }

            DaemonEvent::Menu(menu_event) => {
                self.handle_menu_event(event_loop, &menu_event);
                self.tick(event_loop);
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.tick(event_loop);
    }

    fn window_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        _event: winit::event::WindowEvent,
    ) {
    }
}

/// Persist a tray-menu toggle to the config file (best effort).
fn persist(apply: impl FnOnce(&mut Config)) {
    if let Err(e) = config::update(apply) {
        warn!("cannot save config: {e:#}");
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
    /// When the key that started the take went down.
    pressed_at: Instant,
    /// Stdin of the preview pill of this take.
    live_pipe: GruntPipe,
    /// Keep the pill open for Tab / Esc (live-reloaded).
    confirm: Arc<AtomicBool>,
    inline_suggestion: bool,
    take_generation: Arc<AtomicU32>,
    preview_target: Option<PreviewTarget>,
    #[cfg(feature = "ui")]
    preview_proxy: winit::event_loop::EventLoopProxy<DaemonEvent>,
    #[cfg(target_os = "linux")]
    inline_tx: Option<mpsc::Sender<InlineMessage>>,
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
        #[cfg(feature = "ui")]
        let capture_preview = !self.inline_suggestion && self.confirm.load(Ordering::Relaxed);
        #[cfg(not(feature = "ui"))]
        let capture_preview = false;
        if capture_preview && self.processing.load(Ordering::Relaxed) {
            return;
        }
        self.take_generation.fetch_add(1, Ordering::AcqRel);
        #[cfg(any(target_os = "linux", feature = "ui"))]
        let generation = self.take_generation.load(Ordering::Acquire);
        #[cfg(feature = "ui")]
        if capture_preview {
            let target = PreviewTarget::focused();
            if let Err(e) =
                spawn_capture_preview(&self.live_pipe, self.preview_proxy.clone(), generation)
            {
                error!("cannot start recording preview: {e}");
                return;
            }
            self.preview_target = Some(target);
        }
        #[cfg(target_os = "linux")]
        if let Some(tx) = &self.inline_tx {
            let _ = tx.send(InlineMessage::Start(
                generation,
                crate::toplevel::active_window(),
            ));
        }
        let input_device = self.input_device.lock().unwrap().clone();
        #[cfg(target_os = "linux")]
        let start = if self.inline_suggestion || capture_preview {
            Recorder::start_low_latency
        } else {
            Recorder::start
        };
        #[cfg(not(target_os = "linux"))]
        let start = Recorder::start;
        match start(&input_device) {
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
                if !self.inline_suggestion
                    && !capture_preview
                    && let Err(e) = ui.hotkeys.register(ui.esc)
                {
                    warn!("cannot register Escape for cancel: {e}");
                }
            }
            Err(e) => {
                #[cfg(target_os = "linux")]
                if let Some(tx) = &self.inline_tx {
                    let _ = tx.send(InlineMessage::Cancel(
                        self.take_generation.load(Ordering::Acquire),
                    ));
                }
                error!("cannot start recording: {e:#}");
                self.preview_target = None;
                let pill = self.live_pipe.lock().unwrap().take();
                dictation_error_notice(pill, self.inline_suggestion, &t!("error.microphone"));
            }
        }
    }

    /// Ask for the take to end. The microphone stays open for [`STOP_HOLD`]
    /// first: the words spoken while reaching for the key are part of the
    /// dictation, and reaching for it takes about that long.
    fn finish(&mut self, ui: &UiCtx, worker_tx: &mpsc::Sender<WorkerMsg>) {
        if self.preview_target.is_some() {
            return;
        }
        if self.inline_suggestion {
            self.stop_now(ui, worker_tx);
            return;
        }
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
        let confirmed = self.preview_target.take();
        if confirmed.is_some() {
            self.live_pipe.lock().unwrap().take();
        }
        #[cfg(target_os = "linux")]
        if let Some(tx) = &self.inline_tx {
            let _ = tx.send(InlineMessage::EndCapture(
                self.take_generation.load(Ordering::Acquire),
            ));
        }
        if !self.inline_suggestion && confirmed.is_none() {
            let _ = ui.hotkeys.unregister(ui.esc);
        }
        self.cue(Cue::Stop);
        match r.stop() {
            Ok(samples) if samples.len() > audio_min_samples() => {
                // Only what has not been committed yet is left to do.
                let tail = samples.get(self.committed..).unwrap_or(&[]).to_vec();
                self.committed = 0;
                // Taking stdin keeps the pill open past the falling edge.
                let inline = self
                    .inline_suggestion
                    .then(|| self.take_generation.load(Ordering::Acquire));
                let mut pill = if inline.is_none() && self.confirm.load(Ordering::Relaxed) {
                    self.live_pipe.lock().unwrap().take()
                } else {
                    None
                };
                if let Some(stdin) = &mut pill {
                    send_line(stdin, "proc");
                }
                send_take(
                    worker_tx,
                    &self.processing,
                    WorkerMsg::Transcribe(tail, pill, inline, confirmed),
                );
            }
            Ok(_) => {
                info!("recording too short, ignored");
                self.discard_commits(worker_tx);
            }
            Err(e) => {
                error!("cannot finish recording: {e:#}");
                self.discard_commits(worker_tx);
                let pill = self.live_pipe.lock().unwrap().take();
                dictation_error_notice(pill, self.inline_suggestion, &t!("error.transcription"));
            }
        }
    }

    fn cancel(&mut self, ui: &UiCtx, worker_tx: &mpsc::Sender<WorkerMsg>) {
        self.stop_at = None;
        self.recorder = None; // drop the stream, discard audio
        if self.preview_target.take().is_some() {
            close_suggestion(&self.live_pipe);
        } else if !self.inline_suggestion {
            let _ = ui.hotkeys.unregister(ui.esc);
        }
        self.discard_commits(worker_tx);
        self.cue(Cue::Cancel);
    }

    /// Throw away the text of a take that will never be pasted, so it
    /// cannot resurface as the prefix of the next one.
    fn discard_commits(&mut self, worker_tx: &mpsc::Sender<WorkerMsg>) {
        #[cfg(not(target_os = "linux"))]
        self.take_generation.fetch_add(1, Ordering::AcqRel);
        #[cfg(target_os = "linux")]
        {
            let generation = self.take_generation.fetch_add(1, Ordering::AcqRel);
            if let Some(tx) = &self.inline_tx {
                let _ = tx.send(InlineMessage::Cancel(generation));
            }
        }
        if self.committed > 0 || self.inline_suggestion {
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
    /// When the key that started the take went down.
    pressed_at: Instant,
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
                let window = self.pipe.lock().unwrap().take();
                report_error(window, &t!("error.microphone"));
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
                send_take(
                    worker_tx,
                    &self.processing,
                    WorkerMsg::GruntFinal(samples, stdin),
                );
            }
            (Ok(_), stdin) => {
                info!("grunt too short, ignored");
                if let Some(mut stdin) = stdin {
                    let _ = writeln!(stdin, "quit");
                }
            }
            (Err(e), stdin) => {
                error!("cannot finish grunt recording: {e:#}");
                report_error(stdin, &t!("error.transcription_note"));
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

/// App logo as 64x64 raw RGBA, made by `scripts/render-icons.py`: cream
/// variant for dark taskbars/trays, near-black for light ones.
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

#[cfg(test)]
mod tests {
    use super::{
        AUTO_STOP_MIN_MS, Route, SilenceWatch, WorkerMsg, dictation_error, ensure_loaded,
        error_line, is_tap, prepare_microphone_audio, route,
    };
    use crate::commands::PostAction;
    use crate::inject::InjectMode;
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
    fn only_pasteable_text_with_a_pill_is_suggested() {
        for has_pill in [false, true] {
            for mode in [InjectMode::Paste, InjectMode::ClipboardOnly] {
                for text in ["", "buongiorno"] {
                    for action in [
                        PostAction::None,
                        PostAction::PressEnter,
                        PostAction::Discard,
                    ] {
                        let expected = match action {
                            PostAction::Discard => Route::Drop,
                            _ if has_pill && mode == InjectMode::Paste && !text.is_empty() => {
                                Route::Suggest
                            }
                            _ => Route::Deliver,
                        };
                        assert_eq!(
                            route(has_pill, mode, text, action),
                            expected,
                            "{has_pill} {mode:?} {text:?} {action:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn error_messages_are_translated_and_fit_on_one_line() {
        let _guard = crate::locale::locale_test_guard();
        for key in [
            "error.microphone",
            "error.model",
            "error.transcription",
            "error.transcription_note",
        ] {
            assert_ne!(rust_i18n::t!(key), key);
        }
        assert_eq!(error_line("one\ntwo \\"), "error one\\ntwo \\\\");
    }

    #[test]
    fn a_failed_model_load_is_retried_and_a_loaded_one_is_kept() {
        let mut slot = None;
        assert!(ensure_loaded::<u32>(&mut slot, || anyhow::bail!("no model")).is_none());
        assert_eq!(ensure_loaded(&mut slot, || Ok(1)), Some(&mut 1));
        assert_eq!(
            ensure_loaded(&mut slot, || panic!("loaded twice")),
            Some(&mut 1)
        );
    }

    #[test]
    fn a_failure_is_shown_only_when_nothing_is_left_to_deliver() {
        let failed = Some("error.transcription");
        assert_eq!(dictation_error(failed, ""), failed);
        assert_eq!(dictation_error(failed, "buongiorno"), None);
        // Silence transcribed without errors is not a failure.
        assert_eq!(dictation_error(None, ""), None);
    }

    #[test]
    fn a_gone_worker_leaves_nothing_processing() {
        let (tx, rx) = std::sync::mpsc::channel();
        drop(rx);
        let processing = std::sync::atomic::AtomicBool::new(false);
        // A take that reports nothing, so the test spawns no pill.
        super::send_take(&tx, &processing, WorkerMsg::Deliver);
        assert!(!processing.load(std::sync::atomic::Ordering::Relaxed));
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn a_tap_is_measured_from_the_press_not_from_the_microphone() {
        let pressed = Instant::now();
        let ms = |n| pressed + Duration::from_millis(n);
        // Quick tap while the microphone takes 2 s to open.
        assert!(is_tap(pressed, ms(100), ms(2000)));
        // A real hold that released just after the microphone opened.
        assert!(!is_tap(pressed, ms(600), ms(500)));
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
