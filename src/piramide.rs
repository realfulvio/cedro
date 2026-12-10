//! Un vetrino riscritto come vetrino: un TIFF piramidale a tessere JPEG, nel formato Aperio (.svs)
//! o OME-TIFF (.ome.tiff). È quello che i laboratori vogliono quando un MIRAX, un NDPI o un CZI
//! deve finire in un programma che legge solo SVS (o in QuPath / OMERO): pochi GB invece delle
//! centinaia di un TIFF piatto senza perdita.
//!
//! Si scrive tutto a strisce, senza mai aprire il vetrino intero: il livello pieno arriva una fila
//! di tessere alla volta (`Slide::read_rows`), si taglia in tessere da 256 × 256 che si codificano in
//! JPEG su tutti i core e si scrivono subito. Le tessere sono JPEG «RGB» come quelle degli scanner
//! Aperio: i tre canali così come sono, 4:4:4, senza intestazione JFIF e con fotometria RGB nel TIFF
//! (vedi `jpeg`). Ogni fascia di 256
//! righe, ridotta di 4 volte (media dei 4 × 4 pixel), passa al livello sotto, e così via fino a un
//! livello di circa 2000 pixel di lato: la piramide esce in una sola lettura del vetrino. Le tessere
//! tutte di un colore (il vetro vuoto, le zone non fotografate) si scrivono una volta sola e si
//! puntano tutte lì. In fondo al file la miniatura, l'etichetta e la foto del vetrino (LZW) e le
//! pagine TIFF (BigTIFF quando serve).
//!
//! Aperio: livello pieno, miniatura, livelli ridotti, etichetta, macro, con le descrizioni «Aperio
//! Image Library» che leggono OpenSlide, QuPath, ImageScope e Bio-Formats (MPP e AppMag compresi).
//! OME-TIFF: il livello pieno con i ridotti come SubIFD e l'OME-XML, l'etichetta e la macro come
//! immagini a parte.

use std::collections::HashMap;
use std::io::{Seek, SeekFrom, Write};
use std::path::Path;

use crate::input_file::File;
use crate::svs::Slide;

/// Il lato delle tessere.
pub const LATO: u32 = 256;
/// Ci si ferma quando il livello più piccolo ha il lato lungo entro questa misura.
const ULTIMO_LATO: u32 = 2048;
/// La miniatura (pagina 2 degli Aperio).
const MINIATURA: u32 = 1024;
/// La riduzione fra un livello e l'altro, come negli Aperio.
const PASSO: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stile {
    /// Aperio .svs.
    Svs,
    /// OME-TIFF piramidale (SubIFD).
    OmeTiff,
}

/// Cosa mettere nel file.
#[derive(Clone, Copy, Debug)]
pub struct Scelte {
    pub qualita: u8,
    pub etichetta: bool,
    pub macro_: bool,
}

/// Il file scritto.
#[derive(Debug)]
pub struct Fatto {
    /// Le misure dei livelli, dal pieno al più piccolo.
    pub livelli: Vec<(u32, u32)>,
    pub byte: u64,
    pub etichetta: bool,
    pub macro_: bool,
}

/// I livelli della piramide che esce da un livello pieno `w` × `h`.
pub fn misure(w: u32, h: u32) -> Vec<(u32, u32)> {
    let mut v = vec![(w, h)];
    while let Some(&(a, b)) = v.last() {
        if a.max(b) <= ULTIMO_LATO || a <= 1 || b <= 1 {
            break;
        }
        v.push((a.div_ceil(PASSO as u32), b.div_ceil(PASSO as u32)));
    }
    v
}

/// Scrive il vetrino `path` (letto in `s`) come vetrino piramidale in `out`.
pub fn scrivi(s: &Slide, path: &Path, out: &Path, stile: Stile, scelte: Scelte, avanzamento: &dyn Fn(f32)) -> Result<Fatto, String> {
    scrivi_con_roi(s, path, out, stile, scelte, None, avanzamento)
}

