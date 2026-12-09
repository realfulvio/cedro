package it.cedro.android;

/** Prove sul computer dei giri della fotocamera (lo stato che Fotocamera usa con Camera2). */
public final class GiriFotocameraTest {
    private static void check(boolean value, String message) { if (!value) throw new AssertionError(message); }

    public static void main(String[] args) {
        // Giro normale: si apre, la fotocamera risponde e si usa, ferma() chiude il filo.
        GiriFotocamera<String> giri = new GiriFotocamera<>();
        GiriFotocamera.Giro<String> g = giri.avvia("primo");
        check(g != null && giri.vivo(g), "il primo giro non parte");
        check(giri.avvia("doppio") == null, "due giri vivi insieme");
        check(giri.apre(g), "il giro vivo non può aprire");
        check(giri.risposta(g), "la fotocamera del giro vivo va chiusa");
        check(!giri.chiudiFilo(g), "filo chiuso con il giro ancora vivo");
        check(giri.ferma() == g, "ferma() non restituisce il giro");
        check(giri.chiudiFilo(g), "filo del giro fermato rimasto acceso");
        check(giri.ferma() == null, "ferma() due volte");

        // Il crash del Mi 9T: Home e ritorno mentre la fotocamera si apre. Il giro vecchio è fermato, ne
        // parte uno nuovo, poi arriva onOpened del vecchio: non deve usare i lettori del nuovo.
        GiriFotocamera.Giro<String> vecchio = giri.avvia("vecchio");
        check(giri.apre(vecchio), "apertura del giro vecchio");
        check(giri.ferma() == vecchio, "Home non ferma il giro");
        check(!giri.chiudiFilo(vecchio), "filo chiuso prima della risposta di openCamera (fotocamera persa aperta)");
        GiriFotocamera.Giro<String> nuovo = giri.avvia("nuovo");
        check(nuovo != null && nuovo != vecchio, "il ritorno non apre un giro nuovo");
        check(!giri.risposta(vecchio), "la risposta del giro vecchio prende la fotocamera del nuovo");
        check(giri.chiudiFilo(vecchio), "il filo vecchio non si chiude dopo la risposta");
        check(giri.vivo(nuovo) && giri.vivo() == nuovo, "la risposta vecchia ha toccato il giro nuovo");
        check(giri.apre(nuovo) && giri.risposta(nuovo), "il giro nuovo non apre la sua fotocamera");

        // Fermata prima che il filo cominci ad aprire: non si apre niente e il filo si chiude subito.
        check(giri.ferma() == nuovo, "fermata del giro nuovo");
        GiriFotocamera.Giro<String> lampo = giri.avvia("lampo");
        check(giri.ferma() == lampo, "fermata immediata");
        check(!giri.apre(lampo), "un giro fermato apre lo stesso la fotocamera");
        check(giri.chiudiFilo(lampo), "filo di un giro mai aperto rimasto acceso");

        // openCamera fallita (permesso tolto): la risposta che non arriverà conta come arrivata.
        GiriFotocamera.Giro<String> negato = giri.avvia("negato");
        check(giri.apre(negato), "apertura con permesso tolto");
        check(giri.risposta(negato), "errore del giro vivo non segnalato");
        check(giri.ferma() == negato && giri.chiudiFilo(negato), "filo rimasto acceso dopo l'errore");
        // Una seconda risposta (onDisconnected dopo onOpened) non cambia niente.
        check(!giri.risposta(negato) && giri.chiudiFilo(negato), "risposta doppia");

        System.out.println("GiriFotocameraTest: PASS");
    }
}
