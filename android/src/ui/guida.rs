//! La Guida del telefono: 23 capitoli in quattro gruppi, con la ricerca in alto (le parole trovate evidenziate),
//! e la pagina di ogni capitolo: «Apri …» che porta dove serve, la piccola dimostrazione «da → a», i passi,
//! «Buono a sapersi», i formati e le domande che si aprono. In fondo «Non trovi la risposta?» apre «Segnala un
//! problema». Stessa struttura della Guida del computer (0.72), testi rifatti per il telefono.

use std::time::Instant;

use cedro::ui::assets as ic;
use cedro::ui::gfx::{Align, Painter, Rgb, Weight};
use cedro::ui::theme::mix;

use super::casa::CasaAz;
use super::pdf::{Campo, Tasto};
use super::{App, Azione, Effetto, Forma, R, BARRA, TOCCO};

/// Un capitolo.
pub struct Cap {
    /// Il gruppo (indice in `GRUPPI`).
    pub g: u8,
    pub n: &'static str,
    pub s: &'static str,
    pub i: &'static str,
    /// Il colore chiaro e quello pieno dell'icona (gradiente dall'alto).
    pub c: (Rgb, Rgb),
    /// «Apri …»: il nome e dove porta.
    pub apri: Option<(&'static str, Apri)>,
    pub demo: Option<Demo>,
    pub passi: &'static [(&'static str, &'static str)],
    pub cons: &'static [(&'static str, &'static str)],
    pub fmt: &'static [(&'static str, &'static [&'static str])],
    pub dom: &'static [(&'static str, &'static str)],
}

/// La piccola dimostrazione: il file di partenza, il verbo, il file che nasce.
pub struct Demo {
    pub da: &'static str,
    pub da_tipo: &'static str,
    pub verbo: &'static str,
    pub a: &'static str,
    pub a_tipo: &'static str,
    pub nota: &'static str,
}

/// Dove porta «Apri …».
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Apri {
    /// Una voce della barra in basso (0 Inizio, 1 Converti, 2 PDF, 3 Trascrivi, 4 Video, 5 Firma).
    Nav(usize),
    Lavori,
    /// Il banco di Cedro 4 Labs.
    Banco,
    /// Un'attività del banco, come la sua tessera (0 Vetrini, 1 Dati e piastre, 2 Elettroforesi, 3 Citometria,
    /// 4 Sequenze, 5 Detta, 6 Foto, 7 Togli i nomi).
    Attivita(u8),
    Impostazioni,
}

pub const GRUPPI: [&str; 4] = ["Per cominciare", "Cedro", "Cedro 4 Labs", "Il resto"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GuiAz {
    /// Apre un capitolo.
    Cap(u8),
    /// Dal capitolo torna all'elenco.
    Lista,
    /// «Apri …» del capitolo aperto.
    Apri,
    /// Apre o chiude una domanda.
    Faq(u8),
    /// Svuota la ricerca.
    Svuota,
}

/// Lo stato della Guida: il capitolo aperto, la ricerca, la domanda aperta.
#[derive(Default)]
pub struct StatoGuida {
    pub cap: Option<usize>,
    pub cerca: String,
    pub faq: Option<usize>,
    /// Quando è partita la dimostrazione del capitolo (due giri, poi resta ferma).
    demo: Option<Instant>,
    /// Dove era l'elenco: tornando dal capitolo si ritrova lì.
    scorri_lista: f32,
    /// «Apri X» dal capitolo: col tasto indietro si torna lì (capitolo, ricerca, posizione dell'elenco).
    pub(super) ritorno: Option<(usize, String, f32)>,
}

/// I colori della Guida, dal tema: scura sulle tinte scure, chiara su Carta e sui temi chiari.
struct Toni {
    ink: Rgb,
    muto: Rgb,
    sotto: Rgb,
    box_su: Rgb,
    box_giu: Rgb,
    bordo: Rgb,
    campo: Rgb,
    demo: Rgb,
    chip: Rgb,
    chip_ink: Rgb,
    scuro: bool,
}

const BIANCO: Rgb = (255, 255, 255);
const NERO: Rgb = (0, 0, 0);
/// L'evidenziatore delle parole cercate.
const EVIDENZIA: Rgb = (0xFF, 0xD8, 0x6B);
const I_SU: &str = "M6 15l6-6 6 6";
const I_X: &str = "M6 6l12 12M18 6 6 18";

/// Minuscole e senza accenti: «Città» trova «citta».
fn piano(s: &str) -> Vec<char> {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ä' | 'ã' => 'a',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ò' | 'ó' | 'ô' | 'ö' | 'õ' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            'ß' => 's',
            c => c,
        })
        .collect()
}

/// Dove sta `q` in `s` (in caratteri), senza badare a maiuscole e accenti.
fn trova_in(s: &str, q: &[char]) -> Option<(usize, usize)> {
    if q.is_empty() {
        return None;
    }
    let t = piano(s);
    // `to_lowercase` di rado cambia il numero dei caratteri: in quel caso niente evidenziatore.
    if t.len() != s.chars().count() {
        return None;
    }
    (0..t.len().saturating_sub(q.len() - 1)).find(|&i| t[i..i + q.len()] == *q).map(|i| (i, q.len()))
}

/// Il capitolo contiene la ricerca? Si cerca nei testi tradotti, quelli che si leggono, e anche in quelli
/// italiani: la ricerca non dipende dalla lingua scelta e le parole di Cedro («vetrino», «gate») valgono sempre.
fn contiene(c: &Cap, q: &[char]) -> bool {
    if q.is_empty() {
        return true;
    }
    let mut tutto: Vec<String> = Vec::new();
    let mut metti = |s: &str| {
        let t = cedro::i18n::tr_string(s);
        if t != s {
            tutto.push(t);
        }
        tutto.push(s.to_string());
    };
    metti(c.n);
    metti(c.s);
    for (a, b) in c.passi.iter().chain(c.cons).chain(c.dom) {
        metti(a);
        metti(b);
    }
    for (_, v) in c.fmt {
        v.iter().for_each(|s| metti(s));
    }
    let t = piano(&tutto.join(" "));
    t.windows(q.len()).any(|w| w == q)
}

/// I capitoli che la ricerca trova, gruppo per gruppo.
pub fn trovati(cerca: &str) -> Vec<usize> {
    let q = piano(cerca.trim());
    (0..CAPITOLI.len()).filter(|&k| contiene(&CAPITOLI[k], &q)).collect()
}

impl App {
    fn toni_guida(&self) -> Toni {
        let pal = self.pal();
        if self.scuro() {
            let bg = pal.bg;
            Toni {
                ink: pal.text,
                muto: pal.muted,
                sotto: mix(pal.muted, pal.text, 0.35),
                box_su: mix(bg, BIANCO, 0.075),
                box_giu: mix(bg, BIANCO, 0.045),
                bordo: mix(bg, BIANCO, 0.13),
                campo: mix(bg, BIANCO, 0.065),
                demo: mix(bg, NERO, 0.2),
                chip: mix(bg, BIANCO, 0.065),
                chip_ink: mix(pal.text, bg, 0.12),
                scuro: true,
            }
        } else {
            Toni {
                ink: pal.text,
                muto: pal.muted,
                sotto: pal.muted,
                box_su: pal.surface,
                box_giu: pal.surface,
                bordo: mix(pal.border, pal.surface, 0.3),
                campo: pal.surface,
                demo: mix(pal.bg, BIANCO, 0.55),
                chip: mix(pal.bg, pal.surface, 0.4),
                chip_ink: mix(pal.text, pal.muted, 0.3),
                scuro: false,
            }
        }
    }

    pub(super) fn apri_guida(&mut self) {
        self.casa.guida = true;
        self.sopra = None;
        self.gui.cap = None;
        self.gui.faq = None;
        self.gui.cerca.clear();
        self.scorri = 0.0;
    }

    /// Tornando indietro da dove ha portato «Apri X»: si riapre il capitolo. Falso se non si veniva dalla Guida.
    pub(super) fn torna_alla_guida(&mut self) -> bool {
        let Some((k, cerca, lista)) = self.gui.ritorno.take() else { return false };
        self.banco = None;
        self.casa_aperta = true;
        self.apri_guida();
        self.gui.cerca = cerca;
        self.gui.scorri_lista = lista;
        self.gui.cap = Some(k);
        true
    }

    /// Il tasto indietro (e la freccia) dentro un capitolo: torna all'elenco. Falso se non c'era un capitolo.
    pub(super) fn indietro_guida(&mut self) -> bool {
        if !self.casa.guida || self.gui.cap.take().is_none() {
            return false;
        }
        self.gui.faq = None;
        self.scorri = self.gui.scorri_lista;
        true
    }

