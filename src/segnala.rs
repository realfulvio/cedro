//! «Segnala un problema»: la segnalazione che parte da Cedro e arriva a chi lo fa.
//!
//! La finestrella (in `ui`) raccoglie oggetto, testo e quello che l'utente lascia acceso: la foto della
//! finestra di Cedro, le ultime righe del registro, i dati del PC. Qui la segnalazione diventa un JSON che
//! va al servizio di `SERVIZIO` (un Worker Cloudflare, vedi `servizi/segnala`). Senza rete resta in una
//! coda su disco e riparte da sola: all'avvio e ogni 10 minuti finché Cedro è aperto.
//!
//! Qui sta anche la cattura delle chiusure improvvise: un panic finisce nel registro con il punto esatto e
//! lascia `crash.txt`; al prossimo avvio Cedro propone la segnalazione già pronta.
//!
//! Dentro Cedro non c'è nessuna chiave: il servizio accetta segnalazioni da chiunque, con i suoi limiti.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

/// Dove vanno le segnalazioni.
pub const SERVIZIO: &str = "https://segnala.cedrolabs.app/api/segnala";
/// Le righe del registro che partono con la segnalazione.
pub const RIGHE_REGISTRO: usize = 400;
/// La foto della finestra: oltre questo lato si rimpicciolisce (resta leggibile, pesa meno).
pub const LATO_FOTO: u32 = 1600;
/// Ogni quanto si riprova la coda mentre Cedro è aperto.
const RIPROVA: Duration = Duration::from_secs(600);
/// Una segnalazione che il servizio continua a non accettare per un suo errore esce dalla coda dopo due settimane.
const SCADENZA_CODA: u64 = 14 * 24 * 3600;

/// Che cosa si segnala: decide il colore nella pagina di chi legge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tipo {
    #[default]
    Problema,
    Idea,
    Domanda,
    /// Preparata da Cedro dopo una chiusura improvvisa.
    Crash,
}

impl Tipo {
    pub fn code(self) -> &'static str {
        match self {
            Tipo::Problema => "problema",
            Tipo::Idea => "idea",
            Tipo::Domanda => "domanda",
            Tipo::Crash => "crash",
        }
    }
    pub fn from_code(s: &str) -> Tipo {
        match s {
            "idea" => Tipo::Idea,
            "domanda" => Tipo::Domanda,
            "crash" => Tipo::Crash,
            _ => Tipo::Problema,
        }
    }
}

/// Una segnalazione com'è al momento di «Manda»: contiene solo quello che l'utente ha lasciato acceso.
#[derive(Clone, Debug, Default)]
pub struct Segnalazione {
    /// Il codice che l'utente vede e può citare (R-7K4P).
    pub codice: String,
    pub tipo: Tipo,
    pub oggetto: String,
    pub testo: String,
    pub email: String,
    /// La foto della finestra, già in JPEG (con le zone coperte già nere).
    pub foto: Option<Vec<u8>>,
    pub registro: Option<String>,
    pub pc: Option<String>,
    /// Tema e lingua dell'interfaccia: dicono a chi legge che schermata guardava.
    pub tema: String,
    pub lingua: String,
    /// Secondi Unix.
    pub creata: u64,
}

/// Come è andata «Manda».
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Esito {
    /// Arrivata: il codice da citare.
    Mandata(String),
    /// Niente rete (o servizio che non risponde): è nella coda e partirà da sola.
    InCoda(String),
    /// Il servizio l'ha rifiutata e non serve riprovare (troppo grande, troppe in un'ora…): il motivo.
    Rifiutata(String),
}

impl Segnalazione {
    /// Una segnalazione nuova con codice e ora di adesso.
    pub fn nuova(tipo: Tipo) -> Segnalazione {
        let s = crate::read_settings();
        Segnalazione { codice: nuovo_codice(), tipo, tema: s.ui_theme.clone(), lingua: crate::i18n::lang().code().to_string(), creata: adesso(), ..Default::default() }
    }

