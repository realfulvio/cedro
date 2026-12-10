## Scarica questo

| Il tuo computer | File da scaricare |
| --- | --- |
| **Windows** (quasi tutti i PC) | [**Cedro-Setup-{versione}.exe**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Setup-{versione}.exe) |
| **Windows portable** (x64, senza installazione) | [**Cedro-Portable-{versione}-x64.zip**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Portable-{versione}-x64.zip) |
| **Linux** (Wayland con KDE Plasma o GNOME) | [**cedro-{versione}-linux-x64.tar.gz**](https://github.com/{repo}/releases/download/v{versione}/cedro-{versione}-linux-x64.tar.gz) |

Scarica il file e fai doppio clic: si installa sopra la versione che hai (su Linux: estrai il tar.gz e lancia `./install.sh`, senza permessi di amministratore). Se hai già Cedro non serve nemmeno questo: si aggiorna da solo («Controlla aggiornamenti» nel menu dell'icona).
I motori della trascrizione non vanno scaricati a mano: Cedro li prende da solo la prima volta che trascrivi.

## Novità della {versione}

Versione di manutenzione: i componenti interni di Cedro sono aggiornati alle ultime versioni, con le correzioni di sicurezza e di stabilità che portano. Niente cambia nel modo di usare Cedro.

- **PDF**: il motore che disegna le pagine è nuovo (più veloce e più preciso), legge meglio i PDF cifrati o rovinati e i caratteri cinesi, giapponesi e coreani. Anche la libreria che modifica e salva i PDF è nuova: legge meglio il testo dei PDF con caratteri particolari e i segnalibri rovinati.
- **Immagini SVG**: i filtri (sfocature, ombre) si disegnano più in fretta.
- **Foto HEIC** dell'iPhone, **Excel** esportati e documenti **Word .doc** vecchi: librerie aggiornate.
- **Sicurezza**: chiusi tre avvisi su file JSON costruiti apposta e uno sugli indirizzi web; tolta una libreria delle date non più mantenuta.
- La trascrizione usa la stessa versione del motore di calcolo dell'OCR.
