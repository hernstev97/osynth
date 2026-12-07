//! Topologischer Patch-Plan mit deterministischer 1-Sample-Verzögerung an Feedback-Kanten
//! sowie lockfreie Übergabe (`ModularBruecke`) zwischen Steuerung und Audio-Thread.
use osynth_modell::modular::{
    MODULAR_MAX_MODULE, MODULAR_MAX_PARAMS, MODULAR_MAX_PORTS, ModulArt, ModularEinstellung,
};
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU64, Ordering};

/// Maximale Anzahl gleichzeitig auf eine Eingangsbuchse summierter Patchkabel.
pub const MAX_QUELLEN_JE_PORT: usize = 8;

/// Eine eingehende Verbindung an einer Modul-Eingangsbuchse.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlanQuelle {
    /// Slot-Index des Quellmoduls (`0..plan.anzahl`)
    pub quelle_slot: u8,
    /// Ausgangs-Port-Index des Quellmoduls (`0..MODULAR_MAX_PORTS`)
    pub quelle_port: u8,
    /// `true` = Rückkopplungskante: liest den Wert des vorherigen Samples (1-Sample-Delay)
    pub ist_feedback: bool,
}

/// Alle Verbindungen, die in eine einzelne Eingangsbuchse summiert werden.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PortEingaenge {
    pub quellen: [PlanQuelle; MAX_QUELLEN_JE_PORT],
    pub anzahl: u8,
}

impl PortEingaenge {
    #[inline]
    pub fn ist_verkabelt(&self) -> bool {
        self.anzahl > 0
    }
}

/// Ein Schritt im topologisch sortierten Ausführungsplan.
#[derive(Clone, Copy, Debug)]
pub struct PlanSchritt {
    /// Slot-Index im Stimmen-Array (`0..MODULAR_MAX_MODULE`)
    pub slot: u8,
    /// Stabile `ModulInstanz::id` aus dem Modell (für zustandsbewahrenden Plan-Tausch)
    pub modul_id: u32,
    pub art: ModulArt,
    pub eingaenge: [PortEingaenge; MODULAR_MAX_PORTS],
}

impl Default for PlanSchritt {
    fn default() -> Self {
        PlanSchritt {
            slot: 0,
            modul_id: 0,
            art: ModulArt::MidiCv,
            eingaenge: [PortEingaenge::default(); MODULAR_MAX_PORTS],
        }
    }
}

/// Fertig kompilierter, im Audio-Thread ohne Allokation ausführbarer Patch-Plan.
#[derive(Clone, Debug)]
pub struct PatchPlan {
    pub schritte: [PlanSchritt; MODULAR_MAX_MODULE],
    pub anzahl: usize,
    pub modul_ids: [u32; MODULAR_MAX_MODULE],
    pub modul_arten: [ModulArt; MODULAR_MAX_MODULE],
    pub start_params: [[f64; MODULAR_MAX_PARAMS]; MODULAR_MAX_MODULE],
    pub hat_feedback: bool,
    pub hat_stereo_out: bool,
    pub scope_slot: Option<u8>,
    pub topologie_hash: u64,
}

impl Default for PatchPlan {
    fn default() -> Self {
        Self::kompilieren(&ModularEinstellung::default())
    }
}

/// Deterministische Prüfsumme der Patch-Topologie (Module + Kabel, ohne Reglerwerte).
pub fn topologie_hash(e: &ModularEinstellung) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    let mut mix = |v: u64| {
        h ^= v;
        h = h.wrapping_mul(0x100000001b3);
    };
    mix(e.module.len() as u64);
    for m in &e.module {
        mix(m.id as u64);
        mix(m.art as u64);
        mix(m.reihe as u64);
        mix(m.spalte as u64);
    }
    mix(e.kabel.len() as u64);
    for k in &e.kabel {
        mix(k.quelle_modul as u64);
        mix(k.quelle_port as u64);
        mix(k.ziel_modul as u64);
        mix(k.ziel_port as u64);
    }
    h
}

