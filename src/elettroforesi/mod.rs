//! Cedro 4 Labs, l'elettroforesi capillare e su gel di Agilent: TapeStation (XML con il CSV del
//! segnale), 2100 Bioanalyzer (l'export XML di 2100 Expert) e Fragment Analyzer / Femto Pulse (i CSV
//! di ProSize). Si leggono i campioni con i picchi, le regioni e gli indici di qualità come li ha
//! calcolati il software Agilent; la traccia si porta da tempo o distanza a dimensione con il ladder
//! della corsa, come fa bioanalyzeR (Foley, licenza MIT). Quello che calcola Cedro (le regioni scelte a
//! mano) sta sempre a parte e lo dice.
//!
//! I file nativi (.xad di 2100 Expert, .D1000 e simili di TapeStation, .raw di ProSize) sono chiusi:
//! si spiega come esportare l'XML o i CSV.

pub mod bioanalyzer;
pub mod prosize;
pub mod tapestation;
pub mod uscite;

use std::io::Read;
use std::path::{Path, PathBuf};

fn tr(s: &str) -> String {
    crate::i18n::tr_string(s)
}

/// Lo strumento della corsa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strumento {
    TapeStation,
    Bioanalyzer,
    FragmentAnalyzer,
}

impl Strumento {
    pub fn nome(self) -> &'static str {
        match self {
            Strumento::TapeStation => "Agilent TapeStation",
            Strumento::Bioanalyzer => "Agilent 2100 Bioanalyzer",
            Strumento::FragmentAnalyzer => "Agilent Fragment Analyzer",
        }
    }

    pub fn breve(self) -> &'static str {
        match self {
            Strumento::TapeStation => "TapeStation",
            Strumento::Bioanalyzer => "Bioanalyzer",
            Strumento::FragmentAnalyzer => "Fragment Analyzer",
        }
    }
}

/// DNA (doppio filamento) o RNA (filamento singolo): cambia il peso molecolare.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Acido {
    #[default]
    Dna,
    Rna,
}

impl Acido {
    /// Il peso molecolare in dalton di un frammento lungo `n` basi (Thermo Fisher, come bioanalyzeR).
    pub fn peso(self, n: f64) -> f64 {
        match self {
            Acido::Dna => n * 607.4 + 157.9,
            Acido::Rna => n * 320.5 + 159.0,
        }
    }
}

/// Il marker di un picco: quelli che il kit aggiunge a ogni campione per allineare la corsa.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Marker {
    #[default]
    No,
    Inferiore,
    Superiore,
}

/// Un picco trovato dal software Agilent, come è nel file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Picco {
    /// La dimensione (bp o nt).
    pub dimensione: Option<f64>,
    /// Da e a, in dimensione.
    pub da: Option<f64>,
    pub a: Option<f64>,
    pub conc: Option<f64>,
    pub molarita: Option<f64>,
    /// La percentuale sul totale del campione.
    pub percento: Option<f64>,
    pub area: Option<f64>,
    pub altezza: Option<f64>,
    /// Dove sta nella corsa: tempo in secondi o distanza (0-1), come i punti della traccia.
    pub x: Option<f64>,
    pub x_da: Option<f64>,
    pub x_a: Option<f64>,
    pub marker: Marker,
    /// Le osservazioni e il commento del file.
    pub nota: String,
}

/// Una regione (smear): quelle del file, o una scelta a mano e calcolata da Cedro.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Regione {
    pub da: f64,
    pub a: f64,
    pub media: Option<f64>,
    pub conc: Option<f64>,
    pub molarita: Option<f64>,
    pub percento: Option<f64>,
    pub nota: String,
    /// Calcolata da Cedro (non è nel file).
    pub cedro: bool,
}

/// Un campione (corsia, pozzetto o capillare).
#[derive(Clone, Debug, Default)]
pub struct Campione {
    pub pozzetto: String,
    pub nome: String,
    pub ladder: bool,
    /// Le osservazioni del software («Marker(s) not detected»…).
    pub osservazioni: String,
    /// La concentrazione totale scritta dallo strumento.
    pub conc: Option<f64>,
    /// Gli indici di qualità del file: («RIN», 8,9), («28S/18S», 1,8)…
    pub qualita: Vec<(String, f64)>,
    pub picchi: Vec<Picco>,
    pub regioni: Vec<Regione>,
    /// La traccia: dove (tempo in secondi o distanza 0-1) e la fluorescenza.
    pub x: Vec<f64>,
    pub y: Vec<f32>,
    /// La dimensione di ogni punto secondo il ladder (NaN fuori dal ladder).
    pub dim: Vec<f64>,
    /// Concentrazione per unità d'area, dai marker del campione (per le regioni scelte a mano).
    pub coeff: Option<f64>,
    /// Il nastro (ScreenTape) o il chip.
    pub supporto: String,
}

