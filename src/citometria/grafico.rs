//! I grafici della citometria: il dot plot a densità e l'istogramma. La densità si calcola una volta
//! sola qui e la usano sia la finestra (che ci disegna sopra assi e gate) sia l'esportazione in SVG e PNG.

use super::{Asse, Fcs, Gate};
use base64::Engine;

/// I colori della densità: dal blu dei pochi eventi al rosso dei tanti (come FlowJo e FACSDiva).
const SCALA: [[u8; 3]; 5] = [[38, 52, 150], [40, 150, 220], [60, 200, 110], [245, 220, 50], [230, 50, 40]];

pub fn colore_densita(t: f32) -> [u8; 3] {
    let t = t.clamp(0.0, 1.0) * (SCALA.len() - 1) as f32;
    let i = (t.floor() as usize).min(SCALA.len() - 2);
    let k = t - i as f32;
    let a = SCALA[i];
    let b = SCALA[i + 1];
    [0, 1, 2].map(|j| (a[j] as f32 + (b[j] as f32 - a[j] as f32) * k).round() as u8)
}

/// La densità del dot plot: un'immagine `lato`×`lato` RGBA (trasparente dove non ci sono eventi), la riga 0 in alto.
pub fn densita(f: &Fcs, px: usize, py: usize, ax: &Asse, ay: &Asse, scelti: Option<&[bool]>, lato: usize) -> Vec<u8> {
    let mut conta = vec![0u32; lato * lato];
    let mut max = 0u32;
    for e in 0..f.eventi {
        if scelti.is_some_and(|s| !s[e]) {
            continue;
        }
        let a = ax.pos(f.v(e, px) as f64);
        let b = ay.pos(f.v(e, py) as f64);
        if !(-0.02..=1.0).contains(&a) || !(-0.02..=1.0).contains(&b) {
            continue;
        }
        // Gli eventi appena sotto lo zero (scala log) restano sul bordo, come negli altri programmi.
        let i = ((a.max(0.0) * lato as f64) as usize).min(lato - 1);
        let j = ((b.max(0.0) * lato as f64) as usize).min(lato - 1);
        let c = &mut conta[(lato - 1 - j) * lato + i];
        *c += 1;
        max = max.max(*c);
    }
    let lm = ((max + 1) as f32).ln().max(1e-6);
    let mut out = vec![0u8; lato * lato * 4];
    for (k, &c) in conta.iter().enumerate() {
        if c == 0 {
            continue;
        }
        let col = colore_densita(((c + 1) as f32).ln() / lm);
        out[k * 4..k * 4 + 3].copy_from_slice(&col);
        out[k * 4 + 3] = 255;
    }
    out
}

/// L'istogramma di un parametro: `barre` conteggi sull'asse 0..1.
pub fn istogramma(f: &Fcs, p: usize, ax: &Asse, scelti: Option<&[bool]>, barre: usize) -> Vec<u32> {
    let mut h = vec![0u32; barre];
    for e in 0..f.eventi {
        if scelti.is_some_and(|s| !s[e]) {
            continue;
        }
        let a = ax.pos(f.v(e, p) as f64);
        if !(-0.02..=1.0).contains(&a) {
            continue;
        }
        h[((a.max(0.0) * barre as f64) as usize).min(barre - 1)] += 1;
    }
    h
}

pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn png_rgba(w: usize, h: usize, rgba: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w as u32, h as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        if let Ok(mut wr) = enc.write_header() {
            let _ = wr.write_image_data(rgba);
        }
    }
    out
}

