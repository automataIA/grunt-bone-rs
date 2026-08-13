# Piano operativo per la riduzione del rumore del microfono

Documento di continuità tra sessioni per scegliere, integrare e verificare la
riduzione del **rumore bianco o stazionario** in `grunt-bone-rs`. Gli step sono
ordinati per ROI atteso decrescente. Ogni step successivo è condizionato ai gate
dei precedenti: non va implementato soltanto perché compare nel piano.

## Obiettivo di prodotto

Migliorare la qualità percepita e la trascrizione in presenza di rumore bianco,
fruscio o ventola costante, senza peggiorare la voce pulita e senza compromettere
l'esperienza installa-e-usa.

Vincoli non negoziabili:

- applicazione locale e rispettosa della privacy;
- distribuzione Linux portabile fra più distro;
- un singolo eseguibile o bundle ufficiale autosufficiente;
- nessun repository, ambiente Python, plugin LADSPA, microfono virtuale o
  servizio che l'utente debba configurare;
- un eventuale modello può essere incorporato oppure scaricato automaticamente
  dall'app come già avviene per Parakeet, ma mai installato manualmente;
- comportamento predefinito sicuro sull'audio pulito;
- originali WAV/TXT sempre conservati e mai sovrascritti;
- nessun `git push`;
- un commit locale di sicurezza/ripristino per ogni step concluso e testato;
- ogni prova riuscita, fallita o scartata deve essere descritta in
  `CHANGELOG.md` e registrata, quando produce metriche, in
  `bench/mic-results.tsv`.

La tastiera non è un obiettivo di questo piano. Può restare nel benchmark come
guardrail contro regressioni, ma non determina la scelta del denoiser.

## Stato iniziale verificato

### Pipeline

- Cattura tramite CPAL/PulseAudio, downmix mono e resampling a 16 kHz.
- Warm-up iniziale di 300 ms prima di conservare i campioni.
- ASR principale: Parakeet int8 tramite `transcribe-rs`/ONNX Runtime.
- Cleaner esistente: riduzione spettrale stazionaria in puro Rust, comando
  `clean-noise`, preset predefinito 9 dB.
- Il cleaner 9 dB non è attivo automaticamente durante la trascrizione.

### Baseline numeriche da preservare

| Corpus/configurazione | Risultato di riferimento |
| --- | --- |
| Storico pulito, pipeline normale | macro-WER 6,90% |
| Microfono v2 `quiet`, raw | micro-WER 1,59% |
| Microfono v2 `fan`, raw | micro-WER 7,94% |
| Microfono v2 `keyboard`, raw | micro-WER 3,17% |
| Microfono v2 totale, raw | macro-WER 4,28%; micro-WER 4,23% |
| v2 `quiet` + `fan`, raw | macro-WER 4,82%; micro-WER 4,76% |
| v2 `quiet` + `fan`, cleaner 9 dB | macro-WER 3,98%; micro-WER 3,97% |
| Costo cleaner 9 dB | circa 12 ms per 9,899 s; RTF 0,0012 |

Il cleaner 9 dB è stato preferito dall'utente all'ascolto rispetto a 3 e 6 dB.
Applicato sempre prima dell'ASR, però, ha peggiorato il corpus storico pulito da
6,90% a 7,90% macro-WER. Questa regressione è un gate, non un dettaglio da
mediare con i miglioramenti sul rumore.

### Esperimenti già conclusi: non ripeterli senza una nuova ipotesi

- [x] Correzione del formato I32 e preferenza PulseAudio.
- [x] Warm-up PipeWire/PulseAudio da 300 ms: riuscito, clipping iniziale rimosso.
- [x] High-pass 80 Hz: scartato per regressione del corpus pulito.
- [x] WebRTC NS/Sonora: scartato per regressione e costo maggiore.
- [x] Riduzione stazionaria 3/6/9 dB: 9 dB scelto all'ascolto.
- [x] Cleaner 9 dB sempre attivo: scartato per regressione pulita.
- [x] Gate automatico RMS/spectral-flatness: scartato; distribuzioni sovrapposte.
- [x] Maschera di protezione della voce: scartata; nessun guadagno complessivo.
- [x] Pipeline esterna DeepFilterNet/PipeWire: scartata come UX di prodotto.
- [x] AGC/normalizzazione: non applicati; amplificherebbero anche il rumore.

Fonti locali autorevoli per questi risultati:

- `CHANGELOG.md`, sezione “Esperimenti di pulizia del microfono”;
- `bench/mic-results.tsv`, righe `m1`–`m9`;
- `src/noise_reduction.rs`;
- `clean-mico.md` e `report-noise.md` come materiale di ricerca, non come fonte
  delle metriche già misurate.

## Gate comuni a ogni candidato

Un candidato non può essere promosso soltanto perché il rumore è meno udibile.
Deve superare tutti i gate applicabili.

