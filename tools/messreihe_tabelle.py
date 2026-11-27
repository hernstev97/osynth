#!/usr/bin/env python3
"""Fasst die JSON-Berichte der Messreihe zu Markdown-Tabellen zusammen."""
import json, glob, os, sys
d = sys.argv[1] if len(sys.argv) > 1 else "docs/messungen/plugins"
rows = []
for f in sorted(glob.glob(f"{d}/q*.json")):
    r = json.load(open(f))
    name = os.path.basename(f)[:-5]
    q, qos, cfg = name.split("-", 2)
    for p in r["plugins"]:
        rows.append(dict(q=r["puffer_samples"], per=r["periode_us"], qos=qos.replace("qos", ""), cfg=cfg, plugin=p["plugin"],
            blocks=p["bloecke"], late=p["zu_spaet"] + p["noch_beschaeftigt"], rtt50=p["rundlauf_us"]["p50"], rtt99=p["rundlauf_us"]["p99"],
            rttmax=p["rundlauf_us"]["max"], ov50=p["mehraufwand_trennung_us"]["p50"], ov99=p["mehraufwand_trennung_us"]["p99"],
            pl50=p["plugin_rechenzeit_us"]["p50"], xruns=r["xruns"], cb99=r["callback_dauer_us"]["p99"], cbmax=r["callback_dauer_us"]["max"],
            dsp=r["jack_dsp_last_prozent"]["mittel"], dspmax=r["jack_dsp_last_prozent"]["max"], cpu=r["cpu"], alloc=r["reservierungen_engine_audio_thread"],
            walloc=sum(w["reservierungen_host_code"] for w in r["reservierungen_worker"]), palloc=sum(w["reservierungen_im_plugin"] for w in r["reservierungen_worker"])))
def fmt(x): return f"{x:.0f}" if x >= 10 else f"{x:.1f}"
print("| Puffer | Tiefschlaf-Sperre | Aufbau | Plugin | Blöcke | verpasst | Rundlauf p50 / p99 / max (µs) | davon Trennung p50 / p99 (µs) | Callback p99 / max (µs) | xruns |")
print("|---|---|---|---|---|---|---|---|---|---|")
seen = set()
for r in rows:
    key = (r["q"], r["qos"], r["cfg"])
    if r["cfg"] == "8xecho50" and key in seen:
        continue
    seen.add(key)
    pl = "8 × Echo (je 50 µs Last)" if r["cfg"] == "8xecho50" else r["plugin"]
    print(f"| {r['q']} ({r['per']/1000:.2f} ms) | {'aus' if r['qos']=='aus' else r['qos']+' µs'} | {r['cfg']} | {pl} | {r['blocks']} | {r['late']} | {fmt(r['rtt50'])} / {fmt(r['rtt99'])} / {fmt(r['rttmax'])} | {fmt(r['ov50'])} / {fmt(r['ov99'])} | {fmt(r['cb99'])} / {fmt(r['cbmax'])} | {r['xruns']} |")
print()
print("| Puffer | Tiefschlaf-Sperre | Aufbau | CPU je Prozess (% eines Kerns) | JACK-DSP-Last Mittel / Max | Reservierungen Engine / Worker-Host / im Plugin |")
print("|---|---|---|---|---|---|")
seen = set()
for r in rows:
    key = (r["q"], r["qos"], r["cfg"])
    if key in seen: continue
    seen.add(key)
    cpu = ", ".join(f"{c['prozess'].split(' (')[0]} {c['cpu_prozent_eines_kerns']}" for c in r["cpu"][:3]) + (" …" if len(r["cpu"]) > 3 else "")
    if r["cfg"] == "8xecho50":
        cpu = f"Engine {r['cpu'][0]['cpu_prozent_eines_kerns']}, Worker je ≈{sum(c['cpu_prozent_eines_kerns'] for c in r['cpu'][1:])/max(1,len(r['cpu'])-1):.1f}"
    print(f"| {r['q']} | {'aus' if r['qos']=='aus' else r['qos']+' µs'} | {r['cfg']} | {cpu} | {r['dsp']:.1f} % / {r['dspmax']:.1f} % | {r['alloc']} / {r['walloc']} / {r['palloc']} |")
