//! Cedro 4 Labs, «Analizza citometria»: i file FCS dei citometri a flusso. Si leggono (`fcs`), si
//! guardano come dot plot e istogrammi con i gate disegnati a mano, e ne escono un Excel con eventi,
//! statistiche e gate, un CSV, il grafico in PNG o SVG e la copia del file senza i dati del paziente.

pub mod fcs;
pub mod grafico;
pub mod uscite;

pub use fcs::{Fcs, Parametro};

/// Come si disegna un asse.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Default)]
#[cfg_attr(feature = "android-worker", derive(serde::Serialize, serde::Deserialize))]
pub enum Scala {
    /// Lineare per FSC, SSC e tempo; logaritmica per le fluorescenze.
    #[default]
    Logaritmica,
    /// Come la logaritmica, ma con lo zero e i valori negativi della compensazione (arcoseno iperbolico).
    Biesponenziale,
}

/// Un asse: da valore a posizione 0..1 e indietro.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Asse {
    pub lineare: bool,
    pub bi: bool,
    /// Il valore più alto (dal `$PnR`, o dai dati).
    pub max: f64,
    /// Il valore più basso per la scala logaritmica.
    pub min_log: f64,
}

/// Il fattore dell'arcoseno iperbolico: 150 è quello che usano i programmi per i citometri convenzionali.
const COFATTORE: f64 = 150.0;

impl Asse {
    pub fn per(f: &Fcs, p: usize, scala: Scala) -> Asse {
        let par = &f.parametri[p];
        let mut max = par.range;
        if par.decadi > 0.0 {
            max = par.zero_log * 10f64.powf(par.decadi);
        }
        // Qualche file ha $PnR sbagliato o assente: si guarda quanto arrivano davvero i dati.
        let dati_max = f.massimi.get(p).copied().unwrap_or_else(|| (0..f.eventi).map(|e| f.v(e, p) as f64).fold(0.0f64, f64::max));
        if !(max > 0.0) || !max.is_finite() || dati_max > max * 1.05 {
            max = dati_max.max(1.0);
        }
        // Un $PnR «inf» o un dato infinito facevano un asse senza fine: le tacche crescevano fino a
        // finire la memoria.
        if !max.is_finite() {
            max = 1e300;
        }
        let lineare = par.lineare();
        let min_log = if par.decadi > 0.0 && par.zero_log.is_finite() { par.zero_log.max(1e-3) } else { 1.0f64.max(max / 1e5) };
        Asse { lineare, bi: scala == Scala::Biesponenziale && !lineare, max, min_log }
    }

    /// Da valore a 0..1 (fuori dall'asse esce sotto 0 o sopra 1).
    pub fn pos(&self, v: f64) -> f64 {
        if self.lineare {
            return v / self.max;
        }
        if self.bi {
            let t = |x: f64| (x / COFATTORE).asinh();
            let lo = t(-COFATTORE * 10.0);
            return (t(v) - lo) / (t(self.max) - lo);
        }
        if v <= self.min_log {
            return if v <= 0.0 { -0.01 } else { 0.0 };
        }
        (v / self.min_log).log10() / (self.max / self.min_log).log10()
    }

    /// Da 0..1 a valore.
    pub fn valore(&self, t: f64) -> f64 {
        if self.lineare {
            return t * self.max;
        }
        if self.bi {
            let tf = |x: f64| (x / COFATTORE).asinh();
            let lo = tf(-COFATTORE * 10.0);
            let y = lo + t * (tf(self.max) - lo);
            return y.sinh() * COFATTORE;
        }
        self.min_log * (self.max / self.min_log).powf(t)
    }

    /// Le tacche dell'asse: (posizione 0..1, etichetta).
    pub fn tacche(&self) -> Vec<(f64, String)> {
        let mut out = Vec::new();
        if self.lineare {
            let passo = passo_bello(self.max / 5.0);
            let mut v = 0.0;
            while v <= self.max * 1.0001 && out.len() < 50 {
                out.push((self.pos(v), numero_corto(v)));
                v += passo;
            }
            return out;
        }
        let (lo, hi) = if self.bi { (0.0, self.max) } else { (self.min_log, self.max) };
        let mut e = (lo.max(1.0).log10().floor() as i32).min(308);
        let alto = (hi.log10().ceil() as i32).clamp(-308, 308);
        if self.bi {
            out.push((self.pos(0.0), "0".to_string()));
            for k in [-1000.0] {
                out.push((self.pos(k), "-10³".to_string()));
            }
            e = e.max(2);
        }
        while e <= alto {
            let v = 10f64.powi(e);
            if v >= lo && v <= hi * 1.0001 {
                out.push((self.pos(v), potenza(e)));
            }
            e += 1;
        }
        out
    }
}