    pub(super) fn azione_guida(&mut self, az: GuiAz) -> Effetto {
        match az {
            GuiAz::Cap(k) => {
                self.gui.scorri_lista = self.scorri;
                self.gui.cap = Some((k as usize).min(CAPITOLI.len() - 1));
                self.gui.faq = None;
                self.gui.demo = Some(Instant::now());
                self.scorri = 0.0;
            }
            GuiAz::Lista => {
                self.indietro_guida();
            }
            GuiAz::Faq(i) => {
                let i = i as usize;
                self.gui.faq = if self.gui.faq == Some(i) { None } else { Some(i) };
            }
            GuiAz::Svuota => {
                self.gui.cerca.clear();
                self.scorri = 0.0;
            }
            GuiAz::Apri => {
                let Some(k) = self.gui.cap else { return Effetto::Niente };
                let Some((_, dove)) = CAPITOLI[k].apri else { return Effetto::Niente };
                let ritorno = (k, std::mem::take(&mut self.gui.cerca), self.gui.scorri_lista);
                self.gui.cap = None;
                self.casa.guida = false;
                self.sett.da = false;
                let e = match dove {
                    Apri::Nav(i) => self.azione_casa(CasaAz::Nav(i)),
                    Apri::Lavori => self.azione_casa(CasaAz::Lavori),
                    Apri::Banco => self.azione_banco(super::banco::BanAz::Apri),
                    Apri::Attivita(t) => {
                        let _ = self.azione_banco(super::banco::BanAz::Apri);
                        self.azione_banco(super::banco::BanAz::Tessera(t))
                    }
                    // Le Impostazioni hanno già il loro indietro.
                    Apri::Impostazioni => return self.apri_impostazioni(None),
                };
                self.gui.ritorno = Some(ritorno);
                return e;
            }
        }
        Effetto::Ridisegna
    }

    /// Le schermate di prova sul computer (`examples/vista_guida.rs`).
    #[doc(hidden)]
    pub fn vista_guida(&mut self, cap: Option<usize>, cerca: &str, faq: Option<usize>, scorri: f32) {
        self.apri_guida();
        self.gui.cerca = cerca.to_string();
        if let Some(k) = cap {
            self.azione_guida(GuiAz::Cap(k as u8));
        }
        self.gui.faq = faq;
        self.scorri = scorri;
    }

    pub(super) fn tasto_guida(&mut self, t: Tasto) -> Effetto {
        match t {
            Tasto::Invio => self.campo = None,
            Tasto::Canc => {
                self.gui.cerca.pop();
            }
            Tasto::Car(c) if !c.is_control() && self.gui.cerca.chars().count() < 40 => self.gui.cerca.push(c),
            _ => {}
        }
        self.scorri = 0.0;
        Effetto::Ridisegna
    }

    // ------------------------------------------------------------------ disegno

    /// La Guida a tutto schermo: l'elenco o il capitolo aperto.
    pub(super) fn pagina_guida(&mut self, p: &mut Painter, w: f32, h: f32) {
        let t = self.toni_guida();
        // La testata: la freccia (all'elenco o fuori) e «Guida».
        let indietro = if self.gui.cap.is_some() { Azione::Gui(GuiAz::Lista) } else { Azione::Casa(CasaAz::Indietro) };
        self.bottone_icona(p, (4.0, 4.0, TOCCO, TOCCO), ic::ARROW_LEFT, indietro);
        p.text("Guida", 60.0, 0.0, w - 72.0, BARRA, 21.0, Weight::Semibold, t.ink, Align::Left);
        let (x, cw) = (14.0, w - 28.0);
        let mut alto = BARRA;
        if self.gui.cap.is_none() {
            self.ricerca_guida(p, (x, BARRA + 2.0, cw, 46.0), &t);
            alto = BARRA + 56.0;
        }
        let vista = (0.0, alto, w, h - alto);
        p.push_clip(vista.0, vista.1, vista.2, vista.3);
        let y0 = alto + 4.0 - self.scorri;
        let fine = match self.gui.cap {
            Some(k) => self.capitolo(p, k, x, y0, cw, vista, &t),
            None => self.elenco_guida(p, x, y0, cw, vista, &t),
        };
        p.pop_clip();
        self.scorri_max = (fine + 24.0 + self.scorri - h).max(0.0);
        self.scorri = self.scorri.min(self.scorri_max);
    }

    fn ricerca_guida(&mut self, p: &mut Painter, rc: R, t: &Toni) {
        let pal = self.pal();
        let attivo = self.campo == Some(Campo::CercaGuida);
        p.rrect(rc.0, rc.1, rc.2, rc.3, 14.0, Some(t.campo), Some((if attivo { pal.primary } else { t.bordo }, if attivo { 1.5 } else { 1.0 })));
        if t.scuro {
            p.fill_a(rc.0 + 9.0, rc.1 + 1.0, rc.2 - 18.0, 2.0, NERO, 0.3);
        }
        p.icon(I_FIND, rc.0 + 13.0, rc.1 + (rc.3 - 20.0) / 2.0, 20.0, t.muto);
        let cerca = self.gui.cerca.clone();
        let tx = rc.0 + 42.0;
        let tw = rc.2 - 42.0 - if cerca.is_empty() { 12.0 } else { 44.0 };
        if cerca.is_empty() {
            p.text("Cerca: vetrino, word, gate…", tx, rc.1, tw, rc.3, 14.5, Weight::Regular, t.muto, Align::Left);
        } else {
            p.text(&cedro::i18n::lit(&cerca), tx, rc.1, tw, rc.3, 14.5, Weight::Semibold, t.ink, Align::Left);
        }
        if attivo {
            let cx = tx + if cerca.is_empty() { 0.0 } else { p.measure(&cedro::i18n::lit(&cerca), 14.5, Weight::Semibold).min(tw) } + 1.0;
            p.fill(cx, rc.1 + 12.0, 2.0, rc.3 - 24.0, pal.primary);
        }
        self.colpi.push((Forma::R(rc), Azione::Campo(Campo::CercaGuida)));
        if !cerca.is_empty() {
            let b = (rc.0 + rc.2 - 44.0, rc.1 + (rc.3 - 44.0) / 2.0, 44.0, 44.0);
            p.circle(b.0 + 22.0, b.1 + 22.0, 13.0, Some(mix(t.campo, t.ink, 0.12)), None);
            p.icon(I_X, b.0 + 14.0, b.1 + 14.0, 16.0, t.ink);
            self.colpi.push((Forma::R(b), Azione::Gui(GuiAz::Svuota)));
        }
    }

    /// Il riquadro dei gruppi: gradiente leggero, bordo, ombra morbida.
    fn scatola(&self, p: &mut Painter, x: f32, y: f32, w: f32, h: f32, r: f32, t: &Toni) {
        p.shadow_pieno(x, y, w, h, r, 10.0, if t.scuro { 0.35 } else { 0.12 }, 4.0);
        p.rrect_vgrad(x, y, w, h, r, t.box_su, t.box_giu);
        p.rrect_line(x, y, w, h, r, t.bordo, 1.0, 1.0, None);
        if t.scuro {
            // Il filo di luce in alto.
            p.fill_a(x + r, y + 1.0, w - 2.0 * r, 1.0, BIANCO, 0.05);
        }
    }

    /// La piastrella del capitolo: gradiente col suo colore e l'icona bianca.
    fn icona_cap(p: &mut Painter, x: f32, y: f32, s: f32, c: &Cap) {
        let r = (s * 0.29).round();
        p.shadow_pieno(x, y, s, s, r, 5.0, 0.3, 2.5);
        p.rrect_vgrad(x, y, s, s, r, c.c.0, c.c.1);
        p.rrect_line(x, y, s, s, r, BIANCO, 1.0, 0.22, None);
        let k = (s * 0.56).round();
        p.icon(c.i, x + (s - k) / 2.0, y + (s - k) / 2.0, k, BIANCO);
    }

