#!/usr/bin/env python3
"""Messreihen für die Multiband-Dynamik (OSY-61): Vorbild Pro-MB und eigenes Gerät.

Die Fälle stehen hier einmal, unabhängig vom Kandidaten (Bänder, Regler, Messart). Daraus
entstehen drei Dateien, zwei davon unter `docs/messungen/messplatz/mb-multiband/`:

* `referenz/reihe.json`: dieselben Fälle für das Vorbild (`"halten": true`, ein Prozessstart).
  **Nur laufen lassen, wenn es geplant ist** (jede Ladung stört, höchstens zwei Läufe).
* `target/messplatz/mb-probe/reihe.json`: dieselben Messungen mit `echo` (Trockenprobe: Format,
  Dauer, Ablauf; nicht im Repo).
* `eigen/reihe.json`: dieselben Fälle für `eigen:multiband` (Ergebnis nach `target/messplatz/mb-eigen`).

Aufruf: `python3 tools/messplatz/reihe_mb_multiband.py` schreibt alle drei Dateien.
Danach z. B. `target/release/osynth-messplatz reihe docs/messungen/messplatz/mb-multiband/eigen/reihe.json`.
"""
import json
import math
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
ZIEL = ROOT / "docs/messungen/messplatz/mb-multiband"
PROMB = f"vst3:{Path.home()}/.vst3/yabridge/FabFilter Pro-MB.vst3"

# ---------------------------------------------------------------------------
# Fälle, unabhängig vom Kandidaten
# ---------------------------------------------------------------------------


def band(lo, hi, **kw):
    """Ein Band. Fehlende Angaben = Werkseinstellung des Vorbilds (Schwelle −18 dB, Bereich 0 dB,
    Ratio 4:1, Attack/Release 20 %, Knie 24 dB, Lookahead 1 ms, Pegel 0 dB, Flanken 24 dB/Okt)."""
    b = {"lo": lo, "hi": hi}
    b.update(kw)
    return b


def fall(name, messung, baender, **kw):
    f = {"name": name, "messung": messung, "baender": baender}
    f.update(kw)
    return f


def fg(laenge=1.0):
    return {"art": "frequenzgang", "laenge_s": laenge}


def kennlinie(periode=48, von=-60.0, bis=0.0, schritt=2.0, einschwingen=0.8):
    return {"art": "kennlinie", "periode": periode, "von_dbfs": von, "bis_dbfs": bis, "schritt_db": schritt, "einschwingen_s": einschwingen, "fenster_s": 0.1}


def sprung(pegel=(-36.0, -6.0, -36.0), dauer=(0.3, 1.0, 3.0), periode=48):
    return {"art": "sprung", "periode": periode, "pegel_dbfs": list(pegel), "dauer_s": list(dauer)}


MODI = ["dyn", "lin", "min"]