    /// Quanto pesa quello che parte, per la riga «3 cose · 412 KB».
    pub fn peso(&self) -> usize {
        self.oggetto.len() + self.testo.len() + self.email.len() + self.foto.as_ref().map_or(0, |f| f.len()) + self.registro.as_ref().map_or(0, |r| r.len()) + self.pc.as_ref().map_or(0, |p| p.len())
    }

    /// Il corpo della richiesta: JSON con la foto in base64.
    pub fn json(&self) -> String {
        use base64::Engine;
        let foto = self.foto.as_ref().map(|f| base64::engine::general_purpose::STANDARD.encode(f));
        serde_json::json!({
            "v": 1,
            "codice": self.codice,
            "tipo": self.tipo.code(),
            "oggetto": self.oggetto,
            "testo": self.testo,
            "email": self.email,
            "versione": versione_app(),
            "sistema": sistema_app(),
            "tema": self.tema,
            "lingua": self.lingua,
            "pc": self.pc,
            "registro": self.registro,
            "foto": foto,
            "creata": self.creata,
            "installazione": installazione(),
        })
        .to_string()
    }

    /// Rilegge una segnalazione della coda (lo stesso JSON di `json`).
    fn da_json(testo: &str) -> Option<Segnalazione> {
        use base64::Engine;
        let v: serde_json::Value = serde_json::from_str(testo).ok()?;
        let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        let o = |k: &str| v.get(k).and_then(|x| x.as_str()).map(str::to_string);
        Some(Segnalazione {
            codice: s("codice"),
            tipo: Tipo::from_code(&s("tipo")),
            oggetto: s("oggetto"),
            testo: s("testo"),
            email: s("email"),
            foto: o("foto").and_then(|b| base64::engine::general_purpose::STANDARD.decode(b).ok()),
            registro: o("registro"),
            pc: o("pc"),
            tema: s("tema"),
            lingua: s("lingua"),
            creata: v.get("creata").and_then(|x| x.as_u64()).unwrap_or(0),
        })
        .filter(|r| !r.codice.is_empty())
    }
}

static APP: OnceLock<(String, String)> = OnceLock::new();

/// Cedro per Android: la versione dell'APK e il sistema del telefono, al posto di quelli del motore
/// (che lì non sa né l'una né l'altro). Da chiamare una volta, prima della prima segnalazione.
pub fn imposta_app(versione: &str, sistema: &str) {
    let _ = APP.set((versione.to_string(), sistema.to_string()));
}

fn versione_app() -> String {
    APP.get().map(|a| a.0.clone()).unwrap_or_else(|| crate::update::CURRENT.to_string())
}

fn sistema_app() -> String {
    APP.get().map(|a| a.1.clone()).unwrap_or_else(|| crate::sysinfo::info().os.clone())
}

/// Manda subito; se la rete non c'è, mette in coda. Si chiama da un thread: può aspettare fino a 30 secondi.
pub fn manda_o_accoda(s: &Segnalazione) -> Esito {
    match manda(s) {
        Ok(()) => {
            crate::append_log(&format!("segnalazione {} mandata", s.codice));
            // La rete c'è: partono anche quelle rimaste in coda.
            if in_coda() > 0 {
                let _ = std::thread::Builder::new().name("cedro-segnala-coda".into()).spawn(svuota_coda);
            }
            Esito::Mandata(s.codice.clone())
        }
        Err(Errore::Rete(e) | Errore::Servizio(e)) => {
            crate::append_log(&format!("segnalazione {} in coda: {e}", s.codice));
            match accoda(s) {
                Ok(()) => Esito::InCoda(s.codice.clone()),
                Err(e) => Esito::Rifiutata(format!("non salvata nella coda: {e}")),
            }
        }
        Err(Errore::Rifiutata(e)) => {
            crate::append_log(&format!("segnalazione {} rifiutata: {e}", s.codice));
            Esito::Rifiutata(e)
        }
    }
}

enum Errore {
    /// Da riprovare più tardi: niente rete, o troppe segnalazioni in poco tempo (vale per tutte quelle in coda).
    Rete(String),
    /// Il servizio ha risposto con un suo errore (5xx): si riprova più tardi, ma solo questa; le altre partono.
    Servizio(String),
    /// Riprovare non serve.
    Rifiutata(String),
}

