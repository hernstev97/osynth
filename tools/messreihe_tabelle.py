#!/usr/bin/env python3
"""Fasst die JSON-Berichte der Messreihe (tools/messreihe.sh) zu Markdown-Tabellen zusammen."""
import json, sys
d = sys.argv[1] if len(sys.argv) > 1 else "docs/messungen/plugins"
def load(q, qos, cfg):
    return json.load(open(f"{d}/q{q}-qos{qos}-{cfg}.json"))
def f(x): return f"{x:.0f}"
print("**A. Reine Kosten der Trennung** (Echo-Prozess ohne Plugin: Block hin, kopieren, zurück)\n")
print("| Puffer (Blockdauer) | Tiefschlaf-Sperre | Rundlauf Median | p99 | Maximum | verpasste Blöcke | Aussetzer (xruns) |")
print("|---|---|---|---|---|---|---|")
for q in (64, 128, 256):
    for qos in ("aus", "20"):
        r = load(q, qos, "echo"); p = r["plugins"][0]
        print(f"| {q} ({r['periode_us']/1000:.2f} ms) | {'ja (20 µs)' if qos=='20' else 'nein'} | {p['rundlauf_us']['p50']:.1f} µs | {f(p['rundlauf_us']['p99'])} µs | {f(p['rundlauf_us']['max'])} µs | {p['zu_spaet']+p['noch_beschaeftigt']} von {p['bloecke']} | {r['xruns']} |")
print("\n**B. Serum 2 (VST3) und Dragonfly Hall (CLAP), je eigener Prozess, parallel angestoßen**\n")
print("| Puffer | Tiefschlaf-Sperre | Serum Rechenzeit Median / max | Dragonfly Rechenzeit Median / max | ganzer Audio-Block p99 / max | Anteil an Blockdauer (max) | verpasst | xruns | CPU Engine / Serum / Dragonfly (% eines Kerns) |")
print("|---|---|---|---|---|---|---|---|---|")
for q in (64, 128, 256):
    for qos in ("aus", "20"):
        r = load(q, qos, "serum+dragonfly"); s, h = r["plugins"]
        cb = r["callback_dauer_us"]; cpu = [c["cpu_prozent_eines_kerns"] for c in r["cpu"]]
        miss = sum(p["zu_spaet"] + p["noch_beschaeftigt"] for p in r["plugins"])
        print(f"| {q} | {'ja' if qos=='20' else 'nein'} | {f(s['plugin_rechenzeit_us']['p50'])} / {f(s['plugin_rechenzeit_us']['max'])} µs | {f(h['plugin_rechenzeit_us']['p50'])} / {f(h['plugin_rechenzeit_us']['max'])} µs | {f(cb['p99'])} / {f(cb['max'])} µs | {cb['max']/r['periode_us']*100:.0f} % | {miss} | {r['xruns']} | {cpu[0]} / {cpu[1]} / {cpu[2]} |")
print("\n**C. Acht Plugin-Prozesse gleichzeitig** (je 50 µs künstliche Last, parallel angestoßen; nacheinander wären es mindestens 400 µs)\n")
print("| Puffer | Tiefschlaf-Sperre | ganzer Audio-Block Median / p99 / max | Anteil an Blockdauer (max) | verpasst | xruns |")
print("|---|---|---|---|---|---|")
for q in (64, 128, 256):
    for qos in ("aus", "20"):
        r = load(q, qos, "8xecho50"); cb = r["callback_dauer_us"]
        miss = sum(p["zu_spaet"] + p["noch_beschaeftigt"] for p in r["plugins"])
        print(f"| {q} | {'ja' if qos=='20' else 'nein'} | {f(cb['p50'])} / {f(cb['p99'])} / {f(cb['max'])} µs | {cb['max']/r['periode_us']*100:.0f} % | {miss} | {r['xruns']} |")