/// Come `scrivi`, con le regioni (ROI) da mettere nell'OME-XML: le forme e i riferimenti
/// dell'immagine (vedi `qupath::ome_roi`). Per gli SVS non contano.
pub fn scrivi_con_roi(s: &Slide, path: &Path, out: &Path, stile: Stile, scelte: Scelte, roi: Option<&(String, String)>, avanzamento: &dyn Fn(f32)) -> Result<Fatto, String> {
    let pieno = s.full();
    let (w0, h0) = (pieno.width, pieno.height);
    let livelli = misure(w0, h0);
    // Oltre circa 3,5 GB di pixel serve il BigTIFF; i JPEG sono molto più piccoli, ma il margine è sicuro.
    let big = w0 as u64 * h0 as u64 * 3 > 3_500_000_000;
    let file = File::create(out).map_err(|e| format!("non posso scrivere {}: {e}", out.display()))?;
    let mut sc = Scrittore::new(std::io::BufWriter::with_capacity(4 << 20, file), big, scelte.qualita.clamp(40, 95), &livelli)?;
    let fatto = (|| -> Result<Fatto, String> {
        let mut righe = 0u64;
        s.read_rows(path, 0, |_, rows| {
            sc.push(0, rows)?;
            righe += (rows.len() / (w0 as usize * 3)) as u64;
            avanzamento(0.97 * righe as f32 / h0.max(1) as f32);
            Ok(())
        })?;
        for k in 0..sc.livelli.len() {
            sc.flush(k)?;
        }
        // Le immagini in più: miniatura (dal livello più piccolo), etichetta, macro.
        let ultimo = sc.livelli.last().map(|l| (l.w, l.h)).unwrap_or((1, 1));
        let piccolo = image::RgbImage::from_raw(ultimo.0, ultimo.1, std::mem::take(&mut sc.ultimo)).ok_or("miniatura non valida")?;
        let mini = if piccolo.width().max(piccolo.height()) > MINIATURA {
            crate::imgfmt::miniatura(&image::DynamicImage::ImageRgb8(piccolo), MINIATURA, MINIATURA).to_rgb8()
        } else {
            piccolo
        };
        let extra = |want: bool, ifd: Option<usize>| -> Option<image::RgbImage> { ifd.filter(|_| want).and_then(|i| s.read_extra(path, i).ok()) };
        let etichetta = extra(scelte.etichetta, s.label);
        let macro_ = extra(scelte.macro_, s.macro_image);
        let fatto = Fatto { livelli: livelli.clone(), byte: 0, etichetta: etichetta.is_some(), macro_: macro_.is_some() };
        sc.chiudi(stile, s, &mini, etichetta.as_ref(), macro_.as_ref(), roi)?;
        Ok(fatto)
    })();
    match fatto {
        Ok(mut f) => {
            f.byte = std::fs::metadata(out).map(|m| m.len()).unwrap_or(0);
            avanzamento(1.0);
            Ok(f)
        }
        Err(e) => {
            // Un file a metà non serve a nessuno.
            drop(sc);
            let _ = std::fs::remove_file(out);
            Err(e)
        }
    }
}

/// Un livello mentre si scrive: la fascia di righe in attesa e dove sono finite le sue tessere.
struct Livello {
    w: u32,
    h: u32,
    across: usize,
    /// `LATO` righe larghe `across * LATO` pixel; a destra resta bianco.
    fascia: Vec<u8>,
    piene: usize,
    /// Indirizzo e grandezza di ogni tessera, fila per fila.
    tessere: Vec<(u64, u64)>,
}

enum Tessera {
    Jpeg(Vec<u8>),
    /// Tutta di un colore: si scrive una volta sola.
    Tinta([u8; 3]),
}

struct Scrittore<W: Write + Seek> {
    w: W,
    pos: u64,
    big: bool,
    qualita: u8,
    livelli: Vec<Livello>,
    /// Le righe del livello più piccolo, per la miniatura.
    ultimo: Vec<u8>,
    tinte: HashMap<[u8; 3], (u64, u64)>,
}

fn io(e: std::io::Error) -> String {
    format!("file non scritto: {e}")
}

fn lavoratori() -> usize {
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4)
}

impl<W: Write + Seek> Scrittore<W> {
    fn new(mut w: W, big: bool, qualita: u8, misure: &[(u32, u32)]) -> Result<Self, String> {
        // L'indirizzo della prima pagina si scrive alla fine.
        if big {
            w.write_all(b"II+\0\x08\0\0\0").map_err(io)?;
            w.write_all(&0u64.to_le_bytes()).map_err(io)?;
        } else {
            w.write_all(b"II*\0").map_err(io)?;
            w.write_all(&0u32.to_le_bytes()).map_err(io)?;
        }
        let livelli = misure
            .iter()
            .map(|&(lw, lh)| {
                let across = lw.div_ceil(LATO) as usize;
                Livello { w: lw, h: lh, across, fascia: vec![255; across * (LATO * LATO) as usize * 3], piene: 0, tessere: Vec::with_capacity(across * lh.div_ceil(LATO) as usize) }
            })
            .collect();
        Ok(Scrittore { w, pos: if big { 16 } else { 8 }, big, qualita, livelli, ultimo: Vec::new(), tinte: HashMap::new() })
    }

    /// Righe intere (larghe quanto il livello `k`) che arrivano al livello `k`.
    fn push(&mut self, k: usize, mut data: &[u8]) -> Result<(), String> {
        let lato = LATO as usize;
        let rb = self.livelli[k].w as usize * 3;
        if k + 1 == self.livelli.len() {
            self.ultimo.extend_from_slice(data);
        }
        while data.len() >= rb {
            let l = &mut self.livelli[k];
            let passo = l.across * lato * 3;
            let prendi = (lato - l.piene).min(data.len() / rb);
            for r in 0..prendi {
                let dst = (l.piene + r) * passo;
                l.fascia[dst..dst + rb].copy_from_slice(&data[r * rb..(r + 1) * rb]);
            }
            l.piene += prendi;
            data = &data[prendi * rb..];
            if l.piene == lato {
                self.flush(k)?;
            }
        }
        Ok(())
    }

