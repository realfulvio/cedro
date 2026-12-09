//! «Foto per il quaderno» di Cedro 4 Labs sul telefono: la foto di un gel, di una piastra o di un vetrino
//! girata a quarti di giro, ritagliata, con caso e data scritti in una fascia in basso. Senza ritocchi la
//! foto non si ricomprime: si tolgono solo i dati nascosti (GPS compreso) come «Togli GPS e dati nascosti».

use std::path::Path;

use image::RgbImage;

/// Le scelte della foto.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "android-worker", derive(serde::Serialize, serde::Deserialize))]
pub struct Scelte {
    /// Quarti di giro in senso orario (0-3).
    pub quarti: u8,
    /// Il ritaglio in millesimi della foto già girata: x0, y0, x1, y1.
    pub ritaglio: Option<[u16; 4]>,
    /// Il testo della fascia in basso (vuoto = nessuna fascia).
    pub scritta: String,
    /// Togli GPS, fotocamera, data e gli altri dati nascosti.
    pub togli_gps: bool,
    /// Che cosa è («gel», «piastra», «vetrino», «foto»): va nel nome del file.
    pub tipo: String,
}

impl Default for Scelte {
    fn default() -> Self {
        Scelte { quarti: 0, ritaglio: None, scritta: String::new(), togli_gps: true, tipo: String::new() }
    }
}

impl Scelte {
    /// La foto cambia nei pixel (e quindi si ricomprime).
    pub fn ritocca(&self) -> bool {
        self.quarti % 4 != 0 || self.ritaglio.is_some_and(|r| r != [0, 0, 1000, 1000]) || !self.scritta.trim().is_empty()
    }
}

/// Il JPEG pronto e una frase su cosa è stato fatto.
pub fn prepara(path: &Path, s: &Scelte) -> Result<(Vec<u8>, String), String> {
    let b = crate::input_file::read(path).map_err(|e| e.to_string())?;
    let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let jpeg = crate::imgfmt::sniff(&b) == Some("jpg") || matches!(ext.as_str(), "jpg" | "jpeg");
    if !s.ritocca() && jpeg {
        if !s.togli_gps {
            return Ok((b, "foto originale".into()));
        }
        return match crate::pulisci::pulisci("jpg", &b) {
            Some(Ok((pulita, tolto))) => {
                let f = tolto.frase();
                Ok((pulita, if f.is_empty() { "nessun dato nascosto".into() } else { format!("tolti: {f}") }))
            }
            Some(Err(e)) => Err(e),
            None => Ok((b, "foto originale".into())),
        };
    }
    // Ritocchi (o una foto non JPEG): si gira, si ritaglia, si scrive e si salva in JPEG, senza dati nascosti.
    let mut img = crate::imgfmt::open(path, true, None)?.to_rgb8();
    img = match s.quarti % 4 {
        1 => image::imageops::rotate90(&img),
        2 => image::imageops::rotate180(&img),
        3 => image::imageops::rotate270(&img),
        _ => img,
    };
    let mut fatto: Vec<&str> = Vec::new();
    if s.quarti % 4 != 0 {
        fatto.push("girata");
    }
    if let Some(r) = s.ritaglio.filter(|r| *r != [0, 0, 1000, 1000]) {
        let (w, h) = img.dimensions();
        let px = |v: u16, l: u32| ((v.min(1000) as u64 * l as u64) / 1000) as u32;
        let (x0, x1) = (px(r[0].min(r[2]), w), px(r[0].max(r[2]), w));
        let (y0, y1) = (px(r[1].min(r[3]), h), px(r[1].max(r[3]), h));
        if x1 > x0 + 8 && y1 > y0 + 8 {
            img = image::imageops::crop_imm(&img, x0, y0, x1 - x0, y1 - y0).to_image();
            fatto.push("ritagliata");
        }
    }
    if !s.scritta.trim().is_empty() {
        fascia(&mut img, s.scritta.trim());
        fatto.push("con caso e data");
    }
    let (w, h) = img.dimensions();
    let out = crate::imgfmt::jpeg(img.as_raw(), w, h, false, 92, false)?;
    fatto.push("senza dati nascosti");
    Ok((out, fatto.join(", ")))
}

