//! Labs sul telefono: i dati degli strumenti di laboratorio (lettori di piastre, qPCR, spettrofotometri,
//! contacellule, multiplex), come «Converti dati e piastre» del computer (0.60). Il file si riconosce dal
//! contenuto (lo legge il motore, `cedro::strumenti`, con gli stessi 34 profili), al posto della miniatura si
//! vede la piastra con i valori veri, nel pannello si sceglie cosa esce (Excel, CSV, Allotrope) e in «Ruoli dei
//! pozzetti» si segnano col dito bianchi, standard, controlli e riferimenti. Il lavoro lo fa il motore con
//! l'azione «strumento», come sul computer; i valori letti non cambiano mai.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use cedro::strumenti::{self, excel, scelte, Lettura, Ruolo, Scelte, Tecnica};
use cedro::ui::gfx::{Align, Painter, Weight};
use cedro::ui::theme::mix;

use super::{intersezione, App, Azione, Effetto, Forma, R};

type Rgb = (u8, u8, u8);

const BIANCO: Rgb = (255, 255, 255);
const SC_INK: Rgb = (0xF4, 0xEF, 0xFA);
const SC_MUT: Rgb = (0xB9, 0xAD, 0xCA);
const LAB_C: Rgb = (0x13, 0x8F, 0x80);
const ICO_PIASTRA: &str = "M3 6h18v12H3zM7 10h.01M11 10h.01M15 10h.01M7 14h.01M11 14h.01M15 14h.01M19 10h.01M19 14h.01";
const ICO_XLS: &str = "M4 4h16v16H4zM4 9.5h16M4 15h16M10 4v16";
const ICO_CSV: &str = "M6 3h8l4 4v14H6zM14 3v5h4M9 12h6M9 15.5h6M9 19h3";
const ICO_ASM: &str = "M9 3h6M10 3v7L4 20h16l-6-10V3M8 15h8";
const ICO_ALTRO: &str = "M5 12h.01M12 12h.01M19 12h.01";
const ICO_INDIETRO: &str = "M15 5l-7 7 7 7";
const ICO_ANNULLA: &str = "M9 7L4 12l5 5M4 12h11a5 5 0 0 1 0 10h-2";
const ICO_INFO: &str = "M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18zM12 11v6M12 7.5h.01";
const ICO_SPUNTA: &str = "M5 12l5 5 9-10";

/// I tocchi dei dati degli strumenti.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StrAz {
    /// Excel (0), CSV (1), Allotrope (2): accende o spegne un'uscita.
    Uscita(u8),
    /// «Altro»: il foglio con le altre uscite e le opzioni di Allotrope.
    Altro,
    /// Una voce del foglio «Altro»: 0 CSV piatto, 1 Allotrope con i calcoli, 2 percorso completo, 3 controlla.
    Opzione(u8),
    ChiudiFoglio,
    /// Apre «Ruoli dei pozzetti».
    Ruoli,
    /// Il ruolo da dare ai pozzetti toccati: B, S, C, R o `-` (campione).
    Ruolo(char),
    /// La zona dei pozzetti (si tocca e si trascina).
    Piastra,
    /// Tutta una riga o una colonna della piastra.
    Riga(u8),
    Colonna(u8),
    Daltonici,
    MenoBianco,
    AnnullaRuolo,
    /// Chiude «Ruoli dei pozzetti».
    Fatto,
    /// Un'altra piastra della stessa lettura (−1 o +1).
    Gruppo(i8),
    /// Il bersaglio (fluoroforo, analita) mostrato sulla piastra, quando un pozzetto ne ha più di uno.
    Bersaglio(u8),
    /// «Copia per il quaderno» di un lavoro.
    Quaderno(u32),
    Niente,
}

/// Quello che si sa di un lavoro sui dati di uno strumento, per i Lavori e il quaderno.
#[derive(Clone, Debug)]
pub struct Esito {
    /// «Tecan Magellan · Sunrise · Lettore di piastre · Piastra 1 · 96 misure · 24/11/2026 14:05».
    pub strumento: String,
    /// Nome e impronta SHA-256 del file letto.
    pub origine: (String, String),
    pub note: Vec<scelte::Nota>,
}

/// «Ruoli dei pozzetti», a tutto schermo.
pub struct PaginaRuoli {
    pub path: PathBuf,
    /// Il ruolo che dà il dito.
    pub ruolo: char,
    /// I ruoli di prima di ogni tocco, per «Annulla».
    storia: Vec<Vec<(String, char)>>,
    /// I pozzetti toccati per ultimi (righe, colonne).
    ultimi: Vec<(usize, usize)>,
    /// Il riquadro dei pozzetti sullo schermo e il formato della piastra (righe, colonne).
    zona: R,
    formato: (usize, usize),
    /// Il dito è sui pozzetti.
    trascina: bool,
}

/// Lo stato dei dati degli strumenti: le scelte comuni a tutti i file e quelle di ognuno.
#[derive(Default)]
pub struct Strum {
    /// Le uscite e le opzioni (valgono per tutti i file; ruoli e strumento sono di ogni file).
    pub scelte: Scelte,
    pub ruoli: HashMap<PathBuf, Vec<(String, char)>>,
    pub gruppo: HashMap<PathBuf, usize>,
    /// Il bersaglio mostrato per file (indice in `bersagli`).
    pub bersaglio: HashMap<PathBuf, usize>,
    pub pagina: Option<PaginaRuoli>,
    /// Il foglio «Altro» è aperto.
    pub altro: bool,
    /// Gli esiti per lavoro.
    pub esiti: HashMap<u32, Esito>,
}

/// La scala dei colori della piastra: quella dell'anteprima approvata, o quella per daltonici dell'Excel.
fn colore(t: f32, daltonici: bool) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    if daltonici {
        let (b, m, h) = excel::scala(true);
        let c = |v: u32| ((v >> 16) as u8, (v >> 8) as u8, v as u8);
        return if t < 0.5 { mix(c(b), c(m), t * 2.0) } else { mix(c(m), c(h), (t - 0.5) * 2.0) };
    }
    const ST: [Rgb; 5] = [(27, 42, 74), (31, 111, 139), (47, 193, 181), (185, 224, 106), (255, 225, 90)];
    let x = t * 4.0;
    let i = (x.floor() as usize).min(3);
    mix(ST[i], ST[i + 1], x - i as f32)
}

fn luma(c: Rgb) -> f32 {
    (0.299 * c.0 as f32 + 0.587 * c.1 as f32 + 0.114 * c.2 as f32) / 255.0
}

/// Il colore dell'anello di un ruolo (come nell'anteprima).
fn colore_ruolo(r: Ruolo) -> Rgb {
    match r {
        Ruolo::Bianco => (0xF2, 0xF2, 0xF2),
        Ruolo::Standard => (0x6B, 0xD0, 0xFF),
        Ruolo::Controllo | Ruolo::ControlloPositivo | Ruolo::ControlloNegativo => (0x5B, 0xE0, 0x8F),
        Ruolo::Riferimento => (0xC9, 0xA2, 0xFF),
        Ruolo::Campione => (0x9A, 0xA0, 0xAA),
    }
}

