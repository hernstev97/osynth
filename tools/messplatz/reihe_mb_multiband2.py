#!/usr/bin/env python3
"""Zweite Messreihe für die Multiband-Dynamik (OSY-61) mit den Messarten aus Paket M: Summe der
Weiche (jedes Band solo, komplex addiert), Vor-Echo, Aliasing über die Frequenz, Stereo-Kopplung
und Mitte/Seite, Zeitverhalten eines Messtons mit Auslöser im Nachbarband und an der Sidechain.

Schreibt `docs/messungen/messplatz/mb-multiband/referenz2/reihe.json` (Vorbild, `"halten": true`;
**nur geplant laufen lassen**) und `eigen2/reihe.json` (eigenes Gerät, Ergebnis nach
`target/messplatz/mb-eigen2`). Die Fälle mit Sidechain stehen am Ende: Scheitert einer am
Vorbild, wird es danach nicht neu geladen.
"""
import json
from pathlib import Path

import reihe_mb_multiband as r1

ROOT = r1.ROOT
ZIEL = r1.ZIEL


def mb(platz, k):
    return r1.MB_BAND_BASIS + r1.MB_JE_BAND * platz + r1.MB_K[k]


def faelle():
    f = []
    band = r1.band
    fg = {"art": "frequenzgang", "laenge_s": 1.0}
    # --- Summe der Weiche: drei Bänder über das ganze Spektrum, jedes solo, addiert -----------
    drei = [band(30, 300), band(300, 3000), band(3000, 30000)]
    for m in r1.MODI:
        teile = {}
        for i, name in enumerate(["tief", "mitte", "hoch"]):
            teile[name] = {"promb": [{"p": 22 * i + 21, "normiert": 1.0 / 3.0}], "multiband": [{"p": mb(i, "solo"), "text": "An"}]}
        f.append(dict(r1.fall(f"summe_{m}", fg, drei, modus=m), neutral=True, summe={"teile": teile}))
    # --- Vor-Echo: Band 200–2000 Hz mit −12 dB --------------------------------------------------
    ve = {"art": "vorecho", "laenge_s": 2.0}
    f.append(r1.fall("vorecho_lin_flanke24", ve, [band(200, 2000, pegel=-12)], modus="lin"))
    f.append(r1.fall("vorecho_lin_flanke48", ve, [band(200, 2000, pegel=-12, slo=48, shi=48)], modus="lin"))
    f.append(r1.fall("vorecho_dyn_flanke24", ve, [band(200, 2000, pegel=-12)], modus="dyn"))
    # --- Aliasing über die Frequenz bei schnellster Regelung ---------------------------------
    regelt = dict(schwelle=-18.0, ratio=4, knie=0.0, bereich=-12.0, attack=0, release=0)
    for os in [1, 2, 4]:
        f.append(r1.fall(f"alias_os{os}", {"art": "aliasprofil", "pegel_dbfs": [-6.0]}, [band(50, 10000, **regelt)], os=os))
    # --- Nachbarband: Auslöser 300 Hz im unteren Band, Messton im oberen bzw. im selben -----
    zwei = lambda: [band(100, 1000, schwelle=-30.0, ratio=4, knie=0.0, bereich=-12.0, lookahead=0.0), band(1000, 8000)]
    ton = lambda f_mess: {"art": "band", "f_mess_hz": f_mess, "pegel_mess_dbfs": -40.0, "f_ausloeser_hz": 300.0, "ziel": "haupt", "pegel_dbfs": [-60.0, -10.0, -60.0], "dauer_s": [0.3, 1.0, 2.0]}
    for m in r1.MODI:
        f.append(r1.fall(f"nachbar_{m}_messton4k", ton(4000.0), zwei(), modus=m))
    f.append(r1.fall("nachbar_dyn_messton600", ton(600.0), zwei(), modus="dyn"))
    # --- Stereo-Kopplung: Auslöser nur links, Messton auf beiden Kanälen, Band ohne Kanten ----
    breit = lambda: [band(30, 30000, schwelle=-30.0, ratio=4, knie=0.0, bereich=-12.0, lookahead=0.0)]
    links = dict(ton(1000.0), kanal="links")
    for name, n, eigen in [("100", 0.5, 1.0), ("050", 0.25, 0.5), ("000", 0.0, 0.0)]:
        f.append(dict(r1.fall(f"kopplung{name}_ausloeser_links", links, breit()), extra_promb=[{"p": 19, "normiert": n}], extra_eigen=[{"p": mb(0, "kopplung"), "text": str(eigen)}]))
    # --- Mitte/Seite: Signal nur links (Mitte und Seite gleich laut), Ausgänge Mitte und Seite -
    kl = {"art": "kennlinie", "periode": 48, "von_dbfs": -40.0, "bis_dbfs": -10.0, "schritt_db": 10.0, "einschwingen_s": 0.6, "fenster_s": 0.1}
    stark = lambda: [band(30, 30000, schwelle=-40.0, ratio_n=1.0, knie=0.0, bereich=-12.0)]
    for name, seite in [("mitte", 0.0), ("seite", 1.0)]:
        f.append(dict(r1.fall(f"nur_{name}_signal_links", kl, stark()), kanaele="links", ausgaenge="ms", extra_promb=[{"p": 19, "normiert": 1.0}, {"p": 20, "normiert": seite}], extra_eigen=[{"p": mb(0, "kopplung"), "text": "2"}, {"p": mb(0, "kanal"), "text": "Seite" if seite else "Mitte"}]))
    f.append(dict(r1.fall("balance_seite-6db_signal_links", fg, [band(200, 2000)]), kanaele="links", ausgaenge="ms", extra_promb=[{"p": 14, "normiert": 0.25}], extra_eigen=[{"p": mb(0, "balance"), "text": "-0.5"}]))
    # --- externe Sidechain (zuletzt) -----------------------------------------------------------
    sc = lambda: [band(200, 2000, schwelle=-30.0, ratio=4, knie=0.0, bereich=-12.0, lookahead=0.0)]
    an_sc = lambda f_aus: {"art": "band", "f_mess_hz": 1000.0, "pegel_mess_dbfs": -40.0, "f_ausloeser_hz": f_aus, "ziel": "sidechain", "pegel_dbfs": [-60.0, -10.0, -60.0], "dauer_s": [0.3, 1.0, 2.0]}
    extern_p, extern_e = [{"p": 18, "normiert": 1.0}], [{"p": mb(0, "quelle"), "text": "Sidechain"}]
    f.append(dict(r1.fall("sidechain_extern", an_sc(1000.0), sc()), extra_promb=extern_p, extra_eigen=extern_e))
    frei_p = extern_p + [{"p": 15, "normiert": 1.0}, {"p": 16, "normiert": r1.n_frequenz(3000)}, {"p": 17, "normiert": r1.n_frequenz(8000)}]
    frei_e = extern_e + [{"p": mb(0, "sc_frei"), "text": "An"}, {"p": mb(0, "sc_von"), "text": "3000"}, {"p": mb(0, "sc_bis"), "text": "8000"}]
    f.append(dict(r1.fall("sidechain_frei_3k_8k_ausloeser5k", an_sc(5000.0), sc()), extra_promb=frei_p, extra_eigen=frei_e))
    f.append(dict(r1.fall("sidechain_frei_3k_8k_ausloeser700", an_sc(700.0), sc()), extra_promb=frei_p, extra_eigen=frei_e))
    return f


