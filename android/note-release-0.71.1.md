APK per Android (arm64, Android 8 o successivo).

## Novità della 0.71.1

Cedro per Android si allinea alla 0.71.1 del computer.

### Annulla e Ripeti
- Due frecce in alto a destra dove si cambia qualcosa: in Rivedi (testo e nomi di chi parla), nei gate della citometria, in PDF › Pagine (pagine girate, tolte o spostate) e nell'elenco dei file da unire (un file tolto per sbaglio torna). Sono grigie quando non c'è niente da annullare o ripetere.
- In Rivedi c'è anche il Ripeti, e una parola scritta si annulla in un passo solo, non lettera per lettera.
- Nell'editor PDF, il foglio «Salva» ha «Annulla tutto: torna com'era», che riporta il PDF com'era all'apertura in un passo; la freccia Annulla rimette le modifiche.

### Detta il referto
- In alto c'è il tasto «Ripassata: sì / no» per la rilettura con large-v3-turbo a Fine. Parte spenta, come sul computer; si accende con un tocco prima di dettare e il telefono se lo ricorda.

### Più solido con i file rovinati
- Un FCS o un CSV TapeStation con un valore infinito non fa più chiudere Cedro.
- AB1, FCS di testo, vetrini DICOM e download che dichiarano misure impossibili danno un errore invece di chiudere Cedro; lo stesso per i video in streaming con playlist rovinate.
- Vetrini MRXS con sovrapposizioni, micron per pixel o ingrandimento impossibili: errore o misure ignorate, niente più blocchi lunghi né misure assurde (anche per gli altri vetrini).
- Documenti Word .doc rovinati non fanno più chiudere Cedro e non riempiono più la memoria; le tabelle RTF con celle senza bordo o con bordi enormi non sballano più le colonne.
- Il referto dettato (Word e testo) e i PDF dell'editor si scrivono prima a parte e poi sostituiscono il file: se il telefono si spegne a metà, il file di prima resta intero.

### Foto per il quaderno
- Uscire e rientrare di corsa dalla fotocamera (per esempio Home e ritorno mentre il mirino si accende) non fa più chiudere Cedro.

### Nomi dei file
- Con nomi molto lunghi, soprattutto in cinese, giapponese o arabo, il file salvato poteva superare il limite di Android e non uscire, e i nomi lunghi perdevano l'estensione. Ora il nome si accorcia senza spezzare le lettere e l'estensione resta.