### Qualità ASR

- [ ] Due run consecutivi producono risultati identici o differenze spiegate.
- [ ] Nessuna regressione del macro-WER storico pulito rispetto a 6,90%.
- [ ] Nessuna regressione rilevante in `quiet`.
- [ ] Miglioramento del sottoinsieme `quiet` + `fan` rispetto al raw.
- [ ] Per sostituire il cleaner esplicito, micro-WER `quiet` + `fan` inferiore al
      3,97% del preset 9 dB.
- [ ] `keyboard` non peggiora in modo grave, pur non essendo un obiettivo.

### Qualità percepita

- [ ] Confronto in cuffia a volume abbinato, senza conoscere il nome del metodo.
- [ ] Valutati almeno: rumore residuo, naturalezza della voce, consonanti perse,
      pumping, suono metallico/musical noise e fatica d'ascolto.
- [ ] Inclusi sempre raw e cleaner 9 dB come controlli.
- [ ] Annotate in changelog sia la preferenza sia eventuali artefatti.

### Prestazioni e portabilità

- [ ] RTF del solo preprocessing misurato su CPU.
- [ ] Tempo di avvio/cold start misurato separatamente.
- [ ] Memoria di picco e incremento del pacchetto annotati.
- [ ] Nessuna dipendenza runtime che richieda installazione manuale.
- [ ] Nessun flag `target-cpu=native` nel binario distribuito.
- [ ] Build standard e `--no-default-features` ancora funzionanti.
- [ ] Il percorso senza denoiser continua a funzionare come fallback.
- [ ] Verifica su almeno due ambienti Linux prima della promozione a prodotto.

### Criterio di arresto anticipato

Interrompere e classificare `discard` appena una regressione pulita è confermata
due volte, oppure quando il candidato viola il requisito standalone. Non spendere
tempo in UI, streaming o ottimizzazione di un algoritmo che non supera il test
offline end-to-end.

## Step 1 — Congelare e automatizzare il confronto comune

**ROI: massimo. Stato: completato con successo.** Riduce il rischio di prendere decisioni
su comandi manuali, corpus diversi o metriche non confrontabili.

### Sotto-step

- [x] Definire un manifest dei corpus con distinzione esplicita fra:
      storico pulito, v2 `quiet`, v2 `fan`, v2 `keyboard` e futuri sample.
- [x] Conservare per ogni WAV: riferimento TXT, scenario, sessione, dispositivo,
      parlante anonimo, sample rate e durata.
- [x] Creare o estendere uno script che esegua raw e candidate sulla stessa lista.
- [x] Salvare output derivati in cartelle nuove; vietare overwrite degli originali.
- [x] Produrre in un'unica esecuzione macro-WER, micro-WER, clipping,
      preprocessing RTF e risultato per scenario.
- [x] Aggiungere controllo di sample count, sample non finiti e formato WAV.
- [x] Preparare una piccola playlist/lista per il confronto d'ascolto cieco.
- [x] Eseguire due volte la baseline e verificare la riproducibilità.

### Test dello step

- [x] I risultati raw coincidono con le baseline riportate sopra.
- [x] Un output mancante o corrotto fa fallire chiaramente lo script.
- [x] Lo script rifiuta di sovrascrivere raw o output esistenti.
- [x] `cargo fmt --check`.
- [x] `cargo check --all-targets`.
- [x] `cargo clippy --all-targets -- -D warnings`.
- [x] `cargo test`.
- [x] Matrice `--no-default-features` se viene toccato codice Rust.

### Chiusura

- [x] Annotare risultato e comandi in `CHANGELOG.md`.
- [x] Aggiornare `bench/mic-results.tsv` se cambiano metriche o baseline.
- [x] Marcare qui lo step come riuscito, fallito o parziale.
- [x] Commit locale dedicato, senza includere file utente non pertinenti.
- [x] Nessun push.

## Step 2 — Espandere il corpus mirato al rumore bianco

**ROI: molto alto. Stato: completato tecnicamente e valutato qualitativamente;
resta la verifica parola-per-parola dei riferimenti. Dipende dallo Step 1.** Il corpus ampliato è sufficiente per
respingere il cleaner 9 dB come default automatico: aiuta alcuni scenari ma
peggiora rumore basso/alto reale e audio storico pulito.

### Fase 2A completata: infrastruttura e corpus pubblico controllato

Ipotesi verificata: coppie generate dallo stesso parlato a SNR noto rendono
visibili regressioni che la sola media globale nasconde. Configurazione e gate
sono congelati in `bench/mic-step2-protocol.md`.

- [x] Definite dieci frasi per le take reali, cinque fisse e cinque holdout.
- [x] Aggiunto recorder sequenziale anti-overwrite con ripresa sicura dopo
      interruzione e chiusura del microfono fra le take.
