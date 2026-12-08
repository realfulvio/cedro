//! Le schermate di Cedro 4 Labs sul telefono («da banco»), in PNG, sul computer:
//! `cargo run -p cedro-android --example vista_banco -- [cartella-uscita]` (dalla radice del repository).
//! Si fabbricano un FCS (tre popolazioni, cinque parametri) e un SCF finti, poi si disegnano le schermate.
use std::path::{Path, PathBuf};

use cedro::ui::gfx::{Fonts, GlyphCache, Painter};
use cedro::ui::theme::ThemeId;
use cedro_android::ui::banco::cito::CitAz;
use cedro_android::ui::banco::detta::{DetAz, Fase};
use cedro_android::ui::banco::foto::FotAz;
use cedro_android::ui::banco::vet::VetAz;
use cedro_android::ui::banco::BanAz;
use cedro_android::ui::App;

fn foto(app: &mut App, tema: ThemeId, out: &Path, nome: &str) {
    let (w, h) = (392.0, 800.0);
    let scala = 2.75;
    let mut cache = GlyphCache::new();
    let mut p = Painter::new((w * scala) as u32, (h * scala) as u32, scala, Fonts::for_theme(tema), &mut cache);
    app.disegna(&mut p, w, h);
    p.save_png(&out.join(format!("{nome}.png"))).unwrap();
    println!("{nome}");
}

