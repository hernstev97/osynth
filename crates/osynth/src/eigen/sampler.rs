//! Oberfläche des OSYNTH Samplers (OSY-99) nach dem Aufbau von Logic Pro Quick Sampler,
//! vollständig gezeichnet im OSYNTH-Designsystem (`theme.rs`).
//!
//! Aufbau (wie Recherche `docs/sampler-recherche.md`):
//! * Kopfzeile: Modi (`Classic | One Shot | Slice`, `Recorder`), Sample-Auswahl, `Snap`, Zoom,
//!   Zahnrad-Menü (Optimieren, Stille kürzen, Lautstärke optimieren, Tonhöhe erkennen, Loop
//!   suchen, Zuschneiden, Tempo ableiten, MIDI-Muster).
//! * Hauptfläche: leere Ablagezonen (`Original` | `Optimiert`), Stereo-Wellenform mit ziehbaren
//!   Start/Ende-, Fade-, Loop- und Slice-Markern sowie Live-Abspielköpfen, oder Recorder-Ansicht
//!   mit Eingangspegel, Schwellwert-Linie und OSY-74-Hinweis.
//! * Modus-Leiste: Grundton + Fein, Richtung, Loop + Crossfade, Flex / Tempo folgen / Speed,
//!   bzw. Slice-Art, Empfindlichkeit / Raster / Teile, Gate, Bis Ende, Starttaste, MIDI-Muster.
//! * Vier Spalten unten: `LFO 1 / LFO 2 / Mod-Matrix`, `Pitch`, `Filter` (12 Modelle), `Amp`
//!   (Pan, Polyphonie, Pegel) mit interaktiven Hüllkurven-Graphen (AD/AR/AHD/ADSR/AHDSR).
//!
//! Alle automatisierbaren Regler gehen durch [`super::zeigen`] und [`super::bedient`].
use super::bedien::{self, FELD_H, Zeichen};
use super::{Umfeld, bedient, zeigen};
use crate::aktion::Ziehgut;
use crate::malen;
use crate::theme;
use crate::widgets::{self, ReglerStil};
use eframe::egui::{self, Align2, Color32, CursorIcon, Id, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use osynth_modell::sampler::{
    AufnahmeStart, FlexSpeed, HuellkurvenModus, ImportArt, LfoModus, LfoSyncRate, LfoWelle, LoopModus, ModQuelle, ModZiel, PolyphonieWahl,
    SAMPLER_MOD_SLOTS, SamplerEinstellung, SamplerFilterTyp, SamplerHuellkurve, SamplerLfo, SamplerModus, SliceArt, SliceRaster, SnapModus,
    WiedergabeRichtung, notenname, sampler_param,
};
use osynth_modell::{Inhalt, SampleVerweis};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

/// Grundgröße des Fensters (ohne Fensterkopf)
pub const GRUNDGROESSE: egui::Vec2 = vec2(960.0, 628.0);
/// Mindestgröße (ohne Fensterkopf)
pub const MINDESTGROESSE: egui::Vec2 = vec2(780.0, 520.0);
/// Breite der Kurzfassung in der Geräte-Kette (OSY-118: Modus, Wellenform + Marker, Tonhöhe/Filter/ADSR)
pub const KURZ_BREITE: f32 = 468.0;

/// Konfigurierbare Zusatztaste beim Ziehen eines Samples unter die letzte Spur im Arrangement:
/// Ist Alt gedrückt, entsteht eine MIDI-Spur mit OSYNTH Sampler statt einer Audiospur.
/// Leicht änderbare Stelle (Bedienentscheidung für Steven im Bericht).
pub const SAMPLER_ABLAGE_TASTE_ALT: bool = true;

const KOPF_LEISTE_H: f32 = 34.0;
const MODUS_LEISTE_H: f32 = 34.0;
const LINEAL_H: f32 = 18.0;
const DECK_MIN_H: f32 = 236.0;
const SPALTEN_KOPF_H: f32 = 24.0;

// ---------------------------------------------------------------------------
// Aktionen an die App (`app/sampler_app.rs`)
// ---------------------------------------------------------------------------

/// Analyse- oder Bearbeitungsbefehl aus dem Zahnrad-Menü oder der Modus-Leiste.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SamplerAnalyse {
    Optimieren,
    StilleAbschneiden,
    PegelOptimieren,
    TonhoeheErkennen,
    LoopSuchen,
    Zuschneiden,
    TempoAbleiten,
    SlicesNeuBerechnen,
    StartEndeZuruecksetzen,
    Standardwerte,
}

/// Aktionen, die das Sampler-Fenster (oder Arrangement-Ablagen) an die App melden.
#[derive(Clone, Debug)]
pub enum SamplerAktion {
    DateiLaden { plugin_id: String, pfad: PathBuf, art: ImportArt },
    SampleLaden { plugin_id: String, sample: SampleVerweis, art: ImportArt },
    Dateidialog { plugin_id: String, art: ImportArt },
    SampleEntfernen { plugin_id: String },
    Analyse { plugin_id: String, art: SamplerAnalyse },
    MidiMusterErzeugen { plugin_id: String },
    AufnahmeStart { plugin_id: String },
    AufnahmeStop { plugin_id: String },
    Mithoeren { plugin_id: String, an: bool },
    Vorhoeren { plugin_id: String, note: u8 },
    NeueSpurMitSample { sample: SampleVerweis, art: ImportArt },
    NeueSpurMitDatei { pfad: PathBuf, art: ImportArt },
    NeueSpurLeer,
}

// ---------------------------------------------------------------------------
// Kontext, Aktions-Warteschlange & Ablageziele im egui-Speicher
// ---------------------------------------------------------------------------

/// Audio-Eingangs-Option für den Recorder (aus `eingangswahl::geraete`).
#[derive(Clone, Debug)]
pub struct EingangsWahl {
    pub erster: u16,
    pub stereo: bool,
    pub name: String,
}

/// Daten aus der App für dieses Bild (Dateipfade, Wayland-DnD, Projekt-Samples, Eingänge).
#[derive(Clone)]
pub struct SamplerKontext {
    pub sample_pfad: Arc<dyn Fn(&SampleVerweis) -> PathBuf + Send + Sync>,
    pub dnd_pos: Option<Pos2>,
    pub projekt_samples: Vec<SampleVerweis>,
    pub tempo_bpm: f64,
    pub eingaenge: Vec<EingangsWahl>,
}

impl Default for SamplerKontext {
    fn default() -> Self {
        SamplerKontext {
            sample_pfad: Arc::new(|_| PathBuf::new()),
            dnd_pos: None,
            projekt_samples: Vec::new(),
            tempo_bpm: 120.0,
            eingaenge: vec![
                EingangsWahl { erster: 0, stereo: true, name: "Eingang 1–2".into() },
                EingangsWahl { erster: 0, stereo: false, name: "Eingang 1 (Mono)".into() },
                EingangsWahl { erster: 1, stereo: false, name: "Eingang 2 (Mono)".into() },
            ],
        }
    }
}

#[derive(Clone, Default)]
struct SamplerAblagen {
    /// Aktuelles Bild: `(plugin_id, original_rect, optimiert_rect, gesamt_rect)`
    zonen: Vec<(String, Rect, Rect, Rect)>,
    /// Vorheriges Bild: stellt sicher, dass `ablage_bei` auch vor `geraete.rs` greift
    vorige_zonen: Vec<(String, Rect, Rect, Rect)>,
    clip_sample: Option<SampleVerweis>,
    mithoeren: HashMap<String, bool>,
}

fn kontext_id() -> Id {
    Id::unique("osynth-sampler-kontext")
}

fn aktionen_id() -> Id {
    Id::unique("osynth-sampler-aktionen")
}

fn ablagen_id() -> Id {
    Id::unique("osynth-sampler-ablagen")
}

/// Von `app.rs` zu Beginn jedes Bildes gesetzt, bevor `eigen::fenster_zeigen` läuft.
pub fn kontext_setzen(ctx: &egui::Context, k: SamplerKontext) {
    ctx.data_mut(|d| {
        d.insert_temp(kontext_id(), k);
        let a = d.get_temp_mut_or_default::<SamplerAblagen>(ablagen_id());
        a.vorige_zonen = std::mem::take(&mut a.zonen);
    });
}

fn kontext_lesen(ctx: &egui::Context) -> SamplerKontext {
    ctx.data(|d| d.get_temp::<SamplerKontext>(kontext_id())).unwrap_or_default()
}

pub fn aktion_melden(ctx: &egui::Context, a: SamplerAktion) {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Vec<SamplerAktion>>(aktionen_id()).push(a);
    });
}

pub fn aktionen_abholen(ctx: &egui::Context) -> Vec<SamplerAktion> {
    ctx.data_mut(|d| std::mem::take(d.get_temp_mut_or_default::<Vec<SamplerAktion>>(aktionen_id())))
}

/// Von `arrangement.rs` gesetzt, solange ein einzelner Audioclip gezogen wird.
pub fn clip_ziehen_setzen(ctx: &egui::Context, sample: Option<SampleVerweis>) {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<SamplerAblagen>(ablagen_id()).clip_sample = sample;
    });
}

fn clip_ziehen_lesen(ctx: &egui::Context) -> Option<SampleVerweis> {
    ctx.data(|d| d.get_temp::<SamplerAblagen>(ablagen_id())).and_then(|a| a.clip_sample)
}

fn ablage_eintragen(ctx: &egui::Context, plugin_id: &str, original: Rect, optimiert: Rect, gesamt: Rect) {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<SamplerAblagen>(ablagen_id())
            .zonen
            .push((plugin_id.to_string(), original, optimiert, gesamt));
    });
}

fn zone_suchen(zonen: &[(String, Rect, Rect, Rect)], pos: Pos2) -> Option<(String, ImportArt)> {
    for (pid, orig, opt, gesamt) in zonen.iter().rev() {
        if opt.is_positive() && opt.contains(pos) {
            return Some((pid.clone(), ImportArt::Optimiert));
        }
        if orig.is_positive() && orig.contains(pos) {
            return Some((pid.clone(), ImportArt::Original));
        }
        if gesamt.is_positive() && gesamt.contains(pos) {
            return Some((pid.clone(), ImportArt::Original));
        }
    }
    None
}

/// Liegt `pos` (Hauptfenster-Koordinaten) über einer offenen Sampler-Ablagezone
/// (Popout-Fenster oder Inline-Karte im Geräte-Bereich)?
pub fn ablage_bei(ctx: &egui::Context, pos: Pos2) -> Option<(String, ImportArt)> {
    let a = ctx.data(|d| d.get_temp::<SamplerAblagen>(ablagen_id()))?;
    zone_suchen(&a.zonen, pos).or_else(|| zone_suchen(&a.vorige_zonen, pos))
}

pub fn mithoeren_aktiv(ctx: &egui::Context, plugin_id: &str) -> bool {
    ctx.data(|d| d.get_temp::<SamplerAblagen>(ablagen_id()))
        .and_then(|a| a.mithoeren.get(plugin_id).copied())
        .unwrap_or(false)
}

pub fn mithoeren_setzen(ctx: &egui::Context, plugin_id: &str, an: bool) {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<SamplerAblagen>(ablagen_id())
            .mithoeren
            .insert(plugin_id.to_string(), an);
    });
}

/// Projektwechsel: alle flüchtigen UI-Zustände (Mithören, Ablagezonen, WellenCache) zurücksetzen.
pub fn zuruecksetzen(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        d.remove_temp::<SamplerAblagen>(ablagen_id());
        d.remove_temp::<Vec<SamplerAktion>>(aktionen_id());
        d.remove_temp::<Arc<Mutex<WellenCache>>>(cache_id());
    });
}

// ---------------------------------------------------------------------------
// Asynchroner Stereo-Wellenform-Cache (feine Stufen für Zoom bis Einzel-Frame)
// ---------------------------------------------------------------------------

const WELLEN_BINS: usize = 2048;

#[derive(Clone, Debug)]
pub struct StereoUebersicht {
    pub abtastrate: u32,
    pub frames: u64,
    pub stereo: bool,
    pub min_l: Vec<f32>,
    pub max_l: Vec<f32>,
    pub min_r: Vec<f32>,
    pub max_r: Vec<f32>,
}

impl StereoUebersicht {
    pub fn aus_pcm(abtastrate: u32, links: &[f32], rechts: &[f32]) -> Self {
        let frames = links.len().max(rechts.len());
        if frames == 0 {
            return StereoUebersicht {
                abtastrate: abtastrate.max(1),
                frames: 0,
                stereo: false,
                min_l: Vec::new(),
                max_l: Vec::new(),
                min_r: Vec::new(),
                max_r: Vec::new(),
            };
        }
        let stereo = rechts.len() == links.len() && links.iter().zip(rechts.iter()).any(|(a, b)| (a - b).abs() > 1e-5);
        let bins = WELLEN_BINS.min(frames).max(1);
        let mut min_l = vec![0.0f32; bins];
        let mut max_l = vec![0.0f32; bins];
        let mut min_r = vec![0.0f32; bins];
        let mut max_r = vec![0.0f32; bins];
        for b in 0..bins {
            let a = (b * frames) / bins;
            let e = (((b + 1) * frames) / bins).max(a + 1).min(frames);
            let (mut lo_l, mut hi_l) = (1.0f32, -1.0f32);
            let (mut lo_r, mut hi_r) = (1.0f32, -1.0f32);
            for i in a..e {
                let vl = links.get(i).copied().unwrap_or(0.0);
                let vr = rechts.get(i).copied().unwrap_or(vl);
                lo_l = lo_l.min(vl);
                hi_l = hi_l.max(vl);
                lo_r = lo_r.min(vr);
                hi_r = hi_r.max(vr);
            }
            min_l[b] = lo_l.min(0.0);
            max_l[b] = hi_l.max(0.0);
            min_r[b] = lo_r.min(0.0);
            max_r[b] = hi_r.max(0.0);
        }
        StereoUebersicht { abtastrate: abtastrate.max(1), frames: frames as u64, stereo, min_l, max_l, min_r, max_r }
    }

    pub fn dauer_s(&self) -> f64 {
        self.frames as f64 / self.abtastrate.max(1) as f64
    }

    fn min_max_bereich(&self, kanal: usize, t0: f64, t1: f64) -> (f32, f32) {
        let (mins, maxs) = if kanal == 1 && self.stereo { (&self.min_r, &self.max_r) } else { (&self.min_l, &self.max_l) };
        let n = mins.len();
        if n == 0 || t1 <= t0 {
            return (0.0, 0.0);
        }
        let i0 = ((t0.clamp(0.0, 1.0) * n as f64).floor() as usize).min(n - 1);
        let i1 = ((t1.clamp(0.0, 1.0) * n as f64).ceil() as usize).max(i0 + 1).min(n);
        let mut lo = 0.0f32;
        let mut hi = 0.0f32;
        for i in i0..i1 {
            lo = lo.min(mins[i]);
            hi = hi.max(maxs[i]);
        }
        (lo, hi)
    }
}

enum CacheEintrag {
    Laedt,
    Fertig(Arc<StereoUebersicht>),
    Fehler,
}

struct WellenCache {
    eintraege: HashMap<Inhalt, CacheEintrag>,
    tx: Sender<(Inhalt, Result<StereoUebersicht, String>)>,
    rx: Receiver<(Inhalt, Result<StereoUebersicht, String>)>,
}

impl Default for WellenCache {
    fn default() -> Self {
        let (tx, rx) = channel();
        WellenCache { eintraege: HashMap::new(), tx, rx }
    }
}

fn cache_id() -> Id {
    Id::unique("osynth-sampler-wellencache")
}

fn cache_holen(ctx: &egui::Context) -> Arc<Mutex<WellenCache>> {
    ctx.data_mut(|d| d.get_temp_mut_or_insert_with(cache_id(), || Arc::new(Mutex::new(WellenCache::default()))).clone())
}

/// Übersicht direkt eintragen (für Tests und kopflose Vorschau-Bilder ohne Datei-I/O).
pub fn uebersicht_eintragen(ctx: &egui::Context, inhalt: Inhalt, links: &[f32], rechts: &[f32], rate: u32) {
    let u = Arc::new(StereoUebersicht::aus_pcm(rate, links, rechts));
    let cache = cache_holen(ctx);
    if let Ok(mut c) = cache.lock() {
        c.eintraege.insert(inhalt, CacheEintrag::Fertig(u));
    }
}

fn wellenform_laden(ctx: &egui::Context, inhalt: &Inhalt, pfad: impl FnOnce() -> PathBuf) -> Option<Arc<StereoUebersicht>> {
    let cache = cache_holen(ctx);
    let mut c = cache.lock().ok()?;
    let mut neu = false;
    while let Ok((key, res)) = c.rx.try_recv() {
        neu = true;
        c.eintraege.insert(key, match res { Ok(u) => CacheEintrag::Fertig(Arc::new(u)), Err(_) => CacheEintrag::Fehler });
    }
    if neu {
        ctx.request_repaint();
    }
    match c.eintraege.get(inhalt) {
        Some(CacheEintrag::Fertig(u)) => Some(u.clone()),
        Some(CacheEintrag::Laedt) | Some(CacheEintrag::Fehler) => None,
        None => {
            let p = pfad();
            if p.as_os_str().is_empty() || !p.exists() {
                return None;
            }
            c.eintraege.insert(inhalt.clone(), CacheEintrag::Laedt);
            let tx = c.tx.clone();
            let key = inhalt.clone();
            let ctx2 = ctx.clone();
            crate::wellenform::im_hintergrund_rechnen(move || {
                let erg = datei_zu_stereo(&p);
                let _ = tx.send((key, erg));
                ctx2.request_repaint();
            });
            None
        }
    }
}

/// Stereo-PCM aus beliebiger Audio-Datei lesen (WAV über hound, Rest über symphonia).
pub fn datei_zu_pcm(pfad: &Path) -> Result<(u32, Vec<f32>, Vec<f32>), String> {
    let ist_wav = pfad
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("wav") || e.eq_ignore_ascii_case("wave"));
    if ist_wav && let Ok(v) = wav_zu_pcm(pfad) {
        return Ok(v);
    }
    symphonia_zu_pcm(pfad)
}

/// Stereo-Wellenform-Übersicht gestreamt in O(1) Speicher (max. ~64 KB statt vollem PCM) berechnen.
pub fn datei_zu_stereo(pfad: &Path) -> Result<StereoUebersicht, String> {
    let ist_wav = pfad
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("wav") || e.eq_ignore_ascii_case("wave"));
    if ist_wav && let Ok(u) = wav_zu_stereo_stream(pfad) {
        return Ok(u);
    }
    symphonia_zu_stereo_stream(pfad)
}

/// Gestreamter Min/Max-Sammler für beliebige Dateilängen (konstanter Speicherbedarf ~64 KB).
struct StereoSammler {
    min_l: Vec<f32>,
    max_l: Vec<f32>,
    min_r: Vec<f32>,
    max_r: Vec<f32>,
    cur_min_l: f32,
    cur_max_l: f32,
    cur_min_r: f32,
    cur_max_r: f32,
    im_bin: u64,
    frames_je_bin: u64,
    frames: u64,
    stereo: bool,
}

impl StereoSammler {
    fn neu() -> Self {
        let cap = WELLEN_BINS * 2;
        StereoSammler {
            min_l: Vec::with_capacity(cap),
            max_l: Vec::with_capacity(cap),
            min_r: Vec::with_capacity(cap),
            max_r: Vec::with_capacity(cap),
            cur_min_l: 0.0,
            cur_max_l: 0.0,
            cur_min_r: 0.0,
            cur_max_r: 0.0,
            im_bin: 0,
            frames_je_bin: 1,
            frames: 0,
            stereo: false,
        }
    }

    #[inline]
    fn frame(&mut self, l: f32, r: f32) {
        if !self.stereo && (l - r).abs() > 1e-5 {
            self.stereo = true;
        }
        self.cur_min_l = self.cur_min_l.min(l);
        self.cur_max_l = self.cur_max_l.max(l);
        self.cur_min_r = self.cur_min_r.min(r);
        self.cur_max_r = self.cur_max_r.max(r);
        self.im_bin += 1;
        self.frames += 1;
        if self.im_bin == self.frames_je_bin {
            self.abschliessen();
        }
    }

    fn abschliessen(&mut self) {
        if self.im_bin == 0 {
            return;
        }
        self.min_l.push(self.cur_min_l.min(0.0));
        self.max_l.push(self.cur_max_l.max(0.0));
        self.min_r.push(self.cur_min_r.min(0.0));
        self.max_r.push(self.cur_max_r.max(0.0));
        self.cur_min_l = 0.0;
        self.cur_max_l = 0.0;
        self.cur_min_r = 0.0;
        self.cur_max_r = 0.0;
        self.im_bin = 0;
        if self.min_l.len() >= WELLEN_BINS * 2 {
            let neu = self.min_l.len() / 2;
            for i in 0..neu {
                let a = i * 2;
                let b = a + 1;
                self.min_l[i] = self.min_l[a].min(self.min_l[b]);
                self.max_l[i] = self.max_l[a].max(self.max_l[b]);
                self.min_r[i] = self.min_r[a].min(self.min_r[b]);
                self.max_r[i] = self.max_r[a].max(self.max_r[b]);
            }
            self.min_l.truncate(neu);
            self.max_l.truncate(neu);
            self.min_r.truncate(neu);
            self.max_r.truncate(neu);
            self.frames_je_bin *= 2;
        }
    }

    fn fertig(mut self, abtastrate: u32) -> StereoUebersicht {
        self.abschliessen();
        let n = self.min_l.len();
        if self.frames == 0 || n == 0 {
            return StereoUebersicht {
                abtastrate: abtastrate.max(1),
                frames: 0,
                stereo: false,
                min_l: Vec::new(),
                max_l: Vec::new(),
                min_r: Vec::new(),
                max_r: Vec::new(),
            };
        }
        let bins = WELLEN_BINS.min(self.frames as usize).min(n).max(1);
        if bins == n {
            return StereoUebersicht {
                abtastrate: abtastrate.max(1),
                frames: self.frames,
                stereo: self.stereo,
                min_l: self.min_l,
                max_l: self.max_l,
                min_r: self.min_r,
                max_r: self.max_r,
            };
        }
        let mut min_l = vec![0.0f32; bins];
        let mut max_l = vec![0.0f32; bins];
        let mut min_r = vec![0.0f32; bins];
        let mut max_r = vec![0.0f32; bins];
        for b in 0..bins {
            let a = (b * n) / bins;
            let e = (((b + 1) * n) / bins).max(a + 1).min(n);
            let (mut lo_l, mut hi_l) = (0.0f32, 0.0f32);
            let (mut lo_r, mut hi_r) = (0.0f32, 0.0f32);
            for i in a..e {
                lo_l = lo_l.min(self.min_l[i]);
                hi_l = hi_l.max(self.max_l[i]);
                lo_r = lo_r.min(self.min_r[i]);
                hi_r = hi_r.max(self.max_r[i]);
            }
            min_l[b] = lo_l;
            max_l[b] = hi_l;
            min_r[b] = lo_r;
            max_r[b] = hi_r;
        }
        StereoUebersicht { abtastrate: abtastrate.max(1), frames: self.frames, stereo: self.stereo, min_l, max_l, min_r, max_r }
    }
}

