## Scarica questo

| Il tuo computer | File da scaricare |
| --- | --- |
| **Windows** (quasi tutti i PC) | [**Cedro-Setup-{versione}.exe**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Setup-{versione}.exe) |
| **Windows portable** (x64, senza installazione) | [**Cedro-Portable-{versione}-x64.zip**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Portable-{versione}-x64.zip) |
| **Linux** (Wayland con KDE Plasma o GNOME) | [**cedro-{versione}-linux-x64.tar.gz**](https://github.com/{repo}/releases/download/v{versione}/cedro-{versione}-linux-x64.tar.gz) |

Scarica il file e fai doppio clic: si installa sopra la versione che hai (su Linux: estrai il tar.gz e lancia `./install.sh`, senza permessi di amministratore). Se hai già Cedro non serve nemmeno questo: si aggiorna da solo («Controlla aggiornamenti» nel menu dell'icona).
I motori della trascrizione non vanno scaricati a mano: Cedro li prende da solo la prima volta che trascrivi.

## Novità della {versione}

**Download molto più veloci.**

- **Modelli e componenti scaricati a blocchi.** I modelli della trascrizione, del riassunto e delle voci, e i programmi che Cedro prende al primo uso (yt-dlp, ffmpeg, deno), arrivano con otto connessioni insieme invece di una: un modello da 487 MB è passato da 70 a 10 secondi (da 7 a 48 MB/s). Se la rete cade, si riprende da dove era arrivato.
- **Server di riserva.** Se Hugging Face o GitHub non rispondono, Cedro prova da solo un server di riserva pubblico, solo per i file di cui conosce già il codice di controllo SHA-256: se un solo byte è diverso, il file viene scartato.
- **Video dal web senza yt-dlp per i link diretti.** I link che puntano direttamente a un file audio o video (.mp4, .webm, .mp3…) o a un flusso HLS (.m3u8) o DASH (.mpd) li scarica Cedro da solo, otto pezzi alla volta, anche i flussi cifrati AES-128 e quelli con audio e video separati. Per questi link non serve più scaricare yt-dlp e deno. Dirette e video protetti passano ancora a yt-dlp.
- **yt-dlp più veloce sui flussi.** Per i siti che passano da yt-dlp, i video a pezzi scaricano otto pezzi alla volta.
