#!/usr/bin/env python3
"""Messreihe Q1 (OSY-59, Auftrag 0291): Bandformen, Phasenmodi, Charakter, Auto Gain.

Eine Fallliste, zwei Geräte:

  python3 tools/messplatz/reihe_q1_referenz.py original   # Pro-Q 4, ein Prozess für alles ("halten")
  python3 tools/messplatz/reihe_q1_referenz.py eigen      # derselbe Plan für den Kanal-EQ

schreibt `target/messplatz/q1/<geraet>/reihe.json`. Danach

  DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent/x \
    target/release/osynth-messplatz reihe target/messplatz/q1/<geraet>/reihe.json

Die Reihe am Original läuft **einmal** (jede Ladung stört); ihre `daten.json` liegen danach unter
`docs/messungen/messplatz/q1-eq-filter-phase/referenz/` (`tools/messplatz/q1_auswerten.py
uebernehmen`). Der Kanal-EQ wird beliebig oft neu gemessen und gegen diese Daten verglichen.

Alle Fälle stehen auf Band 1 (wenige auf Band 1 und 2). Parameter-IDs: Pro-Q 4 siehe
docs/messungen/messplatz/proq4-parameter.md, Kanal-EQ siehe
crates/osynth-messplatz/src/kandidat/eigen.rs.
"""
import json
import sys
from pathlib import Path

# Art: Pro-Q „Shape“, Kanal-EQ „Form“, hat Gain
ARTEN = {
    "glocke": ("Bell", "Glocke", True),
    "tiefenshelf": ("Low Shelf", "Tiefen-Shelf", True),
    "hoehenshelf": ("High Shelf", "Höhen-Shelf", True),
    "hochpass": ("Low Cut", "Hochpass", False),
    "tiefpass": ("High Cut", "Tiefpass", False),
    "kerbe": ("Notch", "Kerbe", False),
    "bandpass": ("Band Pass", "Bandpass", False),
    "kippshelf": ("Tilt Shelf", "Kipp-Shelf", True),
    "flachkippe": ("Flat Tilt", "Flache Kippe", True),
    "allpass": ("All Pass", "Allpass", False),
}
# Phasenmodus: Name im Fall → (Pro-Q normiert 552, Auflösung normiert 553, Kanal-EQ Modus, Auflösung)
MODI = {
    "zl": (0.0, None, "Ohne Latenz", None),
    "np": (0.5, None, "Natürliche Phase", None),
    "lp_low": (1.0, 0.0, "Lineare Phase", "Niedrig"),
    "lp_medium": (1.0, 0.25, "Lineare Phase", "Mittel"),
    "lp_high": (1.0, 0.5, "Lineare Phase", "Hoch"),
    "lp_veryhigh": (1.0, 0.75, "Lineare Phase", "Sehr hoch"),
    "lp_maximum": (1.0, 1.0, "Lineare Phase", "Maximal"),
}
CHARAKTER = {"clean": (0.0, "Sauber"), "subtle": (0.5, "Dezent"), "warm": (1.0, "Warm")}
# Kanal-EQ: Faktor auf das angezeigte Q des Vorbilds (OSY-83)
Q_FAKTOR = 0.5 ** 0.5


def zahl(x):
    return f"{x:g}".replace(".", "p").replace("-", "m")


def band(art, f, gain=0.0, q=1.0, flanke=12):
    return {"art": art, "f": f, "gain": gain, "q": q, "flanke": flanke}


def bandname(b):
    n = f"{b['art']}_{zahl(b['f'])}hz"
    if ARTEN[b["art"]][2]:
        n += f"_{'+' if b['gain'] >= 0 else '-'}{zahl(abs(b['gain']))}db"
    n += f"_q{zahl(b['q'])}"
    n += "_steilwand" if b["flanke"] == "brickwall" else f"_{zahl(b['flanke'])}dbokt"
    return n


def fall(baender, modus="np", charakter="clean", auto=False, skala=None, ausgang=None, pan=None, rate=None, messung=None, laenge=2.0, zusatz="", kanaele=None, pan_ms=False):
    if isinstance(baender, dict):
        baender = [baender]
    name = "+".join(bandname(b) for b in baender) if baender else "ohne_band"
    name += "_" + modus
    if charakter != "clean":
        name += "_" + charakter
    if auto:
        name += "_autogain"
    if skala is not None:
        name += f"_skala{zahl(skala)}"
    if ausgang is not None:
        name += f"_aus{zahl(ausgang)}db"
    if pan is not None:
        name += f"_pan{zahl(pan)}"
    if rate:
        name += f"_{rate}"
    name += zusatz
    if pan_ms:
        name += "_ms"
    if kanaele:
        name += "_ein_" + kanaele
    return {
        "kanaele": kanaele, "pan_ms": pan_ms,
        "name": name, "baender": baender, "modus": modus, "charakter": charakter, "auto": auto, "skala": skala, "ausgang": ausgang, "pan": pan,
        "rate": rate, "messung": messung or {"art": "frequenzgang", "laenge_s": laenge},
    }