fn wav_zu_stereo_stream(pfad: &Path) -> Result<StereoUebersicht, String> {
    use std::io::Read;
    let datei = std::fs::File::open(pfad).map_err(|e| format!("{}: {e}", pfad.display()))?;
    let buf = std::io::BufReader::with_capacity(64 * 1024, datei);
    let mut r = hound::WavReader::new(buf).map_err(|e| format!("{}: {e}", pfad.display()))?;
    let spec = r.spec();
    if spec.sample_rate == 0 || spec.sample_rate > MAX_AUDIO_SAMPLE_RATE {
        return Err(format!("{}: Abtastrate {} Hz außerhalb des gültigen Bereichs", pfad.display(), spec.sample_rate));
    }
    let k = spec.channels as usize;
    if k == 0 || k > MAX_AUDIO_CHANNELS {
        return Err(format!("{}: Kanalanzahl {k} außerhalb des gültigen Bereichs", pfad.display()));
    }
    let erwartet = (r.len() as usize) / k;
    if erwartet == 0 {
        return Err(format!("{}: keine Samples", pfad.display()));
    }
    if erwartet > MAX_AUDIO_FRAMES {
        return Err(format!("{}: Sample überschreitet das Limit von {MAX_AUDIO_FRAMES} Frames", pfad.display()));
    }
    let bins = WELLEN_BINS.min(erwartet).max(1);
    let mut min_l = vec![0.0f32; bins];
    let mut max_l = vec![0.0f32; bins];
    let mut min_r = vec![0.0f32; bins];
    let mut max_r = vec![0.0f32; bins];
    let mut stereo = false;
    let mut frames_gelesen = 0usize;

    match (spec.sample_format, spec.bits_per_sample) {
        (hound::SampleFormat::Int, 16) => {
            // Direktes Block-Lesen ab Beginn der `data`-Payload (hound positioniert genau dort):
            // 64-KB-Blöcke statt 11M Einzel-`read_exact`-Aufrufen, ~20x schneller und ~64 KB RAM.
            let mut inner = r.into_inner();
            let bpf = 2 * k;
            let buf_len = (64 * 1024 / bpf).max(1) * bpf;
            let mut roh = vec![0u8; buf_len];
            let mut carry = 0usize;
            let mut b = 0usize;
            let mut bin_ende = ((b + 1) * erwartet) / bins;
            let (mut lo_l, mut hi_l, mut lo_r, mut hi_r) = (0i16, 0i16, 0i16, 0i16);
            let skala = 1.0f32 / 32768.0;
            while frames_gelesen < erwartet {
                let rest_bytes = (erwartet - frames_gelesen).saturating_mul(bpf);
                let lesen_max = (buf_len - carry).min(rest_bytes.saturating_sub(carry));
                if lesen_max == 0 {
                    break;
                }
                let n = inner.read(&mut roh[carry..carry + lesen_max]).map_err(|e| e.to_string())?;
                if n == 0 {
                    break;
                }
                let gesamt = carry + n;
                let volle = gesamt / bpf;
                let ende_bytes = volle * bpf;
                if k == 2 {
                    for fr in roh[..ende_bytes].chunks_exact(4) {
                        let vl = i16::from_le_bytes([fr[0], fr[1]]);
                        let vr = i16::from_le_bytes([fr[2], fr[3]]);
                        if vl != vr {
                            stereo = true;
                        }
                        if vl < lo_l { lo_l = vl; }
                        if vl > hi_l { hi_l = vl; }
                        if vr < lo_r { lo_r = vr; }
                        if vr > hi_r { hi_r = vr; }
                        frames_gelesen += 1;
                        if frames_gelesen >= bin_ende {
                            min_l[b] = lo_l as f32 * skala;
                            max_l[b] = hi_l as f32 * skala;
                            min_r[b] = lo_r as f32 * skala;
                            max_r[b] = hi_r as f32 * skala;
                            lo_l = 0;
                            hi_l = 0;
                            lo_r = 0;
                            hi_r = 0;
                            if b + 1 < bins {
                                b += 1;
                                bin_ende = (((b + 1) * erwartet) / bins).max(frames_gelesen + 1).min(erwartet);
                            }
                        }
                    }
                } else {
                    for fr in roh[..ende_bytes].chunks_exact(bpf) {
                        let vl = i16::from_le_bytes([fr[0], fr[1]]);
                        let vr = if k >= 2 { i16::from_le_bytes([fr[2], fr[3]]) } else { vl };
                        if vl != vr {
                            stereo = true;
                        }
                        if vl < lo_l { lo_l = vl; }
                        if vl > hi_l { hi_l = vl; }
                        if vr < lo_r { lo_r = vr; }
                        if vr > hi_r { hi_r = vr; }
                        frames_gelesen += 1;
                        if frames_gelesen >= bin_ende {
                            min_l[b] = lo_l as f32 * skala;
                            max_l[b] = hi_l as f32 * skala;
                            min_r[b] = lo_r as f32 * skala;
                            max_r[b] = hi_r as f32 * skala;
                            lo_l = 0;
                            hi_l = 0;
                            lo_r = 0;
                            hi_r = 0;
                            if b + 1 < bins {
                                b += 1;
                                bin_ende = (((b + 1) * erwartet) / bins).max(frames_gelesen + 1).min(erwartet);
                            }
                        }
                    }
                }
                carry = gesamt - ende_bytes;
                if carry > 0 {
                    roh.copy_within(ende_bytes..gesamt, 0);
                }
            }
        }
        (hound::SampleFormat::Float, 32) => {
            let mut inner = r.into_inner();
            let bpf = 4 * k;
            let buf_len = (64 * 1024 / bpf).max(1) * bpf;
            let mut roh = vec![0u8; buf_len];
            let mut carry = 0usize;
            let mut b = 0usize;
            let mut bin_ende = ((b + 1) * erwartet) / bins;
            let (mut lo_l, mut hi_l, mut lo_r, mut hi_r) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            while frames_gelesen < erwartet {
                let rest_bytes = (erwartet - frames_gelesen).saturating_mul(bpf);
                let lesen_max = (buf_len - carry).min(rest_bytes.saturating_sub(carry));
                if lesen_max == 0 {
                    break;
                }
                let n = inner.read(&mut roh[carry..carry + lesen_max]).map_err(|e| e.to_string())?;
                if n == 0 {
                    break;
                }
                let gesamt = carry + n;
                let volle = gesamt / bpf;
                let ende_bytes = volle * bpf;
                for fr in roh[..ende_bytes].chunks_exact(bpf) {
                    let vl = f32::from_le_bytes([fr[0], fr[1], fr[2], fr[3]]);
                    let vr = if k >= 2 { f32::from_le_bytes([fr[4], fr[5], fr[6], fr[7]]) } else { vl };
                    if !stereo && (vl - vr).abs() > 1e-5 {
                        stereo = true;
                    }
                    lo_l = lo_l.min(vl);
                    hi_l = hi_l.max(vl);
                    lo_r = lo_r.min(vr);
                    hi_r = hi_r.max(vr);
                    frames_gelesen += 1;
                    if frames_gelesen >= bin_ende {
                        min_l[b] = lo_l;
                        max_l[b] = hi_l;
                        min_r[b] = lo_r;
                        max_r[b] = hi_r;
                        lo_l = 0.0;
                        hi_l = 0.0;
                        lo_r = 0.0;
                        hi_r = 0.0;
                        if b + 1 < bins {
                            b += 1;
                            bin_ende = (((b + 1) * erwartet) / bins).max(frames_gelesen + 1).min(erwartet);
                        }
                    }
                }
                carry = gesamt - ende_bytes;
                if carry > 0 {
                    roh.copy_within(ende_bytes..gesamt, 0);
                }
            }
        }
        (hound::SampleFormat::Float, _) => {
            let mut it = r.samples::<f32>();
            let mut b = 0usize;
            let mut bin_ende = ((b + 1) * erwartet) / bins;
            let (mut lo_l, mut hi_l, mut lo_r, mut hi_r) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            'outerf: while frames_gelesen < erwartet {
                let Some(sl) = it.next() else { break };
                let vl = sl.map_err(|e| e.to_string())?;
                let vr = if k >= 2 {
                    match it.next() {
                        Some(sr) => sr.map_err(|e| e.to_string())?,
                        None => break 'outerf,
                    }
                } else {
                    vl
                };
                for _ in 2..k {
                    if it.next().transpose().map_err(|e| e.to_string())?.is_none() {
                        break 'outerf;
                    }
                }
                if !stereo && (vl - vr).abs() > 1e-5 {
                    stereo = true;
                }
                lo_l = lo_l.min(vl);
                hi_l = hi_l.max(vl);
                lo_r = lo_r.min(vr);
                hi_r = hi_r.max(vr);
                frames_gelesen += 1;
                if frames_gelesen >= bin_ende {
                    min_l[b] = lo_l;
                    max_l[b] = hi_l;
                    min_r[b] = lo_r;
                    max_r[b] = hi_r;
                    lo_l = 0.0;
                    hi_l = 0.0;
                    lo_r = 0.0;
                    hi_r = 0.0;
                    if b + 1 < bins {
                        b += 1;
                        bin_ende = (((b + 1) * erwartet) / bins).max(frames_gelesen + 1).min(erwartet);
                    }
                }
            }
        }
        (hound::SampleFormat::Int, bits) => {
            if bits == 0 || bits > 32 {
                return Err(format!("{}: ungültige Bittiefe {bits} Bit", pfad.display()));
            }
            let skala = 1.0f32 / (1u64 << (bits - 1)) as f32;
            let mut it = r.samples::<i32>();
            let mut b = 0usize;
            let mut bin_ende = ((b + 1) * erwartet) / bins;
            let (mut lo_l, mut hi_l, mut lo_r, mut hi_r) = (0i32, 0i32, 0i32, 0i32);
            'outeri: while frames_gelesen < erwartet {
                let Some(sl) = it.next() else { break };
                let vl = sl.map_err(|e| e.to_string())?;
                let vr = if k >= 2 {
                    match it.next() {
                        Some(sr) => sr.map_err(|e| e.to_string())?,
                        None => break 'outeri,
                    }
                } else {
                    vl
                };
                for _ in 2..k {
                    if it.next().transpose().map_err(|e| e.to_string())?.is_none() {
                        break 'outeri;
                    }
                }
                if !stereo && ((vl as f32 - vr as f32) * skala).abs() > 1e-5 {
                    stereo = true;
                }
                if vl < lo_l { lo_l = vl; }
                if vl > hi_l { hi_l = vl; }
                if vr < lo_r { lo_r = vr; }
                if vr > hi_r { hi_r = vr; }
                frames_gelesen += 1;
                if frames_gelesen >= bin_ende {
                    min_l[b] = lo_l as f32 * skala;
                    max_l[b] = hi_l as f32 * skala;
                    min_r[b] = lo_r as f32 * skala;
                    max_r[b] = hi_r as f32 * skala;
                    lo_l = 0;
                    hi_l = 0;
                    lo_r = 0;
                    hi_r = 0;
                    if b + 1 < bins {
                        b += 1;
                        bin_ende = (((b + 1) * erwartet) / bins).max(frames_gelesen + 1).min(erwartet);
                    }
                }
            }
        }
    }
    if frames_gelesen == 0 {
        return Err(format!("{}: keine Samples", pfad.display()));
    }
    if frames_gelesen != erwartet {
        // Abgeschnittene/unvollständige WAV-Datei: über generischen Streaming-Sammler exakt berechnen
        return symphonia_zu_stereo_stream(pfad);
    }
    Ok(StereoUebersicht {
        abtastrate: spec.sample_rate.max(1),
        frames: frames_gelesen as u64,
        stereo,
        min_l,
        max_l,
        min_r,
        max_r,
    })
}

fn symphonia_zu_stereo_stream(pfad: &Path) -> Result<StereoUebersicht, String> {
    use symphonia::core::audio::SampleBuffer;
    use symphonia::core::codecs::{CODEC_TYPE_NULL, DecoderOptions};
    use symphonia::core::errors::Error;
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    let datei = std::fs::File::open(pfad).map_err(|e| format!("{}: {e}", pfad.display()))?;
    let mss = MediaSourceStream::new(Box::new(datei), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = pfad.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let probe = symphonia::default::get_probe()
        .format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default())
        .map_err(|e| format!("{}: Format nicht erkannt ({e})", pfad.display()))?;
    let mut format = probe.format;
    let spur = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| format!("{}: keine Audiospur", pfad.display()))?;
    let spur_id = spur.id;
    let mut rate = spur.codec_params.sample_rate.unwrap_or(48_000);
    if rate == 0 || rate > MAX_AUDIO_SAMPLE_RATE {
        return Err(format!("{}: Abtastrate {rate} Hz außerhalb des gültigen Bereichs", pfad.display()));
    }
    if let Some(ch) = spur.codec_params.channels {
        let k = ch.count();
        if k == 0 || k > MAX_AUDIO_CHANNELS {
            return Err(format!("{}: Kanalanzahl {k} außerhalb des gültigen Bereichs", pfad.display()));
        }
    }
    if let Some(n_frames) = spur.codec_params.n_frames
        && n_frames > MAX_AUDIO_FRAMES as u64
    {
        return Err(format!("{}: Sample überschreitet das Limit von {MAX_AUDIO_FRAMES} Frames", pfad.display()));
    }
    let mut dec = symphonia::default::get_codecs()
        .make(&spur.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("{}: Codec ({e})", pfad.display()))?;
    let mut sammler = StereoSammler::neu();
    let mut puf: Option<SampleBuffer<f32>> = None;
    loop {
        let paket = match format.next_packet() {
            Ok(p) => p,
            Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(Error::ResetRequired) => break,
            Err(e) => return Err(format!("{}: {e}", pfad.display())),
        };
        if paket.track_id() != spur_id {
            continue;
        }
        match dec.decode(&paket) {
            Ok(b) => {
                let spec = *b.spec();
                rate = spec.rate;
                if rate == 0 || rate > MAX_AUDIO_SAMPLE_RATE {
                    return Err(format!("{}: Abtastrate {rate} Hz außerhalb des gültigen Bereichs", pfad.display()));
                }
                let k = spec.channels.count();
                if k == 0 || k > MAX_AUDIO_CHANNELS {
                    return Err(format!("{}: Kanalanzahl {k} außerhalb des gültigen Bereichs", pfad.display()));
                }
                let sb = sample_puffer_bereiten(&mut puf, &b, k)?;
                sb.copy_interleaved_ref(b);
                let frames_neu = sb.samples().len() / k;
                if sammler.frames.saturating_add(frames_neu as u64) > MAX_AUDIO_FRAMES as u64 {
                    return Err(format!("{}: Sample überschreitet das Limit von {MAX_AUDIO_FRAMES} Frames", pfad.display()));
                }
                for frame in sb.samples().chunks_exact(k) {
                    let l = frame[0];
                    let r = if k >= 2 { frame[1] } else { l };
                    sammler.frame(l, r);
                }
            }
            Err(Error::DecodeError(_)) => continue,
            Err(e) => return Err(format!("{}: {e}", pfad.display())),
        }
    }
    if sammler.frames == 0 {
        return Err(format!("{}: keine Samples", pfad.display()));
    }
    Ok(sammler.fertig(rate.max(1)))
}

const MAX_AUDIO_SAMPLE_RATE: u32 = 768_000;
const MAX_AUDIO_CHANNELS: usize = 64;
const MAX_AUDIO_FRAMES: usize = 120_000_000;
const MAX_AUDIO_SAMPLES: usize = MAX_AUDIO_FRAMES * 2;

fn sample_puffer_bereiten<'a>(
    puf: &'a mut Option<symphonia::core::audio::SampleBuffer<f32>>,
    b: &symphonia::core::audio::AudioBufferRef<'_>,
    k: usize,
) -> Result<&'a mut symphonia::core::audio::SampleBuffer<f32>, String> {
    let spec = *b.spec();
    let benoetigte_frames = b.capacity().max(b.frames());
    if benoetigte_frames > MAX_AUDIO_FRAMES {
        return Err(format!("Audioblock überschreitet das Limit von {MAX_AUDIO_FRAMES} Frames"));
    }
    let benoetigte_samples = benoetigte_frames
        .checked_mul(k)
        .filter(|&n| n <= MAX_AUDIO_SAMPLES)
        .ok_or_else(|| "Audiopuffergröße überschreitet das Limit".to_string())?;
    if puf.as_ref().is_none_or(|sb| sb.capacity() < benoetigte_samples) {
        *puf = Some(symphonia::core::audio::SampleBuffer::<f32>::new(benoetigte_frames as u64, spec));
    }
    Ok(puf.as_mut().unwrap())
}

fn wav_zu_pcm(pfad: &Path) -> Result<(u32, Vec<f32>, Vec<f32>), String> {
    let mut r = hound::WavReader::open(pfad).map_err(|e| format!("{}: {e}", pfad.display()))?;
    let spec = r.spec();
    if spec.sample_rate == 0 || spec.sample_rate > MAX_AUDIO_SAMPLE_RATE {
        return Err(format!("{}: Abtastrate {} Hz außerhalb des gültigen Bereichs", pfad.display(), spec.sample_rate));
    }
    let k = spec.channels as usize;
    if k == 0 || k > MAX_AUDIO_CHANNELS {
        return Err(format!("{}: Kanalanzahl {k} außerhalb des gültigen Bereichs", pfad.display()));
    }
    let mut links = Vec::new();
    let mut rechts = Vec::new();
    let mut frame = vec![0.0f32; k];
    let mut i = 0usize;
    let mut schieben = |v: f32| -> Result<(), String> {
        frame[i] = v;
        i += 1;
        if i == k {
            if links.len() >= MAX_AUDIO_FRAMES {
                return Err(format!("{}: Datei überschreitet das Limit von {MAX_AUDIO_FRAMES} Frames", pfad.display()));
            }
            links.push(frame[0]);
            rechts.push(if k >= 2 { frame[1] } else { frame[0] });
            i = 0;
        }
        Ok(())
    };
    match spec.sample_format {
        hound::SampleFormat::Float => {
            if spec.bits_per_sample != 32 {
                return Err(format!("{}: ungültige Gleitkomma-Bittiefe {} Bit", pfad.display(), spec.bits_per_sample));
            }
            for s in r.samples::<f32>() {
                schieben(s.map_err(|e| e.to_string())?)?;
            }
        }
        hound::SampleFormat::Int => {
            if spec.bits_per_sample == 0 || spec.bits_per_sample > 32 {
                return Err(format!("{}: ungültige Bittiefe {} Bit", pfad.display(), spec.bits_per_sample));
            }
            let skala = 1.0 / (1u64 << (spec.bits_per_sample - 1)) as f32;
            for s in r.samples::<i32>() {
                schieben(s.map_err(|e| e.to_string())? as f32 * skala)?;
            }
        }
    }
    if links.is_empty() {
        return Err(format!("{}: keine Samples", pfad.display()));
    }
    Ok((spec.sample_rate, links, rechts))
}

fn symphonia_zu_pcm(pfad: &Path) -> Result<(u32, Vec<f32>, Vec<f32>), String> {
    symphonia_zu_pcm_mit_grenze(pfad, MAX_AUDIO_FRAMES)
}

fn symphonia_zu_pcm_mit_grenze(pfad: &Path, max_frames: usize) -> Result<(u32, Vec<f32>, Vec<f32>), String> {
    use symphonia::core::audio::SampleBuffer;
    use symphonia::core::codecs::{CODEC_TYPE_NULL, DecoderOptions};
    use symphonia::core::errors::Error;
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    let datei = std::fs::File::open(pfad).map_err(|e| format!("{}: {e}", pfad.display()))?;
    let mss = MediaSourceStream::new(Box::new(datei), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = pfad.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let probe = symphonia::default::get_probe()
        .format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default())
        .map_err(|e| format!("{}: Format nicht erkannt ({e})", pfad.display()))?;
    let mut format = probe.format;
    let spur = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| format!("{}: keine Audiospur", pfad.display()))?;
    let spur_id = spur.id;
    if let Some(r) = spur.codec_params.sample_rate
        && (r == 0 || r > MAX_AUDIO_SAMPLE_RATE)
    {
        return Err(format!("{}: Abtastrate {r} Hz außerhalb des gültigen Bereichs", pfad.display()));
    }
    if let Some(c) = spur.codec_params.channels
        && (c.count() == 0 || c.count() > MAX_AUDIO_CHANNELS)
    {
        return Err(format!("{}: Kanalanzahl {} außerhalb des gültigen Bereichs", pfad.display(), c.count()));
    }
    if let Some(n) = spur.codec_params.n_frames
        && n > max_frames as u64
    {
        return Err(format!("{}: Datei überschreitet das Limit von {max_frames} Frames", pfad.display()));
    }
    let mut rate = spur.codec_params.sample_rate.unwrap_or(48_000);
    let mut dec = symphonia::default::get_codecs()
        .make(&spur.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("{}: Codec ({e})", pfad.display()))?;
    let mut links = Vec::new();
    let mut rechts = Vec::new();
    let mut puf: Option<SampleBuffer<f32>> = None;
    loop {
        let paket = match format.next_packet() {
            Ok(p) => p,
            Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(Error::ResetRequired) => break,
            Err(e) => return Err(format!("{}: {e}", pfad.display())),
        };
        if paket.track_id() != spur_id {
            continue;
        }
        match dec.decode(&paket) {
            Ok(b) => {
                let spec = *b.spec();
                if spec.rate == 0 || spec.rate > MAX_AUDIO_SAMPLE_RATE {
                    return Err(format!("{}: Abtastrate {} Hz außerhalb des gültigen Bereichs", pfad.display(), spec.rate));
                }
                let k = spec.channels.count();
                if k == 0 || k > MAX_AUDIO_CHANNELS {
                    return Err(format!("{}: Kanalanzahl {k} außerhalb des gültigen Bereichs", pfad.display()));
                }
                rate = spec.rate;
                if b.frames() == 0 {
                    continue;
                }
                if links.len().saturating_add(b.frames()) > max_frames {
                    return Err(format!("{}: Datei überschreitet das Limit von {max_frames} Frames", pfad.display()));
                }
                let sb = sample_puffer_bereiten(&mut puf, &b, k).map_err(|e| format!("{}: {e}", pfad.display()))?;
                sb.copy_interleaved_ref(b);
                for frame in sb.samples().chunks_exact(k) {
                    let l = frame[0];
                    let r = if k >= 2 { frame[1] } else { l };
                    links.push(l);
                    rechts.push(r);
                }
            }
            Err(Error::DecodeError(_)) => continue,
            Err(e) => return Err(format!("{}: {e}", pfad.display())),
        }
    }
    if links.is_empty() {
        return Err(format!("{}: keine Samples", pfad.display()));
    }
    Ok((rate, links, rechts))
}

