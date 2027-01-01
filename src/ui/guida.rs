//! La Guida di Cedro come pagina dentro la finestra (la stessa grafica «Scura in rilievo» delle
//! Impostazioni): a sinistra i capitoli divisi in gruppi con le icone incise colorate, a destra tutti
//! i capitoli in una pagina sola che scorre (il capitolo a sinistra segue), la ricerca in alto.
//! Ogni capitolo ha un esempio animato (il file che entra, l'attività, la copia che nasce), i passi
//! numerati, «buono a sapersi», i tasti, i formati e il pulsante che apre subito quell'attività.
//! Si apre con «Guida» nella barra, con F1, dal menu dell'icona e con `cedro guida`.
//!
//! I testi sono qui, in italiano, e passano da `i18n::tr` come tutto il resto: le traduzioni stanno
//! nei file `i18n/*.tsv`. Nel tema Cedro 4 Labs i capitoli del laboratorio vengono prima e «Video dal
//! web» non c'è (come nella barra).

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, Ordering};

use super::anim::{back_out, ease_out, Slot};
use super::assets as ic;
use super::core::{inside, Act, Field, Frame, HitKind, Scroll, BOLD, R, SANS, SEMI};
use super::gfx::{Align, Rgb};
use super::impostazioni::{btn_w, colori, fa, filo, find_field, giu, hex, own_frame, relief, socket, su, Col, GOLD, WHITE};
use super::model::{App, Lab};
use super::screen::{Platform, Screen};
use super::theme::{mix, pulito, se, va, velo, ThemeId};

// ---------------------------------------------------------------------------------------------
// Chi la chiede

/// Il menu dell'icona, `cedro guida` o la finestrella compatta vogliono la Guida: la finestra
/// principale la apre al suo prossimo fotogramma.
static RICHIESTA: AtomicBool = AtomicBool::new(false);

pub fn chiedi() {
    RICHIESTA.store(true, Ordering::Relaxed);
}

pub fn richiesta() -> bool {
    RICHIESTA.load(Ordering::Relaxed)
}

/// Le pagine con le novità di ogni versione e quella per segnalare un problema.
const NOVITA: &str = "https://cedrolabs.app/novita.html";
const NOVITA_EN: &str = "https://cedrolabs.app/en/novita.html";

// ---------------------------------------------------------------------------------------------
// I capitoli

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Gruppo {
    Inizio,
    Cedro,
    Labs,
    Resto,
}

impl Gruppo {
    fn nome(self) -> &'static str {
        match self {
            Gruppo::Inizio => "Per cominciare",
            Gruppo::Cedro => "Cedro",
            Gruppo::Labs => "Cedro 4 Labs",
            Gruppo::Resto => "Il resto",
        }
    }
}

/// Dove porta il pulsante «Apri…» di un capitolo.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Apri {
    No,
    /// Una pagina della barra (nel tema Cedro 4 Labs quella che le corrisponde).
    Lab(Lab),
    /// Una pagina che c'è solo in Cedro 4 Labs: negli altri temi si va a scegliere il tema.
    SoloLabs(Lab),
    /// Una sezione delle Impostazioni.
    Imp(u8),
}

/// L'esempio animato: il file di partenza (nome, formato), il verbo, la copia e una nota sotto.
struct Demo {
    da: (&'static str, &'static str),
    verbo: &'static str,
    a: (&'static str, &'static str),
    nota: &'static str,
}

struct Cap {
    g: Gruppo,
    nome: &'static str,
    sub: &'static str,
    icon: &'static str,
    c: Rgb,
    cb: Rgb,
    apri: Apri,
    /// Non c'è in Cedro 4 Labs (Video dal web).
    no_labs: bool,
    demo: Option<Demo>,
    passi: &'static [(&'static str, &'static str)],
    consigli: &'static [(&'static str, &'static str)],
    tasti: &'static [(&'static str, &'static [(&'static str, &'static str)])],
    formati: &'static [(&'static str, &'static [&'static str])],
    domande: &'static [(&'static str, &'static str)],
}

const I_START: &str = "M5 4l14 8-14 8z";
const I_UNDO: &str = "M9 7L4 12l5 5M4 12h11a5 5 0 0 1 0 10h-2";
const I_CONV: &str = "M4 8h13l-3-3M20 16H7l3 3";
const I_PDF: &str = "M7 3h7l4 4v14H7zM14 3v4h4M10 13h5M10 17h3";
const I_EDIT: &str = "M4 20h4L19 9l-4-4L4 16zM13.5 6.5l4 4";
const I_OFFICE: &str = "M4 4h16v16H4zM4 9h16M9 9v11M4 14.5h16";
const I_TR: &str = "M4 10v4M8 6v12M12 3v18M16 7v10M20 10v4";
const I_WEB: &str = "M3 12a9 9 0 1 0 18 0a9 9 0 1 0-18 0zM3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18";
const I_FIRMA: &str = "M12 3l7 3v6c0 4.5-3 7.5-7 9-4-1.5-7-4.5-7-9V6zM9 12l2.5 2.5L15.5 10";
const I_LAB: &str = "M9 3h6M10 3v6l-5.5 9.5A1.7 1.7 0 0 0 6 21h12a1.7 1.7 0 0 0 1.5-2.5L14 9V3M7.5 15h9";
const I_SLIDE: &str = "M3 7h18v10H3zM7 10.5c1.5-1.5 3 1.5 4.5 0s3 1.5 4.5 0M6 7V5M18 7V5";
const I_ANON: &str = "M4 4l16 16M9.9 5.2A9 9 0 0 1 21 12a9 9 0 0 1-2.2 3.3M6.3 6.4A9 9 0 0 0 3 12s3.5 6.5 9 6.5c1.6 0 3-.4 4.2-1";
const I_FIG: &str = "M3 4h8v7H3zM13 4h8v7h-8zM3 13h8v7H3zM13 13h8v7h-8zM15 18h4";
const I_PLATE: &str = "M3 6h18v12H3zM7 10h.01M11 10h.01M15 10h.01M7 14h.01M11 14h.01M15 14h.01M19 10h.01M19 14h.01";
const I_GEL: &str = "M4 4h16v16H4zM8 4v16M12 4v16M16 4v16M6 8h4M10 11h4M14 7h4M6 15h4M14 14h4";
const I_CITO: &str = "M4 20V4M4 20h16M8 15h.01M10 12h.01M12 14h.01M13 9h.01M15 11h.01M16 7h.01M9 9h7v6H9z";
const I_SEQ: &str = "M3 16c2-8 3-8 4 0s2 8 4 0 3-8 4 0 2 8 4 0 2-6 2-6";
const I_REF: &str = "M7 3h7l4 4v14H7zM14 3v4h4M9.5 15.5l2 2 3.5-4";
const I_MIC: &str = "M9 5a3 3 0 0 1 6 0v6a3 3 0 0 1-6 0zM5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21M9 21h6";
const I_RUOTA: &str = "M3 12a9 9 0 1 0 18 0a9 9 0 1 0-18 0zM12 3v6.5M12 14.5V21M3.6 9.2l6 2M14.4 12.8l6 2M10 12a2 2 0 1 0 4 0a2 2 0 1 0-4 0z";
const I_GEAR: &str = "M12 2.8l1.6 2.3 2.7-.6.6 2.7 2.3 1.6-1.2 2.5 1.2 2.5-2.3 1.6-.6 2.7-2.7-.6L12 21.2l-1.6-2.3-2.7.6-.6-2.7-2.3-1.6L6 12.7 4.8 10.2l2.3-1.6.6-2.7 2.7.6zM9 12a3 3 0 1 0 6 0a3 3 0 1 0-6 0z";
const I_AGG: &str = "M20 12a8 8 0 1 1-2.4-5.7M20 4v5h-5M12 8.5v6M9.5 12.2L12 14.7l2.5-2.5";
const I_FAQ: &str = "M4 5h16v11H9l-5 4zM9.5 9a2.5 2.5 0 1 1 3.2 2.4c-.5.2-.7.6-.7 1.1M12 14.2h.01";
const I_HELP: &str = "M3 12a9 9 0 1 0 18 0a9 9 0 1 0-18 0zM9.5 9.5a2.5 2.5 0 1 1 3.5 2.3c-.7.4-1 .9-1 1.7M12 17h.01";
const I_BULB: &str = "M9 18h6M10 21h4M12 3a6 6 0 0 0-3.5 10.9c.6.5 1 1.2 1 2.1h5c0-.9.4-1.6 1-2.1A6 6 0 0 0 12 3z";
const I_EXT: &str = "M14 4h6v6M20 4l-9 9M18 14v6H4V6h6";
const I_DOWN: &str = "M6 9l6 6 6-6";
const I_FIND: &str = "M4 11a7 7 0 1 0 14 0a7 7 0 1 0-14 0zM20 20l-4-4";

const fn cap(g: Gruppo, nome: &'static str, sub: &'static str, icon: &'static str, c: u32, cb: u32, apri: Apri) -> Cap {
    Cap { g, nome, sub, icon, c: hex(c), cb: hex(cb), apri, no_labs: false, demo: None, passi: &[], consigli: &[], tasti: &[], formati: &[], domande: &[] }
}

const fn demo(da: (&'static str, &'static str), verbo: &'static str, a: (&'static str, &'static str), nota: &'static str) -> Option<Demo> {
    Some(Demo { da, verbo, a, nota })
}

