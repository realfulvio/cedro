//! Citometria sul telefono: il dot plot del file FCS (densità come sul computer), i gate rettangolari del
//! motore che si disegnano e si spostano col dito, le statistiche per popolazione e i parametri. Si guarda e
//! si esporta: Excel (statistiche), PNG (grafico) o CSV (eventi), con l'azione «citometria» del motore.

use std::sync::Arc;

use cedro::citometria::{self, grafico, Asse, Fcs, Gate, Scelte};
use cedro::ui::gfx::{Align, Image, Painter, Weight};
use cedro::ui::theme::mix;

use super::{colore, icona_grad, intero, percento, BanAz, Cornice, Rgb, BIANCO, ICO_GIU, ICO_IMG, ICO_PIU, ICO_X, ICO_XLS, TESTA};
use crate::ui::{App, Azione, Effetto, Forma, R};

const FONDO: Rgb = (0x0E, 0x0A, 0x14);
const TRATTO: Rgb = (0x4A, 0x3F, 0x5A);
const SCRITTA: Rgb = (0xD9, 0xD0, 0xE6);
const MUTO: Rgb = (0x9F, 0x93, 0xB4);
/// I colori dei gate, nell'ordine in cui si creano.
const COLORI_GATE: [Rgb; 6] = [(255, 255, 255), (0x5B, 0xE0, 0x8F), (0xFF, 0xB0, 0x4B), (0x6B, 0xD0, 0xFF), (0xFF, 0x7C, 0xB8), (0xC9, 0xA2, 0xFF)];
/// Il lato della densità calcolata (punti del grafico).
const LATO: usize = 220;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CitAz {
    /// Apre l'elenco dei parametri per l'asse X (0) o Y (1).
    Asse(u8),
    /// Un parametro dell'elenco.
    Parametro(u16),
    NuovoGate,
    TogliGate,
    /// Una riga delle statistiche: mostra solo quella popolazione nel grafico (0 = tutti).
    Mostra(u8),
    /// Le frecce in alto: annulla (vero) o ripeti l'ultima cosa fatta sui gate.
    Annulla(bool),
}

/// I gate com'erano (con quello scelto e la popolazione mostrata), per Annulla e Ripeti.
type Istantanea = (Vec<Gate>, Option<usize>, Option<usize>);

/// Il dito sul grafico: cosa sta spostando.
#[derive(Clone, Copy, Debug)]
enum Presa {
    /// Il gate intero, dal punto toccato (posizioni 0..1 di partenza).
    Gate { i: usize, da: (f32, f32), orig: (f64, f64, f64, f64) },
    /// Un angolo del gate (0 in basso a sinistra, poi in senso antiorario).
    Angolo { i: usize, k: u8 },
    /// Ancora da decidere: un tocco su un gate lo sceglie.
    Tocco { x: f32, y: f32 },
}

#[derive(Default)]
pub struct StatoCito {
    pub px: usize,
    pub py: usize,
    pub gate: Vec<Gate>,
    pub scelto: Option<usize>,
    /// La popolazione mostrata nel grafico (None = tutti gli eventi): i gate nuovi nascono dentro di lei.
    pub mostra: Option<usize>,
    /// L'elenco dei parametri aperto per l'asse 0 (X) o 1 (Y).
    pub foglio: Option<u8>,
    presa: Option<Presa>,
    /// Un tocco fermo da risolvere al disegno (lì si sa dove stanno i gate).
    tocco_fermo: Option<(f32, f32)>,
    /// Chi sta in ogni gate, e per quali gate è stato calcolato.
    dentro: Option<(Vec<Gate>, Arc<Vec<Vec<bool>>>)>,
    densita: Option<((usize, usize, Option<usize>, u64), Image)>,
    /// I gate di prima (annulla) e quelli annullati (ripeti).
    storia: (Vec<Istantanea>, Vec<Istantanea>),
}

/// Una firma dei gate per sapere quando ricalcolare (i limiti sono numeri veri, mai NaN).
fn firma(g: &[Gate]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for x in g {
        (x.px, x.py, x.dentro, x.x0.to_bits(), x.x1.to_bits(), x.y0.to_bits(), x.y1.to_bits()).hash(&mut h);
    }
    h.finish()
}

impl StatoCito {
    pub fn prepara(&mut self, f: &Fcs) {
        let (x, y) = citometria::assi_iniziali(f);
        self.px = x;
        self.py = y;
        self.gate.clear();
        self.scelto = None;
        self.mostra = None;
        self.dentro = None;
        self.densita = None;
        self.storia = Default::default();
    }

    /// Prima di cambiare i gate: com'erano, per «Annulla» (e il «Ripeti» si svuota).
    fn salva_storia(&mut self) {
        let ora = (self.gate.clone(), self.scelto, self.mostra);
        let (prima, dopo) = &mut self.storia;
        if prima.last() != Some(&ora) {
            prima.push(ora);
            if prima.len() > 200 {
                prima.remove(0);
            }
        }
        dopo.clear();
    }

