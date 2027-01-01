<!-- =============================================================================
EH3D-PHOENIX-3DP
Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
GPL-3.0-or-later - see LICENSE
============================================================================= -->

<p align="center">
  <img src="images/EH3D_PHOENIX_3DP_BANNER.svg" alt="EH3D-PHOENIX-3DP banner" width="100%">
</p>

# <img src="images/brand/icon-64.png" alt="" width="40" height="40" align="absmiddle"> EH3D-PHOENIX-3DP
<p align="center"><a href="README.md">🇺🇸 English</a> | <a href="README_spa.md">🇪🇸 Español</a> | <a href="README_fra.md">🇫🇷 Français</a> | 🇮🇹 <b>Italiano</b> | <a href="README_deu.md">🇩🇪 Deutsch</a> | <a href="README_zho.md">🇨🇳 中文</a> | <a href="README_jpn.md">🇯🇵 日本語</a> | <a href="README_por.md">🇵🇹 Português</a></p>

### Prepara e invia stampe 3D: modelli, profili di stampante, G-code sicuro e il collegamento con le tue stampanti e con il server EH3D

<p align="center">
  <img src="https://img.shields.io/badge/License-GPL%203.0--or--later-blue.svg" alt="GPL 3.0 or later">
  <img src="https://img.shields.io/badge/Stack-Rust-DEA584.svg" alt="Rust">
  <img src="https://img.shields.io/badge/Languages-8-00E5FF.svg" alt="Languages">
  <img src="https://img.shields.io/badge/Version-0.2.3-0f6cbd.svg" alt="Version">
  <img src="https://img.shields.io/badge/Maturity-functional-4CAF50.svg" alt="Maturity">
  <img src="https://img.shields.io/badge/Tests-1861-4CAF50.svg" alt="Tests">
</p>

---

