#!/usr/bin/env python3
"""Abgleich der Multiband-Dynamik (OSY-61) mit dem Vorbild aus den gespeicherten Messdaten.

    python3 tools/messplatz/mb_multiband_abgleich.py reglerwege
        liest aus `referenz/*/promb/fall.json`, welche Anzeige zu welchem Reglerweg gehört,
        und schreibt `referenz/reglerwege.json` (braucht `reihe_mb_multiband.py` für die Fälle
        mit normiert gesetzten Reglern).

    python3 tools/messplatz/mb_multiband_abgleich.py abgleich [--eigen target/messplatz/mb-eigen]
        vergleicht jeden Fall der drei Referenzreihen (`referenz`, `referenz2`, `referenz3`) mit
        der Messung des eigenen Geräts (`target/messplatz/mb-eigen`, `-eigen2`, `-eigen3`) und
        schreibt `abgleich.json`, `abgleich.md` (Tabelle je Fall) und Bilder nach `bilder/`.

Das Vorbild wird hier nicht geladen; alles kommt aus `daten.json` und `fall.json`.
"""
import json
import math
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
ZIEL = ROOT / "docs/messungen/messplatz/mb-multiband"
REF = ZIEL / "referenz"


def lade(ordner, fall, kandidat):
    p = Path(ordner) / fall / kandidat
    with open(p / "daten.json", encoding="utf-8") as f:
        d = json.load(f)
    return d["fall"], d["ergebnis"]


def zahl(text):
    m = re.search(r"[-+]?\d+(?:\.\d+)?", text.replace(",", "."))
    return float(m.group(0)) if m else None


def reglerwege():
    karte = {"flanke": {}, "ratio": {}, "knie": {}, "pegel": {}, "solo_stumm": {}}
    reihe = json.loads((REF / "reihe.json").read_text(encoding="utf-8"))
    for f in reihe["faelle"]:
        try:
            fall, _ = lade(REF, f["name"], "promb")
        except FileNotFoundError:
            continue
        gesetzt = {p["id"]: p for p in fall["kandidat"]["parameter"]}
        for schritt in f["einstellung"]["promb"]:
            if "normiert" not in schritt or schritt["p"] >= 132:
                continue
            k = schritt["p"] % 22
            p = gesetzt.get(schritt["p"])
            if p is None:
                continue
            schluessel = f"{schritt['normiert']:.6f}"
            if k in (2, 4):
                karte["flanke"][schluessel] = zahl(p["text"])
            elif k == 8:
                karte["ratio"][schluessel] = zahl(p["text"])
            elif k == 11:
                karte["knie"][schluessel] = zahl(p["text"])
            elif k == 13:
                karte["pegel"][schluessel] = zahl(p["text"])
            elif k == 21:
                karte["solo_stumm"][schluessel] = "stumm" if p["text"] == "Mute" else ("solo" if p["text"].startswith("Solo") else "normal")
    (REF / "reglerwege.json").write_text(json.dumps(karte, ensure_ascii=False, indent=1, sort_keys=True) + "\n", encoding="utf-8")
    for k, v in karte.items():
        print(k, v)


# ---------------------------------------------------------------------------
# Vergleich
# ---------------------------------------------------------------------------


def interp(x, xs, ys):
    if x <= xs[0]:
        return ys[0]
    for i in range(1, len(xs)):
        if x <= xs[i]:
            t = (x - xs[i - 1]) / (xs[i] - xs[i - 1])
            return ys[i - 1] + t * (ys[i] - ys[i - 1])
    return ys[-1]


def abwickeln(grad):
    aus = [grad[0]]
    for g in grad[1:]:
        d = g - aus[-1]
        d -= 360.0 * round(d / 360.0)
        aus.append(aus[-1] + d)
    return aus


def vergleich_frequenzgang(a, b):
    f = a["frequenz_hz"]
    wahl = [i for i, x in enumerate(f) if 20.0 <= x <= 20000.0]
    db = max(abs(a["betrag_db"][i] - b["betrag_db"][i]) for i in wahl)
    wo = max(wahl, key=lambda i: abs(a["betrag_db"][i] - b["betrag_db"][i]))
    pa, pb = abwickeln(a["phase_grad"]), abwickeln(b["phase_grad"])
    # Phase nur, wo beide hörbar Pegel haben (unter −60 dB ist sie Rauschen)
    laut = [i for i in wahl if a["betrag_db"][i] > -60 and b["betrag_db"][i] > -60]
    phase = max((abs(pa[i] - pb[i]) for i in laut), default=0.0)
    return {"betrag_db": db, "bei_hz": f[wo], "phase_grad": phase}


