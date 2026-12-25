//! # osynth-engine – die Audio-Engine von OSYNTH
//!
//! ## Vertrag mit der Oberfläche
//!
//! Das **Projektmodell** (`osynth_modell::Projekt`) ist die Wahrheit. Die Oberfläche ändert
//! es und ruft danach [`Engine::projekt`] auf. Die Engine gleicht sich daran ab:
//! Ändert sich nur ein Wert (Fader, Pan, Stumm, Send-Pegel, Noten, Tempo …), geht er ohne
//! Neuaufbau an den Audio-Thread. Ändert sich der Aufbau (Spur neu, Plugin neu, Routing),
//! baut die Engine den Graphen außerhalb des Audio-Threads neu und tauscht ihn atomar.
//! `projekt` darf also bei jedem Bild aufgerufen werden, ohne dass etwas knackt.
//!
//! Transport und Einzelaktionen gehen über [`Engine::befehl`]. Den Zustand für die Anzeige
//! (Position, Pegel, CPU, Ausgangsschutz) liefert [`Engine::status`] als Kopie.
//! Seltene Ereignisse (Plugin abgestürzt, Aufnahme fertig, Parameter im Plugin-Fenster
//! geändert) holt die Oberfläche mit [`Engine::ereignisse`] ab.
//!
//! Samples löst die Engine über eine [`SampleQuelle`] auf: Verweis → Datei auf der Platte.
//!
//! ## Echtzeit
//!
//! Der Audio-Thread reserviert keinen Speicher, nimmt keine Sperre und macht kein I/O.
//! Er spricht mit dem Rest nur über Atomics und lock-freie Ringpuffer.
//!
//! ## Aufbau
//!
//! * `kern`: der Audio-Kern, ein Block pro `prozess`-Aufruf. Ihn benutzen der
//!   JACK-Callback, der Leerlauf ohne Audio-Gerät, der Export und der [`Pruefstand`].
//! * `steuerung`: Abgleich mit dem Modell, Plugin-Lader, Meldungen; läuft außerhalb des
//!   Audio-Threads (Aufrufe der Oberfläche und ein Pflege-Thread alle 10 ms).
//! * `graph`: Kanäle, Ketten, Sends, Busse (topologisch), Solo-Regeln.
//! * `clips`, `samples`, `metronom`, `messung`, `aufnahme`, `export`.
//! * `regler`: CC, Pitchbend und Aftertouch aus MIDI-Clips (OSY-24): Sollwert je Stelle im Song,
//!   dadurch „Chase“ nach jedem Sprung; Einsammeln bei der Aufnahme.
//!
//! Signalfluss je Kanal: Quelle → Geräte-Kette → Sends vor dem Fader → Fader und Pan →
//! Sends nach dem Fader (vor dem Pan) → Ausgang (Master oder Bus). Am Ende: Master-Kette,
//! Master-Fader, Metronom, **Ausgangsschutz**, Ausgangspegel der Konfig mit Einblendung.
//! Pan-Gesetz: siehe `zeit.rs` (Mono −3 dB in der Mitte, Stereo als Balance).
//!
//! **Sidechain** (OSY-1, `Plugin::sidechain`): Ein Plugin mit Neben-Eingang bekommt die Summe
//! seiner Quellen (Spuren, Busse), je Quelle abgegriffen vor den Effekten, vor dem Fader oder nach
//! dem Fader. Quellen werden vorher gerechnet (Rechenplan in `graph`), Latenzen ausgeglichen,
//! Schleifen mit Klartext verworfen. [`sidechain_quellen`] liefert der Oberfläche die wählbaren
//! Quellen samt Sperrgrund; `Status::neben_eingaenge` meldet, welche Plugins einen Neben-Eingang haben.
//!
//! **Step-Sequencer** (OSY-26): Muster-Clips (`ClipInhalt::Muster`) spielen wie MIDI-Clips; ihre
//! Noten kommen aus `osynth_modell::Muster::noten`, ein Durchgang ist so lang wie das Muster.
//! Eine MIDI-Spur mit `Spur::drumkit` und ohne Plugin-Instrument klingt über das eingebaute
//! Drum-Kit (`drumkit`): natives Instrument an der Stelle des Instruments, vor der Geräte-Kette.
//! Änderungen an Muster und Kit gehen ohne Neuaufbau an den Audio-Thread.
//!
//! **Eigene Geräte** (OSY-29 Kanal-EQ, OSY-58 Kompressor; `Plugin::eigen`, Crate
//! `osynth-geraete`): Sie laufen nicht in einem Plugin-Prozess, sondern rechnen im Audio-Thread
//! an ihrem Platz in der Geräte-Kette, auch im Export und ohne Audio-Gerät. Ihre Einstellungen
//! stehen im Projektmodell; [`Engine::projekt`] gibt geänderte Werte und das Umgehen ohne
//! Neuaufbau an den Audio-Thread, das Gerät gleitet knackfrei dorthin. Nur eine andere Latenz
//! (`osynth_geraete::latenz`) baut den Graphen neu. Beim Neuaufbau wandert die rechnende
//! Instanz in den neuen Graphen, Filter und Hüllkurven reißen nicht ab. Jedes eigene Gerät hat
//! einen Stereo-Neben-Eingang; `Plugin::sidechain` gilt wie bei fremden Plugins (Abgriffe,
//! Latenzausgleich, Schleifenprüfung). [`Engine::geraet`] liefert den geteilten Zustand für die
//! Anzeige (Pegel, Pegelminderung, Analyzer). In [`Status`] erscheinen sie in `plugins` als
//! `Laeuft`, in `neben_eingaenge` mit `[2]` und in `plugin_cpu`. Sie haben keinen
//! Plugin-Zustand: [`Befehl::PluginZustaendeHolen`] liefert für sie kein
//! [`Ereignis::PluginZustand`], die Fenster-Befehle und [`Befehl::PluginNeuStarten`] tun für
//! sie nichts. [`Befehl::PluginParameter`] und [`Engine::plugin_parameter`] gelten wie bei
//! fremden Plugins (normiert 0…1). Der Audio-Block läuft mit Denormal-Schutz (FTZ/DAZ).
// `!(x > 0.0)` ist hier Absicht: fängt auch NaN ab.
#![allow(clippy::neg_cmp_op_on_partial_ord, clippy::type_complexity)]
use osynth_modell::{Inhalt, Projekt, SampleVerweis};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

mod aufnahme;
mod automation;
mod band;
mod clips;
// OSY-26: eingebautes Drum-Kit (natives Instrument)
mod drumkit;
mod eigen;
mod export;
mod export_kodierer;
mod gemeinsam;
mod graph;
mod kern;
mod last;
mod messung;
mod metronom;
mod pool;
mod pruefstand;
mod regler;
mod sampler_aufnahme;
mod samples;
mod steuerung;
mod tempoclips;
mod treiber;
mod vorhoeren;
mod zeit;

#[cfg(test)]
mod tests_intern;

pub use gemeinsam::{MidiEin, SCHUTZ_GRENZE_MAX_DB, SCHUTZ_GRENZE_MIN_DB, SCHUTZ_GRENZE_STANDARD_DB};
pub use last::LAST_STUFEN;
pub use graph::{SidechainWahl, routing_pruefen, sidechain_quellen};
pub use steuerung::{FEHLENDER_MIDI_PORT_HOERT_ALLE, clip_solo_projekt};
pub use pruefstand::{PruefOptionen, Pruefstand};
pub use vorhoeren::{STANDARD_PEGEL_DB as VORHOER_PEGEL_DB, VorhoerModus};

