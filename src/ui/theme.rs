//! I temi della versione standard: come sono disposte le finestre e con quali colori.
//! Il logo Spicchio è lo stesso in tutti; cambiano disposizione e palette (kit «temi e logo»).
//! La vista (Semplice o Completa) è un'altra scelta: è l'impostazione `simple` di sempre.

use super::gfx::Rgb;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(not(target_os="android"), derive(Debug))]
pub enum ThemeId {
    /// Il Cedro di partenza (2026): cornice scura melanzana, attività a sinistra con le icone a gradiente,
    /// il file grande al centro sopra un alone dei suoi colori e un pannello chiaro con tutti i comandi.
    /// `CedroNotte`, `CedroBosco` e `CedroCarta` sono la stessa disposizione con un'altra tinta.
    Cedro,
    CedroNotte,
    CedroBosco,
    CedroCarta,
    /// La stessa disposizione tutta chiara: cornice perla, zona del file e pannelli bianchi, l'alone in pastello.
    CedroPulito,
    WindowsEssenziale,
    PercorsoGuidato,
    CedroCompatto,
    BancoDiLavoro,
    DocumentoAlCentro,
    /// Comune di Bondeno: la disposizione di «Windows essenziale» con i colori e il carattere del sito del
    /// Comune e lo stemma accanto al logo (e in Impostazioni, guida, menu dell'icona).
    Bondeno,
    /// Cedro 4 Labs: la disposizione di «Windows essenziale» pensata per i laboratori (biotech, ricerca,
    /// veterinaria) e il loro ufficio: colori da bancone, bersagli grandi, niente YouTube né video dal web.
    CedroLabs,
    /// Cedro 4 Labs tutto chiaro, con l'ottanio al posto del viola. Le immagini nate sul nero restano al buio.
    LabsPulito,
}
#[cfg(target_os="android")]
impl std::fmt::Debug for ThemeId {
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result {f.write_str(self.key())}
}


/// I soli temi selezionabili sul desktop (Linux e Windows).
pub const THEMES: [ThemeId; 7] = [
    ThemeId::Cedro,
    ThemeId::CedroNotte,
    ThemeId::CedroBosco,
    ThemeId::CedroCarta,
    ThemeId::CedroPulito,
    ThemeId::CedroLabs,
    ThemeId::LabsPulito,
];

/// Catalogo Android, anche quando il renderer del telefono viene compilato su host desktop.
/// I cinque aspetti precedenti restano disponibili sul telefono; Bondeno e Labs sono esclusi.
pub const ANDROID_THEMES: [ThemeId; 9] = [
    ThemeId::Cedro,
    ThemeId::CedroNotte,
    ThemeId::CedroBosco,
    ThemeId::CedroCarta,
    ThemeId::WindowsEssenziale,
    ThemeId::PercorsoGuidato,
    ThemeId::CedroCompatto,
    ThemeId::BancoDiLavoro,
    ThemeId::DocumentoAlCentro,
];

