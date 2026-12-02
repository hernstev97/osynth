#!/usr/bin/env python3
"""Abgleich der Multiband-Dynamik (OSY-61) mit dem Vorbild aus den gespeicherten Messdaten.

    python3 tools/messplatz/mb_multiband_abgleich.py reglerwege
        liest aus `referenz/*/promb/fall.json`, welche Anzeige zu welchem Reglerweg gehört,
        und schreibt `referenz/reglerwege.json` (braucht `reihe_mb_multiband.py` für die Fälle
        mit normiert gesetzten Reglern).

    python3 tools/messplatz/mb_multiband_abgleich.py abgleich [--eigen target/messplatz/mb-eigen]
        vergleicht jeden Fall der Referenz mit der Messung des eigenen Geräts und schreibt
        `abgleich.json`, `abgleich.md` (Tabelle je Fall) und Bilder nach `bilder/`.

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


def abgleich(eigen_ordner):
    reihe = json.loads((ZIEL / "eigen/reihe.json").read_text(encoding="utf-8"))
    ergebnis = {}
    zeilen = []
    for f in reihe["faelle"]:
        name = f["name"]
        try:
            fa, a = lade(REF, name, "promb")
            fb, b = lade(eigen_ordner, name, "multiband")
        except FileNotFoundError as e:
            print("fehlt:", name, e)
            continue
        art = a["art"]
        e = {"art": art, "latenz": [fa["latenz_gemeldet"], fb["latenz_gemeldet"]]}
        if art == "frequenzgang":
            e.update(vergleich_frequenzgang(a, b))
            kurz = f"Betrag {e['betrag_db']:.2f} dB bei {e['bei_hz']:.0f} Hz, Phase {e['phase_grad']:.1f}°"
        elif art == "kennlinie":
            e.update(vergleich_kennlinie(a, b))
            kurz = f"{e['gain_db']:.2f} dB bei {e['bei_dbfs']:.0f} dBFS"
        elif art == "zeitverhalten":
            e.update(vergleich_sprung(a, b))
            t = lambda v: "–" if v is None else f"{v:.1f}"
            kurz = f"Attack 63 % {t(e['attack']['t63_ms'][0])} / {t(e['attack']['t63_ms'][1])} ms, Release {t(e['release']['t63_ms'][0])} / {t(e['release']['t63_ms'][1])} ms, Verlauf {e['verlauf_db']:.2f} dB"
        else:
            e["toene"] = vergleich_harmonische(a, b)
            kurz = "; ".join(f"{t['hz']:.0f} Hz THD {t['thd_db'][0]:.0f} / {t['thd_db'][1]:.0f} dB, Alias {t['alias_db'][0]:.0f} / {t['alias_db'][1]:.0f} dB" for t in e["toene"])
        ergebnis[name] = e
        zeilen.append(f"| `{name}` | {e['latenz'][0]} / {e['latenz'][1]} | {kurz} |")
    (ZIEL / "abgleich.json").write_text(json.dumps(ergebnis, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    kopf = "| Fall | Latenz Vorbild / eigen | größte Abweichung (bei Sprung und Obertönen: Vorbild / eigen) |\n|---|---|---|\n"
    (ZIEL / "abgleich.md").write_text("# Abgleich je Fall (erzeugt von tools/messplatz/mb_multiband_abgleich.py)\n\n" + kopf + "\n".join(zeilen) + "\n", encoding="utf-8")
    print(len(zeilen), "Fälle verglichen")

    # Bilder: je Gruppe einige Fälle übereinander
    b = ZIEL / "bilder"

    def fg(namen, datei, titel, ylim):
        kurven = []
        for n in namen:
            _, a = lade(REF, n, "promb")
            _, e = lade(eigen_ordner, n, "multiband")
            kurven.append((f"Vorbild {n}", a["frequenz_hz"], a["betrag_db"], "-"))
            kurven.append((f"eigen {n}", e["frequenz_hz"], e["betrag_db"], "--"))
        bild(b / datei, titel, kurven, "Hz", "dB", logx=True, xlim=(20, 20000), ylim=ylim)

    fg(["f_dyn_pegel-12", "f_dyn_pegel+12", "f_dyn_pegel_min"], "flanken-dynamisch.png", "Dynamisch: Band 200–2000 Hz, 24 dB/Okt, Bandpegel −12 / +12 / −30 dB", (-32, 14))
    fg(["f_lin_flanke6_pegel-12", "f_lin_flanke12_pegel-12", "f_lin_flanke48_pegel-12"], "flanken-linear.png", "Linear: Flanken 6 / 12 / 48 dB/Okt, Bandpegel −12 dB", (-13, 1))
    fg(["f_min_flanke6_pegel-12", "f_min_flanke18_pegel-12", "f_min_flanke48_pegel-12"], "flanken-minimal.png", "Minimal: Flanken 6 / 18 / 48 dB/Okt, Bandpegel −12 dB", (-13, 1))
    fg(["f_dyn_flanke6_pegel-12", "f_dyn_flanke18_pegel-12", "f_dyn_schmal_pegel-12"], "flanken-dynamisch-abweichung.png", "Dynamisch, wo es abweicht: 6 und 18 dB/Okt, schmales Band 1–1,5 kHz", (-13, 1))
    fg(["f_dyn_2neben_-6_-6", "f_lin_2neben_-6_-6", "f_dyn_solostumm2"], "nebeneinander-und-stumm.png", "Zwei Bänder nebeneinander (−6/−6 dB) und Stumm", (-36, 1))

    def phase(namen, datei, titel):
        kurven = []
        for n in namen:
            _, a = lade(REF, n, "promb")
            _, e = lade(eigen_ordner, n, "multiband")
            kurven.append((f"Vorbild {n}", a["frequenz_hz"], abwickeln(a["phase_grad"]), "-"))
            kurven.append((f"eigen {n}", e["frequenz_hz"], abwickeln(e["phase_grad"]), "--"))
        bild(b / datei, titel, kurven, "Hz", "Grad", logx=True, xlim=(20, 20000))

    phase(["n_min_1band", "n_min_1band_flanke12", "n_min_4ganz", "n_min_6gemischt"], "phase-minimal-neutral.png", "Minimal, neutral: Phase der Summe (Betrag 0 dB)")

    def kl(namen, datei, titel):
        kurven = []
        for n in namen:
            _, a = lade(REF, n, "promb")
            _, e = lade(eigen_ordner, n, "multiband")
            kurven.append((f"Vorbild {n}", [p["ein_dbfs"] for p in a["punkte"]], [p["aus_dbfs"] - p["ein_dbfs"] for p in a["punkte"]], "-"))
            kurven.append((f"eigen {n}", [p["ein_dbfs"] for p in e["punkte"]], [p["aus_dbfs"] - p["ein_dbfs"] for p in e["punkte"]], "--"))
        bild(b / datei, titel, kurven, "Eingang dBFS (1 kHz)", "Verstärkung dB")

    kl(["k_komp_ratio_n1", "k_komp_ratio_n3", "k_komp_ratio_n5", "k_komp_bereich-12", "k_komp_bereich-12_knie24"], "kennlinie-kompression.png", "Kompression abwärts: Ratio 1,25 / 4 / 100, Bereich −12 mit Knie 0 und 24")
    kl(["k_komp_aufwaerts_bereich+12", "k_komp_aufwaerts_bereich+12_knie24", "k_exp_abwaerts_bereich-30", "k_exp_abwaerts_knie24", "k_exp_aufwaerts_bereich+12"], "kennlinie-expansion-aufwaerts.png", "Kompression aufwärts und Expansion")

    def sp(namen, datei, titel, xlim):
        kurven = []
        for n in namen:
            _, a = lade(REF, n, "promb")
            _, e = lade(eigen_ordner, n, "multiband")
            kurven.append((f"Vorbild {n}", a["verlauf"]["zeit_s"], a["verlauf"]["verstaerkung_db"], "-"))
            kurven.append((f"eigen {n}", e["verlauf"]["zeit_s"], e["verlauf"]["verstaerkung_db"], "--"))
        bild(b / datei, titel, kurven, "s", "Verstärkung dB", xlim=xlim)

    sp(["s_attack020_release020", "s_attack050_release020", "s_attack075_release020"], "sprung-attack.png", "Attack 20 / 50 / 75 %", (0.28, 0.6))
    sp(["s_attack020_release000", "s_attack020_release020", "s_attack020_release050", "s_attack020_release075"], "sprung-release.png", "Release 0 / 20 / 50 / 75 %", (1.25, 3.3))
    sp(["s_lookahead05p0ms", "s_lookahead20p0ms", "s_lookahead_abgeschaltet"], "sprung-lookahead.png", "Lookahead 5 ms, 20 ms, abgeschaltet", (0.27, 0.32))


if __name__ == "__main__":
    if len(sys.argv) > 1 and sys.argv[1] == "reglerwege":
        reglerwege()
    elif len(sys.argv) > 1 and sys.argv[1] == "abgleich":
        ordner = sys.argv[sys.argv.index("--eigen") + 1] if "--eigen" in sys.argv else "target/messplatz/mb-eigen"
        abgleich(ROOT / ordner)
    else:
        print(__doc__)
