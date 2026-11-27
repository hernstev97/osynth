// Gemeinsame Beispieldaten und Zeichenhelfer für alle drei Entwürfe.
// Nur Attrappen: statisch, kein Audio.

const DAW = (() => {
  function rng(seed) {
    let a = seed >>> 0;
    return () => {
      a = (a + 0x6d2b79f5) >>> 0;
      let t = a;
      t = Math.imul(t ^ (t >>> 15), t | 1);
      t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
  }

  const BARS = 32; // sichtbar: Takt 1 bis 33
  const sections = [
    { name: "Intro", from: 1, to: 9 },
    { name: "Aufbau", from: 9, to: 17 },
    { name: "Drop", from: 17, to: 25 },
    { name: "Break", from: 25, to: 29 },
    { name: "Drop 2", from: 29, to: 33 },
  ];

  // type: audio | midi; kind steuert Wellenform bzw. Noten
  const tracks = [
    { id: "kick", name: "Kick", type: "audio", kind: "kick", c: 0,
      regions: [{ from: 1, to: 9, label: "Kick_Intro", lp: true }, { from: 9, to: 25, label: "Kick 128" }, { from: 29, to: 33, label: "Kick 128" }],
      vol: -3.2, pan: 0, lvl: 0.86, peak: 0.9, inserts: ["EQ", "Saturator"], bus: "Drums" },
    { id: "clap", name: "Snare & Clap", type: "audio", kind: "clap", c: 1,
      regions: [{ from: 9, to: 25, label: "Clap_Tight" }, { from: 29, to: 33, label: "Clap_Tight" }],
      vol: -6.0, pan: 0, lvl: 0.7, peak: 0.76, inserts: ["EQ", "Transient"], bus: "Drums" },
    { id: "hats", name: "Hats", type: "audio", kind: "hats", c: 2,
      regions: [{ from: 5, to: 25, label: "Hats_Open_16" }, { from: 29, to: 33, label: "Hats_Open_16" }],
      vol: -11.5, pan: 0.18, lvl: 0.52, peak: 0.6, inserts: ["EQ"], bus: "Drums" },
    { id: "bass", name: "Bass", type: "midi", kind: "bass", c: 3, plugin: "Serum 2",
      regions: [{ from: 9, to: 17, label: "Bass A" }, { from: 17, to: 25, label: "Bass Drop" }, { from: 29, to: 33, label: "Bass Drop" }],
      vol: -4.8, pan: 0, lvl: 0.8, peak: 0.84, inserts: ["Serum 2", "EQ", "Kompressor", "Hall"], bus: "Music", sel: true },
    { id: "pad", name: "Pad", type: "midi", kind: "pad", c: 4, plugin: "Vital",
      regions: [{ from: 1, to: 17, label: "Pad Akkorde" }, { from: 25, to: 33, label: "Pad Break" }],
      vol: -9.0, pan: -0.1, lvl: 0.48, peak: 0.55, inserts: ["Vital", "Chorus", "EQ"], bus: "Music" },
    { id: "lead", name: "Lead", type: "midi", kind: "lead", c: 5, plugin: "Serum 2",
      regions: [{ from: 17, to: 25, label: "Lead Hook" }, { from: 29, to: 33, label: "Lead Hook" }],
      vol: -7.4, pan: 0.05, lvl: 0.62, peak: 0.7, inserts: ["Serum 2", "Delay", "EQ"], bus: "Music" },
    { id: "vox", name: "Vocal Chop", type: "audio", kind: "vocal", c: 6,
      regions: [{ from: 13, to: 17, label: "Vox_Chop_F" }, { from: 21, to: 25, label: "Vox_Chop_F" }, { from: 26, to: 29, label: "Vox_Reverse" }],
      vol: -8.1, pan: -0.22, lvl: 0.44, peak: 0.58, inserts: ["Tune", "EQ", "Kompressor"], bus: "Music" },
    { id: "fx", name: "FX", type: "audio", kind: "fx", c: 7,
      regions: [{ from: 7, to: 9, label: "Riser", fx: "riser" }, { from: 15, to: 17, label: "Riser Long", fx: "riser" }, { from: 17, to: 19, label: "Impact", fx: "impact" }, { from: 27, to: 29, label: "Sweep", fx: "riser" }],
      vol: -12.0, pan: 0, lvl: 0.3, peak: 0.42, inserts: ["Filter"], bus: "Music" },
  ];

  const busses = [
    { id: "drums", name: "Drums Bus", c: 8, vol: -1.5, pan: 0, lvl: 0.84, peak: 0.88, inserts: ["Glue", "Clipper"] },
    { id: "music", name: "Music Bus", c: 9, vol: -2.0, pan: 0, lvl: 0.78, peak: 0.82, inserts: ["EQ", "Kompressor"] },
    { id: "hall", name: "Hall Return", c: 10, vol: -8.0, pan: 0, lvl: 0.36, peak: 0.44, inserts: ["Hall"] },
    { id: "delay", name: "Delay Return", c: 10, vol: -10.0, pan: 0, lvl: 0.28, peak: 0.36, inserts: ["Delay"] },
  ];
  const master = { id: "master", name: "Master", vol: 0.0, lvl: 0.82, peak: 0.86, inserts: ["EQ", "Limiter"] };

  // Geräte-Kette der Bass-Spur
  const chain = [
    { name: "Serum 2", kind: "instrument", fmt: "VST3", preset: "BS Neuro Reese", cpu: "4,1 %",
      macros: [
        { n: "Growl", v: 0.62, d: "62 %", col: 0 },
        { n: "Wobble", v: 0.35, d: "35 %", col: 1 },
        { n: "Sub", v: 0.8, d: "80 %", col: 2 },
        { n: "Breite", v: 0.45, d: "45 %", col: 3 },
        { n: "Filter", v: 0.55, d: "1,8 kHz", col: 4 },
        { n: "Reso", v: 0.3, d: "30 %", col: 5 },
        { n: "Hüllkurve", v: 0.7, d: "70 %", col: 0 },
        { n: "Volume", v: 0.78, d: "-2,0 dB", col: 6 },
      ] },
    { name: "Kanal-EQ", kind: "eq", fmt: "intern", cpu: "0,3 %",
      bands: [
        { n: "Low Cut", f: "32 Hz", g: "", col: 4 },
        { n: "Low", f: "110 Hz", g: "+2,0 dB", col: 1 },
        { n: "Mitte", f: "420 Hz", g: "-3,5 dB", col: 3 },
        { n: "High", f: "6,8 kHz", g: "+1,5 dB", col: 0 },
      ],
      macros: [
        { n: "Frequenz", v: 0.38, d: "420 Hz", col: 3 },
        { n: "Gain", v: 0.36, d: "-3,5 dB", col: 3 },
        { n: "Güte", v: 0.5, d: "1,4", col: 3 },
        { n: "Ausgang", v: 0.5, d: "0,0 dB", col: 6 },
      ] },
    { name: "Kompressor", kind: "comp", fmt: "intern", cpu: "0,4 %", gr: 0.32,
      macros: [
        { n: "Schwelle", v: 0.42, d: "-18 dB", col: 5 },
        { n: "Ratio", v: 0.5, d: "4 : 1", col: 5 },
        { n: "Attack", v: 0.28, d: "10 ms", col: 1 },
        { n: "Release", v: 0.46, d: "120 ms", col: 1 },
        { n: "Make-up", v: 0.6, d: "+3,0 dB", col: 6 },
        { n: "Mix", v: 1.0, d: "100 %", col: 2 },
      ] },
    { name: "Hall", kind: "reverb", fmt: "CLAP", cpu: "1,2 %",
      macros: [
        { n: "Größe", v: 0.66, d: "66 %", col: 3 },
        { n: "Nachhall", v: 0.5, d: "2,4 s", col: 3 },
        { n: "Pre-Delay", v: 0.22, d: "22 ms", col: 4 },
        { n: "Dämpfung", v: 0.58, d: "5,2 kHz", col: 4 },
        { n: "Breite", v: 0.9, d: "90 %", col: 0 },
        { n: "Dry/Wet", v: 0.18, d: "18 %", col: 6 },
      ] },
  ];

  // ---------- Wellenformen ----------
  function amp(kind, b, beats, r, ctx) {
    const p = b % 1;
    switch (kind) {
      case "kick": return Math.exp(-p * 8) * 0.95 + 0.02;
      case "clap": return (Math.floor(b) % 2 === 1 ? Math.exp(-p * 6) * 0.8 : 0) + 0.025;
      case "hats": { const p8 = (b * 2) % 1; const off = Math.floor(b * 2) % 2 === 1; return Math.exp(-p8 * 12) * (off ? 0.62 : 0.34) + 0.03; }
      case "vocal": {
        for (const s of ctx.syl) if (b >= s.a && b < s.a + s.l) { const q = (b - s.a) / s.l; return Math.sin(Math.PI * Math.min(1, q * 1.4)) ** 0.6 * s.v; }
        return 0.015;
      }
      case "riser": return Math.pow(b / beats, 2.2) * 0.92 + 0.03;
      case "impact": return Math.exp(-b * 0.9) * 0.95 + 0.01;
      default: return 0.5;
    }
  }

  function wavePath(kind, beats, w, h, seed, opts = {}) {
    const r = rng(seed);
    const ctx = {};
    if (kind === "vocal") {
      ctx.syl = [];
      for (let b = 0; b < beats; b += 0.5) if (r() < 0.55) { const l = 0.2 + r() * 0.55; ctx.syl.push({ a: b, l, v: 0.45 + r() * 0.45 }); b += l - 0.25; }
    }
    const step = opts.step || 1.2;
    const n = Math.max(2, Math.floor(w / step));
    const top = [], bot = [];
    const mid = h / 2;
    for (let i = 0; i <= n; i++) {
      const x = (i / n) * w;
      const b = (i / n) * beats;
      let a = amp(kind, b, beats, r, ctx) * (0.72 + 0.28 * r());
      if (opts.lp) a *= 0.6;
      a = Math.min(1, a);
      const y = a * mid * 0.94;
      top.push(`${x.toFixed(1)},${(mid - y).toFixed(1)}`);
      bot.push(`${x.toFixed(1)},${(mid + y * (0.85 + 0.15 * r())).toFixed(1)}`);
    }
    return "M" + top.join("L") + "L" + bot.reverse().join("L") + "Z";
  }

  // ---------- MIDI-Noten ----------
  // liefert [{s: Beat-Start, l: Länge in Beats, p: 0..1 (0 = unten)}]
  function notes(kind, beats, seed) {
    const r = rng(seed);
    const out = [];
    if (kind === "bass") {
      const prog = [0.22, 0.22, 0.36, 0.14];
      for (let b = 0; b < beats; b += 1) {
        const bar = Math.floor(b / 4);
        const root = prog[Math.floor(bar / 2) % 4];
        out.push({ s: b + 0.5, l: 0.46, p: root });
        if (r() < 0.35) out.push({ s: b, l: 0.22, p: root - 0.08 });
        if (b % 4 === 3 && r() < 0.6) out.push({ s: b + 0.75, l: 0.2, p: root + 0.3 });
      }
    } else if (kind === "pad") {
      const chords = [[0.3, 0.45, 0.6, 0.72], [0.25, 0.42, 0.55, 0.7], [0.36, 0.5, 0.62, 0.8], [0.2, 0.38, 0.52, 0.66]];
      for (let b = 0, k = 0; b < beats; b += 8, k++) for (const p of chords[k % 4]) out.push({ s: b, l: 7.8, p });
    } else if (kind === "lead") {
      let p = 0.55;
      const motif = [];
      for (let i = 0; i < 16; i++) motif.push({ s: i * 0.5, on: r() < 0.7, l: r() < 0.3 ? 0.9 : 0.4, dp: (r() - 0.5) * 0.22 });
      for (let b = 0; b < beats; b += 8) {
        p = 0.55;
        for (const m of motif) { p = Math.max(0.2, Math.min(0.9, p + m.dp)); if (m.on) out.push({ s: b + m.s, l: m.l, p }); }
      }
    }
    return out;
  }

  // ---------- Regler ----------
  function polar(cx, cy, r, deg) { const a = ((deg - 90) * Math.PI) / 180; return [cx + r * Math.cos(a), cy + r * Math.sin(a)]; }
  function arc(cx, cy, r, a0, a1) {
    const [x0, y0] = polar(cx, cy, r, a0), [x1, y1] = polar(cx, cy, r, a1);
    const large = Math.abs(a1 - a0) > 180 ? 1 : 0;
    return `M${x0.toFixed(2)},${y0.toFixed(2)}A${r},${r} 0 ${large} 1 ${x1.toFixed(2)},${y1.toFixed(2)}`;
  }
  // o: {size, track, value, cap, pointer, width, bipolar, capStroke}
  function knob(v, o = {}) {
    const s = o.size || 40, c = s / 2, r = s / 2 - (o.width || 3) - 1, w = o.width || 3;
    const A0 = -135, A1 = 135;
    const av = A0 + (A1 - A0) * v;
    const from = o.bipolar ? 0 : A0;
    const [px, py] = polar(c, c, r * 0.62, av);
    const [px2, py2] = polar(c, c, r * 0.12, av);
    const valArc = Math.abs(av - from) < 0.5 ? "" : `<path d="${arc(c, c, r, Math.min(from, av), Math.max(from, av))}" stroke="${o.value || "#f90"}" stroke-width="${w}" fill="none" stroke-linecap="round"/>`;
    return `<svg class="knob" width="${s}" height="${s}" viewBox="0 0 ${s} ${s}">
      <path d="${arc(c, c, r, A0, A1)}" stroke="${o.track || "#444"}" stroke-width="${w}" fill="none" stroke-linecap="round"/>
      ${valArc}
      ${o.cap ? `<circle cx="${c}" cy="${c}" r="${r * 0.7}" fill="${o.cap}" ${o.capStroke ? `stroke="${o.capStroke}" stroke-width="1"` : ""}/>` : ""}
      <line x1="${px2.toFixed(2)}" y1="${py2.toFixed(2)}" x2="${px.toFixed(2)}" y2="${py.toFixed(2)}" stroke="${o.pointer || "#fff"}" stroke-width="${Math.max(1.5, w * 0.6)}" stroke-linecap="round"/>
    </svg>`;
  }

  // EQ-Kurve als Pfad (w x h)
  function eqCurve(w, h) {
    const pts = [];
    for (let i = 0; i <= 200; i++) {
      const x = i / 200; // log-Frequenz 0..1
      let g = 0;
      g += -14 * Math.max(0, 1 - x / 0.08) ** 2; // Low Cut
      g += 2.0 * Math.exp(-(((x - 0.2) / 0.07) ** 2));
      g += -3.5 * Math.exp(-(((x - 0.42) / 0.06) ** 2));
      g += 1.5 / (1 + Math.exp(-(x - 0.78) / 0.03));
      pts.push([x * w, h / 2 - (g / 12) * (h / 2)]);
    }
    return pts.map((p, i) => (i ? "L" : "M") + p[0].toFixed(1) + "," + p[1].toFixed(1)).join("");
  }
  const eqDots = [[0.08, -6], [0.2, 2], [0.42, -3.5], [0.78, 1.5]];

  // Automationskurve (Filter-Cutoff) für Bass
  function autoPath(w, h, seed) {
    const r = rng(seed);
    const pts = [];
    const segs = [[0, 0.3], [0.24, 0.3], [0.49, 0.85], [0.5, 0.45], [0.74, 0.55], [0.75, 0.2], [0.87, 0.2], [0.88, 0.6], [1, 0.75]];
    for (const [x, y] of segs) pts.push([x * w, h - y * h]);
    return { d: pts.map((p, i) => (i ? "L" : "M") + p[0].toFixed(1) + "," + p[1].toFixed(1)).join(""), pts };
  }

  // Rendert Wellenform/Noten in ein Element mit bekannten Maßen
  function regionBody(track, reg, w, h, opt = {}) {
    const beats = (reg.to - reg.from) * 4;
    const seed = (track.id.length * 977 + reg.from * 131) | 0;
    if (track.type === "audio") {
      const kind = reg.fx || track.kind;
      const d = wavePath(kind, beats, w, h, seed, { lp: reg.lp, step: opt.step });
      return `<svg width="${w}" height="${h}" viewBox="0 0 ${w} ${h}" preserveAspectRatio="none"><path d="${d}" fill="${opt.fill}" ${opt.stroke ? `stroke="${opt.stroke}" stroke-width="0.6"` : ""}/></svg>`;
    }
    const ns = notes(track.kind, beats, seed);
    const pad = 3, nh = opt.noteH || Math.max(2, h * 0.07);
    const rects = ns.map(n => {
      const x = (n.s / beats) * w, nw = Math.max(2, (n.l / beats) * w - 1);
      const y = pad + (1 - n.p) * (h - 2 * pad - nh);
      return `<rect x="${x.toFixed(1)}" y="${y.toFixed(1)}" width="${nw.toFixed(1)}" height="${nh}" rx="${opt.noteR ?? 1}" fill="${opt.fill}"/>`;
    }).join("");
    return `<svg width="${w}" height="${h}" viewBox="0 0 ${w} ${h}">${rects}</svg>`;
  }

  function fmtDb(v) { return (v > 0 ? "+" : v === 0 ? "" : "") + v.toFixed(1).replace(".", ","); }
  function fmtPan(p) { if (Math.abs(p) < 0.01) return "C"; return (p < 0 ? "L" : "R") + Math.round(Math.abs(p) * 100); }

  return { rng, BARS, sections, tracks, busses, master, chain, wavePath, notes, knob, arc, polar, eqCurve, eqDots, autoPath, regionBody, fmtDb, fmtPan };
})();

// Ansicht per Hash wählen: #chain zeigt die Geräte-Kette
document.documentElement.classList.toggle("chain", location.hash === "#chain");
