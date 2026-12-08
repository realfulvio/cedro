//! Un vetrino riscritto come Hamamatsu NanoZoomer (.ndpi), il formato che apre NDP.view.
//!
//! Il formato, ricostruito da NDPI veri (NanoZoomer 2.0 del 2009, S360 del 2021, S20MD del 2026) e
//! da come li legge OpenSlide (la spiegazione lunga sta in `docs/ndpi-formato.md`):
//!
//! - fuori è un TIFF classico «II*», ma tutti gli indirizzi sono a 64 bit: l'indirizzo della prima
//!   pagina occupa 8 byte, ogni pagina finisce con 8 byte di «pagina dopo» e poi 4 byte per voce con la
//!   parte alta del valore o dell'indirizzo. Le stringhe stanno sempre fuori dalla voce;
//! - ogni livello della piramide è UN solo JPEG (striscia unica), con i marcatori di ripartenza (RST):
//!   ogni intervallo è una tessera larga `8 × DRI` pixel e alta 8 (YCbCr 4:4:4, MCU 8 × 8);
//!   `McuStarts` (65426) dice dove comincia ogni intervallo rispetto all'inizio del JPEG, `McuStarts`
//!   alti (65432) le parti alte quando il livello passa i 4 GB;
//! - nell'intestazione del JPEG (SOF) un lato oltre 65.535 pixel si scrive 0: le misure vere stanno nei
//!   tag TIFF e chi legge va a intervalli. È così che Hamamatsu supera il limite del JPEG;
//! - tutti i livelli hanno lo stesso numero di tessere per riga e scendono di 2 in 2 (40×, 20×, 10×…),
//!   con `SourceLens` (65421) che dice l'ingrandimento; la foto del vetrino ha `SourceLens` = -1;
//! - NDP.view vuole in ogni livello la «firma» 65428: non è crittografica, sono 4 byte presi dai dati
//!   compressi di 4 intervalli fissati dal loro numero (regola ricavata dal disassemblato di
//!   NDP.view 2.7.43 e verificata sui file veri). Senza, il file non si apre.
//!
//! Qui si scrive tutto a strisce, senza mai aprire il vetrino intero: il livello pieno arriva una fila
//! di tessere alla volta (`Slide::read_rows`), si taglia in fasce di 128 righe, ogni tessera di 8 righe
//! si comprime per conto suo su tutti i core (un intervallo fra due RST è un JPEG a sé: stesse tabelle,
//! predittori azzerati) e si scrive subito. Ogni fascia, ridotta di 2 (media dei 2 × 2 pixel), passa al
//! livello sotto. Il livello pieno va dritto nel file; gli altri, che devono restare contigui, in file
//! temporanei accanto all'uscita (circa un terzo del pieno) che in fondo si accodano.
//!
//! Le misure si allungano un poco (bianco a destra e in basso, al massimo qualche centinaio di pixel)
//! perché ogni livello sia esattamente la metà di quello sopra e fatto di tessere intere, come negli
//! NDPI degli scanner.

use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use crate::input_file::File;
use crate::svs::Slide;

/// Il lato dei blocchi JPEG (4:4:4).
const MCU: u32 = 8;
/// Si scende finché il livello più piccolo ha il lato lungo entro questa misura (gli scanner si
/// fermano fra 1000 e 6000 pixel).
const ULTIMO_LATO: u32 = 4096;
const MAX_LIVELLI: usize = 10;
/// Le righe di una fascia: multiplo di 8 e pari.
const FASCIA: usize = 128;
/// Il lato JPEG più grande che si può scrivere nel SOF.
const MAX_JPEG: u32 = 65_535;
/// Tessere larghe al più come negli scanner (2048-4096 pixel).
const MAX_TESSERA: u64 = 4096;

/// Cosa mettere nel file.
#[derive(Clone, Copy, Debug)]
pub struct Scelte {
    pub qualita: u8,
    pub macro_: bool,
}

/// Il file scritto.
#[derive(Debug)]
pub struct Fatto {
    /// Le misure dei livelli, dal pieno al più piccolo.
    pub livelli: Vec<(u32, u32)>,
    /// Le misure del vetrino d'origine (il pieno può essere un po' più grande, col bianco).
    pub originale: (u32, u32),
    pub byte: u64,
    pub macro_: bool,
}

/// Come si dispone la piramide: misure dei livelli (già allungate), tessere per riga (uguali in tutti
/// i livelli) e intervallo di ripartenza del livello pieno (dimezza a ogni livello).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Disegno {
    pub livelli: Vec<(u32, u32)>,
    pub across: u32,
    pub dri0: u32,
}

/// La disposizione per un vetrino `w` × `h`.
pub fn disegno(w: u32, h: u32) -> Disegno {
    let (w, h) = (w.max(1), h.max(1));
    let mut n_liv = 1usize;
    while n_liv < MAX_LIVELLI && (w.max(h) >> (n_liv - 1)) > ULTIMO_LATO {
        n_liv += 1;
    }
    // Con un livello in meno (l'ultimo resta entro il doppio) a volte il bianco da aggiungere è molto
    // meno: si prova anche quello.
    let mut migliore: Option<(u64, Disegno)> = None;
    for liv in [n_liv, n_liv - 1] {
        if liv == 0 || (liv < n_liv && (w.max(h) >> (liv - 1)) > 2 * ULTIMO_LATO) {
            continue;
        }
        let (bianco, d) = disegno_con(w, h, liv);
        if migliore.as_ref().is_none_or(|(b, _)| bianco < *b) {
            migliore = Some((bianco, d));
        }
    }
    migliore.map(|m| m.1).unwrap_or_else(|| disegno_con(w, h, 1).1)
}

