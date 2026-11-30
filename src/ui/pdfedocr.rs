//! I lavori lunghi dell'editor dei PDF che guardano i pixel delle pagine: l'OCR parola per parola, le scansioni
//! storte da raddrizzare e ripulire, dove sta il contenuto (per togliere i margini), i caratteri del file e i file
//! che escono da «Estrai» e «Dividi». Girano nel thread dell'editor (`pdfedwork`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use image::{DynamicImage, GrayImage, RgbImage};

use super::pdfedwork::{Export, FontRow, OcrWord, SplitBy};
use crate::engine::Exists;
use crate::pdfmod::Rect;

/// Sotto questa fiducia (0-100) una parola dell'OCR si segna da controllare.
pub const UNSURE: f32 = 70.0;

/// Una pagina disegnata a `dpi` (con il lato lungo al massimo `max` pixel): immagine e pixel per punto.
fn render(bytes: &[u8], page: usize, dpi: f32, max: f32) -> Result<(DynamicImage, f32), String> {
    use hayro::hayro_interpret::InterpreterSettings;
    use hayro::hayro_syntax::Pdf;
    use hayro::vello_cpu::color::palette::css::WHITE;
    use hayro::{PixmapSettings, RenderCache, RenderSettings};

    let pdf = Pdf::new(bytes.to_vec()).map_err(|e| format!("PDF non disegnato: {e:?}"))?;
    let pages = pdf.pages();
    let p = pages.get(page).ok_or("pagina che non c'è")?;
    let (w, h) = p.render_dimensions();
    let scale = (dpi / 72.0).min(max / w.max(h).max(1.0));
    let pixmap = PixmapSettings { x_scale: scale, y_scale: scale, bg_color: WHITE };
    let rendered = hayro::render(p, &RenderCache::new(), &InterpreterSettings::default(), &RenderSettings::default(), &pixmap);
    let img = crate::ocr::pixmap_image(rendered)?;
    let per_pt = img.width() as f32 / w.max(1.0);
    Ok((img, per_pt))
}

/// Quanto è dubbia una parola quando l'OCR non dà la sua fiducia: lettere e cifre mescolate a caso, segni in mezzo
/// alle lettere, maiuscole dentro la parola.
fn guess_sure(text: &str) -> f32 {
    let t = text.trim_matches(|c: char| ".,;:!?\"'«»()[]".contains(c));
    if t.is_empty() {
        return 90.0;
    }
    // I pallini e i trattini degli elenchi: non c'è niente da controllare.
    if t.chars().all(|c| "•·▪▫◦‣∙●○■□►▸–—-*".contains(c)) {
        return 95.0;
    }
    let letters = t.chars().filter(|c| c.is_alphabetic()).count();
    let digits = t.chars().filter(|c| c.is_ascii_digit()).count();
    let odd = t.chars().filter(|c| !c.is_alphanumeric() && !"-'/.,%€&@°".contains(*c)).count();
    let inner_caps = t.chars().skip(1).filter(|c| c.is_uppercase()).count();
    let all_caps = t.chars().filter(|c| c.is_alphabetic()).all(|c| c.is_uppercase());
    let mut sure: f32 = 95.0;
    if letters > 0 && digits > 0 && letters + digits >= 3 && !(digits >= letters * 2) {
        // «1O», «I5», «c0n»: cifre dove ci vanno lettere (codici come «A4» o «2a» sono corti e restano buoni).
        if t.chars().any(|c| matches!(c, '0' | '1' | '5' | '8')) && letters >= 2 {
            sure -= 35.0;
        }
    }
    if odd > 0 {
        sure -= 30.0 * odd as f32;
    }
    if inner_caps > 0 && !all_caps {
        sure -= 30.0;
    }
    if t.chars().count() == 1 && !t.chars().all(|c| c.is_alphanumeric()) {
        sure -= 40.0;
    }
    sure.clamp(5.0, 99.0)
}

