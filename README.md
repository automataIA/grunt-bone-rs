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

- **Engine**: NVIDIA Parakeet TDT 0.6B v3 (int8 ONNX, ~640 MB) via
  [transcribe-rs] / [ort] — 25 European languages (it, en, fr, de, es,
  …) with automatic language detection and punctuation. The optional
  `parakeet-vulkan` build accelerates the encoder on cross-vendor GPU
  (NVIDIA or AMD discrete) via the Vulkan execution provider — the
  fastest option, but one you build yourself (see below); the released
  GPU bundles use the `gpu` build, ONNX Runtime CUDA on NVIDIA cards.
  Both fall back to the CPU execution provider if the GPU path cannot
  initialize.
- **Fast**: real-time factor ~0.04 on a plain CPU (≈25× faster than
  real time); measured WER 6.9% on a 15-sample, 5-language benchmark.
- **Headless daemon**: lives in the system tray — the logo icon shows a
  red badge while recording and an amber one while transcribing. Global
  hotkey (push-to-talk, tap-to-lock hands-free, or toggle),
  clipboard-preserving paste. The tray menu toggles the main options
  (voice commands, toggle mode, clipboard only) live, no restart needed.
- **Localized interface** (English, Italian, German, Spanish, Portuguese,
  French, Polish, Greek, Ukrainian): the model is multilingual,
  so the UI follows the desktop language (`LANGUAGE`/`LC_ALL`/
  `LC_MESSAGES`/`LANG`) instead of forcing English. Strings live in
  `locales/app.yml`; adding a language means adding its code under each
  key, and a missing translation falls back to English.
- **Voice commands** (offline, no LLM): end a dictation with *"press
  enter"* / *"send it"* to send the message, *"scratch that"* /
  *"delete everything"* to throw it away, *"delete that sentence"* to
  drop the last sentence, *"new line"* / *"new paragraph"* to break the
  text. English is always active; the phrases are also translated for
  the desktop language (`LANG`) in each of the nine shipped languages,
  e.g. *"premi invio"*, *"cancella tutto"*, *"a capo"* on an Italian
  desktop and *"drücke enter"*, *"lösche alles"*, *"neue zeile"* on a
  German one. Only trailing phrases
  count, so the same words inside a sentence are dictated normally.
