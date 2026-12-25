//! # osynth-modell – das Projektmodell von OSYNTH
//!
//! Reine Daten, kein I/O, keine Engine. Die Oberfläche ändert das Modell, die Engine
//! gleicht sich daran ab, `projektstand` speichert und versioniert es.
//!
//! ## Zeit
//! Alle Positionen und Längen im Arrangement sind **Schläge** (Viertelnoten) ab Songanfang,
//! als `f64`. Schlag 0.0 ist der Anfang von Takt 1. Takte ergeben sich aus der Taktart.
//! Noten in einem MIDI-Clip zählen in Schlägen **ab Clip-Anfang**.
//!
//! ## IDs
//! Spuren, Busse, Clips, Noten-Clips und Plugins haben eine **stabile ID** (`neue_id`).
//! Namen sind nur Anzeige. Der Versionsvergleich erkennt Umbenennungen dadurch als solche.
//!
//! ## Signalfluss
//! Spur → Geräte-Kette → Fader/Pan → Ausgang (Master oder Bus). Sends greifen vor oder
//! nach dem Fader ab und gehen auf einen Bus. Busse haben dieselbe Kanalstruktur und
//! gehen auf den Master oder einen anderen Bus (ohne Schleifen). Der Master hat eine
//! Geräte-Kette, Fader und dahinter fest den Ausgangsschutz.

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

mod endlich;
use endlich::EndlichPruefer;
mod midi_regler;
pub use midi_regler::{PITCHBEND_MAX, PITCHBEND_MITTE, ReglerArt, ReglerPunkt, ReglerSpur};
// OSY-26: Step-Sequencer (Muster, Zeilen, Drum-Kit)
pub mod muster;
// OSY-27: Drummer eines Musters (Einstellungen aus `osynth-drummer`)
pub mod drummer;
pub use drummer::MusterDrummer;
pub use muster::{DrumKit, Klang, KlangHuellkurve, Muster, MusterClip, Schrittweite, Step, StepNote, Zeile};
// st-o-04: eine Namensregel für Kopien (Spuren, Muster)
pub mod namen;
pub mod automation;
pub use automation::{Automation, AutomationsModus, AutomationsZiel, Kurve, Kurvenform, Punkt, Skala};
pub mod tempo;
pub use tempo::{Takt, TaktPosition, Takte, Taktwechsel, TempoPunkt, TempoStueck, Zeitkarte};
pub mod varispeed;
pub use varispeed::{Varispeed, VarispeedAnzeige, VarispeedModus};
pub mod skala;
pub use skala::{GRUNDTOENE_DUR, GRUNDTOENE_MOLL, Notenskala, TonleiterArt};

/// Version des Dateiformats von `projekt.json`.
/// 1 = Skizze aus dem Durchstich, 2 = Meilenstein 1.
pub const FORMAT: u32 = 2;

/// Prüfsumme (BLAKE3, 64 Hex-Zeichen). Name eines Objekts im Projektspeicher
/// (Sample, Plugin-Zustand). Gleicher Inhalt ⇒ gleiche Prüfsumme.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct Inhalt(String);

impl<'de> Deserialize<'de> for Inhalt {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Inhalt::aus_hex(&s).ok_or_else(|| {
            serde::de::Error::custom(format!(
                "ungültiger Inhalt-Hash (erwartet 64 Hex-Zeichen 0-9a-f, erhalten {} Bytes)",
                s.len()
            ))
        })
    }
}

impl Inhalt {
    pub fn von_bytes(bytes: &[u8]) -> Self {
        Inhalt(blake3::hash(bytes).to_hex().to_string())
    }

    pub fn aus_hex(hex: &str) -> Option<Self> {
        let gueltig =
            hex.len() == 64 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        gueltig.then(|| Inhalt(hex.to_string()))
    }

    pub fn hex(&self) -> &str {
        &self.0
    }

    /// Kurzform für Anzeigen.
    pub fn kurz(&self) -> &str {
        &self.0[..12.min(self.0.len())]
    }
}

impl fmt::Display for Inhalt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.kurz())
    }
}

static ID_ZAEHLER: AtomicU64 = AtomicU64::new(0);

/// Neue, praktisch eindeutige ID (z. B. „spur-3f9a1c2e7b“).
/// Zufällig statt fortlaufend, damit zwei Varianten nie dieselbe ID vergeben.
pub fn neue_id(praefix: &str) -> String {
    let n = ID_ZAEHLER.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let h = blake3::hash(format!("{nanos}-{}-{n}", std::process::id()).as_bytes());
    format!("{praefix}-{}", &h.to_hex()[..10])
}

// ---------------------------------------------------------------------------
// Projekt
// ---------------------------------------------------------------------------

