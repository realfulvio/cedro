use std::fs;
use std::path::Path;

/// Dove va la copia convertita.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dest {
    /// Accanto al file originale.
    Same,
    /// In una sottocartella «Cedro» accanto al file.
    Sub,
    /// Sempre nella cartella `dest_dir`.
    Fixed,
}

/// Le impostazioni di Cedro, nel file `config.txt` (righe `chiave=valore`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub quality: u8,
    pub notify: bool,
    pub update_check: bool,
    /// La ruota al clic destro (Shift, Ctrl o Alt). Spenta di default dalla 0.36: si accende in Impostazioni > Ruota.
    pub wheel: bool,
    pub key_shift: bool,
    pub key_ctrl: bool,
    pub key_alt: bool,
    /// Apre la ruota anche nelle finestre Apri/Salva.
    pub dialogs: bool,
    /// A lavoro finito mostra il file nuovo in Esplora file.
    pub reveal: bool,
    /// Mostra la sottile barra di avanzamento in basso a destra mentre converte.
    pub progress: bool,
    /// Modalità Semplice: i pannelli mostrano solo l'essenziale, le altre opzioni restano a un clic.
    pub simple: bool,
    /// La scelta tra vista Semplice e Completa è già stata proposta (installatore / primo avvio).
    pub view_asked: bool,
    /// Codifica i video con la scheda video, se il PC ne ha una adatta (vedi `accel`).
    pub gpu: bool,
    /// Calcoli con le istruzioni avanzate (AVX-512 su x86, i8mm su ARM), se il processore le ha (vedi `accel`).
    pub avx512: bool,
    pub dest: Dest,
    pub dest_dir: String,
    /// Laboratorio: i micron di un pixel della fotocamera del microscopio con l'obiettivo 10x, come
    /// scritto (per esempio «0,65»); vuoto = non misurato. Gli altri obiettivi si ricavano da questo.
    pub calibrazione_10x: String,
    /// Trascrizione: i termini dei referti veterinari (anatomia patologica) suggeriti al motore.
    pub glossario_vet: bool,
    /// Trascrizione: altre parole da suggerire al motore, separate da virgole (nomi, farmaci, sigle).
    pub glossario_termini: String,
    /// Radiografie per il proprietario: il nome della clinica in cima alla pagina.
    pub nome_clinica: String,
    /// Se il file esiste già lo sostituisce, invece di aggiungere un numero.
    pub replace: bool,
    /// Risoluzione di PDF in JPG, in dpi (100, 144, 200 o 300).
    pub pdf_dpi: u32,
    /// Quanto riduce «Comprimi»: 0 poco, 1 medio, 2 molto.
    pub compress: u8,
    /// Lingua dell'OCR: `auto`, `it` o `en`.
    pub ocr_lang: String,
    /// Pagine al massimo per l'OCR di un PDF; 0 vuol dire tutte.
    pub ocr_max: u32,
    /// Il tema desktop (`ui::theme::ThemeId::key`); ritirati, vuoti o sconosciuti = Melanzana.
    pub ui_theme: String,
    /// Larghezza del pannello di destra (0 = quella di base).
    pub side_w: u16,
    /// La barra delle pagine a sinistra ridotta a sole icone.
    pub rail_small: bool,
    /// Cedro 4 Labs: larghezza della barra e del pannello di destra (0 = quella di base).
    pub lab_rail_w: u16,
    pub lab_side_w: u16,
    /// Cedro 4 Labs: barra delle pagine sempre aperta, pannello delle opzioni agganciato o ridotto,
    /// e dove l'ha messo l'utente («x,y,l,a», vuoto = in alto a destra).
    pub lab_pin: bool,
    pub lab_dock: bool,
    pub lab_pmin: bool,
    pub lab_float: String,
    /// Lingua dell'interfaccia: `auto` (quella del sistema), `it` o `en`.
    pub language: String,
    /// Firma digitale: il doppio clic sui file firmati (.p7m, .p7s, .m7m, .tsd, .tsr, .p7e) apre il visualizzatore.
    pub firma_assoc: bool,
    /// Anche i PDF (se no restano al lettore PDF e si aprono con «Verifica con Cedro»).
    pub firma_pdf: bool,
    /// Controlla online la revoca dei certificati (OCSP e CRL).
    pub firma_online: bool,
    /// Il driver della chiavetta scelto a mano (vuoto = lo cerco da solo).
    pub firma_driver: String,
    /// Formato: 0 automatico (PDF in PDF firmato, gli altri .p7m), 1 tutto .p7m, 2 tutto PDF firmato.
    pub firma_format: u8,
    /// Cosa aggiungere al nome dei PDF firmati («_firmato»).
    pub firma_suffix: String,
    /// File già firmati: 0 firma accanto (parallela), 1 sopra (controfirma), 2 busta nuova.
    pub firma_existing: u8,
    /// Dove salvare i file firmati (vuoto = accanto agli originali).
    pub firma_dir: String,
    /// Firma visibile nei PDF.
    pub firma_visible: bool,
    /// L'immagine del riquadro (stemma o firma scansionata), vuoto = niente.
    pub firma_image: String,
    /// Dove va il riquadro se il PDF non ha lo spazio: 0 ultima pagina in basso a destra, 1 ultima in basso
    /// a sinistra, 2 prima pagina in basso a destra.
    pub firma_corner: u8,
    pub firma_reason: String,
    pub firma_location: String,
    /// Tenere il PIN per tutta la coda (sempre: lo si dimentica alla fine), o chiederlo a ogni file.
    pub firma_keep_pin: bool,
    /// Avvisare 3 mesi, 1 mese e 1 settimana prima che scada il certificato.
    pub firma_remind: bool,
    /// Video dal web, registrazioni GoToWebinar: nome, cognome ed email che l'organizzatore chiede
    /// per aprire la registrazione. Li scrive l'utente; vuoti finché non li scrive.
    pub webinar_nome: String,
    pub webinar_cognome: String,
    pub webinar_email: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            quality: 82,
            notify: true,
            update_check: true,
            wheel: false,
            key_shift: true,
            key_ctrl: true,
            key_alt: true,
            dialogs: true,
            reveal: false,
            progress: true,
            // Si parte dalla vista Semplice; una nuova installazione Labs usa la Completa (`passa_a_tema`).
            simple: true,
            view_asked: false,
            gpu: true,
            avx512: true,
            dest: Dest::Same,
            dest_dir: String::new(),
            calibrazione_10x: String::new(),
            glossario_vet: false,
            glossario_termini: String::new(),
            nome_clinica: String::new(),
            replace: false,
            pdf_dpi: 144,
            compress: 1,
            ocr_lang: "auto".into(),
            ocr_max: 100,
            ui_theme: String::new(),
            side_w: 0,
            rail_small: false,
            lab_rail_w: 0,
            lab_side_w: 0,
            lab_pin: false,
            lab_dock: false,
            lab_pmin: false,
            lab_float: String::new(),
            language: "auto".into(),
            firma_assoc: true,
            firma_pdf: false,
            firma_online: true,
            firma_driver: String::new(),
            firma_format: 0,
            firma_suffix: "_firmato".into(),
            firma_existing: 0,
            firma_dir: String::new(),
            firma_visible: true,
            firma_image: String::new(),
            firma_corner: 0,
            firma_reason: String::new(),
            firma_location: String::new(),
            webinar_nome: String::new(),
            webinar_cognome: String::new(),
            webinar_email: String::new(),
            firma_keep_pin: true,
            firma_remind: true,
        }
    }
}

