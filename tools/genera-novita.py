#!/usr/bin/env python3
"""Genera la pagina «Novità» del sito (novita.html e en/novita.html) dalle note delle release desktop.

Uso: genera-novita.py CARTELLA_SITO [releases.json]
CARTELLA_SITO è la cartella del sito (quella con index.html e formati.html: si copia da lì lo stile).
Senza il secondo argomento legge le release con `gh api` (serve GH_TOKEN). Per ogni release desktop
(tag vX.Y.Z, non bozza) prende la sezione «## Novità della X» delle note. Le note sono in italiano:
la pagina inglese usa le traduzioni disponibili e indica la lingua delle altre note.
Se la rete non risponde non scrive niente e esce con 0 (resta la pagina che c'è, se c'è).
"""
import html, json, os, re, subprocess, sys
from datetime import datetime
from zoneinfo import ZoneInfo

MESI_IT = ["gennaio", "febbraio", "marzo", "aprile", "maggio", "giugno", "luglio", "agosto", "settembre", "ottobre", "novembre", "dicembre"]
MESI_EN = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"]
REPO = os.environ.get("GITHUB_REPOSITORY", "realfulvio/cedro")


def carica(arg):
    if arg:
        return json.load(open(arg, encoding="utf-8"))
    out = subprocess.run(["gh", "api", "--paginate", f"repos/{REPO}/releases?per_page=100"], capture_output=True, text=True, check=True).stdout
    # --paginate stampa un array per pagina: si uniscono.
    dec, pos, tutte = json.JSONDecoder(), 0, []
    while pos < len(out):
        while pos < len(out) and out[pos].isspace():
            pos += 1
        if pos >= len(out):
            break
        blocco, pos = dec.raw_decode(out, pos)
        tutte += blocco
    return tutte


def vers(tag):
    return tuple(int(x) for x in tag[1:].split("."))


def novita(corpo):
    """La parte «Novità della X»: dalla riga del titolo fino al prossimo titolo o all'analisi antivirus."""
    m = re.search(r"^##\s+Novità della[^\n]*\n(.*?)(?=^##\s|<!-- antivirus -->|\Z)", corpo or "", re.S | re.M)
    return m.group(1).strip() if m else ""


def in_linea(t):
    t = html.escape(t, quote=False)
    t = re.sub(r"\[([^\]]+)\]\((https?://[^)\s]+)\)", lambda m: f'<a href="{m.group(2)}">{m.group(1)}</a>', t)
    t = re.sub(r"\*\*(.+?)\*\*", r"<strong>\1</strong>", t)
    t = re.sub(r"`([^`]+)`", r"<code>\1</code>", t)
    return t


def markdown(md):
    """Il poco Markdown che usano le note: paragrafi, elenchi con «-» e **grassetto**, `codice`, link."""
    out, elenco = [], False
    for riga in md.splitlines():
        r = riga.strip()
        if r.startswith(("- ", "* ")):
            if not elenco:
                out.append("<ul>")
                elenco = True
            out.append(f"<li>{in_linea(r[2:])}</li>")
            continue
        if elenco:
            out.append("</ul>")
            elenco = False
        if r:
            out.append(f"<p>{in_linea(r)}</p>")
    if elenco:
        out.append("</ul>")
    return "\n".join(out)