/// Tutti i capitoli, nell'ordine del tema Cedro. `ordine` li dispone per il tema in uso.
const CAPS: [Cap; 23] = [
    Cap {
        demo: demo(("foto-ferie.heic", "HEIC"), "Converti", ("foto-ferie.jpg", "JPG"), "Il file di partenza non si tocca mai: il risultato è sempre una copia nuova, nella stessa cartella (o dove scegli in Impostazioni › Salvataggio)."),
        passi: &[
            ("Apri Cedro", "Clic sull'icona vicino all'orologio, oppure dal menu Start. Cedro resta lì anche a finestra chiusa."),
            ("Porta dentro i file", "Trascinali nella finestra, incollali con Ctrl+V oppure «Scegli file». Anche tanti e di tipi diversi: si mettono in coda."),
            ("Scegli a destra, poi il pulsante", "Formato e opzioni stanno nel pannello di destra; al centro vedi sempre l'anteprima del file. Il pulsante in fondo al pannello parte."),
        ],
        consigli: &[
            ("Il file c'è già?", "Cedro chiede: sostituisci, tieni entrambi o salta."),
            ("Riga in alto a destra", "Dice se sta usando la scheda video e quali componenti sta scaricando."),
            ("Niente esce dal PC", "Conversioni, OCR, trascrizione e riassunto girano qui. Internet serve solo per aggiornamenti, componenti e video dal web."),
        ],
        ..cap(Gruppo::Inizio, "Primi passi", "Trascini un file nella finestra, Cedro apre l'attività giusta e la copia nasce accanto all'originale, che resta com'era.", I_START, 0x793FCB, 0xB08CF5, Apri::Lab(Lab::Home))
    },
    Cap {
        passi: &[
            ("Freccia indietro, o Ctrl+Z", "Annulla l'ultima cosa fatta: una modifica al PDF, una pagina girata, un gate, una correzione in Rivedi, un file tolto dalla coda."),
            ("Freccia avanti, o Ctrl+Y", "Rimette quello che hai appena annullato."),
            ("Dentro un campo di testo", "Ctrl+Z e Ctrl+Y lavorano a parole su quello che stai scrivendo."),
        ],
        tasti: &[
            (
                "Tutto Cedro",
                &[
                    ("Ctrl Z", "Torna indietro di un passo"),
                    ("Ctrl Y", "Rifà il passo annullato"),
                    ("Ctrl V", "Incolla file o link"),
                    ("Esc", "Chiude menu, Guida e finestrelle"),
                    ("Tab", "Passa al comando dopo"),
                    ("Invio", "Preme il comando scelto"),
                    ("F1", "Apre questa Guida"),
                ],
            ),
            ("Cedro 4 Labs", &[("Tab", "Solo l'immagine, e ritorno"), ("O", "Riapre il pannello delle opzioni"), ("+ −", "Zoom sul vetrino"), ("F9", "Detta dal vivo: pausa e riprendi"), ("F10", "Detta dal vivo: fine")]),
        ],
        consigli: &[("In Cedro 4 Labs", "Le frecce stanno subito prima di «Lavori»."), ("Nell'editor PDF", "C'è anche «Annulla tutto», che si annulla a sua volta con Ctrl+Z.")],
        ..cap(Gruppo::Inizio, "Annulla, ripeti e tasti", "Le due frecce in alto a destra tornano indietro e avanti, come Ctrl+Z e Ctrl+Y. Valgono in tutto Cedro.", I_UNDO, 0x0E7C86, 0x35D0D8, Apri::No)
    },
    Cap {
        demo: demo(("riunione.mov", "MOV"), "Converti", ("riunione.mp4", "MP4"), "Con una scheda video compatibile (NVIDIA, AMD, Intel) i video si fanno con quella: molto più in fretta."),
        passi: &[
            ("Trascina i file", "Si mettono in coda con il loro stato e l'anteprima; la spunta sceglie quali convertire."),
            ("Scegli il formato", "Le tessere colorate in alto nel pannello: JPEG, PNG, PDF, MP4, MP3… solo quelli che hanno senso per quel file."),
            ("Regola, se vuoi", "Qualità, dimensioni, ritaglio del video, togli GPS e dati nascosti. Poi «Converti»."),
        ],
        formati: &[("Foto", &["JPEG", "PNG", "WebP", "HEIC", "TIFF", "BMP", "GIF"]), ("Audio", &["MP3", "M4A", "WAV", "FLAC", "OGG", "Opus"]), ("Video", &["MP4", "MKV", "MOV", "AVI", "WebM"]), ("Archivi", &["ZIP"])],
        consigli: &[("Tanti file", "Quelli dello stesso tipo prendono le stesse scelte: «vale per tutti»."), ("Pannello largo o stretto", "Trascina il suo bordo: la larghezza resta salvata.")],
        ..cap(Gruppo::Cedro, "Converti file", "Foto, audio, video e documenti nel formato che ti serve. Più file insieme, anche di tipi diversi.", I_CONV, 0x2563B8, 0x4C9BF5, Apri::Lab(Lab::Converti))
    },
    Cap {
        demo: demo(("contratto.pdf", "PDF"), "In Word", ("contratto.docx", "DOCX"), "Colonne, titoli, tabelle ed elenchi veri. Sulle scansioni Cedro raddrizza la pagina e legge il testo (OCR)."),
        passi: &[
            ("Trascina il PDF", "Si apre la scheda PDF con le miniature delle pagine."),
            ("Scegli cosa fare", "Word, Excel, immagini, PDF/A; oppure Unisci, Dividi, Pagine, Comprimi, Modifica."),
            ("Controlla e salva", "Unisci: trascina per l'ordine e scegli le pagine di ogni file. Comprimi: vedi la stima prima, e non esce mai più pesante."),
        ],
        formati: &[("Entra", &["PDF", "PDF scansionati"]), ("Esce", &["DOCX", "XLSX", "PDF/A", "JPEG", "PNG", "TXT"])],
        ..cap(Gruppo::Cedro, "Lavora sui PDF", "Da PDF a Word ed Excel modificabili, e poi unisci, dividi, riordina, comprimi. Anche le scansioni.", I_PDF, 0xC8323C, 0xFF6B78, Apri::Lab(Lab::Pdf))
    },
    Cap {
        demo: demo(("verbale.pdf", "PDF"), "Modifica", ("verbale-modificato.pdf", "PDF"), "Il PDF di partenza resta com'era: esce «…-modificato.pdf». In alto «← Torna al PDF»."),
        passi: &[
            ("Testo", "Clic su una riga e riscrivi dentro il file, con lo stesso carattere."),
            ("Commenti · Immagini e forme", "Evidenzia, sottolinea, note, matita, timbri; rettangoli, frecce; sposta, ridimensiona o sostituisci le immagini che ci sono già."),
            ("Moduli · Pagine · OCR", "Compila e crea campi; gira, togli e riordina le pagine; rendi cercabile una scansione."),
            ("Oscura", "Cerca una parola o disegna un riquadro: il testo sparisce dal file, non è solo coperto."),
        ],
        consigli: &[("Annulla tutto", "Torna al PDF com'era in un passo; Ctrl+Z lo rimette."), ("Parole incerte dell'OCR", "Restano evidenziate finché non le controlli.")],
        ..cap(Gruppo::Cedro, "Modifica un PDF", "L'editor dentro Cedro: sette schede per scrivere, commentare, compilare, sistemare le pagine e oscurare davvero.", I_EDIT, 0xB4235F, 0xFF6FA8, Apri::Lab(Lab::Pdf))
    },
    Cap {
        demo: demo(("bilancio.xlsx", "XLSX"), "In PDF", ("bilancio.pdf", "PDF"), "I fogli escono come li stamperebbe il loro programma, con l'area di stampa e le intestazioni."),
        passi: &[
            ("Word, ODT, RTF, DOC", "In PDF con tabelle, grassetti, elenchi, intestazioni e piè di pagina; oppure in Word, ODT, HTML, Markdown, testo."),
            ("Excel, ODS, XLS", "In PDF, un foglio dopo l'altro, come dal loro programma."),
            ("Foto HEIC e HEIF", "Quelle dell'iPhone: in JPEG o PNG come le altre foto."),
        ],
        formati: &[("Entra", &["DOCX", "DOC", "ODT", "RTF", "XLSX", "XLS", "ODS", "HEIC", "HEIF"]), ("Esce", &["PDF", "DOCX", "ODT", "HTML", "MD", "TXT", "JPEG", "PNG"])],
        ..cap(Gruppo::Cedro, "Documenti d'ufficio", "Word, Excel e foto dell'iPhone senza avere Office: PDF fedeli all'originale, pagina per pagina.", I_OFFICE, 0x3B5BDB, 0x7C9BFF, Apri::Lab(Lab::Converti))
    },
    Cap {
        demo: demo(("riunione.m4a", "M4A"), "Trascrivi", ("riunione.docx", "DOCX"), "Il modello si scarica la prima volta; poi funziona anche senza internet."),
        passi: &[
            ("Trascina l'audio o il video", "Anche vocali .opus e registrazioni lunghe."),
            ("Scegli lingua, qualità e uscita", "Veloce per una bozza, Massima per la precisione. Word, testo o sottotitoli SRT. «Chi parla» riconosce le voci."),
            ("Rivedi", "Audio e testo insieme: play per frase, i punti dubbi in evidenza, dai un nome a ogni voce e correggi."),
            ("Riassunto AI", "In breve, decisioni e cose da fare. Gira sul tuo PC, non su internet."),
        ],
        formati: &[("Entra", &["MP3", "M4A", "WAV", "FLAC", "OGG", "Opus", "AMR", "MP4", "MOV", "MKV"]), ("Esce", &["DOCX", "TXT", "SRT"])],
        consigli: &[
            ("Termini tecnici", "Dopo la trascrizione Cedro corregge le parole del mestiere (medicina, veterinaria, anatomia patologica)."),
            ("Scheda video", "Se c'è, la usa: la trascrizione va molto più veloce."),
        ],
        ..cap(Gruppo::Cedro, "Trascrivi", "Dalla voce al testo, sul tuo PC: vocali, riunioni, l'audio dei video. Poi rivedi frase per frase.", I_TR, 0xD4570E, 0xFF8A3D, Apri::Lab(Lab::Trascrivi))
    },
    Cap {
        no_labs: true,
        demo: demo(("youtu.be/…", "URL"), "Scarica", ("lezione.mp4", "MP4"), "yt-dlp, ffmpeg e deno si scaricano da soli la prima volta e si tengono aggiornati."),
        passi: &[
            ("Incolla uno o più link", "Ctrl+V nella pagina, uno per riga. Anche playlist intere."),
            ("Video o Solo audio", "Risoluzione, formato, sottotitoli, capitoli, salta gli sponsor, volume uniforme."),
            ("Scarica", "A blocchi paralleli: va al massimo della tua linea. Salta quelli che hai già."),
        ],
        consigli: &[("Registrazioni GoToWebinar", "Nome, cognome ed email da dare all'organizzatore si mettono una volta in Impostazioni.")],
        ..cap(Gruppo::Cedro, "Video dal web", "Incolla un link (YouTube o quasi ogni altro sito) e scegli video o solo audio.", I_WEB, 0x1E8A55, 0x3DCB8A, Apri::Lab(Lab::Video))
    },
    Cap {
        demo: demo(("delibera.pdf", "PDF"), "Firma", ("delibera.pdf.p7m", "P7M"), "Firma CAdES (.p7m) o PAdES dentro il PDF. Il PIN resta tra te e la smart card."),
        passi: &[
            ("Inserisci la smart card", "O la chiavetta. Cedro la trova da solo e mostra il certificato."),
            ("Trascina il file", "Scegli .p7m o firma nel PDF, poi il PIN."),
            ("Verifica", "Trascina un .p7m o un PDF firmato: chi ha firmato, quando, se il certificato era valido. Dal .p7m estrai il documento."),
        ],
        ..cap(Gruppo::Cedro, "Firma digitale", "Firma con la CNS o la chiavetta USB e verifica i file firmati che ricevi.", I_FIRMA, 0x5B4BD1, 0x9A8CF8, Apri::Lab(Lab::Firma))
    },
    Cap {
        passi: &[
            ("Inizio", "Le tessere dei lavori. Scrivi «fcs», «tecan» o «ab1» nella ricerca e Cedro ti dice dove si apre; trascina un file e va da solo nella pagina giusta."),
            ("L'immagine prima di tutto", "Barra a icone che si apre al passaggio del mouse («Tieni aperta» la fissa). Tab = solo l'immagine."),
            ("Il pannello delle opzioni", "Galleggia in alto a destra: lo sposti, lo allarghi, lo riduci al solo pulsante, lo agganci come colonna, «Rimetti com'era». Nascosto, torna con «Opzioni» o col tasto O."),
            ("Caso e Lavori", "Dai un caso o un campione ai file; in «Lavori» c'è il registro di tutto quello che hai fatto."),
        ],
        consigli: &[("Niente esce da questo PC", "La scritta in alto lo ricorda: immagini e dati dei pazienti restano qui."), ("È una beta", "Se la usi in laboratorio controlla i risultati e dicci cosa non torna.")],
        ..cap(Gruppo::Labs, "Com'è fatto Cedro 4 Labs", "Lo stesso Cedro, con le attività del laboratorio al posto dei tipi di file. Si sceglie in Impostazioni › Aspetto.", I_LAB, 0x13806B, 0x3DCB8A, Apri::SoloLabs(Lab::Home))
    },
    Cap {
        demo: demo(("biopsia-12.svs", "SVS"), "Salva come", ("biopsia-12.ome.tif", "OME"), "Esce anche in SVS, NDPI (si apre in NDP.view), DICOM WSI, TIFF e PNG."),
        passi: &[
            ("Apri il vetrino", "Panoramica in alto a sinistra, − / + / Intero / 5–40×, barra di scala presa dal file."),
            ("Annotazioni di QuPath", "Un .geojson con lo stesso nome si abbina da solo: le regioni compaiono sul vetrino, ogni classe si accende o spegne con un clic."),
            ("Salva", "Il vetrino intero o una regione; con le annotazioni: misure in Excel, ritagli TIFF, GeoJSON di ritorno."),
        ],
        formati: &[("Entra", &["SVS", "NDPI", "MRXS", "CZI", "VSI", "ND2", "LIF", "OME-TIFF", "DICOM"]), ("Esce", &["OME-TIFF", "SVS", "NDPI", "DICOM WSI", "TIFF", "PNG", "XLSX"])],
        ..cap(Gruppo::Labs, "Salva immagini e vetrini", "Vetrini digitali e file del microscopio con zoom vero, canali, piani Z e valori originali. Anche le cartelle DICOM dei CD.", I_SLIDE, 0xB0306E, 0xF06CA8, Apri::SoloLabs(Lab::Immagini))
    },
    Cap {
        demo: demo(("esame.dcm", "DCM"), "Togli i nomi", ("esame-anonimo.dcm", "DCM"), "Via nome, data di nascita, codici; da PDF, Office e foto anche autori, GPS e dati nascosti."),
        passi: &[
            ("Trascina i file", "Anche una cartella intera di un CD DICOM."),
            ("Scegli cosa togliere", "Dati del paziente, autori, GPS e dati nascosti: le voci sono nel pannello a destra."),
            ("Salva la copia anonima", "L'originale resta dov'è."),
        ],
        ..cap(Gruppo::Labs, "Togli i nomi", "Una copia senza i dati del paziente: DICOM, PDF, Office e foto.", I_ANON, 0x4A5568, 0xA0AEC0, Apri::SoloLabs(Lab::Anonimizza))
    },
    Cap {
        demo: demo(("campo-3.czi", "CZI"), "Figura", ("figura-2.tif", "TIF"), "La barra in µm viene dalla misura del pixel registrata dal microscopio, non a occhio."),
        passi: &[
            ("Trascina le immagini", "Una per pannello, nell'ordine che vuoi."),
            ("Scegli la disposizione", "Righe e colonne, lettere A B C, barra di scala."),
            ("Esporta", "TIFF, PNG o PDF alla risoluzione della rivista."),
        ],
        ..cap(Gruppo::Labs, "Prepara una figura", "Pannelli pronti per l'articolo, con la barra di scala calcolata dalla misura scritta nel file.", I_FIG, 0x2B6FD3, 0x5B9BF5, Apri::SoloLabs(Lab::Figura))
    },
    Cap {
        demo: demo(("lettura-elisa.xlsx", "XLSX"), "Converti", ("elisa-pulito.xlsx", "XLSX"), "Anche pacchetti BagIt con SHA-256 per l'archivio, e Allotrope."),
        passi: &[
            ("Trascina l'export", "Lettori di piastre, qPCR, spettrofotometri, contacellule, multiplex."),
            ("Guarda la mappa", "I pozzetti colorati per valore; clic su un pozzetto per il dettaglio."),
            ("Esci in Excel o CSV", "Un foglio pulito, una riga per pozzetto."),
        ],
        formati: &[("Esce", &["XLSX", "CSV", "Allotrope", "BagIt"])],
        ..cap(Gruppo::Labs, "Converti dati e piastre", "Trascini l'export di uno strumento e vedi la piastra a colori con i valori veri. 34 formati, da Tecan a NanoDrop.", I_PLATE, 0x1F8A62, 0x3CCB9A, Apri::SoloLabs(Lab::Dati))
    },
    Cap {
        demo: demo(("corsa-rna.xml", "XML"), "Rapporto", ("corsa-rna.pdf", "PDF"), "RIN, RINe, DIN e GQN si vedono solo se lo strumento li ha scritti nel file."),
        passi: &[
            ("Esporta in XML dallo strumento", "I file nativi (.xad, .D1000) sono chiusi: Cedro spiega come fare l'export."),
            ("Scorri le schede", "Elettroferogramma, Gel, Picchi, Campioni, Strumento."),
            ("Esci", "Excel, rapporto PDF, PNG, CSV lungo, Allotrope."),
        ],
        ..cap(Gruppo::Labs, "Elettroforesi Agilent", "TapeStation, Bioanalyzer e Fragment Analyzer: elettroferogramma, gel, picchi e campioni in una pagina.", I_GEL, 0x0E7490, 0x22D3EE, Apri::SoloLabs(Lab::Dati))
    },
    Cap {
        demo: demo(("cd4-cd8.fcs", "FCS"), "Statistiche", ("cd4-cd8.xlsx", "XLSX"), "La compensazione scritta nel file si applica da sola."),
        passi: &[
            ("Trascina l'FCS", "Dot plot e istogramma; scegli i canali sugli assi, scala logaritmica o biesponenziale."),
            ("Disegna i gate", "Trascina un rettangolo; dentro un gate puoi farne un altro. Ctrl+Z toglie l'ultimo."),
            ("Esporta", "Eventi, percentuali, mediana e CV in Excel; eventi in CSV; il grafico in PNG; una copia anonima."),
        ],
        formati: &[("Entra", &["FCS 2.0", "FCS 3.0", "FCS 3.1"]), ("Esce", &["XLSX", "CSV", "PNG", "FCS anonimo"])],
        ..cap(Gruppo::Labs, "Analizza citometria", "Apri il file del citometro e vedi subito il dot plot. Gate anche uno dentro l'altro.", I_CITO, 0x7A3FC8, 0xA982EE, Apri::SoloLabs(Lab::Citometria))
    },
    Cap {
        demo: demo(("clone-7F.ab1", "AB1"), "Esporta", ("clone-7F.fasta", "FASTA"), "Taglio sotto Q20 e complemento inverso, se li vuoi."),
        passi: &[
            ("Trascina AB1 o SCF", "Le quattro tracce colorate, la qualità sotto ogni base, la linea Q20."),
            ("Scegli il tratto", "Cedro propone quello buono; lo allarghi o stringi a mano."),
            ("Esporta", "FASTA, FASTQ, Excel, o un PDF da allegare."),
        ],
        ..cap(Gruppo::Labs, "Leggi sequenze", "Il cromatogramma Sanger a colori, con la qualità di ogni base e il tratto buono trovato da solo.", I_SEQ, 0xC2410C, 0xFB923C, Apri::SoloLabs(Lab::Sequenze))
    },
    Cap {
        demo: demo(("referto-0412.docx", "DOCX"), "Firma", ("referto-0412.pdf.p7m", "P7M"), "Da qui anche «Detta il referto»: parti dalla voce invece che da un file."),
        passi: &[
            ("Trascina il referto", "Word o PDF: diventa PDF/A, il formato da archivio."),
            ("Firma", "CNS o chiavetta, PIN, ed esce il .p7m."),
            ("Manda", "Il file firmato è accanto all'originale, pronto da allegare."),
        ],
        ..cap(Gruppo::Labs, "Firma e manda referti", "Il referto in PDF/A, firmato con la smart card e pronto da spedire.", I_REF, 0x5B4BD1, 0x9A8CF8, Apri::SoloLabs(Lab::Referti))
    },
    Cap {
        demo: demo(("microfono", "FLAC"), "Detta", ("referto.docx", "DOCX"), "L'audio si salva su disco mentre registri, il testo a ogni frase: se va via la corrente non perdi niente."),
        passi: &[
            ("Scheda «Detta dal vivo»", "Accanto a «Da un file audio». Scegli il modello di documento (referto istologico…)."),
            ("Registra, Pausa, Fine", "O F9 e F10, anche da pedale. La frase è grigia mentre parli e diventa definitiva alla pausa."),
            ("Comandi a voce", "«punto», «a capo», «sezione diagnosi»…"),
            ("Le mie parole", "Clic su una parola sbagliata, correggila: Cedro se la ricorda per le prossime volte."),
        ],
        formati: &[("Esce", &["DOCX", "TXT", "FLAC", "WAV", "MP3"])],
        consigli: &[
            ("Ripassata della frase", "Una seconda lettura più precisa: parte da «Nessuna», la accendi in Regola se il PC ha una scheda video."),
            ("Resta bozza", "Numeri e parole decisive vanno confermati prima che il referto sia finito."),
        ],
        ..cap(Gruppo::Labs, "Trascrivi e detta dal vivo", "Detta al microfono e vedi il testo mentre parli. Esce già impaginato, con i termini tecnici corretti.", I_MIC, 0xD4570E, 0xFF8A3D, Apri::SoloLabs(Lab::Trascrivi))
    },
    Cap {
        passi: &[("Shift + clic destro", "Converti: JPEG, PDF, MP4…"), ("Ctrl + clic destro", "Modifica: comprimi, ruota, OCR, metadati; sui PDF anche unisci e dividi."), ("Alt + clic destro", "Azioni sul file: duplica, copia il percorso, ZIP.")],
        consigli: &[("Clic sulla fetta", "La copia nasce accanto all'originale, come dalla finestra.")],
        ..cap(Gruppo::Resto, "La ruota", "Senza aprire Cedro: tieni premuto un tasto e fai clic destro sul file. Va accesa in Impostazioni › Ruota.", I_RUOTA, 0xA2760A, 0xF2B631, Apri::Imp(2))
    },
    Cap {
        passi: &[
            ("Aspetto", "Cedro, Notte, Bosco, Carta, Pulito, Cedro 4 Labs e 4 Labs Pulito (e Comune di Bondeno); vista Semplice o Completa; caratteri più grandi."),
            ("Lingua", "Italiano, English, Deutsch, Español, Français, Português, o quella del sistema."),
            ("Salvataggio e qualità", "Dove nascono le copie, nomi dei file, qualità di partenza di foto e video, lingua dell'OCR."),
            ("Salva", "Il conto delle modifiche da salvare è accanto al pulsante."),
        ],
        ..cap(Gruppo::Resto, "Impostazioni e aspetto", "In fondo alla barra. Tutte le sezioni in una pagina che scorre, con la ricerca in alto.", I_GEAR, 0x55657A, 0xAFA3C4, Apri::Imp(0))
    },
    Cap {
        passi: &[
            ("Windows 10 e 11", "Installatore per il tuo utente, senza diritti di amministratore. O la portable: estrai lo ZIP e apri cedro.exe."),
            ("Linux", "Wayland con KDE Plasma o GNOME: ./install.sh, senza sudo."),
            ("Cosa c'è di nuovo", "«Novità di ogni versione», qui sotto, apre l'elenco completo. In Impostazioni › Sistema vedi processore, scheda video e memoria."),
        ],
        ..cap(Gruppo::Resto, "Aggiornamenti e versioni", "Cedro si tiene aggiornato da solo, in silenzio, e i componenti (modelli, ffmpeg, yt-dlp) pure.", I_AGG, 0x1E8A55, 0x3DCB8A, Apri::Imp(6))
    },
    Cap {
        domande: &[
            ("Cedro cambia il file originale?", "No. Crea sempre una copia accanto all'originale, che resta com'era."),
            ("I miei file vengono caricati da qualche parte?", "No. Tutto gira sul tuo computer. Internet serve per gli aggiornamenti, per scaricare i componenti la prima volta e per i video dal web."),
            ("Posso usarlo senza internet?", "Sì, una volta scaricati i componenti che ti servono (per esempio il modello della trascrizione)."),
            ("Perché la prima volta scarica qualcosa?", "Modelli di trascrizione e riassunto, ffmpeg e yt-dlp sono grandi: arrivano solo se li usi e poi si aggiornano da soli."),
            ("Windows dice «ha protetto il PC»", "L'installatore non ha ancora la firma digitale: «Ulteriori informazioni», poi «Esegui comunque»."),
            ("Cedro 4 Labs è un altro programma?", "No, è lo stesso Cedro con un aspetto per i laboratori. Si cambia in Impostazioni › Aspetto, e si torna indietro in un clic."),
            ("Qualcosa non va", "Il fumetto corallo «Segnala un problema» (accanto a Guida e Impostazioni, e in fondo alla Guida) apre una finestrella: scrivi due righe e parte da sola, con la foto della finestra, il registro e i dati del PC se li lasci accesi. Senza rete aspetta e parte appena torna."),
        ],
        ..cap(Gruppo::Resto, "Domande", "Quello che chiedono tutti.", I_FAQ, 0xD97706, 0xFBBF24, Apri::No)
    },
];