/// La disposizione con `n_liv` livelli e quanti pixel di bianco aggiunge (colonne × altezza + righe × larghezza).
fn disegno_con(w: u32, h: u32, n_liv: usize) -> (u64, Disegno) {
    // Ogni livello deve avere lati multipli di 8 anche dopo tutti i dimezzamenti.
    let u = (MCU as u64) << (n_liv - 1);
    let hp = (h as u64).div_ceil(u) * u;
    // La tessera del pieno è `u × m` pixel: si sceglie m col bianco a destra più piccolo, con al più
    // 64 tessere per riga e tessere non oltre MAX_TESSERA pixel (a parità, tessere più larghe).
    let mmax = (MAX_TESSERA / u).max(1);
    let mut scelta: Option<(u64, u64, u64)> = None; // (bianco, m, quante)
    for m in 1..=mmax {
        let tw = u * m;
        let n = (w as u64).div_ceil(tw);
        if n > 64 && m < mmax {
            continue;
        }
        let bianco = n * tw - w as u64;
        if scelta.is_none_or(|(b, _, _)| bianco <= b) {
            scelta = Some((bianco, m, n));
        }
    }
    let (_, m, n) = scelta.unwrap_or((0, 1, 1));
    let wp = n * u * m;
    let livelli = (0..n_liv).map(|k| ((wp >> k) as u32, (hp >> k) as u32)).collect();
    let bianco = (wp - w as u64) * hp + (hp - h as u64) * w as u64;
    (bianco, Disegno { livelli, across: n as u32, dri0: (u * m / MCU as u64) as u32 })
}

/// L'ingrandimento da scrivere: quello dello scanner o, se manca, quello che dà la risoluzione.
fn lente(s: &Slide) -> f32 {
    if let Some(m) = s.magnification.filter(|m| *m > 0.0 && m.is_finite()) {
        return m;
    }
    match s.mpp.filter(|m| *m > 0.0 && m.is_finite()) {
        // 40× ≈ 0,25 µm/pixel.
        Some(mpp) => [80.0f32, 60.0, 40.0, 20.0, 10.0, 5.0].into_iter().min_by(|a, b| (10.0 / mpp - a).abs().total_cmp(&(10.0 / mpp - b).abs())).unwrap_or(20.0),
        None => 20.0,
    }
}

/// Scrive il vetrino `path` (letto in `s`) come NDPI in `out`.
pub fn scrivi(s: &Slide, path: &Path, out: &Path, scelte: Scelte, avanzamento: &dyn Fn(f32)) -> Result<Fatto, String> {
    let pieno = s.full();
    let lente0 = lente(s);
    let meta = Meta { w: pieno.width, h: pieno.height, lente: lente0, mpp: s.mpp.filter(|m| *m > 0.0 && m.is_finite()).unwrap_or(10.0 / lente0), originale: s.vendor.name().to_string() };
    let macro_ = || s.macro_image.filter(|_| scelte.macro_).and_then(|i| s.read_extra(path, i).ok());
    scrivi_da(&meta, out, scelte.qualita, &mut |sink| s.read_rows(path, 0, |_, rows| sink(rows)), &macro_, avanzamento)
}

/// Le misure e i dati del vetrino da scrivere.
pub struct Meta {
    pub w: u32,
    pub h: u32,
    /// Ingrandimento del livello pieno.
    pub lente: f32,
    /// Micrometri per pixel del livello pieno.
    pub mpp: f32,
    /// Da dove viene (nelle proprietà).
    pub originale: String,
}

/// Le righe RGB del livello pieno, dall'alto, passate a pezzi a `sink`.
pub type Fonte<'a> = dyn FnMut(&mut dyn FnMut(&[u8]) -> Result<(), String>) -> Result<(), String> + 'a;

/// Scrive un NDPI `meta.w` × `meta.h` con le righe che dà `fonte` e la foto del vetrino di `macro_`.
pub fn scrivi_da(meta: &Meta, out: &Path, qualita: u8, fonte: &mut Fonte, macro_: &dyn Fn() -> Option<image::RgbImage>, avanzamento: &dyn Fn(f32)) -> Result<Fatto, String> {
    let (w0, h0) = (meta.w, meta.h);
    let d = disegno(w0, h0);
    let qualita = qualita.clamp(40, 95);
    let temporanei: Vec<PathBuf> = (1..d.livelli.len()).map(|k| temporaneo(out, k)).collect();
    let fatto = (|| -> Result<Fatto, String> {
        let file = File::create(out).map_err(|e| format!("non posso scrivere {}: {e}", out.display()))?;
        let mut principale = BufWriter::with_capacity(4 << 20, file);
        // «II*», poi l'indirizzo (8 byte) della prima pagina, che si scrive alla fine.
        principale.write_all(b"II*\0").map_err(io)?;
        principale.write_all(&0u64.to_le_bytes()).map_err(io)?;
        let mut livelli = Vec::with_capacity(d.livelli.len());
        for (k, &(lw, lh)) in d.livelli.iter().enumerate() {
            let uscita = if k == 0 { Uscita::Principale } else { Uscita::Temporanea(BufWriter::with_capacity(1 << 20, File::create(&temporanei[k - 1]).map_err(|e| format!("non posso scrivere {}: {e}", temporanei[k - 1].display()))?)) };
            livelli.push(Livello::new(lw, lh, d.across, d.dri0 >> k, qualita, uscita)?);
        }
        let mut sc = Scrittore { principale, pos: 12, livelli };
        // Le righe vere, allungate a destra col bianco.
        let wp = d.livelli[0].0 as usize;
        let mut riga = Vec::new();
        let mut righe = 0u64;
        fonte(&mut |rows| {
            let rb = w0 as usize * 3;
            if wp as u32 == w0 {
                sc.push(0, rows)?;
            } else {
                riga.clear();
                for r in rows.chunks_exact(rb) {
                    riga.extend_from_slice(r);
                    riga.resize(riga.len() + (wp - w0 as usize) * 3, 255);
                }
                sc.push(0, &riga)?;
            }
            righe += (rows.len() / rb) as u64;
            avanzamento(0.95 * righe as f32 / h0.max(1) as f32);
            Ok(())
        })?;
        // In basso, il bianco fino alla misura del pieno.
        let mancano = (d.livelli[0].1 - h0) as usize;
        if mancano > 0 {
            sc.push(0, &vec![255u8; mancano * wp * 3])?;
        }
        for k in 0..sc.livelli.len() {
            sc.flush(k)?;
        }
        let macro_ = macro_();
        sc.chiudi(meta, &temporanei, macro_.as_ref(), qualita, &|p| avanzamento(0.95 + 0.05 * p))?;
        Ok(Fatto { livelli: d.livelli.clone(), originale: (w0, h0), byte: 0, macro_: macro_.is_some() })
    })();
    for t in &temporanei {
        let _ = std::fs::remove_file(t);
    }
    match fatto {
        Ok(mut f) => {
            f.byte = std::fs::metadata(out).map(|m| m.len()).unwrap_or(0);
            avanzamento(1.0);
            Ok(f)
        }
        Err(e) => {
            // Un file a metà non serve a nessuno.
            let _ = std::fs::remove_file(out);
            Err(e)
        }
    }
}

