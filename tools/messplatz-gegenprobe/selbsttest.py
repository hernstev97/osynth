#!/usr/bin/env python3
"""Selbsttest der Gegenprobe (OSY-63).

Erzeugt eigene Fälle nach den Plänen aus `docs/messplatz-verfahren.md`, lässt `gegenprobe.py`
darüber laufen und prüft das Ergebnis gegen die Theorie, mit den Grenzen aus
`docs/messplatz-toleranzen.md` (Abschnitte 1 bis 5). Rückgabecode 0 nur, wenn alles in den
Grenzen liegt.

Die Theorie steht hier ein zweites Mal und auf anderem Weg als in `gegenprobe.py`: Filter über
den analogen Prototyp (s = j·tan(ω/2)/tan(ω0/2)), Verzerrer über die geschlossenen Formeln bzw.
eine Sinus-Transformation über die halbe Periode. So fällt ein Fehler in den Sollwerten der
Gegenprobe hier auf.

Aufruf:  selbsttest.py [--jobs N] [--ordner ORDNER]
         Mit --ordner bleiben die erzeugten Fälle dort liegen (sonst temporär).
"""
import os
import sys
from pathlib import Path

HIER = Path(__file__).resolve().parent
VENV = HIER / ".venv"


def in_umgebung_wechseln():
    if Path(sys.prefix).resolve() == VENV.resolve():
        return
    python = VENV / "bin" / "python"
    if not python.exists():
        sys.stderr.write(f"Die Python-Umgebung fehlt. Erst {HIER / 'einrichten.sh'} ausführen.\n")
        sys.exit(2)
    os.execv(str(python), [str(python), *sys.argv])


if __name__ == "__main__":
    in_umgebung_wechseln()

import argparse  # noqa: E402
import decimal  # noqa: E402
import hashlib  # noqa: E402
import json  # noqa: E402
import math  # noqa: E402
import shutil  # noqa: E402
import struct  # noqa: E402
import subprocess  # noqa: E402
import tempfile  # noqa: E402
import time  # noqa: E402

import numpy as np  # noqa: E402
import scipy  # noqa: E402
from scipy import fft as sfft  # noqa: E402
from scipy import optimize  # noqa: E402
from scipy import signal  # noqa: E402
from scipy.io import wavfile  # noqa: E402

GEGENPROBE = HIER / "gegenprobe.py"
RATEN = (44100, 48000, 96000)
BLOCK = 512


# --------------------------------------------------------------------------------------------
# Protokoll: größter Fehler je Gruppe und Größe
# --------------------------------------------------------------------------------------------


class Protokoll:
    """Sammelt je Gruppe und Größe den größten Fehler.

    Eine Gruppe heißt „Haupt“ oder „Haupt|Teil“ (z. B. „3 Filter|Glocke 48 kHz“). Die kurze
    Tabelle fasst die Teile zusammen, die ausführliche zeigt sie einzeln.
    """

    def __init__(self):
        self.zeilen = {}
        self.pruefungen = {}

    def messen(self, gruppe, groesse, wert, grenze, fall, eigene_grenze=False):
        """Merkt sich den größten Wert einer Größe. Sie besteht, solange kein Wert über der Grenze liegt."""
        wert = float(wert)
        zeile = self.zeilen.setdefault(
            (gruppe, groesse), {"wert": -math.inf, "grenze": grenze, "fall": "", "ok": True, "eigen": eigene_grenze}
        )
        gueltig = math.isfinite(wert)
        if not gueltig or wert > zeile["wert"]:
            zeile["wert"], zeile["fall"] = (wert if gueltig else math.inf), fall
        zeile["ok"] = zeile["ok"] and gueltig and wert <= grenze

    def pruefen(self, gruppe, groesse, bedingung, fall):
        """Eine Ja/Nein-Prüfung. Erlaubt ist kein Verstoß."""
        zeile = self.pruefungen.setdefault((gruppe, groesse), {"anzahl": 0, "verstoesse": 0, "fall": ""})
        zeile["anzahl"] += 1
        if not bedingung:
            zeile["verstoesse"] += 1
            zeile["fall"] = zeile["fall"] or fall

    def bestanden(self):
        return all(z["ok"] for z in self.zeilen.values()) and all(z["verstoesse"] == 0 for z in self.pruefungen.values())

    def ausgeben(self, ausfuehrlich):
        def name(gruppe):
            haupt, _, teil = gruppe.partition("|")
            return f"{haupt}: {teil}" if ausfuehrlich and teil else haupt

        werte = {}
        for (gruppe, groesse), z in self.zeilen.items():
            ziel = werte.setdefault((name(gruppe), groesse), dict(z))
            if z["wert"] > ziel["wert"]:
                ziel["wert"], ziel["fall"] = z["wert"], z["fall"]
            ziel["ok"] = ziel["ok"] and z["ok"]
        zaehler = {}
        for (gruppe, _), z in self.pruefungen.items():
            ziel = zaehler.setdefault(name(gruppe), {"anzahl": 0, "verstoesse": 0})
            ziel["anzahl"] += z["anzahl"]
            ziel["verstoesse"] += z["verstoesse"]

        kopf = ("Gruppe", "Größe", "größter Fehler", "Grenze", "", "Fall mit dem größten Fehler")
        zeilen = []
        for gruppe in sorted({g for g, _ in werte} | set(zaehler)):
            for (g, groesse), z in werte.items():
                if g == gruppe:
                    grenze = f"{z['grenze']:.3g}" + (" *" if z["eigen"] else "")
                    zeilen.append((g, groesse, f"{z['wert']:.3g}", grenze, "ok" if z["ok"] else "FEHLER", z["fall"]))
            if gruppe in zaehler:
                z = zaehler[gruppe]
                text = f"{z['anzahl']} Ja/Nein-Prüfungen"
                zeilen.append((gruppe, text, f"{z['verstoesse']} Verstöße", "0", "ok" if z["verstoesse"] == 0 else "FEHLER", ""))
        breiten = [max(len(k), *(len(z[i]) for z in zeilen)) for i, k in enumerate(kopf)]
        for z in [kopf, tuple("-" * b for b in breiten), *zeilen]:
            print("  ".join(t.ljust(b) for t, b in zip(z, breiten)).rstrip())
        print("  * eigene Grenze des Selbsttests; in docs/messplatz-toleranzen.md steht dazu keine.")
        verletzt = [(g, groesse, z) for (g, groesse), z in self.pruefungen.items() if z["verstoesse"]]
        if verletzt:
            print()
            print("Verletzte Ja/Nein-Prüfungen:")
            for gruppe, groesse, z in verletzt:
                print(f"  {gruppe.replace('|', ': ')}: {groesse} ({z['verstoesse']} von {z['anzahl']}, zuerst {z['fall']})")
        if ausfuehrlich:
            print()
            print("Alle Ja/Nein-Prüfungen:")
            for (gruppe, groesse), z in sorted(self.pruefungen.items()):
                print(f"  {gruppe.replace('|', ': ')}: {groesse}: {z['anzahl'] - z['verstoesse']} von {z['anzahl']} bestanden")


# --------------------------------------------------------------------------------------------
# Dateien schreiben
# --------------------------------------------------------------------------------------------


def wav_schreiben(pfad, links, rechts, fs, extensible=False):
    """Stereo, 32 Bit Gleitkomma. Mit `extensible` als WAVE_FORMAT_EXTENSIBLE, sonst als IEEE float."""
    daten = np.stack([links, rechts], axis=1).astype(np.float32)
    if not extensible:
        wavfile.write(pfad, fs, daten)
        return
    roh = daten.astype("<f4").tobytes()
    untertyp = bytes.fromhex("0300000000001000800000aa00389b71")  # KSDATAFORMAT_SUBTYPE_IEEE_FLOAT
    fmt = struct.pack("<HHIIHHHHI", 0xFFFE, 2, fs, fs * 8, 8, 32, 22, 32, 3) + untertyp
    fact = struct.pack("<I", len(daten))
    rumpf = b"WAVE" + b"fmt " + struct.pack("<I", len(fmt)) + fmt + b"fact" + struct.pack("<I", 4) + fact
    rumpf += b"data" + struct.pack("<I", len(roh)) + roh
    Path(pfad).write_bytes(b"RIFF" + struct.pack("<I", len(rumpf)) + rumpf)


