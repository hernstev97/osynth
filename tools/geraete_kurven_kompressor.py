#!/usr/bin/env python3
"""Zeichnet die Messkurven des Kompressors (OSY-58) als PNG.

Liest die CSV-Dateien, die `cargo run --release -p osynth-geraete --example messung_kompressor`
nach docs/messungen/geraete/kompressor/ schreibt, und legt die Bilder daneben ab.

Aufruf (vom Repo-Wurzelverzeichnis):  python3 tools/geraete_kurven_kompressor.py [Ordner]

Braucht numpy und matplotlib, kein scipy.
"""
import csv
import sys
from collections import defaultdict
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np

ORDNER = Path(sys.argv[1] if len(sys.argv) > 1 else "docs/messungen/geraete/kompressor")

# Die sieben Schaltungstypen in fester Reihenfolge und mit fester Farbe (die Farbe gehört zum
# Typ, nicht zum Rang; Palette auf Farbfehlsichtigkeit geprüft).
TYPEN = ["digital", "studio_vca", "studio_fet", "klassik_vca", "bus_vca", "vintage_fet", "opto"]
NAMEN = {
    "digital": "Klar Digital",
    "studio_vca": "VCA Studio",
    "studio_fet": "FET Studio",
    "klassik_vca": "VCA Klassik",
    "bus_vca": "VCA Bus",
    "vintage_fet": "FET Vintage",
    "opto": "Opto Röhre",
}
FARBE = dict(zip(TYPEN, ["#257de0", "#f47230", "#00b894", "#f2a600", "#ee7fac", "#008a17", "#6a4ce2"]))
TINTE, TINTE2, RASTER = "#1f1f1f", "#6b6b6b", "#e4e4e4"

plt.rcParams.update(
    {
        "figure.dpi": 130,
        "savefig.dpi": 130,
        "font.size": 9,
        "axes.titlesize": 10,
        "axes.titleweight": "bold",
        "axes.titlelocation": "left",
        "axes.edgecolor": "#bdbdbd",
        "axes.labelcolor": TINTE2,
        "axes.spines.top": False,
        "axes.spines.right": False,
        "axes.grid": True,
        "axes.axisbelow": True,
        "grid.color": RASTER,
        "grid.linewidth": 0.6,
        "xtick.color": TINTE2,
        "ytick.color": TINTE2,
        "text.color": TINTE,
        "legend.frameon": False,
        "lines.linewidth": 1.6,
        "figure.facecolor": "white",
        "axes.facecolor": "white",
    }
)


def lesen(name):
    with open(ORDNER / name, newline="", encoding="utf-8") as f:
        zeilen = [z for z in csv.reader(f) if z and not z[0].startswith("#")]
    kopf, rest = zeilen[0], zeilen[1:]
    return [dict(zip(kopf, z)) for z in rest]


def zahl(x):
    try:
        return float(x)
    except ValueError:
        return float("nan")


def sichern(fig, name):
    fig.savefig(ORDNER / name, bbox_inches="tight")
    plt.close(fig)
    print(" ", name)


def raster_typen(breite=13.0, hoehe=6.0):
    fig, achsen = plt.subplots(2, 4, figsize=(breite, hoehe), sharex=True, sharey=True)
    achsen = achsen.ravel()
    achsen[7].axis("off")
    return fig, achsen


