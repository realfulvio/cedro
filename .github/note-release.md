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

- **PDF in testo** (Converti › Testo): su alcuni PDF il testo usciva a pezzi o con simboli strani, ora esce giusto. Succedeva per esempio con le pubblicazioni del fisco americano, con le lettere accentate e con le legature come «fi».
- **PDF**: aggiornati sia il motore che disegna le pagine sia la libreria che le modifica e le salva. Leggono meglio i PDF cifrati, quelli rovinati e i caratteri cinesi, giapponesi e coreani. Le pagine e i file Word che escono sono uguali a prima.
- **SVG rovinati**: un SVG con misure assurde non fa più chiudere Cedro, mostra un errore.
- **Foto HEIC** dell'iPhone, **Excel** esportati e documenti **Word .doc** vecchi: librerie aggiornate. Alcuni .doc rovinati che prima non si aprivano ora si convertono.
- **Sicurezza**: chiusi tre avvisi sui file JSON costruiti apposta e uno sugli indirizzi web. Tolta una libreria delle date che non è più mantenuta.