// ---------------------------------------------------------------------------
// Flüchtiger Fenster-Zustand je Instanz (Zoom, Tab, gezogener Marker)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ModReiter {
    Lfo1,
    Lfo2,
    Matrix,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WellenZieh {
    Start,
    Ende,
    FadeIn,
    FadeOut,
    LoopStart,
    LoopEnde,
    Slice(usize),
    Pan,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EnvGriff {
    Attack,
    Hold,
    DecaySustain,
    Release,
}

#[derive(Clone)]
struct FensterStand {
    mod_reiter: ModReiter,
    zoom: f64,
    ansicht_start: f64,
    v_zoom: f32,
    wellen_zieh: Option<WellenZieh>,
    pan_start_x: f32,
    pan_start_pos: f64,
    env_zieh: Option<(usize, EnvGriff)>,
    rec_pegel: [f32; 2],
}

impl Default for FensterStand {
    fn default() -> Self {
        FensterStand {
            mod_reiter: ModReiter::Lfo1,
            zoom: 1.0,
            ansicht_start: 0.0,
            v_zoom: 1.0,
            wellen_zieh: None,
            pan_start_x: 0.0,
            pan_start_pos: 0.0,
            env_zieh: None,
            rec_pegel: [0.0, 0.0],
        }
    }
}

fn stand_id(plugin_id: &str) -> Id {
    Id::unique(("osynth-sampler-stand", plugin_id))
}

fn stand_lesen(ctx: &egui::Context, plugin_id: &str) -> FensterStand {
    ctx.data(|d| d.get_temp(stand_id(plugin_id))).unwrap_or_default()
}

fn stand_speichern(ctx: &egui::Context, plugin_id: &str, s: FensterStand) {
    ctx.data_mut(|d| d.insert_temp(stand_id(plugin_id), s));
}

// ---------------------------------------------------------------------------
// Großes Fenster
// ---------------------------------------------------------------------------

pub fn fenster(ui: &mut Ui, e: &mut SamplerEinstellung, u: &Umfeld) {
    let gesamt = ui.max_rect();
    let ctx = ui.ctx().clone();
    let id = Id::unique(("osynth-sampler", u.plugin_id));
    let kontext = kontext_lesen(&ctx);
    let mut stand = stand_lesen(&ctx, u.plugin_id);

    // Eingangspegel im Recorder glätten & Neuzeichnen anfordern, solange Stimmen/Aufnahme aktiv sind
    let mut aktiv = false;
    if let Some(g) = u.geteilt {
        let sa = &g.anzeige.sampler;
        let nl = sa.rec_pegel[0].tauschen(0.0);
        let nr = sa.rec_pegel[1].tauschen(0.0);
        stand.rec_pegel[0] = nl.max(stand.rec_pegel[0] * 0.86);
        stand.rec_pegel[1] = nr.max(stand.rec_pegel[1] * 0.86);
        if sa.stimmen_aktiv.load(Ordering::Relaxed) > 0 || sa.rec_zustand.load(Ordering::Relaxed) > 0 || stand.rec_pegel[0] > 0.002 || stand.rec_pegel[1] > 0.002 {
            aktiv = true;
        }
    } else {
        stand.rec_pegel[0] *= 0.85;
        stand.rec_pegel[1] *= 0.85;
    }
    if aktiv {
        ctx.request_repaint();
    }

    let uebersicht = e
        .sample
        .as_ref()
        .and_then(|s| wellenform_laden(&ctx, &s.inhalt, || (kontext.sample_pfad)(s)));

    // 1. Kopfzeile (Modi, Sample-Wahl, Snap, Zoom, Zahnrad)
    let kopf_r = Rect::from_min_size(gesamt.min, vec2(gesamt.width(), KOPF_LEISTE_H));
    kopf_leiste(ui, kopf_r, id.with("kopf"), e, u, &mut stand, &kontext);

    // 2. Vertikale Aufteilung: Wellenform/Recorder, Modus-Leiste, 4-Spalten-Deck
    let pad = theme::abstand::M;
    let deck_h = ((gesamt.height() - KOPF_LEISTE_H - MODUS_LEISTE_H - 3.0 * pad) * 0.48).clamp(DECK_MIN_H, 286.0);
    let deck_r = Rect::from_min_max(pos2(gesamt.left() + pad, gesamt.bottom() - pad - deck_h), pos2(gesamt.right() - pad, gesamt.bottom() - pad));
    let modus_r = Rect::from_min_max(pos2(gesamt.left(), deck_r.top() - pad - MODUS_LEISTE_H), pos2(gesamt.right(), deck_r.top() - pad));
    let anzeige_r = Rect::from_min_max(pos2(gesamt.left() + pad, kopf_r.bottom() + pad), pos2(gesamt.right() - pad, modus_r.top() - pad));

    // Hauptanzeige: Recorder ODER Ablagezonen ODER Wellenform
    if e.modus == SamplerModus::Recorder {
        recorder_bereich(ui, anzeige_r, id.with("rec"), e, u, &stand, &kontext);
    } else {
        haupt_anzeige(ui, anzeige_r, id.with("welle"), e, u, &mut stand, uebersicht.as_deref(), &kontext);
    }

    // Modus-spezifische Leiste
    modus_leiste(ui, modus_r, id.with("modus"), e, u, &kontext);

    // Unteres 4-Spalten-Synthese-Deck
    synthese_deck(ui, deck_r, id.with("deck"), e, u, &mut stand);

    // Fensterweite Sample-Ablage (aus OSYNTH-Bibliothek, Arrangement-Clip oder Dateimanager)
    fenster_ablage_pruefen(ui, gesamt, anzeige_r, id.with("drop"), e, u, &kontext);

    stand_speichern(&ctx, u.plugin_id, stand);
}

// ---------------------------------------------------------------------------
// 1. Kopfzeile (Modi, Sample-Dropdown, Snap, Zoom, Zahnrad)
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn kopf_leiste(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    e: &mut SamplerEinstellung,
    u: &Umfeld,
    stand: &mut FensterStand,
    kontext: &SamplerKontext,
) {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let ppp = ui.pixels_per_point();
    p.rect_filled(rect, 0.0, theme::head());
    widgets::linie_h(&p, rect.left(), rect.right(), rect.bottom() - widgets::linienbreite(ppp) * 0.5, theme::line());

    let cy = rect.center().y;
    let h = theme::H_S;
    let mut x = rect.left() + theme::abstand::M;

    // Modi: Classic | One Shot | Slice
    let seg_b = 186.0;
    let seg_r = Rect::from_min_size(pos2(x, cy - h * 0.5), vec2(seg_b, h));
    let aktuell = if e.modus == SamplerModus::Recorder { usize::MAX } else { e.modus.index() };
    if let Some(wahl) = bedien::umschalter(ui, seg_r, id.with("modi"), "Modus", &["Classic", "One Shot", "Slice"], aktuell) {
        let neu = SamplerModus::aus_index(wahl);
        let alt = e.modus;
        e.modus = neu;
        if alt == SamplerModus::Recorder {
            aktion_melden(&ctx, SamplerAktion::AufnahmeStop { plugin_id: u.plugin_id.to_string() });
            aktion_melden(&ctx, SamplerAktion::Mithoeren { plugin_id: u.plugin_id.to_string(), an: false });
            mithoeren_setzen(&ctx, u.plugin_id, false);
        }
        if neu == SamplerModus::Slice && e.slices.is_empty() && e.sample.is_some() {
            aktion_melden(&ctx, SamplerAktion::Analyse { plugin_id: u.plugin_id.to_string(), art: SamplerAnalyse::SlicesNeuBerechnen });
        }
        let b = sampler_param::bereich(sampler_param::MODUS).unwrap();
        let resp = ui.interact(seg_r, id.with("modi-auto"), Sense::hover());
        bedient(&ctx, &resp, u.plugin_id, sampler_param::MODUS, b.normiert(alt.index() as f64), b.normiert(neu.index() as f64));
    }
    x = seg_r.right() + theme::abstand::S;

    // Recorder-Knopf
    let rec_b = 76.0;
    let rec_r = Rect::from_min_size(pos2(x, cy - h * 0.5), vec2(rec_b, h));
    let rec_an = e.modus == SamplerModus::Recorder;
    let rec_laeuft = u.geteilt.is_some_and(|g| g.anzeige.sampler.rec_zustand.load(Ordering::Relaxed) > 0);
    let rec_resp = ui.interact(rec_r, id.with("rec-tab"), Sense::click());
    rec_resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, rec_an, "Modus: Recorder"));
    let z = theme::Zustand::von(&rec_resp).an(rec_an);
    let (bg, fg) = theme::knopf_farben(theme::Knopf::Normal, z);
    p.rect_filled(rec_r, theme::ecke_m(), bg.unwrap_or(theme::ctl()));
    let punkt_c = pos2(rec_r.left() + theme::abstand::M + 2.0, cy);
    p.circle_filled(punkt_c, 3.5, if rec_laeuft || rec_an { theme::red() } else { theme::t_3() });
    p.text(
        pos2(punkt_c.x + theme::abstand::S + 2.0, cy),
        Align2::LEFT_CENTER,
        "Recorder",
        theme::schrift_medium(theme::FS_NEBEN),
        if rec_an || z.hover { fg } else { theme::t_2() },
    );
    if rec_resp.clicked() {
        e.modus = SamplerModus::Recorder;
    }
    x = rec_r.right() + theme::abstand::L;

    // Rechts: Zahnrad, Zoom, Snap
    let mut rechts = rect.right() - theme::abstand::M;

    // Zahnrad / Aktions-Menü
    let akt_b = 26.0;
    let akt_r = Rect::from_min_size(pos2(rechts - akt_b, cy - h * 0.5), vec2(akt_b, h));
    zahnrad_menue(ui, akt_r, id.with("zahnrad"), e, u);
    rechts = akt_r.left() - theme::abstand::S;

    // Zoom: − | + | 100%
    let zoom_b = 76.0;
    let zoom_r = Rect::from_min_size(pos2(rechts - zoom_b, cy - h * 0.5), vec2(zoom_b, h));
    zoom_leiste(ui, zoom_r, id.with("zoom"), stand);
    rechts = zoom_r.left() - theme::abstand::S;

    // Snap-Auswahl mit Beschriftung
    let snap_b = 104.0;
    let snap_r = Rect::from_min_size(pos2(rechts - snap_b, cy - h * 0.5), vec2(snap_b, h));
    let snap_akt = e.snap as usize;
    if let Some(neu) = bedien::auswahl(ui, snap_r, id.with("snap"), "Einrasten (Snap)", &SnapModus::NAMEN, snap_akt) {
        e.snap = SnapModus::aus_index(neu);
    }
    let snap_lbl_x = snap_r.left() - theme::abstand::XS;
    p.text(pos2(snap_lbl_x, cy), Align2::RIGHT_CENTER, "Snap", theme::schrift(theme::FS_KLEIN), theme::t_3());
    rechts = snap_lbl_x - 32.0 - theme::abstand::M;

    // Mitte: Sample-Auswahlfeld
    if rechts - x > 90.0 {
        let mitte_b = (rechts - x).min(280.0);
        let mx = x + ((rechts - x) - mitte_b) * 0.5;
        let sample_r = Rect::from_min_size(pos2(mx, cy - h * 0.5), vec2(mitte_b, h));
        sample_auswahl(ui, sample_r, id.with("sample"), e, u, kontext);
    }
}

fn sample_auswahl(ui: &mut Ui, rect: Rect, id: Id, e: &mut SamplerEinstellung, u: &Umfeld, kontext: &SamplerKontext) {
    let ctx = ui.ctx().clone();
    let resp = ui.interact(rect, id, Sense::click());
    let name = e
        .sample
        .as_ref()
        .map(|s| Path::new(&s.datei).file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| s.datei.clone()))
        .unwrap_or_else(|| "Kein Sample geladen".into());
    let offen = egui::Popup::is_id_open(&ctx, egui::Popup::default_response_id(&resp));
    let z = theme::Zustand::von(&resp).an(offen);
    let (bg, fg) = theme::knopf_farben(theme::Knopf::Normal, z);
    let p = ui.painter();
    p.rect_filled(rect, theme::ecke_m(), bg.unwrap_or(theme::ctl()));
    let pfeil = Rect::from_center_size(pos2(rect.right() - 11.0, rect.center().y), vec2(theme::ICON_S, theme::ICON_S));
    let farbe = if e.sample.is_some() { fg } else { theme::t_3() };
    widgets::text_gekuerzt(
        p,
        Rect::from_x_y_ranges(rect.left() + theme::abstand::M..=pfeil.left() - theme::abstand::XS, rect.y_range()),
        Align2::CENTER_CENTER,
        &name,
        theme::schrift_medium(theme::FS_TEXT),
        farbe,
    );
    widgets::icon(p, pfeil, widgets::Icon::Pfeil, if z.hover || offen { theme::t_hi() } else { theme::t_2() });
    let beschriftung = format!("Sample: {name}");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &beschriftung));

    egui::Popup::menu(&resp).frame(malen::menue_rahmen()).gap(theme::abstand::XS).width(240.0).show(|ui| {
        malen::menue_buendig(ui);
        ui.set_min_width(228.0);
        malen::menue_titel(ui, "Sample");
        if malen::menue_eintrag(ui, "Audiodatei laden (Original) …", "", true).clicked() {
            aktion_melden(&ctx, SamplerAktion::Dateidialog { plugin_id: u.plugin_id.to_string(), art: ImportArt::Original });
            ui.close();
        }
        if malen::menue_eintrag(ui, "Audiodatei laden (Optimiert) …", "", true).clicked() {
            aktion_melden(&ctx, SamplerAktion::Dateidialog { plugin_id: u.plugin_id.to_string(), art: ImportArt::Optimiert });
            ui.close();
        }
        if !kontext.projekt_samples.is_empty() {
            malen::menue_trenner(ui);
            malen::menue_titel(ui, "Samples im Projekt");
            for s in kontext.projekt_samples.iter().take(12) {
                let gewaehlt = e.sample.as_ref().is_some_and(|akt| akt.inhalt == s.inhalt);
                if bedien::eintrag(ui, &s.datei, gewaehlt).clicked() {
                    aktion_melden(&ctx, SamplerAktion::SampleLaden { plugin_id: u.plugin_id.to_string(), sample: s.clone(), art: ImportArt::Original });
                    ui.close();
                }
            }
        }
        if e.sample.is_some() {
            malen::menue_trenner(ui);
            if malen::menue_eintrag(ui, "Sample entfernen", "", true).clicked() {
                aktion_melden(&ctx, SamplerAktion::SampleEntfernen { plugin_id: u.plugin_id.to_string() });
                ui.close();
            }
        }
    });
}

fn zoom_leiste(ui: &mut Ui, rect: Rect, id: Id, stand: &mut FensterStand) {
    let p = ui.painter().clone();
    p.rect_filled(rect, theme::ecke_m(), theme::ctl());
    let b = rect.width() / 3.0;
    let labels = [("−", "Herauszoomen"), ("1:1", "Gesamte Wellenform"), ("+", "Hineinzoomen")];
    for (i, (txt, tipp)) in labels.into_iter().enumerate() {
        let r = Rect::from_min_size(pos2(rect.left() + i as f32 * b, rect.top()), vec2(b, rect.height()));
        let resp = ui.interact(r, id.with(i), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tipp));
        let z = theme::Zustand::von(&resp);
        let (bg, fg) = theme::knopf_farben(theme::Knopf::Normal, z);
        if z.hover || z.gedrueckt {
            p.rect_filled(r, theme::ecke_m(), bg.unwrap_or(theme::ctl_hover()));
        }
        p.text(r.center(), Align2::CENTER_CENTER, txt, theme::schrift_medium(theme::FS_NEBEN), if z.hover { fg } else { theme::t_2() });
        if resp.clicked() {
            match i {
                0 => {
                    stand.zoom = (stand.zoom / 1.5).max(1.0);
                    stand.ansicht_start = stand.ansicht_start.clamp(0.0, (1.0 - 1.0 / stand.zoom).max(0.0));
                }
                1 => {
                    stand.zoom = 1.0;
                    stand.ansicht_start = 0.0;
                    stand.v_zoom = 1.0;
                }
                _ => {
                    let mitte = stand.ansicht_start + 0.5 / stand.zoom;
                    stand.zoom = (stand.zoom * 1.5).min(64.0);
                    stand.ansicht_start = (mitte - 0.5 / stand.zoom).clamp(0.0, (1.0 - 1.0 / stand.zoom).max(0.0));
                }
            }
        }
        resp.on_hover_text(tipp);
    }
}