def kennlinie():
    daten = lesen("kennlinie.csv")
    faelle = [("standard", "−30 dB, 4:1, Knie 0,3"), ("hart", "−20 dB, 8:1, Knie 0"), ("weich", "−30 dB, 2:1, Knie 1"), ("grenze", "−50 dB, 30:1, Knie 0")]
    stil = {"standard": "-", "hart": "--", "weich": "-.", "grenze": ":"}
    fig, achsen = raster_typen()
    for ax, typ in zip(achsen, TYPEN):
        ax.plot([-60, 0], [-60, 0], color="#bdbdbd", linewidth=0.8)
        for fall, _ in faelle:
            z = [d for d in daten if d["typ"] == typ and d["fall"] == fall]
            x = [zahl(d["ein_db"]) for d in z]
            ax.plot(x, [zahl(d["soll_db"]) for d in z], stil[fall], color=FARBE[typ], linewidth=1.3)
            ax.plot(x, [zahl(d["ist_db"]) for d in z], "o", color=FARBE[typ], markersize=2.6, markeredgecolor="white", markeredgewidth=0.4)
        ax.set_title(NAMEN[typ])
        ax.set_xlim(-60, 0)
        ax.set_ylim(-60, 0)
    for ax in achsen[4:7]:
        ax.set_xlabel("Eingang, Spitze in dBFS")
    for ax in (achsen[0], achsen[4]):
        ax.set_ylabel("Ausgang in dBFS")
    griffe = [plt.Line2D([], [], color=TINTE2, linestyle=stil[f], linewidth=1.3, label=t) for f, t in faelle]
    griffe.append(plt.Line2D([], [], color=TINTE2, marker="o", linestyle="", markersize=4, label="gemessen (1-kHz-Stufensinus)"))
    achsen[7].legend(handles=griffe, loc="center left", title="Linie: kennlinie_db (Anzeige)")
    fig.suptitle("Statische Kennlinie je Schaltungstyp: Anzeige (Linien) und Messung (Punkte)", x=0.01, ha="left", fontweight="bold")
    fig.tight_layout()
    sichern(fig, "kennlinie.png")


def sprung():
    daten = lesen("sprung.csv")
    je = defaultdict(list)
    for d in daten:
        je[d["typ"]].append((zahl(d["t_ms"]), zahl(d["gr_db"])))
    fig, (a, b) = plt.subplots(1, 2, figsize=(12.5, 4.2), sharey=True)
    for typ in TYPEN:
        t, g = np.array(je[typ]).T
        a.plot(t, g, color=FARBE[typ], label=NAMEN[typ])
        b.plot(t - 1500.0, g, color=FARBE[typ], label=NAMEN[typ])
    a.set_xlim(-2, 45)
    a.set_title("Attack: Pegelsprung um 20 dB über die Schwelle bei t = 0")
    a.set_xlabel("Zeit in ms")
    a.set_ylabel("Pegelminderung in dB")
    b.set_xlim(-20, 600)
    b.set_title("Release: Pegel fällt bei t = 0 zurück")
    b.set_xlabel("Zeit in ms")
    a.invert_yaxis()
    b.legend(loc="lower right", ncol=2)
    fig.suptitle("Regler bei allen Typen gleich: Attack 10 ms, Release 100 ms, Ratio 4:1", x=0.01, ha="left", fontweight="bold")
    fig.tight_layout()
    sichern(fig, "sprung.png")


def zeiten_digital():
    d = lesen("zeiten_digital.csv")
    fig, (a, b) = plt.subplots(1, 2, figsize=(9.5, 3.8))
    att = [zahl(z["attack_ms"]) for z in d]
    rel = [zahl(z["release_ms"]) for z in d]
    a.plot(att, att, color="#bdbdbd", linewidth=0.8)
    a.plot(att, [zahl(z["attack63_ms"]) for z in d], "o-", color=FARBE["digital"], markersize=5)
    a.set_xscale("log")
    a.set_yscale("log")
    a.set_title("Attack: Zeit bis 63 %")
    a.set_xlabel("Regler in ms")
    a.set_ylabel("gemessen in ms")
    b.plot(rel, rel, color="#bdbdbd", linewidth=0.8, label="Regler")
    b.plot(rel, [r + 15 for r in rel], color="#bdbdbd", linewidth=0.8, linestyle="--", label="Regler + 15 ms Haltezeit")
    b.plot(rel, [zahl(z["release63_ms"]) for z in d], "o-", color=FARBE["digital"], markersize=5, label="gemessen")
    b.set_xscale("log")
    b.set_yscale("log")
    b.set_title("Release: Zeit bis 37 %")
    b.set_xlabel("Regler in ms")
    b.legend()
    fig.suptitle("Klar Digital: Nennwert gegen Messwert", x=0.01, ha="left", fontweight="bold")
    fig.tight_layout()
    sichern(fig, "zeiten_digital.png")


