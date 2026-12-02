#!/usr/bin/env python3
"""Q2 (OSY-59): Rohdaten einer Messreihe aus `q2_reihe.py` auswerten.

    q2_auswerten.py <ordner der reihe> <ordner für die ergebnisse> [--nur <teil>[,<teil>…]]

Je Fall entsteht `<fall>.json` (klein, fürs Repo): das Band, die Zusatztöne, die gemeldete
Latenz und, je nach Messart,

* Kennlinie: je Pegel die Verstärkung des Tons des Plans und jedes Zusatztons,
* Sprung: der Verlauf der Verstärkung des Tons des Plans (dicht nach jedem Sprung), Kennzeiten
  je Sprung, die Verstärkung der Zusatztöne am Ende jedes Abschnitts und, bei einem Kamm mit
  festem Abstand, ihr Verlauf in Fenstern,
* Obertöne: die Kennzahlen des Messplatzes,
* Frequenzgang: gemeldete Latenz und Lage der Spitze.

Verfahren: Der Eingang wird nachgebaut (Testsignal des Plans plus Zusatztöne, dieselbe Formel
wie `kandidat/zusatz.rs`). Die Verstärkung eines Tons ist das Verhältnis der Spektrallinien
von Ausgang und Eingang in einem Fenster, in das von jedem Ton ganze Perioden passen
(Rechteckfenster, die Töne stören sich dann nicht). Der Verlauf ist die Hüllkurve des Ausgangs
aus zwei Samples im Abstand einer Viertelperiode, geteilt durch die Amplitude des Plans.
"""
import json
import math
import struct
import sys
from pathlib import Path

import numpy as np


def wav_lesen(pfad):
    d = Path(pfad).read_bytes()
    assert d[:4] == b"RIFF" and d[8:12] == b"WAVE", pfad
    pos, fmt, daten = 12, None, None
    while pos + 8 <= len(d):
        kennung, laenge = d[pos:pos + 4], struct.unpack("<I", d[pos + 4:pos + 8])[0]
        if kennung == b"fmt ":
            fmt = struct.unpack("<HHIIHH", d[pos + 8:pos + 24])
        elif kennung == b"data":
            daten = d[pos + 8:pos + 8 + laenge]
        pos += 8 + laenge + (laenge & 1)
    # 3 = Gleitkomma, 0xFFFE = erweitertes Format (so schreibt der Messplatz Gleitkomma)
    assert fmt is not None and daten is not None and fmt[0] in (3, 0xFFFE) and fmt[1] == 2 and fmt[5] == 32, f"{pfad}: erwartet Stereo, 32 Bit Gleitkomma"
    x = np.frombuffer(daten, dtype="<f4").reshape(-1, 2)
    return x[:, 0].astype(np.float64), x[:, 1].astype(np.float64), fmt[2]


def kamm_frequenzen(start, ende, anzahl, log):
    aus = []
    if anzahl == 0 or not start >= 1.0 or not ende >= start:
        return aus
    for k in range(anzahl):
        t = k / (anzahl - 1) if anzahl > 1 else 0.0
        f = start * (ende / start) ** t if log else start + (ende - start) * t
        f = int(math.floor(f + 0.5))
        if not aus or aus[-1] != f:
            aus.append(f)
    return aus


def zusatztoene(fall):
    """[(Frequenz in Hz, Amplitude, Phase, 'kamm' | 'ton')]"""
    aus = []
    k = fall.get("kamm")
    if k:
        fr = kamm_frequenzen(float(k["start"]), float(k["ende"]), int(k["anzahl"]), bool(k["log"]))
        a = 10.0 ** (k["pegel"] / 20.0)
        for i, f in enumerate(fr):
            aus.append((f, a, math.pi * i * i / max(len(fr), 1), "kamm"))
    for f, pegel in fall.get("toene", []):
        aus.append((int(math.floor(f + 0.5)), 10.0 ** (pegel / 20.0), 0.0, "ton"))
    return aus