- [x] Aggiunto builder che richiede un nuovo gruppo completo da 40 take e
      produce manifest, statistiche e breakdown per sessione/dispositivo.
- [x] Verificati formato, non-finiti, clipping, durata, picco, RMS e offset DC.
- [x] Verificate fonti/licenze e bloccate revisioni di FLEURS italiano e MUSAN.
- [x] Generati localmente 60 WAV controllati da 15 parlanti distinti: clean e
      lo stesso rumore stazionario a 20/10/5 dB SNR, con 10 dev e 5 holdout.
- [x] Eseguite due baseline raw e due 9 dB identiche sul corpus combinato da 90
      file; il cleaner non supera i gate per il default automatico.
- [x] Python, `uv` e Hugging Face confinati al laboratorio; nessuna dipendenza
      runtime o installazione aggiunta al prodotto.
- [x] Registrate le 40 nuove take reali; insieme alla v2 costituiscono la
      seconda sessione/posizione richiesta dal corpus pragmatico.
- [x] Eseguite due baseline raw e due 9 dB identiche sul corpus finale da 130
      file / 1.844,0 s; risultati reali e aggregati registrati come `m14`–`m15`.
- [x] Ascoltata dall'utente una selezione rappresentativa raw/9 dB: suono più
      pulito, voce sempre chiara e sottofondo percepibile soltanto ad alto rumore.
- [x] Torneo cieco round 1: 9 dB preferito a raw in 2/2 take reali (rumore
      basso e medio) per la maggiore pulizia, indipendentemente dal delta WER.
- [x] Torneo cieco round 2: pareggio 1–1 fra 9 dB e raw su rumore alto e quiet;
      cumulativo dopo quattro match 9 dB 3 – raw 1.
- [x] Torneo cieco round 3: pareggio 1–1; 9 dB scelto ad alto rumore, raw scelto
      a basso rumore per la voce più vivida; cumulativo 9 dB 4 – raw 2.
- [x] Torneo cieco finale: 9 dB scelto in entrambi i match; risultato conclusivo
      **9 dB 6 – raw 2**. Confermato come preset esplicito, non default automatico.

Il primo caricamento HF in streaming si è bloccato sugli shard remoti ed è stato
registrato come fallito; il download mirato con `huggingface_hub` e revisioni
bloccate è riuscito. DNS5 è stato escluso per dimensione e DEMAND per termini di
licenza non uniformi nelle fonti consultate.

### Dataset minimo incrementale

- [x] Registrare sessioni `quiet` e `stationary-noise`; la tastiera è facoltativa.
- [x] Separare almeno tre livelli: basso, medio e alto ma senza clipping.
- [x] Usare almeno due sessioni o posizioni differenti: v2 più v3 reale.
- [ ] Se possibile, includere 2–3 parlanti e 2–3 dispositivi/microfoni.
- [x] Riutilizzare frasi fisse per il confronto e aggiungere frasi mai usate per
      la selezione dei parametri.
- [x] Conservare pause iniziali/finali naturali utili a stimare il fondo.
- [x] Registrare sempre raw; generare le versioni pulite successivamente.
- [x] Non attribuire al codice differenze fra take differenti.

Target iniziale pragmatico: 50–100 frasi totali, non dataset da terabyte. Si
espande ulteriormente soltanto se gli intervalli o gli errori non permettono di
distinguere i candidati.

### Test e gate dello step

- [x] PCM mono 16 kHz per il corpus ASR corrente, salvo copia raw pre-resampling
      esplicitamente destinata a modelli 48 kHz.
- [x] Zero sample non finiti e clipping reale entro il limite concordato.
- [ ] Trascrizioni TXT revisionate manualmente all'ascolto; lo script ha
      verificato i riferimenti prescritti, non le parole effettivamente pronunciate.
- [x] Distribuzione di RMS/picco e durata controllata per scenario.
- [x] Baseline Parakeet eseguita due volte.
- [x] Risultati suddivisi per sessione/dispositivo, non soltanto media globale.

### Chiusura

- [x] Documentare quantità, dispositivi, limiti e baseline in `CHANGELOG.md`.
- [x] Aggiornare `bench/mic-results.tsv` o un manifest versionato equivalente.
- [x] Commit locale dedicato dei soli script/metadati versionabili; i WAV possono
      restare locali e ignorati da Git.
- [x] Nessun push.

## Step 3 — Migliorare l'UX del cleaner 9 dB già validato

**ROI: alto e rischio basso. Stato: completato con successo.** Non cambia il
default STT e rende accessibile il risultato già preferito dall'utente.

### Sotto-step

- [x] Decidere il punto UX minimo: impostazione opt-in nelle Settings, mai
      attivazione invisibile.
- [x] Mantenere 9 dB come preset singolo iniziale; evitare una UI piena di valori.
- [x] Mostrare chiaramente che l'opzione agisce sul microfono prima dello STT;
      il comando offline continua a mostrare input/output separati.
