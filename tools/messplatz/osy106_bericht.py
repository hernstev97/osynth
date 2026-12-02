#!/usr/bin/env python3
"""OSY-106: fasst die Messungen aus tools/messplatz/osy106_messen.sh zusammen.

    python3 tools/messplatz/osy106_bericht.py > docs/messungen/messplatz/osy-106/bericht.md

Liest nur die daten.json und leistung.json der einzelnen Messungen und rechnet nichts am Ton
nach. Zwei Dinge leitet es selbst ab: den Anteil des Aliasings unter 20 kHz (aus den einzeln
gemeldeten Linien) und das Soll der Kennlinien (dieselben Formeln wie im Rechenkern).
"""
import json
import math
import os
import sys

D = os.path.join(os.path.dirname(__file__), "..", "..", "docs", "messungen", "messplatz", "osy-106")


def daten(name):
    return json.load(open(os.path.join(D, name, "daten.json")))


def leistung(name):
    return json.load(open(os.path.join(D, name, "leistung.json")))


def z(x, stellen=1):
    """Zahl mit deutschem Komma und echtem Minus."""
    if x is None or (isinstance(x, float) and (math.isnan(x) or math.isinf(x))):
        return "–"
    s = f"{x:.{stellen}f}".replace(".", ",")
    if s.startswith("-") and s.strip("-0,") == "":
        s = s[1:]
    return s.replace("-", "−")


def hoch(x):
    """Kleine Zahl als „4,1·10⁻⁷“."""
    if x == 0:
        return "0"
    e = math.floor(math.log10(abs(x)))
    m = x / 10 ** e
    hochgestellt = str(e).translate(str.maketrans("-0123456789", "⁻⁰¹²³⁴⁵⁶⁷⁸⁹"))
    return f"{m:.1f}".replace(".", ",") + "·10" + hochgestellt


def summe_db(werte):
    return 10 * math.log10(sum(10 ** (w / 10) for w in werte) + 1e-40)


aus = []
p = aus.append

p("# OSY-106: Messungen an Clipper, Transient-Shaper und „Überdreht“")
p("")
p("Offline und stumm am Messplatz (`osynth-messplatz`), 48 kHz, Blöcke von 512 Samples. Nur die eigenen")
p("Geräte, kein fremdes Plugin wurde geladen; gegen die Vorbilder ist nichts gemessen (keine Freigabe,")
p("Auftrag 0293). Neu erzeugen: `tools/messplatz/osy106_messen.sh`, dann")
p("`python3 tools/messplatz/osy106_bericht.py > docs/messungen/messplatz/osy-106/bericht.md`.")
p("Jede Zeile nennt den Ordner der Messung; dort liegen `bericht.md`, `daten.json` und die Kurven.")
p("")

# ------------------------------------------------------------------ Clipper
p("## Clipper (OSY-108)")
p("")
p("### Kennlinie")
p("")
p("Ton von 1 kHz, Decke −12 dBFS, ohne Überabtastung. Der Messplatz misst den Grundton am Ausgang. Ein")
p("abgeschnittener Ton hat einen Grundton, der über seiner Spitze liegt (bei einem Rechteck um 2,1 dB), darum")
p("stehen hier Werte über −12 dBFS. Soll ist der Grundton, den die Formel der Kennlinie (`clip_kennlinie`) für")
p("einen Sinus ergibt.")
p("")


def clip_f(x, w):
    a, b = 1 - w, 1 + w
    u = abs(x)
    if u <= a:
        y = u
    elif u >= b:
        y = 1.0
    else:
        y = u - (u - a) ** 2 / (2 * (b - a))
    return math.copysign(y, x)


def clip_soll_db(ein_db, decke_db, w):
    """Grundton eines Sinus mit der Spitze `ein_db` hinter der Kennlinie, in dBFS."""
    amp = 10 ** ((ein_db - decke_db) / 20)
    n = 20000
    # a1 = (2/π) ∫₀^π f(A sin θ) sin θ dθ, Mittelpunktregel
    a1 = sum(clip_f(amp * math.sin(math.pi * (i + 0.5) / n), w) * math.sin(math.pi * (i + 0.5) / n) for i in range(n)) * 2 / n
    return decke_db + 20 * math.log10(a1)


