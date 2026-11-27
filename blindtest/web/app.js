"use strict";
// Stretch-Blindtest – Oberfläche. Kein Framework, nur Web Audio.

const $ = (id) => document.getElementById(id);
const LETTERS = "ABCDEFGHIJ";
const TICKS = ["schlecht", "dürftig", "ordentlich", "gut", "exzellent"];
const FADE = 0.008; // Überblendung beim Umschalten (s)

const S = {
  fingerprint: "",
  tasks: [],
  idx: 0,
  ratings: {}, // tid -> {letter: 0..100}
  comments: {},
  general: "",
  active: "R",
  view: "intro",
};

// ------------------------------------------------------------ Speicher (nur Komfort)
const storeKey = () => `stretch-blindtest:${S.fingerprint}`;
function save() {
  try {
    localStorage.setItem(storeKey(), JSON.stringify({ ratings: S.ratings, comments: S.comments, general: S.general, idx: S.idx }));
  } catch (_) { /* privat/gesperrt: egal */ }
}
function restore() {
  try {
    const raw = localStorage.getItem(storeKey());
    if (!raw) return;
    const d = JSON.parse(raw);
    S.ratings = d.ratings || {};
    S.comments = d.comments || {};
    S.general = d.general || "";
    S.idx = Math.min(d.idx || 0, S.tasks.length - 1);
  } catch (_) { /* ignorieren */ }
}
function savedResultName() {
  try { return localStorage.getItem(storeKey() + ":submitted"); } catch (_) { return null; }
}
function setSavedResultName(n) {
  try { n ? localStorage.setItem(storeKey() + ":submitted", n) : localStorage.removeItem(storeKey() + ":submitted"); } catch (_) {}
}

// ------------------------------------------------------------ Audio
let ctx = null, master = null;
const buffers = new Map(); // file -> Promise<AudioBuffer>
let cur = null;            // {src, g, t0, off, dur}
let pausedFrac = 0;

function ensureAudio() {
  if (ctx) return;
  ctx = new (window.AudioContext || window.webkitAudioContext)();
  master = ctx.createGain();
  master.connect(ctx.destination);
  setVolume();
}
function setVolume() {
  if (!master) return;
  const v = $("volume").value / 100;
  master.gain.setTargetAtTime(v * v, ctx.currentTime, 0.02);
}
function load(file) {
  if (!buffers.has(file)) {
    buffers.set(file, fetch(`/audio/${file}`)
      .then((r) => { if (!r.ok) throw new Error(`Audio ${file}: ${r.status}`); return r.arrayBuffer(); })
      .then((b) => ctx.decodeAudioData(b)));
  }
  return buffers.get(file);
}
function fileFor(task, id) {
  if (id === "R") return task.reference;
  return task.candidates.find((c) => c.letter === id).file;
}
function loadTask(task) {
  return Promise.all([task.reference, ...task.candidates.map((c) => c.file)].map(load));
}
function fraction() {
  if (!cur) return pausedFrac;
  const pos = ctx.currentTime - cur.t0 + cur.off;
  return ((pos / cur.dur) % 1 + 1) % 1;
}
async function startAt(id, frac) {
  const task = S.tasks[S.idx];
  const buf = await load(fileFor(task, id));
  const t = ctx.currentTime + 0.005;
  if (cur) stopCur(t);
  const src = ctx.createBufferSource();
  src.buffer = buf;
  src.loop = true;
  const g = ctx.createGain();
  g.gain.setValueAtTime(0, t);
  g.gain.linearRampToValueAtTime(1, t + FADE);
  src.connect(g).connect(master);
  const off = frac * buf.duration;
  src.start(t, off);
  cur = { src, g, t0: t, off, dur: buf.duration };
  updatePlayButton();
}
function stopCur(t) {
  const { src, g } = cur;
  g.gain.cancelScheduledValues(t);
  g.gain.setValueAtTime(1, t);
  g.gain.linearRampToValueAtTime(0, t + FADE);
  src.stop(t + FADE + 0.002);
  cur = null;
}
function pause() {
  if (!cur) return;
  pausedFrac = fraction();
  stopCur(ctx.currentTime + 0.002);
  updatePlayButton();
}
function togglePlay() {
  ensureAudio();
  if (ctx.state === "suspended") ctx.resume();
  if (cur) pause();
  else startAt(S.active, pausedFrac);
}
function select(id) {
  if (S.view !== "task") return;
  const task = S.tasks[S.idx];
  if (id !== "R" && !task.candidates.some((c) => c.letter === id)) return;
  if (id !== "R") S.lastCand = id;
  S.active = id;
  if (cur) startAt(id, fraction());
  renderActive();
}
function seek(frac) {
  pausedFrac = frac;
  if (cur) startAt(S.active, frac);
  drawPlayhead();
}
function stopAll() {
  if (cur) pause();
  pausedFrac = 0;
  drawPlayhead();
}
function updatePlayButton() {
  $("play").textContent = cur ? "❚❚ Pause" : "▶ Abspielen";
  $("mPlay").textContent = cur ? "❚❚" : "▶";
}
function drawPlayhead() {
  $("playhead").style.left = `calc(${(fraction() * 100).toFixed(3)}% - 1px)`;
}
(function loop() { if (S.view === "task") drawPlayhead(); requestAnimationFrame(loop); })();

