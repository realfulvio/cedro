## Scarica questo

| Il tuo computer | File da scaricare |
| --- | --- |
| **Windows** (quasi tutti i PC) | [**Cedro-Setup-{versione}.exe**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Setup-{versione}.exe) |
| **Windows portable** (x64, senza installazione) | [**Cedro-Portable-{versione}-x64.zip**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Portable-{versione}-x64.zip) |
| **Linux** (Wayland con KDE Plasma o GNOME) | [**cedro-{versione}-linux-x64.tar.gz**](https://github.com/{repo}/releases/download/v{versione}/cedro-{versione}-linux-x64.tar.gz) |

Scarica il file e fai doppio clic: si installa sopra la versione che hai (su Linux: estrai il tar.gz e lancia `./install.sh`, senza permessi di amministratore). Se hai già Cedro non serve nemmeno questo: si aggiorna da solo («Controlla aggiornamenti» nel menu dell'icona).
I motori della trascrizione non vanno scaricati a mano: Cedro li prende da solo la prima volta che trascrivi.

## Novità della {versione}

Versione di manutenzione: i componenti interni di Cedro sono aggiornati alle ultime versioni, con le loro correzioni di sicurezza e di stabilità. Il modo di usare Cedro non cambia.

- **PDF in testo** (Converti › Testo): il testo cinese, giapponese e coreano esce tutto (prima a volte solo la prima riga), e alcuni PDF che uscivano con simboli strani ora escono giusti.
- **PDF**: aggiornati sia il motore che disegna le pagine sia la libreria che le modifica e le salva. Recuperano di più dai PDF rovinati (per esempio i campi di un modulo danneggiato). Pagine, Word, Excel e PDF modificati escono uguali a prima.
- **SVG e foto HEIC più veloci**: un SVG senza testo si converte in circa un settimo del tempo, una foto HEIC grande in PNG in meno della metà.
- **SVG rovinati**: un SVG con misure assurde ora dice «misure non valide» invece di un errore interno, e da riga di comando non si chiude più.
- **Excel** esportati e documenti **Word .doc** vecchi: librerie aggiornate.
- **Sicurezza**: chiusi tre avvisi sui file JSON costruiti apposta e uno sugli indirizzi web. Tolta una libreria delle date che non è più mantenuta.
