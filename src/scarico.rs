//! Download a blocchi in parallelo, con ripresa e mirror di riserva (idea presa da Ghost Downloader 3,
//! riscritta da zero qui in Rust: nessuna riga di quel progetto).
//!
//! Un file grande si divide in blocchi; più connessioni (otto) ne scaricano uno a testa e scrivono
//! ognuna al suo posto nel file `.part`, già lungo quanto il file finale. Accanto al `.part` c'è un
//! piccolo file `.blocchi` con i blocchi finiti: se la rete cade, o Cedro si chiude, al giro dopo si
//! scarica solo quello che manca. Con i server lenti per connessione (CDN di Hugging Face e GitHub,
//! siti di video) il tempo scende di parecchie volte.
//!
//! Se il server non sa dare i pezzi («Range»), il file è piccolo o la prima richiesta non riesce, la
//! funzione risponde [`Esito::NonAdatto`] senza toccare nulla: chi chiama scarica come prima, in fila.
//!
//! Mirror: per i file di Hugging Face e delle release di GitHub, se l'origine non risponde o continua a
//! cadere si passa a un mirror pubblico. Solo per i file con lo SHA-256 già noto dall'origine
//! ([`fonti`]): il mirror non può cambiare un byte senza che il controllo finale lo scarti.

use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Quante connessioni insieme sullo stesso file.
pub(crate) const CONNESSIONI: usize = 8;
/// Sotto questa dimensione una connessione sola basta.
const MINIMO: u64 = 8 * 1024 * 1024;
/// Sopra questa dimensione (4 TiB) il server dice una cosa impossibile: si scarica in fila. Senza limite
/// una dimensione assurda nella risposta chiedeva l'elenco di miliardi di blocchi e Cedro si chiudeva.
const MASSIMO: u64 = 4 << 40;
/// Senza un byte nuovo per tanto tempo (e dopo qualche tentativo) ci si arrende: il `.part` resta.
const SENZA_DATI: Duration = Duration::from_secs(120);
const TENTATIVI_MINIMI: u32 = 8;

const MIRROR_HF: &str = "https://hf-mirror.com/";
/// Proxy pubblici delle release di GitHub (l'indirizzo originale va dopo il prefisso).
const MIRROR_GITHUB: &[&str] = &["https://ghfast.top/", "https://gh-proxy.com/"];

#[derive(Debug, PartialEq)]
pub(crate) enum Esito {
    /// Il `.part` è completo. `ripreso`: una parte c'era già dalla volta prima.
    Fatto { ripreso: bool },
    /// Questo file va scaricato in fila (niente Range, troppo piccolo, origine che non risponde).
    NonAdatto,
}

#[derive(Debug, PartialEq)]
pub(crate) enum Errore {
    Annullato,
    /// La rete non ha dato più nulla: il `.part` e i blocchi finiti restano per riprendere.
    Rete(String),
}

/// L'indirizzo originale e, se lo SHA-256 è noto, i mirror da provare dopo.
pub(crate) fn fonti(url: &str, sha_noto: bool) -> Vec<String> {
    let mut v = vec![url.to_string()];
    if !sha_noto || std::env::var("CEDRO_MIRROR").is_ok_and(|v| v == "0") {
        return v;
    }
    if let Some(rest) = url.strip_prefix("https://huggingface.co/") {
        v.push(format!("{MIRROR_HF}{rest}"));
    } else if url.starts_with("https://github.com/") && url.contains("/releases/") {
        v.extend(MIRROR_GITHUB.iter().map(|m| format!("{m}{url}")));
    }
    v
}

/// Il nome del mirror (per il registro), senza il percorso.
fn nome_fonte(url: &str) -> String {
    let rest = url.split_once("://").map(|(_, r)| r).unwrap_or(url);
    rest.split('/').next().unwrap_or(rest).to_string()
}

