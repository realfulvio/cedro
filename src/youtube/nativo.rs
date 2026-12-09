//! Link diretti senza yt-dlp: un file audio o video (`.mp4`, `.webm`, `.mp3`…), un flusso HLS (`.m3u8`)
//! o DASH (`.mpd`). Cedro li scarica da sé, in Rust: i file a blocchi in parallelo ([`crate::scarico`]),
//! i flussi a segmenti con otto connessioni insieme (idea presa da Ghost Downloader 3, scritta da zero).
//! Così per questi link non serve scaricare yt-dlp e deno, e i flussi arrivano molto prima.
//!
//! I flussi HLS cifrati con AES-128 si decifrano qui; video e audio separati (HLS con tracce audio,
//! DASH) si uniscono con ffmpeg senza ricomprimere. Quello che qui non si sa fare (dirette, DRM,
//! SAMPLE-AES, DASH a più periodi) torna a yt-dlp con [`Fallito::Passa`], senza perdere nulla.

use super::{capture, clock, command, ensure_ffmpeg, eta_text, size, temp_dir, Event, Info, Request};
use crate::scarico;
use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Quanti segmenti insieme.
const CONNESSIONI: usize = 8;
/// Quanti segmenti scaricati possono aspettare in memoria di essere scritti in ordine.
const FINESTRA: usize = 48;
const TENTATIVI: u32 = 10;

const MEDIA: &[&str] = &["mp4", "m4v", "mov", "webm", "mkv", "avi", "ogv", "mp3", "m4a", "aac", "ogg", "oga", "opus", "flac", "wav"];
const AUDIO: &[&str] = &["mp3", "m4a", "aac", "ogg", "oga", "opus", "flac", "wav"];

#[derive(Debug, PartialEq)]
pub(super) enum Fallito {
    Annullato,
    /// Qui non si sa fare: ci pensa yt-dlp. Il testo dice perché, per il registro.
    Passa(String),
}