**Controllo di onestà - ciò che funziona davvero oggi:** un workspace Rust con nove librerie e un programma a riga di comando (`phoenix-3dp`) con 1861 test che girano su un computer. Legge e controlla modelli STL, OBJ e 3MF, contiene un catalogo di 120 profili di stampante costruiti da dati pubblici (nessuno provato su una macchina), scrive G-code per i dialetti Marlin, Klipper, RepRapFirmware e Bambu con limiti di temperatura che rifiutano un valore invece di tagliarlo, e pilota stampanti Moonraker e OctoPrint e il server EH3D, ma solo contro simulatori (in memoria e su un socket di questo computer). Taglia un modello chiuso in strati piani con perimetri, riempimento rettilineo e pelli piene (un piccolo slicer con riempimento a griglia e giroide, ponti, supporti semplici, giunzioni, larghezza variabile, sollevamento negli spostamenti, skirt, brim o raft, modalità vaso, strati corti rallentati, retrazione che segue lo spostamento e una stima del tempo con accelerazione; più materiali per altezza con torre di spurgo, stiratura della parte alta, pressure advance, strati la cui altezza segue la forma, un primo strato rientrato contro il piede d'elefante e un limite della portata, ma ancora niente pittura dei colori); la finestra, il telaio ancorabile della suite con cinque aree di lavoro (compilata con `--features gui`), non è stata vista su uno schermo da una persona; nulla è stato eseguito su una stampante reale.

---

> **Stato di sicurezza:** questo programma non controlla da solo una macchina e non è un sistema di sicurezza. Ciò che produce deve essere controllato da una persona prima di eseguire qualsiasi cosa su una stampante; nulla di tutto ciò è stato eseguito su hardware reale.

> **Nomi di terzi:** i nomi di produttori, modelli e protocolli di stampanti (Bambu Lab, Prusa, Creality, Klipper, Moonraker, OctoPrint, Marlin e altri) appartengono ai rispettivi proprietari e sono usati solo per dire di quale macchina o protocollo si parla; questo programma non è realizzato, approvato né sponsorizzato da loro. È scritto da documentazione pubblica e fatti, non dal codice, dai testi, dalle icone o dai file di profilo di un altro slicer; nome, grafica e testi sono propri.


## 📋 In breve

| | |
|---|---|
| Versione | `0.2.3` |
| Maturità | Funzionale |
| Test | 1861 |
| Stack tecnologico | Rust |
| Su hardware reale | Non provato: nulla di tutto ciò è stato eseguito su una stampante, nemmeno su una Bambu Lab A1 o una P1S. |

**Vai a:** [Panoramica](#-panoramica) · [Architettura](#-architettura) · [Avvio rapido](#-avvio-rapido) · [Test](#-test) · [Struttura](#-struttura-del-repository) · [Correlati](#-progetti-correlati)

## 🚦 Stato del progetto

Ogni riga è una parte di questo repository e il semaforo dice a che punto è oggi. È scritta in base a ciò che il repository può mostrare (test, compilazioni, esecuzioni), non a ciò che è previsto.

🟢 Fatto e verificato · 🟡 Funziona, con limiti noti · 🟠 Fatto a metà o non ancora verificato · 🔴 Non fatto o non funzionante

| Area | Stato | Cosa significa qui |
|---|---|---|
| Nucleo | 🟡 | unità in nanometri, la mesh e i suoi controlli, i limiti dei lettori, un piccolo lettore JSON e un segreto che non si stampa mai; provato su computer con input normali e danneggiati. |
| Modelli e file | 🟡 | STL (testo e binario), OBJ e 3MF di base vengono letti con limiti di dimensione e rifiuti che dicono cosa hanno trovato; si scrivono il pacchetto 3MF proprio, STL binario, OBJ e il file di G-code; dei progetti 3MF di altri programmi si leggono oggetti, piatti e alcune impostazioni (sola lettura); verificato con test di fuzzing, non con una raccolta di file reali di altri programmi. |
| Profili di stampante | 🟠 | 120 modelli da dati pubblici (volume, ugelli, dialetto, modi di collegamento, limiti del produttore per i primi 46, comprese Bambu Lab A1 e P1S, e limiti prudenti del programma per gli altri, che lo dicono; i filamenti del database dei materiali di stampa della suite (477, i profili generici e quelli pubblicati dai produttori) verificati contro la stampante e l'ugello, sette resine dello stesso database e modifiche di un profilo che dicono cosa è cambiato); tutti dicono `verified = false`, perché nessuno è stato provato su una macchina. |
| G-code | 🟡 | scrittori per i quattro dialetti con un inizio e una fine sicuri; una temperatura oltre il limite viene rifiutata e non si scrive nulla; un controllore trova le righe di un programma che superano un limite; mai eseguito su una stampante. |
| Driver di stampante | 🟠 | Moonraker e OctoPrint su un trasporto, provati solo con simulatori dei loro protocolli; un collegamento diretto con una stampante Bambu Lab in modalità LAN (MQTT su TLS verso un certificato fissato, spento in partenza) legge lo stato e invia comandi, provato solo con una stampante simulata sullo stesso computer. Gli stessi cinque pannelli mostrano una stampante inventata o un file di cattura (`bambu-state`). Questo programma non ha letto né comandato nessuna stampante vera. |
| Collegamento al server | 🟠 | le impostazioni del collegamento e un client del plugin delle stampanti del server sopra il client comune della suite (accesso, rinnovo, nuovi tentativi, errori in otto lingue), provato contro un server in memoria; mai contro il server reale. |
| Slicer | 🟡 | strati piani di una mesh chiusa, perimetri, riempimento rettilineo, a griglia o giroide, pelli piene, ponti, supporti semplici, giunzioni, larghezza variabile, G-code per dialetto, un'anteprima per strati come dati e una stima del tempo con accelerazione; verificato con proprietà su forme a seme fisso (la plastica depositata è il volume del pezzo, nulla esce dal piatto, nessuna temperatura supera un limite); nessuna stampa ne è uscita su una stampante. |
| Riga di comando | 🟡 | `phoenix-3dp` (`printers`, `info`, `check-profile`, `convert`, `filaments`, `resins`, `slice`, `project`, `version`) esegue le funzioni delle librerie e stampa il risultato; ogni errore torna come messaggio e codice di uscita diverso da zero. |
| Test | 🟡 | 1861 test passano (`cargo test --workspace` + `cargo test --features gui`), con casi normali, casi limite, input danneggiati e un seme fisso dove c'è casualità. |
| Sicurezza | 🟡 | Rust sicuro e semplice (`forbid(unsafe_code)`): un limite è un rifiuto e mai un taglio; il token non si stampa mai; nulla va in panico con i file ricevuti; nessuna revisione indipendente. |
| Finestra | 🟠 | Scritta con `--features gui` come telaio ancorabile della suite, con cinque aree di lavoro (Prepara, Verifica, Esegui, Configura e Compatto) i cui pannelli si possono togliere, rimettere, spostare, raggruppare in schede, far fluttuare e ripiegare, e una barra dei menu: elenchi di stampanti e filamenti con filtri, il piano per strati con un cursore, la coda del server con un avvio che chiede conferma, un arresto di emergenza, scorciatoie modificabili, una modalità immagine (`--shot`), una vista 3D del piano con i pezzi come solidi ombreggiati, un pannello dei pezzi con orienta in automatico e disponi, elaborazione in background con stime, limiti di temperatura modificabili e un aspetto scuro e uno chiaro; la disposizione è conservata nel file delle impostazioni; la logica è testata senza schermo e il README mostra fotografie della finestra, scattate dal programma stesso su uno schermo virtuale, e disegni delle aree di lavoro fatti dal modello; nessuna persona ha usato la finestra su uno schermo reale. Sotto la barra dei menu c'è una barra multifunzione con quattro viste, l'arresto sempre per primo. |
| Hardware reale | 🔴 | Non provato: nulla di tutto ciò è stato eseguito su una stampante, nemmeno su una Bambu Lab A1 o una P1S. |
| Documentazione | 🟡 | README in otto lingue, il registro delle modifiche, la cartella `docs/` (architettura, roadmap, cosa non è ancora fatto, il server) e le due immagini disegnate da `docs/`. |

## 🎯 Panoramica

* **L'idea:** PHOENIX-3DP è il programma di stampa 3D della famiglia PHOENIX. Il server EH3D e i suoi client sono il centro della suite: questo programma è un client in più del server, e la modalità autonoma che parla direttamente con una stampante è un'opzione spenta per impostazione predefinita.
* **I modelli** (`p3dp-formats`): STL (testo e binario), OBJ e 3MF di base vengono letti con limiti su dimensione, numero di triangoli e contenuto di un pacchetto ZIP; ciò che non si può leggere viene rifiutato con il nome di ciò che è stato trovato. Scrive STL binario, OBJ, il proprio pacchetto 3MF e file di G-code. I progetti salvati come 3MF da altri programmi vengono letti per oggetti, piatti e alcune impostazioni (sola lettura, con limiti contro pacchetti fatti per nuocere).
* **I profili** (`p3dp-profiles`): un catalogo di 120 modelli di stampante, FDM e resina, scritto da fatti pubblici: volume, ugelli, dialetto, modi di collegamento, sistema multimateriale e le temperature massime (la cifra del produttore per i primi 46 modelli, i limiti prudenti del programma per gli altri, e ogni profilo dice quali). I filamenti (477: i profili generici, che mantengono i vecchi identificatori come `generic-pla`, e quelli pubblicati dai produttori) vengono dal database dei materiali di stampa della suite (`eh3d-printmaterials`), si cercano per produttore, materiale o nome e sono verificati contro la stampante e l'ugello: una coppia che non va è rifiutata con le ragioni. Sette resine generiche dello stesso database (standard, lavabile in acqua, tenace, flessibile, fondibile, trasparente e ad alto dettaglio) arrivano con le esposizioni e la salita del loro tipo come punti di partenza. Un profilo si può modificare dalla riga di comando: il risultato è verificato per intero, un profilo modificato non è più `verified`, e un limite di temperatura alzato oltre la cifra del produttore (il piano di una Bambu Lab A1 mini, 80 C, alzato a mano a 100 C) è permesso e segnalato. Ogni profilo dice se è stato provato su una macchina; nessuno lo è stato.
* **Le stampanti della suite e i tuoi file:** `machines` e `machine` mostrano il catalogo delle stampanti di EH3D-COMMON (Bambu Lab A1, P1P e P1S, tre modelli Creality e due Artillery), ogni dato con la pagina del produttore, con i filamenti e i processi di partenza; i suoi dati prevalgono sulla tabella per quei modelli e i due Artillery vengono aggiunti, quindi il programma offre 122 stampanti. `import` porta le impostazioni di un progetto 3MF o di un tuo profilo JSON o INI e indica ogni chiave applicata, non applicata, non usata o non letta; il valore di una chiave non usata non viene mai stampato. Nulla viene inviato a una stampante.
* **La macchina viene rispettata:** `slice` accetta `--process draft|standard|fine|strong` per l'ugello, rispetta velocità, accelerazione e portata massime dichiarate dal produttore (una velocità superiore è rifiutata e nominata, mai ridotta; la portata rallenta una linea senza assottigliarla) e aggiunge il tuo G-code di inizio e di fine con `--start-gcode` e `--end-gcode`, controllato riga per riga rispetto a temperature e volume. `fit` dice, senza affettare, se il pezzo con il suo bordo o la sua zattera ci sta (anche ruotato), cosa supera i limiti e cosa resta da controllare sulla pagina del produttore. Nulla di questo è stato provato su una stampante.
* **Il G-code** (`p3dp-gcode`): scrittori per Marlin, Klipper, RepRapFirmware e Bambu, ciascuno con intestazione, inizio e fine sicuri; una temperatura o un movimento non consentiti vengono rifiutati, mai tagliati. Un controllore legge qualsiasi programma e trova le righe che superano i limiti di un modello.
* **Il collegamento** (`p3dp-link`): un trait di driver, uno stato normalizzato (quindici stati, temperature, lavoro, avvisi) e un elenco di comandi; Moonraker e OctoPrint sono implementati su un trasporto (uno HTTP semplice scritto con la libreria standard, con limiti di tempo e dimensione, provato su un socket di questo computer) e provati contro un simulatore in memoria di ciascun protocollo. Bambu LAN ha anche un collegamento diretto proprio (`p3dp-tls`), spento in partenza. Può anche caricare un `.3mf` o un `.gcode` sulla stampante via FTP su TLS (spento in partenza, confermato ogni volta, rifiutato con un lavoro in corso, con limiti di dimensione e di tempo), avviare un progetto già presente sulla stampante e leggere la sua telecamera; provato solo con un simulatore.
* **Il server** (`p3dp-server-bridge`): le impostazioni `server_address`, `server_token`, `server_machine`, `server_timeout_s`, `server_retries` e `server_mdns`, e un client del plugin `printer3d` del server sopra il client comune della suite (`eh3d-serverclient`): i lavori entrano in coda e aspettano che una persona li avvii, i limiti di temperatura sono controllati prima di inviare qualsiasi cosa, e c'è l'arresto; provato contro un server in memoria.
* **Lo slicer** (`p3dp-slicer`): strati piani di una mesh chiusa, perimetri, riempimento rettilineo, a griglia o giroide con pelli piene, ponti, supporti semplici, giunzioni, larghezza variabile, sollevamento negli spostamenti, stiratura della parte alta, pressure advance, strati la cui altezza segue la forma, un primo strato rientrato contro il piede d'elefante, un limite della portata, più materiali per altezza con torre di spurgo, G-code per i dialetti del programma tramite il suo scrittore e l'anteprima per strati come dati, con una stima del tempo che usa l'accelerazione; rifiuta, senza mai tagliare, ciò che non sta sul piatto, supera un limite di temperatura o non è una mesh chiusa.
* **Il visualizzatore** (`p3dp-viewer`): il modello del visualizzatore 3D senza codice grafico: una camera orbitale con prospettiva, la selezione con un clic e con un riquadro sul piano, l'intervallo di strati e le linee di un piano per una scheda grafica. Il disegno con wgpu si compila con la finestra (`--features gui`) e si usa con `canvas = wgpu`, disattivato di default; non è stato provato su uno schermo.
* **Altri file:** il G-code binario (`bgcode`) e i pacchetti aperti di strati di resina (`.sl1`) si leggono solo dalle intestazioni, con una stima del tempo di esposizione; i file binari delle stampanti a resina (`.goo`, e `.cbddlp` e `.ctb` di versione 2) si leggono dalle descrizioni pubbliche dei loro formati con limiti rigidi: l'intestazione, la dimensione del pixel, gli strati e le esposizioni, dopo aver contato le sequenze di ogni strato e applicato la somma di controllo o la cifratura della descrizione; un `.ctb` di versione 3, con o senza chiave, si legge allo stesso modo ma NON è VERIFICATO con file reali, e lo dice; `.ctb` delle versioni 4 e 5, `.photon`, `.pwmx`, `.phz`, `.fdg` e `.lys` sono rifiutati con `unsupported format (version)` o `unsupported format (type)`. Le miniature di un G-code binario sono elencate e la più grande si può estrarre (`project FILE --thumbnail USCITA`), e i dati e le miniature nei commenti di un G-code semplice (il filamento usato, il tempo, l'altezza dello strato) si leggono allo stesso modo, solo dall'inizio e dalla fine. Il G-code dentro un file di G-code binario si può scompattare in testo (`project FILE --extract-gcode USCITA`), e `check-profile --gcode` lo giudica come uno semplice.
* **Non ancora fatto:** la prova su uno schermo del disegno 3D degli strati, la pittura dei colori, la visione dal vivo della telecamera del collegamento diretto Bambu (la finestra scatta un'immagine alla volta), e gli altri trasporti. La tabella di marcia è in `docs/ROADMAP.md` e ciò che manca in `docs/NOT_YET.md`.

## 🧩 Ruolo in EH3D

EH3D-PHOENIX-3DP è il programma di stampa 3D della famiglia PHOENIX della EH3D Fabrication Suite. Oggi è un insieme di librerie e una riga di comando; la finestra si compila con `--features gui`. Il server `eh3d-server` e i suoi client sono il centro della suite: stampanti, coda e permessi sono pensati per vivere nel server (vi provvede il plugin `printer3d`), e questo programma parla con esso con le impostazioni comuni della suite. Vedi [docs/SERVER.md](docs/SERVER.md).

## 🏛️ Architettura

<p align="center">
  <img src="images/architecture.svg" alt="Architettura di EH3D-PHOENIX-3DP: chi lo usa, che cosa contiene e da che cosa dipende" width="100%">
</p>


Come si incastrano le parti di questo repository: chi lo usa, cosa contiene e da cosa dipende. L'immagine è disegnata da `docs/architecture.json` e verificata con il codice.

## 🖼️ Schermate

Fotografie della finestra, scattate dal programma stesso con la sua modalità immagine (`--shot --demo`: un modello e un server creati in memoria, quindi nulla raggiunge una stampante):

<p align="center">
  <img src="images/screenshots/prepare.png" alt="Prepara: le impostazioni di stampa con il processo di partenza, il proprio G-code iniziale e finale e ciò che è stato limitato, il modello sul piatto e gli oggetti" width="100%">
</p>

<p align="center">
  <img src="images/screenshots/preview.png" alt="Anteprima: il modello affettato, la legenda del G-code, le impostazioni di stampa e il tempo, il filamento, il costo e gli strati" width="100%">
</p>

<p align="center">
  <img src="images/screenshots/device.png" alt="Dispositivo: le macchine del server, lo stato della macchina simulata e la coda" width="100%">
</p>

<p align="center">
  <img src="images/screenshots/project.png" alt="Progetto: salvare, aprire ed esportare, le impostazioni della finestra e le scorciatoie da tastiera" width="100%">
</p>

<p align="center">
  <img src="images/screenshots/attachments.png" alt="Allegati: un progetto della suite aperto, con l'elenco dei suoi allegati, un documento con macro segnato come pericoloso e il progetto in vista sotto la barra superiore" width="100%">
</p>

<p align="center">
  <img src="images/screenshots/program.png" alt="Progetto della suite: il suo G-code, con le righe contate, temperature e movimenti controllati rispetto alla stampante, un comando che agisce sulla macchina segnalato e uno strato disegnato dall'alto" width="100%">
</p>

<p align="center">
  <img src="images/layouts/prepare.svg" alt="Spazio Prepara: la barra dei menu in alto; le impostazioni di stampa e i materiali come schede a sinistra, la vista 3D al centro sopra la console e il G-code, e gli oggetti e la stampante come schede a destra." width="100%">
</p>

<p align="center">
  <img src="images/layouts/review.svg" alt="Spazio Verifica: la vista 3D e l'anteprima dei livelli come schede, con la legenda del G-code sopra le impostazioni di stampa a destra." width="100%">
</p>

<p align="center">
  <img src="images/layouts/run.svg" alt="Spazio Esegui: il dispositivo (il server e le sue macchine), lo stato della macchina e la coda affiancati." width="100%">
</p>

<p align="center">
  <img src="images/layouts/setup.svg" alt="Spazio Impostazioni: il progetto e le impostazioni della finestra con gli allegati come seconda scheda, e la console sotto." width="100%">
</p>

<p align="center">
  <img src="images/layouts/compact.svg" alt="Spazio Compatto: un solo gruppo di schede, la vista 3D e le impostazioni di stampa." width="100%">
</p>

Disegni della disposizione di fabbrica di ogni spazio di lavoro, fatti dal modello della finestra (`cargo run --example workspace_pictures`): la barra dei menu e i gruppi di pannelli con le loro schede. Le fotografie e i disegni sono rinnovati dal workflow `Window pictures`.

## ✨ Funzionalità

* **Un limite è un rifiuto:** una temperatura o un movimento non consentiti sono un errore che nomina il valore e il limite, mai un valore tagliato per farlo entrare; scrittori, driver e controllore lo rispettano.
* **Niente parte da solo:** le richieste alla coda del server dicono `auto_start: false` e chiedono conferma; il G-code diretto è spento per impostazione predefinita e, acceso, va riga per riga con gli stessi limiti.
* **Uno stato per tutti i protocolli:** quindici stati normalizzati, temperature, lavoro e avvisi, con il testo originale della stampante tenuto a parte, così il resto del programma parla una sola lingua.
* **Simulatori per i test:** ogni protocollo ha un simulatore in memoria con guasti a richiesta (nessuna connessione, timeout, 503), quindi tentativi, rifiuti e arresti si provano senza rete.
* **Una finestra come quella di uno slicer:** cinque aree di lavoro (Prepara, Verifica, Esegui, Configura e Compatto) nel telaio ancorabile della suite; pannelli per stampante, filamento e processo; una vista 3D del piano con i pezzi come solidi ombreggiati; i numeri di ogni pezzo (posizione, rotazione, dimensione), orienta in automatico e disponi; elaborazione in background con le stime in basso; un aspetto scuro e uno chiaro. I pannelli si possono togliere, rimettere, spostare, raggruppare in schede, far fluttuare e ripiegare, la disposizione è conservata nel file delle impostazioni e una barra dei menu ha File, Modifica, Visualizza, Strumenti, Finestra e Aiuto. La logica è testata senza schermo; la finestra in sé non è stata vista su uno schermo da una persona.
* **Clean room e grafica propria:** scritto da protocolli pubblici, manuali e fatti; nessun codice, testo, icona o file di profilo di un altro slicer; ogni profilo dice `verified = false` finché non è stato provato.
* **Otto lingue:** i testi del programma e la documentazione esistono in inglese, spagnolo, tedesco, francese, italiano, giapponese, cinese e portoghese del Portogallo.
* **Nessun codice `unsafe`:** `#![forbid(unsafe_code)]` in ogni crate.
* **Dal modello al file della stampante:** il pezzo si può ruotare, scalare e copiare sul piano, cambiare singole impostazioni, scegliere un processo di partenza e aggiungere il proprio G-code iniziale e finale; ciò che è limitato dalla stampante viene detto con il motivo. Per una stampante Bambu un nome che finisce in `.gcode.3mf` scrive il pacchetto (G-code, checksum, immagine, dati), che `project` controlla e apre. Nessuna stampante ne ha ricevuto uno: il produttore non ne pubblica tutta la struttura.
* **Progetto della suite (`.eh3d`) con allegati:** un unico file con un ramo per ogni programma della suite, di cui questo programma scrive solo `3dp/`: i pezzi con la loro posizione, le impostazioni di slicing, la stampante, il filamento e il G-code dello slicing. È in File > Progetto della suite e nel comando `project`: aprire, salvare, salvare con nome, importare un modello o un programma conservando l'originale con un rapporto, prendere un modello da un altro ramo con un riferimento che segnala quando l'origine cambia, ed estrarre un ramo; prima di una scrittura che toglierebbe una firma o cambierebbe qualcosa non letto qui viene chiesta conferma, e un progetto che un altro programma ha salvato nel frattempo non viene sovrascritto. Il pannello «Allegati» tiene dentro il file schede tecniche, manuali, documenti e altri progetti e li mostra (pagine PDF con la libreria PDFium del pacchetto, immagini, testo e il testo dei documenti d'ufficio); programmi, script, file con macro, archivi e tipi sconosciuti chiedono conferma prima di uscire dal progetto, nulla viene eseguito né scaricato. Il progetto conserva anche il suo G-code iniziale e finale e il suo profilo di processo: la finestra mostra che cosa cambiano rispetto ai suoi e li usa solo se lei accetta; `slice` li usa e stampa le differenze (`--no-project-extras` li esclude). Il G-code di un progetto viene mostrato, con le temperature confrontate con i limiti della stampante (il comando `project open` fa lo stesso), e non viene caricato nel piano; nulla viene inviato a una stampante. Non provato a schermo da una persona. I suoi strati si possono disegnare uno a uno, ogni movimento è controllato rispetto al volume di stampa e i comandi che agiscono sulla macchina stessa sono elencati (anche `project layers` e `check-profile --gcode`). Un progetto può conservare il proprio profilo stampante, che può solo abbassare limiti e volume.
* **Impostazioni di qualità più fini:** pareti più lente e raffreddate dove sono a sbalzo, strati di interfaccia dei supporti, temperature del primo strato, sovrapposizione del riempimento, prima la parete esterna, cucitura nello spigolo più vivo, retrazione solo attraversando pareti, pulizia durante la retrazione, pause prima degli strati scelti, segni di avanzamento e lunghezza minima dello skirt; sono nel file delle impostazioni e nella sezione «Qualità» della finestra. Tutte sono spente se non richieste, tranne i segni di avanzamento, e con nessuna si è stampato.
* **Una stampante Bambu Lab senza server:** con `bambu_direct = on`, l'indirizzo e il numero di serie il programma parla con la stampante in modalità LAN. Il certificato è fissato dalla sua impronta (o memorizzato alla prima connessione, se lo attiva) e il codice di accesso resta nel portachiavi del sistema. Arresto, pausa e luce ci sono sempre; riscaldare, muovere, estrudere e avviare un lavoro sono spenti finché non li accende uno per uno, e ogni comando di questo tipo va confermato ed è rifiutato mentre un lavoro è in corso (spegnere un riscaldatore non è rifiutato). Provato solo con un simulatore, mai con una stampante vera. La finestra e la riga di comando caricano anche un file e scattano un'immagine della telecamera; il caricamento è spento finché non lo accende e chiede conferma ogni volta, e dopo l'invio di un `.3mf` la finestra propone i piatti che hanno G-code.
* **Una barra multifunzione per compiti:** quattro viste (Prepara, Anteprima, Stampante e Progetto) con testo su ogni pulsante e disegni propri; un pulsante compare solo quando serve, ciò che ancora non esiste è elencato a parte e disattivato, e l'arresto viene sempre per primo.
* **Più materiali, collisioni per forma e altri programmi:** `slice --tools` seziona con un filamento del catalogo per utensile, una torre di spurgo e, per un cambio utensile, gli scostamenti delle teste (le stesse quattro righe sono nel pannello Materiali della finestra), e il pacchetto elenca un filamento per utensile; `check-sequence` mette la testa e il portale contro le altezze dei pezzi già finiti; `export-project` scrive il modello con le impostazioni del lavoro come progetto della famiglia Prusa o Orca. Niente di questo è stato provato su una stampante né aperto in quei programmi.
* **Le sue stampanti in un'unica vista:** indichi nel file delle impostazioni le stampanti Moonraker, OctoPrint, PrusaLink (Digest o chiave API) e Duet, e `my-printers status`, o la scheda Dispositivo della finestra, le mostra insieme alle macchine del server. Da riga di comando `status` termina con 1 quando nessuna stampante dell'elenco risponde. È spento finché non si scrive `myprinters_network = on`; gli ordini da riga di comando (pausa, ripresa, annullamento, arresto, avvio, invio di un G-code controllato) sono spenti finché non si scrive `myprinters_orders = on` e ognuno richiede `--yes`. Le chiavi restano nel portachiavi del sistema o in `EH3D_PRINTER_KEY_N`, mai in un file. Provato solo con server di prova, mai su una stampante vera. Un indirizzo `https://` viene letto solo con `myprinters_tls = on` (spento di serie) e solo verso il certificato scritto in `myprinter_N_fingerprint`; `my-printers fingerprint N` lo mostra perché lo confronti. La scheda Dispositivo può anche seguire di continuo una stampante sul WebSocket sicuro, il collegamento diretto con una Bambu elenca i suoi file e legge i piatti di un pacchetto (`bambu_allow_files_read`, spento di serie, sola lettura), la sezione a più materiali accetta un file di pittura del modello e un progetto conserva i propri profili di filamento e di processo. Quando un progetto porta un filamento con il nome di uno della base di dati e valori diversi, le differenze vengono mostrate e si sceglie quale usare (nella finestra, o `project open --filament-choice database|project`); senza domanda si usa quello della base e viene detto. `slice` accetta anche un progetto (`slice FILE.eh3d`) e usa il suo filamento con la stessa regola. La sua scelta è salvata nel progetto e la domanda torna solo se i valori cambiano.

## 🔒 Sicurezza e protezione

| Minaccia | Difesa |
|---|---|
| Un file di modello danneggiato, tagliato od ostile | le dimensioni si controllano prima di allocare qualsiasi cosa; triangoli, vertici, estensione, voci di un pacchetto ZIP e ciò a cui si espandono sono limitati, e una bomba viene rifiutata; i test di fuzzing tagliano file validi in ogni posizione e inseriscono rumore, e nulla deve andare in panico |
| Un pacchetto con una sorpresa dentro (una parte negativa, un oggetto che contiene sé stesso, troppi componenti, entità dichiarate) | viene nominata e rifiutata, mai saltata; un'entità XML dichiarata è un errore |
| Una temperatura oltre ciò che il modello consente | rifiutata con il valore e il limite; mai tagliata al limite; la stessa regola in scrittori, driver e controllore |
| Una riga di G-code diretto che aggira i limiti | spento per impostazione predefinita; riga per riga; controllato con gli stessi limiti di tutto il resto |
| Un nome di file o un id che entra in un percorso o in un comando | niente cartelle, niente `..`, niente caratteri di controllo, solo estensioni note, codifica percentuale di ciò che entra in un percorso |
| Il token del server o la chiave di una stampante in un log o su uno schermo | tenuto in un tipo che stampa `***`; le impostazioni si mostrano con il token nascosto |
| Una coda che avvia un lavoro da sola | le richieste dicono `auto_start: false` e chiedono conferma; se il server possa avviare lavori da solo è politica del server |
| Una rete instabile | si ritenta solo dove nulla potrebbe accadere due volte: una connessione rifiutata si ritenta per qualsiasi richiesta, un timeout solo per quelle che si possono rinviare, mai per un POST |
| Uso non sicuro della memoria | Rust sicuro e semplice con `forbid(unsafe_code)` |
| Un ordine a una sua stampante che nessuno voleva dare, o la sua chiave in un file o inviata a un altro indirizzo | lettura e ordini sono spenti per impostazione predefinita; ogni ordine richiede `--yes` e uno stato che lo accetti; il file inviato è controllato con i limiti del profilo; nessun ordine imposta da sé una temperatura o muove un asse; la chiave non è mai in un file ed è conservata nel portachiavi per una famiglia e un indirizzo. Il collegamento è HTTP non cifrato: chiunque sulla stessa rete può leggerlo e modificarlo |
| Un comando alla stampante che nessuno voleva dare, o qualcun altro che risponde al suo indirizzo | il collegamento diretto è spento; il certificato è fissato e un altro non riceve un solo byte; riscaldare, muovere, estrudere e avviare sono spenti, confermati uno per uno e confrontati con lo stato della stampante; il codice di accesso resta nel portachiavi |

**Ciò che non è difeso:** un programma scritto in modo pulito non è un programma sicuro da eseguire. I limiti sono quelli dichiarati dai produttori e non sono stati verificati su una macchina; i driver hanno incontrato solo simulatori; non c'è stata una revisione indipendente. Segnala una vulnerabilità in privato (vedi [SECURITY.md](SECURITY.md)).

## 🔌 Interfacce

Le librerie sono `p3dp_core`, `p3dp_formats`, `p3dp_profiles`, `p3dp_gcode`, `p3dp_link`, `p3dp_server_bridge`, `p3dp_slicer` e `p3dp_viewer`; il programma è la libreria `eh3d_phoenix_3dp` e la riga di comando `phoenix-3dp`. Ogni comando stampa il risultato sullo standard output e segnala un errore sullo standard error con un codice di uscita diverso da zero (1 per un fallimento di ciò che era richiesto, 2 per un errore nel comando). L'unico accesso alla rete è il trasporto dei driver e del collegamento al server, e solo verso un indirizzo dato.

```text
phoenix-3dp printers [--vendor NAME] [--tech fdm|msla] [--search TEXT]
phoenix-3dp machines [--search TEXT]
phoenix-3dp machine ID [--nozzle MM] [--process draft|standard|fine|strong [--out FILE] [--force]]
phoenix-3dp import FILE.3mf|FILE.json|FILE.ini [--out SETTINGS] [--force]
phoenix-3dp info MODEL [--printer ID]
phoenix-3dp check-profile ID [--gcode FILE]
phoenix-3dp check-profile --file PROFILE [--gcode FILE]
phoenix-3dp check-profile ID|--file PROFILE --set "key=value;key=value" [--save FILE] [--force]
phoenix-3dp mesh FILE [--max-range MM] [--max-step MM] [--printer ID] [--strict] [--config FILE]
phoenix-3dp calibrate temperature-tower|pressure-advance|retraction|max-flow|flow|first-layer|acceleration|fan --printer ID [--start N] [--end N] [--steps N] [--layers N] [--out FILE.gcode] [--force] [--pick STEP [--save SETTINGS]] [--config FILE]
phoenix-3dp export-profile ID|FILE --target prusa-ini|orca-json [--kind printer|filament|process] [--out FILE] [--force]
phoenix-3dp export-project MODEL --target prusa-ini|orca-json --printer ID --out FILE.3mf [--filament ID] [--process LEVEL] [--settings FILE] [--set "key=value;key=value"] [--name NAME] [--force]
phoenix-3dp link-state --family moonraker|octoprint|prusalink|duet --simulate [--live] [--steps N] [--lang CODE] [--config FILE]
phoenix-3dp server-events --simulate [--events N] [--lang CODE] [--config FILE]
phoenix-3dp my-printers list|status --config FILE [--lang CODE]
phoenix-3dp my-printers set-key|forget-key|fingerprint PRINTER --config FILE [--lang CODE]
phoenix-3dp my-printers pause|resume|cancel|stop PRINTER --config FILE [--yes]
phoenix-3dp my-printers start PRINTER FILE --config FILE [--yes]
phoenix-3dp my-printers upload PRINTER FILE.gcode [--start] --config FILE [--yes]
phoenix-3dp check-sequence MODEL --printer ID --copies N [--process LEVEL] [--settings FILE] [--set "key=value;key=value"] [--turn DEG] [--scale PERCENT] [--collision-settings FILE] [--collision-set "key=value;key=value"] [--gap MM] [--find-gap]
phoenix-3dp bambu-state FILE|--simulate [--seed N] [--steps N] [--upto N] [--lang CODE] [--config FILE]
phoenix-3dp bambu-direct status|fingerprint|set-code|forget-code|forget-certificate --config FILE [--lang CODE]
phoenix-3dp bambu-direct stop|pause|resume|home|light on|off|move X|Y|Z MM|extrude MM|nozzle C|bed C|fan PERCENT|start PATH|start-project NAME [PLATE] --config FILE [--yes]
phoenix-3dp bambu-direct upload FILE.3mf|FILE.gcode --config FILE [--yes]
phoenix-3dp bambu-direct files|fetch NAME.3mf|NAME.gcode FILE --config FILE [--yes]
phoenix-3dp bambu-direct camera PICTURE.jpg [COUNT] --config FILE
phoenix-3dp wss fingerprint|forget --config FILE [--lang CODE]
phoenix-3dp wss remember FINGERPRINT --config FILE [--lang CODE]
phoenix-3dp wss follow [--updates N] --config FILE [--lang CODE]
phoenix-3dp convert IN OUT [--printer ID] [--plate N] [--force]
phoenix-3dp filaments [--printer ID] [--nozzle MM] [--hardened]
phoenix-3dp resins [--kind KIND] [--printer ID] [--part-ml ML]
phoenix-3dp fit MODEL --printer ID [--process LEVEL] [--settings FILE] [--set "key=value;key=value"] [--filament ID] [--nozzle MM] [--hardened] [--turn DEG] [--scale PERCENT] [--copies N] [--gap MM] [--start-gcode FILE] [--end-gcode FILE]
phoenix-3dp slice MODEL|FILE.eh3d --printer ID [--filament-choice database|project] [--no-ask] [--no-project-extras] [--process LEVEL] [--settings FILE] [--set "key=value;key=value"] [--filament ID] [--nozzle MM] [--hardened] [--turn DEG] [--scale PERCENT] [--copies N] [--gap MM] [--start-gcode FILE] [--end-gcode FILE] [--tools ID[:RRGGBB],... [--changes LAYER:TOOL,HEIGHTmm:TOOL] [--multi-settings FILE] [--multi-set "key=value;key=value"] [--head-offsets "tool_1 = X, Y, Z"] [--paint FILE]] [--report] [--out FILE.gcode|FILE.gcode.3mf] [--save-settings FILE] [--force]
phoenix-3dp project FILE.3mf|FILE.bgcode|FILE.gcode|FILE.sl1|FILE.goo|FILE.cbddlp|FILE.ctb [--thumbnail FILE] [--extract-gcode FILE] [--paint FILE [--plate N]] [--force] [--bottom-layers N] [--lift MM] [--light-power MW]
phoenix-3dp project list FILE.eh3d [--json]
phoenix-3dp project save FILE.eh3d [--model MODEL] [--settings FILE] [--printer ID] [--filament ID] [--gcode FILE.gcode] [--start-gcode FILE] [--end-gcode FILE] [--printer-file PROFILE] [--filament-file PROFILE] [--process-file SETTINGS] [--name NAME] [--id ID]
phoenix-3dp project layers FILE.eh3d [--layer N] [--printer ID]
phoenix-3dp project import FILE.eh3d MODEL|FILE.gcode [--printer ID] [--name NAME] [--id ID] [--strict]
phoenix-3dp project open FILE.eh3d [--into DIR] [--printer ID] [--filament-choice database|project] [--no-ask] [--strict] | take FILE.eh3d BRANCH NAME [--printer ID] [--strict] | extract FILE.eh3d BRANCH DIR
phoenix-3dp settings [--search TEXT] [--settings FILE]
phoenix-3dp help [COMMAND]
phoenix-3dp version
phoenix-3dp gui [SETTINGS] [--open MODEL] [--printer ID] [--shot FILE.png [--window TAB] [--size WxH] [--slice] [--demo] [--peek]]  the window (a build with --features gui)
```

## ⚙️ Configurazione

Le impostazioni sono un file di righe `chiave = valore` (`--config FILE`): i limiti dei lettori (`limit_*`), il collegamento al server (`server_address`, `server_token`, `server_machine`, `server_timeout_s`, `server_retries`, `server_mdns`, `server_max_answer_mib`), `direct_mode` (autonomo, spento per impostazione predefinita), `lang` e `default_printer`, i prezzi (`price_filament_per_kg`, `price_resin_per_litre`, `resin_waste_percent`), il rapporto (`report_slowest_layers`, `report_short_layer_s`), la coda (`queue_refuse_duplicates`, `queue_max_waiting`) e fin dove si cerca in un G-code semplice (`limit_gcode_head_kib`, `limit_gcode_tail_kib`, `limit_gcode_thumbnails`), i limiti della mappa del piatto che giudica `mesh` (`mesh_max_range_mm`, `mesh_max_step_mm`, `mesh_limits_<id della stampante> = INTERVALLO,SALTO` per una stampante, e `mesh_strict`: disattivato, superare un limite è un avviso; attivato, un errore). Un profilo di stampante è un altro file dello stesso tipo (`examples/my-printer.cfg`). Una chiave sconosciuta o un valore fuori intervallo è un errore che nomina la sua riga; tutti i valori predefiniti sono prudenti. Vedi `examples/phoenix-3dp.cfg`. La finestra conserva le proprie scelte nello stesso file: `theme` (`dark` o `light`), `grid_mm`, `arrange_gap_mm`, `arrange_on_add`, `ui_hints`, `canvas` (`lines` o `wgpu`: che cosa disegna gli strati dell'anteprima, dal prossimo avvio), `peek_wall_alpha` (quanto sono opache le pareti dell'anteprima quando si guarda dentro), la disposizione dei pannelli in righe che iniziano con `dock.` e, per ogni stampante di cui sono stati cambiati i limiti di temperatura, `printer_limits_<id>`. I limiti degli allegati di un progetto sono `attachments.max_mb` (il file più grande che si allega o si estrae, 1024) e `viewer.max_attachment_mb`, `viewer.max_pdf_mb`, `viewer.max_image_mb`, `viewer.max_text_mb`, `viewer.max_office_mb` e `viewer.max_preview_mb` (ciò che si mostra nel programma), ciascuno un numero intero da 1 a 4096. La chiave di questa postazione (`server_station_key`, sola scrittura, nella sezione Server) accompagna l'accesso perché il server lo conti come fatto in officina; un indirizzo `https://` si raggiunge solo con il certificato del server fissato dalla sua impronta (`server_tls_pin`; `server_tls_pinning = off` accetta qualsiasi certificato, solo per un banco di prova). Il token del server è conservato nel portachiavi del sistema (Gestione credenziali di Windows, portachiavi di macOS o Secret Service), non nel file delle impostazioni; un token trovato nel file vi viene spostato la prima volta. Senza portachiavi resta nel file, leggibile solo dal proprietario, con un avviso (`server_token_keychain = off` lo lascia nel file). Il collegamento diretto con una stampante Bambu Lab ha chiavi proprie, tutte spente o prudenti in partenza: `bambu_direct`, `bambu_host`, `bambu_serial`, `bambu_port`, `bambu_fingerprint`, `bambu_remember_certificate`, `bambu_timeout_s`, `bambu_refresh_s`, `bambu_allow_heat`, `bambu_allow_motion`, `bambu_allow_extrusion`, `bambu_allow_start`, `bambu_max_move_mm`, `bambu_max_extrude_mm`, `bambu_max_nozzle_c`, `bambu_max_bed_c`, `bambu_min_extrude_c`, `bambu_allow_upload`, `bambu_ftps_port`, `bambu_upload_timeout_s`, `bambu_max_upload_mb`, `bambu_camera_port`. Il codice di accesso non è mai una di queste.  Il WebSocket sicuro (`wss://`) verso una stampante Moonraker o OctoPrint ha `wss_link`, `wss_family`, `wss_host`, `wss_port`, `wss_path`, `wss_fingerprint` e `wss_timeout_s`: è spento di serie, si collega solo al certificato la cui impronta è scritta e mai senza di essa. Il comando `wss` e la sezione «Collegamento sicuro» della scheda Dispositivo lo usano: il certificato di un primo utilizzo viene mostrato e memorizzato solo quando lei ne restituisce l'impronta (o spunta di averla confrontata), non ne viene mai scritto un altro sopra, e la chiave API arriva dalla variabile `EH3D_WSS_API_KEY` o si digita per quella esecuzione e non viene mai salvata. Le calibrazioni guidate hanno chiavi proprie, con valori prudenti per un ugello da 0,4 mm e PLA: `calibration_nozzle_mm`, `calibration_layer_mm`, `calibration_filament_mm`, `calibration_nozzle_c`, `calibration_bed_c`, `calibration_speed_mm_s`, `calibration_fan_pct`, `calibration_max_flow_mm3_s`, `calibration_max_retract_mm`, `calibration_max_accel_mm_s2`, `calibration_tower_mm`; `toolset_max_offset_mm` è il massimo scostamento di una testina di un cambia-utensile che viene accettato (40). `collision_settings` indica il file delle impostazioni della verifica dell'ordine di stampa dei pezzi (le misure della testa e del portale; vuoto: valori prudenti che non vengono da un produttore). Le stampanti lette direttamente hanno chiavi proprie: `myprinters_network` e `myprinters_orders`, `myprinters_tls` (entrambe spente) e, per ogni stampante N da 1 a 32, `myprinter_N_name`, `myprinter_N_family` (`moonraker`, `octoprint`, `prusalink` o `duet`), `myprinter_N_address`, `myprinter_N_fingerprint`, `myprinter_N_profile` (necessaria per inviare file) e, per PrusaLink, `myprinter_N_auth` (`digest` o `key`) e `myprinter_N_user`.

Chiudere la finestra (la X o Esci) con l'ugello o il piatto della stampante del collegamento diretto acceso chiede prima: fermare e uscire (i due riscaldatori vengono spenti e la finestra si chiude quando la stampante lo conferma, attendendo `leave_stop_wait` secondi, 10 se non scritto, da 1 a 600) o continuare a lavorare; senza quella conferma propone di riprovare, continuare o uscire senza. Con una stampa in corso sulla stampante (preparazione, stampa o pausa) la finestra dice che la stampa continua sulla stampante quando si chiude: chiuderla o continuare a lavorare; nulla viene fermato e non viene proposto di fermare. Un lavoro sul server EH3D continua senza domande. Provato solo con la stampante simulata.

## 🚀 Avvio rapido

Serve una toolchain Rust stabile (1.88 o successiva). Clona prima EH3D-COMMON accanto a questo repository: da lì viene il client comune del server.

```bash
cargo build --release
cargo test --workspace
cargo test --features gui
cargo run --release -- printers --search bambu
cargo run --release -- info examples/cube-20mm.stl --printer bambu-lab-a1
cargo run --release -- check-profile --file examples/my-printer.cfg --gcode examples/job-too-hot.gcode
cargo run --release -- convert examples/cube-20mm.stl cube.3mf --printer prusa-mk4s
cargo run --release --features gui -- gui   # the window
```

Nella finestra, le voci dei menu senza riga `key_` prendono i tasti dalle righe `key.<voce> = <scorciatoia>` o `none` del file di impostazioni, per esempio `key.edit.orient = Ctrl+F5`; una riga che prende un tasto già in uso, che potrebbe essere digitata in una casella di testo o che usa Esc, Invio o Ctrl+A è rifiutata e la barra di stato dice perché. Un progetto 3MF o un file G-code scritto dalla finestra e poi modificato da un altro programma non viene sovrascritto senza un secondo ordine. **Strumenti > Avvisami delle nuove versioni** (spento finché non lo attivate) chiede a GitHub, al massimo una volta al giorno, l'ultima release e ne controlla il registro firmato; non scarica né installa nulla e non invia nulla su di voi o sui vostri file.

## 🧪 Test

La suite ha 1861 test (`cargo test --workspace` + `cargo test --features gui`, eseguiti su Windows e Linux nella CI), con seme fisso dove c'è casualità. Verificano i casi normali, i casi limite e gli input danneggiati: file tagliati, rumore e intestazioni ostili non vanno mai in panico, e nessuna temperatura di nessuna stampante del catalogo supera il suo limite. La CI esegue anche `cargo fmt --all --check`, `cargo clippy` con gli avvisi come errori e `python -I tools/ci_validate.py`.

## 🏗️ Compilazione e rilascio

La versione vive in `Cargo.toml` e in `eh3d.project.json`; ogni versione ha la sua voce in [CHANGELOG.md](CHANGELOG.md). `build.bat` / `build.sh` compilano il programma, `test.bat` / `test.sh` eseguono i test e `run.bat` / `run.sh` lo eseguono con un esempio. Le versioni sono pubblicate su GitHub con programmi già pronti per Windows (64 e 32 bit), Linux (64 bit) e macOS (Apple silicon e Intel): ogni pacchetto, `phoenix-3dp-<versione>-<sistema>.zip` o `.tar.gz`, arriva con i suoi file `.sha256` e `.sig`. I pacchetti contengono accanto al programma la libreria PDF del visualizzatore degli allegati (PDFium) con le sue licenze e avvertenze.

## 📂 Struttura del repository

<p align="center">
  <img src="images/repository-structure.svg" alt="Struttura del repository EH3D-PHOENIX-3DP" width="100%">
</p>

<details>
<summary>Versione testuale dell'albero</summary>

```text
EH3D-PHOENIX-3DP/
├── crates/
│   ├── p3dp-core/                               unità, mesh e controlli, limiti, JSON, impostazioni
│   ├── p3dp-formats/                            lettori di STL, OBJ, 3MF, progetti, bgcode, commenti del G-code e resina; scrittori, ZIP, PNG
│   ├── p3dp-profiles/                           stampanti da fatti pubblici, filamenti, resine, il file di profilo e le sue modifiche
│   ├── p3dp-gcode/                              scrittori di G-code per quattro dialetti, il controllore
│   ├── p3dp-link/                               driver, stato normalizzato, TCP, simulatori, Bambu LAN e i suoi comandi
│   ├── p3dp-tls/                                il TLS del collegamento diretto alla stampante
│   ├── p3dp-server-bridge/                      impostazioni del collegamento al server, client del plugin, regole e quadro della coda
│   ├── p3dp-slicer/                             lo slicer: strati, perimetri, riempimento, ponti, supporti, skirt, brim, raft, G-code
│   └── p3dp-viewer/                             il modello del visualizzatore 3D: camera, selezione, strati, spostamenti
├── src/
│   ├── lib.rs                                   la libreria del programma: ciò che usano la riga di comando e la finestra
│   ├── main.rs                                  la riga di comando e l'avvio della finestra
│   ├── cli.rs                                   i comandi: printers, info, check-profile, convert, filaments, resins, slice, project, version
│   ├── eh3dfile.rs                              il ramo 3dp/ di un progetto della suite
│   ├── eh3dcli.rs                               i comandi di un progetto della suite
│   ├── gui/suite.rs                             la finestra del progetto della suite
│   ├── app_state.rs                             lo stato della finestra senza finestra: schede, stampante, modello, rapporti, dispositivo simulato
│   ├── bambu_view.rs                            pannelli Bambu Lab in sola lettura: stato, temperature, AMS, errori
│   ├── hms_plain.rs                             i codici di salute di una Bambu Lab in parole semplici
│   ├── bambu_files.rs                           il caricamento e la telecamera del collegamento diretto per la finestra, ciascuno nel suo thread
│   ├── wss_link.rs                              impostazioni del WebSocket sicuro e primo uso di un certificato
│   ├── wss_cli.rs                               il comando wss
│   ├── wss_view.rs                              ciò che la finestra fa con il collegamento sicuro
│   ├── wss_words.rs                             testi del collegamento sicuro in otto lingue
│   ├── my_printers.rs                           le sue stampanti: impostazioni, chiavi, vista unica e ordini confermati
│   ├── mine_cli.rs                              il comando my-printers
│   ├── mine_words.rs                            i testi delle sue stampanti in otto lingue
│   ├── gui/fleet.rs                             la vista unica di tutte le stampanti nella finestra
│   ├── ribbon.rs                                cosa contiene la barra multifunzione
│   ├── glyphs.rs                                i disegni dei pulsanti
│   ├── config.rs                                il file di impostazioni: limiti, collegamento al server, lingua, stampante predefinita, prezzi, rapporto e coda
│   ├── demo.rs                                  il modello dimostrativo per le immagini: un calice tornito da pochi raggi
│   ├── device.rs                                le stampanti del server, la coda e le sue regole, un avvio confermato, l'arresto di emergenza
│   ├── i18n.rs                                  i testi del programma nelle otto lingue
│   ├── keys.rs                                  le scorciatoie da tastiera: lo schema della famiglia, uno proprio e le modifiche
│   ├── lists.rs                                 gli elenchi di stampanti e di filamenti con i loro filtri
│   ├── limits_ui.rs                             modificare e conservare i limiti di temperatura di una stampante, con gli avvisi di una modifica
│   ├── look.rs                                  i colori, il marchio e i disegni della finestra e la sua disposizione per dimensione
│   ├── objects.rs                               i pezzi sul piano: posizionare, ruotare, scalare, orientare, disporre
│   ├── outside.rs                               i file scritti dalla finestra e modificati da un altro programma
│   ├── panels.rs                                i pannelli, le aree di lavoro e i menu della finestra come dati
│   ├── preflight.rs                             cosa guardare prima di stampare, dal database dei materiali
│   ├── preview.rs                               elaborare dalla finestra, il cursore degli strati, il piano sullo schermo, il rapporto
│   ├── project.rs                               il progetto: un modello e la sua stampante nel pacchetto 3MF proprio
│   ├── report.rs                                le parole dei rapporti: elaborazione, resina, miniature e modifiche dei profili, nelle otto lingue
│   ├── server_ui.rs                             le impostazioni del server, lo stato del collegamento e l'accesso, sul pannello della suite
│   ├── shade.rs                                 l'aspetto solido della vista 3D: poligoni ombreggiati, il piano, le viste standard e la selezione
│   ├── shot.rs                                  la modalità immagine della finestra (--shot) e il file PNG che scrive
│   ├── slice_job.rs                             l'elaborazione in background e la stima della barra di avanzamento
│   ├── studio.rs                                il tavolo di lavoro di Prepara: pezzi, camera, elaborazione in background, stime
│   ├── userkeys.rs                              i tasti che l'utente assegna alle altre voci dei menu
│   ├── view.rs                                  la camera orbitale che trasforma una mesh in linee per l'anteprima
│   └── gui.rs                                   la finestra (egui, funzione gui): barre, pannelli e vista 3D; trasmette ciò che fa la persona
├── tests/
│   ├── end_to_end.rs                            test da un modello a un programma a una stampante simulata
│   ├── bambu_direct.rs                          il collegamento diretto con una stampante simulata in TLS
│   ├── bambu_upload.rs                          il caricamento, l'avvio di un progetto e la telecamera con una stampante simulata in TLS
│   ├── wss_link.rs                              il collegamento sicuro contro un server TLS su questo computer
│   ├── my_printers.rs                           le sue stampanti contro server di prova su questo computer
│   ├── eh3dfile.rs                              test del progetto della suite
│   ├── examples.rs                              test che i file di examples/ funzionino con i comandi
│   ├── fuzz.rs                                  test di fuzzing con seme fisso: file tagliati, danneggiati e ostili
│   ├── readme.rs                                test che i README dicano la verità: il numero di test e i comandi
│   ├── safety.rs                                test che nessuna temperatura di nessuna stampante del catalogo superi il suo limite
│   └── reqs.rs                                  test del registro dei requisiti
├── examples/
│   ├── cube-20mm.stl                            un cubo da 20 mm come STL di testo
│   ├── cube-20mm.obj                            lo stesso cubo come OBJ
│   ├── phoenix-3dp.cfg                          il file di impostazioni con ogni chiave e il suo valore predefinito
│   ├── my-printer.cfg                           un profilo di stampante scritto a mano (una macchina Klipper)
│   ├── job-safe.gcode                           un programma che rispetta i limiti di quel profilo
│   ├── job-too-hot.gcode                        un programma che li supera su due righe
│   ├── start-prime-line.gcode                   un esempio delle tue righe di inizio
│   ├── end-park.gcode                           un esempio delle tue righe di fine
│   └── bambu-capture.json                       una cattura di messaggi di una Bambu Lab, scritta a mano
├── docs/
│   ├── REQUIREMENTS.md                          il registro dei requisiti: stato, evidenza e test di ciascuno
│   ├── SCOPE.md                                 a cosa serve, cosa non farà e cosa non decide mai
│   ├── STATUS.md                                cosa esiste, cosa manca e cosa è ancora aperto
│   ├── THREAT_MODEL.md                          il modello delle minacce: cosa si protegge, di cosa non ci si fida
│   ├── ARCHITECTURE.md                          il programma crate per crate
│   ├── ROADMAP.md                               i nove passi dalla base a un programma completo
│   ├── NOT_YET.md                               cosa non è ancora fatto e di cosa ha bisogno ogni parte
│   ├── SERVER.md                                come si integra il programma con il server EH3D
│   ├── architecture.json                        dati dell'immagine di Architettura
│   └── structure.json                           dati dell'immagine di Struttura
├── tools/                                       controllo della CI e del README e strumenti per le immagini
├── images/                                      icona e loghi, banner, i due diagrammi e le immagini degli spazi di lavoro
├── .github/                                     workflow di CI e di rilascio, modelli di issue e pull request
├── eh3d.project.json                            manifesto: versione, ruolo, maturità e comando di build
├── Cargo.toml                                   il workspace e i suoi crate
├── rust-toolchain.toml                          la toolchain Rust fissata
├── CHANGELOG.md                                 cosa è cambiato in ogni versione
├── AGENTS.md                                    le regole per chi modifica il repository
├── SECURITY.md SUPPORT.md                       come segnalare una vulnerabilità e dove chiedere
└── CONTRIBUTING.md CODE_OF_CONDUCT.md LICENSE   come contribuire, il codice di condotta e la licenza
```

</details>

## 🗺️ Roadmap e limiti noti

**Limiti noti oggi**

* Lo slicer è piccolo: i supporti sono semplici (diritti, o rami ad albero con `support_style = tree`, mai stampati; gli strati di interfaccia sono solo linee più fitte), i ponti non sono rifiniti, più materiali solo per altezza (niente pittura dei colori su una superficie), e nessuna stampa ne è uscita su una stampante.
* Nessuna stampante è stata collegata, nemmeno la Bambu Lab A1 o la P1S; ogni profilo dice `verified = false`.
* Il lettore 3MF prende la mesh, i componenti e l'estensione di produzione, la pittura di triangoli interi e gli slot del filamento; le regioni come i modificatori e i blocchi dei supporti restano fuori, e la pittura di una parte di triangolo non viene letta. I progetti di altri programmi non vengono mai modificati.
* I driver di Moonraker e OctoPrint hanno un trasporto HTTP semplice, provato solo con una porta di questo computer e i simulatori; TLS solo per un indirizzo `https://` con il certificato fissato (`myprinters_tls`, spento di default); la spinta via WebSocket di Moonraker, quella via SockJS di OctoPrint e il flusso di eventi del server hanno incontrato solo server in memoria. Il collegamento Bambu, diretto o tramite il server, ha incontrato solo simulatori: nessuna stampante vera è stata letta o comandata, anche il caricamento dei file e la telecamera hanno incontrato solo quel simulatore, e il cloud di Bambu non ne fa parte.
* La finestra (cinque aree di lavoro nel telaio ancorabile della suite) non è stata vista su uno schermo da una persona; le immagini del README sono disegni fatti dal suo modello.

**Prossimi passi**

* H1: provare su uno schermo il disegno con wgpu del visualizzatore 3D (si compila, disattivato di default) e la riparazione delle mesh.
* H2: un cubo di calibrazione stampato su una macchina reale (il riempimento a griglia e giroide, le giunzioni, la larghezza variabile, i ponti e i supporti semplici sono scritti e provati su forme a seme fisso).
* H3: l'editor dei profili con ereditarietà e la sincronizzazione dei profili con il server.
* Da H4 a H6: l'altezza di strato adattiva, il resto delle impostazioni di qualità, il riempimento avanzato, la pittura dei supporti, la prova di stampa dei supporti ad albero (affettati con `support_style = tree`, disattivato di default), e la pittura dei colori.
* H7: la spinta via WebSocket su una stampante vera (scritta, provata solo con server in memoria), la prima stampante vera sul collegamento diretto Bambu, con il caricamento dei file e la telecamera (entrambi scritti e provati solo con il simulatore). I driver di PrusaLink e Duet sono scritti e hanno incontrato solo una stampante in memoria scritta in questo repository.
* H8: profili con prove di macchine reali (una Bambu Lab A1 e una P1S sono le prime previste), le calibrazioni guidate stampate su una macchina vera (il comando `calibrate` le scrive e nessuna è stata stampata) e una simulazione delle collisioni che guardi le forme e non solo le scatole dei pezzi (i piatti e l'ordine di stampa di un pezzo dopo l'altro esistono per le scatole). L'intero piano è in `docs/ROADMAP.md`.

## 🌍 Lingue

Il README e i testi esistono in inglese, spagnolo, francese, italiano, tedesco, cinese, giapponese e portoghese europeo.

## 🔗 Progetti correlati

* [EH3D-COMMON](https://github.com/JuanenRac/EH3D-COMMON): i crate condivisi, tra cui il client comune del server
* [EH3D-SERVER](https://github.com/JuanenRac/EH3D-SERVER): il server della suite, dove sono previste le stampanti, la coda e i permessi
* [EH3D-STUDIO](https://github.com/JuanenRac/EH3D-STUDIO): il pannello di configurazione della suite
* [EH3D-PHOENIX-LASER](https://github.com/JuanenRac/EH3D-PHOENIX-LASER): incisione e taglio laser, il programma gemello della stessa famiglia
* [EH3D-PHOENIX-PNP](https://github.com/JuanenRac/EH3D-PHOENIX-PNP): pick and place, il programma gemello della stessa famiglia
* [EH3D-SUITE-LAUNCHER](https://github.com/JuanenRac/EH3D-SUITE-LAUNCHER): l'hub che trova e avvia i programmi della suite

## 📚 Documentazione

* [Registro delle modifiche](CHANGELOG.md)
* [Ambito](docs/SCOPE.md): a cosa serve il programma, cosa non farà e cosa non decide mai.
* [Requisiti](docs/REQUIREMENTS.md): il registro delle capacità, lo stato di ciascuna e il test che la mostra.
* [Stato](docs/STATUS.md): cosa esiste, cosa manca e cosa è ancora aperto.
* [Modello delle minacce](docs/THREAT_MODEL.md): cosa protegge il programma, di cosa non si fida e cosa resta aperto.
* [Non ancora](docs/NOT_YET.md): buone idee lasciate fuori da questa versione.
* [Regole per modificare il repository](AGENTS.md): le regole per chi modifica il repository.
* [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): Architettura del programma, crate per crate
* [docs/ROADMAP.md](docs/ROADMAP.md): Roadmap: i nove passi dalla base a un programma completo
* [docs/SERVER.md](docs/SERVER.md): Come si integra il programma con il server EH3D
* [docs/architecture.json](docs/architecture.json): Dati delle due immagini

## 🤝 Contribuire e comunità

* Prima di una pull request eseguite `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` e `python -I tools/ci_validate.py`: tutto deve passare. Vedi [CONTRIBUTING.md](CONTRIBUTING.md) e il [codice di condotta](CODE_OF_CONDUCT.md).
* Il README esiste in otto lingue: una modifica al testo si fa in tutti e otto i file, e le due immagini sono disegnate da `docs/architecture.json` e `docs/structure.json` con `tools/make_architecture.py` e `tools/make_structure.py`.
* Segnalate una vulnerabilità in privato: [SECURITY.md](SECURITY.md). Domande, idee e segnalazioni: electrohobby3d@gmail.com ([SUPPORT.md](SUPPORT.md)).

## 👤 AUTORE

**JuanenRac (Electro Hobby 3D)** · electrohobby3d@gmail.com

## 📜 LICENZA

Software: GPL-3.0-or-later. Vedi [LICENSE](LICENSE). I progetti hardware della suite usano la CERN OHL-S.