fn manda(s: &Segnalazione) -> Result<(), Errore> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout(Duration::from_secs(30))
        .user_agent(&format!("cedro/{}", crate::update::CURRENT))
        .build();
    let url = std::env::var("CEDRO_SEGNALA_URL").unwrap_or_else(|_| SERVIZIO.to_string());
    match agent.post(&url).set("Content-Type", "application/json").set("X-Cedro", crate::update::CURRENT).send_string(&s.json()) {
        Ok(_) => Ok(()),
        // Troppe in poco tempo o servizio in difficoltà: riprova più tardi dalla coda.
        Err(ureq::Error::Status(429, r)) => Err(Errore::Rete(format!("429 {}", r.into_string().unwrap_or_default().trim()))),
        Err(ureq::Error::Status(code, r)) if code >= 500 => Err(Errore::Servizio(format!("{code} {}", r.into_string().unwrap_or_default().trim()))),
        Err(ureq::Error::Status(code, r)) => {
            let body = r.into_string().unwrap_or_default();
            let msg = serde_json::from_str::<serde_json::Value>(&body).ok().and_then(|v| v.get("errore").and_then(|e| e.as_str()).map(str::to_string)).unwrap_or_else(|| format!("errore {code}"));
            Err(Errore::Rifiutata(msg))
        }
        Err(e) => Err(Errore::Rete(e.to_string())),
    }
}

// ---------------------------------------------------------------------------------------------
// La coda

fn coda_dir() -> PathBuf {
    crate::config_dir().join("segnalazioni")
}

fn accoda(s: &Segnalazione) -> Result<(), String> {
    let dir = coda_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let tmp = dir.join(format!("{}.tmp", s.codice));
    fs::write(&tmp, s.json()).map_err(|e| e.to_string())?;
    fs::rename(&tmp, dir.join(format!("{}.json", s.codice))).map_err(|e| e.to_string())?;
    IN_CODA.store(conta_coda(), Ordering::Relaxed);
    avvia_coda();
    Ok(())
}

fn conta_coda() -> usize {
    fs::read_dir(coda_dir()).map(|d| d.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "json")).count()).unwrap_or(0)
}

static IN_CODA: AtomicUsize = AtomicUsize::new(usize::MAX);

/// Quante segnalazioni aspettano la rete (per la riga in alto e il numerino sul pulsante).
pub fn in_coda() -> usize {
    match IN_CODA.load(Ordering::Relaxed) {
        usize::MAX => {
            let n = conta_coda();
            IN_CODA.store(n, Ordering::Relaxed);
            n
        }
        n => n,
    }
}

/// Prova a mandare tutte quelle in coda; ritorna quante sono partite. Una sola volta alla volta.
pub fn svuota_coda() -> usize {
    static UNA: Mutex<()> = Mutex::new(());
    let Ok(_g) = UNA.try_lock() else { return 0 };
    let partite = svuota(&coda_dir(), manda);
    IN_CODA.store(conta_coda(), Ordering::Relaxed);
    partite
}

/// Prova a mandare le segnalazioni della cartella `dir`, in ordine; quante sono partite.
fn svuota(dir: &Path, manda: impl Fn(&Segnalazione) -> Result<(), Errore>) -> usize {
    let mut partite = 0;
    let mut files: Vec<PathBuf> = fs::read_dir(dir).map(|d| d.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect()).unwrap_or_default();
    files.sort();
    for p in files {
        let Some(s) = fs::read_to_string(&p).ok().and_then(|t| Segnalazione::da_json(&t)) else {
            let _ = fs::remove_file(&p);
            continue;
        };
        match manda(&s) {
            Ok(()) => {
                let _ = fs::remove_file(&p);
                partite += 1;
                crate::append_log(&format!("segnalazione {} mandata dalla coda", s.codice));
            }
            Err(Errore::Rifiutata(e)) => {
                let _ = fs::remove_file(&p);
                crate::append_log(&format!("segnalazione {} tolta dalla coda: {e}", s.codice));
            }
            // Ancora niente rete: le altre aspettano il prossimo giro.
            Err(Errore::Rete(_)) => break,
            // Un errore del servizio su questa: le altre partono lo stesso (prima una sola segnalazione così
            // fermava per sempre tutta la coda). Se dopo due settimane non è ancora passata, si toglie.
            Err(Errore::Servizio(e)) => {
                if s.creata > 0 && adesso().saturating_sub(s.creata) > SCADENZA_CODA {
                    let _ = fs::remove_file(&p);
                    crate::append_log(&format!("segnalazione {} tolta dalla coda dopo due settimane: {e}", s.codice));
                }
            }
        }
    }
    partite
}