- [x] Vietare input=output e overwrite nel comando che produce un nuovo WAV.
- [x] Conservare sempre la registrazione originale: il cleaner restituisce un
      buffer separato e non modifica i campioni catturati.
- [x] In caso di errore, restituire l'audio originale e un messaggio utile.
- [x] Non aggiungere plugin, servizi o configurazioni di sistema.

### Test e gate dello step

- [x] Test unitari su input vuoto, non finito, limite dB e conservazione lunghezza.
- [x] Test CLI di anti-overwrite; checkbox UI verificata staticamente e compilata.
- [x] Benchmark invariato rispetto al cleaner 9 dB già validato: lo smoke output
      è bit-per-bit identico al candidato Step 1 e RTF 0,0013.
- [x] Il percorso di trascrizione predefinito resta bit-per-bit o funzionalmente
      invariato.
- [x] Quality gate Rust completo e prova dei binari release standard/headless.

### Chiusura

- [x] Documentare successo/fallimento in `CHANGELOG.md`.
- [x] Commit locale dedicato e reversibile.
- [x] Nessun push.

## Step 4 — Bake-off offline DPDFNet 16 kHz

**ROI: medio-alto, rischio medio. Stato: Fase A conclusa, candidato scartato.**
Il modello ONNX nativo a 16 kHz è tecnicamente compatibile con la pipeline, ma
entrambe le configurazioni provate hanno fallito il guardrail sul parlato pulito;
la Fase B non deve essere avviata.

Fatti da riconfermare prima dell'implementazione:

- repository ufficiale: `https://github.com/ceva-ip/DPDFNet`;
- licenza del codice: Apache-2.0;
- modello ONNX baseline 16 kHz: circa 8,3 MB, 2,31 M parametri;
- progetto e tooling recenti: trattare la maturità come rischio;
- verificare separatamente licenza e redistribuibilità esatta dei pesi scelti.

### Fase A: spike di laboratorio

- [x] Bloccare commit/tag e checksum del modello testato.
- [x] Verificare licenza di codice, pesi e dati di training pubblicati: codice e
      model card dichiarano Apache-2.0, ma FSD50K include licenze non commerciali
      e la provenienza commerciale dei pesi resta da chiarire con l'upstream.
- [x] Verificare operatori, input/output, stato ricorrente e preprocessing ONNX.
- [x] Generare offline output per tutti i 130 file senza cambiare l'app.
- [x] Usare Python o tool upstream soltanto nel laboratorio, mai come soluzione
      distribuita all'utente.
- [x] Misurare WER e RTF contro raw e cleaner 9 dB in due run riproducibili.
- [x] Arrestare prima dell'ascolto: il candidato ha già fallito il gate pulito e
      non può essere promosso indipendentemente dalla preferenza percettiva.

### Gate A

- [x] Verificato, **gate fallito**: ~~nessuna regressione pulita~~. Macro-WER
      storico 8,55% full e 7,98% con limite 9 dB contro 6,90% raw.
- [x] Verificato, **gate fallito**: ~~migliora almeno una classe di rumore bianco rilevante~~.
      Migliora alcuni controlli sintetici/v2, ma peggiora tutte le take reali
      low/medium/high.
- [x] Verificato, **gate fallito**: ~~prestazione competitiva con il cleaner 9 dB~~.
      Costo circa 27 volte maggiore e nessun vantaggio end-to-end che superi i
      guardrail.
- [ ] ~~Valutare artefatti percettivi gravi o perdita di consonanti.~~ Saltato:
      il criterio di arresto anticipato era già scattato.

Se un gate fallisce: registrare `discard`, conservare risultati e non iniziare
l'integrazione Rust.

### ~~Fase B: integrazione Rust isolata~~ — non avviata dopo il fallimento del Gate A

- [ ] ~~Creare un adapter interno indipendente da ONNX Runtime.~~
- [ ] ~~Valutare il riuso del runtime esistente ed evitare un secondo runtime ML.~~
- [ ] ~~Incorporare il modello o predisporne il download automatico verificato.~~
- [ ] ~~Garantire che l'utente non debba eseguire comandi di installazione.~~
- [ ] ~~Mantenere il candidato disattivato per default durante il bake-off.~~
- [ ] ~~Testare inizializzazione, reset e segmenti non multipli del frame.~~
- [ ] ~~Misurare dimensione release, memoria, cold start e RTF nell'app.~~

### ~~Gate B di promozione~~ — non applicabile

- [ ] ~~Superare tutti i gate comuni.~~
- [ ] ~~Verificare la build CPU standalone su almeno due distro Linux.~~
- [ ] ~~Giustificare l'incremento del pacchetto, con obiettivo iniziale <20 MB.~~
- [ ] ~~Verificare il fallback senza denoiser.~~
- [ ] ~~Escludere regressioni della UX di primo avvio.~~