/// Erkennt, ob der Patch auch ohne MIDI-Noten autonom Klang erzeugen kann (Drone, Loop-ADSR,
/// Selbstoszillation, offener VCA-Offset, oder fehlendes `MIDI→CV`-Modul).
pub fn ist_selbstlaeufer(e: &ModularEinstellung) -> bool {
    let hat_midi = e.module.iter().any(|m| m.art == ModulArt::MidiCv);
    if !hat_midi && !e.module.is_empty() {
        return true;
    }
    for m in &e.module {
        match m.art {
            ModulArt::DualVca => {
                // Offset 1 oder Offset 2 > 0
                if m.wert(1) > 1e-4 || m.wert(3) > 1e-4 {
                    return true;
                }
            }
            ModulArt::Adsr => {
                // Loop-Modus an
                if m.wert(5) >= 0.5 {
                    return true;
                }
            }
            ModulArt::LadderVcf => {
                // Selbstoszillation (Reso >= 0.90) ohne MIDI-VCA-Sperre oder direkt am Ausgang
                if m.wert(1) >= 0.90 && !hat_midi {
                    return true;
                }
            }
            _ => {}
        }
    }
    // Prüfen, ob Audio ohne VCA direkt in StereoOutput läuft (z. B. Filter-Test-Patch oder Drone)
    for m in &e.module {
        if m.art == ModulArt::StereoOutput {
            let direkt_audio = e.kabel.iter().any(|k| {
                k.ziel_modul == m.id
                    && (k.ziel_port == 0 || k.ziel_port == 1)
                    && e.modul(k.quelle_modul).is_some_and(|qm| {
                        matches!(
                            qm.art,
                            ModulArt::AnalogVco
                                | ModulArt::LadderVcf
                                | ModulArt::SvfVcf
                                | ModulArt::NoiseShSlew
                                | ModulArt::Mixer4
                                | ModulArt::MidiCv
                        )
                    })
            });
            if direkt_audio {
                return true;
            }
        }
    }
    false
}

/// Priorität beim Aufbrechen von Zyklen: Quellen zuerst, Ausgänge zuletzt.
fn modul_rang(art: ModulArt) -> u8 {
    match art {
        ModulArt::MidiCv => 0,
        ModulArt::Lfo => 1,
        ModulArt::NoiseShSlew => 2,
        ModulArt::Adsr => 3,
        ModulArt::AnalogVco => 4,
        ModulArt::Mixer4 => 5,
        ModulArt::LadderVcf => 6,
        ModulArt::SvfVcf => 7,
        ModulArt::DualVca => 8,
        ModulArt::MiniScope => 9,
        ModulArt::StereoOutput => 10,
    }
}