    /// Testo a capo con le parole cercate evidenziate. Restituisce l'altezza.
    #[allow(clippy::too_many_arguments)]
    fn testo_cercato(&self, p: &mut Painter, s: &str, x: f32, y: f32, w: f32, size: f32, peso: Weight, c: Rgb, lh: f32, max: usize) -> f32 {
        let q = piano(self.gui.cerca.trim());
        if q.is_empty() {
            return p.text_wrap(s, x, y, w, size, peso, c, lh, max);
        }
        let tradotto = cedro::i18n::tr_string(s);
        let righe = p.wrap_lines(&cedro::i18n::lit(&tradotto), size, peso, w, max);
        let passo = p.wrap_height("x", size, peso, w, lh, 1);
        for (i, riga) in righe.iter().enumerate() {
            let ry = y + i as f32 * passo;
            if let Some((da, n)) = trova_in(riga, &q) {
                let prima: String = riga.chars().take(da).collect();
                let pezzo: String = riga.chars().skip(da).take(n).collect();
                let px = x + p.measure(&cedro::i18n::lit(&prima), size, peso);
                let pw = p.measure(&cedro::i18n::lit(&pezzo), size, peso);
                let hh = size * 1.3;
                p.rrect(px - 1.0, ry + (passo - hh) / 2.0, pw + 2.0, hh, 3.0, Some(EVIDENZIA), None);
                // Sopra l'evidenziatore la parola scura, anche sulle tinte scure.
                p.text(&cedro::i18n::lit(&prima), x, ry, px - x + 4.0, passo, size, peso, c, Align::Left);
                p.text(&cedro::i18n::lit(&pezzo), px, ry, pw + 4.0, passo, size, peso, (0x1F, 0x15, 0x30), Align::Left);
                let resto: String = riga.chars().skip(da + n).collect();
                p.text(&cedro::i18n::lit(&resto), px + pw, ry, (x + w - px - pw).max(1.0) + 4.0, passo, size, peso, c, Align::Left);
            } else {
                p.text(&cedro::i18n::lit(riga), x, ry, w + 4.0, passo, size, peso, c, Align::Left);
            }
        }
        righe.len() as f32 * passo
    }

    fn elenco_guida(&mut self, p: &mut Painter, x: f32, y0: f32, cw: f32, vista: R, t: &Toni) -> f32 {
        let mut y = y0;
        let scelti = trovati(&self.gui.cerca);
        if scelti.is_empty() {
            let msg = cedro::i18n::tr_string(&format!("Niente trovato per «{}». Prova con un'altra parola, o segnalalo qui sotto.", cedro::i18n::lit(self.gui.cerca.trim())));
            y += p.text_wrap(&cedro::i18n::lit(&msg), x + 6.0, y + 16.0, cw - 12.0, 14.0, Weight::Regular, t.sotto, 20.0, 4) + 24.0;
        }
        for (g, nome) in GRUPPI.iter().enumerate() {
            let caps: Vec<usize> = scelti.iter().copied().filter(|&k| CAPITOLI[k].g as usize == g).collect();
            if caps.is_empty() {
                continue;
            }
            let titolo = cedro::i18n::tr_string(nome).to_uppercase();
            p.text(&cedro::i18n::lit(&titolo), x + 4.0, y + 10.0, cw - 8.0, 20.0, 12.5, Weight::Bold, t.muto, Align::Left);
            y += 10.0 + 20.0 + 6.0;
            // Prima le altezze (il riquadro va disegnato sotto le righe).
            let tw = cw - 24.0 - 38.0 - 11.0 - 18.0 - 11.0;
            let alte: Vec<f32> = caps
                .iter()
                .map(|&k| {
                    let c = &CAPITOLI[k];
                    let hs = p.wrap_height(c.s, 12.5, Weight::Regular, tw, 16.5, 2);
                    (20.0 + 2.0 + hs).max(38.0) + 20.0
                })
                .collect();
            let tot: f32 = alte.iter().sum();
            self.scatola(p, x, y, cw, tot, 18.0, t);
            let mut ry = y;
            for (n, &k) in caps.iter().enumerate() {
                let c = &CAPITOLI[k];
                let rh = alte[n];
                let az = Azione::Gui(GuiAz::Cap(k as u8));
                if self.premuto == Some(az) {
                    p.rrect_a(x + 2.0, ry + 2.0, cw - 4.0, rh - 4.0, 16.0, t.ink, 0.07);
                }
                if n > 0 {
                    p.fill(x + 12.0, ry, cw - 24.0, 1.0, t.bordo);
                }
                Self::icona_cap(p, x + 12.0, ry + (rh - 38.0) / 2.0, 38.0, c);
                let tx = x + 12.0 + 38.0 + 11.0;
                let corpo = 20.0 + 2.0 + (rh - 20.0 - 22.0);
                let ty = ry + (rh - corpo) / 2.0;
                self.testo_cercato(p, c.n, tx, ty, tw, 15.0, Weight::Bold, t.ink, 20.0, 1);
                self.testo_cercato(p, c.s, tx, ty + 22.0, tw, 12.5, Weight::Regular, t.sotto, 16.5, 2);
                p.icon(I_RIGHT, x + cw - 12.0 - 18.0, ry + (rh - 18.0) / 2.0, 18.0, t.muto);
                self.colpo((x, ry, cw, rh), az, vista);
                ry += rh;
            }
            y += tot + 4.0;
        }
        y += 14.0;
        y + self.riquadro_segnala(p, x, y, cw, vista, t)
    }

    /// «Non trovi la risposta?»: apre «Segnala un problema».
    fn riquadro_segnala(&mut self, p: &mut Painter, x: f32, y: f32, cw: f32, vista: R, t: &Toni) -> f32 {
        let h = 62.0;
        let az = Azione::Seg(super::segnala::SegAz::Apri);
        p.shadow_pieno(x, y, cw, h, 16.0, 8.0, if t.scuro { 0.3 } else { 0.1 }, 3.0);
        p.rrect(x, y, cw, h, 16.0, Some(if self.premuto == Some(az) { mix(t.box_su, t.ink, 0.06) } else { t.box_su }), Some((t.bordo, 1.0)));
        let (ix, iy) = (x + 12.0, y + 11.0);
        p.glow(ix + 20.0, iy + 30.0, 26.0, super::segnala::CORALLO, 0.25);
        p.rrect_vgrad(ix, iy, 40.0, 40.0, 12.0, super::segnala::CORALLO_CHIARO, super::segnala::CORALLO);
        p.rrect_line(ix, iy, 40.0, 40.0, 12.0, BIANCO, 1.0, 0.25, None);
        p.icon(super::segnala::ICONA, ix + 8.0, iy + 8.0, 24.0, BIANCO);
        let tx = ix + 40.0 + 10.0;
        let tw = cw - (tx - x) - 36.0;
        p.text("Non trovi la risposta?", tx, y + 11.0, tw, 20.0, 14.5, Weight::Bold, t.ink, Align::Left);
        p.text("Segnala un problema o fai una domanda", tx, y + 31.0, tw, 18.0, 12.5, Weight::Regular, t.sotto, Align::Left);
        p.icon(I_RIGHT, x + cw - 30.0, y + (h - 18.0) / 2.0, 18.0, t.muto);
        self.colpo((x, y, cw, h), az, vista);
        h
    }

    /// La pagina di un capitolo. Restituisce dove finisce.
    #[allow(clippy::too_many_arguments)]
    fn capitolo(&mut self, p: &mut Painter, k: usize, x: f32, y0: f32, cw: f32, vista: R, t: &Toni) -> f32 {
        let c = &CAPITOLI[k];
        let mut y = y0 + 4.0;
        // La testata: icona grande, titolo e riassunto.
        let tw = cw - 8.0 - 54.0 - 12.0;
        let ht = p.wrap_height(c.n, 22.0, Weight::Bold, tw, 26.0, 3);
        let hs = p.wrap_height(c.s, 13.5, Weight::Regular, tw, 18.5, 6);
        let hh = (ht + 3.0 + hs).max(54.0);
        Self::icona_cap(p, x + 4.0, y + (hh - 54.0) / 2.0, 54.0, c);
        let tx = x + 4.0 + 54.0 + 12.0;
        let ty = y + (hh - ht - 3.0 - hs) / 2.0;
        p.text_wrap(c.n, tx, ty, tw, 22.0, Weight::Bold, t.ink, 26.0, 3);
        p.text_wrap(c.s, tx, ty + ht + 3.0, tw, 13.5, Weight::Regular, t.sotto, 18.5, 6);
        y += hh + 14.0;
        // «Apri …».
        if let Some((nome, _)) = c.apri {
            let az = Azione::Gui(GuiAz::Apri);
            let prem = self.premuto == Some(az);
            let (su, giu) = if prem { (mix(c.c.0, c.c.1, 0.5), mix(c.c.1, NERO, 0.12)) } else { c.c };
            p.shadow_pieno(x, y, cw, 48.0, 14.0, 10.0, 0.3, 5.0);
            p.rrect_vgrad(x, y, cw, 48.0, 14.0, su, giu);
            p.rrect_line(x, y, cw, 48.0, 14.0, BIANCO, 1.0, 0.25, None);
            // Il modello intero, come sul computer: in tedesco il verbo va in fondo («Start öffnen»).
            let testo = cedro::i18n::tr_string(&format!("Apri {nome}"));
            let lw = p.measure(&cedro::i18n::lit(&testo), 15.5, Weight::Bold).min(cw - 60.0);
            let lx = x + (cw - lw - 27.0) / 2.0;
            p.icon(I_EXT, lx, y + 14.5, 19.0, BIANCO);
            p.text(&cedro::i18n::lit(&testo), lx + 27.0, y, lw + 2.0, 48.0, 15.5, Weight::Bold, BIANCO, Align::Left);
            self.colpo((x, y, cw, 48.0), az, vista);
            y += 48.0 + 12.0;
        }
        if let Some(d) = &c.demo {
            y += self.demo_guida(p, d, c, x, y, cw, t) + 12.0;
        }
        let sezione = |p: &mut Painter, y: f32, nome: &str| -> f32 {
            p.text(nome, x + 4.0, y, cw - 8.0, 22.0, 13.0, Weight::Bold, t.sotto, Align::Left);
            28.0
        };
        // Come si fa: i passi numerati.
        if !c.passi.is_empty() {
            y += sezione(p, y, "Come si fa");
            y += self.righe_cap(p, c, c.passi, true, x, y, cw, t) + 12.0;
        }
        if !c.cons.is_empty() {
            y += sezione(p, y, "Buono a sapersi");
            y += self.righe_cap(p, c, c.cons, false, x, y, cw, t) + 12.0;
        }
        if !c.fmt.is_empty() {
            y += sezione(p, y, "Formati");
            y += self.formati(p, c, x, y, cw, t) + 12.0;
        }
        if !c.dom.is_empty() {
            y += sezione(p, y, "Domande");
            y += self.domande(p, c, x, y, cw, vista, t) + 12.0;
        }
        y += 2.0;
        y + self.riquadro_segnala(p, x, y, cw, vista, t)
    }

