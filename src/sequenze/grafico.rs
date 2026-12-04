//! Il cromatogramma: le quattro tracce, le basi sopra i picchi, la qualità a barre e le estremità
//! tagliate in grigio. Lo stesso disegno va nel PDF; la finestra disegna il suo con gli stessi colori.

use super::{Sanger, BASI};
use crate::citometria::grafico::{esc, pixmap_da_svg};

/// I colori delle basi come li usano tutti i programmi dei sequenziatori: A verde, C blu, G nero, T rosso.
pub const COLORI: [[u8; 3]; 4] = [[30, 154, 60], [47, 95, 208], [31, 31, 31], [214, 49, 43]];

/// Il colore di una base (grigio per N e i codici IUPAC).
pub fn colore_base(c: u8) -> [u8; 3] {
    match BASI.iter().position(|&b| b == c.to_ascii_uppercase()) {
        Some(i) => COLORI[i],
        None => [128, 120, 140],
    }
}

fn hex(c: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

/// Dove comincia (in campioni) la zona della base `i`: a metà fra il suo picco e quello prima.
pub fn bordo(s: &Sanger, i: usize) -> f64 {
    let n = s.picchi.len();
    if n == 0 {
        return 0.0;
    }
    if i == 0 {
        let p0 = s.picchi[0] as f64;
        let passo = if n > 1 { (s.picchi[1] as f64 - p0).max(1.0) } else { 10.0 };
        return (p0 - passo / 2.0).max(0.0);
    }
    if i >= n {
        let pl = s.picchi[n - 1] as f64;
        let passo = if n > 1 { (pl - s.picchi[n - 2] as f64).max(1.0) } else { 10.0 };
        return (pl + passo / 2.0).min(s.campioni().max(1) as f64);
    }
    (s.picchi[i - 1] as f64 + s.picchi[i] as f64) / 2.0
}

/// Il segnale più alto delle tracce nel tratto buono, per la scala verticale (si tagliano i picchi
/// isolati: conta il 99,5° percentile dei picchi chiamati, come fanno i visori).
pub fn altezza(s: &Sanger, taglio: (usize, usize)) -> f64 {
    let mut v: Vec<u16> = Vec::new();
    let (a, b) = if taglio.1 > taglio.0 { taglio } else { (0, s.picchi.len()) };
    for i in a..b.min(s.picchi.len()) {
        let p = s.picchi[i] as usize;
        let m = (0..4).filter_map(|k| s.tracce[k].get(p).copied()).max().unwrap_or(0);
        v.push(m);
    }
    if v.is_empty() {
        return s.tracce.iter().flat_map(|t| t.iter().copied()).max().unwrap_or(1).max(1) as f64;
    }
    v.sort_unstable();
    let k = ((v.len() as f64 * 0.995) as usize).min(v.len() - 1);
    (v[k] as f64 * 1.08).max(1.0)
}

/// Basi per riga nel PDF.
const PER_RIGA: usize = 100;
/// Righe per pagina nel PDF.
const RIGHE: usize = 4;

/// Le pagine del cromatogramma in SVG (A4 orizzontale, 2 unità per punto). `taglio` è il tratto
/// buono (le basi fuori vanno in grigio), `info` le righe sotto il titolo.
pub fn pagine_svg(s: &Sanger, taglio: (usize, usize), titolo: &str, info: &[String]) -> Vec<String> {
    let (w, h) = (1684.0, 1190.0);
    let (l, r) = (70.0, 1630.0);
    let pw = r - l;
    let alto = altezza(s, taglio);
    let n = s.basi.len().max(1);
    let righe = n.div_ceil(PER_RIGA);
    let pagine = righe.div_ceil(RIGHE).max(1);
    let mut out = Vec::new();
    for pg in 0..pagine {
        let mut v = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\" font-family=\"Figtree, Arial, sans-serif\">\n<rect width=\"{w}\" height=\"{h}\" fill=\"#FFFFFF\"/>\n");
        let mut y0 = 60.0;
        if pg == 0 {
            v += &format!("<text x=\"{l}\" y=\"62\" font-size=\"30\" font-weight=\"700\" fill=\"#30213E\">{}</text>\n", esc(titolo));
            for (k, riga) in info.iter().enumerate() {
                v += &format!("<text x=\"{l}\" y=\"{}\" font-size=\"18\" fill=\"#4A3D5C\">{}</text>\n", 94 + k * 26, esc(riga));
            }
            y0 = 94.0 + info.len() as f64 * 26.0;
            // La legenda delle basi.
            let mut x = r - 4.0 * 70.0;
            for k in 0..4 {
                v += &format!("<rect x=\"{x}\" y=\"48\" width=\"16\" height=\"16\" fill=\"{}\"/><text x=\"{}\" y=\"62\" font-size=\"18\" font-weight=\"700\" fill=\"{}\">{}</text>\n", hex(COLORI[k]), x + 22.0, hex(COLORI[k]), BASI[k] as char);
                x += 70.0;
            }
        }
        let alto_riga = (h - 50.0 - y0) / RIGHE as f64;
        for rr in 0..RIGHE {
            let riga = pg * RIGHE + rr;
            if riga >= righe {
                break;
            }
            let a = riga * PER_RIGA;
            let b = ((riga + 1) * PER_RIGA).min(s.basi.len());
            let top = y0 + rr as f64 * alto_riga + 8.0;
            v += &riga_svg(s, taglio, a, b, l, pw, top, alto_riga - 18.0, alto);
        }
        v += &format!("<text x=\"{r}\" y=\"{}\" font-size=\"16\" text-anchor=\"end\" fill=\"#7A6E88\">{} / {}</text>\n", h - 22.0, pg + 1, pagine);
        v += "</svg>\n";
        out.push(v);
    }
    out
}

