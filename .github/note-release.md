## Scarica questo

| Il tuo computer | File da scaricare |
| --- | --- |
| **Windows** (quasi tutti i PC) | [**Cedro-Setup-{versione}.exe**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Setup-{versione}.exe) |
| **Windows portable** (x64, senza installazione) | [**Cedro-Portable-{versione}-x64.zip**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Portable-{versione}-x64.zip) |
| **Linux** (Wayland con KDE Plasma o GNOME) | [**cedro-{versione}-linux-x64.tar.gz**](https://github.com/{repo}/releases/download/v{versione}/cedro-{versione}-linux-x64.tar.gz) |

Scarica il file e fai doppio clic: si installa sopra la versione che hai (su Linux: estrai il tar.gz e lancia `./install.sh`, senza permessi di amministratore). Se hai già Cedro non serve nemmeno questo: si aggiorna da solo («Controlla aggiornamenti» nel menu dell'icona).
I motori della trascrizione non vanno scaricati a mano: Cedro li prende da solo la prima volta che trascrivi.

## Novità della {versione}

Correzione importante per chi salva i vetrini da Cedro 4 Labs.

- **Vetrini salvati in SVS con i colori giusti**: i vetrini salvati da Cedro in SVS e in OME-TIFF (dalla 0.68.0 alla 0.72.2) si aprivano giusti in Cedro, OpenSlide e QuPath con OpenSlide, ma in Aperio ImageScope e nei programmi che usano Bio-Formats (QuPath, Fiji, OMERO) uscivano con il vetro fucsia e i nuclei verdi. Ora le tessere sono scritte come quelle degli scanner Aperio (JPEG in RGB) e i colori sono giusti ovunque. I file già salvati con le versioni precedenti vanno salvati di nuovo: dal vetrino originale (MRXS, NDPI, CZI…) è meglio; se c'è solo l'SVS vecchio, aprilo in Cedro (che lo legge giusto) e salvalo di nuovo in SVS.
- **Vetrini salvati in DICOM**: ora si aprono anche in OpenSlide (e nei programmi che lo usano), che prima li rifiutava.
- **Copia anonima dei file FCS**: con i file di alcuni citometri (es. CyFlow Cube) la copia anonima usciva illeggibile negli altri programmi (FlowIO). Corretto.
- **Messaggi di Cedro 4 Labs tradotti**: vetrini, annotazioni QuPath, tessere e copie anonime DICOM mostravano ancora frasi in italiano nelle altre lingue; in inglese ora i decimali usano il punto.
- **Ecografie DICOM a tavolozza segmentata** (es. ecografi Aloka): prima Cedro non le apriva, ora sì.
