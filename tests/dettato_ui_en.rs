//! «Detta dal vivo» in inglese: nessun testo deve restare in italiano (a parte quello dettato, che è del medico).
//! La lingua è una sola per tutto il processo, per questo la prova sta in un file a parte.

mod dettato_comune;

use cedro::i18n::{misses, record_misses, set, Lang};

/// Un testo già tradotto che ripassa dal traduttore (la cornice traduce due volte): è uno dei testi inglesi.
fn gia_inglese(m: &str) -> bool {
    let tsv = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/i18n/en.tsv")).unwrap();
    tsv.lines().filter_map(|l| l.split_once('\t')).any(|(_, en)| combacia(en, m))
}

/// `en` con i `{}` (o `{1}`, `{2}`…) presi come «qualsiasi testo».
fn combacia(en: &str, m: &str) -> bool {
    let mut pezzi = Vec::new();
    let mut resto = en;
    while let Some(i) = resto.find('{') {
        let Some(j) = resto[i..].find('}') else { break };
        pezzi.push(&resto[..i]);
        resto = &resto[i + j + 1..];
    }
    pezzi.push(resto);
    if pezzi.len() == 1 {
        return en == m;
    }
    let Some(mut r) = m.strip_prefix(pezzi[0]) else { return false };
    for (k, p) in pezzi.iter().enumerate().skip(1) {
        if k == pezzi.len() - 1 {
            return r.ends_with(p);
        }
        match r.find(p) {
            Some(i) if !p.is_empty() => r = &r[i + p.len()..],
            _ if p.is_empty() => {}
            _ => return false,
        }
    }
    true
}

#[test]
fn nessun_testo_resta_in_italiano() {
    cedro::i18n::fix();
    set(Lang::En);
    record_misses(true);
    dettato_comune::giro("dettato-en");
    // Il testo dettato resta com'è; la cornice qui si traduce due volte.
    const UGUALI: [&str; 13] = ["Leiomiosarcoma", "Cedro", "4 Labs", "Home", "Jobs", "Word", "PDF", "DOCX", "TXT", "FLAC", "WAV", "MP3", "F9"];
    let mancano: Vec<String> = misses()
        .into_iter()
        .filter(|m| m.chars().count() > 1 && !UGUALI.contains(&m.as_str()) && !gia_inglese(m))
        .collect();
    assert!(mancano.is_empty(), "testi rimasti in italiano:\n{}", mancano.join("\n"));
}