fn nome_ruolo(c: char) -> &'static str {
    match c {
        'B' => "Bianco",
        'S' => "Standard",
        'C' => "Controllo",
        'R' => "Riferimento",
        _ => "Campione",
    }
}

/// I ruoli che si possono dare (la qPCR non ha bianchi né riferimenti).
fn ruoli_possibili(l: &Lettura) -> Vec<char> {
    if matches!(l.tecnica, Tecnica::Qpcr | Tecnica::Dpcr) {
        vec!['-', 'S', 'C']
    } else {
        vec!['-', 'B', 'S', 'C', 'R']
    }
}

/// Un numero come lo scrive chi legge: con la virgola, tranne in inglese.
fn num(v: f64, dec: usize) -> String {
    let mut s = format!("{v:.dec$}");
    if s.starts_with('-') && s[1..].chars().all(|c| c == '0' || c == '.') {
        s.remove(0);
    }
    if cedro::i18n::english() {
        s
    } else {
        s.replace('.', ",")
    }
}

fn decimali(lo: f64, hi: f64) -> usize {
    let m = lo.abs().max(hi.abs());
    if m <= 0.0 || !m.is_finite() {
        return 2;
    }
    (2 - m.log10().floor() as i32).clamp(0, 3) as usize
}

/// Il canale di una misura: il bersaglio scritto nel file o, se manca (CFX senza «Target»), il fluoroforo.
fn canale(m: &strumenti::Misura) -> Option<&str> {
    m.bersaglio.as_deref().or_else(|| {
        m.valori.iter().find(|v| v.chiave == "reporter dye setting").and_then(|v| match &v.dato {
            strumenti::Dato::Testo(t) if !t.trim().is_empty() => Some(t.trim()),
            _ => None,
        })
    })
}

fn pozzetto_di<'a>(l: &'a Lettura, g: usize, r: usize, c: usize, b: Option<&str>) -> Option<&'a strumenti::Misura> {
    l.gruppi.get(g)?.misure.iter().find(|m| !m.e_spettro() && b.is_none_or(|b| canale(m) == Some(b)) && m.pozzetto.as_deref().and_then(strumenti::pozzetto_rc) == Some((r, c)))
}

/// I bersagli diversi (fluorofori della qPCR, analiti) dei pozzetti di un gruppo, nell'ordine del file.
fn bersagli(l: &Lettura, g: usize) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for m in l.gruppi.get(g).map(|g| g.misure.as_slice()).unwrap_or(&[]) {
        if m.e_spettro() || m.pozzetto.is_none() {
            continue;
        }
        if let Some(b) = canale(m) {
            if !v.iter().any(|x| x == b) {
                v.push(b.to_string());
            }
        }
    }
    v
}

/// I pozzetti veri di una lettura (un pozzetto letto con due fluorofori conta una volta).
pub(crate) fn pozzetti_unici(l: &Lettura) -> usize {
    let mut v: Vec<(Option<&str>, &str)> = l.misure().filter(|m| !m.e_spettro()).filter_map(|m| m.pozzetto.as_deref().map(|p| (m.piastra.as_deref(), p))).collect();
    v.sort_unstable();
    v.dedup();
    v.len()
}

fn lit(s: &str) -> String {
    cedro::i18n::lit(s).to_string()
}

impl App {
    /// Il file di uno strumento mostrato adesso nel Converti (percorso e lettura).
    pub(super) fn strum_mostrato(&self) -> Option<(PathBuf, Arc<Lettura>)> {
        if self.casa.att != super::casa::Att::Conv || self.casa.laboratorio {
            return None;
        }
        let vis = self.casa.visibili();
        let k = *vis.get(self.casa.mostrato.min(vis.len().saturating_sub(1)))?;
        let v = &self.casa.coda[k];
        Some((v.path.clone(), v.strum.clone()?))
    }

    /// I file scelti che sono dati di uno strumento.
    pub(super) fn strum_scelti(&self) -> Vec<usize> {
        self.casa.scelti().into_iter().filter(|i| self.casa.coda[*i].strum.is_some()).collect()
    }

    /// Le scelte per un file: le uscite comuni, più i suoi ruoli.
    pub(super) fn strum_scelte_per(&self, path: &Path) -> Scelte {
        let mut s = self.strum.scelte.clone();
        s.ruoli = self.strum.ruoli.get(path).cloned().unwrap_or_default();
        s
    }

    fn strum_gruppo(&self, path: &Path, l: &Lettura) -> usize {
        self.strum.gruppo.get(path).copied().unwrap_or(0).min(l.gruppi.len().saturating_sub(1))
    }

    /// Il bersaglio mostrato sulla piastra (None se i pozzetti ne hanno uno solo) e tutti quelli del gruppo.
    fn strum_bersaglio(&self, path: &Path, l: &Lettura, g: usize) -> (Option<String>, Vec<String>) {
        let tutti = bersagli(l, g);
        if tutti.len() < 2 {
            return (None, tutti);
        }
        let k = self.strum.bersaglio.get(path).copied().unwrap_or(0).min(tutti.len() - 1);
        (Some(tutti[k].clone()), tutti)
    }

    /// I pozzetti con un ruolo (dati a mano o scritti nel file).
    fn strum_segnati(&self, path: &Path, l: &Lettura) -> (usize, bool) {
        let s = self.strum_scelte_per(path);
        let ruoli = s.ruoli_veri();
        let mut v: Vec<(Option<&str>, &str)> = l.misure().filter(|m| strumenti::ruolo_di(m, &ruoli) != Ruolo::Campione).filter_map(|m| m.pozzetto.as_deref().map(|p| (m.piastra.as_deref(), p))).collect();
        v.sort_unstable();
        v.dedup();
        let n = v.len();
        let dal_file = s.ruoli.is_empty() && l.misure().any(|m| m.ruolo_dal_file && m.ruolo != Ruolo::Campione);
        (n, dal_file)
    }

    /// Fa partire un lavoro «strumento» per ogni file di strumento scelto.
    pub(super) fn avvia_strumenti(&mut self) -> Effetto {
        let scelti = self.strum_scelti();
        let mut compiti = Vec::new();
        for i in scelti {
            let v = self.casa.coda[i].clone();
            let Some(l) = v.strum.clone() else { continue };
            let sc = self.strum_scelte_per(&v.path);
            let opts = cedro::Options { strumento: sc.clone(), ..Default::default() };
            self.file = Some(super::Archivio { path: v.path.clone(), nome: v.nome.clone(), dim: v.dim });
            self.kind = v.kind;
            if let Effetto::Converti { voce, web, id, file, azione, qualita, prog, opts, unisci } = self.avvia_con("strumento", "Dati dello strumento", true, Some(Box::new(opts)), Vec::new()) {
                self.casa.coda[i].lavoro = Some(id);
                // Le note per chi converte: le stesse che il computer mostra a lavoro finito.
                let note = scelte::prepara(&l, &sc, &v.path.display().to_string(), "", ';').map(|u| scelte::note(&l, &u, &sc)).unwrap_or_default();
                let strumento = [scelte::nome_strumento(&l), scelte::riga_lettura(&l)].join(" · ");
                self.strum.esiti.insert(id, Esito { strumento, origine: (l.file.clone(), l.sha256.clone()), note });
                compiti.push(super::Compito { voce, web, id, file, azione, qualita, prog, opts, unisci });
            }
        }
        self.file = None;
        self.sopra = Some(super::Scheda::Lavori);
        Effetto::Tanti(compiti)
    }

