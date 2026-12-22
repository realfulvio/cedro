#!/usr/bin/env python3
"""Banco delle annotazioni QuPath e delle tessere per l'AI.

  genera CARTELLA     scrive CARTELLA/vetrino.geojson (come «Export objects as GeoJSON» di QuPath) per
                      il vetrino di prova CARTELLA/vetrino.svs: poligoni sui quadrati colorati, un poligono
                      col buco, un multipoligono, una linea, mitosi a punti, due cellule, nomi con & < " è.
  controlla ...       riapre con programmi che non sono Cedro quello che Cedro ha scritto da lì:
                      il GeoJSON (json + geometria ricalcolata qui), l'Excel delle misure (openpyxl),
                      i ritagli TIFF (tifffile, pixel contro il riferimento, risoluzione), le regioni dentro
                      l'OME-TIFF (OME-XML letto da tifffile, validato da Bio-Formats «xmlvalid») e le
                      tessere per l'AI (Pillow, pixel contro il riferimento, posizione da tessere.csv).

Le misure attese si calcolano qui (formula di Gauss), non si prendono da Cedro.
"""
import argparse, csv, glob, json, os, re, subprocess, sys, tempfile, zipfile
import xml.etree.ElementTree as ET
import numpy as np

MPP = 0.5  # quello scritto nel vetrino di prova (genera_vetrino.py)
STRANO = 'Tumore & <bordo> "A" è'


def oggetti():
    """Gli oggetti che QuPath esporterebbe: (geometria, properties)."""
    q = lambda x, y, l: [[x, y], [x + l, y], [x + l, y + l], [x, y + l], [x, y]]
    rombo = [[3000, 200], [3300, 500], [3000, 800], [2700, 500], [3000, 200]]
    return [
        # 0: il quadrato rosso allineato (x 512, y 0, lato 256), classe con caratteri da XML.
        ({"type": "Polygon", "coordinates": [q(512, 0, 256)]},
         {"objectType": "annotation", "name": "Zona \"A\" <1>", "classification": {"name": STRANO, "color": [200, 0, 0]}}),
        # 1: stroma col buco, sul tessuto finto.
        ({"type": "Polygon", "coordinates": [q(2200, 1700, 500), q(2350, 1850, 200)]},
         {"objectType": "annotation", "classification": {"name": "Stroma", "color": [150, 200, 150]}}),
        # 2: due pezzi (blu e verde sfasati), senza nome.
        ({"type": "MultiPolygon", "coordinates": [[q(77 + 4 * 300 + 20, 845, 150)], [q(77 + 3 * 300 + 20, 845, 150)]]},
         {"objectType": "annotation", "classification": {"name": "Immune cells", "color": [160, 90, 160]}}),
        # 3: un rombo non allineato agli assi sul bianco, senza classe.
        ({"type": "Polygon", "coordinates": [rombo]}, {"objectType": "annotation", "name": "Rombo"}),
        # 4: una linea di misura sulla sfumatura.
        ({"type": "LineString", "coordinates": [[100, 1600], [700, 1600], [700, 1800]]},
         {"objectType": "annotation", "name": "Misura"}),
        # 5: mitosi a punti, tre dentro lo stroma (fuori dal buco) e una nel buco.
        ({"type": "MultiPoint", "coordinates": [[2250, 1750], [2650, 1750], [2250, 2150], [2450, 1950]]},
         {"objectType": "annotation", "classification": {"name": "Mitosis", "color": [255, 0, 255]}}),
        # 6-7: due cellule dentro il quadrato rosso.
        ({"type": "Polygon", "coordinates": [q(560, 40, 20)]}, {"objectType": "cell", "classification": {"name": "Tumor", "color": [200, 0, 0]}}),
        ({"type": "Polygon", "coordinates": [q(660, 140, 24)]}, {"objectType": "detection", "classification": {"name": "Tumor", "color": [200, 0, 0]}}),
    ]


def genera(cart):
    fc = {"type": "FeatureCollection", "features": [
        {"type": "Feature", "id": f"00000000-0000-0000-0000-00000000000{i}", "geometry": g, "properties": p}
        for i, (g, p) in enumerate(oggetti())]}
    with open(os.path.join(cart, "vetrino.geojson"), "w", encoding="utf-8") as f:
        json.dump(fc, f, ensure_ascii=False, indent=1)