def vergleich_kennlinie(a, b):
    ga = [p["aus_dbfs"] - p["ein_dbfs"] for p in a["punkte"]]
    gb = [p["aus_dbfs"] - p["ein_dbfs"] for p in b["punkte"]]
    d = [abs(x - y) for x, y in zip(ga, gb)]
    i = max(range(len(d)), key=lambda k: d[k])
    return {"gain_db": d[i], "bei_dbfs": a["punkte"][i]["ein_dbfs"]}


def vergleich_sprung(a, b):
    aus = {}
    for name, i in (("attack", 0), ("release", 1)):
        sa, sb = a["spruenge"][i], b["spruenge"][i]
        aus[name] = {"t63_ms": [None if s["t63_s"] is None else 1000 * s["t63_s"] for s in (sa, sb)], "ende_db": [sa["g_ende_db"], sb["g_ende_db"]]}
    # Verlauf: größte Abweichung außerhalb von 10 ms um die Sprünge (dort misst das Verfahren
    # den Einschwinger der Bandfilter mit)
    ta, ga = a["verlauf"]["zeit_s"], a["verlauf"]["verstaerkung_db"]
    tb, gb = b["verlauf"]["zeit_s"], b["verlauf"]["verstaerkung_db"]
    spruenge = [s["zeit_s"] for s in a["spruenge"]]
    groesste, wo = 0.0, 0.0
    for t, g in zip(ta[::8], ga[::8]):
        if any(-0.025 < t - s < 0.012 for s in spruenge) or t < 0.02:
            continue
        d = abs(g - interp(t, tb, gb))
        if d > groesste:
            groesste, wo = d, t
    aus["verlauf_db"] = groesste
    aus["bei_s"] = wo
    return aus


def vergleich_harmonische(a, b):
    return [{"hz": ta["frequenz_hz"], "thd_db": [ta["thd_db"], tb["thd_db"]], "alias_db": [ta["alias_db"], tb["alias_db"]], "gain_db": [ta["verstaerkung_db"], tb["verstaerkung_db"]]} for ta, tb in zip(a["toene"], b["toene"])]


def bild(pfad, titel, kurven, xlabel, ylabel, logx=False, xlim=None, ylim=None):
    import matplotlib

    matplotlib.use("Agg")
    import matplotlib.pyplot as plt

    fig, ax = plt.subplots(figsize=(8.0, 4.2), dpi=110)
    for name, x, y, stil in kurven:
        ax.plot(x, y, stil, label=name, linewidth=1.4)
    if logx:
        ax.set_xscale("log")
    if xlim:
        ax.set_xlim(*xlim)
    if ylim:
        ax.set_ylim(*ylim)
    ax.set_title(titel, fontsize=10)
    ax.set_xlabel(xlabel)
    ax.set_ylabel(ylabel)
    ax.grid(True, which="both", alpha=0.25)
    ax.legend(fontsize=8)
    fig.tight_layout()
    pfad.parent.mkdir(parents=True, exist_ok=True)
    fig.savefig(pfad)
    plt.close(fig)


REIHEN = [("referenz", "eigen", "target/messplatz/mb-eigen", "Erste Reihe"), ("referenz2", "eigen2", "target/messplatz/mb-eigen2", "Zweite Reihe (Messarten aus Paket M)"), ("referenz3", "eigen3", "target/messplatz/mb-eigen3", "Dritte Reihe (Expert Mode, gebrochene Flanken, Sonderfälle, Zeitverhalten)")]


def gain_punkte(e):
    """Verstärkung je Punkt einer Kennlinie; ein stiller Kanal zählt als −120 dB."""
    return [max(p.get("verstaerkung_db", p["aus_dbfs"] - p["ein_dbfs"]), -120.0) for p in e["punkte"]]


