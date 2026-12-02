#!/usr/bin/env python3
"""Paket L (OSY-60): Profile der Hüllstufe je Stil an die gemessenen Verläufe ausgleichen.

Rechnet das Modell aus `crates/osynth-geraete/src/limiter/huellstufe.rs` stückweise geschlossen
nach (die Anforderung ist bei den Sprung-Fällen stückweise konstant) und sucht die Zahlen, mit
denen die Pegelminderung nach den Überschreitungen der Referenz am nächsten kommt
(`docs/messungen/messplatz/l-limiter/referenz/verlaeufe.json`).

    python3 tools/messplatz/l_limiter_stile.py [stil …]        # ausgleichen und Profil drucken
    python3 tools/messplatz/l_limiter_stile.py --pruefen       # nur die Abweichung der Profile in stil.rs

Schalter: `--hoch` gibt auch die Exponenten frei, `--mehr` bietet ungenutzte Folger an,
`--laeufe=N` Zahl der Anläufe, `--fest=0,1` hält einzelne Folger fest, `--bild` zeichnet Modell gegen Referenz nach
`target/messplatz/l-limiter/`, `--schreiben` trägt das Ergebnis in `stil.rs` ein.

Ergebnis: je Stil die Zeile für `StilProfil::von` und die Abweichung in dB (RMS) je Fall.
"""
import json
import math
import re
import sys
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
REFERENZ = ROOT / "docs/messungen/messplatz/l-limiter/referenz/verlaeufe.json"
STIL_RS = ROOT / "crates/osynth-geraete/src/limiter/stil.rs"
EIGEN = {"transparent": "Transparent", "punchy": "Wuchtig", "dynamic": "Druckvoll", "allround": "Ausgewogen",
         "aggressive": "Laut", "modern": "Klar", "bus": "Gruppe", "safe": "Sanft"}
# Vorausschau der Transientenstufe: (fest, Faktor) wie in stil.rs
LA = {"transparent": (0, 1), "punchy": (0, 1), "dynamic": (0, 1), "allround": (0, 1),
      "aggressive": (0, 1), "modern": (0.5, 0), "bus": (0, 1), "safe": (5, 0)}

# Gewicht je Fall im Ausgleich. Die Enden der Regler zählen weniger: Dort verhält sich das
# Vorbild teils anders als in der Mitte (bei Attack 2 s setzt die Hüllstufe mancher Stile auch
# nach 1 s nicht ein), und ein Modell, das die Mitte trifft, ist wichtiger.
GEWICHT = {"attack_a2000": 0.25, "release_r100": 0.5, "release_r000": 0.5}


def zeit(k, regler):
    return max(k[0] + k[1] * max(regler, 0.0) ** k[2], 0.0)


def simulieren(p, fall, stil):
    """Modell: liefert je Überschreitung die Minderung an den Zeitpunkten der Referenz."""
    folger, mangel, mangel_ms = p
    a_ms, r_ms, la_regler = fall["attack_ms"], fall["release_ms"], fall["lookahead_ms"]
    la_trans = LA[stil][0] + LA[stil][1] * la_regler
    gesamt = 1.0 - mangel / (1.0 + r_ms / max(mangel_ms, 1e-3))
    zust = [[0.0, 0.0] for _ in folger]  # s, vorrat
    aus = []
    for b in fall["ueberschreitungen"]:
        v = b["ueber_db"] + 0.05
        zeiten = np.array([z[0] for z in b["danach"]])
        werte = np.zeros(len(zeiten))
        for f, z in zip(folger, zust):
            anteil = f[0] * gesamt
            if anteil <= 0:
                continue
            tau_a, tau_r, h_max = zeit(f[1:4], a_ms), zeit(f[4:7], r_ms), zeit(f[7:10], r_ms)
            lade = f[10]
            # an: Dauer der Überschreitung plus die Haltezeit des Detektors (Lookahead-Regler)
            t_an = b["dauer_ms"] + la_regler
            ziel = anteil * v
            s, vorrat = z
            if ziel > s:
                s = ziel - (ziel - s) * (math.exp(-t_an / tau_a) if tau_a > 0 else 0.0)
            vorrat = h_max if lade <= 0 else min(h_max, vorrat + t_an * h_max / lade)
            # aus: halten, dann fallen
            tau = np.maximum(zeiten - la_regler, 0.0)
            fall_t = np.maximum(tau - vorrat, 0.0)
            kurve = s * (np.exp(-fall_t / tau_r) if tau_r > 0 else (fall_t <= 0).astype(float))
            werte = np.maximum(werte, kurve)
            # Zustand am Ende der Pause
            pause = max(b["pause_ms"] - la_regler, 0.0)
            if pause > vorrat:
                z[0] = s * (math.exp(-(pause - vorrat) / tau_r) if tau_r > 0 else 0.0)
                z[1] = 0.0
            else:
                z[0], z[1] = s, vorrat
        # solange die Transientenstufe noch hält, zählt der Punkt nicht
        gilt = zeiten >= la_trans + (1.0 if la_trans < 1 else 2.0)
        aus.append((werte, gilt))
    return aus


