//! «Salva da questo vetrino» di Cedro 4 Labs sul telefono: quello che si vede nel visore a tutto schermo,
//! un'area scelta col dito o la figura con la barra di scala. Le scrive il processo lavoro, perché leggere le
//! tessere di un vetrino da 2 GB non è cosa da fare nel disegno. Una zona che non sta in `MAX_PIXEL` si legge da
//! un livello ridotto (la frase lo dice): il vetrino intero in SVS, OME-TIFF o DICOM WSI resta al computer.

use std::path::Path;

use image::RgbImage;

use crate::qupath::Annotazioni;
use crate::svs::Slide;

/// Quanti pixel al massimo si leggono per volta: 24 milioni sono 72 MB in RGB, il telefono ci sta.
pub const MAX_PIXEL: u64 = 24_000_000;

/// Che cosa si salva.
pub const VISTA: u8 = 0;
pub const AREA: u8 = 1;
pub const FIGURA: u8 = 2;

/// Il formato (la figura anche in PDF).
pub const JPEG: u8 = 0;
pub const PNG: u8 = 1;
pub const PDF: u8 = 2;

/// Le scelte del foglio «Salva da questo vetrino».
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "android-worker", derive(serde::Serialize, serde::Deserialize))]
pub struct Scelte {
    /// `VISTA`, `AREA` (TIFF senza perdite) o `FIGURA` (con la barra di scala).
    pub cosa: u8,
    /// La zona in pixel del livello pieno: x0, y0, x1, y1.
    pub zona: [u32; 4],
    /// `JPEG`, `PNG` o `PDF`.
    pub formato: u8,
    /// Le regioni di QuPath disegnate sopra (le classi sono `Options::qp_classes`).
    pub regioni: bool,
}

/// Il file pronto da scrivere.
pub struct Uscita {
    pub bytes: Vec<u8>,
    pub ext: &'static str,
    /// Come si chiama nel nome del file («vista», «area», «figura»).
    pub nome: &'static str,
    /// Una frase su cosa è stato fatto.
    pub frase: String,
}

