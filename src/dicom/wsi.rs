//! I vetrini digitali in DICOM (Whole Slide Imaging, supplemento 145 dello standard): una cartella di
//! file .dcm, uno per livello della piramide (più l'etichetta, la foto del vetrino e la miniatura),
//! legati dalla stessa serie. Ogni livello è un'immagine «a fotogrammi»: ogni fotogramma è una tessera,
//! in ordine (TILED_FULL) o con la sua posizione scritta a parte (TILED_SPARSE).
//!
//! Un livello pieno arriva a decine di GB: del file si legge solo l'intestazione, poi si trovano gli
//! indirizzi delle tessere (dalla tabella degli offset se c'è, se no saltando da un frammento all'altro)
//! e il vetrino diventa uno `svs::Slide` come gli altri: le tessere si leggono e si decodificano con lo
//! stesso codice degli Aperio (JPEG, JPEG 2000, non compresse).

use super::{find, tag, text, uint, DicomFile, Element, Syntax, Value};
use crate::input_file::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// VL Whole Slide Microscopy Image Storage.
pub const SOP_WSI: &str = "1.2.840.10008.5.1.4.1.1.77.1.6";

pub(crate) const TS_JPEG: &str = "1.2.840.10008.1.2.4.50";
const TS_J2K_LOSSLESS: &str = "1.2.840.10008.1.2.4.90";
const TS_J2K: &str = "1.2.840.10008.1.2.4.91";
const TS_HTJ2K: [&str; 3] = ["1.2.840.10008.1.2.4.201", "1.2.840.10008.1.2.4.202", "1.2.840.10008.1.2.4.203"];

const ITEM: u32 = tag(0xFFFE, 0xE000);
const SEQ_END: u32 = tag(0xFFFE, 0xE0DD);
const UNDEFINED: u32 = 0xFFFF_FFFF;

/// Cosa contiene un file della serie.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tipo {
    /// Un livello della piramide.
    Volume,
    /// L'etichetta (codice a barre, nome del caso).
    Etichetta,
    /// La foto del vetrino intero.
    Panoramica,
    /// Una miniatura del vetrino.
    Miniatura,
}

/// L'intestazione di un file della serie: quanto serve a trovarne le tessere.
#[derive(Clone, Debug)]
pub struct Testa {
    pub path: PathBuf,
    pub serie: String,
    pub studio: String,
    /// L'identificativo del vetrino (Container Identifier).
    pub contenitore: String,
    pub tipo: Tipo,
    /// Le misure dell'immagine intera (Total Pixel Matrix).
    pub width: u32,
    pub height: u32,
    /// Le misure di una tessera (Columns, Rows).
    pub tile_w: u32,
    pub tile_h: u32,
    pub fotogrammi: usize,
    /// In un livello diviso in più file: il numero (da 0) della prima tessera di questo file.
    pub inizio: usize,
    pub ts: String,
    pub fotometria: String,
    pub campioni: u16,
    pub bit: u16,
    pub planare: u16,
    /// Micrometri per pixel.
    pub mpp: Option<f32>,
    pub ingrandimento: Option<f32>,
    /// La posizione (colonna, riga, da 1) di ogni fotogramma nell'immagine intera; vuoto se le tessere sono in ordine.
    pub posizioni: Vec<(u32, u32)>,
    /// Gli indirizzi delle tessere dalla tabella estesa degli offset (dall'inizio del primo frammento), se c'è.
    eot: Option<(Vec<u64>, Vec<u64>)>,
    /// Dove comincia l'elemento dei pixel nel file.
    pixel_pos: u64,
    syntax: Syntax,
    /// L'intestazione letta (senza i pixel): serve alla copia anonima.
    pub(crate) file: DicomFile,
}

/// Vero se il file è un DICOM di microscopia a vetrino intero. Legge solo i primi KB.
pub fn is_wsi(path: &Path) -> bool {
    let mut head = Vec::with_capacity(8192);
    if File::open(path).and_then(|f| f.take(8192).read_to_end(&mut head)).is_err() {
        return false;
    }
    if !super::sniff(&head) {
        return false;
    }
    let uid = SOP_WSI.as_bytes();
    // Dopo l'UID non deve continuare un altro UID più lungo (…77.1.6 e …77.1.60 sono diversi).
    head.windows(uid.len() + 1).any(|w| w.starts_with(uid) && !matches!(w[uid.len()], b'0'..=b'9' | b'.'))
}

fn err(e: impl std::fmt::Display) -> String {
    format!("vetrino DICOM non letto: {e}")
}

/// Il primo elemento `t` dentro la prima voce della sequenza `seq`.
fn in_seq<'a>(list: &'a [Element], seq: u32, t: u32) -> Option<&'a Element> {
    match &find(list, seq)?.value {
        Value::Seq(items) => items.iter().find_map(|i| find(i, t)),
        _ => None,
    }
}

fn numbers(e: &Element) -> Vec<f64> {
    text(e.bytes()).split('\\').filter_map(|v| v.trim().parse::<f64>().ok()).collect()
}