def faelle():
    f = []
    k1 = 1000
    # --- 1. Bandformen in Natural Phase (dort ist das Original bis 22 kHz das analoge Vorbild) ---
    # Glocke mit Flanke
    for fl in (12, 18, 24, 30, 36, 48, 72, 96):
        f.append(fall(band("glocke", k1, 6, 1, fl)))
    for fl in (24, 48, 96):
        for g, q in ((12, 1), (-12, 1), (6, 4), (6, 0.5)):
            f.append(fall(band("glocke", k1, g, q, fl)))
    f.append(fall(band("glocke", k1, 12, 1, 18)))
    f.append(fall(band("glocke", k1, 6, 4, 18)))
    # Kerbe und Bandpass mit Flanke
    for fl in (12, 18, 24, 36, 48, 72, 96):
        f.append(fall(band("kerbe", k1, 0, 1, fl)))
    for fl in (12, 24, 48):
        f.append(fall(band("kerbe", k1, 0, 4, fl)))
    for fl in (6, 12, 18, 24, 36, 48, 72, 96):
        f.append(fall(band("bandpass", k1, 0, 1, fl)))
    for fl in (12, 24, 48):
        f.append(fall(band("bandpass", k1, 0, 4, fl)))
    # Shelf: alle Flanken, Q bei höherer Ordnung, Gain
    for fl in (6, 12, 18, 24, 36, 48, 72, 96):
        f.append(fall(band("tiefenshelf", k1, 6, 1, fl)))
    for fl in (12, 18, 24, 48):
        for q in (0.5, 4):
            f.append(fall(band("tiefenshelf", k1, 6, q, fl)))
    for g in (12, -12):
        f.append(fall(band("tiefenshelf", k1, g, 1, 24)))
    for fl in (18, 36, 72):
        f.append(fall(band("hoehenshelf", k1, 6, 1, fl)))
    # Hoch- und Tiefpass: neue Flanken, Q bei höherer Ordnung, Steilwand
    for fl in (6, 12, 18, 24, 30, 36, 48, 72, 96, "brickwall"):
        f.append(fall(band("hochpass", k1, 0, 1, fl)))
    for fl in (18, 24, 48, "brickwall"):
        for q in (0.5, 4):
            f.append(fall(band("hochpass", k1, 0, q, fl)))
    for fl in (18, 36, 72, "brickwall"):
        f.append(fall(band("tiefpass", k1, 0, 1, fl)))
    f.append(fall(band("tiefpass", k1, 0, 4, "brickwall")))
    f.append(fall(band("tiefpass", 10000, 0, 1, "brickwall")))
    f.append(fall(band("hochpass", 60, 0, 1, "brickwall"), laenge=4.0))
    # Kipp-Shelf (Tilt Shelf, OSY-84)
    for fl in (6, 12, 18, 24, 36, 48, 72, 96):
        f.append(fall(band("kippshelf", k1, 6, 1, fl)))
    for g, q in ((12, 1), (-6, 1), (6, 0.5), (6, 4)):
        f.append(fall(band("kippshelf", k1, g, q, 12)))
    f.append(fall(band("kippshelf", k1, 6, 4, 24)))
    # Flache Kippe (Flat Tilt)
    for g in (6, 12, -6, 3, 24):
        f.append(fall(band("flachkippe", k1, g, 1, 12)))
    f.append(fall(band("flachkippe", k1, 6, 4, 12)))
    for fl in (6, 24, 48):
        f.append(fall(band("flachkippe", k1, 6, 1, fl)))
    for fr in (100, 5000):
        f.append(fall(band("flachkippe", fr, 6, 1, 12)))
    # Allpass
    for fl in (6, 12, 18, 24, 48, 96):
        f.append(fall(band("allpass", k1, 0, 1, fl)))
    for q in (0.5, 4):
        f.append(fall(band("allpass", k1, 0, q, 12)))
    f.append(fall(band("allpass", k1, 0, 4, 24)))

    # nahe der halben Abtastrate: wie weit reicht das analoge Vorbild in Natural Phase?
    for b in (band("glocke", 18000, 6, 1), band("tiefpass", 18000, 0, 1, 24), band("hoehenshelf", 16000, 6, 1, 12)):
        f.append(fall(b))

    # --- 2. Phasenmodi: Betrag, Phase, Latenz, Vor-Echo (aus den Rohdaten) ---
    aufbauten = [
        band("glocke", 1000, 6, 1), band("glocke", 100, 12, 4), band("glocke", 10000, 6, 1), band("hochpass", 100, 0, 1, 24),
        band("tiefpass", 8000, 0, 1, 24), band("tiefenshelf", 100, 6, 1, 12), band("tiefpass", 10000, 0, 1, "brickwall"),
        band("kerbe", 1000, 0, 4, 12), band("allpass", 1000, 0, 1, 12), band("hochpass", 30, 0, 1, 48),
    ]
    alle_lp = ("lp_low", "lp_medium", "lp_high", "lp_veryhigh", "lp_maximum")
    for i, b in enumerate(aufbauten):
        f.append(fall(b, "zl", laenge=4.0 if b["f"] < 200 else 2.0))
        if not any(x["name"] == fall(b, "np")["name"] for x in f):
            f.append(fall(b, "np", laenge=4.0 if b["f"] < 200 else 2.0))
        for m in alle_lp if i in (0, 1, 3, 9) else ("lp_medium",):
            f.append(fall(b, m, laenge=4.0 if b["f"] < 200 else 2.0))
    # neue Formen in Zero Latency und Linear Phase
    for b in (band("kippshelf", k1, 6, 1, 12), band("flachkippe", k1, 6, 1, 12), band("glocke", k1, 6, 1, 48), band("tiefpass", k1, 0, 1, "brickwall")):
        f.append(fall(b, "zl"))
        f.append(fall(b, "lp_medium"))

    # --- 3. Charakter: Obertöne ohne Band und mit Band, dazu der Frequenzgang ---
    toene = {"art": "harmonische", "frequenzen_hz": [50, 100, 1000, 5000], "pegel_dbfs": [-36, -24, -18, -12, -6, 0]}
    for ch in ("clean", "subtle", "warm"):
        f.append(fall([], "zl", charakter=ch, messung=toene, zusatz="_toene"))
        f.append(fall(band("glocke", 100, 12, 1), "zl", charakter=ch, messung=toene, zusatz="_toene"))
        f.append(fall(band("hoehenshelf", 5000, 12, 1, 12), "zl", charakter=ch, messung=toene, zusatz="_toene"))
        f.append(fall(band("glocke", 1000, -12, 1), "zl", charakter=ch, messung=toene, zusatz="_toene"))
    for ch in ("subtle", "warm"):
        f.append(fall([], "zl", charakter=ch))
        f.append(fall([], "zl", charakter=ch, messung={"art": "frequenzgang", "laenge_s": 2.0, "hoehe": 0.01}, zusatz="_leise"))
        f.append(fall([], "np", charakter=ch, messung=toene, zusatz="_toene"))

    # --- 4. Auto Gain: Versatz je Einstellung ---
    for b in (
        band("glocke", 1000, 12, 1), band("glocke", 1000, 6, 1), band("glocke", 1000, -12, 1), band("glocke", 1000, 12, 4), band("glocke", 1000, 12, 0.25),
        band("glocke", 100, 12, 1), band("glocke", 10000, 12, 1), band("glocke", 30, 12, 1), band("tiefenshelf", 100, 6, 1), band("tiefenshelf", 1000, 6, 1),
        band("tiefenshelf", 1000, 12, 1), band("hoehenshelf", 8000, 6, 1), band("hoehenshelf", 1000, 6, 1), band("hochpass", 100, 0, 1, 24),
        band("hochpass", 1000, 0, 1, 24), band("tiefpass", 8000, 0, 1, 24), band("tiefpass", 1000, 0, 1, 24), band("kippshelf", 1000, 6, 1), band("flachkippe", 1000, 6, 1),
        band("kerbe", 1000, 0, 1), band("bandpass", 1000, 0, 1),
    ):
        f.append(fall(b, "zl", auto=True))
    f.append(fall([band("glocke", 200, 6, 1), band("glocke", 5000, 6, 1)], "zl", auto=True))
    f.append(fall([band("glocke", 1000, 12, 1), band("glocke", 1000, -12, 1)], "zl", auto=True))
    f.append(fall(band("glocke", 1000, 12, 1), "zl", auto=True, skala=50))
    f.append(fall(band("glocke", 1000, 12, 1), "np", auto=True))
    f.append(fall([], "zl", auto=True))

    # --- 5. Gain-Scale, Ausgang ---
    for s in (0, 50, 200):
        f.append(fall(band("glocke", 1000, 6, 1), "zl", skala=s))
    for b in (band("tiefenshelf", 1000, 6, 1), band("kippshelf", 1000, 6, 1), band("flachkippe", 1000, 6, 1), band("glocke", 1000, -12, 4)):
        f.append(fall(b, "zl", skala=200))
    f.append(fall([], "zl", ausgang=-6))
    f.append(fall([], "zl", pan=0.25))

    # --- 6. Andere Abtastraten (je Fall ein eigener Prozessstart, deshalb wenige) ---
    for rate in (44100, 96000):
        f.append(fall(band("glocke", 10000, 6, 1), "np", rate=rate))
        f.append(fall(band("tiefpass", 8000, 0, 1, "brickwall"), "np", rate=rate))
        f.append(fall(band("glocke", 100, 12, 4), "lp_medium", rate=rate, laenge=4.0))
    f = [x for x in f if x]
    namen = [x["name"] for x in f]
    assert len(namen) == len(set(namen)), [n for n in namen if namen.count(n) > 1]
    return f


