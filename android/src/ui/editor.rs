//! «Modifica» della scheda PDF sul telefono: lo stesso editor del computer (stato, motore, pagine disegnate dal
//! thread di fondo, annulla, salvataggio) con i comandi rifatti per il dito, come nell'anteprima approvata:
//! in alto il nome del file, Annulla, Rifai e «Salva»; al centro la pagina (si sposta e si ingrandisce con due
//! dita); sotto il foglio chiaro con le schede, gli strumenti e le loro proprietà.
//!
//! La zona delle pagine la disegna il codice del computer (`views::editor_pages`) in un suo riquadro: così il
//! testo che si scrive dentro la pagina, le maniglie, la selezione e l'organizzatore delle pagine sono quelli
//! veri. Il file salvato esce in una cartella di Cedro e passa a Documenti/Cedro come gli altri lavori.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU32;
use std::sync::Arc;
use std::time::{Instant, SystemTime};

use cedro::ui::core::{Act, Field, Frame as DFrame, HitKind, Scroll};
use cedro::ui::gfx::{Align, Fit, Fonts, GlyphCache, Image, Painter, Weight};
use cedro::ui::pdfedact::{EdAct, EdField, Phase};
use cedro::ui::pdfeditor::{EdTab, Tool};
use cedro::ui::screen::{Key, Platform, Screen, Surface};
use cedro::ui::theme::{mix, page_colors};

use super::pdf::{Campo, Tasto};
use super::{adesso, App, Azione, Effetto, Forma, Lavoro, Sorgente, Stato, R};

#[allow(dead_code)]
mod props;


const TOP: f32 = 56.0;
const TABS_H: f32 = 46.0;
const TOOL_H: f32 = 66.0;
const HINT: f32 = 34.0;

/// I tocchi dell'editor.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EdAz {
    /// Un comando del motore (indice negli atti di questo fotogramma).
    Atto(u16),
    /// Una zona che si trascina col dito: la pagina, il testo che si scrive, una pagina dell'organizzatore, un cursore.
    Trascina(u16),
    Indietro,
    /// Apre il foglio «Salva il PDF».
    Salva,
    ChiudiFoglio,
    /// «Commenti nel file»: l'elenco.
    Commenti,
    /// La crocetta dell'avviso.
    Avviso,
    /// «Se esiste già» nel foglio Salva: cambia scelta.
    Esiste,
    /// Dopo il salvataggio: 1 apri, 2 condividi il file salvato.
    Salvato(u8),
    /// «Fine»: chiude la scrittura nella pagina (con la tastiera aperta).
    Fine,
    Niente,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Foglio {
    Nessuno,
    Salva,
    Commenti,
}

/// Il dito sullo schermo dell'editor.
#[derive(Clone, Copy, Debug)]
enum Gesto {
    /// Sulla pagina: lo strumento lavora col dito (`attivo`), oppure si decide al primo movimento.
    Pagina { i: u16, x0: f32, y0: f32, t0: Instant, attivo: bool },
    /// La pagina scorre col dito.
    Scorri { x0: f32, y0: f32, s0: f32, sx0: f32 },
    /// Un cursore delle proprietà.
    Cursore { i: u16 },
    /// Il foglio delle proprietà (o un foglio dal basso) che scorre.
    Foglio { y0: f32, s0: f32, mosso: bool },
    /// La fila delle schede che scorre di lato.
    Schede { x0: f32, s0: f32, mosso: bool },
    /// Due dita: ingrandisce e sposta.
    Pizzico { d0: f32, k0: f32, cx: f32, cy: f32, s0: f32, sx0: f32 },
}

/// Il telefono per il codice del computer: il selettore di file risponde dopo (con i file già scelti).
struct Plat {
    files: Vec<PathBuf>,
    copia: Option<String>,
}

impl Platform for Plat {
    fn pick_files(&mut self) -> Vec<PathBuf> {
        std::mem::take(&mut self.files)
    }
    fn pick_folder(&mut self, _title: &str) -> Option<PathBuf> {
        None
    }
    fn open_path(&mut self, _path: &Path) {}
    fn copy_text(&mut self, text: &str) {
        self.copia = Some(text.to_string());
    }
    fn paste_text(&mut self) -> Option<String> {
        None
    }
    fn open_guide(&mut self) {}
    fn open_settings(&mut self) {}
    fn minimize(&mut self) {}
    fn toggle_maximize(&mut self) {}
    fn close(&mut self) {}
    fn open_full(&mut self) {}
}

pub struct Editor {
    /// Lo schermo del computer, senza finestra: tiene l'editor, il motore e il thread delle pagine.
    pub s: Screen,
    cache: GlyphCache,
    /// I comandi di questo fotogramma e il loro riquadro (nella zona delle pagine o sullo schermo).
    pub(super) atti: Vec<(EdAct, R)>,
    /// La zona delle pagine sullo schermo.
    zona: R,
    gesto: Option<Gesto>,
    foglio: Foglio,
    props_scorri: f32,
    props_max: f32,
    foglio_scorri: f32,
    foglio_max: f32,
    schede_scorri: f32,
    schede_max: f32,
    /// Il comando che aspetta i file dal selettore (Immagine, Unisci, Inserisci).
    attesa: Option<EdAct>,
    /// Dove esce il file salvato (poi passa a Documenti/Cedro).
    out: PathBuf,
    visti: HashMap<PathBuf, SystemTime>,
    /// L'ultimo lavoro di salvataggio (per Apri e Condividi).
    pub lavoro: Option<u32>,
    animando: bool,
    nato: Instant,
    /// L'avviso mostrato e da quando (si chiude da solo).
    avviso: Option<(String, Instant)>,
    /// Il testo in scrittura già portato in vista.
    in_vista: bool,
    /// Le zone che scorrono (foglio proprietà, foglio dal basso, schede) di questo fotogramma.
    zone: [R; 3],
    /// L'altezza del contenuto delle proprietà all'ultimo disegno.
    ultimo_contenuto: f32,
}

impl Editor {
    fn ed(&self) -> Option<&cedro::ui::pdfeditor::PdfEd> {
        self.s.app.ed.as_deref()
    }

    fn atto(&mut self, a: EdAct, r: R) -> u16 {
        self.atti.push((a, r));
        (self.atti.len() - 1) as u16
    }

    /// I file nuovi nella cartella d'uscita (scritti da un salvataggio, un'estrazione, una divisione).
    fn nuovi(&mut self) -> Vec<PathBuf> {
        let mut v = Vec::new();
        for e in std::fs::read_dir(&self.out).into_iter().flatten().flatten() {
            let p = e.path();
            if !p.is_file() || p.extension().is_none_or(|x| !x.eq_ignore_ascii_case("pdf")) {
                continue;
            }
            let t = e.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
            if self.visti.get(&p) != Some(&t) {
                self.visti.insert(p.clone(), t);
                v.push(p);
            }
        }
        v.sort();
        v
    }
}

/// Gli strumenti di una scheda in una fila (sul telefono «Sposta» sta con commenti e forme).
fn strumenti(tab: EdTab) -> Vec<Tool> {
    let mut v: Vec<Tool> = tab.groups().iter().flat_map(|g| g.1.iter().copied()).collect();
    if matches!(tab, EdTab::Comments | EdTab::Shapes) {
        v.push(Tool::Select);
    }
    v
}

fn nome_strumento(t: Tool) -> &'static str {
    match t {
        Tool::Select => "Sposta",
        Tool::SelectText => "Seleziona",
        Tool::NewText => "Testo",
        Tool::NewCheck => "Casella",
        Tool::PgMerge => "Unisci",
        Tool::PgCrop => "Margini",
        Tool::OcrRun => "Riconosci",
        Tool::OcrFix => "Correggi",
        Tool::Area => "Area",
        Tool::SelectImage => "Sposta immagine",
        _ => t.label(),
    }
}

/// Il suggerimento sopra la pagina per lo strumento in mano.
fn suggerimento(t: Tool) -> &'static str {
    match t {
        Tool::Select => "Tocca una cosa aggiunta per sceglierla, trascinala per spostarla.",
        Tool::EditText => "Tocca un paragrafo e scrivi: il testo cambia dentro il file.",
        Tool::AddText => "Tocca la pagina dove scrivere il testo nuovo.",
        Tool::Find => "Scrivi sotto cosa cercare in tutto il file.",
        Tool::SelectText => "Trascina il dito sulle parole da scegliere.",
        Tool::Fonts => "I caratteri del file sono qui sotto.",
        Tool::Highlight => "Trascina il dito sulle parole da evidenziare.",
        Tool::Underline => "Trascina il dito sulle parole da sottolineare.",
        Tool::Strike => "Trascina il dito sulle parole da barrare.",
        Tool::Note => "Tocca la pagina dove mettere la nota.",
        Tool::Pen => "Disegna col dito. Due dita spostano la pagina.",
        Tool::Stamp => "Tocca la pagina dove mettere il timbro.",
        Tool::Image => "Tocca la pagina dove mettere l'immagine.",
        Tool::SelectImage => "Tocca un'immagine del PDF: trascinala per spostarla, tira un angolo per ridimensionarla.",
        Tool::Rect | Tool::Ellipse => "Trascina per disegnare la forma.",
        Tool::Line => "Trascina per disegnare la linea.",
        Tool::Arrow => "Trascina per disegnare la freccia.",
        Tool::Fill => "Tocca un campo del modulo per compilarlo.",
        Tool::NewText | Tool::NewCheck | Tool::NewRadio | Tool::NewList | Tool::NewSign => "Trascina sulla pagina per mettere il campo.",
        Tool::PgCrop => "Il riquadro tratteggiato è quello che resta.",
        Tool::OcrRun => "Riconosce il testo delle pagine scansionate.",
        Tool::OcrFix => "Le parole incerte sono sottolineate: toccane una.",
        Tool::Deskew => "Raddrizza le scansioni storte.",
        Tool::Area => "Trascina un rettangolo: quello che c'è sotto sparisce.",
        Tool::SearchRedact => "Scegli sotto cosa cercare e oscurare.",
        Tool::Hidden => "Quello che il file porta con sé e non si vede.",
        _ => "",
    }
}

