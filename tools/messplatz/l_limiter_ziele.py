#!/usr/bin/env python3
"""Paket L (OSY-60): Ziele für den Ausgleich der Stile aus den Rohdaten einer Messreihe lesen.

Für jeden Stil und Fall stehen danach in einer Textdatei die Punkte, an denen die langsame Stufe
des Limiters abzulesen ist, mit der Pegelminderung des Vorbilds dort:

* `N`: nach dem Ende einer Überschreitung (Träger 6 kHz), 0,5 ms bis 3 s danach. Die schnelle
  Stufe hat dann losgelassen, was bleibt, trägt die langsame.
* `T`: an den Nulldurchgängen eines tiefen Tons (50 bis 200 Hz) über dem Deckel. Dort verlangt das Signal
  nichts; was an Minderung steht, ist der Stand der langsamen Stufe **während** der Begrenzung.

Die Datei ist die Eingabe für `cargo run --release -p osynth-geraete --example limiter_ausgleich`.
Rohdaten (`stimulus.wav`, `antwort.wav`) gibt es nur lokal nach einer Reihe mit `"rohdaten": true`.

    python3 tools/messplatz/l_limiter_ziele.py target/messplatz/l-limiter/referenz \
        > docs/messungen/messplatz/l-limiter/referenz/ausgleich.txt

Format je Zeile: `F stil fall attack_ms release_ms lookahead_ms ordner pegel_db` beginnt einen
Fall, `P art sample minderung_db ms_nach_ende ueber_db` ist ein Punkt darin.
"""
import json
import sys
from pathlib import Path

import numpy as np