    /// Il testo per il quaderno di laboratorio di un lavoro sui dati di uno strumento.
    pub(super) fn strum_quaderno(&self, id: u32) -> Option<String> {
        let e = self.strum.esiti.get(&id)?;
        let l = self.lavori.iter().find(|l| l.id == id)?;
        let outputs: Vec<String> = self.uscite.get(&id).map(|v| v.iter().map(|o| o.1.clone()).collect()).unwrap_or_default();
        let caso = self.labs.casi.get(&id).cloned().unwrap_or_default();
        Some(cedro::caso::Lavoro { when: l.quando, what: l.etichetta.clone(), caso, outputs, strumento: e.strumento.clone(), origini: vec![e.origine.clone()] }.per_quaderno())
    }

    pub(super) fn azione_strum(&mut self, az: StrAz) -> Effetto {
        match az {
            StrAz::Uscita(k) => {
                let s = &mut self.strum.scelte;
                let v = match k {
                    0 => &mut s.excel,
                    1 => &mut s.csv,
                    _ => &mut s.asm,
                };
                *v = !*v;
                // Almeno un'uscita resta accesa.
                if !s.esce_qualcosa() {
                    s.excel = true;
                }
            }
            StrAz::Altro => self.strum.altro = true,
            StrAz::ChiudiFoglio => self.strum.altro = false,
            StrAz::Opzione(k) => {
                let s = &mut self.strum.scelte;
                match k {
                    0 => s.piatto = !s.piatto,
                    1 => s.asm_calcoli = !s.asm_calcoli,
                    2 => s.asm_percorso = !s.asm_percorso,
                    _ => s.asm_controlla = !s.asm_controlla,
                }
                if !s.esce_qualcosa() {
                    s.excel = true;
                }
            }
            StrAz::Ruoli => {
                if let Some((path, l)) = self.strum_mostrato() {
                    let g = self.strum_gruppo(&path, &l);
                    self.strum.pagina = Some(PaginaRuoli { path, ruolo: ruoli_possibili(&l).get(1).copied().unwrap_or('S'), storia: Vec::new(), ultimi: Vec::new(), zona: (0.0, 0.0, 0.0, 0.0), formato: l.formato(g), trascina: false });
                    self.scorri = 0.0;
                }
            }
            StrAz::Ruolo(c) => {
                if let Some(pg) = self.strum.pagina.as_mut() {
                    // Si cambia solo il ruolo che dà il dito: i pozzetti già segnati restano com'erano.
                    pg.ruolo = c;
                    pg.ultimi.clear();
                }
            }
            StrAz::Riga(r) => {
                if let Some(pg) = self.strum.pagina.as_ref() {
                    let v: Vec<_> = (0..pg.formato.1).map(|c| (r as usize, c)).collect();
                    self.strum_segna(&v, true);
                }
            }
            StrAz::Colonna(c) => {
                if let Some(pg) = self.strum.pagina.as_ref() {
                    let v: Vec<_> = (0..pg.formato.0).map(|r| (r, c as usize)).collect();
                    self.strum_segna(&v, true);
                }
            }
            StrAz::Daltonici => self.strum.scelte.daltonici = !self.strum.scelte.daltonici,
            StrAz::MenoBianco => self.strum.scelte.meno_bianco = !self.strum.scelte.meno_bianco,
            StrAz::AnnullaRuolo => {
                if let Some(pg) = self.strum.pagina.as_mut() {
                    if let Some(prima) = pg.storia.pop() {
                        let path = pg.path.clone();
                        pg.ultimi.clear();
                        self.strum.ruoli.insert(path, prima);
                    }
                }
            }
            StrAz::Fatto => {
                self.strum.pagina = None;
                self.scorri = 0.0;
            }
            StrAz::Gruppo(d) => {
                let path_l = self.strum.pagina.as_ref().map(|p| p.path.clone()).and_then(|p| self.casa.coda.iter().find(|v| v.path == p).and_then(|v| v.strum.clone()).map(|l| (p, l))).or_else(|| self.strum_mostrato());
                if let Some((path, l)) = path_l {
                    let n = l.gruppi.len() as i32;
                    let g = (self.strum_gruppo(&path, &l) as i32 + d as i32).rem_euclid(n.max(1)) as usize;
                    self.strum.gruppo.insert(path, g);
                    if let Some(pg) = self.strum.pagina.as_mut() {
                        pg.formato = l.formato(g);
                        pg.ultimi.clear();
                    }
                }
            }
            StrAz::Bersaglio(k) => {
                let path_l = self.strum.pagina.as_ref().map(|p| p.path.clone()).and_then(|p| self.casa.coda.iter().find(|v| v.path == p).and_then(|v| v.strum.clone()).map(|l| (p, l))).or_else(|| self.strum_mostrato());
                if let Some((path, _)) = path_l {
                    self.strum.bersaglio.insert(path, k as usize);
                }
            }
            StrAz::Quaderno(id) => {
                if let Some(t) = self.strum_quaderno(id) {
                    return Effetto::Copia(t);
                }
            }
            StrAz::Piastra | StrAz::Niente => {}
        }
        Effetto::Ridisegna
    }

    /// Dà il ruolo scelto ai pozzetti `v` (con `nuovo`, un passo nuovo per «Annulla»).
    fn strum_segna(&mut self, v: &[(usize, usize)], nuovo: bool) {
        let Some(pg) = self.strum.pagina.as_mut() else { return };
        let path = pg.path.clone();
        let ruolo = pg.ruolo;
        let Some(l) = self.casa.coda.iter().find(|x| x.path == path).and_then(|x| x.strum.clone()) else { return };
        let g = self.strum.gruppo.get(&path).copied().unwrap_or(0).min(l.gruppi.len().saturating_sub(1));
        let mut sc = Scelte { ruoli: self.strum.ruoli.get(&path).cloned().unwrap_or_default(), ..Default::default() };
        if nuovo {
            pg.storia.push(sc.ruoli.clone());
            pg.ultimi.clear();
        }
        for &(r, c) in v {
            // Solo i pozzetti che ci sono: i valori dello strumento non si toccano, si segna il ruolo.
            if pozzetto_di(&l, g, r, c, None).is_none() {
                continue;
            }
            let nome = strumenti::pozzetto_nome(r, c);
            sc.segna(&nome, scelte::ruolo_da_lettera(ruolo).unwrap_or(Ruolo::Campione));
            if !pg.ultimi.contains(&(r, c)) {
                pg.ultimi.push((r, c));
            }
        }
        self.strum.ruoli.insert(path, sc.ruoli);
    }

