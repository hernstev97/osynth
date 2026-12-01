#!/usr/bin/env python3
"""OSY-87 Teil 2: Pro-MB (Band 1 aktiv = 0.5), Pro-Q 4 dynamische Bänder (Manual = 11=0.0)
und Direktvergleich mit OSYNTH Kanal-EQ (`eigen:kanal-eq`). Ergänzt `zusammenfassung.json`.
"""
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
BIN = ROOT / "target/release/osynth-messplatz"
OUT = ROOT / "docs/messungen/messplatz/osy87"
HOME = Path.home()
PROMB = f"vst3:{HOME}/.vst3/yabridge/FabFilter Pro-MB.vst3"
PROQ4 = f"vst3:{HOME}/.vst3/yabridge/FabFilter Pro-Q 4.vst3"


def run_mp(args, label):
    r = subprocess.run([str(BIN)] + args, capture_output=True, text=True)
    if r.returncode != 0:
        print(f"[FEHLER] {label}: {r.stderr.strip()}", file=sys.stderr)
        return False, r.stdout
    return True, r.stdout


def load_json(p):
    with open(p, "r", encoding="utf-8") as f:
        return json.load(f)


def sprung_info(dj):
    sp = dj.get("spruenge", [])
    att = sp[0] if len(sp) > 0 else {}
    rel = sp[1] if len(sp) > 1 else {}
    g = dj.get("verlauf", {}).get("verstaerkung_db", [])
    return {
        "attack_t63_ms": round(att["t63_s"] * 1000.0, 3) if att.get("t63_s") is not None else None,
        "attack_t10_90_ms": round(att["t10_90_s"] * 1000.0, 3) if att.get("t10_90_s") is not None else None,
        "attack_g_ende_db": round(att["g_ende_db"], 3) if att.get("g_ende_db") is not None else None,
        "release_t63_ms": round(rel["t63_s"] * 1000.0, 3) if rel.get("t63_s") is not None else None,
        "release_t10_90_ms": round(rel["t10_90_s"] * 1000.0, 3) if rel.get("t10_90_s") is not None else None,
        "max_g_db": round(max(g), 3) if g else None,
        "min_g_db": round(min(g), 3) if g else None,
    }