def vergleich_fall(a, b, fa, fb):
    art = a["art"]
    e = {"art": art, "latenz": [fa["latenz_gemeldet"], fb["latenz_gemeldet"]]}
    if art == "frequenzgang":
        e.update(vergleich_frequenzgang(a, b))
        kurz = f"Betrag {e['betrag_db']:.2f} dB bei {e['bei_hz']:.0f} Hz, Phase {e['phase_grad']:.1f}°"
    elif art == "kennlinie":
        ga, gb = gain_punkte(a), gain_punkte(b)
        d = [abs(x - y) for x, y in zip(ga, gb)]
        i = max(range(len(d)), key=lambda k: d[k])
        e.update({"gain_db": d[i], "bei_dbfs": a["punkte"][i]["ein_dbfs"], "gain": [ga, gb]})
        kurz = f"{e['gain_db']:.2f} dB bei {e['bei_dbfs']:.0f} dBFS (lautester Punkt {ga[-1]:.2f} / {gb[-1]:.2f} dB)"
    elif art == "zeitverhalten":
        e.update(vergleich_sprung(a, b))
        t = lambda v: "–" if v is None else f"{v:.2f}" if v < 10 else f"{v:.0f}"
        kurz = f"Attack 63 % {t(e['attack']['t63_ms'][0])} / {t(e['attack']['t63_ms'][1])} ms, Release {t(e['release']['t63_ms'][0])} / {t(e['release']['t63_ms'][1])} ms, eingeschwungen {e['attack']['ende_db'][0]:.2f} / {e['attack']['ende_db'][1]:.2f} dB"
    elif art == "aliasprofil":
        ma, mb = max(a["pegel"][0]["alias_db"]), max(b["pegel"][0]["alias_db"])
        e["alias_db"] = [ma, mb]
        kurz = f"stärkster Alias {ma:.0f} / {mb:.0f} dB"
    elif art == "vorecho":
        e["vor_latenz_energie_db"] = [a["vor_latenz_energie_db"], b["vor_latenz_energie_db"]]
        kurz = f"Energie vor der Latenz {a['vor_latenz_energie_db']:.2f} / {b['vor_latenz_energie_db']:.2f} dB"
    else:
        e["toene"] = vergleich_harmonische(a, b)
        kurz = "; ".join(f"{t['hz']:.0f} Hz THD {t['thd_db'][0]:.0f} / {t['thd_db'][1]:.0f} dB, Alias {t['alias_db'][0]:.0f} / {t['alias_db'][1]:.0f} dB" for t in e["toene"])
    return e, kurz


