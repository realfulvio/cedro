//! «Foto per il quaderno»: la fotocamera dentro Cedro, col riquadro per il gel, la piastra o il vetrino,
//! poi la foto scattata da raddrizzare e ritagliare col dito, con caso e data scritti sopra. Salva il lavoro
//! «quaderno» del motore (`cedro::quaderno`): un JPEG senza GPS nei Lavori, col caso e l'impronta SHA-256,
//! e apre il menu Condividi di Android per mandarla al PC.
//!
//! La fotocamera la apre il ponte Java (Camera2) solo quando questa schermata si vede: qui arrivano i
//! fotogrammi piccoli già dritti (`camera_fotogramma`) e lo scatto in un file (`camera_scattata`).

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use cedro::ui::gfx::{Align, Fit, Image, Painter, Weight};
use cedro::ui::theme::mix;

use super::{colore, icona_grad, BanAz, Cornice, Rgb, Vista, BIANCO, ICO_CAM, ICO_CONDIVIDI, ICO_IMG, ICO_INFO, TESTA};
use crate::ui::casa::telefono::testo_a;
use crate::ui::{App, Azione, Effetto, Forma, Sorgente};

pub const ICO_LAMPO: &str = "M13 3L5 14h6l-1 7 8-11h-6z";
pub const ICO_RUOTA: &str = "M20 11a8 8 0 1 0-2.3 5.7M20 4v7h-7";
pub const ICO_RITAGLIA: &str = "M6 2v14a2 2 0 0 0 2 2h14M2 6h14a2 2 0 0 1 2 2v14";

const ROSA: Rgb = colore::FOT.1;

/// Cosa si fotografa: dà il consiglio nel mirino e il nome del file.
pub const TIPI: [(&str, &str, &str); 4] = [("Gel", "il gel", "gel"), ("Piastra", "la piastra", "piastra"), ("Vetrino", "il vetrino", "vetrino"), ("Altro", "il soggetto", "foto")];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FotAz {
    Scatta,
    Galleria,
    Torcia,
    Permesso,
    Raddrizza,
    Ritaglia,
    Scritta,
    Gps,
}

pub struct StatoFoto {
    /// Il permesso della fotocamera (None = non ancora saputo) e se Android non lo chiede più.
    pub permesso: Option<bool>,
    pub bloccata: bool,
    chiedi: bool,
    pub flash: bool,
    pub torcia: bool,
    pub errore: Option<String>,
    mirino: Option<Image>,
    /// Lo scatto chiesto al ponte (da prendere) e quello in corso.
    scatto: bool,
    pub in_scatto: bool,
    /// La foto da preparare, letta in un thread.
    pub foto: Option<PathBuf>,
    letta: Option<Result<Image, String>>,
    arrivo: Arc<Mutex<Option<Result<Image, String>>>>,
    girata: Option<(u8, Image)>,
    pub quarti: u8,
    /// Il ritaglio in frazioni della foto girata: x0, y0, x1, y1.
    pub ritaglio: [f32; 4],
    pub ritaglia: bool,
    pub scritta: bool,
    pub gps: bool,
    presa: Option<usize>,
    /// Il lavoro «quaderno» partito da qui: alla fine si apre Condividi con la foto salvata.
    pub lavoro: Option<u32>,
    condividi: Option<PathBuf>,
}

impl Default for StatoFoto {
    fn default() -> Self {
        StatoFoto {
            permesso: None,
            bloccata: false,
            chiedi: false,
            flash: true,
            torcia: false,
            errore: None,
            mirino: None,
            scatto: false,
            in_scatto: false,
            foto: None,
            letta: None,
            arrivo: Arc::new(Mutex::new(None)),
            girata: None,
            quarti: 0,
            ritaglio: [0.0, 0.0, 1.0, 1.0],
            ritaglia: false,
            scritta: true,
            gps: true,
            presa: None,
            lavoro: None,
            condividi: None,
        }
    }
}

impl StatoFoto {
    /// Una foto nuova da preparare (scattata o scelta dalla galleria): si legge in un thread.
    fn prepara(&mut self, path: PathBuf, sveglia: Arc<dyn Fn() + Send + Sync>) {
        self.foto = Some(path.clone());
        self.letta = None;
        self.girata = None;
        self.quarti = 0;
        self.ritaglio = [0.0, 0.0, 1.0, 1.0];
        self.ritaglia = false;
        self.presa = None;
        self.lavoro = None;
        let arrivo = Arc::new(Mutex::new(None));
        self.arrivo = arrivo.clone();
        let non_si_apre = || cedro::i18n::tr_string("Questa foto non si apre");
        let partito = std::thread::Builder::new().name("foto".into()).spawn(move || {
            // Un JPEG rovinato non lascia la scritta «Sto leggendo la foto…» per sempre: il panico diventa un errore.
            let r = std::panic::catch_unwind(|| cedro::ui::media::thumb_of(&path, 1400)).ok().flatten().ok_or_else(non_si_apre);
            *arrivo.lock().unwrap_or_else(|e| e.into_inner()) = Some(r);
            sveglia();
        });
        if partito.is_err() {
            self.letta = Some(Err(non_si_apre()));
        }
    }

