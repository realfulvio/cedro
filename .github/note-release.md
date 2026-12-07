## Scarica questo

| Il tuo computer | File da scaricare |
| --- | --- |
| **Windows** (quasi tutti i PC) | [**Cedro-Setup-{versione}.exe**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Setup-{versione}.exe) |
| **Windows portable** (x64, senza installazione) | [**Cedro-Portable-{versione}-x64.zip**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Portable-{versione}-x64.zip) |
| **Linux** (Wayland con KDE Plasma o GNOME) | [**cedro-{versione}-linux-x64.tar.gz**](https://github.com/{repo}/releases/download/v{versione}/cedro-{versione}-linux-x64.tar.gz) |

Scarica il file e fai doppio clic: si installa sopra la versione che hai (su Linux: estrai il tar.gz e lancia `./install.sh`, senza permessi di amministratore). Se hai già Cedro non serve nemmeno questo: si aggiorna da solo («Controlla aggiornamenti» nel menu dell'icona).
I motori della trascrizione non vanno scaricati a mano: Cedro li prende da solo la prima volta che trascrivi.

## Novità della {versione}

**Cedro 4 Labs salva i vetrini digitali come vetrini, non come foto enormi.**

- **Nuova uscita SVS (Aperio).** In «Salva immagini e vetrini», quando il file è un vetrino (MIRAX .mrxs, Hamamatsu .ndpi, Aperio .svs, Olympus .vsi), la prima riga di «Trasforma in» è **SVS**: un vetrino a livelli con tessere JPEG, l'etichetta e la foto del vetrino dentro, i micrometri per pixel e l'ingrandimento dello scanner. Si apre in QuPath, ImageScope, OpenSlide e nei programmi che leggono gli Aperio.
- **Nuova uscita OME-TIFF a livelli.** Lo stesso vetrino nel formato aperto della microscopia, per QuPath, OMERO e Fiji.
- **Pochi GB invece di decine.** Un MIRAX da 153.856 × 334.848 pixel in TIFF senza perdita superava i 90 GB; in SVS la qualità è alta (JPEG 90, colori pieni 4:4:4) e il vetro vuoto si scrive una volta sola, quindi il file è una frazione di quello.
- **Senza riempire la memoria.** Il vetrino si legge una fila di tessere alla volta e la piramide esce in una sola passata, su tutti i core, con l'avanzamento nella coda.