impl ThemeId {
    /// Il nome scritto in config.txt (`ui_theme=`).
    pub fn key(self) -> &'static str {
        match self {
            ThemeId::Cedro => "cedro",
            ThemeId::CedroNotte => "cedro-notte",
            ThemeId::CedroBosco => "cedro-bosco",
            ThemeId::CedroCarta => "cedro-carta",
            ThemeId::CedroPulito => "cedro-pulito",
            ThemeId::LabsPulito => "labs-pulito",
            ThemeId::WindowsEssenziale => "windows-essenziale",
            ThemeId::PercorsoGuidato => "percorso-guidato",
            ThemeId::CedroCompatto => "cedro-compatto",
            ThemeId::BancoDiLavoro => "banco-di-lavoro",
            ThemeId::DocumentoAlCentro => "documento-al-centro",
            ThemeId::Bondeno => crate::edizione::CHIAVE_TEMA,
            ThemeId::CedroLabs => "cedro-labs",
        }
    }

    /// Ingresso desktop: temi ritirati, valori sconosciuti e vuoti diventano Melanzana.
    pub fn from_key(key: &str) -> ThemeId {
        THEMES.into_iter().find(|t| t.key() == key.trim()).unwrap_or(ThemeId::Cedro)
    }

    /// Ingresso Android esplicito: conserva i temi del telefono anche nei test su Linux/Windows.
    pub fn from_android_key(key: &str) -> ThemeId {
        ANDROID_THEMES.into_iter().find(|t| t.key() == key.trim()).unwrap_or(ThemeId::Cedro)
    }

    /// Il Cedro di partenza, in una delle sue cinque tinte.
    pub fn is_cedro(self) -> bool {
        matches!(self, ThemeId::Cedro | ThemeId::CedroNotte | ThemeId::CedroBosco | ThemeId::CedroCarta | ThemeId::CedroPulito)
    }

    /// Cedro 4 Labs, scuro o pulito: stessa disposizione, stessi comandi.
    pub fn is_labs(self) -> bool {
        matches!(self, ThemeId::CedroLabs | ThemeId::LabsPulito)
    }

    /// I due temi tutti chiari.
    pub fn pulito(self) -> bool {
        matches!(self, ThemeId::CedroPulito | ThemeId::LabsPulito)
    }

    /// Le disposizioni a pagine (la barra con le icone a gradiente, il file al centro, il pannello a destra).
    pub fn paged(self) -> bool {
        self.is_cedro() || self.is_labs()
    }

    /// I colori della cornice di questo tema (solo per le disposizioni a pagine).
    pub fn tint(self) -> &'static Tint {
        match self {
            ThemeId::CedroNotte => &TINT_NOTTE,
            ThemeId::CedroBosco => &TINT_BOSCO,
            ThemeId::CedroCarta => &TINT_CARTA,
            ThemeId::CedroPulito => &TINT_PULITO,
            ThemeId::LabsPulito => &TINT_LABS_PULITO,
            _ => &TINT_MELANZANA,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            ThemeId::Cedro => "Cedro · Melanzana",
            ThemeId::CedroNotte => "Cedro · Notte",
            ThemeId::CedroBosco => "Cedro · Bosco",
            ThemeId::CedroCarta => "Cedro · Carta",
            ThemeId::CedroPulito => "Cedro · Pulito",
            ThemeId::LabsPulito => "Cedro for Labs · Pulito",
            ThemeId::WindowsEssenziale => "Windows essenziale",
            ThemeId::PercorsoGuidato => "Percorso guidato",
            ThemeId::CedroCompatto => "Cedro compatto",
            ThemeId::BancoDiLavoro => "Banco di lavoro",
            ThemeId::DocumentoAlCentro => "Documento al centro",
            #[cfg(not(target_os="android"))]
            ThemeId::Bondeno => "Comune di Bondeno",
            #[cfg(target_os="android")]
            ThemeId::Bondeno => "",
            ThemeId::CedroLabs => "Cedro for Labs",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            ThemeId::Cedro => "Il file al centro, tutti i comandi accanto.",
            ThemeId::CedroNotte => "Lo stesso Cedro, con la cornice blu notte.",
            ThemeId::CedroBosco => "Lo stesso Cedro, con la cornice verde bosco.",
            ThemeId::CedroCarta => "Lo stesso Cedro, con la cornice chiara.",
            ThemeId::CedroPulito => "Tutto chiaro: bianco perla, e i colori li mettono i file.",
            ThemeId::LabsPulito => "Tutto chiaro, come un bancone in ordine.",
            ThemeId::WindowsEssenziale => "Attività a sinistra, coda con ispettore.",
            ThemeId::PercorsoGuidato => "Tre passi: File, Operazione, Salvataggio.",
            ThemeId::CedroCompatto => "Finestrella dall'icona vicino all'orologio.",
            ThemeId::BancoDiLavoro => "Tabella con stati, ispettore a destra.",
            ThemeId::DocumentoAlCentro => "L'originale al centro, opzioni accanto.",
            #[cfg(not(target_os="android"))]
            ThemeId::Bondeno => "Colori e carattere del Comune, con lo stemma.",
            #[cfg(target_os="android")]
            ThemeId::Bondeno => "",
            ThemeId::CedroLabs => "Per laboratori e ricerca: solo gli strumenti utili.",
        }
    }

    pub fn palette(self) -> &'static Palette {
        match self {
            ThemeId::Cedro | ThemeId::CedroCarta => &CEDRO,
            ThemeId::CedroPulito => &CEDRO_PULITO,
            ThemeId::LabsPulito => &LABS_PULITO,
            ThemeId::CedroNotte => &CEDRO_NOTTE,
            ThemeId::CedroBosco => &CEDRO_BOSCO,
            ThemeId::WindowsEssenziale => &ESSENZIALE,
            ThemeId::PercorsoGuidato => &GUIDATO,
            ThemeId::CedroCompatto => &COMPATTO,
            ThemeId::BancoDiLavoro => &BANCO,
            ThemeId::DocumentoAlCentro => &DOCUMENTO,
            ThemeId::Bondeno => &BONDENO,
            ThemeId::CedroLabs => &LABS,
        }
    }

    /// Le attività che il tema mostra nella barra: Cedro 4 Labs non ha YouTube né i video dal web
    /// (in laboratorio non servono); il programma li ha sempre, tornando a un altro tema si rivedono.
    pub fn activities(self) -> &'static [super::model::Activity] {
        use super::model::Activity;
        const LABS: [Activity; 3] = [Activity::Convert, Activity::Transcribe, Activity::Firma];
        match self {
            ThemeId::CedroLabs | ThemeId::LabsPulito => &LABS,
            _ => &Activity::ALL,
        }
    }

    /// Se il tema ha YouTube e i video dal web (Cedro 4 Labs no: la Guida e la scelta della vista li saltano).
    pub fn has_web(self) -> bool {
        !self.is_labs()
    }

    /// Il tema scuro vuole il logo con la scritta chiara.
    pub fn dark(self) -> bool {
        matches!(self, ThemeId::CedroCompatto | ThemeId::BancoDiLavoro)
    }
}

/// I colori di un tema (design-system.json del kit), più due tinte derivate usate dalle tavole.
#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Rgb,
    pub surface: Rgb,
    pub alt: Rgb,
    pub text: Rgb,
    pub muted: Rgb,
    pub primary: Rgb,
    pub on_primary: Rgb,
    pub border: Rgb,
    pub ok: Rgb,
    pub bad: Rgb,
    /// Fondo della zona di lavoro dentro la cornice (appena diverso da `bg`).
    pub work: Rgb,
    /// Voce scelta nella barra di sinistra.
    pub nav_sel: Rgb,
}