// ------------------------------------------------------------ Darstellung
function taskDone(t) {
  const r = S.ratings[t.id] || {};
  return t.candidates.every((c) => typeof r[c.letter] === "number");
}
function show(view) {
  S.view = view;
  for (const v of ["intro", "task", "finish", "result"]) $(v).hidden = v !== view;
  $("keys").hidden = view !== "task";
  document.body.dataset.view = view;
  renderProgress();
}
function renderProgress() {
  const p = $("progress");
  p.innerHTML = "";
  if (S.view === "intro" || S.view === "result") return;
  S.tasks.forEach((t, i) => {
    const b = document.createElement("button");
    b.textContent = i + 1;
    b.title = `Aufgabe ${i + 1}: ${t.loop_label} · ${t.variant_label}`;
    if (taskDone(t)) b.classList.add("done");
    if (S.view === "task" && i === S.idx) b.classList.add("current");
    b.onclick = () => gotoTask(i);
    p.appendChild(b);
  });
  const f = document.createElement("button");
  f.textContent = "✓";
  f.title = "Abschicken";
  if (S.view === "finish") f.classList.add("current");
  f.onclick = gotoFinish;
  p.appendChild(f);
}
function renderTask() {
  const t = S.tasks[S.idx];
  $("taskno").textContent = `Aufgabe ${S.idx + 1} von ${S.tasks.length}`;
  $("tasktitle").textContent = `${t.loop_label} · ${t.variant_label}`;
  $("beats").innerHTML = "<div></div>".repeat(8);
  const rows = $("rows");
  rows.innerHTML = "";
  // Referenz
  const ref = document.createElement("div");
  ref.className = "row ref";
  ref.dataset.id = "R";
  ref.innerHTML = `<button class="sel" title="Original (R)">R</button>
    <div class="reflabel">Original · Referenz (120 BPM, Originaltonhöhe)</div><div></div>`;
  ref.querySelector(".sel").onclick = () => select("R");
  rows.appendChild(ref);
  const r = (S.ratings[t.id] ||= {});
  t.candidates.forEach((c, i) => {
    const row = document.createElement("div");
    row.className = "row";
    row.dataset.id = c.letter;
    const has = typeof r[c.letter] === "number";
    row.innerHTML = `<button class="sel" title="Kandidat ${c.letter} (${c.letter} oder ${i + 1})">${c.letter}</button>
      <div class="scale ${has ? "" : "unset"}">
        <input type="range" min="0" max="100" step="1" value="${has ? r[c.letter] : 50}" aria-label="Bewertung ${c.letter}">
        <div class="ticks">${TICKS.map((x) => `<span>${x}</span>`).join("")}</div>
      </div>
      <div class="val ${has ? "" : "unset"}">${has ? r[c.letter] : "–"}</div>`;
    row.querySelector(".sel").onclick = () => select(c.letter);
    const inp = row.querySelector("input");
    inp.addEventListener("input", () => setRating(c.letter, +inp.value));
    inp.addEventListener("pointerdown", () => { if (S.active !== c.letter) select(c.letter); });
    rows.appendChild(row);
  });
  $("comment").value = S.comments[t.id] || "";
  $("prev").disabled = S.idx === 0;
  $("mPrev").disabled = S.idx === 0;
  // ganze Zeile antippen = Kandidat wählen (Handy)
  for (const row of rows.children) {
    row.addEventListener("click", (e) => { if (e.target.tagName !== "INPUT" && e.target.tagName !== "BUTTON") select(row.dataset.id); });
  }
  $("next").textContent = S.idx === S.tasks.length - 1 ? "Zum Abschicken →" : "Weiter →";
  renderNavInfo();
  renderActive();
}
function renderNavInfo() {
  const t = S.tasks[S.idx];
  const r = S.ratings[t.id] || {};
  const open = t.candidates.filter((c) => typeof r[c.letter] !== "number").length;
  $("navinfo").textContent = open ? `${open} Kandidat${open > 1 ? "en" : ""} noch unbewertet` : "alle bewertet";
}
function renderActive() {
  for (const row of $("rows").children) row.classList.toggle("active", row.dataset.id === S.active);
  $("mRef").classList.toggle("on", S.active === "R");
}
function setRating(letter, v) {
  const t = S.tasks[S.idx];
  v = Math.max(0, Math.min(100, Math.round(v)));
  (S.ratings[t.id] ||= {})[letter] = v;
  const row = [...$("rows").children].find((x) => x.dataset.id === letter);
  row.querySelector("input").value = v;
  row.querySelector(".scale").classList.remove("unset");
  const val = row.querySelector(".val");
  val.textContent = v;
  val.classList.remove("unset");
  renderNavInfo();
  renderProgress();
  save();
}

