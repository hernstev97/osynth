//! # OSYNTH Modular (`OSY-233`, Welle 1)
//!
//! Sample-genaue, polyphone (1–8 Stimmen), rückkopplungsfähige Eurorack-Patch-Engine mit 11
//! Kern-Modulen, lockfreiem Topologie- & Parameter-Tausch (`ModularBruecke`), Zero-Alloc im
//! Audio-Callback, Denormal-Schutz, NaN/Inf-Selbstheilung und Blockgrößen-Invarianz bis Block 1.
use crate::bausteine::denormal;
use crate::bausteine::glaettung::{Rampe, db_zu_faktor_schnell};
use crate::{Anzeige, AtomF32, Geraet};
use osynth_modell::modular::{
    MODULAR_MAX_MODULE, MODULAR_MAX_PARAMS, MODULAR_MAX_PORTS, MODULAR_MAX_STIMMEN, ModulArt,
    ModularEinstellung, ModularStimmen, modular_param,
};
use std::any::Any;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

pub mod module;
pub mod plan;

pub use plan::{ModularBruecke, PatchPlan};

use module::{AdaaSoft, DcBlocker, ModulZustand, SampleKontext};

/// Länge des lockfreien Oszilloskop-Ringpuffers für das `Mini-Scope`-Modul.
pub const MODULAR_SCOPE_N: usize = 512;

/// Echtzeit-Anzeige für das Eurorack-Fenster und die Inline-Karte (Audio-Thread schreibt, UI liest).
/// Puffer werden nur für `EigenArt::Modular` angelegt (0 Bytes Overhead bei anderen Geräten).
pub struct ModularAnzeige {
    /// Lockfreier Dual-Trace / X-Y-Ringpuffer des Mini-Scope (`MODULAR_SCOPE_N` Samples)
    pub scope_x: Box<[AtomF32]>,
    pub scope_y: Box<[AtomF32]>,
    pub scope_zeiger: AtomicU64,
    /// Aktivitätspegel (0…1) je Modul-Slot und Ausgangsport (`slot * MODULAR_MAX_PORTS + port`)
    pub port_aktiv: Box<[AtomF32]>,
    /// Ausgangs-Spitzen links/rechts (linear, `tauschen(0.0)`)
    pub aus_spitze: [AtomF32; 2],
    /// Aktuell aktive Stimmen (0..=8)
    pub stimmen_aktiv: AtomicU32,
    /// `true`, solange hörbares Signal oder aktive Stimmen laufen (0-Hz-Idle bei `false`!)
    pub signal_aktiv: AtomicBool,
}

impl ModularAnzeige {
    pub fn neu(aktivieren: bool) -> Self {
        let scope_len = if aktivieren { MODULAR_SCOPE_N } else { 0 };
        let port_len = if aktivieren { MODULAR_MAX_MODULE * MODULAR_MAX_PORTS } else { 0 };
        ModularAnzeige {
            scope_x: (0..scope_len).map(|_| AtomF32::neu(0.0)).collect(),
            scope_y: (0..scope_len).map(|_| AtomF32::neu(0.0)).collect(),
            scope_zeiger: AtomicU64::new(0),
            port_aktiv: (0..port_len).map(|_| AtomF32::neu(0.0)).collect(),
            aus_spitze: [AtomF32::neu(0.0), AtomF32::neu(0.0)],
            stimmen_aktiv: AtomicU32::new(0),
            signal_aktiv: AtomicBool::new(false),
        }
    }

    #[inline]
    pub fn scope_schieben(&self, x: f32, y: f32) {
        if self.scope_x.is_empty() {
            return;
        }
        let idx = self.scope_zeiger.load(Ordering::Relaxed);
        let slot = (idx as usize) % MODULAR_SCOPE_N;
        self.scope_x[slot].setzen(x);
        self.scope_y[slot].setzen(y);
        self.scope_zeiger.store(idx.wrapping_add(1), Ordering::Release);
    }

    /// Kopiert die letzten `MODULAR_SCOPE_N` `(x, y)`-Punkte in zeitlicher Reihenfolge (alt → neu).
    pub fn scope_lesen(&self, ziel: &mut [(f32, f32); MODULAR_SCOPE_N]) -> usize {
        if self.scope_x.is_empty() {
            ziel.fill((0.0, 0.0));
            return 0;
        }
        let ende = self.scope_zeiger.load(Ordering::Acquire);
        let start = ende.saturating_sub(MODULAR_SCOPE_N as u64);
        let anzahl = (ende - start) as usize;
        let offset = MODULAR_SCOPE_N - anzahl;
        for item in &mut ziel[..offset] {
            *item = (0.0, 0.0);
        }
        for i in 0..anzahl {
            let slot = ((start + i as u64) as usize) % MODULAR_SCOPE_N;
            ziel[offset + i] = (self.scope_x[slot].lesen(), self.scope_y[slot].lesen());
        }
        anzahl
    }

