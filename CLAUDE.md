# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project

Offline push-to-talk dictation daemon in pure Rust: hold a global hotkey, speak, release → transcription pasted into the focused app. STT engine is NVIDIA Parakeet TDT 0.6B v3 (int8 ONNX) via `transcribe-rs`. No audio leaves the machine.

## Commands

```sh
cargo build --release                        # full build (GPUI settings UI included)
cargo build --release --no-default-features  # headless-only, much faster build
cargo clippy -- -D warnings                  # required clean (hook enforces it)
cargo test
cargo run --release -- bench                 # WER/RTF benchmark → prints "BENCH mean_wer=… mean_rtf=…"
cargo run --release -- transcribe f.wav      # one-shot transcription (16 kHz mono s16 WAV)
cargo run --release -- ui                    # settings window (separate process)
```

Stable releases are automated by `.github/workflows/release.yml`. A tag must be
exactly `vMAJOR.MINOR.PATCH` and its numeric part must match `[package].version`;
the workflow then builds, packages, tests on Ubuntu 24.04 and publishes the
GitHub Release. Do not create or push release tags unless the user explicitly
asks for that external action.

GPU build (Parakeet on Vulkan, Pop OS 24.04 nativo con RTX 4070):

```sh
./build-parakeet-vulkan.sh          # builds with --features parakeet-vulkan,
                                     # copies libonnxruntime.so + libonnxruntime_ep_vulkan.so
                                     # next to the binary
RUST_LOG=info target/release/grunt-bone-rs transcribe f.wav  # verify Vulkan EP
```

Feature flags: `ui` (default; gpui + gpui-component), `whisper` (GGML engine for `bench --whisper`, needs cmake), `parakeet-vulkan` (Vulkan EP GPU via onnx-vulkan-rs, cross-vendor).

## Checking what crates can do — search2md + rag-bone

Before assuming a crate (gpui, cpal, tao, transcribe-rs, …) supports a capability, **check the vendored docs instead of answering from memory**:

1. Query the local index first:
   `rag-bone search "<question>" --compact --json --limit 5`
   (gpui docs already indexed under `docs/vendor/gpui.md`; use `rag-bone catalog` to see which doc sets exist and how fresh they are, `--source <substr>` to scope when several coexist.)
2. If the crate's docs aren't vendored yet, fetch them with search2md and index:
   `search2md md "https://docs.rs/<crate>/latest/<crate>/" --depth 2 --fanout 8 --max-pages 40 --output docs/vendor/<crate>.md`
   `rag-bone index --path docs/vendor --path ./src`
3. Read chosen chunks with `rag-bone get <chunk_id>`; open reported file:lines directly when known.

## Architecture

Two processes, because the GPUI event loop cannot coexist with the daemon's tao/gtk loop:

- **Daemon** (`main.rs` → `daemon.rs`): tray icon (tray-icon/gtk) + global hotkey (global-hotkey) + tao event loop. Records via cpal (`audio.rs`, resampled with rubato), transcribes (`stt.rs`), applies trailing voice commands (`commands.rs`), delivers text via clipboard-preserving paste (`inject.rs`, arboard + enigo). The tray icon is theme-aware: white variant `assets/tray-icon-64.rgba` on dark taskbars, dark variant `assets/tray-icon-64-light.rgba` on light ones (Windows reads `SystemUsesLightTheme` via winreg; elsewhere dark is assumed). All logo formats (both rgba, `logo.png`, `icon.ico` badge, `logo-light/dark.svg`, `icons/logo.svg`) are rendered from the master path in `assets/icon.svg` — regenerate them all if the logo changes. The tray icon is the only status display: red badge = recording, amber = transcribing. Tray menu toggles (voice commands / toggle mode / clipboard only) apply live via atomics and persist through `config::update`.
- **Settings child process** (`ui.rs`, feature `ui`): `grunt-bone-rs ui`, also spawned from the tray menu. (The old floating pill overlay was removed in favor of tray-icon badges.)
- **Grunts (voice notes)**: grunt hotkey (default F9) spawns `ui --grunt` (`grunt_capture.rs`), driven by stdin lines `level` / `partial` / `proc` / `final` / `quit`; the daemon re-transcribes the accumulated audio every 1.5 s (`Recorder::snapshot`) for the live text, and hands the window's stdin to the worker with the final take (window ignores stdin EOF once in review, so a new capture can start while an old review window is open). Save appends to `grunts.toml` in the data dir (`grunts.rs`); `ui --grunts` (`grunts_list.rs`, tray "My Grunts…") lists/deletes them.