/// Il dot plot in SVG: densità (come immagine dentro l'SVG), assi con le tacche, i gate con la percentuale.
pub fn svg_dot(f: &Fcs, px: usize, py: usize, ax: &Asse, ay: &Asse, gate: &[Gate], dentro: &[Vec<bool>], scelti: Option<&[bool]>, titolo: &str) -> String {
    let (w, h) = (900.0, 760.0);
    let (l, t, pw, ph) = (96.0, 56.0, 770.0, 610.0);
    let lato = 256;
    let img = densita(f, px, py, ax, ay, scelti, lato);
    let b64 = base64::engine::general_purpose::STANDARD.encode(png_rgba(lato, lato, &img));
    let mut s = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\" font-family=\"Figtree, Arial, sans-serif\">\n<rect width=\"{w}\" height=\"{h}\" fill=\"#FFFFFF\"/>\n");
    s += &format!("<text x=\"{l}\" y=\"34\" font-size=\"22\" font-weight=\"700\" fill=\"#30213E\">{}</text>\n", esc(titolo));
    s += &format!("<image x=\"{l}\" y=\"{t}\" width=\"{pw}\" height=\"{ph}\" preserveAspectRatio=\"none\" style=\"image-rendering:pixelated\" xlink:href=\"data:image/png;base64,{b64}\"/>\n");
    s += &format!("<rect x=\"{l}\" y=\"{t}\" width=\"{pw}\" height=\"{ph}\" fill=\"none\" stroke=\"#30213E\" stroke-width=\"1.5\"/>\n");
    for (pos, et) in ax.tacche() {
        if !(-0.001..=1.001).contains(&pos) {
            continue;
        }
        let x = l + pos * pw;
        s += &format!("<line x1=\"{x:.1}\" y1=\"{}\" x2=\"{x:.1}\" y2=\"{}\" stroke=\"#30213E\"/><text x=\"{x:.1}\" y=\"{}\" font-size=\"15\" text-anchor=\"middle\" fill=\"#4A3D5C\">{}</text>\n", t + ph, t + ph + 7.0, t + ph + 26.0, esc(&et));
    }
    for (pos, et) in ay.tacche() {
        if !(-0.001..=1.001).contains(&pos) {
            continue;
        }
        let y = t + ph - pos * ph;
        s += &format!("<line x1=\"{}\" y1=\"{y:.1}\" x2=\"{l}\" y2=\"{y:.1}\" stroke=\"#30213E\"/><text x=\"{}\" y=\"{:.1}\" font-size=\"15\" text-anchor=\"end\" fill=\"#4A3D5C\">{}</text>\n", l - 7.0, l - 11.0, y + 5.0, esc(&et));
    }
    s += &format!("<text x=\"{:.1}\" y=\"{}\" font-size=\"17\" font-weight=\"700\" text-anchor=\"middle\" fill=\"#30213E\">{}</text>\n", l + pw / 2.0, h - 22.0, esc(&f.parametri[px].etichetta()));
    s += &format!("<text transform=\"translate(28 {:.1}) rotate(-90)\" font-size=\"17\" font-weight=\"700\" text-anchor=\"middle\" fill=\"#30213E\">{}</text>\n", t + ph / 2.0, esc(&f.parametri[py].etichetta()));
    let totale = scelti.map(|s| s.iter().filter(|&&b| b).count()).unwrap_or(f.eventi).max(1);
    for (i, g) in gate.iter().enumerate() {
        if g.px != px || g.py != py {
            continue;
        }
        let (a0, a1) = (ax.pos(g.x0).clamp(0.0, 1.0), ax.pos(g.x1).clamp(0.0, 1.0));
        let (b0, b1) = (ay.pos(g.y0).clamp(0.0, 1.0), ay.pos(g.y1).clamp(0.0, 1.0));
        let (x, y) = (l + a0 * pw, t + ph - b1 * ph);
        let (gw, gh) = ((a1 - a0) * pw, (b1 - b0) * ph);
        let n = dentro.get(i).map(|v| v.iter().filter(|&&b| b).count()).unwrap_or(0);
        let et = format!("{}  {}", g.nome, percento(n, totale));
        s += &format!("<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{gw:.1}\" height=\"{gh:.1}\" fill=\"none\" stroke=\"#4350C8\" stroke-width=\"3\"/>\n");
        let ly = if y > t + 30.0 { y - 28.0 } else { y + gh + 3.0 };
        let lw = 12.0 + 9.0 * et.chars().count() as f64;
        s += &format!("<rect x=\"{x:.1}\" y=\"{ly:.1}\" width=\"{lw:.1}\" height=\"25\" fill=\"#4350C8\"/><text x=\"{:.1}\" y=\"{:.1}\" font-size=\"15\" font-weight=\"700\" fill=\"#FFFFFF\">{}</text>\n", x + 6.0, ly + 18.0, esc(&et));
    }
    s += "</svg>\n";
    s
}

