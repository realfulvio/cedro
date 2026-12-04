## Scarica questo

| Il tuo computer | File da scaricare |
| --- | --- |
| **Windows** (quasi tutti i PC) | [**Cedro-Setup-{versione}.exe**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Setup-{versione}.exe) |
| **Windows portable** (x64, senza installazione) | [**Cedro-Portable-{versione}-x64.zip**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Portable-{versione}-x64.zip) |
| **Linux** (Wayland con KDE Plasma o GNOME) | [**cedro-{versione}-linux-x64.tar.gz**](https://github.com/{repo}/releases/download/v{versione}/cedro-{versione}-linux-x64.tar.gz) |

Scarica il file e fai doppio clic: si installa sopra la versione che hai (su Linux: estrai il tar.gz e lancia `./install.sh`, senza permessi di amministratore). Se hai già Cedro non serve nemmeno questo: si aggiorna da solo («Controlla aggiornamenti» nel menu dell'icona).
I motori della trascrizione non vanno scaricati a mano: Cedro li prende da solo la prima volta che trascrivi.

## Novità della {versione}

**Cedro 4 Labs legge la citometria a flusso e le sequenze Sanger, e la finestra si adatta a te.**

- **Analizza citometria (FCS 2.0, 3.0, 3.1).** Apri il file del citometro e vedi subito il dot plot FSC × SSC: scegli gli assi, la scala (logaritmica o biesponenziale per i canali di fluorescenza), disegna i gate rettangolari anche uno dentro l'altro e leggi eventi, percentuali, media, mediana e CV. La compensazione scritta nel file si applica da sola. Escono un Excel con statistiche, gate, dati dello strumento ed eventi, a richiesta il CSV degli eventi e il grafico in PNG; c'è anche la copia anonima. Gli stessi assi e gate valgono per tutti i file in coda.
- **Leggi sequenze (AB1 e SCF).** Cromatogramma a colori con le basi, la qualità di ogni base e la linea Q20, panoramica di tutta la corsa e tratto buono riconosciuto da solo. Escono FASTA, FASTQ (quando il file ha la qualità), Excel e PDF, con il taglio delle estremità sotto Q20 e il complemento inverso a richiesta.
- **Pannello unico.** In Labs non c'è più l'interruttore Semplice/Completa: a destra ci sono sempre tutti i comandi del tipo di file.
- **Colonne ridimensionabili.** Trascina il bordo della barra di sinistra (stretta mostra solo le icone) e quello del pannello di destra; doppio clic sul bordo e torna alla misura di partenza. Il file riempie tutto lo spazio che resta.
- **Inizio con la ricerca.** Scrivi un formato o uno strumento («fcs», «tecan», «ab1»…) e Cedro ti dice dove si apre; otto tessere per tipo di dato portano alla pagina giusta, e i file aggiunti da Inizio vanno da soli dove servono.
- **Icone della barra più grandi** e più facili da riconoscere.

**Video dal web scarica le registrazioni GoToWebinar.** Incolla il link della registrazione (anche quello dell'email dopo il webinar): Cedro chiede nome, cognome ed email una volta sola, li ricorda e scarica il video con il suo titolo.