const fn hex(v: u32) -> Rgb {
    ((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

pub const ESSENZIALE: Palette = Palette {
    bg: hex(0xF5F8FC),
    surface: hex(0xFFFFFF),
    alt: hex(0xEAF2F9),
    text: hex(0x172B3A),
    muted: hex(0x586B80),
    primary: hex(0x005E8E),
    on_primary: hex(0xFFFFFF),
    border: hex(0xD5E0EC),
    ok: hex(0x1D7A46),
    bad: hex(0xB3261E),
    work: hex(0xFAFCFE),
    nav_sel: hex(0xDCEAF7),
};

pub const GUIDATO: Palette = Palette {
    bg: hex(0xFAF8F3),
    surface: hex(0xFFFEFC),
    alt: hex(0xFFF1E5),
    text: hex(0x142D2C),
    muted: hex(0x687582),
    primary: hex(0xED620C),
    on_primary: hex(0xFFFFFF),
    border: hex(0xE6E1D9),
    ok: hex(0x3F7356),
    bad: hex(0xB3261E),
    work: hex(0xF1EEE8),
    nav_sel: hex(0xFFE9D7),
};

pub const COMPATTO: Palette = Palette {
    bg: hex(0x191F25),
    surface: hex(0x20272D),
    alt: hex(0x29323A),
    text: hex(0xF6F8FA),
    muted: hex(0xB7C1C9),
    primary: hex(0x70EDB4),
    on_primary: hex(0x10271D),
    border: hex(0x3F4B55),
    ok: hex(0x70EDB4),
    bad: hex(0xFF9A9A),
    work: hex(0x161B20),
    nav_sel: hex(0x29323A),
};

pub const BANCO: Palette = Palette {
    bg: hex(0x101D29),
    surface: hex(0x162636),
    alt: hex(0x20374C),
    text: hex(0xF1F6FF),
    muted: hex(0xB5C4D5),
    primary: hex(0x00B8E6),
    on_primary: hex(0x09222D),
    border: hex(0x385269),
    ok: hex(0x13CC7C),
    bad: hex(0xFF999F),
    work: hex(0x0C1722),
    nav_sel: hex(0x1B3247),
};

pub const DOCUMENTO: Palette = Palette {
    bg: hex(0xF7F5F9),
    surface: hex(0xFFFFFF),
    alt: hex(0xF0EAF5),
    text: hex(0x241A31),
    muted: hex(0x6C6578),
    primary: hex(0x663079),
    on_primary: hex(0xFFFFFF),
    border: hex(0xE1DAE7),
    ok: hex(0x2F805C),
    bad: hex(0xAF2543),
    work: hex(0xEDE9F1),
    nav_sel: hex(0xF0EAF5),
};

/// I colori del sito del Comune di Bondeno (gli stessi di `tema::BONDENO`, usati da Impostazioni e guida).
pub const BONDENO: Palette = Palette {
    bg: hex(0xF3F6F9),
    surface: hex(0xFFFFFF),
    alt: hex(0xE3F0F8),
    text: hex(0x191919),
    muted: hex(0x455A64),
    primary: hex(0x005E8E),
    on_primary: hex(0xFFFFFF),
    border: hex(0xD6DEE5),
    ok: hex(0x1D7A46),
    bad: hex(0xB3261E),
    work: hex(0xFFFFFF),
    nav_sel: hex(0xD9E9F4),
};

/// Cedro 4 Labs: i colori del pannello chiaro (comandi, Impostazioni, Guida). La cornice scura
/// con il file sul suo alone la disegna `views::labs` con i colori qui sotto.
pub const LABS: Palette = Palette {
    bg: hex(0xF5F2F9),
    surface: hex(0xFFFFFF),
    alt: hex(0xF3EFF8),
    text: hex(0x30213E),
    muted: hex(0x6A5E79),
    primary: hex(0x793FCB),
    on_primary: hex(0xFFFFFF),
    border: hex(0xE2DCEA),
    ok: hex(0x14845B),
    bad: hex(0xB3261E),
    work: hex(0xFAF8FC),
    nav_sel: hex(0xE9E0F7),
};

/// Il Cedro di partenza: i colori del pannello chiaro dei comandi (e di Impostazioni e Guida).
pub const CEDRO: Palette = Palette {
    bg: hex(0xF5F2F9),
    surface: hex(0xFFFFFF),
    alt: hex(0xF3EFF8),
    text: hex(0x2B1F38),
    muted: hex(0x6A5E79),
    primary: hex(0x793FCB),
    on_primary: hex(0xFFFFFF),
    border: hex(0xE2DCEA),
    ok: hex(0x14845B),
    bad: hex(0xB3261E),
    work: hex(0xFAF8FC),
    nav_sel: hex(0xE9E0F7),
};

pub const CEDRO_NOTTE: Palette = Palette {
    bg: hex(0xF3F6FA),
    surface: hex(0xFFFFFF),
    alt: hex(0xEEF3F8),
    text: hex(0x172B3A),
    muted: hex(0x586B80),
    primary: hex(0x2563B8),
    on_primary: hex(0xFFFFFF),
    border: hex(0xD9E2EC),
    ok: hex(0x14845B),
    bad: hex(0xB3261E),
    work: hex(0xF8FAFC),
    nav_sel: hex(0xDCEAF7),
};

pub const CEDRO_BOSCO: Palette = Palette {
    bg: hex(0xF2F7F4),
    surface: hex(0xFFFFFF),
    alt: hex(0xEEF5F1),
    text: hex(0x16302A),
    muted: hex(0x586F66),
    primary: hex(0x14845B),
    on_primary: hex(0xFFFFFF),
    border: hex(0xD8E5DE),
    ok: hex(0x14845B),
    bad: hex(0xB3261E),
    work: hex(0xF7FAF8),
    nav_sel: hex(0xDCEFE5),
};

/// La cornice di una disposizione a pagine: fondo (con la sfumatura in alto a sinistra), scritte,
/// righe, il verde e il viola del marchio, il fondo della zona del file e il velo sotto il mouse.
pub struct Tint {
    pub frame: Rgb,
    pub frame_hi: Rgb,
    pub line: Rgb,
    pub ink: Rgb,
    pub muted: Rgb,
    /// Le scritte della voce scelta nella barra.
    pub sel: Rgb,
    pub brand: Rgb,
    pub leaf: Rgb,
    pub stage: Rgb,
    /// Il velo sotto il mouse: bianco sulle cornici scure, viola scuro su quella chiara.
    pub hover: Rgb,
    pub light: bool,
}

pub const TINT_MELANZANA: Tint = Tint {
    frame: hex(0x1B1325),
    frame_hi: hex(0x2B1D3B),
    line: hex(0x3A2E4C),
    ink: hex(0xF4EFFA),
    muted: hex(0xB9ADCA),
    sel: hex(0xFFFFFF),
    brand: hex(0xB08CF5),
    leaf: hex(0x45D39A),
    stage: hex(0x09070C),
    hover: hex(0xFFFFFF),
    light: false,
};

pub const TINT_NOTTE: Tint = Tint {
    frame: hex(0x0E1622),
    frame_hi: hex(0x17293D),
    line: hex(0x2A3D52),
    ink: hex(0xEEF4FB),
    muted: hex(0xA9B8C9),
    sel: hex(0xFFFFFF),
    brand: hex(0xB79CF5),
    leaf: hex(0x45D39A),
    stage: hex(0x06090D),
    hover: hex(0xFFFFFF),
    light: false,
};

pub const TINT_BOSCO: Tint = Tint {
    frame: hex(0x0E1A15),
    frame_hi: hex(0x17322A),
    line: hex(0x2A463C),
    ink: hex(0xEEF8F3),
    muted: hex(0xA8C2B6),
    sel: hex(0xFFFFFF),
    brand: hex(0xB79CF5),
    leaf: hex(0x45D39A),
    stage: hex(0x060A08),
    hover: hex(0xFFFFFF),
    light: false,
};

pub const TINT_CARTA: Tint = Tint {
    frame: hex(0xEEE9F4),
    frame_hi: hex(0xFBF9FD),
    line: hex(0xD6CDE2),
    ink: hex(0x2B1F38),
    muted: hex(0x6A5E79),
    sel: hex(0x2B1F38),
    brand: hex(0x793FCB),
    leaf: hex(0x14845B),
    stage: hex(0x1A1622),
    hover: hex(0x3C1E5A),
    light: true,
};

/// I colori dei comandi disegnati sulla zona scura del file (barra, elenchi, pagine del PDF): così i
/// pezzi comuni (campi, elenchi, pagine) si leggono anche lì.
pub const STAGE: Palette = Palette {
    bg: hex(0x09070C),
    surface: hex(0x1A1522),
    alt: hex(0x2A2236),
    text: hex(0xF4EFFA),
    muted: hex(0xB9ADCA),
    primary: hex(0xB08CF5),
    on_primary: hex(0x15101C),
    border: hex(0x3A2E4C),
    ok: hex(0x5BE0A3),
    bad: hex(0xFF8A8F),
    work: hex(0x120E18),
    nav_sel: hex(0x2A2236),
};

/// I due colori di una pagina del Cedro di partenza (pieno e acceso), come `lab_colors` per i laboratori.
pub fn page_colors(lab: super::model::Lab) -> (Rgb, Rgb) {
    use super::model::Lab;
    if pulito() {
        return page_colors_pulito(lab);
    }
    match lab {
        Lab::Home => (hex(0x793FCB), hex(0xB08CF5)),
        Lab::Pdf => (hex(0xC8323C), hex(0xFF6B78)),
        Lab::Trascrivi => (hex(0xD4570E), hex(0xFF8A3D)),
        Lab::Video => (hex(0x1E8A55), hex(0x3DCB8A)),
        Lab::Firma => (hex(0x5B4BD1), hex(0x9A8CF8)),
        _ => (hex(0x2563B8), hex(0x4C9BF5)),
    }
}

/// Il colore acceso di un tipo di file (il pallino delle etichette, la sfumatura delle tessere).
pub fn kind_bright(kind: crate::engine::Kind) -> Rgb {
    use crate::engine::Kind;
    match kind {
        Kind::Image => hex(0x3CCB9A),
        Kind::Doc => hex(0x5B9BF5),
        Kind::Pdf => hex(0xFF6B60),
        Kind::Text => hex(0x35C6D2),
        Kind::Audio => hex(0xFF8A3D),
        Kind::Video => hex(0xA982EE),
        Kind::Citometria => hex(0x8C96F0),
        Kind::Sequenza => hex(0xA6D93B),
        Kind::Archive | Kind::Other => hex(0xF2B631),
    }
}

// ---------------------------------------------------------------------------------------------
// Il tema pulito: le stesse schermate, tutte chiare

/// «Cedro · Pulito»: i colori del pannello dei comandi.
pub const CEDRO_PULITO: Palette = Palette {
    bg: hex(0xF3F6FA),
    surface: hex(0xFFFFFF),
    alt: hex(0xF1F4F9),
    text: hex(0x1B2436),
    muted: hex(0x5B6679),
    primary: hex(0x6B45CC),
    on_primary: hex(0xFFFFFF),
    border: hex(0xDFE5EE),
    ok: hex(0x0F7D54),
    bad: hex(0xB3261E),
    work: hex(0xFAFBFD),
    nav_sel: hex(0xE9E4FA),
};

/// «4 Labs · Pulito»: i colori del pannello dei comandi.
pub const LABS_PULITO: Palette = Palette {
    bg: hex(0xF1F6F7),
    surface: hex(0xFFFFFF),
    alt: hex(0xEEF4F5),
    text: hex(0x12303A),
    muted: hex(0x4F6973),
    primary: hex(0x0B7C86),
    on_primary: hex(0xFFFFFF),
    border: hex(0xD6E2E5),
    ok: hex(0x0A7857),
    bad: hex(0xB3261E),
    work: hex(0xFAFCFC),
    nav_sel: hex(0xD9EEEE),
};

pub const TINT_PULITO: Tint = Tint {
    frame: hex(0xE9EEF5),
    frame_hi: hex(0xFBFCFE),
    line: hex(0xD8DFEA),
    ink: hex(0x1B2436),
    muted: hex(0x5B6679),
    sel: hex(0x1B2436),
    brand: hex(0x6B45CC),
    leaf: hex(0x0F7D54),
    stage: hex(0xFFFFFF),
    hover: hex(0x1F3A66),
    light: true,
};

pub const TINT_LABS_PULITO: Tint = Tint {
    frame: hex(0xE0EAEC),
    frame_hi: hex(0xF9FCFC),
    line: hex(0xCBDADE),
    ink: hex(0x12303A),
    muted: hex(0x4F6973),
    sel: hex(0x12303A),
    brand: hex(0x0B7C86),
    leaf: hex(0x0A7857),
    stage: hex(0xFFFFFF),
    hover: hex(0x0F4A57),
    light: true,
};

/// Come `STAGE`, sulla zona del file chiara.
pub const STAGE_PULITO: Palette = Palette {
    bg: hex(0xFFFFFF),
    surface: hex(0xFFFFFF),
    alt: hex(0xEFF3F8),
    text: hex(0x1B2436),
    muted: hex(0x5B6679),
    primary: hex(0x6B45CC),
    on_primary: hex(0xFFFFFF),
    border: hex(0xD5DDE8),
    ok: hex(0x0F7D54),
    bad: hex(0xB3261E),
    work: hex(0xF7F9FC),
    nav_sel: hex(0xE9E4FA),
};

/// I due colori di una pagina di «Cedro · Pulito»: gli stessi di sempre, appena più profondi (ci si scrive sopra in
/// bianco e si leggono come scritte sul pannello), con il rosso del PDF più morbido.
pub fn page_colors_pulito(lab: super::model::Lab) -> (Rgb, Rgb) {
    use super::model::Lab;
    match lab {
        Lab::Home => (hex(0x6B45CC), hex(0xA58BF2)),
        Lab::Pdf => (hex(0xBF3646), hex(0xF2808A)),
        Lab::Trascrivi => (hex(0xBF4C0B), hex(0xFB9550)),
        Lab::Video => (hex(0x197D4C), hex(0x46C98D)),
        Lab::Firma => (hex(0x5B4BD1), hex(0x9A8CF8)),
        _ => (hex(0x2563B8), hex(0x5AA3F5)),
    }
}

/// I due colori di una pagina di «4 Labs · Pulito»: «Inizio» è petrolio, non il viola del marchio.
pub fn lab_colors_pulito(lab: super::model::Lab) -> (Rgb, Rgb) {
    use super::model::Lab;
    match lab {
        Lab::Home => (hex(0x1D5A68), hex(0x5BA3B3)),
        Lab::Immagini => (hex(0x0A6AA6), hex(0x4DB0EF)),
        Lab::Anonimizza => (hex(0xB54A04), hex(0xFB9550)),
        Lab::Figura => (hex(0x007A5C), hex(0x3EC69B)),
        Lab::Dati => (hex(0x8C5C00), hex(0xEBB53E)),
        Lab::Referti => (hex(0xA83B74), hex(0xEC78B5)),
        Lab::Trascrivi => (hex(0x7549C4), hex(0xA982EE)),
        Lab::Converti => (hex(0x0B7780), hex(0x41C3CF)),
        Lab::Pdf => (hex(0xBF3646), hex(0xF2808A)),
        Lab::Video => (hex(0x197D4C), hex(0x46C98D)),
        Lab::Firma => (hex(0x5B4BD1), hex(0x9A8CF8)),
        Lab::Citometria => (hex(0x4350C8), hex(0x8C96F0)),
        Lab::Sequenze => (hex(0x48720A), hex(0xA3D048)),
    }
}

/// Le tavolozze dei temi puliti, una per attività: pannello e zona del file di Cedro, pannello e zona del file di
/// 4 Labs. Interruttori, spunte, cursori e scelte prendono così il colore della pagina, e solo quello.
fn tavolozze() -> &'static [[Palette; 13]; 4] {
    use super::model::Lab;
    static T: std::sync::OnceLock<[[Palette; 13]; 4]> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let tutte = [
            Lab::Home,
            Lab::Immagini,
            Lab::Anonimizza,
            Lab::Figura,
            Lab::Dati,
            Lab::Referti,
            Lab::Trascrivi,
            Lab::Converti,
            Lab::Pdf,
            Lab::Citometria,
            Lab::Sequenze,
            Lab::Video,
            Lab::Firma,
        ];
        let fai = |base: Palette, colori: fn(Lab) -> (Rgb, Rgb)| {
            tutte.map(|lab| {
                let (pieno, acceso) = colori(lab);
                Palette { primary: pieno, nav_sel: mix(acceso, (255, 255, 255), 0.8), ..base }
            })
        };
        let banco = Palette { text: LABS_PULITO.text, muted: LABS_PULITO.muted, ..STAGE_PULITO };
        [fai(CEDRO_PULITO, page_colors_pulito), fai(STAGE_PULITO, page_colors_pulito), fai(LABS_PULITO, lab_colors_pulito), fai(banco, lab_colors_pulito)]
    })
}