/// Un generatore piccolo e ripetibile.
struct Caso(u64);
impl Caso {
    fn u(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    fn n(&mut self) -> f64 {
        let (a, b) = (self.u().max(1e-12), self.u());
        (-2.0 * a.ln()).sqrt() * (std::f64::consts::TAU * b).cos()
    }
}

fn fcs_finto(path: &Path) {
    let nomi = [("FSC-A", ""), ("SSC-A", ""), ("FL1-A", "CD3"), ("FL2-A", "CD4"), ("FL3-A", "CD8")];
    let eventi = 20_000;
    let mut r = Caso(0x9E37_79B9_7F4A_7C15);
    let mut d = Vec::with_capacity(eventi * nomi.len() * 4);
    for i in 0..eventi {
        // Linfociti CD4 (45 %), CD8 (30 %), detriti negativi (25 %).
        let tipo = if i % 20 < 9 { 0 } else if i % 20 < 15 { 1 } else { 2 };
        let fsc = match tipo { 2 => 30_000.0 + 12_000.0 * r.n(), _ => 90_000.0 + 15_000.0 * r.n() };
        let ssc = match tipo { 2 => 15_000.0 + 8_000.0 * r.n(), _ => 40_000.0 + 10_000.0 * r.n() };
        let lg = |r: &mut Caso, m: f64, s: f64| 10f64.powf(m + s * r.n());
        let (cd3, cd4, cd8) = match tipo {
            0 => (lg(&mut r, 3.9, 0.18), lg(&mut r, 3.6, 0.2), lg(&mut r, 1.6, 0.3)),
            1 => (lg(&mut r, 3.8, 0.18), lg(&mut r, 1.7, 0.3), lg(&mut r, 3.5, 0.2)),
            _ => (lg(&mut r, 1.5, 0.35), lg(&mut r, 1.5, 0.35), lg(&mut r, 1.4, 0.35)),
        };
        for v in [fsc, ssc, cd3, cd4, cd8] {
            d.extend_from_slice(&(v.clamp(1.0, 262_143.0) as f32).to_le_bytes());
        }
    }
    let mut chiavi: Vec<(String, String)> = vec![
        ("$BYTEORD".into(), "1,2,3,4".into()),
        ("$DATATYPE".into(), "F".into()),
        ("$MODE".into(), "L".into()),
        ("$NEXTDATA".into(), "0".into()),
        ("$PAR".into(), nomi.len().to_string()),
        ("$TOT".into(), eventi.to_string()),
        ("$CYT".into(), "FACSCanto II".into()),
    ];
    for (i, (n, s)) in nomi.iter().enumerate() {
        chiavi.push((format!("$P{}N", i + 1), n.to_string()));
        if !s.is_empty() {
            chiavi.push((format!("$P{}S", i + 1), s.to_string()));
        }
        chiavi.push((format!("$P{}B", i + 1), "32".into()));
        chiavi.push((format!("$P{}R", i + 1), "262144".into()));
        chiavi.push((format!("$P{}E", i + 1), "0,0".into()));
    }
    std::fs::write(path, cedro::citometria::fcs::scrivi(&chiavi, &d)).unwrap();
}

fn scf_finto(path: &Path) {
    let nb = 720;
    let passo = 12u32;
    let mut r = Caso(0x2545_F491_4F6C_DD1D);
    let basi: Vec<u8> = (0..nb).map(|_| b"ACGT"[(r.u() * 4.0) as usize % 4]).collect();
    let qualita: Vec<u8> = (0..nb)
        .map(|i| {
            let bordo = (i.min(nb - 1 - i) as f64 / 40.0).min(1.0);
            (8.0 + 45.0 * bordo + 4.0 * r.n()).clamp(2.0, 60.0) as u8
        })
        .collect();
    let picchi: Vec<u32> = (0..nb as u32).map(|i| 10 + i * passo).collect();
    let n = (nb as u32 * passo + 20) as usize;
    let mut tracce: [Vec<u16>; 4] = std::array::from_fn(|_| vec![0u16; n]);
    for (i, b) in basi.iter().enumerate() {
        let k = b"ACGT".iter().position(|c| c == b).unwrap();
        let alto = 400.0 + 900.0 * (qualita[i] as f64 / 60.0) * (0.8 + 0.4 * r.u());
        let c = picchi[i] as f64;
        for s in (c as usize).saturating_sub(10)..((c as usize) + 10).min(n) {
            let x = (s as f64 - c) / 3.2;
            let v = alto * (-0.5 * x * x).exp();
            for (j, t) in tracce.iter_mut().enumerate() {
                let v = if j == k { v } else { v * 0.06 * r.u() };
                t[s] = t[s].saturating_add(v as u16);
            }
        }
    }
    let s = cedro::sequenze::Sanger {
        formato: "SCF".into(),
        basi,
        qualita,
        picchi,
        tracce,
        campione: "Campione 07".into(),
        strumento: "3730xl".into(),
        data: String::new(),
        basecaller: "KB".into(),
        chiavi: vec![],
        ha_qualita: true,
    };
    std::fs::write(path, cedro::sequenze::scf::scrivi(&s)).unwrap();
}

/// Un gel d'agarosio finto: fondo scuro, pozzetti e bande chiare.
fn gel_finto(w: u32, h: u32) -> (u32, u32, Vec<u8>) {
    let mut v = vec![0u8; (w * h * 4) as usize];
    let corsie = 8;
    for y in 0..h {
        for x in 0..w {
            let (u, t) = (x as f32 / w as f32, y as f32 / h as f32);
            let mut l = 18.0 + 10.0 * (1.0 - ((u - 0.5).abs() * 2.0));
            let c = (u * corsie as f32).floor() as u32;
            let dentro = (u * corsie as f32).fract();
            if (0.15..0.85).contains(&dentro) && (0.12..0.95).contains(&t) {
                for k in 0..4 {
                    let pos = 0.2 + 0.17 * k as f32 + 0.03 * ((c * 7 + k) % 5) as f32;
                    let d = (t - pos).abs();
                    if d < 0.012 {
                        l += 170.0 * (1.0 - d / 0.012) * (0.5 + 0.5 * (((c + k) % 3) as f32 / 2.0));
                    }
                }
                if t < 0.15 {
                    l += 40.0;
                }
            }
            let o = ((y * w + x) * 4) as usize;
            let l = l.min(255.0);
            v[o] = (l * 0.85) as u8;
            v[o + 1] = l as u8;
            v[o + 2] = (l * 0.9) as u8;
            v[o + 3] = 255;
        }
    }
    (w, h, v)
}

/// Una corsa TapeStation Genomic DNA finta: l'XML (ladder e cinque campioni con il DIN) e il CSV del segnale.
fn tapestation_finta(d: &Path) -> PathBuf {
    let ladder: [(f64, f64); 7] = [(100.0, 0.86), (250.0, 0.72), (400.0, 0.64), (1000.0, 0.52), (3000.0, 0.40), (10000.0, 0.30), (48500.0, 0.21)];
    let gauss = |x: f64, c: f64, a: f64, l: f64| a * (-((x - c) / l).powi(2) / 2.0).exp();
    let picco = |size: f64, dist: f64, conc: f64, oss: &str| {
        format!(
            "<Peak><Area>1.0</Area><CalibratedQuantity>{conc}</CalibratedQuantity><Comment></Comment><FromMW>{}</FromMW><FromPercent>{:.1}</FromPercent><Height>500</Height><Molarity>1</Molarity><Size>{size}</Size><Observations>{oss}</Observations><PercentOfTotal>-</PercentOfTotal><RunDistance>{:.1}</RunDistance><ToMW>{}</ToMW><ToPercent>{:.1}</ToPercent></Peak>",
            size * 0.9, (dist - 0.015) * 100.0, dist * 100.0, size * 1.1, (dist + 0.015) * 100.0
        )
    };
    let mut lad = String::new();
    for (k, &(s, x)) in ladder.iter().enumerate() {
        lad += &picco(s, x, 5.0, if k == 0 { "Lower Marker" } else { "" });
    }
    // Campioni: pozzetto, nome, DIN, dove sta il DNA (distanza) e quanto è sparso (i degradati in basso).
    let campioni = [("B1", "gDNA-biobanca", 8.4, 0.235, 0.012), ("C1", "gDNA-22/11", 7.9, 0.25, 0.02), ("D1", "gDNA-24/11", 6.2, 0.33, 0.05), ("E1", "gDNA-vecchio", 3.8, 0.52, 0.09), ("F1", "gDNA-27/11", 7.2, 0.27, 0.03)];
    let mut xml = String::from("\u{feff}<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<File><FileInformation><FileName>C:\\lib-NGS.gDNA</FileName><Assay>Genomic DNA</Assay><RunEndDate>05-Dec-2026 10:12 AM</RunEndDate></FileInformation><ScreenTapes><ScreenTape><ScreenTapeID>T1</ScreenTapeID><Environment><InstrumentSerialNumber>DE0001</InstrumentSerialNumber><AnalysisVersion>5.1</AnalysisVersion></Environment></ScreenTape></ScreenTapes><Assay><Units><ConcentrationUnit>ng/µl</ConcentrationUnit><MolarityUnit>nmol/l</MolarityUnit><MolecularWeightUnit>bp</MolecularWeightUnit></Units></Assay><Samples>");
    xml += &format!("<Sample><WellNumber>A1</WellNumber><Comment>Ladder</Comment><Observations>Ladder</Observations><Peaks>{lad}</Peaks></Sample>");
    for &(w, n, din, x, _) in &campioni {
        let dim = ladder.windows(2).find(|p| x <= p[0].1 && x >= p[1].1).map(|p| p[0].0 + (p[1].0 - p[0].0) * (p[0].1 - x) / (p[0].1 - p[1].1)).unwrap_or(10000.0).round();
        xml += &format!("<Sample><WellNumber>{w}</WellNumber><Comment>{n}</Comment><Concentration>38.4</Concentration><Observations></Observations><DIN>{din}</DIN><Peaks>{}{}</Peaks></Sample>", picco(100.0, 0.86, 5.0, "Lower Marker"), picco(dim, x, 38.4, ""));
    }
    xml += "</Samples></File>";
    let p = d.join("2026-12-05_lib-NGS.xml");
    std::fs::write(&p, xml).unwrap();
    let n = 1200;
    let mut csv = String::from("A1: Ladder");
    for &(w, nm, ..) in &campioni {
        csv += &format!(",{w}: {nm}");
    }
    csv += "\n";
    for i in 0..n {
        let x = (n - i) as f64 / n as f64;
        let mut riga = vec![ladder.iter().map(|&(_, c)| gauss(x, c, 300.0, 0.004)).sum::<f64>()];
        for &(_, _, _, c, l) in &campioni {
            riga.push(gauss(x, 0.86, 260.0, 0.004) + gauss(x, c, 420.0, l) + if l > 0.04 { gauss(x, c + 0.12, 120.0, l * 1.5) } else { 0.0 });
        }
        csv += &riga.iter().map(|v| format!("{v:.3}")).collect::<Vec<_>>().join(",");
        csv += "\n";
    }
    std::fs::write(d.join("2026-12-05_lib-NGS_Electropherogram.csv"), csv).unwrap();
    p
}

/// Un vetrino (un pezzo di CMU-1) e il suo GeoJSON di QuPath, con le regioni sul tessuto: tumore, stroma, necrosi e due mitosi.
fn vetrino_finto(d: &Path) -> (PathBuf, (u32, u32)) {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/svs/cmu1-pezzo.svs");
    let dst = d.join("IST-04471_cute.svs");
    std::fs::copy(&src, &dst).unwrap();
    let s = cedro::svs::Slide::open(&dst).unwrap();
    let (w, h) = (s.full().width as f64, s.full().height as f64);
    let poli = |nome: &str, col: [u8; 3], pts: &[(f64, f64)]| {
        let ring: Vec<String> = pts.iter().chain(pts.first()).map(|(x, y)| format!("[{:.1},{:.1}]", x * w, y * h)).collect();
        format!(r#"{{"type":"Feature","geometry":{{"type":"Polygon","coordinates":[[{}]]}},"properties":{{"objectType":"annotation","classification":{{"name":"{nome}","color":[{},{},{}]}}}}}}"#, ring.join(","), col[0], col[1], col[2])
    };
    let punti = |nome: &str, col: [u8; 3], pts: &[(f64, f64)]| {
        let v: Vec<String> = pts.iter().map(|(x, y)| format!("[{:.1},{:.1}]", x * w, y * h)).collect();
        format!(r#"{{"type":"Feature","geometry":{{"type":"MultiPoint","coordinates":[{}]}},"properties":{{"objectType":"annotation","classification":{{"name":"{nome}","color":[{},{},{}]}}}}}}"#, v.join(","), col[0], col[1], col[2])
    };
    let g = format!(
        r#"{{"type":"FeatureCollection","features":[{},{},{},{}]}}"#,
        poli("Tumore", [229, 56, 74], &[(0.22, 0.30), (0.42, 0.22), (0.58, 0.33), (0.60, 0.55), (0.44, 0.70), (0.26, 0.64), (0.18, 0.48)]),
        poli("Stroma", [47, 179, 107], &[(0.64, 0.30), (0.80, 0.28), (0.86, 0.46), (0.74, 0.60), (0.64, 0.52)]),
        poli("Necrosi", [91, 74, 107], &[(0.34, 0.38), (0.44, 0.34), (0.50, 0.46), (0.40, 0.54), (0.32, 0.48)]),
        punti("Mitosi", [255, 214, 10], &[(0.30, 0.44), (0.48, 0.58)]),
    );
    std::fs::write(d.join("IST-04471_cute.geojson"), g).unwrap();
    (dst, (w as u32, h as u32))
}

/// Disegna finché le tessere del vetrino non sono arrivate (il visore le legge in un thread).
fn tessere_pronte(app: &mut App, tema: ThemeId, out: &Path) {
    for _ in 0..40 {
        foto(app, tema, out, "_scarto");
        let occupato = app.banco.as_ref().and_then(|b| b.vet.v.as_ref()).is_some_and(|v| v.occupato());
        if !occupato {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
    std::thread::sleep(std::time::Duration::from_millis(300));
}

fn aspetta(app: &mut App, tema: ThemeId, out: &Path) {
    for _ in 0..100 {
        if app.banco_pronto() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    // Il primo disegno raccoglie il file letto.
    foto(app, tema, out, "_scarto");
}

fn main() {
    let out = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "/tmp/vista-banco".into()));
    std::fs::create_dir_all(&out).unwrap();
    let fcs = out.join("CD4_CD8_tubo1.fcs");
    let scf = out.join("Campione07_F.scf");
    fcs_finto(&fcs);
    scf_finto(&scf);
    let tema = ThemeId::Cedro;
    let mut app = App::new(tema);
    app.anim.calmo = true;
    cedro::i18n::set(cedro::i18n::Lang::It);
    app.vai_casa();
    foto(&mut app, tema, &out, "00-inizio");
    app.vista_banco(BanAz::Apri);
    foto(&mut app, tema, &out, "01-banco");
    app.apri_banco(fcs.clone(), "CD4_CD8_tubo1.fcs".into());
    aspetta(&mut app, tema, &out);
    foto(&mut app, tema, &out, "02-citometria");
    app.vista_banco(BanAz::Cito(CitAz::NuovoGate));
    foto(&mut app, tema, &out, "03-citometria-gate");
    app.vista_banco(BanAz::Scheda(1));
    foto(&mut app, tema, &out, "04-citometria-statistiche");
    app.vista_banco(BanAz::Scheda(2));
    foto(&mut app, tema, &out, "05-citometria-parametri");
    app.vista_banco(BanAz::Indietro);
    foto(&mut app, tema, &out, "06-banco-con-file");
    app.apri_banco(scf.clone(), "Campione07_F.scf".into());
    aspetta(&mut app, tema, &out);
    foto(&mut app, tema, &out, "07-sequenza");
    app.vista_banco(BanAz::Indietro);
    app.vista_banco(BanAz::Tessera(7));
    foto(&mut app, tema, &out, "08-togli-i-nomi");
    app.vista_banco(BanAz::Indietro);
    // Vetrini: il visore a tutto schermo con pizzico, panoramica, scala, annotazioni di QuPath e il foglio «Salva».
    let (vet, (vw, vh)) = vetrino_finto(&out);
    println!("vetrino {vw}×{vh}");
    app.vista_banco(BanAz::Tessera(0));
    app.apri_banco(vet.clone(), "IST-04471_cute.svs".into());
    aspetta(&mut app, tema, &out);
    tessere_pronte(&mut app, tema, &out);
    foto(&mut app, tema, &out, "18-vetrino-intero");
    for _ in 0..3 {
        app.vista_banco(BanAz::Vet(VetAz::Piu));
    }
    tessere_pronte(&mut app, tema, &out);
    foto(&mut app, tema, &out, "19-vetrino-zoom");
    app.vista_banco(BanAz::Vet(VetAz::Intero));
    app.vista_banco(BanAz::Vet(VetAz::Annotazioni));
    tessere_pronte(&mut app, tema, &out);
    foto(&mut app, tema, &out, "20-vetrino-annotazioni");
    // Un tocco su una regione: area e perimetro.
    let (rx, ry) = {
        let b = app.banco.as_ref().unwrap();
        let r = b.area;
        (r.0 + r.2 * 0.40, r.1 + r.3 * 0.50)
    };
    app.tocca_giu(rx, ry);
    app.tocca_su(rx, ry);
    foto(&mut app, tema, &out, "21-vetrino-regione");
    app.vista_banco(BanAz::Vet(VetAz::Classe(1)));
    app.vista_banco(BanAz::Vet(VetAz::Salva));
    foto(&mut app, tema, &out, "22-vetrino-salva");
    app.vista_banco(BanAz::Vet(VetAz::Opzione(2)));
    foto(&mut app, tema, &out, "23-vetrino-salva-figura");
    app.vista_banco(BanAz::Vet(VetAz::Salva));
    // Un'area a piena risoluzione: il foglio si chiude e si disegna il riquadro col dito.
    app.vista_banco(BanAz::Vet(VetAz::Salva));
    app.vista_banco(BanAz::Vet(VetAz::Opzione(1)));
    app.vista_banco(BanAz::Vet(VetAz::Fai));
    let r = app.banco.as_ref().unwrap().vet.riquadro;
    let (x0, y0) = (r.0 + r.2 * 0.25, r.1 + r.3 * 0.30);
    app.tocca_giu(x0, y0);
    app.tocca_muovi(x0 + 60.0, y0 + 50.0);
    app.tocca_muovi(r.0 + r.2 * 0.60, r.1 + r.3 * 0.55);
    app.tocca_su(r.0 + r.2 * 0.60, r.1 + r.3 * 0.55);
    foto(&mut app, tema, &out, "26-vetrino-area");
    app.vista_banco(BanAz::Vet(VetAz::AreaAnnulla));
    app.vista_banco(BanAz::Vet(VetAz::Scheda(1)));
    foto(&mut app, tema, &out, "24-vetrino-etichetta");
    app.vista_banco(BanAz::Vet(VetAz::Scheda(2)));
    foto(&mut app, tema, &out, "25-vetrino-dati");
    app.vista_banco(BanAz::Indietro);
    app.vista_banco(BanAz::Indietro);
    let ele = tapestation_finta(&out);
    app.apri_banco(ele, "2026-12-05_lib-NGS.xml".into());
    aspetta(&mut app, tema, &out);
    foto(&mut app, tema, &out, "09-elettroforesi-traccia");
    for (k, nome) in [(1u8, "09b-elettroforesi-gel"), (2, "09c-elettroforesi-picchi"), (3, "09d-elettroforesi-campioni")] {
        app.vista_banco(BanAz::Scheda(k));
        foto(&mut app, tema, &out, nome);
    }
    app.vista_banco(BanAz::Ele(cedro_android::ui::banco::ele::EleAz::Campione(4)));
    app.vista_banco(BanAz::Scheda(0));
    app.vista_banco(BanAz::Uscita(1));
    foto(&mut app, tema, &out, "09e-elettroforesi-degradato");
    // Foto per il quaderno: il mirino (con un fotogramma finto di gel), poi la foto da preparare.
    app.vista_banco(BanAz::Indietro);
    app.vista_banco(BanAz::Tessera(6));
    app.camera_permesso(false, false);
    foto(&mut app, tema, &out, "10-foto-permesso");
    app.camera_permesso(true, false);
    let (gw, gh, gel) = gel_finto(360, 640);
    app.camera_fotogramma(gw, gh, &gel);
    foto(&mut app, tema, &out, "11-foto-mirino");
    let png = out.join("gel.png");
    {
        let (w, h, rgba) = gel_finto(900, 1200);
        let mut cache = GlyphCache::new();
        let mut p = Painter::new(w, h, 1.0, Fonts::for_theme(tema), &mut cache);
        if let Some(img) = cedro::ui::gfx::Image::from_rgba(w, h, &rgba) {
            p.image(&img, 0.0, 0.0, w as f32, h as f32, 0.0, cedro::ui::gfx::Fit::Contain);
        }
        p.save_png(&png).unwrap();
    }
    app.foto_scelta(png.clone());
    std::thread::sleep(std::time::Duration::from_millis(1500));
    foto(&mut app, tema, &out, "_scarto");
    foto(&mut app, tema, &out, "12-foto-fatta");
    app.vista_banco(BanAz::Foto(FotAz::Ritaglia));
    foto(&mut app, tema, &out, "13-foto-ritaglio");
    // Detta il referto: senza permesso, poi mentre si detta, poi il referto dettato da confermare.
    app.vista_banco(BanAz::Indietro);
    app.vista_banco(BanAz::Indietro);
    app.vista_banco(BanAz::Tessera(5));
    app.detta_permesso(false, false);
    foto(&mut app, tema, &out, "14-detta-permesso");
    app.detta_permesso(true, false);
    app.vista_banco(BanAz::Detta(DetAz::Registra));
    foto(&mut app, tema, &out, "15-detta-modelli");
    {
        let b = app.banco.as_mut().unwrap();
        let d = &mut b.detta;
        d.scaricare.clear();
        let s = cedro::dettato::Scelte::default();
        d.doc.cursore = 2;
        d.doc.aggiungi(1, "Mastocitoma cutaneo di grado II secondo Kiupel.", 0.0, 4.0, &s, &[]);
        d.doc.aggiungi(2, "Neoformazione nodulare con indice mitotico di sette per dieci campi.", 4.5, 9.0, &s, &[]);
        d.parziale = Some("margini di resezione".into());
        d.fase = Fase::Registra;
        d.pronto = true;
        d.secondi = 52.0;
    }
    foto(&mut app, tema, &out, "16-detta-registra");
    {
        let b = app.banco.as_mut().unwrap();
        let d = &mut b.detta;
        let s = cedro::dettato::Scelte::default();
        d.parziale = None;
        d.doc.ripassa(2, "Neoformazione nodulare con indice mitotico di 7 per 10 campi.", &s, &[]);
        d.doc.conferma(1);
        d.fase = Fase::Finito;
        d.secondi = 72.0;
        b.vista = cedro_android::ui::banco::Vista::DettaFatta;
    }
    foto(&mut app, tema, &out, "17-detta-referto");
    let _ = std::fs::remove_file(out.join("_scarto.png"));
}