fn temporaneo(out: &Path, k: usize) -> PathBuf {
    let mut n = out.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    n.push(format!(".livello{k}.tmp"));
    out.with_file_name(n)
}

fn io(e: std::io::Error) -> String {
    format!("file non scritto: {e}")
}

fn lavoratori() -> usize {
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4)
}

enum Uscita {
    /// Il livello pieno va dritto nel file.
    Principale,
    Temporanea(BufWriter<File>),
}

/// Un livello mentre si scrive: il suo JPEG unico, una fascia alla volta.
struct Livello {
    w: u32,
    h: u32,
    across: u32,
    /// Larghezza di una tessera (8 × DRI).
    tw: u32,
    dri: u32,
    qualita: u8,
    fascia: Vec<u8>,
    piene: usize,
    uscita: Uscita,
    /// Byte del JPEG scritti finora (dall'inizio dell'intestazione).
    lunghezza: u64,
    /// Dove comincia ogni intervallo, dall'inizio del JPEG.
    mcu: Vec<u64>,
    tessere: u64,
    /// I 4 byte della «firma» (tag 65428) e da dove si prendono: (intervallo, punto nell'intervallo).
    firma: [(u64, Campione, u8); 4],
}

/// Dove NDP.view prende un byte della firma dentro un intervallo lungo `l` (RST compreso): al più
/// 42 byte dall'inizio, o a una percentuale di `l - 2`, mai negli ultimi 3 byte.
#[derive(Clone, Copy)]
enum Campione {
    Fisso42,
    Percento(u64),
}

impl Campione {
    fn dove(self, l: u64) -> u64 {
        let massimo = l.saturating_sub(3);
        match self {
            Campione::Fisso42 => massimo.min(42),
            Campione::Percento(p) => massimo.min(l.saturating_sub(2) * p / 100),
        }
    }
}

impl Livello {
    fn new(w: u32, h: u32, across: u32, dri: u32, qualita: u8, uscita: Uscita) -> Result<Self, String> {
        let tw = w / across;
        if tw != dri * MCU || tw * across != w || h % MCU != 0 || dri == 0 || dri > 0xFFFF {
            return Err(format!("disposizione NDPI non valida: {w}×{h}, {across} tessere, DRI {dri}"));
        }
        let tessere = across as u64 * (h / MCU) as u64;
        // La firma che NDP.view controlla (vedi docs/ndpi-formato.md): 4 byte presi dai dati compressi
        // di 4 intervalli fissati dal loro numero. Con meno di 44 intervalli l'ultimo byte non conta.
        let n = tessere;
        let firma = [(n * 72 / 100, Campione::Fisso42, 0), (n * 80 / 100, Campione::Percento(75), 0), (n * 75 / 100, Campione::Percento(80), 0), ((n - 1).min(42), Campione::Percento(72), 0)];
        Ok(Livello { w, h, across, tw, dri, qualita, fascia: vec![255; FASCIA * w as usize * 3], piene: 0, uscita, lunghezza: 0, mcu: Vec::with_capacity(tessere as usize), tessere, firma })
    }
}

struct Scrittore {
    principale: BufWriter<File>,
    /// Dove si è arrivati nel file principale.
    pos: u64,
    livelli: Vec<Livello>,
}

impl Scrittore {
    /// Scrive byte del JPEG del livello `k`.
    fn scrivi_livello(&mut self, k: usize, b: &[u8]) -> Result<(), String> {
        let l = &mut self.livelli[k];
        match &mut l.uscita {
            Uscita::Principale => {
                self.principale.write_all(b).map_err(io)?;
                self.pos += b.len() as u64;
            }
            Uscita::Temporanea(f) => f.write_all(b).map_err(io)?,
        }
        l.lunghezza += b.len() as u64;
        Ok(())
    }

    /// Righe intere (larghe quanto il livello `k`) che arrivano al livello `k`.
    fn push(&mut self, k: usize, mut data: &[u8]) -> Result<(), String> {
        let rb = self.livelli[k].w as usize * 3;
        while data.len() >= rb {
            let l = &mut self.livelli[k];
            let prendi = (FASCIA - l.piene).min(data.len() / rb);
            l.fascia[l.piene * rb..(l.piene + prendi) * rb].copy_from_slice(&data[..prendi * rb]);
            l.piene += prendi;
            data = &data[prendi * rb..];
            if l.piene == FASCIA {
                self.flush(k)?;
            }
        }
        Ok(())
    }

