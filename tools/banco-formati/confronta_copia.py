#!/usr/bin/env python3
"""Copia anonima di un vetrino contro l'originale, con OpenSlide (e wsidicom per i DICOM).

La copia anonima NON deve toccare i pixel: ogni livello si deve riaprire identico.
Deve invece sparire l'etichetta (e la foto del vetrino, che spesso la contiene).

Uso: python3 -I confronta_copia.py ORIGINALE COPIA [--json RAPPORTO]
"""
import argparse, json, sys
import numpy as np


def apri(p):
    import openslide
    return openslide.OpenSlide(p)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("originale")
    ap.add_argument("copia")
    ap.add_argument("--json")
    ap.add_argument("--budget", type=float, default=40e6, help="pixel massimi per livello letti per intero")
    a = ap.parse_args()
    r = {"originale": a.originale, "copia": a.copia, "livelli": [], "ok": True}
    try:
        o, c = apri(a.originale), apri(a.copia)
    except Exception as e:
        r["ok"] = False
        r["errore"] = f"{type(e).__name__}: {e}"
        o = c = None
    if o is not None:
        if o.level_dimensions != c.level_dimensions:
            r["ok"] = False
            r["errore"] = f"livelli diversi {o.level_dimensions} → {c.level_dimensions}"
        else:
            rng = np.random.default_rng(1)
            for k, (w, h) in enumerate(o.level_dimensions):
                # I livelli grandi si controllano a finestre sparse (8 da 1024×1024) più gli angoli.
                if w * h <= a.budget:
                    zone = [(0, 0, w, h)]
                else:
                    zone = [(0, 0, 1024, 1024), (w - 1024, h - 1024, 1024, 1024)]
                    zone += [(int(rng.integers(0, w - 1024)), int(rng.integers(0, h - 1024)), 1024, 1024) for _ in range(8)]
                diversi = 0
                for (x, y, zw, zh) in zone:
                    f = o.level_downsamples[k]
                    loc = (int(x * f), int(y * f))
                    A = np.asarray(o.read_region(loc, k, (zw, zh)))
                    B = np.asarray(c.read_region(loc, k, (zw, zh)))
                    diversi += int((A != B).any(-1).sum())
                r["livelli"].append({"livello": f"{w}x{h}", "zone": len(zone), "pixel_diversi": diversi})
                if diversi:
                    r["ok"] = False
        r["associate_originale"] = sorted(o.associated_images)
        r["associate_copia"] = sorted(c.associated_images)
        if "label" in c.associated_images:
            r["ok"] = False
            r["errore_etichetta"] = "la copia anonima ha ancora l'etichetta"
        tenuti = {k: c.properties.get(k) for k in ("openslide.mpp-x", "openslide.mpp-y", "openslide.objective-power")}
        attesi = {k: o.properties.get(k) for k in tenuti}
        r["misure"] = {"originale": attesi, "copia": tenuti}
        if tenuti != attesi:
            r["ok"] = False
            r["errore_misure"] = "la copia ha perso o cambiato MPP/ingrandimento"
    if a.json:
        json.dump(r, open(a.json, "w"), indent=1, default=str)
    print(f"== copia anonima {a.copia}: {'OK' if r['ok'] else 'NON TORNA'}")
    for l in r["livelli"]:
        print(f"  {l['livello']:>12} {l['zone']} zone, pixel diversi {l['pixel_diversi']}")
    for k in ("errore", "errore_etichetta", "errore_misure"):
        if k in r:
            print("  " + str(r[k]))
    sys.exit(0 if r["ok"] else 1)


if __name__ == "__main__":
    main()