def faelle2():
    """Zweiter und letzter Lauf am Original: Zwischenflanken, Steilwand nahe Nyquist, Vor-Echo,
    Charakter fein, Kanalwege."""
    f = []
    k1 = 1000
    # --- Glocke mit 18 dB/Okt: Wie hängt die Güte des Prototyps vom Gain ab? ---
    for g in (1, 2, 3, 4.5, 7.5, 9, 10.5, 15, 18, 24, 30, -3, -6, -12, -24):
        f.append(fall(band("glocke", k1, g, 1, 18)))
    for q in (0.5, 4):
        f.append(fall(band("glocke", k1, 12, q, 18)))
    for fl in (15, 21):
        for g in (6, 12):
            f.append(fall(band("glocke", k1, g, 1, fl)))
    for fl in (13.5, 16.5, 20, 22.5, 27, 42, 54):
        f.append(fall(band("glocke", k1, 6, 1, fl)))
    f.append(fall(band("glocke", k1, 12, 1, 30)))
    # --- Kerbe und Bandpass zwischen den 12er-Schritten ---
    for art in ("kerbe", "bandpass"):
        for q in (0.5, 4):
            f.append(fall(band(art, k1, 0, q, 18)))
        for fl in (15, 21, 30):
            f.append(fall(band(art, k1, 0, 1, fl)))
    for q in (0.25, 4):
        f.append(fall(band("bandpass", k1, 0, q, 6)))
    for fl in (3, 9):
        f.append(fall(band("bandpass", k1, 0, 1, fl)))
    # --- Steilwand nahe der halben Abtastrate ---
    for fr in (5000, 14000, 18000, 20000):
        f.append(fall(band("tiefpass", fr, 0, 1, "brickwall"), "np"))
    for fr in (5000, 14000, 18000):
        f.append(fall(band("tiefpass", fr, 0, 1, "brickwall"), "zl"))
    f.append(fall(band("hochpass", 10000, 0, 1, "brickwall"), "np"))
    # --- Vor-Echo je Phasenmodus und Auflösung ---
    alle = ("zl", "np", "lp_low", "lp_medium", "lp_high", "lp_veryhigh", "lp_maximum")
    for b in (band("tiefpass", 8000, 0, 1, 24), band("hochpass", 30, 0, 1, 48), band("glocke", 100, 12, 4), band("glocke", 10000, 6, 1), band("tiefpass", 10000, 0, 1, "brickwall")):
        for m in alle:
            f.append(fall(b, m, messung={"art": "vorecho", "laenge_s": 4 if b["f"] < 200 else 2}, zusatz="_vorecho"))
    # --- Charakter: Knie und Frequenzgang der Sättigung, Aliasing ---
    fein = {"art": "harmonische", "frequenzen_hz": [50, 100, 1000, 5000, 10000], "pegel_dbfs": [-9, -8, -7, -6, -5, -4, -3, -2, -1, 0]}
    anhebung = band("hoehenshelf", 10, 6, 1, 6)
    for ch in ("subtle", "warm"):
        f.append(fall([], "zl", charakter=ch, messung=fein, zusatz="_fein"))
        f.append(fall(anhebung, "zl", charakter=ch, messung=fein, zusatz="_fein"))
        f.append(fall([], "zl", charakter=ch, messung={"art": "aliasprofil", "pegel_dbfs": [-12, 0]}, zusatz="_alias"))
        f.append(fall(anhebung, "zl", charakter=ch, messung={"art": "aliasprofil", "pegel_dbfs": [-12, 0]}, zusatz="_alias"))
    f.append(fall([], "zl", messung={"art": "aliasprofil", "pegel_dbfs": [-12, 0]}, zusatz="_alias"))
    # --- Kanalwege und Balance ---
    for platz, ein in (("mitte", "mitte"), ("mitte", "seite"), ("links", "links"), ("links", "rechts"), ("seite", "links")):
        b = band("glocke", k1, 6, 1)
        b["platz"] = platz
        f.append(fall(b, "zl", kanaele=ein, zusatz="_auf_" + platz))
    for ein in ("mitte", "seite"):
        f.append(fall([], "zl", pan=0.25, pan_ms=True, kanaele=ein))
    namen = [x["name"] for x in f]
    assert len(namen) == len(set(namen)), [n for n in namen if namen.count(n) > 1]
    return f


