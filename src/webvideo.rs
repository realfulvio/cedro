//! «Video dal web» in Rust puro, senza programmi esterni: un link diretto a un file audio o video, una pagina che lo
//! incorpora (`og:video`, `<video>`, `<source>`, JSON-LD) o una pagina di Internet Archive. Niente estrattori di
//! siti che cambiano ogni settimana: se il link non porta a un file che si può scaricare con una richiesta normale,
//! si dice chiaramente perché (YouTube, flussi HLS/DASH, video protetti).

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Cosa vuole l'utente da un link.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Want {
    /// Il video com'è.
    Video,
    /// Il video più piccolo che c'è (o ricompresso dopo lo scarico).
    Light,
    /// Solo l'audio (MP3).
    Audio,
}

/// Il file da scaricare, una volta capito il link.
#[derive(Clone, Debug, PartialEq)]
pub struct Media {
    pub url: String,
    pub title: String,
    /// Estensione senza punto (mp4, webm, mp3…).
    pub ext: String,
    pub size: Option<u64>,
    /// Vero se è già solo audio.
    pub audio: bool,
}

const AUDIO_EXT: &[&str] = &["mp3", "m4a", "aac", "ogg", "oga", "opus", "flac", "wav"];
const VIDEO_EXT: &[&str] = &["mp4", "webm", "mov", "mkv", "m4v", "avi", "ogv"];

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(60))
        .user_agent(&format!("cedro/{}", crate::update::CURRENT))
        .build()
}

/// Il primo link http(s) in un testo (quello che arriva da «Condividi» di un browser o dagli appunti).
pub fn find_url(text: &str) -> Option<String> {
    text.split_whitespace()
        .map(|w| w.trim_matches(|c: char| matches!(c, '<' | '>' | '"' | '\'' | ',' | ';' | '(' | ')')))
        .find(|w| crate::youtube::is_video_url(w))
        .map(str::to_string)
}

fn host_of(url: &str) -> String {
    let rest = url.split_once("://").map(|(_, r)| r).unwrap_or(url);
    let h = rest.split(['/', '?', '#']).next().unwrap_or("");
    h.rsplit('@').next().unwrap_or("").split(':').next().unwrap_or("").to_ascii_lowercase()
}

fn ext_of(url: &str) -> Option<String> {
    let path = url.split(['?', '#']).next()?;
    let name = path.rsplit('/').next()?;
    let ext = name.rsplit_once('.')?.1.to_ascii_lowercase();
    (AUDIO_EXT.contains(&ext.as_str()) || VIDEO_EXT.contains(&ext.as_str())).then_some(ext)
}

/// Un indirizzo (anche relativo) trovato in una pagina, reso assoluto rispetto alla pagina.
pub fn join(base: &str, link: &str) -> String {
    let link = link.trim().replace("&amp;", "&").replace("\\/", "/");
    if link.starts_with("http://") || link.starts_with("https://") {
        return link;
    }
    let (scheme, rest) = base.split_once("://").unwrap_or(("https", base));
    if let Some(l) = link.strip_prefix("//") {
        return format!("{scheme}://{l}");
    }
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if link.starts_with('/') {
        return format!("{scheme}://{host}{link}");
    }
    let dir = rest.split(['?', '#']).next().unwrap_or("");
    let dir = dir.rsplit_once('/').map(|(d, _)| d).unwrap_or(host);
    format!("{scheme}://{dir}/{link}")
}

fn clean_title(s: &str) -> String {
    let t: String = s.chars().map(|c| if c.is_control() || "/\\:*?\"<>|".contains(c) { ' ' } else { c }).collect();
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    let t: String = t.chars().take(80).collect();
    t.trim().trim_matches('.').to_string()
}

