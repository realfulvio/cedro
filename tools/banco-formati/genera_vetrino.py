#!/usr/bin/env python3
"""Vetrino di prova per il banco «riapri altrove».

Scrive un SVS Aperio SENZA compressione (i pixel di riferimento sono esatti):
quadrati a colori puri allineati e non allineati alle tessere, sfumature,
una trama tipo ematossilina-eosina, sfondo bianco, etichetta e foto del vetrino.
Accanto scrive riferimento.npy con il livello pieno, per i confronti.

Uso: python3 -I genera_vetrino.py CARTELLA [LARGHEZZA ALTEZZA]
"""
import sys, os
import numpy as np
import tifffile

# I colori che svelano ogni scambio: canali invertiti, YCbCr letto come RGB, doppia conversione.
COLORI = {
    "bianco": (255, 255, 255), "nero": (0, 0, 0), "rosso": (255, 0, 0), "verde": (0, 255, 0),
    "blu": (0, 0, 255), "giallo": (255, 255, 0), "magenta": (255, 0, 255), "ciano": (0, 255, 255),
    "grigio": (128, 128, 128), "grigio_scuro": (64, 64, 64), "rosa_eosina": (235, 150, 190),
    "viola_ematossilina": (90, 60, 150), "arancio": (255, 128, 0), "bianco_vetro": (242, 242, 240),
}


def quadrati(w, h):
    """[(nome, x, y, lato, rgb)]: una riga allineata alle tessere 256, una spostata di 77 px."""
    out = []
    nomi = list(COLORI)
    lato = 256
    for i, n in enumerate(nomi):
        x = (i % 8) * lato
        y = (i // 8) * lato
        if x + lato <= w and y + lato <= h:
            out.append((n, x, y, lato, COLORI[n]))
    for i, n in enumerate(nomi):
        x = 77 + (i % 8) * 300
        y = 3 * lato + 77 + (i // 8) * 300
        if x + 200 <= w and y + 200 <= h:
            out.append((n + "_sfasato", x, y, 200, COLORI[n]))
    return out


def disegna(w, h, seme=7):
    rng = np.random.default_rng(seme)
    img = np.full((h, w, 3), 242, np.uint8)
    img[..., 2] = 240
    # Trama tipo tessuto nella metà destra: macchie rosa e nuclei viola, con rumore.
    y0, x0 = h // 2, w // 2
    yy, xx = np.mgrid[y0:h, x0:w]
    onda = (np.sin(xx / 37.0) * np.cos(yy / 23.0) + 1) / 2
    tess = np.stack([235 - 40 * onda, 150 - 60 * onda, 190 - 10 * onda], -1)
    tess += rng.normal(0, 6, tess.shape)
    img[y0:h, x0:w] = np.clip(tess, 0, 255).astype(np.uint8)
    for _ in range(400):
        cx, cy, r = rng.integers(x0, w), rng.integers(y0, h), rng.integers(4, 12)
        m = (xx - cx) ** 2 + (yy - cy) ** 2 < r * r
        img[y0:h, x0:w][m] = (90, 60, 150)
    # Sfumature: rosso, verde, blu e grigio da 0 a 255, in basso a sinistra.
    gw = min(1024, x0)
    g = np.linspace(0, 255, gw).astype(np.uint8)
    for k, can in enumerate([(1, 0, 0), (0, 1, 0), (0, 0, 1), (1, 1, 1)]):
        ys = y0 + 40 + k * 64
        if ys + 48 <= h:
            for c in range(3):
                img[ys:ys + 48, :gw, c] = g * can[c]
    for (_, x, y, l, rgb) in quadrati(w, h):
        img[y:y + l, x:x + l] = rgb
    return img


def riduci(img, f):
    h, w = img.shape[0] // f * f, img.shape[1] // f * f
    return img[:h, :w].reshape(h // f, f, w // f, f, 3).mean((1, 3)).round().astype(np.uint8)


def main():
    cart = sys.argv[1]
    w = int(sys.argv[2]) if len(sys.argv) > 2 else 4096
    h = int(sys.argv[3]) if len(sys.argv) > 3 else 3072
    os.makedirs(cart, exist_ok=True)
    img = disegna(w, h)
    np.save(os.path.join(cart, "riferimento.npy"), img)
    testa = "Aperio Image Library v12.0.15 \r\n"
    coda = "|AppMag = 20|MPP = 0.5000|ScanScope ID = BANCO"
    etichetta = np.full((300, 400, 3), 255, np.uint8)
    etichetta[100:200, 50:350] = (0, 0, 255)
    macro = np.full((400, 1200, 3), 230, np.uint8)
    macro[:, :300] = (255, 0, 0)
    mini = riduci(img, 16)
    p = os.path.join(cart, "sorgente.svs")
    with tifffile.TiffWriter(p, bigtiff=False) as t:
        t.write(img, tile=(256, 256), photometric="rgb", compression=None, metadata=None,
                description=f"{testa}{w}x{h} [0,0 {w}x{h}] (256x256) RAW{coda}")
        t.write(mini, photometric="rgb", compression=None, metadata=None, description=f"{testa}{w}x{h} -> {mini.shape[1]}x{mini.shape[0]} - {coda}")
        l1 = riduci(img, 4)
        t.write(l1, tile=(256, 256), photometric="rgb", compression=None, metadata=None,
                description=f"{testa}{w}x{h} [0,0 {w}x{h}] (256x256) -> {l1.shape[1]}x{l1.shape[0]} RAW{coda}")
        t.write(etichetta, photometric="rgb", compression=None, metadata=None, subfiletype=1, description=f"{testa}label 400x300")
        t.write(macro, photometric="rgb", compression=None, metadata=None, subfiletype=9, description=f"{testa}macro 1200x400")
    print(p)


if __name__ == "__main__":
    main()
