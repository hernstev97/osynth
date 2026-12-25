//! Eingebautes Drum-Kit (OSY-26): das erste native Instrument der Engine.
//!
//! Eine MIDI-Spur mit `Spur::drumkit` (und ohne Plugin-Instrument) spielt ihre Noten über
//! dieses Kit: Jede Notennummer ist ein Klang, ein Sample aus dem Projekt mit Lautstärke, Pan,
//! Tonhöhe und Choke-Gruppe. Das Kit sitzt an der Stelle des Instruments: Es bekommt die
//! Ereignisse der Spur (Clips, Vorhör-Noten, Keyboard) und schreibt vor der Geräte-Kette in den
//! Puffer der Spur; die Effekte der Kette, Fader, Sends und Sidechain-Abgriffe wirken wie bei
//! jedem Instrument.
//!
//! ## Echtzeit
//! * [`KitDef`] (Klänge mit fertig umgerechneten Samples) baut die Steuerung und schickt sie als
//!   Ganzes; der Audio-Thread liest nur. Eine alte Definition geht als Müll zurück.
//! * [`RtKit`] hat eine feste Zahl Stimmen ([`STIMMEN`]), keine Reservierung, keine Sperre.
//! * Ändert sich die Definition (Regler gedreht), laufen klingende Stimmen mit den neuen Werten
//!   weiter (Lautstärke und Pan gleiten über einen Block). Stimmen, deren Klang es nicht mehr
//!   gibt, blenden mit der alten Definition aus; erst danach geht sie zurück.
//!
//! ## Klang
//! * Samples sind One-Shots (wie in FL): Note-Aus beendet nichts, der Klang spielt aus.
//! * Neuanschlag desselben Klangs und ein Anschlag in derselben Choke-Gruppe blenden die
//!   klingende Stimme in [`AUS_S`] aus (kein Knacken), die neue beginnt sofort.
//! * **Stop und Springen schneiden nichts ab** (Stevens Antwort st-m-04 vom 1.12.2026, wie
//!   Ableton): Die Klänge spielen aus, eine lange 808 läuft nach dem Stop weiter, bis ihr Sample
//!   zu Ende ist. Ebenso am Cycle-Sprung (ein Becken am Ende des Cycles läuft in den Anfang
//!   hinein). Choke-Gruppen und Neuanschlag wirken dabei wie immer.
//! * Stimmen stapeln sich dadurch nicht: Jeder Anschlag blendet die klingende Stimme desselben
//!   Klangs aus, es klingt also je Klang höchstens eine Stimme voll (dazu für [`AUS_S`] die
//!   ausblendenden), und mehr als [`STIMMEN`] gibt es nie.
//! * Sicher beendet werden die Klänge weiter: Löst der Ausgangsschutz aus, blendet alles in
//!   [`STOPP_S`] aus. Verschwindet der Klang aus dem Kit, blendet seine Stimme in [`AUS_S`]
//!   aus. Verschwindet das Kit aus dem Graphen (Spur gelöscht, anderes Projekt), blendet der
//!   Kern den Tausch der Graphen aus (`Graph::kit_verwaist`).
//! * Anschlag: Pegel = (Anschlag / 127)². Tonhöhe wie ein Sampler (höher ist kürzer), mit
//!   kubischer Interpolation; ohne Tonhöhenänderung wird das Sample unverändert gelesen.
use crate::clips::{Gerendert, unpack_step_mod};
use crate::zeit::pan_faktoren;
use osynth_ipc::{EV_FLAG_STEP_MOD, Ev};
use osynth_modell::{DrumKit, KlangHuellkurve, SampleVerweis};
use std::sync::Arc;

/// Gleichzeitig klingende Stimmen je Kit.
pub(crate) const STIMMEN: usize = 32;
/// Ausblenden bei Neuanschlag, Choke und ersetztem Klang.
pub(crate) const AUS_S: f64 = 0.004;
/// Ausblenden, wenn der Ausgangsschutz auslöst. (Bis st-m-04 auch bei Stop und Springen.)
pub(crate) const STOPP_S: f64 = 0.012;

/// Ein Klang, fertig für den Audio-Thread.
pub(crate) struct RtKlang {
    /// Kennung aus `Klang::id` (zum Wiederfinden nach einer neuen Definition)
    pub schluessel: u64,
    /// `None` = Sample noch nicht geladen: der Klang ist so lange still
    pub daten: Option<Arc<Gerendert>>,
    /// Lautstärke × Pan je Seite (linear, ohne Step-Pan)
    pub faktor: [f32; 2],
    /// Grund-Lautstärke (linear) und Grund-Pan (−1…+1) für pro-Step-Pan (OSY-69)
    pub gain: f32,
    pub pan: f32,
    pub mono: bool,
    /// Leseschritt je Ausgabe-Sample (1 = Originaltonhöhe)
    pub rate: f64,
    pub choke: u8,
    /// AHDR-Hüllkurve (OSY-69)
    pub huellkurve: KlangHuellkurve,
}

/// Alle Klänge eines Kits. Gebaut von der Steuerung, gelesen vom Audio-Thread.
pub(crate) struct KitDef {
    pub klaenge: Vec<RtKlang>,
    /// Ton → Index in `klaenge` + 1 (0 = kein Klang)
    je_ton: [u8; 128],
}

fn schluessel(id: &str) -> u64 {
    // FNV-1a, stabil und ohne Abhängigkeit
    id.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3))
}

