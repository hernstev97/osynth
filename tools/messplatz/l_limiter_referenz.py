#!/usr/bin/env python3
"""Paket L (OSY-60): Ergebnisse einer Messreihe für das Repo eindampfen.

Die Reihe schreibt je Fall `bericht.md`, `daten.json`, `fall.json`, Bilder und (mit
`"rohdaten": true`) WAV-Dateien: zusammen mehrere GB. Ins Repo kommt:

* je Fall `fall.json` (Einstellungen, gemeldete Latenz, Plan),
* `daten.json` für Kennlinien, für die Obertöne der Grundeinstellung je Stil (`<stil>_harm`)
  und für den Sprung aus OSY-87 je Stil (`<stil>_sprung_1k`),
* `zusammenfassung.json`: Latenz je Fall, Obertöne aller Ton-Fälle (Grundton, THD, Aliasing),
  Kennzahlen aller Sprünge, wahre Spitze und Sample-Spitze aus den Rohdaten, Rauschen der
  Dither-Fälle.

    python3 tools/messplatz/l_limiter_referenz.py target/messplatz/l-limiter/referenz prol2 \
        docs/messungen/messplatz/l-limiter/referenz
"""
import json
import shutil
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from l_limiter_verlaeufe import wav  # noqa: E402

ANHANG2 = np.array([
    [0.0017089843750, 0.0109863281250, -0.0196533203125, 0.0332031250000, -0.0594482421875, 0.1373291015625, 0.9721679687500, -0.1022949218750, 0.0476074218750, -0.0266113281250, 0.0148925781250, -0.0083007812500],
    [-0.0291748046875, 0.0292968750000, -0.0517578125000, 0.0891113281250, -0.1665039062500, 0.4650878906250, 0.7797851562500, -0.2003173828125, 0.1015625000000, -0.0582275390625, 0.0330810546875, -0.0189208984375],
    [-0.0189208984375, 0.0330810546875, -0.0582275390625, 0.1015625000000, -0.2003173828125, 0.7797851562500, 0.4650878906250, -0.1665039062500, 0.0891113281250, -0.0517578125000, 0.0292968750000, -0.0291748046875],
    [-0.0083007812500, 0.0148925781250, -0.0266113281250, 0.0476074218750, -0.1022949218750, 0.9721679687500, 0.1373291015625, -0.0594482421875, 0.0332031250000, -0.0196533203125, 0.0109863281250, 0.0017089843750],
])


def wahre_spitze(y):
    """BS.1770-4 Anhang 2 (4-fach) und der größte Sample-Betrag, linear."""
    m = float(np.abs(y).max()) if len(y) else 0.0
    for phase in ANHANG2:
        m = max(m, float(np.abs(np.convolve(y, phase, mode="valid")).max()))
    return m


def db(x):
    return round(20 * float(np.log10(max(x, 1e-12))), 4)


def spektrum_rauschen(y, lsb):
    """Rauschen in LSB: RMS, Spitze und Pegel je Band gegenüber weiß (¼ LSB²), dB."""
    q = y / lsb
    n = 4096
    w = np.hanning(n)
    teile = [q[i:i + n] * w for i in range(0, len(q) - n, n // 2)]
    p = np.mean([np.abs(np.fft.rfft(t)) ** 2 for t in teile], axis=0) / (w ** 2).sum()
    f = np.fft.rfftfreq(n, 1 / 48000)
    baender = {}
    for khz in (0.1, 1, 2, 3, 4, 6, 8, 10, 12, 15, 18, 20, 22, 23.5):
        i = int(np.searchsorted(f, khz * 1000))
        baender[str(khz)] = round(10 * float(np.log10(p[max(i - 2, 1):i + 3].mean() / 0.25 * 2)), 2)
    return {"rms_lsb": round(float(q.std()), 4), "spitze_lsb": round(float(np.abs(q).max()), 2), "auf_dem_raster": bool(np.abs(q - np.round(q)).max() < 1e-3), "band_db": baender}


def main():
    quelle, kandidat, ziel = Path(sys.argv[1]), sys.argv[2], Path(sys.argv[3])
    ziel.mkdir(parents=True, exist_ok=True)
    zus = {"faelle": {}}
    for ordner in sorted(quelle.glob(f"*/{kandidat}")):
        name = ordner.parent.name
        fall = json.loads((ordner / "fall.json").read_text())
        daten = json.loads((ordner / "daten.json").read_text())["ergebnis"]
        art = fall["plan"]["art"]
        eintrag = {"art": art, "latenz": fall["latenz_gemeldet"], "parameter": {p["name"]: p["text"] for p in fall["kandidat"]["parameter"]}}
        y = wav(ordner / "antwort.wav") if (ordner / "antwort.wav").exists() else None
        lat = fall["latenz_gemeldet"]
        if art == "ton":
            toene = []
            fen = fall["plan"]["fenster"]
            for seg, t in zip(fall["plan"]["segmente"], daten["toene"]):
                e = {k: round(t[k], 3) for k in ("frequenz_hz", "pegel_ein_dbfs", "grundton_dbfs", "thd_db", "alias_db", "rest_db")}
                e["h2_dbc"], e["h3_dbc"] = (round(next((h["pegel_dbc"] for h in t["harmonische"] if h["ordnung"] == o), -400.0), 2) for o in (2, 3))
                if y is not None:
                    a = seg["start"] + seg["einschwingen"] + lat
                    e["spitze_dbfs"] = db(float(np.abs(y[a:a + fen, 0]).max()))
                    e["wahre_spitze_dbtp"] = db(wahre_spitze(y[a:a + fen, 0]))
                toene.append(e)
            eintrag["toene"] = toene
        elif art == "kennlinie":
            eintrag["punkte"] = [[round(p["ein_dbfs"], 2), round(p["aus_dbfs"], 4)] for p in daten["punkte"]]
        elif art == "sprung":
            eintrag["spruenge"] = [{k: (round(s[k], 6) if isinstance(s[k], float) else s[k]) for k in ("zeit_s", "von_dbfs", "nach_dbfs", "g_start_db", "g_ende_db", "t63_s", "t10_90_s", "ueberschwingen_db")} for s in daten["spruenge"]]
            if y is not None:
                eintrag["spitze_dbfs"] = db(float(np.abs(y[:, 0]).max()))
                eintrag["wahre_spitze_dbtp"] = db(wahre_spitze(y[:, 0]))
        elif art == "impuls" and y is not None and name.startswith("dither"):
            bits = int(eintrag["parameter"].get("Dithering", eintrag["parameter"].get("Dithering", "16 Bit")).split()[0])
            ende = fall["plan"]["vorlauf"] + lat + 2000
            eintrag["rauschen"] = spektrum_rauschen(y[ende:ende + 180000, 0], 2.0 ** -(bits - 1))
            eintrag["rauschen"]["links_rechts_korrelation"] = round(float(np.corrcoef(y[ende:ende + 180000, 0], y[ende:ende + 180000, 1])[0, 1]), 4)
        zus["faelle"][name] = eintrag
        # Dateien
        z = ziel / name
        z.mkdir(exist_ok=True)
        shutil.copy(ordner / "fall.json", z / "fall.json")
        voll = art == "kennlinie" or (art == "ton" and name.endswith("_harm")) or name.endswith("_sprung_1k")
        if voll:
            shutil.copy(ordner / "daten.json", z / "daten.json")
    (ziel / "zusammenfassung.json").write_text(json.dumps(zus, separators=(",", ":"), ensure_ascii=False))
    print(f"{len(zus['faelle'])} Fälle nach {ziel}")


if __name__ == "__main__":
    main()