def spektrum():
    daten = lesen("spektrum.csv")
    je = defaultdict(list)
    for d in daten:
        je[d["typ"]].append((zahl(d["hz"]), zahl(d["db"])))
    fig, achsen = raster_typen()
    for ax, typ in zip(achsen, TYPEN):
        hz, db = np.array(je[typ]).T
        ax.vlines(hz, -150, db, color=FARBE[typ], linewidth=1.2)
        ax.set_title(NAMEN[typ])
        ax.set_xscale("log")
        ax.set_xlim(300, 24000)
        ax.set_ylim(-150, 5)
    for ax in achsen[4:7]:
        ax.set_xlabel("Frequenz in Hz")
    for ax in (achsen[0], achsen[4]):
        ax.set_ylabel("dB unter der Grundwelle")
    achsen[7].text(0.0, 0.5, "1-kHz-Sinus, 10 dB Pegelminderung,\nAttack 10 ms, Release 100 ms.\nGezeigt ist alles über −150 dB.", color=TINTE2, va="center")
    fig.suptitle("Spektrum je Schaltungstyp bei 10 dB Pegelminderung", x=0.01, ha="left", fontweight="bold")
    fig.tight_layout()
    sichern(fig, "spektrum.png")


def balken(ax, werte, boden, titel, ylabel):
    """Balken je Typ; `werte` in dB (negativ), gezeichnet von `boden` nach oben."""
    x = np.arange(len(TYPEN))
    hoehe = [max(w, boden) - boden for w in werte]
    ax.bar(x, hoehe, bottom=boden, width=0.62, color=[FARBE[t] for t in TYPEN])
    for xi, w in zip(x, werte):
        ax.text(xi, max(w, boden) + 2, f"{w:.0f}".replace("-", "−"), ha="center", va="bottom", fontsize=8, color=TINTE)
    ax.set_xticks(x)
    ax.set_xticklabels([NAMEN[t].replace(" ", "\n") for t in TYPEN], fontsize=8)
    ax.set_title(titel)
    ax.set_ylabel(ylabel)
    ax.grid(axis="x", visible=False)


def klirr():
    daten = lesen("klirr.csv")

    def wert(typ, fall, hz, feld="thd_db"):
        for d in daten:
            if d["typ"] == typ and d["fall"] == fall and d["hz"] == hz:
                return zahl(d[feld])
        return float("nan")

    fig, achsen = plt.subplots(2, 3, figsize=(13.5, 7.0), sharey=True)
    plan = [
        ("gr_10_db", "1000", "1 kHz, 10 dB Minderung, 10/100 ms"),
        ("gr_10_db", "100", "100 Hz, 10 dB Minderung, 10/100 ms"),
        ("gr_20_db", "1000", "1 kHz, 20 dB Minderung, 10/100 ms"),
        ("40hz_leicht_a0_r5", "40", "40 Hz, −20 dB, 2:1, Attack 0, Release 5 ms"),
        ("40hz_leicht_a50_r1000", "40", "40 Hz, −20 dB, 2:1, Attack 50, Release 1000 ms"),
        ("40hz_extrem", "40", "40 Hz, −50 dB, 30:1, Attack 0, Release 5 ms"),
    ]
    for ax, (fall, hz, titel) in zip(achsen.ravel(), plan):
        balken(ax, [wert(t, fall, hz) for t in TYPEN], -180, titel, "")
        ax.set_ylim(-180, 0)
    for ax in achsen[:, 0]:
        ax.set_ylabel("THD in dB (0 dB = 100 %)")
    fig.suptitle("Klirr je Schaltungstyp (Summe der Harmonischen, bezogen auf die Grundwelle)", x=0.01, ha="left", fontweight="bold")
    fig.tight_layout()
    sichern(fig, "klirr.png")