thread_local! {
    static ASPETTO: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
    /// La pagina che si sta disegnando: dà il colore ai comandi dei temi puliti.
    static PAGINA: std::cell::Cell<Option<super::model::Lab>> = const { std::cell::Cell::new(None) };
}

/// Il tema del fotogramma che si sta disegnando: 0 = i temi di sempre, 1 = Cedro pulito, 2 = Labs pulito.
/// Lo mette `Screen::render`; i pezzi che disegnano lo leggono con `pulito`, `se`, `velo`. Finito il fotogramma
/// torna quello di prima: la ruota e le altre finestre restano come sono.
#[must_use]
pub struct Aspetto(u8);

pub fn aspetto(t: ThemeId) -> Aspetto {
    let nuovo = match t {
        ThemeId::CedroPulito => 1,
        ThemeId::LabsPulito => 2,
        _ => 0,
    };
    Aspetto(ASPETTO.with(|a| a.replace(nuovo)))
}

impl Drop for Aspetto {
    fn drop(&mut self) {
        ASPETTO.with(|a| a.set(self.0));
        PAGINA.with(|p| p.set(None));
    }
}

/// La pagina del fotogramma (niente nelle Impostazioni e nella Guida, che hanno i colori del marchio).
pub fn pagina(lab: Option<super::model::Lab>) {
    PAGINA.with(|p| p.set(lab));
}