/// L'OCR di una pagina (da 0): le parole in punti della pagina dritta, con quanto sono sicure. `rot` = i quarti di
/// giro con cui la pagina uscirà: si legge girata così (una scansione messa di traverso si legge dritta).
pub fn read_page(bytes: &[u8], page: usize, langs: &[String], fast: bool, rot: i32) -> Result<Vec<OcrWord>, String> {
    let (img, per_pt) = render(bytes, page, if fast { 200.0 } else { 300.0 }, 4200.0)?;
    let (bw, bh) = (img.width() as f32 / per_pt, img.height() as f32 / per_pt);
    let q = rot.rem_euclid(4);
    let img = match q {
        1 => img.rotate90(),
        2 => img.rotate180(),
        3 => img.rotate270(),
        _ => img,
    };
    let (vw, vh) = if q % 2 == 1 { (bh, bw) } else { (bw, bh) };
    let clear = crate::ocrscan::enhance(&img);
    let words = crate::ocr::image_words(&clear, langs)?;
    Ok(words
        .into_iter()
        .filter(|w| w.w > 0.0 && w.h > 0.0 && !w.text.trim().is_empty())
        .map(|w| {
            let guess = guess_sure(&w.text);
            let sure = if w.conf >= 0.0 { w.conf.min(guess + 10.0) } else { guess };
            let r = Rect::new(w.x / per_pt, w.y / per_pt, w.w / per_pt, w.h / per_pt);
            let rect = if q == 0 { r } else { crate::pdfmod::pages::turn_rect(r, vw, vh, -q) };
            OcrWord { rect, text: w.text, sure }
        })
        .collect())
}

/// Quanti pixel scuri ci sono (su 1000) in un'immagine grigia.
fn ink(gray: &GrayImage) -> f32 {
    let dark = gray.pixels().filter(|p| p.0[0] < 160).count();
    dark as f32 * 1000.0 / (gray.width() * gray.height()).max(1) as f32
}

/// Le pagine che sono scansioni (un'immagine sola, senza testo vero) e quanto sono storte, in gradi.
pub fn inspect(bytes: &[u8]) -> Vec<(usize, f32)> {
    let Ok(texts) = crate::pdfmod::read_all_texts(bytes) else { return Vec::new() };
    let mut out = Vec::new();
    for (page, tp) in texts.iter().enumerate().take(400) {
        let scan = tp.words.is_empty() || tp.blocks.iter().any(|b| b.why == crate::pdfmod::text::Why::Scan);
        if !scan {
            continue;
        }
        let Ok((img, _)) = render(bytes, page, 110.0, 1300.0) else { continue };
        let gray = img.to_luma8();
        if ink(&gray) < 2.0 {
            continue;
        }
        out.push((page, crate::ocrscan::skew_angle(&gray)));
    }
    out
}

/// Toglie i bordi neri che lascia lo scanner: le file e le colonne quasi tutte scure attaccate al bordo.
fn clear_borders(img: &mut RgbImage) {
    let (w, h) = img.dimensions();
    let dark = |p: &image::Rgb<u8>| (p.0[0] as u32 + p.0[1] as u32 + p.0[2] as u32) < 3 * 110;
    let row_dark = |img: &RgbImage, y: u32| (0..w).filter(|x| dark(img.get_pixel(*x, y))).count() as f32 / w as f32 > 0.5;
    let col_dark = |img: &RgbImage, x: u32| (0..h).filter(|y| dark(img.get_pixel(x, *y))).count() as f32 / h as f32 > 0.5;
    let white = image::Rgb([255u8, 255, 255]);
    let max_y = h / 10;
    let max_x = w / 10;
    let mut top = 0;
    while top < max_y && row_dark(img, top) {
        top += 1;
    }
    let mut bottom = 0;
    while bottom < max_y && row_dark(img, h - 1 - bottom) {
        bottom += 1;
    }
    let mut left = 0;
    while left < max_x && col_dark(img, left) {
        left += 1;
    }
    let mut right = 0;
    while right < max_x && col_dark(img, w - 1 - right) {
        right += 1;
    }
    // Un filo in più: l'orlo del bordo è grigio.
    let pad = |n: u32| if n > 0 { n + 3 } else { 0 };
    let (top, bottom, left, right) = (pad(top), pad(bottom), pad(left), pad(right));
    for y in 0..h {
        for x in 0..w {
            if y < top || y + bottom >= h || x < left || x + right >= w {
                img.put_pixel(x, y, white);
            }
        }
    }
}

