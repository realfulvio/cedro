//! «Ferma la conversione» nel menu dell'icona, su Linux.
//!
//! La ruota aperta dal menu del file è un processo a sé, l'icona sta in quello residente: si parlano con due segnali
//! D-Bus. Chi converte dice a che punto è (`Lavoro`), chi ha l'icona gli risponde `Ferma`. Senza icona, o senza D-Bus,
//! non succede niente.

use std::sync::{Mutex, Once};
use std::time::{Duration, Instant};

use gtk4::gio::{self, DBusConnection, DBusSignalFlags};
use gtk4::glib::prelude::ToVariant;

const IFACE: &str = "dev.cedro.Ruota";
const PATH: &str = "/dev/cedro/Ruota";

/// Un lavoro della ruota che si può fermare: chi lo fa (il nome su D-Bus) e quanti file ha finito su quanti.
#[derive(Clone, PartialEq)]
pub struct Lavoro {
    pub chi: String,
    pub fatti: u32,
    pub totale: u32,
}

static LAVORI: Mutex<Vec<Lavoro>> = Mutex::new(Vec::new());

fn bus() -> Option<DBusConnection> {
    gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>).ok()
}

/// Chi converte dice a che punto è; `None` quando ha finito o si sta già fermando.
pub fn annuncia(stato: Option<(usize, usize)>) {
    static ULTIMO: Mutex<Option<Instant>> = Mutex::new(None);
    {
        // Due volte al secondo bastano: il menu si guarda per un attimo.
        let mut u = ULTIMO.lock().unwrap_or_else(|e| e.into_inner());
        if stato.is_some() && u.is_some_and(|t| t.elapsed() < Duration::from_millis(500)) {
            return;
        }
        *u = stato.map(|_| Instant::now());
    }
    let Some(bus) = bus() else { return };
    static ASCOLTA: Once = Once::new();
    ASCOLTA.call_once(|| {
        // Vale finché vive il processo: l'ascolto non si lascia mai.
        std::mem::forget(bus.subscribe_to_signal(None, Some(IFACE), Some("Ferma"), Some(PATH), None, DBusSignalFlags::NONE, |_| crate::linux_progress::ferma()));
    });
    let (fatti, totale) = stato.unwrap_or((0, 0));
    let args = (fatti as u32, totale as u32).to_variant();
    let _ = bus.emit_signal(None, PATH, IFACE, "Lavoro", Some(&args));
}

/// Nel processo con l'icona: tiene l'elenco dei lavori e chiama `cambiato` quando il menu va rifatto.
pub fn ascolta(cambiato: impl Fn() + Clone + 'static) {
    let Some(bus) = bus() else { return };
    let rifai = cambiato.clone();
    let lavoro = bus.subscribe_to_signal(None, Some(IFACE), Some("Lavoro"), Some(PATH), None, DBusSignalFlags::NONE, move |s| {
        let Some((fatti, totale)) = s.parameters.get::<(u32, u32)>() else { return };
        segna(s.sender_name, (totale > 0).then_some((fatti, totale)));
        rifai();
    });
    // Se chi converte si chiude senza dirlo, la sua voce non resta nel menu.
    let chiusi = bus.subscribe_to_signal(Some("org.freedesktop.DBus"), Some("org.freedesktop.DBus"), Some("NameOwnerChanged"), Some("/org/freedesktop/DBus"), None, DBusSignalFlags::NONE, move |s| {
        let Some((nome, _, nuovo)) = s.parameters.get::<(String, String, String)>() else { return };
        if nuovo.is_empty() && lavori().iter().any(|l| l.chi == nome) {
            segna(&nome, None);
            cambiato();
        }
    });
    std::mem::forget((lavoro, chiusi));
}

fn segna(chi: &str, stato: Option<(u32, u32)>) {
    let mut g = LAVORI.lock().unwrap_or_else(|e| e.into_inner());
    match (g.iter_mut().find(|l| l.chi == chi), stato) {
        (Some(l), Some((fatti, totale))) => (l.fatti, l.totale) = (fatti, totale),
        (None, Some((fatti, totale))) => g.push(Lavoro { chi: chi.to_string(), fatti, totale }),
        (_, None) => g.retain(|l| l.chi != chi),
    }
}

/// I lavori della ruota da mostrare nel menu.
pub fn lavori() -> Vec<Lavoro> {
    LAVORI.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// La voce del menu: chiede a quel processo di fermarsi.
pub fn ferma(chi: &str) {
    if let Some(bus) = bus() {
        let _ = bus.emit_signal(Some(chi), PATH, IFACE, "Ferma", None);
    }
}
