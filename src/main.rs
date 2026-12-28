// Windows: no console window when launched from Explorer. When started
// from a terminal we re-attach to it in `main` so CLI output still works.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod audio;
mod bench;
mod cleanup;
mod commands;
mod config;
mod cues;
mod daemon;
#[cfg(feature = "ui")]
#[cfg(any(feature = "whisper-gpu", feature = "whisper-vulkan"))]
mod gpu;
#[cfg(feature = "ui")]
mod grunt_capture;
#[cfg(feature = "ui")]
mod grunts;
#[cfg(feature = "ui")]
mod grunts_list;
mod history;
mod inject;
#[cfg(target_os = "linux")]
mod inject_wayland;
#[cfg(target_os = "linux")]
mod inline_wayland;
mod ipc;
mod live_pill;
mod locale;
mod models;
mod noise_reduction;
#[cfg(feature = "ui")]
mod setup_status;
#[cfg(target_os = "linux")]
mod shortcuts;
mod streaming;
mod stt;
#[cfg(target_os = "linux")]
mod toplevel;
#[cfg(feature = "ui")]
mod ui;
#[cfg(feature = "ui")]
mod ui_common;
#[cfg(feature = "ui")]
mod ui_theme;

use std::path::{Path, PathBuf};

use anyhow::Result;
use clap::{Parser, Subcommand};

// Interface strings, `locales/app.yml`. English is the fallback, so a key
// with no translation for the current language still renders.
rust_i18n::i18n!("locales", fallback = "en");

#[derive(Parser)]
#[command(
    name = "grunt-bone-rs",
    version,
    about = "Offline push-to-talk dictation (Parakeet TDT v3)"
)]
struct Cli {
    /// Prefer ONNX Runtime CUDA for Parakeet; fall back to CPU if unavailable
    #[arg(long, global = true, conflicts_with = "cpu")]
    gpu: bool,
    /// Force the ONNX Runtime CPU provider (useful as a benchmark baseline)
    #[arg(long, global = true)]
    cpu: bool,
    /// Stream dictation at the caret, with Tab to confirm and Esc to cancel (experimental, Wayland)
    #[cfg(target_os = "linux")]
    #[arg(long)]
    inline_suggestion: bool,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Transcribe a WAV file (16 kHz, mono, 16-bit PCM) and print the text
    Transcribe { wav: PathBuf },
    /// Record a benchmark WAV through the application's microphone pipeline
    Capture {
        /// Destination WAV; a sibling TXT reference is created too
        wav: PathBuf,
        /// Exact words that will be spoken during the recording
        #[arg(long)]
        text: String,
        /// Recording duration in seconds (0.25–120)
        #[arg(long, default_value_t = 8.0)]
        seconds: f32,
        /// Override the microphone configured in settings
        #[arg(long)]
        device: Option<String>,
        /// Save mono PCM at the device's native 48 kHz rate (benchmark only)
        #[arg(long)]
        raw_48k: bool,
    },
    /// Write a copy with stationary microphone hiss reduced (benchmark tool)
    CleanNoise {
        /// Source WAV (16 kHz mono)
        input: PathBuf,
        /// New destination WAV; existing files are never overwritten
        output: PathBuf,
        /// Maximum stationary-noise attenuation in dB
        #[arg(long, default_value_t = 9.0)]
        reduction_db: f32,
    },
    /// Benchmark accuracy (WER) and speed (RTF) on bench/samples
    Bench {
        /// Directory with .wav files and matching .txt reference transcripts
        #[arg(default_value = "bench/samples")]
        dir: PathBuf,
        /// Benchmark a Whisper GGML model file instead of Parakeet
        #[arg(long)]
        whisper: Option<PathBuf>,
        /// Benchmark a Moonshine base model directory instead of Parakeet
        #[arg(long)]
        moonshine: Option<PathBuf>,
        /// Validate every WAV/TXT pair without loading the speech model
        #[arg(long)]
        validate_only: bool,
        /// Transcribe each sample the way `streaming_commit` does — cut at
        /// the pauses, transcribe the pieces, join them — to measure what
        /// the split costs in WER
        #[arg(long)]
        streaming: bool,
    },
    /// Open the settings window
    Ui {
        /// Run the Grunt capture window instead (internal: spawned by
        /// the daemon, driven via stdin)
        #[arg(long)]
        grunt: bool,
        /// Open the saved-Grunts list window instead
        #[arg(long)]
        grunts: bool,
        /// Open the dictation-history window instead
        #[arg(long)]
        history: bool,
        /// Run the non-focusable live F8 dictation preview pill (internal: spawned
        /// by the daemon, driven via stdin)
        #[arg(long)]
        live_pill: bool,
        #[arg(long, hide = true, requires = "live_pill")]
        capture_keys: bool,
    },
    /// Trigger an action via IPC (for Wayland global hotkeys)
    Trigger {
        /// The action to trigger: dictation, paste, grunt
        action: String,
    },
    /// Bind the configured hotkeys to `trigger` commands in COSMIC's
    /// custom-shortcut file (Wayland has no global-hotkey API)
    #[cfg(target_os = "linux")]
    InstallShortcuts {
        /// Print what would change and leave the file untouched
        #[arg(long)]
        dry_run: bool,
        /// Do not ask for confirmation
        #[arg(long, short)]
        yes: bool,
        /// Remove the grunt-bone bindings instead of adding them
        #[arg(long)]
        uninstall: bool,
    },
}