impl From<String> for Fallito {
    fn from(e: String) -> Fallito {
        if e == "Annullato" { Fallito::Annullato } else { Fallito::Passa(e) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Tipo {
    File,
    Hls,
    Dash,
}

fn estensione(url: &str) -> Option<String> {
    let path = url.split(['?', '#']).next()?;
    let name = path.rsplit('/').next()?;
    Some(name.rsplit_once('.')?.1.to_ascii_lowercase())
}

/// Che link è, dall'indirizzo soltanto (nessuna richiesta).
pub(super) fn tipo(url: &str) -> Option<Tipo> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return None;
    }
    match estensione(url)?.as_str() {
        "m3u8" => Some(Tipo::Hls),
        "mpd" => Some(Tipo::Dash),
        e if MEDIA.contains(&e) => Some(Tipo::File),
        _ => None,
    }
}

fn decodifica_percento(s: &str) -> String {
    let b = s.as_bytes();
    let cifra = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(h), Some(l)) = (cifra(b[i + 1]), cifra(b[i + 2])) {
                out.push(h * 16 + l);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Il titolo dal nome del file, come fa yt-dlp per i link diretti. I nomi generici dei flussi
/// («index.m3u8», «master.m3u8», «manifest.mpd») lasciano il posto alla cartella che li contiene.
pub(super) fn titolo(url: &str) -> String {
    const GENERICI: &[&str] = &["index", "master", "playlist", "manifest", "chunklist", "prog_index", "stream", "video", "media", "main"];
    let path = url.split(['?', '#']).next().unwrap_or("");
    let path = path.split_once("://").map(|(_, r)| r).unwrap_or(path);
    let parti: Vec<&str> = path.split('/').skip(1).filter(|p| !p.is_empty()).collect();
    let mut nome = String::new();
    for (i, p) in parti.iter().enumerate().rev() {
        let p = decodifica_percento(p);
        let stem = if i == parti.len() - 1 { p.rsplit_once('.').map(|(n, _)| n.to_string()).unwrap_or(p.clone()) } else { p.clone() };
        let generico = GENERICI.iter().any(|g| stem.to_ascii_lowercase().starts_with(g)) || stem.chars().all(|c| c.is_ascii_digit());
        if !generico || i == 0 {
            nome = stem;
            break;
        }
    }
    pulito(&nome)
}

/// Un titolo usabile come nome di file (niente caratteri vietati, al più 150 byte).
pub(super) fn pulito(nome: &str) -> String {
    let t: String = nome.chars().map(|c| if c.is_control() || "/\\:*?\"<>|".contains(c) { ' ' } else { c }).collect();
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut t = t.trim_matches('.').to_string();
    while t.len() > 150 {
        t.pop();
    }
    if t.is_empty() { "video".into() } else { t }
}

/// Il sito del link (per la riga sotto il titolo).
fn sito(url: &str) -> String {
    let rest = url.split_once("://").map(|(_, r)| r).unwrap_or(url);
    rest.split(['/', '?', '#']).next().unwrap_or("").rsplit('@').next().unwrap_or("").trim_start_matches("www.").to_string()
}

// ---------------------------------------------------------------------------
// Segmenti

#[derive(Clone, Debug, PartialEq)]
struct Chiave {
    url: String,
    iv: [u8; 16],
}

#[derive(Clone, Debug, PartialEq)]
struct Segmento {
    url: String,
    /// Primo e ultimo byte (compreso), se il segmento è un pezzo di un file più grande.
    range: Option<(u64, u64)>,
    chiave: Option<Chiave>,
    durata: f64,
}

impl Segmento {
    fn semplice(url: String) -> Segmento {
        Segmento { url, range: None, chiave: None, durata: 0.0 }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Traccia {
    init: Option<Segmento>,
    segmenti: Vec<Segmento>,
    /// Estensione del file che esce dall'unione dei segmenti.
    ext: String,
}

impl Traccia {
    /// Un file intero (DASH con un file per rappresentazione): si scarica a blocchi in parallelo.
    fn file_unico(&self) -> Option<&str> {
        match (&self.init, self.segmenti.as_slice()) {
            (None, [s]) if s.range.is_none() && s.chiave.is_none() => Some(&s.url),
            _ => None,
        }
    }

    fn durata(&self) -> f64 {
        self.segmenti.iter().map(|s| s.durata).sum()
    }
}

// ---------------------------------------------------------------------------
// HLS

/// Gli attributi di un tag HLS: `A=1,B="x,y",C=0x10`.
fn attributi(s: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let mut rest = s;
    while !rest.is_empty() {
        let Some((k, v)) = rest.split_once('=') else { break };
        let k = k.trim().to_ascii_uppercase();
        let (valore, dopo) = if let Some(v) = v.strip_prefix('"') {
            match v.split_once('"') {
                Some((val, d)) => (val.to_string(), d.trim_start_matches(',')),
                None => (v.to_string(), ""),
            }
        } else {
            match v.split_once(',') {
                Some((val, d)) => (val.trim().to_string(), d),
                None => (v.trim().to_string(), ""),
            }
        };
        out.insert(k, valore);
        rest = dopo;
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
struct Variante {
    url: String,
    banda: u64,
    altezza: Option<u32>,
    audio: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
struct Rendizione {
    gruppo: String,
    url: String,
    predefinita: bool,
    lingua: String,
}

/// Le varianti e le tracce audio di una playlist «master»; `None` se è già una playlist di segmenti.
fn hls_master(testo: &str, base: &str) -> Option<(Vec<Variante>, Vec<Rendizione>)> {
    if !testo.contains("#EXT-X-STREAM-INF") {
        return None;
    }
    let mut varianti = Vec::new();
    let mut audio = Vec::new();
    let mut attesa: Option<HashMap<String, String>> = None;
    for riga in testo.lines().map(str::trim) {
        if let Some(a) = riga.strip_prefix("#EXT-X-STREAM-INF:") {
            attesa = Some(attributi(a));
        } else if let Some(a) = riga.strip_prefix("#EXT-X-MEDIA:") {
            let a = attributi(a);
            if a.get("TYPE").map(String::as_str) == Some("AUDIO") {
                if let Some(u) = a.get("URI") {
                    audio.push(Rendizione {
                        gruppo: a.get("GROUP-ID").cloned().unwrap_or_default(),
                        url: crate::webvideo::join(base, u),
                        predefinita: a.get("DEFAULT").map(String::as_str) == Some("YES"),
                        lingua: a.get("LANGUAGE").cloned().unwrap_or_default().to_ascii_lowercase(),
                    });
                }
            }
        } else if !riga.is_empty() && !riga.starts_with('#') {
            if let Some(a) = attesa.take() {
                varianti.push(Variante {
                    url: crate::webvideo::join(base, riga),
                    banda: a.get("BANDWIDTH").or_else(|| a.get("AVERAGE-BANDWIDTH")).and_then(|b| b.parse().ok()).unwrap_or(0),
                    altezza: a.get("RESOLUTION").and_then(|r| r.split_once(['x', 'X'])).and_then(|(_, h)| h.parse().ok()),
                    audio: a.get("AUDIO").cloned(),
                });
            }
        }
    }
    Some((varianti, audio))
}

/// La variante con la qualità più alta entro `altezza_max` (0 = nessun limite); se tutte la
/// superano, la più piccola.
fn scegli_variante(varianti: &[Variante], altezza_max: u32) -> Option<&Variante> {
    let entro = |v: &&Variante| altezza_max == 0 || v.altezza.is_none_or(|h| h <= altezza_max);
    varianti
        .iter()
        .filter(entro)
        .max_by_key(|v| (v.altezza.unwrap_or(0), v.banda))
        .or_else(|| varianti.iter().min_by_key(|v| (v.altezza.unwrap_or(u32::MAX), v.banda)))
}

/// La traccia audio del gruppo (o di tutti, con `gruppo` vuoto): quella predefinita, se no l'italiano, se no la prima.
fn scegli_audio<'a>(audio: &'a [Rendizione], gruppo: Option<&str>) -> Option<&'a Rendizione> {
    let del: Vec<&Rendizione> = audio.iter().filter(|a| gruppo.is_none_or(|g| a.gruppo == g)).collect();
    del.iter().find(|a| a.predefinita).or_else(|| del.iter().find(|a| a.lingua.starts_with("it"))).or(del.first()).copied()
}

fn esadecimale(s: &str) -> Option<[u8; 16]> {
    let s = s.trim_start_matches("0x").trim_start_matches("0X");
    // Solo cifre esadecimali: una lettera accentata spezzava il taglio a due a due (panic).
    if s.len() > 32 || !s.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let s = format!("{s:0>32}");
    let mut out = [0u8; 16];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

fn byterange(v: &str, prossimo: u64) -> Option<(u64, u64)> {
    let (len, off) = match v.split_once('@') {
        Some((l, o)) => (l.trim().parse::<u64>().ok()?, o.trim().parse::<u64>().ok()?),
        None => (v.trim().parse::<u64>().ok()?, prossimo),
    };
    if len == 0 {
        return None;
    }
    Some((off, off.checked_add(len - 1)?))
}

/// Una playlist di segmenti. Le dirette (senza `#EXT-X-ENDLIST`) e le cifrature diverse da AES-128 vanno a yt-dlp.
fn hls_media(testo: &str, base: &str) -> Result<Traccia, String> {
    if !testo.trim_start().starts_with("#EXTM3U") {
        return Err("non è una playlist HLS".into());
    }
    if !testo.contains("#EXT-X-ENDLIST") {
        return Err("è una diretta".into());
    }
    let mut seq: u64 = 0;
    let mut chiave: Option<(String, Option<[u8; 16]>)> = None;
    let mut init = None;
    let mut durata = 0.0;
    let mut range: Option<(u64, u64)> = None;
    let mut fine_prec: HashMap<String, u64> = HashMap::new();
    let mut segmenti = Vec::new();
    for riga in testo.lines().map(str::trim) {
        if let Some(v) = riga.strip_prefix("#EXT-X-MEDIA-SEQUENCE:") {
            seq = v.trim().parse().unwrap_or(0);
        } else if let Some(v) = riga.strip_prefix("#EXTINF:") {
            durata = v.split(',').next().and_then(|d| d.trim().parse().ok()).unwrap_or(0.0);
        } else if let Some(v) = riga.strip_prefix("#EXT-X-BYTERANGE:") {
            let v = v.trim();
            range = Some(if v.contains('@') {
                byterange(v, 0).ok_or("intervallo di byte non valido")?
            } else {
                // L'inizio è la fine del pezzo prima dello stesso file: si risolve quando arriva l'indirizzo.
                (u64::MAX, v.parse::<u64>().map_err(|_| "intervallo di byte non valido")?.max(1))
            });
        } else if let Some(v) = riga.strip_prefix("#EXT-X-KEY:") {
            let a = attributi(v);
            match a.get("METHOD").map(String::as_str) {
                Some("NONE") | None => chiave = None,
                Some("AES-128") => {
                    if a.get("KEYFORMAT").is_some_and(|f| f != "identity") {
                        return Err("è protetto (DRM)".into());
                    }
                    let uri = a.get("URI").ok_or("chiave senza indirizzo")?;
                    chiave = Some((crate::webvideo::join(base, uri), a.get("IV").and_then(|iv| esadecimale(iv))));
                }
                Some(m) => return Err(format!("usa la cifratura {m}")),
            }
        } else if let Some(v) = riga.strip_prefix("#EXT-X-MAP:") {
            if !segmenti.is_empty() {
                return Err("cambia formato a metà".into());
            }
            let a = attributi(v);
            let url = crate::webvideo::join(base, a.get("URI").ok_or("segmento iniziale senza indirizzo")?);
            let range = a.get("BYTERANGE").and_then(|b| byterange(b, 0));
            init = Some(Segmento { url, range, chiave: None, durata: 0.0 });
        } else if !riga.is_empty() && !riga.starts_with('#') {
            let url = crate::webvideo::join(base, riga);
            let r = match range.take() {
                Some((u64::MAX, len)) => {
                    let da = fine_prec.get(&url).copied().unwrap_or(0);
                    Some((da, da.checked_add(len - 1).ok_or("intervallo di byte non valido")?))
                }
                other => other,
            };
            if let Some((_, b)) = r {
                fine_prec.insert(url.clone(), b.saturating_add(1));
            }
            let chiave = chiave.as_ref().map(|(u, iv)| {
                let mut def = [0u8; 16];
                def[8..].copy_from_slice(&seq.to_be_bytes());
                Chiave { url: u.clone(), iv: iv.unwrap_or(def) }
            });
            segmenti.push(Segmento { url, range: r, chiave, durata });
            seq = seq.wrapping_add(1);
            durata = 0.0;
        }
    }
    if segmenti.is_empty() {
        return Err("la playlist non ha segmenti".into());
    }
    let ext = if init.is_some() {
        "mp4".to_string()
    } else {
        match estensione(&segmenti[0].url).as_deref() {
            Some("aac") => "aac".into(),
            Some("mp4" | "m4s" | "m4a" | "m4v" | "cmfv" | "cmfa") => "mp4".into(),
            Some("mp3") => "mp3".into(),
            _ => "ts".into(),
        }
    };
    Ok(Traccia { init, segmenti, ext })
}

// ---------------------------------------------------------------------------
// DASH

/// «PT1H2M3.5S» → 3723.5 secondi.
fn durata_iso(s: &str) -> Option<f64> {
    let s = s.trim().strip_prefix('P')?;
    let (giorni, tempo) = s.split_once('T').unwrap_or((s, ""));
    let mut tot = 0.0;
    let mut num = String::new();
    for c in giorni.chars() {
        if c == 'D' {
            tot += num.parse::<f64>().ok()? * 86400.0;
            num.clear();
        } else if c == 'Y' || c == 'M' || c == 'W' {
            return None;
        } else {
            num.push(c);
        }
    }
    for c in tempo.chars() {
        let mult = match c {
            'H' => 3600.0,
            'M' => 60.0,
            'S' => 1.0,
            _ => {
                num.push(c);
                continue;
            }
        };
        tot += num.parse::<f64>().ok()? * mult;
        num.clear();
    }
    Some(tot)
}

/// `$RepresentationID$`, `$Number%05d$`, `$Bandwidth$`, `$Time$`, `$$` di un modello DASH.
fn sostituisci(modello: &str, id: &str, numero: u64, banda: u64, tempo: u64) -> String {
    let mut out = String::new();
    let mut rest = modello;
    while let Some(i) = rest.find('$') {
        out.push_str(&rest[..i]);
        let dopo = &rest[i + 1..];
        let Some(j) = dopo.find('$') else {
            out.push_str(&rest[i..]);
            return out;
        };
        let segnaposto = &dopo[..j];
        let (nome, formato) = segnaposto.split_once('%').unwrap_or((segnaposto, ""));
        // Una larghezza assurda (%0999999999d) faceva indirizzi enormi per ogni segmento: bastano 32 cifre.
        let larghezza: usize = formato.trim_start_matches('0').trim_end_matches(['d', 'i', 'u']).parse::<usize>().unwrap_or(0).min(32);
        let num = |n: u64| format!("{n:0larghezza$}");
        match nome {
            "" => out.push('$'),
            "RepresentationID" => out.push_str(id),
            "Number" => out.push_str(&num(numero)),
            "Bandwidth" => out.push_str(&num(banda)),
            "Time" => out.push_str(&num(tempo)),
            _ => {
                out.push('$');
                out.push_str(segnaposto);
                out.push('$');
            }
        }
        rest = &dopo[j + 1..];
    }
    out.push_str(rest);
    out
}

fn figlio<'a, 'b>(n: roxmltree::Node<'a, 'b>, nome: &str) -> Option<roxmltree::Node<'a, 'b>> {
    n.children().find(|c| c.is_element() && c.tag_name().name() == nome)
}

fn con_base(base: &str, n: roxmltree::Node) -> String {
    match figlio(n, "BaseURL").and_then(|b| b.text()).map(str::trim).filter(|t| !t.is_empty()) {
        Some(t) => crate::webvideo::join(base, t),
        None => base.to_string(),
    }
}

/// Un attributo del modello di segmenti: prima quello della rappresentazione, poi del gruppo.
fn attr_modello<'a>(modelli: &[roxmltree::Node<'a, 'a>], nome: &str) -> Option<&'a str> {
    modelli.iter().find_map(|m| m.attribute(nome))
}

fn traccia_dash(rep: roxmltree::Node, gruppo: roxmltree::Node, base: &str, durata: f64) -> Result<Traccia, String> {
    let base = con_base(&con_base(base, gruppo), rep);
    let id = rep.attribute("id").unwrap_or("");
    let banda: u64 = rep.attribute("bandwidth").and_then(|b| b.parse().ok()).unwrap_or(0);
    let mime = rep.attribute("mimeType").or_else(|| gruppo.attribute("mimeType")).unwrap_or("");
    let ext = if mime.contains("webm") { "webm" } else { "mp4" }.to_string();
    let modelli: Vec<roxmltree::Node> = [figlio(rep, "SegmentTemplate"), figlio(gruppo, "SegmentTemplate")].into_iter().flatten().collect();
    if !modelli.is_empty() {
        let media = attr_modello(&modelli, "media").ok_or("modello senza indirizzo dei segmenti")?;
        let scala: f64 = attr_modello(&modelli, "timescale").and_then(|t| t.parse().ok()).unwrap_or(1.0);
        let inizio: u64 = attr_modello(&modelli, "startNumber").and_then(|t| t.parse().ok()).unwrap_or(1);
        let init = attr_modello(&modelli, "initialization").map(|i| Segmento::semplice(crate::webvideo::join(&base, &sostituisci(i, id, 0, banda, 0))));
        let mut segmenti = Vec::new();
        if let Some(linea) = modelli.iter().find_map(|m| figlio(*m, "SegmentTimeline")) {
            let mut t: u64 = 0;
            let mut numero = inizio;
            let fine = (durata * scala) as u64;
            let s: Vec<roxmltree::Node> = linea.children().filter(|c| c.is_element() && c.tag_name().name() == "S").collect();
            for (k, e) in s.iter().enumerate() {
                if let Some(v) = e.attribute("t").and_then(|v| v.parse().ok()) {
                    t = v;
                }
                let d: u64 = e.attribute("d").and_then(|v| v.parse().ok()).ok_or("segmento senza durata")?;
                if d == 0 {
                    return Err("segmento di durata zero".into());
                }
                let r: i64 = e.attribute("r").and_then(|v| v.parse().ok()).unwrap_or(0);
                let volte = if r < 0 {
                    // Fino al prossimo S o alla fine del periodo.
                    let fino = s.get(k + 1).and_then(|n| n.attribute("t")).and_then(|v| v.parse::<u64>().ok()).unwrap_or(fine);
                    fino.saturating_sub(t).div_ceil(d)
                } else {
                    r as u64 + 1
                };
                // Il limite vale per tutta la traccia: tanti S da 200.000 l'uno riempivano la memoria.
                if volte.saturating_add(segmenti.len() as u64) > 200_000 {
                    return Err("troppi segmenti".into());
                }
                for _ in 0..volte {
                    segmenti.push(Segmento { url: crate::webvideo::join(&base, &sostituisci(media, id, numero, banda, t)), range: None, chiave: None, durata: d as f64 / scala });
                    t = t.saturating_add(d);
                    numero = numero.saturating_add(1);
                }
            }
        } else {
            let d: f64 = attr_modello(&modelli, "duration").and_then(|t| t.parse().ok()).ok_or("modello senza durata dei segmenti")?;
            if durata <= 0.0 || d <= 0.0 {
                return Err("durata del flusso sconosciuta".into());
            }
            let quanti = (durata * scala / d).ceil() as u64;
            if quanti > 200_000 {
                return Err("troppi segmenti".into());
            }
            for k in 0..quanti {
                let numero = inizio.saturating_add(k);
                segmenti.push(Segmento { url: crate::webvideo::join(&base, &sostituisci(media, id, numero, banda, (k as f64 * d) as u64)), range: None, chiave: None, durata: d / scala });
            }
        }
        return Ok(Traccia { init, segmenti, ext });
    }
    let lista = figlio(rep, "SegmentList").or_else(|| figlio(gruppo, "SegmentList"));
    if let Some(lista) = lista {
        let rng = |v: Option<&str>| v.and_then(|r| r.split_once('-')).and_then(|(a, b)| Some((a.trim().parse().ok()?, b.trim().parse().ok()?)));
        let init = figlio(lista, "Initialization").map(|i| Segmento {
            url: i.attribute("sourceURL").map(|u| crate::webvideo::join(&base, u)).unwrap_or_else(|| base.clone()),
            range: rng(i.attribute("range")),
            chiave: None,
            durata: 0.0,
        });
        let scala: f64 = lista.attribute("timescale").and_then(|t| t.parse().ok()).unwrap_or(1.0);
        let d: f64 = lista.attribute("duration").and_then(|t| t.parse().ok()).unwrap_or(0.0) / scala;
        let segmenti: Vec<Segmento> = lista
            .children()
            .filter(|c| c.is_element() && c.tag_name().name() == "SegmentURL")
            .map(|s| Segmento { url: s.attribute("media").map(|u| crate::webvideo::join(&base, u)).unwrap_or_else(|| base.clone()), range: rng(s.attribute("mediaRange")), chiave: None, durata: d })
            .collect();
        if segmenti.is_empty() {
            return Err("elenco di segmenti vuoto".into());
        }
        return Ok(Traccia { init, segmenti, ext });
    }
    // Un file intero per rappresentazione (profilo «on demand»).
    let mut s = Segmento::semplice(base);
    s.durata = durata;
    Ok(Traccia { init: None, segmenti: vec![s], ext })
}

#[derive(Debug)]
struct Dash {
    video: Option<Traccia>,
    audio: Option<Traccia>,
    durata: f64,
}

fn dash(testo: &str, url: &str, altezza_max: u32, solo_audio: bool) -> Result<Dash, String> {
    let doc = roxmltree::Document::parse(testo).map_err(|_| "il manifesto DASH non si legge".to_string())?;
    let mpd = doc.root_element();
    if mpd.tag_name().name() != "MPD" {
        return Err("non è un manifesto DASH".into());
    }
    if mpd.attribute("type") == Some("dynamic") {
        return Err("è una diretta".into());
    }
    if doc.descendants().any(|n| n.is_element() && n.tag_name().name() == "ContentProtection") {
        return Err("è protetto (DRM)".into());
    }
    let periodi: Vec<roxmltree::Node> = mpd.children().filter(|c| c.is_element() && c.tag_name().name() == "Period").collect();
    let [periodo] = periodi.as_slice() else { return Err("ha più periodi".into()) };
    let durata = periodo.attribute("duration").or_else(|| mpd.attribute("mediaPresentationDuration")).and_then(durata_iso).unwrap_or(0.0);
    let base = con_base(&con_base(url, mpd), *periodo);
    let mut video = Vec::new();
    let mut audio = Vec::new();
    for g in periodo.children().filter(|c| c.is_element() && c.tag_name().name() == "AdaptationSet") {
        for rep in g.children().filter(|c| c.is_element() && c.tag_name().name() == "Representation") {
            let tipo = g.attribute("contentType").map(str::to_string).or_else(|| rep.attribute("mimeType").or_else(|| g.attribute("mimeType")).map(|m| m.split('/').next().unwrap_or("").to_string())).unwrap_or_default();
            let banda: u64 = rep.attribute("bandwidth").and_then(|b| b.parse().ok()).unwrap_or(0);
            match tipo.as_str() {
                "video" => {
                    let altezza = rep.attribute("height").or_else(|| g.attribute("height")).and_then(|h| h.parse().ok());
                    video.push((Variante { url: String::new(), banda, altezza, audio: None }, rep, g));
                }
                "audio" => {
                    let it = g.attribute("lang").or_else(|| rep.attribute("lang")).is_some_and(|l| l.to_ascii_lowercase().starts_with("it"));
                    audio.push((it, banda, rep, g));
                }
                _ => {}
            }
        }
    }
    let audio_scelto = audio.iter().max_by_key(|(it, b, _, _)| (*it, *b)).map(|(_, _, r, g)| traccia_dash(*r, *g, &base, durata)).transpose()?;
    let video_scelto = if solo_audio && audio_scelto.is_some() {
        None
    } else {
        let varianti: Vec<Variante> = video.iter().map(|(v, _, _)| v.clone()).collect();
        match scegli_variante(&varianti, altezza_max) {
            Some(v) => {
                let i = varianti.iter().position(|x| x == v).unwrap_or(0);
                Some(traccia_dash(video[i].1, video[i].2, &base, durata)?)
            }
            None => None,
        }
    };
    if video_scelto.is_none() && audio_scelto.is_none() {
        return Err("il manifesto non ha né video né audio".into());
    }
    Ok(Dash { video: video_scelto, audio: audio_scelto, durata })
}

// ---------------------------------------------------------------------------
// Scarico

/// Avanzamento di un link fatto di più tracce: ogni traccia copre una parte della barra.
struct Barra<'a> {
    emit: &'a mut dyn FnMut(Event),
    index: usize,
    total: usize,
    da: f32,
    a: f32,
    inizio: Instant,
    ultimo: Instant,
}

impl Barra<'_> {
    fn mostra(&mut self, frazione: f64, fatti: u64, stimati: u64) {
        if self.ultimo.elapsed() < Duration::from_millis(250) && frazione < 1.0 {
            return;
        }
        self.ultimo = Instant::now();
        let percent = self.da + (self.a - self.da) * frazione.clamp(0.0, 1.0) as f32;
        let secondi = self.inizio.elapsed().as_secs_f64().max(0.1);
        let velocita = fatti as f64 / secondi;
        let mut label = format!("{percent:.0}% · {} di {}", size(fatti as f64), size(stimati.max(fatti) as f64));
        if velocita > 0.0 {
            label.push_str(&format!(" · {}/s", size(velocita)));
            if frazione > 0.01 && frazione < 1.0 {
                label.push_str(&format!(" · restano {}", eta_text((secondi * (1.0 - frazione) / frazione) as u64)));
            }
        }
        (self.emit)(Event::Progress { index: self.index, total: self.total, percent, label });
    }
}

/// Un file in fila, con una connessione, riprendendo con Range se la rete cade.
fn in_fila(agent: &ureq::Agent, url: &str, part: &Path, cancel: &AtomicBool, barra: &mut Barra) -> Result<(), Fallito> {
    let mut fatti = 0u64;
    let mut totale = 0u64;
    let mut tentativi = 0;
    let mut file = std::fs::File::create(part).map_err(|e| Fallito::Passa(e.to_string()))?;
    loop {
        let mut req = agent.get(url);
        if fatti > 0 {
            req = req.set("Range", &format!("bytes={fatti}-"));
        }
        let esito = req.call();
        let r = match esito {
            Ok(r) => r,
            Err(ureq::Error::Status(c, _)) if c < 500 && c != 408 && c != 429 => return Err(Fallito::Passa(format!("errore {c} dal server"))),
            Err(e) => {
                tentativi += 1;
                if tentativi > 5 {
                    return Err(Fallito::Passa(e.to_string()));
                }
                std::thread::sleep(Duration::from_secs(1 << tentativi));
                continue;
            }
        };
        if fatti > 0 && r.status() != 206 {
            fatti = 0;
            file = std::fs::File::create(part).map_err(|e| Fallito::Passa(e.to_string()))?;
        }
        if let Some(t) = r.header("Content-Length").and_then(|v| v.parse::<u64>().ok()) {
            totale = t + fatti;
        }
        let mut reader = r.into_reader();
        let mut buf = vec![0u8; 256 * 1024];
        let fine = loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(Fallito::Annullato);
            }
            match reader.read(&mut buf) {
                Ok(0) => break true,
                Ok(n) => {
                    file.write_all(&buf[..n]).map_err(|e| Fallito::Passa(format!("disco pieno o non scrivibile: {e}")))?;
                    fatti += n as u64;
                    barra.mostra(if totale > 0 { fatti as f64 / totale as f64 } else { 0.0 }, fatti, totale);
                }
                Err(_) => break false,
            }
        };
        if fine && (totale == 0 || fatti >= totale) {
            return if fatti == 0 { Err(Fallito::Passa("il sito ha risposto con un file vuoto".into())) } else { Ok(()) };
        }
        tentativi += 1;
        if tentativi > 5 {
            return Err(Fallito::Passa("la connessione continua a cadere".into()));
        }
    }
}

/// Un file intero: a blocchi in parallelo se il server lo permette, se no in fila.
fn file_intero(url: &str, part: &Path, cancel: &AtomicBool, barra: &mut Barra) -> Result<(), Fallito> {
    let mut righe = Vec::new();
    let esito = scarico::a_blocchi(&[url.to_string()], part, cancel, &mut |fatti, totale| barra.mostra(fatti as f64 / totale.max(1) as f64, fatti, totale), &mut |r| righe.push(r));
    for r in righe {
        (barra.emit)(Event::Log(r));
    }
    match esito {
        Ok(scarico::Esito::Fatto { .. }) => Ok(()),
        Ok(scarico::Esito::NonAdatto) => in_fila(&scarico::agent(), url, part, cancel, barra),
        Err(scarico::Errore::Annullato) => {
            scarico::scarta(part);
            Err(Fallito::Annullato)
        }
        Err(scarico::Errore::Rete(e)) => {
            scarico::scarta(part);
            Err(Fallito::Passa(e))
        }
    }
}

fn prendi(agent: &ureq::Agent, s: &Segmento, cancel: &AtomicBool) -> Result<Vec<u8>, Fallito> {
    let mut ultimo = String::new();
    for k in 0..TENTATIVI {
        if cancel.load(Ordering::Relaxed) {
            return Err(Fallito::Annullato);
        }
        if k > 0 {
            let fine = Instant::now() + Duration::from_secs((1u64 << k.min(4)).min(16));
            while Instant::now() < fine {
                if cancel.load(Ordering::Relaxed) {
                    return Err(Fallito::Annullato);
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
        let mut req = agent.get(&s.url);
        if let Some((a, b)) = s.range {
            req = req.set("Range", &format!("bytes={a}-{b}"));
        }
        match req.call() {
            Ok(r) => {
                if s.range.is_some() && r.status() != 206 {
                    return Err(Fallito::Passa("il server non dà i pezzi del flusso".into()));
                }
                let mut v = Vec::new();
                match r.into_reader().take(512 * 1024 * 1024).read_to_end(&mut v) {
                    Ok(_) if !v.is_empty() => return Ok(v),
                    Ok(_) => ultimo = "segmento vuoto".into(),
                    Err(e) => ultimo = e.to_string(),
                }
            }
            Err(ureq::Error::Status(c, _)) if (400..500).contains(&c) && c != 408 && c != 429 && k >= 2 => return Err(Fallito::Passa(format!("segmento non trovato (errore {c})"))),
            Err(e) => ultimo = e.to_string(),
        }
    }
    Err(Fallito::Passa(format!("un segmento non arriva: {ultimo}")))
}

fn decifra(dati: Vec<u8>, chiave: &[u8; 16], iv: &[u8; 16]) -> Result<Vec<u8>, Fallito> {
    use aes::cipher::{block_padding::Pkcs7, BlockModeDecrypt, KeyIvInit};
    let mut dati = dati;
    let n = cbc::Decryptor::<aes::Aes128>::new(chiave.into(), iv.into()).decrypt_padded::<Pkcs7>(&mut dati).map_err(|_| Fallito::Passa("la chiave del flusso non è giusta".into()))?.len();
    dati.truncate(n);
    Ok(dati)
}

/// Scarica i segmenti con più connessioni e li scrive in ordine in `out`.
fn segmenti(t: &Traccia, out: &Path, cancel: &AtomicBool, barra: &mut Barra) -> Result<(), Fallito> {
    let agent = scarico::agent();
    let chiavi: Mutex<HashMap<String, [u8; 16]>> = Mutex::new(HashMap::new());
    let mut file = std::fs::File::create(out).map_err(|e| Fallito::Passa(e.to_string()))?;
    if let Some(init) = &t.init {
        file.write_all(&prendi(&agent, init, cancel)?).map_err(|e| Fallito::Passa(e.to_string()))?;
    }
    let n = t.segmenti.len();
    let prossimo = AtomicUsize::new(0);
    let scritti = AtomicUsize::new(0);
    let pronti: Mutex<BTreeMap<usize, Vec<u8>>> = Mutex::new(BTreeMap::new());
    let errore: Mutex<Option<Fallito>> = Mutex::new(None);
    let ferma = AtomicBool::new(false);
    let fermo = || cancel.load(Ordering::Relaxed) || ferma.load(Ordering::Relaxed);
    let lavora = || {
        let esito = (|| -> Result<(), Fallito> {
            loop {
                let i = prossimo.fetch_add(1, Ordering::AcqRel);
                if i >= n {
                    return Ok(());
                }
                // Non correre troppo avanti rispetto a quello che è già sul disco.
                while i >= scritti.load(Ordering::Acquire) + FINESTRA {
                    if fermo() {
                        return Ok(());
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
                if fermo() {
                    return Ok(());
                }
                let s = &t.segmenti[i];
                let mut dati = prendi(&agent, s, cancel)?;
                if let Some(c) = &s.chiave {
                    let nota = chiavi.lock().unwrap_or_else(|e| e.into_inner()).get(&c.url).copied();
                    let k = match nota {
                        Some(k) => k,
                        None => {
                            let v = prendi(&agent, &Segmento::semplice(c.url.clone()), cancel)?;
                            let k: [u8; 16] = v.as_slice().try_into().map_err(|_| Fallito::Passa("la chiave del flusso non è di 16 byte".into()))?;
                            chiavi.lock().unwrap_or_else(|e| e.into_inner()).insert(c.url.clone(), k);
                            k
                        }
                    };
                    dati = decifra(dati, &k, &c.iv)?;
                }
                pronti.lock().unwrap_or_else(|e| e.into_inner()).insert(i, dati);
            }
        })();
        if let Err(e) = esito {
            let mut slot = errore.lock().unwrap_or_else(|e| e.into_inner());
            if slot.is_none() {
                *slot = Some(e);
            }
            ferma.store(true, Ordering::Relaxed);
        }
    };
    let mut byte = 0u64;
    let mut risultato: Result<(), Fallito> = Ok(());
    std::thread::scope(|sc| {
        for _ in 0..CONNESSIONI.min(n) {
            sc.spawn(lavora);
        }
        let mut i = 0;
        while i < n {
            if fermo() {
                break;
            }
            let pezzo = pronti.lock().unwrap_or_else(|e| e.into_inner()).remove(&i);
            match pezzo {
                Some(d) => {
                    if let Err(e) = file.write_all(&d) {
                        risultato = Err(Fallito::Passa(format!("disco pieno o non scrivibile: {e}")));
                        ferma.store(true, Ordering::Relaxed);
                        break;
                    }
                    byte += d.len() as u64;
                    i += 1;
                    scritti.store(i, Ordering::Release);
                    barra.mostra(i as f64 / n as f64, byte, byte / i as u64 * n as u64);
                }
                None => std::thread::sleep(Duration::from_millis(20)),
            }
        }
    });
    if cancel.load(Ordering::Relaxed) {
        return Err(Fallito::Annullato);
    }
    if let Some(e) = errore.into_inner().unwrap_or_else(|e| e.into_inner()) {
        return Err(e);
    }
    risultato
}

fn scarica_traccia(t: &Traccia, out: &Path, cancel: &AtomicBool, barra: &mut Barra) -> Result<(), Fallito> {
    match t.file_unico() {
        Some(url) => file_intero(url, out, cancel, barra),
        None => segmenti(t, out, cancel, barra),
    }
}

fn testo(url: &str) -> Result<(String, String), Fallito> {
    let r = scarico::agent().get(url).call().map_err(|e| Fallito::Passa(format!("il link non risponde: {e}")))?;
    let finale = r.get_url().to_string();
    let mut v = Vec::new();
    r.into_reader().take(64 * 1024 * 1024).read_to_end(&mut v).map_err(|e| Fallito::Passa(e.to_string()))?;
    Ok((String::from_utf8_lossy(&v).into_owned(), finale))
}

/// Gli argomenti di ffmpeg per l'audio nel formato scelto (stessa qualità di yt-dlp `--audio-quality`).
fn argomenti_audio(r: &Request) -> Vec<String> {
    let q = r.quality.min(2) as usize;
    let a: Vec<&str> = match r.format.as_str() {
        "m4a" => vec!["-c:a", "aac", "-b:a", ["256k", "160k", "96k"][q]],
        "opus" => vec!["-c:a", "libopus", "-b:a", ["192k", "128k", "64k"][q]],
        "wav" => vec!["-c:a", "pcm_s16le"],
        "flac" => vec!["-c:a", "flac"],
        _ => vec!["-c:a", "libmp3lame", "-q:a", super::quality_audio(r.quality)],
    };
    a.into_iter().map(str::to_string).collect()
}

fn esegui_ffmpeg(ffmpeg: &Path, args: &[String], cancel: &AtomicBool) -> Result<(), Fallito> {
    let (_, err, ok) = capture(command(ffmpeg).args(args), cancel)?;
    if ok {
        Ok(())
    } else {
        let riga = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("errore sconosciuto").to_string();
        Err(Fallito::Passa(format!("ffmpeg: {riga}")))
    }
}

/// Unisce o converte i file scaricati nel file finale. Ritorna il percorso scritto.
fn finisci(r: &Request, ffmpeg: &Path, video: Option<&Path>, audio: Option<&Path>, stem: &str, titolo: &str, cancel: &AtomicBool) -> Result<PathBuf, Fallito> {
    let tmp = temp_dir(&r.dest);
    let mut meta = Vec::new();
    if r.metadata {
        meta = vec!["-metadata".to_string(), format!("title={titolo}")];
    }
    if r.audio {
        let input = audio.or(video).ok_or_else(|| Fallito::Passa("niente audio".into()))?;
        let out = tmp.join(format!("uscita.{}", r.format));
        let mut a: Vec<String> = ["-y", "-hide_banner", "-loglevel", "error", "-i"].iter().map(|s| s.to_string()).collect();
        a.push(input.to_string_lossy().into_owned());
        a.extend(["-vn", "-map", "0:a:0"].iter().map(|s| s.to_string()));
        a.extend(argomenti_audio(r));
        if r.normalize {
            a.extend(["-af".to_string(), "loudnorm=I=-16:TP=-1.5:LRA=11".to_string()]);
        }
        a.extend(meta);
        a.push(out.to_string_lossy().into_owned());
        esegui_ffmpeg(ffmpeg, &a, cancel)?;
        return sposta(&out, &r.dest.join(format!("{stem}.{}", r.format)));
    }
    let v = video.ok_or_else(|| Fallito::Passa("niente video".into()))?;
    let mut ultimo = Fallito::Passa(String::new());
    // WebM e MP4 accettano solo certi formati: se la copia non entra, MKV accetta tutto.
    for formato in [r.format.as_str(), "mkv"] {
        let out = tmp.join(format!("uscita.{formato}"));
        let mut a: Vec<String> = ["-y", "-hide_banner", "-loglevel", "error", "-i"].iter().map(|s| s.to_string()).collect();
        a.push(v.to_string_lossy().into_owned());
        if let Some(au) = audio {
            a.extend(["-i".to_string(), au.to_string_lossy().into_owned()]);
            a.extend(["-map", "0:v:0", "-map", "1:a:0"].iter().map(|s| s.to_string()));
        } else {
            a.extend(["-map", "0:v?", "-map", "0:a?"].iter().map(|s| s.to_string()));
        }
        a.extend(["-c", "copy"].iter().map(|s| s.to_string()));
        if formato == "mp4" {
            a.extend(["-movflags", "+faststart"].iter().map(|s| s.to_string()));
        }
        a.extend(meta.iter().cloned());
        a.push(out.to_string_lossy().into_owned());
        match esegui_ffmpeg(ffmpeg, &a, cancel) {
            Ok(()) => return sposta(&out, &r.dest.join(format!("{stem}.{formato}"))),
            Err(Fallito::Annullato) => return Err(Fallito::Annullato),
            Err(e) => ultimo = e,
        }
        if formato == "mkv" {
            break;
        }
    }
    Err(ultimo)
}

fn sposta(da: &Path, a: &Path) -> Result<PathBuf, Fallito> {
    let _ = std::fs::remove_file(a);
    if std::fs::rename(da, a).is_err() {
        std::fs::copy(da, a).map_err(|e| Fallito::Passa(format!("il file non si salva: {e}")))?;
        let _ = std::fs::remove_file(da);
    }
    Ok(a.to_path_buf())
}

/// Scarica un link diretto. `Ok` con i file fatti; [`Fallito::Passa`] se deve pensarci yt-dlp.
/// `nome`: titolo e sito già noti (per esempio da GoToWebinar), al posto di quelli presi dall'indirizzo.
pub(super) fn scarica(r: &Request, url: &str, tipo: Tipo, nome: Option<(&str, &str)>, index: usize, total: usize, emit: &mut dyn FnMut(Event), cancel: &AtomicBool) -> Result<Vec<PathBuf>, Fallito> {
    let titolo = nome.map(|n| pulito(n.0)).unwrap_or_else(|| titolo(url));
    let sito = |url: &str| nome.map(|n| n.1.to_string()).unwrap_or_else(|| sito(url));
    let stem = titolo.clone();
    let tmp = temp_dir(&r.dest);
    std::fs::create_dir_all(&tmp).map_err(|e| Fallito::Passa(e.to_string()))?;
    let pronto = |emit: &mut dyn FnMut(Event), p: PathBuf| {
        emit(Event::Log(format!("Pronto: {}", p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())));
        emit(Event::File(p.clone()));
        Ok(vec![p])
    };
    // Il file c'è già e non va sovrascritto (come `--no-overwrites` di yt-dlp).
    let gia = |emit: &mut dyn FnMut(Event), exts: &[&str]| -> Option<PathBuf> {
        if !r.skip_existing {
            return None;
        }
        let p = exts.iter().map(|e| r.dest.join(format!("{stem}.{e}"))).find(|p| p.is_file())?;
        emit(Event::Log(format!("«{}» c'è già: lo salto", p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())));
        Some(p)
    };
    let mut barra = Barra { emit, index, total, da: 0.0, a: 100.0, inizio: Instant::now(), ultimo: Instant::now() - Duration::from_secs(1) };
    match tipo {
        Tipo::File => {
            let ext = estensione(url).unwrap_or_else(|| "mp4".into());
            let converti = r.audio && (ext != r.format || r.normalize || !AUDIO.contains(&ext.as_str()));
            let finale = if r.audio { r.format.clone() } else { ext.clone() };
            if let Some(p) = gia(barra.emit, &[&finale]) {
                return pronto(barra.emit, p);
            }
            (barra.emit)(Event::Info { index, info: Info { title: titolo.clone(), author: sito(url), seconds: 0, entries: None, generic: false } });
            (barra.emit)(Event::Log(format!("«{titolo}»: link diretto, lo scarico senza yt-dlp")));
            let part = tmp.join(format!("scarico.{ext}"));
            file_intero(url, &part, cancel, &mut barra)?;
            if converti {
                let ffmpeg = ensure_ffmpeg(barra.emit, cancel)?;
                (barra.emit)(Event::Progress { index, total, percent: 100.0, label: "Estraggo l'audio".into() });
                let p = finisci(r, &ffmpeg, Some(&part), None, &stem, &titolo, cancel)?;
                return pronto(barra.emit, p);
            }
            let p = sposta(&part, &r.dest.join(format!("{stem}.{finale}")))?;
            pronto(barra.emit, p)
        }
        Tipo::Hls | Tipo::Dash => {
            let exts: Vec<&str> = if r.audio { vec![r.format.as_str()] } else { vec![r.format.as_str(), "mkv"] };
            if let Some(p) = gia(barra.emit, &exts) {
                return pronto(barra.emit, p);
            }
            let (testo_, base) = testo(url)?;
            let (video, audio, durata) = if tipo == Tipo::Hls {
                match hls_master(&testo_, &base) {
                    Some((varianti, rendizioni)) => {
                        let solo_audio = r.audio.then(|| scegli_audio(&rendizioni, None)).flatten();
                        let (v, a) = match solo_audio {
                            Some(a) => (None, Some(a.url.clone())),
                            None => {
                                let v = scegli_variante(&varianti, if r.audio { 0 } else { r.quality }).ok_or_else(|| Fallito::Passa("la playlist non ha varianti".into()))?;
                                let a = if r.audio { None } else { v.audio.as_deref().and_then(|g| scegli_audio(&rendizioni, Some(g))).map(|a| a.url.clone()) };
                                (Some(v.url.clone()), a)
                            }
                        };
                        let leggi = |u: &str| -> Result<Traccia, Fallito> {
                            let (t, b) = testo(u)?;
                            hls_media(&t, &b).map_err(Fallito::Passa)
                        };
                        let v = v.as_deref().map(leggi).transpose()?;
                        let a = a.as_deref().map(leggi).transpose()?;
                        let d = v.as_ref().or(a.as_ref()).map(Traccia::durata).unwrap_or(0.0);
                        (v, a, d)
                    }
                    None => {
                        let t = hls_media(&testo_, &base).map_err(Fallito::Passa)?;
                        let d = t.durata();
                        (Some(t), None, d)
                    }
                }
            } else {
                let d = dash(&testo_, &base, r.quality, r.audio).map_err(Fallito::Passa)?;
                (d.video, d.audio, d.durata)
            };
            let info = Info { title: titolo.clone(), author: sito(url), seconds: durata as u64, entries: None, generic: false };
            (barra.emit)(Event::Log(format!("«{titolo}» · {} · flusso {}, lo scarico a segmenti senza yt-dlp", clock(durata as u64), if tipo == Tipo::Hls { "HLS" } else { "DASH" })));
            (barra.emit)(Event::Info { index, info });
            // ffmpeg serve comunque per unire: lo si prepara prima, così il lavoro lungo non si ferma alla fine.
            let ffmpeg = ensure_ffmpeg(barra.emit, cancel)?;
            let quota_video = match (&video, &audio) {
                (Some(_), Some(_)) => 85.0,
                (Some(_), None) => 98.0,
                _ => 0.0,
            };
            let mut file_v = None;
            let mut file_a = None;
            if let Some(v) = &video {
                barra.da = 0.0;
                barra.a = quota_video;
                barra.inizio = Instant::now();
                let out = tmp.join(format!("video.{}", v.ext));
                scarica_traccia(v, &out, cancel, &mut barra)?;
                file_v = Some(out);
            }
            if let Some(a) = &audio {
                barra.da = quota_video;
                barra.a = 98.0;
                barra.inizio = Instant::now();
                let out = tmp.join(format!("audio.{}", a.ext));
                scarica_traccia(a, &out, cancel, &mut barra)?;
                file_a = Some(out);
            }
            (barra.emit)(Event::Progress { index, total, percent: 99.0, label: if r.audio { "Estraggo l'audio".into() } else { "Unisco video e audio".into() } });
            let p = finisci(r, &ffmpeg, file_v.as_deref(), file_a.as_deref(), &stem, &titolo, cancel)?;
            pronto(barra.emit, p)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn riconosce_i_link_diretti() {
        assert_eq!(tipo("https://a.it/v/master.m3u8?tok=1"), Some(Tipo::Hls));
        assert_eq!(tipo("https://a.it/x/manifest.mpd"), Some(Tipo::Dash));
        assert_eq!(tipo("https://a.it/x/film.MP4"), Some(Tipo::File));
        assert_eq!(tipo("https://www.youtube.com/watch?v=1"), None);
        assert_eq!(tipo("https://a.it/pagina.html"), None);
    }

    #[test]
    fn titolo_dal_nome_o_dalla_cartella() {
        assert_eq!(titolo("https://a.it/v/Il%20mio%20film.mp4"), "Il mio film");
        assert_eq!(titolo("https://a.it/serie/episodio-3/master.m3u8"), "episodio-3");
        assert_eq!(titolo("https://a.it/a:b*c.webm"), "a b c");
        assert_eq!(titolo("https://a.it/index.m3u8"), "index");
    }

    #[test]
    fn master_hls_sceglie_qualita_e_audio() {
        let m = "#EXTM3U\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"aud\",LANGUAGE=\"en\",URI=\"en.m3u8\"\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"aud\",LANGUAGE=\"it\",DEFAULT=YES,URI=\"it/a.m3u8\"\n\
#EXT-X-STREAM-INF:BANDWIDTH=800000,RESOLUTION=640x360,CODECS=\"avc1.4d401e,mp4a.40.2\",AUDIO=\"aud\"\nlow/v.m3u8\n\
#EXT-X-STREAM-INF:BANDWIDTH=5000000,RESOLUTION=1920x1080,AUDIO=\"aud\"\nhi/v.m3u8\n\
#EXT-X-STREAM-INF:BANDWIDTH=2500000,RESOLUTION=1280x720,AUDIO=\"aud\"\nmid/v.m3u8\n";
        let (v, a) = hls_master(m, "https://cdn.it/s/master.m3u8").unwrap();
        assert_eq!(v.len(), 3);
        assert_eq!(scegli_variante(&v, 720).unwrap().url, "https://cdn.it/s/mid/v.m3u8");
        assert_eq!(scegli_variante(&v, 0).unwrap().url, "https://cdn.it/s/hi/v.m3u8");
        assert_eq!(scegli_variante(&v, 240).unwrap().url, "https://cdn.it/s/low/v.m3u8");
        assert_eq!(scegli_audio(&a, Some("aud")).unwrap().url, "https://cdn.it/s/it/a.m3u8");
        assert!(hls_master("#EXTM3U\n#EXTINF:4,\na.ts\n", "https://x/").is_none());
    }

    #[test]
    fn playlist_hls_con_chiave_byterange_e_init() {
        let p = "#EXTM3U\n#EXT-X-TARGETDURATION:6\n#EXT-X-MEDIA-SEQUENCE:7\n#EXT-X-KEY:METHOD=AES-128,URI=\"k.bin\"\n#EXTINF:6.0,\nseg7.ts\n\
#EXT-X-KEY:METHOD=AES-128,URI=\"k2.bin\",IV=0x000102030405060708090a0b0c0d0e0f\n#EXTINF:4.5,\nseg8.ts\n#EXT-X-KEY:METHOD=NONE\n#EXTINF:1,\nseg9.ts\n#EXT-X-ENDLIST\n";
        let t = hls_media(p, "https://c.it/v/p.m3u8").unwrap();
        assert_eq!(t.ext, "ts");
        assert_eq!(t.segmenti.len(), 3);
        assert_eq!(t.segmenti[0].url, "https://c.it/v/seg7.ts");
        let k = t.segmenti[0].chiave.as_ref().unwrap();
        assert_eq!(k.url, "https://c.it/v/k.bin");
        assert_eq!(k.iv[15], 7);
        assert_eq!(t.segmenti[1].chiave.as_ref().unwrap().iv[1], 1);
        assert!(t.segmenti[2].chiave.is_none());
        assert!((t.durata() - 11.5).abs() < 1e-9);

        let p = "#EXTM3U\n#EXT-X-MAP:URI=\"f.mp4\",BYTERANGE=\"720@0\"\n#EXTINF:4,\n#EXT-X-BYTERANGE:1000@720\nf.mp4\n#EXTINF:4,\n#EXT-X-BYTERANGE:500\nf.mp4\n#EXT-X-ENDLIST\n";
        let t = hls_media(p, "https://c.it/p.m3u8").unwrap();
        assert_eq!(t.ext, "mp4");
        assert_eq!(t.init.as_ref().unwrap().range, Some((0, 719)));
        assert_eq!(t.segmenti[0].range, Some((720, 1719)));
        assert_eq!(t.segmenti[1].range, Some((1720, 2219)));
    }

    #[test]
    fn hls_che_va_a_yt_dlp() {
        assert_eq!(hls_media("#EXTM3U\n#EXTINF:4,\na.ts\n", "https://x/").unwrap_err(), "è una diretta");
        assert!(hls_media("#EXTM3U\n#EXT-X-KEY:METHOD=SAMPLE-AES,URI=\"skd://x\"\n#EXTINF:4,\na.ts\n#EXT-X-ENDLIST\n", "https://x/").unwrap_err().contains("SAMPLE-AES"));
    }

    #[test]
    fn decifra_aes128() {
        use aes::cipher::{block_padding::Pkcs7, BlockModeEncrypt, KeyIvInit};
        let k = [7u8; 16];
        let iv = [9u8; 16];
        let chiaro = b"segmento di prova lungo quanto basta".to_vec();
        let mut buf = vec![0u8; 64];
        buf[..chiaro.len()].copy_from_slice(&chiaro);
        let c = cbc::Encryptor::<aes::Aes128>::new(&k.into(), &iv.into()).encrypt_padded::<Pkcs7>(&mut buf, chiaro.len()).unwrap().to_vec();
        assert_eq!(decifra(c, &k, &iv).unwrap(), chiaro);
    }

    #[test]
    fn durate_e_modelli_dash() {
        assert_eq!(durata_iso("PT1H2M3.5S"), Some(3723.5));
        assert_eq!(durata_iso("PT0.5S"), Some(0.5));
        assert_eq!(durata_iso("P1DT1S"), Some(86401.0));
        assert_eq!(sostituisci("v_$RepresentationID$_$Number%05d$.m4s", "720p", 42, 0, 0), "v_720p_00042.m4s");
        assert_eq!(sostituisci("$Time$-$Bandwidth$-$$.m4s", "", 0, 900, 1234), "1234-900-$.m4s");
    }

    /// Manifesti rovinati o fatti apposta: niente panic e niente memoria che esplode.
    #[test]
    fn manifesti_assurdi_non_fanno_cadere_cedro() {
        // Un IV con una lettera accentata spezzava il taglio a due a due.
        assert_eq!(esadecimale("0xé0000000000000000000000000000"), None);
        assert_eq!(esadecimale("0x1"), Some([0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]));
        let hls = "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"k\",IV=0xàèìòù\n#EXTINF:1,\na.ts\n#EXT-X-BYTERANGE:18446744073709551615@18446744073709551615\n#EXTINF:1,\nb.ts\n#EXT-X-ENDLIST\n";
        assert!(hls_media(hls, "https://x.it/").is_err());
        // Una larghezza enorme nel modello: al massimo 32 cifre.
        assert_eq!(sostituisci("$Number%0999999999d$", "", 7, 0, 0).len(), 32);
        // Tanti S che da soli stanno sotto il limite, insieme no.
        let mut s = String::new();
        for _ in 0..15 {
            s += r#"<S d="1" r="9999"/>"#;
        }
        let mpd = format!(r#"<MPD type="static" mediaPresentationDuration="PT9S"><Period><AdaptationSet contentType="video"><Representation id="1" bandwidth="1" height="480"><SegmentTemplate media="s$Number$.mp4"><SegmentTimeline>{s}</SegmentTimeline></SegmentTemplate></Representation></AdaptationSet></Period></MPD>"#);
        assert!(dash(&mpd, "https://x.it/m.mpd", 0, false).is_ok());
        let mpd = mpd.replace("r=\"9999\"", "r=\"99999\"");
        assert!(dash(&mpd, "https://x.it/m.mpd", 0, false).is_err());
        // Numeri e tempi al limite dei 64 bit: si va avanti senza traboccare.
        let mpd = r#"<MPD type="static" mediaPresentationDuration="PT9S"><Period><AdaptationSet contentType="video"><Representation id="1" height="480"><SegmentTemplate media="s$Number$.mp4" duration="4" startNumber="18446744073709551615"/></Representation></AdaptationSet></Period></MPD>"#;
        assert_eq!(dash(mpd, "https://x.it/m.mpd", 0, false).unwrap().video.unwrap().segmenti.len(), 3);
        let mpd = r#"<MPD type="static" mediaPresentationDuration="PT9S"><Period><AdaptationSet contentType="video"><Representation id="1" height="480"><SegmentTemplate media="s$Time$.mp4" startNumber="18446744073709551615"><SegmentTimeline><S t="18446744073709551610" d="18446744073709551615" r="2"/></SegmentTimeline></SegmentTemplate></Representation></AdaptationSet></Period></MPD>"#;
        assert_eq!(dash(mpd, "https://x.it/m.mpd", 0, false).unwrap().video.unwrap().segmenti.len(), 3);
        let hls = "#EXTM3U\n#EXT-X-MEDIA-SEQUENCE:18446744073709551615\n#EXTINF:1,\na.ts\n#EXTINF:1,\nb.ts\n#EXT-X-ENDLIST\n";
        assert_eq!(hls_media(hls, "https://x.it/").unwrap().segmenti.len(), 2);
    }

    #[test]
    fn dash_con_modello_e_linea_del_tempo() {
        let mpd = r#"<?xml version="1.0"?>
<MPD xmlns="urn:mpeg:dash:schema:mpd:2011" type="static" mediaPresentationDuration="PT10S">
 <BaseURL>https://cdn.it/f/</BaseURL>
 <Period>
  <AdaptationSet mimeType="video/mp4">
   <SegmentTemplate timescale="1000" initialization="$RepresentationID$/init.mp4" media="$RepresentationID$/$Number$.m4s" startNumber="1">
    <SegmentTimeline><S t="0" d="4000" r="1"/><S d="2000"/></SegmentTimeline>
   </SegmentTemplate>
   <Representation id="v360" bandwidth="500000" height="360"/>
   <Representation id="v1080" bandwidth="4000000" height="1080"/>
  </AdaptationSet>
  <AdaptationSet mimeType="audio/mp4" lang="en">
   <Representation id="a1" bandwidth="128000"><BaseURL>audio_en.mp4</BaseURL><SegmentBase indexRange="0-100"/></Representation>
  </AdaptationSet>
  <AdaptationSet mimeType="audio/mp4" lang="it">
   <Representation id="a2" bandwidth="64000"><BaseURL>audio_it.mp4</BaseURL></Representation>
  </AdaptationSet>
 </Period>
</MPD>"#;
        let d = dash(mpd, "https://sito.it/v/manifest.mpd", 720, false).unwrap();
        let v = d.video.unwrap();
        assert_eq!(v.init.unwrap().url, "https://cdn.it/f/v360/init.mp4");
        assert_eq!(v.segmenti.iter().map(|s| s.url.as_str()).collect::<Vec<_>>(), ["https://cdn.it/f/v360/1.m4s", "https://cdn.it/f/v360/2.m4s", "https://cdn.it/f/v360/3.m4s"]);
        let a = d.audio.unwrap();
        assert_eq!(a.file_unico(), Some("https://cdn.it/f/audio_it.mp4"));
        assert_eq!(d.durata, 10.0);
        let d = dash(mpd, "https://sito.it/v/manifest.mpd", 0, true).unwrap();
        assert!(d.video.is_none() && d.audio.is_some());
    }

    #[test]
    fn dash_con_durata_fissa_e_drm() {
        let mpd = r#"<MPD type="static" mediaPresentationDuration="PT9S"><Period><AdaptationSet contentType="video"><Representation id="1" bandwidth="1" height="480"><SegmentTemplate media="s$Number$.mp4" duration="4" startNumber="0"/></Representation></AdaptationSet></Period></MPD>"#;
        let d = dash(mpd, "https://x.it/a/m.mpd", 0, false).unwrap();
        assert_eq!(d.video.unwrap().segmenti.iter().map(|s| s.url.as_str()).collect::<Vec<_>>(), ["https://x.it/a/s0.mp4", "https://x.it/a/s1.mp4", "https://x.it/a/s2.mp4"]);
        let drm = r#"<MPD type="static"><Period><AdaptationSet><ContentProtection schemeIdUri="x"/></AdaptationSet></Period></MPD>"#;
        assert!(dash(drm, "https://x/", 0, false).unwrap_err().contains("DRM"));
        assert!(dash(r#"<MPD type="dynamic"><Period/></MPD>"#, "https://x/", 0, false).unwrap_err().contains("diretta"));
    }

    /// Un flusso HLS cifrato servito in locale: segmenti in parallelo, decifrati e scritti in ordine.
    #[test]
    fn scarica_segmenti_in_ordine_e_decifrati() {
        use aes::cipher::{block_padding::Pkcs7, BlockModeEncrypt, KeyIvInit};
        use std::io::BufRead;
        let k = [3u8; 16];
        let pezzi: Vec<Vec<u8>> = (0..40u8).map(|i| vec![i; 1000 + i as usize * 37]).collect();
        let mut file: HashMap<String, Vec<u8>> = HashMap::new();
        file.insert("/k.bin".into(), k.to_vec());
        let mut playlist = String::from("#EXTM3U\n#EXT-X-MEDIA-SEQUENCE:0\n#EXT-X-KEY:METHOD=AES-128,URI=\"k.bin\"\n");
        for (i, p) in pezzi.iter().enumerate() {
            let mut iv = [0u8; 16];
            iv[15] = i as u8;
            let mut buf = vec![0u8; p.len() + 16];
            buf[..p.len()].copy_from_slice(p);
            let c = cbc::Encryptor::<aes::Aes128>::new(&k.into(), &iv.into()).encrypt_padded::<Pkcs7>(&mut buf, p.len()).unwrap().to_vec();
            file.insert(format!("/s{i}.ts"), c);
            playlist.push_str(&format!("#EXTINF:2,\ns{i}.ts\n"));
        }
        playlist.push_str("#EXT-X-ENDLIST\n");
        let file = std::sync::Arc::new(file);
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}/p.m3u8", l.local_addr().unwrap());
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                let file = file.clone();
                std::thread::spawn(move || {
                    let mut s = s;
                    loop {
                        let mut r = std::io::BufReader::new(s.try_clone().unwrap());
                        let mut riga = String::new();
                        if r.read_line(&mut riga).unwrap_or(0) == 0 {
                            return;
                        }
                        loop {
                            let mut h = String::new();
                            if r.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
                                break;
                            }
                        }
                        let path = riga.split_whitespace().nth(1).unwrap_or("").to_string();
                        let corpo = file.get(&path).cloned().unwrap_or_default();
                        let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", corpo.len()).as_bytes());
                        let _ = s.write_all(&corpo);
                    }
                });
            }
        });
        let t = hls_media(&playlist, &base).unwrap();
        let dir = std::env::temp_dir().join(format!("cedro-hls-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let out = dir.join("v.ts");
        let mut eventi = Vec::new();
        let mut emit = |e: Event| eventi.push(e);
        let mut barra = Barra { emit: &mut emit, index: 0, total: 1, da: 0.0, a: 100.0, inizio: Instant::now(), ultimo: Instant::now() };
        segmenti(&t, &out, &AtomicBool::new(false), &mut barra).unwrap();
        assert_eq!(std::fs::read(&out).unwrap(), pezzi.concat());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Prova vera su un link dato (`CEDRO_PROVA_FLUSSO`): scarica, unisce e stampa i passi.
    #[test]
    #[ignore]
    fn flusso_vero() {
        let url = std::env::var("CEDRO_PROVA_FLUSSO").unwrap();
        let dest = std::env::temp_dir().join("cedro-flusso-vero");
        let _ = std::fs::remove_dir_all(&dest);
        let mut r = Request::new(vec![url.clone()], std::env::var("CEDRO_PROVA_AUDIO").is_ok(), dest.clone());
        r.quality = 720;
        let t = Instant::now();
        let mut emit = |e: Event| match e {
            Event::Progress { .. } => {}
            e => eprintln!("{e:?}"),
        };
        let got = scarica(&r, &url, tipo(&url).unwrap(), None, 0, 1, &mut emit, &AtomicBool::new(false)).unwrap();
        for f in &got {
            eprintln!("{} · {} MB in {:.1} s", f.display(), std::fs::metadata(f).unwrap().len() / 1_000_000, t.elapsed().as_secs_f64());
        }
    }
}
