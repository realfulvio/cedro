//! Il laboratorio sui vetrini digitali (.svs, .ndpi, .mrxs): la copia anonima del vetrino (via etichetta e foto del
//! vetrino, via nome, data, ora e utente dalle descrizioni), le tessere per l'intelligenza artificiale,
//! la zona per la conta mitotica (2,37 mm², dieci campi) e il pacchetto per un consulto.

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

use image::{Rgb, RgbImage};

use resvg::usvg;

use crate::svs::Slide;

// ---------------------------------------------------------------------------------------------
// Copia anonima

/// Le voci della descrizione Aperio che possono dire di chi è il vetrino: si cancellano.
const VOCI_PERSONALI: &[&str] = &["Filename", "Date", "Time", "User", "Barcode", "Patient", "Title", "Case", "Accession", "Slide", "Label", "ImageID", "ScanScope ID"];

/// Le stesse voci dentro nomi più lunghi («Patient Name», «SlideID», «Original Filename»): basta una di queste parole.
const PAROLE_PERSONALI: &[&str] = &[
    "filename", "date", "user", "username", "operator", "author", "owner", "barcode", "patient", "title", "case", "accession", "slide", "label", "specimen", "sample", "block",
    "imageid", "birth", "birthdate", "dob", "sex", "gender", "age", "physician", "doctor", "pathologist", "hospital", "institution", "laboratory", "department", "comment", "comments", "note", "notes",
    "description", "email",
];

/// Vero se la voce `chiave` può dire di chi è il vetrino o chi l'ha fatto.
pub(crate) fn chiave_personale(chiave: &str) -> bool {
    let chiave = chiave.trim();
    if VOCI_PERSONALI.iter().any(|p| chiave.eq_ignore_ascii_case(p)) {
        return true;
    }
    // Le parole di «PatientName», «Patient_Name» e «Patient Name» sono le stesse.
    let mut parole = vec![String::new()];
    let mut prima = ' ';
    for c in chiave.chars() {
        if !c.is_alphanumeric() || (c.is_uppercase() && prima.is_lowercase()) {
            parole.push(String::new());
        }
        if c.is_alphanumeric() {
            parole.last_mut().unwrap().extend(c.to_lowercase());
        }
        prima = c;
    }
    parole.retain(|p| !p.is_empty());
    let personale = |p: &str| PAROLE_PERSONALI.contains(&p);
    parole.iter().any(|p| personale(p)) || parole.windows(2).any(|w| personale(&w.concat()) || (w[1] == "name" && matches!(w[0].as_str(), "image" | "animal" | "subject" | "project" | "study" | "file")))
}

struct Voce {
    tag: u16,
    tipo: u16,
    n: u64,
    /// Dove sta il valore (dentro la voce o, se non ci sta, l'indirizzo letto da lì).
    pos_valore: u64,
}

struct Pagina {
    /// Dove comincia la pagina nel file.
    indirizzo: u64,
    /// Dove sta il suo puntatore alla pagina dopo.
    pos_prossima: u64,
    voci: Vec<Voce>,
}

struct Tiff {
    le: bool,
    big: bool,
}

impl Tiff {
    fn u16(&self, b: &[u8]) -> u16 {
        let a = [b[0], b[1]];
        if self.le { u16::from_le_bytes(a) } else { u16::from_be_bytes(a) }
    }
    fn u32(&self, b: &[u8]) -> u32 {
        let a = [b[0], b[1], b[2], b[3]];
        if self.le { u32::from_le_bytes(a) } else { u32::from_be_bytes(a) }
    }
    fn u64(&self, b: &[u8]) -> u64 {
        let a: [u8; 8] = b[..8].try_into().unwrap_or([0; 8]);
        if self.le { u64::from_le_bytes(a) } else { u64::from_be_bytes(a) }
    }
    fn off(&self, b: &[u8]) -> u64 {
        if self.big { self.u64(b) } else { self.u32(b) as u64 }
    }
    fn scrivi_off(&self, v: u64) -> Vec<u8> {
        match (self.big, self.le) {
            (true, true) => v.to_le_bytes().to_vec(),
            (true, false) => v.to_be_bytes().to_vec(),
            (false, true) => (v as u32).to_le_bytes().to_vec(),
            (false, false) => (v as u32).to_be_bytes().to_vec(),
        }
    }
}

fn leggi_a(f: &mut File, pos: u64, n: usize) -> Result<Vec<u8>, String> {
    let mut b = vec![0u8; n];
    f.seek(SeekFrom::Start(pos)).map_err(|e| e.to_string())?;
    f.read_exact(&mut b).map_err(|e| format!("TIFF troncato: {e}"))?;
    Ok(b)
}

fn scrivi_a(f: &mut File, pos: u64, b: &[u8]) -> Result<(), String> {
    f.seek(SeekFrom::Start(pos)).map_err(|e| e.to_string())?;
    f.write_all(b).map_err(|e| e.to_string())
}

/// Quanti byte da `pos` si possono riscrivere restando dentro un file lungo `fine`: si cancellano i pixel
/// che ci sono, il file non si allunga mai. Con un indirizzo o una misura rovinati (0xFFFFFFFF per
/// tessera) la copia anonima cresceva di GB di zeri fino a riempire il disco.
pub(crate) fn dentro_il_file(pos: u64, n: u64, fine: u64) -> u64 {
    if pos >= fine {
        0
    } else {
        n.min(fine - pos)
    }
}

/// Azzera `n` byte da `pos`, solo dentro il file.
fn azzera(f: &mut File, pos: u64, n: u64, fine: u64) -> Result<(), String> {
    let mut resto = dentro_il_file(pos, n, fine);
    let zeri = vec![0u8; resto.min(1 << 20) as usize];
    let mut pos = pos;
    while resto > 0 {
        let k = resto.min(zeri.len() as u64);
        scrivi_a(f, pos, &zeri[..k as usize])?;
        pos += k;
        resto -= k;
    }
    Ok(())
}

/// Toglie da una pagina TIFF chi, dove e quando: autore, computer, XMP e data. Dice se c'era qualcosa oltre alla data.
fn pulisci_testi(f: &mut File, p: &Pagina, fine: u64) -> Result<bool, String> {
    let mut tolto = false;
    for v in p.voci.iter().filter(|v| TAG_PERSONALI.contains(&v.tag) && matches!(v.tipo, 1 | 2 | 7) && v.n > 0 && v.n <= 1 << 24) {
        let vecchio = leggi_a(f, v.pos_valore, v.n as usize)?;
        let nuovo: Vec<u8> = vecchio.iter().map(|b| if *b == 0 { 0 } else { b' ' }).collect();
        if nuovo != vecchio {
            scrivi_a(f, v.pos_valore, &nuovo)?;
            tolto = true;
        }
    }
    // La data (DateTime) è lunga 20 byte: con un conteggio rovinato, fino a 2^64 nei BigTIFF, si chiedeva tutta quella
    // memoria e Cedro si chiudeva, o si scriveva oltre la fine del file.
    for v in p.voci.iter().filter(|v| v.tag == 306 && v.tipo == 2 && v.n > 1) {
        let n = if v.n > 1 << 16 { 20 } else { v.n };
        let n = dentro_il_file(v.pos_valore, n - 1, fine);
        scrivi_a(f, v.pos_valore, &vec![b' '; n as usize])?;
    }
    Ok(tolto)
}

fn misura_tipo(tipo: u16) -> u64 {
    match tipo {
        1 | 2 | 6 | 7 => 1,
        3 | 8 => 2,
        4 | 9 | 11 | 13 => 4,
        5 | 10 | 12 | 16 | 17 | 18 => 8,
        _ => 1,
    }
}

fn pagine(f: &mut File) -> Result<(Tiff, Vec<Pagina>), String> {
    let h = leggi_a(f, 0, 16)?;
    let le = match &h[..2] {
        b"II" => true,
        b"MM" => false,
        _ => return Err("non è un TIFF".into()),
    };
    let t0 = Tiff { le, big: false };
    let big = match t0.u16(&h[2..4]) {
        42 => false,
        43 => true,
        _ => return Err("non è un TIFF".into()),
    };
    let t = Tiff { le, big };
    let mut pos = if big { t.u64(&h[8..16]) } else { t.u32(&h[4..8]) as u64 };
    let (dim_n, dim_voce, dim_off) = if big { (8usize, 20u64, 8usize) } else { (2usize, 12u64, 4usize) };
    let lunghezza = f.metadata().map_err(|e| e.to_string())?.len();
    let mut out = Vec::new();
    while pos != 0 && out.len() < 10_000 {
        let nb = leggi_a(f, pos, dim_n)?;
        let n = if big { t.u64(&nb) } else { t.u16(&nb) as u64 };
        // Il numero di voci viene dal file: deve starci, prima di prendere la memoria.
        if n.checked_mul(dim_voce).is_none_or(|b| b > lunghezza) {
            return Err("TIFF rovinato: pagina con troppe voci".into());
        }
        let corpo = leggi_a(f, pos + dim_n as u64, (n * dim_voce) as usize + dim_off)?;
        let mut voci = Vec::new();
        for i in 0..n as usize {
            let e = &corpo[i * dim_voce as usize..];
            let tag = t.u16(&e[0..2]);
            let tipo = t.u16(&e[2..4]);
            let cnt = if big { t.u64(&e[4..12]) } else { t.u32(&e[4..8]) as u64 };
            let campo = pos + dim_n as u64 + i as u64 * dim_voce + if big { 12 } else { 8 };
            // Un conteggio assurdo (fino a 2^64 nei BigTIFF) non deve sforare: il valore sta comunque fuori.
            let dentro = misura_tipo(tipo).saturating_mul(cnt) <= dim_off as u64;
            let pos_valore = if dentro { campo } else { t.off(&e[if big { 12 } else { 8 }..]) };
            voci.push(Voce { tag, tipo, n: cnt, pos_valore });
        }
        let prossima = t.off(&corpo[(n * dim_voce) as usize..]);
        out.push(Pagina { indirizzo: pos, pos_prossima: pos + dim_n as u64 + n * dim_voce, voci });
        pos = prossima;
    }
    Ok((t, out))
}

