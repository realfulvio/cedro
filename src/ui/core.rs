//! I pezzi comuni dei temi: le azioni che un clic può fare, le zone cliccabili raccolte mentre si
//! disegna, e i controlli (pulsanti, scelte, levette, cursori, campi) con i colori del tema.
//! Ogni fotogramma si ridisegna tutto e si raccolgono di nuovo le zone: niente stato nascosto.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use super::assets as ic;
use super::gfx::{Align, Fit, Painter, Rgb, Weight};
use super::model::{Activity, App, FileState, PdfMode};
use super::theme::{cima, mix, pulito, Palette, ThemeId};
use crate::conversioni::Opt;
use crate::engine::{ExistsChoice, Kind};

pub type R = (f32, f32, f32, f32);

pub fn inside(r: R, x: f32, y: f32) -> bool {
    x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3
}

/// Le scelte dei download che si aprono in un elenco.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum LinkMenu {
    Quality,
    Format,
    Subtitles,
}

/// Le spunte dei download.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum LinkFlag {
    Thumbnail,
    Chapters,
    Split,
    Sponsors,
    Normalize,
    Playlist,
    SkipExisting,
}

/// I campi in cui si scrive.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Field {
    Opt(Opt),
    Link(bool),
    /// Unire i PDF: le pagine di un file della coda (indice in `files`).
    FilePages(usize),
    /// «Rivedi»: il testo di una frase della trascrizione.
    Review(usize),
    /// «Rivedi», scheda «Chi parla»: il nome di una voce.
    VoiceName(u8),
    /// Visualizzatore della firma: «Verifica alla data», un altro giorno (gg/mm/aaaa).
    FirmaDate,
    /// «Firma documenti»: il PIN, motivo e luogo della firma, la fine del nome; i campi del riquadro PIN/PUK.
    FirmaPin,
    FirmaReason,
    FirmaLocation,
    FirmaSuffix,
    FirmaDlg(u8),
    /// Cedro 4 Labs, finestrella del caso: il codice e la nota.
    CasoCodice,
    CasoNota,
    /// L'editor dei PDF: i campi in cui si scrive.
    Ed(super::pdfedact::EdField),
    /// Impostazioni: la ricerca in alto e quella dei componenti.
    ImpCerca,
    ImpCrediti,
    /// La Guida: la ricerca in alto.
    GuidaCerca,
    /// Cedro 4 Labs, «Inizio»: la ricerca dei formati e degli strumenti.
    LabsCerca,
    /// Video dal web, registrazioni GoToWebinar: 0 nome, 1 cognome, 2 email.
    Webinar(u8),
    /// «Detta dal vivo»: la parola da correggere.
    DettParola,
    /// L'elettroforesi: 0 la regione, 1 la soglia del verde, 2 quella del giallo.
    Elet(u8),
    /// «Segnala un problema»: l'oggetto, il testo (su più righe) e l'email.
    SegnalaOggetto,
    SegnalaTesto,
    SegnalaEmail,
}

/// Le parti che si aprono e si chiudono («Altre opzioni»…).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Fold {
    MoreOptions,
    /// Il Cedro di partenza: la coda come elenco invece del file grande.
    ListView,
    LinkMore,
    Log,
}

/// Le zone che scorrono.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Scroll {
    Queue,
    /// Cedro 4 Labs, «Detta dal vivo»: il foglio (in pausa si scorre a mano).
    Dettato,
    Inspector,
    Links,
    Log,
    Preview,
    Page,
    /// «Rivedi»: le frasi, e i punti da controllare.
    Review,
    ReviewFlags,
    /// «Rivedi», scheda «Chi parla»: le voci.
    ReviewVoices,
    /// «Rivedi», scheda «Riassunto».
    ReviewSummary,
    /// «Firma digitale»: la pagina, il documento del visualizzatore, le sue miniature e il pannello delle firme.
    Firma,
    FirmaDoc,
    FirmaThumbs,
    FirmaPanel,
    /// «Firma documenti», «Chiavetta e certificati», «Opzioni della firma».
    FirmaSign,
    /// Cedro 4 Labs: l'elenco dei lavori di oggi.
    Lavori,
    /// L'editor dei PDF: le pagine, le miniature, i commenti e il pannello delle proprietà.
    EdPage,
    /// Lo scorrimento in orizzontale della pagina ingrandita.
    EdPageX,
    EdThumbs,
    EdComments,
    EdProps,
    /// Cedro 4 Labs, dati degli strumenti: l'elenco, i dati dello strumento e il file Allotrope.
    Strum,
    /// Cedro 4 Labs, citometria e sequenze: la tabella e la sequenza.
    LabDati,
    /// Impostazioni: la pagina e l'elenco dei componenti.
    Imp,
    ImpCrediti,
    /// La Guida: la pagina dei capitoli.
    Guida,
    /// «Segnala un problema»: il registro o i dati del PC aperti in grande.
    Segnala,
}