def aliasing():
    daten = lesen("aliasing_regelung.csv")
    fig, achsen = plt.subplots(1, 2, figsize=(12.5, 4.0), sharey=True)
    for ax, (att, rel, titel) in zip(achsen, [("0", "5", "Attack 0 ms, Release 5 ms (schnellste Zeiten)"), ("10", "100", "Attack 10 ms, Release 100 ms")]):
        for typ in TYPEN:
            z = [d for d in daten if d["typ"] == typ and d["attack_ms"] == att and d["release_ms"] == rel]
            ax.plot([zahl(d["hz"]) for d in z], [zahl(d["fremd_db"]) for d in z], "o-", color=FARBE[typ], markersize=5, markeredgecolor="white", label=NAMEN[typ])
        ax.set_xscale("log")
        ax.set_xticks([1000, 5000, 10000, 15000])
        ax.set_xticklabels(["1 kHz", "5 kHz", "10 kHz", "15 kHz"])
        ax.set_title(titel)
        ax.set_xlabel("Testton")
        ax.set_ylim(-160, -40)
    achsen[0].set_ylabel("nichtharmonische Anteile in dB\nunter der Grundwelle")
    achsen[1].legend(loc="upper left", bbox_to_anchor=(1.0, 1.0))
    fig.suptitle("Aliasing der Regelung: alles, was weder Grundwelle noch Harmonische ist (18 dB Minderung)", x=0.01, ha="left", fontweight="bold")
    fig.tight_layout()
    sichern(fig, "aliasing_regelung.png")

    daten = lesen("aliasing_verzerrung.csv")
    fig, ax = plt.subplots(figsize=(8.5, 4.0))
    stufen = [("Weich", "#257de0"), ("Hart", "#f47230"), ("Clip", "#00b894")]
    for stufe, farbe in stufen:
        z = [d for d in daten if d["stufe"] == stufe and d["ueber_decke_db"] == "12"]
        ax.plot([zahl(d["hz"]) for d in z], [zahl(d["fremd_db_bis_20k"]) for d in z], "o-", color=farbe, markersize=5, markeredgecolor="white", label=stufe)
    z = [d for d in daten if d["stufe"] == "Clip" and d["ueber_decke_db"] == "12"]
    ax.plot([zahl(d["hz"]) for d in z], [zahl(d["fremd_db_naiv"]) for d in z], "s--", color=TINTE2, markersize=5, markeredgecolor="white", label="naives Abschneiden (Vergleich)")
    ax.set_xscale("log")
    ax.set_xticks([1000, 3000, 5000, 10000])
    ax.set_xticklabels(["1 kHz", "3 kHz", "5 kHz", "10 kHz"])
    ax.set_xlabel("Testton, 12 dB über der Decke")
    ax.set_ylabel("Aliasing bis 20 kHz in dB\nunter der Grundwelle")
    ax.set_title("Verzerrung: Aliasing im hörbaren Band")
    ax.legend(loc="center left", bbox_to_anchor=(1.0, 0.5))
    fig.tight_layout()
    sichern(fig, "aliasing_verzerrung.png")


def sweeps():
    for name, titel in [
        ("clip", "Sweep 20 Hz bis 20 kHz durch „Clip“, 9 dB über der Decke"),
        ("digital_a0", "Sweep durch Klar Digital, Attack 0 ms, Release 20 ms, 8:1"),
        ("studio_fet_a0", "Sweep durch FET Studio, Attack 0 ms, Release 20 ms, 8:1"),
    ]:
        with open(ORDNER / f"sweep_{name}.csv", encoding="utf-8") as f:
            zeilen = [z.strip() for z in f if z.strip() and not z.startswith("#")]
        m = np.array([[float(v) for v in z.split(",")] for z in zeilen]).T
        fig, ax = plt.subplots(figsize=(9.0, 4.2))
        bild = ax.imshow(m, origin="lower", aspect="auto", cmap="Blues", vmin=-140, vmax=0, extent=[0, 8.0, 0, 24.0], interpolation="nearest")
        ax.grid(False)
        ax.set_xlabel("Zeit in s (der Ton steigt von 20 Hz auf 20 kHz)")
        ax.set_ylabel("Frequenz in kHz")
        ax.set_title(titel)
        fig.colorbar(bild, ax=ax, label="dBFS")
        fig.tight_layout()
        sichern(fig, f"sweep_{name}.png")


