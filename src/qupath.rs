//! Le annotazioni di QuPath (File › Export objects as GeoJSON): poligoni, rettangoli, ellissi (già
//! poligoni nel file), linee e punti, con la classe e il colore, in pixel del livello pieno del vetrino.
//! Si abbinano al vetrino con lo stesso nome; aree e lunghezze si ricalcolano con i micrometri per pixel
//! del vetrino. Da qui escono le misure (Excel), i ritagli delle regioni, il GeoJSON da riaprire in
//! QuPath, le regioni (ROI) dentro l'OME-TIFF e le annotazioni disegnate sulle immagini salvate.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::{json, Map, Value};

/// Un punto in pixel del livello pieno.
pub type Punto = (f64, f64);

/// La forma di un oggetto.
#[derive(Clone, Debug, PartialEq)]
pub enum Forma {
    /// Poligoni: ognuno è un contorno esterno seguito dai buchi.
    Poligoni(Vec<Vec<Vec<Punto>>>),
    /// Linee spezzate.
    Linee(Vec<Vec<Punto>>),
    /// Punti (le mitosi segnate a mano, i conteggi).
    Punti(Vec<Punto>),
}

/// Che oggetto di QuPath è.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tipo {
    Annotazione,
    Rilevamento,
    Cellula,
    Tessera,
}

impl Tipo {
    pub fn nome(self) -> &'static str {
        match self {
            Tipo::Annotazione => "annotazione",
            Tipo::Rilevamento => "rilevamento",
            Tipo::Cellula => "cellula",
            Tipo::Tessera => "tessera",
        }
    }

    fn qupath(self) -> &'static str {
        match self {
            Tipo::Annotazione => "annotation",
            Tipo::Rilevamento => "detection",
            Tipo::Cellula => "cell",
            Tipo::Tessera => "tile",
        }
    }
}

/// Un oggetto del file.
#[derive(Clone, Debug, PartialEq)]
pub struct Oggetto {
    pub tipo: Tipo,
    /// La classe di QuPath («Tumor», «Stroma»); `None` per gli oggetti senza classe.
    pub classe: Option<String>,
    pub colore: Option<[u8; 3]>,
    pub nome: Option<String>,
    pub forma: Forma,
    /// Le misure che QuPath ha già scritto nel file.
    pub misure: Vec<(String, f64)>,
    /// L'identificativo di QuPath, se c'è.
    pub id: Option<String>,
}

/// Le annotazioni lette.
#[derive(Clone, Debug, Default)]
pub struct Annotazioni {
    pub file: PathBuf,
    pub oggetti: Vec<Oggetto>,
}

/// Il colore di QuPath quando la classe non lo dice.
const COLORE_SENZA_CLASSE: [u8; 3] = [255, 0, 0];

/// Le classi di QuPath con il loro colore di fabbrica.
const COLORI_QUPATH: &[(&str, [u8; 3])] = &[
    ("tumor", [200, 0, 0]),
    ("stroma", [150, 200, 150]),
    ("immune cells", [160, 90, 160]),
    ("necrosis", [50, 50, 50]),
    ("other", [255, 200, 0]),
    ("region*", [0, 0, 180]),
    ("ignore*", [180, 180, 180]),
    ("positive", [200, 50, 50]),
    ("negative", [112, 112, 225]),
];

fn err(e: impl std::fmt::Display) -> String {
    format!("annotazioni non lette: {e}")
}

fn punto(v: &Value) -> Option<Punto> {
    let a = v.as_array()?;
    Some((a.first()?.as_f64()?, a.get(1)?.as_f64()?))
}

fn punti(v: &Value) -> Vec<Punto> {
    v.as_array().map(|a| a.iter().filter_map(punto).collect()).unwrap_or_default()
}

fn anelli(v: &Value) -> Vec<Vec<Punto>> {
    v.as_array().map(|a| a.iter().map(punti).filter(|r| r.len() >= 3).collect()).unwrap_or_default()
}

/// La forma di una geometria GeoJSON (anche una GeometryCollection: si uniscono le parti dello stesso genere).
fn forma(g: &Value) -> Option<Forma> {
    let c = g.get("coordinates");
    match g.get("type")?.as_str()? {
        "Polygon" => Some(Forma::Poligoni(vec![anelli(c?)]).filter_vuota()),
        "MultiPolygon" => Some(Forma::Poligoni(c?.as_array()?.iter().map(anelli).filter(|p| !p.is_empty()).collect()).filter_vuota()),
        "LineString" => Some(Forma::Linee(vec![punti(c?)])),
        "MultiLineString" => Some(Forma::Linee(c?.as_array()?.iter().map(punti).collect())),
        "Point" => Some(Forma::Punti(vec![punto(c?)?])),
        "MultiPoint" => Some(Forma::Punti(punti(c?))),
        "GeometryCollection" => {
            let parti: Vec<Forma> = g.get("geometries")?.as_array()?.iter().filter_map(forma).collect();
            let mut pol = Vec::new();
            let mut lin = Vec::new();
            let mut pun = Vec::new();
            for p in parti {
                match p {
                    Forma::Poligoni(v) => pol.extend(v),
                    Forma::Linee(v) => lin.extend(v),
                    Forma::Punti(v) => pun.extend(v),
                }
            }
            if !pol.is_empty() {
                Some(Forma::Poligoni(pol))
            } else if !lin.is_empty() {
                Some(Forma::Linee(lin))
            } else {
                Some(Forma::Punti(pun))
            }
        }
        _ => None,
    }
}

trait Vuota {
    fn filter_vuota(self) -> Self;
}

impl Vuota for Forma {
    fn filter_vuota(self) -> Self {
        match self {
            Forma::Poligoni(v) => Forma::Poligoni(v.into_iter().filter(|p| !p.is_empty()).collect()),
            f => f,
        }
    }
}

