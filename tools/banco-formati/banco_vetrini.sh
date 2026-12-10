#!/usr/bin/env bash
# Banco «riapri altrove» dei vetrini: Cedro scrive, altri programmi rileggono.
# Fallisce (exit 1) se un formato scritto da Cedro non si riapre uguale altrove.
#
# Uso: tools/banco-formati/banco_vetrini.sh CEDRO CARTELLA_LAVORO [BFTOOLS] [DATI_VERI]
#   CEDRO        il binario di Cedro (target/release/cedro)
#   BFTOOLS      cartella di bftools (Bio-Formats); vuota = Bio-Formats saltato
#   DATI_VERI    cartella con vetrini veri (*.svs, *.ndpi, cartelle DICOM): copie anonime e riscritture anche su quelli
set -u
CEDRO=$(readlink -f "$1"); W=$(readlink -f "$2"); BF=${3:-}; VERI=${4:-}
QUI=$(dirname "$(readlink -f "$0")")
PY="python3 -I"
mkdir -p "$W"; rm -rf "$W"/{in,out,home,rapporti}; mkdir -p "$W"/{in,out,home,rapporti}
export HOME="$W/home" XDG_CONFIG_HOME="$W/home/.config" XDG_DATA_HOME="$W/home/.local/share"
ESITO=0
fallito() { echo "!! $1"; ESITO=1; }

# Cedro scrive accanto al file di partenza: il file nuovo è quello comparso nella cartella.
scrivi() { # $1 file sorgente, $2 voce → stampa il percorso scritto
  local prima dopo
  prima=$(ls -1 "$(dirname "$1")")
  "$CEDRO" --senza-caso convert "$1" "$2" > "$W/rapporti/cedro-$2.log" 2>&1 || { cat "$W/rapporti/cedro-$2.log" >&2; return 1; }
  dopo=$(ls -1 "$(dirname "$1")")
  local nuovo; nuovo=$(comm -13 <(echo "$prima" | sort) <(echo "$dopo" | sort) | head -1)
  [ -n "$nuovo" ] && echo "$(dirname "$1")/$nuovo"
}

$PY "$QUI/genera_vetrino.py" "$W/in" >/dev/null || { echo "vetrino di prova non scritto"; exit 2; }
RIF="$W/in/riferimento.npy"
mv "$RIF" "$W/riferimento.npy"; RIF="$W/riferimento.npy"
SRC="$W/in/sorgente.svs"
BFARG=(); [ -n "$BF" ] && BFARG=(--bftools "$BF")

for voce in svs ometiff ndpi dicomwsi; do
  out=$(scrivi "$SRC" "$voce") || { fallito "Cedro non ha scritto $voce"; continue; }
  [ -n "$out" ] || { fallito "Cedro non ha scritto $voce (nessun file nuovo)"; continue; }
  case $voce in
    svs) fmt=svs ;; ometiff) fmt=ometiff ;; ndpi) fmt=ndpi ;; dicomwsi) fmt=dicom ;;
  esac
  vero=(); [ "$fmt" != ometiff ] && vero=(--vero "$QUI/produttori.json")
  $PY "$QUI/riapri_vetrino.py" "$out" "$RIF" --formato "$fmt" "${BFARG[@]}" "${vero[@]}" --json "$W/rapporti/$voce.json" || fallito "$voce non si riapre uguale"
done

# Copia anonima del vetrino di prova: i pixel non si devono muovere di un livello.
out=$(scrivi "$SRC" strip) && [ -n "$out" ] && $PY "$QUI/riapri_vetrino.py" "$out" "$RIF" --formato svs --lettori openslide,tifffile --json "$W/rapporti/anonimo.json" || fallito "copia anonima del vetrino di prova"