/// Il thread che riprova la coda: parte una volta sola, all'avvio o alla prima segnalazione in coda.
pub fn avvia_coda() {
    static PARTITO: OnceLock<()> = OnceLock::new();
    if PARTITO.set(()).is_err() {
        return;
    }
    let _ = std::thread::Builder::new().name("cedro-segnala".into()).spawn(|| loop {
        if conta_coda() > 0 {
            svuota_coda();
        }
        std::thread::sleep(RIPROVA);
    });
}

// ---------------------------------------------------------------------------------------------
// Cosa si allega

/// Le ultime `n` righe del registro (anche dal precedente, se l'attuale è corto). La cartella personale
/// diventa «~»: il nome dell'utente del PC non parte.
pub fn coda_registro(n: usize) -> String {
    let dir = crate::config_dir();
    let mut righe: Vec<String> = Vec::new();
    for nome in ["log-precedente.txt", "log.txt"] {
        if let Ok(b) = fs::read(dir.join(nome)) {
            righe.extend(String::from_utf8_lossy(&b).lines().map(str::to_string));
        }
    }
    let da = righe.len().saturating_sub(n);
    anonimizza(&righe[da..].join("\n"))
}

/// Toglie il nome dell'utente del PC dai percorsi.
pub fn anonimizza(testo: &str) -> String {
    let mut out = testo.to_string();
    for var in ["USERPROFILE", "HOME"] {
        if let Ok(home) = std::env::var(var) {
            if home.len() > 3 {
                out = out.replace(&home, "~");
                if cfg!(windows) {
                    out = out.replace(&home.replace('\\', "/"), "~");
                }
            }
        }
    }
    for var in ["USERNAME", "USER"] {
        if let Ok(u) = std::env::var(var) {
            if u.len() > 2 {
                for (a, b) in [(format!("\\{u}\\"), "\\…\\"), (format!("/{u}/"), "/…/")] {
                    out = out.replace(&a, b);
                }
            }
        }
    }
    out
}

/// I dati del PC che partono (gli stessi di «Copia informazioni», più tema e lingua).
pub fn dati_pc() -> String {
    let s = crate::read_settings();
    let mut out = crate::sysinfo::report();
    use crate::i18n::tr_string as t;
    out += &t(&format!("Tema: {}", s.ui_theme));
    if s.simple {
        out += &format!(" ({})", t("semplificata"));
    }
    out += &format!("\n{}\n", t(&format!("Lingua: {}", crate::i18n::lang().code())));
    if crate::portable::is_portable() {
        out += &format!("{}\n", t("Versione portable"));
    }
    out
}

