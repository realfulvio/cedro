//! Il vetrino in Cedro 4 Labs, da guardare davvero: si ingrandisce con la rotella fino ai pixel dello
//! scanner, si trascina, si salta da un punto all'altro con la panoramica. Un thread di fondo apre il file
//! e legge, insieme ad altri (vedi `lettori`), le tessere del livello giusto per lo zoom (512 pixel di lato);
//! il disegno prende quelle pronte e, sotto, l'anteprima intera, così non si vede mai un buco.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};

use super::gfx::Image;
use crate::svs::Slide;

/// Il lato di una tessera letta dal file (pixel del livello).
pub const TESSERA: u32 = 512;
/// Quante tessere si tengono in memoria (circa 1 MB l'una; sul telefono meno).
#[cfg(not(target_os = "android"))]
const TENUTE: usize = 120;
#[cfg(target_os = "android")]
const TENUTE: usize = 56;
/// Lo zoom più grande: 2 punti dello schermo per pixel dello scanner (su un vetrino a 20× arriva a 40×;
/// oltre sarebbe solo ingrandimento digitale, sfocato).
pub const Z_MAX: f32 = 2.0;

/// Lo zoom più grande per questo riquadro: `Z_MAX`, ma su un'immagine piccola almeno 4 volte l'intero.
pub fn z_max(fit: f32) -> f32 {
    Z_MAX.max(fit * 4.0)
}

/// Chiave di una tessera: livello, colonna, riga.
pub type Chiave = (usize, u32, u32);

/// Le misure del vetrino che servono al disegno, lette dal thread di fondo.
#[derive(Clone, Debug)]
pub struct Misure {
    /// Larghezza e altezza di ogni livello, dal pieno al più piccolo.
    pub livelli: Vec<(u32, u32)>,
    /// Micrometri per pixel del livello pieno.
    pub mpp: Option<f32>,
    /// L'ingrandimento dello scanner al livello pieno (20×, 40×); se manca, dai micrometri per pixel.
    pub ingr: Option<f32>,
}

impl Misure {
    pub fn pieno(&self) -> (f32, f32) {
        let (w, h) = self.livelli.first().copied().unwrap_or((1, 1));
        (w.max(1) as f32, h.max(1) as f32)
    }

    /// L'ingrandimento del livello pieno, se si sa: quello dello scanner, o 10 / µm per pixel.
    pub fn ingr0(&self) -> Option<f32> {
        self.ingr.filter(|m| *m > 0.0).or_else(|| self.mpp.filter(|m| *m > 0.0).map(|m| 10.0 / m))
    }
}

#[derive(Default)]
struct Comune {
    misure: Option<Misure>,
    errore: Option<String>,
    /// Tessere pronte (None = non si è potuta leggere), con l'ultimo fotogramma in cui sono servite.
    tessere: HashMap<Chiave, (Option<Image>, u64)>,
    /// Quelle da leggere, la prima per prima; il disegno le rimpiazza a ogni fotogramma.
    voglio: Vec<Chiave>,
    in_lettura: HashSet<Chiave>,
    fotogramma: u64,
    chiuso: bool,
}

impl Comune {
    /// Mette una tessera letta e tiene la memoria entro `tenute`: via le meno usate di recente, ma mai quelle servite
    /// nell'ultimo fotogramma o nel precedente. Se lo schermo ne mostra più di quante se ne tengono, la memoria cresce
    /// di quel tanto: scacciare le tessere visibili le farebbe rileggere all'infinito (il telefono, a certi zoom,
    /// non finiva più di disegnare e restava a colonne sgranate).
    fn inserisci(&mut self, k: Chiave, img: Option<Image>, tenute: usize) {
        let f = self.fotogramma;
        self.tessere.insert(k, (img, f));
        if self.tessere.len() > tenute {
            let mut vecchie: Vec<(u64, Chiave)> = self.tessere.iter().filter(|(_, (_, u))| u + 1 < f).map(|(k, (_, u))| (*u, *k)).collect();
            vecchie.sort();
            let via = self.tessere.len() - tenute;
            for (_, k) in vecchie.into_iter().take(via) {
                self.tessere.remove(&k);
            }
        }
    }
}