/// L'intestazione del file, senza leggerne i pixel.
pub fn testa(path: &Path) -> Result<Testa, String> {
    let mut f = File::open(path).map_err(err)?;
    let lunghezza = f.metadata().map_err(err)?.len();
    // Si legge un inizio che cresce finché non contiene tutto quello che sta prima dei pixel: con le
    // tessere sparse la sequenza delle posizioni arriva a qualche decina di MB.
    let mut n: u64 = 1 << 20;
    let (file, pixel_pos) = loop {
        let quanto = n.min(lunghezza);
        let mut buf = vec![0u8; quanto as usize];
        f.seek(SeekFrom::Start(0)).map_err(err)?;
        f.read_exact(&mut buf).map_err(err)?;
        if let Some(fatto) = DicomFile::read_until_pixels(&buf, quanto == lunghezza).map_err(err)? {
            break fatto;
        }
        if n >= 1 << 30 {
            return Err(err("intestazione troppo grande"));
        }
        n *= 4;
    };
    let s = |t: u32| file.string(t).unwrap_or_default();
    let cls = file.string(tag(0x0008, 0x0016)).or_else(|| find(&file.meta, tag(0x0002, 0x0002)).map(|e| text(e.bytes()))).unwrap_or_default();
    if cls != SOP_WSI {
        return Err(err("non è un vetrino DICOM (VL Whole Slide Microscopy)"));
    }
    let tipo_img = s(tag(0x0008, 0x0008)).to_ascii_uppercase();
    let parti: Vec<&str> = tipo_img.split('\\').map(str::trim).collect();
    let tipo = match parti.get(2).copied().unwrap_or("VOLUME") {
        "LABEL" => Tipo::Etichetta,
        "OVERVIEW" => Tipo::Panoramica,
        "THUMBNAIL" => Tipo::Miniatura,
        _ => Tipo::Volume,
    };
    let tile_w = file.u32(tag(0x0028, 0x0011)).unwrap_or(0);
    let tile_h = file.u32(tag(0x0028, 0x0010)).unwrap_or(0);
    let width = file.u32(tag(0x0048, 0x0006)).unwrap_or(tile_w);
    let height = file.u32(tag(0x0048, 0x0007)).unwrap_or(tile_h);
    if tile_w == 0 || tile_h == 0 || width == 0 || height == 0 {
        return Err(err("misure mancanti"));
    }
    let fotogrammi = file.number(tag(0x0028, 0x0008)).unwrap_or(1.0).max(1.0) as usize;
    // Ogni fotogramma occupa almeno un byte del file: un numero rovinato (un miliardo) chiedeva elenchi
    // enormi in memoria e Cedro si chiudeva.
    if fotogrammi as u64 > lunghezza {
        return Err(err("numero di fotogrammi impossibile"));
    }
    // I micrometri per pixel: dalla distanza tra i pixel (in mm), se no dalla larghezza del vetrino.
    let spacing = in_seq(&file.body, tag(0x5200, 0x9229), tag(0x0028, 0x9110)).and_then(|e| match &e.value {
        Value::Seq(items) => items.first().and_then(|i| find(i, tag(0x0028, 0x0030))).map(numbers),
        _ => None,
    });
    let mpp = spacing
        .and_then(|v| v.get(1).or(v.first()).copied())
        .filter(|v| *v > 0.0)
        .map(|mm| (mm * 1000.0) as f32)
        .or_else(|| {
            let mm = find(&file.body, tag(0x0048, 0x0001)).and_then(|e| e.bytes().get(0..4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])))?;
            (mm > 0.0).then(|| mm * 1000.0 / width as f32)
        });
    let ingrandimento = in_seq(&file.body, tag(0x0048, 0x0105), tag(0x0048, 0x0113)).and_then(|e| numbers(e).first().copied()).filter(|m| *m > 0.0).map(|m| m as f32);
    let sparse = s(tag(0x0020, 0x9311)).eq_ignore_ascii_case("TILED_SPARSE");
    let mut posizioni = Vec::new();
    if sparse || (file.get(tag(0x0020, 0x9311)).is_none() && fotogrammi > 1) {
        if let Some(Value::Seq(items)) = find(&file.body, tag(0x5200, 0x9230)).map(|e| &e.value) {
            for it in items {
                let pos = match find(it, tag(0x0048, 0x021A)).map(|e| &e.value) {
                    Some(Value::Seq(p)) => p.first().and_then(|p| Some((uint(find(p, tag(0x0048, 0x021E))?, file.syntax)?, uint(find(p, tag(0x0048, 0x021F))?, file.syntax)?))),
                    _ => None,
                };
                posizioni.push(pos.unwrap_or((0, 0)));
            }
        }
        if sparse && posizioni.len() != fotogrammi {
            return Err(err("le posizioni delle tessere non corrispondono ai fotogrammi"));
        }
    }
    let ottanta = |t: u32| -> Option<Vec<u64>> {
        let b = file.get(t)?.bytes();
        (b.len() % 8 == 0 && !b.is_empty()).then(|| b.chunks_exact(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect())
    };
    let eot = match (ottanta(tag(0x7FE0, 0x0001)), ottanta(tag(0x7FE0, 0x0002))) {
        (Some(o), Some(l)) if o.len() == fotogrammi && l.len() == fotogrammi => Some((o, l)),
        _ => None,
    };
    Ok(Testa {
        path: path.to_path_buf(),
        serie: s(tag(0x0020, 0x000E)),
        studio: s(tag(0x0020, 0x000D)),
        contenitore: s(tag(0x0040, 0x0512)),
        tipo,
        width,
        height,
        tile_w,
        tile_h,
        fotogrammi,
        inizio: file.u32(tag(0x0020, 0x9228)).unwrap_or(0) as usize,
        ts: file.ts.clone(),
        fotometria: s(tag(0x0028, 0x0004)).to_ascii_uppercase(),
        campioni: file.u16(tag(0x0028, 0x0002)).unwrap_or(1),
        bit: file.u16(tag(0x0028, 0x0100)).unwrap_or(8),
        planare: file.u16(tag(0x0028, 0x0006)).unwrap_or(0),
        mpp,
        ingrandimento,
        posizioni,
        eot,
        pixel_pos: pixel_pos as u64,
        syntax: file.syntax,
        file,
    })
}

impl Testa {
    /// La compressione e la fotometria come le vuole `svs::decode_tile`.
    fn compressione(&self) -> Result<(u16, u16), String> {
        let ycbcr = self.fotometria.starts_with("YBR_FULL");
        let ts = self.ts.as_str();
        if ts == TS_JPEG {
            // Con la fotometria RGB i valori del JPEG sono già RGB: non si convertono.
            return Ok((crate::svs::JPEG, if self.fotometria == "RGB" { 2 } else { crate::svs::PHOTOMETRIC_YCBCR }));
        }
        if ts == TS_J2K || ts == TS_J2K_LOSSLESS || TS_HTJ2K.contains(&ts) {
            // YBR_ICT e YBR_RCT: la trasformazione è nel codestream e il decodificatore dà già RGB.
            return Ok((if ycbcr { crate::svs::JP2K_YCBCR } else { crate::svs::JP2K_RGB }, 2));
        }
        if matches!(ts, super::TS_EXPLICIT | super::TS_IMPLICIT) {
            if self.campioni == 3 && self.bit == 8 && self.planare == 0 && self.fotometria == "RGB" {
                return Ok((1, 2));
            }
            return Err(err(format!("pixel non compressi {} a {} bit non gestiti", self.fotometria, self.bit)));
        }
        Err(err(format!("compressione {ts} non gestita (si leggono JPEG, JPEG 2000 e non compresse)")))
    }