/// Una riga del cromatogramma: dall'alto la qualità a barre, i numeri, le basi, le tracce.
#[allow(clippy::too_many_arguments)]
fn riga_svg(s: &Sanger, taglio: (usize, usize), a: usize, b: usize, l: f64, pw: f64, top: f64, alto: f64, scala: f64) -> String {
    let mut v = String::new();
    let s0 = bordo(s, a);
    let s1 = bordo(s, b).max(s0 + 1.0);
    // La larghezza è quella di PER_RIGA basi: l'ultima riga, più corta, non si allarga.
    let passo_medio = (s1 - s0) / (b - a).max(1) as f64;
    let largo = passo_medio * PER_RIGA as f64;
    let x = |c: f64| l + (c - s0) / largo * pw;
    let hq = 34.0;
    let hn = 18.0;
    let hb = 22.0;
    let tt = top + hq + hn + hb + 4.0;
    let ht = (alto - hq - hn - hb - 4.0).max(40.0);
    let fondo = tt + ht;
    // Le estremità tagliate in grigio.
    if taglio.1 > taglio.0 {
        let grigi = [(0usize, taglio.0), (taglio.1, s.basi.len())];
        for (ga, gb) in grigi {
            let (ga, gb) = (ga.max(a), gb.min(b));
            if gb > ga {
                let (xa, xb) = (x(bordo(s, ga)), x(bordo(s, gb)));
                v += &format!("<rect x=\"{xa:.1}\" y=\"{top:.1}\" width=\"{:.1}\" height=\"{:.1}\" fill=\"#ECE8F1\"/>\n", xb - xa, fondo - top);
            }
        }
    }
    // La qualità: barre alte fino a Q60, la linea di Q20.
    if s.ha_qualita {
        let q20 = top + hq - hq * 20.0 / 60.0;
        for i in a..b {
            let q = *s.qualita.get(i).unwrap_or(&0) as f64;
            let (xa, xb) = (x(bordo(s, i)), x(bordo(s, i + 1)));
            let hh = hq * q.min(60.0) / 60.0;
            let col = if q >= 20.0 { "#8C96F0" } else { "#E0A3A0" };
            v += &format!("<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{hh:.1}\" fill=\"{col}\"/>\n", xa + 0.6, top + hq - hh, (xb - xa - 1.2).max(0.5));
        }
        v += &format!("<line x1=\"{l}\" y1=\"{q20:.1}\" x2=\"{:.1}\" y2=\"{q20:.1}\" stroke=\"#4350C8\" stroke-width=\"0.8\" stroke-dasharray=\"4 3\"/>\n", l + pw);
    }
    // I numeri ogni 10 basi e le basi.
    for i in a..b {
        let Some(&p) = s.picchi.get(i) else { break };
        let xp = x(p as f64);
        if (i + 1) % 10 == 0 {
            v += &format!("<text x=\"{xp:.1}\" y=\"{:.1}\" font-size=\"13\" text-anchor=\"middle\" fill=\"#7A6E88\">{}</text>\n", top + hq + hn - 3.0, i + 1);
        }
        let c = s.basi[i];
        v += &format!("<text x=\"{xp:.1}\" y=\"{:.1}\" font-size=\"16\" font-weight=\"700\" text-anchor=\"middle\" fill=\"{}\">{}</text>\n", top + hq + hn + hb - 4.0, hex(colore_base(c)), c as char);
    }
    // Le tracce.
    let c0 = s0.floor().max(0.0) as usize;
    let c1 = (s1.ceil() as usize).min(s.campioni());
    for k in 0..4 {
        let t = &s.tracce[k];
        if t.is_empty() || c0 >= c1 {
            continue;
        }
        let mut pts = String::with_capacity((c1 - c0) * 14);
        for c in c0..c1.min(t.len()) {
            let y = fondo - (t[c] as f64 / scala).min(1.0) * ht;
            pts += &format!("{:.1},{:.1} ", x(c as f64), y);
        }
        v += &format!("<polyline points=\"{pts}\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.3\" stroke-linejoin=\"round\"/>\n", hex(COLORI[k]));
    }
    v += &format!("<line x1=\"{l}\" y1=\"{fondo:.1}\" x2=\"{:.1}\" y2=\"{fondo:.1}\" stroke=\"#C9C1D3\"/>\n", x(s1));
    v
}

/// Il cromatogramma in PDF: le pagine dell'SVG, a 150 punti per pollice.
pub fn pdf(s: &Sanger, taglio: (usize, usize), titolo: &str, info: &[String]) -> Result<Vec<u8>, String> {
    let mut pagine = Vec::new();
    for svg in pagine_svg(s, taglio, titolo, info) {
        // 1684 unità sono 842 punti: 150/72 × 842 / 1684 ≈ 1,04.
        let pm = pixmap_da_svg(&svg, 1.04)?;
        let (w, h) = (pm.width(), pm.height());
        let rgb: Vec<u8> = pm.data().chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
        let img = image::RgbImage::from_raw(w, h, rgb).ok_or_else(|| "immagine".to_string())?;
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 88).encode_image(&img).map_err(|e| e.to_string())?;
        pagine.push((jpeg, w, h));
    }
    Ok(crate::pdf::pdf_from_jpegs(&pagine))
}
