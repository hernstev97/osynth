#!/usr/bin/env python3
"""Q2 (OSY-59): Messreihe für dynamische und spektrale Bänder.

Erzeugt eine Messreihe für `osynth-messplatz reihe` und daneben `faelle.json` mit der
Beschreibung jedes Falls (Band, Zusatztöne, Messung), aus der `q2_auswerten.py` liest.

    q2_reihe.py proq4  <ordner>     FabFilter Pro-Q 4 (ein Prozessstart, "halten": true)
    q2_reihe.py eigen  <ordner>     der Kanal-EQ von OSYNTH mit denselben Fällen
    q2_reihe.py echo   <ordner>     Plugin-Prozess ohne Plugin (Probe des Ablaufs)

Wahlweise `--nur <teil>[,<teil>…]`: nur Fälle, deren Name einen der Teile enthält.
`--lauf2`: die Fälle des zweiten Laufs (`faelle2`) statt des ersten (`faelle`).

Jeder Kandidat läuft hinter `zusatz+…` (Zusatztöne auf dem Eingang, siehe
`crates/osynth-messplatz/src/kandidat/zusatz.rs`). Die Reihe behält die Rohdaten; sie liegen
unter `target/` und gehören nicht ins Repo.

Ein Fall beschreibt ein Band so, wie es beide Geräte verstehen:
    typ       glocke | tief | hoch
    f, q, gain
    dyn       Dynamik in dB (Dynamic Range)
    schwelle  dBFS, oder "auto"
    feld_auto True = Dynamik-Feld zugeklappt (alles automatisch)
    attack, release   Prozent
    ausloeser band | frei, mit tief/hoch in Hz
    spektral, dichte (Prozent), neigung
"""
import json
import math
import sys
from pathlib import Path

HOME = Path.home()
PROQ4 = f"vst3:{HOME}/.vst3/yabridge/FabFilter Pro-Q 4.vst3"
ZUSATZ = 2_000_000_000
FS = 48000


def band(**kw):
    b = dict(typ="glocke", f=1000.0, q=1.0, gain=0.0, dyn=-12.0, schwelle=-40.0, feld_auto=False,
             attack=50.0, release=50.0, ausloeser="band", tief=10.0, hoch=20000.0,
             spektral=False, dichte=50.0, neigung=False, dyn_an=True, modus=None, aufloesung=None, flanke=12)
    b.update(kw)
    return b


def kamm(start, ende, anzahl, pegel, log=False):
    return dict(start=start, ende=ende, anzahl=anzahl, pegel=pegel, log=log)


def kennlinie(periode, von, bis, schritt, ein=0.8, fenster=0.2):
    return dict(art="kennlinie", periode=periode, von_dbfs=von, bis_dbfs=bis, schritt_db=schritt, einschwingen_s=ein, fenster_s=fenster)


def sprung(periode, pegel, dauer):
    return dict(art="sprung", periode=periode, pegel_dbfs=pegel, dauer_s=dauer)


def fall(name, messung, b, kamm_=None, toene=()):
    return dict(name=name, messung=messung, band=b, kamm=kamm_, toene=list(toene))


def z(x):
    """Zahl für einen Fallnamen: −12 → m12, 0.3 → 0p3."""
    s = f"{x:g}".replace("-", "m").replace(".", "p").replace("+", "")
    return s


