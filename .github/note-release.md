## Scarica questo

| Il tuo computer | File da scaricare |
| --- | --- |
| **Windows** (quasi tutti i PC) | [**Cedro-Setup-{versione}.exe**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Setup-{versione}.exe) |
| **Windows portable** (x64, senza installazione) | [**Cedro-Portable-{versione}-x64.zip**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Portable-{versione}-x64.zip) |
| **Linux** (Wayland con KDE Plasma o GNOME) | [**cedro-{versione}-linux-x64.tar.gz**](https://github.com/{repo}/releases/download/v{versione}/cedro-{versione}-linux-x64.tar.gz) |

Scarica il file e fai doppio clic: si installa sopra la versione che hai (su Linux: estrai il tar.gz e lancia `./install.sh`, senza permessi di amministratore). Se hai già Cedro non serve nemmeno questo: si aggiorna da solo («Controlla aggiornamenti» nel menu dell'icona).
I motori della trascrizione non vanno scaricati a mano: Cedro li prende da solo la prima volta che trascrivi.

## Novità della {versione}

- **Comprimi PDF: le foto per la stampa non escono più in negativo.** Nei PDF con foto CMYK salvate senza perdite o a tavolozza, tipiche dei file per la tipografia, la compressione girava i colori e la foto usciva quasi nera. Succedeva dalla 0.73.3.
- **Comprimi PDF: colori fedeli anche nei casi rari.** Alcune immagini (JPEG con i colori descritti solo dal PDF, trasparenze già mescolate con lo sfondo, JPEG 2000 con i valori girati) potevano cambiare colore: ora restano come sono. Un PDF con una tavolozza incompleta ora si comprime, e uno rovinato non chiude più Cedro né riempie la memoria.
- **Oscura: il nero di stampa resta nero.** Oscurando una parte di una foto CMYK di Photoshop, i neri della foto potevano diventare bianchi.
- **Cedro 4 Labs: copie anonime dei vetrini più sicure.** Nei file di alcuni scanner restavano dati leggibili con un editor di testo: negli Olympus VSI il nome utente, il percorso, il nome del file e le date; negli Hamamatsu NDPI il nome del vetrino e la data dentro la foto tolta, e i numeri di serie dello scanner; negli Aperio SVS l'etichetta e la foto del vetrino quando il file non dice cosa sono. Ora si tolgono. Se devi ancora consegnare copie anonime fatte con una versione precedente, rifalle.
- **Cedro 4 Labs: vetrini rovinati.** Una data scritta male in un file SVS poteva chiudere Cedro durante la copia anonima.
