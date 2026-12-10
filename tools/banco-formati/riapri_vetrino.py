#!/usr/bin/env python3
"""Banco «riapri altrove» dei vetrini scritti da Cedro.

Riapre il file con lettori che NON sono Cedro e confronta pixel e colori col
riferimento (riferimento.npy del vetrino di prova), livello per livello:

  openslide   libreria usata da QuPath, ASAP, Orbit… (libjpeg-turbo)
  tifffile    imagecodecs (decodifica secondo i tag del TIFF)
  libtiff     tiff2rgba: la via «ingenua» dei visori che usano TIFFReadRGBA
  pillow      Pillow (libtiff con JPEGCOLORMODE)
  bioformats  bfconvert (Bio-Formats, usato da QuPath, Fiji, OMERO)
  wsidicom    solo DICOM WSI

Poi confronta la «forma» del file con un file vero dello stesso produttore
(fotometria, marcatori JFIF/Adobe, componenti del JPEG): ogni differenza che
cambia i colori fa fallire il banco anche se i nostri lettori decodificano bene,
perché un visore commerciale (ImageScope, NDP.view…) può seguire la forma del
produttore e non lo standard.

Uso: python3 -I riapri_vetrino.py FILE RIFERIMENTO.npy --formato svs|ometiff|ndpi|dicom
       [--vero FILE_VERO_DEL_PRODUTTORE] [--bftools CARTELLA] [--json RAPPORTO]
Esce con 1 se qualcosa non torna.
"""
import argparse, json, os, shutil, struct, subprocess, sys, tempfile
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from genera_vetrino import quadrati, riduci  # noqa: E402

# Tolleranze. JPEG qualità ≥ 90 in 4:4:4 su un quadrato pieno sbaglia di 1-2 livelli;
# il fucsia/verde sbaglia di 60-200. Le soglie stanno larghe sul primo e strette sul secondo.
SOGLIA_QUADRATO = 8        # scarto medio per canale dentro un quadrato a colore pieno
SOGLIA_MEDIA = 5           # scarto medio su tutto il livello pieno
SOGLIA_QUADRATO_RIDOTTO = 12


def file_dicom(p):
    """OpenSlide e Bio-Formats vogliono un file della serie, non la cartella."""
    if not os.path.isdir(p):
        return p
    f = sorted(os.path.join(p, x) for x in os.listdir(p) if x.lower().endswith(".dcm"))
    if not f:
        raise RuntimeError("cartella DICOM senza file .dcm")
    return f[0]


def leggi_openslide(p, fmt):
    import openslide
    s = openslide.OpenSlide(file_dicom(p) if fmt == "dicom" else p)
    out = []
    for k, (w, h) in enumerate(s.level_dimensions):
        if w * h > 64e6:
            continue
        a = np.asarray(s.read_region((0, 0), k, (w, h)))
        out.append(a[..., :3].copy())
    meta = {"vendor": s.properties.get("openslide.vendor"), "mpp": s.properties.get("openslide.mpp-x"),
            "associate": sorted(s.associated_images)}
    return out, meta


def leggi_tifffile(p, fmt):
    import tifffile
    with tifffile.TiffFile(p) as t:
        ser = t.series[0]
        lv = ser.levels if hasattr(ser, "levels") else [ser]
        out = []
        for l in lv:
            a = l.asarray(maxworkers=4)
            a = np.squeeze(a)
            if a.ndim == 3 and a.shape[0] == 3 and a.shape[-1] != 3:
                a = np.moveaxis(a, 0, -1)
            out.append(a[..., :3])
        return out, {"series": [s.name for s in t.series]}


def leggi_libtiff(p, fmt):
    if not shutil.which("tiff2rgba"):
        raise RuntimeError("tiff2rgba mancante (libtiff-tools)")
    import tifffile
    with tempfile.TemporaryDirectory() as d:
        o = os.path.join(d, "o.tif")
        r = subprocess.run(["tiff2rgba", "-c", "none", p, o], capture_output=True, text=True, timeout=600)
        if r.returncode != 0 or not os.path.exists(o):
            raise RuntimeError("tiff2rgba: " + (r.stderr or r.stdout).strip()[:300])
        a = tifffile.imread(o, key=0)
        return [a[..., :3]], {}