def faelle():
    f = []
    P1K = 48
    sonde = [(1000, -80.0), (500, -80.0), (2000, -80.0)]

    # --- K: statische Kennlinie, Schwelle von Hand ---------------------------------------
    for r in [-1, -2, -3, -6, -9, -12, -18, -24, -30, 1, 2, 3, 6, 9, 12, 18, 24, 30]:
        f.append(fall(f"k1_dyn_{z(r)}", kennlinie(P1K, -60, 0, 0.5), band(dyn=r)))
    for r in [-9, 6]:
        for t in [-60, -30, -20, -10]:
            f.append(fall(f"k2_dyn_{z(r)}_schwelle_{z(t)}", kennlinie(P1K, t - 20, min(0, t + 25), 0.5), band(dyn=r, schwelle=t)))
    for g, r in [(6, -12), (-6, 9), (12, -6)]:
        f.append(fall(f"k3_gain_{z(g)}_dyn_{z(r)}", kennlinie(P1K, -60, 0, 1.0), band(gain=g, dyn=r)))
    for freq, p in [(100, 480), (4000, 12), (12000, 4)]:
        f.append(fall(f"k4_f_{freq}", kennlinie(p, -60, -20, 1.0, ein=1.5 if freq < 200 else 0.8), band(f=freq, dyn=-9)))
    for q in [0.3, 4, 10]:
        f.append(fall(f"k4_q_{z(q)}", kennlinie(P1K, -60, -20, 1.0), band(q=q, dyn=-9)))
    f.append(fall("k5_tief_shelf", kennlinie(192, -60, -20, 1.0), band(typ="tief", q=0.71, dyn=-9)))
    f.append(fall("k5_hoch_shelf", kennlinie(12, -60, -20, 1.0), band(typ="hoch", q=0.71, dyn=-9)))
    f.append(fall("k6_feld_auto", kennlinie(P1K, -60, 0, 2.0), band(dyn=-9, feld_auto=True)))
    f.append(fall("k6_schwelle_auto", kennlinie(P1K, -60, 0, 2.0), band(dyn=-9, schwelle="auto")))
    f.append(fall("k7_dynamik_aus", kennlinie(P1K, -60, 0, 4.0, ein=0.4), band(dyn=-9, dyn_an=False)))
    f.append(fall("x_durch_mit_kamm", sprung(P1K, [-50, -20], [0.5, 2.0]), band(dyn=0.0), kamm(100, 10000, 121, -100, True)))

    # --- D: worauf der Detektor hört (Auslöser "Band") -----------------------------------
    def detektor(gruppe, b, perioden):
        for p in perioden:
            ft = FS / p
            ton = [t for t in sonde if abs(t[0] - ft) > 1.0]
            f.append(fall(f"{gruppe}_p{p}", kennlinie(p, -60, 0, 1.0, ein=0.5 if p <= 480 else 0.8), b, None, ton))

    detektor("d_q1", band(), [960, 480, 240, 160, 120, 96, 80, 68, 60, 52, 48, 44, 40, 36, 32, 28, 24, 20, 16, 12, 8, 4])
    detektor("d_q4", band(q=4), [96, 64, 56, 52, 48, 44, 40, 36, 32, 24])
    detektor("d_q0p3", band(q=0.3), [960, 240, 96, 48, 24, 12, 4])
    detektor("d_tief", band(typ="tief", q=0.71), [960, 240, 96, 48, 24, 12])
    detektor("d_hoch", band(typ="hoch", q=0.71), [240, 96, 48, 24, 12, 4])

    # --- F: Auslöser "Frei" ----------------------------------------------------------------
    detektor("f_voll", band(ausloeser="frei"), [960, 240, 96, 48, 24, 12, 4])
    detektor("f_400_2500", band(ausloeser="frei", tief=400, hoch=2500), [480, 240, 160, 120, 96, 60, 48, 32, 20, 16, 12, 8, 4])
    detektor("f_2000_8000", band(ausloeser="frei", tief=2000, hoch=8000), [48, 12])

    # --- Z: Zeitverhalten ---------------------------------------------------------------
    def zeit(name, b, hoch=-10, p=P1K, dauer=(0.5, 2.0, 5.0), **kw):
        f.append(fall(name, sprung(p, [-60, hoch, -60], list(dauer)), b, **kw))

    for a in [0, 10, 25, 50, 75, 90, 100]:
        zeit(f"z1_attack_{a}", band(attack=a))
    for r in [0, 10, 25, 75, 90, 100]:
        zeit(f"z2_release_{r}", band(release=r))
    for hoch in [-37, -34, -28, -20, 0]:
        zeit(f"z3_hoehe_{z(hoch)}_50", band(), hoch=hoch)
    for ar in [0, 100]:
        for hoch in [-34, -20]:
            zeit(f"z3_hoehe_{z(hoch)}_{ar}", band(attack=ar, release=ar), hoch=hoch)
    for r in [-3, -30, 6, 12]:
        zeit(f"z4_dyn_{z(r)}", band(dyn=r))
    for freq, p in [(100, 480), (4000, 12)]:
        for ar in [50, 0, 100]:
            zeit(f"z5_f_{freq}_{ar}", band(f=freq, attack=ar, release=ar), p=p)
    zeit("z5_f_12000_50", band(f=12000), p=4)
    for ar in [50, 0, 100]:
        zeit(f"z5_f_40_{ar}", band(f=40, attack=ar, release=ar), p=1200, dauer=(1.0, 3.0, 6.0))
    for q in [0.3, 10]:
        for ar in [50, 0]:
            zeit(f"z6_q_{z(q)}_{ar}", band(q=q, attack=ar, release=ar))
    lang = sprung(P1K, [-100, -20, -10, -20, -40], [0.5, 15.0, 10.0, 10.0, 10.0])
    for r in [-12, 12]:
        f.append(fall(f"z7_feld_auto_dyn_{z(r)}", lang, band(dyn=r, feld_auto=True)))
        f.append(fall(f"z7_schwelle_auto_dyn_{z(r)}", lang, band(dyn=r, schwelle="auto")))
    for ar in [0, 100]:
        f.append(fall(f"z7_schwelle_auto_{ar}", lang, band(schwelle="auto", attack=ar, release=ar)))
    for ar in [50, 0]:
        zeit(f"z8_tief_shelf_{ar}", band(typ="tief", q=0.71, attack=ar, release=ar), p=192)
    stoesse = sprung(P1K, [-60, -10, -60, -10, -60, -10, -60, -10, -60], [1.0, 0.005, 1.5, 0.02, 1.5, 0.1, 1.5, 1.0, 3.0])
    for ar in [50, 100]:
        f.append(fall(f"z10_stoesse_{ar}", stoesse, band(attack=ar, release=ar)))

    # --- A: automatische Schwelle gegen den Rest des Signals -----------------------------
    for ft, pegel in [(150, -30.0), (6000, -30.0), (150, -50.0), (1500, -30.0)]:
        f.append(fall(f"a2_feld_auto_gegen_{ft}hz_{z(pegel)}", kennlinie(P1K, -70, -10, 2.0, ein=3.0), band(feld_auto=True), None, [(ft, pegel)]))
    f.append(fall("a2_schwelle_auto_gegen_150hz_m30", kennlinie(P1K, -70, -10, 2.0, ein=3.0), band(schwelle="auto"), None, [(150, -30.0)]))
    for r in [-12, 12]:
        f.append(fall(f"a4_feld_auto_im_kamm_dyn_{z(r)}", kennlinie(P1K, -70, -10, 2.0, ein=3.0, fenster=1.0), band(dyn=r, feld_auto=True), kamm(50, 15000, 100, -60, True)))
    # Pegelmaß des Detektors: vier Töne im Band mit gleicher Phase (hohe Spitze, 20-Hz-Schwebung)
    vier = lambda p: [(980, p), (1000, p), (1020, p), (1040, p)]
    for p in [-52.0, -46.0, -40.0]:
        f.append(fall(f"a5_vier_toene_{z(p)}_100", sprung(P1K, [-140, -140], [1.0, 4.0]), band(attack=100, release=100), None, vier(p)))
    f.append(fall("a5_vier_toene_m46_50", sprung(P1K, [-140, -140], [1.0, 4.0]), band(), None, vier(-46.0)))

    # --- H: Verzerrung bei aktivem Band ---------------------------------------------------
    for freq in [100, 1000, 5000]:
        for ar in [50, 0]:
            for sp in [False, True]:
                f.append(fall(f"h_{'spektral' if sp else 'band'}_{freq}_{ar}", dict(art="harmonische", frequenzen_hz=[freq], pegel_dbfs=[-38, -34, -10]),
                              band(f=freq, attack=ar, release=ar, spektral=sp)))
    f.append(fall("h_band_1000_50_dyn_12", dict(art="harmonische", frequenzen_hz=[1000], pegel_dbfs=[-38, -34, -10]), band(dyn=12)))

    # --- N: Form des Bands unter dem Auslöser (normale Dynamik) ---------------------------
    breit = kamm(100, 10000, 121, -100, True)
    f.append(fall("n_form_voll", sprung(P1K, [-50, -20, -50], [1.0, 3.0, 3.0]), band(), breit))
    f.append(fall("n_form_halb", sprung(P1K, [-50, -34, -50], [1.0, 3.0, 3.0]), band(), breit))
    f.append(fall("n_form_halb_dyn_12", sprung(P1K, [-50, -34, -50], [1.0, 3.0, 3.0]), band(dyn=12), breit))
    f.append(fall("n_form_gain_6_halb", sprung(P1K, [-50, -34, -50], [1.0, 3.0, 3.0]), band(gain=6), breit))

    # --- S: spektrale Dynamik ------------------------------------------------------------
    for name, kw in [("niedrig", dict(aufloesung=0.0)), ("mittel", dict(aufloesung=0.25)), ("hoch", dict(aufloesung=0.5)),
                     ("natural", dict(modus=0.5)), ("linear_mittel", dict(modus=1.0, aufloesung=0.25))]:
        f.append(fall(f"s0_latenz_{name}", dict(art="frequenzgang", laenge_s=0.5), band(spektral=True, **kw)))
    f.append(fall("s0_latenz_band_dynamik", dict(art="frequenzgang", laenge_s=0.5), band()))
    eng = kamm(300, 3000, 271, -100)
    for d in [0, 50, 100]:
        f.append(fall(f"s1_kennlinie_dichte_{d}", kennlinie(P1K, -60, 0, 2.0, ein=1.0), band(spektral=True, dichte=d), eng))
    stufe = lambda hoch=-20: sprung(P1K, [-50, hoch, -50], [1.0, 3.0, 3.0])
    for d in [0, 25, 50, 75, 100]:
        f.append(fall(f"s2_dichte_{d}", stufe(), band(spektral=True, dichte=d), eng))
    for hoch in [-35, -28, 0]:
        f.append(fall(f"s2_hoehe_{z(hoch)}", stufe(hoch), band(spektral=True), eng))
    for p in [160, 68, 32, 16]:
        f.append(fall(f"s2_ton_p{p}", sprung(p, [-50, -20, -50], [1.0, 3.0, 3.0]), band(spektral=True), kamm(100, 6000, 591, -100)))
    for q in [0.3, 4]:
        f.append(fall(f"s2_q_{z(q)}", stufe(), band(spektral=True, q=q), eng))
    for r in [-30, -3, 12]:
        f.append(fall(f"s2_dyn_{z(r)}", stufe(), band(spektral=True, dyn=r), eng))
    f.append(fall("s2_neigung", stufe(), band(spektral=True, neigung=True), eng))
    for name, a in [("niedrig", 0.0), ("hoch", 0.5)]:
        f.append(fall(f"s2_aufloesung_{name}", stufe(), band(spektral=True, aufloesung=a), eng))
    for ar in [0, 100]:
        f.append(fall(f"s2_zeiten_{ar}", stufe(), band(spektral=True, attack=ar, release=ar), eng))
    f.append(fall("s2_feld_auto", stufe(), band(spektral=True, feld_auto=True), eng))
    f.append(fall("s2_f_100", sprung(480, [-50, -20, -50], [1.0, 3.0, 3.0]), band(spektral=True, f=100), kamm(30, 500, 48, -100)))
    f.append(fall("s2_f_4000", sprung(12, [-50, -20, -50], [1.0, 3.0, 3.0]), band(spektral=True, f=4000), kamm(2000, 8000, 301, -100)))
    f.append(fall("s3_zweiter_ton_1300_m36", sprung(P1K, [-50, -10, -50], [1.0, 3.0, 3.0]), band(spektral=True), eng, [(1300, -36.0)]))
    f.append(fall("s3_zweiter_ton_1050_m36", sprung(P1K, [-50, -10, -50], [1.0, 3.0, 3.0]), band(spektral=True), eng, [(1050, -36.0)]))
    f.append(fall("s3_zweiter_ton_1100_m50", sprung(P1K, [-50, -10, -50], [1.0, 3.0, 3.0]), band(spektral=True), eng, [(1100, -50.0)]))
    for neigung in [False, True]:
        for p in [192, 48, 12]:
            f.append(fall(f"s4_neigung_{'an' if neigung else 'aus'}_p{p}", kennlinie(p, -60, 0, 1.0, ein=1.0), band(spektral=True, q=0.3, neigung=neigung)))
    laut = kamm(300, 3000, 271, -50)
    spitze = sprung(P1K, [-100, -30, -100], [2.0, 3.0, 2.0])
    f.append(fall("s5_flach_schwelle_m60", spitze, band(spektral=True, schwelle=-60), laut))
    f.append(fall("s5_flach_feld_auto", spitze, band(spektral=True, feld_auto=True), laut))
    f.append(fall("s5_flach_feld_auto_band", spitze, band(feld_auto=True), laut))
    f.append(fall("s7_tief_shelf", sprung(192, [-50, -20, -50], [1.0, 3.0, 3.0]), band(typ="tief", q=0.71, spektral=True), kamm(50, 3000, 296, -100)))
    return f