/// Dove si guarda: zoom (punti dello schermo per pixel pieno) e centro, in pixel del livello pieno.
#[derive(Clone, Copy, Debug)]
pub struct Vista {
    pub z: f32,
    pub cx: f32,
    pub cy: f32,
    /// Vero finché non si è toccato lo zoom: il vetrino resta intero anche se la finestra cambia.
    pub intero: bool,
    /// Il riquadro del visore nell'ultimo fotogramma.
    pub r: (f32, f32, f32, f32),
    /// La parte del visore che non è sotto il pannello e l'elenco: «Intero» ci sta dentro, il centro è il suo.
    pub zona: (f32, f32, f32, f32),
}

pub struct Vetrino {
    pub path: PathBuf,
    comune: Arc<(Mutex<Comune>, Condvar)>,
    pub vista: RefCell<Vista>,
}

impl Vetrino {
    /// Apre il vetrino in un thread di fondo; `wake` ridisegna quando arriva qualcosa.
    pub fn apri(path: &Path, wake: Arc<dyn Fn() + Send + Sync>) -> Vetrino {
        let comune: Arc<(Mutex<Comune>, Condvar)> = Arc::new((Mutex::new(Comune::default()), Condvar::new()));
        let c = comune.clone();
        let p = path.to_path_buf();
        let _ = std::thread::Builder::new().name("vetrino".into()).spawn(move || lavora(p, c, wake));
        Vetrino { path: path.to_path_buf(), comune, vista: RefCell::new(Vista { z: 0.0, cx: 0.0, cy: 0.0, intero: true, r: (0.0, 0.0, 0.0, 0.0), zona: (0.0, 0.0, 0.0, 0.0) }) }
    }

    pub fn misure(&self) -> Option<Misure> {
        self.comune.0.lock().ok()?.misure.clone()
    }

    pub fn errore(&self) -> Option<String> {
        self.comune.0.lock().ok()?.errore.clone()
    }

    /// Le tessere pronte fra quelle chieste; le mancanti vanno in coda (le altre richieste si scartano).
    pub fn tessere(&self, chieste: &[Chiave], anche: &[Chiave]) -> Vec<(Chiave, Image)> {
        let (m, cv) = &*self.comune;
        let Ok(mut guard) = m.lock() else { return Vec::new() };
        let c = &mut *guard;
        c.fotogramma += 1;
        let f = c.fotogramma;
        let mut out = Vec::new();
        let mut voglio = Vec::new();
        for (k, prima) in chieste.iter().map(|k| (k, true)).chain(anche.iter().map(|k| (k, false))) {
            match c.tessere.get_mut(k) {
                Some((img, u)) => {
                    *u = f;
                    if let Some(img) = img {
                        out.push((*k, img.clone()));
                    }
                }
                None if prima && !c.in_lettura.contains(k) => voglio.push(*k),
                None => {}
            }
        }
        c.voglio = voglio;
        if !c.voglio.is_empty() {
            // Ci sono più lettori: con una sola sveglia le altre tessere aspetterebbero la prima.
            cv.notify_all();
        }
        out
    }

    /// Le tessere già lette di un livello dentro la zona (colonne e righe), senza chiederne altre.
    pub fn pronte(&self, livello: usize, cols: (u32, u32), righe: (u32, u32)) -> Vec<(Chiave, Image)> {
        let Ok(mut guard) = self.comune.0.lock() else { return Vec::new() };
        let c = &mut *guard;
        let f = c.fotogramma;
        let mut out = Vec::new();
        for ty in righe.0..=righe.1 {
            for tx in cols.0..=cols.1 {
                // Servono come fondo mentre arrivano quelle giuste: non vanno scacciate.
                if let Some((Some(img), u)) = c.tessere.get_mut(&(livello, tx, ty)) {
                    *u = f;
                    out.push(((livello, tx, ty), img.clone()));
                }
            }
        }
        out
    }

