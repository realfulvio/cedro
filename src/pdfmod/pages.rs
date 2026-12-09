//! Le pagine del file in un ordine nuovo: girate, ritagliate, doppie, tolte, vuote o prese da altri PDF.
//! Il piano (`PageRef`, una voce per pagina che esce) si applica in due tempi: prima di tutte le altre modifiche
//! l'ordine (`arrange`: le altre modifiche parlano già delle pagine come escono, ognuna dritta e intera), dopo di
//! loro il giro e il ritaglio (`finish`). Così si modifica il testo anche di una pagina girata, e girare o
//! ritagliare non sposta niente di quello che si è fatto. Gli oggetti del file di partenza tengono il loro numero
//! (i commenti e i campi letti dal file si ritrovano); quelli che arrivano dagli altri PDF prendono numeri nuovi in
//! fondo, sempre gli stessi per lo stesso piano.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use lopdf::{Dictionary, Document, Object, ObjectId, Stream};

use super::geom::Geom;
use super::{PageSize, Rect};

/// Da dove viene una pagina.
#[derive(Clone, Debug, PartialEq)]
pub enum Src {
    /// Una pagina del file aperto (da 0).
    Orig(usize),
    /// Una pagina (da 0) di un altro PDF aggiunto (posto nella lista dei file).
    File(usize, usize),
    /// Una pagina vuota di questa misura (punti).
    Blank(f32, f32),
}

/// Una pagina del file che esce.
#[derive(Clone, Debug, PartialEq)]
pub struct PageRef {
    pub src: Src,
    /// Quarti di giro in senso orario in più rispetto a com'era (0..3).
    pub rot: i32,
    /// Il riquadro che resta, in punti della pagina vista dopo il giro (senza ritaglio); `None` = tutta.
    pub crop: Option<Rect>,
}

impl PageRef {
    pub fn new(src: Src) -> PageRef {
        PageRef { src, rot: 0, crop: None }
    }
}

/// Le pagine del file com'era: una voce per pagina, nell'ordine.
pub fn identity(n: usize) -> Vec<PageRef> {
    (0..n).map(|i| PageRef::new(Src::Orig(i))).collect()
}

/// Quanto è grande una pagina dopo il giro e il ritaglio, sapendo com'è la pagina da cui viene.
pub fn size_of(base: PageSize, r: &PageRef) -> PageSize {
    if let Some(c) = r.crop {
        return PageSize { w: c.w, h: c.h };
    }
    if r.rot.rem_euclid(2) == 1 {
        PageSize { w: base.h, h: base.w }
    } else {
        base
    }
}

/// Un punto di una pagina larga `w` e alta `h` dopo `q` quarti di giro in senso orario: (punto, misura nuova).
pub fn turn_point(p: (f32, f32), w: f32, h: f32, q: i32) -> (f32, f32) {
    match q.rem_euclid(4) {
        1 => (h - p.1, p.0),
        2 => (w - p.0, h - p.1),
        3 => (p.1, w - p.0),
        _ => p,
    }
}

/// Come `turn_point` per un rettangolo.
pub fn turn_rect(r: Rect, w: f32, h: f32, q: i32) -> Rect {
    Rect::between(turn_point((r.x, r.y), w, h, q), turn_point((r.right(), r.bottom()), w, h, q))
}

/// Il passaggio da un punto della pagina com'era (`old`) a com'è (`new`), per la stessa pagina d'origine larga
/// `base` prima di girarla e ritagliarla.
pub fn mover(old: &PageRef, new: &PageRef, base: PageSize) -> impl Fn((f32, f32)) -> (f32, f32) {
    let (o, n) = (old.clone(), new.clone());
    move |p: (f32, f32)| {
        // Dal visto di prima alla pagina d'origine dritta e intera…
        let p = match o.crop {
            Some(c) => (p.0 + c.x, p.1 + c.y),
            None => p,
        };
        let (ow, oh) = if o.rot.rem_euclid(2) == 1 { (base.h, base.w) } else { (base.w, base.h) };
        let p = turn_point(p, ow, oh, -o.rot);
        // …e poi com'è adesso.
        let p = turn_point(p, base.w, base.h, n.rot);
        match n.crop {
            Some(c) => (p.0 - c.x, p.1 - c.y),
            None => p,
        }
    }
}

fn deref<'a>(doc: &'a Document, o: &'a Object) -> &'a Object {
    doc.dereference(o).map(|(_, o)| o).unwrap_or(o)
}