    /// Si può annullare (`indietro`) o ripetere qualcosa sui gate?
    pub fn puo_annullare(&self, indietro: bool) -> bool {
        !if indietro { &self.storia.0 } else { &self.storia.1 }.is_empty()
    }

    /// Annulla (`indietro`) o ripete l'ultima cosa fatta sui gate: disegnati, tolti, spostati, allargati.
    pub fn annulla(&mut self, indietro: bool) -> bool {
        let (da, a) = if indietro { (&mut self.storia.0, &mut self.storia.1) } else { (&mut self.storia.1, &mut self.storia.0) };
        let Some((gate, scelto, mostra)) = da.pop() else { return false };
        a.push((std::mem::replace(&mut self.gate, gate), self.scelto, self.mostra));
        let n = self.gate.len();
        self.scelto = scelto.filter(|i| *i < n);
        self.mostra = mostra.filter(|i| *i < n);
        self.presa = None;
        self.tocco_fermo = None;
        true
    }

    fn assi(&self, f: &Fcs) -> (Asse, Asse) {
        (Asse::per(f, self.px, citometria::Scala::Logaritmica), Asse::per(f, self.py, citometria::Scala::Logaritmica))
    }

    /// Il centro (0..1 sugli assi) del riquadro più fitto, su una griglia 8×8: lì nasce un gate nuovo.
    fn nuvola(&mut self, f: &Fcs, ax: &Asse, ay: &Asse) -> (f64, f64) {
        const N: usize = 8;
        let scelti = self.mostra.map(|_| self.appartenenza(f)).filter(|d| self.mostra.is_some_and(|m| m < d.len()));
        let mut conta = [0u32; N * N];
        for e in 0..f.eventi {
            if let (Some(d), Some(m)) = (&scelti, self.mostra) {
                if !d[m][e] {
                    continue;
                }
            }
            let (u, v) = (ax.pos(f.v(e, self.px) as f64), ay.pos(f.v(e, self.py) as f64));
            if (0.0..1.0).contains(&u) && (0.0..1.0).contains(&v) {
                conta[(v * N as f64) as usize * N + (u * N as f64) as usize] += 1;
            }
        }
        match conta.iter().enumerate().max_by_key(|(_, n)| **n) {
            Some((i, n)) if *n > 0 => (((i % N) as f64 + 0.5) / N as f64, ((i / N) as f64 + 0.5) / N as f64),
            _ => (0.5, 0.5),
        }
    }

    fn appartenenza(&mut self, f: &Fcs) -> Arc<Vec<Vec<bool>>> {
        if let Some((g, d)) = &self.dentro {
            if *g == self.gate {
                return d.clone();
            }
        }
        let d = Arc::new(citometria::appartenenza(f, &self.gate));
        self.dentro = Some((self.gate.clone(), d.clone()));
        d
    }

    fn conta(d: &[Vec<bool>], g: Option<usize>, tot: usize) -> usize {
        match g {
            Some(i) => d.get(i).map(|v| v.iter().filter(|x| **x).count()).unwrap_or(0),
            None => tot,
        }
    }

    /// Le scelte per il motore: gli stessi assi e gate che si vedono, l'uscita voluta.
    pub fn scelte_uscita(&self, f: &Fcs, uscita: u8) -> Scelte {
        let nome = |p: usize| f.parametri.get(p).map(|p| p.nome.clone()).unwrap_or_default();
        Scelte {
            excel: uscita == 0,
            grafico: uscita == 1,
            csv: uscita == 2,
            anonimo: false,
            // Con un gate scelto, gli eventi del CSV sono i suoi (come «Solo gli eventi del gate» del computer).
            solo_gate: uscita == 2 && self.scelto.is_some(),
            gate_eventi: self.scelto,
            compensa: true,
            scala: citometria::Scala::Logaritmica,
            gate: self.gate.clone(),
            px: self.px,
            py: self.py,
            nx: nome(self.px),
            ny: nome(self.py),
        }
    }

    /// Il riquadro del grafico vero e proprio dentro l'area (lascia posto alle tacche).
    /// Il quadrato del grafico (la densità è quadrata, come nei programmi di citometria).
    fn piano(area: R) -> R {
        let (w, h) = (area.2 - 46.0, area.3 - 34.0 - 26.0 - 44.0);
        let s = w.min(h).max(40.0);
        (area.0 + 34.0 + (w - s) / 2.0, area.1 + 34.0, s, s)
    }

    fn a_schermo(pr: R, ax: &Asse, ay: &Asse, x: f64, y: f64) -> (f32, f32) {
        (pr.0 + ax.pos(x).clamp(-0.02, 1.02) as f32 * pr.2, pr.1 + pr.3 - ay.pos(y).clamp(-0.02, 1.02) as f32 * pr.3)
    }

    fn rett(pr: R, ax: &Asse, ay: &Asse, g: &Gate) -> R {
        let (x0, y0) = Self::a_schermo(pr, ax, ay, g.x0, g.y1);
        let (x1, y1) = Self::a_schermo(pr, ax, ay, g.x1, g.y0);
        (x0, y0, (x1 - x0).max(1.0), (y1 - y0).max(1.0))
    }