p("| Eingang | Hart | Weich 50 % | Weich 100 % |")
p("|---:|---:|---:|---:|")
kenn = {n: daten(f"clipper-kennlinie-{n}")["ergebnis"]["punkte"] for n in ["hart", "weich50", "weich100"]}
for ein in [-40, -30, -24, -18, -15, -12, -9, -6, -3, 0]:
    zeile = [f"{z(ein, 0)} dBFS"]
    for n in ["hart", "weich50", "weich100"]:
        pt = min(kenn[n], key=lambda q: abs(q["ein_dbfs"] - ein))
        zeile.append(f"{z(pt['aus_dbfs'], 2)} dBFS")
    p("| " + " | ".join(zeile) + " |")
p("")
for n, w, text in [("hart", 0.0, "Hart"), ("weich50", 0.5, "Weich 50 %"), ("weich100", 1.0, "Weich 100 %")]:
    abw = max(abs(q["aus_dbfs"] - clip_soll_db(q["ein_dbfs"], -12.0, w)) for q in kenn[n])
    p(f"- {text}: größte Abweichung vom Soll {z(abw, 4)} dB (`clipper-kennlinie-{n}`)")
k4 = daten("clipper-kennlinie-hart-4x")["ergebnis"]["punkte"]
abw4 = max(abs(q["aus_dbfs"] - clip_soll_db(q["ein_dbfs"], -12.0, 0.0)) for q in k4)
wo4 = max(k4, key=lambda q: abs(q["aus_dbfs"] - clip_soll_db(q["ein_dbfs"], -12.0, 0.0)))
p(f"- Hart mit 4× Überabtastung: größte Abweichung vom Soll {z(abw4, 2)} dB bei {z(wo4['ein_dbfs'], 0)} dBFS am Eingang")
p("  (`clipper-kennlinie-hart-4x`). Das abgeschnittene Signal wird auf 20 kHz bandbegrenzt, und die Wachstufe")
p("  senkt ab, bis die Überschwinger des Filters auf der Decke liegen.")
p("")

p("### Obertöne und Aliasing")
p("")
p("Ton mit 0 dBFS, 12 dB in die Decke geschoben, hart. THD sind die Obertöne des Abschneidens selbst (gewollt).")
p("„Alias gesamt“ zählt alles, was von über der halben Abtastrate zurückfaltet; „unter 20 kHz“ nur, was davon")
p("im hörbaren Bereich landet. Der Unterschied liegt zwischen 20 und 24 kHz: Dort lässt das erste Halbband")
p("der Überabtastung (Durchlass bis 20 kHz, Sperre ab 28 kHz) Obertöne zwischen 24 und 28 kHz noch durch.")
p("")
p("| Überabtastung | 100 Hz: Alias unter 20 kHz | 1 kHz: Alias gesamt | 1 kHz: unter 20 kHz | 5 kHz: Alias gesamt | 5 kHz: unter 20 kHz | Ordner |")
p("|---|---:|---:|---:|---:|---:|---|")
for n, text in [("aus", "Aus"), ("2x", "2×"), ("4x", "4× (Werkseinstellung)"), ("8x", "8×"), ("16x", "16×"), ("32x", "32×"), ("4x-weich", "4×, Weich 100 %")]:
    t = daten(f"clipper-harm-{n}")["ergebnis"]["toene"]
    unter = [summe_db([a["pegel_dbfs"] - ton["grundton_dbfs"] for a in ton["alias"] if a["frequenz_hz"] < 20000]) for ton in t]
    p(f"| {text} | {z(unter[0])} dB | {z(t[1]['alias_db'])} dB | {z(unter[1])} dB | {z(t[2]['alias_db'])} dB | {z(unter[2])} dB | `clipper-harm-{n}` |")
