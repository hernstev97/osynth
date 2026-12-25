//! Fremdes Plugin als Kandidat: CLAP, VST3 (auch über yabridge/Wine) oder `echo` im
//! Plugin-Prozess `osynth-plugin-worker`, genau so geladen, wie OSYNTH es tut.
//!
//! ## Was der Kandidat tut
//! [`PluginKandidat::oeffnen`] startet einen Plugin-Prozess. [`Kandidat::rechnen`] rechnet das
//! Signal Block für Block über den gemeinsamen Speicher: Eingang schreiben, Ereignisse und
//! Transport setzen, den Prozess anstoßen, auf das Ergebnis warten. Es läuft kein Audio-Server
//! und kein Fenster, die Frist je Block ist lang (Vorgabe 30 s, [`PluginKandidat::frist_setzen`]).
//! Kommt ein Block nicht (Frist vorbei, Prozess beendet, Prozess hängt am vorigen Block), ist das
//! ein Fehler; der Prozess wird dann beendet, und erst [`Kandidat::neu_starten`] bringt den
//! Kandidaten zurück.
//!
//! Vor einem Neustart und beim Verwerfen endet der Prozess über `Request::Quit` und wird dann
//! eingesammelt. So räumt auch yabridge auf: Nach einem harten Ende bleibt je Start ein
//! Socket-Ordner `yabridge-<Plugin>-…` unter `$XDG_RUNTIME_DIR` liegen.
//!
//! Der Transport ist bei jedem Lauf derselbe: Er spielt, 120 BPM, 4/4, und die Position zählt die
//! Samples seit dem letzten `neu_starten` (die Einlaufzeit eingeschlossen).
//!
//! `blockzeiten_ns` ist die Zeit, die der Plugin-Prozess um den Aufruf des Plugins herum misst
//! (`Header::plugin_ns`), also ohne den Weg zwischen den Prozessen. `latenz` ist der Stand von
//! `Header::plugin_latency`.
//!
//! ## Parameter und Zustand über einen Neustart
//! Der Kandidat merkt sich, was gesetzt wurde, und stellt es nach jedem Neustart wieder her:
//!
//! 1. Den Zustand aus [`Kandidat::zustand_setzen`] (roh, wie `GetState` ihn liefert). Er ist die
//!    Grundlage: Ein neuer Zustand verwirft die vorher gesetzten Parameter.
//! 2. Danach die Parameter aus [`Kandidat::parameter_setzen`] und
//!    [`Kandidat::parameter_setzen_text`], je ID ein Eintrag, in der Reihenfolge des letzten
//!    Setzens. Sie gehen als Parameter-Ereignisse am Anfang eines Blocks an das Plugin, höchstens
//!    [`EREIGNISSE_JE_BLOCK`] je Block.
//! 3. Dann rechnet der Kandidat die Einlaufzeit Stille (Vorgabe 1 s,
//!    [`PluginKandidat::einlauf_setzen`]), damit gleitende Parameter angekommen sind, und wartet,
//!    bis der Hauptthread des Plugin-Prozesses nachgezogen hat: Ein CLAP-Plugin, das sich wegen
//!    geänderter Latenz neu aktivieren will (`request_restart`), tut das hier und nicht mitten in
//!    der Messung. Passiert es doch während `rechnen`, ist das ein Fehler.
//!
//! Ein Parameter, der zwischen `neu_starten` und `rechnen` gesetzt wird, kommt mit dem ersten
//! Block der Messung an und gleitet dort hinein. Für eine Messung im eingeschwungenen Zustand
//! also erst setzen, dann `neu_starten`.
//!
//! [`Kandidat::info`] nennt genau diese gesetzten Parameter mit dem gesendeten Wert und seiner
//! Anzeige, dazu SHA-256 des gesetzten Zustands.
//!
//! ## Text in Werte
//! [`Kandidat::parameter_setzen_text`] fragt zuerst das Plugin (`Request::ParamValue`) und prüft
//! die Antwort an der Anzeige des Plugins. Kann das Plugin es nicht (viele VST3-Plugins) oder
//! zeigt es danach etwas anderes, sucht [`super::anzeige::wert_suchen`] den Wert über die
//! Anzeige: Stufen der Reihe nach, stufenlose Parameter per Bisektion.
//!
//! ## Schnelle Betriebsart
//! Ein echter Neustart kostet bei Plugins über Wine jedes Mal einen Prozessstart (Pro-Q 4: etwa
//! 0,2 s, der erste Start mehrere Sekunden). Mit [`PluginKandidat::schnell_setzen`] behält
//! `neu_starten` den Prozess: Es stellt die wartenden Parameter zu und rechnet dann Stille für
//! die gemeldete Latenz plus die Einlaufzeit; der Transport springt auf 0 zurück. Filter und
//! Hüllkurven sind danach so leer, wie die Stille sie macht, nicht nachweislich wie nach einem
//! Start: Hallfahnen und alles, was länger als die Einlaufzeit nachklingt, bleiben, ebenso
//! innere Zähler des Plugins (Lage von FFT-Blöcken). Zwei Läufe sind dann nicht mehr sicher
//! bitgleich. Für lange Messreihen gedacht; die Vorgabe und der Maßstab für die Prüfreihe ist
//! der echte Neustart. Läuft kein Prozess mehr (nach einem Fehler), startet `neu_starten` auch
//! in dieser Betriebsart einen neuen.
//!
//! ## Was nicht auf das Bit sicher ist
//! Der Plugin-Prozess legt den Audio-Thread des Plugins schlafen, wenn 200 ms lang kein Block
//! kommt (CLAP `stop_processing`), und gleicht dann Parameter über `flush` ab. Das hängt an der
//! Uhr. Plugins, deren Klang davon abhängt, sind nicht wiederholbar messbar; die Prüf-Plugins
//! und alle bisher gemessenen stört es nicht.
//!
//! Eine geänderte Latenz trägt der Hauptthread des Plugin-Prozesses in den Speicherblock ein.
//! `neu_starten` wartet auf ihn, danach stimmt [`Kandidat::latenz`]. Voraussetzung ist, dass das
//! Plugin die Änderung meldet, während der Block mit dem Parameter gerechnet wird. Pro-Q 4 über
//! yabridge tut das (gemessen, siehe `docs/messungen/messplatz/proq4-parameter.md`). Ein Plugin,
//! das die Latenz erst später aus einem eigenen Thread meldet, kann nach `neu_starten` noch den
//! alten Wert zeigen.
use super::{Kandidat, Parameter, anzeige};
use crate::aufnahme::{KandidatInfo, ParamStand, Stereo};
use base64::Engine as _;
use osynth_ipc::{EV_PARAM, Ev, MAX_FRAMES, Outcome, Reply, Request, Shm, Transport, engine_send, engine_wait};
use osynth_plugin_host::{PluginSpec, Worker, cpu_seconds};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