Other pieces: `models.rs` downloads the model tarball on first run (platform data dir); `config.rs` reads `~/.config/grunt-bone/config.toml` (the daemon watches the file's mtime and hot-reloads hotkeys/toggles within ~1 s); `bench.rs` runs the WER/RTF loop.

Hotkey UX: hold = push-to-talk, tap <400 ms = hands-free lock, Esc = cancel (grabbed only while dictating), Shift+Alt+Z = paste last.

## Platform quirks (hard-won, don't rediscover)

### Pop OS 24.04 nativo (current dev host)

- Snapshot verificato il 04/08/2026: sessione grafica **COSMIC nativa Wayland**
  (`XDG_SESSION_TYPE=wayland`, `WAYLAND_DISPLAY=wayland-1`); `DISPLAY=:1` è
  XWayland di compatibilità, non una sessione X11.
- Audio del dev host: CPAL usa intenzionalmente l'host PulseAudio, servito da
  **PipeWire 1.5.85 + WirePlumber 0.5.12**, quindi passa ad ALSA. La sorgente
  predefinita osservata è `Family 17h/19h HD Audio Controller Stereo analogico`
  (`alsa_input.pci-0000_0e_00.6.analog-stereo`), porta rear mic, `s32le`, stereo,
  48 kHz, volume 35%. Hardware: controller AMD `1022:15e3`, driver kernel
  `snd_hda_intel`, codec Realtek ALC897. Il recorder converte/downmixa e
  ricampiona poi nel formato STT; non sostituire questo percorso con ALSA
  diretto senza ripetere i test sul rumore bianco e sul transiente iniziale.
- **Primary GPU build** is now `--features parakeet-vulkan` via `./build-parakeet-vulkan.sh`. Requires `~/onnx-vulkan-rs` with ORT 1.27.1 fetched (`scripts/fetch-deps.sh`) and the Vulkan EP plugin built. The script copies `libonnxruntime.so` + `libonnxruntime_ep_vulkan.so` next to the binary; `main.rs` auto-discovers `ORT_DYLIB_PATH` at startup (platform-aware: `libonnxruntime.so` on Linux, `onnxruntime.dll` on Windows).
- RTX 4070 + Vulkan 1.3.280, driver 595.84 (NVIDIA proprietary). Also detects AMD Ryzen iGPU (RADV RAPHAEL_MENDOCINO) — gpu.rs correctly skips integrated GPUs.
- tao `EventLoop::new()` can block 10–20 s on first run (gtk at-spi/dbus timeout).
- cpal 0.18 API: `SampleRate` is `u32`, `device.description()`, `build_input_stream(StreamConfig by value, …, None)`.
- Native Wayland: `global-hotkey` cannot intercept keystrokes when unfocused (Wayland security design).
  - Il backend `xdg-desktop-portal-cosmic` installato al 04/08/2026 non espone
    `org.freedesktop.portal.GlobalShortcuts`; gli shortcut custom di COSMIC
    avviano un comando alla pressione ma non consegnano il rilascio all'app.
    Finché manca il portale, la modalità supportata è toggle: F8 avvia e il
    secondo F8 termina. Non usare accesso diretto a `/dev/input`, privilegi root
    o gruppo `input` come workaround.
  - Use the CLI triggers to bind your desktop environment's native global shortcuts (e.g., in COSMIC / GNOME settings):
    - `target/release/grunt-bone-rs trigger dictation`
    - `target/release/grunt-bone-rs trigger paste`
    - `target/release/grunt-bone-rs trigger grunt`
  - Text injection on native Wayland falls back to clipboard-only (`wl-clipboard` required).

### WSL2 / Windows (previous dev host, kept for reference)

- GPUI panics `NoCompositor` on WSLg Wayland → code strips `WAYLAND_DISPLAY` when `/proc/version` contains "microsoft". Keep that path intact.
- gpui 0.2 `start_window_move()` is X11/Wayland-only (no-op on Windows/macOS); on Windows use `.window_control_area(WindowControlArea::Drag)` (HTCAPTION). Borderless gpui windows on Windows also get a phantom HTTOP resize strip that ignores `is_resizable: false`.
- Windows native builds can run from any checkout through WSL interop (`cmd.exe /c cd /d … && cargo build --release`). Three traps: stale `rustc.exe` in Windows PATH shadows rustup (force `set RUSTC=%USERPROFILE%\.cargo\bin\rustc.exe`), GPUI needs `fxc.exe` from the Windows SDK on PATH, and registry crates shipping `rust-toolchain(.toml)` files (dashmap, anyhow, …) make the rustup proxy install/use old toolchains mid-build — concurrent proxies then corrupt `~/.rustup` ("could not rename … os error 2/32", `Unrecognized option: 'check-cfg'`). Always pin `set RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-msvc` in the build command; if the toolchain is already corrupted, repair with `rustup toolchain install stable-x86_64-pc-windows-msvc --force`.
- More interop traps: `set VAR=value && …` puts the trailing space in the value (write `set VAR=value&&` or use a .bat); WSL interop escapes inner double quotes when invoking `cmd.exe /c "…"` (paths with spaces become `\"…\"` → "non è riconosciuto") — any non-trivial Windows command must go through a .bat file. cmd expands `%errorlevel%` at parse time on one-liners, so it lies; echo it from a .bat line instead.
- Official GPU build is `--features whisper-vulkan` (`build-vulkan.bat` on Windows: needs LunarG Vulkan SDK for glslc, short target dir `C:\tv` because whisper.cpp's shader-gen blows MAX_PATH; exe lands in the grunt dir as `grunt-bone-rs-vulkan.exe`, no runtime DLLs). gpu.rs accepts only *discrete* Vulkan devices — iGPUs are useless for large-v3-turbo (bench e20). CUDA (`whisper-gpu`) is kept for experiments:
- Windows CUDA build (`--features whisper-gpu`, experimental): run `build-gpu.bat` in the grunt dir. It needs VS BuildTools (vcvars64), CUDA Toolkit 12.4 (custom install, driver components deselected — the bundled driver is older than the installed one and makes the installer fail), and portable cmake+ninja+libclang.dll in `tools\` (no admin: BuildTools can't receive the CUDA VS-integration props, so the build uses `CMAKE_GENERATOR=Ninja`, and bindgen gets `LIBCLANG_PATH=tools\`, libclang.dll extracted from the LLVM installer with 7z). After building, `cudart64_12.dll`, `cublas64_12.dll`, `cublasLt64_12.dll` must sit next to the exe (copied from CUDA `bin\`) or the GUI-subsystem exe dies silently at DLL load.

## Benchmark loop

`bench/` follows the karpathy/autoresearch method: `bench/program.md` defines metric + loop, `bench/prepare_samples.sh` fetches LibriSpeech/MLS samples, `bench/results.tsv` logs every experiment with keep/discard. Log experiments there; kept tunings so far: model warm-up at load + RMS silence trim (0.003, 300 ms margins). MLS has no English config → English comes from `openslr/librispeech_asr` clean.
