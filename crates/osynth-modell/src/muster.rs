//! Step-Sequencer (OSY-26): Muster, Zeilen, Steps und das eingebaute Drum-Kit.
//!
//! ## Aufbau
//! * Ein [`Muster`] gehört dem **Projekt** (`Projekt::muster`) und hat [`Zeile`]n mit Steps.
//!   Jede Zeile spielt einen Ton (`Zeile::ton`, MIDI-Notennummer).
//! * Ein **Muster-Clip** (`ClipInhalt::Muster`) verweist nur auf die ID eines Musters. Derselbe
//!   Clip mehrfach im Song ist dasselbe Muster: Eine Änderung wirkt überall.
//!   [`Projekt::muster_eigenstaendig`] trennt für einen Clip eine Kopie ab.
//! * Was ein Ton klingt, bestimmt das Instrument der Spur: ein Plugin (Serum 2, Kontakt) oder
//!   das eingebaute [`DrumKit`] (`Spur::drumkit`), in dem jeder Ton ein Sample mit Lautstärke,
//!   Pan, Tonhöhe und Choke-Gruppe ist.
//!
//! ## Eine Stelle für alle
//! [`Muster::noten`] ist die **reine Funktion Muster → Noten** (mit Swing und Anschlag).
//! Engine, Export, die Anzeige im Clip und der Drummer (OSY-27) benutzen genau diese Funktion;
//! [`Projekt::clip_noten`] liefert damit die Noten eines beliebigen Clips.
//!
//! ## Länge und Wiederholung
//! Ein Muster-Clip wiederholt sein Muster über seine ganze Länge (wie Logics Pattern-Regionen):
//! Ein Durchgang ist immer [`Muster::dauer`] lang. `Clip::schleife` trägt dafür die Länge des
//! Durchgangs und den Versatz (nach Teilen oder Kürzen am Anfang);
//! [`Projekt::muster_clips_abgleichen`] hält sie passend zum Muster. Wer rechnet (Engine,
//! Anzeige), nimmt [`clip_schleife`], das nie veraltet.
//!
//! ## Von außen schreiben (Drummer, OSY-27)
//! * Muster: [`Projekt::muster_setzen`] legt ein Muster an oder ersetzt das mit derselben ID.
//! * Drum-Kit: [`DrumKit::klang_setzen`] legt einen Klang an oder ersetzt den auf demselben
//!   Ton; [`Spur::drumkit_mut`] liefert das Kit einer Spur und legt es bei Bedarf an. Das
//!   Sample muss im Projekt liegen (`Sitzung::sample_importieren`).
use crate::{Abschnitte, Clip, ClipInhalt, Farbe, Kanal, Note, Projekt, SampleVerweis, Schleife, Spur, SpurArt, neue_id};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

/// Standard-Anschlag eines neu gesetzten Steps (wie neue Noten in der Pianoroll).
pub const STANDARD_ANSCHLAG: u8 = 100;
/// Höchstens so viele Steps hat ein Muster (16 Takte in 1/16).
pub const MAX_STEPS: u16 = 256;
/// Bereich der Zeilen- und Klang-Lautstärke in dB.
pub const PEGEL_MIN_DB: f64 = -60.0;
pub const PEGEL_MAX_DB: f64 = 12.0;
/// Bereich der Tonhöhe eines Klangs in Halbtönen.
pub const HALBTOENE_MAX: f64 = 24.0;
/// Höchste Choke-Gruppe (0 = keine).
pub const CHOKE_MAX: u8 = 8;
/// Bereich der Notenlänge je Zeile in Steps (OSY-69: 1/8 Step … 16 Steps).
pub const NOTENLAENGE_MIN: f64 = 0.125;
pub const NOTENLAENGE_MAX: f64 = 16.0;
/// Bereich der Tonhöhen-Verschiebung je Step in Halbtönen (OSY-69).
pub const STEP_HALBTOENE_MAX: i8 = 24;
/// Bereich der AHDR-Hüllkurve im Drum-Kit in ms (OSY-69).
pub const HUELL_ATTACK_MAX_MS: f64 = 500.0;
pub const HUELL_HOLD_MAX_MS: f64 = 2000.0;
pub const HUELL_DECAY_MIN_MS: f64 = 5.0;
pub const HUELL_DECAY_MAX_MS: f64 = 5000.0;

/// Schrittweite eines Musters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Schrittweite {
    #[serde(rename = "1/8")]
    Achtel,
    #[default]
    #[serde(rename = "1/16")]
    Sechzehntel,
    #[serde(rename = "1/32")]
    Zweiunddreissigstel,
    #[serde(rename = "1/8T")]
    AchtelTriole,
    #[serde(rename = "1/16T")]
    SechzehntelTriole,
}

impl Schrittweite {
    pub const ALLE: [Schrittweite; 5] = [
        Schrittweite::Achtel,
        Schrittweite::Sechzehntel,
        Schrittweite::Zweiunddreissigstel,
        Schrittweite::AchtelTriole,
        Schrittweite::SechzehntelTriole,
    ];

    /// Länge eines Steps in Schlägen (Viertelnoten).
    pub fn schlaege(self) -> f64 {
        match self {
            Schrittweite::Achtel => 0.5,
            Schrittweite::Sechzehntel => 0.25,
            Schrittweite::Zweiunddreissigstel => 0.125,
            Schrittweite::AchtelTriole => 1.0 / 3.0,
            Schrittweite::SechzehntelTriole => 1.0 / 6.0,
        }
    }

    /// Anzeige wie im Raster-Menü: „1/16“, „1/8 T“.
    pub fn name(self) -> &'static str {
        match self {
            Schrittweite::Achtel => "1/8",
            Schrittweite::Sechzehntel => "1/16",
            Schrittweite::Zweiunddreissigstel => "1/32",
            Schrittweite::AchtelTriole => "1/8 T",
            Schrittweite::SechzehntelTriole => "1/16 T",
        }
    }

    pub fn triole(self) -> bool {
        matches!(self, Schrittweite::AchtelTriole | Schrittweite::SechzehntelTriole)
    }

    /// Steps je Gruppe in der Anzeige (FL: Vierergruppen, bei Triolen Dreiergruppen).
    pub fn gruppe(self) -> usize {
        if self.triole() { 3 } else { 4 }
    }
}

/// Ein gesetzter Step. Nicht gesetzte Steps stehen nicht in der Liste.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    /// Nummer im Muster, 0 = der erste
    pub nr: u16,
    /// 1…127
    pub anschlag: u8,
    /// Pan-Versatz dieses Steps in Prozent: −100 = ganz links, 0 = neutral, +100 = ganz rechts (OSY-69).
    #[serde(default, skip_serializing_if = "ist_null_i8")]
    pub pan: i8,
    /// Tonhöhen-Versatz dieses Steps in Halbtönen: −24…+24 (OSY-69).
    #[serde(default, skip_serializing_if = "ist_null_i8")]
    pub halbtoene: i8,
}

impl Step {
    pub fn neu(nr: u16, anschlag: u8) -> Step {
        Step { nr, anschlag: anschlag.clamp(1, 127), pan: 0, halbtoene: 0 }
    }
}