def faelle2():
    """Zweiter Lauf: Raster für Knie, Attack und Release über Güte, Frequenz und Dynamik; die
    automatische Schwelle mit definiertem Anfang; Detektor der Shelfs je Flanke; spektrale
    Dynamik (Gewicht über die Frequenz, Trennschärfe mit Nebentönen unter der Schwelle)."""
    f = []
    P1K = 48
    perioden = {30: 1600, 100: 480, 300: 160, 1000: 48, 3000: 16, 6000: 8, 12000: 4}
    sonde = [(1000, -80.0), (500, -80.0), (2000, -80.0)]

    # --- K: Knie über Güte, Dynamik, Frequenz, Shelf ------------------------------------
    fein = lambda p=P1K, ein=0.35: kennlinie(p, -64, -12, 0.5, ein=ein, fenster=0.1)
    for r in [-3, -9, -18, -30]:
        for q in [0.1, 0.2, 0.3, 0.5, 0.71, 1, 1.41, 2, 4, 10, 40]:
            f.append(fall(f"k_knie_dyn_{z(r)}_q_{z(q)}", fein(), band(dyn=r, q=q)))
    for freq, p in perioden.items():
        if freq != 1000:
            f.append(fall(f"k_knie_f_{freq}", fein(p, ein=0.8 if freq < 200 else 0.35), band(f=freq, dyn=-9)))
    for typ, p in [("tief", 192), ("hoch", 12)]:
        for fl in [6, 12, 24, 48]:
            f.append(fall(f"k_knie_{typ}_{fl}", fein(p), band(typ=typ, q=0.71, dyn=-9, flanke=fl)))
        for q in [0.4, 1.2]:
            f.append(fall(f"k_knie_{typ}_q_{z(q)}", fein(p), band(typ=typ, q=q, dyn=-9)))

    # --- Z: Attack- und Release-Raster ---------------------------------------------------
    def stufe(name, b, p=P1K, dauer=(0.3, 1.2, 0.1)):
        f.append(fall(name, sprung(p, [-60, -10, -60], list(dauer)), b))

    for freq, p in perioden.items():
        if freq == 6000:
            continue
        for q in [0.1, 0.3, 1, 3, 10, 40]:
            for a in [0, 25, 50, 75, 100]:
                stufe(f"z_att_f_{freq}_q_{z(q)}_{a}", band(f=freq, q=q, attack=a), p)
    for a in [5, 15, 20, 30, 35, 40, 45, 55, 60, 65, 70, 80, 85, 95]:
        stufe(f"z_att_fein_{a}", band(attack=a))
    for r in [-3, -6, -18, -30, 12]:
        for a in [50, 100]:
            stufe(f"z_att_dyn_{z(r)}_{a}", band(dyn=r, attack=a))
    for typ, p in [("tief", 192), ("hoch", 12)]:
        for fl in [12, 24]:
            for a in [0, 50, 100]:
                stufe(f"z_att_{typ}_{fl}_{a}", band(typ=typ, q=0.71, flanke=fl, attack=a), p)
    lang = (0.3, 1.0, 4.5)
    for freq, p in perioden.items():
        if freq in (1000, 6000):
            continue
        for r in [0, 50, 100]:
            stufe(f"z_rel_f_{freq}_{r}", band(f=freq, release=r), p, lang)
    for q in [0.1, 0.3, 3, 10, 40]:
        for r in [0, 50, 100]:
            stufe(f"z_rel_q_{z(q)}_{r}", band(q=q, release=r), dauer=lang)
    for r in [5, 15, 20, 30, 35, 40, 45, 55, 60, 65, 70, 80, 85, 95]:
        stufe(f"z_rel_fein_{r}", band(release=r), dauer=lang)
    for r in [0, 50, 100]:
        stufe(f"z_rel_tief_{r}", band(typ="tief", q=0.71, release=r), 192, lang)
    # Stöße: wie lange die Minderung anlag, bestimmt den Rücklauf
    stoesse = sprung(P1K, [-60, -10, -60, -10, -60, -10, -60, -10, -60], [0.5, 0.002, 2.5, 0.01, 2.5, 0.05, 2.5, 0.25, 3.5])
    for a, r in [(50, 0), (50, 50), (50, 100), (0, 50), (100, 50), (0, 0)]:
        f.append(fall(f"z_stoesse_a{a}_r{r}", stoesse, band(attack=a, release=r)))

    # --- A: automatische Schwelle mit definiertem Anfang ---------------------------------
    for pegel in [-70, -60, -50, -40, -30, -20]:
        f.append(fall(f"a_aus_stille_{z(pegel)}", sprung(P1K, [-140, pegel], [20.0, 20.0]), band(feld_auto=True)))
    folge = sprung(P1K, [-140, -30, -20, -30, -50, -30, -70], [10.0, 10.0, 10.0, 20.0, 20.0, 10.0, 20.0])
    for r in [-3, -6, -12, -24, 6]:
        f.append(fall(f"a_folge_dyn_{z(r)}", folge, band(dyn=r, feld_auto=True)))
    for freq, p in [(100, 480), (3000, 16)]:
        f.append(fall(f"a_folge_f_{freq}", sprung(p, [-140, -30, -20, -30, -50, -30, -70], [10.0, 10.0, 10.0, 20.0, 20.0, 10.0, 20.0]), band(f=freq, feld_auto=True)))
    for q in [0.3, 4]:
        f.append(fall(f"a_folge_q_{z(q)}", folge, band(q=q, feld_auto=True)))
    f.append(fall("a_folge_tief", sprung(192, [-140, -30, -20, -30, -50, -30, -70], [10.0, 10.0, 10.0, 20.0, 20.0, 10.0, 20.0]), band(typ="tief", q=0.71, feld_auto=True)))
    # nach langem Halten kurz abfallen: wie weit liegt die Schwelle unter dem Pegel?
    abfall = sprung(P1K, [-140, -30, -32, -30, -34, -30, -38, -30, -44, -30, -52, -30], [5.0, 15.0, 3.0, 10.0, 3.0, 10.0, 3.0, 10.0, 3.0, 10.0, 3.0, 2.0])
    for r in [-3, -6, -12, -24, 6]:
        f.append(fall(f"a_abfall_dyn_{z(r)}", abfall, band(dyn=r, feld_auto=True)))
    for a, r in [(0, 0), (100, 100)]:
        f.append(fall(f"a_abfall_zeiten_{a}_{r}", abfall, band(schwelle="auto", attack=a, release=r)))

    # --- D: Detektor bei anderer Dynamik und der Shelfs je Flanke -----------------------
    def detektor(gruppe, b, liste):
        for p in liste:
            ton = [x for x in sonde if abs(x[0] - FS / p) > 1.0]
            f.append(fall(f"{gruppe}_p{p}", kennlinie(p, -60, 0, 1.0, ein=0.5 if p <= 480 else 0.8), b, None, ton))

    detektor("d_dyn_m3", band(dyn=-3), [240, 96, 48, 24])
    detektor("d_dyn_12", band(dyn=12), [240, 96, 48, 24])
    for fl in [6, 24, 48]:
        detektor(f"d_tief_{fl}", band(typ="tief", q=0.71, flanke=fl), [96, 48, 32, 24, 12])
        detektor(f"d_hoch_{fl}", band(typ="hoch", q=0.71, flanke=fl), [192, 96, 64, 48, 24])

    # --- S: spektrale Dynamik ------------------------------------------------------------
    laut = lambda p: sprung(p, [-60, 0, -60], [0.3, 1.5, 0.2])
    for p in [480, 320, 240, 192, 160, 120, 96, 80, 68, 60, 52, 48, 44, 40, 36, 32, 28, 24, 20, 16, 12, 8]:
        f.append(fall(f"s_gewicht_q1_p{p}", laut(p), band(spektral=True)))
    for p in [960, 480, 240, 160, 96, 64, 48, 36, 24, 16, 8, 4]:
        f.append(fall(f"s_gewicht_q0p3_p{p}", laut(p), band(spektral=True, q=0.3)))
    for p in [64, 56, 52, 48, 44, 40, 36]:
        f.append(fall(f"s_gewicht_q4_p{p}", laut(p), band(spektral=True, q=4)))
    for p in [960, 480, 192, 96, 64, 48, 40, 32, 24, 16]:
        f.append(fall(f"s_gewicht_tief_p{p}", laut(p), band(spektral=True, typ="tief", q=0.71)))
    for p in [96, 68, 32, 24, 16]:
        f.append(fall(f"s_schwelle_p{p}", kennlinie(p, -60, 0, 1.0, ein=1.0), band(spektral=True)))
    # Trennschärfe: vier Nebentöne 12 dB unter der Schwelle, der Ton des Plans löst aus
    saetze = {"a": [-300, -100, 50, 200], "b": [-200, -50, 100, 300], "c": [-150, -30, 20, 150], "d": [-70, -20, 30, 70], "e": [-40, -10, 10, 40]}

    def neben(name, b, pegel, mitte=1000, p=P1K, faktor=1):
        for kennung, satz in saetze.items():
            f.append(fall(f"{name}_{kennung}", sprung(p, [-50, pegel, -50], [0.6, 1.6, 1.0]), b, None, [(mitte + faktor * o, -52.0) for o in satz]))

    for d in [0, 50, 100]:
        for pegel in [-30, -20, -10, 0]:
            neben(f"s_neben_dichte_{d}_pegel_{z(pegel)}", band(spektral=True, dichte=d), pegel)
    for d in [25, 75]:
        neben(f"s_neben_dichte_{d}_pegel_m10", band(spektral=True, dichte=d), -10)
    for name, a in [("niedrig", 0.0), ("hoch", 0.5)]:
        neben(f"s_neben_aufloesung_{name}", band(spektral=True, aufloesung=a), -10)
    neben("s_neben_f_4000", band(spektral=True, f=4000), -10, mitte=4000, p=12, faktor=2)
    neben("s_neben_f_250", band(spektral=True, f=250), -10, mitte=250, p=192, faktor=0.4)
    neben("s_neben_dyn_12", band(spektral=True, dyn=12), -10)
    neben("s_neben_feld_auto", band(spektral=True, feld_auto=True), -10)
    neben("s_neben_band", band(), -10)
    for ar in [0, 50, 100]:
        f.append(fall(f"s_zeiten_{ar}", sprung(P1K, [-60, -10, -60], [0.5, 1.5, 4.0]), band(spektral=True, attack=ar, release=ar)))
    for name, a in [("niedrig", 0.0), ("hoch", 0.5)]:
        f.append(fall(f"s_zeiten_aufloesung_{name}", sprung(P1K, [-60, -10, -60], [0.5, 1.5, 4.0]), band(spektral=True, aufloesung=a)))
    f.append(fall("s_auto_aus_stille", sprung(P1K, [-140, -30, -50, -30], [10.0, 10.0, 10.0, 5.0]), band(spektral=True, feld_auto=True)))
    return f


