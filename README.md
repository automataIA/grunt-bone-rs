# grunt-bone-rs

<p align="center">
  <!-- GitHub strips inline <svg>/<style>, and SVGs are sandboxed as <img>
       (currentColor and in-SVG media queries don't work reliably — broken on
       the mobile app), so the official <picture> element picks the right
       monochrome variant per theme. -->
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="assets/logo-light.svg">
    <img alt="grunt-bone logo" src="assets/logo-light.svg" width="160">
  </picture>
</p>

Offline, app-agnostic push-to-talk dictation for desktop. Hold a global
hotkey, speak, release: the transcription is pasted into whatever
application has focus. Everything runs locally — no audio ever leaves
the machine.

<p align="center">
  <img src="assets/My-Grunts.png" alt="My Grunts window" width="320">
  <img src="assets/Dictation-History.png" alt="Dictation history window" width="320">
</p>
<p align="center">
  <img src="assets/traybar-menu.png" alt="Tray menu" width="280">
  <img src="assets/traybar-windows.png" alt="Tray icon on Windows" width="280">
</p>

- **Engine**: NVIDIA Parakeet TDT 0.6B v3 (int8 ONNX, ~650 MB) via
  [transcribe-rs] / [ort] — 25 European languages (it, en, fr, de, es,
  …) with automatic language detection and punctuation. The optional
  `gpu` build selects ONNX Runtime CUDA on NVIDIA cards and falls back
  to the CPU execution provider if CUDA cannot initialize.
- **Fast**: real-time factor ~0.04 on a plain CPU (≈25× faster than
  real time); measured WER 6.9% on a 15-sample, 5-language benchmark.
- **Headless daemon**: lives in the system tray — the logo icon shows a
  red badge while recording and an amber one while transcribing. Global
  hotkey (push-to-talk, tap-to-lock hands-free, or toggle),
  clipboard-preserving paste. The tray menu toggles the main options
  (voice commands, toggle mode, clipboard only) live, no restart needed.
- **Voice commands** (offline, no LLM): end a dictation with *"premi
  invio"* / *"press enter"* to send the message, or *"cancella tutto"* /
  *"scratch that"* to throw it away. Only trailing phrases count, so the
  same words inside a sentence are dictated normally.
- **Personal dictionary** (offline find/replace): map spoken forms to
  written ones (`"gpu" = "GPU"`, `"visual studio code" = "VS Code"`),
  applied to every transcript case-insensitively on word boundaries.
  Editable in the settings window or straight in `config.toml`.
- **Dictation history**: the last 20 pasted transcripts are kept in
  **History…** (tray menu) with a Copy button each — a dictation is
  never lost to an unlucky focus change.
- **Audio cues**: a short rising beep when recording starts, falling
  when it stops, low when cancelled — you know the state even with the
  tray out of sight. Toggle in settings (`audio_cues`).
- **Optional hiss reduction**: the settings checkbox reduces steady
  microphone/white noise by up to 9 dB immediately before offline STT.
  It is off by default to preserve already-clean voices; no plugin,
  service or system audio configuration is required.
- **Grunts (voice notes)**: hold `F9` and speak — a floating window
  shows the transcription live; release, edit if needed, Save. Notes
  are kept with their date in **My Grunts** (tray menu), each with a
  Copy button and a two-click delete. Instead of pasting somewhere, a
  Grunt is a note to yourself.
- **Settings window**: minimal GPUI app (`grunt-bone-rs ui`), also
  reachable from the tray menu; opens automatically on first run. The
  shortcut fields are **click-to-record**: click one, press the
  combination you want (Esc cancels), Save — duplicates are refused.
- **Live config reload**: the daemon watches `config.toml` and applies
  saved changes (hotkeys included) within a second — no restart needed.

## Shortcuts

| Action | Default | Behavior |
|---|---|---|
| Dictate | `F8` | **Hold** to dictate, release to paste |
| Hands-free lock | same key, **quick tap** | Recording continues without holding; tap again to stop |
| Cancel | `Esc` | Discards the recording (only grabbed while dictating) |
| Paste last transcript | `Shift+Alt+Z` | Re-pastes your previous dictation |
| Grunt (voice note) | `F9` | **Hold** and speak, release to review & save to My Grunts |