// ------------------------------------------------------------ Navigation
async function gotoTask(i) {
  stopAll();
  S.idx = Math.max(0, Math.min(S.tasks.length - 1, i));
  S.active = "R";
  save();
  show("task");
  renderTask();
  ensureAudio();
  try {
    await loadTask(S.tasks[S.idx]);
    if (S.idx + 1 < S.tasks.length) loadTask(S.tasks[S.idx + 1]); // vorladen
  } catch (e) {
    $("navinfo").textContent = `Audio konnte nicht geladen werden: ${e.message}`;
  }
}
function gotoFinish() {
  stopAll();
  const open = S.tasks.filter((t) => !taskDone(t)).length;
  $("finishinfo").textContent = open
    ? `${open} von ${S.tasks.length} Aufgaben sind noch nicht vollständig bewertet. Du kannst trotzdem abschicken; unbewertete Kandidaten zählen dann nicht.`
    : `Alle ${S.tasks.length} Aufgaben sind bewertet. Nach dem Abschicken wird die Bewertung gespeichert und die Auflösung angezeigt.`;
  $("general").value = S.general;
  show("finish");
}
async function submit() {
  const btn = $("submit");
  btn.disabled = true;
  $("submiterr").hidden = true;
  try {
    const res = await fetch("/api/submit", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ fingerprint: S.fingerprint, ratings: S.ratings, comments: S.comments, general_comment: S.general }),
    });
    const data = await res.json();
    if (!res.ok) throw new Error(data.error || res.status);
    setSavedResultName(data.saved);
    renderResult(data);
  } catch (e) {
    $("submiterr").textContent = `Speichern fehlgeschlagen: ${e.message}`;
    $("submiterr").hidden = false;
  } finally {
    btn.disabled = false;
  }
}

// ------------------------------------------------------------ Auflösung
function esc(s) {
  return String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));
}
function fmt(v) { return v === null || v === undefined ? "–" : Number(v).toFixed(1).replace(".", ","); }
function barClass(e) { return e === "ideal" ? "bar ideal" : e === "soundtouch" ? "bar anchor" : "bar"; }
function renderResult(data) {
  const r = data.resolution;
  $("savedinfo").textContent = `Gespeichert als blindtest/private/${data.saved}`;
  const loops = r.loops;
  let h = `<table><thead><tr><th>Verfahren</th><th class="num">Ø gesamt</th>${loops
    .map((l) => `<th class="num">${esc(l.label.split(" (")[0])}</th>`).join("")}${r.variants
    .map((v) => `<th class="num">${esc(v.label)}</th>`).join("")}<th style="width:22%"></th></tr></thead><tbody>`;
  for (const s of r.summary) {
    h += `<tr><td>${esc(s.engine_label)}</td><td class="num"><strong>${fmt(s.mean)}</strong></td>${loops
      .map((l) => `<td class="num">${fmt(s.by_loop[l.id])}</td>`).join("")}${r.variants
      .map((v) => `<td class="num">${fmt(s.by_variant[v.id])}</td>`).join("")}<td><div class="${barClass(s.engine)}" style="width:${s.mean || 0}%"></div></td></tr>`;
  }
  h += "</tbody></table>";
  $("summary").innerHTML = h;
  let p = "";
  for (const t of r.per_task) {
    p += `<div class="taskres"><h3>${esc(t.loop_label)} · ${esc(t.variant_label)}</h3><table><tbody>`;
    for (const c of t.candidates) {
      p += `<tr><td style="width:3rem"><strong>${c.letter}</strong></td><td>${esc(c.engine_label)}</td><td class="num">${fmt(c.score)}</td><td style="width:30%"><div class="${barClass(c.engine)}" style="width:${c.score || 0}%"></div></td></tr>`;
    }
    p += "</tbody></table></div>";
  }
  p += `<p><button id="again">Neuen Durchgang starten (Bewertungen im Browser zurücksetzen)</button></p>`;
  $("pertask").innerHTML = p;
  $("again").onclick = () => {
    setSavedResultName(null);
    S.ratings = {}; S.comments = {}; S.general = ""; S.idx = 0;
    save();
    show("intro");
  };
  show("result");
}

