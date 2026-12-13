#!/usr/bin/env python3
"""Aggiorna versione, nomi dei file, dimensioni e data nella pagina «Scarica» del sito.

Uso: aggiorna-sito.py PAGINA.html [release.json] [releases.json]
Senza il secondo argomento legge l'ultima release del repository con `gh api` (serve GH_TOKEN): è sempre
quella desktop, perché le release Android hanno tag «android-v…» e non sono mai «latest».
Poi aggiorna la tessera Android (APK, dimensione) con l'ultima release «android-v…» pubblicata, letta dall'elenco
delle release (terzo argomento, oppure `gh api`).
Le due parti sono indipendenti: se una non torna (rete, file mancanti) quella parte della pagina resta com'è.
Desktop e Android possono avere lo stesso numero: la parte desktop non tocca mai «android-v…» né «cedro-X.apk».
"""
import json, os, re, subprocess, sys
from datetime import datetime
from zoneinfo import ZoneInfo

MESI_IT = ["gennaio", "febbraio", "marzo", "aprile", "maggio", "giugno", "luglio", "agosto", "settembre", "ottobre", "novembre", "dicembre"]
MESI_EN = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"]


def carica(arg):
    if arg:
        return json.load(open(arg))
    repo = os.environ.get("GITHUB_REPOSITORY", "realfulvio/cedro")
    out = subprocess.run(["gh", "api", f"repos/{repo}/releases/latest"], capture_output=True, text=True, check=True).stdout
    return json.loads(out)


def vt(t):
    return tuple(int(x) for x in t.split("."))


def android(html, arg):
    """Tessera Android: link e nome dell'APK dell'ultima release android-v… pubblicata (mai bozze né pre-release)."""
    try:
        if arg:
            rels = json.load(open(arg))
        else:
            repo = os.environ.get("GITHUB_REPOSITORY", "realfulvio/cedro")
            out = subprocess.run(["gh", "api", f"repos/{repo}/releases?per_page=100"], capture_output=True, text=True, check=True).stdout
            rels = json.loads(out)
    except Exception as e:
        print("release Android non lette, tessera invariata:", e)
        return html
    buone = []
    for r in rels:
        m = re.fullmatch(r"android-v(\d+\.\d+\.\d+)", r.get("tag_name", ""))
        if not m or r.get("draft") or r.get("prerelease"):
            continue
        apk = {a["name"]: a["size"] for a in r.get("assets", [])}.get(f"cedro-{m.group(1)}.apk")
        if apk:
            buone.append((vt(m.group(1)), m.group(1), apk))
    if not buone:
        print("nessuna release Android con APK, tessera invariata")
        return html
    _, nuova, size = max(buone)
    m = re.search(r"android-v(\d+\.\d+\.\d+)/cedro-\1\.apk", html)
    if not m:
        print("tessera Android non trovata nella pagina")
        return html
    vecchia = m.group(1)
    html = html.replace(f"android-v{vecchia}/cedro-{vecchia}.apk", f"android-v{nuova}/cedro-{nuova}.apk")
    html = re.sub(re.escape(f"cedro-{vecchia}.apk") + r" · \d+ MB", f"cedro-{nuova}.apk · {round(size / 1048576)} MB", html)
    print(f"sito Android: {vecchia} -> {nuova}")
    return html


def main():
    pagina = sys.argv[1]
    html = open(pagina, encoding="utf-8").read()
    html = desktop(html, sys.argv[2] if len(sys.argv) > 2 else None)
    html = android(html, sys.argv[3] if len(sys.argv) > 3 else None)
    open(pagina, "w", encoding="utf-8").write(html)


def desktop(html, arg):
    try:
        rel = carica(arg)
    except Exception as e:  # rete o permessi: la pagina resta com'è
        print("release non letta, pagina invariata:", e)
        return html
    tag = rel.get("tag_name", "")
    if not re.fullmatch(r"v\d+\.\d+\.\d+", tag):
        print("tag non desktop, pagina invariata:", tag)
        return html
    nuova = tag[1:]
    asset = {a["name"]: a["size"] for a in rel.get("assets", [])}
    modelli = {
        "setup": f"Cedro-Setup-{nuova}.exe",
        "portable": f"Cedro-Portable-{nuova}-x64.zip",
        "linux": f"cedro-{nuova}-linux-x64.tar.gz",
    }
    if any(n not in asset for n in modelli.values()):
        print("mancano file nella release, pagina invariata:", [n for n in modelli.values() if n not in asset])
        return html
    m = re.search(r"Cedro-Setup-(\d+\.\d+\.\d+)\.exe", html)
    if not m:
        print("versione attuale non trovata nella pagina")
        sys.exit(1)
    vecchia = m.group(1)
    # Aggiorna solo i campi della versione corrente. I riferimenti storici (es. la
    # prima versione corretta per SVS), le ancore delle novità e gli APK restano fissi.
    campi = r'("softwareVersion":\s*"|Novità di Cedro |What’s new in Cedro |Ultima versione: |Latest version: |/download/v|Cedro-Setup-|Cedro-Portable-|cedro-(?=[\d.]+-linux-x64))'
    html = re.sub(campi + re.escape(vecchia) + r"(?!\.?\d)", lambda m: m[1] + nuova, html)
    for n in modelli.values():
        html = re.sub(re.escape(n) + r" · \d+ MB", f"{n} · {round(asset[n] / 1048576)} MB", html)
    d = datetime.fromisoformat(rel["published_at"].replace("Z", "+00:00")).astimezone(ZoneInfo("Europe/Rome"))
    html = re.sub(r"(Ultima versione: [\d.]+, )\d{1,2} \w+ \d{4}", lambda x: f"{x.group(1)}{d.day} {MESI_IT[d.month - 1]} {d.year}", html)
    html = re.sub(r"(Latest version: [\d.]+, )\d{1,2} \w+ \d{4}", lambda x: f"{x.group(1)}{d.day} {MESI_EN[d.month - 1]} {d.year}", html)
    print(f"sito: {vecchia} -> {nuova}")
    return html


main()