    /// La dimostrazione: il file di partenza, la freccia col verbo, il file che nasce (compaiono uno dopo l'altro,
    /// due volte, poi restano). Restituisce l'altezza.
    #[allow(clippy::too_many_arguments)]
    fn demo_guida(&mut self, p: &mut Painter, d: &Demo, c: &Cap, x: f32, y: f32, cw: f32, t: &Toni) -> f32 {
        let giro = 4.2f32;
        let tempo = self.gui.demo.map(|t0| t0.elapsed().as_secs_f32()).unwrap_or(f32::MAX);
        let fermo = self.anim.calmo || tempo >= 2.0 * giro;
        let f = if fermo { 1.0 } else { (tempo % giro) / giro };
        if !fermo {
            self.pdf.ridisegna = true;
        }
        let rampa = |a: f32, b: f32| ((f - a) / (b - a)).clamp(0.0, 1.0);
        let (fa, fb) = (rampa(0.30, 0.45), rampa(0.55, 0.70));
        let iw = cw - 24.0;
        let col = (iw - 64.0 - 12.0) / 2.0;
        let hn = p.wrap_height(d.nota, 12.5, Weight::Regular, iw, 17.0, 5);
        let alto_file = 8.0 + 18.0 + 5.0 + 16.0 * 2.0 + 8.0;
        let h = 14.0 + alto_file + 9.0 + hn + 12.0;
        p.rrect(x, y, cw, h, 16.0, Some(t.demo), Some((t.bordo, 1.0)));
        let ry = y + 14.0;
        let file = |p: &mut Painter, fx: f32, nome: &str, tipo: &str, tinta: (Rgb, Rgb), a: f32, scala: f32| {
            let (w, hh) = (col * scala, alto_file * scala);
            let (ox, oy) = (fx + (col - w) / 2.0, ry + (alto_file - hh) / 2.0);
            p.rrect_a(ox, oy, w, hh, 12.0, t.campo, a);
            p.rrect_line(ox, oy, w, hh, 12.0, t.bordo, 1.0, a, None);
            let tx = ox + (w - 46.0) / 2.0;
            if a > 0.01 {
                if tinta.0 == tinta.1 {
                    p.rrect_a(tx, oy + 8.0, 46.0, 18.0, 6.0, tinta.0, a);
                } else {
                    p.rrect_vgrad(tx, oy + 8.0, 46.0, 18.0, 6.0, mix(tinta.0, t.demo, 1.0 - a), mix(tinta.1, t.demo, 1.0 - a));
                }
                p.text(&cedro::i18n::lit(tipo), tx, oy + 8.0, 46.0, 18.0, 12.0, Weight::Bold, mix(t.demo, BIANCO, a), Align::Center);
                let ink = mix(t.demo, t.chip_ink, a);
                let righe = p.wrap_lines(&cedro::i18n::lit(nome), 12.0, Weight::Regular, w - 12.0, 2);
                for (i, r) in righe.iter().enumerate() {
                    p.text(&cedro::i18n::lit(r), ox + 6.0, oy + 8.0 + 18.0 + 5.0 + i as f32 * 16.0, w - 12.0, 16.0, 12.0, Weight::Regular, ink, Align::Center);
                }
            }
        };
        let grigio = (0x55, 0x65, 0x7A);
        file(p, x + 12.0, d.da, d.da_tipo, (grigio, grigio), 1.0, 1.0);
        // La freccia col verbo, che arriva da sinistra.
        let vx = x + 12.0 + col + 6.0 - 8.0 * (1.0 - fa);
        if fa > 0.01 {
            let ink = mix(t.demo, t.sotto, fa);
            p.icon(I_RIGHT, vx + 22.0, ry + alto_file / 2.0 - 16.0, 20.0, ink);
            p.text(d.verbo, vx, ry + alto_file / 2.0 + 4.0, 64.0, 16.0, 11.0, Weight::Bold, ink, Align::Center);
        }
        file(p, x + 12.0 + col + 6.0 + 64.0 + 6.0, d.a, d.a_tipo, c.c, fb, 0.9 + 0.1 * fb);
        p.text_wrap(d.nota, x + 12.0, ry + alto_file + 9.0, iw, 12.5, Weight::Regular, t.sotto, 17.0, 5);
        h
    }

    /// I passi numerati o i consigli con la lampadina, in un riquadro. Restituisce l'altezza.
    #[allow(clippy::too_many_arguments)]
    fn righe_cap(&mut self, p: &mut Painter, c: &Cap, righe: &[(&str, &str)], numeri: bool, x: f32, y: f32, cw: f32, t: &Toni) -> f32 {
        let tx = x + 12.0 + 26.0 + 10.0;
        let tw = cw - (tx - x) - 12.0;
        let alte: Vec<(f32, f32)> = righe.iter().map(|(a, b)| (p.wrap_height(a, 14.5, Weight::Bold, tw, 19.0, 3), p.wrap_height(b, 13.0, Weight::Regular, tw, 18.0, 8))).collect();
        let tot: f32 = alte.iter().map(|(a, b)| 10.0 + a + 3.0 + b + 10.0).sum();
        self.scatola(p, x, y, cw, tot, 18.0, t);
        let mut ry = y;
        for (i, ((a, b), (ha, hb))) in righe.iter().zip(&alte).enumerate() {
            if i > 0 {
                p.fill(x + 12.0, ry, cw - 24.0, 1.0, t.bordo);
            }
            let (cx, cy) = (x + 12.0, ry + 10.0 + (ha.min(19.0) - 26.0) / 2.0);
            if numeri {
                p.rrect_vgrad(cx, cy, 26.0, 26.0, 13.0, c.c.0, c.c.1);
                p.text(&(i + 1).to_string(), cx, cy, 26.0, 26.0, 13.0, Weight::Bold, BIANCO, Align::Center);
            } else {
                let (fondo, lampada) = if t.scuro { ((0x3A, 0x2E, 0x1A), (0xFB, 0xBF, 0x24)) } else { ((0xFD, 0xF0, 0xCF), (0xB4, 0x6A, 0x05)) };
                p.circle(cx + 13.0, cy + 13.0, 13.0, Some(fondo), None);
                p.icon(I_BULB, cx + 5.5, cy + 5.5, 15.0, lampada);
            }
            self.testo_cercato(p, a, tx, ry + 10.0, tw, 14.5, Weight::Bold, t.ink, 19.0, 3);
            self.testo_cercato(p, b, tx, ry + 10.0 + ha + 3.0, tw, 13.0, Weight::Regular, t.sotto, 18.0, 8);
            ry += 10.0 + ha + 3.0 + hb + 10.0;
        }
        tot
    }

