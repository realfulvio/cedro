//! Manda una segnalazione di prova al servizio (`CEDRO_SEGNALA_URL` per uno locale) e mostra l'esito.
//! cargo run --example segnala_prova
fn main() {
    let mut s = cedro::segnala::Segnalazione::nuova(cedro::segnala::Tipo::Problema);
    s.oggetto = "Prova del banco: segnalazione da esempio".into();
    s.testo = "Mandata da examples/segnala_prova.rs".into();
    s.registro = Some(cedro::segnala::coda_registro(cedro::segnala::RIGHE_REGISTRO));
    s.pc = Some(cedro::segnala::dati_pc());
    let rgba: Vec<u8> = (0..640 * 400).flat_map(|i| [(i % 640) as u8, 90, 200, 255]).collect();
    s.foto = cedro::segnala::foto_jpeg(&rgba, 640, 400, &[(500, 20, 120, 60)]);
    println!("{} · {} byte", s.codice, s.peso());
    println!("{:?}", cedro::segnala::manda_o_accoda(&s));
    println!("in coda: {}", cedro::segnala::in_coda());
}
