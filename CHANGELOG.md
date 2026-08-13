# Changelog

## Unreleased

### Interfaccia e comandi vocali in nove lingue

- `locales/app.yml` passa da 2 a **9 lingue**: alle esistenti `en` e `it` si
  aggiungono `de`, `es`, `pt`, `fr`, `pl`, `el`, `uk`. Tutte e 79 le chiavi
  hanno ora una voce per ogni lingua; l'inglese resta il fallback.
- Tradotti anche i **comandi vocali** in `commands.rs`, non solo le stringhe
  mostrate. Erano il punto che si sarebbe rotto in silenzio: l'impostazione
  «Comandi vocali» prometteva all'utente frasi nella sua lingua, ma esistevano
  solo le tabelle inglese e italiana, quindi un utente tedesco leggeva la
  promessa e poi si vedeva scrivere "lösche alles" dentro al testo invece di
  veder cancellare. Una tabella per lingua, agganciata in
  `localized_commands()`.
- Due test nuovi sui comandi: ogni frase tradotta viene davvero riconosciuta
  quando la sua tabella è attiva, e ogni frase è già in forma normalizzata
  (minuscola, senza punteggiatura) — una frase scritta con la maiuscola o con
  un punto non verrebbe mai confrontata con successo, e il difetto sarebbe
  invisibile fino a quando un utente non la pronuncia. L'helper `all_commands()`
  dei test incatenava solo l'italiano ed è stato esteso a tutte le tabelle.
- Un test nuovo su `locale.rs`: ogni lingua dichiarata risponde con parole sue.
  Serve a distinguere «tradotto» da «ricade su inglese senza dirlo».
- Verificato: 105 test passano, `cargo clippy -- -D warnings` e `cargo fmt
  --check` puliti. Placeholder `%{...}` invariati in tutte le lingue, e le voci
  `en`/`it` preesistenti sono rimaste identiche (confronto con il file di
  partenza).
- Non verificato: le traduzioni non sono state riviste da madrelingua, e le
  frasi dei comandi vocali non sono state provate a voce con il modello STT —
  il riconoscimento di una frase parlata può differire da come è scritta.

### Il poll loop del daemon non girava affatto

- Scoperto provando il ritardo allo stop: su cosmic-comp tao **non onora
  `ControlFlow::WaitUntil`**. Senza un evento in arrivo il corpo del loop non
  viene eseguito, quindi tutto ciò che il daemon rimanda al giro successivo
  restava fermo fino al prossimo tasto premuto.
- Sintomo osservato: la registrazione non si chiudeva più (pallino rosso
  fisso) e il trigger successivo trascriveva e **riavviava** subito la presa —
  nella stessa iterazione lo stop pendente scattava e poi l'IPC vedeva
  `!recording()`. Nel log: stop chiesto alle 12:56:00, presa chiusa alle
  12:56:43, cioè solo all'arrivo del terzo trigger.
- Erano rotti allo stesso modo, e senza che si vedesse: `auto_stop_silence_ms`
  (nessun poll del livello → non scattava mai), `streaming_commit` (nessun
  controllo dei tagli) e il ritorno del badge del tray a "idle" a fine
  trascrizione.
- Un thread di heartbeat sveglia ora il loop con lo stesso `EventLoopProxy`
  già usato dall'IPC: ogni `POLL_INTERVAL` finché c'è qualcosa in volo
  (registrazione, stop in attesa, trascrizione), altrimenti si limita a
  guardare ogni 500 ms.
- Verificato: stop chiesto alle 13:01:50,936, presa chiusa alle 13:01:52,041
  → 1,1 s (l'attesa più il drain), e nessun riavvio della registrazione.

### Un secondo di grazia dopo lo stop

- Il microfono resta aperto **1 s** dopo il secondo F8 (`STOP_HOLD` in
  `daemon.rs`): le parole dette mentre si va a premere il tasto restano nella
  dettatura, perché arrivare al tasto costa più o meno quel tempo.
- `Dictation::finish()` ora segna solo `stop_at`; il poll loop chiude davvero
  la presa con `finish_pending()`. Nessuna sleep nell'event loop, quindi tray
  e hotkey restano vivi durante l'attesa.
- Durante l'attesa: Esc annulla comunque (l'hotkey si sgancia solo alla
  chiusura vera), un secondo F8 non fa nulla e non allunga l'attesa, il beep
  di stop suona alla chiusura vera e non finisce dentro l'audio.
- Vale per dettatura e per push-to-talk; i Grunt (F9) non sono toccati.

### La coda della dettatura non si perde più allo stop

- Sintomo: l'ultima parola prima del secondo F8 spariva. Non era un trim
  voluto (`audio::trim_silence` tiene 300 ms di margine e taglia solo
  silenzio): `Recorder::stop()` faceva `drop(self.stream)` e leggeva subito il
  buffer, buttando via l'audio che PulseAudio aveva già catturato ma non
  ancora consegnato alla callback cpal.
- Misurato, non stimato: tre `capture --seconds 3 --raw-48k` davano 139264
  campioni a 48 kHz = **2,901 s**, identici al byte — **98,7 ms di coda persa,
  sempre**.
- `Recorder::drain()` ora tiene vivo lo stream finché sono arrivati tanti
  campioni quanti ne implica il tempo di registrazione trascorso (tetto
  250 ms). Il criterio è a orologio e non "la callback è diventata muta":
  PulseAudio consegna a raffiche ogni 70-100 ms, quindi un buco non dice
  niente su cosa sia ancora in volo — un primo tentativo con quell'euristica
  non recuperava nulla.
- Stessa misura dopo il fix: 147456 campioni = **3,072 s**. Il sovrappiù è la
  granularità della raffica che supera il traguardo, ed è innocuo (è audio in
  più, che `trim_silence` toglie). Costo allo stop: al più una raffica,
  ~100 ms prima che parta l'inferenza.
- Non coperto da test automatici: serve un device di cattura reale. La
  verifica è la misura con `capture --seconds 3 --raw-48k` qui sopra.

### Packaging — cosa esce dalla release, e cosa no

- **Niente artifact `parakeet-vulkan`, e la documentazione ora lo dice.** Il
  piano lasciava aperta l'alternativa "renderlo riproducibile in CI **oppure**
  correggere la documentazione": vince la seconda.
  `build-parakeet-vulkan.sh` ha bisogno di un checkout di `onnx-vulkan-rs` con
  ONNX Runtime 1.27.1 scaricato e il plugin EP già compilato (`~/onnx-vulkan-rs`,
  o `ONNX_VULKAN`), cioè di due `.so` che il workflow di release non ha modo di
  produrre in modo riproducibile. Le release GPU restano quelle CUDA
  (`--features gpu`, ONNX Runtime CUDA); `parakeet-vulkan` è dichiarata build
  primaria **da compilarsi in proprio**. README aggiornato in entrambi i punti
  in cui prometteva il contrario.
- Il tarball ora si spiega da solo: `install-user.sh` scrive anche
  `~/.config/autostart/grunt-bone-rs.desktop` (`--no-autostart` per saltarlo) e
  al termine stampa `install-shortcuts` su COSMIC e `trigger dictation` sugli
  altri desktop. Documentato nella sezione sui contenuti della release.
- Verificato in locale, non solo scritto: `scripts/package-linux-release.sh`
  produce tarball + `.deb` (`depends=libasound2t64 (>= 1.1.0), libc6 (>= 2.39), …`),
  `scripts/audit-linux-release.sh` dà `status=pass` con `max_glibc=GLIBC_2.39` e
  `max_glibcxx=GLIBCXX_3.4.30` (nessun link a runtime GPU, nessun RPATH), e
  l'`install-user.sh` estratto dal tarball installa in una home isolata
  (`HOME`/`XDG_*` finti) scrivendo l'entry di autostart — che passa
  `desktop-file-validate` — e saltandola con `--no-autostart`.

### `streaming_commit` — trascrizione incrementale mentre parli (opt-in)

- Finora la trascrizione partiva solo allo stop: una dettatura da due minuti
  fa aspettare tutta l'inferenza dopo il secondo F8. Con
  `streaming_commit = true`, oltre i 6 s di presa il daemon cerca ogni 2 s una
  pausa di almeno 500 ms (`src/streaming.rs`), manda al worker la parte già
  finita e allo stop resta da trascrivere solo la coda.
- Il taglio cade sempre **dentro** una pausa lunga (a metà, così entrambi i
  pezzi conservano il silenzio ai bordi) e mai prima di 1,5 s di audio o su
  audio senza parlato: sono le uniche garanzie che nessuna parola venga
  spezzata dal taglio.
- Annulla (Esc) e prese troppo corte buttano via anche il prefisso già
  trascritto (`WorkerMsg::DiscardCommits`): non può riaffiorare in cima alla
  dettatura successiva.
- **Default `false`, e con i numeri**: `cargo run --release -- bench
  --streaming` (nuovo flag) taglia i campioni con lo stesso algoritmo e
  ricuce le trascrizioni. Risultato su 15 campioni (`bench/results.tsv`
  e22/e23): mean WER 6,90% → 7,18%, cioè +0,28 punti, dentro il cancello di
  +0,5 fissato nel piano — ma `it_2` peggiora da 19,6% a 23,9% e i campioni
  durano 12-20 s, quindi prendono 1-3 tagli: il regime multi-taglio delle
  prese lunghe, l'unico che la feature serve davvero, il bench non lo copre.
  Resta quindi opt-in.

### Paste consapevole della finestra attiva — Ctrl+Shift+V nei terminali

- In un terminale (e in readline dentro di esso) Ctrl+V è `quoted-insert`: la
  dettatura veniva mangiata invece che incollata. Ora il paste sceglie da solo
  Ctrl+Shift+V quando la finestra attiva è un terminale.
- Nuovo `src/toplevel.rs`: legge la finestra attiva da
  `ext_foreign_toplevel_list_v1` (lista + `app_id`) più
  `zcosmic_toplevel_info_v1` (lo stato `activated`, che il protocollo `ext`
  non espone). Connessione unica tenuta viva, come `inject_wayland.rs`.
  cosmic-comp non risponde a `get_cosmic_toplevel` nello stesso roundtrip: gli
  `state` iniziali arrivano al refresh successivo del compositor, quindi si
  aspetta fino a 200 ms che ogni finestra si sia dichiarata (in pratica ~20 ms)
  invece di fare un numero fisso di roundtrip.
- XML del protocollo COSMIC **vendorizzato** in `protocols/`: il crate
  `cosmic-protocols` è GPL-3.0-only, incompatibile con la licenza
  `MIT OR Apache-2.0` di questo progetto, mentre l'XML ha una nota di
  copyright permissiva. Codegen con `wayland-scanner`, come fa
  `wayland-protocols`.