/// Il primo livello in cui la zona (in pixel del livello pieno) sta in `MAX_PIXEL`, e la zona in pixel di quel livello.
fn livello_per(s: &Slide, zona: [u32; 4]) -> Result<(usize, [u32; 4], f64), String> {
    let pieno = s.full();
    let x0 = zona[0].min(pieno.width.saturating_sub(1));
    let y0 = zona[1].min(pieno.height.saturating_sub(1));
    let x1 = zona[2].clamp(x0 + 1, pieno.width);
    let y1 = zona[3].clamp(y0 + 1, pieno.height);
    if x1 - x0 < 8 || y1 - y0 < 8 {
        return Err("la zona è troppo piccola".into());
    }
    let mut k = 0;
    while k + 1 < s.levels.len() {
        let r = pieno.width as f64 / s.levels[k].width as f64;
        if ((x1 - x0) as f64 / r) * ((y1 - y0) as f64 / r) <= MAX_PIXEL as f64 {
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
    if (lx1 - lx0) as u64 * (ly1 - ly0) as u64 > MAX_PIXEL * 2 {
        return Err("la zona è troppo grande per il telefono: avvicinati, o usa il computer".into());
    }
    Ok((k, [lx0, ly0, lx1, ly1], rx))
}

/// I micrometri «tondi» più vicini a `um`, scelti perché la barra stia tra il 12 e il 28 % della larghezza.
fn tondo(um_px: f64, larghezza: u32) -> (f64, u32) {
    const LISTA: [f64; 16] = [1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0, 20000.0, 50000.0, 100000.0];
    let voglio = larghezza as f64 * 0.2;
    let um = LISTA.iter().copied().min_by(|a, b| ((a / um_px) - voglio).abs().total_cmp(&((b / um_px) - voglio).abs())).unwrap_or(100.0);
    (um, (um / um_px).round().max(2.0) as u32)
}

/// «200 µm», «1 mm».
pub fn scritta_scala(um: f64) -> String {
    if um >= 1000.0 {
        let mm = um / 1000.0;
        format!("{} mm", if mm.fract() == 0.0 { format!("{mm:.0}") } else { format!("{mm}").replace('.', ",") })
    } else {
        format!("{um:.0} µm")
    }
}

/// La barra di scala in basso a sinistra: una targa chiara con la barra scura e la misura, come nel visore.
fn barra_scala(img: &mut RgbImage, um_px: f64) -> Option<String> {
    use resvg::usvg;
    let (w, h) = img.dimensions();
    let (um, lunga) = tondo(um_px, w);
    let testo = scritta_scala(um);
    let u = (w.min(h) as f32 * 0.03).clamp(9.0, 140.0);
    let pad = u * 0.55;
    let corpo = u * 0.95;
    let tw = testo.chars().count() as f32 * corpo * 0.62;
    let bw = (lunga as f32).max(tw);
    let (tot_w, tot_h) = ((bw + 2.0 * pad).ceil(), (pad + corpo * 1.25 + u * 0.35 + u * 0.6 + pad).ceil());
    if tot_w + u * 1.4 > w as f32 || tot_h + u * 1.4 > h as f32 {
        return None;
    }
    let by = pad + corpo * 1.25 + u * 0.35 + u * 0.6;
    let esc = testo.replace('&', "&amp;").replace('<', "&lt;");
    let grosso = (u * 0.2).max(2.0);
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{tw}\" height=\"{th}\"><rect width=\"{tw}\" height=\"{th}\" rx=\"{r:.1}\" fill=\"#FFFFFF\" fill-opacity=\"0.85\"/>\
<text x=\"{pad:.1}\" y=\"{ty:.1}\" font-family=\"Figtree\" font-weight=\"700\" font-size=\"{corpo:.1}\" fill=\"#2A1F36\">{esc}</text>\
<rect x=\"{pad:.1}\" y=\"{by:.1}\" width=\"{bl}\" height=\"{grosso:.1}\" fill=\"#2A1F36\"/>\
<rect x=\"{pad:.1}\" y=\"{y2:.1}\" width=\"{grosso:.1}\" height=\"{alto:.1}\" fill=\"#2A1F36\"/>\
<rect x=\"{x3:.1}\" y=\"{y2:.1}\" width=\"{grosso:.1}\" height=\"{alto:.1}\" fill=\"#2A1F36\"/></svg>",
        tw = tot_w,
        th = tot_h,
        r = u * 0.3,
        ty = pad + corpo,
        by = by,
        bl = lunga,
        y2 = by - u * 0.3,
        alto = u * 0.7,
        x3 = pad + lunga as f32 - grosso,
    );
    let resolvers = usvg::Resolvers { font: crate::figura::caratteri_svg(), ..Default::default() };
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default(), &resolvers).ok()?;
    let mut pm = resvg::tiny_skia::Pixmap::new(tot_w as u32, tot_h as u32)?;
    resvg::render(&tree, resvg::tiny_skia::Transform::identity(), &mut pm.as_mut());
    let (x0, y0) = ((u * 0.9) as u32, h - tot_h as u32 - (u * 0.9) as u32);
    for (i, p) in pm.pixels().iter().enumerate() {
        let a = u32::from(p.alpha());
        let (x, y) = (x0 + i as u32 % pm.width(), y0 + i as u32 / pm.width());
        if a == 0 || x >= w || y >= h {
            continue;
        }
        let d = img.get_pixel_mut(x, y);
        let s = [p.red(), p.green(), p.blue()];
        for k in 0..3 {
            d[k] = (u32::from(s[k]) + u32::from(d[k]) * (255 - a) / 255).min(255) as u8;
        }
    }
    Some(testo)
}

fn png(img: &RgbImage) -> Result<Vec<u8>, String> {
    use image::ImageEncoder;
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new_with_quality(&mut out, image::codecs::png::CompressionType::Fast, image::codecs::png::FilterType::Adaptive)
        .write_image(img.as_raw(), img.width(), img.height(), image::ExtendedColorType::Rgb8)
        .map_err(|e| e.to_string())?;
    Ok(out)
}

