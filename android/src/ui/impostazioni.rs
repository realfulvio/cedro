//! Le Impostazioni della 0.64 del computer portate sul telefono, con la grafica «Scura in rilievo» dell'anteprima
//! approvata: una pagina con la ricerca in alto e le sezioni, ognuna con la sua icona incisa e il suo colore; ogni
//! sezione si apre in una pagina sua con le scelte raccolte in riquadri e, in fondo, Annulla e Salva.
//!
//! Le scelte valgono subito (il tema si vede cambiare) e si ricordano; «Annulla» rimette com'era quando la sezione è
//! stata aperta.

use cedro::ui::gfx::{Align, Painter, Rgb, Weight};
use cedro::ui::theme::{mix, ThemeId};
use cedro::Exists;

use super::casa::CasaAz;
use super::opzioni::{OpzAz, DPI, LINGUE_OCR, MODELLI};
use super::pdf::Campo;
use super::web::WebAz;
use super::{ic, nome_carattere, tinte, App, Azione, Effetto, Forma, BARRA, LINGUE, R, TEMI, TINTE, TOCCO};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ImpAz {
    /// Apre una sezione (indice in `SEZ`); Informazioni e Guida aprono le loro pagine, «Segnala un problema» il suo foglio.
    Sezione(u8),
    /// Dalla sezione torna all'elenco tenendo le scelte.
    Elenco,
    Annulla,
    Salva,
    /// Il livello di partenza della trascrizione.
    Livello(u8),
    Referto,
    /// La rete mobile per i modelli: la prossima delle tre scelte.
    ReteGiro,
}

/// Come erano le scelte quando si è aperta la sezione: «Annulla» le rimette.
#[derive(Clone)]
pub struct Copia {
    tema: ThemeId,
    grandi: bool,
    lingua: &'static str,
    imp: cedro::Settings,
    modello_nome: String,
    esiste: Exists,
    qualita: u8,
    modello: usize,
    referto: bool,
    rete: u8,
}

#[derive(Default)]
pub struct StatoImp {
    /// La sezione aperta (None: l'elenco).
    pub sez: Option<u8>,
    pub copia: Option<Box<Copia>>,
    /// Il testo della ricerca.
    pub cerca: String,
    /// Informazioni o Guida aperte dalle Impostazioni: Indietro ci torna.
    pub da: bool,
}

struct Sez {
    icona: &'static str,
    /// Colore pieno e colore chiaro dell'attività a cui appartiene (gli stessi della barra in basso).
    c: Rgb,
    cb: Rgb,
    titolo: &'static str,
    sotto: &'static str,
    nuovo: bool,
    /// Le altre parole che la ricerca trova.
    parole: &'static str,
}

const VIOLA: (Rgb, Rgb) = ((0x79, 0x3F, 0xCB), (0xB0, 0x8C, 0xF5));
const VERDE: (Rgb, Rgb) = ((0x1E, 0x8A, 0x55), (0x3D, 0xCB, 0x8A));
const BLU: (Rgb, Rgb) = ((0x25, 0x63, 0xB8), (0x4C, 0x9B, 0xF5));
const ROSSO: (Rgb, Rgb) = ((0xC8, 0x32, 0x3C), (0xFF, 0x6B, 0x78));
const ARANCIO: (Rgb, Rgb) = ((0xD4, 0x57, 0x0E), (0xFF, 0x8A, 0x3D));
const INDACO: (Rgb, Rgb) = ((0x5B, 0x4B, 0xD1), (0x9A, 0x8C, 0xF8));

const fn sez(icona: &'static str, k: (Rgb, Rgb), titolo: &'static str, sotto: &'static str, nuovo: bool, parole: &'static str) -> Sez {
    Sez { icona, c: k.0, cb: k.1, titolo, sotto, nuovo, parole }
}

const I_SLIDERS: &str = "M4 7h9M17 7h3M4 17h3M11 17h9M15 4.5v5M9 14.5v5";
const I_PALETTE: &str = "M12 3a9 9 0 0 0 0 18c1.5 0 2-1 2-2s-1-1.5-1-2.5 1-1.5 2-1.5h2a4 4 0 0 0 4-4c0-4.4-4-8-9-8zM7.5 11h.01M10 7.5h.01M14.5 7.5h.01";
const I_FOLDER: &str = "M3 6h6l2 2h10v11H3z";
const I_GEM: &str = "M6 4h12l3 5-9 11L3 9zM3 9h18M9 4l3 5 3-5M12 20L9 9M12 20l3-11";
const I_OCR: &str = "M4 8V5a1 1 0 0 1 1-1h3M16 4h3a1 1 0 0 1 1 1v3M20 16v3a1 1 0 0 1-1 1h-3M8 20H5a1 1 0 0 1-1-1v-3M8 9h8M8 12h8M8 15h5";
const I_MIC: &str = "M12 3a3 3 0 0 0-3 3v6a3 3 0 0 0 6 0V6a3 3 0 0 0-3-3zM5 11a7 7 0 0 0 14 0M12 18v3";
const I_WIFI: &str = "M2 9a15 15 0 0 1 20 0M5 12.5a10 10 0 0 1 14 0M8.5 16a5 5 0 0 1 7 0M12 19.5h.01";
const I_INFO: &str = "M3 12a9 9 0 1 0 18 0a9 9 0 1 0-18 0zM12 11v6M12 7.5h.01";
const I_HELP: &str = "M3 12a9 9 0 1 0 18 0a9 9 0 1 0-18 0zM9.5 9.5a2.5 2.5 0 1 1 3.5 2.3c-.7.4-1 .9-1 1.7M12 17h.01";
const I_SEARCH: &str = "M10.5 4a6.5 6.5 0 1 0 0 13a6.5 6.5 0 1 0 0-13zM15.5 15.5L20 20";
const I_RIGHT: &str = "M9 6l6 6-6 6";
const I_DOWN: &str = "M6 9l6 6 6-6";
const I_CHECK: &str = "M5 12.5l4.5 4.5L19 7.5";

const CORALLO: (Rgb, Rgb) = (super::segnala::CORALLO, super::segnala::CORALLO_CHIARO);