- Lista dei terminali built-in (cosmic-term, Alacritty, foot, kitty, wezterm,
  gnome-terminal, konsole, ghostty, …), estendibile con `terminal_apps` nel
  config. Degrado pulito: dove i due global non esistono (GNOME, X11, Windows)
  `active_app_id()` torna `None` e si continua col Ctrl+V di prima.
- Nota di scope: la Fase 3c del piano prevedeva profili per applicazione
  (`[profiles."app_id"]` con dizionari e toggle per app). È stata implementata
  solo la regola terminale + `terminal_apps`, cioè il consumatore che serviva
  davvero; il sistema di profili generico resta non fatto.

### `install-shortcuts` + autostart — installabile senza editare RON a mano

- Su Wayland gli shortcut globali li tiene il compositor, quindi finora l'unico
  modo di usare grunt-bone su COSMIC era scrivere a mano il RON in
  `~/.config/cosmic/com.system76.CosmicSettings.Shortcuts/v1/custom`. Nuovo
  sottocomando `grunt-bone-rs install-shortcuts` (`--dry-run`, `--yes`,
  `--uninstall`): fa il **merge** delle tre voci (`trigger dictation`,
  `trigger grunt`, `trigger paste`) partendo dagli hotkey del config e dal path
  dell'eseguibile in esecuzione, con backup in `custom.bak`.
- Il file viene modificato **per intervalli di byte, non riserializzato**:
  `Spawn("…")` è una variante con nome che nessun `ron::Value` generico sa
  ricostruire, quindi un round-trip cancellerebbe le voci scritte a mano.
  Commenti e binding altrui restano identici byte per byte (test).
- Comportamento conservativo: un tasto già assegnato ad altro non viene mai
  sovrascritto (viene solo segnalato); se cambia il path del binario si
  riscrive solo il comando, lasciando la descrizione dell'utente; se cambia
  l'hotkey la voce esistente viene **spostata**, non duplicata. Fuori da COSMIC
  il comando stampa i tre comandi da bindare a mano ed esce.
- `packaging/linux/install-user.sh` installa anche
  `~/.config/autostart/grunt-bone-rs.desktop` (`--no-autostart` per saltarlo):
  senza daemon in esecuzione i `trigger` non hanno destinatario. Il doppio
  avvio resta innocuo, `ipc::daemon_running()` fa uscire la seconda copia.

### Interfaccia localizzata (it/en)

- Il modello STT è multilingua, l'interfaccia no: tray, finestra impostazioni,
  cattura Grunt e liste erano solo in inglese. Ora le stringhe stanno in
  `locales/app.yml` (formato `rust-i18n` v2) con inglese come fallback, e
  `src/locale.rs` sceglie la lingua da `LANGUAGE`/`LC_ALL`/`LC_MESSAGES`/`LANG`
  ridotti al codice base (`it_IT.UTF-8` → `it`), come fa
  `DesktopLanguageRequester` di libcosmic.
- Backend scelto: **`rust-i18n`**, lo stesso che `gpui-component` usa già al suo
  interno — una sola `set_locale` traduce anche le stringhe dei widget (date
  picker, menu), e non entra in gioco nessuna dipendenza nuova pesante.
- Macro `ts!` (= `t!` che restituisce `SharedString`) per i widget gpui.
  Aggiungere una lingua = aggiungere il suo codice sotto ogni chiave del
  catalogo, nient'altro; una chiave senza traduzione mostra l'inglese invece di
  fallire (coperto da test).
- Le frasi dei **comandi vocali** restano in codice e non nel catalogo: sono
  frasi *riconosciute*, non mostrate, e una traduzione sbagliata smetterebbe
  silenziosamente di far scattare il comando.

### Auto-stop sul silenzio — una pressione invece di due

- Su Wayland il push-to-talk non esiste (nessun portale `GlobalShortcuts`),
  quindi ogni dettatura costa due pressioni. Con `auto_stop_silence_ms`
  (checkbox = 1500 ms, default `0` = spento) la presa si chiude da sola dopo
  quel silenzio, sia per la dettatura sia per i grunt.
- La guardia sta in `SilenceWatch` (`daemon.rs`): il timer si arma **solo dopo**
  aver sentito voce reale (livello ≥ 15% del picco della presa, con un
  pavimento assoluto di 0.01), così un microfono muto o staccato non chiude mai
  la registrazione — il costo di un mic troppo basso è al massimo un auto-stop
  mancato, mai una presa persa. Valori sotto 500 ms sono ignorati.
- Vale in modalità toggle e nelle prese hands-free; gli avvii via
  `trigger dictation`/`trigger grunt` (shortcut del desktop, che consegnano
  solo la pressione) sono trattati come hands-free.

### Pulizia del trascritto — deterministica, nessun LLM

- **Nuovo `src/cleanup.rs`**, applicato nel worker prima del dizionario e dei
  comandi vocali. Tre passate indipendenti, ognuna con il suo toggle:
  `remove_fillers` (esitazioni "ehm/uhm/um/uh" ovunque, tic tipo
  "cioè/diciamo/like/you know" **solo** se racchiusi tra virgole e con del
  testo dopo), `collapse_repeats` (bigramma identico adiacente, con lista di
  doppie idiomatiche — "no no", "piano piano" — che restano), e
  `self_correction` (tiene solo la metà corretta di "martedì, anzi mercoledì").
- `self_correction` è **off di default**: "anzi"/"scusa"/"i mean" sono anche
  connettivi ordinari, e un taglio sbagliato cancella parole volute. La
  camminata all'indietro non attraversa mai un fine-frase, attraversa al
  massimo una virgola e non spende più parole di quante ne abbia la
  correzione (max 4).
- Rete di sicurezza: se le passate cancellassero tutto, viene restituito il
  testo originale — perdere la presa è peggio che tenersi un "ehm".

### Comandi vocali — set inglese + traduzione per lingua del desktop

- La tabella dei comandi ora è **inglese** (`COMMANDS_EN`, sempre attiva) più
  una tabella per la lingua del desktop, scelta come fa
  `DesktopLanguageRequester` di libcosmic (`LANGUAGE`/`LC_ALL`/`LC_MESSAGES`/
  `LANG`, ridotti al codice base: `it_IT.UTF-8` → `it`). Le frasi italiane
  esistenti sono diventate quella traduzione, quindi nulla si perde su un
  desktop italiano; `C`/`POSIX` lasciano attivo solo l'inglese.
- Nuovi comandi finali: `"new line"` / `"a capo"` (aggiunge `\n`),
  `"new paragraph"` / `"nuovo paragrafo"` (riga vuota),
  `"delete that sentence"` / `"cancella ultima frase"` (tronca alla frase
  precedente; con una sola frase non resta nulla).
- Il dizionario personale espande `\n` nei valori: un trigger parlato diventa
  uno **snippet multi-riga** (firma, indirizzo) invece di una sola parola.

### Incolla nei terminali (Ctrl+Shift+V)

- `inject_wayland` mandava sempre Ctrl+V, che in un terminale e in readline è
  `quoted-insert`: la dettatura veniva mangiata invece che incollata. Il keymap
  hand-written ora dichiara anche `Shift_L` (`modifier_map Shift`) e c'è
  `paste_with(shift)`; `paste()` resta Ctrl+V. La scelta automatica per app
  arriva con i profili per `app_id`.

### Istanza singola — niente più daemon duplicati

- Avviare il daemon quando uno è già attivo (due click sul launcher) faceva
  partire una seconda copia che registrava un secondo item nella tray e
  soprattutto rubava il socket IPC al primo (`start_listener` faceva
  `remove_file` + `bind` senza controlli): i comandi `trigger` finivano al
  daemon sbagliato e la status area di COSMIC non disegnava più nulla.
- Ora `ipc::daemon_running()` prova a **connettersi** al socket prima di
  avviare il daemon: se qualcuno risponde il processo appena avviato esce
  subito, senza toccare socket né tray. Il controllo è una connect e non un
  `path.exists()`, perché un daemon terminato lascia il file socket sul disco
  e quello stale deve continuare a permettere l'avvio (coperto da test).

### Iniezione testo nativa su Wayland — F8 incolla da solo

- **Nuovo backend `src/inject_wayland.rs`**: su sessione Wayland il paste e
  l'invio di Invio passano da `zwp_virtual_keyboard_v1` parlato direttamente,
  invece che da `enigo`. Nessun `ydotool`, nessun `/dev/uinput`, nessun
  privilegio root, nessun gruppo `input`, nessuna dipendenza C: il keymap è
  scritto a mano (tre soli tasti: `Control_L`, `v`, `Return`), quindi non
  serve `libxkbcommon` e non si rimappa la tastiera reale dell'utente.
- **Causa del fallimento silenzioso precedente**, diagnosticata sui log
  `RUST_LOG=trace` di enigo 0.6.1 su cosmic-comp: `enigo.text()` consegna il
  testo via `zwp_input_method_v2::commit_string`, che le app non client di
  `text-input-v3` scartano senza errore; `enigo.key()` invia i tasti sul
  virtual keyboard ma non emette mai `modifiers()`, così il compositor vede
  una `v` nuda invece di Ctrl+V. Entrambi i percorsi riportavano successo
  perché enigo tiene aperta in parallelo una connessione XWayland, i cui
  eventi XTest non raggiungono le finestre Wayland native.
- **`detect_mode()` corretto**: prima ricadeva su `ClipboardOnly` solo se
  `WAYLAND_DISPLAY` era presente **e** `DISPLAY` assente — condizione mai
  vera su COSMIC, dove XWayland esporta `DISPLAY=:1`. Ora la scelta dipende
  dalla disponibilità reale del protocollo virtual keyboard, non dalle
  variabili d'ambiente.
- Verificato su Pop!_OS 24.04 / cosmic-comp 0.1: keymap accettato dal
  compositor e incolla consegnato alla finestra focalizzata.

### HOW-TO-USE — nuovo documento operativo

- Aggiunto `how-to-use.md`: quick start pratico per il dev host attuale
  (Pop!_OS 24.04 nativo, COSMIC Wayland, RTX 4070) con la build GPU Vulkan
  (`parakeet-vulkan`) come riferimento. Copre prerequisiti, build, verifica
  `backend=vulkan`, uso del daemon, sottocomandi `trigger` per Wayland,
  configurazione live, build CPU alternativa, cosa NON serve (`.deb` GPU,
  `cargo install`, `whisper-vulkan`) e tabella di risoluzione problemi.

### README allineato all'Unreleased — documento aggiornato, nessun codice modificato

- Aggiunto il build GPU `parakeet-vulkan` (path GPU primario, cross-vendor
  NVIDIA/AMD via Vulkan EP): voce nella lista feature, riga in Building,
  blocco descrittivo con dipendenze runtime e `ORT_DYLIB_PATH`, e tabella
  prestazioni CPU vs Vulkan sull'RTX 4070 (~3,05×). Precisato che è un
  build locale e non ancora artifact di release; la sezione CI ora elenca
  correttamente solo `cpu` + `parakeet-cuda` come artifact pubblicati.
