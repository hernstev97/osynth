#!/usr/bin/env python3
"""OSY-62: Paarweiser Blind-Abstand der Stile, für Pro-C 3 und OSYNTH Kompressor gleich gemessen.

Wie `dimension_5` in `crates/osynth-geraete/tests/kompressor_akustik.rs`: derselbe Mix-Loop
(Kick + Snare + Vocal-Formant + Bass, 2,5 s; das Rauschen der Snare hat hier einen anderen
Zufallsgenerator), Ratio 4:1, Knie 10,5 dB, Attack 10 ms, Release 100 ms, Schwelle je Stil per
Bisektion auf 6,0 dB mittlere RMS-Minderung, Auswertung ab 0,3 s, je Stil auf RMS 1 normiert,
Δ_rms = RMS der Differenz. Gerechnet über den Messplatz (Messart `spitzen` mit der WAV-Datei
als Quelle, Antwort aus `antwort.wav`).

    python3 tools/messplatz/proc3_blind.py <ordner> > blind.json
"""
import json
import math
import shutil
import struct
import subprocess
import sys
import wave
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
MESSPLATZ = ROOT / "target/release/osynth-messplatz"
PROC3 = "vst3:/home/stevenh/.vst3/yabridge/FabFilter Pro-C 3.vst3"
SR = 48000
PROC3_STILE = {"clean": 0, "punch": 3, "classic": 8, "opto": 9, "vocal": 10, "mastering": 11, "bus": 12, "pumping": 13}
OSYNTH_STILE = {"klar": "Klar", "punch": "Punch", "klassik": "Klassik", "opto": "Opto", "gesang": "Gesang", "master": "Master", "bus": "Bus", "pumpen": "Pumpen"}


def loop(n):
    t = np.arange(n) / SR
    rng = np.random.default_rng(42)
    schlag = (t * 2.0) % 1.0
    takt = (t * 0.5) % 1.0
    kick_env = np.exp(-schlag * 14.0)
    kick_phase = 48.0 * schlag + (135.0 - 48.0) * (1.0 - np.exp(-schlag * 28.0)) / 28.0
    kick = 0.55 * kick_env * np.sin(2 * np.pi * kick_phase) + 0.18 * np.exp(-schlag * 180.0) * np.sin(2 * np.pi * 2200.0 * schlag)
    st = np.where((takt >= 0.25) & (takt < 0.5), (takt - 0.25) * 2.0, np.where(takt >= 0.75, (takt - 0.75) * 2.0, -1.0))
    rausch = rng.uniform(-1.0, 1.0, n)
    snare = np.where(st >= 0, 0.38 * np.exp(-st * 22.0) * np.sin(2 * np.pi * 195.0 * st) + 0.42 * np.exp(-st * 16.0) * rausch, 0.0)
    bass_env = 0.55 + 0.45 * np.abs(np.sin(2 * np.pi * t))
    bass = 0.24 * bass_env * (np.sin(2 * np.pi * 55 * t) + 0.45 * np.sin(2 * np.pi * 110 * t) + 0.18 * np.sin(2 * np.pi * 165 * t))
    voc_env = 0.40 + 0.60 * (0.5 + 0.5 * np.sin(2 * np.pi * 0.8 * t)) ** 1.5
    voc = 0.20 * voc_env * (0.5 * np.sin(2 * np.pi * 320 * t) + 0.35 * np.sin(2 * np.pi * 1120 * t) + 0.28 * np.sin(2 * np.pi * 2850 * t) + 0.16 * np.sin(2 * np.pi * 5400 * t))
    return ((kick + snare + bass + voc) * 0.58).astype(np.float32)


def wav_schreiben(pfad, x):
    # 32-Bit-Gleitkomma, Stereo (WAVE_FORMAT_IEEE_FLOAT)
    daten = np.stack([x, x], axis=1).astype("<f4").tobytes()
    kopf = b"RIFF" + struct.pack("<I", 36 + len(daten)) + b"WAVE"
    kopf += b"fmt " + struct.pack("<IHHIIHH", 16, 3, 2, SR, SR * 8, 8, 32)
    kopf += b"data" + struct.pack("<I", len(daten))
    Path(pfad).write_bytes(kopf + daten)


def wav_lesen(pfad):
    roh = Path(pfad).read_bytes()
    i = roh.index(b"data")
    n = struct.unpack("<I", roh[i + 4:i + 8])[0]
    a = np.frombuffer(roh[i + 8:i + 8 + n], dtype="<f4").reshape(-1, 2)
    return a[:, 0].astype(np.float64)