/// Il valore di `attr` (`content`, `src`…) del primo tag che contiene `marker`.
fn tag_attr(html: &str, marker: &str, attr: &str) -> Option<String> {
    let mut from = 0;
    while let Some(i) = html[from..].find(marker) {
        let at = from + i;
        let start = html[..at].rfind('<').unwrap_or(0);
        let end = html[at..].find('>').map(|e| at + e).unwrap_or(html.len());
        let tag = &html[start..end];
        for quote in ['"', '\''] {
            let key = format!("{attr}={quote}");
            if let Some(k) = tag.find(&key) {
                let v = &tag[k + key.len()..];
                if let Some(e) = v.find(quote) {
                    return Some(v[..e].to_string());
                }
            }
        }
        from = at + marker.len();
    }
    None
}

/// Cerca nella pagina il file multimediale: `og:video`, `<video src>`, `<source src>` e `contentUrl` (JSON-LD).
pub fn media_in_page(html: &str, page_url: &str) -> Option<Media> {
    let title = tag_attr(html, "property=\"og:title\"", "content")
        .or_else(|| html.find("<title>").and_then(|i| html[i + 7..].find("</title>").map(|e| html[i + 7..i + 7 + e].to_string())))
        .map(|t| clean_title(&t.replace("&amp;", "&").replace("&#39;", "'").replace("&quot;", "\"")))
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| host_of(page_url));
    let mut candidates: Vec<String> = Vec::new();
    for marker in ["property=\"og:video:secure_url\"", "property=\"og:video\"", "property=\"og:video:url\"", "name=\"twitter:player:stream\"", "property=\"og:audio\""] {
        candidates.extend(tag_attr(html, marker, "content"));
    }
    for tag in ["<video", "<source", "<audio"] {
        let mut from = 0;
        while let Some(i) = html[from..].find(tag) {
            let at = from + i;
            // Un tag mai chiuso (pagina tagliata) arriva fino in fondo, senza uscire dal testo.
            let end = html[at..].find('>').map_or(html.len(), |e| at + e + 1);
            if let Some(v) = tag_attr(&html[at..end], tag, "src") {
                candidates.push(v);
            }
            from = at + tag.len();
        }
    }
    if let Some(i) = html.find("\"contentUrl\"") {
        let rest = &html[i + 12..];
        if let Some(q) = rest.find('"') {
            let r = &rest[q + 1..];
            if let Some(e) = r.find('"') {
                candidates.push(r[..e].to_string());
            }
        }
    }
    for c in candidates {
        let url = join(page_url, &c);
        if let Some(ext) = ext_of(&url) {
            let audio = AUDIO_EXT.contains(&ext.as_str());
            return Some(Media { url, title, ext, size: None, audio });
        }
    }
    None
}

/// Internet Archive: dalla pagina `archive.org/details/<id>` sceglie il file giusto tra quelli dell'oggetto.
pub fn archive_media(meta: &serde_json::Value, id: &str, want: Want) -> Option<Media> {
    let files = meta["files"].as_array()?;
    let title = clean_title(meta["metadata"]["title"].as_str().unwrap_or(id));
    let size = |f: &serde_json::Value| f["size"].as_str().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
    let name = |f: &serde_json::Value| f["name"].as_str().unwrap_or("").to_string();
    let original = |f: &serde_json::Value| f["source"].as_str() == Some("original");
    let pick = |exts: &[&str], smallest: bool| {
        let mut v: Vec<&serde_json::Value> = files
            .iter()
            .filter(|f| {
                let n = name(f).to_ascii_lowercase();
                exts.iter().any(|e| n.ends_with(&format!(".{e}"))) && !n.contains("_thumb") && !n.ends_with("_itemimage.jpg") && size(f) > 0
            })
            .collect();
        if smallest {
            v.sort_by_key(|f| size(f));
        } else {
            // Il migliore: l'originale se è un formato che si legge, altrimenti il più grande.
            v.sort_by_key(|f| (!original(f), std::cmp::Reverse(size(f))));
        }
        v.first().map(|f| (name(f), size(f)))
    };
    let (file, bytes, audio) = match want {
        Want::Audio => pick(&["mp3", "m4a", "ogg", "flac", "opus"], false).map(|(n, s)| (n, s, true)).or_else(|| pick(&["mp4", "m4v", "webm", "ogv"], true).map(|(n, s)| (n, s, false)))?,
        Want::Light => pick(&["mp4", "m4v", "webm", "ogv"], true).map(|(n, s)| (n, s, false))?,
        Want::Video => pick(&["mp4", "m4v", "webm", "mkv", "mov", "ogv"], false).map(|(n, s)| (n, s, false)).or_else(|| pick(&["mp3", "m4a", "ogg", "flac"], false).map(|(n, s)| (n, s, true)))?,
    };
    let ext = file.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    let encoded: String = file.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~/".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    Some(Media { url: format!("https://archive.org/download/{id}/{encoded}"), title, ext, size: Some(bytes), audio })
}