NOTE_EN = {
    "v0.74.1": """- **Ctrl+V with copied files.** Copy files in File Explorer, Dolphin or Nautilus, go to Cedro and press Ctrl+V: they join the queue like dragged ones. Before, nothing happened, even though the Guide said so.
- **The Windows wheel and matching names.** With extensions hidden, two files such as "photo.jpg" and "photo.webp" read the same and the wheel said "No file under the cursor". Now it works on exactly the one you clicked. With several tabs open in File Explorer, it only looks at the folder of the tab in view.
- **Transcribe in a narrow window.** The "Waveform only, Waveform and text, Text only" choice no longer covers "Remove".""",
    "v0.74.0": """- **Two light themes: "Cedro · Clean" and "4 Labs · Clean".** A pearl white frame and panels, start cards with light drawings, and one colour for each page: blue for Convert, red for PDF, orange for Transcribe, green for Video. Same buttons in the same places, with the relief and shadows you know. Behind the file the background is neutral, so the colours you see are its own. In 4 Labs, X-rays and fluorescence images stay on a dark background, because they read better there. The PDF editor, the Guide, Settings, Review, dictation and the small windows are light too.
- You choose them in Settings › Appearance. The theme you use now does not change.
- **Report a problem:** in Cedro 4 Labs every line of the text began with a symbol that did not belong there. It is gone.""",
    "v0.73.7": """- **Compress PDF: signatures and stamps keep their colour.** With "Black and white scans", on by default, a blue signature, a set of initials or a red stamp on a page of text turned black. Now the text goes to black and white, as sharp and light as before, and coloured ink keeps its tint, even when there is very little of it. It works at all three levels and there is nothing to set. If you compressed signed documents with an earlier version and need the colour, compress the originals again.""",
    "v0.73.6": """- **Compress PDF: print photos no longer come out as negatives.** In PDFs with CMYK photos stored losslessly or with a palette, typical of files for a print shop, compression inverted the colours and the photo came out almost black. This had been happening since 0.73.3.
- **Compress PDF: faithful colours in rare cases too.** Some images (JPEGs whose colours only the PDF describes, transparency already blended with the background, JPEG 2000 with inverted values) could change colour: now they stay as they are. A PDF with an incomplete palette now compresses, and a damaged one no longer closes Cedro or fills up the memory.
- **Redact: printing black stays black.** When redacting part of a Photoshop CMYK photo, the blacks in the photo could turn white.
- **Cedro 4 Labs: safer anonymous copies of slides.** Files from some scanners kept data readable with a text editor: in Olympus VSI the user name, the path, the file name and the dates; in Hamamatsu NDPI the slide name and the date inside the removed photo, and the scanner serial numbers; in Aperio SVS the label and the slide photo when the file does not say what they are. Now they are removed. If you still have to hand over anonymous copies made with an earlier version, make them again.
- **Cedro 4 Labs: damaged slides.** A badly written date in an SVS file could close Cedro while making the anonymous copy.""",
    "v0.73.5": """- **"Cancel" while converting several files.** While a batch of files is converting, "Cancel" sits next to the count: Cedro finishes the ones in hand and stops. Files already done stay, the rest remain in the queue and "Convert" picks up from there, with no duplicates.
- **The wheel stops too.** On Windows "Cancel" is in the progress line at the bottom right, on KDE Plasma it is in the notification. The tray icon menu, on Windows and Linux, has "Stop converting" with the file count.
- **KDE Plasma: wheel errors are visible.** When the wheel could not convert a file, the notification vanished without a word: now it stays and gives the reason.""",
    "v0.73.4": """- **Folders of photos and PDFs finish sooner.** Converting many photos and compressing many PDFs now uses several processor cores at once, from the window and from the wheel: 60 large photos to PNG drop from 15.8 to 6.6 seconds. A single scanned PDF compresses faster too (24 pages from 5.2 to 1.7 seconds), with exactly the same result. If another job starts, the folder lets it go first and then resumes.
- **Long queues no longer slow the window down.** With 1000 finished PDFs in the queue, a frame drops from 537 to 23 milliseconds. Thumbnails of 1000 photos take 135 MB instead of 421, and those of large photos are ready in about half the time.
- **Cedro 4 Labs: smoother slides.** Slide tiles are drawn about ten times faster while you drag and zoom.
- **Linux with the display at 125% or 150%.** The window is drawn at the real size of the screen: sharper text and less work for the processor.
- **Finished PDFs are not done again.** Adding a PDF to the queue made Cedro redo the ones already compressed, split or rearranged: now it only works on the new one.
- **Merge PDF and Figure.** After merging, clearing a tick or changing the order did not rebuild the result: now it does.
- **Linux: the X no longer closes Cedro halfway through a job.** Closing with the X during a conversion, or with unsaved changes to a PDF, shut Cedro down without asking and left empty files in the folder. It now warns you, as it already did on Windows. Quitting from the tray icon no longer leaves half-written files either.
- **Linux: less memory in use.** Once a folder of photos is done and removed, its memory is freed without closing the window.
- **Windows: the wheel covers the whole selection.** With several files selected in File Explorer or on the desktop, the wheel only handled the one you clicked: now it handles them all.
- **Windows: clean file names.** The wheel's progress line showed names between two small squares.
- **Home page.** The thin horizontal lines over the tile pictures are gone.""",
    "v0.73.3": """- **Compress PDF now really shrinks files.** Half of real-world PDFs came out identical at every level because Cedro skipped images it could not read. It now shrinks PNG images inside PDFs (img2pdf, scanner apps, Acrobat), CMYK JPEGs from Photoshop and InDesign (inks stay the same), palette images and the JPEG 2000 images from photocopiers. On test PDFs with "Balanced": img2pdf PNG −90%, CMYK −71%, 256-colour palette −73%, JPEG 2000 −77%.
- **72 dpi photos on huge pages.** Pages larger than A3 count as A3 for resolution, so photos placed in a PDF at 72 dpi shrink too (−64% with "Strong").""",
    "v0.73.2": """- **Smoother Cedro 4 Labs.** Pages with the file in the middle (all except Home, reports and transcription) redraw about three times faster: at 1920×1080 a frame drops from about 55 to 16 milliseconds. The look is unchanged.
- **Start-up and window resizing.** The first screen appears sooner (from about 270 to 80 milliseconds in Cedro, from 260 to 60 in Cedro 4 Labs) and dragging the window edge no longer stutters: each frame drops from over 200 to about 30 milliseconds.
- **Less work while the window is idle.** With the cursor in a text field Cedro redraws only when the cursor blinks: 6 times in 3 seconds instead of 27. Laptops use less battery.
- **Report a problem.** If the service rejects a queued report because of its own error, the other reports are still sent. A report that cannot be sent for two weeks is removed from the queue.""",
    "v0.73.1": """- **Cedro 4 Labs · SVS copies and consultation ZIPs.** Cedro now clears personal metadata from removed pages and recognises uppercase LABEL and MACRO entries.
- **Olympus cellSens VSI.** Pixel size stays with the correct scan even when it follows the scan name. The 16-bit export message now reflects whether calibration is available.
- **Data packages.** Replacing, skipping or numbering a ZIP now applies to its checksum file too. Saving a ZIP in the source folder no longer includes the ZIP itself.
- **BagIt verification.** Cedro flags damaged manifests and duplicate entries. It also checks the tag manifest when present.
- **Command line.** `strumento --senza-excel --piatto` exports just the flat CSV in either option order. Add `--allotrope` for an Allotrope file.
- **Linux.** Fixed an intermittent crash when short commands finished, even after the output had been saved."""
}

