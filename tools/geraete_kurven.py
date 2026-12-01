#!/usr/bin/env python3
"""Zeichnet die Messkurven der eigenen Geräte aus den JSON-Dateien eines Messordners.

    cargo run --release -p osynth-geraete --example messung_eq
    python3 tools/geraete_kurven.py [docs/messungen/geraete/eq]

Schreibt PNGs und `tabellen.md` (alle Tabellen des Messberichts) in denselben Ordner.
Braucht nur numpy und matplotlib.
"""
import json
import textwrap
import sys
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
from matplotlib.ticker import FixedLocator, FuncFormatter, NullLocator

# Farben: feste Reihenfolge je Reihe (nie nach Rang), eine Farbe = eine Größe.
REIHE = ["#257de0", "#f47230", "#00b894", "#f2a600", "#ee7fac", "#008a17", "#6a4ce2", "#ec4647"]
# ein Farbton von hell nach dunkel für eine geordnete Größe (Flankensteilheit)
STUFEN = ["#84b9f3", "#6aabf1", "#519ced", "#338ced", "#257de0", "#2370cd", "#1757ac", "#0e3d7e"]
TINTE = "#191919"
TINTE2 = "#666666"
RASTER = "#e6e6e6"
SOLL = "#191919"

plt.rcParams.update(
    {
        "font.family": "DejaVu Sans",
        "font.size": 9,
        "axes.edgecolor": "#bdbdbd",
        "axes.linewidth": 0.8,
        "axes.labelcolor": TINTE2,
        "axes.titlesize": 10,
        "axes.titleweight": "bold",
        "axes.titlecolor": TINTE,
        "axes.spines.top": False,
        "axes.spines.right": False,
        "xtick.color": TINTE2,
        "ytick.color": TINTE2,
        "xtick.labelsize": 8,
        "ytick.labelsize": 8,
        "grid.color": RASTER,
        "grid.linewidth": 0.8,
        "legend.frameon": False,
        "legend.fontsize": 8.5,
        "figure.facecolor": "white",
        "savefig.facecolor": "white",
        "savefig.dpi": 150,
        "lines.linewidth": 1.6,
    }
)


def zahl(x, stellen=1):
    """Zahl mit deutschem Komma und echtem Minuszeichen."""
    if x is None:
        return "–"
    return f"{x:.{stellen}f}".replace(".", ",").replace("-", "−")


def hz(f):
    if f >= 1000:
        t = f"{f / 1000:g}".replace(".", ",")
        return f"{t} kHz"
    return f"{f:g} Hz".replace(".", ",")


def g_zahl(x):
    return f"{x:g}".replace(".", ",").replace("-", "−")


def bandname(x, kurz=False):
    """Name eines Bands aus seinen Feldern: „Glocke 1 kHz, +6 dB, Q 1“."""
    art = x["art"]
    teile = [] if kurz else [f"{art} {hz(x['frequenz'])}"]
    if art in ("Glocke", "Tiefen-Shelf", "Höhen-Shelf", "Kippe"):
        teile.append(("+" if x["gain_db"] > 0 else "") + g_zahl(x["gain_db"]) + " dB")
    if art != "Kippe":
        teile.append(f"Q {g_zahl(x['q'])}")
    if art in ("Tiefen-Shelf", "Höhen-Shelf", "Hochpass", "Tiefpass"):
        teile.append(f"{x['flanke']} dB/Okt")
    return ", ".join(teile)


def frequenzachse(ax, von=20, bis=20000):
    ax.set_xscale("log")
    ax.set_xlim(von, bis)
    marken = [m for m in [20, 50, 100, 200, 500, 1000, 2000, 5000, 10000, 20000, 40000] if von <= m <= bis]
    ax.xaxis.set_major_locator(FixedLocator(marken))
    ax.xaxis.set_minor_locator(NullLocator())
    ax.xaxis.set_major_formatter(FuncFormatter(lambda v, _: f"{v / 1000:g}k".replace(".", ",") if v >= 1000 else f"{v:g}"))
    ax.grid(True, which="major")
    ax.set_axisbelow(True)


def db_achse(ax):
    ax.yaxis.set_major_formatter(FuncFormatter(lambda v, _: f"{v:g}".replace(".", ",").replace("-", "−")))


def lade(ordner, name):
    p = ordner / f"{name}.json"
    return json.loads(p.read_text()) if p.exists() else None


ARTEN = ["Glocke", "Tiefen-Shelf", "Höhen-Shelf", "Hochpass", "Tiefpass", "Kerbe", "Bandpass", "Kippe"]
FREQUENZEN = [30, 1000, 10000, 16000, 20000]


