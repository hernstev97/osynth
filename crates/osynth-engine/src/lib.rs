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
// `!(x > 0.0)` ist hier Absicht: fängt auch NaN ab.
#![allow(clippy::neg_cmp_op_on_partial_ord, clippy::type_complexity)]
use osynth_modell::{Inhalt, Projekt, SampleVerweis};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

mod aufnahme;
mod clips;
mod export;
mod gemeinsam;
mod graph;
mod kern;
mod messung;
mod metronom;
mod pruefstand;
mod samples;
mod steuerung;
mod treiber;
mod zeit;

#[cfg(test)]
mod tests_intern;

pub use gemeinsam::MidiEin;
pub use graph::{SidechainWahl, routing_pruefen, sidechain_quellen};
pub use pruefstand::{PruefOptionen, Pruefstand};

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
    /// Anzahl Audio-Eingänge für die Aufnahme (JACK-Ports `in_1` …), höchstens 8
    pub eingaenge: u16,
    /// System-Eingänge (Audio und MIDI) automatisch mit OSYNTH verbinden
    pub eingaenge_verbinden: bool,
    /// Hierhin schreibt die Aufnahme ihre WAV-Dateien
    pub aufnahme_ordner: PathBuf,
    /// Solange abgespielt wird: CPU-Tiefschlaf auf diese Aufwachzeit begrenzen
    /// (`/dev/cpu_dma_latency`, Durchstich Abschnitt 2). `None` = aus.
    pub pm_qos_us: Option<i32>,
    /// Wie lange der Audio-Thread auf Plugins wartet, Anteil der Blockdauer
    pub frist_anteil: f64,
    /// Kopfhörer-Modus beim Start (Stevens Entscheidung: an): fester Lautstärkedeckel am
    /// Ausgang. Die Schutzgrenze bleibt +6 dBFS (Entscheidung 28.11.).
    pub kopfhoerer: bool,
    /// Deckel im Kopfhörer-Modus, dB (Standard −12)
    pub kopfhoerer_deckel_db: f64,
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
            aufnahme_ordner: daten.join("osynth").join("aufnahmen"),
            pm_qos_us: Some(20),
            frist_anteil: 0.6,
            kopfhoerer: true,
            kopfhoerer_deckel_db: -12.0,
            aufnahme_korrektur_samples: 0,
            auto_mithoeren: true,
            neu_verbinden_s: Some(3.0),
            mitschnitt: None,
        }
    }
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
    /// Kopfhörer-Modus (Stevens Entscheidung): hinter allem liegt ein fester Lautstärkedeckel
    /// `deckel_db`; die Schutzgrenze bleibt +6 dBFS. Gilt fürs Programm.
    KopfhoererModus { an: bool, deckel_db: f64 },
    /// Spur ausgewählt: Live-MIDI vom Keyboard spielt auf dieser Spur (wie Logic)
    SpurAusgewaehlt { spur_id: Option<String> },
    /// Integrierte Lautheit neu beginnen (Klick auf die Anzeige)
    LautheitZuruecksetzen,
    /// Auto-Input-Monitoring (Logic): eine Spur mit R und ohne I hört ihren Eingang nur während
    /// der Aufnahme. Aus: Spuren mit R hören immer mit.
    AutoMithoeren(bool),
    /// Plugin nach wiederholten Abstürzen (Zustand `Fehler`) erneut starten, mit letztem Zustand
    PluginNeuStarten { plugin_id: String },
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
    /// Auslastung des Audio-Threads in Prozent der Blockdauer
    pub cpu: f32,
    pub aussetzer: u32,
    pub schutz: Schutz,
    /// Pegel je Kanal: (Spur- oder Bus-ID, Pegel). Master unter der ID "master".
    pub pegel: Vec<(String, Pegel)>,
    /// Lautheit am Master
    pub lufs_kurz: f32,
    pub lufs_integriert: f32,
    pub true_peak_db: f32,
    /// Zustand je Plugin-ID
    pub plugins: Vec<(String, PluginZustand)>,
    /// Rechenzeit je Plugin-Instanz (`Plugin.id`) in Prozent der Blockdauer, geglättet
    pub plugin_cpu: Vec<(String, f32)>,
    /// Kopfhörer-Modus an
    pub kopfhoerer: bool,
    /// Lautstärkedeckel im Kopfhörer-Modus, dB
    pub kopfhoerer_deckel_db: f64,
    /// aktuelle Grenze des Ausgangsschutzes in dBFS (+6 bzw. 0 im Kopfhörer-Modus)
    pub schutz_grenze_db: f64,
    /// wie oft der Schutz seit Programmstart ausgelöst hat
    pub schutz_ausloesungen: u32,
    /// Lautheitsumfang (LRA) am Master, LU
    pub lra: f32,
    /// Neben-Eingänge (Sidechain) je geladenem Plugin (`Plugin.id`): Kanalzahl je Bus, wie das
    /// Plugin sie meldet. Fehlt ein Plugin hier, ist es (noch) nicht geladen.
    pub neben_eingaenge: Vec<(String, Vec<u32>)>,
}