    fn strum_pozzetto_a(&self, x: f32, y: f32) -> Option<(usize, usize)> {
        let pg = self.strum.pagina.as_ref()?;
        let (zx, zy, zw, zh) = pg.zona;
        if zw <= 0.0 || zh <= 0.0 || x < zx || y < zy || x >= zx + zw || y >= zy + zh {
            return None;
        }
        let (righe, colonne) = pg.formato;
        let c = (((x - zx) / zw) * colonne as f32).floor().clamp(0.0, colonne as f32 - 1.0) as usize;
        let r = (((y - zy) / zh) * righe as f32).floor().clamp(0.0, righe as f32 - 1.0) as usize;
        Some((r, c))
    }

    /// Il dito giù sui pozzetti di «Ruoli dei pozzetti».
    pub(super) fn strum_giu(&mut self, x: f32, y: f32) -> bool {
        let Some(p) = self.strum_pozzetto_a(x, y) else { return false };
        self.strum_segna(&[p], true);
        if let Some(pg) = self.strum.pagina.as_mut() {
            pg.trascina = true;
        }
        true
    }

    pub(super) fn strum_muovi(&mut self, x: f32, y: f32) -> bool {
        if !self.strum.pagina.as_ref().is_some_and(|p| p.trascina) {
            return false;
        }
        if let Some(p) = self.strum_pozzetto_a(x, y) {
            if !self.strum.pagina.as_ref().is_some_and(|pg| pg.ultimi.contains(&p)) {
                self.strum_segna(&[p], false);
            }
        }
        true
    }

    pub(super) fn strum_su(&mut self) -> bool {
        match self.strum.pagina.as_mut() {
            Some(pg) if pg.trascina => {
                pg.trascina = false;
                true
            }
            _ => false,
        }
    }

    // ---------------------------------------------------------------- disegno

