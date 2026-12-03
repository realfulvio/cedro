//! Registrazioni GoToWebinar (register.gotowebinar.com/recording/…). yt-dlp non le conosce: la
//! pagina è un'app che, dopo il modulo «nome, cognome, email», chiede al servizio di GoTo
//! l'indirizzo del video (un file o un flusso sul loro CDN). Qui si fa lo stesso giro, con i dati
//! che l'utente ha scritto nel pannello; poi il video lo scarica il motore nativo di Cedro.

use std::time::Duration;

/// Le API pubbliche che usa la pagina di registrazione (config.js di register.gotowebinar.com).
const BROKER: &str = "https://globalattspa.gotowebinar.com/api";
const ASSETS: &str = "https://api-registrationservice.services.goto.com/registrationservice/api";

/// Che link GoToWebinar è.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Link {
    /// `/recording/{chiave}`: la registrazione «on demand», chiede nome, cognome ed email.
    Registrazione(String),
    /// Il link dell'email di follow-up: chi si è già registrato, riconosciuto dall'email.
    PerEmail { webinar: String, email: String, ricorrenza: Option<String> },
    /// Il link dell'email con anche la chiave dell'iscritto: nessun modulo.
    Iscritto { webinar: String, iscritto: String, ricorrenza: Option<String> },
}

/// Chi apre la registrazione: quello che l'organizzatore chiede nel modulo.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Identita {
    pub nome: String,
    pub cognome: String,
    pub email: String,
}

impl Identita {
    pub fn dalle_impostazioni() -> Identita {
        let s = crate::settings::read_settings();
        Identita { nome: s.webinar_nome, cognome: s.webinar_cognome, email: s.webinar_email }
    }

    fn completa(&self) -> bool {
        let e = self.email.trim();
        let (utente, dominio) = e.split_once('@').unwrap_or(("", ""));
        !self.nome.trim().is_empty() && !self.cognome.trim().is_empty() && !utente.is_empty() && dominio.contains('.') && !e.contains(char::is_whitespace)
    }
}

/// Dove sta il video, e come si chiama.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Video {
    pub url: String,
    pub titolo: String,
}

pub(super) const SERVONO_DATI: &str = "GoToWebinar chiede nome, cognome ed email per aprire la registrazione: scrivili nel pannello a destra, in «Registrazioni GoToWebinar», e riprova";

fn chiave(s: &str) -> Option<String> {
    let s = s.trim();
    (!s.is_empty() && s.len() <= 30 && s.chars().all(|c| c.is_ascii_digit())).then(|| s.to_string())
}

fn decodifica(s: &str) -> String {
    let b = s.replace('+', " ");
    let b = b.as_bytes();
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

/// Riconosce un link GoToWebinar di una registrazione (nessuna richiesta).
pub(super) fn link(url: &str) -> Option<Link> {
    let t = url.trim();
    let rest = t.strip_prefix("https://").or_else(|| t.strip_prefix("http://"))?;
    let (host, dopo) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    let host = host.rsplit('@').next()?.split(':').next()?.to_ascii_lowercase();
    if !(host == "gotowebinar.com" || host.ends_with(".gotowebinar.com")) {
        return None;
    }
    // L'app usa percorsi veri, ma qualche link vecchio li ha dopo «#».
    let dopo = dopo.trim_start_matches('/').trim_start_matches('#').trim_start_matches('/');
    let (percorso, query) = dopo.split_once('?').map(|(p, q)| (p, q.split('#').next().unwrap_or(""))).unwrap_or((dopo.split('#').next().unwrap_or(""), ""));
    let parti: Vec<&str> = percorso.split('/').filter(|p| !p.is_empty()).collect();
    let q = |nome: &str| query.split('&').filter_map(|kv| kv.split_once('=')).find(|(k, _)| k.eq_ignore_ascii_case(nome)).map(|(_, v)| decodifica(v)).filter(|v| !v.trim().is_empty());
    match parti.as_slice() {
        ["recording", "recordingView"] => {
            let webinar = chiave(&q("webinarKey")?)?;
            let ricorrenza = q("recurrenceKey").and_then(|k| chiave(&k));
            match q("registrantKey").and_then(|k| chiave(&k)) {
                Some(iscritto) => Some(Link::Iscritto { webinar, iscritto, ricorrenza }),
                None => Some(Link::PerEmail { webinar, email: q("registrantEmail")?, ricorrenza }),
            }
        }
        ["recording", "viewRecording", webinar, _registrazione, email] => {
            let webinar = chiave(webinar)?;
            let ricorrenza = q("recurrenceKey").and_then(|k| chiave(&k));
            match q("registrantKey").and_then(|k| chiave(&k)) {
                Some(iscritto) => Some(Link::Iscritto { webinar, iscritto, ricorrenza }),
                None => Some(Link::PerEmail { webinar, email: decodifica(email), ricorrenza }),
            }
        }
        ["recording", k] => chiave(k).map(Link::Registrazione),
        _ => None,
    }
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(60))
        .user_agent(&format!("cedro/{}", crate::update::CURRENT))
        .build()
}