/// Un colore di QuPath: [r, g, b] (0.3 e dopo) o un intero ARGB (0.2).
fn colore(v: &Value) -> Option<[u8; 3]> {
    if let Some(a) = v.as_array() {
        let c = |i: usize| a.get(i).and_then(|x| x.as_f64()).map(|x| x.clamp(0.0, 255.0) as u8);
        return Some([c(0)?, c(1)?, c(2)?]);
    }
    let n = v.as_i64()? as u32;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

fn colore_classe(nome: &str) -> [u8; 3] {
    let n = nome.to_ascii_lowercase();
    COLORI_QUPATH.iter().find(|(k, _)| *k == n).map(|(_, c)| *c).unwrap_or_else(|| {
        // Un colore fisso per il nome, come fa QuPath per le classi nuove.
        let h = n.bytes().fold(5381u32, |h, b| h.wrapping_mul(33) ^ b as u32);
        [64 + (h % 160) as u8, 64 + ((h >> 8) % 160) as u8, 64 + ((h >> 16) % 160) as u8]
    })
}

/// Un oggetto (Feature) di QuPath.
fn oggetto(f: &Value) -> Option<Oggetto> {
    let forma = forma(f.get("geometry")?)?;
    let pr = f.get("properties").cloned().unwrap_or(Value::Null);
    let tipo = match pr.get("objectType").and_then(|t| t.as_str()).unwrap_or("annotation") {
        "detection" => Tipo::Rilevamento,
        "cell" => Tipo::Cellula,
        "tile" => Tipo::Tessera,
        _ => Tipo::Annotazione,
    };
    // La classe: «classification» (0.3 e dopo), «pathClass» (prima); un nome o un oggetto con nome e colore.
    let cl = pr.get("classification").or_else(|| pr.get("pathClass"));
    let (classe, mut col) = match cl {
        Some(Value::String(s)) => (Some(s.clone()), None),
        Some(Value::Object(o)) => {
            let nome = o.get("name").and_then(|n| n.as_str()).map(String::from).or_else(|| o.get("names").and_then(|n| n.as_array()).map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(": ")));
            (nome, o.get("color").or_else(|| o.get("colorRGB")).and_then(colore))
        }
        _ => (None, None),
    };
    let classe = classe.filter(|c| !c.trim().is_empty());
    if col.is_none() {
        col = pr.get("color").and_then(colore).or_else(|| classe.as_deref().map(colore_classe));
    }
    let mut misure = Vec::new();
    match pr.get("measurements") {
        Some(Value::Object(m)) => {
            for (k, v) in m {
                if let Some(x) = v.as_f64() {
                    misure.push((k.clone(), x));
                }
            }
        }
        Some(Value::Array(a)) => {
            for m in a {
                if let (Some(k), Some(x)) = (m.get("name").and_then(|n| n.as_str()), m.get("value").and_then(|v| v.as_f64())) {
                    misure.push((k.to_string(), x));
                }
            }
        }
        _ => {}
    }
    let id = f.get("id").and_then(|i| i.as_str()).map(String::from);
    let nome = pr.get("name").and_then(|n| n.as_str()).map(String::from).filter(|n| !n.is_empty());
    Some(Oggetto { tipo, classe, colore: col, nome, forma, misure, id })
}

/// Legge il GeoJSON di QuPath: una FeatureCollection, un elenco di Feature o una Feature sola.
pub fn leggi_testo(testo: &str) -> Result<Vec<Oggetto>, String> {
    let v: Value = serde_json::from_str(testo.trim_start_matches('\u{feff}')).map_err(err)?;
    let feature: Vec<&Value> = match &v {
        Value::Array(a) => a.iter().collect(),
        Value::Object(o) if o.get("type").and_then(|t| t.as_str()) == Some("FeatureCollection") => o.get("features").and_then(|f| f.as_array()).map(|a| a.iter().collect()).unwrap_or_default(),
        Value::Object(_) => vec![&v],
        _ => return Err(err("non è un GeoJSON")),
    };
    let mut out: Vec<Oggetto> = feature.into_iter().filter_map(oggetto).collect();
    out.retain(|o| match &o.forma {
        Forma::Poligoni(p) => !p.is_empty(),
        Forma::Linee(l) => l.iter().any(|l| l.len() >= 2),
        Forma::Punti(p) => !p.is_empty(),
    });
    Ok(out)
}

pub fn leggi(path: &Path) -> Result<Annotazioni, String> {
    let b = crate::input_file::read(path).map_err(err)?;
    if b.len() > 2 << 30 {
        return Err(err("file troppo grande"));
    }
    let oggetti = leggi_testo(&String::from_utf8_lossy(&b))?;
    Ok(Annotazioni { file: path.to_path_buf(), oggetti })
}

/// Vero se il file sembra un GeoJSON (anche con estensione .json): legge solo l'inizio.
pub fn is_geojson(path: &Path) -> bool {
    let ext = crate::engine::extension(path);
    if ext == "geojson" {
        return true;
    }
    if ext != "json" {
        return false;
    }
    let mut head = Vec::new();
    use std::io::Read;
    if crate::input_file::File::open(path).and_then(|f| f.take(4096).read_to_end(&mut head)).is_err() {
        return false;
    }
    let s = String::from_utf8_lossy(&head);
    s.contains("\"Feature") && (s.contains("\"geometry\"") || s.contains("FeatureCollection"))
}

/// Gli abbinamenti fatti a mano (un .geojson con un nome diverso dal vetrino).
static ABBINATI: Mutex<Vec<(PathBuf, PathBuf)>> = Mutex::new(Vec::new());

/// Abbina a mano le annotazioni `geojson` al vetrino `vetrino`.
pub fn abbina(vetrino: &Path, geojson: &Path) {
    if let Ok(mut a) = ABBINATI.lock() {
        a.retain(|(v, _)| v != vetrino);
        a.push((vetrino.to_path_buf(), geojson.to_path_buf()));
    }
}

/// Vero se le annotazioni del vetrino sono state abbinate a mano: un file diverso da quello che ha il suo
/// nome (un .geojson col nome del vetrino messo in coda insieme a lui resta «abbinato per nome»).
pub fn abbinata_a_mano(vetrino: &Path) -> bool {
    let Some(g) = ABBINATI.lock().ok().and_then(|a| a.iter().find(|(v, _)| v == vetrino).map(|(_, g)| g.clone())) else {
        return false;
    };
    per_nome(vetrino).is_none_or(|p| !stesso_file(&p, &g))
}