    /// Scrive le tessere della fascia del livello `k` (anche a metà, in fondo) e passa la fascia
    /// ridotta al livello sotto.
    fn flush(&mut self, k: usize) -> Result<(), String> {
        let lato = LATO as usize;
        let righe = self.livelli[k].piene;
        if righe == 0 {
            return Ok(());
        }
        let qualita = self.qualita;
        let (tessere, ridotta) = {
            let l = &mut self.livelli[k];
            let passo = l.across * lato * 3;
            // In fondo, le righe che mancano sono bianche.
            l.fascia[righe * passo..].fill(255);
            let l = &self.livelli[k];
            let across = l.across;
            let fascia = &l.fascia;
            let n = lavoratori().min(across).max(1);
            let per = across.div_ceil(n);
            std::thread::scope(|sc| -> Result<(Vec<Tessera>, Option<Vec<u8>>), String> {
                let giu = (k + 1 < self.livelli.len()).then(|| sc.spawn(move || riduci(fascia, passo, l.w as usize, righe)));
                let hs: Vec<_> = (0..n)
                    .map(|i| {
                        sc.spawn(move || -> Result<Vec<Tessera>, String> {
                            let mut v = Vec::new();
                            let mut px = vec![0u8; lato * lato * 3];
                            for c in i * per..((i + 1) * per).min(across) {
                                for y in 0..lato {
                                    let src = y * passo + c * lato * 3;
                                    px[y * lato * 3..(y + 1) * lato * 3].copy_from_slice(&fascia[src..src + lato * 3]);
                                }
                                let p0 = [px[0], px[1], px[2]];
                                v.push(if px.chunks_exact(3).all(|p| p == p0) { Tessera::Tinta(p0) } else { Tessera::Jpeg(jpeg(&px, qualita)?) });
                            }
                            Ok(v)
                        })
                    })
                    .collect();
                let mut tutte = Vec::with_capacity(across);
                for h in hs {
                    tutte.extend(h.join().map_err(|_| "codifica interrotta".to_string())??);
                }
                let ridotta = match giu {
                    Some(g) => Some(g.join().map_err(|_| "riduzione interrotta".to_string())?),
                    None => None,
                };
                Ok((tutte, ridotta))
            })?
        };
        for t in tessere {
            let dove = match t {
                Tessera::Jpeg(b) => self.scrivi_dati(&b)?,
                Tessera::Tinta(c) => match self.tinte.get(&c) {
                    Some(&d) => d,
                    None => {
                        let b = jpeg(&[c[0], c[1], c[2]].repeat(lato * lato), qualita)?;
                        let d = self.scrivi_dati(&b)?;
                        self.tinte.insert(c, d);
                        d
                    }
                },
            };
            self.livelli[k].tessere.push(dove);
        }
        let l = &mut self.livelli[k];
        l.piene = 0;
        // La fascia si riusa: torna bianca anche a destra.
        l.fascia.fill(255);
        if let Some(r) = ridotta {
            self.push(k + 1, &r)?;
        }
        Ok(())
    }

    fn scrivi_dati(&mut self, b: &[u8]) -> Result<(u64, u64), String> {
        let at = self.pos;
        self.w.write_all(b).map_err(io)?;
        self.pos += b.len() as u64;
        Ok((at, b.len() as u64))
    }

    /// Un valore fuori dalla voce, allineato a 2 byte.
    fn fuori(&mut self, b: &[u8]) -> Result<u64, String> {
        if self.pos % 2 == 1 {
            self.scrivi_dati(&[0])?;
        }
        Ok(self.scrivi_dati(b)?.0)
    }

    fn parola(&self, v: u64) -> Vec<u8> {
        if self.big {
            v.to_le_bytes().to_vec()
        } else {
            (v as u32).to_le_bytes().to_vec()
        }
    }

    /// Scrive una pagina TIFF (le voci in qualsiasi ordine) con «nessuna pagina dopo»; restituisce
    /// dove sta e dove sta il puntatore alla pagina dopo.
    fn pagina(&mut self, mut voci: Vec<Voce>) -> Result<(u64, u64), String> {
        voci.sort_by_key(|v| v.0);
        let dentro = if self.big { 8 } else { 4 };
        for v in voci.iter_mut() {
            if v.3.len() > dentro {
                let at = self.fuori(&v.3.clone())?;
                v.3 = self.parola(at);
            } else {
                v.3.resize(dentro, 0);
            }
        }
        if self.pos % 2 == 1 {
            self.scrivi_dati(&[0])?;
        }
        let at = self.pos;
        let mut b = Vec::new();
        if self.big {
            b.extend_from_slice(&(voci.len() as u64).to_le_bytes());
        } else {
            b.extend_from_slice(&(voci.len() as u16).to_le_bytes());
        }
        for (tag, tipo, n, val) in &voci {
            b.extend_from_slice(&tag.to_le_bytes());
            b.extend_from_slice(&tipo.to_le_bytes());
            if self.big {
                b.extend_from_slice(&n.to_le_bytes());
            } else {
                b.extend_from_slice(&(*n as u32).to_le_bytes());
            }
            b.extend_from_slice(val);
        }
        let prossima = at + b.len() as u64;
        b.extend_from_slice(&self.parola(0));
        self.scrivi_dati(&b)?;
        Ok((at, prossima))
    }