/// Eine Zeile des Step-Sequencers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Zeile {
    pub id: String,
    /// Anzeige. Auf einer Spur mit Drum-Kit zeigt die Oberfläche den Namen des Klangs.
    pub name: String,
    /// MIDI-Notennummer, die die Zeile spielt: beim Plugin-Instrument die Tonhöhe, beim
    /// Drum-Kit der Klang mit diesem Ton.
    pub ton: u8,
    /// Farbe der Steps (Index in die Spurfarben)
    #[serde(default)]
    pub farbe: Farbe,
    #[serde(default, skip_serializing_if = "nein")]
    pub stumm: bool,
    #[serde(default, skip_serializing_if = "nein")]
    pub solo: bool,
    /// Lautstärke der Zeile in diesem Muster in dB: wirkt über den Anschlag der Noten
    /// (0 = unverändert). Auf Spuren mit Drum-Kit regelt die Oberfläche stattdessen den Klang
    /// (`Klang::lautstaerke_db`), der für alle Muster der Spur gilt.
    #[serde(default, skip_serializing_if = "ist_null")]
    pub lautstaerke_db: f64,
    /// Notenlänge der Steps dieser Zeile in Vielfachen der Schrittweite (OSY-69, Standard 1,0 = 1 Step).
    #[serde(default = "eins_f64", skip_serializing_if = "ist_eins")]
    pub notenlaenge: f64,
    /// Gesetzte Steps, nach `nr` sortiert, jede Nummer höchstens einmal. Steps hinter
    /// `Muster::laenge` bleiben erhalten (kürzen und wieder verlängern verliert nichts),
    /// klingen aber nicht.
    #[serde(default)]
    pub steps: Vec<Step>,
}

fn nein(b: &bool) -> bool {
    !*b
}

fn ist_null(x: &f64) -> bool {
    *x == 0.0
}

fn eins_f64() -> f64 {
    1.0
}

fn ist_eins(x: &f64) -> bool {
    *x == 1.0
}

fn ist_null_u8(x: &u8) -> bool {
    *x == 0
}

fn ist_null_i8(x: &i8) -> bool {
    *x == 0
}

impl Zeile {
    pub fn neu(name: &str, ton: u8, farbe: Farbe) -> Zeile {
        Zeile {
            id: neue_id("zeile"),
            name: name.into(),
            ton: ton.min(127),
            farbe,
            stumm: false,
            solo: false,
            lautstaerke_db: 0.0,
            notenlaenge: 1.0,
            steps: Vec::new(),
        }
    }

    /// Gültige Notenlänge dieser Zeile in Steps (0,125…16,0).
    pub fn notenlaenge_wert(&self) -> f64 {
        if self.notenlaenge.is_finite() { self.notenlaenge.clamp(NOTENLAENGE_MIN, NOTENLAENGE_MAX) } else { 1.0 }
    }

    /// Gesuchter Step `nr`, `None` = nicht gesetzt.
    pub fn step(&self, nr: u16) -> Option<Step> {
        self.steps.iter().find(|s| s.nr == nr).copied()
    }

    /// Anschlag des Steps `nr`, `None` = nicht gesetzt.
    pub fn anschlag(&self, nr: u16) -> Option<u8> {
        self.step(nr).map(|s| s.anschlag)
    }

    /// Step setzen (`Some(anschlag)`, auf 1…127 begrenzt; behält Pan/Tonhöhe) oder löschen (`None`).
    pub fn setzen(&mut self, nr: u16, anschlag: Option<u8>) {
        let i = self.steps.partition_point(|s| s.nr < nr);
        let da = self.steps.get(i).is_some_and(|s| s.nr == nr);
        match (anschlag, da) {
            (Some(a), true) => self.steps[i].anschlag = a.clamp(1, 127),
            (Some(a), false) => self.steps.insert(i, Step::neu(nr, a)),
            (None, true) => {
                self.steps.remove(i);
            }
            (None, false) => {}
        }
    }

    /// Pan-Versatz (−100…+100) eines gesetzten Steps setzen (OSY-69).
    pub fn step_pan_setzen(&mut self, nr: u16, pan: i8) {
        if let Some(s) = self.steps.iter_mut().find(|s| s.nr == nr) {
            s.pan = pan.clamp(-100, 100);
        }
    }

    /// Tonhöhen-Versatz (−24…+24 Halbtöne) eines gesetzten Steps setzen (OSY-69).
    pub fn step_halbtoene_setzen(&mut self, nr: u16, halbtoene: i8) {
        if let Some(s) = self.steps.iter_mut().find(|s| s.nr == nr) {
            s.halbtoene = halbtoene.clamp(-STEP_HALBTOENE_MAX, STEP_HALBTOENE_MAX);
        }
    }

    /// Alle Steps löschen.
    pub fn leeren(&mut self) {
        self.steps.clear();
    }

    /// Zeile füllen: jeder `jeder`-te Step ab dem ersten (FL „Fill each 2/4/8 steps“). Was
    /// vorher gesetzt war, wird ersetzt; Steps hinter `laenge` bleiben.
    pub fn fuellen(&mut self, jeder: u16, laenge: u16) {
        let jeder = jeder.max(1);
        self.steps.retain(|s| s.nr >= laenge);
        let neu: Vec<Step> = (0..laenge).step_by(jeder as usize).map(|nr| Step::neu(nr, STANDARD_ANSCHLAG)).collect();
        self.steps.splice(0..0, neu);
    }

    /// Steps um `d` Steps verschieben (negativ = nach links), im Kreis innerhalb von
    /// `laenge` (FL „Rotate“). Steps hinter `laenge` bleiben stehen.
    pub fn schieben(&mut self, d: i32, laenge: u16) {
        if laenge == 0 {
            return;
        }
        let n = laenge as i32;
        for s in self.steps.iter_mut().filter(|s| s.nr < laenge) {
            s.nr = (s.nr as i32 + d).rem_euclid(n) as u16;
        }
        self.steps.sort_by_key(|s| s.nr);
    }

    /// Steps ordnen und doppelte Nummern entfernen (nach dem Laden oder Schreiben von außen).
    pub fn ordnen(&mut self) {
        self.notenlaenge = self.notenlaenge_wert();
        self.steps.sort_by_key(|s| s.nr);
        self.steps.dedup_by_key(|s| s.nr);
        for s in &mut self.steps {
            s.anschlag = s.anschlag.clamp(1, 127);
            s.pan = s.pan.clamp(-100, 100);
            s.halbtoene = s.halbtoene.clamp(-STEP_HALBTOENE_MAX, STEP_HALBTOENE_MAX);
        }
    }
}

/// Ein Muster des Step-Sequencers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Muster {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub schritt: Schrittweite,
    /// Länge in Steps (1…[`MAX_STEPS`]), auch über einen Takt hinaus
    pub laenge: u16,
    /// 0 = gerade, 1 = triolisch: Jeder zweite Step liegt dann bei zwei Dritteln statt bei der
    /// Hälfte des Paars. Dieselbe Skala wie im Drummer (`osynth-drummer`). Entspricht Logics
    /// Q-Swing 50 % + 16,7 % · `swing`. Bei Triolen-Schrittweiten ohne Wirkung.
    #[serde(default, skip_serializing_if = "ist_null")]
    pub swing: f64,
    #[serde(default)]
    pub zeilen: Vec<Zeile>,
    /// Drummer (OSY-27): Ist er eingeschaltet, schreibt er die Steps dieses Musters; ein Clip
    /// mit so einem Muster ist ein Drummer-Clip. Siehe [`crate::drummer`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drummer: Option<crate::drummer::MusterDrummer>,
}

/// Note aus einem Step inklusive pro-Step-Pan und pro-Step-Tonhöhenversatz (OSY-69).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StepNote {
    pub note: Note,
    /// −100…+100
    pub pan: i8,
    /// −24…+24 Halbtöne (für das Drum-Kit; bei Plugin-Instrumenten schon in `note.tonhoehe` eingerechnet)
    pub halbtoene: i8,
}

impl Muster {
    /// Leeres Muster: 16 Steps in 1/16, ohne Zeilen.
    pub fn neu(name: &str) -> Muster {
        Muster { id: neue_id("muster"), name: name.into(), schritt: Schrittweite::Sechzehntel, laenge: 16, swing: 0.0, zeilen: Vec::new(), drummer: None }
    }

    /// Gültige Länge in Steps.
    pub fn steps(&self) -> u16 {
        self.laenge.clamp(1, MAX_STEPS)
    }