- **Transcript cleanup** (deterministic, no LLM, no added latency):
  hesitations (*"ehm"*, *"um"*) and comma-fenced verbal tics are
  dropped, and a stuttered word is collapsed (*"the the file"* → *"the
  file"*). Optional third pass (off by default): keep only the corrected
  half of *"Tuesday, I mean Wednesday"*. Each pass has its own checkbox
  (`remove_fillers`, `collapse_repeats`, `self_correction`).
- **Hands-free auto-stop**: with `auto_stop_silence_ms` set (checkbox =
  1500 ms), a take ends by itself after that much silence, so a toggle
  dictation needs one keypress instead of two. It arms only after real
  speech has been heard, so a muted microphone never closes a take.
- **Streaming commit** (`streaming_commit`, opt-in): past ~6 s, a take is
  cut at pauses of at least 500 ms and the finished parts are transcribed
  while you are still speaking, so the stop only waits for the tail. Off
  by default: joining several transcripts costs a little accuracy at the
  seams (bench `e22`/`e23`: mean WER 6.90% → 7.18%).
- **Terminal-aware paste**: in a terminal a bare Ctrl+V is `quoted-insert`
  and eats the dictation, so there the paste goes out as Ctrl+Shift+V. On
  COSMIC the focused window is read from `ext_foreign_toplevel_list_v1` +
  `zcosmic_toplevel_info_v1`; the usual emulators (cosmic-term, Alacritty,
  foot, kitty, wezterm, gnome-terminal, konsole, ghostty, …) are built in,
  and `terminal_apps` adds your own `app_id`s. Where the compositor does
  not expose those protocols (GNOME, X11, Windows) nothing is detected and
  plain Ctrl+V is used, as before.
- **Personal dictionary** (offline find/replace): map spoken forms to
  written ones (`"gpu" = "GPU"`, `"visual studio code" = "VS Code"`),
  applied to every transcript case-insensitively on word boundaries.
  A written form may contain `\n`, which makes it a multi-line snippet
  (`"my signature" = "Dio\nPop!_OS"`). Editable in the settings window
  or straight in `config.toml`.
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
grunt-bone-rs trigger dictation  # start/stop dictation (for Wayland desktop shortcuts)
grunt-bone-rs trigger paste      # re-paste the last transcript
grunt-bone-rs trigger grunt      # start/stop a Grunt capture
grunt-bone-rs install-shortcuts  # COSMIC: bind the hotkeys to those triggers
```

On native Wayland, where `global-hotkey` cannot reliably grab a key
release, bind your desktop environment's own global shortcuts (COSMIC,
GNOME, …) to the `trigger` subcommands above.

### First run on COSMIC

```sh
./install-user.sh              # binary + icon + .desktop + session autostart
grunt-bone-rs install-shortcuts  # F8, F9 and Shift+Alt+Z, from your config
# press F8 and talk
```

`install-shortcuts` merges the three bindings into COSMIC's own
`~/.config/cosmic/…Shortcuts/v1/custom` file, using the configured hotkeys
and the path of the running binary. It backs the file up to `custom.bak`,
never touches a key you already bound to something else, and prints the plan
first (`--dry-run` to stop there, `--yes` to skip the prompt, `--uninstall`
to remove only its own entries). On any other desktop it prints the three
commands to bind by hand. `install-user.sh --no-autostart` skips the
autostart entry, which is otherwise written to
`~/.config/autostart/grunt-bone-rs.desktop`.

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
portable Linux tarball with `install-user.sh` (which also writes the
`~/.config/autostart` entry unless `--no-autostart` is passed, so the daemon is
running when a `trigger` shortcut fires), a Debian/Ubuntu/Pop!_OS `.deb`,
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
voice_commands = true          # act on trailing "press enter" / "new line" / …
remove_fillers = true          # drop "ehm", "um" and comma-fenced verbal tics
collapse_repeats = true        # "the the file" → "the file"
self_correction = false        # opt-in: "Tuesday, I mean Wednesday" → "Wednesday"
auto_stop_silence_ms = 0       # e.g. 1500: end the take after 1.5 s of silence (0 = off)
audio_cues = true              # beep on recording start / stop / cancel
stationary_noise_reduction = false # opt-in: reduce steady hiss by 9 dB before STT
input_device = ""              # exact microphone name; empty = system default
streaming_commit = false       # opt-in: transcribe a long take while still recording
terminal_apps = []             # extra app_ids that want Ctrl+Shift+V (COSMIC only)

[dictionary]                   # spoken → written, word-boundary, case-insensitive
"gpu" = "GPU"
"visual studio code" = "VS Code"
"my signature" = "Dio\nPop!_OS"  # \n expands to a line break (snippet)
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
```sh
cargo build --release                        # full build (with GPUI settings UI)
cargo build --release --no-default-features  # headless-only, much faster build
cargo build --release --features parakeet-vulkan # GPU (Vulkan EP, cross-vendor) — primary GPU build
cargo build --release --features gpu         # ONNX Runtime CUDA (NVIDIA) + CPU fallback
cargo build --release --features whisper-vulkan  # experimental Whisper benchmark build
scripts/audit-linux-release.sh                   # audit the CPU release artifact
```
```

The CUDA build uses the `ort` crate through `transcribe-rs`; it does not
add a second inference implementation. ONNX Runtime's prebuilt CUDA
execution provider still needs a compatible NVIDIA driver, CUDA and
cuDNN runtime on the target machine. If provider registration or model
loading fails, the application logs the reason and reloads Parakeet on
CPU.

The `parakeet-vulkan` feature is the primary GPU build **to build
yourself** — it is deliberately not among the published artifacts. It
needs a checkout of onnx-vulkan-rs with ONNX Runtime 1.27.1 fetched and
the Vulkan EP plugin compiled (`~/onnx-vulkan-rs`, overridable with
`ONNX_VULKAN`), which the release workflow has no reproducible way to
provide; promising a binary CI cannot rebuild from this repository alone
would be worse than shipping none. The GPU bundles in a release are the
CUDA ones (`--features gpu`), and they are marked experimental.

Built locally, it accelerates the Parakeet encoder on a
**cross-vendor** Vulkan execution-provider
plugin (onnx-vulkan-rs) instead of CUDA, so it works on NVIDIA *and*
AMD discrete GPUs. Only the encoder session moves to the Vulkan EP;
the preprocessor and decoder stay on CPU. Build it with
`./build-parakeet-vulkan.sh` (Linux) or `build-parakeet-vulkan.bat`
(Windows): each copies `libonnxruntime.so`/`onnxruntime.dll` plus the
Vulkan EP plugin (`libonnxruntime_ep_vulkan.so` /
`onnxruntime_ep_vulkan.dll`) next to the binary, and `main.rs`
auto-discovers `ORT_DYLIB_PATH` at startup — no env var or CLI flag
needed. `gpu.rs` accepts only *discrete* Vulkan devices and skips
integrated GPUs; any plugin-load failure falls back to CPU.

Native Windows 11 verification on the RTX 4070 (Vulkan 1.3.280),
same release binary and int8 model, 15-sample suite (221 s of audio):

| Backend | Mean WER | Mean RTF | Speedup |
|---|---:|---:|---:|
| CPU | 7.71% | 0.0666 | 1× |
| Vulkan | 7.46% | 0.0214 | ~3.05× |

WER differences are within FP GPU↔CPU non-determinism in the int8
encoder, not a regression.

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

CI currently publishes two choices for each supported OS: the `cpu`
build and the Parakeet `gpu`/CUDA variant. The `parakeet-vulkan` GPU
build is the primary GPU path for local builds (`build-parakeet-vulkan.sh`
/ `build-parakeet-vulkan.bat`) but is not yet a published release
artifact; `whisper-vulkan` remains a benchmark feature used explicitly
with `bench --whisper`, never selected by the daemon and never shipped.
This avoids advertising an automatic model download or runtime path that
the current application does not use.

## Platform notes

- **Linux**: hotkey + paste need X11 (or XWayland). On native Wayland
  the daemon tries text injection through enigo's Wayland virtual-keyboard
  protocol and otherwise falls back to clipboard-only delivery
  (`wl-clipboard` required); global hotkeys are not grabbable on
  Wayland, so bind the desktop's own shortcuts to the `trigger`
  subcommands. The tray needs a StatusNotifier host. Audio capture
  prefers the PulseAudio host (served by PipeWire/WirePlumber) over
  ALSA to avoid cpal's mmap white-noise distortion on PipeWire; it
  handles 32-bit integer input natively and discards the first ~300 ms
  of each stream to keep the PipeWire open transient out of the audio.
  Under WSLg the settings UI forces the X11 backend automatically.
- **macOS**: grant *Microphone* and *Accessibility* permissions
  (accessibility is required for the synthetic Cmd+V).
- **Windows**: WASAPI capture + Ctrl+V injection. CPU builds need no GPU
  setup; `parakeet-cuda` additionally requires CUDA 12 and cuDNN 9
  runtime DLLs. Release builds run without a console window; building
  requires `fxc.exe` from the Windows SDK on `PATH` (used by GPUI to
  compile shaders).
- Developed and tested on native Linux (Pop!_OS 24.04, COSMIC Wayland,
  RTX 4070): the Parakeet Vulkan and CUDA builds, explicit CPU fallback,
  PulseAudio/PipeWire audio path and benchmark were all exercised on
  this host; the Vulkan and CUDA builds were also verified natively on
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
