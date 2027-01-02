//! La ruota di Windows sa solo il nome che si legge sotto il cursore, non il file: da quel nome si torna ai file
//! della cartella. Con le estensioni nascoste lo stesso nome può valere per più file («pug» per `pug.jpg` e
//! `pug.webp`): qui escono tutti, poi chi apre la ruota chiede a Esplora file qual è.

use std::path::{Path, PathBuf};

/// I file della cartella che in Esplora file si leggono `etichetta`, in ordine di nome. `mostrato` dice come Esplora
/// file scrive il nome di un file: si chiede solo se più d'uno può essere quello giusto.
pub fn candidati(cartella: &Path, etichetta: &str, mostrato: impl Fn(&Path) -> Option<String>) -> Vec<PathBuf> {
    let cerca = etichetta.to_lowercase();
    let minuscolo = |s: Option<&std::ffi::OsStr>| s.map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
    let Ok(voci) = std::fs::read_dir(cartella) else { return Vec::new() };
    let mut trovati: Vec<PathBuf> = voci
        .flatten()
        .map(|v| v.path())
        .filter(|p| (minuscolo(p.file_name()) == cerca || minuscolo(p.file_stem()) == cerca) && p.is_file())
        .collect();
    if trovati.len() < 2 {
        return trovati;
    }
    trovati.sort();
    let scritti: Vec<PathBuf> = trovati.iter().filter(|p| mostrato(p).is_some_and(|m| m.to_lowercase() == cerca)).cloned().collect();
    if !scritti.is_empty() {
        return scritti;
    }
    match trovati.iter().find(|p| minuscolo(p.file_name()) == cerca) {
        Some(p) => vec![p.clone()],
        None => trovati,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cartella(nome: &str, file: &[&str]) -> PathBuf {
        let dir = crate::engine::private_temp_dir(nome).unwrap();
        for f in file {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        dir
    }

    fn nomi(v: &[PathBuf]) -> Vec<String> {
        v.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect()
    }

    /// Esplora file con le estensioni nascoste.
    fn nascoste(p: &Path) -> Option<String> {
        p.file_stem().map(|s| s.to_string_lossy().into_owned())
    }

    /// Esplora file con le estensioni in vista.
    fn in_vista(p: &Path) -> Option<String> {
        p.file_name().map(|s| s.to_string_lossy().into_owned())
    }

    #[test]
    fn stesso_nome_senza_estensione() {
        let dir = cartella("cedro-prova-cursore-1", &["pug.jpg", "pug.webp", "altro.png"]);
        assert_eq!(nomi(&candidati(&dir, "pug", nascoste)), ["pug.jpg", "pug.webp"]);
        assert_eq!(nomi(&candidati(&dir, "PUG.webp", in_vista)), ["pug.webp"]);
        assert_eq!(nomi(&candidati(&dir, "altro", nascoste)), ["altro.png"]);
        assert!(candidati(&dir, "manca", nascoste).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Con le estensioni nascoste «foto.jpg» è il file `foto.jpg.png`, non `foto.jpg` (che si legge «foto»).
    #[test]
    fn il_nome_scritto_vince_sul_nome_intero() {
        let dir = cartella("cedro-prova-cursore-2", &["foto.jpg", "foto.jpg.png"]);
        assert_eq!(nomi(&candidati(&dir, "foto.jpg", nascoste)), ["foto.jpg.png"]);
        assert_eq!(nomi(&candidati(&dir, "foto.jpg", in_vista)), ["foto.jpg"]);
        assert_eq!(nomi(&candidati(&dir, "foto", nascoste)), ["foto.jpg"]);
        // Se Esplora file non risponde vale il nome intero.
        assert_eq!(nomi(&candidati(&dir, "foto.jpg", |_| None)), ["foto.jpg"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