def leggi_pillow(p, fmt):
    from PIL import Image
    Image.MAX_IMAGE_PIXELS = None
    with Image.open(p) as im:
        return [np.asarray(im.convert("RGB"))], {"mode": im.mode}


def leggi_bioformats(p, fmt, bftools, W, H):
    """Bio-Formats con le risoluzioni «appiattite»: ogni livello è una serie a sé (0 = pieno)."""
    import tifffile
    bfc = os.path.join(bftools, "bfconvert")
    if fmt == "dicom":
        p = file_dicom(p)
    env = dict(os.environ, BF_MAX_MEM="4g")
    out = []
    ultimo = None
    with tempfile.TemporaryDirectory() as d:
        for k in range(8):
            o = os.path.join(d, f"r{k}.tif")
            r = subprocess.run([bfc, "-no-upgrade", "-series", str(k), "-compression", "Uncompressed", p, o],
                               capture_output=True, text=True, timeout=900, env=env)
            if r.returncode != 0 or not os.path.exists(o):
                if k == 0:
                    righe = [x for x in (r.stderr + r.stdout).splitlines() if "Picked up" not in x and "JAVA" not in x]
                    raise RuntimeError("bfconvert: " + " | ".join(righe[-6:])[:400])
                break
            a = np.squeeze(tifffile.imread(o))
            if a.ndim == 3 and a.shape[0] == 3 and a.shape[-1] != 3:
                a = np.moveaxis(a, 0, -1)
            h, w = a.shape[:2]
            # Le immagini associate (etichetta, foto, miniatura) hanno altre proporzioni: lì finiscono i livelli.
            f = max(1, round(W / w))
            if abs(w / h - W / H) > 0.02 or (ultimo and w >= ultimo) or abs(W / f - w) > 2:
                break
            ultimo = w
            out.append(a[..., :3])
    return out, {}