def faelle():
    f = []

    # --- N: neutral (Bereich 0 dB): Summe der Bänder, Betrag und Phase je Modus -------------
    neutral = {
        "1band": [band(200, 2000)],
        "2nebeneinander": [band(100, 1000), band(1000, 8000)],
        "2luecke": [band(100, 400), band(2000, 8000)],
        "4ganz": [band(30, 120), band(120, 1000), band(1000, 6000), band(6000, 30000)],
        "6gemischt": [band(30, 80), band(80, 250), band(500, 1000), band(1000, 3000), band(5000, 9000), band(12000, 30000)],
    }
    for m in MODI:
        for n, b in neutral.items():
            f.append(fall(f"n_{m}_{n}", fg(), b, modus=m))
    for s in [6, 12, 18, 36, 48]:
        f.append(fall(f"n_min_1band_flanke{s}", fg(), [band(200, 2000, slo=s, shi=s)], modus="min"))
    f.append(fall("n_min_1band_flanke12_48", fg(), [band(200, 2000, slo=12, shi=48)], modus="min"))
    f.append(fall("n_dyn_1band_flanke48", fg(), [band(200, 2000, slo=48, shi=48)], modus="dyn"))
    f.append(fall("n_lin_1band_flanke48", fg(), [band(200, 2000, slo=48, shi=48)], modus="lin"))

    # --- F: Flanken, statisch über den Bandpegel --------------------------------------------
    for m in MODI:
        for p in [-12, -6, 6, 12]:
            f.append(fall(f"f_{m}_pegel{p:+d}", fg(), [band(200, 2000, pegel=p)], modus=m))
        f.append(fall(f"f_{m}_pegel_min", fg(), [band(200, 2000, pegel_n=0.0)], modus=m))
        for s in [6, 12, 18, 36, 48]:
            f.append(fall(f"f_{m}_flanke{s}_pegel-12", fg(), [band(200, 2000, slo=s, shi=s, pegel=-12)], modus=m))
        f.append(fall(f"f_{m}_flanke12_48_pegel-12", fg(), [band(200, 2000, slo=12, shi=48, pegel=-12)], modus=m))
        f.append(fall(f"f_{m}_schmal_pegel-12", fg(), [band(1000, 1500, pegel=-12)], modus=m))
        for i, sm in enumerate([1.0 / 3.0, 2.0 / 3.0, 1.0]):
            f.append(fall(f"f_{m}_solostumm{i + 1}", fg(), [band(200, 2000, solo_stumm_n=sm)], modus=m))
        f.append(fall(f"f_{m}_2neben_-6_-6", fg(), [band(200, 1000, pegel=-6), band(1000, 5000, pegel=-6)], modus=m))
        f.append(fall(f"f_{m}_2neben_-6_+6", fg(), [band(200, 1000, pegel=-6), band(1000, 5000, pegel=6)], modus=m))
    f.append(fall("f_dyn_2neben_-12_-12", fg(), [band(200, 1000, pegel=-12), band(1000, 5000, pegel=-12)], modus="dyn"))
    f.append(fall("f_dyn_3neben_-6", fg(), [band(100, 500, pegel=-6), band(500, 2000, pegel=-6), band(2000, 8000, pegel=-6)], modus="dyn"))
    f.append(fall("f_dyn_2neben_flanke12_48_-6", fg(), [band(200, 1000, pegel=-6, shi=12), band(1000, 5000, pegel=-6, slo=12, shi=48)], modus="dyn"))
    f.append(fall("f_dyn_pegel_max", fg(), [band(200, 2000, pegel_n=1.0)], modus="dyn"))
    f.append(fall("f_dyn_pegel-12_mix50", fg(), [band(200, 2000, pegel=-12)], modus="dyn", mix_n=0.25))
    f.append(fall("f_dyn_pegel-12_mix200", fg(), [band(200, 2000, pegel=-12)], modus="dyn", mix_n=1.0))
    for m in ["dyn", "min"]:
        f.append(fall(f"f_{m}_rand_unten_pegel-12", fg(), [band(30, 500, pegel=-12)], modus=m))
        f.append(fall(f"f_{m}_rand_oben_pegel-12", fg(), [band(5000, 30000, pegel=-12)], modus=m))
    f.append(fall("f_dyn_band_aus_pegel-12", fg(), [band(200, 2000, pegel=-12, zustand=0.0)], modus="dyn"))
    # Flanke über den Reglerweg (normiert): zeigt Skala und ob stufenlos
    for i in range(9):
        n = i / 8.0
        f.append(fall(f"f_dyn_flanke_n{i}_pegel-12", fg(), [band(200, 2000, slo_n=n, shi_n=n, pegel=-12)], modus="dyn"))

    # --- K: statische Kennlinie (1 kHz im Band 200–2000 Hz) ---------------------------------
    grund = dict(schwelle=-30.0, knie=0.0, bereich=-30.0)
    for i, rn in enumerate([0.0, 0.2, 0.4, 0.6, 0.8, 1.0]):
        f.append(fall(f"k_komp_ratio_n{i}", kennlinie(), [band(200, 2000, ratio_n=rn, **grund)]))
    for i, kn in enumerate([0.25, 0.5, 0.75, 1.0]):
        f.append(fall(f"k_komp_knie_n{i + 1}", kennlinie(), [band(200, 2000, ratio=4, schwelle=-30.0, bereich=-30.0, knie_n=kn)]))
    for r in [-6, -12, -20]:
        f.append(fall(f"k_komp_bereich{r}", kennlinie(), [band(200, 2000, ratio=4, schwelle=-30.0, knie=0.0, bereich=r)]))
    f.append(fall("k_komp_bereich-12_knie24", kennlinie(), [band(200, 2000, ratio=4, schwelle=-30.0, knie=24.0, bereich=-12)]))
    f.append(fall("k_komp_bereich-12_ratio_max", kennlinie(), [band(200, 2000, ratio_n=1.0, schwelle=-30.0, knie=0.0, bereich=-12)]))
    for r in [6, 12]:
        f.append(fall(f"k_komp_aufwaerts_bereich+{r}", kennlinie(), [band(200, 2000, ratio=4, schwelle=-30.0, knie=0.0, bereich=r)]))
    f.append(fall("k_komp_aufwaerts_bereich+12_knie24", kennlinie(), [band(200, 2000, ratio=4, schwelle=-30.0, knie=24.0, bereich=12)]))
    for r in [-12, -30]:
        f.append(fall(f"k_exp_abwaerts_bereich{r}", kennlinie(), [band(200, 2000, exp=True, ratio=4, schwelle=-30.0, knie=0.0, bereich=r)]))
    for i, rn in [(1, 0.2), (5, 1.0)]:
        f.append(fall(f"k_exp_abwaerts_ratio_n{i}", kennlinie(), [band(200, 2000, exp=True, ratio_n=rn, schwelle=-30.0, knie=0.0, bereich=-30)]))
    f.append(fall("k_exp_abwaerts_knie24", kennlinie(), [band(200, 2000, exp=True, ratio=4, schwelle=-30.0, knie=24.0, bereich=-30)]))
    f.append(fall("k_exp_aufwaerts_bereich+12", kennlinie(), [band(200, 2000, exp=True, ratio=4, schwelle=-30.0, knie=0.0, bereich=12)]))
    for i, rn in [(1, 0.2), (5, 1.0)]:
        f.append(fall(f"k_exp_aufwaerts_ratio_n{i}", kennlinie(), [band(200, 2000, exp=True, ratio_n=rn, schwelle=-30.0, knie=0.0, bereich=12)]))
    for m in ["lin", "min"]:
        f.append(fall(f"k_{m}_komp_ratio4", kennlinie(), [band(200, 2000, ratio=4, **grund)], modus=m))
    f.append(fall("k_komp_ratio4_mix50", kennlinie(), [band(200, 2000, ratio=4, **grund)], mix_n=0.25))
    f.append(fall("k_komp_ratio4_mix200", kennlinie(), [band(200, 2000, ratio=4, **grund)], mix_n=1.0))
    f.append(fall("k_komp_schmal_800_1250", kennlinie(), [band(800, 1250, ratio=4, **grund)]))
    f.append(fall("k_komp_breit_30_30000", kennlinie(), [band(30, 30000, ratio=4, **grund)]))
    # Detektor am Bandrand: Ton bei 2, 3 und 4 kHz, Band bis 2 kHz
    for per in [24, 16, 12]:
        f.append(fall(f"k_komp_rand_periode{per}", kennlinie(periode=per), [band(200, 2000, ratio_n=1.0, **grund)]))

    # --- S: Sprungantwort (1 kHz, −36 → −6 → −36 dBFS) ---------------------------------------
    sg = dict(schwelle=-18.0, ratio=4, knie=0.0, bereich=-30.0, lookahead=0.0)
    for a in [0, 5, 10, 20, 35, 50, 75, 100]:
        f.append(fall(f"s_attack{a:03d}_release020", sprung(), [band(200, 2000, attack=a, release=20, **sg)]))
    for r in [0, 5, 10, 35, 50, 75, 100]:
        f.append(fall(f"s_attack020_release{r:03d}", sprung(dauer=(0.3, 1.0, 6.0 if r >= 75 else 3.0)), [band(200, 2000, attack=20, release=r, **sg)]))
    f.append(fall("s_stufe_-30_-12", sprung(pegel=(-30.0, -12.0, -30.0)), [band(200, 2000, attack=20, release=20, **sg)]))
    f.append(fall("s_stufe_-36_0", sprung(pegel=(-36.0, 0.0, -36.0)), [band(200, 2000, attack=20, release=20, **sg)]))
    f.append(fall("s_dauer_kurz_release050", sprung(dauer=(0.3, 0.02, 3.0)), [band(200, 2000, attack=20, release=50, **sg)]))
    f.append(fall("s_dauer_lang_release050", sprung(dauer=(0.3, 3.0, 3.0)), [band(200, 2000, attack=20, release=50, **sg)]))
    for a, r in [(20, 20), (0, 0)]:
        f.append(fall(f"s_tief_100hz_a{a:03d}_r{r:03d}", sprung(periode=480), [band(30, 200, attack=a, release=r, **sg)]))
        f.append(fall(f"s_hoch_6khz_a{a:03d}_r{r:03d}", sprung(periode=8), [band(3000, 20000, attack=a, release=r, **sg)]))
    f.append(fall("s_breit_30_30000", sprung(), [band(30, 30000, attack=20, release=20, **sg)]))
    f.append(fall("s_schmal_800_1250", sprung(), [band(800, 1250, attack=20, release=20, **sg)]))
    sl = dict(sg)
    for la in [1.0, 5.0, 20.0]:
        sl["lookahead"] = la
        f.append(fall(f"s_lookahead{la:04.1f}ms".replace(".", "p"), sprung(), [band(200, 2000, attack=20, release=20, **sl)]))
    f.append(fall("s_lookahead20p0ms_attack000", sprung(), [band(200, 2000, attack=0, release=20, **sl)]))
    sl["lookahead"] = 5.0
    f.append(fall("s_lookahead_abgeschaltet", sprung(), [band(200, 2000, attack=20, release=20, **sl)], lookahead_an=False))
    f.append(fall("s_exp_abwaerts", sprung(), [band(200, 2000, exp=True, attack=20, release=20, schwelle=-18.0, ratio=4, knie=0.0, bereich=-12.0, lookahead=0.0)]))
    f.append(fall("s_komp_aufwaerts", sprung(), [band(200, 2000, attack=20, release=20, schwelle=-18.0, ratio=4, knie=0.0, bereich=12.0, lookahead=0.0)]))
    for m in ["lin", "min"]:
        f.append(fall(f"s_{m}_attack020_release020", sprung(), [band(200, 2000, attack=20, release=20, **sg)], modus=m))
    sk = dict(sg)
    sk["knie"] = 24.0
    f.append(fall("s_knie24", sprung(), [band(200, 2000, attack=20, release=20, **sk)]))

    # --- H: Obertöne bei aktiver Regelung (Band 50 Hz – 10 kHz, Töne bei −6 dBFS) ------------
    hm = {"art": "harmonische", "frequenzen_hz": [100.0, 1000.0, 5000.0], "pegel_dbfs": [-6.0]}
    hg = dict(schwelle=-18.0, ratio=4, knie=0.0, bereich=-12.0)
    for a, r in [(20, 20), (0, 0)]:
        for os in [1, 2, 4]:
            f.append(fall(f"h_a{a:03d}_r{r:03d}_os{os}", hm, [band(50, 10000, attack=a, release=r, **hg)], os=os))
    f.append(fall("h_a000_r000_os1_lookahead0", hm, [band(50, 10000, attack=0, release=0, lookahead=0.0, **hg)]))
    for m in ["lin", "min"]:
        f.append(fall(f"h_{m}_a000_r000_os1", hm, [band(50, 10000, attack=0, release=0, **hg)], modus=m))

    # --- L: Latenzen (neutral, kurzer Impuls) -----------------------------------------------
    for m in MODI:
        for os in [1, 2, 4]:
            for la in [True, False]:
                f.append(fall(f"l_{m}_os{os}_lookahead_{'an' if la else 'aus'}", fg(0.5), [band(200, 2000)], modus=m, os=os, lookahead_an=la))
    f.append(fall("l_dyn_band_lookahead0", fg(0.5), [band(200, 2000, lookahead=0.0)]))
    f.append(fall("l_dyn_ohne_band", fg(0.5), []))
    f.append(fall("l_lin_ohne_band", fg(0.5), [], modus="lin"))

    # --- P: Reglerwege (nur die Anzeige zählt; steht danach in fall.json) -------------------
    for i, n in enumerate([0.0, 0.1, 0.25, 0.4, 0.5, 0.6, 0.75, 0.9, 1.0]):
        f.append(fall(f"p_reglerweg_n{i}", fg(0.25), [], reglerweg=n))
    return f