fn interi(f: &mut File, t: &Tiff, v: &Voce) -> Result<Vec<u64>, String> {
    let m = misura_tipo(v.tipo);
    if m.checked_mul(v.n).is_none_or(|b| b > f.metadata().map(|x| x.len()).unwrap_or(0)) {
        return Err("TIFF rovinato: elenco più grande del file".into());
    }
    let b = leggi_a(f, v.pos_valore, (m * v.n) as usize)?;
    Ok((0..v.n as usize)
        .map(|i| {
            let s = &b[i * m as usize..];
            // Si legge quanto è grande il tipo: un elenco di indirizzi scritto a byte (file rovinato)
            // non deve far leggere 4 byte dove ce n'è uno.
            match (v.tipo, m) {
                (_, 1) => s[0] as u64,
                (_, 2) => t.u16(s) as u64,
                (16 | 18, _) => t.u64(s),
                _ => t.u32(s) as u64,
            }
        })
        .collect())
}

/// Il primo numero della voce `tag`, se c'è e si legge.
fn numero_di(f: &mut File, t: &Tiff, p: &Pagina, tag: u16) -> Option<u64> {
    let v = p.voci.iter().find(|v| v.tag == tag)?;
    interi(f, t, v).ok()?.first().copied()
}

/// Vero se `b` ha le proporzioni di `a` (a meno del 3%).
fn stessa_forma(f: &mut File, t: &Tiff, a: &Pagina, b: &Pagina) -> bool {
    let mut forma = |p: &Pagina| Some(numero_di(f, t, p, 256)? as f64 / (numero_di(f, t, p, 257).filter(|h| *h > 0)? as f64));
    match (forma(a), forma(b)) {
        (Some(x), Some(y)) => (x / y - 1.0).abs() < 0.03,
        _ => false,
    }
}

/// La descrizione con i valori delle voci personali sostituiti da spazi (stessa lunghezza, così il
/// file non si sposta di un byte).
#[cfg(test)]
fn pulisci_descrizione(desc: &str) -> String {
    String::from_utf8_lossy(&pulisci_byte(desc.as_bytes())).into_owned()
}

/// Come `pulisci_descrizione`, sui byte: una descrizione con lettere non UTF-8 (Latin-1) si pulisce
/// lo stesso, senza cambiare lunghezza.
fn pulisci_byte(desc: &[u8]) -> Vec<u8> {
    let mut out = desc.to_vec();
    let mut inizio = 0;
    for (k, parte) in desc.split(|b| *b == b'|').enumerate() {
        if let Some(uguale) = parte.iter().position(|b| *b == b'=') {
            let chiave = String::from_utf8_lossy(&parte[..uguale]);
            // Il primo pezzo è l'intestazione («Aperio Image Library … JPEG/RGB Q=30»), non una voce.
            if chiave_personale(&chiave) && !(k == 0 && chiave.contains('\n')) {
                for b in &mut out[inizio + uguale + 1..inizio + parte.len()] {
                    // Lo zero finale del testo TIFF resta.
                    if *b != 0 {
                        *b = b' ';
                    }
                }
            }
        }
        inizio += parte.len() + 1;
    }
    out
}

/// Le voci TIFF di testo che possono dire chi ha scansionato o di chi è il vetrino: DocumentName,
/// PageName, Artist, HostComputer e l'XMP. Diventano spazi.
const TAG_PERSONALI: &[u16] = &[269, 285, 315, 316, 700];

/// Rende anonimo, sul posto, il vetrino `path` (una copia: l'originale non si tocca mai): toglie
/// l'etichetta e la foto del vetrino intero (spesso con nome e codice del caso) azzerandone i pixel,
/// e cancella nome del file, data, ora, utente e codici dalle descrizioni. Dice cosa ha tolto.
pub fn anonimizza_sul_posto(path: &Path) -> Result<Vec<&'static str>, String> {
    let mut f = OpenOptions::new().read(true).write(true).open(path).map_err(|e| e.to_string())?;
    let (t, pag) = pagine(&mut f)?;
    let fine = f.metadata().map_err(|e| e.to_string())?.len();
    let mut tolti = Vec::new();
    let mut via = Vec::new();
    for (i, p) in pag.iter().enumerate() {
        let desc_voce = p.voci.iter().find(|v| v.tag == 270);
        let desc_byte = match desc_voce {
            Some(v) if v.n <= 1 << 24 => leggi_a(&mut f, v.pos_valore, v.n as usize)?,
            _ => Vec::new(),
        };
        let desc = String::from_utf8_lossy(&desc_byte).into_owned();
        let tessere = p.voci.iter().any(|v| v.tag == 322);
        // Le foto a strisce dopo la prima pagina: l'etichetta e la foto del vetrino si riconoscono dalla descrizione o, se
        // non lo dice, dal tipo di pagina. Resta solo la miniatura, che negli Aperio è la seconda pagina e ha la forma
        // del vetrino: un'altra foto senza nome potrebbe essere un'etichetta, e in una copia anonima non ci va.
        let foto = if tessere || i == 0 {
            None
        } else {
            let sotto = numero_di(&mut f, &t, p, 254).unwrap_or(0) as u32;
            let miniatura = i == 1 && (sotto == 0 || desc.contains("->") || stessa_forma(&mut f, &t, &pag[0], p));
            crate::svs::foto_extra(&desc, i, sotto).or((!miniatura).then_some(if sotto == 1 { "label" } else { "macro" }))
        };
        if let Some(foto) = foto {
            let cosa = if foto == "label" { "etichetta" } else { "foto del vetrino" };
            if !tolti.contains(&cosa) {
                tolti.push(cosa);
            }
            // I pixel diventano zeri: anche chi legge il file a mano non li ritrova.
            let off = p.voci.iter().find(|v| v.tag == 273 || v.tag == 324);
            let cnt = p.voci.iter().find(|v| v.tag == 279 || v.tag == 325);
            if let (Some(o), Some(c)) = (off, cnt) {
                let (o, c) = (interi(&mut f, &t, o)?, interi(&mut f, &t, c)?);
                for (o, c) in o.iter().zip(&c) {
                    azzera(&mut f, *o, *c, fine)?;
                }
            }
            // Scollegare la pagina lascia i metadati nei byte del file. Cancella
            // tutta la descrizione e pulisci anche qui i tag personali e la data.
            if let Some(v) = desc_voce {
                azzera(&mut f, v.pos_valore, v.n, fine)?;
            }
            via.push(i);
        } else if let Some(v) = desc_voce {
            let pulita = pulisci_byte(&desc_byte);
            if pulita != desc_byte && desc_byte.len() == v.n as usize {
                scrivi_a(&mut f, v.pos_valore, &pulita)?;
                if !tolti.contains(&"nome, data e utente dalle descrizioni") {
                    tolti.push("nome, data e utente dalle descrizioni");
                }
            }
        }
        if pulisci_testi(&mut f, p, fine)? && !tolti.contains(&"autore, computer e XMP") {
            tolti.push("autore, computer e XMP");
        }
    }
    // Le pagine tolte escono dalla catena: ogni pagina rimasta punta alla prossima rimasta.
    let buone: Vec<usize> = (0..pag.len()).filter(|i| !via.contains(i)).collect();
    for (k, &i) in buone.iter().enumerate() {
        let dopo = buone.get(k + 1).map(|&j| pag[j].indirizzo).unwrap_or(0);
        scrivi_a(&mut f, pag[i].pos_prossima, &t.scrivi_off(dopo))?;
    }
    f.flush().map_err(|e| e.to_string())?;
    Ok(tolti)
}


