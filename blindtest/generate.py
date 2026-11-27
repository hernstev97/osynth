#!/usr/bin/env python3
"""Erzeugt das Blindtest-Material reproduzierbar.

1. Rendert mit stretch-lab alle Varianten (Lautheit angeglichen) nach blindtest/private/render/.
2. Mischt pro Aufgabe die Kandidaten mit festem Seed, vergibt Buchstaben A, B, C …
3. Kopiert die Dateien unter zufälligen Namen nach blindtest/audio/ (nur das liefert der Server aus).
4. Schreibt die Zuordnung nach blindtest/private/key.json (wird nie ausgeliefert).

Aufruf (aus dem Repo-Wurzelverzeichnis oder von überall):
    python3 blindtest/generate.py [--seed 20261127] [--skip-render]

Nur Python-Standardbibliothek. Voraussetzung: tools/fetch-third-party.sh und
tools/fetch-sounds.sh wurden einmal ausgeführt.
"""

import argparse
import datetime as dt
import hashlib
import json
import random
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
AUDIO = HERE / "audio"
PRIVATE = HERE / "private"
RENDER = PRIVATE / "render"


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--seed", type=int, default=20261127, help="Seed für Reihenfolge und Dateinamen")
    ap.add_argument("--skip-render", action="store_true", help="vorhandenes Rendering wiederverwenden")
    args = ap.parse_args()

    for need in [ROOT / "third_party/bungee", ROOT / "third_party/signalsmith-stretch", ROOT / "third_party/vcsl"]:
        if not need.exists():
            sys.exit(f"{need} fehlt. Bitte zuerst tools/fetch-third-party.sh und tools/fetch-sounds.sh ausführen.")

    if not args.skip_render:
        cmd = ["cargo", "run", "--release", "-q", "-p", "stretch-lab", "--", "render", "--out", str(RENDER)]
        print("»", " ".join(cmd))
        subprocess.run(cmd, cwd=ROOT, check=True)

    manifest = json.loads((RENDER / "manifest.json").read_text())
    rng = random.Random(args.seed)

    def random_name() -> str:
        return f"{rng.getrandbits(64):016x}.wav"

    # Altes Material entfernen (nur unsere WAV-Dateien)
    AUDIO.mkdir(parents=True, exist_ok=True)
    for old in AUDIO.glob("*.wav"):
        old.unlink()

    engines = {e["id"]: e["label"] for e in manifest["engines"]}
    variants = {v["id"]: v["label"] for v in manifest["variants"]}
    loops = {l["id"]: l for l in manifest["loops"]}

    def publish(rel: str) -> str:
        name = random_name()
        shutil.copyfile(RENDER / rel, AUDIO / name)
        return name

    ref_files = {lid: publish(l["reference"]) for lid, l in loops.items()}

    tasks = []
    for lid, l in loops.items():
        for vid, vlabel in variants.items():
            items = [it for it in manifest["items"] if it["loop_id"] == lid and it["variant"] == vid]
            rng.shuffle(items)
            cands = []
            for i, it in enumerate(items):
                cands.append(
                    {
                        "letter": "ABCDEFGHIJ"[i],
                        "file": publish(it["file"]),
                        "engine": it["engine"],
                        "engine_label": it["label"],
                        "metrics": it.get("metrics"),
                    }
                )
            tasks.append(
                {
                    "loop": lid,
                    "loop_label": l["label"],
                    "variant": vid,
                    "variant_label": vlabel,
                    "reference": ref_files[lid],
                    "candidates": cands,
                }
            )
    rng.shuffle(tasks)
    for i, t in enumerate(tasks):
        t["id"] = f"t{i + 1}"

    key = {
        "seed": args.seed,
        "created": dt.datetime.now().isoformat(timespec="seconds"),
        "sample_rate": manifest["sample_rate"],
        "lufs_target": {lid: l["lufs_target"] for lid, l in loops.items()},
        "engines": engines,
        "tasks": tasks,
    }
    # Fingerabdruck nur über Seed und Aufgaben (nicht über die Uhrzeit), damit er reproduzierbar ist
    text = json.dumps({"seed": args.seed, "tasks": tasks}, sort_keys=True, ensure_ascii=False)
    key["fingerprint"] = hashlib.sha256(text.encode()).hexdigest()[:12]
    PRIVATE.mkdir(parents=True, exist_ok=True)
    (PRIVATE / "key.json").write_text(json.dumps(key, indent=2, ensure_ascii=False))
    n = len(list(AUDIO.glob("*.wav")))
    print(f"{len(tasks)} Aufgaben, {n} Audiodateien in {AUDIO}, Zuordnung in {PRIVATE / 'key.json'}")
    print("Start: python3 blindtest/server.py   (dann http://127.0.0.1:8777 öffnen)")


if __name__ == "__main__":
    main()