# ---------------------------------------------------------------------------
# Vorbild: Parameter-IDs (docs/messungen/messplatz/osy87/promb-parameter.txt)
# ---------------------------------------------------------------------------


def n_frequenz(hz):
    return math.log(hz / 30.0) / math.log(1000.0)


def promb_schritte(f):
    s = []
    modus = {"lin": 0.0, "dyn": 0.5, "min": 1.0}[f.get("modus", "dyn")]
    s.append({"p": 139, "normiert": modus})
    s.append({"p": 140, "normiert": {1: 0.0, 2: 0.5, 4: 1.0}[f.get("os", 1)]})
    s.append({"p": 141, "normiert": 1.0 if f.get("lookahead_an", True) else 0.0})
    if "mix_n" in f:
        s.append({"p": 133, "normiert": f["mix_n"]})
    for i, b in enumerate(f["baender"]):
        o = 22 * i
        # erst die Grenzen, dann einschalten: ein frisch eingeschaltetes Band reicht sonst
        # kurz über das ganze Spektrum
        s.append({"p": o + 1, "normiert": n_frequenz(b["lo"])})
        s.append({"p": o + 3, "normiert": n_frequenz(b["hi"])})
        s.append({"p": o + 0, "normiert": b.get("zustand", 0.5)})
        for k, pid in [("slo", 2), ("shi", 4)]:
            if k in b:
                s.append({"p": o + pid, "text": f"{b[k]} dB/oct"})
            if k + "_n" in b:
                s.append({"p": o + pid, "normiert": b[k + "_n"]})
        if b.get("exp"):
            s.append({"p": o + 5, "normiert": 1.0})
        if "schwelle" in b:
            s.append({"p": o + 6, "normiert": (b["schwelle"] + 60.0) / 60.0})
        if "bereich" in b:
            s.append({"p": o + 7, "normiert": (b["bereich"] + 30.0) / 60.0})
        if "ratio" in b:
            s.append({"p": o + 8, "text": f"{b['ratio']}:1"})
        if "ratio_n" in b:
            s.append({"p": o + 8, "normiert": b["ratio_n"]})
        if "attack" in b:
            s.append({"p": o + 9, "normiert": b["attack"] / 100.0})
        if "release" in b:
            s.append({"p": o + 10, "normiert": b["release"] / 100.0})
        if "knie" in b:
            s.append({"p": o + 11, "text": f"{b['knie']:.1f} dB"})
        if "knie_n" in b:
            s.append({"p": o + 11, "normiert": b["knie_n"]})
        if "lookahead" in b:
            s.append({"p": o + 12, "normiert": b["lookahead"] / 20.0})
        if "pegel" in b:
            s.append({"p": o + 13, "text": f"{b['pegel']} dB"})
        if "pegel_n" in b:
            s.append({"p": o + 13, "normiert": b["pegel_n"]})
        if "solo_stumm_n" in b:
            s.append({"p": o + 21, "normiert": b["solo_stumm_n"]})
    if "reglerweg" in f:
        n = f["reglerweg"]
        # Band 6 bleibt „Unused“: Die Werte wirken nicht, die Anzeige nennt den Reglerweg
        o = 22 * 5
        for pid in [2, 4, 6, 7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19]:
            s.append({"p": o + pid, "normiert": n})
        for pid in [133, 134, 136]:
            s.append({"p": pid, "normiert": n})
    return s


