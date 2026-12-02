//! Der Kandidat: das Gerät, das gemessen wird.
//!
//! Drei Arten, alle hinter demselben [`Kandidat`]:
//! * fremdes Plugin im Plugin-Prozess (`plugin`): CLAP, VST3, VST3 über yabridge, `echo`
//! * eigenes Gerät aus `osynth-geraete` (`eigen`): Kanal-EQ, Kompressor
//! * Prüfgerät mit bekannter Antwort im selben Programm ([`crate::referenz`])
//!
//! ## Beschreibung (`spec`)
//!
//! | Beschreibung | Kandidat |
//! |---|---|
//! | `clap:<pfad>[#<plugin-id>]` | CLAP-Plugin im Plugin-Prozess |
//! | `vst3:<pfad>[#<klassen-id>]` | VST3-Plugin im Plugin-Prozess (auch yabridge) |
//! | `echo[:<µs>]` | Plugin-Prozess ohne Plugin, optional mit künstlicher Last je Block |
//! | `eigen:kanal-eq`, `eigen:kompressor`, `eigen:werkzeug`, `eigen:limiter`, `eigen:multiband` | eigenes Gerät, Werkseinstellung |
//! | `referenz:<json>` | Prüfgerät, `<json>` ist ein [`crate::referenz::Referenz`] |
//! | `zusatz+<beschreibung>` | der Kandidat `<beschreibung>` mit Zusatztönen auf dem Eingang ([`zusatz`]) |
use crate::aufnahme::{KandidatInfo, Stereo};

pub mod anzeige;
pub mod eigen;
pub mod plugin;
pub mod zusatz;

/// Ein Parameter, wie der Kandidat ihn meldet.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Parameter {
    pub id: u32,
    pub name: String,
    /// normiert 0…1
    pub wert: f64,
    pub standard: f64,
    /// Anzeige des aktuellen Werts, leer wenn der Kandidat keine liefert
    pub text: String,
    /// Anzahl Stufen (0 = stufenlos)
    pub stufen: u32,
}

/// Ein Gerät, das der Messplatz offline durchrechnet.
///
/// Vertrag:
/// * [`Kandidat::neu_starten`] stellt einen frischen Anfangszustand her (Plugin: Prozess neu
///   starten; eigenes Gerät: neu anlegen) und setzt Zustand und Parameter wieder so, wie sie
///   zuletzt gesetzt wurden. Danach sind Filter und Hüllkurven leer und Parameter eingerastet
///   (kein Gleiten mehr unterwegs).
/// * [`Kandidat::rechnen`] rechnet das Signal in Blöcken von [`Kandidat::blockgroesse`] Samples
///   und hängt an den inneren Zustand an (zwei Aufrufe hintereinander = ein langes Signal).
///   Fällt ein Block aus (Plugin tot, Frist verpasst), ist das ein Fehler, nie stille Lücke.
/// * Alles ist deterministisch: gleiche Aufrufe, gleiche Samples.
pub trait Kandidat {
    fn info(&self) -> KandidatInfo;
    fn abtastrate(&self) -> u32;
    fn blockgroesse(&self) -> usize;
    /// gemeldete Latenz in Samples (aktueller Stand)
    fn latenz(&mut self) -> u32;
    fn neu_starten(&mut self) -> Result<(), String>;
    fn rechnen(&mut self, ein: &Stereo) -> Result<Stereo, String>;
    /// Ob der Kandidat einen Neben-Eingang (externe Sidechain) hat.
    fn hat_sidechain(&mut self) -> bool {
        false
    }
    /// Wie [`Kandidat::rechnen`], dazu ein Signal am Neben-Eingang (externe Sidechain), gleich
    /// lang wie `ein`. Ohne Sidechain-Signal dasselbe wie `rechnen`. Ein Kandidat ohne
    /// Neben-Eingang meldet einen Fehler, wenn er eines bekommt.
    fn rechnen_mit(&mut self, ein: &Stereo, sidechain: Option<&Stereo>) -> Result<Stereo, String> {
        match sidechain {
            None => self.rechnen(ein),
            Some(_) => Err(format!("{}: Der Kandidat hat keinen Neben-Eingang (Sidechain)", self.info().name)),
        }
    }
    /// Rechenzeit je Block des letzten `rechnen`, in Nanosekunden
    fn blockzeiten_ns(&self) -> &[u64];
    /// CPU-Zeit des Plugin-Prozesses seit seinem Start (nur Plugins)
    fn cpu_sekunden(&self) -> Option<f64> {
        None
    }
    fn parameter(&mut self) -> Result<Vec<Parameter>, String>;
    /// Parameter setzen, normiert 0…1. Bleibt über `neu_starten` erhalten.
    fn parameter_setzen(&mut self, id: u32, normiert: f64) -> Result<(), String>;
    /// Parameter nach Anzeige setzen („1000 Hz“, „+6 dB“, „Glocke“), soweit der Kandidat Text
    /// in Werte umrechnen kann.
    fn parameter_setzen_text(&mut self, id: u32, text: &str) -> Result<(), String>;
    /// Anzeige für einen normierten Wert, ohne den Parameter zu ändern.
    fn parameter_text(&mut self, id: u32, normiert: f64) -> Result<String, String>;
    fn zustand_holen(&mut self) -> Result<Vec<u8>, String>;
    /// Zustand setzen. Bleibt über `neu_starten` erhalten; danach gesetzte Parameter gelten zusätzlich.
    fn zustand_setzen(&mut self, daten: &[u8]) -> Result<(), String>;
    /// Den Kandidaten über viele Messungen geladen halten: `neu_starten` behält dann, wo das
    /// etwas kostet, den laufenden Prozess (Plugins: schnelle Betriebsart, siehe
    /// [`plugin::PluginKandidat::schnell_setzen`]). Vorgabe: nichts zu tun.
    fn halten(&mut self, _an: bool) {}
}

