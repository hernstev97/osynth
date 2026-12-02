#!/usr/bin/env python3
"""Paket L (OSY-60): zweite Messreihe Limiter gegen Pro-L 2 mit den Messarten aus Paket M.

Deckt in einer Reihe ab: wahre Spitze (`spitzen`) je Stil und Überabtastung mit Programm,
Sinus bei fs/4 und Wechselfolge; Lautheit (`lautheit`) mit Ziel −14 LUFS; Aliasing über die
Frequenz (`aliasprofil`) und zwei Töne (`zweiton`) je Überabtastung; Kopplung der Kanäle
(`band`, Auslöser nur links); Dither am Deckel; ganz am Ende die Sidechain als Auslöser.

    python3 tools/messplatz/reihe_l_limiter2.py --kandidat original --aus target/messplatz/l-limiter/referenz2
    python3 tools/messplatz/reihe_l_limiter2.py --kandidat eigen --aus target/messplatz/l-limiter/eigen2

Die Reihenfolge ist nach Wichtigkeit: Scheitert ein Fall am Original, bricht der Wachhund
(`reihe_wachhund.py`) ab, und alles davor ist gemessen. Die Fälle mit Sidechain stehen am Ende,
weil erst der Lauf zeigt, ob der Plugin-Prozess dem Original einen Neben-Eingang gibt.
"""
import argparse
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from reihe_l_limiter import GRUND, ORIGINAL, OS_NAMEN, STILE, eigen_schritte, original_schritte  # noqa: E402

# Verstärkung, mit der das Programmsignal (pegel_db 0) am Ausgang bei etwa −14 LUFS landet
GAIN_ZIEL_DB = 10.0


def faelle():
    f = []

    def fall(name, messung, kanaele=None, ausgaenge=None, sidechain=False, **abw):
        e = dict(GRUND)
        e.update(abw)
        f.append((name, messung, e, kanaele, ausgaenge, sidechain))

    programm = lambda dauer: {"form": "programm", "dauer_s": dauer}
    spitzen = lambda quelle: {"art": "spitzen", "quelle": quelle, "deckel_dbtp": -1.0}
    sinus45 = {"form": "sinus", "frequenz_hz": 12000, "phase_grad": 45, "pegel_dbfs": -3, "dauer_s": 2}
    wechsel = {"form": "wechsel", "halb": 8, "pegel_dbfs": -3}

    # 1. Wahre Spitze je Stil: Programm (20 s, +12 dB Verstärkung: bis 9 dB Begrenzung)
    for s in STILE:
        fall(f"{s}_spitzen_programm", spitzen(programm(20)), stil=s)
    for s in STILE:
        fall(f"{s}_spitzen_programm_4x", spitzen(programm(20)), stil=s, os=2)
    # boshafte Signale: fs/4 bei 45° (Samples 3 dB unter der Spitze), Wechselfolge mit Phasensprung
    for s in STILE:
        fall(f"{s}_spitzen_fs4", spitzen(sinus45), stil=s)
        fall(f"{s}_spitzen_wechsel", spitzen(wechsel), stil=s)
    # alle Stufen der Überabtastung an zwei Stilen
    for s in ("modern", "transparent"):
        for os_i in (1, 3, 4, 5):
            fall(f"{s}_spitzen_programm_{OS_NAMEN[os_i]}", spitzen(programm(20)), stil=s, os=os_i)
    # True Peak aus: Sample-Deckel, die wahre Spitze liegt darüber
    for s in ("modern", "transparent"):
        fall(f"{s}_spitzen_programm_tp_aus", spitzen(programm(20)), stil=s, tp=False)
        fall(f"{s}_spitzen_programm_tp_aus_4x", spitzen(programm(20)), stil=s, tp=False, os=2)
        # Lookahead 0 (hartes Abschneiden) mit True Peak: die Stufe danach muss alles richten
        fall(f"{s}_spitzen_programm_l0", spitzen(programm(20)), stil=s, lookahead_ms=0.0)
    # hohe Verstärkung
    fall("modern_spitzen_programm_gain24", spitzen(programm(20)), gain_db=24.0)

    # 2. Lautheit: Programm 30 s, Ziel −14 LUFS ± 1 LU, Deckel −1 dBTP
    lautheit = {"art": "lautheit", "quelle": programm(30), "ziel_lufs": -14.0, "toleranz_lu": 1.0, "deckel_dbtp": -1.0}
    for s in STILE:
        fall(f"{s}_lautheit", lautheit, stil=s, gain_db=GAIN_ZIEL_DB)
    # ohne Verstärkung und ohne Deckel: Lautheit des Programmsignals selbst (−21,5 LUFS)
    fall("modern_lautheit_gain0", {"art": "lautheit", "quelle": programm(30)}, gain_db=0.0, out_db=0.0)
    # Rundfunk: EBU R 128 (−23 LUFS, −1 dBTP) und ATSC A/85 (−24 LUFS, −2 dBTP) über den Deckel
    fall("modern_lautheit_ebu", {"art": "lautheit", "quelle": programm(30), "ziel_lufs": -23.0, "toleranz_lu": 1.0, "deckel_dbtp": -1.0}, gain_db=0.0, out_db=-1.5)
    fall("modern_lautheit_atsc", {"art": "lautheit", "quelle": programm(30), "ziel_lufs": -24.0, "toleranz_lu": 1.0, "deckel_dbtp": -2.0}, gain_db=0.0, out_db=-2.5)
    # so laut es geht (+20 dB): das Programmsignal hat leise Takte, −9 LUFS erreicht es nicht
    fall("modern_lautheit_gain20", {"art": "lautheit", "quelle": programm(30), "ziel_lufs": -9.0, "toleranz_lu": 1.0, "deckel_dbtp": -1.0}, gain_db=20.0)

    # 3. Aliasing über die Frequenz: 6 und 12 dB Begrenzung, je Stufe der Überabtastung
    alias = {"art": "aliasprofil", "pegel_dbfs": [-6.0, 0.0]}
    for s in ("transparent", "aggressive", "modern"):
        for os_i, os_n in enumerate(OS_NAMEN):
            fall(f"{s}_alias_{os_n}", alias, stil=s, os=os_i)
    for s in ("punchy", "dynamic", "allround", "bus", "safe"):
        fall(f"{s}_alias_aus", alias, stil=s)
        fall(f"{s}_alias_4x", alias, stil=s, os=2)
    # hartes Abschneiden (Lookahead 0): hier zählt die Überabtastung am meisten
    for os_i in (0, 2, 5):
        fall(f"transparent_alias_l0_{OS_NAMEN[os_i]}", alias, stil="transparent", os=os_i, lookahead_ms=0.0, attack_ms=10000.0)

    # 4. Zwei Töne 18 und 19 kHz, zusammen 12 dB über dem Deckel
    zweiton = {"art": "zweiton", "f_a_hz": 18000, "f_b_hz": 19000, "pegel_dbfs": -6.0}
    for s in STILE:
        fall(f"{s}_zweiton_aus", zweiton, stil=s)
        fall(f"{s}_zweiton_4x", zweiton, stil=s, os=2)
    for s in ("transparent", "modern"):
        fall(f"{s}_zweiton_32x", zweiton, stil=s, os=5)

    # 5. Kopplung der Kanäle: Messton 1 kHz unter der Schwelle auf beiden Kanälen, Auslöser
    #    6 kHz nur links (10 ms und 0,5 s lang 10 dB über dem Deckel)
    def band(ziel="haupt", kanal="links"):
        return {"art": "band", "f_mess_hz": 1000, "pegel_mess_dbfs": -30, "f_ausloeser_hz": 6000, "ziel": ziel, "kanal": kanal,
                "pegel_dbfs": [-300, -2, -300, -2, -300], "dauer_s": [0.3, 0.01, 1.0, 0.5, 1.5]}
    for s in ("modern", "transparent"):
        for kt, kr in ((0, 0), (100, 100), (100, 0), (0, 100), (50, 50), (75, 100)):
            fall(f"{s}_kopplung_t{kt}_r{kr}", band(), kanaele="mitte", ausgaenge="lr", stil=s, link_t=kt / 100, link_r=kr / 100)

    # 6. Dither mit 16 Bit am Deckel: bleibt die wahre Spitze unter dem Deckel?
    for n in (0, 2, 3):
        fall(f"dither16_deckel_n{n}", spitzen(programm(10)), dither=1, shaping=n)

    # 7. Sidechain als Auslöser (zuletzt): Auslöser 6 kHz an der Sidechain, Messton im Signal
    for s in ("modern", "transparent"):
        fall(f"{s}_sidechain", band("sidechain", "beide"), stil=s, sidechain=True)
    return f