    #[inline]
    pub fn port_aktiv_lesen(&self, slot: usize, port: usize) -> f32 {
        let idx = slot * MODULAR_MAX_PORTS + port;
        self.port_aktiv.get(idx).map(|a| a.lesen()).unwrap_or(0.0)
    }
}

/// Eine einzelne Stimme mit komplett eigenem Modul- & Patch-Zustand (transparent polyphone Kabel).
struct Stimme {
    aktiv: bool,
    note: u8,
    taste_unten: bool,
    sustain_haelt: bool,
    alter: u64,
    anschlag: f64,
    trig_rest: u32,
    stille_zaehler: u32,
    module: [ModulZustand; MODULAR_MAX_MODULE],
    modul_ids: [u32; MODULAR_MAX_MODULE],
    aus_aktuell: [[f64; MODULAR_MAX_PORTS]; MODULAR_MAX_MODULE],
    aus_vorher: [[f64; MODULAR_MAX_PORTS]; MODULAR_MAX_MODULE],
}

impl Stimme {
    fn neu(sr: f64, stimme_idx: usize, plan: &PatchPlan) -> Self {
        let module = std::array::from_fn(|slot| {
            let art = if slot < plan.anzahl { plan.modul_arten[slot] } else { ModulArt::MidiCv };
            let saat = ((stimme_idx as u64 + 1) << 32) ^ ((slot as u64 + 1) * 0x9E37_79B9);
            let mut m = ModulZustand::neu(art, sr, saat);
            if slot < plan.anzahl {
                m.params_setzen(&plan.start_params[slot]);
                m.einrasten();
            }
            m
        });
        Stimme {
            aktiv: false,
            note: 60,
            taste_unten: false,
            sustain_haelt: false,
            alter: 0,
            anschlag: 0.8,
            trig_rest: 0,
            stille_zaehler: 0,
            module,
            modul_ids: plan.modul_ids,
            aus_aktuell: [[0.0; MODULAR_MAX_PORTS]; MODULAR_MAX_MODULE],
            aus_vorher: [[0.0; MODULAR_MAX_PORTS]; MODULAR_MAX_MODULE],
        }
    }

    /// Übernimmt einen neuen Patch-Plan ohne Allokation und rettet dabei die DSP-Zustände
    /// unveränderter Module anhand ihrer stabilen `modul_id`.
    fn plan_uebernehmen(
        &mut self,
        plan: &PatchPlan,
        sr: f64,
        stimme_idx: usize,
        scratch_mod: &mut [ModulZustand; MODULAR_MAX_MODULE],
        scratch_ids: &mut [u32; MODULAR_MAX_MODULE],
        scratch_aus: &mut [[f64; MODULAR_MAX_PORTS]; MODULAR_MAX_MODULE],
    ) {
        for s in 0..MODULAR_MAX_MODULE {
            scratch_mod[s] = self.module[s].clone();
            scratch_ids[s] = self.modul_ids[s];
            scratch_aus[s] = self.aus_vorher[s];
        }
        self.aus_aktuell = [[0.0; MODULAR_MAX_PORTS]; MODULAR_MAX_MODULE];
        self.aus_vorher = [[0.0; MODULAR_MAX_PORTS]; MODULAR_MAX_MODULE];
        self.modul_ids = [0; MODULAR_MAX_MODULE];

        for slot in 0..plan.anzahl {
            let ziel_id = plan.modul_ids[slot];
            let ziel_art = plan.modul_arten[slot];
            self.modul_ids[slot] = ziel_id;
            // Vorherigen Zustand derselben Modul-ID & -Art übernehmen (knackfreies Hot-Patching!)
            let gefunden = (0..MODULAR_MAX_MODULE)
                .find(|&alt| scratch_ids[alt] == ziel_id && ziel_id != 0 && scratch_mod[alt].art() == ziel_art);
            if let Some(alt_slot) = gefunden {
                self.module[slot] = scratch_mod[alt_slot].clone();
                self.aus_vorher[slot] = scratch_aus[alt_slot];
                self.module[slot].params_setzen(&plan.start_params[slot]);
            } else {
                let saat = ((stimme_idx as u64 + 1) << 32) ^ ((ziel_id as u64 + 1) * 0x9E37_79B9);
                let mut m = ModulZustand::neu(ziel_art, sr, saat);
                m.params_setzen(&plan.start_params[slot]);
                m.einrasten();
                self.module[slot] = m;
            }
        }
    }

    fn zuruecksetzen(&mut self, n: usize) {
        self.aktiv = false;
        self.taste_unten = false;
        self.sustain_haelt = false;
        self.trig_rest = 0;
        self.stille_zaehler = 0;
        self.aus_aktuell = [[0.0; MODULAR_MAX_PORTS]; MODULAR_MAX_MODULE];
        self.aus_vorher = [[0.0; MODULAR_MAX_PORTS]; MODULAR_MAX_MODULE];
        for slot in 0..n {
            self.module[slot].zuruecksetzen();
        }
    }

