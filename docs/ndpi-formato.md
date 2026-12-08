# Il formato NDPI (Hamamatsu NanoZoomer) ricostruito

Appunti per lo scrittore `src/ndpi_scrivi.rs`. Il lettore è `src/ndpi.rs`.

## Da dove viene

- **NDPI veri** dalla raccolta di prova di OpenSlide (openslide.cs.cmu.edu/download/openslide-testdata/Hamamatsu/), letti pagina per pagina con uno script che segue le regole NDPI qui sotto:
  - `CMU-1.ndpi`: NanoZoomer «NDP.scan» del 2009, 51.200 × 38.144;
  - `OS-2.ndpi`: NanoZoomer del 2012, 126.976 × 73.728;
  - `Hamamatsu-1.ndpi`: NanoZoomer S360 («NZAcquire 1.2.0.18», 2021), **188.160 × 101.376**, livello pieno oltre 4 GiB, file da 6,4 GB;
  - `Hamamatsu-2.ndpi`: NanoZoomer S20MD («NZAcquireMD 1.4.50», 2026), 30.720 × 39.168.
- **OpenSlide** (`openslide-decode-tifflike.c` e `openslide-vendor-hamamatsu.c`).
- **NDP.view 2.7.43** (`NDPView2.exe` x64, scaricato dalla pagina «Download NDP.view 2» di NDP.serve dell'Università di Tsukuba). Il lettore NDPI è compilato dentro l'eseguibile (classi `ndpNdpiReader`, `ndpTiffReader`, `ndpIndexedJpegImage`, `ndpWholeJpegIndex`, `ndpvTiledJpegBuilder`). Sono state disassemblate le funzioni che leggono i tag privati.

## Il contenitore: un TIFF classico con indirizzi a 64 bit

- Intestazione `II*\0`, poi **8 byte** (non 4) con l'indirizzo della prima pagina. Negli NDPI grandi la prima pagina sta oltre i 4 GB (nell'S360 a 4.806.040.202).
- Pagina (IFD): 2 byte col numero di voci, voci da 12 byte come nel TIFF classico, poi **8 byte** con l'indirizzo della pagina dopo, poi **4 byte per voce**: la parte alta (bit 32-63) del valore o dell'indirizzo di quella voce.
- Un LONG che sta nella voce con la parte alta diversa da zero è un valore a 64 bit. Esempio dell'S360: `StripByteCounts` = 4.801.070.097, con estensione 1.
- Le **stringhe (ASCII) stanno sempre fuori dalla voce**, anche quelle di 3 byte.
- OpenSlide riconosce l'NDPI se, leggendo così la prima pagina, trova il tag 65420.

## Le pagine

In ordine: i livelli della piramide dal più grande al più piccolo, poi la foto del vetrino (macro), poi a volte la «mappa» (bianco e nero, non compressa). Ogni pagina ha:

| tag | nome | valore negli scanner | note |
|---|---|---|---|
| 256/257 | larghezza/altezza | misure vere | |
| 258 | bit | 8,8,8 | |
| 259 | compressione | 7 (JPEG) | |
| 262 | fotometria | 6 (YCbCr) | |
| 273/279 | StripOffsets/ByteCounts | **una sola striscia**: il JPEG del livello | OpenSlide rifiuta più strisce |
| 277/278 | 3 / altezza | | |
| 282/283/296 | risoluzione in pixel/cm | es. 43.429/1 per 0,23 µm | µm/pixel = 10.000 / XRes |
| 530 | YCbCrSubsampling | 1,1 | 4:4:4 |
| 65420 | formato NDPI | 1 | quello che fa riconoscere il file |
| 65421 | SourceLens | 40, 20, 10… ; **-1** macro ; **-2** mappa | > 0 = livello della piramide |
| 65422/65423 | spostamento dal centro del vetrino (nm) | | |
| 65424 | piano di fuoco | 0 | OpenSlide tiene solo lo 0 |
| 65426 | McuStarts | un LONG per intervallo | rispetto all'inizio del JPEG |
| 65432 | McuStarts alti | bit 32-63 | solo se il livello passa i 4 GB |
| 65427 | riferimento del vetrino | stringa | |
| 65428 | «firma» | un LONG che cambia a ogni livello | 4 byte dei dati compressi: NDP.view la vuole, vedi sotto |
| 65449 | proprietà in chiaro | `chiave=valore` separate da `\r\n` | OpenSlide le mostra come `hamamatsu.*` |
| altri 65425-65497 | impostazioni dello scanner | | non letti da OpenSlide |