    /// I gate disegnati su questi due assi (gli altri non si vedono qui).
    fn visibili(&self) -> Vec<usize> {
        (0..self.gate.len()).filter(|&i| self.gate[i].px == self.px && self.gate[i].py == self.py && self.gate[i].dentro == self.mostra).collect()
    }

    pub fn giu(&mut self, x: f32, y: f32, area: R) -> bool {
        let pr = Self::piano(area);
        if !Forma::R((pr.0 - 16.0, pr.1 - 16.0, pr.2 + 32.0, pr.3 + 32.0)).dentro(x, y) {
            return false;
        }
        self.presa = Some(Presa::Tocco { x, y });
        true
    }

    pub fn muovi(&mut self, f: &Fcs, x: f32, y: f32, area: R) -> bool {
        let Some(presa) = self.presa else { return false };
        let pr = Self::piano(area);
        let (ax, ay) = self.assi(f);
        let presa = match presa {
            Presa::Tocco { x: x0, y: y0 } => {
                if (x - x0).abs() < 8.0 && (y - y0).abs() < 8.0 {
                    return true;
                }
                // Il dito si è mosso: un angolo del gate scelto, o un gate da spostare.
                let mut nuova = None;
                if let Some(i) = self.scelto.filter(|i| self.visibili().contains(i)) {
                    let r = Self::rett(pr, &ax, &ay, &self.gate[i]);
                    let angoli = [(r.0, r.1 + r.3), (r.0 + r.2, r.1 + r.3), (r.0 + r.2, r.1), (r.0, r.1)];
                    if let Some(k) = angoli.iter().position(|(cx, cy)| (cx - x0).hypot(cy - y0) < 30.0) {
                        nuova = Some(Presa::Angolo { i, k: k as u8 });
                    }
                }
                if nuova.is_none() {
                    let sotto = self.visibili().into_iter().rev().find(|&i| Forma::R(Self::rett(pr, &ax, &ay, &self.gate[i])).dentro(x0, y0));
                    if let Some(i) = sotto {
                        self.scelto = Some(i);
                        let g = &self.gate[i];
                        let p0 = ((x0 - pr.0) / pr.2, (pr.1 + pr.3 - y0) / pr.3);
                        nuova = Some(Presa::Gate { i, da: p0, orig: (ax.pos(g.x0), ax.pos(g.x1), ay.pos(g.y0), ay.pos(g.y1)) });
                    }
                }
                match nuova {
                    Some(n) => {
                        // Spostare o allargare un gate si annulla in un passo solo.
                        self.salva_storia();
                        n
                    }
                    None => {
                        self.presa = None;
                        return false;
                    }
                }
            }
            p => p,
        };
        self.presa = Some(presa);
        let t = (((x - pr.0) / pr.2).clamp(0.0, 1.0) as f64, ((pr.1 + pr.3 - y) / pr.3).clamp(0.0, 1.0) as f64);
        match presa {
            Presa::Gate { i, da, orig } => {
                let (dx, dy) = (t.0 - da.0 as f64, t.1 - da.1 as f64);
                let dx = dx.clamp(-orig.0, 1.0 - orig.1);
                let dy = dy.clamp(-orig.2, 1.0 - orig.3);
                let g = &mut self.gate[i];
                g.x0 = ax.valore(orig.0 + dx);
                g.x1 = ax.valore(orig.1 + dx);
                g.y0 = ay.valore(orig.2 + dy);
                g.y1 = ay.valore(orig.3 + dy);
            }
            Presa::Angolo { i, k } => {
                let g = &mut self.gate[i];
                let (vx, vy) = (ax.valore(t.0), ay.valore(t.1));
                match k {
                    0 => (g.x0, g.y0) = (vx, vy),
                    1 => (g.x1, g.y0) = (vx, vy),
                    2 => (g.x1, g.y1) = (vx, vy),
                    _ => (g.x0, g.y1) = (vx, vy),
                }
                // Il rettangolo resta dritto anche se un angolo scavalca l'altro.
                if g.x0 > g.x1 {
                    std::mem::swap(&mut g.x0, &mut g.x1);
                }
                if g.y0 > g.y1 {
                    std::mem::swap(&mut g.y0, &mut g.y1);
                }
            }
            Presa::Tocco { .. } => {}
        }
        true
    }

    /// Il dito si alza: un tocco fermo sceglie il gate sotto (o toglie la scelta).
    pub fn su(&mut self) -> bool {
        match self.presa.take() {
            Some(Presa::Tocco { x, y }) => {
                self.tocco_fermo = Some((x, y));
                true
            }
            Some(_) => true,
            None => false,
        }
    }
}

// Il tocco fermo si risolve al disegno, quando si sa dove stanno i gate.
impl StatoCito {
    fn risolvi_tocco(&mut self, pr: R, ax: &Asse, ay: &Asse) {
        let Some((x, y)) = self.tocco_fermo.take() else { return };
        self.scelto = self.visibili().into_iter().rev().find(|&i| Forma::R(Self::rett(pr, ax, ay, &self.gate[i])).dentro(x, y));
    }
}