/// I capitoli del tema in uso, nell'ordine in cui si vedono (indici in `CAPS`).
fn ordine(theme: ThemeId) -> Vec<usize> {
    let labs = theme.is_labs();
    let gruppi = if labs { [Gruppo::Inizio, Gruppo::Labs, Gruppo::Cedro, Gruppo::Resto] } else { [Gruppo::Inizio, Gruppo::Cedro, Gruppo::Resto, Gruppo::Labs] };
    gruppi.iter().flat_map(|g| (0..CAPS.len()).filter(move |&i| CAPS[i].g == *g && !(labs && CAPS[i].no_labs))).collect()
}

/// Il nome della pagina della barra che apre `lab` nel tema in uso.
fn nome_lab(theme: ThemeId, lab: Lab) -> &'static str {
    if theme.is_labs() {
        lab_in_labs(lab).name()
    } else {
        lab.cedro_name()
    }
}

/// In Cedro 4 Labs la firma sta in «Firma e manda referti».
fn lab_in_labs(lab: Lab) -> Lab {
    match lab {
        Lab::Firma => Lab::Referti,
        l => l,
    }
}

/// L'etichetta del pulsante «Apri…» del capitolo, se ce l'ha.
fn etichetta_apri(theme: ThemeId, c: &Cap) -> Option<String> {
    let labs = theme.is_labs();
    let nome = match c.apri {
        Apri::No => return None,
        Apri::Lab(l) => crate::i18n::tr(nome_lab(theme, l)).into_owned(),
        Apri::SoloLabs(l) if labs => crate::i18n::tr(l.name()).into_owned(),
        Apri::SoloLabs(_) => return Some(crate::i18n::lit(&crate::i18n::tr("Scegli Cedro 4 Labs"))),
        Apri::Imp(i) => format!("{} › {}", crate::i18n::tr("Impostazioni"), crate::i18n::tr(super::impostazioni::nome_sezione(i as usize))),
    };
    let nome = if matches!(c.apri, Apri::Imp(0)) { crate::i18n::tr("Impostazioni").into_owned() } else { nome };
    // Già tradotta: segnata com'è, perché disegno e misura non la ritraducano.
    Some(crate::i18n::lit(&crate::i18n::tr(&format!("Apri {}", crate::i18n::lit(&nome)))))
}