pub(crate) fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(30))
        .max_idle_connections_per_host(CONNESSIONI * 2)
        .user_agent(&format!("cedro/{}", crate::update::CURRENT))
        .build()
}

/// Il file dei blocchi finiti accanto al `.part`.
pub(crate) fn file_blocchi(part: &Path) -> PathBuf {
    let mut s = part.as_os_str().to_owned();
    s.push(".blocchi");
    PathBuf::from(s)
}

/// Toglie il `.part` e i suoi blocchi (download scartato).
pub(crate) fn scarta(part: &Path) {
    let _ = std::fs::remove_file(part);
    let _ = std::fs::remove_file(file_blocchi(part));
}

/// Lo SHA-256 di un file già sul disco, in esadecimale minuscolo.
pub(crate) fn sha256_file(path: &Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let mut f = std::fs::File::open(path).map_err(|e| format!("{} non si legge: {e}", path.display()))?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1024 * 1024];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

struct Sonda {
    url: String,
    totale: u64,
    validatore: String,
}

enum RisSonda {
    Range(Sonda),
    /// Il server risponde ma non dà pezzi.
    Intero,
    Errore,
}

/// Chiede il primo byte: se arriva un 206 con la dimensione, il server sa dare i pezzi. L'indirizzo
/// finale (dopo i rimandi, per esempio dalla pagina di Hugging Face al suo CDN) serve alle connessioni.
fn sonda(agent: &ureq::Agent, url: &str) -> RisSonda {
    match agent.get(url).set("Range", "bytes=0-0").call() {
        Ok(r) if r.status() == 206 => {
            let totale = r.header("Content-Range").and_then(|v| v.rsplit('/').next()).and_then(|v| v.trim().parse::<u64>().ok());
            let validatore = r.header("ETag").or_else(|| r.header("Last-Modified")).unwrap_or("").trim().trim_start_matches("W/").to_string();
            let finale = r.get_url().to_string();
            let _ = r.into_reader().take(16).read_to_end(&mut Vec::new());
            match totale {
                Some(totale) => RisSonda::Range(Sonda { url: finale, totale, validatore }),
                None => RisSonda::Intero,
            }
        }
        Ok(_) => RisSonda::Intero,
        Err(_) => RisSonda::Errore,
    }
}

/// Quanto è grande un blocco: abbastanza piccolo perché le connessioni si dividano bene il lavoro
/// fino all'ultimo, abbastanza grande da non perdere tempo in richieste.
fn misura_blocco(totale: u64) -> u64 {
    const MB: u64 = 1024 * 1024;
    (totale / (CONNESSIONI as u64 * 8)).clamp(MB, 16 * MB) / MB * MB
}

#[derive(Debug, PartialEq)]
struct Stato {
    totale: u64,
    blocco: u64,
    validatore: String,
    fatti: Vec<bool>,
}

impl Stato {
    fn nuovo(totale: u64, blocco: u64, validatore: &str) -> Stato {
        let n = totale.div_ceil(blocco) as usize;
        Stato { totale, blocco, validatore: validatore.to_string(), fatti: vec![false; n] }
    }

    fn testo(&self) -> String {
        let fatti: String = self.fatti.iter().map(|&f| if f { '1' } else { '0' }).collect();
        format!("cedro-blocchi 1\ntotale {}\nblocco {}\nvalidatore {}\nfatti {fatti}\n", self.totale, self.blocco, self.validatore)
    }

    fn leggi(testo: &str) -> Option<Stato> {
        let mut righe = testo.lines();
        if righe.next()? != "cedro-blocchi 1" {
            return None;
        }
        let mut campo = |nome: &str| righe.next()?.strip_prefix(nome)?.strip_prefix(' ').map(str::to_string).or_else(|| Some(String::new()));
        let totale: u64 = campo("totale")?.parse().ok()?;
        let blocco: u64 = campo("blocco")?.parse().ok()?;
        let validatore = campo("validatore")?;
        let fatti: Vec<bool> = campo("fatti")?.chars().map(|c| c == '1').collect();
        (blocco > 0 && fatti.len() as u64 == totale.div_ceil(blocco)).then_some(Stato { totale, blocco, validatore, fatti })
    }

