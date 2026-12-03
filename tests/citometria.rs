//! Il lettore FCS contro i file d'esempio pubblici di fcsparser (licenza MIT).
//!
//! Per ogni file sta in `tests/citometria/golden/` un riassunto di quello che fcsparser 0.2.8 ne
//! ricava (eventi, nomi dei parametri, prime e ultime righe, somme delle colonne). I file non stanno
//! nel repository: si prova con
//! `CEDRO_FCSPARSER=/percorso/di/fcsparser/tests/data/FlowCytometers cargo test --release --test citometria`.
//! Senza la variabile la prova sui file d'esempio si salta.

use std::path::{Path, PathBuf};

use cedro::citometria::fcs;
use serde_json::Value;

fn dati() -> Option<PathBuf> {
    std::env::var_os("CEDRO_FCSPARSER").map(PathBuf::from).filter(|p| p.is_dir())
}

fn vicini(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-5 * a.abs().max(b.abs()).max(1.0)
}

#[test]
fn come_fcsparser() {
    let Some(base) = dati() else {
        eprintln!("CEDRO_FCSPARSER non impostata: prova saltata");
        return;
    };
    let gold = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/citometria/golden");
    let mut nomi: Vec<_> = std::fs::read_dir(&gold).unwrap().flatten().map(|e| e.path()).collect();
    nomi.sort();
    let mut errori = Vec::new();
    let mut provati = 0;
    for g in nomi {
        let v: Value = serde_json::from_slice(&std::fs::read(&g).unwrap()).unwrap();
        let file = base.join(v["file"].as_str().unwrap());
        let b = std::fs::read(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        let f = match fcs::leggi_canali(&b) {
            Ok(f) => f,
            Err(e) => {
                errori.push(format!("{}: {e}", file.display()));
                continue;
            }
        };
        provati += 1;
        let nome = file.display().to_string();
        let eventi = v["eventi"].as_u64().unwrap() as usize;
        if f.eventi != eventi {
            errori.push(format!("{nome}: eventi {} invece di {eventi}", f.eventi));
            continue;
        }
        let par: Vec<&str> = v["parametri"].as_array().unwrap().iter().map(|x| x.as_str().unwrap()).collect();
        // fcsparser chiama le colonne col marcatore ($PnS) quando c'è; Cedro tiene il nome del
        // canale ($PnN) e mette il marcatore accanto: va bene l'uno o l'altro.
        let miei: Vec<(&str, &str)> = f.parametri.iter().map(|p| (p.nome.as_str(), p.marcatore.as_str())).collect();
        if par.len() != miei.len() || par.iter().zip(&miei).any(|(g, (n, m))| g != n && g != m) {
            errori.push(format!("{nome}: parametri {miei:?} invece di {par:?}"));
            continue;
        }
        let righe = |chiave: &str, da: usize| -> Vec<(usize, Vec<f64>)> {
            v[chiave].as_array().unwrap().iter().enumerate().map(|(i, r)| (da + i, r.as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect())).collect()
        };
        let ultime = v["ultime"].as_array().unwrap().len();
        let mut tutte = righe("prime", 0);
        tutte.extend(righe("ultime", eventi - ultime));
        'righe: for (e, r) in tutte {
            for (p, &x) in r.iter().enumerate() {
                let mio = f.v(e, p) as f64;
                if !vicini(mio, x) {
                    errori.push(format!("{nome}: evento {e} parametro {} = {mio} invece di {x}", par[p]));
                    break 'righe;
                }
            }
        }
        for (p, s) in v["somme"].as_array().unwrap().iter().enumerate() {
            let s = s.as_f64().unwrap();
            let mia: f64 = (0..f.eventi).map(|e| f.v(e, p) as f64).sum();
            if (mia - s).abs() > 1e-4 * s.abs().max(1.0) {
                errori.push(format!("{nome}: somma di {} = {mia} invece di {s}", par[p]));
                break;
            }
        }
    }
    eprintln!("{provati} file letti");
    assert!(errori.is_empty(), "{}", errori.join("\n"));
}

/// I file rovinati non devono far cadere Cedro: solo un errore.
#[test]
fn file_rovinati() {
    let Some(base) = dati() else { return };
    for sotto in ["corrupted", "fake_bitmask_error"] {
        let Ok(it) = std::fs::read_dir(base.join(sotto)) else { continue };
        for e in it.flatten() {
            let b = std::fs::read(e.path()).unwrap();
            let _ = fcs::leggi_canali(&b);
            let _ = fcs::leggi_byte(&b);
        }
    }
}