/// Legge la zona, disegna le regioni e la scala, e la scrive nel formato scelto.
pub fn prepara(path: &Path, s: &Scelte, regioni: Option<&Annotazioni>) -> Result<Uscita, String> {
    let slide = Slide::open(path)?;
    let (k, z, rid) = livello_per(&slide, s.zona)?;
    let mut img = slide.read_region(path, k, z[0], z[1], z[2] - z[0], z[3] - z[1])?;
    crate::progress::report(0.6);
    let l = &slide.levels[k];
    let pieno = slide.full();
    let ry = pieno.height as f64 / l.height as f64;
    let mpp = slide.mpp.filter(|m| *m > 0.0).map(|m| m as f64 * rid);
    let mut fatto: Vec<String> = Vec::new();
    if s.regioni {
        match regioni.filter(|a| !a.oggetti.is_empty()) {
            Some(a) => {
                crate::qupath::disegna(&mut img, a, rid, (z[0] as f64 * rid, z[1] as f64 * ry));
                fatto.push(format!("con {}", crate::qupath::frase(a)));
            }
            None => fatto.push("senza regioni di QuPath (nessuna trovata)".into()),
        }
    }
    let (w, h) = img.dimensions();
    let mut nome = "vista";
    if s.cosa == FIGURA {
        nome = "figura";
        match mpp.and_then(|m| barra_scala(&mut img, m)) {
            Some(t) => fatto.push(format!("barra di scala {t}")),
            None => fatto.push("senza barra di scala: il file non dice la risoluzione".into()),
        }
    }
    let (bytes, ext) = match (s.cosa, s.formato) {
        (AREA, _) => {
            nome = "area";
            (crate::qupath::tiff(&img, mpp)?, "tif")
        }
        (_, PNG) => (png(&img)?, "png"),
        (_, PDF) => (crate::pdf::pdf_from_jpeg(&crate::imgfmt::jpeg(img.as_raw(), w, h, false, 95, false)?, w, h, &[]), "pdf"),
        _ => (crate::imgfmt::jpeg(img.as_raw(), w, h, false, 92, false)?, "jpg"),
    };
    let mut frase = format!("{w}×{h} px");
    if let Some(m) = mpp {
        frase.push_str(&format!(" a {} µm/px", format!("{m:.3}").trim_end_matches('0').trim_end_matches('.').replace('.', ",")));
    }
    if rid > 1.01 {
        frase.push_str(" · da un livello ridotto: la zona è troppo grande per la piena risoluzione");
    }
    for f in fatto {
        frase.push_str(" · ");
        frase.push_str(&f);
    }
    Ok(Uscita { bytes, ext, nome, frase })
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn la_scala_sceglie_misure_tonde() {
        // 0,5 µm per pixel, immagine larga 1000: 200 px sono 100 µm.
        let (um, px) = tondo(0.5, 1000);
        assert_eq!((um as u32, px), (100, 200));
        assert_eq!(scritta_scala(100.0), "100 µm");
        assert_eq!(scritta_scala(2000.0), "2 mm");
        assert_eq!(scritta_scala(2500.0), "2,5 mm");
    }

    #[test]
    fn la_barra_si_disegna_in_basso_a_sinistra() {
        let mut img = RgbImage::from_pixel(800, 600, image::Rgb([200, 120, 160]));
        let t = barra_scala(&mut img, 0.5).expect("la barra ci sta");
        assert!(t.ends_with("µm"));
        // In basso a sinistra c'è la targa chiara con la barra scura; in alto a destra la foto è com'era.
        let chiari = (0..200).flat_map(|x| (480..600).map(move |y| (x, y))).filter(|&(x, y)| img.get_pixel(x, y).0.iter().all(|&v| v > 215)).count();
        let scuri = (0..300).flat_map(|x| (480..600).map(move |y| (x, y))).filter(|&(x, y)| img.get_pixel(x, y).0.iter().all(|&v| v < 80)).count();
        assert!(chiari > 500 && scuri > 100, "chiari {chiari} scuri {scuri}");
        assert_eq!(img.get_pixel(780, 20).0, [200, 120, 160]);
        // Un'immagine minuscola non ha posto per la targa.
        let mut piccola = RgbImage::from_pixel(60, 40, image::Rgb([1, 2, 3]));
        assert!(barra_scala(&mut piccola, 0.5).is_none());
    }

    #[test]
    fn salva_una_vista_di_un_vetrino() {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/svs/cmu1-pezzo.svs");
        if !p.exists() {
            return;
        }
        let s = Slide::open(&p).unwrap();
        let (w, h) = (s.full().width, s.full().height);
        let zona = [0, 0, w.min(400), h.min(300)];
        let o = prepara(&p, &Scelte { cosa: FIGURA, zona, formato: PNG, regioni: false }, None).unwrap();
        assert_eq!((o.ext, o.nome), ("png", "figura"));
        let img = image::load_from_memory(&o.bytes).unwrap();
        assert_eq!((img.width(), img.height()), (zona[2], zona[3]));
        let o = prepara(&p, &Scelte { cosa: AREA, zona, formato: JPEG, regioni: false }, None).unwrap();
        assert_eq!((o.ext, o.nome), ("tif", "area"));
        let o = prepara(&p, &Scelte { cosa: FIGURA, zona, formato: PDF, regioni: false }, None).unwrap();
        assert!(o.bytes.starts_with(b"%PDF"));
        // Una zona minuscola non si salva.
        assert!(prepara(&p, &Scelte { cosa: VISTA, zona: [5, 5, 9, 9], formato: JPEG, regioni: false }, None).is_err());
    }
}