/// Toglie i puntini isolati (polvere, graffi): gruppi scuri di pochi pixel senza vicini.
fn clear_spots(img: &mut RgbImage) {
    let (w, h) = img.dimensions();
    let gray: Vec<bool> = img.pixels().map(|p| (p.0[0] as u32 + p.0[1] as u32 + p.0[2] as u32) < 3 * 140).collect();
    let mut seen = vec![false; gray.len()];
    let white = image::Rgb([255u8, 255, 255]);
    let mut stack = Vec::new();
    let mut blob = Vec::new();
    for start in 0..gray.len() {
        if !gray[start] || seen[start] {
            continue;
        }
        blob.clear();
        stack.push(start);
        seen[start] = true;
        while let Some(i) = stack.pop() {
            blob.push(i);
            let (x, y) = ((i as u32 % w) as i64, (i as u32 / w) as i64);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= w as i64 || ny >= h as i64 {
                        continue;
                    }
                    let j = (ny as u32 * w + nx as u32) as usize;
                    if gray[j] && !seen[j] {
                        seen[j] = true;
                        stack.push(j);
                    }
                }
            }
        }
        if blob.len() <= 6 {
            // Un puntino: lontano da altro inchiostro (un punto di una «i» ha una lettera sotto, a pochi pixel).
            let (x0, y0) = ((blob[0] as u32 % w) as i64, (blob[0] as u32 / w) as i64);
            let mut near = false;
            'n: for dy in -6i64..=6 {
                for dx in -6i64..=6 {
                    let (nx, ny) = (x0 + dx, y0 + dy);
                    if nx < 0 || ny < 0 || nx >= w as i64 || ny >= h as i64 {
                        continue;
                    }
                    let j = (ny as u32 * w + nx as u32) as usize;
                    if gray[j] && !blob.contains(&j) {
                        near = true;
                        break 'n;
                    }
                }
            }
            if !near {
                for &i in &blob {
                    img.put_pixel(i as u32 % w, i as u32 / w, white);
                }
            }
        }
    }
}

/// Le scansioni raddrizzate e, a scelta, senza bordi neri e puntini: per ogni pagina il riquadro (tutta la
/// pagina), il JPEG e le sue misure in pixel.
pub fn clean_pages(bytes: &[u8], pages: &[usize], borders: bool, spots: bool) -> Result<Vec<(usize, Rect, Arc<Vec<u8>>, u32, u32)>, String> {
    let mut out = Vec::new();
    for &page in pages {
        let (img, per_pt) = render(bytes, page, 200.0, 3400.0)?;
        let straight = crate::ocrscan::deskew(&img);
        let mut rgb = straight.to_rgb8();
        if borders {
            clear_borders(&mut rgb);
        }
        if spots {
            clear_spots(&mut rgb);
        }
        let (w, h) = rgb.dimensions();
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 82)
            .encode_image(&DynamicImage::ImageRgb8(rgb))
            .map_err(|e| format!("pagina {}: JPEG non scritto: {e}", page + 1))?;
        out.push((page, Rect::new(0.0, 0.0, w as f32 / per_pt, h as f32 / per_pt), Arc::new(jpeg), w, h));
    }
    Ok(out)
}