/// Wie [`aktive_klaenge`], aber ohne Heap-Allokation (für Strukturvergleich & Stummschaltung).
pub(crate) fn aktive_klaenge_iter(kit: &DrumKit) -> impl Iterator<Item = &osynth_modell::Klang> {
    let mut gesehen = [false; 128];
    kit.klaenge.iter().filter(|k| k.ton < 128).take(128).filter(move |k| {
        let t = k.ton as usize;
        if gesehen[t] {
            false
        } else {
            gesehen[t] = true;
            true
        }
    })
}

/// Aktive Klänge eines Drum-Kits in genau derselben Reihenfolge wie in [`KitDef::klaenge`]
/// (höchstens 128 gültige Töne, je Ton der erste Eintrag). So stimmen `KitDef` und die
/// Zeilen-Kanäle im Audio-Graphen (OSY-91) immer exakt überein.
pub(crate) fn aktive_klaenge(kit: &DrumKit) -> Vec<&osynth_modell::Klang> {
    aktive_klaenge_iter(kit).collect()
}

impl KitDef {
    /// Definition aus dem Modell. `holen` liefert das auf die Engine-Rate umgerechnete Sample
    /// (oder `None`, solange es noch lädt).
    pub fn aus(kit: &DrumKit, holen: &mut dyn FnMut(&SampleVerweis) -> Option<Arc<Gerendert>>) -> KitDef {
        let aktive = aktive_klaenge(kit);
        let mut def = KitDef { klaenge: Vec::with_capacity(aktive.len()), je_ton: [0; 128] };
        for k in aktive {
            let daten = holen(&k.sample);
            let mono = daten.as_ref().map(|d| d.mono).unwrap_or(false);
            let db = if k.lautstaerke_db.is_finite() { k.lautstaerke_db.min(24.0) } else { -200.0 };
            let g = osynth_modell::db_zu_faktor(db) as f32;
            let pan = if k.pan.is_finite() { k.pan.clamp(-1.0, 1.0) as f32 } else { 0.0 };
            let (pl, pr) = pan_faktoren(pan, mono);
            let ht = if k.halbtoene.is_finite() { k.halbtoene.clamp(-48.0, 48.0) } else { 0.0 };
            let mut huell = k.huellkurve;
            huell.begrenzen();
            def.klaenge.push(RtKlang {
                schluessel: schluessel(&k.id),
                daten,
                faktor: [g * pl, g * pr],
                gain: g,
                pan,
                mono,
                rate: if ht == 0.0 { 1.0 } else { 2f64.powf(ht / 12.0) },
                choke: k.choke,
                huellkurve: huell,
            });
            def.je_ton[k.ton as usize] = def.klaenge.len() as u8;
        }
        def
    }