def bild_frequenzgang(ordner, fg, fs):
    kurven = [k for k in fg["kurven"] if k["abtastrate"] == fs]
    fig, achsen = plt.subplots(2, 4, figsize=(15, 6.6), sharex=True)
    for ax, art in zip(achsen.flat, ARTEN):
        k_art = [k for k in kurven if k["art"] == art]
        for k in k_art:
            i = FREQUENZEN.index(int(k["frequenz"]))
            ax.plot(k["f"], k["ist_db"], color=REIHE[i], zorder=3)
            ax.plot(k["f"], k["soll_db"], color=SOLL, linewidth=0.8, linestyle=(0, (4, 3)), zorder=4)
        frequenzachse(ax, 20, fs / 2)
        db_achse(ax)
        titel = bandname(k_art[0], kurz=True) if k_art else ""
        ax.set_title(f"{art}  ({titel})" if titel else art, loc="left")
        if art in ("Hochpass", "Tiefpass", "Bandpass", "Kerbe"):
            ax.set_ylim(-60, 6)
        else:
            ax.set_ylim(-8, 8)
    for ax in achsen[1]:
        ax.set_xlabel("Frequenz in Hz")
    for ax in achsen[:, 0]:
        ax.set_ylabel("Betrag in dB")
    griffe = [plt.Line2D([], [], color=REIHE[i], label=f"gemessen, Band bei {hz(f)}") for i, f in enumerate(FREQUENZEN)]
    griffe.append(plt.Line2D([], [], color=SOLL, linewidth=0.8, linestyle=(0, (4, 3)), label="Soll (analoges Vorbild)"))
    fig.legend(handles=griffe, loc="lower center", ncol=6, bbox_to_anchor=(0.5, 0.0))
    fig.suptitle(f"Frequenzgang je Filterart bei {zahl(fs / 1000, 1)} kHz, gemessen am Gerät, gegen das Soll", x=0.01, ha="left", fontsize=12, fontweight="bold", color=TINTE)
    fig.tight_layout(rect=(0, 0.05, 1, 0.96))
    fig.savefig(ordner / f"frequenzgang_{int(fs)}.png")
    plt.close(fig)


def bild_abweichung(ordner, fg, fs):
    kurven = [k for k in fg["kurven"] if k["abtastrate"] == fs]
    fig, achsen = plt.subplots(2, 4, figsize=(15, 6.6), sharex=True, sharey=True)
    for ax, art in zip(achsen.flat, ARTEN):
        boden = -30 if art == "Kerbe" else -80
        for k in [k for k in kurven if k["art"] == art]:
            i = FREQUENZEN.index(int(k["frequenz"]))
            f, ist, soll = np.array(k["f"]), np.array(k["ist_db"]), np.array(k["soll_db"])
            d = np.where(soll > boden, ist - soll, np.nan)
            ax.plot(f, d, color=REIHE[i], zorder=3)
        ax.axhline(0.1, color=TINTE2, linewidth=0.8, linestyle=(0, (2, 3)))
        ax.axhline(-0.1, color=TINTE2, linewidth=0.8, linestyle=(0, (2, 3)))
        ax.axvline(20000, color=TINTE2, linewidth=0.8)
        frequenzachse(ax, 20, fs / 2)
        db_achse(ax)
        ax.set_ylim(-0.25, 0.25)
        ax.set_title(art, loc="left")
    for ax in achsen[1]:
        ax.set_xlabel("Frequenz in Hz")
    for ax in achsen[:, 0]:
        ax.set_ylabel("gemessen − Soll in dB")
    griffe = [plt.Line2D([], [], color=REIHE[i], label=f"Band bei {hz(f)}") for i, f in enumerate(FREQUENZEN)]
    griffe.append(plt.Line2D([], [], color=TINTE2, linewidth=0.8, linestyle=(0, (2, 3)), label="Ziel ±0,1 dB"))
    griffe.append(plt.Line2D([], [], color=TINTE2, linewidth=0.8, label="20 kHz"))
    fig.legend(handles=griffe, loc="lower center", ncol=7, bbox_to_anchor=(0.5, 0.0))
    fig.suptitle(f"Abweichung vom Soll bei {zahl(fs / 1000, 1)} kHz (dieselben Bänder wie im Frequenzgang)", x=0.01, ha="left", fontsize=12, fontweight="bold", color=TINTE)
    fig.tight_layout(rect=(0, 0.05, 1, 0.96))
    fig.savefig(ordner / f"abweichung_{int(fs)}.png")
    plt.close(fig)


def bild_korrektur(ordner, fg, fs=44100.0):
    kurven = [k for k in fg["kurven"] if k["abtastrate"] == fs and k["art"] in ("Glocke", "Höhen-Shelf")]
    fig, achsen = plt.subplots(2, 3, figsize=(12, 6.2), sharex=True, sharey=True)
    for zeile, art in zip(achsen, ["Glocke", "Höhen-Shelf"]):
        for ax, f0 in zip(zeile, [10000, 16000, 20000]):
            k = next(k for k in kurven if k["art"] == art and int(k["frequenz"]) == f0)
            f, soll = np.array(k["f"]), np.array(k["soll_db"])
            ax.plot(f, np.array(k["ohne_korrektur_db"]) - soll, color=REIHE[1], zorder=3)
            ax.plot(f, np.array(k["ist_db"]) - soll, color=REIHE[0], zorder=4)
            ax.axhline(0.1, color=TINTE2, linewidth=0.8, linestyle=(0, (2, 3)))
            ax.axhline(-0.1, color=TINTE2, linewidth=0.8, linestyle=(0, (2, 3)))
            ax.axvline(20000, color=TINTE2, linewidth=0.8)
            frequenzachse(ax, 1000, fs / 2)
            db_achse(ax)
            ax.set_ylim(-0.6, 0.6)
            ax.set_title(f"{art} {hz(f0)}, " + bandname(k, kurz=True).rsplit(", 12 dB/Okt", 1)[0], loc="left")
    for ax in achsen[1]:
        ax.set_xlabel("Frequenz in Hz")
    for ax in achsen[:, 0]:
        ax.set_ylabel("Abweichung vom Soll in dB")
    griffe = [
        plt.Line2D([], [], color=REIHE[0], label="mit Korrekturabschnitt (gemessen am Gerät)"),
        plt.Line2D([], [], color=REIHE[1], label="nur ein Biquad je Teilfilter (gerechnet)"),
        plt.Line2D([], [], color=TINTE2, linewidth=0.8, linestyle=(0, (2, 3)), label="Ziel ±0,1 dB"),
        plt.Line2D([], [], color=TINTE2, linewidth=0.8, label="20 kHz"),
    ]
    fig.legend(handles=griffe, loc="lower center", ncol=4, bbox_to_anchor=(0.5, 0.0))
    fig.suptitle(f"Was der Korrekturabschnitt nahe Nyquist bringt ({zahl(fs / 1000, 1)} kHz)", x=0.01, ha="left", fontsize=12, fontweight="bold", color=TINTE)
    fig.tight_layout(rect=(0, 0.06, 1, 0.95))
    fig.savefig(ordner / "korrektur_44100.png")
    plt.close(fig)