/// Facebook (anche `fb.watch` e `fb.com`).
fn is_facebook(url: &str) -> bool {
    let h = host_of(url);
    let is = |d: &str| h == d || h.ends_with(&format!(".{d}"));
    is("facebook.com") || is("fb.watch") || is("fb.com")
}

/// Il numero del video in un link Facebook: `/reel/ID`, `/videos/…/ID`, `watch/?v=ID`, `video.php?v=ID`.
fn facebook_id(url: &str) -> Option<String> {
    let num = |s: &str| -> Option<String> {
        let d: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
        (d.len() >= 6).then_some(d)
    };
    if let Some(q) = url.split_once('?').map(|(_, q)| q) {
        for kv in q.split(['&', '#']) {
            if let Some(v) = kv.strip_prefix("v=") {
                if let Some(id) = num(v) {
                    return Some(id);
                }
            }
        }
    }
    let path = url.split(['?', '#']).next().unwrap_or("");
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    let at = parts.iter().position(|p| matches!(*p, "reel" | "reels" | "videos" | "watch"))?;
    parts[at + 1..].iter().rev().find_map(|p| num(p).filter(|d| d.len() == p.len()))
}

/// I file MP4 (video e audio insieme) che la pagina pubblica di un video Facebook dà al browser:
/// `browser_native_hd_url`/`browser_native_sd_url` (o i vecchi `playable_url*`). La pagina ha anche i video
/// suggeriti: si prende quello col numero del link, altrimenti il primo.
pub fn facebook_media(html: &str, page_url: &str, want: Want) -> Option<Media> {
    let mut found: Vec<(usize, bool, String)> = Vec::new();
    for (key, hd) in [("\"browser_native_hd_url\":\"", true), ("\"playable_url_quality_hd\":\"", true), ("\"browser_native_sd_url\":\"", false), ("\"playable_url\":\"", false)] {
        let mut from = 0;
        while let Some(i) = html[from..].find(key) {
            let start = from + i + key.len() - 1;
            from = start + 1;
            // La stringa JSON fino alle virgolette non precedute da «\» (dentro ci sono «\/» e «\u0025»).
            let b = html.as_bytes();
            let mut e = start + 1;
            while e < b.len() && b[e] != b'"' {
                e += if b[e] == b'\\' { 2 } else { 1 };
            }
            if e >= b.len() {
                break;
            }
            if let Ok(u) = serde_json::from_str::<String>(&html[start..=e]) {
                if u.starts_with("https://") {
                    found.push((start, hd, u));
                }
            }
        }
    }
    if found.is_empty() {
        return None;
    }
    let canonical = tag_attr(html, "rel=\"canonical\"", "href").or_else(|| tag_attr(html, "property=\"og:url\"", "content"));
    let id = facebook_id(page_url).or_else(|| canonical.as_deref().and_then(facebook_id));
    let near = |p: usize| match &id {
        Some(id) => {
            let quoted = format!("\"{id}\"");
            html.match_indices(&quoted).map(|(i, _)| i.abs_diff(p)).min().unwrap_or(usize::MAX)
        }
        None => p,
    };
    let best = found.iter().min_by_key(|(p, _, _)| (near(*p), *p))?.0;
    // Le due qualità dello stesso video stanno nello stesso pezzo di JSON.
    let group: Vec<&(usize, bool, String)> = found.iter().filter(|(p, _, _)| p.abs_diff(best) < 6000).collect();
    let pick = |hd: bool| group.iter().filter(|f| f.1 == hd).min_by_key(|f| f.0.abs_diff(best)).map(|f| f.2.clone());
    let url = match want {
        Want::Video => pick(true).or_else(|| pick(false)),
        Want::Light | Want::Audio => pick(false).or_else(|| pick(true)),
    }?;
    // og:title è «12K views · 300 reactions | testo del post | Autore»: resta il testo del post.
    let raw = decode_entities(&tag_attr(html, "property=\"og:title\"", "content").unwrap_or_default());
    let mut parts: Vec<&str> = raw.split(" | ").map(str::trim).filter(|p| !p.is_empty()).collect();
    if parts.len() > 1 && parts[0].contains('\u{b7}') {
        parts.remove(0);
    }
    if parts.len() > 1 && parts.last() == Some(&"Facebook") {
        parts.pop();
    }
    let title = parts.first().map(|t| clean_title(t)).filter(|t| !t.is_empty() && t != "Facebook").unwrap_or_else(|| format!("facebook-{}", id.unwrap_or_else(|| "video".into())));
    Some(Media { url, title, ext: "mp4".into(), size: None, audio: false })
}

