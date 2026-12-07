//! Cedro 4 Labs, «Trascrivi e riassumi», scheda «Detta dal vivo»: lo stato della scheda e quello che fanno
//! i suoi comandi. Il lavoro vero (microfono, motori, frasi) è in `crate::dettato`.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::model::{App, Event, Lab, Notice};
use crate::dettato::{self, Documento, Evento, MiaParola, Ordine, Scelte, Sessione};

/// A che punto è il dettato.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Fase {
    /// Niente registrato.
    #[default]
    Pronto,
    Registra,
    Pausa,
    /// «Fine»: si aspettano le ultime frasi e la ripassata.
    Finisce,
    /// Tutto scritto: si può salvare (o continuare).
    Finito,
    Salvato,
}

#[derive(Default)]
pub struct Dettato {
    /// La scheda «Detta dal vivo» è quella aperta (altrimenti «Da un file audio»).
    pub vivo: bool,
    pub aperta_una_volta: bool,
    pub scelte: Scelte,
    pub mie: Vec<MiaParola>,
    pub doc: Documento,
    pub fase: Fase,
    pub sessione: Option<Sessione>,
    /// La frase che si sta dicendo, in grigio.
    pub parziale: Option<String>,
    /// Il motore è pronto: con la scheda video o no.
    pub gpu: Option<bool>,
    pub ripassa_dopo: bool,
    pub ripassata_pronta: bool,
    /// L'ultima riga di stato del motore (scaricamento, accensione).
    pub stato: String,
    pub errore: Option<String>,
    /// Un avviso breve in mezzo al foglio («Comando a voce: …»).
    pub avviso: Option<(String, Instant)>,
    /// La ripassata a Fine: fatte, totale.
    pub ripassata: (usize, usize),
    pub secondi: f64,
    pub wav: Option<PathBuf>,
    pub salvati: Vec<PathBuf>,
    /// «Finisci e salva»: si salva appena la ripassata è finita.
    pub salva_dopo: bool,
    /// Dopo il salvataggio si fa anche questo: 1 manda a Firma, 2 riassumi, 3 togli i nomi.
    pub poi: u8,
    /// La parola cliccata: (frase, indice della parola, la parola com'era).
    pub parola: Option<(u32, usize, String)>,
    pub correzione: String,
    pub ricorda: bool,
    pub microfoni: Vec<String>,
    /// Aperta da «Firma e manda referti»: il Word torna lì.
    pub da_referti: bool,
    /// Un dettato rimasto a metà (Cedro chiuso prima di salvare): si può riprendere.
    pub interrotto: Option<(PathBuf, f64, usize)>,
    /// La cartella del dettato in corso (per la ripresa e l'autosalvataggio).
    pub dir: Option<PathBuf>,
    pub prova: Option<dettato::Ascolto>,
    /// Le frasi appena cambiate dalla ripassata: si illuminano per qualche secondo.
    pub accese: Vec<(u32, Instant)>,
    pub prossimo: u32,
}

/// Quanto restano accese le parole cambiate dalla ripassata.
pub const ACCESE: Duration = Duration::from_millis(2600);

impl Dettato {
    pub fn attivo(&self) -> bool {
        matches!(self.fase, Fase::Registra | Fase::Pausa | Fase::Finisce)
    }

    /// Il nome dei file: il codice del caso, oppure «Dettato» e la data.
    pub fn base(caso: Option<&str>) -> String {
        match caso.filter(|c| !c.is_empty()) {
            Some(c) => format!("{c}_dettato"),
            None => {
                let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
                let (y, m, d) = crate::firma::asn1::civil_from_days(secs.div_euclid(86_400));
                format!("{} {y:04}-{m:02}-{d:02}", crate::i18n::tr_string("Dettato"))
            }
        }
    }

    pub fn estensioni(&self) -> Vec<&'static str> {
        let mut v = Vec::new();
        if self.scelte.word {
            v.push("docx");
        }
        if self.scelte.testo {
            v.push("txt");
        }
        if self.scelte.audio {
            v.push(["flac", "wav", "mp3"][self.scelte.formato_audio.min(2)]);
        }
        v
    }
}

