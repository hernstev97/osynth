#!/usr/bin/env python3
"""Dritte Messreihe für die Multiband-Dynamik (OSY-61): Stützstellen für den Modus „Dynamisch“
(Flanken in Zwischenwerten, verschieden steile Kanten, tiefe Absenkung, Stumm), Flanken im
Modus „Minimal“ und „Linear“, feine Attack-Stufen, Zeiten ohne Lookahead und bei Expansion,
und mit **Expert Mode** (ID 142 = Enabled; ohne ihn gelten Sidechain und Kopplung nicht):
externe Sidechain, freier Erkennungsbereich, Stereo-Kopplung, nur Mitte / nur Seite.

Schreibt `referenz3/reihe.json` (Vorbild, `"halten": true`; **nur geplant laufen lassen**) und
`eigen3/reihe.json` (eigenes Gerät, Ergebnis nach `target/messplatz/mb-eigen3`). Die Fälle mit
Expert Mode stehen am Ende.
"""
import copy
import json

import reihe_mb_multiband as r1

ROOT, ZIEL = r1.ROOT, r1.ZIEL
band, fall, fg, sprung = r1.band, r1.fall, r1.fg, r1.sprung


def mb(platz, k):
    return r1.MB_BAND_BASIS + r1.MB_JE_BAND * platz + r1.MB_K[k]


def n_flanke(db):
    """Reglerweg der Flanke am Vorbild (M): erstes Viertel 6 … 12, Rest 12 … 48 dB/Okt."""
    return (db - 6.0) / 24.0 if db <= 12.0 else db / 48.0


def zahl(x):
    return f"{x:g}".replace(".", "p").replace("-", "m").replace("+", "")