    /// Dove sta ogni fotogramma nel file: indirizzo e lunghezza dei byte compressi.
    pub(crate) fn fotogrammi_nel_file(&self) -> Result<Vec<(u64, u64)>, String> {
        let mut f = File::open(&self.path).map_err(err)?;
        let lunghezza = f.metadata().map_err(err)?.len();
        let mut leggi = |pos: u64, n: usize| -> Result<Vec<u8>, String> {
            let mut b = vec![0u8; n];
            f.seek(SeekFrom::Start(pos)).map_err(err)?;
            f.read_exact(&mut b).map_err(|_| err("file tagliato"))?;
            Ok(b)
        };
        let le32 = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        let h = leggi(self.pixel_pos, 12)?;
        let (len, dati) = if self.syntax == Syntax::ImplicitLE { (le32(&h[4..8]), self.pixel_pos + 8) } else { (le32(&h[8..12]), self.pixel_pos + 12) };
        let n = self.fotogrammi;
        if len != UNDEFINED {
            // Non compressi: i fotogrammi uno dopo l'altro, tutti della stessa misura.
            let fb = self.tile_w as u64 * self.tile_h as u64 * self.campioni as u64 * (self.bit as u64).div_ceil(8);
            if fb == 0 || fb.checked_mul(n as u64).and_then(|t| t.checked_add(dati)).is_none_or(|fine| fine > lunghezza) {
                return Err(err("file tagliato"));
            }
            return Ok((0..n as u64).map(|i| (dati + i * fb, fb)).collect());
        }
        // Compressi: la prima voce è la tabella degli offset (può essere vuota), poi un frammento per fotogramma.
        let voce = |b: &[u8]| -> (u32, u32) { (tag(u16::from_le_bytes([b[0], b[1]]), u16::from_le_bytes([b[2], b[3]])), le32(&b[4..8])) };
        let (t_bot, bot_len) = voce(&leggi(dati, 8)?);
        if t_bot != ITEM || bot_len == UNDEFINED {
            return Err(err("pixel compressi senza la tabella degli offset"));
        }
        let bot_len = bot_len as u64;
        let primo = dati + 8 + bot_len;
        if let Some((o, l)) = &self.eot {
            let out: Vec<(u64, u64)> = o.iter().zip(l).map(|(o, l)| (primo + o + 8, *l)).collect();
            if out.iter().all(|(o, l)| o + l <= lunghezza) {
                return Ok(out);
            }
        }
        let bot: Vec<u64> = if bot_len >= 4 && bot_len <= 64 << 20 { leggi(dati + 8, bot_len as usize)?.chunks_exact(4).map(|c| le32(c) as u64).collect() } else { Vec::new() };
        if bot.len() == n && bot.windows(2).all(|w| w[1] > w[0] + 8) && bot.first() == Some(&0) {
            // La tabella degli offset basta se ogni fotogramma è un frammento solo: si controlla il primo e l'ultimo.
            let mut out = Vec::with_capacity(n);
            for w in bot.windows(2) {
                out.push((primo + w[0] + 8, w[1] - w[0] - 8));
            }
            let ultimo = voce(&leggi(primo + bot[n - 1], 8)?);
            let primo_v = voce(&leggi(primo, 8)?);
            let atteso_primo = if n > 1 { bot[1] - 8 } else { primo_v.1 as u64 };
            if ultimo.0 == ITEM && primo_v.0 == ITEM && primo_v.1 as u64 == atteso_primo {
                out.push((primo + bot[n - 1] + 8, ultimo.1 as u64));
                if out.iter().all(|(o, l)| o + l <= lunghezza) {
                    return Ok(out);
                }
            }
        }
        // Senza tabella: si salta da un frammento all'altro leggendo solo le loro intestazioni.
        let mut out = Vec::with_capacity(n);
        let mut pos = primo;
        while pos + 8 <= lunghezza {
            let (t, l) = voce(&leggi(pos, 8)?);
            if t == SEQ_END {
                break;
            }
            if t != ITEM || l == UNDEFINED {
                return Err(err("frammenti dei pixel non validi"));
            }
            out.push((pos + 8, l as u64));
            pos += 8 + l as u64;
            if out.len() > n {
                break;
            }
        }
        if out.len() != n {
            return Err(err(format!("{} frammenti per {} tessere: le tessere in più frammenti non sono gestite", out.len(), n)));
        }
        if out.iter().any(|(o, l)| o + l > lunghezza) {
            return Err(err("file tagliato"));
        }
        Ok(out)
    }
}

/// I file .dcm della stessa serie (stessa cartella): i livelli, l'etichetta, la foto e la miniatura.
pub fn serie(path: &Path) -> Result<Vec<Testa>, String> {
    let base = testa(path)?;
    let dir = path.parent().unwrap_or(Path::new("."));
    let mut out = Vec::new();
    let mut voci: Vec<PathBuf> = std::fs::read_dir(dir).map_err(err)?.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_file()).collect();
    voci.sort();
    for p in voci.into_iter().take(2000) {
        if p == path {
            continue;
        }
        if !is_wsi(&p) {
            continue;
        }
        let Ok(t) = testa(&p) else { continue };
        let stessa = (!base.serie.is_empty() && t.serie == base.serie)
            // Etichetta e foto del vetrino a volte stanno in un'altra serie dello stesso studio e vetrino.
            || (t.tipo != Tipo::Volume && !base.contenitore.is_empty() && t.contenitore == base.contenitore && t.studio == base.studio);
        if stessa {
            out.push(t);
        }
    }
    out.insert(0, base);
    Ok(out)
}

/// Il nome da dare ai file fatti da un vetrino DICOM: il suo identificativo (Container Identifier) se c'è,
/// altrimenti la cartella che lo contiene. I file di una serie si chiamano spesso «000005.dcm», che non dice
/// di quale vetrino si tratta. `None` se `path` non è un vetrino DICOM.
pub fn nome_vetrino(path: &Path) -> Option<String> {
    if !matches!(crate::engine::extension(path).as_str(), "dcm" | "dicom" | "") || !is_wsi(path) {
        return None;
    }
    let pulito = |s: &str| s.chars().map(|c| if c.is_alphanumeric() || " -_.()".contains(c) { c } else { '_' }).collect::<String>().trim().trim_matches('.').to_string();
    if let Ok(t) = testa(path) {
        let c = pulito(&t.contenitore);
        if !c.is_empty() {
            return Some(c);
        }
    }
    path.parent()?.file_name().map(|n| pulito(&n.to_string_lossy())).filter(|n| !n.is_empty())
}

/// Il file del livello più grande della serie di `path`: quello che rappresenta il vetrino in coda.
pub fn principale(path: &Path) -> Option<PathBuf> {
    let s = serie(path).ok()?;
    s.iter().filter(|t| t.tipo == Tipo::Volume).max_by_key(|t| t.width as u64 * t.height as u64).map(|t| t.path.clone())
}

/// I file della coda con i vetrini DICOM ridotti a uno per serie (il livello più grande): una cartella
/// di sei file è un vetrino solo. Gli altri file restano come sono, in ordine.
pub fn raggruppa(file: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut visti = std::collections::HashSet::new();
    let mut fatti: std::collections::HashMap<PathBuf, Option<PathBuf>> = std::collections::HashMap::new();
    let mut out = Vec::with_capacity(file.len());
    for p in file {
        let ext = crate::engine::extension(&p);
        let forse = matches!(ext.as_str(), "dcm" | "dicom" | "") || crate::imgfmt::sniff_file(&p) == Some("dcm");
        if !forse || !is_wsi(&p) {
            if visti.insert(p.clone()) {
                out.push(p);
            }
            continue;
        }
        let pr = match fatti.get(&p) {
            Some(v) => v.clone(),
            None => {
                let pr = principale(&p);
                // Tutti i file della serie portano allo stesso principale: si legge la serie una volta sola.
                if let Ok(s) = serie(&p) {
                    for t in s {
                        fatti.insert(t.path, pr.clone());
                    }
                }
                fatti.insert(p.clone(), pr.clone());
                pr
            }
        };
        // Un'etichetta o una foto senza livelli resta un DICOM qualunque.
        let p = pr.unwrap_or(p);
        if visti.insert(p.clone()) {
            out.push(p);
        }
    }
    out
}

type Chiave = (PathBuf, Option<std::time::SystemTime>, u64);

/// I vetrini già aperti: miniatura, scheda e conversione aprono lo stesso vetrino più volte.
static APERTI: Mutex<Vec<(Chiave, crate::svs::Slide)>> = Mutex::new(Vec::new());

fn chiave(path: &Path) -> Chiave {
    let m = std::fs::metadata(path).ok();
    (path.to_path_buf(), m.as_ref().and_then(|m| m.modified().ok()), m.map(|m| m.len()).unwrap_or(0))
}

/// Il vetrino DICOM come `svs::Slide`: i livelli dal più grande, etichetta, foto e miniatura.
pub fn open_slide(path: &Path) -> Result<crate::svs::Slide, String> {
    let k = chiave(path);
    if let Some((_, s)) = APERTI.lock().ok().and_then(|a| a.iter().find(|(c, _)| *c == k).cloned()) {
        return Ok(s);
    }
    let s = apri(path)?;
    if let Ok(mut a) = APERTI.lock() {
        a.retain(|(c, _)| c.0 != k.0);
        a.push((k, s.clone()));
        if a.len() > 16 {
            a.remove(0);
        }
    }
    Ok(s)
}