impl PatchPlan {
    /// Kompiliert das Modell deterministisch (außerhalb des Audio-Threads) zu einem flachen
    /// Ausführungsplan. Rückkopplungskanten (Zyklen, inkl. Self-Patching auf dasselbe Modul)
    /// werden sauber erkannt und als 1-Sample-Verzögerung markiert.
    pub fn kompilieren(e: &ModularEinstellung) -> PatchPlan {
        // 1. Module stabil nach (reihe, spalte, id) sortieren, begrenzt auf MODULAR_MAX_MODULE
        let mut mod_idx: Vec<usize> = (0..e.module.len()).collect();
        mod_idx.sort_by_key(|&i| {
            let m = &e.module[i];
            (m.reihe, m.spalte, m.id)
        });
        mod_idx.truncate(MODULAR_MAX_MODULE);
        let n = mod_idx.len();

        let mut modul_ids = [0u32; MODULAR_MAX_MODULE];
        let mut modul_arten = [ModulArt::MidiCv; MODULAR_MAX_MODULE];
        let mut start_params = [[0.0f64; MODULAR_MAX_PARAMS]; MODULAR_MAX_MODULE];
        let mut hat_stereo_out = false;
        let mut scope_slot = None;

        for (slot, &mi) in mod_idx.iter().enumerate() {
            let m = &e.module[mi];
            modul_ids[slot] = m.id;
            modul_arten[slot] = m.art;
            if m.art == ModulArt::StereoOutput {
                hat_stereo_out = true;
            }
            if m.art == ModulArt::MiniScope && scope_slot.is_none() {
                scope_slot = Some(slot as u8);
            }
            for p in 0..m.art.parameter().len().min(MODULAR_MAX_PARAMS) {
                start_params[slot][p] = m.wert(p);
            }
        }

        let slot_von = |id: u32| -> Option<usize> {
            (0..n).find(|&s| modul_ids[s] == id)
        };

        // 2. Gerichtete Kanten (nur gültige Kabel zwischen existierenden Modulen/Ports)
        // Self-Loops (q == z) sind per Definition 1-Sample-Feedback und gehen nicht in den Eingangsgrad ein.
        let mut in_deg = [0u16; MODULAR_MAX_MODULE];
        let mut kanten: Vec<(usize, u8, usize, u8)> = Vec::with_capacity(e.kabel.len());
        for k in &e.kabel {
            let (Some(qs), Some(zs)) = (slot_von(k.quelle_modul), slot_von(k.ziel_modul)) else {
                continue;
            };
            if usize::from(k.quelle_port) >= modul_arten[qs].ausgaenge().len()
                || usize::from(k.ziel_port) >= modul_arten[zs].eingaenge().len()
            {
                continue;
            }
            kanten.push((qs, k.quelle_port, zs, k.ziel_port));
            if qs != zs {
                in_deg[zs] = in_deg[zs].saturating_add(1);
            }
        }

        // 3. Kahn-Sortierung mit deterministischem Zyklus-Brecher
        let mut besucht = [false; MODULAR_MAX_MODULE];
        let mut reihenfolge = [0usize; MODULAR_MAX_MODULE];
        let mut pos_im_plan = [0usize; MODULAR_MAX_MODULE];
        let mut fertig = 0usize;

        while fertig < n {
            // Bevorzugt Knoten mit in_deg == 0, sortiert nach (modul_rang, slot)
            let mut gewaehlt: Option<usize> = None;
            for s in 0..n {
                if !besucht[s] && in_deg[s] == 0 {
                    gewaehlt = match gewaehlt {
                        None => Some(s),
                        Some(b) => {
                            let ka = (modul_rang(modul_arten[s]), s);
                            let kb = (modul_rang(modul_arten[b]), b);
                            if ka < kb { Some(s) } else { Some(b) }
                        }
                    };
                }
            }
            // Zyklus vorhanden: deterministisch Knoten mit kleinstem (modul_rang, in_deg, slot) wählen
            let s = gewaehlt.unwrap_or_else(|| {
                let mut best = None;
                for cand in 0..n {
                    if !besucht[cand] {
                        best = match best {
                            None => Some(cand),
                            Some(b) => {
                                let ka = (modul_rang(modul_arten[cand]), in_deg[cand], cand);
                                let kb = (modul_rang(modul_arten[b]), in_deg[b], b);
                                if ka < kb { Some(cand) } else { Some(b) }
                            }
                        };
                    }
                }
                best.unwrap()
            });
            besucht[s] = true;
            reihenfolge[fertig] = s;
            pos_im_plan[s] = fertig;
            fertig += 1;

            for &(qs, _, zs, _) in &kanten {
                if qs == s && zs != s && !besucht[zs] {
                    in_deg[zs] = in_deg[zs].saturating_sub(1);
                }
            }
        }

        // 4. PlanSchritte füllen: jede Kante mit pos_im_plan[qs] >= pos_im_plan[zs] ist Feedback (1-Sample-Delay)!
        let mut schritte = [PlanSchritt::default(); MODULAR_MAX_MODULE];
        let mut hat_feedback = false;
        for step_idx in 0..n {
            let slot = reihenfolge[step_idx];
            let mut eingaenge = [PortEingaenge::default(); MODULAR_MAX_PORTS];
            for &(qs, qp, zs, zp) in &kanten {
                if zs != slot {
                    continue;
                }
                let pe = &mut eingaenge[zp as usize];
                if (pe.anzahl as usize) >= MAX_QUELLEN_JE_PORT {
                    continue;
                }
                let ist_feedback = pos_im_plan[qs] >= pos_im_plan[zs];
                if ist_feedback {
                    hat_feedback = true;
                }
                pe.quellen[pe.anzahl as usize] = PlanQuelle {
                    quelle_slot: qs as u8,
                    quelle_port: qp,
                    ist_feedback,
                };
                pe.anzahl += 1;
            }
            schritte[step_idx] = PlanSchritt {
                slot: slot as u8,
                modul_id: modul_ids[slot],
                art: modul_arten[slot],
                eingaenge,
            };
        }

        PatchPlan {
            schritte,
            anzahl: n,
            modul_ids,
            modul_arten,
            start_params,
            hat_feedback,
            hat_stereo_out,
            scope_slot,
            topologie_hash: topologie_hash(e),
        }
    }
}

/// Lockfreie Brücke zwischen Steuerung (UI/Modell) und Audio-Thread:
/// * **Regler-Änderungen:** atomares Schreiben in `params` ohne Heap-Allokation (glatt geglättet).
/// * **Topologie-Änderungen** (Module/Kabel): off-thread gebauter `PatchPlan` über `AtomicPtr`.
pub struct ModularBruecke {
    wartender_plan: AtomicPtr<PatchPlan>,
    letzter_topo_hash: AtomicU64,
    hat_topo: AtomicBool,
    params: Box<[AtomicU64]>,
    param_version: AtomicU64,
    selbstlaeufer: AtomicBool,
}