/// Löst einen Sample-Verweis zu einer lesbaren Datei auf (im Projektordner).
pub trait SampleQuelle: Send + Sync {
    fn pfad(&self, sample: &SampleVerweis) -> PathBuf;

    /// Abgelegten Plugin-Zustand laden (für `Plugin::zustand`). Ohne Umsetzung starten Plugins
    /// mit ihrem Standardzustand.
    fn zustand(&self, inhalt: &Inhalt) -> Option<Vec<u8>> {
        let _ = inhalt;
        None
    }
}

impl<F: Fn(&SampleVerweis) -> PathBuf + Send + Sync> SampleQuelle for F {
    fn pfad(&self, sample: &SampleVerweis) -> PathBuf {
        self(sample)
    }
}

#[derive(Clone, Debug)]
pub struct Konfig {
    /// Name des JACK-Clients (in PipeWire sichtbar)
    pub client_name: String,
    /// Ausgänge automatisch mit den System-Ausgängen verbinden
    pub verbinden: bool,
    /// Startlautstärke des Ausgangs, dB (Ohrenschutz bei Tests: z. B. −30). Höchstens 0 dB.
    pub ausgang_db: f64,
    /// Mindestanzahl Audio-Eingänge für die Aufnahme (JACK-Ports `in_1` …). Mit
    /// `eingaenge_verbinden` legt OSYNTH so viele an, wie das System Aufnahme-Eingänge hat
    /// (höchstens 16).
    pub eingaenge: u16,
    /// System-Eingänge automatisch mit OSYNTH verbinden: MIDI immer, Audio nur die Eingänge,
    /// die eine Audiospur gerade braucht (scharf oder Mithören). Ohne solche Spur öffnet
    /// OSYNTH kein Aufnahmegerät.
    pub eingaenge_verbinden: bool,
    /// Ausgangsziel, Eingangsgerät, abgeschaltete MIDI-Eingänge (Programmeinstellung).
    /// Zur Laufzeit ändern mit [`Engine::verkabelung_setzen`].
    pub verkabelung: Verkabelung,
    /// Hierhin schreibt die Aufnahme ihre WAV-Dateien
    pub aufnahme_ordner: PathBuf,
    /// Solange abgespielt wird: CPU-Tiefschlaf auf diese Aufwachzeit begrenzen
    /// (`/dev/cpu_dma_latency`, Durchstich Abschnitt 2). `None` = aus.
    pub pm_qos_us: Option<i32>,
    /// Wie lange der Audio-Thread auf Plugins wartet, Anteil der Blockdauer ab Beginn des
    /// Blocks. Danach spielt die Spur diesen Block ohne das Plugin (ein Instrument ist dann für
    /// einen Block still: hörbares Knacken, `Status::plugin_verpasst`).
    ///
    /// Standard 0,85 (OSY-90, vorher 0,6): Der Audio-Server braucht das Ergebnis erst zum Ende
    /// der Blockdauer. Mit 0,6 wurden Plugins schon verworfen, die bei 61 % fertig gewesen
    /// wären, obwohl noch 2 ms Zeit waren (gemessen: 731 verworfene Blöcke in 30 s bei zwei
    /// Serum 2 und 256 Samples). Die übrigen 15 % reichen für Mischen und eigene Geräte hinter
    /// dem letzten Plugin (gemessen unter 8 % der Blockdauer bei 12 Spuren mit EQ und Kompressor).
    pub frist_anteil: f64,
    /// Kopfhörer-Modus beim Start (Stevens Entscheidung: an): fester Lautstärkedeckel am
    /// Ausgang. Die Schutzgrenze ist separat über `schutz_grenze_db` einstellbar (Standard +18 dBFS,
    /// Entscheidung 1.12.2026).
    pub kopfhoerer: bool,
    /// Deckel im Kopfhörer-Modus, dB (Standard −12)
    pub kopfhoerer_deckel_db: f64,
    /// Grenze des Ausgangsschutzes im Mix, dBFS (Standard +18 dBFS, Bereich 0…+36 dBFS)
    pub schutz_grenze_db: f64,
    /// Manuelle Korrektur der Aufnahme in Samples (Logic „Recording Delay“), zusätzlich zum
    /// automatischen Ausgleich der Ein- und Ausgangslatenz von JACK. Positiv = früher legen.
    pub aufnahme_korrektur_samples: i64,
    /// Auto-Input-Monitoring beim Start (Logic-Standard: an)
    pub auto_mithoeren: bool,
    /// Ohne JACK (oder nach Verlust): alle so viele Sekunden neu verbinden. `None` = nur von Hand
    /// über [`Engine::neu_verbinden`].
    pub neu_verbinden_s: Option<f64>,
    /// Nur ohne Audio-Gerät ([`Engine::ohne_audio`]): den Master-Ausgang in Echtzeit als WAV
    /// (32 Bit float, Stereo) mitschreiben, z. B. für Vorführvideos. Datei ab Start der Engine.
    pub mitschnitt: Option<PathBuf>,
}

impl Default for Konfig {
    fn default() -> Self {
        let daten = std::env::var("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| heim_aufloesen("~/.local/share"));
        Konfig {
            client_name: "OSYNTH".into(),
            verbinden: true,
            ausgang_db: 0.0,
            eingaenge: 2,
            eingaenge_verbinden: true,
            verkabelung: Verkabelung::default(),
            aufnahme_ordner: daten.join("osynth").join("aufnahmen"),
            pm_qos_us: Some(20),
            frist_anteil: 0.85,
            kopfhoerer: true,
            kopfhoerer_deckel_db: -12.0,
            schutz_grenze_db: SCHUTZ_GRENZE_STANDARD_DB,
            aufnahme_korrektur_samples: 0,
            auto_mithoeren: true,
            neu_verbinden_s: Some(3.0),
            mitschnitt: None,
        }
    }
}

/// Wie OSYNTH mit den Geräten des Audio-Servers verbunden wird (Programmeinstellung, nicht
/// Projekt). Namen sind volle JACK-Portnamen bzw. Gerätenamen (JACK-Client).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Verkabelung {
    /// Wiedergabe-Ports für links und rechts. `None` = die ersten beiden des Systems.
    pub ausgang: Option<[String; 2]>,
    /// Gerät, dessen Eingänge „Eingang 1 …“ heißen. `None` = das Gerät, das wie das
    /// Ausgangsgerät heißt, sonst das erste.
    pub eingangsgeraet: Option<String>,
    /// MIDI-Eingänge (Geräte-Ports), die OSYNTH nicht annimmt. Alle übrigen sind an.
    pub midi_aus: Vec<String>,
}

/// Ein Port eines Geräts am Audio-Server, lesbar aufbereitet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GeraetePort {
    /// voller JACK-Name, z. B. „Komplete Audio 6 MK2 Analog Stereo Input 1/2:capture_FL“
    pub name: String,
    /// Gerät, z. B. „Komplete Audio 6 MK2 Analog Stereo Input 1/2“
    pub geraet: String,
    /// Kanal im Gerät, z. B. „FL“, „AUX0“, bei MIDI „MIDI 1“
    pub kanal: String,
}

/// Geräte-Port lesbar aufbereiten (Gerät und Kanal), auch für Namen, die gerade nicht da sind.
pub fn port_lesbar(name: &str) -> GeraetePort {
    treiber::port_lesbar(name)
}