def fehler(p, faelle, stil, einzeln=False):
    summe, anzahl, je = 0.0, 0, {}
    for name, fall in faelle.items():
        sim = simulieren(p, fall, stil)
        fs, fn = 0.0, 0
        for b, (werte, gilt) in zip(fall["ueberschreitungen"], sim):
            soll = np.array([z[1] for z in b["danach"]])
            # das Modell nimmt nie mehr weg als die Anforderung; die Referenz wird dort gekappt
            soll = np.clip(soll, 0.0, b["ueber_db"] + 0.1)
            d = (werte - soll)[gilt]
            fs += float(np.sum(d * d))
            fn += int(gilt.sum())
        je[name] = math.sqrt(fs / max(fn, 1))
        w = 1.0 if einzeln else GEWICHT.get(name, 1.0)
        summe += w * fs
        anzahl += w * fn
    rms = math.sqrt(summe / max(anzahl, 1))
    return (rms, je) if einzeln else rms


# --- Parameter ↔ Vektor ---------------------------------------------------------------------------
def aus_vektor(x, frei, basis):
    p = [list(f) for f in basis[0]], basis[1], basis[2]
    folger, mangel, mangel_ms = p
    for wert, (ort, idx) in zip(x, frei):
        if ort == "mangel":
            mangel = 1.0 / (1.0 + math.exp(-wert)) * 0.6
        elif ort == "mangel_ms":
            mangel_ms = math.exp(wert)
        elif idx == 0:
            folger[ort][0] = 1.0 / (1.0 + math.exp(-wert))
        elif idx in (3, 6, 9):
            folger[ort][idx] = 0.3 + 1.2 / (1.0 + math.exp(-wert))
        else:
            folger[ort][idx] = max(math.exp(wert) - 1e-3, 0.0)
    return folger, mangel, mangel_ms


def in_vektor(p, frei):
    folger, mangel, mangel_ms = p
    x = []
    for ort, idx in frei:
        if ort == "mangel":
            q = min(max(mangel / 0.6, 1e-4), 1 - 1e-4)
            x.append(math.log(q / (1 - q)))
        elif ort == "mangel_ms":
            x.append(math.log(max(mangel_ms, 1e-3)))
        elif idx == 0:
            q = min(max(folger[ort][0], 1e-4), 1 - 1e-4)
            x.append(math.log(q / (1 - q)))
        elif idx in (3, 6, 9):
            q = min(max((folger[ort][idx] - 0.3) / 1.2, 1e-4), 1 - 1e-4)
            x.append(math.log(q / (1 - q)))
        else:
            x.append(math.log(max(folger[ort][idx], 0.0) + 1e-3))
    return np.array(x)


def suchen(p0, frei, faelle, stil, runden=40, zufall=None):
    """Koordinatenweise Suche mit schrumpfender Schrittweite."""
    x = in_vektor(p0, frei)
    if zufall is not None:
        x = x + zufall.normal(0, 0.6, len(x))
    best = fehler(aus_vektor(x, frei, p0), faelle, stil)
    schritt = np.full(len(x), 0.8)
    for _ in range(runden):
        besser = False
        for i in range(len(x)):
            for richtung in (1.0, -1.0):
                y = x.copy()
                y[i] += richtung * schritt[i]
                f = fehler(aus_vektor(y, frei, p0), faelle, stil)
                if f < best - 1e-6:
                    x, best, besser = y, f, True
                    schritt[i] *= 1.4
                    break
            else:
                schritt[i] *= 0.5
        if not besser and schritt.max() < 1e-3:
            break
    return aus_vektor(x, frei, p0), best


# --- Profile aus stil.rs lesen und drucken -------------------------------------------------------
def profil_lesen(stil):
    text = STIL_RS.read_text()
    i = text.index(f"LimiterStil::{EIGEN[stil]} => StilProfil")
    j = text.index("huellkurve:", i)
    block = text[i:j]
    folger = []
    for m in re.finditer(r"f\(([-\d.]+), \[([^\]]+)\], \[([^\]]+)\], \[([^\]]+)\], ([-\d.]+)\)", block):
        folger.append([float(m.group(1))] + [float(v) for v in m.group(2).split(",")] + [float(v) for v in m.group(3).split(",")] + [float(v) for v in m.group(4).split(",")] + [float(m.group(5))])
    while len(folger) < 3:
        folger.append([0.0, 1, 0, 1, 1, 0, 1, 0, 0, 1, 0])
    mangel = float(re.search(r"mangel: ([-\d.]+)", block).group(1))
    mangel_ms = float(re.search(r"mangel_ms: ([-\d.]+)", block).group(1))
    profil_lesen.mittelt[stil] = "mittelt: true" in block
    return folger, mangel, mangel_ms


profil_lesen.mittelt = {}


def z(v):
    if abs(v) < 1e-4:
        return "0.0"
    s = f"{v:.4g}"
    if "e" in s:
        s = f"{v:.1f}"
    return s if "." in s else s + ".0"