fn flag(value: &str) -> Option<bool> {
    match value.trim() {
        "1" | "true" | "si" | "sì" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

impl Settings {
    /// Il fattore di scala per disegnare un PDF alla risoluzione scelta (72 dpi sono 1.0).
    pub fn pdf_scale(&self) -> f32 {
        self.pdf_dpi as f32 / 72.0
    }

    /// Il tetto di qualità JPEG di «Comprimi».
    pub fn compress_quality(&self) -> u8 {
        match self.compress {
            0 => 75,
            2 => 45,
            _ => 62,
        }
    }

    /// Le pagine al massimo per l'OCR di un PDF.
    pub fn ocr_pages(&self) -> usize {
        if self.ocr_max == 0 {
            usize::MAX
        } else {
            self.ocr_max as usize
        }
    }

    /// Il glossario per il motore della trascrizione: «veterinaria», le parole scritte, o tutti e due.
    pub fn glossario(&self) -> Option<String> {
        let mut g = Vec::new();
        if self.glossario_vet {
            g.push("veterinaria".to_string());
        }
        if !self.glossario_termini.trim().is_empty() {
            g.push(self.glossario_termini.trim().to_string());
        }
        (!g.is_empty()).then(|| g.join(", "))
    }

    pub fn parse(text: &str) -> Settings {
        let mut s = Settings::default();
        // Il Blocco note salva con il BOM: senza toglierlo la prima chiave non verrebbe riconosciuta.
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        for line in text.lines() {
            let Some((key, value)) = line.trim().split_once('=') else { continue };
            let value = value.trim();
            match key.trim() {
                "quality" => {
                    if let Ok(n) = value.parse::<u8>() {
                        s.quality = n.clamp(40, 95);
                    }
                }
                "notify" => s.notify = flag(value).unwrap_or(s.notify),
                "update_check" => s.update_check = flag(value).unwrap_or(s.update_check),
                "wheel" => s.wheel = flag(value).unwrap_or(s.wheel),
                "key_shift" => s.key_shift = flag(value).unwrap_or(s.key_shift),
                "key_ctrl" => s.key_ctrl = flag(value).unwrap_or(s.key_ctrl),
                "key_alt" => s.key_alt = flag(value).unwrap_or(s.key_alt),
                "dialogs" => s.dialogs = flag(value).unwrap_or(s.dialogs),
                "reveal" => s.reveal = flag(value).unwrap_or(s.reveal),
                "progress" => s.progress = flag(value).unwrap_or(s.progress),
                "simple" => s.simple = flag(value).unwrap_or(s.simple),
                "view_asked" => s.view_asked = flag(value).unwrap_or(s.view_asked),
                "gpu" => s.gpu = flag(value).unwrap_or(s.gpu),
                "avx512" => s.avx512 = flag(value).unwrap_or(s.avx512),
                "replace" => s.replace = flag(value).unwrap_or(s.replace),
                "dest" => {
                    s.dest = match value {
                        "sub" => Dest::Sub,
                        "fixed" => Dest::Fixed,
                        "same" => Dest::Same,
                        _ => s.dest,
                    }
                }
                "dest_dir" => s.dest_dir = value.to_string(),
                "calibrazione_10x" => s.calibrazione_10x = value.trim().to_string(),
                "glossario_vet" => s.glossario_vet = flag(value).unwrap_or(s.glossario_vet),
                "glossario_termini" => s.glossario_termini = value.trim().to_string(),
                "nome_clinica" => s.nome_clinica = value.trim().to_string(),
                "pdf_dpi" => {
                    if let Ok(n) = value.parse::<u32>() {
                        s.pdf_dpi = n.clamp(72, 300);
                    }
                }
                "compress" => {
                    if let Ok(n) = value.parse::<u8>() {
                        s.compress = n.min(2);
                    }
                }
                "firma_assoc" => s.firma_assoc = flag(value).unwrap_or(s.firma_assoc),
                "firma_pdf" => s.firma_pdf = flag(value).unwrap_or(s.firma_pdf),
                "firma_online" => s.firma_online = flag(value).unwrap_or(s.firma_online),
                "firma_driver" => s.firma_driver = value.to_string(),
                "firma_format" => s.firma_format = value.parse::<u8>().unwrap_or(0).min(2),
                "firma_suffix" => s.firma_suffix = value.to_string(),
                "firma_existing" => s.firma_existing = value.parse::<u8>().unwrap_or(0).min(2),
                "firma_dir" => s.firma_dir = value.to_string(),
                "firma_visible" => s.firma_visible = flag(value).unwrap_or(s.firma_visible),
                "firma_image" => s.firma_image = value.to_string(),
                "firma_corner" => s.firma_corner = value.parse::<u8>().unwrap_or(0).min(2),
                "firma_reason" => s.firma_reason = value.to_string(),
                "firma_location" => s.firma_location = value.to_string(),
                "webinar_nome" => s.webinar_nome = value.trim().to_string(),
                "webinar_cognome" => s.webinar_cognome = value.trim().to_string(),
                "webinar_email" => s.webinar_email = value.trim().to_string(),
                "firma_keep_pin" => s.firma_keep_pin = flag(value).unwrap_or(s.firma_keep_pin),
                "firma_remind" => s.firma_remind = flag(value).unwrap_or(s.firma_remind),
                "ui_theme" => s.ui_theme = value.to_string(),
                "side_w" => s.side_w = value.parse::<u16>().unwrap_or(0).min(2000),
                "rail_small" => s.rail_small = flag(value).unwrap_or(s.rail_small),
                "lab_rail_w" => s.lab_rail_w = value.parse::<u16>().unwrap_or(0).min(2000),
                "lab_side_w" => s.lab_side_w = value.parse::<u16>().unwrap_or(0).min(2000),
                "lab_pin" => s.lab_pin = flag(value).unwrap_or(s.lab_pin),
                "lab_dock" => s.lab_dock = flag(value).unwrap_or(s.lab_dock),
                "lab_pmin" => s.lab_pmin = flag(value).unwrap_or(s.lab_pmin),
                "lab_float" => s.lab_float = value.chars().filter(|c| c.is_ascii_digit() || matches!(c, ',' | '-' | '.')).take(40).collect(),
                "language" if crate::i18n::is_setting(value) => s.language = value.to_string(),
                "ocr_lang" if matches!(value, "auto" | "it" | "en") => s.ocr_lang = value.to_string(),
                "ocr_max" => {
                    if let Ok(n) = value.parse::<u32>() {
                        s.ocr_max = n;
                    }
                }
                _ => {}
            }
        }
        s
    }

    /// Riscrive le chiavi note e lascia al loro posto le altre righe del file.
    pub fn merge_into(&self, old: &str) -> String {
        let b = |v: bool| if v { "1" } else { "0" };
        let dest = match self.dest {
            Dest::Same => "same",
            Dest::Sub => "sub",
            Dest::Fixed => "fixed",
        };
        let pairs = [
            ("quality", self.quality.clamp(40, 95).to_string()),
            ("notify", b(self.notify).into()),
            ("update_check", b(self.update_check).into()),
            ("wheel", b(self.wheel).into()),
            ("key_shift", b(self.key_shift).into()),
            ("key_ctrl", b(self.key_ctrl).into()),
            ("key_alt", b(self.key_alt).into()),
            ("dialogs", b(self.dialogs).into()),
            ("reveal", b(self.reveal).into()),
            ("progress", b(self.progress).into()),
            ("simple", b(self.simple).into()),
            ("view_asked", b(self.view_asked).into()),
            ("gpu", b(self.gpu).into()),
            ("avx512", b(self.avx512).into()),
            ("replace", b(self.replace).into()),
            ("dest", dest.into()),
            ("dest_dir", self.dest_dir.clone()),
            ("calibrazione_10x", self.calibrazione_10x.clone()),
            ("glossario_vet", b(self.glossario_vet).into()),
            ("glossario_termini", self.glossario_termini.clone()),
            ("nome_clinica", self.nome_clinica.clone()),
            ("pdf_dpi", self.pdf_dpi.to_string()),
            ("compress", self.compress.to_string()),
            ("ocr_lang", self.ocr_lang.clone()),
            ("ocr_max", self.ocr_max.to_string()),
            ("ui_theme", self.ui_theme.clone()),
            ("side_w", self.side_w.to_string()),
            ("rail_small", b(self.rail_small).into()),
            ("lab_rail_w", self.lab_rail_w.to_string()),
            ("lab_side_w", self.lab_side_w.to_string()),
            ("lab_pin", b(self.lab_pin).into()),
            ("lab_dock", b(self.lab_dock).into()),
            ("lab_pmin", b(self.lab_pmin).into()),
            ("lab_float", self.lab_float.clone()),
            ("language", self.language.clone()),
            ("firma_assoc", b(self.firma_assoc).into()),
            ("firma_pdf", b(self.firma_pdf).into()),
            ("firma_online", b(self.firma_online).into()),
            ("firma_driver", self.firma_driver.clone()),
            ("firma_format", self.firma_format.to_string()),
            ("firma_suffix", self.firma_suffix.clone()),
            ("firma_existing", self.firma_existing.to_string()),
            ("firma_dir", self.firma_dir.clone()),
            ("firma_visible", b(self.firma_visible).into()),
            ("firma_image", self.firma_image.clone()),
            ("firma_corner", self.firma_corner.to_string()),
            ("firma_reason", self.firma_reason.clone()),
            ("firma_location", self.firma_location.clone()),
            ("webinar_nome", self.webinar_nome.clone()),
            ("webinar_cognome", self.webinar_cognome.clone()),
            ("webinar_email", self.webinar_email.clone()),
            ("firma_keep_pin", b(self.firma_keep_pin).into()),
            ("firma_remind", b(self.firma_remind).into()),
            ("ui_schema", UI_SCHEMA.to_string()),
        ];
        let mut out: Vec<String> = old.strip_prefix('\u{feff}').unwrap_or(old)
            .lines()
            .filter(|line| !pairs.iter().any(|(k, _)| line.trim().split_once('=').is_some_and(|(key, _)| key.trim() == *k)))
            .map(str::to_string)
            .collect();
        out.extend(pairs.iter().map(|(k, v)| format!("{k}={v}")));
        out.join("\n") + "\n"
    }

    pub fn load_from(path: &Path) -> Settings {
        read_config(path).map(|t| Settings::parse(&t)).unwrap_or_default()
    }

    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        use std::io::Write;
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let old = read_config(path).unwrap_or_default();
        // Prima un file a parte, scritto davvero sul disco, poi lo scambio: se il PC si spegne a metà,
        // le impostazioni non vanno perse.
        // Un nome per ogni salvataggio: due Cedro (la ruota e le Impostazioni) non scrivono nello stesso file.
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let temp = path.with_extension(format!("txt.{}-{n}.tmp", std::process::id()));
        let written = fs::File::create(&temp).and_then(|mut file| {
            file.write_all(self.merge_into(&old).as_bytes())?;
            file.sync_all()
        });
        written.and_then(|()| fs::rename(&temp, path)).inspect_err(|_| {
            let _ = fs::remove_file(&temp);
        })
    }
}

/// Il config.txt come testo, anche se salvato col Blocco note in ANSI o in UTF-16: con `read_to_string`
/// un file non UTF-8 riportava tutto ai valori di partenza, e il salvataggio dopo cancellava il resto.
fn read_config(path: &Path) -> Option<String> {
    fs::read(path).ok().map(|bytes| crate::engine::decode_text(&bytes))
}

/// Chi aveva la vecchia edizione Comune di Bondeno e passa a questa: l'installatore (o il pacchetto per Linux)
/// lascia questo file nella cartella delle impostazioni. Ora migra a Melanzana, mantenendo la vista.
pub const DA_BONDENO: &str = "da-bondeno";

/// Chi nell'installatore sceglie «Cedro 4 Labs» (o lo installa con `/TEMA=labs`, `./install.sh --labs`):
/// stesso meccanismo, il tema Cedro 4 Labs si accende al primo avvio.
pub const DA_LABS: &str = "da-labs";

/// La versione delle impostazioni dell'aspetto: 3 = catalogo desktop ridotto a cinque temi.
const UI_SCHEMA: u32 = 3;

/// Se c'è il file `marker` in `dir`: sceglie il tema `chiave` nelle impostazioni e toglie il file.
fn passa_a_tema(dir: &Path, marker: &str, chiave: &str) {
    let marker = dir.join(marker);
    if !marker.is_file() {
        return;
    }
    let path = dir.join("config.txt");
    let nuove = !path.is_file();
    let mut s = Settings::load_from(&path);
    s.ui_theme = chiave.to_string();
    // Solo una nuova installazione Labs parte dalla vista Completa.
    if nuove && chiave == crate::ui::theme::ThemeId::CedroLabs.key() {
        s.simple = false;
    }
    // Il file si toglie solo se la scelta è stata scritta: altrimenti ci si riprova al prossimo avvio.
    if s.save_to(&path).is_ok() {
        let _ = fs::remove_file(&marker);
    }
}

/// I file lasciati dall'installatore: Bondeno, poi Cedro 4 Labs (se ci sono tutti e due vale l'ultimo).
fn passa_a_bondeno(dir: &Path) {
    // Labs ha precedenza anche se entrambi i marker arrivano in una cartella nuova.
    // Non creare prima una configurazione Simple dal marker della vecchia edizione.
    if !dir.join("config.txt").exists() && dir.join(DA_LABS).is_file() {
        passa_a_tema(dir, DA_LABS, crate::ui::theme::ThemeId::CedroLabs.key());
        if !dir.join(DA_LABS).exists(){let _=fs::remove_file(dir.join(DA_BONDENO));}
        return;
    }
    passa_a_tema(dir, DA_BONDENO, crate::ui::theme::ThemeId::Cedro.key());
    passa_a_tema(dir, DA_LABS, crate::ui::theme::ThemeId::CedroLabs.key());
}

/// Normalizza soltanto il tema: qualità, vista e tutte le altre preferenze restano intatte.
fn normalizza_tema_desktop(s: &mut Settings) -> bool {
    let key = crate::ui::theme::ThemeId::from_key(&s.ui_theme).key();
    if s.ui_theme == key {
        return false;
    }
    s.ui_theme = key.to_string();
    true
}

/// Percorso reale di avvio, con una directory esplicita per poterlo provare senza cambiare HOME.
/// La migrazione è idempotente e intercetta anche una vecchia chiave riscritta da un'altra istanza.
fn read_settings_in(dir: &Path) -> Settings {
    if !cfg!(target_os = "android") {
        passa_a_bondeno(dir);
    }
    let path = dir.join("config.txt");
    let mut s = Settings::load_from(&path);
    if !cfg!(target_os = "android") && normalizza_tema_desktop(&mut s) {
        // Anche se il disco non è scrivibile, l'app usa subito il tema valido; al prossimo avvio riprova.
        let _ = s.save_to(&path);
    }
    s
}

fn write_settings_in(s: &Settings, dir: &Path) -> std::io::Result<()> {
    let mut s = s.clone();
    if !cfg!(target_os = "android") {
        normalizza_tema_desktop(&mut s);
    }
    s.save_to(&dir.join("config.txt"))
}

pub fn read_settings() -> Settings {
    let s = read_settings_in(&crate::config_dir());
    crate::edizione::segui_tema(&s.ui_theme);
    crate::i18n::segui(&s.language);
    s
}

pub fn write_settings(s: &Settings) -> std::io::Result<()> {
    crate::edizione::segui_tema(&s.ui_theme);
    crate::i18n::segui(&s.language);
    write_settings_in(s, &crate::config_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_when_empty() {
        assert_eq!(Settings::parse(""), Settings::default());
    }

    #[test]
    fn reads_values_and_clamps_quality() {
        let s = Settings::parse("quality=99\nnotify=0\nkey_alt = off\nupdate_check=1\n");
        assert_eq!(s.quality, 95);
        assert!(!s.notify && !s.key_alt && s.update_check && s.key_shift);
    }

    #[test]
    fn the_wheel_is_off_unless_turned_on() {
        // Anche chi aggiorna da una versione che non scriveva la chiave la trova spenta.
        assert!(!Settings::parse("key_shift=1\nkey_ctrl=1\n").wheel);
        let on = Settings::parse("wheel=1\n");
        assert!(on.wheel);
        assert!(Settings::parse(&on.merge_into("")).wheel);
    }

    #[test]
    fn a_file_saved_with_bom_still_reads_its_first_key() {
        assert!(!Settings::parse("\u{feff}progress=0\nnotify=0\n").progress);
    }

    #[test]
    fn a_file_saved_as_ansi_or_utf16_keeps_its_values() {
        let dir = std::env::temp_dir().join(format!("cedro-settings-{}-{:?}", std::process::id(), std::thread::current().id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.txt");
        // ANSI (Windows-1252): «ò» è un byte solo, non UTF-8.
        let mut ansi = b"quality=60\nfuturo=si\ndest_dir=C:\\Users\\Niccol".to_vec();
        ansi.extend_from_slice(&[0xF2]);
        ansi.extend_from_slice(b"\\Convertiti\n");
        fs::write(&path, &ansi).unwrap();
        let s = Settings::load_from(&path);
        assert_eq!((s.quality, s.dest_dir.as_str()), (60, "C:\\Users\\Niccolò\\Convertiti"));
        s.save_to(&path).unwrap();
        let saved = fs::read_to_string(&path).unwrap();
        assert!(saved.contains("futuro=si") && saved.contains("quality=60"), "{saved}");
        // UTF-16 con BOM («Unicode» nel Blocco note).
        let mut utf16 = vec![0xFF, 0xFE];
        utf16.extend("quality=70\r\n".encode_utf16().flat_map(u16::to_le_bytes));
        fs::write(&path, &utf16).unwrap();
        assert_eq!(Settings::load_from(&path).quality, 70);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ignores_garbage() {
        let s = Settings::parse("quality=abc\nnotify=forse\n# nota\n=1\n");
        assert_eq!(s, Settings::default());
    }

    #[test]
    fn reads_new_options() {
        let s = Settings::parse("dest=fixed\ndest_dir=D:\\Convertiti\nreplace=1\npdf_dpi=999\ncompress=2\nocr_lang=en\nocr_max=0\n");
        assert_eq!(s.dest, Dest::Fixed);
        assert_eq!(s.dest_dir, "D:\\Convertiti");
        assert!(s.replace);
        assert_eq!(s.pdf_dpi, 300);
        assert_eq!(s.compress_quality(), 45);
        assert_eq!(s.ocr_lang, "en");
        assert_eq!(s.ocr_pages(), usize::MAX);
        assert_eq!(Settings::parse(&s.merge_into("")), s);
    }

    #[test]
    fn simple_mode_is_on_by_default_and_round_trips() {
        assert!(Settings::default().simple);
        let mut s = Settings::default();
        s.simple = false;
        assert!(!Settings::parse(&s.merge_into("")).simple);
        let mut s = Settings::default();
        s.simple = true;
        assert!(Settings::parse(&s.merge_into("")).simple);
        assert!(!Settings::default().view_asked);
        s.view_asked = true;
        assert!(Settings::parse(&s.merge_into("")).view_asked);
    }

    #[test]
    fn ocr_lang_ignores_unknown() {
        assert_eq!(Settings::parse("ocr_lang=klingon").ocr_lang, "auto");
    }

    #[test]
    fn merge_keeps_unknown_lines_and_replaces_known() {
        let mut s = Settings::default();
        s.quality = 70;
        s.notify = false;
        let text = s.merge_into("quality=82\nfuturo=x\nnotify=1\n");
        assert!(text.contains("futuro=x\n"));
        assert_eq!(text.matches("quality=").count(), 1);
        assert_eq!(Settings::parse(&text), s);
    }
}

#[cfg(test)]
mod theme_tests {
    use super::*;

    #[test]
    fn ui_theme_round_trips_and_keeps_other_lines() {
        let old = "\u{feff}simple=1\nmia_chiave=resta\nui_theme=cedro-notte\n";
        let mut s = Settings::parse(old);
        assert!(s.simple);
        assert_eq!(s.ui_theme, "cedro-notte");
        s.ui_theme = "cedro-bosco".into();
        let text = s.merge_into(old);
        assert!(text.contains("mia_chiave=resta"));
        assert_eq!(text.matches("ui_theme=").count(), 1);
        assert!(text.contains("ui_schema=3"));
        assert_eq!(Settings::parse(&text).ui_theme, "cedro-bosco");
        // Un file vecchio, senza le chiavi nuove, resta com'era.
        assert_eq!(Settings::parse("simple=0\n").ui_theme, "");
    }
}

#[cfg(all(test, not(target_os = "android")))]
mod desktop_theme_tests {
    use super::*;
    use crate::ui::theme::THEMES;

    fn temporary_dir(name: &str) -> std::path::PathBuf {
        crate::engine::private_temp_dir(name).unwrap()
    }

    fn assert_only_theme_changed(before: &Settings, after: &Settings, key: &str) {
        let mut expected = before.clone();
        expected.ui_theme = key.to_string();
        assert_eq!(&expected, after);
    }

    #[test]
    fn startup_migrates_retired_themes_and_preserves_every_other_preference() {
        let dir = temporary_dir("cedro-temi-startup");
        let path = dir.join("config.txt");
        for key in ["windows-essenziale", "percorso-guidato", "cedro-compatto", "banco-di-lavoro", "documento-al-centro", "bondeno", "sconosciuto", ""] {
            for schema in ["", "ui_schema=1\n", "ui_schema=2\n", "ui_schema=3\n"] {
                for simple in [0, 1] {
                    let old = format!("\u{feff}# preferenze personali\nquality=70\nsimple={simple}\nview_asked=0\nui_theme={key}\n{schema}wheel=1\nnotify=0\ndest=fixed\ndest_dir=C:\\Convertiti\npdf_dpi=300\nocr_lang=en\nlanguage=de\nfirma_suffix=_mio\ncaso=V-2026-0457\ncronologia=resta\nweb=resta\nmia_chiave=resta\n");
                    fs::write(&path, &old).unwrap();
                    let before = Settings::parse(&old);
                    let loaded = read_settings_in(&dir);
                    assert_only_theme_changed(&before, &loaded, "cedro");
                    let migrated = fs::read_to_string(&path).unwrap();
                    assert!(migrated.contains("ui_theme=cedro\n"), "{key}/{schema}");
                    assert!(migrated.contains("ui_schema=3\n"));
                    for line in ["# preferenze personali", "caso=V-2026-0457", "cronologia=resta", "web=resta", "mia_chiave=resta"] {
                        assert!(migrated.contains(line), "{line}");
                    }
                    assert_eq!(migrated.matches("ui_theme=").count(), 1);
                    assert_eq!(read_settings_in(&dir), loaded);
                    assert_eq!(fs::read_to_string(&path).unwrap(), migrated, "migrazione idempotente");
                }
            }
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn startup_migrates_bom_and_utf16_configs_without_duplicate_theme_keys() {
        let dir = temporary_dir("cedro-temi-codifiche");
        let path = dir.join("config.txt");
        let text = "ui_theme=bondeno\r\nquality=70\r\nsimple=0\r\nview_asked=1\r\nfuturo=conservato\r\n";
        let mut utf16 = vec![0xFF, 0xFE];
        utf16.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
        for bytes in [format!("\u{feff}{text}").into_bytes(), utf16] {
            fs::write(&path, bytes).unwrap();
            let before = Settings::load_from(&path);
            assert_only_theme_changed(&before, &read_settings_in(&dir), "cedro");
            let migrated = fs::read_to_string(&path).unwrap();
            assert_eq!(migrated.matches("ui_theme=").count(), 1);
            assert!(!migrated.contains("bondeno"));
            assert!(migrated.contains("futuro=conservato"));
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn valid_desktop_themes_round_trip_on_startup_and_save() {
        let dir = temporary_dir("cedro-temi-validi");
        let path = dir.join("config.txt");
        for theme in THEMES {
            for simple in [false, true] {
                fs::write(&path, format!("ui_theme={}\nsimple={}\nview_asked=1\nquality=65\nui_schema=1\nfuturo=resta\n", theme.key(), u8::from(simple))).unwrap();
                let before = Settings::load_from(&path);
                assert_eq!(read_settings_in(&dir), before);
                write_settings_in(&before, &dir).unwrap();
                assert_eq!(read_settings_in(&dir), before);
                assert!(fs::read_to_string(&path).unwrap().contains("futuro=resta"));
            }
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn saving_a_retired_theme_never_persists_it_or_loses_unknown_lines() {
        let dir = temporary_dir("cedro-temi-salvataggio");
        let path = dir.join("config.txt");
        for key in ["windows-essenziale", "percorso-guidato", "cedro-compatto", "banco-di-lavoro", "documento-al-centro", "bondeno", "sconosciuto", ""] {
            for simple in [false, true] {
                fs::write(&path, "caso=caso-personale\ncronologia=conservata\nweb=conservato\n").unwrap();
                let s = Settings { ui_theme: key.into(), quality: 75, simple, view_asked: true, ..Settings::default() };
                write_settings_in(&s, &dir).unwrap();
                assert_only_theme_changed(&s, &read_settings_in(&dir), "cedro");
                assert_eq!(s.ui_theme, key, "il salvataggio non modifica l'oggetto del chiamante");
                let saved = fs::read_to_string(&path).unwrap();
                for line in ["caso=caso-personale", "cronologia=conservata", "web=conservato"] {
                    assert!(saved.contains(line));
                }
            }
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn bondeno_installer_marker_migrates_to_melanzana_and_keeps_the_chosen_view() {
        let dir = temporary_dir("cedro-marker-bondeno");
        let path = dir.join("config.txt");
        for simple in [0, 1] {
            fs::write(&path, format!("quality=70\nsimple={simple}\nview_asked=1\nui_theme=bondeno\nui_schema=1\nfuturo=resta\n")).unwrap();
            let before = Settings::load_from(&path);
            fs::write(dir.join(DA_BONDENO), "").unwrap();
            assert_only_theme_changed(&before, &read_settings_in(&dir), "cedro");
            assert!(!dir.join(DA_BONDENO).exists());
            assert!(fs::read_to_string(&path).unwrap().contains("futuro=resta"));
        }
        fs::remove_file(&path).unwrap();
        fs::write(dir.join(DA_BONDENO), "").unwrap();
        let new = read_settings_in(&dir);
        assert_eq!(new.ui_theme, "cedro");
        assert_eq!(new.simple, Settings::default().simple);
        assert!(!dir.join(DA_BONDENO).exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn labs_installer_marker_still_works_and_preserves_existing_preferences() {
        let dir = temporary_dir("cedro-marker-labs");
        let path = dir.join("config.txt");
        fs::write(&path, "quality=70\nsimple=1\nview_asked=1\nui_theme=bondeno\nfuturo=resta\n").unwrap();
        let before = Settings::load_from(&path);
        fs::write(dir.join(DA_BONDENO), "").unwrap();
        fs::write(dir.join(DA_LABS), "").unwrap();
        assert_only_theme_changed(&before, &read_settings_in(&dir), "cedro-labs");
        assert!(!dir.join(DA_BONDENO).exists() && !dir.join(DA_LABS).exists());
        assert!(fs::read_to_string(&path).unwrap().contains("futuro=resta"));
        fs::remove_file(&path).unwrap();
        fs::write(dir.join(DA_LABS), "").unwrap();
        fs::write(dir.join(DA_BONDENO), "").unwrap();
        let new = read_settings_in(&dir);
        assert_eq!((new.ui_theme.as_str(), new.simple), ("cedro-labs", false));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn failed_marker_save_keeps_the_marker_for_retry() {
        let dir = temporary_dir("cedro-marker-retry");
        fs::create_dir(dir.join("config.txt")).unwrap();
        fs::write(dir.join(DA_BONDENO), "").unwrap();
        read_settings_in(&dir);
        assert!(dir.join(DA_BONDENO).is_file());
        fs::remove_dir(dir.join("config.txt")).unwrap();
        assert_eq!(read_settings_in(&dir).ui_theme, "cedro");
        assert!(!dir.join(DA_BONDENO).exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