PLATZ_ORIGINAL = {"links": "Left", "rechts": "Right", "mitte": "Mid", "seite": "Side"}
PLATZ_EIGEN = {"links": "Links", "rechts": "Rechts", "mitte": "Mitte", "seite": "Seite"}


def schritte_original(x):
    """Einstellung für Pro-Q 4."""
    s = []
    for i, b in enumerate(x["baender"]):
        o = 23 * i
        s += [{"p": o + 0, "text": "Used"}, {"p": o + 5, "text": ARTEN[b["art"]][0]}, {"p": o + 2, "text": f"{b['f']:g} Hz"}, {"p": o + 4, "text": f"{b['q']:g}"}]
        if ARTEN[b["art"]][2]:
            s.append({"p": o + 3, "text": f"{b['gain']:g} dB"})
        s.append({"p": o + 6, "text": "Brickwall" if b["flanke"] == "brickwall" else f"{b['flanke']:g}"})
        if b.get("platz"):
            s.append({"p": o + 7, "text": PLATZ_ORIGINAL[b["platz"]]})
    if x.get("pan_ms"):
        s.append({"p": 558, "normiert": 1.0})
    m = MODI[x["modus"]]
    if m[0] != 0.0:
        s.append({"p": 552, "normiert": m[0]})
    if m[1] is not None:
        s.append({"p": 553, "normiert": m[1]})
    if x["charakter"] != "clean":
        s.append({"p": 554, "normiert": CHARAKTER[x["charakter"]][0]})
    if x["auto"]:
        s.append({"p": 561, "normiert": 1.0})
    if x["skala"] is not None:
        s.append({"p": 555, "normiert": x["skala"] / 200.0})
    if x["ausgang"] is not None:
        # 0,25 = −18 dB, 0,5 = 0 dB, 1 = +36 dB, dazwischen linear
        s.append({"p": 556, "normiert": 0.5 + x["ausgang"] / 72.0})
    if x["pan"] is not None:
        s.append({"p": 557, "normiert": x["pan"]})
    return s