def profil_drucken(p, mittelt=False):
    folger, mangel, mangel_ms = p
    teile = []
    for f in folger:
        if f[0] <= 1e-3:
            teile.append("Folger::AUS")
        else:
            teile.append(f"f({z(f[0])}, [{z(f[1])}, {z(f[2])}, {z(f[3])}], [{z(f[4])}, {z(f[5])}, {z(f[6])}], [{z(f[7])}, {z(f[8])}, {z(f[9])}], {z(f[10])})")
    return f"huell: HuellProfil {{ folger: [{', '.join(teile)}], mangel: {z(mangel)}, mangel_ms: {z(mangel_ms)}, mittelt: {'true' if mittelt else 'false'} }},"


def main():
    ref = json.loads(REFERENZ.read_text())["stile"]
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    stile = args or list(EIGEN)
    nur_pruefen = "--pruefen" in sys.argv
    hoch_frei = "--hoch" in sys.argv
    for stil in stile:
        faelle = ref[stil]
        p0 = profil_lesen(stil)
        rms0, je0 = fehler(p0, faelle, stil, einzeln=True)
        print(f"== {stil} → {EIGEN[stil]}: Abweichung des Profils in stil.rs {rms0:.3f} dB RMS")
        if nur_pruefen:
            print("   " + "  ".join(f"{k} {v:.2f}" for k, v in je0.items()))
            continue
        if "--mehr" in sys.argv:
            # ungenutzte Plätze als Angebot: ein schneller und ein träger Folger mit kleinem Anteil
            angebot = [[0.2, 2.0, 0.0, 1.0, 8.0, 0.01, 1.0, 0.0, 0.0, 1.0, 0.0], [0.5, 150.0, 0.05, 1.0, 50.0, 0.8, 1.0, 0.0, 0.0, 1.0, 0.0]]
            for f in p0[0]:
                if f[0] <= 1e-3 and angebot:
                    f[:] = angebot.pop(0)
        aktiv = [i for i, f in enumerate(p0[0]) if f[0] > 1e-3]
        fest = [int(v) for a in sys.argv if a.startswith("--fest=") for v in a.split("=")[1].split(",")]
        frei = []
        for i in aktiv:
            if i in fest:
                continue
            frei += [(i, k) for k in (0, 1, 2, 4, 5, 7, 8, 10)]
            if hoch_frei:
                frei += [(i, 3), (i, 6)]
        frei += [("mangel", 0), ("mangel_ms", 0)]
        zufall = np.random.default_rng(1)
        bestes, bester = p0, rms0
        for lauf in range(int(next((a.split("=")[1] for a in sys.argv if a.startswith("--laeufe=")), 6))):
            p, f = suchen(bestes if lauf % 2 == 0 else p0, frei, faelle, stil, zufall=None if lauf == 0 else zufall)
            if f < bester:
                bestes, bester = p, f
        rms, je = fehler(bestes, faelle, stil, einzeln=True)
        print(f"   ausgeglichen: {rms:.3f} dB RMS")
        print("   " + "  ".join(f"{k} {v:.2f}" for k, v in je.items()))
        mittelt = profil_lesen.mittelt.get(stil, False)
        print("   " + profil_drucken(bestes, mittelt))
        if "--bild" in sys.argv:
            bild(stil, bestes, faelle)
        if "--schreiben" in sys.argv:
            text = STIL_RS.read_text()
            i = text.index(f"LimiterStil::{EIGEN[stil]} => StilProfil")
            a = text.index("huell: HuellProfil", i)
            b = text.index("la_fest_ms", a)
            einzug = "                "
            text = text[:a] + profil_drucken(bestes, mittelt) + "\n" + einzug + text[b:]
            STIL_RS.write_text(text)


def bild(stil, p, faelle):
    import matplotlib
    matplotlib.use("Agg")
    import matplotlib.pyplot as plt
    namen = list(faelle)
    fig, achsen = plt.subplots(3, 4, figsize=(22, 12))
    for ax, name in zip(achsen.flat, namen):
        fall = faelle[name]
        sim = simulieren(p, fall, stil)
        for i, (b, (werte, gilt)) in enumerate(zip(fall["ueberschreitungen"], sim)):
            t = [q[0] for q in b["danach"]]
            ax.semilogx(t, [q[1] for q in b["danach"]], "o-", ms=3, lw=0.8, color=f"C{i}", label=f"{b['dauer_ms']:g} ms")
            ax.semilogx(np.array(t)[gilt], werte[gilt], "--", lw=1.5, color=f"C{i}")
        ax.set_title(f"{stil} {name}")
        ax.grid(alpha=0.3, which="both")
        ax.set_ylim(-0.5, 11)
        ax.legend(fontsize=7)
    plt.tight_layout()
    ziel = ROOT / "target/messplatz/l-limiter" / f"ausgleich_{stil}.png"
    plt.savefig(ziel, dpi=55)
    print("   Bild:", ziel)


if __name__ == "__main__":
    main()