CSS = """
.nh{background:radial-gradient(900px 520px at 90% -10%,#6A33BE 0%,transparent 60%),radial-gradient(700px 480px at -5% 110%,#8A3F12 0%,transparent 55%),linear-gradient(180deg,var(--night),var(--night2));color:var(--nink)}
.nh .wrap{padding-block:54px 40px}
.eye{font:500 12.5px var(--mono);letter-spacing:.09em;text-transform:uppercase;color:#C9A8FF}
.nh h1{font-size:clamp(38px,6vw,68px);line-height:.98;font-weight:900;letter-spacing:-.04em;margin-top:10px;max-width:15ch}
.nh h1 em{font-style:normal;background:linear-gradient(90deg,#C9A8FF,#FFB37A);-webkit-background-clip:text;background-clip:text;color:transparent}
.nh .lead{margin-top:16px;font-size:19px;color:var(--nmut);max-width:42em}
.nh .lead a{color:var(--nink)}
.main{padding-block:36px 72px}
.cols{display:grid;grid-template-columns:200px minmax(0,1fr);gap:40px;align-items:start}
.ind{margin:0;position:sticky;top:calc(env(safe-area-inset-top,0px) + 110px);display:grid;gap:4px;max-height:calc(100vh - 120px);overflow:auto}
.ind a{text-decoration:none;font-weight:700;font-size:15px;padding:6px 12px;border-radius:10px;color:var(--mut);display:flex;justify-content:space-between;gap:10px}
.ind a small{font:500 12px var(--mono);align-self:center}
.ind a:hover,.ind a.on{background:var(--alt);color:var(--ink)}
.rel{background:var(--sf);border:1px solid var(--line);border-radius:22px;padding:26px 28px;margin-bottom:22px;overflow-wrap:anywhere}
.rel header{display:flex;align-items:baseline;gap:14px;flex-wrap:wrap;margin-bottom:12px}
.rel h2{font-size:30px;font-weight:900;letter-spacing:-.03em}
.rel time{font:500 13px var(--mono);color:var(--mut)}
.rel .nuova{font:800 11px var(--mono);letter-spacing:.06em;text-transform:uppercase;background:var(--brand);color:var(--brand-ink);border-radius:6px;padding:3px 8px}
.rel p{margin:10px 0}
.rel ul{margin:10px 0;padding-left:22px;display:grid;gap:8px}
.rel code{font:500 .92em var(--mono);background:var(--alt);padding:1px 6px;border-radius:6px}
.rel a{color:var(--brand)}
.rel .svs{margin:16px 0;padding:16px 18px;background:#FFF3CC;color:var(--labs-ink);border-radius:14px;border-left:5px solid var(--labs)}
.rel .svs a{display:inline-block;font-weight:800;color:inherit;text-underline-offset:.2em}
.rel footer{background:none;padding:0;margin-top:14px;font-size:14.5px;color:var(--mut)}
.rel footer a{color:var(--brand)}
.vuoto{color:var(--mut);padding:20px 0}
@media (max-width:860px){
 .main{padding-top:24px}
 .cols{grid-template-columns:minmax(0,1fr);gap:22px}
 .ind{position:static;display:flex;flex-wrap:nowrap;max-height:none;overflow-x:auto}
 .ind a small,.picker:not([hidden])+.ind{display:none}
 .picker:not([hidden]){display:flex;align-items:center;gap:12px;font-weight:700}
 .picker select,.picker button{min-height:44px;font:700 16px var(--f);border-radius:12px}
 .picker select{flex:1;min-width:0;background:var(--sf);color:var(--ink);border:1px solid var(--mut);padding:0 12px}
 .picker button{border:0;background:var(--brand);color:var(--brand-ink);padding:0 20px;cursor:pointer}
}
@media (min-width:861px){.picker{display:none}}
@media (max-width:520px){nav a{padding:6px 9px;font-size:14px}.rel{padding:20px 18px}}
"""