/// Le pagine `pagine` di un TIFF (le miniature di un Olympus .vsi) diventano bianche, senza toglierle
/// dalla catena (i lettori VSI le contano); autore e data spariscono da tutte le pagine.
pub(crate) fn sbianca_pagine(path: &Path, pagine: &[usize]) -> Result<Vec<&'static str>, String> {
    let mut f = OpenOptions::new().read(true).write(true).open(path).map_err(|e| e.to_string())?;
    let (t, pag) = self::pagine(&mut f)?;
    let fine = f.metadata().map_err(|e| e.to_string())?.len();
    let mut tolti = Vec::new();
    for (i, p) in pag.iter().enumerate() {
        if pagine.contains(&i) {
            let valore = |tag: u16| p.voci.iter().find(|v| v.tag == tag);
            let off = p.voci.iter().find(|v| v.tag == 273 || v.tag == 324);
            let cnt = p.voci.iter().find(|v| v.tag == 279 || v.tag == 325);
            let compressione = match valore(259) {
                Some(v) => interi(&mut f, &t, v)?.first().copied().unwrap_or(1),
                None => 1,
            };
            let misure = (valore(256).map(|v| interi(&mut f, &t, v)), valore(257).map(|v| interi(&mut f, &t, v)));
            let (w, h) = match misure {
                (Some(Ok(w)), Some(Ok(h))) => (w.first().copied().unwrap_or(64) as u32, h.first().copied().unwrap_or(64) as u32),
                _ => (64, 64),
            };
            // Un JPEG bianco delle stesse misure, se ci sta al posto dei pixel; se no zeri. Senza compressione, bianco.
            let mut bianco = Vec::new();
            if compressione == 7 && w > 0 && h > 0 && w <= 16384 && h <= 16384 {
                image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bianco, 50)
                    .encode_image(&RgbImage::from_pixel(w, h, image::Rgb([255, 255, 255])))
                    .map_err(|e| e.to_string())?;
            }
            if let (Some(o), Some(c)) = (off, cnt) {
                let (o, c) = (interi(&mut f, &t, o)?, interi(&mut f, &t, c)?);
                let una_striscia = o.len() == 1;
                for (o, c) in o.iter().zip(&c) {
                    let c = dentro_il_file(*o, *c, fine);
                    if c == 0 {
                        continue;
                    }
                    let mut dati = if una_striscia && !bianco.is_empty() && bianco.len() as u64 <= c { bianco.clone() } else { Vec::new() };
                    let riempi = if compressione == 1 { 255 } else { 0 };
                    dati.resize(c.min(1 << 28) as usize, riempi);
                    scrivi_a(&mut f, *o, &dati)?;
                }
            }
            if i == 0 {
                tolti.push("foto del vetrino");
            } else if !tolti.contains(&"etichetta") {
                tolti.push("etichetta");
            }
        }
        if pulisci_testi(&mut f, p, fine)? && !tolti.contains(&"autore, computer e XMP") {
            tolti.push("autore, computer e XMP");
        }
    }
    f.flush().map_err(|e| e.to_string())?;
    Ok(tolti)
}

/// L'estensione giusta per la copia del vetrino: quella del suo formato.
pub fn estensione(path: &Path) -> &'static str {
    if crate::mrxs::is_mirax(path) {
        "mrxs"
    } else if crate::engine::extension(path) == "vsi" {
        "vsi"
    } else if crate::dicom::wsi::is_wsi(path) {
        "dcm"
    } else if crate::ndpi::is_ndpi(path) {
        "ndpi"
    } else {
        "svs"
    }
}

/// La copia anonima del vetrino in `out` (l'originale resta com'era). Per un MIRAX `out` è il
/// `.mrxs` e accanto nasce la sua cartella dei dati.
pub fn copia_anonima(path: &Path, out: &Path) -> Result<Vec<&'static str>, String> {
    if crate::mrxs::is_mirax(path) {
        return crate::mrxs::copia_anonima(path, out);
    }
    if crate::engine::extension(path) == "vsi" {
        return crate::vsi::copia_anonima(path, out);
    }
    if crate::dicom::wsi::is_wsi(path) {
        return crate::dicom::wsi::copia_anonima(path, out);
    }
    fs::copy(path, out).map_err(|e| e.to_string())?;
    let fatto = if crate::ndpi::is_ndpi(path) { crate::ndpi::anonimizza_sul_posto(out) } else { anonimizza_sul_posto(out) };
    fatto.inspect_err(|_| {
        let _ = fs::remove_file(out);
    })
}

// ---------------------------------------------------------------------------------------------
// Tessere per l'intelligenza artificiale

/// Le scelte delle tessere.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "android-worker", derive(serde::Serialize, serde::Deserialize))]
pub struct Tessere {
    /// Il lato di una tessera in pixel (256 o 512).
    pub lato: u32,
    /// L'ingrandimento voluto (20 = 0,5 µm/pixel, 10 = 1 µm/pixel); 0 = come scansionato.
    pub ingrandimento: u32,
    /// Solo le tessere con almeno metà di tessuto (niente vetro bianco).
    pub solo_tessuto: bool,
    /// JPEG (più leggere) invece di PNG.
    pub jpeg: bool,
}

impl Default for Tessere {
    fn default() -> Self {
        Tessere { lato: 256, ingrandimento: 20, solo_tessuto: true, jpeg: false }
    }
}

/// Il colore del vetro del vetrino: il colore più frequente della panoramica, se è chiaro. Il vetro
/// non è sempre bianco (gli Hamamatsu lo fanno beige, circa 205,194,182): senza saperlo il vetro
/// colorato conterebbe come tessuto.
pub(crate) fn colore_vetro(s: &Slide, path: &Path) -> [u8; 3] {
    let Ok(img) = s.preview(path, 1024) else { return [255; 3] };
    let mut conta = vec![0u32; 1 << 15];
    for p in img.pixels() {
        conta[((p[0] as usize >> 3) << 10) | ((p[1] as usize >> 3) << 5) | (p[2] as usize >> 3)] += 1;
    }
    let (i, _) = conta.iter().enumerate().max_by_key(|(_, n)| **n).unwrap_or((0, &0));
    let c = [((i >> 10) as u8) << 3 | 4, (((i >> 5) & 31) as u8) << 3 | 4, ((i & 31) as u8) << 3 | 4];
    // Un fondo scuro vuol dire che il vetrino è quasi tutto tessuto (o è una fluorescenza): si tiene il bianco.
    if c.iter().map(|v| *v as u32).sum::<u32>() / 3 >= 160 {
        c
    } else {
        [255; 3]
    }
}

/// Quanto di un'immagine è tessuto: pixel colorati (l'ematossilina e l'eosina lo sono, il vetro
/// e la polvere no), non bianchi e diversi dal colore del vetro.
fn tessuto(img: &[u8], vetro: [u8; 3]) -> f32 {
    let n = img.len() / 3;
    if n == 0 {
        return 0.0;
    }
    let mut t = 0usize;
    for p in img.chunks_exact(3) {
        let (mx, mn) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
        let dal_vetro = (0..3).map(|k| (p[k] as i32 - vetro[k] as i32).abs()).max().unwrap_or(0);
        if mx - mn >= 20 && mn < 230 && dal_vetro >= 25 {
            t += 1;
        }
    }
    t as f32 / n as f32
}

/// Il livello da leggere e quanto rimpicciolire per avere i micron per pixel voluti.
fn livello_per(s: &Slide, um_voluti: Option<f64>) -> (usize, f64) {
    let (Some(mpp), Some(voluti)) = (s.mpp.map(f64::from), um_voluti) else { return (0, 1.0) };
    let pieno = s.full().width as f64;
    // Il livello più piccolo che è ancora almeno fine quanto serve.
    let mut scelto = (0usize, voluti / mpp);
    for (i, l) in s.levels.iter().enumerate() {
        let um = mpp * pieno / l.width as f64;
        if um <= voluti * 1.02 {
            scelto = (i, (voluti / um).max(1.0));
        }
    }
    scelto
}

/// Un numero per i messaggi: 0,499; 20.
fn super_num(v: f64) -> String {
    format!("{v:.3}").trim_end_matches('0').trim_end_matches('.').replace('.', ",")
}

/// Fatto delle tessere.
pub struct TessereFatte {
    pub scritte: usize,
    pub scartate: usize,
    pub um_per_px: Option<f64>,
}

