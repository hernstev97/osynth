#!/usr/bin/env python3
"""OSY-62: Black-Box-Vergleich Pro-C 3 gegen OSYNTH Kompressor über osynth-messplatz.

Nur Audio rein → Audio raus (Messreihe des Messplatzes). Nichts am Plugin wird gelesen außer
seiner Parameterliste und seinen Ausgangssamples.

    python3 tools/messplatz/proc3_vergleich.py messen  proc3   <ordner>
    python3 tools/messplatz/proc3_vergleich.py messen  vorher  <ordner>   # alte 7 Schaltungen
    python3 tools/messplatz/proc3_vergleich.py messen  nachher <ordner>   # neue 8 Stile
    python3 tools/messplatz/proc3_vergleich.py kennzahlen <ordner> <kandidat> > kennzahlen.json
    python3 tools/messplatz/proc3_vergleich.py tabelle proc3.json vorher.json nachher.json

Gleiche Fallliste für alle Kandidaten: Schwelle −24 dB, 4:1, Knie 0, Attack 10 ms, Release
100 ms (Kennlinie zusätzlich −30 dB / 10:1 / Knie 12 dB), Sprünge −40 → −6 dBFS (30 ms und 2 s,
Auto-Release aus und an), schneller Sprung (1 ms / 50 ms), Frequenzgang bei 1:1, Detektor-
Gewichtung (Pegelminderung bei 50 Hz … 6 kHz), Obertöne unter Kompression (−10 dBFS, Schwelle
−26 dB) und Aliasprofil.
"""
import json
import math
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
MESSPLATZ = ROOT / "target/release/osynth-messplatz"
PROC3 = "vst3:/home/stevenh/.vst3/yabridge/FabFilter Pro-C 3.vst3"

# Pro-C 3: Stil-Index (Style, 14 Stufen) → Kurzname. Upward/TTM fehlen (Aufwärtskompression,
# eigene Klasse), der Rest wird gemessen.
PROC3_STILE = [
    (0, "clean", "Clean"), (1, "versatile", "Versatile"), (2, "smooth", "Smooth"), (3, "punch", "Punch"),
    (6, "opel", "Op-El"), (7, "varimu", "Vari-Mu"), (8, "classic", "Classic"), (9, "opto", "Opto"),
    (10, "vocal", "Vocal"), (11, "mastering", "Mastering"), (12, "bus", "Bus"), (13, "pumping", "Pumping"),
]
VORHER = [
    ("digital", "Klar Digital"), ("studio_vca", "VCA Studio"), ("studio_fet", "FET Studio"), ("klassik_vca", "VCA Klassik"),
    ("bus_vca", "VCA Bus"), ("vintage_fet", "FET Vintage"), ("opto_alt", "Opto Röhre"),
]
NACHHER = [
    ("klar", "Klar"), ("klassik", "Klassik"), ("opto", "Opto"), ("gesang", "Gesang"),
    ("master", "Master"), ("bus", "Bus"), ("punch", "Punch"), ("pumpen", "Pumpen"),
]
# Welcher Pro-C-3-Stil ist Vorbild welches OSYNTH-Stils, und welche alte Schaltung lädt per
# Serde-Alias in welchen neuen Stil (für die Spalte „vorher“).
VORBILD = {"klar": "clean", "klassik": "classic", "opto": "opto", "gesang": "vocal", "master": "mastering",
           "bus": "bus", "punch": "punch", "pumpen": "pumping"}
ALT = {"klar": "digital", "klassik": "studio_vca", "opto": "opto_alt", "gesang": None, "master": None,
       "bus": "bus_vca", "punch": "klassik_vca", "pumpen": "vintage_fet"}

DETEKTOR = [(960, "50hz", 50), (480, "100hz", 100), (48, "1khz", 1000), (12, "4khz", 4000), (8, "6khz", 6000)]


def proc3_einst(idx, schwelle, ratio, knie, attack, release, auto):
    return [
        {"p": 0, "normiert": idx / 13.0},
        {"p": 1, "text": f"{schwelle:g} dB"},
        {"p": 4, "text": f"{ratio:g}:1"},
        {"p": 5, "text": f"{knie:g} dB"},
        {"p": 7, "text": f"{attack:g} ms"},
        {"p": 8, "text": f"{release:g} ms"},
        {"p": 9, "normiert": 1.0 if auto else 0.0},
    ]


