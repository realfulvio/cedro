//! Prove della traduzione in inglese: stanno in un file a parte perché la lingua è una sola per tutto il processo.
use cedro::i18n::{lit, set, tr, Lang};

#[test]
fn user_text_is_never_translated() {
    set(Lang::En);
    let shown = tr(&format!("{} e altri 3", lit("Foto e altri ricordi.jpg"))).into_owned();
    assert_eq!(shown, "Foto e altri ricordi.jpg and 3 more");
    assert_eq!(tr(&lit("Foto e altri ricordi.jpg")), "Foto e altri ricordi.jpg");
}

#[test]
fn undo_and_redo_buttons_are_named_undo_in_english() {
    cedro::i18n::fix();
    set(Lang::En);
    assert_eq!(tr("Annulla l'ultima cosa fatta"), "Undo");
    assert_eq!(tr("Ripeti quel che hai annullato"), "Redo");
    assert_eq!(tr("Annulla tutto"), "Undo all");
    assert_eq!(
        tr("Tolte tutte le 4 modifiche: il PDF è tornato com'era. Ctrl+Z le rimette."),
        "All 4 changes removed: the PDF is back as it was. Ctrl+Z puts them back."
    );
}