/// Le entità HTML dei titoli (`&amp;`, `&#39;`, `&#xb7;`…).
fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest[..rest.len().min(12)].find(';') else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let ent = &rest[1..end];
        let ch = match ent {
            "amp" => Some('&'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "nbsp" => Some(' '),
            _ => ent
                .strip_prefix("#x")
                .or_else(|| ent.strip_prefix("#X"))
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| ent.strip_prefix('#').and_then(|d| d.parse().ok()))
                .and_then(char::from_u32)
                .map(|c| if c == '\u{a0}' { ' ' } else { c }),
        };
        match ch {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Perché non si può scaricare: i siti che servono flussi a pezzi o con chiavi che cambiano.
fn unsupported(url: &str) -> Option<&'static str> {
    let h = host_of(url);
    let is = |d: &str| h == d || h.ends_with(&format!(".{d}"));
    if is("youtube.com") || is("youtu.be") || is("youtube-nocookie.com") {
        Some("YouTube non è ancora supportato su Android.")
    } else if crate::youtube::is_stream_url(url) {
        Some("È un flusso a pezzi (HLS o DASH): lo scarica la versione di Cedro con YouTube, dal sito cedrolabs.app.")
    } else if is("netflix.com") || is("primevideo.com") || is("disneyplus.com") || is("raiplay.it") {
        Some("Questo sito usa video protetti: Cedro non li scarica.")
    } else {
        None
    }
}

/// Capisce cosa scaricare da `url` (rete: una o due richieste).
pub fn resolve(url: &str, want: Want) -> Result<Media, String> {
    if let Some(why) = unsupported(url) {
        return Err(why.into());
    }
    let h = host_of(url);
    if h == "archive.org" || h.ends_with(".archive.org") {
        let path = url.split(['?', '#']).next().unwrap_or("");
        let id = path.split("/details/").nth(1).or_else(|| path.split("/download/").nth(1)).and_then(|r| r.split('/').next()).filter(|i| !i.is_empty()).ok_or("Questo link di Internet Archive non porta a un oggetto.")?;
        let text = agent().get(&format!("https://archive.org/metadata/{id}")).call().map_err(|e| format!("Internet Archive non risponde: {e}"))?.into_string().map_err(|e| e.to_string())?;
        let meta: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        return archive_media(&meta, id, want).ok_or_else(|| "In questa pagina di Internet Archive non c'è un video o un audio da scaricare.".into());
    }
    if let Some(ext) = ext_of(url) {
        let title = clean_title(url.split(['?', '#']).next().unwrap_or("").rsplit('/').next().unwrap_or("").rsplit_once('.').map(|(n, _)| n).unwrap_or("video"));
        let audio = AUDIO_EXT.contains(&ext.as_str());
        return Ok(Media { url: url.to_string(), title: if title.is_empty() { "video".into() } else { title }, ext, size: None, audio });
    }
    // Facebook dal telefono manda alla pagina di accesso: la pagina «www» invece è pubblica.
    let facebook = is_facebook(url);
    let url = if facebook {
        let rest = url.split_once("://").map_or(url, |(_, r)| r);
        let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
        let host = if host_of(url).ends_with("facebook.com") { "www.facebook.com" } else { host };
        format!("https://{host}/{path}")
    } else {
        url.to_string()
    };
    let url = url.as_str();
    let (final_url, html) = match fetch_page(url)? {
        Pagina::File(m) => return Ok(m),
        Pagina::Html(f, h) => (f, h),
    };
    if facebook || is_facebook(&final_url) {
        if let Some(m) = facebook_media(&html, &final_url, want) {
            return Ok(m);
        }
        // Un link «Condividi» (/share/r/…, /share/v/…) o un accesso con `next=` che porta al video: un altro giro.
        if let Some(next) = facebook_next(&html, &final_url).filter(|n| n != url && n != &final_url) {
            if let Pagina::Html(f2, h2) = fetch_page(&next)? {
                if let Some(m) = facebook_media(&h2, &f2, want) {
                    return Ok(m);
                }
            }
        }
        if final_url.contains("/login") {
            return Err("Facebook chiede di accedere per questo video: Cedro scarica solo i video pubblici.".into());
        }
        return Err("Facebook non mostra questo video senza accesso (privato, di un gruppo chiuso o solo per gli amici): Cedro scarica solo i video pubblici.".into());
    }
    media_in_page(&html, url).ok_or_else(|| "In questa pagina non trovo un video o un audio da scaricare (se è un flusso a pezzi o protetto, Cedro non lo prende).".into())
}

