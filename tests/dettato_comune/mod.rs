//! Il giro della scheda «Detta dal vivo», uguale in italiano e in inglese.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use cedro::dettato::{MiaParola, Stato};
use cedro::ui::core::Act;
use cedro::ui::dett::Fase;
use cedro::ui::model::Lab;
use cedro::ui::screen::{Platform, Screen, Surface};
use cedro::ui::theme::ThemeId;

pub struct Finta;

impl Platform for Finta {
    fn pick_files(&mut self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn pick_folder(&mut self, _: &str) -> Option<PathBuf> {
        None
    }
    fn open_path(&mut self, _: &Path) {}
    fn copy_text(&mut self, _: &str) {}
    fn paste_text(&mut self) -> Option<String> {
        None
    }
    fn open_guide(&mut self) {}
    fn open_settings(&mut self) {}
    fn minimize(&mut self) {}
    fn toggle_maximize(&mut self) {}
    fn close(&mut self) {}
    fn open_full(&mut self) {}
}

fn disegna(s: &mut Screen, nome: &str) {
    let (w, h) = s.preferred_size();
    for _ in 0..2 {
        let _ = s.render(w as u32, h as u32, 1.0);
    }
    if let Some(out) = std::env::var_os("CEDRO_PNG_OUT").map(PathBuf::from) {
        std::fs::create_dir_all(&out).unwrap();
        s.render(w as u32, h as u32, 1.0).save_png(&out.join(format!("{nome}.png"))).unwrap();
    }
}

fn riempi(s: &mut Screen) {
    let d = &mut s.app.dett;
    let sc = d.scelte.clone();
    let mie = vec![MiaParola { sbagliata: "chi 67".into(), giusta: "Ki-67".into() }, MiaParola { sbagliata: String::new(), giusta: "FNCLCC".into() }];
    d.mie = mie.clone();
    let frasi = [
        "Si ricevono in formalina tre frammenti di tessuto cutaneo biancastri virgola il maggiore di 1,2 cm.",
        "La lesione appare nodulare, di consistenza parenchimatosa, a margini netti.",
        "Sezione microscopia.",
        "Proliferazione di cellule fusate disposte in fasci intrecciati, con moderato pleomorfismo nucleare.",
        "Si contano 4 mitosi su 10 campi ad alto ingrandimento.",
        "Chi 67 circa il 15%.",
        "Sezione diagnosi.",
        "Leiomiosarcoma cutaneo di grado 2 secondo FNCLCC.",
    ];
    for (i, t) in frasi.iter().enumerate() {
        let id = i as u32 + 1;
        d.doc.aggiungi(id, t, i as f64 * 5.0, i as f64 * 5.0 + 4.0, &sc, &mie);
        if id <= 5 {
            d.doc.conferma(id);
        }
    }
    // La ripassata ha cambiato una frase: le parole nuove si accendono.
    d.doc.ripassa(5, "Si contano 4 mitosi su 10 HPF.", &sc, &mie);
    d.accese.push((5, Instant::now()));
    d.secondi = 47.0;
    d.parziale = Some("margini di resezione indenni il più".into());
    d.ripassata_pronta = true;
}

/// Tutto il giro: `nome` distingue le cartelle e le schermate delle due lingue.
pub fn giro(nome: &str) {
    let casa = std::env::temp_dir().join(format!("cedro-test-dettato-{nome}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&casa);
    std::fs::create_dir_all(&casa).unwrap();
    std::env::set_var("HOME", &casa);
    std::env::set_var("XDG_DATA_HOME", casa.join("dati"));
    std::env::remove_var("APPDATA");
    let mut plat = Finta;
    let mut s = Screen::new(Surface::Main, Arc::new(|| {}));
    s.request_appearance(ThemeId::CedroLabs, false);

    // Inizio: la tessera «Audio» ha «Detta ora».
    s.act(Act::Lab(Lab::Home), &mut plat);
    disegna(&mut s, &format!("{nome}-0-inizio"));
    s.act(Act::DettaOra(false), &mut plat);
    assert_eq!(s.app.lab, Lab::Trascrivi);
    assert!(s.app.dett.vivo);
    disegna(&mut s, &format!("{nome}-1-pronto"));

    // La scheda «Da un file audio» resta com'era, con le due schede sopra.
    s.act(Act::DettTab(false), &mut plat);
    assert!(!s.app.dett.vivo);
    disegna(&mut s, &format!("{nome}-2-da-file"));
    s.act(Act::DettTab(true), &mut plat);

    // Il foglio pieno, mentre registra (grigio in fondo, puntini sotto le frasi da ripassare).
    riempi(&mut s);
    s.app.dett.fase = Fase::Registra;
    disegna(&mut s, &format!("{nome}-3-registra"));
    let d = &s.app.dett;
    assert_eq!(d.doc.paragrafi(0).len(), 1);
    assert_eq!(d.doc.paragrafi(1)[0].len(), 3, "le frasi della microscopia");
    assert_eq!(d.doc.paragrafi(2)[0][0].testo, "Leiomiosarcoma cutaneo di grado 2 secondo FNCLCC.");
    assert!(d.doc.frasi.iter().any(|f| f.testo == "Ki-67 circa il 15%."), "«Le mie parole» corregge");
    assert!(d.doc.frasi.iter().any(|f| f.stato == Stato::Scritta));

    // In pausa: clic su una parola, la finestrella, la correzione ricordata.
    s.app.dett.fase = Fase::Pausa;
    s.app.dett.parziale = None;
    disegna(&mut s, &format!("{nome}-4-pausa"));
    let id = s.app.dett.doc.frasi.iter().find(|f| f.testo.starts_with("Leiomiosarcoma")).unwrap().id;
    s.act(Act::DettParola(id, 0), &mut plat);
    assert!(s.app.dett.parola.is_some());
    disegna(&mut s, &format!("{nome}-5-correggi"));
    s.app.dett.correzione = "Leiomiosarcoma".into();
    s.app.dett.ricorda = false;
    s.act(Act::DettCorreggi, &mut plat);
    assert!(s.app.dett.parola.is_none());

    // Le scelte del pannello.
    s.act(Act::DettUscita(1), &mut plat);
    assert!(s.app.dett.scelte.testo);
    s.act(Act::DettUscita(1), &mut plat);
    s.act(Act::DettLingua(1), &mut plat);
    assert_eq!(s.app.dett.scelte.lingua_codice(), "en");
    s.act(Act::DettLingua(0), &mut plat);
    s.act(Act::DettRipassata(1), &mut plat);
    s.act(Act::DettRipassata(0), &mut plat);
    s.act(Act::DettFormatoAudio(2), &mut plat);
    s.act(Act::DettFormatoAudio(0), &mut plat);
    s.act(Act::DettComandi, &mut plat);
    s.act(Act::DettComandi, &mut plat);
    // Il modello non cambia a dettato iniziato.
    s.act(Act::DettModello(2), &mut plat);
    assert_eq!(s.app.dett.doc.modello, 0);
    // Clic su una sezione in pausa: si scrive lì.
    s.act(Act::DettSezione(0), &mut plat);
    assert_eq!(s.app.dett.doc.cursore, 0);
    s.app.dett.accese.clear();
    s.app.dett.fase = Fase::Finito;
    let ids: Vec<u32> = s.app.dett.doc.frasi.iter().map(|f| f.id).collect();
    for id in ids {
        s.app.dett.doc.conferma(id);
    }
    disegna(&mut s, &format!("{nome}-6-finito"));

    // Salva: Word, audio (senza audio vero: solo il Word) nella cartella scelta.
    let out = casa.join("referti");
    s.app.dest = Some(out.clone());
    s.app.dett.scelte.audio = false;
    s.act(Act::DettVai, &mut plat);
    assert_eq!(s.app.dett.fase, Fase::Salvato, "{:?}", s.app.dett.errore);
    let docx = out.join(format!("{}.docx", cedro::ui::dett::Dettato::base(None)));
    assert!(docx.is_file(), "{}", docx.display());
    disegna(&mut s, &format!("{nome}-7-salvato"));

    // «Firma e manda referti» ha «Detta il referto».
    s.act(Act::Lab(Lab::Referti), &mut plat);
    disegna(&mut s, &format!("{nome}-8-referti"));
    s.act(Act::DettaOra(true), &mut plat);
    assert!(s.app.dett.da_referti && s.app.lab == Lab::Trascrivi);
    let _ = std::fs::remove_dir_all(&casa);
}
