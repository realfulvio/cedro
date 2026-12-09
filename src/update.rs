//! Controllo aggiornamenti: confronta la versione del programma con l'ultima release su GitHub.
//! Su Windows scarica l'installatore della release e ne controlla lo SHA-256.

use std::io::Read;
use std::path::PathBuf;

const LATEST: &str = "https://api.github.com/repos/realfulvio/cedro/releases/latest";
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    pub page: String,
    pub installer: Option<Asset>,
    /// Lo zip della versione portable (`Cedro-Portable-<versione>-x64.zip`), solo Windows x64.
    pub portable: Option<Asset>,
    /// Il pacchetto per Linux (`cedro-<versione>-linux-x64.tar.gz`).
    pub package: Option<Asset>,
}

#[derive(Clone, Debug)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub sha256: Option<String>,
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(10))
        .timeout_read(std::time::Duration::from_secs(60))
        .user_agent(&format!("cedro/{CURRENT}"))
        .build()
}

/// Un aggiornamento alla volta. Su una rete lenta il pacchetto (~40 MB) arriva in minuti: un altro clic su
/// «Aggiorna», o il controllo automatico che parte intanto, non deve avviare un secondo download né un secondo
/// `install.sh` sulla stessa cartella.
static IN_CORSO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Byte già arrivati e byte attesi (0 se il server non lo dice) del download in corso.
static ARRIVATI: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static ATTESI: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Tiene il posto dell'aggiornamento in corso: quando finisce (bene o male) il posto si libera da solo.
pub struct InCorso(());

impl Drop for InCorso {
    fn drop(&mut self) {
        ARRIVATI.store(0, std::sync::atomic::Ordering::Relaxed);
        ATTESI.store(0, std::sync::atomic::Ordering::Relaxed);
        IN_CORSO.store(false, std::sync::atomic::Ordering::Release);
    }
}

/// Prende il posto dell'aggiornamento; se un altro sta già scaricando o installando, lo dice.
pub fn comincia() -> Result<InCorso, String> {
    IN_CORSO
        .compare_exchange(false, true, std::sync::atomic::Ordering::Acquire, std::sync::atomic::Ordering::Relaxed)
        .map(|_| {
            ARRIVATI.store(0, std::sync::atomic::Ordering::Relaxed);
            ATTESI.store(0, std::sync::atomic::Ordering::Relaxed);
            InCorso(())
        })
        .map_err(|_| crate::i18n::tr_string("c'è già un aggiornamento in corso"))
}

/// Se un aggiornamento è in corso: a che punto è, da mostrare così com'è («Scarico l'aggiornamento: 12 di 38 MB»).
pub fn avanzamento() -> Option<String> {
    if !IN_CORSO.load(std::sync::atomic::Ordering::Acquire) {
        return None;
    }
    let mb = |b: u64| (b + 512 * 1024) / (1024 * 1024);
    let (arrivati, attesi) = (ARRIVATI.load(std::sync::atomic::Ordering::Relaxed), ATTESI.load(std::sync::atomic::Ordering::Relaxed));
    Some(if attesi > 0 && arrivati >= attesi {
        "Installo l'aggiornamento…".to_string()
    } else if attesi > 0 {
        format!("Scarico l'aggiornamento: {} di {} MB", mb(arrivati), mb(attesi))
    } else if arrivati > 0 {
        format!("Scarico l'aggiornamento: {} MB", mb(arrivati))
    } else {
        "Scarico l'aggiornamento…".to_string()
    })
}

/// Legge tutto il file (al massimo 512 MB) e intanto tiene il conto per `avanzamento`.
fn read_body(response: ureq::Response) -> Result<Vec<u8>, String> {
    const MAX: u64 = 512 * 1024 * 1024;
    let attesi = response.header("Content-Length").and_then(|n| n.trim().parse::<u64>().ok()).unwrap_or(0);
    ATTESI.store(attesi.min(MAX), std::sync::atomic::Ordering::Relaxed);
    let mut reader = response.into_reader().take(MAX);
    let mut bytes = Vec::with_capacity(attesi.min(128 * 1024 * 1024) as usize);
    let mut chunk = vec![0u8; 64 * 1024];
    loop {
        let n = match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(format!("download interrotto: {e}")),
        };
        bytes.extend_from_slice(&chunk[..n]);
        ARRIVATI.store(bytes.len() as u64, std::sync::atomic::Ordering::Relaxed);
    }
    if attesi > 0 && (bytes.len() as u64) < attesi.min(MAX) {
        return Err(format!("download interrotto: arrivati {} byte su {attesi}", bytes.len()));
    }
    Ok(bytes)
}

/// L'ultima release pubblicata, senza bozze né pre-release.
pub fn latest() -> Result<Release, String> {
    #[cfg(debug_assertions)]
    let latest = std::env::var("CEDRO_UPDATE_URL").unwrap_or_else(|_| LATEST.to_string());
    #[cfg(not(debug_assertions))]
    let latest = LATEST.to_string();
    let body = agent()
        .get(&latest)
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("GitHub non risponde: {e}"))?
        .into_string()
        .map_err(|e| e.to_string())?;
    parse_release(&body)
}

