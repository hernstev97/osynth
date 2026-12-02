#!/usr/bin/env python3
"""Q2 (OSY-59): Kanal-EQ gegen die Referenz des Vorbilds, Fall für Fall.

    q2_vergleich.py <referenz> <eigen> <ziel>

`<referenz>` und `<eigen>` sind Ordner mit den Ergebnissen von `q2_auswerten.py` (je Fall eine
JSON-Datei, gleiche Fallnamen). Nach `<ziel>` entstehen

* `abgleich.json`: je Fall die Abweichungen,
* `abgleich.md`: Tabelle je Gruppe und je Fall,
* `bilder/*.png`: Kurven von Vorbild und Kanal-EQ übereinander.

Abweichung heißt immer Kanal-EQ minus Vorbild.

* Kennlinie: größter Unterschied der Verstärkung des Tons über alle Pegel (dB); mit Sonden
  (wenigen Zusatztönen) dazu der größte Unterschied an den Sonden.
* Sprung: größter Unterschied des Verlaufs (dB) ab 3 Perioden bzw. 3 ms nach jedem Sprung
  (davor klingt das Filter aus und der Verlauf ist kein Maß der Regelung), dazu die Zeit bis
  63 % beim Sprung nach oben und bis 50 % beim Sprung nach unten.
  Spektrale Bänder: größter Unterschied am Ende des lauten Abschnitts (Ton des Plans und
  Nebentöne, eingeschwungen); der Verlauf im Übergang steht daneben, ist dort aber kein Maß
  (verschiedene Latenz, Vorgriff aus dem Fenster).
* Obertöne: Verstärkung und THD je Pegel.
* Frequenzgang: gemeldete Latenz.
"""
import json
import math
import sys
from pathlib import Path

import numpy as np


def lade(ordner, name):
    p = Path(ordner) / f"{name}.json"
    return json.loads(p.read_text()) if p.exists() else None


def gruppe(name):
    teile = name.split("_")
    if name.startswith(("k_knie", "z_att", "z_rel", "z_stoesse", "a_aus", "a_folge", "a_abfall", "s_gewicht", "s_schwelle", "s_neben", "s_zeiten", "s_auto", "d_dyn", "d_tief", "d_hoch", "d_q", "f_")):
        return "_".join(teile[:2])
    return teile[0]


