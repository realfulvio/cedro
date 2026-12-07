## Scarica questo

| Il tuo computer | File da scaricare |
| --- | --- |
| **Windows** (quasi tutti i PC) | [**Cedro-Setup-{versione}.exe**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Setup-{versione}.exe) |
| **Windows portable** (x64, senza installazione) | [**Cedro-Portable-{versione}-x64.zip**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Portable-{versione}-x64.zip) |
| **Linux** (Wayland con KDE Plasma o GNOME) | [**cedro-{versione}-linux-x64.tar.gz**](https://github.com/{repo}/releases/download/v{versione}/cedro-{versione}-linux-x64.tar.gz) |

Scarica il file e fai doppio clic: si installa sopra la versione che hai (su Linux: estrai il tar.gz e lancia `./install.sh`, senza permessi di amministratore). Se hai già Cedro non serve nemmeno questo: si aggiorna da solo («Controlla aggiornamenti» nel menu dell'icona).
I motori della trascrizione non vanno scaricati a mano: Cedro li prende da solo la prima volta che trascrivi.

## Novità della {versione}

**La versione portable si apre col doppio clic.**

- **Il doppio clic su cedro.exe della portable apre la finestra.** Prima metteva solo l'icona vicino all'orologio (spesso nascosta nella freccia) e sembrava che Cedro non partisse o ci mettesse tanto. Se Cedro è già aperto, un altro doppio clic mostra la sua finestra invece di non fare niente. All'avvio con Windows la portable resta nella tray, come prima.
- **La portable non si prende i file firmati del Cedro installato.** Se sul PC c'è anche Cedro installato, il doppio clic sui .p7m resta a lui: cancellando la cartella della portable non si rompe più.
- **Avvio più leggero.** Cedro riscriveva a ogni avvio le associazioni dei file firmati e faceva ridisegnare icone e desktop a Explorer: ora lo fa solo se è cambiato qualcosa.
- **Il LEGGIMI della portable** spiega come evitare l'«Avviso di sicurezza» di Windows al primo avvio (Proprietà dello zip → Sblocca, prima di estrarlo).
