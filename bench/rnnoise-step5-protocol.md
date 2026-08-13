# Step 5 — protocollo RNNoise 48 kHz

Stato: preparazione tecnica completata; bake-off bloccato soltanto dalle nuove
take native a 48 kHz. Non usare come input WAV a 16 kHz ricampionati verso
l'alto.

## Candidato e fonti bloccate

- algoritmo di riferimento: [Xiph RNNoise](https://github.com/xiph/rnnoise),
  commit osservato `70f1d256acd4b34a572f999a05c87bf00b67730d`, licenza
  BSD-3-Clause, frame mono PCM16 a 48 kHz;
- spike Rust: [`nnnoiseless`](https://github.com/jneem/nnnoiseless) `0.5.2`,
  tag annotato `v0.5.2`, commit
  `924a2dd143ccad7bce9e5bda061b60ca32911a67`, BSD-3-Clause;
- archivio crates.io `nnnoiseless-0.5.2.crate`: SHA-256
  `805d5964d1e7a0006a7fdced7dae75084d66d18b35f1dfe81bd76929b1f8da0c`;
- pesi incorporati `src/weights.rnn`, 87.521 byte: SHA-256
  `e6de5fbfadf7ec91d1b24d6a6ccfd0290cb4d8bf555c5eab3ce41506f67a58b1`;
- lock completo dello spike: `bench/rnnoise-spike/Cargo.lock`.

`rnnoise-c 0.2.1` e `rnnoise-sys 0.1.3` non sono stati scelti: i rispettivi
pacchetti si dichiarano deprecati a favore di `nnnoiseless` e richiederebbero
una toolchain C/libclang. Il port scelto è puro Rust, incorpora il modello e,
con le feature predefinite disattivate, non include CLI, training, HDF5, C API
o `libc` propri. Il codice attivo del crate contiene un solo blocco `unsafe`,
limitato alla reinterpretazione senza copia di byte `u8` come `i8`; la C API
unsafe non viene compilata. `cargo tree -d` non rileva versioni duplicate nello
spike.

Limite da tenere esplicito: la release 0.5.2 aggiorna soltanto la compatibilità
dei test; il changelog attribuisce i pesi incorporati a RNNoise dal 2022. Il
port non va quindi assunto equivalente al modello Xiph più recente. Se supera
i gate è il candidato standalone a ROI più alto; se fallisce di poco, prima di
scartare l'intera famiglia va misurato anche l'upstream Xiph corrente in un
laboratorio isolato.

## Raccolta nativa

Il comando `capture --raw-48k` rifiuta lo stream prima della take se CPAL non
ha aperto esattamente 48.000 Hz. Il percorso STT normale resta a 16 kHz.

Eseguire, nell'ordine:

```bash
bench/record_mic_step5.sh quiet
bench/record_mic_step5.sh noise-low
bench/record_mic_step5.sh noise-medium
bench/record_mic_step5.sh noise-high
```

In caso di interruzione, ripetere soltanto il comando corrente aggiungendo
`--resume`. Lo script mostra tutte le dieci frasi, apre il microfono solo dopo
Invio, lo chiude al termine di ogni take e valida PCM16/mono/48 kHz, riferimenti
e clipping massimo complessivo dello 0,1%. La destinazione è
`bench/samples/mic/v4/raw-48k/<sessione>/anonymous-01/onboard/`.

## Generazione offline

Dopo una sessione completa:

```bash
cargo run --release --manifest-path bench/rnnoise-spike/Cargo.toml -- \
  bench/samples/mic/v4/raw-48k/<sessione>/anonymous-01/onboard \
  runtime/mic-step5-rnnoise-<sessione>
```

Lo spike rifiuta overwrite e input diversi da PCM16 mono 48 kHz, richiede una
trascrizione TXT per ogni WAV, azzera soltanto la coda dell'ultimo frame
parziale e conserva la lunghezza. Produce:

- `raw-16k`: baseline della stessa cattura, ricampionata per Parakeet;
- `rnnoise-48k`: uscita RNNoise utile all'ascolto e ai controlli di formato;
- `rnnoise-16k`: stessa uscita ricampionata per Parakeet.

Gli originali non vengono modificati.

## Gate prima dell'integrazione

1. Due generazioni RNNoise devono essere bit-identiche.
2. Due run ASR per raw, cleaner 9 dB e RNNoise devono essere riproducibili.
3. Nessuna regressione sul quiet; miglioramento utile su rumore stazionario
   medio/alto rispetto sia a raw sia al cleaner 9 dB.
4. Confronto percettivo cieco a volume abbinato su casi informativi.
5. RTF, cold start, RAM, incremento del binario e dipendenze dinamiche entro i
   budget comuni di `plan-noise.md`.
6. Integrazione in-process prima del resampling soltanto se tutti i gate
   passano; reset per utterance, coda parziale e fallback devono avere test
   dedicati.

Qualunque esito va registrato in `bench/mic-results.tsv`, `CHANGELOG.md` e con
un commit locale; nessun push.

## Esito del 4 agosto 2026

La sessione `20260804-170246` contiene 40 take native. La prima take `quiet`
ha un transiente saturo limitato a 0,041–0,335 s ed è stata esclusa senza
modificare l'originale. Le altre 39 coprono 465,920 s e hanno zero clipping.

Due generazioni complete sono bit-identiche. RTF dello spike, inclusi lettura,
RNNoise, due ricampionamenti e scrittura di tre output: 0,004966 e 0,005088.
Due run ASR per metodo hanno prodotto metriche identiche:

| Scenario | Raw micro-WER | 9 dB micro-WER | RNNoise micro-WER |
| --- | ---: | ---: | ---: |
| quiet (9) | 6,19% | 7,08% | **4,42%** |
| noise-low (10) | **7,20%** | 8,80% | 8,80% |
| noise-medium (10) | **19,20%** | 20,80% | **19,20%** |
| noise-high (10) | 24,00% | **23,20%** | 52,80% |
| complessivo (39) | **14,34%** | 15,16% | 21,72% |

Decisione: `discard` per l'integrazione prodotto. Il miglioramento `quiet` non
compensa la perdita di voce ad alto rumore, né giustifica una politica di
selezione fragile. Restano due coppie cieche a volume abbinato in
`runtime/mic-step5-rnnoise-20260804/blind-round-1/` per descrivere gli artefatti,
ma il loro esito non può promuovere il candidato.

Ascolto cieco completato: sul `quiet/it_05` l'utente ha preferito `09-B`, cioè
RNNoise, rispetto al raw. Sul `noise-high/it_07` ha preferito `10-B`, cioè il
cleaner stazionario 9 dB, perché conserva leggermente più audio della voce pur
lasciando un po' di rumore. L'esito percettivo conferma la stessa interazione
vista nel WER: RNNoise è efficace sul fondo leggero ma sopprime informazione
vocale quando il rumore cresce. La decisione resta `discard`.