def bild_flanken(ordner, fg):
    fig, achsen = plt.subplots(1, 2, figsize=(12, 4.6), sharey=True)
    for ax, art in zip(achsen, ["Hochpass", "Tiefpass"]):
        reihen = sorted([k for k in fg["flanken"] if k["art"] == art], key=lambda k: k["flanke"])
        for i, k in enumerate(reihen):
            ax.plot(k["f"], k["ist_db"], color=STUFEN[i], zorder=3)
            ax.plot(k["f"], k["soll_db"], color=SOLL, linewidth=0.7, linestyle=(0, (4, 3)), zorder=4)
        frequenzachse(ax, 20, 24000)
        db_achse(ax)
        ax.set_ylim(-120, 6)
        ax.set_title(f"{art} bei 1 kHz, Q 0,71", loc="left")
        ax.set_xlabel("Frequenz in Hz")
    achsen[0].set_ylabel("Betrag in dB")
    flanken = sorted({k["flanke"] for k in fg["flanken"]})
    griffe = [plt.Line2D([], [], color=STUFEN[i], label=f"{fl} dB/Okt") for i, fl in enumerate(flanken)]
    griffe.append(plt.Line2D([], [], color=SOLL, linewidth=0.7, linestyle=(0, (4, 3)), label="Soll"))
    fig.legend(handles=griffe, loc="lower center", ncol=9, bbox_to_anchor=(0.5, 0.0))
    fig.suptitle("Alle Flanken bei 48 kHz, gemessen am Gerät", x=0.01, ha="left", fontsize=12, fontweight="bold", color=TINTE)
    fig.tight_layout(rect=(0, 0.07, 1, 0.94))
    fig.savefig(ordner / "flanken.png")
    plt.close(fig)


def bild_fahrten(ordner, fahrten):
    fig, ax = plt.subplots(figsize=(10, 4.6))
    namen = {"ohne Fahrt (Messgrenze)": "ohne Fahrt (Messgrenze)"}
    for i, s in enumerate(fahrten["spektren"]):
        kurz = s["fahrt"].split(" von ")[0] if " von " in s["fahrt"] else namen.get(s["fahrt"], s["fahrt"])
        ax.plot(s["f"], s["db"], color=REIHE[i], label=kurz, linewidth=1.3)
    frequenzachse(ax, 20, 24000)
    db_achse(ax)
    ax.set_ylim(-200, 0)
    ax.set_xlabel("Frequenz in Hz")
    ax.set_ylabel("Pegel in dBFS (Höchstwert je Frequenzschritt)")
    ax.set_title("Spektrum des Ausgangs während einer Parameterfahrt (Ton 1 kHz, −20 dBFS, Parameter neu alle 64 Samples)", loc="left")
    ax.legend(loc="upper right")
    fig.tight_layout()
    fig.savefig(ordner / "fahrten_spektrum.png")
    plt.close(fig)