fn stesso_file(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(x), Ok(y)) if x == y)
}

/// Toglie l'abbinamento fatto a mano.
pub fn separa(vetrino: &Path) {
    if let Ok(mut a) = ABBINATI.lock() {
        a.retain(|(v, _)| v != vetrino);
    }
}

/// Il nome del vetrino senza le estensioni: «caso.svs» → «caso», «caso.ome.tiff» → «caso».
fn radice(p: &Path) -> String {
    let n = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let basso = n.to_ascii_lowercase();
    for doppia in [".ome.tiff", ".ome.tif"] {
        if basso.ends_with(doppia) {
            return n[..n.len() - doppia.len()].to_string();
        }
    }
    n.rsplit_once('.').map(|(a, _)| a.to_string()).unwrap_or(n)
}

/// Le annotazioni del vetrino: abbinate a mano, o accanto con lo stesso nome («caso.geojson»,
/// «caso.svs.geojson», «caso.json»). Per un vetrino DICOM anche nella cartella sopra, col nome della cartella.
pub fn abbinate(vetrino: &Path) -> Option<PathBuf> {
    if let Some(p) = ABBINATI.lock().ok().and_then(|a| a.iter().find(|(v, _)| v == vetrino).map(|(_, g)| g.clone())) {
        if p.is_file() {
            return Some(p);
        }
    }
    per_nome(vetrino)
}

/// Mette il GeoJSON scelto accanto al vetrino, col nome del vetrino («caso.geojson»), dove lo trova ogni processo
/// (il processo lavoro del telefono non vede gli abbinamenti fatti a mano). Restituisce dove sta ora.
pub fn accanto(vetrino: &Path, geojson: &Path) -> Result<PathBuf, String> {
    if !is_geojson(geojson) {
        return Err("non è un file di annotazioni QuPath (GeoJSON)".into());
    }
    let dir = vetrino.parent().ok_or("il vetrino non ha una cartella")?;
    let dest = dir.join(format!("{}.geojson", radice(vetrino)));
    if !stesso_file(geojson, &dest) {
        std::fs::copy(geojson, &dest).map_err(|e| format!("annotazioni non copiate: {e}"))?;
    }
    abbina(vetrino, &dest);
    Ok(dest)
}

/// Le annotazioni accanto al vetrino con il suo nome.
fn per_nome(vetrino: &Path) -> Option<PathBuf> {
    let dir = vetrino.parent()?;
    let nome = vetrino.file_name()?.to_string_lossy().into_owned();
    let r = radice(vetrino);
    let mut prove = vec![dir.join(format!("{r}.geojson")), dir.join(format!("{nome}.geojson")), dir.join(format!("{r}.json"))];
    if let (Some(su), Some(cart)) = (dir.parent(), dir.file_name()) {
        prove.push(su.join(format!("{}.geojson", cart.to_string_lossy())));
    }
    prove.into_iter().find(|p| p.is_file() && is_geojson(p))
}

// ---------------------------------------------------------------------------------------------
// Misure

/// L'area con il segno di un anello (formula dell'area di Gauss), in pixel².
fn area_anello(r: &[Punto]) -> f64 {
    let mut a = 0.0;
    for i in 0..r.len() {
        let (x0, y0) = r[i];
        let (x1, y1) = r[(i + 1) % r.len()];
        a += x0 * y1 - x1 * y0;
    }
    a / 2.0
}

fn lunghezza(l: &[Punto], chiusa: bool) -> f64 {
    let mut s: f64 = l.windows(2).map(|w| ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt()).sum();
    if chiusa && l.len() > 2 && l.first() != l.last() {
        let (a, b) = (l[0], l[l.len() - 1]);
        s += ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
    }
    s
}

/// Vero se il punto sta dentro l'anello (regola pari-dispari).
fn dentro_anello(p: Punto, r: &[Punto]) -> bool {
    let mut dentro = false;
    let mut j = r.len() - 1;
    for i in 0..r.len() {
        let (xi, yi) = r[i];
        let (xj, yj) = r[j];
        if (yi > p.1) != (yj > p.1) && p.0 < (xj - xi) * (p.1 - yi) / (yj - yi) + xi {
            dentro = !dentro;
        }
        j = i;
    }
    dentro
}

impl Oggetto {
    /// L'area in pixel² (i buchi tolti); zero per linee e punti.
    pub fn area_px(&self) -> f64 {
        match &self.forma {
            Forma::Poligoni(p) => p.iter().map(|pol| pol.iter().enumerate().map(|(i, r)| if i == 0 { area_anello(r).abs() } else { -area_anello(r).abs() }).sum::<f64>().max(0.0)).sum(),
            _ => 0.0,
        }
    }

    /// Il perimetro dei poligoni o la lunghezza delle linee, in pixel.
    pub fn lunghezza_px(&self) -> f64 {
        match &self.forma {
            Forma::Poligoni(p) => p.iter().flat_map(|pol| pol.first()).map(|r| lunghezza(r, true)).sum(),
            Forma::Linee(l) => l.iter().map(|l| lunghezza(l, false)).sum(),
            Forma::Punti(_) => 0.0,
        }
    }

    pub fn n_punti(&self) -> usize {
        match &self.forma {
            Forma::Punti(p) => p.len(),
            _ => 0,
        }
    }

    /// Il riquadro che contiene l'oggetto: x0, y0, x1, y1 in pixel.
    pub fn riquadro(&self) -> (f64, f64, f64, f64) {
        let mut b = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        let mut metti = |p: &Punto| {
            b.0 = b.0.min(p.0);
            b.1 = b.1.min(p.1);
            b.2 = b.2.max(p.0);
            b.3 = b.3.max(p.1);
        };
        match &self.forma {
            Forma::Poligoni(p) => p.iter().flatten().flatten().for_each(&mut metti),
            Forma::Linee(l) => l.iter().flatten().for_each(&mut metti),
            Forma::Punti(p) => p.iter().for_each(&mut metti),
        }
        b
    }