impl App {
    /// La scheda «Detta dal vivo» si apre: le scelte, le parole, i microfoni, un dettato da riprendere.
    pub fn dett_apri(&mut self) {
        self.lab = Lab::Trascrivi;
        self.dett.vivo = true;
        if !self.dett.aperta_una_volta {
            self.dett.aperta_una_volta = true;
            self.dett.scelte = Scelte::carica();
            self.dett.mie = dettato::mie_parole();
            self.dett.doc = Documento::nuovo(self.dett.scelte.modello);
            self.dett.microfoni = dettato::microfoni();
            if self.dett.fase == Fase::Pronto {
                self.dett.interrotto = dettato::interrotto().map(|i| (i.dir, i.secondi, i.doc.frasi.len()));
            }
        }
    }

    /// Le scelte cambiate: si ricordano e il dettato in corso le usa subito.
    pub fn dett_scelte(&mut self) {
        self.dett.scelte.salva();
        let g = self.dett.scelte.glossario(&self.dett.mie);
        if let Some(s) = &self.dett.sessione {
            s.manda(Ordine::Scelte(self.dett.scelte.clone(), g));
        }
    }

    pub fn dett_registra(&mut self) {
        self.dett.prova = None;
        self.dett.errore = None;
        if self.dett.sessione.is_none() {
            let riprendi = if self.dett.fase == Fase::Pronto { None } else { self.dett.dir.clone() };
            let (tx, wake) = (self.tx.clone(), self.wake.clone());
            let eventi = Box::new(move |e: Evento| {
                let _ = tx.send(Event::Dettato(e));
                wake();
            });
            let primo = self.dett.prossimo.max(self.dett.doc.frasi.iter().map(|f| f.id + 1).max().unwrap_or(1));
            match Sessione::avvia(self.dett.scelte.clone(), self.dett.scelte.glossario(&self.dett.mie), riprendi, primo, eventi) {
                Ok(s) => {
                    self.dett.dir = Some(s.dir.clone());
                    self.dett.sessione = Some(s);
                }
                Err(e) => {
                    self.dett.errore = Some(e);
                    return;
                }
            }
            if self.dett.fase == Fase::Pronto {
                self.dett.doc = Documento::nuovo(self.dett.scelte.modello);
                self.dett.salvati.clear();
            }
            self.dett.interrotto = None;
        }
        if let Some(d) = &self.dett.dir {
            let _ = std::fs::remove_file(d.join("salvato"));
        }
        if let Some(s) = &self.dett.sessione {
            s.manda(Ordine::Registra);
        }
        self.dett.salvati.clear();
        self.dett.fase = Fase::Registra;
        self.dett.parola = None;
    }

    pub fn dett_pausa(&mut self) {
        if self.dett.fase == Fase::Registra {
            if let Some(s) = &self.dett.sessione {
                s.manda(Ordine::Pausa);
            }
            self.dett.fase = Fase::Pausa;
            self.dett_avviso("In pausa: puoi correggere a mano, poi «Riprendi»");
        }
    }

    pub fn dett_fine(&mut self) {
        if matches!(self.dett.fase, Fase::Registra | Fase::Pausa) {
            if let Some(s) = &self.dett.sessione {
                s.manda(Ordine::Fine);
            }
            self.dett.fase = Fase::Finisce;
            self.dett.parziale = None;
            self.dett_avviso("Finisco le ultime frasi…");
        }
    }

    /// F9: pausa se registra, registra se no.
    pub fn dett_f9(&mut self) {
        match self.dett.fase {
            Fase::Registra => self.dett_pausa(),
            Fase::Finisce => {}
            _ => self.dett_registra(),
        }
    }

    /// Il pulsante grande del pannello.
    pub fn dett_vai(&mut self) {
        match self.dett.fase {
            Fase::Registra | Fase::Pausa => {
                self.dett.salva_dopo = true;
                self.dett_fine();
            }
            Fase::Finito | Fase::Salvato => self.dett_salva(),
            _ => {}
        }
    }

    pub fn dett_avviso(&mut self, t: &str) {
        self.dett.avviso = Some((crate::i18n::tr_string(t), Instant::now()));
    }

