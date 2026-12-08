//! Le schermate di Cedro 4 Labs sul telefono («da banco»), in PNG, sul computer:
//! `cargo run -p cedro-android --example vista_banco -- [cartella-uscita]` (dalla radice del repository).
//! Si fabbricano un FCS (tre popolazioni, cinque parametri) e un SCF finti, poi si disegnano le schermate.
use std::path::{Path, PathBuf};

use cedro::ui::gfx::{Fonts, GlyphCache, Painter};
use cedro::ui::theme::ThemeId;
use cedro_android::ui::banco::cito::CitAz;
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
    app.vista_banco(BanAz::Tessera(2));
    foto(&mut app, tema, &out, "09-in-arrivo");
    let _ = std::fs::remove_file(out.join("_scarto.png"));
}