    /// I formati, a gettoni, gruppo per gruppo. Restituisce l'altezza.
    fn formati(&mut self, p: &mut Painter, c: &Cap, x: f32, y: f32, cw: f32, t: &Toni) -> f32 {
        // Prima si misura, poi il riquadro, poi i gettoni.
        let mut posti: Vec<(f32, f32, f32, &str)> = Vec::new();
        let mut titoli: Vec<(f32, &str)> = Vec::new();
        let mut ry = y + 10.0;
        for (i, (nome, v)) in c.fmt.iter().enumerate() {
            if i > 0 {
                ry += 6.0;
            }
            titoli.push((ry, nome));
            ry += 18.0 + 4.0;
            let mut gx = x + 12.0;
            for s in v.iter() {
                let gw = p.measure(&cedro::i18n::lit(s), 12.0, Weight::Bold) + 14.0;
                if gx + gw > x + cw - 12.0 && gx > x + 12.0 {
                    gx = x + 12.0;
                    ry += 22.0 + 5.0;
                }
                posti.push((gx, ry, gw, s));
                gx += gw + 5.0;
            }
            ry += 22.0;
        }
        let h = ry + 10.0 - y;
        self.scatola(p, x, y, cw, h, 18.0, t);
        for (ty, nome) in titoli {
            p.text(nome, x + 12.0, ty, cw - 24.0, 18.0, 12.0, Weight::Bold, t.muto, Align::Left);
        }
        for (gx, gy, gw, s) in posti {
            p.rrect(gx, gy, gw, 22.0, 7.0, Some(t.chip), Some((t.bordo, 1.0)));
            let q = piano(self.gui.cerca.trim());
            let trovato = !q.is_empty() && trova_in(s, &q).is_some();
            if trovato {
                p.rrect(gx + 2.0, gy + 2.0, gw - 4.0, 18.0, 5.0, Some(EVIDENZIA), None);
            }
            p.text(&cedro::i18n::lit(s), gx, gy, gw, 22.0, 12.0, Weight::Bold, if trovato { (0x1F, 0x15, 0x30) } else { t.chip_ink }, Align::Center);
        }
        h
    }

    /// Le domande: si aprono e si chiudono col tocco. Restituisce l'altezza.
    #[allow(clippy::too_many_arguments)]
    fn domande(&mut self, p: &mut Painter, c: &Cap, x: f32, y: f32, cw: f32, vista: R, t: &Toni) -> f32 {
        let tw = cw - 24.0 - 26.0;
        let righe: Vec<(f32, f32)> = c.dom.iter().enumerate().map(|(i, (d, r))| {
            let hd = p.wrap_height(d, 14.0, Weight::Bold, tw, 19.0, 3);
            let hr = if self.gui.faq == Some(i) { p.wrap_height(r, 13.0, Weight::Regular, cw - 24.0, 18.0, 10) + 11.0 } else { 0.0 };
            (hd, hr)
        }).collect();
        let tot: f32 = righe.iter().map(|(a, b)| 11.0 + a + 11.0 + b).sum();
        self.scatola(p, x, y, cw, tot, 18.0, t);
        let mut ry = y;
        for (i, ((d, r), (hd, hr))) in c.dom.iter().zip(&righe).enumerate() {
            let aperta = self.gui.faq == Some(i);
            let az = Azione::Gui(GuiAz::Faq(i as u8));
            if i > 0 {
                p.fill(x + 12.0, ry, cw - 24.0, 1.0, t.bordo);
            }
            if self.premuto == Some(az) {
                p.rrect_a(x + 2.0, ry + 2.0, cw - 4.0, 11.0 + hd + 11.0 - 4.0, 14.0, t.ink, 0.07);
            }
            self.testo_cercato(p, d, x + 12.0, ry + 11.0, tw, 14.0, Weight::Bold, t.ink, 19.0, 3);
            p.icon(if aperta { I_SU } else { I_DN }, x + cw - 12.0 - 20.0, ry + 11.0 + (hd.min(19.0) - 20.0) / 2.0, 20.0, t.muto);
            self.colpo((x, ry, cw, 11.0 + hd + 11.0), az, vista);
            if aperta {
                self.testo_cercato(p, r, x + 12.0, ry + 11.0 + hd + 6.0, cw - 24.0, 13.0, Weight::Regular, t.sotto, 18.0, 10);
            }
            ry += 11.0 + hd + 11.0 + hr;
        }
        tot
    }
}

#[cfg(test)]
mod prove {
    use super::*;
    use cedro::ui::gfx::{Fonts, GlyphCache};
    use cedro::ui::theme::ThemeId;

    fn disegna(app: &mut App) {
        let mut cache = GlyphCache::new();
        let mut p = Painter::new(392, 800, 1.0, Fonts::for_theme(app.tema), &mut cache);
        app.disegna(&mut p, 392.0, 800.0);
    }

    fn tocca(app: &mut App, az: Azione) -> Effetto {
        let (x, y) = app.colpi.iter().rev().find(|(_, a)| *a == az).map(|(f, _)| match f {
            Forma::R(r) => (r.0 + r.2 / 2.0, r.1 + r.3 / 2.0),
            _ => (0.0, 0.0),
        }).unwrap_or_else(|| panic!("{az:?} non c'è"));
        app.tocca_giu(x, y);
        app.tocca_su(x, y)
    }

    #[test]
    fn la_ricerca_trova_nei_capitoli_senza_badare_agli_accenti() {
        assert_eq!(trovati("").len(), CAPITOLI.len());
        let v = trovati("vetrin");
        assert!(v.contains(&12) && !v.contains(&8), "{v:?}");
        assert!(trovati("CITTA").is_empty() || trovati("citta") == trovati("città"));
        assert!(trovati("xad").contains(&14), "le domande contano");
        assert!(trovati("FASTQ").contains(&16), "anche i formati");
        assert!(trovati("zzz").is_empty());
        assert_eq!(trova_in("Città nuova", &piano("citta")), Some((0, 5)));
    }

    #[test]
    fn capitolo_indietro_e_impostazioni() {
        let mut a = App::new(ThemeId::Cedro);
        a.anim.calmo = true;
        a.vai_casa();
        let _ = a.apri_impostazioni(None);
        a.azione_imp(super::super::impostazioni::ImpAz::Sezione(8));
        assert!(a.casa.guida && a.sett.da);
        disegna(&mut a);
        tocca(&mut a, Azione::Gui(GuiAz::Cap(0)));
        assert_eq!(a.gui.cap, Some(0));
        disegna(&mut a);
        assert!(a.colpi.iter().any(|(_, az)| *az == Azione::Gui(GuiAz::Apri)));
        // Indietro: prima all'elenco, poi alle Impostazioni da cui si era partiti.
        assert!(a.indietro());
        assert!(a.casa.guida && a.gui.cap.is_none());
        assert!(a.indietro());
        assert!(!a.casa.guida);
    }

    #[test]
    fn cerca_scrivendo_e_apri_porta_dove_serve() {
        let mut a = App::new(ThemeId::Cedro);
        a.anim.calmo = true;
        a.vai_casa();
        a.azione_casa(CasaAz::Guida);
        disegna(&mut a);
        tocca(&mut a, Azione::Campo(Campo::CercaGuida));
        assert_eq!(a.campo, Some(Campo::CercaGuida));
        for c in "sanger".chars() {
            a.tasto(Tasto::Car(c));
        }
        assert_eq!(a.gui.cerca, "sanger");
        disegna(&mut a);
        assert!(a.colpi.iter().any(|(_, az)| *az == Azione::Gui(GuiAz::Cap(16))), "Sequenze si trova");
        assert!(!a.colpi.iter().any(|(_, az)| *az == Azione::Gui(GuiAz::Cap(0))));
        a.tasto(Tasto::Invio);
        assert_eq!(a.campo, None);
        tocca(&mut a, Azione::Gui(GuiAz::Cap(16)));
        disegna(&mut a);
        let e = tocca(&mut a, Azione::Gui(GuiAz::Apri));
        assert!(a.banco.is_some() && !a.casa.guida, "un capitolo di Cedro 4 Labs apre il banco");
        assert!(matches!(e, Effetto::Scegli(_)), "Sequenze: si sceglie subito il file, non la panoramica");
        // Indietro (anche senza aver scelto il file): si torna al capitolo, con la ricerca di prima.
        assert!(a.indietro());
        assert!(a.banco.is_none() && a.casa.guida);
        assert_eq!((a.gui.cap, a.gui.cerca.as_str()), (Some(16), "sanger"));
        // Converti file: la pagina Converti, e indietro di nuovo al capitolo.
        a.azione_guida(GuiAz::Cap(4));
        a.azione_guida(GuiAz::Apri);
        assert!(!a.casa.guida && !a.casa.inizio && a.casa.categoria != cedro::Kind::Pdf);
        assert!(a.indietro());
        assert_eq!((a.casa.guida, a.gui.cap), (true, Some(4)));
        // Dalla barra in basso si va altrove: l'indietro non riporta più alla Guida.
        a.azione_guida(GuiAz::Apri);
        a.azione_casa(CasaAz::Nav(2));
        assert!(a.indietro());
        assert!(!a.casa.guida);
    }