fn zahnrad_menue(ui: &mut Ui, rect: Rect, id: Id, e: &mut SamplerEinstellung, u: &Umfeld) {
    let ctx = ui.ctx().clone();
    let resp = ui.interact(rect, id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Sampler-Aktionen"));
    let offen = egui::Popup::is_id_open(&ctx, egui::Popup::default_response_id(&resp));
    let z = theme::Zustand::von(&resp).an(offen);
    let (bg, fg) = theme::knopf_farben(theme::Knopf::Normal, z);
    let p = ui.painter();
    p.rect_filled(rect, theme::ecke_m(), bg.unwrap_or(theme::ctl()));
    // Geometrisches Zahnrad-Symbol (klar auf 1,0× und 1,7×, keine Glyph-Abhängigkeit)
    let c = rect.center();
    let ppp = ui.pixels_per_point();
    let farbe = if offen || z.hover { fg } else { theme::t_2() };
    p.circle_stroke(c, 4.2, Stroke::new(1.5, farbe));
    for k in 0..6 {
        let w = (k as f32) * std::f32::consts::PI / 3.0;
        let d = vec2(w.cos(), w.sin());
        p.line_segment([c + d * 4.5, c + d * 6.5], theme::strich_stark(ppp, farbe));
    }

    let hat_sample = e.sample.is_some();
    let schicken = |art: SamplerAnalyse| {
        aktion_melden(&ctx, SamplerAktion::Analyse { plugin_id: u.plugin_id.to_string(), art });
    };

    egui::Popup::menu(&resp).frame(malen::menue_rahmen()).gap(theme::abstand::XS).width(248.0).show(|ui| {
        malen::menue_buendig(ui);
        ui.set_min_width(236.0);
        malen::menue_titel(ui, "Sample");
        if malen::menue_eintrag(ui, "Audiodatei laden (Original) …", "", true).clicked() {
            aktion_melden(&ctx, SamplerAktion::Dateidialog { plugin_id: u.plugin_id.to_string(), art: ImportArt::Original });
            ui.close();
        }
        if malen::menue_eintrag(ui, "Audiodatei laden (Optimiert) …", "", true).clicked() {
            aktion_melden(&ctx, SamplerAktion::Dateidialog { plugin_id: u.plugin_id.to_string(), art: ImportArt::Optimiert });
            ui.close();
        }
        if malen::menue_eintrag(ui, "Sample entfernen", "", hat_sample).clicked() {
            aktion_melden(&ctx, SamplerAktion::SampleEntfernen { plugin_id: u.plugin_id.to_string() });
            ui.close();
        }
        malen::menue_trenner(ui);
        malen::menue_titel(ui, "Analyse & Bearbeitung");
        if malen::menue_eintrag(ui, "Optimieren (Tonhöhe, Pegel, Stille, Loop)", "", hat_sample).clicked() {
            schicken(SamplerAnalyse::Optimieren);
            ui.close();
        }
        if malen::menue_eintrag(ui, "Stille abschneiden", "", hat_sample).clicked() {
            schicken(SamplerAnalyse::StilleAbschneiden);
            ui.close();
        }
        if malen::menue_eintrag(ui, "Lautstärke optimieren (−1 dBFS)", "", hat_sample).clicked() {
            schicken(SamplerAnalyse::PegelOptimieren);
            ui.close();
        }
        if malen::menue_eintrag(ui, "Tonhöhe erkennen (Grundton)", "", hat_sample).clicked() {
            schicken(SamplerAnalyse::TonhoeheErkennen);
            ui.close();
        }
        if malen::menue_eintrag(ui, "Loop automatisch suchen", "", hat_sample).clicked() {
            schicken(SamplerAnalyse::LoopSuchen);
            ui.close();
        }
        if malen::menue_eintrag(ui, "Auf Start–Ende zuschneiden (Crop)", "", hat_sample).clicked() {
            schicken(SamplerAnalyse::Zuschneiden);
            ui.close();
        }
        if malen::menue_eintrag(ui, "Tempo aus Loop-Länge ableiten", "", hat_sample).clicked() {
            schicken(SamplerAnalyse::TempoAbleiten);
            ui.close();
        }
        if e.modus == SamplerModus::Slice {
            malen::menue_trenner(ui);
            malen::menue_titel(ui, "Slice");
            if malen::menue_eintrag(ui, "MIDI-Muster in Spur erzeugen", "", hat_sample).clicked() {
                aktion_melden(&ctx, SamplerAktion::MidiMusterErzeugen { plugin_id: u.plugin_id.to_string() });
                ui.close();
            }
            if malen::menue_eintrag(ui, "Slices neu erkennen", "", hat_sample).clicked() {
                schicken(SamplerAnalyse::SlicesNeuBerechnen);
                ui.close();
            }
        }
        malen::menue_trenner(ui);
        if malen::menue_eintrag(ui, "Start & Ende zurücksetzen", "", hat_sample).clicked() {
            schicken(SamplerAnalyse::StartEndeZuruecksetzen);
            ui.close();
        }
        if malen::menue_eintrag(ui, "Standardwerte wiederherstellen", "", true).clicked() {
            schicken(SamplerAnalyse::Standardwerte);
            ui.close();
        }
    });
}

// ---------------------------------------------------------------------------
// 2. Hauptanzeige: Ablagezonen (Original / Optimiert) & Stereo-Wellenform
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn haupt_anzeige(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    e: &mut SamplerEinstellung,
    u: &Umfeld,
    stand: &mut FensterStand,
    uebersicht: Option<&StereoUebersicht>,
    kontext: &SamplerKontext,
) {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let ppp = ui.pixels_per_point();

    p.rect_filled(rect, theme::ecke_m(), theme::well());
    p.rect_stroke(rect, theme::ecke_m(), theme::strich(ppp, theme::line()), StrokeKind::Inside);

    if e.sample.is_none() {
        let (orig_r, opt_r) = ablage_teil_rects(rect);
        let maus = ctx.pointer_latest_pos().or(kontext.dnd_pos);
        let zieh_leiste = zieh_audio_payload(&ctx);
        ablage_zonen(ui, orig_r, opt_r, id.with("leer"), u, maus, zieh_leiste.as_deref(), true, false);
        return;
    }

    // Gefüllter Sampler: Wellenform zeichnen (Ablage-Überlagerung läuft fensterweit nach dem Deck)
    wellenform_zeichnen(ui, rect, id, e, u, stand, uebersicht, kontext);
}

fn ablage_teil_rects(rect: Rect) -> (Rect, Rect) {
    let innen = rect.shrink(theme::abstand::M);
    let halb_b = ((innen.width() - theme::abstand::M) * 0.5).max(80.0);
    let orig_r = Rect::from_min_size(innen.min, vec2(halb_b, innen.height()));
    let opt_r = Rect::from_min_size(pos2(orig_r.right() + theme::abstand::M, innen.top()), vec2(halb_b, innen.height()));
    (orig_r, opt_r)
}

fn zieh_audio_payload(ctx: &egui::Context) -> Option<std::sync::Arc<Ziehgut>> {
    egui::DragAndDrop::payload::<Ziehgut>(ctx)
        .filter(|g| matches!(&**g, Ziehgut::Sample(_) | Ziehgut::Datei(_)))
}

fn zieh_audio_name(gut: Option<&Ziehgut>, clip: Option<&SampleVerweis>) -> Option<String> {
    if let Some(g) = gut {
        return match g {
            Ziehgut::Sample(s) => Some(s.datei.clone()),
            Ziehgut::Datei(p) => p.file_name().map(|n| n.to_string_lossy().to_string()),
            _ => None,
        };
    }
    clip.map(|s| s.datei.clone())
}

fn zieh_audio_ausfuehren(ctx: &egui::Context, plugin_id: &str, gut: &Ziehgut, art: ImportArt) {
    match gut {
        Ziehgut::Sample(s) => {
            egui::DragAndDrop::clear_payload(ctx);
            aktion_melden(ctx, SamplerAktion::SampleLaden { plugin_id: plugin_id.to_string(), sample: s.clone(), art });
        }
        Ziehgut::Datei(pfad) => {
            egui::DragAndDrop::clear_payload(ctx);
            aktion_melden(ctx, SamplerAktion::DateiLaden { plugin_id: plugin_id.to_string(), pfad: pfad.clone(), art });
        }
        _ => {}
    }
}

/// Fensterweite Ablageprüfung für das Sampler-Popout-Fenster: registriert das gesamte Fenster
/// (samt Original/Optimiert-Hälften), zeichnet bei Überfahren ein klares „Sample ersetzen“-
/// Overlay und fängt Drops sauber vor dem Arrangement ab.
#[allow(clippy::too_many_arguments)]
fn fenster_ablage_pruefen(
    ui: &mut Ui,
    gesamt: Rect,
    anzeige_r: Rect,
    id: Id,
    e: &SamplerEinstellung,
    u: &Umfeld,
    kontext: &SamplerKontext,
) {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let ppp = ui.pixels_per_point();
    let (orig_r, opt_r) = ablage_teil_rects(anzeige_r);
    ablage_eintragen(&ctx, u.plugin_id, orig_r, opt_r, gesamt);

    let zieh_leiste = zieh_audio_payload(&ctx);
    let zieh_clip = clip_ziehen_lesen(&ctx);
    let vp_hover = ctx.input(|i| !i.raw.hovered_files.is_empty());
    let vp_dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
    let maus = ctx.pointer_latest_pos().or(kontext.dnd_pos);

    if !vp_dropped.is_empty() {
        let art = if maus.is_some_and(|m| opt_r.contains(m)) { ImportArt::Optimiert } else { ImportArt::Original };
        if let Some(pfad) = vp_dropped.into_iter().next() {
            aktion_melden(&ctx, SamplerAktion::DateiLaden { plugin_id: u.plugin_id.to_string(), pfad, art });
        }
    }

    let dnd_ueber = kontext.dnd_pos.is_some_and(|pos| gesamt.contains(pos));
    let zieht_audio = zieh_leiste.is_some() || zieh_clip.is_some() || vp_hover || dnd_ueber;
    let maus_im_fenster = maus.is_some_and(|m| gesamt.contains(m));

    if !zieht_audio || !(maus_im_fenster || vp_hover) {
        return;
    }

    let hat_sample = e.sample.is_some();
    // Klarer Signal-Orange-Rahmen um das gesamte Sampler-Fenster
    p.rect_stroke(gesamt.shrink(1.0), theme::ecke_m(), theme::strich_stark(ppp, theme::akzent()), StrokeKind::Inside);

    if hat_sample || e.modus == SamplerModus::Recorder {
        p.rect_filled(anzeige_r, theme::ecke_m(), theme::SCHLEIER);
        ablage_zonen(ui, orig_r, opt_r, id.with("ueber"), u, maus, zieh_leiste.as_deref(), false, hat_sample);
    }

    // Deutlicher Hinweis-Banner, auch wenn der Zeiger über Kopfzeile oder Synthese-Deck schwebt
    let ziel_titel = if hat_sample { "Sample ersetzen" } else { "Sample laden" };
    let art = if maus.is_some_and(|m| opt_r.contains(m)) { ImportArt::Optimiert } else { ImportArt::Original };
    let art_txt = match art {
        ImportArt::Original => "Original",
        ImportArt::Optimiert => "Optimiert",
    };
    let datei = zieh_audio_name(zieh_leiste.as_deref(), zieh_clip.as_ref());
    let banner_txt = match datei {
        Some(n) => format!("{ziel_titel} ({art_txt}) · {n}"),
        None => format!("{ziel_titel} ({art_txt})"),
    };
    let tb = widgets::textbreite(ui, &banner_txt, theme::schrift_semibold(theme::FS_TEXT));
    let br = Rect::from_center_size(
        pos2(gesamt.center().x, gesamt.top() + KOPF_LEISTE_H * 0.5),
        vec2((tb + 28.0).min(gesamt.width() - 24.0), theme::H_S + 2.0),
    );
    p.rect_filled(br, theme::ecke_m(), theme::head());
    p.rect_stroke(br, theme::ecke_m(), theme::strich_stark(ppp, theme::akzent()), StrokeKind::Inside);
    widgets::text_gekuerzt(&p, br.shrink2(vec2(theme::abstand::M, 0.0)), Align2::CENTER_CENTER, &banner_txt, theme::schrift_semibold(theme::FS_TEXT), theme::akzent());

    if maus_im_fenster
        && crate::spuren::losgelassen(&ctx)
        && let Some(gut) = zieh_leiste.as_deref()
    {
        zieh_audio_ausfuehren(&ctx, u.plugin_id, gut, art);
    }
}

/// Vollflächige Sample-Ablage für die Inline-Karte des `OSYNTH Sampler` im Geräte-Bereich
/// (`geraete.rs`): akzeptiert Drops überall auf der Karte, zeigt ein klares „Sample ersetzen“-
/// Overlay und konsumiert den Drop, ohne dass eine neue Spur angelegt wird.
pub fn kurz_ablage_pruefen(ui: &mut Ui, karte_r: Rect, plugin_id: &str, hat_sample: bool) {
    let ctx = ui.ctx().clone();
    let sichtbar = karte_r.intersect(ui.clip_rect());
    if !sichtbar.is_positive() {
        return;
    }
    ablage_eintragen(&ctx, plugin_id, sichtbar, Rect::NOTHING, sichtbar);

    let kontext = kontext_lesen(&ctx);
    let zieh_leiste = zieh_audio_payload(&ctx);
    let zieh_clip = clip_ziehen_lesen(&ctx);
    let maus = ctx.pointer_latest_pos().or(kontext.dnd_pos);
    let dnd_ueber = kontext.dnd_pos.is_some_and(|pos| sichtbar.contains(pos));
    let zieht_audio = zieh_leiste.is_some() || zieh_clip.is_some() || dnd_ueber;
    if !zieht_audio {
        return;
    }
    let Some(m) = maus else { return };
    if !sichtbar.contains(m) {
        return;
    }
    // Liegt ein schwebendes Sampler-Popout-Fenster darüber, hat das Popout Vorrang
    if ctx.layer_id_at(m).is_some_and(|l| l != ui.layer_id()) {
        return;
    }

    let p = ui.painter();
    let ppp = p.pixels_per_point();
    p.rect_filled(karte_r, theme::ecke_m(), theme::SCHLEIER);
    p.rect_stroke(karte_r, theme::ecke_m(), theme::strich_stark(ppp, theme::akzent()), StrokeKind::Inside);

    let titel = if hat_sample { "Sample ersetzen" } else { "Sample laden" };
    let unter = zieh_audio_name(zieh_leiste.as_deref(), zieh_clip.as_ref()).unwrap_or_else(|| "Hier loslassen".into());
    let schild_b = (karte_r.width() - 24.0).clamp(140.0, 260.0);
    let schild_h = 48.0f32.min((karte_r.height() - 16.0).max(32.0));
    let schild = Rect::from_center_size(karte_r.center(), vec2(schild_b, schild_h));
    p.rect_filled(schild, theme::ecke_m(), theme::head());
    p.rect_stroke(schild, theme::ecke_m(), theme::strich_stark(ppp, theme::akzent()), StrokeKind::Inside);
    p.text(
        pos2(schild.center().x, schild.center().y - 8.0),
        Align2::CENTER_CENTER,
        titel,
        theme::schrift_semibold(theme::FS_BASIS),
        theme::akzent(),
    );
    widgets::text_gekuerzt(
        p,
        Rect::from_center_size(pos2(schild.center().x, schild.center().y + 10.0), vec2(schild.width() - 16.0, 16.0)),
        Align2::CENTER_CENTER,
        &unter,
        theme::schrift(theme::FS_NEBEN),
        theme::t_hi(),
    );

    if crate::spuren::losgelassen(&ctx)
        && let Some(gut) = zieh_leiste.as_deref()
    {
        zieh_audio_ausfuehren(&ctx, plugin_id, gut, ImportArt::Original);
    }
}

#[allow(clippy::too_many_arguments)]
fn ablage_zonen(
    ui: &mut Ui,
    orig_r: Rect,
    opt_r: Rect,
    id: Id,
    u: &Umfeld,
    maus: Option<Pos2>,
    zieh_leiste: Option<&Ziehgut>,
    klickbar: bool,
    hat_sample: bool,
) {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let ppp = ui.pixels_per_point();

    let zonen = [
        (
            orig_r,
            ImportArt::Original,
            "Original",
            "Original-Stimmung, -Lautstärke, -Länge und -Loop beibehalten",
            "orig",
        ),
        (
            opt_r,
            ImportArt::Optimiert,
            "Optimiert",
            "Stimmung erkennen, Pegel optimieren, Stille kürzen & Loop suchen",
            "opt",
        ),
    ];

    for (r, art, titel, unter, salt) in zonen {
        let resp = ui.interact(r, id.with(salt), if klickbar { Sense::click() } else { Sense::hover() });
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &format!("Sample laden ({titel})")));
        let ueber = maus.is_some_and(|m| r.contains(m)) || resp.hovered();
        let bg = if ueber {
            theme::mischen(theme::panel(), theme::akzent(), 0.12)
        } else {
            theme::panel()
        };
        p.rect_filled(r, theme::ecke_m(), bg);
        let rand = if ueber { theme::strich_stark(ppp, theme::akzent()) } else { theme::strich(ppp, theme::fenster_rand()) };
        p.rect_stroke(r, theme::ecke_m(), rand, StrokeKind::Inside);

        let cy = r.center().y;
        p.text(
            pos2(r.center().x, cy - 18.0),
            Align2::CENTER_CENTER,
            titel,
            theme::schrift_semibold(theme::FS_TITEL),
            if ueber { theme::akzent() } else { theme::t_hi() },
        );
        widgets::text_gekuerzt(
            &p,
            Rect::from_center_size(pos2(r.center().x, cy + 4.0), vec2(r.width() - theme::abstand::XL, 18.0)),
            Align2::CENTER_CENTER,
            unter,
            theme::schrift(theme::FS_NEBEN),
            theme::t_2(),
        );
        let aktion_txt = if zieh_leiste.is_some() {
            if hat_sample { "Loslassen zum Ersetzen" } else { "Loslassen zum Laden" }
        } else {
            "Audiodatei ablegen oder klicken"
        };
        p.text(
            pos2(r.center().x, cy + 24.0),
            Align2::CENTER_CENTER,
            aktion_txt,
            theme::schrift(theme::FS_KLEIN),
            if ueber { theme::akzent() } else { theme::t_3() },
        );

        if klickbar && resp.clicked() {
            aktion_melden(&ctx, SamplerAktion::Dateidialog { plugin_id: u.plugin_id.to_string(), art });
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn wellenform_zeichnen(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    e: &mut SamplerEinstellung,
    u: &Umfeld,
    stand: &mut FensterStand,
    uebersicht: Option<&StereoUebersicht>,
    kontext: &SamplerKontext,
) {
    let ctx = ui.ctx().clone();
    let ppp = ui.pixels_per_point();
    let innen = rect.shrink(1.0);
    let lineal_r = Rect::from_min_size(innen.min, vec2(innen.width(), LINEAL_H));
    let welle_r = Rect::from_min_max(pos2(innen.left(), lineal_r.bottom()), innen.max);

    stand.zoom = stand.zoom.clamp(1.0, 64.0);
    let spanne = 1.0 / stand.zoom;
    stand.ansicht_start = stand.ansicht_start.clamp(0.0, (1.0 - spanne).max(0.0));
    let v0 = stand.ansicht_start;
    let v1 = (v0 + spanne).min(1.0);

    let x_von = |t: f64| -> f32 { welle_r.left() + ((t - v0) / (v1 - v0).max(1e-9)) as f32 * welle_r.width() };
    let t_von = |x: f32| -> f64 { (v0 + ((x - welle_r.left()) / welle_r.width().max(1.0)) as f64 * (v1 - v0)).clamp(0.0, 1.0) };

    let dauer_s = uebersicht
        .map(StereoUebersicht::dauer_s)
        .filter(|d| *d > 0.0)
        .unwrap_or_else(|| e.sample_frames as f64 / e.sample_rate.max(1) as f64);

    // Interaktion (Zoomen, Verschieben, Marker ziehen, Slices bearbeiten)
    let resp = ui.interact(welle_r, id.with("flaeche"), Sense::click_and_drag());
    if resp.hovered() {
        let scroll = ctx.input(|i| i.smooth_scroll_delta);
        let mods = ctx.input(|i| i.modifiers);
        if scroll.y.abs() > 0.1 {
            if mods.shift {
                stand.ansicht_start = (stand.ansicht_start - (scroll.y as f64 * 0.001) / stand.zoom).clamp(0.0, (1.0 - spanne).max(0.0));
            } else {
                let anker = ctx.pointer_latest_pos().map( |m| t_von(m.x)).unwrap_or((v0 + v1) * 0.5);
                let faktor = if scroll.y > 0.0 { 1.18 } else { 1.0 / 1.18 };
                let neu_zoom = (stand.zoom * faktor).clamp(1.0, 64.0);
                let rel = (anker - v0) / (v1 - v0).max(1e-9);
                let neu_spanne = 1.0 / neu_zoom;
                stand.zoom = neu_zoom;
                stand.ansicht_start = (anker - rel * neu_spanne).clamp(0.0, (1.0 - neu_spanne).max(0.0));
            }
        }
        if scroll.x.abs() > 0.1 {
            stand.ansicht_start = (stand.ansicht_start - (scroll.x as f64 * 0.001) / stand.zoom).clamp(0.0, (1.0 - 1.0 / stand.zoom).max(0.0));
        }
    }

    let snap_t = |t: f64| -> f64 {
        let t = t.clamp(0.0, 1.0);
        match e.snap {
            SnapModus::Aus => t,
            SnapModus::Raster => {
                if dauer_s > 0.0 {
                    let bpm = e.quell_tempo.unwrap_or(kontext.tempo_bpm).max(20.0);
                    let schritt = (60.0 / bpm / 4.0) / dauer_s;
                    if schritt > 1e-4 { (t / schritt).round() * schritt } else { t }
                } else {
                    t
                }
            }
            SnapModus::Transiente | SnapModus::Alle => {
                if let Some(&naechster) = e.slices.iter().min_by(|a, b| ((**a - t).abs()).total_cmp(&(**b - t).abs()))
                    && (naechster - t).abs() < 0.025 / stand.zoom
                {
                    return naechster;
                }
                t
            }
            SnapModus::Nulldurchgang => t,
        }
    };

    // Marker-Treffer und Ziehen
    let sx = x_von(e.start);
    let ex = x_von(e.ende);
    let fix_x = x_von((e.start + e.fade_in).min(e.ende));
    let fox_x = x_von((e.ende - e.fade_out).max(e.start));
    let loop_aktiv = e.modus == SamplerModus::Classic && e.loop_modus != LoopModus::Aus;
    let lsx = x_von(e.loop_start);
    let lex = x_von(e.loop_ende);

    let griff_bei = |pos: Pos2| -> Option<WellenZieh> {
        let oben = pos.y <= welle_r.top() + 20.0;
        let unten = pos.y >= welle_r.bottom() - 20.0;
        if oben {
            if (pos.x - fix_x).abs() <= 7.0 && e.fade_in > 0.002 {
                return Some(WellenZieh::FadeIn);
            }
            if (pos.x - fox_x).abs() <= 7.0 && e.fade_out > 0.002 {
                return Some(WellenZieh::FadeOut);
            }
            if (pos.x - sx).abs() <= 8.0 {
                return Some(WellenZieh::Start);
            }
            if (pos.x - ex).abs() <= 8.0 {
                return Some(WellenZieh::Ende);
            }
        }
        if loop_aktiv && unten {
            if (pos.x - lsx).abs() <= 8.0 {
                return Some(WellenZieh::LoopStart);
            }
            if (pos.x - lex).abs() <= 8.0 {
                return Some(WellenZieh::LoopEnde);
            }
        }
        if e.modus == SamplerModus::Slice {
            for (i, &st) in e.slices.iter().enumerate() {
                if (pos.x - x_von(st)).abs() <= 6.0 {
                    return Some(WellenZieh::Slice(i));
                }
            }
        }
        if (pos.x - sx).abs() <= 5.0 {
            return Some(WellenZieh::Start);
        }
        if (pos.x - ex).abs() <= 5.0 {
            return Some(WellenZieh::Ende);
        }
        if loop_aktiv {
            if (pos.x - lsx).abs() <= 5.0 {
                return Some(WellenZieh::LoopStart);
            }
            if (pos.x - lex).abs() <= 5.0 {
                return Some(WellenZieh::LoopEnde);
            }
        }
        None
    };

    if resp.hovered() && stand.wellen_zieh.is_none() && let Some(pos) = ctx.pointer_latest_pos() {
        if griff_bei(pos).is_some() {
            ctx.set_cursor_icon(CursorIcon::ResizeHorizontal);
        }
    }

    if resp.drag_started() && let Some(pos) = resp.interact_pointer_pos() {
        if let Some(g) = griff_bei(pos) {
            stand.wellen_zieh = Some(g);
        } else if stand.zoom > 1.001 {
            stand.wellen_zieh = Some(WellenZieh::Pan);
            stand.pan_start_x = pos.x;
            stand.pan_start_pos = stand.ansicht_start;
        }
    }

    let start_roh = if e.start.is_finite() { e.start.clamp(0.0, 1.0) } else { 0.0 };
    let ende_roh = if e.ende.is_finite() { e.ende.clamp(0.0, 1.0) } else { 1.0 };
    let (s0, s1) = if start_roh <= ende_roh { (start_roh, ende_roh) } else { (ende_roh, start_roh) };

    if resp.dragged() && let (Some(g), Some(pos)) = (stand.wellen_zieh, ctx.pointer_latest_pos()) {
        ctx.set_cursor_icon(if g == WellenZieh::Pan { CursorIcon::Grabbing } else { CursorIcon::ResizeHorizontal });
        let t = snap_t(t_von(pos.x));
        match g {
            WellenZieh::Start => {
                let alt = e.start;
                e.start = t.min((s1 - 0.002).max(0.0));
                bedient(&ctx, &resp, u.plugin_id, sampler_param::START, alt, e.start);
            }
            WellenZieh::Ende => {
                let alt = e.ende;
                e.ende = t.max((s0 + 0.002).min(1.0));
                bedient(&ctx, &resp, u.plugin_id, sampler_param::ENDE, alt, e.ende);
            }
            WellenZieh::FadeIn => {
                let alt = e.fade_in;
                e.fade_in = (t - s0).clamp(0.0, (s1 - s0).clamp(0.0, 0.5));
                bedient(&ctx, &resp, u.plugin_id, sampler_param::FADE_IN, alt * 2.0, e.fade_in * 2.0);
            }
            WellenZieh::FadeOut => {
                let alt = e.fade_out;
                e.fade_out = (s1 - t).clamp(0.0, (s1 - s0).clamp(0.0, 0.5));
                bedient(&ctx, &resp, u.plugin_id, sampler_param::FADE_OUT, alt * 2.0, e.fade_out * 2.0);
            }
            WellenZieh::LoopStart => {
                let alt = e.loop_start;
                let le = if e.loop_ende.is_finite() { e.loop_ende.clamp(s0, s1) } else { s1 };
                e.loop_start = t.clamp(s0, (le - 0.002).max(s0));
                bedient(&ctx, &resp, u.plugin_id, sampler_param::LOOP_START, alt, e.loop_start);
            }
            WellenZieh::LoopEnde => {
                let alt = e.loop_ende;
                let ls = if e.loop_start.is_finite() { e.loop_start.clamp(s0, s1) } else { s0 };
                e.loop_ende = t.clamp((ls + 0.002).min(s1), s1);
                bedient(&ctx, &resp, u.plugin_id, sampler_param::LOOP_ENDE, alt, e.loop_ende);
            }
            WellenZieh::Slice(idx) => {
                if let Some(slot) = e.slices.get_mut(idx) {
                    *slot = t.clamp(s0, s1);
                    e.slices.sort_by(|a, b| a.total_cmp(b));
                    e.slice_art = SliceArt::Manuell;
                }
            }
            WellenZieh::Pan => {
                let dx = (pos.x - stand.pan_start_x) as f64 / welle_r.width().max(1.0) as f64;
                stand.ansicht_start = (stand.pan_start_pos - dx * (v1 - v0)).clamp(0.0, (1.0 - spanne).max(0.0));
            }
        }
    }
    if resp.drag_stopped() {
        stand.wellen_zieh = None;
    }

    // Slice-Modus: Doppelklick fügt manuellen Slice ein, Rechtsklick entfernt Slice, Klick auf Slice-Badge hört vor
    if e.modus == SamplerModus::Slice {
        if resp.double_clicked() && let Some(pos) = resp.interact_pointer_pos() {
            let t = t_von(pos.x).clamp(s0, s1);
            if !e.slices.iter().any(|&s| (s - t).abs() < 0.004) {
                e.slices.push(t);
                e.slices.sort_by(|a, b| a.total_cmp(b));
                e.slice_art = SliceArt::Manuell;
            }
        }
        if resp.secondary_clicked() && let Some(pos) = resp.interact_pointer_pos() {
            if let Some((idx, _)) = e.slices.iter().enumerate().find(|(_, s)| (x_von(**s) - pos.x).abs() <= 8.0) {
                e.slices.remove(idx);
                e.slice_art = SliceArt::Manuell;
            }
        }
    }

    // --- Zeichnen ---
    let p_lin = ui.painter().with_clip_rect(lineal_r);
    p_lin.rect_filled(lineal_r, 0.0, theme::head());
    widgets::linie_h(&p_lin, lineal_r.left(), lineal_r.right(), lineal_r.bottom() - widgets::linienbreite(ppp) * 0.5, theme::line());
    if dauer_s > 0.0 {
        let sicht_s = dauer_s * (v1 - v0);
        let schritt = if sicht_s > 16.0 {
            4.0
        } else if sicht_s > 6.0 {
            1.0
        } else if sicht_s > 2.0 {
            0.5
        } else if sicht_s > 0.6 {
            0.1
        } else {
            0.05
        };
        let t0_s = dauer_s * v0;
        let t1_s = dauer_s * v1;
        let mut s = (t0_s / schritt).ceil() * schritt;
        while s < t1_s {
            let x = theme::snap(x_von(s / dauer_s), ppp);
            p_lin.line_segment([pos2(x, lineal_r.bottom() - 5.0), pos2(x, lineal_r.bottom())], theme::strich(ppp, theme::t_3()));
            let label = if schritt < 0.5 { format!("{} ms", (s * 1000.0).round() as i64) } else { format!("{} s", theme::zahl(s, 1)) };
            p_lin.text(pos2(x + 3.0, lineal_r.center().y), Align2::LEFT_CENTER, label, theme::schrift(theme::FS_MIKRO), theme::t_3());
            s += schritt;
        }
    }

    let p = ui.painter().with_clip_rect(welle_r);

    // Loop-Bereich im Hintergrund
    if loop_aktiv {
        let lr = Rect::from_min_max(pos2(x_von(e.loop_start), welle_r.top()), pos2(x_von(e.loop_ende), welle_r.bottom()));
        p.rect_filled(lr, 0.0, theme::sampler_loop_bg());
    }

    // Stereo- oder Mono-Wellenform (alle Balken in ein einziges Mesh gebündelt statt bis zu 4.096 LineSegment-Shapes)
    if let Some(u_wf) = uebersicht {
        let spalten = (welle_r.width() as usize).clamp(1, 2048);
        let stereo = u_wf.stereo;
        let kanaele = if stereo { 2 } else { 1 };
        let kh = welle_r.height() / kanaele as f32;
        let halb_b = theme::linie(ppp) * 0.5;
        let farbe_aktiv = theme::sampler_welle();
        let farbe_aus = theme::sampler_welle_aus();
        let mut mesh = egui::Mesh::default();
        mesh.reserve_vertices(kanaele * spalten * 4);
        mesh.reserve_triangles(kanaele * spalten * 2);
        for k in 0..kanaele {
            let cy = welle_r.top() + (k as f32 + 0.5) * kh;
            let amp = (kh * 0.44 * stand.v_zoom).min(kh * 0.48);
            widgets::linie_h(&p, welle_r.left(), welle_r.right(), cy, theme::hair());
            for px in 0..spalten {
                let ta = v0 + (px as f64 / spalten as f64) * (v1 - v0);
                let tb = v0 + ((px + 1) as f64 / spalten as f64) * (v1 - v0);
                let (lo, hi) = u_wf.min_max_bereich(k, ta, tb);
                let aktiv_b = tb >= e.start && ta <= e.ende;
                let farbe = if !u.umgangen && aktiv_b { farbe_aktiv } else { farbe_aus };
                let x = welle_r.left() + px as f32 + 0.5;
                let y0 = (cy - hi * amp).clamp(welle_r.top(), welle_r.bottom());
                let y1 = (cy - lo * amp).clamp(welle_r.top(), welle_r.bottom()).max(y0 + 1.0);
                let v = mesh.vertices.len() as u32;
                mesh.colored_vertex(pos2(x - halb_b, y0), farbe);
                mesh.colored_vertex(pos2(x + halb_b, y0), farbe);
                mesh.colored_vertex(pos2(x + halb_b, y1), farbe);
                mesh.colored_vertex(pos2(x - halb_b, y1), farbe);
                mesh.add_triangle(v, v + 1, v + 2);
                mesh.add_triangle(v, v + 2, v + 3);
            }
        }
        if !mesh.vertices.is_empty() {
            p.add(egui::Shape::mesh(mesh));
        }
        if stereo {
            widgets::linie_h(&p, welle_r.left(), welle_r.right(), welle_r.center().y, theme::line());
        }
    } else {
        p.text(welle_r.center(), Align2::CENTER_CENTER, "Wellenform wird geladen …", theme::schrift(theme::FS_NEBEN), theme::t_3());
    }

    // Abgedunkelte Bereiche außerhalb Start–Ende
    let sx = x_von(e.start);
    let ex = x_von(e.ende);
    if sx > welle_r.left() {
        p.rect_filled(Rect::from_min_max(welle_r.min, pos2(sx.min(welle_r.right()), welle_r.bottom())), 0.0, theme::SAMPLER_FADE_BG);
    }
    if ex < welle_r.right() {
        p.rect_filled(Rect::from_min_max(pos2(ex.max(welle_r.left()), welle_r.top()), welle_r.max), 0.0, theme::SAMPLER_FADE_BG);
    }

    // Fade-In / Fade-Out Linien
    if e.fade_in > 0.001 {
        let fx = x_von((e.start + e.fade_in).min(e.ende));
        p.line_segment([pos2(sx, welle_r.bottom()), pos2(fx, welle_r.top())], theme::strich(ppp, theme::t_2()));
        p.circle_filled(pos2(fx, welle_r.top() + 5.0), 3.5, theme::t_hi());
    }
    if e.fade_out > 0.001 {
        let fx = x_von((e.ende - e.fade_out).max(e.start));
        p.line_segment([pos2(fx, welle_r.top()), pos2(ex, welle_r.bottom())], theme::strich(ppp, theme::t_2()));
        p.circle_filled(pos2(fx, welle_r.top() + 5.0), 3.5, theme::t_hi());
    }

    // Slice-Marker & klickbare Noten-Marken zum Vorhören (unterhalb der S/E-Flaggen, ohne Überlappung)
    if e.modus == SamplerModus::Slice {
        for (i, &st) in e.slices.iter().enumerate() {
            let x = theme::snap(x_von(st), ppp);
            if x < welle_r.left() - 2.0 || x > welle_r.right() + 2.0 {
                continue;
            }
            p.line_segment([pos2(x, welle_r.top()), pos2(x, welle_r.bottom())], theme::strich(ppp, theme::sampler_slice()));
            let note = e.slice_start_taste.saturating_add(i as u8).min(127);
            let badge = Rect::from_min_size(pos2(x + 2.0, welle_r.top() + 18.0), vec2(28.0, 14.0));
            if badge.right() < welle_r.right() {
                let br = ui.interact(badge, id.with(("slice-note", i)), Sense::click());
                p.rect_filled(badge, theme::ecke_s(), if br.hovered() { theme::akzent() } else { theme::ctl_hi() });
                p.text(
                    badge.center(),
                    Align2::CENTER_CENTER,
                    notenname(note),
                    theme::schrift_medium(theme::FS_MIKRO),
                    if br.hovered() { theme::akzent_text() } else { theme::t_hi() },
                );
                if br.clicked() {
                    aktion_melden(&ctx, SamplerAktion::Vorhoeren { plugin_id: u.plugin_id.to_string(), note });
                }
            }
        }
    }

    // Loop-Marker (unten, grün)
    if loop_aktiv {
        let ls = theme::snap(x_von(e.loop_start), ppp);
        let le = theme::snap(x_von(e.loop_ende), ppp);
        p.line_segment([pos2(ls, welle_r.top()), pos2(ls, welle_r.bottom())], theme::strich_stark(ppp, theme::green()));
        p.line_segment([pos2(le, welle_r.top()), pos2(le, welle_r.bottom())], theme::strich_stark(ppp, theme::green()));
        // Crossfade-Markierung
        if e.loop_xfade > 0.002 {
            let xw = ((le - ls) * e.loop_xfade as f32).min(48.0);
            p.line_segment([pos2(le - xw, welle_r.top() + 2.0), pos2(le, welle_r.bottom() - 2.0)], theme::strich(ppp, theme::deckend(theme::green(), 0.7)));
        }
        let flag_ls = Rect::from_min_size(pos2(ls, welle_r.bottom() - 16.0), vec2(18.0, 14.0));
        let flag_le = Rect::from_min_size(pos2(le - 18.0, welle_r.bottom() - 16.0), vec2(18.0, 14.0));
        p.rect_filled(flag_ls, theme::ecke_s(), theme::green());
        p.rect_filled(flag_le, theme::ecke_s(), theme::green());
        p.text(flag_ls.center(), Align2::CENTER_CENTER, "LS", theme::schrift_bold(theme::FS_MIKRO), theme::akzent_text());
        p.text(flag_le.center(), Align2::CENTER_CENTER, "LE", theme::schrift_bold(theme::FS_MIKRO), theme::akzent_text());
    }

    // Start- & Ende-Marker (oben, Bernstein)
    let sx_s = theme::snap(sx, ppp);
    let ex_s = theme::snap(ex, ppp);
    p.line_segment([pos2(sx_s, welle_r.top()), pos2(sx_s, welle_r.bottom())], theme::strich_stark(ppp, theme::akzent()));
    p.line_segment([pos2(ex_s, welle_r.top()), pos2(ex_s, welle_r.bottom())], theme::strich_stark(ppp, theme::akzent()));
    let flag_s = Rect::from_min_size(pos2(sx_s, welle_r.top() + theme::abstand::XXS), vec2(14.0, 14.0));
    let flag_e = Rect::from_min_size(pos2(ex_s - 14.0, welle_r.top() + theme::abstand::XXS), vec2(14.0, 14.0));
    p.rect_filled(flag_s, theme::ecke_s(), theme::akzent());
    p.rect_filled(flag_e, theme::ecke_s(), theme::akzent());
    p.text(flag_s.center(), Align2::CENTER_CENTER, "S", theme::schrift_bold(theme::FS_MIKRO), theme::akzent_text());
    p.text(flag_e.center(), Align2::CENTER_CENTER, "E", theme::schrift_bold(theme::FS_MIKRO), theme::akzent_text());

    // Live-Abspielköpfe aktiver Stimmen
    let mut stimmen_aktiv = 0u32;
    if let Some(g) = u.geteilt {
        let sa = &g.anzeige.sampler;
        stimmen_aktiv = sa.stimmen_aktiv.load(Ordering::Relaxed);
        for kopf in &sa.abspielkoepfe {
            let pos = kopf.lesen() as f64;
            if (0.0..=1.0).contains(&pos) && pos >= v0 && pos <= v1 {
                let x = theme::snap(x_von(pos), ppp);
                p.line_segment([pos2(x, welle_r.top()), pos2(x, welle_r.bottom())], theme::strich_stark(ppp, theme::t_hi()));
            }
        }
    }

    // Status-Info unten rechts (Dauer, Rate, Stimmen)
    let mut teile = Vec::new();
    if dauer_s > 0.0 {
        teile.push(format!("{} s", theme::zahl(dauer_s, 2)));
    }
    if e.sample_rate > 0 {
        teile.push(format!("{} kHz", theme::zahl(e.sample_rate as f64 / 1000.0, 1)));
    }
    if let Some(bpm) = e.quell_tempo {
        teile.push(format!("{} BPM", theme::zahl(bpm, 1)));
    }
    if stimmen_aktiv > 0 {
        teile.push(format!("{stimmen_aktiv} St."));
    }
    if !teile.is_empty() {
        let info = teile.join(" · ");
        let tw = widgets::textbreite(ui, &info, theme::schrift(theme::FS_MIKRO)) + theme::abstand::M;
        let ir = Rect::from_min_size(pos2(welle_r.right() - tw - theme::abstand::XS, welle_r.bottom() - 18.0), vec2(tw, 15.0));
        p.rect_filled(ir, theme::ecke_s(), theme::deckend(theme::head(), 0.88));
        p.text(ir.center(), Align2::CENTER_CENTER, info, theme::schrift(theme::FS_MIKRO), theme::t_2());
    }

    // Zoom-Bildlaufleiste ganz unten, falls hineingezoomt
    if stand.zoom > 1.01 {
        let bahn = Rect::from_min_max(pos2(welle_r.left() + theme::abstand::XS, welle_r.bottom() - 5.0), pos2(welle_r.right() - theme::abstand::XS, welle_r.bottom() - 1.0));
        let gx0 = bahn.left() + (v0 as f32) * bahn.width();
        let gx1 = bahn.left() + (v1 as f32) * bahn.width();
        p.rect_filled(Rect::from_x_y_ranges(gx0..=gx1.max(gx0 + 18.0), bahn.y_range()), theme::ecke_s(), theme::bildlauf_griff());
    }
}

// ---------------------------------------------------------------------------
// 2b. Recorder-Ansicht (mit OSY-74 Eingangs-Disziplin)
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn recorder_bereich(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    e: &mut SamplerEinstellung,
    u: &Umfeld,
    stand: &FensterStand,
    kontext: &SamplerKontext,
) {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let ppp = ui.pixels_per_point();
    p.rect_filled(rect, theme::ecke_m(), theme::well());
    p.rect_stroke(rect, theme::ecke_m(), theme::strich(ppp, theme::line()), StrokeKind::Inside);

    let (rec_zustand, rec_frames) = u
        .geteilt
        .map(|g| {
            (
                g.anzeige.sampler.rec_zustand.load(Ordering::Relaxed),
                g.anzeige.sampler.rec_frames.load(Ordering::Relaxed),
            )
        })
        .unwrap_or((0, 0));
    let laeuft = rec_zustand > 0;
    let mithoeren = mithoeren_aktiv(&ctx, u.plugin_id);

    let innen = rect.shrink(theme::abstand::XL);
    let mut y = innen.top();

    // Zeile 1: Aufnahme-Knopf, Status, Mithören, Eingang, Start-Art
    let zeile1_h = theme::H_L;
    let mut x = innen.left();

    // Aufnahme Start/Stopp
    let rec_r = Rect::from_min_size(pos2(x, y), vec2(128.0, zeile1_h));
    let rec_resp = ui.interact(rec_r, id.with("rec-go"), Sense::click());
    let rec_label = match rec_zustand {
        0 => "Aufnehmen",
        1 => "Abbrechen",
        _ => "Stopp",
    };
    rec_resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, laeuft, "Recorder Aufnahme"));
    let rz = theme::Zustand::von(&rec_resp).an(laeuft);
    let rec_bg = if laeuft {
        theme::farbe_im_zustand(theme::red(), rz)
    } else {
        theme::knopf_farben(theme::Knopf::Normal, rz).0.unwrap_or(theme::ctl())
    };
    p.rect_filled(rec_r, theme::ecke_m(), rec_bg);
    p.circle_filled(pos2(rec_r.left() + theme::abstand::L, rec_r.center().y), 4.5, if laeuft { theme::WEISS } else { theme::red() });
    p.text(
        pos2(rec_r.left() + theme::abstand::XXL, rec_r.center().y),
        Align2::LEFT_CENTER,
        rec_label,
        theme::schrift_semibold(theme::FS_TEXT),
        if laeuft { theme::WEISS } else { theme::t_hi() },
    );
    if rec_resp.clicked() {
        if laeuft {
            aktion_melden(&ctx, SamplerAktion::AufnahmeStop { plugin_id: u.plugin_id.to_string() });
        } else {
            aktion_melden(&ctx, SamplerAktion::AufnahmeStart { plugin_id: u.plugin_id.to_string() });
        }
    }
    x = rec_r.right() + theme::abstand::M;

    // Mithören-Schalter (OSY-74: nur aktiv, wenn explizit eingeschaltet)
    let mit_r = Rect::from_min_size(pos2(x, y + (zeile1_h - FELD_H) * 0.5), vec2(86.0, FELD_H));
    let mit_resp = ui.interact(mit_r, id.with("mithoeren"), Sense::click());
    mit_resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, mithoeren, "Eingang mithören"));
    let mz = theme::Zustand::von(&mit_resp).an(mithoeren);
    let mit_bg = if mithoeren {
        theme::farbe_im_zustand(theme::mithoeren_an(), mz)
    } else {
        theme::knopf_farben(theme::Knopf::Normal, mz).0.unwrap_or(theme::ctl())
    };
    p.rect_filled(mit_r, theme::ecke_m(), mit_bg);
    p.text(
        mit_r.center(),
        Align2::CENTER_CENTER,
        "Mithören",
        theme::schrift_medium(theme::FS_NEBEN),
        if mithoeren { theme::WEISS } else if mz.hover { theme::t_hi() } else { theme::t_2() },
    );
    if mit_resp.clicked() {
        let neu = !mithoeren;
        mithoeren_setzen(&ctx, u.plugin_id, neu);
        aktion_melden(&ctx, SamplerAktion::Mithoeren { plugin_id: u.plugin_id.to_string(), an: neu });
    }
    mit_resp.on_hover_text("Öffnet den gewählten Audio-Eingang nur solange aktiv (OSY-74).");
    x = mit_r.right() + theme::abstand::L;

    // Eingang wählen
    let ein_namen: Vec<&str> = kontext.eingaenge.iter().map(|i| i.name.as_str()).collect();
    let ein_akt = kontext
        .eingaenge
        .iter()
        .position(|i| i.erster == e.rec_eingang_erster && i.stereo == e.rec_eingang_stereo)
        .unwrap_or(0);
    let ein_r = Rect::from_min_size(pos2(x, y + (zeile1_h - FELD_H) * 0.5), vec2(188.0, FELD_H));
    if let Some(w) = bedien::auswahl(ui, ein_r, id.with("eingang"), "Audio-Eingang", &ein_namen, ein_akt)
        && let Some(wahl) = kontext.eingaenge.get(w)
    {
        e.rec_eingang_erster = wahl.erster;
        e.rec_eingang_stereo = wahl.stereo;
    }
    x = ein_r.right() + theme::abstand::M;

    // Start-Modus: Sofort | Ab Schwellwert
    let start_r = Rect::from_min_size(pos2(x, y + (zeile1_h - FELD_H) * 0.5), vec2(156.0, FELD_H));
    if let Some(w) = bedien::umschalter(ui, start_r, id.with("rec-start"), "Start", &AufnahmeStart::NAMEN, e.rec_start as usize) {
        e.rec_start = AufnahmeStart::aus_index(w);
    }

    let schwelle_db = if e.rec_schwelle_db.is_finite() { e.rec_schwelle_db.clamp(-60.0, 0.0) } else { -30.0 };
    // Status-Text rechts
    let status_txt = match rec_zustand {
        0 => "Bereit · Eingang geschlossen".to_string(),
        1 => format!("Wartet auf Pegel über {} dB …", theme::zahl(schwelle_db, 0)),
        _ => format!("Aufnahme läuft · {} s", theme::zahl(rec_frames as f64 / e.sample_rate.max(1) as f64, 2)),
    };
    let status_farbe = match rec_zustand {
        0 => theme::t_3(),
        1 => theme::amber(),
        _ => theme::red(),
    };
    if start_r.right() + 90.0 < innen.right() {
        p.text(pos2(innen.right(), y + zeile1_h * 0.5), Align2::RIGHT_CENTER, status_txt, theme::schrift_medium(theme::FS_TEXT), status_farbe);
    }

    // Zeile 2: Skala + Stereo-Eingangspegel mit ziehbarer Schwellwert-Linie
    y += zeile1_h + theme::abstand::L;
    let skala_r = Rect::from_min_size(pos2(innen.left(), y), vec2(innen.width(), 16.0));
    let meter_h = 44.0;
    let meter_r = Rect::from_min_size(pos2(innen.left(), skala_r.bottom() + theme::abstand::XXS), vec2(innen.width(), meter_h));
    p.rect_filled(meter_r, theme::ecke_m(), theme::panel());
    p.rect_stroke(meter_r, theme::ecke_m(), theme::strich(ppp, theme::hair()), StrokeKind::Inside);

    let db_zu_x = |db: f64| -> f32 {
        let t = ((db + 60.0) / 60.0).clamp(0.0, 1.0) as f32;
        meter_r.left() + theme::abstand::M + t * (meter_r.width() - 2.0 * theme::abstand::M)
    };
    let x_zu_db = |px: f32| -> f64 {
        let t = ((px - (meter_r.left() + theme::abstand::M)) / (meter_r.width() - 2.0 * theme::abstand::M).max(1.0)).clamp(0.0, 1.0);
        -60.0 + t as f64 * 60.0
    };

    for db in [-60.0, -48.0, -36.0, -24.0, -12.0, -6.0, 0.0] {
        let tx = db_zu_x(db);
        p.text(pos2(tx, skala_r.center().y), Align2::CENTER_CENTER, format!("{} dB", db as i32), theme::schrift(theme::FS_MIKRO), theme::t_3());
    }

    let kanal_h = (meter_h - 3.0 * theme::abstand::S) * 0.5;
    for (k, val) in stand.rec_pegel.iter().enumerate() {
        let by = meter_r.top() + theme::abstand::S + k as f32 * (kanal_h + theme::abstand::S);
        let br = Rect::from_min_max(pos2(meter_r.left() + theme::abstand::M, by), pos2(meter_r.right() - theme::abstand::M, by + kanal_h));
        p.rect_filled(br, theme::ecke_s(), theme::well());
        let db = widgets::lin_zu_db(*val);
        let anteil = ((db + 60.0) / 60.0).clamp(0.0, 1.0);
        if anteil > 0.005 {
            let fr = Rect::from_min_size(br.min, vec2(br.width() * anteil, br.height()));
            p.rect_filled(fr, theme::ecke_s(), theme::pegelfarbe(anteil));
        }
    }

    // Ziehbarer Schwellwert-Marker (Pille über dem Pegel, immer lesbar)
    let inter_r = skala_r.union(meter_r);
    let schwelle_resp = ui.interact(inter_r, id.with("schwelle"), Sense::click_and_drag());
    if e.rec_start == AufnahmeStart::Schwellwert {
        let sx = theme::snap(db_zu_x(schwelle_db), ppp);
        p.line_segment([pos2(sx, meter_r.top()), pos2(sx, meter_r.bottom())], theme::strich_stark(ppp, theme::akzent()));
        let lbl = format!("Schwelle {} dB", theme::zahl(schwelle_db, 0));
        let lb = widgets::textbreite(ui, &lbl, theme::schrift_semibold(theme::FS_KLEIN)) + theme::abstand::M;
        let lo = skala_r.left();
        let hi = (skala_r.right() - lb).max(lo);
        let lx = (sx - lb * 0.5).clamp(lo, hi);
        let lr = Rect::from_min_size(pos2(lx, skala_r.top()), vec2(lb, skala_r.height()));
        p.rect_filled(lr, theme::ecke_s(), theme::akzent());
        p.text(lr.center(), Align2::CENTER_CENTER, lbl, theme::schrift_semibold(theme::FS_KLEIN), theme::akzent_text());
        if (schwelle_resp.dragged() || schwelle_resp.clicked()) && let Some(pos) = ctx.pointer_latest_pos() {
            let alt = e.rec_schwelle_db;
            e.rec_schwelle_db = x_zu_db(pos.x).clamp(-60.0, 0.0);
            let b = sampler_param::bereich(sampler_param::REC_SCHWELLE).unwrap();
            bedient(&ctx, &schwelle_resp, u.plugin_id, sampler_param::REC_SCHWELLE, b.normiert(alt), b.normiert(e.rec_schwelle_db));
        }
    }

    // Fußhinweis OSY-74
    let hinweis_y = (meter_r.bottom() + theme::abstand::L).min(innen.bottom() - 8.0);
    p.text(
        pos2(innen.left(), hinweis_y),
        Align2::LEFT_CENTER,
        "Die Aufnahme landet nach Stopp als 32-Bit-WAV im Projektspeicher und öffnet direkt im Classic-Modus. Audio-Eingänge bleiben im Leerlauf geschlossen.",
        theme::schrift(theme::FS_KLEIN),
        theme::t_3(),
    );
}

