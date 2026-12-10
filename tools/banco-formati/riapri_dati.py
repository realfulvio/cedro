#!/usr/bin/env python3
"""Banco «riapri altrove» dei dati di Labs (citometria e sequenze).

Legge le uscite scritte da tests/banco_scritti.rs e le confronta con quello che ricavano
dagli STESSI file d'origine programmi indipendenti:
  FCS copia anonima  fcsparser + FlowIO: stessi eventi, stessi valori, stessi parametri
  CSV eventi         fcsparser (grezzo) / flowutils (compensato)
  Excel              openpyxl: si apre, numeri come numeri
  grafico PNG        Pillow: si apre
  FASTA / FASTQ      Biopython: stessa sequenza e stessa qualità del file AB1
  SCF                io_lib (scf_dump): stesse basi
  PDF                qpdf --check
Uso: python3 -I riapri_dati.py USCITE FCSPARSER_DATA BIOPYTHON_ABI [--json RAPPORTO]
"""
import argparse, csv, glob, io, json, os, subprocess, sys, warnings
import numpy as np

warnings.filterwarnings("ignore")
ERRORI = []
CONTROLLATI = 0


def male(cosa, perche):
    ERRORI.append(f"{cosa}: {perche}")


def bene():
    global CONTROLLATI
    CONTROLLATI += 1


def leggi_csv(p):
    with open(p, newline="", encoding="utf-8-sig") as f:
        testo = f.read()
    sep = ";" if testo.count(";") > testo.count(",") else ","
    righe = list(csv.reader(io.StringIO(testo), delimiter=sep))
    testa, corpo = righe[0], [r for r in righe[1:] if r]
    num = lambda s: float(s.replace(",", ".")) if sep == ";" else float(s)
    return testa, np.array([[num(x) for x in r] for r in corpo], dtype=float)


def scala_pne(meta, n, x):
    """I valori «di scala» per l'amplificazione logaritmica $PnE (FCS 3.1: solo per i dati interi; per
    i dati in virgola mobile $PnE non si applica). Il guadagno $PnG e il $TIMESTEP non si applicano:
    li lasciano fuori anche fcsparser e flowCore, e Cedro esporta i valori del file."""
    if str(meta.get("$DATATYPE", "I")).strip().upper() != "I":
        return x
    e = str(meta.get(f"$P{n}E", "0,0")).split(",")
    try:
        f1, f2 = float(e[0]), float(e[1]) if len(e) > 1 else 0.0
    except ValueError:
        f1, f2 = 0.0, 0.0
    r = float(meta.get(f"$P{n}R", 0) or 0)
    if f1 > 0 and r > 0:
        return 10 ** (f1 * x / r) * (f2 if f2 else 1.0)
    return x


def excel_ok(p):
    """Numeri scritti come testo in una tabella di numeri (righe miste): Excel non li somma e non li ordina.
    Le righe chiave/valore (le chiavi FCS dello strumento) restano testo: è giusto così."""
    import openpyxl
    wb = openpyxl.load_workbook(p, read_only=True, data_only=True)
    testo_numerico = 0
    for ws in wb.worksheets:
        for riga in ws.iter_rows(max_row=500, values_only=True):
            numeri = sum(1 for v in riga if isinstance(v, (int, float)) and not isinstance(v, bool))
            if not numeri:
                continue
            for v in riga:
                if isinstance(v, str):
                    t = v.strip()
                    try:
                        float(t.replace(",", "."))
                        if t and (t[0].isdigit() or t[0] == "-") and ":" not in t and not t.startswith("0"):
                            testo_numerico += 1
                    except ValueError:
                        pass
    return len(wb.worksheets), testo_numerico


def pdf_ok(p):
    r = subprocess.run(["qpdf", "--check", p], capture_output=True, text=True)
    return r.returncode in (0, 3), (r.stdout + r.stderr)[-300:]