- Aggiunti i sottocomandi `trigger dictation|paste|grunt` in Usage, con la
  nota di usarli per gli shortcut globali nativi su Wayland.
- Platform notes Linux riscritte: iniezione testo Wayland nativa via enigo
  con fallback clipboard-only, host audio PulseAudio/PipeWire preferito ad
  ALSA, supporto I32 nativo, scarto del transiente iniziale (~300 ms).
- Corretto "Developed and tested on Linux (WSL2)" → Pop!_OS 24.04 nativo
  COSMIC Wayland con RTX 4070; uniformata la dimensione del modello a ~640 MB.

### Linux / Wayland Compatibility & Audio Fixes

- **Release GitHub versionata — implementata e testata localmente, esecuzione remota in attesa**: separata la CI ordinaria dalla nuova `.github/workflows/release.yml`, attivata esclusivamente da tag stabili `vMAJOR.MINOR.PATCH`. Il gate rifiuta tag non SemVer o diversi dalla versione Cargo, esegue format/check/Clippy/test sul CPU Linux, costruisce con lockfile Linux/Windows CPU/CUDA, audita la baseline glibc 2.35, genera tarball portatile con installer utente e `.deb` le cui dipendenze sono derivate dal binario, installa e prova quel `.deb` su Ubuntu 24.04, quindi crea asset versionati e `SHA256SUMS`; i repository pubblici ricevono anche l'attestazione GitHub. La pubblicazione usa soltanto `GITHUB_TOKEN` con permessi minimi del job e la GitHub CLI, rimuovendo `softprops/action-gh-release`; un release già pubblicato non viene modificato. Localmente passano parsing dei due YAML, grafo dei quattro job, `actionlint 1.7.12`, `bash -n`, validazione desktop, generazione e ispezione DEB/tar, installazione portatile in una home isolata, `--help`, anti-overwrite, rifiuto della versione con prefisso `v` e riproducibilità bit-identica del tar. Passano inoltre format, check, Clippy con warning negati e tutti i **61 test** standard; resta invariato soltanto il warning Cargo di futura incompatibilità di `proc-macro-error2 v2.0.1`. Il primo `desktop-file-validate` aveva suggerito di evitare due categorie principali; ridotto a `Utility`. `dpkg-shlibdeps` ha inizialmente avvisato che il binario non appariva installato nel package root: anticipata la directory `DEBIAN`, il warning è scomparso; restano soltanto due warning locali informativi sulle diversion usr-merge di libc6. Il primo tentativo di scaricare `actionlint` ha usato erroneamente il suffisso asset `x86_64` ed è terminato con HTTP 404; interrogata la release ufficiale, il nome corretto `linux_amd64` è stato scaricato e verificato col checksum upstream. La prima invocazione del binario usava inoltre un livello `../` di troppo; rilanciata dalla root sui due workflow, non segnala errori. La CLI `gh` non è installata sul dev host, quindi create/upload/edit non sono stati invocati localmente; sintassi e flag sono stati verificati sul manuale ufficiale corrente e saranno eseguiti dal runner GitHub. Il workflow non è stato avviato perché questa sessione vieta `git push`.
- **Inventario dev host e verifica distribuzione Rust — documentazione riuscita, packaging crates.io fallito correttamente**: `CLAUDE.md` registra ora la sessione COSMIC Wayland realmente osservata, l'assenza del portale `GlobalShortcuts`, il conseguente trigger toggle via IPC e la catena microfono CPAL/PulseAudio → PipeWire/WirePlumber → ALSA → `snd_hda_intel`/Realtek ALC897. `cargo package --allow-dirty --list` ha inoltre mostrato metadati Cargo incompleti e un payload sorgente troppo ampio; la successiva verifica completa `cargo package --allow-dirty` si è arrestata prima della build perché il `transcribe-rs` pubblico non espone la feature `ort-cuda` referenziata dal manifest quando il patch locale viene rimosso. La pubblicazione su crates.io non è quindi proposta come installazione utente finché fork, feature, metadata e allowlist del pacchetto non vengono sistemati. Nessun comportamento runtime è stato modificato.
- **Audio Host PulseAudio**: Per aggirare i noti problemi di `cpal` su Linux (cattura ALSA via `mmap` che genera rumore bianco/distorsione a massimo volume su PipeWire), è stata aggiunta la feature `pulseaudio` a `cpal`. L'app ora preferisce esplicitamente l'host `PulseAudio` al posto di `ALSA` di default.
- **Supporto formato I32**: Il sistema audio ora converte correttamente e supporta l'input in formato 32-bit Integer (`I32`), nativamente usato dai server PulseAudio moderni per le schede madri ad alta risoluzione.
- **Transiente PipeWire all'avvio**: il recorder preriscalda lo stream per 300 ms e scarta soltanto i buffer iniziali prima di segnalare che il microfono è pronto. Evita che il transiente saturo osservato all'apertura della sorgente PulseAudio/PipeWire entri nell'audio, nelle statistiche di clipping e nella trascrizione.
- **Fix Crash Hotkey Wayland**: Poiché Wayland impedisce ai client di registrare hotkey globali (ad esempio se la shortcut è configurata a livello di compositor), il fallimento di `global-hotkey` non genera più un crash fatale all'avvio, ma produce solo un avviso log e prosegue, permettendo l'uso dei trigger CLI/IPC.
- **Incollo testo nativo Wayland**: Abilitata la feature `wayland` per la libreria `enigo` al fine di tentare l'iniezione del testo nativa tramite i nuovi protocolli virtual keyboard sui compositor supportati, mantenendo il fallback.

### Esperimenti di pulizia del microfono