/// Gli strumenti che lavorano trascinando il dito sulla pagina (gli altri lavorano con un tocco: il dito che si
/// muove sposta la pagina).
fn trascina(t: Tool) -> bool {
    matches!(
        t,
        Tool::Select | Tool::Highlight | Tool::Underline | Tool::Strike | Tool::SelectText | Tool::Pen | Tool::Rect | Tool::Ellipse | Tool::Line | Tool::Arrow | Tool::AddText | Tool::Area | Tool::Stamp | Tool::Image | Tool::SelectImage | Tool::NewText | Tool::NewCheck | Tool::NewRadio | Tool::NewList | Tool::NewSign
    )
}

impl App {
    /// Apre l'editor sul PDF `path`.
    pub(super) fn apri_editor(&mut self, path: &Path) -> Effetto {
        let mut s = Screen::new(Surface::Main, self.sveglia.clone());
        s.theme = self.tema;
        let out = cedro::config_dir().join("editor-uscite").join(format!("{}", adesso()));
        let _ = std::fs::create_dir_all(&out);
        s.app.dest = Some(out.clone());
        // Qui il nome non si scontra mai: «se esiste già» lo decide la consegna in Documenti/Cedro.
        s.app.values.exists = cedro::Exists::Number;
        s.app.ed_open(path);
        if let Some(ed) = s.app.ed.as_mut() {
            // Sul telefono tutti i comandi sono visibili (font, allineamento, maiuscole…).
            ed.complete = true;
            ed.dito = true;
        }
        self.campo = None;
        self.editor = Some(Box::new(Editor {
            s,
            cache: GlyphCache::new(),
            atti: Vec::new(),
            zona: (0.0, 0.0, 1.0, 1.0),
            gesto: None,
            foglio: Foglio::Nessuno,
            props_scorri: 0.0,
            props_max: 0.0,
            foglio_scorri: 0.0,
            foglio_max: 0.0,
            schede_scorri: 0.0,
            schede_max: 0.0,
            attesa: None,
            out,
            visti: HashMap::new(),
            lavoro: None,
            animando: true,
            nato: Instant::now(),
            avviso: None,
            in_vista: false,
            zone: [(0.0, 0.0, 0.0, 0.0); 3],
            ultimo_contenuto: 0.0,
        }));
        Effetto::Ridisegna
    }

    /// Per le fotografie (`examples/vista_editor.rs`): apre l'editor su `path`.
    pub fn vista_editor(&mut self, path: &Path) {
        let _ = self.apri_editor(path);
    }

    /// Per le fotografie: un comando dell'editor come se fosse toccato.
    pub fn vista_editor_atto(&mut self, a: EdAct) {
        let _ = self.esegui(a);
    }

    /// Per le fotografie: apre il foglio «Salva il PDF».
    pub fn vista_editor_salva(&mut self) {
        let _ = self.azione_editor(EdAz::Salva);
    }

    pub fn editor_aperto(&self) -> bool {
        self.editor.is_some()
    }

    pub(super) fn editor_anima(&self) -> bool {
        self.editor.as_ref().is_some_and(|e| e.animando || e.s.app.ed.as_ref().is_some_and(|ed| ed.saving || ed.finding || ed.pr.exporting || ed.pr.ocr_busy.is_some()))
    }