/// Was der Audio-Server anbietet und wie OSYNTH gerade verbunden ist ([`Engine::geraete`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Geraete {
    /// mit dem Audio-Server verbunden (sonst sind die Listen leer)
    pub verbunden: bool,
    /// Audio-Eingänge in OSYNTH-Zählung: Index 0 ist „Eingang 1“ (`Eingang::Audio::erster`)
    pub audio_ein: Vec<GeraetePort>,
    /// Wiedergabe-Ports (mögliche Ausgangsziele)
    pub audio_aus: Vec<GeraetePort>,
    /// woran der Ausgang (links, rechts) gerade hängt
    pub ausgang: Option<[String; 2]>,
    /// MIDI-Quellen des Systems, mit an/aus
    pub midi_ein: Vec<(GeraetePort, bool)>,
    pub abtastrate: u32,
    pub puffer: u32,
}

/// Befehle von der Oberfläche an die Engine.
#[derive(Clone, Debug, PartialEq)]
pub enum Befehl {
    Abspielen,
    /// Stop. Zweimal Stop springt an den Anfang (bzw. Loop-Anfang), wie in Logic.
    Stop,
    /// Aufnahme starten (spielt mit, nimmt auf allen aufnahmebereiten Spuren auf)
    Aufnahme,
    /// Abspielposition setzen, in Schlägen
    Springen(f64),
    /// Ausgangsschutz nach einer Auslösung wieder freigeben
    SchutzZuruecksetzen,
    /// Plugin-Fenster öffnen; `skalierung` = Skalierungsfaktor des Monitors (1,0 / 1,7)
    PluginFensterOeffnen { plugin_id: String, skalierung: f64 },
    PluginFensterSchliessen { plugin_id: String },
    /// Parameter eines Plugins setzen (normiert 0…1), z. B. von einem Makroregler
    PluginParameter { plugin_id: String, param_id: u32, wert: f64 },
    /// Eine Note vorhören (Pianoroll, Tastatur), auf der Spur mit dieser ID
    NoteVorhoeren { spur_id: String, tonhoehe: u8, anschlag: u8, an: bool },
    /// Zustände aller laufenden Plugins holen (vor dem Speichern). Antwort kommt als
    /// `Ereignis::PluginZustand` je Plugin.
    PluginZustaendeHolen,
    /// Das Projekt wurde als Ganzes ersetzt (Version wiederhergestellt, Autosicherung
    /// übernommen, OSY-51): Beim nächsten [`Engine::projekt`] bekommen laufende Plugins, deren
    /// `Plugin::zustand` von dem abweicht, mit dem sie geladen wurden oder den sie zuletzt
    /// gemeldet haben, diesen Zustand gesetzt. Ohne diesen Befehl ändert ein neuer
    /// `Plugin::zustand` am laufenden Plugin nichts (er kommt ja meist von ihm selbst).
    PluginZustaendeUebernehmen,
    /// Kopfhörer-Modus (Stevens Entscheidung): hinter allem liegt ein fester Lautstärkedeckel
    /// `deckel_db`; die Schutzgrenze bleibt separat einstellbar. Gilt fürs Programm.
    KopfhoererModus { an: bool, deckel_db: f64 },
    /// Grenze des Ausgangsschutzes im Mix in dBFS (`SCHUTZ_GRENZE_MIN_DB`…`SCHUTZ_GRENZE_MAX_DB`,
    /// Standard +18 dBFS, Entscheidung 1.12.2026). NaN/Inf, Einblendung und Kopfhörer-Deckel
    /// bleiben unverändert.
    SchutzGrenze(f64),
    /// Spur ausgewählt: Live-MIDI vom Keyboard spielt auf dieser Spur (wie Logic)
    SpurAusgewaehlt { spur_id: Option<String> },
    /// Integrierte Lautheit neu beginnen (Klick auf die Anzeige)
    LautheitZuruecksetzen,
    /// Auto-Input-Monitoring (Logic): eine Spur mit R und ohne I hört ihren Eingang nur während
    /// der Aufnahme. Aus: Spuren mit R hören immer mit.
    AutoMithoeren(bool),
    /// Plugin nach wiederholten Abstürzen (Zustand `Fehler`) erneut starten, mit letztem Zustand
    PluginNeuStarten { plugin_id: String },
    /// Sample vorhören (OSY-20 / 0289). Dekodieren und Dehnen laufen im Hintergrund, dann spielt
    /// es hinter dem Master durch den Ausgangsschutz. Ersetzt ein laufendes Vorhören.
    /// `quell_tempo`: Originaltempo des Samples; gesetzt = im Projekttempo vorhören.
    /// `loop_an`: Schleife (nur bei echten Loops).
    /// `im_takt`: bei laufendem Transport auf dem nächsten Takt/Schlag einsetzen und im Raster bleiben.
    /// `modus`: Stretch-Modus-Vorgabe (z. B. `Rhythmisch` für Drums, sonst `Auto`).
    /// `start_anteil`: Startposition 0,0…1,0 (0,0 = Anfang).
    SampleVorhoeren {
        pfad: PathBuf,
        quell_tempo: Option<f64>,
        loop_an: bool,
        im_takt: bool,
        modus: VorhoerModus,
        start_anteil: f64,
    },
    /// Schleife des laufenden Vorhörens umschalten (ohne Neustart)
    VorhoerLoop(bool),
    /// Vorhören beenden (kurz ausgeblendet)
    VorhoerenStopp,
    /// Vorhör-Lautstärke in dB (Standard [`VORHOER_PEGEL_DB`]), höchstens +6
    VorhoerPegel(f64),
    /// Solo-Werkzeug (OSY-54, Logic): Solange gesetzt, klingt nur dieser Clip (`Clip.id`), alle
    /// anderen Clips sind still und seine Spur steht auf Solo. Wirkt beim nächsten
    /// [`Engine::projekt`]; das Projekt der Oberfläche bleibt unverändert. `None` hebt es auf.
    /// Der Audio-Thread bekommt dafür nur neue Clip-Listen und Stumm-Schalter (keine Reservierung).
    ClipSolo { clip_id: Option<String> },
    /// Automation (OSY-21): Diese Ziele (Kanal-ID einer Spur oder eines Busses bzw. „master“,
    /// Ziel) führt gerade der Nutzer von Hand: Ein Regler wird gehalten oder schreibt (Touch,
    /// Latch, Write). Ihre Kurven wirken so lange nicht, es gilt der Wert aus dem Modell bzw.
    /// das, was am Plugin gedreht wird. Die Liste ersetzt die vorige; leer = alle Kurven wirken.
    AutomationHalten { ziele: Vec<(String, osynth_modell::AutomationsZiel)> },
    /// Sampler-Recorder starten (OSY-99 / OSY-74): öffnet den gewählten Eingang nur für die Dauer
    /// dieser Aufnahme. `schwelle_db = Some(..)` wartet, bis der Eingangspegel die Schwelle erreicht.
    SamplerAufnahmeStart {
        plugin_id: String,
        erster: u16,
        stereo: bool,
        mithoeren: bool,
        schwelle_db: Option<f64>,
    },
    /// Sampler-Recorder stoppen (schließt die WAV-Datei und den Eingang wieder, OSY-74).
    SamplerAufnahmeStop { plugin_id: String },
    /// Sampler-Recorder Mithören ein-/ausschalten ohne Aufnahme (OSY-74: Eingang nur offen, solange `an`).
    SamplerMithoeren {
        plugin_id: String,
        erster: u16,
        stereo: bool,
        an: bool,
    },
}

/// Zustand des Ausgangsschutzes.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Schutz {
    /// bereit, nichts passiert
    #[default]
    Bereit,
    /// Ausgang stumm. `grund` ist für die Warnung gedacht („NaN von Serum 2 auf Lead“,
    /// „Pegel +14 dBFS“). Bleibt stumm bis `SchutzZuruecksetzen`.
    Ausgeloest { grund: String },
}