/// I file da cui vengono le tessere di un livello: di solito uno; `quale` dice per ogni tessera da
/// quale file viene quando il livello è diviso in più file (vuoto se il file è uno solo).
#[derive(Debug)]
pub struct FileTessere {
    pub file: Vec<PathBuf>,
    pub quale: Vec<u8>,
}

/// Un livello della piramide dai file `g` (le parti dello stesso livello).
fn livello(k: usize, g: &[&Testa]) -> Result<crate::svs::Level, String> {
    use crate::svs::{Level, Source};
    let t = g[0];
    let (compression, photometric) = t.compressione()?;
    let across = t.width.div_ceil(t.tile_w) as usize;
    let rows = t.height.div_ceil(t.tile_h) as usize;
    // Misure rovinate (centomila pixel con tessere da uno) chiedevano decine di GB per gli elenchi delle
    // tessere e Cedro si chiudeva: 16 milioni di tessere bastano per un vetrino da un milione di pixel per lato.
    let n = across.checked_mul(rows).filter(|&n| n <= 1 << 24).ok_or_else(|| err("livello con troppe tessere"))?;
    let (mut offsets, mut counts) = (vec![0u64; n], vec![0u64; n]);
    let mut quale = if g.len() > 1 { vec![0u8; n] } else { Vec::new() };
    let mut file = Vec::new();
    let mut trovate = 0usize;
    for (q, parte) in g.iter().take(255).enumerate() {
        let fotogrammi = parte.fotogrammi_nel_file()?;
        file.push(parte.path.clone());
        let mut metti = |i: usize, (o, l): (u64, u64)| {
            if i < n && counts[i] == 0 {
                offsets[i] = o;
                counts[i] = l;
                if let Some(x) = quale.get_mut(i) {
                    *x = q as u8;
                }
                trovate += 1;
            }
        };
        if parte.posizioni.is_empty() {
            // In ordine, dalla prima tessera di questa parte.
            for (j, f) in fotogrammi.into_iter().enumerate() {
                metti(parte.inizio + j, f);
            }
        } else {
            // Tessere sparse: ognuna al suo posto; dove non ce n'è nessuna resta il vetro bianco.
            for (&(c, r), f) in parte.posizioni.iter().zip(fotogrammi) {
                if c == 0 || r == 0 {
                    continue;
                }
                let (col, row) = (((c - 1) / t.tile_w) as usize, ((r - 1) / t.tile_h) as usize);
                if col < across && row < rows {
                    metti(row * across + col, f);
                }
            }
        }
    }
    if trovate == 0 {
        return Err(err("il livello non ha tessere"));
    }
    if t.posizioni.is_empty() && trovate < n {
        return Err(err(format!("{trovate} tessere per un livello che ne vuole {n}")));
    }
    Ok(Level { ifd: k, width: t.width, height: t.height, tile_w: t.tile_w, tile_h: t.tile_h, compression, photometric, offsets, counts, tables: None, source: Source::Dicom(Arc::new(FileTessere { file, quale })) })
}

fn apri(path: &Path) -> Result<crate::svs::Slide, String> {
    use crate::svs::{Blob, Slide, Vendor};
    let serie = serie(path)?;
    let mut volumi: Vec<&Testa> = serie.iter().filter(|t| t.tipo == Tipo::Volume).collect();
    if volumi.is_empty() {
        return Err(err("la serie non ha livelli del vetrino (solo etichetta o foto)"));
    }
    volumi.sort_by_key(|t| (std::cmp::Reverse(t.width as u64 * t.height as u64), t.inizio));
    // Un livello può essere diviso in più file (concatenazione): stesse misure, tessere in parti.
    let mut gruppi: Vec<Vec<&Testa>> = Vec::new();
    for t in volumi {
        match gruppi.last_mut() {
            Some(g) if (g[0].width, g[0].height) == (t.width, t.height) => {
                if (g[0].tile_w, g[0].tile_h, &g[0].ts) == (t.tile_w, t.tile_h, &t.ts) {
                    g.push(t);
                }
            }
            _ => gruppi.push(vec![t]),
        }
    }
    let mut levels = Vec::new();
    for (k, g) in gruppi.iter().enumerate() {
        match livello(k, g) {
            Ok(l) => levels.push(l),
            Err(e) if k == 0 => return Err(e),
            Err(_) => {}
        }
    }
    let base = gruppi[0][0];
    // Etichetta, foto del vetrino e miniatura: si tengono se sono un JPEG di un fotogramma.
    let mut blobs = Vec::new();
    let (mut label, mut macro_image, mut thumbnail) = (None, None, None);
    for t in serie.iter().filter(|t| t.tipo != Tipo::Volume) {
        if t.ts != TS_JPEG || t.fotogrammi != 1 {
            continue;
        }
        let Ok(f) = t.fotogrammi_nel_file() else { continue };
        let posto = match t.tipo {
            Tipo::Etichetta => &mut label,
            Tipo::Panoramica => &mut macro_image,
            _ => &mut thumbnail,
        };
        if posto.is_none() {
            *posto = Some(blobs.len());
            blobs.push(Blob { path: t.path.clone(), offset: f[0].0, len: f[0].1 });
        }
    }
    Ok(Slide {
        levels,
        thumbnail,
        label,
        macro_image,
        mpp: base.mpp,
        magnification: base.ingrandimento,
        vendor: Vendor::Dicom,
        blobs,
        fill: [255; 3],
    })
}

/// Mette `v` come valore di `t` dove compare, anche dentro le sequenze.
fn sostituisci(list: &mut [Element], t: u32, v: &[u8]) -> bool {
    let mut fatto = false;
    for e in list.iter_mut() {
        if e.tag == t && !e.bytes().is_empty() {
            e.value = Value::Bytes(v.to_vec());
            fatto = true;
        }
        if let Value::Seq(items) = &mut e.value {
            for i in items.iter_mut() {
                fatto |= sostituisci(i, t, v);
            }
        }
    }
    fatto
}

