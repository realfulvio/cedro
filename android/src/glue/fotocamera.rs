//! La fotocamera di «Foto per il quaderno»: segue a ogni giro del ciclo quello che vuole la schermata
//! (aperta, torcia, scatto) e lo chiede al ponte Java (`Fotocamera.java`, Camera2). I fotogrammi del mirino
//! arrivano già piccoli e dritti; lo scatto va in un file della cartella privata dell'app.
use super::*;
use jni::objects::JByteArray;

/// Quello che il ponte sta facendo adesso.
#[derive(Default)]
pub struct Camera {
    /// Il mirino è acceso (il ponte ha avuto «avvia»).
    pub aperta: bool,
    torcia: bool,
    /// Lo scatto in corso: il file dove va.
    scatto: Option<PathBuf>,
    /// Il permesso letto l'ultima volta (per accorgersi quando l'utente lo dà).
    permesso: Option<bool>,
    bloccata: bool,
    flash_letto: bool,
    /// Il permesso è stato chiesto: al ritorno dalla finestra di Android si rilegge.
    chiesto: bool,
    ultimo_controllo: Option<std::time::Instant>,
}

fn chiama_z(app: &AndroidApp, metodo: &str) -> bool {
    con_attivita(app, |env, a| env.call_method(a, metodo, "()Z", &[]).and_then(|v| v.z()).map_err(|e| jerr(env, e))).unwrap_or(false)
}

fn chiama_v(app: &AndroidApp, metodo: &str) {
    if let Err(e) = con_attivita(app, |env, a| env.call_method(a, metodo, "()V", &[]).map(|_| ()).map_err(|e| jerr(env, e))) {
        log::warn!("fotocamera {metodo}: {e}");
    }
}

fn chiama_s(app: &AndroidApp, metodo: &str) -> Option<String> {
    con_attivita(app, |env, a| {
        let o = env.call_method(a, metodo, "()Ljava/lang/String;", &[]).and_then(|v| v.l()).map_err(|e| jerr(env, e))?;
        Ok(stringa(env, o))
    })
    .ok()
    .flatten()
}

/// Il fotogramma nuovo del mirino: larghezza, altezza e RGBA (None se non è cambiato).
fn fotogramma(app: &AndroidApp) -> Option<(u32, u32, Vec<u8>)> {
    con_attivita(app, |env, a| {
        let o = env.call_method(a, "fotogramma", "()[B", &[]).and_then(|v| v.l()).map_err(|e| jerr(env, e))?;
        if o.is_null() {
            return Ok(None);
        }
        let arr = JByteArray::from(o);
        let b = env.convert_byte_array(&arr).map_err(|e| jerr(env, e))?;
        if b.len() < 8 {
            return Ok(None);
        }
        let w = u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
        let h = u32::from_be_bytes([b[4], b[5], b[6], b[7]]);
        if w == 0 || h == 0 || b.len() != 8 + (w * h * 4) as usize {
            return Ok(None);
        }
        Ok(Some((w, h, b[8..].to_vec())))
    })
    .ok()
    .flatten()
}

/// Un giro del ciclo: vero se la schermata va ridisegnata.
pub fn segui(app: &AndroidApp, ui: &mut App, c: &mut Camera, cartella: &Path) -> bool {
    let mut cambiato = false;
    if ui.camera_in_vista() {
        // Il permesso: subito all'apertura, poi ogni tanto (l'utente può darlo dalla finestra di Android).
        let ora = std::time::Instant::now();
        if c.permesso.is_none() || c.chiesto || c.ultimo_controllo.is_none_or(|t| ora.duration_since(t) > std::time::Duration::from_secs(1)) && c.permesso != Some(true) {
            let dato = chiama_z(app, "permessoFotocamera");
            let bloccata = !dato && c.chiesto && chiama_z(app, "fotocameraBloccata");
            c.ultimo_controllo = Some(ora);
            if c.permesso != Some(dato) || c.bloccata != bloccata {
                ui.camera_permesso(dato, bloccata);
                cambiato = true;
            }
            c.bloccata = bloccata;
            c.permesso = Some(dato);
            if dato {
                c.chiesto = false;
            }
        }
        if ui.camera_chiedi() {
            chiama_v(app, "chiediFotocamera");
            c.chiesto = true;
        }
    } else {
        c.permesso = None;
        c.chiesto = false;
    }
    match ui.camera_voluta() {
        Some(torcia) => {
            if !c.aperta {
                chiama_v(app, "avviaFotocamera");
                c.aperta = true;
                c.torcia = false;
                c.flash_letto = false;
            }
            if torcia != c.torcia {
                let _ = con_attivita(app, |env, a| env.call_method(a, "torcia", "(Z)V", &[JValue::Bool(torcia as u8)]).map(|_| ()).map_err(|e| jerr(env, e)));
                c.torcia = torcia;
            }
            if let Some((w, h, rgba)) = fotogramma(app) {
                ui.camera_fotogramma(w, h, &rgba);
                // Col primo fotogramma la fotocamera è aperta e sa se ha il flash.
                if !c.flash_letto {
                    ui.camera_flash(chiama_z(app, "flashFotocamera"));
                    c.flash_letto = true;
                }
                cambiato = true;
            }
            let errore = chiama_s(app, "erroreFotocamera");
            ui.camera_errore(errore);
            if ui.camera_scatto() {
                let _ = std::fs::create_dir_all(cartella);
                let dove = cartella.join(format!("Foto_{}.jpg", cedro::caso::timbro()));
                let s = dove.to_string_lossy().into_owned();
                let r = con_attivita(app, |env, a| {
                    let js = env.new_string(&s).map_err(|e| e.to_string())?;
                    env.call_method(a, "scatta", "(Ljava/lang/String;)V", &[JValue::Object(&js)]).map(|_| ()).map_err(|e| jerr(env, e))
                });
                match r {
                    Ok(()) => c.scatto = Some(dove),
                    Err(e) => ui.camera_scattata(Err(e)),
                }
                cambiato = true;
            }
        }
        None => {
            if c.aperta && c.scatto.is_none() {
                chiama_v(app, "fermaFotocamera");
                c.aperta = false;
                c.torcia = false;
            }
        }
    }
    // L'esito dello scatto arriva anche se intanto la schermata è cambiata.
    if let Some(dove) = c.scatto.clone() {
        if let Some(e) = chiama_s(app, "esitoScatto") {
            c.scatto = None;
            ui.camera_scattata(if e.is_empty() { Ok(dove) } else { Err(e) });
            // Si passa alla foto da preparare: il mirino si spegne al prossimo giro.
            cambiato = true;
        }
    }
    cambiato
}