/// Re-attach to the terminal that launched us, so `transcribe`/`bench`
/// still print when the binary is built for the Windows GUI subsystem.
#[cfg(windows)]
fn attach_parent_console() {
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::System::Console::{
        ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_OUTPUT_HANDLE,
    };
    // SAFETY: plain FFI calls; a missing parent console is expected and ignored.
    unsafe {
        // Attaching would replace the standard handles, so skip it when
        // stdout is already redirected to a pipe or file.
        let stdout = GetStdHandle(STD_OUTPUT_HANDLE);
        if stdout == 0 || stdout == INVALID_HANDLE_VALUE {
            AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}

#[cfg(not(windows))]
fn attach_parent_console() {}

fn main() -> Result<()> {
    attach_parent_console();
    locale::init();

    // Le build ufficiali di ONNX Runtime (1.29 su Linux) inviano telemetria a
    // Microsoft: spenta, l'app lavora offline. Va letto prima dell'avvio di ORT.
    // SAFETY: inizio main, nessun altro thread legge ancora l'ambiente.
    unsafe { std::env::set_var("ORT_DISABLE_TELEMETRY", "1") };

    // Build Parakeet-Vulkan (load-dynamic): fai trovare la libonnxruntime
    // accanto all'eseguibile anche senza ORT_DYLIB_PATH né CWD giusta.
    // Da fare prima di qualsiasi chiamata a ONNX Runtime.
    #[cfg(feature = "parakeet-vulkan")]
    if std::env::var_os("ORT_DYLIB_PATH").is_none() {
        let ort_lib = if cfg!(windows) {
            "onnxruntime.dll"
        } else {
            "libonnxruntime.so"
        };
        if let Some(dll) = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join(ort_lib)))
            .filter(|p| p.exists())
        {
            // SAFETY: eseguito a inizio main, prima dell'avvio di qualsiasi
            // thread che legga l'ambiente.
            unsafe { std::env::set_var("ORT_DYLIB_PATH", &dll) };
        }
    }

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "grunt_bone_rs=info,transcribe_rs=warn,ort=warn".into()),
        )
        .init();

    let cli = Cli::parse();
    let acceleration = if cli.gpu {
        // `--gpu` = "il backend GPU di questa build": Vulkan (parakeet-vulkan)
        // oppure CUDA (gpu). La build vulkan non ha CUDA.
        if cfg!(feature = "parakeet-vulkan") && !cfg!(feature = "gpu") {
            stt::Acceleration::Vulkan
        } else {
            stt::Acceleration::Cuda
        }
    } else if cli.cpu {
        stt::Acceleration::Cpu
    } else {
        stt::Acceleration::default_for_build()
    };

    match cli.command {
        Some(Command::Transcribe { wav }) => cmd_transcribe(&wav, acceleration),
        Some(Command::Capture {
            wav,
            text,
            seconds,
            device,
            raw_48k,
        }) => cmd_capture(&wav, &text, seconds, device.as_deref(), raw_48k),
        Some(Command::CleanNoise {
            input,
            output,
            reduction_db,
        }) => cmd_clean_noise(&input, &output, reduction_db),
        Some(Command::Bench {
            dir,
            whisper,
            moonshine,
            validate_only,
            streaming,
        }) => bench::run(
            &dir,
            whisper.as_deref(),
            moonshine.as_deref(),
            acceleration,
            validate_only,
            streaming,
        ),
        Some(Command::Ui {
            grunt,
            grunts,
            history,
            live_pill,
            capture_keys,
        }) => {
            if live_pill {
                live_pill::run(capture_keys)
            } else {
                cmd_ui(grunt, grunts, history)
            }
        }
        Some(Command::Trigger { action }) => {
            let cmd = match action.as_str() {
                "dictation" => ipc::IpcCommand::Dictation,
                "paste" => ipc::IpcCommand::PasteLast,
                "grunt" => ipc::IpcCommand::Grunt,
                _ => anyhow::bail!("unknown action: {action}"),
            };
            ipc::send_trigger(cmd)
        }
        #[cfg(target_os = "linux")]
        Some(Command::InstallShortcuts {
            dry_run,
            yes,
            uninstall,
        }) => shortcuts::run(dry_run, yes, uninstall),
        None => {
            // Launching twice (two clicks in the launcher) used to leave two
            // daemons fighting over the IPC socket and the tray item.
            if ipc::daemon_running() {
                tracing::info!("a grunt-bone daemon is already running: nothing to do");
                return Ok(());
            }
            let (config, first_run) = config::load_or_init()?;
            #[cfg(target_os = "linux")]
            let inline_suggestion = cli.inline_suggestion;
            #[cfg(not(target_os = "linux"))]
            let inline_suggestion = false;
            daemon::run(config, first_run, acceleration, inline_suggestion)
        }
    }
}

