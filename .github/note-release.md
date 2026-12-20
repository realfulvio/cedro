## Scarica questo

| Il tuo computer | File da scaricare |
| --- | --- |
| **Windows** (quasi tutti i PC) | [**Cedro-Setup-{versione}.exe**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Setup-{versione}.exe) |
| **Windows portable** (x64, senza installazione) | [**Cedro-Portable-{versione}-x64.zip**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Portable-{versione}-x64.zip) |
| **Linux** (Wayland con KDE Plasma o GNOME) | [**cedro-{versione}-linux-x64.tar.gz**](https://github.com/{repo}/releases/download/v{versione}/cedro-{versione}-linux-x64.tar.gz) |

Scarica il file e fai doppio clic: si installa sopra la versione che hai (su Linux: estrai il tar.gz e lancia `./install.sh`, senza permessi di amministratore). Se hai già Cedro non serve nemmeno questo: si aggiorna da solo («Controlla aggiornamenti» nel menu dell'icona).
I motori della trascrizione non vanno scaricati a mano: Cedro li prende da solo la prima volta che trascrivi.

## Novità della {versione}

- **Comprimi PDF riduce davvero.** Metà dei PDF veri uscivano identici a qualsiasi livello perché Cedro saltava le immagini che non sapeva leggere. Ora riduce anche le immagini PNG dentro il PDF (img2pdf, app di scansione, Acrobat), i JPEG CMYK di Photoshop e InDesign (gli inchiostri restano gli stessi), le immagini a tavolozza e i JPEG 2000 delle fotocopiatrici. Esempi su PDF di prova con «Equilibrata»: PNG da img2pdf −90%, CMYK −71%, tavolozza a 256 colori −73%, JPEG 2000 −77%.
- **Foto a 72 dpi su pagine enormi.** Le pagine più grandi di un A3 contano come un A3 per la risoluzione, così anche le foto messe in PDF a 72 dpi si riducono (con «Forte» −64%).