TESTI = {
    "it": dict(
        scegli="Versione", vai="Vai", sezioni="Sezioni", svs="Prima di condividere un file SVS o uno ZIP di consulto, verifica anche le etichette e le scritte impresse nell’immagine. Possono contenere identificativi anche dopo la rimozione dei metadati.", labs="Vai a Cedro 4 Labs",
        lang="it", pref="", altro_href="en/novita.html", altro_lang="en",
        title="Novità di Cedro: cosa cambia a ogni versione",
        desc="Le novità di ogni versione di Cedro, dalla più recente alla più vecchia: cosa è cambiato, cosa è stato corretto, cosa si può fare in più.",
        og_loc="it_IT", canon="https://cedrolabs.app/novita.html", eye="Novità",
        h1="Cosa c'è di <em>nuovo.</em>",
        lead='Novità e correzioni, a partire dalla versione più recente. Trovi i file e le note complete nella <a href="https://github.com/realfulvio/cedro/releases">pagina delle release</a>.',
        nuova="Ultima", vuoto="Le novità non si leggono in questo momento. Le trovi nella pagina delle release su GitHub.",
        scarica="Scarica questa versione", mesi=MESI_IT, aria_ind="Versioni",
        nav=[("index.html#cosa-fa", "Cosa fa"), ("formati.html", "Formati"), ("novita.html", "Novità"), ("index.html#labs", "Cedro 4 Labs"), ("index.html#domande", "Domande")],
        scarica_cta="Scarica", foot="Cedro · gratis e open source, licenza MIT", tutte="Tutte le versioni", segnala="Segnala un problema", aria_lang="Lingua"),
    "en": dict(
        scegli="Version", vai="Go", sezioni="Sections", svs="If you made anonymised SVS copies or consultation ZIPs with earlier versions, recreate them from the originals using Cedro 0.73.1 or later. Check labels and text embedded in the image before sharing.", labs="Go to Cedro 4 Labs",
        lang="en", pref="../", altro_href="../novita.html", altro_lang="it",
        title="What's new in Cedro: changes in every version",
        desc="What changed in every version of Cedro, newest first: new features, fixes and improvements.",
        og_loc="en_US", canon="https://cedrolabs.app/en/novita.html", eye="What's new",
        h1="What's <em>new.</em>",
        lead='Changes and fixes, newest first. Some notes are only available in Italian. See the full history on the <a href="https://github.com/realfulvio/cedro/releases">releases page</a>.',
        nuova="Latest", vuoto="The notes cannot be read right now. You can find them on the releases page on GitHub.",
        scarica="Download this version", mesi=MESI_EN, aria_ind="Versions",
        nav=[("index.html#cosa-fa", "Features"), ("formati.html", "Formats"), ("novita.html", "What's new"), ("index.html#labs", "Cedro 4 Labs"), ("index.html#domande", "FAQ")],
        scarica_cta="Download", foot="Cedro · free and open source, MIT licence", tutte="All releases", segnala="Report a problem", aria_lang="Language"),
}