fn json(r: Result<ureq::Response, ureq::Error>, cosa: &str) -> Result<serde_json::Value, String> {
    let resp = match r {
        Ok(r) => r,
        // 409: già registrati con questa email; la risposta ha comunque la chiave dell'iscritto.
        Err(ureq::Error::Status(409, r)) => r,
        Err(ureq::Error::Status(404, _)) => return Err("La registrazione GoToWebinar non esiste più (o il link è sbagliato)".into()),
        Err(ureq::Error::Status(code, r)) => {
            let testo = r.into_string().unwrap_or_default();
            let motivo = serde_json::from_str::<serde_json::Value>(&testo).ok().and_then(|v| v.get("description").and_then(|d| d.as_str()).map(str::to_string));
            return Err(match motivo {
                Some(m) => format!("GoToWebinar ha rifiutato {cosa} ({code}): {m}"),
                None => format!("GoToWebinar ha rifiutato {cosa} (errore {code})"),
            });
        }
        Err(e) => return Err(format!("Non riesco a raggiungere GoToWebinar: {e}")),
    };
    let testo = resp.into_string().map_err(|e| format!("GoToWebinar ha risposto male: {e}"))?;
    serde_json::from_str(&testo).map_err(|_| format!("GoToWebinar ha risposto in un modo che non conosco ({cosa})"))
}

fn testo(v: &serde_json::Value, chiavi: &[&str]) -> Option<String> {
    chiavi.iter().find_map(|k| match v.get(*k)? {
        serde_json::Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
        serde_json::Value::Number(n) => Some(n.to_string()),
        _ => None,
    })
}

/// Dalla risposta di `recordingAssets` (o della vecchia `recordings/{chiave}`) l'indirizzo del video.
pub(super) fn video_da(v: &serde_json::Value, ripiego: &str) -> Result<Video, String> {
    let url = testo(v, &["cdnLocation", "previewUrl", "s3Url", "downloadUrl", "url"]).filter(|u| u.starts_with("http"));
    let Some(url) = url else {
        if testo(v, &["archiveFileKey"]).is_some() {
            return Err("Questa registrazione GoToWebinar è nel vecchio lettore Brightcove: non so ancora scaricarla".into());
        }
        return Err("GoToWebinar non ha dato il video di questa registrazione (forse l'organizzatore l'ha tolta)".into());
    };
    let titolo = testo(v, &["recordingName", "name", "title", "subject", "webinarName", "webinarTitle"])
        .or_else(|| v.get("webinar").and_then(|w| testo(w, &["subject", "name", "title"])))
        .unwrap_or_else(|| ripiego.to_string());
    Ok(Video { url, titolo })
}

fn assets(webinar: &str, iscritto: &str, ricorrenza: Option<&str>, tipo: &str) -> Result<serde_json::Value, String> {
    let url = match ricorrenza {
        Some(r) => format!("{ASSETS}/v1/recurrences/{r}/webinars/{webinar}/registrants/{iscritto}/recordingAssets?type={tipo}&client=spa"),
        None => format!("{ASSETS}/v1/webinars/{webinar}/registrants/{iscritto}/recordingAssets?type={tipo}&client=spa"),
    };
    json(agent().get(&url).set("Accept", "application/json").call(), "la richiesta del video")
}

/// Il video con il titolo della registrazione (il nome del file che l'organizzatore ha caricato),
/// letto da un'altra API: se non risponde resta il titolo di ripiego.
fn con_titolo(a: serde_json::Value, webinar: &str, iscritto: &str, ripiego: &str) -> Result<Video, String> {
    let mut v = video_da(&a, ripiego)?;
    if v.titolo == ripiego {
        let reg = testo(&a, &["recordingKey"]).and_then(|k| chiave(&k)).unwrap_or_else(|| webinar.to_string());
        let url = format!("{BROKER}/V2/webinars/{webinar}/registrants/{iscritto}/recordings/{reg}");
        if let Some(t) = json(agent().get(&url).set("Accept", "application/json").call(), "il titolo").ok().and_then(|j| testo(&j, &["title", "name"])) {
            v.titolo = titolo_pulito(&t);
        }
    }
    Ok(v)
}