/// L'etichetta scura in basso a sinistra con il testo bianco (Figtree grassetto), come nel mirino del telefono.
fn fascia(img: &mut RgbImage, testo: &str) {
    use resvg::usvg;
    let (w, h) = img.dimensions();
    let alta = ((h.min(w) as f32) * 0.055).clamp(22.0, 360.0).round() as u32;
    let corpo = alta as f32 * 0.56;
    let margine = (alta as f32 * 0.45).round();
    let esc = testo.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let opt = usvg::Options::default();
    let resolvers = usvg::Resolvers { font: crate::figura::caratteri_svg(), ..Default::default() };
    // Prima il solo testo, per sapere quanto è largo; poi il riquadro della misura giusta.
    let testo_svg = |largo: f32, riquadro: bool| {
        let r = if riquadro { format!("<rect x=\"0\" y=\"0\" width=\"{largo:.1}\" height=\"{alta}\" rx=\"{:.1}\" fill=\"#000000\" fill-opacity=\"0.6\"/>", alta as f32 * 0.22) } else { String::new() };
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{alta}\">{r}<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"Figtree\" font-weight=\"700\" font-size=\"{corpo:.1}\" fill=\"#FFFFFF\">{esc}</text></svg>",
            alta as f32 * 0.32,
            alta as f32 * 0.7
        )
    };
    let disegna = |svg: &str| -> Option<resvg::tiny_skia::Pixmap> {
        let tree = usvg::Tree::from_str(svg, &opt, &resolvers).ok()?;
        let mut pm = resvg::tiny_skia::Pixmap::new(w, alta)?;
        resvg::render(&tree, resvg::tiny_skia::Transform::identity(), &mut pm.as_mut());
        Some(pm)
    };
    let Some(solo) = disegna(&testo_svg(0.0, false)) else { return };
    let destra = solo.pixels().iter().enumerate().filter(|(_, p)| p.alpha() > 0).map(|(i, _)| i as u32 % w).max().unwrap_or(0);
    let largo = (destra as f32 + alta as f32 * 0.32).min(w as f32 - margine);
    let Some(pm) = disegna(&testo_svg(largo, true)) else { return };
    if alta + margine as u32 > h {
        return;
    }
    let (x0, y0) = (margine as u32, h - alta - margine as u32);
    for (i, p) in pm.pixels().iter().enumerate() {
        let a = u32::from(p.alpha());
        let (x, y) = (x0 + i as u32 % w, y0 + i as u32 / w);
        if a == 0 || x >= w {
            continue;
        }
        let d = img.get_pixel_mut(x, y);
        // Alfa premoltiplicata: colore + fondo × (1 − alfa).
        let s = [p.red(), p.green(), p.blue()];
        for k in 0..3 {
            d[k] = (u32::from(s[k]) + u32::from(d[k]) * (255 - a) / 255).min(255) as u8;
        }
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    fn foto(dir: &Path) -> std::path::PathBuf {
        let img = RgbImage::from_fn(400, 300, |x, y| image::Rgb([(x % 256) as u8, (y % 256) as u8, 120]));
        let p = dir.join("gel.jpg");
        std::fs::write(&p, crate::imgfmt::jpeg(img.as_raw(), 400, 300, false, 90, false).unwrap()).unwrap();
        p
    }

    #[test]
    fn gira_ritaglia_e_scrive() {
        let dir = std::env::temp_dir().join(format!("cedro-quaderno-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = foto(&dir);
        // Senza ritocchi non si ricomprime.
        let (b, _) = prepara(&p, &Scelte::default()).unwrap();
        assert!(b.starts_with(&[0xFF, 0xD8]));
        let s = Scelte { quarti: 1, ritaglio: Some([0, 0, 1000, 500]), scritta: "IST-04471 · 08/12/2026 · gel 1".into(), ..Default::default() };
        let (b, frase) = prepara(&p, &s).unwrap();
        let img = image::load_from_memory(&b).unwrap().to_rgb8();
        if let Ok(d) = std::env::var("CEDRO_QUADERNO_PNG") {
            img.save(d).unwrap();
        }
        // Girata (300 × 400), poi tenuta la metà di sopra (300 × 200).
        assert_eq!(img.dimensions(), (300, 200));
        assert!(frase.contains("girata") && frase.contains("ritagliata") && frase.contains("caso"), "{frase}");
        // L'etichetta in basso a sinistra scurisce la foto e ha il testo chiaro; sopra la foto resta uguale.
        let senza = image::load_from_memory(&prepara(&p, &Scelte { scritta: String::new(), ..s.clone() }).unwrap().0).unwrap().to_rgb8();
        let luma = |i: &RgbImage, x0: u32, y0: u32| -> u32 { (x0..x0 + 120).flat_map(|x| (y0..y0 + 12).map(move |y| (x, y))).map(|(x, y)| i.get_pixel(x, y).0.iter().map(|&v| v as u32).sum::<u32>()).sum() };
        assert!(luma(&img, 12, 172) < luma(&senza, 12, 172) * 8 / 10, "etichetta non scura");
        assert!(luma(&img, 12, 20).abs_diff(luma(&senza, 12, 20)) < luma(&senza, 12, 20) / 20, "la foto sopra è cambiata");
        let chiari = (12..190).flat_map(|x| (170..196).map(move |y| (x, y))).filter(|&(x, y)| img.get_pixel(x, y).0.iter().all(|&v| v > 200)).count();
        assert!(chiari > 20, "testo {chiari}");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn azione_del_motore() {
        // Dal telefono arriva come lavoro «quaderno» su una foto: esce il JPEG col tipo nel nome.
        let dir = std::env::temp_dir().join(format!("cedro-quaderno-az-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = foto(&dir);
        let out = dir.join("uscita");
        std::fs::create_dir_all(&out).unwrap();
        let opts = crate::Options { quaderno: Scelte { quarti: 2, tipo: "gel".into(), ..Default::default() }, ..Default::default() };
        let o = crate::engine::perform_with(&p, "quaderno", 90, Some(&out), &opts).unwrap();
        assert_eq!(o.path.file_name().unwrap().to_string_lossy(), "gel_gel.jpg");
        let img = image::open(&o.path).unwrap();
        assert_eq!((img.width(), img.height()), (400, 300));
        std::fs::remove_dir_all(&dir).ok();
    }
}