def autorelease():
    daten = lesen("autorelease_verlauf.csv")
    fig, achsen = plt.subplots(1, 2, figsize=(12.0, 4.0), sharey=True)
    dauern = [("0.02", "#84b9f3", "nach 20 ms Kompression"), ("0.2", "#257de0", "nach 200 ms"), ("2", "#0e3d7e", "nach 2 s")]
    for ax, typ in zip(achsen, ["digital", "opto"]):
        for dauer, farbe, text in dauern:
            for auto, stil in [("false", "--"), ("true", "-")]:
                z = [d for d in daten if d["typ"] == typ and d["auto"] == auto and d["dauer_s"] == dauer]
                ax.plot([zahl(d["t_ms"]) for d in z], [zahl(d["gr_db"]) for d in z], stil, color=farbe, label=f"{text}, {'Automatik' if auto == 'true' else 'fest'}")
        ax.set_title(NAMEN[typ])
        ax.set_xlim(-10, 1200)
        ax.set_xlabel("Zeit nach dem Ende des lauten Tons in ms")
    achsen[0].set_ylabel("Pegelminderung in dB")
    achsen[0].invert_yaxis()
    achsen[1].legend(loc="center left", bbox_to_anchor=(1.0, 0.5))
    fig.suptitle("Release automatisch: Regler 100 ms; kurze Spitzen lösen schneller, lange Kompression langsamer", x=0.01, ha="left", fontweight="bold")
    fig.tight_layout()
    sichern(fig, "autorelease.png")


def limiter():
    d = lesen("limiter_verlauf.csv")
    t = np.array([zahl(z["t_ms"]) for z in d])
    fig, ax = plt.subplots(figsize=(10.0, 3.8))
    ax.plot(t, [zahl(z["eingang"]) for z in d], color="#bdbdbd", linewidth=1.0, label="Eingang")
    ax.plot(t, [zahl(z["ausgang"]) for z in d], color="#257de0", linewidth=1.2, label="Ausgang")
    ax.axhline(1.0, color=TINTE2, linewidth=0.8, linestyle="--")
    ax.axhline(-1.0, color=TINTE2, linewidth=0.8, linestyle="--")
    ax.text(t[-1], 1.03, "Schwelle 0 dBFS", ha="right", va="bottom", color=TINTE2, fontsize=8)
    ax.set_xlabel("Zeit in ms")
    ax.set_ylabel("Amplitude")
    ax.set_title("Limiter: 200-Hz-Ton mit einem Ausbruch 9 dB über der Schwelle (100 ms)")
    ax.legend(loc="lower right", ncol=2)
    fig.tight_layout()
    sichern(fig, "limiter.png")


def verzerrung():
    d = lesen("verzerrung_kennlinie.csv")
    fig, ax = plt.subplots(figsize=(6.5, 4.6))
    ax.plot([-30, 18], [-30, 18], color="#bdbdbd", linewidth=0.8)
    for stufe, farbe in [("Weich", "#257de0"), ("Hart", "#f47230"), ("Clip", "#00b894")]:
        z = [r for r in d if r["stufe"] == stufe]
        ax.plot([zahl(r["eingang_spitze_dbfs"]) for r in z], [zahl(r["ausgang_spitze_dbfs"]) for r in z], color=farbe, label=stufe)
    ax.axhline(0.0, color=TINTE2, linewidth=0.8, linestyle="--")
    ax.set_xlim(-20, 18)
    ax.set_ylim(-20, 6)
    ax.set_xlabel("Spitze am Eingang der Stufe in dBFS")
    ax.set_ylabel("Spitze am Ausgang in dBFS")
    ax.set_title("Verzerrung: Kennlinie (100-Hz-Sinus)")
    ax.legend(loc="lower right")
    fig.tight_layout()
    sichern(fig, "verzerrung_kennlinie.png")