    /// Un dettato rimasto a metà: si riapre il testo e si continua il suo audio.
    pub fn dett_riprendi(&mut self) {
        let Some(i) = dettato::interrotto() else {
            self.dett.interrotto = None;
            return;
        };
        self.dett.doc = i.doc;
        self.dett.secondi = i.secondi;
        self.dett.dir = Some(i.dir.clone());
        self.dett.wav = Some(i.dir.join("audio.wav"));
        self.dett.prossimo = self.dett.doc.frasi.iter().map(|f| f.id + 1).max().unwrap_or(1);
        // Le frasi rimaste senza ripassata restano come sono.
        let ids: Vec<u32> = self.dett.doc.frasi.iter().map(|f| f.id).collect();
        for id in ids {
            self.dett.doc.conferma(id);
        }
        self.dett.fase = Fase::Finito;
        self.dett.interrotto = None;
        self.dett_avviso("Ripreso il dettato: puoi salvarlo o continuare");
    }

    pub fn dett_butta_interrotto(&mut self) {
        if let Some((d, _, _)) = self.dett.interrotto.take() {
            dettato::chiudi_cartella(&d);
        }
    }

    /// «Nuovo dettato»: si chiude quello di prima (già salvato).
    pub fn dett_nuovo(&mut self) {
        self.dett.sessione = None;
        if let Some(d) = self.dett.dir.take() {
            if self.dett.fase == Fase::Salvato || self.dett.doc.vuoto() {
                dettato::chiudi_cartella(&d);
            }
        }
        self.dett.doc = Documento::nuovo(self.dett.scelte.modello);
        self.dett.fase = Fase::Pronto;
        self.dett.salvati.clear();
        self.dett.secondi = 0.0;
        self.dett.wav = None;
        self.dett.gpu = None;
        self.dett.errore = None;
        self.dett.parziale = None;
        self.dett.parola = None;
    }

    pub fn dett_dir_uscita(&self) -> PathBuf {
        self.dest.clone().unwrap_or_else(dettato::cartella_predefinita)
    }

    pub fn dett_salva(&mut self) {
        if self.dett.doc.vuoto() {
            self.dett_avviso("Il dettato è vuoto: non c'è niente da salvare");
            return;
        }
        let dir = self.dett_dir_uscita();
        let caso = self.caso.as_ref().map(|c| c.code.clone());
        let base = Dettato::base(caso.as_deref());
        let aggiungi = self.values.exists != crate::engine::Exists::Replace;
        match dettato::salva(&self.dett.doc, self.dett.wav.as_deref(), self.dett.secondi, &self.dett.scelte, &dir, &base, aggiungi, caso.as_deref()) {
            Ok(scritti) => {
                self.dett.salvati = scritti;
                self.dett.fase = Fase::Salvato;
                self.dett.errore = None;
                if let Some(d) = &self.dett.dir {
                    dettato::salva_bozza(d, &self.dett.doc, self.dett.secondi);
                    let _ = std::fs::write(d.join("salvato"), b"");
                }
                // Le frasi con i tempi: «Rivedi» e il Riassunto AI le leggono come una trascrizione.
                let audio = self.dett_audio_per_rivedi();
                if let Some(a) = &audio {
                    let segs: Vec<crate::trascrizione::Segment> = self
                        .dett
                        .doc
                        .frasi
                        .iter()
                        .map(|f| crate::trascrizione::Segment { t0: (f.t0 * 100.0) as i64, t1: (f.t1 * 100.0) as i64, text: f.testo.clone(), speaker: None })
                        .collect();
                    let _ = crate::revisione::save(a, self.dett.secondi, self.dett.scelte.lingua_codice(), &segs, &[]);
                }
                let nomi: Vec<String> = self.dett.salvati.iter().filter_map(|p| p.file_name().and_then(|n| n.to_str()).map(str::to_string)).collect();
                self.dett_avviso(&format!("Salvato: {}", nomi.join(", ")));
                let poi = std::mem::take(&mut self.dett.poi);
                if self.dett.da_referti && poi == 0 {
                    self.dett_manda(1);
                } else if poi != 0 {
                    self.dett_manda(poi);
                }
            }
            Err(e) => self.dett.errore = Some(e),
        }
    }