    /// La piastra sul fondo scuro: titolo, pozzetti con i valori e i ruoli, scala e legenda. Restituisce il
    /// riquadro dei pozzetti.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn disegna_piastra(&mut self, p: &mut Painter, rc: R, path: &Path, l: &Lettura, scelti: &[(usize, usize)], titolo_fisso: Option<String>, vista: R) -> R {
        let g = self.strum_gruppo(path, l);
        let Some(gr) = l.gruppi.get(g) else { return (0.0, 0.0, 0.0, 0.0) };
        let sc = self.strum_scelte_per(path);
        let ruoli = sc.ruoli_veri();
        let (righe, colonne) = l.formato(g);
        let bianco = if sc.meno_bianco { excel::media_bianchi(l, g, &ruoli) } else { None };
        let valore = |m: &strumenti::Misura| l.valore(m).map(|v| v - bianco.unwrap_or(0.0));
        let (bers, tutti_b) = self.strum_bersaglio(path, l, g);
        let vals: Vec<f64> = gr.misure.iter().filter(|m| !m.e_spettro() && bers.as_deref().is_none_or(|b| canale(m) == Some(b))).filter_map(valore).collect();
        let (lo, hi) = vals.iter().fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
        let (lo, hi) = if vals.is_empty() { (0.0, 1.0) } else { (lo, hi) };
        let dec = decimali(lo, hi);
        let (x, w) = (rc.0, rc.2);
        let mut y = rc.1;
        // Il titolo: la piastra e la lettura; con più piastre, le frecce per cambiarla.
        let titolo = titolo_fisso.unwrap_or_else(|| lit(if gr.titolo.is_empty() { l.nome } else { &gr.titolo }));
        let piu = l.gruppi.len() > 1;
        let fw = if piu { 76.0 } else { 0.0 };
        let t = p.ellipsize(&titolo, 13.5, Weight::Bold, w * 0.58 - fw);
        p.text(&t, x, y, w * 0.58 - fw, 22.0, 13.5, Weight::Bold, SC_INK, Align::Left);
        let mut sotto: Vec<String> = Vec::new();
        if !l.unita.is_empty() {
            sotto.push(lit(&l.unita));
        }
        if let Some(q) = gr.quando.as_deref() {
            sotto.push(lit(&q.replace('T', " ").chars().take(16).collect::<String>()));
        }
        if bianco.is_some() {
            sotto.push(cedro::i18n::tr_string("meno il bianco"));
        }
        let s = p.ellipsize(&sotto.join(" · "), 11.0, Weight::Regular, w * 0.42);
        p.text(&s, x + w * 0.58, y, w * 0.42, 22.0, 11.0, Weight::Regular, SC_MUT, Align::Right);
        if piu {
            let bx = x + w * 0.58 - fw + 4.0;
            let lab = format!("{}/{}", g + 1, l.gruppi.len());
            for (k, (r, a)) in [((bx, y - 6.0, 26.0, 34.0), StrAz::Gruppo(-1)), ((bx + 46.0, y - 6.0, 26.0, 34.0), StrAz::Gruppo(1))].into_iter().enumerate() {
                p.icon(if k == 0 { ICO_INDIETRO } else { "M9 5l7 7-7 7" }, r.0 + 3.0, r.1 + 10.0, 14.0, SC_INK);
                self.colpo(r, Azione::Strum(a), vista);
            }
            p.text(&lab, bx + 22.0, y, 28.0, 22.0, 11.0, Weight::Bold, SC_MUT, Align::Center);
        }
        y += 26.0;
        // Più bersagli negli stessi pozzetti (FAM e VIC della qPCR): uno alla volta, a gettoni.
        if tutti_b.len() > 1 {
            let mut bx = x;
            for (k, b) in tutti_b.iter().enumerate() {
                let t = lit(b);
                let tw = p.measure(&t, 12.0, Weight::Bold) + 22.0;
                if bx + tw > x + w {
                    break;
                }
                let on = bers.as_deref() == Some(b.as_str());
                let r = (bx, y, tw, 26.0);
                p.rrect(r.0, r.1, r.2, r.3, 13.0, Some(if on { BIANCO } else { (0x2E, 0x27, 0x38) }), Some(((0x4A, 0x42, 0x56), 1.0)));
                p.text(&t, r.0, r.1, r.2, r.3, 12.0, Weight::Bold, if on { (0x1B, 0x13, 0x25) } else { SC_INK }, Align::Center);
                self.colpo((r.0, r.1 - 8.0, r.2, r.3 + 16.0), Azione::Strum(StrAz::Bersaglio(k as u8)), vista);
                bx += tw + 6.0;
            }
            y += 34.0;
        }
        // La griglia: lettera della riga a sinistra, numero della colonna sopra.
        let (hw, hh) = (14.0f32, 13.0f32);
        let legenda_h = 50.0;
        let avail_w = w - hw;
        let avail_h = (rc.3 - (y - rc.1) - hh - legenda_h).max(40.0);
        let gap = if colonne > 24 { 1.0 } else { 2.0 };
        let cw = ((avail_w - gap * (colonne as f32 - 1.0)) / colonne as f32).clamp(3.0, 48.0);
        let ch = ((avail_h - gap * (righe as f32 - 1.0)) / righe as f32).clamp(3.0, 40.0);
        let lato = cw.min(ch * 1.25);
        let alto = ch.min(lato);
        let (gw, gh) = (lato * colonne as f32 + gap * (colonne as f32 - 1.0), alto * righe as f32 + gap * (righe as f32 - 1.0));
        let gx = x + hw + ((avail_w - gw) / 2.0).max(0.0);
        let gy = y + hh;
        let attiva = self.strum.pagina.is_some();
        let passo_c = if lato < 16.0 { ((16.0 / (lato + gap)).ceil() as usize).max(1) } else { 1 };
        for c in 0..colonne {
            let cx = gx + c as f32 * (lato + gap);
            if c % passo_c == 0 {
                p.text(&(c + 1).to_string(), cx - 4.0, y, lato + 8.0, hh, 9.0, Weight::Semibold, SC_MUT, Align::Center);
            }
            if attiva {
                self.colpo((cx, y - 6.0, lato + gap, hh + 6.0), Azione::Strum(StrAz::Colonna(c as u8)), vista);
            }
        }
        for r in 0..righe {
            let ry = gy + r as f32 * (alto + gap);
            let nome = strumenti::pozzetto_nome(r, 0);
            p.text(nome.trim_end_matches(|c: char| c.is_ascii_digit()), gx - hw - 2.0, ry, hw, alto, 9.0, Weight::Semibold, SC_MUT, Align::Center);
            if attiva {
                self.colpo((gx - hw - 8.0, ry, hw + 8.0, alto + gap), Azione::Strum(StrAz::Riga(r as u8)), vista);
            }
        }
        let size = if lato >= 30.0 { 9.5 } else if lato >= 24.0 { 8.0 } else { 7.0 };
        let mut presenti: Vec<Ruolo> = Vec::new();
        for r in 0..righe {
            for c in 0..colonne {
                let (wx, wy) = (gx + c as f32 * (lato + gap), gy + r as f32 * (alto + gap));
                let Some(m) = pozzetto_di(l, g, r, c, bers.as_deref()) else {
                    p.rrect(wx, wy, lato, alto, 4.0, None, Some(((0x3A, 0x33, 0x44), 1.0)));
                    continue;
                };
                let v = valore(m);
                let (fondo, testo) = match v {
                    Some(v) => (colore(((v - lo) / (hi - lo).max(1e-12)) as f32, sc.daltonici), num(v, dec)),
                    None => ((70, 62, 84), l.testo(m).map(|t| if t.eq_ignore_ascii_case("undetermined") { "n.d.".to_string() } else { lit(&t) }).unwrap_or_default()),
                };
                p.rrect(wx, wy, lato, alto, 4.0, Some(fondo), None);
                if lato >= 20.0 && !testo.is_empty() {
                    let fg = if luma(fondo) > 0.55 { (0x1B, 0x13, 0x25) } else { BIANCO };
                    let t = if p.measure(&testo, size, Weight::Bold) <= lato - 2.0 { testo } else { v.map(|v| num(v, dec.saturating_sub(1))).unwrap_or(testo) };
                    p.text(&t, wx - 2.0, wy, lato + 4.0, alto, size, Weight::Bold, fg, Align::Center);
                }
                let ruolo = strumenti::ruolo_di(m, &ruoli);
                if ruolo != Ruolo::Campione {
                    p.rrect(wx - 1.0, wy - 1.0, lato + 2.0, alto + 2.0, 5.0, None, Some((colore_ruolo(ruolo), 1.8)));
                    let base = match ruolo {
                        Ruolo::ControlloPositivo | Ruolo::ControlloNegativo => Ruolo::Controllo,
                        x => x,
                    };
                    if !presenti.contains(&base) {
                        presenti.push(base);
                    }
                }
                if scelti.contains(&(r, c)) {
                    p.rrect(wx - 2.5, wy - 2.5, lato + 5.0, alto + 5.0, 6.0, None, Some((BIANCO, 2.6)));
                }
            }
        }
        let griglia = (gx, gy, gw, gh);
        // Sotto: la scala dei colori e la legenda dei ruoli.
        let sy = gy + gh + 8.0;
        if !vals.is_empty() {
            let (lt, ht) = (num(lo, dec), num(hi, dec));
            let lw = p.measure(&lt, 10.5, Weight::Semibold);
            let bw = (w * 0.34).min(130.0);
            p.text(&lt, x, sy, lw + 2.0, 14.0, 10.5, Weight::Semibold, SC_MUT, Align::Left);
            let bx = x + lw + 6.0;
            for k in 0..24 {
                p.fill(bx + bw * k as f32 / 24.0, sy + 3.0, bw / 24.0 + 0.5, 8.0, colore(k as f32 / 23.0, sc.daltonici));
            }
            let unita = if l.unita.is_empty() { String::new() } else { format!(" {}", lit(&l.unita)) };
            p.text(&format!("{ht}{unita}"), bx + bw + 6.0, sy, w - bw - lw - 12.0, 14.0, 10.5, Weight::Semibold, SC_MUT, Align::Left);
        }
        let mut lx = x;
        let ly = sy + 18.0;
        presenti.sort_by_key(|r| match r {
            Ruolo::Standard => 0,
            Ruolo::Bianco => 1,
            Ruolo::Controllo => 2,
            _ => 3,
        });
        for r in presenti {
            let nome = cedro::i18n::tr(match r {
                Ruolo::Standard => "Standard",
                Ruolo::Bianco => "Bianco",
                Ruolo::Controllo => "Controllo",
                Ruolo::Riferimento => "Riferimento",
                _ => "Campione",
            });
            let tw = p.measure(&nome, 10.5, Weight::Semibold);
            if lx + tw + 22.0 > x + w {
                break;
            }
            p.rrect(lx, ly + 2.0, 10.0, 10.0, 3.0, None, Some((colore_ruolo(r), 1.6)));
            p.text(&nome, lx + 14.0, ly, tw + 4.0, 14.0, 10.5, Weight::Semibold, SC_INK, Align::Left);
            lx += tw + 26.0;
        }
        griglia
    }

    /// Nel pannello chiaro: lo strumento riconosciuto, le uscite e i ruoli. Restituisce la y a cui è arrivato.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn pannello_strum(&mut self, p: &mut Painter, ix: f32, mut cy: f32, iw: f32, c: Rgb, vista: R, fmt_h: f32, riga: f32, gap: f32) -> f32 {
        let Some((path, l)) = self.strum_mostrato() else { return cy };
        let q = super::tinte::pannello(self.tema);
        // Lo strumento riconosciuto dal contenuto.
        let card = (ix, cy, iw, 54.0);
        p.rrect(card.0, card.1, card.2, card.3, 12.0, Some(q.alt), Some((q.line, 1.0)));
        p.rrect_vgrad(card.0 + 9.0, card.1 + 9.0, 36.0, 36.0, 10.0, mix(LAB_C, BIANCO, 0.3), LAB_C);
        p.icon(ICO_PIASTRA, card.0 + 15.0, card.1 + 15.0, 24.0, BIANCO);
        let nome = p.ellipsize(&lit(&scelte::nome_strumento(&l)), 14.0, Weight::Bold, iw - 64.0);
        p.text(&nome, card.0 + 54.0, card.1 + 8.0, iw - 62.0, 20.0, 14.0, Weight::Bold, q.ink, Align::Left);
        let sotto = format!("{} · {}", cedro::i18n::tr(l.tecnica.nome()), cedro::i18n::tr("riconosciuto dal contenuto"));
        let sotto = p.ellipsize(&sotto, 11.5, Weight::Regular, iw - 62.0);
        p.text(&sotto, card.0 + 54.0, card.1 + 28.0, iw - 62.0, 18.0, 11.5, Weight::Regular, q.mut_, Align::Left);
        cy += card.3 + gap;
        // Le uscite: Excel, CSV, Allotrope e «Altro».
        let s = self.strum.scelte.clone();
        let altri = s.piatto as usize + s.asm_calcoli as usize + s.asm_percorso as usize;
        let voci: [(&str, &str, &str, bool, StrAz); 4] = [
            (ICO_XLS, "Excel", "Mappa", s.excel, StrAz::Uscita(0)),
            (ICO_CSV, "CSV", "pozzetti", s.csv, StrAz::Uscita(1)),
            (ICO_ASM, "Allotrope", "ASM", s.asm, StrAz::Uscita(2)),
            (ICO_ALTRO, "Altro", if altri > 0 { "+" } else { "" }, false, StrAz::Altro),
        ];
        let cw = (iw - 3.0 * 6.0) / 4.0;
        for (k, (ico, nome, piccolo, on, az)) in voci.into_iter().enumerate() {
            let r = (ix + k as f32 * (cw + 6.0), cy, cw, fmt_h);
            let prem = self.premuto == Some(Azione::Strum(az));
            p.rrect(r.0, r.1, r.2, r.3, 11.0, Some(if on { mix(q.sf, c, 0.14) } else if prem { q.line } else { q.alt }), Some(if on { (c, 2.0) } else { (q.line, 1.0) }));
            let colore_ico = if k == 3 { q.mut_ } else { [(0x1E, 0x7A, 0x45), (0x2B, 0x6F, 0xD3), (0x0F, 0x7F, 0x7A)][k] };
            p.rrect_vgrad(r.0 + (r.2 - 26.0) / 2.0, r.1 + 7.0, 26.0, 26.0, 8.0, mix(colore_ico, BIANCO, 0.3), colore_ico);
            p.icon(ico, r.0 + (r.2 - 16.0) / 2.0, r.1 + 12.0, 16.0, BIANCO);
            let t = p.ellipsize(&cedro::i18n::tr(nome), 12.0, Weight::Bold, r.2 - 4.0);
            p.text(&t, r.0, r.1 + 35.0, r.2, 14.0, 12.0, Weight::Bold, q.ink, Align::Center);
            if !piccolo.is_empty() {
                p.text(&cedro::i18n::tr(piccolo), r.0, r.1 + 48.0, r.2, 12.0, 9.5, Weight::Semibold, q.mut_, Align::Center);
            }
            if on {
                p.circle(r.0 + r.2 - 9.0, r.1 + 9.0, 6.0, Some(c), None);
                p.icon(ICO_SPUNTA, r.0 + r.2 - 14.0, r.1 + 4.0, 10.0, BIANCO);
            }
            self.colpo(r, Azione::Strum(az), vista);
        }
        cy += fmt_h + gap;
        // I ruoli dei pozzetti: si aprono a tutto schermo.
        if l.a_piastra() {
            let (n, dal_file) = self.strum_segnati(&path, &l);
            let valore = match (n, dal_file) {
                (0, _) => cedro::i18n::tr_string("Nessuno"),
                (n, true) => format!("{} · {n} {}", cedro::i18n::tr("Dal file"), cedro::i18n::tr(if n == 1 { "segnato" } else { "segnati" })),
                (n, false) => format!("{n} {}", cedro::i18n::tr(if n == 1 { "segnato" } else { "segnati" })),
            };
            self.riga_scelta(p, ix, cy, iw, "Ruoli dei pozzetti", &valore, Azione::Strum(StrAz::Ruoli), vista);
            cy += riga + gap;
        }
        cy
    }

    /// L'altezza della parte dello strumento nel pannello (con le stesse misure del disegno).
    pub(super) fn altezza_strum(&self, fmt_h: f32, riga: f32, gap: f32) -> f32 {
        let a_piastra = self.strum_mostrato().is_some_and(|(_, l)| l.a_piastra());
        54.0 + gap + fmt_h + gap + if a_piastra { riga + gap } else { 0.0 }
    }

    /// «Ruoli dei pozzetti», a tutto schermo: la piastra in alto, i ruoli e le opzioni sotto.
    pub(super) fn pagina_ruoli(&mut self, p: &mut Painter, w: f32, h: f32) {
        let Some(path) = self.strum.pagina.as_ref().map(|p| p.path.clone()) else { return };
        let Some(l) = self.casa.coda.iter().find(|v| v.path == path).and_then(|v| v.strum.clone()) else {
            self.strum.pagina = None;
            return;
        };
        let tinta = self.tema.tint();
        let q = super::tinte::pannello(self.tema);
        let c = LAB_C;
        p.fill(0.0, 0.0, w, h, tinta.frame);
        let vista = (0.0, 0.0, w, h);
        // In alto: indietro e il titolo, Annulla a destra.
        let back = (4.0, 4.0, w * 0.6, 48.0);
        p.icon(ICO_INDIETRO, back.0 + 8.0, back.1 + 12.0, 24.0, tinta.ink);
        p.text(&cedro::i18n::tr("Ruoli dei pozzetti"), back.0 + 38.0, back.1, back.2 - 40.0, back.3, 17.0, Weight::Bold, tinta.ink, Align::Left);
        self.colpo(back, Azione::Strum(StrAz::Fatto), vista);
        let pg_storia = self.strum.pagina.as_ref().is_some_and(|p| !p.storia.is_empty());
        let ub = (w - 52.0, 6.0, 44.0, 44.0);
        p.icon(ICO_ANNULLA, ub.0 + 10.0, ub.1 + 10.0, 24.0, if pg_storia { tinta.ink } else { mix(tinta.ink, tinta.frame, 0.6) });
        if pg_storia {
            self.colpo(ub, Azione::Strum(StrAz::AnnullaRuolo), vista);
        }
        // La piastra, sul palco scuro.
        let pad = 10.0;
        let ruoli = ruoli_possibili(&l);
        let righe_chip = if ruoli.len() > 3 { 2.0 } else { 1.0 };
        let panel_h = 14.0 + 30.0 + righe_chip * 44.0 + 2.0 + 2.0 * 46.0 + 64.0 + 52.0 + 18.0;
        let stage = (pad, 56.0, w - 2.0 * pad, (h - 56.0 - panel_h - 8.0).max(200.0));
        p.rrect(stage.0, stage.1, stage.2, stage.3, 17.0, Some((0x09, 0x07, 0x0C)), None);
        p.push_clip(stage.0, stage.1, stage.2, stage.3);
        p.glow(stage.0 + stage.2 / 2.0, stage.1 + stage.3 * 0.42, stage.2 * 0.72, mix(c, BIANCO, 0.3), 0.35);
        p.pop_clip();
        let ultimi = self.strum.pagina.as_ref().map(|p| p.ultimi.clone()).unwrap_or_default();
        let scelti_txt = if ultimi.is_empty() {
            cedro::i18n::tr_string("Tocca o trascina")
        } else {
            let mut v: Vec<String> = ultimi.iter().take(6).map(|(r, c)| strumenti::pozzetto_nome(*r, *c)).collect();
            if ultimi.len() > 6 {
                v.push("…".into());
            }
            format!("{} {}", cedro::i18n::tr("Scelti:"), v.join(", "))
        };
        let inner = (stage.0 + 12.0, stage.1 + 12.0, stage.2 - 24.0, stage.3 - 20.0);
        let griglia = self.disegna_piastra(p, inner, &path, &l, &ultimi, Some(scelti_txt), vista);
        if let Some(pg) = self.strum.pagina.as_mut() {
            pg.zona = griglia;
            pg.formato = l.formato(self.strum.gruppo.get(&path).copied().unwrap_or(0).min(l.gruppi.len().saturating_sub(1)));
        }
        self.colpo(griglia, Azione::Strum(StrAz::Piastra), vista);
        // Il pannello chiaro.
        let py = stage.1 + stage.3 + 8.0;
        let pr = (pad, py, w - 2.0 * pad, h - py - 8.0);
        p.shadow_pieno(pr.0, pr.1, pr.2, pr.3, 17.0, 14.0, 0.32, -3.0);
        p.rrect(pr.0, pr.1, pr.2, pr.3, 17.0, Some(q.sf), None);
        let (ix, iw) = (pr.0 + 12.0, pr.2 - 24.0);
        let mut y = pr.1 + 14.0;
        p.text(&cedro::i18n::tr("Ruolo da dare"), ix, y, iw, 22.0, 14.5, Weight::Bold, q.ink, Align::Left);
        y += 30.0;
        let scelto = self.strum.pagina.as_ref().map(|p| p.ruolo).unwrap_or('S');
        let mut x = ix;
        let mut riga = 0;
        for r in ruoli {
            let nome = cedro::i18n::tr(nome_ruolo(r));
            let tw = p.measure(&nome, 13.0, Weight::Bold) + 40.0;
            if x + tw > ix + iw {
                x = ix;
                riga += 1;
                y += 44.0;
            }
            let b = (x, y, tw, 38.0);
            let on = r == scelto;
            p.rrect(b.0, b.1, b.2, b.3, 19.0, Some(if on { mix(q.sf, c, 0.16) } else { q.alt }), Some(if on { (c, 2.0) } else { (q.line, 1.0) }));
            let col = if r == '-' { (0x3A, 0x4A, 0x6A) } else { colore_ruolo(scelte::ruolo_da_lettera(r).unwrap_or(Ruolo::Campione)) };
            p.rrect(b.0 + 12.0, b.1 + 12.0, 14.0, 14.0, 4.0, Some(if r == '-' { col } else { mix(col, (0, 0, 0), 0.08) }), Some(((0x88, 0x88, 0x99), 1.0)));
            p.text(&nome, b.0 + 32.0, b.1, b.2 - 36.0, b.3, 13.0, Weight::Bold, q.ink, Align::Left);
            self.colpo(b, Azione::Strum(StrAz::Ruolo(r)), vista);
            x += tw + 8.0;
        }
        let _ = riga;
        y += 46.0;
        for (nome, on, az) in [("Colori per daltonici", self.strum.scelte.daltonici, StrAz::Daltonici), ("Sottrai il bianco", self.strum.scelte.meno_bianco, StrAz::MenoBianco)] {
            p.text(&cedro::i18n::tr(nome), ix, y, iw - 60.0, 40.0, 14.0, Weight::Semibold, q.ink, Align::Left);
            let s = (ix + iw - 48.0, y + 8.0, 46.0, 26.0);
            p.rrect(s.0, s.1, s.2, s.3, 13.0, Some(if on { c } else { q.line }), None);
            p.circle(if on { s.0 + s.2 - 13.0 } else { s.0 + 13.0 }, s.1 + 13.0, 10.0, Some(BIANCO), None);
            self.colpo((ix, y, iw, 42.0), Azione::Strum(az), vista);
            y += 46.0;
        }
        // Cosa resta com'è.
        let wr = (ix, y + 2.0, iw, 52.0);
        p.rrect(wr.0, wr.1, wr.2, wr.3, 10.0, Some(mix(q.sf, (0xE0, 0xA8, 0x2E), 0.12)), None);
        p.icon(ICO_INFO, wr.0 + 10.0, wr.1 + 14.0, 20.0, (0xB8, 0x78, 0x0A));
        p.text_wrap(&cedro::i18n::tr("Quello che calcola Cedro va in un foglio a parte e lo dice. I valori letti restano quelli dello strumento."), wr.0 + 38.0, wr.1 + 7.0, wr.2 - 46.0, 11.5, Weight::Regular, q.ink, 15.5, 3);
        y += 64.0;
        let (n, _) = self.strum_segnati(&path, &l);
        let b = (ix, y, iw, 52.0);
        let prem = self.premuto == Some(Azione::Strum(StrAz::Fatto));
        p.rrect_vgrad(b.0, b.1, b.2, b.3, 14.0, if prem { c } else { mix(c, BIANCO, 0.18) }, if prem { mix(c, (0, 0, 0), 0.2) } else { c });
        let t = if n == 1 { cedro::i18n::tr_string("Fatto · 1 ruolo") } else { format!("{} · {n} {}", cedro::i18n::tr("Fatto"), cedro::i18n::tr("ruoli")) };
        p.icon(ICO_SPUNTA, b.0 + b.2 / 2.0 - p.measure(&t, 16.0, Weight::Bold) / 2.0 - 30.0, b.1 + 15.0, 22.0, BIANCO);
        p.text(&t, b.0, b.1, b.2, b.3, 16.0, Weight::Bold, BIANCO, Align::Center);
        self.colpo(b, Azione::Strum(StrAz::Fatto), vista);
    }

    /// Il foglio «Altro»: le altre uscite e le opzioni di Allotrope, come «Completa» sul computer.
    pub(super) fn foglio_altro(&mut self, p: &mut Painter, w: f32, h: f32) {
        let q = super::tinte::pannello(self.tema);
        let c = LAB_C;
        p.rrect_a(0.0, 0.0, w, h, 0.0, (0, 0, 0), 0.45);
        self.colpi.push((Forma::R((0.0, 0.0, w, h)), Azione::Strum(StrAz::ChiudiFoglio)));
        let s = self.strum.scelte.clone();
        let voci: [(&str, &str, bool, u8); 4] = [
            ("CSV piatto", "Allotrope in tabella: una riga per misura", s.piatto, 0),
            ("Allotrope con i calcoli", "Bianco e valori meno il bianco, separati dai dati letti", s.asm_calcoli, 1),
            ("Percorso completo del file", "Nell'Allotrope, al posto del solo nome", s.asm_percorso, 2),
            ("Controlla Allotrope", "Il file scritto si controlla prima di salvarlo", s.asm_controlla, 3),
        ];
        let sh = 22.0 + 30.0 + voci.len() as f32 * 62.0 + 70.0;
        let sheet = (0.0, h - sh, w, sh);
        p.rrect(sheet.0, sheet.1, sheet.2, sheet.3 + 30.0, 22.0, Some(q.sf), None);
        self.colpi.push((Forma::R(sheet), Azione::Strum(StrAz::Niente)));
        p.rrect(w / 2.0 - 20.0, sheet.1 + 8.0, 40.0, 4.0, 2.0, Some(q.line), None);
        let (ix, iw) = (18.0, w - 36.0);
        let mut y = sheet.1 + 22.0;
        p.text(&cedro::i18n::tr("Altre uscite"), ix, y, iw, 24.0, 18.0, Weight::Bold, q.ink, Align::Left);
        y += 34.0;
        for (nome, sotto, on, k) in voci {
            p.text(&cedro::i18n::tr(nome), ix, y + 4.0, iw - 64.0, 22.0, 15.0, Weight::Semibold, q.ink, Align::Left);
            p.text_wrap(&cedro::i18n::tr(sotto), ix, y + 26.0, iw - 64.0, 12.0, Weight::Regular, q.mut_, 16.0, 2);
            let sw = (ix + iw - 50.0, y + 14.0, 50.0, 26.0);
            p.rrect(sw.0, sw.1, sw.2, sw.3, 13.0, Some(if on { c } else { q.line }), None);
            p.circle(if on { sw.0 + sw.2 - 13.0 } else { sw.0 + 13.0 }, sw.1 + 13.0, 10.0, Some(BIANCO), None);
            self.colpi.push((Forma::R((ix, y, iw, 58.0)), Azione::Strum(StrAz::Opzione(k))));
            y += 62.0;
        }
        let b = (ix, y + 6.0, iw, 48.0);
        p.rrect(b.0, b.1, b.2, b.3, 24.0, Some(c), None);
        p.text(&cedro::i18n::tr("Fatto"), b.0, b.1, b.2, b.3, 16.0, Weight::Bold, BIANCO, Align::Center);
        self.colpi.push((Forma::R(b), Azione::Strum(StrAz::ChiudiFoglio)));
    }

    /// Nei Lavori, sotto un lavoro sui dati di uno strumento: l'originale letto con l'impronta, le note e
    /// «Copia per il quaderno». Restituisce l'altezza (0 se non è un lavoro di uno strumento).
    pub(super) fn blocco_strum(&mut self, p: &mut Painter, id: u32, x: f32, y: f32, w: f32, vista: Option<R>) -> f32 {
        let Some(e) = self.strum.esiti.get(&id).cloned() else { return 0.0 };
        let pal = self.pal();
        let (ix, iw) = (x + 14.0, w - 28.0);
        let mut yy = y;
        let disegna = vista.is_some();
        // L'originale letto con la sua impronta.
        let sha: String = e.origine.1.as_bytes().chunks(4).map(|c| String::from_utf8_lossy(c).into_owned()).collect::<Vec<_>>().join(" ");
        let testo = format!("{} · SHA-256", lit(&e.origine.0));
        let hh = 42.0 + p.wrap_height(&sha, 11.5, Weight::Regular, iw - 20.0, 16.0, 0) + 12.0;
        if disegna {
            p.rrect(ix, yy, iw, hh, 10.0, Some(pal.alt), None);
            p.text(&cedro::i18n::tr("Originale letto"), ix + 10.0, yy + 6.0, iw - 20.0, 16.0, 12.0, Weight::Bold, pal.text, Align::Left);
            let t = p.ellipsize(&testo, 12.0, Weight::Regular, iw - 20.0);
            p.text(&t, ix + 10.0, yy + 24.0, iw - 20.0, 16.0, 12.0, Weight::Regular, pal.muted, Align::Left);
            p.text_wrap(&sha, ix + 10.0, yy + 46.0, iw - 20.0, 11.5, Weight::Regular, pal.text, 16.0, 0);
        }
        yy += hh + 8.0;
        for n in &e.note {
            let corpo = format!("{}", lit(&n.testo));
            let nh = 22.0 + p.wrap_height(&corpo, 12.0, Weight::Regular, iw - 20.0, 16.0, 0) + 10.0;
            if disegna {
                let col = if n.attenzione { self.avviso() } else { pal.muted };
                p.rrect(ix, yy, iw, nh, 10.0, Some(mix(pal.alt, col, 0.08)), None);
                p.text(&lit(&n.titolo), ix + 10.0, yy + 6.0, iw - 20.0, 16.0, 12.0, Weight::Bold, if n.attenzione { col } else { pal.text }, Align::Left);
                p.text_wrap(&corpo, ix + 10.0, yy + 24.0, iw - 20.0, 12.0, Weight::Regular, pal.muted, 16.0, 0);
            }
            yy += nh + 8.0;
        }
        let b = (ix, yy, iw, 48.0);
        if let Some(v) = vista {
            let prem = self.premuto == Some(Azione::Strum(StrAz::Quaderno(id)));
            p.rrect(b.0, b.1, b.2, b.3, 24.0, Some(if prem { pal.alt } else { pal.surface }), Some((pal.primary, 1.5)));
            let t = cedro::i18n::tr("Copia per il quaderno");
            p.text(&t, b.0, b.1, b.2, b.3, 15.0, Weight::Semibold, pal.primary, Align::Center);
            if let Some(r) = intersezione(b, v) {
                self.colpi.push((Forma::R(r), Azione::Strum(StrAz::Quaderno(id))));
            }
        }
        yy += 48.0 + 10.0;
        yy - y
    }
}