/// «Corso GDPR.mp4» → «Corso GDPR».
fn titolo_pulito(t: &str) -> String {
    let t = t.trim();
    match t.rsplit_once('.') {
        Some((nome, ext)) if !nome.trim().is_empty() && matches!(ext.to_ascii_lowercase().as_str(), "mp4" | "m4v" | "mov" | "wmv" | "webm" | "mkv" | "avi") => nome.trim().to_string(),
        _ => t.to_string(),
    }
}

fn email_in_url(email: &str) -> String {
    email.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Dal link della pagina all'indirizzo del video. Per le registrazioni «on demand» manda
/// all'organizzatore nome, cognome ed email (come il modulo della pagina): senza, si ferma prima.
pub(super) fn risolvi(l: &Link, chi: &Identita) -> Result<Video, String> {
    match l {
        Link::Registrazione(k) => {
            let stato = json(agent().get(&format!("{BROKER}/V2/recordings/{k}")).set("Accept", "application/json").call(), "il link")?;
            if stato.get("assetEnabled").and_then(|b| b.as_bool()) == Some(false) {
                return Err("L'organizzatore ha disattivato questa registrazione GoToWebinar".into());
            }
            let webinar = testo(&stato, &["offlineWebinarKey"]).and_then(|w| chiave(&w)).unwrap_or_else(|| k.clone());
            if !chi.completa() {
                return Err(SERVONO_DATI.into());
            }
            let corpo = serde_json::json!({ "firstName": chi.nome.trim(), "lastName": chi.cognome.trim(), "email": chi.email.trim() }).to_string();
            let iscr = json(agent().post(&format!("{BROKER}/recordings/{webinar}/registrants")).set("Content-Type", "application/json").set("Accept", "application/json").send_string(&corpo), "la registrazione")?;
            let iscritto = testo(&iscr, &["registrantKey"]).ok_or("GoToWebinar non ha accettato la registrazione")?;
            con_titolo(assets(&webinar, &iscritto, None, "OFFLINEWEBINAR")?, &webinar, &iscritto, &format!("Webinar {k}"))
        }
        Link::PerEmail { webinar, email, ricorrenza } => {
            let iscr = json(agent().get(&format!("{BROKER}/V2/webinars/{webinar}/registrants?email={}", email_in_url(email))).set("Accept", "application/json").call(), "il link")?;
            let iscritto = testo(&iscr, &["registrantKey"]).ok_or("GoToWebinar non trova l'iscrizione di questo link")?;
            con_titolo(assets(webinar, &iscritto, ricorrenza.as_deref(), "REGISTRATION")?, webinar, &iscritto, &format!("Webinar {webinar}"))
        }
        Link::Iscritto { webinar, iscritto, ricorrenza } => con_titolo(assets(webinar, iscritto, ricorrenza.as_deref(), "REGISTRATION")?, webinar, iscritto, &format!("Webinar {webinar}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn riconosce_i_link() {
        assert_eq!(link("https://register.gotowebinar.com/recording/4084886197783011336"), Some(Link::Registrazione("4084886197783011336".into())));
        assert_eq!(link("https://register.gotowebinar.com/recording/4084886197783011336?source=mail"), Some(Link::Registrazione("4084886197783011336".into())));
        assert_eq!(link("https://attendee.gotowebinar.com/recording/123456"), Some(Link::Registrazione("123456".into())));
        assert_eq!(link("https://register.gotowebinar.com/#/recording/123456"), Some(Link::Registrazione("123456".into())));
        assert_eq!(
            link("https://register.gotowebinar.com/recording/viewRecording/111/222/mario.rossi%40esempio.it"),
            Some(Link::PerEmail { webinar: "111".into(), email: "mario.rossi@esempio.it".into(), ricorrenza: None })
        );
        assert_eq!(
            link("https://register.gotowebinar.com/recording/recordingView?webinarKey=111&registrantEmail=a%2Bb%40x.it&recordingKey=9&recurrenceKey=5"),
            Some(Link::PerEmail { webinar: "111".into(), email: "a+b@x.it".into(), ricorrenza: Some("5".into()) })
        );
        assert_eq!(
            link("https://register.gotowebinar.com/recording/recordingView?webinarKey=111&registrantKey=333&registrantEmail=x%40y.it"),
            Some(Link::Iscritto { webinar: "111".into(), iscritto: "333".into(), ricorrenza: None })
        );
        assert_eq!(link("https://register.gotowebinar.com/register/4084886197783011336"), None);
        assert_eq!(link("https://register.gotowebinar.com/recording/abc"), None);
        assert_eq!(link("https://gotowebinar.com.evil.it/recording/123"), None);
        assert_eq!(link("https://www.youtube.com/watch?v=x"), None);
    }

    #[test]
    fn titolo_senza_estensione() {
        assert_eq!(titolo_pulito("Videocorso GDPR 679/2016 - La Necessità.mp4"), "Videocorso GDPR 679/2016 - La Necessità");
        assert_eq!(titolo_pulito("Corso v2.0"), "Corso v2.0");
    }

    #[test]
    fn dati_completi() {
        let mut chi = Identita { nome: "Mario".into(), cognome: "Rossi".into(), email: "mario@esempio.it".into() };
        assert!(chi.completa());
        chi.email = "mario".into();
        assert!(!chi.completa());
        chi.email = "mario@esempio".into();
        assert!(!chi.completa());
        assert!(!Identita::default().completa());
    }

    #[test]
    fn legge_la_risposta_del_video() {
        let v: serde_json::Value = serde_json::from_str(r#"{"recordingKey":"9","cdnLocation":"https://cdn.example/rec/abc.mp4","chapters":[]}"#).unwrap();
        assert_eq!(video_da(&v, "Webinar 1").unwrap(), Video { url: "https://cdn.example/rec/abc.mp4".into(), titolo: "Webinar 1".into() });
        let v: serde_json::Value = serde_json::from_str(r#"{"cdnLocation":"https://cdn.example/hls/master.m3u8","name":"Corso sicurezza"}"#).unwrap();
        assert_eq!(video_da(&v, "x").unwrap().titolo, "Corso sicurezza");
        let v: serde_json::Value = serde_json::from_str(r#"{"type":"OFFLINE","archiveFileKey":"77"}"#).unwrap();
        assert!(video_da(&v, "x").unwrap_err().contains("Brightcove"));
        let v: serde_json::Value = serde_json::from_str(r#"{}"#).unwrap();
        assert!(video_da(&v, "x").is_err());
    }

    #[test]
    fn senza_dati_non_manda_niente_all_organizzatore() {
        // Solo la lettura dello stato della registrazione; il modulo non parte.
        let err = risolvi(&Link::Registrazione("4084886197783011336".into()), &Identita::default()).unwrap_err();
        assert!(err == SERVONO_DATI || err.contains("raggiungere"), "{err}");
    }
}

#[cfg(test)]
mod prova_vera {
    use super::*;

    /// Prova a mano: `CEDRO_GTW_URL=… CEDRO_GTW_NOME=… CEDRO_GTW_COGNOME=… CEDRO_GTW_EMAIL=… cargo test --lib gotowebinar_vero -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn gotowebinar_vero() {
        let v = |k: &str| std::env::var(k).unwrap_or_default();
        let l = link(&v("CEDRO_GTW_URL")).expect("link GoToWebinar");
        let chi = Identita { nome: v("CEDRO_GTW_NOME"), cognome: v("CEDRO_GTW_COGNOME"), email: v("CEDRO_GTW_EMAIL") };
        let video = risolvi(&l, &chi).unwrap();
        println!("TITOLO {}\nURL {}", video.titolo, video.url);
        // Poi lo scarica davvero, come fa il pannello, nella cartella CEDRO_GTW_DEST (se c'è).
        let Ok(dest) = std::env::var("CEDRO_GTW_DEST") else { return };
        let r = super::super::Request::new(vec![video.url.clone()], false, std::path::PathBuf::from(dest));
        let kind = super::super::nativo::tipo(&video.url).expect("link diretto");
        let files = super::super::nativo::scarica(&r, &video.url, kind, Some((&video.titolo, "GoToWebinar")), 0, 1, &mut |e| println!("{e:?}"), &std::sync::atomic::AtomicBool::new(false)).unwrap();
        for f in files {
            println!("FILE {} ({} byte)", f.display(), std::fs::metadata(&f).map(|m| m.len()).unwrap_or(0));
        }
    }
}
