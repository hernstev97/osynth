#!/usr/bin/env python3
"""Pegelverlauf je Spur aus der Absturztest-Aufnahme (Kanäle: L, R, Drums intern, Serum 2, Dragonfly-Rückweg)."""
import sys, json, wave
import numpy as np
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt

wav, rep, out = sys.argv[1], sys.argv[2], sys.argv[3]
w = wave.open(wav) if False else None
# 32-bit-Float-WAV direkt lesen (wave kann kein Float): Header überspringen
raw = open(wav, "rb").read()
i = raw.find(b"data")
n_ch = int.from_bytes(raw[22:24], "little")
sr = int.from_bytes(raw[24:28], "little")
data = np.frombuffer(raw[i + 8:], dtype="<f4")
data = data[: len(data) // n_ch * n_ch].reshape(-1, n_ch)
r = json.load(open(rep))
win = int(sr * 0.05)
nwin = len(data) // win
t = np.arange(nwin) * 0.05
names = ["Drums (intern, Engine)", "Serum 2 (VST3, eigener Prozess)", "Dragonfly Hall (CLAP, eigener Prozess)"]
cols = [2, 3, 4]
colors = ["#4c9be8", "#e8734c", "#6cc46c"]
fig, ax = plt.subplots(figsize=(12, 4.8), dpi=130)
fig.patch.set_facecolor("#16181c"); ax.set_facecolor("#16181c")
summary = {}
for name, c, col in zip(names, cols, colors):
    x = data[: nwin * win, c].reshape(nwin, win)
    rms = np.sqrt((x ** 2).mean(axis=1))
    db = 20 * np.log10(np.maximum(rms, 1e-6))
    ax.plot(t, db, label=name, color=col, lw=1.4)
    summary[name] = db
# Aufnahme beginnt mit der Engine (~0,15 s nach Start); Ereigniszeiten aus dem Bericht
off = 0.15
for e in r["ereignisse"]:
    if e["event"] == "kill":
        ax.axvline(e["t"] - off, color="#ff5555", ls="--", lw=1)
        ax.text(e["t"] - off + 0.05, -8, "kill -9\n" + e["plugin"].split(" (")[0], color="#ff8888", fontsize=8, va="top")
for e in r["neustarts"]:
    ax.axvline(e["t"] - off, color="#ffd166", ls=":", lw=1)
    ax.text(e["t"] - off + 0.05, -30, "neu gestartet\n+ Zustand", color="#ffd166", fontsize=8, va="top")
ax.set_ylim(-70, 0); ax.set_xlim(0, t[-1])
ax.set_xlabel("Zeit (s)", color="#ccc"); ax.set_ylabel("Pegel RMS (dBFS, 50 ms)", color="#ccc")
ax.tick_params(colors="#aaa"); [s.set_color("#444") for s in ax.spines.values()]
ax.grid(color="#2a2d33")
ax.legend(loc="lower left", facecolor="#22252b", edgecolor="#444", labelcolor="#ddd", fontsize=9)
ax.set_title("OSYNTH Absturztest: Plugin-Prozesse werden abgeschossen, die Engine spielt weiter", color="#eee", fontsize=11)
fig.tight_layout(); fig.savefig(out, facecolor=fig.get_facecolor())
# Zahlen: Pegel der anderen Spuren rund um die Abstürze
def seg(name, a, b):
    s = summary[name][int(a / 0.05): int(b / 0.05)]
    return float(np.min(s)), float(np.mean(s))
for e in r["ereignisse"]:
    if e["event"] != "kill": continue
    k = e["t"] - off
    for name in names:
        mn, mean = seg(name, k, k + 1.0)
        print(f"nach kill {e['plugin'].split(' (')[0]:10s} (t={k:.2f}s) {name:40s} 1 s danach: min {mn:6.1f} dB, Mittel {mean:6.1f} dB")