/// Taglia il vetrino in tessere `lato`×`lato` dentro la cartella `dir`, con un `tessere.csv` (nome,
/// x e y nel livello pieno, micron per pixel, quanto tessuto). Si legge una fila alla volta.
pub fn tessere(path: &Path, dir: &Path, base: &str, o: &Tessere, avanzamento: &dyn Fn(f32)) -> Result<TessereFatte, String> {
    let s = Slide::open(path)?;
    let voluti = (o.ingrandimento > 0).then(|| 10.0 / o.ingrandimento as f64);
    if voluti.is_some() && s.mpp.is_none() {
        return Err("il vetrino non dice quanto è grande un pixel: scegli «Come scansionato»".into());
    }
    let (livello, scala) = livello_per(&s, voluti);
    // Più ingrandimento di quello della scansione vorrebbe dire pixel inventati (interpolati), con
    // un'etichetta di micron falsa: per un dataset di AI è un errore.
    if let (Some(v), Some(mpp)) = (voluti, s.mpp) {
        if scala < 0.98 {
            let scansione = s.magnification.map(|m| format!("{}x, ", super_num(m as f64))).unwrap_or_default();
            return Err(format!(
                "il vetrino è scansionato a {scansione}{} µm per pixel: le tessere a {}x ({} µm per pixel) avrebbero pixel inventati. Scegli un ingrandimento più basso o «Come scansionato»",
                super_num(mpp as f64),
                o.ingrandimento,
                super_num(v)
            ));
        }
    }
    let l = s.levels[livello].clone();
    let vetro = colore_vetro(&s, path);
    let sorgente = ((o.lato as f64 * scala).round() as u32).max(1);
    let giu = s.full().width as f64 / l.width as f64;
    // I micron veri di un pixel della tessera: quelli del livello per i pixel presi diviso il lato.
    let um = s.mpp.map(|m| m as f64 * giu * sorgente as f64 / o.lato as f64);
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut csv = String::from("file;x;y;lato_px;um_per_px;tessuto\n");
    let (mut scritte, mut scartate) = (0usize, 0usize);
    let colonne = l.width / sorgente;
    let righe = l.height / sorgente;
    if colonne == 0 || righe == 0 {
        return Err("il vetrino è più piccolo di una tessera".into());
    }
    let ext = if o.jpeg { "jpg" } else { "png" };
    let fila = sorgente as usize * l.width as usize * 3;
    let mut banda: Vec<u8> = Vec::with_capacity(fila);
    let mut riga_banda = 0u32;
    let w = l.width as usize * 3;
    let mut errore: Option<String> = None;
    s.read_rows(path, livello, |_, rows| {
        let mut rows = rows;
        while !rows.is_empty() && riga_banda < righe {
            let manca = fila - banda.len();
            let prendi = manca.min(rows.len());
            banda.extend_from_slice(&rows[..prendi]);
            rows = &rows[prendi..];
            if banda.len() == fila {
                // Una fila di tessere: si scrivono in parallelo.
                let y0 = riga_banda * sorgente;
                let fatte: Vec<Result<Option<(String, f32)>, String>> = std::thread::scope(|sc| {
                    let lavori = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(colonne as usize).max(1);
                    let per = (colonne as usize).div_ceil(lavori);
                    let banda = &banda;
                    let hs: Vec<_> = (0..lavori)
                        .map(|k| {
                            sc.spawn(move || {
                                let mut v = Vec::new();
                                for c in (k * per)..((k + 1) * per).min(colonne as usize) {
                                    let x0 = c * sorgente as usize;
                                    let mut px = Vec::with_capacity(sorgente as usize * sorgente as usize * 3);
                                    for r in 0..sorgente as usize {
                                        let a = r * w + x0 * 3;
                                        px.extend_from_slice(&banda[a..a + sorgente as usize * 3]);
                                    }
                                    let t = tessuto(&px, vetro);
                                    if o.solo_tessuto && t < 0.5 {
                                        v.push(Ok(None));
                                        continue;
                                    }
                                    let mut img = RgbImage::from_raw(sorgente, sorgente, px).expect("misure");
                                    if sorgente != o.lato {
                                        img = crate::imgfmt::ridimensiona_rgb(&img, o.lato, o.lato, image::imageops::FilterType::Triangle);
                                    }
                                    let (xp, yp) = ((x0 as f64 * giu).round() as u64, (y0 as f64 * giu).round() as u64);
                                    let nome = format!("{base}_x{xp}_y{yp}.{ext}");
                                    let r = if o.jpeg {
                                        let mut b = Vec::new();
                                        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut b, 90)
                                            .encode_image(&img)
                                            .map_err(|e| e.to_string())
                                            .and_then(|_| fs::write(dir.join(&nome), b).map_err(|e| e.to_string()))
                                    } else {
                                        img.save_with_format(dir.join(&nome), image::ImageFormat::Png).map_err(|e| e.to_string())
                                    };
                                    v.push(r.map(|_| Some((format!("{nome};{xp};{yp}"), t))));
                                }
                                v
                            })
                        })
                        .collect();
                    hs.into_iter().flat_map(|h| h.join().unwrap_or_else(|_| vec![Err("tessera non scritta".into())])).collect()
                });
                for r in fatte {
                    match r {
                        Ok(Some((riga, t))) => {
                            scritte += 1;
                            let um = um.map(|u| format!("{u:.4}")).unwrap_or_default();
                            csv.push_str(&format!("{riga};{};{um};{:.2}\n", o.lato, t));
                        }
                        Ok(None) => scartate += 1,
                        Err(e) => {
                            errore.get_or_insert(e);
                        }
                    }
                }
                if let Some(e) = &errore {
                    return Err(e.clone());
                }
                banda.clear();
                riga_banda += 1;
                avanzamento(riga_banda as f32 / righe as f32 * 0.98);
            }
        }
        Ok(())
    })?;
    if let Some(e) = errore {
        return Err(e);
    }
    fs::write(dir.join("tessere.csv"), csv).map_err(|e| e.to_string())?;
    avanzamento(1.0);
    Ok(TessereFatte { scritte, scartate, um_per_px: um })
}

// ---------------------------------------------------------------------------------------------
// Conta mitotica

/// L'area della conta mitotica in veterinaria (Meuten 2016): 2,37 mm², dieci campi a 400x con un
/// oculare da 22 mm. Qui dieci rettangoli in 2 file da 5, di 0,237 mm² ciascuno.
pub const AREA_MM2: f64 = 2.37;
const CAMPO_UM: f64 = 486.8; // √0,237 mm² in micron

/// Dove contare: la zona larga 5 campi e alta 2 con più nuclei, sul tessuto buono. I nuclei si
/// contano davvero, come macchie piccole, scure e bluastre a circa 1 µm per pixel: una piega del
/// tessuto o una zona solo scura non vincono (sono macchie grandi, e scure rispetto al resto del
/// vetrino). Ogni campo deve essere quasi tutto tessuto buono. Ritorna (x, y, larghezza, altezza)
/// nel livello pieno.
fn zona_densa(s: &Slide, path: &Path) -> Result<(u32, u32, u32, u32), String> {
    let mpp = s.mpp.ok_or("il vetrino non dice quanto è grande un pixel: l'area di 2,37 mm² non si può misurare")? as f64;
    let (liv, scala) = livello_per(s, Some(1.0));
    let l = &s.levels[liv];
    let um_l = mpp * s.full().width as f64 / l.width as f64;
    let passo = (scala.round() as u32).max(1);
    let um = um_l * passo as f64;
    // Celle di circa 32 µm: la griglia su cui si cercano i 2,37 mm².
    let lato = ((32.0 / um).round() as u32).max(4);
    let (gw, gh) = ((l.width / passo / lato) as usize, (l.height / passo / lato) as usize);
    let cella_um = lato as f64 * um;
    let (zw, zh) = (((CAMPO_UM * 5.0) / cella_um).round() as usize, ((CAMPO_UM * 2.0) / cella_um).round() as usize);
    if zw == 0 || zh == 0 || zw > gw || zh > gh {
        return Err("il vetrino è più piccolo dell'area di 2,37 mm²".into());
    }
    // Un nucleo: da circa 12 a 150 µm² (da 4 a 14 µm di diametro).
    let area_px = |um2: f64| (um2 / (um * um)).round() as usize;
    let (area_min, area_max) = (area_px(12.0).max(3), area_px(150.0).max(8));
    let mut celle = vec![Cella::default(); gw * gh];
    let righe_banda = (lato * passo) as usize;
    let fila = righe_banda * l.width as usize * 3;
    let mut banda: Vec<u8> = Vec::with_capacity(fila);
    let mut riga = 0usize;
    s.read_rows(path, liv, |_, rows| {
        let mut rows = rows;
        while !rows.is_empty() && riga < gh {
            let prendi = (fila - banda.len()).min(rows.len());
            banda.extend_from_slice(&rows[..prendi]);
            rows = &rows[prendi..];
            if banda.len() == fila {
                let fuori = &mut celle[riga * gw..(riga + 1) * gw];
                analizza_banda(&banda, l.width as usize, passo as usize, lato as usize, (area_min, area_max), fuori);
                banda.clear();
                riga += 1;
            }
        }
        Ok(())
    })?;
    // Le pieghe e le zone solo scure: molto più scure della metà del tessuto del vetrino.
    let mut lum: Vec<f32> = celle.iter().filter(|c| c.tessuto >= 0.5).map(|c| c.lum).collect();
    if lum.is_empty() {
        return Err("nessuna zona di 2,37 mm² piena di tessuto".into());
    }
    lum.sort_by(f32::total_cmp);
    let mediana = lum[lum.len() / 2];
    let buono: Vec<f64> = celle.iter().map(|c| if c.tessuto >= 0.5 && c.lum >= mediana * 0.6 { 1.0 } else { 0.0 }).collect();
    let nuclei: Vec<f64> = celle.iter().zip(&buono).map(|(c, b)| c.nuclei as f64 * b).collect();
    let tab = |v: &[f64]| {
        let mut t = vec![0f64; (gw + 1) * (gh + 1)];
        for y in 0..gh {
            let mut r = 0.0;
            for x in 0..gw {
                r += v[y * gw + x];
                t[(y + 1) * (gw + 1) + x + 1] = t[y * (gw + 1) + x + 1] + r;
            }
        }
        t
    };
    let (tb, tn) = (tab(&buono), tab(&nuclei));
    let somma = |t: &[f64], x: usize, y: usize, w: usize, h: usize| t[(y + h) * (gw + 1) + x + w] - t[y * (gw + 1) + x + w] - t[(y + h) * (gw + 1) + x] + t[y * (gw + 1) + x];
    let mut migliore: Option<(f64, usize, usize)> = None;
    for y in 0..=gh - zh {
        for x in 0..=gw - zw {
            if somma(&tb, x, y, zw, zh) < (zw * zh) as f64 * 0.85 {
                continue;
            }
            // Ognuno dei 10 campi almeno al 70% tessuto buono: niente campi a metà sul vetro.
            let campi_ok = (0..2).all(|r| {
                (0..5).all(|c| {
                    let (x0, x1) = (x + c * zw / 5, x + (c + 1) * zw / 5);
                    let (y0, y1) = (y + r * zh / 2, y + (r + 1) * zh / 2);
                    somma(&tb, x0, y0, x1 - x0, y1 - y0) >= ((x1 - x0) * (y1 - y0)) as f64 * 0.7
                })
            });
            if !campi_ok {
                continue;
            }
            let v = somma(&tn, x, y, zw, zh);
            if migliore.is_none_or(|m| v > m.0) {
                migliore = Some((v, x, y));
            }
        }
    }
    let (_, x, y) = migliore.ok_or("nessuna zona di 2,37 mm² piena di tessuto")?;
    let giu = s.full().width as f64 / l.width as f64 * passo as f64 * lato as f64;
    let fw = (CAMPO_UM * 5.0 / mpp).round() as u32;
    let fh = (CAMPO_UM * 2.0 / mpp).round() as u32;
    let fx = ((x as f64 * giu).round() as u32).min(s.full().width.saturating_sub(fw));
    let fy = ((y as f64 * giu).round() as u32).min(s.full().height.saturating_sub(fh));
    Ok((fx, fy, fw, fh))
}

