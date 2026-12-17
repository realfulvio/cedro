## Scarica questo

| Il tuo computer | File da scaricare |
| --- | --- |
| **Windows** (quasi tutti i PC) | [**Cedro-Setup-{versione}.exe**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Setup-{versione}.exe) |
| **Windows portable** (x64, senza installazione) | [**Cedro-Portable-{versione}-x64.zip**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Portable-{versione}-x64.zip) |
| **Linux** (Wayland con KDE Plasma o GNOME) | [**cedro-{versione}-linux-x64.tar.gz**](https://github.com/{repo}/releases/download/v{versione}/cedro-{versione}-linux-x64.tar.gz) |

Scarica il file e fai doppio clic: si installa sopra la versione che hai (su Linux: estrai il tar.gz e lancia `./install.sh`, senza permessi di amministratore). Se hai già Cedro non serve nemmeno questo: si aggiorna da solo («Controlla aggiornamenti» nel menu dell'icona).
I motori della trascrizione non vanno scaricati a mano: Cedro li prende da solo la prima volta che trascrivi.

## Novità della {versione}

- **Cedro 4 Labs più fluido.** Le pagine con il file al centro (tutte tranne Inizio, i referti e la trascrizione) si ridisegnano circa tre volte più in fretta: a 1920×1080 un fotogramma passa da circa 55 a 16 millisecondi. L'aspetto resta identico.
- **Avvio e ridimensionamento della finestra.** La prima schermata compare prima (da circa 270 a 80 millisecondi in Cedro, da 260 a 60 in Cedro 4 Labs) e trascinare il bordo della finestra non scatta più: ogni fotogramma passa da oltre 200 a circa 30 millisecondi.
- **Meno lavoro a finestra ferma.** Con il cursore in un campo di testo Cedro ridisegna la finestra solo quando il cursore lampeggia: 6 volte in 3 secondi invece di 27. Sui portatili consuma meno batteria.
- **Segnala un problema.** Se il servizio non accetta una segnalazione rimasta in coda per un suo errore, le altre partono lo stesso. Una segnalazione che non riesce a partire per due settimane viene tolta dalla coda.