    /// Comprime e scrive le tessere della fascia del livello `k` e passa la fascia ridotta sotto.
    fn flush(&mut self, k: usize) -> Result<(), String> {
        let righe = self.livelli[k].piene;
        if righe == 0 {
            return Ok(());
        }
        // Le misure sono multipli di 8 (e di 2 per livello): una fascia ha sempre file di tessere intere.
        debug_assert!(righe % MCU as usize == 0);
        if self.livelli[k].lunghezza == 0 {
            let testa = intestazione(&self.livelli[k])?;
            self.scrivi_livello(k, &testa)?;
        }
        let (pezzi, ridotta) = {
            let l = &self.livelli[k];
            let (w, tw, across, q) = (l.w as usize, l.tw as usize, l.across as usize, l.qualita);
            let fascia = &l.fascia[..righe * w * 3];
            let quante = righe / MCU as usize * across;
            let n = lavoratori().min(quante).max(1);
            let per = quante.div_ceil(n);
            let sotto = k + 1 < self.livelli.len();
            std::thread::scope(|sc| -> Result<(Vec<Vec<u8>>, Option<Vec<u8>>), String> {
                let giu = sotto.then(|| sc.spawn(move || riduci(fascia, w, righe)));
                let hs: Vec<_> = (0..n)
                    .map(|i| {
                        sc.spawn(move || -> Result<Vec<Vec<u8>>, String> {
                            let mut v = Vec::new();
                            let mut px = vec![0u8; tw * MCU as usize * 3];
                            for t in i * per..((i + 1) * per).min(quante) {
                                let (fila, col) = (t / across, t % across);
                                for y in 0..MCU as usize {
                                    let src = ((fila * MCU as usize + y) * w + col * tw) * 3;
                                    px[y * tw * 3..(y + 1) * tw * 3].copy_from_slice(&fascia[src..src + tw * 3]);
                                }
                                v.push(intervallo(&px, tw as u32, q)?);
                            }
                            Ok(v)
                        })
                    })
                    .collect();
                let mut tutti = Vec::with_capacity(quante);
                for h in hs {
                    tutti.extend(h.join().map_err(|_| "codifica interrotta".to_string())??);
                }
                let ridotta = match giu {
                    Some(g) => Some(g.join().map_err(|_| "riduzione interrotta".to_string())?),
                    None => None,
                };
                Ok((tutti, ridotta))
            })?
        };
        for p in pezzi {
            let l = &mut self.livelli[k];
            let i = l.mcu.len() as u64;
            l.mcu.push(l.lunghezza);
            // L'intervallo è lungo i dati più i 2 byte del RST (o della fine).
            for f in l.firma.iter_mut().filter(|f| f.0 == i) {
                f.2 = p.get(f.1.dove(p.len() as u64 + 2) as usize).copied().unwrap_or(0);
            }
            self.scrivi_livello(k, &p)?;
            // Dopo ogni intervallo un RST (0…7 a giro), dopo l'ultimo la fine dell'immagine.
            let fine = if i + 1 == self.livelli[k].tessere { [0xFF, 0xD9] } else { [0xFF, 0xD0 + (i % 8) as u8] };
            self.scrivi_livello(k, &fine)?;
        }
        let l = &mut self.livelli[k];
        l.piene = 0;
        l.fascia.fill(255);
        if let Some(r) = ridotta {
            self.push(k + 1, &r)?;
        }
        Ok(())
    }

    /// Dopo i JPEG: gli indici degli intervalli, le pagine, la foto del vetrino, la catena.
    fn chiudi(&mut self, meta: &Meta, temporanei: &[PathBuf], macro_: Option<&image::RgbImage>, qualita: u8, avanzamento: &dyn Fn(f32)) -> Result<(), String> {
        for (k, l) in self.livelli.iter().enumerate() {
            if l.mcu.len() as u64 != l.tessere || l.lunghezza == 0 {
                return Err(format!("livello {k} incompleto: {} intervalli su {}", l.mcu.len(), l.tessere));
            }
        }
        let (lente0, mpp0) = (meta.lente, meta.mpp);
        let data = data_ora();
        let mut catena: Vec<(u64, u64)> = Vec::new();
        let n = self.livelli.len();
        for k in 0..n {
            // Il JPEG del livello: il pieno è già lì, gli altri si accodano dal file temporaneo.
            let inizio = if k == 0 {
                12
            } else {
                let Uscita::Temporanea(f) = std::mem::replace(&mut self.livelli[k].uscita, Uscita::Principale) else { unreachable!() };
                let f = f.into_inner().map_err(|e| io(e.into_error()))?;
                drop(f);
                let at = self.pos;
                let mut r = std::io::BufReader::with_capacity(4 << 20, File::open(&temporanei[k - 1]).map_err(io)?);
                let copiati = std::io::copy(&mut r, &mut self.principale).map_err(io)?;
                if copiati != self.livelli[k].lunghezza {
                    return Err(format!("livello {k}: copiati {copiati} byte su {}", self.livelli[k].lunghezza));
                }
                self.pos += copiati;
                let _ = std::fs::remove_file(&temporanei[k - 1]);
                at
            };
            let l = &self.livelli[k];
            let (lw, lh, lunghezza) = (l.w, l.h, l.lunghezza);
            let bassi: Vec<u8> = l.mcu.iter().flat_map(|&o| (o as u32).to_le_bytes()).collect();
            let alti: Option<Vec<u8>> = l.mcu.iter().any(|&o| o > u32::MAX as u64).then(|| l.mcu.iter().flat_map(|&o| ((o >> 32) as u32).to_le_bytes()).collect());
            let quante = l.mcu.len() as u64;
            let scala = 1u32 << k;
            let mut v = voci_comuni(lw, lh, inizio, lunghezza, mpp0 * scala as f32, &data);
            v.push((65421, 11, 1, Valore::Dentro((lente0 / scala as f32).to_bits() as u64)));
            v.push((65424, 9, 1, Valore::Dentro(0)));
            v.push((65425, 4, 1, Valore::Dentro(0)));
            v.push((65426, 4, quante, Valore::Fuori(bassi)));
            v.push((65428, 4, 1, Valore::Dentro(firma(&l.firma, quante) as u64)));
            if let Some(a) = alti {
                v.push((65432, 4, quante, Valore::Fuori(a)));
            }
            if k == 0 {
                v.push(ascii(65449, &mappa_proprieta(meta)));
            }
            catena.push(self.pagina(v)?);
            avanzamento((k + 1) as f32 / (n + 1) as f32);
        }
        if let Some(m) = macro_ {
            // La foto del vetrino: un JPEG normale, senza intervalli.
            let mut b = Vec::new();
            let mut enc = jpeg_encoder::Encoder::new(&mut b, qualita);
            enc.set_sampling_factor(jpeg_encoder::SamplingFactor::R_4_4_4);
            enc.encode(m.as_raw(), m.width().min(MAX_JPEG) as u16, m.height().min(MAX_JPEG) as u16, jpeg_encoder::ColorType::Rgb).map_err(|e| format!("JPEG della foto del vetrino: {e}"))?;
            let at = self.dati(&b)?;
            // Le misure della foto in µm: 76 mm di vetrino sulla larghezza, come gli scanner.
            let mpp = 76_000.0 / m.width().max(1) as f32;
            let mut v = voci_comuni(m.width(), m.height(), at, b.len() as u64, mpp, &data);
            v.push((65421, 11, 1, Valore::Dentro((-1.0f32).to_bits() as u64)));
            catena.push(self.pagina(v)?);
        }
        // La catena: l'intestazione indica la prima pagina, ognuna la successiva.
        self.principale.flush().map_err(io)?;
        let f = self.principale.get_mut();
        f.seek(SeekFrom::Start(4)).map_err(io)?;
        f.write_all(&catena[0].0.to_le_bytes()).map_err(io)?;
        for i in 1..catena.len() {
            f.seek(SeekFrom::Start(catena[i - 1].1)).map_err(io)?;
            f.write_all(&catena[i].0.to_le_bytes()).map_err(io)?;
        }
        f.flush().map_err(io)?;
        avanzamento(1.0);
        Ok(())
    }