def bild_dynamik(ordner, dyn):
    fig, ax = plt.subplots(figsize=(7.5, 4.8))
    for i, k in enumerate(dyn["kennlinien"]):
        p = np.array(k["pegel_dbfs"])
        ax.plot(p, k["versatz_kennlinie_db"], color=REIHE[i], label=f"Dynamik {zahl(k['dynamik_db'], 0)} dB" + (f", Gain {zahl(k['gain_db'], 0)} dB" if k["gain_db"] else ""))
        ax.plot(p, k["versatz_gemessen_db"], linestyle="none", marker="o", markersize=4.5, markerfacecolor=REIHE[i], markeredgecolor="white", markeredgewidth=0.8)
    ax.axvline(-30, color=TINTE2, linewidth=0.8)
    ax.text(-29.4, ax.get_ylim()[0] + 0.5, "Schwelle −30 dBFS", color=TINTE2, fontsize=8)
    ax.grid(True)
    ax.set_axisbelow(True)
    db_achse(ax)
    ax.xaxis.set_major_formatter(FuncFormatter(lambda v, _: f"{v:g}".replace("-", "−")))
    ax.set_xlabel("Pegel des Tons im Band in dBFS")
    ax.set_ylabel("Versatz des Band-Gains in dB")
    ax.set_title("Statische Kennlinie: Linie = Formel, Punkte = am Gerät gemessen", loc="left")
    ax.legend(loc="center left")
    fig.tight_layout()
    fig.savefig(ordner / "dynamik_kennlinie.png")
    plt.close(fig)

    fig, ax = plt.subplots(figsize=(10, 4.4))
    for i, z in enumerate(dyn["zeiten"]):
        ax.plot(np.array(z["t_ms"]) / 1000, z["versatz_db"], color=REIHE[i], label=f"Attack {zahl(z['attack_ms'], 0)} ms, Release {zahl(z['release_ms'], 0)} ms")
    ax.axvline(1.2, color=TINTE2, linewidth=0.8)
    ax.text(0.02, -12.9, "Ton 0 dBFS an", color=TINTE2, fontsize=8)
    ax.text(1.22, -12.9, "Ton aus", color=TINTE2, fontsize=8)
    ax.grid(True)
    ax.set_axisbelow(True)
    db_achse(ax)
    ax.set_ylim(-13.5, 0.5)
    ax.set_xlim(0, 3.0)
    ax.xaxis.set_major_formatter(FuncFormatter(lambda v, _: f"{v:g}".replace(".", ",")))
    ax.set_xlabel("Zeit in s")
    ax.set_ylabel("Versatz des Band-Gains in dB")
    ax.set_title("Ansprechen und Rücklauf (Dynamik −12 dB, Schwelle −40 dBFS)", loc="left")
    ax.legend(loc="lower right")
    fig.tight_layout()
    fig.savefig(ordner / "dynamik_zeiten.png")
    plt.close(fig)


UMBAU_TITEL = {
    "art_ton": "Art wechseln, Ton im Band",
    "flanke_rauschen": "Flanke wechseln, Rauschen hinter einem Tiefpass",
    "art_rauschen": "Art wechseln, rosa Rauschen",
    "dynamik_kanal": "Dynamisches Band, Kanal wechseln",
    "flanke_gegenphase": "Ungünstigster Fall: Ton auf der Eckfrequenz",
    "flanke_tiefton": "Tiefer Ton unter einem Hochpass (Wellenform)",
}
ALT = "#9a9a9a"
NEU = REIHE[0]


def bild_umbau(ordner, vorher, nachher):
    """Umbau eines Bands (ge-17): Hüllkurve des Ausgangs vorher (aus- und einblenden) gegen
    nachher (altes und neues Filter überblenden)."""
    alt = {f["kurz"]: f for f in vorher["faelle"]}
    faelle = nachher["faelle"]
    fig, achsen = plt.subplots(3, 2, figsize=(10, 10.4))
    for ax, f in zip(achsen.flat, faelle):
        a = alt.get(f["kurz"])
        welle = "welle" in f
        schl = "welle" if welle else "huelle_db"
        if a:
            ax.plot(a["t_ms"], a[schl], color=ALT, linewidth=1.3, label="vorher: 5 ms aus-, 5 ms einblenden")
        ax.plot(f["t_ms"], f[schl], color=NEU, linewidth=1.7, label="nachher: 10 ms überblenden")
        ax.axvspan(0, 10, color="#f1f1f1", zorder=0)
        ax.axvline(0, color=TINTE2, linewidth=0.8)
        ax.grid(True)
        ax.set_axisbelow(True)
        ax.set_xlim(-10, 40)
        db_achse(ax)
        ax.xaxis.set_major_formatter(FuncFormatter(lambda v, _: f"{v:g}".replace("-", "−")))
        ax.set_title(UMBAU_TITEL.get(f["kurz"], f["kurz"]), loc="left")
        teile = [z for teil in f["fall"].split("; ") for z in textwrap.wrap(teil, 78)]
        ax.set_xlabel("Zeit nach dem Umbau in ms")
        ax.text(0.0, -0.27, "\n".join(teile), transform=ax.transAxes, fontsize=7.5, color=TINTE2, va="top")
        if welle:
            ax.set_ylabel("Ausgang, Spitze des Eingangs = 1")
            ax.set_ylim(-1.05, 1.05)
        else:
            ax.set_ylabel("Pegel gegen den Eingang in dB")
            werte = list(f[schl]) + (list(a[schl]) if a else [])
            tief, hoch = min(werte), max(werte)
            rand = max(1.0, 0.08 * (hoch - tief))
            ax.set_ylim(max(tief - rand, hoch - 30), hoch + rand)
    achsen.flat[0].legend(loc="upper right")
    fig.suptitle("Umbau eines Bands bei 0 ms; grau hinterlegt: die 10 ms der Überblendung", x=0.01, ha="left", fontsize=9, color=TINTE2)
    fig.tight_layout(h_pad=4.6, rect=(0, 0.02, 1, 0.975))
    fig.savefig(ordner / "umbau.png")
    plt.close(fig)