    /// Länge eines Durchgangs in Schlägen.
    pub fn dauer(&self) -> f64 {
        self.steps() as f64 * self.schritt.schlaege()
    }

    /// Gültiger Swing 0…1 (0 bei Triolen-Schrittweiten).
    pub fn swing_wert(&self) -> f64 {
        if self.schritt.triole() || !self.swing.is_finite() { 0.0 } else { self.swing.clamp(0.0, 1.0) }
    }

    /// Anfang des Steps `nr` in Schlägen ab Musteranfang, mit Swing: Jeder zweite Step
    /// (Nummer 1, 3, 5 …) rückt um `swing` · ein Drittel der Schrittweite nach hinten.
    pub fn step_zeit(&self, nr: u16) -> f64 {
        let s = self.schritt.schlaege();
        let versatz = if nr % 2 == 1 { self.swing_wert() * s / 3.0 } else { 0.0 };
        nr as f64 * s + versatz
    }

    /// Länge der Note eines Steps in Schlägen: bis zum Anfang des nächsten Steps ohne Swing
    /// (ein verzögerter Step ist entsprechend kürzer, damit nichts überlappt).
    pub fn step_laenge(&self, nr: u16) -> f64 {
        (nr as f64 + 1.0) * self.schritt.schlaege() - self.step_zeit(nr)
    }

    /// Step, der zur Inhaltszeit `t` (Schläge ab Anfang des Durchgangs) läuft.
    pub fn step_bei(&self, t: f64) -> u16 {
        let n = self.steps();
        ((t / self.schritt.schlaege()).floor().max(0.0) as u64 % n as u64) as u16
    }

    /// Zeilen, die klingen: mit Solo nur die Solo-Zeilen, stumme nie.
    pub fn hoerbar(&self, z: &Zeile) -> bool {
        let solo = self.zeilen.iter().any(|z| z.solo);
        !z.stumm && (!solo || z.solo)
    }

    /// **Muster → Noten** eines Durchgangs, nach Anfang sortiert (bei gleichem Anfang in der
    /// Reihenfolge der Zeilen). Schläge ab Musteranfang, mit Swing, Zeilen-Notenlänge (OSY-69)
    /// und Zeilen-Lautstärke. Stumme Zeilen und Steps hinter der Länge fehlen.
    pub fn noten(&self) -> Vec<Note> {
        self.step_noten(false).into_iter().map(|sn| sn.note).collect()
    }

    /// Wie [`Muster::noten`], zusätzlich mit pro-Step-Pan und pro-Step-Tonhöhe (OSY-69).
    /// `ton_versetzen`: `true` bei Plugin-Instrumenten (verschiebt `note.tonhoehe` um `halbtoene`),
    /// `false` beim Drum-Kit (behält `z.ton` als Klangwahl und reicht `halbtoene` an den Sampler).
    pub fn step_noten(&self, ton_versetzen: bool) -> Vec<StepNote> {
        let n = self.steps();
        let schritt = self.schritt.schlaege();
        let mut noten = Vec::new();
        for z in self.zeilen.iter().filter(|z| self.hoerbar(z)) {
            let nl = z.notenlaenge_wert();
            for s in z.steps.iter().filter(|s| s.nr < n && s.anschlag > 0) {
                let basis_l = self.step_laenge(s.nr);
                let laenge = if nl <= 1.0 {
                    (basis_l * nl).max(0.01)
                } else {
                    (basis_l + (nl - 1.0) * schritt).max(0.01)
                };
                let ton = if ton_versetzen {
                    (z.ton.min(127) as i16 + s.halbtoene.clamp(-STEP_HALBTOENE_MAX, STEP_HALBTOENE_MAX) as i16).clamp(0, 127) as u8
                } else {
                    z.ton.min(127)
                };
                noten.push(StepNote {
                    note: Note {
                        tonhoehe: ton,
                        start: self.step_zeit(s.nr),
                        laenge,
                        anschlag: anschlag_mit_pegel(s.anschlag, z.lautstaerke_db),
                        kanal: 0,
                        stumm: false,
                    },
                    pan: s.pan.clamp(-100, 100),
                    halbtoene: if ton_versetzen { 0 } else { s.halbtoene.clamp(-STEP_HALBTOENE_MAX, STEP_HALBTOENE_MAX) },
                });
            }
        }
        noten.sort_by(|a, b| a.note.start.total_cmp(&b.note.start));
        noten
    }

    pub fn zeile(&self, id: &str) -> Option<&Zeile> {
        self.zeilen.iter().find(|z| z.id == id)
    }

    pub fn zeile_mut(&mut self, id: &str) -> Option<&mut Zeile> {
        self.zeilen.iter_mut().find(|z| z.id == id)
    }

    /// Zeile für den Ton `ton`, wenn es sie gibt.
    pub fn zeile_fuer_ton(&self, ton: u8) -> Option<&Zeile> {
        self.zeilen.iter().find(|z| z.ton == ton)
    }

    /// Zeile anhängen. Liefert ihre ID.
    pub fn zeile_hinzufuegen(&mut self, name: &str, ton: u8, farbe: Farbe) -> String {
        let z = Zeile::neu(name, ton, farbe);
        let id = z.id.clone();
        self.zeilen.push(z);
        id
    }

    /// Zeile duplizieren (direkt darunter, gleicher Ton und gleiche Steps). Liefert die neue ID.
    pub fn zeile_duplizieren(&mut self, id: &str) -> Option<String> {
        let i = self.zeilen.iter().position(|z| z.id == id)?;
        let mut z = self.zeilen[i].clone();
        z.id = neue_id("zeile");
        let neu = z.id.clone();
        self.zeilen.insert(i + 1, z);
        Some(neu)
    }

    /// Zeile an die Stelle `vor` (0 … Anzahl) verschieben. Liefert false, wenn sich nichts ändert.
    pub fn zeile_verschieben(&mut self, id: &str, vor: usize) -> bool {
        let Some(von) = self.zeilen.iter().position(|z| z.id == id) else { return false };
        let vor = vor.min(self.zeilen.len());
        if vor == von || vor == von + 1 {
            return false;
        }
        let z = self.zeilen.remove(von);
        self.zeilen.insert(if vor > von { vor - 1 } else { vor }, z);
        true
    }

    /// Für jeden Klang des Kits, der noch keine Zeile hat, eine anlegen (in Kit-Reihenfolge).
    pub fn zeilen_aus_kit(&mut self, kit: &DrumKit) {
        for k in &kit.klaenge {
            if self.zeile_fuer_ton(k.ton).is_none() {
                self.zeile_hinzufuegen(&k.name, k.ton, k.farbe);
            }
        }
    }

    /// Alle Zeilen ordnen, Länge und Swing begrenzen (nach dem Schreiben von außen).
    pub fn ordnen(&mut self) {
        self.laenge = self.steps();
        self.swing = if self.swing.is_finite() { self.swing.clamp(0.0, 1.0) } else { 0.0 };
        for z in &mut self.zeilen {
            z.ordnen();
        }
    }
}

/// Anschlag mit der Lautstärke der Zeile: `db` dB am Drum-Kit (dessen Pegel dem Quadrat des
/// Anschlags folgt) entsprechen dem Faktor 10^(db/40) am Anschlag.
pub fn anschlag_mit_pegel(anschlag: u8, db: f64) -> u8 {
    if db == 0.0 || !db.is_finite() {
        return anschlag.clamp(1, 127);
    }
    (anschlag as f64 * 10f64.powf(db / 40.0)).round().clamp(1.0, 127.0) as u8
}

/// Inhalt eines Muster-Clips: nur der Verweis auf das Muster.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusterClip {
    /// ID eines Musters in `Projekt::muster`. Fehlt es, bleibt der Clip still.
    pub muster: String,
}

// ---------------------------------------------------------------------------
// Drum-Kit
// ---------------------------------------------------------------------------