    /// Il centro: il baricentro dei poligoni, il punto medio dei punti e delle linee.
    pub fn centro(&self) -> Punto {
        if let Forma::Poligoni(p) = &self.forma {
            let (mut cx, mut cy, mut aa) = (0.0, 0.0, 0.0);
            for r in p.iter().filter_map(|pol| pol.first()) {
                let a = area_anello(r);
                if a.abs() < 1e-9 {
                    continue;
                }
                let (mut sx, mut sy) = (0.0, 0.0);
                for i in 0..r.len() {
                    let (x0, y0) = r[i];
                    let (x1, y1) = r[(i + 1) % r.len()];
                    let c = x0 * y1 - x1 * y0;
                    sx += (x0 + x1) * c;
                    sy += (y0 + y1) * c;
                }
                cx += sx / 6.0;
                cy += sy / 6.0;
                aa += a;
            }
            if aa.abs() > 1e-9 {
                return (cx / aa, cy / aa);
            }
        }
        let b = self.riquadro();
        ((b.0 + b.2) / 2.0, (b.1 + b.3) / 2.0)
    }

    /// Vero se il punto sta dentro l'oggetto (solo i poligoni hanno un dentro).
    pub fn contiene(&self, p: Punto) -> bool {
        let Forma::Poligoni(pol) = &self.forma else { return false };
        pol.iter().any(|anelli| anelli.first().is_some_and(|r| dentro_anello(p, r)) && !anelli.iter().skip(1).any(|h| dentro_anello(p, h)))
    }

    /// Il nome da mostrare: la classe, o «senza classe».
    pub fn classe_o(&self) -> &str {
        self.classe.as_deref().unwrap_or("senza classe")
    }

    pub fn colore_o(&self) -> [u8; 3] {
        self.colore.unwrap_or(COLORE_SENZA_CLASSE)
    }

    /// Vero se è una mitosi (classe o nome che lo dicono).
    pub fn e_mitosi(&self) -> bool {
        let m = |s: &Option<String>| s.as_deref().is_some_and(|s| s.to_ascii_lowercase().contains("mitos") || s.to_ascii_lowercase().contains("mitot"));
        m(&self.classe) || m(&self.nome)
    }
}

/// Il riepilogo di una classe.
#[derive(Clone, Debug, PartialEq)]
pub struct Classe {
    pub nome: String,
    pub colore: [u8; 3],
    pub oggetti: usize,
    /// Somma delle aree dei poligoni, in mm² (in pixel² se il vetrino non ha la risoluzione).
    pub area: f64,
    /// Somma di perimetri e linee, in µm (in pixel senza risoluzione).
    pub lunghezza: f64,
    pub punti: usize,
}

impl Annotazioni {
    /// Le classi presenti, nell'ordine in cui compaiono, con quanti oggetti, aree e lunghezze.
    pub fn classi(&self, mpp: Option<f64>) -> Vec<Classe> {
        let mut out: Vec<Classe> = Vec::new();
        let (k_area, k_lung) = match mpp {
            Some(m) => (m * m / 1e6, m),
            None => (1.0, 1.0),
        };
        for o in &self.oggetti {
            let nome = o.classe_o().to_string();
            let i = match out.iter().position(|c| c.nome == nome) {
                Some(i) => i,
                None => {
                    out.push(Classe { nome, colore: o.colore_o(), oggetti: 0, area: 0.0, lunghezza: 0.0, punti: 0 });
                    out.len() - 1
                }
            };
            let c = &mut out[i];
            c.oggetti += 1;
            c.area += o.area_px() * k_area;
            c.lunghezza += o.lunghezza_px() * k_lung;
            c.punti += o.n_punti();
        }
        out
    }

    /// Solo gli oggetti delle classi scelte (tutte se `classi` è vuoto).
    pub fn filtra(&self, classi: &[String]) -> Annotazioni {
        if classi.is_empty() {
            return self.clone();
        }
        Annotazioni { file: self.file.clone(), oggetti: self.oggetti.iter().filter(|o| classi.iter().any(|c| c == o.classe_o())).cloned().collect() }
    }

    /// Le regioni (annotazioni con un'area): quelle che si misurano e si ritagliano.
    pub fn regioni(&self) -> impl Iterator<Item = (usize, &Oggetto)> {
        self.oggetti.iter().enumerate().filter(|(_, o)| o.tipo == Tipo::Annotazione && o.area_px() > 0.0)
    }

    /// Le mitosi (punti o rilevamenti di classe «Mitosi») dentro l'oggetto.
    pub fn mitosi_in(&self, o: &Oggetto) -> usize {
        self.oggetti
            .iter()
            .filter(|m| m.e_mitosi() && !std::ptr::eq(*m, o))
            .map(|m| match &m.forma {
                Forma::Punti(p) => p.iter().filter(|p| o.contiene(**p)).count(),
                _ => usize::from(o.contiene(m.centro())),
            })
            .sum()
    }

    /// I rilevamenti e le cellule dentro l'oggetto.
    pub fn cellule_in(&self, o: &Oggetto) -> usize {
        self.oggetti.iter().filter(|m| matches!(m.tipo, Tipo::Rilevamento | Tipo::Cellula) && o.contiene(m.centro())).count()
    }
}

// ---------------------------------------------------------------------------------------------
// Uscite

/// Un numero con la virgola, come nei fogli italiani.
fn num(v: f64, cifre: usize) -> String {
    format!("{v:.cifre$}").replace('.', ",")
}

/// La frase che descrive le annotazioni: «24 oggetti in 5 classi».
pub fn frase(a: &Annotazioni) -> String {
    let n = a.oggetti.len();
    let c = a.classi(None).len();
    let o = if n == 1 { "oggetto" } else { "oggetti" };
    let cl = if c == 1 { "classe" } else { "classi" };
    format!("{n} {o} in {c} {cl}")
}