    fn intervallo(&self, i: usize) -> (u64, u64) {
        let da = i as u64 * self.blocco;
        (da, (da + self.blocco).min(self.totale))
    }
}

/// Lo stato da cui ripartire: quello salvato se è dello stesso file, oppure (download in fila
/// lasciato a metà da una versione di prima) i blocchi già interi all'inizio del `.part`.
fn stato_iniziale(part: &Path, sonda: &Sonda) -> Stato {
    let lungo = std::fs::metadata(part).map(|m| m.len()).unwrap_or(0);
    if let Some(s) = std::fs::read_to_string(file_blocchi(part)).ok().as_deref().and_then(Stato::leggi) {
        let stesso = s.totale == sonda.totale && (s.validatore.is_empty() || sonda.validatore.is_empty() || s.validatore == sonda.validatore);
        if stesso && lungo == s.totale {
            return s;
        }
    }
    let mut s = Stato::nuovo(sonda.totale, misura_blocco(sonda.totale), &sonda.validatore);
    if !file_blocchi(part).exists() && lungo > 0 && lungo < sonda.totale {
        for i in 0..s.fatti.len() {
            s.fatti[i] = s.intervallo(i).1 <= lungo;
        }
    }
    s
}

/// Lo stato condiviso fra le connessioni.
struct Lavoro<'a> {
    part: &'a Path,
    fonti: &'a [String],
    agent: ureq::Agent,
    /// Pezzi ancora da prendere: (blocco, da, a) con `a` escluso.
    coda: Mutex<Vec<(usize, u64, u64)>>,
    in_corso: AtomicUsize,
    /// Indirizzo in uso e quante volte è cambiato (rinnovo del link firmato, passaggio al mirror).
    fonte: Mutex<(usize, usize, String)>,
    stato: Mutex<Stato>,
    fatti: AtomicU64,
    ultimo_dato: Mutex<Instant>,
    fallimenti: AtomicU64,
    ferma: AtomicBool,
    errore: Mutex<Option<String>>,
    registro: Mutex<Vec<String>>,
    cancel: &'a AtomicBool,
}