fn huell_hold_std() -> f64 { 50.0 }
fn huell_decay_std() -> f64 { 250.0 }

/// AHDR-Lautstärke-Hüllkurve eines Drum-Kit-Klangs (OSY-69).
/// Aus = klassischer One-Shot (Sample läuft bis zum Ende).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KlangHuellkurve {
    #[serde(skip_serializing_if = "nein")]
    pub an: bool,
    /// Einschwingzeit in ms (0…500 ms)
    #[serde(skip_serializing_if = "ist_null")]
    pub attack_ms: f64,
    /// Haltezeit bei vollem Pegel in ms (0…2000 ms)
    #[serde(default = "huell_hold_std")]
    pub hold_ms: f64,
    /// Ausklingzeit (exponentiell) in ms (5…5000 ms)
    #[serde(default = "huell_decay_std")]
    pub decay_ms: f64,
    /// Beendet Note-Aus die Haltephase vorzeitig (Gate-Modus für Zeilen-Notenlänge)?
    #[serde(skip_serializing_if = "nein")]
    pub note_aus: bool,
}

impl Default for KlangHuellkurve {
    fn default() -> Self {
        KlangHuellkurve { an: false, attack_ms: 0.0, hold_ms: 50.0, decay_ms: 250.0, note_aus: false }
    }
}

impl KlangHuellkurve {
    pub fn ist_standard(&self) -> bool {
        *self == Self::default()
    }

    pub fn begrenzen(&mut self) {
        self.attack_ms = if self.attack_ms.is_finite() { self.attack_ms.clamp(0.0, HUELL_ATTACK_MAX_MS) } else { 0.0 };
        self.hold_ms = if self.hold_ms.is_finite() { self.hold_ms.clamp(0.0, HUELL_HOLD_MAX_MS) } else { 50.0 };
        self.decay_ms = if self.decay_ms.is_finite() { self.decay_ms.clamp(HUELL_DECAY_MIN_MS, HUELL_DECAY_MAX_MS) } else { 250.0 };
    }
}

fn kanal_ist_standard(k: &Kanal) -> bool {
    *k == Kanal::default()
}

/// Ein Klang des eingebauten Drum-Kits: ein Sample aus dem Projekt.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Klang {
    pub id: String,
    pub name: String,
    /// MIDI-Notennummer, auf die der Klang hört (jeder Ton höchstens einmal im Kit)
    pub ton: u8,
    pub sample: SampleVerweis,
    #[serde(default, skip_serializing_if = "ist_null")]
    pub lautstaerke_db: f64,
    /// −1 = ganz links, 0 = Mitte, +1 = ganz rechts
    #[serde(default, skip_serializing_if = "ist_null")]
    pub pan: f64,
    /// Tonhöhe in Halbtönen (wie ein Sampler: höher ist auch kürzer)
    #[serde(default, skip_serializing_if = "ist_null")]
    pub halbtoene: f64,
    /// Choke-Gruppe, 0 = keine: Ein Anschlag schneidet alle klingenden Klänge derselben
    /// Gruppe ab (Hat zu schneidet Hat offen ab).
    #[serde(default, skip_serializing_if = "ist_null_u8")]
    pub choke: u8,
    #[serde(default)]
    pub farbe: Farbe,
    /// Lautstärke-Hüllkurve (OSY-69)
    #[serde(default, skip_serializing_if = "KlangHuellkurve::ist_standard")]
    pub huellkurve: KlangHuellkurve,
    /// Eigener Mixer-Kanal dieses Klangs (OSY-91: eigene Inserts, Sends, Fader, Pan, M/S;
    /// summiert in den Kanal der Drum-Kit-Spur, wie Logics Drum Machine Designer).
    #[serde(default, skip_serializing_if = "kanal_ist_standard")]
    pub kanal: Kanal,
}

/// Das eingebaute Drum-Kit einer MIDI-Spur (`Spur::drumkit`): natives Instrument der Engine.
/// Es klingt, solange kein Plugin-Instrument in der Geräte-Kette der Spur liegt
/// ([`Spur::drumkit_aktiv`]); die Effekte der Kette wirken darauf wie auf jedes Instrument.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct DrumKit {
    #[serde(default)]
    pub klaenge: Vec<Klang>,
    /// Werks-Kit, aus dem dieses Kit zuletzt als Ganzes befüllt wurde (OSY-27), für die Anzeige
    /// im Spurkopf („Drum-Kit · Hart“). Die Samples selbst liegen wie alle im Projekt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub werk: Option<crate::drummer::KitArt>,
    /// Sind die Zeilen-Kanäle im Mixer aufgeklappt (OSY-91)?
    #[serde(default, skip_serializing_if = "nein")]
    pub aufgeklappt: bool,
}

/// Vorschlag für einen neuen Klang aus seinem Namen: Ton (General-MIDI-Lage, damit ein Muster
/// auch auf einem Drum-Plugin sinnvoll klingt), Choke-Gruppe (Hi-Hats: 1) und Farbe.
/// `None` beim Ton = kein Treffer, der nächste freie Ton ab 36 (C1).
pub fn klang_vorschlag(name: &str) -> (Option<u8>, u8, Farbe) {
    let n = name.to_lowercase();
    let hat = |s: &str| n.contains(s);
    let wort = |w: &str| n.split(|c: char| !c.is_alphanumeric()).any(|t| t == w);
    let ist_hat = hat("hat") || hat("hihat") || wort("hh") || wort("ch") || wort("oh");
    if hat("kick") || hat("bassdrum") || hat("bass drum") || wort("bd") {
        (Some(36), 0, 0)
    } else if hat("rim") || hat("stick") {
        (Some(37), 0, 6)
    } else if hat("snare") || wort("sd") || wort("sn") {
        (Some(38), 0, 1)
    } else if hat("clap") || wort("cp") {
        (Some(39), 0, 1)
    } else if ist_hat && (hat("open") || hat("offen") || wort("oh") || wort("op")) {
        (Some(46), 1, 2)
    } else if ist_hat {
        (Some(42), 1, 2)
    } else if hat("crash") || hat("cymbal") || hat("becken") {
        (Some(49), 0, 2)
    } else if hat("ride") {
        (Some(51), 0, 2)
    } else if hat("tom") {
        (Some(45), 0, 8)
    } else if hat("shaker") || hat("tamb") || hat("perc") || hat("conga") || hat("bongo") || hat("cowbell") || hat("clave") {
        (None, 0, 6)
    } else {
        (None, 0, 9)
    }
}

impl DrumKit {
    pub fn klang(&self, ton: u8) -> Option<&Klang> {
        self.klaenge.iter().find(|k| k.ton == ton)
    }

    pub fn klang_mut(&mut self, ton: u8) -> Option<&mut Klang> {
        self.klaenge.iter_mut().find(|k| k.ton == ton)
    }

    /// Nächster freier Ton ab `ab` (aufwärts, dann von unten), `None` = Kit ist voll.
    pub fn freier_ton(&self, ab: u8) -> Option<u8> {
        (ab.min(127)..=127).chain(0..ab.min(127)).find(|t| self.klang(*t).is_none())
    }

    /// Neuen Klang aus einem Sample des Projekts anlegen. Ton, Choke-Gruppe und Farbe kommen
    /// aus [`klang_vorschlag`]; ist der Ton belegt, der nächste freie. Liefert den Ton,
    /// `None` = Kit ist voll.
    pub fn klang_hinzufuegen(&mut self, name: &str, sample: SampleVerweis) -> Option<u8> {
        let (wunsch, choke, farbe) = klang_vorschlag(name);
        let ton = self.freier_ton(wunsch.unwrap_or(36))?;
        self.klaenge.push(Klang {
            id: neue_id("klang"),
            name: name.into(),
            ton,
            sample,
            lautstaerke_db: 0.0,
            pan: 0.0,
            halbtoene: 0.0,
            choke,
            farbe,
            huellkurve: KlangHuellkurve::default(),
            kanal: Kanal::default(),
        });
        Some(ton)
    }