### Chiusura

- [x] Una voce changelog per la Fase A, anche se fallita.
- [ ] ~~Una seconda voce changelog per la Fase B.~~ Non necessaria: Fase B non
      avviata per arresto anticipato.
- [x] Una riga `keep` o `discard` in `bench/mic-results.tsv` per ogni configurazione.
- [x] Commit locale al termine di ciascuna fase conclusa e testata.
- [x] Rimuovere dipendenze/codice sperimentale dal prodotto se scartati, mantenendo
      soltanto lo script di laboratorio, metriche e
      motivazione nel commit di chiusura.
- [x] Nessun push.

## Step 5 — Bake-off RNNoise a 48 kHz

**ROI: medio. Eseguire se DPDFNet viene scartato o non domina il cleaner 9 dB.**
RNNoise è più maturo, ma richiede di intervenire prima del resampling corrente.

Fatti da riconfermare:

- repository ufficiale: `https://github.com/xiph/rnnoise`;
- licenza BSD-3-Clause;
- input ufficiale mono PCM 16-bit a 48 kHz;
- build C/FFI e pesi da rendere riproducibili senza download impliciti durante
  l'installazione dell'utente;
- evitare `-march=native`; usare dispatch runtime o baseline CPU portabile.

### Sotto-step

- [x] Verificare crate/FFI disponibili, manutenzione, unsafe e licenze transitive:
      scelto per lo spike `nnnoiseless 0.5.2` puro Rust; binding C deprecati.
- [x] Bloccare versione e checksum dei pesi nel lock e in
      `bench/rnnoise-step5-protocol.md`.
- [x] Predisporre una modalità benchmark che conservi PCM16 mono nativo a
      48 kHz senza cambiare il percorso STT normale.
- [x] Conservare campioni raw a 48 kHz prima del resampling: 40 take acquisite;
      `quiet/it_01` esclusa dal gate per un transiente saturo nei primi
      0,041–0,335 s, le altre 39 hanno zero clipping.
- [x] Predisporre recorder sequenziale, resume, anti-overwrite e validazione
      automatica per le 40 nuove take native.
- [x] Eseguire prima un confronto offline sul corpus pertinente: due generazioni
      bit-identiche e due run ASR identiche su 39 take native.
- [x] Non giudicare RNNoise solo su WAV 16 kHz ricampionati verso 48 kHz.
- [ ] ~~Se passa offline, integrare prima del resampling a 16 kHz.~~ Non
      applicabile: il gate offline è fallito.
- [x] Verificare nello spike frame parziali, reset per file, input errato,
      anti-overwrite e output finito; quattro test passano.
- [ ] ~~Verificare reset, errori e fallback nell'integrazione prodotto.~~ Non
      applicabile dopo lo scarto offline.
- [x] Misurare build, dimensione, RTF e dipendenze dinamiche del laboratorio:
      RTF 0,004966–0,005088, binario 3.203.664 byte, solo glibc/libm/libgcc.
- [ ] ~~Misurare memoria/cold start e incremento del binario prodotto.~~ Fermato
      prima dell'integrazione per arresto anticipato.

### Gate e chiusura