/// Pegel eines Kanals seit der letzten Abfrage.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pegel {
    /// Spitze links/rechts, linear
    pub spitze: [f32; 2],
    /// Effektivwert links/rechts, linear
    pub rms: [f32; 2],
}

/// Auslastung des Audio-Threads seit Start oder seit [`Engine::last_zuruecksetzen`] (OSY-90),
/// für Messläufe und Diagnose. Anteile in Prozent der Blockdauer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Last {
    pub bloecke: u64,
    /// Rechenzeit aller Blöcke durch ihre Dauer
    pub mittel_prozent: f32,
    /// teuerster Block
    pub max_prozent: f32,
    pub max_ms: f32,
    /// Blöcke über 100 %
    pub ueberlast: u32,
    /// Plugin-Blöcke ohne Ergebnis (siehe [`Status::plugin_verpasst`])
    pub plugin_verpasst: u32,
    /// Anzahl Blöcke je Stufe: Stufe i = bis [`LAST_STUFEN`]`[i]` Prozent, die letzte = darüber
    pub verteilung: Vec<u32>,
    /// größte Verspätung eines Aufrufs gegenüber dem Takt, ms
    pub takt_max_ms: f32,
    /// Aufrufe, die um mehr als eine halbe Blockdauer zu spät kamen
    pub takt_spaet: u32,
}

/// Nur für Messläufe (`osynth --leistung --ohne-vorab`): das Vorab-Anstoßen der Plugins
/// späterer Ebenen (OSY-90) für diesen Prozess abschalten, um den Stand davor nachzumessen.
/// Am Klang ändert der Schalter nichts, nur an der Reihenfolge, in der Plugin-Prozesse rechnen.
pub fn plugins_vorab_anstossen(an: bool) {
    kern::VORAB.store(an, Ordering::Relaxed);
}

/// Höchstwerte eines Plugin-Prozesses seit der letzten Abfrage ([`Engine::plugin_spitzen`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PluginSpitze {
    /// `Plugin.id` der Instanz
    pub plugin_id: String,
    /// längste Rechenzeit des Plugins für einen Block
    pub rechnen_max_ms: f32,
    /// längste Weckzeit: vom Anstoßen bis der Plugin-Prozess zu rechnen beginnt
    pub wecken_max_ms: f32,
    /// längster Rundlauf aus Sicht des Audio-Threads (Anstoßen bis abgeholt)
    pub rundlauf_max_ms: f32,
    /// gelieferte und nicht gelieferte Blöcke seit dem Laden
    pub bloecke_ok: u64,
    pub bloecke_ohne: u64,
}

impl Last {
    /// Auslastung, unter der `anteil` (0…1) aller Blöcke liegen, als Obergrenze ihrer Stufe.
    /// `f32::INFINITY`, wenn dieser Anteil erst mit Blöcken über 100 % erreicht wird.
    pub fn quantil(&self, anteil: f64) -> f32 {
        let gesamt: u64 = self.verteilung.iter().map(|v| *v as u64).sum();
        let ziel = (gesamt as f64 * anteil).ceil() as u64;
        let mut summe = 0u64;
        for (i, v) in self.verteilung.iter().enumerate() {
            summe += *v as u64;
            if summe >= ziel {
                return LAST_STUFEN.get(i).copied().unwrap_or(f32::INFINITY);
            }
        }
        f32::INFINITY
    }
}

/// Zustand eines Plugins aus Sicht der Oberfläche.
#[derive(Clone, Debug, PartialEq)]
pub enum PluginZustand {
    Laedt,
    Laeuft,
    /// abgestürzt, wird neu gestartet; die Spur spielt ohne Plugin weiter
    Neustart,
    Fehler(String),
}

/// Kopie des Engine-Zustands für ein Bild der Oberfläche.
#[derive(Clone, Debug, Default)]
pub struct Status {
    /// Engine läuft (JACK verbunden)
    pub verbunden: bool,
    pub abtastrate: u32,
    pub puffer: u32,
    pub spielt: bool,
    pub nimmt_auf: bool,
    /// Abspielposition in Schlägen
    pub position: f64,
    /// Auslastung des Audio-Threads in Prozent der Blockdauer: Mittel über etwa 0,3 s. Der Wert
    /// ändert sich nur etwa dreimal je Sekunde (OSY-90), nicht bei jeder Abfrage.
    pub cpu: f32,
    /// Höchste Auslastung eines einzelnen Blocks in den letzten 2 s (bleibt so lange stehen)
    pub cpu_spitze: f32,
    /// Aussetzer, die der Audio-Server meldet (xruns), seit Start
    pub aussetzer: u32,
    /// Blöcke seit Start, deren Rechnung länger dauerte als der Block selbst
    pub ueberlast: u32,
    /// Plugin-Blöcke seit Start, die ein laufendes Plugin nicht rechtzeitig geliefert hat: Die
    /// Spur spielte diesen Block ohne das Plugin (bei einem Instrument: Stille). Hörbar als Knacken.
    pub plugin_verpasst: u32,
    pub schutz: Schutz,
    /// Pegel je Kanal: (Spur- oder Bus-ID, Pegel). Master unter der ID "master".
    pub pegel: Vec<(String, Pegel)>,
    /// Lautheit am Master
    pub lufs_kurz: f32,
    pub lufs_integriert: f32,
    pub true_peak_db: f32,
    /// Zustand je Plugin-ID. Eigene Geräte (`Plugin::eigen`) sind immer `Laeuft`.
    pub plugins: Vec<(String, PluginZustand)>,
    /// Rechenzeit je Plugin-Instanz (`Plugin.id`) in Prozent der Blockdauer, geglättet;
    /// auch für eigene Geräte
    pub plugin_cpu: Vec<(String, f32)>,
    /// Kopfhörer-Modus an
    pub kopfhoerer: bool,
    /// Lautstärkedeckel im Kopfhörer-Modus, dB
    pub kopfhoerer_deckel_db: f64,
    /// aktuelle Grenze des Ausgangsschutzes im Mix in dBFS (Standard +18 dBFS, einstellbar)
    pub schutz_grenze_db: f64,
    /// wie oft der Schutz seit Programmstart ausgelöst hat
    pub schutz_ausloesungen: u32,
    /// Lautheitsumfang (LRA) am Master, LU
    pub lra: f32,
    /// Datei, die gerade vorgehört wird (lädt oder klingt), OSY-20
    pub vorhoeren: Option<PathBuf>,
    /// Abspielfortschritt des laufenden Vorhörens (0,0…1,0), `None` beim Laden oder Stillstand
    pub vorhoer_pos: Option<f32>,
    /// Vorhören wartet bei laufendem Transport auf den nächsten Raster-Einsatz
    pub vorhoer_wartet: bool,
    /// Neben-Eingänge (Sidechain) je geladenem Plugin (`Plugin.id`): Kanalzahl je Bus, wie das
    /// Plugin sie meldet. Fehlt ein Plugin hier, ist es (noch) nicht geladen. Eigene Geräte
    /// haben immer `[2]`.
    pub neben_eingaenge: Vec<(String, Vec<u32>)>,
    /// Neben-Ausgänge (Multi-Out, OSY-34) je geladenem Plugin (`Plugin.id`): Kanalzahl je
    /// Neben-Ausgangsbus (ohne Hauptausgang), wie das Plugin sie meldet.
    pub neben_ausgaenge: Vec<(String, Vec<u32>)>,
    /// Eine Aufnahme läuft, oder ihre Dateien bzw. Noten sind noch nicht als
    /// [`Ereignis::AudioAufgenommen`] / [`Ereignis::MidiAufgenommen`] gemeldet (OSY-77). Erst wenn
    /// das nach einem Stop wieder `false` ist, hat die Oberfläche alles, was aufgenommen wurde.
    pub aufnahme_offen: bool,
}