def abgleich(eigen_ordner):
    ergebnis = {}
    text = ["# Abgleich je Fall (erzeugt von tools/messplatz/mb_multiband_abgleich.py)\n", "Je Zeile: Vorbild / eigenes Gerät. Das Vorbild kommt aus den gespeicherten Messdaten.\n"]
    kopf = "| Fall | Latenz | größte Abweichung (bei Sprung, Obertönen und Vor-Echo: Vorbild / eigen) |\n|---|---|---|"
    for ref_name, reihe_name, ordner, titel in REIHEN:
        ref = ZIEL / ref_name
        ordner = eigen_ordner if ref_name == "referenz" else ROOT / ordner
        reihe = json.loads((ZIEL / reihe_name / "reihe.json").read_text(encoding="utf-8"))
        zeilen = []
        for f in reihe["faelle"]:
            name = f["name"]
            try:
                fa, a = lade(ref, name, "promb")
                fb, b = lade(ordner, name, "multiband")
            except FileNotFoundError as e:
                print("fehlt:", name, e)
                continue
            e, kurz = vergleich_fall(a, b, fa, fb)
            ergebnis[name] = e
            zeilen.append(f"| `{name}` | {e['latenz'][0]} / {e['latenz'][1]} | {kurz} |")
        text += [f"\n## {titel}\n", kopf] + zeilen
        print(ref_name, len(zeilen), "Fälle verglichen")
    (ZIEL / "abgleich.json").write_text(json.dumps(ergebnis, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    (ZIEL / "abgleich.md").write_text("\n".join(text) + "\n", encoding="utf-8")

    # Bilder: je Gruppe einige Fälle übereinander
    b = ZIEL / "bilder"

    def wo(n):
        """Referenzordner und Ordner des eigenen Geräts zu einem Fall."""
        for ref_name, _, ordner, _ in REIHEN:
            if (ZIEL / ref_name / n).is_dir():
                return ZIEL / ref_name, (eigen_ordner if ref_name == "referenz" else ROOT / ordner)
        raise FileNotFoundError(n)

    def fg(namen, datei, titel, ylim):
        kurven = []
        for n in namen:
            _, a = lade(wo(n)[0], n, "promb")
            _, e = lade(wo(n)[1], n, "multiband")
            kurven.append((f"Vorbild {n}", a["frequenz_hz"], a["betrag_db"], "-"))
            kurven.append((f"eigen {n}", e["frequenz_hz"], e["betrag_db"], "--"))
        bild(b / datei, titel, kurven, "Hz", "dB", logx=True, xlim=(20, 20000), ylim=ylim)

    fg(["f_dyn_pegel-12", "f_dyn_pegel+12", "f_dyn_pegel_min"], "flanken-dynamisch.png", "Dynamisch: Band 200–2000 Hz, 24 dB/Okt, Bandpegel −12 / +12 / −30 dB", (-32, 14))
    fg(["f_lin_flanke6_pegel-12", "f_lin_flanke12_pegel-12", "f_lin_flanke48_pegel-12"], "flanken-linear.png", "Linear: Flanken 6 / 12 / 48 dB/Okt, Bandpegel −12 dB", (-13, 1))
    fg(["f_min_flanke6_pegel-12", "f_min_flanke18_pegel-12", "f_min_flanke48_pegel-12"], "flanken-minimal.png", "Minimal: Flanken 6 / 18 / 48 dB/Okt, Bandpegel −12 dB", (-13, 1))
    fg(["f_dyn_flanke6_pegel-12", "f_dyn_flanke18_pegel-12", "f_dyn_schmal_pegel-12"], "flanken-dynamisch-abweichung.png", "Dynamisch: 6 und 18 dB/Okt, schmales Band 1–1,5 kHz", (-13, 1))
    fg(["d_m1_stumm", "d_m2_stumm", "f_dyn_solostumm2", "d_m8_stumm", "d_schmal_stumm"], "dynamisch-stumm.png", "Dynamisch, stumm: 6 / 12 / 24 / 48 dB/Okt und schmales Band", (-62, 2))
    fg(["f_dyn_flanke12_48_pegel-12", "d_kanten_2_4_pegel-12", "d_kanten_2_8_pegel-24", "d_kanten_2_8_stumm"], "dynamisch-verschiedene-flanken.png", "Dynamisch, verschieden steile Kanten: 12/48 und 12/24 dB/Okt bei −12 dB, 12/48 bei −24 dB und stumm", (-30, 2))
    fg(["d_m1p5_pegel-24", "d_m2p5_pegel-12", "d_m3p5_pegel-12", "d_m5p5_pegel-12", "d_m7p5_pegel-12"], "dynamisch-gebrochene-flanken.png", "Dynamisch, gebrochene Flanken: 9 (−24 dB), 15, 21, 33 und 45 dB/Okt (−12 dB)", (-16, 1))
    fg(["lin_m1p5_pegel-12", "lin_m4p5_pegel-12", "min_m2p5_pegel-12", "min_m3p5_pegel-12"], "gebrochene-flanken-linear-minimal.png", "Linear 9 und 27 dB/Okt (stufenlos), Minimal 15 und 21 dB/Okt (wie 12 und 24)", (-13, 1))
    fg(["f_dyn_2neben_-6_-6", "f_lin_2neben_-6_-6", "f_dyn_solostumm2"], "nebeneinander-und-stumm.png", "Zwei Bänder nebeneinander (−6/−6 dB) und Stumm", (-36, 1))

    def phase(namen, datei, titel):
        kurven = []
        for n in namen:
            _, a = lade(wo(n)[0], n, "promb")
            _, e = lade(wo(n)[1], n, "multiband")
            kurven.append((f"Vorbild {n}", a["frequenz_hz"], abwickeln(a["phase_grad"]), "-"))
            kurven.append((f"eigen {n}", e["frequenz_hz"], abwickeln(e["phase_grad"]), "--"))
        bild(b / datei, titel, kurven, "Hz", "Grad", logx=True, xlim=(20, 20000))

    phase(["n_min_1band", "n_min_1band_flanke12", "n_min_4ganz", "n_min_6gemischt"], "phase-minimal-neutral.png", "Minimal, neutral: Phase der Summe (Betrag 0 dB)")

    def kl(namen, datei, titel):
        kurven = []
        for n in namen:
            _, a = lade(wo(n)[0], n, "promb")
            _, e = lade(wo(n)[1], n, "multiband")
            kurven.append((f"Vorbild {n}", [p["ein_dbfs"] for p in a["punkte"]], [p["aus_dbfs"] - p["ein_dbfs"] for p in a["punkte"]], "-"))
            kurven.append((f"eigen {n}", [p["ein_dbfs"] for p in e["punkte"]], [p["aus_dbfs"] - p["ein_dbfs"] for p in e["punkte"]], "--"))
        bild(b / datei, titel, kurven, "Eingang dBFS (1 kHz)", "Verstärkung dB")

    kl(["k_komp_ratio_n1", "k_komp_ratio_n3", "k_komp_ratio_n5", "k_komp_bereich-12", "k_komp_bereich-12_knie24"], "kennlinie-kompression.png", "Kompression abwärts: Ratio 1,25 / 4 / 100, Bereich −12 mit Knie 0 und 24")
    kl(["k_komp_aufwaerts_bereich+12", "k_komp_aufwaerts_bereich+12_knie24", "k_exp_abwaerts_bereich-30", "k_exp_abwaerts_knie24", "k_exp_aufwaerts_bereich+12"], "kennlinie-expansion-aufwaerts.png", "Kompression aufwärts und Expansion")

    def sp(namen, datei, titel, xlim):
        kurven = []
        for n in namen:
            _, a = lade(wo(n)[0], n, "promb")
            _, e = lade(wo(n)[1], n, "multiband")
            kurven.append((f"Vorbild {n}", a["verlauf"]["zeit_s"], a["verlauf"]["verstaerkung_db"], "-"))
            kurven.append((f"eigen {n}", e["verlauf"]["zeit_s"], e["verlauf"]["verstaerkung_db"], "--"))
        bild(b / datei, titel, kurven, "s", "Verstärkung dB", xlim=xlim)

    sp(["s_attack020_release020", "s_attack050_release020", "s_attack075_release020"], "sprung-attack.png", "Attack 20 / 50 / 75 %", (0.28, 0.6))
    sp(["s_attack020_release000", "s_attack020_release020", "s_attack020_release050", "s_attack020_release075"], "sprung-release.png", "Release 0 / 20 / 50 / 75 %", (1.25, 3.3))
    sp(["s_lookahead05p0ms", "s_lookahead20p0ms", "s_lookahead_abgeschaltet"], "sprung-lookahead.png", "Lookahead 5 ms, 20 ms, abgeschaltet", (0.27, 0.32))
    sp(["t_attack015", "t_attack025", "t_ohne_la_attack020", "t_breit_attack000"], "sprung-attack-schnell.png", "Attack am schnellen Ende: 15 und 25 %, 20 % ohne Lookahead, 0 % im ganzen Bereich", (0.298, 0.306))
    sp(["t_exp_release000", "t_exp_attack050", "t_exp_release050", "t_auf_release000"], "sprung-unter-der-schwelle.png", "Unter der Schwelle: Expansion Release 0 / 20 / 50 %, Kompression aufwärts Release 0 %", (1.25, 2.4))
    sp(["e_kopplung025_ausloeser_rechts", "e_kopplung050_ausloeser_rechts", "e_kopplung100_ausloeser_rechts"], "kopplung.png", "Stereo-Kopplung 25 / 50 / 100 %: Auslöser rechts, Pegeländerung links", (0.25, 0.6))


if __name__ == "__main__":
    if len(sys.argv) > 1 and sys.argv[1] == "reglerwege":
        reglerwege()
    elif len(sys.argv) > 1 and sys.argv[1] == "abgleich":
        ordner = sys.argv[sys.argv.index("--eigen") + 1] if "--eigen" in sys.argv else "target/messplatz/mb-eigen"
        abgleich(ROOT / ordner)
    else:
        print(__doc__)