## Il livello: un JPEG solo, a intervalli

Ogni livello è **un unico flusso JPEG** baseline:

- `SOI`, `APP0` JFIF, `COM` («Hamamatsu NanoZoomer Digital Pathology»), 2 `DQT`, `SOF0`, `DHT` standard, **`DRI`**, `SOS` (660 byte di intestazione in tutti i file visti);
- 3 componenti con campionamento **1 × 1** (4:4:4): blocchi (MCU) da 8 × 8 pixel;
- un **marcatore di ripartenza (RST0…RST7, a giro) ogni `DRI` blocchi**. Un intervallo è quindi una **tessera larga `8 × DRI` pixel e alta 8**, che si decodifica da sola: dopo un RST i predittori DC ripartono da zero;
- `McuStarts` dà l'inizio (dopo il RST) di ogni intervallo, contando dall'inizio del JPEG: il primo vale la lunghezza dell'intestazione (660).

In tutti i file gli intervalli dividono la riga esattamente (larghezza = tessere × 8 × DRI), **tutti i livelli hanno lo stesso numero di tessere per riga** e ogni livello è esattamente la metà del precedente:

| file | livello pieno | DRI | tessera | tessere per riga |
|---|---|---|---|---|
| CMU-1 (2009) | 51.200 | 256 | 2048 × 8 | 25 |
| OS-2 (2012) | 126.976 | 512 | 4096 × 8 | 31 |
| S360 (2021) | 188.160 | 480 | 3840 × 8 | 49 |
| S20MD (2026) | 30.720 | 480 | 3840 × 8 | 8 |