/// Seltene Ereignisse aus der Engine.
#[derive(Clone, Debug, PartialEq)]
pub enum Ereignis {
    PluginAbgestuerzt { plugin_id: String, name: String },
    PluginNeuGestartet { plugin_id: String, name: String, ms: u32 },
    /// Parameter im Plugin-Fenster geändert (für Makros, Vergleich, Projekt)
    ParameterGeaendert { plugin_id: String, param_id: u32, wert: f64 },
    /// Der Nutzer fasst im Plugin-Fenster einen Regler an (`beginn`) bzw. lässt ihn los. Kommt in
    /// der Reihenfolge des Plugins zwischen den `ParameterGeaendert` desselben Parameters
    /// (OSY-21: Touch und Latch schreiben, solange gehalten wird).
    ParameterGeste { plugin_id: String, param_id: u32, beginn: bool },
    /// Neuer Plugin-Zustand liegt vor (wird beim Speichern abgelegt)
    PluginZustand { plugin_id: String, zustand: Vec<u8> },
    /// Aufnahme beendet: Audio-Datei bzw. Noten für die Spur
    AudioAufgenommen { spur_id: String, datei: PathBuf, position: f64 },
    /// `regler`: mit aufgenommene Controller, Pitchbend und Aftertouch (OSY-24), Zeiten wie
    /// bei den Noten ab `position`
    MidiAufgenommen { spur_id: String, noten: Vec<osynth_modell::Note>, regler: Vec<osynth_modell::ReglerSpur>, position: f64 },
    SchutzAusgeloest { grund: String },
    Fehler(String),
    /// Plugin-Fenster wurde vom Nutzer geschlossen
    PluginFensterGeschlossen { plugin_id: String },
    /// Sampler-Recorder fertig: aufgenommene WAV-Datei für diese Sampler-Instanz (OSY-99)
    SamplerAufgenommen { plugin_id: String, datei: PathBuf },
}

/// Einstellungen für den Export.
#[derive(Clone, Debug)]
pub struct Export {
    pub ziel: PathBuf,
    /// Bereich in Schlägen. `None` = von 0 bis Projektende (plus Ausklang)
    pub bereich: Option<(f64, f64)>,
    pub abtastrate: u32,
    /// 16, 24 oder 32 (float)
    pub bits: u16,
    /// Ausklang nach dem Ende in Sekunden (Hall-Fahnen)
    pub ausklang_s: f64,
}

/// Zielformat beim Export (OSY-35).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportFormat {
    /// Unkomprimiertes WAV (16, 24 oder 32 Bit Float)
    Wav { bits: u16 },
    /// Verlustfreies FLAC (16 oder 24 Bit)
    Flac { bits: u16 },
    /// MP3 (CBR-Bitrate in kbit/s: 128, 192, 256 oder 320)
    Mp3 { kbps: u16 },
}

impl ExportFormat {
    pub fn endung(self) -> &'static str {
        match self {
            ExportFormat::Wav { .. } => "wav",
            ExportFormat::Flac { .. } => "flac",
            ExportFormat::Mp3 { .. } => "mp3",
        }
    }
}

/// Normalisierung beim Export (OSY-35).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Normalisieren {
    Aus,
    /// Immer auf `ziel_db` (z. B. −1,0 dBFS) skalieren
    Spitze { ziel_db: f64 },
    /// Nur absenken, wenn die Spitze über `ziel_db` liegt (Übersteuerungsschutz)
    Uebersteuerung { ziel_db: f64 },
}

/// Einzelner Kanal für Stem-Export (OSY-35).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StemZiel {
    Spur(String),
    Bus(String),
}

/// Welche Signale exportiert werden (OSY-35).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExportQuelle {
    /// Gesamtmix (Master) als eine Datei
    Master,
    /// Einzelne Stems in den Zielordner
    Stems {
        ziele: Vec<StemZiel>,
        /// Master-Geräte und Master-Fader mitrechnen (Standard für Stems: false)
        mit_master_fx: bool,
    },
}

/// Erweiterte Export-Einstellungen (OSY-35: WAV/FLAC/MP3, Normalisieren, Stems).
#[derive(Clone, Debug)]
pub struct ExportOptionen {
    /// Zieldatei bei Master-Export bzw. Zielordner bei Stem-Export
    pub ziel: PathBuf,
    pub bereich: Option<(f64, f64)>,
    pub abtastrate: u32,
    pub format: ExportFormat,
    pub ausklang_s: f64,
    pub normalisieren: Normalisieren,
    pub quelle: ExportQuelle,
}

/// Ergebnis eines erweiterten Exports: geschriebene Dateien mit ihrem Spitzenpegel (dBFS).
#[derive(Clone, Debug, PartialEq)]
pub struct ExportErgebnis {
    pub dateien: Vec<(PathBuf, f32)>,
}

/// Fortschritt eines Exports, 0…1, oder Ergebnis.
#[derive(Clone, Debug, PartialEq)]
pub enum ExportStand {
    Laeuft(f32),
    Fertig { datei: PathBuf, spitze_db: f32 },
    FertigMehrere { ordner: PathBuf, dateien: Vec<(PathBuf, f32)> },
    Fehler(String),
}

/// Die Engine. Eine pro Programm.
pub struct Engine {
    g: Arc<Geteilt>,
    pflege: Option<std::thread::JoinHandle<()>>,
    halt: Arc<AtomicBool>,
    parameter_cache: Mutex<std::collections::HashMap<String, Vec<osynth_plugin_host::ParamInfo>>>,
}

/// Leerlauf-Treiber (ohne Audio-Gerät): Thread gibt den Kern beim Anhalten zurück.
struct Leerlauf {
    thread: std::thread::JoinHandle<kern::Kern>,
    halt: Arc<AtomicBool>,
}

impl Leerlauf {
    fn starten(kern: kern::Kern, sr: u32, mitschnitt: Option<PathBuf>) -> Leerlauf {
        let halt = Arc::new(AtomicBool::new(false));
        Leerlauf { thread: treiber::leerlauf(kern, sr, halt.clone(), mitschnitt), halt }
    }

    fn anhalten(self) {
        self.halt.store(true, Ordering::Relaxed);
        // Kern hier freigeben (außerhalb jedes Audio-Threads)
        let _ = self.thread.join();
    }
}

/// Was Engine, Pflege-Thread und Neu-Verbinden teilen.
/// Sperr-Reihenfolge überall: `jack` → `leerlauf` → `quelle` → `innen`.
struct Geteilt {
    innen: Mutex<steuerung::Steuerung>,
    quelle: Mutex<Box<dyn SampleQuelle>>,
    jack: Mutex<Option<treiber::JackClient>>,
    leerlauf: Mutex<Option<Leerlauf>>,
    konfig: Konfig,
    /// Einstellung und Stand der Verkabelung; Sperre nach `jack`, vor `innen`
    verkabelung: Mutex<(Verkabelung, treiber::Verkabelt)>,
    /// Optionaler Rückruf zum Wecken der Oberfläche bei Ereignissen oder Live-Signal im Stillstand
    wecker: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
}