STILE = ["transparent", "punchy", "dynamic", "allround", "aggressive", "modern", "bus", "safe"]
KLASSISCH = ["transparent", "punchy", "dynamic", "allround"]
# Fall → (Attack ms, Release ms, Lookahead ms)
NACH = {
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
# Fälle mit tiefen Tönen: Ordner (mit {s} für den Stil) → (Name, Attack, Release, Lookahead,
# nur diese Stile, Frequenzen der Töne in Hz)
TIEF = [
    ("{s}_burst_100", "burst_100", 275.0, 400.0, 0.18, KLASSISCH, (100,)),
    # Dauertöne bei 50, 100 und 200 Hz, je 3, 6 und 12 dB über dem Deckel
    ("{s}_harm", "tief_harm", 275.0, 400.0, 0.18, KLASSISCH, (50, 100, 200)),
    ("{s}_lookahead_l0_harm", "tief_l0", 275.0, 400.0, 0.0, KLASSISCH, (100,)),
    ("klirr_{s}_a0", "tief_a0", 0.0, 400.0, 0.18, ["transparent"], (100,)),
    ("klirr_{s}_a2000", "tief_a2000", 2000.0, 400.0, 0.18, ["transparent"], (100,)),
    ("klirr_{s}_r000", "tief_r000", 275.0, 0.0, 0.18, ["transparent"], (100,)),
    ("klirr_{s}_r100", "tief_r100", 275.0, 10000.0, 0.18, ["transparent"], (100,)),
]
ZEITEN_MS = [0.5, 1, 2, 3, 5, 7, 10, 14, 20, 30, 50, 70, 100, 140, 200, 300, 500, 700, 1000, 1400, 2000, 3000]
G0_DB = 11.0  # +12 dB Verstärkung, −1 dB Deckel
VERSTAERKUNG_DB = 12.0


def wav(pfad):
    b = Path(pfad).read_bytes()
    fmt = b.find(b"fmt ")
    kan = int.from_bytes(b[fmt + 10:fmt + 12], "little")
    i = b.find(b"data")
    n = int.from_bytes(b[i + 4:i + 8], "little")
    return np.frombuffer(b[i + 8:i + 8 + n], dtype="<f4").reshape(-1, kan).astype(np.float64)[:, 0]


def kandidat(ordner):
    return next(p for p in sorted(ordner.iterdir()) if p.is_dir())


def minderung(x, y, lat, idx):
    idx = idx[idx + lat < len(y)]
    return idx, G0_DB - 20 * np.log10(np.maximum(np.abs(y[idx + lat] / x[idx]), 1e-9))


def nach_punkte(o, fs=48000):
    f = json.loads((o / "fall.json").read_text())
    x, y, lat = wav(o / "stimulus.wav"), wav(o / "antwort.wav"), f["latenz_gemeldet"]
    ab = f["plan"]["abschnitte"]
    leise = ab[0]["amplitude"]
    aus = []
    for k in range(1, len(ab) - 1):
        if ab[k]["amplitude"] <= leise * 1.01:
            continue
        ende = ab[k]["start"] + ab[k]["laenge"]
        pause = ab[k + 1]["laenge"]
        nxt = np.arange(ende, ende + pause)
        scheitel = nxt[np.abs(x[nxt]) >= 0.99 * ab[k + 1]["amplitude"]]
        s, gr = minderung(x, y, lat, scheitel)
        ueber = 20 * np.log10(ab[k]["amplitude"]) + VERSTAERKUNG_DB
        for ms in ZEITEN_MS:
            n = ende + ms * fs / 1000
            if ms * fs / 1000 > pause - 0.002 * fs:
                break
            m = (s >= n - 0.0003 * fs) & (s <= n + 0.0003 * fs)
            if m.any():
                aus.append(("N", int(round(n)), float(np.median(gr[m])), ms, ueber))
    return aus


def tief_punkte(o, frequenzen, fs=48000):
    f = json.loads((o / "fall.json").read_text())
    x, y, lat = wav(o / "stimulus.wav"), wav(o / "antwort.wav"), f["latenz_gemeldet"]
    plan = f["plan"]
    stuecke = []  # (start, ende, amplitude)
    if plan["art"] == "sprung":
        leise = plan["abschnitte"][0]["amplitude"]
        stuecke = [(a["start"], a["start"] + a["laenge"], a["amplitude"]) for a in plan["abschnitte"] if a["amplitude"] > leise * 1.01]
    else:
        seg = plan["segmente"]
        for k, s in enumerate(seg):
            hz = s["bin"] * fs / plan["fenster"]
            if any(abs(hz - f) < 0.05 * f for f in frequenzen):
                ende = seg[k + 1]["start"] if k + 1 < len(seg) else len(x)
                # die Blende am Anfang und am Ende gehört nicht dazu
                stuecke.append((s["start"] + s["blende"], ende - 2 * s["blende"], s["amplitude"]))
    aus = []
    for start, ende, amp in stuecke:
        ende = min(ende, len(y) - lat - 1)
        seg = x[start:ende]
        wechsel = np.nonzero(np.signbit(seg[1:]) != np.signbit(seg[:-1]))[0] + start + 1
        ueber = 20 * np.log10(amp) + VERSTAERKUNG_DB
        for i, n in enumerate(wechsel):
            t_ms = (n - start) * 1000 / fs
            # dicht am Anfang, danach jeder vierte Nulldurchgang (bei Dauertönen jeder achte)
            if t_ms > 300 and i % (4 if plan["art"] == "sprung" else 8):
                continue
            idx = np.arange(max(n - 24, start), min(n + 24, ende))
            idx = idx[(np.abs(x[idx]) < 0.22 * amp) & (np.abs(x[idx]) > 0.03 * amp)]
            if len(idx) < 4:
                continue
            _, gr = minderung(x, y, lat, idx)
            aus.append(("T", int(n), float(np.median(gr)), t_ms, ueber))
    return aus


def main():
    wurzel = Path(sys.argv[1])
    stile = sys.argv[2].split(",") if len(sys.argv) > 2 else STILE
    print("# erzeugt von tools/messplatz/l_limiter_ziele.py aus", wurzel.name)
    for s in stile:
        for fall, (a, r, la) in NACH.items():
            o = wurzel / f"{s}_{fall}"
            if not o.exists():
                continue
            punkte = nach_punkte(kandidat(o))
            print(f"F {s} {fall} {a:g} {r:g} {la:g} {s}_{fall} {VERSTAERKUNG_DB:g}")
            for art, n, gr, ms, ueber in punkte:
                print(f"P {art} {n} {gr:.3f} {ms:g} {ueber:.2f}")
        for muster, name, a, r, la, nur, frequenzen in TIEF:
            o = wurzel / muster.format(s=s)
            if s not in nur or not o.exists():
                continue
            punkte = tief_punkte(kandidat(o), frequenzen)
            print(f"F {s} {name} {a:g} {r:g} {la:g} {muster.format(s=s)} {VERSTAERKUNG_DB:g}")
            for art, n, gr, ms, ueber in punkte:
                print(f"P {art} {n} {gr:.3f} {ms:.1f} {ueber:.2f}")


if __name__ == "__main__":
    main()
