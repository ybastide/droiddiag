#!/usr/bin/env python3
"""Écrit LICENCES-TIERCES.txt : licences des bibliothèques liées aux programmes.
À relancer après un changement de dépendances : python3 outils/licences.py"""
import json, pathlib, subprocess

racine = pathlib.Path(__file__).resolve().parent.parent
cargo = lambda *a: subprocess.run(["cargo", *a], cwd=racine, check=True, capture_output=True, text=True).stdout
utiles = set()
for cible in ("x86_64-unknown-linux-gnu", "x86_64-pc-windows-gnu", "aarch64-apple-darwin", "x86_64-apple-darwin"):
    for l in cargo("tree", "--target", cible, "-e", "normal", "--prefix", "none", "-f", "{p}").splitlines():
        if l.strip():
            utiles.add(tuple(l.split()[:2]))
textes, sans = {}, []
for p in sorted(json.loads(cargo("metadata", "--format-version", "1"))["packages"], key=lambda p: (p["name"], p["version"])):
    if p["source"] is None or (p["name"], "v" + p["version"]) not in utiles:
        continue
    nom = f'{p["name"]} {p["version"]} ({p["license"]})'
    d = pathlib.Path(p["manifest_path"]).parent
    f = [x for x in d.rglob("*") if x.is_file() and x.suffix.lower() in ("", ".txt", ".md")
         and (x.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE")) or x.parent.name == "fonts")]
    if not f:
        sans.append(f'{nom}  {p["repository"] or ""}')
    for x in sorted(f):
        t = x.read_text(encoding="utf-8", errors="replace").strip()
        textes.setdefault(t, []).append(nom if x.parent.name != "fonts" else f"{nom}, police {x.name}")
o = ["droiddiag : licences des éléments repris",
     "\nListe de paquets : Universal Android Debloater Next Generation, GPL-3.0 (texte : fichier LICENSE)",
     "https://github.com/Universal-Debloater-Alliance/universal-android-debloater-next-generation"]
if sans:
    o.append("\nBibliothèques livrées sans texte de licence dans leur archive (licence déclarée) :\n  " + "\n  ".join(sans))
for t, noms in textes.items():
    o.append("\n" + "=" * 78 + "\n" + "\n".join(dict.fromkeys(noms)) + "\n" + "-" * 78 + "\n" + t)
(racine / "LICENCES-TIERCES.txt").write_text("\n".join(o) + "\n", encoding="utf-8")
print(len(textes), "textes,", len(sans), "bibliothèques sans texte")