    /// La foto letta dal thread è appena arrivata: lo schermo va ridisegnato. Il thread sveglia il ciclo, ma
    /// da solo il risveglio non ridisegna: sul Mi 9T la foto scattata restava su «Sto leggendo la foto…»
    /// finché non si toccava lo schermo.
    fn arrivata(&mut self) -> bool {
        let prima = self.letta.is_none();
        self.ricevi();
        prima && self.letta.is_some()
    }

    fn ricevi(&mut self) {
        if self.letta.is_none() {
            if let Some(r) = self.arrivo.lock().unwrap_or_else(|e| e.into_inner()).take() {
                self.letta = Some(r);
            }
        }
    }

    /// La foto girata come si deve, rifatta solo quando cambia il giro.
    fn immagine(&mut self) -> Option<Image> {
        let Some(Ok(img)) = &self.letta else { return None };
        if self.girata.as_ref().is_none_or(|(q, _)| *q != self.quarti) {
            self.girata = img.girata(self.quarti).map(|g| (self.quarti, g));
        }
        self.girata.as_ref().map(|(_, g)| g.clone())
    }

    fn ritaglio_vero(&self) -> Option<[u16; 4]> {
        let r = self.ritaglio;
        let m = |v: f32| (v.clamp(0.0, 1.0) * 1000.0).round() as u16;
        let r = [m(r[0].min(r[2])), m(r[1].min(r[3])), m(r[0].max(r[2])), m(r[1].max(r[3]))];
        (r != [0, 0, 1000, 1000]).then_some(r)
    }

    /// Raddrizza: un quarto di giro in senso orario; il ritaglio gira con la foto.
    fn gira(&mut self) {
        self.quarti = (self.quarti + 1) % 4;
        let [x0, y0, x1, y1] = self.ritaglio;
        self.ritaglio = [1.0 - y1, x0, 1.0 - y0, x1];
    }
}

/// Il testo scritto sulla foto: caso, data e ora, che cosa è.
pub fn scritta(caso: Option<&str>, tipo: u8) -> String {
    let t = TIPI[(tipo as usize).min(3)].2;
    let quando = cedro::caso::adesso_breve();
    match caso.map(str::trim).filter(|c| !c.is_empty()) {
        Some(c) => format!("{c} · {quando} · {t}"),
        None => format!("{quando} · {t}"),
    }
}

impl App {
    fn foto_mut(&mut self) -> Option<&mut StatoFoto> {
        self.banco.as_mut().map(|b| &mut b.foto)
    }

    fn caso_codice(&self) -> Option<String> {
        self.labs.caso.as_ref().map(|c| c.code.clone())
    }

    // ------------------------------------------------------------------ il ponte con la fotocamera (glue)

    /// La fotocamera serve adesso (schermata del mirino in vista, permesso dato): Some(torcia accesa).
    pub fn camera_voluta(&self) -> Option<bool> {
        let b = self.banco.as_ref()?;
        (self.banco_visibile() && !self.labs.caso_aperto && b.vista == Vista::Foto && b.foto.permesso == Some(true)).then_some(b.foto.torcia)
    }

    /// La schermata del mirino è aperta (anche senza permesso): il ponte ricontrolla il permesso.
    pub fn camera_in_vista(&self) -> bool {
        self.banco_visibile() && self.banco.as_ref().is_some_and(|b| b.vista == Vista::Foto)
    }

    pub fn camera_permesso(&mut self, dato: bool, bloccata: bool) {
        if let Some(f) = self.foto_mut() {
            f.permesso = Some(dato);
            f.bloccata = !dato && bloccata;
        }
    }

    /// Il permesso da chiedere ad Android (una volta per tocco).
    pub fn camera_chiedi(&mut self) -> bool {
        self.foto_mut().is_some_and(|f| std::mem::take(&mut f.chiedi))
    }

    pub fn camera_flash(&mut self, c_e: bool) {
        if let Some(f) = self.foto_mut() {
            f.flash = c_e;
        }
    }

    pub fn camera_errore(&mut self, e: Option<String>) {
        if let Some(f) = self.foto_mut() {
            f.errore = e;
        }
    }

    /// Lo scatto chiesto dal pulsante (da prendere una volta).
    pub fn camera_scatto(&mut self) -> bool {
        self.foto_mut().is_some_and(|f| std::mem::take(&mut f.scatto))
    }

    /// Un fotogramma del mirino: larghezza, altezza, RGBA.
    pub fn camera_fotogramma(&mut self, w: u32, h: u32, rgba: &[u8]) {
        if let Some(f) = self.foto_mut() {
            f.mirino = Image::from_rgba(w, h, rgba);
        }
    }

