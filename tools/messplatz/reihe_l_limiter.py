#!/usr/bin/env python3
"""Paket L (OSY-60): Messreihe für den Abgleich des Limiters mit FabFilter Pro-L 2.

Erzeugt eine Reihe für `osynth-messplatz reihe`. Dieselbe Fallliste gilt für das Original
(`--kandidat original`, ein Prozessstart für alle Fälle, `"halten": true`) und für den eigenen
Limiter (`--kandidat eigen`). Die Fälle sind nach Stil geordnet.

    python3 tools/messplatz/reihe_l_limiter.py --kandidat original \
        --aus target/messplatz/l-limiter/referenz > target/messplatz/l-limiter/reihe-original.json
    python3 tools/messplatz/reihe_l_limiter.py --kandidat eigen \
        --aus target/messplatz/l-limiter/eigen > target/messplatz/l-limiter/reihe-eigen.json

Alle Parameter des Originals werden normiert gesetzt (kein Suchen über die Anzeige, damit kein
Fall an einer Schreibweise scheitert). Was die Zahlen bedeuten, steht in
`docs/messungen/messplatz/osy87/prol2-parameter.txt` und im Bericht des Pakets.

Grundeinstellung jedes Falls (wie der Zustand nach dem Öffnen in OSY-87): Lookahead 0,18 ms,
Attack 275 ms, Release 400 ms, Kopplung 75 % / 100 %, True Peak an, Überabtastung aus,
Verstärkung +12 dB, Deckel −1 dBTP.
"""
import argparse
import json
import sys
from pathlib import Path

HOME = Path.home()
ORIGINAL = f"vst3:{HOME}/.vst3/yabridge/FabFilter Pro-L 2.vst3"

# Stile des Originals in der Reihenfolge seines Parameters (ID 1, 8 Stufen)
STILE = ["transparent", "punchy", "dynamic", "allround", "aggressive", "modern", "bus", "safe"]
# eigener Stil je Stil des Originals (Index in `LimiterStil::ALLE`); siehe `osynth_modell::LimiterStil`
EIGEN_STIL = {
    "transparent": 1, "punchy": 5, "dynamic": 2, "allround": 6,
    "aggressive": 3, "modern": 0, "bus": 7, "safe": 4,
}
# Wortbreite: Stufe des Originals (0 Aus, 1 … 5 = 16, 18, 20, 22, 24 Bit) → Stufe von `LimiterDither`
EIGEN_DITHER = {0: 0, 1: 1, 2: 3, 3: 4, 4: 5, 5: 2}
OS_NAMEN = ["aus", "2x", "4x", "8x", "16x", "32x"]

# Release des Originals: normierter Wert → Anzeige (in der Referenzreihe gelesen: der Reglerweg
# ist (19 · n)³ ms bis etwa 5 s, das Ende liegt bei 10 s)
RELEASE_NORMIERT = {"r000": 0.0, "r020": 0.2, "r039": 0.387798, "r060": 0.6, "r100": 1.0}
RELEASE_MS = {"r000": 0.0, "r020": 54.87, "r039": 400.0, "r060": 1481.0, "r100": 10000.0}

GRUND = dict(stil="modern", lookahead_ms=0.18, attack_ms=275.0, release="r039", link_t=0.75, link_r=1.0,
             os=0, tp=True, dither=0, shaping=2, dc=False, unity=False, audition=False,
             gain_db=12.0, out_db=-1.0)


def original_schritte(e):
    """Logische Einstellung → Parameter des Originals (alle normiert)."""
    return [
        {"p": 1, "normiert": round(STILE.index(e["stil"]) / 7, 6)},
        {"p": 2, "normiert": round(e["lookahead_ms"] / 5.0, 6)},
        {"p": 3, "normiert": round((e["attack_ms"] / 10000.0) ** 0.25, 6)},
        {"p": 4, "normiert": RELEASE_NORMIERT[e["release"]]},
        {"p": 5, "normiert": round(e["link_t"] / 2.0, 6)},
        {"p": 6, "normiert": round(e["link_r"] / 2.0, 6)},
        {"p": 9, "normiert": round(e["os"] / 5, 6)},
        {"p": 10, "normiert": 1.0 if e["tp"] else 0.0},
        {"p": 11, "normiert": round(e["dither"] / 5, 6)},
        {"p": 12, "normiert": round(e["shaping"] / 3, 6)},
        {"p": 13, "normiert": 1.0 if e["dc"] else 0.0},
        {"p": 14, "normiert": 0.0},
        {"p": 15, "normiert": 1.0 if e["unity"] else 0.0},
        {"p": 16, "normiert": 1.0 if e["audition"] else 0.0},
        {"p": 0, "normiert": round(e["gain_db"] / 30.0, 6)},
        {"p": 18, "normiert": round(1.0 + e["out_db"] / 30.0, 6)},
    ]