enum Pagina {
    /// Il link porta dritto a un file audio o video.
    File(Media),
    /// L'indirizzo finale (dopo i rimandi) e la pagina.
    Html(String, String),
}

/// Legge una pagina seguendo i rimandi (i link «Condividi» dell'app, fb.watch…).
fn fetch_page(url: &str) -> Result<Pagina, String> {
    // Con «Accept: text/html» i siti danno la pagina vera (Facebook senza dà una pagina senza i video).
    let resp = agent()
        .get(url)
        .set("Accept", "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8")
        .set("Accept-Language", "it-IT,it;q=0.9,en;q=0.8")
        .call()
        .map_err(|e| format!("Il sito non risponde: {e}"))?;
    let final_url = resp.get_url().to_string();
    let ctype = resp.content_type().to_ascii_lowercase();
    if ctype.starts_with("video/") || ctype.starts_with("audio/") {
        let ext = match ctype.split(';').next().unwrap_or("") {
            "video/mp4" => "mp4",
            "video/webm" => "webm",
            "video/quicktime" => "mov",
            "audio/mpeg" => "mp3",
            "audio/mp4" | "audio/x-m4a" => "m4a",
            "audio/ogg" => "ogg",
            _ => "mp4",
        };
        return Ok(Pagina::File(Media { url: url.to_string(), title: host_of(url), ext: ext.into(), size: None, audio: ctype.starts_with("audio/") }));
    }
    // Il taglio a 3 MB può cadere a metà di un carattere, e non tutte le pagine sono in UTF-8.
    let mut raw = Vec::new();
    resp.into_reader().take(3_000_000).read_to_end(&mut raw).map_err(|_| "La pagina non si legge come testo.")?;
    Ok(Pagina::Html(final_url, String::from_utf8_lossy(&raw).into_owned()))
}

/// Dove andare se la pagina Facebook letta non ha il video: il `next=` di un rimando all'accesso o la pagina
/// canonica (`og:url`, `rel=canonical`) quando porta a un video con numero diverso da quello del link.
fn facebook_next(html: &str, final_url: &str) -> Option<String> {
    let www = |u: String| -> Option<String> {
        let rest = u.split_once("://")?.1;
        let (_, path) = rest.split_once('/').unwrap_or((rest, ""));
        (is_facebook(&u) && facebook_id(&u).is_some()).then(|| format!("https://www.facebook.com/{path}"))
    };
    if final_url.contains("/login") {
        let q = final_url.split_once('?')?.1;
        let next = q.split('&').find_map(|kv| kv.strip_prefix("next="))?;
        return www(percent_decode(next));
    }
    let canonical = tag_attr(html, "property=\"og:url\"", "content").or_else(|| tag_attr(html, "rel=\"canonical\"", "href"))?;
    let canonical = decode_entities(&canonical);
    (facebook_id(&canonical) != facebook_id(final_url)).then_some(())?;
    www(canonical)
}