/// L'asse su cui il software misura la corsa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asse {
    /// Secondi (Bioanalyzer, Fragment Analyzer).
    Tempo,
    /// Distanza percorsa sul gel, 0-1 (TapeStation).
    Distanza,
}

/// Una corsa letta.
#[derive(Clone, Debug)]
pub struct Corsa {
    pub strumento: Strumento,
    /// Il kit («D1000», «Eukaryote Total RNA Nano»…).
    pub kit: String,
    pub acido: Acido,
    /// «bp» o «nt».
    pub u_dim: String,
    /// «ng/µl» o «pg/µl».
    pub u_conc: String,
    /// «nmol/l» o «pmol/l».
    pub u_mol: String,
    pub campioni: Vec<Campione>,
    /// Le voci della scheda «Strumento».
    pub info: Vec<(String, String)>,
    /// I file letti insieme.
    pub file: Vec<PathBuf>,
    pub data: String,
    pub software: String,
    pub asse: Asse,
    /// L'indice di qualità del kit («RIN», «RINe», «DIN», «GQN», «RQN», «DQN»).
    pub indice: Option<String>,
    /// Il ladder: (dimensione, tempo o distanza) dei suoi picchi.
    pub ladder: Vec<(f64, f64)>,
    /// Le cose da sapere (segnale mancante, ladder non trovato…).
    pub note: Vec<String>,
}

impl Corsa {
    /// «TapeStation · D1000».
    pub fn titolo(&self) -> String {
        if self.kit.is_empty() {
            self.strumento.breve().to_string()
        } else {
            format!("{} · {}", self.strumento.breve(), self.kit)
        }
    }

    /// I campioni veri (senza ladder).
    pub fn veri(&self) -> impl Iterator<Item = (usize, &Campione)> {
        self.campioni.iter().enumerate().filter(|(_, c)| !c.ladder)
    }

    pub fn ha_traccia(&self) -> bool {
        self.campioni.iter().any(|c| !c.y.is_empty())
    }

    /// La dimensione più piccola e più grande del ladder.
    pub fn intervallo(&self) -> (f64, f64) {
        let mut lo = f64::INFINITY;
        let mut hi = 0.0f64;
        for &(d, _) in &self.ladder {
            if d > 0.0 && d.is_finite() {
                lo = lo.min(d);
                hi = hi.max(d);
            }
        }
        if !lo.is_finite() || hi <= lo {
            // Senza ladder: le dimensioni dei picchi.
            for c in &self.campioni {
                for p in &c.picchi {
                    if let Some(d) = p.dimensione.filter(|d| *d > 0.0 && d.is_finite()) {
                        lo = lo.min(d);
                        hi = hi.max(d);
                    }
                }
            }
        }
        if !lo.is_finite() || hi <= lo {
            return (10.0, 10_000.0);
        }
        (lo, hi)
    }
}

impl Campione {
    /// «A1 · Lib-01».
    pub fn etichetta(&self) -> String {
        if self.nome.is_empty() || self.nome == self.pozzetto {
            self.pozzetto.clone()
        } else {
            format!("{} · {}", self.pozzetto, self.nome)
        }
    }

    /// Il primo indice di qualità (RIN, DIN…), se il file lo ha.
    pub fn indice(&self, nome: Option<&str>) -> Option<f64> {
        let n = nome?;
        self.qualita.iter().find(|(k, _)| k == n).map(|(_, v)| *v)
    }

    /// La fluorescenza più alta fuori dai marker (per la scala dei grafici).
    pub fn massimo(&self, con_marker: bool) -> f64 {
        let mut m = 0.0f64;
        for (i, &v) in self.y.iter().enumerate() {
            if !con_marker && self.nel_marker(self.x[i]) {
                continue;
            }
            m = m.max(v as f64);
        }
        if m <= 0.0 {
            self.y.iter().fold(0.0f64, |a, &v| a.max(v as f64)).max(1.0)
        } else {
            m
        }
    }

