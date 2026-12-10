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

# Vetrini veri (se ci sono): copia anonima identica all'originale e riscrittura SVS che si riapre.
if [ -n "$VERI" ] && [ -d "$VERI" ]; then
  for v in "$VERI"/*.svs "$VERI"/*.ndpi "$VERI"/*.mrxs; do
    [ -e "$v" ] || continue
    cp -r "$v" "$W/in/" ; n="$W/in/$(basename "$v")"
    [ "${v##*.}" = mrxs ] && cp -r "${v%.*}" "$W/in/"
    out=$(scrivi "$n" strip) && [ -n "$out" ] && $PY "$QUI/confronta_copia.py" "$n" "$out" --json "$W/rapporti/anonimo-$(basename "$v").json" || fallito "copia anonima di $(basename "$v")"
    # Con RISCRIVI=1 (banco notturno sul minipc) il vetrino vero si riscrive in tutti i formati e si confronta.
    if [ "${RISCRIVI:-0}" = 1 ]; then
      for voce in svs ometiff ndpi dicomwsi; do
        case $voce in svs) fmt=svs ;; ometiff) fmt=ometiff ;; ndpi) fmt=ndpi ;; dicomwsi) fmt=dicom ;; esac
        out=$(scrivi "$n" "$voce") && [ -n "$out" ] || { fallito "Cedro non ha riscritto $(basename "$v") in $voce"; continue; }
        $PY "$QUI/confronta_riscrittura.py" "$n" "$out" --formato "$fmt" "${BFARG[@]}" --json "$W/rapporti/riscritto-$(basename "$v")-$voce.json" || fallito "$(basename "$v") riscritto in $voce non torna"
        rm -rf "$out"
      done
    fi
    rm -rf "$n" "${n%.*}"
  done
fi

echo
[ $ESITO = 0 ] && echo "BANCO VETRINI: TUTTO SI RIAPRE UGUALE" || echo "BANCO VETRINI: CI SONO FORMATI CHE NON SI RIAPRONO UGUALI (vedi sopra e $W/rapporti)"
exit $ESITO