p("")
p("Über die Frequenz (29 Töne von 20 Hz bis 23,5 kHz, 0 dBFS, 12 dB in die Decke): größte Alias-Summe je")
p("Bereich, **gesamt**, also mit dem unhörbaren Bereich von 20 bis 24 kHz.")
p("")
p("| Überabtastung | Töne bis 2 kHz | Töne 2 bis 10 kHz | Töne über 10 kHz | Ordner |")
p("|---|---:|---:|---:|---|")
for n, text in [("aus", "Aus"), ("4x", "4×"), ("16x", "16×")]:
    e = daten(f"clipper-alias-{n}")["ergebnis"]["pegel"][0]
    bereiche = [(0, 2000), (2000, 10000), (10000, 1e9)]
    werte = []
    for von, bis in bereiche:
        w = [a for f, a in zip(e["frequenz_hz"], e["alias_db"]) if von <= f < bis]
        werte.append(max(w) if w else None)
    p(f"| {text} | {z(werte[0])} dB | {z(werte[1])} dB | {z(werte[2])} dB | `clipper-alias-{n}` |")
p("")
p("Diese Summen bestimmt fast allein, was zwischen 24 und 28 kHz entsteht und in den Bereich von 20 bis")
p("24 kHz faltet: Ein Ton von 5 kHz hat seinen fünften Oberton bei 25 kHz. Das ist nicht hörbar, aber es ist")
p("da, und es bleibt bei jeder Stufe gleich, weil es am ersten Halbband liegt (Sperre erst ab 28 kHz). Wer")
p("das Signal danach tiefer stimmt, holt es in den hörbaren Bereich. Ein steileres erstes Filter (Sperre ab")
p("24 kHz) würde es beseitigen und kostet Latenz; das ist nicht gebaut.")
p("")

p("### Latenz und Neutralität unter der Decke")
p("")
p("| Überabtastung | Latenz gemeldet | gemessen | Betrag 20 Hz bis 20 kHz | Phase gegen die reine Verzögerung | Ordner |")
p("|---|---:|---:|---:|---:|---|")
for n, text in [("aus", "Aus"), ("2x", "2×"), ("4x", "4×"), ("8x", "8×"), ("16x", "16×"), ("32x", "32×")]:
    e = daten(f"clipper-neutral-{n}")["ergebnis"]
    ms = e["latenz_bezug"] / 48.0
    p(f"| {text} | {e['latenz_bezug']} Samples ({z(ms, 2)} ms) | {e['latenz_spitze']} Samples | ±{z(e['neutral']['betrag_max_db'], 4)} dB | {z(e['neutral']['phase_max_grad'], 2)}° bei {z(e['neutral']['phase_bei_hz'] / 1000, 1)} kHz | `clipper-neutral-{n}` |")
p("")
p("Die Phase weicht bei 20 kHz ab, weil ADAA und Ausgleich zusammen 0,056 Samples der hohen Rate Laufzeit")
p("übrig lassen (bei 2× also 0,028 Samples der Basisrate, bei 32× 0,002).")
p("")

p("### Decke und wahre Spitze")
p("")
p("Programm-Material, 20 s, 12 dB in die Decke bei −1 dBFS, hart. „Genau“ misst mit einem langen Sinc-Filter.")
p("")
p("| Überabtastung | Sample-Spitze | wahre Spitze (BS.1770-4) | wahre Spitze (genau) | Ordner |")
p("|---|---:|---:|---:|---|")
for n, text in [("aus", "Aus"), ("4x", "4×")]:
    g = daten(f"clipper-spitzen-{n}")["ergebnis"]["aus_gesamt"]
    p(f"| {text} | {z(g['sample_dbfs'], 4)} dBFS | {z(g['true_peak_dbtp'], 2)} dBTP | {z(g['genau_dbtp'], 2)} dBTP | `clipper-spitzen-{n}` |")