    fn hat_laufende_huellkurve(&self, n: usize) -> bool {
        for slot in 0..n {
            if let ModulZustand::Adsr(a) = &self.module[slot]
                && a.ist_aktiv()
            {
                return true;
            }
        }
        false
    }
}

/// Mono-Noten-Stapel (Last-Note-Priority im Mono-Modus, feste Größe ohne Allokation).
#[derive(Clone, Copy, Debug)]
struct MonoStapel {
    noten: [(u8, f64); 16],
    anzahl: usize,
}

impl Default for MonoStapel {
    fn default() -> Self {
        MonoStapel { noten: [(60, 0.8); 16], anzahl: 0 }
    }
}

impl MonoStapel {
    fn druck(&mut self, note: u8, vel: f64) {
        self.los(note);
        if self.anzahl < self.noten.len() {
            self.noten[self.anzahl] = (note, vel);
            self.anzahl += 1;
        } else {
            self.noten.copy_within(1.., 0);
            self.noten[self.noten.len() - 1] = (note, vel);
        }
    }

    fn los(&mut self, note: u8) {
        if let Some(pos) = (0..self.anzahl).find(|&i| self.noten[i].0 == note) {
            for i in pos..self.anzahl - 1 {
                self.noten[i] = self.noten[i + 1];
            }
            self.anzahl -= 1;
        }
    }

    fn oberste(&self) -> Option<(u8, f64)> {
        (self.anzahl > 0).then(|| self.noten[self.anzahl - 1])
    }

    fn leeren(&mut self) {
        self.anzahl = 0;
    }
}

/// Rechnende Instanz von **OSYNTH Modular** (implementiert [`Geraet`]).
pub struct Modular {
    sr: f64,
    bpm: f64,
    bruecke: Option<Arc<ModularBruecke>>,
    plan: Box<PatchPlan>,
    muell_ring: [Option<Box<dyn Any + Send>>; 4],
    param_version_gesehen: u64,
    selbstlaeufer: bool,
    max_stimmen: usize,
    master_db_rampe: Rampe,
    stimmen: Box<[Stimme; MODULAR_MAX_STIMMEN]>,
    // Pre-allozierte Scratch-Puffer für knackfreien, allokationsfreien Plan-Tausch
    scratch_mod: Box<[ModulZustand; MODULAR_MAX_MODULE]>,
    scratch_ids: [u32; MODULAR_MAX_MODULE],
    scratch_aus: [[f64; MODULAR_MAX_PORTS]; MODULAR_MAX_MODULE],
    // MIDI-Globalzustand
    alter_zaehler: u64,
    sustain_pedal: bool,
    modwheel: f64,
    pitchbend: f64,
    aftertouch: f64,
    mono_stapel: MonoStapel,
    // Ausgangsstufe (Polyphone Summe: ADAA1-Soft-Clipper + DC-Blocker + Plan-Tausch-Blende)
    clip_l: AdaaSoft,
    clip_r: AdaaSoft,
    dc_l: DcBlocker,
    dc_r: DcBlocker,
    letztes_l: f64,
    letztes_r: f64,
    tausch_blende: f64,
    tausch_schritt: f64,
    tausch_alt_l: f64,
    tausch_alt_r: f64,
    // Scope-Abtastteiler (sample-genau, blockgrößen-unabhängig)
    scope_teiler_zaehler: u32,
}

impl Modular {
    /// Legt eine neue Instanz außerhalb des Audio-Threads an (reserviert alle Puffer vorab).
    pub fn neu(abtastrate: f64, bruecke: Option<Arc<ModularBruecke>>) -> Self {
        let sr = if abtastrate.is_finite() { abtastrate.max(1000.0) } else { 48_000.0 };
        let initial_plan = bruecke
            .as_deref()
            .and_then(|b| b.plan_holen())
            .unwrap_or_else(|| Box::new(PatchPlan::kompilieren(&ModularEinstellung::default())));
        let param_ver = bruecke.as_deref().map(|b| b.param_version()).unwrap_or(0);
        let selbst = bruecke.as_deref().is_some_and(|b| b.ist_selbstlaeufer());

        let stimmen = Box::new(std::array::from_fn(|i| Stimme::neu(sr, i, &initial_plan)));
        let scratch_mod = Box::new(std::array::from_fn(|_| ModulZustand::neu(ModulArt::MidiCv, sr, 1)));

        let mut m = Modular {
            sr,
            bpm: 120.0,
            bruecke,
            plan: initial_plan,
            muell_ring: [None, None, None, None],
            param_version_gesehen: param_ver,
            selbstlaeufer: selbst,
            max_stimmen: ModularStimmen::default().anzahl(),
            master_db_rampe: Rampe::neu(0.0, 0.010, sr),
            stimmen,
            scratch_mod,
            scratch_ids: [0; MODULAR_MAX_MODULE],
            scratch_aus: [[0.0; MODULAR_MAX_PORTS]; MODULAR_MAX_MODULE],
            alter_zaehler: 0,
            sustain_pedal: false,
            modwheel: 0.0,
            pitchbend: 0.0,
            aftertouch: 0.0,
            mono_stapel: MonoStapel::default(),
            clip_l: AdaaSoft::default(),
            clip_r: AdaaSoft::default(),
            dc_l: DcBlocker::neu(sr),
            dc_r: DcBlocker::neu(sr),
            letztes_l: 0.0,
            letztes_r: 0.0,
            tausch_blende: 0.0,
            tausch_schritt: 1.0 / (0.004 * sr).max(1.0),
            tausch_alt_l: 0.0,
            tausch_alt_r: 0.0,
            scope_teiler_zaehler: 0,
        };
        if m.selbstlaeufer {
            m.stimmen[0].aktiv = true;
        }
        m
    }