def area_anello(r):
    a = np.asarray(r, float)
    return 0.5 * abs(np.dot(a[:-1, 0], a[1:, 1]) - np.dot(a[1:, 0], a[:-1, 1])) if len(a) > 2 else 0.0


def chiuso(r):
    return r if r[0] == r[-1] else r + [r[0]]


def poligoni(g):
    if g["type"] == "Polygon":
        return [g["coordinates"]]
    if g["type"] == "MultiPolygon":
        return g["coordinates"]
    return []


def area_px(g):
    return sum(max(0.0, area_anello(chiuso(p[0])) - sum(area_anello(chiuso(h)) for h in p[1:])) for p in poligoni(g))


def lung(r, chiudi):
    a = np.asarray(chiuso(r) if chiudi else r, float)
    return float(np.hypot(*np.diff(a, axis=0).T).sum())


def perimetro_px(g):
    if g["type"] in ("LineString",):
        return lung(g["coordinates"], False)
    if g["type"] == "MultiLineString":
        return sum(lung(l, False) for l in g["coordinates"])
    return sum(lung(p[0], True) for p in poligoni(g))


def vicino(a, b, rel=1e-6):
    return abs(a - b) <= rel * max(1.0, abs(a), abs(b))


class Esito:
    def __init__(self):
        self.ok, self.errori = 0, []

    def __call__(self, cond, msg):
        if cond:
            self.ok += 1
        else:
            self.errori.append(msg)
        return cond


def controlla_geojson(p, E):
    d = json.load(open(p, encoding="utf-8"))
    E(d.get("type") == "FeatureCollection", "GeoJSON: non è una FeatureCollection")
    attesi = oggetti()
    f = d.get("features", [])
    if not E(len(f) == len(attesi), f"GeoJSON: {len(f)} oggetti invece di {len(attesi)}"):
        return
    for i, ((g, pr), x) in enumerate(zip(attesi, f)):
        xg, xp = x.get("geometry", {}), x.get("properties", {})
        E(xg.get("type") == g["type"], f"GeoJSON oggetto {i}: geometria {xg.get('type')} invece di {g['type']}")
        # 512 e 512.0 sono lo stesso numero per il GeoJSON (e per Python).
        E(xg.get("coordinates") == g["coordinates"], f"GeoJSON oggetto {i}: coordinate cambiate")
        for p_ in poligoni(xg):
            for r in p_:
                E(len(r) >= 4 and r[0] == r[-1], f"GeoJSON oggetto {i}: anello non chiuso (RFC 7946)")
        E(xp.get("objectType") == pr["objectType"], f"GeoJSON oggetto {i}: objectType {xp.get('objectType')}")
        E(xp.get("name") == pr.get("name"), f"GeoJSON oggetto {i}: nome {xp.get('name')!r}")
        if "classification" in pr:
            E((xp.get("classification") or {}).get("name") == pr["classification"]["name"], f"GeoJSON oggetto {i}: classe {xp.get('classification')}")
        m = xp.get("measurements") or {}
        a = area_px(g) * MPP * MPP
        if a > 0:
            E(vicino(m.get("Area µm^2", -1), a), f"GeoJSON oggetto {i}: area {m.get('Area µm^2')} µm² invece di {a}")
            E(vicino(m.get("Perimeter µm", -1), perimetro_px(g) * MPP), f"GeoJSON oggetto {i}: perimetro {m.get('Perimeter µm')} invece di {perimetro_px(g) * MPP}")
        elif g["type"] == "LineString":
            E(vicino(m.get("Length µm", -1), perimetro_px(g) * MPP), f"GeoJSON oggetto {i}: lunghezza {m.get('Length µm')} invece di {perimetro_px(g) * MPP}")
    E(f[1].get("properties", {}).get("measurements", {}).get("Mitosi") == 3, "GeoJSON: lo stroma deve avere 3 mitosi dentro (una è nel buco)")


