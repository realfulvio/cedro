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
| `profilo_produttori.py` | rifà `produttori.json` da file veri (Aperio CMU-1-Small-Region.svs, Hamamatsu CMU-1.ndpi, Leica-4 DICOM dei dati di prova di OpenSlide) |

In CI: `.github/workflows/banco-formati.yml`, chiamato dal workflow delle release. Se è rosso la release non esce.

A mano (Linux, Python con `requisiti.txt`, `libtiff-tools`, `staden-io-lib-utils`, `qpdf`, Java e bftools):

    cargo build --release --bin cedro
    tools/banco-formati/banco_vetrini.sh target/release/cedro /tmp/banco /percorso/bftools [/cartella/vetrini-veri]

Regola: ogni difetto di un formato segnalato da un utente diventa un caso fisso di questo banco.
