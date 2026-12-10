## Scarica questo

| Il tuo computer | File da scaricare |
| --- | --- |
| **Windows** (quasi tutti i PC) | [**Cedro-Setup-{versione}.exe**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Setup-{versione}.exe) |
| **Windows portable** (x64, senza installazione) | [**Cedro-Portable-{versione}-x64.zip**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Portable-{versione}-x64.zip) |
| **Linux** (Wayland con KDE Plasma o GNOME) | [**cedro-{versione}-linux-x64.tar.gz**](https://github.com/{repo}/releases/download/v{versione}/cedro-{versione}-linux-x64.tar.gz) |

Scarica il file e fai doppio clic: si installa sopra la versione che hai (su Linux: estrai il tar.gz e lancia `./install.sh`, senza permessi di amministratore). Se hai già Cedro non serve nemmeno questo: si aggiorna da solo («Controlla aggiornamenti» nel menu dell'icona).
I motori della trascrizione non vanno scaricati a mano: Cedro li prende da solo la prima volta che trascrivi.

## Novità della {versione}

Versione di correzioni: il testo dei PDF esce giusto.

- **PDF in testo** (Converti › Testo): ora Cedro legge il PDF come fa per «PDF in Word». I PDF salvati da Word che uscivano a pezzi, una o due lettere per riga, danno parole e paragrafi interi. I caratteri dei font incorporati e le legature come «fi» escono giusti invece che come simboli strani. Le righe di un paragrafo tornano un paragrafo solo, le tabelle escono una riga per riga con le celle separate da tabulazioni, le colonne una dopo l'altra. Restano il testo invisibile dei PDF scansionati ricercabili e le scritte ruotate a margine.
- **PDF in Word ed Excel**: le parole non si attaccano più nel testo giustificato stretto (PDF fatti da Word con Acrobat, articoli scritti in LaTeX). Le intestazioni di tabella con celle unite non spezzano più le parole. Il testo in grassetto degli articoli LaTeX, scritto con caratteri a puntini, non sparisce più.
