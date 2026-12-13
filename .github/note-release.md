## Scarica questo

| Il tuo computer | File da scaricare |
| --- | --- |
| **Windows** (quasi tutti i PC) | [**Cedro-Setup-{versione}.exe**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Setup-{versione}.exe) |
| **Windows portable** (x64, senza installazione) | [**Cedro-Portable-{versione}-x64.zip**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Portable-{versione}-x64.zip) |
| **Linux** (Wayland con KDE Plasma o GNOME) | [**cedro-{versione}-linux-x64.tar.gz**](https://github.com/{repo}/releases/download/v{versione}/cedro-{versione}-linux-x64.tar.gz) |

Scarica il file e fai doppio clic: si installa sopra la versione che hai (su Linux: estrai il tar.gz e lancia `./install.sh`, senza permessi di amministratore). Se hai già Cedro non serve nemmeno questo: si aggiorna da solo («Controlla aggiornamenti» nel menu dell'icona).
I motori della trascrizione non vanno scaricati a mano: Cedro li prende da solo la prima volta che trascrivi.

## Novità della {versione}

- **Cedro 4 Labs, copie anonime SVS e pacchetti di consulto.** Cedro cancella anche i metadati personali delle pagine eliminate e riconosce le diciture LABEL e MACRO in maiuscolo. Per i file già esportati con versioni precedenti, rifai la copia partendo dall’originale e controllala prima di condividerla.
- **Cedro 4 Labs, scala delle immagini.** Nei file Olympus cellSens VSI la misura del pixel resta associata alla scansione corretta anche quando viene dopo il nome. Se manca la calibrazione, il messaggio di esportazione a 16 bit non indica più che è presente.
- **Cedro 4 Labs, creazione dei pacchetti dati.** La scelta di sostituire, saltare o numerare una copia vale anche per il file di impronta accanto allo ZIP. Salvando nella cartella dei dati, il pacchetto non include più sé stesso.
- **Cedro 4 Labs, verifica dei pacchetti dati.** Se l’elenco delle impronte BagIt è danneggiato o contiene righe duplicate, Cedro lo segnala. Controlla anche il file che protegge l’elenco, quando è presente.
- **Esportazione da riga di comando.** Con `strumento --senza-excel --piatto` ottieni solo il CSV piatto, in qualunque ordine scrivi le due opzioni. Per aggiungere il file Allotrope usa `--allotrope`.
- **Linux.** Risolto un arresto che poteva verificarsi alla fine dei comandi brevi, anche quando il file era già stato salvato correttamente.