const SEZ: [Sez; 10] = [
    sez(I_SLIDERS, VIOLA, "Generale", "Lingua, caratteri, vista di partenza", false, "lingua italiano english caratteri grandi vista semplice completa"),
    sez(I_PALETTE, VIOLA, "Aspetto", "Tinta, temi di prima", false, "tinta tema temi colori melanzana cedro notte bosco carta scuro chiaro"),
    sez(I_FOLDER, VERDE, "Salvataggio", "Documenti/Cedro, nomi dei file, se esiste", false, "cartella documenti nome file modello esiste sostituisci salta numera"),
    sez(I_GEM, BLU, "Qualità", "Foto, video, audio, PDF", false, "qualita jpeg webp mp3 video foto audio dpi risoluzione pdf immagini"),
    sez(I_OCR, ROSSO, "OCR", "Lingua, pagine massime", false, "ocr testo riconoscimento lingua pagine scansioni"),
    sez(I_MIC, ARANCIO, "Trascrizione", "Livello, lingua, referti", true, "trascrizione trascrivi voce livello modello veloce buona massima whisper referti termini veterinaria parlato vad"),
    sez(I_WIFI, VERDE, "Rete e download", "Rete mobile, scarichi a blocchi", true, "rete wifi wi-fi mobile dati download scarichi modelli componenti"),
    sez(I_INFO, INDACO, "Informazioni", "Versione, telefono, accelerazioni", false, "versione telefono processore memoria accelerazioni informazioni"),
    sez(I_HELP, INDACO, "Guida", "Come si usa Cedro", false, "guida aiuto istruzioni"),
    sez(super::segnala::ICONA, CORALLO, "Segnala un problema", "Un problema, un'idea o una domanda", true, "segnala problema errore bug idea domanda chiusura crash"),
];

/// I livelli della trascrizione sul telefono (`trascrizione::MODELS` di Android).
const LIVELLI: [(&str, &str, &str); 3] = [("Veloce", "medium", "539 MB"), ("Buona", "large-v3-turbo", "574 MB"), ("Massima", "large-v3", "1,1 GB")];
const RETE: [&str; 3] = ["Chiedi una volta", "Solo Wi-Fi", "Anche rete mobile"];
const RETE_LUNGHE: [&str; 3] = ["Chiedi una volta su rete mobile", "Solo Wi-Fi", "Consenti anche rete mobile"];

/// Senza accenti e in minuscolo: «qualita» trova «Qualità».
fn piano(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'á' => 'a',
            'è' | 'é' => 'e',
            'ì' | 'í' => 'i',
            'ò' | 'ó' => 'o',
            'ù' | 'ú' => 'u',
            c => c,
        })
        .collect()
}

/// Le sezioni che la ricerca trova, nell'ordine di sempre.
fn trovate(cerca: &str) -> Vec<usize> {
    let q = piano(cerca.trim());
    (0..SEZ.len())
        .filter(|&i| {
            let s = &SEZ[i];
            q.is_empty() || q.split_whitespace().all(|w| piano(s.titolo).contains(w) || piano(s.sotto).contains(w) || piano(s.parole).contains(w))
        })
        .collect()
}