#[cfg(feature = "ui")]
fn cmd_ui(grunt: bool, grunts: bool, history: bool) -> Result<()> {
    if grunt {
        grunt_capture::run()
    } else if grunts {
        grunts_list::run(grunts_list::Kind::Grunts)
    } else if history {
        grunts_list::run(grunts_list::Kind::History)
    } else {
        ui::run(config::load()?)
    }
}

#[cfg(not(feature = "ui"))]
fn cmd_ui(_grunt: bool, _grunts: bool, _history: bool) -> Result<()> {
    anyhow::bail!("this build has no UI support (rebuild with the `ui` feature)")
}

fn cmd_transcribe(wav: &Path, acceleration: stt::Acceleration) -> Result<()> {
    let mut transcriber = stt::Transcriber::load_best(acceleration)?;
    let samples = transcribe_rs::audio::read_wav_samples(wav)?;
    let result = transcriber.transcribe(&samples)?;
    println!("{}", result.text);
    eprintln!(
        "backend {} | audio {:.2}s | preprocess {:.3}s | inference {:.2}s | RTF {:.3}",
        transcriber.acceleration(),
        result.audio_secs,
        result.preprocess_secs,
        result.infer_secs,
        result.rtf()
    );
    Ok(())
}

fn cmd_capture(
    wav: &Path,
    reference: &str,
    seconds: f32,
    device: Option<&str>,
    raw_48k: bool,
) -> Result<()> {
    anyhow::ensure!(
        seconds.is_finite() && (0.25..=120.0).contains(&seconds),
        "--seconds must be between 0.25 and 120"
    );
    anyhow::ensure!(!reference.trim().is_empty(), "--text cannot be empty");
    let transcript = wav.with_extension("txt");
    anyhow::ensure!(
        !wav.exists() && !transcript.exists(),
        "refusing to overwrite {} or {}",
        wav.display(),
        transcript.display()
    );
    if let Some(parent) = wav.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }

    let configured_device = match device {
        Some(device) => device.to_string(),
        None => config::load()?.input_device,
    };
    let recorder = audio::Recorder::start(&configured_device)?;
    ensure_requested_device(device, recorder.device_name())?;
    if raw_48k {
        anyhow::ensure!(
            recorder.sample_rate() == 48_000,
            "--raw-48k requires a 48000 Hz microphone stream, but CPAL opened {} Hz",
            recorder.sample_rate()
        );
    }
    eprintln!(
        "Recording for {seconds:.2}s with device {:?} — speak now: {reference}",
        recorder.device_name()
    );
    std::thread::sleep(std::time::Duration::from_secs_f32(seconds));
    let (samples, sample_rate) = if raw_48k {
        let native = recorder.stop_native_mono();
        (native.samples, native.sample_rate)
    } else {
        (recorder.stop()?, stt::SAMPLE_RATE)
    };
    write_wav_at_rate(wav, &samples, sample_rate)?;
    std::fs::write(&transcript, format!("{}\n", reference.trim()))?;
    eprintln!(
        "Saved {} ({:.2}s) and {}",
        wav.display(),
        samples.len() as f32 / sample_rate as f32,
        transcript.display()
    );
    Ok(())
}

