# Pulizia audio microfono per grunt-bone-rs — ricerca tecniche/filtri

Ricerca su tecniche, algoritmi e filtri per migliorare l'audio dal microfono su Linux (Pop OS 24.04, server audio PipeWire) per questo progetto (push-to-talk offline, cpal + rubato + Parakeet STT). Obiettivo finale: **abbassare il WER**.

---

## ⚠️ Premessa tecnica (da chiarire prima)

Pop OS 24.04 **non** usa PulseAudio legacy: usa **PipeWire** come server audio nativo, con `pipewire-pulse` come layer di compatibilità (per questo `pactl` continua a funzionare). Puoi verificarlo:

```sh
pactl info | grep "Server Name"   # → "PulseAudio (on PipeWire 1.0.5)"
systemctl --user status pipewire pipewire-pulse wireplumber
```

Questo conta poco per cpal (che su Linux parla ALSA/PulseAudio API), ma **conta moltissimo** per scegliere gli strumenti di filtering a livello sistema: su PipeWire il moderno è **EasyEffects**, non PulseEffects né il `module-echo-cancel` vecchio.

Riferimenti:
- System76 Audio Troubleshooting Guide — https://system76.com/support/articles/audio
- Ubuntu 24.04 discourse (stessa base) — https://discourse.ubuntu.com/t/no-audio-no-sound-ubuntu-24-04-3-lts/76019

---

## Frangente 1 — Pulizia a livello di sistema (zero codice, aiuta subito)

La cosa più efficace che puoi fare **prima** di toccare il codice: trattare il microfono a livello di server audio così il flusso arriva già pulito a grunt-bone.

- **EasyEffects** (GNOME/GTK, nativo PipeWire): ha il filtro **RNNoise** per la riduzione del rumore sul source del microfono. È la soluzione raccomandata oggi su Pop OS.
- **DeepFilterNet LADSPA plugin**: qualità superiore a RNNoise (rete neurale a due stadi), usabile come microfono virtuale su PipeWire/JACK.
- **NoiseTorch-ng**: alternativa minimale, crea un microfono virtuale con RNNoise.
- **module-echo-cancel** (AEC WebRTC): rilevante **solo se** ascolti audio in cuffia/altoparlante mentre detti (eco acustica). Su PulseAudio legacy si carica in `default.pa`; su PipeWire è gestito da WirePlumber.

> Nota: per push-to-talk mono-locutare in un ambiente domestico, **l'AEC è quasi inutile** (non c'è ritorno altoparlante→microfono durante la registrazione). La priorità è RNNoise/DeepFilterNet.

⚠️ Conosciuti su Pop OS 24.04: un bug di versione PipeWire ha rotto EasyEffects/suono, e il filtro RNNoise può stutterare se `default.clock.rate` non è coerente. Da tenere a mente se integri il filtering di sistema e poi vedi glitch.