def eigen_schritte(e, alt):
    """Logische Einstellung → Parameter des eigenen Limiters (`limiter_param`).

    `alt`: Stand vor Paket L (fünf Stile, Überabtastung bis 8×, Dither 16/24 Bit), nur für den
    Trockenlauf der Fallliste.
    """
    def t(p, wert):
        return {"p": p, "text": str(wert)}

    if alt:
        stil = {"transparent": 1, "punchy": 2, "dynamic": 2, "allround": 1, "aggressive": 3, "modern": 0, "bus": 2, "safe": 4}[e["stil"]]
        return [
            t(2, stil), t(3, min(e["lookahead_ms"], 5.0)),
            t(4, min(max(e["attack_ms"], 10.0), 1000.0)), t(5, min(max(RELEASE_MS[e["release"]], 10.0), 1000.0)),
            t(6, min(e["link_t"], 1.0)), t(7, min(e["link_r"], 1.0)),
            t(8, min(e["os"], 3)), t(9, int(e["tp"])), t(10, int(e["dc"])),
            t(11, 1 if e["dither"] == 5 else (2 if e["dither"] == 1 else 0)),
            t(12, int(e["unity"])), t(0, e["gain_db"]), t(1, e["out_db"]),
        ]
    # Stil, Überabtastung, Dither, Deckel, Attack und Release über die Parameter mit den vollen
    # Listen und Bereichen (16 … 21); die alten IDs 2, 8, 11, 1, 4, 5 kennen nur den Stand vor OSY-60
    return [
        t(16, EIGEN_STIL[e["stil"]]), t(3, e["lookahead_ms"]),
        t(20, e["attack_ms"]), t(21, RELEASE_MS[e["release"]]),
        t(6, min(e["link_t"], 1.0)), t(7, min(e["link_r"], 1.0)),
        t(17, e["os"]), t(9, int(e["tp"])), t(10, int(e["dc"])),
        t(18, EIGEN_DITHER[e["dither"]]), t(14, e["shaping"]),
        t(12, int(e["unity"])), t(13, int(e["audition"])),
        t(0, e["gain_db"]), t(19, e["out_db"]),
    ]


