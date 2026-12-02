#!/usr/bin/env python3
"""Gegenprobe des OSYNTH-Messplatzes (OSY-63).

Zweite, unabhängige Rechnung: liest die Rohaufnahmen eines Falls (`fall.json`, `stimulus.wav`,
`antwort.wav`) und rechnet jede Größe nach `docs/messplatz-verfahren.md` mit numpy und scipy
nach. Das Ergebnis steht als `gegenprobe.json` im Ordner des Falls. Dieses Programm kennt den
Rust-Code der Auswertung nicht; gemeinsam sind nur das Verfahrensdokument und die Feldnamen.

Aufruf:  gegenprobe.py [--jobs N] <ordner> [<ordner> …]
"""
import os
import sys
from pathlib import Path

HIER = Path(__file__).resolve().parent
VENV = HIER / ".venv"


def in_umgebung_wechseln():
    """Startet das Programm im Python der eigenen Umgebung neu, falls es woanders läuft.

    So rechnen alle Läufe mit den Versionen aus requirements.txt, egal wie sie gestartet wurden.
    """
    if Path(sys.prefix).resolve() == VENV.resolve():
        return
    python = VENV / "bin" / "python"
    if not python.exists():
        sys.stderr.write(f"Die Python-Umgebung fehlt. Erst {HIER / 'einrichten.sh'} ausführen.\n")
        sys.exit(2)
    os.execv(str(python), [str(python), *sys.argv])


if __name__ == "__main__":
    in_umgebung_wechseln()

# Ein Rechenfaden je Prozess: Die Parallelität kommt aus --jobs, nicht aus der Bibliothek.
for _name in ("OMP_NUM_THREADS", "OPENBLAS_NUM_THREADS", "MKL_NUM_THREADS"):
    os.environ.setdefault(_name, "1")

import argparse  # noqa: E402
import json  # noqa: E402
import math  # noqa: E402
import warnings  # noqa: E402
from concurrent.futures import ProcessPoolExecutor  # noqa: E402

import numpy as np  # noqa: E402
from scipy import optimize, signal  # noqa: E402
from scipy.io import wavfile  # noqa: E402

SCHEMA = 1
DB_BODEN = -400.0
DATEI = "gegenprobe.json"


class Fehler(Exception):
    """Ein Fall kann nicht ausgewertet werden. Der Text nennt den Grund."""


# --------------------------------------------------------------------------------------------
# Grundrechnungen
# --------------------------------------------------------------------------------------------


def db(x):
    """20·log10|x|, nach unten auf −400 begrenzt; 0 ergibt −400."""
    x = abs(float(x))
    if x <= 0.0:
        return DB_BODEN
    return max(20.0 * math.log10(x), DB_BODEN)


def db_feld(x):
    """Wie `db`, für ein ganzes Feld (reell oder komplex)."""
    x = np.abs(np.asarray(x))
    aus = np.full(x.shape, DB_BODEN)
    positiv = x > 0.0
    aus[positiv] = np.maximum(20.0 * np.log10(x[positiv]), DB_BODEN)
    return aus


def db_verhaeltnis(zaehler, nenner):
    """20·log10(zaehler/nenner) für zwei Amplituden ≥ 0, begrenzt auf [−400, 400].

    Zähler 0 ergibt −400 (auch bei Nenner 0), Nenner 0 mit Zähler > 0 ergibt +400.
    """
    zaehler = float(zaehler)
    nenner = float(nenner)
    if zaehler <= 0.0:
        return DB_BODEN
    if nenner <= 0.0:
        return -DB_BODEN
    return min(max(20.0 * math.log10(zaehler / nenner), DB_BODEN), -DB_BODEN)


def wickeln(grad):
    """Winkel in Grad auf (−180, 180]."""
    grad = np.asarray(grad, dtype=np.float64)
    return grad - 360.0 * np.ceil((grad - 180.0) / 360.0)


def winkel_grad(z):
    """Winkel einer komplexen Zahl (oder eines Felds) in Grad, gewickelt auf (−180, 180]."""
    return wickeln(np.degrees(np.angle(z)))


def zweierpotenz(n):
    """Kleinste Zweierpotenz ≥ n."""
    p = 1
    while p < n:
        p *= 2
    return p


def letztes_zehntel(laenge):
    """Anzahl Samples, die als „letzte 10 %“ von `laenge` zählen: ⌊laenge/10⌋."""
    return laenge // 10


def drehung(ks, samples, n):
    """e^(+j2π·k·samples/n) je Frequenzpunkt. Der Exponent wird ganzzahlig modulo n gebildet."""
    rest = np.array([(int(k) * int(samples)) % n for k in ks], dtype=np.float64)
    return np.exp(2j * np.pi * rest / n)


def raster(n, fs):
    """Frequenzpunkte des Frequenzgangs: f_i = 10·2^(i/48), k_i = ⌊f_i·n/fs + 0,5⌋."""
    ks = []
    i = 0
    while True:
        f = 10.0 * 2.0 ** (i / 48.0)
        if not f < fs / 2.0:
            break
        k = math.floor(f * n / fs + 0.5)
        if 1 <= k <= n // 2 - 1 and (not ks or k != ks[-1]):
            ks.append(k)
        i += 1
    return ks


def traeger_amplitude(w, periode):
    """c = (2/len) · Σ w[n] · e^(−j2πn/periode)."""
    n = np.arange(len(w)) % periode
    return (2.0 / len(w)) * np.sum(w * np.exp(-2j * np.pi * n / periode))


# --------------------------------------------------------------------------------------------
# Dateien
# --------------------------------------------------------------------------------------------


def lies_wav(pfad, abtastrate):
    """Liest eine Stereo-WAV mit 32 Bit Gleitkomma und gibt sie in 64 Bit zurück (n × 2)."""
    try:
        with warnings.catch_warnings():
            warnings.simplefilter("ignore", wavfile.WavFileWarning)
            fs, daten = wavfile.read(pfad)
    except (OSError, ValueError) as e:
        raise Fehler(f"{pfad.name} ist nicht lesbar: {e}") from None
    if fs != abtastrate:
        raise Fehler(f"{pfad.name} hat {fs} Hz, fall.json nennt {abtastrate} Hz")
    if daten.dtype != np.float32:
        raise Fehler(f"{pfad.name} ist nicht 32 Bit Gleitkomma (gefunden: {daten.dtype})")
    if daten.ndim != 2 or daten.shape[1] != 2:
        raise Fehler(f"{pfad.name} ist nicht Stereo")
    daten = daten.astype(np.float64)
    if not np.all(np.isfinite(daten)):
        raise Fehler(f"{pfad.name} enthält NaN oder unendliche Werte")
    return daten


def rechts_abweichung(antwort):
    """Größter Unterschied zwischen linker und rechter Antwort über die ganze Aufnahme, in dBFS."""
    if len(antwort) == 0:
        return DB_BODEN
    return db(np.max(np.abs(antwort[:, 0] - antwort[:, 1])))


# --------------------------------------------------------------------------------------------
# Verfahren 1 und 2: Frequenzgang
# --------------------------------------------------------------------------------------------


def frequenzgang_impuls(fall, stimulus, antwort):
    plan = fall["plan"]
    fs = fall["abtastrate"]
    latenz = fall["latenz_gemeldet"]
    vorlauf, hoehe, laenge = plan["vorlauf"], plan["hoehe"], plan["laenge"]
    if hoehe == 0 or laenge < 1:
        raise Fehler("Plan Impuls: hoehe ist 0 oder laenge < 1")
    anzahl = laenge + latenz
    if vorlauf + anzahl > len(antwort):
        raise Fehler("antwort.wav ist kürzer als vorlauf + laenge + Latenz")
    h = antwort[vorlauf : vorlauf + anzahl, 0] / hoehe
    n = zweierpotenz(anzahl)
    spektrum = np.fft.rfft(h, n)
    gewichtet = np.fft.rfft(h * np.arange(anzahl), n)
    ks = raster(n, fs)
    hk = spektrum[ks]
    gk = gewichtet[ks]
    laufzeit = np.zeros(len(ks))
    gross = np.abs(hk) >= 1e-10
    laufzeit[gross] = np.real(gk[gross] / hk[gross])

    nach = h[latenz:]
    fenster = nach[:laenge]
    alles = float(np.sum(fenster**2))
    schluss = letztes_zehntel(len(fenster))
    ende = float(np.sum(fenster[len(fenster) - schluss :] ** 2)) if schluss > 0 else 0.0
    if alles > 0.0 and ende > 0.0:
        abkling = max(10.0 * math.log10(ende / alles), DB_BODEN)
    else:
        abkling = DB_BODEN

    return {
        "art": "frequenzgang",
        "verfahren": "impuls",
        "fft_laenge": n,
        "bin": [int(k) for k in ks],
        "frequenz_hz": [k * fs / n for k in ks],
        "betrag_db": db_feld(hk).tolist(),
        "phase_grad": winkel_grad(hk * drehung(ks, latenz, n)).tolist(),
        "gruppenlaufzeit_samples": laufzeit.tolist(),
        "latenz_bezug": latenz,
        "latenz_spitze": int(np.argmax(np.abs(h))),
        "abkling_db": abkling,
        "rechts_abweichung_dbfs": rechts_abweichung(antwort),
        "impulsantwort": nach[:2048].tolist(),
    }


def frequenzgang_sweep(fall, stimulus, antwort):
    fs = fall["abtastrate"]
    latenz = fall["latenz_gemeldet"]
    x = stimulus[:, 0]
    y = antwort[:, 0]
    laenge = len(x)
    if laenge < 4:
        raise Fehler("Aufnahme ist zu kurz")
    n = zweierpotenz(laenge)
    zeit = np.arange(laenge)
    sx = np.fft.rfft(x, n)
    sy = np.fft.rfft(y, n)
    sxn = np.fft.rfft(x * zeit, n)
    syn = np.fft.rfft(y * zeit, n)
    groesstes = float(np.max(np.abs(sx)))
    if groesstes <= 0.0:
        raise Fehler("stimulus.wav ist still")
    ks = [k for k in raster(n, fs) if abs(sx[k]) >= 1e-3 * groesstes]
    hk = sy[ks] / sx[ks]
    laufzeit = np.zeros(len(ks))
    gross = np.abs(hk) >= 1e-10
    ks_feld = np.array(ks, dtype=np.int64)[gross]
    laufzeit[gross] = np.real(syn[ks_feld] / sy[ks_feld]) - np.real(sxn[ks_feld] / sx[ks_feld])
    return {
        "art": "frequenzgang",
        "verfahren": "sweep",
        "fft_laenge": n,
        "bin": [int(k) for k in ks],
        "frequenz_hz": [k * fs / n for k in ks],
        "betrag_db": db_feld(hk).tolist(),
        "phase_grad": winkel_grad(hk * drehung(ks, latenz, n)).tolist(),
        "gruppenlaufzeit_samples": laufzeit.tolist(),
        "latenz_bezug": latenz,
        "latenz_spitze": None,
        "abkling_db": None,
        "rechts_abweichung_dbfs": rechts_abweichung(antwort),
        "impulsantwort": [],
    }


# --------------------------------------------------------------------------------------------
# Verfahren 3: Obertöne, THD, Aliasing
# --------------------------------------------------------------------------------------------