/// La tavolozza del pannello: quella del tema, nei puliti con il colore della pagina che si sta disegnando.
pub fn tavolozza(t: ThemeId) -> &'static Palette {
    match PAGINA.with(|p| p.get()).filter(|_| t.pulito()) {
        Some(lab) => &tavolozze()[if t.is_labs() { 2 } else { 0 }][lab as usize],
        None => t.palette(),
    }
}

/// Si sta disegnando uno dei due temi puliti.
pub fn pulito() -> bool {
    ASPETTO.with(|a| a.get()) > 0
}

/// Si sta disegnando «4 Labs · Pulito».
pub fn labs_pulito() -> bool {
    ASPETTO.with(|a| a.get()) == 2
}

/// Sceglie fra il colore di sempre e quello del tema pulito.
pub fn se(scuro: Rgb, chiaro: Rgb) -> Rgb {
    if pulito() {
        chiaro
    } else {
        scuro
    }
}

/// Il velo sopra il fondo: bianco sullo scuro, inchiostro sul chiaro (`va` ne regola la forza).
pub fn velo() -> Rgb {
    if labs_pulito() {
        hex(0x0F3B47)
    } else {
        se((255, 255, 255), hex(0x1F3357))
    }
}

pub fn va(a: f32) -> f32 {
    if pulito() {
        a * 0.62
    } else {
        a
    }
}