def controlla_excel(p, E):
    import openpyxl
    wb = openpyxl.load_workbook(p, data_only=True)
    ws = wb["Oggetti"]
    righe = list(ws.iter_rows(values_only=True))
    t = righe[0]
    col = {k: t.index(k) for k in t if k}
    attesi = oggetti()
    if not E(len(righe) - 1 == len(attesi), f"Excel: {len(righe) - 1} righe invece di {len(attesi)}"):
        return
    for i, ((g, pr), r) in enumerate(zip(attesi, righe[1:])):
        a = area_px(g) * MPP * MPP / 1e6
        v = r[col["Area (mm²)"]]
        if a > 0:
            E(isinstance(v, (int, float)) and vicino(v, a), f"Excel riga {i + 1}: area {v} mm² invece di {a}")
        else:
            E(v in (None, ""), f"Excel riga {i + 1}: area {v} su un oggetto senza area")
        cl = (pr.get("classification") or {}).get("name", "senza classe")
        E(r[col["Classe"]] == cl, f"Excel riga {i + 1}: classe {r[col['Classe']]!r} invece di {cl!r}")
        E(isinstance(r[col["Area (mm²)"]], (int, float, type(None))), f"Excel riga {i + 1}: area scritta come testo")
    E(righe[1][col["Cellule dentro"]] == 2, f"Excel: cellule nel quadrato rosso {righe[1][col['Cellule dentro']]} invece di 2")
    E(righe[2][col["Mitosi dentro"]] == 3, f"Excel: mitosi nello stroma {righe[2][col['Mitosi dentro']]} invece di 3")


def controlla_ritagli(cart, rif, E):
    import tifffile
    attesi = oggetti()
    regioni = [(i, g, p) for i, (g, p) in enumerate(attesi) if p["objectType"] == "annotation" and area_px(g) > 0]
    file = sorted(glob.glob(os.path.join(cart, "*.tif")))
    if not E(len(file) == len(regioni), f"ritagli: {len(file)} file invece di {len(regioni)}"):
        return
    for f, (i, g, p) in zip(file, regioni):
        E(os.path.basename(f).startswith(f"{i + 1:03}-"), f"ritagli: {os.path.basename(f)} non è la regione {i + 1}")
        with tifffile.TiffFile(f) as t:
            img = t.pages[0].asarray()
            tag = t.pages[0].tags
            xr, un = tag.get("XResolution"), tag.get("ResolutionUnit")
            if xr is not None and un is not None:
                n, d = xr.value
                mpp = (1e4 if un.value == 3 else 25400.0) / (n / d)
                E(abs(mpp - MPP) < 1e-3, f"ritaglio {i + 1}: {mpp:.4f} µm per pixel invece di {MPP}")
            else:
                E(False, f"ritaglio {i + 1}: manca la risoluzione")
        pts = np.array([pt for pol in poligoni(g) for r in pol for pt in r], float)
        x0, y0 = np.floor(pts.min(0)).astype(int)
        x1, y1 = np.ceil(pts.max(0)).astype(int)
        atteso = rif[y0:y1, x0:x1]
        if not E(img.shape == atteso.shape, f"ritaglio {i + 1}: {img.shape} invece di {atteso.shape}"):
            continue
        diff = np.abs(img.astype(int) - atteso.astype(int)).max()
        E(diff == 0, f"ritaglio {i + 1}: pixel diversi dal vetrino (scarto massimo {diff}; il TIFF è senza perdite)")


def controlla_ome(p, rif_bf, E):
    import tifffile
    with tifffile.TiffFile(p) as t:
        xml = t.ome_metadata
    if not E(bool(xml), "OME-TIFF: niente OME-XML"):
        return
    ns = {"o": re.match(r".*?xmlns=\"([^\"]+)\"", xml, re.S).group(1)}
    root = ET.fromstring(xml)
    roi = root.findall("o:ROI", ns)
    attesi = oggetti()
    E(len(roi) == len(attesi), f"OME-TIFF: {len(roi)} regioni invece di {len(attesi)}")
    ref = root.findall("o:Image/o:ROIRef", ns)
    E(len(ref) == len(roi), f"OME-TIFF: {len(ref)} ROIRef per {len(roi)} regioni")
    if roi:
        E(STRANO in (roi[0].get("Name") or ""), f"OME-TIFF: nome della regione {roi[0].get('Name')!r} senza la classe con & < \" è")
        pol = roi[0].find(".//o:Polygon", ns)
        if E(pol is not None, "OME-TIFF: la regione 0 non è un poligono"):
            punti = [tuple(map(float, s.split(","))) for s in pol.get("Points").split()]
            att = [tuple(map(float, x)) for x in attesi[0][0]["coordinates"][0]]
            E(all(abs(a[0] - b[0]) < 0.01 and abs(a[1] - b[1]) < 0.01 for a, b in zip(punti, att)) and len(punti) >= 4,
              f"OME-TIFF: punti della regione 0 {punti[:5]} invece di {att[:5]}")
    if rif_bf:
        with tempfile.TemporaryDirectory() as d:
            # Lo schema ufficiale si prende dal jar di Bio-Formats: xmlvalid lo scaricherebbe da
            # openmicroscopy.org, e il giorno che il sito non risponde (o gira su https) il banco è rosso.
            x, xsd = os.path.join(d, "ome.xml"), os.path.join(d, "ome.xsd")
            with zipfile.ZipFile(os.path.join(rif_bf, "bioformats_package.jar")) as j:
                open(xsd, "wb").write(j.read("released-schema/2016-06/ome.xsd"))
            dove = "http://www.openmicroscopy.org/Schemas/OME/2016-06/ome.xsd"
            E(dove in xml, "OME-TIFF: l'OME-XML non dice qual è il suo schema")
            open(x, "w", encoding="utf-8").write(xml.replace(dove, "file://" + xsd))
            r = subprocess.run([os.path.join(rif_bf, "xmlvalid"), x], capture_output=True, text=True, timeout=300)
            testo = (r.stdout + r.stderr)
            E(r.returncode == 0 and "No validation errors found" in testo,
              "OME-TIFF: l'OME-XML non passa la validazione di Bio-Formats: " + testo.strip()[-600:])