p("")
p("Kein Sample liegt über der Decke. Zwischen den Samples liegt ein abgeschnittenes Signal höher; das zeigt")
p("das Fenster als „Spitze“ in dBTP.")
p("")
la = daten("clipper-lautheit-aus")["ergebnis"]["aus"]["integriert_lufs"]
l4 = daten("clipper-lautheit-4x")["ergebnis"]["aus"]["integriert_lufs"]
p(f"Lautheit desselben Materials am Ausgang: ohne Überabtastung {z(la, 2)} LUFS, mit 4× {z(l4, 2)} LUFS")
p(f"(`clipper-lautheit-aus`, `clipper-lautheit-4x`). Der Unterschied von {z(la - l4, 2)} LU ist die Absenkung der Wachstufe:")
p("Mit Überabtastung liegen die Überschwinger des Filters auf der Decke und der Rest entsprechend darunter.")
p("")


def cpu_zeile(text, name):
    l = leistung(name)
    return f"| {text} | {z(l['median_ns'] / 1000)} µs ({z(l['last_median_prozent'], 2)} %) | {z(l['p99_ns'] / 1000)} µs ({z(l['last_p99_prozent'], 2)} %) | `{name}` |"


p("### Rechenzeit")
p("")
p("Je Block von 512 Samples (10,67 ms); in Klammern der Anteil eines Kerns. Gemessen auf belastetem Rechner.")
p("")
p("| Einstellung | Median | 99 % der Blöcke | Ordner |")
p("|---|---:|---:|---|")
p(cpu_zeile("Clipper, ohne Überabtastung", "clipper-cpu-aus"))
p(cpu_zeile("Clipper, 4× (Werkseinstellung)", "clipper-cpu-4x"))
p(cpu_zeile("Clipper, 32×", "clipper-cpu-32x"))
p(cpu_zeile("Transient-Shaper", "transient-cpu"))
p(cpu_zeile("Überdreht, Tiefe 100 %", "aufab-cpu"))
p("")

# ------------------------------------------------------------------ Transient-Shaper
p("## Transient-Shaper (OSY-109)")
p("")
p("### Zeitverhalten")
p("")
p("Ton von 1 kHz springt bei 0,5 s von −40 auf −6 dBFS (Anschlag) und bei 1,0 s zurück (Ausklang).")
p("Pegeländerung des Tons zu den Zeiten nach dem Sprung, über eine Periode gemittelt.")
p("")


def verlauf(name):
    v = daten(name)["ergebnis"]["verlauf"]
    return v["zeit_s"], v["verstaerkung_db"]


def bei(t, g, wann):
    i = min(range(len(t)), key=lambda i: abs(t[i] - wann))
    return g[i]


zeiten_ms = [1, 2, 5, 10, 20, 50, 100, 200, 400]
p("| Regler | Sprung | " + " | ".join(f"{m} ms" for m in zeiten_ms) + " | Ordner |")
p("|---|---|" + "---:|" * len(zeiten_ms) + "---|")
for name, text, t0, was in [
    ("transient-sprung-anschlag-plus", "Anschlag +100 %", 0.5, "aufwärts"),
    ("transient-sprung-anschlag-minus", "Anschlag −100 %", 0.5, "aufwärts"),
    ("transient-sprung-ausklang-plus", "Ausklang +100 %", 1.0, "abwärts"),
    ("transient-sprung-ausklang-minus", "Ausklang −100 %", 1.0, "abwärts"),
]:
    t, g = verlauf(name)
    werte = [bei(t, g, t0 + m / 1000) for m in zeiten_ms]
    p(f"| {text} | {was} | " + " | ".join(f"{z(w)} dB" for w in werte) + f" | `{name}` |")
p("")
p("Beim Sprung aufwärts wirkt nur der Anschlag, beim Sprung abwärts nur der Ausklang; der jeweils andere")
p("Regler ändert an diesen Stellen nichts (weniger als 0,1 dB).")
p("")

p("### Verzerrung")
p("")
p("Stehende Töne mit vollen Reglern (Anschlag +100 %, Ausklang +100 %). Ein stehender Ton hat keinen Anschlag")
p("und keinen Ausklang: Er bleibt unberührt.")
p("")
p("| Ton | Pegel | Verstärkung | THD | THD+N | Ordner |")
p("|---:|---:|---:|---:|---:|---|")
for name in ["transient-harm-voll-6", "transient-harm-voll-20"]:
    for ton in daten(name)["ergebnis"]["toene"]:
        p(f"| {z(ton['frequenz_hz'], 0)} Hz | {z(ton['pegel_ein_dbfs'], 0)} dBFS | {z(ton['verstaerkung_db'], 3)} dB | {z(ton['thd_db'])} dB | {z(ton['thd_n_db'])} dB | `{name}` |")