# ---------------------------------------------------------------------------
# Eigenes Gerät: Parameter nach `osynth_modell::multiband_param`
# ---------------------------------------------------------------------------

# IDs wie in crates/osynth-modell/src/geraete.rs (`multiband_param`)
MB_BAND_BASIS = 16
MB_JE_BAND = 32
MB_K = {
    "benutzt": 0, "an": 1, "von": 2, "bis": 3, "flanke_unten": 4, "flanke_oben": 5, "art": 6, "schwelle": 7, "bereich": 8, "ratio": 9,
    "knie": 10, "attack": 11, "release": 12, "lookahead": 13, "pegel": 14, "balance": 15, "kopplung": 16, "kanal": 17, "quelle": 18,
    "sc_frei": 19, "sc_von": 20, "sc_bis": 21, "solo": 22, "stumm": 23,
}
MB_GLOBAL = {"modus": 0, "ueberabtastung": 1, "lookahead_an": 2, "mix": 3, "eingang": 4, "ausgang": 5}


def eigen_schritte(f, karte):
    """`karte`: Übersetzung der Reglerwege des Vorbilds (aus `referenz/reglerwege.json`), z. B.
    Ratio und Knie nach normiertem Wert. Fehlt sie, gelten nur Fälle ohne `_n`-Angaben."""
    s = []
    s.append({"p": MB_GLOBAL["modus"], "text": {"dyn": "Dynamisch", "lin": "Linear", "min": "Minimal"}[f.get("modus", "dyn")]})
    s.append({"p": MB_GLOBAL["ueberabtastung"], "text": {1: "Aus", 2: "2×", 4: "4×"}[f.get("os", 1)]})
    s.append({"p": MB_GLOBAL["lookahead_an"], "text": "An" if f.get("lookahead_an", True) else "Aus"})
    if "mix_n" in f:
        s.append({"p": MB_GLOBAL["mix"], "text": str(2.0 * f["mix_n"])})

    def nach(schluessel, n):
        return karte[schluessel][f"{n:.6f}"]

    for i, b in enumerate(f["baender"]):
        def p(k):
            return MB_BAND_BASIS + MB_JE_BAND * i + MB_K[k]

        s.append({"p": p("benutzt"), "text": "An"})
        if b.get("zustand", 0.5) == 0.0:
            s.append({"p": p("an"), "text": "Aus"})
        s.append({"p": p("von"), "text": str(b["lo"])})
        s.append({"p": p("bis"), "text": str(b["hi"])})
        for k, ziel in [("slo", "flanke_unten"), ("shi", "flanke_oben")]:
            if k in b:
                s.append({"p": p(ziel), "text": str(b[k])})
            if k + "_n" in b:
                s.append({"p": p(ziel), "text": str(nach("flanke", b[k + "_n"]))})
        if b.get("exp"):
            s.append({"p": p("art"), "text": "Expansion"})
        # Werkseinstellungen des Vorbilds, wo das eigene Gerät andere hat, stehen im Modell gleich
        if "schwelle" in b:
            s.append({"p": p("schwelle"), "text": str(b["schwelle"])})
        if "bereich" in b:
            s.append({"p": p("bereich"), "text": str(b["bereich"])})
        if "ratio" in b:
            s.append({"p": p("ratio"), "text": str(b["ratio"])})
        if "ratio_n" in b:
            s.append({"p": p("ratio"), "text": str(nach("ratio", b["ratio_n"]))})
        if "attack" in b:
            s.append({"p": p("attack"), "text": str(b["attack"] / 100.0)})
        if "release" in b:
            s.append({"p": p("release"), "text": str(b["release"] / 100.0)})
        if "knie" in b:
            s.append({"p": p("knie"), "text": str(b["knie"])})
        if "knie_n" in b:
            s.append({"p": p("knie"), "text": str(nach("knie", b["knie_n"]))})
        if "lookahead" in b:
            s.append({"p": p("lookahead"), "text": str(b["lookahead"])})
        if "pegel" in b:
            s.append({"p": p("pegel"), "text": str(b["pegel"])})
        if "pegel_n" in b:
            s.append({"p": p("pegel"), "text": str(nach("pegel", b["pegel_n"]))})
        if "solo_stumm_n" in b:
            art = nach("solo_stumm", b["solo_stumm_n"])
            if art == "stumm":
                s.append({"p": p("stumm"), "text": "An"})
            elif art == "solo":
                s.append({"p": p("solo"), "text": "An"})
    return s