    fn dati(&mut self, b: &[u8]) -> Result<u64, String> {
        if self.pos % 2 == 1 {
            self.principale.write_all(&[0]).map_err(io)?;
            self.pos += 1;
        }
        let at = self.pos;
        self.principale.write_all(b).map_err(io)?;
        self.pos += b.len() as u64;
        Ok(at)
    }

    /// Una pagina NDPI con «nessuna pagina dopo»: dove sta e dove sta il puntatore alla pagina dopo.
    fn pagina(&mut self, mut voci: Vec<Voce>) -> Result<(u64, u64), String> {
        voci.sort_by_key(|v| v.0);
        // Prima i valori che non stanno nella voce: per ognuno l'indirizzo a 64 bit.
        let mut campi = Vec::with_capacity(voci.len());
        for (_, _, _, val) in &voci {
            campi.push(match val {
                Valore::Dentro(x) => *x,
                Valore::Fuori(b) => self.dati(b)?,
            });
        }
        let mut b = Vec::with_capacity(2 + voci.len() * 16 + 8);
        b.extend_from_slice(&(voci.len() as u16).to_le_bytes());
        for ((tag, tipo, n, _), campo) in voci.iter().zip(&campi) {
            b.extend_from_slice(&tag.to_le_bytes());
            b.extend_from_slice(&tipo.to_le_bytes());
            b.extend_from_slice(&(*n as u32).to_le_bytes());
            b.extend_from_slice(&(*campo as u32).to_le_bytes());
        }
        let dopo = b.len() as u64;
        b.extend_from_slice(&0u64.to_le_bytes());
        // Le parti alte di ogni valore o indirizzo.
        for campo in &campi {
            b.extend_from_slice(&((*campo >> 32) as u32).to_le_bytes());
        }
        let at = self.dati(&b)?;
        Ok((at, at + dopo))
    }
}

enum Valore {
    /// Il valore nei 4 byte della voce più i 4 dell'estensione (un LONG oltre i 4 GB).
    Dentro(u64),
    /// I byte del valore, scritti fuori.
    Fuori(Vec<u8>),
}

/// (tag, tipo, quanti, valore)
type Voce = (u16, u16, u64, Valore);

fn ascii(tag: u16, s: &str) -> Voce {
    let mut b = s.as_bytes().to_vec();
    b.push(0);
    // Negli NDPI le stringhe stanno sempre fuori dalla voce, anche le cortissime.
    (tag, 2, b.len() as u64, Valore::Fuori(b))
}

/// Le voci di ogni pagina (livello o foto del vetrino): misure, JPEG YCbCr a striscia unica, risoluzione.
/// Il valore del tag 65428 dai 4 byte presi: ognuno in XOR con una costante, il primo nel byte alto.
/// Con meno di 44 intervalli NDP.view non guarda il byte basso (qui 0 ^ 0x2A, come negli scanner).
fn firma(b: &[(u64, Campione, u8); 4], intervalli: u64) -> u32 {
    let basso = if intervalli >= 44 { b[3].2 } else { 0 };
    u32::from_be_bytes([b[0].2 ^ 0x1D, b[1].2 ^ 0x6E, b[2].2 ^ 0xDB, basso ^ 0x2A])
}

fn voci_comuni(w: u32, h: u32, inizio: u64, lunghezza: u64, mpp: f32, data: &str) -> Vec<Voce> {
    let per_cm = (10_000.0 / mpp.max(1e-6) as f64).round().clamp(1.0, u32::MAX as f64) as u64;
    let rat = |v: u64| Valore::Fuori([v as u32, 1].iter().flat_map(|x| x.to_le_bytes()).collect());
    vec![
        (256, 4, 1, Valore::Dentro(w as u64)),
        (257, 4, 1, Valore::Dentro(h as u64)),
        (258, 3, 3, Valore::Fuori([8u16, 8, 8].iter().flat_map(|v| v.to_le_bytes()).collect())),
        (259, 3, 1, Valore::Dentro(7)),
        (262, 3, 1, Valore::Dentro(6)),
        ascii(271, "Hamamatsu"),
        ascii(272, "Cedro"),
        (273, 4, 1, Valore::Dentro(inizio)),
        (277, 3, 1, Valore::Dentro(3)),
        (278, 4, 1, Valore::Dentro(h as u64)),
        (279, 4, 1, Valore::Dentro(lunghezza)),
        (282, 5, 1, rat(per_cm)),
        (283, 5, 1, rat(per_cm)),
        (296, 3, 1, Valore::Dentro(3)),
        ascii(305, &format!("Cedro {}", env!("CARGO_PKG_VERSION"))),
        ascii(306, data),
        // (1, 1): 4:4:4, due SHORT nei 4 byte.
        (530, 3, 2, Valore::Dentro(1 | (1 << 16))),
        (65420, 3, 1, Valore::Dentro(1)),
        (65422, 9, 1, Valore::Dentro(0)),
        (65423, 9, 1, Valore::Dentro(0)),
    ]
}

/// Le proprietà in chiaro (65449) che NDP.view e OpenSlide mostrano.
fn mappa_proprieta(meta: &Meta) -> String {
    ["Property.Version=4.1".to_string(), "Product=Cedro".to_string(), format!("Objective.Lens.Magnificant={}", crate::svs::trim_num(meta.lente)), format!("Cedro.Originale={}", meta.originale)].join("\r\n")
}