def lauf(ordner, kandidat, schwellen, stimulus):
    faelle = []
    for slug, t in schwellen.items():
        if kandidat == "proc3":
            schritte = [{"p": 0, "normiert": PROC3_STILE[slug] / 13.0}, {"p": 1, "text": f"{t:.3f} dB"}, {"p": 4, "text": "4:1"},
                        {"p": 5, "text": "10.5 dB"}, {"p": 7, "text": "10 ms"}, {"p": 8, "text": "100 ms"}, {"p": 9, "normiert": 0.0}]
        else:
            schritte = [{"p": 0, "text": OSYNTH_STILE[slug]}, {"p": 1, "text": f"{t:.3f}"}, {"p": 2, "text": "4"}, {"p": 4, "text": "0.35"},
                        {"p": 5, "text": "10"}, {"p": 6, "text": "100"}]
        faelle.append({"name": f"blind_{slug}", "messung": {"art": "spitzen", "quelle": {"form": "datei", "pfad": str(stimulus)}}, "einstellung": {"k": schritte}})
    if kandidat == "proc3":
        k = {"spec": PROC3, "halten": True, "grundeinstellung": [
            {"p": 19, "normiert": 0.0}, {"p": 32, "normiert": 0.0}, {"p": 12, "normiert": 0.0}, {"p": 10, "normiert": 0.0},
            {"p": 11, "normiert": 0.0}, {"p": 6, "normiert": 1.0}, {"p": 88, "normiert": 0.5}, {"p": 15, "normiert": 0.5},
            {"p": 17, "normiert": 0.0}, {"p": 94, "normiert": 0.0}, {"p": 26, "normiert": 1.0}]}
    else:
        k = {"spec": "eigen:kompressor"}
    if ordner.exists():
        shutil.rmtree(ordner)
    ordner.mkdir(parents=True)
    reihe = {"aus": str(ordner), "rohdaten": True, "kandidaten": {"k": k}, "faelle": faelle}
    (ordner / "reihe.json").write_text(json.dumps(reihe))
    r = subprocess.run([str(MESSPLATZ), "reihe", str(ordner / "reihe.json")], capture_output=True, text=True)
    if r.returncode != 0:
        sys.exit(r.stderr[-2000:])
    return {slug: wav_lesen(ordner / f"blind_{slug}" / "k" / "antwort.wav") for slug in schwellen}


def rms(a):
    return math.sqrt(float(np.mean(a * a)))


def messen(basis, kandidat, stimulus, x):
    stile = list(PROC3_STILE) if kandidat == "proc3" else list(OSYNTH_STILE)
    lo = {s: -48.0 for s in stile}
    hi = {s: -4.0 for s in stile}
    a = int(0.3 * SR)
    x_rms = rms(x[a:])
    for _ in range(13):
        mitte = {s: 0.5 * (lo[s] + hi[s]) for s in stile}
        aus = lauf(basis / kandidat, kandidat, mitte, stimulus)
        for s in stile:
            gr = 20 * math.log10(x_rms / max(rms(aus[s][a:len(x)]), 1e-12))
            if gr < 6.0:
                hi[s] = mitte[s]
            else:
                lo[s] = mitte[s]
    end = {s: 0.5 * (lo[s] + hi[s]) for s in stile}
    aus = lauf(basis / kandidat, kandidat, end, stimulus)
    norm = {}
    gr = {}
    for s in stile:
        y = aus[s][a:len(x)]
        gr[s] = 20 * math.log10(x_rms / rms(y))
        norm[s] = y / rms(y)
    paare = {}
    for i, s in enumerate(stile):
        for t in stile[i + 1:]:
            paare[f"{s}-{t}"] = rms(norm[s] - norm[t])
    shutil.rmtree(basis / kandidat)
    return {"schwelle_db": end, "gr_db": gr, "paare": paare}


if __name__ == "__main__":
    basis = Path(sys.argv[1]).resolve()
    basis.mkdir(parents=True, exist_ok=True)
    x = loop(int(2.5 * SR))
    stimulus = basis / "loop.wav"
    wav_schreiben(stimulus, x)
    wer = sys.argv[2:] or ["proc3", "osynth"]
    print(json.dumps({k: messen(basis, k, stimulus, x) for k in wer}, indent=1))
