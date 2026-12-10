# Banco formati «riapri altrove»

Ogni file che Cedro 4 Labs scrive deve riaprirsi **uguale** in programmi che non sono Cedro.
Nato il 2026-12-10: un SVS salvato da Cedro, riaperto da un laboratorio, aveva il bianco fucsia
(Bio-Formats, quindi QuPath e Fiji, lo leggeva con i colori sbagliati; i nostri lettori no).

| Script | Cosa fa |
|---|---|
| `genera_vetrino.py` | vetrino di prova SVS senza compressione: quadrati a colori puri (anche sfasati rispetto alle tessere), sfumature, trama tipo H&E, etichetta e foto |
| `riapri_vetrino.py` | riapre un vetrino scritto da Cedro con OpenSlide, tifffile, libtiff (`tiff2rgba`), Pillow, Bio-Formats, wsidicom; confronta livello per livello e quadrato per quadrato; confronta la «forma» (fotometria, marcatori del JPEG) con i file veri dei produttori (`produttori.json`) |
| `confronta_copia.py` | copia anonima contro originale: pixel identici, etichetta tolta, MPP e ingrandimento tenuti |
| `banco_vetrini.sh` | tutto il giro dei vetrini: SVS, OME-TIFF, NDPI, DICOM WSI, copia anonima (e vetrini veri se ci sono) |
| `../../tests/banco_scritti.rs` + `riapri_dati.py` | citometria e sequenze: copia anonima FCS (fcsparser, FlowIO), CSV (fcsparser, flowutils per la compensazione), Excel (openpyxl), FASTA/FASTQ (Biopython), SCF (io_lib), PDF (qpdf) |
| `banco_dicom.py` | i 78 file d'esempio di pydicom (JPEG, JPEG-LS, JPEG 2000, RLE, YBR, palette, big endian): colori di Cedro contro pydicom, copia anonima con pixel identici e senza dati personali né tag privati, dcmtk la rilegge |
| `valida_asm.py` | ogni file Allotrope (ASM) che Cedro scrive dai 267 file d'esempio di allotropy, contro lo schema JSON ufficiale che dichiara nel manifest |
| `confronta_riscrittura.py` | vetrino VERO riscritto da Cedro in SVS/OME-TIFF/NDPI/DICOM contro l'originale (finestre sul tessuto, scarto e spostamento di colore per canale); con `RISCRIVI=1` in `banco_vetrini.sh` |
| `profilo_produttori.py` | rifà `produttori.json` da file veri (Aperio CMU-1-Small-Region.svs, Hamamatsu CMU-1.ndpi, Leica-4 DICOM dei dati di prova di OpenSlide) |

In CI: `.github/workflows/banco-formati.yml`, chiamato dal workflow delle release. Se è rosso la release non esce.

A mano (Linux, Python con `requisiti.txt`, `libtiff-tools`, `staden-io-lib-utils`, `qpdf`, Java e bftools):

    cargo build --release --bin cedro
    tools/banco-formati/banco_vetrini.sh target/release/cedro /tmp/banco /percorso/bftools [/cartella/vetrini-veri]

Regola: ogni difetto di un formato segnalato da un utente diventa un caso fisso di questo banco.