/// La foto della finestra in JPEG: `rgba` sono i pixel (premoltiplicati va bene: la finestra è opaca),
/// `coperte` le zone da annerire in pixel della foto. Oltre `LATO_FOTO` si rimpicciolisce.
pub fn foto_jpeg(rgba: &[u8], w: u32, h: u32, coperte: &[(u32, u32, u32, u32)]) -> Option<Vec<u8>> {
    if w == 0 || h == 0 || rgba.len() < (w * h * 4) as usize {
        return None;
    }
    let mut img = image::RgbImage::from_fn(w, h, |x, y| {
        let i = ((y * w + x) * 4) as usize;
        image::Rgb([rgba[i], rgba[i + 1], rgba[i + 2]])
    });
    for &(x, y, cw, ch) in coperte {
        for yy in y.min(h)..(y + ch).min(h) {
            for xx in x.min(w)..(x + cw).min(w) {
                img.put_pixel(xx, yy, image::Rgb([17, 17, 17]));
            }
        }
    }
    let lato = w.max(h);
    if lato > LATO_FOTO {
        let k = LATO_FOTO as f32 / lato as f32;
        img = image::imageops::resize(&img, ((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1), image::imageops::FilterType::Triangle);
    }
    let mut out = Vec::new();
    let enc = jpeg_encoder::Encoder::new(&mut out, 85);
    enc.encode(img.as_raw(), img.width() as u16, img.height() as u16, jpeg_encoder::ColorType::Rgb).ok()?;
    Some(out)
}

// ---------------------------------------------------------------------------------------------
// Chiusure improvvise

fn file_crash() -> PathBuf {
    crate::config_dir().join("crash.txt")
}

/// Il thread che, se si ferma, chiude Cedro: oltre a «main», quello che lo dichiara (su Android il disegno
/// gira in un thread senza nome).
static PRINCIPALE: OnceLock<std::thread::ThreadId> = OnceLock::new();

/// Dichiara il thread di adesso come quello principale di Cedro: un suo panic lascia `crash.txt`.
pub fn thread_principale() {
    let _ = PRINCIPALE.set(std::thread::current().id());
}

/// Da chiamare per prima cosa in `main`: scrive l'avvio nel registro, cattura i panic e fa partire la coda.
pub fn installa() {
    static FATTO: OnceLock<()> = OnceLock::new();
    if FATTO.set(()).is_err() {
        return;
    }
    aggancia_panic(true);
    // Nei comandi brevi Linux può già chiudere LLVM mentre il thread di avvio carica VA-API.
    // Per il registro basta il nome del sistema, letto subito senza sondare l'hardware.
    #[cfg(target_os = "linux")]
    crate::append_log(&format!("avvio: Cedro {} · {}", crate::update::CURRENT, crate::sysinfo::linux_os()));
    // L'avvio nel registro da un thread a parte: leggere l'hardware su Windows passa da Media Foundation, che
    // mette il thread in COM «multithread»; sul thread principale poi OleInitialize fallirebbe e la finestra
    // non partirebbe più.
    #[cfg(not(target_os = "linux"))]
    let _ = std::thread::Builder::new().name("cedro-avvio".into()).spawn(|| {
        crate::append_log(&format!("avvio: Cedro {} · {}", versione_app(), sistema_app()));
    });
    if in_coda() > 0 {
        avvia_coda();
    }
}

/// Solo l'annotazione dei panic nel registro, senza segno di chiusura, avvio né coda: per i processi che fanno
/// un lavoro solo (su Android ogni lavoro gira in un processo a parte; che si è fermato lo dice già il lavoro).
pub fn annota_panic() {
    static FATTO: OnceLock<()> = OnceLock::new();
    if FATTO.set(()).is_err() {
        return;
    }
    aggancia_panic(false);
}

fn aggancia_panic(segna_chiusura: bool) {
    let prima = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let dove = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let cosa = info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_else(|| "?".into());
        let corrente = std::thread::current();
        let thread = corrente.name().unwrap_or("senza nome").to_string();
        let bt = std::backtrace::Backtrace::force_capture().to_string();
        // Solo le righe di Cedro: il resto della pila è rumore e pesa.
        let pila: Vec<&str> = bt.lines().filter(|l| l.contains("cedro")).take(40).collect();
        crate::append_log(&format!("PANIC nel thread «{thread}» in {dove}: {cosa}"));
        for r in &pila {
            crate::append_log(&format!("    {}", r.trim()));
        }
        // I panic dei thread dei lavori li prende già chi li ha lanciati (l'errore si vede nel lavoro): chiude
        // Cedro solo quello del thread principale. Lì si lascia il segno: al prossimo avvio si propone la segnalazione.
        if segna_chiusura && (thread == "main" || PRINCIPALE.get() == Some(&corrente.id())) {
            let _ = fs::write(file_crash(), format!("{}\n{thread}\n{dove}\n{cosa}\n", adesso()));
        }
        prima(info);
    }));
}

