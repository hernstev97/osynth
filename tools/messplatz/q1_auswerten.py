#!/usr/bin/env python3
"""Abgleich Q1 (OSY-59): Kanal-EQ gegen die gespeicherten Messdaten des Originals.

  python3 tools/messplatz/reihe_q1_referenz.py eigen
  target/release/osynth-messplatz reihe target/messplatz/q1/eigen/reihe.json
  python3 tools/messplatz/q1_auswerten.py

Je Fall der Referenzreihe (`docs/messungen/messplatz/q1-eq-filter-phase/referenz/`) ruft das
Skript `osynth-messplatz vergleichen` auf (Original gegen Kanal-EQ, kein Plugin wird geladen)
und sammelt die Kennzahlen:

  docs/messungen/messplatz/q1-eq-filter-phase/abgleich.tsv     alle Fälle
  docs/messungen/messplatz/q1-eq-filter-phase/bilder/          Vergleichsbilder ausgewählter Fälle
  docs/messungen/messplatz/q1-eq-filter-phase/obertoene.tsv    Charakter: Obertöne beider Geräte

Die vollständigen Vergleiche (je Fall `vergleich.md` mit drei Bildern) liegen unter
`target/messplatz/q1/vergleich/`.
"""
import json
import shutil
import subprocess
from pathlib import Path

ZIEL = Path("docs/messungen/messplatz/q1-eq-filter-phase")
REF = ZIEL / "referenz"
EIGEN = Path("target/messplatz/q1/eigen")
VERGL = Path("target/messplatz/q1/vergleich")
PROGRAMM = "target/release/osynth-messplatz"

# Fälle, deren Bilder in den Bericht kommen
BILDER = [
    "glocke_1000hz_+6db_q1_24dbokt_np", "glocke_1000hz_+6db_q4_96dbokt_np", "kerbe_1000hz_q1_48dbokt_np", "bandpass_1000hz_q1_96dbokt_np",
    "tiefenshelf_1000hz_+6db_q4_24dbokt_np", "hochpass_1000hz_q4_48dbokt_np", "kippshelf_1000hz_+6db_q1_12dbokt_np", "kippshelf_1000hz_+6db_q1_96dbokt_np",
    "flachkippe_1000hz_+6db_q1_12dbokt_np", "allpass_1000hz_q1_24dbokt_np", "tiefpass_1000hz_q1_steilwand_np", "hochpass_1000hz_q1_steilwand_np",
    "tiefpass_10000hz_q1_steilwand_np", "glocke_10000hz_+6db_q1_12dbokt_zl", "glocke_10000hz_+6db_q1_12dbokt_np", "glocke_18000hz_+6db_q1_12dbokt_np",
    "tiefpass_8000hz_q1_24dbokt_np", "tiefpass_8000hz_q1_24dbokt_zl", "glocke_100hz_+12db_q4_12dbokt_lp_low", "glocke_100hz_+12db_q4_12dbokt_lp_maximum",
    "hochpass_30hz_q1_48dbokt_lp_medium", "tiefpass_10000hz_q1_steilwand_lp_medium", "glocke_1000hz_+12db_q1_12dbokt_zl_autogain",
    "hochpass_1000hz_q1_24dbokt_zl_autogain", "glocke_1000hz_+6db_q1_18dbokt_np", "bandpass_1000hz_q1_6dbokt_np",
]


def kennzahl(v, name):
    for k in v["kennzahlen"]:
        if k["name"] == name:
            return k["wert"], k["bei"]
    return None, ""


