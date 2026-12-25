//! Clips im Audio-Thread: Audio sample-genau abspielen, Noten als Note-On/Off-Ereignisse.
//!
//! Die Steuerung übersetzt die Clips einer Spur in eine [`ClipListe`] (absolute Schläge,
//! fertig gerenderte Samples) und tauscht sie als Ganzes aus. Der Audio-Thread liest nur.
use crate::gemeinsam::{MAX_NOTEN_AKTIV, schieben};
use crate::zeit::Zeitachse;
use osynth_ipc::{Ev, MAX_EVENTS};
use osynth_modell::{ClipInhalt, Spur};
use std::sync::Arc;

/// Fertig gerendertes Sample auf der Abtastrate der Engine, schon gedehnt und verschoben.
#[derive(Debug, Default)]
pub(crate) struct Gerendert {
    pub l: Vec<f32>,
    pub r: Vec<f32>,
    /// Original war mono (für das Pan-Gesetz)
    pub mono: bool,
    /// Zeitfaktor, mit dem gerendert wurde (für den Versatz)
    pub zeitfaktor: f64,
    /// Entlang der Tempo-Karte gerendert (OSY-23): Lage des Inhalts über die Karte statt über
    /// den Zeitfaktor
    pub warp: Option<crate::tempoclips::Warp>,
    /// Danach wie ein Band schneller oder langsamer gemacht (OSY-22, Varispeed und MIDI):
    /// Geschwindigkeit, mit der die Frames zusammenrücken
    pub band: Option<f64>,
}

impl Gerendert {
    /// Frame, an dem die Stelle `inhalt_s` des Clipinhalts (Sekunden wie `versatz_s`) liegt.
    pub fn frame_bei(&self, inhalt_s: f64, abtastrate: u32) -> f64 {
        let f = match &self.warp {
            None => inhalt_s * self.zeitfaktor * abtastrate as f64,
            Some(w) => w.sekunden(inhalt_s) * abtastrate as f64,
        };
        match self.band {
            Some(v) => f / v,
            None => f,
        }
    }
}

#[derive(Debug)]
pub(crate) struct RtAudioClip {
    /// Schläge, absolut
    pub start: f64,
    pub ende: f64,
    /// `None` = noch nicht gerendert, der Clip ist so lange still
    pub daten: Option<Arc<Gerendert>>,
    /// Anfang im gerenderten Sample
    pub versatz: usize,
    pub wiederholen: bool,
    pub pegel: f32,
    /// Ein-/Ausblenden in Schlägen
    pub ein: f64,
    pub aus: f64,
    /// Exponent der Blendenkurve (OSY-88, `osynth_modell::blende_exponent`): 1 = gerade Linie.
    /// Gilt nur für die eigenen Blenden, die Kantenblende bleibt gerade.
    pub ein_exp: f64,
    pub aus_exp: f64,
    /// Kantenblende in Samples (2 ms), wo keine eigene Blende eingestellt ist; 0 = aus
    pub kante: f64,
    /// Loop (OSY-11): Länge eines Durchgangs in Schlägen, 0 = kein Loop
    pub schleife: f64,
    /// Schlag, an dem der erste Durchgang beginnt (`start − versatz`, kann vor `start` liegen)
    pub schleife_anker: f64,
    /// Anfang und Ende des ganzen Clips in Schlägen: Darauf beziehen sich die Blenden. Gleich
    /// `start`/`ende`, außer der Clip ist für die Tempo-Karte in Stücke geteilt (OSY-23).
    pub kopf: f64,
    pub fuss: f64,
}