    fn muell_ablegen(&mut self, alt: Box<PatchPlan>) {
        let obj: Box<dyn Any + Send> = alt;
        for platz in &mut self.muell_ring {
            if platz.is_none() {
                *platz = Some(obj);
                return;
            }
        }
        // Notfall-Fallback nur bei >4 Topologiewechseln vor einem `muell_abholen`
        self.muell_ring[0] = Some(obj);
    }

    /// Übernimmt neue Topologie-Pläne und Parameter-Änderungen lockfrei aus der Brücke.
    fn bruecke_abgleichen(&mut self, einrasten: bool) {
        let Some(b) = self.bruecke.clone() else {
            return;
        };
        self.selbstlaeufer = b.ist_selbstlaeufer();

        // 1. Neuer Patch-Plan?
        if let Some(neu_plan) = b.plan_holen() {
            for v in 0..MODULAR_MAX_STIMMEN {
                self.stimmen[v].plan_uebernehmen(
                    &neu_plan,
                    self.sr,
                    v,
                    &mut self.scratch_mod,
                    &mut self.scratch_ids,
                    &mut self.scratch_aus,
                );
            }
            let alt = std::mem::replace(&mut self.plan, neu_plan);
            self.muell_ablegen(alt);
            // 4-ms-Überblendung gegen Knackser beim Stecken/Ziehen von Kabeln
            if !einrasten {
                self.tausch_alt_l = self.letztes_l;
                self.tausch_alt_r = self.letztes_r;
                self.tausch_blende = 1.0;
            }
        }

        // 2. Modul-Parameter geändert? (Zero-Alloc!)
        let ver = b.param_version();
        if ver != self.param_version_gesehen || einrasten {
            self.param_version_gesehen = ver;
            let n = self.plan.anzahl;
            let mut p_buf = [0.0f64; MODULAR_MAX_PARAMS];
            for slot in 0..n {
                let p_anz = self.plan.modul_arten[slot].parameter().len().min(MODULAR_MAX_PARAMS);
                for p in 0..p_anz {
                    p_buf[p] = b.param_lesen(slot, p);
                }
                for v in 0..MODULAR_MAX_STIMMEN {
                    self.stimmen[v].module[slot].params_setzen(&p_buf);
                    if einrasten {
                        self.stimmen[v].module[slot].einrasten();
                    }
                }
            }
        }

        if self.selbstlaeufer {
            self.stimmen[0].aktiv = true;
        }
    }

    /// Liest die `retrig`-Einstellung des ersten `MIDI→CV`-Moduls (Standard: `true`).
    fn midi_retrig_aktiv(&self) -> bool {
        for slot in 0..self.plan.anzahl {
            if self.plan.modul_arten[slot] == ModulArt::MidiCv {
                return self.bruecke.as_deref().map(|b| b.param_lesen(slot, 3) >= 0.5).unwrap_or(true);
            }
        }
        true
    }

    fn note_an(&mut self, note: u8, vel: f64) {
        let trig_len = (0.001 * self.sr).max(1.0) as u32;
        self.alter_zaehler = self.alter_zaehler.wrapping_add(1);
        let alter = self.alter_zaehler;

        if self.max_stimmen <= 1 {
            let war_unten = self.stimmen[0].taste_unten;
            self.mono_stapel.druck(note, vel);
            let retrig = self.midi_retrig_aktiv();
            let s = &mut self.stimmen[0];
            s.aktiv = true;
            s.note = note;
            s.taste_unten = true;
            s.sustain_haelt = false;
            s.alter = alter;
            s.anschlag = vel;
            s.stille_zaehler = 0;
            if !war_unten || retrig {
                s.trig_rest = trig_len;
            }
            return;
        }

        let max_v = self.max_stimmen.clamp(1, MODULAR_MAX_STIMMEN);
        // 1. Gleiche Note wiederverwenden
        let ziel = (0..max_v)
            .find(|&i| self.stimmen[i].aktiv && self.stimmen[i].note == note)
            // 2. Freie Stimme
            .or_else(|| (0..max_v).find(|&i| !self.stimmen[i].aktiv))
            // 3. Älteste bereits losgelassene Stimme stehlen
            .or_else(|| {
                (0..max_v)
                    .filter(|&i| !self.stimmen[i].taste_unten && !self.stimmen[i].sustain_haelt)
                    .min_by_key(|&i| self.stimmen[i].alter)
            })
            // 4. Älteste aktive Stimme stehlen
            .unwrap_or_else(|| (0..max_v).min_by_key(|&i| self.stimmen[i].alter).unwrap_or(0));

        let s = &mut self.stimmen[ziel];
        s.aktiv = true;
        s.note = note;
        s.taste_unten = true;
        s.sustain_haelt = false;
        s.alter = alter;
        s.anschlag = vel;
        s.trig_rest = trig_len;
        s.stille_zaehler = 0;
    }