def data(r, mesi, lingua):
    d = datetime.fromisoformat(r["published_at"].replace("Z", "+00:00")).astimezone(ZoneInfo("Europe/Rome"))
    return f"{d.day} {mesi[d.month - 1]} {d.year}" if lingua == "it" else f"{mesi[d.month - 1]} {d.day}, {d.year}"


def pagina(t, stile, versioni):
    lingua, p = t["lang"], t["pref"]
    stile = stile.replace("url(fonts/", f"url({p}fonts/")
    nav = "".join(f'<a href="{h}"' + (' aria-current="page"' if h == "novita.html" else "") + (' class="nl"' if "labs" in h else "") + f">{n}</a>" for h, n in t["nav"])
    nav += f'<a class="cta" href="index.html#scarica">{t["scarica_cta"]}</a>'
    if versioni:
        indice = "".join(f'<a href="#v{v}">{v}<small>{d}</small></a>' for v, d, _ in versioni)
        schede = []
        for i, (v, d, corpo) in enumerate(versioni):
            nuova = f'<span class="nuova">{t["nuova"]}</span>' if i == 0 else ""
            if v == "0.73.1":
                corpo = f'<p class="svs">{t["svs"]} <a href="index.html#copie-svs">{t["labs"]}</a></p>\n' + corpo
            schede.append(
                f'<article class="rel" id="v{v}"><header><h2>{v}</h2><time>{d}</time>{nuova}</header>\n{corpo}\n'
                f'<footer><a href="https://github.com/{REPO}/releases/tag/v{v}">{t["scarica"]}</a></footer></article>')
        selettore = (f'<form hidden class="picker"><label for="versione">{t["scegli"]}</label>'
                     f'<select id="versione"></select><button type="submit">{t["vai"]}</button></form>')
        corpo = f'<div class="cols">{selettore}<nav class="ind" aria-label="{t["aria_ind"]}">{indice}</nav><div>{"".join(schede)}</div></div>'
    else:
        corpo = f'<p class="vuoto">{t["vuoto"]}</p>'
    altro = f'{t["altro_href"]}'
    link_lang = (
        f'<a data-l="it" href="{"novita.html" if lingua == "it" else "../novita.html"}" hreflang="it" lang="it"' + (' aria-current="true"' if lingua == "it" else "") + ">IT</a>"
        f'<a data-l="en" href="{"en/novita.html" if lingua == "it" else "novita.html"}" hreflang="en" lang="en"' + (' aria-current="true"' if lingua == "en" else "") + ">EN</a>")
    it_url, en_url = "https://cedrolabs.app/novita.html", "https://cedrolabs.app/en/novita.html"
    return f"""<!doctype html>
<html lang="{lingua}"{' data-static="en"' if lingua == "en" else ""}><head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover">
<script src="/lang.js"></script>
<title>{html.escape(t["title"])}</title>
<meta name="description" content="{html.escape(t["desc"])}">
<meta name="google-site-verification" content="m7KlMO2mfHg1bHYOI0Z-ShSS7c2fN3vjTTrcR50YZg0">
<meta name="msvalidate.01" content="EA6890E448EF877F25E3D52B80281DFC">
<meta name="robots" content="index,follow,max-image-preview:large">
<meta name="theme-color" content="#1B1325">
<link rel="canonical" href="{t["canon"]}">
<link rel="alternate" hreflang="it" href="{it_url}">
<link rel="alternate" hreflang="en" href="{en_url}">
<link rel="alternate" hreflang="x-default" href="{it_url}">
<link rel="icon" type="image/svg+xml" href="{p}img/icona.svg">
<link rel="icon" type="image/png" sizes="48x48" href="{p}img/favicon-48.png">
<link rel="apple-touch-icon" href="{p}img/apple-touch-icon.png">
<meta property="og:site_name" content="Cedro">
<meta property="og:type" content="website">
<meta property="og:locale" content="{t["og_loc"]}">
<meta property="og:url" content="{t["canon"]}">
<meta property="og:title" content="{html.escape(t["title"])}">
<meta property="og:description" content="{html.escape(t["desc"])}">
<meta property="og:image" content="https://cedrolabs.app/img/og.png">
<meta name="twitter:card" content="summary_large_image">
<style>
{stile}{CSS}</style>
</head>
<body>
<header class="top"><div class="wrap">
  <a class="logo" href="index.html"><img src="{p}img/icona-96.png" alt="" width="32" height="32">Cedro</a>
  <nav aria-label="{t["sezioni"]}">{nav}</nav>
  <div class="lang" role="group" aria-label="{t["aria_lang"]}">{link_lang}</div>
</div></header>
<main>
<section class="nh"><div class="wrap">
  <div class="eye">{t["eye"]}</div>
  <h1>{t["h1"]}</h1>
  <p class="lead">{t["lead"]}</p>
</div></section>
<div class="wrap main">{corpo}</div>
</main>
<footer><div class="wrap"><span>{t["foot"]}</span><span><a href="https://github.com/realfulvio/cedro">GitHub</a> · <a href="https://github.com/{REPO}/releases">{t["tutte"]}</a> · <a href="https://github.com/{REPO}/issues">{t["segnala"]}</a></span></div></footer>
<script>
(function(){{var a=[].slice.call(document.querySelectorAll('.ind a'));if(!a.length)return;
var select=document.getElementById('versione');
a.forEach(function(link){{select.add(new Option(link.firstChild.textContent,link.hash))}});
function sync(){{select.value=location.hash;if(select.selectedIndex<0)select.selectedIndex=0}}
sync();window.addEventListener('hashchange',sync);
select.form.addEventListener('submit',function(e){{
  e.preventDefault();
  var article=document.getElementById(select.value.slice(1));
  location.hash=select.value;
  article.tabIndex=-1;
  article.focus({{preventScroll:true}});
  article.scrollIntoView();
}});
select.form.hidden=false;
if(!('IntersectionObserver' in window))return;
var o=new IntersectionObserver(function(e){{e.forEach(function(x){{if(x.isIntersecting){{a.forEach(function(l){{l.classList.toggle('on',l.getAttribute('href')==='#'+x.target.id)}})}}}})}},{{rootMargin:'-20% 0px -70% 0px'}});
document.querySelectorAll('.rel').forEach(function(s){{o.observe(s)}})}})();
</script>
</body>
</html>
"""