    /// **Kit von außen befüllen** (Drummer, OSY-27): Klang anlegen oder den auf demselben Ton
    /// ersetzen. Die ID und ein bestehender Zeilen-Kanal bleiben erhalten, damit Inserts/Sends
    /// beim Sample-Tausch nicht verloren gehen. Werte werden begrenzt.
    pub fn klang_setzen(&mut self, mut k: Klang) {
        k.ton = k.ton.min(127);
        k.lautstaerke_db = if k.lautstaerke_db.is_finite() { k.lautstaerke_db.clamp(PEGEL_MIN_DB, PEGEL_MAX_DB) } else { 0.0 };
        k.pan = if k.pan.is_finite() { k.pan.clamp(-1.0, 1.0) } else { 0.0 };
        k.halbtoene = if k.halbtoene.is_finite() { k.halbtoene.clamp(-HALBTOENE_MAX, HALBTOENE_MAX) } else { 0.0 };
        k.choke = k.choke.min(CHOKE_MAX);
        k.huellkurve.begrenzen();
        match self.klang_mut(k.ton) {
            Some(alt) => {
                k.id = alt.id.clone();
                if kanal_ist_standard(&k.kanal) {
                    k.kanal = alt.kanal.clone();
                }
                *alt = k;
            }
            None => {
                if k.id.is_empty() {
                    k.id = neue_id("klang");
                }
                self.klaenge.push(k);
            }
        }
    }
}

impl Klang {
    /// Klang mit Standardwerten (für [`DrumKit::klang_setzen`]).
    pub fn neu(name: &str, ton: u8, sample: SampleVerweis) -> Klang {
        let (_, choke, farbe) = klang_vorschlag(name);
        Klang {
            id: neue_id("klang"),
            name: name.into(),
            ton: ton.min(127),
            sample,
            lautstaerke_db: 0.0,
            pan: 0.0,
            halbtoene: 0.0,
            choke,
            farbe,
            huellkurve: KlangHuellkurve::default(),
            kanal: Kanal::default(),
        }
    }
}

impl Spur {
    /// Spielt das eingebaute Drum-Kit auf dieser Spur? (MIDI-Spur mit Kit und ohne
    /// Plugin-Instrument; ein Plugin-Instrument geht vor, das Kit bleibt dann im Projekt liegen.)
    pub fn drumkit_aktiv(&self) -> Option<&DrumKit> {
        if self.art != SpurArt::Midi || self.kanal.geraete.iter().any(|g| g.instrument) {
            return None;
        }
        self.drumkit.as_ref()
    }

    /// Das Drum-Kit der Spur zum Befüllen; legt ein leeres an, wenn die Spur noch keins hat.
    /// `None` auf Audiospuren.
    pub fn drumkit_mut(&mut self) -> Option<&mut DrumKit> {
        if self.art != SpurArt::Midi {
            return None;
        }
        Some(self.drumkit.get_or_insert_with(DrumKit::default))
    }

    /// Hat die Spur ein Plugin-Instrument?
    pub fn plugin_instrument(&self) -> bool {
        self.kanal.geraete.iter().any(|g| g.instrument)
    }
}

// ---------------------------------------------------------------------------
// Muster im Projekt, Muster-Clips
// ---------------------------------------------------------------------------

/// Die Wiederholung, die für einen Muster-Clip gilt: Ein Durchgang ist so lang wie das Muster,
/// der Versatz kommt aus `Clip::schleife` (0 ohne). Unabhängig davon, ob `Clip::schleife`
/// gerade zum Muster passt.
pub fn clip_schleife(clip: &Clip, m: &Muster) -> Schleife {
    let laenge = m.dauer().max(crate::MIN_DURCHGANG);
    let versatz = clip.schleife.map(|s| s.versatz).filter(|v| v.is_finite()).unwrap_or(0.0).rem_euclid(laenge);
    Schleife { laenge, versatz }
}

/// Durchgänge eines Muster-Clips (wie `Clip::abschnitte`, mit [`clip_schleife`]).
pub fn clip_abschnitte(clip: &Clip, m: &Muster) -> Abschnitte {
    let s = clip_schleife(clip, m);
    let ende = if clip.laenge.is_finite() { clip.laenge.max(0.0) } else { 0.0 };
    Abschnitte { t: 0.0, ende, laenge: s.laenge, u: s.versatz, n: 0 }
}

impl Projekt {
    pub fn muster(&self, id: &str) -> Option<&Muster> {
        self.muster.iter().find(|m| m.id == id)
    }

    pub fn muster_mut(&mut self, id: &str) -> Option<&mut Muster> {
        self.muster.iter_mut().find(|m| m.id == id)
    }

    /// Muster eines Clips (`None` bei anderen Clips oder fehlendem Muster).
    pub fn muster_von(&self, clip: &Clip) -> Option<&Muster> {
        match &clip.inhalt {
            ClipInhalt::Muster(mc) => self.muster(&mc.muster),
            _ => None,
        }
    }

    /// Freier Name für ein neues Muster: „Muster 1“, „Muster 2“ …
    pub fn muster_name_frei(&self, basis: &str) -> String {
        (1..)
            .map(|n| format!("{basis} {n}"))
            .find(|name| !self.muster.iter().any(|m| &m.name == name))
            .expect("endlos viele Namen")
    }

    /// Neues leeres Muster im Projekt anlegen (16 Steps in 1/16). Liefert seine ID.
    pub fn muster_anlegen(&mut self, name: &str) -> String {
        let m = Muster::neu(name);
        let id = m.id.clone();
        self.muster.push(m);
        id
    }

    /// **Muster von außen schreiben** (Drummer, OSY-27): Das Muster mit derselben ID wird
    /// ersetzt, sonst kommt es neu dazu. Alle Clips, die darauf verweisen, spielen danach das
    /// neue Muster; ihre Wiederholung wird angepasst. Werte werden begrenzt und geordnet.
    pub fn muster_setzen(&mut self, mut m: Muster) {
        m.ordnen();
        match self.muster_mut(&m.id) {
            Some(alt) => *alt = m,
            None => self.muster.push(m),
        }
        self.muster_clips_abgleichen();
    }

    /// Namen der Spuren, auf denen ein Clip das Muster benutzt (in Spurreihenfolge, je Spur einmal).
    pub fn muster_spuren(&self, id: &str) -> Vec<&Spur> {
        self.spuren
            .iter()
            .filter(|s| s.clips.iter().any(|c| matches!(&c.inhalt, ClipInhalt::Muster(mc) if mc.muster == id)))
            .collect()
    }

    /// Wie viele Clips das Muster benutzen.
    pub fn muster_clips(&self, id: &str) -> usize {
        self.spuren.iter().flat_map(|s| s.clips.iter()).filter(|c| matches!(&c.inhalt, ClipInhalt::Muster(mc) if mc.muster == id)).count()
    }

    /// Muster-Clip auf einer MIDI-Spur anlegen. `laenge` in Schlägen; der Clip wiederholt das
    /// Muster über seine Länge. Liefert die ID des Clips, `None` auf Audiospuren oder ohne Muster.
    pub fn muster_clip_anlegen(&mut self, spur: usize, muster_id: &str, position: f64, laenge: f64) -> Option<String> {
        let m = self.muster(muster_id)?;
        let (name, dauer) = (m.name.clone(), m.dauer());
        let s = self.spuren.get_mut(spur)?;
        if s.art != SpurArt::Midi {
            return None;
        }
        let c = s.clip_hinzufuegen(&name, position.max(0.0), laenge.max(crate::MIN_DURCHGANG), ClipInhalt::Muster(MusterClip { muster: muster_id.into() }));
        c.schleife = Some(Schleife { laenge: dauer, versatz: 0.0 });
        Some(c.id.clone())
    }