/// La release, solo se è più nuova di questa versione e ha già il file per questo sistema.
/// Una release a cui manca (ancora) il nostro pacchetto non è un errore: per noi non c'è niente di nuovo.
pub fn check() -> Result<Option<Release>, String> {
    let release = latest()?;
    Ok((newer(CURRENT, &release.version) && release.is_ready()).then_some(release))
}

impl Release {
    /// Vero se la release ha il file che serve a questo sistema: l'installatore su Windows, il pacchetto su Linux.
    pub fn is_ready(&self) -> bool {
        if cfg!(windows) {
            // La versione portable si aggiorna con il suo zip, mai con l'installatore.
            if crate::portable::is_portable() { self.portable.is_some() } else { self.installer.is_some() }
        } else {
            self.package.is_some()
        }
    }
}

fn parse_release(body: &str) -> Result<Release, String> {
    let json: serde_json::Value = serde_json::from_str(body).map_err(|e| e.to_string())?;
    let tag = json["tag_name"].as_str().ok_or("release senza tag")?;
    let version = tag.trim_start_matches(['v', 'V']).to_string();
    let page = json["html_url"].as_str().unwrap_or("https://github.com/realfulvio/cedro/releases/latest").to_string();
    let notes = json["body"].as_str().unwrap_or("");
    let find = |wanted: &dyn Fn(&str) -> bool| {
        json["assets"].as_array().and_then(|assets| {
            assets.iter().find_map(|asset| {
                let name = asset["name"].as_str()?;
                if !wanted(name) {
                    return None;
                }
                let sha256 = asset["digest"]
                    .as_str()
                    .and_then(|d| d.strip_prefix("sha256:"))
                    .map(str::to_string)
                    .or_else(|| sha_in_notes(notes, name));
                Some(Asset { name: name.to_string(), url: asset["browser_download_url"].as_str()?.to_string(), sha256 })
            })
        })
    };
    let installer = find(&|name| is_installer_for_this_arch(name));
    let suffix = format!("-linux-{}.tar.gz", package_arch());
    let package = find(&|name| is_package_of_this_edition(name, &suffix));
    let portable = find(&|name| crate::portable::is_package_name(name));
    Ok(Release { version, page, installer, portable, package })
}

/// L'installatore x64 è `Cedro-Setup-<v>.exe`, quello per Windows on ARM `Cedro-ARM64-Setup-<v>.exe`.
/// Il nome ARM non comincia con «Cedro-Setup» apposta: fino alla 0.17 Cedro prendeva il primo file
/// «Cedro-Setup….exe» della release, e deve continuare a trovare quello x64.
/// Su ARM vale anche il nome della 0.18.0 (`Cedro-Setup-0.18.0-arm64.exe`).
/// Le release hanno anche `Cedro-Bondeno-…` e `cedro-bondeno-…`: sono copie per chi ha ancora la vecchia edizione
/// Bondeno (che cerca solo quei nomi) e passa così a questa. Qui non si prendono.
fn is_installer_for_this_arch(name: &str) -> bool {
    if !name.ends_with(".exe") {
        return false;
    }
    let (arm, x64) = (
        name.starts_with(INSTALLER_ARM64) || (name.starts_with("Cedro-Setup") && name.ends_with("-arm64.exe")),
        name.starts_with("Cedro-Setup") && !name.ends_with("-arm64.exe"),
    );
    if cfg!(target_arch = "aarch64") { arm } else { x64 }
}

/// L'installatore per Windows on ARM: `Cedro-ARM64-Setup-<versione>.exe`.
const INSTALLER_ARM64: &str = "Cedro-ARM64-Setup-";
/// L'installatore per Windows x64: `Cedro-Setup-<versione>.exe`.
#[cfg(test)]
const INSTALLER_X64: &str = "Cedro-Setup-";

/// `cedro-<v>-linux-<arch>.tar.gz`: dopo il prefisso viene subito la versione, così «cedro-» non prende
/// anche «cedro-bondeno-».
fn is_package_of_this_edition(name: &str, suffix: &str) -> bool {
    name.strip_prefix("cedro-")
        .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()) && rest.ends_with(suffix))
}

/// Le note delle release scrivono «SHA-256 di <file>: `<hex>`».
fn sha_in_notes(notes: &str, name: &str) -> Option<String> {
    let line = notes.lines().find(|line| line.contains("SHA-256") && line.contains(name))?;
    let hex = line.split('`').nth(1)?.trim();
    (hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit())).then(|| hex.to_lowercase())
}

/// Vero se `latest` è una versione più alta di `current` (0.7.1 < 0.7.10 < 0.8.0).
pub fn newer(current: &str, latest: &str) -> bool {
    match (parts(current), parts(latest)) {
        (Some(a), Some(b)) => b > a,
        _ => false,
    }
}

fn parts(version: &str) -> Option<Vec<u64>> {
    let core = version.trim().trim_start_matches(['v', 'V']).split(['-', '+']).next()?;
    let mut out: Vec<u64> = core.split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    while out.len() < 3 {
        out.push(0);
    }
    Some(out)
}

/// Aggiornamento della versione portable: scarica lo zip, ne controlla lo SHA-256 e sostituisce i file accanto a
/// cedro.exe (i dati in `Dati` restano). Poi Cedro si riapre da solo.
#[cfg(windows)]
pub fn install_portable(release: &Release) -> Result<(), String> {
    let asset = release.portable.as_ref().ok_or("la release non ha lo zip portable")?;
    let dir = crate::portable::root().ok_or("Cedro non è in modalità portable")?.to_path_buf();
    let zip = download(asset)?;
    let result = crate::portable::apply_zip(&zip, &dir);
    let _ = std::fs::remove_dir_all(zip.parent().unwrap_or(&zip));
    result?;
    mark_updated(&release.version);
    Ok(())
}