/// Una chiusura improvvisa dell'ultima volta: quando, dove, cosa.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Crash {
    pub quando: u64,
    pub thread: String,
    pub dove: String,
    pub cosa: String,
}

impl Crash {
    /// Giorno, mese, ora e minuti della chiusura, nel fuso del sistema (per chi non vede `nametemplate`).
    pub fn ora_locale(&self) -> (u32, u32, u32, u32) {
        let t = crate::nametemplate::local(self.quando);
        (t.day, t.month, t.hour, t.minute)
    }
}

/// C'è una chiusura improvvisa dell'ultima volta ancora da proporre?
pub fn crash_precedente() -> Option<Crash> {
    let t = fs::read_to_string(file_crash()).ok()?;
    let mut l = t.lines();
    let quando = l.next()?.trim().parse().ok()?;
    let c = Crash { quando, thread: l.next()?.to_string(), dove: l.next().unwrap_or("").to_string(), cosa: l.collect::<Vec<_>>().join("\n") };
    Some(c)
}

/// Dopo «Guarda e manda» o «No, grazie»: non si ripropone più.
pub fn dimentica_crash() {
    let _ = fs::remove_file(file_crash());
}

/// La segnalazione già pronta per una chiusura improvvisa.
pub fn da_crash(c: &Crash) -> Segnalazione {
    let mut s = Segnalazione::nuova(Tipo::Crash);
    let t = crate::nametemplate::local(c.quando);
    s.oggetto = crate::i18n::tr_string("Chiusura improvvisa");
    s.testo = crate::i18n::tr_string(&format!("Cedro si è chiuso da solo il {:02}/{:02} alle {:02}:{:02}.", t.day, t.month, t.hour, t.minute));
    // Il punto dell'errore, così com'è (serve a chi corregge, non si traduce).
    let cosa = c.cosa.lines().next().unwrap_or("").chars().take(300).collect::<String>();
    if !c.dove.is_empty() || !cosa.is_empty() {
        s.testo += &format!("\n[{}] {} {}", c.thread, c.dove, cosa);
    }
    s.registro = Some(coda_registro(RIGHE_REGISTRO));
    s.pc = Some(dati_pc());
    s
}

// ---------------------------------------------------------------------------------------------

fn adesso() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Un numero a caso senza crate in più: l'hasher di std parte da chiavi casuali del sistema.
fn caso() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    static N: AtomicUsize = AtomicUsize::new(0);
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
    h.write_usize(N.fetch_add(1, Ordering::Relaxed));
    h.write_u32(std::process::id());
    h.finish()
}

/// «R-7K4P»: sei segni senza quelli che si confondono (0/O, 1/I/L).
pub fn nuovo_codice() -> String {
    const SEGNI: &[u8] = b"23456789ABCDEFGHJKMNPQRSTUVWXYZ";
    let mut n = caso();
    let mut out = String::from("R-");
    for _ in 0..6 {
        out.push(SEGNI[(n % SEGNI.len() as u64) as usize] as char);
        n /= SEGNI.len() as u64;
    }
    out
}