impl ModularBruecke {
    pub fn neu() -> Self {
        let gesamt = MODULAR_MAX_MODULE * MODULAR_MAX_PARAMS;
        ModularBruecke {
            wartender_plan: AtomicPtr::new(ptr::null_mut()),
            letzter_topo_hash: AtomicU64::new(0),
            hat_topo: AtomicBool::new(false),
            params: (0..gesamt)
                .map(|_| AtomicU64::new(0.0f64.to_bits()))
                .collect(),
            param_version: AtomicU64::new(0),
            selbstlaeufer: AtomicBool::new(false),
        }
    }

    /// Steuerung (Nicht-Audio-Thread): gleicht Topologie und alle Modul-Parameter ab.
    pub fn abgleichen(&self, e: &ModularEinstellung) {
        self.selbstlaeufer.store(ist_selbstlaeufer(e), Ordering::Relaxed);

        // Sortierte Modul-Reihenfolge wie in `PatchPlan::kompilieren`
        let mut mod_idx: Vec<usize> = (0..e.module.len()).collect();
        mod_idx.sort_by_key(|&i| {
            let m = &e.module[i];
            (m.reihe, m.spalte, m.id)
        });
        mod_idx.truncate(MODULAR_MAX_MODULE);

        // 1. Parameter atomar abgleichen (zero-alloc)
        let mut param_geaendert = false;
        for (slot, &mi) in mod_idx.iter().enumerate() {
            let m = &e.module[mi];
            let p_anz = m.art.parameter().len().min(MODULAR_MAX_PARAMS);
            for p in 0..p_anz {
                let bits = m.wert(p).to_bits();
                let idx = slot * MODULAR_MAX_PARAMS + p;
                if self.params[idx].swap(bits, Ordering::Relaxed) != bits {
                    param_geaendert = true;
                }
            }
        }
        if param_geaendert {
            self.param_version.fetch_add(1, Ordering::Release);
        }

        // 2. Topologie nur bei Struktur-/Kabeländerung neu kompilieren
        let h = topologie_hash(e);
        if self.hat_topo.load(Ordering::Relaxed) && self.letzter_topo_hash.load(Ordering::Relaxed) == h {
            return;
        }
        self.letzter_topo_hash.store(h, Ordering::Relaxed);
        self.hat_topo.store(true, Ordering::Relaxed);

        let neu = Box::into_raw(Box::new(PatchPlan::kompilieren(e)));
        let alt = self.wartender_plan.swap(neu, Ordering::AcqRel);
        if !alt.is_null() {
            // SAFETY: `alt` stammt aus `Box::into_raw` oben und wurde vom Audio-Thread nicht abgeholt.
            unsafe {
                drop(Box::from_raw(alt));
            }
        }
    }

    /// Audio-Thread: wartenden neuen Patch-Plan ohne Allokation abholen.
    #[inline]
    pub fn plan_holen(&self) -> Option<Box<PatchPlan>> {
        let p = self.wartender_plan.swap(ptr::null_mut(), Ordering::AcqRel);
        if p.is_null() {
            None
        } else {
            // SAFETY: `p` stammt aus `Box::into_raw` in `abgleichen` und gehört exklusiv dem Audio-Thread.
            Some(unsafe { Box::from_raw(p) })
        }
    }

    #[inline]
    pub fn param_version(&self) -> u64 {
        self.param_version.load(Ordering::Acquire)
    }

    #[inline]
    pub fn param_lesen(&self, slot: usize, p: usize) -> f64 {
        let idx = slot * MODULAR_MAX_PARAMS + p;
        f64::from_bits(self.params[idx].load(Ordering::Relaxed))
    }

    #[inline]
    pub fn ist_selbstlaeufer(&self) -> bool {
        self.selbstlaeufer.load(Ordering::Relaxed)
    }
}

impl Default for ModularBruecke {
    fn default() -> Self {
        Self::neu()
    }
}

impl Drop for ModularBruecke {
    fn drop(&mut self) {
        let p = self.wartender_plan.swap(ptr::null_mut(), Ordering::AcqRel);
        if !p.is_null() {
            // SAFETY: nicht abgeholter Zeiger aus `Box::into_raw`.
            unsafe {
                drop(Box::from_raw(p));
            }
        }
    }
}
