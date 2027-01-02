pub mod accel;
pub mod componenti;
mod audio;
mod symph;
pub mod portable;
pub mod progress;
pub mod input_file;
pub mod conversioni;
pub mod credits;
pub mod associa;
pub mod edizione;
pub mod firma;
pub mod guida;
pub mod i18n;
pub mod logo;
mod doctext;
#[cfg(test)]
mod prove_labs;
mod archive;
mod cartelle;
mod engine;
pub mod lotto;
mod imgfmt;
pub mod dicom;
mod anonimizza;
pub mod tabella;
pub mod strumenti;
pub mod citometria;
pub mod sequenze;
pub mod elettroforesi;
pub mod microscopia;
pub mod nd2;
pub mod lif;
pub mod czi;
pub mod figura;
pub mod quaderno;
pub mod vetrino_vista;
pub mod pacchetto;
mod nametemplate;
pub mod caso;
mod mp4fast;
mod ocr;
mod ocrpp;
mod ocrscan;
mod scanner;
mod pdf;
mod pdfdoc;
mod ufficio;
mod pdfedit;
mod inchiostro;
pub mod pdfmod;
mod pdfpages;
mod pdflayout;
mod pdfxlsx;
mod pulisci;
pub mod referto;
pub mod revisione;
pub mod riassunto;
pub mod settings;
pub mod tema;
pub mod ui;
pub mod sysinfo;
pub mod sotto_cursore;
pub mod segnala;
pub mod mrxs;
pub mod ndpi;
pub mod ndpi_scrivi;
pub mod svs;
pub mod svs_lab;
pub mod piramide;
pub mod qupath;
pub mod vsi;
pub mod rx;
mod sink;
pub(crate) mod scarico;
mod textconv;
pub mod trascrizione;
#[cfg(any(windows, target_os = "linux", target_os = "android"))]
pub mod dettato;
mod softvideo;
pub mod update;
pub mod vista;
pub mod wheelgeom;
pub mod wheelgfx;
pub mod webvideo;
pub mod youtube;
pub mod resources;
mod zipstore;
mod nal;
mod avi;
#[cfg(windows)]
mod video;
#[cfg(any(target_os = "linux", target_os = "android"))]
mod linux_video;
#[cfg(any(target_os = "linux", target_os = "android"))]
mod mkv;
#[cfg(any(target_os = "linux", target_os = "android"))]
mod mp4mux;
#[cfg(target_os = "linux")]
mod vaapi;
#[cfg(target_os = "linux")]
mod h264;
#[cfg(target_os = "android")]
mod mediacodec;
#[cfg(target_os = "android")]
mod whisper_android;
#[cfg(target_os = "android")]
mod mediadec;
/// Il codificatore H.264 della scheda video: VA-API su Linux, MediaCodec su Android.
#[cfg(target_os = "linux")]
pub(crate) use vaapi as gpuenc;
#[cfg(target_os = "android")]
pub(crate) use mediacodec as gpuenc;

pub use engine::{butta_a_meta, 
    append_log, config_dir, figure_paths, figure_with, package_paths, package_with, merge_paths, merge_with, perform_with, PdfEdit, PdfPages, saved_squeeze, size_words, squeeze_pdf, Exists, ExistsAsk, ExistsChoice, Options, PageSel, unique_output, extension, kind_of, mode_from_vk, perform, perform_into, read_quality, same_kind_paths, slices, Kind,
    Mode, Output, Slice,
};
pub use audio::{waveform, duration as audio_duration};
pub use pdfedit::{Numbers, Squeeze, Stamp, Watermark};
pub use pdfpages::{groups as pdf_groups, Plan};
pub use engine::{choose_output, esito_strumento, panel_slices, pdf_info, pdf_unlock, rx_with, zip_paths, EsitoStrumento};

/// Il nome che darebbe il modello `template` a un file `stem`.`ext` adesso (l'esempio delle impostazioni).
pub fn name_example(template: &str, stem: &str, ext: &str) -> Option<String> {
    nametemplate::expand(template, stem, ext, "", nametemplate::now())
}
#[cfg(windows)]
pub use ocr::windows_italian_installed;
pub use settings::{read_settings, write_settings, Dest, Settings};
pub use wheelgeom::{hover_at as wheelgeom_hover, slice_bounds as wheelgeom_bounds};