    /// Le voci di un livello a tessere.
    fn voci_livello(&self, k: usize, descrizione: &str, mpp: Option<f32>, ridotto: bool) -> Vec<Voce> {
        let l = &self.livelli[k];
        let lungo: u16 = if self.big { 16 } else { 4 };
        let offs: Vec<u8> = l.tessere.iter().flat_map(|t| self.parola(t.0)).collect();
        let counts: Vec<u8> = l.tessere.iter().flat_map(|t| self.parola(t.1)).collect();
        let mut v = vec![
            (254, 4, 1, (ridotto as u32).to_le_bytes().to_vec()),
            (256, 4, 1, l.w.to_le_bytes().to_vec()),
            (257, 4, 1, l.h.to_le_bytes().to_vec()),
            (258, 3, 3, [8u16, 8, 8].iter().flat_map(|v| v.to_le_bytes()).collect()),
            (259, 3, 1, 7u16.to_le_bytes().to_vec()),
            // RGB come negli Aperio veri: con YCbCr (6) ImageScope convertiva i colori due volte.
            (262, 3, 1, 2u16.to_le_bytes().to_vec()),
            (277, 3, 1, 3u16.to_le_bytes().to_vec()),
            (284, 3, 1, 1u16.to_le_bytes().to_vec()),
            (305, 2, 6, b"Cedro\0".to_vec()),
            (322, 4, 1, LATO.to_le_bytes().to_vec()),
            (323, 4, 1, LATO.to_le_bytes().to_vec()),
            (324, lungo, l.tessere.len() as u64, offs),
            (325, lungo, l.tessere.len() as u64, counts),
        ];
        if !descrizione.is_empty() {
            v.push(ascii(270, descrizione));
        }
        if let Some(m) = mpp {
            let scala = self.livelli[0].w as f64 / l.w as f64;
            v.extend(risoluzione(m as f64 * scala));
        }
        v
    }

    /// Le pagine in fondo e l'indirizzo della prima nell'intestazione.
    fn chiudi(&mut self, stile: Stile, s: &Slide, mini: &image::RgbImage, etichetta: Option<&image::RgbImage>, macro_: Option<&image::RgbImage>, roi: Option<&(String, String)>) -> Result<(), String> {
        let mpp = s.mpp.filter(|m| *m > 0.0 && m.is_finite());
        let (w0, h0) = (self.livelli[0].w, self.livelli[0].h);
        let q = self.qualita;
        let mut catena: Vec<(u64, u64)> = Vec::new();
        match stile {
            Stile::Svs => {
                let coda = {
                    let mut c = String::new();
                    if let Some(m) = s.magnification.filter(|m| *m > 0.0) {
                        c.push_str(&format!("|AppMag = {}", crate::svs::trim_num(m)));
                    }
                    if let Some(m) = mpp {
                        c.push_str(&format!("|MPP = {m:.4}"));
                    }
                    c.push_str(&format!("|ScanScope ID = Cedro|Originale = {}", s.vendor.name()));
                    c
                };
                let testa = "Aperio Image Library v12.0.15 \r\n";
                let d0 = format!("{testa}{w0}x{h0} [0,0 {w0}x{h0}] ({LATO}x{LATO}) JPEG/RGB Q={q}{coda}");
                let v = self.voci_livello(0, &d0, mpp, false);
                catena.push(self.pagina(v)?);
                let dm = format!("{testa}{w0}x{h0} -> {}x{} - {coda}", mini.width(), mini.height());
                let v = self.voci_strisce(mini, &dm, 0)?;
                catena.push(self.pagina(v)?);
                for k in 1..self.livelli.len() {
                    let (lw, lh) = (self.livelli[k].w, self.livelli[k].h);
                    let d = format!("{testa}{w0}x{h0} [0,0 {w0}x{h0}] ({LATO}x{LATO}) -> {lw}x{lh} JPEG/RGB Q={q}{coda}");
                    let v = self.voci_livello(k, &d, mpp, false);
                    catena.push(self.pagina(v)?);
                }
                if let Some(e) = etichetta {
                    let v = self.voci_strisce(e, &format!("{testa}label {}x{}", e.width(), e.height()), 1)?;
                    catena.push(self.pagina(v)?);
                }
                if let Some(m) = macro_ {
                    let v = self.voci_strisce(m, &format!("{testa}macro {}x{}", m.width(), m.height()), 9)?;
                    catena.push(self.pagina(v)?);
                }
            }
            Stile::OmeTiff => {
                // Prima i livelli ridotti (SubIFD, fuori dalla catena), poi la pagina piena che li indica.
                let mut sotto = Vec::new();
                for k in 1..self.livelli.len() {
                    let v = self.voci_livello(k, "", mpp, true);
                    sotto.push(self.pagina(v)?.0);
                }
                let mut immagini = vec![("vetrino", w0, h0)];
                if let Some(e) = etichetta {
                    immagini.push(("label", e.width(), e.height()));
                }
                if let Some(m) = macro_ {
                    immagini.push(("macro", m.width(), m.height()));
                }
                let mut v = self.voci_livello(0, &ome_xml(&immagini, mpp, roi), mpp, false);
                if !sotto.is_empty() {
                    let tipo: u16 = if self.big { 18 } else { 13 };
                    let b: Vec<u8> = sotto.iter().flat_map(|&o| self.parola(o)).collect();
                    v.push((330, tipo, sotto.len() as u64, b));
                }
                catena.push(self.pagina(v)?);
                for (img, tipo) in [(etichetta, 1u32), (macro_, 9)] {
                    if let Some(i) = img {
                        let v = self.voci_strisce(i, "", tipo)?;
                        catena.push(self.pagina(v)?);
                    }
                }
            }
        }
        // La catena: l'intestazione indica la prima pagina, ognuna la successiva.
        let p0 = self.parola(catena[0].0);
        self.w.seek(SeekFrom::Start(if self.big { 8 } else { 4 })).map_err(io)?;
        self.w.write_all(&p0).map_err(io)?;
        for i in 1..catena.len() {
            let b = self.parola(catena[i].0);
            self.w.seek(SeekFrom::Start(catena[i - 1].1)).map_err(io)?;
            self.w.write_all(&b).map_err(io)?;
        }
        if !self.big && self.pos > u32::MAX as u64 {
            return Err("il file supera i 4 GB del TIFF classico".into());
        }
        self.w.flush().map_err(io)
    }

