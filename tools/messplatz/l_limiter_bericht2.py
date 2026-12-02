#!/usr/bin/env python3
"""Paket L (OSY-60): Tabellen zur zweiten Messreihe (Messarten aus Paket M).

    python3 tools/messplatz/l_limiter_bericht2.py zusammenfassen <reihe-ordner> <kandidat> <ziel.json>
    python3 tools/messplatz/l_limiter_bericht2.py tabellen <referenz2.json> <eigen2.json> [anzeige.json]

`zusammenfassen` dampft die Ergebnisse einer Reihe (`daten.json` je Fall) auf eine Datei ein.
`tabellen` stellt Vorbild und eigenen Limiter nebeneinander. `anzeige.json` enthält, was die
Anzeige des Limiters zu den Lautheitsfällen meldet (aus dem Beispiel `limiter_anzeige`).
"""
import json
import sys
from pathlib import Path

STILE = ["transparent", "punchy", "dynamic", "allround", "aggressive", "modern", "bus", "safe"]
EIGEN = {"transparent": "Transparent", "punchy": "Wuchtig", "dynamic": "Druckvoll", "allround": "Ausgewogen",
         "aggressive": "Laut", "modern": "Klar", "bus": "Gruppe", "safe": "Sanft"}
VORBILD = {"transparent": "Transparent", "punchy": "Punchy", "dynamic": "Dynamic", "allround": "Allround",
           "aggressive": "Aggressive", "modern": "Modern", "bus": "Bus", "safe": "Safe"}
OS = ["aus", "2x", "4x", "8x", "16x", "32x"]


def r(x, n=4):
    return None if x is None else round(x, n)


def verlauf_bei(e, zeit_s):
    """Verstärkung des Messtons (dB) zum Zeitpunkt `zeit_s`."""
    t, g = e["verlauf"]["zeit_s"], e["verlauf"]["verstaerkung_db"]
    i = min(range(len(t)), key=lambda k: abs(t[k] - zeit_s))
    return g[i]


def zusammenfassen(ordner, kandidat, ziel):
    aus = {}
    for d in sorted(Path(ordner).glob(f"*/{kandidat}")):
        name = d.parent.name
        fall = json.loads((d / "fall.json").read_text())
        e = json.loads((d / "daten.json").read_text())["ergebnis"]
        z = {"art": e["art"], "latenz": fall["latenz_gemeldet"]}
        if e["art"] == "spitzen":
            z["ein"] = {k: r(v) for k, v in e["ein_gesamt"].items()}
            z["aus"] = {k: r(v, 5) for k, v in e["aus_gesamt"].items()}
            u = e.get("ueber") or {}
            z["ueber"] = {"bs1770_db": r(u.get("ueberschreitung_db"), 6), "genau_db": r(u.get("ueberschreitung_genau_db"), 4), "anzahl": u.get("anzahl"), "dauer_s": r(u.get("dauer_s"), 5)}
        elif e["art"] == "lautheit":
            z["ein"] = {k: r(v, 3) if isinstance(v, float) else v for k, v in e["ein"].items()}
            z["aus"] = {k: r(v, 5) if isinstance(v, float) else v for k, v in e["aus"].items()}
            z["urteil"] = e.get("urteil")
            z["ziel"] = e.get("ziel")
        elif e["art"] == "aliasprofil":
            z["pegel"] = [{"pegel_ein_dbfs": p["pegel_ein_dbfs"], "frequenz_hz": [r(x, 1) for x in p["frequenz_hz"]], "grundton_dbfs": [r(x, 2) for x in p["grundton_dbfs"]], "thd_db": [r(x, 1) for x in p["thd_db"]], "alias_db": [r(x, 1) for x in p["alias_db"]]} for p in e["pegel"]]
        elif e["art"] == "zweiton":
            z.update({k: r(e[k], 2) for k in ("ton_a_dbfs", "ton_b_dbfs", "differenz_dbc", "imd3_dbc", "falt_summe_dbc", "produkt_summe_dbc", "rest_dbc")})
        elif e["art"] == "zeitverhalten":
            # Abschnitte des Auslösers: Stille, 10 ms, 1 s Stille, 0,5 s, Stille
            ab = fall["plan"].get("abschnitte") or fall["plan"].get("ausloeser", {}).get("abschnitte") or []
            fs = fall["abtastrate"]
            kanten = [s["zeit_s"] for s in e["spruenge"]]
            def werte(erg):
                g0 = verlauf_bei(erg, kanten[0] - 0.05)
                return {
                    "ruhe_db": r(g0, 3),
                    "im_kurzen_db": r(verlauf_bei(erg, kanten[0] + 0.006) - g0, 3),
                    "nach_kurzem_5ms_db": r(verlauf_bei(erg, kanten[1] + 0.005) - g0, 3),
                    "im_langen_db": r(verlauf_bei(erg, kanten[3] - 0.02) - g0, 3),
                    "nach_langem_5ms_db": r(verlauf_bei(erg, kanten[3] + 0.005) - g0, 3),
                    "nach_langem_100ms_db": r(verlauf_bei(erg, kanten[3] + 0.1) - g0, 3),
                }
            z["links"] = werte(e)
            rechts = d / "rechts" / "daten.json"
            if rechts.exists():
                z["rechts"] = werte(json.loads(rechts.read_text())["ergebnis"])
        aus[name] = z
    Path(ziel).write_text(json.dumps({"faelle": aus}, separators=(",", ":"), ensure_ascii=False))
    print(f"{len(aus)} Fälle nach {ziel}")