fn data_ora() -> String {
    // «AAAA:MM:GG hh:mm:ss» come i TIFF; il giorno in UTC basta.
    let secondi = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let (giorni, resto) = (secondi / 86_400, secondi % 86_400);
    // Da giorni dal 1970 a data (algoritmo di Howard Hinnant).
    let z = giorni as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let g = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let a = yoe + era * 400 + (m <= 2) as i64;
    format!("{a:04}:{m:02}:{g:02} {:02}:{:02}:{:02}", resto / 3600, resto % 3600 / 60, resto % 60)
}

/// Codifica una sola volta un blocco 8 × 8 per avere le tabelle e i segmenti dell'intestazione.
fn campione(qualita: u8) -> Result<Vec<u8>, String> {
    let mut b = Vec::new();
    let mut enc = jpeg_encoder::Encoder::new(&mut b, qualita);
    enc.set_sampling_factor(jpeg_encoder::SamplingFactor::R_4_4_4);
    enc.encode(&[255u8; 8 * 8 * 3], 8, 8, jpeg_encoder::ColorType::Rgb).map_err(|e| format!("JPEG non scritto: {e}"))?;
    Ok(b)
}

/// I segmenti di un JPEG fino al SOS compreso: (marcatore, posizione, lunghezza totale col marcatore).
fn segmenti(b: &[u8]) -> Result<Vec<(u8, usize, usize)>, String> {
    let mut v = Vec::new();
    let mut i = 2;
    while i + 4 <= b.len() {
        if b[i] != 0xFF {
            return Err("JPEG non valido".into());
        }
        let m = b[i + 1];
        let len = u16::from_be_bytes([b[i + 2], b[i + 3]]) as usize + 2;
        v.push((m, i, len));
        if m == 0xDA {
            return Ok(v);
        }
        i += len;
    }
    Err("JPEG senza SOS".into())
}

/// L'intestazione del JPEG unico del livello, nell'ordine degli scanner: APP0, COM, le DQT, un solo DHT
/// con tutte le tabelle, SOF (lati oltre 65.535 a 0, come fa Hamamatsu), DRI, SOS. Le tabelle sono le
/// stesse degli intervalli.
fn intestazione(l: &Livello) -> Result<Vec<u8>, String> {
    let c = campione(l.qualita)?;
    let seg = segmenti(&c)?;
    let di = |m: u8| seg.iter().filter(move |s| s.0 == m).map(|&(_, at, len)| &c[at..at + len]);
    let mut h = vec![0xFF, 0xD8];
    di(0xE0).for_each(|s| h.extend_from_slice(s));
    let com = b"Cedro NDPI\0";
    h.extend_from_slice(&[0xFF, 0xFE]);
    h.extend_from_slice(&((com.len() + 2) as u16).to_be_bytes());
    h.extend_from_slice(com);
    di(0xDB).for_each(|s| h.extend_from_slice(s));
    let tabelle: Vec<u8> = di(0xC4).flat_map(|s| s[4..].iter().copied()).collect();
    h.extend_from_slice(&[0xFF, 0xC4]);
    h.extend_from_slice(&((tabelle.len() + 2) as u16).to_be_bytes());
    h.extend_from_slice(&tabelle);
    let mut sof = di(0xC0).next().ok_or("JPEG senza SOF")?.to_vec();
    let lato = |v: u32| if v > MAX_JPEG { 0u16 } else { v as u16 };
    sof[5..7].copy_from_slice(&lato(l.h).to_be_bytes());
    sof[7..9].copy_from_slice(&lato(l.w).to_be_bytes());
    h.extend_from_slice(&sof);
    h.extend_from_slice(&[0xFF, 0xDD, 0, 4]);
    h.extend_from_slice(&(l.dri as u16).to_be_bytes());
    di(0xDA).for_each(|s| h.extend_from_slice(s));
    Ok(h)
}

/// Un intervallo: la tessera `tw` × 8 come JPEG a sé, di cui si tengono solo i dati compressi (fra il
/// SOS e la fine). Le tabelle sono le stesse per tutti (qualità fissa, tabelle di Huffman standard).
fn intervallo(px: &[u8], tw: u32, qualita: u8) -> Result<Vec<u8>, String> {
    let mut b = Vec::with_capacity(px.len() / 8);
    let mut enc = jpeg_encoder::Encoder::new(&mut b, qualita);
    enc.set_sampling_factor(jpeg_encoder::SamplingFactor::R_4_4_4);
    enc.encode(px, tw as u16, MCU as u16, jpeg_encoder::ColorType::Rgb).map_err(|e| format!("JPEG non scritto: {e}"))?;
    let &(_, at, len) = segmenti(&b)?.last().ok_or("JPEG senza SOS")?;
    if b.len() < at + len + 2 || b[b.len() - 2..] != [0xFF, 0xD9] {
        return Err("JPEG senza fine".into());
    }
    Ok(b[at + len..b.len() - 2].to_vec())
}

/// La fascia (`righe` righe pari, `w` pixel pari) ridotta di 2 volte con la media dei 2 × 2 pixel.
fn riduci(fascia: &[u8], w: usize, righe: usize) -> Vec<u8> {
    let (ow, oh) = (w / 2, righe / 2);
    let mut out = vec![0u8; ow * oh * 3];
    let n = lavoratori().min(oh).max(1);
    let per = oh.div_ceil(n);
    std::thread::scope(|sc| {
        for (i, pezzo) in out.chunks_mut(per * ow * 3).enumerate() {
            sc.spawn(move || {
                for (j, riga) in pezzo.chunks_exact_mut(ow * 3).enumerate() {
                    let y = (i * per + j) * 2;
                    let (a, b) = (&fascia[y * w * 3..(y + 1) * w * 3], &fascia[(y + 1) * w * 3..(y + 2) * w * 3]);
                    for x in 0..ow {
                        for c in 0..3 {
                            let s = a[x * 6 + c] as u32 + a[x * 6 + 3 + c] as u32 + b[x * 6 + c] as u32 + b[x * 6 + 3 + c] as u32;
                            riga[x * 3 + c] = ((s + 2) / 4) as u8;
                        }
                    }
                }
            });
        }
    });
    out
}