def leggi_ingenuo(p, fmt):
    """DICOM: i frame JPEG decodificati SOLO dai loro marcatori (Pillow/libjpeg), senza guardare la
    fotometria del DICOM: è quello che fanno i visori web che passano il frame al browser (Slim, OHIF)."""
    import io, pydicom
    from PIL import Image
    from pydicom.encaps import generate_frames
    cart = p if os.path.isdir(p) else os.path.dirname(p)
    livelli = []
    for x in sorted(os.listdir(cart)):
        try:
            d = pydicom.dcmread(os.path.join(cart, x))
        except Exception:
            continue
        if "VOLUME" not in list(d.get("ImageType", [])) or not d.file_meta.TransferSyntaxUID.is_compressed:
            continue
        W, H = int(d.TotalPixelMatrixColumns), int(d.TotalPixelMatrixRows)
        if W * H > 64e6:
            continue
        tw, th = int(d.Columns), int(d.Rows)
        nx = -(-W // tw)
        img = np.zeros((-(-H // th) * th, nx * tw, 3), np.uint8)
        for i, fr in enumerate(generate_frames(d.PixelData, number_of_frames=int(d.NumberOfFrames))):
            a = np.asarray(Image.open(io.BytesIO(fr)).convert("RGB"))
            y, x0 = (i // nx) * th, (i % nx) * tw
            img[y:y + a.shape[0], x0:x0 + a.shape[1]] = a
        livelli.append((W, img[:H, :W]))
    livelli.sort(key=lambda t: -t[0])
    return [l for _, l in livelli], {}


def leggi_wsidicom(p, fmt):
    from wsidicom import WsiDicom
    cart = p if os.path.isdir(p) else os.path.dirname(p)
    out = []
    with WsiDicom.open(cart) as w:
        for k, l in enumerate(w.levels):
            sz = l.size
            if sz.width * sz.height > 64e6:
                continue
            out.append(np.asarray(w.read_region((0, 0), l.level, (sz.width, sz.height)).convert("RGB")))
        return out, {"livelli": len(w.levels)}


def confronta(livelli, rif):
    """Ogni livello letto contro il riferimento ridotto dello stesso fattore."""
    H, W = rif.shape[:2]
    righe = []
    ok = True
    for a in livelli:
        h, w = a.shape[:2]
        f = round(W / w) if w else 0
        if f < 1 or abs(W / f - w) > 2 or abs(H / f - h) > 2:
            righe.append({"livello": f"{w}x{h}", "errore": "misure che non sono una riduzione del pieno"})
            ok = False
            continue
        r = rif if f == 1 else riduci(rif, f)
        hh, ww = min(h, r.shape[0]), min(w, r.shape[1])
        d = np.abs(a[:hh, :ww].astype(np.int16) - r[:hh, :ww].astype(np.int16))
        riga = {"livello": f"{w}x{h}", "riduzione": f, "scarto_medio": round(float(d.mean()), 2),
                "quadrati_sbagliati": []}
        soglia = SOGLIA_QUADRATO if f == 1 else SOGLIA_QUADRATO_RIDOTTO
        bordo = 16 if f == 1 else 4
        for (nome, x, y, l, rgb) in quadrati(W, H):
            x0, y0, x1, y1 = (x // f) + bordo, (y // f) + bordo, (x + l) // f - bordo, (y + l) // f - bordo
            if x1 <= x0 or y1 <= y0:
                continue
            m = a[y0:y1, x0:x1].reshape(-1, 3).mean(0)
            sc = np.abs(m - np.array(rgb))
            if sc.max() > soglia:
                riga["quadrati_sbagliati"].append({"quadrato": nome, "atteso": list(rgb), "letto": [round(float(v)) for v in m]})
        if riga["quadrati_sbagliati"] or (f == 1 and riga["scarto_medio"] > SOGLIA_MEDIA):
            ok = False
        righe.append(riga)
    if not any(r.get("riduzione") == 1 for r in righe):
        ok = False
        righe.append({"errore": "livello pieno non letto"})
    return ok, righe


# ---------- forma del file contro il produttore ----------

def marcatori_jpeg(b):
    """Marcatori che decidono i colori: JFIF, Adobe (transform), id dei componenti, campionamento."""
    out = {"jfif": False, "adobe": None, "componenti": None, "campionamento": None}
    i = 2
    while i + 4 <= len(b) and b[i] == 0xFF:
        m = b[i + 1]
        if m in (0xD8, 0x01) or 0xD0 <= m <= 0xD7:
            i += 2
            continue
        n = struct.unpack(">H", b[i + 2:i + 4])[0]
        seg = b[i + 4:i + 2 + n]
        if m == 0xE0 and seg[:5] == b"JFIF\0":
            out["jfif"] = True
        elif m == 0xEE and seg[:5] == b"Adobe":
            out["adobe"] = seg[11] if len(seg) > 11 else -1
        elif m in (0xC0, 0xC1, 0xC2):
            nc = seg[5]
            out["componenti"] = [seg[6 + 3 * c] for c in range(nc)]
            out["campionamento"] = [seg[7 + 3 * c] for c in range(nc)]
        elif m == 0xDA:
            break
        i += 2 + n
    return out


def forma_tiff(p):
    import tifffile
    with tifffile.TiffFile(p) as t:
        pg = t.pages[0]
        tags = {k: pg.tags[k].value for k in ("Compression", "PhotometricInterpretation") if k in pg.tags}
        tags = {k: int(v) for k, v in tags.items()}
        tags["YCbCrSubSampling"] = list(pg.tags["YCbCrSubSampling"].value) if "YCbCrSubSampling" in pg.tags else None
        tags["JPEGTables"] = "JPEGTables" in pg.tags
        # Il primo pezzo di dati non vuoto, con le tabelle comuni davanti se ci sono.
        offs, cnts = pg.dataoffsets, pg.databytecounts
        if pg.is_ndpi:
            # tifffile divide l'unico JPEG dell'NDPI in tessere virtuali: serve l'inizio vero della striscia.
            offs, cnts = [pg.tags["StripOffsets"].value], [pg.tags["StripByteCounts"].value]
            offs = [o[0] if isinstance(o, (tuple, list)) else o for o in offs]
            cnts = [c[0] if isinstance(c, (tuple, list)) else c for c in cnts]
        off = next((o for o, c in zip(offs, cnts) if c), None)
        cnt = next((c for c in cnts if c), 0)
        t.filehandle.seek(off)
        dati = t.filehandle.read(min(cnt, 1 << 20))
        j = marcatori_jpeg(dati) if dati[:2] == b"\xff\xd8" else {}
        if tags["JPEGTables"]:
            jt = marcatori_jpeg(pg.tags["JPEGTables"].value)
            for k, v in jt.items():
                if v and not j.get(k):
                    j[k] = v
        tags.update(j)
        return tags


def forma_dicom(p):
    import pydicom
    from pydicom.encaps import generate_frames
    cart = p if os.path.isdir(p) else os.path.dirname(p)
    # Il livello pieno: la serie VOLUME più larga.
    ds, larg = None, -1
    for x in sorted(os.listdir(cart)):
        if x.upper() == "DICOMDIR" or os.path.isdir(os.path.join(cart, x)):
            continue
        try:
            d = pydicom.dcmread(os.path.join(cart, x))
        except Exception:
            continue
        if "VOLUME" in list(d.get("ImageType", [])) and int(d.get("TotalPixelMatrixColumns", 0)) > larg:
            ds, larg = d, int(d.TotalPixelMatrixColumns)
    if ds is None:
        raise RuntimeError("nessuna serie VOLUME")
    out = {"PhotometricInterpretation": str(ds.PhotometricInterpretation), "TransferSyntax": str(ds.file_meta.TransferSyntaxUID)}
    if ds.file_meta.TransferSyntaxUID.is_compressed:
        primo = next(generate_frames(ds.PixelData, number_of_frames=int(ds.get("NumberOfFrames", 1))))
        out.update(marcatori_jpeg(primo))
    return out


def colore_jpeg(f):
    """Come un decodificatore JPEG che segue i marcatori (libjpeg) interpreta i tre canali."""
    if f.get("componenti") is None:
        return None
    if f.get("adobe") is not None:
        return {0: "RGB", 1: "YCbCr"}.get(f["adobe"], f"Adobe {f['adobe']}")
    if f.get("jfif"):
        return "YCbCr"
    if f.get("componenti") == [82, 71, 66]:
        return "RGB"
    if f.get("componenti") == [1, 2, 3]:
        return "YCbCr"
    # Senza marcatori e con altri id libjpeg tira a indovinare (YCbCr): vale solo se il contenitore lo dice.
    return f"ambiguo, componenti {f.get('componenti')}"


def confronta_forma(nostro, vero):
    """Solo ciò che cambia i colori: la fotometria del contenitore e come il JPEG dichiara i canali."""
    diff = {}
    # In DICOM «_422» dice solo il campionamento della crominanza (lo dice anche il JPEG): i colori sono gli stessi.
    norm = lambda v: v[:-4] if isinstance(v, str) and v.endswith("_422") else v
    if norm(nostro.get("PhotometricInterpretation")) != norm(vero.get("PhotometricInterpretation")):
        diff["PhotometricInterpretation"] = {"cedro": nostro.get("PhotometricInterpretation"), "produttore": vero.get("PhotometricInterpretation")}
    a, b = colore_jpeg(nostro), colore_jpeg(vero)
    if a != b:
        diff["canali del JPEG"] = {"cedro": a, "produttore": b}
    if nostro.get("PhotometricInterpretation") == 6 and vero.get("PhotometricInterpretation") == 6:
        sa, sb = nostro.get("YCbCrSubSampling") or [2, 2], nostro.get("campionamento")
        # Il tag del TIFF deve dire lo stesso campionamento del JPEG (chi legge col tag sbaglia i colori).
        if sb and sa != [sb[0] >> 4, sb[0] & 15]:
            diff["YCbCrSubSampling"] = {"cedro": sa, "jpeg": sb}
    return diff


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("file")
    ap.add_argument("riferimento")
    ap.add_argument("--formato", required=True, choices=["svs", "ometiff", "ndpi", "dicom"])
    ap.add_argument("--vero")
    ap.add_argument("--bftools", default=os.environ.get("BFTOOLS", ""))
    ap.add_argument("--json")
    ap.add_argument("--lettori", default="")
    a = ap.parse_args()
    rif = np.load(a.riferimento)
    lettori = {
        "svs": ["openslide", "tifffile", "libtiff", "pillow", "bioformats"],
        "ometiff": ["tifffile", "libtiff", "pillow", "bioformats"],
        "ndpi": ["openslide", "tifffile", "bioformats"],
        "dicom": ["openslide", "wsidicom", "ingenuo", "bioformats"],
    }[a.formato]
    if a.lettori:
        lettori = [x for x in a.lettori.split(",") if x]
    rapporto = {"file": a.file, "formato": a.formato, "lettori": {}, "forma": None}
    tutto_ok = True
    for n in lettori:
        try:
            if n == "bioformats":
                if not a.bftools:
                    rapporto["lettori"][n] = {"saltato": "manca --bftools"}
                    continue
                liv, meta = leggi_bioformats(a.file, a.formato, a.bftools, rif.shape[1], rif.shape[0])
            else:
                liv, meta = globals()["leggi_" + n](a.file, a.formato)
            ok, righe = confronta(liv, rif)
            rapporto["lettori"][n] = {"ok": ok, "livelli": righe, "meta": meta}
        except Exception as e:  # un lettore che non apre il file è un errore del file, non del banco
            ok = False
            rapporto["lettori"][n] = {"ok": False, "errore": f"{type(e).__name__}: {e}"[:500]}
        tutto_ok &= ok
    if a.vero:
        nostro = forma_dicom(a.file) if a.formato == "dicom" else forma_tiff(a.file)
        if a.vero.endswith(".json"):
            # Il profilo del produttore salvato una volta da un file vero (produttori.json, chiave = formato).
            voce = json.load(open(a.vero))[a.formato]
            vero = voce["forma"]
            # Più forme valide dello stesso produttore (DICOM: VOLUME in YCbCr, OVERVIEW in RGB).
            for alt in voce.get("altre_forme", []):
                if not confronta_forma(forma_dicom(a.file) if a.formato == "dicom" else forma_tiff(a.file), alt):
                    vero = alt
        else:
            vero = forma_dicom(a.vero) if a.formato == "dicom" else forma_tiff(a.vero)
        diff = confronta_forma(nostro, vero)
        rapporto["forma"] = {"cedro": nostro, "produttore": vero, "differenze": diff, "ok": not diff}
        tutto_ok &= not diff
    rapporto["ok"] = tutto_ok
    if a.json:
        with open(a.json, "w") as f:
            json.dump(rapporto, f, indent=1, default=str)
    # Riassunto leggibile.
    print(f"== {os.path.basename(a.file)} ({a.formato}): {'OK' if tutto_ok else 'NON TORNA'}")
    for n, r in rapporto["lettori"].items():
        if "saltato" in r:
            print(f"  {n:10} saltato: {r['saltato']}")
        elif "errore" in r:
            print(f"  {n:10} ERRORE: {r['errore']}")
        else:
            for l in r["livelli"]:
                if "errore" in l:
                    print(f"  {n:10} {l.get('livello','')} ERRORE {l['errore']}")
                    continue
                q = l["quadrati_sbagliati"]
                s = "ok" if not q else "SBAGLIATI " + ", ".join(f"{x['quadrato']} {x['atteso']}→{x['letto']}" for x in q[:4])
                print(f"  {n:10} {l['livello']:>10} scarto {l['scarto_medio']:5} {s}")
    if rapporto["forma"]:
        f = rapporto["forma"]
        print("  forma      " + ("come il produttore" if f["ok"] else "DIVERSA dal produttore: " + json.dumps(f["differenze"], default=str)))
    sys.exit(0 if tutto_ok else 1)


if __name__ == "__main__":
    main()