(Il CMU-1, più vecchio, scende di 4 in 4 e l'ultimo livello è un JPEG senza intervalli.)

## Oltre 65.535 pixel: come fa Hamamatsu

Nel `SOF` di un JPEG larghezza e altezza sono numeri a 16 bit. Hamamatsu **scrive 0 al posto di un lato che supera 65.535**:

- OS-2, livello pieno 126.976 × 73.728: `SOF0 0 × 0`;
- S360, livello pieno 188.160 × 101.376: `SOF0 0 × 0`; secondo livello 94.080 × 50.688: SOF con larghezza 0 e altezza 50.688;
- i lati entro 65.535 restano scritti normalmente.

Le misure vere stanno solo nei tag TIFF 256/257. Nessun lettore decodifica il livello intero come un JPEG normale: si leggono le tessere a intervalli, con `McuStarts` (o cercando i RST). OpenSlide, per ogni tessera, prende l'intestazione, **corregge i lati 0 o oltre 65.500 nel SOF** («some NDPI JPEGs have this»), mette i dati dell'intervallo e cambia l'ultimo RST in EOI.

Quindi **non c'è un limite di 65.535 pixel**. I limiti veri del formato sono altri:

- `DRI` a 16 bit: una tessera è larga al massimo 8 × 65.535 = 524.280 pixel (non ci si arriva: gli scanner usano 2048-4096);
- larghezza e altezza nei tag LONG: 4.294.967.295 pixel;
- `McuStarts`: un LONG per tessera, conteggio a 32 bit, parti alte in 65432: nessun limite pratico sulla lunghezza del livello;
- OpenSlide conta le tessere in un `int32`: per un livello al massimo circa 2,1 miliardi di tessere (con tessere 4096 × 8, 34 milioni di righe).

Il vetrino del laboratorio, 153.856 × 334.848, sta dentro con ampio margine. Con la disposizione di Cedro: 7 livelli (da 154.112 × 334.848 a 2.408 × 5.232), `DRI` 448, tessere da 3.584 × 8, 43 tessere per riga e 41.856 righe di tessere, cioè 1.799.808 intervalli nel livello pieno (lo 0,08% del limite di OpenSlide).

## Cosa controlla NDP.view 2.7.43

Dal disassemblato del lettore in `NDPView2.exe` (funzioni a 0x140d8d5f0, 0x140d82780 e 0x140d82990) e da prove a mano sulla ThinkStation:

- legge i tag privati 65420-65458 e li passa così come sono alle proprietà dell'immagine: quasi tutti **facoltativi**;
- per ogni livello cerca **65426 (McuStarts)**. Se c'è, costruisce un indice (`ndpIndexedJpegImage`) con i bassi e gli alti (65432) e una **firma**: il valore di **65428**, o in mancanza di 65429;
- **la firma è obbligatoria**: senza 65428 (né 65429) il lettore lancia «required signature not found» e il file non si apre (nel browser di NDP.view resta l'icona vuota). Il flag che la rende facoltativa non è attivo nel programma normale. Con 65429 il file è considerato «protetto da chiavetta» e rifiutato («dongle protected scans are not currently supported»);
- la firma **non è crittografica**: sono 4 byte presi dai dati compressi del livello, per controllare che l'indice corrisponda al flusso. Se non torna: «invalid image signature». La regola (verificata su tutti i 19 livelli di CMU-1, OS-2 e S20MD):
  - `n` = numero di intervalli, `L(i)` = `McuStarts[i+1] − McuStarts[i]` (lunghezza dell'intervallo i, RST compreso), byte letti a `McuStarts[i] + d` dall'inizio del JPEG;
  - byte A: intervallo `n·72/100`, `d = min(L−3, 42)`;
  - byte B: intervallo `n·80/100`, `d = min(L−3, (L−2)·75/100)`;
  - byte C: intervallo `n·75/100`, `d = min(L−3, (L−2)·80/100)`;
  - byte D: intervallo `min(n−1, 42)`, `d = min(L−3, (L−2)·72/100)`, solo se `n ≥ 44` (altrimenti 0);
  - firma = `(A⊕0x1D)<<24 | (B⊕0x6E)<<16 | (C⊕0xDB)<<8 | (D⊕0x2A)`; con meno di 44 intervalli il byte basso non si confronta;
- se **65426 manca**, il livello si legge come JPEG intero, cercando i marcatori (`ndpWholeJpegIndex`, `ndpvTiledJpegBuilder`);
- i messaggi di errore del lettore TIFF dicono cosa è obbligatorio: «width and/or height not specified», «image must have 1 or 3 channels», «unsupported compression scheme», «A required TIFF tag was not present».

Prove a mano in NDP.view 2.7.43: CMU-1 vero si apre; lo stesso CMU-1 ricomposto senza 65428 no; con 65449 aggiunto, con `Model`/`Software` diversi o senza foto del vetrino sì. Gli NDPI di Cedro con la firma si aprono, anche un vetrino di 70.272 × 70.016 (SOF 0 × 0) guardato a 40× proprio a cavallo dei 65.536 pixel in larghezza e in altezza.

## Cosa scrive Cedro

- Lo stesso contenitore (indirizzi a 64 bit, stringhe fuori, parti alte dopo le voci).
- Livelli che scendono di 2 in 2, finché il lato lungo sta in 4096 pixel (o un livello in meno, con l'ultimo entro 8192, se così il bianco da aggiungere è minore). Tutti con lo stesso numero di tessere per riga, al massimo 64, e tessere larghe al massimo 4096 pixel, come negli scanner.
- Le misure si allungano col bianco a destra e in basso, quanto basta perché ogni livello sia la metà esatta del precedente e fatto di tessere intere: al massimo `8 × 2^(livelli-1)` pixel in altezza. In larghezza si sceglie la tessera che dà meno bianco. Per il vetrino del laboratorio sono 256 colonne e 0 righe.
- Ogni livello è un JPEG unico 4:4:4 con le tabelle di Huffman standard e l'intestazione nell'ordine degli scanner (APP0, COM, DQT, un solo DHT, SOF, DRI, SOS): lati oltre 65.535 a 0 nel SOF, un intervallo per tessera, RST a giro, `McuStarts`, (oltre 4 GB) `McuStarts` alti e la **firma 65428**, calcolata mentre si scrivono le tessere.
- `SourceLens` = ingrandimento dello scanner d'origine (o quello che dà la risoluzione), dimezzato a ogni livello; risoluzione in pixel/cm; la foto del vetrino come JPEG normale con `SourceLens` -1.

Ogni tessera si comprime da sola: un intervallo fra due RST è esattamente un JPEG di `8 × DRI` × 8 pixel con le stesse tabelle. Così le tessere di una fascia si comprimono in parallelo e il livello si scrive in streaming senza tenerlo in memoria.