def faelle():
    f = []
    # --- Dynamisch: Flanken in Zwischenwerten bei −12 dB --------------------------------------
    for m in [1.25, 1.75, 2.25, 2.5, 2.75, 3.25, 3.5, 3.75, 4.5, 5.5, 6.5, 7.5]:
        f.append(fall(f"d_m{zahl(m)}_pegel-12", fg(), [band(200, 2000, slo=6 * m, shi=6 * m, pegel=-12)]))
    # --- Dynamisch: Flanke mal Pegel ----------------------------------------------------------
    for m in [1, 2, 3, 5, 7, 1.5, 2.5, 3.5]:
        for p in [-24, 12]:
            f.append(fall(f"d_m{zahl(m)}_pegel{p:+d}", fg(), [band(200, 2000, slo=6 * m, shi=6 * m, pegel=p)]))
    for m in [1, 2, 3, 6, 8]:
        f.append(fall(f"d_m{m}_stumm", fg(), [band(200, 2000, slo=6 * m, shi=6 * m, solo_stumm_n=2.0 / 3.0)]))
    for m in [1, 2, 3]:
        f.append(fall(f"d_m{m}_pegel-30", fg(), [band(200, 2000, slo=6 * m, shi=6 * m, pegel_n=0.0)]))
    # --- Dynamisch: verschieden steile Kanten -------------------------------------------------
    for a, b in [(2, 4), (4, 2), (4, 8), (8, 4), (1, 4), (4, 1), (8, 2), (3, 6)]:
        f.append(fall(f"d_kanten_{a}_{b}_pegel-12", fg(), [band(200, 2000, slo=6 * a, shi=6 * b, pegel=-12)]))
    for a, b in [(2, 8), (8, 2), (4, 1)]:
        f.append(fall(f"d_kanten_{a}_{b}_pegel-24", fg(), [band(200, 2000, slo=6 * a, shi=6 * b, pegel=-24)]))
    f.append(fall("d_kanten_2_8_schmal_pegel-12", fg(), [band(1000, 2000, slo=12, shi=48, pegel=-12)]))
    for a, b in [(2, 8), (4, 8)]:
        f.append(fall(f"d_kanten_{a}_{b}_stumm", fg(), [band(200, 2000, slo=6 * a, shi=6 * b, solo_stumm_n=2.0 / 3.0)]))
    # --- Dynamisch: Tiefe und Breite bei 24 dB/Okt --------------------------------------------
    for p in [-18, -24]:
        f.append(fall(f"d_pegel{p}", fg(), [band(200, 2000, pegel=p)]))
    f.append(fall("d_schmal_pegel-24", fg(), [band(1000, 1741, pegel=-24)]))
    f.append(fall("d_schmal_stumm", fg(), [band(1000, 1741, solo_stumm_n=2.0 / 3.0)]))
    f.append(fall("d_breit_pegel-30", fg(), [band(50, 10000, pegel_n=0.0)]))
    f.append(fall("d_breit_stumm", fg(), [band(50, 10000, solo_stumm_n=2.0 / 3.0)]))
    f.append(fall("d_rand_unten_pegel-30", fg(), [band(30, 500, pegel_n=0.0)]))
    f.append(fall("d_rand_unten_stumm", fg(), [band(30, 500, solo_stumm_n=2.0 / 3.0)]))
    f.append(fall("d_rand_oben_stumm", fg(), [band(500, 30000, solo_stumm_n=2.0 / 3.0)]))
    # --- Minimal und Linear: Flanken in Zwischenwerten ---------------------------------------
    for m in [1.25, 1.5, 1.75, 2.5, 3.5, 4.5, 5, 5.5, 6.5, 7, 7.5]:
        f.append(fall(f"min_m{zahl(m)}_pegel-12", fg(), [band(200, 2000, slo=6 * m, shi=6 * m, pegel=-12)], modus="min"))
    for m in [1.5, 2.5, 5, 7]:
        f.append(fall(f"min_m{zahl(m)}_neutral", fg(), [band(200, 2000, slo=6 * m, shi=6 * m)], modus="min"))
    for m in [1.5, 2.5, 4.5]:
        f.append(fall(f"lin_m{zahl(m)}_pegel-12", fg(), [band(200, 2000, slo=6 * m, shi=6 * m, pegel=-12)], modus="lin"))
    # --- Zeiten: Sprung −36 → −6 → −36 dBFS ---------------------------------------------------
    sg = dict(schwelle=-18.0, ratio=4, knie=0.0, bereich=-30.0, lookahead=0.0)
    for a in [15, 25, 30]:
        f.append(fall(f"t_attack{a:03d}", sprung(), [band(200, 2000, attack=a, release=20, **sg)]))
    for a in [0, 10, 20, 35, 50]:
        f.append(fall(f"t_breit_attack{a:03d}", sprung(), [band(30, 30000, attack=a, release=20, **sg)]))
    for r in [0, 50]:
        f.append(fall(f"t_breit_release{r:03d}", sprung(), [band(30, 30000, attack=20, release=r, **sg)]))
    for a in [0, 20, 50]:
        f.append(fall(f"t_ohne_la_attack{a:03d}", sprung(), [band(200, 2000, attack=a, release=20, **sg)], lookahead_an=False))
    for r in [0, 50]:
        f.append(fall(f"t_ohne_la_release{r:03d}", sprung(), [band(200, 2000, attack=20, release=r, **sg)], lookahead_an=False))
    for a in [0, 20]:
        f.append(fall(f"t_ohne_la_breit_attack{a:03d}", sprung(), [band(30, 30000, attack=a, release=20, **sg)], lookahead_an=False))
    f.append(fall("t_stufe_-6_-17", sprung(pegel=(-36.0, -6.0, -17.0)), [band(200, 2000, attack=20, release=20, **sg)]))
    gate = dict(exp=True, schwelle=-18.0, ratio=4, knie=0.0, bereich=-12.0, lookahead=0.0)
    for r in [0, 50]:
        f.append(fall(f"t_exp_release{r:03d}", sprung(), [band(200, 2000, attack=20, release=r, **gate)]))
    for a in [0, 50]:
        f.append(fall(f"t_exp_attack{a:03d}", sprung(), [band(200, 2000, attack=a, release=20, **gate)]))
    gate8 = dict(gate, schwelle=-8.0)
    f.append(fall("t_exp_schwelle-8", sprung(), [band(200, 2000, attack=20, release=20, **gate8)]))
    f.append(fall("t_exp_breit", sprung(), [band(30, 30000, attack=20, release=20, **gate)]))
    auf = dict(schwelle=-18.0, ratio=4, knie=0.0, bereich=12.0, lookahead=0.0)
    for r in [0, 50]:
        f.append(fall(f"t_auf_release{r:03d}", sprung(), [band(200, 2000, attack=20, release=r, **auf)]))

    # ======================= ab hier mit Expert Mode ===========================================
    ex = [{"p": 142, "normiert": 1.0}]

    def expert(f_, promb=(), eigen=(), **kw):
        return dict(f_, extra_promb=ex + list(promb), extra_eigen=list(eigen), **kw)

    # --- Stereo-Kopplung: Auslöser nur rechts, Messton auf beiden; ausgewertet wird links -----
    breit = lambda: [band(30, 30000, schwelle=-30.0, ratio=4, knie=0.0, bereich=-12.0, lookahead=0.0)]
    ton = lambda pegel, kanal="rechts": {"art": "band", "f_mess_hz": 1000.0, "pegel_mess_dbfs": -40.0, "f_ausloeser_hz": 300.0, "ziel": "haupt", "kanal": kanal, "pegel_dbfs": [-60.0, pegel, -60.0], "dauer_s": [0.3, 1.0, 2.0]}
    for proz in [100, 75, 50, 25, 0]:
        f.append(expert(fall(f"e_kopplung{proz:03d}_ausloeser_rechts", ton(-10.0), breit()), [{"p": 19, "normiert": proz / 200.0}], [{"p": mb(0, "kopplung"), "text": str(proz / 100.0)}]))
    for proz in [100, 50]:
        f.append(expert(fall(f"e_kopplung{proz:03d}_ausloeser_rechts_-20", ton(-20.0), breit()), [{"p": 19, "normiert": proz / 200.0}], [{"p": mb(0, "kopplung"), "text": str(proz / 100.0)}]))
    f.append(expert(fall("e_kopplung000_ausloeser_links", ton(-10.0, "links"), breit()), [{"p": 19, "normiert": 0.0}], [{"p": mb(0, "kopplung"), "text": "0"}]))
    # --- nur Mitte / nur Seite: Kennlinie, Ausgänge Mitte und Seite ---------------------------
    kl = {"art": "kennlinie", "periode": 48, "von_dbfs": -40.0, "bis_dbfs": -10.0, "schritt_db": 10.0, "einschwingen_s": 0.6, "fenster_s": 0.1}
    stark = lambda: [band(30, 30000, schwelle=-40.0, ratio_n=1.0, knie=0.0, bereich=-12.0)]
    for name, seite in [("mitte", 0.0), ("seite", 1.0)]:
        for proz in [100, 50]:
            for signal in ["links", "mitte", "seite"]:
                f.append(
                    expert(
                        fall(f"e_nur_{name}{proz:03d}_signal_{signal}", kl, stark()),
                        [{"p": 19, "normiert": 0.5 + proz / 200.0}, {"p": 20, "normiert": seite}],
                        [{"p": mb(0, "kopplung"), "text": str(1.0 + proz / 100.0)}, {"p": mb(0, "kanal"), "text": "Seite" if seite else "Mitte"}],
                        kanaele=signal,
                        ausgaenge="ms",
                    )
                )
    # --- freier Erkennungsbereich, internes Signal ---------------------------------------------
    sc = lambda a=20, r=20: [band(200, 2000, schwelle=-30.0, ratio=4, knie=0.0, bereich=-12.0, lookahead=0.0, attack=a, release=r)]
    frei_p = [{"p": 15, "normiert": 1.0}, {"p": 16, "normiert": r1.n_frequenz(3000)}, {"p": 17, "normiert": r1.n_frequenz(8000)}]
    frei_e = [{"p": mb(0, "sc_frei"), "text": "An"}, {"p": mb(0, "sc_von"), "text": "3000"}, {"p": mb(0, "sc_bis"), "text": "8000"}]
    intern = lambda f_aus: {"art": "band", "f_mess_hz": 1000.0, "pegel_mess_dbfs": -40.0, "f_ausloeser_hz": f_aus, "ziel": "haupt", "pegel_dbfs": [-60.0, -10.0, -60.0], "dauer_s": [0.3, 1.0, 2.0]}
    for f_aus in [5000.0, 3000.0, 700.0]:
        f.append(expert(fall(f"e_frei_intern_ausloeser{int(f_aus)}", intern(f_aus), sc()), frei_p, frei_e))
    # --- externe Sidechain (zuletzt) -----------------------------------------------------------
    an_sc = lambda f_aus: {"art": "band", "f_mess_hz": 1000.0, "pegel_mess_dbfs": -40.0, "f_ausloeser_hz": f_aus, "ziel": "sidechain", "pegel_dbfs": [-60.0, -10.0, -60.0], "dauer_s": [0.3, 1.0, 2.0]}
    extern_p, extern_e = [{"p": 18, "normiert": 1.0}], [{"p": mb(0, "quelle"), "text": "Sidechain"}]
    for a, r in [(20, 20), (0, 0), (50, 50)]:
        f.append(expert(fall(f"e_sc_extern_a{a:03d}_r{r:03d}", an_sc(1000.0), sc(a, r)), extern_p, extern_e))
    f.append(expert(fall("e_sc_extern_ausloeser2000", an_sc(2000.0), sc()), extern_p, extern_e))
    f.append(expert(fall("e_sc_extern_ausloeser4000", an_sc(4000.0), sc()), extern_p, extern_e))
    f.append(expert(fall("e_sc_extern_frei_ausloeser5000", an_sc(5000.0), sc()), extern_p + frei_p, extern_e + frei_e))
    f.append(expert(fall("e_sc_extern_frei_ausloeser700", an_sc(700.0), sc()), extern_p + frei_p, extern_e + frei_e))
    return f