def main():
    karte = json.loads((ZIEL / "referenz/reglerwege.json").read_text(encoding="utf-8"))
    kopf = {"abtastrate": 48000, "blockgroesse": 512, "rohdaten": False}
    original = dict(kopf, aus=str((ZIEL / "referenz2").relative_to(ROOT)), titel="Pro-MB: zweite Referenzreihe (OSY-61)", kandidaten={"promb": {"spec": r1.PROMB, "halten": True}}, faelle=[])
    eigen = dict(kopf, aus="target/messplatz/mb-eigen2", titel="Multiband-Dynamik: zweite Reihe", kandidaten={"multiband": {"spec": "eigen:multiband"}}, faelle=[])
    for f in faelle():
        for reihe, name, schritte in [(original, "promb", r1.promb_schritte(f) + f.get("extra_promb", [])), (eigen, "multiband", r1.eigen_schritte(f, karte) + f.get("extra_eigen", []))]:
            fall = {"name": f["name"], "messung": f["messung"], "einstellung": {name: schritte}}
            for k in ["neutral", "kanaele", "ausgaenge"]:
                if k in f:
                    fall[k] = f[k]
            if "summe" in f:
                fall["summe"] = {"teile": {t: {name: v[name]} for t, v in f["summe"]["teile"].items()}}
            reihe["faelle"].append(fall)
    r1.schreiben(ZIEL / "referenz2/reihe.json", original)
    r1.schreiben(ZIEL / "eigen2/reihe.json", eigen)


if __name__ == "__main__":
    main()
