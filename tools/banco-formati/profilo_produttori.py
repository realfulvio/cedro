#!/usr/bin/env python3
"""Salva in produttori.json la «forma» dei file veri dei produttori (una volta sola, a mano).

Uso: python3 -I profilo_produttori.py svs=CMU-1-Small-Region.svs ndpi=CMU-1.ndpi dicom=CARTELLA ometiff=FILE
"""
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from riapri_vetrino import forma_tiff, forma_dicom  # noqa: E402

out = {}
for arg in sys.argv[1:]:
    fmt, p = arg.split("=", 1)
    f = forma_dicom(p) if fmt == "dicom" else forma_tiff(p)
    out[fmt] = {"da": os.path.basename(p.rstrip("/")), "forma": f}
dest = os.path.join(os.path.dirname(os.path.abspath(__file__)), "produttori.json")
json.dump(out, open(dest, "w"), indent=1, default=str)
print(json.dumps(out, indent=1, default=str))
