## Scarica questo

| Il tuo computer | File da scaricare |
| --- | --- |
| **Windows** (quasi tutti i PC) | [**Cedro-Setup-{versione}.exe**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Setup-{versione}.exe) |
| **Windows portable** (x64, senza installazione) | [**Cedro-Portable-{versione}-x64.zip**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Portable-{versione}-x64.zip) |
| **Linux** (Wayland con KDE Plasma o GNOME) | [**cedro-{versione}-linux-x64.tar.gz**](https://github.com/{repo}/releases/download/v{versione}/cedro-{versione}-linux-x64.tar.gz) |

Scarica il file e fai doppio clic: si installa sopra la versione che hai (su Linux: estrai il tar.gz e lancia `./install.sh`, senza permessi di amministratore). Se hai già Cedro non serve nemmeno questo: si aggiorna da solo («Controlla aggiornamenti» nel menu dell'icona).
I motori della trascrizione non vanno scaricati a mano: Cedro li prende da solo la prima volta che trascrivi.

## Novità della {versione}

Versione di correzioni e di velocità, dopo un'altra prova con migliaia di file rovinati apposta (vetrini, dati degli strumenti Agilent, manifesti dei video, PDF).

- **Cedro 4 Labs, «Converti file» da Leggi sequenze o Citometria**: ora porta davvero alla conversione dei file in coda. Prima il clic non faceva niente.
- **Vetrini più fluidi**: trascinare un vetrino grande ingrandito è da due a tre volte più fluido, e dopo uno zoom o un salto lo schermo si riempie in meno della metà del tempo (le tessere si leggono su più core).
- **Copia anonima dei vetrini rovinati** (SVS e NDPI): un file con misure impossibili non scrive più gigabyte di zeri e non fa chiudere Cedro.
- **Elettroforesi Agilent**: un file con un asse di valori assurdi non blocca più la finestra.
- **Editor PDF, Pagine**: gli intervalli di pagine su PDF con migliaia di pagine non rallentano più il pannello.
- **Video dal web e dettatura**: manifesti HLS/DASH con numeri enormi e un microfono che dichiara 0 Hz non mandano più in errore o in blocco.
