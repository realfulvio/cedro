//! whisper.cpp dentro l'APK (libreria, non un programma a parte): stessa conversazione a eventi del motore esterno
//! `cedro-trascrivi`, ma su un thread del processo. Su Android non si scarica né si avvia nessun eseguibile: l'APK
//! porta il codice, il primo uso scarica solo il modello (`trascrizione::MODELS`) e il rilevatore di parlato (0,9 MB).

use std::path::Path;
use std::sync::atomic::{AtomicI32, AtomicI64, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use serde_json::{json, Value};
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

mod decode;
#[path = "../../trascrivi/src/parlato.rs"]
#[allow(dead_code)]
mod parlato;
// Prompt italiano, giri di frasi e frase fantasma finale: le stesse regole del motore del computer.
#[path = "../../trascrivi/src/rifinitura.rs"]
mod rifinitura;
// I termini tecnici dei referti detti male tornano come nel dizionario (0.57-0.58 sul computer).
#[path = "../../trascrivi/src/termini.rs"]
mod termini;
// Chi parla: lo stesso codice del motore del computer (pyannote 3.0 + CAM++ in Rust con rten).
#[path = "../../trascrivi/src/voci.rs"]
#[allow(dead_code)]
mod voci;

pub(crate) enum Failure {
    Unsupported(String),
    Other(String),
}

/// Accende il motore su un thread: dal `Sender` arrivano le richieste (`{"file": ..}`), dal `Receiver` gli eventi.
/// Chiuso il `Sender` il thread finisce e il modello torna libero.
/// Con `vad` (il rilevatore di parlato Silero) l'audio si trascrive a pezzi, come sul computer dalla 0.56.
pub(crate) fn spawn(model: &Path, threads: usize, gpu: bool, voices: Option<(std::path::PathBuf, std::path::PathBuf)>, vad: Option<std::path::PathBuf>) -> (Sender<Value>, Receiver<Value>) {
    let (req_tx, req_rx) = channel::<Value>();
    let (ev_tx, ev_rx) = channel::<Value>();
    let model = model.to_path_buf();
    std::thread::Builder::new()
        .name("whisper".into())
        .stack_size(16 << 20)
        .spawn(move || {
            let start = Instant::now();
            let mut params = WhisperContextParameters::default();
            params.use_gpu(gpu);
            let ctx = match WhisperContext::new_with_params(&model, params) {
                Ok(c) => c,
                Err(e) => {
                    let _ = ev_tx.send(json!({"e": "fatal", "msg": format!("il modello non si apre ({e})")}));
                    return;
                }
            };
            let _ = ev_tx.send(json!({"e": "ready", "ms": start.elapsed().as_millis() as u64, "threads": threads, "gpu": if gpu { video_card() } else { None }}));
            let mut voci = Voci { paths: voices, loaded: None };
            while let Ok(request) = req_rx.recv() {
                let ev = match transcribe(&ctx, &request, threads, &ev_tx, &mut voci, vad.as_deref()) {
                    Ok(lang) => json!({"e": "end", "lang": lang}),
                    Err(Failure::Unsupported(msg)) => json!({"e": "error", "msg": msg, "unsupported": true}),
                    Err(Failure::Other(msg)) => json!({"e": "error", "msg": msg}),
                };
                if ev_tx.send(ev).is_err() {
                    break;
                }
            }
        })
        .expect("thread whisper");
    (req_tx, ev_rx)
}

/// I modelli delle voci: si caricano alla prima richiesta che li vuole e restano per la coda.
struct Voci {
    paths: Option<(std::path::PathBuf, std::path::PathBuf)>,
    loaded: Option<voci::Diarizer>,
}

impl Voci {
    fn get(&mut self) -> Result<&voci::Diarizer, String> {
        if self.loaded.is_none() {
            let Some((seg, emb)) = &self.paths else { return Err("modelli delle voci non indicati".into()) };
            self.loaded = Some(voci::Diarizer::load(seg, emb)?);
        }
        Ok(self.loaded.as_ref().expect("caricato"))
    }
}

/// Quante voci chiede la richiesta: None = nessun riconoscimento (manca o è 1).
fn requested_speakers(request: &Value) -> Option<voci::Speakers> {
    match request["speakers"].as_u64() {
        Some(0) => Some(voci::Speakers::Auto),
        Some(n) if n >= 2 => Some(voci::Speakers::Exactly((n as usize).min(voci::MAX_SPEAKERS))),
        _ => None,
    }
}

/// Riconosce chi parla, con gli stessi eventi del motore del computer. Se va storto si trascrive senza nomi.
fn diarize(samples: &[f32], wanted: voci::Speakers, threads: usize, ev: &Sender<Value>, voices: &mut Voci) {
    let begin = Instant::now();
    let _ = ev.send(json!({"e": "voices_start"}));
    let diarizer = match voices.get() {
        Ok(d) => d,
        Err(msg) => {
            let _ = ev.send(json!({"e": "voices_error", "msg": msg}));
            return;
        }
    };
    let last = std::cell::Cell::new(255u8);
    let progress = |p: u8| {
        if p / 10 != last.get() / 10 || last.get() == 255 {
            last.set(p);
            let _ = ev.send(json!({"e": "voices_progress", "p": p}));
        }
    };
    let never = std::sync::atomic::AtomicBool::new(false);
    let _ = match diarizer.run(samples, wanted, threads, &progress, &never) {
        Ok(turns) => {
            let n = turns.iter().map(|t| t.speaker + 1).max().unwrap_or(0);
            let list: Vec<Value> = turns.iter().map(|t| json!([t.t0, t.t1, t.speaker])).collect();
            ev.send(json!({"e": "voices", "n": n, "turns": list, "ms": begin.elapsed().as_millis() as u64}))
        }
        Err(msg) => ev.send(json!({"e": "voices_error", "msg": msg})),
    };
}

fn transcribe(ctx: &WhisperContext, request: &Value, threads: usize, ev: &Sender<Value>, voices: &mut Voci, vad: Option<&Path>) -> Result<String, Failure> {
    let file = request["file"].as_str().ok_or_else(|| Failure::Other("manca il file".into()))?;
    let wanted = request["lang"].as_str().unwrap_or("auto");
    // whisper-rs fa una CString della lingua: un byte nullo la farebbe cadere.
    if wanted.contains('\0') {
        return Err(Failure::Other("lingua non valida: contiene un byte nullo".into()));
    }
    let begin = Instant::now();
    let samples = decode::to_16k_mono(Path::new(file))?;
    if samples.len() < decode::RATE as usize / 10 {
        return Err(Failure::Other("l'audio è vuoto".into()));
    }
    let _ = ev.send(json!({"e": "audio", "secs": samples.len() as f64 / decode::RATE as f64, "ms": begin.elapsed().as_millis() as u64}));
    if !parlato::has_speech(&samples) {
        let _ = ev.send(json!({"e": "nospeech"}));
        return Ok(if wanted == "auto" { "it".into() } else { wanted.into() });
    }
    if let Some(wanted) = requested_speakers(request) {
        diarize(&samples, wanted, threads, ev, voices);
    }
    let mut state = ctx.create_state().map_err(|e| Failure::Other(format!("whisper non parte: {e}")))?;
    let lang: String = if wanted == "auto" {
        // La lingua si riconosce dai primi 30 secondi, prima di trascrivere, così si vede subito.
        let head = &samples[..samples.len().min(30 * decode::RATE as usize)];
        state.pcm_to_mel(head, threads).map_err(|e| Failure::Other(format!("lingua non riconosciuta: {e}")))?;
        let (id, _) = state.lang_detect(0, threads).map_err(|e| Failure::Other(format!("lingua non riconosciuta: {e}")))?;
        whisper_rs::get_lang_str(id).unwrap_or("en").to_string()
    } else {
        wanted.to_string()
    };
    let _ = ev.send(json!({"e": "lang", "code": lang}));

    // Un esempio con la punteggiatura: senza, il parlato informale esce minuscolo e senza punti.
    let prompt = rifinitura::prompt(&lang, request["glossario"].as_str());
    // Con un glossario i termini detti male tornano giusti («mastocitooma» → «mastocitoma»): il dizionario è italiano.
    let termini = std::sync::Arc::new(if lang == "it" { termini::Termini::per_glossario(request["glossario"].as_str()) } else { None });
    // Quante ipotesi tiene la ricerca a fascio (5 di solito, come sul computer).
    let beam = request["beam"].as_u64().map_or(5, |b| b.clamp(1, 16) as i32);
    // Ogni frase parte quando arriva la successiva: l'ultima si guarda a parte, perché a fine audio whisper a volte
    // inventa un «Grazie.» che nessuno ha detto.
    let pending: Arc<Mutex<Option<(i64, i64, String)>>> = Default::default();
    // La stessa frase data di fila come tante frasi (un giro tra segmenti) si ferma alla seconda volta.
    let echo: Arc<Mutex<rifinitura::Echo>> = Default::default();
    // Dove comincia il pezzo in corso, in centesimi di secondo: whisper conta i tempi dall'inizio del pezzo.
    let offset = Arc::new(AtomicI64::new(0));
    // Quanto del lavoro è fatto prima di questo pezzo e quanto pesa il pezzo, per la barra.
    let share: Arc<Mutex<(f64, f64)>> = Arc::new(Mutex::new((0.0, 1.0)));
    let last_progress = Arc::new(AtomicI32::new(-1));

    // I pezzi: i tratti di parlato trovati dal VAD; senza VAD (non scaricato) tutto l'audio in una volta, come prima.
    let total = samples.len();
    let chunks = vad.and_then(|v| speech_chunks(v, &samples, threads, chunk_secs(ctx.model_n_text_layer()))).unwrap_or_else(|| vec![(0, total)]);
    let n = chunks.len();
    for (ci, (c0, c1)) in chunks.iter().copied().enumerate() {
        offset.store((c0 as u64 * 100 / decode::RATE as u64) as i64, Ordering::Relaxed);
        *share.lock().unwrap_or_else(|e| e.into_inner()) = (ci as f64 / n as f64, 1.0 / n as f64);
        let mut params = FullParams::new(SamplingStrategy::BeamSearch { beam_size: beam, patience: -1.0 });
        params.set_n_threads(threads as i32);
        params.set_language(Some(&lang));
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);
        // Niente «[Musica]», «(applausi)» e simili al posto del parlato.
        params.set_suppress_nst(true);
        if let Some(prompt) = prompt.as_deref() {
            params.set_initial_prompt(prompt);
        }
        // Le frasi del dettato dal vivo (pochi secondi): l'encoder lavora solo sulla parte con l'audio invece che sulla
        // finestra intera di 30 s (50 colonne al secondo, più un margine). Sul telefono è il grosso del tempo.
        if let Some(ctx) = contesto_corto(request, c1 - c0) {
            params.set_audio_ctx(ctx);
        }
        let (ev_s, held, off, echo, termini) = (ev.clone(), pending.clone(), offset.clone(), echo.clone(), termini.clone());
        params.set_segment_callback_safe_lossy(move |seg: whisper_rs::SegmentCallbackData| {
            // Un giro di frasi uguali dentro un pezzo si riduce a una frase sola.
            let text = rifinitura::collapse_loops(seg.text.trim());
            let text = match termini.as_ref() {
                Some(t) => t.correggi(&text),
                None => text,
            };
            if !text.is_empty() && !echo.lock().unwrap_or_else(|e| e.into_inner()).is_loop(&text) {
                let o = off.load(Ordering::Relaxed);
                let (t0, t1) = (seg.start_timestamp + o, seg.end_timestamp + o);
                let prima = held.lock().unwrap_or_else(|e| e.into_inner()).replace((t0, t1, text));
                if let Some((t0, t1, text)) = prima {
                    let _ = ev_s.send(json!({"e": "seg", "t0": t0, "t1": t1, "text": text}));
                }
            }
        });
        let (ev_p, share, last) = (ev.clone(), share.clone(), last_progress.clone());
        params.set_progress_callback_safe(move |p: i32| {
            let (base, span) = *share.lock().unwrap_or_else(|e| e.into_inner());
            let overall = ((base + span * p as f64 / 100.0) * 100.0) as i32;
            if last.swap(overall, Ordering::Relaxed) != overall {
                let _ = ev_p.send(json!({"e": "progress", "p": overall}));
            }
        });
        state.full(params, &samples[c0..c1]).map_err(|e| Failure::Other(format!("trascrizione interrotta: {e}")))?;
        // Un pezzo corto whisper lo fa in una finestra sola e dà solo lo 0 %: la barra avanza almeno a ogni pezzo finito.
        let overall = ((ci + 1) * 100 / n) as i32;
        if last_progress.fetch_max(overall, Ordering::Relaxed) < overall {
            let _ = ev.send(json!({"e": "progress", "p": overall}));
        }
    }
    let audio_end = (samples.len() as u64 * 100 / decode::RATE as u64) as i64;
    let ultima = pending.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some((t0, t1, text)) = ultima {
        if !rifinitura::phantom_tail(&text, t0, t1, audio_end) {
            let _ = ev.send(json!({"e": "seg", "t0": t0, "t1": t1, "text": text}));
        }
    }
    Ok(lang)
}