impl App {
    pub(super) fn azione_cito(&mut self, az: CitAz) -> Effetto {
        let Some(b) = self.banco.as_mut() else { return Effetto::Niente };
        let Some(f) = b.fcs() else { return Effetto::Niente };
        let c = &mut b.cito;
        match az {
            CitAz::Asse(k) => c.foglio = Some(k),
            CitAz::Parametro(p) => {
                let p = (p as usize).min(f.np().saturating_sub(1));
                match c.foglio.take() {
                    Some(0) => c.px = p,
                    _ => c.py = p,
                }
                c.scelto = None;
            }
            CitAz::NuovoGate => {
                c.salva_storia();
                let (ax, ay) = c.assi(&f);
                let n = c.gate.len() + 1;
                let nome = format!("{} {n}", cedro::i18n::tr("Gate"));
                let pn = |i: usize| f.parametri[i].nome.clone();
                // Nasce sulla nuvola più fitta della popolazione mostrata: poi si sposta e si allarga col dito.
                let (u, v) = c.nuvola(&f, &ax, &ay);
                let (u0, u1) = ((u - 0.14).max(0.01), (u + 0.14).min(0.99));
                let (v0, v1) = ((v - 0.14).max(0.01), (v + 0.14).min(0.99));
                c.gate.push(Gate { nome, px: c.px, py: c.py, nx: pn(c.px), ny: pn(c.py), x0: ax.valore(u0), x1: ax.valore(u1), y0: ay.valore(v0), y1: ay.valore(v1), dentro: c.mostra });
                c.scelto = Some(c.gate.len() - 1);
            }
            CitAz::TogliGate => {
                if c.scelto.is_some_and(|i| i < c.gate.len()) {
                    c.salva_storia();
                }
                if let Some(i) = c.scelto.take().filter(|i| *i < c.gate.len()) {
                    // Con lui se ne vanno i gate disegnati dentro di lui; gli indici dei genitori si riallineano.
                    let mut via = vec![false; c.gate.len()];
                    via[i] = true;
                    for j in 0..c.gate.len() {
                        if let Some(p) = c.gate[j].dentro {
                            if via[p] {
                                via[j] = true;
                            }
                        }
                    }
                    let nuovi: Vec<Option<usize>> = {
                        let mut k = 0;
                        via.iter().map(|v| if *v { None } else { k += 1; Some(k - 1) }).collect()
                    };
                    let vecchi = std::mem::take(&mut c.gate);
                    for (j, mut g) in vecchi.into_iter().enumerate() {
                        if via[j] {
                            continue;
                        }
                        g.dentro = g.dentro.and_then(|p| nuovi[p]);
                        c.gate.push(g);
                    }
                    c.mostra = c.mostra.and_then(|m| nuovi[m]);
                }
            }
            CitAz::Mostra(k) => {
                c.mostra = (k as usize).checked_sub(1).filter(|i| *i < c.gate.len());
                // Si torna al grafico, con la popolazione scelta.
                b.scheda = 0;
            }
            CitAz::Annulla(indietro) => {
                c.annulla(indietro);
            }
        }
        Effetto::Ridisegna
    }

