## Scarica questo

| Il tuo computer | File da scaricare |
| --- | --- |
| **Windows** (quasi tutti i PC) | [**Cedro-Setup-{versione}.exe**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Setup-{versione}.exe) |
| **Windows portable** (x64, senza installazione) | [**Cedro-Portable-{versione}-x64.zip**](https://github.com/{repo}/releases/download/v{versione}/Cedro-Portable-{versione}-x64.zip) |
| **Linux** (Wayland con KDE Plasma o GNOME) | [**cedro-{versione}-linux-x64.tar.gz**](https://github.com/{repo}/releases/download/v{versione}/cedro-{versione}-linux-x64.tar.gz) |

Scarica il file e fai doppio clic: si installa sopra la versione che hai (su Linux: estrai il tar.gz e lancia `./install.sh`, senza permessi di amministratore). Se hai già Cedro non serve nemmeno questo: si aggiorna da solo («Controlla aggiornamenti» nel menu dell'icona).
I motori della trascrizione non vanno scaricati a mano: Cedro li prende da solo la prima volta che trascrivi.

## Novità della {versione}

**Cedro 4 Labs salva i vetrini anche in NDPI (Hamamatsu), che si aprono in NDP.view.**

- **Nuova voce «NDPI (Hamamatsu)»** in «Trasforma in» per i vetrini (MIRAX, NDPI, SVS, VSI…): il file esce con tutti i livelli, la macro, i micron per pixel e l'ingrandimento.
- **Si apre in NDP.view 2**, in OpenSlide e QuPath. Provato in NDP.view a 40× fino all'ultima riga su un vetrino grande come quello del laboratorio (154.112 × 334.848 pixel).
- **Niente limite dei 65.535 pixel**: anche i vetrini più grandi di così escono in un file solo.
- **Scrive a flusso**: la memoria resta bassa anche coi vetrini da decine di gigabyte, con la barra di avanzamento.

**Cedro 4 Labs dà tutto lo spazio all'immagine.**

- **L'immagine va da bordo a bordo.** La barra delle pagine resta a icone e si apre passandoci sopra col mouse («Tieni aperta» la fissa come prima).
- **Il pannello delle opzioni galleggia** in alto a destra: si sposta dalla barra «Opzioni», si allarga e si allunga dai bordi e dagli angoli, si riduce al solo pulsante, si aggancia come colonna, si nasconde (tasto **O**) e torna com'era. Posizione e misure restano.
- **Voci più compatte**: i formati su una riga, «Salva in» e «Se c'è già» affiancati.
- **Tab** mostra solo l'immagine, **Esc** torna ai pannelli.
- **I vetrini con lo zoom vero**: le tessere si leggono mentre ti sposti, panoramica in alto a sinistra col riquadro rosso, 5× 10× 20× 40×, rotella, trascinamento, doppio clic e barra di scala in µm/mm.