def faelle():
    """Fallliste: (name, messung, abweichung von GRUND)."""
    f = []

    def fall(name, messung, **abw):
        e = dict(GRUND)
        e.update(abw)
        f.append((name, messung, e))

    def kenn(periode=48, schritt=1.0, ein=1.0):
        return {"art": "kennlinie", "periode": periode, "von_dbfs": -30.0, "bis_dbfs": 0.0, "schritt_db": schritt, "einschwingen_s": ein, "fenster_s": 0.1}

    def harm(frequenzen, pegel):
        return {"art": "harmonische", "frequenzen_hz": frequenzen, "pegel_dbfs": pegel}

    def sprung(periode, pegel, dauer):
        return {"art": "sprung", "periode": periode, "pegel_dbfs": pegel, "dauer_s": dauer}

    def impuls(laenge=0.25):
        return {"art": "frequenzgang", "laenge_s": laenge, "hoehe": 0.25}

    N, H = -24.0, -2.0  # unter der Schwelle / 10 dB darüber (bei +12 dB Verstärkung)

    # --- Bereiche der Regler (Anzeige bei normiert 0, ¼, ½, ¾, 1 steht danach in fall.json) -----
    # (eigener Fall je Stützstelle; nur das Original, der eigene Limiter überspringt sie)
    # Diese Fälle setzen die Regler direkt, siehe `reihe()`.

    for s in STILE:
        # Latenz und Impulsantwort unter der Schwelle: True Peak × Überabtastung
        for tp in (True, False):
            for os_i, os_n in enumerate(OS_NAMEN):
                fall(f"{s}_latenz_tp{int(tp)}_{os_n}", impuls(), stil=s, tp=tp, os=os_i, gain_db=0.0, out_db=0.0)
        # statische Kennlinie 1 kHz
        fall(f"{s}_kennlinie", kenn(), stil=s)
        # Obertöne und Aliasing: 8 Frequenzen × 3 Pegel (3, 6 und 12 dB Begrenzung), dazu fast fs/4
        fall(f"{s}_harm", harm([50, 100, 200, 500, 1000, 2000, 5000, 10000], [-9.0, -6.0, 0.0]), stil=s)
        fall(f"{s}_harm_fs4", harm([11999.0], [-6.0, 0.0]), stil=s)
        fall(f"{s}_harm_4x", harm([1000, 5000, 10000, 11999.0], [-6.0, 0.0]), stil=s, os=2)
        # Sprünge: der Fall aus OSY-87 (1 kHz, 0,5 s über der Schwelle)
        fall(f"{s}_sprung_1k", sprung(48, [N, H, N], [0.2, 0.5, 1.5]), stil=s)
        # Programmabhängigkeit: Überschreitungen von 1 ms bis 3 s, Träger 6 kHz (keine Spitzen
        # zwischen den Samples, Halbwelle kürzer als das Lookahead)
        fall(f"{s}_burst_6k", sprung(8, [N, H, N, H, N, H, N, H, N, H, N], [0.3, 0.001, 1.0, 0.01, 1.5, 0.1, 2.0, 1.0, 3.0, 3.0, 4.0]), stil=s)
        # dasselbe bei 3 dB Überschreitung
        fall(f"{s}_burst_6k_3db", sprung(8, [N, -9.0, N, -9.0, N], [0.3, 0.01, 1.5, 1.0, 3.0]), stil=s)
        # Träger 1 kHz und 100 Hz: wie viel regelt die Transientenstufe je Halbwelle
        fall(f"{s}_burst_1k", sprung(48, [N, H, N, H, N], [0.3, 0.1, 2.0, 2.0, 3.0]), stil=s)
        fall(f"{s}_burst_100", sprung(480, [N, H, N], [0.3, 2.0, 3.0]), stil=s)
        # Release über den Stellbereich
        for r, lang in (("r000", 2.0), ("r020", 2.0), ("r060", 6.0), ("r100", 8.0)):
            fall(f"{s}_release_{r}", sprung(8, [N, H, N, H, N], [0.3, 0.01, 2.0, 1.0, lang]), stil=s, release=r)
        # Attack über den Stellbereich
        for a_name, a_ms in (("a0", 0.0), ("a20", 20.0), ("a2000", 2000.0)):
            fall(f"{s}_attack_{a_name}", sprung(8, [N, H, N, H, N], [0.3, 0.01, 2.0, 1.0, 3.0]), stil=s, attack_ms=a_ms)
        # Lookahead über den Stellbereich: Träger 1 kHz (Form der Transiente) und 6 kHz
        for l_name, l_ms in (("l0", 0.0), ("l1", 1.0), ("l5", 5.0)):
            fall(f"{s}_lookahead_{l_name}_1k", sprung(48, [N, H, N], [0.3, 0.5, 1.5]), stil=s, lookahead_ms=l_ms)
            fall(f"{s}_lookahead_{l_name}_6k", sprung(8, [N, H, N, H, N], [0.3, 0.01, 1.5, 0.5, 1.5]), stil=s, lookahead_ms=l_ms)
            fall(f"{s}_lookahead_{l_name}_harm", harm([100, 1000, 5000], [-6.0]), stil=s, lookahead_ms=l_ms)

    # --- Überabtastung: alle Stufen an drei Stilen ------------------------------------------------
    for s in ("transparent", "aggressive", "modern"):
        for os_i in (1, 3, 4, 5):
            fall(f"os_{s}_{OS_NAMEN[os_i]}", harm([1000, 5000, 10000, 11999.0], [-6.0, 0.0]), stil=s, os=os_i)
    # --- True Peak aus: Sample-Deckel, wahre Spitze darf darüber liegen -----------------------------
    for s in ("transparent", "modern"):
        fall(f"tp_aus_{s}_harm", harm([1000, 5000, 11999.0], [-6.0, 0.0]), stil=s, tp=False)
        fall(f"tp_aus_{s}_harm_4x", harm([1000, 5000, 11999.0], [-6.0, 0.0]), stil=s, tp=False, os=2)
        fall(f"tp_aus_{s}_kennlinie", kenn(schritt=2.0, ein=0.5), stil=s, tp=False)
    # --- Attack und Release: Wirkung auf den eingeschwungenen Klirr ---------------------------------
    for s in ("transparent", "modern"):
        fall(f"klirr_{s}_a0", harm([100, 1000], [-6.0]), stil=s, attack_ms=0.0)
        fall(f"klirr_{s}_a2000", harm([100, 1000], [-6.0]), stil=s, attack_ms=2000.0)
        fall(f"klirr_{s}_r000", harm([100, 1000], [-6.0]), stil=s, release="r000")
        fall(f"klirr_{s}_r100", harm([100, 1000], [-6.0]), stil=s, release="r100")
    # --- Dither: Rauschen nach einem Impuls unter der Schwelle (4 s), je Bit-Tiefe und Form -------
    for d in (1, 2, 3, 4, 5):
        fall(f"dither_d{d}_n2", impuls(4.0), dither=d, shaping=2, gain_db=0.0, out_db=0.0)
    for d in (1, 5):
        for n in (0, 1, 3):
            fall(f"dither_d{d}_n{n}", impuls(4.0), dither=d, shaping=n, gain_db=0.0, out_db=0.0)
    # Dither am Deckel: bleibt der Ausgang unter dem Deckel?
    for n in (0, 2, 3):
        fall(f"dither_deckel_n{n}", harm([1000, 11999.0], [0.0]), dither=5, shaping=n)
    # --- 1:1 Abhören und Abhören der Begrenzung ---------------------------------------------------
    fall("unity_kennlinie", kenn(schritt=3.0, ein=0.5), unity=True)
    fall("audition_kennlinie", kenn(schritt=3.0, ein=0.5), audition=True)
    fall("audition_sprung", sprung(48, [N, H, N], [0.2, 0.5, 1.0]), audition=True)
    # --- DC-Filter (Gegenprobe zu OSY-87) ----------------------------------------------------------
    fall("dc_an", impuls(2.0), dc=True, gain_db=0.0, out_db=0.0)
    # Reihenfolge: zuerst alles, was die gemeldete Latenz gegenüber dem Zustand nach dem Öffnen
    # nicht ändert (Standardstil, True Peak an, Überabtastung aus), dann der Rest. Meldet das
    # Original eine Latenzänderung zu spät, scheitert so erst ein Fall aus dem zweiten Teil.
    def rang(eintrag):
        e = eintrag[2]
        return 0 if (e["stil"] == "modern" and e["tp"] and e["os"] == 0) else (1 if e["stil"] == "modern" else 2)
    f.sort(key=rang)
    return f