def bassgewichtung():
    d = lesen("bassgewichtung.csv")
    fig, ax = plt.subplots(figsize=(8.5, 4.0))
    for typ in TYPEN:
        z = [r for r in d if r["typ"] == typ]
        ax.plot([zahl(r["hz"]) for r in z], [zahl(r["gr_db"]) for r in z], "o-", color=FARBE[typ], markersize=4, markeredgecolor="white", label=NAMEN[typ])
    ax.set_xscale("log")
    ax.set_xlabel("Frequenz des Testtons in Hz (Pegel bei allen gleich)")
    ax.set_ylabel("Pegelminderung in dB")
    ax.set_title("Bassgewichtung der Detektion: tiefe Töne lösen mehr Kompression aus")
    ax.legend(loc="center left", bbox_to_anchor=(1.0, 0.5))
    fig.tight_layout()
    sichern(fig, "bassgewichtung.png")


def fahrten():
    d = lesen("fahrten_verlauf.csv")
    namen = ["Schwelle", "Ratio", "Knie", "Make-up", "Mix", "Eingang", "Ausgang"]
    fig, achsen = plt.subplots(2, 4, figsize=(13.0, 5.4), sharex=True)
    achsen = achsen.ravel()
    achsen[7].axis("off")
    for ax, name in zip(achsen, namen):
        z = [r for r in d if r["parameter"] == name]
        ax.plot([zahl(r["t_ms"]) for r in z], [zahl(r["faktor_db"]) for r in z], color="#257de0")
        ax.set_title(name)
    for ax in achsen[4:7]:
        ax.set_xlabel("Zeit in ms")
    for ax in (achsen[0], achsen[4]):
        ax.set_ylabel("Faktor in dB")
    achsen[7].text(0.0, 0.5, "Jeder Regler fährt in 0,5 s über seinen\nganzen Bereich; ein neuer Wert je Block\nvon 64 Samples. Die Kurven haben keine\nStufen im Blocktakt.", color=TINTE2, va="center")
    fig.suptitle("Parameterfahrten: Verlauf des Faktors (Gleichsignal am Eingang)", x=0.01, ha="left", fontweight="bold")
    fig.tight_layout()
    sichern(fig, "fahrten.png")


def leistung():
    d = lesen("leistung.csv")
    wert = {r["typ"]: zahl(r["ns_je_stereo_sample"]) for r in d if r["fall"] == "nur Kompression"}
    fig, ax = plt.subplots(figsize=(7.5, 3.6))
    x = np.arange(len(TYPEN))
    ax.bar(x, [wert[t] for t in TYPEN], width=0.62, color=[FARBE[t] for t in TYPEN])
    for xi, t in zip(x, TYPEN):
        ax.text(xi, wert[t] + 3, f"{wert[t]:.0f}", ha="center", va="bottom", fontsize=8)
    ax.set_xticks(x)
    ax.set_xticklabels([NAMEN[t].replace(" ", "\n") for t in TYPEN], fontsize=8)
    ax.grid(axis="x", visible=False)
    ax.set_ylabel("ns je Stereo-Sample")
    ax.set_title("Rechenzeit je Schaltungstyp (nur Kompression, 48 kHz)")
    fig.tight_layout()
    sichern(fig, "leistung.png")


if __name__ == "__main__":
    print("Bilder →", ORDNER)
    kennlinie()
    sprung()
    zeiten_digital()
    spektrum()
    klirr()
    aliasing()
    sweeps()
    autorelease()
    limiter()
    verzerrung()
    bassgewichtung()
    fahrten()
    leistung()