## Usage

```sh
grunt-bone-rs                  # daemon: tray + hotkey (default F8; F9 = grunt)
grunt-bone-rs transcribe f.wav # one-shot file transcription (16 kHz mono s16)
grunt-bone-rs bench            # WER/RTF benchmark on bench/samples
grunt-bone-rs capture bench/samples/mic/quiet/it_01.wav \
  --seconds 8 --text "testo esatto da pronunciare"
grunt-bone-rs ui               # settings window
```

`--gpu` and `--cpu` are global flags and may appear before or after the
subcommand. A binary built with the `gpu` feature prefers CUDA by
default; `--cpu` forces the comparable CPU baseline:

```sh
grunt-bone-rs transcribe f.wav --gpu
grunt-bone-rs bench --gpu
grunt-bone-rs bench --cpu
```

First run downloads the model (~478 MB compressed, ~700 MB installed) to the
platform data dir (Linux: `~/.local/share/grunt-bone/models/`). The app retries
transient failures up to three times, verifies the pinned archive size and
SHA-256, then installs from a staging directory with an atomic rename. A killed
or corrupt download therefore never looks like an installed model; an older
incomplete model directory is preserved with an `.invalid` suffix for recovery.

The official Linux CPU artifact is one executable and needs no CUDA or Vulkan
runtime. It is dynamically linked to the desktop libraries normally supplied by
the distribution: glibc/libstdc++, GTK 3, X11/Wayland, xkbcommon and ALSA. It is
therefore portable across compatible desktop distributions, but it is not a
fully static ELF. CI builds it on Ubuntu 22.04 to avoid needlessly raising the
glibc baseline and rejects a requirement newer than glibc 2.35;
`scripts/audit-linux-release.sh` also reports the actual symbol baseline and
rejects missing libraries, GPU runtime links and embedded RPATHs before
packaging. Official Linux artifacts are currently x86-64 only: ARM64 is not
promised until it has its own build and native runtime tests.
CI builds and audits the CPU artifact on Ubuntu 22.04, then downloads and runs
that exact artifact on Ubuntu 24.04; releases wait for both jobs. A stable tag
named `vMAJOR.MINOR.PATCH` triggers `.github/workflows/release.yml` only when it
exactly matches the package version in `Cargo.toml`. The release contains a
portable Linux tarball with `install-user.sh`, a Debian/Ubuntu/Pop!_OS `.deb`,
Windows and experimental CUDA bundles, plus `SHA256SUMS`. Public repositories
also receive GitHub build-provenance attestations. The workflow creates a draft,
uploads every asset and publishes only after all build and compatibility gates
have passed.

### Grunts — voice notes

1. **Hold `F9`** and speak: a floating card appears with the live
   transcription (refreshed every ~1.5 s), a waveform and a timer. A
   quick tap locks hands-free; `Esc` cancels.
2. **Release**: the text becomes editable — fix words, or dictate more
   into it with the classic hotkey — then **Save** (or Cancel).
3. **Tray → My Grunts…** lists the saved notes newest-first with their
   date; **Copy** puts one on the clipboard, ✕ asks for a second click
   before deleting. Notes live in `grunts.toml` in the platform data
   dir (Linux: `~/.local/share/grunt-bone/`); dictation history sits
   next to it in `history.toml`.

## Configuration

`~/.config/grunt-bone/config.toml` (created on first run):

```toml
hotkey = "F8"                  # or e.g. "ctrl+alt+Space"; modifiers ctrl/alt/shift/cmd
mode = "push_to_talk"          # or "toggle"
hotkey_paste_last = "shift+alt+Z"
hotkey_grunt = "F9"              # hold to capture a voice note (Grunt)
clipboard_only = false         # true: only copy, never send a paste keystroke
voice_commands = true          # act on trailing "press enter" / "cancella tutto"
audio_cues = true              # beep on recording start / stop / cancel
stationary_noise_reduction = false # opt-in: reduce steady hiss by 9 dB before STT
input_device = ""              # exact microphone name; empty = system default

[dictionary]                   # spoken → written, word-boundary, case-insensitive
"gpu" = "GPU"
"visual studio code" = "VS Code"
```