    /// Name für die Kopie eines Musters, nach der Regel für alle Kopien ([`crate::namen::kopie_name`],
    /// Stevens Antwort st-o-04): „Beat A“ → „Beat A (Kopie)“, dann „Beat A (Kopie 2)“ …
    pub fn muster_kopie_name(&self, name: &str) -> String {
        crate::namen::kopie_name(name, |n| self.muster.iter().any(|m| m.name == n))
    }

    /// „Eigenständig machen“: Der Clip bekommt eine eigene Kopie seines Musters („Beat A
    /// (Kopie)“, siehe [`Projekt::muster_kopie_name`]). Benutzt nur dieser eine Clip das Muster,
    /// passiert nichts. Liefert die ID des Musters, das der Clip danach benutzt.
    pub fn muster_eigenstaendig(&mut self, clip_id: &str) -> Option<String> {
        let (si, ci) = self.spuren.iter().enumerate().find_map(|(si, s)| s.clips.iter().position(|c| c.id == clip_id).map(|ci| (si, ci)))?;
        let ClipInhalt::Muster(mc) = &self.spuren[si].clips[ci].inhalt else { return None };
        let alt = mc.muster.clone();
        if self.muster_clips(&alt) <= 1 {
            return Some(alt);
        }
        let mut kopie = self.muster(&alt)?.clone();
        kopie.id = neue_id("muster");
        for z in &mut kopie.zeilen {
            z.id = neue_id("zeile");
        }
        kopie.name = self.muster_kopie_name(&kopie.name);
        let neu = kopie.id.clone();
        let name_alt = self.muster(&alt).map(|m| m.name.clone()).unwrap_or_default();
        // die Kopie steht direkt hinter dem Original
        let i = self.muster.iter().position(|m| m.id == alt).map(|i| i + 1).unwrap_or(self.muster.len());
        let name_neu = kopie.name.clone();
        self.muster.insert(i, kopie);
        let c = &mut self.spuren[si].clips[ci];
        c.inhalt = ClipInhalt::Muster(MusterClip { muster: neu.clone() });
        // hieß der Clip wie das Muster, heißt er jetzt wie die Kopie
        if c.name == name_alt {
            c.name = name_neu;
        }
        Some(neu)
    }

    /// Muster aus dem Projekt nehmen. Clips, die es benutzen, werden mit entfernt. Liefert das Muster.
    pub fn muster_entfernen(&mut self, id: &str) -> Option<Muster> {
        let i = self.muster.iter().position(|m| m.id == id)?;
        for s in &mut self.spuren {
            s.clips.retain(|c| !matches!(&c.inhalt, ClipInhalt::Muster(mc) if mc.muster == id));
        }
        Some(self.muster.remove(i))
    }

    /// `Clip::schleife` aller Muster-Clips an ihr Muster anpassen: Länge des Durchgangs =
    /// [`Muster::dauer`], Versatz im Durchgang. So behandeln Teilen, Kürzen, Loop-Griff und die
    /// Zeichnung Muster-Clips wie jeden wiederholten Clip. Billig; die Oberfläche ruft es nach
    /// jedem Bild auf. Liefert true, wenn sich etwas geändert hat.
    pub fn muster_clips_abgleichen(&mut self) -> bool {
        let mut geaendert = false;
        let Projekt { muster, spuren, .. } = self;
        for c in spuren.iter_mut().flat_map(|s| s.clips.iter_mut()) {
            let ClipInhalt::Muster(mc) = &c.inhalt else { continue };
            let Some(m) = muster.iter().find(|m| m.id == mc.muster) else { continue };
            let soll = Some(clip_schleife(c, m));
            if c.schleife != soll {
                c.schleife = soll;
                geaendert = true;
            }
        }
        geaendert
    }