// ---------------------------------------------------------------------------------------------
// Lo stato

/// Cosa fa un clic nella Guida.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GuidaAct {
    Close,
    /// Un capitolo della colonna di sinistra (indice in `CAPS`): la pagina scorre fin lì.
    Nav(u8),
    /// «Apri…» di un capitolo.
    Apri(u8),
    /// Una domanda che si apre o si chiude.
    Domanda(u8),
    ClearQuery,
    Novita,
    Problema,
    /// Solo per tenere le animazioni (non si clicca).
    Anchor(u8),
}

pub struct Guida {
    pub open: bool,
    pub query: String,
    /// Le domande aperte (un bit per domanda).
    domande: u32,
    /// Dove comincia ogni capitolo nella pagina (nell'ultimo fotogramma), e quello in vista (indici in `CAPS`).
    tops: RefCell<[f32; CAPS.len()]>,
    active: Cell<usize>,
    glide_ms: Cell<u64>,
    /// L'esempio animato: il capitolo in vista e da quando (si ripete due volte, poi resta fermo).
    demo: Cell<(usize, u64)>,
}

impl Guida {
    fn new() -> Guida {
        Guida {
            open: true,
            query: String::new(),
            domande: 0,
            tops: RefCell::new([f32::NAN; CAPS.len()]),
            active: Cell::new(0),
            glide_ms: Cell::new(180),
            demo: Cell::new((usize::MAX, 0)),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// I comandi

impl Screen {
    /// Apre la Guida (chiude le Impostazioni, se c'erano).
    pub fn apri_guida(&mut self) {
        self.ui.menu = None;
        self.ui.edit = None;
        if self.impostazioni_aperte() {
            self.chiudi_impostazioni();
        }
        match self.ui.guida.as_mut() {
            Some(g) => g.open = true,
            None => {
                self.ui.guida = Some(Box::new(Guida::new()));
                self.ui.scroll.insert(Scroll::Guida, 0.0);
            }
        }
    }

    pub fn guida_aperta(&self) -> bool {
        self.ui.guida.as_ref().is_some_and(|g| g.open)
    }

    /// Chiude la Guida: riaprendola si ritrova dove si era.
    pub fn chiudi_guida(&mut self) {
        if let Some(g) = self.ui.guida.as_mut() {
            g.open = false;
        }
        if matches!(self.ui.edit, Some(Field::GuidaCerca)) {
            self.ui.edit = None;
        }
    }

    /// F1 e «Guida» nella barra: apre, o chiude se è già aperta.
    pub(super) fn guida_tasto(&mut self) {
        if self.guida_aperta() {
            self.chiudi_guida();
        } else {
            self.apri_guida();
        }
    }

    /// La finestra principale prende la richiesta del menu dell'icona (vedi `chiedi`).
    pub(super) fn richiesta_guida(&mut self) {
        if RICHIESTA.swap(false, Ordering::Relaxed) {
            self.apri_guida();
        }
    }

    pub(super) fn guida_act(&mut self, a: GuidaAct, plat: &mut dyn Platform) {
        if self.ui.guida.is_none() {
            return;
        }
        match a {
            GuidaAct::Close => self.chiudi_guida(),
            GuidaAct::Nav(i) => self.guida_goto(i as usize),
            GuidaAct::Apri(i) => {
                let Some(c) = CAPS.get(i as usize) else { return };
                let labs = self.theme.is_labs();
                match c.apri {
                    Apri::No => {}
                    Apri::Lab(l) => {
                        self.chiudi_guida();
                        let l = if labs { lab_in_labs(l) } else { l };
                        self.act(Act::Lab(l), plat);
                    }
                    Apri::SoloLabs(l) if labs => {
                        self.chiudi_guida();
                        self.act(Act::Lab(l), plat);
                    }
                    // Fuori da Cedro 4 Labs: le Impostazioni, alla sezione Aspetto, dove si sceglie il tema.
                    Apri::SoloLabs(_) => {
                        self.chiudi_guida();
                        self.apri_impostazioni_a(1);
                    }
                    Apri::Imp(s) => {
                        self.chiudi_guida();
                        self.apri_impostazioni_a(s as usize);
                    }
                }
            }
            GuidaAct::Domanda(k) => {
                if let Some(g) = self.ui.guida.as_mut() {
                    g.domande ^= 1 << (k as u32).min(31);
                }
            }
            GuidaAct::ClearQuery => {
                if let Some(g) = self.ui.guida.as_mut() {
                    g.query.clear();
                }
                self.ui.scroll.insert(Scroll::Guida, 0.0);
                self.ui.edit = Some(Field::GuidaCerca);
                self.ui.caret = 0;
            }
            GuidaAct::Novita => {
                let url = if crate::i18n::lang() == crate::i18n::Lang::It { NOVITA } else { NOVITA_EN };
                super::impostazioni::apri_link(url, plat);
            }
            GuidaAct::Problema => self.apri_segnala(),
            GuidaAct::Anchor(_) => {}
        }
    }

    /// Scorre fino al capitolo `i` (indice in `CAPS`), più a lungo se è lontano.
    fn guida_goto(&mut self, i: usize) {
        let Some(g) = self.ui.guida.as_ref() else { return };
        let to: f32 = g.tops.borrow().get(i).copied().filter(|t| !t.is_nan()).unwrap_or(0.0);
        let max = self.scrolls_of(Scroll::Guida).map(|s| s.2).unwrap_or(0.0);
        let to = (to - 4.0).clamp(0.0, max);
        let from = self.ui.scroll(Scroll::Guida);
        g.glide_ms.set((260.0 + (to - from).abs() * 0.18).min(620.0) as u64);
        self.ui.scroll.insert(Scroll::Guida, to);
    }

    /// La rotella sulla pagina: scorre morbida.
    pub(super) fn guida_wheel(&mut self, dy: f32, max: f32) -> bool {
        if let Some(g) = self.ui.guida.as_ref() {
            g.glide_ms.set(170);
        }
        let v = (self.ui.scroll(Scroll::Guida) + dy).clamp(0.0, max);
        self.ui.scroll.insert(Scroll::Guida, v);
        true
    }

    /// Esc: prima svuota la ricerca, poi chiude la Guida.
    pub(super) fn guida_escape(&mut self) -> bool {
        let Some(g) = self.ui.guida.as_mut().filter(|g| g.open) else { return false };
        if !g.query.is_empty() {
            g.query.clear();
            self.ui.scroll.insert(Scroll::Guida, 0.0);
            return true;
        }
        self.chiudi_guida();
        true
    }
}

// ---------------------------------------------------------------------------------------------
// La ricerca

fn norm(s: &str) -> String {
    s.trim().to_lowercase()
}

fn has(text: &str, q: &str) -> bool {
    q.is_empty() || crate::i18n::tr(text).to_lowercase().contains(q)
}

fn pair_has(p: &(&str, &str), q: &str) -> bool {
    has(p.0, q) || has(p.1, q)
}

/// Una riga dei tasti: i tasti si cercano come sono scritti (non si traducono), la spiegazione tradotta.
fn tasto_has(p: &(&str, &str), q: &str) -> bool {
    q.is_empty() || p.0.to_lowercase().contains(q) || has(p.1, q)
}

fn head_has(c: &Cap, q: &str) -> bool {
    has(c.nome, q) || has(c.sub, q)
}

fn formati_has(c: &Cap, q: &str) -> bool {
    c.formati.iter().any(|(l, v)| has(l, q) || v.iter().any(|x| x.to_lowercase().contains(q)))
}

/// Vero se il capitolo ha qualcosa che risponde alla ricerca.
fn cap_matches(c: &Cap, q: &str) -> bool {
    q.is_empty()
        || head_has(c, q)
        || c.passi.iter().any(|p| pair_has(p, q))
        || c.consigli.iter().any(|p| pair_has(p, q))
        || c.tasti.iter().any(|(_, rows)| rows.iter().any(|p| tasto_has(p, q)))
        || formati_has(c, q)
        || c.domande.iter().any(|p| pair_has(p, q))
        || c.demo.as_ref().is_some_and(|d| has(d.nota, q))
}

// ---------------------------------------------------------------------------------------------
// Il disegno

const HEAD: f32 = 70.0;
const FOOT: f32 = 56.0;
const NAV: f32 = 254.0;
const NAV_ROW: f32 = 40.0;
const NAV_CAP: f32 = 28.0;
const PANE_PAD: f32 = 26.0;
/// Quanto dura un giro dell'esempio animato.
const DEMO_MS: u64 = 4800;

/// Disegna la Guida. Nei temi Cedro sta al posto dell'attività, a destra della barra; negli altri
/// prende tutta la finestra sotto una barra del titolo.
pub fn draw(f: &mut Frame, app: &App, g: &Guida) {
    let area = if f.theme.is_cedro() {
        super::views::cedro_frame(f, app);
        super::views::cedro_area(f)
    } else {
        own_frame(f);
        (12.0, 60.0, f.w - 24.0, f.h - 72.0)
    };
    let col = colori(f.theme);
    let (x, y, w, h) = area;
    f.p.shadow(x, y, w, h, 14.0, 18.0, 0.5, 12.0);
    f.p.rrect_vgrad(x, y, w, h, 14.0, mix(col.e1, se(hex(0x4A3D5C), WHITE), 0.22), col.stage);
    f.p.glow(x + w * 0.6, y, w * 0.55, mix(col.e1, se(hex(0x4A3D5C), WHITE), 0.4), 0.35);
    f.p.rrect_line(x, y, w, h, 14.0, WHITE, 1.0, 0.09, None);
    let body = (x, y + HEAD, w, h - HEAD - FOOT);
    let caps = ordine(f.theme);
    f.p.push_clip(x, y, w, h);
    pane(f, g, &caps, (body.0 + NAV, body.1, body.2 - NAV, body.3), &col);
    nav(f, g, &caps, (body.0, body.1, NAV, body.3), &col);
    head(f, g, (x, y, w, HEAD), &col);
    foot(f, (x, y + h - FOOT, w, FOOT), &col);
    f.p.pop_clip();
}

fn head(f: &mut Frame, g: &Guida, r: R, col: &Col) {
    f.p.push_clip(r.0, r.1, r.2, r.3);
    f.p.rrect_vgrad(r.0, r.1, r.2, r.3 + 14.0, 14.0, su(col.e1, 0.10), giu(col.e1, 0.02));
    f.p.pop_clip();
    f.p.fill_a(r.0 + 14.0, r.1 + 1.0, r.2 - 28.0, 1.0, WHITE, 0.12);
    f.p.fill_a(r.0, r.1 + r.3 - 1.0, r.2, 1.0, filo(), fa(0.5));
    f.p.fill_a(r.0, r.1 + r.3, r.2, 6.0, filo(), fa(0.12));
    let cy = r.1 + r.3 / 2.0;
    let (tc, tcb) = (hex(0x0E7C86), hex(0x35D0D8));
    socket(f, r.0 + 40.0, cy, 21.0, I_HELP, 22.0, tc, tcb, true, col);
    f.p.text("Guida", r.0 + 74.0, cy - 22.0, 300.0, 26.0, 20.0, BOLD, col.txt, Align::Left);
    let nome = if f.theme.is_labs() { "Cedro 4 Labs" } else { "Cedro" };
    let sub = format!("{nome} {} · {}", crate::update::CURRENT, crate::i18n::tr("tutto quello che sa fare, passo per passo"));
    f.p.text(&crate::i18n::lit(&sub), r.0 + 74.0, cy + 2.0, 420.0, 20.0, 13.0, SANS, col.dim, Align::Left);
    let close = Act::Guida(GuidaAct::Close);
    let cb = (r.0 + r.2 - 16.0 - 38.0, cy - 19.0, 38.0, 38.0);
    let fw = 340.0f32.min(r.2 - 540.0).max(180.0);
    let fr = (cb.0 - 12.0 - fw, cy - 19.0, fw, 38.0);
    find_field(f, fr, Field::GuidaCerca, &g.query, "Cerca: «oscura», «fcs», «sottotitoli»…", Act::Guida(GuidaAct::ClearQuery), col);
    let t = f.hover_t(&close, true);
    f.p.rrect_vgrad(cb.0, cb.1, cb.2, cb.3, 10.0, su(col.e1, 0.10 + 0.08 * t), su(col.e1, 0.03 + 0.03 * t));
    f.p.rrect_line(cb.0, cb.1, cb.2, cb.3, 10.0, filo(), 1.0, fa(0.3), None);
    f.p.icon(ic::CLOSE, cb.0 + 11.0, cb.1 + 11.0, 16.0, mix(col.dim, se(WHITE, col.txt), t));
    f.focus_ring(cb, 10.0, &close);
    f.hit(cb, close);
}

/// La colonna dei capitoli: i titolini dei gruppi e una voce per capitolo; quello in vista ha la fascia.
fn nav(f: &mut Frame, g: &Guida, caps: &[usize], r: R, col: &Col) {
    for k in 0..16 {
        let h = 10.0f32.min(r.3 - k as f32 * 10.0);
        if h > 0.0 {
            f.p.fill_a(r.0, r.1 + k as f32 * 10.0, r.2, h, WHITE, 0.05 * (1.0 - k as f32 / 16.0));
        }
    }
    f.p.fill_a(r.0 + r.2 - 1.0, r.1, 1.0, r.3, filo(), fa(0.4));
    f.p.fill_a(r.0 + r.2 - 2.0, r.1, 1.0, r.3, WHITE, 0.04);
    let q = norm(&g.query);
    // Dove sta ogni voce: con poco spazio in altezza le righe si stringono.
    let gruppi = {
        let mut n = 0;
        let mut last = None;
        for &i in caps {
            if last != Some(CAPS[i].g) {
                n += 1;
                last = Some(CAPS[i].g);
            }
        }
        n
    };
    // Si stringono le righe, non i titoli dei gruppi (che altrimenti si attaccano alla prima voce).
    let k = ((r.3 - 20.0 - gruppi as f32 * NAV_CAP) / (caps.len() as f32 * NAV_ROW)).clamp(0.62, 1.0);
    let (row, capg) = (NAV_ROW * k, NAV_CAP);
    let mut ys = Vec::with_capacity(caps.len());
    let mut y = r.1 + 6.0;
    let mut last = None;
    for &i in caps {
        if last != Some(CAPS[i].g) {
            last = Some(CAPS[i].g);
            let up = crate::i18n::tr(CAPS[i].g.nome()).to_uppercase();
            f.p.text(&crate::i18n::lit(&up), r.0 + 20.0, y + capg - 21.0, r.2 - 30.0, 16.0, 11.0, BOLD, col.faint, Align::Left);
            y += capg;
        }
        ys.push(y);
        y += row;
    }
    let active = g.active.get();
    let pos = caps.iter().position(|&i| i == active).unwrap_or(0);
    let py = f.tween(&Act::Guida(GuidaAct::Anchor(0)), Slot::Glide, ys[pos], 380, ease_out);
    let s = &CAPS[active];
    let pr = (r.0 + 10.0, py, r.2 - 20.0, row - 2.0);
    f.p.shadow(pr.0, pr.1, pr.2, pr.3, 11.0, 9.0, 0.4, 6.0);
    f.p.glow(pr.0 + 30.0, pr.1 + pr.3 / 2.0, 60.0, s.cb, 0.12);
    f.p.rrect_vgrad(pr.0, pr.1, pr.2, pr.3, 11.0, mix(col.stage, s.cb, 0.38), mix(col.stage, s.cb, 0.16));
    f.p.rrect_line(pr.0, pr.1, pr.2, pr.3, 11.0, s.cb, 1.0, 0.5, None);
    f.p.fill_a(pr.0 + 10.0, pr.1 + 1.0, pr.2 - 20.0, 1.0, WHITE, 0.22);
    for (n, &i) in caps.iter().enumerate() {
        let c = &CAPS[i];
        let act = Act::Guida(GuidaAct::Nav(i as u8));
        let b = (r.0 + 10.0, ys[n], r.2 - 20.0, row - 2.0);
        let on = i == active;
        let hot = f.hover_t(&act, true);
        let off = !q.is_empty() && !cap_matches(c, &q);
        let lift = f.tween(&act, Slot::Icon, hot, 300, back_out);
        let rad = (14.0 * k.max(0.8)) + lift * 0.6;
        socket(f, b.0 + 22.0, b.1 + b.3 / 2.0 - lift * 1.5, rad, c.icon, 17.0 * k.max(0.8), c.c, c.cb, on, col);
        let ink = if on { se(WHITE, col.txt) } else { mix(col.dim, col.txt, hot) };
        let ink = if off { mix(ink, col.stage, 0.62) } else { ink };
        f.p.text(c.nome, b.0 + 46.0, b.1, b.2 - 50.0, b.3, 14.5 * k.max(0.85), if on { BOLD } else { SEMI }, ink, Align::Left);
        f.focus_ring(b, 11.0, &act);
        f.hit(b, act);
    }
}

fn foot(f: &mut Frame, r: R, col: &Col) {
    f.p.fill_a(r.0, r.1, r.2, 1.0, filo(), fa(0.5));
    f.p.fill_a(r.0, r.1 + 1.0, r.2, 1.0, WHITE, 0.05);
    f.p.push_clip(r.0, r.1 + 1.0, r.2, r.3);
    f.p.rrect_vgrad(r.0, r.1 - 14.0, r.2, r.3 + 14.0, 14.0, giu(col.e1, 0.1), giu(col.stage, 0.1));
    f.p.pop_clip();
    let cy = r.1 + r.3 / 2.0;
    let mut x = r.0 + 18.0;
    let lead = crate::i18n::tr("Tutto gira su questo computer").into_owned();
    let lw = f.measure(&crate::i18n::lit(&lead), 13.0, SANS);
    f.p.text(&crate::i18n::lit(&lead), x, cy - 10.0, lw + 2.0, 20.0, 13.0, SANS, col.faint, Align::Left);
    x += lw + 10.0;
    for (label, act) in [("Novità di ogni versione", GuidaAct::Novita), ("Segnala un problema", GuidaAct::Problema)] {
        let act = Act::Guida(act);
        let tw = f.measure(label, 13.0, SEMI);
        let b = (x - 6.0, cy - 14.0, tw + 30.0, 28.0);
        let t = f.hover_t(&act, true);
        if t > 0.01 {
            f.p.rrect_a(b.0, b.1, b.2, b.3, 8.0, velo(), va(0.07 * t));
        }
        f.p.text(label, x, cy - 10.0, tw + 2.0, 20.0, 13.0, SEMI, mix(col.acc, velo(), 0.2 * t), Align::Left);
        f.p.icon(I_EXT, x + tw + 6.0, cy - 6.0, 12.0, col.acc);
        f.focus_ring(b, 8.0, &act);
        f.hit(b, act);
        x += tw + 34.0;
    }
    // A destra: F1 apre la Guida, Esc la chiude (se c'è posto).
    let parts = [("F1", "apre la Guida da qualsiasi punto"), ("Esc", "la chiude")];
    let mut widths = Vec::new();
    let mut total = 0.0;
    for (k, d) in parts {
        let kw = kbd_w(f, k, 11.5);
        let dw = f.measure(d, 13.0, SANS);
        widths.push((kw, dw));
        total += kw + 6.0 + dw + 14.0;
    }
    let mut rx = r.0 + r.2 - 18.0 - total + 14.0;
    if rx > x + 20.0 {
        for ((k, d), (kw, dw)) in parts.iter().zip(widths) {
            kbd(f, k, rx, cy - 11.0, 22.0, 11.5, col);
            rx += kw + 6.0;
            f.p.text(d, rx, cy - 10.0, dw + 2.0, 20.0, 13.0, SANS, col.faint, Align::Left);
            rx += dw + 14.0;
        }
    }
}

/// La larghezza di un tasto disegnato.
fn kbd_w(f: &Frame, k: &str, size: f32) -> f32 {
    (f.measure(&tasto(k), size, BOLD) + 14.0).max(26.0)
}

/// Un tasto in rilievo, con il suo nome.
fn kbd(f: &mut Frame, k: &str, x: f32, y: f32, h: f32, size: f32, col: &Col) -> f32 {
    let w = kbd_w(f, k, size);
    f.p.fill_a(x + 2.0, y + h - 1.0, w - 4.0, 2.0, filo(), fa(0.55));
    f.p.rrect_vgrad(x, y, w, h, 7.0, su(col.e1, 0.17), su(col.e1, 0.05));
    f.p.rrect_line(x, y, w, h, 7.0, filo(), 1.0, fa(0.5), None);
    f.p.fill_a(x + 5.0, y + 1.0, w - 10.0, 1.0, WHITE, 0.22);
    f.p.text(&tasto(k), x, y, w, h, size, BOLD, col.txt, Align::Center);
    w
}

/// Il nome scritto su un tasto: «Invio» si traduce, Ctrl, Z, F1 e gli altri restano come sono.
fn tasto(k: &str) -> String {
    if k == "Invio" {
        crate::i18n::lit(&crate::i18n::tr(k))
    } else {
        crate::i18n::lit(k)
    }
}

/// «PDF scansionati» ha parole da tradurre, «FCS 3.1» e «WebP» no.
fn formato_a_parole(ch: &str) -> bool {
    ch.contains(' ') && ch.split(' ').any(|w| w.chars().next().is_some_and(char::is_lowercase))
}

/// Il testo di un formato: i nomi (JPEG, FCS 3.1, WebP) restano come sono, «PDF scansionati» si traduce.
fn formato(ch: &str) -> String {
    if formato_a_parole(ch) {
        crate::i18n::lit(&crate::i18n::tr(ch))
    } else {
        crate::i18n::lit(ch)
    }
}

/// Disegna dentro la zona che scorre: i clic valgono solo nella parte che si vede.
struct Pane<'f, 'a, 'g> {
    f: &'f mut Frame<'a>,
    g: &'g Guida,
    col: Col,
    clip: R,
    q: String,
    /// L'avanzamento dell'esempio animato del capitolo in vista (0..1 per giro, 1 = fermo alla fine).
    demo: Option<(usize, f32)>,
}

impl Pane<'_, '_, '_> {
    fn hit(&mut self, r: R, act: Act) {
        let c = self.clip;
        let x0 = r.0.max(c.0);
        let y0 = r.1.max(c.1);
        let x1 = (r.0 + r.2).min(c.0 + c.2);
        let y1 = (r.1 + r.3).min(c.1 + c.3);
        if x1 > x0 && y1 > y0 {
            self.f.hit_kind((x0, y0, x1 - x0, y1 - y0), act, HitKind::Button);
        }
    }

    fn shows(&self, y: f32, h: f32) -> bool {
        y + h >= self.clip.1 - 30.0 && y <= self.clip.1 + self.clip.3 + 30.0
    }

    /// Il riquadro in rilievo di un gruppo.
    fn group_bg(&mut self, r: R) {
        if !self.shows(r.1, r.3) {
            return;
        }
        let col = self.col;
        let p = &mut self.f.p;
        p.shadow(r.0, r.1, r.2, r.3, 14.0, 12.0, 0.5, 9.0);
        p.rrect_vgrad(r.0, r.1, r.2, r.3, 14.0, su(col.e1, 0.09), giu(col.e1, 0.07));
        p.rrect_line(r.0, r.1, r.2, r.3, 14.0, filo(), 1.0, fa(0.45), None);
        p.fill_a(r.0 + 12.0, r.1 + 1.0, r.2 - 24.0, 1.0, WHITE, 0.11);
    }

    fn sep(&mut self, x: f32, y: f32, w: f32) {
        if self.shows(y, 2.0) {
            self.f.p.fill_a(x, y, w, 1.0, filo(), fa(0.38));
            self.f.p.fill_a(x, y + 1.0, w, 1.0, WHITE, 0.05);
        }
    }

    /// Lo sfondo dorato sotto le lettere cercate.
    fn mark(&mut self, line: &str, x: f32, y: f32, size: f32, weight: super::gfx::Weight, lh: f32) {
        if self.q.is_empty() {
            return;
        }
        // La riga arriva già tradotta (da `wrap_lines`).
        let shown = line.to_string();
        let low = shown.to_lowercase();
        if low.len() != shown.len() {
            return;
        }
        if let Some(at) = low.find(&self.q) {
            let before = &shown[..at];
            let hit = &shown[at..at + self.q.len()];
            let x0 = x + self.f.measure(&crate::i18n::lit(before), size, weight);
            let w = self.f.measure(&crate::i18n::lit(hit), size, weight);
            self.f.p.rrect_a(x0 - 1.0, y + 1.0, w + 2.0, lh - 1.0, 3.0, GOLD, 0.45);
        }
    }

    /// Righe di testo già divise, con la ricerca evidenziata; restituisce l'altezza.
    #[allow(clippy::too_many_arguments)]
    fn lines(&mut self, lines: &[String], x: f32, y: f32, w: f32, size: f32, weight: super::gfx::Weight, c: Rgb, lh: f32) -> f32 {
        let mut yy = y;
        for l in lines {
            if self.shows(yy, lh) {
                self.mark(l, x, yy, size, weight, lh);
                self.f.p.text(&crate::i18n::lit(l), x, yy, w + 4.0, lh, size, weight, c, Align::Left);
            }
            yy += lh;
        }
        lh * lines.len() as f32
    }

    /// Titolo e descrizione di una riga (passo, consiglio): altezze e righe.
    fn two(&mut self, t: &str, d: &str, w: f32) -> (Vec<String>, Vec<String>, f32) {
        let title = self.f.p.wrap_lines(t, 15.0, BOLD, w, 3);
        let desc = self.f.p.wrap_lines(d, 13.2, SANS, w, 6);
        let h = 11.0 + title.len() as f32 * 20.0 + 1.0 + desc.len() as f32 * 18.5 + 11.0;
        (title, desc, h)
    }

    /// Un gruppo di righe con il loro segno a sinistra (numero o lampadina): restituisce l'altezza.
    fn rows(&mut self, c: &Cap, items: &[&(&str, &str)], x: f32, y: f32, w: f32, numbered: bool, min_h: f32) -> f32 {
        if items.is_empty() {
            return 0.0;
        }
        let tw = w - 16.0 - 30.0 - 12.0 - 16.0;
        let lays: Vec<_> = items.iter().map(|p| self.two(p.0, p.1, tw)).collect();
        let total: f32 = lays.iter().map(|l| l.2).sum();
        let h = total.max(min_h);
        self.group_bg((x, y, w, h));
        let mut cy = y;
        for (k, (p, (title, desc, rh))) in items.iter().zip(lays).enumerate() {
            let _ = p;
            if k > 0 {
                self.sep(x + 56.0, cy, w - 72.0);
            }
            if self.shows(cy, rh) {
                let mx = x + 16.0;
                let my = cy + 11.0;
                if numbered {
                    let (cx, ccy) = (mx + 14.0, my + 13.0);
                    self.f.p.shadow(cx - 14.0, ccy - 14.0, 28.0, 28.0, 14.0, 6.0, 0.35, 3.0);
                    self.f.p.glow(cx, ccy, 18.0, c.cb, 0.25);
                    self.f.p.rrect_vgrad(cx - 14.0, ccy - 14.0, 28.0, 28.0, 14.0, c.cb, c.c);
                    self.f.p.fill_a(cx - 7.0, ccy - 13.0, 14.0, 1.0, WHITE, 0.45);
                    self.f.p.text(&crate::i18n::lit(&(k + 1).to_string()), cx - 14.0, ccy - 14.0, 28.0, 28.0, 14.0, BOLD, WHITE, Align::Center);
                } else {
                    self.f.p.rrect_a(mx, my, 30.0, 30.0, 9.0, c.c, if pulito() { 0.12 } else { 0.22 });
                    self.f.p.rrect_line(mx, my, 30.0, 30.0, 9.0, c.cb, 1.0, 0.28, None);
                    self.f.p.icon(I_BULB, mx + 6.5, my + 6.5, 17.0, se(mix(c.cb, WHITE, 0.25), c.c));
                }
            }
            let tx = x + 16.0 + 30.0 + 12.0;
            let mut ty = cy + 11.0;
            let col = self.col;
            ty += self.lines(&title, tx, ty, tw, 15.0, BOLD, col.txt, 20.0) + 1.0;
            self.lines(&desc, tx, ty, tw, 13.2, SANS, col.dim, 18.5);
            cy += rh;
        }
        h
    }

    /// I tasti: un titolino per blocco, poi tasto e cosa fa.
    fn keys(&mut self, c: &Cap, all: bool, x: f32, y: f32, w: f32) -> f32 {
        let q = self.q.clone();
        let blocks: Vec<(&str, Vec<&(&str, &str)>)> = c.tasti.iter().map(|(t, rows)| (*t, rows.iter().filter(|p| all || tasto_has(p, &q)).collect::<Vec<_>>())).filter(|b| !b.1.is_empty()).collect();
        if blocks.is_empty() {
            return 0.0;
        }
        let kw = 86.0;
        let dw = w - 14.0 - kw - 14.0;
        let mut h = 6.0;
        let mut lays = Vec::new();
        for (_, rows) in &blocks {
            h += 26.0;
            let mut ls = Vec::new();
            for p in rows {
                let lines = self.f.p.wrap_lines(p.1, 13.5, SANS, dw, 3);
                let rh = (lines.len() as f32 * 18.0).max(26.0) + 10.0;
                h += rh;
                ls.push((lines, rh));
            }
            lays.push(ls);
        }
        h += 6.0;
        self.group_bg((x, y, w, h));
        let col = self.col;
        let mut cy = y + 6.0;
        for ((title, rows), ls) in blocks.iter().zip(lays) {
            if self.shows(cy, 26.0) {
                let up = crate::i18n::tr(title).to_uppercase();
                self.f.p.text(&crate::i18n::lit(&up), x + 14.0, cy + 6.0, w - 28.0, 18.0, 11.5, BOLD, col.faint, Align::Left);
            }
            cy += 26.0;
            for (p, (lines, rh)) in rows.iter().zip(ls) {
                if self.shows(cy, rh) {
                    let mut kx = x + 14.0;
                    for part in p.0.split(' ') {
                        kx += kbd(self.f, part, kx, cy + (rh - 26.0) / 2.0, 26.0, 12.5, &col) + 4.0;
                    }
                    let ty = cy + (rh - lines.len() as f32 * 18.0) / 2.0;
                    self.lines(&lines, x + 14.0 + kw + 14.0, ty, dw, 13.5, SANS, col.txt, 18.0);
                }
                cy += rh;
            }
        }
        h
    }

    /// I formati: un'etichetta e le piastrelle dei formati, che vanno a capo.
    fn formats(&mut self, c: &Cap, x: f32, y: f32, w: f32) -> f32 {
        if c.formati.is_empty() {
            return 0.0;
        }
        let lw = c.formati.iter().map(|(l, _)| self.f.measure(&crate::i18n::lit(&crate::i18n::tr(l).to_uppercase()), 12.0, BOLD)).fold(0.0, f32::max) + 14.0;
        let cx0 = x + 16.0 + lw;
        let room = x + w - 16.0 - cx0;
        // Prima le misure (per l'altezza del riquadro), poi il disegno.
        let mut places = Vec::new();
        let mut cy = y + 12.0;
        for (_, chips) in c.formati {
            let mut px = cx0;
            let mut row = Vec::new();
            for ch in chips.iter() {
                let cw = self.f.measure(&formato(ch), 12.5, BOLD) + 16.0;
                if px > cx0 && px + cw > cx0 + room {
                    px = cx0;
                    cy += 27.0;
                }
                row.push((*ch, px, cy, cw));
                px += cw + 5.0;
            }
            places.push(row);
            cy += 27.0 + 4.0;
        }
        let h = cy - y + 8.0;
        self.group_bg((x, y, w, h));
        let col = self.col;
        for ((label, _), row) in c.formati.iter().zip(places) {
            if let Some(first) = row.first() {
                if self.shows(first.2, 24.0) {
                    let up = crate::i18n::tr(label).to_uppercase();
                    self.f.p.text(&crate::i18n::lit(&up), x + 16.0, first.2, lw, 22.0, 12.0, BOLD, col.faint, Align::Left);
                }
            }
            for (ch, px, py, cw) in row {
                if !self.shows(py, 22.0) {
                    continue;
                }
                let hit = !self.q.is_empty() && ch.to_lowercase().contains(&self.q);
                self.f.p.rrect_a(px, py, cw, 22.0, 7.0, if hit { GOLD } else { c.c }, if hit { 0.45 } else if pulito() { 0.10 } else { 0.22 });
                self.f.p.rrect_line(px, py, cw, 22.0, 7.0, c.cb, 1.0, 0.28, None);
                self.f.p.text(&formato(ch), px, py, cw, 22.0, 12.5, BOLD, se(mix(c.cb, WHITE, 0.5), mix(c.c, col.txt, 0.25)), Align::Center);
            }
        }
        h
    }

    /// Le domande: una riga che si apre con la risposta sotto.
    fn faq(&mut self, c: &Cap, all: bool, x: f32, y: f32, w: f32) -> f32 {
        let q = self.q.clone();
        let items: Vec<(usize, &(&str, &str))> = c.domande.iter().enumerate().filter(|(_, p)| all || pair_has(p, &q)).collect();
        if items.is_empty() {
            return 0.0;
        }
        let tw = w - 32.0 - 30.0;
        let mut lays = Vec::new();
        let mut total = 0.0;
        for (k, p) in &items {
            let open_bit = self.g.domande & (1 << (*k as u32).min(31)) != 0;
            let open = open_bit || (!q.is_empty() && pair_has(p, &q) && !all);
            let act = Act::Guida(GuidaAct::Domanda(*k as u8));
            let t = self.f.tween(&act, Slot::Open, open as u8 as f32, 260, ease_out);
            let title = self.f.p.wrap_lines(p.0, 15.0, BOLD, tw, 2);
            let ans = self.f.p.wrap_lines(p.1, 14.0, SANS, tw, 8);
            let head = 14.0 + title.len() as f32 * 20.0 + 14.0;
            let body = ans.len() as f32 * 20.0 + 14.0;
            let rh = head + body * t;
            total += rh;
            lays.push((title, ans, head, rh, t, act));
        }
        self.group_bg((x, y, w, total));
        let col = self.col;
        let mut cy = y;
        for (n, (title, ans, head, rh, t, act)) in lays.into_iter().enumerate() {
            if n > 0 {
                self.sep(x + 16.0, cy, w - 32.0);
            }
            if self.shows(cy, rh) {
                let hot = self.f.hover_t(&act, true);
                if hot > 0.01 {
                    self.f.p.rrect_a(x + 1.0, cy + 1.0, w - 2.0, head - 2.0, 13.0, velo(), va(0.04 * hot));
                }
                self.lines(&title, x + 16.0, cy + 14.0, tw, 15.0, BOLD, col.txt, 20.0);
                self.f.p.icon_turned(I_DOWN, x + w - 34.0, cy + (head - 16.0) / 2.0, 16.0, col.dim, 180.0 * t);
                self.f.focus_ring((x, cy, w, head), 13.0, &act);
                if t > 0.01 {
                    self.f.p.push_clip(x, cy + head, w, rh - head);
                    let ink = mix(col.e1, col.dim, t);
                    self.lines(&ans, x + 16.0, cy + head - 4.0, tw, 14.0, SANS, ink, 20.0);
                    self.f.p.pop_clip();
                }
            }
            self.hit((x, cy, w, head), act);
            cy += rh;
        }
        total
    }

    /// L'esempio animato: il file entra, la barra si riempie, la copia nasce accanto.
    fn demo(&mut self, i: usize, c: &Cap, d: &Demo, r: R) {
        if !self.shows(r.1, r.3) {
            return;
        }
        let col = self.col;
        let p = &mut self.f.p;
        // Il fondo infossato, con la luce del colore del capitolo dall'alto.
        p.rrect_a(r.0, r.1 + 1.0, r.2, r.3, 14.0, WHITE, 0.06);
        let (alto, basso) = (se(mix(col.stage, c.c, 0.30), mix(WHITE, c.cb, 0.22)), se(col.stage, mix(WHITE, c.cb, 0.07)));
        p.rrect_vgrad(r.0, r.1, r.2, r.3, 14.0, alto, basso);
        p.glow(r.0 + r.2 / 2.0, r.1, r.2 * 0.5, c.cb, 0.12);
        p.rrect_line(r.0, r.1, r.2, r.3, 14.0, filo(), 1.4, fa(0.55), None);
        let up = crate::i18n::tr("Esempio").to_uppercase();
        p.text(&crate::i18n::lit(&up), r.0 + 16.0, r.1 + 12.0, 200.0, 16.0, 11.5, BOLD, col.faint, Align::Left);
        // Il giro dell'animazione: 0..1 (fermo a 0.75 = tutto visibile, quando è finita).
        let k = match self.demo {
            Some((at, v)) if at == i => v,
            _ => 0.75,
        };
        let seg = |a: f32, b: f32| ((k - a) / (b - a)).clamp(0.0, 1.0);
        let src_a = seg(0.0, 0.10).min(1.0 - seg(0.92, 1.0));
        let fill = seg(0.16, 0.52);
        let pulse = (seg(0.16, 0.30) * std::f32::consts::PI).sin() * (1.0 - seg(0.46, 0.56));
        let dst_a = seg(0.52, 0.62).min(1.0 - seg(0.92, 1.0));
        let nota = self.f.p.wrap_lines(d.nota, 12.8, SANS, r.2 - 32.0, 3);
        let nota_h = nota.len() as f32 * 18.0;
        let stage_y = r.1 + 34.0;
        let stage_h = r.3 - 34.0 - nota_h - 14.0;
        let cy = stage_y + stage_h / 2.0;
        let mid_w = 110.0;
        let side = (r.2 - 32.0 - mid_w) / 2.0;
        let lx = r.0 + 16.0 + side / 2.0;
        let rx = r.0 + 16.0 + side + mid_w + side / 2.0;
        doc(self.f, lx - 18.0 * (1.0 - ease_out(src_a)), cy, d.da, "il tuo file", src_a, &col);
        doc(self.f, rx, cy + 8.0 * (1.0 - back_out(dst_a)), d.a, "la copia nuova", dst_a, &col);
        // In mezzo: l'incavo dell'attività, la barra e il verbo.
        let mx = r.0 + 16.0 + side + mid_w / 2.0;
        socket(self.f, mx, cy - 18.0, 21.0 + 2.0 * pulse, c.icon, 22.0, c.c, c.cb, pulse > 0.05 || dst_a > 0.5, &col);
        let bw = mid_w - 10.0;
        let by = cy + 12.0;
        let p = &mut self.f.p;
        p.rrect_vgrad(mx - bw / 2.0, by, bw, 5.0, 2.5, giu(col.stage, 0.5), giu(col.stage, 0.3));
        if fill > 0.0 {
            p.glow(mx - bw / 2.0 + bw * fill, by + 2.5, 10.0, c.cb, 0.35);
            p.rrect_vgrad(mx - bw / 2.0, by, bw * fill, 5.0, 2.5, c.cb, c.c);
        }
        p.text(d.verbo, mx - mid_w / 2.0 - 10.0, by + 10.0, mid_w + 20.0, 18.0, 12.0, BOLD, se(mix(c.cb, WHITE, 0.45), mix(c.c, col.txt, 0.25)), Align::Center);
        let col2 = col.dim;
        let ny = r.1 + r.3 - 12.0 - nota_h;
        self.lines(&nota, r.0 + 16.0, ny, r.2 - 32.0, 12.8, SANS, col2, 18.0);
    }
}

/// Un documento disegnato (foglio con l'angolo piegato e il formato colorato), con il nome sotto.
fn doc(f: &mut Frame, cx: f32, cy: f32, file: (&str, &str), sotto: &str, a: f32, col: &Col) {
    if a <= 0.01 {
        return;
    }
    let (w, h) = (60.0, 76.0);
    let (x, y) = (cx - w / 2.0, cy - h / 2.0 - 16.0);
    let tc = tinta(file.1);
    let fade = |c: Rgb| mix(col.stage, c, a);
    let p = &mut f.p;
    p.shadow(x, y, w, h, 8.0, 10.0, 0.5 * a, 7.0);
    p.rrect_vgrad(x, y, w, h, 8.0, fade(WHITE), fade(se(hex(0xE6E0EE), hex(0xEEF2F8))));
    // L'angolo piegato in alto a destra.
    p.rrect_vgrad(x + w - 16.0, y, 16.0, 16.0, 4.0, fade(se(hex(0xC9C0D6), hex(0xCBD5E3))), fade(se(hex(0xB8AECA), hex(0xB5C2D4))));
    for (k, wl) in [(0.0, 0.72), (1.0, 0.56), (2.0, 0.72)] {
        p.rrect_a(x + 10.0, y + 22.0 + k * 9.0, (w - 20.0) * wl, 4.0, 2.0, se(hex(0xD8D1E2), hex(0xD5DDE8)), a);
    }
    let tag = crate::i18n::lit(file.1);
    let tw = f.measure(&tag, 10.5, BOLD) + 10.0;
    let p = &mut f.p;
    p.rrect_vgrad(x + 8.0, y + h - 24.0, tw, 16.0, 5.0, fade(tc.1), fade(tc.0));
    p.text(&tag, x + 8.0, y + h - 24.0, tw, 16.0, 10.5, BOLD, fade(WHITE), Align::Center);
    let ny = y + h + 6.0;
    p.text(&crate::i18n::lit(file.0), cx - 85.0, ny, 170.0, 18.0, 12.5, BOLD, fade(col.txt), Align::Center);
    p.text(sotto, cx - 85.0, ny + 17.0, 170.0, 16.0, 11.5, SANS, fade(col.dim), Align::Center);
}

/// I colori di un formato, come nella coda di Cedro.
fn tinta(tag: &str) -> (Rgb, Rgb) {
    let (c, cb) = match tag {
        "JPG" | "PNG" | "HEIC" | "TIF" | "CZI" => (0x1F8A62, 0x3CCB9A),
        "PDF" => (0xD2382C, 0xFF6B60),
        "DOCX" => (0x2B6FD3, 0x5B9BF5),
        "XLSX" => (0x1E7B45, 0x3DCB8A),
        "M4A" | "MP3" | "FLAC" => (0xD4570E, 0xFF8A3D),
        "MP4" | "MOV" | "FCS" => (0x7A3FC8, 0xA982EE),
        "P7M" => (0x5B4BD1, 0x9A8CF8),
        "SVS" | "OME" => (0xB0306E, 0xF06CA8),
        "DCM" => (0x4A5568, 0xA0AEC0),
        "AB1" | "FASTA" => (0xC2410C, 0xFB923C),
        "XML" => (0x0E7490, 0x22D3EE),
        "URL" => (0x1E8A55, 0x3DCB8A),
        _ => (0x55657A, 0xAFA3C4),
    };
    (hex(c), hex(cb))
}

/// La testata di un capitolo: l'incavo grande, il nome, una riga che spiega e «Apri…».
fn cap_head(pg: &mut Pane, i: usize, c: &Cap, x: f32, y: f32, w: f32) -> f32 {
    let theme = pg.f.theme;
    let label = etichetta_apri(theme, c);
    let bw = label.as_ref().map(|l| btn_w(pg.f, l, true)).unwrap_or(0.0);
    let tw = w - 68.0 - if bw > 0.0 { bw + 18.0 } else { 0.0 };
    let title = pg.f.p.wrap_lines(c.nome, 22.0, BOLD, tw, 2);
    let sub = pg.f.p.wrap_lines(c.sub, 14.0, SANS, tw, 3);
    let body = title.len() as f32 * 28.0 + 4.0 + sub.len() as f32 * 20.0;
    let h = 24.0 + body.max(56.0) + 12.0;
    if pg.shows(y, h) {
        let col = pg.col;
        let top = y + 24.0;
        socket(pg.f, x + 28.0, top + 28.0, 26.0, c.icon, 30.0, c.c, c.cb, true, &col);
        let ty = top + (56.0 - body).max(0.0) / 2.0;
        let after = pg.lines(&title, x + 68.0, ty, tw, 22.0, BOLD, col.txt, 28.0);
        pg.lines(&sub, x + 68.0, ty + after + 4.0, tw, 14.0, SANS, col.dim, 20.0);
        if let Some(l) = label {
            let act = Act::Guida(GuidaAct::Apri(i as u8));
            let b = (x + w - bw, top + 28.0 - 20.0, bw, 40.0);
            relief(pg.f, b, &crate::i18n::lit(&l), Some(I_EXT), act.clone(), true, Some(se(c.cb, c.c)), &col);
            pg.hit(b, act);
        }
    }
    h
}

/// Un capitolo intero; restituisce l'altezza.
fn capitolo(pg: &mut Pane, i: usize, x: f32, y: f32, w: f32) -> f32 {
    let c = &CAPS[i];
    let q = pg.q.clone();
    let all = q.is_empty() || head_has(c, &q);
    let mut h = cap_head(pg, i, c, x, y, w);
    let gap = 14.0;
    let passi: Vec<&(&str, &str)> = c.passi.iter().filter(|p| all || pair_has(p, &q)).collect();
    // In alto: l'esempio a sinistra e i passi a destra (o solo i passi).
    match (&c.demo, all) {
        (Some(d), true) => {
            let lw = ((w - gap) * 0.51).floor();
            let rw = w - gap - lw;
            // L'altezza dei passi decide; l'esempio ha bisogno di almeno 250.
            let probe = {
                let tw = rw - 16.0 - 30.0 - 12.0 - 16.0;
                passi.iter().map(|p| pg.two(p.0, p.1, tw).2).sum::<f32>()
            };
            let nota = pg.f.p.wrap_lines(d.nota, 12.8, SANS, lw - 32.0, 3).len() as f32 * 18.0;
            let dh = probe.max(214.0 + nota);
            pg.demo(i, c, d, (x, y + h, lw, dh));
            pg.rows(c, &passi, x + lw + gap, y + h, rw, true, dh);
            h += dh + gap;
        }
        _ => {
            let ph = pg.rows(c, &passi, x, y + h, w, true, 0.0);
            if ph > 0.0 {
                h += ph + gap;
            }
        }
    }
    if !c.domande.is_empty() {
        let fh = pg.faq(c, all, x, y + h, w);
        if fh > 0.0 {
            h += fh + gap;
        }
    }
    // Sotto: «buono a sapersi» a sinistra, tasti e formati a destra (o una colonna sola).
    let consigli: Vec<&(&str, &str)> = c.consigli.iter().filter(|p| all || pair_has(p, &q)).collect();
    let keys_any = c.tasti.iter().any(|(_, rows)| rows.iter().any(|p| all || tasto_has(p, &q)));
    let fmt_any = !c.formati.is_empty() && (all || formati_has(c, &q));
    let side_any = keys_any || fmt_any;
    if consigli.is_empty() && !side_any {
        return h;
    }
    let (lw, rx, rw) = if !consigli.is_empty() && side_any {
        let lw = ((w - gap) * 0.57).floor();
        (lw, x + lw + gap, w - gap - lw)
    } else {
        (w, x, w)
    };
    let left = if consigli.is_empty() { 0.0 } else { pg.rows(c, &consigli, x, y + h, lw, false, 0.0) };
    let mut right = 0.0;
    if side_any {
        let k = if keys_any { pg.keys(c, all, rx, y + h, rw) } else { 0.0 };
        right += k;
        if fmt_any {
            if k > 0.0 {
                right += gap;
            }
            right += pg.formats(c, rx, y + h + right, rw);
        }
    }
    h + left.max(right) + gap
}

fn pane(f: &mut Frame, g: &Guida, caps: &[usize], r: R, col: &Col) {
    let q = norm(&g.query);
    let target = f.ui.scroll(Scroll::Guida);
    let off = f.tween(&Act::Guida(GuidaAct::Anchor(1)), Slot::Glide, target, g.glide_ms.get(), ease_out);
    let x = r.0 + PANE_PAD;
    let w = r.2 - 2.0 * PANE_PAD - 4.0;
    f.p.push_clip(r.0, r.1, r.2, r.3);
    let mut y = r.1 + 6.0 - off;
    let mut tops = [f32::NAN; CAPS.len()];
    // L'esempio animato del capitolo in vista: due giri, poi fermo con tutto visibile.
    let active = g.active.get();
    let (dc, t0) = g.demo.get();
    let t0 = if dc != active {
        g.demo.set((active, f.ms));
        f.ms
    } else {
        t0
    };
    let el = f.ms.saturating_sub(t0);
    let demo = if f.ui.calm || el >= 2 * DEMO_MS { None } else { Some((active, (el % DEMO_MS) as f32 / DEMO_MS as f32)) };
    if demo.is_some() && CAPS[active].demo.is_some() {
        f.animating = true;
    }
    let mut any = false;
    {
        let mut pg = Pane { f: &mut *f, g, col: *col, clip: r, q: q.clone(), demo };
        for &i in caps {
            if !cap_matches(&CAPS[i], &q) {
                continue;
            }
            any = true;
            tops[i] = y + off - r.1;
            y += capitolo(&mut pg, i, x, y, w);
        }
        if !any {
            let text = format!("{} «{}»", crate::i18n::tr("Niente nella Guida per"), g.query.trim());
            pg.f.p.icon(I_FIND, x + w / 2.0 - 18.0, r.1 + 80.0, 36.0, col.faint);
            pg.f.p.text(&crate::i18n::lit(&text), x, r.1 + 126.0, w, 26.0, 16.0, SEMI, col.dim, Align::Center);
            pg.f.p.text("Prova con un'altra parola, o un formato come «pdf» o «fcs».", x, r.1 + 154.0, w, 22.0, 14.0, SANS, col.faint, Align::Center);
        }
    }
    // Sotto l'ultimo capitolo resta spazio: anche l'ultimo può arrivare in cima.
    let content = y + off - r.1 + r.3 * 0.45;
    let max = (content - r.3).max(0.0);
    f.p.pop_clip();
    f.scrolls.push((r, Scroll::Guida, max));
    if max > 0.0 {
        let bar = (r.3 * r.3 / content).max(36.0);
        let by = r.1 + 4.0 + (r.3 - 8.0 - bar) * (off / max).clamp(0.0, 1.0);
        f.p.rrect_a(r.0 + r.2 - 9.0, by, 5.0, bar, 2.5, velo(), if pulito() { 0.19 } else { 0.16 });
    }
    // Il capitolo in vista: l'ultimo che comincia sopra la cima della pagina (più un poco).
    let probe = off + 60.0;
    let mut best = None;
    for &i in caps {
        let t = tops[i];
        if t.is_nan() {
            continue;
        }
        if best.is_none() || t <= probe {
            best = Some(i);
        }
    }
    if off >= max - 1.0 && max > 0.0 {
        if let Some(&last) = caps.iter().rev().find(|&&i| !tops[i].is_nan() && tops[i] < off + r.3 * 0.6) {
            best = Some(last);
        }
    }
    if let Some(b) = best {
        g.active.set(b);
    }
    *g.tops.borrow_mut() = tops;
}

/// Vero se il punto è sopra la Guida aperta (per il cursore e la rotella).
pub fn covers(g: Option<&Guida>, r: R, x: f32, y: f32) -> bool {
    g.is_some_and(|g| g.open) && inside(r, x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ogni_pagina_della_barra_ha_il_suo_capitolo() {
        // Ogni pagina del Cedro di partenza e di Cedro 4 Labs ha un capitolo che la apre: una funzione
        // nuova nella barra non resta senza spiegazione.
        for lab in Lab::CEDRO.iter().chain(Lab::LAB.iter()).chain(Lab::STANDARD.iter()) {
            let trovato = CAPS.iter().any(|c| matches!(c.apri, Apri::Lab(l) | Apri::SoloLabs(l) if l == *lab || lab_in_labs(l) == *lab));
            assert!(trovato, "nessun capitolo della Guida apre «{}»", lab.name());
        }
    }

    #[test]
    fn in_cedro_4_labs_prima_il_laboratorio_e_niente_video_dal_web() {
        let labs = ordine(ThemeId::CedroLabs);
        let cedro = ordine(ThemeId::Cedro);
        assert_eq!(cedro.len(), CAPS.len());
        assert_eq!(labs.len(), CAPS.len() - 1);
        assert!(labs.iter().all(|&i| !CAPS[i].no_labs));
        let primo_labs = |o: &[usize]| o.iter().position(|&i| CAPS[i].g == Gruppo::Labs).unwrap();
        let primo_cedro = |o: &[usize]| o.iter().position(|&i| CAPS[i].g == Gruppo::Cedro).unwrap();
        assert!(primo_labs(&labs) < primo_cedro(&labs));
        assert!(primo_cedro(&cedro) < primo_labs(&cedro));
    }

    #[test]
    fn la_ricerca_trova_formati_tasti_e_domande() {
        let trova = |q: &str| CAPS.iter().filter(|c| cap_matches(c, q)).map(|c| c.nome).collect::<Vec<_>>();
        assert!(trova("fcs").contains(&"Analizza citometria"));
        assert!(trova("f9").contains(&"Annulla, ripeti e tasti"));
        assert!(trova("oscura").contains(&"Modifica un PDF"));
        assert!(trova("internet").contains(&"Domande"));
        assert!(trova("parolachenonce").is_empty());
    }

    /// Tutti i testi della Guida che passano dalla traduzione (i nomi dei file, dei formati e dei tasti no).
    fn testi() -> Vec<&'static str> {
        let mut v: Vec<&'static str> = vec![
            "Guida", "Scegli Cedro 4 Labs", "Apri {}", "Impostazioni", "tutto quello che sa fare, passo per passo",
            "Cerca: «oscura», «fcs», «sottotitoli»…", "Tutto gira su questo computer", "Novità di ogni versione",
            "Segnala un problema", "apre la Guida da qualsiasi punto", "la chiude", "Esempio", "il tuo file",
            "la copia nuova", "Niente nella Guida per", "Prova con un'altra parola, o un formato come «pdf» o «fcs».", "Invio",
        ];
        for g in [Gruppo::Inizio, Gruppo::Cedro, Gruppo::Labs, Gruppo::Resto] {
            v.push(g.nome());
        }
        for c in &CAPS {
            v.extend([c.nome, c.sub]);
            if let Some(d) = &c.demo {
                v.extend([d.verbo, d.nota]);
            }
            for (t, d) in c.passi.iter().chain(c.consigli).chain(c.domande) {
                v.extend([*t, *d]);
            }
            for (t, righe) in c.tasti {
                v.push(t);
                v.extend(righe.iter().map(|r| r.1));
            }
            for (l, chips) in c.formati {
                v.push(l);
                v.extend(chips.iter().filter(|ch| formato_a_parole(ch)));
            }
            if let Apri::Imp(i) = c.apri {
                v.push(super::super::impostazioni::nome_sezione(i as usize));
            }
            if let Apri::Lab(l) | Apri::SoloLabs(l) = c.apri {
                v.extend([l.name(), lab_in_labs(l).name()]);
            }
        }
        v
    }

    #[test]
    fn ogni_testo_e_tradotto_in_tutte_le_lingue() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("i18n");
        let mut mancano = Vec::new();
        for lingua in ["en", "de", "es", "fr", "pt"] {
            let tabella = std::fs::read_to_string(dir.join(format!("{lingua}.tsv"))).unwrap();
            let chiavi: std::collections::HashSet<&str> = tabella.lines().filter(|r| !r.starts_with('#')).filter_map(|r| r.split_once('\t').map(|p| p.0)).collect();
            for t in testi() {
                if !chiavi.contains(t) {
                    mancano.push(format!("{lingua}: «{t}»"));
                }
            }
        }
        mancano.sort();
        mancano.dedup();
        assert!(mancano.is_empty(), "{} testi della Guida senza traduzione:\n{}", mancano.len(), mancano.join("\n"));
    }
}
