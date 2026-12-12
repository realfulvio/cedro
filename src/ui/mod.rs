//! La nuova interfaccia della versione standard: cinque temi (disposizioni) in due modalità,
//! disegnati in Rust puro e identici su Windows e Linux. Qui c'è tutto quello che si vede e come
//! risponde ai clic; le finestre di sistema (`ui_win`, `linux_ui2`) copiano l'immagine sullo
//! schermo e passano mouse, tastiera e file trascinati.

pub mod anim;
pub mod aspetto;
pub mod firma;
pub mod firmare;
pub mod assets;
pub mod gfx;
pub mod guida;
pub mod impostazioni;
pub mod labdati;
pub mod svgpath;
pub mod theme;
pub mod media;
pub mod pdfedact;
pub mod pdfedocr;
pub mod pdfedplan;
pub mod pdfedpact;
pub mod pdfeditor;
pub mod pdfedwork;
pub mod pdfwork;
pub mod player;
pub mod preview;
pub mod review;
pub mod summary;
pub mod model;
pub mod core;
pub mod dett;
pub mod screen;
pub mod segnala;
pub mod sezioni;
pub mod strumenti;
pub mod vetrino;
pub mod views;
pub mod voci;
pub mod wheel;

/// Le tavole sono 1536×1024: nelle finestre vere si disegna un po' più piccolo, così stanno in uno schermo normale.
pub const ZOOM: f32 = 0.85;