    pub(super) fn disegna_cito(&mut self, p: &mut Painter, w: f32, h: f32, k: &Cornice) {
        let (nome, sotto) = match self.banco.as_ref().and_then(|b| b.aperto.as_ref()) {
            Some(a) => {
                let s = match self.banco.as_ref().and_then(|b| b.fcs()) {
                    Some(f) => format!("{} {} · {} {}", intero(f.eventi), cedro::i18n::tr(if f.eventi == 1 { "evento" } else { "eventi" }), f.np(), cedro::i18n::tr("parametri")),
                    None => cedro::i18n::tr_string("Citometria"),
                };
                (a.nome.clone(), s)
            }
            None => ("Citometria".to_string(), String::new()),
        };
        // A destra, prima di Condividi, le frecce Annulla e Ripeti dei gate.
        self.testata_con(p, w, k, &nome, &sotto, true, 92.0);
        let puo = self.banco.as_ref().filter(|b| b.fcs().is_some()).map(|b| (b.cito.puo_annullare(true), b.cito.puo_annullare(false))).unwrap_or((false, false));
        self.frecce_tonde(p, k, w - 118.0, TESTA / 2.0, puo, (Azione::Banco(BanAz::Cito(CitAz::Annulla(true))), Azione::Banco(BanAz::Cito(CitAz::Annulla(false)))));
        if self.attesa_o_errore(p, w, h, k, colore::CIT) {
            return;
        }
        let Some(f) = self.banco.as_ref().and_then(|b| b.fcs()) else { return };
        let scheda = self.banco.as_ref().map(|b| b.scheda).unwrap_or(0);
        let mut y = TESTA + 2.0;
        y += self.schede(p, 10.0, y, &["Grafico", "Statistiche", "Parametri"], scheda) + 7.0;
        // Il pannello chiaro in fondo, poi il grafico prende tutto il resto.
        let pw = w - 16.0;
        let testo_avviso = "Sul telefono si guarda e si esporta: i gate si spostano col dito, ma l'analisi lunga resta sul computer.";
        let ha = super::super::casa::telefono::altezza_a(p, testo_avviso, 12.0, Weight::Semibold, pw - 22.0 - 40.0, 16.5, 0) + 15.0;
        let ph = 11.0 + 48.0 + 9.0 + 62.0 + 9.0 + ha + 9.0 + 50.0 + 11.0;
        let py = h - ph - 8.0;
        let area = (8.0, y, w - 16.0, (py - 8.0 - y).max(120.0));
        if let Some(b) = self.banco.as_mut() {
            b.area = area;
        }
        p.rrect(area.0, area.1, area.2, area.3, 17.0, Some(FONDO), Some((k.line, 1.0)));
        let d = self.banco.as_mut().map(|b| b.cito.appartenenza(&f)).unwrap_or_default();
        match scheda {
            0 => self.cito_grafico(p, &f, &d, area),
            1 => self.cito_statistiche(p, &f, &d, area),
            _ => self.cito_parametri(p, &f, area),
        }
        // Il pannello: il gate scelto, le uscite, l'avviso e il pulsante.
        self.pannello_chiaro(p, k, (8.0, py, pw, ph));
        let (x, iw) = (8.0 + 11.0, pw - 22.0);
        let mut yy = py + 11.0;
        let (scelto, uscita) = self.banco.as_ref().map(|b| (b.cito.scelto, b.uscita)).unwrap_or((None, 0));
        let mostra = self.banco.as_ref().and_then(|b| b.cito.mostra);
        match scelto.and_then(|i| self.banco.as_ref().map(|b| (i, b.cito.gate[i].clone()))) {
            Some((i, g)) => {
                let n = StatoCito::conta(&d, Some(i), f.eventi);
                let padre = StatoCito::conta(&d, g.dentro, f.eventi);
                let et = format!("{} «{}»", cedro::i18n::tr("Gate"), g.nome);
                yy += self.coppia_valori(p, k, x, yy, iw, (&et, &percento(n, padre)), ("Eventi nel gate", &intero(n)));
            }
            None => {
                let n = StatoCito::conta(&d, mostra, f.eventi);
                let et = match mostra.and_then(|m| self.banco.as_ref().map(|b| b.cito.gate[m].nome.clone())) {
                    Some(nm) => format!("{} «{nm}»", cedro::i18n::tr("Eventi in")),
                    None => cedro::i18n::tr_string("Eventi"),
                };
                yy += self.coppia_valori(p, k, x, yy, iw, (&et, &intero(n)), ("Parametri", &f.np().to_string()));
            }
        }
        yy += 9.0;
        yy += self.tessere_uscita(p, k, x, yy, iw, &[(ICO_XLS, "Excel", "Statistiche"), (ICO_IMG, "PNG", "Grafico"), (ICO_XLS, "CSV", "Eventi")], uscita, colore::CIT) + 9.0;
        yy += self.avviso_giallo(p, x, yy, iw, testo_avviso) + 9.0;
        let cta = match uscita {
            0 => "Esporta in Excel",
            1 => "Salva il grafico",
            _ => "Esporta gli eventi",
        };
        self.pulsante_grande(p, x, yy, iw, cta, if uscita == 1 { ICO_IMG } else { ICO_XLS }, colore::CIT.0);
        if self.banco.as_ref().is_some_and(|b| b.cito.foglio.is_some()) {
            self.foglio_parametri(p, w, h, k, &f);
        }
    }

