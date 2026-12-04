//! Un FCS e una corsa SCF fatti a mano per le prove della finestra (nessun file vero nel repository).
#![allow(dead_code)]

/// Numeri a caso ma sempre gli stessi.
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

/// Un FCS 3.1 come quelli di un citometro: linfociti T e B, monociti, detriti; 5 parametri.
pub fn fcs_finto(eventi: usize) -> Vec<u8> {
    let mut r = Caso(0x9E37_79B9_7F4A_7C15);
    let nomi = [("FSC-A", ""), ("SSC-A", ""), ("FITC-A", "CD3"), ("PE-A", "CD19"), ("Time", "")];
    let mut chiavi: Vec<(String, String)> = vec![
        ("$BYTEORD".into(), "1,2,3,4".into()),
        ("$DATATYPE".into(), "F".into()),
        ("$MODE".into(), "L".into()),
        ("$NEXTDATA".into(), "0".into()),
        ("$PAR".into(), nomi.len().to_string()),
        ("$TOT".into(), eventi.to_string()),
        ("$CYT".into(), "LSRFortessa".into()),
        ("$SRC".into(), "Paziente Prova".into()),
        ("$SPILLOVER".into(), "2,FITC-A,PE-A,1,0.12,0.02,1".into()),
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
    let mut d = Vec::with_capacity(eventi * nomi.len() * 4);
    for e in 0..eventi {
        let k = r.u();
        // (FSC, SSC, CD3, CD19) medi e larghezza.
        let (fsc, ssc, cd3, cd19) = if k < 0.45 {
            (60000.0, 25000.0, 9000.0, 150.0)
        } else if k < 0.65 {
            (62000.0, 24000.0, 120.0, 6000.0)
        } else if k < 0.85 {
            (110000.0, 70000.0, 300.0, 250.0)
        } else {
            (15000.0, 9000.0, 60.0, 50.0)
        };
        let fl = |m: f64, r: &mut Caso| (m * (0.35 * r.n()).exp() + 40.0 * r.n()) as f32;
        let (cd3v, cd19v) = (fl(cd3, &mut r), fl(cd19, &mut r));
        let riga = [
            (fsc * (1.0 + 0.12 * r.n())).max(0.0) as f32,
            (ssc * (1.0 + 0.18 * r.n())).max(0.0) as f32,
            // Con lo spillover del file, come lo misurerebbe lo strumento.
            cd3v + 0.02 * cd19v,
            cd19v + 0.12 * cd3v,
            (e as f64 * 0.01) as f32,
        ];
        for v in riga {
            d.extend_from_slice(&v.to_le_bytes());
        }
    }
    cedro::citometria::fcs::scrivi(&chiavi, &d)
}

/// Una corsa Sanger finta in SCF: 650 basi, picchi gaussiani ogni 12 campioni, la qualità bassa
/// all'inizio e alla fine come nelle corse vere.
pub fn scf_finto() -> Vec<u8> {
    let mut r = Caso(0xD1B5_4A32_D192_ED03);
    let n = 650usize;
    let passo = 12usize;
    let mut s = cedro::sequenze::Sanger { formato: "SCF".into(), campione: "Prova-16S".into(), ha_qualita: true, ..Default::default() };
    let campioni = (n + 2) * passo;
    for t in s.tracce.iter_mut() {
        *t = vec![0u16; campioni];
    }
    for i in 0..n {
        let b = (r.u() * 4.0) as usize % 4;
        s.basi.push(b"ACGT"[b]);
        let p = (i + 1) * passo;
        s.picchi.push(p as u32);
        let q = if i < 25 {
            8 + i as u8 / 2
        } else if i > n - 90 {
            (40i32 - (i as i32 - (n as i32 - 90)) / 2).max(4) as u8
        } else {
            (38.0 + 8.0 * r.n()).clamp(22.0, 60.0) as u8
        };
        s.qualita.push(q);
        let alto = 600.0 + 900.0 * r.u() * (q as f64 / 60.0) + 300.0;
        for dc in -10i64..=10 {
            let c = p as i64 + dc;
            let g = alto * (-(dc as f64 * dc as f64) / 10.0).exp();
            s.tracce[b][c as usize] = s.tracce[b][c as usize].saturating_add(g as u16);
            // Un po' di rumore sulle altre tracce, di più dove la qualità è bassa.
            let rumore = 60.0 * (60.0 - q as f64) / 60.0;
            for (k, t) in s.tracce.iter_mut().enumerate() {
                if k != b {
                    t[c as usize] = t[c as usize].saturating_add((rumore * (-(dc as f64 * dc as f64) / 12.0).exp() * r.u()) as u16);
                }
            }
        }
    }
    cedro::sequenze::scf::scrivi(&s)
}