// ------------------------------------------------------------ Tastatur
document.addEventListener("keydown", (e) => {
  if (S.view !== "task") return;
  if (e.target.tagName === "TEXTAREA") return;
  if (e.ctrlKey || e.metaKey || e.altKey) return;
  const k = e.key;
  const task = S.tasks[S.idx];
  let handled = true;
  if (k === " ") togglePlay();
  else if (k === "r" || k === "R" || k === "0") select("R");
  else if (/^[a-jA-J]$/.test(k)) select(k.toUpperCase());
  else if (/^[1-9]$/.test(k)) select(LETTERS[+k - 1]);
  else if (k === "ArrowUp" || k === "ArrowDown") {
    if (S.active === "R") return;
    const step = (e.shiftKey ? 1 : 5) * (k === "ArrowUp" ? 1 : -1);
    const r = S.ratings[task.id] || {};
    const base = typeof r[S.active] === "number" ? r[S.active] : 50;
    setRating(S.active, base + (typeof r[S.active] === "number" ? step : 0));
  } else if (k === "ArrowLeft") { if (S.idx > 0) gotoTask(S.idx - 1); }
  else if (k === "ArrowRight") { S.idx < S.tasks.length - 1 ? gotoTask(S.idx + 1) : gotoFinish(); }
  else if (k === "Home") seek(0);
  else handled = false;
  if (handled) { e.preventDefault(); e.stopPropagation(); }
}, true);
// Leertaste soll keinen gerade fokussierten Knopf zusätzlich auslösen
document.addEventListener("keyup", (e) => {
  if (S.view === "task" && e.key === " " && e.target.tagName !== "TEXTAREA") e.preventDefault();
}, true);

// ------------------------------------------------------------ Start
$("volume").addEventListener("input", setVolume);
$("play").onclick = togglePlay;
// Daumenleiste für Handys
$("mPlay").onclick = togglePlay;
$("mPrev").onclick = () => { if (S.idx > 0) gotoTask(S.idx - 1); };
$("mNext").onclick = () => $("next").click();
$("mRef").onclick = () => select(S.active === "R" && S.lastCand ? S.lastCand : "R");
$("timeline").onclick = (e) => {
  const b = e.currentTarget.getBoundingClientRect();
  seek(Math.max(0, Math.min(0.9999, (e.clientX - b.left) / b.width)));
};
$("prev").onclick = () => gotoTask(S.idx - 1);
$("next").onclick = () => (S.idx < S.tasks.length - 1 ? gotoTask(S.idx + 1) : gotoFinish());
$("comment").addEventListener("input", (e) => { S.comments[S.tasks[S.idx].id] = e.target.value; save(); });
$("general").addEventListener("input", (e) => { S.general = e.target.value; save(); });
$("back").onclick = () => gotoTask(S.tasks.length - 1);
$("submit").onclick = submit;
$("start").onclick = () => { ensureAudio(); ctx.resume(); gotoTask(S.idx); };

(async function init() {
  show("intro");
  try {
    const res = await fetch("/api/tasks");
    const data = await res.json();
    if (!res.ok) throw new Error(data.error || res.status);
    S.fingerprint = data.fingerprint;
    S.tasks = data.tasks;
    restore();
    const done = savedResultName();
    if (done) {
      const r = await fetch(`/api/result?file=${encodeURIComponent(done)}`);
      if (r.ok) return renderResult(await r.json());
      setSavedResultName(null);
    }
    if (Object.keys(S.ratings).length) $("start").textContent = "Weitermachen";
    // Direktsprung, z. B. http://127.0.0.1:8777/#aufgabe=3
    const m = location.hash.match(/aufgabe=(\d+)/);
    if (m) gotoTask(+m[1] - 1);
  } catch (e) {
    $("loaderr").textContent = `Aufgaben konnten nicht geladen werden: ${e.message}`;
    $("loaderr").hidden = false;
    $("start").disabled = true;
  }
})();
