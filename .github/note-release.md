## Scarica questo

| Il tuo computer | File da scaricare |
| --- | --- |
| **Windows** (quasi tutti i PC) | [**Cedro-Setup-{versione}.exe**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Setup-{versione}.exe) |
| **Windows portable** (x64, senza installazione) | [**Cedro-Portable-{versione}-x64.zip**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Portable-{versione}-x64.zip) |
| **Linux** (Wayland con KDE Plasma o GNOME) | [**cedro-{versione}-linux-x64.tar.gz**](https://github.com/{repo}/releases/download/v{versione}/cedro-{versione}-linux-x64.tar.gz) |

Scarica il file e fai doppio clic: si installa sopra la versione che hai (su Linux: estrai il tar.gz e lancia `./install.sh`, senza permessi di amministratore). Se hai già Cedro non serve nemmeno questo: si aggiorna da solo («Controlla aggiornamenti» nel menu dell'icona).
I motori della trascrizione non vanno scaricati a mano: Cedro li prende da solo la prima volta che trascrivi.

## Novità della {versione}

- **Cartelle di foto e PDF più in fretta.** Convertire tante foto e comprimere tanti PDF usa più processori insieme, dalla finestra e dalla ruota: 60 foto grandi in PNG da 15,8 a 6,6 secondi. Anche un solo PDF di scansioni si comprime prima (24 pagine da 5,2 a 1,7 secondi), con lo stesso identico risultato. Se parte un altro lavoro, la cartella gli cede il posto e poi riprende.
- **Code lunghe che non rallentano la finestra.** Con 1000 PDF in coda, a lavoro finito, un fotogramma passa da 537 a 23 millisecondi. Le miniature di 1000 foto occupano 135 MB invece di 421 e quelle delle foto grandi si preparano in circa metà tempo.
- **Cedro 4 Labs: vetrini più fluidi.** Le tessere del vetrino si disegnano circa dieci volte più in fretta mentre lo trascini e lo ingrandisci.
- **Linux con lo schermo al 125% o al 150%.** La finestra si disegna alla misura vera dello schermo: testo più nitido e meno lavoro per il processore.
- **I PDF già fatti non si rifanno.** Aggiungere un PDF alla coda faceva rifare da capo quelli già compressi, divisi o sistemati: ora Cedro lavora solo quello nuovo.
- **Unisci PDF e Figura.** Dopo aver unito i file, togliere una spunta o cambiare l'ordine non faceva rifare il risultato: ora sì.
- **Linux: la X non chiude più a metà lavoro.** Chiudendo dalla X durante una conversione, o con modifiche a un PDF non salvate, Cedro si chiudeva senza chiedere e lasciava file vuoti nella cartella. Ora avvisa, come già faceva su Windows. Anche «Esci» dall'icona non lascia più file a metà.
- **Linux: meno memoria occupata.** Finita e tolta una cartella di foto, la memoria torna libera senza chiudere la finestra.
- **Windows: la ruota vale per tutta la selezione.** Con più file selezionati in Esplora file o sul desktop, la ruota lavorava solo quello cliccato: ora li lavora tutti.
- **Windows: nomi dei file puliti.** Nella linea di avanzamento della ruota i nomi comparivano fra due quadratini.
- **Pagina iniziale.** Sparite le righine orizzontali sulle immagini dei riquadri.