/// «37,7 %».
pub fn percento(n: usize, tot: usize) -> String {
    format!("{:.1} %", 100.0 * n as f64 / tot.max(1) as f64).replace('.', ",")
}

/// Un SVG disegnato con Figtree, ingrandito di `scala`.
pub fn pixmap_da_svg(svg: &str, scala: f32) -> Result<resvg::tiny_skia::Pixmap, String> {
    let tree = albero(svg)?;
    let size = tree.size();
    let (w, h) = ((size.width() * scala).round().max(1.0) as u32, (size.height() * scala).round().max(1.0) as u32);
    let mut pm = resvg::tiny_skia::Pixmap::new(w, h).ok_or_else(|| "pixmap".to_string())?;
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scala, scala), &mut pm.as_mut());
    Ok(pm)
}

/// L'SVG letto, con Figtree.
fn albero(svg: &str) -> Result<resvg::usvg::Tree, String> {
    use resvg::usvg;
    static R: std::sync::OnceLock<usvg::FontdbResolver> = std::sync::OnceLock::new();
    let font = R.get_or_init(|| {
        usvg::FontdbResolver::new(|| {
            let mut db = usvg::fontdb::Database::new();
            db.load_font_data(include_bytes!("../../assets/fonts/Figtree-Regular.ttf").to_vec());
            db.load_font_data(include_bytes!("../../assets/fonts/Figtree-Bold.ttf").to_vec());
            db
        })
    });
    let resolvers = usvg::Resolvers { font, ..Default::default() };
    usvg::Tree::from_str(svg, &usvg::Options::default(), &resolvers).map_err(|e| e.to_string())
}

/// Le scritte dell'SVG, con il riquadro che occupano nell'immagine fatta da `pixmap_da_svg` con la stessa
/// scala: nei PDF fatti di pagine disegnate diventano testo invisibile, che si seleziona e si cerca.
/// Le scritte girate (i titoli degli assi verticali) restano solo disegnate.
pub fn testi_da_svg(svg: &str, scala: f32) -> Result<Vec<crate::ocr::Line>, String> {
    fn giro(g: &resvg::usvg::Group, scala: f32, out: &mut Vec<crate::ocr::Line>) {
        for n in g.children() {
            match n {
                resvg::usvg::Node::Group(g) => giro(g, scala, out),
                resvg::usvg::Node::Text(t) => {
                    let m = t.abs_transform();
                    if m.kx.abs() > 0.01 || m.ky.abs() > 0.01 {
                        continue;
                    }
                    let text: String = t.chunks().iter().map(|c| c.text()).collect::<Vec<_>>().join(" ");
                    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
                    let r = t.abs_bounding_box();
                    if text.is_empty() || r.width() <= 0.0 || r.height() <= 0.0 {
                        continue;
                    }
                    out.push(crate::ocr::Line { text, words: Vec::new(), x: r.x() * scala, y: r.y() * scala, w: r.width() * scala, h: r.height() * scala });
                }
                _ => {}
            }
        }
    }
    let tree = albero(svg)?;
    let mut out = Vec::new();
    giro(tree.root(), scala, &mut out);
    Ok(out)
}

/// Un SVG trasformato in PNG, con Figtree: il doppio dei punti, così va bene anche stampato.
pub fn png_da_svg(svg: &str) -> Result<Vec<u8>, String> {
    pixmap_da_svg(svg, 2.0)?.encode_png().map_err(|e| e.to_string())
}