    /// Lo zoom che fa stare tutto il vetrino nel riquadro.
    pub fn intero(m: &Misure, r: (f32, f32, f32, f32)) -> f32 {
        let (w0, h0) = m.pieno();
        ((r.2 / w0).min(r.3 / h0) * 0.97).max(1e-6)
    }

    /// Tiene zoom e centro nei limiti: non più piccolo di intero, non oltre `Z_MAX`, e il vetrino non esce.
    pub fn limita(v: &mut Vista, m: &Misure) {
        let (w0, h0) = m.pieno();
        let fit = Self::intero(m, v.zona);
        if v.intero || v.z <= 0.0 {
            v.z = fit;
            v.cx = w0 / 2.0;
            v.cy = h0 / 2.0;
        }
        v.z = v.z.clamp(fit, z_max(fit));
        let (hw, hh) = (v.zona.2 / 2.0 / v.z, v.zona.3 / 2.0 / v.z);
        v.cx = if hw * 2.0 >= w0 { w0 / 2.0 } else { v.cx.clamp(hw, w0 - hw) };
        v.cy = if hh * 2.0 >= h0 { h0 / 2.0 } else { v.cy.clamp(hh, h0 - hh) };
    }

    /// Ingrandisce di `k` tenendo fermo il punto dello schermo (`px`, `py`).
    pub fn zoom_a(&self, k: f32, px: f32, py: f32) {
        let Some(m) = self.misure() else { return };
        let mut v = self.vista.borrow_mut();
        Self::limita(&mut v, &m);
        let (mx, my) = (v.zona.0 + v.zona.2 / 2.0, v.zona.1 + v.zona.3 / 2.0);
        let (ix, iy) = (v.cx + (px - mx) / v.z, v.cy + (py - my) / v.z);
        let fit = Self::intero(&m, v.zona);
        v.z = (v.z * k).clamp(fit, z_max(fit));
        v.cx = ix - (px - mx) / v.z;
        v.cy = iy - (py - my) / v.z;
        v.intero = (v.z - fit).abs() <= fit * 1e-3;
        Self::limita(&mut v, &m);
    }

    /// Lo zoom `z` (punti per pixel pieno) al centro di quello che si guarda; 0 = intero.
    pub fn zoom(&self, z: f32) {
        let Some(m) = self.misure() else { return };
        let mut v = self.vista.borrow_mut();
        Self::limita(&mut v, &m);
        v.intero = z <= 0.0;
        v.z = z;
        Self::limita(&mut v, &m);
        // Uno zoom che non ingrandisce oltre l'intero è l'intero.
        let fit = Self::intero(&m, v.zona);
        if (v.z - fit).abs() <= fit * 1e-3 {
            v.intero = true;
            Self::limita(&mut v, &m);
        }
    }

    /// Porta il centro di quello che si guarda al punto (pixel pieni).
    pub fn centra(&self, cx: f32, cy: f32) {
        let Some(m) = self.misure() else { return };
        let mut v = self.vista.borrow_mut();
        Self::limita(&mut v, &m);
        v.intero = false;
        v.cx = cx;
        v.cy = cy;
        Self::limita(&mut v, &m);
    }

    /// Vero se ci sono tessere in coda o in lettura.
    pub fn occupato(&self) -> bool {
        self.comune.0.lock().map(|c| !c.voglio.is_empty() || !c.in_lettura.is_empty()).unwrap_or(false)
    }
}

impl Drop for Vetrino {
    fn drop(&mut self) {
        let (m, cv) = &*self.comune;
        if let Ok(mut c) = m.lock() {
            c.chiuso = true;
            c.voglio.clear();
        }
        cv.notify_all();
    }
}

/// Il livello da leggere a uno zoom `z` (punti per pixel pieno) su uno schermo con `dpr` pixel per punto:
/// il più piccolo che ha ancora almeno un pixel per pixel dello schermo.
pub fn livello_per(m: &Misure, z: f32, dpr: f32) -> usize {
    let (w0, _) = m.pieno();
    let serve = 1.0 / (z * dpr).max(1e-6);
    let mut best = 0;
    for (i, (w, _)) in m.livelli.iter().enumerate() {
        let giu = w0 / (*w).max(1) as f32;
        if giu <= serve * 1.001 {
            best = i;
        }
    }
    best
}