Every way of changing settings applies live: the tray-menu toggles and
the settings window write this file, and the daemon reloads it within a
second (hand-edits included) — hotkeys are re-registered on the fly.

## Building

Rust 1.85+ (edition 2024). Linux build deps (Debian/Ubuntu):

```sh
sudo apt install libgtk-3-dev libayatana-appindicator3-dev \
  libasound2-dev libxkbcommon-dev libxkbcommon-x11-dev
```

```sh
cargo build --release                        # full build (with GPUI settings UI)
cargo build --release --no-default-features  # headless-only, much faster build
cargo build --release --features gpu         # ONNX Runtime CUDA + CPU fallback
cargo build --release --features whisper-vulkan # experimental Whisper benchmark build
scripts/audit-linux-release.sh                   # audit the CPU release artifact
```

The CUDA build uses the `ort` crate through `transcribe-rs`; it does not
add a second inference implementation. ONNX Runtime's prebuilt CUDA
execution provider still needs a compatible NVIDIA driver, CUDA and
cuDNN runtime on the target machine. If provider registration or model
loading fails, the application logs the reason and reloads Parakeet on
CPU.

To compare the same release binary and model on both providers:

```sh
cargo run --release --features gpu -- bench --gpu
cargo run --release --features gpu -- bench --cpu
```

The benchmark summary includes `backend=cuda` or `backend=cpu`, load
time, warmed-up inference time, mean WER and mean RTF. Note that int8
operator coverage in the CUDA execution provider is model-dependent:
unsupported nodes intentionally execute on the CPU fallback, so an
RTX GPU is not automatically faster for this quantized export. Measure
both commands on the target machine.

Native Windows 11 verification on the RTX 4070 (CUDA 12.4, cuDNN
9.25), using the same release binary and int8 model:

| Backend | Mean WER | Mean RTF | Load | Warm inference |
|---|---:|---:|---:|---:|
| CPU | **7.43%** | **0.0408** | **0.99 s** | **0.06 s** |
| CUDA | 7.62% | 0.0542 | 1.77 s | 0.18 s |

Two CUDA passes measured mean RTF 0.0542–0.0594 (about 1.33–1.46×
slower than CPU); load time varied from 1.77–2.89 s. ONNX Runtime
reports hundreds of CPU/GPU `Memcpy` nodes and partial CPU assignment,
so the result is expected rather than a missing CUDA activation. The
GPU path remains available for experimentation and future ONNX exports;
`--cpu` is the recommended runtime choice for this exact int8 bundle.

On Windows, `build-gpu.bat` selects the Rustup MSVC toolchain and builds
the `gpu` feature. `ort` 2.0.0-rc.12 requires Rust 1.88 or newer. With
the NVIDIA CUDA 12 and cuDNN 9 installers already present:

```bat
build-gpu.bat
bench-gpu.bat
target\release\grunt-bone-rs.exe bench --cpu
```

`bench-gpu.bat` discovers the standard CUDA 12 and cuDNN 9 setup
folders and adds their DLL directories to `PATH`. Alternatively, it
accepts a project-local cuDNN installation:

```bat
py -m pip install --no-deps --target runtime nvidia-cudnn-cu12
```

The `runtime/` directory is git-ignored. CI artifacts include the ONNX
Runtime provider DLLs but do not redistribute the NVIDIA CUDA Toolkit
or cuDNN; install compatible NVIDIA runtimes on the target.

CI currently publishes two choices for each supported OS: `cpu` and the
experimental Parakeet `gpu`/CUDA variant. `whisper-vulkan` remains a benchmark
feature used explicitly with `bench --whisper`; it is not selected by the
daemon and is not a release artifact. This avoids advertising an automatic
model download or runtime path that the current application does not use.

## Platform notes

- **Linux**: hotkey + paste need X11 (or XWayland). On native Wayland
  the daemon falls back to clipboard-only delivery. The tray needs a
  StatusNotifier host. Under WSLg the settings UI forces the X11
  backend automatically.
