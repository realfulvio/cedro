## Scarica questo

| Il tuo computer | File da scaricare |
| --- | --- |
| **Windows** (quasi tutti i PC) | [**Cedro-Setup-{versione}.exe**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Setup-{versione}.exe) |
| **Windows portable** (x64, senza installazione) | [**Cedro-Portable-{versione}-x64.zip**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Portable-{versione}-x64.zip) |
| **Linux** (Wayland con KDE Plasma o GNOME) | [**cedro-{versione}-linux-x64.tar.gz**](https://github.com/{repo}/releases/download/v{versione}/cedro-{versione}-linux-x64.tar.gz) |

Scarica il file e fai doppio clic: si installa sopra la versione che hai (su Linux: estrai il tar.gz e lancia `./install.sh`, senza permessi di amministratore). Se hai già Cedro non serve nemmeno questo: si aggiorna da solo («Controlla aggiornamenti» nel menu dell'icona).
I motori della trascrizione non vanno scaricati a mano: Cedro li prende da solo la prima volta che trascrivi.

## Novità della {versione}

**Cedro 4 Labs scrive mentre detti: registri dal microfono, metti in pausa, riprendi, e il referto è già nel Word.**

- **Nuova scheda «Detta dal vivo»** in «Trascrivi e riassumi» (anche «Detta ora» nella tessera Audio di Inizio e «Detta il referto» in «Firma e manda referti»). Pulsanti grandi **Registra, Pausa, Fine**, oppure F9 (registra/pausa) e F10 (fine).
- **Il testo esce mentre parli**: ogni frase compare sul foglio pochi secondi dopo la pausa, nelle sezioni del modello scelto (Referto istologico: Macroscopia, Microscopia, Diagnosi; citologico; riscontro autoptico; foglio vuoto).
- **Ripassata col modello più preciso** (Large-v3 con 8 ipotesi): con la scheda video avviene subito dopo ogni frase, senza scheda video quando premi Fine. Le parole cambiate si accendono in giallo.
- **Termini di anatomia patologica**: istotipi, gradi (FNCLCC, Gleason, Nottingham, Breslow), anticorpi e Ki-67 riconosciuti e scritti giusti; anche veterinaria e biotech.
- **«Le mie parole»**: clicchi una parola sbagliata, la correggi e Cedro la scrive sempre così.
- **Comandi a voce**: «virgola», «punto a capo», «apri parentesi», «sezione diagnosi», «cancella l'ultima frase», «nuovo paragrafo».
- **Salva in Word, testo e audio** (FLAC, WAV o MP3) con un clic; poi «Manda alla firma», «Riassumi» o «Togli i nomi».
- **Non si perde niente**: il dettato si salva da solo a ogni frase; se Cedro si chiude, alla riapertura lo riprendi. Pausa da sola dopo 2 minuti di silenzio.
- Tutto resta sul PC, come sempre.

**La versione portable si apre col doppio clic.**

- **Il doppio clic su cedro.exe della portable apre la finestra.** Prima metteva solo l'icona vicino all'orologio (spesso nascosta nella freccia) e sembrava che Cedro non partisse o ci mettesse tanto. Se Cedro è già aperto, un altro doppio clic mostra la sua finestra invece di non fare niente. All'avvio con Windows la portable resta nella tray, come prima.
- **La portable non si prende i file firmati del Cedro installato.** Se sul PC c'è anche Cedro installato, il doppio clic sui .p7m resta a lui: cancellando la cartella della portable non si rompe più.
- **Avvio più leggero.** Cedro riscriveva a ogni avvio le associazioni dei file firmati e faceva ridisegnare icone e desktop a Explorer: ora lo fa solo se è cambiato qualcosa.
- **Il LEGGIMI della portable** spiega come evitare l'«Avviso di sicurezza» di Windows al primo avvio (Proprietà dello zip → Sblocca, prima di estrarlo).