p("")
zt = daten("transient-zweiton-voll")["ergebnis"]
p("Zweiton 18 kHz + 19 kHz mit je −6 dBFS, volle Regler (`transient-zweiton-voll`): Die Hüllkurve zweier gleich")
p("lauter Töne schwebt mit 1 kHz zwischen null und der doppelten Amplitude; das Gerät hält das für 1000 Anschläge")
p("je Sekunde und formt sie. Die Mischprodukte sind also seine Wirkung an einem Signal, das es so in Musik")
p("nicht gibt:")
p("")
for k, text in [
    ("imd3_dbc", "Produkte 3. Ordnung neben den Tönen, das stärkere"),
    ("produkt_summe_dbc", "Summe der Produkte unter der halben Abtastrate"),
    ("falt_summe_dbc", "Summe der Faltprodukte (Aliasing)"),
    ("differenz_dbc", "Differenzton bei 1 kHz"),
]:
    p(f"- {text}: {z(zt[k])} dBc")
p("")

e = daten("transient-neutral")["ergebnis"]
p("### Latenz und Neutralität")
p("")
p(f"Regler auf 0 % (`transient-neutral`): Latenz gemeldet {e['latenz_bezug']} Samples (1,5 ms), gemessen {e['latenz_spitze']} Samples;")
p(f"Betrag ±{hoch(e['neutral']['betrag_max_db'])} dB, Phase {hoch(e['neutral']['phase_max_grad'])}° gegen die reine Verzögerung: Der Ausgang ist der")
p("verzögerte Eingang.")
p("")

# ------------------------------------------------------------------ Überdreht
p("## Überdreht (OSY-110)")
p("")
e = daten("aufab-summe-tiefe-0")["ergebnis"]
p("### Summe der Bänder bei Tiefe 0")
p("")
p(f"`aufab-summe-tiefe-0`: größte Abweichung des Betrags von 0 dB zwischen 20 Hz und 20 kHz {hoch(e['neutral']['betrag_max_db'])} dB,")
p(f"Latenz gemeldet {e['latenz_bezug']} Samples, gemessen {e['latenz_spitze']} Samples. Die Phase dreht an den beiden Kanten")
p("(88,3 Hz und 2,5 kHz) um je 360°: Die Summe ist ein Allpass, wie bei jeder minimalphasigen Frequenzweiche.")
p("")

BAENDER = [
    dict(name="Tiefen", s_auf=-40.8, r_auf=4.17, s_ab=-33.8, r_ab=66.7, pegel=10.3),
    dict(name="Mitten", s_auf=-41.8, r_auf=4.17, s_ab=-30.2, r_ab=66.7, pegel=5.7),
    dict(name="Höhen", s_auf=-40.8, r_auf=4.17, s_ab=-35.5, r_ab=float("inf"), pegel=10.3),
]
TRENNUNG = [88.3, 2500.0]


def gewichte(f):
    t = lambda hz: math.tan(math.pi * hz / 48000.0)
    tief = lambda fc: 1.0 / (1.0 + (t(f) / t(fc)) ** 4)
    t1, t2 = tief(TRENNUNG[0]), tief(TRENNUNG[1])
    return [t1, (1 - t1) * t2, (1 - t1) * (1 - t2)]


def band_db(b, l, tiefe):
    auf = min(max((b["s_auf"] - l) * (1 - 1 / b["r_auf"]), 0.0), 36.0)
    ab = -max((l - b["s_ab"]) * (1 - 1 / b["r_ab"]), 0.0)
    return tiefe * (auf + ab + b["pegel"])


def soll_db(f, pegel, tiefe):
    s = 0.0
    for b, w in zip(BAENDER, gewichte(f)):
        s += w * 10 ** (band_db(b, pegel + 20 * math.log10(w), tiefe) / 20)
    return 20 * math.log10(s)