fn passo_bello(x: f64) -> f64 {
    if x <= 0.0 {
        return 1.0;
    }
    let p = 10f64.powf(x.log10().floor());
    let m = x / p;
    p * if m < 1.5 { 1.0 } else if m < 3.5 { 2.0 } else if m < 7.5 { 5.0 } else { 10.0 }
}

/// «50K», «1,2M», «250».
pub fn numero_corto(v: f64) -> String {
    if v >= 1e6 {
        format!("{}M", trim(v / 1e6))
    } else if v >= 1e3 {
        format!("{}K", trim(v / 1e3))
    } else {
        trim(v)
    }
}

fn trim(v: f64) -> String {
    let s = format!("{:.1}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    s.replace('.', ",")
}

/// «10²», «10⁵».
pub fn potenza(e: i32) -> String {
    const APICI: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
    let mut s = String::from("10");
    if e < 0 {
        s.push('⁻');
    }
    for c in e.unsigned_abs().to_string().chars() {
        s.push(APICI[c.to_digit(10).unwrap_or(0) as usize]);
    }
    s
}

/// Un gate rettangolare su due parametri, in valori veri (non in posizioni dello schermo).
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "android-worker", derive(serde::Serialize, serde::Deserialize))]
pub struct Gate {
    pub nome: String,
    pub px: usize,
    pub py: usize,
    /// I nomi dei due parametri: con loro il gate si ritrova negli altri file della serie.
    pub nx: String,
    pub ny: String,
    pub x0: f64,
    pub x1: f64,
    pub y0: f64,
    pub y1: f64,
    /// Il gate dentro cui è stato disegnato (si contano solo i suoi eventi).
    pub dentro: Option<usize>,
}

impl Gate {
    pub fn contiene(&self, f: &Fcs, e: usize) -> bool {
        let x = f.v(e, self.px) as f64;
        let y = f.v(e, self.py) as f64;
        x >= self.x0 && x <= self.x1 && y >= self.y0 && y <= self.y1
    }
}

/// Quali eventi stanno in ogni gate (contando i gate genitori).
pub fn appartenenza(f: &Fcs, gate: &[Gate]) -> Vec<Vec<bool>> {
    let mut out: Vec<Vec<bool>> = Vec::with_capacity(gate.len());
    for (i, g) in gate.iter().enumerate() {
        let padre = g.dentro.filter(|&p| p < i);
        let v: Vec<bool> = (0..f.eventi).map(|e| padre.map(|p| out[p][e]).unwrap_or(true) && g.contiene(f, e)).collect();
        out.push(v);
    }
    out
}

/// Le statistiche di un parametro su un insieme di eventi.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Statistica {
    pub eventi: usize,
    pub media: f64,
    pub mediana: f64,
    /// Coefficiente di variazione in percento (deviazione standard / media).
    pub cv: f64,
    pub min: f64,
    pub max: f64,
}

pub fn statistica(f: &Fcs, p: usize, scelti: Option<&[bool]>) -> Statistica {
    let mut v: Vec<f64> = (0..f.eventi).filter(|&e| scelti.map(|s| s[e]).unwrap_or(true)).map(|e| f.v(e, p) as f64).filter(|x| x.is_finite()).collect();
    let n = v.len();
    if n == 0 {
        return Statistica::default();
    }
    let media = v.iter().sum::<f64>() / n as f64;
    let var = if n > 1 { v.iter().map(|x| (x - media) * (x - media)).sum::<f64>() / (n - 1) as f64 } else { 0.0 };
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mediana = if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 };
    let cv = if media.abs() > 1e-12 { 100.0 * var.sqrt() / media.abs() } else { 0.0 };
    Statistica { eventi: n, media, mediana, cv, min: v[0], max: v[n - 1] }
}