    fn note_aus(&mut self, note: u8) {
        if self.max_stimmen <= 1 {
            self.mono_stapel.los(note);
            if let Some((n, v)) = self.mono_stapel.oberste() {
                let retrig = self.midi_retrig_aktiv();
                let trig_len = (0.001 * self.sr).max(1.0) as u32;
                let s = &mut self.stimmen[0];
                s.note = n;
                s.anschlag = v;
                s.taste_unten = true;
                if retrig {
                    s.trig_rest = trig_len;
                }
            } else {
                let s = &mut self.stimmen[0];
                s.taste_unten = false;
                if self.sustain_pedal {
                    s.sustain_haelt = true;
                }
            }
            return;
        }
        let max_v = self.max_stimmen.clamp(1, MODULAR_MAX_STIMMEN);
        for s in &mut self.stimmen[..max_v] {
            if s.aktiv && s.note == note && s.taste_unten {
                s.taste_unten = false;
                if self.sustain_pedal {
                    s.sustain_haelt = true;
                }
            }
        }
    }

    fn sustain_setzen(&mut self, an: bool) {
        self.sustain_pedal = an;
        if !an {
            for s in self.stimmen.iter_mut() {
                if s.sustain_haelt {
                    s.sustain_haelt = false;
                }
            }
        }
    }

    /// Rechnet ein einzelnes Sample einer Stimme durch den topologischen Patch-Plan.
    /// Liefert `(out_l, out_r, clip_drive, dc_an, scope_x, scope_y, hat_scope)`.
    #[inline]
    fn stimme_sample(
        stimme: &mut Stimme,
        plan: &PatchPlan,
        sr: f64,
        bpm: f64,
        ext_audio: f64,
        modwheel: f64,
        pitchbend: f64,
        aftertouch: f64,
        port_spitzen: Option<&mut [f32; MODULAR_MAX_MODULE * MODULAR_MAX_PORTS]>,
    ) -> (f64, f64, f64, bool, f64, f64, bool) {
        let gate = if stimme.taste_unten || stimme.sustain_haelt { 1.0 } else { 0.0 };
        let trig = if stimme.trig_rest > 0 {
            stimme.trig_rest -= 1;
            1.0
        } else {
            0.0
        };
        let ktx = SampleKontext {
            sr,
            bpm,
            ext_audio,
            voice_voct: (stimme.note as f64 - 60.0) / 12.0,
            voice_gate: gate,
            voice_trig: trig,
            voice_vel: stimme.anschlag,
            modwheel,
            pitchbend,
            aftertouch,
        };

        let mut out_l = 0.0f64;
        let mut out_r = 0.0f64;
        let mut clip_drive = 0.0f64;
        let mut dc_an = true;
        let mut scope_x = 0.0f64;
        let mut scope_y = 0.0f64;
        let mut hat_scope = false;

        let n = plan.anzahl;
        let mut port_sp = port_spitzen;

        for step_idx in 0..n {
            let step = &plan.schritte[step_idx];
            let slot = step.slot as usize;

            // 1. Alle Eingänge dieses Moduls summieren (Feedback-Kanten lesen aus `aus_vorher`!)
            let mut ein = [0.0f64; MODULAR_MAX_PORTS];
            let e_anz = step.art.eingaenge().len().min(MODULAR_MAX_PORTS);
            for p in 0..e_anz {
                let pe = &step.eingaenge[p];
                let mut sum = 0.0f64;
                for q_idx in 0..(pe.anzahl as usize) {
                    let q = pe.quellen[q_idx];
                    let v = if q.ist_feedback {
                        stimme.aus_vorher[q.quelle_slot as usize][q.quelle_port as usize]
                    } else {
                        stimme.aus_aktuell[q.quelle_slot as usize][q.quelle_port as usize]
                    };
                    if v.is_finite() {
                        sum += v;
                    }
                }
                ein[p] = sum.clamp(-32.0, 32.0);
            }

            // 2. Modul ausführen
            let mut aus = [0.0f64; MODULAR_MAX_PORTS];
            match &mut stimme.module[slot] {
                ModulZustand::MidiCv(m) => m.schritt(&ktx, &mut aus),
                ModulZustand::AnalogVco(m) => {
                    m.schritt(&ein, step.eingaenge[4].ist_verkabelt(), sr, &mut aus);
                }
                ModulZustand::LadderVcf(m) => m.schritt(&ein, sr, &mut aus),
                ModulZustand::SvfVcf(m) => m.schritt(&ein, sr, &mut aus),
                ModulZustand::DualVca(m) => m.schritt(&ein, &mut aus),
                ModulZustand::Adsr(m) => m.schritt(&ein, sr, &mut aus),
                ModulZustand::Lfo(m) => m.schritt(&ein, sr, bpm, &mut aus),
                ModulZustand::NoiseShSlew(m) => {
                    m.schritt(
                        &ein,
                        step.eingaenge[0].ist_verkabelt(),
                        step.eingaenge[1].ist_verkabelt(),
                        step.eingaenge[2].ist_verkabelt(),
                        sr,
                        &mut aus,
                    );
                }
                ModulZustand::Mixer4(m) => m.schritt(&ein, &mut aus),
                ModulZustand::MiniScope(m) => {
                    m.schritt(&ein, &mut aus);
                    if !hat_scope {
                        scope_x = ein[0];
                        scope_y = ein[1];
                        hat_scope = true;
                    }
                }
                ModulZustand::StereoOutput(m) => {
                    let (sl, sr_v, drv, dc) = m.schritt(&ein, step.eingaenge[1].ist_verkabelt());
                    out_l += sl;
                    out_r += sr_v;
                    clip_drive = clip_drive.max(drv);
                    dc_an &= dc;
                }
            }

            // 3. Ausgänge sanieren & speichern
            let a_anz = step.art.ausgaenge().len().min(MODULAR_MAX_PORTS);
            for p in 0..a_anz {
                let v = if aus[p].is_finite() { aus[p].clamp(-32.0, 32.0) } else { 0.0 };
                stimme.aus_aktuell[slot][p] = v;
                if let Some(sp) = port_sp.as_deref_mut() {
                    let a = (v.abs() as f32).min(1.0);
                    let idx = slot * MODULAR_MAX_PORTS + p;
                    if a > sp[idx] {
                        sp[idx] = a;
                    }
                }
            }
        }

        // 4. Aktuelle Ausgänge für Feedback-Kanten im nächsten Sample sichern
        for slot in 0..n {
            stimme.aus_vorher[slot] = stimme.aus_aktuell[slot];
        }

        (out_l, out_r, clip_drive, dc_an, scope_x, scope_y, hat_scope)
    }