// ---------------------------------------------------------------------------
// 3. Modus-Leiste (Grundton, Richtung, Loop, Flex/Tempo/Speed, Slice-Optionen)
// ---------------------------------------------------------------------------

fn modus_leiste(ui: &mut Ui, rect: Rect, id: Id, e: &mut SamplerEinstellung, u: &Umfeld, _kontext: &SamplerKontext) {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let ppp = ui.pixels_per_point();
    p.rect_filled(rect, 0.0, theme::head());
    widgets::linie_h(&p, rect.left(), rect.right(), rect.top() + widgets::linienbreite(ppp) * 0.5, theme::hair());
    widgets::linie_h(&p, rect.left(), rect.right(), rect.bottom() - widgets::linienbreite(ppp) * 0.5, theme::line());

    let cy = rect.center().y;
    let h = theme::H_S;
    let mut x = rect.left() + theme::abstand::M;

    match e.modus {
        SamplerModus::Classic | SamplerModus::OneShot => {
            // Grundton (Note ziehen) + Fein-Cent
            x = noten_feld(ui, pos2(x, cy - h * 0.5), id.with("root"), "Grundton", &mut e.root_key, u, sampler_param::ROOT_KEY) + theme::abstand::XS;
            x = zieh_wert_feld(
                ui,
                Rect::from_min_size(pos2(x, cy - h * 0.5), vec2(58.0, h)),
                id.with("root-tune"),
                "Cent",
                u,
                sampler_param::ROOT_TUNE,
                &mut e.root_tune_cent,
                |v| format!("{:+} ct", v.round() as i32),
            ) + theme::abstand::M;

            // Richtung (Vorwärts | Rückwärts)
            let dir_r = Rect::from_min_size(pos2(x, cy - h * 0.5), vec2(82.0, h));
            if let Some(w) = bedien::umschalter(ui, dir_r, id.with("dir"), "Richtung", &["Vor", "Rück"], e.richtung as usize) {
                e.richtung = WiedergabeRichtung::aus_index(w);
            }
            x = dir_r.right() + theme::abstand::M;

            // Classic: Loop-Modus + Crossfade
            if e.modus == SamplerModus::Classic {
                let lr = Rect::from_min_size(pos2(x, cy - h * 0.5), vec2(106.0, h));
                if let Some(w) = bedien::auswahl(ui, lr, id.with("loop"), "Loop-Modus", &LoopModus::NAMEN, e.loop_modus as usize) {
                    e.loop_modus = LoopModus::aus_index(w);
                }
                x = lr.right() + theme::abstand::XS;
                if e.loop_modus != LoopModus::Aus {
                    x = zieh_wert_feld(
                        ui,
                        Rect::from_min_size(pos2(x, cy - h * 0.5), vec2(74.0, h)),
                        id.with("xfade"),
                        "Xfade",
                        u,
                        sampler_param::LOOP_XFADE,
                        &mut e.loop_xfade,
                        |v| format!("XF {}%", (v * 100.0).round() as i32),
                    ) + theme::abstand::M;
                } else {
                    x += theme::abstand::S;
                }
            }

            // Flex + Tempo folgen + Speed
            let flex_r = Rect::from_min_size(pos2(x, cy - h * 0.5), vec2(44.0, h));
            auto_schalter(ui, flex_r, id.with("flex"), "Flex", "Flex-Time", u, sampler_param::FLEX, &mut e.flex);
            x = flex_r.right() + theme::abstand::XS;

            let ft_r = Rect::from_min_size(pos2(x, cy - h * 0.5), vec2(84.0, h));
            auto_schalter(ui, ft_r, id.with("folgt"), "Tempo folgen", "Tempo folgen (Flex)", u, sampler_param::FOLGT_TEMPO, &mut e.folgt_tempo);
            if e.folgt_tempo && !e.flex {
                e.flex = true;
            }
            x = ft_r.right() + theme::abstand::XS;

            let sp_r = Rect::from_min_size(pos2(x, cy - h * 0.5), vec2(58.0, h));
            if let Some(w) = bedien::auswahl(ui, sp_r, id.with("speed"), "Speed", &FlexSpeed::NAMEN, e.speed as usize) {
                e.speed = FlexSpeed::aus_index(w);
            }

            // Rechts: Sample-Gain (dB)
            let g_r = Rect::from_min_size(pos2(rect.right() - theme::abstand::M - 82.0, cy - h * 0.5), vec2(82.0, h));
            if g_r.left() > sp_r.right() + theme::abstand::S {
                zieh_wert_feld(
                    ui,
                    g_r,
                    id.with("sgain"),
                    "Sample-Gain",
                    u,
                    sampler_param::SAMPLE_GAIN,
                    &mut e.sample_gain_db,
                    |v| format!("{} dB", theme::zahl(v, 1)),
                );
            }
        }
        SamplerModus::Slice => {
            let art_r = Rect::from_min_size(pos2(x, cy - h * 0.5), vec2(108.0, h));
            if let Some(w) = bedien::auswahl(ui, art_r, id.with("slice-art"), "Slice-Art", &SliceArt::NAMEN, e.slice_art as usize) {
                e.slice_art = SliceArt::aus_index(w);
                if e.slice_art != SliceArt::Manuell {
                    aktion_melden(&ctx, SamplerAktion::Analyse { plugin_id: u.plugin_id.to_string(), art: SamplerAnalyse::SlicesNeuBerechnen });
                }
            }
            x = art_r.right() + theme::abstand::S;

            match e.slice_art {
                SliceArt::Transienten => {
                    let alt = e.slice_empfindlichkeit;
                    x = zieh_wert_feld(
                        ui,
                        Rect::from_min_size(pos2(x, cy - h * 0.5), vec2(102.0, h)),
                        id.with("slice-empf"),
                        "Empfindlichkeit",
                        u,
                        sampler_param::SLICE_EMPFINDLICHKEIT,
                        &mut e.slice_empfindlichkeit,
                        |v| format!("Empf. {}%", (v * 100.0).round() as i32),
                    ) + theme::abstand::S;
                    if (e.slice_empfindlichkeit - alt).abs() > 1e-4 {
                        aktion_melden(&ctx, SamplerAktion::Analyse { plugin_id: u.plugin_id.to_string(), art: SamplerAnalyse::SlicesNeuBerechnen });
                    }
                }
                SliceArt::Raster => {
                    let rr = Rect::from_min_size(pos2(x, cy - h * 0.5), vec2(74.0, h));
                    if let Some(w) = bedien::auswahl(ui, rr, id.with("slice-raster"), "Slice-Raster", &SliceRaster::NAMEN, e.slice_raster as usize) {
                        e.slice_raster = SliceRaster::aus_index(w);
                        aktion_melden(&ctx, SamplerAktion::Analyse { plugin_id: u.plugin_id.to_string(), art: SamplerAnalyse::SlicesNeuBerechnen });
                    }
                    x = rr.right() + theme::abstand::S;
                }
                SliceArt::Gleich => {
                    let mut anz = e.slice_anzahl as f64;
                    let alt = anz;
                    x = zieh_wert_feld(
                        ui,
                        Rect::from_min_size(pos2(x, cy - h * 0.5), vec2(84.0, h)),
                        id.with("slice-anz"),
                        "Teile",
                        u,
                        sampler_param::SLICE_ANZAHL,
                        &mut anz,
                        |v| format!("{} Teile", v.round() as u8),
                    ) + theme::abstand::S;
                    let neu = anz.round().clamp(2.0, 64.0) as u8;
                    if (neu as f64 - alt).abs() > 0.5 {
                        e.slice_anzahl = neu;
                        aktion_melden(&ctx, SamplerAktion::Analyse { plugin_id: u.plugin_id.to_string(), art: SamplerAnalyse::SlicesNeuBerechnen });
                    }
                }
                SliceArt::Manuell => {
                    p.text(pos2(x, cy), Align2::LEFT_CENTER, "Doppelklick: Slice · Rechtsklick: löschen", theme::schrift(theme::FS_KLEIN), theme::t_3());
                    x += 204.0;
                }
            }

            let gate_r = Rect::from_min_size(pos2(x, cy - h * 0.5), vec2(48.0, h));
            auto_schalter(ui, gate_r, id.with("sgate"), "Gate", "Slice Gate", u, sampler_param::SLICE_GATE, &mut e.slice_gate);
            x = gate_r.right() + theme::abstand::XS;

            let ende_r = Rect::from_min_size(pos2(x, cy - h * 0.5), vec2(66.0, h));
            auto_schalter(ui, ende_r, id.with("sende"), "Bis Ende", "Bis Sample-Ende spielen", u, sampler_param::SLICE_BIS_ENDE, &mut e.slice_bis_ende);
            x = ende_r.right() + theme::abstand::S;

            x = noten_feld(ui, pos2(x, cy - h * 0.5), id.with("skey"), "Start", &mut e.slice_start_taste, u, sampler_param::SLICE_START_TASTE) + theme::abstand::S;

            let ft_r = Rect::from_min_size(pos2(x, cy - h * 0.5), vec2(82.0, h));
            auto_schalter(ui, ft_r, id.with("sfolgt"), "Tempo folgen", "Tempo folgen", u, sampler_param::FOLGT_TEMPO, &mut e.folgt_tempo);

            // Rechts: MIDI-Muster erzeugen
            let midi_r = Rect::from_min_size(pos2(rect.right() - theme::abstand::M - 96.0, cy - h * 0.5), vec2(96.0, h));
            if midi_r.left() > ft_r.right() + theme::abstand::XS {
                let mr = ui.interact(midi_r, id.with("midi-muster"), Sense::click());
                mr.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "MIDI-Muster erzeugen"));
                let z = theme::Zustand::von(&mr).aus(e.sample.is_none());
                let (bg, fg) = theme::knopf_farben(theme::Knopf::Akzent, z);
                p.rect_filled(midi_r, theme::ecke_m(), bg.unwrap_or(theme::akzent()));
                p.text(midi_r.center(), Align2::CENTER_CENTER, "MIDI-Muster", theme::schrift_semibold(theme::FS_NEBEN), fg);
                if mr.clicked() && e.sample.is_some() {
                    aktion_melden(&ctx, SamplerAktion::MidiMusterErzeugen { plugin_id: u.plugin_id.to_string() });
                }
            }
        }
        SamplerModus::Recorder => {
            p.text(
                pos2(x, cy),
                Align2::LEFT_CENTER,
                "Recorder-Modus · Aufnahme direkt in das Sample dieses Samplers",
                theme::schrift(theme::FS_NEBEN),
                theme::t_2(),
            );
        }
    }
}