impl Lavoro<'_> {
    fn fermo(&self) -> bool {
        self.cancel.load(Ordering::Relaxed) || self.ferma.load(Ordering::Relaxed)
    }

    fn attendi(&self, d: Duration) {
        let fine = Instant::now() + d;
        while Instant::now() < fine && !self.fermo() {
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// Un link firmato scaduto (403/410 dal CDN) si rinnova chiedendo di nuovo all'indirizzo d'origine;
    /// un'origine che continua a cadere lascia il posto al mirror dopo. Il file deve avere la stessa dimensione.
    fn cambia_fonte(&self, generazione: usize, stessa: bool) {
        let mut f = self.fonte.lock().unwrap_or_else(|e| e.into_inner());
        if f.0 != generazione {
            return;
        }
        let totale = self.stato.lock().unwrap_or_else(|e| e.into_inner()).totale;
        let mut indice = f.1;
        for _ in 0..self.fonti.len() {
            if !stessa {
                indice = (indice + 1) % self.fonti.len();
            }
            if let RisSonda::Range(s) = sonda(&self.agent, &self.fonti[indice]) {
                if s.totale == totale {
                    if indice != f.1 {
                        self.registro.lock().unwrap_or_else(|e| e.into_inner()).push(format!("Passo a {} per continuare il download", nome_fonte(&self.fonti[indice])));
                    }
                    *f = (f.0 + 1, indice, s.url);
                    return;
                }
            }
            if stessa {
                return;
            }
        }
    }

    fn salva(&self, blocco: usize) {
        let mut s = self.stato.lock().unwrap_or_else(|e| e.into_inner());
        s.fatti[blocco] = true;
        let _ = std::fs::write(file_blocchi(self.part), s.testo());
    }

    /// Una connessione: prende pezzi dalla coda finché ce ne sono (o finché un'altra può ancora rimetterne).
    fn connessione(&self, rimasti: &[AtomicU64]) {
        let mut file = match std::fs::OpenOptions::new().write(true).open(self.part) {
            Ok(f) => f,
            Err(e) => {
                *self.errore.lock().unwrap_or_else(|e| e.into_inner()) = Some(format!("{} non scrivibile: {e}", self.part.display()));
                self.ferma.store(true, Ordering::Relaxed);
                return;
            }
        };
        let mut buf = vec![0u8; 256 * 1024];
        let mut miei_fallimenti = 0u32;
        loop {
            if self.fermo() {
                return;
            }
            let pezzo = {
                let mut coda = self.coda.lock().unwrap_or_else(|e| e.into_inner());
                let p = coda.pop();
                if p.is_some() {
                    self.in_corso.fetch_add(1, Ordering::AcqRel);
                }
                p
            };
            let Some((blocco, da, a)) = pezzo else {
                if self.in_corso.load(Ordering::Acquire) == 0 {
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
                continue;
            };
            let (generazione, _, url) = self.fonte.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let mut pos = da;
            let esito = (|| -> Result<(), (Option<u16>, String)> {
                let r = self.agent.get(&url).set("Range", &format!("bytes={da}-{}", a - 1)).call().map_err(|e| match e {
                    ureq::Error::Status(c, _) => (Some(c), format!("errore {c} dal server")),
                    e => (None, e.to_string()),
                })?;
                if r.status() != 206 {
                    return Err((Some(r.status()), "il server ha smesso di dare i pezzi".into()));
                }
                file.seek(SeekFrom::Start(da)).map_err(|e| (None, e.to_string()))?;
                let mut reader = r.into_reader();
                while pos < a {
                    if self.fermo() {
                        return Err((None, String::new()));
                    }
                    let max = buf.len().min((a - pos) as usize);
                    let n = reader.read(&mut buf[..max]).map_err(|e| (None, e.to_string()))?;
                    if n == 0 {
                        return Err((None, "la connessione si è chiusa prima della fine".into()));
                    }
                    file.write_all(&buf[..n]).map_err(|e| (Some(0), format!("scrittura non riuscita (disco pieno?): {e}")))?;
                    pos += n as u64;
                    self.fatti.fetch_add(n as u64, Ordering::Relaxed);
                    *self.ultimo_dato.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now();
                }
                Ok(())
            })();
            let fatto = pos - da;
            if fatto > 0 && rimasti[blocco].fetch_sub(fatto, Ordering::AcqRel) == fatto {
                self.salva(blocco);
            }
            match esito {
                Ok(()) => {
                    miei_fallimenti = 0;
                    self.in_corso.fetch_sub(1, Ordering::AcqRel);
                }
                Err((codice, e)) => {
                    if pos < a {
                        self.coda.lock().unwrap_or_else(|e| e.into_inner()).push((blocco, pos, a));
                    }
                    self.in_corso.fetch_sub(1, Ordering::AcqRel);
                    if self.fermo() {
                        return;
                    }
                    if codice == Some(0) {
                        // Disco pieno: riprovare non serve.
                        *self.errore.lock().unwrap_or_else(|e| e.into_inner()) = Some(e);
                        self.ferma.store(true, Ordering::Relaxed);
                        return;
                    }
                    if fatto > 0 {
                        miei_fallimenti = 0;
                    }
                    miei_fallimenti += 1;
                    let tutti = self.fallimenti.fetch_add(1, Ordering::AcqRel) + 1;
                    *self.errore.lock().unwrap_or_else(|e| e.into_inner()) = Some(e);
                    match codice {
                        Some(401 | 403 | 404 | 410) => self.cambia_fonte(generazione, codice != Some(404)),
                        _ if tutti % (CONNESSIONI as u64 * 2) == 0 && self.fonti.len() > 1 => self.cambia_fonte(generazione, false),
                        _ => {}
                    }
                    self.attendi(Duration::from_secs((1u64 << miei_fallimenti.min(5)).min(30)));
                }
            }
        }
    }
}

/// Scarica `fonti[0]` (o un mirror dopo) in `part` a blocchi paralleli. `avanzamento` riceve
/// (byte arrivati, totale) circa cinque volte al secondo; `registro` le righe da mostrare.
pub(crate) fn a_blocchi(fonti: &[String], part: &Path, cancel: &AtomicBool, avanzamento: &mut dyn FnMut(u64, u64), registro: &mut dyn FnMut(String)) -> Result<Esito, Errore> {
    if fonti.is_empty() {
        return Ok(Esito::NonAdatto);
    }
    let agent = agent();
    let mut scelta = None;
    for (i, url) in fonti.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Err(Errore::Annullato);
        }
        match sonda(&agent, url) {
            RisSonda::Range(s) => {
                if i > 0 {
                    registro(format!("{} non risponde, scarico da {}", nome_fonte(&fonti[0]), nome_fonte(url)));
                }
                scelta = Some((i, s));
                break;
            }
            // L'origine risponde ma senza pezzi: in fila, dall'origine.
            RisSonda::Intero if i == 0 => return Ok(Esito::NonAdatto),
            _ => {}
        }
    }
    let Some((indice, sonda)) = scelta else { return Ok(Esito::NonAdatto) };
    if !(MINIMO..=MASSIMO).contains(&sonda.totale) {
        return Ok(Esito::NonAdatto);
    }
    if let Some(dir) = part.parent() {
        std::fs::create_dir_all(dir).map_err(|e| Errore::Rete(format!("cartella {} non creata: {e}", dir.display())))?;
    }
    let stato = stato_iniziale(part, &sonda);
    let ripreso = stato.fatti.iter().any(|&f| f);
    {
        let f = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(part).map_err(|e| Errore::Rete(format!("{} non scrivibile: {e}", part.display())))?;
        f.set_len(stato.totale).map_err(|e| Errore::Rete(format!("spazio su disco insufficiente: {e}")))?;
    }
    let _ = std::fs::write(file_blocchi(part), stato.testo());
    let mut coda = Vec::new();
    let mut gia = 0u64;
    let rimasti: Vec<AtomicU64> = (0..stato.fatti.len())
        .map(|i| {
            let (da, a) = stato.intervallo(i);
            if stato.fatti[i] {
                gia += a - da;
                AtomicU64::new(0)
            } else {
                coda.push((i, da, a));
                AtomicU64::new(a - da)
            }
        })
        .collect();
    // Dalla fine della coda si prende il primo blocco: il file si riempie dall'inizio.
    coda.reverse();
    let totale = stato.totale;
    let connessioni = CONNESSIONI.min(coda.len()).max(1);
    if ripreso {
        registro(format!("Riprendo il download da {} MB", gia / 1_000_000));
    }
    registro(format!("Scarico a blocchi, {connessioni} connessioni insieme"));
    let lavoro = Lavoro {
        part,
        fonti,
        agent,
        coda: Mutex::new(coda),
        in_corso: AtomicUsize::new(0),
        fonte: Mutex::new((0, indice, sonda.url)),
        stato: Mutex::new(stato),
        fatti: AtomicU64::new(gia),
        ultimo_dato: Mutex::new(Instant::now()),
        fallimenti: AtomicU64::new(0),
        ferma: AtomicBool::new(false),
        errore: Mutex::new(None),
        registro: Mutex::new(Vec::new()),
        cancel,
    };
    let finite = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..connessioni {
            s.spawn(|| {
                lavoro.connessione(&rimasti);
                finite.fetch_add(1, Ordering::AcqRel);
            });
        }
        loop {
            std::thread::sleep(Duration::from_millis(200));
            avanzamento(lavoro.fatti.load(Ordering::Relaxed), totale);
            for riga in std::mem::take(&mut *lavoro.registro.lock().unwrap_or_else(|e| e.into_inner())) {
                registro(riga);
            }
            if finite.load(Ordering::Acquire) == connessioni {
                break;
            }
            #[cfg(target_os = "android")]
            if crate::componenti::continua_download("Componenti").is_err() {
                lavoro.ferma.store(true, Ordering::Relaxed);
            }
            let fermo = lavoro.ultimo_dato.lock().unwrap_or_else(|e| e.into_inner()).elapsed();
            if fermo > SENZA_DATI && lavoro.fallimenti.load(Ordering::Relaxed) >= TENTATIVI_MINIMI as u64 {
                lavoro.ferma.store(true, Ordering::Relaxed);
            }
        }
    });
    if cancel.load(Ordering::Relaxed) {
        return Err(Errore::Annullato);
    }
    let completo = lavoro.stato.lock().unwrap_or_else(|e| e.into_inner()).fatti.iter().all(|&f| f);
    if !completo {
        let e = lavoro.errore.lock().unwrap_or_else(|e| e.into_inner()).take().unwrap_or_else(|| "rete interrotta".into());
        return Err(Errore::Rete(e));
    }
    let _ = std::fs::remove_file(file_blocchi(part));
    avanzamento(totale, totale);
    Ok(Esito::Fatto { ripreso })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::BufRead;
    use std::net::TcpListener;
    use std::sync::Arc;

    /// Un server HTTP minimo che sa dare i pezzi (Range) di `dati`; `rompi` fa cadere ogni
    /// n-esima risposta a metà, per provare la ripresa.
    fn server(dati: Arc<Vec<u8>>, range: bool, rompi: usize) -> (String, Arc<AtomicUsize>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/file.bin", l.local_addr().unwrap());
        let richieste = Arc::new(AtomicUsize::new(0));
        let conta = richieste.clone();
        std::thread::spawn(move || {
            for s in l.incoming() {
                let Ok(mut s) = s else { continue };
                let dati = dati.clone();
                let conta = conta.clone();
                std::thread::spawn(move || loop {
                    let mut r = std::io::BufReader::new(s.try_clone().unwrap());
                    let mut intervallo = None;
                    let mut riga = String::new();
                    if r.read_line(&mut riga).unwrap_or(0) == 0 {
                        return;
                    }
                    loop {
                        let mut h = String::new();
                        if r.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
                            break;
                        }
                        if let Some(v) = h.to_ascii_lowercase().strip_prefix("range: bytes=") {
                            let (a, b) = v.trim().split_once('-').unwrap();
                            intervallo = Some((a.parse::<usize>().unwrap(), b.parse::<usize>().unwrap()));
                        }
                    }
                    let n = conta.fetch_add(1, Ordering::SeqCst) + 1;
                    let (corpo, testa) = match intervallo.filter(|_| range) {
                        Some((a, b)) => (&dati[a..=b], format!("HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {a}-{b}/{}\r\nContent-Length: {}\r\nETag: \"x1\"\r\n\r\n", dati.len(), b - a + 1)),
                        None => (&dati[..], format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", dati.len())),
                    };
                    if s.write_all(testa.as_bytes()).is_err() {
                        return;
                    }
                    if rompi > 0 && n % rompi == 0 && corpo.len() > 10 {
                        let _ = s.write_all(&corpo[..corpo.len() / 2]);
                        return;
                    }
                    if s.write_all(corpo).is_err() {
                        return;
                    }
                });
            }
        });
        (url, richieste)
    }

    fn dati(n: usize) -> Arc<Vec<u8>> {
        Arc::new((0..n).map(|i| (i * 7 + i / 977) as u8).collect())
    }

    #[test]
    fn scarica_a_blocchi_e_il_file_e_identico() {
        let d = dati(20 * 1024 * 1024 + 12345);
        let (url, richieste) = server(d.clone(), true, 0);
        let dir = tempdir("blocchi");
        let part = dir.join("f.part");
        let mut ultimo = (0, 0);
        let esito = a_blocchi(&[url], &part, &AtomicBool::new(false), &mut |a, b| ultimo = (a, b), &mut |_| {}).unwrap();
        assert_eq!(esito, Esito::Fatto { ripreso: false });
        assert_eq!(std::fs::read(&part).unwrap(), *d);
        assert_eq!(ultimo, (d.len() as u64, d.len() as u64));
        assert!(!file_blocchi(&part).exists());
        // Una sonda più i blocchi: più di una richiesta, quindi davvero a pezzi.
        assert!(richieste.load(Ordering::SeqCst) > 8);
    }

    #[test]
    fn regge_le_connessioni_che_cadono() {
        let d = dati(12 * 1024 * 1024 + 7);
        let (url, _) = server(d.clone(), true, 3);
        let dir = tempdir("cadute");
        let part = dir.join("f.part");
        let esito = a_blocchi(&[url], &part, &AtomicBool::new(false), &mut |_, _| {}, &mut |_| {}).unwrap();
        assert!(matches!(esito, Esito::Fatto { .. }));
        assert_eq!(std::fs::read(&part).unwrap(), *d);
    }

    #[test]
    fn senza_range_o_piccolo_lascia_fare_in_fila() {
        let (url, _) = server(dati(20 * 1024 * 1024), false, 0);
        let dir = tempdir("senza");
        let part = dir.join("f.part");
        assert_eq!(a_blocchi(&[url], &part, &AtomicBool::new(false), &mut |_, _| {}, &mut |_| {}).unwrap(), Esito::NonAdatto);
        let (url, _) = server(dati(1000), true, 0);
        assert_eq!(a_blocchi(&[url], &part, &AtomicBool::new(false), &mut |_, _| {}, &mut |_| {}).unwrap(), Esito::NonAdatto);
        assert!(!part.exists());
    }

    /// Un server che dichiara un file da 9 exabyte: prima si preparava la tabella di miliardi di
    /// blocchi e Cedro finiva la memoria.
    #[test]
    fn totale_assurdo_lascia_fare_in_fila() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/f.bin", l.local_addr().unwrap());
        std::thread::spawn(move || {
            for s in l.incoming() {
                let Ok(mut s) = s else { continue };
                let mut r = std::io::BufReader::new(s.try_clone().unwrap());
                loop {
                    let mut h = String::new();
                    if r.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
                        break;
                    }
                }
                let _ = s.write_all(b"HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 0-0/9000000000000000000\r\nContent-Length: 1\r\n\r\nx");
            }
        });
        let part = tempdir("assurdo").join("f.part");
        assert_eq!(a_blocchi(&[url], &part, &AtomicBool::new(false), &mut |_, _| {}, &mut |_| {}).unwrap(), Esito::NonAdatto);
    }

    #[test]
    fn origine_morta_passa_al_mirror() {
        let d = dati(9 * 1024 * 1024);
        let (url, _) = server(d.clone(), true, 0);
        let dir = tempdir("mirror");
        let part = dir.join("f.part");
        let mut righe = Vec::new();
        let fonti = vec!["http://127.0.0.1:1/morto".to_string(), url];
        let esito = a_blocchi(&fonti, &part, &AtomicBool::new(false), &mut |_, _| {}, &mut |r| righe.push(r)).unwrap();
        assert!(matches!(esito, Esito::Fatto { .. }));
        assert_eq!(std::fs::read(&part).unwrap(), *d);
        assert!(righe.iter().any(|r| r.contains("non risponde")), "{righe:?}");
    }

    #[test]
    fn riprende_dai_blocchi_salvati() {
        let d = dati(10 * 1024 * 1024);
        let (url, richieste) = server(d.clone(), true, 0);
        let dir = tempdir("ripresa");
        let part = dir.join("f.part");
        // Metà file già scaricata la volta prima (blocchi pari), il resto a zero.
        let blocco = misura_blocco(d.len() as u64);
        let mut s = Stato::nuovo(d.len() as u64, blocco, "\"x1\"");
        let mut buf = vec![0u8; d.len()];
        for i in (0..s.fatti.len()).step_by(2) {
            s.fatti[i] = true;
            let (a, b) = s.intervallo(i);
            buf[a as usize..b as usize].copy_from_slice(&d[a as usize..b as usize]);
        }
        std::fs::write(&part, &buf).unwrap();
        std::fs::write(file_blocchi(&part), s.testo()).unwrap();
        let esito = a_blocchi(&[url], &part, &AtomicBool::new(false), &mut |_, _| {}, &mut |_| {}).unwrap();
        assert_eq!(esito, Esito::Fatto { ripreso: true });
        assert_eq!(std::fs::read(&part).unwrap(), *d);
        // Solo i blocchi dispari più la sonda.
        assert_eq!(richieste.load(Ordering::SeqCst), 1 + s.fatti.len() / 2);
    }

    #[test]
    fn stato_si_rilegge_uguale() {
        let mut s = Stato::nuovo(10_000_000, 1 << 20, "\"abc\"");
        s.fatti[3] = true;
        assert_eq!(Stato::leggi(&s.testo()), Some(s));
        assert_eq!(Stato::leggi("rotto"), None);
        let s = Stato::nuovo(5, 1 << 20, "");
        assert_eq!(Stato::leggi(&s.testo()), Some(s));
    }

    #[test]
    fn mirror_solo_con_sha_e_solo_per_hf_e_github() {
        assert_eq!(fonti("https://huggingface.co/a/b/resolve/main/m.bin", false).len(), 1);
        assert_eq!(fonti("https://huggingface.co/a/b/resolve/main/m.bin", true)[1], "https://hf-mirror.com/a/b/resolve/main/m.bin");
        let g = fonti("https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp", true);
        assert_eq!(g.len(), 1 + MIRROR_GITHUB.len());
        assert!(g[1].ends_with("https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp"));
        assert_eq!(fonti("https://example.com/x.bin", true).len(), 1);
    }

    fn tempdir(nome: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("cedro-scarico-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
}

#[cfg(test)]
mod misura {
    #[test]
    #[ignore]
    fn misura_vera() {
        use std::sync::atomic::AtomicBool;
        let url = std::env::var("CEDRO_PROVA_URL").unwrap();
        let dir = std::env::temp_dir().join("cedro-misura");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let t = std::time::Instant::now();
        let r = super::agent().get(&url).call().unwrap();
        let n = std::io::copy(&mut r.into_reader(), &mut std::fs::File::create(dir.join("fila")).unwrap()).unwrap();
        let fila = t.elapsed().as_secs_f64();
        let t = std::time::Instant::now();
        let part = dir.join("blocchi.part");
        let e = super::a_blocchi(&[url.clone()], &part, &AtomicBool::new(false), &mut |_, _| {}, &mut |r| eprintln!("{r}"));
        let blocchi = t.elapsed().as_secs_f64();
        eprintln!("{e:?} {} MB: in fila {fila:.1} s ({:.1} MB/s), a blocchi {blocchi:.1} s ({:.1} MB/s)", n / 1_000_000, n as f64 / 1e6 / fila, n as f64 / 1e6 / blocchi);
        assert_eq!(super::sha256_file(&dir.join("fila")).unwrap(), super::sha256_file(&part).unwrap());
    }
}