/// Seltene Ereignisse aus der Engine.
#[derive(Clone, Debug, PartialEq)]
pub enum Ereignis {
    PluginAbgestuerzt { plugin_id: String, name: String },
    PluginNeuGestartet { plugin_id: String, name: String, ms: u32 },
    /// Parameter im Plugin-Fenster geändert (für Makros, Vergleich, Projekt)
    ParameterGeaendert { plugin_id: String, param_id: u32, wert: f64 },
    /// Neuer Plugin-Zustand liegt vor (wird beim Speichern abgelegt)
    PluginZustand { plugin_id: String, zustand: Vec<u8> },
    /// Aufnahme beendet: Audio-Datei bzw. Noten für die Spur
    AudioAufgenommen { spur_id: String, datei: PathBuf, position: f64 },
    MidiAufgenommen { spur_id: String, noten: Vec<osynth_modell::Note>, position: f64 },
    SchutzAusgeloest { grund: String },
    Fehler(String),
    /// Plugin-Fenster wurde vom Nutzer geschlossen
    PluginFensterGeschlossen { plugin_id: String },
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

/// Fortschritt eines Exports, 0…1, oder Ergebnis.
#[derive(Clone, Debug, PartialEq)]
pub enum ExportStand {
    Laeuft(f32),
    Fertig { datei: PathBuf, spitze_db: f32 },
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
        let ergebnis = treiber::jack_starten(&self.konfig, |sr| steuerung::paar(sr, optionen(&self.konfig)));
        let mut leer = self.leerlauf.lock().unwrap();
        match ergebnis {
            Ok((client, neu)) => {
                if let Some(l) = leer.take() {
                    l.anhalten();
                }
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
    steuerung::SteuerOptionen {
        kern: kern::KernOptionen {
            frist: kern::Frist::Anteil(konfig.frist_anteil.clamp(0.05, 0.9)),
            eingaenge: konfig.eingaenge as usize,
            ausgang_db: konfig.ausgang_db,
            einblenden: true,
            klick: true,
            kopfhoerer: konfig.kopfhoerer,
            deckel_db: konfig.kopfhoerer_deckel_db,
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
        let opt = optionen(&konfig);
        let (client, st) = treiber::jack_starten(&konfig, |sr| steuerung::paar(sr, opt))?;
        Ok(Engine::zusammensetzen(st, samples, Some(client), None, konfig))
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

    pub fn ereignisse(&self) -> Vec<Ereignis> {
        self.g.innen.lock().unwrap().ereignisse()
    }

    /// Parameter eines Plugins (`Plugin.id`), wie das Plugin sie meldet (Name, Anzeigetext,
    /// Standardwert). Fragt die Plugin-Aufsicht, nicht den Audio-Thread; das letzte Ergebnis
    /// wird zwischengespeichert und bei einem Fehler erneut geliefert.
    pub fn plugin_parameter(&self, plugin_id: &str) -> Vec<osynth_plugin_host::ParamInfo> {
        let host = self.g.innen.lock().unwrap().host.clone();
        match host.parameter(plugin_id) {
            Ok(v) => {
                self.parameter_cache.lock().unwrap().insert(plugin_id.to_string(), v.clone());
                v
            }
            Err(_) => self.parameter_cache.lock().unwrap().get(plugin_id).cloned().unwrap_or_default(),
        }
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
}

/// Pflege-Thread: alle 10 ms Hintergrundarbeit, jede Sekunde Gerätelatenz lesen und, wenn
/// gewünscht, neu verbinden. PM-QoS solange abgespielt wird.
fn pflege_schleife(g: &Geteilt, halt: &AtomicBool) {
    let mut pm_qos: Option<std::fs::File> = None;
    let mut letzte_sekunde = std::time::Instant::now();
    let mut letzter_versuch = std::time::Instant::now();
    while !halt.load(Ordering::Relaxed) {
        let (spielt, verbunden) = {
            let mut s = g.innen.lock().unwrap();
            s.pflegen();
            (s.anzeige.spielt.load(Ordering::Relaxed), s.anzeige.verbunden.load(Ordering::Relaxed))
        };
        if letzte_sekunde.elapsed() >= Duration::from_secs(1) {
            letzte_sekunde = std::time::Instant::now();
            let lat = g.jack.lock().unwrap().as_ref().map(treiber::geraet_latenz);
            if let Some((ein, aus, midi)) = lat {
                g.innen.lock().unwrap().geraet_latenz_setzen(ein, aus, midi);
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

/// Hilfsfunktion: Pfad mit `~` am Anfang auflösen.
pub fn heim_aufloesen(p: &str) -> PathBuf {
    if let Some(rest) = p.strip_prefix("~/")
        && let Ok(h) = std::env::var("HOME") {
            return Path::new(&h).join(rest);
        }
    PathBuf::from(p)
}