    /// Noten eines Clips für einen Durchgang (Schläge ab Clip- bzw. Durchgangsanfang): bei
    /// MIDI-Clips die gespeicherten, bei Muster-Clips die aus [`Muster::noten`]. `None` bei
    /// Audioclips; ein Muster-Clip ohne Muster hat keine Noten.
    pub fn clip_noten<'a>(&'a self, clip: &'a Clip) -> Option<Cow<'a, [Note]>> {
        match &clip.inhalt {
            ClipInhalt::Audio(_) => None,
            ClipInhalt::Midi(m) => Some(Cow::Borrowed(&m.noten)),
            ClipInhalt::Muster(mc) => Some(Cow::Owned(self.muster(&mc.muster).map(|m| m.noten()).unwrap_or_default())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Inhalt, MidiClip, PluginFormat};

    fn sample(name: &str) -> SampleVerweis {
        SampleVerweis { datei: format!("{name}.wav"), inhalt: Inhalt::von_bytes(name.as_bytes()), bytes: 1 }
    }

    fn beat() -> Muster {
        let mut m = Muster::neu("Beat A");
        let kick = m.zeile_hinzufuegen("Kick", 36, 0);
        let hat = m.zeile_hinzufuegen("Hat", 42, 2);
        for nr in [0, 4, 8, 12] {
            m.zeile_mut(&kick).unwrap().setzen(nr, Some(127));
        }
        for nr in [2, 3, 6, 15] {
            m.zeile_mut(&hat).unwrap().setzen(nr, Some(80));
        }
        m
    }

    #[test]
    fn steps_setzen_fuellen_schieben() {
        let mut z = Zeile::neu("Kick", 36, 0);
        z.setzen(4, Some(100));
        z.setzen(0, Some(200));
        z.setzen(4, Some(0));
        assert_eq!(z.steps, vec![Step::neu(0, 127), Step::neu(4, 1)]);
        assert_eq!(z.anschlag(4), Some(1));
        assert_eq!(z.anschlag(5), None);
        z.setzen(0, None);
        z.setzen(9, None);
        assert_eq!(z.steps.len(), 1);
        // füllen ersetzt, was innerhalb der Länge lag; dahinter bleibt es
        z.setzen(20, Some(90));
        z.fuellen(4, 16);
        assert_eq!(z.steps.iter().map(|s| s.nr).collect::<Vec<_>>(), vec![0, 4, 8, 12, 20]);
        // im Kreis schieben, nur innerhalb der Länge
        z.schieben(-1, 16);
        assert_eq!(z.steps.iter().map(|s| s.nr).collect::<Vec<_>>(), vec![3, 7, 11, 15, 20]);
        z.schieben(2, 16);
        assert_eq!(z.steps.iter().map(|s| s.nr).collect::<Vec<_>>(), vec![1, 5, 9, 13, 20]);
        z.leeren();
        assert!(z.steps.is_empty());
    }

    #[test]
    fn muster_zu_noten_gerade() {
        let m = beat();
        assert_eq!(m.dauer(), 4.0);
        let n = m.noten();
        assert_eq!(n.len(), 8);
        let lage: Vec<(f64, u8, u8)> = n.iter().map(|x| (x.start, x.tonhoehe, x.anschlag)).collect();
        assert_eq!(lage, vec![(0.0, 36, 127), (0.5, 42, 80), (0.75, 42, 80), (1.0, 36, 127), (1.5, 42, 80), (2.0, 36, 127), (3.0, 36, 127), (3.75, 42, 80)]);
        assert!(n.iter().all(|x| x.laenge == 0.25));
        // Steps hinter der Länge klingen nicht, bleiben aber gespeichert
        let mut kurz = m.clone();
        kurz.laenge = 8;
        assert_eq!(kurz.noten().len(), 5);
        assert_eq!(kurz.zeilen[1].steps.len(), 4);
        assert_eq!(kurz.dauer(), 2.0);
    }

    #[test]
    fn swing_verschiebt_jeden_zweiten_step() {
        let mut m = beat();
        m.swing = 1.0; // triolisch: der zweite Step liegt bei 2/3 des Paars
        let n = m.noten();
        let hat: Vec<(f64, f64)> = n.iter().filter(|x| x.tonhoehe == 42).map(|x| (x.start, x.laenge)).collect();
        let s = 0.25;
        // Steps 2 und 6 (gerade) bleiben, 3 und 15 (ungerade) rücken um swing · s/3
        assert_eq!(hat[0].0, 0.5);
        assert!((hat[1].0 - (0.75 + s / 3.0)).abs() < 1e-12);
        assert!((hat[1].0 - (0.5 + 2.0 * s * 2.0 / 3.0)).abs() < 1e-12, "bei 2/3 des Paars");
        assert!((hat[1].0 + hat[1].1 - 1.0).abs() < 1e-12, "endet am nächsten Step");
        assert_eq!(hat[2].0, 1.5);
        assert!((hat[3].0 - (3.75 + s / 3.0)).abs() < 1e-12);
        // die Kick liegt auf geraden Steps und bleibt
        assert!(n.iter().filter(|x| x.tonhoehe == 36).all(|x| x.start.fract() == 0.0));
        // 50 %: die halbe Verschiebung
        m.swing = 0.5;
        assert!((m.step_zeit(1) - (0.25 + s / 6.0)).abs() < 1e-12);
        // Triolen: kein Swing
        m.swing = 1.0;
        m.schritt = Schrittweite::AchtelTriole;
        assert!((m.step_zeit(1) - 1.0 / 3.0).abs() < 1e-12);
        // Unsinn wird begrenzt
        m.schritt = Schrittweite::Sechzehntel;
        m.swing = f64::NAN;
        assert_eq!(m.step_zeit(1), 0.25);
        m.swing = 7.0;
        assert!((m.step_zeit(1) - (0.25 + s / 3.0)).abs() < 1e-12, "höchstens triolisch");
    }

    #[test]
    fn stumm_solo_und_zeilenpegel() {
        let mut m = beat();
        m.zeilen[0].stumm = true;
        assert!(m.noten().iter().all(|n| n.tonhoehe == 42));
        m.zeilen[0].stumm = false;
        m.zeilen[0].solo = true;
        assert!(m.noten().iter().all(|n| n.tonhoehe == 36));
        // stumm geht vor Solo
        m.zeilen[0].stumm = true;
        assert!(m.noten().is_empty());
        m.zeilen[0].stumm = false;
        m.zeilen[0].solo = false;
        // −12 dB an der Zeile: Anschlag × 10^(−12/40), am Kit (Pegel ~ Anschlag²) genau −12 dB
        m.zeilen[0].lautstaerke_db = -12.0;
        let v = m.noten().iter().find(|n| n.tonhoehe == 36).unwrap().anschlag;
        assert_eq!(v, (127.0 * 10f64.powf(-0.3)).round() as u8);
        let db = 40.0 * (v as f64 / 127.0).log10();
        assert!((db + 12.0).abs() < 0.15, "{db}");
        assert_eq!(anschlag_mit_pegel(1, -60.0), 1, "nie unter 1");
        assert_eq!(anschlag_mit_pegel(100, 12.0), 127);
    }

    #[test]
    fn step_bei_laeuft_im_kreis() {
        let m = beat();
        assert_eq!(m.step_bei(0.0), 0);
        assert_eq!(m.step_bei(0.26), 1);
        assert_eq!(m.step_bei(3.99), 15);
        assert_eq!(m.step_bei(4.0), 0);
        assert_eq!(m.step_bei(-1.0), 0);
    }

    #[test]
    fn zeilen_verschieben_duplizieren() {
        let mut m = beat();
        let (kick, hat) = (m.zeilen[0].id.clone(), m.zeilen[1].id.clone());
        assert!(!m.zeile_verschieben(&kick, 0));
        assert!(!m.zeile_verschieben(&kick, 1));
        assert!(m.zeile_verschieben(&kick, 2));
        assert_eq!(m.zeilen[0].id, hat);
        assert!(m.zeile_verschieben(&kick, 0));
        assert_eq!(m.zeilen[0].id, kick);
        let neu = m.zeile_duplizieren(&kick).unwrap();
        assert_eq!(m.zeilen[1].id, neu);
        assert_eq!(m.zeilen[1].steps, m.zeilen[0].steps);
        assert_ne!(neu, kick);
    }

    #[test]
    fn kit_klang_vorschlag_und_setzen() {
        assert_eq!(klang_vorschlag("Kick 909"), (Some(36), 0, 0));
        assert_eq!(klang_vorschlag("Clap Tight"), (Some(39), 0, 1));
        assert_eq!(klang_vorschlag("Hat zu"), (Some(42), 1, 2));
        assert_eq!(klang_vorschlag("Hat offen"), (Some(46), 1, 2));
        assert_eq!(klang_vorschlag("808 OH").0, Some(46));
        assert_eq!(klang_vorschlag("Rim").0, Some(37));
        assert_eq!(klang_vorschlag("Chord Stab").0, None, "„ch“ nur als eigenes Wort");
        let mut kit = DrumKit::default();
        assert_eq!(kit.klang_hinzufuegen("Kick 909", sample("k")), Some(36));
        // zweite Kick: nächster freier Ton
        assert_eq!(kit.klang_hinzufuegen("Kick 808", sample("k2")), Some(37));
        assert_eq!(kit.klang_hinzufuegen("Vocal", sample("v")), Some(38));
        assert_eq!(kit.klang_hinzufuegen("Hat zu", sample("h")), Some(42));
        assert_eq!(kit.klang(42).unwrap().choke, 1);
        // von außen setzen: ersetzt den Klang auf dem Ton, die ID bleibt, Werte begrenzt
        let id = kit.klang(36).unwrap().id.clone();
        let mut k = Klang::neu("Kick neu", 36, sample("kn"));
        k.lautstaerke_db = 99.0;
        k.pan = -3.0;
        k.halbtoene = f64::NAN;
        kit.klang_setzen(k);
        let k = kit.klang(36).unwrap();
        assert_eq!((k.id.as_str(), k.name.as_str(), k.lautstaerke_db, k.pan, k.halbtoene), (id.as_str(), "Kick neu", PEGEL_MAX_DB, -1.0, 0.0));
        assert_eq!(kit.klaenge.len(), 4);
        kit.klang_setzen(Klang::neu("Snare", 40, sample("s")));
        assert_eq!(kit.klaenge.len(), 5);
        // Zeilen aus dem Kit
        let mut m = Muster::neu("B");
        m.zeile_hinzufuegen("alt", 42, 0);
        m.zeilen_aus_kit(&kit);
        assert_eq!(m.zeilen.iter().map(|z| z.ton).collect::<Vec<_>>(), vec![42, 36, 37, 38, 40]);
    }

    #[test]
    fn drumkit_nur_ohne_plugin_instrument() {
        let mut p = Projekt::neu("T", 120.0);
        let s = p.spur_hinzufuegen("Drums", SpurArt::Midi);
        assert!(s.drumkit_aktiv().is_none());
        s.drumkit_mut().unwrap().klang_hinzufuegen("Kick", sample("k"));
        assert!(s.drumkit_aktiv().is_some());
        let g = s.kanal.plugin_hinzufuegen(PluginFormat::Clap, "", "fx", "Hall");
        g.instrument = false;
        assert!(s.drumkit_aktiv().is_some(), "Effekte stören nicht");
        s.kanal.plugin_hinzufuegen(PluginFormat::Clap, "", "syn", "Serum").instrument = true;
        assert!(s.drumkit_aktiv().is_none(), "Plugin-Instrument geht vor");
        assert!(s.drumkit.is_some(), "das Kit bleibt im Projekt");
        assert!(p.spur_hinzufuegen("Audio", SpurArt::Audio).drumkit_mut().is_none());
        // Samples des Kits zählen zu den Samples des Projekts
        assert_eq!(p.samples().count(), 1);
    }

    #[test]
    fn clip_wiederholt_das_muster() {
        let mut p = Projekt::neu("T", 120.0);
        p.spur_hinzufuegen("Drums", SpurArt::Midi);
        p.spur_hinzufuegen("Audio", SpurArt::Audio);
        let mut m = beat();
        m.laenge = 8; // 2 Schläge
        let mid = m.id.clone();
        p.muster_setzen(m);
        assert!(p.muster_clip_anlegen(1, &mid, 0.0, 4.0).is_none(), "nicht auf Audiospuren");
        assert!(p.muster_clip_anlegen(0, "gibt-es-nicht", 0.0, 4.0).is_none());
        let cid = p.muster_clip_anlegen(0, &mid, 4.0, 5.0).unwrap();
        let c = p.spuren[0].clips[0].clone();
        assert_eq!((c.id.as_str(), c.name.as_str()), (cid.as_str(), "Beat A"));
        assert_eq!(c.schleife, Some(Schleife { laenge: 2.0, versatz: 0.0 }));
        let m = p.muster(&mid).unwrap();
        let teile: Vec<(f64, f64, f64)> = clip_abschnitte(&c, m).map(|a| (a.anfang, a.ende, a.inhalt)).collect();
        assert_eq!(teile, vec![(0.0, 2.0, 0.0), (2.0, 4.0, 0.0), (4.0, 5.0, 0.0)]);
        assert_eq!(p.clip_noten(&c).unwrap().len(), 5);
        // Länge des Musters ändert sich: der Abgleich zieht die Wiederholung nach
        p.muster_mut(&mid).unwrap().laenge = 16;
        assert!(p.muster_clips_abgleichen());
        assert_eq!(p.spuren[0].clips[0].schleife, Some(Schleife { laenge: 4.0, versatz: 0.0 }));
        assert!(!p.muster_clips_abgleichen(), "zweiter Lauf ändert nichts");
        // Versatz (nach Teilen) bleibt, im Durchgang
        p.spuren[0].clips[0].schleife = Some(Schleife { laenge: 99.0, versatz: 5.0 });
        p.muster_clips_abgleichen();
        assert_eq!(p.spuren[0].clips[0].schleife, Some(Schleife { laenge: 4.0, versatz: 1.0 }));
        // die Rechnung hängt nicht am abgeglichenen Feld
        let mut roh = p.spuren[0].clips[0].clone();
        roh.schleife = None;
        assert_eq!(clip_schleife(&roh, p.muster(&mid).unwrap()), Schleife { laenge: 4.0, versatz: 0.0 });
        // MIDI-Clips liefern ihre eigenen Noten
        let mc = p.spuren[0].clip_hinzufuegen("M", 0.0, 4.0, ClipInhalt::Midi(MidiClip { noten: vec![Note { tonhoehe: 60, start: 0.0, laenge: 1.0, anschlag: 90, kanal: 0, stumm: false }], ..Default::default() })).clone();
        assert_eq!(p.clip_noten(&mc).unwrap()[0].tonhoehe, 60);
    }

    #[test]
    fn eigenstaendig_machen_und_entfernen() {
        let mut p = Projekt::neu("T", 120.0);
        p.spur_hinzufuegen("Drums", SpurArt::Midi);
        let m = beat();
        let mid = m.id.clone();
        p.muster_setzen(m);
        let a = p.muster_clip_anlegen(0, &mid, 0.0, 4.0).unwrap();
        // einziger Clip: bleibt beim Muster
        assert_eq!(p.muster_eigenstaendig(&a), Some(mid.clone()));
        assert_eq!(p.muster.len(), 1);
        let b = p.muster_clip_anlegen(0, &mid, 4.0, 4.0).unwrap();
        assert_eq!(p.muster_clips(&mid), 2);
        let neu = p.muster_eigenstaendig(&b).unwrap();
        assert_ne!(neu, mid);
        assert_eq!(p.muster.len(), 2);
        // st-o-04: die Kopie heißt wie eine duplizierte Spur, der gleichnamige Clip zieht mit
        assert_eq!(p.muster(&neu).unwrap().name, "Beat A (Kopie)");
        assert_eq!(p.spuren[0].clips[1].name, "Beat A (Kopie)");
        assert_eq!(p.muster(&neu).unwrap().noten(), p.muster(&mid).unwrap().noten());
        assert_ne!(p.muster(&neu).unwrap().zeilen[0].id, p.muster(&mid).unwrap().zeilen[0].id);
        // Änderung an der Kopie lässt das Original in Ruhe
        p.muster_mut(&neu).unwrap().zeilen[0].leeren();
        assert_eq!(p.muster(&mid).unwrap().noten().len(), 8);
        assert_eq!(p.muster_spuren(&mid).len(), 1);
        // aus einer Kopie wird keine Kopie der Kopie: die nächste zählt weiter
        let c = p.muster_clip_anlegen(0, &neu, 8.0, 4.0).unwrap();
        let drei = p.muster_eigenstaendig(&c).unwrap();
        assert_eq!(p.muster(&drei).unwrap().name, "Beat A (Kopie 2)");
        // … auch vom Original aus, und ein eigener Clipname bleibt
        let d = p.muster_clip_anlegen(0, &mid, 12.0, 4.0).unwrap();
        p.spuren[0].clips.iter_mut().find(|x| x.id == d).unwrap().name = "Fill".into();
        let vier = p.muster_eigenstaendig(&d).unwrap();
        assert_eq!(p.muster(&vier).unwrap().name, "Beat A (Kopie 3)");
        assert_eq!(p.spuren[0].clips.iter().find(|x| x.id == d).unwrap().name, "Fill");
        assert_eq!(p.muster_name_frei("Muster"), "Muster 1");
        // Muster entfernen nimmt seine Clips mit
        p.muster_entfernen(&mid).unwrap();
        assert_eq!(p.spuren[0].clips.len(), 3);
        assert!(p.muster_entfernen(&mid).is_none());
    }

    /// Projekte von vor OSY-26 laden unverändert und bleiben bytegleich; ohne Muster und Kit
    /// wird nichts Neues geschrieben.
    #[test]
    fn felder_additiv_und_rundlauf() {
        let mut p = Projekt::neu("Test", 120.0);
        p.spur_hinzufuegen("Lead", SpurArt::Midi).clip_hinzufuegen("Hook", 0.0, 4.0, ClipInhalt::Midi(MidiClip::default()));
        let j = p.als_json();
        assert!(!j.contains("muster") && !j.contains("drumkit"), "{j}");
        assert_eq!(Projekt::aus_json(&j).unwrap().als_json(), j);
        // mit Muster, Kit und Muster-Clip: Rundlauf
        let mut m = beat();
        m.swing = 0.25;
        m.schritt = Schrittweite::AchtelTriole;
        m.zeilen[1].stumm = true;
        let mid = m.id.clone();
        p.muster_setzen(m);
        let kit = p.spuren[0].drumkit_mut().unwrap();
        kit.klang_hinzufuegen("Kick", sample("k"));
        kit.klang_mut(36).unwrap().halbtoene = -2.0;
        p.muster_clip_anlegen(0, &mid, 4.0, 8.0).unwrap();
        let j = p.als_json();
        assert!(j.contains("\"art\": \"muster\"") && j.contains("\"1/8T\"") && j.contains("\"drumkit\""), "{j}");
        let q = Projekt::aus_json(&j).unwrap();
        assert_eq!(p, q);
        assert_eq!(q.als_json(), j);
        // Standardwerte stehen nicht in der Datei
        let mj = serde_json::to_string(&p.muster).unwrap();
        assert!(!mj.contains("solo") && !mj.contains("lautstaerke_db") && mj.contains("\"stumm\":true"), "{mj}");
        assert!(!j.contains("\"choke\"") && !j.contains("\"pan\": 0.0,\n              \"halbtoene\""));
    }
}