    #[test]
    fn le_domande_si_aprono_e_si_chiudono() {
        let mut a = App::new(ThemeId::CedroCarta);
        a.anim.calmo = true;
        a.vai_casa();
        a.azione_casa(CasaAz::Guida);
        a.azione_guida(GuiAz::Cap(22));
        disegna(&mut a);
        tocca(&mut a, Azione::Gui(GuiAz::Faq(1)));
        assert_eq!(a.gui.faq, Some(1));
        disegna(&mut a);
        tocca(&mut a, Azione::Gui(GuiAz::Faq(1)));
        assert_eq!(a.gui.faq, None);
        // In fondo «Non trovi la risposta?» apre «Segnala un problema».
        a.scorri = a.scorri_max;
        disegna(&mut a);
        assert!(a.colpi.iter().any(|(_, az)| *az == Azione::Seg(super::super::segnala::SegAz::Apri)));
    }
}

const I_AGG: &str = "M20 12a8 8 0 1 1-2.4-5.7M20 4v5h-5M12 8.5v6M9.5 12.2L12 14.7l2.5-2.5";
const I_ANON: &str = "M4 4l16 16M9.9 5.2A9 9 0 0 1 21 12a9 9 0 0 1-2.2 3.3M6.3 6.4A9 9 0 0 0 3 12s3.5 6.5 9 6.5c1.6 0 3-.4 4.2-1";
const I_BULB: &str = "M9 18h6M10 21h4M12 3a6 6 0 0 0-3.5 10.9c.6.5 1 1.2 1 2.1h5c0-.9.4-1.6 1-2.1A6 6 0 0 0 12 3z";
const I_CAM: &str = "M4 7h3l2-3h6l2 3h3v12H4zM12 17a3.5 3.5 0 1 0 0-7a3.5 3.5 0 1 0 0 7z";
const I_CITO: &str = "M4 20V4M4 20h16M8 15h.01M10 12h.01M12 14h.01M13 9h.01M15 11h.01M16 7h.01M9 9h7v6H9z";
const I_CONV: &str = "M4 8h13l-3-3M20 16H7l3 3";
const I_DN: &str = "M6 9l6 6 6-6";
const I_EDIT: &str = "M4 20h4L19 9l-4-4L4 16zM13.5 6.5l4 4";
const I_EXT: &str = "M14 4h6v6M20 4l-9 9M18 14v6H4V6h6";
const I_FAQ: &str = "M4 5h16v11H9l-5 4zM9.5 9a2.5 2.5 0 1 1 3.2 2.4c-.5.2-.7.6-.7 1.1M12 14.2h.01";
const I_FIND: &str = "M4 11a7 7 0 1 0 14 0a7 7 0 1 0-14 0zM20 20l-4-4";
const I_FIRMA: &str = "M12 3l7 3v6c0 4.5-3 7.5-7 9-4-1.5-7-4.5-7-9V6zM9 12l2.5 2.5L15.5 10";
const I_GEAR: &str = "M12 2.8l1.6 2.3 2.7-.6.6 2.7 2.3 1.6-1.2 2.5 1.2 2.5-2.3 1.6-.6 2.7-2.7-.6L12 21.2l-1.6-2.3-2.7.6-.6-2.7-2.3-1.6L6 12.7 4.8 10.2l2.3-1.6.6-2.7 2.7.6zM9 12a3 3 0 1 0 6 0a3 3 0 1 0-6 0z";
const I_GEL: &str = "M4 4h16v16H4zM8 4v16M12 4v16M16 4v16M6 8h4M10 11h4M14 7h4M6 15h4M14 14h4";
const I_LAB: &str = "M9 3h6M10 3v6l-5.5 9.5A1.7 1.7 0 0 0 6 21h12a1.7 1.7 0 0 0 1.5-2.5L14 9V3M7.5 15h9";
const I_MIC: &str = "M9 5a3 3 0 0 1 6 0v6a3 3 0 0 1-6 0zM5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21M9 21h6";
const I_OFFICE: &str = "M4 4h16v16H4zM4 9h16M9 9v11M4 14.5h16";
const I_ORA: &str = "M3 12a9 9 0 1 0 18 0a9 9 0 1 0-18 0zM12 7v5l3 2";
const I_PDF: &str = "M7 3h7l4 4v14H7zM14 3v4h4M10 13h5M10 17h3";
const I_PLATE: &str = "M3 6h18v12H3zM7 10h.01M11 10h.01M15 10h.01M7 14h.01M11 14h.01M15 14h.01M19 10h.01M19 14h.01";
const I_RIGHT: &str = "M9 6l6 6-6 6";
const I_SEQ: &str = "M3 16c2-8 3-8 4 0s2 8 4 0 3-8 4 0 2 8 4 0 2-6 2-6";
const I_SHARE: &str = "M6 12a2.5 2.5 0 1 0 0 .01M18 6a2.5 2.5 0 1 0 0 .01M18 18a2.5 2.5 0 1 0 0 .01M8.2 10.9l7.6-3.8M8.2 13.1l7.6 3.8";
const I_SLIDE: &str = "M3 7h18v10H3zM7 10.5c1.5-1.5 3 1.5 4.5 0s3 1.5 4.5 0M6 7V5M18 7V5";
const I_START: &str = "M5 4l14 8-14 8z";
const I_TR: &str = "M4 10v4M8 6v12M12 3v18M16 7v10M20 10v4";
const I_UNDO: &str = "M9 7L4 12l5 5M4 12h11a5 5 0 0 1 0 10h-2";
const I_WEB: &str = "M3 12a9 9 0 1 0 18 0a9 9 0 1 0-18 0zM3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18";