def osynth_einst(name, schwelle, ratio, knie, attack, release, auto):
    # Knie: Regler 0…1 entspricht 0…30 dB (KNIE_MAX_DB)
    return [
        {"p": 0, "text": name},
        {"p": 1, "text": f"{schwelle:g}"},
        {"p": 2, "text": f"{ratio:g}"},
        {"p": 4, "text": f"{knie / 30.0:g}"},
        {"p": 5, "text": f"{attack:g}"},
        {"p": 6, "text": f"{release:g}"},
        {"p": 7, "text": "An" if auto else "Aus"},
    ]


def faelle_fuer(slug, einst):
    """einst(schwelle, ratio, knie, attack, release, auto) → Schritte des Kandidaten."""
    f = []
    kl = {"art": "kennlinie", "von_dbfs": -50.0, "bis_dbfs": 0.0, "schritt_db": 2.0, "einschwingen_s": 0.5, "fenster_s": 0.05}
    f.append(("kl_r4_k0", kl, einst(-24, 4, 0, 10, 100, False)))
    f.append(("kl_r10_k12", kl, einst(-30, 10, 12, 10, 100, False)))
    kurz = {"art": "sprung", "pegel_dbfs": [-40.0, -6.0, -40.0], "dauer_s": [0.25, 0.03, 1.2]}
    lang = {"art": "sprung", "pegel_dbfs": [-40.0, -6.0, -40.0], "dauer_s": [0.25, 2.0, 2.5]}
    f.append(("spr_kurz_man", kurz, einst(-24, 4, 0, 10, 100, False)))
    f.append(("spr_lang_man", lang, einst(-24, 4, 0, 10, 100, False)))
    f.append(("spr_kurz_auto", kurz, einst(-24, 4, 0, 10, 100, True)))
    f.append(("spr_lang_auto", lang, einst(-24, 4, 0, 10, 100, True)))
    f.append(("spr_fast", {"art": "sprung", "pegel_dbfs": [-40.0, -6.0, -40.0], "dauer_s": [0.25, 0.5, 0.8]}, einst(-24, 4, 0, 1, 50, False)))
    f.append(("fg_neutral", {"art": "frequenzgang", "laenge_s": 0.5}, einst(0, 1, 0, 10, 100, False)))
    for per, tag, _ in DETEKTOR:
        f.append((f"det_{tag}", {"art": "sprung", "periode": per, "pegel_dbfs": [-45.0, -10.0], "dauer_s": [0.15, 0.6]}, einst(-24, 4, 0, 10, 100, False)))
    f.append(("harm", {"art": "harmonische", "frequenzen_hz": [100.0, 1000.0, 5000.0], "pegel_dbfs": [-10.0]}, einst(-26, 4, 0, 10, 100, False)))
    f.append(("alias", {"art": "aliasprofil", "pegel_dbfs": [-10.0], "frequenzen_hz": [1000.0, 5000.0, 10000.0]}, einst(-26, 4, 0, 10, 100, False)))
    out = []
    for name, mess, schritte in f:
        d = {"name": f"{name}_{slug}", "messung": mess, "einstellung": {"k": schritte}}
        if name == "fg_neutral":
            d["neutral"] = True
        out.append(d)
    return out


def messen(art, ordner):
    ordner = Path(ordner).resolve()
    faelle = []
    if art == "proc3":
        for idx, slug, _ in PROC3_STILE:
            faelle += faelle_fuer(slug, lambda *a, i=idx: proc3_einst(i, *a))
        kandidat = {
            "spec": PROC3,
            "halten": True,
            "grundeinstellung": [
                {"p": 19, "normiert": 0.0},  # Auto Gain aus
                {"p": 32, "normiert": 0.0},  # Sidechain-EQ Band 1 (Werks-Low-Cut 85 Hz) aus
                {"p": 12, "normiert": 0.0},  # Character aus
                {"p": 10, "normiert": 0.0},  # Lookahead 0 ms
                {"p": 11, "normiert": 0.0},  # Hold 0 ms
                {"p": 6, "normiert": 1.0},   # Range 60 dB
                {"p": 88, "normiert": 0.5},  # Mix 100 %
                {"p": 15, "normiert": 0.5},  # Wet Gain 0 dB
                {"p": 17, "normiert": 0.0},  # Dry Gain −∞
                {"p": 94, "normiert": 0.0},  # Oversampling aus
                {"p": 26, "normiert": 1.0},  # Stereo Link 100 %
            ],
        }
    else:
        liste = VORHER if art == "vorher" else NACHHER
        for slug, name in liste:
            faelle += faelle_fuer(slug, lambda *a, n=name: osynth_einst(n, *a))
        kandidat = {"spec": "eigen:kompressor"}
    reihe = {"aus": str(ordner), "abtastrate": 48000, "blockgroesse": 512, "rohdaten": False,
             "titel": f"OSY-62 Kompressor-Vergleich: {art}", "kandidaten": {"k": kandidat}, "faelle": faelle}
    ordner.mkdir(parents=True, exist_ok=True)
    datei = ordner / "reihe.json"
    datei.write_text(json.dumps(reihe, indent=1, ensure_ascii=False))
    r = subprocess.run([str(MESSPLATZ), "reihe", str(datei)], capture_output=True, text=True)
    print(r.stdout.strip())
    if r.returncode != 0:
        print(r.stderr[-3000:], file=sys.stderr)
        sys.exit(r.returncode)