/// Legge le misure dei livelli di un NDPI (per le prove).
#[cfg(test)]
fn leggi_u64(f: &mut File, pos: u64) -> u64 {
    let mut b = [0u8; 8];
    f.seek(SeekFrom::Start(pos)).unwrap();
    std::io::Read::read_exact(f, &mut b).unwrap();
    u64::from_le_bytes(b)
}

/// Rilegge un NDPI intero e, per ogni pagina con `McuStarts`, rifà la firma come NDP.view (a sé,
/// senza usare lo scrittore): (firma scritta, firma ricalcolata, maschera).
#[cfg(test)]
fn firme_del_file(path: &Path) -> Vec<(u32, u32, u32)> {
    let b = std::fs::read(path).unwrap();
    let u16_ = |o: usize| u16::from_le_bytes([b[o], b[o + 1]]) as u64;
    let u32_ = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap()) as u64;
    let mut out = Vec::new();
    let mut ifd = u64::from_le_bytes(b[4..12].try_into().unwrap()) as usize;
    while ifd != 0 {
        let n = u16_(ifd) as usize;
        let alto = |i: usize| u32_(ifd + 2 + 12 * n + 8 + 4 * i) << 32;
        let mut tag = std::collections::HashMap::new();
        for i in 0..n {
            let e = ifd + 2 + 12 * i;
            tag.insert(u16_(e), (u32_(e + 4), u32_(e + 8) | alto(i)));
        }
        if let (Some(&(_, inizio)), Some(&(quante, dove)), Some(&(_, scritta))) = (tag.get(&273), tag.get(&65426), tag.get(&65428)) {
            let st: Vec<u64> = (0..quante as usize).map(|i| u32_(dove as usize + 4 * i)).collect();
            let fine = tag[&279].1;
            let n = st.len();
            let lungo = |i: usize| if i + 1 < n { st[i + 1] - st[i] } else { fine - st[i] };
            let byte = |i: usize, p: u64| {
                let l = lungo(i);
                let o = if p == 0 { (l - 3).min(42) } else { (l - 3).min((l - 2) * p / 100) };
                b[(inizio + st[i] + o) as usize]
            };
            let basso = if n >= 44 { byte((n - 1).min(42), 72) } else { 0 };
            let f = u32::from_be_bytes([byte(n * 72 / 100, 0) ^ 0x1D, byte(n * 80 / 100, 75) ^ 0x6E, byte(n * 75 / 100, 80) ^ 0xDB, basso ^ 0x2A]);
            out.push((scritta as u32, f, if n >= 44 { u32::MAX } else { 0xFFFF_FF00 }));
        }
        ifd = u64::from_le_bytes(b[ifd + 2 + 12 * n..ifd + 10 + 12 * n].try_into().unwrap()) as usize;
    }
    out
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn disposizione_del_vetrino_del_laboratorio() {
        let d = disegno(153_856, 334_848);
        // 7 livelli fino a circa 2400 × 5200, al massimo 256 pixel di bianco a destra.
        assert_eq!(d.livelli.len(), 7, "{d:?}");
        assert_eq!(d.livelli[0].1, 334_848);
        assert!(d.livelli[0].0 >= 153_856 && d.livelli[0].0 - 153_856 <= 256, "{:?}", d);
        for (k, &(w, h)) in d.livelli.iter().enumerate() {
            assert_eq!(w, d.livelli[0].0 >> k);
            assert_eq!(h, d.livelli[0].1 >> k);
            assert_eq!(w % 8, 0);
            assert_eq!(h % 8, 0);
            assert_eq!(w, d.across * 8 * (d.dri0 >> k));
        }
        assert!(d.across <= 64 && d.dri0 * 8 <= MAX_TESSERA as u32);
        // Come lo scanner S360: 188160 = 49 tessere da 3840.
        let h = disegno(188_160, 101_376);
        assert_eq!(h.livelli[0], (188_160, 101_376));
        // Un vetrino piccolo non si allunga quasi.
        let p = disegno(3000, 2000);
        assert_eq!(p.livelli, vec![(3000, 2000)]);
    }

    #[test]
    fn un_ndpi_scritto_si_rilegge_uguale() {
        let d = std::env::temp_dir().join(format!("cedro-ndpi-scrivi-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/svs/cmu1-pezzo.svs");
        let s = Slide::open(&src).unwrap();
        let prima = s.read_level(&src, 0).unwrap();
        let out = d.join("x.ndpi");
        let f = scrivi(&s, &src, &out, Scelte { qualita: 90, macro_: true }, &|_| {}).unwrap();
        assert!(f.byte > 0);
        assert!(crate::ndpi::is_ndpi(&out));
        // L'intestazione: TIFF classico con l'indirizzo della prima pagina a 64 bit.
        let mut file = File::open(&out).unwrap();
        assert!(leggi_u64(&mut file, 4) > 12);
        // La firma che NDP.view controlla, rifatta dal file.
        let firme = firme_del_file(&out);
        assert_eq!(firme.len(), f.livelli.len());
        assert!(firme.iter().all(|&(a, b, m)| a & m == b & m), "{firme:x?}");
        // Cedro stesso lo apre come Hamamatsu, con le misure del pieno.
        let t = Slide::open(&out).unwrap();
        assert_eq!((t.full().width, t.full().height), f.livelli[0]);
        assert_eq!(t.magnification.map(|m| m.round()), Some(lente(&s).round()));
        let dopo = t.read_level(&out, 0).unwrap();
        let (w, h) = (prima.width() as usize, prima.height() as usize);
        let mut somma = 0u64;
        for y in 0..h {
            let a = &prima.as_raw()[y * w * 3..(y + 1) * w * 3];
            let b = &dopo.as_raw()[y * dopo.width() as usize * 3..][..w * 3];
            somma += a.iter().zip(b).map(|(a, b)| (*a as i32 - *b as i32).unsigned_abs() as u64).sum::<u64>();
        }
        let diff = somma as f64 / (w * h * 3) as f64;
        assert!(diff < 3.0, "differenza media {diff}");
        if let Ok(dir) = std::env::var("CEDRO_NDPI_TENGO") {
            let _ = std::fs::copy(&out, Path::new(&dir).join("x.ndpi"));
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Un vetrino grande quanto si vuole, bianco con qualche pezzo di tessuto vero, per provare gli
    /// NDPI oltre 65.535 pixel in NDP.view senza file da centinaia di GB: CEDRO_NDPI_MOSAICO=LxA,
    /// CEDRO_NDPI_IN=vetrino da cui prendere il tessuto, CEDRO_NDPI_OUT=file.ndpi.
    /// `cargo test --release --lib -- --ignored ndpi_mosaico_a_mano --nocapture`
    #[test]
    #[ignore]
    fn ndpi_mosaico_a_mano() {
        let (Ok(misure), Ok(src), Ok(out)) = (std::env::var("CEDRO_NDPI_MOSAICO"), std::env::var("CEDRO_NDPI_IN"), std::env::var("CEDRO_NDPI_OUT")) else { return };
        let (w, h) = misure.split_once('x').map(|(a, b)| (a.parse::<u32>().unwrap(), b.parse::<u32>().unwrap())).unwrap();
        let src = Path::new(&src);
        let s = Slide::open(src).unwrap();
        let lato = 2048u32;
        let (sw, sh) = (s.full().width, s.full().height);
        // CEDRO_NDPI_DA=x,y: da dove prendere il pezzo (se no dal centro).
        let (dx, dy) = std::env::var("CEDRO_NDPI_DA").ok().and_then(|v| v.split_once(',').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))).unwrap_or(((sw / 2).saturating_sub(lato / 2), (sh / 2).saturating_sub(lato / 2)));
        let pezzo = s.read_region(src, 0, dx, dy, lato.min(sw), lato.min(sh)).unwrap();
        // I pezzi: agli angoli, al centro e a cavallo dei 65.536 pixel, dove un errore si vedrebbe.
        let mut dove = vec![(0, 0), (w - lato, 0), (0, h - lato), (w - lato, h - lato), (w / 2 - lato / 2, h / 2 - lato / 2)];
        if w > 65_536 + lato {
            dove.push((65_536 - lato / 2, h / 3));
        }
        if h > 65_536 + lato {
            dove.push((w / 3, 65_536 - lato / 2));
        }
        // CEDRO_NDPI_PASSO=N: pezzi di tessuto dappertutto, uno ogni N pixel.
        if let Some(passo) = std::env::var("CEDRO_NDPI_PASSO").ok().and_then(|p| p.parse::<u32>().ok()).filter(|p| *p >= lato) {
            dove = (0..=(h - lato) / passo).flat_map(|j| (0..=(w - lato) / passo).map(move |i| (i * passo, j * passo))).collect();
        }
        let meta = Meta { w, h, lente: 40.0, mpp: 0.25, originale: "mosaico di prova".into() };
        let t = std::time::Instant::now();
        let mut fonte = |sink: &mut dyn FnMut(&[u8]) -> Result<(), String>| -> Result<(), String> {
            let fascia = 512u32;
            let mut righe = vec![255u8; (w * fascia) as usize * 3];
            for y0 in (0..h).step_by(fascia as usize) {
                let n = fascia.min(h - y0);
                righe.truncate((w * n) as usize * 3);
                righe.fill(255);
                for &(px, py) in &dove {
                    for y in y0.max(py)..(y0 + n).min(py + pezzo.height()) {
                        let src = &pezzo.as_raw()[((y - py) * pezzo.width()) as usize * 3..][..pezzo.width() as usize * 3];
                        let at = (((y - y0) * w) + px) as usize * 3;
                        righe[at..at + src.len()].copy_from_slice(src);
                    }
                }
                sink(&righe)?;
            }
            Ok(())
        };
        let f = scrivi_da(&meta, Path::new(&out), 90, &mut fonte, &|| None, &|_| {}).unwrap();
        println!("mosaico: {:?}, {} byte in {:.1} s", f.livelli, f.byte, t.elapsed().as_secs_f32());
    }

    #[test]
    fn oltre_65535_il_sof_dice_zero() {
        let l = Livello::new(70_000, 80, 1, 70_000 / 8, 90, Uscita::Principale).unwrap();
        let h = intestazione(&l).unwrap();
        let sof = h.windows(2).position(|w| w == [0xFF, 0xC0]).unwrap();
        assert_eq!(&h[sof + 5..sof + 9], &[0, 80, 0, 0]);
        // Come negli scanner: un solo DHT con tutte le tabelle, prima del SOF.
        let dht: Vec<usize> = h.windows(2).enumerate().filter(|(_, w)| *w == [0xFF, 0xC4]).map(|(i, _)| i).collect();
        assert!(dht.len() == 1 && dht[0] < sof, "{dht:?}");
        let dri = h.windows(2).position(|w| w == [0xFF, 0xDD]).unwrap();
        assert_eq!(u16::from_be_bytes([h[dri + 4], h[dri + 5]]) as u32, 70_000 / 8);
    }

    /// Con CEDRO_NDPI_IN=vetrino e CEDRO_NDPI_OUT=file.ndpi: l'NDPI del vetrino vero, coi tempi.
    /// `cargo test --release --lib -- --ignored ndpi_a_mano --nocapture`
    #[test]
    #[ignore]
    fn ndpi_a_mano() {
        let (Ok(src), Ok(out)) = (std::env::var("CEDRO_NDPI_IN"), std::env::var("CEDRO_NDPI_OUT")) else { return };
        let src = Path::new(&src);
        let s = Slide::open(src).unwrap();
        let q = std::env::var("CEDRO_NDPI_Q").ok().and_then(|q| q.parse().ok()).unwrap_or(90);
        let t = std::time::Instant::now();
        let ultimo = std::cell::Cell::new(0u32);
        let f = scrivi(&s, src, Path::new(&out), Scelte { qualita: q, macro_: true }, &|p| {
            let p = (p * 100.0) as u32;
            if p >= ultimo.get() + 5 {
                ultimo.set(p);
                eprintln!("{p}% {:.0} s", t.elapsed().as_secs_f32());
            }
        })
        .unwrap();
        println!("ndpi: {:?} da {:?}, {} byte in {:.1} s", f.livelli, f.originale, f.byte, t.elapsed().as_secs_f32());
    }
}