p("### Kennlinie je Band")
p("")
p("Stehender Ton in der Mitte des Bands, Tiefe 100 %. Verstärkung des ganzen Geräts in dB. Das Soll rechnet")
p("mit den Gewichten der Frequenzweiche und den Kennlinien der drei Bänder (auch mit dem, was neben dem Band")
p("durchsickert und dort angehoben wird).")
p("")
p("| Eingang | Tiefen (40 Hz) | Mitten (500 Hz) | Höhen (6 kHz) | Mitten bei Tiefe 50 % |")
p("|---:|---:|---:|---:|---:|")
kl = {n: daten(f"aufab-kennlinie-{n}")["ergebnis"] for n in ["tiefen", "mitten", "hoehen", "mitten-tiefe-50"]}
for ein in [-70, -60, -50, -44, -40, -36, -30, -24, -18, -12, -6, 0]:
    zeile = [f"{z(ein, 0)} dBFS"]
    for n in ["tiefen", "mitten", "hoehen", "mitten-tiefe-50"]:
        pt = min(kl[n]["punkte"], key=lambda q: abs(q["ein_dbfs"] - ein))
        zeile.append(f"{z(pt['verstaerkung_db'], 2)} dB")
    p("| " + " | ".join(zeile) + " |")
p("")
for n, text, tiefe in [("tiefen", "Tiefen", 1.0), ("mitten", "Mitten", 1.0), ("hoehen", "Höhen", 1.0), ("mitten-tiefe-50", "Mitten bei Tiefe 50 %", 0.5)]:
    f = kl[n]["frequenz_hz"]
    abw = max(abs(q["verstaerkung_db"] - soll_db(f, q["ein_dbfs"], tiefe)) for q in kl[n]["punkte"])
    p(f"- {text} ({z(f, 0)} Hz): größte Abweichung vom Soll {z(abw, 3)} dB (`aufab-kennlinie-{n}`)")
p("")

p("### Zeitverhalten")
p("")
p("Ton von 500 Hz springt bei 1 s von −36 auf −6 dBFS und bei 2 s zurück, Tiefe 100 %, Zeit 100 %")
p("(`aufab-sprung-mitten`). Verstärkung zu den Zeiten nach dem Sprung:")
p("")
t, g = verlauf("aufab-sprung-mitten")
zeiten_ms = [10, 20, 50, 100, 200, 500, 1000]
p("| Sprung | vorher | " + " | ".join(f"{m} ms" for m in zeiten_ms) + " |")
p("|---|---:|" + "---:|" * len(zeiten_ms))
for text, t0 in [("aufwärts (Attack)", 1.0), ("abwärts (Release)", 2.0)]:
    werte = [bei(t, g, t0 + m / 1000) for m in zeiten_ms]
    p(f"| {text} | {z(bei(t, g, t0 - 0.01))} dB | " + " | ".join(f"{z(w)} dB" for w in werte) + " |")
p("")
p("In den ersten 10 ms nach einem Sprung schwingt die Frequenzweiche auf die Kante des Testtons aus; die")
p("Messung des Trägers ist dort nicht aussagekräftig.")
p("")

p("### Verzerrung")
p("")
p("Stehende Töne, Tiefe 100 %, bei Zeit 100 % und bei der kürzesten Zeit (10 %).")
p("")
p("| Ton | Pegel | Zeit 100 %: THD | Zeit 10 %: THD | Ordner |")
p("|---:|---:|---:|---:|---|")
for pegel in ["12", "40"]:
    a = daten(f"aufab-harm-{pegel}")["ergebnis"]["toene"]
    b = daten(f"aufab-harm-zeit-10-{pegel}")["ergebnis"]["toene"]
    for x, y in zip(a, b):
        p(f"| {z(x['frequenz_hz'], 0)} Hz | {z(x['pegel_ein_dbfs'], 0)} dBFS | {z(x['thd_db'])} dB | {z(y['thd_db'])} dB | `aufab-harm-{pegel}`, `aufab-harm-zeit-10-{pegel}` |")
p("")

sys.stdout.write("\n".join(aus) + "\n")