    /// Abtastteiler des Mini-Scope (Samples je Scope-Punkt) passend zur Zeitbasis (1..25 ms).
    fn scope_teiler(&self) -> u32 {
        let zeit_idx = self
            .plan
            .scope_slot
            .and_then(|s| match &self.stimmen[0].module[s as usize] {
                ModulZustand::MiniScope(sc) => Some(sc.zeit),
                _ => None,
            })
            .unwrap_or(2);
        let fenster_ms = match zeit_idx {
            0 => 4.0,   // 1 ms/div
            1 => 8.0,   // 2 ms/div
            2 => 20.0,  // 5 ms/div
            3 => 40.0,  // 10 ms/div
            _ => 100.0, // 25 ms/div
        };
        let samples_gesamt = fenster_ms * 0.001 * self.sr;
        (samples_gesamt / MODULAR_SCOPE_N as f64).round().max(1.0) as u32
    }
}

impl Geraet for Modular {
    fn parameter(&mut self, id: u32, wert: f64) {
        match id {
            modular_param::MASTER_DB => {
                self.master_db_rampe.ziel(wert.clamp(-60.0, 12.0));
            }
            modular_param::STIMMEN => {
                let neu = ModularStimmen::aus_index(wert.round() as usize).anzahl();
                if neu != self.max_stimmen {
                    self.max_stimmen = neu.clamp(1, MODULAR_MAX_STIMMEN);
                    for s in &mut self.stimmen[self.max_stimmen..] {
                        s.taste_unten = false;
                        s.sustain_haelt = false;
                    }
                }
            }
            _ => {}
        }
    }

    fn einrasten(&mut self) {
        self.master_db_rampe.einrasten();
        self.bruecke_abgleichen(true);
    }

