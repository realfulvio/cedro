<p align="right">🇬🇧 English · <a href="README.md">🇮🇹 Italiano</a></p>

<p align="center">
  <img src="docs/v4/hero-en.webp" alt="Cedro: every file, in the format you need. Windows and Linux">
</p>

<p align="center">
  <a href="https://github.com/realfulvio/cedro/releases/latest"><img alt="Latest version" src="https://img.shields.io/github/v/release/realfulvio/cedro?color=6B3FC4&label=version&style=for-the-badge"></a>
  <img alt="Windows 10 and 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-1C1626?style=for-the-badge">
  <img alt="Linux Wayland" src="https://img.shields.io/badge/Linux-KDE%20%7C%20GNOME-1C1626?style=for-the-badge">
  <a href="#cedro-4-labs-beta"><img alt="Cedro 4 Labs: beta" src="https://img.shields.io/badge/Cedro%204%20Labs-beta-F2B631?style=for-the-badge"></a>
  <a href="https://github.com/realfulvio/cedro/releases/latest"><img alt="Scanned with VirusTotal" src="https://img.shields.io/badge/scanned%20with-VirusTotal-1C1626?style=for-the-badge"></a>
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-1C1626?style=for-the-badge"></a>
</p>

<p align="center">
  <b>🌐 Official website: <a href="https://cedrolabs.app/en/">cedrolabs.app</a></b>
  &nbsp;·&nbsp; <a href="https://cedrolabs.app/en/novita.html">What's new</a>
  &nbsp;·&nbsp; <a href="https://cedrolabs.app/en/formati.html">Which file do you have?</a>
</p>

<p align="center">
  <a href="#download-and-install"><b>⬇ Download</b></a>
  &nbsp;·&nbsp; <a href="#how-to-use-it">How to use it</a>
  &nbsp;·&nbsp; <a href="#whats-new-in-the-latest-versions">What's new</a>
  &nbsp;·&nbsp; <a href="#what-it-converts">Formats</a>
  &nbsp;·&nbsp; <a href="#more-than-conversion">Tools</a>
  &nbsp;·&nbsp; <a href="#transcription-and-summary">Transcription</a>
  &nbsp;·&nbsp; <a href="#cedro-4-labs-beta">Cedro 4 Labs</a>
  &nbsp;·&nbsp; <a href="#all-releases">Releases</a>
  &nbsp;·&nbsp; <a href="#faq">FAQ</a>
</p>

## What is it

**Cedro is a program in its own right: a one-of-a-kind, independent project.** It is not a copy of a converter and does not depend on online services or other programs: it is written from scratch, entirely in **Rust**, with its own engine for images, PDFs, documents, audio and video. The code is open and the interface comes in English and Italian (it follows your system language).

One window, many activities: **change the format** of photos, audio, video and documents; **work on PDFs** (merge, split, compress, turn into Word or Excel, scans too with OCR; **edit** the text, reorder pages, highlight, fill in forms and really black out text); **transcribe meetings**, recognise **who is speaking** and write the **summary**; **download video and audio** from the web (direct links, HLS and DASH too); **sign** with a USB token or smart card (CNS) and verify signed files. The file stays at the centre, every command is in view, and the new copy shows up next to the original, which is never touched.

Everything happens **on your own computer**: your files are never uploaded anywhere.