/// Una cella della griglia per la conta: quanto tessuto, la luminosità media del tessuto, i nuclei.
#[derive(Clone, Copy, Default)]
struct Cella {
    tessuto: f32,
    lum: f32,
    nuclei: u32,
}

/// Una fila di celle: `banda` sono `lato*passo` righe intere del livello (RGB), larghe `w` pixel; se
/// ne prende un pixel ogni `passo`. I nuclei si cercano a pezzi di 16 celle, in parallelo.
fn analizza_banda(banda: &[u8], w: usize, passo: usize, lato: usize, area: (usize, usize), fuori: &mut [Cella]) {
    let pezzo = 16usize;
    let lavori: Vec<&mut [Cella]> = fuori.chunks_mut(pezzo).collect();
    std::thread::scope(|sc| {
        for (k, celle) in lavori.into_iter().enumerate() {
            sc.spawn(move || {
                let c0 = k * pezzo;
                let n = celle.len();
                let (pw, ph) = (n * lato, lato);
                // Il pezzo a ~1 µm per pixel: luminosità, tessuto, bluastro.
                let mut l = vec![0u8; pw * ph];
                let mut t = vec![false; pw * ph];
                let mut blu = vec![false; pw * ph];
                for y in 0..ph {
                    let riga = &banda[(y * passo) * w * 3..];
                    for x in 0..pw {
                        let i = ((c0 * lato + x) * passo) * 3;
                        let p = &riga[i..i + 3];
                        let (mx, mn) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
                        let j = y * pw + x;
                        l[j] = ((p[0] as u16 + p[1] as u16 + p[2] as u16) / 3) as u8;
                        t[j] = mx - mn >= 20 && mn < 230;
                        blu[j] = p[2] as u16 * 10 >= p[0] as u16 * 11;
                    }
                }
                // Per ogni cella: il fondo (il 75° percentile della luminosità del tessuto) e i pixel
                // scuri rispetto al fondo.
                let mut scuro = vec![false; pw * ph];
                for (ci, c) in celle.iter_mut().enumerate() {
                    let mut ist = [0u32; 256];
                    let (mut nt, mut somma) = (0u32, 0u64);
                    for y in 0..ph {
                        for x in ci * lato..(ci + 1) * lato {
                            let j = y * pw + x;
                            if t[j] {
                                ist[l[j] as usize] += 1;
                                nt += 1;
                                somma += l[j] as u64;
                            }
                        }
                    }
                    *c = Cella { tessuto: nt as f32 / (lato * lato) as f32, lum: if nt > 0 { somma as f32 / nt as f32 } else { 255.0 }, nuclei: 0 };
                    if nt < 10 {
                        continue;
                    }
                    let (mut acc, soglia) = (0u32, nt * 3 / 4);
                    let fondo = ist.iter().position(|&v| {
                        acc += v;
                        acc >= soglia
                    });
                    let fondo = fondo.unwrap_or(255) as f32;
                    let limite = (fondo * 0.75).min(150.0);
                    for y in 0..ph {
                        for x in ci * lato..(ci + 1) * lato {
                            let j = y * pw + x;
                            scuro[j] = t[j] && blu[j] && (l[j] as f32) < limite;
                        }
                    }
                }
                // Le macchie: quelle della misura di un nucleo contano nella cella del loro centro.
                let mut visto = vec![false; pw * ph];
                let mut pila = Vec::new();
                for s0 in 0..pw * ph {
                    if !scuro[s0] || visto[s0] {
                        continue;
                    }
                    visto[s0] = true;
                    pila.push(s0);
                    let (mut n, mut sx) = (0usize, 0usize);
                    while let Some(j) = pila.pop() {
                        n += 1;
                        sx += j % pw;
                        let (x, y) = (j % pw, j / pw);
                        let mut vicino = |q: usize| {
                            if scuro[q] && !visto[q] {
                                visto[q] = true;
                                pila.push(q);
                            }
                        };
                        if x > 0 {
                            vicino(j - 1);
                        }
                        if x + 1 < pw {
                            vicino(j + 1);
                        }
                        if y > 0 {
                            vicino(j - pw);
                        }
                        if y + 1 < ph {
                            vicino(j + pw);
                        }
                    }
                    if n >= area.0 && n <= area.1 {
                        let ci = (sx / n / lato).min(celle.len() - 1);
                        celle[ci].nuclei += 1;
                    }
                }
            });
        }
    });
}

fn rettangolo(img: &mut RgbImage, x: u32, y: u32, w: u32, h: u32, spessore: u32, c: Rgb<u8>) {
    let (iw, ih) = img.dimensions();
    for t in 0..spessore {
        for xx in x..(x + w).min(iw) {
            for yy in [y + t, (y + h).saturating_sub(1 + t)] {
                if yy < ih {
                    img.put_pixel(xx, yy, c);
                }
            }
        }
        for yy in y..(y + h).min(ih) {
            for xx in [x + t, (x + w).saturating_sub(1 + t)] {
                if xx < iw {
                    img.put_pixel(xx, yy, c);
                }
            }
        }
    }
}

/// Fatto della conta mitotica.
pub struct Conta {
    pub zona: (u32, u32, u32, u32),
    pub um_per_px: f64,
}

/// La zona per la conta mitotica: un JPEG dei 2,37 mm² più ricchi di nuclei, a 0,25 µm per pixel
/// (40x) o alla risoluzione del vetrino, con i 10 campi numerati; e una panoramica con la zona segnata.
pub fn conta_mitotica(path: &Path, out: &Path, dove: &Path) -> Result<Conta, String> {
    let s = Slide::open(path)?;
    let (x, y, w, h) = zona_densa(&s, path)?;
    let mpp = s.mpp.unwrap_or(0.25) as f64;
    // Si legge dal livello pieno; se è più fine di 0,25 µm/pixel si rimpicciolisce.
    let mut img = s.read_region(path, 0, x, y, w, h)?;
    let mut um = mpp;
    if mpp < 0.24 {
        let f = 0.25 / mpp;
        img = crate::imgfmt::ridimensiona_rgb(&img, (w as f64 / f) as u32, (h as f64 / f) as u32, image::imageops::FilterType::Triangle);
        um = 0.25;
    }
    // I dieci campi: righe sottili gialle e il numero in alto a sinistra di ognuno.
    let (iw, ih) = img.dimensions();
    let spessore = (iw / 1200).max(2);
    let giallo = Rgb([255, 214, 0]);
    let opz = opzioni_svg();
    for r in 0..2u32 {
        for c in 0..5u32 {
            let (cx, cy) = (c * iw / 5, r * ih / 2);
            rettangolo(&mut img, cx, cy, iw / 5, ih / 2, spessore, giallo);
            numero(&mut img, &opz, &(r * 5 + c + 1).to_string(), cx + spessore * 4, cy + spessore * 4, (ih / 2 / 9).max(16));
        }
    }
    let mut b = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut b, 92).encode_image(&img).map_err(|e| e.to_string())?;
    fs::write(out, b).map_err(|e| e.to_string())?;
    // La panoramica con la zona in rosso.
    let mut pano = s.preview(path, 2048)?;
    let f = pano.width() as f64 / s.full().width as f64;
    let sp = (pano.width() / 400).max(2);
    rettangolo(&mut pano, (x as f64 * f) as u32, (y as f64 * f) as u32, ((w as f64 * f) as u32).max(sp * 3), ((h as f64 * f) as u32).max(sp * 3), sp, Rgb([220, 30, 40]));
    let mut b = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut b, 88).encode_image(&pano).map_err(|e| e.to_string())?;
    fs::write(dove, b).map_err(|e| e.to_string())?;
    Ok(Conta { zona: (x, y, w, h), um_per_px: um })
}

