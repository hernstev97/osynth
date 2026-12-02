#!/usr/bin/env python3
"""Paket L (OSY-60): Tabellen des Abgleichs Limiter gegen Pro-L 2 aus zwei Zusammenfassungen.

    python3 tools/messplatz/l_limiter_bericht.py \
        docs/messungen/messplatz/l-limiter/referenz docs/messungen/messplatz/l-limiter/eigen \
        > docs/messungen/messplatz/l-limiter/tabellen.md

Beide Ordner enthalten `zusammenfassung.json` (aus `l_limiter_referenz.py`) und
`verlaeufe.json` (aus `l_limiter_verlaeufe.py`).
"""
import json
import math
import sys
from pathlib import Path

STILE = ["transparent", "punchy", "dynamic", "allround", "aggressive", "modern", "bus", "safe"]
EIGEN = {"transparent": "Transparent", "punchy": "Wuchtig", "dynamic": "Druckvoll", "allround": "Ausgewogen",
         "aggressive": "Laut", "modern": "Klar", "bus": "Gruppe", "safe": "Sanft"}
VORBILD = {"transparent": "Transparent", "punchy": "Punchy", "dynamic": "Dynamic", "allround": "Allround",
           "aggressive": "Aggressive", "modern": "Modern", "bus": "Bus", "safe": "Safe"}
OS = ["aus", "2x", "4x", "8x", "16x", "32x"]


def z(v, n=2):
    if v is None:
        return "–"
    return f"{v:.{n}f}".replace(".", ",").replace("-", "−")


def ms(v):
    return "–" if v is None else z(v * 1000, 1 if v * 1000 >= 10 else 2)


def ton(zus, fall, hz, pegel):
    f = zus["faelle"].get(fall)
    if not f:
        return None
    # der nächste Ton bei diesem Pegel (die Töne liegen auf dem Raster der Analyse: 50,5 Hz statt
    # 50 Hz, 11 999 Hz statt 12 kHz); nicht der erste in Reichweite, sonst stünde bei 100 Hz der
    # Ton bei 50 Hz
    passend = [t for t in f["toene"] if abs(t["pegel_ein_dbfs"] - pegel) < 0.1 and abs(t["frequenz_hz"] - hz) < max(60, hz * 0.02)]
    return min(passend, key=lambda t: abs(t["frequenz_hz"] - hz)) if passend else None