/// Un attributo della pagina, anche se sta nei nodi sopra.
fn inherited(doc: &Document, page: &Dictionary, key: &[u8]) -> Option<Object> {
    let mut node = page.get(b"Parent").ok().and_then(|p| p.as_reference().ok());
    let mut depth = 0;
    while let Some(id) = node {
        if depth > 32 {
            break;
        }
        depth += 1;
        let d = doc.get_dictionary(id).ok()?;
        if let Ok(v) = d.get(key) {
            return Some(v.clone());
        }
        node = d.get(b"Parent").ok().and_then(|p| p.as_reference().ok());
    }
    None
}

/// Porta dentro il dizionario della pagina gli attributi ereditati (risorse, misure, giro): la pagina potrà
/// stare sotto un altro nodo.
fn flatten_page(doc: &mut Document, id: ObjectId) {
    let Ok(d) = doc.get_dictionary(id).cloned() else { return };
    let mut add = Vec::new();
    for key in [b"Resources".as_slice(), b"MediaBox", b"CropBox", b"Rotate"] {
        if d.get(key).is_err() {
            if let Some(v) = inherited(doc, &d, key) {
                add.push((key.to_vec(), v));
            }
        }
    }
    if let Ok(dm) = doc.get_dictionary_mut(id) {
        for (k, v) in add {
            dm.set(k, v);
        }
        if dm.get(b"MediaBox").is_err() {
            dm.set("MediaBox", Object::Array(vec![0.into(), 0.into(), Object::Real(595.28), Object::Real(841.89)]));
        }
    }
}

fn annots_of(doc: &Document, page: ObjectId) -> Vec<ObjectId> {
    let Ok(d) = doc.get_dictionary(page) else { return Vec::new() };
    let Ok(a) = d.get(b"Annots") else { return Vec::new() };
    deref(doc, a).as_array().map(|a| a.iter().filter_map(|x| x.as_reference().ok()).collect()).unwrap_or_default()
}

/// Un altro PDF dentro questo: i suoi oggetti con numeri nuovi; dà le sue pagine (già con gli attributi dentro).
fn absorb(doc: &mut Document, bytes: &[u8]) -> Result<Vec<ObjectId>, String> {
    let mut other = Document::load_mem(bytes).map_err(|e| format!("PDF aggiunto non letto: {e}"))?;
    if other.is_encrypted() {
        return Err("un PDF aggiunto è protetto da una password".into());
    }
    let pages: Vec<ObjectId> = other.get_pages().into_values().collect();
    for p in &pages {
        flatten_page(&mut other, *p);
    }
    let start = doc.max_id + 1;
    other.renumber_objects_with(start);
    let pages: Vec<ObjectId> = other.get_pages().into_values().collect();
    let mut max = doc.max_id;
    for (id, obj) in std::mem::take(&mut other.objects) {
        // Il catalogo e l'albero delle pagine dell'altro file non servono: le pagine passano sotto il nostro.
        let skip = matches!(&obj, Object::Dictionary(d) if matches!(d.get(b"Type").ok().and_then(|t| t.as_name().ok()), Some(b"Catalog" | b"Pages")));
        max = max.max(id.0);
        if !skip {
            doc.objects.insert(id, obj);
        }
    }
    doc.max_id = max;
    Ok(pages)
}

/// Una copia della pagina (con i suoi commenti copiati anche loro): la stessa pagina due volte nel file.
fn clone_page(doc: &mut Document, id: ObjectId) -> Result<ObjectId, String> {
    let mut d = doc.get_dictionary(id).map_err(|e| e.to_string())?.clone();
    let mut annots = Vec::new();
    let new_id = doc.new_object_id();
    for a in annots_of(doc, id) {
        if let Ok(ad) = doc.get_dictionary(a) {
            let mut ad = ad.clone();
            // I campi del modulo restano una volta sola: la copia ne mostra solo l'aspetto.
            if ad.get(b"Subtype").ok().and_then(|s| s.as_name().ok()) == Some(b"Widget") {
                ad.remove(b"Parent");
                ad.remove(b"T");
                ad.remove(b"FT");
                ad.remove(b"V");
                ad.set("F", Object::Integer(4 | 64));
            }
            ad.remove(b"Popup");
            ad.set("P", Object::Reference(new_id));
            annots.push(Object::Reference(doc.add_object(Object::Dictionary(ad))));
        }
    }
    if !annots.is_empty() {
        d.set("Annots", Object::Array(annots));
    } else {
        d.remove(b"Annots");
    }
    doc.objects.insert(new_id, Object::Dictionary(d));
    Ok(new_id)
}

