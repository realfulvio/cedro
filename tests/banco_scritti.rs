//! Banco «riapri altrove» dei dati di Cedro 4 Labs: scrive TUTTE le uscite di citometria e sequenze
//! dai file d'esempio pubblici, perché `tools/banco-formati/riapri_dati.py` le riapra con programmi
//! che non sono Cedro (fcsparser, FlowIO, flowutils, Biopython, io_lib, openpyxl, qpdf).
//!
//! `CEDRO_BANCO_OUT=/cartella CEDRO_FCSPARSER=… CEDRO_BIOPYTHON=… cargo test --release --test banco_scritti`
//! Senza `CEDRO_BANCO_OUT` la prova si salta.
//!
//! Con `CEDRO_VETRINO` (il vetrino di prova col suo .geojson accanto) e `CEDRO_ALLOTROPY` scrive anche
//! tutte le voci dei vetrini e degli strumenti. Ogni messaggio (riuscito o errore) si traduce poi nelle
//! cinque lingue di Cedro: un pezzo rimasto in italiano o una virgola decimale in inglese fanno fallire.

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
    cedro::i18n::fix();
    cedro::i18n::set(cedro::i18n::Lang::It);
    let mut scritti = 0;
    let mut rifiutati = Vec::new();
    let mut messaggi: Vec<String> = Vec::new();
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
                    Ok(r) => {
                        scritti += 1;
                        messaggi.push(r.message);
                    }
                    Err(e) => {
                        messaggi.push(e.0.clone());
                        rifiutati.push(format!("{} ({sotto}): {}", f.display(), e.0));
                    }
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
                Ok(r) => {
                    scritti += 1;
                    messaggi.push(r.message);
                }
                Err(e) => {
                    messaggi.push(e.0.clone());
                    rifiutati.push(format!("{}: {}", f.display(), e.0));
                }
            }
            // L'SCF che Cedro scrive dalla corsa, per io_lib.
            if let Ok(s) = cedro::sequenze::leggi_byte(&std::fs::read(&f).unwrap()) {
                if !s.is_empty() {
                    std::fs::write(d.join("cedro.scf"), cedro::sequenze::scf::scrivi(&s)).unwrap();
                }
            }
        }
    }
    // Le voci dei vetrini sul vetrino di prova (con le annotazioni QuPath accanto): qui contano i messaggi,
    // i file li giudica banco_vetrini.sh.
    if let Some(v) = var("CEDRO_VETRINO") {
        for voce in ["svs", "ometiff", "ndpi", "dicomwsi", "tiles", "mitosi", "consult", "strip", "qpmisure", "qpritagli", "qpgeojson", "vetrino_vista", "png", "jpeg", "tiff"] {
            let d = out.join("vetrino").join(voce);
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            match perform_with(&v, voce, 90, Some(&d), &Options::default()) {
                Ok(r) => messaggi.push(r.message),
                Err(e) => messaggi.push(e.0),
            }
        }
    }
    // I DICOM d'esempio di pydicom: immagine, copia anonima e cartella.
    if let Some(base) = var("CEDRO_PYDICOM") {
        for f in tutti(&base, &["dcm"]) {
            for voce in ["png", "jpeg", "strip"] {
                let d = cartella(&out.join("dicom").join(voce), &base, &f);
                match perform_with(&f, voce, 90, Some(&d), &Options::default()) {
                    Ok(r) => messaggi.push(r.message),
                    Err(e) => messaggi.push(e.0),
                }
            }
        }
    }
    // Gli strumenti: ogni file d'esempio di allotropy (anche quelli che Cedro rifiuta: il rifiuto si legge).
    if let Some(base) = var("CEDRO_ALLOTROPY").map(|p| p.join("tests/parsers")) {
        let d = out.join("strumenti");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        for f in tutti(&base, &["csv", "txt", "xlsx", "xls", "xml", "tsv", "json", "asc", "dat", "rslt", "xlsm"]) {
            if f.to_string_lossy().contains(".json") && f.to_string_lossy().contains("testdata") && f.extension().is_some_and(|e| e == "json") {
                // I JSON di testdata sono i risultati attesi di allotropy, non file di strumenti.
                continue;
            }
            match perform_with(&f, "strumento", 90, Some(&d), &Options::default()) {
                Ok(r) => messaggi.push(r.message),
                Err(e) => messaggi.push(e.0),
            }
        }
    }
    let lingue = controlla_lingue(&messaggi);
    std::fs::write(out.join("traduzioni.txt"), lingue.join("\n")).unwrap();
    // I rifiuti non fanno fallire qui: li giudica riapri_dati.py (un file rovinato DEVE essere rifiutato).
    std::fs::write(out.join("rifiutati.txt"), rifiutati.join("\n")).unwrap();
    eprintln!("banco dati: {scritti} giri scritti, {} rifiutati", rifiutati.len());
    assert!(scritti > 0, "nessuna uscita scritta: mancano CEDRO_FCSPARSER/CEDRO_BIOPYTHON?");
    assert!(lingue.is_empty(), "{} messaggi non tradotti bene:\n{}", lingue.len(), lingue.join("\n"));
}

