//! Il lettore dei file SCF (Standard Chromatogram Format, Staden), versioni 2 e 3.

use super::Sanger;

fn be32(b: &[u8], a: usize) -> Option<u32> {
    Some(u32::from_be_bytes([*b.get(a)?, *b.get(a + 1)?, *b.get(a + 2)?, *b.get(a + 3)?]))
}

fn rotto() -> String {
    crate::i18n::tr_string("Il file SCF è rovinato.")
}

/// Toglie la codifica a differenze (due volte) delle tracce SCF 3.
fn togli_delta(v: &mut [u16]) {
    for _ in 0..2 {
        let mut p: u16 = 0;
        for x in v.iter_mut() {
            *x = x.wrapping_add(p);
            p = *x;
        }
    }
}

pub fn leggi(b: &[u8]) -> Result<Sanger, String> {
    if !b.starts_with(b".scf") || b.len() < 128 {
        return Err(rotto());
    }
    let h = |i: usize| be32(b, 4 + 4 * i).ok_or_else(rotto);
    let campioni = h(0)? as usize;
    let off_campioni = h(1)? as usize;
    let nbasi = h(2)? as usize;
    let off_basi = h(5)? as usize;
    let com_len = h(6)? as usize;
    let off_com = h(7)? as usize;
    let versione: f64 = String::from_utf8_lossy(&b[36..40]).trim().parse().unwrap_or(3.0);
    let misura = be32(b, 40).unwrap_or(2).clamp(1, 2) as usize;
    let leggi_v = |a: usize| -> Option<u16> {
        if misura == 1 {
            b.get(a).map(|&x| x as u16)
        } else {
            Some(u16::from_be_bytes([*b.get(a)?, *b.get(a + 1)?]))
        }
    };
    if campioni > 50_000_000 || nbasi > 10_000_000 {
        return Err(rotto());
    }
    let mut tracce: [Vec<u16>; 4] = Default::default();
    if versione >= 3.0 {
        for (c, t) in tracce.iter_mut().enumerate() {
            let base = off_campioni + c * campioni * misura;
            let mut v: Vec<u16> = (0..campioni).map(|i| leggi_v(base + i * misura)).collect::<Option<Vec<_>>>().ok_or_else(rotto)?;
            if misura == 1 {
                // Con un byte la differenza è a 8 bit.
                for _ in 0..2 {
                    let mut p: u8 = 0;
                    for x in v.iter_mut() {
                        let y = (*x as u8).wrapping_add(p);
                        *x = y as u16;
                        p = y;
                    }
                }
            } else {
                togli_delta(&mut v);
            }
            *t = v;
        }
    } else {
        for i in 0..campioni {
            for (c, t) in tracce.iter_mut().enumerate() {
                t.push(leggi_v(off_campioni + (i * 4 + c) * misura).ok_or_else(rotto)?);
            }
        }
    }
    let mut basi = Vec::with_capacity(nbasi);
    let mut qualita = Vec::with_capacity(nbasi);
    let mut picchi = Vec::with_capacity(nbasi);
    if versione >= 3.0 {
        let pk = off_basi;
        let prob = pk + 4 * nbasi;
        let bs = prob + 4 * nbasi;
        for i in 0..nbasi {
            picchi.push(be32(b, pk + 4 * i).ok_or_else(rotto)?);
            let c = b.get(bs + i).copied().ok_or_else(rotto)?;
            basi.push(c);
            let p = |k: usize| b.get(prob + k * nbasi + i).copied().unwrap_or(0);
            qualita.push(match c.to_ascii_uppercase() {
                b'A' => p(0),
                b'C' => p(1),
                b'G' => p(2),
                b'T' => p(3),
                _ => p(0).min(p(1)).min(p(2)).min(p(3)),
            });
        }
    } else {
        for i in 0..nbasi {
            let a = off_basi + 12 * i;
            picchi.push(be32(b, a).ok_or_else(rotto)?);
            let pr = b.get(a + 4..a + 8).ok_or_else(rotto)?;
            let c = b.get(a + 8).copied().ok_or_else(rotto)?;
            basi.push(c);
            qualita.push(match c.to_ascii_uppercase() {
                b'A' => pr[0],
                b'C' => pr[1],
                b'G' => pr[2],
                b'T' => pr[3],
                _ => *pr.iter().min().unwrap_or(&0),
            });
        }
    }
    let ha_qualita = qualita.iter().any(|&q| q > 0);
    let mut chiavi = Vec::new();
    let mut campione = String::new();
    let mut strumento = String::new();
    let mut data = String::new();
    let mut basecaller = String::new();
    if let Some(c) = b.get(off_com..off_com + com_len) {
        for riga in String::from_utf8_lossy(c).lines() {
            let Some((k, v)) = riga.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim().trim_end_matches('\0'));
            if v.is_empty() {
                continue;
            }
            match k {
                "NAME" => campione = v.to_string(),
                "MACH" => strumento = v.to_string(),
                "DATE" | "RUND" => data = v.to_string(),
                "BCSW" => basecaller = v.to_string(),
                _ => {}
            }
            chiavi.push((k.to_string(), v.to_string()));
        }
    }
    Ok(Sanger { formato: "SCF".into(), basi, qualita, picchi, tracce, campione, strumento, data, basecaller, chiavi, ha_qualita })
}