def oberton_ordnungen(k0, m):
    """Alle Ordnungen h ≥ 2 mit h·k0 < m/2."""
    return list(range(2, (m // 2 - 1) // k0 + 1))


def alias_punkte(k0, m):
    """Punkte der Alias-Anteile: (Ordnung, Punkt), jeder Punkt einmal, kleinste Ordnung zuerst."""
    ordnungen = oberton_ordnungen(k0, m)
    belegt = {0, k0} | {h * k0 for h in ordnungen}
    erste = (ordnungen[-1] if ordnungen else 1) + 1
    punkte = []
    for ordnung in range(erste, 513):
        j = (ordnung * k0) % m
        if j > m // 2:
            j = m - j
        if j in belegt:
            continue
        belegt.add(j)
        punkte.append((ordnung, j))
    return punkte


def summen(amplitude, k0, m):
    """Kennzahlen eines Amplitudenspektrums A[0 … m/2]: THD, THD+N, Rest, Alias-Summe.

    P − A[k0]² wird als Summe über alle Punkte außer k0 gebildet, nicht als Differenz: Bei einem
    reinen Ton verliert die Differenz alle Stellen.
    """
    quadrat = amplitude**2
    grund = float(amplitude[k0])
    ober = np.array([h * k0 for h in oberton_ordnungen(k0, m)], dtype=np.int64)
    ohne_grund = quadrat.copy()
    ohne_grund[0] = 0.0
    ohne_grund[k0] = 0.0
    ohne_ober = ohne_grund.copy()
    ohne_ober[ober] = 0.0
    alias = alias_punkte(k0, m)
    alias_j = np.array([j for _, j in alias], dtype=np.int64)
    return {
        "thd_db": db_verhaeltnis(math.sqrt(float(np.sum(quadrat[ober]))), grund),
        "thd_n_db": db_verhaeltnis(math.sqrt(float(np.sum(ohne_grund))), grund),
        "rest_db": db_verhaeltnis(math.sqrt(float(np.sum(ohne_ober))), grund),
        "alias_db": db_verhaeltnis(math.sqrt(float(np.sum(quadrat[alias_j]))), grund),
        "alias": alias,
    }


def pruefe_ton_plan(plan):
    m = plan["fenster"]
    if m < 4 or m % 2 != 0:
        raise Fehler("Plan Ton: fenster muss gerade und mindestens 4 sein")
    for segment in plan["segmente"]:
        if not 1 <= segment["bin"] < m // 2:
            raise Fehler(f"Plan Ton: bin {segment['bin']} liegt nicht in 1 … fenster/2 − 1")
    return m


def harmonische(fall, stimulus, antwort):
    plan = fall["plan"]
    fs = fall["abtastrate"]
    latenz = fall["latenz_gemeldet"]
    m = pruefe_ton_plan(plan)
    links = antwort[:, 0]
    toene = []
    for segment in plan["segmente"]:
        k0 = segment["bin"]
        anfang = segment["start"] + segment["einschwingen"] + latenz
        if anfang + m > len(links):
            raise Fehler("antwort.wav ist kürzer als das Messfenster eines Tons")
        spektrum = np.fft.rfft(links[anfang : anfang + m])
        amplitude = np.abs(spektrum) / m
        amplitude[1 : m // 2] *= 2.0
        pegel = db_feld(amplitude)
        phase = wickeln(np.degrees(np.angle(spektrum)) + 90.0)
        kennzahlen = summen(amplitude, k0, m)
        ordnungen = oberton_ordnungen(k0, m)
        grundton = float(pegel[k0])
        pegel_ein = db(segment["amplitude"])

        kandidaten = np.ones(m // 2 + 1, dtype=bool)
        kandidaten[0] = False
        kandidaten[k0] = False
        kandidaten[[h * k0 for h in ordnungen]] = False
        punkte = np.nonzero(kandidaten)[0]
        reihenfolge = np.lexsort((punkte, -amplitude[punkte]))[:8]

        toene.append(
            {
                "bin": k0,
                "frequenz_hz": k0 * fs / m,
                "pegel_ein_dbfs": pegel_ein,
                "grundton_dbfs": grundton,
                "grundton_phase_grad": float(phase[k0]),
                "verstaerkung_db": grundton - pegel_ein,
                "dc_dbfs": float(pegel[0]),
                "thd_db": kennzahlen["thd_db"],
                "thd_n_db": kennzahlen["thd_n_db"],
                "rest_db": kennzahlen["rest_db"],
                "alias_db": kennzahlen["alias_db"],
                "harmonische": [
                    {
                        "ordnung": h,
                        "frequenz_hz": h * k0 * fs / m,
                        "pegel_dbfs": float(pegel[h * k0]),
                        "pegel_dbc": float(pegel[h * k0]) - grundton,
                        "phase_grad": float(phase[h * k0]),
                    }
                    for h in ordnungen
                ],
                "alias": [
                    {"ordnung": ordnung, "bin": j, "frequenz_hz": j * fs / m, "pegel_dbfs": float(pegel[j])}
                    for ordnung, j in kennzahlen["alias"]
                    if pegel[j] >= -160.0
                ],
                "spitzen": [
                    {"bin": int(j), "frequenz_hz": int(j) * fs / m, "pegel_dbfs": float(pegel[j])}
                    for j in punkte[reihenfolge]
                ],
            }
        )
    return {
        "art": "harmonische",
        "fenster": m,
        "toene": toene,
        "rechts_abweichung_dbfs": rechts_abweichung(antwort),
    }


# --------------------------------------------------------------------------------------------
# Verfahren 4: statische Kennlinie
# --------------------------------------------------------------------------------------------


def kennlinie_modell(x, schwelle, steigung, knie, aufholung):
    """Modell aus Abschnitt 4: Eingangspegel x in dB → Ausgangspegel in dB."""
    x = np.asarray(x, dtype=np.float64)
    y = np.where(x <= schwelle - knie / 2.0, x, schwelle + steigung * (x - schwelle))
    if knie > 0.0:
        im_knie = (x > schwelle - knie / 2.0) & (x < schwelle + knie / 2.0)
        u = x[im_knie] - schwelle + knie / 2.0
        y[im_knie] = x[im_knie] + (steigung - 1.0) * u * u / (2.0 * knie)
    return y + aufholung


def kennlinie_ableitung(x, schwelle, steigung, knie):
    """Ableitungen des Modells nach (Schwelle, Steigung, Knie, Aufholung), eine Zeile je Punkt."""
    x = np.asarray(x, dtype=np.float64)
    j = np.zeros((len(x), 4))
    j[:, 3] = 1.0
    oben = x >= schwelle + knie / 2.0 if knie > 0.0 else x > schwelle
    j[oben, 0] = 1.0 - steigung
    j[oben, 1] = x[oben] - schwelle
    if knie > 0.0:
        im_knie = (x > schwelle - knie / 2.0) & (x < schwelle + knie / 2.0)
        u = x[im_knie] - schwelle + knie / 2.0
        j[im_knie, 0] = -(steigung - 1.0) * u / knie
        j[im_knie, 1] = u * u / (2.0 * knie)
        j[im_knie, 2] = (steigung - 1.0) * u * (knie - u) / (2.0 * knie * knie)
    return j


STEIGUNG_MIN = 1.0 / 1000.0  # Ratio höchstens 1000
STEIGUNG_MAX = 1.0  # Ratio mindestens 1
# So viel größer darf der Rest (RMS) mit hartem Knie sein als mit freiem, und das harte Knie gilt
# trotzdem. 10⁻⁶ dB ist die Größe der 32-Bit-Rundung in den Messpunkten: Liegt ein einzelner
# Punkt im Knie, kann ein freies W dessen Rundungsfehler wegfitten und wäre sonst zufällig.
GLEICHSTAND_DB = 1e-5


def kennlinie_startwert(x, y):
    """Grober Startwert (Schwelle, Steigung, Knie, Aufholung) aus den Messpunkten.

    Aufholung aus den leisesten Punkten (dort ist die Verstärkung reine Aufholung), Steigung aus
    den lautesten, Schwelle aus dem Schnittpunkt der beiden Geraden, Knie aus dem Abstand der
    Messkurve zum Schnittpunkt: In der Mitte des Knies liegt das Modell um (s − 1)·W/8 unter der
    Ecke.
    """
    n = len(x)
    rand = max(2, n // 10)
    aufholung = float(np.median((y - x)[:rand]))
    xo, yo = x[n - rand :], y[n - rand :]
    spanne = float(xo[-1] - xo[0])
    steigung = float((yo[-1] - yo[0]) / spanne) if spanne > 0.0 else 1.0
    steigung = min(max(steigung, STEIGUNG_MIN), STEIGUNG_MAX)
    if 1.0 - steigung > 1e-6:
        schwelle = (float(np.mean(yo)) - steigung * float(np.mean(xo)) - aufholung) / (1.0 - steigung)
    else:
        schwelle = float(x[-1])
    schwelle = min(max(schwelle, float(x[0])), float(x[-1]))
    knie = 0.0
    if 1.0 - steigung > 1e-6:
        ecke = schwelle + aufholung
        knie = 8.0 * (float(np.interp(schwelle, x, y)) - ecke) / (steigung - 1.0)
        knie = min(max(knie, 0.0), float(x[-1] - x[0]))
    return schwelle, steigung, knie, aufholung


def kennlinie_anpassen(ein_db, aus_db):
    """Kleinste Quadrate des Modells gegen die Messpunkte.

    Mehrere Startwerte für das Knie, damit ein Nebenminimum nicht gewinnt. Zum Schluss tritt die
    beste Lösung gegen die beste mit hartem Knie (W = 0) an: Ist die nicht messbar schlechter,
    gilt sie. Bei hartem Knie zwischen zwei Messpunkten ändert ein kleines W nämlich nichts an
    der Fehlersumme, und ohne diese Regel wäre W dort beliebig.
    """
    x = np.asarray(ein_db, dtype=np.float64)
    y = np.asarray(aus_db, dtype=np.float64)
    reihenfolge = np.argsort(x, kind="stable")
    x, y = x[reihenfolge], y[reihenfolge]
    t0, s0, w0, m0 = kennlinie_startwert(x, y)
    spanne = float(x[-1] - x[0])
    einstellungen = dict(method="trf", ftol=1e-15, xtol=1e-15, gtol=1e-15, max_nfev=2000)

    def rms(rest):
        return math.sqrt(float(np.mean(rest**2)))

    # Freies Knie
    def rest_frei(p):
        return kennlinie_modell(x, p[0], p[1], p[2], p[3]) - y

    def ableitung_frei(p):
        return kennlinie_ableitung(x, p[0], p[1], p[2])

    grenzen_frei = ([-np.inf, STEIGUNG_MIN, 0.0, -np.inf], [np.inf, STEIGUNG_MAX, np.inf, np.inf])
    frei = None
    for knie in dict.fromkeys([w0, 1.0, 3.0, 6.0, 12.0, 24.0, spanne / 2.0]):
        start = [t0, min(max(s0, STEIGUNG_MIN), STEIGUNG_MAX), max(knie, 1e-3), m0]
        lauf = optimize.least_squares(rest_frei, start, jac=ableitung_frei, bounds=grenzen_frei, **einstellungen)
        if frei is None or rms(lauf.fun) < rms(frei.fun):
            frei = lauf

    # Hartes Knie
    def rest_hart(p):
        return kennlinie_modell(x, p[0], p[1], 0.0, p[2]) - y

    def ableitung_hart(p):
        return kennlinie_ableitung(x, p[0], p[1], 0.0)[:, [0, 1, 3]]

    grenzen_hart = ([-np.inf, STEIGUNG_MIN, -np.inf], [np.inf, STEIGUNG_MAX, np.inf])
    hart = None
    for start in ([t0, s0, m0], [frei.x[0], frei.x[1], frei.x[3]]):
        start = [start[0], min(max(start[1], STEIGUNG_MIN), STEIGUNG_MAX), start[2]]
        lauf = optimize.least_squares(rest_hart, start, jac=ableitung_hart, bounds=grenzen_hart, **einstellungen)
        if hart is None or rms(lauf.fun) < rms(hart.fun):
            hart = lauf

    if rms(hart.fun) <= rms(frei.fun) + GLEICHSTAND_DB:
        schwelle, steigung, knie, aufholung = hart.x[0], hart.x[1], 0.0, hart.x[2]
    else:
        schwelle, steigung, knie, aufholung = frei.x
    rest = y - kennlinie_modell(x, schwelle, steigung, knie, aufholung)
    return {
        "schwelle_db": float(schwelle),
        "ratio": min(1.0 / float(steigung), 1000.0),
        "knie_db": float(knie),
        "aufholung_db": float(aufholung),
        "rest_rms_db": rms(rest),
        "rest_max_db": float(np.max(np.abs(rest))),
    }


def kennlinie(fall, stimulus, antwort):
    plan = fall["plan"]
    fs = fall["abtastrate"]
    latenz = fall["latenz_gemeldet"]
    periode = plan["periode"]
    if periode < 4 or periode % 4 != 0:
        raise Fehler("Plan Kennlinie: periode muss durch 4 teilbar sein")
    links = antwort[:, 0]
    punkte = []
    for segment in plan["segmente"]:
        fenster = segment["fenster"]
        if fenster < 2 or fenster % 2 != 0:
            raise Fehler("Plan Kennlinie: fenster muss gerade sein")
        anfang = segment["start"] + segment["einschwingen"] + latenz
        if anfang + fenster > len(links):
            raise Fehler("antwort.wav ist kürzer als das Messfenster eines Pegels")
        w = links[anfang : anfang + fenster]
        ein = db(segment["amplitude"])
        aus = db(abs(traeger_amplitude(w, periode)))
        erste = db(abs(traeger_amplitude(w[: fenster // 2], periode)))
        zweite = db(abs(traeger_amplitude(w[fenster // 2 :], periode)))
        punkte.append({"ein_dbfs": ein, "aus_dbfs": aus, "verstaerkung_db": aus - ein, "drift_db": zweite - erste})

    anpassung = None
    verstaerkung = [p["verstaerkung_db"] for p in punkte]
    still = all(p["aus_dbfs"] <= DB_BODEN for p in punkte)  # stiller Ausgang: keine Kennlinie
    if len(punkte) >= 5 and max(verstaerkung) - min(verstaerkung) >= 0.01 and not still:
        anpassung = kennlinie_anpassen([p["ein_dbfs"] for p in punkte], [p["aus_dbfs"] for p in punkte])
    return {
        "art": "kennlinie",
        "periode": periode,
        "frequenz_hz": fs / periode,
        "punkte": punkte,
        "anpassung": anpassung,
        "rechts_abweichung_dbfs": rechts_abweichung(antwort),
    }


# --------------------------------------------------------------------------------------------
# Verfahren 5: Zeitverhalten bei Pegelsprüngen
# --------------------------------------------------------------------------------------------


def schwellen_zeit(zeit, fortschritt, schwelle, t0):
    """Erster Zeitpunkt mit Fortschritt ≥ schwelle, linear interpoliert.

    `zeit` und `fortschritt` sind die Stützstellen des neuen Abschnitts. Vor der ersten gilt der
    Punkt (t0, 0). Gibt (Zeitpunkt, Index der Stützstelle) zurück oder (None, None).
    """
    treffer = np.nonzero(fortschritt >= schwelle)[0]
    if len(treffer) == 0:
        return None, None
    i = int(treffer[0])
    t_davor, p_davor = (t0, 0.0) if i == 0 else (float(zeit[i - 1]), float(fortschritt[i - 1]))
    t_hier, p_hier = float(zeit[i]), float(fortschritt[i])
    return t_davor + (schwelle - p_davor) / (p_hier - p_davor) * (t_hier - t_davor), i


def zeitverhalten(fall, stimulus, antwort):
    plan = fall["plan"]
    fs = fall["abtastrate"]
    latenz = fall["latenz_gemeldet"]
    periode = plan["periode"]
    if periode < 4 or periode % 4 != 0:
        raise Fehler("Plan Sprung: periode muss durch 4 teilbar sein")
    abschnitte = plan["abschnitte"]
    x = stimulus[:, 0]
    y = antwort[:, 0]
    schritt = periode // 4
    traeger = np.exp(-2j * np.pi * np.arange(periode) / periode)

    # Je Abschnitt: Stützstellen punktweise (Sample, dB) und Träger (Fensteranfang, dB)
    punktweise = []
    getragen = []
    streuung = 0.0
    for abschnitt in abschnitte:
        start, laenge, amplitude = abschnitt["start"], abschnitt["laenge"], abschnitt["amplitude"]
        if start + laenge + latenz > len(y) or start + laenge > len(x):
            raise Fehler("Aufnahme ist kürzer als ein Abschnitt des Plans")
        if amplitude <= 0.0:
            punktweise.append((np.zeros(0, dtype=np.int64), np.zeros(0)))
            getragen.append((np.zeros(0, dtype=np.int64), np.zeros(0)))
            continue
        n = np.arange(start, start + laenge)
        n = n[np.abs(x[n]) >= 0.25 * amplitude]
        g = db_feld(y[n + latenz] / x[n])
        punktweise.append((n, g))
        am_ende = g[n >= start + laenge - letztes_zehntel(laenge)]
        if len(am_ende) > 0:
            streuung = max(streuung, float(np.max(am_ende) - np.min(am_ende)))

        if laenge >= periode:
            ausschnitt = y[start + latenz : start + latenz + laenge]
            fenster = np.lib.stride_tricks.sliding_window_view(ausschnitt, periode)[::schritt]
            c = (2.0 / periode) * (fenster @ traeger)
            anfaenge = start + schritt * np.arange(len(c))
            getragen.append((anfaenge, db_feld(np.abs(c) / amplitude)))
        else:
            getragen.append((np.zeros(0, dtype=np.int64), np.zeros(0)))

    verfahren = "punktweise" if streuung <= 0.01 else "traeger"

    def stuetzstellen(i):
        """Stützstellen des Abschnitts i: (Ort für die Auswahl in Samples, Zeit in Samples, dB)."""
        if verfahren == "punktweise":
            n, g = punktweise[i]
            return n, n.astype(np.float64), g
        # Beim Träger zählt für Auswahl und Zeit die Fenstermitte
        n, g = getragen[i]
        return n + periode / 2.0, n + periode / 2.0, g

    spruenge = []
    for i in range(1, len(abschnitte)):
        alt, neu = abschnitte[i - 1], abschnitte[i]
        if alt["amplitude"] <= 0.0 or neu["amplitude"] <= 0.0:
            continue
        grenze = neu["start"]
        ende_neu = neu["start"] + neu["laenge"]
        ort_alt, _, g_alt = stuetzstellen(i - 1)
        ort_neu, zeit_neu, g_neu = stuetzstellen(i)
        # Stützstellen mit Zeitpunkt in den letzten 2P Samples (beim Träger zählt die Fenstermitte).
        vorher = g_alt[ort_alt >= grenze - 2 * periode]
        nachher = g_neu[ort_neu >= ende_neu - 2 * periode]
        if len(vorher) == 0 or len(nachher) == 0:
            raise Fehler(f"Sprung {i}: keine Stützstellen in den letzten 2 Perioden eines Abschnitts")
        g_start = float(np.mean(vorher))
        g_ende = float(np.mean(nachher))
        delta = g_ende - g_start

        t63 = t10_90 = tau = tau_r2 = None
        if abs(delta) >= 0.1:
            fortschritt = (g_neu - g_start) / delta
            t0 = float(grenze)
            zeit_63, _ = schwellen_zeit(zeit_neu, fortschritt, 1.0 - 1.0 / math.e, t0)
            zeit_10, i10 = schwellen_zeit(zeit_neu, fortschritt, 0.1, t0)
            zeit_90, i90 = schwellen_zeit(zeit_neu, fortschritt, 0.9, t0)
            if zeit_63 is not None:
                t63 = (zeit_63 - t0) / fs
            if zeit_10 is not None and zeit_90 is not None:
                t10_90 = (zeit_90 - zeit_10) / fs
                # Gerade durch ln|g − Ende|: von der ersten Stützstelle mit p ≥ 0,1 bis zur ersten
                # mit p ≥ 0,9, beide eingeschlossen; Stützstellen mit g = Ende entfallen.
                wahl = np.arange(i10, i90 + 1)
                wahl = wahl[g_neu[wahl] != g_ende]
                if len(wahl) >= 3:
                    t = (zeit_neu[wahl] - t0) / fs
                    lg = np.log(np.abs(g_neu[wahl] - g_ende))
                    tm, lm = float(np.mean(t)), float(np.mean(lg))
                    sxx = float(np.sum((t - tm) ** 2))
                    sxy = float(np.sum((t - tm) * (lg - lm)))
                    syy = float(np.sum((lg - lm) ** 2))
                    if sxx > 0.0 and syy > 0.0 and sxy < 0.0:
                        steigung = sxy / sxx
                        rest = float(np.sum((lg - lm - steigung * (t - tm)) ** 2))
                        tau = -1.0 / steigung
                        tau_r2 = 1.0 - rest / syy

        richtung = 1.0 if delta > 0.0 else (-1.0 if delta < 0.0 else 0.0)
        ueber = max(0.0, float(np.max(richtung * (g_neu - g_ende)))) if len(g_neu) > 0 else 0.0
        spruenge.append(
            {
                "zeit_s": grenze / fs,
                "von_dbfs": db(alt["amplitude"]),
                "nach_dbfs": db(neu["amplitude"]),
                "g_start_db": g_start,
                "g_ende_db": g_ende,
                "t63_s": t63,
                "t10_90_s": t10_90,
                "tau_s": tau,
                "tau_r2": tau_r2,
                "ueberschwingen_db": ueber,
            }
        )

    verlauf_zeit = []
    verlauf_db = []
    for anfaenge, g in getragen:
        verlauf_zeit.extend(((anfaenge + periode / 2.0) / fs).tolist())
        verlauf_db.extend(g.tolist())
    return {
        "art": "zeitverhalten",
        "periode": periode,
        "frequenz_hz": fs / periode,
        "verfahren": verfahren,
        "streuung_db": streuung,
        "verlauf": {"zeit_s": verlauf_zeit, "verstaerkung_db": verlauf_db},
        "spruenge": spruenge,
        "rechts_abweichung_dbfs": rechts_abweichung(antwort),
    }



# --------------------------------------------------------------------------------------------
# Kanäle: Sicht eines Ausgangs (Verfahren, Abschnitt „Kanäle“)
# --------------------------------------------------------------------------------------------

AUSGAENGE = {"lr": ("links", "rechts"), "ms": ("mitte", "seite")}
EINGANG_FAKTOREN = {"mitte": (1.0, 1.0), "links": (1.0, 0.0), "rechts": (0.0, 1.0), "seite": (1.0, -1.0)}


def auf_32_bit(x):
    """Rundet auf 32 Bit Gleitkomma und gibt wieder 64 Bit zurück."""
    return np.asarray(x, dtype=np.float64).astype(np.float32).astype(np.float64)


def ausgang_sicht(fall, stimulus, antwort, nr):
    """Fall, Testsignal und Antwort, wie der Ausgang `nr` (0 oder 1) des Paars sie sieht.

    Bezugssignal ist der linke Kanal des Testsignals, beim Weg „rechts“ der rechte. Mitte und
    Seite sind (L + R)/2 und (L − R)/2, auf 32 Bit gerundet.
    """
    kanaele = fall["kanaele"]
    x = stimulus[:, 1] if kanaele["ein"] == "rechts" else stimulus[:, 0]
    links, rechts = antwort[:, 0], antwort[:, 1]
    if kanaele["aus"] == "lr":
        y = links if nr == 0 else rechts
    else:
        y = auf_32_bit((links + rechts) / 2.0) if nr == 0 else auf_32_bit((links - rechts) / 2.0)
    sicht = dict(fall)
    sicht["_sicht"] = {"ein": EINGANG_FAKTOREN[kanaele["ein"]], "aus": AUSGAENGE[kanaele["aus"]][nr]}
    return sicht, np.column_stack([x, x]), np.column_stack([y, y])


def neutral(ergebnis):
    """Abweichung eines Frequenzgangs von 0 dB und von der reinen Verzögerung im Hörbereich."""
    aus = {"betrag_max_db": 0.0, "betrag_bei_hz": 0.0, "phase_max_grad": 0.0, "phase_bei_hz": 0.0}
    for hz, betrag, phase in zip(ergebnis["frequenz_hz"], ergebnis["betrag_db"], ergebnis["phase_grad"]):
        if not 20.0 <= hz <= 20000.0:
            continue
        if abs(betrag) > aus["betrag_max_db"]:
            aus["betrag_max_db"], aus["betrag_bei_hz"] = abs(betrag), hz
        if betrag >= -60.0 and abs(phase) > aus["phase_max_grad"]:
            aus["phase_max_grad"], aus["phase_bei_hz"] = abs(phase), hz
    return aus


# --------------------------------------------------------------------------------------------
# Verfahren 8: Zeitverhalten eines dynamischen Bands
# --------------------------------------------------------------------------------------------


def band_bezug(plan, abschnitt, sicht):
    """Amplitude des Tons mit der Periode des Messtons am Eingang des ausgewerteten Ausgangs."""
    ausloeser = plan["ausloeser"]
    gleich = ausloeser["ziel"] == "haupt" and ausloeser["periode"] == plan["periode"]
    anteil = {"beide": (1.0, 1.0), "links": (1.0, 0.0), "rechts": (0.0, 1.0)}[ausloeser.get("kanal", "beide")]
    c = 1.0 if gleich else 0.0
    el = sicht["ein"][0] * (plan["amplitude"] + c * anteil[0] * abschnitt["amplitude"])
    er = sicht["ein"][1] * (plan["amplitude"] + c * anteil[1] * abschnitt["amplitude"])
    eigen = abs({"links": el, "rechts": er, "mitte": (el + er) / 2.0, "seite": (el - er) / 2.0}[sicht["aus"]])
    return eigen if eigen > 0.0 else max(abs(el), abs(er))


def sprung_kennzahlen(t0, ende, lage_alt, g_alt, lage_neu, g_neu, spanne, fs, von, nach):
    """Kennzahlen eines Sprungs aus Stützstellen (Lage in Samples, Verstärkung in dB)."""
    vorher = g_alt[lage_alt >= t0 - spanne]
    nachher = g_neu[lage_neu >= ende - spanne]
    if len(vorher) == 0 or len(nachher) == 0:
        raise Fehler(f"Sprung bei Sample {int(t0)}: keine Stützstelle für Anfangs- oder Endwert")
    g_start, g_ende = float(np.mean(vorher)), float(np.mean(nachher))
    delta = g_ende - g_start
    t63 = t10_90 = tau = tau_r2 = None
    if abs(delta) >= 0.1:
        fortschritt = (g_neu - g_start) / delta
        zeit_63, _ = schwellen_zeit(lage_neu, fortschritt, 1.0 - 1.0 / math.e, t0)
        zeit_10, i10 = schwellen_zeit(lage_neu, fortschritt, 0.1, t0)
        zeit_90, i90 = schwellen_zeit(lage_neu, fortschritt, 0.9, t0)
        if zeit_63 is not None:
            t63 = (zeit_63 - t0) / fs
        if zeit_10 is not None and zeit_90 is not None:
            t10_90 = (zeit_90 - zeit_10) / fs
            wahl = np.arange(i10, i90 + 1)
            wahl = wahl[g_neu[wahl] != g_ende]
            if len(wahl) >= 3:
                t = (lage_neu[wahl] - t0) / fs
                lg = np.log(np.abs(g_neu[wahl] - g_ende))
                tm, lm = float(np.mean(t)), float(np.mean(lg))
                sxx = float(np.sum((t - tm) ** 2))
                sxy = float(np.sum((t - tm) * (lg - lm)))
                syy = float(np.sum((lg - lm) ** 2))
                if sxx > 0.0 and syy > 0.0 and sxy < 0.0:
                    steigung = sxy / sxx
                    tau = -1.0 / steigung
                    tau_r2 = 1.0 - float(np.sum((lg - lm - steigung * (t - tm)) ** 2)) / syy
    richtung = 1.0 if delta > 0.0 else (-1.0 if delta < 0.0 else 0.0)
    ueber = max(0.0, float(np.max(richtung * (g_neu - g_ende)))) if len(g_neu) > 0 else 0.0
    return {
        "zeit_s": t0 / fs,
        "von_dbfs": db(von),
        "nach_dbfs": db(nach),
        "g_start_db": g_start,
        "g_ende_db": g_ende,
        "t63_s": t63,
        "t10_90_s": t10_90,
        "tau_s": tau,
        "tau_r2": tau_r2,
        "ueberschwingen_db": ueber,
    }


def band(fall, stimulus, antwort):
    plan = fall["plan"]
    fs = fall["abtastrate"]
    latenz = fall["latenz_gemeldet"]
    periode, w = plan["periode"], plan["fenster"]
    abschnitte = plan["abschnitte"]
    sicht = fall.get("_sicht", {"ein": (1.0, 1.0), "aus": "links"})
    y = antwort[:, 0]
    anfang = abschnitte[0]["start"]
    ende = abschnitte[-1]["start"] + abschnitte[-1]["laenge"]
    if ende + latenz > len(y):
        raise Fehler("Aufnahme ist kürzer als der Plan der Band-Messung")
    n = np.arange(anfang, ende)
    gemischt = y[n + latenz] * np.exp(-2j * np.pi * ((n - anfang) % periode) / periode)
    summe = np.concatenate([[0.0], np.cumsum(gemischt)])
    c = (2.0 / w) * np.abs(summe[w:] - summe[:-w])
    n0 = anfang + np.arange(len(c))
    enden = np.array([a["start"] + a["laenge"] for a in abschnitte])

    def abschnitt_von(m):
        return np.minimum(np.searchsorted(enden, m, side="right"), len(abschnitte) - 1)

    erster, mitte, letzter = abschnitt_von(n0), abschnitt_von(n0 + w // 2), abschnitt_von(n0 + w - 1)
    bezuege = np.array([band_bezug(plan, a, sicht) for a in abschnitte])
    b = bezuege[mitte]
    gilt = (b > 0.0) & (bezuege[erster] == b) & (bezuege[letzter] == b)
    lage = (n0 + w / 2.0)[gilt]
    g = db_feld(c[gilt] / b[gilt])
    in_abschnitt = mitte[gilt]
    ganz_innen = letzter[gilt] == in_abschnitt

    stellen = []
    streuung = 0.0
    for i, a in enumerate(abschnitte):
        wahl = (in_abschnitt == i) & ganz_innen
        stellen.append((lage[wahl], g[wahl]))
        am_ende = g[wahl][lage[wahl] >= a["start"] + a["laenge"] - a["laenge"] // 10]
        if len(am_ende) > 0:
            streuung = max(streuung, float(np.max(am_ende) - np.min(am_ende)))
    spruenge = []
    for i in range(1, len(abschnitte)):
        alt, neu = abschnitte[i - 1], abschnitte[i]
        spruenge.append(
            sprung_kennzahlen(float(neu["start"]), float(neu["start"] + neu["laenge"]), stellen[i - 1][0], stellen[i - 1][1], stellen[i][0], stellen[i][1], float(w), fs, alt["amplitude"], neu["amplitude"])
        )
    raster_v = max(1, -(-len(lage) // 4000))
    return {
        "art": "zeitverhalten",
        "periode": periode,
        "frequenz_hz": fs / periode,
        "verfahren": "demodulation",
        "streuung_db": streuung,
        "verlauf": {"zeit_s": (lage[::raster_v] / fs).tolist(), "verstaerkung_db": g[::raster_v].tolist()},
        "spruenge": spruenge,
        "rechts_abweichung_dbfs": rechts_abweichung(antwort),
    }


# --------------------------------------------------------------------------------------------
# Verfahren 9: Vor- und Nachschwingen
# --------------------------------------------------------------------------------------------

SCHWELLEN_DB = (-60.0, -80.0, -100.0)
BAND_MITTEN_HZ = (31.5, 63.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0)
BAND_SIGMA_OKTAVEN = 1.0 / 3.0


def leistung_db(teil, gesamt):
    if gesamt > 0.0 and teil > 0.0:
        return max(10.0 * math.log10(teil / gesamt), DB_BODEN)
    return DB_BODEN


def spitze_von(e):
    """Lage der Spitze: die erste Stelle, die den größten Wert bis auf 10⁻⁹ erreicht."""
    return int(np.nonzero(e >= np.max(e) * (1.0 - 1e-9))[0][0]) if len(e) else 0


def schwing_dauern(e, spitze):
    """Abstand der ersten und der letzten Stelle ≥ Schwelle zur Spitze, in Samples, je Schwelle."""
    vor, nach = [], []
    for s in SCHWELLEN_DB:
        ueber = np.nonzero(e >= e[spitze] * 10.0 ** (s / 20.0))[0]
        erste = min(int(ueber[0]), spitze) if len(ueber) else spitze
        letzte = max(int(ueber[-1]), spitze) if len(ueber) else spitze
        vor.append(spitze - erste)
        nach.append(letzte - spitze)
    return vor, nach


def block_hoechstwerte(e, block, bezug):
    """Größter Wert je Block von `block` Samples, in dB relativ zu `bezug`."""
    bloecke = -(-len(e) // block)
    voll = np.zeros(bloecke * block)
    voll[: len(e)] = e
    hoechst = voll.reshape(bloecke, block).max(axis=1)
    return db_feld(hoechst / bezug).tolist() if bezug > 0.0 else [DB_BODEN] * bloecke


def vorecho(fall, stimulus, antwort):
    plan = fall["plan"]
    fs = fall["abtastrate"]
    latenz = fall["latenz_gemeldet"]
    vorlauf, hoehe, laenge = plan["vorlauf"], plan["hoehe"], plan["laenge"]
    t = laenge + latenz
    if vorlauf + t > len(antwort):
        raise Fehler("antwort.wav ist kürzer als vorlauf + laenge + Latenz")
    h = antwort[vorlauf : vorlauf + t, 0] / hoehe
    betrag = np.abs(h)
    spitze = spitze_von(betrag)
    gesamt = float(np.sum(h**2))
    vor, nach = schwing_dauern(betrag, spitze)
    breit = {
        "vor_energie_db": leistung_db(float(np.sum(h[:spitze] ** 2)), gesamt),
        "nach_energie_db": leistung_db(float(np.sum(h[spitze + 1 :] ** 2)), gesamt),
        "vor_s": [v / fs for v in vor],
        "nach_s": [v / fs for v in nach],
    }
    block = max(1, -(-t // 2048))
    bloecke = -(-t // block)
    huellkurve = {"zeit_s": [(b * block - spitze) / fs for b in range(bloecke)], "pegel_db": block_hoechstwerte(betrag, block, betrag[spitze])}

    n = zweierpotenz(2 * t)
    spektrum = np.fft.fft(h, n)
    hinten = (n - t) // 2
    vorn = (n - t) - hinten
    frequenz = np.arange(n // 2) * fs / n
    baender = []
    for fc in BAND_MITTEN_HZ:
        if fc * 2.0**1.5 >= fs / 2.0:
            continue
        gewicht = np.zeros(n)
        gewicht[1 : n // 2] = 2.0 * np.exp(-0.5 * (np.log2(frequenz[1:] / fc) / BAND_SIGMA_OKTAVEN) ** 2)
        # Bandfilter allein: Hüllkurve eines einzelnen Impulses, Mitte des Puffers ist τ = 0
        allein = np.abs(np.roll(np.fft.ifft(gewicht), n // 2))
        eigen, _ = schwing_dauern(allein, n // 2)
        # geordnete Zeit τ = −vorn … t + hinten − 1
        e = np.abs(np.roll(np.fft.ifft(spektrum * gewicht), vorn))
        nb = spitze_von(e)
        if e[nb] < 1e-6 * betrag[spitze]:
            continue  # unter −120 dB der Hauptspitze steht in dem Band nur Rundung
        gesamt_b = float(np.sum(e**2))
        vor_b, nach_b = schwing_dauern(e, nb)
        vor_bis = max(nb - eigen[0], 0)
        nach_ab = min(nb + eigen[0] + 1, n)
        baender.append(
            {
                "mitte_hz": fc,
                "spitze_versatz": nb - vorn - spitze,
                "eigen_s": [v / fs for v in eigen],
                "schwingen": {
                    "vor_energie_db": leistung_db(float(np.sum(e[:vor_bis] ** 2)), gesamt_b),
                    "nach_energie_db": leistung_db(float(np.sum(e[nach_ab:] ** 2)), gesamt_b),
                    "vor_s": [v / fs for v in vor_b],
                    "nach_s": [v / fs for v in nach_b],
                },
                "pegel_db": block_hoechstwerte(e[vorn : vorn + t], block, e[nb]),
            }
        )
    return {
        "art": "vorecho",
        "latenz_bezug": latenz,
        "spitze": spitze,
        "spitze_wert": float(h[spitze]),
        "vor_latenz_energie_db": leistung_db(float(np.sum(h[: min(latenz, t)] ** 2)), gesamt),
        "schwellen_db": list(SCHWELLEN_DB),
        "breit": breit,
        "baender": baender,
        "huellkurve": huellkurve,
        "rechts_abweichung_dbfs": rechts_abweichung(antwort),
    }


# --------------------------------------------------------------------------------------------
# Verfahren 10: Sample-Spitze und True Peak
# --------------------------------------------------------------------------------------------

# ITU-R BS.1770-5, Anhang 2: 48 Koeffizienten in 4 Phasen zu je 12
BS1770_PHASEN = np.array(
    [
        [0.0017089843750, 0.0109863281250, -0.0196533203125, 0.0332031250000, -0.0594482421875, 0.1373291015625, 0.9721679687500, -0.1022949218750, 0.0476074218750, -0.0266113281250, 0.0148925781250, -0.0083007812500],
        [-0.0291748046875, 0.0292968750000, -0.0517578125000, 0.0891113281250, -0.1665039062500, 0.4650878906250, 0.7797851562500, -0.2003173828125, 0.1015625000000, -0.0582275390625, 0.0330810546875, -0.0189208984375],
        [-0.0189208984375, 0.0330810546875, -0.0582275390625, 0.1015625000000, -0.2003173828125, 0.7797851562500, 0.4650878906250, -0.1665039062500, 0.0891113281250, -0.0517578125000, 0.0292968750000, -0.0291748046875],
        [-0.0083007812500, 0.0148925781250, -0.0266113281250, 0.0476074218750, -0.1022949218750, 0.9721679687500, 0.1373291015625, -0.0594482421875, 0.0332031250000, -0.0196533203125, 0.0109863281250, 0.0017089843750],
    ]
)
BS1770_MITTE = 23.5


def bs1770_ueberabtasten(x):
    """4-fach überabgetastetes Signal nach BS.1770, Länge 4·(N + 12)."""
    h = BS1770_PHASEN.T.reshape(-1)  # h[4j + p] = c[p][j]
    y = signal.upfirdn(h, x, up=4)
    aus = np.zeros(4 * (len(x) + 12))
    aus[: len(y)] = y
    return aus


def shannon(x, t):
    """Whittaker-Shannon-Interpolation eines endlichen Signals an der Stelle t (in Samples)."""
    if t == math.floor(t):
        i = int(t)
        return float(x[i]) if 0 <= i < len(x) else 0.0
    n = np.arange(len(x))
    vorzeichen = 1.0 - 2.0 * (n % 2)
    return math.sin(math.pi * t) / math.pi * float(np.sum(vorzeichen * x / (t - n)))


def gipfel(x, q0, weite=4, teile=64):
    """Höchster Betrag der Interpolation ohne Fenster nahe q0/teile: (Wert, Lage in Samples)."""
    wert, lage = 0.0, float(q0)
    for _ in range(9):
        werte = [abs(shannon(x, (q0 + j) / teile)) for j in range(-weite, weite + 1)]
        i = int(np.argmax(werte))
        wert, lage = werte[i], float(q0 + i - weite)
        if i == 0 or i == len(werte) - 1:
            q0 += i - weite
            continue
        a, b, c = werte[i - 1], werte[i], werte[i + 1]
        nenner = a - 2.0 * b + c
        if nenner < 0.0:
            p = 0.5 * (a - c) / nenner
            wert, lage = b - 0.25 * (a - c) * p, lage + p
        break
    return wert, lage / teile


def genauer_true_peak(x):
    """Genauer True Peak eines Kanals: (linearer Wert, Lage in Samples).

    Eigener Weg der Gegenprobe: 8-fach überabtasten (scipy.signal.resample_poly), die höchsten
    örtlichen Höchstwerte nehmen und dort mit der Interpolation ohne Fenster den Gipfel suchen.
    """
    if len(x) == 0 or not np.any(x):
        return 0.0, 0.0
    rand = 64
    lang = np.concatenate([np.zeros(rand), x, np.zeros(rand)])
    grob = np.abs(signal.resample_poly(lang, 8, 1, window=("kaiser", 10.0)))
    hoechst = float(np.max(grob))
    innen = grob[1:-1]
    oertlich = np.nonzero((innen > grob[:-2]) & (innen >= grob[2:]) & (innen >= 0.9 * hoechst))[0] + 1
    oertlich = oertlich[np.argsort(-grob[oertlich], kind="stable")][:16]
    bester, lage = float(np.max(np.abs(x))), float(np.argmax(np.abs(x)))
    for m in oertlich:
        wert, wo = gipfel(x, int(round((m / 8.0 - rand) * 64)))
        if wert > bester:
            bester, lage = wert, wo
    return bester, lage


def kanal_spitzen(x, y4, fs):
    sample_lage = int(np.argmax(np.abs(x))) if len(x) else 0
    tp_lage = int(np.argmax(np.abs(y4)))
    genau, genau_lage = genauer_true_peak(x)
    return {
        "sample_dbfs": db(np.max(np.abs(x))) if len(x) else DB_BODEN,
        "sample_lage_s": sample_lage / fs,
        "true_peak_dbtp": db(np.max(np.abs(y4))),
        "true_peak_lage_s": (tp_lage - BS1770_MITTE) / 4.0 / fs,
        "genau_dbtp": db(genau),
        "genau_lage_s": genau_lage / fs,
        "kandidaten": 0,
        "begrenzt": False,
    }


def stellen_ueber(y4, grenze, luecke):
    """Läufe mit |y4| > grenze; Läufe mit höchstens `luecke` Punkten Abstand zählen als einer."""
    ueber = np.nonzero(np.abs(y4) > grenze)[0]
    if len(ueber) == 0:
        return []
    schnitte = np.nonzero(np.diff(ueber) - 1 > luecke)[0]
    anfaenge = np.concatenate([[0], schnitte + 1])
    enden = np.concatenate([schnitte, [len(ueber) - 1]])
    return [(int(ueber[a]), int(ueber[e]), float(np.max(np.abs(y4[ueber[a] : ueber[e] + 1])))) for a, e in zip(anfaenge, enden)]


def spitzen(fall, stimulus, antwort):
    fs = fall["abtastrate"]
    deckel = fall["plan"].get("deckel_dbtp")

    def seite(s):
        y4 = [bs1770_ueberabtasten(s[:, 0]), bs1770_ueberabtasten(s[:, 1])]
        return y4, [kanal_spitzen(s[:, 0], y4[0], fs), kanal_spitzen(s[:, 1], y4[1], fs)]

    def gesamt(kanaele):
        return {k: max(c[k] for c in kanaele) for k in ("sample_dbfs", "true_peak_dbtp", "genau_dbtp")}

    y4_ein, ein = seite(stimulus)
    y4_aus, aus = seite(antwort)
    block = fs // 50
    je = 4 * max(block, 1)

    def verlauf(y4):
        beide = np.maximum(np.abs(y4[0]), np.abs(y4[1]))
        bloecke = -(-len(beide) // je)
        voll = np.zeros(bloecke * je)
        voll[: len(beide)] = beide
        return db_feld(voll.reshape(bloecke, je).max(axis=1)).tolist()

    v_ein, v_aus = verlauf(y4_ein), verlauf(y4_aus)
    aus_gesamt = gesamt(aus)
    ueber = None
    if deckel is not None:
        grenze = 10.0 ** (deckel / 20.0)
        alle = []
        for c in (0, 1):
            alle.extend((von, c, bis, hoechst) for von, bis, hoechst in stellen_ueber(y4_aus[c], grenze, 4 * (fs // 1000)))
        alle.sort(key=lambda s: (s[0], s[1]))
        ueber = {
            "ueberschreitung_db": aus_gesamt["true_peak_dbtp"] - deckel,
            "ueberschreitung_genau_db": aus_gesamt["genau_dbtp"] - deckel,
            "anzahl": len(alle),
            "dauer_s": sum((bis - von + 1) / (4.0 * fs) for von, _, bis, _ in alle),
            "stellen": [{"kanal": c, "zeit_s": (von - BS1770_MITTE) / 4.0 / fs, "dauer_s": (bis - von + 1) / (4.0 * fs), "spitze_dbtp": db(hoechst)} for von, c, bis, hoechst in alle[:32]],
        }
    return {
        "art": "spitzen",
        "ein": ein,
        "aus": aus,
        "ein_gesamt": gesamt(ein),
        "aus_gesamt": aus_gesamt,
        "deckel_dbtp": deckel,
        "ueber": ueber,
        "verlauf": {"zeit_s": [b * max(block, 1) / fs for b in range(len(v_aus))], "ein_dbtp": v_ein, "aus_dbtp": v_aus},
    }


# --------------------------------------------------------------------------------------------
# Verfahren 11: Lautheit
# --------------------------------------------------------------------------------------------

LAUT_VERSATZ = -0.691


def k_bewertung(fs):
    """Zwei Stufen der K-Bewertung als (b, a): bei 48 kHz die Tabelle aus BS.1770, sonst aus den
    analogen Kennwerten über die bilineare Transformation."""
    if fs == 48000:
        return [
            ([1.53512485958697, -2.69169618940638, 1.19839281085285], [1.0, -1.69065929318241, 0.73248077421585]),
            ([1.0, -2.0, 1.0], [1.0, -1.99004745483398, 0.99007225036621]),
        ]
    f0, g_db, q = 1681.974450955533, 3.999843853973347, 0.7071752369554196
    k = math.tan(math.pi * f0 / fs)
    vh = 10.0 ** (g_db / 20.0)
    vb = vh**0.4996667741545416
    a0 = 1.0 + k / q + k * k
    stufe1 = ([(vh + vb * k / q + k * k) / a0, 2.0 * (k * k - vh) / a0, (vh - vb * k / q + k * k) / a0], [1.0, 2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0])
    f0, q = 38.13547087602444, 0.5003270373238773
    k = math.tan(math.pi * f0 / fs)
    a0 = 1.0 + k / q + k * k
    stufe2 = ([1.0, -2.0, 1.0], [1.0, 2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0])
    return [stufe1, stufe2]


def lufs_feld(z):
    z = np.asarray(z, dtype=np.float64)
    aus = np.full(z.shape, DB_BODEN)
    positiv = z > 0.0
    aus[positiv] = np.maximum(LAUT_VERSATZ + 10.0 * np.log10(z[positiv]), DB_BODEN)
    return aus


def laut_seite(links, rechts, fs):
    summen = []
    for x in (links, rechts):
        y = x
        for b, a in k_bewertung(fs):
            y = signal.lfilter(b, a, y)
        summen.append(np.concatenate([[0.0], np.cumsum(y * y)]))
    n = len(links)
    block, schritt, lang = math.floor(0.4 * fs + 0.5), math.floor(0.1 * fs + 0.5), math.floor(3.0 * fs + 0.5)

    def bloecke(fenster):
        if n < fenster:
            return np.zeros(0)
        j = np.arange((n - fenster) // schritt + 1) * schritt
        return sum((s[j + fenster] - s[j]) / fenster for s in summen)

    z = bloecke(block)
    momentan = lufs_feld(z)
    kurzzeit = lufs_feld(bloecke(lang))
    integriert, im_tor = None, 0
    ueber = z[momentan > -70.0]
    if len(ueber) > 0:
        schwelle = float(lufs_feld(np.mean(ueber))) - 10.0
        tor = ueber[lufs_feld(ueber) > schwelle]
        if len(tor) > 0:
            integriert, im_tor = float(lufs_feld(np.mean(tor))), len(tor)
    lra = None
    ueber = kurzzeit[kurzzeit >= -70.0]
    if len(ueber) > 0:
        schwelle = 10.0 * math.log10(float(np.mean(10.0 ** (ueber / 10.0)))) - 20.0
        tor = np.sort(ueber[ueber >= schwelle])
        if len(tor) > 0:
            m = len(tor)
            stelle = lambda prozent: min(math.floor((m - 1) * prozent / 100.0 + 0.5), m - 1)  # noqa: E731
            lra = float(tor[stelle(95.0)] - tor[stelle(10.0)])
    true_peak = max(float(np.max(np.abs(bs1770_ueberabtasten(links)))), float(np.max(np.abs(bs1770_ueberabtasten(rechts)))))
    werte = {
        "integriert_lufs": integriert,
        "momentan_max_lufs": float(np.max(momentan)) if len(momentan) else None,
        "kurzzeit_max_lufs": float(np.max(kurzzeit)) if len(kurzzeit) else None,
        "lra_lu": lra,
        "true_peak_dbtp": db(true_peak),
        "bloecke": len(z),
        "bloecke_im_tor": im_tor,
    }
    return werte, momentan, kurzzeit


def lautheit(fall, stimulus, antwort):
    fs = fall["abtastrate"]
    latenz = fall["latenz_gemeldet"]
    ziel = fall["plan"].get("ziel")
    n = len(stimulus) - latenz
    ein, ein_m, ein_s = laut_seite(stimulus[:n, 0], stimulus[:n, 1], fs)
    aus, aus_m, aus_s = laut_seite(antwort[latenz:, 0], antwort[latenz:, 1], fs)
    urteil = None
    if ziel is not None:
        abstand = (aus["integriert_lufs"] if aus["integriert_lufs"] is not None else DB_BODEN) - ziel["lufs"]
        spitze = aus["true_peak_dbtp"] - ziel["deckel_dbtp"]
        laut_ok = aus["integriert_lufs"] is not None and abs(abstand) <= ziel["toleranz_lu"]
        urteil = {"lautheit_abstand_lu": abstand, "lautheit_ok": laut_ok, "true_peak_abstand_db": spitze, "true_peak_ok": spitze <= 0.0, "eingehalten": laut_ok and spitze <= 0.0}
    block, schritt, lang = math.floor(0.4 * fs + 0.5), math.floor(0.1 * fs + 0.5), math.floor(3.0 * fs + 0.5)
    return {
        "art": "lautheit",
        "ein": ein,
        "aus": aus,
        "ziel": ziel,
        "urteil": urteil,
        "verlauf": {
            "momentan_zeit_s": [(j * schritt + block) / fs for j in range(len(ein_m))],
            "ein_momentan_lufs": ein_m.tolist(),
            "aus_momentan_lufs": aus_m.tolist(),
            "kurzzeit_zeit_s": [(j * schritt + lang) / fs for j in range(len(ein_s))],
            "ein_kurzzeit_lufs": ein_s.tolist(),
            "aus_kurzzeit_lufs": aus_s.tolist(),
        },
    }


# --------------------------------------------------------------------------------------------
# Verfahren 12 und 13: Aliasing-Profil und Zweiton
# --------------------------------------------------------------------------------------------


def als_ton_fall(fall):
    """Derselbe Fall mit dem Plan der Obertonmessung (gleiche Töne)."""
    kopie = dict(fall)
    kopie["plan"] = {"art": "ton", "fenster": fall["plan"]["fenster"], "segmente": fall["plan"]["segmente"]}
    return kopie


def aliasprofil(fall, stimulus, antwort):
    toene = harmonische(als_ton_fall(fall), stimulus, antwort)["toene"]
    pegel = []
    for segment, ton in zip(fall["plan"]["segmente"], toene):
        eintrag = next((p for a, p in pegel if a == segment["amplitude"]), None)
        if eintrag is None:
            eintrag = {"pegel_ein_dbfs": db(segment["amplitude"]), "frequenz_hz": [], "grundton_dbfs": [], "thd_db": [], "alias_db": [], "staerkste_dbc": [], "staerkste_hz": []}
            pegel.append((segment["amplitude"], eintrag))
        staerkste = None
        for anteil in ton["alias"]:
            if staerkste is None or anteil["pegel_dbfs"] > staerkste["pegel_dbfs"]:
                staerkste = anteil
        eintrag["frequenz_hz"].append(ton["frequenz_hz"])
        eintrag["grundton_dbfs"].append(ton["grundton_dbfs"])
        eintrag["thd_db"].append(ton["thd_db"])
        eintrag["alias_db"].append(ton["alias_db"])
        eintrag["staerkste_dbc"].append(staerkste["pegel_dbfs"] - ton["grundton_dbfs"] if staerkste else DB_BODEN)
        eintrag["staerkste_hz"].append(staerkste["frequenz_hz"] if staerkste else 0.0)
    return {"art": "aliasprofil", "fenster": fall["plan"]["fenster"], "pegel": [p for _, p in pegel], "rechts_abweichung_dbfs": rechts_abweichung(antwort)}


ZWEITON_ORDNUNG_MAX = 9


def zweiton_produkte(bin_a, bin_b, m):
    """Mischprodukte (p, q, Punkt, gefaltet): Ordnung aufsteigend, p absteigend, q erst +, dann −."""
    belegt = {0, bin_a, bin_b}
    aus = []
    for ordnung in range(2, ZWEITON_ORDNUNG_MAX + 1):
        for p in range(ordnung, -1, -1):
            betrag = ordnung - p
            for vorzeichen in ((1,) if p == 0 or betrag == 0 else (1, -1)):
                q = vorzeichen * betrag
                roh = abs(p * bin_a + q * bin_b)
                j = roh % m
                if 2 * j > m:
                    j = m - j
                if j not in belegt:
                    belegt.add(j)
                    aus.append((p, q, j, 2 * roh > m))
    return aus


def zweiton_punkt(p, q, bin_a, bin_b, m):
    j = abs(p * bin_a + q * bin_b) % m
    return m - j if 2 * j > m else j


def zweiton(fall, stimulus, antwort):
    plan = fall["plan"]
    fs = fall["abtastrate"]
    m, ka, kb = plan["fenster"], plan["bin_a"], plan["bin_b"]
    anfang = plan["einschwingen"] + fall["latenz_gemeldet"]
    if anfang + m > len(antwort):
        raise Fehler("antwort.wav ist kürzer als einschwingen + fenster + Latenz")
    w = np.fft.rfft(antwort[anfang : anfang + m, 0])
    a = 2.0 * np.abs(w) / m
    a[0] /= 2.0
    a[m // 2] /= 2.0
    bezug = max(a[ka], a[kb])
    ist_produkt = np.zeros(m // 2 + 1, dtype=bool)
    unter = gefaltet = 0.0
    produkte = []
    for p, q, j, falt in zweiton_produkte(ka, kb, m):
        ist_produkt[j] = True
        if falt:
            gefaltet += a[j] ** 2
        else:
            unter += a[j] ** 2
        pegel = db(a[j])
        if pegel >= -160.0:
            produkte.append({"p": p, "q": q, "bin": j, "frequenz_hz": j * fs / m, "gefaltet": bool(falt), "pegel_dbfs": pegel, "pegel_dbc": pegel - db(bezug)})
    sonst = np.ones(m // 2 + 1, dtype=bool)
    sonst[[0, ka, kb]] = False
    sonst &= ~ist_produkt
    rest = float(np.sum(a[sonst] ** 2))
    imd3 = max(a[zweiton_punkt(2, -1, ka, kb, m)], a[zweiton_punkt(-1, 2, ka, kb, m)])
    return {
        "art": "zweiton",
        "fenster": m,
        "frequenz_a_hz": ka * fs / m,
        "frequenz_b_hz": kb * fs / m,
        "ein_a_dbfs": db(plan["amplitude_a"]),
        "ein_b_dbfs": db(plan["amplitude_b"]),
        "ton_a_dbfs": db(a[ka]),
        "ton_b_dbfs": db(a[kb]),
        "differenz_dbc": db_verhaeltnis(a[zweiton_punkt(1, -1, ka, kb, m)], bezug),
        "imd3_dbc": db_verhaeltnis(imd3, bezug),
        "falt_summe_dbc": db_verhaeltnis(math.sqrt(gefaltet), bezug),
        "produkt_summe_dbc": db_verhaeltnis(math.sqrt(unter), bezug),
        "rest_dbc": db_verhaeltnis(math.sqrt(rest), bezug),
        "produkte": produkte,
        "rechts_abweichung_dbfs": rechts_abweichung(antwort),
    }


# --------------------------------------------------------------------------------------------
# Sollwerte der Prüfgeräte
# --------------------------------------------------------------------------------------------

LINEAR = ("durch", "verzoegerung", "glocke", "tiefen_shelf", "hoehen_shelf", "hochpass", "tiefpass", "lin_fir", "weiche")
STATISCH = ("durch", "verzoegerung", "kubik", "clip", "tanh")
GERAETE = LINEAR + ("kubik", "clip", "tanh", "kompressor", "bandkompressor")


def lin_fir_koeffizienten(geraet, fs):
    """Koeffizienten des linearphasigen Tiefpasses: Spaltfunktion mal Hann-Fenster, Summe 1."""
    halb = geraet["samples"]
    t = np.arange(2 * halb + 1) - halb
    x = geraet["f0"] / fs
    roh = 0.5 * (1.0 + np.cos(np.pi * t / (halb + 1.0))) * 2.0 * x * np.sinc(2.0 * x * t)
    return roh / np.sum(roh)


WEICHEN_ANTEILE = {0: (1.0, 0.0), 1: (0.0, 1.0), 2: (0.0, -1.0), 3: (1.0, 1.0), 4: (1.0, -1.0)}


def biquad_cookbook(geraet, fs):
    """Koeffizienten (b, a) nach dem Audio EQ Cookbook, nicht normiert."""
    a_lin = 10.0 ** (geraet["gain_db"] / 40.0)
    w0 = 2.0 * math.pi * geraet["f0"] / fs
    alpha = math.sin(w0) / (2.0 * geraet["q"])
    cos_w0 = math.cos(w0)
    art = geraet["geraet"]
    if art == "glocke":
        b = [1.0 + alpha * a_lin, -2.0 * cos_w0, 1.0 - alpha * a_lin]
        a = [1.0 + alpha / a_lin, -2.0 * cos_w0, 1.0 - alpha / a_lin]
    elif art == "tiefen_shelf":
        wurzel = 2.0 * math.sqrt(a_lin) * alpha
        b = [
            a_lin * ((a_lin + 1.0) - (a_lin - 1.0) * cos_w0 + wurzel),
            2.0 * a_lin * ((a_lin - 1.0) - (a_lin + 1.0) * cos_w0),
            a_lin * ((a_lin + 1.0) - (a_lin - 1.0) * cos_w0 - wurzel),
        ]
        a = [
            (a_lin + 1.0) + (a_lin - 1.0) * cos_w0 + wurzel,
            -2.0 * ((a_lin - 1.0) + (a_lin + 1.0) * cos_w0),
            (a_lin + 1.0) + (a_lin - 1.0) * cos_w0 - wurzel,
        ]
    elif art == "hoehen_shelf":
        wurzel = 2.0 * math.sqrt(a_lin) * alpha
        b = [
            a_lin * ((a_lin + 1.0) + (a_lin - 1.0) * cos_w0 + wurzel),
            -2.0 * a_lin * ((a_lin - 1.0) + (a_lin + 1.0) * cos_w0),
            a_lin * ((a_lin + 1.0) + (a_lin - 1.0) * cos_w0 - wurzel),
        ]
        a = [
            (a_lin + 1.0) - (a_lin - 1.0) * cos_w0 + wurzel,
            2.0 * ((a_lin - 1.0) - (a_lin + 1.0) * cos_w0),
            (a_lin + 1.0) - (a_lin - 1.0) * cos_w0 - wurzel,
        ]
    else:
        raise Fehler(f"kein Cookbook-Filter: {art}")
    return b, a


def uebertragung(geraet, fs, ks, n):
    """H(e^(jω)) eines linearen Prüfgeräts an den Frequenzpunkten ks (ω = 2πk/n)."""
    art = geraet["geraet"]
    w = 2.0 * np.pi * np.array(ks, dtype=np.float64) / n
    if art == "durch":
        return np.ones(len(ks), dtype=np.complex128)
    if art == "verzoegerung":
        return np.conj(drehung(ks, geraet["samples"], n))
    if art in ("glocke", "tiefen_shelf", "hoehen_shelf"):
        b, a = biquad_cookbook(geraet, fs)
        return signal.freqz(b, a, worN=w)[1]
    if art in ("hochpass", "tiefpass"):
        typ = "highpass" if art == "hochpass" else "lowpass"
        # Über Pole und Nullstellen statt über die Biquad-Koeffizienten: Bei einem Hochpass mit
        # tiefer Grenzfrequenz löscht sich in 1 − 2z⁻¹ + z⁻² fast alles aus, sosfreqz ist dort nur
        # auf etwa 10⁻⁸ dB genau, freqz_zpk auf 10⁻¹¹ dB (gemessen gegen den analogen Prototyp).
        z, p, k = signal.butter(geraet["ordnung"], geraet["f0"], btype=typ, fs=fs, output="zpk")
        return signal.freqz_zpk(z, p, k, worN=w)[1]
    if art == "lin_fir":
        return signal.freqz(lin_fir_koeffizienten(geraet, fs), [1.0], worN=w)[1]
    if art == "weiche":
        # Butterworth 2. Ordnung, oder zweimal Butterworth 1. bzw. 2. Ordnung (Linkwitz-Riley)
        ordnung, mal = {0: (2, 1), 1: (1, 2), 2: (2, 2)}[geraet["typ"]]
        zweige = []
        for typ in ("lowpass", "highpass"):
            z, p, k = signal.butter(ordnung, geraet["f0"], btype=typ, fs=fs, output="zpk")
            zweige.append(signal.freqz_zpk(z, p, k, worN=w)[1] ** mal)
        tief, hoch = WEICHEN_ANTEILE[geraet["zweig"]]
        return tief * zweige[0] + hoch * zweige[1]
    raise Fehler(f"kein lineares Prüfgerät: {art}")


def soll_frequenzgang(fall, ergebnis):
    fs = fall["abtastrate"]
    n = ergebnis["fft_laenge"]
    ks = ergebnis["bin"]
    h = uebertragung(fall["soll"], fs, ks, n)
    return {
        "frequenz_hz": [k * fs / n for k in ks],
        "betrag_db": db_feld(h).tolist(),
        "phase_grad": winkel_grad(h * drehung(ks, fall["latenz_gemeldet"], n)).tolist(),
    }


def statische_kennlinie(geraet):
    """Die Kennlinie y = f(x) eines Prüfgeräts ohne Gedächtnis, für Felder."""
    art = geraet["geraet"]
    if art in ("durch", "verzoegerung"):
        return lambda x: x
    if art == "kubik":
        return lambda x: x - x**3 / 3.0
    if art == "clip":
        schwelle = geraet["schwelle"]
        return lambda x: np.minimum(np.maximum(x, -schwelle), schwelle)
    if art == "tanh":
        drive = geraet["drive"]
        return lambda x: np.tanh(drive * x)
    raise Fehler(f"kein Prüfgerät mit statischer Kennlinie: {art}")


_SINUS = {}


def fourier_koeffizienten(funktion, amplitude, hoechste_ordnung):
    """Komplexe Fourier-Koeffizienten c_m von f(a·sin θ), sodass f = Re Σ c_m·e^(jmθ).

    Numerisch: eine Periode sehr fein abtasten (mindestens 2²² Punkte) und transformieren. Für
    b·sin(mθ) kommt c_m = −j·b heraus. Die geschlossenen Formeln des Verfahrens werden hier
    absichtlich nicht benutzt.
    """
    punkte = max(1 << 22, zweierpotenz(4 * (hoechste_ordnung + 1)))
    if punkte not in _SINUS:
        _SINUS.clear()
        _SINUS[punkte] = np.sin(2.0 * np.pi * np.arange(punkte) / punkte)
    spektrum = np.fft.rfft(funktion(amplitude * _SINUS[punkte]))
    c = spektrum[: hoechste_ordnung + 1] * (2.0 / punkte)
    c[0] = spektrum[0] / punkte
    return c


def gefaltete_amplituden(c, k0, m):
    """Verteilt die Ordnungen 0 … 4m auf die Frequenzpunkte 0 … m/2 (Faltungsregel).

    Ordnung o fällt auf j = (o·k0) mod m. Ist j > m/2, landet sie auf m − j, und zwar konjugiert:
    Das dreht das Vorzeichen des Sinus-Anteils um. Die Anteile eines Punkts werden mit Vorzeichen
    summiert, erst dann kommt der Betrag.
    """
    ordnung = np.arange(len(c), dtype=np.int64)
    j = (ordnung * k0) % m
    gefaltet = j > m // 2
    j = np.where(gefaltet, m - j, j)
    werte = np.where(gefaltet, np.conj(c), c)
    summe = np.bincount(j, weights=werte.real, minlength=m // 2 + 1) + 1j * np.bincount(
        j, weights=werte.imag, minlength=m // 2 + 1
    )
    amplitude = np.abs(summe)
    # Bei 0 und m/2 gibt es keinen Sinus-Anteil: e^(jπn) ist reell.
    amplitude[0] = abs(summe[0].real)
    amplitude[m // 2] = abs(summe[m // 2].real)
    return amplitude


def soll_ton(fall):
    plan = fall["plan"]
    m = pruefe_ton_plan(plan)
    funktion = statische_kennlinie(fall["soll"])
    toene = []
    for segment in plan["segmente"]:
        k0 = segment["bin"]
        a = segment["amplitude"]
        amplitude = gefaltete_amplituden(fourier_koeffizienten(funktion, a, 4 * m), k0, m)
        pegel = db_feld(amplitude)
        kennzahlen = summen(amplitude, k0, m)
        toene.append(
            {
                "bin": k0,
                "amplitude": a,
                "grundton_dbfs": float(pegel[k0]),
                "harmonische": [
                    {"ordnung": h, "pegel_dbfs": float(pegel[h * k0])} for h in oberton_ordnungen(k0, m)
                ],
                "thd_db": kennzahlen["thd_db"],
                "thd_n_db": kennzahlen["thd_n_db"],
                "alias_db": kennzahlen["alias_db"],
                "alias": [
                    {"ordnung": ordnung, "bin": j, "pegel_dbfs": float(pegel[j])}
                    for ordnung, j in kennzahlen["alias"]
                    if pegel[j] >= -160.0
                ],
            }
        )
    return {"toene": toene}


def kompressor_minderung(geraet, pegel_db):
    """Sollminderung c = y(p) − p des Kompressors (≤ 0), ohne Aufholung."""
    pegel_db = max(float(pegel_db), -200.0)
    steigung = 1.0 / geraet["ratio"]
    aus = kennlinie_modell(np.array([pegel_db]), geraet["schwelle_db"], steigung, geraet["knie_db"], 0.0)
    return float(aus[0]) - pegel_db


def soll_kennlinie(fall):
    geraet = fall["soll"]
    aus = []
    for segment in fall["plan"]["segmente"]:
        pegel = db(segment["amplitude"])
        aus.append(pegel + kompressor_minderung(geraet, pegel) + geraet["aufholung_db"])
    return {"aus_dbfs": aus}


def soll_sprung(fall):
    geraet = fall["soll"]
    abschnitte = fall["plan"]["abschnitte"]
    spruenge = []
    for i in range(1, len(abschnitte)):
        alt, neu = abschnitte[i - 1], abschnitte[i]
        if alt["amplitude"] <= 0.0 or neu["amplitude"] <= 0.0:
            continue
        c_alt = kompressor_minderung(geraet, db(alt["amplitude"]))
        c_neu = kompressor_minderung(geraet, db(neu["amplitude"]))
        if c_neu < c_alt:
            tau = geraet["attack_s"]
        elif c_neu > c_alt:
            tau = geraet["release_s"]
        else:
            tau = None
        spruenge.append({"g_ende_db": c_neu + geraet["aufholung_db"], "tau_s": tau})
    return {"spruenge": spruenge}


def soll_rechnen(fall, ergebnis):
    """Sollwert des Prüfgeräts für diesen Plan, oder None, wenn es für die Paarung keinen gibt."""
    geraet = fall["soll"]
    art = geraet.get("geraet")
    if art not in GERAETE:
        raise Fehler(f"unbekanntes Prüfgerät in fall.json: {art!r}")
    plan = fall["plan"]["art"]
    if plan in ("impuls", "sweep") and art in LINEAR:
        return soll_frequenzgang(fall, ergebnis)
    if plan == "ton" and art in STATISCH:
        return soll_ton(fall)
    if plan == "kennlinie" and art == "kompressor":
        return soll_kennlinie(fall)
    if plan == "sprung" and art == "kompressor":
        return soll_sprung(fall)
    if plan == "spitzen":
        return soll_spitzen(fall)
    if plan == "vorecho" and art == "lin_fir":
        h = lin_fir_koeffizienten(geraet, fall["abtastrate"])
        gesamt = float(np.sum(h**2))
        return {"vor_energie_db": leistung_db((gesamt - float(h[geraet["samples"]]) ** 2) / 2.0, gesamt)}
    if plan == "zweiton" and art == "kubik":
        # Die ideale Antwort im Messfenster in 64 Bit, transformiert: gefaltete Anteile inbegriffen
        p = fall["plan"]
        m = p["fenster"]
        n = np.arange(m)
        x = p["amplitude_a"] * np.sin(2.0 * np.pi * ((p["bin_a"] * n) % m) / m) + p["amplitude_b"] * np.sin(2.0 * np.pi * ((p["bin_b"] * n) % m) / m)
        a = 2.0 * np.abs(np.fft.rfft(x - x**3 / 3.0)) / m
        a[0] /= 2.0
        a[m // 2] /= 2.0
        return {"amplitude": a.tolist()}
    if plan == "aliasprofil" and art in STATISCH:
        return {"alias_db": [t["alias_db"] for t in soll_ton(als_ton_fall(fall))["toene"]]}
    return None


_ANTWORT = {}


def soll_spitzen(fall):
    """Wahrer Höchstwert der Antwort mit eigener Suche: die ganze Aufnahme über die FFT 16-fach
    interpolieren (mit Stille aufgefüllt), am höchsten Punkt den Gipfel der Interpolation ohne
    Fenster suchen. Nur für Aufnahmen bis 2²⁰ Samples."""
    antwort = _ANTWORT.get("antwort")
    if antwort is None or len(antwort) > 1 << 20:
        return None
    hoechst = 0.0
    for c in (0, 1):
        x = antwort[:, c]
        n = zweierpotenz(2 * len(x))
        spektrum = np.fft.rfft(x, n)
        fein = np.abs(np.fft.irfft(spektrum, 16 * n) * 16.0)
        # höchster Punkt des feinen Rasters, dort der Gipfel der Interpolation ohne Fenster
        i = int(np.argmax(fein[: 16 * len(x)]))
        hoechst = max(hoechst, gipfel(x, 4 * i)[0])
    return {"aus_genau_dbtp": db(hoechst)}


# --------------------------------------------------------------------------------------------
# Ein Fall, alle Fälle
# --------------------------------------------------------------------------------------------

VERFAHREN = {
    "impuls": frequenzgang_impuls,
    "sweep": frequenzgang_sweep,
    "ton": harmonische,
    "kennlinie": kennlinie,
    "sprung": zeitverhalten,
    "band": band,
    "vorecho": vorecho,
    "spitzen": spitzen,
    "lautheit": lautheit,
    "aliasprofil": aliasprofil,
    "zweiton": zweiton,
}
# Messarten, die immer beide Kanäle gemeinsam bewerten (kein zweites Ergebnis je Ausgang)
OHNE_AUSGAENGE = ("spitzen", "lautheit")


def auswerten(fall, stimulus, antwort):
    """Ergebnis eines Falls; beim Frequenzgang mit `neutral` dazu die Abweichung von 0 dB."""
    ergebnis = VERFAHREN[fall["plan"]["art"]](fall, stimulus, antwort)
    if ergebnis["art"] == "frequenzgang" and fall.get("neutral"):
        ergebnis["neutral"] = neutral(ergebnis)
    return ergebnis


def fall_rechnen(ordner):
    """Rechnet einen Fall und gibt den Inhalt von gegenprobe.json zurück."""
    try:
        fall = json.loads((ordner / "fall.json").read_text(encoding="utf-8"))
    except (OSError, ValueError) as e:
        raise Fehler(f"fall.json ist nicht lesbar: {e}") from None
    try:
        if fall["schema"] != SCHEMA:
            raise Fehler(f"fall.json hat Schema {fall['schema']}, erwartet {SCHEMA}")
        art = fall["plan"]["art"]
        if art not in VERFAHREN:
            raise Fehler(f"unbekannte Art des Plans: {art!r}")
        for name in ("stimulus.wav", "antwort.wav"):
            if not (ordner / name).is_file():
                raise Fehler(f"{name} fehlt")
        stimulus = lies_wav(ordner / "stimulus.wav", fall["abtastrate"])
        antwort = lies_wav(ordner / "antwort.wav", fall["abtastrate"])
        if len(stimulus) != len(antwort):
            raise Fehler("stimulus.wav und antwort.wav sind verschieden lang")
        if fall.get("kanaele") is not None and art not in OHNE_AUSGAENGE:
            # Kanal-Weg: beide Ausgänge des Paars einzeln
            ergebnis = auswerten(*ausgang_sicht(fall, stimulus, antwort, 0))
            inhalt = {"schema": SCHEMA, "name": fall["name"], "ergebnis": ergebnis, "ergebnis_zweit": auswerten(*ausgang_sicht(fall, stimulus, antwort, 1))}
        else:
            ergebnis = auswerten(fall, stimulus, antwort)
            inhalt = {"schema": SCHEMA, "name": fall["name"], "ergebnis": ergebnis}
        if fall.get("soll") is not None:
            _ANTWORT["antwort"] = antwort
            inhalt["soll"] = soll_rechnen(fall, ergebnis)
            _ANTWORT.clear()
    except (KeyError, TypeError) as e:
        raise Fehler(f"fall.json passt nicht zum Schema: {type(e).__name__} {e}") from None
    return art, inhalt


def fall_bearbeiten(ordner_text):
    """Rechnet einen Fall und schreibt gegenprobe.json. Gibt (Ordner, Art, Fehlertext) zurück."""
    ordner = Path(ordner_text)
    ziel = ordner / DATEI
    try:
        art, inhalt = fall_rechnen(ordner)
        # allow_nan=False: NaN und unendliche Werte dürfen nicht in die Datei
        text = json.dumps(inhalt, ensure_ascii=False, allow_nan=False, indent=1) + "\n"
        zwischen = ordner / (DATEI + ".teil")
        zwischen.write_text(text, encoding="utf-8")
        os.replace(zwischen, ziel)
        return ordner_text, art, None
    except Exception as e:  # noqa: BLE001 – ein kaputter Fall darf den Lauf nicht abbrechen
        # Ein altes Ergebnis darf nicht als Ergebnis dieses Laufs stehen bleiben.
        ziel.unlink(missing_ok=True)
        text = str(e) if isinstance(e, Fehler) else f"{type(e).__name__}: {e}"
        return ordner_text, None, text


def ist_zweiter_ausgang(pfad):
    """Ordner des zweiten Ausgangs eines Falls mit Kanal-Weg (`ausgang` in fall.json): Er hat
    keine eigenen Aufnahmen; sein Ergebnis steht als `ergebnis_zweit` beim Fall darüber."""
    try:
        with open(pfad, encoding="utf-8") as datei:
            return json.load(datei).get("ausgang") is not None
    except (OSError, ValueError, AttributeError):
        return False


def faelle_suchen(wurzeln):
    """Alle Ordner unter den Wurzeln, die eine fall.json enthalten, sortiert und ohne Doppelte."""
    gefunden = {}
    for wurzel in wurzeln:
        for verzeichnis, unterordner, dateien in os.walk(wurzel):
            unterordner.sort()
            if "fall.json" in dateien and not ist_zweiter_ausgang(os.path.join(verzeichnis, "fall.json")):
                gefunden.setdefault(os.path.realpath(verzeichnis), verzeichnis)
    return sorted(gefunden.values())


def main():
    parser = argparse.ArgumentParser(description="Gegenprobe des OSYNTH-Messplatzes: rechnet Fälle in Python nach.")
    parser.add_argument("ordner", nargs="+", help="Ordner mit Fällen (wird rekursiv durchsucht)")
    parser.add_argument("--jobs", type=int, default=1, metavar="N", help="Anzahl paralleler Prozesse (Vorgabe 1)")
    argumente = parser.parse_args()
    if argumente.jobs < 1:
        parser.error("--jobs muss mindestens 1 sein")
    for wurzel in argumente.ordner:
        if not os.path.isdir(wurzel):
            parser.error(f"kein Ordner: {wurzel}")

    faelle = faelle_suchen(argumente.ordner)
    if not faelle:
        print("Keine Fälle gefunden (kein Ordner mit fall.json).")
        return 1
    if argumente.jobs == 1:
        ergebnisse = [fall_bearbeiten(f) for f in faelle]
    else:
        with ProcessPoolExecutor(max_workers=min(argumente.jobs, len(faelle))) as becken:
            ergebnisse = list(becken.map(fall_bearbeiten, faelle))

    anzahl = {}
    fehler = []
    for ordner, art, text in ergebnisse:
        if text is None:
            anzahl[art] = anzahl.get(art, 0) + 1
        else:
            fehler.append((ordner, text))
    print(f"Gegenprobe: {len(faelle)} Fälle, {len(faelle) - len(fehler)} gerechnet, {len(fehler)} Fehler")
    for art in VERFAHREN:
        if art in anzahl:
            print(f"  {art:<10} {anzahl[art]:>5}")
    for ordner, text in fehler:
        print(f"  FEHLER {ordner}: {text}")
    return 1 if fehler else 0


if __name__ == "__main__":
    sys.exit(main())