def main():
    cartella = sys.argv[1]
    try:
        tutte = carica(sys.argv[2] if len(sys.argv) > 2 else None)
    except Exception as e:  # rete o permessi: restano le pagine che ci sono
        print("release non lette, pagine invariate:", e)
        return
    rel = [r for r in tutte if not r.get("draft") and re.fullmatch(r"v\d+\.\d+\.\d+", r.get("tag_name", ""))]
    rel.sort(key=lambda r: vers(r["tag_name"]), reverse=True)
    sorgente = open(os.path.join(cartella, "formati.html"), encoding="utf-8").read()
    stile = sorgente[sorgente.index("<style>") + len("<style>"):sorgente.index("/* Layout")]
    for lingua in ("it", "en"):
        t = TESTI[lingua]
        versioni = []
        for r in rel:
            testo = novita(r.get("body"))
            if testo:
                tag = r["tag_name"]
                corpo = markdown(testo)
                if lingua == "en":
                    corpo = markdown(NOTE_EN[tag]) if tag in NOTE_EN else f'<div lang="it">{corpo}</div>'
                versioni.append((tag[1:], data(r, t["mesi"], lingua), corpo))
        dest = os.path.join(cartella, "novita.html" if lingua == "it" else os.path.join("en", "novita.html"))
        os.makedirs(os.path.dirname(dest), exist_ok=True)
        open(dest, "w", encoding="utf-8").write(pagina(t, stile, versioni))
        print(f"{dest}: {len(versioni)} versioni")


main()