    /// Il punto `x` cade dentro un marker.
    pub fn nel_marker(&self, x: f64) -> bool {
        self.picchi.iter().any(|p| {
            p.marker != Marker::No
                && match (p.x_da, p.x_a) {
                    (Some(a), Some(b)) => x >= a.min(b) && x <= a.max(b),
                    _ => false,
                }
        })
    }

    /// La fluorescenza alla dimensione `d` (interpolata; 0 fuori dalla traccia).
    pub fn alla_dimensione(&self, d: f64) -> f64 {
        // I punti hanno la dimensione che cresce o cala in modo monotono: si cerca a coppie.
        let n = self.dim.len().min(self.y.len());
        for i in 1..n {
            let (a, b) = (self.dim[i - 1], self.dim[i]);
            if a.is_nan() || b.is_nan() {
                continue;
            }
            if (a <= d && d <= b) || (b <= d && d <= a) {
                let t = if (b - a).abs() < 1e-12 { 0.0 } else { (d - a) / (b - a) };
                return self.y[i - 1] as f64 * (1.0 - t) + self.y[i] as f64 * t;
            }
        }
        0.0
    }

    /// L'area sotto la traccia fra due punti `x` (trapezi; nel tempo si corregge per la velocità).
    pub fn area_x(&self, xa: f64, xb: f64, tempo: bool) -> f64 {
        let (lo, hi) = (xa.min(xb), xa.max(xb));
        let mut s = 0.0;
        for i in 1..self.x.len().min(self.y.len()) {
            let (x0, x1) = (self.x[i - 1], self.x[i]);
            let m = (x0 + x1) / 2.0;
            if m < lo || m > hi {
                continue;
            }
            let mut a = (self.y[i - 1] as f64 + self.y[i] as f64) / 2.0 * (x1 - x0).abs();
            if tempo && m > 0.0 {
                a /= m;
            }
            s += a;
        }
        s
    }
}

/// Una curva monotona (Hermite cubica di Fritsch-Carlson, come il metodo «hyman» di bioanalyzeR)
/// fra il tempo o la distanza e il logaritmo della dimensione. Non estrapola.
#[derive(Clone, Debug)]
pub struct Curva {
    x: Vec<f64>,
    y: Vec<f64>,
    m: Vec<f64>,
}

impl Curva {
    /// Dai punti (x, dimensione): servono almeno due punti con x diverse.
    pub fn nuova(punti: &[(f64, f64)]) -> Option<Curva> {
        let mut p: Vec<(f64, f64)> = punti.iter().filter(|(x, d)| x.is_finite() && d.is_finite() && *d > 0.0).map(|&(x, d)| (x, d.ln())).collect();
        p.sort_by(|a, b| a.0.total_cmp(&b.0));
        p.dedup_by(|b, a| (b.0 - a.0).abs() < 1e-12);
        if p.len() < 2 {
            return None;
        }
        let n = p.len();
        let x: Vec<f64> = p.iter().map(|q| q.0).collect();
        let y: Vec<f64> = p.iter().map(|q| q.1).collect();
        let h: Vec<f64> = (0..n - 1).map(|i| x[i + 1] - x[i]).collect();
        let dl: Vec<f64> = (0..n - 1).map(|i| (y[i + 1] - y[i]) / h[i]).collect();
        let mut m = vec![0.0; n];
        if n == 2 {
            m[0] = dl[0];
            m[1] = dl[0];
        } else {
            for i in 1..n - 1 {
                if dl[i - 1] * dl[i] <= 0.0 {
                    m[i] = 0.0;
                } else {
                    let (w1, w2) = (2.0 * h[i] + h[i - 1], h[i] + 2.0 * h[i - 1]);
                    m[i] = (w1 + w2) / (w1 / dl[i - 1] + w2 / dl[i]);
                }
            }
            m[0] = estremo(h[0], h[1], dl[0], dl[1]);
            m[n - 1] = estremo(h[n - 2], h[n - 3], dl[n - 2], dl[n - 3]);
        }
        Some(Curva { x, y, m })
    }

    pub fn da(&self) -> f64 {
        self.x[0]
    }

    pub fn a(&self) -> f64 {
        self.x[self.x.len() - 1]
    }