    fn cito_grafico(&mut self, p: &mut Painter, f: &Arc<Fcs>, d: &Arc<Vec<Vec<bool>>>, area: R) {
        let Some(b) = self.banco.as_mut() else { return };
        let (ax, ay) = b.cito.assi(f);
        let pr = StatoCito::piano(area);
        b.cito.risolvi_tocco(pr, &ax, &ay);
        let c = &mut b.cito;
        let (px, py, mostra) = (c.px, c.py, c.mostra);
        let titolo = match mostra {
            Some(m) => c.gate[m].nome.clone(),
            None => cedro::i18n::tr_string("Tutti gli eventi"),
        };
        p.text(&cedro::i18n::lit(&titolo), area.0 + 11.0, area.1 + 8.0, area.2 * 0.5, 20.0, 13.5, Weight::Bold, BIANCO, Align::Left);
        let assi = format!("{} × {}", f.parametri[px].nome, f.parametri[py].nome);
        p.text(&cedro::i18n::lit(&assi), area.0 + area.2 * 0.4, area.1 + 8.0, area.2 * 0.6 - 11.0, 20.0, 12.0, Weight::Bold, SCRITTA, Align::Right);
        // La densità: si ricalcola solo quando cambiano assi o popolazione mostrata.
        let chiave = (px, py, mostra, firma(&c.gate[..mostra.map(|m| m + 1).unwrap_or(0)]));
        if c.densita.as_ref().map(|(k, _)| *k) != Some(chiave) {
            let scelti = mostra.and_then(|m| d.get(m)).map(|v| v.as_slice());
            let rgba = grafico::densita(f, px, py, &ax, &ay, scelti, LATO);
            c.densita = Image::from_rgba(LATO as u32, LATO as u32, &rgba).map(|i| (chiave, i));
        }
        // Assi e tacche.
        p.line(pr.0, pr.1, pr.0, pr.1 + pr.3, TRATTO, 1.0);
        p.line(pr.0, pr.1 + pr.3, pr.0 + pr.2, pr.1 + pr.3, TRATTO, 1.0);
        for (t, et) in ax.tacche() {
            let xx = pr.0 + t as f32 * pr.2;
            if (pr.0..=pr.0 + pr.2 + 0.5).contains(&xx) {
                p.line(xx, pr.1 + pr.3, xx, pr.1 + pr.3 + 4.0, TRATTO, 1.0);
                p.text(&cedro::i18n::lit(&et), xx - 22.0, pr.1 + pr.3 + 4.0, 44.0, 14.0, 9.5, Weight::Semibold, MUTO, Align::Center);
            }
        }
        for (t, et) in ay.tacche() {
            let yy = pr.1 + pr.3 - t as f32 * pr.3;
            if (pr.1 - 0.5..=pr.1 + pr.3).contains(&yy) {
                p.line(pr.0 - 4.0, yy, pr.0, yy, TRATTO, 1.0);
                p.text(&cedro::i18n::lit(&et), area.0 + 2.0, yy - 7.0, 28.0, 14.0, 9.5, Weight::Semibold, MUTO, Align::Right);
            }
        }
        if let Some((_, img)) = &c.densita {
            p.image(img, pr.0, pr.1, pr.2, pr.3, 0.0, cedro::ui::gfx::Fit::Contain);
        }
        // I gate di questi assi, con la percentuale dentro.
        let vis = c.visibili();
        let tot_padre = StatoCito::conta(d, mostra, f.eventi);
        let scelto = c.scelto;
        let gate = c.gate.clone();
        // Durante il trascinamento la percentuale segue il dito: si conta solo il gate che si muove.
        let in_moto = matches!(c.presa, Some(Presa::Gate { .. } | Presa::Angolo { .. }));
        for i in vis {
            let g = &gate[i];
            let col = COLORI_GATE[i % COLORI_GATE.len()];
            let r = StatoCito::rett(pr, &ax, &ay, g);
            let on = scelto == Some(i);
            p.push_clip(pr.0 - 6.0, pr.1 - 6.0, pr.2 + 12.0, pr.3 + 12.0);
            p.rrect_a(r.0, r.1, r.2, r.3, 2.0, col, if on { 0.12 } else { 0.06 });
            p.rrect_line(r.0, r.1, r.2, r.3, 2.0, col, if on { 2.0 } else { 1.4 }, 1.0, Some((5.0, 4.0)));
            if on {
                for (cx, cy) in [(r.0, r.1), (r.0 + r.2, r.1), (r.0, r.1 + r.3), (r.0 + r.2, r.1 + r.3)] {
                    p.circle(cx, cy, 6.0, Some(col), Some((FONDO, 1.5)));
                }
            }
            p.pop_clip();
            let n = if in_moto && on {
                let padre = g.dentro.and_then(|m| d.get(m));
                (0..f.eventi).filter(|&e| padre.is_none_or(|v| v[e]) && g.contiene(f, e)).count()
            } else {
                StatoCito::conta(d, Some(i), f.eventi)
            };
            let et = format!("{} {}", g.nome, percento(n, tot_padre));
            let lw = p.measure(&cedro::i18n::lit(&et), 11.5, Weight::Bold) + 12.0;
            let lx = r.0.clamp(pr.0, (pr.0 + pr.2 - lw).max(pr.0));
            let ly = (r.1 - 22.0).max(pr.1 - 4.0);
            p.rrect_a(lx, ly, lw, 19.0, 6.0, (0, 0, 0), 0.55);
            p.text(&cedro::i18n::lit(&et), lx, ly, lw, 19.0, 11.5, Weight::Bold, col, Align::Center);
        }
        if gate.is_empty() {
            p.text("Tocca + per un gate, poi spostalo col dito", pr.0, pr.1 + 4.0, pr.2, 18.0, 11.5, Weight::Semibold, MUTO, Align::Center);
        }
        self.colpi.push((Forma::R(pr), Azione::Banco(BanAz::Grafico)));
        // Sotto: i due assi e i comandi dei gate.
        let yb = area.1 + area.3 - 9.0 - 30.0;
        let quadro = 34.0;
        let n_tasti = if scelto.is_some() { 2.0 } else { 1.0 };
        let sw = (area.2 - 20.0 - 6.0 * (1.0 + n_tasti) - quadro * n_tasti) / 2.0;
        let mut xx = area.0 + 10.0;
        for (kk, par) in [(0u8, px), (1u8, py)] {
            let az = Azione::Banco(BanAz::Cito(CitAz::Asse(kk)));
            p.rrect_a(xx, yb, sw, 30.0, 8.0, BIANCO, if self.premuto == Some(az) { 0.2 } else { 0.1 });
            let t = p.ellipsize(&f.parametri[par].etichetta(), 12.0, Weight::Bold, sw - 30.0);
            p.text(&cedro::i18n::lit(&t), xx + 9.0, yb, sw - 30.0, 30.0, 12.0, Weight::Bold, BIANCO, Align::Left);
            p.icon(ICO_GIU, xx + sw - 21.0, yb + 8.0, 14.0, MUTO);
            self.colpi.push((Forma::R((xx, yb - 9.0, sw, 48.0)), az));
            xx += sw + 6.0;
        }
        let tasto = |s: &mut App, p: &mut Painter, ico: &str, az: Azione, xx: f32| {
            p.rrect_a(xx, yb - 2.0, quadro, quadro, 9.0, BIANCO, if s.premuto == Some(az) { 0.24 } else { 0.12 });
            p.icon(ico, xx + 7.0, yb + 5.0, 20.0, BIANCO);
            s.colpi.push((Forma::R((xx - 4.0, yb - 9.0, quadro + 8.0, 48.0)), az));
        };
        tasto(self, p, ICO_PIU, Azione::Banco(BanAz::Cito(CitAz::NuovoGate)), xx);
        if scelto.is_some() {
            tasto(self, p, ICO_X, Azione::Banco(BanAz::Cito(CitAz::TogliGate)), xx + quadro + 6.0);
        }
    }