    /// Un'immagine in più come striscia unica LZW (RGB), come le etichette degli Aperio.
    fn voci_strisce(&mut self, img: &image::RgbImage, descrizione: &str, tipo: u32) -> Result<Vec<Voce>, String> {
        let dati = weezl::encode::Encoder::with_tiff_size_switch(weezl::BitOrder::Msb, 8).encode(img.as_raw()).map_err(|e| format!("LZW: {e:?}"))?;
        let (at, n) = self.scrivi_dati(&dati)?;
        let lungo: u16 = if self.big { 16 } else { 4 };
        let mut v = vec![
            (254, 4, 1, tipo.to_le_bytes().to_vec()),
            (256, 4, 1, img.width().to_le_bytes().to_vec()),
            (257, 4, 1, img.height().to_le_bytes().to_vec()),
            (258, 3, 3, [8u16, 8, 8].iter().flat_map(|v| v.to_le_bytes()).collect()),
            (259, 3, 1, 5u16.to_le_bytes().to_vec()),
            (262, 3, 1, 2u16.to_le_bytes().to_vec()),
            (273, lungo, 1, self.parola(at)),
            (277, 3, 1, 3u16.to_le_bytes().to_vec()),
            (278, 4, 1, img.height().to_le_bytes().to_vec()),
            (279, lungo, 1, self.parola(n)),
            (284, 3, 1, 1u16.to_le_bytes().to_vec()),
            (305, 2, 6, b"Cedro\0".to_vec()),
        ];
        if !descrizione.is_empty() {
            v.push(ascii(270, descrizione));
        }
        Ok(v)
    }
}

/// (tag, tipo, quanti, byte del valore)
type Voce = (u16, u16, u64, Vec<u8>);

fn ascii(tag: u16, s: &str) -> Voce {
    let mut b = s.as_bytes().to_vec();
    b.push(0);
    (tag, 2, b.len() as u64, b)
}

/// XResolution, YResolution e ResolutionUnit (centimetri) per `mpp` micrometri per pixel.
fn risoluzione(mpp: f64) -> Vec<Voce> {
    let per_cm = (10_000.0 / mpp * 1000.0).round().clamp(1.0, u32::MAX as f64) as u32;
    let r: Vec<u8> = [per_cm, 1000].iter().flat_map(|v| v.to_le_bytes()).collect();
    vec![(282, 5, 1, r.clone()), (283, 5, 1, r), (296, 3, 1, 3u16.to_le_bytes().to_vec())]
}

/// L'OME-XML della pagina piena: un'immagine per pagina della catena (vetrino, etichetta, macro).
fn ome_xml(immagini: &[(&str, u32, u32)], mpp: Option<f32>, roi: Option<&(String, String)>) -> String {
    let mut x = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?><OME xmlns=\"http://www.openmicroscopy.org/Schemas/OME/2016-06\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:schemaLocation=\"http://www.openmicroscopy.org/Schemas/OME/2016-06 http://www.openmicroscopy.org/Schemas/OME/2016-06/ome.xsd\" Creator=\"Cedro\">");
    for (i, (nome, w, h)) in immagini.iter().enumerate() {
        let fisico = match (i, mpp) {
            (0, Some(m)) => format!(" PhysicalSizeX=\"{m}\" PhysicalSizeXUnit=\"µm\" PhysicalSizeY=\"{m}\" PhysicalSizeYUnit=\"µm\""),
            _ => String::new(),
        };
        x.push_str(&format!(
            "<Image ID=\"Image:{i}\" Name=\"{nome}\"><Pixels ID=\"Pixels:{i}\" DimensionOrder=\"XYCZT\" Type=\"uint8\" SizeX=\"{w}\" SizeY=\"{h}\" SizeC=\"3\" SizeZ=\"1\" SizeT=\"1\" Interleaved=\"true\"{fisico}><Channel ID=\"Channel:{i}:0\" SamplesPerPixel=\"3\"><LightPath/></Channel><TiffData IFD=\"{i}\" PlaneCount=\"1\"/></Pixels>{}</Image>",
            match (i, roi) {
                (0, Some((_, rif))) => rif.as_str(),
                _ => "",
            }
        ));
    }
    // Le regioni vengono dopo le immagini, come vuole lo schema OME.
    if let Some((forme, _)) = roi {
        x.push_str(forme);
    }
    x.push_str("</OME>");
    x
}

