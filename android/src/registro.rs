//! Il registro di Cedro sul telefono. Quello che va nel logcat va anche in `log.txt` (la stessa cartella del
//! computer, sotto `HOME`), con data e ora: gli avvisi, gli errori e l'inizio e la fine dei lavori. È quello che
//! parte con «Segnala un problema» quando «Registro di Cedro» è acceso.
//!
//! Le righe con i nomi dei file restano solo nel logcat: nel registro vanno le righe dei lavori («lavoro avvio
//! id=3 azione=pdf»), che non ne hanno, e gli avvisi e gli errori.

use log::{Level, Log, Metadata, Record};

struct Registro {
    logcat: android_logger::AndroidLogger,
    /// Davanti a ogni riga: «» per l'app, «motore: » per il processo di un lavoro.
    prefisso: &'static str,
}

/// Va anche nel file: avvisi ed errori, e le righe dei lavori. Un panic no: lo scrive già il gancio di
/// `cedro::segnala`, col thread e le righe di Cedro della pila.
pub fn nel_file(livello: Level, testo: &str) -> bool {
    (livello <= Level::Warn && !testo.starts_with("panicked at")) || testo.starts_with("lavoro ")
}

impl Log for Registro {
    fn enabled(&self, m: &Metadata) -> bool {
        self.logcat.enabled(m)
    }

    fn log(&self, r: &Record) {
        self.logcat.log(r);
        if !self.enabled(r.metadata()) {
            return;
        }
        let testo = r.args().to_string();
        if nel_file(r.level(), &testo) {
            let livello = match r.level() {
                Level::Error => "errore: ",
                Level::Warn => "avviso: ",
                _ => "",
            };
            cedro::append_log(&format!("{}{livello}{testo}", self.prefisso));
        }
    }

    fn flush(&self) {}
}

/// Mette il registro al posto del solo logcat (una volta per processo).
pub fn avvia(tag: &str, prefisso: &'static str) {
    let config = android_logger::Config::default().with_max_level(log::LevelFilter::Info).with_tag(tag);
    if log::set_boxed_logger(Box::new(Registro { logcat: android_logger::AndroidLogger::new(config), prefisso })).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
}