/// Il velo che spegne la finestra dietro una finestrella: colore e forza di sempre, oppure inchiostro leggero
/// (sul chiaro il nero la farebbe diventare grigia e sporca).
pub fn dietro(scuro: Rgb, forza: f32) -> (Rgb, f32) {
    if labs_pulito() {
        (hex(0x12323C), 0.34)
    } else if pulito() {
        (hex(0x1E2A45), 0.34)
    } else {
        (scuro, forza)
    }
}

/// I colori sopra la zona del file (barra, elenchi, pagine del PDF).
pub fn stage_pal() -> &'static Palette {
    if !pulito() {
        return &STAGE;
    }
    match PAGINA.with(|p| p.get()) {
        Some(lab) => &tavolozze()[if labs_pulito() { 3 } else { 1 }][lab as usize],
        None => &STAGE_PULITO,
    }
}

/// La cima della sfumatura di un pulsante pieno: verso il bianco nei temi di sempre; nei puliti lo stesso colore più
/// acceso, perché sul chiaro il bianco lo farebbe sembrare impolverato.
pub fn cima(c: Rgb, k: f32) -> Rgb {
    if !pulito() {
        return mix(c, (255, 255, 255), k);
    }
    let alto = c.0.max(c.1).max(c.2).max(1) as f32;
    let m = 1.0 + (255.0 / alto - 1.0).min(0.55) * (k * 2.4).min(0.8);
    let su = |v: u8| (v as f32 * m).min(255.0).round() as u8;
    mix((su(c.0), su(c.1), su(c.2)), (255, 255, 255), 0.05)
}

/// Il fondo neutro dietro al file nel tema pulito: grigio perla, dall'alto in basso. In Labs vira appena al verde acqua
/// della cornice, perché accanto al petrolio un grigio azzurrato sembrerebbe sporco.
pub fn perla() -> (Rgb, Rgb) {
    if labs_pulito() { (hex(0xF3F7F7), hex(0xE6ECED)) } else { (hex(0xF4F6FA), hex(0xE8ECF3)) }
}

/// Il pannello dei comandi nel tema pulito: perla appena più scuro del foglio, così caselle e pagine bianche spiccano.
pub fn pannello() -> (Rgb, Rgb) {
    if labs_pulito() { (hex(0xFCFDFD), hex(0xF5F8F8)) } else { (hex(0xFCFDFE), hex(0xF6F8FB)) }
}

pub fn stage_ink() -> Rgb {
    if labs_pulito() {
        LABS_PULITO.text
    } else {
        stage_pal().text
    }
}

pub fn stage_muted() -> Rgb {
    if labs_pulito() {
        LABS_PULITO.muted
    } else {
        stage_pal().muted
    }
}

/// La cornice di Cedro 4 Labs nel tema che si sta disegnando.
pub fn labs_frame() -> Rgb {
    se(LABS_FRAME, TINT_LABS_PULITO.frame)
}

pub fn labs_frame_hi() -> Rgb {
    se(LABS_FRAME_HI, TINT_LABS_PULITO.frame_hi)
}

pub fn labs_ink() -> Rgb {
    se(LABS_INK, TINT_LABS_PULITO.ink)
}

pub fn labs_muted() -> Rgb {
    se(LABS_MUTED, TINT_LABS_PULITO.muted)
}

pub fn labs_line() -> Rgb {
    se(LABS_LINE, TINT_LABS_PULITO.line)
}

pub fn labs_leaf() -> Rgb {
    se(LABS_LEAF, TINT_LABS_PULITO.leaf)
}