/// `%2F` → `/` (gli indirizzi dentro `next=`).
fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() && s.is_char_boundary(i + 1) && s.is_char_boundary(i + 3) {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(if b[i] == b'+' { b' ' } else { b[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn unique(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let mut p = dir.join(format!("{stem}.{ext}"));
    let mut n = 2;
    while p.exists() {
        p = dir.join(format!("{stem}-{n}.{ext}"));
        n += 1;
    }
    p
}

/// Scarica `media` in `dir` (file `.part` poi rinominato); `progress` riceve 0..1 quando la dimensione si conosce.
pub fn download(media: &Media, dir: &Path, progress: &dyn Fn(f32), cancel: &AtomicBool) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("la cartella non è scrivibile: {e}"))?;
    let stem = if media.title.is_empty() { "video".to_string() } else { media.title.clone() };
    let dest = unique(dir, &stem, &media.ext);
    let part = dest.with_extension(format!("{}.part", media.ext));
    // Prima a blocchi con più connessioni insieme (come sul computer dalla 0.62): i siti di video danno poca banda
    // per connessione. Se il server non sa dare i pezzi o il file è piccolo, si scarica in fila come prima.
    let blocchi = crate::scarico::a_blocchi(
        &[media.url.clone()],
        &part,
        cancel,
        &mut |fatti, totale| progress((fatti as f32 / totale.max(1) as f32).min(1.0)),
        &mut |_| {},
    );
    match blocchi {
        Ok(crate::scarico::Esito::Fatto { .. }) => {
            std::fs::rename(&part, &dest).map_err(|e| e.to_string())?;
            return Ok(dest);
        }
        Ok(crate::scarico::Esito::NonAdatto) => {}
        Err(crate::scarico::Errore::Annullato) => {
            crate::scarico::scarta(&part);
            return Err("annullato".into());
        }
        Err(crate::scarico::Errore::Rete(e)) => {
            crate::scarico::scarta(&part);
            return Err(format!("scarico interrotto: {e}"));
        }
    }
    let resp = agent().get(&media.url).call().map_err(|e| format!("scarico non riuscito: {e}"))?;
    let total = resp.header("content-length").and_then(|v| v.parse::<u64>().ok()).or(media.size);
    let mut reader = resp.into_reader();
    let mut file = std::fs::File::create(&part).map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; 256 * 1024];
    let mut done = 0u64;
    let result = (|| loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("annullato".to_string());
        }
        let n = reader.read(&mut buf).map_err(|e| format!("scarico interrotto: {e}"))?;
        if n == 0 {
            return Ok(());
        }
        file.write_all(&buf[..n]).map_err(|e| format!("disco pieno o non scrivibile: {e}"))?;
        done += n as u64;
        if let Some(t) = total.filter(|t| *t > 0) {
            progress((done as f32 / t as f32).min(1.0));
        }
    })();
    drop(file);
    if let Err(e) = result {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    if done == 0 {
        let _ = std::fs::remove_file(&part);
        return Err("il sito ha risposto con un file vuoto".into());
    }
    std::fs::rename(&part, &dest).map_err(|e| e.to_string())?;
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_link_in_shared_text() {
        assert_eq!(find_url("Guarda qui https://example.com/v.mp4, bello").as_deref(), Some("https://example.com/v.mp4"));
        assert_eq!(find_url("niente"), None);
    }

    #[test]
    fn joins_relative_links() {
        assert_eq!(join("https://a.it/x/y.html", "/m/v.mp4"), "https://a.it/m/v.mp4");
        assert_eq!(join("https://a.it/x/y.html", "v.mp4"), "https://a.it/x/v.mp4");
        assert_eq!(join("https://a.it/x", "//cdn.b.it/v.webm?a=1&amp;b=2"), "https://cdn.b.it/v.webm?a=1&b=2");
    }

    #[test]
    fn page_with_og_video_and_title() {
        let html = r#"<html><head><meta property="og:title" content="Il mio &amp; video"><meta property="og:video" content="/media/clip.mp4"></head></html>"#;
        let m = media_in_page(html, "https://a.it/p/1").unwrap();
        assert_eq!((m.url.as_str(), m.title.as_str(), m.ext.as_str(), m.audio), ("https://a.it/media/clip.mp4", "Il mio & video", "mp4", false));
    }

    #[test]
    fn page_with_video_tag_and_json_ld() {
        let m = media_in_page(r#"<video controls><source src="a.webm" type="video/webm"></video>"#, "https://a.it/d/").unwrap();
        assert_eq!(m.url, "https://a.it/d/a.webm");
        let m = media_in_page(r#"<script>{"contentUrl":"https:\/\/c.it\/v.mp4"}</script>"#, "https://a.it/").unwrap();
        assert_eq!(m.url, "https://c.it/v.mp4");
        assert!(media_in_page("<p>niente</p>", "https://a.it/").is_none());
    }

    /// Una pagina tagliata dentro un tag `<source` (mai chiuso): niente panic.
    #[test]
    fn page_cut_inside_a_tag() {
        assert!(media_in_page("<p>x</p><video", "https://a.it/").is_none());
        let m = media_in_page(r#"<video><source src="b.mp4" type="vid"#, "https://a.it/").unwrap();
        assert_eq!(m.url, "https://a.it/b.mp4");
    }

    #[test]
    fn archive_picks_original_video_smallest_light_and_audio() {
        let meta = serde_json::json!({"metadata": {"title": "Prova"}, "files": [
            {"name": "prova.mp4", "source": "derivative", "size": "5000000"},
            {"name": "prova.512kb.mp4", "source": "derivative", "size": "1000000"},
            {"name": "prova.avi", "source": "original", "size": "90000000"},
            {"name": "prova.mp3", "source": "derivative", "size": "300000"},
        ]});
        assert_eq!(archive_media(&meta, "p1", Want::Video).unwrap().url, "https://archive.org/download/p1/prova.mp4");
        assert_eq!(archive_media(&meta, "p1", Want::Light).unwrap().url, "https://archive.org/download/p1/prova.512kb.mp4");
        let a = archive_media(&meta, "p1", Want::Audio).unwrap();
        assert!(a.audio && a.ext == "mp3");
    }

    #[test]
    fn facebook_ids_from_links() {
        assert_eq!(facebook_id("https://www.facebook.com/reel/1195289147628387/?mibextid=abc").as_deref(), Some("1195289147628387"));
        assert_eq!(facebook_id("https://www.facebook.com/watch/?v=1388064706077874").as_deref(), Some("1388064706077874"));
        assert_eq!(facebook_id("https://www.facebook.com/video.php?v=637842556329505&fref=nf").as_deref(), Some("637842556329505"));
        assert_eq!(facebook_id("https://www.facebook.com/beast/videos/titolo-del-video/1195289147628387/").as_deref(), Some("1195289147628387"));
        assert_eq!(facebook_id("https://www.facebook.com/share/r/1ABcdEfGh2/"), None);
        assert!(is_facebook("https://fb.watch/abc/") && is_facebook("https://m.facebook.com/x") && !is_facebook("https://notfacebook.com/"));
    }

    /// Pagina come quella vera (2026-12): il video del link, poi un suggerito; HD per «Video», SD per «leggero».
    #[test]
    fn facebook_picks_the_linked_video() {
        let html = r#"<meta property="og:title" content="9.9K views &#xb7; 339 reactions | Il gatto &#x201c;salta&#x201d; | Pagina"><script>
            {"id":"111111111","browser_native_sd_url":"https:\/\/v.fbcdn.net\/sug_sd.mp4?a=1","browser_native_hd_url":"https:\/\/v.fbcdn.net\/sug_hd.mp4"}
            {"browser_native_sd_url":"https:\/\/v.fbcdn.net\/sd.mp4?efg=x\u00253D&b=2","browser_native_hd_url":"https:\/\/v.fbcdn.net\/hd.mp4","videoId":"1195289147628387"}
            {"browser_native_hd_url":null}</script>"#;
        let m = facebook_media(html, "https://www.facebook.com/reel/1195289147628387", Want::Video).unwrap();
        assert_eq!((m.url.as_str(), m.title.as_str(), m.ext.as_str()), ("https://v.fbcdn.net/hd.mp4", "Il gatto \u{201c}salta\u{201d}", "mp4"));
        let m = facebook_media(html, "https://www.facebook.com/reel/1195289147628387", Want::Light).unwrap();
        assert_eq!(m.url, "https://v.fbcdn.net/sd.mp4?efg=x%3D&b=2");
        // Senza numero nel link (o pagina diversa) si prende il primo.
        assert_eq!(facebook_media(html, "https://www.facebook.com/share/v/x/", Want::Video).unwrap().url, "https://v.fbcdn.net/sug_hd.mp4");
        assert!(facebook_media("<p>accedi</p>", "https://www.facebook.com/reel/1", Want::Video).is_none());
        // Pagina tagliata a metà di un indirizzo: niente panic.
        assert!(facebook_media(r#""browser_native_hd_url":"https:\/\/v.fbc"#, "https://www.facebook.com/", Want::Video).is_none());
    }

    /// I link «Condividi» dell'app: pagina con la canonica del reel, oppure rimando all'accesso con `next=`.
    #[test]
    fn facebook_share_links_go_to_the_video() {
        let share = r#"<link rel="canonical" href="https://m.facebook.com/reel/1195289147628387/?s=x&amp;t=1"><p>niente video</p>"#;
        assert_eq!(facebook_next(share, "https://www.facebook.com/share/r/1BMf76tsxW/").as_deref(), Some("https://www.facebook.com/reel/1195289147628387/?s=x&t=1"));
        // Stessa pagina del link: nessun altro giro.
        assert_eq!(facebook_next(share, "https://www.facebook.com/reel/1195289147628387/"), None);
        let login = "https://www.facebook.com/login/?next=https%3A%2F%2Fwww.facebook.com%2Fwatch%2F%3Fv%3D1388064706077874%26ref%3Dsh";
        assert_eq!(facebook_next("", login).as_deref(), Some("https://www.facebook.com/watch/?v=1388064706077874&ref=sh"));
        // Un `next=` verso un altro sito o senza numero di video non si segue.
        assert_eq!(facebook_next("", "https://www.facebook.com/login/?next=https%3A%2F%2Fevil.example%2Freel%2F1234567"), None);
        assert_eq!(facebook_next("", "https://www.facebook.com/login/?next=https%3A%2F%2Fwww.facebook.com%2Fshare%2Fr%2Fabc"), None);
        assert_eq!(percent_decode("a%2Fb%zz%e2%82%ac+c%"), "a/b%zz\u{20ac} c%");
    }

    /// Prova vera in rete (`cargo test --lib facebook_real -- --ignored`): un reel e un post pubblici.
    #[test]
    #[ignore]
    fn facebook_real() {
        for link in ["https://www.facebook.com/reel/1195289147628387", "https://m.facebook.com/attn/posts/pfbid0j1Czf2gGDVqeQ8KiMLFm3pWN8GxsQmeRrVhimWDzMuKQoR8r4b1knNsejELmUgyhl"] {
            let m = resolve(link, Want::Video).unwrap_or_else(|e| panic!("{link}: {e}"));
            assert!(m.url.contains("fbcdn.net"), "{link}: {}", m.url);
            println!("{link} -> {} | {}", m.title, &m.url[..60]);
        }
    }

    #[test]
    fn entities_in_titles() {
        assert_eq!(decode_entities("a &amp; b &#39;c&#39; &#xb7; &#x1f44a; &bogus; & fine"), "a & b 'c' \u{b7} \u{1f44a} &bogus; & fine");
    }

    #[test]
    fn youtube_is_said_plainly() {
        assert!(resolve("https://youtu.be/abc", Want::Video).unwrap_err().contains("YouTube"));
    }
}
