#!/usr/bin/env python3
"""Banco DICOM: i file d'esempio di pydicom (tutte le codifiche: JPEG, JPEG-LS, JPEG 2000, RLE,
YBR, palette, big endian…) passano da Cedro e si confrontano con pydicom.

1. Colori: Cedro converte in PNG le immagini a colori a 8 bit; i pixel devono essere quelli di pydicom
   (convertiti in RGB secondo la fotometria). Svela YBR letto come RGB, palette sbagliate, APP14…
2. Anonimizza: la copia anonima deve avere gli STESSI pixel e nessun dato personale (profilo di base
   PS3.15: nome, ID, nascita, medici, istituto, accettazione, tag privati…).

Uso: python3 -I banco_dicom.py CEDRO CARTELLA_LAVORO [--json RAPPORTO]
"""
import argparse, json, os, shutil, subprocess, sys, warnings
import numpy as np

warnings.filterwarnings("ignore")
PERSONALI = [(0x0010, 0x0010), (0x0010, 0x0020), (0x0010, 0x0030), (0x0010, 0x1000), (0x0010, 0x1001), (0x0010, 0x2154),
             (0x0010, 0x1040), (0x0008, 0x0090), (0x0008, 0x0080), (0x0008, 0x0081), (0x0008, 0x1070), (0x0008, 0x1050),
             (0x0008, 0x0050), (0x0032, 0x1032), (0x0010, 0x21B0), (0x0008, 0x1048), (0x0018, 0x1000)]


def esegui(cedro, f, voce, cart):
    prima = set(os.listdir(cart))
    r = subprocess.run([cedro, "--senza-caso", "convert", f, voce], capture_output=True, text=True, timeout=300)
    nuovi = sorted(set(os.listdir(cart)) - prima)
    return r, [os.path.join(cart, n) for n in nuovi]