def bild_auto_schwelle(ordner, d):
    """Automatische Schwelle (ge-16): Anteil der Dynamik je Abstand der Schwelle unter dem
    Durchschnittspegel, für gleichmäßiges und bewegtes Material."""
    x = np.array(d["abstaende_db"])
    gewaehlt = d["abstand_im_geraet_db"]
    fig, achsen = plt.subplots(1, 2, figsize=(10, 4.9), sharey=True)
    namen = {"ton": "ausgehaltener Ton", "rosa": "rosa Rauschen", "bewegt": "rosa Rauschen, schwillt um ±6 dB"}
    farbe = {"ton": REIHE[0], "rosa": REIHE[1], "bewegt": REIHE[2]}
    for ax, band in zip(achsen, ("Glocke 1 kHz, Q 1", "Tiefen-Shelf 150 Hz")):
        for kurz in ("bewegt", "rosa", "ton"):
            r = next(r for r in d["reihen"] if r["band"] == band and r["material_kurz"] == kurz and r["dynamik_db"] == -6)
            if kurz != "ton":
                ax.fill_between(x, r["anteil_p10_prozent"], r["anteil_p90_prozent"], color=farbe[kurz], alpha=0.16, linewidth=0)
            ax.plot(x, r["anteil_mittel_prozent"], color=farbe[kurz], marker="o", markersize=4, markeredgecolor="white", markeredgewidth=0.7, label=namen[kurz])
        ax.axvline(gewaehlt, color=TINTE, linewidth=1.0, linestyle=(0, (4, 3)))
        ax.text(gewaehlt + 0.2, 4, f"gewählt: {zahl(gewaehlt, 0)} dB", color=TINTE, fontsize=8.5)
        ax.axvline(0, color=TINTE2, linewidth=0.8)
        ax.text(0.2, 96, "bisher: 0 dB", color=TINTE2, fontsize=8, va="top")
        ax.set_xlim(-0.4, 12.4)
        ax.set_ylim(0, 100)
        ax.set_xticks(x[::2])
        ax.xaxis.set_major_formatter(FuncFormatter(lambda v, _: f"{v:g}".replace(".", ",")))
        ax.yaxis.set_major_formatter(FuncFormatter(lambda v, _: f"{v:g} %"))
        ax.grid(True)
        ax.set_axisbelow(True)
        ax.set_title(band, loc="left")
        ax.set_xlabel("Abstand der Schwelle unter dem Durchschnittspegel in dB")
    achsen[0].set_ylabel("wirkender Anteil der Dynamik")
    griffe, namen_l = achsen[0].get_legend_handles_labels()
    fig.legend(griffe[::-1], namen_l[::-1], loc="lower center", ncol=3)
    fig.suptitle("Automatische Schwelle: Linie = Mittel über die Zeit, Fläche = 10 bis 90 % der Zeit (Dynamik −6 dB, Attack 20 ms, Release 150 ms)", x=0.01, ha="left", fontsize=9, color=TINTE2)
    fig.tight_layout(rect=(0, 0.06, 1, 0.95))
    fig.savefig(ordner / "auto_schwelle.png")
    plt.close(fig)