def schreiben(pfad, inhalt):
    pfad.parent.mkdir(parents=True, exist_ok=True)
    pfad.write_text(json.dumps(inhalt, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"{pfad.relative_to(ROOT)}: {len(inhalt['faelle'])} Fälle")


def main():
    alle = faelle()
    namen = [f["name"] for f in alle]
    assert len(namen) == len(set(namen)), "Fallnamen doppelt"
    kopf = {"abtastrate": 48000, "blockgroesse": 512, "rohdaten": False}

    original = dict(kopf, aus=str((ZIEL / "referenz").relative_to(ROOT)), titel="Pro-MB: Referenz für die Multiband-Dynamik (OSY-61)")
    original["kandidaten"] = {"promb": {"spec": PROMB, "halten": True}}
    original["faelle"] = [{"name": f["name"], "messung": f["messung"], "einstellung": {"promb": promb_schritte(f)}} for f in alle]
    for f in original["faelle"]:
        for schritt in f["einstellung"]["promb"]:
            assert 0 <= schritt["p"] <= 150, schritt
            assert ("text" in schritt) != ("normiert" in schritt)
            if "normiert" in schritt:
                assert 0.0 <= schritt["normiert"] <= 1.0, (f["name"], schritt)
    schreiben(ZIEL / "referenz/reihe.json", original)

    probe = dict(kopf, aus="target/messplatz/mb-probe", titel="Trockenprobe der Messungen mit echo")
    probe["kandidaten"] = {"echo": {"spec": "echo"}}
    probe["faelle"] = [{"name": f["name"], "messung": f["messung"], "einstellung": {"echo": []}} for f in alle if not f["name"].startswith("p_")]
    schreiben(ROOT / "target/messplatz/mb-probe/reihe.json", probe)

    karte_pfad = ZIEL / "referenz/reglerwege.json"
    karte = json.loads(karte_pfad.read_text(encoding="utf-8")) if karte_pfad.exists() else None
    # Ergebnisse des eigenen Geräts sind jederzeit neu erzeugbar und liegen nicht im Repo
    eigen = dict(kopf, aus="target/messplatz/mb-eigen", titel="Multiband-Dynamik (eigen:multiband): dieselben Fälle wie am Vorbild")
    eigen["kandidaten"] = {"multiband": {"spec": "eigen:multiband"}}
    eigen["faelle"] = []
    for f in alle:
        if f["name"].startswith("p_"):
            continue
        try:
            schritte = eigen_schritte(f, karte or {})
        except KeyError:
            continue
        eigen["faelle"].append({"name": f["name"], "messung": f["messung"], "einstellung": {"multiband": schritte}})
    schreiben(ZIEL / "eigen/reihe.json", eigen)


if __name__ == "__main__":
    main()
