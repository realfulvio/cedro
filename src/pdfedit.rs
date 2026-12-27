//! Le pagine e il peso dei PDF. Ruotare e togliere pagine passa da `pdfpages::build` (si copiano solo le
//! pagine che restano); qui si girano, si timbrano con numeri e filigrana e si comprimono.
//! I timbri sono un piccolo strato di testo in Helvetica, che ogni lettore ha già: niente font da incorporare,
//! e gli accenti italiani ci sono (WinAnsi). La compressione riduce le immagini grandi, ricomprime i flussi,
//! toglie i doppioni e quello che non serve, e scrive il file con gli oggetti impacchettati.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Write;

use flate2::write::ZlibEncoder;
use flate2::Compression;
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, StringFormat};
use rayon::prelude::*;
use sha2::{Digest, Sha256};

use crate::engine::PageSel;

/// I numeri di pagina.
#[derive(Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "android-worker", derive(serde::Serialize, serde::Deserialize))]
pub struct Numbers {
    /// Dove, da 0 a 8: in alto a sinistra, in alto al centro… in basso a destra.
    pub pos: u8,
    /// 0 «1», 1 «Pagina 1 di 8», 2 «1 / 8».
    pub format: u8,
    /// Il numero della prima pagina.
    pub start: u32,
    /// Il corpo del carattere, in punti.
    pub size: u32,
}

impl Default for Numbers {
    fn default() -> Self {
        Numbers { pos: 7, format: 1, start: 1, size: 11 }
    }
}

/// Un testo grande e chiaro sopra le pagine («BOZZA», «COPIA»).
#[derive(Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "android-worker", derive(serde::Serialize, serde::Deserialize))]
pub struct Watermark {
    pub text: String,
    /// Opacità in percento.
    pub opacity: u32,
    /// In diagonale (dal basso a sinistra all'alto a destra) oppure orizzontale.
    pub diagonal: bool,
    /// Le pagine che la ricevono, per esempio `1-3,5`; vuoto = tutte.
    pub pages: String,
}

impl Default for Watermark {
    fn default() -> Self {
        Watermark { text: "BOZZA".into(), opacity: 22, diagonal: true, pages: String::new() }
    }
}

/// Cosa aggiungere alle pagine.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
#[cfg_attr(feature = "android-worker", derive(serde::Serialize, serde::Deserialize))]
pub struct Stamp {
    pub numbers: Option<Numbers>,
    pub watermark: Option<Watermark>,
}

impl Stamp {
    pub fn is_empty(&self) -> bool {
        self.numbers.is_none() && self.watermark.as_ref().is_none_or(|w| w.text.trim().is_empty())
    }
}

/// Il testo del numero della pagina `n` (da 1) su `total`, nel formato scelto.
pub fn number_text(format: u8, n: u32, total: u32) -> String {
    match format {
        0 => n.to_string(),
        2 => format!("{n} / {total}"),
        _ => crate::i18n::tr("Pagina %n di %t").replace("%n", &n.to_string()).replace("%t", &total.to_string()),
    }
}

/// Gira le pagine (`rotations[i]` in gradi, multipli di 90, per la pagina i del PDF) e le timbra.
/// `bytes` è un PDF appena costruito da `pdfpages::build`.
pub fn finish(bytes: &[u8], rotations: &[i32], stamp: &Stamp) -> Result<Vec<u8>, String> {
    if rotations.iter().all(|r| r.rem_euclid(360) == 0) && stamp.is_empty() {
        return Ok(bytes.to_vec());
    }
    let mut doc = Document::load_mem(bytes).map_err(|e| format!("PDF non letto: {e}"))?;
    let pages: Vec<ObjectId> = doc.get_pages().into_values().collect();
    for (i, &id) in pages.iter().enumerate() {
        let turn = rotations.get(i).copied().unwrap_or(0);
        if turn.rem_euclid(360) == 0 {
            continue;
        }
        let page = doc.get_dictionary_mut(id).map_err(|e| e.to_string())?;
        let old = page.get(b"Rotate").ok().and_then(|o| o.as_i64().ok()).unwrap_or(0) as i32;
        page.set("Rotate", ((old + turn).rem_euclid(360) / 90 * 90) as i64);
    }
    if !stamp.is_empty() {
        stamp_pages(&mut doc, &pages, stamp)?;
    }
    let mut out = Vec::new();
    doc.save_to(&mut out).map_err(|e| e.to_string())?;
    Ok(out)
}

/// La cornice di una pagina come la si vede: (x0, y0, larghezza, altezza) e rotazione in gradi.
pub(crate) fn page_frame(doc: &Document, id: ObjectId) -> ((f32, f32, f32, f32), i32) {
    let Ok(page) = doc.get_dictionary(id) else { return ((0.0, 0.0, 595.0, 842.0), 0) };
    let lookup = |key: &[u8]| -> Option<Object> {
        if let Ok(v) = page.get(key) {
            return Some(v.clone());
        }
        let mut node = page.get(b"Parent").ok().and_then(|p| p.as_reference().ok());
        for _ in 0..32 {
            let d = doc.get_dictionary(node?).ok()?;
            if let Ok(v) = d.get(key) {
                return Some(v.clone());
            }
            node = d.get(b"Parent").ok().and_then(|p| p.as_reference().ok());
        }
        None
    };
    let rect = |o: Object| -> Option<(f32, f32, f32, f32)> {
        let o = match o {
            Object::Reference(r) => doc.get_object(r).ok()?.clone(),
            o => o,
        };
        let a = o.as_array().ok()?;
        let n: Vec<f32> = a.iter().filter_map(|v| v.as_float().ok().or_else(|| v.as_i64().ok().map(|i| i as f32))).collect();
        (n.len() == 4).then(|| {
            let (x0, x1) = (n[0].min(n[2]), n[0].max(n[2]));
            let (y0, y1) = (n[1].min(n[3]), n[1].max(n[3]));
            (x0, y0, x1 - x0, y1 - y0)
        })
    };
    let r = lookup(b"CropBox").and_then(rect).or_else(|| lookup(b"MediaBox").and_then(rect)).filter(|r| r.2 > 1.0 && r.3 > 1.0).unwrap_or((0.0, 0.0, 595.0, 842.0));
    let rot = lookup(b"Rotate").and_then(|o| o.as_i64().ok()).unwrap_or(0) as i32;
    (r, rot.rem_euclid(360) / 90 * 90)
}

/// La matrice che porta lo spazio della pagina come la si vede (origine in basso a sinistra) in quello del PDF.
pub(crate) fn display_matrix(r: (f32, f32, f32, f32), rot: i32) -> ([f32; 6], f32, f32) {
    let (x0, y0, w, h) = r;
    match rot {
        90 => ([0.0, 1.0, -1.0, 0.0, x0 + w, y0], h, w),
        180 => ([-1.0, 0.0, 0.0, -1.0, x0 + w, y0 + h], w, h),
        270 => ([0.0, -1.0, 1.0, 0.0, x0, y0 + h], h, w),
        _ => ([1.0, 0.0, 0.0, 1.0, x0, y0], w, h),
    }
}

/// Larghezze di Helvetica (millesimi del corpo) per i caratteri da 32 a 126; gli accentati come la lettera base.
const HELVETICA: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, // spazio … /
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, // 0-9
    278, 278, 584, 584, 584, 556, 1015, // : … @
    667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, // A-Z
    278, 278, 278, 469, 556, 333, // [ … `
    556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, // a-z
    334, 260, 334, 584,
];

/// Quanto è largo il testo in Helvetica, in millesimi del corpo (la neretta è un poco più larga).
pub fn text_width(text: &str, bold: bool) -> f32 {
    let base = |c: char| -> char {
        match c {
            'à' | 'á' | 'â' | 'ä' => 'a',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ò' | 'ó' | 'ô' | 'ö' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'À' | 'Á' | 'Â' | 'Ä' => 'A',
            'È' | 'É' | 'Ê' | 'Ë' => 'E',
            'Ì' | 'Í' | 'Î' | 'Ï' => 'I',
            'Ò' | 'Ó' | 'Ô' | 'Ö' => 'O',
            'Ù' | 'Ú' | 'Û' | 'Ü' => 'U',
            c => c,
        }
    };
    let w: f32 = text
        .chars()
        .map(|c| {
            let c = base(c) as u32;
            if (32..=126).contains(&c) {
                HELVETICA[(c - 32) as usize] as f32
            } else {
                556.0
            }
        })
        .sum();
    if bold {
        w * 1.07
    } else {
        w
    }
}

pub(crate) fn pdf_string(text: &str) -> String {
    let mut s = String::from("(");
    for b in crate::pdf::win_ansi(text) {
        match b {
            b'\\' | b'(' | b')' => {
                s.push('\\');
                s.push(b as char);
            }
            32..=126 => s.push(b as char),
            _ => s.push_str(&format!("\\{b:03o}")),
        }
    }
    s.push(')');
    s
}

pub(crate) fn num(v: f32) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" {
        "0".into()
    } else {
        s.to_string()
    }
}