/// Parole che ci sono solo in italiano (non in inglese, spagnolo, tedesco, francese o portoghese).
const SOLO_ITALIANE: &[&str] = &[
    "di", "della", "delle", "dello", "degli", "dalle", "dagli", "dal", "nella", "nelle", "nel", "sul", "sulla", "alla", "agli",
    "sono", "senza", "anche", "ogni", "più", "già", "perché", "quando", "questo", "questa", "oppure", "tra", "fra", "vuoto", "vuota",
    "lasciate", "lasciati", "livelli", "livello", "regioni", "oggetti", "oggetto", "classi", "ritagli", "tolti", "tolto", "tolta",
    "vetrino", "vetrini", "vetro", "misure", "aree", "descrizioni", "etichetta", "utente", "tessere", "elenco", "campi", "suggerita",
    "nuclei", "conta", "dove", "eventi", "canali", "canale", "grafici", "sequenza", "basi", "qualità", "scritto", "scritti", "scritta",
    "letto", "letti", "pozzetti", "pozzetto", "campioni", "campione", "misura", "picchi", "picco", "corsa", "corse", "rifiutato",
    "illeggibile", "manca", "mancano", "cartella", "foglio", "fogli", "righe", "riga", "colonna", "valori", "valore",
];

/// Ogni messaggio in ogni lingua: i pezzi rimasti in italiano e, in inglese, la virgola decimale («1,4 MB»).
/// Un messaggio uguale a meno dei numeri conta una volta sola.
fn controlla_lingue(messaggi: &[String]) -> Vec<String> {
    use cedro::i18n::{set, tr, Lang};
    let modello = |s: &str| s.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect::<String>();
    let mut visti = std::collections::BTreeSet::new();
    let mut fuori = Vec::new();
    for l in [Lang::En, Lang::Es, Lang::De, Lang::Fr, Lang::Pt] {
        set(l);
        for m in messaggi {
            if !visti.insert((l.code(), modello(m))) {
                continue;
            }
            let t = tr(m).into_owned();
            // I nomi di file che Cedro scrive («tessere.csv», «Slidedat.ini») restano come sono.
            let senza_file: Vec<&str> = t.split_whitespace().filter(|w| ![".csv", ".ini", ".json", ".txt", ".xml"].iter().any(|e| w.contains(e))).collect();
            let parole: Vec<String> = senza_file.join(" ").split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty()).map(|w| w.to_lowercase()).collect();
            let mut rimaste: Vec<&str> = SOLO_ITALIANE.iter().copied().filter(|w| parole.iter().any(|p| p == w)).collect();
            rimaste.dedup();
            let virgola = l == Lang::En && virgola_decimale(&t);
            if !rimaste.is_empty() || virgola {
                let perche = if rimaste.is_empty() { "virgola decimale".to_string() } else { format!("italiano: {}", rimaste.join(", ")) };
                fuori.push(format!("[{}] {perche}\n    it: {m}\n    {}: {t}", l.code(), l.code()));
            }
        }
    }
    set(Lang::It);
    fuori
}

/// Un numero con la virgola e una o due cifre dopo («1,4», «0,50»): in inglese è sbagliato («1,234» è un migliaio).
fn virgola_decimale(t: &str) -> bool {
    let b: Vec<char> = t.chars().collect();
    (1..b.len()).any(|i| {
        if b[i] != ',' || !b[i - 1].is_ascii_digit() {
            return false;
        }
        let cifre = b[i + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
        (1..=2).contains(&cifre)
    })
}
