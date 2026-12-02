#!/usr/bin/env python3
"""Paket L (OSY-60): Verlauf der Pegelminderung aus den Rohdaten einer Messreihe lesen.

Liest je Fall `stimulus.wav` und `antwort.wav` (nur vorhanden, wenn die Reihe mit
`"rohdaten": true` lief; die WAV-Dateien liegen nicht im Repo) und schreibt für die Sprung-Fälle
mit 6-kHz-Träger die Pegelminderung nach jeder Überschreitung an festen Zeitpunkten nach deren
Ende. Das Ergebnis ist klein genug für das Repo und Grundlage für den Ausgleich der Stile
(`l_limiter_stile.py`) und für den Bericht.

    python3 tools/messplatz/l_limiter_verlaeufe.py target/messplatz/l-limiter/referenz prol2 \
        > docs/messungen/messplatz/l-limiter/referenz/verlaeufe.json
"""
import json
import sys
from pathlib import Path

import numpy as np

STILE = ["transparent", "punchy", "dynamic", "allround", "aggressive", "modern", "bus", "safe"]
# Fall → (Attack ms, Release ms, Lookahead ms); None = Grundeinstellung 275 / 400 / 0,18
FAELLE = {
    "burst_6k": (275.0, 400.0, 0.18),
    "burst_6k_3db": (275.0, 400.0, 0.18),
    "attack_a0": (0.0, 400.0, 0.18),
    "attack_a20": (20.0, 400.0, 0.18),
    "attack_a2000": (2000.0, 400.0, 0.18),
    "release_r000": (275.0, 0.0, 0.18),
    "release_r020": (275.0, 54.87, 0.18),
    "release_r060": (275.0, 1481.0, 0.18),
    "release_r100": (275.0, 10000.0, 0.18),
    "lookahead_l0_6k": (275.0, 400.0, 0.0),
    "lookahead_l1_6k": (275.0, 400.0, 1.0),
    "lookahead_l5_6k": (275.0, 400.0, 5.0),
}
ZEITEN_MS = [0.5, 1, 2, 3, 5, 7, 10, 14, 20, 30, 50, 70, 100, 140, 200, 300, 500, 700, 1000, 1400, 2000, 3000]
# Verstärkung unter der Schwelle: +12 dB Verstärkung, −1 dB Deckel
G0_DB = 11.0


def wav(pfad):
    b = Path(pfad).read_bytes()
    fmt = b.find(b"fmt ")
    kanaele = int.from_bytes(b[fmt + 10:fmt + 12], "little")
    i = b.find(b"data")
    n = int.from_bytes(b[i + 4:i + 8], "little")
    return np.frombuffer(b[i + 8:i + 8 + n], dtype="<f4").reshape(-1, kanaele).astype(np.float64)


def fall_lesen(ordner):
    f = json.loads((ordner / "fall.json").read_text())
    x = wav(ordner / "stimulus.wav")[:, 0]
    y = wav(ordner / "antwort.wav")[:, 0]
    return f, x, y


def minderung(f, x, y):
    """Pegelminderung in dB an den Scheiteln des Trägers: (Sample-Index, dB)."""
    lat = f["latenz_gemeldet"]
    orte, werte = [], []
    for a in f["plan"]["abschnitte"]:
        idx = np.arange(a["start"], a["start"] + a["laenge"])
        scheitel = idx[np.abs(x[idx]) >= 0.99 * a["amplitude"]]
        g = np.abs(y[scheitel + lat] / x[scheitel])
        orte.append(scheitel)
        werte.append(G0_DB - 20 * np.log10(np.maximum(g, 1e-9)))
    return np.concatenate(orte), np.concatenate(werte)


def auswerten(ordner, fs=48000):
    f, x, y = fall_lesen(ordner)
    t, gr = minderung(f, x, y)
    ab = f["plan"]["abschnitte"]
    leise = ab[0]["amplitude"]
    bursts = []
    for k in range(1, len(ab) - 1):
        if ab[k]["amplitude"] <= leise * 1.01:
            continue
        ende = ab[k]["start"] + ab[k]["laenge"]
        pause = ab[k + 1]["laenge"]
        punkte = []
        for ms in ZEITEN_MS:
            n = ende + ms * fs / 1000
            if ms * fs / 1000 > pause - 0.002 * fs:
                break
            m = (t >= n - 0.0003 * fs) & (t <= n + 0.0003 * fs)
            if m.any():
                punkte.append([ms, round(float(np.median(gr[m])), 3)])
        m_ende = (t >= ende - 0.001 * fs) & (t < ende)
        bursts.append({
            "dauer_ms": round(ab[k]["laenge"] * 1000 / fs, 3),
            "ueber_db": round(20 * np.log10(ab[k]["amplitude"]) + 12.0, 2),
            "pause_ms": round(pause * 1000 / fs, 1),
            "minderung_ende_db": round(float(np.median(gr[m_ende])), 3),
            "danach": punkte,
        })
    return {"latenz": f["latenz_gemeldet"], "ueberschreitungen": bursts}


def main():
    wurzel, kandidat = Path(sys.argv[1]), sys.argv[2]
    stile = sys.argv[3].split(",") if len(sys.argv) > 3 else STILE
    aus = {"zeiten_ms": ZEITEN_MS, "stile": {}}
    for s in stile:
        aus["stile"][s] = {}
        for fall, (a, r, la) in FAELLE.items():
            ordner = wurzel / f"{s}_{fall}" / kandidat
            if not (ordner / "antwort.wav").exists():
                continue
            e = auswerten(ordner)
            e.update({"attack_ms": a, "release_ms": r, "lookahead_ms": la})
            aus["stile"][s][fall] = e
    json.dump(aus, sys.stdout, indent=None, separators=(",", ":"))


if __name__ == "__main__":
    main()