/// Le scelte di chi converte un FCS.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "android-worker", derive(serde::Serialize, serde::Deserialize))]
pub struct Scelte {
    pub excel: bool,
    pub csv: bool,
    pub grafico: bool,
    pub anonimo: bool,
    /// Solo gli eventi dentro l'ultimo gate scelto (`gate_eventi`).
    pub solo_gate: bool,
    pub gate_eventi: Option<usize>,
    pub compensa: bool,
    pub scala: Scala,
    pub gate: Vec<Gate>,
    /// Il grafico: i due parametri, e i loro nomi per ritrovarli negli altri file.
    pub px: usize,
    pub py: usize,
    pub nx: String,
    pub ny: String,
}

// Le `Options` del motore si confrontano con `Eq`: i limiti dei gate sono numeri veri, mai NaN.
impl Eq for Scelte {}

impl Scelte {
    /// Le scelte per un file della serie: assi e gate, fatti guardando un altro file, si ritrovano per
    /// nome del parametro. Un gate su parametri che il file non ha si lascia fuori (con quelli dentro di lui).
    pub fn per_file(&self, f: &Fcs) -> Scelte {
        let trova = |nome: &str, prima: usize| -> Option<usize> {
            if nome.is_empty() {
                return (prima < f.np()).then_some(prima);
            }
            f.parametri.iter().position(|p| p.nome == nome)
        };
        let mut s = self.clone();
        let (ix, iy) = assi_iniziali(f);
        // Assi mai scelti (nomi vuoti): FSC × SSC del file, non i primi due parametri (spesso il tempo).
        s.px = if self.nx.is_empty() { ix } else { trova(&self.nx, self.px).unwrap_or(ix) };
        s.py = if self.ny.is_empty() { iy } else { trova(&self.ny, self.py).unwrap_or(iy) };
        // Un canale che manca in questo file non deve dare X uguale a Y (una diagonale che non dice niente).
        if s.px == s.py && f.np() > 1 {
            (s.px, s.py) = if ix != iy { (ix, iy) } else { (s.px, (s.px + 1) % f.np()) };
        }
        let mut nuovi: Vec<Option<usize>> = Vec::with_capacity(self.gate.len());
        s.gate.clear();
        for g in &self.gate {
            let padre = g.dentro.map(|p| nuovi.get(p).copied().flatten());
            match (trova(&g.nx, g.px), trova(&g.ny, g.py), padre) {
                (Some(px), Some(py), None | Some(Some(_))) => {
                    nuovi.push(Some(s.gate.len()));
                    s.gate.push(Gate { px, py, dentro: padre.flatten(), ..g.clone() });
                }
                _ => nuovi.push(None),
            }
        }
        s.gate_eventi = self.gate_eventi.and_then(|i| nuovi.get(i).copied().flatten());
        s
    }
}

impl Default for Scelte {
    fn default() -> Scelte {
        Scelte { excel: true, csv: false, grafico: false, anonimo: false, solo_gate: false, gate_eventi: None, compensa: true, scala: Scala::Logaritmica, gate: Vec::new(), px: 0, py: 1, nx: String::new(), ny: String::new() }
    }
}

/// I due parametri di partenza per il dot plot: FSC-A e SSC-A se ci sono, altrimenti i primi due.
pub fn assi_iniziali(f: &Fcs) -> (usize, usize) {
    let cerca = |pref: &str| f.parametri.iter().position(|p| p.nome.to_ascii_uppercase().starts_with(pref) && (p.nome.to_ascii_uppercase().ends_with("-A") || p.nome.len() <= 4));
    let x = cerca("FSC").or_else(|| cerca("FS")).unwrap_or(0);
    let y = cerca("SSC").or_else(|| cerca("SS")).unwrap_or(if f.np() > 1 { 1 } else { 0 });
    (x, y.min(f.np().saturating_sub(1)))
}

/// Legge e prepara un file come lo vede la finestra: compensato se il file ha la matrice.
pub fn apri(path: &std::path::Path) -> Result<Fcs, String> {
    let mut f = fcs::leggi(path)?;
    let _ = f.compensa();
    Ok(f)
}