/// Le colonne dell'encoder per un pezzo corto del dettato (`"corto": true`), o `None` per la finestra intera.
/// `CEDRO_DETTATO_CTX=0` la rimette intera (per le misure).
fn contesto_corto(request: &Value, campioni: usize) -> Option<i32> {
    if request["corto"].as_bool() != Some(true) || std::env::var("CEDRO_DETTATO_CTX").is_ok_and(|v| v == "0") {
        return None;
    }
    let colonne = (campioni as f64 / decode::RATE as f64 * 50.0).ceil() as i32 + 128;
    (colonne < 1500).then_some(colonne)
}

/// Il parlato più lungo che whisper riceve in un pezzo: 29 s per medium e turbo, 20 s per il decoder completo di large-v3
/// (32 strati), che con pezzi più lunghi a volte salta una frase intera. Le stesse misure del motore del computer.
fn chunk_secs(text_layers: i32) -> f32 {
    if text_layers >= 32 { 20.0 } else { 29.0 }
}

/// I tratti di parlato dell'audio, in campioni, uniti in pezzi lunghi al massimo `max_secs` (Silero: soglia 0,5,
/// parlato di almeno 0,25 s, pausa di almeno 0,5 s, tratti al massimo di 25 s con 0,2 s di margine). `None` se il
/// rilevatore non parte o non trova parlato: si trascrive tutto.
fn speech_chunks(vad: &Path, samples: &[f32], threads: usize, max_secs: f32) -> Option<Vec<(usize, usize)>> {
    let mut context = whisper_rs::WhisperVadContextParams::new();
    context.set_n_threads(threads as i32);
    context.set_use_gpu(false);
    let mut vad = whisper_rs::WhisperVadContext::new(vad.to_str()?, context).ok()?;
    let mut params = whisper_rs::WhisperVadParams::new();
    params.set_threshold(0.5);
    params.set_min_speech_duration(250);
    params.set_min_silence_duration(500);
    params.set_max_speech_duration(25.0);
    params.set_speech_pad(200);
    let found: Vec<(f32, f32)> = vad.segments_from_samples(params, samples).ok()?.map(|s| (s.start, s.end)).collect();
    let chunks = merge_speech(&found, samples.len(), max_secs);
    (!chunks.is_empty()).then_some(chunks)
}