    fn prozess(&mut self, l: &mut [f32], r: &mut [f32], _sidechain: Option<[&[f32]; 2]>, anzeige: &Anzeige) {
        let _denormal = denormal::Schutz::an();
        let n = l.len().min(r.len());
        if n == 0 {
            return;
        }

        self.bruecke_abgleichen(false);

        let max_v = self.max_stimmen.clamp(1, MODULAR_MAX_STIMMEN);
        let selbst = self.selbstlaeufer;
        if selbst {
            self.stimmen[0].aktiv = true;
        }

        let anzahl_aktiv_start = (0..max_v).filter(|&i| self.stimmen[i].aktiv).count();
        let analyzer = anzeige.analyzer_an.load(Ordering::Relaxed);

        // Schnellpfad bei vollständiger Stille (spart CPU und hält 0-Hz-Idle!)
        if anzahl_aktiv_start == 0 && self.tausch_blende <= 0.0 {
            for _ in 0..n {
                self.master_db_rampe.weiter();
            }
            l[..n].fill(0.0);
            r[..n].fill(0.0);
            anzeige.modular.stimmen_aktiv.store(0, Ordering::Relaxed);
            anzeige.modular.signal_aktiv.store(false, Ordering::Relaxed);
            if analyzer && !anzeige.modular.port_aktiv.is_empty() {
                for slot in anzeige.modular.port_aktiv.iter() {
                    slot.setzen(0.0);
                }
            }
            return;
        }

        let poly_norm = if max_v <= 1 {
            1.0
        } else {
            1.0 / (max_v as f64).powf(0.32)
        };
        let scope_teiler = self.scope_teiler();
        let mut port_spitzen = [0.0f32; MODULAR_MAX_MODULE * MODULAR_MAX_PORTS];
        let mut block_spitze_l = 0.0f32;
        let mut block_spitze_r = 0.0f32;

        for i in 0..n {
            let ext_l = if l[i].is_finite() { l[i] as f64 } else { 0.0 };
            let ext_r = if r[i].is_finite() { r[i] as f64 } else { 0.0 };
            let ext_audio = 0.5 * (ext_l + ext_r);

            let master_db = self.master_db_rampe.weiter();
            let master_gain = if master_db <= -59.9 { 0.0 } else { db_zu_faktor_schnell(master_db) };

            let mut sum_l = 0.0f64;
            let mut sum_r = 0.0f64;
            let mut max_drive = 0.0f64;
            let mut dc_an = true;
            let mut sum_sc_x = 0.0f64;
            let mut sum_sc_y = 0.0f64;
            let mut hat_scope = false;
            let mut aktive_dies_sample = 0usize;

            for v in 0..max_v {
                if !self.stimmen[v].aktiv {
                    continue;
                }
                aktive_dies_sample += 1;
                let sp_opt = if analyzer { Some(&mut port_spitzen) } else { None };
                let (vl, vr, drv, dc, sx, sy, hsc) = Self::stimme_sample(
                    &mut self.stimmen[v],
                    &self.plan,
                    self.sr,
                    self.bpm,
                    ext_audio,
                    self.modwheel,
                    self.pitchbend,
                    self.aftertouch,
                    sp_opt,
                );
                sum_l += vl;
                sum_r += vr;
                max_drive = max_drive.max(drv);
                dc_an &= dc;
                if hsc {
                    sum_sc_x += sx;
                    sum_sc_y += sy;
                    hat_scope = true;
                }

                // Stimme sauber deaktivieren, sobald losgelassen und leise ausgeklungen
                let ist_selbst_v0 = selbst && v == 0;
                if !ist_selbst_v0 && !self.stimmen[v].taste_unten && !self.stimmen[v].sustain_haelt {
                    let pegel = vl.abs().max(vr.abs());
                    if pegel < 1e-6 && !self.stimmen[v].hat_laufende_huellkurve(self.plan.anzahl) {
                        self.stimmen[v].stille_zaehler = self.stimmen[v].stille_zaehler.saturating_add(1);
                        if self.stimmen[v].stille_zaehler >= 1024 {
                            self.stimmen[v].aktiv = false;
                        }
                    } else {
                        self.stimmen[v].stille_zaehler = 0;
                    }
                }
            }

            let mut yl = sum_l * poly_norm * master_gain;
            let mut yr = sum_r * poly_norm * master_gain;

            // ADAA1-Soft-Clipper am Stereo-Ausgang
            if max_drive > 1e-4 {
                let d = 1.0 + max_drive * 2.5;
                let cl = self.clip_l.schritt(yl * d) / d.sqrt();
                let cr = self.clip_r.schritt(yr * d) / d.sqrt();
                yl += (cl - yl) * max_drive;
                yr += (cr - yr) * max_drive;
            } else {
                // Sanfter Schutz-Clip erst oberhalb ±1,0 (linear im Nutzbereich)
                let _ = self.clip_l.schritt(yl);
                let _ = self.clip_r.schritt(yr);
            }

            // DC-Blocker (< -80 dBFS Gleichanteil)
            if dc_an {
                yl = self.dc_l.schritt(yl);
                yr = self.dc_r.schritt(yr);
            }

            // Knackfreie 4-ms-Überblendung bei Topologie-/Kabelwechsel
            if self.tausch_blende > 0.0 {
                let b = self.tausch_blende;
                yl = yl * (1.0 - b) + self.tausch_alt_l * b;
                yr = yr * (1.0 - b) + self.tausch_alt_r * b;
                self.tausch_blende = (self.tausch_blende - self.tausch_schritt).max(0.0);
            }

            if !yl.is_finite() {
                yl = 0.0;
            }
            if !yr.is_finite() {
                yr = 0.0;
            }
            self.letztes_l = yl;
            self.letztes_r = yr;

            let fl = yl as f32;
            let fr = yr as f32;
            l[i] = fl;
            r[i] = fr;
            block_spitze_l = block_spitze_l.max(fl.abs());
            block_spitze_r = block_spitze_r.max(fr.abs());

            // Mini-Scope lockfrei befüllen (nur wenn Popout-Fenster offen!)
            if analyzer && hat_scope {
                if self.scope_teiler_zaehler == 0 {
                    let norm = if aktive_dies_sample > 1 {
                        1.0 / (aktive_dies_sample as f64).sqrt()
                    } else {
                        1.0
                    };
                    anzeige.modular.scope_schieben((sum_sc_x * norm) as f32, (sum_sc_y * norm) as f32);
                    self.scope_teiler_zaehler = scope_teiler.saturating_sub(1);
                } else {
                    self.scope_teiler_zaehler -= 1;
                }
            }
        }

        // Live-Anzeige aktualisieren (0-Hz-Idle: `signal_aktiv` nur bei echtem Signal!)
        let aktive_ende = (0..max_v).filter(|&i| self.stimmen[i].aktiv).count() as u32;
        anzeige.modular.stimmen_aktiv.store(aktive_ende, Ordering::Relaxed);
        anzeige.modular.aus_spitze[0].anheben(block_spitze_l);
        anzeige.modular.aus_spitze[1].anheben(block_spitze_r);
        let hat_signal = block_spitze_l > 1e-5 || block_spitze_r > 1e-5 || aktive_ende > 0;
        anzeige.modular.signal_aktiv.store(hat_signal, Ordering::Relaxed);

        if analyzer && !anzeige.modular.port_aktiv.is_empty() {
            let gesamt = self.plan.anzahl * MODULAR_MAX_PORTS;
            for idx in 0..gesamt.min(anzeige.modular.port_aktiv.len()) {
                anzeige.modular.port_aktiv[idx].setzen(port_spitzen[idx]);
            }
        }
    }