/// Scarica l'installatore nella cartella temporanea e ne verifica lo SHA-256.
pub fn download(asset: &Asset) -> Result<PathBuf, String> {
    use sha2::{Digest, Sha256};
    // Senza codice di controllo non si scarica nemmeno.
    let expected = asset.sha256.as_deref().ok_or("la release non indica lo SHA-256 dell'installatore")?;
    let response = agent().get(&asset.url).call().map_err(|e| format!("download non riuscito: {e}"))?;
    let bytes = read_body(response)?;
    let actual: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    if !actual.eq_ignore_ascii_case(expected) {
        return Err("lo SHA-256 dell'installatore non corrisponde: file scartato".into());
    }
    // Solo il nome del file: un nome con delle cartelle dentro non esce dalla cartella temporanea.
    let name = std::path::Path::new(&asset.name).file_name().ok_or("nome dell'installatore non valido")?;
    let dir = fresh_download_dir(&std::env::temp_dir())?;
    let path = dir.join(name);
    std::fs::write(&path, &bytes).map_err(|e| e.to_string())?;
    Ok(path)
}

const DOWNLOAD_PREFIX: &str = "cedro-aggiornamento-";

/// Una cartella nuova per ogni installatore scaricato. Con un nome fisso in `%TEMP%` la scrittura falliva
/// («file utilizzato da un altro processo», os error 32) se una copia di prima era ancora aperta
/// (installatore in corso, antivirus): l'aggiornamento silenzioso saltava senza dire niente.
/// Le cartelle dei giri precedenti (più vecchie di un'ora) si tolgono qui; quella di un installatore ancora aperto resta.
fn fresh_download_dir(base: &std::path::Path) -> Result<PathBuf, String> {
    static CALLS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    if let Ok(entries) = std::fs::read_dir(base) {
        for entry in entries.flatten() {
            let ours = entry.file_name().to_string_lossy().starts_with(DOWNLOAD_PREFIX);
            // Solo quelle vecchie di un'ora: un altro scaricamento in corso non perde la sua.
            let old = entry.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok()).is_some_and(|age| age.as_secs() > 3600);
            if ours && old && entry.file_type().is_ok_and(|t| t.is_dir()) {
                let _ = std::fs::remove_dir_all(entry.path());
            }
        }
    }
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    for _ in 0..8 {
        let n = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = base.join(format!("{DOWNLOAD_PREFIX}{}-{nanos:x}-{n}", std::process::id()));
        // `create_dir` non riesce se esiste già: una cartella preparata da altri non viene mai usata.
        match std::fs::create_dir(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("cartella provvisoria non creata: {e}")),
        }
    }
    Err("cartella provvisoria non creata".to_string())
}

/// Come il pacchetto per Linux chiama questa architettura (`cedro-<versione>-linux-<arch>.tar.gz`).
pub fn package_arch() -> &'static str {
    match std::env::consts::ARCH {
        "aarch64" => "arm64",
        "x86_64" => "x64",
        other => other,
    }
}

/// Dove `install.sh` mette Cedro: sempre nella cartella dell'utente, da dove Cedro parte anche
/// se prima girava da `target/`, da `/usr/local` o da una cartella a scelta.
#[cfg(unix)]
pub fn installed_binary() -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME").filter(|h| !h.is_empty()).ok_or("la cartella dell'utente (HOME) non è nota")?;
    Ok(PathBuf::from(home).join(".local/opt/cedro/cedro"))
}

/// Una cartella nuova, solo dell'utente (0700), per scaricare e aprire il pacchetto: nessun altro processo
/// può sostituire l'archivio o `install.sh` tra il controllo dello SHA-256 e l'installazione.
/// Sta in `XDG_RUNTIME_DIR` (già privata) o, se manca, nella cartella di Cedro; mai in `/tmp` con un nome prevedibile.
#[cfg(unix)]
fn private_dir() -> Result<PathBuf, String> {
    use std::os::unix::fs::DirBuilderExt;
    static CALLS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let base = match std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|d| d.is_dir()) {
        Some(dir) => dir,
        None => {
            let dir = crate::config_dir().join("tmp");
            std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&dir).map_err(|e| format!("cartella provvisoria non creata: {e}"))?;
            dir
        }
    };
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    for _ in 0..8 {
        let name = format!("cedro-aggiornamento-{}-{nanos:x}-{}", std::process::id(), CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        let dir = base.join(name);
        // `create` non riesce se esiste già (anche come link): una cartella preparata da altri non viene mai usata.
        match std::fs::DirBuilder::new().mode(0o700).create(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("cartella provvisoria non creata: {e}")),
        }
    }
    Err("cartella provvisoria non creata".to_string())
}