    fn dett_audio_per_rivedi(&self) -> Option<PathBuf> {
        self.dett
            .salvati
            .iter()
            .find(|p| p.extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e, "flac" | "wav" | "mp3")))
            .cloned()
            .or_else(|| self.dett.wav.clone().filter(|w| w.exists()))
    }

    /// Le «Altre azioni»: 1 manda a «Firma e manda referti», 2 riassumi, 3 togli i nomi. Prima si salva.
    pub fn dett_manda(&mut self, cosa: u8) {
        if self.dett.fase != Fase::Salvato {
            self.dett.poi = cosa;
            match self.dett.fase {
                Fase::Registra | Fase::Pausa => {
                    self.dett.salva_dopo = true;
                    self.dett_fine();
                }
                Fase::Finito => self.dett_salva(),
                Fase::Pronto => {
                    self.dett.poi = 0;
                    self.dett_avviso("Detta qualcosa, poi salva");
                }
                _ => {}
            }
            return;
        }
        let word = self.dett.salvati.iter().find(|p| p.extension().is_some_and(|e| e == "docx" || e == "txt")).cloned();
        match cosa {
            1 => {
                let Some(w) = word else { return self.dett_avviso("Spunta «Word» in «Trasforma in» per mandarlo alla firma") };
                self.dett.da_referti = false;
                self.set_lab(Lab::Referti, true);
                let wake = self.wake.clone();
                self.firma.sign.start(vec![w], wake);
            }
            2 => {
                let Some(a) = self.dett_audio_per_rivedi() else { return };
                self.dett.vivo = false;
                self.set_lab(Lab::Trascrivi, true);
                self.add_files(vec![a.clone()], true);
                if let Some(i) = self.files.iter().position(|f| f.path == a) {
                    self.review_open(i);
                    if self.review.is_some() {
                        self.summary_start();
                    }
                }
            }
            3 => {
                let Some(w) = word else { return self.dett_avviso("Spunta «Word» in «Trasforma in» per togliere i nomi") };
                self.set_lab(Lab::Anonimizza, true);
                self.add_files(vec![w], true);
            }
            _ => {}
        }
    }

    /// Clic su una parola del foglio (non mentre si registra).
    pub fn dett_parola(&mut self, id: u32, k: usize) {
        if self.dett.fase == Fase::Registra {
            return;
        }
        let Some(f) = self.dett.doc.frasi.iter().find(|f| f.id == id) else { return };
        let Some(w) = dettato::parole(&f.testo).get(k).map(|w| w.to_string()) else { return };
        self.dett.correzione = w.clone();
        self.dett.parola = Some((id, k, w));
        self.dett.ricorda = true;
    }

    pub fn dett_correggi(&mut self) {
        let Some((id, k, vecchia)) = self.dett.parola.take() else { return };
        let nuova = self.dett.correzione.trim().to_string();
        if nuova.is_empty() || nuova == vecchia {
            return;
        }
        self.dett.doc.correggi(id, k, &nuova);
        if self.dett.ricorda {
            match dettato::ricorda(&vecchia, &nuova) {
                Ok(m) => {
                    self.dett.mie = m;
                    self.dett_avviso(&format!("Aggiunta a «Le mie parole»: {vecchia} → {nuova}"));
                    self.dett_scelte();
                }
                Err(e) => self.notice = Some(Notice { text: e, error: true }),
            }
        }
        self.dett_bozza();
    }

    /// Clic su una sezione del foglio: si scrive lì (se «Scrive dove c'è il cursore»).
    pub fn dett_sezione(&mut self, i: usize) {
        if self.dett.scelte.cursore && self.dett.fase != Fase::Registra {
            self.dett.doc.cursore = i.min(self.dett.doc.sezioni().len() - 1);
            self.dett.doc.a_capo = false;
        }
    }

    pub fn dett_modello(&mut self, i: usize) {
        if !self.dett.doc.vuoto() && i != self.dett.doc.modello {
            // Le sezioni del modello nuovo non sono quelle del testo già dettato.
            self.dett_avviso("Il modello si cambia prima di cominciare a dettare");
            return;
        }
        self.dett.scelte.modello = i;
        self.dett.doc = Documento::nuovo(i);
        self.dett_scelte();
    }

    fn dett_bozza(&self) {
        if let Some(d) = &self.dett.dir {
            dettato::salva_bozza(d, &self.dett.doc, self.dett.secondi);
        }
    }

    /// Quello che arriva dal dettato.
    pub(super) fn dett_evento(&mut self, e: Evento) {
        let d = &mut self.dett;
        match e {
            Evento::Stato(s) => d.stato = s,
            Evento::Pronto { gpu, ripassa_dopo } => {
                d.gpu = Some(gpu);
                d.ripassa_dopo = ripassa_dopo;
                d.stato.clear();
            }
            Evento::RipassataPronta => {
                d.ripassata_pronta = true;
                d.stato.clear();
            }
            Evento::Parziale(t) => d.parziale = t,
            Evento::Frase { id, testo, t0, t1 } => {
                d.prossimo = d.prossimo.max(id + 1);
                let scritta = d.doc.aggiungi(id, &testo, t0, t1, &d.scelte, &d.mie);
                d.parziale = None;
                if !scritta {
                    let t = format!("Comando a voce: «{}»", testo.trim().trim_end_matches(['.', '!']));
                    self.dett_avviso(&t);
                } else if self.dett.scelte.ripassata >= 2 {
                    self.dett.doc.conferma(id);
                }
                if let Some(s) = &self.dett.sessione {
                    self.dett.secondi = s.misure.secondi();
                }
                self.dett_bozza();
            }
            Evento::Definitiva { id, testo } => {
                if testo.trim().is_empty() {
                    d.doc.conferma(id);
                } else {
                    d.doc.ripassa(id, &testo, &d.scelte, &d.mie);
                    if d.doc.frasi.iter().any(|f| f.id == id && !f.gialle.is_empty()) {
                        d.accese.push((id, Instant::now()));
                    }
                }
                self.dett_bozza();
            }
            Evento::Vuota { .. } => {}
            Evento::PausaAuto => {
                d.fase = Fase::Pausa;
                self.dett_avviso("In pausa da sola: due minuti senza parlare");
            }
            Evento::Registra(on) => {
                if on {
                    d.fase = Fase::Registra;
                } else if d.fase == Fase::Registra {
                    d.fase = Fase::Pausa;
                }
            }
            Evento::Ripassata { fatte, totale } => d.ripassata = (fatte, totale),
            Evento::Finito { wav, secondi } => {
                d.wav = Some(wav);
                d.secondi = secondi;
                d.parziale = None;
                d.ripassata = (0, 0);
                // Le frasi senza ripassata (ripassata spenta o non partita) diventano definitive.
                let ids: Vec<u32> = d.doc.frasi.iter().map(|f| f.id).collect();
                for id in ids {
                    d.doc.conferma(id);
                }
                // I motori sono spenti: la memoria della scheda video torna libera.
                d.gpu = None;
                d.ripassata_pronta = false;
                if d.fase == Fase::Finisce {
                    d.fase = Fase::Finito;
                    if std::mem::take(&mut d.salva_dopo) {
                        self.dett_salva();
                    } else {
                        self.dett_avviso("Ripassata finita: il dettato è pronto da salvare");
                    }
                }
                self.dett_bozza();
            }
            Evento::Errore(e) => {
                d.errore = Some(e);
                d.sessione = None;
                d.gpu = None;
                d.parziale = None;
                d.salva_dopo = false;
                if let Some(dir) = &d.dir {
                    d.wav = Some(dir.join("audio.wav"));
                }
                d.fase = if d.doc.vuoto() { Fase::Pronto } else { Fase::Finito };
            }
        }
    }

    /// Ogni fotogramma: il tempo registrato, la prova del microfono, gli avvisi che scadono.
    pub fn dett_tick(&mut self) -> bool {
        let d = &mut self.dett;
        if let Some(s) = &d.sessione {
            d.secondi = s.misure.secondi();
        }
        if d.prova.as_ref().is_some_and(|p| p.finita()) {
            d.prova = None;
        }
        if d.avviso.as_ref().is_some_and(|(_, t)| t.elapsed() > Duration::from_millis(2600)) {
            d.avviso = None;
        }
        d.accese.retain(|(_, t)| t.elapsed() < ACCESE);
        d.fase == Fase::Registra || d.prova.is_some() || d.avviso.is_some() || !d.accese.is_empty() || d.fase == Fase::Finisce || (d.sessione.is_some() && d.gpu.is_none())
    }
}
