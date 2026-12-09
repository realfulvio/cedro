use cedro::{read_quality, Kind, Mode};
use std::ffi::OsString;

pub fn run() -> i32 {
    // I percorsi restano `OsString`: un nome di file non UTF-8 (Linux) con `args` farebbe chiudere Cedro.
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let _ = cedro::read_settings();
    if args.is_empty() || args.iter().any(|a| a == "-h" || a == "--help") {
        print_help();
        return if args.is_empty() { 2 } else { 0 };
    }
    let mut quality = read_quality();
    // Il caso: quello ricordato dall'app, oppure `--caso CODICE`, oppure `--senza-caso`.
    let mut caso = cedro::caso::carica().map(|c| c.code);
    let mut positional = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--senza-caso" {
            caso = None;
            i += 1;
            continue;
        }
        if args[i] == "--caso" {
            match args.get(i + 1).and_then(|v| v.to_str()).and_then(|v| cedro::caso::Caso::new(v, "")) {
                Some(c) => caso = Some(c.code),
                None => {
                    eprintln!("{}", cedro::i18n::tr("--caso vuole un codice, per esempio V-2026-0457"));
                    return 2;
                }
            }
            i += 2;
            continue;
        }
        if args[i] == "--quality" {
            if let Some(v) = args.get(i + 1) {
                quality = v.to_str().and_then(|v| v.parse::<u8>().ok()).unwrap_or(quality).clamp(40, 95);
                i += 2;
                continue;
            }
        }
        positional.push(args[i].clone());
        i += 1;
    }
    if positional.is_empty() {
        print_help();
        return 2;
    }
    let cmd = positional[0].to_string_lossy();
    let exists = if cedro::read_settings().replace { cedro::Exists::Replace } else { cedro::Exists::Number };
    let opts = cedro::caso::opzioni(caso.as_deref(), cedro::Options { exists, ..cedro::Options::default() });
    let result = match cmd.as_ref() {
        "convert" | "tool" if positional.len() >= 3 => {
            cedro::perform_with(std::path::Path::new(&positional[1]), &positional[2].to_string_lossy(), quality, None, &opts)
        }
        "update" => return update(),
        // I dati di uno strumento di laboratorio: Excel, CSV, Allotrope (`asm` è solo Allotrope).
        "strumento" | "asm" if positional.len() >= 2 => return strumento(&cmd, &positional[1..], &opts),
        "strumenti" => {
            for p in cedro::strumenti::profili() {
                println!("{}\t{}\t{}", p.id, p.nome, p.estensioni.join(","));
            }
            return 0;
        }
        // Dal disinstallatore: Cedro toglie le sue associazioni dei file firmati.
        "associa-no" => {
            return match cedro::associa::apply(false, false) {
                Ok(()) => 0,
                Err(e) => {
                    eprintln!("{e}");
                    1
                }
            }
        }
        // La verifica di un file firmato, scritta nel terminale.
        "firma" if positional.len() >= 2 => {
            let mut bad = false;
            for p in &positional[1..] {
                let r = cedro::firma::verify_path(std::path::Path::new(p), cedro::firma::Opts::default());
                bad |= r.level == cedro::firma::Level::Bad;
                println!("{}", cedro::firma::rapporto::text(&[&r]));
            }
            return if bad { 1 } else { 0 };
        }
        "trascrivi" if positional.len() >= 2 => return transcribe(&positional[1..], &args, &opts),
        // Il pacchetto dei dati (BagIt con le impronte SHA-256): file e cartelle in uno ZIP.
        "pacchetto" if positional.len() >= 2 => {
            let files: Vec<std::path::PathBuf> = positional[1..].iter().map(std::path::PathBuf::from).collect();
            cedro::package_with(&files, None, &opts)
        }
        // La figura per un articolo: i file nell'ordine dato diventano i pannelli A, B, C.
        "figura" if positional.len() >= 2 => {
            let mut figura = cedro::figura::Opzioni::default();
            let mut files = Vec::new();
            for a in &positional[1..] {
                match a.to_str() {
                    Some("--colonna") => figura.larghezza_mm = 85,
                    Some("--600") => figura.dpi = 600,
                    Some("--senza-lettere") => figura.lettere = false,
                    Some("--senza-barra") => figura.barra = false,
                    // --obiettivo 40: la barra sulle foto senza misure, dalla calibrazione del 10x.
                    Some(o) if o.starts_with("--obiettivo=") => {
                        figura.obiettivo = o["--obiettivo=".len()..].trim_end_matches(['x', 'X']).parse().unwrap_or(0);
                        figura.calibrazione_10x = cedro::read_settings().calibrazione_10x;
                    }
                    _ => files.push(std::path::PathBuf::from(a)),
                }
            }
            cedro::figure_with(&files, None, &cedro::Options { figura, ..opts })
        }
        "zip" if positional.len() >= 2 => cedro::perform_with(std::path::Path::new(&positional[1]), "zip", quality, None, &opts),
        "slices" if positional.len() >= 2 => {
            let path = std::path::Path::new(&positional[1]);
            let mode = match positional.get(2).and_then(|m| m.to_str()) {
                Some("tools") => Mode::Tools,
                Some("actions") => Mode::Actions,
                _ => Mode::Convert,
            };
            let kind = if path.exists() { cedro::kind_of(path) } else { Kind::Other };
            for slice in cedro::slices(kind, mode) {
                println!("{}\t{}", slice.id, cedro::i18n::tr(slice.label));
            }
            return 0;
        }
        _ => {
            print_help();
            return 2;
        }
    };
    match result {
        Ok(out) => {
            println!("{}\n{}", cedro::i18n::tr(&out.message), out.path.display());
            0
        }
        Err(e) => {
            eprintln!("{}", cedro::i18n::tr(&e.to_string()));
            1
        }
    }
}