/// Scarica il pacchetto in una cartella privata, ne controlla lo SHA-256 sulla copia che poi installa.
#[cfg(unix)]
fn download_private(asset: &Asset, dir: &std::path::Path) -> Result<PathBuf, String> {
    use sha2::{Digest, Sha256};
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    // Senza codice di controllo non si scarica nemmeno.
    let expected = asset.sha256.as_deref().ok_or("la release non indica lo SHA-256 del pacchetto")?;
    let response = agent().get(&asset.url).call().map_err(|e| format!("download non riuscito: {e}"))?;
    let bytes = read_body(response)?;
    let actual: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    if !actual.eq_ignore_ascii_case(expected) {
        return Err("lo SHA-256 del pacchetto non corrisponde: file scartato".into());
    }
    let name = std::path::Path::new(&asset.name).file_name().ok_or("nome del pacchetto non valido")?;
    let path = dir.join(name);
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path).map_err(|e| e.to_string())?;
    file.write_all(&bytes).map_err(|e| e.to_string())?;
    Ok(path)
}

/// Su Linux: scarica il pacchetto (con lo SHA-256 controllato) e lo installa. Ritorna il Cedro nuovo.
/// Lavora tutto in una cartella privata; da chiamare fuori dal thread delle finestre (scarica e copia file).
#[cfg(unix)]
pub fn install_package(asset: &Asset) -> Result<PathBuf, String> {
    let dir = private_dir()?;
    let result = download_private(asset, &dir).and_then(|archive| install_archive_in(&archive, &dir));
    let _ = std::fs::remove_dir_all(&dir);
    result
}

/// Apre un pacchetto già scaricato e lancia il suo `install.sh --no-start`. La copia del pacchetto passa
/// prima in una cartella privata, così quel che si apre è quel che si è ricevuto.
#[cfg(unix)]
pub fn install_archive(archive: &std::path::Path) -> Result<PathBuf, String> {
    let dir = private_dir()?;
    let result = (|| {
        let copy = dir.join("pacchetto.tar.gz");
        std::fs::copy(archive, &copy).map_err(|e| e.to_string())?;
        install_archive_in(&copy, &dir)
    })();
    let _ = std::fs::remove_dir_all(&dir);
    result
}

/// Apre `archive` (dentro `dir`, privata) in `dir/aperto` e lancia il suo `install.sh --no-start`: copia il
/// programma in `~/.local/opt/cedro` e lascia a Cedro, al primo avvio, il compito di riscrivere menu, icona e avvio automatico.
#[cfg(unix)]
fn install_archive_in(archive: &std::path::Path, dir: &std::path::Path) -> Result<PathBuf, String> {
    use std::os::unix::fs::DirBuilderExt;
    let target = installed_binary()?;
    let open = dir.join("aperto");
    std::fs::DirBuilder::new().mode(0o700).create(&open).map_err(|e| e.to_string())?;
    let unpacked = std::process::Command::new("tar").arg("-xzf").arg(archive).arg("-C").arg(&open).status().map_err(|e| format!("tar non parte: {e}"))?;
    if !unpacked.success() {
        return Err("il pacchetto non si apre".to_string());
    }
    let script = std::fs::read_dir(&open)
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|d| d.path().join("install.sh"))
        .find(|p| p.is_file())
        .ok_or("il pacchetto non ha install.sh")?;
    let done = std::process::Command::new("bash").arg(&script).arg("--no-start").output().map_err(|e| e.to_string())?;
    if !done.status.success() {
        return Err(format!("install.sh non è riuscito: {}", String::from_utf8_lossy(&done.stderr).trim()));
    }
    if target.is_file() { Ok(target) } else { Err("il programma nuovo non è al suo posto".to_string()) }
}

fn skip_file() -> PathBuf {
    crate::config_dir().join("update-skip.txt")
}

/// Vero se l'utente ha già detto no a questa versione.
pub fn skipped(version: &str) -> bool {
    std::fs::read_to_string(skip_file()).is_ok_and(|text| text.trim() == version)
}

/// La versione a cui l'utente ha detto di no, se c'è.
pub fn skipped_version() -> Option<String> {
    std::fs::read_to_string(skip_file()).ok().map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}

/// Torna a proporre anche la versione rifiutata.
pub fn unskip() {
    let _ = std::fs::remove_file(skip_file());
}

fn updated_file() -> PathBuf {
    crate::config_dir().join("updated.txt")
}

/// Prima di un aggiornamento silenzioso: il Cedro nuovo, al primo avvio, saprà di dover avvisare che è andato tutto bene.
pub fn mark_updated(version: &str) {
    let _ = std::fs::create_dir_all(crate::config_dir());
    let _ = std::fs::write(updated_file(), version);
}

/// La versione appena installata in silenzio, se questa è proprio quella: da dire una volta sola.
pub fn take_updated() -> Option<String> {
    let version = std::fs::read_to_string(updated_file()).ok()?.trim().to_string();
    let _ = std::fs::remove_file(updated_file());
    (version == CURRENT).then_some(version)
}

/// Il thread che lo chiama lavora a priorità minima (CPU e disco), per non disturbare chi usa il computer.
pub fn background_priority() {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN};
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN);
    }
    #[cfg(unix)]
    unsafe {
        // Su Linux vale per il solo thread chiamante, e i programmi che lancia (tar, install.sh) la ereditano.
        libc::setpriority(libc::PRIO_PROCESS as _, 0, 19);
    }
}