impl Geteilt {
    /// JACK (neu) verbinden. Ein alter Client wird vorher beendet. Gelingt es nicht, läuft die
    /// Engine ohne Audio-Gerät weiter (Leerlauf), mit allem Zustand.
    fn verbinden(&self) -> Result<(), String> {
        let mut jack = self.jack.lock().unwrap();
        if let Some(c) = jack.take() {
            // Kern des alten Clients wird hier freigegeben
            let _ = c.deactivate();
        }
        let v = self.verkabelung.lock().unwrap().0.clone();
        let ergebnis = treiber::jack_starten(&self.konfig, &v, |sr, n| steuerung::paar(sr, optionen_mit(&self.konfig, n)));
        let mut leer = self.leerlauf.lock().unwrap();
        match ergebnis {
            Ok((client, neu, verkabelt)) => {
                if let Some(l) = leer.take() {
                    l.anhalten();
                }
                self.verkabelung.lock().unwrap().1 = verkabelt;
                self.ersetzen(neu);
                *jack = Some(client);
                Ok(())
            }
            Err(e) => {
                if leer.is_none() {
                    let (neu, kern) = steuerung::paar(48000, optionen(&self.konfig));
                    self.ersetzen(neu);
                    *leer = Some(Leerlauf::starten(kern, 48000, None));
                }
                Err(e)
            }
        }
    }

    /// Neue Steuerung einsetzen und den Zustand der alten übernehmen.
    fn ersetzen(&self, mut neu: steuerung::Steuerung) {
        let quelle = self.quelle.lock().unwrap();
        let mut innen = self.innen.lock().unwrap();
        neu.uebernehmen(&mut innen, &**quelle);
        std::mem::swap(&mut *innen, &mut neu);
        drop(innen);
        drop(quelle);
        // alte Steuerung beendet ihre Plugin-Prozesse
        drop(neu);
    }
}

fn optionen(konfig: &Konfig) -> steuerung::SteuerOptionen {
    optionen_mit(konfig, konfig.eingaenge as usize)
}

/// Wie [`optionen`], mit der Zahl der Eingänge, die der Treiber angelegt hat.
fn optionen_mit(konfig: &Konfig, eingaenge: usize) -> steuerung::SteuerOptionen {
    steuerung::SteuerOptionen {
        kern: kern::KernOptionen {
            frist: kern::Frist::Anteil(konfig.frist_anteil.clamp(0.05, 0.9)),
            eingaenge,
            ausgang_db: konfig.ausgang_db,
            einblenden: true,
            klick: true,
            kopfhoerer: konfig.kopfhoerer,
            deckel_db: konfig.kopfhoerer_deckel_db,
            schutz_grenze_db: konfig.schutz_grenze_db,
            auto_mithoeren: konfig.auto_mithoeren,
        },
        aufnahme_ordner: Some(konfig.aufnahme_ordner.clone()),
        lautheit: true,
        aufnahme_korrektur: konfig.aufnahme_korrektur_samples,
    }
}

impl Engine {
    /// Engine starten: JACK-Client über PipeWire, Plugin-Aufsicht, Hintergrund-Threads.
    /// Ohne JACK-Server: `Err` mit einer Meldung für die Oberfläche. Dann kann das Programm
    /// mit [`Engine::ohne_audio`] ohne Ton weiterlaufen.
    pub fn starten(konfig: Konfig, samples: Box<dyn SampleQuelle>) -> Result<Engine, String> {
        let (client, st, verkabelt) = treiber::jack_starten(&konfig, &konfig.verkabelung, |sr, n| steuerung::paar(sr, optionen_mit(&konfig, n)))?;
        let e = Engine::zusammensetzen(st, samples, Some(client), None, konfig);
        e.g.verkabelung.lock().unwrap().1 = verkabelt;
        Ok(e)
    }

    /// Geräte des Audio-Servers und die Verkabelung von OSYNTH (Einstellungen, Eingangswahl
    /// je Spur). Ohne Audio-Gerät: `verbunden == false`, leere Listen. Fragt den Audio-Server,
    /// nicht jedes Bild aufrufen.
    pub fn geraete(&self) -> Geraete {
        let jack = self.g.jack.lock().unwrap();
        let Some(c) = jack.as_ref() else { return Geraete::default() };
        let v = self.g.verkabelung.lock().unwrap();
        treiber::geraete(c.as_client(), &v.1, &v.0)
    }

    /// Verkabelung ändern (Ausgangsziel, Eingangsgerät, MIDI-Eingänge an/aus). Wirkt sofort,
    /// ohne die Engine neu zu starten, und bleibt beim Neu-Verbinden erhalten.
    pub fn verkabelung_setzen(&self, v: Verkabelung) {
        let jack = self.g.jack.lock().unwrap();
        let mut stand = self.g.verkabelung.lock().unwrap();
        if stand.0 == v {
            return;
        }
        stand.0 = v;
        if let Some(c) = jack.as_ref() {
            let (v, s) = &mut *stand;
            let gebraucht = s.gebraucht;
            treiber::verkabeln(c.as_client(), &self.g.konfig, v, s, gebraucht, true);
            let (midi, erstes, vorhanden) = (s.midi.clone(), s.erstes_geraet(), s.gesehen.2.clone());
            drop(stand);
            let mut innen = self.g.innen.lock().unwrap();
            innen.midi_vorhanden_setzen(vorhanden);
            innen.midi_quellen_setzen(midi);
            innen.eingangsgeraet_setzen(erstes);
        }
    }

    /// Puffergröße beim Audio-Server anfragen (Frames, z. B. 128 … 2048). Unter PipeWire setzt
    /// das `node.force-quantum` am Knoten von OSYNTH: Es gilt, solange OSYNTH läuft, und für
    /// alles, was am selben Gerät hängt (ein Gerät hat nur einen Takt). Nichts wird dauerhaft
    /// im System verstellt; nach dem Beenden gilt wieder die Vorgabe von PipeWire.
    /// Ohne Audio-Gerät: `Err`.
    pub fn puffer_setzen(&self, frames: u32) -> Result<(), String> {
        let jack = self.g.jack.lock().unwrap();
        let c = jack.as_ref().ok_or("Kein Audio-Gerät verbunden")?;
        c.as_client().set_buffer_size(frames).map_err(|e| format!("Puffergröße {frames}: {e}"))
    }

    /// Engine ohne Audio-Gerät (48 kHz): Transport, Pegel und Plugins laufen in Echtzeit weiter,
    /// der Ton geht nirgends hin (außer in `Konfig::mitschnitt`). `Status::verbunden` ist `false`.
    /// Verbindet sich **nie von selbst** mit JACK (Demo, Tests, Vorführung bleiben stumm),
    /// `Konfig::neu_verbinden_s` wird hier ignoriert. Für „ohne Ton weiter, bis JACK kommt“
    /// gibt es [`Engine::ohne_audio_bis_jack`].
    pub fn ohne_audio(mut konfig: Konfig, samples: Box<dyn SampleQuelle>) -> Engine {
        konfig.neu_verbinden_s = None;
        Engine::leerlauf_engine(konfig, samples)
    }

    /// Wie [`Engine::ohne_audio`], versucht aber alle `Konfig::neu_verbinden_s` Sekunden, JACK
    /// zu erreichen (Fallback des Programms, wenn PipeWire beim Start fehlt).
    pub fn ohne_audio_bis_jack(konfig: Konfig, samples: Box<dyn SampleQuelle>) -> Engine {
        Engine::leerlauf_engine(konfig, samples)
    }

    fn leerlauf_engine(konfig: Konfig, samples: Box<dyn SampleQuelle>) -> Engine {
        let (st, kern) = steuerung::paar(48000, optionen(&konfig));
        let mitschnitt = konfig.mitschnitt.clone();
        Engine::zusammensetzen(st, samples, None, Some(Leerlauf::starten(kern, 48000, mitschnitt)), konfig)
    }

