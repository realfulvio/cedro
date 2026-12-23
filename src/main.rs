#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod cli;

#[cfg(windows)]
mod win;

#[cfg(windows)]
mod winfont;

#[cfg(windows)]
#[cfg(windows)]
mod vista_win;
#[cfg(windows)]
mod progress_win;
#[cfg(windows)]
mod winmenu;
#[cfg(windows)]
mod wingfx;
#[cfg(windows)]
mod ui_win;

#[cfg(target_os = "linux")]
mod linux_firma;
#[cfg(target_os = "linux")]
mod linux_font;
#[cfg(target_os = "linux")]
mod linux_progress;
#[cfg(target_os = "linux")]
mod linux_ferma;
#[cfg(target_os = "linux")]
mod linux_settings;
#[cfg(target_os = "linux")]
mod linux_ui;
#[cfg(target_os = "linux")]
mod linux_ui2;

fn main() {
    cedro::resources::prepara_memoria();
    // `args_os`: un nome di file non UTF-8 (Linux) con `args` farebbe chiudere Cedro prima di aprire la finestra.
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    // La lingua si sceglie subito: anche le finestre che partono da sole (guida, vista) la usano.
    let _ = cedro::read_settings();
    // Registro con l'avvio, cattura delle chiusure improvvise, coda delle segnalazioni senza rete.
    cedro::segnala::installa();
    #[cfg(windows)]
    {
        /// All'uscita, comunque si esca da qui: i file dei lavori rimasti a metà.
        struct Uscita;
        impl Drop for Uscita {
            fn drop(&mut self) {
                cedro::butta_a_meta();
            }
        }
        let _uscita = Uscita;
        if args.first().is_some_and(|a| a == "conversioni") {
            ui_win::run_standalone();
            return;
        }
        if let Some(path) = viewer_arg(&args) {
            ui_win::run_viewer(path);
            return;
        }
        // Dal disinstallatore, senza console: via le associazioni dei file firmati.
        if args.first().is_some_and(|a| a == "associa-no") {
            let _ = cedro::associa::apply(false, false);
            return;
        }
        if args.first().is_some_and(|a| a == "vista") {
            vista_win::run_standalone();
            return;
        }
        if args.first().is_some_and(|a| a == "guida") {
            if let Err(err) = win::start_guide() {
                cedro::append_log(&err);
            }
            return;
        }
        if args.first().is_some_and(|a| a == "impostazioni" || a == "settings") {
            if let Err(err) = win::start_settings() {
                cedro::append_log(&err);
            }
            return;
        }
        // Il collegamento sul desktop e nel menu Start: Cedro parte nella tray (o, se c'è già, la lascia lì)
        // e mostra la sua finestra. Senza argomenti (avvio con Windows) resta solo l'icona; `tray` fa lo stesso.
        // La versione portable si apre col doppio clic su cedro.exe, senza argomenti: lì la finestra si mostra
        // (prima compariva solo l'icona nella tray e sembrava che Cedro non partisse più).
        if args.is_empty() || args.first().is_some_and(|a| a == "apri" || a == "open" || a == "tray") {
            let open = match args.first() {
                Some(a) => a != "tray",
                None => cedro::portable::is_portable(),
            };
            // Con Cedro già nella tray un nuovo doppio clic (senza argomenti) mostra la finestra; `tray` no.
            let show_running = args.first().is_none_or(|a| a != "tray");
            if let Err(err) = win::start(open, show_running) {
                cedro::append_log(&err);
            }
            return;
        }
        // Da cmd o PowerShell si scrive nella loro console; una console nuova si chiuderebbe subito, senza farsi leggere.
        unsafe {
            use windows::Win32::System::Console::{AllocConsole, AttachConsole, ATTACH_PARENT_PROCESS};
            if AttachConsole(ATTACH_PARENT_PROCESS).is_err() {
                let _ = AllocConsole();
            }
        }
        std::process::exit(cli::run());
    }
    #[cfg(target_os = "linux")]
    {
        let ui = viewer_arg(&args).is_some()
            || args
                .first()
                .is_some_and(|arg| matches!(arg.as_str(), "show" | "settings" | "impostazioni" | "guida" | "vista" | "conversioni" | "--background"));
        if args.is_empty() || ui {
            // Cedro ha i suoi colori chiari: un tema scuro imposto da fuori (GTK_THEME=Breeze:dark,
            // Adwaita:dark…) dipingerebbe di nero le parti che il suo CSS non copre.
            std::env::remove_var("GTK_THEME");
            std::process::exit(linux_ui::start());
        }
        std::process::exit(cli::run());
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        if args.is_empty() {
            eprintln!("Senza argomenti la ruota parte su Windows e su Linux.");
        }
        std::process::exit(cli::run());
    }
}

/// `cedro verifica <file>` (il doppio clic su un file firmato) o un solo file firmato: il visualizzatore.
#[cfg(any(windows, target_os = "linux"))]
fn viewer_arg(args: &[String]) -> Option<std::path::PathBuf> {
    match args {
        [cmd, path] if cmd == "verifica" => Some(path.into()),
        [path] if cedro::firma::is_signed_name(path) && std::path::Path::new(path).is_file() => Some(path.into()),
        _ => None,
    }
}