Riferimenti:
- Showcase RNNoise + PipeWire + EasyEffects — https://discuss.getsol.us/d/9596-showcase-noise-reduction-with-pipewire-and-easyeffects
- Thread r/pop_os su EasyEffects — https://www.reddit.com/r/pop_os/comments/1qb3tfu/easyeffects_started_acting_up_yesterday/
- DeepFilterNet repo — https://github.com/rikorose/deepfilternet
- Paper INTERSPEECH 2023 (DeepFilterNet real-time) — https://www.isca-archive.org/interspeech_2023/schroter23b_interspeech.pdf
- NoiseTorch-ng — https://github.com/noisetorch/noisetorch
- Real-time noise reduction con PulseAudio (Baeldung) — https://www.baeldung.com/linux/pulseaudio-real-time-noise-reduce
- Improvements to PulseAudio's Echo Cancellation (Arun Raghavan) — https://arunraghavan.net/2016/05/improvements-to-pulseaudios-echo-cancellation/
- Bug PipeWire/EasyEffects su cosmic-epoch — https://github.com/pop-os/cosmic-epoch/issues/2970
- RNNoise stutter (easyeffects#1021) — https://github.com/wwmm/easyeffects/issues/1021

---

## Frangente 2 — DSP classico in-app (dentro `audio.rs`, in Rust puro)

Filtri "tradizionali" che puoi inserire nella pipeline cpal→rubato→STT, con latenza trascurabile e zero pesi:

- **High-pass filter** (taglio ~80–100 Hz): rimuove il rumore di fondo basso (ventole, rombo ambientale, handling del mic). Il più alto rapporto benefici/costo.
- **Noise gate** basato su RMS/energia: già parzialmente nel progetto (silence trim RMS 0.003, 300 ms margini — annotato in `bench/`). Si può promuovere a gate attivo in streaming.
- **AGC / normalizzazione del guadagno** (peak o RMS): Parakeet è robusto al volume, ma normalizzare evita clipping e segmenti troppo bassi. Evita clipping esplicitamente come raccomanda Google.
- **De-esser / compression** (opzionale, più raramente utile per STT rispetto alla voce umana).

Crate utili: `dasp`, `biquad`, `fundsp` (pure Rust). Deepgram stima che il preprocessing porti ~15–20% di guadagno relativo anche su sistemi trainati su audio pulito.

Riferimenti:
- Google Cloud Speech-to-Text best practices — https://docs.cloud.google.com/speech-to-text/docs/best-practice
- Audio Preprocessing for Speech-to-Text (Vapi) — https://vapi.ai/blog/audio-preprocessing
- Deepgram noise-robust STT — https://deepgram.com/learn/noise-robust-speech-recognition-methods-best-practices
- Overview ASR Preprocessing Techniques — https://www.researchgate.net/publication/360336790_An_overview_of_Automatic_Speech_Recognition_Preprocessing_Techniques

---

## Frangente 3 — Soppressione rumore ML in-app (se vuoi andare oltre EasyEffects)

Se vuoi che la pulizia avvenga **dentro** grunt-bone (indipendente dal server audio, riproducibile, parte del WER benchmark):

- **DeepFilterNet via Rust** (`deepfilternet`/`libDF`): qualità SOTA open-source per NS real-time, bassa latenza, CPU contenuta. Usato in prod da Datadog/CoScreen. **Non** pure Rust (dipendenze C/C++), quindi analogo a come già gestisci onnxruntime.
- **RNNoise** (`rnnoise-rs`, FFI al C di Xiph): più leggero di DeepFilterNet, qualità leggermente inferiore ma "battle-tested".
- **sonora** — ⭐ novità 2025: **port puro Rust** del WebRTC AudioProcessing (NS + AGC + AEC) **senza dipendenze C++**. Molto promettente per il tuo stack perché elimina l'FFI. Da verificare maturità prima di affidartici in produzione.
- **webrtc-audio-processing** (crates.io): wrapper FFI al modulo nativo, alternativa solida se sonora non è pronto.

> Trade-off per il tuo progetto: il filtering di sistema (Frangente 1) è **gratis e isolato**; quello in-app è **riproducibile e misurabile nel bench loop** (`bench/results.tsv`), quindi è la scelta coerente se vuoi dimostrare il miglioramento WER in modo scientifico (metodo karpathy/autoresearch che già usi).

Riferimenti:
- DeepFilterNet repo — https://github.com/rikorose/deepfilternet
- Datadog — How We Built a Real-Time Client-Side Noise Suppression Library — https://www.datadoghq.com/blog/engineering/noise-suppression-library/
- Discussione r/rust su DeepFilterNet — https://www.reddit.com/r/rust/comments/142mfml/realtime_noise_suppression_for_pipewire_writen_in/
- RNNoise (Mozilla hacks) — https://hacks.mozilla.org/2017/09/rnnoise-deep-learning-noise-suppression/
- Guida "Easy Noise Suppression with RNNoise" — https://hobo.house/2024/03/01/easy-noise-suppression-with-rnnoise/
- sonora (pure Rust WebRTC AudioProcessing) — https://github.com/dignifiedquire/sonora
- webrtc-audio-processing (crates.io) — https://crates.io/crates/webrtc-audio-processing
- Picovoice — Top Noise Suppression Software — https://picovoice.ai/blog/top-noise-suppression-software-free-paid/

---

## Frangente 4 — VAD (Voice Activity Detection)

Oggi il progetto usa trim del silenzio basato su RMS. Un VAD ML al posto della soglia RMS migliorerebbe sia la qualità dell'input a Parakeet sia l'UX (rilevazione "ha smesso di parlare" più robusta per la modalità hands-free):

- **silero-vad-rs**: ONNX via `ort` (che già usi per Parakeet — sinergia perfetta). Precisione alta, ~4× meno errori di WebRTC al 5% FPR.
- **fast-vad** / **Earshot** (novità 2025): ordini di grandine più veloci di Silero ONNX, leggerissimi. Earshot rivendica la massima accuratezza con ~100KB.
- **webrtc-vad-rs**: il classico GMM, ultra-leggero, meno accurato ma zero pesi. Buon baseline.

Per STT il VAD serve a due cose: (a) trim dei lead-in/trailing (già fatto via RMS), (b) segmentazione quando Parakeet deve lavorare su stream lunghi.

Riferimenti:
- silero-vad-rs (docs.rs) — https://docs.rs/silero-vad-rs
- Picovoice — Best VAD (Cobra vs Silero vs WebRTC) — https://picovoice.ai/blog/best-voice-activity-detection-vad/
- Earshot VAD (r/rust) — https://www.reddit.com/r/rust/comments/1skh3bb/earshot_a_ridiculously_fast_voice_activity/
- fast-vad (lib.rs) — https://lib.rs/crates/fast-vad
- voice_activity_detector (crates.io) — https://crates.io/crates/voice_activity_detector
- WaveKat VAD (benchmark live) — https://github.com/wavekat/wavekat-vad
- NOVA-VAD (HuggingFace discuss) — https://discuss.huggingface.co/t/i-built-an-open-source-vad-that-beats-silero-pyannote-and-webrtc-on-noisy-audio-with-93-accuracy-no-gpu-required/177044
- ArXiv — Window Size vs Accuracy in VAD — https://arxiv.org/html/2601.17270v1

---

## Raccomandazione pratica per grunt-bone-rs

In ordine di ROI per il tuo caso d'uso:

1. **Subito, gratis**: abilita RNNoise/DeepFilterNet via EasyEffects sul microfono → verifichi il delta WER nel bench loop senza scrivere una riga di codice. Misura prima/dopo in `bench/results.tsv`.
2. **Se il delta è significativo e vuoi renderlo riproducibile**: integra la pulizia in-app. Candidato naturale **silero-vad-rs** (riusa `ort` già presente) per il VAD, e **DeepFilterNet** o **RNNoise** per la NS — coerenti con il tuo pattern di gestione dipendenze native (come già fai con onnxruntime).
3. **DSP leggero in pure Rust** (high-pass + AGC via `dasp`/`biquad`): a prescindere, costa poco e rende la pipeline robusta anche senza ML.
4. **AEC**: saltalo, a meno che tu non detti mentre l'audio esce dagli altoparlanti.



cargo run --release --no-default-features -- capture \
bench/samples/mic/keyboard/it_01.wav \
--seconds 10 \
--text "Questa mattina ho chiuso la finestra perché il traffico faceva troppo rumore."

cargo run --release --no-default-features -- capture \
bench/samples/mic/keyboard/it_02.wav \
--seconds 10 \
--text "Giulia sceglie cinque file dal progetto, poi li copia nella cartella azzurra."

cargo run --release --no-default-features -- capture \
bench/samples/mic/keyboard/it_03.wav \
--seconds 10 \
--text "Prendi il microfono blu, collegalo al computer e verifica che il volume sia stabile."

cargo run --release --no-default-features -- capture \
bench/samples/mic/keyboard/it_04.wav \
--seconds 10 \
--text "Mentre scrivo un messaggio, la ventola gira piano e la tastiera scatta velocemente."

cargo run --release --no-default-features -- capture \
bench/samples/mic/keyboard/it_05.wav \
--seconds 10 \
--text "L’ingegnere aggiorna il modello locale e controlla qualità, velocità, memoria e spazio."

cargo run --release --no-default-features -- capture \
bench/samples/mic/keyboard/it_03.wav \
--seconds 10 \
--text "Prendi il microfono blu, collegalo al computer e verifica che il volume sia stabile."