/// Una tessera in JPEG come le scrivono gli scanner Aperio («JPEG/RGB»): i valori R, G e B entrano
/// nel JPEG così come sono, senza passare da YCbCr, tutti e tre a piena risoluzione (4:4:4) e con la
/// stessa tabella di quantizzazione; componenti 0, 1, 2 e nessun marcatore di colore, byte per byte
/// come le tessere di un Aperio vero. Senza l'intestazione JFIF (che vuol dire «YCbCr»): i colori li
/// dà la fotometria RGB del TIFF, come per gli Aperio. Niente segmento Adobe: zune-jpeg (e quindi
/// Cedro fino alla 0.72.2) con «Adobe, trasformazione 0» non legge più la tessera.
///
/// Fino alla 0.72.2 le tessere erano JFIF YCbCr con fotometria YCbCr: OpenSlide e Cedro le leggevano
/// giuste, ma Aperio ImageScope e Bio-Formats (QuPath, Fiji, OMERO) convertivano due volte e il vetro
/// diventava fucsia e i nuclei verdi.
pub(crate) fn jpeg_rgb(px: &[u8], w: u16, h: u16, qualita: u8) -> Result<Vec<u8>, String> {
    use jpeg_encoder::QuantizationTableType::Custom;
    let mut out = Vec::with_capacity(px.len() / 8);
    let mut enc = jpeg_encoder::Encoder::new(&mut out, qualita);
    enc.set_sampling_factor(jpeg_encoder::SamplingFactor::R_4_4_4);
    let t = tabella_qualita(qualita);
    enc.set_quantization_tables(Custom(Box::new(t)), Custom(Box::new(t)));
    // «Ycbcr» per il codificatore vuol dire «prendi i tre valori come sono»: sono R, G e B.
    enc.encode(px, w, h, jpeg_encoder::ColorType::Ycbcr).map_err(|e| format!("JPEG non scritto: {e}"))?;
    senza_jfif(out)
}

/// La tabella di quantizzazione della luminanza (JPEG, allegato K) alla qualità `q`, con la stessa
/// scala di libjpeg: è quella che il codificatore usa per la luminanza, qui per tutti e tre i canali.
fn tabella_qualita(q: u8) -> [u16; 64] {
    const LUMA: [u16; 64] = [
        16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56, 14, 17, 22, 29, 51, 87, 80, 62, 18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113, 92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99,
    ];
    let q = q.clamp(1, 100) as u32;
    let scala = if q < 50 { 5000 / q } else { 200 - q * 2 };
    LUMA.map(|v| ((v as u32 * scala + 50) / 100).clamp(1, 255) as u16)
}

/// Il JPEG senza il segmento APP0 «JFIF» che il codificatore mette subito dopo l'inizio.
fn senza_jfif(mut b: Vec<u8>) -> Result<Vec<u8>, String> {
    if b.len() < 6 || b[..4] != [0xFF, 0xD8, 0xFF, 0xE0] {
        return Err("JPEG non scritto: intestazione inattesa".into());
    }
    let n = u16::from_be_bytes([b[4], b[5]]) as usize;
    if b.len() < 4 + n || !b[6..].starts_with(b"JFIF\0") {
        return Err("JPEG non scritto: intestazione inattesa".into());
    }
    b.drain(2..4 + n);
    Ok(b)
}

/// Le componenti del JPEG chiamate «R», «G», «B» (82, 71, 66) invece di 0, 1, 2, nel SOF e nel SOS,
/// sul posto: la lunghezza non cambia. È come libjpeg marca il JPEG in RGB quando non c'è il segmento
/// Adobe: chi guarda solo il JPEG (i visori DICOM nel browser) capisce che non è YCbCr. Per gli SVS
/// restano 0, 1, 2 come negli Aperio; Cedro (zune-jpeg) usa la posizione delle componenti e li legge
/// uguali.
pub(crate) fn componenti_rgb(b: &mut [u8]) -> Result<(), String> {
    let mut i = 2;
    let (mut sof, mut sos) = (false, false);
    while i + 4 <= b.len() && b[i] == 0xFF {
        let m = b[i + 1];
        let n = u16::from_be_bytes([b[i + 2], b[i + 3]]) as usize;
        if i + 2 + n > b.len() {
            break;
        }
        match m {
            0xC0 if b[i + 9] == 3 => {
                for k in 0..3 {
                    b[i + 10 + 3 * k] = b"RGB"[k];
                }
                sof = true;
            }
            0xDA if b[i + 4] == 3 => {
                for k in 0..3 {
                    b[i + 5 + 2 * k] = b"RGB"[k];
                }
                sos = true;
                break;
            }
            _ => {}
        }
        i += 2 + n;
    }
    if sof && sos {
        Ok(())
    } else {
        Err("JPEG della tessera inatteso".into())
    }
}

/// Una tessera del vetrino (vedi `jpeg_rgb`).
fn jpeg(px: &[u8], qualita: u8) -> Result<Vec<u8>, String> {
    jpeg_rgb(px, LATO as u16, LATO as u16, qualita)
}

