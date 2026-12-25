//! MIDI-Regler (OSY-24): CC, Pitchbend und Kanal-Aftertouch aus Clips im Audio-Thread, und
//! das Einsammeln bei der Aufnahme.
//!
//! ## Wiedergabe
//! Die Steuerung übersetzt die Regler-Spuren aller Clips einer Spur in eine [`ReglerListe`]
//! (Teil der `ClipListe`). Der Audio-Thread fragt daraus für jeden Regler den **Sollwert an
//! einem Sample** ab ([`RtBahn::soll`]) und sendet nur, wenn er sich vom zuletzt gesendeten
//! Wert unterscheidet ([`ReglerZustand`]). Der Sollwert hängt allein von der Stelle im Song ab:
//!
//! * im Clip hinter seinem ersten Punkt: Linie zwischen den Punkten, bei Schaltern Stufen;
//! * davor und außerhalb aller Clips: der Ruhewert (`ReglerArt::ruhe`), bei Reglern ohne
//!   Ruhewert der Wert am Ende des Clips davor.
//!
//! Dadurch stimmt der Regler nach jedem Sprung von selbst (Logics „Chase“): Start mitten im
//! Clip, Springen, Cycle-Sprung, Loop-Grenze und Clip-Ende brauchen keinen Sonderfall. Beim
//! Stop gehen Regler mit Ruhewert dorthin zurück ([`ReglerZustand::ruhe`]). Haltepedale werden
//! bei jedem Sprung kurz gelöst ([`ReglerZustand::sprung`]), sonst klängen Noten von vor dem
//! Sprung weiter.
//!
//! Zeitgenau: Punkte und Clip-Grenzen fallen auf ihr Sample der Zeitachse. Linien werden auf
//! einem festen Raster von [`RASTER`] Samples der Zeitachse abgetastet, unabhängig von der
//! Blockgröße; Wiedergabe und Export senden also dieselben Ereignisse.
//!
//! Alles im Audio-Thread ist frei von Reservierung: Die Liste wird nur gelesen, der Zustand
//! hat eine feste Größe, der Ereignispuffer wird nie vergrößert.
//!
//! ## Aufnahme
//! [`ReglerTake`] sammelt in der Steuerung die Regler-Ereignisse, die der Kern während der
//! Aufnahme meldet, und macht daraus am Ende Regler-Spuren für den neuen Clip.
use crate::clips::{ClipListe, MidiZustand, midi_ev};
use crate::gemeinsam::{quelle_passt, schieben};
use crate::zeit::Zeitachse;
use osynth_ipc::Ev;
use osynth_modell::{ClipInhalt, ReglerArt, ReglerPunkt, ReglerSpur, Spur};

/// Abstand der Zwischenwerte einer Linie in Samples der Zeitachse (1,3 ms bei 48 kHz).
pub(crate) const RASTER: i64 = 64;
/// So viele Plätze im Ereignispuffer bleiben für Noten frei; Regler-Zwischenwerte, die nicht
/// mehr passen, fallen weg (der nächste Wert holt es nach).
pub(crate) const RESERVE: usize = 96;
/// So viele Regler je Spur verfolgt der Audio-Thread.
pub(crate) const MAX_BAHNEN: usize = 64;
/// Wie weit rückwärts der Audio-Thread nach einem deckenden bzw. vorangehenden Clip sucht.
const SUCHE: usize = 64;

/// Ein Stück eines Clips ohne Sprung im Inhalt (ein Durchgang) für einen Regler.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RtStueck {
    /// Anfang und Ende in Schlägen, absolut
    pub von: f64,
    pub bis: f64,
    /// absoluter Schlag, an dem die Inhaltszeit 0 liegt (kann vor `von` liegen)
    pub null: f64,
    /// Punkte des Clips in `ReglerListe::punkte`
    pub erster: u32,
    pub anzahl: u32,
}

/// Ein Regler auf einem Kanal über alle Clips der Spur.
#[derive(Debug, PartialEq)]
pub(crate) struct RtBahn {
    pub art: ReglerArt,
    pub kanal: u8,
    /// nach `von` sortiert
    pub stuecke: Vec<RtStueck>,
}

/// Alle Regler einer Spur, fertig für den Audio-Thread.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct ReglerListe {
    pub bahnen: Vec<RtBahn>,
    /// Punkte aller Clips (Zeit = Inhaltszeit des Clips in Schlägen), je Clip und Regler am Stück
    pub punkte: Vec<ReglerPunkt>,
}

impl ReglerListe {
    /// Regler aller MIDI-Clips einer Spur übersetzen (stumme Clips tragen nichts bei).
    pub fn aus_spur(spur: &Spur) -> ReglerListe {
        let mut liste = ReglerListe::default();
        for c in &spur.clips {
            if c.stumm || !(c.laenge > 0.0) || !c.position.is_finite() {
                continue;
            }
            let ClipInhalt::Midi(m) = &c.inhalt else { continue };
            for r in &m.regler {
                let mut punkte: Vec<ReglerPunkt> = r.punkte.iter().filter(|p| p.zeit.is_finite()).map(|p| ReglerPunkt { zeit: p.zeit, wert: p.wert.min(r.art.max()) }).collect();
                if punkte.is_empty() {
                    continue;
                }
                punkte.sort_by(|a, b| a.zeit.total_cmp(&b.zeit));
                let erster = liste.punkte.len() as u32;
                let anzahl = punkte.len() as u32;
                liste.punkte.extend(punkte);
                let kanal = r.kanal & 0x0F;
                let i = match liste.bahnen.iter().position(|b| b.art == r.art && b.kanal == kanal) {
                    Some(i) => i,
                    None => {
                        liste.bahnen.push(RtBahn { art: r.art, kanal, stuecke: Vec::new() });
                        liste.bahnen.len() - 1
                    }
                };
                for ab in c.abschnitte() {
                    liste.bahnen[i].stuecke.push(RtStueck {
                        von: c.position + ab.anfang,
                        bis: c.position + ab.ende,
                        null: c.position + ab.anfang - ab.inhalt,
                        erster,
                        anzahl,
                    });
                }
            }
        }
        liste.bahnen.sort_by(|a, b| (a.kanal, a.art).cmp(&(b.kanal, b.art)));
        for b in &mut liste.bahnen {
            b.stuecke.sort_by(|x, y| x.von.total_cmp(&y.von));
        }
        liste
    }