# --- Kennzahlen ---------------------------------------------------------------------------------

def lade(ordner, name):
    p = Path(ordner) / name / "k" / "daten.json"
    if not p.exists():
        p = Path(ordner) / name / "proc3" / "daten.json"
    return json.loads(p.read_text())["ergebnis"]


def oberton(t, n):
    for o in t["harmonische"]:
        if o["ordnung"] == n:
            return o["pegel_dbc"]
    return -200.0


def kennzahlen(ordner, art):
    if art == "proc3":
        slugs = [(s, n) for _, s, n in PROC3_STILE]
    elif art == "vorher":
        slugs = VORHER
    else:
        slugs = NACHHER
    alle = {}
    for slug, name in slugs:
        k = {"name": name}
        for fall in ("kl_r4_k0", "kl_r10_k12"):
            e = lade(ordner, f"{fall}_{slug}")
            k[fall] = {"ein": [p["ein_dbfs"] for p in e["punkte"]], "gr": [-p["verstaerkung_db"] for p in e["punkte"]], "anpassung": e.get("anpassung")}
        lang = lade(ordner, f"spr_lang_man_{slug}")["spruenge"]
        kurz = lade(ordner, f"spr_kurz_man_{slug}")["spruenge"]
        k["attack_t63_ms"] = 1000 * (lang[0]["t63_s"] or 0)
        k["attack_t1090_ms"] = 1000 * (lang[0]["t10_90_s"] or 0)
        k["ueberschwingen_db"] = lang[0]["ueberschwingen_db"]
        k["gr_ende_db"] = -lang[0]["g_ende_db"]
        k["release_kurz_ms"] = 1000 * (kurz[1]["t63_s"] or 0)
        k["release_lang_ms"] = 1000 * (lang[1]["t63_s"] or 0)
        k["release_lang_r2"] = lang[1]["tau_r2"]
        ak = lade(ordner, f"spr_kurz_auto_{slug}")["spruenge"]
        al = lade(ordner, f"spr_lang_auto_{slug}")["spruenge"]
        k["auto_kurz_ms"] = 1000 * (ak[1]["t63_s"] or 0)
        k["auto_lang_ms"] = 1000 * (al[1]["t63_s"] or 0)
        fs = lade(ordner, f"spr_fast_{slug}")["spruenge"]
        k["fast_attack_t63_ms"] = 1000 * (fs[0]["t63_s"] or 0)
        k["fast_ueberschwingen_db"] = fs[0]["ueberschwingen_db"]
        fg = lade(ordner, f"fg_neutral_{slug}")
        k["fg_max_db"] = (fg.get("neutral") or {}).get("betrag_max_db", 0.0)
        frq, bet = fg["frequenz_hz"], fg["betrag_db"]
        k["fg"] = {str(f0): bet[min(range(len(frq)), key=lambda i: abs(frq[i] - f0))] for f0 in (30, 100, 1000, 5000, 10000, 16000)}
        k["detektor_gr"] = {tag: -lade(ordner, f"det_{tag}_{slug}")["spruenge"][0]["g_ende_db"] for _, tag, _ in DETEKTOR}
        h = {}
        for t in lade(ordner, f"harm_{slug}")["toene"]:
            f0 = min((100, 1000, 5000), key=lambda x: abs(x - t["frequenz_hz"]))
            h[str(f0)] = {"thd": t["thd_db"], "h2": oberton(t, 2), "h3": oberton(t, 3), "h5": oberton(t, 5), "alias": t["alias_db"]}
        k["harm"] = h
        a = lade(ordner, f"alias_{slug}")["pegel"][0]
        k["alias_max_dbc"] = max(a["alias_db"])
        alle[slug] = k
    return alle


def gr_bei(k, fall, ein):
    xs, ys = k[fall]["ein"], k[fall]["gr"]
    i = min(range(len(xs)), key=lambda j: abs(xs[j] - ein))
    return ys[i]


def kurven_abstand(a, b, fall):
    d = [(ga - gb) ** 2 for ga, gb in zip(a[fall]["gr"], b[fall]["gr"])]
    return math.sqrt(sum(d) / len(d))


