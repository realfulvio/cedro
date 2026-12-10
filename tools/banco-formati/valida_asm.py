#!/usr/bin/env python3
"""I file Allotrope (ASM) scritti da Cedro contro gli schemi JSON UFFICIALI (copiati da allotropy):
ogni file deve essere valido per lo schema che dichiara nel suo «$asm.manifest».

Uso: python3 -I valida_asm.py CARTELLA_ASM CARTELLA_SCHEMI_ALLOTROPY [--json RAPPORTO]
"""
import argparse, glob, json, os, sys


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("asm")
    ap.add_argument("schemi")
    ap.add_argument("--json")
    a = ap.parse_args()
    from jsonschema import Draft202012Validator
    from referencing import Registry, Resource
    from referencing.jsonschema import DRAFT202012
    risorse = []
    for f in glob.glob(os.path.join(a.schemi, "**", "*.json"), recursive=True):
        d = json.load(open(f))
        if "$id" in d:
            risorse.append((d["$id"], Resource.from_contents(d, default_specification=DRAFT202012)))
    reg = Registry().with_resources(risorse)
    ids = dict(risorse)
    errori, ok, senza = [], 0, []
    for f in sorted(glob.glob(os.path.join(a.asm, "*.json"))):
        v = json.load(open(f))
        man = v.get("$asm.manifest", "")
        sid = man.replace("/manifests/", "/json-schemas/adm/").replace(".manifest", ".schema")
        if sid in ids:
            schema = ids[sid].contents
        else:
            # Alcuni schemi di allotropy (es. BENCHLING) dichiarano un $id diverso dal loro percorso:
            # si cerca il file per percorso, come fa allotropy.
            rel = man.split("/manifests/", 1)[-1].replace(".manifest", ".schema.json")
            pf = os.path.join(a.schemi, "adm", rel)
            if not os.path.exists(pf):
                senza.append(f"{os.path.basename(f)}: {man}")
                continue
            schema = json.load(open(pf))
        val = Draft202012Validator(schema, registry=reg)
        e = sorted(val.iter_errors(v), key=lambda e: list(e.absolute_path))
        if e:
            errori.append(f"{os.path.basename(f)}: {len(e)} errori di schema, il primo in /{'/'.join(map(str, e[0].absolute_path))}: {e[0].message[:200]}")
        else:
            ok += 1
    if a.json:
        json.dump({"validi": ok, "errori": errori, "schema_non_trovato": senza}, open(a.json, "w"), indent=1)
    print(f"== Allotrope: {ok} file validi per lo schema ufficiale, {len(errori)} non validi, {len(senza)} con uno schema che allotropy non ha")
    for x in errori + [f"schema non trovato: {s}" for s in senza]:
        print("  " + x)
    sys.exit(1 if errori or senza or not ok else 0)


if __name__ == "__main__":
    main()