Are you a biotech, veterinary or research lab? There is also **[Cedro 4 Labs](#cedro-4-labs-beta)**, now in beta, which also reads lab instrument exports.

👉 **Official website with news and a format guide: [cedrolabs.app](https://cedrolabs.app/en/)**

## What's new in the latest versions

From 0.56 to **0.63** (20–30 November 2026):

- **0.63.0, PDF editor with pages, OCR and text, and a new logo.** Organise, insert (scanner too), extract, split, merge and crop pages; OCR flags uncertain words to review and straightens scans; text is selected by dragging and characters can be replaced. New logo and icons.
- **0.62.0, much faster downloads.** Models and components arrive in chunks over eight connections with resume (a 487 MB model from 70 to 10 seconds), with fallback servers and SHA-256 checks. **Web video** downloads direct file links, HLS and DASH by itself, without yt-dlp.
- **0.61.0, tidier Cedro 4 Labs.** "Sample" field always in view, queued files in a list with checkboxes like in File Explorer, status bar at the bottom.
- **0.60.0 and 0.60.1, Cedro 4 Labs reads lab instruments.** 34 formats (plate readers, qPCR, spectrophotometers, cell counters, multiplex): drop the export and see the plate with the real values, well roles, clean Excel or Allotrope.
- **0.59.0, "Edit" in the PDF tab.** Rewrite and add text, highlight, notes, stamps, shapes, images, fill in and create form fields and really black out text; a copy is always saved.
- **0.58.1, starts on a freshly installed Windows too.** The Visual C++ runtime is built in: no more "VCRUNTIME140.dll not found".
- **0.57.0 and 0.58.0, dictated technical terms come out right.** About 2000 veterinary, pathology and lab terms corrected after transcription.
- **0.56.0, much more accurate transcription.** Speech detector (no repeated phrases or invented words on silences) and every level goes up a notch: Fast = large-v3-turbo, Good = large-v3, Best = large-v3 with a wider search.

Details for each version are in the [log](docs/RILASCI.md) (Italian) and on the [website](https://cedrolabs.app/en/novita.html).

## What it looks like

<p align="center">
  <img src="docs/v4/converti-en.webp" width="49%" alt="Cedro, Convert page: the big file in the middle and every format on the right">
  <img src="docs/v4/pdf-en.webp" width="49%" alt="Cedro, PDF page: page preview and the things you can do">
</p>
<p align="center">
  <img src="docs/v4/trascrivi-en.webp" width="49%" alt="Cedro, Transcribe page: three accuracy levels, progress and text">
  <img src="docs/v4/video-en.webp" width="49%" alt="Cedro, Web video page: paste the link, choose video or audio only">
</p>
<p align="center">
  <img src="docs/v4/firma-en.webp" width="49%" alt="Cedro, Sign page: sign with a token or CNS, open and verify">
  <img src="docs/v4/tinte-en.webp" width="49%" alt="Cedro's four tints: Cedro, Night, Forest and Paper">
</p>

*Settings › Appearance* offers **Cedro Melanzana, Cedro Notte, Cedro Bosco, Cedro Carta and Cedro for Labs**, with a **Simple** or **Full** view one click away. Preferences for retired themes migrate automatically to **Melanzana**, preserving quality, view and other settings. Some labels in the screenshots are still shown in Italian.

## Download and install

| Your device | What to download |
| --- | --- |
| **Windows 10 and 11** | [`Cedro-Setup-….exe`](https://github.com/realfulvio/cedro/releases/latest) |
| **Windows 10 and 11, portable** | [`Cedro-Portable-….-x64.zip`](https://github.com/realfulvio/cedro/releases/latest): extract and open `cedro.exe`, nothing to install; data and settings stay in the `Dati` folder next to the exe (x64 only) |
| **Linux** (Wayland with KDE Plasma or GNOME) | [`cedro-….-linux-x64.tar.gz`](https://github.com/realfulvio/cedro/releases/latest): extract it and run `./install.sh`, no admin rights needed |

**Windows:** double-click the installer (it installs for your user only, no administrator rights). The first time, Windows may say "Windows protected your PC", because the installer is not yet code-signed: click *More info*, then *Run anyway*. At the end of the setup leave **Launch Cedro** ticked: no window opens, an icon appears next to the clock.

**Linux:** Cedro stays in the notification area and writes the file manager menus by itself. On GNOME you need the AppIndicator extension to see the icon.

Current versions are for **Windows x64 and Linux x64**. After the first install it updates itself. To remove it: *Windows Settings, Apps, Cedro* (Linux: `./install.sh --uninstall`).

**Antivirus check:** every file of every release is automatically scanned on [VirusTotal](https://www.virustotal.com) with 70+ antivirus engines; the result, with a link to each file's report, is at the bottom of the [release](https://github.com/realfulvio/cedro/releases/latest) notes. Nobody can promise "zero viruses" forever, but you can check it yourself: compare the SHA-256 of your download with the one in the report.

## The right-click wheel

Besides the window, Cedro has the **wheel**: turn it on in *Settings › Wheel*.

1. Hold down a key.
2. **Right-click** a file: in File Explorer, on the desktop, in your file manager or in an Open/Save dialog.
3. Left-click the slice you want. Esc, or a click outside the wheel, cancels.

| Key | Wheel | What it does |
| --- | --- | --- |
| **Shift** | Conversion | Changes format: photos, documents, PDF, audio, video |
| **Ctrl** | Tools | Compress, scale, black and white, rotate, strip metadata, read text (OCR) |
| **Alt** | Actions | Duplicate, copy the path, create a ZIP |

The slices change with the file type. Not sure where to start? Open the **Guide** from the icon: six animated steps.

<p align="center">
  <img src="docs/v4/ruote-en.webp" width="760" alt="The Cedro wheel: conversions on a photo on the left, tools on the right">
</p>

## What it converts

| Type | Formats | With Shift |
| --- | --- | --- |
| Images | Aperio `.svs`, Hamamatsu `.ndpi`, 3DHistech `.mrxs` and Olympus `.vsi` slides as image and anonymised copy, DICOM (also anonymised, also from CD or USB with DICOMDIR), Zeiss CZI, ND2 and LIF, OME-TIFF, figure for a paper with a scale bar | Other slide formats (Leica, Philips) |
| Documents | DOCX, DOC, ODT, RTF | PDF |
| Text | TXT, MD, CSV, JSON, HTML, XML | other text, PDF |
| PDF | PDF | JPG, **editable Word** |
| Audio | WAV, MP3, OGG, **Opus**, M4A, AAC, FLAC, AIFF, CAF | WAV, MP3; the panel adds FLAC, Opus, AIFF |
| Video | MP4, WebM, MOV, MKV, AVI | MP4 |
| Archives | ZIP | photos to WebP/JPEG/PNG, audio to MP3/WAV, documents to PDF: converts the files inside the ZIP and rebuilds it |

**PDF to Word:** real heading styles, paragraphs, real tables (cells, shading, borders, header row repeated across pages), bulleted and numbered lists, multi-column text and graphics kept in place, editable like in a professional editor. Scans are read with OCR.
**Phone photos:** automatically straightened.
**Files are recognised by content:** a WebP photo named ".jpg" still converts. **Output names from a template** (`%name%_%date%`) in the Conversions panel.

## More than conversion

**Conversions.** Open the panel from the icon menu: drag in files, even of different types, choose format, tools, quality and destination, and press the button at the bottom. Each category has its own options: photos (size, straighten, white background), documents (page size, embedded fonts, bookmarks, PDF/A-1b validated with veraPDF, password), PDF (OCR, tables, columns, pages like `1-3,5`, resolution), text, audio (kbps, channels, volume, trimming, tags) and video (resolution, fps, no audio, web-optimised). If the output name already exists: add `-2`, replace, skip or ask every time.

**PDF editor.** From the PDF tab, "Edit": rewrite and add text, highlight, underline, notes, stamps, shapes and images, fill in and create form fields, **really black out text** (it disappears from the file). You can also organise pages (insert, scanner included, extract, split, merge, crop) and OCR flags uncertain words to review. It always saves a "…-modificato.pdf" copy, never over the original.

**Web video.** Paste the link: sites go through yt-dlp, while direct links to audio or video files, HLS (.m3u8) and DASH (.mpd) are downloaded by Cedro itself, eight pieces at a time.

### Transcription and summary

**Transcription.** From audio and video to a Word document, plain text or subtitles, in Italian and locally (whisper.cpp). It picks the right build for your processor and uses the graphics card through Vulkan when there is one. Three accuracy levels based on large-v3 (Fast, Good, Best), a speech detector that avoids repeated phrases and invented words on silences, technical-term correction (about 2000 veterinary and lab entries) and a progress bar with the time left.

**Who speaks.** It recognises the speakers and colours them; give each voice a name in the "Who's speaking" tab and it applies to the whole document.

**AI summary.** With one click a small Italian-language model (llama.cpp, Qwen3.5-4B) writes the summary and "who said what". It loads only when you ask and then shuts down. Doubtful figures and votes are flagged *to check*.

External components such as yt-dlp, deno, ffmpeg and the transcription engine are downloaded on first use (in chunks, over eight connections, with resume) and **update themselves**; licences are listed in *About*.

## Cedro 4 Labs (beta)

<p align="center">
  <img src="docs/v4/labs-en.webp" width="900" alt="Cedro 4 Labs: the paged window with the lab activities">
</p>

**Cedro 4 Labs** is the Cedro look designed for biotech, veterinary and research labs, and their office: six activities instead of file types ("Save images and slides", "Remove names", "Prepare a figure", "Convert data and plates", "Sign and send reports", "Transcribe and summarise"), plus the usual pages. Since 0.61 the window is the familiar one, tidier: "Sample" field at the top, queued files in a list with checkboxes, status bar at the bottom. Choose it in the installer or in *Settings › Appearance*.

> ⚠️ **It is in beta: some features are still missing and others need polish.** If you use it in a lab, check the results and tell us what looks wrong.

| | Already there | Still missing |
| --- | --- | --- |
| Images | Aperio `.svs`, Hamamatsu `.ndpi`, 3DHistech `.mrxs` and Olympus `.vsi` slides as image and anonymised copy, DICOM (also anonymised, also from CD or USB with DICOMDIR), Zeiss CZI, ND2 and LIF, OME-TIFF, figure for a paper with a scale bar | Other slide formats (Leica, Philips) |
| Data | CSV/TSV ↔ Excel with the colour plate map, **exports from 34 instrument formats** (plate readers, qPCR and digital PCR, spectrophotometers, cell counters, multiplex) with well roles and Excel, CSV or Allotrope output, data package with SHA-256 fingerprints (BagIt), job log in Excel | — |
| Privacy | Strips names, authors, GPS and hidden data from PDF, Office, photos and DICOM | More proprietary formats |
| Voice | Transcription with a veterinary glossary, summary, dictated reports already laid out (logo, case, species, sample) that stay "draft" until figures and key words are confirmed | — |

Everything stays on your computer, as in standard Cedro. If your lab misses a format or a feature, [open an issue](https://github.com/realfulvio/cedro/issues).

## All releases

Since 21 October 2026, **over 110 versions** have come out for Windows and Linux. The latest:

| Version | Date | What's new |
| --- | --- | --- |
| [0.63.0](https://github.com/realfulvio/cedro/releases/tag/v0.63.0) | 30/11 | PDF editor with pages, OCR and text; new logo |
| [0.62.0](https://github.com/realfulvio/cedro/releases/tag/v0.62.0) | 30/11 | Much faster downloads, HLS and DASH without yt-dlp |
| [0.61.0](https://github.com/realfulvio/cedro/releases/tag/v0.61.0) | 26/11 | Tidier Cedro 4 Labs: sample, file list, status bar |
| [0.60.1](https://github.com/realfulvio/cedro/releases/tag/v0.60.1) | 26/11 | Instrument reading fixes |
| [0.60.0](https://github.com/realfulvio/cedro/releases/tag/v0.60.0) | 25/11 | Cedro 4 Labs reads 34 lab instrument formats |
| [0.59.0](https://github.com/realfulvio/cedro/releases/tag/v0.59.0) | 24/11 | Edit PDFs inside Cedro |
| [0.58.1](https://github.com/realfulvio/cedro/releases/tag/v0.58.1) | 23/11 | Starts on a freshly installed Windows too |
| [0.58.0](https://github.com/realfulvio/cedro/releases/tag/v0.58.0) | 20/11 | Even more accurate report terms |
| [0.57.0](https://github.com/realfulvio/cedro/releases/tag/v0.57.0) | 20/11 | Dictated technical terms right far more often |
| [0.56.0](https://github.com/realfulvio/cedro/releases/tag/v0.56.0) | 20/11 | Much more accurate transcription (large-v3, speech detector) |
| [0.55.0](https://github.com/realfulvio/cedro/releases/tag/v0.55.0) | 19/11 | Faster and lighter |
| [0.49.0](https://github.com/realfulvio/cedro/releases/tag/v0.49.0) | 13/11 | Word, Excel and HEIC without Office |
| [0.47.0](https://github.com/realfulvio/cedro/releases/tag/v0.47.0) | 12/11 | Six languages |
| [0.44.0](https://github.com/realfulvio/cedro/releases/tag/v0.44.0) | 12/11 | New paged "Cedro" look with four tints |
| [0.43.0](https://github.com/realfulvio/cedro/releases/tag/v0.43.0) | 12/11 | Cedro 4 Labs with the paged window |
| [0.41.0](https://github.com/realfulvio/cedro/releases/tag/v0.41.0) | 12/11 | Portable version for Windows |
| [0.38.0](https://github.com/realfulvio/cedro/releases/tag/v0.38.0) | 10/11 | Signing with a USB token or smart card |
| [0.31.0](https://github.com/realfulvio/cedro/releases/tag/v0.31.0) | 03/11 | AI summary of meetings |
| [0.26.10](https://github.com/realfulvio/cedro/releases/tag/v0.26.10) | 29/10 | Merge and split PDFs |
| [0.22.0](https://github.com/realfulvio/cedro/releases/tag/v0.22.0) | 27/10 | English interface |
| [0.6.0](https://github.com/realfulvio/cedro/releases/tag/v0.6.0) | 21/10 | Cedro comes to Linux |
| [0.1.0](https://github.com/realfulvio/cedro/releases/tag/v0.1.0) | 21/10 | First version |

**[→ The full log, version by version](docs/RILASCI.md)** (in Italian) · [all releases on GitHub](https://github.com/realfulvio/cedro/releases)

## FAQ

**Does it change the original file?** No, it always makes a copy next to it.
**Does it need internet?** Only for updates and to download components the first time (and, of course, for YouTube and Web video).
**Why does Windows warn me?** The installer doesn't have the paid code signature yet. The code is open and you can inspect it here.
**What about Mac?** Not for now: Windows and Linux (Wayland).
**Where is the website?** [cedrolabs.app](https://cedrolabs.app/en/): news, format guide and downloads.

---

## For developers

<details>
<summary><b>Building, command line, security, licences</b></summary>

### Building

You need [Rust](https://rustup.rs).

```
cargo build --release
```

- **Windows:** Microsoft C++ build tools. For the installer you need [Inno Setup 6](https://jrsoftware.org/isinfo.php) and `pwsh installer\build.ps1` (with `-Arm64` for Windows on ARM; the ARM64 transcription engine is built with `trascrivi\build.ps1` on an ARM PC and also requires LLVM).
- **Linux:** a C compiler, `pkgconf` and the GTK 4 development packages. The first build also compiles OpenH264, FDK AAC and LAME. Run `cedro` once: it stays in the tray and writes the file menus. On GNOME the AppIndicator extension is needed for the icon.
  - Package: `installer/build-linux.sh` creates `dist/cedro-<version>-linux-x64.tar.gz` (program, licences and `install.sh`, which installs for the user without admin rights).
  - Transcription: the engine (whisper.cpp) is built separately with `trascrivi/build.sh`, one variant per processor type (`base`, `avx2`, `avxvnni`, `avx512`, `avx512vnni`) plus `vulkan` for the graphics card. You need cmake and clang (libopus is built in); for Vulkan the headers, `glslc` and the loader. The `cedro-trascrivi-<version>-linux-x64-<variant>` files go in the release: Cedro downloads them the first time you transcribe.

Settings live in `%APPDATA%\Cedro\config.txt` (Windows) and `~/.config/cedro/config.txt` (Linux).

### Command line

```
cedro convert foto.png webp
cedro tool foto.png compress --quality 70
cedro zip nota.txt
cedro update
cedro show --conversione foto.png   # Linux: opens the wheel
```

### Security

Open source (MIT), no packer or obfuscation, no network use beyond update checks. The mouse and keyboard hooks stay inside Cedro's own process and don't inject DLLs into other programs. The exe is not Authenticode-signed: SmartScreen warns the first time, but that is not a malware detection.

### Licences

Cedro is MIT. Some parts have their own licence: LAME (LGPL, MP3), the ocrs OCR model (CC BY-SA 4.0, sources in `models/FONTI.txt`), [oxideav-vp8](https://github.com/OxideAV/oxideav-vp8), [oxideav-vp9](https://github.com/OxideAV/oxideav-vp9) and [oxideav-webp](https://github.com/OxideAV/oxideav-webp) (MIT), OpenH264 (BSD-2) and FDK AAC (Fraunhofer licence). Cedro is a from-scratch implementation and uses no code, icons or text from other converters.

</details>

---

## Credits

Cedro is a project by **realhcok**, written from scratch in Rust: it uses no code, icons or text from other converters. Fonts [Figtree](https://github.com/erikdkennedy/figtree) and Titillium Web (SIL OFL), hcok logo and brand kit. Third-party licences are in [`LICENZE-DI-TERZE-PARTI.txt`](LICENZE-DI-TERZE-PARTI.txt) and in Cedro's *About* tab.

<p align="center">
  Powered by realhcok
</p>
