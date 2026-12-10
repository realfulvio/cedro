//! Il lettore AB1 contro i file d'esempio pubblici di Biopython (licenza Biopython/BSD).
//!
//! Per ogni file sta in `tests/sequenze/golden/` quello che ne ricava Biopython 1.88: le basi, la
//! qualità, i primi picchi e la sequenza tagliata con `abi-trim` (Mott, soglia 0,05). I file non
//! stanno nel repository: si prova con
//! `CEDRO_BIOPYTHON=/percorso/di/biopython/Tests/Abi cargo test --release --test sequenze`.

use std::path::{Path, PathBuf};

use cedro::sequenze::{self, scf, Scelte};
use serde_json::Value;

fn dati() -> Option<PathBuf> {
    std::env::var_os("CEDRO_BIOPYTHON").map(PathBuf::from).filter(|p| p.is_dir())
}

#[test]
fn come_biopython() {
    let Some(base) = dati() else {
        eprintln!("CEDRO_BIOPYTHON non impostata: prova saltata");
        return;
    };
    let gold = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/sequenze/golden");
    let mut nomi: Vec<_> = std::fs::read_dir(&gold).unwrap().flatten().map(|e| e.path()).collect();
    nomi.sort();
    let mut errori = Vec::new();
    let mut provati = 0;
    for g in nomi {
        let v: Value = serde_json::from_slice(&std::fs::read(&g).unwrap()).unwrap();
        let nome = v["file"].as_str().unwrap().to_string();
        let b = std::fs::read(base.join(&nome)).unwrap();
        let s = match sequenze::leggi_byte(&b) {
            Ok(s) => s,
            Err(e) => {
                errori.push(format!("{nome}: {e}"));
                continue;
            }
        };
        provati += 1;
        let seq = v["seq"].as_str().unwrap();
        if s.basi != seq.as_bytes() {
            errori.push(format!("{nome}: basi diverse ({} invece di {})", s.basi.len(), seq.len()));
            continue;
        }
        if let Some(q) = v["qualita"].as_array() {
            let q: Vec<u8> = q.iter().map(|x| x.as_u64().unwrap() as u8).collect();
            if s.qualita != q {
                errori.push(format!("{nome}: qualità diversa"));
            }
            let (a, z) = s.taglio(0.05);
            let mia = if z > a { &seq[a..z] } else { "" };
            // Senza qualità (tutte a 0, come il vecchio 310) Cedro non taglia: Biopython invece
            // le prende per Q0 e butta tutta la corsa. Scelta voluta: la sequenza resta intera.
            let senza_qualita = q.iter().all(|&x| x == 0);
            if let Some(t) = v["tagliata"].as_str().map(|t| if senza_qualita { seq } else { t }) {
                if mia != t {
                    errori.push(format!("{nome}: taglio {a}..{z} ({} basi) invece di {} basi", mia.len(), t.len()));
                }
            }
        }
        let picchi: Vec<u32> = v["picchi"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap() as u32).collect();
        if !picchi.is_empty() && s.picchi.iter().take(picchi.len()).copied().collect::<Vec<_>>() != picchi {
            errori.push(format!("{nome}: picchi diversi"));
        }
        // Le tracce ci sono e coprono i picchi.
        if !s.is_empty() && s.picchi.iter().any(|&p| p as usize >= s.campioni()) {
            errori.push(format!("{nome}: picchi fuori dalle tracce"));
        }
        // Le uscite non cadono, e l'SCF scritto si rilegge uguale.
        let sc = Scelte { fastq: true, pdf: true, testo: true, ..Default::default() };
        let _ = sequenze::uscite::fasta(&s, &sc, &nome);
        let _ = sequenze::uscite::testo(&s, &sc, &nome);
        if !s.is_empty() {
            sequenze::uscite::pdf(&s, &sc, &nome).unwrap_or_else(|e| panic!("{nome}: {e}"));
            let r = scf::leggi(&scf::scrivi(&s)).unwrap();
            if r.basi != s.basi || r.qualita != s.qualita || r.picchi != s.picchi || r.tracce != s.tracce {
                errori.push(format!("{nome}: l'SCF scritto non si rilegge uguale"));
            }
        }
    }
    eprintln!("{provati} file letti");
    assert!(errori.is_empty(), "{}", errori.join("\n"));
}

/// I file sbagliati danno un errore, non fanno cadere Cedro.
#[test]
fn file_sbagliati() {
    let Some(base) = dati() else { return };
    let b = std::fs::read(base.join("fake.ab1")).unwrap();
    assert!(sequenze::leggi_byte(&b).is_err());
    let buono = std::fs::read(base.join("3730.ab1")).unwrap();
    for n in [10, 100, 1000, buono.len() / 2, buono.len() - 3] {
        let _ = sequenze::leggi_byte(&buono[..n]);
    }
}
