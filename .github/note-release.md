## Scarica questo

| Il tuo computer | File da scaricare |
| --- | --- |
| **Windows** (quasi tutti i PC) | [**Cedro-Setup-{versione}.exe**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Setup-{versione}.exe) |
| **Windows portable** (x64, senza installazione) | [**Cedro-Portable-{versione}-x64.zip**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Portable-{versione}-x64.zip) |
| **Linux** (Wayland con KDE Plasma o GNOME) | [**cedro-{versione}-linux-x64.tar.gz**](https://github.com/{repo}/releases/download/v{versione}/cedro-{versione}-linux-x64.tar.gz) |

Scarica il file e fai doppio clic: si installa sopra la versione che hai (su Linux: estrai il tar.gz e lancia `./install.sh`, senza permessi di amministratore). Se hai già Cedro non serve nemmeno questo: si aggiorna da solo («Controlla aggiornamenti» nel menu dell'icona).
I motori della trascrizione non vanno scaricati a mano: Cedro li prende da solo la prima volta che trascrivi.

## Novità della {versione}

Versione di correzioni: Cedro è stato provato con migliaia di file rovinati apposta (vetrini, PDF, Office, audio e video, immagini).

- **Aggiornamento**: parte un solo download alla volta e si vede quanto manca, in MB. Prima un secondo clic su «Aggiorna» o «Controlla ora» poteva avviarne un altro. Un download interrotto a metà non viene più installato.
- **Vetrini MRXS (3DHistech)**: un file con misure impossibili (sovrapposizione delle tessere, micron per pixel, ingrandimento) dà un errore o le ignora, invece di bloccare Cedro per molti secondi o mostrare misure assurde. Lo stesso per i micron per pixel e l'ingrandimento degli altri vetrini.
- **Documenti Word .doc rovinati**: non fanno più chiudere Cedro e non riempiono più la memoria (un file poteva chiedere 8 GB).
- **Documenti RTF**: una tabella con una cella senza bordo destro, o con bordi enormi, non sballa più il calcolo delle colonne.
- **Salvataggi più sicuri**: i Lavori di Labs, il dettato (Word e testo, scelte e «Le mie parole») e i PDF dell'editor si scrivono prima a parte e poi sostituiscono il file: se il PC si spegne a metà il file di prima resta intero.
- **Anteprima dei fogli di calcolo grandi** un po' più veloce (circa 8% su un Excel da 30.000 righe).