    fn cito_statistiche(&mut self, p: &mut Painter, f: &Arc<Fcs>, d: &Arc<Vec<Vec<bool>>>, area: R) {
        let Some(b) = self.banco.as_ref() else { return };
        let gate = b.cito.gate.clone();
        let mostra = b.cito.mostra;
        let cols = [area.2 * 0.5, area.2 * 0.28, area.2 * 0.22];
        let x0 = area.0 + 8.0;
        let mut y = area.1 + 8.0;
        intestazione(p, x0, y, &cols, &["Popolazione", "Eventi", "%"]);
        y += 24.0;
        // Tutti, poi i gate in albero (figli sotto il padre, rientrati).
        let mut righe: Vec<(Option<usize>, usize)> = vec![(None, 0)];
        fn figli(g: &[Gate], padre: Option<usize>, liv: usize, out: &mut Vec<(Option<usize>, usize)>) {
            for i in 0..g.len() {
                if g[i].dentro == padre {
                    out.push((Some(i), liv));
                    figli(g, Some(i), liv + 1, out);
                }
            }
        }
        figli(&gate, None, 1, &mut righe);
        for (g, liv) in righe {
            if y + 34.0 > area.1 + area.3 {
                break;
            }
            let n = StatoCito::conta(d, g, f.eventi);
            let padre = StatoCito::conta(d, g.and_then(|i| gate[i].dentro), f.eventi);
            let nome = g.map(|i| gate[i].nome.clone()).unwrap_or_else(|| cedro::i18n::tr_string("Tutti"));
            let az = Azione::Banco(BanAz::Cito(CitAz::Mostra(g.map(|i| i as u8 + 1).unwrap_or(0))));
            let on = mostra == g;
            p.fill_a(area.0 + 1.0, y, area.2 - 2.0, 1.0, BIANCO, 0.08);
            if on || self.premuto == Some(az) {
                p.fill_a(area.0 + 1.0, y + 1.0, area.2 - 2.0, 33.0, BIANCO, 0.07);
            }
            let rientro = 12.0 * liv.saturating_sub(1) as f32;
            if let Some(i) = g {
                p.rrect(x0 + rientro, y + 13.0, 8.0, 8.0, 2.0, Some(COLORI_GATE[i % COLORI_GATE.len()]), None);
            }
            let tx = x0 + rientro + if g.is_some() { 13.0 } else { 0.0 };
            let t = p.ellipsize(&nome, 12.0, Weight::Semibold, cols[0] - (tx - x0) - 6.0);
            p.text(&cedro::i18n::lit(&t), tx, y, cols[0] - (tx - x0), 34.0, 12.0, Weight::Semibold, BIANCO, Align::Left);
            p.text(&intero(n), x0 + cols[0], y, cols[1], 34.0, 12.0, Weight::Semibold, BIANCO, Align::Left);
            p.text(&percento(n, padre).replace(" %", ""), x0 + cols[0] + cols[1], y, cols[2] - 16.0, 34.0, 12.0, Weight::Semibold, BIANCO, Align::Left);
            self.colpi.push((Forma::R((area.0, y, area.2, 34.0)), az));
            y += 34.0;
        }
        let nota = "Tocca una popolazione per guardarla nel grafico.";
        p.text(nota, area.0, area.1 + area.3 - 26.0, area.2, 18.0, 11.5, Weight::Semibold, MUTO, Align::Center);
    }

