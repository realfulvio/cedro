## Scarica questo

| Il tuo computer | File da scaricare |
| --- | --- |
| **Windows** (quasi tutti i PC) | [**Cedro-Setup-{versione}.exe**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Setup-{versione}.exe) |
| **Windows portable** (x64, senza installazione) | [**Cedro-Portable-{versione}-x64.zip**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Portable-{versione}-x64.zip) |
| **Linux** (Wayland con KDE Plasma o GNOME) | [**cedro-{versione}-linux-x64.tar.gz**](https://github.com/{repo}/releases/download/v{versione}/cedro-{versione}-linux-x64.tar.gz) |

Scarica il file e fai doppio clic: si installa sopra la versione che hai (su Linux: estrai il tar.gz e lancia `./install.sh`, senza permessi di amministratore). Se hai già Cedro non serve nemmeno questo: si aggiorna da solo («Controlla aggiornamenti» nel menu dell'icona).
I motori della trascrizione non vanno scaricati a mano: Cedro li prende da solo la prima volta che trascrivi.

## Novità della {versione}

**Annulla e Ripeti si vedono, in tutto Cedro.**

- **Due frecce in alto a destra** (in Labs prima di «Lavori»), in tutti i temi: grigie quando non c'è niente da annullare. Valgono per quello che hai davanti: Rivedi, gate della citometria, PDF › Pagine (girate, tolte, spostate) ed elenco dei file (un file tolto per sbaglio torna).
- **Editor PDF › Modifica**: Annulla (Ctrl+Z), Ripeti (Ctrl+Y) e **Annulla tutto** come pulsanti con scritta; **← Torna al PDF** per uscire. Annulla tutto riporta il PDF com'era all'apertura in un passo solo.
- **Ctrl+Z e Ctrl+Y anche dentro i campi di testo** di Cedro, a parole.
- In Rivedi c'è anche il Ripeti.

**Più solido con i file rovinati in Cedro 4 Labs.**

- Un FCS o un CSV TapeStation con un valore infinito non fa più chiudere Cedro (l'asse del grafico cresceva senza fine).
- Un file nuovo aperto dopo averne chiuso un altro non mostra più per un attimo il grafico di quello vecchio, e non fa più cadere Cedro.
- AB1, FCS di testo, vetrini DICOM e download che dichiarano misure impossibili danno un errore invece di chiudere Cedro.
- I video in streaming con playlist rovinate danno un errore invece di chiudere Cedro.
- La citometria ridisegna più leggera i file con tanti eventi.

**Dettatura dal vivo**: la ripassata della frase parte da «Nessuna» (resta il testo scritto mentre parli); si sceglie in Regola.