/// Höchstens so viele Parameter-Ereignisse je Block. Der Speicherblock fasst 256 Ereignisse,
/// die VST3-Seite des Plugin-Prozesses aber nur 64 verschiedene Parameter je Block, und die
/// teilt sie mit Änderungen, die das Plugin selbst meldet.
pub const EREIGNISSE_JE_BLOCK: usize = 32;
const TEMPO: f64 = 120.0;
/// So lange wartet ein Block am Stück, bevor geprüft wird, ob der Prozess noch lebt.
const SCHEIBE_NS: u64 = 100_000_000;
/// Frist für Zustand holen und setzen (große Zustände, Wine)
const ZUSTAND_FRIST: Duration = Duration::from_secs(60);
/// So lange darf ein Prozess nach `Quit` zum Beenden brauchen.
const ENDE_FRIST: Duration = Duration::from_secs(2);
/// So oft darf sich ein Plugin beim Einlaufen hintereinander neu aktivieren.
const RUNDEN_MAX: usize = 20;

/// Zählt alle Plugin-Prozesse, die dieses Programm über [`PluginKandidat`] gestartet hat.
static PROZESS_STARTS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Wie viele Plugin-Prozesse dieses Programm bisher gestartet hat (jeder Start eines Plugins
/// über yabridge zeigt dem Nutzer eine Meldung; Messreihen mit `"halten": true` halten die Zahl
/// klein).
pub fn prozess_starts() -> u64 {
    PROZESS_STARTS.load(Ordering::Relaxed)
}

/// Beschreibung eines Plugins lesen: `clap:<pfad>[#<plugin-id>]`, `vst3:<pfad>[#<klassen-id>]`,
/// `echo[:<µs>]`. `~/` am Anfang des Pfads ist das Heimatverzeichnis. Die ID steht hinter dem
/// letzten `#`, wenn danach kein `/` mehr folgt (ein `#` in einem Ordnernamen bleibt Pfad).
pub fn spec_lesen(spec: &str) -> Result<PluginSpec, String> {
    if spec == "echo" {
        return Ok(PluginSpec::echo(0));
    }
    if let Some(us) = spec.strip_prefix("echo:") {
        let us: u64 = us.trim().parse().map_err(|_| format!("„{spec}“: hinter „echo:“ steht die Last je Block in ganzen Mikrosekunden"))?;
        return Ok(PluginSpec::echo(us * 1000));
    }
    let (format, rest) = spec.split_once(':').filter(|(f, _)| matches!(*f, "clap" | "vst3")).ok_or_else(|| format!("„{spec}“ ist keine Plugin-Beschreibung"))?;
    let (pfad, id) = match rest.rsplit_once('#') {
        Some((p, id)) if !id.contains('/') && !p.is_empty() => (p, Some(id.trim()).filter(|i| !i.is_empty())),
        _ => (rest, None),
    };
    if pfad.is_empty() {
        return Err(format!("„{spec}“: Pfad fehlt"));
    }
    if format == "vst3"
        && let Some(id) = id
        && !(id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        return Err(format!("„{spec}“: Die Klassen-ID eines VST3-Plugins hat 32 Hex-Zeichen"));
    }
    let pfad = match (pfad.strip_prefix("~/"), std::env::var("HOME")) {
        (Some(rest), Ok(h)) => format!("{h}/{rest}"),
        _ => pfad.to_string(),
    };
    let stamm: String = std::path::Path::new(&pfad).file_stem().map(|s| s.to_string_lossy().chars().take(60).collect()).unwrap_or_default();
    Ok(PluginSpec { format: format.to_string(), label: format!("{stamm} ({})", format.to_uppercase()), path: pfad, id: id.map(str::to_string) })
}

/// Ein Plugin im Plugin-Prozess. Siehe die Doku des Moduls.
pub struct PluginKandidat {
    spec_text: String,
    spec: PluginSpec,
    abtastrate: u32,
    blockgroesse: usize,
    worker: Option<Worker>,
    /// warum gerade kein Prozess läuft
    ausfall: String,
    name: String,
    zustand: Option<Vec<u8>>,
    zustand_sha: Option<String>,
    /// gesetzte Parameter in der Reihenfolge des letzten Setzens
    gesetzt: Vec<ParamStand>,
    /// Parameter, die mit dem nächsten Block an das Plugin gehen
    wartend: Vec<(u32, f64)>,
    /// Samples seit dem letzten `neu_starten`
    position: i64,
    zeiten: Vec<u64>,
    latenz: u32,
    einlauf_s: f64,
    schnell: bool,
    frist: Duration,
    /// Name und Stufen je Parameter-ID
    liste: Option<HashMap<u32, (String, u32)>>,
    /// wie oft das Plugin beim Einlaufen auf eine Neuaktivierung warten musste
    neu_aktiviert: u64,
    starts: u32,
    start_dauer: Duration,
}

impl PluginKandidat {
    /// Plugin-Prozess starten. `blockgroesse` höchstens 4096 (der größte Block des Hosts).
    pub fn oeffnen(spec: &str, abtastrate: u32, blockgroesse: usize) -> Result<PluginKandidat, String> {
        let s = spec_lesen(spec)?;
        if !(1..=MAX_FRAMES).contains(&blockgroesse) {
            return Err(format!("Blockgröße {blockgroesse}: erlaubt sind 1 bis {MAX_FRAMES} Samples"));
        }
        if abtastrate == 0 {
            return Err("Abtastrate 0".into());
        }
        if s.format != "echo" && !std::path::Path::new(&s.path).exists() {
            return Err(format!("Plugin nicht gefunden: {}", s.path));
        }
        let mut k = PluginKandidat {
            spec_text: spec.to_string(),
            spec: s,
            abtastrate,
            blockgroesse,
            worker: None,
            ausfall: "noch nicht gestartet".into(),
            name: String::new(),
            zustand: None,
            zustand_sha: None,
            gesetzt: Vec::new(),
            wartend: Vec::new(),
            position: 0,
            zeiten: Vec::new(),
            latenz: 0,
            einlauf_s: 1.0,
            schnell: false,
            frist: Duration::from_secs(30),
            liste: None,
            neu_aktiviert: 0,
            starts: 0,
            start_dauer: Duration::ZERO,
        };
        k.starten()?;
        Ok(k)
    }

    /// Einlaufzeit in Sekunden: so lange rechnet `neu_starten` Stille, nachdem Zustand und
    /// Parameter gesetzt sind. Vorgabe 1 s.
    pub fn einlauf_setzen(&mut self, sekunden: f64) {
        self.einlauf_s = if sekunden.is_finite() { sekunden.max(0.0) } else { 0.0 };
    }

    /// Schnelle Betriebsart: `neu_starten` behält den Prozess und rechnet nur die Einlaufzeit
    /// Stille. Vorgabe ist der echte Neustart (`false`). Siehe die Doku des Moduls.
    pub fn schnell_setzen(&mut self, schnell: bool) {
        self.schnell = schnell;
    }

    /// Frist je Block und je Anfrage an den Plugin-Prozess. Vorgabe 30 s.
    pub fn frist_setzen(&mut self, frist: Duration) {
        self.frist = frist.max(Duration::from_millis(1));
    }

    /// Prozess-ID des laufenden Plugin-Prozesses.
    pub fn pid(&self) -> Option<u32> {
        self.worker.as_ref().map(|w| w.pid())
    }

    /// Wie oft bisher ein Plugin-Prozess gestartet wurde (1 nach dem Öffnen).
    pub fn starts(&self) -> u32 {
        self.starts
    }

    /// Dauer des letzten Prozessstarts bis „bereit“ (Plugin geladen und aktiviert).
    pub fn start_dauer(&self) -> Duration {
        self.start_dauer
    }

    fn kein_prozess(&self) -> String {
        format!("{}: Plugin-Prozess läuft nicht ({}); neu_starten() startet ihn neu", self.spec_text, self.ausfall)
    }

    /// Prozess nach einem Ausfall hart beenden (er hängt oder das Zeilenprotokoll ist aus dem
    /// Tritt) und den Grund merken.
    fn ausfallen(&mut self, grund: String) -> String {
        self.worker = None;
        self.ausfall = grund.clone();
        format!("{}: {grund}", self.spec_text)
    }

    fn ende_status(w: &mut Worker) -> String {
        match w.child.try_wait() {
            Ok(Some(s)) => s.to_string(),
            _ => "Ende unbekannt".into(),
        }
    }

    /// Plugin-Prozess ordentlich beenden: erst `Quit`, damit er selbst endet und das Plugin
    /// aufräumen kann, dann einsammeln. yabridge entfernt nur so seinen Socket-Ordner unter
    /// `$XDG_RUNTIME_DIR`; nach einem harten Ende bleibt er liegen. Antwortet der Prozess nicht,
    /// beendet ihn `Worker::drop` hart.
    fn beenden(&mut self) {
        let Some(mut w) = self.worker.take() else { return };
        if w.is_alive() && w.request_frist(&Request::Quit, ENDE_FRIST).is_ok() {
            let t0 = Instant::now();
            while w.is_alive() && t0.elapsed() < ENDE_FRIST {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }

    /// Neuen Prozess starten (ein alter wird vorher beendet). Setzt weder Zustand noch Parameter.
    fn starten(&mut self) -> Result<(), String> {
        self.beenden();
        self.ausfall = "Start fehlgeschlagen".into();
        let t0 = Instant::now();
        let w = Worker::spawn(&self.spec, self.abtastrate).map_err(|e| format!("{}: {e}", self.spec_text))?;
        self.start_dauer = t0.elapsed();
        self.latenz = w.shm.header().plugin_latency.load(Ordering::Acquire);
        self.worker = Some(w);
        self.starts += 1;
        PROZESS_STARTS.fetch_add(1, Ordering::Relaxed);
        self.position = 0;
        if self.name.is_empty() {
            let r = self.anfrage(&Request::Info, self.frist)?;
            self.name = r.info.as_ref().and_then(|i| i["name"].as_str()).unwrap_or(&self.spec.label).to_string();
        }
        Ok(())
    }

    /// Anfrage über den Steuerkanal. Lehnt das Plugin ab, ist das ein Fehler mit seinem Text.
    /// Antwortet der Prozess nicht, wird er beendet (die Antwort käme sonst später und brächte
    /// das Zeilenprotokoll durcheinander).
    fn anfrage(&mut self, r: &Request, frist: Duration) -> Result<Reply, String> {
        if self.worker.is_none() {
            return Err(self.kein_prozess());
        }
        let w = self.worker.as_mut().expect("eben geprüft");
        match w.request_frist(r, frist) {
            Ok(rep) if rep.ok => Ok(rep),
            Ok(rep) => {
                let e = rep.error.unwrap_or_else(|| "abgelehnt".into());
                Err(if e.starts_with("ungültige Anfrage") { format!("{e} (osynth-plugin-worker ist älter als der Messplatz: neu bauen)") } else { e })
            }
            Err(e) => {
                let grund = if w.is_alive() { format!("Plugin-Prozess antwortet nicht innerhalb von {frist:?} ({e})") } else { format!("Plugin-Prozess ist beendet ({})", Self::ende_status(w)) };
                Err(self.ausfallen(grund))
            }
        }
    }

    /// Einmal durch die Schleife des Hauptthreads im Plugin-Prozess: Wenn die Antwort da ist, hat
    /// er alles verarbeitet, was die Blöcke davor ausgelöst haben (Parameter an den Controller,
    /// gemeldete Latenz, Wunsch nach Neuaktivierung). `CloseGui` ohne offenes Fenster tut sonst
    /// nichts.
    fn hauptthread(&mut self) -> Result<(), String> {
        self.anfrage(&Request::CloseGui, self.frist).map(|_| ())
    }

    fn shm(&self) -> Result<Arc<Shm>, String> {
        self.worker.as_ref().map(|w| w.shm.clone()).ok_or_else(|| self.kein_prozess())
    }

    fn transport(&self) -> Transport {
        let schlaege = self.position as f64 / self.abtastrate as f64 * (TEMPO / 60.0);
        Transport {
            playing: 1,
            recording: 0,
            looping: 0,
            ts_num: 4,
            ts_den: 4,
            _pad: 0,
            tempo: TEMPO,
            song_pos_beats: schlaege,
            bar_start_beats: (schlaege / 4.0).floor() * 4.0,
            loop_start_beats: 0.0,
            loop_end_beats: 0.0,
            song_pos_samples: self.position,
        }
    }

    /// Wartet, bis eine laufende Neuaktivierung des Plugins (CLAP `request_restart`) fertig ist.
    fn fortsetzung_abwarten(&mut self) -> Result<(), String> {
        let shm = self.shm()?;
        let h = shm.header();
        if h.pausiert.load(Ordering::Acquire) == 0 {
            return Ok(());
        }
        self.neu_aktiviert += 1;
        let t0 = Instant::now();
        while h.pausiert.load(Ordering::Acquire) != 0 {
            let w = self.worker.as_mut().expect("shm() hat geprüft");
            if !w.is_alive() {
                let grund = format!("Plugin-Prozess ist bei der Neuaktivierung beendet ({})", Self::ende_status(w));
                return Err(self.ausfallen(grund));
            }
            if t0.elapsed() > self.frist {
                return Err(self.ausfallen(format!("Neuaktivierung des Plugins dauert länger als {:?}", self.frist)));
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        Ok(())
    }

    /// Einen Block rechnen und die Rechenzeit des Plugins liefern. `streng`: Eine Neuaktivierung
    /// des Plugins ist ein Fehler (Messung); sonst wird sie abgewartet (Einlauf).
    fn block(&mut self, ein: [&[f32]; 2], aus: Option<[&mut [f32]; 2]>, streng: bool) -> Result<u64, String> {
        self.block_mit(ein, None, aus, streng)
    }

    /// Wie `block`, dazu ein Stereo-Signal für den ersten Neben-Eingang des Plugins (Sidechain).
    /// Mono-Busse bekommen die Mitte aus links und rechts, weitere Kanäle Stille, wie in
    /// `PluginPlatz::anstossen_neben` der Engine.
    fn block_mit(&mut self, ein: [&[f32]; 2], neben: Option<[&[f32]; 2]>, aus: Option<[&mut [f32]; 2]>, streng: bool) -> Result<u64, String> {
        const MITTEN_DRIN: &str = "Plugin aktiviert sich mitten in der Messung neu (meist geänderte Latenz). Der Block wäre ohne Plugin durchgelaufen. Parameter vor neu_starten() setzen, nicht danach";
        let n = ein[0].len();
        debug_assert!(n == ein[1].len() && n <= MAX_FRAMES);
        let shm = self.shm()?;
        let h = shm.header();
        if h.pausiert.load(Ordering::Acquire) != 0 {
            if streng {
                return Err(format!("{}: {MITTEN_DRIN}", self.spec_text));
            }
            self.fortsetzung_abwarten()?;
        }
        unsafe {
            h.input_mut(0, n).copy_from_slice(ein[0]);
            h.input_mut(1, n).copy_from_slice(ein[1]);
        }
        let ne = self.wartend.len().min(EREIGNISSE_JE_BLOCK);
        for (idx, (id, wert)) in self.wartend.drain(..ne).enumerate() {
            unsafe {
                h.set_event(idx, Ev { offset: 0, kind: EV_PARAM, param_id: id, value: wert, ..Default::default() });
            }
        }
        h.n_events.store(ne as u32, Ordering::Release);
        let mut gefuellt = 0u32;
        if let Some(q) = neben {
            let Some(d) = h.neben_ein_bus(0) else {
                return Err(format!("{}: Das Plugin hat keinen Neben-Eingang (Sidechain)", self.spec_text));
            };
            // Grenzen prüft `Shm::neben_kanal` gegen die eigene Mapping-Größe, nicht gegen den Header.
            for c in 0..d.im_vorrat as usize {
                let Some(idx) = (d.erster as usize).checked_add(c) else { break };
                let Some(k) = (unsafe { shm.neben_kanal(idx) }) else { break };
                let k = &mut k[..n];
                match (d.kanaele, c) {
                    (1, 0) => {
                        for (i, z) in k.iter_mut().enumerate() {
                            *z = 0.5 * (q[0][i] + q[1][i]);
                        }
                    }
                    (_, 0 | 1) => k.copy_from_slice(&q[c][..n]),
                    _ => k.fill(0.0),
                }
            }
            gefuellt = 1;
        }
        h.neben_ein_gefuellt.store(gefuellt, Ordering::Release);
        unsafe { h.set_transport(self.transport()) };
        let Some((seq, t0)) = engine_send(h, n as u32) else {
            return Err(self.ausfallen("Plugin-Prozess hängt noch am vorigen Block".into()));
        };
        let frist_ns = self.frist.as_nanos().min(u64::MAX as u128) as u64;
        let mut bis = SCHEIBE_NS.min(frist_ns);
        loop {
            let (o, _) = engine_wait(h, seq, t0, bis);
            if o == Outcome::Ok {
                break;
            }
            let w = self.worker.as_mut().expect("shm() hat geprüft");
            if !w.is_alive() {
                let grund = format!("Plugin-Prozess ist während eines Blocks beendet ({}), Position {} Samples", Self::ende_status(w), self.position);
                return Err(self.ausfallen(grund));
            }
            if bis >= frist_ns {
                return Err(self.ausfallen(format!("Block bei Position {} Samples kam nicht innerhalb von {:?}", self.position, self.frist)));
            }
            bis = (bis + SCHEIBE_NS).min(frist_ns);
        }
        // Wurde das Plugin vor diesem Block zur Neuaktivierung abgegeben, hat der Prozess den
        // Eingang nur durchgereicht.
        let pausiert = h.pausiert.load(Ordering::Acquire) != 0;
        self.position += n as i64;
        self.latenz = h.plugin_latency.load(Ordering::Acquire);
        if pausiert && streng {
            return Err(format!("{}: {MITTEN_DRIN}", self.spec_text));
        }
        if let Some([l, r]) = aus {
            unsafe {
                l.copy_from_slice(h.output_slice(0, n));
                r.copy_from_slice(h.output_slice(1, n));
            }
        }
        Ok(h.plugin_ns.load(Ordering::Relaxed))
    }

    /// `bloecke` Blöcke Stille rechnen; wartende Parameter gehen dabei an das Plugin.
    fn stille(&mut self, bloecke: usize) -> Result<(), String> {
        let null = vec![0.0f32; self.blockgroesse];
        for _ in 0..bloecke {
            self.block([&null, &null], None, false)?;
        }
        Ok(())
    }

    /// Wartende Parameter mit Blöcken Stille an das Plugin schicken.
    fn zustellen(&mut self) -> Result<(), String> {
        while !self.wartend.is_empty() {
            self.stille(1)?;
        }
        Ok(())
    }

    /// Wartende Parameter zustellen, `samples` Stille rechnen (auf ganze Blöcke aufgerundet), zur
    /// Ruhe kommen lassen.
    fn einlaufen(&mut self, samples: f64) -> Result<(), String> {
        self.zustellen()?;
        self.stille((samples / self.blockgroesse as f64).ceil() as usize)?;
        self.beruhigen()
    }

    fn einlauf_samples(&self) -> f64 {
        self.einlauf_s * self.abtastrate as f64
    }

    /// Wartet, bis der Plugin-Prozess nichts mehr nachzuholen hat. Je Runde: Hauptthread
    /// durchlaufen lassen (er sieht den Wunsch nach Neuaktivierung), einen Block Stille rechnen
    /// (der Audio-Thread gibt das Plugin dafür ab), die Neuaktivierung abwarten, Hauptthread noch
    /// einmal (er trägt die neue Latenz ein). War nichts, ist Ruhe.
    fn beruhigen(&mut self) -> Result<(), String> {
        for _ in 0..RUNDEN_MAX {
            let (latenz, zaehler) = (self.latenz, self.neu_aktiviert);
            self.hauptthread()?;
            self.stille(1)?;
            self.fortsetzung_abwarten()?;
            self.hauptthread()?;
            self.latenz = self.shm()?.header().plugin_latency.load(Ordering::Acquire);
            if self.neu_aktiviert == zaehler && self.latenz == latenz {
                return Ok(());
            }
        }
        Err(self.ausfallen(format!("Plugin kommt nicht zur Ruhe: nach {RUNDEN_MAX} Runden aktiviert es sich noch neu oder ändert seine Latenz")))
    }

    fn neu_aufbauen(&mut self) -> Result<(), String> {
        if self.schnell && self.worker.is_some() {
            // Erst die Parameter zustellen und die Latenz dazu abwarten, dann Stille für die
            // Latenz und die Einlaufzeit: Was vom letzten Lauf noch in der Vorausschau des
            // Plugins steckt, muss heraus sein.
            self.einlaufen(0.0)?;
            self.position = 0;
            return self.einlaufen(self.latenz as f64 + self.einlauf_samples());
        }
        self.starten()?;
        if let Some(z) = &self.zustand {
            let state_b64 = base64::engine::general_purpose::STANDARD.encode(z);
            self.anfrage(&Request::SetState { state_b64 }, ZUSTAND_FRIST).map_err(|e| format!("Zustand nach dem Neustart setzen: {e}"))?;
        }
        self.wartend = self.gesetzt.iter().map(|p| (p.id, p.normiert)).collect();
        self.einlaufen(self.einlauf_samples())
    }

    /// Name und Stufen eines Parameters aus der Liste des Plugins.
    fn eintrag(&mut self, id: u32) -> Result<(String, u32), String> {
        if self.liste.is_none() {
            self.parameter()?;
        }
        self.liste.as_ref().and_then(|l| l.get(&id).cloned()).ok_or_else(|| format!("{}: Parameter {id} gibt es nicht", self.name))
    }

    fn merken(&mut self, id: u32, name: String, normiert: f64, text: String) {
        self.gesetzt.retain(|p| p.id != id);
        self.gesetzt.push(ParamStand { id, name, normiert, text });
        self.wartend.retain(|(i, _)| *i != id);
        self.wartend.push((id, normiert));
    }
}

impl Drop for PluginKandidat {
    fn drop(&mut self) {
        self.beenden();
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

impl Kandidat for PluginKandidat {
    fn info(&self) -> KandidatInfo {
        KandidatInfo { name: self.name.clone(), spec: self.spec_text.clone(), parameter: self.gesetzt.clone(), zustand_sha256: self.zustand_sha.clone() }
    }

    fn abtastrate(&self) -> u32 {
        self.abtastrate
    }

    fn blockgroesse(&self) -> usize {
        self.blockgroesse
    }

    fn latenz(&mut self) -> u32 {
        if let Some(w) = &self.worker {
            self.latenz = w.shm.header().plugin_latency.load(Ordering::Acquire);
        }
        self.latenz
    }

    fn neu_starten(&mut self) -> Result<(), String> {
        let r = self.neu_aufbauen();
        // Ein halb aufgebauter Kandidat (Prozess läuft, Zustand fehlt) darf nicht weiterrechnen.
        if let Err(e) = &r
            && self.worker.is_some()
        {
            self.beenden();
            self.ausfall = e.clone();
        }
        r
    }

    fn rechnen(&mut self, ein: &Stereo) -> Result<Stereo, String> {
        self.rechnen_mit(ein, None)
    }

    fn hat_sidechain(&mut self) -> bool {
        self.worker.as_ref().is_some_and(|w| w.shm.header().neben_ein_bus(0).is_some())
    }

    fn rechnen_mit(&mut self, ein: &Stereo, sidechain: Option<&Stereo>) -> Result<Stereo, String> {
        if ein.l.len() != ein.r.len() {
            return Err(format!("Eingang: links {} Samples, rechts {}", ein.l.len(), ein.r.len()));
        }
        if let Some(sc) = sidechain
            && (sc.l.len() != ein.len() || sc.r.len() != ein.len())
        {
            return Err(format!("Sidechain: {} / {} Samples, das Hauptsignal hat {}", sc.l.len(), sc.r.len(), ein.len()));
        }
        self.zeiten.clear();
        let mut aus = Stereo::stille(ein.len());
        let b = self.blockgroesse;
        for (i, (((el, er), al), ar)) in ein.l.chunks(b).zip(ein.r.chunks(b)).zip(aus.l.chunks_mut(b)).zip(aus.r.chunks_mut(b)).enumerate() {
            let von = i * b;
            let neben = sidechain.map(|sc| [&sc.l[von..von + el.len()], &sc.r[von..von + el.len()]]);
            let ns = self.block_mit([el, er], neben, Some([al, ar]), true)?;
            self.zeiten.push(ns);
        }
        Ok(aus)
    }

    fn blockzeiten_ns(&self) -> &[u64] {
        &self.zeiten
    }

    fn cpu_sekunden(&self) -> Option<f64> {
        cpu_seconds(self.pid()?)
    }

    /// Liste des Plugins (`Request::Params`). Werte, die noch auf den nächsten Block warten,
    /// stehen schon mit ihrem neuen Wert und dessen Anzeige darin.
    fn parameter(&mut self) -> Result<Vec<Parameter>, String> {
        let r = self.anfrage(&Request::Params, self.frist)?;
        let roh = r.info.as_ref().and_then(|i| i["params"].as_array()).cloned().unwrap_or_default();
        let mut liste: Vec<Parameter> = roh
            .iter()
            .filter_map(|p| {
                Some(Parameter {
                    id: p["id"].as_u64()? as u32,
                    name: p["name"].as_str().unwrap_or_default().to_string(),
                    wert: p["value"].as_f64().unwrap_or(0.0),
                    standard: p["default"].as_f64().unwrap_or(0.0),
                    text: p["text"].as_str().unwrap_or_default().to_string(),
                    stufen: p["steps"].as_u64().unwrap_or(0) as u32,
                })
            })
            .collect();
        self.liste = Some(liste.iter().map(|p| (p.id, (p.name.clone(), p.stufen))).collect());
        for (id, wert) in self.wartend.clone() {
            if let Some(i) = liste.iter().position(|p| p.id == id) {
                liste[i].wert = wert;
                liste[i].text = self.parameter_text(id, wert).unwrap_or_default();
            }
        }
        Ok(liste)
    }

    fn parameter_setzen(&mut self, id: u32, normiert: f64) -> Result<(), String> {
        if !(0.0..=1.0).contains(&normiert) {
            return Err(format!("Parameter {id}: normierter Wert {normiert} liegt nicht in 0…1"));
        }
        let (name, _) = self.eintrag(id)?;
        let text = self.parameter_text(id, normiert).unwrap_or_default();
        if self.worker.is_none() {
            return Err(self.kein_prozess());
        }
        self.merken(id, name, normiert, text);
        Ok(())
    }

    fn parameter_setzen_text(&mut self, id: u32, text: &str) -> Result<(), String> {
        let (name, stufen) = self.eintrag(id)?;
        // Erst das Plugin selbst fragen, mit dem Text wie gegeben und dann nur mit der Zahl
        // (manche Plugins lesen „24“, aber nicht „24 dB/oct“). Seine Antwort gilt nur, wenn die
        // Anzeige sie bestätigt.
        for versuch in std::iter::once(text.to_string()).chain(anzeige::nur_zahl(text)) {
            if let Ok(r) = self.anfrage(&Request::ParamValue { id, text: versuch }, self.frist)
                && let Some(v) = r.info.as_ref().and_then(|i| i["value"].as_f64())
                && (0.0..=1.0).contains(&v)
                && let Ok(t) = self.parameter_text(id, v)
                && anzeige::passt(text, &t)
            {
                self.merken(id, name, v, t);
                return Ok(());
            }
        }
        if self.worker.is_none() {
            return Err(self.kein_prozess());
        }
        let (v, t) = anzeige::wert_suchen(text, stufen, &mut |v| self.parameter_text(id, v)).map_err(|e| format!("{}: Parameter {id} „{name}“: {e}", self.name))?;
        self.merken(id, name, v, t);
        Ok(())
    }

    fn parameter_text(&mut self, id: u32, normiert: f64) -> Result<String, String> {
        let r = self.anfrage(&Request::ParamText { id, value: normiert }, self.frist)?;
        r.info.as_ref().and_then(|i| i["text"].as_str()).map(str::to_string).ok_or_else(|| "Antwort ohne Text".to_string())
    }

    /// Zustand des Plugins (`Request::GetState`). Parameter, die noch auf den nächsten Block
    /// warten, gehen vorher mit einem Block Stille an das Plugin, sonst fehlten sie im Zustand.
    fn zustand_holen(&mut self) -> Result<Vec<u8>, String> {
        if !self.wartend.is_empty() {
            self.zustellen()?;
            self.hauptthread()?;
        }
        let r = self.anfrage(&Request::GetState, ZUSTAND_FRIST)?;
        let b64 = r.state_b64.ok_or("Antwort ohne Zustand")?;
        base64::engine::general_purpose::STANDARD.decode(b64).map_err(|e| format!("Zustand: {e}"))
    }

    /// Zustand setzen (sofort, und wieder nach jedem Neustart). Vorher gesetzte Parameter gelten
    /// damit als überschrieben und werden vergessen.
    fn zustand_setzen(&mut self, daten: &[u8]) -> Result<(), String> {
        let state_b64 = base64::engine::general_purpose::STANDARD.encode(daten);
        self.anfrage(&Request::SetState { state_b64 }, ZUSTAND_FRIST).map_err(|e| format!("{}: Zustand setzen: {e}", self.name))?;
        self.zustand = Some(daten.to_vec());
        self.zustand_sha = Some(hex(&Sha256::digest(daten)));
        self.gesetzt.clear();
        self.wartend.clear();
        self.liste = None;
        Ok(())
    }

    fn halten(&mut self, an: bool) {
        self.schnell_setzen(an);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beschreibungen() {
        let e = spec_lesen("echo").unwrap();
        assert_eq!((e.format.as_str(), e.id.as_deref()), ("echo", Some("0")));
        assert_eq!(spec_lesen("echo:500").unwrap().id.as_deref(), Some("500000"));
        assert!(spec_lesen("echo:viel").is_err());
        let c = spec_lesen("clap:/x/y/Hall Reverb.clap#de.beispiel.hall").unwrap();
        assert_eq!((c.format.as_str(), c.path.as_str(), c.id.as_deref()), ("clap", "/x/y/Hall Reverb.clap", Some("de.beispiel.hall")));
        assert_eq!(c.label, "Hall Reverb (CLAP)");
        let v = spec_lesen("vst3:/x/a#b/Q.vst3").unwrap();
        assert_eq!((v.path.as_str(), v.id), ("/x/a#b/Q.vst3", None));
        assert!(spec_lesen("vst3:/x/Q.vst3#kurz").is_err());
        assert_eq!(spec_lesen("vst3:/x/Q.vst3#0123456789abcdef0123456789ABCDEF").unwrap().id.unwrap().len(), 32);
        let heim = std::env::var("HOME").unwrap();
        assert_eq!(spec_lesen("clap:~/.clap/a.clap").unwrap().path, format!("{heim}/.clap/a.clap"));
        assert!(spec_lesen("lv2:/x").is_err());
        assert!(spec_lesen("clap:").is_err());
    }

    #[test]
    fn hex_klein() {
        assert_eq!(hex(&[0, 0xab, 0x0f]), "00ab0f");
    }
}