# Annotazioni QuPath e tessere per l'AI, su una copia del vetrino di prova col suo .geojson accanto:
# GeoJSON, misure, ritagli, regioni dentro l'OME-TIFF e tessere si riaprono con altri programmi.
QP="$W/in-qp"; rm -rf "$QP"; mkdir -p "$QP"; cp "$SRC" "$QP/vetrino.svs"
$PY "$QUI/banco_qupath.py" genera "$QP"
gj=$(scrivi "$QP/vetrino.svs" qpgeojson) || fallito "Cedro non ha scritto il GeoJSON"
xl=$(scrivi "$QP/vetrino.svs" qpmisure) || fallito "Cedro non ha scritto le misure delle annotazioni"
rt=$(scrivi "$QP/vetrino.svs" qpritagli) || fallito "Cedro non ha scritto i ritagli delle regioni"
om=$(scrivi "$QP/vetrino.svs" ometiff) || fallito "Cedro non ha scritto l'OME-TIFF con le regioni"
ts=$(scrivi "$QP/vetrino.svs" tiles) || fallito "Cedro non ha scritto le tessere"
[ -n "$rt" ] && [ -f "$rt" ] && rt=$(dirname "$rt")
[ -n "$ts" ] && [ -f "$ts" ] && ts=$(dirname "$ts")
BFQ=(); [ -n "$BF" ] && BFQ=(--bftools "$BF")
$PY "$QUI/banco_qupath.py" controlla "$RIF" --geojson "${gj:-}" --excel "${xl:-}" --ritagli "${rt:-}" --ome "${om:-}" --tessere "${ts:-}" "${BFQ[@]}" --json "$W/rapporti/qupath.json" || fallito "annotazioni QuPath o tessere non si riaprono uguali"

# Vetrini veri (se ci sono): copia anonima identica all'originale e, con RISCRIVI=1, riscrittura in tutti i formati.
# Le cartelle DICOM WSI si passano con uno dei loro .dcm. I formati che Cedro non legge (Leica .scn, Philips .tif)
# devono essere rifiutati con un messaggio, mai con un crash.
if [ -n "$VERI" ] && [ -d "$VERI" ]; then
  for v in "$VERI"/*.svs "$VERI"/*.ndpi "$VERI"/*.mrxs "$VERI"/*/; do
    [ -e "$v" ] || continue
    v=${v%/}
    if [ -d "$v" ]; then
      [ "${v##*.}" = "${v}" ] || continue                      # la cartella dei dati di un .mrxs
      ls "$v"/*.dcm >/dev/null 2>&1 || continue
      cp -r "$v" "$W/in/"; n=$(ls "$W/in/$(basename "$v")"/*.dcm | head -1); nome=$(basename "$v")
    else
      # Un collegamento, non una copia (sono decine di GB): Cedro scrive accanto al collegamento, in $W/in.
      ln -sf "$v" "$W/in/"; n="$W/in/$(basename "$v")"; nome=$(basename "$v")
      [ "${v##*.}" = mrxs ] && ln -sfn "${v%.*}" "$W/in/"
    fi
    out=$(scrivi "$n" strip) && [ -n "$out" ] && $PY "$QUI/confronta_copia.py" "$n" "$out" --json "$W/rapporti/anonimo-$nome.json" || fallito "copia anonima di $nome"
    [ -n "${out:-}" ] && rm -rf "$out"
    if [ "${RISCRIVI:-0}" = 1 ]; then
      for voce in svs ometiff ndpi dicomwsi; do
        case $voce in svs) fmt=svs ;; ometiff) fmt=ometiff ;; ndpi) fmt=ndpi ;; dicomwsi) fmt=dicom ;; esac
        out=$(scrivi "$n" "$voce") && [ -n "$out" ] || { fallito "Cedro non ha riscritto $nome in $voce"; continue; }
        $PY "$QUI/confronta_riscrittura.py" "$n" "$out" --formato "$fmt" "${BFARG[@]}" --json "$W/rapporti/riscritto-$nome-$voce.json" || fallito "$nome riscritto in $voce non torna"
        rm -rf "$out"
      done
    fi
    if [ -d "$v" ]; then rm -rf "$W/in/$nome"; else rm -rf "$n" "${n%.*}"; fi
  done
  for v in "$VERI"/*.scn "$VERI"/*.tif "$VERI"/*.tiff; do
    [ -e "$v" ] || continue
    ln -sf "$v" "$W/in/"
    timeout 600 "$CEDRO" --senza-caso convert "$W/in/$(basename "$v")" svs > "$W/rapporti/rifiuto-$(basename "$v").log" 2>&1
    rc=$?
    if grep -q "panicked\|RUST_BACKTRACE" "$W/rapporti/rifiuto-$(basename "$v").log" || [ $rc = 124 ] || [ $rc -ge 128 ]; then
      fallito "$(basename "$v"): Cedro si pianta invece di rifiutarlo (codice $rc)"
    fi
  done
fi

echo
[ $ESITO = 0 ] && echo "BANCO VETRINI: TUTTO SI RIAPRE UGUALE" || echo "BANCO VETRINI: CI SONO FORMATI CHE NON SI RIAPRONO UGUALI (vedi sopra e $W/rapporti)"
exit $ESITO