/// Le misure in Excel: un foglio per gli oggetti (classe, area, perimetro, mitosi e cellule dentro,
/// posizione) e uno per le classi.
pub fn excel(a: &Annotazioni, mpp: Option<f64>, vetrino: &str) -> Result<Vec<u8>, String> {
    use rust_xlsxwriter::{Color, Format, FormatBorder, Workbook};
    let e = |e: rust_xlsxwriter::XlsxError| e.to_string();
    let mut book = Workbook::new();
    let titoli = Format::new().set_bold().set_background_color(Color::RGB(0xE3F1E6)).set_border_bottom(FormatBorder::Thin);
    let (ua, ul) = if mpp.is_some() { ("mm²", "µm") } else { ("pixel²", "pixel") };
    let (k_area, k_lung) = match mpp {
        Some(m) => (m * m / 1e6, m),
        None => (1.0, 1.0),
    };
    {
        let ws = book.add_worksheet();
        ws.set_name("Oggetti").map_err(e)?;
        let intest = ["N.", "Classe", "Tipo", "Nome", &format!("Area ({ua})"), &format!("Perimetro o lunghezza ({ul})"), "Punti", "Mitosi dentro", "Cellule dentro", "Centro x (pixel)", "Centro y (pixel)", "Larghezza (pixel)", "Altezza (pixel)"];
        for (c, t) in intest.iter().enumerate() {
            ws.write_string_with_format(0, c as u16, *t, &titoli).map_err(e)?;
        }
        for (i, o) in a.oggetti.iter().enumerate() {
            let r = i as u32 + 1;
            let b = o.riquadro();
            let (cx, cy) = o.centro();
            ws.write_number(r, 0, (i + 1) as f64).map_err(e)?;
            ws.write_string(r, 1, o.classe_o()).map_err(e)?;
            ws.write_string(r, 2, o.tipo.nome()).map_err(e)?;
            ws.write_string(r, 3, o.nome.as_deref().unwrap_or("")).map_err(e)?;
            let area = o.area_px() * k_area;
            if area > 0.0 {
                ws.write_number(r, 4, area).map_err(e)?;
            }
            let l = o.lunghezza_px() * k_lung;
            if l > 0.0 {
                ws.write_number(r, 5, l).map_err(e)?;
            }
            if o.n_punti() > 0 {
                ws.write_number(r, 6, o.n_punti() as f64).map_err(e)?;
            }
            if area > 0.0 {
                ws.write_number(r, 7, a.mitosi_in(o) as f64).map_err(e)?;
                ws.write_number(r, 8, a.cellule_in(o) as f64).map_err(e)?;
            }
            ws.write_number(r, 9, cx.round()).map_err(e)?;
            ws.write_number(r, 10, cy.round()).map_err(e)?;
            ws.write_number(r, 11, (b.2 - b.0).round()).map_err(e)?;
            ws.write_number(r, 12, (b.3 - b.1).round()).map_err(e)?;
        }
        ws.set_column_width(1, 22).map_err(e)?;
        ws.set_column_width(3, 18).map_err(e)?;
        ws.set_column_range_width(4, 12, 16).map_err(e)?;
        ws.set_freeze_panes(1, 0).map_err(e)?;
    }
    {
        let ws = book.add_worksheet();
        ws.set_name("Classi").map_err(e)?;
        let intest = ["Classe", "Oggetti", &format!("Area totale ({ua})"), &format!("Perimetri e linee ({ul})"), "Punti"];
        for (c, t) in intest.iter().enumerate() {
            ws.write_string_with_format(0, c as u16, *t, &titoli).map_err(e)?;
        }
        for (i, c) in a.classi(mpp).iter().enumerate() {
            let r = i as u32 + 1;
            let colore = Format::new().set_font_color(Color::RGB(((c.colore[0] as u32) << 16) | ((c.colore[1] as u32) << 8) | c.colore[2] as u32)).set_bold();
            ws.write_string_with_format(r, 0, &c.nome, &colore).map_err(e)?;
            ws.write_number(r, 1, c.oggetti as f64).map_err(e)?;
            ws.write_number(r, 2, c.area).map_err(e)?;
            ws.write_number(r, 3, c.lunghezza).map_err(e)?;
            ws.write_number(r, 4, c.punti as f64).map_err(e)?;
        }
        ws.set_column_width(0, 24).map_err(e)?;
        ws.set_column_range_width(1, 4, 18).map_err(e)?;
    }
    {
        let ws = book.add_worksheet();
        ws.set_name("Vetrino").map_err(e)?;
        let righe = [
            ("Vetrino", vetrino.to_string()),
            ("Annotazioni", a.file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
            ("Oggetti", a.oggetti.len().to_string()),
            ("Risoluzione", mpp.map(|m| format!("{} µm per pixel", num(m, 4))).unwrap_or_else(|| "non scritta nel vetrino: misure in pixel".into())),
        ];
        for (r, (k, v)) in righe.iter().enumerate() {
            ws.write_string_with_format(r as u32, 0, *k, &titoli).map_err(e)?;
            ws.write_string(r as u32, 1, v).map_err(e)?;
        }
        ws.set_column_width(0, 16).map_err(e)?;
        ws.set_column_width(1, 50).map_err(e)?;
    }
    book.save_to_buffer().map_err(e)
}

fn coordinate(f: &Forma, scala: f64) -> Value {
    let p = |p: &Punto| json!([p.0 * scala, p.1 * scala]);
    match f {
        Forma::Poligoni(v) if v.len() == 1 => json!({"type": "Polygon", "coordinates": v[0].iter().map(|r| chiudi(r).iter().map(p).collect::<Vec<_>>()).collect::<Vec<_>>()}),
        Forma::Poligoni(v) => json!({"type": "MultiPolygon", "coordinates": v.iter().map(|pol| pol.iter().map(|r| chiudi(r).iter().map(p).collect::<Vec<_>>()).collect::<Vec<_>>()).collect::<Vec<_>>()}),
        Forma::Linee(v) if v.len() == 1 => json!({"type": "LineString", "coordinates": v[0].iter().map(p).collect::<Vec<_>>()}),
        Forma::Linee(v) => json!({"type": "MultiLineString", "coordinates": v.iter().map(|l| l.iter().map(p).collect::<Vec<_>>()).collect::<Vec<_>>()}),
        Forma::Punti(v) if v.len() == 1 => json!({"type": "Point", "coordinates": p(&v[0])}),
        Forma::Punti(v) => json!({"type": "MultiPoint", "coordinates": v.iter().map(p).collect::<Vec<_>>()}),
    }
}

/// Un anello chiuso (l'ultimo punto uguale al primo), come vuole il GeoJSON.
fn chiudi(r: &[Punto]) -> Vec<Punto> {
    let mut v = r.to_vec();
    if v.first() != v.last() {
        if let Some(p) = v.first().copied() {
            v.push(p);
        }
    }
    v
}

/// Il GeoJSON da riaprire in QuPath sul vetrino salvato: gli stessi oggetti con classe, colore e
/// nome, e le misure ricalcolate (area e perimetro in µm). `scala` porta le coordinate sul vetrino
/// nuovo (1 se il livello pieno è lo stesso).
pub fn geojson(a: &Annotazioni, mpp: Option<f64>, scala: f64) -> String {
    let feature: Vec<Value> = a
        .oggetti
        .iter()
        .map(|o| {
            let mut pr = Map::new();
            pr.insert("objectType".into(), json!(o.tipo.qupath()));
            if let Some(n) = &o.nome {
                pr.insert("name".into(), json!(n));
            }
            if let Some(c) = &o.classe {
                pr.insert("classification".into(), json!({"name": c, "color": o.colore_o()}));
            } else if let Some(c) = o.colore {
                pr.insert("color".into(), json!(c));
            }
            let mut m = Map::new();
            for (k, v) in &o.misure {
                m.insert(k.clone(), json!(v));
            }
            if let Some(u) = mpp {
                if o.area_px() > 0.0 {
                    m.insert("Area µm^2".into(), json!(o.area_px() * u * u));
                    m.insert("Perimeter µm".into(), json!(o.lunghezza_px() * u));
                } else if matches!(o.forma, Forma::Linee(_)) {
                    m.insert("Length µm".into(), json!(o.lunghezza_px() * u));
                }
            }
            if a.mitosi_in(o) > 0 {
                m.insert("Mitosi".into(), json!(a.mitosi_in(o)));
            }
            if !m.is_empty() {
                pr.insert("measurements".into(), Value::Object(m));
            }
            let mut f = Map::new();
            f.insert("type".into(), json!("Feature"));
            if let Some(id) = &o.id {
                f.insert("id".into(), json!(id));
            }
            f.insert("geometry".into(), coordinate(&o.forma, scala));
            f.insert("properties".into(), Value::Object(pr));
            Value::Object(f)
        })
        .collect();
    serde_json::to_string_pretty(&json!({"type": "FeatureCollection", "features": feature})).unwrap_or_default()
}

fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Le regioni come ROI dell'OME-XML (da mettere dopo l'`Image`), più i riferimenti da mettere
/// dentro l'`Image`. Poligoni (solo il contorno esterno), linee e punti, con il colore della classe.
pub fn ome_roi(a: &Annotazioni) -> (String, String) {
    let (mut roi, mut rif) = (String::new(), String::new());
    let colore = |c: [u8; 3]| ((c[0] as i32) << 24) | ((c[1] as i32) << 16) | ((c[2] as i32) << 8) | 0xFF;
    for (i, o) in a.oggetti.iter().enumerate() {
        let testo = xml(&match &o.nome {
            Some(n) => format!("{}: {n}", o.classe_o()),
            None => o.classe_o().to_string(),
        });
        let stile = format!("StrokeColor=\"{}\" Text=\"{testo}\"", colore(o.colore_o()));
        let mut forme = String::new();
        let mut k = 0;
        let mut id = || {
            k += 1;
            format!("Shape:{i}:{}", k - 1)
        };
        match &o.forma {
            Forma::Poligoni(v) => {
                for r in v.iter().filter_map(|p| p.first()) {
                    let punti: Vec<String> = r.iter().map(|p| format!("{:.2},{:.2}", p.0, p.1)).collect();
                    forme += &format!("<Polygon ID=\"{}\" {stile} Points=\"{}\"/>", id(), punti.join(" "));
                }
            }
            Forma::Linee(v) => {
                for l in v {
                    let punti: Vec<String> = l.iter().map(|p| format!("{:.2},{:.2}", p.0, p.1)).collect();
                    forme += &format!("<Polyline ID=\"{}\" {stile} Points=\"{}\"/>", id(), punti.join(" "));
                }
            }
            Forma::Punti(v) => {
                for p in v {
                    forme += &format!("<Point ID=\"{}\" {stile} X=\"{:.2}\" Y=\"{:.2}\"/>", id(), p.0, p.1);
                }
            }
        }
        roi += &format!("<ROI ID=\"ROI:{i}\" Name=\"{testo}\"><Union>{forme}</Union></ROI>");
        rif += &format!("<ROIRef ID=\"ROI:{i}\"/>");
    }
    (roi, rif)
}