    /// Lo scatto è nel file (o non è riuscito): si passa alla foto da preparare.
    pub fn camera_scattata(&mut self, r: Result<PathBuf, String>) {
        let sveglia = self.sveglia.clone();
        let Some(b) = self.banco.as_mut() else { return };
        b.foto.in_scatto = false;
        match r {
            Ok(p) => {
                b.foto.prepara(p, sveglia);
                b.vista = Vista::FotoFatta;
                b.foto.torcia = false;
            }
            Err(e) => b.foto.errore = Some(e),
        }
    }

    /// Una foto scelta dalla galleria.
    pub fn foto_scelta(&mut self, path: PathBuf) {
        let sveglia = self.sveglia.clone();
        let Some(b) = self.banco.as_mut() else { return };
        b.foto.prepara(path, sveglia);
        b.vista = Vista::FotoFatta;
        b.foto.torcia = false;
    }

    /// Un lavoro è finito: se è la foto salvata da qui, si apre Condividi.
    pub(in crate::ui) fn foto_lavoro_finito(&mut self, id: u32, r: Result<PathBuf, String>) {
        let Some(b) = self.banco.as_mut() else { return };
        if b.foto.lavoro != Some(id) {
            return;
        }
        b.foto.lavoro = None;
        match r {
            Ok(p) if !p.as_os_str().is_empty() => {
                let caso = self.labs.caso.is_some();
                b.avviso = Some((
                    cedro::i18n::tr_string(if caso { "Salvata nel caso, con l'impronta SHA-256. Scegli dove mandarla dal menu Condividi di Android." } else { "Salvata in Documenti/Cedro, con l'impronta SHA-256. Scegli dove mandarla dal menu Condividi di Android." }),
                    std::time::Instant::now(),
                ));
                b.foto.condividi = Some(p);
            }
            Ok(_) => {}
            Err(e) => b.avviso = Some((e, std::time::Instant::now())),
        }
        (self.sveglia)();
    }

    /// Quello che il banco chiede fuori dal disegno (il menu Condividi dopo il salvataggio, gli eventi del dettato).
    pub fn banco_poll(&mut self) -> Vec<Effetto> {
        let mut v = Vec::new();
        if self.banco.as_mut().is_some_and(|b| b.vista == Vista::FotoFatta && b.foto.foto.is_some() && b.foto.arrivata()) {
            v.push(Effetto::Ridisegna);
        }
        // Lo stesso per il file del banco (un FCS da milioni di eventi): «Sto leggendo il file…» non resta fino al tocco.
        let in_lettura = self.banco.as_ref().and_then(|b| b.aperto.as_ref()).is_some_and(|a| a.dato.is_none());
        if in_lettura && self.banco_pronto() {
            self.banco_ricevi();
            v.push(Effetto::Ridisegna);
        }
        if let Some(p) = self.foto_mut().and_then(|f| f.condividi.take()) {
            v.push(Effetto::Condividi(p));
        }
        let (cambiato, condividi) = self.detta_poll();
        if let Some(p) = condividi {
            v.push(Effetto::Condividi(p));
        }
        if cambiato {
            v.push(Effetto::Ridisegna);
        }
        v
    }

    // ------------------------------------------------------------------ tocchi

    pub(super) fn azione_foto(&mut self, az: FotAz) -> Effetto {
        let Some(b) = self.banco.as_mut() else { return Effetto::Niente };
        let f = &mut b.foto;
        match az {
            FotAz::Scatta => {
                if f.permesso == Some(true) && !f.in_scatto && f.mirino.is_some() {
                    f.scatto = true;
                    f.in_scatto = true;
                    f.errore = None;
                }
            }
            FotAz::Galleria => {
                b.attesa = Some(Vista::FotoFatta);
                return Effetto::Scegli(Sorgente::BancoFoto);
            }
            FotAz::Torcia => f.torcia = !f.torcia && f.flash,
            FotAz::Permesso => f.chiedi = true,
            FotAz::Raddrizza => f.gira(),
            FotAz::Ritaglia => {
                f.ritaglia = !f.ritaglia;
                // La prima volta il riquadro parte un po' dentro la foto, con i pallini a portata di dito.
                if f.ritaglia && f.ritaglio == [0.0, 0.0, 1.0, 1.0] {
                    f.ritaglio = [0.06, 0.06, 0.94, 0.94];
                }
            }
            FotAz::Scritta => f.scritta = !f.scritta,
            FotAz::Gps => f.gps = !f.gps,
        }
        Effetto::Ridisegna
    }