fn blank_page(doc: &mut Document, w: f32, h: f32) -> ObjectId {
    let content = doc.add_object(Stream::new(Dictionary::new(), Vec::new()));
    let mut d = Dictionary::new();
    d.set("Type", Object::Name(b"Page".to_vec()));
    d.set("MediaBox", Object::Array(vec![0.into(), 0.into(), Object::Real(w), Object::Real(h)]));
    d.set("Resources", Object::Dictionary(Dictionary::new()));
    d.set("Contents", Object::Reference(content));
    doc.add_object(Object::Dictionary(d))
}

/// Il primo tempo del piano: le pagine nell'ordine nuovo (doppie, vuote, da altri PDF), dritte e intere.
/// `files` sono i PDF aggiunti (nell'ordine di `Src::File`).
pub fn arrange(doc: &mut Document, files: &[Arc<Vec<u8>>], plan: &[PageRef]) -> Result<(), String> {
    if plan.is_empty() {
        return Err("il file deve avere almeno una pagina".into());
    }
    let orig: Vec<ObjectId> = doc.get_pages().into_values().collect();
    for p in &orig {
        flatten_page(doc, *p);
    }
    // Solo i file che il piano usa davvero (ognuno una volta sola), nell'ordine dei file: numeri sempre uguali.
    let mut loaded: HashMap<usize, Vec<ObjectId>> = HashMap::new();
    let mut wanted: Vec<usize> = plan.iter().filter_map(|r| if let Src::File(fi, _) = r.src { Some(fi) } else { None }).collect();
    wanted.sort_unstable();
    wanted.dedup();
    for fi in wanted {
        let bytes = files.get(fi).ok_or("PDF aggiunto mancante")?;
        loaded.insert(fi, absorb(doc, bytes)?);
    }
    let root = doc.catalog().map_err(|e| e.to_string())?.get(b"Pages").and_then(Object::as_reference).map_err(|_| "il PDF non ha l'albero delle pagine".to_string())?;
    let mut used: HashSet<ObjectId> = HashSet::new();
    let mut kids = Vec::new();
    for r in plan {
        let base = match r.src {
            Src::Orig(i) => *orig.get(i).ok_or_else(|| format!("la pagina {} non c'è", i + 1))?,
            Src::File(fi, i) => *loaded.get(&fi).and_then(|p| p.get(i)).ok_or("pagina del PDF aggiunto mancante")?,
            Src::Blank(w, h) => blank_page(doc, w, h),
        };
        let id = if used.insert(base) { base } else { clone_page(doc, base)? };
        doc.get_dictionary_mut(id).map_err(|e| e.to_string())?.set("Parent", Object::Reference(root));
        kids.push(Object::Reference(id));
    }
    let n = kids.len() as i64;
    let rd = doc.get_dictionary_mut(root).map_err(|e| e.to_string())?;
    rd.set("Kids", Object::Array(kids));
    rd.set("Count", Object::Integer(n));
    Ok(())
}

/// Il secondo tempo del piano, dopo tutte le altre modifiche: il giro e il ritaglio di ogni pagina.
pub fn finish(doc: &mut Document, plan: &[PageRef]) -> Result<(), String> {
    let pages: Vec<ObjectId> = doc.get_pages().into_values().collect();
    for (id, r) in pages.iter().zip(plan) {
        if r.rot.rem_euclid(4) != 0 {
            let d = doc.get_dictionary_mut(*id).map_err(|e| e.to_string())?;
            let old = d.get(b"Rotate").ok().and_then(|o| o.as_i64().ok()).unwrap_or(0);
            d.set("Rotate", Object::Integer((old + 90 * r.rot as i64).rem_euclid(360)));
        }
        if let Some(c) = r.crop {
            let g = Geom::of(doc, *id);
            let b = g.rect_to_file(&c);
            doc.get_dictionary_mut(*id).map_err(|e| e.to_string())?.set("CropBox", Object::Array(b.iter().map(|v| Object::Real(*v)).collect()));
        }
    }
    Ok(())
}