/// La fascia (`righe` righe, `w` pixel utili, `passo` byte per riga) ridotta di `PASSO` volte con la
/// media dei pixel; ai bordi la media dei pixel che ci sono. Righe in parallelo.
fn riduci(fascia: &[u8], passo: usize, w: usize, righe: usize) -> Vec<u8> {
    let ow = w.div_ceil(PASSO);
    let oh = righe.div_ceil(PASSO);
    let mut out = vec![0u8; ow * oh * 3];
    let n = lavoratori().min(oh).max(1);
    let per = oh.div_ceil(n);
    std::thread::scope(|sc| {
        for (i, pezzo) in out.chunks_mut(per * ow * 3).enumerate() {
            sc.spawn(move || {
                let mut somma = vec![0u32; ow * 3];
                for (j, riga) in pezzo.chunks_exact_mut(ow * 3).enumerate() {
                    let oy = i * per + j;
                    let (y0, y1) = (oy * PASSO, (oy * PASSO + PASSO).min(righe));
                    somma.fill(0);
                    for y in y0..y1 {
                        let r = &fascia[y * passo..y * passo + w * 3];
                        for (x, p) in r.chunks_exact(3).enumerate() {
                            let s = &mut somma[(x / PASSO) * 3..(x / PASSO) * 3 + 3];
                            s[0] += p[0] as u32;
                            s[1] += p[1] as u32;
                            s[2] += p[2] as u32;
                        }
                    }
                    let dy = (y1 - y0) as u32;
                    for ox in 0..ow {
                        let dx = (((ox + 1) * PASSO).min(w) - ox * PASSO) as u32;
                        let d = dx * dy;
                        for c in 0..3 {
                            riga[ox * 3 + c] = ((somma[ox * 3 + c] + d / 2) / d) as u8;
                        }
                    }
                }
            });
        }
    });
    out
}

#[cfg(test)]
mod prove {
    use super::*;