    /// Mit JACK (neu) verbinden, z. B. wenn der Server später kommt, weg war oder die
    /// Abtastrate gewechselt hat. Projekt, Transport, Auswahl und Einstellungen bleiben;
    /// Plugins starten mit ihrem Zustand neu, Samples werden für die neue Rate gerendert.
    /// Ohne Erfolg läuft die Engine ohne Audio-Gerät weiter.
    pub fn neu_verbinden(&self) -> Result<(), String> {
        self.g.verbinden()
    }

    /// Ordner für Aufnahmen setzen (z. B. `<Projekt>/Aufnahmen` nach Projektwechsel).
    /// Gilt ab der nächsten Aufnahme; bleibt beim Neu-Verbinden erhalten.
    pub fn aufnahme_ordner_setzen(&self, ordner: PathBuf) {
        self.g.innen.lock().unwrap().aufnahme_ordner_setzen(ordner);
    }

    fn zusammensetzen(
        st: steuerung::Steuerung,
        quelle: Box<dyn SampleQuelle>,
        jack: Option<treiber::JackClient>,
        leerlauf: Option<Leerlauf>,
        konfig: Konfig,
    ) -> Engine {
        let halt = Arc::new(AtomicBool::new(false));
        let g = Arc::new(Geteilt {
            innen: Mutex::new(st),
            quelle: Mutex::new(quelle),
            jack: Mutex::new(jack),
            leerlauf: Mutex::new(leerlauf),
            verkabelung: Mutex::new((konfig.verkabelung.clone(), treiber::Verkabelt::default())),
            wecker: Mutex::new(None),
            konfig,
        });
        let pflege = {
            let g = g.clone();
            let halt = halt.clone();
            std::thread::Builder::new()
                .name("osynth-pflege".into())
                .spawn(move || pflege_schleife(&g, &halt))
                .expect("Thread")
        };
        Engine { g, pflege: Some(pflege), halt, parameter_cache: Mutex::new(Default::default()) }
    }

    /// Rückruf, den der Pflege-Thread aufruft, sobald im Stillstand ein Ereignis eintrifft,
    /// sich Transport-/Schutz-/Plugin-Zustand ändert oder Live-Signal anliegt – für echten
    /// 0-Hz-Idle in der Oberfläche ohne dauerhaftes Polling.
    pub fn wecker_setzen(&self, wecker: Option<Arc<dyn Fn() + Send + Sync>>) {
        *self.g.wecker.lock().unwrap() = wecker;
    }

    /// Projekt abgleichen. Billig, wenn sich nichts geändert hat.
    pub fn projekt(&self, p: &Projekt) {
        let q = self.g.quelle.lock().unwrap();
        self.g.innen.lock().unwrap().projekt(p, &**q);
    }

    /// Sample-Quelle austauschen (anderes Projekt geöffnet), ohne die Engine neu zu starten.
    /// Wirkt beim nächsten [`Engine::projekt`].
    pub fn samples_setzen(&self, quelle: Box<dyn SampleQuelle>) {
        *self.g.quelle.lock().unwrap() = quelle;
    }

    pub fn befehl(&self, b: Befehl) {
        self.g.innen.lock().unwrap().befehl(b);
    }

    pub fn status(&self) -> Status {
        self.g.innen.lock().unwrap().status()
    }

    /// Auslastung des Audio-Threads seit Start oder seit [`Engine::last_zuruecksetzen`].
    pub fn last(&self) -> Last {
        self.g.innen.lock().unwrap().anzeige.last.bericht()
    }

    /// Höchstwerte je Plugin-Prozess seit dem letzten Aufruf (Rechenzeit, Weckzeit, Rundlauf).
    pub fn plugin_spitzen(&self) -> Vec<PluginSpitze> {
        self.g.innen.lock().unwrap().plugin_spitzen()
    }

    /// Zähler von [`Engine::last`] auf null (vor einem Messlauf).
    pub fn last_zuruecksetzen(&self) {
        let innen = self.g.innen.lock().unwrap();
        innen.anzeige.last.zuruecksetzen();
        innen.anzeige.aussetzer.store(0, Ordering::Relaxed);
    }

    pub fn ereignisse(&self) -> Vec<Ereignis> {
        self.g.innen.lock().unwrap().ereignisse()
    }

    /// Zuletzt gesicherte Zustände der laufenden Plugins (Plugin-ID, Bytes), ohne die Prozesse
    /// zu fragen; die Aufsicht sichert jede Sekunde. Für Stellen ohne Zeit zum Warten (Beenden
    /// über einen anderen Weg, Plugin antwortet nicht rechtzeitig). Sonst
    /// [`Befehl::PluginZustaendeHolen`].
    pub fn gesicherte_plugin_zustaende(&self) -> Vec<(String, Vec<u8>)> {
        self.g.innen.lock().unwrap().gesicherte_zustaende()
    }

    /// Parameter eines Plugins (`Plugin.id`), wie das Plugin sie meldet (Name, Anzeigetext,
    /// Standardwert). Fragt die Plugin-Aufsicht, nicht den Audio-Thread; das letzte Ergebnis
    /// wird zwischengespeichert und bei einem Fehler erneut geliefert.
    ///
    /// Eigene Geräte (`Plugin::eigen`): die Liste aus `EigenGeraet::parameter` mit den Werten
    /// des zuletzt abgeglichenen Projekts (Wert und Standard normiert, Text mit Einheit).
    pub fn plugin_parameter(&self, plugin_id: &str) -> Vec<osynth_plugin_host::ParamInfo> {
        let host = {
            let innen = self.g.innen.lock().unwrap();
            if let Some(v) = innen.eigen_parameter(plugin_id) {
                return v;
            }
            innen.host.clone()
        };
        match host.parameter(plugin_id) {
            Ok(v) => {
                self.parameter_cache.lock().unwrap().insert(plugin_id.to_string(), v.clone());
                v
            }
            Err(_) => self.parameter_cache.lock().unwrap().get(plugin_id).cloned().unwrap_or_default(),
        }
    }

    /// Geteilter Zustand eines eigenen Geräts (`Plugin::id`, OSY-29): Pegel, Pegelminderung,
    /// Dynamik je Band und die Abgriffe für den Analyzer (`osynth_geraete::Anzeige`). `None`:
    /// kein eigenes Gerät mit dieser ID im zuletzt abgeglichenen Projekt. Derselbe `Arc` gilt,
    /// solange das Gerät im Projekt ist, auch über Neuaufbau und Neu-Verbinden hinweg.
    pub fn geraet(&self, plugin_id: &str) -> Option<Arc<osynth_geraete::Geteilt>> {
        self.g.innen.lock().unwrap().eigenes_geraet(plugin_id)
    }

    /// Projekt offline als WAV rendern (ohne Audio-Gerät, schneller als Echtzeit).
    /// Läuft im aufrufenden Thread; `fortschritt` wird regelmäßig aufgerufen (0…1).
    /// Plugins laufen dabei in eigenen Prozessen. Löst der Ausgangsschutz aus, gibt es
    /// keine Datei, sondern `Err` mit dem Grund.
    pub fn exportieren(
        projekt: &Projekt,
        samples: &dyn SampleQuelle,
        export: &Export,
        fortschritt: &mut dyn FnMut(f32),
    ) -> Result<PathBuf, String> {
        export::exportieren(projekt, samples, export, fortschritt)
    }

    /// Erweiterter Offline-Export (OSY-35): Master oder Stems je Spur/Bus, WAV/FLAC/MP3,
    /// optionales Normalisieren. Läuft durch denselben `Kern::prozess` wie die Wiedergabe.
    pub fn exportieren_erweitert(
        projekt: &Projekt,
        samples: &dyn SampleQuelle,
        opt: &ExportOptionen,
        fortschritt: &mut dyn FnMut(f32),
    ) -> Result<ExportErgebnis, String> {
        export::exportieren_erweitert(projekt, samples, opt, fortschritt)
    }