// ---------------------------------------------------------------------------
// 4. Unteres 4-Spalten-Synthese-Deck (LFO/Mod, Pitch, Filter, Amp)
// ---------------------------------------------------------------------------

fn synthese_deck(ui: &mut Ui, rect: Rect, id: Id, e: &mut SamplerEinstellung, u: &Umfeld, stand: &mut FensterStand) {
    let gap = theme::abstand::S;
    let spalte_b = (rect.width() - 3.0 * gap) / 4.0;
    let spalte = |i: usize| Rect::from_min_size(pos2(rect.left() + i as f32 * (spalte_b + gap), rect.top()), vec2(spalte_b, rect.height()));

    mod_spalte(ui, spalte(0), id.with("mod"), e, u, stand);
    pitch_spalte(ui, spalte(1), id.with("pitch"), e, u, stand);
    filter_spalte(ui, spalte(2), id.with("filter"), e, u, stand);
    amp_spalte(ui, spalte(3), id.with("amp"), e, u, stand);
}

fn spalten_rahmen(ui: &Ui, rect: Rect) -> (Rect, Rect) {
    let p = ui.painter();
    let ppp = ui.pixels_per_point();
    p.rect_filled(rect, theme::ecke_m(), theme::panel());
    p.rect_stroke(rect, theme::ecke_m(), theme::strich(ppp, theme::hair()), StrokeKind::Inside);
    let kopf = Rect::from_min_size(rect.min, vec2(rect.width(), SPALTEN_KOPF_H));
    p.rect_filled(kopf, theme::ecke_m(), theme::head());
    widgets::linie_h(p, kopf.left(), kopf.right(), kopf.bottom(), theme::line());
    let koerper = Rect::from_min_max(pos2(rect.left() + theme::abstand::S, kopf.bottom() + theme::abstand::S), pos2(rect.right() - theme::abstand::S, rect.bottom() - theme::abstand::S));
    (kopf, koerper)
}

// --- Spalte 1: LFO 1 | LFO 2 | MOD MATRIX ---

fn mod_spalte(ui: &mut Ui, rect: Rect, id: Id, e: &mut SamplerEinstellung, u: &Umfeld, stand: &mut FensterStand) {
    let (kopf, koerper) = spalten_rahmen(ui, rect);
    let reiter_r = Rect::from_min_max(pos2(kopf.left() + theme::abstand::XS, kopf.top() + 2.0), pos2(kopf.right() - 28.0, kopf.bottom() - 2.0));
    let akt = match stand.mod_reiter {
        ModReiter::Lfo1 => 0,
        ModReiter::Lfo2 => 1,
        ModReiter::Matrix => 2,
    };
    if let Some(w) = bedien::umschalter(ui, reiter_r, id.with("tabs"), "Modulation", &["LFO 1", "LFO 2", "MOD"], akt) {
        stand.mod_reiter = match w {
            0 => ModReiter::Lfo1,
            1 => ModReiter::Lfo2,
            _ => ModReiter::Matrix,
        };
    }

    match stand.mod_reiter {
        ModReiter::Lfo1 | ModReiter::Lfo2 => {
            let idx = usize::from(stand.mod_reiter == ModReiter::Lfo2);
            let pr = Rect::from_center_size(pos2(kopf.right() - 13.0, kopf.center().y), vec2(20.0, 20.0));
            let an = e.lfo[idx].an;
            let p_resp = bedien::zeichen_knopf(
                ui,
                pr,
                id.with(("lfo-an", idx)),
                Zeichen::Power,
                if an { "LFO ausschalten" } else { "LFO einschalten" },
                if an { theme::akzent() } else { theme::t_3() },
            );
            if p_resp.clicked() {
                e.lfo[idx].an = !an;
                bedient(ui.ctx(), &p_resp, u.plugin_id, sampler_param::lfo(idx, sampler_param::LFO_AN), if an { 1.0 } else { 0.0 }, if !an { 1.0 } else { 0.0 });
            }
            lfo_inhalt(ui, koerper, id.with(("lfo", idx)), idx, &mut e.lfo[idx], u);
        }
        ModReiter::Matrix => {
            mod_matrix_inhalt(ui, koerper, id.with("matrix"), e, u);
        }
    }
}

fn lfo_inhalt(ui: &mut Ui, rect: Rect, id: Id, idx: usize, lfo: &mut SamplerLfo, u: &Umfeld) {
    let p = ui.painter().clone();
    let ppp = ui.pixels_per_point();
    let gedimmt = u.umgangen || !lfo.an;
    let mut y = rect.top();

    // Zeile 1: Wellenform + Bipolar/Unipolar + Poly/Mono + Key
    let w_b = (rect.width() - 2.0 * theme::abstand::XS) * 0.48;
    let wr = Rect::from_min_size(pos2(rect.left(), y), vec2(w_b, theme::H_S));
    if let Some(w) = bedien::auswahl(ui, wr, id.with("welle"), "LFO Wellenform", &LfoWelle::NAMEN, lfo.welle as usize) {
        lfo.welle = LfoWelle::aus_index(w);
    }
    let rest_x = wr.right() + theme::abstand::XS;
    let b3 = ((rect.right() - rest_x) - 2.0 * theme::abstand::XXS) / 3.0;
    let mut kn = |i: usize, txt: &str, hilfe: &str, an: bool| -> Response {
        bedien::schalter(ui, Rect::from_min_size(pos2(rest_x + i as f32 * (b3 + theme::abstand::XXS), y), vec2(b3, theme::H_S)), id.with(("k", i)), txt, hilfe, an)
    };
    if kn(0, if lfo.bipolar { "±" } else { "+" }, "Bipolar / Unipolar", lfo.bipolar).clicked() {
        lfo.bipolar = !lfo.bipolar;
    }
    if kn(1, if lfo.modus == LfoModus::Poly { "Poly" } else { "Mono" }, "Poly / Mono", lfo.modus == LfoModus::Poly).clicked() {
        lfo.modus = if lfo.modus == LfoModus::Poly { LfoModus::Mono } else { LfoModus::Poly };
    }
    if kn(2, "Key", "Key Trigger", lfo.key_trigger).clicked() {
        lfo.key_trigger = !lfo.key_trigger;
    }
    y += theme::H_S + theme::abstand::S;

    // Mini-LFO-Wellenform-Vorschau + Live-Wert
    let wf_h = 34.0;
    let wf_r = Rect::from_min_size(pos2(rect.left(), y), vec2(rect.width(), wf_h));
    p.rect_filled(wf_r, theme::ecke_s(), theme::well());
    widgets::linie_h(&p, wf_r.left(), wf_r.right(), wf_r.center().y, theme::kurve_raster_fein());
    let farbe = if gedimmt { theme::t_3() } else { theme::akzent() };
    let punkte: Vec<Pos2> = (0..=48)
        .map(|k| {
            let ph = (k as f32 / 48.0 + lfo.phase_grad as f32 / 360.0).fract();
            let v = lfo_vorschau_wert(lfo.welle, ph);
            let yn = if lfo.bipolar { 0.5 - v * 0.4 } else { 0.85 - (v * 0.5 + 0.5) * 0.7 };
            pos2(wf_r.left() + (k as f32 / 48.0) * wf_r.width(), wf_r.top() + yn * wf_r.height())
        })
        .collect();
    p.add(egui::Shape::line(punkte, theme::strich_stark(ppp, farbe)));
    if let Some(g) = u.geteilt && lfo.an {
        let lv = g.anzeige.sampler.lfo_wert[idx].lesen().clamp(-1.0, 1.0);
        let ly = wf_r.center().y - lv * (wf_r.height() * 0.38);
        p.circle_filled(pos2(wf_r.right() - 8.0, ly), 3.0, theme::t_hi());
    }
    y += wf_h + theme::abstand::S;

    // 3 Regler: Rate (oder Sync-Rate), Fade, Phase
    let knob_h = 54.0;
    let kb = (rect.width() - 2.0 * theme::abstand::XS) / 3.0;
    let kr = |i: usize| Rect::from_min_size(pos2(rect.left() + i as f32 * (kb + theme::abstand::XS), y), vec2(kb, knob_h));

    if lfo.sync {
        let r0 = kr(0);
        p.text(pos2(r0.center().x, r0.top() + 5.0), Align2::CENTER_CENTER, "Rate", theme::schrift(theme::FS_MIKRO), theme::t_3());
        let sr = Rect::from_min_size(pos2(r0.left(), r0.top() + 14.0), vec2(r0.width(), theme::H_S));
        if let Some(w) = bedien::auswahl(ui, sr, id.with("srate"), "LFO Sync-Rate", &LfoSyncRate::NAMEN, lfo.sync_rate as usize) {
            lfo.sync_rate = LfoSyncRate::aus_index(w);
        }
    } else {
        kleiner_regler(
            ui,
            kr(0),
            id.with("rate"),
            u,
            sampler_param::lfo(idx, sampler_param::LFO_RATE_HZ),
            "Rate",
            &mut lfo.rate_hz,
            theme::akzent(),
            false,
            gedimmt,
            |v| if v < 10.0 { format!("{} Hz", theme::zahl(v, 2)) } else { format!("{} Hz", theme::zahl(v, 1)) },
        );
    }
    kleiner_regler(
        ui,
        kr(1),
        id.with("fade"),
        u,
        sampler_param::lfo(idx, sampler_param::LFO_FADE),
        "Fade",
        &mut lfo.fade_ms,
        theme::knob_value(),
        true,
        gedimmt,
        |v| if v.abs() < 1.0 { "0 ms".into() } else if v.abs() >= 1000.0 { format!("{} s", theme::zahl(v / 1000.0, 1)) } else { format!("{} ms", v.round() as i32) },
    );
    kleiner_regler(
        ui,
        kr(2),
        id.with("phase"),
        u,
        sampler_param::lfo(idx, sampler_param::LFO_PHASE),
        "Phase",
        &mut lfo.phase_grad,
        theme::knob_value(),
        false,
        gedimmt,
        |v| format!("{}°", v.round() as i32),
    );
    y += knob_h + theme::abstand::XS;

    // Sync-Schalter + Stärke-Balken
    let sync_r = Rect::from_min_size(pos2(rect.left(), y), vec2(44.0, theme::H_XS));
    auto_schalter(ui, sync_r, id.with("sync"), "Sync", "LFO Tempo-Sync", u, sampler_param::lfo(idx, sampler_param::LFO_SYNC), &mut lfo.sync);
    let tiefe_r = Rect::from_min_max(pos2(sync_r.right() + theme::abstand::XS, y), pos2(rect.right(), y + theme::H_XS));
    bipolar_balken(ui, tiefe_r, id.with("tiefe"), u, sampler_param::lfo(idx, sampler_param::LFO_TIEFE), "Stärke", &mut lfo.tiefe, gedimmt);
    y += theme::H_XS + theme::abstand::S;

    // Ziel & Via
    let halb = (rect.width() - theme::abstand::XS) * 0.5;
    let ziel_r = Rect::from_min_size(pos2(rect.left(), y), vec2(halb, theme::H_S));
    let via_r = Rect::from_min_size(pos2(ziel_r.right() + theme::abstand::XS, y), vec2(halb, theme::H_S));
    if let Some(w) = bedien::auswahl(ui, ziel_r, id.with("ziel"), "LFO Ziel", &ModZiel::NAMEN, lfo.ziel as usize) {
        lfo.ziel = ModZiel::aus_index(w);
    }
    if let Some(w) = bedien::auswahl(ui, via_r, id.with("via"), "LFO Via", &ModQuelle::NAMEN, lfo.via as usize) {
        lfo.via = ModQuelle::aus_index(w);
    }
}

fn lfo_vorschau_wert(welle: LfoWelle, ph: f32) -> f32 {
    match welle {
        LfoWelle::Sinus => (ph * std::f32::consts::TAU).sin(),
        LfoWelle::Dreieck => if ph < 0.25 { ph * 4.0 } else if ph < 0.75 { 2.0 - ph * 4.0 } else { ph * 4.0 - 4.0 },
        LfoWelle::SaegeAuf => ph * 2.0 - 1.0,
        LfoWelle::SaegeAb => 1.0 - ph * 2.0,
        LfoWelle::Rechteck => if ph < 0.5 { 1.0 } else { -1.0 },
        LfoWelle::Zufall => {
            const V: [f32; 8] = [0.6, -0.4, 0.9, -0.8, 0.2, 0.7, -0.3, -0.9];
            V[((ph * 8.0) as usize) % 8]
        }
        LfoWelle::ZufallWeich => (ph * std::f32::consts::TAU).sin() * 0.6 + (ph * std::f32::consts::TAU * 2.3).cos() * 0.35,
    }
}

fn mod_matrix_inhalt(ui: &mut Ui, rect: Rect, id: Id, e: &mut SamplerEinstellung, u: &Umfeld) {
    let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(rect).id_salt(id));
    kind.set_clip_rect(rect.intersect(ui.clip_rect()));
    egui::ScrollArea::vertical().max_height(rect.height()).show(&mut kind, |ui| {
        for i in 0..SAMPLER_MOD_SLOTS {
            let slot = &mut e.mod_matrix[i];
            let (row_r, _) = ui.allocate_exact_size(vec2(ui.available_width(), theme::H_S), Sense::hover());
            let gap = theme::abstand::XXS;
            let q_b = row_r.width() * 0.28;
            let z_b = row_r.width() * 0.32;
            let v_b = row_r.width() * 0.18;
            let t_b = (row_r.width() - q_b - z_b - v_b - 3.0 * gap).max(28.0);
            let mut x = row_r.left();

            let qr = Rect::from_min_size(pos2(x, row_r.top()), vec2(q_b, theme::H_S));
            if let Some(w) = bedien::auswahl(ui, qr, id.with(("q", i)), "Quelle", &ModQuelle::NAMEN, slot.quelle as usize) {
                slot.quelle = ModQuelle::aus_index(w);
            }
            x = qr.right() + gap;

            let zr = Rect::from_min_size(pos2(x, row_r.top()), vec2(z_b, theme::H_S));
            if let Some(w) = bedien::auswahl(ui, zr, id.with(("z", i)), "Ziel", &ModZiel::NAMEN, slot.ziel as usize) {
                slot.ziel = ModZiel::aus_index(w);
            }
            x = zr.right() + gap;

            let vr = Rect::from_min_size(pos2(x, row_r.top()), vec2(v_b, theme::H_S));
            if let Some(w) = bedien::auswahl(ui, vr, id.with(("v", i)), "Via", &ModQuelle::NAMEN, slot.via as usize) {
                slot.via = ModQuelle::aus_index(w);
            }
            x = vr.right() + gap;

            let tr = Rect::from_min_size(pos2(x, row_r.top() + 2.0), vec2(t_b, theme::H_XS));
            let inaktiv = u.umgangen || slot.quelle == ModQuelle::Aus || slot.ziel == ModZiel::Aus;
            bipolar_balken(ui, tr, id.with(("t", i)), u, sampler_param::mod_slot(i, sampler_param::MOD_TIEFE), "", &mut slot.tiefe, inaktiv);
            ui.add_space(theme::abstand::XXS);
        }
    });
}

// --- Spalte 2: PITCH ---