def schritte_eigen(x):
    """Einstellung für den Kanal-EQ: dieselben angezeigten Werte, Q in der Zählung des Vorbilds."""
    s = []
    for i, b in enumerate(x["baender"]):
        o, e = 16 + 16 * i, 400 + 16 * i
        s += [{"p": e + 0, "text": ARTEN[b["art"]][1]}, {"p": o + 3, "text": f"{b['f']:g}"}, {"p": o + 5, "text": f"{b['q'] * Q_FAKTOR:.9g}"}]
        if ARTEN[b["art"]][2]:
            s.append({"p": o + 4, "text": f"{b['gain']:g}"})
        if b["flanke"] == "brickwall":
            s.append({"p": e + 1, "text": "An"})
        else:
            # Zwischenflanken, die der Kanal-EQ nicht hat: die nächste Stufe darunter
            stufe = max([st for st in (6, 12, 18, 24, 36, 48, 72, 96) if st <= b["flanke"]] or [6])
            s.append({"p": o + 6, "text": f"{stufe:g} dB/Okt"})
        if b.get("platz"):
            s.append({"p": o + 7, "text": PLATZ_EIGEN[b["platz"]]})
    if x.get("pan_ms"):
        s.append({"p": 7, "text": "Mitte/Seite"})
    m = MODI[x["modus"]]
    if x["modus"] != "zl":
        s.append({"p": 2, "text": m[2]})
    if m[3] is not None:
        s.append({"p": 3, "text": m[3]})
    if x["charakter"] != "clean":
        s.append({"p": 4, "text": CHARAKTER[x["charakter"]][1]})
    if x["auto"]:
        s.append({"p": 5, "text": "An"})
    if x["skala"] is not None:
        s.append({"p": 1, "text": f"{x['skala'] / 100.0:g}"})
    if x["ausgang"] is not None:
        s.append({"p": 0, "text": f"{x['ausgang']:g}"})
    if x["pan"] is not None:
        s.append({"p": 6, "text": f"{(x['pan'] - 0.5) * 2:g}"})
    return s