- **Step 7 non applicabile e Step 9 rivalutato/differito**: nessuno dei tre candidati preaddestrati supera i gate offline, quindi non viene aggiunta una politica automatica fragile; Off/On persistente per il cleaner 9 dB è già coperto dallo Step 3. Tutte le attività Step 7 non più sensate sono ora barrate esplicitamente. Il training custom resta a ROI basso: DPDFNet regredisce il pulito, RNNoise perde voce ad alto rumore e DeepFilterNet3 combina miglioramenti selettivi con regressione pulita, senza un unico difetto stabile da addestrare; inoltre il corpus reale ha ancora un solo parlante e dispositivo. Avviarlo ora rischierebbe overfitting e non migliorerebbe la UX installa-e-usa.
- **Step 8E, dimensione release e audit documentazione — riuscito con due limiti esterni confermati**: ricostruito il release CPU standard, **38.386.792 byte installato / 14.770.742 byte gzip** secondo l'audit, senza link CUDA/Vulkan e con le sole librerie desktop Linux già documentate. La build locale Pop!_OS richiede GLIBC 2.39 e quindi non sostituisce l'artifact ufficiale costruito su Ubuntu 22.04 con guard 2.35; l'esecuzione reale della matrice 22.04→24.04 resta impossibile senza push/CI o una seconda distro. Verificando il checklist Whisper si è scoperto che `ensure_whisper_model()` non è chiamato da alcun percorso prodotto: il primo tentativo di aggiungere checksum/retry è stato ritirato prima del commit perché avrebbe irrobustito codice morto. Il file upstream è stato comunque verificato alla revisione `5359861c739e955e79d9a303bcbc70fb988958b1`, 574.041.195 byte e SHA-256 `394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2`. Il primo check `whisper-vulkan` è fallito per `cmake` assente; un `cmake` isolato sotto `runtime/` ha superato quel blocco ma ha confermato l'assenza degli header/tool Vulkan e, soprattutto, Clippy della feature `whisper` ha mostrato sei simboli del download inutilizzati. Il piano e il README ora dicono correttamente che CI produce CPU e Parakeet CUDA, mentre Whisper resta benchmark esplicito e non artifact/daemon automatico. Nessuna installazione di sistema o nuova dipendenza di prodotto è stata aggiunta.
- **Step 6, DeepFilterNet3 in-process — spike riuscito tecnicamente, candidato scartato**: verificato il repository ufficiale al commit `d375b2d8309e0935d165700c91da9de862a99c31`, crate upstream `deep_filter 0.5.7-pre` con MSRV 1.70 e codice MIT/Apache-2.0. Il modello incorporato da 7.983.136 byte ha SHA-256 `c94d91f70911001c946e0fabb4aa9adc37045f45a03b56008cb0c8244cb63616`; non contiene una licenza separata nell'archivio, quindi la redistribuzione richiederebbe comunque conferma upstream. Due generazioni sono bit-identiche. Sulle 39 take native il micro-WER raw/9 dB/DeepFilterNet3 è `quiet` 6,19%/7,08%/**5,31%**, low **7,20%**/8,80%/**7,20%**, medium 19,20%/20,80%/**13,60%**, high 24,00%/**23,20%**/25,60%, totale 14,34%/15,16%/**13,11%**. Il gate pulito però fallisce due volte sul corpus completo: storico macro-WER **6,90%→8,29%**, totale micro-WER **8,62%→10,46%**, e le take reali low/medium/high peggiorano a 13,60%/13,60%/15,20%. Registrati `m21`–`m22`; il candidato è `discard` senza ascolto o integrazione. Solo modello RTF 0,036015–0,037234, picco RSS 52.408–63.392 KiB; binario laboratorio non stripped 33.736.768 byte, dipendenze dinamiche solo glibc/libm/libgcc. La build release è riuscita in 1m47s; i test upstream con le feature minime sono falliti per un import `crate::util` non abilitato, Clippy `-D warnings` per cinque rilievi, e `cargo-audit` non era installato. Il resampler di laboratorio ha ora `--resample-tree`, quinto test end-to-end e anti-overwrite riusciti.
- **Step 5, ascolto cieco RNNoise concluso — scarto confermato**: nella coppia `quiet/it_05` a volume abbinato l'utente ha preferito `09-B` (**RNNoise**) al raw. Nella coppia `noise-high/it_07` ha preferito `10-B` (**cleaner 9 dB**) a RNNoise, perché lascia un po' di rumore ma preserva leggermente meglio l'audio della voce. La valutazione coincide con il WER: RNNoise può pulire meglio il fondo leggero, ma perde informazione vocale quando il rumore aumenta. Registrato il verdetto percettivo `m20`; RNNoise resta `discard`, il cleaner 9 dB resta la scelta esplicita più equilibrata e non viene introdotta una politica condizionale fragile.
- **Step 5, RNNoise su take native 48 kHz — candidato scartato**: la sessione reale `20260804-170246` contiene tutte le 40 take; `quiet/it_01` presenta però un transiente saturo circoscritto ai primi 0,041–0,335 s ed è stata esclusa senza modificare l'originale. Le restanti **39 take / 465,920 s** sono PCM16 mono 48 kHz con zero clipping. Due generazioni `nnnoiseless 0.5.2` sono bit-identiche e due run ASR per raw, cleaner 9 dB e RNNoise danno metriche identiche. Micro-WER raw/9 dB/RNNoise: `quiet` **6,19%/7,08%/4,42%**, low **7,20%/8,80%/8,80%**, medium **19,20%/20,80%/19,20%**, high **24,00%/23,20%/52,80%**, complessivo **14,34%/15,16%/21,72%**. RNNoise migliora il quiet, ma più che raddoppia gli errori ad alto rumore e peggiora nettamente l'insieme: non batte né completa in modo sicuro raw/9 dB, quindi viene registrato `discard` (`m19`) e non entra nell'app. Lo spike costa RTF **0,004966–0,005088** per generare tutti e tre gli output; il binario di laboratorio pesa 3.203.664 byte e dipende dinamicamente soltanto da glibc/libm/libgcc. Memoria, cold start e incremento del prodotto non sono stati misurati dopo l'arresto anticipato. Due coppie cieche diagnostiche a volume abbinato restano disponibili per descrivere pulizia e perdita di voce, non per ribaltare il gate. La prima verifica strutturale del TSV attendeva erroneamente 10 colonne ed è fallita su tutte le righe; corretta sullo schema reale da 11 colonne, è poi passata con ID univoci.
- **Step 5, validazione sessione — bug riuscito a riprodursi e corretto**: la prima validazione `quiet` era fallita correttamente per clipping, lasciando però un `validation.log` vuoto; il controllo finale verificava soltanto l'esistenza dei quattro file e ha quindi archiviato erroneamente la sessione come completa dopo le altre tre condizioni. Il recorder ora considera valida soltanto una riga `status=ok`, scrive ogni tentativo in un log separato includendo stderr, promuove il report solo dopo successo e usa lo stesso contenuto verificato per chiudere la sessione. Le 30 take già valide e gli originali quiet sono rimasti intatti.
- **Step 5, ascolto cieco diagnostico predisposto**: lo spike dispone ora di `--match-pair`, che confronta il quintile di frame più energetico e attenua soltanto il file più forte verso un RMS vocale comune, senza amplificare né sovrascrivere. Quattro unit test coprono anche questa funzione; Clippy con warning negati passa. Create due coppie anonime: una `quiet` dove RNNoise migliora l'ASR e una ad alto rumore dove perde parole, includendo complessivamente raw e cleaner 9 dB come controlli. Il primo controllo dei marcatori `~~` operava erroneamente riga per riga e ha segnalato una frase barrata su due righe; la frase è stata resa indipendentemente renderizzabile su ciascuna riga e il controllo globale conferma marcatori pari.
- **Step 5, RNNoise 48 kHz — ricerca e laboratorio pronti, dati reali in attesa**: verificati RNNoise ufficiale e i crate disponibili; `rnnoise-c`/`rnnoise-sys` sono dichiarati deprecati, quindi lo spike usa `nnnoiseless 0.5.2` puro Rust, BSD-3-Clause, senza feature predefinite né toolchain C. Sono bloccati commit `924a2dd143ccad7bce9e5bda061b60ca32911a67`, archivio crate SHA-256 `805d5964d1e7a0006a7fdced7dae75084d66d18b35f1dfe81bd76929b1f8da0c` e pesi incorporati da 87.521 byte SHA-256 `e6de5fbfadf7ec91d1b24d6a6ccfd0290cb4d8bf555c5eab3ce41506f67a58b1`. Il port attivo ha un solo blocco `unsafe` circoscritto alla reinterpretazione `u8`/`i8`, nessuna dipendenza duplicata e nessun download a runtime; resta esplicito che i pesi risalgono alla linea RNNoise indicata dal changelog del port nel 2022, quindi un fallimento marginale non basta a scartare il modello Xiph corrente.
- **Step 5, harness e recorder — implementazione riuscita con tentativi locali corretti**: aggiunti lo spike isolato e lockato `bench/rnnoise-spike`, che valida PCM16 mono 48 kHz, preserva originali/lunghezza/coda parziale, rifiuta overwrite e produce baseline raw 16 kHz, RNNoise 48 kHz e RNNoise 16 kHz, più `bench/record_mic_step5.sh` per 40 take in quattro condizioni con dispositivo fisso, dieci prompt espliciti, chiusura microfono fra le take, resume e validazione clipping. Due `cargo fmt --check`, eseguiti dopo aggiunte successive, hanno rilevato soltanto formattazione e sono passati dopo `cargo fmt`; il primo Clippy con warning negati ha poi individuato un borrow superfluo, rimosso prima del rerun. Il tentativo di smoke test generando un WAV 48 kHz con `ffmpeg` è fallito perché il comando non è installato; è stato sostituito senza installazioni esterne da un test Rust end-to-end autocontenuto. Passano i tre test dello spike, Clippy con warning negati, `bash -n`, help e condizione invalida dello script. Il bake-off numerico e l'ascolto non sono ancora eseguiti: richiedono le nuove take native dell'utente e non vengono simulati ricampionando i vecchi WAV 16 kHz.
- **Step 5, prerequisito cattura nativa 48 kHz — implementato e testato senza aprire il microfono**: il comando benchmark `capture` accetta ora `--raw-48k`, verifica prima della take che CPAL abbia realmente aperto uno stream a 48.000 Hz e salva PCM16 mono prima del ricampionamento usato da STT. Il percorso normale resta invariato e continua a restituire 16 kHz al modello; non sono state aggiunte dipendenze, librerie dinamiche o configurazioni utente. Il writer parametrico è coperto da test su sample rate/canali/bit depth; passano format, **53 test headless**, check e Clippy con warning negati. La prova fisica e il corpus nativo restano intenzionalmente aperti finché l'utente non avvia le registrazioni, evitando di attivare il microfono senza consenso esplicito.
- **Leggibilità del piano Step 4 — riuscita dopo un tentativo di patch fallito senza modifiche**: i gate misurati e falliti sono ora marcati come verificati con il criterio barrato; ascolto, Fase B e Gate B sono barrati esplicitamente perché resi non applicabili dall'arresto anticipato. Il primo patch non corrispondeva al testo corrente ed è stato rifiutato atomicamente, quindi è stato riapplicato sul contenuto effettivo. Le caselle vuote non sono più ambiguamente interpretabili come lavoro DPDFNet dimenticato.
- **Step 4A, DPDFNet 16 kHz — spike riuscito tecnicamente, candidato scartato**: bloccati il codice upstream al commit `1333776d470f01ecf4a533f098f4e8aeb3d00b89`, il repository modello alla revisione `dd6818d00f50c836fed43a6243ebe49116de5964` e l'ONNX da 8.722.707 byte al SHA-256 `371d26182aff0e1e0d31354e24c81f79cd57458f5a7dd003fc10a7ebf64255e0`. Verificati opset 17, firma `spec [1,1,161,2]` + stato ricorrente da 38.256 float, operatori compatibili e caricamento CPU su ONNX Runtime 1.28. Lo script isolato `bench/run_dpdfnet_spike.py` preserva i raw, rifiuta overwrite, separa load/warm-up/RTF e ha prodotto due volte 130 WAV bit-identici, PCM16 mono 16 kHz, senza clipping o sample non finiti. La pulizia completa costa RTF **0,028548** e peggiora il macro-WER storico pulito **6,90% → 8,55%**; limitata a 9 dB costa RTF **0,027507–0,027572** e lo peggiora a **7,98%**. Quest'ultima migliora v2 `quiet`/`fan`, ma sulle take reali peggiora il micro-WER low/medium/high da **11,20%/12,00%/14,40%** raw a **14,40%/13,60%/17,60%**. Entrambe le decisioni sono confermate da due generazioni e due run ASR identici e registrate `discard` (`m17`–`m18`); per criterio di arresto anticipato non sono stati spesi tempo utente in ascolto né lavoro nella Fase B Rust/prodotto.
- **Step 4A, tentativi falliti e correzioni del laboratorio**: il primo ambiente Python 3.12 non è stato risolto perché il pacchetto upstream lasciava scegliere `numba 0.53.1`/`llvmlite 0.36`, incompatibili; il retry isolato con `numba >=0.60` è riuscito. Il comando globale `ruff` non era installato; `uvx ruff` ha poi rilevato ordine import e formattazione, entrambi corretti e ricontrollati. Il primo timing full includeva la compilazione JIT di librosa nel primo file (RTF anomalo 0,657) ed è stato invalidato e conservato soltanto nel runtime di laboratorio; l'harness ora esegue un warm-up separato, e due run corretti coincidono nei digest. Nessuna di queste dipendenze entra nell'app o nell'installazione utente.
- **Step 4A, licenze — rischio non risolto ma non bloccante per lo scarto**: codice e model card dichiarano Apache-2.0, mentre il paper dichiara training anche su FSD50K, il cui record ufficiale include clip CC BY-NC e Sampling+ oltre a CC0/CC BY e avverte gli utenti commerciali. La provenienza commerciale dei pesi non è quindi dimostrata dalle sole fonti pubbliche; anche con metriche positive sarebbe stata necessaria una conferma dell'upstream prima della redistribuzione. Il protocollo riproducibile e i link alle fonti sono in `bench/dpdfnet-step4-protocol.md`.
- **Step 8D, matrice Linux LTS predisposta — configurazione riuscita, esecuzione remota in attesa**: il workflow costruisce e audita l'artifact CPU su Ubuntu 22.04, quindi un job separato Ubuntu 24.04 scarica proprio quell'artifact, installa soltanto le librerie runtime desktop, esegue `--help` e ripete l'audit; una release è bloccata finché entrambi i job non passano. Il YAML è stato parsato localmente e struttura, dipendenze dei job e nome artifact sono coerenti. Il test su seconda distro non viene marcato completato: la CI non è stata avviata perché questa sessione vieta esplicitamente `git push`.
- **Step 8C, baseline Linux esplicita — riuscito localmente**: l'audit release ora estrae le versioni massime `GLIBC`/`GLIBCXX` richieste e può imporre `GRUNT_BONE_MAX_GLIBC`; la CI Ubuntu 22.04 blocca artifact CPU oltre glibc **2.35**, versione confermata dal catalogo ufficiale Ubuntu Jammy. Il failure path è stato verificato sul build locale Pop!_OS 24.04: il limite 2.38 lo rifiuta perché richiede glibc **2.39**, mentre 2.39 passa. Questo dimostra anche perché non si deve distribuire un build locale recente al posto dell'artifact CI. Rust/Cargo e il repository non impostano `target-cpu=native`; resta comunque aperta la prova runtime su una CPU più vecchia. I dati sono confermati in directory utente XDG senza root (`~/.local/share/grunt-bone`, `~/.config/grunt-bone`). La politica ARM64 è ora esplicita: nessun artifact o promessa di supporto finché non esistono build e test nativi dedicati.
- **Step 8B, primo download Parakeet robusto — riuscito**: l'archivio predefinito V3 indicato dal progetto upstream Handy (**478.517.071 byte**) è stato letto integralmente due volte dal medesimo URL e bloccato con SHA-256 `43d37191602727524a7d8c6da0eef11c4ba24320f5b4730f1a2497befc2efa77`; entrambi i digest coincidono. L'app esegue ora fino a tre tentativi automatici, scrive in un `.part` univoco, sincronizza e verifica dimensione/digest prima di estrarre in una directory di staging; soltanto un bundle completo viene promosso con rename atomico. Un vecchio modello incompleto viene rinominato `.invalid` e conservato, e un processo concorrente che ha già concluso vince senza sovrascritture; file richiesti vuoti non contano più come installazione valida. Nessuna configurazione o installazione esterna è richiesta. È stata scelta `sha2` 0.11 in puro Rust (MIT/Apache-2.0), già presente nel lockfile tramite la UI; nel build headless diventa una dipendenza diretta isolata e non introduce librerie di sistema. Quattro test coprono digest/dimensione errati, archivio con directory wrapper, promozione con recupero dell'incompleto e file richiesti vuoti. Il primo test è fallito in compilazione perché `sha2` 0.11 non implementa `LowerHex` sul digest; sostituita la conversione senza nuove crate. Il rerun immediato di `fmt --check` ha poi segnalato soltanto l'ordine degli import, corretto da `cargo fmt`; i test successivi sono riusciti. Passano format, check, Clippy con warning negati, **60 test standard**, **52 headless** e le due build release. Con i proxy HTTP(S) deliberatamente inutilizzabili, una trascrizione release ha riusato il modello locale e concluso a RTF **0,030**, confermando l'avvio offline dopo il primo download. Il nuovo CPU release supera l'audit, pesa **38.386.408 byte** installato / **14.770.160 byte** gzip: incremento contenuto di 25.728 / 14.425 byte rispetto allo Step 8A. Lo stesso hardening resta da applicare al download Whisper delle sole build GPU opzionali.
- **Step 8A, audit artifact Linux CPU — riuscito con limite documentato**: corretto anche un errore di indentazione nella voce Linux GPU che rendeva invalido il workflow CI. Il nuovo `scripts/audit-linux-release.sh` verifica prima del packaging formato ELF x86-64, librerie mancanti, assenza di link CUDA/cuDNN/Vulkan/ONNX Runtime, assenza di RPATH/RUNPATH e registra dimensioni/checksum/dipendenze dirette. Sul release CPU locale l'audit passa: **38.360.680 byte** installati, **14.755.735 byte** gzip, nessuna dipendenza GPU e nessun RPATH. `ldd` conferma che il file non è statico: richiede lo stack desktop di sistema glibc/libstdc++, GTK 3, X11/Wayland, xkbcommon e ALSA; README ora distingue correttamente “singolo eseguibile” da “ELF completamente statico”. La build CI Ubuntu 22.04 resta la baseline di compatibilità, ma non vale ancora come test su due distro o CPU datata.
- **Step 3, cleaner 9 dB integrato nell'app come opt-in — riuscito**: aggiunta nelle Settings l'opzione `stationary_noise_reduction`, disattivata per default anche quando un vecchio `config.toml` non contiene la chiave. Quando attiva, applica il preset fisso 9 dB immediatamente prima di tutte le chiamate STT del daemon (dettatura, parziali e finale dei Grunt), senza modificare il buffer catturato; un errore del cleaner produce un warning utile e usa l'audio originale. Il percorso disattivato prende in prestito esattamente lo stesso buffer, senza copia né modifica, e il daemon applica la modifica di configurazione entro il normale hot reload. Nessuna dipendenza, plugin, servizio, repository esterno o configurazione audio è stata aggiunta. Lo smoke test release su `v2/raw/quiet/it_02.wav` ha prodotto PCM16 mono/16 kHz valido, zero clipping/non-finiti, RTF cleaner **0,0013** e SHA-256 identico al candidato 9 dB dello Step 1; input originale invariato e secondo tentativo sullo stesso output correttamente rifiutato. Passano format, check, Clippy con warning negati, **56 test standard**, **48 headless**, build release standard/headless e help del binario. Il primo comando di test mirato è fallito prima dell'esecuzione perché passava due filtri a `cargo test`; i due gruppi rilanciati separatamente sono riusciti. Resta da verificare manualmente la checkbox con tastiera/screen reader e la portabilità su una seconda distro prima della promozione a release; il warning futuro già noto di `proc-macro-error2 v2.0.1` è invariato.
- **Step 2, torneo percettivo cieco concluso — 9 dB vince 6–2**: nel round finale l'utente ha scelto `07-A` (**stationary 9 dB**) sul rumore alto `it_04`, dove il WER dei metodi era equivalente, e `08-B` (**stationary 9 dB**) su `quiet/it_08`. Su otto confronti anonimi rappresentativi il cleaner 9 dB è stato preferito sei volte e raw due: evidenza percettiva forte a favore del preset già scelto, ma non universalità. Il raw ha vinto un caso esplicitamente per voce più vivida; la decisione di prodotto resta quindi coerente: **9 dB come pulizia esplicita**, raw come percorso predefinito non degradante, nessuna attivazione automatica nascosta.
- **Step 2, torneo percettivo cieco round 3 — pareggio 1–1, naturalezza raw**: sul rumore alto `it_10` l'utente ha scelto `05-B` (**stationary 9 dB**); sul rumore basso `it_02` ha scelto `06-B` (**raw**) perché la voce risulta più vivida. Il punteggio cumulativo dopo sei match è **9 dB 4 – raw 2**. Emerge il trade-off utile alla UX: 9 dB vince più spesso per pulizia del fondo, mentre il raw può conservare meglio vividezza/naturalezza; questo rafforza la scelta di rendere la pulizia esplicita anziché invisibile.
- **Step 2, torneo percettivo cieco round 2 — pareggio 1–1**: sul rumore alto `it_06` l'utente ha scelto `03-B` (**stationary 9 dB**); sul caso anomalo `quiet/it_10` ha scelto `04-B` (**raw**). Non è stata fornita una motivazione qualitativa per questi due match, quindi non ne viene dedotta una. Dopo quattro confronti ciechi il punteggio cumulativo è **9 dB 3 – raw 1**: il cleaner mantiene una preferenza percettiva maggioritaria ma non universale.
- **Step 2, torneo percettivo cieco round 1 — 9 dB preferito in 2/2 match**: create in `runtime/` copie anonime A/B di due take reali diagnostiche, senza modificare gli originali né mostrare il metodo. Sul rumore basso `it_09` l'utente ha scelto `01-A` (**stationary 9 dB**) rispetto a raw; sul rumore medio `it_08` ha scelto `02-B` (**stationary 9 dB**) rispetto a raw. In entrambi i casi la motivazione è un suono più pulito dal rumore. La preferenza percettiva è quindi 2–0 per 9 dB, anche nei due casi con direzione ASR opposta; conferma che qualità percepita e WER vanno mantenuti come gate distinti.
- **Step 2, ascolto manuale rappresentativo — riuscito con limite ad alto rumore**: l'utente ha ascoltato la selezione diagnostica raw/9 dB comprendente `quiet` e rumore stazionario basso, medio e alto. Valutazione complessiva: suono sensibilmente più pulito rispetto a prima e voce sempre chiara; il sottofondo resta percepibile soltanto nello scenario ad alto rumore. Non è stata dichiarata una preferenza raw/9 dB per ogni singola coppia né una verifica parola-per-parola dei TXT, quindi questi due aspetti non vengono dedotti. L'esito sostiene il valore percettivo del cleaner esplicito, ma non ribalta il rifiuto dell'attivazione automatica determinato dalle regressioni WER.
- **Step 2, raccolta reale e baseline finale — riuscito tecnicamente; cleaner automatico scartato**: completata e archiviata la sessione locale `20260804-143103` (`04/08/2026 14:31:03`) sul dispositivo fissato `Family 17h/19h HD Audio Controller Stereo analogico`: **40 WAV/TXT/log**, dieci frasi in `quiet` e con rumore stazionario basso/medio/alto. Il builder ha verificato riferimenti prescritti, durata uniforme **11,9467 s**, PCM16 mono/16 kHz, **zero clipping**, zero sample non finiti e nessun fallback del device; picco/RMS medi sono rispettivamente 0,2709/0,0506, 0,1699/0,0298, 0,1957/0,0302 e 0,2733/0,0402. Alcune prime take mostrano offset DC fino a **0,0368**: sono mantenute raw e annotate come limite reale, non corrette a posteriori. Resta aperto soltanto il riascolto umano delle parole effettivamente pronunciate; il TXT automatico dimostra il riferimento richiesto, non sostituisce tale verifica.
- **Step 2, confronto finale da 130 file — riuscito e riproducibile**: `bench/build_mic_step2_manifest.sh runtime/mic-step2-real-20260804.tsv --binary target/release/grunt-bone-rs --base bench/samples/mic/support-hf-v2/manifest.tsv` ha combinato 30 baseline, 60 coppie HF controllate e 40 take reali. `bench/run_mic_comparison.sh runtime/mic-step2-real-final-20260804 --manifest runtime/mic-step2-real-20260804.tsv --binary target/release/grunt-bone-rs` ha eseguito due run raw e due 9 dB identici per accuratezza su **1.844,0 s / 29.503.565 sample**, validando raw e derivati senza clipping/non-finiti. Sul reale raw, macro/micro-WER `quiet` **7,81%/8,00%**, basso **11,71%/11,20%**, medio **12,37%/12,00%**, alto **13,96%/14,40%**. Il 9 dB migliora `quiet` a **6,77%/7,20%** e medio a **10,80%/10,40%**, ma peggiora basso a **14,25%/13,60%** e alto a **16,03%/16,80%**. Sul totale passa da macro/micro **8,68%/8,62%** a **8,67%/8,66%**, con RTF esterno **0,001037**, e lo storico pulito regredisce ancora **6,90% → 7,86%**. Il cleaner resta valido soltanto come azione esplicita: non va promosso a default o gate automatico.
- **Step 2A, decima take resa esplicita — diagnosi riuscita/hardening**: dopo il fix del device, la sessione locale contiene ancora nove coppie `quiet` e nessun file o log `it_10`; il TSV contiene correttamente dieci righe e il vecchio `while read` raggiungeva `[10/10]`, quindi non esisteva un limite numerico con 10 escluso. Il punto debole residuo era il `read -p`: su stdin chiuso terminava silenziosamente prima di lanciare `capture`. Il recorder carica ora il TSV in un array, richiede esattamente dieci frasi, itera esplicitamente gli indici `1/10`–`10/10`, stampa il prompt separatamente e segnala EOF con istruzioni `--resume`; prima di ogni take conferma inoltre `Avvio registrazione N/10`. Verificati `bash -n`, conteggio/ordine delle dieci righe e il percorso end-to-end non distruttivo: con nove coppie esistenti raggiunge il prompt `10/10` e su EOF non crea audio. Gli originali restano invariati.
- **Step 2A, stop prima della decima frase corretto — secondo fallimento diagnosticato/fix riuscito**: la ripresa di `quiet` ha conservato `it_02`–`it_09`, ma si è nuovamente fermata prima di mostrare `it_10`. Il tentativo precedente di forzare il target `INFO` non ha reso disponibile la riga attesa e viene quindi classificato come fallito. Eliminato il parsing fragile del log: `capture --device` controlla ora direttamente il nome del dispositivo realmente aperto da CPAL e termina con errore prima della take se non coincide con quello richiesto; il recorder sequenziale si affida all'exit code. Aggiunto test Rust per match, spazi e mismatch; gli audio `it_01`–`it_09` restano intatti. Una prova non distruttiva con stdin chiuso ha saltato le nove coppie e raggiunto correttamente `[10/10]` senza aprire il microfono. Passano `bash -n`, format, check, Clippy con warning negati e test standard (**53**) e headless (**45**), oltre alla build release `--no-default-features`; resta soltanto il warning futuro già noto di `proc-macro-error2 v2.0.1`.
- **Step 2A, prima raccolta reale interrotta — fallimento diagnosticato/fix insufficiente**: il primo giro sui quattro scenari ha conservato correttamente `it_01` per `quiet`, `noise-low`, `noise-medium` e `noise-high`, ma ogni comando si è fermato subito dopo la prima take. Il controllo del device cercava la conferma `recording started` a livello `INFO`, mentre il logging corrente non la emetteva. Il primo tentativo ha forzato `grunt_bone_rs::audio=info`, senza però risolvere il problema nella prova reale successiva; è stato sostituito dal controllo interno descritto sopra. Gli originali parziali non sono stati modificati.
- **Step 2A, recorder semplificato — riuscito**: ridotto il target incrementale da 80 a **40 nuove take**, perché la v2 esistente copre già una prima sessione reale e i 60 file HF aggiungono parlanti/SNR controllati. `bench/record_mic_step2.sh` richiede ora soltanto `quiet`, `noise-low`, `noise-medium` o `noise-high`; fissa il solo dispositivo disponibile (`Family 17h/19h HD Audio Controller Stereo analogico`), parlante e device ID. Il primo comando crea automaticamente la sessione con un'unica lettura della data/ora locale europea a 24 ore (`gg/mm/aaaa HH:mm:ss`) e uno slug filesystem sicuro; gli altri tre comandi la riutilizzano e lo stato viene archiviato, non cancellato, dopo 40 take validate. Builder e protocollo ora accettano un nuovo gruppo completo da 40 take in aggiunta alla baseline v2. Verificati `bash -n`, help/condizione invalida, schema timestamp, percorso positivo da 40 coppie, report, sessione incompleta e anti-overwrite tramite fixture non distruttivo in `runtime/`.
- **Step 2A, corpus controllato e raccolta reale — riuscito/parziale**: aggiunti `bench/mic-step2-phrases.tsv`, il protocollo `bench/mic-step2-protocol.md`, il recorder anti-overwrite/resumable `bench/record_mic_step2.sh` e `bench/build_mic_step2_manifest.sh`. Ogni nuova sessione comprende dieci frasi (cinque fisse + cinque holdout) e condizioni `quiet`/rumore stazionario basso/medio/alto; fra una frase e l'altra il processo `capture` termina e il microfono è chiuso. Il builder richiede un gruppo nuovo completo, verifica metadati/riferimenti, PCM16 mono/16 kHz, zero non-finiti e clipping per file ≤0,1%, quindi produce manifest e distribuzioni di durata, picco, RMS, offset DC e clipping suddivise per sessione/dispositivo. Non sono state inventate registrazioni mancanti: le 40 nuove take reali restano da eseguire dall'utente, quindi lo Step 2 complessivo rimane parziale.
- **Step 2A, corpus pubblico di supporto — riuscito**: dopo verifica delle fonti sono stati scelti Google FLEURS `it_it` (CC BY 4.0, revisione `70bb2e84b976b7e960aa89f1c648e09c59f894dd`) e soltanto il sottoinsieme `free-sound` di MUSAN, la cui mappa licenze inclusa dichiara public domain (revisione HF `76f9882cfa4475efe11508ac9aa32722f84ca5b7`). DNS5 è stato scartato per questo step perché richiede circa 1 TB estratto; DEMAND non è stato adottato per l'ambiguità CC BY/CC BY-SA riportata dalle fonti. `bench/prepare_hf_noise_corpus.sh` usa `uv` e pacchetti Python bloccati soltanto in laboratorio — nessuna dipendenza entra nell'app — e genera localmente 15 parlanti FLEURS distinti, separati in 10 dev e 5 holdout, ciascuno in clean e con lo stesso rumore MUSAN a 20/10/5 dB SNR: **60 WAV** con provenienza, seed, revisioni, attribuzione e sorgente del rumore. Il primo tentativo `datasets` in streaming è rimasto bloccato per circa cinque minuti aprendo gli shard remoti ed è stato terminato; il percorso corretto con `huggingface_hub` su due file bloccati è poi riuscito e viene mantenuto.
- **Step 2A, baseline HF — riuscita; cleaner automatico ancora scartato**: `bench/run_mic_comparison.sh runtime/mic-step2-hf-final-20260804 --manifest bench/samples/mic/support-hf-v2/manifest.tsv --binary target/release/grunt-bone-rs` ha validato ed eseguito due run raw e due 9 dB su **90 file / 1.366,1 s**, con risultati di accuratezza identici, zero clipping e zero sample non finiti. Raw dev macro-WER: clean **4,67%**, 20 dB **5,24%**, 10 dB **7,10%**, 5 dB **12,96%**; 9 dB: **5,35% / 5,71% / 6,64% / 11,85%**. Raw holdout: clean **15,40%**, 20 dB **10,14%**, 10 dB **5,93%**, 5 dB **9,08%**; 9 dB: **4,87% / 15,40% / 5,93% / 9,57%**. La non monotonicità mostra perché servono coppie e holdout: il cleaner aiuta alcuni casi ma peggiora clean/20 dB sul dev e 20/5 dB sull'holdout, oltre alla regressione storica 6,90% → 7,86%; resta quindi solo esplicito. Complessivo raw macro/micro-WER **7,44%/8,01%**, 9 dB **7,20%/7,92%**; RTF esterno del cleaner **0,001009**.
- **Step 2A, test infrastruttura — riusciti con un failure di harness annotato**: aggiunti picco/RMS/offset DC/clipped count all'output compatibile `bench --validate-only` e relativo unit test. Passano self-test numerico HF, `ruff check`/format, `bash -n`, help CLI, invalid-condition, incomplete-corpus e anti-overwrite; un fixture completo sintetico da 80 coppie verifica il percorso positivo del builder e i suoi tre report. Il primo fixture con cleanup ricorsivo è stato rifiutato preventivamente dall'ambiente di esecuzione, quindi è stato ripetuto senza distruzione sotto `runtime/` ed è riuscito. Passano inoltre `cargo fmt --check`, check/Clippy con warning negati/test standard (**52 test**) e la stessa matrice `--no-default-features` (**44 test**), più build release headless. Resta soltanto il warning transitorio già noto di futura incompatibilità di `proc-macro-error2 v2.0.1`; `shellcheck` non è installato e non è stato aggiunto come dipendenza.
- **Step 1, confronto comune — riuscito**: aggiunti il manifest versionato `bench/mic-corpus.tsv` (15 sample storici puliti e 15 sample microfono v2 con riferimento, scenario, sessione, dispositivo/parlante anonimo, formato e durata) e `bench/run_mic_comparison.sh`. Un solo comando costruisce il binario headless, copia gli input senza modificare gli originali, genera il candidato 9 dB in una directory nuova, valida tutte le coppie, esegue due run CPU per configurazione, fallisce se le metriche di accuratezza non sono riproducibili e produce report TSV/log più una playlist cieca di 10 coppie `quiet`/`fan`. La CLI `bench --validate-only` controlla prima del caricamento ASR riferimenti non vuoti, WAV PCM16 mono/16 kHz, sample count, durata, sample non finiti e clipping; i campi machine-readable esistenti restano invariati e i nuovi conteggi sono aggiunti in coda. Il comando finale verificato è `bench/run_mic_comparison.sh runtime/mic-step1-final-20260804 --binary target/release/grunt-bone-rs`: due run raw identiche danno storico macro-WER **6,90%**, v2 `quiet` **1,59%**, `fan` **7,94%**, `keyboard` **3,17%**, totale v2 macro/micro **4,28%/4,23%** e `quiet`+`fan` macro/micro **4,82%/4,76%**. Due run 9 dB identiche danno `quiet`+`fan` **3,98%/3,97%**, totale v2 **3,73%/3,70%**, ma storico **7,86%**: confermato quindi l'uso soltanto esplicito. Il cleaner release costa in media RTF **0,001020** sui 30 file. Raw e candidato comprendono 30 file, 5.917.845 sample, zero non finiti; formato e durate coincidono con il manifest. Provati con successo anche i failure path: riferimento mancante e WAV corrotto terminano con diagnostica utile, mentre una directory di output già esistente viene rifiutata. `bash -n` è riuscito; `shellcheck` non era installato ed è stato annotato senza introdurre una dipendenza di prodotto.
- **Piano operativo ROI — documentato**: aggiunto `plan-noise.md` come documento di continuità fra sessioni. Congela baseline e vincoli di prodotto, separa gli esperimenti già conclusi da quelli futuri e ordina gli step per ROI con checklist, gate WER/ascolto/portabilità, criteri di arresto, aggiornamento obbligatorio dei risultati e commit locale per ogni fase testata. Nessun algoritmo o comportamento runtime è stato modificato in questo step.
- **Infrastruttura — riuscita**: aggiunti il comando `capture`, coppie WAV/TXT, scansione ricorsiva del benchmark e report separati per scenario. Lo script interattivo `bench/record_mic_v2.sh` compila una volta e registra in sequenza le cinque frasi negli scenari `quiet`, `fan` e `keyboard`, con controllo preventivo anti-sovrascrittura. La suite locale iniziale comprende 15 registrazioni accoppiate.
- **Baseline — registrata**: Parakeet CPU ottiene micro-WER **0,00%** in `quiet`, **1,59%** con la ventola e **15,87%** durante la digitazione. Dopo i primi 300 ms il segnale utile non presenta clipping, con RMS tipico vicino a 0,10 e picchi vicini a 0,5.
- **Warm-up PipeWire — riuscito**: in 14 campioni su 15 il clipping segnalato era interamente concentrato nei primi 0–238 ms dello stream. Il warm-up da 300 ms elimina il transiente; lo smoke test sulla sorgente reale è passato da circa 2,2% a **0,00% clipping**.
- **Suite microfono v2 — riuscita**: registrati e verificati 15 nuovi campioni dopo il warm-up, tutti mono PCM16/16 kHz, di durata uniforme 9,899 s e con **0,00% clipping**. Micro-WER v2: `quiet` **1,59%**, `fan` **7,94%**, `keyboard` **3,17%**, complessivo **4,23%**. I delta rispetto alla v1 non sono attribuiti automaticamente al codice perché nuove take introducono variazioni di pronuncia e livello; il risultato conclusivo dello step è l'eliminazione riproducibile del transiente.
- **High-pass 80 Hz — scartato**: migliorava `keyboard` (micro-WER 15,87% → 14,29%), ma peggiorava il corpus storico pulito (macro-WER 6,90% → 7,30%) e il micro-WER complessivo. La regressione è stata confermata da due run identiche e il codice sperimentale è stato rimosso.
- **WebRTC Noise Suppression / Sonora 0.2 — scartato**: nessun miglioramento del micro-WER `keyboard` (15,87% invariato), regressione di `quiet` (0,00% → 1,59%) e del corpus storico (6,90% → 7,49%), oltre a un costo di preprocessing circa 100 volte superiore. Dipendenza e integrazione sperimentale sono state rimosse.
- **Riduzione spettrale del rumore bianco — 9 dB scelto all'ascolto, integrazione automatica scartata**: implementato un filtro offline standalone che stima automaticamente lo spettro del fondo dai frame meno energetici, limita l'attenuazione e leviga la maschera in frequenza e nel tempo. Il comando `clean-noise` crea copie senza mai sovrascrivere gli originali. Sui dieci sample v2 pertinenti (`quiet` + `fan`, tastiera esclusa intenzionalmente), 3/6/9 dB danno due run identiche: `quiet` passa da micro-WER 1,59% a **0,00%**, `fan` resta 7,94% e il combinato passa da 4,23% a **3,97%**; il filtro costa circa 12 ms per 9,899 s (RTF 0,0012). Il test d'ascolto dell'utente seleziona **9 dB** come qualità percepita migliore. L'attivazione indiscriminata nel percorso STT è stata però scartata: pur migliorando la v2 (`quiet` 0,00%, `fan` 6,35%, totale 3,17%), peggiora il corpus pulito storico da macro-WER 6,90% a **7,90%**, confermato in due run. Anche soglie automatiche su livello/piattezza — i corpus si sovrappongono — e una maschera che protegge la voce non superano il guardrail (storico 7,65%, v2 invariata al 4,23%). Il preset 9 dB resta quindi disponibile per la pulizia esplicita, senza degradare l'esperienza predefinita.
- **Pipeline DeepFilterNet/PipeWire esterna — scartata come soluzione di prodotto**: plugin LADSPA, microfono virtuale, servizio utente e configurazione specifica della distro compromettono l'esperienza installa-e-usa. Gli strumenti esterni restano ammessi solo in laboratorio; la distribuzione Linux deve funzionare bene con il singolo eseguibile standalone.
- **AGC/normalizzazione — non applicati**: i livelli vocali sono già nel range utile e privi di clipping reale; aumentare il guadagno amplificherebbe anche tastiera e rumore senza un beneficio misurabile atteso.
- I risultati completi e le decisioni keep/discard sono conservati in `bench/mic-results.tsv`.