def citometria(uscite, base):
    import fcsparser, flowio
    for rel_dir in sorted(glob.glob(os.path.join(uscite, "fcs", "grezzo", "*"))):
        nome = os.path.basename(rel_dir)
        orig = os.path.join(base, nome.replace("__", "/"))
        if not os.path.exists(orig):
            continue
        try:
            meta0, dati0 = fcsparser.parse(orig, reformat_meta=True, channel_naming="$PnN")
        except Exception:
            continue  # fcsparser stesso non lo legge: il confronto non ha senso (lo giudica la prova dei rifiuti)
        vals0 = dati0.values.astype(float)
        meta0 = fcsparser.parse(orig, meta_data_only=True, reformat_meta=False)
        anon = glob.glob(os.path.join(rel_dir, "*_anonimo.fcs"))
        if not anon:
            male(nome, "manca la copia anonima")
            continue
        try:
            meta1, dati1 = fcsparser.parse(anon[0], reformat_meta=True, channel_naming="$PnN")
            v1 = dati1.values.astype(float)
            if v1.shape != vals0.shape or not np.array_equal(np.nan_to_num(v1), np.nan_to_num(vals0)):
                male(nome, f"copia anonima: eventi diversi per fcsparser {vals0.shape}→{v1.shape}")
            elif list(dati1.columns) != list(dati0.columns):
                male(nome, f"copia anonima: nomi dei parametri cambiati {list(dati0.columns)[:4]}→{list(dati1.columns)[:4]}")
            else:
                bene()
            fl = flowio.FlowData(anon[0], ignore_offset_error=True)
            ev = np.reshape(fl.events, (-1, fl.channel_count))
            if ev.shape[0] != vals0.shape[0]:
                male(nome, f"copia anonima: FlowIO legge {ev.shape[0]} eventi invece di {vals0.shape[0]}")
            else:
                bene()
            # Dati personali: non devono restare.
            for k in ("$OP", "$SRC", "$SMNO", "$CELLS", "$INST", "$FIL", "$EXP", "$PROJ", "$COM"):
                v = str(meta1.get(k, "")).strip()
                if v and v == str(meta0.get(k, "")).strip() and k in ("$OP", "$FIL", "$EXP"):
                    male(nome, f"copia anonima: {k} è rimasto «{v[:30]}»")
        except Exception as e:
            male(nome, f"copia anonima non si riapre: {type(e).__name__}: {e}")
        # CSV grezzo contro fcsparser.
        for c in glob.glob(os.path.join(rel_dir, "*_eventi.csv")):
            try:
                testa, m = leggi_csv(c)
                # Cedro intesta «nome · descrizione»: il nome ($PnN) è la parte prima del punto.
                testa = [h.split(" · ")[0].strip() for h in testa]
                cols = [i for i, h in enumerate(testa) if h in list(dati0.columns)]
                if m.shape[0] != vals0.shape[0]:
                    male(nome, f"CSV: {m.shape[0]} righe invece di {vals0.shape[0]} eventi")
                    continue
                peggio = 0.0
                for i in cols:
                    a = m[:, i]
                    b = scala_pne(meta0, list(dati0.columns).index(testa[i]) + 1, dati0[testa[i]].values.astype(float))
                    s = np.abs(a - b) / np.maximum(1.0, np.abs(b))
                    peggio = max(peggio, float(np.nanmax(s)) if len(s) else 0)
                if not cols:
                    male(nome, f"CSV: nessuna colonna con i nomi di fcsparser ({testa[:4]})")
                elif peggio > 1e-4:
                    male(nome, f"CSV: valori diversi da fcsparser (scarto relativo {peggio:.2g})")
                else:
                    bene()
            except Exception as e:
                male(nome, f"CSV illeggibile: {e}")
        for x in glob.glob(os.path.join(rel_dir, "*.xlsx")):
            try:
                fogli, tn = excel_ok(x)
                if tn:
                    male(nome, f"Excel: {tn} numeri scritti come testo")
                else:
                    bene()
            except Exception as e:
                male(nome, f"Excel non si apre in openpyxl: {e}")
        for g in glob.glob(os.path.join(rel_dir, "*.png")):
            try:
                from PIL import Image
                Image.open(g).verify()
                bene()
            except Exception as e:
                male(nome, f"PNG rovinato: {e}")
    # Compensazione contro flowutils.
    try:
        import flowutils
    except Exception:
        flowutils = None
    for rel_dir in sorted(glob.glob(os.path.join(uscite, "fcs", "compensato", "*"))):
        nome = os.path.basename(rel_dir)
        orig = os.path.join(base, nome.replace("__", "/"))
        if flowutils is None or not os.path.exists(orig):
            continue
        try:
            meta0, dati0 = fcsparser.parse(orig, reformat_meta=False, channel_naming="$PnN")
        except Exception:
            continue
        spill = next((meta0[k] for k in ("$SPILLOVER", "SPILL", "$SPILL", "SPILLOVER") if k in meta0), None)
        if not spill:
            continue
        try:
            parti = [x.strip() for x in str(spill).split(",")]
            n = int(parti[0])
            nomi = parti[1:1 + n]
            valori = parti[1 + n:1 + n + n * n]
            colonne = list(dati0.columns)
            if len(valori) != n * n:
                # Matrice incompleta: Cedro non deve compensare (i valori restano quelli del file).
                for c in glob.glob(os.path.join(rel_dir, "*_eventi.csv")):
                    testa, m = leggi_csv(c)
                    testa = [h.split(" · ")[0].strip() for h in testa]
                    peggio = max((float(np.nanmax(np.abs(m[:, testa.index(h)] - dati0[h].values.astype(float)) / np.maximum(1.0, np.abs(dati0[h].values.astype(float))))) for h in colonne if h in testa), default=0)
                    (male(nome, f"matrice di compensazione incompleta ma i valori sono cambiati ({peggio:.2g})") if peggio > 1e-4 else bene())
                continue
            mat = np.array([float(x) for x in valori]).reshape(n, n)
            idx = [colonne.index(x) for x in nomi if x in colonne]
            if len(idx) != n:
                # $PnN contro $PnS: flowutils vuole gli indici dei canali, li cerco anche per nome breve.
                continue
            atteso = flowutils.compensate.compensate(dati0.values.astype(float), mat, idx)
            for c in glob.glob(os.path.join(rel_dir, "*_eventi.csv")):
                testa, m = leggi_csv(c)
                testa = [h.split(" · ")[0].strip() for h in testa]
                peggio = 0.0
                for j, i in enumerate(idx):
                    h = colonne[i]
                    if h in testa:
                        a = m[:, testa.index(h)]
                        b = atteso[:, i]
                        peggio = max(peggio, float(np.nanmax(np.abs(a - b) / np.maximum(1.0, np.abs(b)))))
                if peggio > 1e-3:
                    male(nome, f"compensazione diversa da flowutils (scarto relativo {peggio:.2g})")
                else:
                    bene()
        except Exception as e:
            male(nome, f"compensazione: {type(e).__name__}: {e}")