/// Unisce i tratti di parlato (centesimi di secondo) in pezzi di al massimo `max_secs`; i silenzi tra i pezzi restano fuori.
fn merge_speech(found: &[(f32, f32)], total: usize, max_secs: f32) -> Vec<(usize, usize)> {
    let per_cs = decode::RATE as f32 / 100.0;
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for &(from, to) in found {
        let (from, to) = (((from * per_cs) as usize).min(total), ((to * per_cs) as usize).min(total));
        if to <= from {
            continue;
        }
        match merged.last_mut() {
            Some(last) if (to - last.0) as f32 / decode::RATE as f32 <= max_secs => last.1 = to,
            _ => merged.push((from, to)),
        }
    }
    merged
}


/// Il nome della GPU che ggml ha acceso (Vulkan), se c'è.
fn video_card() -> Option<String> {
    use std::ffi::CStr;
    unsafe {
        for i in 0..whisper_rs_sys::ggml_backend_dev_count() {
            let dev = whisper_rs_sys::ggml_backend_dev_get(i);
            let name = whisper_rs_sys::ggml_backend_dev_name(dev);
            if name.is_null() || !CStr::from_ptr(name).to_string_lossy().starts_with("Vulkan") {
                continue;
            }
            let desc = whisper_rs_sys::ggml_backend_dev_description(dev);
            let text = if desc.is_null() { String::new() } else { CStr::from_ptr(desc).to_string_lossy().trim().to_string() };
            return Some(if text.is_empty() { "scheda video".to_string() } else { text });
        }
    }
    None
}