def vergleiche(ref, eig):
    """Abweichungen eines Falls als dict."""
    aus = {"name": ref["name"], "latenz": [ref["latenz_gemeldet"], eig["latenz_gemeldet"]]}
    if "kennlinie" in ref:
        gr = np.array([p["g_db"] for p in ref["kennlinie"]])
        ge = np.array([p["g_db"] for p in eig["kennlinie"]])
        aus["art"] = "kennlinie"
        aus["abweichung_db"] = float(np.max(np.abs(ge - gr)))
        if "zusatz_db" in ref["kennlinie"][0] and len(ref["zusatz_hz"]) <= 8:
            zr = np.array([p["zusatz_db"] for p in ref["kennlinie"]], dtype=float)
            ze = np.array([p["zusatz_db"] for p in eig["kennlinie"]], dtype=float)
            if zr.size and zr.shape == ze.shape:
                aus["sonden_db"] = float(np.nanmax(np.abs(ze - zr)))
    elif "abschnitte" in ref:
        aus["art"] = "sprung"
        periode_s = 1.0 / ref["frequenz_plan_hz"]
        tmin = max(3 * periode_s, 0.003)
        groesste, zeiten = 0.0, []
        spektral = ref["band"]["spektral"]
        lautester = max(a["pegel_dbfs"] for a in ref["abschnitte"])
        for ar, ae in zip(ref["abschnitte"], eig["abschnitte"]):
            if "verlauf" in ar and "verlauf" in ae:
                t = np.array(ar["verlauf"]["t_s"])
                gr, ge = np.array(ar["verlauf"]["g_db"], dtype=float), np.array(ae["verlauf"]["g_db"], dtype=float)
                m = t >= tmin
                if m.any():
                    groesste = max(groesste, float(np.nanmax(np.abs(ge[m] - gr[m]))))
            sr, se = ar.get("sprung"), ae.get("sprung")
            if sr and se:
                hoch = abs(sr["g_ende_db"]) > abs(sr["g_start_db"])
                schluessel = "t63_s" if hoch else "t50_s"
                if sr.get(schluessel) is not None and se.get(schluessel) is not None and abs(sr["g_ende_db"] - sr["g_start_db"]) > 0.5:
                    zeiten.append(["attack_t63_ms" if hoch else "release_t50_ms", 1000 * sr[schluessel], 1000 * se[schluessel]])
            er, ee = ar["ende"], ae["ende"]
            if spektral and ar["pegel_dbfs"] < lautester:
                # spektral: nur der laute Abschnitt ist eingeschwungen (im leisen davor steckt
                # schon der Vorgriff auf den Sprung, im leisen danach der Rücklauf)
                continue
            if er.get("g_db") is not None and ar["pegel_dbfs"] > -100:
                aus["ende_db"] = max(aus.get("ende_db", 0.0), abs(ee["g_db"] - er["g_db"]))
            if "zusatz_db" in er and "zusatz_db" in ee:
                zr, ze = np.array(er["zusatz_db"], dtype=float), np.array(ee["zusatz_db"], dtype=float)
                if len(zr) and len(zr) == len(ze) and np.isfinite(ze - zr).any():
                    aus["zusatz_db"] = max(aus.get("zusatz_db", 0.0), float(np.nanmax(np.abs(ze - zr))))
        aus["abweichung_db"] = groesste
        aus["zeiten"] = zeiten
        if ref["band"]["spektral"]:
            # Spektral: Im Übergang zählt der Verlauf nicht als Maß (verschiedene Latenz, Vorgriff
            # aus dem Fenster, Ausklingen); verglichen wird der eingeschwungene Zustand am Ende
            # jedes Abschnitts (Ton des Plans und Nebentöne). Der Verlauf steht daneben.
            aus["uebergang_db"] = groesste
            aus["abweichung_db"] = max(aus.get("ende_db", 0.0), aus.get("zusatz_db", 0.0))
    elif "obertoene" in ref:
        aus["art"] = "obertoene"
        aus["abweichung_db"] = max(abs(a["verstaerkung_db"] - b["verstaerkung_db"]) for a, b in zip(ref["obertoene"], eig["obertoene"]))
        aus["thd"] = [[a["pegel_ein_dbfs"], a["thd_db"], b["thd_db"], a["thd_n_db"], b["thd_n_db"]] for a, b in zip(ref["obertoene"], eig["obertoene"])]
    else:
        aus["art"] = "latenz"
        aus["abweichung_db"] = 0.0
    return aus


def zahl(x, stellen=2):
    return "–" if x is None else f"{x:.{stellen}f}".replace(".", ",")