/// Disegna le annotazioni su un'immagine del vetrino ridotta di `riduzione` volte rispetto al
/// livello pieno: contorni dei poligoni e linee del colore della classe, punti come piccoli cerchi.
pub fn disegna(img: &mut image::RgbImage, a: &Annotazioni, riduzione: f64, origine: Punto) {
    let (w, h) = (img.width() as f64, img.height() as f64);
    // Lo spessore cresce un po' con l'immagine, perché si veda anche sulle panoramiche grandi.
    let spessore = ((w.max(h) / 1500.0).round() as i32).clamp(1, 4);
    let segno = |img: &mut image::RgbImage, x: f64, y: f64, c: [u8; 3]| {
        for dy in -(spessore / 2)..=(spessore - 1) / 2 {
            for dx in -(spessore / 2)..=(spessore - 1) / 2 {
                let (px, py) = (x as i64 + dx as i64, y as i64 + dy as i64);
                if px >= 0 && py >= 0 && (px as f64) < w && (py as f64) < h {
                    img.put_pixel(px as u32, py as u32, image::Rgb(c));
                }
            }
        }
    };
    let porta = |p: &Punto| ((p.0 - origine.0) / riduzione, (p.1 - origine.1) / riduzione);
    let linea = |img: &mut image::RgbImage, a: Punto, b: Punto, c: [u8; 3]| {
        let n = ((b.0 - a.0).abs().max((b.1 - a.1).abs()).ceil() as usize).clamp(1, 200_000);
        for i in 0..=n {
            let t = i as f64 / n as f64;
            segno(img, a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, c);
        }
    };
    for o in &a.oggetti {
        let c = o.colore_o();
        match &o.forma {
            Forma::Poligoni(v) => {
                for r in v.iter().flatten() {
                    let pts: Vec<Punto> = chiudi(r).iter().map(porta).collect();
                    for w in pts.windows(2) {
                        linea(img, w[0], w[1], c);
                    }
                }
            }
            Forma::Linee(v) => {
                for l in v {
                    let pts: Vec<Punto> = l.iter().map(porta).collect();
                    for w in pts.windows(2) {
                        linea(img, w[0], w[1], c);
                    }
                }
            }
            Forma::Punti(v) => {
                let raggio = (spessore as f64 * 3.0).max(3.0);
                for p in v {
                    let (x, y) = porta(p);
                    let n = 24;
                    for i in 0..n {
                        let a0 = i as f64 / n as f64 * std::f64::consts::TAU;
                        let a1 = (i + 1) as f64 / n as f64 * std::f64::consts::TAU;
                        linea(img, (x + raggio * a0.cos(), y + raggio * a0.sin()), (x + raggio * a1.cos(), y + raggio * a1.sin()), c);
                    }
                }
            }
        }
    }
}