/// Cosa fa un clic.
#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    Activity(Activity),
    /// La pagina delle Impostazioni.
    Imp(super::impostazioni::ImpAct),
    /// La pagina della Guida.
    Guida(super::guida::GuidaAct),
    /// «Segnala un problema»: il fumetto e la sua finestrella.
    Segnala(super::segnala::SegAct),
    /// Cedro 4 Labs: una pagina della barra di sinistra; e una pagina con la voce già scelta.
    Lab(super::model::Lab),
    LabGo(super::model::Lab, &'static str),
    Category(usize),
    Restart,
    Action(&'static str),
    FormatMenu,
    AddFiles,
    AddFolder,
    AddMenu,
    Remove(usize),
    RemoveChecked,
    Check(usize),
    CheckAll,
    Select(usize),
    OptSwitch(Opt),
    OptMenu(Opt),
    OptPick(Opt, u32),
    OptSlider(Opt),
    Edit(Field),
    /// Menu del tasto destro in un campo di testo.
    FieldCut,
    FieldCopy,
    FieldPaste,
    FieldClear,
    FieldSelectAll,
    Quality,
    DestMenu,
    DestSame,
    DestPick,
    ExistsMenu,
    ExistsPick(usize),
    Start,
    Cancel,
    Fold(Fold),
    SetSimple(bool),
    ResetRecommended,
    OpenGuide,
    /// Riduce la barra delle pagine a sole icone, o la riallarga.
    RailToggle,
    OpenSettings,
    /// Cedro 4 Labs: la finestrella del caso (si apre, si conferma, si toglie, si chiude) e l'elenco dei lavori.
    CasoApri,
    CasoOk,
    CasoTogli,
    CasoChiudi,
    LavoriApri,
    /// Cedro 4 Labs: i file sotto l'anteprima come miniature (vero) o come elenco (falso).
    LabMiniature(bool),
    /// «Copia per il quaderno» di un lavoro (indice tra quelli di oggi, dal più nuovo).
    Quaderno(usize),
    /// «Copia per il quaderno» del lavoro appena finito, dal pannello del risultato.
    QuadernoUltimo,
    /// Il registro dei lavori (tutti quelli ricordati) salvato in un file CSV da aprire con Excel.
    LavoriEsporta,
    OpenPath(PathBuf),
    Minimize,
    Maximize,
    Close,
    Step(u8),
    Next,
    Back,
    LinkAdd(bool),
    LinkRemove(bool, usize),
    LinkAudio(bool, bool),
    LinkMenu(bool, LinkMenu),
    LinkPick(bool, LinkMenu, usize),
    LinkFlag(bool, LinkFlag),
    LinkDest(bool),
    CopyLog,
    TrFormat(bool),
    TrModelMenu,
    TrModel(usize),
    PagePrev,
    PageNext,
    /// Play o pausa dell'audio o del video in anteprima.
    MediaPlay,
    /// La barra della posizione dell'audio o del video (si trascina).
    MediaSeek,
    /// Salta avanti o indietro di tanti secondi nell'audio in anteprima.
    MediaSkip(i32),
    /// Alla frase prima (-1) o dopo (1).
    MediaPhrase(i32),
    /// La velocità dell'audio in anteprima (indice in `SPEEDS`).
    MediaSpeed(u8),
    /// Il volume dell'audio in anteprima (si trascina).
    MediaVolume,
    /// Come si vede Trascrivi: 0 solo onda, 1 onda e testo, 2 solo testo.
    TrView(u8),
    /// Il bordo del pannello di destra, che si trascina per allargarlo o stringerlo.
    SideGrip,
    /// Cedro 4 Labs: i bordi trascinabili della barra delle pagine e del pannello di destra.
    LabRailGrip,
    LabSideGrip,
    /// Cedro 4 Labs, il pannello delle opzioni che galleggia sopra l'immagine: la barra da cui si sposta,
    /// un bordo da cui si allarga o si allunga (1 sinistra, 2 destra, 4 sotto, sommati negli angoli),
    /// i pulsanti della barra (riduci, aggancia, rimetti com'era, nascondi) e «Opzioni» che lo riapre.
    LabPanMove,
    LabPanSize(u8),
    LabPanMin,
    LabPanDock,
    LabPanReset,
    LabPanHide,
    LabPanShow,
    /// La barra delle pagine resta aperta (come prima) o torna a sole icone che si aprono col mouse.
    LabRailPin,
    /// Solo l'immagine: via barra, pannello e file in coda (tasto Tab), e ritorno.
    LabSolo,
    /// Il vetrino: si trascina per spostarsi, la panoramica per saltare, i pulsanti dello zoom.
    VetPan,
    VetMappa,
    VetZoom(i8),
    VetMag(u8),
    /// «Trascrivi e riassumi»: la scheda «Da un file audio» (false) o «Detta dal vivo» (true).
    DettTab(bool),
    /// «Detta ora» (Inizio) e «Detta il referto» (Firma e manda referti): la scheda nuova, già aperta.
    DettaOra(bool),
    DettRegistra,
    DettPausa,
    DettFine,
    /// Il pulsante grande del pannello: «Finisci e salva», «Salva».
    DettVai,
    DettNuovo,
    DettRiprendi,
    DettButta,
    /// Clic su una parola del foglio (frase, parola) e la finestrella per correggerla.
    DettParola(u32, usize),
    DettCorreggi,
    DettRicorda,
    DettChiudiParola,
    DettSezione(usize),
    DettUscita(u8),
    DettLingua(usize),
    DettRipassata(usize),
    DettFormatoAudio(usize),
    DettTerminiMenu,
    DettTermini(usize),
    DettModelloMenu,
    DettModello(usize),
    DettMicMenu,
    DettMic(usize),
    DettProva,
    DettComandi,
    DettCursore,
    DettPausaAuto,
    DettDestMenu,
    DettDestPredefinita,
    /// «Altre azioni»: 1 firma, 2 riassumi, 3 togli i nomi.
    DettManda(u8),
    DettApri,
    /// «Le mie parole»: toglie una parola.
    DettDimentica(usize),
    /// La barra di scorrimento del testo che si trascrive (si trascina).
    LogScroll,
    CompactTab(u8),
    OpenFull,
    Theme(ThemeId),
    Answer(ExistsChoice),
    DismissNotice,
    MenuPick(usize),
    ActivityMenu,
    /// I tre pulsanti della scheda PDF: Converti, Unisci, Dividi.
    PdfMode(PdfMode),
    /// Unire i PDF: sposta un file di tanti posti (su è negativo).
    MoveFile(usize, i32),
    /// Unire i PDF: la maniglia di una riga, che si trascina in su o in giù (indice del file, altezza della riga).
    RowDrag(usize, u16),
    /// Dividere i PDF: il taglio dopo una pagina (file, pagina da 1).
    Cut(usize, u32),
    /// «Pagine»: una pagina del banco, che si sceglie con un clic o si trascina
    /// (file, posto, larghezza e altezza di un posto, posti per riga).
    PageDrag(usize, usize, u16, u16, u16),
    /// «Pagine»: gira le pagine scelte (file, 1 orario, -1 antiorario).
    PagesRotate(usize, i32),
    /// «Pagine»: toglie (o rimette) le pagine scelte.
    PagesRemove(usize),
    /// «Pagine»: copia le pagine scelte in un PDF nuovo.
    PagesExtract(usize),
    /// «Pagine»: sceglie tutte le pagine, o nessuna.
    PagesAll(usize),
    /// «Pagine»: torna alle pagine com'erano.
    PagesReset(usize),
    /// Le frecce in alto a destra (e Ctrl+Z, Ctrl+Y fuori dai campi): annulla (`true`) o ripeti l'ultima cosa
    /// fatta in quel che si vede (vedi `App::undo_where`).
    UndoHere(bool),
    /// «Pagine»: l'elenco dei PDF per scegliere quello sul banco.
    PagesFileMenu,
    /// «Pagine» con numeri o filigrana: la pagina della striscia da vedere in grande (file, posto).
    StampPick(usize, usize),
    /// «Rivedi»: apre la revisione del file della coda (indice in `files`), o la chiude.
    ReviewOpen(usize),
    ReviewClose,
    ReviewPlay,
    /// La barra della posizione (si trascina).
    ReviewSeek,
    /// Salta avanti o indietro di tanti secondi.
    ReviewSkip(i32),
    /// Il tempo di una frase: la fa sentire da lì.
    ReviewRow(usize),
    /// Sceglie la frase da correggere.
    ReviewPick(usize),
    ReviewFlag(usize),
    ReviewFix(usize),
    ReviewDismiss(usize),
    ReviewFixAll,
    ReviewStep(i32),
    ReviewUndo,
    ReviewRedo,
    ReviewDelete(usize),
    ReviewFollow,
    ReviewOnly,
    ReviewFormat(usize),
    ReviewSave,
    /// «Rivedi»: la scheda a destra (0 «Da controllare», 1 «Chi parla»).
    ReviewTab(u8),
    /// «Rivedi»: il nome di chi parla in una frase, che apre il menu per cambiarlo.
    ReviewSpeakerMenu(usize),
    /// «Rivedi»: chi dice la frase (`NEW_VOICE` = una voce nuova).
    ReviewSpeaker(usize, u8),
    /// «Rivedi»: fa sentire un pezzo della voce.
    ReviewVoicePlay(u8),
    /// «Rivedi»: «Unisci a…» di una voce, e l'unione (da, in).
    ReviewMergeMenu(u8),
    ReviewMerge(u8, u8),
    /// «Rivedi»: scrivere o no chi parla nel file salvato.
    ReviewWriteVoices,
    /// «Riassunto AI» nella coda: apre Rivedi sul riassunto (indice in `files`).
    SummaryOpen(usize),
    /// «Fai il riassunto», «Riprova», «Rifai».
    SummaryStart,
    SummaryCancel,
    SummaryCopy,
    /// Spunta una cosa da fare del riassunto.
    SummaryTodo(usize),
    /// «Metti il riassunto in cima al file».
    SummaryOnTop,
    /// «Quante persone parlano?»: 0 Automatico, poi il numero; Trascrivi; Annulla.
    VoicesPick(u8),
    /// «Termini dei referti veterinari»: accende o spegne il glossario della trascrizione.
    VoicesGlossary,
    VoicesGo,
    VoicesCancel,
    /// «Firma digitale»: scegli i file da aprire e verificare, o una cartella.
    FirmaAdd,
    FirmaAddFolder,
    /// Un file della verifica di più file (indice in `firma.items`): lo apre nel visualizzatore.
    FirmaOpen(usize),
    FirmaRemove(usize),
    FirmaClear,
    /// Un file tra gli ultimi aperti.
    FirmaRecent(usize),
    /// Il rapporto unico in PDF dei file verificati, e tutti i documenti estratti.
    FirmaReport,
    FirmaExtract,
    /// Le opzioni della sezione (0 apri con Cedro, 1 anche i PDF, 2 revoca online).
    FirmaSetting(u8),
    /// Riscarica adesso l'elenco europeo dei certificatori.
    FirmaTrust,
    /// Le pagine della sezione: 0 inizio, 1 firma documenti, 2 chiavetta e certificati, 3 opzioni.
    FirmaPage(u8),
    /// «Firma documenti»: il passo (0 file, 1 come firmare, 2 PIN e firma, 3 fatto).
    FirmaStep(u8),
    FirmaSignAdd,
    FirmaSignAddFolder,
    FirmaSignRemove(usize),
    /// Cerca di nuovo chiavette e lettori.
    FirmaScan,
    FirmaDevice(usize),
    /// 0 lo scelgo io, 1 tutto in .p7m, 2 tutto in PDF firmato.
    FirmaFormat(u8),
    /// 0 nello spazio per la firma, 1 dove la metto io, 2 non si vede.
    FirmaPlace(u8),
    /// Il riquadro della firma sulla pagina (si trascina).
    FirmaBox,
    FirmaBoxPage(i32),
    FirmaMore,
    /// 0 accanto all'originale, 1 un'altra cartella (la sceglie).
    FirmaDest(u8),
    /// File già firmati: 0 aggiungo la mia firma, 1 controfirma, 2 busta dentro busta.
    FirmaExisting(u8),
    FirmaGo,
    FirmaDoneFolder,
    FirmaDoneView,
    FirmaInfoClose,
    /// Riquadro PIN/PUK: 0 cambia PIN, 1 sblocca con PUK, 2 cambia PUK.
    FirmaDlg(u8),
    FirmaDlgGo,
    FirmaDlgClose,
    FirmaCertView(usize),
    FirmaCertRevoca(usize),
    FirmaCertSave(usize),
    /// Le levette delle opzioni: 0 ricorda il PIN, 1 firma visibile, 2 avvisami prima che scada.
    FirmaOpt(u8),
    FirmaFormatMenu,
    FirmaImageMenu,
    FirmaCornerMenu,
    FirmaDriver,
    /// Le voci dei menu: (quale menu, quale voce).
    FirmaMenuPick(u8, u8),
    /// Visualizzatore: salva il documento, aprilo con il programma del sistema, stampalo.
    VwSave,
    VwOpenWith,
    VwPrint,
    VwZoom(i32),
    /// Il rapporto di verifica in PDF.
    VwReport,
    /// Mostra o nasconde il pannello delle firme.
    VwPanel,
    /// Apre o chiude una firma nel pannello, e i suoi dettagli tecnici.
    VwSigner(usize),
    VwTech(usize),
    /// «Verifica alla data»: 0 oggi, 1 quando è stato firmato, 2 un altro giorno; e «Verifica» col giorno scritto.
    VwAt(u8),
    VwAtApply,
    /// La pagina del documento (da 0).
    VwPage(usize),
    /// Mostra la versione firmata di un PDF cambiato dopo (la firma), o torna al file com'è.
    VwRevision(usize),
    VwRevisionOff,
    /// Firma staccata: scegli il file originale.
    VwOriginal,
    /// L'editor dei PDF.
    Ed(super::pdfedact::EdAct),
    /// «Converti dati e piastre»: i comandi della finestra dei dati degli strumenti.
    Strum(super::strumenti::StrumAct),
    /// «Analizza citometria».
    Cito(super::labdati::CitoAct),
    /// «Leggi sequenze».
    Seq(super::labdati::SeqAct),
    /// «Converti dati e piastre» con una corsa di elettroforesi.
    Elet(super::labdati::EletAct),
    /// Le annotazioni di QuPath di un vetrino.
    Qp(super::labdati::QpAct),
    /// «Inizio»: svuota la ricerca dei formati.
    LabsCercaVia,
    /// Solo per bloccare i clic sotto un riquadro (per esempio dentro un menu aperto).
    Nothing,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HitKind {
    Button,
    Text,
    Slider,
}

pub struct Hit {
    pub r: R,
    pub act: Act,
    pub kind: HitKind,
}

/// Un elenco aperto sotto una scelta.
pub struct Menu {
    pub anchor: R,
    pub items: Vec<(String, Act)>,
    pub selected: Option<usize>,
    /// Una riga grigia in cima (per esempio «Chi dice questa frase?»).
    pub title: Option<String>,
    /// Il pallino colorato davanti a ogni voce (vuoto: nessuno).
    pub swatches: Vec<Swatch>,
    /// Il menu dei formati: iconcina colorata e suggerimento grigio per ogni voce (vuoto: nessuno).
    pub voci: Vec<Option<super::voci::Voce>>,
    /// Le righe di titolo dei gruppi: prima della voce `usize` («Converti in», «Modifica l'immagine»).
    pub groups: Vec<(usize, &'static str)>,
    /// Con `voci`: solo il suggerimento, senza l'iconcina davanti (i valori di un'opzione).
    pub plain: bool,
}

/// Il pallino davanti a una voce di menu.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Swatch {
    None,
    Color(Rgb),
    /// Un cerchio tratteggiato: una cosa nuova («Voce nuova»).
    New,
}

/// Annulla e ripeti dentro un campo di testo: il campo, i testi di prima (con il cursore) e quelli annullati.
pub struct FieldHist {
    pub field: Field,
    pub undo: Vec<(String, usize)>,
    pub redo: Vec<(String, usize)>,
    /// Quando è cambiato l'ultima volta e se era una lettera sola (le lettere di fila fanno un passo solo).
    pub at: Option<std::time::Instant>,
    pub small: bool,
}

/// Le frecce di Annulla e Ripeti (24×24), le stesse dell'editor dei PDF.
pub const UNDO_ICON: &str = "M9 14L4 9l5-5M4 9h10.5a5.5 5.5 0 0 1 0 11H11";
pub const REDO_ICON: &str = "M15 14l5-5-5-5M20 9H9.5a5.5 5.5 0 0 0 0 11H13";

/// «Annulla» e «Ripeti» come comandi. In italiano le parole di sempre; nelle altre lingue «Undo» e non «Cancel»
/// (che è la traduzione di «Annulla» dei pulsanti delle domande): si traduce un'altra chiave e si lascia com'è.
pub fn undo_words() -> (String, String) {
    if crate::i18n::lang() == crate::i18n::Lang::It {
        ("Annulla".into(), "Ripeti".into())
    } else {
        (crate::i18n::lit(&crate::i18n::tr("Annulla l'ultima cosa fatta")), crate::i18n::lit(&crate::i18n::tr("Ripeti quel che hai annullato")))
    }
}

/// Lo stato della finestra che non è del lavoro: dove sta il mouse, cosa è aperto, quanto si è scorso.
#[derive(Default)]
pub struct UiState {
    pub hover: Option<Act>,
    pub pressed: Option<Act>,
    pub menu: Option<Menu>,
    pub edit: Option<Field>,
    /// Posizione del cursore di scrittura, in caratteri.
    pub caret: usize,
    /// Tutto il testo del campo è selezionato.
    pub sel_all: bool,
    /// Ctrl+Z e Ctrl+Y dentro il campo in cui si scrive: com'era il testo prima (a parole, non a lettere).
    pub field_hist: Option<FieldHist>,
    pub scroll: HashMap<Scroll, f32>,
    pub open: HashSet<Fold>,
    /// Il cursore che si sta trascinando, con il suo riquadro.
    pub drag: Option<(Act, R)>,
    /// Larghezza scelta per il pannello di destra (None = quella di base).
    pub side_w: Option<f32>,
    /// La barra delle pagine a sinistra è ridotta a sole icone.
    pub rail_small: bool,
    /// Cedro 4 Labs: la larghezza scelta trascinando il bordo della barra e quella del pannello di destra.
    pub lab_rail_w: Option<f32>,
    pub lab_side_w: Option<f32>,
    /// Quando è stato premuto per ultimo il bordo del pannello (il doppio clic ripristina la larghezza).
    pub side_click: Option<std::time::Instant>,
    /// Larghezza dell'ultimo fotogramma disegnato, in unità logiche (serve a trascinare il pannello).
    pub frame_w: f32,
    /// Una riga trascinata (unire i PDF): la y dove è partita e quella di adesso.
    pub drag_y: (f32, f32),
    /// Una pagina trascinata («Pagine»): la x dove è partita e quella di adesso (la y è in `drag_y`).
    pub drag_x: (f32, f32),
    /// Dei file passano sopra la finestra.
    pub dropping: bool,
    /// Il passo del Percorso guidato (0 file, 1 operazione, 2 salvataggio).
    pub step: u8,
    /// La scheda della finestrella compatta (0 file, 1 link, 2 trascrivi).
    pub compact_tab: u8,
    /// La finestra è ingrandita (per l'icona del pulsante).
    pub maximized: bool,
    /// Il controllo con il fuoco della tastiera (indice tra quelli raggiungibili col Tab).
    pub focus: Option<usize>,
    pub focus_act: Option<Act>,
    /// Le animazioni in corso (si aggiornano mentre si disegna, vedi `anim`).
    pub anim: std::cell::RefCell<super::anim::Anims>,
    /// Effetti di animazione spenti nel sistema: niente movimenti, si salta subito alla fine.
    pub calm: bool,
    /// La pagina delle Impostazioni (None = mai aperta o chiusa senza modifiche).
    pub imp: Option<Box<super::impostazioni::Imp>>,
    /// La pagina della Guida (None = mai aperta).
    pub guida: Option<Box<super::guida::Guida>>,
    /// Dove sta il mouse adesso (unità logiche).
    pub mouse: (f32, f32),
    /// Altezza dell'ultimo fotogramma disegnato, in unità logiche.
    pub frame_h: f32,
    /// Cedro 4 Labs: la barra delle pagine resta aperta come colonna (altrimenti sole icone che si aprono col mouse).
    pub lab_pin: bool,
    /// Da quando il mouse è sulla barra a icone: dopo un attimo si apre sopra l'immagine.
    pub lab_rail_hover: Option<std::time::Instant>,
    /// Il pannello delle opzioni: x e y dall'angolo in alto a sinistra del centro, larghezza, altezza
    /// (0 = fino in fondo). None = al suo posto di partenza, in alto a destra.
    pub lab_float: Option<(f32, f32, f32, f32)>,
    /// Il pannello agganciato a destra come colonna, ridotto al solo pulsante, nascosto.
    pub lab_dock: bool,
    pub lab_pmin: bool,
    pub lab_phide: bool,
    /// Solo l'immagine: barra, pannello e file in coda nascosti.
    pub lab_solo: bool,
    /// Dove si è preso il pannello (o un suo bordo, o il vetrino): il punto del mouse e com'era allora.
    pub lab_grab: Option<((f32, f32), (f32, f32, f32, f32))>,
    /// L'ultimo clic sulla barra del pannello o sul vetrino, per riconoscere il doppio clic.
    pub lab_click: Option<(Act, std::time::Instant)>,
}

impl UiState {
    pub fn scroll(&self, s: Scroll) -> f32 {
        self.scroll.get(&s).copied().unwrap_or(0.0)
    }

    pub fn is_open(&self, f: Fold) -> bool {
        self.open.contains(&f)
    }
}

/// Un fotogramma: si disegna e intanto si annotano le zone cliccabili.
pub struct Frame<'a> {
    pub p: Painter<'a>,
    pub hits: Vec<Hit>,
    /// Zone da cui si trascina la finestra (la barra del titolo disegnata).
    pub captions: Vec<R>,
    /// Zone che scorrono: riquadro, quale, quanto si può scorrere al massimo.
    pub scrolls: Vec<(R, Scroll, f32)>,
    pub ui: &'a UiState,
    pub pal: &'static Palette,
    pub theme: ThemeId,
    pub simple: bool,
    pub w: f32,
    pub h: f32,
    /// Millisecondi da quando la finestra è aperta (per le animazioni).
    pub ms: u64,
    pub animating: bool,
    /// Si muove qualcosa delle animazioni brevi (`anim`): la finestra va al ritmo dello schermo.
    pub gliding: bool,
    /// Il prossimo fotogramma che serve davvero (in `ms`), quando l'unica cosa che cambia è il cursore che
    /// lampeggia: si ridisegna lì, non al passo delle rotelline.
    pub sveglia: Option<u64>,
    /// Il nome della voce della barra ridotta sotto il mouse, da mostrare sopra a tutto (dove, testo).
    pub tip: Option<(R, String)>,
}

pub const SANS: Weight = Weight::Regular;
pub const SEMI: Weight = Weight::Semibold;
pub const BOLD: Weight = Weight::Bold;

/// Nel menu di una frase, la voce nuova.
pub const NEW_VOICE: u8 = u8::MAX;

impl<'a> Frame<'a> {
    /// Il colore della voce `i` nel tema.
    pub fn voice(&self, i: usize) -> Rgb {
        super::theme::voice(self.theme, i)
    }

    pub fn hit(&mut self, r: R, act: Act) {
        self.hits.push(Hit { r, act, kind: HitKind::Button });
    }

    pub fn hit_kind(&mut self, r: R, act: Act, kind: HitKind) {
        self.hits.push(Hit { r, act, kind });
    }

    pub fn caption(&mut self, r: R) {
        self.captions.push(r);
    }

    pub fn hovered(&self, act: &Act) -> bool {
        self.ui.hover.as_ref() == Some(act)
    }

    fn focused(&self, act: &Act) -> bool {
        self.ui.focus_act.as_ref() == Some(act)
    }

    /// L'anello del fuoco della tastiera attorno a un controllo.
    pub fn focus_ring(&mut self, r: R, radius: f32, act: &Act) {
        if self.focused(act) {
            self.p.rrect_line(r.0 - 3.0, r.1 - 3.0, r.2 + 6.0, r.3 + 6.0, radius + 3.0, self.pal.primary, 2.0, 1.0, None);
        }
    }

    pub fn text(&mut self, s: &str, x: f32, y: f32, w: f32, h: f32, size: f32, weight: Weight, c: Rgb) {
        self.p.text(s, x, y, w, h, size, weight, c, Align::Left);
    }

    pub fn text_c(&mut self, s: &str, r: R, size: f32, weight: Weight, c: Rgb) {
        self.p.text(s, r.0, r.1, r.2, r.3, size, weight, c, Align::Center);
    }

    pub fn text_r(&mut self, s: &str, r: R, size: f32, weight: Weight, c: Rgb) {
        self.p.text(s, r.0, r.1, r.2, r.3, size, weight, c, Align::Right);
    }

    /// Testo a capo; restituisce l'altezza.
    pub fn para(&mut self, s: &str, x: f32, y: f32, w: f32, size: f32, weight: Weight, c: Rgb, lh: f32, max_lines: usize) -> f32 {
        self.p.text_wrap(s, x, y, w, size, weight, c, size * lh, max_lines)
    }

    pub fn measure(&self, s: &str, size: f32, weight: Weight) -> f32 {
        self.p.measure(s, size, weight)
    }

    pub fn icon(&mut self, d: &str, x: f32, y: f32, size: f32, c: Rgb) {
        self.p.icon(d, x, y, size, c);
    }

    /// Il riquadro «sollevato» di tutti i temi: ombra morbida sotto e bordo appena accennato
    /// (nei temi scuri l'ombra è più forte e il bordo resta pieno, se no il riquadro sparisce).
    pub fn card(&mut self, r: R, radius: f32) {
        let pal = self.pal;
        let dark = self.theme.dark();
        self.p.shadow(r.0, r.1, r.2, r.3, radius, 10.0, if dark { 0.28 } else { 0.10 }, 3.0);
        let border = if dark { pal.border } else { mix(pal.border, pal.surface, 0.25) };
        self.p.rrect(r.0, r.1, r.2, r.3, radius, Some(pal.surface), Some((border, 1.0)));
    }

    /// I due colori della sfumatura di un pulsante pieno di colore `c` (più scuri sotto il mouse).
    pub fn glossy(&self, c: Rgb, hot: bool) -> (Rgb, Rgb) {
        if hot {
            (mix(c, (255, 255, 255), 0.04), mix(c, (0, 0, 0), 0.2))
        } else {
            (cima(c, 0.16), mix(c, (0, 0, 0), 0.06))
        }
    }

    /// Il fondo di un pulsante pieno in rilievo: ombra, sfumatura dall'alto e filo chiaro sul bordo.
    pub fn glossy_fill(&mut self, r: R, radius: f32, c: Rgb, hot: bool) {
        self.glossy_fill_t(r, radius, c, hot as u8 as f32, 0.0);
    }

    /// Come `glossy_fill`, con il mouse che arriva (`t`, la sfumatura passa all'altra) e la
    /// pressione (`press`: il pulsante si stringe un poco e l'ombra si accorcia).
    pub fn glossy_fill_t(&mut self, r: R, radius: f32, c: Rgb, t: f32, press: f32) {
        let r = Self::pressed_rect(r, press);
        let spread = (r.3 * 0.14).clamp(4.0, 10.0) * (1.0 + 0.25 * t - 0.6 * press);
        let a = if self.theme.dark() { 0.35 } else { 0.2 };
        self.p.shadow(r.0, r.1, r.2, r.3, radius, spread, a, spread * 0.4);
        let (top, bottom) = self.glossy_t(c, t);
        self.p.rrect_vgrad(r.0, r.1, r.2, r.3, radius, top, bottom);
        self.p.rrect_line(r.0, r.1, r.2, r.3, radius, (255, 255, 255), 1.0, 0.12, None);
    }

    /// Il colore di un'attività (piastrelle, schede, icone): nei temi scuri un po' più chiaro.
    pub fn act_color(&self, a: Activity) -> Rgb {
        self.lift(super::theme::activity_color(a))
    }

    /// Il colore di un tipo di file: nei temi scuri un po' più chiaro.
    pub fn kind_color(&self, k: Kind) -> Rgb {
        self.lift(super::theme::kind_color(k))
    }

    pub(super) fn lift(&self, c: Rgb) -> Rgb {
        if self.theme.dark() {
            mix(c, (255, 255, 255), 0.28)
        } else {
            c
        }
    }

    /// La piastrella colorata con l'icona dentro: piena (icona bianca) quando è scelta,
    /// appena tinta (icona del colore) quando no.
    pub fn tile(&mut self, x: f32, y: f32, s: f32, icon: &str, c: Rgb, on: bool) {
        let pal = self.pal;
        let rad = (s * 0.25).round();
        let isz = (s * 0.61).round();
        let pad = (s - isz) / 2.0;
        if on {
            self.p.shadow(x, y, s, s, rad, 5.0, if self.theme.dark() { 0.3 } else { 0.12 }, 2.0);
            self.p.rrect(x, y, s, s, rad, Some(c), None);
            self.icon(icon, x + pad, y + pad, isz, (255, 255, 255));
        } else {
            self.p.rrect(x, y, s, s, rad, Some(mix(c, pal.surface, if self.theme.dark() { 0.8 } else { 0.86 })), None);
            self.icon(icon, x + pad, y + pad, isz, c);
        }
    }

    pub fn hline(&mut self, x: f32, y: f32, w: f32) {
        self.p.fill(x, y, w, 1.0, self.pal.border);
    }

    pub fn vline(&mut self, x: f32, y: f32, h: f32) {
        self.p.fill(x, y, 1.0, h, self.pal.border);
    }

    /// La larghezza di un pulsante con icona che contiene il testo (anche tradotto), non meno di `min`.
    pub fn btn_w(&self, label: &str, size: f32, min: f32) -> f32 {
        (self.measure(label, size, SEMI) + (size * 1.35).round() + 14.0 + 36.0).ceil().max(min)
    }

    /// Il pulsante principale: pieno del colore del tema, con un'icona a sinistra del testo.
    pub fn primary(&mut self, r: R, label: &str, icon: Option<&str>, size: f32, act: Act, enabled: bool) {
        let pal = self.pal;
        let t = self.hover_t(&act, enabled);
        let press = self.press_t(&act, enabled);
        let ip = self.icon_t(&act, enabled);
        if enabled {
            self.glossy_fill_t(r, 8.0, pal.primary, t, press);
        } else {
            self.p.rrect(r.0, r.1, r.2, r.3, 8.0, Some(mix(pal.primary, pal.surface, if pulito() { 0.86 } else { 0.55 })), None);
        }
        // Spento nel tema pulito: la tinta leggera con la scritta che si legge, non bianco su sbiadito.
        let ink = if pulito() && !enabled { mix(pal.primary, pal.surface, 0.24) } else { pal.on_primary };
        let size = self.p.fit_size(label, size, SEMI, r.2 - 24.0 - if icon.is_some() { (size * 1.35).round() + 14.0 } else { 0.0 });
        let isz = (size * 1.35).round();
        let tw = self.measure(label, size, SEMI);
        let total = tw + if icon.is_some() { isz + 14.0 } else { 0.0 };
        let mut x = r.0 + (r.2 - total) / 2.0;
        if let Some(d) = icon {
            self.icon_live(d, x, r.1 + (r.3 - isz) / 2.0, isz, ink, ip);
            x += isz + 14.0;
        }
        self.p.text(label, x, r.1, tw + 2.0, r.3, size, SEMI, ink, Align::Left);
        self.focus_ring(r, 8.0, &act);
        if enabled {
            self.hit(r, act);
        }
    }

    /// Pulsante secondario: fondo della superficie, bordo, testo normale.
    pub fn button(&mut self, r: R, label: &str, icon: Option<&str>, size: f32, act: Act) {
        let pal = self.pal;
        let t = self.hover_t(&act, true);
        let press = self.press_t(&act, true);
        let ip = self.icon_t(&act, true);
        let rb = Self::pressed_rect(r, press);
        self.p.rrect(rb.0, rb.1, rb.2, rb.3, 8.0, Some(mix(pal.surface, pal.alt, t)), Some((pal.border, 1.0)));
        let size = self.p.fit_size(label, size, SANS, r.2 - 24.0 - if icon.is_some() { (size * 1.3).round() + 10.0 } else { 0.0 });
        let isz = (size * 1.3).round();
        let tw = self.measure(label, size, SANS);
        let total = tw + if icon.is_some() { isz + 10.0 } else { 0.0 };
        let mut x = r.0 + (r.2 - total) / 2.0;
        if let Some(d) = icon {
            self.icon_live(d, x, r.1 + (r.3 - isz) / 2.0, isz, pal.text, ip);
            x += isz + 10.0;
        }
        self.p.text(label, x, r.1, tw + 2.0, r.3, size, SANS, pal.text, Align::Left);
        self.focus_ring(r, 8.0, &act);
        self.hit(r, act);
    }

    /// Un comando senza riquadro: icona e testo (barra degli strumenti).
    pub fn tool(&mut self, x: f32, y: f32, h: f32, label: &str, icon: &str, size: f32, act: Act, enabled: bool) -> f32 {
        let pal = self.pal;
        let tw = self.measure(label, size, SANS);
        let w = 24.0 + 12.0 + tw + 12.0;
        let r = (x - 6.0, y, w, h);
        let t = self.hover_t(&act, enabled);
        let press = self.press_t(&act, enabled);
        let ip = self.icon_t(&act, enabled);
        self.hover_fill(Self::pressed_rect(r, press), 6.0, pal.alt, t);
        let c = if enabled { pal.text } else { pal.muted };
        self.icon_live(icon, x, y + (h - 24.0) / 2.0, 24.0, c, ip);
        self.p.text(label, x + 36.0, y, tw + 2.0, h, size, SANS, c, Align::Left);
        if enabled {
            self.hit(r, act);
        }
        w
    }

    /// Una scelta chiusa (si apre in un elenco al clic).
    pub fn select(&mut self, r: R, label: &str, icon: Option<&str>, size: f32, act: Act) {
        self.select_tinted(r, label, icon, None, size, act);
    }

    /// Come `select`; con `tint` l'icona sta in una piastrella di quel colore (l'attività scelta).
    pub fn select_tinted(&mut self, r: R, label: &str, icon: Option<&str>, tint: Option<Rgb>, size: f32, act: Act) {
        self.select_inner(r, label, icon, tint, None, size, act);
    }

    /// La scelta del formato: davanti al nome l'iconcina colorata della voce, come nel menu.
    pub fn select_voce(&mut self, r: R, label: &str, voce: super::voci::Voce, size: f32, act: Act) {
        self.select_inner(r, label, None, None, Some(voce), size, act);
    }

    #[allow(clippy::too_many_arguments)]
    fn select_inner(&mut self, r: R, label: &str, icon: Option<&str>, tint: Option<Rgb>, voce: Option<super::voci::Voce>, size: f32, act: Act) {
        let pal = self.pal;
        let open = self.ui.menu.as_ref().is_some_and(|m| m.anchor == r);
        let t = self.hover_t(&act, true).max(open as u8 as f32);
        let turn = self.tween(&act, super::anim::Slot::Open, open as u8 as f32, 160, super::anim::ease_out);
        self.p.rrect(r.0, r.1, r.2, r.3, 6.0, Some(pal.surface), Some((mix(pal.border, pal.primary, t), 1.0)));
        let pad = if r.3 > 56.0 { 26.0 } else { 16.0 };
        let mut x = r.0 + pad;
        if let Some(v) = voce {
            let ts = (r.3 - 16.0).min((size * 1.6).round()).max(20.0);
            self.voce_tile(x - 4.0, r.1 + (r.3 - ts) / 2.0, ts, &v);
            x += ts + 8.0;
        } else if let Some(d) = icon {
            let isz = (size * 1.2).round();
            if let Some(c) = tint {
                let ts = (r.3 - 12.0).min(isz + 12.0);
                self.tile(x - 6.0, r.1 + (r.3 - ts) / 2.0, ts, d, c, true);
                x += ts + 4.0;
            } else {
                self.icon(d, x, r.1 + (r.3 - isz) / 2.0, isz, pal.text);
                x += isz + 22.0;
            }
        }
        let chev = (size * 1.05).round();
        self.p.text(label, x, r.1, r.0 + r.2 - pad - chev - 8.0 - x, r.3, size, SANS, pal.text, Align::Left);
        self.p.icon_turned(ic::CHEVRON_DOWN, r.0 + r.2 - pad - chev, r.1 + (r.3 - chev) / 2.0, chev, pal.text, 180.0 * turn);
        self.focus_ring(r, 6.0, &act);
        self.hit(r, act);
    }

    /// La levetta acceso/spento (52×28 come nelle tavole, oppure della misura data).
    pub fn switch(&mut self, x: f32, y: f32, w: f32, h: f32, on: bool, act: Act, on_color: Option<Rgb>) {
        let pal = self.pal;
        let r = (x, y, w, h);
        let knob = h - 8.0;
        if on {
            self.p.rrect(x, y, w, h, h / 2.0, Some(on_color.unwrap_or(pal.primary)), None);
            let kc = if on_color.is_some() { (255, 255, 255) } else { pal.on_primary };
            self.p.circle(x + w - 4.0 - knob / 2.0, y + h / 2.0, knob / 2.0, Some(kc), None);
        } else {
            self.p.rrect(x, y, w, h, h / 2.0, None, Some((pal.muted, 2.0)));
            self.p.circle(x + 4.0 + knob / 2.0, y + h / 2.0, knob / 2.0 - 1.0, Some(pal.muted), None);
        }
        self.focus_ring(r, h / 2.0, &act);
        self.hit(r, act);
    }

    /// La casella da spuntare.
    pub fn checkbox(&mut self, x: f32, y: f32, s: f32, on: bool, act: Option<Act>) {
        let pal = self.pal;
        if on {
            self.p.rrect(x, y, s, s, 4.0, Some(pal.primary), None);
            let mut pb = tiny_skia::PathBuilder::new();
            pb.move_to(x + s * 0.24, y + s * 0.52);
            pb.line_to(x + s * 0.43, y + s * 0.70);
            pb.line_to(x + s * 0.78, y + s * 0.32);
            if let Some(path) = pb.finish() {
                self.p.stroke_path(&path, pal.on_primary, (s * 0.12).max(2.0));
            }
        } else {
            self.p.rrect(x, y, s, s, 4.0, None, Some((pal.muted, 2.0)));
        }
        if let Some(a) = act {
            self.hit((x - 8.0, y - 8.0, s + 16.0, s + 16.0), a);
        }
    }

    /// Il pallino di una scelta esclusiva.
    pub fn radio(&mut self, cx: f32, cy: f32, r: f32, on: bool, grey: Rgb) {
        let pal = self.pal;
        self.p.circle(cx, cy, r, None, Some((if on { pal.primary } else { grey }, 2.0)));
        if on {
            self.p.circle(cx, cy, r * 0.5, Some(pal.primary), None);
        }
    }

    /// Il cursore orizzontale: `frac` 0..1. Si trascina (vedi `HitKind::Slider`).
    pub fn slider(&mut self, r: R, frac: f32, act: Act) {
        let pal = self.pal;
        let cy = r.1 + r.3 / 2.0;
        let frac = frac.clamp(0.0, 1.0);
        self.p.rrect(r.0, cy - 2.5, r.2, 5.0, 2.5, Some(pal.border), None);
        self.p.rrect(r.0, cy - 2.5, r.2 * frac, 5.0, 2.5, Some(pal.primary), None);
        let kx = r.0 + r.2 * frac;
        self.p.circle(kx, cy, 14.0, Some(pal.surface), None);
        self.p.circle(kx, cy, 10.0, Some(pal.primary), None);
        self.focus_ring(r, 4.0, &act);
        self.hit_kind((r.0 - 10.0, r.1 - 6.0, r.2 + 20.0, r.3 + 12.0), act, HitKind::Slider);
    }

    /// Il riquadro con un numero (accanto al cursore della qualità).
    pub fn numbox(&mut self, r: R, text: &str, size: f32) {
        let pal = self.pal;
        self.p.rrect(r.0, r.1, r.2, r.3, 6.0, Some(pal.surface), Some((pal.border, 1.0)));
        self.text_c(text, r, size, SANS, pal.text);
    }

    /// Un campo in cui si scrive. `masked` per le password.
    pub fn field(&mut self, r: R, field: Field, text: &str, placeholder: &str, size: f32, masked: bool) {
        let pal = self.pal;
        let editing = self.ui.edit == Some(field);
        self.p.rrect(r.0, r.1, r.2, r.3, 6.0, Some(pal.surface), Some((if editing { pal.primary } else { pal.border }, if editing { 2.0 } else { 1.0 })));
        let shown: String = if masked { "•".repeat(text.chars().count()) } else { text.to_string() };
        let pad = 14.0;
        self.p.push_clip(r.0 + 2.0, r.1, r.2 - 4.0, r.3);
        if editing && self.ui.sel_all && !shown.is_empty() {
            let tw = self.measure(&shown, size, SANS).min(r.2 - 2.0 * pad);
            self.p.rrect_a(r.0 + pad - 2.0, r.1 + r.3 * 0.2, tw + 4.0, r.3 * 0.6, 3.0, pal.primary, 0.35);
        }
        // Se il testo è più lungo del campo, si vede la parte dove si scrive.
        let caret_text: String = shown.chars().take(self.ui.caret.min(shown.chars().count())).collect();
        let caret_x = self.measure(&caret_text, size, SANS);
        let room = r.2 - 2.0 * pad;
        let shift = if editing && caret_x > room { caret_x - room } else { 0.0 };
        if shown.is_empty() && !editing {
            self.p.text(placeholder, r.0 + pad, r.1, room, r.3, size, SANS, pal.muted, Align::Left);
        } else {
            let (asc, desc) = self.p.fonts().extents(super::gfx::text_size(size) * self.p.scale, SANS);
            let base = r.1 + (r.3 - (asc + desc) / self.p.scale) / 2.0 + asc / self.p.scale;
            self.p.text_at(&shown, r.0 + pad - shift, base, size, SANS, pal.text);
            if editing && self.lampeggio() {
                // The rectangle fast path in tiny-skia asserts on a fractional, narrow caret.
                // A rectangular path keeps its geometry and works with subpixel font advances.
                self.p.rrect_a(r.0 + pad - shift + caret_x, r.1 + r.3 * 0.22, 1.5, r.3 * 0.56, 0.0, pal.text, 1.0);
            }
        }
        self.p.pop_clip();
        self.hit_kind(r, Act::Edit(field), HitKind::Text);
    }

    /// Il cursore di un campo: acceso o spento in questo fotogramma (cambia ogni 530 ms). Chiede il prossimo
    /// fotogramma solo per quando cambia: con il cursore in un campo e la finestra ferma, prima si ridisegnava
    /// tutta una dozzina di volte al secondo.
    pub fn lampeggio(&mut self) -> bool {
        let prossimo = (self.ms / 530 + 1) * 530;
        self.sveglia = Some(self.sveglia.map_or(prossimo, |s| s.min(prossimo)));
        (self.ms / 530).is_multiple_of(2)
    }

    /// La rotellina di «in corso».
    pub fn spinner(&mut self, cx: f32, cy: f32, r: f32, c: Rgb) {
        self.p.circle(cx, cy, r, None, Some((mix(c, self.pal.surface, 0.72), r * 0.3)));
        let a0 = (self.ms % 1000) as f32 / 1000.0 * std::f32::consts::TAU;
        let mut pb = tiny_skia::PathBuilder::new();
        let rr = r - r * 0.15;
        let steps = 12;
        for i in 0..=steps {
            let a = a0 + i as f32 / steps as f32 * std::f32::consts::FRAC_PI_2 * 1.3;
            let (px, py) = (cx + rr * a.cos(), cy + rr * a.sin());
            if i == 0 {
                pb.move_to(px, py);
            } else {
                pb.line_to(px, py);
            }
        }
        if let Some(p) = pb.finish() {
            self.p.stroke_path(&p, c, r * 0.3);
        }
        self.animating = true;
    }

    /// Il pallino pieno con la spunta (completato).
    pub fn ok_dot(&mut self, cx: f32, cy: f32, r: f32, c: Rgb, tick: Rgb) {
        self.p.circle(cx, cy, r, Some(c), None);
        let mut pb = tiny_skia::PathBuilder::new();
        pb.move_to(cx - r * 0.47, cy + r * 0.03);
        pb.line_to(cx - r * 0.15, cy + r * 0.35);
        pb.line_to(cx + r * 0.47, cy - r * 0.3);
        if let Some(p) = pb.finish() {
            self.p.stroke_path(&p, tick, r * 0.2);
        }
    }

    /// L'icona dello stato di un file: spunta, rotellina, orologio, errore.
    pub fn state_icon(&mut self, state: FileState, cx: f32, cy: f32, r: f32) {
        let pal = self.pal;
        match state {
            FileState::Done => self.ok_dot(cx, cy, r, pal.ok, if self.theme.dark() { (6, 37, 20) } else { (255, 255, 255) }),
            FileState::Running => self.spinner(cx, cy, r * 0.8, pal.primary),
            FileState::Waiting => self.icon(ic::CLOCK, cx - r, cy - r, r * 2.0, pal.muted),
            FileState::Skipped => self.icon(ic::COPY, cx - r, cy - r, r * 2.0, pal.muted),
            FileState::Failed => self.icon(ic::WARNING, cx - r, cy - r, r * 2.0, pal.bad),
        }
    }

    /// La barra di un file in lavoro, dentro la sua riga: sotto il nome e lo stato, larga quanto il testo.
    pub fn row_bar(&mut self, file: &crate::ui::model::FileItem, x: f32, y: f32, w: f32, h: f32) {
        let (FileState::Running, Some(p)) = (file.state, file.percent) else { return };
        let pal = self.pal;
        let r = h / 2.0;
        self.p.rrect(x, y, w, h, r, Some(pal.border), None);
        self.p.rrect(x, y, (w * p.clamp(0.0, 1.0)).max(h), h, r, Some(pal.primary), None);
    }

    /// La parola dello stato.
    pub fn state_word(state: FileState) -> &'static str {
        match state {
            FileState::Waiting => "In attesa",
            FileState::Running => "In corso",
            FileState::Done => "Completato",
            FileState::Skipped => "Saltato",
            FileState::Failed => "Errore",
        }
    }

    pub fn state_color(&self, state: FileState) -> Rgb {
        match state {
            FileState::Done => self.pal.ok,
            FileState::Running => self.pal.primary,
            FileState::Failed => self.pal.bad,
            _ => self.pal.muted,
        }
    }

    /// La miniatura di un file: l'immagine vera se è pronta, altrimenti l'icona del tipo.
    pub fn thumb(&mut self, app: &App, index: usize, r: R, radius: f32) {
        let pal = self.pal;
        let Some(f) = app.files.get(index) else { return };
        match app.media_of(&f.path).and_then(|m| m.thumb.as_ref()) {
            Some(img) => {
                let img = img.clone();
                self.p.image(&img, r.0, r.1, r.2, r.3, radius, if f.kind == Kind::Pdf { Fit::Contain } else { Fit::Cover });
                if f.kind == Kind::Pdf {
                    self.p.rrect_line(r.0, r.1, r.2, r.3, radius, pal.border, 1.0, 1.0, None);
                }
            }
            None => {
                self.p.rrect(r.0, r.1, r.2, r.3, radius, Some(pal.alt), None);
                let s = r.3.min(r.2) * 0.6;
                if crate::ufficio::is_foglio(&crate::engine::extension(&f.path)) {
                    // I fogli di calcolo stanno fra i testi, ma si riconoscono dalla loro icona verde.
                    self.excel_icon(r.0 + (r.2 - s) / 2.0, r.1 + (r.3 - s) / 2.0, s);
                } else {
                    self.kind_icon(f.kind, r.0 + (r.2 - s) / 2.0, r.1 + (r.3 - s) / 2.0, s);
                }
            }
        }
    }

    /// L'icona disegnata di un tipo di file (PDF rosso, Word blu, immagine verde, testo).
    pub fn kind_icon(&mut self, kind: Kind, x: f32, y: f32, s: f32) {
        match kind {
            Kind::Pdf => self.pdf_icon(x + s * 0.08, y, s),
            Kind::Doc => self.word_icon(x, y, s),
            Kind::Image => self.image_icon(x, y, s),
            Kind::Text => self.text_icon(x, y, s),
            Kind::Audio => self.icon(ic::AUDIO, x, y, s, self.pal.primary),
            Kind::Video => self.icon(ic::VIDEO, x, y, s, self.pal.primary),
            Kind::Other | Kind::Archive | Kind::Citometria | Kind::Sequenza => self.icon(ic::FILE, x, y, s, self.pal.muted),
        }
    }

    /// Il foglio del PDF con il bordo rosso (40×48 alla misura 48).
    pub fn pdf_icon(&mut self, x: f32, y: f32, h: f32) {
        let k = h / 48.0;
        let red = (0xD9, 0x3A, 0x2E);
        let d = "M4 2h22l10 10v32a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2z";
        if let Some(path) = super::svgpath::parse(d) {
            let tf = tiny_skia::Transform::from_row(k, 0.0, 0.0, k, x, y);
            if let Some(p) = path.clone().transform(tf) {
                self.p.fill_path(&p, (255, 255, 255), 1.0, false);
                self.p.stroke_path(&p, red, 2.4 * k);
            }
        }
        for d in ["M26 2v10h10", "M11 36c4-3 7-9 8-15 0-3-2-3-2 0 0 4 4 10 10 12 2 1 3-1 1-2-5-1-12 1-16 4-2 2-1 3 1 1"] {
            if let Some(path) = super::svgpath::parse(d).and_then(|p| p.transform(tiny_skia::Transform::from_row(k, 0.0, 0.0, k, x, y))) {
                self.p.stroke_path(&path, red, 2.2 * k);
            }
        }
    }

    pub fn word_icon(&mut self, x: f32, y: f32, s: f32) {
        let k = s / 80.0;
        let r = |p: &mut Painter, rx: f32, ry: f32, w: f32, h: f32, rad: f32, c: Rgb| p.rrect(x + rx * k, y + ry * k, w * k, h * k, rad * k, Some(c), None);
        r(&mut self.p, 22.0, 8.0, 52.0, 64.0, 6.0, (0x2B, 0x7C, 0xD3));
        r(&mut self.p, 22.0, 8.0, 52.0, 16.0, 6.0, (0x41, 0xA5, 0xEE));
        self.p.fill(x + 22.0 * k, y + 18.0 * k, 52.0 * k, 6.0 * k, (0x41, 0xA5, 0xEE));
        self.p.fill(x + 22.0 * k, y + 40.0 * k, 52.0 * k, 16.0 * k, (0x18, 0x5A, 0xBD));
        r(&mut self.p, 22.0, 56.0, 52.0, 16.0, 6.0, (0x10, 0x3F, 0x91));
        self.p.fill(x + 22.0 * k, y + 56.0 * k, 52.0 * k, 6.0 * k, (0x10, 0x3F, 0x91));
        r(&mut self.p, 6.0, 22.0, 40.0, 40.0, 5.0, (0x18, 0x5A, 0xBD));
        self.p.text("W", x + 6.0 * k, y + 22.0 * k, 40.0 * k, 40.0 * k, 28.0 * k, BOLD, (255, 255, 255), Align::Center);
    }

    /// Il foglio di calcolo: come l'icona di Word, in verde e con la X.
    pub fn excel_icon(&mut self, x: f32, y: f32, s: f32) {
        let k = s / 80.0;
        let r = |p: &mut Painter, rx: f32, ry: f32, w: f32, h: f32, rad: f32, c: Rgb| p.rrect(x + rx * k, y + ry * k, w * k, h * k, rad * k, Some(c), None);
        r(&mut self.p, 22.0, 8.0, 52.0, 64.0, 6.0, (0x21, 0xA3, 0x66));
        for (i, c) in [(0x33, 0xC4, 0x81), (0x21, 0xA3, 0x66), (0x18, 0x7A, 0x4A), (0x10, 0x5E, 0x38)].into_iter().enumerate() {
            self.p.fill(x + 48.0 * k, y + (8.0 + i as f32 * 16.0) * k, 26.0 * k, 15.0 * k, c);
        }
        r(&mut self.p, 6.0, 22.0, 40.0, 40.0, 5.0, (0x10, 0x7C, 0x41));
        self.p.text("X", x + 6.0 * k, y + 22.0 * k, 40.0 * k, 40.0 * k, 28.0 * k, BOLD, (255, 255, 255), Align::Center);
    }

    pub fn image_icon(&mut self, x: f32, y: f32, s: f32) {
        let k = s / 80.0;
        self.p.rrect(x + 4.0 * k, y + 6.0 * k, 72.0 * k, 68.0 * k, 6.0 * k, Some((0xD6, 0xF0, 0xE8)), None);
        self.p.circle(x + 56.0 * k, y + 26.0 * k, 7.0 * k, Some((0xF5, 0xA6, 0x23)), None);
        self.p.poly(&[(x + 8.0 * k, y + 66.0 * k), (x + 28.0 * k, y + 38.0 * k), (x + 42.0 * k, y + 56.0 * k), (x + 52.0 * k, y + 44.0 * k), (x + 72.0 * k, y + 66.0 * k)], (0x2E, 0x8B, 0x6A), 1.0);
    }

    pub fn text_icon(&mut self, x: f32, y: f32, s: f32) {
        let k = s / 80.0;
        if let Some(p) = super::svgpath::parse("M14 6h40l14 14v52a2 2 0 0 1-2 2H14a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2z").and_then(|p| p.transform(tiny_skia::Transform::from_row(k, 0.0, 0.0, k, x, y))) {
            self.p.fill_path(&p, (0xE8, 0xEE, 0xF6), 1.0, false);
        }
        for (i, (len, c)) in [(36.0, (0x2B, 0x7C, 0xD3)), (36.0, (0x41, 0xA5, 0xEE)), (36.0, (0x2B, 0x7C, 0xD3)), (22.0, (0x41, 0xA5, 0xEE))].iter().enumerate() {
            let yy = y + (30.0 + i as f32 * 10.0) * k;
            self.p.rrect(x + 20.0 * k, yy - 2.5 * k, (*len + 4.0) * k, 5.0 * k, 2.5 * k, Some(*c), None);
        }
    }

    /// I tre pulsanti della finestra (riduci, ingrandisci, chiudi) disegnati a destra della barra.
    pub fn window_controls(&mut self, right: f32, top: f32, h: f32, c: Rgb, hover_bg: Rgb) {
        let w = 46.0;
        let items = [(Act::Minimize, 0), (Act::Maximize, 1), (Act::Close, 2)];
        for (i, (act, kind)) in items.into_iter().enumerate() {
            let x = right - (3 - i) as f32 * w;
            let r = (x, top, w, h);
            if self.hovered(&act) {
                if kind == 2 {
                    self.p.fill(r.0, r.1, r.2, r.3, (0xC4, 0x2B, 0x1C));
                } else {
                    self.p.fill_a(r.0, r.1, r.2, r.3, hover_bg, 1.0);
                }
            }
            let col = if kind == 2 && self.hovered(&act) { (255, 255, 255) } else { c };
            let (cx, cy) = (x + w / 2.0, top + h / 2.0);
            match kind {
                0 => self.p.fill(cx - 7.0, cy, 14.0, 1.2, col),
                1 => {
                    if self.ui.maximized {
                        self.p.rrect_line(cx - 7.0, cy - 4.0, 11.0, 11.0, 1.5, col, 1.2, 1.0, None);
                        self.p.fill(cx - 4.0, cy - 7.0, 11.0, 1.2, col);
                        self.p.fill(cx + 6.0, cy - 7.0, 1.2, 11.0, col);
                    } else {
                        self.p.rrect_line(cx - 6.5, cy - 6.5, 13.0, 13.0, 1.5, col, 1.2, 1.0, None);
                    }
                }
                _ => {
                    self.p.line(cx - 6.5, cy - 6.5, cx + 6.5, cy + 6.5, col, 1.3);
                    self.p.line(cx + 6.5, cy - 6.5, cx - 6.5, cy + 6.5, col, 1.3);
                }
            }
            self.hit(r, act);
        }
    }

    /// Il simbolo Spicchio con la scritta «Cedro» accanto (la scritta prende il colore del tema).
    pub fn brand(&mut self, x: f32, y: f32, sym: f32, word_size: f32, gap: f32, word: Option<Rgb>) {
        let mut x = x;
        if self.theme == ThemeId::Bondeno {
            // Il tema del Comune: davanti al logo, lo stemma.
            let side = (sym * 1.5).round();
            self.p.stemma(crate::edizione::Stemma::Solo, x, y + sym / 2.0 - side / 2.0, side);
            x += side + gap;
        }
        self.p.symbol(x, y, sym);
        if word_size > 0.0 {
            let c = word.unwrap_or(self.pal.text);
            self.p.text("Cedro", x + sym + gap, y, 200.0, sym, word_size, SEMI, c, Align::Left);
            if self.theme.is_labs() {
                // Cedro 4 Labs: «4 LABS» in un'etichetta magenta, accanto alla scritta.
                let w0 = self.measure("Cedro", word_size, SEMI);
                let bs = (word_size * 0.6).round().max(9.0);
                let bw = self.measure("4 LABS", bs, SEMI) + 14.0;
                let bh = bs + 9.0;
                let (bx, by) = (x + sym + gap + w0 + 10.0, y + sym / 2.0 - bh / 2.0);
                self.p.rrect(bx, by, bw, bh, 5.0, Some(super::theme::LABS_BADGE), None);
                self.p.text("4 LABS", bx + 7.0, by, bw, bh, bs, SEMI, (255, 255, 255), Align::Left);
            }
        }
    }

    /// Le barre di scorrimento sottili, solo quando c'è da scorrere.
    pub fn scrollbar(&mut self, r: R, which: Scroll, content: f32) {
        let max = (content - r.3).max(0.0);
        self.scrolls.push((r, which, max));
        if max <= 0.0 {
            return;
        }
        let off = self.ui.scroll(which).clamp(0.0, max);
        let bar_h = (r.3 * r.3 / content).max(30.0);
        let y = r.1 + (r.3 - bar_h) * off / max;
        self.p.rrect_a(r.0 + r.2 - 6.0, y, 4.0, bar_h, 2.0, self.pal.muted, 0.5);
    }

    /// Il menu aperto, sopra a tutto.
    pub fn menu_overlay(&mut self) {
        let Some(menu) = self.ui.menu.as_ref() else { return };
        let pal = self.pal;
        let row = 40.0f32.max(menu.anchor.3.min(48.0));
        let size = if menu.anchor.3 > 56.0 { 20.0f32 } else { 16.0 };
        let hint_size = (size * 0.8).round();
        let rich = menu.voci.iter().any(|v| v.is_some());
        let plain = menu.plain;
        let tile = (row * 0.65).round();
        let group_h = 30.0;
        let mut w = menu.anchor.2;
        for (i, (label, _)) in menu.items.iter().enumerate() {
            let mut lw = self.measure(label, size, SANS) + 48.0;
            if let Some(Some(v)) = menu.voci.get(i) {
                if !plain {
                    lw += tile + 12.0;
                }
                if !v.hint.is_empty() {
                    lw += self.measure(v.hint, hint_size, SANS) + 28.0;
                }
            }
            w = w.max(lw);
        }
        for (_, g) in &menu.groups {
            w = w.max(self.measure(g, 13.0, SEMI) + 64.0);
        }
        let dots = menu.swatches.iter().any(|s| *s != Swatch::None);
        if dots {
            w += 26.0;
        }
        let head = if menu.title.is_some() { 34.0 } else { 0.0 };
        if let Some(t) = &menu.title {
            w = w.max(self.measure(t, 14.0, SANS) + 32.0);
        }
        w = w.min(self.w - 16.0);
        let groups = menu.groups.clone();
        let h = row * menu.items.len() as f32 + group_h * groups.len() as f32 + 8.0 + head;
        let below = menu.anchor.1 + menu.anchor.3 + 4.0;
        let y = if below + h > self.h - 8.0 && menu.anchor.1 - h - 4.0 > 8.0 { menu.anchor.1 - h - 4.0 } else { below.min(self.h - h - 8.0).max(8.0) };
        let x = menu.anchor.0.min(self.w - w - 8.0).max(8.0);
        self.p.shadow(x, y, w, h, 8.0, 10.0, 0.22, 4.0);
        self.p.rrect(x, y, w, h, 8.0, Some(pal.surface), Some((pal.border, 1.0)));
        let items: Vec<(String, Act)> = menu.items.iter().map(|(l, a)| (l.clone(), a.clone())).collect();
        let swatches = menu.swatches.clone();
        let voci = menu.voci.clone();
        let title = menu.title.clone();
        let selected = menu.selected;
        // Il menu copre quello che c'è sotto: i clic lì dentro non vanno ai controlli dietro.
        self.hits.push(Hit { r: (x, y, w, h), act: Act::Nothing, kind: HitKind::Button });
        if let Some(t) = title {
            self.p.text(&t, x + 16.0, y + 4.0, w - 24.0, head, 14.0, SANS, pal.muted, Align::Left);
        }
        let mut ry = y + 4.0 + head;
        for (i, (label, act)) in items.into_iter().enumerate() {
            if let Some((_, g)) = groups.iter().find(|(at, _)| *at == i) {
                // Il titolo del gruppo, in piccolo, con la riga che arriva fino al bordo.
                let g = crate::i18n::lit(&crate::i18n::tr(g).to_uppercase());
                let tw = self.measure(&g, 12.5, SEMI);
                self.p.text(&g, x + 16.0, ry + 6.0, w - 32.0, group_h - 6.0, 12.5, SEMI, pal.muted, Align::Left);
                let lx = x + 16.0 + tw + 14.0;
                if lx < x + w - 12.0 {
                    self.p.rrect(lx, ry + 6.0 + (group_h - 6.0) / 2.0, x + w - 12.0 - lx, 1.0, 0.0, Some(pal.border), None);
                }
                ry += group_h;
            }
            let r = (x + 4.0, ry, w - 8.0, row);
            ry += row;
            let hot = self.ui.hover == Some(Act::MenuPick(i));
            if hot || selected == Some(i) {
                self.p.rrect(r.0, r.1, r.2, r.3, 6.0, Some(if hot { pal.alt } else { mix(pal.alt, pal.surface, 0.4) }), None);
            }
            if selected == Some(i) {
                self.p.rrect(r.0 + 2.0, r.1 + 10.0, 3.0, r.3 - 20.0, 1.5, Some(pal.primary), None);
            }
            let mut tx = r.0 + 16.0;
            if dots {
                let (cx, cy) = (tx + 6.0, r.1 + r.3 / 2.0);
                match swatches.get(i).copied().unwrap_or(Swatch::None) {
                    Swatch::Color(c) => self.p.circle(cx, cy, 6.0, Some(c), None),
                    Swatch::New => self.p.rrect_line(cx - 6.0, cy - 6.0, 12.0, 12.0, 6.0, pal.muted, 1.5, 1.0, Some((3.0, 2.0))),
                    Swatch::None => {}
                }
                tx += 26.0;
            }
            let mut right = r.0 + r.2 - 12.0;
            if rich {
                if let Some(Some(v)) = voci.get(i) {
                    if !plain {
                        self.voce_tile(tx - 4.0, r.1 + (r.3 - tile) / 2.0, tile, v);
                    }
                    if !v.hint.is_empty() {
                        let hw = self.measure(v.hint, hint_size, SANS);
                        self.p.text(v.hint, right - hw, r.1, hw + 2.0, r.3, hint_size, SANS, pal.muted, Align::Left);
                        right -= hw + 22.0;
                    }
                }
                if !plain {
                    tx += tile + 8.0;
                }
            }
            self.p.text(&label, tx, r.1, (right - tx).max(10.0), r.3, size, SANS, pal.text, Align::Left);
            let _ = act;
            self.hits.push(Hit { r, act: Act::MenuPick(i), kind: HitKind::Button });
        }
    }

    /// L'iconcina di una voce del menu formati: piastrella appena tinta, icona del colore della voce.
    pub fn voce_tile(&mut self, x: f32, y: f32, s: f32, v: &super::voci::Voce) {
        let c = self.lift(v.color);
        let pal = self.pal;
        let rad = (s * 0.27).round();
        self.p.rrect(x, y, s, s, rad, Some(mix(c, pal.surface, if self.theme.dark() { 0.8 } else { 0.86 })), None);
        let isz = (s * 0.62).round();
        let pad = (s - isz) / 2.0;
        if !v.glyph.fill.is_empty() {
            self.p.icon_fill(v.glyph.fill, x + pad, y + pad, isz, c);
        }
        self.p.icon(v.glyph.stroke, x + pad, y + pad, isz, c);
    }
}