/// Sortierter Kanten-Index einer Spur für O(log C)-Überblendungsabfragen (OSY-54).
/// Wird einmal je Spur in [`ClipListe::aus_spur_bezug`] gebaut statt O(C²) je Clip zu scannen.
pub(crate) struct UeberIndex<'a> {
    starts: Vec<(f64, &'a str)>,
    enden: Vec<(f64, &'a str)>,
}

impl<'a> UeberIndex<'a> {
    pub fn neu(spur: &'a Spur) -> Self {
        let braucht = spur.clips.iter().any(|c| {
            !c.stumm
                && matches!(
                    &c.inhalt,
                    ClipInhalt::Audio(a) if (a.ueber_anfang > 0.0 && a.ueber_anfang.is_finite())
                        || (a.ueber_ende > 0.0 && a.ueber_ende.is_finite())
                )
        });
        if !braucht {
            return UeberIndex { starts: Vec::new(), enden: Vec::new() };
        }
        let mut starts = Vec::with_capacity(spur.clips.len());
        let mut enden = Vec::with_capacity(spur.clips.len());
        for d in &spur.clips {
            if !d.stumm && matches!(d.inhalt, ClipInhalt::Audio(_)) {
                if d.position.is_finite() {
                    starts.push((d.position, d.id.as_str()));
                }
                let ende = d.position + d.laenge;
                if ende.is_finite() {
                    enden.push((ende, d.id.as_str()));
                }
            }
        }
        starts.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        enden.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        UeberIndex { starts, enden }
    }

    #[inline]
    fn grenzt(arr: &[(f64, &str)], schlag: f64, eigene_id: &str) -> bool {
        const NAH: f64 = 1e-6;
        if !schlag.is_finite() || arr.is_empty() {
            return false;
        }
        let eps = (schlag.abs() * 1e-15).max(2e-6);
        let lo = arr.partition_point(|&(t, _)| t < schlag - eps);
        for &(t, id) in &arr[lo..] {
            if t > schlag + eps {
                break;
            }
            if id != eigene_id && (t - schlag).abs() < NAH {
                return true;
            }
        }
        false
    }

    /// Gewünschte Überblendung (Schläge vorne, hinten) in O(log C).
    pub fn wunsch(&self, c: &osynth_modell::Clip, a: &osynth_modell::AudioClip) -> (f64, f64) {
        let ende = c.position + c.laenge;
        let vor = if a.ueber_anfang > 0.0 && a.ueber_anfang.is_finite() && Self::grenzt(&self.enden, c.position, &c.id) {
            a.ueber_anfang
        } else {
            0.0
        };
        let nach = if a.ueber_ende > 0.0 && a.ueber_ende.is_finite() && Self::grenzt(&self.starts, ende, &c.id) {
            a.ueber_ende
        } else {
            0.0
        };
        (vor, nach)
    }
}

/// Wie weit ein Audioclip über seine Grenzen hinaus klingt (Schläge vorne, hinten): Überblendung
/// aus `AudioClip::ueber_anfang`/`ueber_ende`, nur wo ein anderer, nicht stummer Audioclip
/// derselben Spur direkt angrenzt (sonst 0, z. B. nachdem einer verschoben wurde). Vorne höchstens
/// so weit, wie das Sample vor dem Versatz Ton hat (mit Loop: beliebig, der Durchgang davor
/// klingt), hinten höchstens bis zum Ende der gerenderten Daten.
pub(crate) fn ueberblendung_mit(
    ueber: &UeberIndex<'_>,
    c: &osynth_modell::Clip,
    a: &osynth_modell::AudioClip,
    versatz: usize,
    spb: f64,
    daten: Option<&Gerendert>,
) -> (f64, f64) {
    let (mut vor, mut nach) = ueber.wunsch(c, a);
    if c.schleife.is_none() && spb > 0.0 {
        vor = vor.min(versatz as f64 / spb);
        vor = vor.min(c.position.max(0.0));
        if let Some(d) = daten
            && !a.wiederholen
        {
            let n = d.l.len().min(d.r.len()) as f64;
            nach = nach.min(((n - versatz as f64) / spb - c.laenge).max(0.0));
        }
    }
    (vor.max(0.0), nach.max(0.0))
}

/// Gewünschte Überblendung (Schläge vorne, hinten) ohne vorbereiteten Index.
#[allow(dead_code)]
pub(crate) fn ueber_wunsch(spur: &Spur, c: &osynth_modell::Clip, a: &osynth_modell::AudioClip) -> (f64, f64) {
    UeberIndex::neu(spur).wunsch(c, a)
}

/// Standard-Blende an Clipkanten (Stevens Entscheidung: 2 ms)
pub(crate) const KANTENBLENDE_S: f64 = 0.002;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RtNote {
    pub start: f64,
    pub ende: f64,
    pub tonhoehe: u8,
    pub anschlag: u8,
    pub kanal: u8,
    /// Pro-Step-Pan (−100…+100, OSY-69)
    pub pan: i8,
    /// Pro-Step-Halbtöne für das Drum-Kit (−24…+24, OSY-69)
    pub halbtoene: i8,
    /// Spur spielt über das eingebaute Drum-Kit (Step-Mod per EV_FLAG_STEP_MOD)
    pub kit_mod: bool,
}

#[inline]
pub(crate) fn pack_step_mod(pan: i8, halbtoene: i8) -> u32 {
    (pan as u8 as u32) | ((halbtoene as u8 as u32) << 8)
}

#[inline]
pub(crate) fn unpack_step_mod(param_id: u32) -> (i8, i8) {
    ((param_id & 0xFF) as u8 as i8, ((param_id >> 8) & 0xFF) as u8 as i8)
}

/// Schwellenwert (Schläge), ab dem ein Audioclip getrennt in `lang_audio` geführt wird,
/// damit lange Clips (Stems/Atmosphären) das Präfix-Maximum `audio_max_ende` kurzer Clips
/// nicht aufblähen und die Suche je RT-Block strikt O(log C + K_aktiv) bleibt.
const LANG_CLIP_SCHWELLE: f64 = 16.0;

/// Alle Clips einer Spur, fertig für den Audio-Thread.
#[derive(Debug, Default)]
pub(crate) struct ClipListe {
    /// Kurze Clips (≤ `LANG_CLIP_SCHWELLE`), nach `start` sortiert (Präfix-Maximum in `audio_max_ende`)
    pub audio: Vec<RtAudioClip>,
    /// `audio_max_ende[i] = max_{j <= i} audio[j].ende` (in Schlägen)
    pub audio_max_ende: Vec<f64>,
    /// Lange Clips (> `LANG_CLIP_SCHWELLE`), nach `start` sortiert
    pub lang_audio: Vec<RtAudioClip>,
    /// `lang_max_ende[i] = max_{j <= i} lang_audio[j].ende` (in Schlägen)
    pub lang_max_ende: Vec<f64>,
    /// nach `start` sortiert
    pub noten: Vec<RtNote>,
    /// CC, Pitchbend, Aftertouch der MIDI-Clips (OSY-24)
    pub regler: crate::regler::ReglerListe,
}

/// Render-Schlüssel für das vorgerenderte Sample einer eingefrorenen Spur (OSY-32).
pub(crate) fn freeze_schluessel(ef: &osynth_modell::Eingefroren, bezug: &crate::tempoclips::Bezug, sr: u32) -> crate::samples::RenderSchluessel {
    let a = osynth_modell::AudioClip::neu(ef.sample.clone());
    let (zf, band) = match bezug.lauf {
        crate::tempoclips::Tempolauf::Normal => (1.0, None),
        crate::tempoclips::Tempolauf::Tempo(v) => (1.0 / v, None),
        crate::tempoclips::Tempolauf::Band(v) => (1.0, Some(v)),
    };
    crate::samples::RenderSchluessel::fest(&a, zf, band, sr)
}

impl ClipListe {
    /// Clips einer Spur bei festem Tempo übersetzen. `holen` liefert das gerenderte Sample
    /// eines Audioclips (oder `None`, solange es noch rendert). `muster` = Muster des Projekts
    /// (OSY-26): ein Muster-Clip spielt die Noten aus `Muster::noten`, wiederholt über seine Länge.
    #[allow(dead_code)] // Tests; die Steuerung nimmt `aus_spur_bezug`
    pub fn aus_spur(
        spur: &Spur,
        muster: &[osynth_modell::Muster],
        tempo: f64,
        abtastrate: u32,
        holen: &mut dyn FnMut(&osynth_modell::AudioClip) -> Option<Arc<Gerendert>>,
    ) -> ClipListe {
        let bezug = crate::tempoclips::Bezug::fest(tempo);
        ClipListe::aus_spur_bezug(spur, muster, &bezug, abtastrate, &mut |a, _| holen(a), &|_| None)
    }

    /// Clips einer Spur entlang der Tempo-Karte übersetzen (OSY-23). `holen` liefert das
    /// gerenderte Sample zu einem Render-Schlüssel, `dauer` die Länge eines Samples in Sekunden,
    /// sobald sie bekannt ist.
    pub fn aus_spur_bezug(
        spur: &Spur,
        muster: &[osynth_modell::Muster],
        bezug: &crate::tempoclips::Bezug,
        abtastrate: u32,
        holen: &mut crate::tempoclips::Holen,
        dauer: &dyn Fn(&osynth_modell::Inhalt) -> Option<f64>,
    ) -> ClipListe {
        let mut liste = ClipListe::default();
        // OSY-32: Eingefrorene Spur spielt ihr vorgerendertes 32-Bit-WAV exakt 1:1 (ohne
        // Kantenblende) statt Clips/MIDI/Drum-Kit; Fader, Pan, Sends und Automation bleiben live.
        if let Some(ef) = &spur.eingefroren {
            if ef.ende_schlaege > ef.start_schlaege && ef.start_schlaege.is_finite() && ef.ende_schlaege.is_finite() {
                let a = osynth_modell::AudioClip::neu(ef.sample.clone());
                let schl = freeze_schluessel(ef, bezug, abtastrate);
                let daten = holen(&a, &schl);
                liste.audio.push(RtAudioClip {
                    start: ef.start_schlaege,
                    ende: ef.ende_schlaege,
                    daten,
                    versatz: 0,
                    wiederholen: false,
                    pegel: 1.0,
                    ein: 0.0,
                    aus: 0.0,
                    ein_exp: 1.0,
                    aus_exp: 1.0,
                    kante: 0.0,
                    schleife: 0.0,
                    schleife_anker: ef.start_schlaege,
                    kopf: ef.start_schlaege,
                    fuss: ef.ende_schlaege,
                });
            }
            liste.audio_index_bauen();
            return liste;
        }
        // „Varispeed und MIDI“ (OSY-22) versetzt Noten um Halbtöne. Auf einer Spur mit Drum-Kit
        // wählt die Note den Klang, dort bleibt sie stehen (Logic nimmt Drums ebenfalls aus).
        let kit = spur.drumkit_aktiv().is_some();
        let ton = |t: u8| if kit { t } else { bezug.tonhoehe(t) };
        let ueber = UeberIndex::neu(spur);
        for c in &spur.clips {
            if c.stumm || !(c.laenge > 0.0 && c.laenge.is_finite()) || !c.position.is_finite() {
                continue;
            }
            match &c.inhalt {
                ClipInhalt::Audio(a) => crate::tempoclips::audio(&ueber, c, a, bezug, abtastrate, holen, dauer, &mut liste.audio),
                ClipInhalt::Midi(m) => liste.noten_ausrollen(c, &m.noten, c.durchgang(), c.abschnitte(), &ton),
                // OSY-26 / OSY-69: Muster-Clip = Noten des Musters inkl. Zeilen-Notenlänge, Pan & Tonhöhe je Step
                ClipInhalt::Muster(mc) => {
                    if let Some(m) = muster.iter().find(|m| m.id == mc.muster) {
                        liste.step_noten_ausrollen(c, &m.step_noten(!kit), m.dauer(), osynth_modell::muster::clip_abschnitte(c, m), &ton, kit);
                    }
                }
            }
        }
        liste.audio_index_bauen();
        liste.noten.sort_by(|a, b| a.start.total_cmp(&b.start));
        liste.regler = crate::regler::ReglerListe::aus_spur(spur);
        liste
    }

    #[inline]
    pub fn hat_audio(&self) -> bool {
        !self.audio.is_empty() || !self.lang_audio.is_empty()
    }

    fn audio_index_bauen(&mut self) {
        self.lang_audio.clear();
        let mut kurz = Vec::with_capacity(self.audio.len());
        for c in self.audio.drain(..) {
            if c.ende - c.start > LANG_CLIP_SCHWELLE {
                self.lang_audio.push(c);
            } else {
                kurz.push(c);
            }
        }
        self.audio = kurz;
        self.audio.sort_by(|a, b| a.start.total_cmp(&b.start));
        self.audio_max_ende.clear();
        self.audio_max_ende.reserve(self.audio.len());
        let mut mx = f64::NEG_INFINITY;
        for c in &self.audio {
            if c.ende > mx {
                mx = c.ende;
            }
            self.audio_max_ende.push(mx);
        }
        self.lang_audio.sort_by(|a, b| a.start.total_cmp(&b.start));
        self.lang_max_ende.clear();
        self.lang_max_ende.reserve(self.lang_audio.len());
        let mut lmx = f64::NEG_INFINITY;
        for c in &self.lang_audio {
            if c.ende > lmx {
                lmx = c.ende;
            }
            self.lang_max_ende.push(lmx);
        }
    }

    /// Noten eines Clips in absolute Noten übersetzen. Loop: die Noten jedes Durchgangs werden
    /// hier (nicht im Audio-Thread) zu eigenen Noten. Jede endet spätestens am Ende ihres
    /// Durchgangs, so bleibt an der Loop-Grenze nichts hängen. Ohne Loop gibt es genau einen
    /// Abschnitt. `ton` versetzt die Tonhöhe (Varispeed und MIDI).
    fn noten_ausrollen(&mut self, c: &osynth_modell::Clip, noten: &[osynth_modell::Note], durchgang: f64, abschnitte: osynth_modell::Abschnitte, ton: &dyn Fn(u8) -> u8) {
        for ab in abschnitte {
            let bis = ab.inhalt + (ab.ende - ab.anfang);
            for n in noten {
                if n.stumm || !(n.start >= ab.inhalt) || n.start >= bis || n.start >= durchgang || !(n.laenge > 0.0) || n.tonhoehe > 127 {
                    continue;
                }
                let a = ab.anfang + (n.start - ab.inhalt);
                let e = (ab.anfang + (n.start + n.laenge - ab.inhalt)).min(ab.ende);
                self.noten.push(RtNote {
                    start: c.position + a,
                    ende: c.position + e,
                    tonhoehe: ton(n.tonhoehe),
                    anschlag: n.anschlag.clamp(1, 127),
                    kanal: n.kanal & 0x0F,
                    pan: 0,
                    halbtoene: 0,
                    kit_mod: false,
                });
            }
        }
    }

    fn step_noten_ausrollen(
        &mut self,
        c: &osynth_modell::Clip,
        noten: &[osynth_modell::StepNote],
        durchgang: f64,
        abschnitte: osynth_modell::Abschnitte,
        ton: &dyn Fn(u8) -> u8,
        kit_mod: bool,
    ) {
        for ab in abschnitte {
            let bis = ab.inhalt + (ab.ende - ab.anfang);
            for sn in noten {
                let n = &sn.note;
                if !(n.start >= ab.inhalt) || n.start >= bis || n.start >= durchgang || !(n.laenge > 0.0) || n.tonhoehe > 127 {
                    continue;
                }
                let a = ab.anfang + (n.start - ab.inhalt);
                let e = (ab.anfang + (n.start + n.laenge - ab.inhalt)).min(ab.ende);
                self.noten.push(RtNote {
                    start: c.position + a,
                    ende: c.position + e,
                    tonhoehe: ton(n.tonhoehe),
                    anschlag: n.anschlag.clamp(1, 127),
                    kanal: n.kanal & 0x0F,
                    pan: sn.pan,
                    halbtoene: sn.halbtoene,
                    kit_mod,
                });
            }
        }
    }

    /// Audioclips im Stück `[s0, s0+len)` der Zeitachse in `l`/`r` (Länge `len`) mischen.
    pub fn audio_rendern(&self, zeit: &Zeitachse, s0: i64, l: &mut [f32], r: &mut [f32]) {
        let len = l.len().min(r.len());
        if !self.hat_audio() || len == 0 {
            return;
        }
        let s1 = s0.saturating_add(len as i64);
        let b0 = zeit.schlag(s0) - 1e-6;
        let b1 = zeit.schlag(s1) + 1e-6;
        // Lange Clips zuerst (erhält Summierungsreihenfolge bei typischen Stems + kurzen Clips)
        if !self.lang_audio.is_empty() {
            let (clips, index_aktiv) = if self.lang_max_ende.len() == self.lang_audio.len() {
                let ende_idx = self.lang_audio.partition_point(|c| c.start <= b1);
                let start_idx = self.lang_max_ende[..ende_idx].partition_point(|&mx| mx < b0);
                (&self.lang_audio[start_idx..ende_idx], true)
            } else {
                (&self.lang_audio[..], false)
            };
            for c in clips {
                if index_aktiv && (c.ende < b0 || c.start > b1) {
                    continue;
                }
                audio_clip_rendern(c, zeit, s0, s1, l, r);
            }
        }
        // Kurze Clips mit beschränktem Präfix-Maximum -> strikt O(log C + K_aktiv)
        if !self.audio.is_empty() {
            let (clips, index_aktiv) = if self.audio_max_ende.len() == self.audio.len() {
                let ende_idx = self.audio.partition_point(|c| c.start <= b1);
                let start_idx = self.audio_max_ende[..ende_idx].partition_point(|&mx| mx < b0);
                (&self.audio[start_idx..ende_idx], true)
            } else {
                (&self.audio[..], false)
            };
            for c in clips {
                if index_aktiv && (c.ende < b0 || c.start > b1) {
                    continue;
                }
                audio_clip_rendern(c, zeit, s0, s1, l, r);
            }
        }
    }
}

#[inline]
fn audio_clip_rendern(c: &RtAudioClip, zeit: &Zeitachse, s0: i64, s1: i64, l: &mut [f32], r: &mut [f32]) {
    let Some(d) = c.daten.as_deref() else { return };
    let n_d = d.l.len().min(d.r.len());
    if n_d == 0 {
        return;
    }
    let cs = zeit.sample(c.start);
    let ce = zeit.sample(c.ende);
    let a = cs.max(s0);
    let b = ce.min(s1);
    if a >= b {
        return;
    }
    let ein = zeit.dauer(c.kopf, c.ein).max(0.0);
    let aus = zeit.dauer(c.fuss - c.aus, c.aus).max(0.0);
    // Blenden zählen ab Anfang und Ende des ganzen Clips (bei einem Stück: seine Grenzen)
    let ks = if c.kopf == c.start { cs } else { zeit.sample(c.kopf) };
    let fe = if c.fuss == c.ende { ce } else { zeit.sample(c.fuss) };
    // eigene Blenden gehen vor, sonst die kurze Kantenblende (Anfang auch bei Versatz).
    // Die eigene Blende folgt der Blendenkurve (OSY-88); der Exponent 1 (gerade)
    // liefert den Fortschritt unverändert, bitgleich wie zuvor.
    let (ein_s, ein_x) = if ein > 0.0 { (ein, c.ein_exp) } else { (c.kante, 1.0) };
    let (aus_s, aus_x) = if aus > 0.0 { (aus, c.aus_exp) } else { (c.kante, 1.0) };

    // Konstanter Innenbereich `[flat_a, flat_b)` ohne Ein-/Ausblende:
    // Einblende gilt für `(s - ks) < ein_s`, also inaktiv ab `ks + ceil(ein_s)`.
    let flat_a = if ein_s > 0.0 {
        if ein_s >= (b - ks) as f64 {
            b
        } else {
            a.max(ks.saturating_add(ein_s.ceil() as i64))
        }
    } else {
        a.max(ks)
    };
    // Ausblende gilt für `(fe - 1 - s) < aus_s`, also inaktiv für `s < fe - ceil(aus_s)`.
    let flat_b = if aus_s > 0.0 {
        if aus_s >= (fe - a) as f64 {
            a
        } else {
            b.min(fe.saturating_sub(aus_s.ceil() as i64))
        }
    } else {
        b
    };

    // Durchgang, in dem `a` liegt: Anfang (Sample, bei dem der Inhalt bei `versatz`
    // steht) und Ende. Ohne Loop ist der ganze Clip ein Durchgang ab `cs`.
    let mut k = if c.schleife > 0.0 { ((zeit.schlag(a) - c.schleife_anker) / c.schleife).floor() } else { 0.0 };
    let grenze = |k: f64| if c.schleife > 0.0 { zeit.sample(c.schleife_anker + k * c.schleife) } else if k == 0.0 { cs } else { i64::MAX };
    // Rundung an der Grenze ausgleichen (sample() und schlag() runden verschieden).
    // Monotonie-Wächter verhindert Endlosschleifen bei entarteten Schleifenlängen (L2).
    let mut schritte = 0u32;
    while grenze(k) > a && schritte < 1024 {
        let prev = grenze(k);
        k -= 1.0;
        if grenze(k) >= prev {
            break;
        }
        schritte += 1;
    }
    let mut schritte = 0u32;
    while grenze(k + 1.0) <= a && schritte < 1024 {
        let prev = grenze(k + 1.0);
        k += 1.0;
        if grenze(k + 1.0) <= prev {
            break;
        }
        schritte += 1;
    }
    let mut d_anfang = grenze(k);
    let mut d_ende = grenze(k + 1.0);
    let g_basis = c.pegel;
    let mut s = a;
    while s < b {
        let mut spruenge = 0u32;
        while s >= d_ende && spruenge < 64 {
            k += 1.0;
            let neu_ende = grenze(k + 1.0);
            d_anfang = d_ende;
            d_ende = neu_ende;
            spruenge += 1;
            if d_ende <= d_anfang {
                break;
            }
        }
        if s < d_anfang || s < ks {
            s += 1;
            continue;
        }
        let pass_ende = if d_ende > s { b.min(d_ende) } else { b };
        // Verzweigungsloser SIMD-vektorisierbarer Innenbereich ohne Blenden & Loop-Kanten
        if s >= flat_a && s < flat_b && d_ende > s {
            let seg_ende = pass_ende.min(flat_b);
            let mut cur = s;
            let mut fertig = false;
            while cur < seg_ende {
                let Some(mut idx) = c.versatz.checked_add((cur - d_anfang) as usize) else {
                    break;
                };
                if idx >= n_d {
                    if c.wiederholen {
                        idx %= n_d;
                    } else if c.schleife > 0.0 {
                        break;
                    } else {
                        fertig = true;
                        break;
                    }
                }
                let cnt = ((seg_ende - cur) as usize).min(n_d - idx);
                let o = (cur - s0) as usize;
                let sl = &d.l[idx..idx + cnt];
                let sr = &d.r[idx..idx + cnt];
                for (dst, &src) in l[o..o + cnt].iter_mut().zip(sl) {
                    *dst += src * g_basis;
                }
                for (dst, &src) in r[o..o + cnt].iter_mut().zip(sr) {
                    *dst += src * g_basis;
                }
                cur += cnt as i64;
            }
            if fertig {
                break;
            }
            s = seg_ende;
            continue;
        }
        // Randbereich (Ein-/Ausblende oder entartetes Loop-Ende)
        let rand_ende = if s < flat_a { pass_ende.min(flat_a) } else { pass_ende };
        let mut fertig = false;
        for cur in s..rand_ende {
            let t = (cur - ks) as usize;
            let Some(mut idx) = c.versatz.checked_add((cur - d_anfang) as usize) else {
                continue;
            };
            if idx >= n_d {
                if c.wiederholen {
                    idx %= n_d;
                } else if c.schleife > 0.0 {
                    continue; // Durchgang länger als das Sample: Rest still, nächster Durchgang spielt
                } else {
                    fertig = true;
                    break;
                }
            }
            let mut g = g_basis;
            if ein_s > 0.0 && (t as f64) < ein_s {
                g *= osynth_modell::blende_wert(t as f64 / ein_s, ein_x) as f32;
            }
            if aus_s > 0.0 {
                let rest = (fe - 1 - cur) as f64;
                if rest < aus_s {
                    g *= osynth_modell::blende_wert(rest / aus_s, aus_x) as f32;
                }
            }
            let o = (cur - s0) as usize;
            l[o] += d.l[idx] * g;
            r[o] += d.r[idx] * g;
        }
        if fertig {
            break;
        }
        s = rand_ende;
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct AktiveNote {
    pub kanal: u8,
    pub tonhoehe: u8,
    pub ende: f64,
    pub an_sample: i64,
}

/// Noten-Zustand einer Spur im Audio-Thread. Überlebt den Neuaufbau des Graphen.
pub(crate) struct MidiZustand {
    pub aktiv: Vec<AktiveNote>,
    /// Ereignisse des laufenden Blocks für das Instrument
    pub ev: Vec<Ev>,
    /// zuletzt gesendete Regler-Werte (OSY-24)
    pub regler: crate::regler::ReglerZustand,
    /// zuletzt per Step-Pan gesendeter Pan-Wert für Plugin-Instrumente (OSY-69)
    letzter_step_pan: i8,
}

#[inline]
pub(crate) fn midi_ev(offset: u32, status: u8, d1: u8, d2: u8) -> Ev {
    Ev { offset, kind: 0, status, d1, d2, flags: 0, param_id: 0, value: 0.0 }
}

impl MidiZustand {
    pub fn neu() -> Self {
        MidiZustand {
            aktiv: Vec::with_capacity(MAX_NOTEN_AKTIV),
            ev: Vec::with_capacity(MAX_EVENTS),
            regler: crate::regler::ReglerZustand::neu(),
            letzter_step_pan: 0,
        }
    }

    /// Noten im Stück `[s0, s0+len)` der Zeitachse; `off` = Lage des Stücks im Block.
    pub fn noten(&mut self, liste: &ClipListe, zeit: &Zeitachse, s0: i64, len: usize, off: usize) {
        let s1 = s0 + len as i64;
        let rand = 2.0 / zeit.spb_bei(s0);
        let b0 = zeit.schlag(s0) - rand;
        let b1 = zeit.schlag(s1) + rand;
        let erste = liste.noten.partition_point(|n| n.start < b0);
        for n in &liste.noten[erste..] {
            if n.start > b1 {
                break;
            }
            let s = zeit.sample(n.start);
            if s < s0 || s >= s1 {
                continue;
            }
            let o = (off as i64 + (s - s0)) as u32;
            if let Some(i) = self.aktiv.iter().position(|a| a.kanal == n.kanal && a.tonhoehe == n.tonhoehe) {
                if schieben(&mut self.ev, midi_ev(o, 0x80 | n.kanal, n.tonhoehe, 0)) {
                    self.aktiv.swap_remove(i);
                } else {
                    continue;
                }
            }
            // Platz für An und Aus lassen, sonst bliebe die Note hängen
            if self.aktiv.len() < self.aktiv.capacity() && self.ev.len() + 2 <= self.ev.capacity() {
                if !n.kit_mod && (n.pan != 0 || self.letzter_step_pan != 0) && self.ev.len() + 3 <= self.ev.capacity() {
                    let cc_pan = (64 + (n.pan as i32 * 63) / 100).clamp(0, 127) as u8;
                    self.ev.push(midi_ev(o, 0xB0 | n.kanal, 10, cc_pan));
                    self.letzter_step_pan = n.pan;
                }
                let mut ev = midi_ev(o, 0x90 | n.kanal, n.tonhoehe, n.anschlag);
                if n.kit_mod && (n.pan != 0 || n.halbtoene != 0) {
                    ev.flags |= osynth_ipc::EV_FLAG_STEP_MOD;
                    ev.param_id = pack_step_mod(n.pan, n.halbtoene);
                }
                self.ev.push(ev);
                self.aktiv.push(AktiveNote { kanal: n.kanal, tonhoehe: n.tonhoehe, ende: n.ende, an_sample: s });
            }
        }
        let mut i = 0;
        while i < self.aktiv.len() {
            let a = self.aktiv[i];
            let e = zeit.sample(a.ende).max(a.an_sample + 1);
            if e < s1 {
                let o = (off as i64 + (e - s0).max(0)) as u32;
                if !schieben(&mut self.ev, midi_ev(o, 0x80 | a.kanal, a.tonhoehe, 0)) {
                    break;
                }
                self.aktiv.swap_remove(i);
            } else {
                i += 1;
            }
        }
    }

    /// Alle klingenden Noten beenden (Stop, Springen, Loop-Sprung).
    /// Läuft der Ereignispuffer dabei voll, darf keine Note hängen bleiben: erst fliegen die
    /// Note-Ons dieses Blocks raus (sie würden sofort wieder beendet), reicht das nicht, ersetzt
    /// ein kanalweites „All Notes Off“ (CC 123) das letzte Ereignis. Ohne Reservierung.
    pub fn alle_aus(&mut self, off: u32) {
        let mut platz_geschaffen = false;
        while let Some(a) = self.aktiv.last().copied() {
            if schieben(&mut self.ev, midi_ev(off, 0x80 | a.kanal, a.tonhoehe, 0)) {
                self.aktiv.pop();
                continue;
            }
            if !platz_geschaffen {
                self.ev.retain(|e| !(e.kind == 0 && e.status & 0xF0 == 0x90 && e.d2 > 0));
                platz_geschaffen = true;
                continue;
            }
            // immer noch voll: ganzen Kanal beenden. Ersetzt wird das letzte Ereignis, das
            // selbst nichts beendet (kein Note-Off, kein CC 123), sonst hinge dessen Note.
            let beendet = |e: &Ev| e.kind == 0 && (e.status & 0xF0 == 0x80 || (e.status & 0xF0 == 0xB0 && e.d1 == 123));
            let Some(i) = self.ev.iter().rposition(|e| !beendet(e)) else {
                break; // nur noch Note-Offs im Puffer: mehr geht in diesem Block nicht
            };
            self.ev[i] = midi_ev(off, 0xB0 | a.kanal, 123, 0);
            self.aktiv.retain(|x| x.kanal != a.kanal);
        }
        // Haltepedale aus Clips lösen, sonst klängen die beendeten Noten weiter (OSY-24)
        self.regler.sprung(off, &mut self.ev);
    }

    /// Ereignisse nach Zeit ordnen; bei gleicher Zeit Parameter, dann Note-Off, dann der Rest.
    pub fn sortieren(&mut self) {
        sortieren(&mut self.ev);
    }
}

#[inline]
fn rang(e: &Ev) -> (u32, u8) {
    let p = if e.kind == 1 {
        0
    } else if e.status & 0xF0 == 0x80 || (e.status & 0xF0 == 0x90 && e.d2 == 0) {
        1
    } else if e.status & 0xF0 == 0x90 {
        3
    } else {
        2
    };
    (e.offset, p)
}

/// Einfügesortierung, stabil und ohne Reservierung (höchstens 256 Einträge).
pub(crate) fn sortieren(ev: &mut [Ev]) {
    for i in 1..ev.len() {
        let x = ev[i];
        let k = rang(&x);
        let mut j = i;
        while j > 0 && rang(&ev[j - 1]) > k {
            ev[j] = ev[j - 1];
            j -= 1;
        }
        ev[j] = x;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Prüfungsbefund 7: voller Ereignispuffer beim Stop lässt keine Note hängen.
    #[test]
    fn alle_aus_bei_vollem_puffer() {
        let mut m = MidiZustand::neu();
        for t in 0..60u8 {
            m.aktiv.push(AktiveNote { kanal: 0, tonhoehe: t, ende: 99.0, an_sample: 0 });
        }
        m.aktiv.insert(0, AktiveNote { kanal: 3, tonhoehe: 70, ende: 99.0, an_sample: 0 });
        m.aktiv.push(AktiveNote { kanal: 5, tonhoehe: 71, ende: 99.0, an_sample: 0 });
        // Puffer fast voll mit Parametern (lassen sich nicht verdrängen) und ein paar Note-Ons
        while m.ev.len() < m.ev.capacity() - 4 {
            m.ev.push(Ev { kind: 1, ..Default::default() });
        }
        for _ in 0..4 {
            m.ev.push(midi_ev(0, 0x90, 64, 100));
        }
        let vorher = m.ev.capacity();
        m.alle_aus(0);
        assert!(m.aktiv.is_empty(), "noch aktiv: {}", m.aktiv.len());
        assert_eq!(m.ev.capacity(), vorher, "keine Reservierung");
        // Jede Note ist beendet: einzeln oder über CC 123 ihres Kanals
        let cc123 = |k: u8| m.ev.iter().any(|e| e.kind == 0 && e.status == 0xB0 | k && e.d1 == 123);
        for t in 0..60u8 {
            let einzeln = m.ev.iter().any(|e| e.kind == 0 && e.status == 0x80 && e.d1 == t);
            assert!(einzeln || cc123(0), "Note {t} hängt");
        }
        assert!(m.ev.iter().any(|e| e.status == 0x83 && e.d1 == 70) || cc123(3), "Kanal 4 hängt");
        assert!(m.ev.iter().any(|e| e.status == 0x85 && e.d1 == 71) || cc123(5), "Kanal 6 hängt");
        assert!(!m.ev.iter().any(|e| e.status & 0xF0 == 0x90 && e.d2 > 0), "Note-Ons im selben Block müssen weg");
    }

    fn liste(noten: &[(f64, f64, u8)]) -> ClipListe {
        let mut l = ClipListe::default();
        for &(s, e, t) in noten {
            l.noten.push(RtNote { start: s, ende: e, tonhoehe: t, anschlag: 100, kanal: 0, pan: 0, halbtoene: 0, kit_mod: false });
        }
        l.noten.sort_by(|a, b| a.start.total_cmp(&b.start));
        l
    }

    /// Alle Ereignisse eines Laufs über `bloecke` Blöcke der Größe `n` sammeln (absolute Samples).
    fn lauf(l: &ClipListe, n: usize, bloecke: usize) -> Vec<(i64, u8, u8)> {
        let z = Zeitachse::neu(48000.0, 120.0);
        let mut m = MidiZustand::neu();
        let mut aus = Vec::new();
        for b in 0..bloecke {
            m.ev.clear();
            let s0 = (b * n) as i64;
            m.noten(l, &z, s0, n, 0);
            m.sortieren();
            for e in &m.ev {
                aus.push((s0 + e.offset as i64, e.status, e.d1));
            }
        }
        aus
    }

    #[test]
    fn noten_ueber_blockgrenzen_gleich() {
        // 24000 Samples pro Schlag
        let l = liste(&[(0.0, 0.5, 60), (0.5, 1.0, 62), (1.0 / 3.0, 0.4, 64)]);
        let a = lauf(&l, 64, 1000);
        let b = lauf(&l, 1000, 64);
        let c = lauf(&l, 37, 1800);
        assert_eq!(a, b);
        assert_eq!(&a[..], &c[..a.len()]);
        assert_eq!(
            a,
            vec![(0, 0x90, 60), (8000, 0x90, 64), (9600, 0x80, 64), (12000, 0x80, 60), (12000, 0x90, 62), (24000, 0x80, 62)]
        );
    }

    #[test]
    fn gleiche_note_neu_anschlagen() {
        let l = liste(&[(0.0, 1.0, 60), (0.5, 1.0, 60)]);
        let a = lauf(&l, 128, 400);
        assert_eq!(a, vec![(0, 0x90, 60), (12000, 0x80, 60), (12000, 0x90, 60), (24000, 0x80, 60)]);
    }

    // ----------------------------------------------------------------- Loop (OSY-11)

    fn midi_spur(position: f64, laenge: f64, schleife: Option<(f64, f64)>, noten: &[(f64, f64, u8)]) -> Spur {
        let mut p = osynth_modell::Projekt::neu("Loop", 120.0);
        let noten = noten.iter().map(|&(start, laenge, t)| osynth_modell::Note { tonhoehe: t, start, laenge, anschlag: 100, kanal: 0, stumm: false }).collect();
        let c = p.spur_hinzufuegen("M", osynth_modell::SpurArt::Midi).clip_hinzufuegen("L", position, laenge, ClipInhalt::Midi(osynth_modell::MidiClip { noten, ..Default::default() }));
        c.schleife = schleife.map(|(laenge, versatz)| osynth_modell::Schleife { laenge, versatz });
        p.spuren.remove(0)
    }

    fn rt(s: &Spur) -> Vec<(f64, f64, u8)> {
        ClipListe::aus_spur(s, &[], 120.0, 48000, &mut |_| None).noten.iter().map(|n| (n.start, n.ende, n.tonhoehe)).collect()
    }

    #[test]
    fn midi_loop_noten_an_richtiger_stelle() {
        // Clip ab Schlag 2, 7 Schläge lang, Durchgang 2 Schläge: Durchgänge bei 2, 4, 6 und 8 (halb)
        let noten = [(0.0, 0.5, 60), (1.5, 1.0, 62), (2.5, 0.5, 64)];
        let s = midi_spur(2.0, 7.0, Some((2.0, 0.0)), &noten);
        let mut v = rt(&s);
        v.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
        assert_eq!(
            v,
            vec![
                (2.0, 2.5, 60),
                (3.5, 4.0, 62), // ragt über den Durchgang hinaus: endet an der Loop-Grenze
                (4.0, 4.5, 60),
                (5.5, 6.0, 62),
                (6.0, 6.5, 60),
                (7.5, 8.0, 62),
                (8.0, 8.5, 60), // letzter Durchgang nur 1 Schlag: Note 62 (bei 1,5) fällt weg
            ],
            "Note 64 liegt hinter dem Inhalt (Durchgang 2 Schläge) und klingt nie"
        );
        // ohne Loop wie bisher: alles innerhalb der Cliplänge
        let s = midi_spur(2.0, 7.0, None, &noten);
        assert_eq!(rt(&s), vec![(2.0, 2.5, 60), (3.5, 4.5, 62), (4.5, 5.0, 64)]);
        // Clip beginnt mitten im Durchgang (nach Teilen): Inhalt bleibt an seiner Stelle
        let s = midi_spur(2.5, 3.5, Some((2.0, 0.5)), &noten);
        let mut v = rt(&s);
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert_eq!(v, vec![(3.5, 4.0, 62), (4.0, 4.5, 60), (5.5, 6.0, 62)]);
    }

    // ----------------------------------------------------------------- Muster (OSY-26)

    /// Ein Muster-Clip spielt wie ein MIDI-Clip mit Loop: jeder Durchgang eigene Noten, an der
    /// Grenze abgeschnitten, Versatz nach dem Teilen, stumme Zeilen fehlen; auf einer Spur mit
    /// Plugin-Instrument sind das die Noten für das Plugin.
    #[test]
    fn muster_clip_wird_zu_noten() {
        use osynth_modell::{Muster, Schleife, SpurArt};
        let mut p = osynth_modell::Projekt::neu("Muster", 120.0);
        p.spur_hinzufuegen("Bass", SpurArt::Midi);
        let mut m = Muster::neu("Bass 1");
        m.laenge = 8; // 2 Schläge
        let a = m.zeile_hinzufuegen("C1", 36, 0);
        let b = m.zeile_hinzufuegen("G1", 43, 0);
        m.zeile_mut(&a).unwrap().setzen(0, Some(100));
        m.zeile_mut(&a).unwrap().setzen(7, Some(90));
        m.zeile_mut(&b).unwrap().setzen(4, Some(80));
        let mid = m.id.clone();
        p.muster_setzen(m);
        // Clip ab Schlag 4, 5 Schläge: Durchgänge bei 4, 6 und 8 (halb)
        p.muster_clip_anlegen(0, &mid, 4.0, 5.0).unwrap();
        let rt = |p: &osynth_modell::Projekt| {
            let l = ClipListe::aus_spur(&p.spuren[0], &p.muster, 120.0, 48000, &mut |_| None);
            l.noten.iter().map(|n| (n.start, n.ende, n.tonhoehe, n.anschlag)).collect::<Vec<_>>()
        };
        assert_eq!(
            rt(&p),
            vec![
                (4.0, 4.25, 36, 100),
                (5.0, 5.25, 43, 80),
                (5.75, 6.0, 36, 90),
                (6.0, 6.25, 36, 100),
                (7.0, 7.25, 43, 80),
                (7.75, 8.0, 36, 90),
                (8.0, 8.25, 36, 100),
            ]
        );
        // dieselben Ereignisse bei jeder Blockgröße, gleich viele An wie Aus
        let l = ClipListe::aus_spur(&p.spuren[0], &p.muster, 120.0, 48000, &mut |_| None);
        let e = lauf(&l, 64, 4000);
        assert_eq!(e, lauf(&l, 1000, 256));
        assert_eq!(e.iter().filter(|x| x.1 == 0x90).count(), 7);
        assert_eq!(e.iter().filter(|x| x.1 == 0x80).count(), 7);
        // Step 7 endet genau an der Grenze, Step 0 beginnt dort: erst Aus, dann An im selben Sample
        let grenze: Vec<_> = e.iter().filter(|x| x.0 == 6 * 24000).collect();
        assert_eq!(grenze, vec![&(144000, 0x80, 36), &(144000, 0x90, 36)]);
        // Versatz (rechter Teil nach dem Teilen): beginnt mitten im Muster; das Feld im Clip darf
        // dabei eine veraltete Länge tragen, es gilt die Länge des Musters
        p.spuren[0].clips[0].schleife = Some(Schleife { laenge: 99.0, versatz: 1.0 });
        p.spuren[0].clips[0].laenge = 2.0;
        assert_eq!(rt(&p), vec![(4.0, 4.25, 43, 80), (4.75, 5.0, 36, 90), (5.0, 5.25, 36, 100)]);
        // stumme Zeile, stummer Clip, fehlendes Muster: keine Noten
        p.muster[0].zeilen[0].stumm = true;
        assert_eq!(rt(&p), vec![(4.0, 4.25, 43, 80)]);
        p.spuren[0].clips[0].stumm = true;
        assert!(rt(&p).is_empty());
        p.spuren[0].clips[0].stumm = false;
        p.muster.clear();
        assert!(rt(&p).is_empty());
    }

    #[test]
    fn midi_loop_grenze_mitten_im_block() {
        // Ganze Note über den Durchgang (2 Schläge = 48000 Samples): an jeder Grenze erst Aus,
        // dann An im selben Sample; am Ende ist alles aus. Unabhängig von der Blockgröße.
        let s = midi_spur(0.0, 7.0, Some((2.0, 0.0)), &[(0.0, 2.0, 60), (1.0, 5.0, 67)]);
        let l = ClipListe::aus_spur(&s, &[], 120.0, 48000, &mut |_| None);
        let a = lauf(&l, 64, 3000);
        for (n, b) in [(77usize, 2500usize), (1000, 192), (4096, 47)] {
            let x = lauf(&l, n, b);
            assert_eq!(&x[..a.len()], &a[..], "Blockgröße {n}");
        }
        assert_eq!(
            a,
            vec![
                (0, 0x90, 60),
                (24000, 0x90, 67),
                (48000, 0x80, 60),
                (48000, 0x80, 67), // 67 ragt über die Grenze: endet dort
                (48000, 0x90, 60),
                (72000, 0x90, 67),
                (96000, 0x80, 60),
                (96000, 0x80, 67),
                (96000, 0x90, 60),
                (120000, 0x90, 67),
                (144000, 0x80, 60),
                (144000, 0x80, 67),
                (144000, 0x90, 60),
                (168000, 0x80, 60), // Clipende bei Schlag 7
            ]
        );
        let an = a.iter().filter(|e| e.1 == 0x90).count();
        let aus = a.iter().filter(|e| e.1 == 0x80).count();
        assert_eq!(an, aus, "keine hängende Note");
    }

    #[test]
    fn stumme_einzelnoten_werden_uebersprungen() {
        let mut s = midi_spur(0.0, 4.0, None, &[(0.0, 1.0, 60), (1.0, 1.0, 64), (2.0, 1.0, 67)]);
        if let ClipInhalt::Midi(m) = &mut s.clips[0].inhalt {
            m.noten[1].stumm = true;
        }
        let l = ClipListe::aus_spur(&s, &[], 120.0, 48000, &mut |_| None);
        let toene: Vec<u8> = l.noten.iter().map(|n| n.tonhoehe).collect();
        assert_eq!(toene, vec![60, 67], "stummgeschaltete Note 64 wird nicht ausgespielt");

        // Auch mit Loop bleibt die stumme Note in allen Durchgängen stumm
        s.clips[0].schleife = Some(osynth_modell::Schleife { laenge: 4.0, versatz: 0.0 });
        s.clips[0].laenge = 8.0;
        let l2 = ClipListe::aus_spur(&s, &[], 120.0, 48000, &mut |_| None);
        let toene2: Vec<u8> = l2.noten.iter().map(|n| n.tonhoehe).collect();
        assert_eq!(toene2, vec![60, 67, 60, 67]);
    }

    #[test]
    fn ueber_index_gleich_linearer_suche() {
        let mut p = osynth_modell::Projekt::neu("XF", 120.0);
        let s = p.spur_hinzufuegen("A", osynth_modell::SpurArt::Audio);
        let sv = osynth_modell::SampleVerweis {
            datei: "x.wav".into(),
            inhalt: osynth_modell::Inhalt::von_bytes(b"x"),
            bytes: 1,
        };
        for i in 0..50usize {
            let mut a = osynth_modell::AudioClip::neu(sv.clone());
            a.ueber_anfang = 0.05;
            a.ueber_ende = 0.05;
            // Lücke bei i == 10 und stummer Clip bei i == 25
            let pos = if i >= 10 { i as f64 + 0.5 } else { i as f64 };
            let c = s.clip_hinzufuegen(&format!("C{i}"), pos, 1.0, ClipInhalt::Audio(a));
            if i == 25 {
                c.stumm = true;
            }
        }
        let idx = UeberIndex::neu(s);
        for c in &s.clips {
            let ClipInhalt::Audio(a) = &c.inhalt else { unreachable!() };
            let ref_grenzt = |schlag: f64, ende: bool| {
                s.clips.iter().any(|d| {
                    d.id != c.id
                        && !d.stumm
                        && matches!(d.inhalt, ClipInhalt::Audio(_))
                        && ((if ende { d.position } else { d.position + d.laenge }) - schlag).abs() < 1e-6
                })
            };
            let soll = (
                if ref_grenzt(c.position, false) { a.ueber_anfang } else { 0.0 },
                if ref_grenzt(c.position + c.laenge, true) { a.ueber_ende } else { 0.0 },
            );
            assert_eq!(idx.wunsch(c, a), soll, "clip {}", c.name);
        }
    }

    #[test]
    fn audio_rendern_lang_kurz_und_innenbereich_blockgroessen_invariant() {
        let daten = Arc::new(Gerendert {
            l: (0..4000).map(|i| ((i as f32) * 0.03).sin() * 0.4).collect(),
            r: (0..4000).map(|i| ((i as f32) * 0.05).cos() * 0.3).collect(),
            mono: false,
            zeitfaktor: 1.0,
            warp: None,
            band: None,
        });
        let mut liste = ClipListe::default();
        // 1 langer Clip (0..512) mit Wiederholen + Blenden
        liste.audio.push(RtAudioClip {
            start: 0.0,
            ende: 512.0,
            daten: Some(daten.clone()),
            versatz: 17,
            wiederholen: true,
            pegel: 0.5,
            ein: 0.05,
            aus: 0.05,
            ein_exp: 0.5,
            aus_exp: 2.0,
            kante: 96.0,
            schleife: 0.0,
            schleife_anker: 0.0,
            kopf: 0.0,
            fuss: 512.0,
        });
        // 100 kurze Clips (mit Loop und Blenden)
        for i in 0..100usize {
            let start = i as f64 * 5.0;
            liste.audio.push(RtAudioClip {
                start,
                ende: start + 2.0,
                daten: Some(daten.clone()),
                versatz: 3,
                wiederholen: false,
                pegel: 0.7,
                ein: 0.02,
                aus: 0.02,
                ein_exp: 1.0,
                aus_exp: 0.5,
                kante: 96.0,
                schleife: if i % 2 == 0 { 0.3 } else { 0.0 },
                schleife_anker: start,
                kopf: start,
                fuss: start + 2.0,
            });
        }
        liste.audio_index_bauen();
        assert_eq!(liste.lang_audio.len(), 1);
        assert_eq!(liste.audio.len(), 100);

        let zeit = Zeitachse::neu(48000.0, 120.0);
        // Rund um Schlag 480 (kurzer Clip 96 bei 480..482 + langer Clip 0..512) über alle Blockgrößen bitgleich
        let start_s = zeit.sample(479.95);
        let gesamt = 6000usize;
        let rendern_mit = |blk: usize| {
            let mut l = vec![0.0f32; gesamt];
            let mut r = vec![0.0f32; gesamt];
            let mut off = 0;
            while off < gesamt {
                let m = blk.min(gesamt - off);
                liste.audio_rendern(&zeit, start_s + off as i64, &mut l[off..off + m], &mut r[off..off + m]);
                off += m;
            }
            (l, r)
        };
        let (l1, r1) = rendern_mit(1);
        assert!(l1.iter().any(|x| x.abs() > 0.05));
        for blk in [13, 64, 256, 1024] {
            let (lb, rb) = rendern_mit(blk);
            assert_eq!(lb, l1, "L Blockgröße {blk}");
            assert_eq!(rb, r1, "R Blockgröße {blk}");
        }
    }
}