def main():
    karte = json.loads((ZIEL / "referenz/reglerwege.json").read_text(encoding="utf-8"))
    kopf = {"abtastrate": 48000, "blockgroesse": 512, "rohdaten": False}
    original = dict(kopf, aus=str((ZIEL / "referenz3").relative_to(ROOT)), titel="Pro-MB: dritte Referenzreihe (OSY-61)", kandidaten={"promb": {"spec": r1.PROMB, "halten": True}}, faelle=[])
    eigen = dict(kopf, aus="target/messplatz/mb-eigen3", titel="Multiband-Dynamik: dritte Reihe", kandidaten={"multiband": {"spec": "eigen:multiband"}}, faelle=[])
    namen = set()
    for f in faelle():
        assert f["name"] not in namen, f["name"]
        namen.add(f["name"])
        # Vorbild: Flanken über den Reglerweg (auch Zwischenwerte); eigenes Gerät: als Zahl
        fp = copy.deepcopy(f)
        for b in fp["baender"]:
            for k in ["slo", "shi"]:
                if k in b:
                    b[k + "_n"] = n_flanke(b.pop(k))
        for reihe, name, schritte in [(original, "promb", r1.promb_schritte(fp) + f.get("extra_promb", [])), (eigen, "multiband", r1.eigen_schritte(f, karte) + f.get("extra_eigen", []))]:
            for s in schritte:
                if name == "promb":
                    assert 0 <= s["p"] <= 150 and ("text" in s) != ("normiert" in s) and 0.0 <= s.get("normiert", 0.0) <= 1.0, (f["name"], s)
            neu = {"name": f["name"], "messung": f["messung"], "einstellung": {name: schritte}}
            for k in ["kanaele", "ausgaenge"]:
                if k in f:
                    neu[k] = f[k]
            reihe["faelle"].append(neu)
    r1.schreiben(ZIEL / "referenz3/reihe.json", original)
    r1.schreiben(ZIEL / "eigen3/reihe.json", eigen)


if __name__ == "__main__":
    main()