    pub fn leer(&self) -> bool {
        self.bahnen.is_empty()
    }
}

/// Anzahl Stücke mit `zeit.sample(st.von) <= s`: binäre Suche im Schlagraum + exakte
/// Randprüfung, damit `zeit.sample()` nicht in jedem Vergleich der binären Suche läuft.
#[inline]
fn stuecke_gueltig(stuecke: &[RtStueck], zeit: &Zeitachse, s: i64, bs: f64) -> usize {
    let mut i = stuecke.partition_point(|st| st.von <= bs);
    while i < stuecke.len() && zeit.sample(stuecke[i].von) <= s {
        i += 1;
    }
    while i > 0 && zeit.sample(stuecke[i - 1].von) > s {
        i -= 1;
    }
    i
}

#[inline]
fn stuecke_gueltig_mit_hint(stuecke: &[RtStueck], zeit: &Zeitachse, s: i64, bs: f64, hint: &mut u32) -> (usize, i64) {
    let n = stuecke.len();
    let mut h = (*hint as usize).min(n);
    if h == 0 || zeit.sample(stuecke[h - 1].von) <= s {
        for _ in 0..4 {
            let von_s = if h < n { zeit.sample(stuecke[h].von) } else { i64::MAX };
            if s < von_s {
                *hint = h as u32;
                return (h, von_s);
            }
            h += 1;
        }
    }
    let i = stuecke_gueltig(stuecke, zeit, s, bs);
    *hint = i as u32;
    let von_s = if i < n { zeit.sample(stuecke[i].von) } else { i64::MAX };
    (i, von_s)
}

/// Anzahl Punkte mit `zeit.sample(null + p.zeit) <= s`: binäre Suche im Schlagraum + exakte Randprüfung.
#[inline]
fn punkte_gueltig(pk: &[ReglerPunkt], null: f64, zeit: &Zeitachse, s: i64, bs: f64) -> usize {
    let rel = bs - null;
    let mut i = pk.partition_point(|p| p.zeit <= rel);
    while i < pk.len() && zeit.sample(null + pk[i].zeit) <= s {
        i += 1;
    }
    while i > 0 && zeit.sample(null + pk[i - 1].zeit) > s {
        i -= 1;
    }
    i
}

#[inline]
fn punkte_gueltig_mit_hint(pk: &[ReglerPunkt], null: f64, zeit: &Zeitachse, s: i64, bs: f64, hint: &mut u32) -> (usize, i64, i64) {
    let n = pk.len();
    let mut h = (*hint as usize).min(n);
    let mut a_s = if h > 0 { zeit.sample(null + pk[h - 1].zeit) } else { i64::MIN };
    if a_s <= s {
        for _ in 0..5 {
            let b_s = if h < n { zeit.sample(null + pk[h].zeit) } else { i64::MAX };
            if s < b_s {
                *hint = h as u32;
                return (h, a_s, b_s);
            }
            a_s = b_s;
            h += 1;
        }
    }
    let i = punkte_gueltig(pk, null, zeit, s, bs);
    *hint = i as u32;
    let a_s = if i > 0 { zeit.sample(null + pk[i - 1].zeit) } else { i64::MIN };
    let b_s = if i < n { zeit.sample(null + pk[i].zeit) } else { i64::MAX };
    (i, a_s, b_s)
}

impl RtStueck {
    #[inline]
    fn punkte<'a>(&self, alle: &'a [ReglerPunkt]) -> &'a [ReglerPunkt] {
        &alle[self.erster as usize..(self.erster + self.anzahl) as usize]
    }

    /// Zahl der Punkte, die am Sample `s` schon gelten (Sample des Punkts ≤ `s`).
    #[inline]
    fn gueltig(&self, alle: &[ReglerPunkt], zeit: &Zeitachse, s: i64, bs: f64) -> usize {
        punkte_gueltig(self.punkte(alle), self.null, zeit, s, bs)
    }

    /// Wert im Stück am Sample `s`; `None` vor dem ersten Punkt.
    fn wert_bei_schlag(&self, art: ReglerArt, alle: &[ReglerPunkt], zeit: &Zeitachse, s: i64, bs: f64) -> Option<u16> {
        let pk = self.punkte(alle);
        let j = self.gueltig(alle, zeit, s, bs);
        let a = *pk.get(j.checked_sub(1)?)?;
        if let Some(b) = pk.get(j)
            && !art.schalter()
            && b.zeit > a.zeit
            && b.wert != a.wert
        {
            // Linie: Wert am letzten Rasterpunkt (frühestens am Punkt selbst). So hängt er nicht
            // davon ab, wo ein Block beginnt.
            let sg = (s.div_euclid(RASTER) * RASTER).max(zeit.sample(self.null + a.zeit));
            let f = ((zeit.schlag(sg) - (self.null + a.zeit)) / (b.zeit - a.zeit)).clamp(0.0, 1.0);
            return Some((a.wert as f64 + (b.wert as f64 - a.wert as f64) * f).round() as u16);
        }
        Some(a.wert)
    }
}

impl RtBahn {
    /// Index des Stücks, das `s` deckt: das zuletzt beginnende mit `von ≤ s < bis`.
    #[inline]
    fn deckend_ab(&self, i: usize, zeit: &Zeitachse, s: i64) -> Option<usize> {
        (i.saturating_sub(SUCHE)..i).rev().find(|&j| s < zeit.sample(self.stuecke[j].bis))
    }

    /// Sollwert, wenn `s` nicht im Wertbereich eines deckenden Stücks liegt (Ruhewert oder
    /// Ende des letzten Stücks davor).
    fn soll_ausserhalb(&self, punkte: &[ReglerPunkt], zeit: &Zeitachse, s: i64, deckend: Option<usize>, next_stueck: usize) -> Option<u16> {
        if let Some(r) = self.art.ruhe() {
            return Some(r);
        }
        let ab = deckend.unwrap_or(next_stueck);
        (ab.saturating_sub(SUCHE)..ab).rev().find_map(|j| {
            let st = &self.stuecke[j];
            let ende = zeit.sample(st.bis).min(s + 1) - 1;
            st.wert_bei_schlag(self.art, punkte, zeit, ende, zeit.schlag(ende))
        })
    }