/// Mette i numeri e la filigrana sulle pagine, sopra il contenuto (che resta chiuso tra q e Q).
fn stamp_pages(doc: &mut Document, pages: &[ObjectId], stamp: &Stamp) -> Result<(), String> {
    let total = pages.len() as u32;
    let regular = doc.add_object(lopdf::dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica", "Encoding" => "WinAnsiEncoding" });
    let bold = doc.add_object(lopdf::dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica-Bold", "Encoding" => "WinAnsiEncoding" });
    let wm = stamp.watermark.as_ref().filter(|w| !w.text.trim().is_empty());
    let alpha = wm.map(|w| w.opacity.clamp(1, 100) as f32 / 100.0).unwrap_or(1.0);
    let gs = doc.add_object(lopdf::dictionary! { "Type" => "ExtGState", "ca" => alpha, "CA" => alpha });
    let wm_pages = match wm {
        Some(w) => PageSel::parse(&w.pages)?,
        None => None,
    };
    let open = doc.add_object(Stream::new(Dictionary::new(), b"q\n".to_vec()));
    for (i, &id) in pages.iter().enumerate() {
        let (frame, rot) = page_frame(doc, id);
        let (m, w, h) = display_matrix(frame, rot);
        let mut ops = format!("Q\nq {} {} {} {} {} {} cm\n", num(m[0]), num(m[1]), num(m[2]), num(m[3]), num(m[4]), num(m[5]));
        if let Some(wm) = wm.filter(|_| wm_pages.as_ref().is_none_or(|s| s.contains(i))) {
            let text = wm.text.trim();
            let units = text_width(text, true) / 1000.0;
            let (angle, room) = if wm.diagonal {
                ((h).atan2(w), (w * w + h * h).sqrt() * 0.62)
            } else {
                (0.0, w * 0.78)
            };
            let size = (room / units.max(0.1)).clamp(8.0, 220.0);
            let (s, c) = angle.sin_cos();
            ops.push_str(&format!(
                "q /CedroGS gs 0.70 0.15 0.12 rg {} {} {} {} {} {} cm BT /CedroW {} Tf {} {} Td {} Tj ET Q\n",
                num(c), num(s), num(-s), num(c), num(w / 2.0), num(h / 2.0),
                num(size), num(-units * size / 2.0), num(-size * 0.35), pdf_string(text)
            ));
        }
        if let Some(n) = &stamp.numbers {
            let text = number_text(n.format, n.start.saturating_add(i as u32), total.saturating_add(n.start).saturating_sub(1));
            let size = n.size.clamp(6, 48) as f32;
            let tw = text_width(&text, false) / 1000.0 * size;
            let margin = (w.min(h) * 0.05).clamp(18.0, 36.0);
            let x = match n.pos % 3 {
                0 => margin,
                1 => (w - tw) / 2.0,
                _ => w - margin - tw,
            };
            let y = match n.pos.min(8) / 3 {
                0 => h - margin - size * 0.72,
                1 => (h - size * 0.72) / 2.0,
                _ => margin,
            };
            ops.push_str(&format!("q 0.2 0.2 0.2 rg BT /CedroN {} Tf {} {} Td {} Tj ET Q\n", num(size), num(x), num(y), pdf_string(&text)));
        }
        ops.push_str("Q\n");
        let mine = doc.add_object(Stream::new(Dictionary::new(), ops.into_bytes()));
        // Il contenuto di prima resta tra «q» e il primo «Q» del nostro strato.
        let mut parts = vec![Object::Reference(open)];
        let old = doc.get_dictionary(id).map_err(|e| e.to_string())?.get(b"Contents").ok().cloned();
        match old {
            Some(Object::Reference(r)) => match doc.get_object(r) {
                Ok(Object::Array(a)) => parts.extend(a.iter().cloned()),
                _ => parts.push(Object::Reference(r)),
            },
            Some(Object::Array(a)) => parts.extend(a),
            _ => {}
        }
        parts.push(Object::Reference(mine));
        add_resources(doc, id, regular, bold, gs)?;
        doc.get_dictionary_mut(id).map_err(|e| e.to_string())?.set("Contents", parts);
    }
    Ok(())
}

/// Aggiunge alle risorse della pagina i due caratteri e lo stato grafico (anche quando sono condivise o ereditate).
fn add_resources(doc: &mut Document, page: ObjectId, regular: ObjectId, bold: ObjectId, gs: ObjectId) -> Result<(), String> {
    let (frame_res, _) = (doc.get_dictionary(page).ok().and_then(|p| p.get(b"Resources").ok().cloned()), ());
    // Una copia propria delle risorse per la pagina: quelle condivise o ereditate non si toccano.
    let mut res = match frame_res {
        Some(Object::Reference(r)) => doc.get_dictionary(r).cloned().unwrap_or_default(),
        Some(Object::Dictionary(d)) => d,
        _ => {
            let mut node = doc.get_dictionary(page).ok().and_then(|p| p.get(b"Parent").ok()).and_then(|p| p.as_reference().ok());
            let mut found = Dictionary::new();
            for _ in 0..32 {
                let Some(n) = node else { break };
                let Ok(d) = doc.get_dictionary(n) else { break };
                if let Ok(r) = d.get(b"Resources") {
                    found = match r {
                        Object::Reference(r) => doc.get_dictionary(*r).cloned().unwrap_or_default(),
                        Object::Dictionary(d) => d.clone(),
                        _ => Dictionary::new(),
                    };
                    break;
                }
                node = d.get(b"Parent").ok().and_then(|p| p.as_reference().ok());
            }
            found
        }
    };
    let sub = |doc: &Document, res: &Dictionary, key: &[u8]| -> Dictionary {
        match res.get(key) {
            Ok(Object::Reference(r)) => doc.get_dictionary(*r).cloned().unwrap_or_default(),
            Ok(Object::Dictionary(d)) => d.clone(),
            _ => Dictionary::new(),
        }
    };
    let mut fonts = sub(doc, &res, b"Font");
    fonts.set("CedroN", regular);
    fonts.set("CedroW", bold);
    let mut states = sub(doc, &res, b"ExtGState");
    states.set("CedroGS", gs);
    res.set("Font", fonts);
    res.set("ExtGState", states);
    doc.get_dictionary_mut(page).map_err(|e| e.to_string())?.set("Resources", res);
    Ok(())
}

/// Quanto comprimere.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "android-worker", derive(serde::Serialize, serde::Deserialize))]
pub struct Squeeze {
    /// 0 Leggera (solo flussi e pulizia), 1 Equilibrata (immagini a 150 dpi), 2 Forte (100 dpi).
    pub level: u8,
    /// Toglie autore, programma, date e i metadati XMP.
    pub strip_meta: bool,
    /// Le pagine scansionate quasi solo bianche e nere diventano a un bit: nitide e leggere.
    pub bw_scans: bool,
}

impl Default for Squeeze {
    fn default() -> Self {
        Squeeze { level: 1, strip_meta: true, bw_scans: true }
    }
}

/// Il lato lungo dell'A3, in punti.
const A3_SIDE: f32 = 1191.0;

/// Il PDF compresso; il chiamante tiene l'originale se non viene più piccolo.
pub fn compress(mut doc: Document, s: &Squeeze) -> Result<Vec<u8>, String> {
    doc.trailer.remove(b"Encrypt");
    // Le risoluzioni si misurano sulla pagina più grande: un'immagine non serve più fitta di così. Le pagine
    // oltre l'A3 contano come un A3: le foto messe in PDF a 72 dpi fanno pagine di un metro, e lì non si
    // ridurrebbe niente.
    let side = doc
        .get_pages()
        .values()
        .map(|&id| {
            let (r, _) = page_frame(&doc, id);
            r.2.max(r.3)
        })
        .fold(0.0f32, f32::max)
        .clamp(200.0, A3_SIDE);
    let masks: HashSet<ObjectId> = doc
        .objects
        .values()
        .filter_map(|o| match o {
            Object::Stream(st) => st.dict.get(b"SMask").ok().and_then(|m| m.as_reference().ok()),
            _ => None,
        })
        .collect();
    // Immagini e flussi non dipendono l'uno dall'altro: si rifanno su più processori, a blocchi, perché le immagini
    // aperte insieme non riempiano la memoria.
    let e_immagine = |st: &Stream| st.dict.get(b"Subtype").and_then(|t| t.as_name()).ok() == Some(b"Image".as_slice());
    let da_rifare: Vec<(ObjectId, u64)> = doc
        .objects
        .iter()
        .filter_map(|(&id, o)| {
            let Object::Stream(st) = o else { return None };
            let ty = st.dict.get(b"Type").and_then(|t| t.as_name()).unwrap_or(b"");
            if ty == b"XRef" || ty == b"ObjStm" || (ty == b"Metadata" && !e_immagine(st)) {
                return None;
            }
            let lato = |k: &[u8]| st.dict.get(k).ok().and_then(|o| o.as_i64().ok()).unwrap_or(0).clamp(0, 100_000) as u64;
            Some((id, if e_immagine(st) { lato(b"Width") * lato(b"Height") } else { 0 } + st.content.len() as u64))
        })
        .collect();
    let tetto = punti_insieme();
    let (mut fatti, tutti) = (0, da_rifare.len().max(1));
    while fatti < da_rifare.len() {
        let mut punti = 0;
        let quanti = da_rifare[fatti..].iter().take_while(|(_, p)| { punti += p; punti <= tetto }).count().clamp(1, 512);
        let blocco = &da_rifare[fatti..(fatti + quanti).min(da_rifare.len())];
        let nuovi: Vec<(ObjectId, Stream)> = blocco
            .par_iter()
            .filter_map(|&(id, _)| {
                let Some(Object::Stream(st)) = doc.objects.get(&id) else { return None };
                let nuovo = if e_immagine(st) { squeeze_image(&doc, st, s, side, masks.contains(&id)) } else { reflate(st) };
                Some((id, nuovo?))
            })
            .collect();
        for (id, n) in nuovi {
            doc.objects.insert(id, Object::Stream(n));
        }
        fatti += blocco.len();
        crate::progress::report(0.1 + 0.7 * fatti as f32 / tutti as f32);
    }
    // Miniature delle pagine e, se chiesto, i metadati.
    for id in doc.get_pages().into_values().collect::<Vec<_>>() {
        if let Ok(p) = doc.get_dictionary_mut(id) {
            p.remove(b"Thumb");
            if s.strip_meta {
                p.remove(b"PieceInfo");
            }
        }
    }
    if s.strip_meta {
        doc.trailer.remove(b"Info");
        if let Ok(cat) = doc.catalog_mut() {
            cat.remove(b"Metadata");
            cat.remove(b"PieceInfo");
        }
    }
    dedupe(&mut doc);
    doc.prune_objects();
    Ok(save_packed(&doc))
}

/// Quanti punti di immagini si tengono aperti insieme mentre si comprime: circa dieci byte per punto fra l'immagine,
/// quella ridotta e il lavoro, in un ottavo della memoria libera.
fn punti_insieme() -> u64 {
    (crate::resources::available_memory().unwrap_or(4 << 30) / 80).clamp(16_000_000, 400_000_000)
}

/// I filtri senza perdite che lopdf sa togliere (i predittori PNG e TIFF di `DecodeParms` compresi).
fn lossless(f: &[u8]) -> bool {
    matches!(f, b"FlateDecode" | b"Fl" | b"LZWDecode" | b"LZW" | b"ASCII85Decode" | b"A85" | b"ASCIIHexDecode" | b"AHx" | b"RunLengthDecode" | b"RL")
}

/// Un flusso ricompresso al meglio (Flate senza predittori, o senza filtro), se viene più piccolo.
fn reflate(st: &Stream) -> Option<Stream> {
    let plain = match st.dict.get(b"Filter") {
        Err(_) => st.content.clone(),
        Ok(_) => {
            let list = filters_of(&st.dict)?;
            if list.is_empty() || !list.iter().all(|f| lossless(f)) {
                return None;
            }
            st.decompressed_content().ok()?
        }
    };
    let packed = deflate(&plain);
    if packed.len() + 16 >= st.content.len() {
        return None;
    }
    let mut dict = st.dict.clone();
    dict.set("Filter", "FlateDecode");
    dict.remove(b"DecodeParms");
    let mut n = Stream::new(dict, packed);
    n.allows_compression = false;
    Some(n)
}

/// I filtri di un flusso, in ordine di decodifica.
fn filters_of(d: &Dictionary) -> Option<Vec<Vec<u8>>> {
    match d.get(b"Filter") {
        Err(_) => Some(Vec::new()),
        Ok(Object::Name(f)) => Some(vec![f.clone()]),
        Ok(Object::Array(a)) => a.iter().map(|x| x.as_name().map(|n| n.to_vec())).collect::<Result<_, _>>().ok(),
        _ => None,
    }
}

/// Toglie i filtri senza perdite che precedono il JPEG (per esempio ASCII85 davanti a DCT).
fn strip_prefix_filters(st: &Stream, prefix: &[Vec<u8>]) -> Option<Vec<u8>> {
    if prefix.is_empty() {
        return Some(st.content.clone());
    }
    let mut dict = Dictionary::new();
    dict.set("Filter", prefix.iter().map(|f| Object::Name(f.clone())).collect::<Vec<_>>());
    Stream::new(dict, st.content.clone()).decompressed_content().ok()
}

fn deflate(data: &[u8]) -> Vec<u8> {
    let mut e = ZlibEncoder::new(Vec::new(), Compression::best());
    let _ = e.write_all(data);
    e.finish().unwrap_or_default()
}

/// Lo spazio colore di un'immagine, se è uno di quelli che si sanno rifare.
enum Colors {
    /// 1 grigio, 3 RGB, 4 CMYK.
    Plain(u8),
    /// Una tavolozza: i colori (ognuno di `base` byte) e lo spazio colore di base, da rimettere se la si toglie.
    Indexed { base: u8, base_cs: Object, lut: Vec<u8> },
}

/// I canali di uno spazio colore (1 grigio, 3 RGB, 4 CMYK), se è uno di quelli che si sanno rifare.
fn channels(doc: &Document, cs: &Object) -> Option<u8> {
    let cs = match cs {
        Object::Reference(r) => doc.get_object(*r).ok()?,
        o => o,
    };
    match cs {
        Object::Name(n) if n == b"DeviceRGB" || n == b"RGB" => Some(3),
        Object::Name(n) if n == b"DeviceGray" || n == b"G" => Some(1),
        Object::Name(n) if n == b"DeviceCMYK" || n == b"CMYK" => Some(4),
        // Solo un nome: un elenco che rimanda a se stesso (PDF rovinato) girava senza fine fino a chiudere Cedro.
        Object::Array(a) if a.len() == 1 => a[0].as_name().ok().and_then(|_| channels(doc, &a[0])),
        Object::Array(a) if a.len() == 2 && a[0].as_name().ok() == Some(b"ICCBased".as_slice()) => {
            let st = match &a[1] {
                Object::Reference(r) => doc.get_object(*r).ok()?.as_stream().ok()?,
                _ => return None,
            };
            match st.dict.get(b"N").ok()?.as_i64().ok()? {
                n @ (1 | 3 | 4) => Some(n as u8),
                _ => None,
            }
        }
        _ => None,
    }
}

fn colors(doc: &Document, cs: &Object) -> Option<Colors> {
    if let Some(n) = channels(doc, cs) {
        return Some(Colors::Plain(n));
    }
    let cs = match cs {
        Object::Reference(r) => doc.get_object(*r).ok()?,
        o => o,
    };
    let Object::Array(a) = cs else { return None };
    if a.len() != 4 || !matches!(a[0].as_name().ok(), Some(b"Indexed" | b"I")) {
        return None;
    }
    let base = channels(doc, &a[1])?;
    let count = (a[2].as_i64().ok()?.clamp(0, 255) + 1) as usize;
    let lut = match &a[3] {
        Object::String(s, _) => s.clone(),
        Object::Reference(r) => match doc.get_object(*r).ok()? {
            Object::String(s, _) => s.clone(),
            Object::Stream(st) => if st.dict.get(b"Filter").is_ok() { st.decompressed_content().ok()? } else { st.content.clone() },
            _ => return None,
        },
        Object::Stream(st) => st.decompressed_content().ok()?,
        _ => return None,
    };
    let mut lut = lut;
    lut.resize(count * base as usize, 0);
    Some(Colors::Indexed { base, base_cs: a[1].clone(), lut })
}

/// I punti di un'immagine JPEG 2000 (`JPXDecode`): grigio o RGB a 8 bit, senza trasparenza dentro.
fn decode_jpx(data: &[u8]) -> Option<(Vec<u8>, u8, u32, u32)> {
    use hayro_jpeg2000::{DecodeSettings, DecoderContext, Image};
    let img = Image::new(data, &DecodeSettings::default()).ok()?;
    if img.has_alpha() {
        return None;
    }
    let (w, h) = (img.width(), img.height());
    if w == 0 || h == 0 || w as u64 * h as u64 > 120_000_000 {
        return None;
    }
    let mut ctx = DecoderContext::default();
    let dec = img.decode(&mut ctx).ok()?;
    let n = dec.components().len();
    if n != 1 && n != 3 {
        return None;
    }
    let px = dec.data_u8().ok()?;
    if px.len() != w as usize * h as usize * n {
        return None;
    }
    Some((px, n as u8, w, h))
}

/// I punti CMYK di un JPEG così come sono scritti nel file, cioè come li legge un PDF (anche se è YCCK):
/// `jpeg-decoder` li gira tutti, e qui si rigirano.
fn decode_cmyk_jpeg(data: &[u8], w: u32, h: u32) -> Option<Vec<u8>> {
    let mut dec = jpeg_decoder::Decoder::new(data);
    // Le misure prima dei punti: un JPEG che ne dichiara di enormi prenderebbe gigabyte di memoria per niente.
    dec.read_info().ok()?;
    let info = dec.info()?;
    if info.pixel_format != jpeg_decoder::PixelFormat::CMYK32 || (info.width as u32, info.height as u32) != (w, h) {
        return None;
    }
    let mut px = dec.decode().ok()?;
    px.iter_mut().for_each(|v| *v = 255 - *v);
    Some(px)
}

/// Vero se il JPEG dice da solo come sono scritti i colori (segmento Adobe).
fn jpeg_adobe(data: &[u8]) -> bool {
    let mut i = 2;
    while let Some(&[0xFF, m, a, b]) = data.get(i..i + 4) {
        if m == 0xDA {
            return false;
        }
        if m == 0xEE && data.get(i + 4..i + 9) == Some(b"Adobe".as_slice()) {
            return true;
        }
        i += 2 + u16::from_be_bytes([a, b]) as usize;
    }
    false
}

/// `ColorTransform` dell'ultimo filtro: come sono scritti i colori di un JPEG che non lo dice da solo.
fn color_transform(doc: &Document, d: &Dictionary) -> Option<i64> {
    let risolvi = |o: &Object| match o {
        Object::Reference(r) => doc.get_object(*r).ok().cloned(),
        o => Some(o.clone()),
    };
    let mut p = risolvi(d.get(b"DecodeParms").ok()?)?;
    if let Object::Array(a) = &p {
        p = risolvi(a.last()?)?;
    }
    p.as_dict().ok()?.get(b"ColorTransform").ok()?.as_i64().ok()
}

/// Vero se la trasparenza dell'immagine ha `Matte`: i colori sono già mescolati con lo sfondo e immagine e trasparenza
/// devono restare delle stesse misure, punto per punto.
fn matte(doc: &Document, d: &Dictionary) -> bool {
    let m = match d.get(b"SMask") {
        Ok(Object::Reference(r)) => doc.get_object(*r).ok(),
        Ok(o) => Some(o),
        Err(_) => None,
    };
    matches!(m, Some(Object::Stream(m)) if m.dict.get(b"Matte").is_ok())
}

/// Un piano per canale, ridimensionato canale per canale (per il CMYK, che non ha un tipo di `image`).
fn resize_planes(px: &[u8], n: usize, (w, h): (u32, u32), (nw, nh): (u32, u32)) -> Vec<u8> {
    if (nw, nh) == (w, h) {
        return px.to_vec();
    }
    let mut out = vec![0u8; nw as usize * nh as usize * n];
    for c in 0..n {
        let plane: Vec<u8> = px.iter().skip(c).step_by(n).copied().collect();
        let Some(g) = image::GrayImage::from_raw(w, h, plane) else { continue };
        let small = crate::imgfmt::ridimensiona_grigio(&g, nw, nh, image::imageops::FilterType::Triangle);
        for (k, v) in small.as_raw().iter().enumerate() {
            out[k * n + c] = *v;
        }
    }
    out
}

/// Un'immagine rifatta più leggera: più piccola se è più fitta del necessario, in JPEG, o a un bit se è
/// una scansione in bianco e nero (a sedici colori se c'è una firma o un timbro colorato). `None` se non si sa rifare
/// o non guadagna.
fn squeeze_image(doc: &Document, st: &Stream, s: &Squeeze, side_pt: f32, is_mask: bool) -> Option<Stream> {
    let d = &st.dict;
    if s.level == 0 && !s.bw_scans {
        return reflate(st);
    }
    let get = |k: &[u8]| d.get(k).ok().and_then(|o| o.as_i64().ok());
    if d.get(b"ImageMask").and_then(|o| o.as_bool()).unwrap_or(false) || d.get(b"Matte").is_ok() || d.get(b"Mask").is_ok() || matte(doc, d) {
        return reflate(st);
    }
    // `Decode` (per esempio [1 0 1 0 1 0 1 0] dei CMYK di Photoshop) dice come leggere i valori: si tengono
    // gli stessi valori e la stessa `Decode`, quindi va bene, purché non si cambi spazio colore.
    let decode = d.get(b"Decode").is_ok();
    let Some(filters) = filters_of(d) else { return reflate(st) };
    let last = filters.last().map(|f| f.as_slice());
    let jpx = last == Some(b"JPXDecode".as_slice());
    if jpx && decode && !is_mask {
        // C'è chi nei JPEG 2000 guarda `Decode` e chi no: in un JPEG la guardano tutti, e per qualcuno i colori
        // cambierebbero. Resta com'è.
        return None;
    }
    let (Some(w), Some(h)) = (get(b"Width"), get(b"Height")) else { return reflate(st) };
    let (w, h) = (w as u32, h as u32);
    if (!jpx && get(b"BitsPerComponent") != Some(8)) || w == 0 || h == 0 || w as u64 * h as u64 > 120_000_000 {
        return reflate(st);
    }
    let mut dict = d.clone();
    dict.remove(b"DecodeParms");
    // Lo spazio colore: quello scritto, o (JPEG 2000 senza) quello del codestream.
    let declared = if is_mask { Some(Colors::Plain(1)) } else { d.get(b"ColorSpace").ok().and_then(|cs| colors(doc, cs)) };
    if (declared.is_none() && !(jpx && d.get(b"ColorSpace").is_err())) || (decode && !matches!(declared, Some(Colors::Plain(_)))) {
        return reflate(st);
    }
    // I punti, a 8 bit per canale (o gli indici della tavolozza).
    let (mut px, mut n): (Vec<u8>, u8) = match last {
        Some(b"DCTDecode") | Some(b"DCT") => {
            let n = match declared {
                Some(Colors::Plain(n)) => n,
                _ => return None,
            };
            let data = strip_prefix_filters(st, &filters[..filters.len() - 1])?;
            // RGB scritto senza trasformarlo, o CMYK trasformato, e lo dice solo il PDF: chi legge il JPEG da solo
            // sbaglierebbe i colori. Resta com'è.
            if matches!((n, color_transform(doc, d)), (3, Some(0)) | (4, Some(1))) && !jpeg_adobe(&data) {
                return None;
            }
            if n == 4 {
                (decode_cmyk_jpeg(&data, w, h)?, 4)
            } else {
                let i = image::load_from_memory_with_format(&data, image::ImageFormat::Jpeg).ok()?;
                if (i.width(), i.height()) != (w, h) {
                    return None;
                }
                if n == 1 {
                    (i.to_luma8().into_raw(), 1)
                } else {
                    if i.color().channel_count() < 3 {
                        return None;
                    }
                    (i.to_rgb8().into_raw(), 3)
                }
            }
        }
        Some(b"JPXDecode") => {
            if filters.len() != 1 {
                return None;
            }
            let (px, n, jw, jh) = decode_jpx(&st.content)?;
            if (jw, jh) != (w, h) {
                return None;
            }
            match declared {
                Some(Colors::Plain(k)) if k == n => {}
                None => dict.set("ColorSpace", if n == 1 { "DeviceGray" } else { "DeviceRGB" }),
                _ => return None,
            }
            (px, n)
        }
        _ if filters.iter().all(|f| lossless(f)) => {
            let per = match &declared {
                Some(Colors::Plain(n)) => *n,
                Some(Colors::Indexed { .. }) => 1,
                None => return reflate(st),
            };
            let raw = if filters.is_empty() { st.content.clone() } else { st.decompressed_content().ok()? };
            let need = w as usize * h as usize * per as usize;
            if raw.len() < need {
                return None;
            }
            (raw[..need].to_vec(), per)
        }
        _ => return None,
    };
    let fit = |dpi: f32| -> (u32, u32) {
        let max = (side_pt / 72.0 * dpi).round().max(64.0) as u32;
        if w.max(h) <= max + max / 10 {
            (w, h)
        } else {
            let k = max as f32 / w.max(h) as f32;
            (((w as f32 * k).round() as u32).max(1), ((h as f32 * k).round() as u32).max(1))
        }
    };
    let dpi_quality = if s.level >= 2 { (100.0, 55) } else { (150.0, 75) };
    // Le tavolozze piccole (loghi, grafici, schemi) restano tavolozze: punti presi senza mescolarli, senza perdite.
    // Quelle grandi (foto ridotte a 256 colori) diventano foto vere e passano dal JPEG come le altre.
    if let Some(Colors::Indexed { base, base_cs, lut }) = declared {
        if lut.len() / base as usize <= 16 {
            if s.level == 0 {
                return reflate(st);
            }
            let (nw, nh) = fit(dpi_quality.0);
            if (nw, nh) == (w, h) {
                return reflate(st);
            }
            let g = image::GrayImage::from_raw(w, h, px)?;
            let small = crate::imgfmt::ridimensiona_grigio(&g, nw, nh, image::imageops::FilterType::Nearest);
            dict.set("Width", nw as i64);
            dict.set("Height", nh as i64);
            dict.set("Filter", "FlateDecode");
            return finish_image(st, dict, deflate(small.as_raw()));
        }
        let b = base as usize;
        // Un punto oltre la fine della tavolozza vale come l'ultimo colore, come fanno i lettori.
        let ultimo = lut.len() / b - 1;
        px = px.iter().flat_map(|&i| { let i = (i as usize).min(ultimo) * b; lut[i..i + b].iter().copied() }).collect();
        n = base;
        dict.set("ColorSpace", base_cs);
    }
    let encoded: Vec<u8>;
    let bilevel = !is_mask && !decode && s.bw_scans && n != 4 && {
        let img = if n == 1 { image::GrayImage::from_raw(w, h, px.clone()).map(image::DynamicImage::ImageLuma8) } else { image::RgbImage::from_raw(w, h, px.clone()).map(image::DynamicImage::ImageRgb8) };
        img.is_some_and(|i| is_bilevel(&i))
    };
    // Una firma blu o un timbro rosso su una pagina di testo: il testo va in bianco e nero, loro restano a colori.
    let colorato = if bilevel && n == 3 { crate::inchiostro::cerca(&px, (w as usize, h as usize), dpi_scansione(w.max(h), side_pt)) } else { None };
    if let Some(colorato) = colorato {
        let (bw, bh) = fit(300.0);
        let small = resize_planes(&px, 3, (w, h), (bw, bh));
        let pagina = colorato.riscrivi(&small, (bw as usize, bh as usize));
        encoded = deflate(&pagina.punti);
        let base = dict.get(b"ColorSpace").ok()?.clone();
        dict.set("ColorSpace", vec![Object::Name(b"Indexed".to_vec()), base, 15.into(), Object::String(pagina.tavolozza, StringFormat::Hexadecimal)]);
        dict.set("Width", bw as i64);
        dict.set("Height", bh as i64);
        dict.set("BitsPerComponent", 4);
        dict.set("Filter", "FlateDecode");
    } else if bilevel {
        // A un bit serve più fitta: 300 dpi tengono le lettere nitide.
        let gray: Vec<u8> = if n == 1 { px } else { px.chunks_exact(3).map(|p| ((p[0] as u32 * 3 + p[1] as u32 * 6 + p[2] as u32) / 10) as u8).collect() };
        let (bw, bh) = fit(300.0);
        let small = resize_planes(&gray, 1, (w, h), (bw, bh));
        let row = bw.div_ceil(8) as usize;
        let mut bits = vec![0u8; row * bh as usize];
        for (k, p) in small.iter().enumerate() {
            let (x, y) = (k % bw as usize, k / bw as usize);
            if *p >= 128 {
                bits[y * row + x / 8] |= 0x80 >> (x % 8);
            }
        }
        encoded = deflate(&bits);
        dict.set("Width", bw as i64);
        dict.set("Height", bh as i64);
        dict.set("BitsPerComponent", 1);
        dict.set("ColorSpace", "DeviceGray");
        dict.set("Filter", "FlateDecode");
    } else if s.level == 0 {
        return reflate(st);
    } else {
        let (dpi, quality) = dpi_quality;
        let (sw, sh) = fit(dpi);
        let mut small = resize_planes(&px, n as usize, (w, h), (sw, sh));
        if is_mask {
            // La trasparenza resta senza perdite: il JPEG la sporcherebbe ai bordi.
            encoded = deflate(&small);
            dict.set("Filter", "FlateDecode");
        } else {
            // Tabelle di Huffman su misura: qui conta il peso.
            encoded = match n {
                1 => crate::imgfmt::jpeg(&small, sw, sh, true, quality, true).ok()?,
                3 => crate::imgfmt::jpeg(&small, sw, sh, false, quality, true).ok()?,
                _ => {
                    // Anche `jpeg-encoder` gira i valori: senza rigirarli prima, una foto CMYK non JPEG usciva in negativo.
                    small.iter_mut().for_each(|v| *v = 255 - *v);
                    let mut out = Vec::new();
                    let mut e = jpeg_encoder::Encoder::new(&mut out, quality);
                    e.set_optimized_huffman_tables(true);
                    // Niente sottocampionamento: nel CMYK ogni canale è un inchiostro, non una crominanza.
                    e.set_sampling_factor(jpeg_encoder::SamplingFactor::R_4_4_4);
                    e.encode(&small, u16::try_from(sw).ok()?, u16::try_from(sh).ok()?, jpeg_encoder::ColorType::Cmyk).ok()?;
                    out
                }
            };
            dict.set("Filter", "DCTDecode");
        }
        dict.set("Width", sw as i64);
        dict.set("Height", sh as i64);
        dict.set("BitsPerComponent", 8);
    }
    finish_image(st, dict, encoded)
}

/// L'immagine rifatta, se si guadagna davvero (almeno un decimo); se no il flusso di prima ricompresso.
fn finish_image(st: &Stream, dict: Dictionary, encoded: Vec<u8>) -> Option<Stream> {
    if encoded.len() + 64 >= st.content.len() || encoded.len() as f32 > st.content.len() as f32 * 0.9 {
        return reflate(st);
    }
    let mut out = Stream::new(dict, encoded);
    out.allows_compression = false;
    Some(out)
}

/// Vero se l'immagine è una scansione di sole cose bianche e nere (testo, moduli): pochissimi grigi e niente colore.
fn is_bilevel(img: &image::DynamicImage) -> bool {
    // Si guardano i pixel veri a passo fisso: rimpicciolendo, le righe sottili diventerebbero grigie.
    let rgb = img.to_rgb8();
    let (w, h) = rgb.dimensions();
    let step = ((w as u64 * h as u64 / 250_000) as f64).sqrt().max(1.0) as u32;
    let (mut total, mut mid, mut colored) = (0u32, 0u32, 0u32);
    for y in (0..h).step_by(step as usize) {
        for x in (0..w).step_by(step as usize) {
            let [r, g, b] = rgb.get_pixel(x, y).0;
            let l = (r as u32 * 3 + g as u32 * 6 + b as u32) / 10;
            total += 1;
            if (56..200).contains(&l) {
                mid += 1;
            }
            if r.abs_diff(g).max(g.abs_diff(b)).max(r.abs_diff(b)) > 40 {
                colored += 1;
            }
        }
    }
    let total = total.max(1) as f32;
    mid as f32 / total < 0.04 && (colored as f32 / total) < 0.01
}

/// Quanti punti per pollice ha una scansione con il lato lungo di `lato` punti su una pagina di `side_pt` punti tipografici.
/// Le app che fanno pagine enormi (un punto della foto per ogni punto tipografico) e le immagini più piccole della
/// pagina darebbero numeri troppo bassi: lì si conta come se fosse un foglio A3, e mai meno di 100.
fn dpi_scansione(lato: u32, side_pt: f32) -> f32 {
    let dpi = lato as f32 / side_pt.max(1.0) * 72.0;
    if dpi >= 100.0 { dpi.min(1200.0) } else { (lato as f32 / 16.5).clamp(100.0, 300.0) }
}

/// I flussi uguali (lo stesso logo su ogni pagina, lo stesso carattere più volte) restano uno solo.
fn dedupe(doc: &mut Document) {
    let mut seen: HashMap<Vec<u8>, ObjectId> = HashMap::new();
    let mut same: HashMap<ObjectId, ObjectId> = HashMap::new();
    for (&id, obj) in &doc.objects {
        let Object::Stream(st) = obj else { continue };
        let mut dict = st.dict.clone();
        dict.remove(b"Length");
        let mut h = Sha256::new();
        let mut head = Vec::new();
        write_object(&mut head, &Object::Dictionary(dict));
        h.update(&head);
        h.update(b"\0");
        h.update(&st.content);
        let key = h.finalize().to_vec();
        match seen.get(&key) {
            Some(&first) => {
                same.insert(id, first);
            }
            None => {
                seen.insert(key, id);
            }
        }
    }
    if same.is_empty() {
        return;
    }
    let nuovo = |r: ObjectId| Some(*same.get(&r).unwrap_or(&r));
    for o in doc.objects.values_mut() {
        swap(o, &nuovo);
    }
    for (_, v) in doc.trailer.iter_mut() {
        swap(v, &nuovo);
    }
    for id in same.keys() {
        doc.objects.remove(id);
    }
}

/// Cambia i rimandi agli oggetti; con `None` il rimando diventa nullo.
fn swap(o: &mut Object, nuovo: &dyn Fn(ObjectId) -> Option<ObjectId>) {
    match o {
        Object::Reference(r) => match nuovo(*r) {
            Some(n) => *r = n,
            None => *o = Object::Null,
        },
        Object::Array(a) => a.iter_mut().for_each(|x| swap(x, nuovo)),
        Object::Dictionary(d) => d.iter_mut().for_each(|(_, x)| swap(x, nuovo)),
        Object::Stream(s) => s.dict.iter_mut().for_each(|(_, x)| swap(x, nuovo)),
        _ => {}
    }
}

/// Lo stesso documento con gli oggetti numerati da 1 in fila.
fn rinumerato(doc: &Document) -> Document {
    let mut doc = doc.clone();
    let numeri: HashMap<ObjectId, ObjectId> = doc.objects.keys().zip(1..).map(|(&id, n)| (id, (n, 0))).collect();
    let nuovo = |r: ObjectId| numeri.get(&r).copied();
    doc.objects = std::mem::take(&mut doc.objects)
        .into_iter()
        .map(|(id, mut o)| {
            swap(&mut o, &nuovo);
            (numeri[&id], o)
        })
        .collect();
    for (_, v) in doc.trailer.iter_mut() {
        swap(v, &nuovo);
    }
    doc
}

/// Scrive un oggetto PDF (non un flusso) in forma compatta.
fn write_object(out: &mut Vec<u8>, o: &Object) {
    match o {
        Object::Null => out.extend_from_slice(b"null"),
        Object::Boolean(b) => out.extend_from_slice(if *b { b"true" } else { b"false" }),
        Object::Integer(i) => out.extend_from_slice(i.to_string().as_bytes()),
        Object::Real(r) => {
            let v = if r.is_finite() { *r } else { 0.0 };
            if v.fract() == 0.0 && v.abs() < 1e9 {
                out.extend_from_slice((v as i64).to_string().as_bytes());
            } else {
                out.extend_from_slice(num_long(v as f32).as_bytes());
            }
        }
        Object::Name(n) => {
            out.push(b'/');
            for &b in n {
                if (0x21..=0x7E).contains(&b) && !b"()<>[]{}/%#".contains(&b) {
                    out.push(b);
                } else {
                    out.extend_from_slice(format!("#{b:02X}").as_bytes());
                }
            }
        }
        Object::String(s, StringFormat::Hexadecimal) => {
            out.push(b'<');
            for b in s {
                out.extend_from_slice(format!("{b:02X}").as_bytes());
            }
            out.push(b'>');
        }
        Object::String(s, StringFormat::Literal) => {
            out.push(b'(');
            for &b in s {
                match b {
                    b'\\' | b'(' | b')' => {
                        out.push(b'\\');
                        out.push(b);
                    }
                    b'\r' => out.extend_from_slice(b"\\r"),
                    _ => out.push(b),
                }
            }
            out.push(b')');
        }
        Object::Array(a) => {
            out.push(b'[');
            for (k, x) in a.iter().enumerate() {
                if k > 0 {
                    out.push(b' ');
                }
                write_object(out, x);
            }
            out.push(b']');
        }
        Object::Dictionary(d) => write_dict(out, d),
        Object::Stream(s) => write_dict(out, &s.dict),
        Object::Reference((id, g)) => out.extend_from_slice(format!("{id} {g} R").as_bytes()),
    }
}

fn num_long(v: f32) -> String {
    let s = format!("{v:.6}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" || s.is_empty() {
        "0".into()
    } else {
        s.to_string()
    }
}

fn write_dict(out: &mut Vec<u8>, d: &Dictionary) {
    out.extend_from_slice(b"<<");
    for (k, v) in d.iter() {
        write_object(out, &Object::Name(k.clone()));
        out.push(b' ');
        write_object(out, v);
    }
    out.extend_from_slice(b">>");
}

/// Salva con gli oggetti piccoli impacchettati in flussi compressi e l'indice in un flusso (PDF 1.5).
pub fn save_packed(doc: &Document) -> Vec<u8> {
    // L'indice ha una riga per ogni numero fino al più alto: con un oggetto numerato a miliardi (PDF scritti male o
    // rovinati) prendeva decine di GB e Cedro si chiudeva.
    let max_id = doc.objects.keys().map(|k| k.0).max().unwrap_or(0) as usize;
    if max_id > doc.objects.len() * 8 + 100_000 {
        return save_packed(&rinumerato(doc));
    }
    let version = if doc.version.as_str() < "1.5" { "1.5".to_string() } else { doc.version.clone() };
    let mut out = format!("%PDF-{version}\n%\u{e2}\u{e3}\u{cf}\u{d3}\n").into_bytes();
    // Il segno binario va scritto come byte, non come UTF-8.
    let mark = out.len() - "\u{e2}\u{e3}\u{cf}\u{d3}\n".len();
    out.truncate(mark);
    out.extend_from_slice(&[b'%', 0xE2, 0xE3, 0xCF, 0xD3, b'\n']);
    let mut max_id = doc.objects.keys().map(|k| k.0).max().unwrap_or(0);
    // (tipo, campo 2, campo 3): 1 = (offset, generazione), 2 = (flusso, indice).
    let mut entries: BTreeMap<u32, (u8, u64, u32)> = BTreeMap::new();
    let mut packable: Vec<u32> = Vec::new();
    for (&(id, gen), obj) in &doc.objects {
        match obj {
            Object::Stream(st) => {
                let ty = st.dict.get(b"Type").and_then(|t| t.as_name()).unwrap_or(b"");
                if ty == b"XRef" || ty == b"ObjStm" {
                    continue;
                }
                entries.insert(id, (1, out.len() as u64, gen as u32));
                out.extend_from_slice(format!("{id} {gen} obj\n").as_bytes());
                let mut dict = st.dict.clone();
                dict.set("Length", st.content.len() as i64);
                write_dict(&mut out, &dict);
                out.extend_from_slice(b"\nstream\n");
                out.extend_from_slice(&st.content);
                out.extend_from_slice(b"\nendstream\nendobj\n");
            }
            _ if gen == 0 => packable.push(id),
            _ => {
                entries.insert(id, (1, out.len() as u64, gen as u32));
                out.extend_from_slice(format!("{id} {gen} obj\n").as_bytes());
                write_object(&mut out, obj);
                out.extend_from_slice(b"\nendobj\n");
            }
        }
    }
    for chunk in packable.chunks(200) {
        max_id += 1;
        let stm = max_id;
        let mut head = Vec::new();
        let mut body = Vec::new();
        for (k, id) in chunk.iter().enumerate() {
            head.extend_from_slice(format!("{id} {} ", body.len()).as_bytes());
            write_object(&mut body, &doc.objects[&(*id, 0)]);
            body.push(b'\n');
            entries.insert(*id, (2, stm as u64, k as u32));
        }
        let first = head.len();
        head.extend_from_slice(&body);
        let data = deflate(&head);
        entries.insert(stm, (1, out.len() as u64, 0));
        out.extend_from_slice(format!("{stm} 0 obj\n<</Type/ObjStm/N {}/First {first}/Filter/FlateDecode/Length {}>>\nstream\n", chunk.len(), data.len()).as_bytes());
        out.extend_from_slice(&data);
        out.extend_from_slice(b"\nendstream\nendobj\n");
    }
    max_id += 1;
    let xref_id = max_id;
    let xref_at = out.len() as u64;
    entries.insert(xref_id, (1, xref_at, 0));
    let size = max_id + 1;
    let mut rows = Vec::with_capacity(size as usize * 7);
    for id in 0..size {
        let (t, a, b) = entries.get(&id).copied().unwrap_or(if id == 0 { (0, 0, 65535) } else { (0, 0, 0) });
        rows.push(t);
        rows.extend_from_slice(&(a as u32).to_be_bytes());
        rows.extend_from_slice(&(b.min(65535) as u16).to_be_bytes());
    }
    let data = deflate(&rows);
    let mut dict = Dictionary::new();
    dict.set("Type", "XRef");
    dict.set("Size", size as i64);
    dict.set("W", vec![1.into(), 4.into(), 2.into()]);
    dict.set("Filter", "FlateDecode");
    dict.set("Length", data.len() as i64);
    for key in [b"Root".as_slice(), b"Info", b"ID"] {
        if let Ok(v) = doc.trailer.get(key) {
            dict.set(key.to_vec(), v.clone());
        }
    }
    out.extend_from_slice(format!("{xref_id} 0 obj\n").as_bytes());
    write_dict(&mut out, &dict);
    out.extend_from_slice(b"\nstream\n");
    out.extend_from_slice(&data);
    out.extend_from_slice(format!("\nendstream\nendobj\nstartxref\n{xref_at}\n%%EOF\n").as_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(pages: usize) -> Vec<u8> {
        let blocks = vec![crate::pdfdoc::DocBlock { text: "Documento di prova, con accenti: è à ù.".into(), heading: 0, image: None }];
        let o = crate::pdfdoc::PdfOptions { size: crate::engine::PageSize::A4, embed: false, bookmarks: false, pdfa: false, title: "prova".into() };
        let mut bytes = crate::pdfdoc::build(&blocks, &o).unwrap();
        // Una pagina per blocco non è garantita: si uniscono più copie per averne quante servono.
        let doc = Document::load_mem(&bytes).unwrap();
        if doc.get_pages().len() < pages {
            let parts: Vec<crate::pdfpages::Part> = (0..pages).map(|_| crate::pdfpages::Part { doc: &doc, pages: vec![1], title: "x".into() }).collect();
            bytes = crate::pdfpages::build(&parts, &crate::pdfpages::Settings { file_bookmarks: false, ..Default::default() }).unwrap();
        }
        bytes
    }

    #[test]
    fn rotation_adds_up_and_stays_a_multiple_of_ninety() {
        let pdf = sample(3);
        let out = finish(&pdf, &[90, 0, -90], &Stamp::default()).unwrap();
        let doc = Document::load_mem(&out).unwrap();
        let rot: Vec<i64> = doc.get_pages().values().map(|&id| page_frame(&doc, id).1 as i64).collect();
        assert_eq!(rot, vec![90, 0, 270]);
        let again = finish(&out, &[270, 0, 90], &Stamp::default()).unwrap();
        let doc = Document::load_mem(&again).unwrap();
        let rot: Vec<i32> = doc.get_pages().values().map(|&id| page_frame(&doc, id).1).collect();
        assert_eq!(rot, vec![0, 0, 0]);
    }

    #[test]
    fn numbers_and_watermark_are_written_on_every_page() {
        let pdf = sample(3);
        let stamp = Stamp { numbers: Some(Numbers::default()), watermark: Some(Watermark { pages: "2".into(), ..Default::default() }) };
        let out = finish(&pdf, &[0, 90, 0], &stamp).unwrap();
        let doc = Document::load_mem(&out).unwrap();
        let pages: Vec<ObjectId> = doc.get_pages().into_values().collect();
        for (i, id) in pages.iter().enumerate() {
            let text = String::from_utf8_lossy(&doc.get_page_content(*id)).to_string();
            assert!(text.contains(&format!("(Pagina {} di 3)", i + 1)), "pagina {i}: {text}");
            assert_eq!(text.contains("(BOZZA)"), i == 1, "filigrana solo sulla 2");
            assert!(doc.get_page_fonts(*id).unwrap().contains_key(b"CedroN".as_slice()));
        }
        // Il contenuto di prima resta chiuso tra q e Q: il nostro strato parte pulito.
        let first = String::from_utf8_lossy(&doc.get_page_content(pages[0])).to_string();
        assert!(first.starts_with("q\n"));
    }

    #[test]
    fn number_formats() {
        assert_eq!(number_text(0, 3, 9), "3");
        assert_eq!(number_text(2, 3, 9), "3 / 9");
        assert_eq!(number_text(1, 3, 9), "Pagina 3 di 9");
        assert!(text_width("Pagina 1 di 8", false) > text_width("1", false));
    }

    #[test]
    fn display_matrix_turns_with_the_page() {
        let (m, w, h) = display_matrix((0.0, 0.0, 600.0, 800.0), 90);
        assert_eq!((w, h), (800.0, 600.0));
        // L'angolo in basso a sinistra visto va all'angolo in basso a destra del PDF.
        assert_eq!((m[4], m[5]), (600.0, 0.0));
    }

    fn photo_pdf(w: u32, h: u32) -> Vec<u8> {
        // Una pagina A4 con una foto rumorosa grande, salvata senza compressione.
        let mut raw = Vec::with_capacity((w * h * 3) as usize);
        let mut seed = 7u32;
        for y in 0..h {
            for x in 0..w {
                seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
                let n = (seed >> 24) as u8 / 8;
                raw.extend_from_slice(&[(x * 255 / w) as u8 ^ n, (y * 255 / h) as u8, 120u8.wrapping_add(n)]);
            }
        }
        let mut doc = Document::with_version("1.4");
        let pages_id = doc.new_object_id();
        let img = doc.add_object(Stream::new(lopdf::dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => w as i64, "Height" => h as i64, "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8 }, raw));
        let content = doc.add_object(Stream::new(Dictionary::new(), b"q 595 0 0 842 0 0 cm /Im0 Do Q".to_vec()));
        let page = doc.add_object(lopdf::dictionary! { "Type" => "Page", "Parent" => pages_id, "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()], "Contents" => content, "Resources" => lopdf::dictionary! { "XObject" => lopdf::dictionary! { "Im0" => img } } });
        doc.objects.insert(pages_id, Object::Dictionary(lopdf::dictionary! { "Type" => "Pages", "Kids" => vec![page.into()], "Count" => 1 }));
        let cat = doc.add_object(lopdf::dictionary! { "Type" => "Catalog", "Pages" => pages_id });
        doc.trailer.set("Root", cat);
        let info = doc.add_object(lopdf::dictionary! { "Producer" => Object::string_literal("prova") });
        doc.trailer.set("Info", info);
        let mut out = Vec::new();
        doc.save_to(&mut out).unwrap();
        out
    }

    #[test]
    fn compression_shrinks_big_photos_and_keeps_a_readable_pdf() {
        let pdf = photo_pdf(2400, 3400);
        let mut last = pdf.len();
        for level in 0..3u8 {
            let doc = Document::load_mem(&pdf).unwrap();
            let out = compress(doc, &Squeeze { level, strip_meta: true, bw_scans: true }).unwrap();
            let back = Document::load_mem(&out).expect("il PDF compresso si rilegge");
            assert_eq!(back.get_pages().len(), 1);
            assert!(back.trailer.get(b"Info").is_err(), "metadati tolti");
            assert!(out.len() < last, "livello {level}: {} non è sotto {last}", out.len());
            last = out.len();
            if level == 2 {
                let page = *back.get_pages().values().next().unwrap();
                let imgs = back.get_page_images(page).unwrap();
                // 100 dpi sul lato di 842 punti: circa 1170 pixel.
                assert!(imgs[0].height <= 1200, "{}", imgs[0].height);
            }
        }
    }

    /// Un PDF di una pagina `pw`×`ph` punti con l'immagine data stesa su tutta la pagina.
    fn image_pdf(img: Stream, pw: i64, ph: i64) -> Document {
        let mut doc = Document::with_version("1.4");
        let pages_id = doc.new_object_id();
        let img = doc.add_object(img);
        let content = doc.add_object(Stream::new(Dictionary::new(), format!("q {pw} 0 0 {ph} 0 0 cm /Im0 Do Q").into_bytes()));
        let page = doc.add_object(lopdf::dictionary! { "Type" => "Page", "Parent" => pages_id, "MediaBox" => vec![0.into(), 0.into(), pw.into(), ph.into()], "Contents" => content, "Resources" => lopdf::dictionary! { "XObject" => lopdf::dictionary! { "Im0" => img } } });
        doc.objects.insert(pages_id, Object::Dictionary(lopdf::dictionary! { "Type" => "Pages", "Kids" => vec![page.into()], "Count" => 1 }));
        let cat = doc.add_object(lopdf::dictionary! { "Type" => "Catalog", "Pages" => pages_id });
        doc.trailer.set("Root", cat);
        doc
    }

    /// Punti rumorosi come una foto, `n` canali.
    fn noise(w: u32, h: u32, n: usize) -> Vec<u8> {
        let mut seed = 11u32;
        let mut px = Vec::with_capacity(w as usize * h as usize * n);
        for y in 0..h {
            for x in 0..w {
                for c in 0..n {
                    seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
                    px.push(((x * 200 / w + y * 50 / h) as u8).wrapping_add((seed >> 27) as u8).wrapping_add(c as u8 * 40));
                }
            }
        }
        px
    }

    /// L'unica immagine del PDF compresso.
    fn only_image(out: &[u8]) -> Stream {
        let back = Document::load_mem(out).expect("il PDF compresso si rilegge");
        back.objects
            .values()
            .find_map(|o| match o {
                Object::Stream(s) if s.dict.get(b"Subtype").and_then(|t| t.as_name()).ok() == Some(b"Image".as_slice()) => Some(s.clone()),
                _ => None,
            })
            .unwrap()
    }

    fn int(st: &Stream, k: &[u8]) -> i64 {
        st.dict.get(k).unwrap().as_i64().unwrap()
    }

    /// Una pagina A4 scansionata a 200 dpi: righe di testo nero su carta `carta`, con un po' di grana.
    fn pagina_scritta(carta: [u8; 3]) -> (u32, u32, Vec<u8>) {
        let (w, h) = (1654u32, 2339u32);
        let mut seed = 7u32;
        let mut px = Vec::with_capacity(w as usize * h as usize * 3);
        for y in 0..h {
            for x in 0..w {
                seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
                let grana = (seed >> 29) as u8;
                let lettera = (150..1500).contains(&x) && (200..1500).contains(&y) && y % 40 < 22 && (x % 18 < 4 || (y % 40 < 4 && x % 18 < 12));
                px.extend(carta.map(|c| if lettera { 20 + grana } else { c - grana }));
            }
        }
        (w, h, px)
    }

    /// Un segno a penna: un'onda larga `lungo` punti che parte da `x0`, `y0`.
    fn segno(px: &mut [u8], w: u32, (x0, y0): (u32, u32), lungo: u32, colore: [u8; 3]) {
        for t in 0..lungo * 8 {
            let a = t as f32 / 8.0;
            let (x, y) = (x0 as f32 + a, y0 as f32 + 45.0 * (a / 9.0).sin());
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1), (2, 1), (1, 2), (2, 2), (2, 0), (0, 2)] {
                let k = ((y as u32 + dy) * w + x as u32 + dx) as usize * 3;
                px[k..k + 3].copy_from_slice(&colore);
            }
        }
    }

    fn scansione(w: u32, h: u32, px: &[u8]) -> Document {
        image_pdf(Stream::new(lopdf::dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => w as i64, "Height" => h as i64, "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8, "Filter" => "FlateDecode" }, deflate(px)), 595, 842)
    }

    /// Il colore di un punto di un'immagine a sedici colori.
    fn punto(img: &Stream, x: u32, y: u32) -> [u8; 3] {
        let cs = img.dict.get(b"ColorSpace").unwrap().as_array().unwrap();
        assert_eq!((cs[0].as_name().unwrap(), cs[1].as_name().unwrap(), cs[2].as_i64().unwrap()), (b"Indexed".as_slice(), b"DeviceRGB".as_slice(), 15));
        let righe = img.decompressed_content().unwrap();
        let b = righe[y as usize * (int(img, b"Width") as usize).div_ceil(2) + x as usize / 2];
        let i = if x % 2 == 0 { b >> 4 } else { b & 15 } as usize * 3;
        cs[3].as_str().unwrap()[i..i + 3].try_into().unwrap()
    }

    #[test]
    fn firme_e_timbri_restano_a_colori() {
        let (w, h, pulita) = pagina_scritta([250, 250, 250]);
        let nera = |level| compress(scansione(w, h, &pulita), &Squeeze { level, strip_meta: true, bw_scans: true }).unwrap();
        for (nome, colore, lungo) in [("firma blu", [40u8, 60, 170], 300u32), ("sigla blu", [40, 60, 170], 60), ("biro blu scura", [35, 40, 95], 300), ("timbro rosso", [200, 45, 50], 200)] {
            let mut px = pulita.clone();
            segno(&mut px, w, (900, 1800), lungo, colore);
            for level in 0..3 {
                let out = compress(scansione(w, h, &px), &Squeeze { level, strip_meta: true, bw_scans: true }).unwrap();
                let img = only_image(&out);
                assert_eq!((int(&img, b"BitsPerComponent"), int(&img, b"Width")), (4, w as i64), "{nome}, livello {level}");
                let p = punto(&img, 901, 1801);
                assert!((0..3).all(|c| p[c].abs_diff(colore[c]) < 16), "{nome}: {p:?} invece di {colore:?}");
                assert_eq!(punto(&img, 163, 201), [0; 3], "{nome}: il testo resta nero");
                assert_eq!(punto(&img, 50, 50), [255; 3], "{nome}: la carta resta bianca");
                // Pesa come la pagina in bianco e nero, più l'inchiostro.
                assert!(out.len() < nera(level).len() + 10_000, "{nome}: {} contro {}", out.len(), nera(level).len());
            }
        }
    }

    #[test]
    fn due_inchiostri_restano_due() {
        let (w, h, mut px) = pagina_scritta([250, 250, 250]);
        segno(&mut px, w, (300, 1800), 400, [200, 45, 50]);
        segno(&mut px, w, (1200, 1800), 50, [40, 60, 170]);
        let img = only_image(&compress(scansione(w, h, &px), &Squeeze { level: 1, strip_meta: true, bw_scans: true }).unwrap());
        let (rosso, blu) = (punto(&img, 301, 1801), punto(&img, 1201, 1801));
        assert!(rosso[0] > 180 && rosso[2] < 80, "{rosso:?}");
        assert!(blu[2] > 150 && blu[0] < 70, "{blu:?}");
    }

    #[test]
    fn il_solo_testo_va_ancora_a_un_bit() {
        let bit = |w, h, px: &[u8]| int(&only_image(&compress(scansione(w, h, px), &Squeeze { level: 1, strip_meta: true, bw_scans: true }).unwrap()), b"BitsPerComponent");
        let (w, h, px) = pagina_scritta([250, 250, 250]);
        assert_eq!(bit(w, h, &px), 1, "pagina pulita");
        // Aloni leggeri attorno alle lettere: il rosso e il blu dello scanner spostati di un terzo di punto.
        let mut aloni = px.clone();
        for k in (3..px.len() - 3).step_by(3) {
            aloni[k] = ((px[k] as u32 * 9 + px[k - 3] as u32) / 10) as u8;
            aloni[k + 2] = ((px[k + 2] as u32 * 9 + px[k + 5] as u32) / 10) as u8;
        }
        assert_eq!(bit(w, h, &aloni), 1, "aloni dello scanner");
        let (w, h, px) = pagina_scritta([250, 244, 222]);
        assert_eq!(bit(w, h, &px), 1, "carta crema");
        // Una firma nera non ha colori da tenere.
        let (w, h, mut px) = pagina_scritta([250, 250, 250]);
        segno(&mut px, w, (900, 1800), 300, [38, 36, 44]);
        assert_eq!(bit(w, h, &px), 1, "biro nera");
    }

    #[test]
    fn png_predictor_images_are_compressed() {
        // Come img2pdf e le app di scansione: PNG dentro il PDF, Flate con il predittore 15.
        let (w, h) = (2400u32, 3400u32);
        let px = noise(w, h, 3);
        let mut rows = Vec::with_capacity(px.len() + h as usize);
        for r in px.chunks_exact(w as usize * 3) {
            rows.push(0u8);
            rows.extend_from_slice(r);
        }
        let parms = lopdf::dictionary! { "Predictor" => 15, "Colors" => 3, "BitsPerComponent" => 8, "Columns" => w as i64 };
        let st = Stream::new(lopdf::dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => w as i64, "Height" => h as i64, "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8, "Filter" => "FlateDecode", "DecodeParms" => parms }, deflate(&rows));
        let before = st.content.len();
        let out = compress(image_pdf(st, 595, 842), &Squeeze { level: 1, strip_meta: true, bw_scans: true }).unwrap();
        assert!(out.len() < before / 4, "{} non è sotto un quarto di {before}", out.len());
        let img = only_image(&out);
        assert_eq!(img.dict.get(b"Filter").unwrap().as_name().unwrap(), b"DCTDecode");
        assert!(img.dict.get(b"DecodeParms").is_err());
        assert!(int(&img, b"Height") <= 1760, "{}", int(&img, b"Height"));
    }

    #[test]
    fn cmyk_jpegs_keep_their_inks() {
        // Come Photoshop e InDesign: JPEG CMYK con Decode [1 0 1 0 1 0 1 0].
        let (w, h) = (2400u32, 3400u32);
        let px = noise(w, h, 4);
        let mut jpg = Vec::new();
        let mut e = jpeg_encoder::Encoder::new(&mut jpg, 95);
        e.set_sampling_factor(jpeg_encoder::SamplingFactor::R_4_4_4);
        e.encode(&px, w as u16, h as u16, jpeg_encoder::ColorType::Cmyk).unwrap();
        let decode: Vec<Object> = [1, 0, 1, 0, 1, 0, 1, 0].iter().map(|&v| Object::Integer(v)).collect();
        let st = Stream::new(lopdf::dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => w as i64, "Height" => h as i64, "ColorSpace" => "DeviceCMYK", "BitsPerComponent" => 8, "Filter" => "DCTDecode", "Decode" => decode }, jpg);
        let before = st.content.len();
        let out = compress(image_pdf(st, 595, 842), &Squeeze { level: 2, strip_meta: true, bw_scans: true }).unwrap();
        assert!(out.len() < before / 3, "{} non è sotto un terzo di {before}", out.len());
        let img = only_image(&out);
        assert_eq!(img.dict.get(b"ColorSpace").unwrap().as_name().unwrap(), b"DeviceCMYK");
        assert_eq!(img.dict.get(b"Decode").unwrap().as_array().unwrap().len(), 8, "Decode resta");
        let (nw, nh) = (int(&img, b"Width") as u32, int(&img, b"Height") as u32);
        assert!(nh <= 1200, "{nh}");
        // Gli inchiostri restano gli stessi (non girati): la media di ogni canale non si sposta.
        let back = decode_cmyk_jpeg(&img.content, nw, nh).unwrap();
        let orig = decode_cmyk_jpeg(&{
            let mut j = Vec::new();
            let mut e = jpeg_encoder::Encoder::new(&mut j, 95);
            e.set_sampling_factor(jpeg_encoder::SamplingFactor::R_4_4_4);
            e.encode(&px, w as u16, h as u16, jpeg_encoder::ColorType::Cmyk).unwrap();
            j
        }, w, h).unwrap();
        for c in 0..4 {
            let mean = |v: &[u8]| v.iter().skip(c).step_by(4).map(|&x| x as f64).sum::<f64>() / (v.len() / 4) as f64;
            assert!((mean(&back) - mean(&orig)).abs() < 4.0, "canale {c}: {} contro {}", mean(&back), mean(&orig));
        }
    }

    #[test]
    fn indexed_images_are_compressed() {
        let (w, h) = (2400u32, 3400u32);
        let idx: Vec<u8> = noise(w, h, 1);
        let lut: Vec<u8> = (0..=255u8).flat_map(|i| [i, 255 - i, i / 2]).collect();
        let cs = vec![Object::Name(b"Indexed".to_vec()), Object::Name(b"DeviceRGB".to_vec()), Object::Integer(255), Object::String(lut, StringFormat::Hexadecimal)];
        let st = Stream::new(lopdf::dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => w as i64, "Height" => h as i64, "ColorSpace" => cs, "BitsPerComponent" => 8, "Filter" => "FlateDecode" }, deflate(&idx));
        let out = compress(image_pdf(st, 595, 842), &Squeeze { level: 1, strip_meta: true, bw_scans: true }).unwrap();
        let img = only_image(&out);
        // 256 colori: è una foto, diventa un JPEG RGB.
        assert_eq!(img.dict.get(b"ColorSpace").unwrap().as_name().unwrap(), b"DeviceRGB");
        assert!(int(&img, b"Height") <= 1760);
        // 4 colori: è un disegno, resta a tavolozza e senza perdite, solo più piccolo.
        let few: Vec<u8> = idx.iter().map(|v| v % 4).collect();
        let cs = vec![Object::Name(b"Indexed".to_vec()), Object::Name(b"DeviceRGB".to_vec()), Object::Integer(3), Object::String(vec![0, 0, 0, 255, 0, 0, 0, 255, 0, 255, 255, 255], StringFormat::Literal)];
        let st = Stream::new(lopdf::dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => w as i64, "Height" => h as i64, "ColorSpace" => cs, "BitsPerComponent" => 8, "Filter" => "FlateDecode" }, deflate(&few));
        let out = compress(image_pdf(st, 595, 842), &Squeeze { level: 1, strip_meta: true, bw_scans: true }).unwrap();
        let img = only_image(&out);
        assert_eq!(img.dict.get(b"ColorSpace").unwrap().as_array().unwrap().len(), 4, "tavolozza tenuta");
        assert_eq!(img.dict.get(b"Filter").unwrap().as_name().unwrap(), b"FlateDecode");
        let small = img.decompressed_content().unwrap();
        assert!(small.iter().all(|&v| v < 4), "solo indici della tavolozza");
        assert!(int(&img, b"Height") <= 1760);
    }

    #[test]
    fn una_foto_cmyk_senza_perdite_non_esce_in_negativo() {
        // Diretta e a tavolozza: gli inchiostri scritti nel JPEG sono quelli di partenza, letti da un altro lettore.
        let (w, h) = (1200u32, 1700u32);
        let inchiostri = [30u8, 200, 90, 10];
        let sporco = noise(w, h, 1);
        let diretta: Vec<u8> = sporco.iter().flat_map(|v| inchiostri.map(|c| c + v % 16)).collect();
        let lut: Vec<u8> = (0..=255u8).flat_map(|v| inchiostri.map(|c| c + v % 16)).collect();
        let tavolozza = vec![Object::Name(b"Indexed".to_vec()), Object::Name(b"DeviceCMYK".to_vec()), Object::Integer(255), Object::String(lut, StringFormat::Hexadecimal)];
        for (cs, punti) in [(Object::Name(b"DeviceCMYK".to_vec()), diretta), (Object::Array(tavolozza), sporco)] {
            let st = Stream::new(lopdf::dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => w as i64, "Height" => h as i64, "ColorSpace" => cs, "BitsPerComponent" => 8, "Filter" => "FlateDecode" }, deflate(&punti));
            let img = only_image(&compress(image_pdf(st, 595, 842), &Squeeze { level: 2, strip_meta: true, bw_scans: true }).unwrap());
            assert_eq!(img.dict.get(b"Filter").unwrap().as_name().unwrap(), b"DCTDecode");
            let o = zune_core::options::DecoderOptions::default().jpeg_set_out_colorspace(zune_core::colorspace::ColorSpace::CMYK);
            let px = zune_jpeg::JpegDecoder::new_with_options(zune_core::bytestream::ZCursor::new(&img.content), o).decode().unwrap();
            for (c, giusto) in inchiostri.iter().enumerate() {
                let media = px.iter().skip(c).step_by(4).map(|&v| v as f64).sum::<f64>() / (px.len() / 4) as f64;
                assert!((media - *giusto as f64 - 7.5).abs() < 4.0, "canale {c}: {media} invece di {giusto}");
            }
        }
    }

    #[test]
    fn un_jpeg_2000_con_i_valori_girati_resta_com_era() {
        let mut d = lopdf::dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => 8, "Height" => 8, "ColorSpace" => "DeviceGray", "Filter" => "JPXDecode" };
        d.set("Decode", vec![Object::Integer(1), Object::Integer(0)]);
        let st = Stream::new(d, vec![0u8; 5000]);
        let img = only_image(&compress(image_pdf(st.clone(), 595, 842), &Squeeze { level: 2, strip_meta: true, bw_scans: true }).unwrap());
        assert_eq!((img.dict.get(b"Decode").is_ok(), &img.content), (true, &st.content));
    }

    #[test]
    fn una_tavolozza_troppo_corta_non_ferma_la_compressione() {
        // La tavolozza dichiara 101 colori, ma ci sono punti fino a 255: tutto il PDF restava non compresso.
        let (w, h) = (1200u32, 1700u32);
        let idx = noise(w, h, 1);
        assert!(idx.iter().any(|&v| v > 100));
        let lut: Vec<u8> = (0..=100u8).flat_map(|i| [i * 2, 200 - i, 30]).collect();
        let cs = vec![Object::Name(b"Indexed".to_vec()), Object::Name(b"DeviceRGB".to_vec()), Object::Integer(100), Object::String(lut, StringFormat::Hexadecimal)];
        let st = Stream::new(lopdf::dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => w as i64, "Height" => h as i64, "ColorSpace" => cs, "BitsPerComponent" => 8, "Filter" => "FlateDecode" }, deflate(&idx));
        let before = st.content.len();
        let out = compress(image_pdf(st, 595, 842), &Squeeze { level: 2, strip_meta: true, bw_scans: false }).unwrap();
        assert!(out.len() < before);
        assert_eq!(only_image(&out).dict.get(b"Filter").unwrap().as_name().unwrap(), b"DCTDecode");
    }

    #[test]
    fn un_oggetto_numerato_a_miliardi_non_riempie_la_memoria() {
        let mut doc = Document::load_mem(&photo_pdf(40, 40)).unwrap();
        // L'immagine diventa l'oggetto 4.294.967.290, e c'è un rimando a un oggetto che non esiste.
        let lontano: ObjectId = (u32::MAX - 5, 0);
        let img = doc.objects.iter().find(|(_, o)| matches!(o, Object::Stream(s) if s.dict.has(b"Subtype"))).map(|(k, _)| *k).unwrap();
        let o = doc.objects.remove(&img).unwrap();
        doc.objects.insert(lontano, o);
        let nuovo = |r: ObjectId| Some(if r == img { lontano } else { r });
        doc.objects.values_mut().for_each(|o| swap(o, &nuovo));
        doc.catalog_mut().unwrap().set("Outlines", Object::Reference((900_000_000, 0)));
        for out in [save_packed(&doc), compress(doc.clone(), &Squeeze::default()).unwrap()] {
            assert!(out.len() < 20_000, "{}", out.len());
            let back = Document::load_mem(&out).unwrap();
            let page = *back.get_pages().values().next().unwrap();
            assert_eq!(back.get_page_images(page).unwrap()[0].width, 40);
            assert!(back.objects.keys().all(|k| k.0 < 100));
            assert!(back.catalog().unwrap().get(b"Outlines").is_ok_and(|o| o.is_null()) || !back.catalog().unwrap().has(b"Outlines"));
        }
    }

    #[test]
    fn i_colori_gia_mescolati_con_lo_sfondo_restano_come_sono() {
        // SMask con Matte: immagine e trasparenza vanno lette punto per punto, l'immagine non si può ridurre da sola.
        let (w, h) = (1800u32, 2400u32);
        let maschera = |matte: bool| {
            let mut d = lopdf::dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => w as i64, "Height" => h as i64, "ColorSpace" => "DeviceGray", "BitsPerComponent" => 8, "Filter" => "FlateDecode" };
            if matte {
                d.set("Matte", vec![0.into(), 0.into(), 0.into()]);
            }
            Stream::new(d, deflate(&noise(w, h, 1)))
        };
        for matte in [false, true] {
            let st = Stream::new(lopdf::dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => w as i64, "Height" => h as i64, "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8, "Filter" => "FlateDecode" }, deflate(&noise(w, h, 3)));
            let mut doc = image_pdf(st, 595, 842);
            let m = doc.add_object(maschera(matte));
            for o in doc.objects.values_mut() {
                if let Object::Stream(s) = o {
                    if s.dict.get(b"ColorSpace").is_ok_and(|c| c.as_name().ok() == Some(b"DeviceRGB")) {
                        s.dict.set("SMask", m);
                    }
                }
            }
            let out = compress(doc, &Squeeze { level: 2, strip_meta: true, bw_scans: true }).unwrap();
            let back = Document::load_mem(&out).unwrap();
            let larghe: Vec<i64> = back.objects.values().filter_map(|o| o.as_stream().ok()).filter(|s| s.dict.has(b"Width")).map(|s| int(s, b"Width")).collect();
            assert_eq!(larghe.len(), 2);
            assert!(larghe.iter().all(|&l| (l == w as i64) == matte), "matte {matte}: {larghe:?}");
        }
    }

    #[test]
    fn i_jpeg_che_solo_il_pdf_sa_leggere_restano_come_sono() {
        // RGB scritto senza trasformarlo e senza segmento Adobe: lo dice solo `ColorTransform 0`.
        let (w, h) = (1800u32, 2400u32);
        let mut jpg = Vec::new();
        let mut e = jpeg_encoder::Encoder::new(&mut jpg, 90);
        e.set_sampling_factor(jpeg_encoder::SamplingFactor::R_4_4_4);
        e.encode(&noise(w, h, 3), w as u16, h as u16, jpeg_encoder::ColorType::Rgb).unwrap();
        let mut adobe = jpg[..2].to_vec();
        adobe.extend_from_slice(b"\xFF\xEE\0\x0EAdobe\0\x64\0\0\0\0\x01");
        adobe.extend_from_slice(&jpg[2..]);
        assert!(!jpeg_adobe(&jpg) && jpeg_adobe(&adobe));
        for (dati, resta) in [(&jpg, true), (&adobe, false)] {
            let st = Stream::new(lopdf::dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => w as i64, "Height" => h as i64, "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8, "Filter" => "DCTDecode", "DecodeParms" => lopdf::dictionary! { "ColorTransform" => 0 } }, dati.clone());
            let img = only_image(&compress(image_pdf(st, 595, 842), &Squeeze { level: 2, strip_meta: true, bw_scans: true }).unwrap());
            assert_eq!(img.content == *dati, resta);
            assert_eq!(img.dict.has(b"DecodeParms"), resta);
        }
    }

    #[test]
    fn uno_spazio_colore_che_rimanda_a_se_stesso_non_chiude_cedro() {
        let st = Stream::new(lopdf::dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => 100, "Height" => 100, "ColorSpace" => Object::Reference((90, 0)), "BitsPerComponent" => 8 }, vec![7; 30_000]);
        let mut doc = image_pdf(st, 595, 842);
        doc.objects.insert((90, 0), Object::Array(vec![Object::Reference((90, 0))]));
        assert!(compress(doc, &Squeeze::default()).is_ok());
    }

    #[test]
    fn photos_on_huge_pages_are_reduced_too() {
        // Una foto da telefono messa in PDF a 72 dpi: pagina di 3000 × 2000 punti, più di un metro.
        let (w, h) = (3000u32, 2000u32);
        let jpg = crate::imgfmt::jpeg(&noise(w, h, 3), w, h, false, 92, true).unwrap();
        let st = Stream::new(lopdf::dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => w as i64, "Height" => h as i64, "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8, "Filter" => "DCTDecode" }, jpg);
        let before = st.content.len();
        let out = compress(image_pdf(st, w as i64, h as i64), &Squeeze { level: 2, strip_meta: true, bw_scans: true }).unwrap();
        assert!(out.len() < before / 2, "{} non è sotto la metà di {before}", out.len());
        // Conta come un A3: 100 dpi sul lato lungo di 1191 punti, circa 1650 pixel.
        assert!(int(&only_image(&out), b"Width") <= 1700);
    }

    #[test]
    fn bilevel_scans_become_one_bit() {
        let (w, h) = (1700u32, 2400u32);
        let mut raw = vec![255u8; (w * h) as usize];
        for y in (200..2200).step_by(40) {
            for x in 150..1500 {
                for t in 0..6 {
                    raw[((y + t) * w + x) as usize] = 0;
                }
            }
        }
        let mut doc = Document::load_mem(&photo_pdf(10, 10)).unwrap();
        let id = doc.objects.iter().find(|(_, o)| matches!(o, Object::Stream(s) if s.dict.get(b"Subtype").and_then(|t| t.as_name()).ok() == Some(b"Image".as_slice()))).map(|(k, _)| *k).unwrap();
        doc.objects.insert(id, Object::Stream(Stream::new(lopdf::dictionary! { "Type" => "XObject", "Subtype" => "Image", "Width" => w as i64, "Height" => h as i64, "ColorSpace" => "DeviceGray", "BitsPerComponent" => 8 }, raw)));
        let out = compress(doc, &Squeeze { level: 1, strip_meta: false, bw_scans: true }).unwrap();
        let back = Document::load_mem(&out).unwrap();
        let st = back.objects.values().find_map(|o| match o {
            Object::Stream(s) if s.dict.get(b"Subtype").and_then(|t| t.as_name()).ok() == Some(b"Image".as_slice()) => Some(s.clone()),
            _ => None,
        });
        assert_eq!(st.unwrap().dict.get(b"BitsPerComponent").unwrap().as_i64().unwrap(), 1);
        assert!(out.len() < 60_000, "{}", out.len());
    }

    #[test]
    fn packed_save_round_trips_strings_and_names() {
        let mut doc = Document::load_mem(&sample(2)).unwrap();
        let id = doc.add_object(lopdf::dictionary! { "A b" => Object::string_literal("(tonde) \\ e à"), "H" => Object::String(vec![0, 255], StringFormat::Hexadecimal), "R" => 0.25 });
        doc.trailer.set("Extra", id);
        let out = save_packed(&doc);
        let back = Document::load_mem(&out).unwrap();
        assert_eq!(back.get_pages().len(), 2);
        let d = back.get_dictionary(id).unwrap();
        assert_eq!(d.get(b"A b").unwrap().as_str().unwrap(), "(tonde) \\ e à".as_bytes());
        assert_eq!(d.get(b"H").unwrap().as_str().unwrap(), &[0, 255]);
    }
}