    /// La dimensione al punto `x`, se è dentro i punti del ladder.
    pub fn dimensione(&self, x: f64) -> Option<f64> {
        if !(x >= self.da() && x <= self.a()) {
            return None;
        }
        let i = match self.x.binary_search_by(|v| v.total_cmp(&x)) {
            Ok(i) => return Some(self.y[i].exp()),
            Err(i) => i.clamp(1, self.x.len() - 1) - 1,
        };
        let h = self.x[i + 1] - self.x[i];
        let t = (x - self.x[i]) / h;
        let (t2, t3) = (t * t, t * t * t);
        let v = (2.0 * t3 - 3.0 * t2 + 1.0) * self.y[i] + (t3 - 2.0 * t2 + t) * h * self.m[i] + (-2.0 * t3 + 3.0 * t2) * self.y[i + 1] + (t3 - t2) * h * self.m[i + 1];
        Some(v.exp())
    }

    /// Il punto `x` di una dimensione (cercato, la curva è monotona); fuori dal ladder si ferma ai capi.
    pub fn inversa(&self, d: f64) -> f64 {
        let (a, b) = (self.da(), self.a());
        let (da, db) = (self.y[0].exp(), self.y[self.y.len() - 1].exp());
        let crescente = db >= da;
        if (crescente && d <= da) || (!crescente && d >= da) {
            return a;
        }
        if (crescente && d >= db) || (!crescente && d <= db) {
            return b;
        }
        let (mut lo, mut hi) = (a, b);
        for _ in 0..60 {
            let mid = (lo + hi) / 2.0;
            let v = self.dimensione(mid).unwrap_or(d);
            if (v < d) == crescente {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        (lo + hi) / 2.0
    }
}

fn estremo(h0: f64, h1: f64, d0: f64, d1: f64) -> f64 {
    let m = ((2.0 * h0 + h1) * d0 - h0 * d1) / (h0 + h1);
    if m.signum() != d0.signum() {
        0.0
    } else if d0.signum() != d1.signum() && m.abs() > 3.0 * d0.abs() {
        3.0 * d0
    } else {
        m
    }
}

/// Porta ogni campione da tempo o distanza a dimensione. `rel` dà, per un campione e un punto, la
/// coordinata relativa (allineata sui marker) in cui vale la curva del ladder.
pub(crate) fn calibra(c: &mut Campione, curva: &Curva, rel: impl Fn(f64) -> Option<f64>) {
    c.dim = c.x.iter().map(|&x| rel(x).and_then(|r| curva.dimensione(r)).unwrap_or(f64::NAN)).collect();
}

/// La concentrazione per unità d'area dai marker del campione: il software Agilent scrive la loro
/// concentrazione nota, Cedro misura la loro area sulla traccia.
pub(crate) fn coefficiente(c: &mut Campione, tempo: bool) {
    let mut v = Vec::new();
    for p in &c.picchi {
        if p.marker == Marker::No {
            continue;
        }
        let (Some(conc), Some(a), Some(b)) = (p.conc, p.x_da, p.x_a) else { continue };
        let area = c.area_x(a, b, tempo);
        if conc > 0.0 && area > 0.0 {
            v.push(conc / area);
        }
    }
    c.coeff = if v.is_empty() { None } else { Some(v.iter().sum::<f64>() / v.len() as f64) };
}

/// Una regione scelta a mano, calcolata da Cedro sulla traccia: concentrazione, molarità, dimensione
/// media (pesata sulla massa) e percentuale sul totale fuori dai marker.
pub fn regione(c: &Campione, corsa: &Corsa, da: f64, a: f64) -> Regione {
    let (da, a) = (da.min(a), da.max(a));
    let mut r = Regione { da, a, cedro: true, nota: tr("calcolata da Cedro sulla traccia"), ..Default::default() };
    let Some(k) = c.coeff else {
        r.nota = tr("non calcolabile: mancano i marker o la traccia");
        return r;
    };
    let tempo = corsa.asse == Asse::Tempo;
    let (mut conc, mut mol, mut pesata, mut totale) = (0.0, 0.0, 0.0, 0.0);
    for i in 1..c.x.len().min(c.y.len()).min(c.dim.len()) {
        let d = (c.dim[i - 1] + c.dim[i]) / 2.0;
        if d.is_nan() {
            continue;
        }
        let m = (c.x[i - 1] + c.x[i]) / 2.0;
        if c.nel_marker(m) {
            continue;
        }
        let mut ar = (c.y[i - 1] as f64 + c.y[i] as f64) / 2.0 * (c.x[i] - c.x[i - 1]).abs();
        if tempo && m > 0.0 {
            ar /= m;
        }
        let q = k * ar.max(0.0);
        totale += q;
        if d >= da && d <= a {
            conc += q;
            mol += q / corsa.acido.peso(d) * 1e6;
            pesata += q * d;
        }
    }
    r.conc = Some(conc);
    r.molarita = Some(mol);
    r.media = if conc > 0.0 { Some(pesata / conc) } else { None };
    r.percento = if totale > 0.0 { Some(conc / totale * 100.0) } else { None };
    r
}

/// Le scelte di chi esporta una corsa.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "android-worker", derive(serde::Serialize, serde::Deserialize))]
pub struct Scelte {
    pub excel: bool,
    pub pdf: bool,
    pub png: bool,
    pub csv: bool,
    pub asm: bool,
    /// L'asse orizzontale dei grafici in dimensione (o nel tempo/distanza dello strumento).
    pub asse_dimensione: bool,
    /// Nel PDF i campioni sovrapposti in un grafico solo (o uno per pagina).
    pub sovrapposti: bool,
    pub marker: bool,
    /// Il gel accanto alla traccia nel PDF.
    pub gel_accanto: bool,
    /// La regione scelta a mano (dimensioni), calcolata da Cedro.
    pub regione: Option<(f64, f64)>,
    /// Le soglie dell'indice di qualità: verde da, giallo da.
    pub soglie: (f64, f64),
    pub segna_sotto: bool,
    /// Avvisa del dimero degli adattatori (picco fra 120 e 150 bp sopra il 5 %).
    pub dimero: bool,
    /// Controlla l'Allotrope prima di salvarlo.
    pub controlla: bool,
    /// Il PNG è il gel (o l'elettroferogramma).
    pub png_gel: bool,
    /// Il campione del PNG dell'elettroferogramma (None: tutti sovrapposti).
    pub png_campione: Option<usize>,
}

// Nessuna soglia è NaN: le scelte si confrontano come uguali o diverse (servono in `engine::Options`).
impl Eq for Scelte {}

impl Default for Scelte {
    fn default() -> Scelte {
        Scelte {
            excel: true,
            pdf: true,
            png: false,
            csv: false,
            asm: false,
            asse_dimensione: true,
            sovrapposti: false,
            marker: true,
            gel_accanto: true,
            regione: None,
            soglie: (7.0, 5.0),
            segna_sotto: true,
            dimero: true,
            controlla: true,
            png_gel: false,
            png_campione: None,
        }
    }
}

impl Scelte {
    pub fn esce_qualcosa(&self) -> bool {
        self.excel || self.pdf || self.png || self.csv || self.asm
    }
}

/// Il colore di un indice di qualità: verde, giallo, rosso.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Livello {
    Buono,
    Dubbio,
    Scarso,
}

pub fn livello(v: f64, soglie: (f64, f64)) -> Livello {
    if v >= soglie.0 {
        Livello::Buono
    } else if v >= soglie.1 {
        Livello::Dubbio
    } else {
        Livello::Scarso
    }
}

/// Gli avvisi di un campione: qualità sotto soglia, dimero degli adattatori, marker non trovati.
pub fn avvisi(c: &Campione, corsa: &Corsa, sc: &Scelte) -> Vec<String> {
    let mut v = Vec::new();
    // Il ladder (anche messo in un pozzetto dei campioni, «DNA 1000 ladder») ha i suoi frammenti a 150 bp:
    // non è una libreria e non ha un dimero da segnalare.
    let ladder = c.ladder || c.nome.to_lowercase().contains("ladder");
    if let Some(q) = c.indice(corsa.indice.as_deref()) {
        if sc.segna_sotto && !ladder {
            let nome = corsa.indice.as_deref().unwrap_or("");
            let valore = format!("{nome} {}", uscite::qualita_fmt(nome, q));
            match livello(q, sc.soglie) {
                Livello::Scarso => v.push(format!("{} ({valore}, {} {})", if corsa.acido == Acido::Rna { tr("RNA degradato") } else { tr("DNA frammentato") }, tr("sotto"), uscite::indice_fmt(sc.soglie.1))),
                Livello::Dubbio => v.push(format!("{valore}: {} {}, {}", tr("sotto"), uscite::indice_fmt(sc.soglie.0), tr("da controllare"))),
                Livello::Buono => {}
            }
        }
    }
    if sc.dimero && corsa.acido == Acido::Dna && !ladder && dimero(c) {
        v.push(tr("dimero degli adattatori"));
    }
    let o = c.osservazioni.to_ascii_lowercase();
    if o.contains("not detected") || o.contains("non rilevat") {
        v.push(c.osservazioni.clone());
    }
    v
}

/// Un picco fra 120 e 150 bp sopra il 5 % del campione: il dimero degli adattatori delle librerie NGS.
pub fn dimero(c: &Campione) -> bool {
    let veri: Vec<&Picco> = c.picchi.iter().filter(|p| p.marker == Marker::No).collect();
    let tot: f64 = veri.iter().filter_map(|p| p.conc).sum();
    veri.iter().any(|p| {
        let Some(d) = p.dimensione else { return false };
        if !(120.0..=150.0).contains(&d) {
            return false;
        }
        let pc = p.percento.or_else(|| p.conc.filter(|_| tot > 0.0).map(|q| q / tot * 100.0));
        pc.is_some_and(|x| x > 5.0)
    })
}

/// Un numero del file: «-», vuoto o «NaN» non sono numeri.
pub(crate) fn numero(s: &str) -> Option<f64> {
    let t = s.trim().trim_start_matches(['>', '<']).replace(',', ".");
    if t.is_empty() || t == "-" {
        return None;
    }
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Il testo del file: UTF-8 (anche con BOM) o, se non lo è, Windows-1252 (i CSV di TapeStation).
pub(crate) fn testo(b: &[u8]) -> String {
    let b = b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(b);
    match std::str::from_utf8(b) {
        Ok(s) => s.to_string(),
        Err(_) => encoding_rs::WINDOWS_1252.decode(b).0.into_owned(),
    }
}

/// Legge un file, anche compresso in gzip (gli export d'esempio di Agilent spesso lo sono).
pub(crate) fn leggi_file(p: &Path) -> Result<Vec<u8>, String> {
    let b = crate::input_file::read(p).map_err(|e| format!("{}: {e}", p.display()))?;
    if b.starts_with(&[0x1F, 0x8B]) {
        let mut out = Vec::new();
        flate2::read::MultiGzDecoder::new(&b[..]).take(512 << 20).read_to_end(&mut out).map_err(|e| format!("gzip: {e}"))?;
        return Ok(out);
    }
    Ok(b)
}

/// Il nome senza «.gz» e in minuscolo, per riconoscere i file.
/// I primi `n` byte del testo, senza tagliare una lettera a metà.
pub(crate) fn inizio(t: &str, n: usize) -> &str {
    let mut k = t.len().min(n);
    while !t.is_char_boundary(k) {
        k -= 1;
    }
    &t[..k]
}

fn nome_basso(p: &Path) -> String {
    let n = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_lowercase();
    n.strip_suffix(".gz").map(str::to_string).unwrap_or(n)
}

/// Che cosa è un file, dal nome e dall'inizio.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ruolo {
    /// L'XML di TapeStation o di Bioanalyzer, l'elettroferogramma di ProSize, lo ZIP di ProSize: si apre.
    Principale,
    /// Un file che va letto insieme a un principale (il CSV del segnale di TapeStation, le tabelle di ProSize).
    Compagno,
}

/// Le tabelle di ProSize, con la fine del nome.
const PROSIZE: [&str; 5] = [" electropherogram.csv", " peak table.csv", " smear analysis result.csv", " size calibration.csv", " quality table.csv"];

fn ruolo(p: &Path) -> Option<Ruolo> {
    let n = nome_basso(p);
    if n.ends_with("_electropherogram.csv") {
        return Some(Ruolo::Compagno);
    }
    if n.ends_with(PROSIZE[0]) {
        return Some(Ruolo::Principale);
    }
    if PROSIZE[1..].iter().any(|s| n.ends_with(s)) {
        return Some(Ruolo::Compagno);
    }
    if n.ends_with(".xml") {
        return Some(Ruolo::Principale);
    }
    if n.ends_with(".zip") {
        return Some(Ruolo::Principale);
    }
    None
}

/// Il file principale di un compagno, se c'è accanto.
fn principale_di(p: &Path) -> Option<PathBuf> {
    let dir = p.parent()?;
    let nome = p.file_name()?.to_str()?;
    let basso = nome.to_lowercase();
    let gz = basso.ends_with(".gz");
    let senza = if gz { &nome[..nome.len() - 3] } else { nome };
    let senza_basso = senza.to_lowercase();
    if senza_basso.ends_with("_electropherogram.csv") {
        let radice = &senza[..senza.len() - "_electropherogram.csv".len()];
        for ext in [".xml", ".xml.gz"] {
            let q = dir.join(format!("{radice}{ext}"));
            if q.is_file() {
                return Some(q);
            }
        }
        return None;
    }
    for s in &PROSIZE[1..] {
        if senza_basso.ends_with(s) {
            let radice = &senza[..senza.len() - s.len()];
            for ext in ["", ".gz"] {
                let q = dir.join(format!("{radice} Electropherogram.csv{ext}"));
                if q.is_file() {
                    return Some(q);
                }
            }
        }
    }
    None
}

/// Nella coda resta un file per corsa: i compagni lasciano il posto al loro principale.
pub fn raggruppa(v: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::with_capacity(v.len());
    // Con migliaia di file i doppioni si cercano in un insieme.
    let mut visti: std::collections::HashSet<PathBuf> = std::collections::HashSet::new();
    for p in v {
        let q = if ruolo(&p) == Some(Ruolo::Compagno) { principale_di(&p).filter(|q| e_elettroforesi(q)).unwrap_or(p) } else { p };
        if visti.insert(q.clone()) {
            out.push(q);
        }
    }
    out
}

/// Il file è una corsa Agilent che Cedro sa leggere (si guarda l'inizio, non tutto).
pub fn e_elettroforesi(p: &Path) -> bool {
    let Some(r) = ruolo(p) else { return false };
    if r == Ruolo::Compagno {
        return false;
    }
    let n = nome_basso(p);
    if n.ends_with(".zip") {
        return prosize::zip_ha_elettroferogramma(p);
    }
    let Ok(b) = leggi_inizio(p, 64 * 1024) else { return false };
    let t = testo(&b);
    if n.ends_with(".csv") {
        return t.trim_start().starts_with("Time (sec)");
    }
    tapestation::e_tapestation(&t) || bioanalyzer::e_bioanalyzer(&t)
}

fn leggi_inizio(p: &Path, n: usize) -> Result<Vec<u8>, String> {
    let mut f = std::fs::File::open(p).map_err(|e| e.to_string())?;
    let mut b = vec![0u8; n];
    let mut tot = 0;
    loop {
        let k = f.read(&mut b[tot..]).map_err(|e| e.to_string())?;
        if k == 0 {
            break;
        }
        tot += k;
        if tot == n {
            break;
        }
    }
    b.truncate(tot);
    if b.starts_with(&[0x1F, 0x8B]) {
        let mut out = Vec::new();
        let _ = flate2::read::MultiGzDecoder::new(&b[..]).take(n as u64).read_to_end(&mut out);
        return Ok(out);
    }
    Ok(b)
}

/// I file nativi chiusi: che cosa dire a chi li apre.
pub fn nativo_chiuso(p: &Path) -> Option<String> {
    let n = nome_basso(p);
    let ext = n.rsplit('.').next().unwrap_or("");
    match ext {
        "xad" => Some(tr("Il file .xad di 2100 Expert è chiuso: in 2100 Expert apri la corsa e scegli «File › Export», formato XML; poi porta qui l'XML.")),
        "d1000" | "d5000" | "hsd1000" | "hsd5000" | "gdna" | "rna" | "hsrna" | "cfdna" => {
            Some(tr("Il file di TapeStation Analysis è chiuso: in TapeStation Analysis scegli «File › Export Data», spunta XML ed Electropherogram (CSV); poi porta qui l'XML con il CSV accanto."))
        }
        _ => None,
    }
}

/// Legge una corsa: XML di TapeStation (con il CSV accanto) o di Bioanalyzer, elettroferogramma di
/// ProSize (con le tabelle accanto) o lo ZIP di ProSize. Un compagno apre il suo principale.
pub fn leggi(p: &Path) -> Result<Corsa, String> {
    if let Some(m) = nativo_chiuso(p) {
        return Err(m);
    }
    let p = if ruolo(p) == Some(Ruolo::Compagno) { principale_di(p).ok_or_else(|| tr("Manca il file principale della corsa accanto a questo."))? } else { p.to_path_buf() };
    let n = nome_basso(&p);
    if n.ends_with(".zip") {
        return prosize::leggi_zip(&p);
    }
    if n.ends_with(".csv") {
        return prosize::leggi(&p);
    }
    let b = leggi_file(&p)?;
    let t = testo(&b);
    if tapestation::e_tapestation(&t) {
        return tapestation::leggi(&p, &t);
    }
    if bioanalyzer::e_bioanalyzer(&t) {
        return bioanalyzer::leggi(&p, &t);
    }
    Err(tr("Non è un export di TapeStation, Bioanalyzer o Fragment Analyzer."))
}

/// Il nome del file per le note.
pub(crate) fn nome(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Un elemento figlio per nome.
pub(crate) fn figlio<'a, 'i>(n: roxmltree::Node<'a, 'i>, tag: &str) -> Option<roxmltree::Node<'a, 'i>> {
    n.children().find(|c| c.is_element() && c.tag_name().name() == tag)
}

/// Il testo di un percorso di elementi («Assay/Units/ConcentrationUnit»).
pub(crate) fn testo_di(n: roxmltree::Node, percorso: &str) -> String {
    let mut cur = Some(n);
    for t in percorso.split('/') {
        cur = cur.and_then(|c| figlio(c, t));
    }
    cur.and_then(|c| c.text()).map(|s| s.trim().to_string()).unwrap_or_default()
}

/// Le unità come le scrive Cedro: «ng/µl», «pg/µl», «nmol/l», «pmol/l».
pub(crate) fn unita_conc(s: &str) -> String {
    let t = s.trim().to_lowercase().replace('u', "µ");
    if t.starts_with("pg") {
        "pg/µl".into()
    } else if t.is_empty() {
        "ng/µl".into()
    } else if t.starts_with("ng") {
        "ng/µl".into()
    } else {
        s.trim().to_string()
    }
}

pub(crate) fn unita_mol(conc: &str) -> String {
    if conc.starts_with("pg") {
        "pmol/l".into()
    } else {
        "nmol/l".into()
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn assi_e_numeri_assurdi_restano_finiti() {
        use uscite::{intero, AsseX};
        // Tempi enormi, zero o infinito: le tacche non finivano più e riempivano la memoria.
        for dimensione in [false, true] {
            for (da, a) in [(0.0, 1e300), (0.0, f64::INFINITY), (-1e300, 1e300), (1.0, 1e300), (f64::NAN, 5.0), (3.0, 3.0), (5e-324, 6000.0), (f64::MIN_POSITIVE, 1e300)] {
                assert!(AsseX { dimensione, da, a }.tacche().len() <= 210, "{dimensione} {da} {a}");
            }
        }
        // Il passo segue l'ampiezza anche oltre 2.000.
        let t = AsseX { dimensione: false, da: 0.0, a: 1e6 }.tacche();
        assert!((5..=11).contains(&t.len()), "{t:?}");
        assert_eq!(AsseX { dimensione: false, da: 0.0, a: 100.0 }.tacche().len(), 11);
        assert_eq!(intero(-1500.0), "-1.500");
        assert_eq!(intero(f64::NEG_INFINITY), "-9.223.372.036.854.775.808");
    }

    #[test]
    fn curva_monotona_e_inversa() {
        let c = Curva::nuova(&[(0.1, 1500.0), (0.3, 500.0), (0.5, 200.0), (0.8, 50.0), (0.9, 25.0)]).unwrap();
        assert!((c.dimensione(0.3).unwrap() - 500.0).abs() < 1e-6);
        let mut prima = f64::INFINITY;
        for i in 0..=80 {
            let x = 0.1 + i as f64 * 0.01;
            let d = c.dimensione(x).unwrap();
            assert!(d <= prima + 1e-9, "non monotona a {x}");
            prima = d;
        }
        assert!(c.dimensione(0.05).is_none());
        let x = c.inversa(300.0);
        assert!((c.dimensione(x).unwrap() - 300.0).abs() < 0.01);
    }

    #[test]
    fn numeri_del_file() {
        assert_eq!(numero("-"), None);
        assert_eq!(numero(" 12.5 "), Some(12.5));
        assert_eq!(numero(">60000"), Some(60000.0));
        assert_eq!(numero("NaN"), None);
    }
}
