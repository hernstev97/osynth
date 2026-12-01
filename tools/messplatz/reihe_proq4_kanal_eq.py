#!/usr/bin/env python3
"""Schreibt die Messreihe „Pro-Q 4 gegen Kanal-EQ“ (OSY-63, Grundlage für OSY-59).

Aufruf aus dem Repo: python3 tools/messplatz/reihe_proq4_kanal_eq.py
Ergebnis: docs/messungen/messplatz/proq4-kanal-eq/reihe.json, danach
  target/release/osynth-messplatz reihe docs/messungen/messplatz/proq4-kanal-eq/reihe.json

Beide Geräte bekommen dieselben angezeigten Werte (Frequenz, Gain, Q, Flanke) auf Band 1.
Parameter-IDs: Pro-Q 4 siehe docs/messungen/messplatz/proq4-parameter.md, Kanal-EQ siehe
crates/osynth-messplatz/src/kandidat/eigen.rs.
"""
import json
from pathlib import Path

ZIEL = Path("docs/messungen/messplatz/proq4-kanal-eq")

# Art: (Pro-Q „Shape“, Kanal-EQ „Art“, hat Gain, hat Flanke)
ARTEN = {
    "glocke": ("Bell", "Glocke", True, False),
    "tiefenshelf": ("Low Shelf", "Tiefen-Shelf", True, True),
    "hoehenshelf": ("High Shelf", "Höhen-Shelf", True, True),
    "hochpass": ("Low Cut", "Hochpass", False, True),
    "tiefpass": ("High Cut", "Tiefpass", False, True),
    "kerbe": ("Notch", "Kerbe", False, False),
    "bandpass": ("Band Pass", "Bandpass", False, False),
    "kippe": ("Tilt Shelf", "Kippe", True, False),
}


def zahl(x):
    s = f"{x:g}"
    return s.replace(".", "p").replace("-", "m")


def fall(art, f, gain=0.0, q=1.0, flanke=12, modus="Zero Latency", aufloesung=None, rate=None):
    shape, typ, hat_gain, hat_flanke = ARTEN[art]
    name = f"{art}_{zahl(f)}hz"
    if hat_gain:
        name += f"_{'+' if gain >= 0 else '-'}{zahl(abs(gain))}db"
    name += f"_q{zahl(q)}"
    if hat_flanke:
        name += f"_{flanke}dbokt"
    if modus != "Zero Latency":
        name += "_" + modus.lower().replace(" ", "")
        if aufloesung:
            name += "_" + aufloesung.lower().replace(" ", "")
    if rate:
        name += f"_{rate}"
    proq = [
        {"p": 0, "text": "Used"},
        {"p": 5, "text": shape},
        {"p": 2, "text": f"{f:g} Hz"},
        {"p": 4, "text": f"{q:g}"},
    ]
    eq = [
        {"p": 18, "text": typ},
        {"p": 19, "text": f"{f:g}"},
        {"p": 21, "text": f"{q:g}"},
    ]
    if hat_gain:
        proq.append({"p": 3, "text": f"{gain:g} dB"})
        eq.append({"p": 20, "text": f"{gain:g}"})
    if hat_flanke:
        proq.append({"p": 6, "text": f"{flanke}"})
        eq.append({"p": 22, "text": f"{flanke} dB/Okt"})
    if modus != "Zero Latency":
        proq.append({"p": 552, "text": modus})
        if aufloesung:
            proq.append({"p": 553, "text": aufloesung})
    d = {
        "name": name,
        "messung": {"art": "frequenzgang", "laenge_s": 2.0},
        "einstellung": {"proq4": proq, "kanal_eq": eq},
        "vergleich": ["proq4", "kanal_eq"],
    }
    if rate:
        d["abtastrate"] = rate
    return d


faelle = []
# Glocke: Q und Gain bei 1 kHz
for q in (0.5, 1, 4, 10):
    for g in (6, -12):
        faelle.append(fall("glocke", 1000, g, q))
for g in (3, 18, -18):
    faelle.append(fall("glocke", 1000, g, 1))
# Glocke: tief und hoch (nahe der halben Abtastrate zeigt sich, wie das Filter entworfen ist)
for f in (100, 10000, 16000):
    for q in (1, 4):
        faelle.append(fall("glocke", f, 6, q))
# Shelves
for g in (6, -6, 12):
    faelle.append(fall("tiefenshelf", 100, g, 1, 12))
    faelle.append(fall("hoehenshelf", 8000, g, 1, 12))
for fl in (6, 24):
    faelle.append(fall("tiefenshelf", 100, 6, 1, fl))
    faelle.append(fall("hoehenshelf", 8000, 6, 1, fl))
# Hoch- und Tiefpass in mehreren Flanken
for fl in (6, 12, 24, 48, 96):
    faelle.append(fall("hochpass", 100, q=1, flanke=fl))
    faelle.append(fall("tiefpass", 8000, q=1, flanke=fl))
faelle.append(fall("hochpass", 100, q=4, flanke=12))
faelle.append(fall("tiefpass", 8000, q=4, flanke=12))
# übrige Arten
faelle.append(fall("kerbe", 1000, q=4))
faelle.append(fall("bandpass", 1000, q=4))
faelle.append(fall("kippe", 1000, 6, 1))
# Phasenmodi von Pro-Q 4 (der Kanal-EQ hat nur einen)
for f in (1000, 10000):
    faelle.append(fall("glocke", f, 6, 1, modus="Natural Phase"))
    faelle.append(fall("glocke", f, 6, 1, modus="Linear Phase", aufloesung="Medium"))
faelle.append(fall("hochpass", 100, q=1, flanke=24, modus="Natural Phase"))
faelle.append(fall("hochpass", 100, q=1, flanke=24, modus="Linear Phase", aufloesung="Medium"))
faelle.append(fall("tiefpass", 8000, q=1, flanke=24, modus="Natural Phase"))
faelle.append(fall("tiefpass", 8000, q=1, flanke=24, modus="Linear Phase", aufloesung="Medium"))
faelle.append(fall("hochpass", 100, q=1, flanke=24, modus="Linear Phase", aufloesung="Maximum"))
# andere Abtastraten
for rate in (44100, 96000):
    faelle.append(fall("glocke", 10000, 6, 1, rate=rate))
    faelle.append(fall("tiefpass", 8000, q=1, flanke=24, rate=rate))

reihe = {
    "aus": str(ZIEL),
    "titel": "Pro-Q 4 gegen Kanal-EQ",
    "einleitung": (
        "FabFilter Pro-Q 4 (Windows-VST3 über yabridge) und der Kanal-EQ von OSYNTH mit denselben "
        "angezeigten Werten auf einem Band, gemessen bei 48 kHz, wenn der Name keine andere "
        "Abtastrate nennt. Abweichung heißt Kanal-EQ minus Pro-Q 4. Grundlage für OSY-59."
    ),
    "abtastrate": 48000,
    "blockgroesse": 512,
    "rohdaten": False,
    "kandidaten": {
        "proq4": {"spec": "vst3:~/.vst3/yabridge/FabFilter Pro-Q 4.vst3"},
        "kanal_eq": {"spec": "eigen:kanal-eq"},
    },
    "faelle": faelle,
}
namen = [f["name"] for f in faelle]
assert len(namen) == len(set(namen)), "doppelte Fallnamen"
ZIEL.mkdir(parents=True, exist_ok=True)
(ZIEL / "reihe.json").write_text(json.dumps(reihe, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
print(f"{len(faelle)} Fälle nach {ZIEL / 'reihe.json'}")
