//! Il lettore OCR migliore per le lingue latine (accenti compresi): il modello PP-OCRv5 «latin» di PaddleOCR
//! (Apache-2.0), in ONNX, fatto girare da rten. Si scarica la prima volta che serve (circa 8 MB); finché non c'è
//! (o senza internet) resta il lettore di ocrs.
//!
//! Le righe le trova ocrs (il suo modello di rilevamento è buono); questo modello legge una riga alla volta.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use image::{DynamicImage, RgbImage};
use rten::Model;
use rten_tensor::prelude::*;
use rten_tensor::NdTensor;

const BASE: &str = "https://huggingface.co/monkt/paddleocr-onnx/resolve/main/languages/latin/";
const REC_FILE: &str = "latin-ppocrv5-rec.onnx";
const REC_SHA: &str = "614ffc2d6d3902d360fad7f1b0dd455ee45e877069d14c4e51a99dc4ef144409";
const DICT_FILE: &str = "latin-ppocrv5-dict.txt";
const DICT_SHA: &str = "3c0a8a79b612653c25f765271714f71281e4e955962c153e272b7b8c1d2b13ff";
/// L'altezza delle righe per il modello.
const HEIGHT: u32 = 48;

/// Una riga letta: il testo, quanto è sicuro (0-100) e le parole con la loro posizione in orizzontale
/// (da 0 a 1 sulla larghezza della riga).
pub struct ReadLine {
    pub text: String,
    pub conf: f32,
    pub words: Vec<(String, f32, f32, f32)>,
}

pub struct Reader {
    model: Model,
    chars: Vec<String>,
}

/// La cartella dei modelli OCR scaricati.
fn dir() -> PathBuf {
    let base = crate::trascrizione::data_dir();
    base.parent().map(|p| p.join("ocr")).unwrap_or_else(|| base.join("ocr"))
}

/// Vero se il modello è già sul PC.
pub fn ready() -> bool {
    let d = dir();
    d.join(REC_FILE).is_file() && d.join(DICT_FILE).is_file()
}

/// Il lettore, scaricando il modello la prima volta. `None` se non c'è e non si può avere: si usa ocrs.
pub fn reader() -> Option<&'static Reader> {
    static R: OnceLock<Reader> = OnceLock::new();
    static TRIED: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    if std::env::var_os("CEDRO_OCR_OCRS").is_some() {
        return None;
    }
    if let Some(r) = R.get() {
        return Some(r);
    }
    // Un tentativo fallito (niente internet) non si ripete a ogni pagina: si riprova dopo dieci minuti.
    let mut tried = TRIED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(r) = R.get() {
        return Some(r);
    }
    if tried.is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(600)) {
        return None;
    }
    match load() {
        Ok(r) => {
            let _ = R.set(r);
            R.get()
        }
        Err(e) => {
            eprintln!("OCR: {e}");
            *tried = Some(std::time::Instant::now());
            None
        }
    }
}

fn load() -> Result<Reader, String> {
    let d = dir();
    let rec = fetch(&d, REC_FILE, "rec.onnx", REC_SHA)?;
    let dict = fetch(&d, DICT_FILE, "dict.txt", DICT_SHA)?;
    let model = Model::load_file(&rec).map_err(|e| format!("modello OCR: {e}"))?;
    let text = std::fs::read_to_string(&dict).map_err(|e| e.to_string())?;
    Ok(Reader { model, chars: dictionary(&text) })
}

/// Le classi del modello: 0 è «nessun carattere», poi una per riga del dizionario, poi lo spazio.
fn dictionary(text: &str) -> Vec<String> {
    let mut chars = vec![String::new()];
    chars.extend(text.lines().map(|l| l.trim_end_matches('\r').to_string()));
    chars.push(" ".to_string());
    chars
}

/// Il file già scaricato e controllato, o lo scarica (da Hugging Face, o dal suo specchio).
fn fetch(d: &std::path::Path, file: &str, remote: &str, sha: &str) -> Result<PathBuf, String> {
    use sha2::{Digest, Sha256};
    let path = d.join(file);
    let ok = |b: &[u8]| Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect::<String>().eq_ignore_ascii_case(sha);
    if std::fs::read(&path).is_ok_and(|b| ok(&b)) {
        return Ok(path);
    }
    std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    let what = "il modello OCR";
    crate::componenti::prima_download(what, 8_000_000)?;
    let mut last = String::from("nessuna fonte");
    for url in crate::scarico::fonti(&format!("{BASE}{remote}"), true) {
        crate::componenti::scarica(what, 0, 8_000_000);
        let got = crate::scarico::agent().get(&url).call().map_err(|e| e.to_string()).and_then(|r| {
            let mut buf = Vec::new();
            std::io::Read::read_to_end(&mut r.into_reader().take(64 << 20), &mut buf).map_err(|e| e.to_string())?;
            Ok(buf)
        });
        match got {
            Ok(b) if ok(&b) => {
                let part = path.with_extension("part");
                std::fs::write(&part, &b).map_err(|e| e.to_string())?;
                std::fs::rename(&part, &path).map_err(|e| e.to_string())?;
                crate::componenti::fine(what);
                return Ok(path);
            }
            Ok(_) => last = "file diverso da quello atteso".into(),
            Err(e) => last = e,
        }
    }
    crate::componenti::errore(what);
    Err(format!("modello OCR non scaricato: {last}"))
}