def tabellen_antworten(t, umbau, umbau_vorher, start, auto):
    """Tabellen zu Stevens Antworten vom 1.12.2026 (ge-16, ge-17)."""
    if umbau and umbau_vorher:
        alt = {f["kurz"]: f for f in umbau_vorher["faelle"]}
        t.append("## Umbau eines Bands: vorher (aus- und einblenden) gegen nachher (überblenden)\n")
        t.append("Einbruch: tiefster Pegel in den 30 ms nach dem Umbau unter dem kleineren der beiden eingeschwungenen Pegel. Überhöhung: höchster Pegel über dem größeren. Sprung: größter Schritt von Sample zu Sample gegen den größten im eingeschwungenen Signal.\n")
        zeilen = []
        for f in umbau["faelle"]:
            a = alt.get(f["kurz"])
            def paar(schl, stellen=2, einheit=" dB"):
                return [f"{zahl(a[schl], stellen)}{einheit}" if a else "–", f"{zahl(f[schl], stellen)}{einheit}"]
            zeilen.append([f["fall"], f"{zahl(f['pegel_vorher_db'], 1)} → {zahl(f['pegel_nachher_db'], 1)} dB"] + paar("einbruch_db") + paar("ueberhoehung_db") + paar("sprung_gegen_ruhe", 2, ""))
        t.append(tabelle(["Fall", "Pegel alt → neu", "Einbruch vorher", "nachher", "Überhöhung vorher", "nachher", "Sprung vorher", "nachher"], zeilen, rechts=(1, 2, 3, 4, 5, 6, 7)))
    if start:
        t.append("## Umbau: Start des neuen Filters\n")
        t.append("Größter Fehler gegen ein neues Filter, das schon immer mitgelaufen wäre, in dB bezogen auf die Spitze des Eingangs (kleiner ist besser). Gebaut ist die erste Spalte.\n")
        t.append(tabelle(["Neues Filter", "Signal", "von null, weiche Blende (gebaut)", "auf den Augenblickswert vorgewärmt", "von null, gerade Blende"], [[x["filter"], x["signal"], f"{zahl(x['von_null_db'], 1)} dB", f"{zahl(x['vorgewaermt_db'], 1)} dB", f"{zahl(x['von_null_gerade_blende_db'], 1)} dB"] for x in start], rechts=(2, 3, 4)))
    if auto:
        t.append("## Automatische Schwelle: wirkender Anteil der Dynamik je Abstand\n")
        t.append(f"Mittel über die Zeit in Prozent der eingestellten Dynamik (−6 dB, Attack 20 ms, Release 150 ms). Abstand = so viele dB liegt die Schwelle unter dem Durchschnittspegel im Band. Im Gerät: {zahl(auto['abstand_im_geraet_db'], 1)} dB.\n")
        kopf = ["Band", "Material"] + [f"{g_zahl(a)} dB" for a in auto["abstaende_db"]]
        zeilen = [[r["band"], r["material"]] + [zahl(v, 0) for v in r["anteil_mittel_prozent"]] for r in auto["reihen"] if r["dynamik_db"] == -6]
        t.append(tabelle(kopf, zeilen, rechts=tuple(range(2, len(kopf)))))
        t.append("Dasselbe mit −18 dB Dynamik (die Spanne bis zur vollen Dynamik ist dann 18 dB):\n")
        zeilen = [[r["band"], r["material"]] + [zahl(v, 0) for v in r["anteil_mittel_prozent"]] for r in auto["reihen"] if r["dynamik_db"] == -18 and r["band"] == "Glocke 1 kHz, Q 1"]
        t.append(tabelle(kopf, zeilen, rechts=tuple(range(2, len(kopf)))))
        t.append("Wie weit das Band pendelt (Glocke 1 kHz, Dynamik −6 dB): Anteil, der 10 % bzw. 90 % der Zeit unterschritten wird, und Zeit am Anschlag.\n")
        zeilen = []
        for r in auto["reihen"]:
            if r["dynamik_db"] != -6 or r["band"] != "Glocke 1 kHz, Q 1" or r["material_kurz"] == "ton":
                continue
            for name, schl in (("10 % der Zeit darunter", "anteil_p10_prozent"), ("90 % der Zeit darunter", "anteil_p90_prozent"), ("Zeit über 90 % (fast voll)", "zeit_voll_prozent"), ("Zeit unter 10 % (fast nichts)", "zeit_fast_nichts_prozent")):
                zeilen.append([r["material"], name] + [zahl(v, 0) for v in r[schl]])
        t.append(tabelle(["Material", "Größe"] + kopf[2:], zeilen, rechts=tuple(range(2, len(kopf)))))
        t.append(tabelle(["Gegenprobe am Gerät (Glocke 1 kHz, Dynamik −6 dB, Schwelle automatisch)", "Anteil im Mittel", "Pegel am Ausgang"], [[x["material"], f"{zahl(x['anteil_mittel_prozent'], 1)} %", f"{zahl(x['pegel_am_ausgang_db'], 2)} dB"] for x in auto["am_geraet"]], rechts=(1, 2)))


def tabelle(kopf, zeilen, rechts=()):
    aus = ["| " + " | ".join(kopf) + " |", "|" + "|".join("---:" if i in rechts else "---" for i in range(len(kopf))) + "|"]
    for z in zeilen:
        aus.append("| " + " | ".join(str(v) for v in z) + " |")
    return "\n".join(aus) + "\n"


