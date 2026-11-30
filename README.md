<p align="right"><a href="README.en.md">🇬🇧 English</a> · 🇮🇹 Italiano</p>

<p align="center">
  <img src="docs/v4/hero.webp" alt="Cedro: ogni file, nel formato che ti serve. Windows e Linux">
</p>

<p align="center">
  <a href="https://github.com/realfulvio/cedro/releases/latest"><img alt="Ultima versione" src="https://img.shields.io/github/v/release/realfulvio/cedro?color=6B3FC4&label=versione&style=for-the-badge"></a>
  <img alt="Windows 10 e 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-1C1626?style=for-the-badge">
  <img alt="Linux Wayland" src="https://img.shields.io/badge/Linux-KDE%20%7C%20GNOME-1C1626?style=for-the-badge">
  <a href="#cedro-4-labs-beta"><img alt="Cedro 4 Labs: beta" src="https://img.shields.io/badge/Cedro%204%20Labs-beta-F2B631?style=for-the-badge"></a>
  <a href="https://github.com/realfulvio/cedro/releases/latest"><img alt="Analizzato con VirusTotal" src="https://img.shields.io/badge/analizzato%20con-VirusTotal-1C1626?style=for-the-badge"></a>
  <a href="LICENSE"><img alt="Licenza MIT" src="https://img.shields.io/badge/licenza-MIT-1C1626?style=for-the-badge"></a>
</p>

<p align="center">
  <b>🌐 Sito ufficiale: <a href="https://cedrolabs.app">cedrolabs.app</a></b>
  &nbsp;·&nbsp; <a href="https://cedrolabs.app/novita.html">Novità</a>
  &nbsp;·&nbsp; <a href="https://cedrolabs.app/formati.html">Che file hai?</a>
</p>

<p align="center">
  <a href="#scarica-e-installa"><b>⬇ Scarica</b></a>
  &nbsp;·&nbsp; <a href="#come-si-usa">Come si usa</a>
  &nbsp;·&nbsp; <a href="#novità-delle-ultime-versioni">Novità</a>
  &nbsp;·&nbsp; <a href="#cosa-converte">Formati</a>
  &nbsp;·&nbsp; <a href="#più-di-una-conversione">Strumenti</a>
  &nbsp;·&nbsp; <a href="#trascrizione-e-riassunto">Trascrizione</a>
  &nbsp;·&nbsp; <a href="#cedro-4-labs-beta">Cedro 4 Labs</a>
  &nbsp;·&nbsp; <a href="#tutti-i-rilasci">Rilasci</a>
  &nbsp;·&nbsp; <a href="#domande">Domande</a>
</p>

## Cos'è

**Cedro è un programma a sé: un progetto unico nel suo genere e indipendente.** Non è la copia di un convertitore e non dipende da servizi online né da altri programmi: è scritto da zero, interamente in **Rust**, con un motore suo per immagini, PDF, documenti, audio e video. Il codice è aperto, l'interfaccia è in italiano e in inglese (segue la lingua del sistema).

Un'unica finestra, tante attività: **cambia formato** a foto, audio, video e documenti; **lavora sui PDF** (unisci, dividi, comprimi, porta in Word o Excel, anche le scansioni con l'OCR; **modifica** il testo, riordina le pagine, evidenzia, compila i moduli e oscura davvero); **trascrive le riunioni**, riconosce **chi parla** e scrive il **riassunto**; **scarica video e audio** dal web (anche link diretti, HLS e DASH); **firma** con chiavetta o smart card (CNS) e verifica i file firmati. Il file resta al centro, i comandi sono tutti in vista, e la copia nuova compare accanto all'originale, che non si tocca.

Tutto avviene **sul tuo computer**: i file non vengono caricati da nessuna parte.

Sei un laboratorio biotech, veterinario o di ricerca? C'è anche **[Cedro 4 Labs](#cedro-4-labs-beta)**, ora in beta, che legge anche gli export degli strumenti.