def controlla_tessere(cart, rif, E):
    from PIL import Image
    elenco = os.path.join(cart, "tessere.csv")
    if not E(os.path.exists(elenco), "tessere: manca tessere.csv"):
        return
    righe = list(csv.DictReader(open(elenco, encoding="utf-8"), delimiter=";"))
    E(len(righe) > 0, "tessere: tessere.csv vuoto")
    E(len(righe) == len(glob.glob(os.path.join(cart, "*.png")) + glob.glob(os.path.join(cart, "*.jpg"))), "tessere: elenco e file non coincidono")
    peggio = 0
    for r in righe:
        x, y, l = int(r["x"]), int(r["y"]), int(r["lato_px"])
        E(abs(float(r["um_per_px"]) - MPP) < 1e-6, f"tessere: {r['file']} a {r['um_per_px']} µm per pixel invece di {MPP}")
        img = np.asarray(Image.open(os.path.join(cart, r["file"])).convert("RGB"))
        att = rif[y:y + l, x:x + l]
        if not E(img.shape == att.shape, f"tessere: {r['file']} {img.shape} invece di {att.shape}"):
            continue
        peggio = max(peggio, int(np.abs(img.astype(int) - att.astype(int)).max()))
    E(peggio == 0, f"tessere: pixel diversi dal vetrino nel punto scritto in tessere.csv (scarto massimo {peggio}; PNG senza perdite)")


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cosa", required=True)
    g = sub.add_parser("genera"); g.add_argument("cartella")
    c = sub.add_parser("controlla")
    c.add_argument("riferimento")
    c.add_argument("--geojson"); c.add_argument("--excel"); c.add_argument("--ritagli"); c.add_argument("--ome")
    c.add_argument("--tessere"); c.add_argument("--bftools"); c.add_argument("--json")
    a = ap.parse_args()
    if a.cosa == "genera":
        genera(a.cartella)
        return
    rif = np.load(a.riferimento)
    E = Esito()
    for nome, fn, arg in [("geojson", controlla_geojson, a.geojson), ("excel", controlla_excel, a.excel),
                          ("ritagli", lambda p, E: controlla_ritagli(p, rif, E), a.ritagli),
                          ("ome", lambda p, E: controlla_ome(p, a.bftools, E), a.ome),
                          ("tessere", lambda p, E: controlla_tessere(p, rif, E), a.tessere)]:
        if arg is None:
            continue
        if not arg or not os.path.exists(arg):
            E(False, f"{nome}: Cedro non ha scritto niente")
            continue
        try:
            fn(arg, E)
        except Exception as e:  # un file che non si apre è un errore del banco, non un crash
            E(False, f"{nome}: non si riapre ({type(e).__name__}: {e})")
    if a.json:
        json.dump({"controlli_ok": E.ok, "errori": E.errori}, open(a.json, "w"), indent=1, ensure_ascii=False)
    print(f"== QuPath e tessere: {E.ok} controlli ok, {len(E.errori)} errori")
    for x in E.errori:
        print("  " + x)
    sys.exit(1 if E.errori else 0)


if __name__ == "__main__":
    main()