    fn cito_parametri(&mut self, p: &mut Painter, f: &Arc<Fcs>, area: R) {
        let cols = [area.2 * 0.34, area.2 * 0.3, area.2 * 0.36];
        let x0 = area.0 + 8.0;
        let mut y = area.1 + 8.0;
        intestazione(p, x0, y, &cols, &["Parametro", "Colorante", "Min–max"]);
        y += 24.0;
        for (i, par) in f.parametri.iter().enumerate() {
            if y + 32.0 > area.1 + area.3 {
                let resto = f.np() - i;
                p.text(&format!("+ {resto} {}", cedro::i18n::tr("altri")), x0, y, area.2 - 16.0, 24.0, 11.5, Weight::Semibold, MUTO, Align::Left);
                break;
            }
            p.fill_a(area.0 + 1.0, y, area.2 - 2.0, 1.0, BIANCO, 0.08);
            let ax = Asse::per(f, i, citometria::Scala::Logaritmica);
            let marc = if par.marcatore.is_empty() || par.marcatore == par.nome { "—".to_string() } else { par.marcatore.clone() };
            let cella = |p: &mut Painter, s: &str, x: f32, w: f32| {
                let t = p.ellipsize(s, 12.0, Weight::Semibold, w - 6.0);
                p.text(&cedro::i18n::lit(&t), x, y, w, 32.0, 12.0, Weight::Semibold, BIANCO, Align::Left);
            };
            cella(p, &par.nome, x0, cols[0]);
            cella(p, &marc, x0 + cols[0], cols[1]);
            let lo = if ax.lineare { 0.0 } else { ax.min_log };
            cella(p, &format!("{}–{}", citometria::numero_corto(lo), citometria::numero_corto(ax.max)), x0 + cols[0] + cols[1], cols[2] - 10.0);
            y += 32.0;
        }
    }

    /// L'elenco dei parametri che sale dal basso, per scegliere l'asse.
    fn foglio_parametri(&mut self, p: &mut Painter, w: f32, h: f32, k: &Cornice, f: &Fcs) {
        let quale = self.banco.as_ref().and_then(|b| b.cito.foglio).unwrap_or(0);
        let attuale = self.banco.as_ref().map(|b| if quale == 0 { b.cito.px } else { b.cito.py }).unwrap_or(0);
        let (ml, mt, mr, mb) = self.margini;
        p.fill_a(-ml, -mt, w + ml + mr, h + mt + mb, (0, 0, 0), 0.5);
        self.colpi.push((Forma::R((-ml, -mt, w + ml + mr, h + mt + mb)), Azione::Banco(BanAz::ChiudiFoglio)));
        let riga = 48.0;
        let fh = (64.0 + riga * f.np() as f32 + 16.0).min(h * 0.75);
        let y0 = h - fh;
        p.rrect(0.0, y0, w, fh + 30.0, 22.0, Some(k.p_sf), None);
        p.rrect(w / 2.0 - 20.0, y0 + 8.0, 40.0, 4.0, 2.0, Some(k.p_line), None);
        let titolo = if quale == 0 { "Parametro sull'asse X" } else { "Parametro sull'asse Y" };
        p.text(titolo, 18.0, y0 + 18.0, w - 36.0, 30.0, 16.0, Weight::Bold, k.p_ink, Align::Left);
        self.colpi.push((Forma::R((0.0, y0, w, fh)), Azione::Niente));
        let mut y = y0 + 56.0;
        for (i, par) in f.parametri.iter().enumerate() {
            if y + riga > h - 8.0 {
                break;
            }
            let az = Azione::Banco(BanAz::Cito(CitAz::Parametro(i as u16)));
            let on = i == attuale;
            if on || self.premuto == Some(az) {
                p.rrect(10.0, y, w - 20.0, riga - 4.0, 11.0, Some(if on { mix(k.p_sf, colore::CIT.1, 0.2) } else { k.p_alt }), None);
            }
            p.text(&cedro::i18n::lit(&par.etichetta()), 22.0, y, w - 70.0, riga - 4.0, 14.5, if on { Weight::Bold } else { Weight::Semibold }, k.p_ink, Align::Left);
            if on {
                p.icon(super::ICO_SPUNTA, w - 46.0, y + (riga - 4.0 - 22.0) / 2.0, 22.0, colore::CIT.0);
            }
            self.colpi.push((Forma::R((10.0, y, w - 20.0, riga - 4.0)), az));
            y += riga;
        }
        let _ = icona_grad;
    }
}

/// L'intestazione di una tabella sul fondo scuro (maiuscolo, grigio).
fn intestazione(p: &mut Painter, x: f32, y: f32, cols: &[f32], nomi: &[&str]) {
    let mut cx = x;
    for (w, n) in cols.iter().zip(nomi) {
        let t = cedro::i18n::tr(n).to_uppercase();
        p.text(&cedro::i18n::lit(&t), cx, y, *w, 20.0, 10.5, Weight::Bold, MUTO, Align::Left);
        cx += w;
    }
}