fn ist_falsch(b: &bool) -> bool {
    !*b
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Projekt {
    pub format: u32,
    pub titel: String,
    /// Schläge pro Minute
    pub tempo: f64,
    #[serde(default)]
    pub taktart: Taktart,
    /// Anzeige in der Transportleiste, z. B. „F-Moll“. Keine Wirkung auf den Klang.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tonart: Option<String>,
    #[serde(default)]
    pub loop_bereich: LoopBereich,
    #[serde(default)]
    pub metronom: Metronom,
    /// Abschnitte im Lineal („Intro“, „Drop“ …)
    #[serde(default)]
    pub marker: Vec<Marker>,
    pub spuren: Vec<Spur>,
    #[serde(default)]
    pub busse: Vec<Bus>,
    #[serde(default = "Kanal::master")]
    pub master: Kanal,
    /// Master als eigene Spur im Arrangement einblenden (zum Automatisieren, OSY-64)
    #[serde(default, skip_serializing_if = "ist_falsch")]
    pub master_im_arrangement: bool,
    /// Versteckte Spuren im Arrangement ausblenden (Logic Hide-Modus, Taste H, OSY-225)
    #[serde(default, skip_serializing_if = "ist_falsch")]
    pub versteckte_spuren_ausblenden: bool,
    /// Muster des Step-Sequencers (OSY-26, siehe [`muster`]). Muster-Clips verweisen per ID
    /// hierher. Ohne Muster wird nichts geschrieben.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub muster: Vec<Muster>,
    /// Tempo-Spur (OSY-23): Punkte hinter dem Songanfang, siehe [`tempo`]. Leer = festes Tempo.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tempo_punkte: Vec<TempoPunkt>,
    /// Taktartwechsel (OSY-23) an Taktnummern. Leer = eine Taktart im ganzen Song.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub taktwechsel: Vec<Taktwechsel>,
    /// Varispeed (OSY-22): das ganze Projekt schneller oder langsamer, siehe [`varispeed`].
    #[serde(default, skip_serializing_if = "Varispeed::ist_standard")]
    pub varispeed: Varispeed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Taktart {
    pub zaehler: u8,
    pub nenner: u8,
}

impl Default for Taktart {
    fn default() -> Self {
        Taktart { zaehler: 4, nenner: 4 }
    }
}

impl Taktart {
    /// Länge eines Takts in Schlägen (Viertelnoten). 4/4 → 4, 6/8 → 3, 7/8 → 3,5.
    /// Ungültige Werte (z. B. Nenner 0 aus einer kaputten Datei) fallen sicher auf 4/4 zurück.
    pub fn schlaege_pro_takt(&self) -> f64 {
        let t = tempo::taktart_gueltig(*self);
        t.zaehler as f64 * 4.0 / t.nenner as f64
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LoopBereich {
    pub an: bool,
    /// Schläge
    pub start: f64,
    /// Schläge, > start
    pub ende: f64,
}

impl Default for LoopBereich {
    fn default() -> Self {
        LoopBereich { an: false, start: 0.0, ende: 16.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Metronom {
    pub an: bool,
    /// Lautstärke des Klicks in dB
    pub pegel_db: f64,
    /// Einzähler vor der Aufnahme in Takten (0 = aus)
    pub einzaehler_takte: u8,
}

impl Default for Metronom {
    fn default() -> Self {
        Metronom { an: false, pegel_db: -12.0, einzaehler_takte: 1 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Marker {
    pub id: String,
    pub name: String,
    /// Schläge
    pub position: f64,
}

// ---------------------------------------------------------------------------
// Kanäle: Spur, Bus, Master
// ---------------------------------------------------------------------------

/// Mixer-Teil, den Spuren, Busse und der Master gemeinsam haben.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kanal {
    pub lautstaerke_db: f64,
    /// −1 = ganz links, 0 = Mitte, +1 = ganz rechts
    pub pan: f64,
    pub stumm: bool,
    #[serde(default)]
    pub solo: bool,
    /// Geräte-Kette, in Signalreihenfolge
    #[serde(default)]
    pub geraete: Vec<Plugin>,
    #[serde(default)]
    pub sends: Vec<Send>,
    /// Wohin der Kanal nach dem Fader geht. Beim Master ignoriert (geht immer auf den Ausgang).
    #[serde(default)]
    pub ausgang: Ausgang,
    /// Automation (OSY-21): Modus und Kurven, siehe [`automation`]. Ohne Kurven im Modus Read
    /// wird nichts geschrieben.
    #[serde(default, skip_serializing_if = "Automation::ist_leer")]
    pub automation: Automation,
}

impl Default for Kanal {
    fn default() -> Self {
        Kanal {
            lautstaerke_db: 0.0,
            pan: 0.0,
            stumm: false,
            solo: false,
            geraete: Vec::new(),
            sends: Vec::new(),
            ausgang: Ausgang::Master,
            automation: Automation::default(),
        }
    }
}

impl Kanal {
    pub fn master() -> Self {
        Kanal::default()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "art", content = "bus", rename_all = "snake_case")]
pub enum Ausgang {
    #[default]
    Master,
    /// ID eines Busses
    Bus(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Send {
    pub id: String,
    /// ID des Ziel-Busses
    pub ziel: String,
    pub pegel_db: f64,
    /// true = vor dem Fader abgreifen
    #[serde(default)]
    pub vor_fader: bool,
    #[serde(default)]
    pub aus: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpurArt {
    Audio,
    Midi,
}

/// Index in die Spurfarben der Oberfläche (Version F: 11 Farben, rot … grau).
pub type Farbe = u8;

/// Art einer Ordner-Spur (OSY-31, wie in Logic):
/// * `SummenStapel` (Standard): Der Ordner ist zugleich ein Summen-Bus mit eigenem Kanal
///   (Inserts, Sends, Fader, Pan, Automation). Seine Kinder summieren direkt in ihn.
/// * `OrdnerStapel`: Nur Zusammenklappen und gemeinsames Stumm/Solo; Kinder behalten ihre
///   eigenen Ausgänge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrdnerArt {
    #[default]
    SummenStapel,
    OrdnerStapel,
}

/// Eigenschaften einer Ordner-Spur (`Spur::ordner`, OSY-31).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrdnerInfo {
    #[serde(default)]
    pub art: OrdnerArt,
    #[serde(default)]
    pub eingeklappt: bool,
}

/// Eingefrorene Spur (OSY-32): vorgerenderte 32-Bit-WAV-Datei ersetzt Quelle/Instrument
/// (und optional Effekte) im Audio-Kern; Fader, Pan, Sends, M/S und Automation bleiben aktiv.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Eingefroren {
    pub sample: SampleVerweis,
    /// Start der eingefrorenen Spur in Schlägen (typisch 0,0)
    pub start_schlaege: f64,
    /// Ende der eingefrorenen Spur in Schlägen (inkl. Ausklang)
    pub ende_schlaege: f64,
    /// `true` = Instrument + Effekte eingefroren (Standard, wie Logic „Pre-Fader“);
    /// `false` = nur Quelle/Instrument eingefroren (Effekte bleiben live, wie Logic „Source Only“)
    #[serde(default = "wahr")]
    pub mit_effekten: bool,
}

/// Zusätzlicher Ausgangskanal eines Multi-Out-Instruments (OSY-34, z. B. Kontakt-Drums Out 3–4).
/// Hat einen eigenen Kanalzug (Inserts, Sends, Fader, Pan, M/S, Ausgang, Automation) und
/// nutzt im Shared Memory dieselben Neben-Busse wie Sidechains.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NebenAusgang {
    pub id: String,
    /// 0-basierter Index in den Neben-Ausgängen des Instruments (0 = Out 3–4, 1 = Out 5–6 …)
    pub bus: usize,
    pub name: String,
    #[serde(default)]
    pub farbe: Farbe,
    #[serde(default)]
    pub kanal: Kanal,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spur {
    pub id: String,
    pub name: String,
    pub art: SpurArt,
    #[serde(default)]
    pub farbe: Farbe,
    #[serde(default)]
    pub kanal: Kanal,
    /// Aufnahmebereit („R“ im Spurkopf)
    #[serde(default)]
    pub aufnahme: bool,
    /// Eingang mithören („I“ im Spurkopf, nur Audiospuren, wie in Logic)
    #[serde(default)]
    pub mithoeren: bool,
    /// Eigene Höhe der Spur im Arrangement in Punkten (bei senkrechtem Zoom 1).
    /// `None` = Standardhöhe. Nur Anzeige.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hoehe: Option<f32>,
    #[serde(default)]
    pub eingang: Eingang,
    #[serde(default)]
    pub clips: Vec<Clip>,
    /// Eingebautes Drum-Kit (OSY-26, nur MIDI-Spuren): natives Instrument der Engine, siehe
    /// [`muster::DrumKit`] und [`Spur::drumkit_aktiv`]. Ohne Kit wird nichts geschrieben.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drumkit: Option<DrumKit>,
    /// Eigene Notenskala für diese Spur (überschreibt `Projekt::tonart` im MIDI-Editor).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skala: Option<Notenskala>,
    /// Ordner-Spur (OSY-31: Summen-Stapel oder Ordner-Stapel). `None` = normale Spur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ordner: Option<OrdnerInfo>,
    /// ID der übergeordneten Ordner-Spur, falls diese Spur Kind eines Stapels ist (OSY-31).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eltern_id: Option<String>,
    /// Eingefrorene Spur (OSY-32): vorgerendertes Audio spart CPU/Plugins; `None` = live.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eingefroren: Option<Eingefroren>,
    /// Zusätzliche Ausgangskanäle eines Multi-Out-Instruments (OSY-34).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub neben_ausgaenge: Vec<NebenAusgang>,
    /// Spur im Arrangement verstecken (Logic Hide-Modus, OSY-225). Spielt klanglich,
    /// im Routing, in Bussen/Sends und beim Export vollständig weiter.
    #[serde(default, skip_serializing_if = "ist_falsch")]
    pub versteckt: bool,
}

/// Woher eine Spur bei der Aufnahme ihr Signal bekommt.
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "art", rename_all = "snake_case")]
pub enum Eingang {
    /// MIDI-Spur: alle MIDI-Eingänge; Audiospur: Eingang 1–2
    #[default]
    Standard,
    /// Audio: Eingangspaar ab Kanal `erster` (0-basiert), mono oder stereo
    Audio { erster: u16, stereo: bool },
    /// MIDI: nur ein bestimmter Port (Name), optional ein Kanal 1–16
    Midi { port: String, kanal: Option<u8> },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bus {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub farbe: Farbe,
    #[serde(default)]
    pub kanal: Kanal,
    /// Return-Bus (Hall, Delay …): jeder Kanal bekommt automatisch einen Send-Regler dafür
    /// (Stevens Entscheidung: Sends wie in Ableton, ein Regler je Return)
    #[serde(default)]
    pub ist_return: bool,
    /// Bus als eigene Spur im Arrangement einblenden (zum Automatisieren, OSY-64)
    #[serde(default, skip_serializing_if = "ist_falsch")]
    pub im_arrangement: bool,
}

// ---------------------------------------------------------------------------
// Clips
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub id: String,
    pub name: String,
    /// Start im Arrangement, Schläge
    pub position: f64,
    /// Länge im Arrangement, Schläge
    pub laenge: f64,
    /// eigene Farbe, sonst die der Spur
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub farbe: Option<Farbe>,
    #[serde(default)]
    pub stumm: bool,
    pub inhalt: ClipInhalt,
    /// Loop wie in Logic (OSY-11): Der Inhalt wiederholt sich über die ganze Länge, ohne
    /// kopiert zu werden. `None` = kein Loop.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schleife: Option<Schleife>,
}

/// Wiederholung eines Clips. Der Inhalt eines Durchgangs ist bei MIDI `[0, laenge)` der
/// Noten, bei Audio `laenge` Schläge ab `versatz_s` im Sample.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Schleife {
    /// Länge eines Durchgangs in Schlägen
    pub laenge: f64,
    /// Wo im ersten Durchgang der Clip beginnt (Schläge, `0 ≤ versatz < laenge`). Entsteht
    /// beim Teilen oder Kürzen am Anfang; der Inhalt bleibt dabei an seiner Stelle im Song.
    #[serde(default)]
    pub versatz: f64,
}

/// Kürzester Durchgang eines Loops in Schlägen (schützt vor endlos vielen Wiederholungen).
pub const MIN_DURCHGANG: f64 = 1.0 / 64.0;

/// Ein Stück eines Clips, das ohne Sprung im Inhalt spielt (ein Durchgang oder ein Teil davon).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Abschnitt {
    /// Anfang und Ende in Schlägen ab Clip-Anfang
    pub anfang: f64,
    pub ende: f64,
    /// Inhaltszeit am Anfang des Stücks (Schläge ab Anfang des Durchgangs)
    pub inhalt: f64,
    /// Nummer des Durchgangs (0 = der erste, im Arrangement der „echte“ Clip)
    pub durchgang: u32,
}

/// Iterator über die [`Abschnitt`]e eines Clips, ohne Speicherreservierung.
#[derive(Clone, Debug)]
pub struct Abschnitte {
    t: f64,
    ende: f64,
    laenge: f64,
    u: f64,
    n: u32,
}

/// Höchste Anzahl erzeugter Loop-Durchgänge je Clip (schützt vor OOM/Hängern bei extremen
/// Cliplängen wie `1e12` mit `MIN_DURCHGANG`).
pub const MAX_LOOP_ABSCHNITTE: u32 = 16_384;

impl Iterator for Abschnitte {
    type Item = Abschnitt;
    fn next(&mut self) -> Option<Abschnitt> {
        if !(self.t < self.ende - 1e-9) || self.n >= MAX_LOOP_ABSCHNITTE {
            return None;
        }
        let e = (self.t + (self.laenge - self.u)).min(self.ende);
        if !(e > self.t) {
            return None;
        }
        let a = Abschnitt { anfang: self.t, ende: e, inhalt: self.u, durchgang: self.n };
        self.t = e;
        self.u = 0.0;
        self.n += 1;
        Some(a)
    }
}

impl Clip {
    /// Gültiger Loop (Durchgang mindestens [`MIN_DURCHGANG`], Versatz im Durchgang) oder `None`.
    pub fn loop_werte(&self) -> Option<Schleife> {
        let s = self.schleife?;
        if !s.laenge.is_finite() || !s.versatz.is_finite() {
            return None;
        }
        let laenge = s.laenge.max(MIN_DURCHGANG);
        Some(Schleife { laenge, versatz: s.versatz.rem_euclid(laenge) })
    }

    /// Länge eines Durchgangs: mit Loop die Schleifenlänge, sonst die ganze Cliplänge.
    pub fn durchgang(&self) -> f64 {
        self.loop_werte().map(|s| s.laenge).unwrap_or(self.laenge)
    }

    /// Inhaltszeit (Schläge ab Anfang des Durchgangs bzw. des Clips) zur Clipzeit `t`.
    pub fn inhalt_bei(&self, t: f64) -> f64 {
        match self.loop_werte() {
            Some(s) => (t + s.versatz).rem_euclid(s.laenge),
            None => t,
        }
    }

    /// Stücke des Clips ohne Sprung im Inhalt: ohne Loop genau eins `(0, laenge, 0)`, mit Loop
    /// eins je (angeschnittenem) Durchgang.
    pub fn abschnitte(&self) -> Abschnitte {
        let ende = if self.laenge.is_finite() { self.laenge.max(0.0) } else { 0.0 };
        match self.loop_werte() {
            Some(s) => Abschnitte { t: 0.0, ende, laenge: s.laenge, u: s.versatz, n: 0 },
            None => Abschnitte { t: 0.0, ende, laenge: f64::INFINITY, u: 0.0, n: 0 },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "art", rename_all = "snake_case")]
pub enum ClipInhalt {
    Audio(AudioClip),
    Midi(MidiClip),
    /// Muster des Step-Sequencers (OSY-26): Verweis auf `Projekt::muster`, liegt auf MIDI-Spuren
    Muster(MusterClip),
}

/// Verweis auf ein Sample im Projekt – über den Inhalt, nicht über den Pfad.
/// Der ursprüngliche Dateiname bleibt nur zur Anzeige erhalten.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SampleVerweis {
    pub datei: String,
    pub inhalt: Inhalt,
    pub bytes: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum StretchModus {
    /// Signalsmith Stretch: Drums und alles Perkussive
    #[default]
    Rhythmisch,
    /// Rubber Band R3: Melodisches, und jede Tonhöhenänderung
    Tonal,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AudioClip {
    pub sample: SampleVerweis,
    /// Ab welcher Stelle im Sample der Clip beginnt, in Sekunden des Originals
    #[serde(default)]
    pub versatz_s: f64,
    /// Tempo, in dem das Sample aufgenommen ist. `None` = unbekannt, dann spielt der
    /// Clip in Originalgeschwindigkeit und folgt dem Projekttempo nicht.
    #[serde(default)]
    pub quell_tempo: Option<f64>,
    /// Clip folgt dem Projekttempo (nur mit `quell_tempo`)
    #[serde(default = "wahr")]
    pub folgt_tempo: bool,
    #[serde(default)]
    pub modus: StretchModus,
    /// Tonhöhe in Halbtönen, unabhängig vom Tempo
    #[serde(default)]
    pub halbtoene: f64,
    #[serde(default)]
    pub pegel_db: f64,
    /// Ein- und Ausblenden in Schlägen
    #[serde(default)]
    pub einblenden: f64,
    #[serde(default)]
    pub ausblenden: f64,
    /// Loopen, wenn der Clip länger ist als das Sample
    #[serde(default)]
    pub wiederholen: bool,
    /// Standard-Blende von 2 ms an den Clipkanten abschalten (eigene Blenden gehen immer vor)
    #[serde(default)]
    pub ohne_kantenblende: bool,
    /// Überblendung (OSY-54, Blende-Werkzeug wie Logics Crossfade): So viele Schläge klingt der
    /// Clip über sein Ende hinaus weiter, ausgeblendet zusammen mit `ausblenden`. Wirkt nur,
    /// wenn direkt am Ende ein anderer Audioclip derselben Spur beginnt.
    #[serde(default, skip_serializing_if = "ist_null")]
    pub ueber_ende: f64,
    /// Gegenstück am Anfang: So viele Schläge vor seinem Anfang setzt der Clip schon ein,
    /// eingeblendet zusammen mit `einblenden`. Wirkt nur, wenn direkt davor ein anderer
    /// Audioclip derselben Spur endet, und nur so weit, wie das Sample vor dem Versatz Ton hat.
    #[serde(default, skip_serializing_if = "ist_null")]
    pub ueber_anfang: f64,
    /// Biegung der Einblende (OSY-88, wie Logics Kurve): −1 hohl … +1 bauchig, 0 = gerade
    /// Linie. Siehe [`blendenkurve`]. Wirkt nur mit einer eigenen Blende (`einblenden` > 0, mit
    /// Überblendung über deren ganze Länge), nicht auf die 2-ms-Kantenblende.
    #[serde(default, skip_serializing_if = "ist_null")]
    pub einblenden_biegung: f64,
    /// Biegung der Ausblende, wie [`einblenden_biegung`](Self::einblenden_biegung).
    #[serde(default, skip_serializing_if = "ist_null")]
    pub ausblenden_biegung: f64,
    /// Flex Time (OSY-55) an. Je Clip wie der Stretch-Modus (Logic: Flex-Modus je Spur; bei
    /// OSYNTH sitzt der Modus schon am Clip). Aus = die Marker bleiben, wirken aber nicht.
    #[serde(default, skip_serializing_if = "nein")]
    pub flex: bool,
    /// Flex-Marker, siehe [`FlexAbbildung`]. Ohne Marker wird nichts geschrieben.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flex_marker: Vec<FlexMarker>,
    /// Nicht-destruktiv rückwärts abspielen (OSY-130).
    #[serde(default, skip_serializing_if = "nein")]
    pub rueckwaerts: bool,
}

fn nein(b: &bool) -> bool {
    !*b
}

// ---------------------------------------------------------------------------
// Blendenkurve (OSY-88): die eine Formel für Engine und Oberfläche
// ---------------------------------------------------------------------------

/// Stärkste Biegung einer Blende: Bei Biegung ±1 ist der Exponent der Kurve `1/BASIS` bzw.
/// `BASIS`. Mit 4 liegt die Wurzelkurve (gleiche Leistung) genau bei +0,5.
pub const BLENDE_BIEGUNG_BASIS: f64 = 4.0;

/// Biegung, bei der eine Überblendung mit gleicher Biegung auf beiden Seiten überall dieselbe
/// Leistung hat (ein² + aus² = 1, Pegel in der Mitte je −3 dB).
pub const BLENDE_GLEICHE_LEISTUNG: f64 = 0.5;

/// Biegung einer Blende auf den erlaubten Bereich bringen (−1 … +1, Unsinn = 0).
pub fn blende_biegung_begrenzen(biegung: f64) -> f64 {
    if biegung.is_finite() { biegung.clamp(-1.0, 1.0) } else { 0.0 }
}

/// Exponent der Blendenkurve zur Biegung: 1 = gerade Linie. Die Engine rechnet ihn einmal je
/// Clip aus, nicht je Sample.
pub fn blende_exponent(biegung: f64) -> f64 {
    let b = blende_biegung_begrenzen(biegung);
    if b == 0.0 { 1.0 } else { BLENDE_BIEGUNG_BASIS.powf(-b) }
}

/// Pegel einer Blende (0 … 1) beim Fortschritt `x` (0 = still, 1 = voller Pegel) mit dem
/// Exponenten aus [`blende_exponent`]. Exponent 1 liefert `x` unverändert: Gerade Blenden
/// klingen bitgleich wie vor OSY-88. Ohne Speicher, für den Audio-Thread.
#[inline]
pub fn blende_wert(x: f64, exponent: f64) -> f64 {
    if exponent == 1.0 { x } else { x.clamp(0.0, 1.0).powf(exponent) }
}

/// Verlauf einer Blende (OSY-88, eine Biegung je Blende wie in Logic): Pegel (0 … 1) beim
/// Fortschritt `x` der Blende (0 = still, 1 = voller Pegel; eine Ausblende läuft von 1 nach 0).
///
/// `biegung` 0 = gerade Linie, +1 bauchig (steigt erst steil, dann flach), −1 hohl (erst flach,
/// dann steil): die Potenzkurve `x^(4^−biegung)`. Bei +0,5 ist das `√x`.
///
/// **Die eine Formel** für die Engine (`osynth-engine`, `clips.rs`) und die Oberfläche
/// (Zeichnung der Blende und der Wellenform im Clip).
pub fn blendenkurve(x: f64, biegung: f64) -> f64 {
    blende_wert(x, blende_exponent(biegung))
}

/// Ein Flex-Marker (OSY-55): Die Stelle `quelle_s` des Originals (Sekunden ab Sample-Anfang)
/// liegt im Clip bei `ziel_s` (Sekunden „Clipinhalt“, also vor dem Dehnen auf das
/// Projekttempo). Ein Marker mit `quelle_s == ziel_s` ist ein Anker.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FlexMarker {
    pub quelle_s: f64,
    pub ziel_s: f64,
}

/// Kleinster Abstand zweier Flex-Marker in Sekunden (im Original und im Clip). Darunter
/// würde ein Bereich auf fast nichts gestaucht.
pub const FLEX_MIN_ABSTAND_S: f64 = 0.005;

/// Zeitabbildung eines Audioclips mit Flex (OSY-55): stückweise linear vom Original
/// (Sekunden ab Sample-Anfang) auf den Clipinhalt (Sekunden, davon zählt `versatz_s`).
///
/// * Fester Punkt am Anfang: Original 0 liegt bei Inhalt 0.
/// * Zwischen zwei Markern wird gleichmäßig gestreckt bzw. gestaucht.
/// * Hinter dem letzten Marker läuft das Original unverändert weiter (Steigung 1). Die
///   Bedienung legt beim Ziehen Anker an die Clipränder, deshalb verschiebt ein Marker nie
///   den Rest des Samples (wie in Logic, wo der Regionsrand als Anker wirkt).
///
/// Ohne wirksame Marker ist die Abbildung die Identität; alte Projekte klingen unverändert.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FlexAbbildung {
    /// streng steigend in `quelle_s` und `ziel_s`, ohne den festen Punkt (0, 0)
    pub punkte: Vec<FlexMarker>,
}

impl FlexAbbildung {
    /// Gültige Abbildung aus beliebigen Markern: sortiert nach `quelle_s`, unbrauchbare
    /// (NaN, negativ, zu dicht, nicht steigend) fallen weg.
    pub fn aus_markern(marker: &[FlexMarker]) -> FlexAbbildung {
        let mut m: Vec<FlexMarker> = marker
            .iter()
            .copied()
            .filter(|p| p.quelle_s.is_finite() && p.ziel_s.is_finite() && p.quelle_s > 0.0 && p.ziel_s > 0.0)
            .collect();
        m.sort_by(|a, b| a.quelle_s.total_cmp(&b.quelle_s));
        let mut punkte: Vec<FlexMarker> = Vec::with_capacity(m.len());
        let mut vor = FlexMarker { quelle_s: 0.0, ziel_s: 0.0 };
        for p in m {
            if p.quelle_s > vor.quelle_s + 1e-6 && p.ziel_s > vor.ziel_s + 1e-6 {
                punkte.push(p);
                vor = p;
            }
        }
        FlexAbbildung { punkte }
    }

    /// Verschiebt irgendein Marker etwas? Reine Anker zählen nicht.
    pub fn wirksam(&self) -> bool {
        self.punkte.iter().any(|p| (p.ziel_s - p.quelle_s).abs() > 1e-9)
    }

    /// Stückweise Abschnitte `(quelle_von, quelle_bis, ziel_von, ziel_bis)`; der letzte reicht
    /// bis `f64::INFINITY` (Steigung 1).
    pub fn abschnitte(&self) -> Vec<(f64, f64, f64, f64)> {
        let mut v = Vec::with_capacity(self.punkte.len() + 1);
        let mut vor = FlexMarker { quelle_s: 0.0, ziel_s: 0.0 };
        for p in &self.punkte {
            v.push((vor.quelle_s, p.quelle_s, vor.ziel_s, p.ziel_s));
            vor = *p;
        }
        v.push((vor.quelle_s, f64::INFINITY, vor.ziel_s, f64::INFINITY));
        v
    }

    /// Original → Clipinhalt.
    pub fn ziel(&self, quelle_s: f64) -> f64 {
        if quelle_s.is_nan() {
            return f64::NAN;
        }
        let i = self.punkte.partition_point(|p| p.quelle_s <= quelle_s);
        let vor = if i == 0 {
            FlexMarker { quelle_s: 0.0, ziel_s: 0.0 }
        } else {
            self.punkte[i - 1]
        };
        if let Some(p) = self.punkte.get(i) {
            let f = (p.ziel_s - vor.ziel_s) / (p.quelle_s - vor.quelle_s);
            vor.ziel_s + (quelle_s - vor.quelle_s) * f
        } else {
            vor.ziel_s + (quelle_s - vor.quelle_s)
        }
    }

    /// Clipinhalt → Original (Umkehrung von [`ziel`](Self::ziel)).
    pub fn quelle(&self, ziel_s: f64) -> f64 {
        if ziel_s.is_nan() {
            return f64::NAN;
        }
        let i = self.punkte.partition_point(|p| p.ziel_s <= ziel_s);
        let vor = if i == 0 {
            FlexMarker { quelle_s: 0.0, ziel_s: 0.0 }
        } else {
            self.punkte[i - 1]
        };
        if let Some(p) = self.punkte.get(i) {
            let f = (p.quelle_s - vor.quelle_s) / (p.ziel_s - vor.ziel_s);
            vor.quelle_s + (ziel_s - vor.ziel_s) * f
        } else {
            vor.quelle_s + (ziel_s - vor.ziel_s)
        }
    }

    /// Dehnung an der Stelle `ziel_s` des Inhalts (Inhalt / Original, 1 = unverändert).
    pub fn dehnung_bei(&self, ziel_s: f64) -> f64 {
        if ziel_s.is_nan() {
            return 1.0;
        }
        let i = self.punkte.partition_point(|p| p.ziel_s <= ziel_s);
        let Some(p) = self.punkte.get(i) else {
            return 1.0;
        };
        let vor = if i == 0 {
            FlexMarker { quelle_s: 0.0, ziel_s: 0.0 }
        } else {
            self.punkte[i - 1]
        };
        (p.ziel_s - vor.ziel_s) / (p.quelle_s - vor.quelle_s)
    }
}

fn wahr() -> bool {
    true
}

fn ist_null(x: &f64) -> bool {
    *x == 0.0
}

#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct MidiClip {
    pub noten: Vec<Note>,
    /// Regler neben den Noten (OSY-24): CC, Pitchbend, Kanal-Aftertouch, siehe `midi_regler`.
    /// Ohne Regler wird nichts geschrieben.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub regler: Vec<ReglerSpur>,
    /// Eigene Notenskala für diesen Clip (überschreibt Spur- und Projektskala im MIDI-Editor).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skala: Option<Notenskala>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Note {
    /// MIDI-Notennummer, 60 = C3 (Logic-Zählung)
    pub tonhoehe: u8,
    /// Schläge ab Clip-Anfang
    pub start: f64,
    /// Schläge
    pub laenge: f64,
    /// 1…127
    pub anschlag: u8,
    #[serde(default)]
    pub kanal: u8,
    /// Einzelnote im MIDI-Editor stummgeschaltet (OSY-133): ausgegraut, wird nicht abgespielt
    #[serde(default, skip_serializing_if = "nein")]
    pub stumm: bool,
}

// ---------------------------------------------------------------------------
// Plugins
// ---------------------------------------------------------------------------

// Eigene Geräte von OSYNTH (OSY-29, OSY-58, OSY-99): Einstellungen und Parameter
pub mod geraete;
pub mod sampler;
// OSY-106: Clipper, Transient-Shaper, Dreiband-Kompressor auf- und abwärts
pub mod klein;
// OSY-112: L-Faux (Kurvenformer, Trance-Gate, Filter- & Pan-Modulator)
pub mod lfo;
// OSY-124: OSYNTH Raumhall (Flaggschiff-Reverb)
pub mod reverb;
// OSY-125: OSYNTH Echo (Flaggschiff-Delay)
pub mod delay;
// OSY-139: Modulations-FX (Chorus, Flanger & Phaser)
pub mod modulation;
pub mod chorus;
pub mod flanger;
pub mod phaser;
// OSY-111: OSYNTH Analyse (Modulares Metering- & Visualisierungs-Plugin)
pub mod analyse;
pub use analyse::{
    ANALYSE_KENNUNG, ANALYSE_NAME, ANALYSE_WERKS_GRUPPEN, ANALYSE_WERKS_PRESETS, AnalyseAbhoeren,
    AnalyseEinstellung, AnalyseLayout, AnalyseModul, AnalyseRackBreite, AnalyseWerksPresetInfo,
    GoniometerModus, GoniometerTrail, LautheitZiel, OszilloskopKanal, OszilloskopModus,
    OszilloskopTeilung, SpektrogrammQuelle, SpektrumAbfall, SpektrumFft, SpektrumGlaettung,
    SpektrumKanal, SpektrumNeigung, analyse_param, analyse_werks_preset,
};
pub use modulation::ModNote;
pub use chorus::{
    CHORUS_KENNUNG, CHORUS_NAME, CHORUS_WERKS_GRUPPEN, CHORUS_WERKS_PRESETS, ChorusCharakter, ChorusEinstellung,
    ChorusModus, ChorusWerksPresetInfo, chorus_param, chorus_werks_preset,
};
pub use flanger::{
    FLANGER_KENNUNG, FLANGER_NAME, FLANGER_TZF_LATENZ_S, FLANGER_WERKS_GRUPPEN, FLANGER_WERKS_PRESETS,
    FlangerEinstellung, FlangerModus, FlangerWerksPresetInfo, flanger_param, flanger_werks_preset,
};
pub use phaser::{
    PHASER_KENNUNG, PHASER_NAME, PHASER_WERKS_GRUPPEN, PHASER_WERKS_PRESETS, PhaserCharakter, PhaserEinstellung,
    PhaserModus, PhaserWerksPresetInfo, phaser_param, phaser_werks_preset,
};
pub use klein::{
    AUFAB_BAENDER, AUFAB_BAND_NAMEN, AUFAB_KENNUNG, AUFAB_NAME, AUFAB_TRENNUNG_HZ, AufAbBand, AufAbEinstellung, CLIPPER_KENNUNG, ClipEinstellung, ClipUeberabtastung, TRANSIENT_ATTACK_MAX_DB,
    TRANSIENT_KENNUNG, TRANSIENT_SUSTAIN_MAX_DB, TransientEinstellung, aufab_param, clip_kennlinie, clip_param, transient_param,
};
pub use lfo::{
    LFO_KENNUNG, LFO_MAX_PUNKTE, LFO_NAME, LFO_WERKS_GRUPPEN, LFO_WERKS_PRESETS, LfoEinstellung, LfoFilterTyp, LfoPunkt, LfoRate, LfoTriggerModus,
    LfoWerksPresetInfo, lfo_krumm_aus_mitte, lfo_kurve_bereinigen, lfo_kurve_wert, lfo_kurve_wert_geklemmt, lfo_param, lfo_preset_kanonisch,
    lfo_segment_faktor, lfo_swing_phase, lfo_werks_preset,
};
pub use reverb::{
    REVERB_KENNUNG, REVERB_NAME, REVERB_WERKS_GRUPPEN, REVERB_WERKS_PRESETS, ReverbAera, ReverbEinstellung, ReverbModus, ReverbPreDelayNote,
    ReverbShimmerIntervall, ReverbWerksPresetInfo, reverb_param, reverb_werks_preset,
};
pub use delay::{
    DELAY_KENNUNG, DELAY_NAME, DELAY_WERKS_GRUPPEN, DELAY_WERKS_PRESETS, DelayCharakter, DelayEinstellung, DelayNote, DelayStereoModus,
    DelayWerksPresetInfo, DelayZeitWechsel, delay_param, delay_werks_preset,
};
pub use geraete::{
    AutoGain, DynAusloeser, DynModus, DynQuelle, EIGEN_HERSTELLER, EQ_ANALYZER_ABFALL, EQ_ANALYZER_BEREICHE, EQ_ANALYZER_NEIGUNGEN, EQ_ANALYZER_PUNKTE, EQ_BAENDER,
    EQ_CHARAKTER_LATENZ, EQ_FLANKEN, EQ_KENNUNG, EQ_LINEAR_BLOCK, EQ_NATUERLICH_LATENZ, EQ_STAND, EQ_STAND_R521, EigenArt, EigenGeraet, EqAnalyzer, EqAufloesung, EqBezugsspektrum,
    EQ_GUETE_SHELF, EqBalanceArt, EqBand, EqCharakter, EqEinstellung, EqGueteZaehlung, EqKanal, EqPhasenmodus, EqTyp, eq_latenz, eq_raten_faktor, eq_spektral_fenster,
    eq_wirksame_flanke,
    Erkennung, KOMP_KENNUNG, KompAnzeige, KompEinstellung, KompSeite, KompTyp, LIMITER_KENNUNG, LimiterAnsicht, LimiterAnzeigeart, LimiterDither, LimiterDitherForm, LimiterEinstellung, LimiterLautheit, LimiterMassstab,
    LimiterLautheitsSkala, LimiterLautheitsZeit, LimiterLautheitsZiel, LimiterStil, LimiterUeberabtastung, MB_BAENDER, MB_NAME, MULTIBAND_KENNUNG, MbArt, MbBand, MB_ANZEIGEBEREICHE, MbAnsicht, MbEinstellung, MbKanal, MbModus, MbUeberabtastung, Messart, ParamBereich,
    ParamBeschreibung, ParamEinheit, ParamSkala, SAMPLER_KENNUNG, ScFilterTyp, UnbekanntesEigenGeraet, Verzerrung, WERKZEUG_KENNUNG, WerkzeugEinstellung, eq_param, komp_param, limiter_param,
    multiband_param, param_automatisierbar, param_bereich, param_name, sampler_param, werkzeug_param,
};
pub use sampler::{
    AufnahmeStart, FlexSpeed, HuellkurvenModus, ImportArt, LfoModus, LfoSyncRate, LfoWelle, LoopModus, ModQuelle, ModSlot, ModZiel, PolyphonieWahl,
    SAMPLER_MAX_STIMMEN, SAMPLER_MOD_SLOTS, SamplerEinstellung, SamplerFilterTyp, SamplerHuellkurve, SamplerLfo, SamplerModus, SliceArt, SliceRaster,
    SnapModus, WiedergabeRichtung, notenname,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PluginFormat {
    #[serde(rename = "CLAP")]
    Clap,
    #[serde(rename = "VST3")]
    Vst3,
    /// Eigenes Gerät von OSYNTH (OSY-29): läuft in der Engine, Einstellungen in `Plugin::eigen`
    #[serde(rename = "OSYNTH")]
    Eigen,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Plugin {
    /// Stabile ID dieser Plugin-Instanz auf dem Kanal
    pub id: String,
    pub format: PluginFormat,
    /// Pfad zum Bundle (`~/.vst3/Serum2.vst3`, `~/.clap/…clap`). `~` wird beim Laden ersetzt.
    #[serde(default)]
    pub pfad: String,
    /// CLAP-ID bzw. VST3-Klassen-ID (hex)
    pub plugin_id: String,
    pub name: String,
    #[serde(default)]
    pub hersteller: String,
    /// true = Instrument (bekommt Noten), false = Effekt
    #[serde(default)]
    pub instrument: bool,
    #[serde(default)]
    pub umgangen: bool,
    /// Letzter bekannter Stand der Parameter (für Vergleich und Makros, Werte normiert 0…1)
    #[serde(default)]
    pub parameter: Vec<Parameter>,
    /// Makroregler in der Geräte-Kette (bis zu 8), je auf einen Plugin-Parameter
    #[serde(default)]
    pub makros: Vec<Makro>,
    /// Opaker Zustand, den das Plugin selbst speichert, als Objekt im Projektspeicher
    #[serde(default)]
    pub zustand: Option<Inhalt>,
    /// Sidechain-Quellen (OSY-1): Spuren und Busse, deren Signal summiert in den ersten
    /// Neben-Eingang des Plugins geht (VST3 Aux-Eingangsbus, CLAP Neben-Eingangsport).
    /// Leer = kein Sidechain. Hat das Plugin keinen Neben-Eingang, bleibt die Liste wirkungslos.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sidechain: Vec<SidechainQuelle>,
    /// Einstellungen eines eigenen Geräts (OSY-29, `format == PluginFormat::Eigen`). Bei
    /// fremden Plugins `None`. `parameter` und `zustand` bleiben bei eigenen Geräten leer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eigen: Option<EigenGeraet>,
}

/// Eine Sidechain-Quelle eines Plugins.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SidechainQuelle {
    /// ID einer Spur oder eines Busses (der Master ist keine Quelle)
    pub kanal: String,
    /// Wo im Kanal das Signal abgegriffen wird
    #[serde(default)]
    pub abgriff: Abgriff,
}

/// Abgriff einer Sidechain-Quelle im Kanal der Quelle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Abgriff {
    /// Vor den Effekten: Clips und Eingang, bei MIDI-Spuren hinter dem Instrument.
    /// Stumm und Fader wirken nicht.
    VorEffekten,
    /// Hinter der Geräte-Kette, vor Fader und Pan. Stumm wirkt nicht (Geisterspur möglich,
    /// wie „Post FX“ in Ableton).
    #[default]
    VorFader,
    /// Hinter Fader, Pan und Stumm (wie „Post Mixer“ in Ableton).
    NachFader,
}

impl Abgriff {
    pub const ALLE: [Abgriff; 3] = [Abgriff::VorEffekten, Abgriff::VorFader, Abgriff::NachFader];

    /// Klartext für Menüs und den Versionsvergleich.
    pub fn text(self) -> &'static str {
        match self {
            Abgriff::VorEffekten => "vor den Effekten",
            Abgriff::VorFader => "vor dem Fader",
            Abgriff::NachFader => "nach dem Fader",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Parameter {
    /// Parameter-ID des Plugins (CLAP `clap_id`, VST3 `ParamID`)
    pub id: u32,
    pub name: String,
    /// normiert 0…1
    pub wert: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Makro {
    pub name: String,
    pub param_id: u32,
}

// ---------------------------------------------------------------------------
// Helfer
// ---------------------------------------------------------------------------

impl Projekt {
    pub fn neu(titel: &str, tempo: f64) -> Self {
        Projekt {
            format: FORMAT,
            titel: titel.into(),
            tempo,
            taktart: Taktart::default(),
            tonart: None,
            loop_bereich: LoopBereich::default(),
            metronom: Metronom::default(),
            marker: Vec::new(),
            spuren: Vec::new(),
            busse: Vec::new(),
            master: Kanal::master(),
            master_im_arrangement: false,
            versteckte_spuren_ausblenden: false,
            muster: Vec::new(),
            tempo_punkte: Vec::new(),
            taktwechsel: Vec::new(),
            varispeed: Varispeed::default(),
        }
    }

    pub fn spur_hinzufuegen(&mut self, name: &str, art: SpurArt) -> &mut Spur {
        let farbe = (self.spuren.len() % 11) as Farbe;
        self.spuren.push(Spur {
            id: neue_id("spur"),
            name: name.into(),
            art,
            farbe,
            kanal: Kanal::default(),
            aufnahme: false,
            mithoeren: false,
            hoehe: None,
            eingang: Eingang::Standard,
            clips: Vec::new(),
            drumkit: None,
            skala: None,
            ordner: None,
            eltern_id: None,
            eingefroren: None,
            neben_ausgaenge: Vec::new(),
            versteckt: false,
        });
        self.spuren.last_mut().expect("gerade angelegt")
    }

    pub fn bus_hinzufuegen(&mut self, name: &str) -> &mut Bus {
        self.busse.push(Bus {
            id: neue_id("bus"),
            name: name.into(),
            farbe: 9,
            kanal: Kanal::default(),
            ist_return: false,
            im_arrangement: false,
        });
        self.busse.last_mut().expect("gerade angelegt")
    }

    pub fn spur(&self, id: &str) -> Option<&Spur> {
        self.spuren.iter().find(|s| s.id == id)
    }

    pub fn spur_mut(&mut self, id: &str) -> Option<&mut Spur> {
        self.spuren.iter_mut().find(|s| s.id == id)
    }

    pub fn spur_nach_name(&self, name: &str) -> Option<&Spur> {
        self.spuren.iter().find(|s| s.name == name)
    }

    pub fn bus(&self, id: &str) -> Option<&Bus> {
        self.busse.iter().find(|b| b.id == id)
    }

    /// Bus löschen (OSY-12). Was auf ihn zeigt, fällt sauber zurück: Ausgänge gehen auf den
    /// Master, Sends und Sidechain-Quellen auf ihn verschwinden. Gibt den Bus zurück.
    pub fn bus_entfernen(&mut self, id: &str) -> Option<Bus> {
        let i = self.busse.iter().position(|b| b.id == id)?;
        let bus = self.busse.remove(i);
        let reinigen = |k: &mut Kanal| {
            if k.ausgang == Ausgang::Bus(id.to_string()) {
                k.ausgang = Ausgang::Master;
            }
            k.sends.retain(|s| s.ziel != id);
            for g in k.geraete.iter_mut() {
                g.sidechain.retain(|q| q.kanal != id);
            }
        };
        for s in &mut self.spuren {
            reinigen(&mut s.kanal);
            if let Some(kit) = &mut s.drumkit {
                for kl in &mut kit.klaenge {
                    reinigen(&mut kl.kanal);
                }
            }
            for na in &mut s.neben_ausgaenge {
                reinigen(&mut na.kanal);
            }
        }
        for b in &mut self.busse {
            reinigen(&mut b.kanal);
        }
        reinigen(&mut self.master);
        Some(bus)
    }

    /// Drum-Kit-Klang nach Spur-ID und Klang-ID finden (OSY-91).
    pub fn kit_klang(&self, spur_id: &str, klang_id: &str) -> Option<&Klang> {
        self.spur(spur_id)?.drumkit_aktiv()?.klaenge.iter().find(|k| k.id == klang_id)
    }

    pub fn kit_klang_mut(&mut self, spur_id: &str, klang_id: &str) -> Option<&mut Klang> {
        let s = self.spur_mut(spur_id)?;
        if s.art != SpurArt::Midi || s.kanal.geraete.iter().any(|g| g.instrument) {
            return None;
        }
        s.drumkit.as_mut()?.klaenge.iter_mut().find(|k| k.id == klang_id)
    }

    /// Multi-Out-Neben-Ausgang nach Spur-ID und Ausgangs-ID finden (OSY-34).
    pub fn neben_ausgang(&self, spur_id: &str, ausgang_id: &str) -> Option<&NebenAusgang> {
        self.spur(spur_id)?.neben_ausgaenge.iter().find(|a| a.id == ausgang_id)
    }

    pub fn neben_ausgang_mut(&mut self, spur_id: &str, ausgang_id: &str) -> Option<&mut NebenAusgang> {
        self.spur_mut(spur_id)?.neben_ausgaenge.iter_mut().find(|a| a.id == ausgang_id)
    }

    /// Alle Plugins des Projekts (Kanal-ID, Plugin); der Master hat die ID „master“,
    /// Drum-Kit-Zeilenkanäle ihre `Klang::id` (OSY-91), Multi-Out-Kanäle ihre `NebenAusgang::id` (OSY-34).
    pub fn plugins(&self) -> impl Iterator<Item = (&str, &Plugin)> {
        let spuren = self.spuren.iter().map(|s| (s.id.as_str(), &s.kanal));
        let kit_zeilen = self
            .spuren
            .iter()
            .filter_map(|s| s.drumkit_aktiv())
            .flat_map(|kit| kit.klaenge.iter().map(|k| (k.id.as_str(), &k.kanal)));
        let neben = self.spuren.iter().flat_map(|s| s.neben_ausgaenge.iter().map(|a| (a.id.as_str(), &a.kanal)));
        let busse = self.busse.iter().map(|b| (b.id.as_str(), &b.kanal));
        spuren
            .chain(kit_zeilen)
            .chain(neben)
            .chain(busse)
            .chain(std::iter::once(("master", &self.master)))
            .flat_map(|(id, k)| k.geraete.iter().map(move |g| (id, g)))
    }

    /// Sekunden ab Songanfang → Schläge (über die Tempo-Karte).
    pub fn schlaege(&self, sekunden: f64) -> f64 {
        self.zeitkarte().schlag(sekunden)
    }

    /// Schläge → Sekunden ab Songanfang (über die Tempo-Karte).
    pub fn sekunden(&self, schlaege: f64) -> f64 {
        self.zeitkarte().sekunde(schlaege)
    }

    /// Ende des letzten Clips in Schlägen (0 bei leerem Projekt).
    pub fn ende(&self) -> f64 {
        self.spuren
            .iter()
            .flat_map(|s| s.clips.iter())
            .map(|c| c.position + c.laenge)
            .fold(0.0, f64::max)
    }

    /// Alle Sample-Verweise des Projekts: Audioclips, Drum-Kits (OSY-26), eingefrorene Spuren
    /// (OSY-32) und eigene Sampler-Instrumente (OSY-99).
    pub fn samples(&self) -> impl Iterator<Item = (&Spur, &SampleVerweis)> {
        self.spuren.iter().flat_map(|s| {
            let clips = s.clips.iter().filter_map(move |c| match &c.inhalt {
                ClipInhalt::Audio(a) => Some((s, &a.sample)),
                ClipInhalt::Midi(_) | ClipInhalt::Muster(_) => None,
            });
            let kit = s.drumkit.iter().flat_map(move |k| k.klaenge.iter().map(move |k| (s, &k.sample)));
            let freeze = s.eingefroren.iter().map(move |e| (s, &e.sample));
            let sampler = s.kanal.geraete.iter().filter_map(move |g| match &g.eigen {
                Some(EigenGeraet::Sampler(sm)) => sm.sample.as_ref().map(|sv| (s, sv)),
                _ => None,
            });
            clips.chain(kit).chain(freeze).chain(sampler)
        })
    }

    /// Alle Kanäle mit Anzeigenamen: Spuren, aktive Drum-Kit-Zeilen, Multi-Out-Kanäle, Busse, Master.
    pub fn kanaele(&self) -> impl Iterator<Item = (&str, &Kanal)> {
        let spuren = self.spuren.iter().map(|s| (s.name.as_str(), &s.kanal));
        let kit_zeilen = self
            .spuren
            .iter()
            .filter_map(|s| s.drumkit_aktiv())
            .flat_map(|kit| kit.klaenge.iter().map(|k| (k.name.as_str(), &k.kanal)));
        let neben = self.spuren.iter().flat_map(|s| s.neben_ausgaenge.iter().map(|a| (a.name.as_str(), &a.kanal)));
        spuren
            .chain(kit_zeilen)
            .chain(neben)
            .chain(self.busse.iter().map(|b| (b.name.as_str(), &b.kanal)))
            .chain(std::iter::once(("Master", &self.master)))
    }

    /// Alle Kanäle mit ihrer ID: Spuren, aktive Drum-Kit-Zeilen, Multi-Out-Kanäle, Busse und `"master"`.
    pub fn kanaele_mit_id(&self) -> impl Iterator<Item = (&str, &Kanal)> {
        let spuren = self.spuren.iter().map(|s| (s.id.as_str(), &s.kanal));
        let kit_zeilen = self
            .spuren
            .iter()
            .filter_map(|s| s.drumkit_aktiv())
            .flat_map(|kit| kit.klaenge.iter().map(|k| (k.id.as_str(), &k.kanal)));
        let neben = self.spuren.iter().flat_map(|s| s.neben_ausgaenge.iter().map(|a| (a.id.as_str(), &a.kanal)));
        spuren
            .chain(kit_zeilen)
            .chain(neben)
            .chain(self.busse.iter().map(|b| (b.id.as_str(), &b.kanal)))
            .chain(std::iter::once(("master", &self.master)))
    }

    /// Alle Kanäle veränderlich: Spuren, Drum-Kit-Zeilen (OSY-91), Multi-Out-Kanäle (OSY-34),
    /// Busse und Master.
    pub fn kanaele_mut(&mut self) -> impl Iterator<Item = &mut Kanal> {
        let spuren = self.spuren.iter_mut().flat_map(|s| {
            let kit = s.drumkit.iter_mut().flat_map(|k| k.klaenge.iter_mut().map(|kl| &mut kl.kanal));
            let neben = s.neben_ausgaenge.iter_mut().map(|a| &mut a.kanal);
            std::iter::once(&mut s.kanal).chain(kit).chain(neben)
        });
        spuren
            .chain(self.busse.iter_mut().map(|b| &mut b.kanal))
            .chain(std::iter::once(&mut self.master))
    }

    /// Alle abgelegten Plugin-Zustände des Projekts (Kanalname, Plugin, Inhalt).
    pub fn zustaende(&self) -> impl Iterator<Item = (&str, &Plugin, &Inhalt)> {
        self.kanaele().flat_map(|(name, k)| {
            k.geraete
                .iter()
                .filter_map(move |p| p.zustand.as_ref().map(|z| (name, p, z)))
        })
    }

    /// Wirksame Notenskala aus `Projekt::tonart` (falls gesetzt und erkennbar).
    pub fn projekt_skala(&self) -> Option<Notenskala> {
        self.tonart.as_deref().and_then(Notenskala::aus_tonart)
    }

    /// Wirksame Notenskala für einen MIDI-Clip: Clip-Skala > Spur-Skala > Projekt-Tonart.
    pub fn notenskala_fuer_clip(&self, clip_id: &str) -> Option<Notenskala> {
        for s in &self.spuren {
            if let Some(c) = s.clips.iter().find(|c| c.id == clip_id) {
                let clip_sk = match &c.inhalt {
                    ClipInhalt::Midi(m) => m.skala,
                    _ => None,
                };
                return clip_sk.or(s.skala).or_else(|| self.projekt_skala());
            }
        }
        self.projekt_skala()
    }

    /// Gut lesbares JSON. Gleiche Projekte ergeben byte-gleiches JSON.
    pub fn als_json(&self) -> String {
        let mut s = serde_json::to_string_pretty(self).expect("Projekt ist immer serialisierbar");
        s.push('\n');
        s
    }

    /// Wie [`als_json`](Self::als_json), prüft aber zusätzlich beim Serialisieren, dass kein
    /// `f32`/`f64`-Feld unlesbares `NaN`/`Inf` (das `serde_json` still als `null` schriebe)
    /// enthält. Erzeugt byte-gleiches JSON zu [`als_json`](Self::als_json), ohne das Dokument
    /// ein zweites Mal parsen zu müssen.
    pub fn als_json_geprueft(&self) -> Result<String, String> {
        let mut buf = Vec::new();
        let mut json_ser = serde_json::Serializer::pretty(&mut buf);
        self.serialize(EndlichPruefer(&mut json_ser)).map_err(|e| {
            format!("Projekt enthält ungültige Werte (z. B. NaN/Inf) und wäre nicht wieder lesbar: {e}")
        })?;
        buf.push(b'\n');
        String::from_utf8(buf).map_err(|e| format!("Ungültiges UTF-8 im Projekt-JSON: {e}"))
    }

    pub fn aus_json(text: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(text)
    }

    // --- Ordner-Spuren (OSY-31) ---

    /// Übergeordnete Ordner-Spur (nur gültig, wenn sie existiert und selbst ein Ordner ist).
    pub fn ordner_eltern(&self, spur: &Spur) -> Option<&Spur> {
        let eid = spur.eltern_id.as_deref()?;
        if eid == spur.id {
            return None;
        }
        self.spur(eid).filter(|e| e.ist_ordner())
    }

    /// Übergeordneter Summen-Stapel (in den diese Spur ihr Audio summiert).
    pub fn summen_eltern(&self, spur: &Spur) -> Option<&Spur> {
        self.ordner_eltern(spur).filter(|e| e.ist_summen_stapel())
    }

    /// Alle direkten Kinder einer Ordner-Spur in Projektreihenfolge.
    pub fn ordner_kinder(&self, ordner_id: &str) -> Vec<&Spur> {
        self.spuren.iter().filter(|s| s.eltern_id.as_deref() == Some(ordner_id)).collect()
    }

    /// Ist die Spur sichtbar (kein Vorfahre eingeklappt)? Schützt sich vor Zyklen.
    pub fn spur_sichtbar(&self, spur_id: &str) -> bool {
        let mut akt = self.spur(spur_id);
        let mut schritte = 0usize;
        while let Some(s) = akt {
            if schritte > self.spuren.len() {
                break;
            }
            schritte += 1;
            let Some(eltern) = self.ordner_eltern(s) else { break };
            if eltern.ordner.as_ref().is_some_and(|o| o.eingeklappt) {
                return false;
            }
            akt = Some(eltern);
        }
        true
    }

    /// Ist die Spur im Arrangement sichtbar (OSY-225)? Berücksichtigt sowohl eingeklappte
    /// Ordner (`spur_sichtbar`) als auch den globalen Hide-Modus (`versteckte_spuren_ausblenden`).
    /// Versteckt man einen Ordner/Summen-Stapel, werden dessen Kinder im Arrangement mit ausgeblendet.
    /// Im Mixer, Routing, Audio-Kern und Export bleiben versteckte Spuren vollständig aktiv.
    pub fn spur_im_arrangement_sichtbar(&self, spur_id: &str) -> bool {
        if !self.spur_sichtbar(spur_id) {
            return false;
        }
        if !self.versteckte_spuren_ausblenden {
            return true;
        }
        let mut akt = self.spur(spur_id);
        let mut schritte = 0usize;
        while let Some(s) = akt {
            if s.versteckt {
                return false;
            }
            if schritte > self.spuren.len() {
                break;
            }
            schritte += 1;
            akt = self.ordner_eltern(s);
        }
        true
    }

    /// Anzahl der zum Verstecken markierten Spuren (`Spur::versteckt`, OSY-225).
    pub fn anzahl_versteckter_spuren(&self) -> usize {
        self.spuren.iter().filter(|s| s.versteckt).count()
    }

    /// Ordner- oder Summen-Stapel aus den gewählten Spuren anlegen (OSY-31, Standard:
    /// `OrdnerArt::SummenStapel`). Der Stapel landet direkt über der ersten gewählten Spur;
    /// alle gewählten Nicht-Ordner-Spuren werden zusammenhängend darunter eingehängt.
    /// Liefert die ID der neuen Ordner-Spur.
    pub fn ordner_anlegen(&mut self, spur_ids: &[String], art: OrdnerArt) -> Option<String> {
        let mut indizes: Vec<usize> = self
            .spuren
            .iter()
            .enumerate()
            .filter(|(_, s)| !s.ist_ordner() && spur_ids.iter().any(|id| id == &s.id))
            .map(|(i, _)| i)
            .collect();
        if indizes.is_empty() {
            return None;
        }
        let einfuege_pos = indizes[0];
        let farbe = self.spuren[einfuege_pos].farbe;
        let prefix = match art {
            OrdnerArt::SummenStapel => "Stapel",
            OrdnerArt::OrdnerStapel => "Ordner",
        };
        let mut nr = self.spuren.iter().filter(|s| s.ist_ordner()).count() + 1;
        while self.spuren.iter().any(|s| s.name == format!("{prefix} {nr}")) {
            nr += 1;
        }
        let ordner_id = neue_id("ordner");
        let ordner_spur = Spur {
            id: ordner_id.clone(),
            name: format!("{prefix} {nr}"),
            art: SpurArt::Audio,
            farbe,
            kanal: Kanal::default(),
            aufnahme: false,
            mithoeren: false,
            hoehe: None,
            eingang: Eingang::Standard,
            clips: Vec::new(),
            drumkit: None,
            skala: None,
            ordner: Some(OrdnerInfo { art, eingeklappt: false }),
            eltern_id: None,
            eingefroren: None,
            neben_ausgaenge: Vec::new(),
            versteckt: false,
        };
        // Gewählte Spuren in ursprünglicher Reihenfolge herausziehen
        indizes.sort_unstable();
        let mut kinder = Vec::with_capacity(indizes.len());
        for &idx in indizes.iter().rev() {
            let mut s = self.spuren.remove(idx);
            s.eltern_id = Some(ordner_id.clone());
            kinder.push(s);
        }
        kinder.reverse();
        let pos = einfuege_pos.min(self.spuren.len());
        self.spuren.insert(pos, ordner_spur);
        for (off, k) in kinder.into_iter().enumerate() {
            self.spuren.insert(pos + 1 + off, k);
        }
        Some(ordner_id)
    }

    /// Ordner-Spur auflösen: Kinder werden wieder eigenständige Spuren (mit ihren ursprünglichen
    /// Ausgängen), die Ordner-Spur wird entfernt und Sidechains darauf bereinigt.
    pub fn ordner_aufloesen(&mut self, ordner_id: &str) -> bool {
        let Some(pos) = self.spuren.iter().position(|s| s.id == ordner_id && s.ist_ordner()) else {
            return false;
        };
        self.spuren.remove(pos);
        for s in &mut self.spuren {
            if s.eltern_id.as_deref() == Some(ordner_id) {
                s.eltern_id = None;
            }
            for g in &mut s.kanal.geraete {
                g.sidechain.retain(|q| q.kanal != ordner_id);
            }
            if let Some(kit) = &mut s.drumkit {
                for kl in &mut kit.klaenge {
                    for g in &mut kl.kanal.geraete {
                        g.sidechain.retain(|q| q.kanal != ordner_id);
                    }
                }
            }
            for na in &mut s.neben_ausgaenge {
                for g in &mut na.kanal.geraete {
                    g.sidechain.retain(|q| q.kanal != ordner_id);
                }
            }
        }
        for b in &mut self.busse {
            for g in &mut b.kanal.geraete {
                g.sidechain.retain(|q| q.kanal != ordner_id);
            }
        }
        for g in &mut self.master.geraete {
            g.sidechain.retain(|q| q.kanal != ordner_id);
        }
        true
    }
}

impl Spur {
    pub fn ist_ordner(&self) -> bool {
        self.ordner.is_some()
    }

    pub fn ist_summen_stapel(&self) -> bool {
        self.ordner.as_ref().is_some_and(|o| o.art == OrdnerArt::SummenStapel)
    }

    pub fn ist_ordner_stapel(&self) -> bool {
        self.ordner.as_ref().is_some_and(|o| o.art == OrdnerArt::OrdnerStapel)
    }

    /// Ist die Spur eingefroren (OSY-32)?
    pub fn ist_eingefroren(&self) -> bool {
        self.eingefroren.is_some()
    }

    /// Ist ein bestimmtes Gerät dieser Spur wegen Einfrieren gerade inaktiv (OSY-32)?
    pub fn geraet_eingefroren(&self, g: &Plugin) -> bool {
        match &self.eingefroren {
            None => false,
            Some(ef) => ef.mit_effekten || g.instrument,
        }
    }

    /// Nächster noch nicht belegter Neben-Ausgangs-Bus-Index (OSY-34).
    pub fn naechster_neben_bus(&self) -> usize {
        let mut b = 0usize;
        while self.neben_ausgaenge.iter().any(|a| a.bus == b) {
            b += 1;
        }
        b
    }

    /// Zusätzlichen Ausgangskanal für Multi-Out-Bus `bus` (`0` = „Out 3–4“, `1` = „Out 5–6“ …)
    /// anlegen (OSY-34).
    pub fn neben_ausgang_hinzufuegen(&mut self, bus: usize) -> &mut NebenAusgang {
        let ch_a = 3 + bus * 2;
        let ch_b = ch_a + 1;
        self.neben_ausgaenge.push(NebenAusgang {
            id: neue_id("aus"),
            bus,
            name: format!("Out {ch_a}–{ch_b}"),
            farbe: self.farbe,
            kanal: Kanal::default(),
        });
        self.neben_ausgaenge.last_mut().expect("gerade angelegt")
    }

    pub fn clip_hinzufuegen(&mut self, name: &str, position: f64, laenge: f64, inhalt: ClipInhalt) -> &mut Clip {
        self.clips.push(Clip {
            id: neue_id("clip"),
            name: name.into(),
            position,
            laenge,
            farbe: None,
            stumm: false,
            inhalt,
            schleife: None,
        });
        self.clips.last_mut().expect("gerade angelegt")
    }
}

impl Kanal {
    pub fn plugin_hinzufuegen(&mut self, format: PluginFormat, pfad: &str, plugin_id: &str, name: &str) -> &mut Plugin {
        self.geraete.push(Plugin {
            id: neue_id("plugin"),
            format,
            pfad: pfad.into(),
            plugin_id: plugin_id.into(),
            name: name.into(),
            hersteller: String::new(),
            instrument: false,
            umgangen: false,
            parameter: Vec::new(),
            makros: Vec::new(),
            zustand: None,
            sidechain: Vec::new(),
            eigen: None,
        });
        self.geraete.last_mut().expect("gerade angelegt")
    }

    /// Eigenes Gerät mit Werkseinstellungen in die Kette setzen (OSY-29, OSY-99).
    /// Eigene Instrumente sitzen vorn in der Kette (`instrument = true`), Effekte am Ende.
    pub fn eigenes_geraet_hinzufuegen(&mut self, art: EigenArt) -> &mut Plugin {
        let p = self.plugin_hinzufuegen(PluginFormat::Eigen, "", art.kennung(), art.name());
        p.hersteller = EIGEN_HERSTELLER.to_string();
        p.instrument = art.ist_instrument();
        p.eigen = Some(art.standard());
        if art.ist_instrument() {
            let neu = self.geraete.pop().expect("gerade angelegt");
            self.geraete.retain(|x| !x.instrument);
            self.geraete.insert(0, neu);
            &mut self.geraete[0]
        } else {
            self.geraete.last_mut().expect("gerade angelegt")
        }
    }
}

impl Plugin {
    /// Art des eigenen Geräts, `None` bei fremden Plugins oder unbekannten eigenen Geräten.
    pub fn eigen_art(&self) -> Option<EigenArt> {
        self.eigen.as_ref().and_then(EigenGeraet::art)
    }
}

impl Projekt {
    /// Sammelt alle unbekannten/neueren eigenen Geräte `(kanal_name, plugin_name, art)` im Projekt.
    pub fn unbekannte_eigene_geraete(&self) -> Vec<(String, String, String)> {
        let mut liste = Vec::new();
        let mut pruefen = |kanal_name: &str, k: &Kanal| {
            for g in &k.geraete {
                if let Some(u) = g.eigen.as_ref().and_then(EigenGeraet::unbekannt) {
                    liste.push((kanal_name.to_string(), g.name.clone(), u.art.clone()));
                }
            }
        };
        for s in &self.spuren {
            pruefen(&s.name, &s.kanal);
            if let Some(kit) = &s.drumkit {
                for kl in &kit.klaenge {
                    pruefen(&format!("{} · {}", s.name, kl.name), &kl.kanal);
                }
            }
            for na in &s.neben_ausgaenge {
                pruefen(&format!("{} · {}", s.name, na.name), &na.kanal);
            }
        }
        for b in &self.busse {
            pruefen(&b.name, &b.kanal);
        }
        pruefen("Master", &self.master);
        liste
    }
}

impl AudioClip {
    pub fn neu(sample: SampleVerweis) -> Self {
        AudioClip {
            sample,
            versatz_s: 0.0,
            quell_tempo: None,
            folgt_tempo: true,
            modus: StretchModus::Rhythmisch,
            halbtoene: 0.0,
            pegel_db: 0.0,
            einblenden: 0.0,
            ausblenden: 0.0,
            wiederholen: false,
            ohne_kantenblende: false,
            ueber_ende: 0.0,
            ueber_anfang: 0.0,
            einblenden_biegung: 0.0,
            ausblenden_biegung: 0.0,
            flex: false,
            flex_marker: Vec::new(),
            rueckwaerts: false,
        }
    }

    /// Die Flex-Abbildung, die gerade gilt: mit Flex aus die Identität (die Marker bleiben
    /// gespeichert, wie in Logic beim Abschalten von Flex).
    pub fn flex_abbildung(&self) -> FlexAbbildung {
        if self.flex { FlexAbbildung::aus_markern(&self.flex_marker) } else { FlexAbbildung::default() }
    }

    /// Stelle im Original (Sekunden) zur Stelle im Clipinhalt (Sekunden, wie `versatz_s`).
    pub fn flex_quelle(&self, ziel_s: f64) -> f64 {
        if self.flex && !self.flex_marker.is_empty() { self.flex_abbildung().quelle(ziel_s) } else { ziel_s }
    }

    /// Stelle im Clipinhalt (Sekunden) zur Stelle im Original (Sekunden).
    pub fn flex_ziel(&self, quelle_s: f64) -> f64 {
        if self.flex && !self.flex_marker.is_empty() { self.flex_abbildung().ziel(quelle_s) } else { quelle_s }
    }

    /// Zeitfaktor, mit dem das Sample gedehnt wird: Ausgabelänge / Eingabelänge.
    /// 1.0 = Originalgeschwindigkeit.
    pub fn zeitfaktor(&self, projekt_tempo: f64) -> f64 {
        match self.folgt() {
            Some(q) if projekt_tempo.is_finite() && projekt_tempo > 0.0 => q / projekt_tempo,
            _ => 1.0,
        }
    }
}

/// Dezibel → linearer Faktor. −∞ unterhalb von −144 dB; nicht-endliche Werte ergeben 0.
#[inline]
pub fn db_zu_faktor(db: f64) -> f64 {
    if !db.is_finite() || db <= -144.0 {
        0.0
    } else {
        (db.min(200.0) * (std::f64::consts::LN_10 / 20.0)).exp()
    }
}

/// Linearer Faktor → Dezibel.
pub fn faktor_zu_db(f: f64) -> f64 {
    if f <= 0.0 { f64::NEG_INFINITY } else { 20.0 * f.log10() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_rundlauf() {
        let mut p = Projekt::neu("Test", 120.0);
        let bus = p.bus_hinzufuegen("Drums").id.clone();
        let s = p.spur_hinzufuegen("Lead", SpurArt::Midi);
        s.kanal.ausgang = Ausgang::Bus(bus.clone());
        s.kanal.sends.push(Send { id: neue_id("send"), ziel: bus, pegel_db: -6.0, vor_fader: false, aus: false });
        s.clip_hinzufuegen(
            "Hook",
            0.0,
            4.0,
            ClipInhalt::Midi(MidiClip { noten: vec![Note { tonhoehe: 60, start: 0.0, laenge: 1.0, anschlag: 100, kanal: 0, stumm: false }], ..Default::default() }),
        );
        let j = p.als_json();
        let q = Projekt::aus_json(&j).unwrap();
        assert_eq!(p, q);
        assert_eq!(j, q.als_json());
    }

    #[test]
    fn sidechain_additiv() {
        // altes Projekt ohne Feld lädt, ohne Sidechain bleibt das JSON wie vorher
        let mut p = Projekt::neu("T", 120.0);
        let kick = p.spur_hinzufuegen("Kick", SpurArt::Audio).id.clone();
        let s = p.spur_hinzufuegen("Bass", SpurArt::Audio);
        s.kanal.plugin_hinzufuegen(PluginFormat::Clap, "~/.clap/x.clap", "x", "Comp");
        let j = p.als_json();
        assert!(!j.contains("sidechain"));
        p.spuren[1].kanal.geraete[0].sidechain.push(SidechainQuelle { kanal: kick.clone(), abgriff: Abgriff::NachFader });
        let j = p.als_json();
        assert!(j.contains("\"sidechain\"") && j.contains("nach_fader"), "{j}");
        assert_eq!(Projekt::aus_json(&j).unwrap(), p);
        // Abgriff fehlt im JSON: Standard vor dem Fader
        let q: SidechainQuelle = serde_json::from_str(&format!("{{\"kanal\":\"{kick}\"}}")).unwrap();
        assert_eq!(q.abgriff, Abgriff::VorFader);
    }

    #[test]
    fn bus_entfernen_faellt_zurueck() {
        let mut p = Projekt::neu("T", 120.0);
        let a = p.bus_hinzufuegen("A").id.clone();
        let b = p.bus_hinzufuegen("B").id.clone();
        p.busse[1].kanal.ausgang = Ausgang::Bus(a.clone());
        let s = p.spur_hinzufuegen("Lead", SpurArt::Midi);
        s.kanal.ausgang = Ausgang::Bus(a.clone());
        s.kanal.sends.push(Send { id: neue_id("send"), ziel: a.clone(), pegel_db: -6.0, vor_fader: false, aus: false });
        s.kanal.sends.push(Send { id: neue_id("send"), ziel: b.clone(), pegel_db: -6.0, vor_fader: false, aus: false });
        let g = s.kanal.plugin_hinzufuegen(PluginFormat::Clap, "", "x", "Comp");
        g.sidechain.push(SidechainQuelle { kanal: a.clone(), abgriff: Abgriff::VorFader });
        g.sidechain.push(SidechainQuelle { kanal: b.clone(), abgriff: Abgriff::VorFader });
        let weg = p.bus_entfernen(&a).unwrap();
        assert_eq!(weg.name, "A");
        assert_eq!(p.busse.len(), 1);
        assert_eq!(p.busse[0].kanal.ausgang, Ausgang::Master);
        let s = &p.spuren[0].kanal;
        assert_eq!(s.ausgang, Ausgang::Master);
        assert_eq!(s.sends.len(), 1);
        assert_eq!(s.sends[0].ziel, b);
        assert_eq!(s.geraete[0].sidechain.len(), 1);
        assert_eq!(s.geraete[0].sidechain[0].kanal, b);
        assert!(p.bus_entfernen(&a).is_none());
    }

    #[test]
    fn taktart() {
        assert_eq!(Taktart { zaehler: 6, nenner: 8 }.schlaege_pro_takt(), 3.0);
        assert_eq!(Taktart::default().schlaege_pro_takt(), 4.0);
    }

    #[test]
    fn zeitfaktor() {
        let mut a = AudioClip::neu(SampleVerweis { datei: "x.wav".into(), inhalt: Inhalt::von_bytes(b"x"), bytes: 1 });
        assert_eq!(a.zeitfaktor(128.0), 1.0);
        a.quell_tempo = Some(120.0);
        assert!((a.zeitfaktor(96.0) - 1.25).abs() < 1e-12);
        a.folgt_tempo = false;
        assert_eq!(a.zeitfaktor(96.0), 1.0);
    }

    #[test]
    fn loop_abschnitte() {
        let mut p = Projekt::neu("Test", 120.0);
        let c = p.spur_hinzufuegen("Lead", SpurArt::Midi).clip_hinzufuegen("L", 8.0, 10.0, ClipInhalt::Midi(MidiClip::default()));
        let teile = |c: &Clip| c.abschnitte().map(|a| (a.anfang, a.ende, a.inhalt, a.durchgang)).collect::<Vec<_>>();
        assert_eq!(teile(c), vec![(0.0, 10.0, 0.0, 0)]);
        c.schleife = Some(Schleife { laenge: 4.0, versatz: 0.0 });
        assert_eq!(teile(c), vec![(0.0, 4.0, 0.0, 0), (4.0, 8.0, 0.0, 1), (8.0, 10.0, 0.0, 2)]);
        assert_eq!(c.durchgang(), 4.0);
        // nach Teilen/Kürzen am Anfang: der Clip beginnt mitten im Durchgang
        c.schleife = Some(Schleife { laenge: 4.0, versatz: 1.0 });
        assert_eq!(teile(c), vec![(0.0, 3.0, 1.0, 0), (3.0, 7.0, 0.0, 1), (7.0, 10.0, 0.0, 2)]);
        // Unsinn im Modell ergibt keine endlose Schleife
        c.schleife = Some(Schleife { laenge: 0.0, versatz: 0.0 });
        assert_eq!(c.abschnitte().count(), (10.0 / MIN_DURCHGANG) as usize);
        c.schleife = Some(Schleife { laenge: f64::NAN, versatz: 0.0 });
        assert_eq!(teile(c), vec![(0.0, 10.0, 0.0, 0)]);
    }

    /// Projekte von vor OSY-11 laden unverändert (kein Loop), und ohne Loop wird nichts
    /// Neues geschrieben.
    #[test]
    fn loop_feld_additiv() {
        let mut p = Projekt::neu("Test", 120.0);
        p.spur_hinzufuegen("Lead", SpurArt::Midi).clip_hinzufuegen("Hook", 0.0, 4.0, ClipInhalt::Midi(MidiClip::default()));
        let j = p.als_json();
        assert!(!j.contains("schleife"));
        let q = Projekt::aus_json(&j).unwrap();
        assert_eq!(q.spuren[0].clips[0].schleife, None);
        p.spuren[0].clips[0].schleife = Some(Schleife { laenge: 2.0, versatz: 0.5 });
        let q = Projekt::aus_json(&p.als_json()).unwrap();
        assert_eq!(p, q);
    }

    // ------------------------------------------------------------ Blendenkurve (OSY-88)

    #[test]
    fn blendenkurve_formel() {
        // gerade: genau x, bitgleich, auch außerhalb von 0…1 (wie die Rechnung vor OSY-88)
        for x in [0.0, 1e-9, 0.123456789, 0.5, 0.999999, 1.0, 1.5, -0.25] {
            assert_eq!(blendenkurve(x, 0.0).to_bits(), x.to_bits());
            assert_eq!(blende_wert(x, blende_exponent(0.0)).to_bits(), x.to_bits());
        }
        assert_eq!(blende_exponent(0.0), 1.0);
        assert_eq!(blende_exponent(f64::NAN), 1.0, "Unsinn = gerade");
        // Enden bleiben, bauchig liegt über der Geraden, hohl darunter, überall steigend
        for b in [-1.0, -0.5, -0.01, 0.01, 0.5, 1.0] {
            assert_eq!(blendenkurve(0.0, b), 0.0);
            assert_eq!(blendenkurve(1.0, b), 1.0);
            let mut vor = 0.0;
            for i in 1..100 {
                let x = i as f64 / 100.0;
                let y = blendenkurve(x, b);
                assert!(y > vor && y < 1.0, "steigend: b {b}, x {x}");
                assert!(if b > 0.0 { y > x } else { y < x }, "b {b}, x {x}, y {y}");
                vor = y;
            }
        }
        // ±1: vierte Wurzel bzw. vierte Potenz; außerhalb des Bereichs begrenzt
        assert!((blendenkurve(0.5, 1.0) - 0.5f64.powf(0.25)).abs() < 1e-15);
        assert!((blendenkurve(0.5, -1.0) - 0.0625).abs() < 1e-15);
        assert_eq!(blendenkurve(0.3, 7.0), blendenkurve(0.3, 1.0));
        assert_eq!(blendenkurve(0.3, -7.0), blendenkurve(0.3, -1.0));
        // gleiche Leistung bei +0,5: ein² + aus² = 1 über die ganze Überblendung
        for i in 0..=100 {
            let x = i as f64 / 100.0;
            let (ein, aus) = (blendenkurve(x, BLENDE_GLEICHE_LEISTUNG), blendenkurve(1.0 - x, BLENDE_GLEICHE_LEISTUNG));
            assert!((ein * ein + aus * aus - 1.0).abs() < 1e-12, "x {x}");
        }
        // gerade: gleiche Summe der Pegel
        assert_eq!(blendenkurve(0.25, 0.0) + blendenkurve(0.75, 0.0), 1.0);
    }

    /// Alte Projekte bleiben bytegleich: Ohne Biegung wird nichts Neues geschrieben, und eine
    /// Datei ohne die Felder lädt mit geraden Blenden.
    #[test]
    fn blenden_biegung_additiv() {
        let mut p = Projekt::neu("Test", 120.0);
        let mut a = AudioClip::neu(SampleVerweis { datei: "x.wav".into(), inhalt: Inhalt::von_bytes(b"x"), bytes: 1 });
        a.einblenden = 1.0;
        a.ausblenden = 2.0;
        a.ueber_ende = 0.5;
        p.spur_hinzufuegen("A", SpurArt::Audio).clip_hinzufuegen("A", 0.0, 8.0, ClipInhalt::Audio(a));
        let alt = p.als_json();
        assert!(!alt.contains("biegung"), "ohne Biegung steht nichts Neues in der Datei");
        let q = Projekt::aus_json(&alt).unwrap();
        assert_eq!(q.als_json(), alt, "geladen und gesichert: bytegleich");
        let ClipInhalt::Audio(x) = &q.spuren[0].clips[0].inhalt else { panic!() };
        assert_eq!((x.einblenden_biegung, x.ausblenden_biegung), (0.0, 0.0));
        // mit Biegung: Rundlauf
        if let ClipInhalt::Audio(x) = &mut p.spuren[0].clips[0].inhalt {
            x.einblenden_biegung = 0.5;
            x.ausblenden_biegung = -0.37;
        }
        let neu = p.als_json();
        assert!(neu.contains("einblenden_biegung") && neu.contains("ausblenden_biegung"));
        assert_eq!(Projekt::aus_json(&neu).unwrap(), p);
    }

    // ------------------------------------------------------------ Flex Time (OSY-55)

    fn fm(q: f64, z: f64) -> FlexMarker {
        FlexMarker { quelle_s: q, ziel_s: z }
    }

    #[test]
    fn flex_abbildung_hin_und_zurueck() {
        // Anker 0,5 s, Marker 1,0 → 1,25 s, Anker 2,0 s
        let f = FlexAbbildung::aus_markern(&[fm(2.0, 2.0), fm(0.5, 0.5), fm(1.0, 1.25)]);
        assert_eq!(f.punkte, vec![fm(0.5, 0.5), fm(1.0, 1.25), fm(2.0, 2.0)], "sortiert");
        assert!(f.wirksam());
        assert_eq!(f.ziel(0.25), 0.25, "vor dem ersten Anker unverändert");
        assert!((f.ziel(0.75) - 0.875).abs() < 1e-12, "links gestreckt (Faktor 1,5)");
        assert!((f.ziel(1.0) - 1.25).abs() < 1e-12);
        assert!((f.ziel(1.5) - 1.625).abs() < 1e-12, "rechts gestaucht (Faktor 0,75)");
        assert_eq!(f.ziel(3.0), 3.0, "hinter dem letzten Anker unverändert");
        for i in 0..400 {
            let q = i as f64 * 0.01;
            assert!((f.quelle(f.ziel(q)) - q).abs() < 1e-12, "Umkehrung bei {q}");
        }
        assert!((f.dehnung_bei(0.6) - 1.5).abs() < 1e-12);
        assert!((f.dehnung_bei(1.3) - 0.75).abs() < 1e-12);
        assert_eq!(f.dehnung_bei(2.5), 1.0);
        let ab = f.abschnitte();
        assert_eq!(ab.len(), 4);
        assert_eq!(ab[1], (0.5, 1.0, 0.5, 1.25));
        assert_eq!(ab[3].1, f64::INFINITY);
    }

    #[test]
    fn flex_unsinn_faellt_weg() {
        // NaN, negativ, nicht steigend im Ziel, doppelt
        let f = FlexAbbildung::aus_markern(&[fm(1.0, 1.0), fm(f64::NAN, 1.0), fm(-1.0, 0.5), fm(2.0, 0.9), fm(1.0, 1.1), fm(3.0, 3.5)]);
        assert_eq!(f.punkte, vec![fm(1.0, 1.0), fm(3.0, 3.5)]);
        // Nur Anker: unwirksam, Identität
        let f = FlexAbbildung::aus_markern(&[fm(1.0, 1.0), fm(2.0, 2.0)]);
        assert!(!f.wirksam());
        assert_eq!(f.ziel(1.7), 1.7);
    }

    #[test]
    fn flex_aus_wirkt_nicht() {
        let mut a = AudioClip::neu(SampleVerweis { datei: "x.wav".into(), inhalt: Inhalt::von_bytes(b"x"), bytes: 1 });
        a.flex_marker = vec![fm(1.0, 1.5)];
        assert_eq!(a.flex_quelle(1.5), 1.5, "Flex aus: Marker bleiben, wirken nicht");
        assert_eq!(a.flex_abbildung(), FlexAbbildung::default());
        a.flex = true;
        assert!((a.flex_quelle(1.5) - 1.0).abs() < 1e-12);
        assert!((a.flex_ziel(1.0) - 1.5).abs() < 1e-12);
    }

    /// Projekte von vor OSY-55 laden unverändert, ohne Flex wird nichts Neues geschrieben.
    #[test]
    fn flex_feld_additiv() {
        let mut p = Projekt::neu("Test", 120.0);
        let s = SampleVerweis { datei: "x.wav".into(), inhalt: Inhalt::von_bytes(b"x"), bytes: 1 };
        p.spur_hinzufuegen("Drums", SpurArt::Audio).clip_hinzufuegen("D", 0.0, 4.0, ClipInhalt::Audio(AudioClip::neu(s)));
        let j = p.als_json();
        assert!(!j.contains("flex"), "ohne Flex kein neues Feld: {j}");
        let q = Projekt::aus_json(&j).unwrap();
        assert_eq!(p, q);
        let ClipInhalt::Audio(a) = &mut p.spuren[0].clips[0].inhalt else { unreachable!() };
        a.flex = true;
        a.flex_marker = vec![fm(0.5, 0.5), fm(1.0, 1.1)];
        let q = Projekt::aus_json(&p.als_json()).unwrap();
        assert_eq!(p, q);
    }

    #[test]
    fn flex_abbildung_binaere_suche_exakt() {
        let marker: Vec<FlexMarker> = (1..=300)
            .map(|i| FlexMarker { quelle_s: i as f64 * 0.05, ziel_s: i as f64 * 0.05 + 0.008 * ((i % 4) as f64) })
            .collect();
        let f = FlexAbbildung::aus_markern(&marker);
        // Gegenprobe gegen lineare Referenz inkl. Grenzen, Negativ, Hinter-Ende und NaN
        let ref_ziel = |q: f64| {
            let mut vor = FlexMarker { quelle_s: 0.0, ziel_s: 0.0 };
            for p in &f.punkte {
                if q < p.quelle_s {
                    return vor.ziel_s + (q - vor.quelle_s) * ((p.ziel_s - vor.ziel_s) / (p.quelle_s - vor.quelle_s));
                }
                vor = *p;
            }
            vor.ziel_s + (q - vor.quelle_s)
        };
        let ref_quelle = |z: f64| {
            let mut vor = FlexMarker { quelle_s: 0.0, ziel_s: 0.0 };
            for p in &f.punkte {
                if z < p.ziel_s {
                    return vor.quelle_s + (z - vor.ziel_s) * ((p.quelle_s - vor.quelle_s) / (p.ziel_s - vor.ziel_s));
                }
                vor = *p;
            }
            vor.quelle_s + (z - vor.ziel_s)
        };
        let ref_dehnung = |z: f64| {
            let mut vor = FlexMarker { quelle_s: 0.0, ziel_s: 0.0 };
            for p in &f.punkte {
                if z < p.ziel_s {
                    return (p.ziel_s - vor.ziel_s) / (p.quelle_s - vor.quelle_s);
                }
                vor = *p;
            }
            1.0
        };
        for x in [-1.0, 0.0, 0.025, 0.05, 3.7, 7.5, 14.99, 15.0, 20.0, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(f.ziel(x).to_bits(), ref_ziel(x).to_bits(), "ziel({x})");
            assert_eq!(f.quelle(x).to_bits(), ref_quelle(x).to_bits(), "quelle({x})");
            assert_eq!(f.dehnung_bei(x).to_bits(), ref_dehnung(x).to_bits(), "dehnung({x})");
        }
        assert!(f.ziel(f64::NAN).is_nan());
        assert!(f.quelle(f64::NAN).is_nan());
        assert_eq!(f.dehnung_bei(f64::NAN), 1.0);
    }
}