fn pitch_spalte(ui: &mut Ui, rect: Rect, id: Id, e: &mut SamplerEinstellung, u: &Umfeld, stand: &mut FensterStand) {
    let (kopf, koerper) = spalten_rahmen(ui, rect);
    let p = ui.painter();
    p.text(pos2(kopf.left() + theme::abstand::M, kopf.center().y), Align2::LEFT_CENTER, "PITCH", theme::schrift_semibold(theme::FS_KLEIN), theme::t_2());
    let kt_r = Rect::from_min_size(pos2(kopf.right() - 48.0, kopf.center().y - theme::H_XS * 0.5), vec2(44.0, theme::H_XS));
    auto_schalter(ui, kt_r, id.with("kt"), "Key", "Pitch Key-Tracking", u, sampler_param::PITCH_KEY_TRACK, &mut e.pitch_key_tracking);

    let env_h = (koerper.height() - 122.0).clamp(58.0, 96.0);
    let env_r = Rect::from_min_size(koerper.min, vec2(koerper.width(), env_h));
    huellkurve_feld(ui, env_r, id.with("penv"), 0, &mut e.pitch_env, u, stand, u.umgangen, false);

    let y_k = env_r.bottom() + theme::abstand::S;
    let kb = (koerper.width() - 2.0 * theme::abstand::XS) / 3.0;
    let kh = 54.0;
    let kr = |col: usize, row: usize| Rect::from_min_size(pos2(koerper.left() + col as f32 * (kb + theme::abstand::XS), y_k + row as f32 * (kh + theme::abstand::XS)), vec2(kb, kh));

    kleiner_regler(ui, kr(0, 0), id.with("grob"), u, sampler_param::PITCH_GROB, "Halbtöne", &mut e.pitch_grob, theme::akzent(), true, u.umgangen, |v| {
        format!("{:+} st", v.round() as i32)
    });
    kleiner_regler(ui, kr(1, 0), id.with("fein"), u, sampler_param::PITCH_FEIN, "Fein", &mut e.pitch_fein, theme::knob_value(), true, u.umgangen, |v| {
        format!("{:+} ct", v.round() as i32)
    });
    kleiner_regler(ui, kr(2, 0), id.with("glide"), u, sampler_param::PITCH_GLIDE, "Glide", &mut e.pitch_glide_ms, theme::knob_value(), false, u.umgangen, zeit_kurz);

    kleiner_regler(ui, kr(0, 1), id.with("penvt"), u, sampler_param::PITCH_ENV_TIEFE, "Hüllk.", &mut e.pitch_env_tiefe, theme::akzent(), true, u.umgangen, |v| {
        format!("{:+} st", v.round() as i32)
    });
    let mut bend = e.pitch_bend_bereich as f64;
    kleiner_regler(ui, kr(1, 1), id.with("bend"), u, sampler_param::PITCH_BEND_BEREICH, "Bend", &mut bend, theme::knob_value(), false, u.umgangen, |v| {
        format!("±{}", v.round() as u8)
    });
    e.pitch_bend_bereich = bend.round().clamp(0.0, 24.0) as u8;

    // Velocity-Anteil der Pitch-Hüllkurve
    let vel_r = kr(2, 1);
    kleiner_regler(
        ui,
        vel_r,
        id.with("pvel"),
        u,
        sampler_param::env(0, sampler_param::ENV_VEL),
        "Anschlag",
        &mut e.pitch_env.vel,
        theme::knob_value(),
        false,
        u.umgangen,
        |v| format!("{}%", (v * 100.0).round() as i32),
    );
}

// --- Spalte 3: FILTER ---

fn filter_spalte(ui: &mut Ui, rect: Rect, id: Id, e: &mut SamplerEinstellung, u: &Umfeld, stand: &mut FensterStand) {
    let (kopf, koerper) = spalten_rahmen(ui, rect);
    let pr = Rect::from_center_size(pos2(kopf.left() + 13.0, kopf.center().y), vec2(20.0, 20.0));
    let an = e.filter_an;
    let p_resp = bedien::zeichen_knopf(
        ui,
        pr,
        id.with("fan"),
        Zeichen::Power,
        if an { "Filter ausschalten" } else { "Filter einschalten" },
        if an { theme::akzent() } else { theme::t_3() },
    );
    if p_resp.clicked() {
        e.filter_an = !an;
        bedient(ui.ctx(), &p_resp, u.plugin_id, sampler_param::FILTER_AN, if an { 1.0 } else { 0.0 }, if !an { 1.0 } else { 0.0 });
    }
    ui.painter().text(pos2(pr.right() + theme::abstand::XXS, kopf.center().y), Align2::LEFT_CENTER, "FILTER", theme::schrift_semibold(theme::FS_KLEIN), theme::t_2());

    let typ_r = Rect::from_min_max(pos2(pr.right() + 46.0, kopf.top() + 2.0), pos2(kopf.right() - theme::abstand::XS, kopf.bottom() - 2.0));
    if let Some(w) = bedien::auswahl(ui, typ_r, id.with("ftyp"), "Filtertyp", &SamplerFilterTyp::NAMEN, e.filter_typ as usize) {
        e.filter_typ = SamplerFilterTyp::aus_index(w);
    }

    let gedimmt = u.umgangen || !e.filter_an;
    let env_h = (koerper.height() - 122.0).clamp(58.0, 96.0);
    let env_r = Rect::from_min_size(koerper.min, vec2(koerper.width(), env_h));
    huellkurve_feld(ui, env_r, id.with("fenv"), 1, &mut e.filter_env, u, stand, gedimmt, false);

    let y_k = env_r.bottom() + theme::abstand::S;
    let kb = (koerper.width() - 2.0 * theme::abstand::XS) / 3.0;
    let kh = 54.0;
    let kr = |col: usize, row: usize| Rect::from_min_size(pos2(koerper.left() + col as f32 * (kb + theme::abstand::XS), y_k + row as f32 * (kh + theme::abstand::XS)), vec2(kb, kh));

    kleiner_regler(ui, kr(0, 0), id.with("cutoff"), u, sampler_param::FILTER_CUTOFF, "Cutoff", &mut e.filter_cutoff_hz, theme::akzent(), false, gedimmt, freq_kurz);
    kleiner_regler(ui, kr(1, 0), id.with("reso"), u, sampler_param::FILTER_RESO, "Reso", &mut e.filter_reso, theme::knob_value(), false, gedimmt, |v| {
        format!("{}%", (v * 100.0).round() as i32)
    });
    kleiner_regler(ui, kr(2, 0), id.with("drive"), u, sampler_param::FILTER_DRIVE, "Drive", &mut e.filter_drive, theme::knob_value(), false, gedimmt, |v| {
        format!("{}%", (v * 100.0).round() as i32)
    });

    kleiner_regler(ui, kr(0, 1), id.with("fenvt"), u, sampler_param::FILTER_ENV_TIEFE, "Hüllk.", &mut e.filter_env_tiefe, theme::akzent(), true, gedimmt, |v| {
        format!("{:+}%", (v * 100.0).round() as i32)
    });
    kleiner_regler(ui, kr(1, 1), id.with("fkey"), u, sampler_param::FILTER_KEYSCALE, "Key", &mut e.filter_keyscale, theme::knob_value(), false, gedimmt, |v| {
        format!("{}%", (v * 100.0).round() as i32)
    });
    kleiner_regler(
        ui,
        kr(2, 1),
        id.with("fvel"),
        u,
        sampler_param::env(1, sampler_param::ENV_VEL),
        "Anschlag",
        &mut e.filter_env.vel,
        theme::knob_value(),
        false,
        gedimmt,
        |v| format!("{}%", (v * 100.0).round() as i32),
    );
}

// --- Spalte 4: AMP ---

fn amp_spalte(ui: &mut Ui, rect: Rect, id: Id, e: &mut SamplerEinstellung, u: &Umfeld, stand: &mut FensterStand) {
    let (kopf, koerper) = spalten_rahmen(ui, rect);
    ui.painter().text(pos2(kopf.left() + theme::abstand::M, kopf.center().y), Align2::LEFT_CENTER, "AMP", theme::schrift_semibold(theme::FS_KLEIN), theme::t_2());

    let poly_r = Rect::from_min_max(pos2(kopf.right() - 84.0, kopf.top() + 2.0), pos2(kopf.right() - theme::abstand::XS, kopf.bottom() - 2.0));
    if let Some(w) = bedien::auswahl(ui, poly_r, id.with("poly"), "Polyphonie", &PolyphonieWahl::NAMEN, e.amp_polyphonie as usize) {
        e.amp_polyphonie = PolyphonieWahl::aus_index(w);
    }

    let env_h = (koerper.height() - 122.0).clamp(58.0, 96.0);
    let env_r = Rect::from_min_size(koerper.min, vec2(koerper.width(), env_h));
    huellkurve_feld(ui, env_r, id.with("aenv"), 2, &mut e.amp_env, u, stand, u.umgangen, true);

    let y_k = env_r.bottom() + theme::abstand::S;
    let kb = (koerper.width() - 2.0 * theme::abstand::XS) / 3.0;
    let kh = 54.0;
    let kr = |col: usize, row: usize| Rect::from_min_size(pos2(koerper.left() + col as f32 * (kb + theme::abstand::XS), y_k + row as f32 * (kh + theme::abstand::XS)), vec2(kb, kh));

    kleiner_regler(ui, kr(0, 0), id.with("pan"), u, sampler_param::AMP_PAN, "Pan", &mut e.amp_pan, theme::knob_value(), true, u.umgangen, |v| {
        let p = (v * 100.0).round() as i32;
        if p == 0 { "Mitte".into() } else if p < 0 { format!("L {}", -p) } else { format!("R {p}") }
    });
    kleiner_regler(ui, kr(1, 0), id.with("avel"), u, sampler_param::env(2, sampler_param::ENV_VEL), "Anschlag", &mut e.amp_env.vel, theme::knob_value(), false, u.umgangen, |v| {
        format!("{} dB", theme::zahl(v, 0))
    });
    kleiner_regler(ui, kr(2, 0), id.with("pegel"), u, sampler_param::AMP_PEGEL, "Pegel", &mut e.amp_pegel_db, theme::akzent(), true, u.umgangen, |v| {
        if v <= -59.9 { "−∞ dB".into() } else { format!("{} dB", theme::zahl(v, 1)) }
    });

    // Zweite Reihe: A / D / R Direktzugriff als ziehbare Werte
    let row2_y = y_k + kh + theme::abstand::M;
    let w4 = (koerper.width() - 3.0 * theme::abstand::XXS) / 4.0;
    let f4 = |i: usize| Rect::from_min_size(pos2(koerper.left() + i as f32 * (w4 + theme::abstand::XXS), row2_y), vec2(w4, theme::H_S));
    zieh_wert_feld(ui, f4(0), id.with("aa"), "A", u, sampler_param::env(2, sampler_param::ENV_ATTACK), &mut e.amp_env.attack_ms, |v| format!("A {}", zeit_kurz(v)));
    zieh_wert_feld(ui, f4(1), id.with("ad"), "D", u, sampler_param::env(2, sampler_param::ENV_DECAY), &mut e.amp_env.decay_ms, |v| format!("D {}", zeit_kurz(v)));
    zieh_wert_feld(ui, f4(2), id.with("as"), "S", u, sampler_param::env(2, sampler_param::ENV_SUSTAIN), &mut e.amp_env.sustain, |v| format!("S {}%", (v * 100.0).round() as i32));
    zieh_wert_feld(ui, f4(3), id.with("ar"), "R", u, sampler_param::env(2, sampler_param::ENV_RELEASE), &mut e.amp_env.release_ms, |v| format!("R {}", zeit_kurz(v)));
}

// ---------------------------------------------------------------------------
// Interaktiver Hüllkurven-Graph (AD / AR / AHD / ADSR / AHDSR)
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn huellkurve_feld(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    nr: usize,
    env: &mut SamplerHuellkurve,
    u: &Umfeld,
    stand: &mut FensterStand,
    gedimmt: bool,
    _ist_amp: bool,
) {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let ppp = ui.pixels_per_point();
    p.rect_filled(rect, theme::ecke_s(), theme::well());
    p.rect_stroke(rect, theme::ecke_s(), theme::strich(ppp, theme::line()), StrokeKind::Inside);

    // Modus-Pille oben rechts (AD / AR / AHD / ADSR / AHDSR)
    let m_r = Rect::from_min_size(pos2(rect.right() - 42.0, rect.top() + theme::abstand::XXS), vec2(40.0, 14.0));
    let m_resp = ui.interact(m_r, id.with("emodus"), Sense::click());
    m_resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Hüllkurven-Modus"));
    let mz = theme::Zustand::von(&m_resp);
    p.rect_filled(m_r, theme::ecke_s(), if mz.hover { theme::ctl_hover() } else { theme::ctl() });
    p.text(m_r.center(), Align2::CENTER_CENTER, HuellkurvenModus::NAMEN[env.modus as usize], theme::schrift_medium(theme::FS_MIKRO), if mz.hover { theme::t_hi() } else { theme::t_2() });
    if m_resp.clicked() {
        let neu = (env.modus as usize + 1) % HuellkurvenModus::ALLE.len();
        env.modus = HuellkurvenModus::aus_index(neu);
    }

    let b_a = sampler_param::bereich(sampler_param::env(nr, sampler_param::ENV_ATTACK)).unwrap();
    let b_h = sampler_param::bereich(sampler_param::env(nr, sampler_param::ENV_HOLD)).unwrap();
    let b_d = sampler_param::bereich(sampler_param::env(nr, sampler_param::ENV_DECAY)).unwrap();
    let b_r = sampler_param::bereich(sampler_param::env(nr, sampler_param::ENV_RELEASE)).unwrap();

    let pad = 7.0;
    let gx0 = rect.left() + pad;
    let gx1 = rect.right() - pad;
    let gy0 = rect.top() + 18.0;
    let gy1 = rect.bottom() - 6.0;
    let gw = (gx1 - gx0).max(24.0);
    let gh = (gy1 - gy0).max(16.0);

    let na = b_a.normiert(env.attack_ms) as f32;
    let nh = if env.modus.hat_hold() { b_h.normiert(env.hold_ms) as f32 } else { 0.0 };
    let nd = if env.modus.hat_decay() { b_d.normiert(env.decay_ms) as f32 } else { 0.0 };
    let sus = if env.modus.hat_sustain() { env.sustain.clamp(0.0, 1.0) as f32 } else if env.modus == HuellkurvenModus::Ar { 1.0 } else { 0.0 };
    let nr_t = if env.modus.hat_release() { b_r.normiert(env.release_ms) as f32 } else { 0.0 };

    // Normierte Breitenanteile (immer klar ziehbar)
    let xa = gx0 + (0.04 + na * 0.24) * gw;
    let xh = xa + if env.modus.hat_hold() { (0.04 + nh * 0.16) * gw } else { 0.0 };
    let xd = xh + if env.modus.hat_decay() { (0.06 + nd * 0.24) * gw } else { 0.0 };
    let xsus_ende = (xd + if env.modus.hat_sustain() || env.modus == HuellkurvenModus::Ar { 0.12 * gw } else { 0.0 }).min(gx1 - 12.0);
    let xr = (xsus_ende + if env.modus.hat_release() { (0.05 + nr_t * 0.22) * gw } else { 0.0 }).min(gx1);
    let ysus = gy1 - sus * gh;

    let p0 = pos2(gx0, gy1);
    let pa = pos2(xa, gy0);
    let ph = pos2(xh, gy0);
    let pd = pos2(xd, ysus);
    let ps = pos2(xsus_ende, ysus);
    let pr = pos2(xr, gy1);

    let mut pfad = vec![p0, pa];
    if env.modus.hat_hold() {
        pfad.push(ph);
    }
    if env.modus.hat_decay() {
        pfad.push(pd);
    }
    if env.modus.hat_sustain() || env.modus == HuellkurvenModus::Ar {
        pfad.push(ps);
    }
    if env.modus.hat_release() {
        pfad.push(pr);
    }

    // Füllung unter der Kurve
    let mut fuell = pfad.clone();
    fuell.push(pos2(pfad.last().unwrap().x, gy1));
    if !gedimmt {
        p.add(egui::Shape::convex_polygon(fuell, theme::sampler_kurve_bg(), Stroke::NONE));
    }
    let farbe = if gedimmt { theme::t_3() } else { theme::akzent() };
    p.add(egui::Shape::line(pfad, theme::strich_stark(ppp, farbe)));

    // Ziehpunkte
    let mut griffe: Vec<(EnvGriff, Pos2)> = vec![(EnvGriff::Attack, pa)];
    if env.modus.hat_hold() {
        griffe.push((EnvGriff::Hold, ph));
    }
    if env.modus.hat_decay() {
        griffe.push((EnvGriff::DecaySustain, pd));
    }
    if env.modus.hat_release() {
        griffe.push((EnvGriff::Release, pr));
    }

    let flaeche = Rect::from_min_max(pos2(rect.left(), gy0 - 4.0), rect.max);
    let resp = ui.interact(flaeche, id.with("egraph"), Sense::drag());
    if resp.drag_started() && let Some(m) = resp.interact_pointer_pos() {
        if let Some((g, _)) = griffe.iter().min_by(|a, b| a.1.distance(m).total_cmp(&b.1.distance(m)))
            && griffe.iter().find(|x| x.0 == *g).is_some_and(|x| x.1.distance(m) <= 18.0)
        {
            stand.env_zieh = Some((nr, *g));
        }
    }
    if resp.dragged() && let (Some((z_nr, g)), Some(m)) = (stand.env_zieh, ctx.pointer_latest_pos()) && z_nr == nr {
        match g {
            EnvGriff::Attack => {
                let alt = b_a.normiert(env.attack_ms);
                let neu = (((m.x - gx0) / gw - 0.04) / 0.24).clamp(0.0, 1.0) as f64;
                env.attack_ms = b_a.wert(neu);
                bedient(&ctx, &resp, u.plugin_id, sampler_param::env(nr, sampler_param::ENV_ATTACK), alt, neu);
            }
            EnvGriff::Hold => {
                let alt = b_h.normiert(env.hold_ms);
                let neu = (((m.x - xa) / gw - 0.04) / 0.16).clamp(0.0, 1.0) as f64;
                env.hold_ms = b_h.wert(neu);
                bedient(&ctx, &resp, u.plugin_id, sampler_param::env(nr, sampler_param::ENV_HOLD), alt, neu);
            }
            EnvGriff::DecaySustain => {
                let alt_d = b_d.normiert(env.decay_ms);
                let neu_d = (((m.x - xh) / gw - 0.06) / 0.24).clamp(0.0, 1.0) as f64;
                env.decay_ms = b_d.wert(neu_d);
                bedient(&ctx, &resp, u.plugin_id, sampler_param::env(nr, sampler_param::ENV_DECAY), alt_d, neu_d);
                if env.modus.hat_sustain() {
                    let alt_s = env.sustain;
                    env.sustain = ((gy1 - m.y) / gh).clamp(0.0, 1.0) as f64;
                    bedient(&ctx, &resp, u.plugin_id, sampler_param::env(nr, sampler_param::ENV_SUSTAIN), alt_s, env.sustain);
                }
            }
            EnvGriff::Release => {
                let alt = b_r.normiert(env.release_ms);
                let neu = (((m.x - xsus_ende) / gw - 0.05) / 0.22).clamp(0.0, 1.0) as f64;
                env.release_ms = b_r.wert(neu);
                bedient(&ctx, &resp, u.plugin_id, sampler_param::env(nr, sampler_param::ENV_RELEASE), alt, neu);
            }
        }
    }
    if resp.drag_stopped() && stand.env_zieh.is_some_and(|(z, _)| z == nr) {
        stand.env_zieh = None;
    }

    for (g, pos) in griffe {
        let aktiv = stand.env_zieh == Some((nr, g));
        p.circle_filled(pos, if aktiv { 4.0 } else { 3.0 }, if aktiv { theme::WEISS } else { farbe });
    }
}

// ---------------------------------------------------------------------------
// Kompakte Bausteine im OSYNTH-Designsystem (alle mit Automation-Naht)
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn kleiner_regler(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    u: &Umfeld,
    param_id: u32,
    name: &str,
    modell: &mut f64,
    farbe: Color32,
    zweipolig: bool,
    gedimmt: bool,
    format: impl Fn(f64) -> String,
) {
    let ctx = ui.ctx().clone();
    let Some(b) = sampler_param::bereich(param_id) else { return };
    let gezeigt = zeigen(&ctx, u.plugin_id, param_id, b.normiert(*modell));
    let mut v = gezeigt;
    let mitte = pos2(rect.center().x, rect.top() + 25.0);
    let flaeche = Rect::from_center_size(mitte, vec2(28.0, 28.0));
    let stil = ReglerStil { groesse: 26.0, breite: 2.4, wert_farbe: farbe, kappe: true, zweipolig, gedimmt };
    let resp = widgets::regler(ui, flaeche, mitte, id, &mut v, b.normiert(b.standard), &stil);
    if resp.changed() {
        bedient(&ctx, &resp, u.plugin_id, param_id, gezeigt, v);
        *modell = b.wert(v);
    }
    let wert = b.wert(v);
    let hilfe = sampler_param::name(param_id).unwrap_or_else(|| name.to_string());
    resp.widget_info(|| egui::WidgetInfo::slider(true, wert, &hilfe));
    let p = ui.painter();
    p.text(pos2(rect.center().x, rect.top() + 5.0), Align2::CENTER_CENTER, name, theme::schrift(theme::FS_MIKRO), theme::t_3());
    let txt = format(wert);
    widgets::text_gekuerzt(
        p,
        Rect::from_min_max(pos2(rect.left(), rect.bottom() - 13.0), rect.max),
        Align2::CENTER_CENTER,
        &txt,
        theme::schrift(theme::FS_KLEIN),
        if gedimmt { theme::t_3() } else if resp.hovered() || resp.dragged() { theme::t_hi() } else { theme::t() },
    );
}

#[allow(clippy::too_many_arguments)]
fn zieh_wert_feld(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    name: &str,
    u: &Umfeld,
    param_id: u32,
    modell: &mut f64,
    format: impl Fn(f64) -> String,
) -> f32 {
    let ctx = ui.ctx().clone();
    let Some(b) = sampler_param::bereich(param_id) else { return rect.right() };
    let gezeigt = zeigen(&ctx, u.plugin_id, param_id, b.normiert(*modell));
    let mut v = gezeigt;
    let resp = ui.interact(rect, id, Sense::click_and_drag());
    if resp.hovered() || resp.dragged() {
        ctx.set_cursor_icon(CursorIcon::ResizeVertical);
    }
    if resp.dragged() {
        let fein = ctx.input(|i| i.modifiers.shift);
        let delta = (-resp.drag_delta().y as f64) / if fein { 420.0 } else { 140.0 };
        v = (v + delta).clamp(0.0, 1.0);
        *modell = b.wert(v);
        bedient(&ctx, &resp, u.plugin_id, param_id, gezeigt, v);
    }
    if resp.double_clicked() {
        v = b.normiert(b.standard);
        *modell = b.standard;
        bedient(&ctx, &resp, u.plugin_id, param_id, gezeigt, v);
    }
    let wert = b.wert(v);
    let z = theme::Zustand::von(&resp);
    let (bg, fg) = theme::knopf_farben(theme::Knopf::Normal, z);
    let p = ui.painter();
    p.rect_filled(rect, theme::ecke_m(), bg.unwrap_or(theme::ctl()));
    let txt = format(wert);
    widgets::text_gekuerzt(p, rect.shrink2(vec2(theme::abstand::XS, 0.0)), Align2::CENTER_CENTER, &txt, theme::schrift_medium(theme::FS_KLEIN), fg);
    resp.widget_info(|| egui::WidgetInfo::slider(true, wert, name));
    rect.right()
}

fn noten_feld(ui: &mut Ui, min: Pos2, id: Id, label: &str, note: &mut u8, u: &Umfeld, param_id: u32) -> f32 {
    let rect = Rect::from_min_size(min, vec2(84.0, theme::H_S));
    let mut v = *note as f64;
    let rechts = zieh_wert_feld(ui, rect, id, label, u, param_id, &mut v, |n| format!("{label} {}", notenname(n.round().clamp(0.0, 127.0) as u8)));
    *note = v.round().clamp(0.0, 127.0) as u8;
    rechts
}

