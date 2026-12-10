//! Banco «riapri altrove» dei dati di Cedro 4 Labs: scrive TUTTE le uscite di citometria e sequenze
//! dai file d'esempio pubblici, perché `tools/banco-formati/riapri_dati.py` le riapra con programmi
//! che non sono Cedro (fcsparser, FlowIO, flowutils, Biopython, io_lib, openpyxl, qpdf).
//!
//! `CEDRO_BANCO_OUT=/cartella CEDRO_FCSPARSER=… CEDRO_BIOPYTHON=… cargo test --release --test banco_scritti`
//! Senza `CEDRO_BANCO_OUT` la prova si salta.

use std::path::{Path, PathBuf};

use cedro::{perform_with, Options};

fn var(n: &str) -> Option<PathBuf> {
    std::env::var_os(n).map(PathBuf::from)
}

fn tutti(base: &Path, ext: &[&str]) -> Vec<PathBuf> {
    let mut v = Vec::new();
    let mut pila = vec![base.to_path_buf()];
    while let Some(d) = pila.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                pila.push(p);
            } else if p.extension().and_then(|e| e.to_str()).is_some_and(|e| ext.iter().any(|x| e.eq_ignore_ascii_case(x))) {
                v.push(p);
            }
        }
    }
    v.sort();
    v
}

/// Il nome della sottocartella: il percorso relativo con «__» al posto delle barre.
fn cartella(out: &Path, base: &Path, p: &Path) -> PathBuf {
    let rel = p.strip_prefix(base).unwrap_or(p).to_string_lossy().replace(['/', '\\'], "__");
    let d = out.join(rel);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn scrive_le_uscite_dei_dati() {
    let Some(out) = var("CEDRO_BANCO_OUT") else {
        eprintln!("CEDRO_BANCO_OUT non impostata: banco saltato");
        return;
    };
    let mut scritti = 0;
    let mut rifiutati = Vec::new();
    if let Some(base) = var("CEDRO_FCSPARSER") {
        for f in tutti(&base, &["fcs", "lmd"]) {
            // Due giri: senza compensazione (valori come nel file) e con (contro flowutils).
            for (sotto, compensa) in [("grezzo", false), ("compensato", true)] {
                let d = cartella(&out.join("fcs").join(sotto), &base, &f);
                let mut o = Options::default();
                o.citometria.excel = true;
                o.citometria.csv = true;
                o.citometria.grafico = true;
                o.citometria.anonimo = true;
                o.citometria.compensa = compensa;
                match perform_with(&f, "citometria", 90, Some(&d), &o) {
                    Ok(_) => scritti += 1,
                    Err(e) => rifiutati.push(format!("{} ({sotto}): {}", f.display(), e.0)),
                }
            }
        }
    }
    if let Some(base) = var("CEDRO_BIOPYTHON") {
        for f in tutti(&base, &["ab1", "abi", "scf"]) {
            let d = cartella(&out.join("sanger"), &base, &f);
            let mut o = Options::default();
            o.sequenze = cedro::sequenze::Scelte { fasta: true, fastq: true, pdf: true, testo: true, excel: true, png: true, taglia: false, inverso: false };
            match perform_with(&f, "sequenze", 90, Some(&d), &o) {
                Ok(_) => scritti += 1,
                Err(e) => rifiutati.push(format!("{}: {}", f.display(), e.0)),
            }
            // L'SCF che Cedro scrive dalla corsa, per io_lib.
            if let Ok(s) = cedro::sequenze::leggi_byte(&std::fs::read(&f).unwrap()) {
                if !s.is_empty() {
                    std::fs::write(d.join("cedro.scf"), cedro::sequenze::scf::scrivi(&s)).unwrap();
                }
            }
        }
    }
    // I rifiuti non fanno fallire qui: li giudica riapri_dati.py (un file rovinato DEVE essere rifiutato).
    std::fs::write(out.join("rifiutati.txt"), rifiutati.join("\n")).unwrap();
    eprintln!("banco dati: {scritti} giri scritti, {} rifiutati", rifiutati.len());
    assert!(scritti > 0, "nessuna uscita scritta: mancano CEDRO_FCSPARSER/CEDRO_BIOPYTHON?");
}