/// Un'immagine RGB letta dal vetrino, pronta da disegnare.
pub fn da_rgb(rgb: &image::RgbImage) -> Option<Image> {
    let mut rgba = Vec::with_capacity(rgb.as_raw().len() / 3 * 4);
    for p in rgb.as_raw().chunks_exact(3) {
        rgba.extend_from_slice(&[p[0], p[1], p[2], 255]);
    }
    Image::from_rgba(rgb.width(), rgb.height(), &rgba)
}

/// Quanti thread leggono le tessere insieme. Con uno solo, riempire lo schermo dopo uno zoom o un salto voleva
/// una dozzina di letture una dopo l'altra (e ogni lettura usa al più due o tre core); con quattro arriva
/// prima (su un NDPI 40.000 × 30.000, lo zoom a 1:1 da 290 a 170 ms) senza rubare tutto il processore alla finestra.
fn lettori() -> usize {
    std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 4)
}

fn lavora(path: PathBuf, comune: Arc<(Mutex<Comune>, Condvar)>, wake: Arc<dyn Fn() + Send + Sync>) {
    let (m, _) = &*comune;
    let slide = match Slide::open(&path) {
        Ok(s) => s,
        Err(e) => {
            if let Ok(mut c) = m.lock() {
                c.errore = Some(e);
            }
            wake();
            return;
        }
    };
    let misure = Misure { livelli: slide.levels.iter().map(|l| (l.width, l.height)).collect(), mpp: slide.mpp, ingr: slide.magnification };
    if let Ok(mut c) = m.lock() {
        c.misure = Some(misure.clone());
    }
    wake();
    let slide = Arc::new(slide);
    for _ in 1..lettori() {
        let (p, s, mi, c, w) = (path.clone(), slide.clone(), misure.clone(), comune.clone(), wake.clone());
        if std::thread::Builder::new().name("vetrino".into()).spawn(move || leggi_tessere(&p, &s, &mi, &c, &*w)).is_err() {
            break;
        }
    }
    leggi_tessere(&path, &slide, &misure, &comune, &*wake);
}