/// La copia anonima del vetrino: `out` è il file del livello pieno, dentro una cartella nuova che
/// riceve tutti i livelli (e la miniatura). Etichetta e foto del vetrino (che di solito mostra
/// l'etichetta) non si copiano; nelle intestazioni nome, codici, date, medici e il codice del
/// vetrino diventano codici. I pixel si copiano come sono, a blocchi: niente ricompressione.
pub fn copia_anonima(path: &Path, out: &Path) -> Result<Vec<&'static str>, String> {
    let serie = serie(path)?;
    let cartella = out.parent().ok_or("cartella di uscita mancante")?;
    std::fs::create_dir_all(cartella).map_err(err)?;
    let key = super::anon::local_key();
    let mut tolti: Vec<&'static str> = Vec::new();
    let mut volumi: Vec<&Testa> = serie.iter().filter(|t| t.tipo == Tipo::Volume).collect();
    volumi.sort_by_key(|t| std::cmp::Reverse(t.width as u64 * t.height as u64));
    let stem = out.file_stem().and_then(|s| s.to_str()).unwrap_or("livello").to_string();
    let mut uscite: Vec<(&Testa, PathBuf)> = Vec::new();
    for (k, t) in volumi.iter().enumerate() {
        let p = if k == 0 { out.to_path_buf() } else { cartella.join(format!("{stem}-{}.dcm", k + 1)) };
        uscite.push((t, p));
    }
    for t in serie.iter().filter(|t| t.tipo == Tipo::Miniatura) {
        uscite.push((t, cartella.join(format!("{stem}-miniatura.dcm"))));
    }
    for t in &serie {
        match t.tipo {
            Tipo::Etichetta if !tolti.contains(&"etichetta") => tolti.push("etichetta"),
            Tipo::Panoramica if !tolti.contains(&"foto del vetrino") => tolti.push("foto del vetrino"),
            _ => {}
        }
    }
    let fatto = (|| -> Result<(), String> {
        for (t, p) in &uscite {
            let mut f = t.file.clone();
            let r = super::anon::anonymize(&mut f, &key, super::anon::Choices::default());
            for d in r.done {
                if !tolti.contains(&d) {
                    tolti.push(d);
                }
            }
            // Il codice del vetrino (spesso il numero dell'esame) diventa un codice che non ci risale.
            let mut cambiato = false;
            for t in [tag(0x0040, 0x0512), tag(0x0040, 0x0551)] {
                let vecchio = f.string(t).or_else(|| in_seq(&f.body, tag(0x0040, 0x0560), t).map(|e| text(e.bytes()))).unwrap_or_default();
                if !vecchio.is_empty() {
                    let nuovo = super::anon::code_for(&key, &vecchio);
                    cambiato |= sostituisci(&mut f.body, t, &super::text_bytes(&nuovo));
                }
            }
            if cambiato && !tolti.contains(&"codice del vetrino") {
                tolti.push("codice del vetrino");
            }
            let testa = f.write();
            let mut src = File::open(&t.path).map_err(err)?;
            src.seek(SeekFrom::Start(t.pixel_pos)).map_err(err)?;
            let mut dst = std::io::BufWriter::new(std::fs::File::create(p).map_err(err)?);
            std::io::Write::write_all(&mut dst, &testa).map_err(err)?;
            std::io::copy(&mut src, &mut dst).map_err(err)?;
            std::io::Write::flush(&mut dst).map_err(err)?;
        }
        Ok(())
    })();
    if let Err(e) = fatto {
        for (_, p) in &uscite {
            let _ = std::fs::remove_file(p);
        }
        return Err(e);
    }
    Ok(tolti)
}

// ---------------------------------------------------------------------------------------------
// Scrittura: qualunque vetrino diventa un DICOM WSI

/// Il vetrino DICOM scritto.
#[derive(Debug)]
pub struct Scritto {
    /// I file scritti: i livelli dal pieno, poi miniatura, etichetta e foto del vetrino.
    pub file: Vec<PathBuf>,
    pub livelli: Vec<(u32, u32)>,
    pub byte: u64,
    pub etichetta: bool,
    pub macro_: bool,
}

/// Un UID nuovo (2.25 + 128 bit, come vuole lo standard per gli UID senza radice registrata).
fn nuovo_uid(seme: &str) -> String {
    use sha2::{Digest, Sha256};
    static CONTATORE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let mut h = Sha256::new();
    h.update(seme.as_bytes());
    h.update(std::process::id().to_le_bytes());
    h.update(CONTATORE.fetch_add(1, std::sync::atomic::Ordering::Relaxed).to_le_bytes());
    h.update(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0).to_le_bytes());
    let d = h.finalize();
    let n = u128::from_be_bytes(d[..16].try_into().unwrap()) >> 1;
    format!("2.25.{n}")
}

fn el(t: u32, vr: &[u8; 2], v: Vec<u8>) -> Element {
    Element { tag: t, vr: *vr, value: Value::Bytes(v) }
}

fn testo(t: u32, vr: &[u8; 2], s: &str) -> Element {
    el(t, vr, if vr == b"UI" { super::ui_bytes(s) } else { super::text_bytes(s) })
}

fn seq(t: u32, voci: Vec<Vec<Element>>) -> Element {
    Element { tag: t, vr: *b"SQ", value: Value::Seq(voci) }
}

fn codice(valore: &str, schema: &str, significato: &str) -> Vec<Element> {
    vec![testo(tag(0x0008, 0x0100), b"SH", valore), testo(tag(0x0008, 0x0102), b"SH", schema), testo(tag(0x0008, 0x0104), b"LO", significato)]
}

fn us(t: u32, v: u16) -> Element {
    el(t, b"US", v.to_le_bytes().to_vec())
}

fn ul(t: u32, v: u32) -> Element {
    el(t, b"UL", v.to_le_bytes().to_vec())
}

fn fl(t: u32, v: f32) -> Element {
    el(t, b"FL", v.to_le_bytes().to_vec())
}

/// Un numero per un DS (al massimo 16 caratteri).
fn ds(v: f64) -> String {
    let mut s = format!("{v:.10}");
    while s.contains('.') && (s.ends_with('0') || s.ends_with('.')) {
        s.pop();
    }
    s.truncate(16);
    s
}

/// Data e ora di adesso per il DICOM (AAAAMMGG, HHMMSS), in UTC.
fn adesso() -> (String, String) {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let (y, m, d) = crate::firma::asn1::civil_from_days(secs.div_euclid(86_400));
    let s = secs.rem_euclid(86_400);
    (format!("{y:04}{m:02}{d:02}"), format!("{:02}{:02}{:02}", s / 3600, s / 60 % 60, s % 60))
}

/// Quello che è uguale in tutti i file del vetrino.
struct Comune {
    studio: String,
    serie: String,
    riferimento: String,
    dimensioni: String,
    contenitore: String,
    campione: String,
    mpp: Option<f32>,
    ingrandimento: Option<f32>,
    /// Misure del livello pieno, per la larghezza del vetrino in mm.
    pieno: (u32, u32),
    data: (String, String),
}