/// Kandidat nach Beschreibung öffnen (Tabelle oben).
pub fn oeffnen(spec: &str, abtastrate: u32, blockgroesse: usize) -> Result<Box<dyn Kandidat>, String> {
    if let Some(innen) = spec.strip_prefix("zusatz+") {
        return Ok(Box::new(zusatz::ZusatzKandidat::neu(oeffnen(innen, abtastrate, blockgroesse)?)));
    }
    if let Some(json) = spec.strip_prefix("referenz:") {
        let r: crate::referenz::Referenz = serde_json::from_str(json).map_err(|e| format!("referenz: {e}"))?;
        return Ok(Box::new(crate::referenz::ReferenzKandidat::neu(r, abtastrate, blockgroesse)));
    }
    if spec.starts_with("eigen:") {
        return Ok(Box::new(eigen::EigenKandidat::oeffnen(spec, abtastrate, blockgroesse)?));
    }
    if spec == "echo" || ["echo:", "clap:", "vst3:"].iter().any(|p| spec.starts_with(p)) {
        return Ok(Box::new(plugin::PluginKandidat::oeffnen(spec, abtastrate, blockgroesse)?));
    }
    Err(format!(
        "unbekannter Kandidat „{spec}“. Erlaubt sind: clap:<pfad>[#<plugin-id>], vst3:<pfad>[#<klassen-id>], echo[:<µs>], eigen:kanal-eq, eigen:kompressor, eigen:werkzeug, eigen:limiter, eigen:multiband, referenz:<json>"
    ))
}

/// Kandidat aus einer Funktion, für Tests der Auswertung: `f(l, r)` rechnet einen Block an Ort
/// und Stelle. Meldet die Latenz `latenz`.
pub struct FnKandidat<F: FnMut(&mut [f32], &mut [f32])> {
    pub abtastrate: u32,
    pub blockgroesse: usize,
    pub latenz: u32,
    /// baut die Funktion neu (für `neu_starten`)
    pub bauen: Box<dyn FnMut() -> F>,
    f: F,
    zeiten: Vec<u64>,
}

impl<F: FnMut(&mut [f32], &mut [f32])> FnKandidat<F> {
    pub fn neu(abtastrate: u32, blockgroesse: usize, latenz: u32, mut bauen: Box<dyn FnMut() -> F>) -> Self {
        let f = bauen();
        FnKandidat { abtastrate, blockgroesse, latenz, bauen, f, zeiten: Vec::new() }
    }
}

impl<F: FnMut(&mut [f32], &mut [f32])> Kandidat for FnKandidat<F> {
    fn info(&self) -> KandidatInfo {
        KandidatInfo { name: "Funktion".into(), spec: "fn".into(), ..Default::default() }
    }
    fn abtastrate(&self) -> u32 {
        self.abtastrate
    }
    fn blockgroesse(&self) -> usize {
        self.blockgroesse
    }
    fn latenz(&mut self) -> u32 {
        self.latenz
    }
    fn neu_starten(&mut self) -> Result<(), String> {
        self.f = (self.bauen)();
        Ok(())
    }
    fn rechnen(&mut self, ein: &Stereo) -> Result<Stereo, String> {
        let mut aus = ein.clone();
        self.zeiten.clear();
        for (l, r) in aus.l.chunks_mut(self.blockgroesse).zip(aus.r.chunks_mut(self.blockgroesse)) {
            let t0 = std::time::Instant::now();
            (self.f)(l, r);
            self.zeiten.push(t0.elapsed().as_nanos() as u64);
        }
        Ok(aus)
    }
    fn blockzeiten_ns(&self) -> &[u64] {
        &self.zeiten
    }
    fn parameter(&mut self) -> Result<Vec<Parameter>, String> {
        Ok(Vec::new())
    }
    fn parameter_setzen(&mut self, _: u32, _: f64) -> Result<(), String> {
        Err("keine Parameter".into())
    }
    fn parameter_setzen_text(&mut self, _: u32, _: &str) -> Result<(), String> {
        Err("keine Parameter".into())
    }
    fn parameter_text(&mut self, _: u32, _: f64) -> Result<String, String> {
        Err("keine Parameter".into())
    }
    fn zustand_holen(&mut self) -> Result<Vec<u8>, String> {
        Err("kein Zustand".into())
    }
    fn zustand_setzen(&mut self, _: &[u8]) -> Result<(), String> {
        Err("kein Zustand".into())
    }
}