    /// «Salva e manda al PC»: il lavoro «quaderno» del motore, poi Condividi quando è finito.
    pub(super) fn foto_salva(&mut self) -> Effetto {
        let caso = self.caso_codice();
        let Some(b) = self.banco.as_ref() else { return Effetto::Niente };
        let f = &b.foto;
        let Some(path) = f.foto.clone() else { return Effetto::Niente };
        if !matches!(f.letta, Some(Ok(_))) || f.lavoro.is_some() {
            return Effetto::Niente;
        }
        let tipo = b.scheda.min(3);
        let s = cedro::quaderno::Scelte {
            quarti: f.quarti,
            ritaglio: f.ritaglio_vero(),
            scritta: if f.scritta { scritta(caso.as_deref(), tipo) } else { String::new() },
            togli_gps: f.gps,
            tipo: TIPI[tipo as usize].2.into(),
        };
        let nome = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let dim = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let prima = (self.file.take(), self.kind, self.sopra, self.casa_aperta, self.scheda);
        self.file = Some(super::super::Archivio { path: path.clone(), nome, dim });
        self.kind = cedro::Kind::Image;
        let e = self.avvia_con("quaderno", "Foto per il quaderno", true, Some(Box::new(cedro::Options { quaderno: s, ..Default::default() })), Vec::new());
        (self.file, self.kind, self.sopra, self.casa_aperta, self.scheda) = prima;
        let id = match &e {
            Effetto::Converti { id, .. } => Some(*id),
            _ => None,
        };
        if let Some(b) = self.banco.as_mut() {
            b.foto.lavoro = id;
            b.avviso = Some((cedro::i18n::tr_string("Sto salvando la foto…"), std::time::Instant::now()));
        }
        e
    }