### Parakeet su Vulkan (plugin onnx-vulkan-rs) — cross-vendor GPU

- Nuova feature Cargo `parakeet-vulkan`: accelera l'encoder Parakeet su GPU
  **cross-vendor (NVIDIA/AMD)** via il Vulkan EP plugin del progetto
  onnx-vulkan-rs, in alternativa al path CUDA (solo NVIDIA) e a whisper.cpp.
- `transcribe-rs` è forkato in `vendor/transcribe-rs` (patch.crates-io): aggiunge
  `OrtAccelerator::Vulkan` e inietta la registrazione del plugin EP raw
  (`RegisterExecutionProviderLibrary` + `SessionOptionsAppendExecutionProvider_V2`)
  sulla **sola sessione encoder**; preprocessor e decoder restano su CPU EP.
  Attiva `ort/load-dynamic` (carica `onnxruntime.dll` ≥1.23 a runtime) e il
  compiling EP (`VULKAN_EP_COMPILE`) di default.
- Nuovo `Acceleration::Vulkan` (+ `--gpu` sulla build vulkan, default Vulkan).
  Fallback a CPU su qualsiasi errore di load del plugin.
- **Doppio-click = GPU senza configurazione**: la build `parakeet-vulkan` con la
  feature `ui` (tray/daemon) usa Vulkan di default (`default_for_build`), e
  `main.rs` auto-imposta `ORT_DYLIB_PATH` al `onnxruntime.dll` accanto all'exe +
  auto-attiva il compiling EP: nessuna env var né CLI necessarie.