/// Il file DICOM di un'immagine del vetrino: `frammenti` sono i JPEG delle tessere, in ordine (TILED_FULL).
#[allow(clippy::too_many_arguments)]
fn scrivi_file(out: &Path, c: &Comune, tipo: Tipo, numero: u32, (w, h): (u32, u32), (tw, th): (u32, u32), n: usize, mut frammento: impl FnMut(usize) -> Result<Vec<u8>, String>, lunghezze: &[u64]) -> Result<u64, String> {
    let quarto = match tipo {
        Tipo::Volume => "VOLUME",
        Tipo::Etichetta => "LABEL",
        Tipo::Panoramica => "OVERVIEW",
        Tipo::Miniatura => "THUMBNAIL",
    };
    let ridotto = if (tipo == Tipo::Volume && numero > 1) || tipo == Tipo::Miniatura { "RESAMPLED" } else { "NONE" };
    let tipo_img = format!("DERIVED\\PRIMARY\\{quarto}\\{ridotto}");
    let sop = nuovo_uid(&format!("{}-{numero}", c.serie));
    // I micrometri per pixel di questo livello: quelli del pieno per quanto è più piccolo.
    let um = c.mpp.map(|m| m as f64 * c.pieno.0 as f64 / w as f64);
    let (larg_mm, alt_mm) = match c.mpp {
        Some(m) => (m as f64 * c.pieno.0 as f64 / 1000.0, m as f64 * c.pieno.1 as f64 / 1000.0),
        None => (0.0, 0.0),
    };
    let mut cammino = vec![
        seq(tag(0x0022, 0x0016), vec![codice("111744", "DCM", "Brightfield illumination")]),
        seq(tag(0x0048, 0x0108), vec![codice("414298005", "SCT", "Full Spectrum")]),
        testo(tag(0x0048, 0x0106), b"SH", "1"),
    ];
    if let Some(m) = c.ingrandimento {
        cammino.push(testo(tag(0x0048, 0x0113), b"DS", &ds(m as f64)));
    }
    cammino.sort_by_key(|e| e.tag);
    let mut misure = vec![testo(tag(0x0018, 0x0050), b"DS", "0.001")];
    if let Some(u) = um {
        let mm = ds(u / 1000.0);
        misure.push(testo(tag(0x0028, 0x0030), b"DS", &format!("{mm}\\{mm}")));
    }
    let condivisi = vec![
        seq(tag(0x0028, 0x9110), vec![misure]),
        seq(tag(0x0040, 0x0710), vec![vec![testo(tag(0x0008, 0x9007), b"CS", &tipo_img)]]),
        seq(tag(0x0048, 0x0207), vec![vec![testo(tag(0x0048, 0x0106), b"SH", "1")]]),
    ];
    let mut body = vec![
        testo(tag(0x0008, 0x0008), b"CS", &tipo_img),
        testo(tag(0x0008, 0x0016), b"UI", SOP_WSI),
        testo(tag(0x0008, 0x0018), b"UI", &sop),
        testo(tag(0x0008, 0x0020), b"DA", &c.data.0),
        testo(tag(0x0008, 0x0023), b"DA", &c.data.0),
        testo(tag(0x0008, 0x002A), b"DT", &format!("{}{}", c.data.0, c.data.1)),
        testo(tag(0x0008, 0x0030), b"TM", &c.data.1),
        testo(tag(0x0008, 0x0033), b"TM", &c.data.1),
        testo(tag(0x0008, 0x0050), b"SH", ""),
        testo(tag(0x0008, 0x0060), b"CS", "SM"),
        testo(tag(0x0008, 0x0070), b"LO", "Cedro"),
        testo(tag(0x0008, 0x0090), b"PN", ""),
        testo(tag(0x0008, 0x1090), b"LO", "Cedro 4 Labs"),
        testo(tag(0x0010, 0x0010), b"PN", ""),
        testo(tag(0x0010, 0x0020), b"LO", ""),
        testo(tag(0x0010, 0x0030), b"DA", ""),
        testo(tag(0x0010, 0x0040), b"CS", ""),
        testo(tag(0x0018, 0x1000), b"LO", "0"),
        testo(tag(0x0018, 0x1020), b"LO", env!("CARGO_PKG_VERSION")),
        testo(tag(0x0020, 0x000D), b"UI", &c.studio),
        testo(tag(0x0020, 0x000E), b"UI", &c.serie),
        testo(tag(0x0020, 0x0010), b"SH", ""),
        testo(tag(0x0020, 0x0011), b"IS", "1"),
        testo(tag(0x0020, 0x0013), b"IS", &numero.to_string()),
        testo(tag(0x0020, 0x0052), b"UI", &c.riferimento),
        testo(tag(0x0020, 0x1040), b"LO", "SLIDE_CORNER"),
        seq(tag(0x0020, 0x9221), vec![vec![testo(tag(0x0020, 0x9164), b"UI", &c.dimensioni)]]),
        testo(tag(0x0020, 0x9311), b"CS", "TILED_FULL"),
        us(tag(0x0028, 0x0002), 3),
        // RGB come le tessere della piramide (JPEG senza trasformazione, vedi `piramide::jpeg_rgb`),
        // con le componenti chiamate R, G, B (`piramide::componenti_rgb`) per i visori che guardano solo il JPEG.
        testo(tag(0x0028, 0x0004), b"CS", "RGB"),
        us(tag(0x0028, 0x0006), 0),
        testo(tag(0x0028, 0x0008), b"IS", &n.to_string()),
        us(tag(0x0028, 0x0010), th as u16),
        us(tag(0x0028, 0x0011), tw as u16),
        us(tag(0x0028, 0x0100), 8),
        us(tag(0x0028, 0x0101), 8),
        us(tag(0x0028, 0x0102), 7),
        us(tag(0x0028, 0x0103), 0),
        testo(tag(0x0028, 0x2110), b"CS", "01"),
        testo(tag(0x0028, 0x2114), b"CS", "ISO_10918_1"),
        testo(tag(0x0040, 0x0512), b"LO", &c.contenitore),
        seq(tag(0x0040, 0x0513), vec![]),
        seq(tag(0x0040, 0x0518), vec![codice("433466003", "SCT", "Microscope slide")]),
        seq(
            tag(0x0040, 0x0560),
            vec![vec![testo(tag(0x0040, 0x0551), b"LO", &c.contenitore), testo(tag(0x0040, 0x0554), b"UI", &c.campione), seq(tag(0x0040, 0x0562), vec![]), seq(tag(0x0040, 0x0610), vec![])]],
        ),
        fl(tag(0x0048, 0x0001), larg_mm as f32),
        fl(tag(0x0048, 0x0002), alt_mm as f32),
        fl(tag(0x0048, 0x0003), 0.001),
        ul(tag(0x0048, 0x0006), w),
        ul(tag(0x0048, 0x0007), h),
        seq(tag(0x0048, 0x0008), vec![vec![testo(tag(0x0040, 0x072A), b"DS", "0"), testo(tag(0x0040, 0x073A), b"DS", "0")]]),
        testo(tag(0x0048, 0x0010), b"CS", if tipo == Tipo::Etichetta { "YES" } else { "NO" }),
        testo(tag(0x0048, 0x0011), b"CS", "AUTO"),
        testo(tag(0x0048, 0x0012), b"CS", "NO"),
        testo(tag(0x0048, 0x0102), b"DS", "0\\-1\\0\\-1\\0\\0"),
        seq(tag(0x0048, 0x0105), vec![cammino]),
        ul(tag(0x0048, 0x0302), 1),
        ul(tag(0x0048, 0x0303), 1),
        seq(tag(0x5200, 0x9229), vec![condivisi]),
    ];
    // La tabella estesa degli offset: dove comincia ogni tessera (dal primo frammento) e quanto è lunga.
    let pari = |l: u64| l + l % 2;
    let mut off = Vec::with_capacity(n * 8);
    let mut acc = 0u64;
    for &l in lunghezze {
        off.extend_from_slice(&acc.to_le_bytes());
        acc += 8 + pari(l);
    }
    body.push(el(tag(0x7FE0, 0x0001), b"OV", off));
    body.push(el(tag(0x7FE0, 0x0002), b"OV", lunghezze.iter().flat_map(|l| pari(*l).to_le_bytes()).collect()));
    body.sort_by_key(|e| e.tag);
    let f = DicomFile { meta: vec![testo(tag(0x0002, 0x0002), b"UI", SOP_WSI)], body, syntax: Syntax::ExplicitLE, ts: TS_JPEG.to_string() };
    let file = std::fs::File::create(out).map_err(|e| format!("non posso scrivere {}: {e}", out.display()))?;
    let mut w = std::io::BufWriter::with_capacity(4 << 20, file);
    use std::io::Write;
    let io = |e: std::io::Error| format!("file non scritto: {e}");
    w.write_all(&f.write()).map_err(io)?;
    // I pixel: OB di lunghezza indefinita, la tabella degli offset vuota (c'è quella estesa), un frammento per tessera.
    w.write_all(&[0xE0, 0x7F, 0x10, 0x00, b'O', b'B', 0, 0, 0xFF, 0xFF, 0xFF, 0xFF]).map_err(io)?;
    w.write_all(&[0xFE, 0xFF, 0x00, 0xE0, 0, 0, 0, 0]).map_err(io)?;
    for (i, &l) in lunghezze.iter().enumerate() {
        let mut b = frammento(i)?;
        if b.len() as u64 != l {
            return Err("tessera cambiata durante la scrittura".into());
        }
        if b.len() % 2 == 1 {
            b.push(0);
        }
        w.write_all(&[0xFE, 0xFF, 0x00, 0xE0]).map_err(io)?;
        w.write_all(&(b.len() as u32).to_le_bytes()).map_err(io)?;
        w.write_all(&b).map_err(io)?;
    }
    w.write_all(&[0xFE, 0xFF, 0xDD, 0xE0, 0, 0, 0, 0]).map_err(io)?;
    w.flush().map_err(io)?;
    Ok(std::fs::metadata(out).map(|m| m.len()).unwrap_or(0))
}