/// I ritagli delle regioni: un TIFF per regione, a piena risoluzione se ci sta, se no dal primo
/// livello in cui la regione sta in `MAX_RITAGLIO` pixel. Con `solo_dentro` fuori dal contorno è bianco.
pub const MAX_RITAGLIO: u64 = 100_000_000;

/// Un ritaglio pronto: il nome (classe e numero) e l'immagine.
pub struct Ritaglio {
    pub nome: String,
    pub img: image::RgbImage,
    /// Quante volte è ridotto rispetto al livello pieno (1 = piena risoluzione).
    pub riduzione: f64,
}

/// Ritaglia la regione `o` dal vetrino.
pub fn ritaglia(s: &crate::svs::Slide, path: &Path, o: &Oggetto, solo_dentro: bool) -> Result<(image::RgbImage, f64), String> {
    let pieno = s.full();
    let b = o.riquadro();
    let x0 = b.0.floor().max(0.0) as u32;
    let y0 = b.1.floor().max(0.0) as u32;
    let x1 = (b.2.ceil() as u32).min(pieno.width);
    let y1 = (b.3.ceil() as u32).min(pieno.height);
    if x1 <= x0 || y1 <= y0 {
        return Err("la regione è fuori dal vetrino".into());
    }
    // Il primo livello in cui la regione sta in memoria.
    let mut k = 0;
    while k + 1 < s.levels.len() {
        let l = &s.levels[k];
        let r = pieno.width as f64 / l.width as f64;
        let pix = ((x1 - x0) as f64 / r) * ((y1 - y0) as f64 / r);
        if pix <= MAX_RITAGLIO as f64 {
            break;
        }
        k += 1;
    }
    let l = &s.levels[k];
    let (rx, ry) = (pieno.width as f64 / l.width as f64, pieno.height as f64 / l.height as f64);
    let lx0 = ((x0 as f64 / rx) as u32).min(l.width - 1);
    let ly0 = ((y0 as f64 / ry) as u32).min(l.height - 1);
    let lx1 = ((x1 as f64 / rx).ceil() as u32).clamp(lx0 + 1, l.width);
    let ly1 = ((y1 as f64 / ry).ceil() as u32).clamp(ly0 + 1, l.height);
    let mut img = s.read_region(path, k, lx0, ly0, lx1 - lx0, ly1 - ly0)?;
    if solo_dentro {
        for (x, y, p) in img.enumerate_pixels_mut() {
            let q = ((lx0 + x) as f64 * rx + rx / 2.0, (ly0 + y) as f64 * ry + ry / 2.0);
            if !o.contiene(q) {
                *p = image::Rgb([255, 255, 255]);
            }
        }
    }
    Ok((img, rx))
}