- Runtime: bastano `onnxruntime_ep_vulkan.dll` (plugin) e `onnxruntime.dll`
  (1.27.1) accanto all'exe.
- Fix: `windows-sys` ora abilita `Win32_Foundation` (serviva a
  `attach_parent_console` nelle build senza la feature `ui`).
- Verificato nativo su Windows 11 / RTX 4070, suite 15 sample (221s audio):
  CPU mean_rtf **0.0666**, Vulkan mean_rtf **0.0214** (**~3.05× più veloce**),
  WER equivalente (CPU 7.71% / Vulkan 7.46%; differenze per-sample dovute alla
  non-determinatezza FP GPU↔CPU nell'encoder int8, non è un bug).

### Parakeet ONNX Runtime CUDA build

- Added the `gpu` Cargo feature (`transcribe-rs/ort-cuda`) for NVIDIA
  Parakeet inference. GPU builds prefer CUDA by default; the new global
  `--gpu` and `--cpu` flags select CUDA or a reproducible CPU baseline
  for the daemon, one-shot transcription and benchmark commands.
- CUDA startup is validated by explicitly registering the `ort` CUDA
  execution provider. A missing driver/runtime, provider registration
  error or CUDA model-load error now produces a warning and an explicit
  CPU reload rather than terminating the application.
- Benchmark output records the effective backend in both the readable
  output and the machine-readable `BENCH` line, making two runs of the
  same int8 model directly comparable.
- Built and verified natively on Windows 11 with an RTX 4070, CUDA 12.4
  and cuDNN 9.25. On the 15-sample suite CPU produced WER 7.43%, RTF
  0.0408 and 0.99 s load; two CUDA passes produced WER 7.62%, RTF
  0.0542–0.0594 and 1.77–2.89 s load. ORT reports hundreds of
  cross-provider `Memcpy` nodes, so this int8 export is currently about
  1.33–1.46× faster on CPU.
- Added `build-gpu.bat` and `bench-gpu.bat`. The latter discovers the
  installed CUDA 12 toolkit and supports a project-local, git-ignored
  cuDNN installation, keeping NVIDIA runtime files out of source
  control.
- The old `ort-cuda` feature remains as an alias for `gpu`; the
  `ORT_ACCEL` benchmark-only environment hook is superseded by the CLI
  flags.
- CI/CD now builds separate `cpu`, `parakeet-cuda` and
  `whisper-vulkan` artifacts, so users can choose either Parakeet ONNX
  Runtime CUDA or the existing Whisper Vulkan engine.

### New logo, theme-aware everywhere

- New monochrome logo (`assets/icon.svg`, single `currentColor` path)
  replaces the old gray one in every format: tray rgba, `logo.png`,
  `icon.ico`, README, settings window.
- Tray icon is now theme-aware for visibility: white glyph on dark
  taskbars, `#1A1A1A` on light ones (Fluent colors). Windows picks the
  variant by reading `SystemUsesLightTheme` (winreg); other platforms
  assume a dark tray. Re-checked on every icon state change, so a theme
  switch is picked up at the next recording.
- `icon.ico` (exe/Explorer icon) is the white glyph on a dark
  rounded-square badge — visible on both light and dark backgrounds.
- README logo uses GitHub's `<picture>` + `prefers-color-scheme` with
  `logo-light.svg`/`logo-dark.svg` (in-SVG media queries are broken on
  the GitHub mobile app, so the two-file method is used).
- Settings window shows the logo in the header, tinted with
  `cx.theme().foreground` so it follows the light/dark theme.

### GPU experiments (bench e13–e18)

- New experiment hooks, inert unless the env vars are set: `ORT_ACCEL`
  (cpu/cuda/auto, bench only) selects the ONNX execution provider,
  `PARAKEET_QUANT=fp32` loads the fp32 Parakeet model files. Cargo
  features `ort-cuda` (transcribe-rs) and `whisper-gpu`
  (whisper.cpp compiled with CUDA) added for benching.
- Findings on RTX 4070 (see `bench/results.tsv`): int8+CUDA regresses
  (quantized ops have no CUDA kernels); Parakeet fp32+CUDA beats the
  int8 CPU baseline on all metrics (WER 6.90→6.21 %, RTF 2×, ~3.8 GB
  VRAM); whisper large-v3-turbo q5_0+CUDA is the overall winner —
  WER 4.82 %, RTF 0.019 (170× vs its CPU run), load 0.7 s, ~1.2 GB VRAM.

### Vulkan promoted to official GPU build

- `whisper-vulkan` is now the GPU build the daemon ships with: same
  engine quality as CUDA (bench e19/e21 vs e17), cross-vendor, 83 MB exe
  and zero runtime DLLs. `whisper-gpu` (CUDA) stays as an experimental
  feature (`build-gpu.bat`).
- `gpu.rs` gained Vulkan detection: dlopen the loader, enumerate
  devices, accept only *discrete* GPUs — an iGPU passes the "Vulkan
  works" test but is useless for large-v3-turbo (e20: Radeon 610M,
  RTF 3.06), so it falls back to Parakeet CPU instead. Verified on the
  dual-GPU machine: 4070 accepted, Radeon iGPU skipped.