- [x] Verificati i gate offline applicabili: output valido e riproducibile, ma
      **gate qualità fallito**. Micro-WER complessivo raw/9 dB/RNNoise
      14,34%/15,16%/**21,72%**; ad alto rumore 24,00%/23,20%/**52,80%**.
- [x] Verificato, **gate fallito**: ~~deve battere o completare DPDFNet/9 dB~~,
      ~~non soltanto “funzionare”~~. Il vantaggio `quiet` (4,42%) non compensa la
      perdita di voce ad alto rumore e richiederebbe una politica fragile.
- [x] Confronto percettivo cieco diagnostico a volume abbinato completato:
      RNNoise preferito al raw nel `quiet`; ad alto rumore il cleaner 9 dB è
      preferito perché preserva leggermente più voce, pur lasciando del fondo.
      Conferma lo scarto RNNoise e caratterizza il fallimento.
- [x] Changelog e `mic-results.tsv` aggiornati anche in caso di scarto.
- [x] Commit locale dedicato per fase testata.
- [x] Nessun push.

## Step 6 — Bake-off DeepFilterNet3 in-process

**ROI: medio-basso. Stato: spike offline concluso, candidato scartato.** Era
compatibile con una soluzione standalone Rust, ma ha fallito il guardrail sul
parlato pulito prima di giustificare la complessità del secondo runtime ML.

Fatti da riconfermare:

- repository ufficiale: `https://github.com/Rikorose/DeepFilterNet`;
- codice dual-license MIT/Apache-2.0;
- modello full-band nativo a 48 kHz;
- crate `deep_filter` con backend `tract` e modello incorporabile;
- compatibilità dei pesi e loro licenza/redistribuzione;
- costo della duplicazione ONNX Runtime + tract nel binario attuale.

### Sotto-step

- [x] Verificate dipendenze, MSRV 1.70, unsafe, manutenzione e licenze; restano
      una cautela sulla licenza separata dei pesi e problemi di qualità upstream.
- [x] Spike offline sullo stesso corpus 48 kHz usato per RNNoise, più guardrail
      sul corpus completo da 130 file.
- [ ] ~~Confronto raw/9 dB/DPDFNet/RNNoise a volume abbinato.~~ Saltato: il gate
      pulito numerico è fallito due volte prima dell'ascolto.
- [ ] ~~Integrare soltanto se domina chiaramente i candidati più semplici.~~ Non
      applicabile: non domina raw e regredisce il pulito.
- [x] Laboratorio in-process Rust/tract con modello incorporato; nessun
      LADSPA/PipeWire, Python o servizio esterno aggiunto al prodotto.
- [x] Misurati duplicati Cargo, compile time, binario laboratorio, RAM, RTF e
      costo di caricamento; incremento del prodotto fermato prima dell'integrazione.
- [ ] ~~Provare build standard, headless e distro matrix del candidato.~~ Non
      applicabile dopo l'arresto anticipato; il prodotto resta invariato.

### Gate e chiusura

- [x] Gate offline applicabili verificati: **falliti** per macro-WER storico
      8,29% contro 6,90% raw e micro-WER totale 10,46% contro 8,62% raw.
- [x] Verificato, **gate fallito**: ~~beneficio sufficiente a giustificare il
      secondo runtime e il percorso 48 kHz~~.
- [x] Changelog e risultati aggiornati anche in caso di scarto.
- [x] Commit locale dedicato.
- [x] Nessun push.

## ~~Step 7 — Politica di attivazione e default~~

**Stato: non applicabile.** ~~Eseguire soltanto dopo che almeno un candidato
supera i gate offline e standalone.~~ Nessuno tra DPDFNet, RNNoise e
DeepFilterNet3 ha superato i gate; il cleaner 9 dB dispone già della politica
opt-in persistente implementata nello Step 3.

### Ordine delle politiche da provare

~~1. opt-in esplicito semplice;~~ già realizzato per il cleaner 9 dB nello Step 3.

~~2. preferenza persistente Off/On con default Off;~~ già realizzata nello Step 3.

~~3. suggerimento non invasivo basato su evidenza, sempre annullabile;~~ nessun
nuovo candidato supera i gate.

~~4. default On soltanto dopo non-regressione su corpus ampio e multi-dispositivo;~~
vietato dalle regressioni misurate.

~~5. gate automatico per segmento soltanto con classificatore validato.~~ Non
giustificato; RMS/flatness hanno già fallito e non esiste un nuovo classificatore.

### Checklist

- [ ] ~~Definire nuovi `Off`, `Standard` e fallback.~~ Nessun candidato promosso;
      Off/On 9 dB esistono già.
- [ ] ~~Cambiare il percorso raw quando Off o aggiungere doppio processing.~~
      Vietato e non necessario: il percorso corrente resta intatto.
- [ ] ~~Testare lifecycle, parziali/finali e cold start del nuovo candidato.~~
      Non applicabile senza candidato.
- [ ] ~~Misurare user correction rate per la nuova politica.~~ Non esiste ancora
      telemetria locale sufficiente né una politica da confrontare.
- [ ] ~~Aggiungere un nuovo rollback.~~ La preferenza 9 dB è già disattivabile
      immediatamente senza reinstallazione.

### Gate e chiusura

- [ ] ~~La nuova politica batte sempre-on e raw senza regressione pulita.~~ Gate
      non raggiunto da alcun candidato.
- [ ] ~~Aggiungere una nuova UX e un nuovo risultato numerico.~~ Non applicabile;
      resta valida l'UX opt-in dello Step 3.
- [x] Decisione di non procedere documentata nel changelog e nel piano.
- [x] Commit locale dedicato e nessun push.

## Step 8 — Hardening della distribuzione Linux

**ROI: necessario prima del rilascio. Stato: in corso per il cleaner 9 dB
opt-in già promosso; i test su una seconda distro/macchina restano esterni.**

### Checklist

- [ ] Matrice CI predisposta: build/audit su Ubuntu 22.04 e runtime dello stesso
      artifact su Ubuntu 24.04; resta aperta finché non viene eseguita realmente
      (nessun push autorizzato in questa sessione).
- [x] Ispezionare `ldd` e documentare le librerie di sistema inevitabili della UI.
- [x] Verificare artifact CPU senza CUDA/Vulkan obbligatori.
- [ ] Verificare x86-64 baseline senza istruzioni CPU non dichiarate; nessun
      `target-cpu=native` è configurato, ma manca una prova su CPU più vecchia.
- [x] Supporto ARM64 deciso esplicitamente: non promesso né pubblicato finché
      non esistono build e test runtime nativi dedicati.
- [x] Download Parakeet predefinito atomico con SHA-256 bloccato e tre tentativi;
      archivio/staging temporanei non possono apparire come modello installato.
- [ ] ~~Applicare checksum e retry equivalenti anche al modello Whisper opzionale
      delle build GPU.~~ Non applicabile al prodotto corrente: la funzione di
      download Whisper non è chiamata dal daemon né dal benchmark con path
      esplicito; la feature non è un artifact CI. Un tentativo è stato ritirato
      dopo che i check ne hanno confermato il codice morto.
- [x] Avvio offline dopo il primo download completato: trascrizione release
      riuscita con tutti i proxy HTTP(S) puntati a un endpoint locale chiuso.
- [x] Percorsi dati/config derivati dalle directory utente della piattaforma;
      verificati localmente sotto `~/.local/share` e `~/.config`, UID utente e
      nessun permesso root richiesto.
- [x] Gestione coerente dei failure: modello Parakeet mancante/incompleto viene
      riscaricato in staging; se il cleaner opt-in fallisce, l'STT riceve il raw.
      ~~Un “fallback raw” a un modello STT assente~~ non è tecnicamente una
      trascrizione alternativa e non viene promesso.
- [ ] Test pacchetto pulito in VM/container e su almeno una macchina reale.
- [x] Misurata dimensione CPU locale: 38.386.792 byte installato e 14.770.742
      byte gzip; il pacchetto ufficiale resta quello compilato su Ubuntu 22.04.
- [x] README corretto sulle sole varianti CI reali: CPU e Parakeet CUDA;
      Whisper-Vulkan resta benchmark esplicito, non daemon/artifact automatico.

### Chiusura

- [ ] Changelog con distro testate, limitazioni e fallback.
- [ ] Commit locale dedicato per ogni correzione conclusa e testata.
- [ ] Nessun push.

## Step 9 — Training o fine-tuning personalizzato

**ROI: basso. Stato: rivalutato e ancora differito.** Tre modelli preaddestrati
sono stati valutati correttamente, ma falliscono in modi diversi e non emerge
un singolo errore di prodotto sufficientemente stabile da giustificare training.
Il corpus reale resta inoltre mono-parlante/mono-dispositivo.

Questo step è giustificato soltanto se i candidati falliscono per un pattern
ripetibile del prodotto e se il corpus è abbastanza grande da sostenere una
validazione separata.

- [ ] Formulare l'errore preciso che il training deve correggere.
- [ ] Separare train/dev/test per parlante, dispositivo e sessione.
- [ ] Includere 15–25% di esempi identity/puliti come punto iniziale, poi misurare.
- [ ] Mantenere un holdout mai usato per tuning.
- [ ] Verificare licenze e provenienza di ogni dataset e modello teacher.
- [ ] Usare WER reale di Parakeet come metrica di selezione obbligatoria.
- [ ] Non adottare TF-GridNet/diffusion nel runtime; al massimo come teacher
      offline se legalmente e tecnicamente giustificato.
- [ ] Quantizzare soltanto dopo una baseline float riuscita.
- [ ] Documentare costi, risultati negativi e riproducibilità.
- [ ] Commit locali separati per infrastruttura, modello scelto e integrazione.
- [ ] Nessun push.

## Protocollo obbligatorio di lavoro per ogni sessione

### Ripresa del contesto

- [ ] Leggere questo documento integralmente.
- [ ] Eseguire `git status --short --branch`.
- [ ] Leggere la sezione audio di `CHANGELOG.md`.
- [ ] Leggere `bench/mic-results.tsv`.
- [ ] Controllare gli ultimi commit con `git log --oneline -10`.
- [ ] Identificare lo step in corso e non anticipare quelli condizionati.
- [ ] Preservare modifiche o file non tracciati dell'utente.

### Durante l'esperimento

- [ ] Scrivere prima ipotesi, configurazione e gate.
- [ ] Usare sempre gli stessi input per il confronto A/B.
- [ ] Non sovrascrivere raw o output precedenti.
- [ ] Conservare comando, versione, checksum e parametri.
- [ ] Ripetere almeno due volte i risultati decisivi.
- [ ] Arrestare presto su regressione pulita confermata.

### Prima del commit locale

- [ ] Aggiornare `CHANGELOG.md` con “riuscito”, “fallito” o “scartato” e perché.
- [ ] Aggiornare `bench/mic-results.tsv` con metriche e decisione.
- [ ] Aggiornare le checkbox e lo stato dello step in questo documento.
- [ ] Eseguire i test proporzionati al cambiamento.
- [ ] Controllare `git diff --check`.
- [ ] Controllare `git diff` e `git status`.
- [ ] Mettere in staging soltanto i file dello step corrente.
- [ ] Creare un commit locale descrittivo e reversibile.
- [ ] Non usare comandi distruttivi per ripristinare file dell'utente.
- [ ] Non eseguire `git push`.

Per recuperare uno step usare preferibilmente un nuovo `git revert <commit>`
locale dopo aver identificato esattamente il commit; non riscrivere o cancellare
la cronologia e non usare `git reset --hard`.

## Stato di avanzamento

| Step | Stato | Decisione/nota |
| --- | --- | --- |
| 1. Confronto comune | completed | Manifest, validazione e due run raw/9 dB riproducibili |
| 2. Corpus rumore bianco | completed (technical) | 130 WAV e ascolto cieco 6–2; resta facoltativa la revisione parola-per-parola |
| 3. UX cleaner 9 dB | completed | Opt-in 9 dB prima dello STT, default raw e fallback sicuro |
| 4. DPDFNet 16 kHz | discarded after Phase A | Regressione pulita confermata; nessuna integrazione Rust/prodotto |
| 5. RNNoise 48 kHz | discarded after offline bake-off | Migliora `quiet`, ma perde voce ad alto rumore; ascolto cieco concluso |
| 6. DeepFilterNet3 | discarded after offline bake-off | Regressione pulita confermata; nessuna integrazione prodotto |
| 7. Politica di attivazione | not applicable | Nessun nuovo candidato promosso; opt-in 9 dB già coperto dallo Step 3 |
| 8. Hardening Linux | in progress | Audit CPU/glibc, path utente e download Parakeet robusto; restano seconda distro/CPU e Whisper GPU |
| 9. Training custom | deferred | ROI insufficiente oggi |

## Registro sintetico delle sessioni future

Al termine di ogni sessione aggiungere una riga. Non sostituisce il changelog o
i risultati numerici.

| Data | Step | Esito | Commit locale | Prossima azione |
| --- | --- | --- | --- | --- |
| 2026-08-04 | Piano | Creato piano ROI e gate | `docs: add noise reduction execution plan` | Avviare Step 1 |
| 2026-08-04 | Step 1 | Confronto comune completato e riproducibile | `bench: automate common microphone comparison` | Espandere il corpus nello Step 2 |
| 2026-08-04 | Step 2A | Tooling raccolta + corpus HF controllato completati; Step 2 parziale | `bench: expand stationary-noise corpus` | Registrare una nuova sessione reale da 40 take |
| 2026-08-04 | Step 2A UX | Timestamp europeo automatico e microfono fisso | `bench: simplify Step 2 microphone recording` | Eseguire i quattro comandi di registrazione |
| 2026-08-04 | Step 3 | Cleaner 9 dB integrato opt-in prima dello STT | `feat(audio): add opt-in STT noise reduction` | Verifica manuale UI e seconda distro prima del rilascio |
| 2026-08-04 | Step 8A | Audit riproducibile artifact Linux CPU e guard CI | `ci: audit Linux CPU release portability` | Rendere atomico e verificato il download modello |
| 2026-08-04 | Step 8B | Download Parakeet verificato, ritentabile e atomico | `fix(models): harden first-run Parakeet download` | Test offline e seconda distro; poi hardening Whisper opzionale |
| 2026-08-04 | Step 8C | Baseline glibc visibile/bloccata; ARM64 non promesso | `ci: enforce Linux glibc release baseline` | Eseguire artifact Ubuntu 22.04 su una seconda distro reale |
| 2026-08-04 | Step 8D | Job Ubuntu 24.04 sul medesimo artifact 22.04 predisposto | `ci: test Linux artifact across Ubuntu LTS releases` | Eseguire la CI senza derogare al divieto di push |
| 2026-08-04 | Step 4A | DPDFNet full e 9 dB scartati per regressione pulita confermata | `bench: reject DPDFNet after offline bake-off` | Registrare raw 48 kHz prima del bake-off RNNoise |
| 2026-08-04 | Step 5 | RNNoise scartato dopo bake-off e ascolto cieco diagnostico | `docs: record RNNoise blind listening verdict` | Avviare lo spike offline DeepFilterNet3 |
| 2026-08-04 | Step 6 | DeepFilterNet3 scartato per regressione pulita confermata | `bench: reject DeepFilterNet3 after offline bake-off` | Proseguire l'hardening Linux non condizionato |
| 2026-08-04 | Step 8E | Dimensione CPU misurata e documentazione artifact corretta | `docs: align Linux hardening with shipped artifacts` | Eseguire CI/seconda macchina senza push da questa sessione |
| 2026-08-04 | Step 7/9 | Nessuna nuova policy; training custom ancora differito | `docs: close conditional noise plan steps` | Solo verifiche esterne Step 2/8 |
