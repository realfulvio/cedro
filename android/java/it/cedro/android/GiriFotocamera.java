package it.cedro.android;

/**
 * Chi comanda la fotocamera, senza niente di Android: così si prova sul computer (GiriFotocameraTest).
 *
 * Ogni avvia() apre un giro, ferma() lo chiude. Camera2 risponde sul filo del giro e quando vuole lei:
 * con Home e ritorno a raffica la risposta di un giro fermato arrivava quando ne era già partito un altro,
 * e la fotocamera vecchia prendeva i lettori di immagini del giro nuovo, che non c'erano ancora (Mi 9T,
 * NullPointerException in Fotocamera.sessione). Qui ogni risposta sa a che giro appartiene: quella di un
 * giro fermato chiude la fotocamera che ha aperto e basta. E il filo di un giro fermato resta acceso
 * finché openCamera non ha risposto: chiuso prima, la risposta si perdeva con la fotocamera aperta.
 */
final class GiriFotocamera<T> {
    static final class Giro<T> {
        final T roba;
        private boolean aprendo;
        private boolean fermato;
        Giro(T roba) { this.roba = roba; }
    }

    private Giro<T> vivo;

    /** Un giro nuovo con la sua roba; null se ce n'è già uno vivo. */
    synchronized Giro<T> avvia(T roba) {
        if (vivo != null) return null;
        vivo = new Giro<T>(roba);
        return vivo;
    }

    synchronized Giro<T> vivo() { return vivo; }

    synchronized boolean vivo(Giro<T> g) { return g != null && vivo == g; }

    /** Subito prima di openCamera: false se il giro è già fermato (allora non si apre niente). */
    synchronized boolean apre(Giro<T> g) {
        if (vivo != g) return false;
        g.aprendo = true;
        return true;
    }

    /**
     * È arrivata una risposta di openCamera (aperta, errore, staccata) o openCamera non è partita.
     * true: la fotocamera è del giro vivo e si usa; false: il giro è fermato e la fotocamera va chiusa.
     */
    synchronized boolean risposta(Giro<T> g) {
        g.aprendo = false;
        return vivo == g;
    }

    /** Ferma il giro vivo e lo restituisce (null se non ce n'era). */
    synchronized Giro<T> ferma() {
        Giro<T> g = vivo;
        vivo = null;
        if (g != null) g.fermato = true;
        return g;
    }

    /** Il filo del giro si può chiudere: è fermato e non aspetta più la risposta di openCamera. */
    synchronized boolean chiudiFilo(Giro<T> g) { return g.fermato && !g.aprendo; }
}
