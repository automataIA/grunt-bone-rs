# Protocollo di registrazione del corpus microfono — Step 2

## Obiettivo e gate

Ipotesi: il confronto attuale, basato su cinque frasi e una sola sessione, è
troppo piccolo per scegliere un denoiser automatico senza regressioni. Il corpus
incrementale usa gli stessi input fra raw e candidati e separa sessione,
dispositivo, parlante e intensità del rumore.

Configurazione minima, considerando la suite v2 già registrata come prima
sessione reale:

- una nuova sessione in un altro giorno o posizione;
- nella nuova sessione: `quiet`, `noise-low`, `noise-medium`, `noise-high`;
- dieci frasi per condizione: cinque fisse e cinque holdout;
- stesso microfono, guadagno, distanza e orientamento dentro una sessione;
- circa un secondo di solo fondo prima e dopo ogni frase;
- raw PCM16 mono a 16 kHz, mai sovrascritto;
- clipping massimo per file: 0,1%; l'obiettivo pratico resta zero.

Sono quindi **40 nuove take**, che si aggiungono alle registrazioni v2 e ai 60
file HF controllati. Tastiera esclusa. Un secondo parlante o dispositivo potrà
essere aggiunto soltanto se un candidato supera i primi gate.

## Comandi

Non occorre impostare variabili. Il primo comando crea automaticamente una
sessione con data/ora locale `gg/mm/aaaa HH:mm:ss`; gli altri tre riutilizzano
la stessa sessione. Il percorso usa uno slug sicuro, mentre i metadati conservano
il formato europeo a 24 ore. Parlante, device ID e unico microfono disponibile
sono già fissati nello script.

Eseguire nell'ordine:

```bash
bench/record_mic_step2.sh quiet
bench/record_mic_step2.sh noise-low
bench/record_mic_step2.sh noise-medium
bench/record_mic_step2.sh noise-high
```

Se un'invocazione viene interrotta, ripetere lo stesso comando aggiungendo
`--resume`. Le coppie complete e coerenti vengono saltate; file parziali o
riferimenti diversi causano un errore esplicito e non vengono sovrascritti.

Al termine delle quattro condizioni, generare manifest e statistiche locali:

```bash
bench/build_mic_step2_manifest.sh runtime/mic-step2-corpus.tsv
bench/run_mic_comparison.sh runtime/mic-step2-baseline \
  --manifest runtime/mic-step2-corpus.tsv \
  --binary target/release/grunt-bone-rs
```

Il builder rifiuta un corpus senza un gruppo completo, una condizione
mancante, riferimenti diversi dalla lista, formato errato, sample non finiti o
clipping oltre 0,1%. Produce anche `runtime/mic-step2-corpus.stats.tsv` e
`runtime/mic-step2-corpus.summary.tsv` per controllare durata, picco, RMS,
offset DC e clipping per condizione.

## Revisione umana prima della baseline

Ascoltare almeno tutte le take con clipping o picchi anomali e una take per
frase/condizione. Verificare che la frase pronunciata coincida con il TXT, che
le pause naturali siano presenti e che il livello di rumore resti stabile.
Annotare eventuali take escluse o rifatte nel changelog: take diverse non sono
un confronto A/B e non vanno attribuite al denoiser.

## Corpus pubblico controllato di supporto

Le take reali restano il gate principale per il comportamento dell'app. Per
aggiungere parlanti e coppie con SNR esatto senza scaricare repository o dataset
da centinaia di GB, il laboratorio può preparare 60 WAV locali:

```bash
bench/prepare_hf_noise_corpus.sh bench/samples/mic/support-hf-v2
bench/run_mic_comparison.sh runtime/mic-step2-hf \
  --manifest bench/samples/mic/support-hf-v2/manifest.tsv \
  --binary target/release/grunt-bone-rs
```

La selezione usa 15 parlanti distinti di FLEURS italiano `validation`, divisi
localmente in 10 dev e 5 holdout, e solo rumori MUSAN `free-sound` public domain.
Ogni voce è conservata clean e miscelata con lo stesso rumore stazionario a
20/10/5 dB SNR. Revisioni, seed, licenze e sorgente di ogni mix sono salvati
nell'output. `uv`/Python/Hugging Face sono dipendenze opzionali del laboratorio,
mai dell'eseguibile o dell'installazione utente.

Fonti verificate:

- FLEURS: <https://huggingface.co/datasets/google/fleurs>;
- MUSAN su Hugging Face: <https://huggingface.co/datasets/corypaik/musan>;
- licenza ufficiale MUSAN/OpenSLR: <https://www.openslr.org/17/>;
- DNS Challenge, escluso qui per dimensione: <https://github.com/microsoft/DNS-Challenge>.