    #[inline]
    fn klang_fuer(&self, ton: u8) -> Option<usize> {
        match self.je_ton.get(ton as usize) {
            Some(&i) if i > 0 => Some(i as usize - 1),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EnvPhase {
    Aus,
    Attack,
    Hold,
    Decay,
}

#[derive(Clone, Copy)]
struct Stimme {
    an: bool,
    /// Index in der Definition (`alt`: in der vorigen)
    klang: u16,
    /// MIDI-Tonnummer (für Note-Aus im Gate-Modus der Hüllkurve)
    ton: u8,
    /// gehört zur vorigen Definition und blendet aus
    alt: bool,
    /// Leseposition im Sample
    pos: f64,
    /// Pegel aus dem Anschlag
    anschlag: f32,
    /// Pro-Step-Pan-Versatz (−1…+1) und Tonhöhen-Multiplikator (OSY-69)
    step_pan: f32,
    step_rate: f64,
    /// zuletzt benutzter Faktor je Seite (für das Gleiten bei geänderter Definition)
    g: [f32; 2],
    /// AHDR-Hüllkurve (OSY-69)
    env_phase: EnvPhase,
    env_wert: f32,
    env_rest: u32,
    env_att_schritt: f32,
    env_hold_samples: u32,
    env_dec_koeff: f32,
    /// 1 = klingt, darunter blendet sie aus
    aus: f32,
    /// Abnahme von `aus` je Sample, 0 = klingt weiter
    aus_schritt: f32,
    /// Reihenfolge des Anschlags (die älteste Stimme weicht zuerst)
    alter: u64,
}

const STILL: Stimme = Stimme {
    an: false,
    klang: 0,
    ton: 0,
    alt: false,
    pos: 0.0,
    anschlag: 0.0,
    step_pan: 0.0,
    step_rate: 1.0,
    g: [0.0; 2],
    env_phase: EnvPhase::Aus,
    env_wert: 1.0,
    env_rest: 0,
    env_att_schritt: 0.0,
    env_hold_samples: 0,
    env_dec_koeff: 1.0,
    aus: 1.0,
    aus_schritt: 0.0,
    alter: 0,
};

/// Das Kit im Audio-Thread: Definition und Stimmen.
pub(crate) struct RtKit {
    /// aktuelle Definition (immer gesetzt, solange das Kit im Graphen spielt)
    def: Option<Box<KitDef>>,
    /// vorige Definition, solange Stimmen daraus ausblenden
    alt: Option<Box<KitDef>>,
    stimmen: [Stimme; STIMMEN],
    zaehler: u64,
    sr: f64,
    aus_schritt: f32,
    stopp_schritt: f32,
}

impl RtKit {
    pub fn neu(abtastrate: u32, def: KitDef) -> RtKit {
        let sr = abtastrate.max(1) as f64;
        RtKit {
            def: Some(Box::new(def)),
            alt: None,
            stimmen: [STILL; STIMMEN],
            zaehler: 0,
            sr,
            aus_schritt: (1.0 / (AUS_S * sr)) as f32,
            stopp_schritt: (1.0 / (STOPP_S * sr)) as f32,
        }
    }

    /// Stimmen auf die neue Definition umhängen: Gleicher Klang mit demselben Sample läuft
    /// weiter, alles andere blendet mit der alten Definition aus.
    fn umhaengen(stimmen: &mut [Stimme; STIMMEN], alt: &KitDef, neu: &KitDef, aus_schritt: f32) -> bool {
        let mut braucht_alt = false;
        for v in stimmen.iter_mut().filter(|v| v.an) {
            if v.alt {
                // ihre Definition ist schon die vorvorige: sie geht jetzt weg
                v.an = false;
                continue;
            }
            let Some(k) = alt.klaenge.get(v.klang as usize) else {
                v.an = false;
                continue;
            };
            let gleich = neu.klaenge.iter().position(|n| {
                n.schluessel == k.schluessel
                    && match (&n.daten, &k.daten) {
                        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                        _ => false,
                    }
            });
            match gleich {
                Some(i) => v.klang = i as u16,
                None => {
                    v.alt = true;
                    if v.aus_schritt == 0.0 {
                        v.aus_schritt = aus_schritt;
                    }
                    braucht_alt = true;
                }
            }
        }
        braucht_alt
    }

    /// Neue Definition einsetzen (Audio-Thread, ohne Reservierung). Liefert, was außerhalb
    /// freigegeben werden muss.
    pub fn setzen(&mut self, neu: Box<KitDef>) -> [Option<Box<KitDef>>; 2] {
        let Some(alt) = self.def.take() else {
            self.def = Some(neu);
            return [None, None];
        };
        let braucht_alt = Self::umhaengen(&mut self.stimmen, &alt, &neu, self.aus_schritt);
        self.def = Some(neu);
        let aelter = self.alt.take();
        if braucht_alt {
            self.alt = Some(alt);
            [aelter, None]
        } else {
            [aelter, Some(alt)]
        }
    }

    /// Stimmen des Kits aus dem vorigen Graphen übernehmen (Neuaufbau, ohne Reservierung).
    /// Das alte Kit geht danach mit seinem Graphen als Müll zurück.
    pub fn uebernehmen(&mut self, alt: &mut RtKit) {
        let (Some(neu), Some(alt_def)) = (self.def.as_deref(), alt.def.as_deref()) else { return };
        self.stimmen = alt.stimmen;
        self.zaehler = alt.zaehler;
        if Self::umhaengen(&mut self.stimmen, alt_def, neu, self.aus_schritt) {
            self.alt = alt.def.take();
        }
        alt.stimmen = [STILL; STIMMEN];
    }

    /// Klingt gerade eine Stimme?
    pub fn klingt(&self) -> bool {
        self.stimmen.iter().any(|v| v.an)
    }

    /// Alles ausblenden (Ausgangsschutz).
    fn alle_aus(&mut self) {
        let s = self.stopp_schritt;
        for v in self.stimmen.iter_mut().filter(|v| v.an) {
            v.aus_schritt = v.aus_schritt.max(s);
        }
    }

    fn anschlagen(&mut self, ton: u8, anschlag: u8, step_pan: f32, step_ht: i8) {
        let Some(def) = self.def.as_deref() else { return };
        let Some(ki) = def.klang_fuer(ton) else { return };
        let k = &def.klaenge[ki];
        if k.daten.as_ref().is_none_or(|d| d.l.is_empty()) {
            return;
        }
        // Neuanschlag und Choke-Gruppe: klingende Stimmen kurz ausblenden
        let aus = self.aus_schritt;
        for v in self.stimmen.iter_mut().filter(|v| v.an && !v.alt) {
            let gleich = v.klang as usize == ki;
            let choke = k.choke != 0 && def.klaenge.get(v.klang as usize).is_some_and(|x| x.choke == k.choke);
            if (gleich || choke) && v.aus_schritt < aus {
                v.aus_schritt = aus;
            }
        }
        // freie Stimme; sonst weicht die leiseste ausblendende, sonst die älteste
        let platz = self.stimmen.iter().position(|v| !v.an).unwrap_or_else(|| {
            let mut best = 0;
            for (i, v) in self.stimmen.iter().enumerate() {
                let b = &self.stimmen[best];
                let besser = match (v.aus_schritt > 0.0, b.aus_schritt > 0.0) {
                    (true, false) => true,
                    (false, true) => false,
                    (true, true) => v.aus < b.aus,
                    (false, false) => v.alter < b.alter,
                };
                if besser {
                    best = i;
                }
            }
            best
        });
        self.zaehler += 1;
        let a = anschlag.clamp(1, 127) as f32 / 127.0;
        let a = a * a;
        let faktor = if step_pan == 0.0 {
            k.faktor
        } else {
            let (pl, pr) = pan_faktoren((k.pan + step_pan).clamp(-1.0, 1.0), k.mono);
            [k.gain * pl, k.gain * pr]
        };
        let step_rate = if step_ht == 0 { 1.0 } else { 2f64.powf(step_ht as f64 / 12.0) };

        // AHDR-Hüllkurve (OSY-69)
        let (env_phase, env_wert, env_rest, env_att_schritt, env_hold_samples, env_dec_koeff) = if k.huellkurve.an {
            let att_n = (k.huellkurve.attack_ms * 0.001 * self.sr).round().max(0.0) as u32;
            let hold_n = (k.huellkurve.hold_ms * 0.001 * self.sr).round().max(0.0) as u32;
            // Decay-Zeitkonstante so gewählt, dass der Pegel nach `decay_ms` um ~40 dB (e^-4.6 ≈ 0,01) abgefallen ist
            let dec_s = (k.huellkurve.decay_ms * 0.001).max(0.002);
            let dec_koeff = (-4.60517 / (dec_s * self.sr)).exp() as f32;
            if att_n > 0 {
                (EnvPhase::Attack, 0.0, att_n, 1.0 / att_n as f32, hold_n, dec_koeff)
            } else if hold_n > 0 {
                (EnvPhase::Hold, 1.0, hold_n, 0.0, hold_n, dec_koeff)
            } else {
                (EnvPhase::Decay, 1.0, 0, 0.0, 0, dec_koeff)
            }
        } else {
            (EnvPhase::Aus, 1.0, 0, 0.0, 0, 1.0)
        };

        self.stimmen[platz] = Stimme {
            an: true,
            klang: ki as u16,
            ton,
            alt: false,
            pos: 0.0,
            anschlag: a,
            step_pan,
            step_rate,
            g: [a * faktor[0], a * faktor[1]],
            env_phase,
            env_wert,
            env_rest,
            env_att_schritt,
            env_hold_samples,
            env_dec_koeff,
            aus: 1.0,
            aus_schritt: 0.0,
            alter: self.zaehler,
        };
    }

    fn loslassen(&mut self, ton: u8) {
        let Some(def) = self.def.as_deref() else { return };
        for v in self.stimmen.iter_mut().filter(|v| v.an && !v.alt && v.ton == ton) {
            if let Some(k) = def.klaenge.get(v.klang as usize)
                && k.huellkurve.an
                && k.huellkurve.note_aus
                && matches!(v.env_phase, EnvPhase::Attack | EnvPhase::Hold)
            {
                v.env_phase = EnvPhase::Decay;
                v.env_rest = 0;
            }
        }
    }

    /// Einen Block rechnen: die Ereignisse der Spur (nach Zeit geordnet) anschlagen und alle
    /// Stimmen auf `l`/`r` addieren. `stopp` = alles ausblenden (der Ausgangsschutz hat
    /// ausgelöst); Stop und Springen des Transports gehören seit st-m-04 nicht mehr dazu.
    /// `muell` bekommt eine ausgediente Definition.
    pub fn rendern(&mut self, ev: &[Ev], l: &mut [f32], r: &mut [f32], stopp: bool, muell: &mut impl FnMut(Box<KitDef>)) {
        let n = l.len().min(r.len());
        self.rendern_mit(ev, n, stopp, muell, |kit, von, bis| {
            kit.stueck(&mut l[von..bis], &mut r[von..bis]);
        });
    }

    /// OSY-91: wie [`Self::rendern`], aber jede aktive Stimme schreibt in den Puffer ihres
    /// eigenen Zeilen-Kanals in `neben[ziele[v.klang] - basis]` (ausblendende Stimmen aus
    /// einer verworfenen Definition gehen in den Fallback-Puffer `fl`/`fr` der Spur).
    /// Reserviert keinen Speicher (Echtzeit im Audio-Thread).
    #[allow(clippy::too_many_arguments)]
    pub fn rendern_getrennt(
        &mut self,
        ev: &[Ev],
        ziele: &[usize],
        basis: usize,
        neben: &mut [crate::graph::RtKanal],
        fl: &mut [f32],
        fr: &mut [f32],
        stopp: bool,
        muell: &mut impl FnMut(Box<KitDef>),
    ) {
        let n = fl.len().min(fr.len());
        self.rendern_mit(ev, n, stopp, muell, |kit, von, bis| {
            kit.stueck_getrennt(von, bis, ziele, basis, neben, fl, fr);
        });
    }

    fn rendern_mit(&mut self, ev: &[Ev], n: usize, stopp: bool, muell: &mut impl FnMut(Box<KitDef>), mut rechnen: impl FnMut(&mut Self, usize, usize)) {
        if stopp {
            self.alle_aus();
        }
        let mut von = 0usize;
        for e in ev {
            if e.kind != 0 {
                continue;
            }
            let art = e.status & 0xF0;
            let ist_an = art == 0x90 && e.d2 > 0;
            let ist_aus = art == 0x80 || (art == 0x90 && e.d2 == 0);
            if !ist_an && !ist_aus {
                continue;
            }
            let o = (e.offset as usize).min(n);
            if o > von {
                rechnen(self, von, o);
                von = o;
            }
            if ist_an {
                let (step_pan, step_ht) = if e.flags & EV_FLAG_STEP_MOD != 0 {
                    let (p, h) = unpack_step_mod(e.param_id);
                    (p as f32 / 100.0, h)
                } else {
                    (0.0, 0)
                };
                self.anschlagen(e.d1, e.d2, step_pan, step_ht);
            } else {
                self.loslassen(e.d1);
            }
        }
        if n > von {
            rechnen(self, von, n);
        }
        if self.alt.is_some()
            && !self.stimmen.iter().any(|v| v.an && v.alt)
            && let Some(a) = self.alt.take()
        {
            muell(a);
        }
    }

    /// Alle Stimmen über ein Stück ohne Ereignis in ein gemeinsames Stereopaar.
    fn stueck(&mut self, l: &mut [f32], r: &mut [f32]) {
        if l.is_empty() {
            return;
        }
        let def_akt = self.def.as_deref();
        let def_alt = self.alt.as_deref();
        for v in self.stimmen.iter_mut().filter(|v| v.an) {
            let def = if v.alt { def_alt } else { def_akt };
            stimme_rechnen(v, def, l, r);
        }
    }

    /// Alle Stimmen über `[von..bis]` getrennt in ihre Zeilen-Kanäle.
    #[allow(clippy::too_many_arguments)]
    fn stueck_getrennt(&mut self, von: usize, bis: usize, ziele: &[usize], basis: usize, neben: &mut [crate::graph::RtKanal], fl: &mut [f32], fr: &mut [f32]) {
        if von >= bis {
            return;
        }
        let def_akt = self.def.as_deref();
        let def_alt = self.alt.as_deref();
        for v in self.stimmen.iter_mut().filter(|v| v.an) {
            let def = if v.alt { def_alt } else { def_akt };
            let ziel = (!v.alt)
                .then(|| ziele.get(v.klang as usize).copied())
                .flatten()
                .and_then(|z| z.checked_sub(basis))
                .filter(|&rel| rel < neben.len());
            if let Some(rel) = ziel {
                let [l, r] = &mut neben[rel].buf;
                stimme_rechnen(v, def, &mut l[von..bis], &mut r[von..bis]);
            } else {
                stimme_rechnen(v, def, &mut fl[von..bis], &mut fr[von..bis]);
            }
        }
    }

    /// Klingende Stimmen (für Tests).
    #[cfg(test)]
    fn klingend(&self) -> usize {
        self.stimmen.iter().filter(|v| v.an).count()
    }
}

/// Eine aktive Stimme über `l`/`r` (gleicher Länge) rechnen. Reserviert nichts.
fn stimme_rechnen(v: &mut Stimme, def: Option<&KitDef>, l: &mut [f32], r: &mut [f32]) {
    let n = l.len().min(r.len());
    if n == 0 {
        return;
    }
    let Some(k) = def.and_then(|d| d.klaenge.get(v.klang as usize)) else {
        v.an = false;
        return;
    };
    let Some(d) = k.daten.as_deref() else {
        v.an = false;
        return;
    };
    let laenge = d.l.len().min(d.r.len());
    // Faktor gleitet nur, wenn sich die Definition geändert hat; sonst bleibt er genau gleich
    let k_faktor = if v.step_pan == 0.0 {
        k.faktor
    } else {
        let (pl, pr) = pan_faktoren((k.pan + v.step_pan).clamp(-1.0, 1.0), k.mono);
        [k.gain * pl, k.gain * pr]
    };
    let ziel = [v.anschlag * k_faktor[0], v.anschlag * k_faktor[1]];
    let gleitet = ziel != v.g;
    let schritt = [(ziel[0] - v.g[0]) / n as f32, (ziel[1] - v.g[1]) / n as f32];
    let rate = k.rate * v.step_rate;
    let ganz = rate == 1.0;
    for i in 0..n {
        let (sl, sr) = if ganz {
            let j = v.pos as usize;
            if j >= laenge {
                v.an = false;
                break;
            }
            (d.l[j], d.r[j])
        } else {
            if v.pos >= laenge as f64 {
                v.an = false;
                break;
            }
            (kubisch(&d.l[..laenge], v.pos), kubisch(&d.r[..laenge], v.pos))
        };
        // AHDR-Hüllkurve fortschreiben
        let env = match v.env_phase {
            EnvPhase::Aus => 1.0,
            EnvPhase::Attack => {
                let w = v.env_wert;
                v.env_wert = (v.env_wert + v.env_att_schritt).min(1.0);
                v.env_rest = v.env_rest.saturating_sub(1);
                if v.env_rest == 0 {
                    v.env_wert = 1.0;
                    if v.env_hold_samples > 0 {
                        v.env_phase = EnvPhase::Hold;
                        v.env_rest = v.env_hold_samples;
                    } else {
                        v.env_phase = EnvPhase::Decay;
                    }
                }
                w
            }
            EnvPhase::Hold => {
                v.env_rest = v.env_rest.saturating_sub(1);
                if v.env_rest == 0 {
                    v.env_phase = EnvPhase::Decay;
                }
                1.0
            }
            EnvPhase::Decay => {
                let w = v.env_wert;
                v.env_wert *= v.env_dec_koeff;
                if v.env_wert < 1e-4 {
                    v.an = false;
                    break;
                }
                w
            }
        };
        let (gl, gr) = if gleitet { (v.g[0] + schritt[0] * (i + 1) as f32, v.g[1] + schritt[1] * (i + 1) as f32) } else { (v.g[0], v.g[1]) };
        let mul = if v.aus_schritt > 0.0 {
            let m = env * v.aus;
            v.aus -= v.aus_schritt;
            if v.aus <= 0.0 {
                l[i] += sl * gl * m;
                r[i] += sr * gr * m;
                v.an = false;
                break;
            }
            m
        } else {
            env
        };
        l[i] += sl * gl * mul;
        r[i] += sr * gr * mul;
        v.pos += rate;
    }
    v.g = ziel;
}

/// Kubische Interpolation (Catmull-Rom) an der Stelle `pos`; außerhalb des Samples ist Stille.
#[inline]
fn kubisch(x: &[f32], pos: f64) -> f32 {
    let i = pos.floor();
    let t = (pos - i) as f32;
    let i = i as isize;
    let w = |j: isize| if j >= 0 && (j as usize) < x.len() { x[j as usize] } else { 0.0 };
    let (p0, p1, p2, p3) = (w(i - 1), w(i), w(i + 1), w(i + 2));
    let a = -0.5 * p0 + 1.5 * p1 - 1.5 * p2 + 0.5 * p3;
    let b = p0 - 2.5 * p1 + 2.0 * p2 - 0.5 * p3;
    let c = -0.5 * p0 + 0.5 * p2;
    ((a * t + b) * t + c) * t + p1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clips::midi_ev;
    use osynth_modell::{Inhalt, Klang};

    const SR: u32 = 48_000;

    fn daten(werte: Vec<f32>) -> Arc<Gerendert> {
        Arc::new(Gerendert { l: werte.clone(), r: werte, mono: false, zeitfaktor: 1.0, warp: None, band: None })
    }

    fn klang(name: &str, ton: u8) -> Klang {
        Klang::neu(name, ton, SampleVerweis { datei: format!("{name}.wav"), inhalt: Inhalt::von_bytes(name.as_bytes()), bytes: 1 })
    }

    /// Kit mit Kick (36, konstant 0,5 über 4800 Samples), Hat zu (42) und Hat offen (46), beide Choke 1.
    fn kit() -> (DrumKit, Arc<Gerendert>, Arc<Gerendert>) {
        let lang = daten(vec![0.5; 4800]);
        let kurz = daten(vec![0.25; 480]);
        let mut k = DrumKit::default();
        k.klang_setzen(klang("Kick", 36));
        k.klang_setzen(klang("Hat zu", 42));
        k.klang_setzen(klang("Hat offen", 46));
        (k, lang, kurz)
    }

    fn bauen(k: &DrumKit, lang: &Arc<Gerendert>, kurz: &Arc<Gerendert>) -> KitDef {
        KitDef::aus(k, &mut |s| Some(if s.datei.starts_with("Hat zu") { kurz.clone() } else { lang.clone() }))
    }

    fn lauf(kit: &mut RtKit, ev: &[Ev], n: usize, stopp: bool) -> Vec<f32> {
        let (mut l, mut r) = (vec![0f32; n], vec![0f32; n]);
        kit.rendern(ev, &mut l, &mut r, stopp, &mut |_| {});
        assert_eq!(l, r);
        l
    }

    #[test]
    fn anschlag_auf_dem_sample_und_pegel() {
        let (k, lang, kurz) = kit();
        let mut rt = RtKit::neu(SR, bauen(&k, &lang, &kurz));
        let a = lauf(&mut rt, &[midi_ev(100, 0x90, 36, 127)], 256, false);
        assert!(a[..100].iter().all(|x| *x == 0.0));
        assert!(a[100..].iter().all(|x| *x == 0.5), "voller Anschlag = Originalpegel");
        // Note-Aus beendet den One-Shot nicht; unbekannter Ton bleibt still
        let a = lauf(&mut rt, &[midi_ev(0, 0x80, 36, 0), midi_ev(10, 0x90, 99, 127)], 256, false);
        assert!(a.iter().all(|x| *x == 0.5));
        // halber Anschlag: Pegel × (64/127)²
        let mut rt = RtKit::neu(SR, bauen(&k, &lang, &kurz));
        let a = lauf(&mut rt, &[midi_ev(0, 0x90, 36, 64)], 64, false);
        assert!((a[0] - 0.5 * (64.0f32 / 127.0).powi(2)).abs() < 1e-7);
        // am Ende des Samples ist Schluss
        let a = lauf(&mut rt, &[], 6000, false);
        assert!(a[4800 - 64..].iter().all(|x| *x == 0.0));
        assert_eq!(rt.klingend(), 0);
    }

    #[test]
    fn neuanschlag_blendet_den_alten_aus() {
        let (k, lang, kurz) = kit();
        let mut rt = RtKit::neu(SR, bauen(&k, &lang, &kurz));
        lauf(&mut rt, &[midi_ev(0, 0x90, 36, 127)], 1000, false);
        let a = lauf(&mut rt, &[midi_ev(0, 0x90, 36, 127)], 1000, false);
        // neue Stimme sofort voll, alte blendet in AUS_S (192 Samples) linear aus: Summe fällt von 1,0 auf 0,5
        assert!((a[0] - 1.0).abs() < 1e-6);
        let aus = (AUS_S * SR as f64) as usize;
        assert!((a[aus / 2] - 0.75).abs() < 0.01, "{}", a[aus / 2]);
        assert!(a[aus + 1..].iter().all(|x| *x == 0.5));
        // kein Sprung größer als ein Ausblendschritt
        let max = a.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0f32, f32::max);
        assert!(max <= 0.5 / aus as f32 * 1.01, "Sprung {max}");
        assert_eq!(rt.klingend(), 1);
    }

    #[test]
    fn choke_gruppe_schneidet_ab() {
        let (k, lang, kurz) = kit();
        let mut rt = RtKit::neu(SR, bauen(&k, &lang, &kurz));
        // Hat offen (lang) klingt, die Kick auch; Hat zu schneidet nur die offene Hat ab
        lauf(&mut rt, &[midi_ev(0, 0x90, 46, 127), midi_ev(0, 0x90, 36, 127)], 500, false);
        let a = lauf(&mut rt, &[midi_ev(100, 0x90, 42, 127)], 1000, false);
        assert!(a[..100].iter().all(|x| *x == 1.0), "Hat offen + Kick");
        let aus = (AUS_S * SR as f64) as usize;
        // nach dem Ausblenden: Kick (0,5) + Hat zu (0,25) bis zu deren Ende bei 100 + 480
        assert!(a[100 + aus + 1..580].iter().all(|x| (*x - 0.75).abs() < 1e-6));
        assert!(a[581..].iter().all(|x| *x == 0.5), "nur noch die Kick");
        // ohne Choke-Gruppe schneidet nichts ab
        let mut k2 = k.clone();
        for x in &mut k2.klaenge {
            x.choke = 0;
        }
        let mut rt = RtKit::neu(SR, bauen(&k2, &lang, &kurz));
        lauf(&mut rt, &[midi_ev(0, 0x90, 46, 127)], 500, false);
        let a = lauf(&mut rt, &[midi_ev(0, 0x90, 42, 127)], 400, false);
        assert!(a.iter().all(|x| (*x - 0.75).abs() < 1e-6));
    }

    /// `stopp` blendet alles aus: Das löst seit st-m-04 nur noch der Ausgangsschutz aus (Stop und
    /// Springen des Transports lassen die Klänge ausklingen, siehe `tests/steps.rs`).
    #[test]
    fn stopp_blendet_alles_aus() {
        let (k, lang, kurz) = kit();
        let mut rt = RtKit::neu(SR, bauen(&k, &lang, &kurz));
        lauf(&mut rt, &[midi_ev(0, 0x90, 36, 127), midi_ev(0, 0x90, 46, 127)], 256, false);
        let a = lauf(&mut rt, &[], 1024, true);
        let aus = (STOPP_S * SR as f64) as usize;
        assert!(a[0] > 0.99 && a[aus / 2] > 0.4 && a[aus / 2] < 0.6);
        assert!(a[aus + 1..].iter().all(|x| *x == 0.0));
        assert_eq!(rt.klingend(), 0);
        // ein Anschlag im selben Block wie der Stopp klingt
        lauf(&mut rt, &[midi_ev(0, 0x90, 36, 127)], 256, false);
        let a = lauf(&mut rt, &[midi_ev(0, 0x90, 46, 127)], 2048, true);
        assert!(a[aus + 1..].iter().all(|x| *x == 0.5));
    }

    #[test]
    fn pan_tonhoehe_und_lautstaerke() {
        let (mut k, _, kurz) = kit();
        // Sinus 480 Hz, 0,2 s
        let sinus = daten((0..9600).map(|i| (std::f64::consts::TAU * 480.0 * i as f64 / SR as f64).sin() as f32 * 0.5).collect());
        k.klang_mut(36).unwrap().pan = -1.0;
        k.klang_mut(36).unwrap().lautstaerke_db = -6.0;
        k.klang_mut(46).unwrap().halbtoene = 12.0;
        let mut rt = RtKit::neu(SR, bauen(&k, &sinus, &kurz));
        let (mut l, mut r) = (vec![0f32; 2048], vec![0f32; 2048]);
        rt.rendern(&[midi_ev(0, 0x90, 36, 127)], &mut l, &mut r, false, &mut |_| {});
        // Stereo-Sample ganz links: rechts still, links −6 dB
        assert!(r.iter().all(|x| x.abs() < 1e-7));
        let spitze = l.iter().fold(0f32, |a, x| a.max(x.abs()));
        assert!((20.0 * (spitze / 0.5).log10() + 6.0).abs() < 0.05, "{spitze}");
        // eine Oktave höher: doppelt so viele Nulldurchgänge, halb so lang
        let mut rt = RtKit::neu(SR, bauen(&k, &sinus, &kurz));
        let a = lauf(&mut rt, &[midi_ev(0, 0x90, 46, 127)], 9600, false);
        let gipfel = (1..4799).filter(|&i| a[i] > 0.4 && a[i] > a[i - 1] && a[i] >= a[i + 1]).count();
        assert_eq!(gipfel, 96, "960 Hz über 0,1 s");
        assert!(a[4800..].iter().all(|x| *x == 0.0), "halb so lang");
        let spitze = a.iter().fold(0f32, |m, x| m.max(x.abs()));
        assert!((spitze - 0.5).abs() < 0.01, "Pegel bleibt: {spitze}");
    }

    #[test]
    fn neue_definition_laesst_stimmen_weiterlaufen() {
        let (mut k, lang, kurz) = kit();
        let mut rt = RtKit::neu(SR, bauen(&k, &lang, &kurz));
        lauf(&mut rt, &[midi_ev(0, 0x90, 36, 127)], 256, false);
        // Lautstärke −6 dB: die Stimme gleitet über einen Block auf den neuen Wert
        k.klang_mut(36).unwrap().lautstaerke_db = -6.0206;
        let muell = rt.setzen(Box::new(bauen(&k, &lang, &kurz)));
        assert!(muell[0].is_none() && muell[1].is_some(), "alte Definition sofort zurück");
        let a = lauf(&mut rt, &[], 256, false);
        assert!(a[0] < 0.5 && a[0] > 0.49 && (a[255] - 0.25).abs() < 1e-4, "{} {}", a[0], a[255]);
        let a = lauf(&mut rt, &[], 256, false);
        assert!(a.iter().all(|x| (*x - 0.25).abs() < 1e-4));
        // Klang entfernt: die Stimme blendet mit der alten Definition aus, die erst danach zurückgeht
        k.klaenge.retain(|x| x.ton != 36);
        let muell = rt.setzen(Box::new(bauen(&k, &lang, &kurz)));
        assert!(muell[0].is_none() && muell[1].is_none(), "alte Definition wird noch gebraucht");
        let mut zurueck = 0;
        let (mut l, mut r) = (vec![0f32; 128], vec![0f32; 128]);
        rt.rendern(&[], &mut l, &mut r, false, &mut |_| zurueck += 1);
        assert!(l[0] > 0.2 && l[127] > 0.0 && l[127] < l[0]);
        assert_eq!(zurueck, 0);
        let (mut l, mut r) = (vec![0f32; 128], vec![0f32; 128]);
        rt.rendern(&[], &mut l, &mut r, false, &mut |_| zurueck += 1);
        assert!(l[127] == 0.0);
        assert_eq!(zurueck, 1, "alte Definition zurück, sobald nichts mehr daraus klingt");
        assert_eq!(rt.klingend(), 0);
    }

    #[test]
    fn stimmen_reichen_und_weichen() {
        let (k, lang, kurz) = kit();
        let mut k = k;
        k.klaenge.clear();
        for t in 0..40u8 {
            k.klang_setzen(klang(&format!("K{t}"), 40 + t));
        }
        let mut rt = RtKit::neu(SR, bauen(&k, &lang, &kurz));
        let ev: Vec<Ev> = (0..40u8).map(|t| midi_ev(0, 0x90, 40 + t, 127)).collect();
        let a = lauf(&mut rt, &ev, 64, false);
        assert_eq!(rt.klingend(), STIMMEN);
        assert!((a[0] - 0.5 * STIMMEN as f32).abs() < 1e-4, "{}", a[0]);
    }

    #[test]
    fn kubisch_trifft_stuetzstellen() {
        let x = [0.0, 1.0, 0.5, -0.25, 0.0];
        for (i, v) in x.iter().enumerate() {
            assert_eq!(kubisch(&x, i as f64), *v);
        }
        assert!((kubisch(&x, 1.5) - 0.875).abs() < 0.2);
        assert_eq!(kubisch(&x, 10.0), 0.0);
    }

    #[test]
    fn osy69_step_pan_tonhoehe_und_ahdr_huellkurve() {
        use crate::clips::pack_step_mod;
        let (mut k, _, kurz) = kit();
        let sinus = daten((0..9600).map(|i| (std::f64::consts::TAU * 480.0 * i as f64 / SR as f64).sin() as f32 * 0.5).collect());

        // 1. Pro-Step-Pan (−100 % = ganz links) und Pro-Step-Tonhöhe (+12 Halbtöne = Oktave höher)
        let mut rt = RtKit::neu(SR, bauen(&k, &sinus, &kurz));
        let mut ev = midi_ev(0, 0x90, 36, 127);
        ev.flags |= EV_FLAG_STEP_MOD;
        ev.param_id = pack_step_mod(-100, 12);
        let (mut l, mut r) = (vec![0f32; 9600], vec![0f32; 9600]);
        rt.rendern(&[ev], &mut l, &mut r, false, &mut |_| {});
        assert!(r.iter().all(|x| x.abs() < 1e-7), "Step-Pan −100 % muss rechts stumm lassen");
        let gipfel = (1..4799).filter(|&i| l[i] > 0.4 && l[i] > l[i - 1] && l[i] >= l[i + 1]).count();
        assert_eq!(gipfel, 96, "Step-Tonhöhe +12 st muss 960 Hz spielen");
        assert!(l[4800..].iter().all(|x| *x == 0.0), "Oktave höher ist halb so lang");

        // 2. AHDR-Hüllkurve: Attack 10 ms (480 Samples), Hold 10 ms (480), Decay 20 ms (960)
        let lang = daten(vec![0.5; 24_000]);
        k.klang_mut(36).unwrap().huellkurve = KlangHuellkurve { an: true, attack_ms: 10.0, hold_ms: 10.0, decay_ms: 20.0, note_aus: false };
        let mut rt = RtKit::neu(SR, bauen(&k, &lang, &kurz));
        let a = lauf(&mut rt, &[midi_ev(0, 0x90, 36, 127)], 8000, false);
        assert!(a[0].abs() < 1e-5, "Attack startet bei 0, war {}", a[0]);
        assert!((a[240] - 0.25).abs() < 0.02, "Halbe Attack-Zeit ≈ 0,25, war {}", a[240]);
        assert!((a[600] - 0.5).abs() < 1e-4, "Hold-Phase voll bei 0,5, war {}", a[600]);
        assert!(a[960 + 960] < 0.02, "Nach 20 ms Decay stark abgefallen, war {}", a[1920]);
        assert_eq!(a[7999], 0.0, "Stimme endet nach Decay sauber");

        // 3. Gate-Modus (`note_aus = true`): Note-Aus nach 5 ms startet Decay vorzeitig trotz langem Hold
        k.klang_mut(36).unwrap().huellkurve = KlangHuellkurve { an: true, attack_ms: 0.0, hold_ms: 500.0, decay_ms: 10.0, note_aus: true };
        let mut rt = RtKit::neu(SR, bauen(&k, &lang, &kurz));
        let a = lauf(&mut rt, &[midi_ev(0, 0x90, 36, 127), midi_ev(240, 0x80, 36, 0)], 4000, false);
        assert!((a[100] - 0.5).abs() < 1e-5, "Vor Note-Aus voll");
        assert!(a[240 + 480] < 0.02, "Nach Note-Aus + 10 ms Decay abgefallen, war {}", a[720]);
    }
}
