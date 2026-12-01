#!/usr/bin/env python3
"""OSY-87: Offline-Messreihe für FabFilter Pro-L 2, Pro-MB und Pro-Q 4 (dynamische Bänder)
sowie Vergleich der dynamischen EQ-Bänder mit OSYNTH Kanal-EQ über `osynth-messplatz`.
Kein Ton, vollständig offline, reproduzierbar.
"""
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
BIN = ROOT / "target/release/osynth-messplatz"
OUT = ROOT / "docs/messungen/messplatz/osy87"
HOME = Path.home()
PROL2 = f"vst3:{HOME}/.vst3/yabridge/FabFilter Pro-L 2.vst3"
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
    OUT.mkdir(parents=True, exist_ok=True)
    summary = {"prol2": {}, "promb": {}, "proq4_dyn": {}, "kanal_eq_dyn": {}}

    # =========================================================================
    # 1. FabFilter Pro-L 2
    # =========================================================================
    print("=== 1. FabFilter Pro-L 2 ===")

    styles = []
    for i in range(8):
        v = f"{i/7:.6f}"
        d = OUT / f"prol2-style-{i}-fg"
        ok, _ = run_mp(
            ["messen", "frequenzgang", "--kandidat", PROL2, "--normiert", f"1={v}", "--laenge", "0.2", "--aus", str(d)],
            f"prol2 style {i}",
        )
        if ok:
            fj = load_json(d / "fall.json")
            name = fj["kandidat"]["parameter"][0]["text"]
            lat = fj["latenz_gemeldet"]
            styles.append({"index": i, "normiert": round(i / 7, 6), "name": name, "latenz_samples": lat, "latenz_ms": round(lat / 48.0, 3)})
            print(f"  Style {i}: {name:12s} | Latenz = {lat} Samples ({lat/48.0:.2f} ms)")
    summary["prol2"]["stile"] = styles

    # True Peak Off vs On Latenz bei Transparent und Modern
    tp_lat = []
    for style_name, style_v in [("Transparent", "0.0"), ("Modern", f"{5/7:.6f}")]:
        for tp_name, tp_v in [("TP_Off", "0.0"), ("TP_On", "1.0")]:
            for os_i, os_v in [(0, "0.0"), (2, "0.4"), (3, "0.6")]:
                d = OUT / f"prol2-lat-{style_name.lower()}-{tp_name.lower()}-{os_i}"
                ok, _ = run_mp(
                    [
                        "messen", "frequenzgang", "--kandidat", PROL2,
                        "--normiert", f"1={style_v}",
                        "--normiert", f"10={tp_v}",
                        "--normiert", f"9={os_v}",
                        "--laenge", "0.2", "--aus", str(d),
                    ],
                    f"prol2 lat {style_name} {tp_name} {os_i}",
                )
                if ok:
                    fj = load_json(d / "fall.json")
                    os_txt = fj["kandidat"]["parameter"][2]["text"]
                    lat = fj["latenz_gemeldet"]
                    tp_lat.append({"stil": style_name, "true_peak": tp_name, "oversampling": os_txt, "latenz_samples": lat, "latenz_ms": round(lat / 48.0, 3)})
                    print(f"  {style_name:11s} {tp_name:6s} OS={os_txt:4s} | Latenz = {lat} Samples ({lat/48.0:.2f} ms)")
    summary["prol2"]["latenz_matrix"] = tp_lat

    # DC-Filter Aus vs An
    for dc_tag, dc_v in [("aus", "0.0"), ("an", "1.0")]:
        d = OUT / f"prol2-dc-{dc_tag}"
        ok, _ = run_mp(
            ["messen", "frequenzgang", "--kandidat", PROL2, "--normiert", "1=0.0", "--normiert", f"13={dc_v}", "--laenge", "1.0", "--aus", str(d)],
            f"prol2 dc {dc_tag}",
        )
        if ok:
            dj = load_json(d / "daten.json")["ergebnis"]
            hz, db = dj["frequenz_hz"], dj["betrag_db"]
            at = lambda target: round(db[min(range(len(hz)), key=lambda k: abs(hz[k] - target))], 4)
            summary["prol2"][f"dc_{dc_tag}"] = {"10Hz": at(10), "20Hz": at(20), "50Hz": at(50), "1kHz": at(1000), "20kHz": at(20000)}
            print(f"  DC-Filter {dc_tag:3s}: {summary['prol2'][f'dc_{dc_tag}']}")

    # Statische Kennlinie (-30..0 dBFS, Gain +12 dB, Output -1.0 dBTP) für 5 Stile
    kenn = {}
    for st_name, st_v in [("Transparent", "0.0"), ("Punchy", f"{1/7:.6f}"), ("Dynamic", f"{2/7:.6f}"), ("Aggressive", f"{4/7:.6f}"), ("Modern", f"{5/7:.6f}"), ("Safe", "1.0")]:
        d = OUT / f"prol2-kennlinie-{st_name.lower()}"
        ok, _ = run_mp(
            [
                "messen", "kennlinie", "--kandidat", PROL2,
                "--normiert", f"1={st_v}",
                "--setze", "0=+12 dB",
                "--setze", "18=-1.0 dBTP",
                "--von", "-30", "--bis", "0", "--schritt", "2",
                "--einschwingen", "0.5", "--fenster", "0.1",
                "--aus", str(d),
            ],
            f"prol2 kennlinie {st_name}",
        )
        if ok:
            dj = load_json(d / "daten.json")["ergebnis"]
            pts = dj["punkte"]
            at_in = lambda target: round(min(pts, key=lambda p: abs(p["ein_dbfs"] - target))["aus_dbfs"], 3)
            max_out = round(max(p["aus_dbfs"] for p in pts), 3)
            kenn[st_name] = {
                "aus_bei_m24": at_in(-24),
                "aus_bei_m14": at_in(-14),
                "aus_bei_m12": at_in(-12),
                "aus_bei_m6": at_in(-6),
                "aus_bei_0": at_in(0),
                "max_aus_dbfs": max_out,
                "anpassung": dj.get("anpassung"),
            }
            print(f"  Kennlinie {st_name:11s}: -24→{at_in(-24):.2f} | -14→{at_in(-14):.2f} | -12→{at_in(-12):.2f} | -6→{at_in(-6):.2f} | 0→{at_in(0):.2f} (Max {max_out:.2f})")
    summary["prol2"]["kennlinie_12db_m1dbtp"] = kenn

    # Harmonische & Aliasing: Oversampling Off vs 2x vs 4x vs 8x (Gain +12 dB)
    harm = {}
    for st_name, st_v in [("Transparent", "0.0"), ("Modern", f"{5/7:.6f}"), ("Aggressive", f"{4/7:.6f}"), ("Safe", "1.0")]:
        for os_tag, os_v in [("Off", "0.0"), ("2x", "0.2"), ("4x", "0.4"), ("8x", "0.6")]:
            if st_name != "Modern" and os_tag not in ("Off", "4x"):
                continue
            key = f"{st_name}_{os_tag}"
            d = OUT / f"prol2-harm-{key.lower()}"
            ok, _ = run_mp(
                [
                    "messen", "harmonische", "--kandidat", PROL2,
                    "--normiert", f"1={st_v}",
                    "--normiert", f"9={os_v}",
                    "--setze", "0=+12 dB",
                    "--setze", "18=-1.0 dBTP",
                    "--frequenzen", "100,1000,5000",
                    "--pegel", "-6,0",
                    "--aus", str(d),
                ],
                f"prol2 harm {key}",
            )
            if ok:
                dj = load_json(d / "daten.json")["ergebnis"]
                toene = [
                    {
                        "hz": round(t["frequenz_hz"], 1),
                        "ein_dbfs": round(t["pegel_ein_dbfs"], 1),
                        "thd_db": round(t["thd_db"], 2),
                        "thd_n_db": round(t["thd_n_db"], 2),
                        "alias_db": round(t["alias_db"], 2),
                    }
                    for t in dj["toene"]
                ]
                harm[key] = toene
                p1 = next((x for x in toene if abs(x["hz"] - 1000) < 50 and x["ein_dbfs"] == -6.0), None)
                p5 = next((x for x in toene if abs(x["hz"] - 5000) < 100 and x["ein_dbfs"] == -6.0), None)
                if p1 and p5:
                    print(f"  Harm {key:15s}: 1kHz@-6 THD={p1['thd_db']:.1f} Alias={p1['alias_db']:.1f} | 5kHz@-6 THD={p5['thd_db']:.1f} Alias={p5['alias_db']:.1f}")
    summary["prol2"]["harmonische"] = harm

    # Sprungantwort Pro-L 2 (-24 -> -2 -> -24 dBFS, Gain +12 dB, Output -1 dBTP)
    spruenge = {}
    for st_name, st_v, la in [
        ("Transparent_0ms", "0.0", "0.0 ms"),
        ("Transparent_0.2ms", "0.0", "0.2 ms"),
        ("Transparent_2ms", "0.0", "2.0 ms"),
        ("Modern_default", f"{5/7:.6f}", "0.18 ms"),
        ("Dynamic_default", f"{2/7:.6f}", "0.18 ms"),
        ("Safe_default", "1.0", "0.18 ms"),
    ]:
        d = OUT / f"prol2-sprung-{st_name.lower().replace('.', '_')}"
        ok, _ = run_mp(
            [
                "messen", "sprung", "--kandidat", PROL2,
                "--normiert", f"1={st_v}",
                "--setze", f"2={la}",
                "--setze", "0=+12 dB",
                "--setze", "18=-1.0 dBTP",
                "--pegel", "-24,-2,-24",
                "--dauer", "0.2,0.5,0.8",
                "--aus", str(d),
            ],
            f"prol2 sprung {st_name}",
        )
        if ok:
            dj = load_json(d / "daten.json")["ergebnis"]
            spruenge[st_name] = sprung_info(dj)
            print(f"  Sprung {st_name:18s}: {spruenge[st_name]}")
    summary["prol2"]["spruenge"] = spruenge

    # CPU-Leistung Pro-L 2
    for tag, os_v in [("Off", "0.0"), ("4x", "0.4")]:
        ok, out_txt = run_mp(["leistung", "--kandidat", PROL2, "--normiert", f"9={os_v}"], f"prol2 cpu {tag}")
        if ok:
            summary["prol2"][f"cpu_{tag}"] = out_txt.strip()
            print(f"  CPU OS={tag}: {out_txt.strip()}")

    # =========================================================================
    # 2. FabFilter Pro-MB
    # =========================================================================
    print("\n=== 2. FabFilter Pro-MB ===")
    promb_modes = []
    for m_i, m_v in [(0, "0.0"), (1, "0.5"), (2, "1.0")]:
        d = OUT / f"promb-mode-{m_i}"
        ok, _ = run_mp(
            [
                "messen", "frequenzgang", "--kandidat", PROMB,
                "--normiert", f"139={m_v}",
                "--normiert", "0=0.0",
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
            promb_modes.append({
                "modus": mode_txt,
                "band1_state": band_txt,
                "latenz_samples": fj["latenz_gemeldet"],
                "latenz_ms": round(fj["latenz_gemeldet"] / 48.0, 3),
                "max_betrag_abw_db": round(max_dev, 4),
            })
            print(f"  Modus {mode_txt:15s} (Band1={band_txt}): Latenz={fj['latenz_gemeldet']} ({fj['latenz_gemeldet']/48.0:.2f} ms), MaxAbw={max_dev:.4f} dB")
    summary["promb"]["phasenmodi"] = promb_modes

    # Band 1 Kennlinie (200-2000 Hz, 1 kHz Sinus, Threshold -18 dB, Ratio 4:1, Range -12 dB)
    for knee_tag, knee_txt in [("hart_0db", "0.0 dB"), ("weich_24db", "24.0 dB")]:
        d = OUT / f"promb-kennlinie-{knee_tag}"
        ok, _ = run_mp(
            [
                "messen", "kennlinie", "--kandidat", PROMB,
                "--normiert", "0=0.0",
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
                "m30": at_in(-30), "m18": at_in(-18), "m6": at_in(-6), "0": at_in(0),
                "anpassung": dj.get("anpassung"),
            }
            print(f"  Pro-MB Kennlinie {knee_tag}: -30→{at_in(-30)}, -18→{at_in(-18)}, -6→{at_in(-6)}, 0→{at_in(0)}")

    d = OUT / "promb-sprung"
    ok, _ = run_mp(
        [
            "messen", "sprung", "--kandidat", PROMB,
            "--normiert", "0=0.0",
            "--setze", "1=200 Hz",
            "--setze", "3=2000 Hz",
            "--setze", "6=-18 dB",
            "--setze", "7=-12 dB",
            "--setze", "8=4:1",
            "--pegel", "-36,-6,-36",
            "--dauer", "0.2,0.6,0.8",
            "--aus", str(d),
        ],
        "promb sprung",
    )
    if ok:
        summary["promb"]["sprung"] = sprung_info(load_json(d / "daten.json")["ergebnis"])
        print(f"  Pro-MB Sprung: {summary['promb']['sprung']}")

    ok, out_txt = run_mp(["leistung", "--kandidat", PROMB, "--normiert", "0=0.0"], "promb cpu")
    if ok:
        summary["promb"]["cpu_1band"] = out_txt.strip()
        print(f"  Pro-MB CPU (1 Band): {out_txt.strip()}")

    # =========================================================================
    # 3. FabFilter Pro-Q 4: Dynamische Bänder + Vergleich mit eigen:kanal-eq
    # =========================================================================
    print("\n=== 3. FabFilter Pro-Q 4 Dynamische Bänder ===")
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
                "--setze", "11=Dynamics Manual",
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
            summary["proq4_dyn"][f"kennlinie_{tag}"] = {"m36": at_in(-36), "m20": at_in(-20), "m10": at_in(-10), "0": at_in(0)}
            print(f"  Pro-Q 4 Dyn {tag:10s}: -36→{at_in(-36)}, -20→{at_in(-20)}, -10→{at_in(-10)}, 0→{at_in(0)}")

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
                "--setze", "11=Dynamics Manual",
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
            "--setze", "11=Dynamics Manual",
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

    # Gegenprobe: eigener OSYNTH Kanal-EQ mit demselben dynamischen Band (1 kHz, Q=1, Bereich -9 dB, Schwelle -20 dB)
    # Parameter-IDs von eigen:kanal-eq abfragen für Band 1 dynamisch
    ok, eq_params = run_mp(["parameter", "eigen:kanal-eq"], "kanal-eq param")
    if ok:
        (OUT / "kanaleq-parameter.txt").write_text(eq_params, encoding="utf-8")
        # Band 1: 16=an, 19=freq, 20=gain, 21=q, 23=dyn_bereich, 24=dyn_auto, 25=dyn_schwelle
        d_eq = OUT / "kanaleq-dyn-kennlinie-cut_m9db"
        ok_k, _ = run_mp(
            [
                "messen", "kennlinie", "--kandidat", "eigen:kanal-eq",
                "--setze", "19=1000",
                "--setze", "20=0",
                "--setze", "21=1",
                "--setze", "23=-9",
                "--setze", "24=0",
                "--setze", "25=-20",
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
            summary["kanal_eq_dyn"]["kennlinie_cut_m9db"] = {"m36": at_in(-36), "m20": at_in(-20), "m10": at_in(-10), "0": at_in(0)}
            print(f"  Kanal-EQ Dyn cut_m9db : -36→{at_in(-36)}, -20→{at_in(-20)}, -10→{at_in(-10)}, 0→{at_in(0)}")
            # Direktvergleich Pro-Q 4 vs Kanal-EQ
            run_mp(["vergleichen", str(OUT / "proq4-dyn-kennlinie-cut_m9db"), str(d_eq), "--aus", str(OUT / "vergleich-proq4-kanaleq-dyn")], "vergleich eq dyn")

        d_eq_s = OUT / "kanaleq-dyn-sprung-mittel"
        ok_s, _ = run_mp(
            [
                "messen", "sprung", "--kandidat", "eigen:kanal-eq",
                "--setze", "19=1000",
                "--setze", "20=0",
                "--setze", "21=1",
                "--setze", "23=-9",
                "--setze", "24=0",
                "--setze", "25=-20",
                "--pegel", "-36,-6,-36",
                "--dauer", "0.2,0.8,1.0",
                "--aus", str(d_eq_s),
            ],
            "kanaleq dyn sprung",
        )
        if ok_s:
            summary["kanal_eq_dyn"]["sprung_mittel"] = sprung_info(load_json(d_eq_s / "daten.json")["ergebnis"])
            print(f"  Kanal-EQ Dyn Sprung   : {summary['kanal_eq_dyn']['sprung_mittel']}")

    with open(OUT / "zusammenfassung.json", "w", encoding="utf-8") as f:
        json.dump(summary, f, indent=2, ensure_ascii=False)
    print(f"\nFertig! Zusammenfassung in {OUT / 'zusammenfassung.json'}")


if __name__ == "__main__":
    main()