/// Una riga di un riquadro.
enum Voce {
    /// Titolo, spiegazione e interruttore.
    Sw { t: &'static str, s: &'static str, on: bool, az: Azione },
    /// Titolo, spiegazione e un valore a destra: con l'azione si tocca per cambiarlo, senza è solo da leggere.
    Val { t: &'static str, s: String, v: String, az: Option<Azione> },
    /// Una scelta fra poche voci: segmenti se ci stanno, altrimenti gettoni che vanno a capo.
    Seg { voci: Vec<String>, k: Option<usize>, azioni: Vec<Azione> },
    /// Meno, valore, più.
    Passi { t: &'static str, s: &'static str, v: String, meno: Azione, piu: Azione },
    /// I tre livelli della trascrizione, in tre schede.
    Livelli(usize),
    /// Un campo di testo.
    Testo { campo: Campo, testo: String, segnaposto: &'static str },
    /// Una scelta fra tante, una riga per voce con la spunta.
    Scelte { voci: Vec<(String, bool, Azione)> },
    /// Una riga grigia di spiegazione.
    Nota(String),
    /// Le quattro tinte di Cedro.
    Tinte,
    /// I temi di prima, uno per riga col suo carattere.
    Temi,
}

struct Gruppo {
    titolo: &'static str,
    voci: Vec<Voce>,
}

const PAD: f32 = 12.0;
const GAP: f32 = 12.0;
const PIEDE: f32 = 76.0;

impl App {
    fn copia_imp(&self) -> Copia {
        Copia {
            tema: self.tema,
            grandi: self.grandi,
            lingua: self.lingua,
            imp: self.imp.clone(),
            modello_nome: self.modello_nome.clone(),
            esiste: self.esiste,
            qualita: self.qualita,
            modello: self.modello,
            referto: self.referto,
            rete: self.rete,
        }
    }

    fn ripristina(&mut self, c: Copia) {
        self.tema = c.tema;
        self.grandi = c.grandi;
        self.lingua = c.lingua;
        self.imp = c.imp;
        self.modello_nome = c.modello_nome;
        self.esiste = c.esiste;
        self.qualita = c.qualita;
        self.modello = c.modello;
        self.referto = c.referto;
        self.rete = c.rete;
        self.applica_lingua();
    }

    /// Apre la pagina delle Impostazioni, direttamente su una sezione se `sez` c'è.
    pub(super) fn apri_impostazioni(&mut self, sez: Option<u8>) -> Effetto {
        self.casa_aperta = true;
        self.labs.caso_aperto = false;
        self.casa.elenco = None;
        self.sopra = Some(super::Scheda::Aspetto);
        self.opzioni = None;
        self.sett.sez = None;
        self.sett.copia = None;
        self.scorri = 0.0;
        match sez {
            Some(k) => self.azione_imp(ImpAz::Sezione(k)),
            None => Effetto::Ridisegna,
        }
    }

    pub(super) fn azione_imp(&mut self, az: ImpAz) -> Effetto {
        match az {
            // «Segnala un problema»: il foglio sale sopra le Impostazioni.
            ImpAz::Sezione(9) => return self.azione_seg(super::segnala::SegAz::Apri),
            ImpAz::Sezione(k @ (7 | 8)) => {
                let e = self.azione_casa(if k == 7 { CasaAz::Informazioni } else { CasaAz::Guida });
                self.sett.da = true;
                return e;
            }
            ImpAz::Sezione(k) => {
                self.sett.sez = Some(k.min(SEZ.len() as u8 - 1));
                self.sett.copia = Some(Box::new(self.copia_imp()));
                self.campo = None;
                self.scorri = 0.0;
            }
            ImpAz::Elenco | ImpAz::Salva => {
                self.sett.sez = None;
                self.sett.copia = None;
                self.campo = None;
                self.scorri = 0.0;
                return Effetto::SalvaTutto;
            }
            ImpAz::Annulla => {
                if let Some(c) = self.sett.copia.take() {
                    self.ripristina(*c);
                }
                self.sett.sez = None;
                self.campo = None;
                self.scorri = 0.0;
                return Effetto::SalvaTutto;
            }
            ImpAz::Livello(k) => {
                self.modello = (k as usize).min(LIVELLI.len() - 1);
                return Effetto::SalvaImpostazioni;
            }
            ImpAz::Referto => {
                self.referto = !self.referto;
                return Effetto::SalvaImpostazioni;
            }
            ImpAz::ReteGiro => {
                self.rete = (self.rete + 1) % 3;
                return Effetto::SalvaRete;
            }
        }
        Effetto::Ridisegna
    }

    /// Indietro dentro le Impostazioni: dalla sezione all'elenco. Falso se non c'era niente da chiudere.
    pub(super) fn indietro_imp(&mut self) -> bool {
        if self.sett.sez.is_some() && self.casa_aperta && self.sopra == Some(super::Scheda::Aspetto) || self.sett.sez.is_some() && !self.casa_aperta && self.scheda == super::Scheda::Aspetto {
            self.azione_imp(ImpAz::Elenco);
            return true;
        }
        false
    }

    /// Per le prove sul computer (esempio `vista_impostazioni`): la pagina con la ricerca o su una sezione, scorsa di `scorri`.
    pub fn vista_impostazioni(&mut self, sez: Option<u8>, cerca: &str, scorri: f32) {
        self.apri_impostazioni(sez);
        self.sett.cerca = cerca.to_string();
        self.scorri = scorri;
    }

    // ---- Disegno ----

    pub(super) fn pagina_impostazioni(&mut self, p: &mut Painter, w: f32, h: f32) {
        match self.sett.sez {
            Some(k) => self.pagina_sezione(p, w, h, k as usize),
            None => self.elenco_imp(p, w, h),
        }
    }

    fn colonna(w: f32) -> (f32, f32) {
        let cw = if w > 700.0 { 560.0 } else { w - 24.0 };
        ((w - cw) / 2.0, cw)
    }

    /// Un riquadro in rilievo: più chiaro della cornice, con l'ombra sotto e il filo di luce in alto.
    fn riquadro_imp(&self, p: &mut Painter, x: f32, y: f32, w: f32, h: f32) {
        let pal = self.pal();
        if self.scuro() {
            p.shadow_pieno(x, y, w, h, 16.0, 12.0, 0.4, 6.0);
            p.rrect_vgrad(x, y, w, h, 16.0, mix(pal.bg, (255, 255, 255), 0.075), mix(pal.bg, (255, 255, 255), 0.035));
            p.rrect(x, y, w, h, 16.0, None, Some((pal.border, 1.0)));
            p.fill_a(x + 14.0, y + 1.0, w - 28.0, 1.0, (255, 255, 255), 0.08);
        } else {
            super::sollevato(p, pal, false, x, y, w, h, 16.0);
        }
    }

    /// Un incavo (ricerca, valori a tendina): più scuro della cornice, l'ombra dentro in alto.
    fn incavo(&self, p: &mut Painter, rc: R, r: f32, attivo: bool) {
        let pal = self.pal();
        if self.scuro() {
            p.rrect(rc.0, rc.1, rc.2, rc.3, r, Some(mix(pal.bg, (0, 0, 0), 0.3)), Some((if attivo { pal.primary } else { pal.border }, if attivo { 1.5 } else { 1.0 })));
            p.fill_a(rc.0 + r * 0.6, rc.1 + 1.0, rc.2 - r * 1.2, 2.0, (0, 0, 0), 0.35);
        } else {
            p.rrect(rc.0, rc.1, rc.2, rc.3, r, Some(pal.alt), Some((if attivo { pal.primary } else { pal.border }, if attivo { 1.5 } else { 1.0 })));
        }
    }

    /// L'icona incisa: un tondo scavato nella cornice, bordato del colore della sezione, con l'icona di quel colore.
    fn inciso(&self, p: &mut Painter, cx: f32, cy: f32, r: f32, icona: &str, c: Rgb, cb: Rgb) {
        let scuro = self.scuro();
        p.glow(cx, cy + r * 0.45, r * 1.45, cb, if scuro { 0.22 } else { 0.14 });
        if scuro {
            p.circle(cx, cy, r, Some((0x16, 0x11, 0x1D)), None);
            p.glow(cx - r * 0.25, cy - r * 0.28, r * 0.6, (0x3A, 0x2F, 0x48), 0.9);
            p.circle(cx, cy, r - 1.0, None, Some(((0, 0, 0), 2.0)));
            p.circle(cx, cy, r, None, Some((mix(c, cb, 0.35), 1.5)));
        } else {
            p.circle(cx, cy, r, Some(mix((255, 255, 255), cb, 0.14)), Some((mix(c, (255, 255, 255), 0.25), 1.5)));
        }
        let s = r * 1.0;
        p.icon(icona, cx - s / 2.0, cy - s / 2.0, s, if scuro { cb } else { c });
    }

    fn scritta_nuovo(p: &mut Painter, x: f32, cy: f32) -> f32 {
        let tw = p.measure("NUOVO", 9.5, Weight::Bold) + 10.0;
        p.rrect(x, cy - 8.0, tw, 16.0, 5.0, Some((0xE3, 0xA5, 0x1F)), None);
        p.text("NUOVO", x, cy - 8.0, tw, 16.0, 9.5, Weight::Bold, (0x2A, 0x1A, 0x00), Align::Center);
        tw
    }

    fn elenco_imp(&mut self, p: &mut Painter, w: f32, h: f32) {
        let pal = self.pal();
        self.titolo_barra(p, 16.0, w - 32.0, "Impostazioni");
        let (x, cw) = Self::colonna(w);
        let vista = (0.0, BARRA, w, h - BARRA);
        let prima = self.colpi.len();
        p.push_clip(vista.0, vista.1, vista.2, vista.3);
        self.pdf.campo_vis = None;
        let mut y = BARRA + 2.0 - self.scorri;
        // La ricerca.
        let rc = (x, y, cw, 48.0);
        let attivo = self.campo == Some(Campo::CercaImp);
        if attivo {
            self.pdf.campo_vis = Some((rc.1, rc.3));
        }
        self.incavo(p, rc, 14.0, attivo);
        p.icon(I_SEARCH, rc.0 + 14.0, rc.1 + 13.0, 22.0, pal.muted);
        let cerca = self.sett.cerca.clone();
        let tx = rc.0 + 46.0;
        let tw = rc.2 - 60.0;
        if cerca.is_empty() {
            p.text("Cerca un'impostazione", tx, rc.1, tw, rc.3, 15.0, Weight::Semibold, pal.muted, Align::Left);
        } else {
            p.text(&cerca, tx, rc.1, tw, rc.3, 15.0, Weight::Semibold, pal.text, Align::Left);
        }
        if attivo {
            let cx = tx + if cerca.is_empty() { 0.0 } else { p.measure(&cerca, 15.0, Weight::Semibold).min(tw) } + 1.0;
            p.fill(cx, rc.1 + 13.0, 2.0, rc.3 - 26.0, pal.primary);
        }
        self.colpo(rc, Azione::Campo(Campo::CercaImp), vista);
        y += 48.0 + GAP;
        // Le sezioni.
        let sez = trovate(&cerca);
        if sez.is_empty() {
            y += p.text_wrap(&format!("Nessuna impostazione per «{}».", cerca.trim()), x + 4.0, y + 8.0, cw - 8.0, 14.0, Weight::Semibold, pal.muted, 20.0, 3) + 16.0;
        } else {
            let rh = 64.0;
            let bh = rh * sez.len() as f32;
            self.riquadro_imp(p, x, y, cw, bh);
            for (n, &i) in sez.iter().enumerate() {
                let s = &SEZ[i];
                let ry = y + n as f32 * rh;
                let az = Azione::Imp(ImpAz::Sezione(i as u8));
                if self.premuto == Some(az) {
                    p.rrect_a(x + 2.0, ry + 2.0, cw - 4.0, rh - 4.0, 14.0, pal.primary, 0.12);
                }
                if n > 0 {
                    p.fill_a(x + 12.0, ry, cw - 24.0, 1.0, if self.scuro() { (255, 255, 255) } else { pal.border }, if self.scuro() { 0.06 } else { 1.0 });
                }
                self.inciso(p, x + 12.0 + 18.0, ry + rh / 2.0, 18.0, s.icona, s.c, s.cb);
                let lx = x + 62.0;
                let lw = cw - 62.0 - 40.0;
                let tw = p.measure(s.titolo, 16.0, Weight::Bold).min(lw);
                p.text(s.titolo, lx, ry + 10.0, tw + 2.0, 24.0, 16.0, Weight::Bold, pal.text, Align::Left);
                if s.nuovo && tw + 60.0 < lw {
                    Self::scritta_nuovo(p, lx + tw + 8.0, ry + 22.0);
                }
                p.text(s.sotto, lx, ry + 34.0, lw, 20.0, 13.0, Weight::Semibold, pal.muted, Align::Left);
                p.icon(I_RIGHT, x + cw - 34.0, ry + (rh - 20.0) / 2.0, 20.0, pal.muted);
                self.colpo((x, ry, cw, rh), az, vista);
            }
            y += bh + GAP;
        }
        let v = format!("Cedro {} · valgono per tutte le attività", cedro::update::CURRENT);
        p.text(&v, x, y, cw, 24.0, 13.0, Weight::Semibold, pal.muted, Align::Center);
        y += 32.0;
        p.pop_clip();
        let hits: Vec<_> = self.colpi.drain(prima..).filter_map(|(f, a)| match f { Forma::R(r) => super::intersezione(r, vista).map(|r| (Forma::R(r), a)), _ => Some((f, a)) }).collect();
        self.colpi.extend(hits);
        self.scorri_max = (y + 16.0 + self.scorri - h).max(0.0);
        self.scorri = self.scorri.min(self.scorri_max);
        self.tieni_campo(vista);
    }

    /// Le scelte di una sezione, raccolte in riquadri.
    fn gruppi(&self, k: usize) -> (&'static str, Vec<Gruppo>) {
        let g = |titolo, voci| Gruppo { titolo, voci };
        match k {
            0 => {
                let lingue = LINGUE.iter().enumerate().map(|(i, (chiave, nome))| (if i == 0 { nome.to_string() } else { cedro::i18n::lit(nome) }, self.lingua == *chiave, Azione::Lingua(i))).collect();
                (
                    "La lingua di Cedro e come si presenta",
                    vec![
                        g("Lingua", vec![Voce::Scelte { voci: lingue }]),
                        g("Caratteri", vec![Voce::Seg { voci: vec!["Normali".into(), "Grandi".into()], k: Some(usize::from(self.grandi)), azioni: vec![Azione::Caratteri(false), Azione::Caratteri(true)] }, Voce::Nota("Ogni tema ha il suo carattere, come sul computer. «Grandi» ingrandisce tutto il testo di Cedro.".into())]),
                        g("Vista di partenza", vec![Voce::Seg { voci: vec!["Semplice".into(), "Completa".into()], k: Some(usize::from(!self.imp.simple)), azioni: vec![Azione::Casa(CasaAz::Vista(false)), Azione::Casa(CasaAz::Vista(true))] }, Voce::Nota("Semplice mostra il formato e il pulsante; Completa anche qualità, dimensioni e le altre opzioni.".into())]),
                    ],
                )
            }
            1 => ("La tinta della cornice e i temi di prima", vec![g("Tinta di Cedro", vec![Voce::Tinte]), g("Temi di prima", vec![Voce::Temi]), g("", vec![Voce::Nota("Il tema scelto resta tra un avvio e l'altro.".into())])]),
            2 => {
                let esempio = cedro::name_example(&self.modello_nome, "verbale", "pdf").map(|n| format!("{n}.pdf")).unwrap_or_else(|| "verbale.pdf".into());
                let k = match self.esiste {
                    Exists::Replace => 1,
                    Exists::Skip => 2,
                    _ => 0,
                };
                (
                    "Dove vanno le copie e come si chiamano",
                    vec![
                        g("Cartella", vec![Voce::Val { t: "Dove salvare", s: "Documenti/Cedro, sul telefono. L'originale non si tocca.".into(), v: String::new(), az: None }]),
                        g(
                            "Nome del file nuovo",
                            vec![
                                Voce::Testo { campo: Campo::Modello, testo: self.modello_nome.clone(), segnaposto: "Come l'originale" },
                                Voce::Seg { voci: MODELLI.iter().map(|t| t.to_string()).collect(), k: None, azioni: (0..MODELLI.len()).map(|i| Azione::Opz(OpzAz::Gettone(i as u8))).collect() },
                                Voce::Nota(format!("Esempio: {esempio}")),
                            ],
                        ),
                        g("Se il file esiste già", vec![Voce::Seg { voci: vec!["Numera -2, -3".into(), "Sostituisci".into(), "Salta".into()], k: Some(k), azioni: (0..3).map(|i| Azione::Opz(OpzAz::Esiste(i))).collect() }]),
                    ],
                )
            }
            3 => (
                "Quanto pesano le copie",
                vec![
                    g("Foto, video e audio", vec![Voce::Passi { t: "Qualità predefinita", s: "JPEG, WebP, MP3, video", v: self.qualita.to_string(), meno: Azione::Opz(OpzAz::Qualita(-1)), piu: Azione::Opz(OpzAz::Qualita(1)) }]),
                    g("Pagine PDF in immagini", vec![Voce::Seg { voci: DPI.iter().map(|d| format!("{d} dpi")).collect(), k: DPI.iter().position(|d| *d == self.imp.pdf_dpi), azioni: DPI.iter().map(|d| Azione::Opz(OpzAz::Dpi(*d))).collect() }, Voce::Nota("PDF in JPG e PNG: più dpi, pagine più nitide e più pesanti.".into())]),
                ],
            ),
            4 => {
                let lk = LINGUE_OCR.iter().position(|(c, _)| *c == self.imp.ocr_lang).unwrap_or(0);
                let n = if self.imp.ocr_max == 0 { "Tutte".to_string() } else { self.imp.ocr_max.to_string() };
                (
                    "Il testo dalle scansioni e dalle foto",
                    vec![
                        g("Lingua del testo", vec![Voce::Seg { voci: LINGUE_OCR.iter().map(|(_, n)| n.to_string()).collect(), k: Some(lk), azioni: (0..LINGUE_OCR.len()).map(|i| Azione::Opz(OpzAz::LinguaOcr(i as u8))).collect() }]),
                        g("PDF lunghi", vec![Voce::Passi { t: "Pagine massime", s: "Oltre, dice quali ha lasciato fuori", v: n, meno: Azione::Opz(OpzAz::PagineOcr(-10)), piu: Azione::Opz(OpzAz::PagineOcr(10)) }]),
                    ],
                )
            }
            5 => (
                "Voce in testo, sul telefono, senza internet",
                vec![
                    g(
                        "Livello di partenza",
                        vec![
                            Voce::Livelli(self.modello.min(2)),
                            Voce::Val { t: "Rilevatore del parlato", s: "Spezza l'audio dove si parla: niente frasi ripetute all'infinito (0,9 MB)".into(), v: "Sempre attivo".into(), az: None },
                        ],
                    ),
                    g(
                        "Referti",
                        vec![
                            Voce::Sw { t: "Termini tecnici corretti", s: "«mastocitooma» torna «mastocitoma»: 2.300 termini di veterinaria", on: self.referto, az: Azione::Imp(ImpAz::Referto) },
                            Voce::Val { t: "Lingua", s: "La riconosce dall'audio".into(), v: "Automatica".into(), az: None },
                        ],
                    ),
                    g("Rete e download", vec![Voce::Val { t: "Modelli con la rete mobile", s: "Si scaricano a blocchi, otto insieme, e riprendono da dove erano".into(), v: RETE[self.rete.min(2) as usize].into(), az: Some(Azione::Imp(ImpAz::ReteGiro)) }]),
                ],
            ),
            _ => (
                "Modelli, componenti e video dal web",
                vec![
                    g("Download con la rete mobile", vec![Voce::Scelte { voci: RETE_LUNGHE.iter().enumerate().map(|(i, t)| (t.to_string(), self.rete == i as u8, Azione::Web(WebAz::Rete(i as u8)))).collect() }]),
                    g("", vec![Voce::Nota("Modelli e video si scaricano a blocchi con otto connessioni e riprendono da dove erano arrivati. I link .m3u8 e .mpd (HLS e DASH) si scaricano senza yt-dlp.".into())]),
                ],
            ),
        }
    }

    fn alt_voce(&self, p: &mut Painter, v: &Voce, w: f32) -> f32 {
        match v {
            Voce::Sw { s, .. } => Self::alt_testi(p, s, w - 60.0),
            Voce::Val { t, s, v, .. } => {
                let lv = Self::largo_val(p, v);
                if Self::val_sotto(p, t, lv, w) {
                    Self::alt_testi(p, s, w) + 42.0
                } else {
                    Self::alt_testi(p, s, w - lv)
                }
            }
            Voce::Seg { voci, .. } => {
                if Self::segmenti(p, voci, w) {
                    TOCCO
                } else {
                    self.flusso(p, voci, w).1
                }
            }
            Voce::Passi { s, .. } => Self::alt_testi(p, s, w - 150.0).max(TOCCO),
            Voce::Livelli(_) => 70.0,
            Voce::Testo { .. } => 50.0,
            Voce::Scelte { voci } => voci.len() as f32 * 46.0,
            Voce::Nota(t) => p.wrap_lines(t, 13.0, Weight::Semibold, w, 4).len().max(1) as f32 * 18.0,
            Voce::Tinte => (w - 30.0) / 4.0 + 24.0,
            Voce::Temi => (TEMI.len() - TINTE) as f32 * 60.0,
        }
    }

    fn alt_testi(p: &mut Painter, s: &str, w: f32) -> f32 {
        if s.is_empty() {
            28.0
        } else {
            24.0 + p.wrap_lines(s, 12.5, Weight::Semibold, w, 3).len().max(1) as f32 * 17.0
        }
    }

    /// Il titolo non ci sta accanto al valore: il valore va sotto, a sinistra.
    fn val_sotto(p: &mut Painter, t: &str, lv: f32, w: f32) -> bool {
        lv > 0.0 && p.measure(t, 15.0, Weight::Bold) > w - lv
    }

    fn largo_val(p: &mut Painter, v: &str) -> f32 {
        if v.is_empty() {
            0.0
        } else {
            p.measure(v, 13.0, Weight::Bold) + 52.0
        }
    }

    /// Le voci stanno in segmenti uguali sulla larghezza?
    fn segmenti(p: &mut Painter, voci: &[String], w: f32) -> bool {
        let n = voci.len().max(1) as f32;
        voci.len() <= 4 && voci.iter().all(|t| p.measure(t, 14.0, Weight::Bold) + 16.0 <= (w - 4.0) / n)
    }

    /// I gettoni che vanno a capo: posizioni e altezza.
    fn flusso(&self, p: &mut Painter, voci: &[String], w: f32) -> (Vec<R>, f32) {
        let (mut cx, mut cy) = (0.0f32, 0.0f32);
        let mut out = Vec::new();
        for t in voci {
            let tw = (p.measure(t, 14.0, Weight::Bold) + 26.0).max(TOCCO).min(w);
            if cx + tw > w && cx > 0.0 {
                cx = 0.0;
                cy += TOCCO + 8.0;
            }
            out.push((cx, cy, tw, TOCCO));
            cx += tw + 8.0;
        }
        (out, cy + TOCCO)
    }

    fn testi(&self, p: &mut Painter, x: f32, y: f32, w: f32, h: f32, t: &str, s: &str) {
        let pal = self.pal();
        if s.is_empty() {
            p.text(t, x, y, w, h, 15.0, Weight::Bold, pal.text, Align::Left);
        } else {
            p.text(t, x, y, w, 22.0, 15.0, Weight::Bold, pal.text, Align::Left);
            p.text_wrap(s, x, y + 23.0, w, 12.5, Weight::Semibold, pal.muted, 17.0, 3);
        }
    }

    fn interruttore_imp(&self, p: &mut Painter, x: f32, cy: f32, on: bool, c: Rgb, cb: Rgb) {
        let pal = self.pal();
        if on {
            p.rrect_vgrad(x, cy - 13.0, 46.0, 26.0, 13.0, cb, c);
        } else if self.scuro() {
            p.rrect(x, cy - 13.0, 46.0, 26.0, 13.0, Some(mix(pal.bg, (0, 0, 0), 0.4)), Some((pal.border, 1.0)));
        } else {
            p.rrect(x, cy - 13.0, 46.0, 26.0, 13.0, Some(pal.border), None);
        }
        p.circle(if on { x + 33.0 } else { x + 13.0 }, cy, 10.0, Some(if on { (255, 255, 255) } else { (0xE8, 0xE2, 0xF0) }), None);
    }

    #[allow(clippy::too_many_arguments)]
    fn disegna_voce(&mut self, p: &mut Painter, v: &Voce, x: f32, y: f32, w: f32, h: f32, c: Rgb, cb: Rgb, vista: R) {
        let pal = self.pal();
        let scuro = self.scuro();
        match v {
            Voce::Sw { t, s, on, az } => {
                if self.premuto == Some(*az) {
                    p.rrect_a(x - 6.0, y - 4.0, w + 12.0, h + 8.0, 10.0, pal.primary, 0.1);
                }
                self.testi(p, x, y, w - 60.0, h, t, s);
                self.interruttore_imp(p, x + w - 46.0, y + h / 2.0, *on, c, cb);
                self.colpo((x - 6.0, y - 4.0, w + 12.0, h + 8.0), *az, vista);
            }
            Voce::Val { t, s, v, az } => {
                let vw = Self::largo_val(p, v);
                let sotto = Self::val_sotto(p, t, vw, w);
                if sotto {
                    self.testi(p, x, y, w, h - 42.0, t, s);
                } else {
                    self.testi(p, x, y, w - vw, h, t, s);
                }
                if !v.is_empty() {
                    let rc = if sotto { (x, y + h - 34.0, vw - 12.0, 34.0) } else { (x + w - vw + 12.0, y + (h - 34.0) / 2.0, vw - 12.0, 34.0) };
                    let prem = az.is_some() && self.premuto == *az;
                    if az.is_some() {
                        self.incavo(p, rc, 10.0, prem);
                        p.text(v, rc.0 + 10.0, rc.1, rc.2 - 34.0, rc.3, 13.0, Weight::Bold, pal.text, Align::Left);
                        p.icon(I_DOWN, rc.0 + rc.2 - 24.0, rc.1 + 10.0, 14.0, pal.muted);
                    } else {
                        p.rrect(rc.0, rc.1, rc.2, rc.3, 10.0, Some(mix(if scuro { pal.bg } else { (255, 255, 255) }, cb, if scuro { 0.22 } else { 0.16 })), None);
                        p.icon(I_CHECK, rc.0 + 8.0, rc.1 + 9.0, 16.0, if scuro { cb } else { c });
                        p.text(v, rc.0 + 28.0, rc.1, rc.2 - 34.0, rc.3, 13.0, Weight::Bold, pal.text, Align::Left);
                    }
                }
                if let Some(a) = az {
                    self.colpo((x - 6.0, y - 4.0, w + 12.0, h + 8.0), *a, vista);
                }
            }
            Voce::Seg { voci, k, azioni } => {
                if Self::segmenti(p, voci, w) {
                    let rc = (x, y, w, TOCCO);
                    self.incavo(p, rc, 12.0, false);
                    let sw = (w - 4.0) / voci.len() as f32;
                    for (i, t) in voci.iter().enumerate() {
                        let s = (x + 2.0 + i as f32 * sw, y + 2.0, sw, TOCCO - 4.0);
                        let on = *k == Some(i);
                        let a = azioni[i];
                        if on {
                            p.rrect_vgrad(s.0, s.1, s.2, s.3, 10.0, mix(cb, c, 0.25), c);
                        } else if self.premuto == Some(a) {
                            p.rrect_a(s.0, s.1, s.2, s.3, 10.0, cb, 0.18);
                        }
                        p.text(t, s.0, s.1, s.2, s.3, 14.0, Weight::Bold, if on { (255, 255, 255) } else { pal.muted }, Align::Center);
                        self.colpo(s, a, vista);
                    }
                } else {
                    let (rcs, _) = self.flusso(p, voci, w);
                    for (i, (r, t)) in rcs.iter().zip(voci).enumerate() {
                        let rc = (x + r.0, y + r.1, r.2, r.3);
                        let on = *k == Some(i);
                        let a = azioni[i];
                        if on {
                            p.rrect_vgrad(rc.0, rc.1, rc.2, rc.3, 12.0, mix(cb, c, 0.25), c);
                        } else {
                            self.incavo(p, rc, 12.0, self.premuto == Some(a));
                        }
                        p.text(t, rc.0, rc.1, rc.2, rc.3, 14.0, Weight::Bold, if on { (255, 255, 255) } else { pal.text }, Align::Center);
                        self.colpo(rc, a, vista);
                    }
                }
            }
            Voce::Passi { t, s, v, meno, piu } => {
                self.testi(p, x, y, w - 150.0, h, t, s);
                let cy = y + h / 2.0;
                for (k, (segno, a)) in [("−", *meno), ("+", *piu)].into_iter().enumerate() {
                    let cx = x + w - 140.0 + k as f32 * 104.0 + 18.0;
                    let prem = self.premuto == Some(a);
                    if scuro {
                        p.circle(cx, cy, 18.0, Some(if prem { mix(pal.bg, cb, 0.3) } else { mix(pal.bg, (0, 0, 0), 0.3) }), Some((mix(c, cb, 0.4), 1.5)));
                    } else {
                        p.circle(cx, cy, 18.0, Some(if prem { pal.alt } else { pal.surface }), Some((c, 1.5)));
                    }
                    p.text(segno, cx - 18.0, cy - 18.0, 36.0, 36.0, 18.0, Weight::Bold, if scuro { cb } else { c }, Align::Center);
                    self.colpo((cx - 24.0, cy - 24.0, 48.0, 48.0), a, vista);
                }
                p.text(v, x + w - 104.0, cy - 16.0, 68.0, 32.0, 16.0, Weight::Bold, pal.text, Align::Center);
            }
            Voce::Livelli(scelto) => {
                let lw = (w - 12.0) / 3.0;
                for (i, (t, m, mb)) in LIVELLI.iter().enumerate() {
                    let rc = (x + i as f32 * (lw + 6.0), y, lw, h);
                    let on = *scelto == i;
                    let a = Azione::Imp(ImpAz::Livello(i as u8));
                    if on {
                        p.rrect_vgrad(rc.0, rc.1, rc.2, rc.3, 12.0, mix(if scuro { pal.bg } else { (255, 255, 255) }, cb, 0.32), mix(if scuro { pal.bg } else { (255, 255, 255) }, cb, 0.1));
                        p.rrect(rc.0, rc.1, rc.2, rc.3, 12.0, None, Some((cb, 1.5)));
                    } else {
                        self.incavo(p, rc, 12.0, self.premuto == Some(a));
                    }
                    p.text(t, rc.0 + 10.0, rc.1 + 8.0, rc.2 - 16.0, 22.0, 15.0, Weight::Bold, pal.text, Align::Left);
                    p.text(m, rc.0 + 10.0, rc.1 + 31.0, rc.2 - 14.0, 16.0, 11.5, Weight::Semibold, pal.muted, Align::Left);
                    p.text(mb, rc.0 + 10.0, rc.1 + 47.0, rc.2 - 14.0, 16.0, 11.5, Weight::Semibold, pal.muted, Align::Left);
                    self.colpo(rc, a, vista);
                }
            }
            Voce::Testo { campo, testo, segnaposto } => {
                let rc = (x, y, w, h);
                let attivo = self.campo == Some(*campo);
                if attivo {
                    self.pdf.campo_vis = Some((rc.1, rc.3));
                }
                self.incavo(p, rc, 12.0, attivo);
                let largo = rc.2 - 28.0;
                let mut vis = testo.clone();
                while !vis.is_empty() && p.measure(&vis, 16.0, Weight::Semibold) > largo - 4.0 {
                    vis.remove(0);
                }
                p.text(if testo.is_empty() { segnaposto } else { &vis }, rc.0 + 14.0, rc.1, largo, rc.3, 16.0, Weight::Semibold, if testo.is_empty() { pal.muted } else { pal.text }, Align::Left);
                if attivo {
                    let cx = rc.0 + 14.0 + if testo.is_empty() { 0.0 } else { p.measure(&vis, 16.0, Weight::Semibold) } + 1.0;
                    p.fill(cx, rc.1 + 12.0, 2.0, rc.3 - 24.0, pal.primary);
                }
                self.colpo(rc, Azione::Campo(*campo), vista);
            }
            Voce::Scelte { voci } => {
                for (i, (t, on, a)) in voci.iter().enumerate() {
                    let rc = (x - 6.0, y + i as f32 * 46.0, w + 12.0, 46.0);
                    if self.premuto == Some(*a) {
                        p.rrect_a(rc.0, rc.1, rc.2, rc.3, 10.0, pal.primary, 0.1);
                    }
                    if i > 0 {
                        p.fill_a(x, rc.1, w, 1.0, if scuro { (255, 255, 255) } else { pal.border }, if scuro { 0.06 } else { 1.0 });
                    }
                    p.text(t, x, rc.1, w - 40.0, rc.3, 15.0, if *on { Weight::Bold } else { Weight::Semibold }, pal.text, Align::Left);
                    if *on {
                        p.circle(x + w - 13.0, rc.1 + 23.0, 12.0, Some(c), None);
                        p.icon(I_CHECK, x + w - 21.0, rc.1 + 15.0, 16.0, (255, 255, 255));
                    } else {
                        p.circle(x + w - 13.0, rc.1 + 23.0, 11.0, None, Some((pal.muted, 1.5)));
                    }
                    self.colpo(rc, *a, vista);
                }
            }
            Voce::Nota(t) => {
                p.text_wrap(t, x, y, w, 13.0, Weight::Semibold, pal.muted, 18.0, 4);
            }
            Voce::Tinte => {
                let tw = (w - 30.0) / 4.0;
                for (i, tema) in TEMI.into_iter().take(TINTE).enumerate() {
                    let tx = x + i as f32 * (tw + 10.0);
                    let t = tema.tint();
                    let attivo = tema == self.tema;
                    p.rrect_vgrad(tx, y, tw, tw, 12.0, t.frame_hi, t.frame);
                    p.rrect(tx + tw * 0.14, y + tw * 0.56, tw * 0.72, tw * 0.3, 5.0, Some((255, 255, 255)), Some((t.line, 1.0)));
                    p.rrect_vgrad(tx + tw * 0.14, y + tw * 0.16, tw * 0.72, tw * 0.3, 5.0, (0xFF, 0x8F, 0x52), (0xB2, 0x3F, 0x73));
                    p.rrect(tx, y, tw, tw, 12.0, None, Some((if attivo { cb } else { pal.border }, if attivo { 3.0 } else { 1.0 })));
                    p.text(tinte::nome(tema), tx - 4.0, y + tw + 2.0, tw + 8.0, 20.0, 13.0, if attivo { Weight::Bold } else { Weight::Semibold }, if attivo { pal.text } else { pal.muted }, Align::Center);
                    self.colpo((tx, y, tw, tw + 22.0), Azione::Tema(i), vista);
                }
            }
            Voce::Temi => {
                for (i, tema) in TEMI.into_iter().enumerate().skip(TINTE) {
                    let rc = (x - 6.0, y + (i - TINTE) as f32 * 60.0, w + 12.0, 60.0);
                    let attivo = tema == self.tema;
                    let a = Azione::Tema(i);
                    if self.premuto == Some(a) {
                        p.rrect_a(rc.0, rc.1, rc.2, rc.3, 10.0, pal.primary, 0.1);
                    }
                    if i > TINTE {
                        p.fill_a(x, rc.1, w, 1.0, if scuro { (255, 255, 255) } else { pal.border }, if scuro { 0.06 } else { 1.0 });
                    }
                    let cy = rc.1 + 30.0;
                    let pa = tema.palette();
                    p.circle(x + 18.0, cy, 17.0, Some(pa.bg), Some((if attivo { cb } else { pa.border }, if attivo { 2.5 } else { 1.5 })));
                    p.disc_a(x + 18.0, cy, 9.0, pa.primary, 1.0);
                    let prima = p.swap_fonts(cedro::ui::gfx::Fonts::for_theme(tema));
                    let aw = p.measure("Àa", 22.0, Weight::Bold) + 8.0;
                    p.text(tema.name(), x + 46.0, cy - 22.0, w - 60.0 - aw, 24.0, 16.0, Weight::Bold, pal.text, Align::Left);
                    p.text(nome_carattere(tema), x + 46.0, cy + 1.0, w - 60.0 - aw, 20.0, 12.5, Weight::Regular, pal.muted, Align::Left);
                    p.text("Àa", x + w - aw, rc.1, aw, rc.3, 22.0, Weight::Bold, pal.text, Align::Right);
                    p.swap_fonts(prima);
                    self.colpo(rc, a, vista);
                }
            }
        }
    }

    fn pagina_sezione(&mut self, p: &mut Painter, w: f32, h: f32, k: usize) {
        let pal = self.pal();
        let s = &SEZ[k.min(SEZ.len() - 1)];
        let (c, cb) = (s.c, s.cb);
        // La barra: indietro all'elenco.
        self.bottone_icona(p, (4.0, 4.0, TOCCO, TOCCO), ic::ARROW_LEFT, Azione::Imp(ImpAz::Elenco));
        p.text("Impostazioni", 60.0, 0.0, w - 76.0, BARRA, 21.0, Weight::Semibold, pal.text, Align::Left);
        let (x, cw) = Self::colonna(w);
        let vista = (0.0, BARRA, w, h - BARRA - PIEDE);
        let prima = self.colpi.len();
        p.push_clip(vista.0, vista.1, vista.2, vista.3);
        self.pdf.campo_vis = None;
        let mut y = BARRA + 4.0 - self.scorri;
        // La testata della sezione.
        let (sotto, gruppi) = self.gruppi(k);
        self.inciso(p, x + 4.0 + 22.0, y + 26.0, 22.0, s.icona, c, cb);
        p.text(s.titolo, x + 62.0, y + 2.0, cw - 66.0, 28.0, 21.0, Weight::Bold, pal.text, Align::Left);
        p.text(sotto, x + 62.0, y + 30.0, cw - 66.0, 20.0, 13.0, Weight::Semibold, pal.muted, Align::Left);
        y += 64.0;
        let iw = cw - 2.0 * PAD;
        for gr in &gruppi {
            if !gr.titolo.is_empty() {
                p.text(&gr.titolo.to_uppercase(), x + 8.0, y, cw - 16.0, 26.0, 11.5, Weight::Bold, pal.muted, Align::Left);
                y += 28.0;
            }
            let alt: Vec<f32> = gr.voci.iter().map(|v| self.alt_voce(p, v, iw)).collect();
            let solo_nota = gr.voci.len() == 1 && matches!(gr.voci[0], Voce::Nota(_));
            let bh = alt.iter().sum::<f32>() + GAP * (alt.len().saturating_sub(1)) as f32 + 2.0 * PAD;
            if solo_nota {
                self.disegna_voce(p, &gr.voci[0], x + 8.0, y, cw - 16.0, alt[0], c, cb, vista);
                y += alt[0] + GAP;
                continue;
            }
            self.riquadro_imp(p, x, y, cw, bh);
            let mut ry = y + PAD;
            for (v, a) in gr.voci.iter().zip(&alt) {
                self.disegna_voce(p, v, x + PAD, ry, iw, *a, c, cb, vista);
                ry += a + GAP;
            }
            y += bh + GAP + 4.0;
        }
        p.pop_clip();
        let hits: Vec<_> = self.colpi.drain(prima..).filter_map(|(f, a)| match f { Forma::R(r) => super::intersezione(r, vista).map(|r| (Forma::R(r), a)), _ => Some((f, a)) }).collect();
        self.colpi.extend(hits);
        self.scorri_max = (y + 12.0 + self.scorri - (vista.1 + vista.3)).max(0.0);
        self.scorri = self.scorri.min(self.scorri_max);
        self.tieni_campo(vista);
        // Annulla e Salva, sempre in fondo.
        let fy = h - PIEDE + 12.0;
        let bw = (cw - 10.0) / 2.0;
        let ann = (x, fy, bw, 50.0);
        let sal = (x + bw + 10.0, fy, bw, 50.0);
        let a_ann = Azione::Imp(ImpAz::Annulla);
        let a_sal = Azione::Imp(ImpAz::Salva);
        if self.scuro() {
            p.rrect(ann.0, ann.1, ann.2, ann.3, 14.0, Some(mix(pal.bg, (255, 255, 255), if self.premuto == Some(a_ann) { 0.14 } else { 0.08 })), Some((pal.border, 1.0)));
        } else {
            p.rrect(ann.0, ann.1, ann.2, ann.3, 14.0, Some(if self.premuto == Some(a_ann) { pal.alt } else { pal.surface }), Some((pal.border, 1.0)));
        }
        p.text("Annulla", ann.0, ann.1, ann.2, ann.3, 16.0, Weight::Bold, pal.text, Align::Center);
        super::lucido(p, self.scuro(), sal.0, sal.1, sal.2, sal.3, 14.0, pal.primary, self.premuto == Some(a_sal));
        p.text("Salva", sal.0, sal.1, sal.2, sal.3, 16.0, Weight::Bold, pal.on_primary, Align::Center);
        self.colpi.push((Forma::R(ann), a_ann));
        self.colpi.push((Forma::R(sal), a_sal));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_ricerca_trova_senza_accenti_e_per_parole_interne() {
        assert_eq!(trovate(""), (0..SEZ.len()).collect::<Vec<_>>());
        assert_eq!(trovate("qualita"), vec![3]);
        assert_eq!(trovate("DPI"), vec![3]);
        assert_eq!(trovate("wi-fi"), vec![6]);
        assert!(trovate("referti").contains(&5));
        assert!(trovate("zzz").is_empty());
    }

    #[test]
    fn annulla_rimette_le_scelte_di_quando_si_e_aperta_la_sezione() {
        let mut app = App::new(ThemeId::Cedro);
        app.apri_impostazioni(Some(5));
        assert_eq!(app.sett.sez, Some(5));
        let (m, r, rete) = (app.modello, app.referto, app.rete);
        app.azione_imp(ImpAz::Livello(2));
        app.azione_imp(ImpAz::Referto);
        app.azione_imp(ImpAz::ReteGiro);
        assert_ne!((app.modello, app.referto, app.rete), (m, r, rete));
        assert!(matches!(app.azione_imp(ImpAz::Annulla), Effetto::SalvaTutto));
        assert_eq!((app.modello, app.referto, app.rete), (m, r, rete));
        assert_eq!(app.sett.sez, None);
        // Salva invece tiene.
        app.azione_imp(ImpAz::Sezione(5));
        app.azione_imp(ImpAz::Livello(0));
        app.azione_imp(ImpAz::Salva);
        assert_eq!(app.modello, 0);
    }
}