def tabellen(ordner, fg, durchlass, thd, fahrten, stille, dyn, leistung, umbau=None, umbau_vorher=None, start=None, auto=None):
    t = ["# Kanal-EQ: Tabellen des Messberichts\n", "Erzeugt von `tools/geraete_kurven.py` aus den JSON-Dateien in diesem Ordner. Nicht von Hand ändern.\n"]
    if fg:
        f = fg["faelle"]
        t.append("## Größte Abweichung vom Soll bis 20 kHz je Filterart und Abtastrate\n")
        t.append("Über alle gemessenen Bänder der Art (Bandfrequenzen 30 Hz, 1, 10, 16, 20 kHz; Gains, Güten und Flanken laut `abweichungen.csv`), wo das Soll über −80 dB liegt (Kerbe: über −30 dB).\n")
        zeilen = []
        for art in ARTEN:
            z = [art]
            for fs in (44100.0, 48000.0, 96000.0):
                faelle = [x for x in f if x["art"] == art and x["abtastrate"] == fs]
                g = max(faelle, key=lambda x: x["abweichung_bis_20k_db"])
                z.append(f"{zahl(g['abweichung_bis_20k_db'], 3)} dB")
            zeilen.append(z)
        t.append(tabelle(["Art", "44,1 kHz", "48 kHz", "96 kHz"], zeilen, rechts=(1, 2, 3)))
        t.append("## Die 20 größten Abweichungen bis 20 kHz\n")
        oben = sorted(f, key=lambda x: -x["abweichung_bis_20k_db"])[:20]
        t.append(
            tabelle(
                ["Band", "Abtastrate", "Abweichung", "bei", "nur ein Biquad (gerechnet)", "Abschnitte"],
                [[bandname(x), f"{zahl(x['abtastrate'] / 1000, 1)} kHz", f"{zahl(x['abweichung_bis_20k_db'], 3)} dB", hz(x["bei_hz"]), f"{zahl(x['ohne_korrektur_bis_20k_db'], 3)} dB", x["abschnitte"]] for x in oben],
                rechts=(1, 2, 3, 4, 5),
            )
        )
        t.append("## Glocke und Shelf: größte Abweichung bis 20 kHz je Bandfrequenz\n")
        zeilen = []
        for fs in (44100.0, 48000.0, 96000.0):
            for art in ("Glocke", "Tiefen-Shelf", "Höhen-Shelf"):
                z = [f"{zahl(fs / 1000, 1)} kHz", art]
                for f0 in FREQUENZEN:
                    faelle = [x for x in f if x["art"] == art and x["abtastrate"] == fs and x["frequenz"] == f0]
                    z.append(zahl(max(x["abweichung_bis_20k_db"] for x in faelle), 4))
                faelle = [x for x in f if x["art"] == art and x["abtastrate"] == fs]
                z.append(zahl(max(x["ohne_korrektur_bis_20k_db"] for x in faelle), 3))
                zeilen.append(z)
        t.append(tabelle(["Abtastrate", "Art", "30 Hz", "1 kHz", "10 kHz", "16 kHz", "20 kHz", "nur ein Biquad, größter Wert"], zeilen, rechts=range(2, 8)))
        t.append("Alle Werte in dB.\n")
        t.append("## Abweichung bis kurz vor Nyquist (0,499 · Abtastrate)\n")
        zeilen = []
        for art in ARTEN:
            z = [art]
            for fs in (44100.0, 48000.0, 96000.0):
                faelle = [x for x in f if x["art"] == art and x["abtastrate"] == fs]
                z.append(f"{zahl(max(x['abweichung_bis_nyquist_db'] for x in faelle), 2)} dB")
            zeilen.append(z)
        t.append(tabelle(["Art", "44,1 kHz", "48 kHz", "96 kHz"], zeilen, rechts=(1, 2, 3)))
        t.append("## Phase: größte Abweichung vom analogen Vorbild\n")
        t.append(
            tabelle(
                ["Band", "Abtastrate", "bis 5 kHz", "bis 10 kHz", "bis 20 kHz"],
                [[bandname(x), f"{zahl(x['abtastrate'] / 1000, 1)} kHz", f"{zahl(x['bis_5k_grad'], 2)}°", f"{zahl(x['bis_10k_grad'], 2)}°", f"{zahl(x['bis_20k_grad'], 2)}°"] for x in fg["phase"]],
                rechts=(1, 2, 3, 4),
            )
        )
    if durchlass:
        t.append("## Durchlass\n")
        t.append(tabelle(["Fall", "bitgleich", "größte Abweichung"], [[x["fall"], "ja" if x["bitgleich"] else "nein", "keine" if x["groesste_abweichung_db"] is None else f"{zahl(x['groesste_abweichung_db'], 1)} dBFS"] for x in durchlass["faelle"]]))
        t.append(f"Gemeldete Latenz: {durchlass['latenz_samples']} Samples (laut Modell {durchlass['latenz_laut_modell']}).\n")
    if thd:
        t.append("## THD+N\n")
        t.append(
            tabelle(
                ["Einstellung", "Abtastrate", "Ton", "Pegel", "THD+N", "THD+N des Eingangs (Messgrenze)"],
                [[x["einstellung"], f"{zahl(x['abtastrate'] / 1000, 1)} kHz", hz(x["ton_hz"]), f"{zahl(x['pegel_dbfs'], 0)} dBFS", f"{zahl(x['thd_n_db'], 1)} dB", f"{zahl(x['eingang_thd_n_db'], 1)} dB"] for x in thd["messungen"]],
                rechts=(1, 2, 3, 4, 5),
            )
        )
        t.append(f"Stille am Eingang: größter Ausgangswert {thd['rauschen_bei_stille_spitze']:g} (genau 0 = kein Eigenrauschen).\n")
    if fahrten:
        t.append("## Parameterfahrten\n")
        t.append(
            tabelle(
                ["Fahrt", "Block", "Energie außerhalb Ton ± 300 Hz", "größter Sprung von Sample zu Sample"],
                [[x["fahrt"], x["block"], f"{zahl(x['zipper_db'], 1)} dB", zahl(x["groesster_sprung"], 4)] for x in fahrten["fahrten"]],
                rechts=(1, 2, 3),
            )
        )
        u = fahrten["umbau"]
        t.append(f"Messgrenze (derselbe Ton ohne Fahrt): {zahl(fahrten['ohne_fahrt_zipper_db'], 1)} dB.\n")
        t.append(f"Umbau ({u['beschreibung']}): größter Sprung {zahl(u['groesster_sprung'], 4)} (steilste Stelle des Tons selbst: {zahl(u['steilste_stelle_des_tons'], 4)}), Energie über 1,5 kHz {zahl(u['energie_ueber_1500_hz_db'], 1)} dB.\n")
    if stille:
        t.append("## Stille und Denormale\n")
        t.append(f"{stille['einstellung']}.\n")
        m, o = stille["mit_schutz_ns_je_sample_stille_je_sekunde"], stille["ohne_schutz_ns_je_sample_stille_je_sekunde"]
        t.append(
            tabelle(
                ["", "mit Schutz (FTZ/DAZ)", "ohne Schutz"],
                [
                    ["Ausgang genau 0 nach", f"{zahl(stille['mit_schutz_ausgang_genau_null_nach_s'], 2)} s", f"{zahl(stille['ohne_schutz_ausgang_genau_null_nach_s'], 2)} s" if stille["ohne_schutz_ausgang_genau_null_nach_s"] is not None else "nicht in 40 s"],
                    ["Rechenzeit mit Signal", f"{zahl(stille['mit_schutz_ns_je_sample_signal'], 1)} ns je Sample", f"{zahl(stille['ohne_schutz_ns_je_sample_signal'], 1)} ns je Sample"],
                    ["Rechenzeit in der Stille, höchster Sekundenwert", f"{zahl(max(m), 1)} ns je Sample", f"{zahl(max(o), 1)} ns je Sample"],
                    ["Rechenzeit in der Stille, letzte Sekunde", f"{zahl(m[-1], 1)} ns je Sample", f"{zahl(o[-1], 1)} ns je Sample"],
                ],
                rechts=(1, 2),
            )
        )
    if dyn:
        t.append("## Dynamische Bänder\n")
        t.append(tabelle(["Dynamik", "Gain", "größte Abweichung der gemessenen Kennlinie von der Formel"], [[f"{zahl(k['dynamik_db'], 0)} dB", f"{zahl(k['gain_db'], 0)} dB", f"{zahl(k['groesste_abweichung_db'], 3)} dB"] for k in dyn["kennlinien"]], rechts=(0, 1, 2)))
        t.append(
            tabelle(
                ["Attack eingestellt", "gemessen (63 %)", "Release eingestellt", "gemessen (63 %)"],
                [[f"{zahl(z['attack_ms'], 0)} ms", f"{zahl(z['gemessen_attack_63_ms'], 1)} ms", f"{zahl(z['release_ms'], 0)} ms", f"{zahl(z['gemessen_release_63_ms'], 1)} ms"] for z in dyn["zeiten"]],
                rechts=(0, 1, 2, 3),
            )
        )
        t.append(tabelle(["Fall (Glocke 1 kHz, Dynamik −9 dB, Schwelle −30 dBFS)", "Gain bei 1 kHz", "Anzeige"], [[x["fall"], f"{zahl(x['gain_bei_1k_db'], 2)} dB", f"{zahl(x['versatz_anzeige_db'], 2)} dB"] for x in dyn["sidechain"]], rechts=(1, 2)))
        t.append(tabelle(["Fall", "THD+N bzw. Seitenband"], [[x["fall"], f"{zahl(x['thd_n_db'], 1)} dB"] for x in dyn["sauberkeit"]], rechts=(1,)))
    if leistung:
        t.append("## Rechenzeit\n")
        t.append(
            tabelle(
                ["Fall", "Abtastrate", "Abschnitte 2. Ordnung", "ns je Sample (Stereo)", "Anteil eines Kerns"],
                [[x["fall"], f"{zahl(x['abtastrate'] / 1000, 0)} kHz", x["abschnitte_zweiter_ordnung"], zahl(x["ns_je_sample"], 1), f"{zahl(x['anteil_eines_kerns_prozent'], 2)} %"] for x in leistung["lauf"]],
                rechts=(1, 2, 3, 4),
            )
        )
        t.append(tabelle(["Entwurf (Neuberechnung der Koeffizienten)", "Zeit"], [[x["fall"], f"{zahl(x['ns_je_entwurf'], 0)} ns"] for x in leistung["entwurf"]], rechts=(1,)))
    tabellen_antworten(t, umbau, umbau_vorher, start, auto)
    (ordner / "tabellen.md").write_text("\n".join(t))