def main():
    VERGL.mkdir(parents=True, exist_ok=True)
    (ZIEL / "bilder").mkdir(parents=True, exist_ok=True)
    zeilen = ["fall\tlatenz_original\tlatenz_eigen\tbetrag_max_db\tbei\tbetrag_rms_db\tphase_max_grad\tbei_phase"]
    toene = ["fall\tfrequenz_hz\tpegel_dbfs\tgeraet\tverstaerkung_db\th2_dbc\th3_dbc\th4_dbc\th5_dbc\trest_db"]
    fehlt = []
    for ref in sorted(p for p in REF.iterdir() if p.is_dir()):
        fall = ref.name
        a, b = ref / "proq4", EIGEN / fall / "kanal_eq"
        if not (b / "daten.json").exists():
            fehlt.append(fall)
            continue
        da, db = json.loads((a / "daten.json").read_text()), json.loads((b / "daten.json").read_text())
        if da["ergebnis"]["art"] == "harmonische":
            for name, d in (("original", da), ("eigen", db)):
                for t in d["ergebnis"]["toene"]:
                    h = {x["ordnung"]: x["pegel_dbc"] for x in t["harmonische"]}
                    toene.append(
                        f"{fall}\t{t['frequenz_hz']:.0f}\t{t['pegel_ein_dbfs']:.0f}\t{name}\t{t['verstaerkung_db']:.3f}\t"
                        + "\t".join(f"{h.get(n, -400.0):.1f}" for n in (2, 3, 4, 5)) + f"\t{t['rest_db']:.1f}"
                    )
            continue
        aus = VERGL / fall
        r = subprocess.run([PROGRAMM, "vergleichen", str(a), str(b), "--aus", str(aus)], capture_output=True, text=True)
        if r.returncode != 0:
            fehlt.append(f"{fall}: {r.stderr.strip()[:200]}")
            continue
        v = json.loads((aus / "vergleich.json").read_text())
        bmax, bei = kennzahl(v, "Betrag, wo beide über −60 dB liegen: größte Abweichung")
        brms, _ = kennzahl(v, "Betrag, wo beide über −60 dB liegen: mittlere Abweichung (RMS)")
        pmax, pbei = kennzahl(v, "Phase: größte Abweichung")
        zeilen.append(
            f"{fall}\t{da['fall']['latenz_gemeldet']}\t{db['fall']['latenz_gemeldet']}\t{bmax:.4f}\t{bei}\t{brms:.4f}\t{pmax:.3f}\t{pbei}"
        )
        if fall in BILDER:
            for bild in ("betrag", "phase"):
                shutil.copy(aus / f"{bild}.svg", ZIEL / "bilder" / f"{fall}_{bild}.svg")
    (ZIEL / "abgleich.tsv").write_text("\n".join(zeilen) + "\n", encoding="utf-8")
    (ZIEL / "obertoene.tsv").write_text("\n".join(toene) + "\n", encoding="utf-8")
    print(f"{len(zeilen) - 1} Fälle verglichen, {len(toene) - 1} Töne; ohne Messung am Kanal-EQ: {fehlt}")