def main():
    summary = load_json(OUT / "zusammenfassung.json")
    summary["promb"] = {}
    summary["proq4_dyn"] = {}
    summary["kanal_eq_dyn"] = {}

    # =========================================================================
    # 2. FabFilter Pro-MB (Band 1 State = 0.5 -> Enabled!)
    # =========================================================================
    print("=== 2. FabFilter Pro-MB (Band 1 Enabled) ===")
    promb_modes = []
    for m_i, m_v in [(0, "0.0"), (1, "0.5"), (2, "1.0")]:
        d = OUT / f"promb-mode-{m_i}"
        ok, _ = run_mp(
            [
                "messen", "frequenzgang", "--kandidat", PROMB,
                "--normiert", f"139={m_v}",
                "--normiert", "0=0.5",
                "--setze", "1=200 Hz",
                "--setze", "3=2000 Hz",
                "--laenge", "0.5", "--aus", str(d),
            ],
            f"promb mode {m_i}",
        )
        if ok:
            fj = load_json(d / "fall.json")
            dj = load_json(d / "daten.json")["ergebnis"]
            mode_txt = fj["kandidat"]["parameter"][0]["text"]
            band_txt = fj["kandidat"]["parameter"][1]["text"]
            max_dev = max(abs(x) for x in dj["betrag_db"])
            max_phase = max(abs(x) for x in dj["phase_grad"])
            promb_modes.append({
                "modus": mode_txt,
                "band1_state": band_txt,
                "latenz_samples": fj["latenz_gemeldet"],
                "latenz_ms": round(fj["latenz_gemeldet"] / 48.0, 3),
                "max_betrag_abw_db": round(max_dev, 4),
                "max_phase_grad": round(max_phase, 2),
            })
            print(f"  Modus {mode_txt:15s} (Band1={band_txt}): Latenz={fj['latenz_gemeldet']} ({fj['latenz_gemeldet']/48.0:.2f} ms), MaxBetrag={max_dev:.4f} dB, MaxPhase={max_phase:.2f}°")
    summary["promb"]["phasenmodi"] = promb_modes

    # Band 1 Kennlinie (200-2000 Hz, 1 kHz, Threshold -18 dB, Ratio 4:1, Range -12 dB)
    for knee_tag, knee_txt in [("hart_0db", "0.0 dB"), ("weich_24db", "24.0 dB")]:
        d = OUT / f"promb-kennlinie-{knee_tag}"
        ok, _ = run_mp(
            [
                "messen", "kennlinie", "--kandidat", PROMB,
                "--normiert", "0=0.5",
                "--setze", "1=200 Hz",
                "--setze", "3=2000 Hz",
                "--setze", "6=-18 dB",
                "--setze", "7=-12 dB",
                "--setze", "8=4:1",
                "--setze", f"11={knee_txt}",
                "--von", "-40", "--bis", "0", "--schritt", "2",
                "--einschwingen", "0.6", "--fenster", "0.1",
                "--aus", str(d),
            ],
            f"promb kennlinie {knee_tag}",
        )
        if ok:
            dj = load_json(d / "daten.json")["ergebnis"]
            pts = dj["punkte"]
            at_in = lambda target: round(min(pts, key=lambda p: abs(p["ein_dbfs"] - target))["aus_dbfs"], 2)
            summary["promb"][f"kennlinie_{knee_tag}"] = {
                "m36": at_in(-36), "m24": at_in(-24), "m18": at_in(-18), "m12": at_in(-12), "m6": at_in(-6), "0": at_in(0),
                "anpassung": dj.get("anpassung"),
            }
            print(f"  Pro-MB Kennlinie {knee_tag:10s}: -36→{at_in(-36)}, -24→{at_in(-24)}, -18→{at_in(-18)}, -12→{at_in(-12)}, -6→{at_in(-6)}, 0→{at_in(0)}")

    d = OUT / "promb-sprung"
    ok, _ = run_mp(
        [
            "messen", "sprung", "--kandidat", PROMB,
            "--normiert", "0=0.5",
            "--setze", "1=200 Hz",
            "--setze", "3=2000 Hz",
            "--setze", "6=-18 dB",
            "--setze", "7=-12 dB",
            "--setze", "8=4:1",
            "--setze", "11=0.0 dB",
            "--pegel", "-36,-6,-36",
            "--dauer", "0.2,0.6,0.8",
            "--aus", str(d),
        ],
        "promb sprung",
    )
    if ok:
        summary["promb"]["sprung"] = sprung_info(load_json(d / "daten.json")["ergebnis"])
        print(f"  Pro-MB Sprung: {summary['promb']['sprung']}")

    ok, out_txt = run_mp(["leistung", "--kandidat", PROMB, "--normiert", "0=0.5"], "promb cpu")
    if ok:
        summary["promb"]["cpu_1band"] = out_txt.strip()
        print(f"  Pro-MB CPU (1 Band aktiv): {out_txt.strip()}")

    # =========================================================================
    # 3. FabFilter Pro-Q 4: Dynamische Bänder (11=0.0 für manuelle Schwelle!)
    # =========================================================================
    print("\n=== 3. FabFilter Pro-Q 4 Dynamische Bänder (manuelle Schwelle) ===")
    for tag, dr_txt in [("cut_m9db", "-9 dB"), ("boost_p6db", "+6 dB")]:
        d = OUT / f"proq4-dyn-kennlinie-{tag}"
        ok, _ = run_mp(
            [
                "messen", "kennlinie", "--kandidat", PROQ4,
                "--setze", "0=Used",
                "--setze", "2=1000 Hz",
                "--setze", "3=0 dB",
                "--setze", "4=1",
                "--setze", f"9={dr_txt}",
                "--setze", "10=Dynamics Enabled",
                "--normiert", "11=0.0",
                "--setze", "12=-20 dB",
                "--von", "-40", "--bis", "0", "--schritt", "2",
                "--einschwingen", "0.6", "--fenster", "0.1",
                "--aus", str(d),
            ],
            f"proq4 dyn kennlinie {tag}",
        )
        if ok:
            dj = load_json(d / "daten.json")["ergebnis"]
            pts = dj["punkte"]
            at_in = lambda target: round(min(pts, key=lambda p: abs(p["ein_dbfs"] - target))["aus_dbfs"], 2)
            summary["proq4_dyn"][f"kennlinie_{tag}"] = {"m36": at_in(-36), "m24": at_in(-24), "m20": at_in(-20), "m14": at_in(-14), "m10": at_in(-10), "0": at_in(0)}
            print(f"  Pro-Q 4 Dyn {tag:10s}: -36→{at_in(-36)}, -24→{at_in(-24)}, -20→{at_in(-20)}, -14→{at_in(-14)}, -10→{at_in(-10)}, 0→{at_in(0)}")

    for speed_tag, att, rel in [("schnell", "10%", "10%"), ("mittel", "50%", "50%"), ("langsam", "90%", "90%")]:
        d = OUT / f"proq4-dyn-sprung-{speed_tag}"
        ok, _ = run_mp(
            [
                "messen", "sprung", "--kandidat", PROQ4,
                "--setze", "0=Used",
                "--setze", "2=1000 Hz",
                "--setze", "3=0 dB",
                "--setze", "4=1",
                "--setze", "9=-9 dB",
                "--setze", "10=Dynamics Enabled",
                "--normiert", "11=0.0",
                "--setze", "12=-20 dB",
                "--setze", f"13={att}",
                "--setze", f"14={rel}",
                "--pegel", "-36,-6,-36",
                "--dauer", "0.2,0.8,1.0",
                "--aus", str(d),
            ],
            f"proq4 dyn sprung {speed_tag}",
        )
        if ok:
            summary["proq4_dyn"][f"sprung_{speed_tag}"] = sprung_info(load_json(d / "daten.json")["ergebnis"])
            print(f"  Pro-Q 4 Dyn Sprung {speed_tag:7s}: {summary['proq4_dyn'][f'sprung_{speed_tag}']}")

    d = OUT / "proq4-dyn-harm"
    ok, _ = run_mp(
        [
            "messen", "harmonische", "--kandidat", PROQ4,
            "--setze", "0=Used",
            "--setze", "2=1000 Hz",
            "--setze", "3=0 dB",
            "--setze", "4=1",
            "--setze", "9=-9 dB",
            "--setze", "10=Dynamics Enabled",
            "--normiert", "11=0.0",
            "--setze", "12=-20 dB",
            "--frequenzen", "100,1000,5000",
            "--pegel", "-12,-6",
            "--aus", str(d),
        ],
        "proq4 dyn harm",
    )
    if ok:
        dj = load_json(d / "daten.json")["ergebnis"]
        summary["proq4_dyn"]["harmonische"] = [
            {"hz": round(t["frequenz_hz"], 1), "ein_dbfs": round(t["pegel_ein_dbfs"], 1), "thd_db": round(t["thd_db"], 2), "alias_db": round(t["alias_db"], 2)}
            for t in dj["toene"]
        ]
        print(f"  Pro-Q 4 Dyn Harm: {summary['proq4_dyn']['harmonische']}")

    # =========================================================================
    # 4. Gegenprobe: OSYNTH Kanal-EQ dynamisches Band (Band 1: 16..29)
    # 16=BENUTZT, 17=AN, 19=FREQUENZ, 20=GAIN, 21=Q, 24=DYNAMIK, 25=SCHWELLE, 26=SCHWELLE_AUTO
    # =========================================================================
    print("\n=== 4. Vergleich OSYNTH Kanal-EQ dynamisches Band ===")
    d_eq = OUT / "kanaleq-dyn-kennlinie-cut_m9db"
    ok_k, _ = run_mp(
        [
            "messen", "kennlinie", "--kandidat", "eigen:kanal-eq",
            "--normiert", "16=1",
            "--normiert", "17=1",
            "--setze", "19=1000",
            "--setze", "20=0",
            "--setze", "21=1",
            "--setze", "24=-9",
            "--setze", "25=-20",
            "--normiert", "26=0",
            "--von", "-40", "--bis", "0", "--schritt", "2",
            "--einschwingen", "0.6", "--fenster", "0.1",
            "--aus", str(d_eq),
        ],
        "kanaleq dyn kennlinie",
    )
    if ok_k:
        dj = load_json(d_eq / "daten.json")["ergebnis"]
        pts = dj["punkte"]
        at_in = lambda target: round(min(pts, key=lambda p: abs(p["ein_dbfs"] - target))["aus_dbfs"], 2)
        summary["kanal_eq_dyn"]["kennlinie_cut_m9db"] = {"m36": at_in(-36), "m24": at_in(-24), "m20": at_in(-20), "m14": at_in(-14), "m10": at_in(-10), "0": at_in(0)}
        print(f"  Kanal-EQ Dyn cut_m9db : -36→{at_in(-36)}, -24→{at_in(-24)}, -20→{at_in(-20)}, -14→{at_in(-14)}, -10→{at_in(-10)}, 0→{at_in(0)}")
        run_mp(["vergleichen", str(OUT / "proq4-dyn-kennlinie-cut_m9db"), str(d_eq), "--aus", str(OUT / "vergleich-proq4-kanaleq-dyn")], "vergleich eq dyn")

    d_eq_s = OUT / "kanaleq-dyn-sprung-mittel"
    ok_s, _ = run_mp(
        [
            "messen", "sprung", "--kandidat", "eigen:kanal-eq",
            "--normiert", "16=1",
            "--normiert", "17=1",
            "--setze", "19=1000",
            "--setze", "20=0",
            "--setze", "21=1",
            "--setze", "24=-9",
            "--setze", "25=-20",
            "--normiert", "26=0",
            "--pegel", "-36,-6,-36",
            "--dauer", "0.2,0.8,1.0",
            "--aus", str(d_eq_s),
        ],
        "kanaleq dyn sprung",
    )
    if ok_s:
        summary["kanal_eq_dyn"]["sprung_mittel"] = sprung_info(load_json(d_eq_s / "daten.json")["ergebnis"])
        print(f"  Kanal-EQ Dyn Sprung   : {summary['kanal_eq_dyn']['sprung_mittel']}")
        run_mp(["vergleichen", str(OUT / "proq4-dyn-sprung-mittel"), str(d_eq_s), "--aus", str(OUT / "vergleich-proq4-kanaleq-dyn-sprung")], "vergleich eq dyn sprung")

    with open(OUT / "zusammenfassung.json", "w", encoding="utf-8") as f:
        json.dump(summary, f, indent=2, ensure_ascii=False)
    print(f"\nAktualisiert: {OUT / 'zusammenfassung.json'}")


if __name__ == "__main__":
    main()
