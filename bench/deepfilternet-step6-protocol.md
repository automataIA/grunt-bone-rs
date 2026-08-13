# Step 6 — protocollo DeepFilterNet3 in-process

Spike offline isolato: nessuna dipendenza DeepFilterNet è stata aggiunta al
prodotto. Gli output locali sono sotto
`runtime/mic-step6-deepfilternet-20260804` e non sostituiscono mai i raw.

## Revisione e licenze

- repository ufficiale: <https://github.com/Rikorose/DeepFilterNet>;
- commit verificato: `d375b2d8309e0935d165700c91da9de862a99c31` (2024-09-25);
- crate upstream `deep_filter 0.5.7-pre`, MSRV dichiarato 1.70;
- codice dichiarato MIT/Apache-2.0;
- modello incorporato `models/DeepFilterNet3_onnx.tar.gz`, 7.983.136 byte,
  SHA-256 `c94d91f70911001c946e0fabb4aa9adc37045f45a03b56008cb0c8244cb63616`;
- il modello è versionato nello stesso repository sotto i file di licenza
  radice, ma non contiene un file di licenza separato nell'archivio: prima di
  una distribuzione commerciale sarebbe comunque opportuno ottenere conferma
  esplicita dall'upstream.

La build di laboratorio usa soltanto `bin,tract,wav-utils,transforms` e il
modello predefinito, senza Vorbis, FLAC, LADSPA, Python o servizi esterni. Il
backend è `tract 0.21.4`. Il binario release non stripped misura 33.736.768
byte e dipende dinamicamente soltanto da glibc, libm e libgcc. La prima build
ha richiesto 1m47s; non usa `target-cpu=native`.

## Corpus e procedura

1. 39 take native mono PCM16/48 kHz già validate nello Step 5; la take
   `quiet/it_01` resta esclusa per il transiente saturo originale.
2. Due generazioni DeepFilterNet3 a 48 kHz, seguite dal medesimo resampler
   Rust 48→16 kHz dello Step 5 (`--resample-tree`).
3. Due generazioni sul corpus finale da 130 file/1.844,0 s. I file storici
   esistono solo a 16 kHz, quindi lo spike ufficiale li ricampiona internamente
   a 48 kHz e poi torna a 16 kHz.
4. Validazione formato/non-finiti/clipping e due run Parakeet CPU.

Le due generazioni producono WAV bit-identici. Il solo modello ha RTF 0,036015
sulle 39 take native e 0,037234 sui 130 file. Il wall time, comprensivo di
quattro o sedici caricamenti, lettura e scrittura, è rispettivamente 18,22 s
su 465,920 s e 75,49–75,72 s su 1.844,0 s. Picco RSS: 52.408 KiB sul corpus
nativo e 63.392 KiB sul corpus completo.

## Risultati e decisione

Micro-WER sulle 39 take native, raw / cleaner 9 dB / DeepFilterNet3:

| Scenario | Raw | 9 dB | DeepFilterNet3 |
| --- | ---: | ---: | ---: |
| quiet (9) | 6,19% | 7,08% | **5,31%** |
| noise-low | **7,20%** | 8,80% | **7,20%** |
| noise-medium | 19,20% | 20,80% | **13,60%** |
| noise-high | 24,00% | **23,20%** | 25,60% |
| totale | 14,34% | 15,16% | **13,11%** |

Il risultato nativo è promettente, ma il gate comune richiede di non regredire
il parlato pulito. Sul corpus completo due run identici danno:

- storico pulito: macro-WER **8,29%**, contro 6,90% raw;
- totale 130 file: macro/micro-WER **10,26%/10,46%**, contro 8,68%/8,62% raw;
- take reali v3 low/medium/high: micro-WER 13,60%/13,60%/15,20%, contro
  11,20%/12,00%/14,40% raw.

Decisione: **discard** per regressione pulita confermata due volte. L'ascolto,
l'integrazione nel prodotto, la matrice distro e la misura dell'incremento del
binario finale non sono giustificati dopo l'arresto anticipato.

## Controlli upstream non riusciti

- `cargo test` con le feature minime dello spike fallisce perché i test di
  `transforms.rs` importano `crate::util`, modulo non abilitato dalla matrice;
- Clippy con `-D warnings` fallisce su un `Default` derivabile e quattro firme
  con lifetime elisa in modo ambiguo;
- `cargo-audit` non è installato, quindi non è stato aggiunto alcun tool globale.

Questi problemi non causano lo scarto (deciso dal WER), ma aumentano il costo
di manutenzione di un'eventuale futura rivalutazione.