def zusatz_signal(toene, n, fs):
    s = np.zeros(n)
    idx = np.arange(n, dtype=np.int64)
    for f, a, phase, _ in toene:
        s += a * np.sin(2.0 * np.pi * ((f * idx) % fs) / fs + phase)
    return s


def db(x):
    return 20.0 * np.log10(np.maximum(np.abs(x), 1e-20))


def fenster_laenge(periode, toene, fs, platz):
    """Größtes Fenster ≤ platz, in das vom Ton des Plans und von jedem Zusatzton ganze Perioden passen."""
    g = fs
    for f, _, _, _ in toene:
        g = math.gcd(g, f)
    n0 = math.lcm(periode, fs // g) if toene else periode
    return (platz // n0) * n0, n0


def linien(x, y, n0, n, frequenzen_bin):
    """Komplexe Verstärkung je Linie im Fenster [n0, n0 + n)."""
    X = np.fft.rfft(x[n0:n0 + n])
    Y = np.fft.rfft(y[n0:n0 + n])
    return [Y[b] / X[b] if abs(X[b]) > 0 else complex("nan") for b in frequenzen_bin]


def r(x, stellen=4):
    if isinstance(x, (list, tuple, np.ndarray)):
        return [r(v, stellen) for v in x]
    x = float(x)
    return None if not math.isfinite(x) else round(x, stellen)


def durchgang(t, g, start, ende, anteil):
    """Zeit, zu der g zum ersten Mal `anteil` des Wegs von start nach ende zurückgelegt hat."""
    if abs(ende - start) < 0.05:
        return None
    p = (g - start) / (ende - start)
    i = np.argmax(p >= anteil)
    if p[i] < anteil:
        return None
    if i == 0:
        return float(t[0])
    return float(t[i - 1] + (anteil - p[i - 1]) / (p[i] - p[i - 1]) * (t[i] - t[i - 1]))


def auswerten(ordner, fall):
    d = ordner / fall["name"] / "k"
    fj = json.loads((d / "fall.json").read_text())
    dj = json.loads((d / "daten.json").read_text())
    plan, lat, fs = fj["plan"], fj["latenz_gemeldet"], fj["abtastrate"]
    aus = {"name": fall["name"], "band": fall["band"], "kamm": fall["kamm"], "toene": fall["toene"], "messung": fall["messung"],
           "latenz_gemeldet": lat, "kandidat": fj["kandidat"]["name"], "gesetzt": [[p["id"], p["name"], p["text"]] for p in fj["kandidat"]["parameter"]]}
    art = plan["art"]
    if art == "impuls":
        e = dj["ergebnis"]
        aus["frequenzgang"] = {"latenz_spitze": e.get("latenz_spitze"), "latenz_bezug": e.get("latenz_bezug")}
        return aus
    if art == "ton":
        aus["obertoene"] = [{k: r(t[k], 3) for k in ("frequenz_hz", "pegel_ein_dbfs", "verstaerkung_db", "thd_db", "thd_n_db", "alias_db", "rest_db")} for t in dj["ergebnis"]["toene"]]
        return aus
    xl, _, _ = wav_lesen(d / "stimulus.wav")
    yl, yr, _ = wav_lesen(d / "antwort.wav")
    assert np.array_equal(yl, yr), f"{fall['name']}: links und rechts verschieden"
    n = len(xl) - lat
    x_plan, y = xl[:n], yl[lat:lat + n]
    toene = zusatztoene(fall)
    x = x_plan + zusatz_signal(toene, n, fs) if toene else x_plan
    periode = plan["periode"]
    f_plan = fs / periode
    aus["frequenz_plan_hz"] = r(f_plan, 3)
    aus["zusatz_hz"] = [t[0] for t in toene]

    def gewinne(ende, platz):
        """Verstärkung von Plan-Ton und Zusatztönen im letzten passenden Fenster vor `ende`."""
        laenge, _ = fenster_laenge(periode, toene, fs, platz)
        if laenge == 0:
            laenge, _ = fenster_laenge(periode, [], fs, platz)
            g = linien(x, y, ende - laenge, laenge, [laenge // periode])
            return g[0], None, laenge
        bins = [laenge // periode] + [t[0] * laenge // fs for t in toene]
        g = linien(x, y, ende - laenge, laenge, bins)
        return g[0], g[1:], laenge

    if art == "kennlinie":
        punkte = []
        for s in plan["segmente"]:
            ende = s["start"] + s["einschwingen"] + s["fenster"]
            gp, gz, laenge = gewinne(ende, s["fenster"])
            if gz is None and toene:
                gp, gz, laenge = gewinne(ende, s["fenster"] + s["einschwingen"] // 2)
            p = {"ein_dbfs": r(20 * math.log10(s["amplitude"]), 3), "g_db": r(db(gp)), "phase_grad": r(np.degrees(np.angle(gp)), 2), "fenster": laenge}
            if gz is not None:
                p["zusatz_db"] = r(db(np.array(gz)), 3)
            punkte.append(p)
        aus["kennlinie"] = punkte
        return aus

    # Sprung
    # Ein dichter, sehr leiser Kamm taugt neben einem lauten Ton im spektralen Band nicht als
    # Sonde (die Regelung mischt den Ton auf die Kammfrequenzen, siehe Bericht): nicht ablegen.
    k = fall.get("kamm")
    sonde_unbrauchbar = bool(k) and k["anzahl"] > 130 and k["pegel"] <= -95 and fall["band"]["spektral"]
    aus["kamm_als_sonde_unbrauchbar"] = sonde_unbrauchbar
    ab = plan["abschnitte"]
    aus["abschnitte"] = []
    hoerbar = max(a["amplitude"] for a in ab) > 1e-5
    glatt_db = None
    if hoerbar:
        # Hüllkurve aus zwei Samples im Abstand einer Viertelperiode (a² = y[n]² + y[n + P/4]²),
        # bezogen auf die Amplitude des Plans im Abschnitt. Der Wert gilt für n + P/8. Anders als
        # das analytische Signal trägt dieses Maß nichts aus dem lauten Abschnitt in den leisen.
        viertel = periode // 4
        amp = np.zeros(n)
        for a in ab:
            amp[a["start"]:a["start"] + a["laenge"]] = a["amplitude"]
        huelle = np.sqrt(y[:n - viertel] ** 2 + y[viertel:] ** 2)
        g_db = np.concatenate([db(huelle / np.maximum(amp[:n - viertel], 1e-30)), np.zeros(viertel)])
        if toene:
            # Mit Zusatztönen: Ausgang auf die Frequenz des Plans heruntermischen und über ein
            # Fenster mitteln, in das von allen Tönen ganze Perioden passen. Die Zusatztöne
            # fallen dann genau heraus; der Verlauf ist dafür über die Fensterlänge verschmiert.
            _, n0 = fenster_laenge(periode, toene, fs, n)
            if n0 <= 4800:
                traeger = np.exp(-2j * np.pi * (np.arange(n) % periode) / periode)
                mittel = lambda v: (np.cumsum(np.concatenate([[0], v]))[n0:] - np.cumsum(np.concatenate([[0], v]))[:-n0]) / n0
                zy, zx = mittel(y * traeger), mittel(x_plan * traeger)
                glatt_db = db(zy / np.where(np.abs(zx) > 0, zx, 1e-30))
                glatt_n0 = n0
    for i, a in enumerate(ab):
        start, laenge = a["start"], a["laenge"]
        eintrag = {"start_s": r(start / fs, 6), "dauer_s": r(laenge / fs, 6), "pegel_dbfs": r(20 * math.log10(a["amplitude"]), 3)}
        gp, gz, fl = gewinne(start + laenge, min(laenge // 2, 2 * fs))
        eintrag["ende"] = {"g_db": r(db(gp)), "fenster": fl}
        if gz is not None and not sonde_unbrauchbar:
            eintrag["ende"]["zusatz_db"] = r(db(np.array(gz)), 3)
            eintrag["ende"]["zusatz_phase_grad"] = r(np.degrees(np.angle(np.array(gz))), 1)
        if hoerbar:
            rand = 2 * periode
            # die ersten 2 ms jedes zweite Sample, danach 110 Punkte in gleichen Verhältnissen
            dicht = np.arange(0, min(96, laenge), 2)
            weit = np.unique(np.geomspace(96, max(laenge - rand - 1, 97), 110).astype(int)) if laenge > 96 + rand else np.array([], dtype=int)
            idx = np.concatenate([dicht, weit[weit < laenge - rand]])
            eintrag["verlauf"] = {"t_s": r(idx / fs, 6), "g_db": r(g_db[start + idx], 3)}
            if glatt_db is not None and not sonde_unbrauchbar:
                # Wert zur Zeit t: Mittel über [t, t + Fenster); nur ganz im Abschnitt liegende Fenster
                gi = idx[idx + glatt_n0 <= laenge]
                eintrag["verlauf_glatt"] = {"fenster": glatt_n0, "t_s": r((gi + glatt_n0 / 2) / fs, 6), "g_db": r(glatt_db[start + gi], 3)}
            if i > 0:
                # Kennzeiten: vom Mittel vor dem Sprung zum Mittel am Ende des Abschnitts
                vor = ab[i - 1]
                g0 = float(np.mean(g_db[vor["start"] + vor["laenge"] - 6 * periode:vor["start"] + vor["laenge"] - 2 * periode]))
                g1 = float(np.mean(g_db[start + laenge - 6 * periode:start + laenge - 2 * periode]))
                # die ersten zwei Perioden nach dem Sprung trägt das Verhältnis der analytischen
                # Signale den Sprung selbst in sich: geglättet über eine Periode auswerten
                kern = np.ones(periode) / periode
                glatt = np.convolve(g_db, kern, mode="same")[start:start + laenge]
                tt = np.arange(laenge) / fs
                eintrag["sprung"] = {"g_start_db": r(g0), "g_ende_db": r(g1)}
                for name, anteil in [("t10_s", 0.1), ("t50_s", 0.5), ("t63_s", 1 - math.exp(-1)), ("t90_s", 0.9)]:
                    eintrag["sprung"][name] = r(durchgang(tt, glatt, g0, g1, anteil), 6) if abs(g1 - g0) >= 0.05 else None
        aus["abschnitte"].append(eintrag)
    # Verlauf der Zusatztöne in Fenstern (nur wenn das kleinste passende Fenster kurz ist)
    if toene and len(toene) <= 8:
        _, n0 = fenster_laenge(periode, toene, fs, n)
        if n0 <= 4800:
            fl = n0 * max(1, 2400 // n0)
            bins = [t[0] * fl // fs for t in toene]
            zeiten, werte = [], []
            pos = 0
            while pos + fl <= n:
                werte.append(r(db(np.array(linien(x, y, pos, fl, bins))), 2))
                zeiten.append(r((pos + fl / 2) / fs, 4))
                pos += fl // 2
            aus["zusatz_verlauf"] = {"fenster": fl, "t_s": zeiten, "g_db": werte}
    return aus


def main():
    args = sys.argv[1:]
    nur = None
    if "--nur" in args:
        i = args.index("--nur")
        nur = args[i + 1].split(",")
        del args[i:i + 2]
    ordner, ziel = Path(args[0]), Path(args[1])
    ziel.mkdir(parents=True, exist_ok=True)
    beschreibung = json.loads((ordner / "faelle.json").read_text())
    fehler = 0
    for fall in beschreibung["faelle"]:
        if nur and not any(teil in fall["name"] for teil in nur):
            continue
        if not (ordner / fall["name"] / "k" / "daten.json").exists():
            print(f"fehlt: {fall['name']}")
            fehler += 1
            continue
        e = auswerten(ordner, fall)
        (ziel / f"{fall['name']}.json").write_text(json.dumps(e, ensure_ascii=False, separators=(",", ":")))
    print(f"{len(beschreibung['faelle'])} Fälle, {fehler} fehlen → {ziel}")
    return 1 if fehler else 0


if __name__ == "__main__":
    sys.exit(main())