# ----------------------------------------------------------------------------------------
# Einstellungen je Kandidat
# ----------------------------------------------------------------------------------------

def n(p, wert):
    return {"p": p, "normiert": round(float(wert), 9)}


def t(p, text):
    return {"p": p, "text": str(text)}


def zusatz_schritte(fl):
    s = []
    k = fl["kamm"]
    if k:
        s += [t(ZUSATZ + 0, k["start"]), t(ZUSATZ + 1, k["ende"]), t(ZUSATZ + 2, k["anzahl"]), t(ZUSATZ + 3, k["pegel"]), t(ZUSATZ + 4, 1 if k["log"] else 0)]
    for i, (frq, pegel) in enumerate(fl["toene"]):
        s += [t(ZUSATZ + 10 + 2 * i, frq), t(ZUSATZ + 11 + 2 * i, pegel)]
    return s


def proq4_schwelle(db):
    return 0.5 + (db + 30.0) / 60.0 if db >= -45.0 else 0.25 + (db + 45.0) / 180.0


def proq4(fl):
    b = fl["band"]
    s = [n(0, 1.0), n(5, {"glocke": 0.0, "tief": 1 / 9, "hoch": 3 / 9}[b["typ"]]),
         n(2, math.log(b["f"] / 10.0) / math.log(3000.0)), n(3, 0.5 + b["gain"] / 60.0),
         n(4, math.log(b["q"] / 0.025) / math.log(1600.0)), n(9, 0.5 + b["dyn"] / 60.0),
         n(10, 1.0 if b["dyn_an"] else 0.0),
         # ID 11: 0 = Feld aufgeklappt (eigene Einstellungen gelten), 1 = alles automatisch (OSY-87)
         n(11, 1.0 if b["feld_auto"] else 0.0),
         n(12, 1.0 if b["schwelle"] == "auto" else proq4_schwelle(b["schwelle"])),
         n(13, b["attack"] / 100.0), n(14, b["release"] / 100.0)]
    if b["flanke"] != 12:
        s.append(n(6, {6: 0.1, 24: 0.4, 48: 0.7}[b["flanke"]]))
    if b["ausloeser"] == "frei":
        s += [n(16, 1.0), n(17, math.log(b["tief"] / 10.0) / math.log(2000.0)), n(18, math.log(b["hoch"] / 10.0) / math.log(2000.0))]
    if b["spektral"]:
        s += [n(20, 1.0), n(21, b["dichte"] / 100.0), n(576, 1.0 if b["neigung"] else 0.0)]
    if b["modus"] is not None:
        s.append(n(552, b["modus"]))
    if b["aufloesung"] is not None:
        s.append(n(553, b["aufloesung"]))
    return s + zusatz_schritte(fl)


