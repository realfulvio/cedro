//! La misura della dettatura dal vivo sul telefono, senza toccare lo schermo: lo stesso motore del banco
//! (`cedro::dettato`, whisper.cpp dell'APK) con un WAV letto a tempo al posto del microfono.
//!
//! Si compila per il telefono (`cargo ndk -t arm64-v8a build --release -p cedro-android --example misura_dettato`),
//! si copia in /data/local/tmp con un WAV di parlato e si lancia da `adb shell`:
//!
//!     HOME=/data/local/tmp/cedro ./misura_dettato dettato.wav [ripassa]
//!
//! Con `CEDRO_DETTATO_MODELLO=0` le frasi le scrive medium invece del turbo (per confrontarli), con
//! `CEDRO_THREADS=n` si fissano i thread del motore.
//! I modelli si scaricano la prima volta in $HOME/.local/share/cedro/trascrizione (o si copiano lì prima).
//! Per ogni frase stampa il ritardo tra la fine della frase nell'audio e il testo pronto; a Fine il tempo della
//! ripassata col modello grande.

use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use cedro::dettato::{Evento, Ordine, Scelte, Sessione};

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(wav) = args.next() else {
        eprintln!("uso: misura_dettato file.wav [ripassa]");
        std::process::exit(2);
    };
    let ripassa = args.next().is_some_and(|a| a == "ripassa");
    std::env::set_var("CEDRO_DETTATO_FINTO", &wav);
    println!("audio: {wav} · thread: {} · ripassata: {}", cedro::trascrizione::engine_threads(), if ripassa { "sì, a Fine" } else { "no" });
    let scelte = Scelte { ripassata: if ripassa { 0 } else { 2 }, ..Scelte::default() };
    let (tx, rx) = channel();
    let inizio = Instant::now();
    let sessione = Sessione::avvia(scelte.clone(), scelte.glossario(&[]), None, 1, Box::new(move |e| drop(tx.send((Instant::now(), e))))).unwrap_or_else(|e| {
        eprintln!("non parte: {e}");
        std::process::exit(1);
    });
    sessione.manda(Ordine::Registra);
    // Il tempo zero dell'audio: quando la registrazione parte davvero (il WAV si legge a tempo da lì).
    let mut zero: Option<Instant> = None;
    let mut pronto: Option<f64> = None;
    let mut ritardi: Vec<f64> = Vec::new();
    let mut fine: Option<Instant> = None;
    let limite = Instant::now() + Duration::from_secs(3600);
    loop {
        if Instant::now() > limite {
            println!("ERRORE: più di un'ora, mi fermo");
            std::process::exit(1);
        }
        let Ok((quando, e)) = rx.recv_timeout(Duration::from_secs(5)) else { continue };
        let t = quando.duration_since(inizio).as_secs_f64();
        match e {
            Evento::Registra(true) => {
                zero.get_or_insert(quando);
            }
            Evento::Stato(s) => {
                println!("[{t:7.1} s] stato: {s}");
                if s == "fine del file di prova" && fine.is_none() {
                    sessione.manda(Ordine::Fine);
                    fine = Some(quando);
                }
            }
            Evento::Pronto { gpu, .. } => {
                pronto = Some(t);
                println!("[{t:7.1} s] motore pronto ({})", if gpu { "scheda video" } else { "processore" });
            }
            Evento::Frase { id, testo, t0, t1 } => {
                let z = zero.unwrap_or(inizio);
                let ritardo = quando.duration_since(z).as_secs_f64() - t1;
                ritardi.push(ritardo);
                println!("[{t:7.1} s] frase {id} ({t0:.1}-{t1:.1} s, {:.1} s di parlato) pronta dopo {ritardo:.1} s: {testo}", t1 - t0);
            }
            Evento::Definitiva { id, testo } => println!("[{t:7.1} s] ripassata {id}: {testo}"),
            Evento::Ripassata { fatte, totale } => println!("[{t:7.1} s] ripassata {fatte}/{totale}"),
            Evento::Errore(e) => {
                println!("ERRORE: {e}");
                std::process::exit(1);
            }
            Evento::Finito { secondi, .. } => {
                let dopo = fine.map(|f| quando.duration_since(f).as_secs_f64()).unwrap_or(0.0);
                ritardi.sort_by(f64::total_cmp);
                let media = if ritardi.is_empty() { 0.0 } else { ritardi.iter().sum::<f64>() / ritardi.len() as f64 };
                let peggiore = ritardi.last().copied().unwrap_or(0.0);
                println!("RISULTATO: {secondi:.1} s di audio · motore pronto a {:.1} s · {} frasi · ritardo medio {media:.1} s, peggiore {peggiore:.1} s · da Fine a tutto scritto{} {dopo:.1} s", pronto.unwrap_or(0.0), ritardi.len(), if ripassa { " e ripassato" } else { "" });
                break;
            }
            _ => {}
        }
    }
}