/// Un ritaglio in TIFF (LZW, senza perdite) con i micrometri per pixel scritti dentro, come li leggono QuPath e Fiji.
pub fn tiff(img: &image::RgbImage, mpp: Option<f64>) -> Result<Vec<u8>, String> {
    use tiff::encoder::{colortype, Compression, Rational, TiffEncoder};
    let mut out = std::io::Cursor::new(Vec::new());
    let mut enc = TiffEncoder::new(&mut out).map_err(|e| e.to_string())?.with_compression(Compression::Lzw);
    let mut im = enc.new_image::<colortype::RGB8>(img.width(), img.height()).map_err(|e| e.to_string())?;
    if let Some(m) = mpp.filter(|m| *m > 0.0) {
        // Pixel per centimetro, con tre decimali.
        let per_cm = (10_000.0 / m * 1000.0).round().clamp(1.0, u32::MAX as f64) as u32;
        im.resolution(tiff::tags::ResolutionUnit::Centimeter, Rational { n: per_cm, d: 1000 });
    }
    im.write_data(img.as_raw()).map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

/// Un nome di file sicuro dalla classe.
pub fn nome_file(s: &str) -> String {
    let v: String = s.chars().map(|c| if c.is_alphanumeric() || c == '-' { c } else { '_' }).collect();
    let v = v.trim_matches('_').to_string();
    if v.is_empty() {
        "regione".into()
    } else {
        v.chars().take(40).collect()
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    const ESEMPIO: &str = r#"{"type":"FeatureCollection","features":[
      {"type":"Feature","id":"a1","geometry":{"type":"Polygon","coordinates":[[[0,0],[100,0],[100,100],[0,100],[0,0]],[[10,10],[20,10],[20,20],[10,20],[10,10]]]},
       "properties":{"objectType":"annotation","classification":{"name":"Tumor","color":[200,0,0]},"name":"Area 1"}},
      {"type":"Feature","geometry":{"type":"MultiPoint","coordinates":[[50,50],[60,60],[500,500]]},
       "properties":{"objectType":"annotation","classification":{"name":"Mitosi","color":[255,0,255]}}},
      {"type":"Feature","geometry":{"type":"LineString","coordinates":[[0,0],[30,40]]},
       "properties":{"objectType":"annotation"}},
      {"type":"Feature","geometry":{"type":"Polygon","coordinates":[[[40,40],[44,40],[44,44],[40,44]]]},
       "properties":{"objectType":"cell","classification":{"name":"Positive"},"measurements":{"Nucleus: Area":12.5}}}
    ]}"#;

    #[test]
    fn legge_classi_forme_e_misure() {
        let o = leggi_testo(ESEMPIO).unwrap();
        assert_eq!(o.len(), 4);
        assert_eq!(o[0].classe.as_deref(), Some("Tumor"));
        assert_eq!(o[0].colore, Some([200, 0, 0]));
        assert_eq!(o[0].area_px(), 10_000.0 - 100.0);
        assert_eq!(o[0].lunghezza_px(), 400.0);
        assert_eq!(o[2].lunghezza_px(), 50.0);
        assert_eq!(o[1].n_punti(), 3);
        assert_eq!(o[3].tipo, Tipo::Cellula);
        assert_eq!(o[3].colore, Some([200, 50, 50]));
        assert_eq!(o[3].misure, vec![("Nucleus: Area".to_string(), 12.5)]);
        assert!(o[0].contiene((50.0, 50.0)) && !o[0].contiene((15.0, 15.0)) && !o[0].contiene((150.0, 5.0)));
        let a = Annotazioni { file: PathBuf::from("x.geojson"), oggetti: o };
        assert_eq!(a.mitosi_in(&a.oggetti[0]), 2);
        assert_eq!(a.cellule_in(&a.oggetti[0]), 1);
        let c = a.classi(Some(0.5));
        assert_eq!(c[0].nome, "Tumor");
        assert!((c[0].area - 9900.0 * 0.25 / 1e6).abs() < 1e-12);
        assert_eq!(c.iter().find(|c| c.nome == "senza classe").unwrap().lunghezza, 25.0);
        assert_eq!(frase(&a), "4 oggetti in 4 classi");
        assert_eq!(a.regioni().count(), 1);
    }

    #[test]
    fn un_elenco_di_feature_e_la_versione_vecchia_si_leggono() {
        let s = r#"[{"type":"Feature","geometry":{"type":"Polygon","coordinates":[[[0,0],[4,0],[4,4]]]},"properties":{"pathClass":{"name":"Stroma","colorRGB":-6895466},"measurements":[{"name":"A","value":1}]}}]"#;
        let o = leggi_testo(s).unwrap();
        assert_eq!(o[0].classe.as_deref(), Some("Stroma"));
        assert_eq!(o[0].colore, Some([150, 200, 150]));
        assert_eq!(o[0].misure.len(), 1);
        assert!(leggi_testo("{\"a\":1}").unwrap().is_empty());
        assert!(leggi_testo("non json").is_err());
    }

    #[test]
    fn il_geojson_di_ritorno_si_rilegge_uguale() {
        let a = Annotazioni { file: PathBuf::from("x.geojson"), oggetti: leggi_testo(ESEMPIO).unwrap() };
        let g = geojson(&a, Some(0.25), 1.0);
        let b = leggi_testo(&g).unwrap();
        assert_eq!(b.len(), a.oggetti.len());
        for (x, y) in a.oggetti.iter().zip(&b) {
            assert_eq!(x.classe, y.classe);
            assert_eq!(x.area_px(), y.area_px());
            assert_eq!(x.tipo, y.tipo);
        }
        assert!(b[0].misure.iter().any(|(k, v)| k == "Area µm^2" && (*v - 9900.0 / 16.0).abs() < 1e-9));
        assert!(b[0].misure.iter().any(|(k, v)| k == "Mitosi" && *v == 2.0));
        let (roi, rif) = ome_roi(&a);
        assert_eq!(rif.matches("ROIRef").count(), 4);
        assert!(roi.contains("<Polygon") && roi.contains("<Polyline") && roi.contains("<Point"));
        let x = excel(&a, Some(0.25), "caso.svs").unwrap();
        assert!(x.starts_with(b"PK"));
    }

    #[test]
    fn si_abbina_per_nome_e_a_mano() {
        let d = std::env::temp_dir().join(format!("cedro-qupath-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let v = d.join("caso 1.ome.tiff");
        std::fs::write(&v, b"x").unwrap();
        assert_eq!(abbinate(&v), None);
        let g = d.join("caso 1.geojson");
        std::fs::write(&g, ESEMPIO).unwrap();
        assert_eq!(abbinate(&v), Some(g.clone()));
        let altro = d.join("esportato.json");
        std::fs::write(&altro, ESEMPIO).unwrap();
        assert!(is_geojson(&altro));
        abbina(&v, &altro);
        assert_eq!(abbinate(&v), Some(altro));
        separa(&v);
        assert_eq!(abbinate(&v), Some(g));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn si_disegnano_sull_immagine() {
        let a = Annotazioni { file: PathBuf::from("x.geojson"), oggetti: leggi_testo(ESEMPIO).unwrap() };
        let mut img = image::RgbImage::from_pixel(60, 60, image::Rgb([255, 255, 255]));
        disegna(&mut img, &a, 2.0, (0.0, 0.0));
        assert_eq!(img.get_pixel(25, 0).0, [200, 0, 0]);
        assert_eq!(img.get_pixel(30, 30).0, [255, 255, 255]);
    }
}