/// Dove sta il contenuto di ogni pagina (in punti della pagina vista), con un po' di respiro attorno.
pub fn content_boxes(bytes: &[u8], pages: &[usize]) -> Vec<(usize, Rect)> {
    let mut out = Vec::new();
    for &page in pages {
        let Ok((img, per_pt)) = render(bytes, page, 72.0, 1200.0) else { continue };
        let gray = img.to_luma8();
        let (w, h) = gray.dimensions();
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
        for (x, y, p) in gray.enumerate_pixels() {
            if p.0[0] < 235 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
        if x1 <= x0 || y1 <= y0 {
            continue;
        }
        let (pw, ph) = (w as f32 / per_pt, h as f32 / per_pt);
        let r = Rect::new(x0 as f32 / per_pt, y0 as f32 / per_pt, (x1 - x0 + 1) as f32 / per_pt, (y1 - y0 + 1) as f32 / per_pt).inflate(8.0);
        let x = r.x.max(0.0);
        let y = r.y.max(0.0);
        out.push((page, Rect::new(x, y, (r.right().min(pw) - x).max(1.0), (r.bottom().min(ph) - y).max(1.0))));
    }
    out
}

/// I caratteri del file: nome, pagine dove compaiono e se sono incorporati.
pub fn fonts_of(bytes: &[u8]) -> Vec<FontRow> {
    let Ok(doc) = lopdf::Document::load_mem(bytes) else { return Vec::new() };
    let mut rows: BTreeMap<String, FontRow> = BTreeMap::new();
    for (i, (_, id)) in doc.get_pages().into_iter().enumerate() {
        let Ok(fonts) = doc.get_page_fonts(id) else { continue };
        // Le risorse si ereditano dal ramo: conta solo i caratteri che la pagina usa davvero.
        let content = doc.get_page_content(id);
        let used = |key: &[u8]| {
            let mut tag = b"/".to_vec();
            tag.extend_from_slice(key);
            content.windows(tag.len()).any(|w| w == tag.as_slice())
        };
        for (key, dict) in fonts {
            if !used(&key) {
                continue;
            }
            let raw = dict.get(b"BaseFont").ok().and_then(|o| o.as_name().ok()).map(|n| String::from_utf8_lossy(n).into_owned()).unwrap_or_default();
            let info = crate::pdfmod::fonts::load(&doc, dict, &key, None);
            let name = if info.base.is_empty() { "(senza nome)".to_string() } else { info.base.clone() };
            let subset = raw.len() > 7 && raw.as_bytes()[6] == b'+';
            let embedded = if !info.embedded { 0 } else if subset { 1 } else { 2 };
            let row = rows.entry(name.clone()).or_insert(FontRow { name, pages: Vec::new(), embedded });
            row.embedded = row.embedded.max(embedded);
            if !row.pages.contains(&i) {
                row.pages.push(i);
            }
        }
    }
    let mut out: Vec<FontRow> = rows.into_values().collect();
    out.sort_by(|a, b| b.pages.len().cmp(&a.pages.len()).then(a.name.cmp(&b.name)));
    out
}

/// Vero se la pagina è bianca: niente testo e quasi niente inchiostro.
fn blank(bytes: &[u8], page: usize, has_text: bool) -> bool {
    if has_text {
        return false;
    }
    match render(bytes, page, 40.0, 500.0) {
        Ok((img, _)) => ink(&img.to_luma8()) < 0.4,
        Err(_) => false,
    }
}

/// I gruppi di pagine (da 0) e il pezzo di nome di ciascun file.
fn groups(bytes: &[u8], doc: &lopdf::Document, how: &Export) -> Result<Vec<(Vec<usize>, String)>, String> {
    let n = doc.get_pages().len();
    let num = |k: usize, of: usize| if of >= 100 { format!("{k:03}") } else if of >= 10 { format!("{k:02}") } else { k.to_string() };
    Ok(match how {
        Export::Pages { pages, each: true, .. } => pages.iter().map(|p| (vec![*p], format!("p{}", num(p + 1, n)))).collect(),
        Export::Pages { pages, .. } => {
            let mut sorted = pages.clone();
            sorted.sort_unstable();
            vec![(pages.clone(), format!("pagine {}", crate::pdfmod::pages::ranges_text(&sorted)))]
        }
        Export::Split(SplitBy::Every(k)) => {
            let k = (*k).max(1);
            let chunks: Vec<Vec<usize>> = (0..n).collect::<Vec<_>>().chunks(k).map(|c| c.to_vec()).collect();
            let total = chunks.len();
            chunks.into_iter().enumerate().map(|(i, c)| (c, num(i + 1, total))).collect()
        }
        Export::Split(SplitBy::Bookmarks) => {
            let groups = crate::pdfpages::groups(&crate::pdfpages::Plan::Bookmarks, n as u32, Some(doc))?;
            let total = groups.len();
            groups
                .into_iter()
                .enumerate()
                .map(|(i, g)| {
                    let title = g.title.map(|t| format!(" {}", crate::pdfpages::safe_name(&t))).unwrap_or_default();
                    (g.pages.iter().map(|p| *p as usize - 1).collect(), format!("{}{title}", num(i + 1, total)))
                })
                .collect()
        }
        Export::Split(SplitBy::Blank) => {
            let texts = crate::pdfmod::read_all_texts(bytes).unwrap_or_default();
            let mut out: Vec<Vec<usize>> = vec![Vec::new()];
            for p in 0..n {
                let has_text = texts.get(p).is_some_and(|t| !t.words.is_empty());
                if blank(bytes, p, has_text) {
                    if out.last().is_some_and(|g| !g.is_empty()) {
                        out.push(Vec::new());
                    }
                } else if let Some(g) = out.last_mut() {
                    g.push(p);
                }
            }
            out.retain(|g| !g.is_empty());
            if out.len() < 2 {
                return Err("non ho trovato pagine bianche in mezzo al documento: non c'è niente da dividere".into());
            }
            let total = out.len();
            out.into_iter().enumerate().map(|(i, g)| (g, num(i + 1, total))).collect()
        }
        Export::Split(SplitBy::Size(mb)) => {
            // Quanto pesa ogni pagina da sola (con le sue immagini e i suoi caratteri): i gruppi si riempiono fino al limite.
            let limit = (*mb).max(1) as usize * 1024 * 1024;
            let s = crate::pdfpages::Settings { file_bookmarks: false, keep_bookmarks: false, keep_info: true, ..Default::default() };
            let mut out: Vec<Vec<usize>> = Vec::new();
            let mut size = 0usize;
            for p in 0..n {
                let one = crate::pdfpages::build(&[crate::pdfpages::Part { doc, pages: vec![p as u32 + 1], title: String::new() }], &s)?.len();
                if out.is_empty() || size + one > limit && !out.last().is_some_and(|g| g.is_empty()) {
                    out.push(Vec::new());
                    size = 0;
                }
                size += one;
                if let Some(g) = out.last_mut() {
                    g.push(p);
                }
            }
            let total = out.len();
            out.into_iter().enumerate().map(|(i, g)| (g, num(i + 1, total))).collect()
        }
    })
}

/// Scrive i file di «Estrai» e «Dividi» accanto all'originale (o nella cartella scelta): «nome-p03.pdf»,
/// «nome-01.pdf»… `free` dice che nome usare se il file c'è già (`None` = saltarlo).
pub fn export(bytes: &[u8], how: &Export, source: &Path, dir: Option<&Path>, _exists: Exists, free: &dyn Fn(&Path) -> Option<PathBuf>) -> Result<Vec<PathBuf>, String> {
    let doc = crate::pdfpages::open(bytes, None)?;
    let stem = source.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "documento".into());
    let dir = dir.map(Path::to_path_buf).or_else(|| source.parent().map(Path::to_path_buf)).unwrap_or_default();
    let s = crate::pdfpages::Settings { file_bookmarks: false, keep_bookmarks: true, keep_forms: true, duplex_blank: false, keep_info: true };
    let mut out = Vec::new();
    for (pages, tag) in groups(bytes, &doc, how)? {
        if pages.is_empty() {
            continue;
        }
        let built = crate::pdfpages::build(&[crate::pdfpages::Part { doc: &doc, pages: pages.iter().map(|p| *p as u32 + 1).collect(), title: String::new() }], &s)?;
        let first = dir.join(format!("{stem}-{tag}.pdf"));
        let Some(target) = free(&first) else { continue };
        super::pdfedwork::write_atomic(&target, &built)?;
        out.push(target);
    }
    if out.is_empty() {
        return Err("nessun file scritto".into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dubious_words() {
        assert!(guess_sure("Comune") > UNSURE);
        assert!(guess_sure("Bondeno,") > UNSURE);
        assert!(guess_sure("A4") > UNSURE);
        assert!(guess_sure("2026") > UNSURE);
        assert!(guess_sure("c0mune") < UNSURE);
        assert!(guess_sure("pr§to") < UNSURE);
        assert!(guess_sure("doCumento") < UNSURE);
        assert!(guess_sure("•") > UNSURE);
        assert!(guess_sure("–") > UNSURE);
    }
}