fn update() -> i32 {
    use cedro::update;
    let release = match update::check() {
        Ok(Some(release)) => release,
        Ok(None) => {
            println!("{}", cedro::i18n::tr(&format!("Cedro {} è già l'ultima versione.", update::CURRENT)));
            return 0;
        }
        Err(e) => {
            eprintln!("{}", cedro::i18n::tr(&e));
            return 1;
        }
    };
    println!("{}", cedro::i18n::tr(&format!("C'è Cedro {} (hai la {}).\n{}", release.version, update::CURRENT, release.page)));
    print!("{}", cedro::i18n::tr("Vuoi aggiornare? [s/N] "));
    let _ = std::io::Write::flush(&mut std::io::stdout());
    let mut answer = String::new();
    let _ = std::io::stdin().read_line(&mut answer);
    if !matches!(answer.trim().to_lowercase().as_str(), "s" | "si" | "sì" | "y" | "yes") {
        return 0;
    }
    match install(&release) {
        Ok(note) => {
            println!("{}", cedro::i18n::tr(&note));
            0
        }
        Err(e) => {
            eprintln!("{}", cedro::i18n::tr(&e));
            1
        }
    }
}

/// Su Windows scarica e avvia l'installatore; su Linux installa il pacchetto se può. Altrimenti apre la pagina della release.
pub fn install(release: &cedro::update::Release) -> Result<String, String> {
    // Uno alla volta: un secondo clic su «Aggiorna» non scarica di nuovo né lancia un altro install.sh.
    let _posto = cedro::update::comincia()?;
    // Versione portable: si sostituiscono i file della cartella, senza installatore.
    #[cfg(windows)]
    if cedro::portable::is_portable() {
        cedro::update::install_portable(release)?;
        return Ok(cedro::i18n::tr_string(&format!("Aggiornata la versione portable alla {}: riapri Cedro.", release.version)));
    }
    #[cfg(windows)]
    if let Some(asset) = &release.installer {
        let path = cedro::update::download(asset)?;
        std::process::Command::new(&path).spawn().map_err(|e| e.to_string())?;
        return Ok(cedro::i18n::tr_string(&format!("Avviato {}.", asset.name)));
    }
    // Su Linux il pacchetto si scarica e si installa sempre da solo, da dove gira Cedro (anche da `target/`
    // o da una cartella a scelta): la copia nuova va in ~/.local/opt/cedro. Senza pacchetto si dice chiaro.
    #[cfg(unix)]
    {
        let asset = release.package.as_ref().ok_or_else(|| {
            cedro::i18n::tr_string(&format!("la release {} non ha il pacchetto per questo sistema (linux-{}): riprova più tardi", release.version, cedro::update::package_arch()))
        })?;
        let installed = cedro::update::install_package(asset)?;
        Ok(cedro::i18n::tr_string(&format!("Installata la versione {} in {}.", release.version, installed.display())))
    }
    #[cfg(not(unix))]
    {
        std::process::Command::new("explorer").arg(&release.page).spawn().map_err(|e| e.to_string())?;
        Ok(cedro::i18n::tr_string(&format!("Aperta la pagina della release: {}", release.page)))
    }
}