def reihe(kandidat, aus):
    eigen = kandidat == "eigen"
    kname = "limiter" if eigen else "prol2"
    spec = {"spec": "eigen:limiter"} if eigen else {"spec": ORIGINAL, "halten": True}
    liste = []
    for name, messung, e, kanaele, ausgaenge, sidechain in faelle():
        schritte = eigen_schritte(e, False) if eigen else original_schritte(e)
        if sidechain:
            if eigen:
                schritte.append({"p": 15, "text": "1"})
            else:
                schritte = [s if s["p"] != 14 else {"p": 14, "normiert": 1.0} for s in schritte]
        eintrag = {"name": name, "messung": messung, "einstellung": {kname: schritte}}
        if kanaele:
            eintrag["kanaele"] = kanaele
        if ausgaenge:
            eintrag["ausgaenge"] = ausgaenge
        liste.append(eintrag)
    return {
        "aus": aus,
        "abtastrate": 48000,
        "blockgroesse": 512,
        "rohdaten": True,
        "titel": "Paket L: Limiter gegen Pro-L 2, zweite Reihe" + (" (eigener Limiter)" if eigen else " (Referenz)"),
        "einleitung": "Erzeugt von tools/messplatz/reihe_l_limiter2.py. Offline, stumm.",
        "kandidaten": {kname: spec},
        "faelle": liste,
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--kandidat", choices=["original", "eigen"], required=True)
    ap.add_argument("--aus", required=True)
    a = ap.parse_args()
    r = reihe(a.kandidat, a.aus)
    print(f"{len(r['faelle'])} Fälle", file=sys.stderr)
    json.dump(r, sys.stdout, indent=1)


if __name__ == "__main__":
    main()
