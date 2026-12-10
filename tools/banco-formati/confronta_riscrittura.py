#!/usr/bin/env python3
"""Un vetrino VERO riscritto da Cedro (SVS, OME-TIFF, NDPI, DICOM WSI) contro l'originale.

L'originale si legge con OpenSlide; il riscritto con OpenSlide, tifffile e Bio-Formats, a finestre
sparse sul livello pieno (i vetrini veri sono troppo grandi per leggerli interi) e per intero sul
livello più piccolo. Oltre allo scarto medio guarda lo spostamento di colore per canale (media con
segno): la ricompressione JPEG lo tiene vicino a zero, un errore di colore no.

Uso: python3 -I confronta_riscrittura.py ORIGINALE RISCRITTO --formato svs|ometiff|ndpi|dicom
       [--bftools CARTELLA] [--finestre 12] [--json RAPPORTO]
"""
import argparse, json, os, subprocess, sys, tempfile
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from riapri_vetrino import file_dicom  # noqa: E402

LATO = 1024
SOGLIA_SCARTO = 6.0   # scarto medio per finestra (JPEG ≥ 90 su tessuto vero: 1-3)
SOGLIA_SPOSTAMENTO = 3.0  # media con segno per canale: il colore non deve «scivolare»


def finestre_su_tessuto(o, n, rng):
    """Finestre del livello pieno dove c'è tessuto (non vetro bianco), scelte guardando il livello più piccolo."""
    k = o.level_count - 1
    w, h = o.level_dimensions[k]
    m = np.asarray(o.read_region((0, 0), k, (w, h)).convert("RGB")).astype(int)
    tessuto = np.argwhere(m.mean(-1) < 215)
    f = o.level_downsamples[k]
    W, H = o.dimensions
    out = []
    for _ in range(n):
        if len(tessuto):
            y, x = tessuto[rng.integers(len(tessuto))]
            x, y = int(x * f), int(y * f)
        else:
            x, y = int(rng.integers(0, max(1, W - LATO))), int(rng.integers(0, max(1, H - LATO)))
        out.append((min(max(0, x - LATO // 2), max(0, W - LATO)), min(max(0, y - LATO // 2), max(0, H - LATO))))
    return out


def lettore_openslide(p, fmt):
    import openslide
    s = openslide.OpenSlide(file_dicom(p) if fmt == "dicom" else p)
    return lambda x, y: np.asarray(s.read_region((x, y), 0, (LATO, LATO)).convert("RGB")), s.dimensions


def lettore_tifffile(p, fmt):
    import tifffile, zarr
    t = tifffile.TiffFile(p)
    z = zarr.open(t.series[0].levels[0].aszarr(), mode="r")
    if not hasattr(z, "shape"):  # tifffile recente: un gruppo con i livelli, il pieno è «0»
        z = z["0"]
    shp = z.shape

    def leggi(x, y):
        a = np.asarray(z[y:y + LATO, x:x + LATO]) if shp[-1] in (3, 4) else np.moveaxis(np.asarray(z[:, y:y + LATO, x:x + LATO]), 0, -1)
        return a[..., :3]
    return leggi, (shp[1], shp[0]) if shp[-1] in (3, 4) else (shp[2], shp[1])


def lettore_bioformats(p, fmt, bftools):
    import tifffile
    if fmt == "dicom":
        p = file_dicom(p)
    bfc = os.path.join(bftools, "bfconvert")
    env = dict(os.environ, BF_MAX_MEM="4g")

    def leggi(x, y):
        with tempfile.TemporaryDirectory() as d:
            o = os.path.join(d, "f.tif")
            r = subprocess.run([bfc, "-no-upgrade", "-series", "0", "-crop", f"{x},{y},{LATO},{LATO}", "-compression", "Uncompressed", p, o],
                               capture_output=True, text=True, timeout=900, env=env)
            if r.returncode != 0:
                raise RuntimeError("bfconvert: " + (r.stderr + r.stdout)[-300:])
            a = np.squeeze(tifffile.imread(o))
            if a.ndim == 3 and a.shape[0] == 3 and a.shape[-1] != 3:
                a = np.moveaxis(a, 0, -1)
            return a[..., :3]
    return leggi, None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("originale")
    ap.add_argument("riscritto")
    ap.add_argument("--formato", required=True, choices=["svs", "ometiff", "ndpi", "dicom"])
    ap.add_argument("--bftools", default=os.environ.get("BFTOOLS", ""))
    ap.add_argument("--finestre", type=int, default=12)
    ap.add_argument("--json")
    a = ap.parse_args()
    import openslide
    o = openslide.OpenSlide(a.originale)
    rng = np.random.default_rng(3)
    fin = finestre_su_tessuto(o, a.finestre, rng)
    lettori = {"svs": ["openslide", "tifffile", "bioformats"], "ometiff": ["tifffile", "bioformats"],
               "ndpi": ["openslide", "tifffile", "bioformats"], "dicom": ["openslide", "bioformats"]}[a.formato]
    r = {"originale": a.originale, "riscritto": a.riscritto, "formato": a.formato, "lettori": {}, "ok": True}
    for n in lettori:
        try:
            if n == "bioformats":
                if not a.bftools:
                    r["lettori"][n] = {"saltato": "manca --bftools"}
                    continue
                leggi, dims = lettore_bioformats(a.riscritto, a.formato, a.bftools)
                quante = fin[: max(3, len(fin) // 4)]  # Bio-Formats è lento: meno finestre
            else:
                leggi, dims = globals()["lettore_" + n](a.riscritto, a.formato)
                quante = fin
                if dims and tuple(dims) != tuple(o.dimensions):
                    raise RuntimeError(f"misure {dims} invece di {o.dimensions}")
            scarti, spost = [], []
            for (x, y) in quante:
                A = np.asarray(o.read_region((x, y), 0, (LATO, LATO)).convert("RGB")).astype(float)
                B = leggi(x, y).astype(float)
                if B.shape != A.shape:
                    raise RuntimeError(f"finestra {x},{y}: {B.shape} invece di {A.shape}")
                scarti.append(float(np.abs(A - B).mean()))
                spost.append((B - A).reshape(-1, 3).mean(0).tolist())
            sp = np.array(spost).mean(0)
            ok = max(scarti) <= SOGLIA_SCARTO and float(np.abs(sp).max()) <= SOGLIA_SPOSTAMENTO
            r["lettori"][n] = {"ok": ok, "finestre": len(quante), "scarto_max": round(max(scarti), 2),
                               "scarto_medio": round(float(np.mean(scarti)), 2), "spostamento_rgb": [round(float(v), 2) for v in sp]}
        except Exception as e:
            ok = False
            r["lettori"][n] = {"ok": False, "errore": f"{type(e).__name__}: {e}"[:400]}
        r["ok"] &= ok
    if a.json:
        json.dump(r, open(a.json, "w"), indent=1)
    print(f"== {os.path.basename(a.originale)} → {os.path.basename(a.riscritto)} ({a.formato}): {'OK' if r['ok'] else 'NON TORNA'}")
    for n, v in r["lettori"].items():
        if "errore" in v or "saltato" in v:
            print(f"  {n:10} {v.get('errore') or 'saltato: ' + v['saltato']}")
        else:
            print(f"  {n:10} {v['finestre']} finestre, scarto medio {v['scarto_medio']} (max {v['scarto_max']}), spostamento RGB {v['spostamento_rgb']}")
    sys.exit(0 if r["ok"] else 1)


if __name__ == "__main__":
    main()