#[allow(clippy::too_many_arguments)]
fn bipolar_balken(ui: &mut Ui, rect: Rect, id: Id, u: &Umfeld, param_id: u32, label: &str, wert: &mut f64, gedimmt: bool) {
    let ctx = ui.ctx().clone();
    let Some(b) = sampler_param::bereich(param_id) else { return };
    let gezeigt = zeigen(&ctx, u.plugin_id, param_id, b.normiert(*wert));
    let mut v = b.wert(gezeigt);
    let resp = ui.interact(rect, id, Sense::click_and_drag());
    if resp.dragged() {
        let fein = ctx.input(|i| i.modifiers.shift);
        let d = (resp.drag_delta().x as f64) / (rect.width().max(24.0) as f64 * if fein { 2.5 } else { 0.7 });
        v = (v + d * 2.0).clamp(-1.0, 1.0);
        *wert = v;
        bedient(&ctx, &resp, u.plugin_id, param_id, gezeigt, b.normiert(v));
    }
    if resp.double_clicked() {
        v = 0.0;
        *wert = 0.0;
        bedient(&ctx, &resp, u.plugin_id, param_id, gezeigt, b.normiert(0.0));
    }
    let p = ui.painter();
    let ppp = ui.pixels_per_point();
    p.rect_filled(rect, theme::ecke_s(), theme::well());
    let cx = theme::snap(rect.center().x, ppp);
    p.line_segment([pos2(cx, rect.top()), pos2(cx, rect.bottom())], theme::strich(ppp, theme::hair()));
    if v.abs() > 0.01 {
        let fx = cx + (v as f32) * (rect.width() * 0.5);
        let (x0, x1) = if fx >= cx { (cx, fx) } else { (fx, cx) };
        p.rect_filled(Rect::from_x_y_ranges(x0..=x1, (rect.top() + 1.0)..=(rect.bottom() - 1.0)), theme::ecke_s(), if gedimmt { theme::t_3() } else { theme::akzent() });
    }
    let txt = if label.is_empty() {
        format!("{:+}%", (v * 100.0).round() as i32)
    } else {
        format!("{label} {:+}%", (v * 100.0).round() as i32)
    };
    p.text(rect.center(), Align2::CENTER_CENTER, txt, theme::schrift(theme::FS_MIKRO), if gedimmt { theme::t_3() } else { theme::t_hi() });
}

#[allow(clippy::too_many_arguments)]
fn auto_schalter(ui: &mut Ui, rect: Rect, id: Id, text: &str, hilfe: &str, u: &Umfeld, param_id: u32, wert: &mut bool) {
    let ctx = ui.ctx().clone();
    let gezeigt = zeigen(&ctx, u.plugin_id, param_id, if *wert { 1.0 } else { 0.0 });
    let an = gezeigt >= 0.5;
    let resp = bedien::schalter(ui, rect, id, text, hilfe, an);
    if resp.clicked() {
        let neu = !an;
        *wert = neu;
        bedient(&ctx, &resp, u.plugin_id, param_id, gezeigt, if neu { 1.0 } else { 0.0 });
    }
}

fn zeit_kurz(ms: f64) -> String {
    if ms < 0.5 {
        "0 ms".into()
    } else if ms >= 1000.0 {
        format!("{} s", theme::zahl(ms / 1000.0, 2))
    } else {
        format!("{} ms", ms.round() as i32)
    }
}

fn freq_kurz(hz: f64) -> String {
    if hz >= 1000.0 {
        format!("{} kHz", theme::zahl(hz / 1000.0, 1))
    } else {
        format!("{} Hz", hz.round() as i32)
    }
}

// ---------------------------------------------------------------------------
// Kurzfassung in der Geräte-Kette (`geraete.rs`)
// ---------------------------------------------------------------------------

pub fn kurz(ui: &mut Ui, rect: Rect, e: &mut SamplerEinstellung, u: &Umfeld) {
    let ctx = ui.ctx().clone();
    let p = ui.painter().clone();
    let ppp = ui.pixels_per_point();
    let r = if rect.width() > KURZ_BREITE - 4.0 { rect.shrink2(vec2(theme::abstand::M, theme::abstand::XS)) } else { rect };
    if r.height() < 36.0 {
        return;
    }
    let id = Id::unique(("osynth-sampler-kurz", u.plugin_id));
    let gap = theme::abstand::S;
    let stimmen = u.geteilt.map(|g| g.anzeige.sampler.stimmen_aktiv.load(Ordering::Relaxed)).unwrap_or(0);
    let name = e
        .sample
        .as_ref()
        .map(|s| Path::new(&s.datei).file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| s.datei.clone()))
        .unwrap_or_else(|| "Sample laden …".into());

    // --- Kopfzeile: Modus-Umschalter + Sample-Name (klickbar) + aktive Stimmen
    let kopf_h = bedien::FELD_H;
    let mod_b = 222.0f32.min(r.width() * 0.54);
    let mod_r = Rect::from_min_size(r.min, vec2(mod_b, kopf_h));
    if let Some(i) = bedien::umschalter(ui, mod_r, id.with("modus"), "Kette Modus", &SamplerModus::NAMEN, e.modus.index()) {
        e.modus = SamplerModus::aus_index(i);
    }
    let stim_b = if stimmen > 0 { 42.0 } else { 0.0 };
    let sample_r = Rect::from_min_max(pos2(mod_r.right() + gap, r.top()), pos2(r.right() - stim_b, r.top() + kopf_h));
    let sample_resp = ui.interact(sample_r, id.with("sample"), Sense::click());
    sample_resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Kette Sample laden"));
    let sz = theme::Zustand::von(&sample_resp);
    let (sbg, sfg) = theme::knopf_farben(theme::Knopf::Normal, sz);
    p.rect_filled(sample_r, theme::ecke_m(), if e.sample.is_some() { sbg.unwrap_or(theme::well()) } else { sbg.unwrap_or(theme::ctl()) });
    widgets::text_gekuerzt(
        &p,
        sample_r.shrink2(vec2(theme::abstand::M, 0.0)),
        Align2::LEFT_CENTER,
        &name,
        theme::schrift(theme::FS_NEBEN),
        if e.sample.is_some() && !u.umgangen { sfg } else { theme::t_3() },
    );
    if sample_resp.clicked() {
        aktion_melden(&ctx, SamplerAktion::Dateidialog { plugin_id: u.plugin_id.to_string(), art: ImportArt::Original });
    }
    if stimmen > 0 {
        p.text(pos2(r.right(), r.top() + kopf_h * 0.5), Align2::RIGHT_CENTER, format!("{stimmen} St."), theme::schrift_medium(theme::FS_KLEIN), theme::akzent());
    }

    // --- Wie viele Reglerreihen passen?
    let reihe2 = r.height() >= 134.0;
    let reihe1 = r.height() >= 104.0;
    let vgap = if reihe2 && r.height() < 164.0 { theme::abstand::XS } else { gap };
    let unten_h = if reihe2 {
        2.0 * bedien::REGLER_H + 2.0 * vgap
    } else if reihe1 {
        bedien::REGLER_H + vgap
    } else {
        0.0
    };

    // --- Interaktive Wellenform (Start/Ende ziehen; Sample-Ablage übernimmt `kurz_ablage_pruefen` auf der ganzen Karte)
    let wf_r = Rect::from_min_max(pos2(r.left(), mod_r.bottom() + vgap), pos2(r.right(), (r.bottom() - unten_h).max(mod_r.bottom() + vgap + 24.0)));
    let wf_resp = ui.interact(wf_r, id.with("welle"), Sense::click_and_drag());
    wf_resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Kette Sampler Wellenform"));
    p.rect_filled(wf_r, theme::ecke_m(), theme::well());

    let kontext = kontext_lesen(&ctx);
    let uebersicht = e.sample.as_ref().and_then(|s| wellenform_laden(&ctx, &s.inhalt, || (kontext.sample_pfad)(s)));
    if e.sample.is_some() {
        let x_von = |t: f64| wf_r.left() + (t.clamp(0.0, 1.0) as f32) * wf_r.width();
        let t_von = |x: f32| ((x - wf_r.left()) / wf_r.width().max(1.0)).clamp(0.0, 1.0) as f64;
        if let Some(u_wf) = uebersicht {
            let spalten = (wf_r.width() as usize).clamp(1, 500);
            let cy = wf_r.center().y;
            let amp = wf_r.height() * 0.44;
            for px in 0..spalten {
                let ta = px as f64 / spalten as f64;
                let tb = (px + 1) as f64 / spalten as f64;
                let (lo, hi) = u_wf.min_max_bereich(0, ta, tb);
                let aktiv = tb >= e.start && ta <= e.ende && !u.umgangen;
                let x = wf_r.left() + px as f32 + 0.5;
                let y0 = (cy - hi * amp).clamp(wf_r.top(), wf_r.bottom());
                let y1 = (cy - lo * amp).clamp(wf_r.top(), wf_r.bottom()).max(y0 + 1.0);
                p.line_segment([pos2(x, y0), pos2(x, y1)], theme::strich(ppp, if aktiv { theme::sampler_welle() } else { theme::sampler_welle_aus() }));
            }
        }
        let sx = theme::snap(x_von(e.start), ppp);
        let ex = theme::snap(x_von(e.ende), ppp);
        if sx > wf_r.left() {
            p.rect_filled(Rect::from_min_max(wf_r.min, pos2(sx, wf_r.bottom())), 0.0, theme::SAMPLER_FADE_BG);
        }
        if ex < wf_r.right() {
            p.rect_filled(Rect::from_min_max(pos2(ex, wf_r.top()), wf_r.max), 0.0, theme::SAMPLER_FADE_BG);
        }
        p.line_segment([pos2(sx, wf_r.top()), pos2(sx, wf_r.bottom())], theme::strich_stark(ppp, theme::akzent()));
        p.line_segment([pos2(ex, wf_r.top()), pos2(ex, wf_r.bottom())], theme::strich_stark(ppp, theme::akzent()));
        // Live-Abspielköpfe
        if let Some(g) = u.geteilt {
            for kopf in &g.anzeige.sampler.abspielkoepfe {
                let pos = kopf.lesen() as f64;
                if (0.0..=1.0).contains(&pos) {
                    let x = theme::snap(x_von(pos), ppp);
                    p.line_segment([pos2(x, wf_r.top()), pos2(x, wf_r.bottom())], theme::strich_stark(ppp, theme::t_hi()));
                }
            }
        }
        // Start / Ende direkt ziehen
        let maus = ctx.pointer_latest_pos();
        let z_id = id.with("marker");
        if wf_resp.hovered() && let Some(pos) = maus && ((pos.x - sx).abs() <= 8.0 || (pos.x - ex).abs() <= 8.0) {
            ctx.set_cursor_icon(CursorIcon::ResizeHorizontal);
        }
        if wf_resp.drag_started() && let Some(pos) = wf_resp.interact_pointer_pos() {
            let ds = (pos.x - sx).abs();
            let de = (pos.x - ex).abs();
            if ds.min(de) <= 10.0 {
                ctx.data_mut(|d| d.insert_temp(z_id, ds <= de));
            }
        }
        if wf_resp.dragged() && let (Some(ist_start), Some(pos)) = (ctx.data(|d| d.get_temp::<bool>(z_id)), maus) {
            ctx.set_cursor_icon(CursorIcon::ResizeHorizontal);
            let t = t_von(pos.x);
            if ist_start {
                let alt = e.start;
                e.start = t.min((e.ende - 0.002).max(0.0));
                bedient(&ctx, &wf_resp, u.plugin_id, sampler_param::START, alt, e.start);
            } else {
                let alt = e.ende;
                e.ende = t.max((e.start + 0.002).min(1.0));
                bedient(&ctx, &wf_resp, u.plugin_id, sampler_param::ENDE, alt, e.ende);
            }
        }
        if wf_resp.drag_stopped() {
            ctx.data_mut(|d| d.remove::<bool>(z_id));
        }
    } else {
        p.text(wf_r.center(), Align2::CENTER_CENTER, "Sample ablegen oder klicken", theme::schrift(theme::FS_KLEIN), theme::t_3());
        if wf_resp.clicked() {
            aktion_melden(&ctx, SamplerAktion::Dateidialog { plugin_id: u.plugin_id.to_string(), art: ImportArt::Original });
        }
    }

    // --- Reihe 1: Tonhöhe, Filter (An + Cutoff), Resonanz, Pegel
    let mut y = wf_r.bottom() + vgap;
    if reihe1 {
        let f_kn = 26.0;
        let sp = ((r.width() - f_kn - 4.0 - 3.0 * gap) / 4.0).max(80.0);
        let mut x = r.left();
        if let Some(b) = sampler_param::bereich(sampler_param::PITCH_GROB) {
            let a = bedien::regler(
                ui,
                Rect::from_min_size(pos2(x, y), vec2(sp, bedien::REGLER_H)),
                id.with("pitch"),
                &bedien::ReglerDaten {
                    plugin_id: u.plugin_id,
                    param_id: sampler_param::PITCH_GROB,
                    name: "Tonhöhe",
                    hilfe: "Kette Tonhöhe",
                    bereich: b,
                    modell: e.pitch_grob,
                    farbe: theme::knob_value(),
                    zweipolig: true,
                    gedimmt: u.umgangen,
                    ersatz: None,
                },
            );
            if let Some(w) = a.neu {
                e.pitch_grob = w.round();
            }
        }
        x += sp + gap;
        let f_r = Rect::from_min_size(pos2(x, y + (bedien::REGLER_H - bedien::FELD_H) * 0.5), vec2(f_kn, bedien::FELD_H));
        auto_schalter(ui, f_r, id.with("filter-an"), "F", "Kette Filter an", u, sampler_param::FILTER_AN, &mut e.filter_an);
        x += f_kn + 4.0;
        if let Some(b) = sampler_param::bereich(sampler_param::FILTER_CUTOFF) {
            let a = bedien::regler(
                ui,
                Rect::from_min_size(pos2(x, y), vec2(sp, bedien::REGLER_H)),
                id.with("cutoff"),
                &bedien::ReglerDaten {
                    plugin_id: u.plugin_id,
                    param_id: sampler_param::FILTER_CUTOFF,
                    name: "Filter",
                    hilfe: "Kette Filter",
                    bereich: b,
                    modell: e.filter_cutoff_hz,
                    farbe: theme::akzent(),
                    zweipolig: false,
                    gedimmt: !e.filter_an || u.umgangen,
                    ersatz: None,
                },
            );
            if let Some(w) = a.neu {
                e.filter_cutoff_hz = w;
            }
        }
        x += sp + gap;
        if let Some(b) = sampler_param::bereich(sampler_param::FILTER_RESO) {
            let a = bedien::regler(
                ui,
                Rect::from_min_size(pos2(x, y), vec2(sp, bedien::REGLER_H)),
                id.with("reso"),
                &bedien::ReglerDaten {
                    plugin_id: u.plugin_id,
                    param_id: sampler_param::FILTER_RESO,
                    name: "Resonanz",
                    hilfe: "Kette Resonanz",
                    bereich: b,
                    modell: e.filter_reso,
                    farbe: theme::akzent(),
                    zweipolig: false,
                    gedimmt: !e.filter_an || u.umgangen,
                    ersatz: None,
                },
            );
            if let Some(w) = a.neu {
                e.filter_reso = w;
            }
        }
        x += sp + gap;
        if let Some(b) = sampler_param::bereich(sampler_param::AMP_PEGEL) {
            let a = bedien::regler(
                ui,
                Rect::from_min_size(pos2(x, y), vec2((r.right() - x).max(70.0), bedien::REGLER_H)),
                id.with("pegel"),
                &bedien::ReglerDaten {
                    plugin_id: u.plugin_id,
                    param_id: sampler_param::AMP_PEGEL,
                    name: "Pegel",
                    hilfe: "Kette Pegel",
                    bereich: b,
                    modell: e.amp_pegel_db,
                    farbe: theme::knob_value(),
                    zweipolig: true,
                    gedimmt: u.umgangen,
                    ersatz: None,
                },
            );
            if let Some(w) = a.neu {
                e.amp_pegel_db = (w * 10.0).round() / 10.0;
            }
        }
        y += bedien::REGLER_H + vgap;
    }

    // --- Reihe 2: Amp-Hüllkurve (Attack, Decay, Sustain, Release)
    if reihe2 {
        let sp = ((r.width() - 3.0 * gap) / 4.0).max(80.0);
        let mut x = r.left();
        let felder: [(&str, &str, &str, u32, f64); 4] = [
            ("att", "Attack", "Kette Attack", sampler_param::env(2, sampler_param::ENV_ATTACK), e.amp_env.attack_ms),
            ("dec", "Decay", "Kette Decay", sampler_param::env(2, sampler_param::ENV_DECAY), e.amp_env.decay_ms),
            ("sus", "Sustain", "Kette Sustain", sampler_param::env(2, sampler_param::ENV_SUSTAIN), e.amp_env.sustain),
            ("rel", "Release", "Kette Release", sampler_param::env(2, sampler_param::ENV_RELEASE), e.amp_env.release_ms),
        ];
        for (i, (salt, lbl, hilfe, pid, val)) in felder.into_iter().enumerate() {
            if let Some(b) = sampler_param::bereich(pid) {
                let a = bedien::regler(
                    ui,
                    Rect::from_min_size(pos2(x, y), vec2(sp, bedien::REGLER_H)),
                    id.with(salt),
                    &bedien::ReglerDaten {
                        plugin_id: u.plugin_id,
                        param_id: pid,
                        name: lbl,
                        hilfe,
                        bereich: b,
                        modell: val,
                        farbe: theme::knob_value(),
                        zweipolig: false,
                        gedimmt: u.umgangen,
                        ersatz: None,
                    },
                );
                if let Some(w) = a.neu {
                    match i {
                        0 => e.amp_env.attack_ms = w,
                        1 => e.amp_env.decay_ms = w,
                        2 => e.amp_env.sustain = w,
                        _ => e.amp_env.release_ms = w,
                    }
                }
            }
            x += sp + gap;
        }
    }
}

#[cfg(test)]
mod decoder_sicherheit_tests {
    use super::*;

    #[test]
    fn sample_puffer_waechst_bei_stereo_blockgroessenwechsel() {
        use symphonia::core::audio::{AudioBuffer, AudioBufferRef, Channels, Signal, SignalSpec};
        let spec = SignalSpec::new(48_000, Channels::FRONT_LEFT | Channels::FRONT_RIGHT);
        let mut puf = None;

        let mut b1 = AudioBuffer::<f32>::new(1024, spec);
        b1.render_reserved(Some(1024));
        let r1 = AudioBufferRef::F32(std::borrow::Cow::Borrowed(&b1));
        let sb1 = sample_puffer_bereiten(&mut puf, &r1, 2).unwrap();
        assert_eq!(sb1.capacity(), 2048);
        sb1.copy_interleaved_ref(r1);

        let mut b2 = AudioBuffer::<f32>::new(2048, spec);
        b2.render_reserved(Some(2048));
        b2.chan_mut(0).fill(0.75);
        b2.chan_mut(1).fill(-0.75);
        let r2 = AudioBufferRef::F32(std::borrow::Cow::Borrowed(&b2));
        let sb2 = sample_puffer_bereiten(&mut puf, &r2, 2).unwrap();
        assert!(sb2.capacity() >= 4096);
        sb2.copy_interleaved_ref(r2);
        assert_eq!(sb2.samples().len(), 4096);
        assert_eq!(sb2.samples()[0], 0.75);
        assert_eq!(sb2.samples()[1], -0.75);
    }

    #[test]
    fn symphonia_streaming_grenze_bricht_frueh_ab() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("lang.flac");
        crate::testaudio::flac(&p, 48_000, 12_288, crate::testaudio::sinus(48_000, 440.0, 0.25));
        assert!(symphonia_zu_pcm_mit_grenze(&p, 8_192).is_err());
        assert!(symphonia_zu_pcm_mit_grenze(&p, 12_288).is_ok());
    }

    #[test]
    fn streaming_uebersicht_weist_feindliche_wav_header_ab() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("bad.wav");
        let wav_44 = |channels: u16, sample_rate: u32, bits: u16| -> Vec<u8> {
            let block_align = channels.saturating_mul(bits / 8).max(1);
            let byte_rate = sample_rate.saturating_mul(block_align as u32);
            let mut d = Vec::with_capacity(44);
            d.extend_from_slice(b"RIFF");
            d.extend_from_slice(&36u32.to_le_bytes());
            d.extend_from_slice(b"WAVEfmt ");
            d.extend_from_slice(&16u32.to_le_bytes());
            d.extend_from_slice(&1u16.to_le_bytes());
            d.extend_from_slice(&channels.to_le_bytes());
            d.extend_from_slice(&sample_rate.to_le_bytes());
            d.extend_from_slice(&byte_rate.to_le_bytes());
            d.extend_from_slice(&block_align.to_le_bytes());
            d.extend_from_slice(&bits.to_le_bytes());
            d.extend_from_slice(b"data");
            d.extend_from_slice(&0u32.to_le_bytes());
            d
        };
        std::fs::write(&p, wav_44(1, u32::MAX, 16)).unwrap();
        assert!(datei_zu_stereo(&p).is_err());
        std::fs::write(&p, wav_44(65, 48_000, 16)).unwrap();
        assert!(datei_zu_stereo(&p).is_err());
        std::fs::write(&p, wav_44(1, 48_000, 128)).unwrap();
        assert!(datei_zu_stereo(&p).is_err());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn datei_zu_stereo_streaming_entspricht_aus_pcm() {
        let tmp = tempfile::tempdir().unwrap();
        // 1) 16-Bit Stereo WAV
        let p16 = tmp.path().join("stereo16.wav");
        let spec16 = hound::WavSpec { channels: 2, sample_rate: 48_000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        {
            let mut w = hound::WavWriter::create(&p16, spec16).unwrap();
            for i in 0..10_000usize {
                let l = (((i * 7) % 500) as i32 - 250) * 120;
                let r = (((i * 11) % 400) as i32 - 200) * 140;
                w.write_sample(l as i16).unwrap();
                w.write_sample(r as i16).unwrap();
            }
            w.finalize().unwrap();
        }
        let (rate, l, r) = datei_zu_pcm(&p16).unwrap();
        let ref_u = StereoUebersicht::aus_pcm(rate, &l, &r);
        let str_u = datei_zu_stereo(&p16).unwrap();
        assert_eq!(str_u.abtastrate, ref_u.abtastrate);
        assert_eq!(str_u.frames, ref_u.frames);
        assert_eq!(str_u.stereo, ref_u.stereo);
        assert_eq!(str_u.min_l, ref_u.min_l);
        assert_eq!(str_u.max_l, ref_u.max_l);
        assert_eq!(str_u.min_r, ref_u.min_r);
        assert_eq!(str_u.max_r, ref_u.max_r);

        // 2) 32-Bit Float Stereo WAV
        let pf = tmp.path().join("stereo32f.wav");
        let specf = hound::WavSpec { channels: 2, sample_rate: 44_100, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
        {
            let mut w = hound::WavWriter::create(&pf, specf).unwrap();
            for i in 0..8_192usize {
                let t = i as f32 / 44_100.0;
                w.write_sample((t * 440.0).sin() * 0.7).unwrap();
                w.write_sample((t * 880.0).cos() * 0.4).unwrap();
            }
            w.finalize().unwrap();
        }
        let (rate_f, lf, rf) = datei_zu_pcm(&pf).unwrap();
        let ref_f = StereoUebersicht::aus_pcm(rate_f, &lf, &rf);
        let str_f = datei_zu_stereo(&pf).unwrap();
        assert_eq!(str_f.frames, ref_f.frames);
        assert_eq!(str_f.stereo, ref_f.stereo);
        assert_eq!(str_f.min_l, ref_f.min_l);
        assert_eq!(str_f.max_r, ref_f.max_r);
    }

    #[test]
    fn zuruecksetzen_leert_wellencache() {
        let ctx = egui::Context::default();
        let inhalt = Inhalt::von_bytes(b"sampler-cache-test");
        uebersicht_eintragen(&ctx, inhalt.clone(), &[0.0, 0.5], &[0.0, -0.5], 48_000);
        let c1 = cache_holen(&ctx);
        assert!(c1.lock().unwrap().eintraege.contains_key(&inhalt));
        zuruecksetzen(&ctx);
        let c2 = cache_holen(&ctx);
        assert!(!c2.lock().unwrap().eintraege.contains_key(&inhalt));
    }
}