def zweiter_lauf():
    """Zweite Referenzreihe (`referenz2/`): Zwischenflanken, Steilwand, Vor-Echo, Charakter fein, Kanalwege."""
    ref, eigen, vergl = ZIEL / "referenz2", Path("target/messplatz/q1/eigen2"), Path("target/messplatz/q1/vergleich2")
    vergl.mkdir(parents=True, exist_ok=True)
    gang = ["fall\tausgang\tlatenz_original\tlatenz_eigen\tbetrag_max_db\tbei\tphase_max_grad"]
    echo = ["fall\tlatenz\tvor_latenz_energie_original_db\tvor_latenz_energie_eigen_db\tvorschwingen_60_original_ms\tvorschwingen_60_eigen_ms\tvorschwingen_100_original_ms\tvorschwingen_100_eigen_ms"]
    toene = ["fall\tfrequenz_hz\tpegel_dbfs\tgeraet\tverstaerkung_db\th2_dbc\th3_dbc\th4_dbc\th5_dbc\trest_db\talias_db"]
    alias = ["fall\tgeraet\tpegel_dbfs\tfrequenz_hz\talias_dbc"]
    for r in sorted(p for p in ref.iterdir() if p.is_dir()):
        fall = r.name
        for unter in ("", "seite", "rechts"):
            a, b = r / "proq4" / unter, eigen / fall / "kanal_eq" / unter
            if not (a / "daten.json").exists() or not (b / "daten.json").exists():
                continue
            da, db = json.loads((a / "daten.json").read_text()), json.loads((b / "daten.json").read_text())
            art = da["ergebnis"]["art"]
            if art == "frequenzgang":
                aus = vergl / fall / (unter or "haupt")
                if subprocess.run([PROGRAMM, "vergleichen", str(a), str(b), "--aus", str(aus)], capture_output=True, text=True).returncode != 0:
                    continue
                v = json.loads((aus / "vergleich.json").read_text())
                bmax, bei = kennzahl(v, "Betrag, wo beide über −60 dB liegen: größte Abweichung")
                if bmax is None:
                    bmax, bei = kennzahl(v, "Betrag: größte Abweichung")
                pmax, _ = kennzahl(v, "Phase: größte Abweichung")
                gang.append(f"{fall}\t{unter or 'erster'}\t{da['fall']['latenz_gemeldet']}\t{db['fall']['latenz_gemeldet']}\t{bmax:.4f}\t{bei}\t{pmax:.3f}")
                if unter == "" and fall in BILDER2:
                    shutil.copy(aus / "betrag.svg", ZIEL / "bilder" / f"{fall}_betrag.svg")
            elif art == "vorecho" and unter == "":
                ea, eb = da["ergebnis"], db["ergebnis"]

                def dauer(e, schwelle):
                    return 1000.0 * e["breit"]["vor_s"][e["schwellen_db"].index(schwelle)]

                echo.append(
                    f"{fall}\t{da['fall']['latenz_gemeldet']}\t{ea['vor_latenz_energie_db']:.2f}\t{eb['vor_latenz_energie_db']:.2f}\t"
                    f"{dauer(ea, ea['schwellen_db'][0]):.3f}\t{dauer(eb, eb['schwellen_db'][0]):.3f}\t{dauer(ea, ea['schwellen_db'][-1]):.3f}\t{dauer(eb, eb['schwellen_db'][-1]):.3f}"
                )
            elif art == "harmonische" and unter == "":
                for name, d in (("original", da), ("eigen", db)):
                    for t in d["ergebnis"]["toene"]:
                        h = {x["ordnung"]: x["pegel_dbc"] for x in t["harmonische"]}
                        toene.append(
                            f"{fall}\t{t['frequenz_hz']:.0f}\t{t['pegel_ein_dbfs']:.0f}\t{name}\t{t['verstaerkung_db']:.3f}\t"
                            + "\t".join(f"{h.get(n, -400.0):.1f}" for n in (2, 3, 4, 5)) + f"\t{t['rest_db']:.1f}\t{t['alias_db']:.1f}"
                        )
            elif art == "aliasprofil" and unter == "":
                for name, d in (("original", da), ("eigen", db)):
                    for stufe in d["ergebnis"]["pegel"]:
                        for hz, al in zip(stufe["frequenz_hz"], stufe["alias_db"]):
                            alias.append(f"{fall}\t{name}\t{stufe['pegel_ein_dbfs']:.0f}\t{hz:.0f}\t{al:.1f}")
    for name, zeilen in (("abgleich2.tsv", gang), ("vorecho.tsv", echo), ("obertoene2.tsv", toene), ("aliasprofil.tsv", alias)):
        (ZIEL / name).write_text("\n".join(zeilen) + "\n", encoding="utf-8")
    print(f"zweiter Lauf: {len(gang) - 1} Frequenzgänge, {len(echo) - 1} Vor-Echo-Fälle, {len(toene) - 1} Töne, {len(alias) - 1} Alias-Punkte")


# Fälle des zweiten Laufs, deren Bilder in den Bericht kommen
BILDER2 = [
    "glocke_1000hz_+6db_q1_18dbokt_np", "glocke_1000hz_+24db_q1_18dbokt_np", "kerbe_1000hz_q4_18dbokt_np", "bandpass_1000hz_q4_18dbokt_np",
    "bandpass_1000hz_q4_6dbokt_np", "tiefpass_14000hz_q1_steilwand_np", "tiefpass_18000hz_q1_steilwand_np", "tiefpass_14000hz_q1_steilwand_zl",
]

if __name__ == "__main__":
    main()
    zweiter_lauf()
