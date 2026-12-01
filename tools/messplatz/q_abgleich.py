#!/usr/bin/env python3
"""Sucht für Fälle der Reihe „Pro-Q 4 gegen Kanal-EQ“ das Q, mit dem der Kanal-EQ die Kurve von
Pro-Q 4 am besten trifft (kleinste größte Abweichung des Betrags im Hörbereich, wo beide Kurven über −60 dB liegen).

Aufruf aus dem Repo, nach der Messreihe:
    python3 tools/messplatz/q_abgleich.py
Braucht target/release/osynth-messplatz. Gibt eine Tabelle (Tabulator-getrennt) aus:
    python3 tools/messplatz/q_abgleich.py > docs/messungen/messplatz/proq4-kanal-eq/q_abgleich.tsv
"""
import json
import math
import subprocess
import tempfile
from pathlib import Path

REIHE = Path("docs/messungen/messplatz/proq4-kanal-eq")
PROG = "target/release/osynth-messplatz"
def abweichung(fall, q, tmp):
    """Größte Abweichung (dB) des Kanal-EQ mit Güte q von der Messung an Pro-Q 4."""
    schritte = [s for s in fall["einstellung"]["kanal_eq"] if s["p"] != 21] + [{"p": 21, "text": f"{q:.6f}"}]
    aus = Path(tmp) / "eq"
    kommando = [PROG, "messen", "frequenzgang", "--kandidat", "eigen:kanal-eq", "--aus", str(aus), "--rate", str(fall.get("abtastrate", 48000))]
    for s in schritte:
        kommando += ["--setze", f"{s['p']}={s['text']}"]
    subprocess.run(kommando, check=True, capture_output=True)
    subprocess.run([PROG, "vergleichen", str(REIHE / fall["name"] / "proq4"), str(aus), "--aus", str(Path(tmp) / "v")], check=True, capture_output=True)
    v = json.loads((Path(tmp) / "v" / "vergleich.json").read_text())
    k = {x["name"]: x for x in v["kennzahlen"]}
    name = "Betrag, wo beide über −60 dB liegen: größte Abweichung"
    return k[name]["wert"], k[name]["bei"], k["Phase: größte Abweichung"]["wert"]


def main():
    reihe = json.loads((REIHE / "reihe.json").read_text())
    print("Fall\tQ Pro-Q 4\tAbweichung gleiche Anzeige (dB)\tAbweichung mit Q·0,7071 (dB)\tbei\tPhase mit Q·0,7071 (Grad)\tbestes Q Kanal-EQ\tFaktor\tAbweichung bestes Q (dB)\tbei\tPhase bestes Q (Grad)")
    with tempfile.TemporaryDirectory() as tmp:
        for fall in reihe["faelle"]:
            name = fall["name"]
            q0 = float(next(s["text"] for s in fall["einstellung"]["kanal_eq"] if s["p"] == 21))
            vorher = abweichung(fall, q0, tmp)[0]
            # Goldener Schnitt über log(Q) zwischen q0/4 und q0·4
            lo, hi = math.log(q0 / 4), math.log(min(q0 * 4, 40.0))
            g = (math.sqrt(5) - 1) / 2
            a, b = hi - g * (hi - lo), lo + g * (hi - lo)
            fa, fb = abweichung(fall, math.exp(a), tmp)[0], abweichung(fall, math.exp(b), tmp)[0]
            for _ in range(28):
                if fa < fb:
                    hi, b, fb = b, a, fa
                    a = hi - g * (hi - lo)
                    fa = abweichung(fall, math.exp(a), tmp)[0]
                else:
                    lo, a, fa = a, b, fb
                    b = lo + g * (hi - lo)
                    fb = abweichung(fall, math.exp(b), tmp)[0]
            q = math.exp((lo + hi) / 2)
            d, wo, phase = abweichung(fall, q, tmp)
            fest = abweichung(fall, q0 / math.sqrt(2), tmp)
            print(f"{name}\t{q0:g}\t{vorher:.3f}\t{fest[0]:.4f}\t{fest[1]}\t{fest[2]:.2f}\t{q:.4f}\t{q / q0:.4f}\t{d:.4f}\t{wo}\t{phase:.2f}", flush=True)


if __name__ == "__main__":
    main()