def bilder(ref, eig, ziel):
    import matplotlib

    matplotlib.use("Agg")
    import matplotlib.pyplot as plt

    b = Path(ziel) / "bilder"
    b.mkdir(parents=True, exist_ok=True)
    V, E = "#444444", "#d1502f"

    def beide(name):
        return lade(ref, name), lade(eig, name)

    def fertig(fig, datei):
        fig.tight_layout()
        fig.savefig(b / datei, dpi=110)
        plt.close(fig)

    # 1. Kennlinie über der Dynamik
    fig, ax = plt.subplots(figsize=(7.5, 4.5))
    for i, r in enumerate(["m3", "m9", "m12", "m18", "m30", "12", "30"]):
        a, c = beide(f"k1_dyn_{r}")
        if not a or not c:
            continue
        x = [p["ein_dbfs"] for p in a["kennlinie"]]
        ax.plot(x, [p["g_db"] for p in a["kennlinie"]], color=V, lw=3, alpha=0.45, label="Vorbild" if i == 0 else None)
        ax.plot(x, [p["g_db"] for p in c["kennlinie"]], color=E, lw=1, label="Kanal-EQ" if i == 0 else None)
    ax.set(xlabel="Pegel des Tons bei 1 kHz, dBFS (Schwelle −40)", ylabel="Verstärkung in der Bandmitte, dB", title="Statische Kennlinie, Dynamik −30 … +30 dB (Glocke, Q 1)")
    ax.grid(alpha=0.3)
    ax.legend()
    fertig(fig, "kennlinie.png")

    # 2. Knie über der Güte
    fig, ax = plt.subplots(figsize=(7.5, 4.5))
    for i, q in enumerate(["0p1", "0p3", "0p71", "1", "4"]):
        a, c = beide(f"k_knie_dyn_m9_q_{q}")
        if not a or not c:
            continue
        x = [p["ein_dbfs"] for p in a["kennlinie"]]
        ax.plot(x, [p["g_db"] for p in a["kennlinie"]], color=V, lw=3, alpha=0.45, label="Vorbild" if i == 0 else None)
        ax.plot(x, [p["g_db"] for p in c["kennlinie"]], color=E, lw=1, label="Kanal-EQ" if i == 0 else None)
    ax.set(xlim=(-62, -25), xlabel="Pegel, dBFS (Schwelle −40)", ylabel="Verstärkung, dB", title="Knie über der Güte: Q 0,1 / 0,3 / 0,71 / 1 / 4 (Dynamik −9 dB)")
    ax.grid(alpha=0.3)
    ax.legend()
    fertig(fig, "knie.png")

    # 3. Form bei halber Regelung
    a, c = beide("n_form_halb")
    if a and c:
        fig, ax = plt.subplots(figsize=(7.5, 4.5))
        f = np.array(a["zusatz_hz"], dtype=float)
        ax.semilogx(f, a["abschnitte"][1]["ende"]["zusatz_db"], color=V, lw=3, alpha=0.45, label="Vorbild")
        ax.semilogx(f, c["abschnitte"][1]["ende"]["zusatz_db"], color=E, lw=1, label="Kanal-EQ")
        A = 10 ** (-6 / 40)
        s = 1j * f / 1000.0
        q = 2 ** -0.5
        ax.semilogx(f, 20 * np.log10(np.abs((s * s + s * A / q + 1) / (s * s + s / (A * q) + 1))), color="#2a6fb0", lw=1, ls="--", label="Glocke mit −6 dB (zum Vergleich)")
        ax.set(xlabel="Frequenz, Hz", ylabel="Verstärkung des Kamms, dB", title="Kurve des Bands bei halber Regelung (−6 von −12 dB)")
        ax.grid(alpha=0.3, which="both")
        ax.legend()
        fertig(fig, "form.png")

    # 4. Attack und Release
    for datei, titel, faelle, abschnitt, bis in [
        ("attack.png", "Attack 0 / 50 / 75 / 100 % (Sprung von −60 auf −10 dBFS)", ["z1_attack_0", "z1_attack_50", "z1_attack_75", "z1_attack_100"], 1, 0.3),
        ("release.png", "Release 0 / 50 / 100 % (Sprung von −10 auf −60 dBFS)", ["z2_release_0", "z1_attack_50", "z2_release_100"], 2, 4.0),
    ]:
        fig, ax = plt.subplots(figsize=(7.5, 4.5))
        for i, n in enumerate(faelle):
            a, c = beide(n)
            if not a or not c:
                continue
            t = np.array(a["abschnitte"][abschnitt]["verlauf"]["t_s"])
            m = (t > 0.003 if abschnitt == 2 else t > 0.0002) & (t < bis)
            ax.semilogx(1000 * t[m], np.array(a["abschnitte"][abschnitt]["verlauf"]["g_db"])[m], color=V, lw=3, alpha=0.45, label="Vorbild" if i == 0 else None)
            ax.semilogx(1000 * t[m], np.array(c["abschnitte"][abschnitt]["verlauf"]["g_db"])[m], color=E, lw=1, label="Kanal-EQ" if i == 0 else None)
        ax.set(xlabel="Zeit nach dem Sprung, ms", ylabel="Verstärkung, dB", title=titel)
        ax.grid(alpha=0.3, which="both")
        ax.legend()
        fertig(fig, datei)

    # 5. Stöße und automatische Schwelle über die Zeit
    for datei, titel, name in [("stoesse.png", "Stöße von 2, 10, 50 und 250 ms (Attack und Release 50 %)", "z_stoesse_a50_r50"), ("automatik.png", "Automatische Schwelle: −30, −20, −30, −50, −30, −70 dBFS", "a_folge_dyn_m12")]:
        a, c = beide(name)
        if not a or not c:
            continue
        fig, ax = plt.subplots(figsize=(9, 4))
        for d, farbe, breite, alpha, marke in [(a, V, 3, 0.45, "Vorbild"), (c, E, 1, 1.0, "Kanal-EQ")]:
            ts, gs = [], []
            for ab in d["abschnitte"]:
                if "verlauf" not in ab:
                    continue
                t = np.array(ab["verlauf"]["t_s"])
                g = np.array(ab["verlauf"]["g_db"], dtype=float)
                m = t > 0.004
                ts += list(ab["start_s"] + t[m]) + [float("nan")]
                gs += list(g[m]) + [float("nan")]
            ax.plot(ts, gs, color=farbe, lw=breite, alpha=alpha, label=marke)
        ax.set(xlabel="Zeit, s", ylabel="Verstärkung, dB", title=titel, ylim=(-13, 1))
        ax.grid(alpha=0.3)
        ax.legend()
        fertig(fig, datei)

    # 6. Spektral: Gewicht über die Frequenz und Nebentöne
    fig, (ax1, ax2) = plt.subplots(1, 2, figsize=(11, 4.2))
    for d, farbe, breite, alpha, marke in [(ref, V, 3, 0.45, "Vorbild"), (eig, E, 1, 1.0, "Kanal-EQ")]:
        punkte = []
        for p in [480, 320, 240, 192, 160, 120, 96, 80, 68, 60, 52, 48, 44, 40, 36, 32, 28, 24, 20, 16, 12, 8]:
            x = lade(d, f"s_gewicht_q1_p{p}")
            if x:
                punkte.append((x["frequenz_plan_hz"], x["abschnitte"][1]["ende"]["g_db"]))
        if punkte:
            ax1.semilogx(*zip(*punkte), color=farbe, lw=breite, alpha=alpha, marker="o", ms=3, label=marke)
        for dichte, stil in [(0, ":"), (50, "-"), (100, "--")]:
            neben = {}
            for k in "abcde":
                x = lade(d, f"s_neben_dichte_{dichte}_pegel_m10_{k}")
                if x:
                    for f, g in zip(x["zusatz_hz"], x["abschnitte"][1]["ende"]["zusatz_db"]):
                        neben[f - 1000] = g
            if neben:
                xs = sorted(neben)
                ax2.plot(xs, [neben[x] for x in xs], color=farbe, lw=breite, alpha=alpha, ls=stil, label=f"{marke}, Dichte {dichte} %")
    ax1.set(xlabel="Frequenz des Tons (0 dBFS), Hz", ylabel="Verstärkung des Tons, dB", title="Spektral: lauter Ton neben der Bandmitte")
    ax2.set(xlabel="Abstand des Nebentons zu 1 kHz, Hz", ylabel="Verstärkung des Nebentons, dB", title="Spektral: Nebentöne neben einem Ton mit −10 dBFS")
    for ax in (ax1, ax2):
        ax.grid(alpha=0.3, which="both")
        ax.legend(fontsize=7)
    fertig(fig, "spektral.png")

    # 7. Spektral: Zeiten
    fig, ax = plt.subplots(figsize=(9, 4))
    for i, n in enumerate(["s_zeiten_0", "s_zeiten_50", "s_zeiten_100"]):
        a, c = beide(n)
        if not a or not c:
            continue
        for d, farbe, breite, alpha, marke in [(a, V, 3, 0.45, "Vorbild"), (c, E, 1, 1.0, "Kanal-EQ")]:
            ts, gs = [], []
            for ab in d["abschnitte"][1:]:
                t = np.array(ab["verlauf"]["t_s"])
                g = np.array(ab["verlauf"]["g_db"], dtype=float)
                m = t > (0.0 if ab["pegel_dbfs"] > -30 else 0.04)
                ts += list(ab["start_s"] + t[m]) + [float("nan")]
                gs += list(g[m]) + [float("nan")]
            ax.plot(ts, gs, color=farbe, lw=breite, alpha=alpha, label=marke if i == 0 else None)
    ax.set(xlabel="Zeit, s", ylabel="Verstärkung des Tons, dB", title="Spektral: Attack und Release 0 / 50 / 100 %", ylim=(-14, 1), xlim=(0.45, 4.5))
    ax.grid(alpha=0.3)
    ax.legend()
    fertig(fig, "spektral_zeiten.png")