def fall_schreiben(wurzel, name, fs, latenz, plan, soll, stimulus, antwort, antwort_rechts=None, extensible=False, stimulus_rechts=None, kanaele=None):
    """Legt den Ordner eines Falls an. `stimulus` und `antwort` sind Mono-Felder in 32 Bit."""
    ordner = Path(wurzel) / name
    ordner.mkdir(parents=True)
    fall = {
        "schema": 1,
        "name": name,
        "abtastrate": fs,
        "blockgroesse": BLOCK,
        "latenz_gemeldet": latenz,
        "kandidat": {"name": "Selbsttest der Gegenprobe", "spec": "selbsttest", "parameter": []},
        "plan": plan,
    }
    if soll is not None:
        fall["soll"] = soll
    if kanaele is not None:
        fall["kanaele"] = kanaele
    (ordner / "fall.json").write_text(json.dumps(fall, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    wav_schreiben(ordner / "stimulus.wav", stimulus, stimulus if stimulus_rechts is None else stimulus_rechts, fs, extensible)
    wav_schreiben(ordner / "antwort.wav", antwort, antwort if antwort_rechts is None else antwort_rechts, fs, extensible)
    return ordner


# --------------------------------------------------------------------------------------------
# Testsignale nach den Plänen des Verfahrens
# --------------------------------------------------------------------------------------------


def signal_impuls(vorlauf, hoehe, laenge, latenz):
    x = np.zeros(vorlauf + laenge + latenz)
    x[vorlauf] = hoehe
    return {"art": "impuls", "vorlauf": vorlauf, "hoehe": hoehe, "laenge": laenge}, x.astype(np.float32)


def signal_sweep(fs, latenz, dauer_s=2.0, f_start=10.0, amplitude=0.5, nachlauf_s=0.75):
    vorlauf, dauer, blende, nachlauf = 256, int(dauer_s * fs), 480, int(nachlauf_s * fs)
    f_ende = 0.46 * fs
    n = np.arange(dauer)
    oktaven = math.log(f_ende / f_start)
    sweep = amplitude * np.sin(2.0 * np.pi * f_start * (dauer / fs) / oktaven * np.expm1(n / dauer * oktaven))
    rampe = 0.5 * (1.0 - np.cos(np.pi * np.arange(blende) / blende))
    sweep[:blende] *= rampe
    sweep[dauer - blende :] *= rampe[::-1]
    x = np.zeros(vorlauf + dauer + nachlauf + latenz)
    x[vorlauf : vorlauf + dauer] = sweep
    plan = {
        "art": "sweep",
        "vorlauf": vorlauf,
        "dauer": dauer,
        "f_start": f_start,
        "f_ende": f_ende,
        "amplitude": amplitude,
        "blende": blende,
        "nachlauf": nachlauf,
    }
    return plan, x.astype(np.float32)


def signal_ton(fenster, toene, latenz, einschwingen=None, blende=512, luecke=1024):
    """`toene` ist eine Liste (bin, amplitude)."""
    einschwingen = fenster if einschwingen is None else einschwingen
    laenge = einschwingen + fenster
    x = np.zeros(len(toene) * (laenge + luecke) + latenz)
    rampe = 0.5 * (1.0 - np.cos(np.pi * np.arange(blende) / blende))
    segmente = []
    for i, (k0, a) in enumerate(toene):
        start = i * (laenge + luecke)
        n = np.arange(laenge)
        ton = a * np.sin(2.0 * np.pi * ((k0 * n) % fenster) / fenster)
        ton[:blende] *= rampe
        x[start : start + laenge] = ton
        segmente.append({"start": start, "einschwingen": einschwingen, "bin": k0, "amplitude": a, "blende": blende})
    return {"art": "ton", "fenster": fenster, "segmente": segmente}, x.astype(np.float32)


def signal_kennlinie(periode, pegel_db, einschwingen, fenster, latenz):
    laenge = einschwingen + fenster
    x = np.zeros(len(pegel_db) * laenge + latenz)
    segmente = []
    for i, pegel in enumerate(pegel_db):
        a = 10.0 ** (pegel / 20.0)
        start = i * laenge
        n = np.arange(start, start + laenge)
        x[start : start + laenge] = a * np.sin(2.0 * np.pi * (n % periode) / periode)
        segmente.append({"start": start, "einschwingen": einschwingen, "fenster": fenster, "amplitude": a})
    return {"art": "kennlinie", "periode": periode, "segmente": segmente}, x.astype(np.float32)


def signal_sprung(periode, abschnitte, latenz):
    """`abschnitte` ist eine Liste (Pegel in dBFS, Länge in Perioden)."""
    gesamt = sum(perioden for _, perioden in abschnitte) * periode
    x = np.zeros(gesamt + latenz)
    plan = []
    start = 0
    for pegel, perioden in abschnitte:
        a = 10.0 ** (pegel / 20.0)
        laenge = perioden * periode
        n = np.arange(start, start + laenge)
        x[start : start + laenge] = a * np.sin(2.0 * np.pi * (n % periode) / periode)
        plan.append({"start": start, "laenge": laenge, "amplitude": a})
        start += laenge
    return {"art": "sprung", "periode": periode, "abschnitte": plan}, x.astype(np.float32)


# --------------------------------------------------------------------------------------------
# Prüfgeräte im Zeitbereich (64 Bit rechnen, 32 Bit ausgeben)
# --------------------------------------------------------------------------------------------


def verzoegern(x, samples):
    if samples == 0:
        return x.copy()
    return np.concatenate([np.zeros(samples), x[: len(x) - samples]])


def cookbook(geraet, fs):
    art, f0, q, gain = geraet["geraet"], geraet["f0"], geraet["q"], geraet["gain_db"]
    A = 10.0 ** (gain / 40.0)
    w0 = 2.0 * math.pi * f0 / fs
    cw, alpha = math.cos(w0), math.sin(w0) / (2.0 * q)
    if art == "glocke":
        return [1 + alpha * A, -2 * cw, 1 - alpha * A], [1 + alpha / A, -2 * cw, 1 - alpha / A]
    k = 2.0 * math.sqrt(A) * alpha
    if art == "tiefen_shelf":
        b = [A * ((A + 1) - (A - 1) * cw + k), 2 * A * ((A - 1) - (A + 1) * cw), A * ((A + 1) - (A - 1) * cw - k)]
        a = [(A + 1) + (A - 1) * cw + k, -2 * ((A - 1) + (A + 1) * cw), (A + 1) + (A - 1) * cw - k]
        return b, a
    b = [A * ((A + 1) + (A - 1) * cw + k), -2 * A * ((A - 1) + (A + 1) * cw), A * ((A + 1) + (A - 1) * cw - k)]
    a = [(A + 1) - (A - 1) * cw + k, 2 * ((A - 1) - (A + 1) * cw), (A + 1) - (A - 1) * cw - k]
    return b, a


def kennlinie_formel(pegel, schwelle, steigung, knie):
    """Kennlinie aus Abschnitt 4 ohne Aufholung, für Felder."""
    pegel = np.asarray(pegel, dtype=np.float64)
    unten = pegel <= schwelle - knie / 2.0
    oben = pegel >= schwelle + knie / 2.0
    breite = knie if knie > 0.0 else 1.0
    im_knie = pegel + (steigung - 1.0) * (pegel - schwelle + knie / 2.0) ** 2 / (2.0 * breite)
    return np.where(unten, pegel, np.where(oben, schwelle + steigung * (pegel - schwelle), im_knie))


def kompressor(geraet, x, fs):
    """Der Kompressor aus dem Abschnitt „Prüfgeräte“, Sample für Sample."""
    d = geraet["periode"] // 4
    quadrat = x * x + verzoegern(x, d) ** 2
    with np.errstate(divide="ignore"):
        pegel = np.maximum(10.0 * np.log10(quadrat), -200.0)
    soll = (kennlinie_formel(pegel, geraet["schwelle_db"], 1.0 / geraet["ratio"], geraet["knie_db"]) - pegel).tolist()
    a_attack = math.exp(-1.0 / (geraet["attack_s"] * fs))
    a_release = math.exp(-1.0 / (geraet["release_s"] * fs))
    g = 0.0
    verlauf = [0.0] * len(soll)
    for n, c in enumerate(soll):
        alpha = a_attack if c < g else a_release
        g = alpha * g + (1.0 - alpha) * c
        verlauf[n] = g
    return x * 10.0 ** ((np.array(verlauf) + geraet["aufholung_db"]) / 20.0)


def geraet_rechnen(geraet, stimulus, fs, zusatz=0):
    """Antwort des Prüfgeräts auf das Testsignal, danach um `zusatz` Samples verzögert."""
    x = stimulus.astype(np.float64)
    art = geraet["geraet"]
    if art == "durch":
        y = x
    elif art == "verzoegerung":
        y = verzoegern(x, geraet["samples"])
    elif art in ("glocke", "tiefen_shelf", "hoehen_shelf"):
        b, a = cookbook(geraet, fs)
        y = signal.lfilter(np.array(b) / a[0], np.array(a) / a[0], x)
    elif art in ("hochpass", "tiefpass"):
        typ = "highpass" if art == "hochpass" else "lowpass"
        y = signal.sosfilt(signal.butter(geraet["ordnung"], geraet["f0"], btype=typ, fs=fs, output="sos"), x)
    elif art == "kubik":
        y = x - x**3 / 3.0
    elif art == "clip":
        y = np.clip(x, -geraet["schwelle"], geraet["schwelle"])
    elif art == "tanh":
        y = np.tanh(geraet["drive"] * x)
    elif art == "kompressor":
        y = kompressor(geraet, x, fs)
    else:
        raise ValueError(art)
    return verzoegern(y, zusatz).astype(np.float32)


# --------------------------------------------------------------------------------------------
# Theorie
# --------------------------------------------------------------------------------------------


def theorie_filter(geraet, fs, w):
    """H(e^(jω)) über den analogen Prototyp mit s = j·tan(ω/2)/tan(ω0/2); w in rad/Sample."""
    art = geraet["geraet"]
    if art == "durch":
        return np.ones(len(w), dtype=np.complex128)
    s = 1j * np.tan(w / 2.0) / math.tan(math.pi * geraet["f0"] / fs)
    if art in ("hochpass", "tiefpass"):
        n = geraet["ordnung"]
        if art == "hochpass":
            s = 1.0 / s
        h = np.ones(len(w), dtype=np.complex128)
        for k in range(1, n + 1):
            h /= s - np.exp(1j * math.pi * (2 * k + n - 1) / (2 * n))
        return h
    A = 10.0 ** (geraet["gain_db"] / 40.0)
    q = geraet["q"]
    if art == "glocke":
        return (s * s + s * A / q + 1.0) / (s * s + s / (A * q) + 1.0)
    r = math.sqrt(A) / q
    if art == "tiefen_shelf":
        return A * (s * s + r * s + A) / (A * s * s + r * s + 1.0)
    if art == "hoehen_shelf":
        return A * (A * s * s + r * s + 1.0) / (s * s + r * s + A)
    raise ValueError(art)


def theorie_laufzeit(geraet, fs, w):
    """Gruppenlaufzeit in Samples aus der Theorie: −Im(H′/H), Ableitung als Differenzenquotient."""
    delta = 1e-6
    oben, unten, mitte = (theorie_filter(geraet, fs, w + d) for d in (delta, -delta, 0.0))
    return -np.imag((oben - unten) / (2.0 * delta) / mitte)


def theorie_koeffizienten(geraet, a, hoechste):
    """Sinus-Koeffizienten b_m von f(a·sin θ) für m = 0 … hoechste (b_0 = 0)."""
    art = geraet["geraet"]
    b = np.zeros(hoechste + 1)
    if art in ("durch", "verzoegerung"):
        b[1] = a
    elif art == "kubik":
        b[1] = a - a**3 / 4.0
        b[3] = a**3 / 12.0
    elif art == "clip":
        grenze = geraet["schwelle"]
        if a <= grenze:
            b[1] = a
        else:
            t0 = math.asin(grenze / a)
            b[1] = 2.0 * a / math.pi * (t0 + math.sin(t0) * math.cos(t0))
            m = np.arange(3, hoechste + 1, 2, dtype=np.float64)
            b[3::2] = (4.0 / math.pi) * (
                a * (np.sin((m - 1) * t0) / (2 * (m - 1)) - np.sin((m + 1) * t0) / (2 * (m + 1)))
                + grenze * np.cos(m * t0) / m
            )
    elif art == "tanh":
        # b_m = (2/π)·∫₀^π tanh(d·a·sin θ)·sin(mθ) dθ als Sinus-Transformation (DST-I) über die
        # halbe Periode: ein anderer Weg als die FFT über die ganze Periode in gegenprobe.py.
        teile = 1 << 20
        theta = math.pi * np.arange(1, teile) / teile
        b[1:] = sfft.dst(np.tanh(geraet["drive"] * a * np.sin(theta)), type=1)[:hoechste] / teile
        b[2::2] = 0.0  # gerade Ordnungen sind bei einer ungeraden Kennlinie exakt 0
    else:
        raise ValueError(art)
    return b


def theorie_spektrum(geraet, a, k0, m):
    """Sinus-Amplitude mit Vorzeichen je Frequenzpunkt 0 … m/2 nach der Faltungsregel, Ordnungen bis 4m."""
    b = theorie_koeffizienten(geraet, a, 4 * m)
    summe = np.zeros(m // 2 + 1)
    for ordnung in np.nonzero(b)[0]:
        j = (int(ordnung) * k0) % m
        if j > m // 2:
            summe[m - j] -= b[ordnung]
        else:
            summe[j] += b[ordnung]
    summe[0] = 0.0
    summe[m // 2] = 0.0
    return summe


def theorie_kennzahlen(spektrum, k0, m):
    """THD, THD+N und Alias-Summe eines Soll-Spektrums, nach den Regeln aus Abschnitt 3."""
    ober = [h * k0 for h in range(2, m) if h * k0 < m / 2]
    belegt = {0, k0, *ober}
    alias = []
    for ordnung in range(len(ober) + 2, 513):
        j = (ordnung * k0) % m
        j = m - j if j > m // 2 else j
        if j not in belegt:
            belegt.add(j)
            alias.append((ordnung, j))
    grund = abs(spektrum[k0])
    wurzel = lambda punkte: math.sqrt(sum(spektrum[j] ** 2 for j in punkte))  # noqa: E731
    return {
        "ober": ober,
        "alias": alias,
        "thd_db": pegel(wurzel(ober) / grund),
        "thd_n_db": pegel(wurzel([j for j in range(1, m // 2 + 1) if j != k0]) / grund),
        "rest_db": pegel(wurzel([j for j in range(1, m // 2 + 1) if j != k0 and j not in set(ober)]) / grund),
        "alias_db": pegel(wurzel([j for _, j in alias]) / grund),
    }


def pegel(x):
    x = abs(x)
    return max(20.0 * math.log10(x), -400.0) if x > 0.0 else -400.0


def wickel_abstand(a, b):
    """Betrag der Winkeldifferenz in Grad, über den Sprung bei ±180° hinweg."""
    d = (np.asarray(a, dtype=np.float64) - np.asarray(b, dtype=np.float64)) % 360.0
    return np.minimum(d, 360.0 - d)


def raster_genau(n, fs):
    """Das Raster des Frequenzgangs mit 60 Stellen gerechnet (unabhängig von der Gleitkomma-Rechnung)."""
    decimal.getcontext().prec = 60
    wurzel = decimal.Decimal(2) ** (decimal.Decimal(1) / decimal.Decimal(48))
    ks = []
    f = decimal.Decimal(10)
    while f < decimal.Decimal(fs) / 2:
        k = int((f * n / fs + decimal.Decimal("0.5")).to_integral_value(rounding=decimal.ROUND_FLOOR))
        if 1 <= k <= n // 2 - 1 and (not ks or ks[-1] != k):
            ks.append(k)
        f *= wurzel
    return ks


# --------------------------------------------------------------------------------------------
# Prüfungen je Art
# --------------------------------------------------------------------------------------------


def pruefe_frequenzgang(p, t, datei):
    """Frequenzgang gegen die Theorie. `t` beschreibt den Fall (siehe faelle_frequenzgang)."""
    e, name, fs, geraet = datei["ergebnis"], t["name"], t["fs"], t["geraet"]
    gruppe, verfahren = t["gruppe"], e["verfahren"]
    n = e["fft_laenge"]
    ks = np.array(e["bin"], dtype=np.int64)
    f = np.array(e["frequenz_hz"])
    w = 2.0 * np.pi * ks / n
    betrag = np.array(e["betrag_db"])
    phase = np.array(e["phase_grad"])
    hoerbar = (f >= 20.0) & (f <= 20000.0)

    # Raster
    soll_raster = raster_genau(n, fs)
    if verfahren == "impuls":
        p.pruefen("0 Raster", "Frequenzpunkte wie mit 60 Stellen gerechnet", e["bin"] == soll_raster, name)
    else:
        p.pruefen("0 Raster", "Sweep: Punkte sind Teil des Rasters", set(e["bin"]) <= set(soll_raster), name)
        im_hoerbereich = {k for k in soll_raster if 20.0 <= k * fs / n <= 20000.0}
        p.pruefen("0 Raster", "Sweep: alle Punkte im Hörbereich gültig", im_hoerbereich <= set(e["bin"]), name)
    p.pruefen("0 Raster", "frequenz_hz = bin·fs/N", np.array_equal(f, ks * fs / n), name)
    p.pruefen("0 Raster", "latenz_bezug = gemeldete Latenz", e["latenz_bezug"] == t["latenz"], name)

    # Theorie: Gerät, danach die gemeldete Verzögerung; die Phase ist nach Abzug der Latenz gemeint
    # (h_soll). Der Sollwert der Gegenprobe beschreibt dagegen nur das Prüfgerät aus fall.json,
    # ebenfalls nach Abzug der gemeldeten Latenz (h_geraet); das ist nur dann dasselbe, wenn das
    # Gerät seine Latenz nicht selbst mitbringt.
    art = geraet["geraet"]
    if art == "verzoegerung":
        rest = (ks * (t["latenz"] - geraet["samples"])) % n
        h_soll = h_geraet = np.exp(2j * np.pi * rest / n)
        laufzeit_soll = np.full(len(ks), float(geraet["samples"]))
    else:
        h_soll = theorie_filter(geraet, fs, w)
        h_geraet = h_soll * np.exp(2j * np.pi * ((ks * t["latenz"]) % n) / n)
        laufzeit_soll = theorie_laufzeit(geraet, fs, w) + t["latenz"] if art != "durch" else np.full(len(ks), float(t["latenz"]))
    soll_db = 20.0 * np.log10(np.abs(h_soll))
    soll_grad = np.degrees(np.angle(h_soll))
    h_ist = 10.0 ** (betrag / 20.0) * np.exp(1j * np.radians(phase))

    if art == "durch":
        grenze = 1e-9 if verfahren == "impuls" else 1e-6
        p.messen(gruppe, f"{verfahren}: Betrag [dB]", np.max(np.abs(betrag - soll_db)), grenze, name)
        p.messen(gruppe, f"{verfahren}: Phase [°]", np.max(wickel_abstand(phase, soll_grad)), grenze, name)
    elif art == "verzoegerung":
        p.messen(gruppe, f"{verfahren}: Betrag [dB]", np.max(np.abs(betrag)), 1e-9 if verfahren == "impuls" else 1e-6, name)
        was = "Phase nach Abzug von N [°]" if t["latenz"] == geraet["samples"] else "Phase ohne Abzug gegen die Gerade [°]"
        p.messen(gruppe, f"{verfahren}: {was}", np.max(wickel_abstand(phase, soll_grad)[hoerbar]), 1e-6, name)
        p.messen(
            gruppe,
            f"{verfahren}: Gruppenlaufzeit [Samples]",
            np.max(np.abs(np.array(e["gruppenlaufzeit_samples"]) - laufzeit_soll)[hoerbar]),
            1e-6,
            name,
        )
        if verfahren == "impuls":
            p.pruefen(gruppe, "impuls: Spitze der Impulsantwort genau bei N", e["latenz_spitze"] == geraet["samples"], name)
    else:
        durchlass = hoerbar & (soll_db >= -40.0)
        p.messen(gruppe, f"{verfahren}: Betrag [dB]", np.max(np.abs(betrag - soll_db)[durchlass]), 1e-3, name)
        p.messen(gruppe, f"{verfahren}: Phase [°]", np.max(wickel_abstand(phase, soll_grad)[durchlass]), 1e-2, name)
        p.messen(gruppe, f"{verfahren}: |H − H_soll|", np.max(np.abs(h_ist - h_soll)[hoerbar]), 1e-6, name)
        # Beim Sweep wiegt die Rundung der Antwort auf 32 Bit in FFT(n·y) mit dem Sample-Index,
        # die Gruppenlaufzeit rauscht deshalb um etwa 0,01 Samples und mehr, wo der Betrag klein ist.
        wo_gilt, grenze = (durchlass, 1e-2) if verfahren == "impuls" else (hoerbar & (soll_db >= -3.0), 5e-2)
        p.messen(
            gruppe,
            f"{verfahren}: Gruppenlaufzeit [Samples]",
            np.max(np.abs(np.array(e["gruppenlaufzeit_samples"]) - laufzeit_soll)[wo_gilt]),
            grenze,
            name,
            eigene_grenze=True,
        )
    if verfahren == "impuls":
        if art not in ("durch", "verzoegerung"):
            p.messen(gruppe, "impuls: Abklingen [dB]", e["abkling_db"], -140.0, name)
        p.pruefen("0 Raster", "impuls: Impulsantwort hat 2048 Werte", len(e["impulsantwort"]) == 2048, name)
    else:
        leer = e["latenz_spitze"] is None and e["abkling_db"] is None and e["impulsantwort"] == []
        p.pruefen("0 Raster", "sweep: Spitze, Abklingen, Impulsantwort leer", leer, name)
    p.pruefen("0 Raster", "rechts wie links (−400 dBFS)", e["rechts_abweichung_dbfs"] == -400.0, name)

    # Sollwert der Gegenprobe gegen die Theorie hier
    s = datei["soll"]
    gilt = soll_db >= -200.0
    p.pruefen("6 Soll der Gegenprobe", "Filter: Raster wie im Ergebnis", s["frequenz_hz"] == e["frequenz_hz"], name)
    p.messen("6 Soll der Gegenprobe", "Filter: Betrag [dB]", np.max(np.abs(np.array(s["betrag_db"]) - soll_db)[gilt]), 1e-9, name)
    geraet_grad = np.degrees(np.angle(h_geraet))
    p.messen(
        "6 Soll der Gegenprobe", "Filter: Phase [°]", np.max(wickel_abstand(s["phase_grad"], geraet_grad)[gilt]), 1e-9, name
    )


def pruefe_ton(p, t, datei):
    e, name, fs, geraet, gruppe = datei["ergebnis"], t["name"], t["fs"], t["geraet"], t["gruppe"]
    m = e["fenster"]
    art = geraet["geraet"]
    for ton, soll in zip(e["toene"], datei["soll"]["toene"], strict=True):
        k0 = ton["bin"]
        a = 10.0 ** (ton["pegel_ein_dbfs"] / 20.0)
        mit_vorzeichen = theorie_spektrum(geraet, a, k0, m)
        spektrum = np.abs(mit_vorzeichen)
        kenn = theorie_kennzahlen(spektrum, k0, m)
        wo = f"{name}, bin {k0}, a = {a:.3g}"

        # Anteile: Grundton, Obertöne, gelistete Alias-Anteile, Spitzen
        ist = {k0: ton["grundton_dbfs"]}
        ist.update({h["ordnung"] * k0: h["pegel_dbfs"] for h in ton["harmonische"]})
        ist.update({x["bin"]: x["pegel_dbfs"] for x in ton["alias"]})
        ist.update({x["bin"]: x["pegel_dbfs"] for x in ton["spitzen"]})
        for j, pegel_ist in ist.items():
            a_soll = spektrum[j]
            a_ist = 10.0 ** (pegel_ist / 20.0) if pegel_ist > -400.0 else 0.0
            p.messen(gruppe, "Anteile: absoluter Fehler der Amplitude", abs(a_ist - a_soll), 1e-8, wo)
            if a_soll >= 1e-5:
                p.messen(gruppe, "Anteile ≥ −100 dBFS [dB]", abs(pegel_ist - pegel(a_soll)), 1e-3, wo)
            if a_soll < 1e-12:
                p.messen(gruppe, "nicht erwartete Anteile [dBFS]", pegel_ist, -150.0, wo)
        p.pruefen(gruppe, "Liste der Obertöne vollständig", [h["ordnung"] * k0 for h in ton["harmonische"]] == kenn["ober"], wo)
        erwartet = {(o, j) for o, j in kenn["alias"] if spektrum[j] >= 1.2e-8}
        gelistet = {(x["ordnung"], x["bin"]) for x in ton["alias"]}
        p.pruefen(gruppe, "Alias-Liste: alle erwarteten Anteile mit Ordnung und Punkt", erwartet <= gelistet, wo)
        p.pruefen(gruppe, "Alias-Liste: nur Punkte nach der Regel", gelistet <= set(kenn["alias"]), wo)
        if kenn["thd_db"] >= -100.0:
            p.messen(gruppe, "THD [dB]", abs(ton["thd_db"] - kenn["thd_db"]), 1e-3, wo)
        if kenn["thd_n_db"] >= -100.0:
            p.messen(gruppe, "THD+N [dB]", abs(ton["thd_n_db"] - kenn["thd_n_db"]), 1e-2, wo)
        if kenn["alias_db"] >= -100.0:
            p.messen(gruppe, "Alias-Summe [dB]", abs(ton["alias_db"] - kenn["alias_db"]), 1e-2, wo)
        if kenn["rest_db"] >= -100.0:
            p.messen(gruppe, "Rest ohne Grundton und Obertöne [dB]", abs(ton["rest_db"] - kenn["rest_db"]), 1e-2, wo, eigene_grenze=True)
        p.messen(gruppe, "Gleichanteil [dBFS]", ton["dc_dbfs"], -150.0, wo, eigene_grenze=True)
        # Phase: 0°, wo der Sinus-Anteil positiv ist, 180°, wo er negativ ist. Das prüft auch das
        # Vorzeichen der gefalteten Anteile, die auf einen Oberton fallen.
        phasen = {k0: ton["grundton_phase_grad"]}
        phasen.update({h["ordnung"] * k0: h["phase_grad"] for h in ton["harmonische"]})
        for j, phase in phasen.items():
            if spektrum[j] >= 1e-5:
                erwartet_grad = 0.0 if mit_vorzeichen[j] > 0.0 else 180.0
                p.messen(gruppe, "Phase von Grundton und Obertönen ≥ −100 dBFS [°]", float(wickel_abstand(phase, erwartet_grad)), 1e-3, wo, eigene_grenze=True)
        p.pruefen(gruppe, "frequenz_hz, Verstärkung, dBc stimmig", ton_stimmig(ton, fs, m), wo)
        if art == "durch" and a == 1.0:
            p.messen(gruppe, "THD+N des reinen Tons bei 0 dBFS [dB]", ton["thd_n_db"], -150.0, wo)
        elif art == "durch":
            p.messen(gruppe, "THD+N des reinen Tons bei −20/−40/−60 dBFS [dB]", ton["thd_n_db"], -145.0, wo, eigene_grenze=True)

        # Sollwert der Gegenprobe (numerische Fourier-Koeffizienten) gegen die geschlossene Form
        g6 = f"6 Soll der Gegenprobe|{'tanh gegen Sinus-Transformation' if art == 'tanh' else 'gegen geschlossene Formel'}"
        soll_amp = {k0: soll["grundton_dbfs"]}
        soll_amp.update({h["ordnung"] * k0: h["pegel_dbfs"] for h in soll["harmonische"]})
        soll_amp.update({x["bin"]: x["pegel_dbfs"] for x in soll["alias"]})
        for j, pegel_soll in soll_amp.items():
            p.messen(g6, "Verzerrer: Amplitude, absolut", abs(10.0 ** (pegel_soll / 20.0) - spektrum[j]), 1e-12, wo)
        p.pruefen(g6, "Verzerrer: Alias-Liste wie erwartet", erwartet <= {(x["ordnung"], x["bin"]) for x in soll["alias"]}, wo)
        for groesse in ("thd_db", "thd_n_db", "alias_db"):
            if kenn[groesse] >= -100.0:
                p.messen(g6, "Verzerrer: THD, THD+N, Alias-Summe [dB]", abs(soll[groesse] - kenn[groesse]), 1e-6, wo)


def ton_stimmig(ton, fs, m):
    ok = ton["frequenz_hz"] == ton["bin"] * fs / m
    ok = ok and ton["verstaerkung_db"] == ton["grundton_dbfs"] - ton["pegel_ein_dbfs"]
    for h in ton["harmonische"]:
        ok = ok and h["frequenz_hz"] == h["ordnung"] * ton["bin"] * fs / m
        ok = ok and h["pegel_dbc"] == h["pegel_dbfs"] - ton["grundton_dbfs"]
    ok = ok and len(ton["spitzen"]) == 8
    ok = ok and all(a["pegel_dbfs"] >= b["pegel_dbfs"] for a, b in zip(ton["spitzen"], ton["spitzen"][1:]))
    return ok


def pruefe_kennlinie(p, t, datei):
    e, name, geraet, gruppe = datei["ergebnis"], t["name"], t["geraet"], t["gruppe"]
    ein = np.array([x["ein_dbfs"] for x in e["punkte"]])
    aus = np.array([x["aus_dbfs"] for x in e["punkte"]])
    soll = kennlinie_formel(ein, geraet["schwelle_db"], 1.0 / geraet["ratio"], geraet["knie_db"]) + geraet["aufholung_db"]
    p.messen(gruppe, "Punkte der Kennlinie [dB]", np.max(np.abs(aus - soll)), 1e-3, name)
    p.messen(gruppe, "Drift im Messfenster [dB]", max(abs(x["drift_db"]) for x in e["punkte"]), 1e-2, name)
    a = e["anpassung"]
    p.pruefen(gruppe, "Anpassung vorhanden", a is not None, name)
    if a is not None:
        p.messen(gruppe, "Schwelle [dB]", abs(a["schwelle_db"] - geraet["schwelle_db"]), 1e-2, name)
        p.messen(gruppe, "Ratio [%]", 100.0 * abs(a["ratio"] / geraet["ratio"] - 1.0), 0.1, name)
        p.messen(gruppe, "Kniebreite [dB]", abs(a["knie_db"] - geraet["knie_db"]), 5e-2, name)
        p.messen(gruppe, "Aufholverstärkung [dB]", abs(a["aufholung_db"] - geraet["aufholung_db"]), 1e-3, name)
        p.messen(gruppe, "Rest der Anpassung, größter [dB]", a["rest_max_db"], 1e-3, name, eigene_grenze=True)
    p.messen(
        "6 Soll der Gegenprobe", "Kompressor: Kennlinie [dB]", np.max(np.abs(np.array(datei["soll"]["aus_dbfs"]) - soll)), 1e-12, name
    )


def pruefe_sprung(p, t, datei):
    e, name, fs, geraet, gruppe = datei["ergebnis"], t["name"], t["fs"], t["geraet"], t["gruppe"]
    periode = e["periode"]
    traeger = t.get("traeger", False)
    p.pruefen(gruppe, "Verfahren wie erwartet", e["verfahren"] == ("traeger" if traeger else "punktweise"), name)
    p.pruefen(gruppe, "Anzahl Sprünge", len(e["spruenge"]) == len(t["pegel"]) - 1, name)
    minderung = lambda x: float(kennlinie_formel(x, geraet["schwelle_db"], 1.0 / geraet["ratio"], geraet["knie_db"])) - x  # noqa: E731
    for i, (sprung, soll) in enumerate(zip(e["spruenge"], datei["soll"]["spruenge"], strict=True)):
        wo = f"{name}, Sprung {i + 1}"
        c_alt, c_neu = minderung(t["pegel"][i]), minderung(t["pegel"][i + 1])
        g_ende = c_neu + geraet["aufholung_db"]
        p.messen(gruppe, "Endwert nach dem Sprung [dB]", abs(sprung["g_ende_db"] - g_ende), 1e-3, wo)
        p.messen(gruppe, "Startwert vor dem Sprung [dB]", abs(sprung["g_start_db"] - c_alt - geraet["aufholung_db"]), 1e-3, wo)
        p.messen("6 Soll der Gegenprobe", "Kompressor: Endwert [dB]", abs(soll["g_ende_db"] - g_ende), 1e-12, wo)
        if abs(c_neu - c_alt) < 0.1:
            leer = all(sprung[k] is None for k in ("t63_s", "t10_90_s", "tau_s", "tau_r2"))
            p.pruefen(gruppe, "kein Sprung der Verstärkung: Zeiten leer", leer, wo)
            continue
        tau = geraet["attack_s"] if c_neu < c_alt else geraet["release_s"]
        p.pruefen("6 Soll der Gegenprobe", "Kompressor: Zeitkonstante Attack/Release", soll["tau_s"] == tau, wo)
        if any(sprung[k] is None for k in ("t63_s", "t10_90_s", "tau_s", "tau_r2")):
            p.pruefen(gruppe, "Zeiten vorhanden", False, wo)
            continue
        spiel = (periode / 4 + 2) / fs + 0.01 * tau
        if traeger:
            # Der Träger-Verlauf mittelt über eine Periode und hat Stützstellen nur alle P/4. Die
            # Zeit bis 63 % wird nur geprüft, wo der Pegel steigt: Fällt er, enthält das erste
            # Fenster nach dem Sprung wegen des nicht gemeldeten Versatzes noch drei laute Samples
            # des alten Abschnitts, und die erste Stützstelle liegt weit daneben.
            p.messen(gruppe, "Zeitkonstante [%]", 100.0 * abs(sprung["tau_s"] / tau - 1.0), 2.0, wo, eigene_grenze=True)
            if t["pegel"][i + 1] > t["pegel"][i]:
                p.messen(gruppe, "Zeit bis 63 %, Pegel steigt [Anteil der Grenze]", abs(sprung["t63_s"] - tau) / (spiel + periode / fs), 1.0, wo, eigene_grenze=True)
        else:
            p.messen(gruppe, "Zeitkonstante [%]", 100.0 * abs(sprung["tau_s"] / tau - 1.0), 0.1, wo)
            p.messen(gruppe, "Zeit bis 63 % [Anteil der Grenze]", abs(sprung["t63_s"] - tau) / spiel, 1.0, wo)
            p.messen(gruppe, "Zeit 10–90 % [Anteil der Grenze]", abs(sprung["t10_90_s"] - tau * math.log(9.0)) / spiel, 1.0, wo, eigene_grenze=True)
            p.messen(gruppe, "1 − R² der Geraden", 1.0 - sprung["tau_r2"], 1e-6, wo, eigene_grenze=True)
            p.messen(gruppe, "Überschwingen [dB]", sprung["ueberschwingen_db"], 1e-3, wo, eigene_grenze=True)
    zeit = np.array(e["verlauf"]["zeit_s"])
    p.pruefen(gruppe, "Träger-Verlauf: Zeit steigt, Schritt P/4", bool(np.all(np.diff(zeit) > 0)) and len(zeit) == len(e["verlauf"]["verstaerkung_db"]), name)


def pruefe_abklingen(p, t, datei):
    """Impulsantwort, die im Fenster noch klingt: abkling_db und Spitze gegen die eigene Rechnung."""
    e, name = datei["ergebnis"], t["name"]
    h = t["h"]
    laenge = len(h)
    schluss = laenge // 10
    erwartet = 10.0 * math.log10(float(np.sum(h[laenge - schluss :] ** 2)) / float(np.sum(h**2)))
    p.messen("0 Aufbau", "Abklingen einer noch klingenden Antwort [dB]", abs(e["abkling_db"] - erwartet), 1e-9, name, eigene_grenze=True)
    p.pruefen("0 Aufbau", "Abklingen: Fall klingt wirklich noch (> −140 dB)", erwartet > -140.0, name)
    p.pruefen("0 Aufbau", "Spitze der Impulsantwort", e["latenz_spitze"] == int(np.argmax(np.abs(h))), name)
    p.pruefen("0 Aufbau", "impulsantwort = erste 2048 Werte", np.array_equal(np.array(e["impulsantwort"]), h[:2048]), name)


def pruefe_kennlinie_durch(p, t, datei):
    """Kennlinie ohne Kompression: Punkte auf der Geraden, keine Anpassung, kein Sollwert."""
    e, name = datei["ergebnis"], t["name"]
    fehler = max(abs(x["aus_dbfs"] - x["ein_dbfs"]) for x in e["punkte"])
    p.messen("1 Durchleitung", "Kennlinie: Ausgang gegen Eingang [dB]", fehler, 1e-6, name, eigene_grenze=True)
    p.pruefen("0 Aufbau", "Kennlinie ohne Kompression: anpassung ist null", e["anpassung"] is None, name)
    p.pruefen("0 Aufbau", "Paarung ohne Sollwert: soll ist null", "soll" in datei and datei["soll"] is None, name)


def pruefe_kunst_sprung(p, t, datei):
    """Vorgegebener Verlauf der Verstärkung mit Überschwingen: Kennzahlen gegen die Formel."""
    e, name, gruppe = datei["ergebnis"], t["name"], "5 Zeitverhalten, vorgegebener Verlauf"
    p.pruefen(gruppe, "Verfahren punktweise, zwei Sprünge, kein soll", e["verfahren"] == "punktweise" and len(e["spruenge"]) == 2 and "soll" not in datei, name)
    for sprung, (start, ende) in zip(e["spruenge"], t["stufen"]):
        wo = f"{name}, {start:g} → {ende:g} dB"
        erw = t["erwartet"]
        p.messen(gruppe, "Start- und Endwert [dB]", max(abs(sprung["g_start_db"] - start), abs(sprung["g_ende_db"] - ende)), 1e-5, wo, eigene_grenze=True)
        p.messen(gruppe, "Zeit bis 63 % [Samples]", abs(sprung["t63_s"] - erw["t63"]) * t["fs"], 2.0, wo, eigene_grenze=True)
        p.messen(gruppe, "Zeit 10–90 % [Samples]", abs(sprung["t10_90_s"] - erw["t10_90"]) * t["fs"], 2.0, wo, eigene_grenze=True)
        p.messen(gruppe, "Überschwingen [dB]", abs(sprung["ueberschwingen_db"] - erw["ueber"]), 1e-3, wo, eigene_grenze=True)
    p.pruefen(gruppe, "zeit_s, von_dbfs, nach_dbfs", sprung_stimmig(e, t), name)


def sprung_stimmig(e, t):
    ok = True
    for sprung, grenze, (von, nach) in zip(e["spruenge"], t["grenzen"], t["pegel_paare"]):
        ok = ok and sprung["zeit_s"] == grenze / t["fs"]
        ok = ok and abs(sprung["von_dbfs"] - von) < 1e-9 and abs(sprung["nach_dbfs"] - nach) < 1e-9
    return ok


# --------------------------------------------------------------------------------------------
# Die Fälle
# --------------------------------------------------------------------------------------------


def khz(fs):
    return f"{fs / 1000:g}k".replace(".", "_")


def faelle_frequenzgang(wurzel):
    faelle = []

    def anlegen(gruppe, name, fs, geraet, verfahren, latenz=0, zusatz=None, laenge=65536, extensible=False):
        if verfahren == "impuls":
            plan, x = signal_impuls(64, 0.5, laenge, latenz)
        else:
            plan, x = signal_sweep(fs, latenz)
        # Ein Gerät, das Latenz meldet, verzögert auch um so viel (außer der Verzögerung selbst).
        zusatz = (latenz if geraet["geraet"] != "verzoegerung" else 0) if zusatz is None else zusatz
        y = geraet_rechnen(geraet, x, fs, zusatz)
        fall_schreiben(wurzel, name, fs, latenz, plan, geraet, x, y, extensible=extensible)
        faelle.append({"name": name, "gruppe": gruppe, "fs": fs, "geraet": geraet, "latenz": latenz, "pruefung": pruefe_frequenzgang})

    for fs in RATEN:
        r = khz(fs)
        for verfahren in ("impuls", "sweep"):
            anlegen("1 Durchleitung", f"durch_{verfahren}_{r}", fs, {"geraet": "durch"}, verfahren, extensible=fs == 48000)
            for n in (1, 64, 1000, 4097):
                if verfahren == "sweep" and n not in (64, 4097):
                    continue
                geraet = {"geraet": "verzoegerung", "samples": n}
                # einmal mit gemeldeter Latenz N, einmal ohne (Phase ist dann die Gerade)
                anlegen("2 Verzögerung", f"verz{n}_gemeldet_{verfahren}_{r}", fs, geraet, verfahren, latenz=n, laenge=8192)
                anlegen("2 Verzögerung", f"verz{n}_ungemeldet_{verfahren}_{r}", fs, geraet, verfahren, latenz=0, laenge=8192)
            filter_ = [
                ("Glocke", "glocke", {"geraet": "glocke", "f0": 1000.0, "q": 4.0, "gain_db": 12.0}),
                ("Glocke", "glocke_ab", {"geraet": "glocke", "f0": 3200.0, "q": 0.7, "gain_db": -9.0}),
                ("Tiefen-Shelf", "tshelf", {"geraet": "tiefen_shelf", "f0": 150.0, "q": 0.7071, "gain_db": 6.0}),
                ("Höhen-Shelf", "hshelf", {"geraet": "hoehen_shelf", "f0": 6000.0, "q": 0.9, "gain_db": -7.5}),
            ]
            for ordnung in (1, 2, 4, 8):
                filter_.append(("Hochpass", f"hp{ordnung}", {"geraet": "hochpass", "f0": 80.0, "ordnung": ordnung}))
                filter_.append(("Tiefpass", f"tp{ordnung}", {"geraet": "tiefpass", "f0": 2500.0, "ordnung": ordnung}))
            for gruppe, kurz, geraet in filter_:
                anlegen(f"3 Filter|{gruppe} {fs / 1000:g} kHz", f"{kurz}_{verfahren}_{r}", fs, geraet, verfahren, laenge=131072 if fs > 50000 else 65536)
        # Filter mit gemeldeter Latenz: Die Phase muss dieselbe sein wie ohne.
        glocke = {"geraet": "glocke", "f0": 1000.0, "q": 4.0, "gain_db": 12.0}
        for verfahren in ("impuls", "sweep"):
            anlegen(f"3 Filter|Glocke {fs / 1000:g} kHz", f"glocke_latenz_{verfahren}_{r}", fs, glocke, verfahren, latenz=333)

    # Sehr schmale Glocke in einem kurzen Fenster: Die Antwort klingt am Ende noch.
    geraet = {"geraet": "glocke", "f0": 60.0, "q": 40.0, "gain_db": 18.0}
    plan, x = signal_impuls(64, 0.5, 4096, 0)
    y = geraet_rechnen(geraet, x, 48000)
    fall_schreiben(wurzel, "glocke_klingt_48k", 48000, 0, plan, geraet, x, y)
    h = y[64 : 64 + 4096].astype(np.float64) / 0.5
    faelle.append({"name": "glocke_klingt_48k", "h": h, "pruefung": pruefe_abklingen})
    return faelle


def faelle_ton(wurzel):
    faelle = []
    fenster = 32768

    def ungerade(x):
        k = int(round(x))
        return k if k % 2 == 1 else k + 1

    def anlegen(gruppe, name, fs, geraet, toene, latenz=0):
        plan, x = signal_ton(fenster, toene, latenz)
        y = geraet_rechnen(geraet, x, fs, latenz)
        fall_schreiben(wurzel, name, fs, latenz, plan, geraet, x, y)
        faelle.append({"name": name, "gruppe": gruppe, "fs": fs, "geraet": geraet, "latenz": latenz, "pruefung": pruefe_ton})

    for fs in RATEN:
        r = khz(fs)
        bins = [ungerade(f * fenster / fs) for f in (100.0, 1000.0, 5000.0, 10000.0)]
        toene = [(k0, a) for k0 in bins for a in (1.0, 0.7, 0.1)]
        anlegen("4 Verzerrer|Kubik", f"kubik_{r}", fs, {"geraet": "kubik"}, toene)
        anlegen("4 Verzerrer|Clip", f"clip_{r}", fs, {"geraet": "clip", "schwelle": 0.5}, toene + [(bins[1], 0.5), (bins[3], 0.5)])
        anlegen("4 Verzerrer|Tanh", f"tanh4_{r}", fs, {"geraet": "tanh", "drive": 4.0}, toene)
        anlegen("4 Verzerrer|Tanh", f"tanh1_{r}", fs, {"geraet": "tanh", "drive": 1.0}, toene)
        k997 = ungerade(997.0 * fenster / fs)
        anlegen("1 Durchleitung", f"durch_ton_{r}", fs, {"geraet": "durch"}, [(k997, a) for a in (1.0, 0.1, 0.01, 0.001)])
    # mit gemeldeter Latenz: Das Fenster muss um L verschoben sein
    bins = [ungerade(f * fenster / 48000) for f in (1000.0, 10000.0)]
    anlegen("4 Verzerrer|Kubik", "kubik_latenz_48k", 48000, {"geraet": "kubik"}, [(k0, 1.0) for k0 in bins], latenz=37)
    anlegen("4 Verzerrer|Tanh", "tanh4_latenz_48k", 48000, {"geraet": "tanh", "drive": 4.0}, [(k0, 0.7) for k0 in bins], latenz=4097)
    return faelle


def komp(fs, schwelle, ratio, knie, aufholung, attack=0.005, release=0.05):
    return {
        "geraet": "kompressor",
        "schwelle_db": schwelle,
        "ratio": ratio,
        "knie_db": knie,
        "attack_s": attack,
        "release_s": release,
        "aufholung_db": aufholung,
        "periode": {44100: 44, 48000: 48, 96000: 96}[fs],
    }


def faelle_kompressor(wurzel):
    faelle = []
    pegel_db = [-60.0 + 0.5 * i for i in range(121)]

    def kennlinie(name, geraet, fs, latenz=0):
        periode = geraet["periode"]
        plan, x = signal_kennlinie(periode, pegel_db, 100 * periode, 20 * periode, latenz)
        y = geraet_rechnen(geraet, x, fs, latenz)
        fall_schreiben(wurzel, name, fs, latenz, plan, geraet, x, y)
        faelle.append({"name": name, "gruppe": "5 Kompressor Kennlinie", "fs": fs, "geraet": geraet, "pruefung": pruefe_kennlinie})

    kennlinie("komp_kl_r4_knie6_48k", komp(48000, -20.0, 4.0, 6.0, 0.0), 48000)
    kennlinie("komp_kl_r2_knie12_44_1k", komp(44100, -18.0, 2.0, 12.0, 3.0), 44100)
    kennlinie("komp_kl_r8_hart_48k", komp(48000, -24.0, 8.0, 0.0, 6.0), 48000)
    kennlinie("komp_kl_r8_hart_zwischen_48k", komp(48000, -20.25, 8.0, 0.0, 0.0), 48000)
    kennlinie("komp_kl_r20_knie4_96k", komp(96000, -30.0, 20.0, 4.0, 0.0), 96000)
    kennlinie("komp_kl_r20_hart_44_1k", komp(44100, -30.0, 20.0, 0.0, 2.0), 44100)
    kennlinie("komp_kl_r1000_hart_48k", komp(48000, -12.0, 1000.0, 0.0, 0.0), 48000)
    kennlinie("komp_kl_r1_5_knie2_96k", komp(96000, -35.3, 1.5, 2.0, -1.5), 96000)
    kennlinie("komp_kl_r4_knie6_latenz_48k", komp(48000, -20.0, 4.0, 6.0, 0.0), 48000, latenz=17)

    # Pegel in dBFS und Länge in Perioden. Attack 5 ms sind 5 Perioden, Release 50 ms sind 50.
    folge = [(-40.0, 100), (-5.0, 150), (-40.0, 1000), (-15.0, 150), (-5.0, 150), (-15.0, 1000), (-40.0, 1000), (-50.0, 100)]

    def sprung(name, geraet, fs, latenz=0, versatz=0):
        periode = geraet["periode"]
        plan, x = signal_sprung(periode, folge, latenz)
        y = geraet_rechnen(geraet, x, fs, latenz + versatz)
        fall_schreiben(wurzel, name, fs, latenz, plan, geraet, x, y)
        faelle.append(
            {
                "name": name,
                "gruppe": "5 Kompressor Sprung" + (", Träger-Verlauf" if versatz else ""),
                "fs": fs,
                "geraet": geraet,
                "pegel": [pegel for pegel, _ in folge],
                "traeger": versatz != 0,
                "pruefung": pruefe_sprung,
            }
        )

    sprung("komp_sp_r4_knie6_48k", komp(48000, -20.0, 4.0, 6.0, 0.0), 48000)
    sprung("komp_sp_r2_knie12_44_1k", komp(44100, -18.0, 2.0, 12.0, 3.0), 44100)
    sprung("komp_sp_r20_hart_96k", komp(96000, -30.0, 20.0, 0.0, 2.0), 96000)
    sprung("komp_sp_r8_hart_48k", komp(48000, -24.0, 8.0, 0.0, 6.0, attack=0.01, release=0.04), 48000)
    sprung("komp_sp_r4_knie6_latenz_48k", komp(48000, -20.0, 4.0, 6.0, 0.0), 48000, latenz=17)
    # Antwort um drei Samples versetzt, ohne dass Latenz gemeldet ist: Die Phase dreht, punktweise
    # geht nicht mehr, die Kennzahlen müssen aus dem Träger-Verlauf kommen.
    sprung("komp_sp_r4_knie6_versetzt_48k", komp(48000, -20.0, 4.0, 6.0, 0.0), 48000, versatz=3)

    # Kennlinie ohne Kompression
    plan, x = signal_kennlinie(48, [-40.0 + 2.0 * i for i in range(21)], 96, 192, 0)
    fall_schreiben(wurzel, "durch_kennlinie_48k", 48000, 0, plan, {"geraet": "durch"}, x, x)
    faelle.append({"name": "durch_kennlinie_48k", "pruefung": pruefe_kennlinie_durch})

    # Vorgegebener Verlauf der Verstärkung: schwingt gedämpft auf den Endwert ein und über ihn
    # hinaus, p(t) = 1 − e^(−t/τ)·cos(2πt/T). Einmal 0 → −6 dB, einmal −6 → 0 dB.
    fs, periode, tau, schwingung = 48000, 48, 0.02, 0.025
    plan, x = signal_sprung(periode, [(-12.0, 200), (-6.0, 400), (-12.0, 400)], 0)
    fortschritt = lambda zeit: 1.0 - np.exp(-zeit / tau) * np.cos(2.0 * np.pi * zeit / schwingung)  # noqa: E731
    g = np.zeros(len(x))
    grenzen = [a["start"] for a in plan["abschnitte"][1:]]
    stufen = [(0.0, -6.0), (-6.0, 0.0)]
    for grenze, (start, ende) in zip(grenzen, stufen):
        n = np.arange(grenze, grenze + 400 * periode)
        g[n] = start + (ende - start) * fortschritt((n - grenze) / fs)
    y = (x.astype(np.float64) * 10.0 ** (g / 20.0)).astype(np.float32)
    fall_schreiben(wurzel, "kunst_ueberschwingen_48k", fs, 0, plan, None, x, y)
    zeit_fuer = lambda schwelle: optimize.brentq(lambda z: fortschritt(z) - schwelle, 0.0, schwingung / 4.0, xtol=1e-15)  # noqa: E731
    dicht = np.arange(0, 400 * periode) / fs
    faelle.append(
        {
            "name": "kunst_ueberschwingen_48k",
            "fs": fs,
            "stufen": stufen,
            "grenzen": grenzen,
            "pegel_paare": [(-12.0, -6.0), (-6.0, -12.0)],
            "erwartet": {
                "t63": zeit_fuer(1.0 - 1.0 / math.e),
                "t10_90": zeit_fuer(0.9) - zeit_fuer(0.1),
                "ueber": 6.0 * float(np.max(fortschritt(dicht) - 1.0)),
            },
            "pruefung": pruefe_kunst_sprung,
        }
    )
    return faelle


# --------------------------------------------------------------------------------------------
# Lauf
# --------------------------------------------------------------------------------------------


# --------------------------------------------------------------------------------------------
# Messarten 8 bis 14 (Auftrag 0291): Fälle mit bekannter Antwort, ohne den Messplatz erzeugt
# --------------------------------------------------------------------------------------------

NEU = "8 Neue Messarten"


def ton_1k(fs, pegel_dauer):
    """1 kHz, beide Kanäle, Phase durchgehend: je (Pegel in dBFS, Dauer in s) ein Abschnitt."""
    amplitude = np.concatenate([np.full(round(d * fs), 10.0 ** (p / 20.0)) for p, d in pegel_dauer])
    n = np.arange(len(amplitude))
    return (amplitude * np.sin(2.0 * np.pi * 1000.0 * n / fs)).astype(np.float32)


def quelle_sinus(pegel_dauer, fs):
    return {"form": "sinus", "vorlauf": 0, "zaehler": 1, "nenner": fs // 1000 if fs % 1000 == 0 else 441, "phase_grad": 0.0, "blende": 0, "abschnitte": [{"laenge": round(d * fs), "amplitude_l": 10.0 ** (p / 20.0), "amplitude_r": 10.0 ** (p / 20.0)} for p, d in pegel_dauer], "nachlauf": 0}


def faelle_neu(wurzel):
    faelle = []

    def dazu(name, pruefung, **mehr):
        faelle.append({"name": name, "pruefung": pruefung, **mehr})

    # Lautheit: EBU Tech 3341 Fall 1 (verkürzt) bei drei Abtastraten, relatives Tor, Lautheitsbereich
    def laut(name, fs, pegel_dauer, i_soll=None, lra_soll=None, ziel=None):
        x = ton_1k(fs, pegel_dauer)
        plan = {"art": "lautheit", "quelle": quelle_sinus(pegel_dauer, fs)}
        if ziel is not None:
            plan["ziel"] = ziel
        fall_schreiben(wurzel, name, fs, 0, plan, None, x, x)

        def pruefung(p, t, datei):
            e = datei["ergebnis"]
            for seite in ("ein", "aus"):
                if i_soll is not None:
                    p.messen(NEU, "Lautheit: integriert gegen EBU Tech 3341 [LU]", abs(e[seite]["integriert_lufs"] - i_soll), 0.1, t["name"])
                if lra_soll is not None:
                    p.messen(NEU, "Lautheit: LRA gegen EBU Tech 3342 [LU]", abs(e[seite]["lra_lu"] - lra_soll), 1.0, t["name"])
            if len(pegel_dauer) == 1:
                p.messen(NEU, "Lautheit: M und S gegen EBU Tech 3341 [LU]", max(abs(e["aus"]["momentan_max_lufs"] - i_soll), abs(e["aus"]["kurzzeit_max_lufs"] - i_soll)), 0.1, t["name"])
                p.messen(NEU, "Lautheit: True Peak eines 1-kHz-Tons [dB]", abs(e["aus"]["true_peak_dbtp"] - pegel_dauer[0][0]), 0.05, t["name"], True)
            if ziel is not None:
                u = e["urteil"]
                p.pruefen(NEU, "Lautheit: Urteil zum Ziel", u["eingehalten"] is False and u["true_peak_ok"] is True and abs(u["lautheit_abstand_lu"] + 9.0) < 0.1, t["name"])

        dazu(name, pruefung)

    for fs in (44100, 48000, 96000):
        laut(f"laut_ebu1_{khz(fs)}", fs, [(-23.0, 6.0)], i_soll=-23.0)
    laut("laut_ebu2_48k", 48000, [(-33.0, 6.0)], i_soll=-33.0)
    laut("laut_tor_48k", 48000, [(-36.0, 2.0), (-23.0, 24.0), (-36.0, 2.0)], i_soll=-23.0)
    laut("laut_lra_48k", 48000, [(-20.0, 10.0), (-30.0, 10.0)], lra_soll=10.0)
    laut("laut_ziel_48k", 48000, [(-23.0, 4.0)], i_soll=-23.0, ziel={"lufs": -14.0, "toleranz_lu": 1.0, "deckel_dbtp": -1.0})

    # True Peak: Sinus fs/4 mit 45° (Samples 3,01 dB unter der Amplitude), fs/6 mit 60°, Wechselfolge
    def sinus_spitze(name, fs, teiler, phase, a):
        n = np.arange(round(0.3 * fs))
        blende = np.minimum(1.0, np.minimum(n, n[::-1]) / (0.01 * fs))
        ton = a * 0.5 * (1.0 - np.cos(np.pi * blende)) * np.sin(2.0 * np.pi * (n % teiler) / teiler + math.radians(phase))
        x = np.concatenate([np.zeros(fs // 10), ton, np.zeros(fs // 10)]).astype(np.float32)
        fall_schreiben(wurzel, name, fs, 0, {"art": "spitzen", "quelle": {"form": "datei", "name": "selbsttest", "laenge": len(x), "sha256": ""}, "deckel_dbtp": -3.0}, {"geraet": "durch"}, x, x)
        raster = max(abs(math.sin(2.0 * math.pi * r / teiler + math.radians(phase))) for r in range(teiler))

        def pruefung(p, t, datei):
            e = datei["ergebnis"]["aus_gesamt"]
            p.messen(NEU, "True Peak: Sample-Spitze eines Sinus [dB]", abs(e["sample_dbfs"] - pegel(a * raster)), 1e-4, t["name"], True)
            p.messen(NEU, "True Peak: genauer Wert gegen die Amplitude [dB]", abs(e["genau_dbtp"] - pegel(a)), 1e-3, t["name"])
            p.messen(NEU, "True Peak: Suche über die FFT gegen die Amplitude [dB]", abs(datei["soll"]["aus_genau_dbtp"] - pegel(a)), 1e-3, t["name"])
            p.pruefen(NEU, "True Peak: BS.1770 in der Toleranz aus EBU Tech 3341", pegel(a) - 0.4 <= e["true_peak_dbtp"] <= pegel(a) + 0.2, t["name"])
            p.pruefen(NEU, "True Peak: keine Stelle über dem Deckel −3 dBTP", datei["ergebnis"]["ueber"]["anzahl"] == 0, t["name"])

        dazu(name, pruefung)

    for fs in (44100, 48000, 96000):
        sinus_spitze(f"spitze_fs4_45_{khz(fs)}", fs, 4, 45.0, 0.5)
    sinus_spitze("spitze_fs6_60_48k", 48000, 6, 60.0, 0.5)
    sinus_spitze("spitze_fs8_67_48k", 48000, 8, 67.5, 0.5)

    halb, a = 8, 0.25
    folge = np.array([a if (i % 2 == 0) == (i < halb) else -a for i in range(2 * halb)])
    x = np.concatenate([np.zeros(300), folge, np.zeros(300)]).astype(np.float32)
    fall_schreiben(wurzel, "spitze_wechsel", 48000, 0, {"art": "spitzen", "quelle": {"form": "wechsel", "vorlauf": 300, "halb": halb, "amplitude": a, "nachlauf": 300}, "deckel_dbtp": -12.5}, None, x, x)
    wechsel_soll = 4.0 * a / math.pi * sum(1.0 / (2 * k + 1) for k in range(halb))

    def pruefe_wechsel(p, t, datei):
        e = datei["ergebnis"]
        p.messen(NEU, "True Peak: Wechselfolge gegen die Formel [dB]", abs(e["aus_gesamt"]["genau_dbtp"] - pegel(wechsel_soll)), 1e-6, t["name"], True)
        p.messen(NEU, "True Peak: Lage der Spitze der Wechselfolge [Samples]", abs(e["aus"][0]["genau_lage_s"] * 48000 - 307.5), 1e-3, t["name"], True)
        p.pruefen(NEU, "True Peak: je Kanal eine Stelle über dem Deckel", e["ueber"]["anzahl"] == 2, t["name"])

    dazu("spitze_wechsel", pruefe_wechsel)

    # Band: Messton mit vorgegebener Verstärkung, die exponentiell (in dB) auf ihren Endwert läuft
    fs, periode, w = 48000, 48, 48
    laengen = [9600, 14400, 48000]
    ziele, taus = [0.0, -12.0, 0.0], [None, 0.01, 0.1]
    g = np.zeros(sum(laengen))
    start, davor = 0, 0.0
    for laenge, ziel, tau in zip(laengen, ziele, taus):
        if tau is not None:
            g[start : start + laenge] = ziel + (davor - ziel) * np.exp(-np.arange(laenge) / (tau * fs))
        davor = g[start + laenge - 1]
        start += laenge
    n = np.arange(len(g))
    x = (0.1 * np.sin(2.0 * np.pi * (n % periode) / periode)).astype(np.float32)
    y = (x.astype(np.float64) * 10.0 ** (g / 20.0)).astype(np.float32)
    starts = np.concatenate([[0], np.cumsum(laengen)[:-1]])
    plan = {"art": "band", "periode": periode, "amplitude": 0.1, "ausloeser": {"periode": periode, "ziel": "sidechain", "kanal": "beide"}, "fenster": w, "abschnitte": [{"start": int(s0), "laenge": int(l), "amplitude": am} for s0, l, am in zip(starts, laengen, (0.003, 0.3, 0.003))]}
    fall_schreiben(wurzel, "band_exponentiell", fs, 0, plan, None, x, y)

    def pruefe_band(p, t, datei):
        e = datei["ergebnis"]
        p.pruefen(NEU, "Band: Verfahren Demodulation, zwei Sprünge", e["verfahren"] == "demodulation" and len(e["spruenge"]) == 2, t["name"])
        for sprung, ziel, tau in zip(e["spruenge"], ziele[1:], taus[1:]):
            p.messen(NEU, "Band: Endwert der Verstärkung [dB]", abs(sprung["g_ende_db"] - ziel), 1e-3, t["name"])
            p.messen(NEU, "Band: Zeitkonstante, relativ", abs(sprung["tau_s"] / tau - 1.0), 5e-3, t["name"])
            p.messen(NEU, "Band: Zeit bis 63 % gegen die Zeitkonstante, in Fenstern", abs(sprung["t63_s"] - tau) * fs / w, 0.5 + 0.01 * tau * fs / w + 2.0 / w, t["name"])
        p.pruefen(NEU, "Band: Pegel des Auslösers je Sprung", abs(e["spruenge"][0]["nach_dbfs"] - pegel(0.3)) < 1e-9 and abs(e["spruenge"][1]["nach_dbfs"] - pegel(0.003)) < 1e-9, t["name"])

    dazu("band_exponentiell", pruefe_band)

    # Vor-Echo: symmetrisches FIR, Energie vor der Spitze (E − h_mitte²)/2
    halb = 200
    tt = np.arange(2 * halb + 1) - halb
    h = 0.5 * (1.0 + np.cos(np.pi * tt / (halb + 1.0))) * np.sinc(2.0 * 0.02 * tt)
    h /= np.sum(h)
    vorlauf, laenge, hoehe = 64, 4800, 0.25
    x = np.zeros(vorlauf + laenge + halb, dtype=np.float32)
    x[vorlauf] = hoehe
    y = np.zeros(len(x))
    y[vorlauf : vorlauf + len(h)] = hoehe * h
    fall_schreiben(wurzel, "vorecho_symmetrisch", 48000, halb, {"art": "vorecho", "vorlauf": vorlauf, "hoehe": hoehe, "laenge": laenge}, None, x, y.astype(np.float32))
    energie = float(np.sum(h**2))
    vor_soll = 10.0 * math.log10((energie - h[halb] ** 2) / 2.0 / energie)

    def pruefe_vorecho(p, t, datei):
        e = datei["ergebnis"]
        p.pruefen(NEU, "Vor-Echo: Spitze in der Mitte des Filters", e["spitze"] == halb and e["latenz_bezug"] == halb, t["name"])
        p.messen(NEU, "Vor-Echo: Energie vor der Spitze gegen (E − h²)/2 [dB]", max(abs(e["breit"]["vor_energie_db"] - vor_soll), abs(e["breit"]["nach_energie_db"] - vor_soll), abs(e["vor_latenz_energie_db"] - vor_soll)), 1e-5, t["name"])
        p.pruefen(NEU, "Vor-Echo: Vor- und Nachschwingen gleich lang", e["breit"]["vor_s"] == e["breit"]["nach_s"] and e["breit"]["vor_s"][2] > 0.0, t["name"])
        p.pruefen(NEU, "Vor-Echo: Bänder mit Signal, Spitze in der Mitte", len(e["baender"]) > 0 and all(b["spitze_versatz"] == 0 for b in e["baender"] if b["mitte_hz"] <= 1000.0), t["name"])

    dazu("vorecho_symmetrisch", pruefe_vorecho)

    # Zweiton durch x − x³/3: Produkte dritter Ordnung, zum Teil gefaltet
    m, ka, kb, a = 4096, 1536, 1621, 0.5
    n = np.arange(2 * m)
    x = (a * np.sin(2.0 * np.pi * ((ka * n) % m) / m) + a * np.sin(2.0 * np.pi * ((kb * n) % m) / m)).astype(np.float32)
    y = (x.astype(np.float64) - x.astype(np.float64) ** 3 / 3.0).astype(np.float32)
    fall_schreiben(wurzel, "zweiton_kubik", 48000, 0, {"art": "zweiton", "fenster": m, "einschwingen": m, "blende": 0, "bin_a": ka, "bin_b": kb, "amplitude_a": a, "amplitude_b": a}, {"geraet": "kubik"}, x, y)
    ton = a - a**3 / 4.0 - a**3 / 2.0

    def pruefe_zweiton(p, t, datei):
        e = datei["ergebnis"]
        p.messen(NEU, "Zweiton: Töne gegen die Formel [dB]", max(abs(e["ton_a_dbfs"] - pegel(ton)), abs(e["ton_b_dbfs"] - pegel(ton))), 1e-5, t["name"])
        p.messen(NEU, "Zweiton: Produkte 2f_A − f_B, 2f_B − f_A gegen a²b/4 [dB]", abs(e["imd3_dbc"] - pegel(a**3 / 4.0 / ton)), 1e-5, t["name"])
        falt = math.sqrt(2.0 * (a**3 / 12.0) ** 2 + 2.0 * (a**3 / 4.0) ** 2)
        p.messen(NEU, "Zweiton: Summe der Faltprodukte gegen die Formel [dB]", abs(e["falt_summe_dbc"] - pegel(falt / ton)), 1e-5, t["name"])
        p.pruefen(NEU, "Zweiton: vier Faltprodukte, kein Differenzton", sum(1 for x in e["produkte"] if x["gefaltet"]) == 4 and e["differenz_dbc"] < -140.0, t["name"])
        soll = np.array(datei["soll"]["amplitude"])
        p.messen(NEU, "Zweiton: Soll der Gegenprobe gegen die Formel, absolut", max(abs(soll[ka] - ton), abs(soll[2 * kb - ka] - a**3 / 4.0)), 1e-12, t["name"], True)

    dazu("zweiton_kubik", pruefe_zweiton)

    # Kanal-Weg „links“: Der rechte Ausgang einer Durchleitung ist still
    _, x = signal_impuls(64, 0.25, 4096, 0)
    still = np.zeros(len(x), dtype=np.float32)
    fall_schreiben(wurzel, "kanal_links", 48000, 0, {"art": "impuls", "vorlauf": 64, "hoehe": 0.25, "laenge": 4096}, None, x, x, antwort_rechts=still, stimulus_rechts=still, kanaele={"ein": "links", "aus": "lr"})

    def pruefe_kanal(p, t, datei):
        erste, zweite = datei["ergebnis"], datei.get("ergebnis_zweit")
        p.pruefen(NEU, "Kanäle: zweites Ergebnis vorhanden", zweite is not None, t["name"])
        if zweite is not None:
            p.messen(NEU, "Kanäle: linker Ausgang der Durchleitung [dB]", float(np.max(np.abs(erste["betrag_db"]))), 1e-9, t["name"], True)
            p.pruefen(NEU, "Kanäle: rechter Ausgang still", max(zweite["betrag_db"]) == -400.0, t["name"])

    dazu("kanal_links", pruefe_kanal)

    # Kanal-Weg „seite“ mit Mitte und Seite: eine Durchleitung lässt die Mitte still
    fall_schreiben(wurzel, "kanal_seite", 48000, 0, {"art": "impuls", "vorlauf": 64, "hoehe": 0.25, "laenge": 4096}, None, x, x, antwort_rechts=-x, stimulus_rechts=-x, kanaele={"ein": "seite", "aus": "ms"})

    def pruefe_seite(p, t, datei):
        erste, zweite = datei["ergebnis"], datei.get("ergebnis_zweit")
        p.pruefen(NEU, "Kanäle: Mitte still, Seite ist die Durchleitung", zweite is not None and max(erste["betrag_db"]) == -400.0 and float(np.max(np.abs(zweite["betrag_db"]))) < 1e-9, t["name"])

    dazu("kanal_seite", pruefe_seite)
    return faelle



def gegenprobe_starten(ordner, jobs):
    anfang = time.perf_counter()
    lauf = subprocess.run([sys.executable, str(GEGENPROBE), "--jobs", str(jobs), str(ordner)], capture_output=True, text=True)
    return lauf, time.perf_counter() - anfang


def pruefsummen(ordner):
    return {
        str(pfad.relative_to(ordner)): hashlib.sha256(pfad.read_bytes()).hexdigest()
        for pfad in sorted(Path(ordner).rglob("gegenprobe.json"))
    }


def pruefe_fehlerfaelle(p, wurzel):
    """Kaputte Fälle dürfen den Lauf nicht abbrechen, müssen gemeldet werden und den Rückgabecode setzen."""
    gruppe = "7 Ablauf"
    ordner = Path(wurzel) / "fehlerfaelle"
    plan, x = signal_impuls(16, 1.0, 1024, 0)
    fall_schreiben(ordner, "gut", 48000, 0, plan, {"geraet": "durch"}, x, x)
    fall_schreiben(ordner, "ohne_antwort", 48000, 0, plan, None, x, x)
    (ordner / "ohne_antwort" / "antwort.wav").unlink()
    fall_schreiben(ordner, "sechzehn_bit", 48000, 0, plan, None, x, x)
    wavfile.write(ordner / "sechzehn_bit" / "antwort.wav", 48000, np.zeros((len(x), 2), dtype=np.int16))
    fall_schreiben(ordner, "kaputte_fall_json", 48000, 0, plan, None, x, x)
    (ordner / "kaputte_fall_json" / "fall.json").write_text("{ kein json", encoding="utf-8")
    fall_schreiben(ordner, "zu_kurz", 48000, 0, {**plan, "laenge": 4096}, None, x, x)
    fall_schreiben(ordner, "fremdes_geraet", 48000, 0, plan, {"geraet": "gibt_es_nicht"}, x, x)
    fall_schreiben(ordner, "rechts_anders", 48000, 0, plan, None, x, x, antwort_rechts=(x * 0.5).astype(np.float32))
    # ein altes Ergebnis in einem kaputten Fall darf nicht liegen bleiben
    (ordner / "zu_kurz" / "gegenprobe.json").write_text("{}", encoding="utf-8")

    lauf, _ = gegenprobe_starten(ordner, 2)
    p.pruefen(gruppe, "kaputte Fälle: Rückgabecode ≠ 0", lauf.returncode == 1, "fehlerfaelle")
    p.pruefen(gruppe, "kaputte Fälle: fünf Fehler gemeldet", lauf.stdout.count("FEHLER") == 5, "fehlerfaelle")
    geschrieben = sorted(pfad.parent.name for pfad in ordner.rglob("gegenprobe.json"))
    p.pruefen(gruppe, "kaputte Fälle: die guten sind gerechnet, kein altes Ergebnis bleibt", geschrieben == ["gut", "rechts_anders"], "fehlerfaelle")
    if geschrieben == ["gut", "rechts_anders"]:
        gut = json.loads((ordner / "gut" / "gegenprobe.json").read_text(encoding="utf-8"))
        anders = json.loads((ordner / "rechts_anders" / "gegenprobe.json").read_text(encoding="utf-8"))
        p.pruefen(gruppe, "ohne soll in fall.json kein soll in gegenprobe.json", "soll" in gut and "soll" not in anders, "fehlerfaelle")
        erwartet = 20.0 * math.log10(0.5)
        p.pruefen(gruppe, "rechts_abweichung_dbfs", abs(anders["ergebnis"]["rechts_abweichung_dbfs"] - erwartet) < 1e-9, "rechts_anders")
        p.pruefen(gruppe, "abkling_db ist −400, wenn das Ende still ist", gut["ergebnis"]["abkling_db"] == -400.0, "gut")
    leer = Path(wurzel) / "leer"
    leer.mkdir()
    lauf, _ = gegenprobe_starten(leer, 1)
    p.pruefen(gruppe, "kein Fall gefunden: Rückgabecode ≠ 0", lauf.returncode == 1, "leer")


def main():
    parser = argparse.ArgumentParser(description="Selbsttest der Gegenprobe des OSYNTH-Messplatzes.")
    parser.add_argument("--jobs", type=int, default=os.cpu_count() or 1, metavar="N", help="parallele Prozesse im Hauptlauf")
    parser.add_argument("--ordner", help="Fälle hier anlegen und liegen lassen (muss leer sein oder fehlen)")
    parser.add_argument("--ausfuehrlich", action="store_true", help="Tabelle je Filterart und Abtastrate, je Verzerrer; alle Ja/Nein-Prüfungen")
    argumente = parser.parse_args()

    if argumente.ordner:
        wurzel = Path(argumente.ordner)
        wurzel.mkdir(parents=True, exist_ok=True)
        if any(wurzel.iterdir()):
            parser.error(f"{wurzel} ist nicht leer")
        aufraeumen = False
    else:
        wurzel = Path(tempfile.mkdtemp(prefix="messplatz-gegenprobe-"))
        aufraeumen = True

    try:
        print(f"Selbsttest der Gegenprobe: Python {sys.version.split()[0]}, numpy {np.__version__}, scipy {scipy.__version__}")
        anfang = time.perf_counter()
        hauptordner = wurzel / "faelle"
        faelle = faelle_frequenzgang(hauptordner) + faelle_ton(hauptordner) + faelle_kompressor(hauptordner) + faelle_neu(hauptordner)
        print(f"{len(faelle)} Fälle erzeugt in {time.perf_counter() - anfang:.1f} s")

        p = Protokoll()
        lauf, dauer = gegenprobe_starten(hauptordner, argumente.jobs)
        print(f"gegenprobe.py --jobs {argumente.jobs}: {dauer:.1f} s, Rückgabecode {lauf.returncode}")
        print(lauf.stdout.rstrip())
        if lauf.stderr.strip():
            print(lauf.stderr.rstrip())
        p.pruefen("7 Ablauf", "Hauptlauf: Rückgabecode 0", lauf.returncode == 0, "alle")

        for t in faelle:
            pfad = hauptordner / t["name"] / "gegenprobe.json"
            if not pfad.is_file():
                p.pruefen("7 Ablauf", "gegenprobe.json geschrieben", False, t["name"])
                continue
            roh = pfad.read_text(encoding="utf-8")
            datei = json.loads(roh)
            p.pruefen("7 Ablauf", "keine NaN/Infinity, Schema 1, Name wie in fall.json", "NaN" not in roh and "Infinity" not in roh and datei["schema"] == 1 and datei["name"] == t["name"], t["name"])
            t["pruefung"](p, t, datei)

        # Wiederholbarkeit: zweiter Lauf mit einem Prozess, dieselben Bytes
        erste = pruefsummen(hauptordner)
        lauf2, dauer2 = gegenprobe_starten(hauptordner, 1)
        print(f"gegenprobe.py --jobs 1 (Wiederholung): {dauer2:.1f} s, Rückgabecode {lauf2.returncode}")
        p.pruefen("7 Ablauf", "zweiter Lauf mit --jobs 1: dieselben Bytes", lauf2.returncode == 0 and len(erste) == len(faelle) and pruefsummen(hauptordner) == erste, "alle")
        pruefe_fehlerfaelle(p, wurzel)

        print()
        p.ausgeben(argumente.ausfuehrlich)
        print()
        print("Selbsttest bestanden." if p.bestanden() else "Selbsttest NICHT bestanden.")
        return 0 if p.bestanden() else 1
    finally:
        if aufraeumen:
            shutil.rmtree(wurzel, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