    /// Spur offline als 32-Bit-Float-WAV einfrieren (OSY-32, vor Fader/Pan/Sends).
    /// Liefert `(start_schlaege, ende_schlaege)` inkl. Ausklang.
    #[allow(clippy::too_many_arguments)]
    pub fn spur_einfrieren(
        projekt: &Projekt,
        spur_id: &str,
        samples: &dyn SampleQuelle,
        ziel_wav: &Path,
        abtastrate: u32,
        mit_effekten: bool,
        ausklang_s: f64,
        fortschritt: &mut dyn FnMut(f32),
    ) -> Result<(f64, f64), String> {
        export::spur_einfrieren(projekt, spur_id, samples, ziel_wav, abtastrate, mit_effekten, ausklang_s, fortschritt)
    }
}

/// Pflege-Thread: alle 10 ms Hintergrundarbeit, jede Sekunde Gerätelatenz lesen und, wenn
/// gewünscht, neu verbinden. Audio-Eingänge verbinden, sobald eine Spur sie braucht, und
/// wieder lösen, wenn nicht mehr. PM-QoS solange abgespielt wird.
fn pflege_schleife(g: &Geteilt, halt: &AtomicBool) {
    let mut pm_qos: Option<std::fs::File> = None;
    let mut letzte_sekunde = std::time::Instant::now();
    let mut letzter_versuch = std::time::Instant::now();
    let mut weck_stand = steuerung::UiWeckStand::default();
    while !halt.load(Ordering::Relaxed) {
        let (spielt, verbunden, gebraucht, wecken) = {
            let mut s = g.innen.lock().unwrap();
            s.pflegen();
            (
                s.anzeige.spielt.load(Ordering::Relaxed),
                s.anzeige.verbunden.load(Ordering::Relaxed),
                s.eingaenge_gebraucht(),
                s.ui_wecken_noetig(&mut weck_stand),
            )
        };
        if wecken
            && let Some(w) = g.wecker.lock().unwrap().clone()
        {
            w();
        }
        let sekunde = letzte_sekunde.elapsed() >= Duration::from_secs(1);
        let eingaenge_neu = g.verkabelung.lock().unwrap().1.gebraucht != gebraucht;
        if sekunde || eingaenge_neu {
            if sekunde {
                letzte_sekunde = std::time::Instant::now();
            }
            let (lat, midi) = {
                let jack = g.jack.lock().unwrap();
                // Gerät eingesteckt oder abgezogen: neu verkabeln (MIDI-Keyboard, Interface);
                // Spur scharf geschaltet oder Mithören an/aus: ihre Eingänge verbinden/lösen
                let midi = jack.as_ref().and_then(|c| {
                    let mut v = g.verkabelung.lock().unwrap();
                    let (e, s) = &mut *v;
                    treiber::verkabeln(c.as_client(), &g.konfig, e, s, gebraucht, false).then(|| (s.midi.clone(), s.erstes_geraet(), s.gesehen.2.clone()))
                });
                if eingaenge_neu && jack.is_some() {
                    // PipeWire meldet die Latenz des frisch verbundenen Eingangs erst kurz
                    // danach: in 200 ms noch einmal lesen, nicht erst in einer Sekunde
                    letzte_sekunde = std::time::Instant::now() - Duration::from_millis(800);
                }
                (jack.as_ref().map(|c| treiber::geraet_latenz(c, gebraucht)), midi)
            };
            if let Some((ein, aus, midi)) = lat {
                g.innen.lock().unwrap().geraet_latenz_setzen(ein, aus, midi);
            }
            if let Some((m, erstes, vorhanden)) = midi {
                let mut innen = g.innen.lock().unwrap();
                innen.midi_vorhanden_setzen(vorhanden);
                innen.midi_quellen_setzen(m);
                innen.eingangsgeraet_setzen(erstes);
            }
            if let Some(s) = g.konfig.neu_verbinden_s {
                if !verbunden && letzter_versuch.elapsed().as_secs_f64() >= s {
                    letzter_versuch = std::time::Instant::now();
                    let _ = g.verbinden();
                }
            }
        }
        let qos = if g.jack.lock().unwrap().is_some() { g.konfig.pm_qos_us } else { None };
        match (qos, spielt, pm_qos.is_some()) {
            (Some(us), true, false) => {
                use std::io::Write;
                if let Ok(mut f) = std::fs::OpenOptions::new().write(true).open("/dev/cpu_dma_latency")
                    && f.write_all(&us.to_ne_bytes()).is_ok()
                {
                    pm_qos = Some(f);
                }
            }
            (_, false, true) => pm_qos = None,
            _ => {}
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.halt.store(true, Ordering::Relaxed);
        if let Some(t) = self.pflege.take() {
            let _ = t.join();
        }
        if let Some(c) = self.g.jack.lock().unwrap().take() {
            // Kern wird hier (außerhalb des Audio-Threads) freigegeben
            let _ = c.deactivate();
        }
        if let Some(l) = self.g.leerlauf.lock().unwrap().take() {
            l.anhalten();
        }
    }
}

/// Sample-Datei dekodieren (WAV, FLAC, MP3, OGG, AIFF) wie für die Wiedergabe, in der
/// Originalrate: `(Kanäle, Abtastrate)`. Für Hintergrund-Analysen der Oberfläche (OSY-55:
/// Transienten für Flex Time). Nicht im Audio-Thread aufrufen.
pub fn sample_lesen(pfad: &std::path::Path) -> Result<(Vec<Vec<f32>>, u32), String> {
    samples::dekodieren(pfad).map(|r| (r.kanaele, r.rate))
}

/// Hilfsfunktion: Pfad mit `~` am Anfang auflösen.
pub fn heim_aufloesen(p: &str) -> PathBuf {
    if let Some(rest) = p.strip_prefix("~/")
        && let Ok(h) = std::env::var("HOME") {
            return Path::new(&h).join(rest);
        }
    PathBuf::from(p)
}

/// Interne Schnittstelle für reproduzierbare Benchmarks (`examples/export_resample_bench.rs`).
#[doc(hidden)]
pub mod bench_intern {
    use super::ExportFormat;
    use std::path::Path;

    pub fn sample_umrechnen(x: &[f32], von: u32, nach: u32) -> Vec<f32> {
        crate::samples::umrechnen(x, von, nach)
    }

    pub fn sample_umrechnen_um(x: &[f32], r: f64) -> Vec<f32> {
        crate::samples::umrechnen_um(x, r)
    }

    pub fn datei_schreiben(ziel: &Path, sr: u32, format: ExportFormat, l: &[f32], r: &[f32]) -> Result<(), String> {
        crate::export_kodierer::datei_schreiben(ziel, sr, format, l, r)
    }

    pub struct BenchBandlauf(crate::band::Bandlauf);

    impl BenchBandlauf {
        pub fn neu() -> Self {
            BenchBandlauf(crate::band::Bandlauf::neu())
        }

        pub fn faktor_setzen(&mut self, v: f64) {
            self.0.faktor_setzen(v);
        }

        pub fn bedarf(&mut self, n: usize) -> usize {
            self.0.bedarf(n)
        }

        pub fn fuellen(&mut self, m: usize, mut f: impl FnMut(&mut [f32], &mut [f32])) {
            let (l, r, _, _) = self.0.teile(m);
            f(l, r);
            self.0.angehaengt(m);
        }

        pub fn ausgeben(&mut self, aus_l: &mut [f32], aus_r: &mut [f32]) {
            self.0.ausgeben(aus_l, aus_r);
        }
    }
}