    /// Sollwert am Sample `s` der Zeitachse. `None` = nichts festgelegt (Regler ohne Ruhewert
    /// vor seinem allerersten Punkt): Es bleibt, was das Instrument gerade hat.
    #[allow(dead_code)] // Tests
    pub fn soll(&self, punkte: &[ReglerPunkt], zeit: &Zeitachse, s: i64) -> Option<u16> {
        let bs = zeit.schlag(s);
        let i = stuecke_gueltig(&self.stuecke, zeit, s, bs);
        let d = self.deckend_ab(i, zeit, s);
        if let Some(w) = d.and_then(|j| self.stuecke[j].wert_bei_schlag(self.art, punkte, zeit, s, bs)) {
            return Some(w);
        }
        self.soll_ausserhalb(punkte, zeit, s, d, i)
    }

    /// Nächstes Sample hinter `s`, an dem sich der Sollwert ändern kann: ein Punkt, eine
    /// Clip-Grenze oder das Raster einer Linie. `i64::MAX` = nie mehr.
    #[allow(dead_code)] // Tests
    pub fn naechstes(&self, punkte: &[ReglerPunkt], zeit: &Zeitachse, s: i64) -> i64 {
        let bs = zeit.schlag(s);
        let mut n = i64::MAX;
        let i = stuecke_gueltig(&self.stuecke, zeit, s, bs);
        if let Some(st) = self.stuecke.get(i) {
            n = n.min(zeit.sample(st.von));
        }
        if let Some(j) = self.deckend_ab(i, zeit, s) {
            let st = &self.stuecke[j];
            n = n.min(zeit.sample(st.bis));
            let pk = st.punkte(punkte);
            let g = st.gueltig(punkte, zeit, s, bs);
            if let Some(b) = pk.get(g) {
                n = n.min(zeit.sample(st.null + b.zeit));
                if g > 0 && !self.art.schalter() && pk[g - 1].wert != b.wert {
                    n = n.min((s.div_euclid(RASTER) + 1) * RASTER);
                }
            }
        }
        n
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Gesendet {
    art: ReglerArt,
    kanal: u8,
    wert: u16,
    /// Haltepedal wurde gerade wegen eines Sprungs gelöst: Ein erneutes „an“ kommt ein Sample
    /// später, damit das Instrument das Lösen sicher sieht.
    geloest: bool,
    /// Monotone Such-Hinweise in `RtBahn::stuecke` und `RtStueck::punkte` (werden stets geprüft)
    hint_stueck: u32,
    hint_punkt: u32,
}

/// Was die Clip-Wiedergabe einer Spur zuletzt an Regler-Werten gesendet hat. Überlebt den
/// Neuaufbau des Graphen (Teil von `MidiZustand`).
pub(crate) struct ReglerZustand {
    gesendet: Vec<Gesendet>,
}

impl ReglerZustand {
    pub fn neu() -> Self {
        ReglerZustand { gesendet: Vec::with_capacity(MAX_BAHNEN) }
    }

    /// Nichts verfolgt (noch nie etwas gesendet)?
    pub fn leer(&self) -> bool {
        self.gesendet.is_empty()
    }

    fn eintrag(&mut self, art: ReglerArt, kanal: u8) -> Option<usize> {
        if let Some(i) = self.gesendet.iter().position(|g| g.art == art && g.kanal == kanal) {
            return Some(i);
        }
        // Platz schaffen: ein Regler, der wieder in Ruhe ist, muss nicht verfolgt werden
        if self.gesendet.len() == self.gesendet.capacity()
            && let Some(i) = self.gesendet.iter().position(|g| g.art.ruhe() == Some(g.wert))
        {
            self.gesendet.swap_remove(i);
        }
        // Startwert: der Ruhewert (das Instrument steht dort); ohne Ruhewert unbekannt, dann
        // wird der erste Sollwert in jedem Fall gesendet
        let start = Gesendet { art, kanal, wert: art.ruhe().unwrap_or(u16::MAX), geloest: false, hint_stueck: 0, hint_punkt: 0 };
        schieben(&mut self.gesendet, start).then(|| self.gesendet.len() - 1)
    }

    /// Regler im Stück `[s0, s0+len)` der Zeitachse; `off` = Lage des Stücks im Block.
    pub fn stueck(&mut self, liste: &ReglerListe, zeit: &Zeitachse, s0: i64, len: usize, off: usize, ev: &mut Vec<Ev>) {
        let s1 = s0 + len as i64;
        // Alle Rasterschläge dieses Blocks einmal je Spur berechnen (geteilt über alle Bahnen;
        // spart `zeit.schlag()` + `exp_m1()` bei Tempo-Rampen).
        let r0 = s0.div_euclid(RASTER) * RASTER;
        let r_count = if len > 0 {
            (((s1 - 1).div_euclid(RASTER) - s0.div_euclid(RASTER)) as usize + 1).min(17)
        } else {
            0
        };
        let mut raster_b = [0.0f64; 17];
        for (rk, slot) in raster_b[..r_count].iter_mut().enumerate() {
            *slot = zeit.schlag(r0 + rk as i64 * RASTER);
        }
        let b_s0 = if s0 == r0 && r_count > 0 { raster_b[0] } else { zeit.schlag(s0) };

        for b in &liste.bahnen {
            let Some(i) = self.eintrag(b.art, b.kanal) else { continue };
            let mut s = s0;
            while s < s1 {
                let bs = if s == s0 {
                    b_s0
                } else if s >= r0 && (s - r0) % RASTER == 0 {
                    let rk = ((s - r0) / RASTER) as usize;
                    if rk < r_count { raster_b[rk] } else { zeit.schlag(s) }
                } else {
                    zeit.schlag(s)
                };
                let (next_stueck, next_von_s) = stuecke_gueltig_mit_hint(&b.stuecke, zeit, s, bs, &mut self.gesendet[i].hint_stueck);
                let Some(j) = b.deckend_ab(next_stueck, zeit, s) else {
                    if let Some(w) = b.soll_ausserhalb(&liste.punkte, zeit, s, None, next_stueck) {
                        let g = &mut self.gesendet[i];
                        if w != g.wert {
                            let spaeter = (g.geloest && s + 1 < s1) as i64;
                            let o = (off as i64 + (s - s0) + spaeter) as u32;
                            if senden(ev, b.art, b.kanal, w, o, RESERVE) {
                                g.wert = w;
                            }
                        }
                        g.geloest = false;
                    }
                    s = next_von_s;
                    continue;
                };
                let st = &b.stuecke[j];
                let st_bis_s = zeit.sample(st.bis);
                let pk = st.punkte(&liste.punkte);
                let (mut p_idx, mut a_sample, mut b_sample) =
                    punkte_gueltig_mit_hint(pk, st.null, zeit, s, bs, &mut self.gesendet[i].hint_punkt);
                let inner_ende = s1.min(st_bis_s).min(next_von_s);
                let schalter = b.art.schalter();
                while s < inner_ende {
                    while p_idx < pk.len() && b_sample <= s {
                        a_sample = b_sample;
                        p_idx += 1;
                        b_sample = if p_idx < pk.len() { zeit.sample(st.null + pk[p_idx].zeit) } else { i64::MAX };
                    }
                    let w_opt = if p_idx > 0 {
                        let a = pk[p_idx - 1];
                        if let Some(&b_pt) = pk.get(p_idx)
                            && !schalter
                            && b_pt.zeit > a.zeit
                            && b_pt.wert != a.wert
                        {
                            let sg = (s.div_euclid(RASTER) * RASTER).max(a_sample);
                            let b_sg = if sg >= r0 && (sg - r0) % RASTER == 0 {
                                let rk = ((sg - r0) / RASTER) as usize;
                                if rk < r_count { raster_b[rk] } else { zeit.schlag(sg) }
                            } else {
                                zeit.schlag(sg)
                            };
                            let f = ((b_sg - (st.null + a.zeit)) / (b_pt.zeit - a.zeit)).clamp(0.0, 1.0);
                            Some((a.wert as f64 + (b_pt.wert as f64 - a.wert as f64) * f).round() as u16)
                        } else {
                            Some(a.wert)
                        }
                    } else {
                        b.soll_ausserhalb(&liste.punkte, zeit, s, Some(j), next_stueck)
                    };
                    if let Some(w) = w_opt {
                        let g = &mut self.gesendet[i];
                        if w != g.wert {
                            let spaeter = (g.geloest && s + 1 < s1) as i64;
                            let o = (off as i64 + (s - s0) + spaeter) as u32;
                            if senden(ev, b.art, b.kanal, w, o, RESERVE) {
                                g.wert = w;
                            }
                        }
                        g.geloest = false;
                    }
                    let mut next_s = inner_ende;
                    if p_idx < pk.len() {
                        next_s = next_s.min(b_sample);
                        if p_idx > 0 && !schalter && pk[p_idx - 1].wert != pk[p_idx].wert {
                            next_s = next_s.min((s.div_euclid(RASTER) + 1) * RASTER);
                        }
                    }
                    s = next_s;
                }
                self.gesendet[i].hint_punkt = p_idx as u32;
            }
        }
        // Regler, die es in den Clips nicht mehr gibt (Clip gelöscht, stumm, Regler geleert)
        for g in self.gesendet.iter_mut() {
            g.geloest = false;
            if let Some(r) = g.art.ruhe()
                && g.wert != r
                && !liste.bahnen.iter().any(|b| b.art == g.art && b.kanal == g.kanal)
                && senden(ev, g.art, g.kanal, r, off as u32, RESERVE)
            {
                g.wert = r;
            }
        }
    }

    /// Stillstand: alle Regler mit Ruhewert dorthin zurück (Pitchbend Mitte, Modulation und
    /// Pedale 0 …). Billig, wenn schon alles in Ruhe ist.
    pub fn ruhe(&mut self, ev: &mut Vec<Ev>) {
        for g in self.gesendet.iter_mut() {
            g.geloest = false;
            if let Some(r) = g.art.ruhe()
                && g.wert != r
                && senden(ev, g.art, g.kanal, r, 0, 8)
            {
                g.wert = r;
            }
        }
    }

    /// Sprung in der Wiedergabe (Stop, Springen, Cycle-Sprung) am Offset `off`: Haltepedale
    /// lösen, damit Noten von vor dem Sprung enden. Steht das Pedal am Ziel wieder auf „an“,
    /// sendet das nächste Stück es neu.
    pub fn sprung(&mut self, off: u32, ev: &mut Vec<Ev>) {
        for g in self.gesendet.iter_mut() {
            if g.art.haltepedal() && g.wert >= 64 && senden(ev, g.art, g.kanal, 0, off, 8) {
                g.wert = 0;
                g.geloest = true;
            }
        }
    }
}

#[inline]
fn senden(ev: &mut Vec<Ev>, art: ReglerArt, kanal: u8, wert: u16, offset: u32, reserve: usize) -> bool {
    if ev.len() + reserve >= ev.capacity() {
        return false;
    }
    let [st, d1, d2] = art.midi(kanal, wert);
    ev.push(midi_ev(offset, st, d1, d2));
    true
}

/// Kern: Regler einer Spur für ein Stück des Blocks (nach den Noten aufrufen).
#[inline]
pub(crate) fn stueck(midi: &mut MidiZustand, clips: &ClipListe, zeit: &Zeitachse, s0: i64, len: usize, off: usize) {
    if !clips.regler.leer() || !midi.regler.leer() {
        midi.regler.stueck(&clips.regler, zeit, s0, len, off, &mut midi.ev);
    }
}

// ---------------------------------------------------------------------------------------
// Aufnahme
// ---------------------------------------------------------------------------------------

/// Stetige Regler: Liegen zwei aufgenommene Werte weiter auseinander als das (Schläge), stand
/// der Regler dazwischen still. Dann bekommt die Spur kurz vor dem zweiten einen Haltepunkt,
/// damit aus dem Sprung keine lange Linie wird.
pub(crate) const HALTE_LUECKE: f64 = 0.125;
/// Abstand des Haltepunkts vor dem nächsten Wert in Schlägen.
pub(crate) const HALTE_VOR: f64 = 1.0 / 960.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct TakeEreignis {
    durchgang: u32,
    quelle: u8,
    kanal: u8,
    art: ReglerArt,
    schlag: f64,
    wert: u16,
}

/// Regler-Ereignisse einer laufenden MIDI-Aufnahme (Steuerung, nicht Audio-Thread).
#[derive(Debug, Default)]
pub(crate) struct ReglerTake {
    ereignisse: Vec<TakeEreignis>,
    durchgang: u32,
}

impl ReglerTake {
    /// Ein MIDI-Ereignis vom Eingang; Noten und anderes werden übergangen.
    pub fn midi_ein(&mut self, schlag: f64, daten: [u8; 3], quelle: u8) {
        if let Some((art, kanal, wert)) = ReglerArt::aus_midi(daten)
            && schlag.is_finite()
        {
            self.ereignisse.push(TakeEreignis { durchgang: self.durchgang, quelle, kanal, art, schlag, wert });
        }
    }

    /// Cycle-Aufnahme: Der nächste Durchgang beginnt.
    pub fn naechster_durchgang(&mut self) {
        self.durchgang += 1;
    }

    pub fn leer(&self) -> bool {
        self.ereignisse.is_empty()
    }

    /// Frühestes Ereignis in Schlägen.
    pub fn anfang(&self) -> Option<f64> {
        self.ereignisse.iter().map(|e| e.schlag).min_by(f64::total_cmp)
    }

    /// Regler-Spuren für eine Spur mit Kanal- und Port-Filter (wie bei den Noten), Zeiten
    /// relativ zu `position`.
    ///
    /// Cycle (Entscheidung 12, Zusammenführen): Durchgänge werden vereinigt. Bewegt ein späterer
    /// Durchgang denselben Regler, ersetzt er die älteren Werte in dem Bereich, den er überstreicht
    /// (zwei übereinandergelegte Radbewegungen ergäben ein Zickzack).
    pub fn spuren(&self, kanal_filter: u8, port_filter: u32, position: f64) -> Vec<ReglerSpur> {
        let mut aus: Vec<ReglerSpur> = Vec::new();
        let passt = |e: &&TakeEreignis| (kanal_filter == 0 || e.kanal + 1 == kanal_filter) && quelle_passt(port_filter, e.quelle);
        let mut bahnen: Vec<(u8, ReglerArt)> = self.ereignisse.iter().filter(passt).map(|e| (e.kanal, e.art)).collect();
        bahnen.sort();
        bahnen.dedup();
        for (kanal, art) in bahnen {
            let mut gesammelt: Vec<(f64, u16)> = Vec::new();
            for d in 0..=self.durchgang {
                let neu: Vec<(f64, u16)> =
                    self.ereignisse.iter().filter(passt).filter(|e| e.durchgang == d && e.kanal == kanal && e.art == art).map(|e| (e.schlag, e.wert)).collect();
                if neu.is_empty() {
                    continue;
                }
                let a = neu.iter().map(|x| x.0).fold(f64::MAX, f64::min);
                let e = neu.iter().map(|x| x.0).fold(f64::MIN, f64::max);
                gesammelt.retain(|x| x.0 < a || x.0 > e);
                gesammelt.extend(neu);
                gesammelt.sort_by(|x, y| x.0.total_cmp(&y.0));
            }
            let mut punkte: Vec<ReglerPunkt> = Vec::with_capacity(gesammelt.len());
            for (schlag, wert) in gesammelt {
                let zeit = (schlag - position).max(0.0);
                if let Some(vor) = punkte.last().copied()
                    && !art.schalter()
                    && vor.wert != wert
                    && zeit - vor.zeit > HALTE_LUECKE
                {
                    punkte.push(ReglerPunkt { zeit: zeit - HALTE_VOR, wert: vor.wert });
                }
                punkte.push(ReglerPunkt { zeit, wert });
            }
            aus.push(ReglerSpur { art, kanal, punkte });
        }
        aus
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use osynth_modell::{MidiClip, Projekt, Schleife, SpurArt};

    const SPB: i64 = 24000; // 48 kHz, 120 BPM

    fn bahn(art: ReglerArt, punkte: &[(f64, u16)]) -> ReglerSpur {
        ReglerSpur { art, kanal: 0, punkte: punkte.iter().map(|&(zeit, wert)| ReglerPunkt { zeit, wert }).collect() }
    }

    fn spur(clips: &[(f64, f64, Option<(f64, f64)>, Vec<ReglerSpur>)]) -> Spur {
        let mut p = Projekt::neu("R", 120.0);
        let s = p.spur_hinzufuegen("M", SpurArt::Midi);
        for (position, laenge, schleife, regler) in clips {
            let c = s.clip_hinzufuegen("C", *position, *laenge, ClipInhalt::Midi(MidiClip { noten: Vec::new(), regler: regler.clone(), ..Default::default() }));
            c.schleife = schleife.map(|(laenge, versatz)| Schleife { laenge, versatz });
        }
        p.spuren.remove(0)
    }

    /// Lauf ab Sample `von` über `bloecke` Blöcke der Größe `n`: (Sample, Status, d1, d2).
    fn lauf_ab(l: &ReglerListe, z: &mut ReglerZustand, von: i64, n: usize, bloecke: usize) -> Vec<(i64, u8, u8, u8)> {
        let zeit = Zeitachse::neu(48000.0, 120.0);
        let mut ev: Vec<Ev> = Vec::with_capacity(osynth_ipc::MAX_EVENTS);
        let mut aus = Vec::new();
        for b in 0..bloecke {
            ev.clear();
            let s0 = von + (b * n) as i64;
            z.stueck(l, &zeit, s0, n, 0, &mut ev);
            crate::clips::sortieren(&mut ev);
            aus.extend(ev.iter().map(|e| (s0 + e.offset as i64, e.status, e.d1, e.d2)));
        }
        aus
    }

    fn lauf(l: &ReglerListe, n: usize, bloecke: usize) -> Vec<(i64, u8, u8, u8)> {
        lauf_ab(l, &mut ReglerZustand::neu(), 0, n, bloecke)
    }

    fn pb(w: u16) -> (u8, u8, u8) {
        let [s, a, b] = ReglerArt::Pitchbend.midi(0, w);
        (s, a, b)
    }

    #[test]
    fn schalter_auf_dem_sample_und_ruhe_am_clipende() {
        // Clip ab Schlag 1, 2 Schläge lang: Pedal an bei 0,5 (Schlag 1,5), aus bei 1,25
        let s = spur(&[(1.0, 2.0, None, vec![bahn(ReglerArt::SUSTAIN, &[(0.5, 127), (1.25, 0), (1.75, 127)])])]);
        let l = ReglerListe::aus_spur(&s);
        let a = lauf(&l, 64, 2000);
        assert_eq!(
            a,
            vec![
                (SPB * 3 / 2, 0xB0, 64, 127),
                (SPB * 9 / 4, 0xB0, 64, 0),
                (SPB * 11 / 4, 0xB0, 64, 127),
                (SPB * 3, 0xB0, 64, 0), // Clip-Ende: Pedal hängt nicht
            ]
        );
        for (n, b) in [(1000usize, 128usize), (4096, 32), (37, 3500)] {
            assert_eq!(lauf(&l, n, b), a, "Blockgröße {n}");
        }
    }

    #[test]
    fn linie_auf_festem_raster_unabhaengig_vom_block() {
        // Pitchbend von der Mitte auf ganz oben über einen Schlag, dann halten
        let s = spur(&[(0.0, 4.0, None, vec![bahn(ReglerArt::Pitchbend, &[(0.0, 8192), (1.0, 16383)])])]);
        let l = ReglerListe::aus_spur(&s);
        let a = lauf(&l, 64, 800);
        // Raster 64 Samples: 24000 / 64 = 375 Schritte
        assert_eq!(a.len(), 375, "ein Wert je Rasterschritt, der erste (Mitte) ist schon der Ruhewert");
        assert!(a.windows(2).all(|w| w[1].0 - w[0].0 == RASTER), "alle {RASTER} Samples");
        assert_eq!(a[0].0, RASTER);
        assert_eq!(a.last().unwrap().0, SPB);
        assert_eq!((a.last().unwrap().1, a.last().unwrap().2, a.last().unwrap().3), pb(16383));
        // streng steigend, in der Mitte der Linie die Mitte des Werts
        let wert = |e: &(i64, u8, u8, u8)| ((e.3 as u16) << 7) | e.2 as u16;
        assert!(a.windows(2).all(|w| wert(&w[1]) > wert(&w[0])));
        let mitte = a.iter().find(|e| e.0 == SPB / 2 + 32).map(wert).unwrap();
        assert!((mitte as i32 - 12293).abs() <= 6, "{mitte}");
        for (n, b) in [(1000usize, 60usize), (4096, 14), (37, 1400), (100, 520)] {
            assert_eq!(lauf(&l, n, b), a, "Blockgröße {n}");
        }
        // am Clip-Ende zurück in die Mitte
        let ende = lauf(&l, 512, 200);
        assert_eq!(ende.last().copied().map(|e| (e.0, (e.1, e.2, e.3))), Some((4 * SPB, pb(8192))));
    }

    #[test]
    fn chase_nach_sprung() {
        let regler = vec![
            bahn(ReglerArt::Pitchbend, &[(0.0, 8192), (2.0, 12288), (4.0, 12288)]),
            bahn(ReglerArt::MODULATION, &[(1.0, 100)]),
            bahn(ReglerArt::SUSTAIN, &[(0.5, 127), (6.0, 0)]),
            bahn(ReglerArt::Cc(74), &[(3.0, 90)]),
        ];
        let s = spur(&[(0.0, 8.0, None, regler)]);
        let l = ReglerListe::aus_spur(&s);
        // Start mitten im Clip bei Schlag 5: alles steht sofort auf dem Wert, der dort gilt
        let mut z = ReglerZustand::neu();
        let a = lauf_ab(&l, &mut z, 5 * SPB, 256, 1);
        let mut soll = vec![(5 * SPB, 0xE0, 0, 96), (5 * SPB, 0xB0, 1, 100), (5 * SPB, 0xB0, 64, 127), (5 * SPB, 0xB0, 74, 90)];
        soll.sort();
        let mut ist = a.clone();
        ist.sort();
        assert_eq!(ist, soll);
        // Sprung zurück auf Schlag 0,25: Pitchbend auf der Linie, Modulation und Pedal in Ruhe,
        // CC 74 hat keinen Ruhewert und davor keinen Clip: bleibt stehen
        let mut ev: Vec<Ev> = Vec::with_capacity(256);
        z.sprung(0, &mut ev);
        assert_eq!(ev.iter().map(|e| (e.status, e.d1, e.d2)).collect::<Vec<_>>(), vec![(0xB0, 64, 0)], "Pedal beim Sprung gelöst");
        let b = lauf_ab(&l, &mut z, SPB / 4, 256, 1);
        let erste: Vec<_> = b.iter().filter(|e| e.0 == SPB / 4).map(|e| (e.1, e.2, e.3)).collect();
        // (Wert am letzten Rasterpunkt der Linie: höchstens 64 Samples alt)
        let bend = erste.iter().find(|e| e.0 == 0xE0).map(|e| ((e.2 as i32) << 7) | e.1 as i32).unwrap();
        assert!((bend - (8192 + 512)).abs() <= 6, "{bend}");
        assert!(erste.contains(&(0xB0, 1, 0)));
        assert!(!erste.iter().any(|e| e.1 == 74), "CC 74 bleibt");
        assert!(!erste.iter().any(|e| e.1 == 64), "Pedal ist schon gelöst");
        // Sprung von „Pedal an“ nach „Pedal an“: erst lösen, ein Sample später wieder an
        let mut z = ReglerZustand::neu();
        lauf_ab(&l, &mut z, SPB, 256, 1);
        let mut ev: Vec<Ev> = Vec::with_capacity(256);
        z.sprung(7, &mut ev);
        let zeit = Zeitachse::neu(48000.0, 120.0);
        z.stueck(&l, &zeit, 3 * SPB, 100, 7, &mut ev);
        let pedal: Vec<_> = ev.iter().filter(|e| e.d1 == 64).map(|e| (e.offset, e.d2)).collect();
        assert_eq!(pedal, vec![(7, 0), (8, 127)]);
    }

    #[test]
    fn loop_grenze_und_versatz() {
        // Durchgang 2 Schläge: Modulation 0 → 127 bei 0,5, Pedal an bei 1; Clip 5 Schläge
        let regler = vec![bahn(ReglerArt::MODULATION, &[(0.5, 127)]), bahn(ReglerArt::SUSTAIN, &[(1.0, 127)])];
        let s = spur(&[(0.0, 5.0, Some((2.0, 0.0)), regler.clone())]);
        let l = ReglerListe::aus_spur(&s);
        assert_eq!(l.bahnen.len(), 2);
        assert_eq!(l.bahnen[0].stuecke.len(), 3, "drei Durchgänge");
        let a = lauf(&l, 256, 600);
        let m: Vec<_> = a.iter().filter(|e| e.2 == 1).map(|e| (e.0, e.3)).collect();
        assert_eq!(m, vec![(SPB / 2, 127), (2 * SPB, 0), (5 * SPB / 2, 127), (4 * SPB, 0), (9 * SPB / 2, 127), (5 * SPB, 0)], "an jeder Loop-Grenze zurück auf den Anfang des Inhalts");
        let p: Vec<_> = a.iter().filter(|e| e.2 == 64).map(|e| (e.0, e.3)).collect();
        assert_eq!(p, vec![(SPB, 127), (2 * SPB, 0), (3 * SPB, 127), (4 * SPB, 0)], "Pedal im letzten, halben Durchgang nicht mehr");
        // Clip beginnt mitten im Durchgang (nach Teilen): Der Wert von vor dem Fenster gilt sofort
        let s = spur(&[(1.0, 2.0, Some((2.0, 1.0)), regler)]);
        let l = ReglerListe::aus_spur(&s);
        let a = lauf(&l, 256, 400);
        let m: Vec<_> = a.iter().filter(|e| e.2 == 1).map(|e| (e.0, e.3)).collect();
        assert_eq!(m, vec![(SPB, 127), (2 * SPB, 0), (5 * SPB / 2, 127), (3 * SPB, 0)]);
    }

    #[test]
    fn ohne_ruhewert_bleibt_der_wert_zwischen_clips() {
        let a = bahn(ReglerArt::Cc(74), &[(0.0, 20), (1.0, 100)]);
        let b = bahn(ReglerArt::Cc(74), &[(1.0, 50)]);
        let s = spur(&[(0.0, 2.0, None, vec![a]), (4.0, 2.0, None, vec![b])]);
        let l = ReglerListe::aus_spur(&s);
        let zeit = Zeitachse::neu(48000.0, 120.0);
        let bahn = &l.bahnen[0];
        assert_eq!(bahn.soll(&l.punkte, &zeit, 0), Some(20));
        assert_eq!(bahn.soll(&l.punkte, &zeit, SPB / 2), Some(60), "Linie");
        assert_eq!(bahn.soll(&l.punkte, &zeit, 3 * SPB), Some(100), "Lücke: bleibt");
        assert_eq!(bahn.soll(&l.punkte, &zeit, 4 * SPB + 10), Some(100), "zweiter Clip vor seinem ersten Punkt: bleibt");
        assert_eq!(bahn.soll(&l.punkte, &zeit, 5 * SPB), Some(50));
        assert_eq!(bahn.soll(&l.punkte, &zeit, 9 * SPB), Some(50), "hinter allen Clips: bleibt");
        // Stop setzt ihn nicht zurück, Modulation daneben schon
        let s = spur(&[(0.0, 2.0, None, vec![bahn_cc(74, 90), bahn_cc(1, 90)])]);
        let l = ReglerListe::aus_spur(&s);
        let mut z = ReglerZustand::neu();
        lauf_ab(&l, &mut z, 0, 256, 2);
        let mut ev: Vec<Ev> = Vec::with_capacity(256);
        z.ruhe(&mut ev);
        assert_eq!(ev.iter().map(|e| (e.d1, e.d2)).collect::<Vec<_>>(), vec![(1, 0)]);
        ev.clear();
        z.ruhe(&mut ev);
        assert!(ev.is_empty(), "zweites Mal nichts mehr");
    }

    fn bahn_cc(nr: u8, wert: u16) -> ReglerSpur {
        bahn(ReglerArt::Cc(nr), &[(0.0, wert)])
    }

    #[test]
    fn voller_puffer_laesst_platz_fuer_noten_und_holt_nach() {
        let s = spur(&[(0.0, 8.0, None, vec![bahn(ReglerArt::Pitchbend, &[(0.0, 0), (4.0, 16383)])])]);
        let l = ReglerListe::aus_spur(&s);
        let zeit = Zeitachse::neu(48000.0, 120.0);
        let mut z = ReglerZustand::neu();
        let mut ev: Vec<Ev> = Vec::with_capacity(osynth_ipc::MAX_EVENTS);
        // Block mit 256 Rasterschritten: mehr als in den Puffer dürfen
        z.stueck(&l, &zeit, 0, 256 * RASTER as usize, 0, &mut ev);
        assert_eq!(ev.len(), osynth_ipc::MAX_EVENTS - RESERVE, "Platz für Noten bleibt");
        assert_eq!(ev.capacity(), osynth_ipc::MAX_EVENTS, "keine Reservierung");
        // nächster Block: der Wert wird sofort nachgeholt
        ev.clear();
        let s0 = 256 * RASTER;
        z.stueck(&l, &zeit, s0, 64, 0, &mut ev);
        let soll = l.bahnen[0].soll(&l.punkte, &zeit, s0).unwrap();
        assert_eq!((ev[0].offset, ev[0].d1, ev[0].d2), (0, (soll & 0x7F) as u8, (soll >> 7) as u8));
    }

    #[test]
    fn geloeschter_regler_geht_in_ruhe() {
        let s = spur(&[(0.0, 8.0, None, vec![bahn(ReglerArt::MODULATION, &[(0.0, 80)])])]);
        let l = ReglerListe::aus_spur(&s);
        let mut z = ReglerZustand::neu();
        lauf_ab(&l, &mut z, 0, 256, 1);
        let leer = ReglerListe::default();
        let a = lauf_ab(&leer, &mut z, 256, 256, 2);
        assert_eq!(a, vec![(256, 0xB0, 1, 0)]);
    }

    // ----------------------------------------------------------------------------- Aufnahme

    #[test]
    fn take_wird_zu_spuren() {
        let mut t = ReglerTake::default();
        t.midi_ein(4.5, [0xB0, 64, 127], 0);
        t.midi_ein(5.0, [0xB0, 64, 0], 0);
        t.midi_ein(4.0, [0x90, 60, 100], 0); // Note: nicht hier
        t.midi_ein(4.25, [0xE0, 0, 96], 0);
        t.midi_ein(4.26, [0xE1, 0, 80], 1); // Kanal 2, andere Quelle
        assert_eq!(t.anfang(), Some(4.25));
        let v = t.spuren(0, 0, 4.0);
        assert_eq!(v.len(), 3);
        assert_eq!(v[0], ReglerSpur { art: ReglerArt::Pitchbend, kanal: 0, punkte: vec![ReglerPunkt { zeit: 0.25, wert: 12288 }] });
        assert_eq!(v[1].art, ReglerArt::SUSTAIN);
        assert_eq!(v[1].punkte, vec![ReglerPunkt { zeit: 0.5, wert: 127 }, ReglerPunkt { zeit: 1.0, wert: 0 }]);
        assert_eq!((v[2].art, v[2].kanal), (ReglerArt::Pitchbend, 1));
        // Kanal-Filter 1 und Port-Filter Quelle 0
        assert_eq!(t.spuren(1, 1, 4.0).len(), 2);
        assert_eq!(t.spuren(2, 2, 4.0).len(), 1);
        assert_eq!(t.spuren(2, 1, 4.0).len(), 0);
    }

    #[test]
    fn take_haltepunkt_vor_sprung() {
        // Rad steht lange auf 10, springt dann auf 90: keine Linie über die Pause
        let mut t = ReglerTake::default();
        t.midi_ein(0.0, [0xB0, 1, 10], 0);
        t.midi_ein(2.0, [0xB0, 1, 90], 0);
        t.midi_ein(2.01, [0xB0, 1, 95], 0);
        let v = t.spuren(0, 0, 0.0);
        let p: Vec<_> = v[0].punkte.iter().map(|p| (p.zeit, p.wert)).collect();
        assert_eq!(p, vec![(0.0, 10), (2.0 - HALTE_VOR, 10), (2.0, 90), (2.01, 95)]);
        assert!((v[0].wert_bei(1.0).unwrap() - 10.0).abs() < 1e-9);
    }

    #[test]
    fn take_cycle_spaeterer_durchgang_ersetzt_im_bereich() {
        let mut t = ReglerTake::default();
        // Durchgang 1: Rad von 0 auf 100 zwischen Schlag 0 und 3, Pedal an bei 1
        for i in 0..=30 {
            t.midi_ein(i as f64 * 0.1, [0xB0, 1, (i * 100 / 30) as u8], 0);
        }
        t.midi_ein(1.0, [0xB0, 64, 127], 0);
        t.naechster_durchgang();
        // Durchgang 2: Rad nur zwischen Schlag 1 und 2 auf 5; kein Pedal
        t.midi_ein(1.0, [0xB0, 1, 5], 0);
        t.midi_ein(2.0, [0xB0, 1, 5], 0);
        let v = t.spuren(0, 0, 0.0);
        let rad = &v[0];
        assert!(rad.punkte.iter().filter(|p| p.zeit >= 1.0 && p.zeit <= 2.0).all(|p| p.wert == 5), "im Bereich des zweiten Durchgangs nur dessen Werte");
        assert!(rad.punkte.iter().any(|p| p.zeit < 1.0 && p.wert > 0), "davor bleibt der erste");
        assert!(rad.punkte.iter().any(|p| p.zeit > 2.0 && p.wert > 66), "danach auch");
        assert_eq!(v[1].punkte.len(), 1, "Pedal aus dem ersten Durchgang bleibt");
    }

    #[test]
    fn tempo_rampe_blockgroessen_invariant() {
        let mut p = Projekt::neu("Ramp", 120.0);
        for i in 1..=8usize {
            p.tempo_punkte.push(osynth_modell::TempoPunkt {
                schlag: i as f64 * 2.0,
                bpm: 80.0 + (i % 4) as f64 * 30.0,
                rampe: true,
            });
        }
        let s = p.spur_hinzufuegen("M", SpurArt::Midi);
        let punkte_pb: Vec<ReglerPunkt> = (0..160)
            .map(|k| ReglerPunkt { zeit: k as f64 * 0.1, wert: ((k * 100) % 16384) as u16 })
            .collect();
        let punkte_cc: Vec<ReglerPunkt> = (0..160)
            .map(|k| ReglerPunkt { zeit: k as f64 * 0.1, wert: ((k * 7) % 128) as u16 })
            .collect();
        s.clip_hinzufuegen(
            "C",
            0.0,
            16.0,
            ClipInhalt::Midi(MidiClip {
                noten: Vec::new(),
                regler: vec![
                    ReglerSpur { art: ReglerArt::Pitchbend, kanal: 0, punkte: punkte_pb },
                    ReglerSpur { art: ReglerArt::MODULATION, kanal: 0, punkte: punkte_cc },
                ],
                skala: None,
            }),
        );
        let liste = ReglerListe::aus_spur(&p.spuren[0]);
        let zeit = Zeitachse::aus_karte(48000.0, p.zeitkarte());
        let gesamt = 60_000usize;
        let rennen = |blk: usize| {
            let mut z = ReglerZustand::neu();
            let mut ev = Vec::with_capacity(osynth_ipc::MAX_EVENTS);
            let mut aus = Vec::new();
            let mut s0 = 0i64;
            while (s0 as usize) < gesamt {
                let m = blk.min(gesamt - s0 as usize);
                ev.clear();
                z.stueck(&liste, &zeit, s0, m, 0, &mut ev);
                crate::clips::sortieren(&mut ev);
                aus.extend(ev.iter().map(|e| (s0 + e.offset as i64, e.status, e.d1, e.d2)));
                s0 += m as i64;
            }
            aus
        };
        let ref_ev = rennen(256);
        assert!(ref_ev.len() > 500);
        for blk in [1, 37, 64, 1000] {
            assert_eq!(rennen(blk), ref_ev, "Blockgröße {blk}");
        }
    }
}