/// I caratteri dei numeri (Figtree grassetto), come li vuole usvg: un risolutore fatto una volta sola.
fn opzioni_svg() -> usvg::Resolvers<'static> {
    static R: std::sync::OnceLock<usvg::FontdbResolver> = std::sync::OnceLock::new();
    let font = R.get_or_init(|| {
        usvg::FontdbResolver::new(|| {
            let mut db = usvg::fontdb::Database::new();
            db.load_font_data(include_bytes!("../assets/fonts/Figtree-Bold.ttf").to_vec());
            db
        })
    });
    usvg::Resolvers { font, ..Default::default() }
}

/// Un numero bianco bordato di nero, alto `alto` pixel, in (x, y).
fn numero(img: &mut RgbImage, opz: &usvg::Resolvers, testo: &str, x: u32, y: u32, alto: u32) {
    let size = alto as f32;
    let w = (size * 0.7 * testo.len() as f32 + size * 0.6).ceil() as u32;
    let h = (size * 1.3).ceil() as u32;
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}"><text x="{}" y="{}" font-family="Figtree" font-weight="700" font-size="{size}" fill="white" stroke="black" stroke-width="{}" paint-order="stroke">{testo}</text></svg>"#,
        size * 0.15,
        size,
        (size / 8.0).max(2.0)
    );
    let Ok(tree) = usvg::Tree::from_str(&svg, &usvg::Options::default(), opz) else { return };
    let Some(mut pm) = resvg::tiny_skia::Pixmap::new(w, h) else { return };
    resvg::render(&tree, resvg::tiny_skia::Transform::identity(), &mut pm.as_mut());
    for (i, p) in pm.pixels().iter().enumerate() {
        let a = p.alpha() as u32;
        if a == 0 {
            continue;
        }
        let (px, py) = (x + i as u32 % w, y + i as u32 / w);
        if px >= img.width() || py >= img.height() {
            continue;
        }
        let d = img.get_pixel_mut(px, py);
        let c = p.demultiply();
        for (k, v) in [c.red(), c.green(), c.blue()].into_iter().enumerate() {
            d.0[k] = ((v as u32 * a + d.0[k] as u32 * (255 - a)) / 255) as u8;
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Pacchetto consulto

/// Il codice del caso: lo stesso per lo stesso vetrino anche se spostato o rinominato, senza dire
/// niente del nome. Viene dal contenuto (grandezza, primi e ultimi 4 MB: leggere tutto un vetrino
/// di gigabyte sarebbe lento), 64 bit: due vetrini diversi non si confondono.
pub fn codice_caso(path: &Path) -> String {
    use sha2::{Digest, Sha256};
    // Il .mrxs è un file quasi vuoto, uguale per tanti vetrini: il caso si riconosce da Slidedat.ini
    // (che ha l'identificativo del vetrino) e da Index.dat.
    let mirax = crate::mrxs::is_mirax(path).then(|| path.with_extension(""));
    let path_buf;
    let path = match &mirax {
        Some(d) => {
            path_buf = d.join("Index.dat");
            path_buf.as_path()
        }
        None => path,
    };
    let mut h = Sha256::new();
    if let Some(ini) = mirax.as_ref().and_then(|d| crate::input_file::read(d.join("Slidedat.ini")).ok()) {
        h.update(&ini);
    }
    let letto = (|| -> std::io::Result<()> {
        let mut f = crate::input_file::File::open(path)?;
        let n = f.metadata()?.len();
        h.update(n.to_le_bytes());
        let pezzo = 4u64 << 20;
        let mut b = vec![0u8; pezzo.min(n) as usize];
        f.read_exact(&mut b)?;
        h.update(&b);
        if n > pezzo {
            let da = n.saturating_sub(pezzo).max(pezzo);
            f.seek(SeekFrom::Start(da))?;
            let mut b = Vec::new();
            f.read_to_end(&mut b)?;
            h.update(&b);
        }
        Ok(())
    })();
    if letto.is_err() {
        h = Sha256::new();
        h.update(path.to_string_lossy().as_bytes());
    }
    let d = h.finalize();
    format!("caso-{}", d[..8].iter().map(|b| format!("{b:02x}")).collect::<String>())
}

/// Il pacchetto per un consulto: lo ZIP (con le impronte SHA-256) della copia anonima del vetrino,
/// di una panoramica JPEG e di una scheda di testo. Ritorna quanti file e cosa è stato tolto.
pub fn consulto(path: &Path, out: &Path, codice: &str, avanzamento: &dyn Fn(f32)) -> Result<(usize, Vec<&'static str>), String> {
    let s = Slide::open(path)?;
    let tmp = out.with_file_name(format!(".{codice}-consulto-tmp-{}", std::process::id()));
    fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let fatto = (|| {
        // Un vetrino DICOM è una cartella di file, uno per livello.
        let svs = if s.vendor == crate::svs::Vendor::Dicom { tmp.join(codice).join(format!("{codice}.dcm")) } else { tmp.join(format!("{codice}.{}", estensione(path))) };
        let tolti = copia_anonima(path, &svs)?;
        avanzamento(0.3);
        let pano = s.preview(path, 4096)?;
        let mut b = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut b, 90).encode_image(&pano).map_err(|e| e.to_string())?;
        let jpg = tmp.join(format!("{codice}-panoramica.jpg"));
        fs::write(&jpg, b).map_err(|e| e.to_string())?;
        let l = s.full();
        let mut scheda = format!("Consulto {codice}\n\nVetrino: {} × {} pixel", l.width, l.height);
        if let Some(m) = s.magnification {
            scheda.push_str(&format!(", scansionato a {m}x"));
        }
        if let Some(m) = s.mpp {
            scheda.push_str(&format!(", {:.4} µm per pixel", m).replace('.', ","));
        }
        scheda.push_str(&format!(".\nTolti per la privacy: {}.\n\n", tolti.join(", ")));
        scheda.push_str("Specie:\nRazza:\nEtà:\nSesso:\nSede del prelievo:\nDomanda clinica:\n\n");
        scheda.push_str(match s.vendor {
            crate::svs::Vendor::Mirax => "Il vetrino (il file .mrxs con la sua cartella accanto) si apre con QuPath, CaseViewer o Cedro.",
            crate::svs::Vendor::Hamamatsu => "Il vetrino si apre con QuPath, NDP.view o Cedro.",
            crate::svs::Vendor::Aperio => "Il vetrino si apre con QuPath, ImageScope o Cedro.",
            crate::svs::Vendor::Olympus => "Il vetrino (il file .vsi con la sua cartella _nome_ accanto) si apre con QuPath, OlyVIA o Cedro.",
            crate::svs::Vendor::Dicom => "Il vetrino (la cartella con un file .dcm per livello) si apre con QuPath, Slim, un PACS di patologia o Cedro.",
        });
        scheda.push_str(" Le impronte SHA-256 di ogni file sono in manifest-sha256.txt.\n");
        let txt = tmp.join(format!("{codice}-scheda.txt"));
        fs::write(&txt, scheda).map_err(|e| e.to_string())?;
        let mut files = if s.vendor == crate::svs::Vendor::Dicom { vec![tmp.join(codice), jpg, txt] } else { vec![svs.clone(), jpg, txt] };
        if s.vendor == crate::svs::Vendor::Mirax {
            files.insert(1, svs.with_extension(""));
        }
        if s.vendor == crate::svs::Vendor::Olympus {
            files.insert(1, crate::vsi::cartella(&svs));
        }
        let n = files.len();
        let nome = out.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| codice.to_string());
        crate::pacchetto::crea(&files, out, &nome, &|p| avanzamento(0.35 + p * 0.65))?;
        Ok((n, tolti))
    })();
    let _ = fs::remove_dir_all(&tmp);
    fatto
}