    /// Il dito giù sulla foto da ritagliare: prende l'angolo più vicino.
    pub(super) fn foto_giu(&mut self, x: f32, y: f32) -> bool {
        let Some(b) = self.banco.as_mut() else { return false };
        let f = &mut b.foto;
        if !f.ritaglia {
            return false;
        }
        let a = b.area;
        let [x0, y0, x1, y1] = f.ritaglio;
        let angoli = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)];
        let vicino = angoli
            .iter()
            .enumerate()
            .map(|(i, (u, v))| (i, ((a.0 + u * a.2 - x).powi(2) + (a.1 + v * a.3 - y).powi(2)).sqrt()))
            .min_by(|p, q| p.1.total_cmp(&q.1));
        match vicino {
            Some((i, d)) if d < 44.0 => {
                f.presa = Some(i);
                true
            }
            _ => false,
        }
    }

    pub(super) fn foto_muovi(&mut self, x: f32, y: f32) -> bool {
        let Some(b) = self.banco.as_mut() else { return false };
        let Some(i) = b.foto.presa else { return false };
        let a = b.area;
        let u = ((x - a.0) / a.2.max(1.0)).clamp(0.0, 1.0);
        let v = ((y - a.1) / a.3.max(1.0)).clamp(0.0, 1.0);
        let r = &mut b.foto.ritaglio;
        // Il ritaglio non si chiude mai sotto un decimo della foto.
        match i {
            0 => (r[0], r[1]) = (u.min(r[2] - 0.1), v.min(r[3] - 0.1)),
            1 => (r[2], r[1]) = (u.max(r[0] + 0.1), v.min(r[3] - 0.1)),
            2 => (r[0], r[3]) = (u.min(r[2] - 0.1), v.max(r[1] + 0.1)),
            _ => (r[2], r[3]) = (u.max(r[0] + 0.1), v.max(r[1] + 0.1)),
        }
        true
    }

    pub(super) fn foto_su(&mut self) -> bool {
        self.foto_mut().is_some_and(|f| f.presa.take().is_some())
    }

    // ------------------------------------------------------------------ disegno

    fn sotto_caso(&self) -> String {
        match &self.labs.caso {
            Some(c) => format!("{} {} · {}", cedro::i18n::tr("Caso"), c.code, cedro::i18n::tr("si salva nel caso")),
            None => cedro::i18n::tr_string("Senza caso · va in Documenti/Cedro"),
        }
    }

    /// Il mirino: le quattro cose da fotografare, la fotocamera col riquadro, e sotto lo scatto.
    pub(super) fn disegna_foto(&mut self, p: &mut Painter, w: f32, h: f32, k: &Cornice) {
        let sotto = self.sotto_caso();
        self.testata(p, w, k, "Foto per il quaderno", &sotto, false);
        let tipo = self.banco.as_ref().map_or(0, |b| b.scheda.min(3));
        let nomi: Vec<&str> = TIPI.iter().map(|t| t.0).collect();
        self.schede(p, 10.0, TESTA + 2.0, &nomi, tipo);
        let cam = (8.0, TESTA + 41.0, w - 16.0, (h - TESTA - 41.0 - 104.0).max(160.0));
        p.rrect(cam.0, cam.1, cam.2, cam.3, 17.0, Some((0x0A, 0x0D, 0x12)), None);
        p.glow(cam.0 + cam.2 / 2.0, cam.1 + cam.3 * 0.45, cam.2 * 0.7, (0x2A, 0x31, 0x40), 0.9);
        let (permesso, bloccata, errore, mirino, flash, torcia, in_scatto) = match self.banco.as_ref() {
            Some(b) => (b.foto.permesso, b.foto.bloccata, b.foto.errore.clone(), b.foto.mirino.clone(), b.foto.flash, b.foto.torcia, b.foto.in_scatto),
            None => return,
        };
        let pronta = permesso == Some(true) && errore.is_none() && mirino.is_some();
        if let Some(img) = mirino.as_ref().filter(|_| permesso == Some(true)) {
            p.image(img, cam.0, cam.1, cam.2, cam.3, 17.0, Fit::Cover);
        }
        // Il consiglio in alto.
        let consiglio = format!("{} {} {}", cedro::i18n::tr("Tieni"), cedro::i18n::tr(TIPI[tipo as usize].1), cedro::i18n::tr("dentro il riquadro · luce uniforme, senza riflessi"));
        let tw = cam.2 - 20.0;
        let th = super::super::casa::telefono::altezza_a(p, &consiglio, 12.0, Weight::Bold, tw - 34.0, 16.0, 2) + 12.0;
        p.rrect_a(cam.0 + 10.0, cam.1 + 10.0, tw, th, 11.0, (0x12, 0x0D, 0x18), 0.75);
        p.icon(ICO_INFO, cam.0 + 19.0, cam.1 + 10.0 + (th - 15.0) / 2.0, 15.0, ROSA);
        testo_a(p, &cedro::i18n::lit(&consiglio), cam.0 + 40.0, cam.1 + 16.0, tw - 38.0, 12.0, Weight::Bold, BIANCO, 16.0, 2);
        // Il riquadro guida sotto il consiglio, tratteggiato, con due angoli rosa.
        let gy = cam.1 + 10.0 + th + 14.0;
        let g = (cam.0 + 26.0, gy, cam.2 - 52.0, cam.1 + cam.3 - 34.0 - gy);
        p.rrect_line(g.0, g.1, g.2, g.3, 6.0, BIANCO, 2.0, 0.55, Some((7.0, 5.0)));
        for (ax, ay, sx, sy) in [(g.0 - 3.0, g.1 - 3.0, 1.0, 1.0), (g.0 + g.2 + 3.0, g.1 + g.3 + 3.0, -1.0, -1.0)] {
            p.line(ax, ay, ax + 20.0 * sx, ay, ROSA, 3.0);
            p.line(ax, ay, ax, ay + 20.0 * sy, ROSA, 3.0);
        }
        // Senza permesso, o con un errore: il perché e cosa fare, al centro.
        let mezzo = cam.1 + cam.3 * 0.42;
        if permesso != Some(true) || errore.is_some() {
            let (testo, pulsante) = if let Some(e) = &errore {
                (e.clone(), None)
            } else if bloccata {
                (cedro::i18n::tr_string("Il permesso della fotocamera è negato: si apre dalle impostazioni di Android (App › Cedro › Autorizzazioni)."), None)
            } else if permesso == Some(false) {
                (cedro::i18n::tr_string("Cedro usa la fotocamera solo qui, per le foto del quaderno: non manda niente a nessuno."), Some("Consenti la fotocamera"))
            } else {
                (cedro::i18n::tr_string("Apro la fotocamera…"), None)
            };
            let bw = cam.2 - 60.0;
            let ht = super::super::casa::telefono::altezza_a(p, &testo, 13.5, Weight::Semibold, bw, 19.0, 0);
            testo_a(p, &cedro::i18n::lit(&testo), cam.0 + 30.0, mezzo - ht / 2.0, bw, 13.5, Weight::Semibold, BIANCO, 19.0, 0);
            if let Some(et) = pulsante {
                let az = Azione::Banco(BanAz::Foto(FotAz::Permesso));
                let by = mezzo + ht / 2.0 + 14.0;
                let prem = self.premuto == Some(az);
                p.rrect_vgrad(cam.0 + 30.0, by, bw, 46.0, 13.0, mix(colore::FOT.0, BIANCO, if prem { 0.05 } else { 0.18 }), colore::FOT.0);
                p.text(et, cam.0 + 30.0, by, bw, 46.0, 14.5, Weight::Bold, BIANCO, Align::Center);
                self.colpi.push((Forma::R((cam.0 + 30.0, by, bw, 46.0)), az));
            }
        } else if in_scatto {
            p.rrect_a(cam.0, cam.1, cam.2, cam.3, 17.0, BIANCO, 0.12);
        }
        // Sotto: galleria, scatto, torcia.
        let cy = cam.1 + cam.3 + 52.0;
        let cx = w / 2.0;
        let az_g = Azione::Banco(BanAz::Foto(FotAz::Galleria));
        let az_s = Azione::Banco(BanAz::Foto(FotAz::Scatta));
        let az_t = Azione::Banco(BanAz::Foto(FotAz::Torcia));
        for (x, icona, az, acceso) in [(cx - 110.0, ICO_IMG, az_g, false), (cx + 110.0, ICO_LAMPO, az_t, torcia)] {
            let prem = self.premuto == Some(az);
            p.disc_a(x, cy, 22.0, if acceso { (0xFF, 0xD9, 0x78) } else { k.hover }, if acceso { 1.0 } else if prem { 0.2 } else { 0.08 });
            p.circle(x, cy, 22.0, None, Some((k.line, 1.0)));
            let spento = az == az_t && !flash;
            p.icon(icona, x - 11.0, cy - 11.0, 22.0, if acceso { (0x3B, 0x26, 0x00) } else if spento { k.muted } else { k.ink });
            self.colpi.push((Forma::Cerchio { cx: x, cy, r: 30.0 }, az));
        }
        let prem = self.premuto == Some(az_s);
        p.disc_a(cx, cy, 43.0, (0, 0, 0), 0.2);
        p.disc_a(cx, cy, 39.0, BIANCO, 0.35);
        p.circle(cx, cy, 35.0, Some(if !pronta { mix(BIANCO, k.frame, 0.5) } else if prem { (0xE6, 0xE0, 0xEC) } else { BIANCO }), None);
        if in_scatto {
            p.circle(cx, cy, 14.0, Some(ROSA), None);
        }
        self.colpi.push((Forma::Cerchio { cx, cy, r: 44.0 }, az_s));
        let _ = h;
    }

    /// La foto scattata: si gira, si ritaglia, si sceglie cosa scriverci, si salva e si manda al PC.
    pub(super) fn disegna_foto_fatta(&mut self, p: &mut Painter, w: f32, h: f32, k: &Cornice) {
        self.testata(p, w, k, "Foto scattata", "Raddrizza e scegli cosa scrivere sopra", false);
        let caso = self.caso_codice();
        let nota = self.labs.caso.as_ref().map(|c| c.note.clone()).unwrap_or_default();
        let Some(b) = self.banco.as_mut() else { return };
        b.foto.ricevi();
        let tipo = b.scheda.min(3);
        let img = b.foto.immagine();
        let (ritaglia, rit, scritta_on, gps, errore, salva) = (b.foto.ritaglia, b.foto.ritaglio, b.foto.scritta, b.foto.gps, b.foto.letta.as_ref().and_then(|r| r.as_ref().err().cloned()), b.foto.lavoro.is_some());
        // Il pannello in basso, poi la foto in tutto lo spazio che resta.
        let pw = w - 16.0;
        let ph = 12.0 + 36.0 + 8.0 + 32.0 + 4.0 + 32.0 + 8.0 + 42.0 + 10.0 + 50.0 + 12.0;
        let py = h - ph - 8.0;
        let foto = (8.0, TESTA + 2.0, w - 16.0, (py - TESTA - 10.0).max(120.0));
        p.rrect(foto.0, foto.1, foto.2, foto.3, 17.0, Some((0x0A, 0x0D, 0x12)), None);
        let mut area = foto;
        if let Some(img) = &img {
            let s = (foto.2 / img.w.max(1) as f32).min(foto.3 / img.h.max(1) as f32);
            let (iw, ih) = (img.w as f32 * s, img.h as f32 * s);
            area = (foto.0 + (foto.2 - iw) / 2.0, foto.1 + (foto.3 - ih) / 2.0, iw, ih);
            p.image(img, area.0, area.1, area.2, area.3, 0.0, Fit::Contain);
        } else if let Some(e) = &errore {
            testo_a(p, &cedro::i18n::lit(e), foto.0 + 20.0, foto.1 + foto.3 / 2.0 - 10.0, foto.2 - 40.0, 14.0, Weight::Semibold, BIANCO, 20.0, 0);
        } else {
            p.text("Sto leggendo la foto…", foto.0, foto.1, foto.2, foto.3, 14.0, Weight::Semibold, k.muted, Align::Center);
        }
        if let Some(b) = self.banco.as_mut() {
            b.area = area;
        }
        let r = (area.0 + rit[0] * area.2, area.1 + rit[1] * area.3, (rit[2] - rit[0]) * area.2, (rit[3] - rit[1]) * area.3);
        if img.is_some() && ritaglia {
            // Fuori dal ritaglio la foto si scurisce; sugli angoli i pallini da trascinare.
            p.fill_a(area.0, area.1, area.2, r.1 - area.1, (0, 0, 0), 0.45);
            p.fill_a(area.0, r.1 + r.3, area.2, area.1 + area.3 - r.1 - r.3, (0, 0, 0), 0.45);
            p.fill_a(area.0, r.1, r.0 - area.0, r.3, (0, 0, 0), 0.45);
            p.fill_a(r.0 + r.2, r.1, area.0 + area.2 - r.0 - r.2, r.3, (0, 0, 0), 0.45);
            p.rrect(r.0, r.1, r.2, r.3, 0.0, None, Some((ROSA, 2.0)));
            for (x, y) in [(r.0, r.1), (r.0 + r.2, r.1), (r.0, r.1 + r.3), (r.0 + r.2, r.1 + r.3)] {
                p.circle(x, y, 11.0, Some(BIANCO), None);
                p.circle(x, y, 8.0, Some(ROSA), None);
            }
        }
        if img.is_some() && scritta_on {
            let t = scritta(caso.as_deref(), tipo);
            let (bx, by) = if ritaglia { (r.0, r.1 + r.3) } else { (area.0, area.1 + area.3) };
            let tw = p.measure(&t, 10.5, Weight::Bold) + 14.0;
            p.rrect_a(bx + 8.0, by - 28.0, tw, 20.0, 6.0, (0, 0, 0), 0.6);
            p.text(&t, bx + 8.0, by - 28.0, tw, 20.0, 10.5, Weight::Bold, BIANCO, Align::Center);
        }
        // Il pannello chiaro.
        let x = 8.0 + 12.0;
        let cw = pw - 24.0;
        self.pannello_chiaro(p, k, (8.0, py, pw, ph));
        let mut y = py + 12.0;
        // Il caso: tocca per sceglierlo o cambiarlo.
        p.text("Caso", x, y, 50.0, 36.0, 13.0, Weight::Bold, k.p_ink, Align::Left);
        let campo = (x + 50.0, y, cw - 50.0, 36.0);
        let az_c = Azione::Banco(BanAz::Caso);
        p.rrect(campo.0, campo.1, campo.2, campo.3, 9.0, Some(if self.premuto == Some(az_c) { mix(k.p_alt, ROSA, 0.12) } else { k.p_alt }), Some((k.p_line, 1.0)));
        let valore = match &caso {
            Some(c) if !nota.trim().is_empty() => format!("{c} · {}", nota.trim()),
            Some(c) => c.clone(),
            None => cedro::i18n::tr_string("Nessun caso · tocca per sceglierlo"),
        };
        let v = p.ellipsize(&cedro::i18n::lit(&valore), 13.0, Weight::Bold, campo.2 - 20.0);
        p.text(&cedro::i18n::lit(&v), campo.0 + 10.0, campo.1, campo.2 - 20.0, campo.3, 13.0, Weight::Bold, if caso.is_some() { k.p_ink } else { k.p_mut }, Align::Left);
        self.colpi.push((Forma::R(campo), az_c));
        y += 36.0 + 8.0;
        for (testo, on, az) in [("Scrivi caso e data sull'immagine", scritta_on, FotAz::Scritta), ("Togli la posizione GPS", gps, FotAz::Gps)] {
            let az = Azione::Banco(BanAz::Foto(az));
            p.text(testo, x, y, cw - 50.0, 32.0, 13.5, Weight::Semibold, k.p_ink, Align::Left);
            let (sx, sy) = (x + cw - 38.0, y + 5.0);
            p.rrect(sx, sy, 38.0, 22.0, 11.0, Some(if on { colore::FOT.0 } else { k.p_line }), None);
            p.circle(if on { sx + 27.0 } else { sx + 11.0 }, sy + 11.0, 8.0, Some(BIANCO), None);
            self.colpi.push((Forma::R((x, y - 6.0, cw, 44.0)), az));
            y += 32.0 + 4.0;
        }
        y += 4.0;
        let bw = (cw - 6.0) / 2.0;
        for (i, (testo, icona, az, on)) in [("Raddrizza", ICO_RUOTA, FotAz::Raddrizza, false), ("Ritaglia", ICO_RITAGLIA, FotAz::Ritaglia, ritaglia)].into_iter().enumerate() {
            let az = Azione::Banco(BanAz::Foto(az));
            let bx = x + i as f32 * (bw + 6.0);
            let fondo = if on { mix(k.p_sf, ROSA, 0.2) } else if self.premuto == Some(az) { mix(k.p_alt, ROSA, 0.12) } else { k.p_alt };
            p.rrect(bx, y, bw, 42.0, 12.0, Some(fondo), Some(if on { (colore::FOT.0, 2.0) } else { (k.p_line, 1.0) }));
            let t = p.measure(testo, 13.5, Weight::Bold);
            let sx = bx + (bw - t - 23.0) / 2.0;
            p.icon(icona, sx, y + 12.5, 17.0, colore::FOT.0);
            p.text(testo, sx + 23.0, y, t + 4.0, 42.0, 13.5, Weight::Bold, k.p_ink, Align::Left);
            self.colpi.push((Forma::R((bx, y, bw, 42.0)), az));
        }
        y += 42.0 + 10.0;
        let et = if salva { "Sto salvando…" } else { "Salva e manda al PC" };
        self.pulsante_grande(p, x, y, cw, et, ICO_CONDIVIDI, colore::FOT.0);
        let _ = (icona_grad, ICO_CAM);
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn raddrizza_gira_anche_il_ritaglio() {
        let mut f = StatoFoto { ritaglio: [0.1, 0.2, 0.5, 0.6], ..Default::default() };
        for _ in 0..4 {
            f.gira();
        }
        assert_eq!(f.quarti, 0);
        for (a, b) in f.ritaglio.iter().zip([0.1, 0.2, 0.5, 0.6]) {
            assert!((a - b).abs() < 1e-5);
        }
        f.gira();
        // Un quarto di giro in senso orario: la parte di sinistra va in alto.
        assert_eq!(f.quarti, 1);
        assert!((f.ritaglio[0] - 0.4).abs() < 1e-5 && (f.ritaglio[1] - 0.1).abs() < 1e-5);
        assert_eq!(f.ritaglio_vero(), Some([400, 100, 800, 500]));
        assert_eq!(StatoFoto::default().ritaglio_vero(), None);
    }

    #[test]
    fn la_foto_letta_si_ridisegna_senza_toccare_lo_schermo() {
        // Sul Mi 9T, dopo lo scatto, restava «Sto leggendo la foto…»: il thread finiva e svegliava il ciclo,
        // ma niente chiedeva di ridisegnare. Ora banco_poll lo chiede una volta, appena la foto è letta.
        let mut a = crate::ui::App::new(crate::ui::ThemeId::Cedro);
        a.apri_banco_vuoto();
        let jpg = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/scan.jpg");
        a.foto_scelta(jpg);
        let fino = std::time::Instant::now() + std::time::Duration::from_secs(60);
        let mut ridisegni = 0;
        while std::time::Instant::now() < fino {
            ridisegni += a.banco_poll().iter().filter(|e| matches!(e, Effetto::Ridisegna)).count();
            if ridisegni > 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(ridisegni, 1, "la foto letta non chiede di ridisegnare");
        let b = a.banco.as_mut().unwrap();
        assert!(matches!(b.foto.letta, Some(Ok(_))), "la foto non si è letta");
        // Una volta sola: dopo non si ridisegna a vuoto.
        assert!(!a.banco_poll().iter().any(|e| matches!(e, Effetto::Ridisegna)));
        // Un file che non è una foto dà l'errore, non la scritta per sempre.
        let rotto = std::env::temp_dir().join(format!("cedro-foto-rotta-{}.jpg", std::process::id()));
        std::fs::write(&rotto, [0xFF, 0xD8, 0xFF, 0xE0, 0, 0, 0, 0]).unwrap();
        a.foto_scelta(rotto.clone());
        let fino = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while std::time::Instant::now() < fino && !a.banco_poll().iter().any(|e| matches!(e, Effetto::Ridisegna)) {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(matches!(a.banco.as_ref().unwrap().foto.letta, Some(Err(_))), "il JPEG rotto non dà l'errore");
        let _ = std::fs::remove_file(rotto);
    }

    #[test]
    fn il_file_letto_nel_banco_si_ridisegna_senza_toccare_lo_schermo() {
        // Un file che si legge più a lungo dell'animazione d'apertura restava su «Sto leggendo il file…».
        let mut a = crate::ui::App::new(crate::ui::ThemeId::Cedro);
        let dir = std::env::temp_dir().join(format!("cedro-banco-poll-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let fcs = dir.join("tubo.fcs");
        let eventi = 2000;
        let mut d = Vec::new();
        for i in 0..eventi {
            d.extend_from_slice(&(i as f32).to_le_bytes());
            d.extend_from_slice(&((i * 7 % 1000) as f32).to_le_bytes());
        }
        let mut k: Vec<(String, String)> = [("$BYTEORD", "1,2,3,4"), ("$DATATYPE", "F"), ("$MODE", "L"), ("$NEXTDATA", "0"), ("$PAR", "2")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        k.push(("$TOT".into(), eventi.to_string()));
        for (i, n) in ["FSC-A", "SSC-A"].iter().enumerate() {
            k.push((format!("$P{}N", i + 1), n.to_string()));
            k.push((format!("$P{}B", i + 1), "32".into()));
            k.push((format!("$P{}R", i + 1), "262144".into()));
            k.push((format!("$P{}E", i + 1), "0,0".into()));
        }
        std::fs::write(&fcs, cedro::citometria::fcs::scrivi(&k, &d)).unwrap();
        assert!(a.apri_banco(fcs.clone(), "tubo.fcs".into()));
        let fino = std::time::Instant::now() + std::time::Duration::from_secs(60);
        let mut ridisegni = 0;
        while std::time::Instant::now() < fino && ridisegni == 0 {
            ridisegni += a.banco_poll().iter().filter(|e| matches!(e, Effetto::Ridisegna)).count();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(ridisegni, 1, "il file letto non chiede di ridisegnare");
        assert!(a.banco.as_ref().and_then(|b| b.aperto.as_ref()).is_some_and(|x| matches!(x.dato, Some(Ok(_)))));
        assert!(!a.banco_poll().iter().any(|e| matches!(e, Effetto::Ridisegna)), "ridisegni a vuoto");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn scritta_col_caso_e_senza() {
        assert!(scritta(Some("IST-04471"), 0).starts_with("IST-04471 · "));
        assert!(scritta(None, 1).ends_with(" · piastra"));
    }
}