def main():
    ref_o, eig_o = Path(sys.argv[1]), Path(sys.argv[2])
    ref = json.loads((ref_o / "zusammenfassung.json").read_text())
    eig = json.loads((eig_o / "zusammenfassung.json").read_text())
    vref = json.loads((ref_o / "verlaeufe.json").read_text())["stile"]
    veig = json.loads((eig_o / "verlaeufe.json").read_text())["stile"]
    p = print

    p("<!-- erzeugt von tools/messplatz/l_limiter_bericht.py; nicht von Hand ändern -->\n")
    p("## T1 Gemeldete Latenz in Samples bei 48 kHz\n")
    p("| Stil des Vorbilds | True Peak an: Aus, 2×, 4×, 8×, 16×, 32× | True Peak aus: Aus, 2×, 4×, 8×, 16×, 32× | eigener Stil | eigene Latenz, jede Einstellung |")
    p("|---|---|---|---|---:|")
    for s in STILE:
        an = ", ".join(str(ref["faelle"][f"{s}_latenz_tp1_{o}"]["latenz"]) for o in OS)
        aus = ", ".join(str(ref["faelle"][f"{s}_latenz_tp0_{o}"]["latenz"]) for o in OS)
        eigene = sorted({eig["faelle"][f"{s}_latenz_tp{t}_{o}"]["latenz"] for t in (0, 1) for o in OS})
        p(f"| {VORBILD[s]} | {an} | {aus} | {EIGEN[s]} | {', '.join(map(str, eigene))} |")

    p("\n## T2 Statische Kennlinie (1 kHz, Verstärkung +12 dB, Deckel −1 dBTP, True Peak an)\n")
    p("Ausgang in dBFS (Grundton) bei vier Eingangspegeln, Vorbild / eigen; Abweichung über alle 31 Punkte von −30 bis 0 dBFS.\n")
    p("| Stil | −24 dBFS | −12 dBFS | −6 dBFS | 0 dBFS | größte Abweichung | RMS |")
    p("|---|---|---|---|---|---:|---:|")
    for s in STILE:
        a = dict(map(tuple, ref["faelle"][f"{s}_kennlinie"]["punkte"]))
        b = dict(map(tuple, eig["faelle"][f"{s}_kennlinie"]["punkte"]))
        d = [b[k] - a[k] for k in a]
        zellen = " | ".join(f"{z(a[k])} / {z(b[k])}" for k in (-24.0, -12.0, -6.0, 0.0))
        p(f"| {VORBILD[s]} → {EIGEN[s]} | {zellen} | {z(max(d, key=abs), 3)} dB | {z(math.sqrt(sum(x * x for x in d) / len(d)), 3)} dB |")

    p("\n## T3 Sprung −24 → −2 → −24 dBFS bei 1 kHz (Fall aus OSY-87: 0,5 s über der Schwelle)\n")
    p("t63: Zeit bis 63 % der Änderung, aus dem über eine Periode gemittelten Träger (Auflösung etwa 0,3 ms). Vorbild / eigen.\n")
    p("| Stil | Attack t63 | Release t63 | Release 10–90 % | Minderung im Sprung |")
    p("|---|---|---|---|---|")
    for s in STILE:
        a, b = ref["faelle"][f"{s}_sprung_1k"]["spruenge"], eig["faelle"][f"{s}_sprung_1k"]["spruenge"]
        gr = lambda x: z(x[0]["g_start_db"] - x[0]["g_ende_db"])
        p(f"| {VORBILD[s]} → {EIGEN[s]} | {ms(a[0]['t63_s'])} / {ms(b[0]['t63_s'])} ms | {ms(a[1]['t63_s'])} / {ms(b[1]['t63_s'])} ms | {ms(a[1]['t10_90_s'])} / {ms(b[1]['t10_90_s'])} ms | {gr(a)} / {gr(b)} dB |")

    p("\n## T4 Pegelminderung nach Überschreitungen (6 kHz, 10 dB über dem Deckel)\n")
    p("Stand der Hüllstufe 5 ms nach dem Ende der Überschreitung (dB), Vorbild / eigen, bei Attack 275 ms, Release 400 ms, Lookahead 0,18 ms.\n")
    p("| Stil | nach 1 ms | nach 10 ms | nach 100 ms | nach 1 s | nach 3 s |")
    p("|---|---|---|---|---|---|")

    def bei(b, zeit):
        for t, w in b["danach"]:
            if abs(t - zeit) < 1e-6:
                return w
        return None
    for s in STILE:
        a, b = vref[s]["burst_6k"]["ueberschreitungen"], veig[s]["burst_6k"]["ueberschreitungen"]
        p(f"| {VORBILD[s]} → {EIGEN[s]} | " + " | ".join(f"{z(bei(x, 5))} / {z(bei(y, 5))}" for x, y in zip(a, b)) + " |")

    p("\nZeit in ms, bis die Minderung nach einer Überschreitung von 1 s auf die Hälfte (t50) und auf ein Zehntel (t10) ihres Stands nach 5 ms gefallen ist, über den Release-Regler. Vorbild / eigen.\n")
    p("| Stil | Release 0 ms: t50, t10 | 55 ms | 400 ms | 1,48 s | 10 s |")
    p("|---|---|---|---|---|---|")

    def zeiten(b):
        start = bei(b, 5)
        if not start or start < 0.2:
            return (None, None)
        aus = []
        for anteil in (0.5, 0.1):
            ziel, vor = anteil * start, None
            t_treffer = None
            for t, w in b["danach"]:
                if t >= 5 and w <= ziel:
                    if vor and vor[1] > ziel:
                        t_treffer = vor[0] + (t - vor[0]) * (vor[1] - ziel) / (vor[1] - w)
                    else:
                        t_treffer = t
                    break
                vor = (t, w)
            aus.append(t_treffer)
        return tuple(aus)

    def zt(x):
        return "–" if x is None else f"{x:.0f}"
    for s in STILE:
        zellen = []
        for fall in ("release_r000", "release_r020", "burst_6k", "release_r060", "release_r100"):
            idx = 3 if fall == "burst_6k" else 1
            a, b = zeiten(vref[s][fall]["ueberschreitungen"][idx]), zeiten(veig[s][fall]["ueberschreitungen"][idx])
            zellen.append(f"{zt(a[0])}, {zt(a[1])} / {zt(b[0])}, {zt(b[1])}")
        p(f"| {VORBILD[s]} → {EIGEN[s]} | " + " | ".join(zellen) + " |")

    p("\nStand der Hüllstufe 5 ms nach einer Überschreitung von 10 ms und von 1 s über den Attack-Regler (dB). Vorbild / eigen.\n")
    p("| Stil | Attack 0 ms: 10 ms, 1 s | 20 ms | 275 ms | 2 s |")
    p("|---|---|---|---|---|")
    for s in STILE:
        zellen = []
        for fall in ("attack_a0", "attack_a20", "burst_6k", "attack_a2000"):
            i10, i1000 = (1, 3) if fall == "burst_6k" else (0, 1)
            a, b = vref[s][fall]["ueberschreitungen"], veig[s][fall]["ueberschreitungen"]
            zellen.append(f"{z(bei(a[i10], 5))}, {z(bei(a[i1000], 5))} / {z(bei(b[i10], 5))}, {z(bei(b[i1000], 5))}")
        p(f"| {VORBILD[s]} → {EIGEN[s]} | " + " | ".join(zellen) + " |")

    p("\nMittlere Abweichung (RMS, dB) der Minderung an allen Zeitpunkten von 2 ms bis 3 s nach jeder Überschreitung, je Fallgruppe (eigener Limiter gemessen, gegen das Vorbild).\n")
    p("| Stil | Grundeinstellung | 3 dB darüber | Attack 0 / 20 ms / 2 s | Release 0 / 55 ms / 1,48 s / 10 s | Lookahead 0 / 1 / 5 ms |")
    p("|---|---:|---:|---|---|---|")

    def rms(s, fall):
        summe, n = 0.0, 0
        for a, b in zip(vref[s][fall]["ueberschreitungen"], veig[s][fall]["ueberschreitungen"]):
            la = vref[s][fall]["lookahead_ms"]
            wb = dict(map(tuple, b["danach"]))
            for t, w in a["danach"]:
                if t >= max(2.0, la + 2.0) and t in wb:
                    summe += (wb[t] - min(w, a["ueber_db"] + 0.1)) ** 2
                    n += 1
        return math.sqrt(summe / max(n, 1))
    for s in STILE:
        p(f"| {VORBILD[s]} → {EIGEN[s]} | {z(rms(s, 'burst_6k'))} | {z(rms(s, 'burst_6k_3db'))} | " + " / ".join(z(rms(s, f)) for f in ("attack_a0", "attack_a20", "attack_a2000")) + " | " + " / ".join(z(rms(s, f)) for f in ("release_r000", "release_r020", "release_r060", "release_r100")) + " | " + " / ".join(z(rms(s, f)) for f in ("lookahead_l0_6k", "lookahead_l1_6k", "lookahead_l5_6k")) + " |")

    p("\n## T5 Obertöne und Aliasing im eingeschwungenen Zustand (Eingang −6 dBFS, 6 dB Begrenzung)\n")
    p("Je Zelle: Grundton dBFS / THD dB / Aliasing dB. Erste Zeile Vorbild, zweite eigen.\n")
    frequenzen = [50, 100, 200, 500, 1000, 2000, 5000, 10000]
    p("| Stil | " + " | ".join(f"{f} Hz" for f in frequenzen) + " |")
    p("|---|" + "---|" * len(frequenzen))
    for s in STILE:
        for zus, name in ((ref, VORBILD[s]), (eig, "→ " + EIGEN[s])):
            zellen = []
            for f in frequenzen:
                t = ton(zus, f"{s}_harm", f, -6.0)
                zellen.append(f"{z(t['grundton_dbfs'])} / {z(t['thd_db'], 0)} / {z(t['alias_db'], 0)}" if t else "–")
            p(f"| {name} | " + " | ".join(zellen) + " |")

    p("\nDasselbe bei 12 dB Begrenzung (Eingang 0 dBFS): Grundton dBFS / THD dB.\n")
    p("| Stil | " + " | ".join(f"{f} Hz" for f in frequenzen) + " |")
    p("|---|" + "---|" * len(frequenzen))
    for s in STILE:
        for zus, name in ((ref, VORBILD[s]), (eig, "→ " + EIGEN[s])):
            zellen = []
            for f in frequenzen:
                t = ton(zus, f"{s}_harm", f, 0.0)
                zellen.append(f"{z(t['grundton_dbfs'])} / {z(t['thd_db'], 0)}" if t else "–")
            p(f"| {name} | " + " | ".join(zellen) + " |")

    p("\nKlirr über den Lookahead-Regler (THD dB bei 100 Hz / 1 kHz / 5 kHz, Eingang −6 dBFS). Vorbild / eigen.\n")
    p("| Stil | Lookahead 0 ms | 0,18 ms | 1 ms | 5 ms |")
    p("|---|---|---|---|---|")
    for s in STILE:
        zellen = []
        for fall in (f"{s}_lookahead_l0_harm", f"{s}_harm", f"{s}_lookahead_l1_harm", f"{s}_lookahead_l5_harm"):
            a = [ton(ref, fall, f, -6.0) for f in (100, 1000, 5000)]
            b = [ton(eig, fall, f, -6.0) for f in (100, 1000, 5000)]
            zellen.append(", ".join(z(t["thd_db"], 0) for t in a) + " / " + ", ".join(z(t["thd_db"], 0) for t in b))
        p(f"| {VORBILD[s]} → {EIGEN[s]} | " + " | ".join(zellen) + " |")

    p("\n## T6 Deckel: Sample-Spitze und wahre Spitze am Ausgang (Deckel −1 dBTP, Verstärkung +12 dB)\n")
    p("Ton bei 11 999 Hz (fast fs/4: die Lage der Samples wandert durch alle Phasen), Eingang 0 dBFS. Wahre Spitze nach BS.1770-4 Anhang 2. Vorbild / eigen.\n")
    p("| Stil | True Peak an: Sample-Spitze dBFS | wahre Spitze dBTP | mit 4×: Sample-Spitze | wahre Spitze |")
    p("|---|---|---|---|---|")
    for s in STILE:
        a, b = ton(ref, f"{s}_harm_fs4", 11999, 0.0), ton(eig, f"{s}_harm_fs4", 11999, 0.0)
        a4, b4 = ton(ref, f"{s}_harm_4x", 11999, 0.0), ton(eig, f"{s}_harm_4x", 11999, 0.0)
        p(f"| {VORBILD[s]} → {EIGEN[s]} | {z(a['spitze_dbfs'], 3)} / {z(b['spitze_dbfs'], 3)} | {z(a['wahre_spitze_dbtp'], 3)} / {z(b['wahre_spitze_dbtp'], 3)} | {z(a4['spitze_dbfs'], 3)} / {z(b4['spitze_dbfs'], 3)} | {z(a4['wahre_spitze_dbtp'], 3)} / {z(b4['wahre_spitze_dbtp'], 3)} |")
    p("\nTrue Peak aus (Sample-Deckel): die wahre Spitze darf über dem Deckel liegen. Eingang 0 dBFS. Vorbild / eigen.\n")
    p("| Stil | Frequenz | Sample-Spitze dBFS | wahre Spitze dBTP | mit 4×: Sample-Spitze | wahre Spitze |")
    p("|---|---:|---|---|---|---|")
    for s in ("transparent", "modern"):
        for f in (1000, 5000, 11999):
            a, b = ton(ref, f"tp_aus_{s}_harm", f, 0.0), ton(eig, f"tp_aus_{s}_harm", f, 0.0)
            a4, b4 = ton(ref, f"tp_aus_{s}_harm_4x", f, 0.0), ton(eig, f"tp_aus_{s}_harm_4x", f, 0.0)
            p(f"| {VORBILD[s]} → {EIGEN[s]} | {f} Hz | {z(a['spitze_dbfs'], 3)} / {z(b['spitze_dbfs'], 3)} | {z(a['wahre_spitze_dbtp'], 3)} / {z(b['wahre_spitze_dbtp'], 3)} | {z(a4['spitze_dbfs'], 3)} / {z(b4['spitze_dbfs'], 3)} | {z(a4['wahre_spitze_dbtp'], 3)} / {z(b4['wahre_spitze_dbtp'], 3)} |")
    alle_a = [f.get("wahre_spitze_dbtp") for n, f in ref["faelle"].items() if f["art"] == "sprung" and "tp0" not in n and not n.startswith("audition")]
    alle_b = [f.get("wahre_spitze_dbtp") for n, f in eig["faelle"].items() if f["art"] == "sprung" and not n.startswith("audition")]
    p(f"\nHöchste wahre Spitze über alle Sprung-Fälle mit True Peak an (Deckel −1 dBTP): Vorbild {z(max(x for x in alle_a if x is not None), 3)} dBTP, eigen {z(max(x for x in alle_b if x is not None), 3)} dBTP.")

    p("\n## T7 Überabtastung: Aliasing in dB je Stufe (Eingang −6 dBFS, Lookahead 0,18 ms)\n")
    p("Je Zelle 1 kHz / 5 kHz / 10 kHz. Vorbild / eigen.\n")
    p("| Stil | Aus | 2× | 4× | 8× | 16× | 32× |")
    p("|---|---|---|---|---|---|---|")
    for s in ("transparent", "aggressive", "modern"):
        zellen = []
        for i, o in enumerate(OS):
            fall = f"{s}_harm" if i == 0 else (f"{s}_harm_4x" if i == 2 else f"os_{s}_{o}")
            a = [ton(ref, fall, f, -6.0) for f in (1000, 5000, 10000)]
            b = [ton(eig, fall, f, -6.0) for f in (1000, 5000, 10000)]
            zellen.append(", ".join(z(t["alias_db"], 0) for t in a) + " / " + ", ".join(z(t["alias_db"], 0) for t in b))
        p(f"| {VORBILD[s]} → {EIGEN[s]} | " + " | ".join(zellen) + " |")

    p("\n## T8 Dither: Rauschen bei Stille am Eingang\n")
    p("RMS und Spitze in LSB, Pegel je Band in dB gegenüber weißem Rauschen von ½ LSB. Vorbild / eigen.\n")
    p("| Wortbreite, Form | RMS | Spitze | 1 kHz | 4 kHz | 10 kHz | 15 kHz | 20 kHz | 23,5 kHz |")
    p("|---|---|---|---|---|---|---|---|---|")
    formen = ["Flach", "Einfach", "Optimiert", "Gewichtet"]
    for d, bits in ((1, 16), (5, 24)):
        for n in range(4):
            a, b = ref["faelle"][f"dither_d{d}_n{n}"]["rauschen"], eig["faelle"][f"dither_d{d}_n{n}"]["rauschen"]
            p(f"| {bits} Bit, {formen[n]} | {z(a['rms_lsb'])} / {z(b['rms_lsb'])} | {z(a['spitze_lsb'], 0)} / {z(b['spitze_lsb'], 0)} | " + " | ".join(f"{z(a['band_db'][k], 1)} / {z(b['band_db'][k], 1)}" for k in ("1", "4", "10", "15", "20", "23.5")) + " |")
    p("\nAlle Ausgänge liegen auf dem Raster der Wortbreite: Vorbild " + ("ja" if all(f["rauschen"]["auf_dem_raster"] for n, f in ref["faelle"].items() if "rauschen" in f) else "nein") + ", eigen " + ("ja" if all(f["rauschen"]["auf_dem_raster"] for n, f in eig["faelle"].items() if "rauschen" in f) else "nein") + ".")

    p("\n## T9 1:1 Abhören und Differenz abhören (Kennlinie 1 kHz, Stil Modern → Klar)\n")
    p("Ausgang in dBFS. Vorbild / eigen.\n")
    p("| Eingang dBFS | normal | 1:1 Abhören | Differenz abhören |")
    p("|---:|---|---|---|")
    n_a = dict(map(tuple, ref["faelle"]["modern_kennlinie"]["punkte"]))
    n_b = dict(map(tuple, eig["faelle"]["modern_kennlinie"]["punkte"]))
    for k, (ua, da) in zip([q[0] for q in ref["faelle"]["unity_kennlinie"]["punkte"]], zip(ref["faelle"]["unity_kennlinie"]["punkte"], ref["faelle"]["audition_kennlinie"]["punkte"])):
        ub = dict(map(tuple, eig["faelle"]["unity_kennlinie"]["punkte"]))[k]
        dbb = dict(map(tuple, eig["faelle"]["audition_kennlinie"]["punkte"]))[k]
        p(f"| {z(k, 0)} | {z(n_a[k])} / {z(n_b[k])} | {z(ua[1])} / {z(ub)} | {z(max(da[1], -200), 1)} / {z(max(dbb, -200), 1)} |")
    p(f"\nGemeldete Latenz mit 1:1 Abhören und mit Differenz abhören: Vorbild {ref['faelle']['unity_kennlinie']['latenz']} und {ref['faelle']['audition_kennlinie']['latenz']} (wie ohne: {ref['faelle']['modern_kennlinie']['latenz']}), eigen {eig['faelle']['unity_kennlinie']['latenz']} und {eig['faelle']['audition_kennlinie']['latenz']}.")


if __name__ == "__main__":
    main()