/// Le misure delle pagine di un PDF (come le si vede): per sapere quanto sono grandi quelle aggiunte.
pub fn sizes_of(bytes: &[u8]) -> Result<Vec<PageSize>, String> {
    let doc = Document::load_mem(bytes).map_err(|e| format!("PDF non letto: {e}"))?;
    if doc.is_encrypted() {
        return Err("il PDF è protetto da una password".into());
    }
    let pages: Vec<ObjectId> = doc.get_pages().into_values().collect();
    if pages.is_empty() {
        return Err("il PDF non ha pagine".into());
    }
    Ok(pages
        .iter()
        .map(|p| {
            let g = Geom::of(&doc, *p);
            PageSize { w: g.w, h: g.h }
        })
        .collect())
}

/// «1-3, 5, 8-» → le pagine (da 0) dentro `n`, nell'ordine scritto e senza doppioni.
pub fn parse_ranges(s: &str, n: usize) -> Result<Vec<usize>, String> {
    let mut out = Vec::new();
    // Le pagine già prese: con migliaia di pagine il confronto con tutto l'elenco (a ogni fotogramma
    // del pannello «Estrai») costava milioni di passi.
    let mut prese = vec![false; n];
    for part in s.split([',', ';']).map(str::trim).filter(|p| !p.is_empty()) {
        let (a, b) = match part.split_once('-') {
            Some((a, b)) => (a.trim(), b.trim()),
            None => (part, part),
        };
        let num = |t: &str, def: usize| -> Result<usize, String> {
            if t.is_empty() {
                return Ok(def);
            }
            t.parse::<usize>().map_err(|_| format!("«{part}» non è un numero di pagina"))
        };
        let (a, b) = (num(a, 1)?, num(b, n)?);
        if a == 0 || b == 0 || a > n || b > n {
            return Err(format!("le pagine vanno da 1 a {n}"));
        }
        let (lo, hi) = (a.min(b), a.max(b));
        let iter: Box<dyn Iterator<Item = usize>> = if a <= b { Box::new(lo..=hi) } else { Box::new((lo..=hi).rev()) };
        for p in iter {
            if !std::mem::replace(&mut prese[p - 1], true) {
                out.push(p - 1);
            }
        }
    }
    if out.is_empty() {
        return Err("scrivi le pagine, per esempio «1-2, 5»".into());
    }
    Ok(out)
}

/// Il contrario di `parse_ranges`: le pagine (da 0) in forma breve («1-3, 5»).
pub fn ranges_text(pages: &[usize]) -> String {
    let mut v: Vec<usize> = pages.to_vec();
    v.sort_unstable();
    v.dedup();
    let mut parts: Vec<String> = Vec::new();
    let mut i = 0;
    while i < v.len() {
        let mut j = i;
        while j + 1 < v.len() && v[j + 1] == v[j] + 1 {
            j += 1;
        }
        parts.push(if j > i { format!("{}-{}", v[i] + 1, v[j] + 1) } else { (v[i] + 1).to_string() });
        i = j + 1;
    }
    parts.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges() {
        assert_eq!(parse_ranges("1-3, 5", 6).unwrap(), vec![0, 1, 2, 4]);
        assert_eq!(parse_ranges("4-", 6).unwrap(), vec![3, 4, 5]);
        assert!(parse_ranges("9", 6).is_err());
        // Tante pagine: ognuna una volta sola, senza confronti con tutto l'elenco.
        let t = std::time::Instant::now();
        let tutte = parse_ranges("1-200000, 5, 100000-1", 200_000).unwrap();
        assert_eq!(tutte.len(), 200_000);
        assert!(t.elapsed().as_secs() < 5, "{:?}", t.elapsed());
        assert_eq!(ranges_text(&[0, 1, 2, 4]), "1-3, 5");
    }

    #[test]
    fn turning_back_and_forth() {
        let base = PageSize { w: 600.0, h: 800.0 };
        let a = PageRef::new(Src::Orig(0));
        let b = PageRef { rot: 1, ..a.clone() };
        let go = mover(&a, &b, base);
        let back = mover(&b, &a, base);
        let p = go((100.0, 50.0));
        assert_eq!(p, (750.0, 100.0));
        assert_eq!(back(p), (100.0, 50.0));
        let c = PageRef { crop: Some(Rect::new(10.0, 20.0, 500.0, 700.0)), ..a.clone() };
        assert_eq!(mover(&a, &c, base)((100.0, 50.0)), (90.0, 30.0));
    }
}
