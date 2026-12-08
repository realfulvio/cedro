//! Il microfono di «Detta il referto»: il suono lo apre Rust (cpal su AAudio, in `cedro::dettato`), qui solo il
//! permesso di Android (chiesto al primo tocco del microfono) e lo schermo che resta acceso mentre si detta.
use super::*;

#[derive(Default)]
pub struct Microfono {
    /// Il permesso letto l'ultima volta (per accorgersi quando l'utente lo dà).
    permesso: Option<bool>,
    bloccato: bool,
    chiesto: bool,
    ultimo_controllo: Option<std::time::Instant>,
    /// Lo schermo tenuto acceso (si detta o si finisce).
    acceso: bool,
}

fn chiama_z(app: &AndroidApp, metodo: &str) -> bool {
    con_attivita(app, |env, a| env.call_method(a, metodo, "()Z", &[]).and_then(|v| v.z()).map_err(|e| jerr(env, e))).unwrap_or(false)
}

/// Un giro del ciclo: vero se la schermata va ridisegnata.
pub fn segui(app: &AndroidApp, ui: &mut App, m: &mut Microfono) -> bool {
    let mut cambiato = false;
    if ui.detta_in_vista() {
        let ora = std::time::Instant::now();
        if m.permesso.is_none() || m.chiesto || m.permesso != Some(true) && m.ultimo_controllo.is_none_or(|t| ora.duration_since(t) > std::time::Duration::from_secs(1)) {
            let dato = chiama_z(app, "permessoMicrofono");
            let bloccato = !dato && m.chiesto && chiama_z(app, "microfonoBloccato");
            m.ultimo_controllo = Some(ora);
            if m.permesso != Some(dato) || m.bloccato != bloccato {
                ui.detta_permesso(dato, bloccato);
                cambiato = true;
            }
            m.permesso = Some(dato);
            m.bloccato = bloccato;
            if dato {
                m.chiesto = false;
            }
        }
        if ui.detta_chiedi() {
            if let Err(e) = con_attivita(app, |env, a| env.call_method(a, "chiediMicrofono", "()V", &[]).map(|_| ()).map_err(|e| jerr(env, e))) {
                log::warn!("microfono: {e}");
            }
            m.chiesto = true;
        }
    } else {
        m.permesso = None;
        m.chiesto = false;
    }
    let vivo = ui.detta_vivo();
    if vivo != m.acceso {
        let r = con_attivita(app, |env, a| env.call_method(a, "schermoAcceso", "(Z)V", &[JValue::Bool(vivo as u8)]).map(|_| ()).map_err(|e| jerr(env, e)));
        if let Err(e) = r {
            log::warn!("schermo acceso: {e}");
        }
        m.acceso = vivo;
    }
    cambiato
}
