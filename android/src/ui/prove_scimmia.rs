//! La «scimmia» del banco: file di laboratorio rovinati (troncati, byte cambiati, intestazioni assurde) aperti nel
//! banco del telefono e tocchi, trascinamenti e pizzichi a caso su tutte le schede, a più misure di schermo.
//! Il banco non deve mai cadere: al massimo dice che il file non si legge.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use cedro::ui::gfx::{Fonts, GlyphCache, Painter};
use cedro::ui::theme::ThemeId;

use super::App;

/// Un generatore piccolo e ripetibile (xorshift).
struct Caso(u64);
impl Caso {
    fn n(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn u(&mut self) -> f32 {
        (self.n() >> 40) as f32 / (1u64 << 24) as f32
    }
    fn sotto(&mut self, n: usize) -> usize {
        (self.n() % n.max(1) as u64) as usize
    }
}

/// Il seme del giro: fisso, o spostato da `CEDRO_SCIMMIA_SEME` per i giri lunghi a mano
/// (`for s in $(seq 1 50); do CEDRO_SCIMMIA_SEME=$s cargo test --release -p cedro-android prove_scimmia; done`).
fn seme(base: u64) -> Caso {
    let k: u64 = std::env::var("CEDRO_SCIMMIA_SEME").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    Caso((base ^ k.wrapping_mul(0x9E37_79B9_7F4A_7C15)).max(1))
}

fn fcs(chiavi: &[(&str, &str)], dati: &[u8]) -> Vec<u8> {
    let k: Vec<(String, String)> = chiavi.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    cedro::citometria::fcs::scrivi(&k, dati)
}

fn fcs_buono(eventi: usize, r: &mut Caso) -> Vec<u8> {
    let mut d = Vec::new();
    for _ in 0..eventi * 3 {
        d.extend_from_slice(&((r.u() * 200_000.0) + 1.0).to_le_bytes());
    }
    let ev = eventi.to_string();
    let mut c = vec![("$BYTEORD", "1,2,3,4"), ("$DATATYPE", "F"), ("$MODE", "L"), ("$NEXTDATA", "0"), ("$PAR", "3"), ("$TOT", ev.as_str())];
    for (n, nome) in [("$P1N", "FSC-A"), ("$P2N", "SSC-A"), ("$P3N", "FL1-A")] {
        c.push((n, nome));
    }
    for k in ["$P1B", "$P2B", "$P3B"] {
        c.push((k, "32"));
    }
    for k in ["$P1R", "$P2R", "$P3R"] {
        c.push((k, "262144"));
    }
    for k in ["$P1E", "$P2E", "$P3E"] {
        c.push((k, "0,0"));
    }
    fcs(&c, &d)
}

fn scf_buono(r: &mut Caso) -> Vec<u8> {
    let nb = 120;
    let basi: Vec<u8> = (0..nb).map(|_| b"ACGT"[r.sotto(4)]).collect();
    let qualita: Vec<u8> = (0..nb).map(|_| (5 + r.sotto(50)) as u8).collect();
    let picchi: Vec<u32> = (0..nb as u32).map(|i| 5 + i * 10).collect();
    let n = nb * 10 + 10;
    let tracce: [Vec<u16>; 4] = std::array::from_fn(|_| (0..n).map(|_| r.sotto(1500) as u16).collect());
    let s = cedro::sequenze::Sanger { formato: "SCF".into(), basi, qualita, picchi, tracce, campione: "C1".into(), strumento: "3730".into(), data: String::new(), basecaller: String::new(), chiavi: vec![], ha_qualita: true };
    cedro::sequenze::scf::scrivi(&s)
}

/// Una corsa Fragment Analyzer (elettroferogramma di ProSize, coi tempi) piccola.
fn prosize_buono(r: &mut Caso) -> Vec<u8> {
    let mut s = String::from("Time (sec),A1: Ladder,B1: Campione 1,C1: Campione 2\n");
    for i in 0..400 {
        let t = 20.0 + i as f32 * 0.25;
        let picco = |c: f32| 400.0 * (-((t - c) / 1.5).powi(2)).exp();
        s += &format!("{t:.2},{:.2},{:.2},{:.2}\n", picco(30.0) + picco(60.0) + picco(90.0), picco(30.0) + picco(70.0) + r.u() * 5.0, picco(30.0) + picco(80.0) * r.u());
    }
    s.into_bytes()
}

/// Una corsa TapeStation (XML con ladder e due campioni) e il CSV del segnale accanto.
fn tapestation_buona(r: &mut Caso) -> (Vec<u8>, Vec<u8>) {
    let picco = |size: f64, dist: f64| format!("<Peak><Area>1.0</Area><CalibratedQuantity>5</CalibratedQuantity><FromMW>{}</FromMW><FromPercent>{:.1}</FromPercent><Height>500</Height><Molarity>1</Molarity><Size>{size}</Size><Observations></Observations><RunDistance>{:.1}</RunDistance><ToMW>{}</ToMW><ToPercent>{:.1}</ToPercent></Peak>", size * 0.9, (dist - 0.015) * 100.0, dist * 100.0, size * 1.1, (dist + 0.015) * 100.0);
    let ladder = [(100.0, 0.86), (400.0, 0.64), (3000.0, 0.40), (48500.0, 0.21)];
    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<File><FileInformation><Assay>Genomic DNA</Assay></FileInformation><Assay><Units><ConcentrationUnit>ng/µl</ConcentrationUnit><MolecularWeightUnit>bp</MolecularWeightUnit></Units></Assay><Samples>");
    xml += &format!("<Sample><WellNumber>A1</WellNumber><Comment>Ladder</Comment><Observations>Ladder</Observations><Peaks>{}</Peaks></Sample>", ladder.iter().map(|&(s, d)| picco(s, d)).collect::<String>());
    for (w, din, x) in [("B1", 8.1, 0.25), ("C1", 4.2, 0.5)] {
        xml += &format!("<Sample><WellNumber>{w}</WellNumber><Comment>gDNA {w}</Comment><Concentration>30</Concentration><DIN>{din}</DIN><Peaks>{}{}</Peaks></Sample>", picco(100.0, 0.86), picco(5000.0, x));
    }
    xml += "</Samples></File>";
    let mut csv = String::from("A1: Ladder,B1: gDNA B1,C1: gDNA C1\n");
    for i in 0..300 {
        csv += &format!("{:.2},{:.2},{:.2}\n", r.u() * 300.0, r.u() * 400.0, r.u() * 200.0 + i as f32 * 0.1);
    }
    (xml.into_bytes(), csv.into_bytes())
}

/// Le versioni rovinate di un file: troncato, byte cambiati, pezzi copiati, numeri assurdi nel testo.
fn rovina(buono: &[u8], r: &mut Caso) -> Vec<Vec<u8>> {
    let mut v = Vec::new();
    for frazione in [0.0, 0.05, 0.3, 0.6, 0.97] {
        v.push(buono[..(buono.len() as f32 * frazione) as usize].to_vec());
    }
    for _ in 0..6 {
        let mut b = buono.to_vec();
        for _ in 0..1 + r.sotto(24) {
            let i = r.sotto(b.len());
            b[i] = r.n() as u8;
        }
        v.push(b);
    }
    // Numeri dell'intestazione sostituiti con valori assurdi.
    let testo = String::from_utf8_lossy(buono).into_owned();
    for (da, a) in [("262144", "inf"), ("262144", "-1"), ("|3|", "|99999|"), ("|32|", "|7|"), ("1,2,3,4", "4,3,2,1"), ("F", "D"), ("|0,0|", "|9,0|"), ("Size", "Sz"), ("ACGT", "NNNN")] {
        if testo.contains(da) {
            v.push(testo.replacen(da, a, 1).into_bytes());
        }
    }
    let mut doppio = buono.to_vec();
    doppio.extend_from_slice(&buono[..buono.len() / 2]);
    v.push(doppio);
    v
}

fn disegna(a: &mut App, cache: &mut GlyphCache, w: f32, h: f32) {
    let mut p = Painter::new(w as u32, h as u32, 1.0, Fonts::for_theme(a.tema), cache);
    a.disegna(&mut p, w, h);
}

/// Come è andata la lettura dei casi: (aperti nel banco, letti davvero).
#[derive(Default, Debug)]
struct Conto(usize, usize);

/// Apre `path` nel banco, aspetta la lettura, poi tocca a caso su tutte le schede.
fn scimmia(path: &Path, r: &mut Caso, cache: &mut GlyphCache, misure: &[(f32, f32)], conto: &mut Conto) {
    for &(w, h) in misure {
        let mut a = App::new(ThemeId::Cedro);
        a.anim.calmo = true;
        if !a.apri_banco(path.to_path_buf(), path.file_name().unwrap_or_default().to_string_lossy().into_owned()) {
            return;
        }
        conto.0 += 1;
        let t = Instant::now();
        while a.banco.as_ref().and_then(|b| b.aperto.as_ref()).is_some_and(|x| x.dato.is_none()) {
            assert!(t.elapsed() < Duration::from_secs(60), "il banco non finisce di leggere {path:?}");
            disegna(&mut a, cache, w, h);
            std::thread::sleep(Duration::from_millis(3));
        }
        if a.banco.as_ref().and_then(|b| b.aperto.as_ref()).is_some_and(|x| matches!(x.dato, Some(Ok(_)))) {
            conto.1 += 1;
        }
        for scheda in 0..4u8 {
            if let Some(b) = a.banco.as_mut() {
                b.scheda = scheda;
                b.nascosto = false;
            }
            disegna(&mut a, cache, w, h);
            for _ in 0..8 {
                let (x, y) = (r.u() * w, 56.0 + r.u() * (h - 56.0));
                match r.sotto(5) {
                    0 | 1 => {
                        a.tocca_giu(x, y);
                        a.tocca_su(x, y);
                    }
                    2 => {
                        let (dx, dy) = ((r.u() - 0.5) * w, (r.u() - 0.5) * h);
                        a.tocca_giu(x, y);
                        for k in 1..=4 {
                            a.tocca_muovi(x + dx * k as f32 / 4.0, y + dy * k as f32 / 4.0);
                        }
                        a.tocca_su(x + dx, y + dy);
                    }
                    3 => {
                        let d = 20.0 + r.u() * 200.0;
                        for k in 0..4 {
                            let s = 1.0 + k as f32 * (r.u() * 2.0 - 0.8);
                            a.banco_pizzico((x - d * s, y), (x + d * s, y), false);
                        }
                        a.banco_pizzico((x, y), (x, y), true);
                    }
                    _ => {
                        // Il tasto indietro del telefono, a volte: poi si torna al file.
                        if !a.indietro_banco() || a.banco.as_ref().is_none_or(|b| b.nascosto) {
                            a.apri_banco(path.to_path_buf(), "di nuovo".into());
                        }
                    }
                }
                disegna(&mut a, cache, w, h);
            }
            // Se un tocco ha portato fuori dal banco (Lavori, Impostazioni), si torna al file.
            if !a.banco_visibile() {
                a.apri_banco(path.to_path_buf(), "di nuovo".into());
                disegna(&mut a, cache, w, h);
            }
        }
    }
}

fn cartella() -> PathBuf {
    crate::storage::nuova_cartella(&std::env::temp_dir().join("cedro-prove-scimmia")).unwrap()
}

#[test]
fn citometria_rovinata_non_fa_cadere_il_banco() {
    let dir = cartella();
    let mut r = seme(0x5EED_CEDE_0042_0001);
    let mut cache = GlyphCache::new();
    let mut conto = Conto::default();
    let buono = fcs_buono(400, &mut r);
    let mut casi = vec![buono.clone()];
    casi.extend(rovina(&buono, &mut r));
    // Intestazioni scritte a mano: nessun parametro, eventi negativi, assi infiniti, un solo parametro.
    casi.push(fcs(&[("$BYTEORD", "1,2,3,4"), ("$DATATYPE", "F"), ("$MODE", "L"), ("$NEXTDATA", "0"), ("$PAR", "0"), ("$TOT", "0")], &[]));
    casi.push(fcs(&[("$BYTEORD", "1,2,3,4"), ("$DATATYPE", "F"), ("$MODE", "L"), ("$NEXTDATA", "0"), ("$PAR", "1"), ("$TOT", "2"), ("$P1N", "X"), ("$P1B", "32"), ("$P1R", "inf"), ("$P1E", "4,0")], &[0x00, 0x00, 0x80, 0x7F, 0, 0, 0xC0, 0x7F]));
    for (i, b) in casi.iter().enumerate() {
        let p = dir.join(format!("caso-{i}.fcs"));
        std::fs::write(&p, b).unwrap();
        scimmia(&p, &mut r, &mut cache, if i == 0 { &[(392.0, 800.0), (800.0, 392.0), (360.0, 320.0)] } else { &[(392.0, 800.0)] }, &mut conto);
    }
    assert!(conto.0 == casi.len() + 2 && conto.1 >= 3, "{conto:?}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn sequenze_rovinate_non_fanno_cadere_il_banco() {
    let dir = cartella();
    let mut r = seme(0x5EED_CEDE_0042_0002);
    let mut cache = GlyphCache::new();
    let mut conto = Conto::default();
    let buono = scf_buono(&mut r);
    let mut casi = vec![buono.clone()];
    casi.extend(rovina(&buono, &mut r));
    for (i, b) in casi.iter().enumerate() {
        let p = dir.join(format!("caso-{i}.scf"));
        std::fs::write(&p, b).unwrap();
        scimmia(&p, &mut r, &mut cache, if i == 0 { &[(392.0, 800.0), (800.0, 392.0), (360.0, 320.0)] } else { &[(392.0, 800.0)] }, &mut conto);
    }
    // Un AB1 senza niente dentro dopo la firma.
    let p = dir.join("vuoto.ab1");
    std::fs::write(&p, b"ABIF\x00\x65tdir\x00\x00\x00\x01\x03\xFF\x00\x1C\x00\x00\x00\x07\xFF\xFF\xFF\xF0\x00\x00\x00\x80").unwrap();
    scimmia(&p, &mut r, &mut cache, &[(392.0, 800.0)], &mut conto);
    assert!(conto.1 >= 3, "{conto:?}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn elettroforesi_rovinata_non_fa_cadere_il_banco() {
    let mut r = seme(0x5EED_CEDE_0042_0003);
    let mut cache = GlyphCache::new();
    let mut conto = Conto::default();
    // Fragment Analyzer: l'elettroferogramma di ProSize (si riconosce dal «Time (sec)» in testa).
    let buono = prosize_buono(&mut r);
    let mut casi = vec![buono.clone()];
    casi.extend(rovina(&buono, &mut r).into_iter().filter(|b| b.starts_with(b"Time (sec)")));
    for (i, b) in casi.iter().enumerate() {
        let dir = cartella();
        let p = dir.join(format!("Corsa {i} Electropherogram.csv"));
        std::fs::write(&p, b).unwrap();
        scimmia(&p, &mut r, &mut cache, if i == 0 { &[(392.0, 800.0), (800.0, 392.0)] } else { &[(392.0, 800.0)] }, &mut conto);
        let _ = std::fs::remove_dir_all(dir);
    }
    // TapeStation: l'XML rovinato col CSV buono, poi l'XML buono col CSV rovinato.
    let (xml, csv) = tapestation_buona(&mut r);
    let mut coppie = vec![(xml.clone(), csv.clone())];
    coppie.extend(rovina(&xml, &mut r).into_iter().map(|x| (x, csv.clone())));
    coppie.extend(rovina(&csv, &mut r).into_iter().map(|c| (xml.clone(), c)));
    for (i, (x, c)) in coppie.iter().enumerate() {
        let dir = cartella();
        let p = dir.join("corsa.xml");
        std::fs::write(&p, x).unwrap();
        std::fs::write(dir.join("corsa_Electropherogram.csv"), c).unwrap();
        scimmia(&p, &mut r, &mut cache, if i == 0 { &[(392.0, 800.0), (800.0, 392.0)] } else { &[(392.0, 800.0)] }, &mut conto);
        let _ = std::fs::remove_dir_all(dir);
    }
    assert!(conto.1 >= 4, "{conto:?}");
}

#[test]
fn vetrini_rovinati_non_fanno_cadere_il_banco() {
    let radice = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures");
    let mut r = seme(0x5EED_CEDE_0042_0004);
    let mut cache = GlyphCache::new();
    let mut casi: Vec<PathBuf> = ["svs-rovinato.svs", "ndpi-rovinato.ndpi", "tiff-ome-rovinato.tif", "svs/piramide.svs", "svs/j2k-ycbcr.svs"].iter().map(|n| radice.join(n)).filter(|p| p.exists()).collect();
    // Un vetrino buono troncato e con byte cambiati.
    let dir = cartella();
    if let Ok(buono) = std::fs::read(radice.join("svs/piramide.svs")) {
        for (i, b) in rovina(&buono, &mut r).iter().enumerate().filter(|(i, _)| i % 3 == 0) {
            let p = dir.join(format!("caso-{i}.svs"));
            std::fs::write(&p, b).unwrap();
            casi.push(p);
        }
    }
    let mut conto = Conto::default();
    for p in casi {
        scimmia(&p, &mut r, &mut cache, &[(392.0, 800.0)], &mut conto);
    }
    assert!(conto.1 >= 2, "{conto:?}");
    let _ = std::fs::remove_dir_all(dir);
}