fn ensure_requested_device(requested: Option<&str>, selected: &str) -> Result<()> {
    if let Some(requested) = requested.map(str::trim) {
        anyhow::ensure!(
            requested == selected,
            "requested microphone {requested:?}, but CPAL opened {selected:?}"
        );
    }
    Ok(())
}

fn cmd_clean_noise(input: &Path, output: &Path, reduction_db: f32) -> Result<()> {
    anyhow::ensure!(input != output, "input and output WAV must be different");
    anyhow::ensure!(
        !output.exists(),
        "refusing to overwrite {}",
        output.display()
    );
    let samples = transcribe_rs::audio::read_wav_samples(input)?;
    let start = std::time::Instant::now();
    let cleaned = noise_reduction::reduce_stationary_noise(&samples, reduction_db)?;
    let preprocess_secs = start.elapsed().as_secs_f32();
    if let Some(parent) = output
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent)?;
    }
    write_wav(output, &cleaned)?;
    eprintln!(
        "Saved {} ({:.1} dB maximum stationary-noise reduction; preprocess {:.3}s, RTF {:.4})",
        output.display(),
        reduction_db,
        preprocess_secs,
        preprocess_secs / (samples.len() as f32 / stt::SAMPLE_RATE as f32)
    );
    Ok(())
}

fn write_wav(path: &Path, samples: &[f32]) -> Result<()> {
    write_wav_at_rate(path, samples, stt::SAMPLE_RATE)
}

fn write_wav_at_rate(path: &Path, samples: &[f32], sample_rate: u32) -> Result<()> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec)?;
    for &sample in samples {
        anyhow::ensure!(sample.is_finite(), "cannot write non-finite audio sample");
        writer.write_sample(float_to_i16(sample))?;
    }
    writer.finalize()?;
    Ok(())
}

fn float_to_i16(sample: f32) -> i16 {
    (sample.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16
}

#[cfg(test)]
mod main_tests {
    use super::{ensure_requested_device, float_to_i16, write_wav_at_rate};

    use std::fs::File;
    use std::io::BufReader;

    use hound::WavReader;

    #[test]
    fn float_to_i16_clamps_and_scales() {
        assert_eq!(float_to_i16(0.0), 0);
        assert_eq!(float_to_i16(1.0), i16::MAX);
        assert_eq!(float_to_i16(2.0), i16::MAX);
        assert_eq!(float_to_i16(-2.0), -i16::MAX);
    }

    #[test]
    fn explicit_capture_device_must_match_the_opened_device() {
        assert!(ensure_requested_device(None, "system default").is_ok());
        assert!(ensure_requested_device(Some("  onboard  "), "onboard").is_ok());
        let error = ensure_requested_device(Some("onboard"), "USB microphone").unwrap_err();
        assert!(error.to_string().contains("but CPAL opened"));
    }

    #[test]
    fn benchmark_wav_preserves_requested_sample_rate() {
        let path = std::env::temp_dir().join(format!(
            "grunt-bone-native-rate-{}-{}.wav",
            std::process::id(),
            std::thread::current().name().unwrap_or("test")
        ));
        write_wav_at_rate(&path, &[0.0, 0.25, -0.25], 48_000).unwrap();

        let reader = WavReader::new(BufReader::new(File::open(&path).unwrap())).unwrap();
        assert_eq!(reader.spec().sample_rate, 48_000);
        assert_eq!(reader.spec().channels, 1);
        assert_eq!(reader.spec().bits_per_sample, 16);
        std::fs::remove_file(path).unwrap();
    }
}