/// Un'immagine piccola (etichetta, foto del vetrino, miniatura) come file di un fotogramma JPEG.
fn scrivi_immagine(out: &Path, c: &Comune, tipo: Tipo, numero: u32, img: &image::RgbImage, qualita: u8) -> Result<u64, String> {
    // Righe e colonne sono a 16 bit: un'immagine più grande si rimpicciolisce.
    let img = if img.width().max(img.height()) > 65_535 {
        crate::imgfmt::miniatura(&image::DynamicImage::ImageRgb8(img.clone()), 16_384, 16_384).to_rgb8()
    } else {
        img.clone()
    };
    let mut jpg = crate::piramide::jpeg_rgb(img.as_raw(), img.width() as u16, img.height() as u16, qualita)?;
    crate::piramide::componenti_rgb(&mut jpg)?;
    let l = jpg.len() as u64;
    let mut jpg = Some(jpg);
    scrivi_file(out, c, tipo, numero, (img.width(), img.height()), (img.width(), img.height()), 1, |_| jpg.take().ok_or_else(|| "immagine già scritta".to_string()), &[l])
}

/// Scrive il vetrino `path` (letto in `s`) come DICOM WSI: `out` è il file del livello pieno, gli
/// altri livelli e le immagini in più vanno accanto (stessa cartella, stesso nome con un numero).
/// La piramide si costruisce come per gli SVS (tessere JPEG 256 × 256 in RGB 4:4:4) in un file di
/// passaggio, poi le tessere si copiano così come sono nei fotogrammi DICOM: nessuna ricompressione in più.
pub fn scrivi(s: &crate::svs::Slide, path: &Path, out: &Path, scelte: crate::piramide::Scelte, avanzamento: &dyn Fn(f32)) -> Result<Scritto, String> {
    let cartella = out.parent().ok_or("cartella di uscita mancante")?;
    std::fs::create_dir_all(cartella).map_err(|e| e.to_string())?;
    let tmp = cartella.join(format!(".cedro-dicom-{}-{}.svs", std::process::id(), nuovo_uid("tmp").len()));
    let stem = out.file_stem().and_then(|s| s.to_str()).unwrap_or("vetrino").to_string();
    let mut scritti: Vec<PathBuf> = Vec::new();
    let fatto = (|| -> Result<Scritto, String> {
        crate::piramide::scrivi(s, path, &tmp, crate::piramide::Stile::Svs, crate::piramide::Scelte { etichetta: false, macro_: false, ..scelte }, &|p| avanzamento(p * 0.85))?;
        let t = crate::svs::Slide::open(&tmp)?;
        let pieno = (t.full().width, t.full().height);
        let serie = nuovo_uid("serie");
        let c = Comune {
            studio: nuovo_uid("studio"),
            riferimento: nuovo_uid("riferimento"),
            dimensioni: nuovo_uid("dimensioni"),
            campione: nuovo_uid("campione"),
            contenitore: stem.chars().take(64).collect(),
            serie,
            mpp: s.mpp,
            ingrandimento: s.magnification,
            pieno,
            data: adesso(),
        };
        let mut sorgente = File::open(&tmp).map_err(err)?;
        let totale: u64 = t.levels.iter().map(|l| l.offsets.len() as u64).sum::<u64>().max(1);
        let mut fatte = 0u64;
        let mut byte = 0u64;
        for (k, l) in t.levels.iter().enumerate() {
            if l.compression != crate::svs::JPEG || l.tables.is_some() {
                return Err("la piramide di passaggio non è a tessere JPEG".into());
            }
            let p = if k == 0 { out.to_path_buf() } else { cartella.join(format!("{stem}-{}.dcm", k + 1)) };
            scritti.push(p.clone());
            let n = l.offsets.len();
            byte += scrivi_file(
                &p,
                &c,
                Tipo::Volume,
                k as u32 + 1,
                (l.width, l.height),
                (l.tile_w, l.tile_h),
                n,
                |i| {
                    let mut b = vec![0u8; l.counts[i] as usize];
                    sorgente.seek(SeekFrom::Start(l.offsets[i])).map_err(err)?;
                    sorgente.read_exact(&mut b).map_err(err)?;
                    crate::piramide::componenti_rgb(&mut b)?;
                    fatte += 1;
                    if fatte % 256 == 0 {
                        avanzamento(0.85 + 0.12 * fatte as f32 / totale as f32);
                    }
                    Ok(b)
                },
                &l.counts,
            )?;
        }
        let q = scelte.qualita.clamp(40, 95);
        let mut numero = t.levels.len() as u32;
        if let Some(mini) = t.thumbnail.and_then(|i| t.read_extra(&tmp, i).ok()) {
            numero += 1;
            let p = cartella.join(format!("{stem}-miniatura.dcm"));
            scritti.push(p.clone());
            byte += scrivi_immagine(&p, &c, Tipo::Miniatura, numero, &mini, q)?;
        }
        let extra = |want: bool, i: Option<usize>| i.filter(|_| want).and_then(|i| s.read_extra(path, i).ok());
        let etichetta = extra(scelte.etichetta, s.label);
        if let Some(img) = &etichetta {
            numero += 1;
            let p = cartella.join(format!("{stem}-etichetta.dcm"));
            scritti.push(p.clone());
            byte += scrivi_immagine(&p, &c, Tipo::Etichetta, numero, img, q)?;
        }
        let macro_ = extra(scelte.macro_, s.macro_image);
        if let Some(img) = &macro_ {
            numero += 1;
            let p = cartella.join(format!("{stem}-foto.dcm"));
            scritti.push(p.clone());
            byte += scrivi_immagine(&p, &c, Tipo::Panoramica, numero, img, q)?;
        }
        Ok(Scritto { file: scritti.clone(), livelli: t.levels.iter().map(|l| (l.width, l.height)).collect(), byte, etichetta: etichetta.is_some(), macro_: macro_.is_some() })
    })();
    let _ = std::fs::remove_file(&tmp);
    if fatto.is_err() {
        for p in &scritti {
            let _ = std::fs::remove_file(p);
        }
    }
    avanzamento(1.0);
    fatto
}

#[cfg(test)]
mod prove {
    use super::*;
    use crate::svs::Slide;

    fn cartella(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("cedro-wsi-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn cmu() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/svs/cmu1-pezzo.svs")
    }

    fn uguali(a: &image::RgbImage, b: &image::RgbImage) {
        assert_eq!(a.dimensions(), b.dimensions());
        assert!(a.as_raw() == b.as_raw(), "pixel diversi");
    }