#[cfg(test)]
mod prove {
    use super::*;
    use std::path::PathBuf;

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/svs").join(name)
    }

    fn cartella(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("cedro-svslab-{n}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn il_vetro_beige_degli_hamamatsu_non_e_tessuto() {
        let vetro = [205u8, 194, 182];
        let px: Vec<u8> = std::iter::repeat_n(vetro, 100).flatten().collect();
        assert_eq!(tessuto(&px, vetro), 0.0);
        assert_eq!(tessuto(&px, [255; 3]), 1.0, "senza il colore del vetro sembrerebbe tutto tessuto");
        // Il rosa dell'eosina resta tessuto.
        let rosa: Vec<u8> = std::iter::repeat_n([200u8, 120, 170], 100).flatten().collect();
        assert_eq!(tessuto(&rosa, vetro), 1.0);
    }

    #[test]
    fn la_descrizione_perde_nome_data_e_utente() {
        let d = "Aperio Image Library v10\r\n46920x33014 JPEG/RGB Q=30|AppMag = 20|Filename = Rossi-Fido|Date = 12/29/09|Time = 09:59:15|User = abc|ImageID = 2026-0412|ScanScope ID = SS1302|MPP = 0.4990";
        let p = pulisci_descrizione(d);
        assert_eq!(p.len(), d.len());
        assert!(!p.contains("Rossi") && !p.contains("12/29") && !p.contains("abc") && !p.contains("0412") && !p.contains("SS1302"));
        assert!(p.contains("AppMag = 20") && p.contains("MPP = 0.4990"));
    }

    #[test]
    fn la_copia_anonima_si_legge_e_non_ha_etichetta() {
        let d = cartella("anon");
        for f in ["cmu1-pezzo.svs", "piramide.svs"] {
            let src = fixture(f);
            let prima = Slide::open(&src).unwrap();
            let out = d.join(f);
            let tolti = copia_anonima(&src, &out).unwrap();
            let dopo = Slide::open(&out).unwrap();
            assert!(dopo.label.is_none() && dopo.macro_image.is_none(), "{f}: {tolti:?}");
            assert_eq!(dopo.levels.len(), prima.levels.len());
            assert_eq!(dopo.mpp, prima.mpp);
            // I pixel del vetrino sono gli stessi.
            let a = prima.read_level(&src, prima.levels.len() - 1).unwrap();
            let b = dopo.read_level(&out, dopo.levels.len() - 1).unwrap();
            assert_eq!(a, b, "{f}");
            if prima.label.is_some() {
                assert!(tolti.contains(&"etichetta"), "{f}: {tolti:?}");
            }
            // Il nome del file non c'è più.
            let bytes = fs::read(&out).unwrap();
            let testo = String::from_utf8_lossy(&bytes);
            assert!(!testo.contains("Filename = CMU"), "{f}");
        }
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn tessere_e_csv() {
        let d = cartella("tessere");
        let src = fixture("cmu1-pezzo.svs");
        let o = Tessere { lato: 64, ingrandimento: 0, solo_tessuto: false, jpeg: false };
        let f = tessere(&src, &d.join("t"), "cmu1", &o, &|_| {}).unwrap();
        let s = Slide::open(&src).unwrap();
        let attese = (s.full().width / 64) * (s.full().height / 64);
        assert_eq!(f.scritte as u32, attese);
        let csv = fs::read_to_string(d.join("t/tessere.csv")).unwrap();
        assert!(csv.starts_with("file;x;y;lato_px;um_per_px;tessuto\ncmu1_x0_y0.png;0;0;64;"), "{csv}");
        let t = image::open(d.join("t/cmu1_x64_y0.png")).unwrap().to_rgb8();
        assert_eq!(t, s.read_region(&src, 0, 64, 0, 64, 64).unwrap());
        let _ = fs::remove_dir_all(&d);
    }
}

#[cfg(test)]
mod prove_vere {
    use super::*;

    /// Con CEDRO_SVS=vetrino.svs: copia anonima, tessere, conta mitotica e consulto sul file vero,
    /// accanto al file.
    #[test]
    #[ignore]
    fn file_vero() {
        let Ok(p) = std::env::var("CEDRO_SVS") else { return };
        let p = std::path::PathBuf::from(p);
        let dir = p.with_extension("prove");
        let _ = fs::create_dir_all(&dir);
        let t0 = std::time::Instant::now();
        // Un vetrino più piccolo di 2,37 mm² non ha la zona: lo si dice e si va avanti con il resto.
        match conta_mitotica(&p, &dir.join("conta.jpg"), &dir.join("dove.jpg")) {
            Ok(c) => eprintln!("conta: zona {:?} a {} µm/px in {:?}", c.zona, c.um_per_px, t0.elapsed()),
            Err(e) => eprintln!("conta: {e}"),
        }
        let t0 = std::time::Instant::now();
        let f = tessere(&p, &dir.join("tessere"), "t", &Tessere::default(), &|_| {}).unwrap();
        eprintln!("tessere: {} scritte, {} scartate, {:?} µm/px in {:?}", f.scritte, f.scartate, f.um_per_px, t0.elapsed());
        let t0 = std::time::Instant::now();
        let (n, tolti) = consulto(&p, &dir.join("consulto.zip"), &codice_caso(&p), &|_| {}).unwrap();
        eprintln!("consulto: {n} file, tolti {tolti:?} in {:?}", t0.elapsed());
    }
}

#[cfg(test)]
mod prove_revisione {
    use super::*;

    fn fixture(name: &str) -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/svs").join(name)
    }

    fn cartella(n: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("cedro-svslab-rev-{n}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// Le pagine dell'etichetta e della foto (senza tessere) di un SVS di prova: (pagina, indice della voce, voce).
    fn voci_extra(path: &Path, tag: u16) -> Vec<(u64, usize, u16, u64, u64)> {
        let mut f = File::open(path).unwrap();
        let (_, pag) = pagine(&mut f).unwrap();
        let mut out = Vec::new();
        for p in pag.iter().skip(1).filter(|p| !p.voci.iter().any(|v| v.tag == 322)) {
            if let Some(i) = p.voci.iter().position(|v| v.tag == tag) {
                let v = &p.voci[i];
                out.push((p.indirizzo, i, v.tipo, v.n, v.pos_valore));
            }
        }
        out
    }

    /// La copia anonima di un SVS con la misura dei pixel dell'etichetta rovinata (0xFFFFFFFF): prima
    /// si scrivevano 4 GB di zeri per striscia, la copia cresceva fino a riempire il disco.
    #[test]
    fn copia_anonima_con_misure_rovinate_non_cresce() {
        let d = cartella("misure-rovinate");
        let src = d.join("rovinato.svs");
        fs::copy(fixture("cmu1-pezzo.svs"), &src).unwrap();
        let mut b = fs::read(&src).unwrap();
        let voci = voci_extra(&src, 279);
        assert!(!voci.is_empty(), "il vetrino di prova ha etichetta o foto");
        for (_, _, tipo, n, pos) in voci {
            let m = misura_tipo(tipo);
            for k in 0..n {
                let a = (pos + k * m) as usize;
                b[a..a + m as usize].fill(0xFF);
            }
        }
        fs::write(&src, &b).unwrap();
        let out = d.join("anonimo.svs");
        let _ = copia_anonima(&src, &out);
        let dopo = fs::metadata(&out).map(|m| m.len()).unwrap_or(0);
        assert!(dopo <= b.len() as u64, "la copia è cresciuta: {dopo} byte contro {}", b.len());
        let _ = fs::remove_dir_all(&d);
    }

    /// Gli indirizzi delle strisce scritti col tipo BYTE (file rovinato): si leggevano 4 byte dove ce n'era
    /// uno e la copia anonima si fermava con un panic.
    #[test]
    fn indirizzi_a_byte_non_fanno_cadere() {
        let d = cartella("indirizzi-byte");
        let src = d.join("rovinato.svs");
        fs::copy(fixture("cmu1-pezzo.svs"), &src).unwrap();
        let mut b = fs::read(&src).unwrap();
        for (indirizzo, i, _, _, _) in voci_extra(&src, 273) {
            // TIFF classico: 2 byte di conteggio, voci da 12 byte, il tipo dopo il tag.
            let tipo = indirizzo as usize + 2 + i * 12 + 2;
            b[tipo..tipo + 2].copy_from_slice(&1u16.to_le_bytes());
        }
        fs::write(&src, &b).unwrap();
        let r = std::panic::catch_unwind(|| copia_anonima(&src, &d.join("anonimo.svs")));
        assert!(r.is_ok(), "la copia anonima è caduta");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn non_si_inventa_ingrandimento() {
        // Un vetrino a 20x (0,499 µm/pixel) non dà tessere a 40x.
        let d = cartella("ingrandimento");
        let o = Tessere { lato: 64, ingrandimento: 40, solo_tessuto: false, jpeg: false };
        let e = tessere(&fixture("cmu1-pezzo.svs"), &d.join("t"), "x", &o, &|_| {}).err().unwrap();
        assert!(e.contains("pixel inventati") && e.contains("20x"), "{e}");
        // A 20x sì, con i micron veri del pixel nel CSV.
        let o = Tessere { lato: 64, ingrandimento: 20, solo_tessuto: false, jpeg: false };
        let f = tessere(&fixture("cmu1-pezzo.svs"), &d.join("t2"), "x", &o, &|_| {}).unwrap();
        assert!(f.um_per_px.is_some_and(|u| (u - 0.499).abs() < 0.001), "{:?}", f.um_per_px);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn la_descrizione_non_utf8_si_pulisce_lo_stesso() {
        let mut d = b"Aperio Image Library v10\r\n100x100 JPEG/RGB Q=30|AppMag = 20|User = Jos\xe9|Filename = Mar\xeda Rossi|MPP = 0.5\0".to_vec();
        let pulita = pulisci_byte(&d);
        assert_eq!(pulita.len(), d.len());
        assert!(!pulita.windows(5).any(|w| w == b"Rossi") && !pulita.windows(3).any(|w| w == b"Jos"));
        assert!(pulita.windows(10).any(|w| w == b"MPP = 0.5\0") && pulita.ends_with(b"\0"));
        d.clear();
    }

    #[test]
    fn le_pagine_tolte_non_lasciano_pixel_ne_dati_personali_nel_file() {
        use tiff::{encoder::{colortype::RGB8, TiffEncoder}, tags::Tag};
        let d = cartella("dati-etichette");
        let p = d.join("a.svs");
        {
            let mut enc = TiffEncoder::new(File::create(&p).unwrap()).unwrap();
            enc.write_image::<RGB8>(4, 4, &[37; 48]).unwrap();
            for nome in ["label", "MACRO"] {
                let mut img = enc.new_image::<RGB8>(4, 4).unwrap();
                let desc = format!("Aperio Image Library v12\r\n{nome} 4x4|Barcode = CODICE-TEST");
                img.encoder().write_tag(Tag::ImageDescription, desc.as_str()).unwrap();
                img.encoder().write_tag(Tag::Artist, "AUTORE-TEST").unwrap();
                img.encoder().write_tag(Tag::DateTime, "2026:12:09 03:23:01").unwrap();
                img.write_data(&[143; 48]).unwrap();
            }
        }
        let out = d.join("copia.svs");
        let originale = fs::read(&p).unwrap();
        let tolti = copia_anonima(&p, &out).unwrap();
        let b = fs::read(&out).unwrap();
        for dato in ["CODICE-TEST", "AUTORE-TEST", "2026:12:09"] {
            assert!(!b.windows(dato.len()).any(|w| w == dato.as_bytes()), "{dato}");
        }
        assert!(tolti.contains(&"etichetta") && tolti.contains(&"foto del vetrino"));
        assert!(!b.windows(48).any(|w| w == [143; 48]));
        assert!(b.windows(48).any(|w| w == [37; 48]));
        assert_eq!(pagine(&mut File::open(&out).unwrap()).unwrap().1.len(), 1);
        assert_eq!(fs::read(&p).unwrap(), originale);
        fs::remove_dir_all(d).unwrap();
    }

    /// Un SVS piccolo (la prima pagina a tessere non serve): una pagina per ogni (tipo di pagina, descrizione, misure).
    fn pagine_finte(p: &Path, pagine: &[(u32, &str, u32, u32, u8)]) {
        use tiff::{encoder::{colortype::RGB8, TiffEncoder}, tags::Tag};
        let mut enc = TiffEncoder::new(File::create(p).unwrap()).unwrap();
        for &(tipo, desc, w, h, colore) in pagine {
            let mut img = enc.new_image::<RGB8>(w, h).unwrap();
            img.encoder().write_tag(Tag::NewSubfileType, tipo).unwrap();
            if !desc.is_empty() {
                img.encoder().write_tag(Tag::ImageDescription, desc).unwrap();
            }
            img.write_data(&vec![colore; (w * h * 3) as usize]).unwrap();
        }
    }

    #[test]
    fn etichetta_e_foto_si_riconoscono_anche_senza_nome() {
        let d = cartella("senza-nome");
        let resta = |pagine: &[(u32, &str, u32, u32, u8)]| {
            let p = d.join("a.svs");
            pagine_finte(&p, pagine);
            let tolti = anonimizza_sul_posto(&p).unwrap();
            let b = fs::read(&p).unwrap();
            let colori: Vec<u8> = pagine.iter().map(|x| x.4).filter(|c| b.windows(60).any(|w| w.iter().all(|x| x == c))).collect();
            (colori, tolti)
        };
        let testa = "Aperio Image Library v12\r\n40x20 JPEG/RGB Q=30|AppMag = 20";
        // L'ordine di Aperio: vetrino, miniatura, etichetta (tipo 1), foto (tipo 9). Le descrizioni non dicono cosa sono.
        let (c, tolti) = resta(&[(0, testa, 40, 20, 10), (0, testa, 20, 10, 20), (1, testa, 12, 12, 30), (9, "", 30, 10, 40)]);
        assert_eq!(c, [10, 20], "{tolti:?}");
        assert_eq!(tolti, ["etichetta", "foto del vetrino"]);
        // Senza miniatura: la seconda pagina di tipo 1 con un'altra forma è l'etichetta, con la stessa è la miniatura.
        assert_eq!(resta(&[(0, testa, 40, 20, 10), (1, "", 12, 12, 30)]).0, [10]);
        assert_eq!(resta(&[(0, testa, 40, 20, 10), (1, "", 20, 10, 20)]).0, [10, 20]);
        // Una foto che nessuno spiega non resta in una copia anonima.
        assert_eq!(resta(&[(0, testa, 40, 20, 10), (0, "", 20, 10, 20), (0, "", 15, 15, 50)]).0, [10, 20]);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn i_nomi_lunghi_delle_voci_personali_si_puliscono() {
        for si in ["Patient Name", "PatientID", "Slide ID", "SlideID", "Case_ID", "Original Filename", "Scan Date", "UserName", "BarCode", "Bar Code", "File Name", "Accession Number", "Image Name", "date"] {
            assert!(chiave_personale(si), "{si}");
        }
        for no in ["AppMag", "MPP", "StripeWidth", "OriginalWidth", "Originalheight", "Exposure Time", "Exposure Scale", "Focus Offset", "ICC Profile", "LineCameraSkew", "Left", "Top", "DisplayColor", "Gamma", "Dye Name", "ScannerType"] {
            assert!(!chiave_personale(no), "{no}");
        }
        let p = pulisci_descrizione("Aperio Image Library v12\r\n10x10 slide JPEG/RGB Q=30|AppMag = 20|Patient Name = Rossi|SlideID = 26-77|MPP = 0.25");
        assert!(p.contains("Q=30") && p.contains("AppMag = 20") && p.contains("MPP = 0.25"), "{p}");
        assert!(!p.contains("Rossi") && !p.contains("26-77"), "{p}");
    }

    /// La data con un conteggio rovinato: nei BigTIFF arriva a 2^64 e si chiedeva tutta quella memoria (Cedro si
    /// chiudeva); nei TIFF si scrivevano GB di spazi oltre la fine del file.
    #[test]
    fn una_data_col_conteggio_rovinato_non_chiude_cedro() {
        use tiff::{encoder::{colortype::RGB8, TiffEncoder}, tags::Tag};
        let d = cartella("data-rovinata");
        for big in [false, true] {
            let p = d.join(format!("{big}.svs"));
            fn scrivi<K: tiff::encoder::TiffKind>(mut enc: TiffEncoder<File, K>) {
                let mut img = enc.new_image::<RGB8>(4, 4).unwrap();
                img.encoder().write_tag(Tag::DateTime, "2026:12:09 03:23:01").unwrap();
                img.write_data(&[37; 48]).unwrap();
            }
            if big { scrivi(TiffEncoder::new_big(File::create(&p).unwrap()).unwrap()) } else { scrivi(TiffEncoder::new(File::create(&p).unwrap()).unwrap()) }
            let (pag, i) = {
                let (_, pag) = pagine(&mut File::open(&p).unwrap()).unwrap();
                let i = pag[0].voci.iter().position(|v| v.tag == 306).unwrap();
                (pag[0].indirizzo as usize, i)
            };
            let mut b = fs::read(&p).unwrap();
            let lungo = b.len();
            if big {
                let a = pag + 8 + i * 20 + 4;
                b[a..a + 8].copy_from_slice(&(u64::MAX / 2).to_le_bytes());
            } else {
                let a = pag + 2 + i * 12 + 4;
                b[a..a + 4].copy_from_slice(&u32::MAX.to_le_bytes());
            }
            fs::write(&p, &b).unwrap();
            for cosa in ["copia", "miniature"] {
                let q = d.join(cosa);
                fs::copy(&p, &q).unwrap();
                if cosa == "copia" { anonimizza_sul_posto(&q).map(|_| ()) } else { sbianca_pagine(&q, &[]).map(|_| ()) }.unwrap();
                let dopo = fs::read(&q).unwrap();
                assert_eq!(dopo.len(), lungo, "{cosa} {big}");
                assert!(!dopo.windows(10).any(|w| w == b"2026:12:09"), "{cosa} {big}");
                assert!(dopo.windows(48).any(|w| w == [37; 48]), "{cosa} {big}");
            }
        }
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn autore_e_computer_si_tolgono() {
        let d = cartella("autore");
        let p = d.join("a.tif");
        let mut f = File::create(&p).unwrap();
        let mut enc = tiff::encoder::TiffEncoder::new(&mut f).unwrap();
        let mut img = enc.new_image::<tiff::encoder::colortype::RGB8>(4, 4).unwrap();
        img.encoder().write_tag(tiff::tags::Tag::Artist, "Mario Rossi").unwrap();
        img.encoder().write_tag(tiff::tags::Tag::HostComputer, "PC-OSPEDALE-12").unwrap();
        img.write_data(&[9u8; 48]).unwrap();
        drop(enc);
        drop(f);
        let tolti = anonimizza_sul_posto(&p).unwrap();
        let b = fs::read(&p).unwrap();
        assert!(!b.windows(5).any(|w| w == b"Rossi") && !b.windows(8).any(|w| w == b"OSPEDALE"), "{tolti:?}");
        assert!(tolti.contains(&"autore, computer e XMP"));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn il_codice_del_caso_viene_dal_contenuto() {
        let d = cartella("codice");
        let a = d.join("Rossi Fido.svs");
        let b = d.join("altro nome.svs");
        fs::copy(fixture("cmu1-pezzo.svs"), &a).unwrap();
        fs::copy(fixture("cmu1-pezzo.svs"), &b).unwrap();
        let c = codice_caso(&a);
        assert_eq!(c.len(), "caso-".len() + 16, "{c}");
        assert_eq!(c, codice_caso(&b), "lo stesso vetrino con un altro nome ha lo stesso codice");
        assert_ne!(c, codice_caso(&fixture("piramide.svs")));
        let _ = fs::remove_dir_all(&d);
    }
}