    /// A ogni giro del ciclo: i messaggi del thread delle pagine, i file salvati da consegnare, la chiusura.
    pub fn editor_poll(&mut self) -> Vec<Effetto> {
        let mut out = Vec::new();
        let Some(e) = self.editor.as_mut() else { return out };
        if e.s.pump() {
            out.push(Effetto::Ridisegna);
        }
        // L'avviso si chiude da solo dopo un po'.
        let testo = e.s.app.notice.as_ref().map(|n| n.text.clone());
        match (&testo, &e.avviso) {
            (Some(t), Some((v, at))) if t == v => {
                if at.elapsed().as_secs() >= 6 {
                    e.s.app.notice = None;
                    e.avviso = None;
                    out.push(Effetto::Ridisegna);
                }
            }
            (Some(t), _) => e.avviso = Some((t.clone(), Instant::now())),
            (None, _) => e.avviso = None,
        }
        let ed_busy = e.s.app.ed.as_ref().is_some_and(|ed| ed.saving || ed.pr.exporting);
        if !ed_busy {
            let files = e.nuovi();
            if !files.is_empty() {
                let id = self.prossimo;
                self.prossimo += 1;
                let origine = e.s.app.ed.as_ref().map(|ed| ed.name.clone()).unwrap_or_else(|| files[0].file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
                let etichetta = if files.len() > 1 { format!("{} PDF", files.len()) } else { "PDF modificato".to_string() };
                e.lavoro = Some(id);
                self.lavori.insert(0, Lavoro { id, origine, etichetta, conv: true, inizio: Instant::now(), quando: adesso(), stato: Stato::InCorso, prog: Arc::new(AtomicU32::new(u32::MAX)), sorgente: None, controlli: None });
                out.push(Effetto::Pubblica { id, files });
            }
        }
        let e = self.editor.as_mut().expect("aperto");
        if e.s.app.ed.is_none() && !ed_busy {
            // Chiuso (Indietro senza modifiche, o dopo «Salva e chiudi» / «Chiudi senza salvare»).
            self.editor = None;
            self.campo = None;
            out.push(Effetto::Ridisegna);
        } else {
            self.sincronizza_campo();
        }
        out
    }

    /// I file scelti nel selettore per il comando che li aspettava.
    pub fn editor_scelti(&mut self, files: Vec<PathBuf>) -> Effetto {
        let Some(e) = self.editor.as_mut() else { return Effetto::Niente };
        let Some(a) = e.attesa.take() else { return Effetto::Niente };
        let mut plat = Plat { files, copia: None };
        e.s.ed_act(a, &mut plat);
        Effetto::Ridisegna
    }

    /// Il campo in cui scrive la tastiera segue quello dell'editor (anche quando lo apre o lo chiude lui).
    fn sincronizza_campo(&mut self) {
        let Some(e) = self.editor.as_ref() else { return };
        let voluto = match e.s.ui.edit {
            Some(Field::Ed(f)) => Some(Campo::Editor(f)),
            _ => None,
        };
        if voluto != self.campo {
            if voluto.is_some() {
                self.mostra_tastiera = true;
            }
            self.campo = voluto;
        }
    }

    /// Un comando dell'editor del computer, con il telefono al posto della finestra.
    fn esegui(&mut self, a: EdAct) -> Effetto {
        let Some(e) = self.editor.as_mut() else { return Effetto::Niente };
        // I comandi che scelgono file: prima il selettore di Android, poi il comando con i file scelti.
        let scegli = match &a {
            EdAct::PickImage | EdAct::ReplaceImage => Some(Sorgente::EdImmagini),
            EdAct::MergePick => Some(Sorgente::EdPdf),
            EdAct::InsertGo => match e.ed().map(|ed| ed.pr.ins_what) {
                Some(1) => Some(Sorgente::EdPdf),
                Some(2) => Some(Sorgente::EdImmagini),
                _ => None,
            },
            _ => None,
        };
        if let Some(src) = scegli {
            e.attesa = Some(a);
            return Effetto::Scegli(src);
        }
        let mut plat = Plat { files: Vec::new(), copia: None };
        let immagine = a == EdAct::Tool(Tool::Image);
        e.s.ed_act(a, &mut plat);
        if immagine && e.ed().is_some_and(|ed| ed.image.is_none()) {
            e.attesa = Some(EdAct::PickImage);
            return Effetto::Scegli(Sorgente::EdImmagini);
        }
        self.sincronizza_campo();
        match plat.copia {
            Some(t) => Effetto::Copia(t),
            None => Effetto::Ridisegna,
        }
    }

    pub(super) fn azione_editor(&mut self, az: EdAz) -> Effetto {
        let Some(e) = self.editor.as_mut() else { return Effetto::Niente };
        match az {
            EdAz::Atto(i) => {
                let Some((a, _)) = e.atti.get(i as usize).cloned() else { return Effetto::Niente };
                // Una voce di un elenco a tendina chiude l'elenco.
                e.s.ui.menu = None;
                let salva = a == EdAct::Save;
                let tutto = a == EdAct::UndoAll;
                let r = self.esegui(a);
                if tutto {
                    // Il foglio Salva si chiude: si vede il PDF com'era, con l'avviso che la freccia lo rimette
                    // (sul telefono non c'è Ctrl+Z: l'avviso del computer si dice con la freccia).
                    if let Some(e) = self.editor.as_mut() {
                        e.foglio = Foglio::Nessuno;
                        if let Some(n) = e.s.app.notice.as_mut() {
                            if let Some(t) = n.text.strip_suffix(" Ctrl+Z le rimette.") {
                                n.text = format!("{t} La freccia Annulla le rimette.");
                            } else if let Some(t) = n.text.strip_suffix(" Ctrl+Z la rimette.") {
                                n.text = format!("{t} La freccia Annulla la rimette.");
                            }
                        }
                    }
                }
                if salva {
                    if let Some(e) = self.editor.as_mut() {
                        e.foglio = Foglio::Salva;
                    }
                }
                return r;
            }
            EdAz::Trascina(_) => {}
            EdAz::Indietro => return self.indietro_editor_forzato(),
            EdAz::Salva => {
                e.s.ui.edit = None;
                e.s.ed_sync();
                e.foglio = Foglio::Salva;
                e.foglio_scorri = 0.0;
            }
            EdAz::ChiudiFoglio => {
                e.foglio = Foglio::Nessuno;
                e.s.ui.menu = None;
                if let Some(ed) = e.s.app.ed.as_mut() {
                    if ed.leave.is_some() {
                        ed.leave = None;
                    }
                }
            }
            EdAz::Commenti => {
                e.foglio = Foglio::Commenti;
                e.foglio_scorri = 0.0;
            }
            EdAz::Avviso => e.s.app.notice = None,
            EdAz::Esiste => {
                self.esiste = match self.esiste {
                    cedro::Exists::Number => cedro::Exists::Replace,
                    cedro::Exists::Replace => cedro::Exists::Skip,
                    _ => cedro::Exists::Number,
                };
                return Effetto::SalvaImpostazioni;
            }
            EdAz::Salvato(k) => {
                if let Some(id) = e.lavoro {
                    return if k == 2 { self.attiva(Azione::CondividiUscita(id, 0)) } else { self.attiva(Azione::ApriUscita(id, 0)) };
                }
            }
            EdAz::Fine => {
                e.s.ui.edit = None;
                e.s.ed_sync();
                self.campo = None;
            }
            EdAz::Niente => {}
        }
        self.sincronizza_campo();
        Effetto::Ridisegna
    }

    /// Indietro (freccia in alto o tasto del telefono): chiude il foglio, la tastiera, poi l'editor (chiedendo se
    /// ci sono modifiche non salvate).
    pub(super) fn indietro_editor(&mut self) -> bool {
        let Some(e) = self.editor.as_mut() else { return false };
        if e.s.ui.menu.take().is_some() {
            return true;
        }
        if e.foglio != Foglio::Nessuno {
            e.foglio = Foglio::Nessuno;
            return true;
        }
        if e.s.app.ed.as_ref().is_some_and(|ed| ed.leave.is_some()) {
            if let Some(ed) = e.s.app.ed.as_mut() {
                ed.leave = None;
            }
            return true;
        }
        if e.s.ui.edit.is_some() {
            e.s.ui.edit = None;
            e.s.ed_sync();
            self.campo = None;
            return true;
        }
        self.indietro_editor_forzato();
        true
    }

    fn indietro_editor_forzato(&mut self) -> Effetto {
        let Some(e) = self.editor.as_mut() else { return Effetto::Niente };
        e.s.ui.edit = None;
        e.s.ed_sync();
        self.campo = None;
        let r = self.esegui(EdAct::Leave(None));
        if self.editor.as_ref().is_some_and(|e| e.s.app.ed.is_none()) && !self.editor.as_ref().is_some_and(|e| e.lavoro.is_some()) {
            // Nessuna modifica: si chiude subito.
            self.editor = None;
        }
        r
    }

    /// La tastiera su un campo dell'editor.
    pub(super) fn tasto_editor(&mut self, t: Tasto) -> Effetto {
        let Some(e) = self.editor.as_mut() else { return Effetto::Niente };
        let mut plat = Plat { files: Vec::new(), copia: None };
        match t {
            Tasto::Car(c) => e.s.text_input(&c.to_string()),
            Tasto::Canc => {
                e.s.key(Key::Backspace, &mut plat);
            }
            Tasto::Invio => {
                e.s.key(Key::Enter, &mut plat);
            }
        }
        self.sincronizza_campo();
        Effetto::Ridisegna
    }

    /// Il campo toccato: l'editor sa dove scrive la tastiera.
    pub(super) fn campo_editor(&mut self, f: EdField) {
        let Some(e) = self.editor.as_mut() else { return };
        let n = e.s.app.ed.as_ref().map(|ed| ed.field_text(f).chars().count()).unwrap_or(0);
        e.s.ui.edit = Some(Field::Ed(f));
        e.s.ui.caret = n;
        e.s.ui.sel_all = false;
        e.s.ed_sync();
    }

    /// Toccare un comando qualunque chiude la scrittura in corso (come il clic altrove sul computer).
    pub(super) fn lascia_campo_editor(&mut self) {
        if let Some(e) = self.editor.as_mut() {
            if e.s.ui.edit.is_some() {
                e.s.ui.edit = None;
                e.s.ed_sync();
            }
        }
    }

    // ---- Il dito ----

    pub(super) fn editor_giu(&mut self, x: f32, y: f32) -> Effetto {
        self.premuto = self.trova(x, y);
        let premuto = self.premuto;
        let Some(e) = self.editor.as_mut() else { return Effetto::Niente };
        if matches!(e.gesto, Some(Gesto::Pizzico { .. })) {
            return Effetto::Niente;
        }
        e.gesto = None;
        match premuto {
            Some(Azione::Ed(EdAz::Trascina(i))) => {
                let Some((a, r)) = e.atti.get(i as usize).cloned() else { return Effetto::Ridisegna };
                let (lx, ly) = (x - e.zona.0, y - e.zona.1);
                match a {
                    EdAct::Page(_) => {
                        let tool = e.ed().map(|ed| ed.tool).unwrap_or(Tool::Select);
                        let mut attivo = false;
                        if trascina(tool) {
                            e.s.ed_pointer(a.clone(), r, lx, ly, Phase::Down);
                            attivo = e.ed().is_some_and(|ed| ed.drag.is_some() || ed.text.is_some());
                        }
                        e.gesto = Some(Gesto::Pagina { i, x0: x, y0: y, t0: Instant::now(), attivo });
                    }
                    EdAct::TextBox => {
                        e.s.ed_pointer(a, r, lx, ly, Phase::Down);
                        e.gesto = None;
                    }
                    EdAct::OrgCard(_) => e.gesto = Some(Gesto::Pagina { i, x0: x, y0: y, t0: Instant::now(), attivo: false }),
                    EdAct::HBar => {
                        e.s.ed_drag(&a, r, lx, ly, Phase::Down);
                        e.gesto = Some(Gesto::Pagina { i, x0: x, y0: y, t0: Instant::now(), attivo: true });
                    }
                    _ => {
                        // Un cursore delle proprietà: il valore segue il dito da subito.
                        e.s.ed_drag(&a, r, x, y, Phase::Down);
                        e.gesto = Some(Gesto::Cursore { i });
                    }
                }
                self.premuto = None;
                self.sincronizza_campo();
            }
            _ => {
                let [props, foglio, schede] = e.zone;
                let dentro = |r: R| x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3;
                if e.foglio != Foglio::Nessuno && dentro(foglio) {
                    e.gesto = Some(Gesto::Foglio { y0: y, s0: e.foglio_scorri, mosso: false });
                } else if dentro(schede) {
                    e.gesto = Some(Gesto::Schede { x0: x, s0: e.schede_scorri, mosso: false });
                } else if dentro(props) {
                    e.gesto = Some(Gesto::Foglio { y0: y, s0: e.props_scorri, mosso: false });
                } else if dentro(e.zona) && premuto.is_none() {
                    let s0 = e.s.ui.scroll(Scroll::EdPage);
                    let sx0 = e.s.ui.scroll(Scroll::EdPageX);
                    e.gesto = Some(Gesto::Scorri { x0: x, y0: y, s0, sx0 });
                }
            }
        }
        Effetto::Ridisegna
    }

    pub(super) fn editor_muovi(&mut self, x: f32, y: f32) -> Effetto {
        let Some(e) = self.editor.as_mut() else { return Effetto::Niente };
        let Some(g) = e.gesto else { return Effetto::Niente };
        match g {
            Gesto::Pagina { i, x0, y0, t0, attivo } => {
                let Some((a, r)) = e.atti.get(i as usize).cloned() else { return Effetto::Niente };
                let (lx, ly) = (x - e.zona.0, y - e.zona.1);
                if attivo {
                    match a {
                        EdAct::HBar => e.s.ed_drag(&a, r, lx, ly, Phase::Move),
                        _ => e.s.ed_pointer(a, r, lx, ly, Phase::Move),
                    }
                    self.premuto = None;
                    return Effetto::Ridisegna;
                }
                if (x - x0).hypot(y - y0) > 10.0 {
                    self.premuto = None;
                    if matches!(a, EdAct::OrgCard(_)) && t0.elapsed().as_millis() >= 350 {
                        // Tenuta ferma e poi trascinata: la pagina si sposta nell'ordine.
                        e.s.ed_pointer(a.clone(), r, x0 - e.zona.0, y0 - e.zona.1, Phase::Down);
                        e.s.ed_pointer(a, r, lx, ly, Phase::Move);
                        e.gesto = Some(Gesto::Pagina { i, x0, y0, t0, attivo: true });
                    } else {
                        let s0 = e.s.ui.scroll(Scroll::EdPage);
                        let sx0 = e.s.ui.scroll(Scroll::EdPageX);
                        e.gesto = Some(Gesto::Scorri { x0, y0, s0, sx0 });
                        return self.editor_muovi(x, y);
                    }
                }
                Effetto::Ridisegna
            }
            Gesto::Scorri { x0, y0, s0, sx0 } => {
                self.premuto = None;
                let (max_y, max_x) = e.ed().map(|ed| {
                    let l = ed.lay.borrow();
                    ((l.content_h - l.canvas.3).max(0.0), l.max_x)
                }).unwrap_or((0.0, 0.0));
                let org = e.ed().is_some_and(|ed| ed.tool.organizer());
                let max_y = if org { f32::MAX } else { max_y };
                e.s.ui.scroll.insert(Scroll::EdPage, (s0 - (y - y0)).clamp(0.0, max_y));
                e.s.ui.scroll.insert(Scroll::EdPageX, (sx0 - (x - x0)).clamp(0.0, max_x));
                if let Some(ed) = e.s.app.ed.as_ref() {
                    ed.pick.set(None);
                }
                Effetto::Ridisegna
            }
            Gesto::Cursore { i } => {
                if let Some((a, r)) = e.atti.get(i as usize).cloned() {
                    e.s.ed_drag(&a, r, x, y, Phase::Move);
                }
                Effetto::Ridisegna
            }
            Gesto::Foglio { y0, s0, mosso } => {
                if mosso || (y - y0).abs() > 10.0 {
                    self.premuto = None;
                    if e.foglio != Foglio::Nessuno {
                        e.foglio_scorri = (s0 - (y - y0)).clamp(0.0, e.foglio_max);
                    } else {
                        e.props_scorri = (s0 - (y - y0)).clamp(0.0, e.props_max);
                    }
                    e.gesto = Some(Gesto::Foglio { y0, s0, mosso: true });
                    return Effetto::Ridisegna;
                }
                Effetto::Niente
            }
            Gesto::Schede { x0, s0, mosso } => {
                if mosso || (x - x0).abs() > 10.0 {
                    self.premuto = None;
                    e.schede_scorri = (s0 - (x - x0)).clamp(0.0, e.schede_max);
                    e.gesto = Some(Gesto::Schede { x0, s0, mosso: true });
                    return Effetto::Ridisegna;
                }
                Effetto::Niente
            }
            Gesto::Pizzico { .. } => Effetto::Niente,
        }
    }

    pub(super) fn editor_su(&mut self, x: f32, y: f32) -> Effetto {
        let giu = self.premuto.take();
        let Some(e) = self.editor.as_mut() else { return Effetto::Niente };
        let g = e.gesto.take();
        match g {
            Some(Gesto::Pagina { i, x0, y0, attivo, .. }) => {
                let Some((a, r)) = e.atti.get(i as usize).cloned() else { return Effetto::Ridisegna };
                if attivo {
                    let (lx, ly) = (x - e.zona.0, y - e.zona.1);
                    match a {
                        EdAct::HBar => e.s.ed_drag(&a, r, lx, ly, Phase::Up),
                        _ => e.s.ed_pointer(a, r, lx, ly, Phase::Up),
                    }
                } else {
                    // Un tocco: giù e su nello stesso punto (come un clic).
                    let (lx, ly) = (x0 - e.zona.0, y0 - e.zona.1);
                    e.s.ed_pointer(a.clone(), r, lx, ly, Phase::Down);
                    e.s.ed_pointer(a, r, lx, ly, Phase::Up);
                }
                // Il testo appena aperto va in vista (la tastiera prende metà schermo).
                e.in_vista = false;
                self.sincronizza_campo();
                return Effetto::Ridisegna;
            }
            Some(Gesto::Cursore { .. }) | Some(Gesto::Scorri { .. }) | Some(Gesto::Pizzico { .. }) => return Effetto::Ridisegna,
            Some(Gesto::Foglio { mosso: true, .. }) | Some(Gesto::Schede { mosso: true, .. }) => return Effetto::Ridisegna,
            _ => {}
        }
        let su = self.trova(x, y);
        match (giu, su) {
            (Some(a), Some(b)) if a == b => self.attiva(a),
            _ => Effetto::Ridisegna,
        }
    }

    pub(super) fn editor_annulla(&mut self) {
        if let Some(e) = self.editor.as_mut() {
            if let Some(Gesto::Pagina { attivo: true, .. }) = e.gesto {
                if let Some(ed) = e.s.app.ed.as_mut() {
                    ed.drag = None;
                    ed.pr.org = None;
                }
            }
            e.gesto = None;
        }
        self.premuto = None;
    }

    /// Due dita sullo schermo: ingrandiscono e spostano la pagina (anche a metà di un gesto di un dito, che si
    /// lascia senza effetto).
    pub fn editor_pizzico(&mut self, a: (f32, f32), b: (f32, f32), fine: bool) -> Effetto {
        let (ml, mt) = (self.margini.0, self.margini.1);
        let (a, b) = ((a.0 - ml, a.1 - mt), (b.0 - ml, b.1 - mt));
        let Some(e) = self.editor.as_mut() else { return Effetto::Niente };
        if fine {
            if matches!(e.gesto, Some(Gesto::Pizzico { .. })) {
                e.gesto = None;
            }
            return Effetto::Ridisegna;
        }
        let d = (a.0 - b.0).hypot(a.1 - b.1).max(1.0);
        let (cx, cy) = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        match e.gesto {
            Some(Gesto::Pizzico { d0, k0, cx: c0x, cy: c0y, s0, sx0 }) => {
                let Some(ed) = e.s.app.ed.as_mut() else { return Effetto::Niente };
                if ed.tool.organizer() {
                    let dy = cy - c0y;
                    e.s.ui.scroll.insert(Scroll::EdPage, (s0 - dy).max(0.0));
                    return Effetto::Ridisegna;
                }
                let k = (k0 * d / d0).clamp(0.25, 6.0);
                ed.zoom = k;
                let f = k / k0.max(0.01);
                let (zx, zy) = (e.zona.0, e.zona.1);
                // Il punto sotto le dita resta sotto le dita.
                let ny = (s0 + (c0y - zy)) * f - (cy - zy);
                let nx = (sx0 + (c0x - zx)) * f - (cx - zx);
                e.s.ui.scroll.insert(Scroll::EdPage, ny.max(0.0));
                e.s.ui.scroll.insert(Scroll::EdPageX, nx.max(0.0));
                ed.pick.set(None);
            }
            _ => {
                // Il gesto di un dito appena cominciato si lascia: niente tratto di penna né riquadro.
                if let Some(ed) = e.s.app.ed.as_mut() {
                    ed.drag = None;
                    ed.pr.org = None;
                }
                let k0 = e.ed().map(|ed| ed.lay.borrow().k).unwrap_or(1.0).max(0.05);
                let s0 = e.s.ui.scroll(Scroll::EdPage);
                let sx0 = e.s.ui.scroll(Scroll::EdPageX);
                e.gesto = Some(Gesto::Pizzico { d0: d, k0, cx, cy, s0, sx0 });
                self.premuto = None;
            }
        }
        Effetto::Ridisegna
    }

    // ---- Disegno ----

    pub(super) fn pagina_editor(&mut self, p: &mut Painter, w: f32, h: f32) {
        let tema = self.tema;
        let premuto = self.premuto;
        let esiste = self.esiste;
        let pubblicato = self.editor.as_ref().and_then(|e| e.lavoro).and_then(|id| self.lavori.iter().find(|l| l.id == id)).map(|l| l.stato.clone());
        let tastiera = self.campo.is_some();
        let mut colpi: Vec<(Forma, Azione)> = Vec::new();
        let Some(e) = self.editor.as_mut() else { return };
        e.atti.clear();
        e.animando = false;
        e.zone = [(0.0, 0.0, 0.0, 0.0); 3];
        let tint = tema.tint();
        let (red, red_hi) = page_colors(cedro::ui::model::Lab::Pdf);
        let frame = (0x14, 0x0E, 0x1C);
        p.fill(0.0, 0.0, w, h, frame);
        let ms = e.nato.elapsed().as_millis() as u64;

        let Some(ed) = e.s.app.ed.as_ref() else {
            p.text("Chiudo…", 0.0, h / 2.0 - 20.0, w, 40.0, 15.0, Weight::Semibold, tint.muted, Align::Center);
            self.colpi.extend(colpi);
            return;
        };
        // Pagina avanti/indietro, risultati della ricerca: `goto` lascia dove scorrere.
        if let Some(to) = ed.scroll_to.take() {
            e.s.ui.scroll.insert(Scroll::EdPage, to);
        }
        // Il testo appena aperto va portato in vista, sopra la tastiera.
        let scrivendo = ed.text.as_ref().map(|t| (t.page, t.rect.y)).or_else(|| ed.field.as_ref().map(|f| (f.page, f.rect.y)));
        match scrivendo {
            Some((pg, y)) if !e.in_vista && tastiera => {
                ed.goto(pg, y);
                if let Some(to) = ed.scroll_to.take() {
                    e.s.ui.scroll.insert(Scroll::EdPage, to);
                }
                e.in_vista = true;
            }
            None => e.in_vista = false,
            _ => {}
        }

        // ---- La barra in alto: indietro, nome e stato, Annulla, Rifai, Salva.
        let (pages, changes) = ed.status_parts();
        let can_undo = !ed.undo.is_empty();
        let can_redo = !ed.redo.is_empty();
        let saving = ed.saving;
        let name = ed.name.clone();
        let tab = ed.tab;
        let tool = ed.tool;
        let banner_pc = ed.text.is_some() || ed.field.is_some() || ed.applied.is_some();
        let back = (2.0, 4.0, 40.0, 48.0);
        if premuto == Some(Azione::Ed(EdAz::Indietro)) {
            p.rrect_a(back.0, back.1, back.2, back.3, 12.0, (255, 255, 255), 0.12);
        }
        p.icon("M15 5l-7 7 7 7", back.0 + 8.0, back.1 + 12.0, 24.0, (0xF4, 0xEF, 0xFA));
        colpi.push((Forma::R(back), Azione::Ed(EdAz::Indietro)));
        let sw = 92.0;
        let sx = w - sw - 10.0;
        let ux = sx - 92.0;
        let tw = ux - 48.0;
        let nm = p.ellipsize(&cedro::i18n::lit(&name), 16.5, Weight::Bold, tw);
        p.text(&nm, 46.0, 9.0, tw, 22.0, 16.5, Weight::Bold, (0xF4, 0xEF, 0xFA), Align::Left);
        let sub = format!("{} · {}", cedro::i18n::tr_string(&pages), cedro::i18n::tr_string(&changes));
        let sub = p.ellipsize(&sub, 12.0, Weight::Regular, tw);
        p.text(&sub, 46.0, 31.0, tw, 18.0, 12.0, Weight::Regular, (0xB9, 0xAD, 0xCA), Align::Left);
        for (k, (icon, on, act)) in [("M9 7L4 12l5 5M4 12h11a5 5 0 0 1 0 10h-2", can_undo, EdAct::Undo), ("M15 7l5 5-5 5M20 12H9a5 5 0 0 0 0 10h2", can_redo, EdAct::Redo)].into_iter().enumerate() {
            let r = (ux + k as f32 * 44.0, 6.0, 44.0, 44.0);
            let i = e.atti.len() as u16;
            if on && premuto == Some(Azione::Ed(EdAz::Atto(i))) {
                p.circle(r.0 + 22.0, r.1 + 22.0, 20.0, Some((0x3A, 0x2D, 0x4C)), None);
            }
            p.icon(icon, r.0 + 10.0, r.1 + 10.0, 24.0, if on { (0xF4, 0xEF, 0xFA) } else { (0x6B, 0x5F, 0x7C) });
            let i = e.atto(act, r);
            if on {
                colpi.push((Forma::R(r), Azione::Ed(EdAz::Atto(i))));
            }
        }
        let sr = (sx, 9.0, sw, 38.0);
        let giu = premuto == Some(Azione::Ed(EdAz::Salva));
        p.rrect_vgrad(sr.0, sr.1, sr.2, sr.3, 19.0, if giu { red } else { red_hi }, red);
        p.icon("M5 4h11l3 3v13H5zM8 4v5h7V4M8 20v-6h8v6", sr.0 + 12.0, sr.1 + 10.0, 18.0, (255, 255, 255));
        p.text(if saving { "Salvo…" } else { "Salva" }, sr.0 + 34.0, sr.1, sr.2 - 40.0, sr.3, 15.0, Weight::Bold, (255, 255, 255), Align::Left);
        colpi.push((Forma::R(sr), Azione::Ed(EdAz::Salva)));

        // ---- Il foglio degli strumenti, in basso.
        let tools = strumenti(tab);
        let righe = if (w - 20.0) / tools.len().max(1) as f32 >= 54.0 { 1 } else { 2 };
        let per_riga = tools.len().div_ceil(righe);
        let scrive_pagina = matches!(e.s.ui.edit, Some(Field::Ed(EdField::Text | EdField::FieldText)));
        let corto = h < 520.0;
        let fisso = TABS_H + TOOL_H * righe as f32 + 12.0;
        let props_h_max = if corto { if scrive_pagina { 0.0 } else { (h - TOP - 120.0 - fisso).max(60.0) } } else { (h * 0.30).max(110.0) };
        let props_h = props_h_max.min(e.props_max_contenuto(props_h_max));
        let sheet_h = if scrive_pagina && corto { 52.0 } else { fisso + props_h };
        let sheet = (0.0, h - sheet_h, w, sheet_h);

        // ---- La zona delle pagine (disegnata dal codice del computer in un suo riquadro).
        let pv = (0.0, TOP, w, (sheet.1 - TOP + 18.0).max(80.0));
        let hint = suggerimento(tool);
        let org = tool.organizer();
        let hint_h = if !banner_pc && !org && !hint.is_empty() { HINT } else { 0.0 };
        if hint_h > 0.0 {
            p.fill(pv.0, pv.1, pv.2, hint_h, (0x1F, 0x17, 0x29));
            p.circle(16.0, pv.1 + hint_h / 2.0, 4.0, Some(red_hi), None);
            let t = p.ellipsize(&cedro::i18n::tr(hint), 13.0, Weight::Regular, w - 40.0);
            p.text(&t, 28.0, pv.1, w - 36.0, hint_h, 13.0, Weight::Regular, (0xE6, 0xDF, 0xEE), Align::Left);
        }
        let zona = (pv.0, pv.1 + hint_h, pv.2, (pv.3 - hint_h).max(40.0));
        e.zona = zona;
        if let Some(ed) = e.s.app.ed.as_mut() {
            // L'organizzatore: tre miniature per riga.
            let tw = ((zona.2 - 4.0 * 16.0) / 3.0).floor().clamp(80.0, 230.0);
            ed.pr.thumb_w = tw;
        }
        let scala = p.scale;
        let (pw, ph) = ((zona.2 * scala).round().max(1.0) as u32, (zona.3 * scala).round().max(1.0) as u32);
        let hits = {
            let fonts = Fonts::for_theme(tema);
            let mut sub = Painter::new(pw, ph, scala, fonts, &mut e.cache);
            sub.larger = true;
            sub.text_scale = 1.0;
            let mut f = DFrame {
                p: sub,
                hits: Vec::new(),
                captions: Vec::new(),
                scrolls: Vec::new(),
                ui: &e.s.ui,
                pal: tema.palette(),
                theme: tema,
                simple: false,
                w: zona.2,
                h: zona.3,
                ms,
                animating: false,
                gliding: false,
                sveglia: None,
                tip: None,
            };
            cedro::ui::views::editor_pages(&mut f, &e.s.app, (0.0, 0.0, zona.2, zona.3));
            // Il cursore che lampeggia chiede il suo fotogramma con `sveglia`: qui si continua come prima.
            if f.animating || f.sveglia.is_some() {
                e.animando = true;
            }
            let hits: Vec<_> = f.hits.drain(..).map(|h| (h.r, h.act, h.kind)).collect();
            let img = Image::from_painter(f.p);
            p.image(&img, zona.0, zona.1, zona.2, zona.3, 0.0, Fit::Contain);
            hits
        };
        e.s.app.ed_flush();
        for (r, act, kind) in hits {
            let sr = (r.0 + zona.0, r.1 + zona.1, r.2, r.3);
            match act {
                Act::Ed(a) => {
                    let i = e.atto(a, r);
                    colpi.push((Forma::R(sr), Azione::Ed(if kind == HitKind::Slider { EdAz::Trascina(i) } else { EdAz::Atto(i) })));
                }
                Act::DismissNotice => colpi.push((Forma::R(sr), Azione::Ed(EdAz::Avviso))),
                Act::Edit(Field::Ed(f)) => colpi.push((Forma::R(sr), Azione::Campo(Campo::Editor(f)))),
                _ => {}
            }
        }
        // La pillola dello zoom: − · pagina e percentuale · +.
        let Some(ed) = e.s.app.ed.as_ref() else { return };
        // Mentre c'è un avviso («Salvato: …») la pillola non gli sta sopra: torna quando l'avviso si chiude.
        if !org && ed.opened.is_some() && e.avviso.is_none() {
            let (cur, k) = {
                let l = ed.lay.borrow();
                (l.cur, l.k)
            };
            let n = ed.page_count();
            let label = format!("{} / {} · {}%", cur + 1, n, (k * 75.0).round().max(1.0) as u32);
            let lw = p.measure(&label, 13.0, Weight::Bold) + 24.0;
            let zw = lw + 2.0 * 40.0;
            let zr = (zona.0 + zona.2 - zw - 10.0, zona.1 + zona.3 - 44.0 - 22.0, zw, 40.0);
            p.rrect_a(zr.0, zr.1, zr.2, zr.3, 20.0, (0x14, 0x0E, 0x1C), 0.86);
            p.rrect(zr.0, zr.1, zr.2, zr.3, 20.0, None, Some(((0x3A, 0x2D, 0x4C), 1.0)));
            p.text("−", zr.0, zr.1, 40.0, zr.3, 18.0, Weight::Bold, (0xF4, 0xEF, 0xFA), Align::Center);
            p.text(&label, zr.0 + 40.0, zr.1, lw, zr.3, 13.0, Weight::Bold, (0xF4, 0xEF, 0xFA), Align::Center);
            p.text("+", zr.0 + zr.2 - 40.0, zr.1, 40.0, zr.3, 18.0, Weight::Bold, (0xF4, 0xEF, 0xFA), Align::Center);
            for (r, a) in [((zr.0, zr.1, 40.0, zr.3), EdAct::ZoomOut), ((zr.0 + 40.0, zr.1, lw, zr.3), EdAct::ZoomFit), ((zr.0 + zr.2 - 40.0, zr.1, 40.0, zr.3), EdAct::ZoomIn)] {
                let i = e.atto(a, r);
                colpi.push((Forma::R(r), Azione::Ed(EdAz::Atto(i))));
            }
        }

        // ---- Il foglio chiaro.
        let pan = super::tinte::pannello(tema);
        let sf = pan.sf;
        p.shadow(sheet.0, sheet.1, sheet.2, sheet.3 + 30.0, 22.0, 18.0, 0.5, -4.0);
        p.rrect(sheet.0, sheet.1, sheet.2, sheet.3 + 30.0, 22.0, Some(sf), None);
        // Con la tastiera aperta sul testo della pagina resta solo «Fine».
        if scrive_pagina && corto {
            let fr = (w - 110.0, sheet.1 + 8.0, 100.0, 38.0);
            p.rrect(fr.0, fr.1, fr.2, fr.3, 19.0, Some(red), None);
            p.text("Fine", fr.0, fr.1, fr.2, fr.3, 15.0, Weight::Bold, (255, 255, 255), Align::Center);
            colpi.push((Forma::R(fr), Azione::Ed(EdAz::Fine)));
            p.text("Stai scrivendo dentro il file", 16.0, sheet.1 + 8.0, w - 140.0, 38.0, 13.0, Weight::Semibold, pan.mut_, Align::Left);
            self.colpi.extend(colpi);
            self.fogli_editor(p, w, h);
            return;
        }
        // Le schede, in una fila che scorre di lato.
        let ty = sheet.1 + 8.0;
        let schede_r = (0.0, ty, w, TABS_H - 6.0);
        e.zone[2] = schede_r;
        p.push_clip(schede_r.0, schede_r.1, schede_r.2, schede_r.3);
        let mut x = 12.0 - e.schede_scorri;
        for t in EdTab::ALL {
            let label = cedro::i18n::tr(t.label());
            let lw = p.measure(&label, 14.0, Weight::Bold) + 26.0 + if t.is_new() { 10.0 } else { 0.0 };
            let r = (x, ty + 2.0, lw, TABS_H - 12.0);
            let on = t == tab;
            if on {
                p.rrect(r.0, r.1, r.2, r.3, 11.0, Some(mix(sf, red, 0.10)), Some((red, 1.6)));
            }
            p.text(&label, r.0 + 13.0, r.1, lw - 26.0, r.3, 14.0, if on { Weight::Bold } else { Weight::Semibold }, if on { red } else { pan.ink }, Align::Left);
            if t.is_new() {
                p.circle(r.0 + r.2 - 12.0, r.1 + 9.0, 3.5, Some((0xE0, 0xA8, 0x2E)), None);
            }
            let i = e.atto(EdAct::Tab(t), r);
            colpi.push((Forma::R(super::intersezione(r, schede_r).unwrap_or((0.0, 0.0, 0.0, 0.0))), Azione::Ed(EdAz::Atto(i))));
            x += lw + 6.0;
        }
        p.pop_clip();
        e.schede_max = (x + e.schede_scorri - w + 6.0).max(0.0);
        e.schede_scorri = e.schede_scorri.clamp(0.0, e.schede_max);
        // Gli strumenti: icona sopra, nome sotto; quello in mano ha il bordo rosso.
        let tw = (w - 20.0) / per_riga as f32;
        for (k, t) in tools.iter().enumerate() {
            let (row, col) = (k / per_riga, k % per_riga);
            let r = (10.0 + col as f32 * tw + 2.0, ty + TABS_H + row as f32 * TOOL_H, tw - 4.0, TOOL_H - 6.0);
            let on = *t == tool;
            let i = e.atti.len() as u16;
            let giu = premuto == Some(Azione::Ed(EdAz::Atto(i)));
            if on {
                p.rrect(r.0, r.1, r.2, r.3, 14.0, Some(mix(sf, red, 0.10)), Some((red, 1.6)));
            } else if giu {
                p.rrect(r.0, r.1, r.2, r.3, 14.0, Some(pan.alt), None);
            }
            let c = if on { red } else { mix(red, pan.ink, 0.25) };
            p.icon(cedro::ui::views::editor_tool_icon(*t), r.0 + r.2 / 2.0 - 11.0, r.1 + 7.0, 22.0, c);
            let nome = cedro::i18n::tr(nome_strumento(*t));
            let col = if on { red } else { pan.ink };
            if p.measure(&nome, 11.5, Weight::Semibold) <= r.2 - 4.0 {
                p.text(&nome, r.0, r.1 + 32.0, r.2, 16.0, 11.5, Weight::Semibold, col, Align::Center);
            } else {
                p.text_wrap(&nome, r.0 + 2.0, r.1 + 32.0, r.2 - 4.0, 11.5, Weight::Semibold, col, 13.0, 2);
            }
            e.atto(EdAct::Tool(*t), r);
            colpi.push((Forma::R(r), Azione::Ed(EdAz::Atto(i))));
        }
        // Le proprietà dello strumento.
        let py = ty + TABS_H + TOOL_H * righe as f32 + 2.0;
        let props = (0.0, py, w, (h - py).max(0.0));
        e.zone[0] = props;
        if props.3 > 8.0 {
            p.fill(16.0, py - 2.0, w - 32.0, 1.0, pan.line);
            let colori = props::E { e1: sf, ink: pan.ink, muted: pan.mut_, acc: red, on_acc: (255, 255, 255), ok: (0x1E, 0x8A, 0x55) };
            p.push_clip(props.0, props.1, props.2, props.3);
            let premuto_act = match premuto {
                Some(Azione::Ed(EdAz::Atto(i))) => e.atti.get(i as usize).map(|a| Act::Ed(a.0.clone())),
                _ => None,
            };
            let fl = props::Flow { x: 16.0, w: w - 32.0, view: props };
            let (fine, hits, anima) = {
                let mut f = props::Frame { p, hits: Vec::new(), edit: e.s.ui.edit, caret: e.s.ui.caret, premuto: premuto_act, ms, animating: false };
                let ed = e.s.app.ed.as_deref().expect("aperto");
                let mut y = props::body(&mut f, ed, colori, &fl, py + 10.0 - e.props_scorri);
                if tab == EdTab::Comments {
                    let n = ed.comments().len();
                    if fl.vis_pub(y, 44.0) {
                        f.p.text("Commenti nel file", fl.x, y, fl.w * 0.5, 44.0, 14.0, Weight::Semibold, pan.ink, Align::Left);
                        let label = if n == 0 { "nessuno".to_string() } else { format!("{n} · vedi elenco") };
                        let r = (fl.x + fl.w * 0.45, y + 3.0, fl.w * 0.55, 38.0);
                        f.p.rrect(r.0, r.1, r.2, r.3, 10.0, Some((0xF7, 0xF4, 0xFA)), Some(((0xDD, 0xD5, 0xE6), 1.0)));
                        f.p.text(&label, r.0 + 12.0, r.1, r.2 - 40.0, r.3, 13.5, Weight::Semibold, pan.ink, Align::Left);
                        f.p.icon("M6 9l6 6 6-6", r.0 + r.2 - 28.0, r.1 + 11.0, 16.0, pan.mut_);
                        if n > 0 {
                            f.hits.push((r, Act::DismissNotice, false));
                        }
                    }
                    y += 52.0;
                }
                (y + e.props_scorri - py + 10.0, std::mem::take(&mut f.hits), f.animating)
            };
            p.pop_clip();
            if anima {
                e.animando = true;
            }
            e.props_max = (fine - props.3).max(0.0);
            e.props_scorri = e.props_scorri.clamp(0.0, e.props_max);
            e.ultimo_contenuto = fine;
            for (r, act, cursore) in hits {
                let Some(rc) = super::intersezione(r, props) else { continue };
                match act {
                    Act::Ed(a) => {
                        let i = e.atto(a, r);
                        colpi.push((Forma::R(rc), Azione::Ed(if cursore { EdAz::Trascina(i) } else { EdAz::Atto(i) })));
                    }
                    Act::Edit(Field::Ed(f)) => colpi.push((Forma::R(rc), Azione::Campo(Campo::Editor(f)))),
                    // «Commenti nel file»: l'elenco.
                    Act::DismissNotice => colpi.push((Forma::R(rc), Azione::Ed(EdAz::Commenti))),
                    _ => {}
                }
            }
            if e.props_max > 0.0 {
                let th = (props.3 * props.3 / (props.3 + e.props_max)).max(24.0);
                let ty = props.1 + (props.3 - th) * e.props_scorri / e.props_max;
                p.rrect(w - 5.0, ty, 3.0, th, 1.5, Some(mix(sf, pan.ink, 0.25)), None);
            }
        }
        let _ = (esiste, pubblicato);
        self.colpi.extend(colpi);
        self.fogli_editor(p, w, h);
    }

    /// I fogli che salgono dal basso: Salva, l'elenco dei commenti, un elenco a tendina, «Hai modifiche non salvate».
    fn fogli_editor(&mut self, p: &mut Painter, w: f32, h: f32) {
        let tema = self.tema;
        let premuto = self.premuto;
        let esiste = self.esiste;
        let pubblicato = self.editor.as_ref().and_then(|e| e.lavoro).and_then(|id| self.lavori.iter().find(|l| l.id == id)).map(|l| l.stato.clone());
        let mut colpi: Vec<(Forma, Azione)> = Vec::new();
        let Some(e) = self.editor.as_mut() else { return };
        let Some(ed) = e.s.app.ed.as_ref() else { return };
        let pan = super::tinte::pannello(tema);
        let (red, _) = page_colors(cedro::ui::model::Lab::Pdf);
        // Che foglio: prima la domanda all'uscita, poi un elenco a tendina, poi Salva o i commenti.
        let leave = ed.leave.is_some();
        let menu = e.s.ui.menu.is_some();
        if !leave && !menu && e.foglio == Foglio::Nessuno {
            return;
        }
        p.rrect_a(0.0, 0.0, w, h, 0.0, (0, 0, 0), 0.45);
        colpi.push((Forma::R((0.0, 0.0, w, h)), Azione::Ed(EdAz::ChiudiFoglio)));
        let max_h = h * 0.82;
        // Prima si misura (con un pittore che non disegna niente non si può: si calcola a mano l'altezza).
        let mut righe: Vec<Riga> = Vec::new();
        let titolo: String;
        let mut testo = String::new();
        if leave {
            let n = ed.unsaved();
            titolo = if n == 1 { "Hai 1 modifica non salvata".into() } else { format!("Hai {n} modifiche non salvate") };
            testo = "Il file di partenza resta com'è: le modifiche stanno solo qui finché non salvi.".into();
            righe.push(Riga::Bottone("Salva e chiudi".into(), EdAct::LeaveSave, true));
            righe.push(Riga::Filo("Chiudi senza salvare".into(), EdAct::LeaveDiscard));
            righe.push(Riga::Filo("Resta qui".into(), EdAct::LeaveStay));
        } else if let Some(m) = e.s.ui.menu.as_ref() {
            titolo = m.title.clone().unwrap_or_else(|| "Scegli".into());
            for (k, (label, act)) in m.items.iter().enumerate() {
                if let Act::Ed(a) = act {
                    righe.push(Riga::Voce(label.clone(), a.clone(), m.selected == Some(k)));
                }
            }
        } else if e.foglio == Foglio::Commenti {
            titolo = "Commenti nel file".into();
            for (i, c) in ed.comments().iter().enumerate() {
                let t = c.text.replace('\n', " ");
                let t: String = t.chars().take(80).collect();
                righe.push(Riga::Commento(format!("{} · pag. {}", cedro::i18n::lit(&c.kind), c.page + 1), cedro::i18n::lit(&t), EdAct::CommentRow(i), EdAct::CommentDelete(i)));
            }
            if righe.is_empty() {
                testo = "Nessun commento nel file.".into();
            }
        } else {
            // Salva.
            match (&pubblicato, ed.saving) {
                (Some(Stato::Fatto { nome, .. }), false) if ed.unsaved() == 0 => {
                    titolo = "PDF salvato".into();
                    testo = format!("In Documenti/Cedro come {}. L'originale resta com'è.", cedro::i18n::lit(nome));
                    righe.push(Riga::Doppio("Apri".into(), EdAz::Salvato(1), "Condividi".into(), EdAz::Salvato(2)));
                    righe.push(Riga::Chiudi("Continua a modificare".into()));
                }
                (Some(Stato::Errore(err)), false) if ed.unsaved() == 0 => {
                    titolo = "Non riesco a salvare".into();
                    testo = cedro::i18n::lit(err).to_string();
                    righe.push(Riga::Bottone("Riprova".into(), EdAct::Save, true));
                }
                _ => {
                    titolo = "Salva il PDF modificato".into();
                    let pend = ed.pending_redacts();
                    testo = if pend > 0 {
                        format!("{} si oscurano adesso: testo e pixel sotto non restano nel file.", if pend == 1 { "L'area segnata".to_string() } else { format!("Le {pend} aree segnate") })
                    } else {
                        "Il file di partenza non si tocca: esce una copia con tutte le modifiche.".into()
                    };
                    righe.push(Riga::Nome(ed.out_name()));
                    righe.push(Riga::Info("Dove".into(), "Documenti/Cedro".into()));
                    let es = match esiste {
                        cedro::Exists::Replace => "Sostituisco",
                        cedro::Exists::Skip => "Lascio quello",
                        _ => "Aggiungo -2",
                    };
                    righe.push(Riga::Scelta("Se esiste già".into(), es.into()));
                    righe.push(Riga::Interruttore("Togli anche i dati nascosti".into(), ed.strip, EdAct::Strip));
                    righe.push(Riga::Interruttore("Appiattisci commenti e moduli".into(), ed.flatten, EdAct::Flatten));
                    let n = ed.unsaved();
                    righe.push(Riga::Info("Modifiche".into(), if n == 1 { "1".into() } else { n.to_string() }));
                    // «Annulla tutto»: il PDF torna com'era all'apertura in un passo solo (la freccia Annulla lo rimette).
                    if !ed.edits.is_empty() && !ed.saving {
                        righe.push(Riga::Filo("Annulla tutto: torna com'era".into(), EdAct::UndoAll));
                    }
                    let label = if ed.saving { "Salvo il PDF…".to_string() } else { "Salva il PDF".to_string() };
                    righe.push(Riga::Bottone(label, EdAct::Save, !ed.saving && ed.opened.is_some()));
                }
            }
        }
        let pad = 18.0;
        let cw = w - 2.0 * pad;
        let th = p.wrap_height(&cedro::i18n::tr(&titolo), 18.0, Weight::Bold, cw, 24.0, 3);
        let xh = if testo.is_empty() { 0.0 } else { p.wrap_height(&cedro::i18n::tr(&testo), 13.5, Weight::Regular, cw, 19.0, 0) + 10.0 };
        let corpo: f32 = righe.iter().map(|r| r.alto()).sum();
        let tot = 22.0 + th + 8.0 + xh + corpo + 20.0;
        let sh = tot.min(max_h);
        let sheet = (0.0, h - sh, w, sh);
        p.rrect(sheet.0, sheet.1, sheet.2, sheet.3 + 30.0, 22.0, Some(pan.sf), None);
        colpi.push((Forma::R(sheet), Azione::Ed(EdAz::Niente)));
        p.rrect(w / 2.0 - 20.0, sheet.1 + 8.0, 40.0, 4.0, 2.0, Some(pan.line), None);
        e.zone[1] = sheet;
        e.foglio_max = (tot - sh).max(0.0);
        e.foglio_scorri = e.foglio_scorri.clamp(0.0, e.foglio_max);
        p.push_clip(sheet.0, sheet.1, sheet.2, sheet.3);
        let mut y = sheet.1 + 22.0 - e.foglio_scorri;
        p.text_wrap(&cedro::i18n::tr(&titolo), pad, y, cw, 18.0, Weight::Bold, pan.ink, 24.0, 3);
        y += th + 8.0;
        if !testo.is_empty() {
            p.text_wrap(&cedro::i18n::tr(&testo), pad, y, cw, 13.5, Weight::Regular, pan.mut_, 19.0, 0);
            y += xh;
        }
        let inizio = colpi.len();
        for r in righe {
            let alto = r.alto();
            match r {
                Riga::Bottone(label, a, on) => {
                    let b = (pad, y + 4.0, cw, 50.0);
                    let i = e.atti.len() as u16;
                    let giu = premuto == Some(Azione::Ed(EdAz::Atto(i)));
                    p.rrect(b.0, b.1, b.2, b.3, 25.0, Some(if !on { mix(red, pan.sf, 0.55) } else if giu { mix(red, (0, 0, 0), 0.15) } else { red }), None);
                    p.text(&label, b.0, b.1, b.2, b.3, 16.0, Weight::Bold, (255, 255, 255), Align::Center);
                    e.atto(a, b);
                    if on {
                        colpi.push((Forma::R(b), Azione::Ed(EdAz::Atto(i))));
                    }
                }
                Riga::Filo(label, a) => {
                    let b = (pad, y + 4.0, cw, 46.0);
                    p.rrect(b.0, b.1, b.2, b.3, 23.0, None, Some((pan.line, 1.4)));
                    p.text(&label, b.0, b.1, b.2, b.3, 15.0, Weight::Semibold, pan.ink, Align::Center);
                    let i = e.atto(a, b);
                    colpi.push((Forma::R(b), Azione::Ed(EdAz::Atto(i))));
                }
                Riga::Chiudi(label) => {
                    let b = (pad, y + 4.0, cw, 46.0);
                    p.text(&label, b.0, b.1, b.2, b.3, 15.0, Weight::Bold, red, Align::Center);
                    colpi.push((Forma::R(b), Azione::Ed(EdAz::ChiudiFoglio)));
                }
                Riga::Doppio(a, az, b, bz) => {
                    let half = (cw - 10.0) / 2.0;
                    let ra = (pad, y + 4.0, half, 48.0);
                    let rb = (pad + half + 10.0, y + 4.0, half, 48.0);
                    p.rrect(ra.0, ra.1, ra.2, ra.3, 24.0, Some(red), None);
                    p.text(&a, ra.0, ra.1, ra.2, ra.3, 15.0, Weight::Bold, (255, 255, 255), Align::Center);
                    p.rrect(rb.0, rb.1, rb.2, rb.3, 24.0, None, Some((red, 1.4)));
                    p.text(&b, rb.0, rb.1, rb.2, rb.3, 15.0, Weight::Bold, red, Align::Center);
                    colpi.push((Forma::R(ra), Azione::Ed(az)));
                    colpi.push((Forma::R(rb), Azione::Ed(bz)));
                }
                Riga::Voce(label, a, on) => {
                    let b = (pad - 6.0, y, cw + 12.0, 48.0);
                    let i = e.atti.len() as u16;
                    if on || premuto == Some(Azione::Ed(EdAz::Atto(i))) {
                        p.rrect(b.0, b.1, b.2, b.3, 12.0, Some(pan.alt), None);
                    }
                    p.text(&label, pad + 6.0, b.1, cw - 40.0, b.3, 15.0, if on { Weight::Bold } else { Weight::Regular }, pan.ink, Align::Left);
                    if on {
                        p.icon("M5 12.5l4.5 4.5L19 7.5", pad + cw - 26.0, b.1 + 13.0, 22.0, red);
                    }
                    e.atto(a, b);
                    colpi.push((Forma::R(b), Azione::Ed(EdAz::Atto(i))));
                }
                Riga::Commento(head, text, go, del) => {
                    let b = (pad - 6.0, y, cw - 40.0, 60.0);
                    p.text(&head, pad + 4.0, y + 6.0, cw - 60.0, 20.0, 12.5, Weight::Semibold, pan.mut_, Align::Left);
                    let t = p.ellipsize(&text, 14.0, Weight::Regular, cw - 60.0);
                    p.text(&t, pad + 4.0, y + 28.0, cw - 60.0, 24.0, 14.0, Weight::Regular, pan.ink, Align::Left);
                    let i = e.atto(go, b);
                    colpi.push((Forma::R(b), Azione::Ed(EdAz::Atto(i))));
                    let d = (pad + cw - 44.0, y + 8.0, 44.0, 44.0);
                    p.icon(cedro::ui::assets::TRASH, d.0 + 11.0, d.1 + 11.0, 22.0, pan.mut_);
                    let j = e.atto(del, d);
                    colpi.push((Forma::R(d), Azione::Ed(EdAz::Atto(j))));
                    p.fill(pad, y + 59.0, cw, 1.0, pan.line);
                }
                Riga::Nome(n) => {
                    let b = (pad, y + 4.0, cw, 48.0);
                    p.rrect(b.0, b.1, b.2, b.3, 12.0, Some(pan.alt), None);
                    p.icon("M7 3h7l4 4v14H7zM14 3v4h4M10 13h5M10 17h3", b.0 + 12.0, b.1 + 13.0, 22.0, red);
                    let t = p.ellipsize(&cedro::i18n::lit(&n), 14.5, Weight::Semibold, cw - 56.0);
                    p.text(&t, b.0 + 44.0, b.1, cw - 52.0, b.3, 14.5, Weight::Semibold, pan.ink, Align::Left);
                }
                Riga::Info(k, v) => {
                    p.text(&cedro::i18n::tr(&k), pad, y, cw * 0.5, 44.0, 14.5, Weight::Regular, pan.ink, Align::Left);
                    p.text(&v, pad + cw * 0.4, y, cw * 0.6, 44.0, 14.5, Weight::Semibold, pan.ink, Align::Right);
                }
                Riga::Scelta(k, v) => {
                    p.text(&cedro::i18n::tr(&k), pad, y, cw * 0.5, 44.0, 14.5, Weight::Regular, pan.ink, Align::Left);
                    let r = (pad + cw * 0.45, y + 4.0, cw * 0.55, 38.0);
                    p.rrect(r.0, r.1, r.2, r.3, 10.0, Some(pan.alt), Some((pan.line, 1.0)));
                    p.text(&cedro::i18n::tr(&v), r.0 + 12.0, r.1, r.2 - 40.0, r.3, 14.0, Weight::Semibold, pan.ink, Align::Left);
                    p.icon("M6 9l6 6 6-6", r.0 + r.2 - 28.0, r.1 + 11.0, 16.0, pan.mut_);
                    colpi.push((Forma::R(r), Azione::Ed(EdAz::Esiste)));
                }
                Riga::Interruttore(k, on, a) => {
                    p.text(&cedro::i18n::tr(&k), pad, y, cw - 64.0, 48.0, 14.5, Weight::Regular, pan.ink, Align::Left);
                    let s = (pad + cw - 50.0, y + 12.0, 50.0, 26.0);
                    p.rrect(s.0, s.1, s.2, s.3, 13.0, Some(if on { red } else { pan.line }), None);
                    p.circle(if on { s.0 + s.2 - 13.0 } else { s.0 + 13.0 }, s.1 + 13.0, 10.0, Some((255, 255, 255)), None);
                    let i = e.atto(a, (pad, y, cw, 48.0));
                    colpi.push((Forma::R((pad, y, cw, 48.0)), Azione::Ed(EdAz::Atto(i))));
                }
            }
            y += alto;
        }
        p.pop_clip();
        // I tocchi delle righe valgono solo dentro il foglio.
        let dentro: Vec<_> = colpi.drain(inizio..).filter_map(|(f, a)| match f {
            Forma::R(r) => super::intersezione(r, sheet).map(|r| (Forma::R(r), a)),
            altro => Some((altro, a)),
        }).collect();
        colpi.extend(dentro);
        self.colpi.extend(colpi);
    }
}

/// Le righe dei fogli dal basso.
enum Riga {
    Bottone(String, EdAct, bool),
    Filo(String, EdAct),
    Chiudi(String),
    Doppio(String, EdAz, String, EdAz),
    Voce(String, EdAct, bool),
    Commento(String, String, EdAct, EdAct),
    Nome(String),
    Info(String, String),
    Scelta(String, String),
    Interruttore(String, bool, EdAct),
}

impl Riga {
    fn alto(&self) -> f32 {
        match self {
            Riga::Bottone(..) => 60.0,
            Riga::Filo(..) | Riga::Chiudi(..) => 54.0,
            Riga::Doppio(..) => 58.0,
            Riga::Voce(..) => 50.0,
            Riga::Commento(..) => 62.0,
            Riga::Nome(..) => 58.0,
            Riga::Info(..) | Riga::Scelta(..) => 46.0,
            Riga::Interruttore(..) => 50.0,
        }
    }
}

impl Editor {
    /// Quanto è alto il contenuto delle proprietà (dall'ultimo disegno; all'inizio quanto c'è).
    fn props_max_contenuto(&self, max: f32) -> f32 {
        if self.ultimo_contenuto > 0.0 {
            self.ultimo_contenuto.max(60.0)
        } else {
            max
        }
    }
}