pub fn labs_stage() -> Rgb {
    se(LABS_STAGE, hex(0xFBFDFD))
}

/// La cornice di Cedro 4 Labs: melanzana scuro, scritte chiare, il verde e il viola del marchio schiariti.
pub const LABS_FRAME: Rgb = hex(0x1B1325);
pub const LABS_FRAME_HI: Rgb = hex(0x281D36);
pub const LABS_INK: Rgb = hex(0xF4EFFA);
pub const LABS_MUTED: Rgb = hex(0xB9ADCA);
pub const LABS_LINE: Rgb = hex(0x3A2E4C);
pub const LABS_LEAF: Rgb = hex(0x45D39A);
pub const LABS_STAGE: Rgb = hex(0x09070C);

/// I due colori di una pagina di Cedro 4 Labs: quello pieno (pulsante, scelta attiva) e quello
/// acceso che fa la sfumatura dell'icona e il bagliore sulla cornice scura.
pub fn lab_colors(lab: super::model::Lab) -> (Rgb, Rgb) {
    use super::model::Lab;
    if labs_pulito() {
        return lab_colors_pulito(lab);
    }
    if pulito() {
        // Le pagine in comune (il dettato, il pulsante grande) prendono il colore della pagina di Cedro.
        return page_colors_pulito(lab);
    }
    match lab {
        Lab::Home => (hex(0x793FCB), hex(0xB08CF5)),
        Lab::Immagini => (hex(0x0072B2), hex(0x3FA9F5)),
        Lab::Anonimizza => (hex(0xC24F00), hex(0xFF8A3D)),
        Lab::Figura => (hex(0x008564), hex(0x2FCB9A)),
        Lab::Dati => (hex(0xA66D00), hex(0xF2B631)),
        Lab::Referti => (hex(0xB4447F), hex(0xF06BB0)),
        Lab::Trascrivi => (hex(0x7B4FC9), hex(0xA982EE)),
        Lab::Converti => (hex(0x0E7C86), hex(0x35C6D2)),
        Lab::Pdf => (hex(0xC8323C), hex(0xFF6B78)),
        Lab::Video => (hex(0x1E8A55), hex(0x3DCB8A)),
        Lab::Firma => (hex(0x5B4BD1), hex(0x9A8CF8)),
        Lab::Citometria => (hex(0x4350C8), hex(0x8C96F0)),
        Lab::Sequenze => (hex(0x4F7D00), hex(0xA6D93B)),
    }
}

/// L'etichetta «4 LABS» accanto al logo: il magenta dei laboratori, un colore che nessun altro tema usa.
pub const LABS_BADGE: Rgb = hex(0x9C2F73);

/// Colori del marchio (uguali in tutti i temi).
pub const BRAND_PRIMARY: Rgb = hex(0x793FCB);
pub const BRAND_ACCENT: Rgb = hex(0x14845B);
pub const BRAND_WORD: Rgb = hex(0x30213E);

/// I colori delle voci riconosciute nella trascrizione: fissi, uguali in tutti i temi chiari (sono
/// anche quelli del Word) e più accesi nei temi scuri.
pub const VOICES_LIGHT: [Rgb; 8] = [hex(0x2563B8), hex(0xD4570E), hex(0x1E8A55), hex(0xB0308F), hex(0xA87A0C), hex(0x0D7C8F), hex(0xC8323C), hex(0x5B4BD1)];
pub const VOICES_DARK: [Rgb; 8] = [hex(0x7FB2FF), hex(0xFFA36B), hex(0x62D99A), hex(0xF38AD6), hex(0xF2C75A), hex(0x5AD3E6), hex(0xFF8A8F), hex(0xA99CFF)];

/// Il colore della voce `i` nel tema.
pub fn voice(theme: ThemeId, i: usize) -> Rgb {
    let set = if theme.dark() { &VOICES_DARK } else { &VOICES_LIGHT };
    set[i % set.len()]
}