/// Scrive una corsa in SCF 3 (serve alle prove, e a chi vuole passare un AB1 a programmi vecchi).
pub fn scrivi(s: &Sanger) -> Vec<u8> {
    let n = s.campioni();
    let nb = s.basi.len();
    let commenti = {
        let mut c = String::new();
        if !s.campione.is_empty() {
            c += &format!("NAME={}\n", s.campione);
        }
        if !s.strumento.is_empty() {
            c += &format!("MACH={}\n", s.strumento);
        }
        c.push('\0');
        c.into_bytes()
    };
    let off_campioni = 128u32;
    let off_basi = off_campioni + (4 * n * 2) as u32;
    let off_com = off_basi + (nb * 12) as u32;
    let mut o = Vec::new();
    o.extend_from_slice(b".scf");
    for v in [n as u32, off_campioni, nb as u32, 0, 0, off_basi, commenti.len() as u32, off_com] {
        o.extend_from_slice(&v.to_be_bytes());
    }
    o.extend_from_slice(b"3.00");
    for v in [2u32, 0, 0, off_com + commenti.len() as u32] {
        o.extend_from_slice(&v.to_be_bytes());
    }
    o.resize(128, 0);
    for t in &s.tracce {
        let mut v: Vec<u16> = (0..n).map(|i| t.get(i).copied().unwrap_or(0)).collect();
        // Codifica a differenze, due volte (l'inverso di `togli_delta`).
        for _ in 0..2 {
            let mut p: u16 = 0;
            for x in v.iter_mut() {
                let y = *x;
                *x = y.wrapping_sub(p);
                p = y;
            }
        }
        for x in v {
            o.extend_from_slice(&x.to_be_bytes());
        }
    }
    for i in 0..nb {
        o.extend_from_slice(&s.picchi.get(i).copied().unwrap_or(0).to_be_bytes());
    }
    for c in super::BASI {
        for i in 0..nb {
            // Le basi che non sono A, C, G o T (N e i codici IUPAC) hanno la qualità in tutti e quattro i posti.
            let b = s.basi[i].to_ascii_uppercase();
            let q = s.qualita.get(i).copied().unwrap_or(0);
            o.push(if b == c || !super::BASI.contains(&b) { q } else { 0 });
        }
    }
    o.extend_from_slice(&s.basi);
    o.extend(std::iter::repeat_n(0u8, 3 * nb));
    o.extend_from_slice(&commenti);
    o
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn andata_e_ritorno() {
        let s = Sanger {
            basi: b"ACGTN".to_vec(),
            qualita: vec![10, 20, 30, 40, 3],
            picchi: vec![2, 5, 9, 12, 15],
            tracce: [vec![0, 5, 100, 3, 0, 1000, 2, 1, 0, 9, 8, 7, 6, 5, 4, 3, 65535], vec![1; 17], vec![2; 17], vec![3; 17]],
            campione: "prova".into(),
            ha_qualita: true,
            ..Default::default()
        };
        let b = scrivi(&s);
        let r = leggi(&b).unwrap();
        assert_eq!(r.basi, s.basi);
        assert_eq!(r.qualita[..4], s.qualita[..4]);
        assert_eq!(r.picchi, s.picchi);
        assert_eq!(r.tracce, s.tracce);
        assert_eq!(r.campione, "prova");
    }
}