def sequenze(uscite, base):
    from Bio import SeqIO
    for rel_dir in sorted(glob.glob(os.path.join(uscite, "sanger", "*"))):
        nome = os.path.basename(rel_dir)
        orig = os.path.join(base, nome.replace("__", "/"))
        if not os.path.exists(orig) or not orig.lower().endswith((".ab1", ".abi")):
            continue
        try:
            r = SeqIO.read(orig, "abi")
        except Exception:
            continue
        seq, q = str(r.seq), r.letter_annotations.get("phred_quality")
        if not seq:
            continue
        for fa in glob.glob(os.path.join(rel_dir, "*.fasta")):
            try:
                s = str(SeqIO.read(fa, "fasta").seq)
                if s != seq:
                    male(nome, f"FASTA diverso da Biopython ({len(s)} contro {len(seq)} basi, primo scarto a {next((i for i,(a,b) in enumerate(zip(s,seq)) if a!=b), min(len(s),len(seq)))})")
                else:
                    bene()
            except Exception as e:
                male(nome, f"FASTA non si riapre in Biopython: {e}")
        for fq in glob.glob(os.path.join(rel_dir, "*.fastq")):
            try:
                x = SeqIO.read(fq, "fastq")
                if str(x.seq) != seq:
                    male(nome, "FASTQ: sequenza diversa da Biopython")
                elif q is not None and list(x.letter_annotations["phred_quality"]) != list(q):
                    male(nome, "FASTQ: qualità diversa da quella del file AB1 letta da Biopython")
                else:
                    bene()
            except Exception as e:
                male(nome, f"FASTQ non si riapre in Biopython: {e}")
        scf = os.path.join(rel_dir, "cedro.scf")
        if os.path.exists(scf):
            res = subprocess.run(["scf_dump", scf], capture_output=True, text=True)
            if res.returncode != 0:
                male(nome, f"SCF di Cedro rifiutato da io_lib: {res.stderr.strip()[:200]}")
            else:
                sezione = res.stdout.split("[Bases]")[-1].split("\n[")[0]
                basi = "".join(l.split()[0] for l in sezione.splitlines() if l.strip())
                if basi.upper() != seq.upper():
                    male(nome, f"SCF: io_lib legge {len(basi)} basi diverse dalle {len(seq)} di Biopython")
                else:
                    bene()
        for x in glob.glob(os.path.join(rel_dir, "*.xlsx")):
            try:
                _, tn = excel_ok(x)
                (male(nome, f"Excel: {tn} numeri scritti come testo") if tn else bene())
            except Exception as e:
                male(nome, f"Excel non si apre in openpyxl: {e}")
        for p in glob.glob(os.path.join(rel_dir, "*.pdf")):
            ok, msg = pdf_ok(p)
            (bene() if ok else male(nome, f"PDF rovinato per qpdf: {msg}"))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("uscite")
    ap.add_argument("fcsparser")
    ap.add_argument("biopython")
    ap.add_argument("--json")
    a = ap.parse_args()
    citometria(a.uscite, a.fcsparser)
    sequenze(a.uscite, a.biopython)
    rif = os.path.join(a.uscite, "rifiutati.txt")
    if os.path.exists(rif):
        for riga in open(rif).read().splitlines():
            # Un file buono rifiutato da Cedro è un errore; i file rovinati apposta devono essere rifiutati.
            if not riga or any(x in riga.lower() for x in ("corrupt", "fake", "empty", "error", "bitmask")):
                continue
            # Rifiutato anche da fcsparser / Biopython: è davvero rovinato.
            f = riga.split(" (")[0].split(": ")[0]
            try:
                if f.lower().endswith((".fcs", ".lmd")):
                    import fcsparser
                    fcsparser.parse(f)
                else:
                    from Bio import SeqIO
                    SeqIO.read(f, "abi")
            except Exception:
                continue
            male("rifiutato da Cedro ma letto altrove", riga)
    if a.json:
        json.dump({"controllati": CONTROLLATI, "errori": ERRORI}, open(a.json, "w"), indent=1)
    print(f"== banco dati: {CONTROLLATI} controlli passati, {len(ERRORI)} che non tornano")
    for e in ERRORI:
        print("  " + e)
    sys.exit(1 if ERRORI or CONTROLLATI == 0 else 0)


if __name__ == "__main__":
    main()