    fn cmu() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/svs/cmu1-pezzo.svs")
    }

    #[test]
    fn le_misure_scendono_di_quattro() {
        assert_eq!(misure(153_856, 334_848), vec![(153_856, 334_848), (38_464, 83_712), (9_616, 20_928), (2_404, 5_232), (601, 1_308)]);
        assert_eq!(misure(1000, 800), vec![(1000, 800)]);
    }

    #[test]
    fn svs_e_ome_si_rileggono_uguali() {
        let d = std::env::temp_dir().join(format!("cedro-piramide-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let src = cmu();
        let s = Slide::open(&src).unwrap();
        let prima = s.read_level(&src, 0).unwrap();
        for (stile, nome) in [(Stile::Svs, "x.svs"), (Stile::OmeTiff, "x.ome.tiff")] {
            let out = d.join(nome);
            let f = scrivi(&s, &src, &out, stile, Scelte { qualita: 90, etichetta: true, macro_: true }, &|_| {}).unwrap();
            assert!(f.byte > 0);
            if stile == Stile::Svs {
                // Cedro stesso lo riconosce come Aperio, con gli stessi livelli.
                let t = Slide::open(&out).unwrap();
                assert_eq!(t.full().width, prima.width());
                assert_eq!(t.levels.len(), f.livelli.len());
                assert_eq!(t.mpp.map(|m| (m * 1000.0).round()), s.mpp.map(|m| (m * 1000.0).round()));
                assert_eq!(t.label.is_some(), s.label.is_some());
                let dopo = t.read_level(&out, 0).unwrap();
                let diff = prima.as_raw().iter().zip(dopo.as_raw()).map(|(a, b)| (*a as i32 - *b as i32).abs() as u64).sum::<u64>() as f64 / prima.as_raw().len() as f64;
                assert!(diff < 6.0, "differenza media {diff}");
                // Come gli Aperio veri: fotometria RGB e tessere senza JFIF (niente «YCbCr» da nessuna parte).
                for l in &t.levels {
                    assert_eq!((l.compression, l.photometric), (crate::svs::JPEG, 2));
                    assert!(l.tables.is_none());
                }
                let bytes = std::fs::read(&out).unwrap();
                let l = &t.levels[0];
                let tessera = &bytes[l.offsets[0] as usize..(l.offsets[0] + l.counts[0]) as usize];
                assert_eq!(&tessera[..2], &[0xFF, 0xD8]);
                assert!(!tessera.windows(4).any(|w| w == b"JFIF"), "la tessera dice ancora JFIF");
                if let Ok(d) = std::env::var("CEDRO_PIRAMIDE_TENGO") { let _ = std::fs::copy(&out, Path::new(&d).join("x.svs")); }
            } else {
                // Il lettore TIFF di base vede la pagina piena a tessere.
                let mut dec = tiff::decoder::Decoder::new(std::io::BufReader::new(std::fs::File::open(&out).unwrap())).unwrap();
                assert_eq!(dec.dimensions().unwrap(), (prima.width(), prima.height()));
                let desc = dec.get_tag_ascii_string(tiff::tags::Tag::ImageDescription).unwrap();
                assert!(desc.contains("<OME") && desc.contains("SizeX"), "{desc}");
                if let Ok(d) = std::env::var("CEDRO_PIRAMIDE_TENGO") { let _ = std::fs::copy(&out, Path::new(&d).join("x.ome.tiff")); }
            }
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Con CEDRO_PIRAMIDE_IN=vetrino (svs, ndpi, mrxs, vsi…) e CEDRO_PIRAMIDE_OUT=cartella: SVS e OME-TIFF
    /// del vetrino vero, con i tempi. `cargo test --release --lib -- --ignored piramide_a_mano --nocapture`
    #[test]
    #[ignore]
    fn piramide_a_mano() {
        let (Ok(src), Ok(dir)) = (std::env::var("CEDRO_PIRAMIDE_IN"), std::env::var("CEDRO_PIRAMIDE_OUT")) else { return };
        let src = Path::new(&src);
        let s = Slide::open(src).unwrap();
        for (stile, ext) in [(Stile::Svs, "svs"), (Stile::OmeTiff, "ome.tiff")] {
            let out = Path::new(&dir).join(format!("prova.{ext}"));
            let t = std::time::Instant::now();
            let q = std::env::var("CEDRO_PIRAMIDE_Q").ok().and_then(|q| q.parse().ok()).unwrap_or(82);
            let f = scrivi(&s, src, &out, stile, Scelte { qualita: q, etichetta: true, macro_: true }, &|_| {}).unwrap();
            println!("{ext}: {:?} {} byte in {:.1} s", f.livelli, f.byte, t.elapsed().as_secs_f32());
        }
    }

    /// Decodifica una tessera senza nessuna conversione di colore: i valori che ci sono dentro.
    fn valori_grezzi(b: &[u8]) -> Vec<u8> {
        use zune_core::colorspace::ColorSpace;
        let mut dec = zune_jpeg::JpegDecoder::new(zune_core::bytestream::ZCursor::new(b));
        dec.decode_headers().unwrap();
        // Senza marcatori il decodificatore pensa YCbCr (con gli id R, G, B pensa RGB): chiedendo
        // quello che pensa non converte niente.
        let dentro = dec.input_colorspace().unwrap();
        assert!(matches!(dentro, ColorSpace::YCbCr | ColorSpace::RGB), "{dentro:?}");
        dec.set_options(zune_core::options::DecoderOptions::default().jpeg_set_out_colorspace(dentro));
        dec.decode().unwrap()
    }

    #[test]
    fn la_tessera_tiene_i_colori_puri_in_rgb() {
        // Quadrati di colori puri e due tinte da vetrino (vetro bianco, nucleo viola scuro, eosina).
        let colori: [[u8; 3]; 8] = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 255], [0, 0, 0], [40, 30, 100], [230, 150, 200], [255, 0, 255]];
        let lato = LATO as usize;
        let mut px = vec![0u8; lato * lato * 3];
        for y in 0..lato {
            for x in 0..lato {
                let c = colori[(y / 64) * 4 % 8 + (x / 64) % 4];
                px[(y * lato + x) * 3..(y * lato + x) * 3 + 3].copy_from_slice(&c);
            }
        }
        let b = jpeg(&px, 90).unwrap();
        // Niente JFIF né Adobe: dopo l'inizio subito le tabelle e il resto, come le tessere Aperio.
        assert_eq!(&b[..2], &[0xFF, 0xD8]);
        assert!(!b.windows(2).any(|w| w == [0xFF, 0xE0] || w == [0xFF, 0xEE]));
        // Componenti 0, 1, 2 a piena risoluzione, come nelle tessere Aperio.
        let sof = b.windows(2).position(|w| w == [0xFF, 0xC0]).unwrap();
        assert_eq!(b[sof + 9], 3);
        assert_eq!([b[sof + 10], b[sof + 11], b[sof + 13], b[sof + 14], b[sof + 16], b[sof + 17]], [0, 0x11, 1, 0x11, 2, 0x11]);
        // Dentro ci sono i valori RGB, non YCbCr: al centro di ogni quadrato il colore è quello.
        let v = valori_grezzi(&b);
        for (i, c) in colori.iter().enumerate() {
            let (qy, qx) = ((i / 4) % 2, i % 4);
            let p = ((qy * 64 + 32) * lato + qx * 64 + 32) * 3;
            for k in 0..3 {
                assert!((v[p + k] as i32 - c[k] as i32).abs() <= 3, "colore {c:?} letto {:?}", &v[p..p + 3]);
            }
        }
    }

    #[test]
    fn componenti_rgb_si_leggono_uguali() {
        let px: Vec<u8> = (0..LATO * LATO).flat_map(|i| [(i % 251) as u8, (i % 97) as u8 * 2, 200]).collect();
        let a = jpeg(&px, 90).unwrap();
        let mut b = a.clone();
        componenti_rgb(&mut b).unwrap();
        assert_eq!(a.len(), b.len());
        let sof = b.windows(2).position(|w| w == [0xFF, 0xC0]).unwrap();
        assert_eq!([b[sof + 10], b[sof + 13], b[sof + 16]], *b"RGB");
        let sos = b.windows(2).position(|w| w == [0xFF, 0xDA]).unwrap();
        assert_eq!([b[sos + 5], b[sos + 7], b[sos + 9]], *b"RGB");
        assert_eq!(valori_grezzi(&a), valori_grezzi(&b));
        // Chi guarda solo il JPEG ora lo prende per RGB.
        let mut dec = zune_jpeg::JpegDecoder::new(zune_core::bytestream::ZCursor::new(&b[..]));
        dec.decode_headers().unwrap();
        assert_eq!(dec.input_colorspace(), Some(zune_core::colorspace::ColorSpace::RGB));
    }

    #[test]
    fn riduzione_media_ai_bordi() {
        // 5 × 2 pixel: la seconda colonna d'uscita ha un pixel solo di larghezza.
        let mut f = vec![0u8; 8 * 3 * 2];
        for y in 0..2 {
            for x in 0..5 {
                let v = if x == 4 { 200 } else { 100 };
                f[y * 24 + x * 3..y * 24 + x * 3 + 3].copy_from_slice(&[v, v, v]);
            }
        }
        let r = riduci(&f, 24, 5, 2);
        assert_eq!(r, vec![100, 100, 100, 200, 200, 200]);
    }
}