/// Aggiornamento silenzioso (Windows): scarica l'installatore e lo lancia senza finestre, a priorità bassa.
/// L'installatore chiude Cedro e lo riapre da solo; il Cedro nuovo avvisa che è tutto a posto.
#[cfg(windows)]
pub fn install_silent(release: &cedro::update::Release) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let _posto = cedro::update::comincia()?;
    // Versione portable: niente installatore. Si sostituiscono i file, poi Cedro si riapre da solo.
    if cedro::portable::is_portable() {
        cedro::update::install_portable(release)?;
        return restart_portable();
    }
    let asset = release.installer.as_ref().ok_or("la release non ha l'installatore per questo sistema")?;
    let path = cedro::update::download(asset)?;
    cedro::update::mark_updated(&release.version);
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
    let started = std::process::Command::new(&path)
        .args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/SP-", "/SILENTUPDATE"])
        .creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS)
        .spawn();
    if let Err(e) = started {
        let _ = std::fs::remove_file(cedro::config_dir().join("updated.txt"));
        return Err(e.to_string());
    }
    Ok(())
}

/// Dopo l'aggiornamento della versione portable: fra qualche secondo riparte il cedro.exe nuovo, mentre questo si chiude.
/// Riparte nella tray (`tray`), senza finestra: senza argomenti la portable ora la aprirebbe.
#[cfg(windows)]
fn restart_portable() -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let exe = cedro::portable::root().ok_or("Cedro non è in modalità portable")?.join("cedro.exe");
    std::process::Command::new("cmd")
        .raw_arg(format!("/D /C \"ping -n 4 127.0.0.1 >nul & start \"\" \"{}\" tray\"", exe.display()))
        .creation_flags(0x0800_0000)
        .spawn()
        .map_err(|e| e.to_string())?;
    crate::win::quit_tray();
    Ok(())
}

