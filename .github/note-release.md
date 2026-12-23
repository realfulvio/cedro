## Scarica questo

| Il tuo computer | File da scaricare |
| --- | --- |
| **Windows** (quasi tutti i PC) | [**Cedro-Setup-{versione}.exe**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Setup-{versione}.exe) |
| **Windows portable** (x64, senza installazione) | [**Cedro-Portable-{versione}-x64.zip**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Portable-{versione}-x64.zip) |
| **Linux** (Wayland con KDE Plasma o GNOME) | [**cedro-{versione}-linux-x64.tar.gz**](https://github.com/{repo}/releases/download/v{versione}/cedro-{versione}-linux-x64.tar.gz) |

Scarica il file e fai doppio clic: si installa sopra la versione che hai (su Linux: estrai il tar.gz e lancia `./install.sh`, senza permessi di amministratore). Se hai già Cedro non serve nemmeno questo: si aggiorna da solo («Controlla aggiornamenti» nel menu dell'icona).
I motori della trascrizione non vanno scaricati a mano: Cedro li prende da solo la prima volta che trascrivi.

## Novità della {versione}

- **«Annulla» mentre converti più file.** Durante la conversione di una cartella di file, accanto al conto c'è «Annulla»: Cedro finisce quelli che ha in mano e si ferma. I file già pronti restano, gli altri rimangono in coda e «Converti» riparte da lì, senza doppioni.
- **Si ferma anche la ruota.** Su Windows «Annulla» sta nella linea di avanzamento in basso a destra, su KDE Plasma nella notifica. Dal menu dell'icona, su Windows e Linux, c'è «Ferma la conversione» con il conto dei file.
- **KDE Plasma: gli errori della ruota si vedono.** Quando la ruota non riusciva a convertire un file, la notifica spariva senza dire niente: ora resta con il motivo.