def schritte_trocken(x):
    """Probelauf mit dem Kanal-EQ, wie er vor dem Ausbau war: nur die alten Parameter."""
    alt = {"glocke": "Glocke", "tiefenshelf": "Tiefen-Shelf", "hoehenshelf": "Höhen-Shelf", "hochpass": "Hochpass", "tiefpass": "Tiefpass", "kerbe": "Kerbe", "bandpass": "Bandpass"}
    s = []
    for i, b in enumerate(x["baender"]):
        o = 16 + 16 * i
        s += [{"p": o + 2, "text": alt.get(b["art"], "Kippe")}, {"p": o + 3, "text": f"{b['f']:g}"}, {"p": o + 5, "text": f"{b['q'] * Q_FAKTOR:.9g}"}]
        if ARTEN[b["art"]][2]:
            s.append({"p": o + 4, "text": f"{b['gain']:g}"})
        if b["flanke"] in (6, 12, 18, 24, 36, 48, 72, 96):
            s.append({"p": o + 6, "text": f"{b['flanke']:g} dB/Okt"})
    if x["skala"] is not None:
        s.append({"p": 1, "text": f"{x['skala'] / 100.0:g}"})
    if x["ausgang"] is not None:
        s.append({"p": 0, "text": f"{x['ausgang']:g}"})
    return s


GERAETE = {
    "original2": ("proq4", {"spec": "vst3:~/.vst3/yabridge/FabFilter Pro-Q 4.vst3", "halten": True}, None),
    "eigen2": ("kanal_eq", {"spec": "eigen:kanal-eq"}, None),
    "trocken": ("kanal_eq", {"spec": "eigen:kanal-eq", "halten": True}, schritte_trocken),
    "original": ("proq4", {"spec": "vst3:~/.vst3/yabridge/FabFilter Pro-Q 4.vst3", "halten": True}, schritte_original),
    "eigen": ("kanal_eq", {"spec": "eigen:kanal-eq"}, schritte_eigen),
}


def main():
    geraet = sys.argv[1] if len(sys.argv) > 1 else "eigen"
    nur = sys.argv[2:] if len(sys.argv) > 2 else None
    kandidat, angabe, schritte = GERAETE[geraet]
    zweiter = geraet.endswith("2")
    if zweiter:
        schritte = schritte_original if geraet == "original2" else schritte_eigen
    ziel = Path("target/messplatz/q1") / geraet
    liste = []
    for x in faelle2() if zweiter else faelle():
        if nur and not any(t in x["name"] for t in nur):
            continue
        d = {"name": x["name"], "messung": x["messung"], "einstellung": {kandidat: schritte(x)}}
        if x["rate"]:
            d["abtastrate"] = x["rate"]
        if x.get("kanaele"):
            d["kanaele"] = x["kanaele"]
        liste.append(d)
    reihe = {
        "aus": str(ziel), "titel": f"Q1: Bandformen und Phasenmodi ({geraet})",
        "einleitung": "Referenzreihe für OSY-59 (Auftrag 0291, Paket Q1). 48 kHz, wenn der Name keine andere Abtastrate nennt.",
        "abtastrate": 48000, "blockgroesse": 512, "rohdaten": True, "kandidaten": {kandidat: angabe}, "faelle": liste,
    }
    ziel.mkdir(parents=True, exist_ok=True)
    (ziel / "reihe.json").write_text(json.dumps(reihe, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"{len(liste)} Fälle nach {ziel / 'reihe.json'}")


if __name__ == "__main__":
    main()