fn print_help() {
    let help = "\
Cedro — conversione locale, senza upload.

  cedro convert <file> <png|jpeg|webp|avif|jxl|bmp|gif|tiff|ico|tga|qoi|pnm|hdr|exr|pdf|txt|md|csv|wav|mp3|flac|opus|aiff|mp4|docx|jpg|z-webp|z-jpeg|z-png|z-mp3|z-wav|z-pdf>
  cedro tool <file> <compress|half|gray|rot90|strip|upper|lower|ocr|dup|path|zip>
  cedro zip <file>
  cedro --quality 80 convert foto.png jpeg
  cedro --caso V-2026-0457 convert vetrino.svs png    i file nuovi si chiamano data_caso_nome (senza --caso vale quello scelto nell'app; --senza-caso lo esclude)
  cedro update     controlla se su GitHub c'è una versione nuova
  cedro trascrivi <audio>… [--testo] [--precisione veloce|buona|massima] [--voci auto|1-8] [--glossario veterinaria] [--cpu]
                   dalla voce a un Word (o a un testo), con il motore scaricato alla prima volta;
                   --voci dice quante persone parlano (auto le conta da solo, 1 non le riconosce)
  cedro figura <immagine>… [--colonna] [--600] [--senza-lettere] [--senza-barra] [--obiettivo=40x]
                   la figura per un articolo: pannelli A, B, C in un TIFF a 300 dpi largo 17,5 cm
  cedro strumento <file>… [--csv] [--allotrope] [--piatto] [--senza-excel] [--calcoli] [--percorso] [--profilo ID] [--meno-bianco] [--daltonici] [--bianco A1,B1] [--standard C1,C2] [--controllo D1] [--senza-pdf] [--png]
                   i dati di uno strumento di laboratorio (lettore di piastre, qPCR, spettrofotometro, contacellule…):
                   Excel con i numeri veri; a richiesta CSV, Allotrope (ASM) e CSV piatto; l'originale non si tocca.
                   Anche le corse di elettroforesi Agilent (TapeStation, Bioanalyzer, Fragment Analyzer, anche .gz):
                   Excel e rapporto PDF; --png il gel, --senza-pdf senza rapporto
  cedro asm <file>…   solo il file Allotrope (.asm.json); cedro strumenti elenca gli strumenti che Cedro legge
  cedro pacchetto <file o cartella>…   pacchetto di dati (ZIP BagIt con l'impronta SHA-256 di ogni file)
  cedro tool <pacchetto.zip> verify-pack   controlla che nessun file del pacchetto sia cambiato
  cedro firma <file>…   verifica le firme digitali (.p7m, .p7s, .m7m, .tsd, .tsr, PDF firmati)
  cedro verifica <file> apre il visualizzatore dei file firmati (come il doppio clic)

Senza argomenti, su Windows e su Linux, Cedro resta nella tray.
Su Linux la ruota si apre dal menu del file, oppure così:
  cedro show --conversione <file>
  cedro show --strumenti <file>
  cedro show --azioni <file>
La prima volta scrive i menu di Dolphin e di Nautilus.
Su Linux la configurazione sta in ~/.config/cedro/config.txt.

Le conversioni sono nel programma: non servono LibreOffice, ffmpeg, Tesseract né Poppler.
Il video MP4, su Windows, usa i codificatori di Windows (H.264 e AAC).
Su Linux usa OpenH264 e FDK AAC, compilati dentro il programma.
L'MP3 usa LAME, compilato dentro l'eseguibile.
L'originale non viene mai sovrascritto.";
    let help: Vec<String> = help.lines().map(cedro::i18n::tr_string).collect();
    eprintln!("{}", help.join("\n"));
}

/// `cedro strumento <file>… [--csv] [--allotrope] [--piatto] [--senza-excel] [--calcoli] [--percorso] [--profilo ID] [--daltonici] [--meno-bianco] [--bianco A1,B1] [--standard C1] [--controllo D1]`.
/// L'azione «strumento» del motore: i file nuovi stanno accanto all'originale, con i nomi di sempre.
fn strumento(cmd: &str, args: &[OsString], opts: &cedro::Options) -> i32 {
    use cedro::strumenti::Scelte;
    let mut s = Scelte::default();
    // `asm` è solo Allotrope; `strumento` è Excel, e il resto a richiesta.
    if cmd == "asm" {
        s.excel = false;
        s.asm = true;
    }
    let mut files: Vec<std::path::PathBuf> = Vec::new();
    let mut i = 0;
    let mut ruoli: Vec<(String, char)> = Vec::new();
    let (mut el_pdf, mut el_png): (Option<bool>, bool) = (None, false);
    while i < args.len() {
        let a = args[i].to_string_lossy().into_owned();
        let valore = |i: usize| args.get(i + 1).map(|v| v.to_string_lossy().into_owned());
        match a.as_str() {
            "--csv" => s.csv = true,
            "--allotrope" | "--asm" => s.asm = true,
            "--piatto" => {
                s.asm = s.asm || !s.excel;
                s.piatto = true;
            }
            "--senza-excel" => s.excel = false,
            // Solo per le corse di elettroforesi (TapeStation, Bioanalyzer, Fragment Analyzer).
            "--pdf" => el_pdf = Some(true),
            "--senza-pdf" => el_pdf = Some(false),
            "--png" => el_png = true,
            "--calcoli" => s.asm_calcoli = true,
            "--percorso" => s.asm_percorso = true,
            "--senza-controllo" => s.asm_controlla = false,
            "--daltonici" => s.daltonici = true,
            "--meno-bianco" => s.meno_bianco = true,
            "--profilo" | "--bianco" | "--standard" | "--controllo" | "--riferimento" => {
                let Some(v) = valore(i) else {
                    eprintln!("{}", cedro::i18n::tr(&format!("{a} vuole un valore")));
                    return 2;
                };
                i += 1;
                match a.as_str() {
                    "--profilo" => s.profilo = v,
                    _ => {
                        let lettera = match a.as_str() {
                            "--bianco" => 'B',
                            "--standard" => 'S',
                            "--controllo" => 'C',
                            _ => 'R',
                        };
                        ruoli.extend(v.split(',').map(str::trim).filter(|w| !w.is_empty()).map(|w| (w.to_uppercase(), lettera)));
                    }
                }
            }
            _ => files.push(std::path::PathBuf::from(&args[i])),
        }
        i += 1;
    }
    for (w, c) in ruoli {
        if let Some(r) = cedro::strumenti::scelte::ruolo_da_lettera(c) {
            s.segna(&w, r);
        }
    }
    if files.is_empty() {
        eprintln!("{}", cedro::i18n::tr("manca il file dello strumento"));
        return 2;
    }
    // Le corse di elettroforesi hanno le loro uscite: le stesse scelte, più il rapporto PDF (con `strumento`) e il PNG.
    let el = cedro::elettroforesi::Scelte {
        excel: s.excel,
        csv: s.csv,
        asm: s.asm,
        controlla: s.asm_controlla,
        pdf: el_pdf.unwrap_or(cmd != "asm"),
        png: el_png,
        ..cedro::elettroforesi::Scelte::default()
    };
    // Il CSV del segnale di TapeStation e le tabelle di ProSize si leggono insieme al loro file principale.
    let files = cedro::elettroforesi::raggruppa(files);
    let opts = cedro::Options { strumento: s, elettroforesi: el, ..opts.clone() };
    let mut rc = 0;
    for f in &files {
        let azione = if cedro::elettroforesi::e_elettroforesi(f) { "elettroforesi" } else { "strumento" };
        match cedro::perform_with(f, azione, cedro::read_quality(), None, &opts) {
            Ok(out) => {
                println!("{}", cedro::i18n::tr(&out.message));
                println!("{}", out.path.display());
                if let Some(e) = cedro::esito_strumento(&out.path) {
                    for p in &e.altri {
                        println!("{}", p.display());
                    }
                    println!("{}  SHA-256 {}", e.origine.0, e.origine.1);
                    for n in &e.note {
                        let segno = if n.attenzione { "! " } else { "- " };
                        let testo = cedro::i18n::tr(&n.testo);
                        // Più righe (un avviso per campione): il titolo da solo, poi una riga ciascuno.
                        if testo.contains('\n') {
                            println!("{segno}{}:", cedro::i18n::tr(&n.titolo));
                            for r in testo.lines() {
                                println!("    {r}");
                            }
                        } else {
                            println!("{segno}{} {}", cedro::i18n::tr(&n.titolo), maiuscola(&testo));
                        }
                    }
                }
            }
            Err(e) => {
                eprintln!("{}: {}", f.display(), cedro::i18n::tr(&e.to_string()));
                rc = 1;
            }
        }
    }
    rc
}

/// `cedro trascrivi`: la stessa trascrizione della scheda, con i passi stampati man mano.
fn transcribe(files: &[OsString], args: &[OsString], opts: &cedro::Options) -> i32 {
    use cedro::trascrizione::{self, Event, Format, Request};
    let model = match args.iter().position(|a| a == "--precisione").and_then(|i| args.get(i + 1)).and_then(|a| a.to_str()) {
        Some("veloce") => 0,
        Some("massima") => 2,
        Some("buona") => 1,
        _ => trascrizione::default_model(),
    };
    let voices = args.iter().position(|a| a == "--voci").and_then(|i| args.get(i + 1)).and_then(|a| a.to_str());
    let speakers = match voices {
        None | Some("auto") => 0,
        Some(n) => match n.parse::<u8>() {
            Ok(n) if (1..=trascrizione::MAX_VOICES as u8).contains(&n) => n,
            _ => {
                eprintln!("{}", cedro::i18n::tr("--voci vuole auto o un numero da 1 a 8"));
                return 2;
            }
        },
    };
    let settings = cedro::read_settings();
    let request = Request {
        format: if args.iter().any(|a| a == "--testo") { Format::Text } else { Format::Word },
        model,
        gpu: settings.gpu && !args.iter().any(|a| a == "--cpu"),
        avx512: settings.avx512,
        speakers,
        // --glossario veterinaria (o parole separate da virgole); senza, quello scelto in Cedro.
        glossario: args
            .iter()
            .position(|a| a == "--glossario")
            .and_then(|i| args.get(i + 1))
            .map(|g| g.to_string_lossy().into_owned())
            .or_else(|| settings.glossario())
            .filter(|g| !g.trim().is_empty()),
    };
    let paths: Vec<std::path::PathBuf> = files
        .iter()
        .enumerate()
        .filter(|(i, f)| {
            let dopo_glossario = *i > 0 && files[i - 1] == "--glossario";
            !dopo_glossario && !f.as_encoded_bytes().starts_with(b"--") && !matches!(f.to_str(), Some("veloce" | "buona" | "massima")) && Some(f.as_os_str()) != voices.map(std::ffi::OsStr::new)
        })
        .map(|(_, f)| f)
        .map(std::path::PathBuf::from)
        .collect();
    let failed = std::sync::atomic::AtomicBool::new(false);
    trascrizione::run(&paths, &request, None, opts, &|event| match event {
        Event::Log(line) => match line.speaker {
            Some(v) => println!("{} {}: {}", line.key, trascrizione::speaker_name(v as usize), line.text),
            None => println!("{} {}", line.key, cedro::i18n::tr(&line.text)),
        },
        Event::Audio { .. } | Event::Segment(_) => {},
                    Event::Percent { .. } => {}
        Event::Finished { path, result } => match result {
            Ok((out, msg)) => println!("OK {} -> {} ({})", path.display(), out.display(), cedro::i18n::tr(&msg)),
            Err(e) => {
                failed.store(true, std::sync::atomic::Ordering::Relaxed);
                eprintln!("{} {}: {}", cedro::i18n::tr("ERRORE"), path.display(), cedro::i18n::tr(&e));
            }
        },
    });
    i32::from(failed.load(std::sync::atomic::Ordering::Relaxed))
}

/// La prima lettera maiuscola: dopo «Da sapere.» il testo comincia una frase.
fn maiuscola(t: &str) -> String {
    let mut c = t.chars();
    match c.next() {
        Some(p) => p.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}