/// Mescola due colori: `k` = 0 dà `a`, 1 dà `b`.
pub fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * k).round() as u8;
    (m(a.0, b.0), m(a.1, b.1), m(a.2, b.2))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_round_trip_and_unknown_falls_back() {
        for t in THEMES {
            assert_eq!(ThemeId::from_key(t.key()), t);
        }
        assert_eq!(ThemeId::from_key("ruota-e-dettagli"), ThemeId::Cedro);
        assert_eq!(ThemeId::from_key(""), ThemeId::Cedro);
        assert!(THEMES.iter().filter(|t| t.is_cedro()).count() == 5);
        assert!(THEMES.iter().filter(|t| t.is_labs()).count() == 2);
        assert!(THEMES.iter().filter(|t| t.pulito()).count() == 2);
    }

    #[test]
    fn desktop_retires_legacy_themes_without_changing_android_keys() {
        assert_eq!(THEMES.map(ThemeId::key), ["cedro", "cedro-notte", "cedro-bosco", "cedro-carta", "cedro-pulito", "cedro-labs", "labs-pulito"]);
        for key in ["windows-essenziale", "percorso-guidato", "cedro-compatto", "banco-di-lavoro", "documento-al-centro", "bondeno"] {
            assert_eq!(ThemeId::from_key(key), ThemeId::Cedro, "{key}");
        }
        for theme in ANDROID_THEMES {
            assert_eq!(ThemeId::from_android_key(&format!(" {}\n", theme.key())), theme);
        }
        for key in ["", "sconosciuto", "bondeno", "cedro-labs", "cedro-pulito", "labs-pulito"] {
            assert_eq!(ThemeId::from_android_key(key), ThemeId::Cedro);
        }
    }

    #[test]
    fn labs_has_no_download_activities_and_the_others_keep_all() {
        use crate::ui::model::Activity;
        for labs in [ThemeId::CedroLabs, ThemeId::LabsPulito] {
            assert!(!labs.has_web());
            assert!(!labs.activities().contains(&Activity::YouTube));
            assert!(!labs.activities().contains(&Activity::Web));
            assert!(labs.activities().contains(&Activity::Convert));
        }
        assert_eq!(ThemeId::Bondeno.activities().len(), Activity::ALL.len());
        assert_eq!(ThemeId::from_key("cedro-labs"), ThemeId::CedroLabs);
    }

    #[test]
    fn voice_colors_match_the_word_ones() {
        for (i, c) in VOICES_LIGHT.iter().enumerate() {
            assert_eq!(format!("{:02X}{:02X}{:02X}", c.0, c.1, c.2), crate::trascrizione::VOICE_COLORS[i]);
        }
    }

    /// Il contrasto fra due colori come lo misurano le WCAG (4,5 = si legge bene anche in piccolo).
    fn contrasto(a: Rgb, b: Rgb) -> f32 {
        let lum = |c: Rgb| {
            let l = |v: u8| {
                let v = v as f32 / 255.0;
                if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * l(c.0) + 0.7152 * l(c.1) + 0.0722 * l(c.2)
        };
        let (x, y) = (lum(a), lum(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn i_temi_puliti_sono_chiari_e_si_leggono() {
        for p in [&CEDRO_PULITO, &LABS_PULITO, &STAGE_PULITO] {
            for fondo in [p.bg, p.surface, p.alt, p.work, p.nav_sel] {
                assert!(contrasto(p.text, fondo) >= 7.0, "testo su {fondo:?}");
                assert!(contrasto(p.muted, fondo) >= 4.5, "testo leggero su {fondo:?}");
            }
            for c in [p.primary, p.ok, p.bad] {
                assert!(contrasto(c, p.surface) >= 4.5, "{c:?} sul pannello");
            }
            assert!(contrasto(p.on_primary, p.primary) >= 4.5);
        }
        for t in [&TINT_PULITO, &TINT_LABS_PULITO] {
            assert!(t.light);
            for c in [t.ink, t.muted] {
                assert!(contrasto(c, t.frame) >= 4.5 && contrasto(c, t.frame_hi) >= 4.5, "{c:?} sulla cornice");
            }
            for c in [t.brand, t.leaf] {
                assert!(contrasto(c, t.frame_hi) >= 4.5 && contrasto(c, t.stage) >= 4.5, "{c:?} in alto");
            }
        }
    }

    #[test]
    fn nei_temi_puliti_ogni_pagina_ha_il_suo_colore_e_si_legge() {
        let bianco = (255, 255, 255);
        for p in tavolozze().iter().flatten() {
            assert!(contrasto(p.primary, p.surface) >= 4.5, "{:?} sul pannello", p.primary);
            assert!(contrasto(p.on_primary, p.primary) >= 4.5, "scritta su {:?}", p.primary);
            assert!(contrasto(p.text, p.nav_sel) >= 7.0, "testo sulla scelta {:?}", p.nav_sel);
        }
        for t in [ThemeId::CedroPulito, ThemeId::LabsPulito] {
            let _a = aspetto(t);
            for c in [perla().0, perla().1, pannello().0, pannello().1] {
                assert!(contrasto(stage_ink(), c) >= 7.0 && contrasto(stage_muted(), c) >= 4.5, "testo su {c:?}");
            }
            for p in tavolozze().iter().flatten() {
                // La cima accesa dei pulsanti grandi porta una scritta bianca grande e grassa: basta 3.
                assert!(contrasto(bianco, cima(p.primary, 0.2)) >= 3.0, "pulsante {:?}", p.primary);
            }
        }
    }

    #[test]
    fn fuori_dai_temi_puliti_i_colori_sono_quelli_di_sempre() {
        for t in THEMES.into_iter().filter(|t| !t.pulito()) {
            let _a = aspetto(t);
            assert!(!pulito());
            assert_eq!((velo(), va(0.5), se(LABS_INK, BRAND_WORD)), ((255, 255, 255), 0.5, LABS_INK));
            assert_eq!((labs_frame(), labs_stage(), stage_ink()), (LABS_FRAME, LABS_STAGE, STAGE.text));
        }
        {
            let _a = aspetto(ThemeId::LabsPulito);
            assert!(pulito() && labs_ink() == TINT_LABS_PULITO.ink);
        }
        assert!(!pulito(), "finito il fotogramma tornano i colori di sempre");
    }
}

/// Il colore di ogni tipo di file (schede delle categorie, zona dove si lasciano i file): gli stessi
/// toni delle icone disegnate (PDF rosso, Word blu, immagine verde…). Li usa il tema base.
pub fn kind_color(kind: crate::engine::Kind) -> Rgb {
    use crate::engine::Kind;
    match kind {
        Kind::Image => hex(0x1F8A62),
        Kind::Doc => hex(0x2B6FD3),
        Kind::Pdf => hex(0xD2382C),
        Kind::Text => hex(0x0D7C8F),
        Kind::Audio => hex(0xD4570E),
        Kind::Video => hex(0x7A3FC8),
        Kind::Citometria => hex(0x4350C8),
        Kind::Sequenza => hex(0x4F7D00),
        Kind::Archive | Kind::Other => hex(0xA2760A),
    }
}

/// Il colore di ogni attività nella barra di sinistra del tema base.
pub fn activity_color(a: super::model::Activity) -> Rgb {
    use super::model::Activity;
    match a {
        Activity::Convert => hex(0x2563B8),
        Activity::Transcribe => hex(0xD4570E),
        Activity::YouTube => hex(0xC8323C),
        Activity::Web => hex(0x1E8A55),
        Activity::Firma => hex(0x5B4BD1),
    }
}