use std::io::Read as _;

impl Reader {
    /// Legge una riga (l'immagine ritagliata attorno alla riga).
    pub fn read(&self, line: &DynamicImage) -> Result<ReadLine, String> {
        let gray = line.to_rgb8();
        let (w, h) = gray.dimensions();
        if w < 4 || h < 4 {
            return Ok(ReadLine { text: String::new(), conf: 0.0, words: Vec::new() });
        }
        let nw = ((w as f32 * HEIGHT as f32 / h as f32).round() as u32).clamp(16, 4000);
        let small = image::imageops::resize(&gray, nw, HEIGHT, image::imageops::FilterType::Triangle);
        let input = tensor(&small);
        let out: NdTensor<f32, 3> = self.model.run_one(input.view().into(), None).map_err(|e| format!("OCR: {e}"))?.try_into().map_err(|e| format!("OCR: {e:?}"))?;
        Ok(self.decode(&out))
    }

    /// CTC: per ogni passo la classe più probabile; si tolgono i «nessun carattere» e le ripetizioni.
    fn decode(&self, out: &NdTensor<f32, 3>) -> ReadLine {
        let [_, steps, classes] = out.shape();
        let mut text = String::new();
        let mut probs = Vec::new();
        // (carattere, passo) per mettere le parole al loro posto.
        let mut placed: Vec<(String, usize)> = Vec::new();
        let mut prev = 0usize;
        for t in 0..steps {
            let (mut best, mut p) = (0usize, f32::MIN);
            for c in 0..classes {
                let v = out[[0, t, c]];
                if v > p {
                    p = v;
                    best = c;
                }
            }
            if best != 0 && best != prev {
                if let Some(ch) = self.chars.get(best) {
                    text.push_str(ch);
                    probs.push(p);
                    placed.push((ch.clone(), t));
                }
            }
            prev = best;
        }
        let conf = if probs.is_empty() { 0.0 } else { probs.iter().sum::<f32>() / probs.len() as f32 * 100.0 };
        // Le parole: pezzi tra gli spazi, con il primo e l'ultimo passo e la sicurezza minima delle loro lettere.
        let mut words = Vec::new();
        let mut cur = String::new();
        let (mut from, mut to, mut low) = (0usize, 0usize, 100.0f32);
        for (i, (ch, t)) in placed.iter().enumerate() {
            if ch == " " {
                if !cur.is_empty() {
                    words.push((std::mem::take(&mut cur), from, to, low));
                }
                low = 100.0;
                continue;
            }
            if cur.is_empty() {
                from = *t;
            }
            cur.push_str(ch);
            to = *t;
            low = low.min(probs[i] * 100.0);
        }
        if !cur.is_empty() {
            words.push((cur, from, to, low));
        }
        let s = steps.max(1) as f32;
        let words = words
            .into_iter()
            .map(|(w, a, b, c)| (w, (a as f32 / s - 0.5 / s).max(0.0), ((b + 1) as f32 / s + 0.5 / s).min(1.0), c))
            .collect();
        ReadLine { text: text.trim().to_string(), conf, words }
    }
}

/// L'immagine come il modello la vuole: 1×3×H×W, valori da -1 a 1.
fn tensor(img: &RgbImage) -> NdTensor<f32, 4> {
    let (w, h) = img.dimensions();
    let mut t = NdTensor::zeros([1, 3, h as usize, w as usize]);
    for (x, y, p) in img.enumerate_pixels() {
        for c in 0..3 {
            t[[0, c, y as usize, x as usize]] = p.0[c] as f32 / 127.5 - 1.0;
        }
    }
    t
}

/// Ritaglia una riga dall'immagine con un po' di margine sopra e sotto (il modello legge meglio).
pub fn crop(image: &DynamicImage, x: f32, y: f32, w: f32, h: f32) -> DynamicImage {
    let pad = (h * 0.15).max(2.0);
    let x0 = (x - pad).max(0.0) as u32;
    let y0 = (y - pad).max(0.0) as u32;
    let x1 = ((x + w + pad) as u32).min(image.width());
    let y1 = ((y + h + pad) as u32).min(image.height());
    image.crop_imm(x0, y0, x1.saturating_sub(x0).max(1), y1.saturating_sub(y0).max(1))
}


#[cfg(test)]
mod tests {
    #[test]
    fn the_dictionary_has_nothing_first_and_space_last() {
        let d = super::dictionary("a\nà\nb\n");
        assert_eq!(d.len(), 5);
        assert_eq!(d[0], "");
        assert_eq!(d[2], "à");
        assert_eq!(d[4], " ");
    }
}