def eigen(fl):
    """Kanal-EQ, Band 1 (Platz 0): IDs 16 + k und 400 + k."""
    b = fl["band"]
    # Güte: Das Vorbild zählt √2-mal so hoch wie das Modell (Q 1 dort = 0,7071 hier). Das gilt
    # im aktuellen Rechenstand, in dem der Messplatz Bänder anlegt, für jede Art
    # (`eq::dynamik::guete_vorbild`); nur ein Shelf aus einem alten Projekt zählt anders.
    q = b["q"] / math.sqrt(2.0)
    s = [t(18, {"glocke": 0, "tief": 1, "hoch": 2}[b["typ"]]), t(19, b["f"]), t(20, b["gain"]), t(21, round(q, 9)),
         t(24, b["dyn"] if b["dyn_an"] else 0.0)]
    if b["flanke"] != 12:
        s.append(t(22, {6: 0, 24: 3, 48: 5}[b["flanke"]]))
    auto = b["feld_auto"] or b["schwelle"] == "auto"
    s.append(t(26, 1 if auto else 0))
    if not auto:
        # −60 dB: Das Vorbild stand in diesem Fall in Wahrheit auf −56 dB (seine Skala ist
        # unter −45 dB nicht linear; Anzeige im Messbericht)
        s.append(t(25, -56.0 if b["schwelle"] == -60 else b["schwelle"]))
    if EIGEN_NEU:
        s += [t(408, 2 if b["spektral"] else 1), t(409, (50.0 if b["feld_auto"] else b["attack"]) / 100.0), t(410, (50.0 if b["feld_auto"] else b["release"]) / 100.0)]
        if b["ausloeser"] == "frei":
            s += [t(411, 1), t(412, b["tief"]), t(413, b["hoch"])]
        if b["spektral"]:
            s += [t(414, b["dichte"] / 100.0), t(415, 1 if b["neigung"] else 0)]
            # Auflösung des EQ (ID 3, dieselbe wie in linearer Phase) und Phasenmodus (ID 2)
            if b["aufloesung"] is not None:
                s.append(t(3, round(b["aufloesung"] * 4)))
            if b["modus"] is not None:
                s.append(t(2, round(b["modus"] * 2)))
    return s + zusatz_schritte(fl)