def main():
    ref, eig, ziel = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3])
    ziel.mkdir(parents=True, exist_ok=True)
    namen = sorted(p.stem for p in ref.glob("*.json"))
    faelle, fehlt = [], []
    for n in namen:
        a, c = lade(ref, n), lade(eig, n)
        if c is None:
            fehlt.append(n)
            continue
        faelle.append(vergleiche(a, c))
    (ziel / "abgleich.json").write_text(json.dumps(faelle, ensure_ascii=False, indent=1))
    zeilen = ["# Abgleich Kanal-EQ gegen Pro-Q 4: alle Fälle", "",
              "Erzeugt von `tools/messplatz/q2_vergleich.py`. Abweichung = Kanal-EQ minus Vorbild. Was die Spalten bedeuten, steht oben im Werkzeug.", ""]
    gruppen = {}
    for f in faelle:
        gruppen.setdefault(gruppe(f["name"]), []).append(f)
    zeilen += ["## Je Gruppe", "", "| Gruppe | Fälle | größte Abweichung, dB | mittlere, dB | schlechtester Fall |", "|---|---|---|---|---|"]
    for g, liste in sorted(gruppen.items()):
        werte = [f["abweichung_db"] for f in liste]
        schlecht = max(liste, key=lambda f: f["abweichung_db"])
        zeilen.append(f"| {g} | {len(liste)} | {zahl(max(werte))} | {zahl(sum(werte) / len(werte))} | {schlecht['name']} |")
    zeilen += ["", "## Je Fall", "", "| Fall | Art | Abweichung, dB | Sonden / Nebentöne, dB | Zeiten Vorbild → Kanal-EQ, ms | Latenz Vorbild / Kanal-EQ |", "|---|---|---|---|---|---|"]
    for f in faelle:
        neben = f.get("sonden_db", f.get("zusatz_db"))
        zeiten = "; ".join(f"{'Attack 63 %' if z[0].startswith('attack') else 'Release 50 %'}: {zahl(z[1])} → {zahl(z[2])}" for z in f.get("zeiten", []))
        if f["art"] == "obertoene":
            zeiten = "; ".join(f"THD bei {p:.0f} dBFS: {zahl(a, 1)} → {zahl(b, 1)} dB" for p, a, b, _, _ in f["thd"])
        if "uebergang_db" in f:
            zeiten = (zeiten + "; " if zeiten else "") + f"Verlauf im Übergang bis {zahl(f['uebergang_db'], 1)} dB"
        zeilen.append(f"| {f['name']} | {f['art']} | {zahl(f['abweichung_db'])} | {zahl(neben)} | {zeiten} | {f['latenz'][0]} / {f['latenz'][1]} |")
    if fehlt:
        zeilen += ["", f"Ohne Gegenstück im Kanal-EQ: {', '.join(fehlt)}"]
    (ziel / "abgleich.md").write_text("\n".join(zeilen) + "\n")
    bilder(ref, eig, ziel)
    print(f"{len(faelle)} Fälle verglichen, {len(fehlt)} fehlen → {ziel}/abgleich.md")
    for g, liste in sorted(gruppen.items()):
        werte = [f["abweichung_db"] for f in liste]
        print(f"  {g:16s} {len(liste):4d} Fälle  größte {max(werte):6.2f} dB  mittlere {sum(werte) / len(werte):6.2f} dB  ({max(liste, key=lambda f: f['abweichung_db'])['name']})")


if __name__ == "__main__":
    main()
