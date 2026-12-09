APK per Android (arm64, Android 8 o successivo).

## Novità della 0.71.2

Cedro per Android si allinea alla 0.71.2 del computer.

### Foto per il quaderno
- Dopo lo scatto la foto compare subito. Prima restava la scritta «Sto leggendo la foto…» finché non si toccava lo schermo.
- Una foto rovinata dà l'errore «Questa foto non si apre» invece di lasciare la scritta per sempre.

### Cedro 4 Labs
- Un file che si legge a lungo (per esempio un FCS con milioni di eventi) si apre da solo appena è pronto: non resta più su «Sto leggendo il file…» fino al primo tocco.
- Vetrini più fluidi: le tessere si leggono con più lettori insieme, quindi dopo uno zoom o uno spostamento lo schermo si riempie prima.
- Copia anonima dei vetrini SVS e NDPI rovinati: un file con misure impossibili non scrive più gigabyte di zeri e non fa chiudere Cedro.
- Elettroforesi Agilent: un file con un asse di valori assurdi non blocca più la schermata.

### PDF e video dal web
- Nell'editor PDF, gli intervalli di pagine su PDF con migliaia di pagine non rallentano più.
- I video in streaming con playlist (HLS/DASH) che dichiarano numeri enormi danno un errore invece di sbagliare il download.