EIGEN_NEU = True


def main():
    global EIGEN_NEU
    args = sys.argv[1:]
    nur = None
    if "--nur" in args:
        i = args.index("--nur")
        nur = args[i + 1]
        del args[i:i + 2]
    if "--alt" in args:
        # der Kanal-EQ vor Q2 (ohne die neuen Parameter): nur zum Proben des Ablaufs
        EIGEN_NEU = False
        args.remove("--alt")
    zweiter = "--lauf2" in args
    if zweiter:
        args.remove("--lauf2")
    wer, ordner = args[0], Path(args[1])
    spec, bauen, halten = {"proq4": (PROQ4, proq4, True), "eigen": ("eigen:kanal-eq", eigen, False), "echo": ("echo", lambda fl: zusatz_schritte(fl), True)}[wer]
    alle = [x for x in (faelle2() if zweiter else faelle()) if nur is None or any(teil in x["name"] for teil in nur.split(","))]
    namen = [x["name"] for x in alle]
    assert len(set(namen)) == len(namen), "Fallnamen doppelt"
    assert all(c.islower() or c.isdigit() or c in "_+-." for nm in namen for c in nm), "Fallname mit unerlaubtem Zeichen"
    ordner.mkdir(parents=True, exist_ok=True)
    reihe = {
        "aus": str(ordner), "titel": f"Q2: dynamische und spektrale Bänder ({wer})", "abtastrate": FS, "blockgroesse": 512, "rohdaten": True,
        "kandidaten": {"k": {"spec": "zusatz+" + spec, "halten": halten}},
        "faelle": [{"name": x["name"], "messung": x["messung"], "einstellung": {"k": bauen(x)}} for x in alle],
    }
    (ordner / "reihe.json").write_text(json.dumps(reihe, indent=1, ensure_ascii=False))
    (ordner / "faelle.json").write_text(json.dumps({"kandidat": wer, "faelle": alle}, indent=1, ensure_ascii=False))
    dauer = 0.0
    for x in alle:
        m = x["messung"]
        if m["art"] == "kennlinie":
            dauer += (math.floor((m["bis_dbfs"] - m["von_dbfs"]) / m["schritt_db"] + 0.5) + 1) * (m["einschwingen_s"] + m["fenster_s"])
        elif m["art"] == "sprung":
            dauer += sum(m["dauer_s"])
        elif m["art"] == "harmonische":
            dauer += len(m["frequenzen_hz"]) * len(m["pegel_dbfs"]) * 2.5 * 65536 / FS
        else:
            dauer += m.get("laenge_s", 2.0)
    print(f"{len(alle)} Fälle, {dauer:.0f} s Signal, Rohdaten etwa {dauer * FS * 16 / 1e9:.1f} GB → {ordner}/reihe.json")


if __name__ == "__main__":
    main()