def bereichs_faelle():
    """Nur Original: Regler auf normiert 0, ¼, ½, ¾, 1; die Anzeige steht danach in fall.json."""
    aus = []
    for name, n in (("000", 0.0), ("025", 0.25), ("050", 0.5), ("075", 0.75), ("100", 1.0)):
        schritte = [{"p": p, "normiert": n} for p in (2, 3, 4, 5, 6)]
        aus.append((f"bereich_{name}", {"art": "frequenzgang", "laenge_s": 0.25, "hoehe": 0.25}, schritte))
    return aus


def reihe(kandidat, aus, alt):
    eigen = kandidat == "eigen"
    kname = "limiter" if eigen else "prol2"
    spec = {"spec": "eigen:limiter"} if eigen else {"spec": ORIGINAL, "halten": True}
    liste = []
    if not eigen:
        for name, messung, schritte in bereichs_faelle():
            liste.append({"name": name, "messung": messung, "einstellung": {kname: schritte}})
    for name, messung, e in faelle():
        schritte = eigen_schritte(e, alt) if eigen else original_schritte(e)
        liste.append({"name": name, "messung": messung, "einstellung": {kname: schritte}})
    return {
        "aus": aus,
        "abtastrate": 48000,
        "blockgroesse": 512,
        "rohdaten": True,
        "titel": "Paket L: Limiter gegen Pro-L 2" + (" (eigener Limiter)" if eigen else " (Referenz)"),
        "einleitung": "Erzeugt von tools/messplatz/reihe_l_limiter.py. Offline, stumm.",
        "kandidaten": {kname: spec},
        "faelle": liste,
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--kandidat", choices=["original", "eigen"], required=True)
    ap.add_argument("--aus", required=True)
    ap.add_argument("--alt", action="store_true", help="eigener Limiter im Stand vor Paket L (Trockenlauf)")
    ap.add_argument("--zaehlen", action="store_true")
    a = ap.parse_args()
    r = reihe(a.kandidat, a.aus, a.alt)
    if a.zaehlen:
        sek = 0.0
        for f in r["faelle"]:
            m = f["messung"]
            if m["art"] == "sprung":
                sek += sum(m["dauer_s"])
            elif m["art"] == "kennlinie":
                sek += ((m["bis_dbfs"] - m["von_dbfs"]) / m["schritt_db"] + 1) * (m["einschwingen_s"] + m["fenster_s"])
            elif m["art"] == "harmonische":
                sek += len(m["frequenzen_hz"]) * len(m["pegel_dbfs"]) * 2.5 * 65536 / 48000
            else:
                sek += m["laenge_s"] + 0.1
        print(f"{len(r['faelle'])} Fälle, {sek / 60:.1f} min Signal", file=sys.stderr)
        return
    json.dump(r, sys.stdout, indent=1)


if __name__ == "__main__":
    main()