def rgb_pydicom(ds):
    from pydicom.pixels import convert_color_space, apply_color_lut
    a = ds.pixel_array
    pi = str(ds.PhotometricInterpretation)
    if pi == "PALETTE COLOR":
        if not ds.file_meta.TransferSyntaxUID.is_little_endian:
            # pydicom 3.0.2 legge le tavolozze OW dei file big endian come little endian (bianco a 255
            # invece che a 65280): si girano i byte prima, così il confronto è con i colori veri.
            for t in (0x00281201, 0x00281202, 0x00281203):
                if t in ds and isinstance(ds[t].value, bytes):
                    b = ds[t].value
                    ds[t].value = b"".join(b[i + 1:i + 2] + b[i:i + 1] for i in range(0, len(b) - 1, 2))
        a = apply_color_lut(a, ds)
        if a.dtype != np.uint8:
            a = (a / 257).round().astype(np.uint8)
        return a
    # pydicom 3 dà già RGB per YBR (pixel_array converte da sé): niente seconda conversione.
    return a


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("cedro")
    ap.add_argument("lavoro")
    ap.add_argument("--json")
    a = ap.parse_args()
    import pydicom
    from pydicom.data import get_testdata_files
    from PIL import Image
    cedro = os.path.abspath(a.cedro)
    os.makedirs(a.lavoro, exist_ok=True)
    errori, ok, saltati = [], 0, []
    for src in sorted(get_testdata_files("*.dcm")):
        nome = os.path.basename(src)
        try:
            ds = pydicom.dcmread(src)
            px = ds.pixel_array if "PixelData" in ds else None
        except Exception:
            saltati.append(nome)  # pydicom stesso non lo decodifica: niente confronto
            continue
        if px is None:
            continue
        cart = os.path.join(a.lavoro, nome.replace(".dcm", ""))
        shutil.rmtree(cart, ignore_errors=True)
        os.makedirs(cart)
        f = os.path.join(cart, nome)
        shutil.copy(src, f)
        # 1. Colori.
        if int(ds.get("SamplesPerPixel", 1)) == 3 or str(ds.PhotometricInterpretation) == "PALETTE COLOR":
            if int(ds.BitsAllocated) == 8 or str(ds.PhotometricInterpretation) == "PALETTE COLOR":
                r, nuovi = esegui(cedro, f, "png", cart)
                png = [n for n in nuovi if n.endswith(".png")]
                if r.returncode != 0 or not png:
                    errori.append(f"{nome}: Cedro non lo converte in PNG ({(r.stderr or r.stdout).strip()[:150]})")
                else:
                    atteso = rgb_pydicom(ds)
                    if atteso.ndim == 4:
                        atteso = atteso[0]
                    letto = np.asarray(Image.open(png[0]).convert("RGB"))
                    if letto.shape != atteso.shape:
                        errori.append(f"{nome}: PNG {letto.shape} invece di {atteso.shape}")
                    else:
                        d = np.abs(letto.astype(int) - atteso.astype(int))
                        # I JPEG con perdita decodificati da librerie diverse differiscono di qualche livello.
                        soglia = 6 if ds.file_meta.TransferSyntaxUID.is_compressed else 1
                        if d.mean() > soglia:
                            m1, m2 = letto.reshape(-1, 3).mean(0).round(), atteso.reshape(-1, 3).mean(0).round()
                            errori.append(f"{nome} ({ds.PhotometricInterpretation}, {ds.file_meta.TransferSyntaxUID.name}): colori diversi da pydicom, scarto {d.mean():.1f}, media RGB {list(m1)} invece di {list(m2)}")
                        else:
                            ok += 1
                    for n in png:
                        os.remove(n)
        # 2. Anonimizza.
        r, nuovi = esegui(cedro, f, "strip", cart)
        dcm = [n for n in nuovi if n.endswith(".dcm") or os.path.isdir(n)]
        if r.returncode != 0 or not dcm:
            errori.append(f"{nome}: Cedro non lo anonimizza ({(r.stderr or r.stdout).strip()[:150]})")
            continue
        out = dcm[0]
        if os.path.isdir(out):
            out = next((os.path.join(out, x) for x in os.listdir(out)), out)
        try:
            an = pydicom.dcmread(out)
            pa = an.pixel_array
            if pa.shape != px.shape or not np.array_equal(pa, px):
                errori.append(f"{nome}: la copia anonima ha pixel diversi ({pa.shape} contro {px.shape})")
            else:
                ok += 1
            rimasti = []
            for t in PERSONALI:
                v0 = ds.get(t)
                v1 = an.get(t)
                if v0 is not None and str(v0.value).strip() and v1 is not None and str(v1.value).strip() and str(v1.value) == str(v0.value):
                    rimasti.append(v1.keyword or str(t))
            privati = [str(e.tag) for e in an.iterall() if e.tag.is_private]
            if rimasti:
                errori.append(f"{nome}: dati personali rimasti nella copia anonima: {', '.join(rimasti)}")
            elif privati:
                errori.append(f"{nome}: tag privati rimasti nella copia anonima: {len(privati)}")
            else:
                ok += 1
            if shutil.which("dcmdump"):
                d = subprocess.run(["dcmdump", "-q", out], capture_output=True, text=True)
                if d.returncode != 0:
                    errori.append(f"{nome}: dcmtk non legge la copia anonima: {d.stderr.strip()[:150]}")
        except Exception as e:
            errori.append(f"{nome}: la copia anonima non si riapre in pydicom: {type(e).__name__}: {e}"[:250])
    if a.json:
        json.dump({"ok": ok, "errori": errori, "saltati": saltati}, open(a.json, "w"), indent=1)
    print(f"== banco DICOM: {ok} controlli passati, {len(errori)} che non tornano ({len(saltati)} file che nemmeno pydicom decodifica)")
    for e in errori:
        print("  " + e)
    sys.exit(1 if errori or not ok else 0)


if __name__ == "__main__":
    main()