    /// Il vetrino scritto in DICOM WSI si rilegge come vetrino, con gli stessi pixel della piramide SVS
    /// (le tessere JPEG sono le stesse, copiate senza ricomprimere).
    #[test]
    fn un_vetrino_scritto_in_dicom_si_rilegge_uguale() {
        let d = cartella("scrivi");
        let src = cmu();
        let s = Slide::open(&src).unwrap();
        let scelte = crate::piramide::Scelte { qualita: 90, etichetta: true, macro_: true };
        let svs = d.join("rif.svs");
        crate::piramide::scrivi(&s, &src, &svs, crate::piramide::Stile::Svs, scelte, &|_| {}).unwrap();
        let rif = Slide::open(&svs).unwrap();
        let out = d.join("vetrino").join("vetrino.dcm");
        let f = scrivi(&s, &src, &out, scelte, &|_| {}).unwrap();
        assert_eq!(f.livelli, rif.levels.iter().map(|l| (l.width, l.height)).collect::<Vec<_>>());
        assert_eq!(f.etichetta, s.label.is_some());
        assert!(is_wsi(&out) && crate::svs::is_slide(&out));
        let t = Slide::open(&out).unwrap();
        assert_eq!(t.vendor, crate::svs::Vendor::Dicom);
        assert_eq!(t.levels.len(), rif.levels.len());
        assert_eq!(t.mpp.map(|m| (m * 1000.0).round()), s.mpp.map(|m| (m * 1000.0).round()));
        assert_eq!(t.magnification, s.magnification);
        assert_eq!(t.label.is_some(), s.label.is_some());
        assert_eq!(t.macro_image.is_some(), s.macro_image.is_some());
        assert!(t.thumbnail.is_some());
        for k in 0..t.levels.len() {
            uguali(&t.read_level(&out, k).unwrap(), &rif.read_level(&svs, k).unwrap());
        }
        // Una zona a cavallo delle tessere.
        uguali(&t.read_region(&out, 0, 130, 200, 300, 250).unwrap(), &rif.read_region(&svs, 0, 130, 200, 300, 250).unwrap());
        if let Some(i) = t.label {
            let e = t.read_extra(&out, i).unwrap();
            assert_eq!(e.dimensions(), s.read_extra(&src, s.label.unwrap()).unwrap().dimensions());
        }
        // L'intestazione ha quello che i visori cercano.
        let h = testa(&out).unwrap();
        assert_eq!(h.tipo, Tipo::Volume);
        assert_eq!((h.tile_w, h.tile_h), (256, 256));
        assert!(h.posizioni.is_empty() && h.eot.is_some());
        assert_eq!(h.file.string(tag(0x0008, 0x0060)).as_deref(), Some("SM"));
        assert_eq!(h.file.string(tag(0x0020, 0x9311)).as_deref(), Some("TILED_FULL"));
        // Senza la tabella estesa le tessere si ritrovano saltando da un frammento all'altro.
        let mut senza = h.clone();
        senza.eot = None;
        assert_eq!(senza.fotogrammi_nel_file().unwrap(), h.fotogrammi_nel_file().unwrap());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// In coda una cartella di file DICOM WSI diventa un vetrino solo; la copia anonima lascia i pixel
    /// come sono, toglie etichetta e foto e cambia il codice del vetrino.
    #[test]
    fn una_cartella_e_un_vetrino_e_la_copia_anonima_tiene_i_pixel() {
        let d = cartella("anon");
        let src = cmu();
        let s = Slide::open(&src).unwrap();
        let out = d.join("caso").join("caso.dcm");
        let f = scrivi(&s, &src, &out, crate::piramide::Scelte { qualita: 85, etichetta: true, macro_: true }, &|_| {}).unwrap();
        let mut tutti = f.file.clone();
        tutti.reverse();
        tutti.push(src.clone());
        assert_eq!(raggruppa(tutti), vec![out.clone(), src.clone()]);
        assert_eq!(crate::svs_lab::estensione(&out), "dcm");
        let a = d.join("anonimo").join("anonimo.dcm");
        let tolti = crate::svs_lab::copia_anonima(&out, &a).unwrap();
        assert!(tolti.contains(&"etichetta") && tolti.contains(&"codice del vetrino"), "{tolti:?}");
        let t = Slide::open(&out).unwrap();
        let x = Slide::open(&a).unwrap();
        assert!(x.label.is_none() && x.macro_image.is_none());
        assert_eq!(x.levels.len(), t.levels.len());
        let k = t.levels.len() - 1;
        uguali(&x.read_level(&a, k).unwrap(), &t.read_level(&out, k).unwrap());
        let h = testa(&a).unwrap();
        assert_ne!(h.contenitore, "caso");
        assert!(!h.contenitore.is_empty());
        // Il consulto impacchetta la cartella intera.
        let zip = d.join("consulto.zip");
        let (n, _) = crate::svs_lab::consulto(&out, &zip, "caso-prova", &|_| {}).unwrap();
        assert_eq!(n, 3);
        assert!(std::fs::metadata(&zip).unwrap().len() > 10_000);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Un DICOM qualunque (una TC) non è un vetrino.
    #[test]
    fn una_tc_non_e_un_vetrino() {
        let d = cartella("tc");
        let p = d.join("tc.dcm");
        std::fs::write(&p, super::super::prove::ct(4, 4, &[0; 16], Syntax::ExplicitLE)).unwrap();
        assert!(!is_wsi(&p));
        assert!(!crate::svs::is_slide(&p));
        assert_eq!(raggruppa(vec![p.clone()]), vec![p]);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// I vetrini DICOM veri: `CEDRO_WSI=cartella1:cartella2` (un file per cartella basta).
    #[test]
    fn vetrini_dicom_veri_a_mano() {
        for p in std::env::var("CEDRO_WSI").unwrap_or_default().split(':').filter(|p| !p.is_empty()) {
            let p = Path::new(p);
            let primo = std::fs::read_dir(p).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|f| is_wsi(f)).min().unwrap();
            let pr = principale(&primo).unwrap();
            let t = std::time::Instant::now();
            let s = Slide::open(&pr).unwrap();
            println!("{}: {} in {:?}", p.display(), s.summary(false), t.elapsed());
            for l in &s.levels {
                let vuote = l.counts.iter().filter(|c| **c == 0).count();
                println!("  {} × {} tessere {} × {} (vuote {vuote}/{})", l.width, l.height, l.tile_w, l.tile_h, l.counts.len());
            }
            let ultimo = s.levels.len() - 1;
            let img = s.read_level(&pr, ultimo).unwrap();
            let nome = p.file_name().unwrap().to_string_lossy().into_owned();
            img.save(std::env::temp_dir().join(format!("{nome}-ultimo.png"))).unwrap();
            let l0 = s.full();
            let (w, h) = (1024.min(l0.width), 1024.min(l0.height));
            let z = s.read_region(&pr, 0, (l0.width - w) / 2, (l0.height - h) / 2, w, h).unwrap();
            z.save(std::env::temp_dir().join(format!("{nome}-zona.png"))).unwrap();
            for (cosa, i) in [("etichetta", s.label), ("macro", s.macro_image), ("miniatura", s.thumbnail)] {
                if let Some(i) = i {
                    s.read_extra(&pr, i).unwrap().save(std::env::temp_dir().join(format!("{nome}-{cosa}.png"))).unwrap();
                }
            }
        }
    }
}