/// Non chiedere più per questa versione, all'avvio.
pub fn skip(version: &str) {
    let _ = std::fs::create_dir_all(crate::config_dir());
    let _ = std::fs::write(skip_file(), version);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        assert!(newer("0.7.1", "0.7.2"));
        assert!(newer("0.7.1", "v0.8.0"));
        assert!(newer("0.7.9", "0.7.10"));
        assert!(newer("0.7", "0.7.1"));
        assert!(!newer("0.7.1", "0.7.1"));
        assert!(!newer("0.7.1", "v0.7.0"));
        assert!(!newer("1.0.0", "0.9.9"));
        assert!(!newer("0.7.1", "nonsense"));
    }

    /// Su ARM64 l'installatore si chiama «Cedro-ARM64-Setup-…»: i file di prova lo prendono come quelli veri.
    fn for_this_arch(text: &str) -> String {
        let prefix = if cfg!(target_arch = "aarch64") { INSTALLER_ARM64 } else { INSTALLER_X64 };
        text.replace("Cedro-Setup-", prefix)
    }

    #[test]
    fn picks_the_installer_of_this_architecture() {
        // GitHub elenca i file in ordine alfabetico: quello ARM viene prima.
        for arm_name in ["Cedro-ARM64-Setup-0.18.1.exe", "Cedro-Setup-0.18.0-arm64.exe"] {
            let body = format!(
                r#"{{"tag_name": "0.18.1", "assets": [
                {{"name": "{arm_name}", "browser_download_url": "https://x/arm.exe", "digest": "sha256:aa"}},
                {{"name": "Cedro-Setup-0.18.1.exe", "browser_download_url": "https://x/x64.exe", "digest": "sha256:bb"}}
            ]}}"#
            );
            let asset = parse_release(&body).unwrap().installer.unwrap();
            let (url, sha) = if cfg!(target_arch = "aarch64") { ("https://x/arm.exe", "aa") } else { ("https://x/x64.exe", "bb") };
            assert_eq!((asset.url.as_str(), asset.sha256.as_deref()), (url, Some(sha)), "{arm_name}");
        }
    }

    /// Una release completa come le vere (ordine alfabetico di GitHub): ogni sistema prende il suo file.
    #[test]
    fn every_system_finds_its_file_in_a_full_release() {
        // Il pacchetto Linux di questa architettura (su ARM64 «linux-arm64»).
        let package = format!("cedro-0.18.1-linux-{}.tar.gz", package_arch());
        let names = [
            "Cedro-ARM64-Setup-0.18.1.exe",
            "Cedro-Setup-0.18.1.exe",
            &package,
            "cedro-trascrivi-0.18.1-linux-x64-avx2",
            "cedro-trascrivi-0.18.1-windows-arm64-i8mm.exe",
            "cedro-trascrivi-0.18.1-windows-x64-avx2.exe",
        ];
        let assets: Vec<String> = names
            .iter()
            .map(|n| format!(r#"{{"name": "{n}", "browser_download_url": "https://x/{n}", "digest": "sha256:00"}}"#))
            .collect();
        let body = format!(r#"{{"tag_name": "v0.18.1", "assets": [{}]}}"#, assets.join(","));
        let release = parse_release(&body).unwrap();
        let installer = release.installer.unwrap().name;
        if cfg!(target_arch = "aarch64") {
            assert_eq!(installer, "Cedro-ARM64-Setup-0.18.1.exe");
        } else {
            assert_eq!(installer, "Cedro-Setup-0.18.1.exe");
        }
        assert_eq!(release.package.unwrap().name, package);
    }

    /// Una release con le copie per la vecchia edizione Bondeno: la versione di oggi prende solo i suoi pacchetti.
    #[test]
    fn the_bondeno_copies_are_not_picked() {
        let arch = package_arch();
        let standard_pkg = format!("cedro-0.21.0-linux-{arch}.tar.gz");
        let bondeno_pkg = format!("cedro-bondeno-0.21.0-linux-{arch}.tar.gz");
        // In ordine alfabetico, come li elenca GitHub.
        let mut names = vec![
            "Cedro-ARM64-Setup-0.21.0.exe".to_string(),
            "Cedro-Bondeno-ARM64-Setup-0.21.0.exe".to_string(),
            "Cedro-Bondeno-Setup-0.21.0.exe".to_string(),
            "Cedro-Setup-0.21.0.exe".to_string(),
            standard_pkg.clone(),
            bondeno_pkg.clone(),
        ];
        names.sort();
        for order in [names.clone(), names.iter().rev().cloned().collect()] {
            let assets: Vec<String> = order
                .iter()
                .map(|n| format!(r#"{{"name": "{n}", "browser_download_url": "https://x/{n}", "digest": "sha256:00"}}"#))
                .collect();
            let release = parse_release(&format!(r#"{{"tag_name": "v0.21.0", "assets": [{}]}}"#, assets.join(","))).unwrap();
            let prefix = if cfg!(target_arch = "aarch64") { INSTALLER_ARM64 } else { INSTALLER_X64 };
            assert_eq!(release.installer.unwrap().name, format!("{prefix}0.21.0.exe"));
            assert_eq!(release.package.unwrap().name, standard_pkg);
        }
        // Le versioni standard vecchie (fino alla 0.18) non prendono mai una copia Bondeno.
        let old_x64 = |n: &str| n.starts_with("Cedro-Setup") && n.ends_with(".exe");
        let old_arm = |n: &str| n.starts_with("Cedro-ARM64-Setup") || (n.starts_with("Cedro-Setup") && n.ends_with("-arm64.exe"));
        for n in ["Cedro-Bondeno-Setup-0.21.0.exe", "Cedro-Bondeno-ARM64-Setup-0.21.0.exe"] {
            assert!(!old_x64(n) && !old_arm(n), "{n}");
        }
        // Linux fino alla 0.18 prende il primo «cedro-…-linux-<arch>.tar.gz»: quello standard viene prima.
        assert!(standard_pkg < bondeno_pkg);
        // E la vecchia edizione Bondeno (0.19.1 – 0.20.x) cerca questi nomi: le copie devono continuare a esserci.
        let old_bondeno_x64 = |n: &str| n.starts_with("Cedro-Bondeno-Setup-");
        let old_bondeno_arm = |n: &str| n.starts_with("Cedro-Bondeno-ARM64-Setup-");
        assert!(names.iter().any(|n| old_bondeno_x64(n)) && names.iter().any(|n| old_bondeno_arm(n)));
        assert!(bondeno_pkg.strip_prefix("cedro-bondeno-").is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit())));
    }

    /// Fino alla 0.17 Cedro prendeva il primo «Cedro-Setup….exe»: l'installatore ARM non deve somigliargli.
    #[test]
    fn old_versions_do_not_pick_the_arm_installer() {
        let old_rule = |name: &str| name.starts_with("Cedro-Setup") && name.ends_with(".exe");
        assert!(!old_rule("Cedro-ARM64-Setup-0.18.1.exe"));
        assert!(old_rule("Cedro-Setup-0.18.1.exe"));
    }

    #[test]
    fn reads_release() {
        let body = r#"{
            "tag_name": "v0.8.0",
            "html_url": "https://github.com/realfulvio/cedro/releases/tag/v0.8.0",
            "body": "Note.\n\nSHA-256 di Cedro-Setup-0.8.0.exe: `410CF4149103e3c6bf74a241ec6ea87e9cdff471f02d8242f858c73f2b0dced0`",
            "assets": [
                {"name": "sorgenti.zip", "browser_download_url": "https://x/sorgenti.zip"},
                {"name": "Cedro-Setup-0.8.0.exe", "browser_download_url": "https://x/Cedro-Setup-0.8.0.exe"}
            ]
        }"#;
        let release = parse_release(&for_this_arch(body)).unwrap();
        assert_eq!(release.version, "0.8.0");
        let asset = release.installer.unwrap();
        assert_eq!(asset.url, for_this_arch("https://x/Cedro-Setup-0.8.0.exe"));
        assert_eq!(asset.sha256.as_deref(), Some("410cf4149103e3c6bf74a241ec6ea87e9cdff471f02d8242f858c73f2b0dced0"));
    }

    #[test]
    fn the_portable_zip_is_found_and_never_taken_for_the_installer() {
        let release = parse_release(r#"{"tag_name": "v9.0.0", "assets": [
            {"name": "Cedro-Portable-9.0.0-x64.zip", "browser_download_url": "https://x/p.zip", "digest": "sha256:abc"},
            {"name": "Cedro-Setup-9.0.0.exe", "browser_download_url": "https://x/a.exe", "digest": "sha256:abc"}]}"#)
        .unwrap();
        assert_eq!(release.portable.unwrap().name, "Cedro-Portable-9.0.0-x64.zip");
        assert!(release.installer.is_none_or(|a| a.name.ends_with(".exe")));
    }

    #[test]
    fn a_release_without_our_file_is_not_ready() {
        // Come la 0.19.1 nei primi minuti: gli installatori Windows ci sono, il tar.gz Linux non ancora.
        let windows_only = parse_release(r#"{"tag_name": "v9.0.0", "assets": [
            {"name": "Cedro-Setup-9.0.0.exe", "browser_download_url": "https://x/a.exe", "digest": "sha256:abc"},
            {"name": "Cedro-ARM64-Setup-9.0.0.exe", "browser_download_url": "https://x/b.exe", "digest": "sha256:abc"},
            {"name": "Cedro-Bondeno-Setup-9.0.0.exe", "browser_download_url": "https://x/c.exe", "digest": "sha256:abc"},
            {"name": "Cedro-Bondeno-ARM64-Setup-9.0.0.exe", "browser_download_url": "https://x/d.exe", "digest": "sha256:abc"}]}"#)
        .unwrap();
        assert_eq!(windows_only.is_ready(), cfg!(windows));
        let linux_only = parse_release(&format!(
            r#"{{"tag_name": "v9.0.0", "assets": [
            {{"name": "cedro-9.0.0-linux-{a}.tar.gz", "browser_download_url": "https://x/a", "digest": "sha256:abc"}},
            {{"name": "cedro-bondeno-9.0.0-linux-{a}.tar.gz", "browser_download_url": "https://x/b", "digest": "sha256:abc"}}]}}"#,
            a = package_arch()
        ))
        .unwrap();
        assert_eq!(linux_only.is_ready(), !cfg!(windows));
        assert!(!parse_release(r#"{"tag_name": "v9.0.0", "assets": []}"#).unwrap().is_ready());
    }

    #[test]
    fn finds_the_linux_package() {
        let body = r#"{"tag_name": "0.9.0", "assets": [
            {"name": "Cedro-Setup-0.9.0.exe", "browser_download_url": "https://x/a.exe", "digest": "sha256:abc"},
            {"name": "cedro-trascrivi-0.9.0-linux-x64-base", "browser_download_url": "https://x/t"},
            {"name": "cedro-0.9.0-linux-x64.tar.gz", "browser_download_url": "https://x/c.tar.gz", "digest": "sha256:def"}]}"#;
        let body = for_this_arch(body).replace("cedro-0.9.0-linux-x64.tar.gz", &format!("cedro-0.9.0-linux-{}.tar.gz", package_arch()));
        let release = parse_release(&body).unwrap();
        let package = release.package.unwrap();
        assert_eq!(package.url, "https://x/c.tar.gz");
        assert_eq!(package.sha256.as_deref(), Some("def"));
        assert_eq!(release.installer.unwrap().sha256.as_deref(), Some("abc"));
    }

    /// Un server HTTP da prova: risponde con `body` alla prima richiesta e basta.
    fn serve_once(body: Vec<u8>) -> String {
        use std::io::Write;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/file", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut request = [0u8; 1024];
                let _ = std::io::Read::read(&mut stream, &mut request);
                let _ = write!(stream, "HTTP/1.1 200 OK
Content-Length: {}
Connection: close

", body.len());
                let _ = stream.write_all(&body);
            }
        });
        url
    }

    fn sha_of(bytes: &[u8]) -> String {
        use sha2::{Digest, Sha256};
        Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn download_checks_the_sha256() {
        let body = b"pacchetto finto".to_vec();
        let good = Asset { name: "cedro-prova-ok.bin".into(), url: serve_once(body.clone()), sha256: Some(sha_of(&body)) };
        let path = download(&good).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), body);
        let _ = std::fs::remove_file(path);
        let bad = Asset { name: "cedro-prova-ko.bin".into(), url: serve_once(body), sha256: Some("0".repeat(64)) };
        assert!(download(&bad).unwrap_err().contains("non corrisponde"));
        assert!(!std::env::temp_dir().join("cedro-prova-ko.bin").exists());
        let none = Asset { name: "cedro-prova-no.bin".into(), url: "http://127.0.0.1:9/x".into(), sha256: None };
        assert!(download(&none).unwrap_err().contains("SHA-256"));
        // Un nome con delle cartelle resta dentro la cartella temporanea.
        let body = b"x".to_vec();
        let sneaky = Asset { name: "../cedro-prova-fuori.bin".into(), url: serve_once(body.clone()), sha256: Some(sha_of(&body)) };
        let path = download(&sneaky).unwrap();
        assert_eq!(path.file_name().unwrap(), "cedro-prova-fuori.bin");
        assert_eq!(path.parent().and_then(|d| d.parent()), Some(std::env::temp_dir().as_path()));
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn each_download_gets_its_own_folder() {
        let base = std::env::temp_dir().join(format!("cedro-prova-scarico-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let first = super::fresh_download_dir(&base).unwrap();
        // Un installatore di prima, magari ancora aperto: il nuovo non va scritto sopra di lui.
        std::fs::write(first.join("Cedro-Setup-9.9.9.exe"), b"vecchio").unwrap();
        let second = super::fresh_download_dir(&base).unwrap();
        assert_ne!(first, second);
        assert!(second.is_dir());
        assert!(!second.join("Cedro-Setup-9.9.9.exe").exists());
        // Quelle di un giro appena fatto restano (potrebbe essere ancora in corso); le vecchie le toglie il prossimo giro.
        assert!(first.join("Cedro-Setup-9.9.9.exe").exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    /// La cartella dove si apre il pacchetto è nuova, solo dell'utente e mai la stessa due volte.
    #[cfg(unix)]
    #[test]
    fn the_update_folder_is_private_and_unique() {
        use std::os::unix::fs::PermissionsExt;
        // Con il blocco del HOME finto: altri test lo cambiano e `config_dir()` cambierebbe sotto i piedi.
        let home = std::env::temp_dir().join(format!("cedro-prova-home-{}", std::process::id()));
        with_fake_home(&home, || {
            let a = private_dir().unwrap();
            let b = private_dir().unwrap();
            assert_ne!(a, b);
            for dir in [&a, &b] {
                assert_eq!(std::fs::metadata(dir).unwrap().permissions().mode() & 0o777, 0o700, "{}", dir.display());
                assert!(dir.starts_with(std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|d| d.is_dir()).unwrap_or_else(|| crate::config_dir().join("tmp"))));
                let _ = std::fs::remove_dir_all(dir);
            }
        });
        let _ = std::fs::remove_dir_all(&home);
    }

    #[cfg(unix)]
    #[test]
    fn installs_a_package_with_its_install_script() {
        let work = std::env::temp_dir().join(format!("cedro-test-pacchetto-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&work);
        let pkg = work.join("cedro-9.9.9-linux-x64");
        std::fs::create_dir_all(&pkg).unwrap();
        let marker = work.join("fatto.txt");
        std::fs::write(pkg.join("install.sh"), format!("#!/bin/sh
echo \"$1\" > {}
mkdir -p \"$HOME/.local/opt/cedro\" && : > \"$HOME/.local/opt/cedro/cedro\"
", marker.display())).unwrap();
        let archive = work.join("pacchetto.tar.gz");
        let made = std::process::Command::new("tar").arg("-czf").arg(&archive).arg("-C").arg(&work).arg("cedro-9.9.9-linux-x64").status().unwrap();
        assert!(made.success());
        let bytes = std::fs::read(&archive).unwrap();
        let asset = Asset { name: format!("cedro-prova-{}-linux-x64.tar.gz", std::process::id()), url: serve_once(bytes.clone()), sha256: Some(sha_of(&bytes)) };
        with_fake_home(&work.join("home"), || install_package(&asset)).unwrap();
        assert_eq!(std::fs::read_to_string(&marker).unwrap().trim(), "--no-start");
        // Un pacchetto con lo SHA-256 sbagliato non viene nemmeno aperto.
        std::fs::remove_file(&marker).unwrap();
        let bad = Asset { name: format!("cedro-prova-ko-{}-linux-x64.tar.gz", std::process::id()), url: serve_once(bytes), sha256: Some("1".repeat(64)) };
        assert!(install_package(&bad).is_err());
        assert!(!marker.exists());
        let _ = std::fs::remove_dir_all(&work);
    }

    /// Esegue `f` con un HOME finto: i test dell'installazione non devono toccare quello di chi li lancia.
    #[cfg(unix)]
    fn with_fake_home<T>(home: &std::path::Path, f: impl FnOnce() -> T) -> T {
        static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::fs::create_dir_all(home).unwrap();
        let previous = std::env::var_os("HOME");
        std::env::set_var("HOME", home);
        let out = f();
        match previous {
            Some(p) => std::env::set_var("HOME", p),
            None => std::env::remove_var("HOME"),
        }
        out
    }

    #[test]
    fn package_follows_the_architecture() {
        let body = format!(r#"{{"tag_name": "0.9.0", "assets": [
            {{"name": "{p}0.9.0-linux-other.tar.gz", "browser_download_url": "https://x/o"}},
            {{"name": "{p}0.9.0-linux-{}.tar.gz", "browser_download_url": "https://x/mine"}}]}}"#, package_arch(), p = "cedro-");
        assert_eq!(parse_release(&body).unwrap().package.unwrap().url, "https://x/mine");
        let none = r#"{"tag_name": "0.9.0", "assets": [{"name": "Cedro-Setup-0.9.0.exe", "browser_download_url": "https://x/a"}]}"#;
        assert!(parse_release(none).unwrap().package.is_none());
    }

    /// Il pacchetto vero (il suo install.sh) messo in una cartella dell'utente finta.
    #[cfg(unix)]
    #[test]
    fn installs_a_package_into_the_user_folder() {
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join(format!("cedro-upd-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let pack = root.join("pack/cedro-9.9.9-linux-x64");
        std::fs::create_dir_all(&pack).unwrap();
        std::fs::write(pack.join("cedro"), "#!/bin/sh\necho nuovo\n").unwrap();
        std::fs::set_permissions(pack.join("cedro"), std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::write(pack.join("install.sh"), include_str!("../installer/install-linux.sh")).unwrap();
        let archive = root.join("cedro-9.9.9-linux-x64.tar.gz");
        let made = std::process::Command::new("tar").arg("-czf").arg(&archive).arg("-C").arg(root.join("pack")).arg("cedro-9.9.9-linux-x64").status().unwrap();
        assert!(made.success());
        let home = root.join("home");
        let result = with_fake_home(&home, || install_archive(&archive));
        let installed = result.unwrap();
        assert_eq!(installed, home.join(".local/opt/cedro/cedro"));
        assert_eq!(std::fs::read_to_string(&installed).unwrap(), "#!/bin/sh\necho nuovo\n");
        assert!(home.join(".local/bin/cedro").exists());
        // La copia provvisoria (scritta a parte e poi scambiata) non resta nella cartella.
        let leftovers: Vec<_> = std::fs::read_dir(home.join(".local/opt/cedro")).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().contains("nuovo")).collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn prefers_asset_digest() {
        let body = r#"{"tag_name": "0.9.0", "assets": [
            {"name": "Cedro-Setup-0.9.0.exe", "browser_download_url": "https://x/a.exe", "digest": "sha256:abc"}
        ]}"#;
        let asset = parse_release(&for_this_arch(body)).unwrap().installer.unwrap();
        assert_eq!(asset.sha256.as_deref(), Some("abc"));
    }

    #[test]
    fn un_aggiornamento_alla_volta() {
        let primo = comincia().unwrap();
        assert!(avanzamento().is_some());
        // Un secondo clic su «Aggiorna», o il controllo automatico, trova il posto preso.
        assert!(comincia().is_err());
        drop(primo);
        assert!(avanzamento().is_none());
        drop(comincia().unwrap());
    }

    #[test]
    fn un_download_troncato_non_passa() {
        use std::io::Write;
        let body = b"solo un pezzo".to_vec();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/file", listener.local_addr().unwrap());
        let sent = body.clone();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut request = [0u8; 1024];
                let _ = std::io::Read::read(&mut stream, &mut request);
                // Promette 1000 byte e chiude dopo pochi: la connessione caduta a metà.
                let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: 1000\r\nConnection: close\r\n\r\n");
                let _ = stream.write_all(&sent);
            }
        });
        let asset = Asset { name: "cedro-prova-troncato.bin".into(), url, sha256: Some(sha_of(&body)) };
        assert!(download(&asset).is_err());
    }
}