def main():
    wurzel = Path(__file__).resolve().parent.parent
    ordner = Path(sys.argv[1]) if len(sys.argv) > 1 else wurzel / "docs/messungen/geraete/eq"
    # zweites Argument: nur dieses Bild neu zeichnen ("umbau", "auto_schwelle"); die Tabellen
    # entstehen immer neu
    nur = sys.argv[2] if len(sys.argv) > 2 else None
    fg = lade(ordner, "frequenzgang") if nur is None else None
    fahrten = lade(ordner, "fahrten") if nur is None else None
    dyn = lade(ordner, "dynamik") if nur is None else None
    umbau, umbau_vorher, auto = lade(ordner, "umbau"), lade(ordner, "umbau_vorher"), lade(ordner, "auto_schwelle")
    if umbau and umbau_vorher and nur in (None, "umbau"):
        bild_umbau(ordner, umbau_vorher, umbau)
    if auto and nur in (None, "auto_schwelle"):
        bild_auto_schwelle(ordner, auto)
    if fg:
        for fs in (44100.0, 48000.0, 96000.0):
            bild_frequenzgang(ordner, fg, fs)
            bild_abweichung(ordner, fg, fs)
        bild_korrektur(ordner, fg)
        bild_flanken(ordner, fg)
    if fahrten:
        bild_fahrten(ordner, fahrten)
    if dyn:
        bild_dynamik(ordner, dyn)
    tabellen(ordner, lade(ordner, "frequenzgang"), lade(ordner, "durchlass"), lade(ordner, "thd"), lade(ordner, "fahrten"), lade(ordner, "stille"), lade(ordner, "dynamik"), lade(ordner, "leistung"), umbau, umbau_vorher, lade(ordner, "umbau_start"), auto)
    print(f"Bilder und tabellen.md geschrieben nach {ordner}")


if __name__ == "__main__":
    main()