impl App {
    /// Per le fotografie (`examples/vista_strumenti.rs`): apre «Ruoli dei pozzetti» e segna dei pozzetti.
    pub fn vista_ruoli(&mut self, segna: &[(usize, usize)], ruolo: char) {
        let _ = self.azione_strum(StrAz::Ruoli);
        if let Some(pg) = self.strum.pagina.as_mut() {
            pg.ruolo = ruolo;
        }
        if !segna.is_empty() {
            self.strum_segna(segna, true);
        }
    }

    /// Per le fotografie: chiude «Ruoli dei pozzetti».
    pub fn vista_ruoli_fatto(&mut self) {
        let _ = self.azione_strum(StrAz::Fatto);
    }

    /// Per le fotografie: parte il lavoro sui dati dello strumento e finisce subito (senza motore).
    pub fn vista_strum_finito(&mut self) {
        if let Effetto::Tanti(v) = self.avvia_strumenti() {
            for c in v {
                let nome = c.file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                let _ = self.finisce(c.id, super::Stato::Fatto { path: c.file.clone(), nome: format!("{nome}.xlsx"), msg: "Tecan Magellan · 96 misure → Excel + CSV + Allotrope".into() });
            }
        }
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    fn cfx() -> Lettura {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/strumenti/cfx-maestro-esempio.csv");
        strumenti::leggi_file(&p).expect("CFX letto")
    }

    #[test]
    fn il_cfx_con_due_fluorofori_conta_i_pozzetti_una_volta_e_li_fa_scegliere() {
        let l = cfx();
        assert_eq!(pozzetti_unici(&l), 24);
        assert_eq!(bersagli(&l, 0), vec!["FAM".to_string(), "VIC".to_string()]);
        let fam = pozzetto_di(&l, 0, 0, 0, Some("FAM")).expect("A1 FAM");
        let vic = pozzetto_di(&l, 0, 0, 0, Some("VIC")).expect("A1 VIC");
        assert_eq!(canale(fam), Some("FAM"));
        assert_eq!(canale(vic), Some("VIC"));
    }
}