👉 **Sito ufficiale, con novità e guida ai formati: [cedrolabs.app](https://cedrolabs.app)**

## Novità delle ultime versioni

Dalla 0.56 alla **0.63** (20–30 novembre 2026):

- **0.63.0, editor PDF con pagine, OCR e testo e logo nuovo.** Organizzi, inserisci (anche dallo scanner), estrai, dividi, unisci e ritagli le pagine; l'OCR segna le parole incerte da rivedere e raddrizza la scansione; il testo si seleziona col trascinamento e si sostituiscono i caratteri. Nuovi logo e icone.
- **0.62.0, download molto più veloci.** Modelli e componenti arrivano a blocchi con otto connessioni e ripresa (un modello da 487 MB da 70 a 10 secondi), con server di riserva e controllo SHA-256. **Video dal web** scarica da solo link diretti a file, HLS e DASH, senza yt-dlp.
- **0.61.0, Cedro 4 Labs più ordinata.** Campo «Campione» sempre in vista, file in coda in un elenco con caselle come in Esplora file, riga di stato in fondo.
- **0.60.0 e 0.60.1, Cedro 4 Labs legge gli strumenti di laboratorio.** 34 formati (lettori di piastre, qPCR, spettrofotometri, contacellule, multiplex): trascini l'export e vedi la piastra con i valori veri, ruoli dei pozzetti, Excel pulito o Allotrope.
- **0.59.0, «Modifica» nella scheda PDF.** Riscrivi e aggiungi testo, evidenzia, note, timbri, forme, immagini, compili e crei campi di modulo e oscuri davvero; si salva sempre una copia.
- **0.58.1, parte anche su un Windows appena installato.** Il runtime di Visual C++ è dentro il programma: niente più «VCRUNTIME140.dll non trovato».
- **0.57.0 e 0.58.0, termini tecnici dettati giusti.** Circa 2000 termini di veterinaria, anatomia patologica e laboratorio corretti dopo la trascrizione.
- **0.56.0, trascrizione molto più precisa.** Rilevatore di parlato (niente frasi ripetute né parole inventate sui silenzi) e ogni livello sale di un gradino: Veloce = large-v3-turbo, Buona = large-v3, Massima = large-v3 con ricerca più ampia.

Il dettaglio di ogni versione è nel [registro](docs/RILASCI.md) e sul [sito](https://cedrolabs.app/novita.html).

## Come appare

<p align="center">
  <img src="docs/v4/converti.webp" width="49%" alt="Cedro, pagina Converti: il file grande al centro e tutti i formati a destra">
  <img src="docs/v4/pdf.webp" width="49%" alt="Cedro, pagina PDF: anteprima delle pagine e le cose che puoi fare">
</p>
<p align="center">
  <img src="docs/v4/trascrivi.webp" width="49%" alt="Cedro, pagina Trascrivi: precisione a tre livelli, avanzamento e testo">
  <img src="docs/v4/video.webp" width="49%" alt="Cedro, pagina Video dal web: incolla il link, scegli video o solo audio">
</p>
<p align="center">
  <img src="docs/v4/firma.webp" width="49%" alt="Cedro, pagina Firma: firma con chiavetta o CNS, apri e verifica">
  <img src="docs/v4/tinte.webp" width="49%" alt="Le quattro tinte di Cedro: Cedro, Notte, Bosco e Carta">
</p>

In *Impostazioni › Aspetto* ci sono **Cedro Melanzana, Cedro Notte, Cedro Bosco, Cedro Carta e Cedro for Labs**, con la vista **Semplice** o **Completa** a un clic. Le preferenze dei temi ritirati passano automaticamente a **Melanzana**, conservando qualità, vista e le altre impostazioni.

## Scarica e installa

| Il tuo dispositivo | Cosa scaricare |
| --- | --- |
| **Windows 10 e 11** | [`Cedro-Setup-….exe`](https://github.com/realfulvio/cedro/releases/latest) |
| **Windows 10 e 11, portable** | [`Cedro-Portable-….-x64.zip`](https://github.com/realfulvio/cedro/releases/latest): estrai e apri `cedro.exe`, niente da installare; dati e impostazioni restano nella cartella `Dati` accanto all'exe (solo x64) |
| **Linux** (Wayland con KDE Plasma o GNOME) | [`cedro-….-linux-x64.tar.gz`](https://github.com/realfulvio/cedro/releases/latest): estrai e lancia `./install.sh`, senza permessi di amministratore |

**Windows:** doppio clic sull'installatore (si installa solo per il tuo utente, senza diritti di amministratore). Alla prima esecuzione Windows può dire «Windows ha protetto il PC», perché l'installatore non è ancora firmato: *Ulteriori informazioni*, poi *Esegui comunque*. A fine installazione lascia spuntato **Avvia Cedro**: non si apre una finestra, compare l'icona vicino all'orologio.

**Linux:** Cedro resta nell'area di notifica e scrive da solo i menu del file manager. Su GNOME serve l'estensione AppIndicator per vedere l'icona.

Le versioni attuali sono per **Windows x64 e Linux x64**. Dopo la prima installazione si aggiorna da solo. Per toglierlo: *Impostazioni di Windows, App, Cedro* (Linux: `./install.sh --uninstall`).

**Controllo antivirus:** ogni file di ogni release viene analizzato in automatico su [VirusTotal](https://www.virustotal.com) con più di 70 antivirus; il risultato, con il link al rapporto di ciascun file, è in fondo alle note della [release](https://github.com/realfulvio/cedro/releases/latest). Nessuno può garantire «zero virus» per sempre, ma puoi verificarlo tu stesso: confronta anche lo SHA-256 del file scaricato con quello del rapporto.


## La ruota con il clic destro

Oltre alla finestra, Cedro ha la **ruota**: si accende in *Impostazioni › Ruota*.

1. Tieni premuto un tasto.
2. Fai **clic destro** su un file: in Esplora file, sul desktop, nel file manager o in una finestra Apri/Salva.
3. Clic sinistro sulla fetta che vuoi. Esc, o un clic fuori dalla ruota, annulla.

| Tasto | Ruota | Cosa fa |
| --- | --- | --- |
| **Shift** | Conversione | Cambia formato: foto, documenti, PDF, audio, video |
| **Ctrl** | Strumenti | Comprime, scala, bianco e nero, ruota, toglie i metadati, legge il testo (OCR) |
| **Alt** | Azioni | Duplica, copia il percorso, crea uno ZIP |

Le fette cambiano con il tipo di file. Se non sai da dove partire, apri la **Guida** dall'icona: sei passi animati.

<p align="center">
  <img src="docs/v4/ruote.webp" width="760" alt="La ruota di Cedro: a sinistra le conversioni su una foto, a destra gli strumenti">
</p>


## Cosa converte

| Tipo | Formati | Con Shift |
| --- | --- | --- |
| Immagini | PNG, JPEG, WebP, AVIF, JPEG XL, **SVG**, BMP, GIF, TIFF, ICO, TGA, QOI, PNM, HDR, OpenEXR, DDS | altro formato, PDF con testo cercabile; nel pannello Conversioni anche AVIF, JPEG XL (senza perdita), ICO, TGA, QOI, PNM, HDR, OpenEXR |
| Documenti | DOCX, DOC, ODT, RTF | PDF |
| Testo | TXT, MD, CSV, JSON, HTML, XML | altro testo, PDF |
| PDF | PDF | JPG, **Word modificabile** |
| Audio | WAV, MP3, OGG, **Opus**, M4A, AAC, FLAC, AIFF, CAF | WAV, MP3; nel pannello anche FLAC, Opus, AIFF |
| Video | MP4, WebM, MOV, MKV, AVI | MP4 |
| Archivi | ZIP | foto in WebP/JPEG/PNG, audio in MP3/WAV, documenti in PDF: converte i file dentro lo ZIP e lo rifà |

**PDF in Word:** titoli con stili veri, paragrafi, tabelle vere (celle, sfondi, bordi, intestazione ripetuta tra le pagine), elenchi puntati e numerati, testo su più colonne e grafici al loro posto, modificabili come in un editor professionale. Le scansioni vengono lette con l'OCR in italiano.
**Foto dal telefono:** vengono raddrizzate in automatico.
**Riconosce i file dal contenuto:** una foto WebP chiamata «.jpg» si converte lo stesso. **Nome dei file a modello** (`%nome%_%data%`) nel pannello Conversioni.

## Più di una conversione


**Conversioni.** Dal menu dell'icona apri il pannello: trascini file anche di tipi diversi, scegli formato, strumenti, qualità e cartella, e premi il pulsante in basso. Ogni categoria ha le sue opzioni: foto (dimensioni, raddrizza, sfondo bianco), documenti (formato pagina, caratteri incorporati, segnalibri, PDF/A-1b validato con veraPDF, password), PDF (OCR, tabelle, colonne, pagine come `1-3,5`, risoluzione), testo, audio (kbps, canali, volume, tagli, tag) e video (risoluzione, fps, senza audio, ottimizzato per il web). Se il nome esiste già: aggiungi `-2`, sostituisci, salta o chiedi ogni volta.

**Editor PDF.** Dalla scheda PDF, «Modifica»: riscrivi e aggiungi testo, evidenzia, sottolinea, note, timbri, forme e immagini, compili e crei campi di modulo, **oscuri davvero** (il testo sparisce dal file). In più organizzi le pagine (inserisci, anche dallo scanner, estrai, dividi, unisci, ritaglia) e l'OCR segna le parole incerte da rivedere. Salva sempre una copia «…-modificato.pdf», mai sopra l'originale.

**Video dal web.** Incolla il link: i siti passano da yt-dlp, mentre i link diretti a file audio o video, HLS (.m3u8) e DASH (.mpd) li scarica Cedro da solo, otto pezzi alla volta.

### Trascrizione e riassunto


**Trascrizione.** Da audio e video a un documento Word, a un testo o ai sottotitoli, in italiano e in locale (whisper.cpp). Sceglie da solo la variante giusta per il tuo processore e usa la scheda video con Vulkan quando c'è. Tre livelli di precisione basati su large-v3 (Veloce, Buona, Massima), con rilevatore di parlato che evita frasi ripetute e parole inventate sui silenzi, correzione dei termini tecnici (circa 2000 voci di veterinaria e laboratorio) e una barra di avanzamento con il tempo che resta.

**Chi parla.** Riconosce gli interlocutori e li colora; dai un nome a ogni voce nella scheda «Chi parla» e il nome vale in tutto il documento.

**Riassunto AI.** Con un clic un piccolo modello in italiano (llama.cpp, Qwen3.5-4B) scrive il riassunto e «chi ha detto cosa». Si carica solo quando lo chiedi e poi si spegne. Cifre e voti dubbi sono segnati *da controllare*.


Componenti esterni come yt-dlp, deno, ffmpeg e il motore di trascrizione si scaricano al primo uso (a blocchi, con otto connessioni e ripresa) e si **aggiornano da soli**; le licenze sono in *Informazioni*.

## Cedro 4 Labs (beta)

<p align="center">
  <img src="docs/v4/labs.webp" width="900" alt="Cedro 4 Labs: la finestra a pagine con le attività di laboratorio">
</p>

**Cedro 4 Labs** è l'aspetto di Cedro pensato per laboratori biotech, veterinari e di ricerca, e per il loro ufficio: sei attività al posto dei tipi di file («Salva immagini e vetrini», «Togli i nomi», «Prepara una figura», «Converti dati e piastre», «Firma e manda referti», «Trascrivi e riassumi»), più le pagine di sempre. Dalla 0.61 la finestra è quella di sempre, più ordinata: campo «Campione» in alto, elenco dei file in coda con caselle, riga di stato in fondo. Si sceglie nell'installatore o in *Impostazioni › Aspetto*.

> ⚠️ **È in fase beta: alcune funzionalità mancano ancora e altre vanno rifinite.** Se lo usi in laboratorio, controlla i risultati e segnalaci cosa non torna.

| | Cosa c'è già | Cosa manca |
| --- | --- | --- |
| Immagini | Vetrini digitali Aperio `.svs`, Hamamatsu `.ndpi`, 3DHistech `.mrxs` e Olympus `.vsi` in immagine e in copia anonima, DICOM (anche anonimizzato, anche da CD o chiavetta con DICOMDIR), Zeiss CZI, ND2 e LIF, OME-TIFF, figura per articolo con barra di scala | Altri formati di vetrino (Leica, Philips) |
| Dati | CSV/TSV ↔ Excel con la mappa delle piastre a colori, **export di 34 formati di strumenti** (lettori di piastre, qPCR e PCR digitale, spettrofotometri, contacellule, multiplex) con ruoli dei pozzetti e uscita Excel, CSV o Allotrope, pacchetto dati con impronte SHA-256 (BagIt), registro dei lavori in Excel | — |
| Privacy | Toglie nomi, autori, GPS e dati nascosti da PDF, Office, foto e DICOM | Altri formati proprietari |
| Voce | Trascrizione con glossario veterinario, riassunto, referti dettati già impaginati (logo, caso, specie, campione) che restano «bozza» finché numeri e parole decisive non sono confermati | — |

Tutto resta sul computer, come in Cedro standard. Un laboratorio che manca di un formato o di una funzione può [aprire una segnalazione](https://github.com/realfulvio/cedro/issues).

## Tutti i rilasci

Dal 21 ottobre 2026 sono uscite **oltre 110 versioni** per Windows e Linux. Le ultime:

| Versione | Data | Novità |
| --- | --- | --- |
| [0.63.0](https://github.com/realfulvio/cedro/releases/tag/v0.63.0) | 30/11 | Editor PDF con pagine, OCR e testo; logo nuovo |
| [0.62.0](https://github.com/realfulvio/cedro/releases/tag/v0.62.0) | 30/11 | Download molto più veloci, HLS e DASH senza yt-dlp |
| [0.61.0](https://github.com/realfulvio/cedro/releases/tag/v0.61.0) | 26/11 | Cedro 4 Labs più ordinata: campione, elenco file, riga di stato |
| [0.60.1](https://github.com/realfulvio/cedro/releases/tag/v0.60.1) | 26/11 | Correzioni della lettura degli strumenti |
| [0.60.0](https://github.com/realfulvio/cedro/releases/tag/v0.60.0) | 25/11 | Cedro 4 Labs legge 34 formati di strumenti di laboratorio |
| [0.59.0](https://github.com/realfulvio/cedro/releases/tag/v0.59.0) | 24/11 | Modifica i PDF dentro Cedro |
| [0.58.1](https://github.com/realfulvio/cedro/releases/tag/v0.58.1) | 23/11 | Parte anche su un Windows appena installato |
| [0.58.0](https://github.com/realfulvio/cedro/releases/tag/v0.58.0) | 20/11 | Termini dei referti ancora più giusti |
| [0.57.0](https://github.com/realfulvio/cedro/releases/tag/v0.57.0) | 20/11 | Termini tecnici dettati giusti molto più spesso |
| [0.56.0](https://github.com/realfulvio/cedro/releases/tag/v0.56.0) | 20/11 | Trascrizione molto più precisa (large-v3, rilevatore di parlato) |
| [0.55.0](https://github.com/realfulvio/cedro/releases/tag/v0.55.0) | 19/11 | Più veloce e più leggero |
| [0.49.0](https://github.com/realfulvio/cedro/releases/tag/v0.49.0) | 13/11 | Word, Excel e HEIC senza Office |
| [0.47.0](https://github.com/realfulvio/cedro/releases/tag/v0.47.0) | 12/11 | Sei lingue |
| [0.44.0](https://github.com/realfulvio/cedro/releases/tag/v0.44.0) | 12/11 | Nuovo aspetto «Cedro» a pagine con quattro tinte |
| [0.43.0](https://github.com/realfulvio/cedro/releases/tag/v0.43.0) | 12/11 | Cedro 4 Labs con la finestra a pagine |
| [0.41.0](https://github.com/realfulvio/cedro/releases/tag/v0.41.0) | 12/11 | Versione portable per Windows |
| [0.38.0](https://github.com/realfulvio/cedro/releases/tag/v0.38.0) | 10/11 | Firma con chiavetta USB o smart card |
| [0.31.0](https://github.com/realfulvio/cedro/releases/tag/v0.31.0) | 03/11 | Riassunto AI delle riunioni |
| [0.26.10](https://github.com/realfulvio/cedro/releases/tag/v0.26.10) | 29/10 | Unire e dividere i PDF |
| [0.22.0](https://github.com/realfulvio/cedro/releases/tag/v0.22.0) | 27/10 | Interfaccia in inglese |
| [0.6.0](https://github.com/realfulvio/cedro/releases/tag/v0.6.0) | 21/10 | Cedro arriva su Linux |
| [0.1.0](https://github.com/realfulvio/cedro/releases/tag/v0.1.0) | 21/10 | Prima versione |

**[→ Il registro completo, versione per versione](docs/RILASCI.md)** · [tutte le release su GitHub](https://github.com/realfulvio/cedro/releases)

## Domande

**Cambia il file originale?** No, crea sempre una copia accanto.
**Serve internet?** Solo per gli aggiornamenti e per scaricare i componenti la prima volta (e, ovviamente, per YouTube e Video dal web).
**Perché Windows mi avvisa?** L'installatore non ha ancora la firma digitale a pagamento. Il codice è aperto e lo puoi controllare qui.
**E su Mac?** Per ora no: Windows e Linux (Wayland).
**Dov'è il sito?** [cedrolabs.app](https://cedrolabs.app): novità, guida ai formati e download.

---

## Per chi sviluppa

<details>
<summary><b>Compilare, riga di comando, sicurezza, licenze</b></summary>

### Compilare

Serve [Rust](https://rustup.rs).

```
cargo build --release
```

- **Windows:** strumenti di compilazione Microsoft C++. Per l'installatore serve [Inno Setup 6](https://jrsoftware.org/isinfo.php) e `pwsh installer\build.ps1` (con `-Arm64` per Windows on ARM; il motore di trascrizione ARM64 si compila con `trascrivi\build.ps1` su un PC ARM e richiede anche LLVM).
- **Linux:** compilatore C, `pkgconf` e i pacchetti di sviluppo di GTK 4. La prima volta compila anche OpenH264, FDK AAC e LAME. Avvia `cedro` una volta: resta nella tray e scrive i menu del file. Su GNOME serve l'estensione AppIndicator per l'icona.
  - Pacchetto: `installer/build-linux.sh` crea `dist/cedro-<versione>-linux-x64.tar.gz` (programma, licenze e `install.sh`, che installa per l'utente senza permessi di amministratore).
  - Trascrizione: il motore (whisper.cpp) si compila a parte con `trascrivi/build.sh`, una variante per tipo di processore (`base`, `avx2`, `avxvnni`, `avx512`, `avx512vnni`) e `vulkan` per la scheda video. Servono cmake e clang (libopus è compilata dentro); per Vulkan gli header, `glslc` e il caricatore. I file `cedro-trascrivi-<versione>-linux-x64-<variante>` vanno nella release: Cedro li scarica alla prima trascrizione.

Le impostazioni stanno in `%APPDATA%\Cedro\config.txt` (Windows) e `~/.config/cedro/config.txt` (Linux).

### Riga di comando

```
cedro convert foto.png webp
cedro tool foto.png compress --quality 70
cedro zip nota.txt
cedro update
cedro show --conversione foto.png   # Linux: apre la ruota
```

### Sicurezza

Codice aperto (MIT), nessun packer né offuscamento, nessuna rete oltre al controllo aggiornamenti. Gli hook del mouse e della tastiera restano nel processo di Cedro e non iniettano DLL in altri programmi. L'exe non è firmato Authenticode: SmartScreen avvisa la prima volta, ma non è un rilevamento di malware.

### Licenze

Cedro è MIT. Alcune parti hanno la propria licenza: LAME (LGPL, MP3), modello OCR ocrs (CC BY-SA 4.0, fonti in `models/FONTI.txt`), [oxideav-vp8](https://github.com/OxideAV/oxideav-vp8), [oxideav-vp9](https://github.com/OxideAV/oxideav-vp9) e [oxideav-webp](https://github.com/OxideAV/oxideav-webp) (MIT), OpenH264 (BSD-2) e FDK AAC (licenza Fraunhofer). Cedro è un'implementazione scritta da zero e non usa codice, icone o testi di altri convertitori.

</details>

---

## Crediti

Cedro è un progetto di **realhcok**, scritto in Rust da zero: non usa codice, icone o testi di altri convertitori. Font [Figtree](https://github.com/erikdkennedy/figtree) e Titillium Web (SIL OFL), logo e kit grafico hcok. Le licenze delle componenti di terze parti sono in [`LICENZE-DI-TERZE-PARTI.txt`](LICENZE-DI-TERZE-PARTI.txt) e nella scheda *Informazioni* di Cedro.

<p align="center">
  Powered by realhcok
</p>
