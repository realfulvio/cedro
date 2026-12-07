//! Cedro 4 Labs, «Detta dal vivo»: la scheda senza schermo vero e senza microfono. Il foglio si riempie a mano
//! (come lo riempirebbero i motori), si guardano i colori, la finestrella per correggere una parola, le scelte
//! del pannello, «Detta ora» in Inizio e «Detta il referto». Con `CEDRO_PNG_OUT` si salvano le schermate.

mod dettato_comune;

#[test]
fn la_scheda_detta_dal_vivo() {
    cedro::i18n::fix();
    cedro::i18n::set(cedro::i18n::Lang::It);
    dettato_comune::giro("dettato");
}