/// Un numero fisso per questa installazione, a caso: serve al servizio per il limite di segnalazioni
/// all'ora e per capire se due segnalazioni vengono dallo stesso PC. Non dice niente di chi lo usa.
pub fn installazione() -> String {
    static ID: OnceLock<String> = OnceLock::new();
    ID.get_or_init(|| {
        let p = crate::config_dir().join("installazione.txt");
        if let Ok(t) = fs::read_to_string(&p) {
            let t = t.trim().to_string();
            if t.len() == 16 && t.chars().all(|c| c.is_ascii_hexdigit()) {
                return t;
            }
        }
        let id = format!("{:016x}", caso());
        let _ = fs::create_dir_all(crate::config_dir());
        let _ = fs::write(&p, &id);
        id
    })
    .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codice_leggibile() {
        let a = nuovo_codice();
        let b = nuovo_codice();
        assert_eq!(a.len(), 8);
        assert!(a.starts_with("R-"));
        assert!(!a.contains('0') && !a.contains('O') && !a.contains('I') && !a.contains('1'));
        assert_ne!(a, b);
    }

    #[test]
    fn coda_non_si_ferma_su_un_errore_del_servizio() {
        let dir = std::env::temp_dir().join(format!("cedro-coda-{}", caso()));
        fs::create_dir_all(&dir).unwrap();
        let metti = |codice: &str, creata: u64| {
            let s = Segnalazione { codice: codice.into(), testo: "prova".into(), creata, ..Default::default() };
            fs::write(dir.join(format!("{codice}.json")), s.json()).unwrap();
        };
        // La prima in ordine fa sempre 500: le altre due devono partire lo stesso.
        metti("R-AAAAAA", adesso());
        metti("R-BBBBBB", adesso());
        metti("R-CCCCCC", adesso());
        let servizio = |s: &Segnalazione| if s.codice == "R-AAAAAA" { Err(Errore::Servizio("500".into())) } else { Ok(()) };
        assert_eq!(svuota(&dir, servizio), 2);
        assert!(dir.join("R-AAAAAA.json").exists() && !dir.join("R-BBBBBB.json").exists() && !dir.join("R-CCCCCC.json").exists());
        // Senza rete si ferma subito e non tocca niente.
        metti("R-DDDDDD", adesso());
        assert_eq!(svuota(&dir, |_| Err(Errore::Rete("niente rete".into()))), 0);
        assert!(dir.join("R-AAAAAA.json").exists() && dir.join("R-DDDDDD.json").exists());
        // Dopo due settimane di errori del servizio esce dalla coda; senza rete invece resta.
        metti("R-AAAAAA", adesso() - SCADENZA_CODA - 60);
        metti("R-DDDDDD", adesso() - SCADENZA_CODA - 60);
        assert_eq!(svuota(&dir, |_| Err(Errore::Rete("niente rete".into()))), 0);
        assert!(dir.join("R-AAAAAA.json").exists());
        assert_eq!(svuota(&dir, |_| Err(Errore::Servizio("500".into()))), 0);
        assert!(!dir.join("R-AAAAAA.json").exists() && !dir.join("R-DDDDDD.json").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn json_e_ritorno() {
        let s = Segnalazione {
            codice: "R-ABCDEF".into(),
            tipo: Tipo::Idea,
            oggetto: "Oggetto «con» virgolette \"".into(),
            testo: "riga 1\nriga 2".into(),
            email: "a@b.it".into(),
            foto: Some(vec![1, 2, 3, 255]),
            registro: Some("log".into()),
            pc: None,
            tema: "labs".into(),
            lingua: "it".into(),
            creata: 1_765_000_000,
        };
        let r = Segnalazione::da_json(&s.json()).unwrap();
        assert_eq!(r.codice, s.codice);
        assert_eq!(r.tipo, Tipo::Idea);
        assert_eq!(r.oggetto, s.oggetto);
        assert_eq!(r.testo, s.testo);
        assert_eq!(r.foto, s.foto);
        assert_eq!(r.pc, None);
        assert_eq!(r.creata, s.creata);
    }

    #[test]
    fn foto_coperta_e_piccola() {
        let (w, h) = (3200u32, 1000u32);
        let rgba = vec![200u8; (w * h * 4) as usize];
        let j = foto_jpeg(&rgba, w, h, &[(0, 0, 3200, 500)]).unwrap();
        let img = image::load_from_memory(&j).unwrap().to_rgb8();
        assert_eq!(img.width(), LATO_FOTO);
        assert!(img.get_pixel(10, 10)[0] < 40, "la zona coperta è nera");
        assert!(img.get_pixel(10, img.height() - 10)[0] > 150);
    }

    #[test]
    fn anonimizza_la_cartella_personale() {
        if let Ok(home) = std::env::var("HOME") {
            if home.len() > 3 {
                let t = anonimizza(&format!("aperto {home}/Documenti/vetrino.svs"));
                assert!(t.starts_with("aperto ~/Documenti"), "{t}");
            }
        }
    }
}