/// Un lettore: prende la prima tessera in coda, la legge e la mette fra le pronte, finché il vetrino non si chiude.
fn leggi_tessere(path: &Path, slide: &Slide, misure: &Misure, comune: &(Mutex<Comune>, Condvar), wake: &(dyn Fn() + Send + Sync)) {
    let (m, cv) = comune;
    loop {
        let k = {
            let Ok(mut c) = m.lock() else { return };
            while c.voglio.is_empty() && !c.chiuso {
                c = match cv.wait(c) {
                    Ok(c) => c,
                    Err(_) => return,
                };
            }
            if c.chiuso {
                return;
            }
            let k = c.voglio.remove(0);
            c.in_lettura.insert(k);
            k
        };
        // Una tessera fuori dal vetrino resta segnata come vuota: non si richiede a ogni fotogramma.
        let (lw, lh) = misure.livelli.get(k.0).copied().unwrap_or((0, 0));
        let (x, y) = (k.1.saturating_mul(TESSERA), k.2.saturating_mul(TESSERA));
        let img = if x < lw && y < lh {
            let (w, h) = (TESSERA.min(lw - x), TESSERA.min(lh - y));
            // Un decodificatore che cade su una tessera rovinata lascia quella tessera vuota, non il lettore fermo
            // con la tessera «in lettura» per sempre.
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| slide.read_region(path, k.0, x, y, w, h).ok().and_then(|rgb| da_rgb(&rgb)))).ok().flatten()
        } else {
            None
        };
        let Ok(mut c) = m.lock() else { return };
        c.in_lettura.remove(&k);
        c.inserisci(k, img, TENUTE);
        drop(c);
        wake();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_memoria_non_scaccia_le_tessere_che_si_vedono() {
        let mut c = Comune { fotogramma: 100, ..Default::default() };
        // Lo schermo ne mostra 70 (più delle 56 che si tengono) e ce ne sono 10 vecchie.
        for i in 0..70 {
            c.tessere.insert((1, i, 0), (None, 100));
        }
        for i in 0..10 {
            c.tessere.insert((0, i, 0), (None, 10));
        }
        c.inserisci((1, 70, 0), None, 56);
        assert_eq!(c.tessere.len(), 71, "restano tutte le visibili e la nuova, vanno via le vecchie");
        assert!((0..10).all(|i| !c.tessere.contains_key(&(0, i, 0))));
        assert!((0..=70).all(|i| c.tessere.contains_key(&(1, i, 0))));
        // Se lo schermo cambia, quelle non più viste tornano a poter essere scacciate.
        c.fotogramma = 200;
        c.inserisci((2, 0, 0), None, 56);
        assert_eq!(c.tessere.len(), 56);
        assert!(c.tessere.contains_key(&(2, 0, 0)));
    }

    #[test]
    fn livello_giusto_per_lo_zoom() {
        let m = Misure { livelli: vec![(40000, 30000), (10000, 7500), (2500, 1875)], mpp: Some(0.25), ingr: None };
        assert_eq!(livello_per(&m, 1.0, 1.0), 0);
        assert_eq!(livello_per(&m, 0.25, 1.0), 1);
        assert_eq!(livello_per(&m, 0.2, 1.0), 1);
        assert_eq!(livello_per(&m, 0.25, 2.0), 0);
        assert_eq!(livello_per(&m, 0.01, 1.0), 2);
        assert_eq!(m.ingr0(), Some(40.0));
    }

    #[test]
    fn apre_il_vetrino_e_legge_una_tessera() {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/svs/cmu1-pezzo.svs");
        if !p.exists() {
            return;
        }
        let v = Vetrino::apri(&p, Arc::new(|| {}));
        let t0 = std::time::Instant::now();
        let mut misure = None;
        while t0.elapsed().as_secs() < 20 {
            misure = v.misure();
            if misure.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let m = misure.expect("misure del vetrino");
        assert!(m.pieno().0 > 0.0);
        let k = (m.livelli.len() - 1, 0, 0);
        let mut img = Vec::new();
        while t0.elapsed().as_secs() < 20 {
            img = v.tessere(&[k], &[]);
            if !img.is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(img.len(), 1, "la tessera arriva");
    }

    #[test]
    fn piu_lettori_portano_tutte_le_tessere() {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/svs/cmu1-pezzo.svs");
        if !p.exists() {
            return;
        }
        let v = Vetrino::apri(&p, Arc::new(|| {}));
        let t0 = std::time::Instant::now();
        let m = loop {
            if let Some(m) = v.misure() {
                break m;
            }
            assert!(t0.elapsed().as_secs() < 20, "misure del vetrino");
            std::thread::sleep(std::time::Duration::from_millis(10));
        };
        let (w, h) = m.livelli[0];
        let mut chieste: Vec<Chiave> = Vec::new();
        for ty in 0..h.div_ceil(TESSERA) {
            for tx in 0..w.div_ceil(TESSERA) {
                chieste.push((0, tx, ty));
            }
        }
        // Una chiave fuori dal vetrino (livello che non c'è, tessera oltre il bordo): niente tessera, ma i lettori
        // vanno avanti e non restano «occupati» per sempre.
        chieste.push((m.livelli.len() + 3, 0, 0));
        chieste.push((0, 9999, 9999));
        let mut arrivate = 0;
        while t0.elapsed().as_secs() < 60 {
            arrivate = v.tessere(&chieste, &[]).len();
            if arrivate == chieste.len() - 2 && !v.occupato() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(arrivate, chieste.len() - 2, "tutte le tessere vere arrivano");
        assert!(!v.occupato(), "nessuna tessera resta in lettura");
    }
}