/// I capitoli, nell'ordine dell'elenco.
pub const CAPITOLI: [Cap; 23] = [
    Cap {
        g: 0,
        n: "Primi passi",
        s: "Tocca un tipo di file in Inizio, scegli cosa farne e la copia nasce in Documenti/Cedro. L'originale resta com'era.",
        i: I_START,
        c: ((0xB0, 0x8C, 0xF5), (0x79, 0x3F, 0xCB)),
        apri: Some(("Inizio", Apri::Nav(0))),
        demo: Some(Demo { da: "foto-ferie.heic", da_tipo: "HEIC", verbo: "Converti", a: "foto-ferie.jpg", a_tipo: "JPG", nota: "Il file di partenza non si tocca mai: il risultato è sempre una copia nuova, in Documenti/Cedro (o dove scegli in Impostazioni › Salvataggio)." }),
        passi: &[("Scegli da dove parti", "In Inizio tocca Immagini, PDF, Documenti, Audio, Video o Archivi; oppure la tessera Cedro 4 Labs."), ("Prendi i file", "Si apre il selettore di Android: anche tanti insieme. Si mettono in coda con l'anteprima."), ("Scegli e tocca il pulsante", "Formato e opzioni stanno nel foglio chiaro in basso; sopra vedi sempre il file. Il pulsante grande in fondo parte.")],
        cons: &[("Il file c'è già?", "Cedro chiede: sostituisci, tieni entrambi o salta (si decide in Impostazioni › Salvataggio)."), ("Niente esce dal telefono", "Conversioni, OCR e trascrizione girano qui. Internet serve solo per modelli, componenti e video dal web.")],
        fmt: &[],
        dom: &[],
    },
    Cap {
        g: 0,
        n: "Condividi con Cedro",
        s: "Da Galleria, WhatsApp, Gmail o File: «Condividi» › Cedro. Si apre la ruota con il file al centro.",
        i: I_SHARE,
        c: ((0xB0, 0x8C, 0xF5), (0x79, 0x3F, 0xCB)),
        apri: None,
        demo: None,
        passi: &[("Tocca Condividi", "Nell'app dove sta il file (una foto, un vocale, un PDF allegato), poi scegli Cedro."), ("Tocca uno spicchio", "La ruota propone solo quello che ha senso per quel file: JPG, PDF, trascrivi, comprimi…"), ("«Converti»", "Il lavoro parte e lo trovi nei Lavori, con «Apri» e «Condividi» quando ha finito.")],
        cons: &[],
        fmt: &[],
        dom: &[("Cedro non compare tra le app di Condividi", "Scorri la riga fino in fondo e tocca «Altro»: Android mette prima le app usate di recente.")],
    },
    Cap {
        g: 0,
        n: "Annulla e ripeti",
        s: "Le due frecce in alto tornano indietro e avanti: nell'editor PDF, in Rivedi, nei gate, in Pagine e Unisci.",
        i: I_UNDO,
        c: ((0x35, 0xD0, 0xD8), (0x0E, 0x7C, 0x86)),
        apri: None,
        demo: None,
        passi: &[("Freccia indietro", "Annulla l'ultima cosa fatta: una scritta nel PDF, una pagina girata, un gate, una correzione in Rivedi."), ("Freccia avanti", "Rimette quello che hai appena annullato.")],
        cons: &[("Nell'editor PDF", "C'è anche «Annulla tutto», che si annulla a sua volta con la freccia.")],
        fmt: &[],
        dom: &[],
    },
    Cap {
        g: 0,
        n: "Lavori",
        s: "L'orologio in alto: quello che Cedro sta facendo e quello che ha finito, anche dopo aver chiuso l'app.",
        i: I_ORA,
        c: ((0xB0, 0x8C, 0xF5), (0x79, 0x3F, 0xCB)),
        apri: Some(("Lavori", Apri::Lavori)),
        demo: None,
        passi: &[("Tocca l'orologio", "Ogni lavoro ha la sua barra; quelli finiti hanno «Apri» e «Condividi»."), ("Se qualcosa va storto", "Il lavoro rosso dice il motivo in chiaro; da lì si riprova.")],
        cons: &[("Lavori lunghi", "Trascrizioni e video continuano anche a schermo spento; Android mostra la notifica di Cedro finché lavorano.")],
        fmt: &[],
        dom: &[],
    },
    Cap {
        g: 1,
        n: "Converti file",
        s: "Foto, audio, video e documenti nel formato che ti serve. Più file insieme, anche di tipi diversi.",
        i: I_CONV,
        c: ((0x4C, 0x9B, 0xF5), (0x25, 0x63, 0xB8)),
        apri: Some(("Converti", Apri::Nav(1))),
        demo: Some(Demo { da: "riunione.mov", da_tipo: "MOV", verbo: "Converti", a: "riunione.mp4", a_tipo: "MP4", nota: "I video usano il chip del telefono quando può (MediaCodec): molto più in fretta e meno batteria." }),
        passi: &[("Prendi i file", "Dal tipo in Inizio o da Condividi."), ("Scegli il formato", "Le tessere colorate: solo quelle che hanno senso per quel file."), ("Regola, se vuoi", "Qualità, dimensioni, togli GPS e dati nascosti. Poi «Converti».")],
        cons: &[],
        fmt: &[("Foto", &["JPEG", "PNG", "WebP", "HEIC", "TIFF", "BMP", "GIF"]), ("Audio", &["MP3", "M4A", "WAV", "FLAC", "OGG", "Opus"]), ("Video", &["MP4", "MKV", "MOV", "WebM"]), ("Archivi", &["ZIP", "7z", "estrai"])],
        dom: &[],
    },
    Cap {
        g: 1,
        n: "Lavora sui PDF",
        s: "Da PDF a Word ed Excel modificabili, e poi unisci, dividi, riordina, comprimi. Anche le scansioni.",
        i: I_PDF,
        c: ((0xFF, 0x6B, 0x78), (0xC8, 0x32, 0x3C)),
        apri: Some(("PDF", Apri::Nav(2))),
        demo: Some(Demo { da: "contratto.pdf", da_tipo: "PDF", verbo: "In Word", a: "contratto.docx", a_tipo: "DOCX", nota: "Colonne, titoli, tabelle ed elenchi veri. Sulle scansioni Cedro legge il testo (OCR)." }),
        passi: &[("Apri il PDF", "Dalla scheda PDF in basso: si vedono le pagine."), ("Scegli cosa fare", "Word, Excel, immagini, testo, PDF/A; oppure Unisci, Dividi, Pagine, Comprimi, Modifica."), ("Controlla e salva", "Comprimi mostra la stima prima e non esce mai più pesante.")],
        cons: &[],
        fmt: &[("Entra", &["PDF", "PDF scansionati"]), ("Esce", &["DOCX", "XLSX", "PDF/A", "JPEG", "PNG", "TXT"])],
        dom: &[],
    },
    Cap {
        g: 1,
        n: "Modifica un PDF",
        s: "L'editor dentro Cedro: scrivi, commenta, compila i moduli, sposta immagini col dito e oscura davvero.",
        i: I_EDIT,
        c: ((0xFF, 0x6F, 0xA8), (0xB4, 0x23, 0x5F)),
        apri: Some(("PDF › Modifica", Apri::Nav(2))),
        demo: None,
        passi: &[("PDF › Modifica", "La pagina sta in alto (due dita per ingrandire), sotto il foglio con le schede."), ("Scegli una scheda", "Testo, Commenti, Moduli, Pagine, Oscura…"), ("«Salva»", "Esce una copia nuova; l'originale resta.")],
        cons: &[("Oscura è vero", "Il testo sotto il nero sparisce dal file, non è solo coperto.")],
        fmt: &[],
        dom: &[],
    },
    Cap {
        g: 1,
        n: "Documenti d'ufficio",
        s: "Word, Excel e foto dell'iPhone senza Office: PDF fedeli all'originale, pagina per pagina.",
        i: I_OFFICE,
        c: ((0x7C, 0x9B, 0xFF), (0x3B, 0x5B, 0xDB)),
        apri: Some(("Converti", Apri::Nav(1))),
        demo: Some(Demo { da: "preventivo.xlsx", da_tipo: "XLSX", verbo: "In PDF", a: "preventivo.pdf", a_tipo: "PDF", nota: "Impaginato come l'originale, pagina per pagina." }),
        passi: &[],
        cons: &[],
        fmt: &[("Entra", &["DOCX", "XLSX", "HEIC"]), ("Esce", &["PDF", "JPEG"])],
        dom: &[],
    },
    Cap {
        g: 1,
        n: "Trascrivi",
        s: "Dalla voce al testo, sul telefono e senza internet: vocali, riunioni, l'audio dei video. Poi rivedi frase per frase.",
        i: I_TR,
        c: ((0xFF, 0x8A, 0x3D), (0xD4, 0x57, 0x0E)),
        apri: Some(("Trascrivi", Apri::Nav(3))),
        demo: Some(Demo { da: "vocale.opus", da_tipo: "OPUS", verbo: "Trascrivi", a: "vocale.docx", a_tipo: "DOCX", nota: "Veloce, Buona o Massima: più precisa vuol dire più lenta. Il modello si scarica la prima volta." }),
        passi: &[("Scegli l'audio", "Anche da Condividi, per esempio un vocale di WhatsApp."), ("Precisione e Chi parla", "Chi parla riconosce le voci; Referti corregge i termini tecnici."), ("Rivedi", "Dai Lavori: ascolti dal punto che tocchi e sistemi le ripetizioni.")],
        cons: &[],
        fmt: &[],
        dom: &[("Serve internet?", "Solo la prima volta, per scaricare il modello del livello scelto. Poi tutto resta sul telefono.")],
    },
    Cap {
        g: 1,
        n: "Video dal web",
        s: "Incolla un link (YouTube o quasi ogni altro sito) e scegli video, solo audio o il testo.",
        i: I_WEB,
        c: ((0x3D, 0xCB, 0x8A), (0x1E, 0x8A, 0x55)),
        apri: Some(("Video", Apri::Nav(4))),
        demo: None,
        passi: &[("Copia il link", "Dall'app del sito: Condividi › Copia link."), ("Incolla in Cedro", "Nella riga in Inizio o nella scheda Video."), ("Scegli", "Video, solo audio, versione leggera o trascrizione.")],
        cons: &[("Registrazioni GoToWebinar", "Cedro chiede nome, cognome ed email come la pagina del webinar.")],
        fmt: &[],
        dom: &[],
    },
    Cap {
        g: 1,
        n: "Firma digitale",
        s: "Apri e verifica i file firmati che ricevi (.p7m, PDF firmati): chi ha firmato, quando, se è valida.",
        i: I_FIRMA,
        c: ((0x9A, 0x8C, 0xF8), (0x5B, 0x4B, 0xD1)),
        apri: Some(("Firma", Apri::Nav(5))),
        demo: None,
        passi: &[("«Apri e verifica»", "Scegli il file: Cedro controlla firma, certificato e revoca."), ("Firma staccata (.p7s)", "Cedro chiede il file originale e verifica i due insieme.")],
        cons: &[("Firmare con la CNS", "Si fa sul computer, con la smart card o la chiavetta.")],
        fmt: &[],
        dom: &[],
    },
    Cap {
        g: 2,
        n: "Il banco di laboratorio",
        s: "La tessera Cedro 4 Labs in Inizio: otto attività del laboratorio, i file legati al caso o al campione.",
        i: I_LAB,
        c: ((0x3D, 0xCB, 0x8A), (0x13, 0x80, 0x6B)),
        apri: Some(("Laboratorio", Apri::Banco)),
        demo: None,
        passi: &[("Scegli il caso", "«Scegli» in alto: i file salvati finiscono nella cartella del caso, con l'impronta."), ("Tocca un'attività", "Vetrini, Dati e piastre, Elettroforesi, Citometria, Sequenze, Detta, Foto, Togli i nomi.")],
        cons: &[("Resta sul computer", "Salvare un vetrino intero in SVS/OME-TIFF/DICOM e i lotti lunghi: il telefono lo dice.")],
        fmt: &[],
        dom: &[],
    },
    Cap {
        g: 2,
        n: "Vetrini",
        s: "Vetrini digitali con zoom vero, annotazioni di QuPath e misure. Salvi una vista, un'area o una figura.",
        i: I_SLIDE,
        c: ((0x5B, 0x9B, 0xF5), (0x2B, 0x6F, 0xD3)),
        apri: Some(("Vetrini", Apri::Attivita(0))),
        demo: Some(Demo { da: "IST-04471.svs", da_tipo: "SVS", verbo: "Figura", a: "IST-04471_fig.png", a_tipo: "PNG", nota: "La barra di scala si calcola dai µm/px scritti nel vetrino (anche Olympus VSI)." }),
        passi: &[("Apri il vetrino", "Pizzica per ingrandire, trascina per spostarti: la panoramica segue."), ("Annotazioni", "Accendi le regioni di QuPath; un tocco su una regione dà l'area."), ("Salva", "Questa vista, un'area a piena risoluzione (TIFF), la figura con la barra di scala o le misure in Excel.")],
        cons: &[],
        fmt: &[("Entra", &["SVS", "NDPI", "MRXS", "VSI", "DICOM WSI", "GeoJSON QuPath"]), ("Esce", &["JPEG", "PNG", "TIFF", "PDF", "XLSX"])],
        dom: &[],
    },
    Cap {
        g: 2,
        n: "Dati e piastre",
        s: "L'export di uno strumento diventa la piastra a colori con i valori veri. 34 formati, da Tecan a NanoDrop.",
        i: I_PLATE,
        c: ((0x3C, 0xCB, 0x9A), (0x1F, 0x8A, 0x62)),
        apri: Some(("Dati e piastre", Apri::Attivita(1))),
        demo: None,
        passi: &[("Apri l'export", "Cedro riconosce lo strumento dal contenuto."), ("Ruoli dei pozzetti", "Col dito segni bianchi, standard, controlli."), ("Esci", "Excel, CSV o Allotrope. I valori letti non cambiano mai.")],
        cons: &[],
        fmt: &[],
        dom: &[],
    },
    Cap {
        g: 2,
        n: "Elettroforesi",
        s: "TapeStation, Bioanalyzer e Fragment Analyzer: traccia, gel, picchi e campioni.",
        i: I_GEL,
        c: ((0x22, 0xD3, 0xEE), (0x0E, 0x74, 0x90)),
        apri: Some(("Elettroforesi", Apri::Attivita(2))),
        demo: None,
        passi: &[],
        cons: &[],
        fmt: &[("Entra", &["XML 2100 Expert", "XML e CSV TapeStation", "Fragment Analyzer"])],
        dom: &[("Il .xad non si apre", "È un file chiuso: in 2100 Expert apri la corsa e scegli File › Export › XML, poi porta qui l'XML.")],
    },
    Cap {
        g: 2,
        n: "Citometria",
        s: "Il file del citometro e subito il dot plot. Gate col dito, statistiche per popolazione.",
        i: I_CITO,
        c: ((0xA9, 0x82, 0xEE), (0x7A, 0x3F, 0xC8)),
        apri: Some(("Citometria", Apri::Attivita(3))),
        demo: None,
        passi: &[("Apri l'FCS", "Scegli i parametri dei due assi."), ("Disegna il gate", "Trascina un rettangolo; lo sposti col dito. La freccia lo annulla."), ("Esporta", "Excel (statistiche), PNG (grafico) o CSV (eventi).")],
        cons: &[],
        fmt: &[("Entra", &["FCS 2.0", "FCS 3.0", "FCS 3.1"])],
        dom: &[],
    },
    Cap {
        g: 2,
        n: "Sequenze",
        s: "Il cromatogramma Sanger a colori, con la qualità di ogni base e il tratto buono trovato da solo.",
        i: I_SEQ,
        c: ((0xFB, 0x92, 0x3C), (0xC2, 0x41, 0x0C)),
        apri: Some(("Sequenze", Apri::Attivita(4))),
        demo: None,
        passi: &[],
        cons: &[],
        fmt: &[("Entra", &["AB1", "SCF"]), ("Esce", &["FASTA", "FASTQ", "PNG"])],
        dom: &[],
    },
    Cap {
        g: 2,
        n: "Detta il referto",
        s: "Detta al microfono e vedi il testo mentre parli; a Fine lo controlli e salvi Word, testo o audio.",
        i: I_MIC,
        c: ((0xFF, 0x8A, 0x3D), (0xD4, 0x57, 0x0E)),
        apri: Some(("Detta il referto", Apri::Attivita(5))),
        demo: None,
        passi: &[("Tocca il microfono", "La prima volta Android chiede il permesso."), ("Parla", "Il testo compare in grigio e diventa giusto quando la frase è chiusa."), ("Fine", "Controlli il referto e lo salvi nel caso; «Manda al PC» apre Condividi.")],
        cons: &[],
        fmt: &[],
        dom: &[("Il testo arriva in ritardo", "Sui telefoni lenti Cedro scrive anche in ritardo e lo dice con la coda: non si perde niente.")],
    },
    Cap {
        g: 2,
        n: "Foto per il quaderno",
        s: "Gel, piastre, vetrini al microscopio: scatti, raddrizzi, scrivi sopra e salvi nel caso.",
        i: I_CAM,
        c: ((0xF0, 0x6C, 0xA8), (0xB0, 0x30, 0x6E)),
        apri: Some(("Foto per il quaderno", Apri::Attivita(6))),
        demo: None,
        passi: &[("Scegli cosa fotografi", "Gel, piastra, vetrino o altro: nel mirino compaiono il riquadro e il consiglio giusti."), ("Scatta", "Oppure prendi una foto dalla Galleria; con poca luce accendi la torcia."), ("Raddrizza e ritaglia", "Col dito. Scegli se scrivere caso e data sull'immagine e se togliere la posizione GPS."), ("Salva e manda al PC", "La foto va nel caso con l'impronta; poi si apre Condividi per mandarla al computer.")],
        cons: &[("La fotocamera resta in Cedro", "Si accende solo in questa schermata e non manda niente a nessuno.")],
        fmt: &[],
        dom: &[],
    },
    Cap {
        g: 2,
        n: "Togli i nomi",
        s: "Una copia senza dati personali di foto (GPS), PDF e Word (autori, commenti).",
        i: I_ANON,
        c: ((0xA0, 0xAE, 0xC0), (0x4A, 0x55, 0x68)),
        apri: Some(("Togli i nomi", Apri::Attivita(7))),
        demo: None,
        passi: &[],
        cons: &[("Vetrini e DICOM", "La copia anonima di SVS, NDPI, MRXS e DICOM si fa sul computer (riscrive il file).")],
        fmt: &[],
        dom: &[],
    },
    Cap {
        g: 3,
        n: "Impostazioni e aspetto",
        s: "La rotella in alto: tinta, temi di prima, cartella, qualità, OCR, trascrizione, rete.",
        i: I_GEAR,
        c: ((0xAF, 0xA3, 0xC4), (0x55, 0x65, 0x7A)),
        apri: Some(("Impostazioni", Apri::Impostazioni)),
        demo: None,
        passi: &[("Tocca la rotella", "Tutte le sezioni in una pagina che scorre, con la ricerca in alto."), ("Aspetto", "Quattro tinte di Cedro e i temi di prima.")],
        cons: &[],
        fmt: &[],
        dom: &[],
    },
    Cap {
        g: 3,
        n: "Aggiornamenti",
        s: "Cedro si aggiorna da F-Droid (repository cedrolabs.app) o scaricando l'APK nuovo.",
        i: I_AGG,
        c: ((0x3D, 0xCB, 0x8A), (0x1E, 0x8A, 0x55)),
        apri: None,
        demo: None,
        passi: &[],
        cons: &[],
        fmt: &[],
        dom: &[("L'aggiornamento non compare in F-Droid", "Controlla che il repository di Cedro sia aggiunto in F-Droid (cedrolabs.app/fdroid/repo).")],
    },
    Cap {
        g: 3,
        n: "Domande",
        s: "Quello che chiedono tutti.",
        i: I_FAQ,
        c: ((0xFB, 0xBF, 0x24), (0xD9, 0x77, 0x06)),
        apri: None,
        demo: None,
        passi: &[],
        cons: &[],
        fmt: &[],
        dom: &[("Dove finiscono i file?", "In Documenti/Cedro, o nella cartella del caso se lavori nel banco."), ("Serve internet?", "No, tranne per scaricare modelli e componenti la prima volta, per i video dal web e per mandare una segnalazione."), ("Il file originale cambia?", "Mai: Cedro scrive sempre una copia.")],
    },
];