- CI GPU jobs switched from CUDA toolkit to the Vulkan SDK
  (humbletim/install-vulkan-sdk): faster setup, no MSVC/nvcc friction,
  no bundled runtime libraries.
- Checked for the record: ONNX Runtime has **no Vulkan execution
  provider** (open feature request microsoft/onnxruntime#21917), so
  Parakeet-on-Vulkan is not an option; DirectML/WebGPU exist but whisper
  +Vulkan already beats Parakeet-on-GPU on WER at equal speed.

### GPU engine auto-detect (whisper-gpu build)

- Two build variants: the default CPU build is unchanged (Parakeet int8,
  no CUDA deps); `--features whisper-gpu` produces a GPU binary that
  links the CUDA runtime and contains **both** engines.
- At startup the GPU build probes the NVIDIA driver (`gpu.rs`: dlopen
  libcuda/nvcuda, `cuInit` + device count) and picks whisper
  large-v3-turbo q5_0 on GPU, downloading the model on first run
  (~550 MB, `models::ensure_whisper_model`); any failure (no device,
  download error, engine load error) falls back to Parakeet int8 on CPU.
- `Transcriber::load_best()` is the single entry point, used by the
  daemon worker and `transcribe`; the bench keeps its explicit
  per-engine flags.
- Windows GPU build: `build-gpu.bat` (VS BuildTools + CUDA 12.4 +
  portable cmake/ninja/libclang in `tools\`, Ninja generator). CUDA
  runtime DLLs are copied next to the exe so it starts without CUDA on
  PATH. Verified on the RTX 4070: whisper GPU engine, RTF 0.040.
- Vulkan experiment (bench e19–e21): new `whisper-vulkan` /
  `whisper-metal` features; `build-vulkan.bat` builds a separate
  `grunt-bone-rs-vulkan.exe` (83 MB, no runtime DLLs, short target dir
  `C:\tv` to dodge MAX_PATH in whisper.cpp's shader-gen). On the 4070
  Vulkan ~matches CUDA (WER 4.67 %, RTF 0.023 vs 0.019; load 0.9 s after
  first-run shader-cache warm-up). AMD Radeon 610M iGPU: RTF 3.06,
  unusable. `GGML_VK_VISIBLE_DEVICES` selects the device.
- CI: `.github/workflows/build.yml` — Linux/Windows × CPU/GPU matrix.
  GPU jobs install CUDA 12.9 via Jimver/cuda-toolkit (subpackages only),
  pin `CMAKE_CUDA_ARCHITECTURES` (no GPU on runners → "native" fails),
  use Ninja on Windows, and bundle the CUDA runtime (DLLs beside the
  exe; `$ORIGIN` rpath + .so files on Linux). Tag `v*` → GitHub release
  with `grunt-bone-rs-{cpu,gpu}[.exe]` zips.

### UX pass (SOTA 2026 gap analysis)

- **Audio cues**: short beeps when a recording starts (rising two-tone),
  stops (falling) or is cancelled (low tone), for both dictation and
  Grunts — the tray badge alone was easy to miss. Toggle with
  `audio_cues` in config.toml or the new settings checkbox; applies live.
- **My Grunts**: each note now has a **Copy** button (the text itself is
  not selectable in the list), and ✕ asks for a second click
  ("Delete?") before actually deleting. The empty-state hint shows the
  actual configured grunt hotkey instead of a hardcoded "F9".
- **Grunt review**: pressing Esc with a non-empty note now arms a
  confirmation ("Press Esc again to discard") instead of silently
  throwing the note away.
- **Settings window** reorganized into sections (Shortcuts / Behavior /
  Feedback & delivery) with a version chip in the header and a model
  status line in the footer.
- Capture window color language now matches the tray badge: red while
  listening (was cyan), amber while transcribing.
- **Dictation history**: the daemon keeps the last 20 pasted transcripts
  in `history.toml` (platform data dir), so a dictation is never lost to
  an unlucky focus change. New tray item "History…" (`ui --history`)
  lists them newest-first with Copy and two-click delete — same window
  as My Grunts, refreshed on focus.
- **Personal dictionary**: `[dictionary]` table in config.toml (spoken →
  written, e.g. `"gpu" = "GPU"`), applied to every transcript
  (dictation, grunts, live partials) case-insensitively on word
  boundaries, longest phrase first. Editable from the settings window
  (add/remove entries, saved with Save) and hot-reloaded like the rest
  of the config. Offline find/replace — no LLM involved.
- README: screenshots of the list windows and tray (in `assets/`); code
  dual-licensed **MIT OR Apache-2.0** (LICENSE-MIT / LICENSE-APACHE,
  `license` field in Cargo.toml).
- Default dictation hotkey is now **F8** (was ctrl+alt+Space): one-hand
  hold, adjacent to the F9 grunt key. Existing config files keep their
  configured value — defaults only apply on first run. The grunt-review
  hint now shows the actual configured hotkey instead of a hardcoded
  combination.

### Grunts — voice notes

- New **Grunts** feature: hold **F9** (configurable, `hotkey_grunt`) and
  speak — a floating capture window shows the transcription **live**
  (the audio is re-transcribed every 1.5 s while you talk). Release the
  key and the text becomes editable: fix it, or dictate more into it
  with the classic hotkey, then **Save** stores it as a note. Esc or
  Cancel discards. A quick tap locks hands-free, like dictation.
- **My Grunts** window (tray menu): saved notes newest-first with their
  date ("Today, 14:30", "Yesterday, …"), each deletable with ✕. Notes
  live in `grunts.toml` next to the models (platform data dir).
- Settings window: new "Grunt hotkey" field, and taller so the Save
  button is no longer cut off.
- Shortcut fields are now click-to-record: click one, press the
  combination you want (Esc cancels) — no more typing "ctrl+alt+Space"
  by hand. Save refuses duplicate shortcuts.
- The daemon hot-reloads `config.toml` (~1 s watch on the file's
  mtime): saving from the settings window re-registers hotkeys and
  updates the tray toggles immediately, no restart. Reload is deferred
  while a recording is in flight. Settings window is taller again so
  the status line under Save is visible.

### UI

- The settings and "My Grunts" windows now follow the system theme at
  startup: their colors switch to light or dark to match Windows (or the
  current OS) appearance, instead of staying a fixed light scheme. No
  transparency or blur — standard OS window chrome is unchanged.
- Tray icon is now actually transparent: the embedded logo no longer
  shows a white box around it. `assets/tray-icon-64.rgba` is regenerated
  from the transparent `assets/logo.png` (the old one had alpha flattened
  to fully opaque).
- Windows: the app icon is embedded into the `.exe` (via `winresource` in
  `build.rs`), so it now shows in the window titlebar (top-left), taskbar
  and Explorer instead of the generic default.
- "My Grunts" now refreshes itself: saving a grunt with F9 while the window
  is open updates the list the moment you focus the window again, instead of
  requiring you to close and reopen it.

### Build

- Much smaller release binaries: the release profile now optimizes for size
  (`opt-level = "z"`, `lto = "fat"`, `codegen-units = 1`), strips debug
  symbols and aborts on panic. Windows `.exe` 44.8 MB → 29.9 MB (−33%);
  Linux build 72.2 MB → 37.9 MB (−47%). The largest contributor (`ort_sys`,
  the bundled ONNX Runtime) is unaffected — it's the cost of offline STT.
- The shipped Windows `.exe` stays at 29.9 MB unpacked. UPX compression was
  tried (29.9 MB → 7.3 MB) but produced a binary Windows refused to run
  ("impossibile eseguire l'applicazione") — likely `ort_sys` (the static
  ONNX Runtime C++) interacting badly with PE packing. Reverted.

### Fixes

- Removed the floating status pill: on Windows it fought gpui's
  borderless-window quirks (no `start_window_move`, phantom resize
  cursor) and added a whole child process for little value. Status now
  lives in the tray icon: the app logo with a red badge while recording
  and an amber badge while transcribing (tooltip matches).
- Tray icon now uses the project logo (`assets/logo.png`, embedded as
  pre-resized 64×64 RGBA) instead of a plain colored circle.
- Tray menu grew the everyday options — "Paste last transcript" and
  live checkboxes for voice commands, toggle mode and clipboard only.
  They take effect immediately and are persisted to `config.toml`.
- Config: dropped `overlay` / `overlay_dock` (old files still load, the
  keys are ignored). `ui --overlay` is gone; `grunt-bone-rs ui` remains.

## 0.3.0 — 2026-07-21

- Magnetic docking: drag the floating pill and it snaps to the nearest
  screen edge (bottom, top, left, right), reflowing vertically when
  docked to a side, and stores the choice in `overlay_dock`.
- The pill is now always present when `overlay = true`: a small resting
  dot that expands into the waveform while dictating (this is what makes
  it draggable at any time).
- Offline voice commands (`voice_commands = true`): a trailing "premi
  invio" / "press enter" pastes and presses Enter; "cancella tutto" /
  "scratch that" discards the dictation. Phrase matching is anchored to
  the end of the transcript and word-boundary aware, so ordinary speech
  is untouched. Full Wispr-style Command Mode (free-form "rewrite this")
  is out of scope: it needs an LLM.

## 0.2.0 — 2026-07-21

UX pass modeled on Wispr Flow and Superwhisper.

- Floating status pill (`ui --overlay`): always-on-top, bottom-centered,
  live microphone waveform, red dot for push-to-talk / blue for
  hands-free, "trascrivo…" while the model runs. Runs as a child process
  of the daemon, driven by line commands on stdin; toggle with
  `overlay = false`.
- Tap-to-lock hands-free: a press shorter than 400 ms locks dictation so
  you can stop holding the key; tap again to stop.
- `Esc` cancels an in-flight dictation (registered only while recording,
  so it stays free the rest of the time).
- Paste-last-transcript hotkey (`Shift+Alt+Z` by default), matching
  Wispr Flow's Windows binding.
- Settings window opens automatically on first run, restyled with
  per-field hints, and now edits the paste hotkey and overlay toggle.
- `Recorder::level()` exposes the live RMS microphone level.
- Windows: release builds use the GUI subsystem, so double-clicking the
  exe no longer opens a console window. When launched from a terminal the
  process re-attaches to it (unless stdout is redirected), so
  `transcribe`/`bench` still print normally.

## 0.1.1 — 2026-07-21

- Multi-engine benchmark: `bench --whisper <ggml.bin>` (whisper.cpp,
  quantized GGML) and `bench --moonshine <dir>` (English-only ONNX).
- Engine comparison logged in bench/results.tsv (e10–e12): Parakeet v3
  int8 confirmed as default (WER 6.9%, RTF 0.037); Whisper turbo q5_0
  more accurate (4.7%) but ~91× slower on CPU; Whisper small q5_1
  dominated; Moonshine base = viable 74 MB English-only alternative.

## 0.1.0 — 2026-07-21

Initial implementation.

- Offline STT with Parakeet TDT 0.6B v3 int8 (transcribe-rs/ONNX
  Runtime), auto model download on first run.
- Daemon: global hotkey (push-to-talk / toggle), system tray with
  pause/settings/quit, clipboard-preserving paste into the focused app,
  Wayland clipboard-only fallback.
- Audio capture via cpal with rubato resampling to 16 kHz mono.
- CLI: `transcribe <wav>`, `bench [dir]`, `ui`.
- GPUI settings window (feature `ui`, default on): hotkey, mode,
  clipboard-only; launched from the tray or `grunt-bone-rs ui`.
- Benchmark harness + autoresearch-style experiment loop
  (`bench/program.md`, `bench/results.tsv`): kept model warm-up and RMS
  silence trim (WER 7.9%→6.9%, first-dictation latency 0.10→0.07 s).