def tabelle(p3, vor, nach):
    p3, vor, nach = (json.loads(Path(x).read_text()) for x in (p3, vor, nach))
    z = []
    kopf = "| Stil | Messgröße | Pro-C 3 | OSYNTH vorher | OSYNTH nachher |\n|---|---|---:|---:|---:|"
    for slug, name in NACHHER:
        p, n = p3[VORBILD[slug]], nach[slug]
        v = vor.get(ALT[slug]) if ALT[slug] else None

        def zeile(titel, fn, fmt="{:.2f}"):
            vals = []
            for x in (p, v, n):
                try:
                    vals.append(fmt.format(fn(x)) if x is not None else "—")
                except Exception:
                    vals.append("—")
            return f"| | {titel} | " + " | ".join(vals) + " |"
        alt = f" (alt: {v['name']})" if v else " (neu)"
        z.append(f"| **{name}** ← {p['name']}{alt} | | | | |")
        z.append(zeile("Pegelminderung bei −18 / −6 / 0 dBFS (4:1, Knie 0) [dB]", lambda k: "{:.1f} / {:.1f} / {:.1f}".format(gr_bei(k, "kl_r4_k0", -18), gr_bei(k, "kl_r4_k0", -6), gr_bei(k, "kl_r4_k0", 0)), "{}"))
        z.append(zeile("Pegelminderung bei −30 / −18 / 0 dBFS (10:1, Knie 12) [dB]", lambda k: "{:.1f} / {:.1f} / {:.1f}".format(gr_bei(k, "kl_r10_k12", -30), gr_bei(k, "kl_r10_k12", -18), gr_bei(k, "kl_r10_k12", 0)), "{}"))
        z.append(zeile("Kennlinie: RMS-Abstand zu Pro-C 3 (beide Einstellungen) [dB]", lambda k: 0.5 * (kurven_abstand(k, p, "kl_r4_k0") + kurven_abstand(k, p, "kl_r10_k12"))))
        z.append(zeile("Attack t63 / t10–90 (Regler 10 ms) [ms]", lambda k: "{:.1f} / {:.1f}".format(k["attack_t63_ms"], k["attack_t1090_ms"]), "{}"))
        z.append(zeile("Attack t63 bei Regler 1 ms [ms]", lambda k: k["fast_attack_t63_ms"]))
        z.append(zeile("Überschwingen [dB]", lambda k: k["ueberschwingen_db"]))
        z.append(zeile("Release t63 nach 30 ms / 2 s (Regler 100 ms) [ms]", lambda k: "{:.0f} / {:.0f}".format(k["release_kurz_ms"], k["release_lang_ms"]), "{}"))
        z.append(zeile("Programmabhängigkeit Release (2 s ÷ 30 ms)", lambda k: k["release_lang_ms"] / max(k["release_kurz_ms"], 1e-9), "{:.2f}×"))
        z.append(zeile("Auto-Release t63 nach 30 ms / 2 s [ms]", lambda k: "{:.0f} / {:.0f}".format(k["auto_kurz_ms"], k["auto_lang_ms"]), "{}"))
        z.append(zeile("Detektor: GR 50 Hz − 1 kHz / 6 kHz − 1 kHz [dB]", lambda k: "{:+.2f} / {:+.2f}".format(k["detektor_gr"]["50hz"] - k["detektor_gr"]["1khz"], k["detektor_gr"]["6khz"] - k["detektor_gr"]["1khz"]), "{}"))
        z.append(zeile("Signalweg bei 1:1: größte Abweichung [dB]", lambda k: k["fg_max_db"], "{:.3f}"))
        z.append(zeile("THD 100 Hz / 1 kHz unter ~12 dB GR [dBc]", lambda k: "{:.0f} / {:.0f}".format(k["harm"]["100"]["thd"], k["harm"]["1000"]["thd"]), "{}"))
        z.append(zeile("H2 / H3 bei 1 kHz [dBc]", lambda k: "{:.0f} / {:.0f}".format(max(k["harm"]["1000"]["h2"], -160), max(k["harm"]["1000"]["h3"], -160)), "{}"))
        z.append(zeile("Aliasing, stärkster Anteil (1–10 kHz) [dBc]", lambda k: k["alias_max_dbc"], "{:.0f}"))
    print(kopf)
    print("\n".join(z))


if __name__ == "__main__":
    cmd = sys.argv[1]
    if cmd == "messen":
        messen(sys.argv[2], sys.argv[3])
    elif cmd == "kennzahlen":
        print(json.dumps(kennzahlen(sys.argv[2], sys.argv[3]), indent=1, ensure_ascii=False))
    elif cmd == "tabelle":
        tabelle(sys.argv[2], sys.argv[3], sys.argv[4])