    fn zuruecksetzen(&mut self) {
        self.mono_stapel.leeren();
        self.sustain_pedal = false;
        let n = self.plan.anzahl;
        for s in self.stimmen.iter_mut() {
            s.zuruecksetzen(n);
        }
        if self.selbstlaeufer {
            self.stimmen[0].aktiv = true;
        }
        self.clip_l.zuruecksetzen();
        self.clip_r.zuruecksetzen();
        self.dc_l.zuruecksetzen();
        self.dc_r.zuruecksetzen();
        self.letztes_l = 0.0;
        self.letztes_r = 0.0;
        self.tausch_blende = 0.0;
        self.scope_teiler_zaehler = 0;
    }

    fn latenz(&self) -> usize {
        0
    }

    fn midi(&mut self, daten: [u8; 3]) {
        let status = daten[0] & 0xF0;
        let d1 = daten[1] & 0x7F;
        let d2 = daten[2] & 0x7F;
        match status {
            0x90 => {
                if d2 > 0 {
                    self.note_an(d1, d2 as f64 / 127.0);
                } else {
                    self.note_aus(d1);
                }
            }
            0x80 => {
                self.note_aus(d1);
            }
            0xA0 => {
                // Poly Aftertouch
                self.aftertouch = d2 as f64 / 127.0;
            }
            0xB0 => match d1 {
                1 => self.modwheel = d2 as f64 / 127.0,
                64 => self.sustain_setzen(d2 >= 64),
                120 | 123 => self.alle_noten_aus(),
                _ => {}
            },
            0xD0 => {
                // Channel Pressure (Aftertouch)
                self.aftertouch = d1 as f64 / 127.0;
            }
            0xE0 => {
                let raw = ((d2 as i32) << 7) | (d1 as i32);
                self.pitchbend = ((raw - 8192) as f64 / 8192.0).clamp(-1.0, 1.0);
            }
            _ => {}
        }
    }

    fn transport(&mut self, bpm: f64, _spielt: bool, _schlag: f64) {
        if bpm.is_finite() && bpm >= 20.0 && bpm <= 300.0 {
            self.bpm = bpm;
        }
    }

    fn alle_noten_aus(&mut self) {
        self.mono_stapel.leeren();
        self.sustain_pedal = false;
        for s in self.stimmen.iter_mut() {
            s.taste_unten = false;
            s.sustain_haelt = false;
        }
    }

    fn muell_abholen(&mut self) -> Option<Box<dyn Any + Send>> {
        for platz in &mut self.muell_ring {
            if platz.is_some() {
                return platz.take();
            }
        }
        None
    }
}