def z(v, n=2):
    if v is None:
        return "–"
    return f"{v:.{n}f}".replace(".", ",").replace("-", "−")


def tabellen(ref, eig, anzeige):
    A, B = ref["faelle"], eig["faelle"]
    p = print
    hat = lambda n: n in A and n in B
    p("<!-- erzeugt von tools/messplatz/l_limiter_bericht2.py; nicht von Hand ändern -->\n")
    p("## U1 Wahre Spitze am Ausgang, gemessen vom Messplatz (Deckel −1 dBTP, Verstärkung +12 dB)\n")
    p("Je Zelle Vorbild / eigen. „BS.1770“: 4-fach nach Anhang 2. „genau“: bandbegrenzte Interpolation des Messplatzes. „über“: Stellen über dem Deckel nach BS.1770.\n")
    p("| Signal | Stil | Sample-Spitze dBFS | BS.1770 dBTP | genau dBTP | über |")
    p("|---|---|---|---|---|---|")
    zeilen = [("Programm 20 s", "{s}_spitzen_programm"), ("Programm, 4×", "{s}_spitzen_programm_4x"), ("fs/4 bei 45°", "{s}_spitzen_fs4"), ("Wechselfolge", "{s}_spitzen_wechsel")]
    for titel, muster in zeilen:
        for s in STILE:
            n = muster.format(s=s)
            if hat(n):
                a, b = A[n], B[n]
                p(f"| {titel} | {VORBILD[s]} → {EIGEN[s]} | {z(a['aus']['sample_dbfs'], 3)} / {z(b['aus']['sample_dbfs'], 3)} | {z(a['aus']['true_peak_dbtp'], 4)} / {z(b['aus']['true_peak_dbtp'], 4)} | {z(a['aus']['genau_dbtp'], 3)} / {z(b['aus']['genau_dbtp'], 3)} | {a['ueber']['anzahl']} / {b['ueber']['anzahl']} |")
    p("\nÜberabtastung, True Peak aus, Lookahead 0, hohe Verstärkung (Programm 20 s). Vorbild / eigen.\n")
    p("| Fall | Stil | Sample-Spitze dBFS | BS.1770 dBTP | genau dBTP |")
    p("|---|---|---|---|---|")
    for s in ("modern", "transparent"):
        for titel, n in [(f"{o.replace('x', '×')}", f"{s}_spitzen_programm_{o}") for o in OS[1:]] + [("True Peak aus", f"{s}_spitzen_programm_tp_aus"), ("True Peak aus, 4×", f"{s}_spitzen_programm_tp_aus_4x"), ("Lookahead 0", f"{s}_spitzen_programm_l0")]:
            if hat(n):
                a, b = A[n], B[n]
                p(f"| {titel} | {VORBILD[s]} → {EIGEN[s]} | {z(a['aus']['sample_dbfs'], 3)} / {z(b['aus']['sample_dbfs'], 3)} | {z(a['aus']['true_peak_dbtp'], 4)} / {z(b['aus']['true_peak_dbtp'], 4)} | {z(a['aus']['genau_dbtp'], 3)} / {z(b['aus']['genau_dbtp'], 3)} |")
    n = "modern_spitzen_programm_gain24"
    if hat(n):
        p(f"| Verstärkung +24 dB | Modern → Klar | {z(A[n]['aus']['sample_dbfs'], 3)} / {z(B[n]['aus']['sample_dbfs'], 3)} | {z(A[n]['aus']['true_peak_dbtp'], 4)} / {z(B[n]['aus']['true_peak_dbtp'], 4)} | {z(A[n]['aus']['genau_dbtp'], 3)} / {z(B[n]['aus']['genau_dbtp'], 3)} |")
    for form, n in (("Flach", "dither16_deckel_n0"), ("Optimiert", "dither16_deckel_n2"), ("Gewichtet", "dither16_deckel_n3")):
        if hat(n):
            p(f"| Dither 16 Bit, {form} | Modern → Klar | {z(A[n]['aus']['sample_dbfs'], 3)} / {z(B[n]['aus']['sample_dbfs'], 3)} | {z(A[n]['aus']['true_peak_dbtp'], 4)} / {z(B[n]['aus']['true_peak_dbtp'], 4)} | {z(A[n]['aus']['genau_dbtp'], 3)} / {z(B[n]['aus']['genau_dbtp'], 3)} |")

    p("\n## U2 Lautheit des Ausgangs, gemessen vom Messplatz (Programm 30 s, Eingang −21,54 LUFS)\n")
    p("Ziel −14 LUFS ± 1 LU, Deckel −1 dBTP, Verstärkung +10 dB. Vorbild / eigen.\n")
    p("| Stil | integriert LUFS | Höchstwert momentan | Höchstwert Kurzzeit | Lautheitsbereich LU | wahre Spitze dBTP | Urteil des Messplatzes |")
    p("|---|---|---|---|---|---|---|")
    def urteil(x):
        u = x.get("urteil")
        return "–" if not u else ("eingehalten" if u["eingehalten"] else ("Lautheit daneben" if not u["lautheit_ok"] else "Spitze über dem Deckel"))
    for s in STILE:
        n = f"{s}_lautheit"
        if hat(n):
            a, b = A[n], B[n]
            p(f"| {VORBILD[s]} → {EIGEN[s]} | {z(a['aus']['integriert_lufs'])} / {z(b['aus']['integriert_lufs'])} | {z(a['aus']['momentan_max_lufs'])} / {z(b['aus']['momentan_max_lufs'])} | {z(a['aus']['kurzzeit_max_lufs'])} / {z(b['aus']['kurzzeit_max_lufs'])} | {z(a['aus']['lra_lu'], 1)} / {z(b['aus']['lra_lu'], 1)} | {z(a['aus']['true_peak_dbtp'], 4)} / {z(b['aus']['true_peak_dbtp'], 4)} | {urteil(a)} / {urteil(b)} |")
    p("\nAndere Ziele (Stil Modern → Klar). Vorbild / eigen.\n")
    p("| Ziel | Einstellung | integriert LUFS | wahre Spitze dBTP | Urteil |")
    p("|---|---|---|---|---|")
    for titel, einstellung, n in (("EBU R 128: −23 LUFS, −1 dBTP", "Verstärkung 0, Deckel −1,5 dB", "modern_lautheit_ebu"), ("ATSC A/85: −24 LUFS, −2 dBTP", "Verstärkung 0, Deckel −2,5 dB", "modern_lautheit_atsc"), ("−9 LUFS, −1 dBTP", "Verstärkung +20 dB", "modern_lautheit_gain20")):
        if hat(n):
            a, b = A[n], B[n]
            p(f"| {titel} | {einstellung} | {z(a['aus']['integriert_lufs'])} / {z(b['aus']['integriert_lufs'])} | {z(a['aus']['true_peak_dbtp'], 4)} / {z(b['aus']['true_peak_dbtp'], 4)} | {urteil(a)} / {urteil(b)} |")
    if anzeige:
        p("\nGegenprobe der Anzeige des Limiters: dieselben Fälle, links was der Messplatz am Ausgang misst, rechts was `Anzeige::limiter` meldet.\n")
        p("| Fall | integriert LUFS | Höchstwert momentan | Höchstwert Kurzzeit | Lautheitsbereich LU | wahre Spitze dBTP |")
        p("|---|---|---|---|---|---|")
        for n, w in anzeige.items():
            if n in B:
                b = B[n]["aus"]
                p(f"| {n} | {z(b['integriert_lufs'], 3)} / {z(w['integriert_lufs'], 3)} | {z(b['momentan_max_lufs'], 3)} / {z(w['momentan_max_lufs'], 3)} | {z(b['kurzzeit_max_lufs'], 3)} / {z(w['kurzzeit_max_lufs'], 3)} | {z(b['lra_lu'], 2)} / {z(w['lra_lu'], 2)} | {z(b['true_peak_dbtp'], 4)} / {z(w['true_peak_dbtp'], 4)} |")

    p("\n## U3 Aliasing über die Frequenz (`aliasprofil`), je Stufe der Überabtastung\n")
    p("Größter Wert der Alias-Summe (dB gegenüber dem Grundton) über alle Töne von 1 kHz bis 10 kHz und, dahinter, bis 20 kHz; Eingang −6 dBFS (6 dB Begrenzung). Vorbild / eigen.\n")
    def schlimmst(x, pegel, bis):
        for q in x["pegel"]:
            if abs(q["pegel_ein_dbfs"] - pegel) < 0.1:
                w = [a for f, a in zip(q["frequenz_hz"], q["alias_db"]) if f <= bis]
                return max(w) if w else None
        return None
    p("| Stil | Aus | 2× | 4× | 8× | 16× | 32× |")
    p("|---|---|---|---|---|---|---|")
    for s in ("transparent", "aggressive", "modern"):
        zellen = []
        for o in OS:
            n = f"{s}_alias_{o}"
            zellen.append(f"{z(schlimmst(A[n], -6.0, 10000), 0)}, {z(schlimmst(A[n], -6.0, 20000), 0)} / {z(schlimmst(B[n], -6.0, 10000), 0)}, {z(schlimmst(B[n], -6.0, 20000), 0)}" if hat(n) else "–")
        p(f"| {VORBILD[s]} → {EIGEN[s]} | " + " | ".join(zellen) + " |")
    for s in ("punchy", "dynamic", "allround", "bus", "safe"):
        zellen = []
        for o in OS:
            n = f"{s}_alias_{o}"
            zellen.append(f"{z(schlimmst(A[n], -6.0, 10000), 0)}, {z(schlimmst(A[n], -6.0, 20000), 0)} / {z(schlimmst(B[n], -6.0, 10000), 0)}, {z(schlimmst(B[n], -6.0, 20000), 0)}" if hat(n) else "")
        p(f"| {VORBILD[s]} → {EIGEN[s]} | " + " | ".join(zellen) + " |")
    zellen = []
    for o in OS:
        n = f"transparent_alias_l0_{o}"
        zellen.append(f"{z(schlimmst(A[n], -6.0, 10000), 0)}, {z(schlimmst(A[n], -6.0, 20000), 0)} / {z(schlimmst(B[n], -6.0, 10000), 0)}, {z(schlimmst(B[n], -6.0, 20000), 0)}" if hat(n) else "")
    p("| Transparent, Lookahead 0 (hartes Abschneiden), Attack 10 s | " + " | ".join(zellen) + " |")
    p("\nDasselbe bei 12 dB Begrenzung (Eingang 0 dBFS).\n")
    p("| Stil | Aus | 2× | 4× | 8× | 16× | 32× |")
    p("|---|---|---|---|---|---|---|")
    for s in ("transparent", "aggressive", "modern"):
        zellen = []
        for o in OS:
            n = f"{s}_alias_{o}"
            zellen.append(f"{z(schlimmst(A[n], 0.0, 10000), 0)}, {z(schlimmst(A[n], 0.0, 20000), 0)} / {z(schlimmst(B[n], 0.0, 10000), 0)}, {z(schlimmst(B[n], 0.0, 20000), 0)}" if hat(n) else "–")
        p(f"| {VORBILD[s]} → {EIGEN[s]} | " + " | ".join(zellen) + " |")

    p("\n## U4 Zwei Töne 18 und 19 kHz, je −6 dBFS (zusammen 12 dB über dem Deckel)\n")
    p("Differenzton 1 kHz, stärkeres Produkt dritter Ordnung (17 oder 20 kHz) und Summe der zurückgefalteten Produkte, dB gegenüber dem stärkeren Ton. Vorbild / eigen.\n")
    p("| Stil | Aus: Differenz, 3. Ordnung, gefaltet | 4× | 32× |")
    p("|---|---|---|---|")
    for s in STILE:
        zellen = []
        for o in ("aus", "4x", "32x"):
            n = f"{s}_zweiton_{o}"
            zellen.append(f"{z(A[n]['differenz_dbc'], 0)}, {z(A[n]['imd3_dbc'], 0)}, {z(A[n]['falt_summe_dbc'], 0)} / {z(B[n]['differenz_dbc'], 0)}, {z(B[n]['imd3_dbc'], 0)}, {z(B[n]['falt_summe_dbc'], 0)}" if hat(n) else "")
        p(f"| {VORBILD[s]} → {EIGEN[s]} | " + " | ".join(zellen) + " |")

    p("\n## U5 Kopplung der Kanäle (`band`): Auslöser 6 kHz nur links, Messton 1 kHz auf beiden Kanälen\n")
    p("Änderung der Verstärkung des Messtons in dB gegenüber der Ruhe, links / rechts. Der Auslöser liegt 10 dB über dem Deckel, erst 10 ms, dann 0,5 s lang.\n")
    p("| Stil | Kopplung Transienten / Release | | in den 10 ms | 5 ms danach | in den 0,5 s | 5 ms danach | 100 ms danach |")
    p("|---|---|---|---|---|---|---|---|")
    for s in ("modern", "transparent"):
        for kt, kr in ((0, 0), (100, 100), (100, 0), (0, 100), (50, 50), (75, 100)):
            n = f"{s}_kopplung_t{kt}_r{kr}"
            if not hat(n):
                continue
            for wer, x in (("Vorbild", A[n]), ("eigen", B[n])):
                l, re = x["links"], x.get("rechts", {})
                zelle = lambda k: f"{z(l[k], 1)} / {z(re.get(k), 1)}"
                p(f"| {VORBILD[s]} → {EIGEN[s]} | {kt} % / {kr} % | {wer} | {zelle('im_kurzen_db')} | {zelle('nach_kurzem_5ms_db')} | {zelle('im_langen_db')} | {zelle('nach_langem_5ms_db')} | {zelle('nach_langem_100ms_db')} |")
    sc = [n for n in ("modern_sidechain", "transparent_sidechain") if n in A or n in B]
    if sc:
        p("\n## U6 Sidechain als Auslöser (`band`, Auslöser 6 kHz an der Sidechain, Messton 1 kHz im Signal)\n")
        p("Änderung der Verstärkung des Messtons in dB. Vorbild / eigen.\n")
        p("| Stil | in den 10 ms | 5 ms danach | in den 0,5 s | 5 ms danach | 100 ms danach |")
        p("|---|---|---|---|---|---|")
        for n in sc:
            s = n.split("_")[0]
            a, b = A.get(n, {}).get("links"), B.get(n, {}).get("links")
            zelle = lambda k: f"{z(a[k], 1) if a else 'nicht messbar'} / {z(b[k], 1) if b else '–'}"
            p(f"| {VORBILD[s]} → {EIGEN[s]} | {zelle('im_kurzen_db')} | {zelle('nach_kurzem_5ms_db')} | {zelle('im_langen_db')} | {zelle('nach_langem_5ms_db')} | {zelle('nach_langem_100ms_db')} |")


def main():
    if sys.argv[1] == "zusammenfassen":
        zusammenfassen(sys.argv[2], sys.argv[3], sys.argv[4])
    else:
        ref = json.loads(Path(sys.argv[2]).read_text())
        eig = json.loads(Path(sys.argv[3]).read_text())
        anzeige = json.loads(Path(sys.argv[4]).read_text()) if len(sys.argv) > 4 else None
        tabellen(ref, eig, anzeige)


if __name__ == "__main__":
    main()