- **macOS**: grant *Microphone* and *Accessibility* permissions
  (accessibility is required for the synthetic Cmd+V).
- **Windows**: WASAPI capture + Ctrl+V injection. CPU builds need no GPU
  setup; `parakeet-cuda` additionally requires CUDA 12 and cuDNN 9
  runtime DLLs. Release builds run without a console window; building
  requires `fxc.exe` from the Windows SDK on `PATH` (used by GPUI to
  compile shaders).
- Developed and tested on Linux (WSL2); the Parakeet CUDA build,
  explicit CPU fallback and benchmark were also tested natively on
  Windows 11 with an RTX 4070. The remaining macOS paths use
  cross-platform crates (cpal, global-hotkey, tray-icon, enigo, gpui)
  but have not been exercised on native hardware yet.

## Benchmark & autoresearch loop

`bench/` contains an autonomous experiment loop modeled on
[karpathy/autoresearch]: `bench/program.md` describes the metric and
loop, `bench/prepare_samples.sh` fetches real speech samples with
reference transcripts (LibriSpeech + Multilingual LibriSpeech,
CC-BY-4.0), and `bench/results.tsv` logs each experiment with a
keep/discard decision. Tuning that survived the loop: model warm-up at
load time and RMS silence trimming (threshold 0.003, 300 ms margins),
which together cut WER from 7.9% to 6.9% and first-dictation latency
from 0.10 s to 0.07 s.

### Engine comparison (same 15-sample benchmark, CPU)

| Engine | Size | Mean WER | EN WER | RTF | Verdict |
|---|---|---|---|---|---|
| **Parakeet TDT v3 int8** (default) | 640 MB | **6.9%** | 0% | **0.037** | best real-time multilingual |
| Whisper large-v3-turbo q5_0 | 548 MB | 4.7% | 0% | 3.38 | most accurate, but 10 s of speech → 34 s wait on CPU (GPU-only option) |
| Whisper small q5_1 | 182 MB | 12.8% | 2.3% | 0.71 | dominated: less accurate *and* 19× slower than Parakeet |
| Moonshine base (English-only) | **74 MB** | — | 0/2.3/0% | 0.089 | great lightweight EN-only alternative (`bench --moonshine`) |

Reproduce with `cargo run --release -- bench [--whisper model.bin | --moonshine dir]`.

`capture` records through the same CPAL/downmix/resampling path as dictation and
creates the sibling reference `.txt`. It refuses to overwrite existing samples.
Put captures in scenario folders such as `mic/quiet`, `mic/fan`, and
`mic/keyboard`; `bench` scans them recursively and reports macro/micro WER,
clipping, and preprocessing cost per scenario. Pass `--device "exact name"` to
override the microphone selected in Settings.

To record the five fixed Italian phrases sequentially with the current audio
pipeline, use the interactive v2 helper. It builds the current release once and
stores new samples without overwriting the original suite:

```sh
bench/record_mic_v2.sh quiet
bench/record_mic_v2.sh fan
bench/record_mic_v2.sh keyboard
```

Add `--device "exact name"` to override the configured microphone.

The larger stationary-noise protocol, controlled public support corpus, exact
recording commands, and resume behavior are documented in
[`bench/mic-step2-protocol.md`](bench/mic-step2-protocol.md). The optional
Hugging Face/Python tooling is benchmark-only and is never required by the app.

## Licenses & attribution

- Code: dual-licensed under **MIT OR Apache-2.0** (see `LICENSE-MIT` /
  `LICENSE-APACHE`), at your option — the Rust ecosystem convention.
- Model: [NVIDIA Parakeet TDT 0.6B v3](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3)
  — **CC-BY-4.0**, int8 ONNX export hosted by the [Handy] project.
- Benchmark audio: LibriSpeech / Multilingual LibriSpeech — CC-BY-4.0.

[transcribe-rs]: https://github.com/cjpais/transcribe-rs
[ort]: https://crates.io/crates/ort
[Handy]: https://github.com/cjpais/Handy
[karpathy/autoresearch]: https://github.com/karpathy/autoresearch
