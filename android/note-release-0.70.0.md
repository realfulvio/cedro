APK per Android (arm64, Android 8 o successivo).

## Novità della 0.70.0

Arriva Cedro 4 Labs sul telefono, «da banco»: una tessera larga in Inizio apre il banco di laboratorio, con otto tessere colorate come le pagine di Labs sul computer e il caso sempre in cima.

### Vetrini
- SVS, NDPI, MRXS, VSI e DICOM WSI si aprono nel visore a tutto schermo: si sposta con un dito, si ingrandisce col pizzico o coi tasti più e meno, «Intero» torna al vetrino tutto, e la panoramica in alto a sinistra mostra dove sei. Lo stesso motore a tessere del computer, quindi anche i vetrini grandi si guardano senza caricarli tutti in memoria.
- Sotto il vetrino l'ingrandimento e la risoluzione (µm/px) in uso, con la barra di scala che si adatta allo zoom.
- Le annotazioni di QuPath (GeoJSON) si trovano da sole accanto al vetrino, si scelgono dal file o si condividono insieme al vetrino (allora si vedono subito); le classi si accendono e spengono, e un tocco su una regione dice area e perimetro misurati sul vetrino.
- Le schede Etichetta e Dati mostrano la foto dell'etichetta e i metadati del vetrino.
- «Salva» tiene la vista che stai guardando (JPEG o PNG a piena risoluzione), un'area disegnata con un riquadro (TIFF senza perdita: se il riquadro è troppo grande per il telefono, il foglio e il suggerimento dicono a quanto ingrandimento esce), la figura con barra di scala per un articolo (PNG o PDF) o le misure delle regioni in Excel. Salvare il vetrino intero in SVS, OME-TIFF o DICOM WSI resta al computer, e il foglio lo dice.

### Citometria
- I file FCS si aprono dal banco, da «Condividi» o da «Scegli il file»: dot plot a densità, con gli assi scelti tra i parametri del file.
- I gate si disegnano e si spostano col dito; eventi e percentuale di ogni gate si leggono sotto il grafico e nella scheda Statistiche.
- Esporta Excel con le statistiche, il grafico in PNG o gli eventi in CSV, con lo stesso motore del computer.

### Sequenze
- Le corse Sanger AB1 e SCF: cromatogramma a colori che scorre con un dito e si allarga con due, le estremità di bassa qualità tagliate da sole (sotto Q20), con qualità media e basi buone.
- Esporta FASTA, FASTQ o il cromatogramma in PNG, oppure copia la sequenza negli appunti.

### Elettroforesi
- Le corse Agilent si aprono nel banco: TapeStation (XML con il CSV del segnale, da scegliere insieme), Bioanalyzer (XML) e Fragment Analyzer (CSV o ZIP di ProSize), riconosciute dal contenuto del file.
- Quattro schede: la traccia del campione con i marker (si cambia campione col dito), il gel virtuale con le corsie da toccare, i picchi e i campioni con DIN/RIN colorati e gli avvisi.
- Si esporta in Excel, rapporto PDF o PNG (traccia o gel), con l'impronta nei Lavori.

### Foto per il quaderno
- La fotocamera dentro Cedro, con il riquadro per il gel, la piastra o il vetrino; oppure una foto dalla galleria.
- La foto si raddrizza e si ritaglia col dito, con caso, data e ora scritti sull'immagine; la posizione GPS e gli altri dati nascosti si tolgono.
- Si salva nel caso (o in Documenti/Cedro) con l'impronta SHA-256 nei Lavori, e «Manda al PC» apre il menu Condividi di Android.

### Detta il referto
- La dettatura dal vivo col microfono del telefono: il tempo, l'onda e il foglio che si riempie nelle sezioni del referto mentre parli, con i comandi a voce («a capo», «sezione diagnosi», «punto»).
- Sul telefono le frasi le scrive whisper medium (solo sulla frase, non su 30 s); a Fine la ripassata con large-v3-turbo rilegge tutto e segna in giallo le parole cambiate, da controllare.
- Se il telefono scrive più piano di quanto parli, registra tutto lo stesso e mostra quante frasi sono in coda; sui telefoni lenti la ripassata a Fine viene saltata e lo dice.
- Il referto esce in Word, testo o audio FLAC, nel caso e con l'impronta SHA-256; finché non lo confermi il file ha «bozza» nel nome.
- Il permesso del microfono si chiede solo al primo tocco; mentre detti lo schermo resta acceso.

### Togli i nomi
- Dal banco: cosa fa già il telefono (foto, PDF, Word) e cosa resta al computer (vetrini, DICOM, FCS).

### Video dal web
- Le registrazioni GoToWebinar (register.gotowebinar.com/recording/… e i link delle email di follow-up) si scaricano anche dal telefono: con questi link compare il riquadro per nome, cognome ed email da dare all'organizzatore, e Cedro li ricorda.

### PDF
- Nell'editor, «Sposta immagine» prende le immagini già nel PDF: si spostano col dito, si ridimensionano tirando un angolo, si sostituiscono o si eliminano.
