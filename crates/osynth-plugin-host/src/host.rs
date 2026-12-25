//! Aufsicht über alle Plugin-Prozesse eines Projekts (Vertrag).
//!
//! Jede Instanz hat einen eigenen Aufsichts-Thread (`osynth-aufsicht`). Er
//!
//! * erkennt den Tod des Prozesses über dessen pidfd (`poll`, 10 ms Takt),
//! * meldet `Abgestuerzt`, markiert den Platz tot (die Spur spielt ohne Plugin weiter),
//! * startet neu, setzt den zuletzt gesicherten Zustand und hängt den neuen Speicherblock in
//!   **denselben** [`PluginPlatz`] (`NeuGestartet { ms }`),
//! * sichert den Zustand regelmäßig (jede Sekunde und kurz nach Parameteränderungen),
//! * liest die Rückmeldungen des Prozesses (Parameter aus dem Fenster, Fenster zu, Latenz).
//!
//! Wiederholte Abstürze: der zweite Neustart wartet 1 s, der dritte Absturz innerhalb von 30 s
//! setzt [`InstanzZustand::Fehler`], danach kein Neustart mehr. Ein Prozess, der 3 s lang keinen
//! Block fertig bekommt oder 10 s nicht auf den Steuerkanal antwortet, gilt als hängend und wird
//! beendet (dann wie ein Absturz).
//!
//! Ein eigener Thread pro Instanz, damit ein langsamer Neustart (Wine bis ~8 s) oder ein
//! hängendes Plugin die Aufsicht über die anderen nicht aufhält.
use crate::rt::PluginPlatz;
use crate::suche::SuchOptionen;
use crate::worker::{PluginSpec, Worker};
use base64::Engine as _;
use osynth_ipc::{OUT_FENSTER_ZU, OUT_GESTE_BEGINN, OUT_GESTE_ENDE, OUT_LATENZ, OUT_PARAM, OUT_ZUSTAND, Request, Shm};
use osynth_modell::{Plugin, PluginFormat};
use std::collections::HashMap;
use std::ffi::OsStr;
use std::os::fd::{AsRawFd, OwnedFd};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Ein gefundenes Plugin (Ergebnis der Suche).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PluginInfo {
    pub name: String,
    pub hersteller: String,
    pub format: PluginFormat,
    /// Pfad zum Bundle
    pub pfad: String,
    /// CLAP-ID bzw. VST3-Klassen-ID (hex)
    pub plugin_id: String,
    pub instrument: bool,
    /// läuft über yabridge (Windows-Plugin)
    pub yabridge: bool,
}

/// Ein Parameter, wie das Plugin ihn meldet.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ParamInfo {
    pub id: u32,
    pub name: String,
    /// normiert 0…1
    pub wert: f64,
    pub standard: f64,
    /// Anzeige des aktuellen Werts im Plugin-Format („1,8 kHz“), falls das Plugin sie liefert
    pub text: String,
    /// Anzahl Stufen (0 = stufenlos)
    pub stufen: u32,
    pub automatisierbar: bool,
}

/// Was die Aufsicht meldet. Die Engine reicht das als `osynth_engine::Ereignis` weiter.
#[derive(Clone, Debug, PartialEq)]
pub enum HostEreignis {
    Abgestuerzt { plugin_id: String, name: String },
    NeuGestartet { plugin_id: String, name: String, ms: u32 },
    /// Parameter im Plugin-Fenster geändert
    ParameterGeaendert { plugin_id: String, param_id: u32, wert: f64 },
    /// Der Nutzer fasst im Plugin-Fenster einen Regler an (`beginn`) bzw. lässt ihn los (CLAP
    /// gesture begin/end, VST3 beginEdit/endEdit). Kommt in der Reihenfolge des Plugins zwischen
    /// den `ParameterGeaendert` desselben Parameters; für die Automation (OSY-21: Touch, Latch).
    ParameterGeste { plugin_id: String, param_id: u32, beginn: bool },
    /// Fenster vom Nutzer geschlossen
    FensterGeschlossen { plugin_id: String },
    Fehler { plugin_id: String, text: String },
}

/// Zustand einer Instanz.
#[derive(Clone, Debug, PartialEq)]
pub enum InstanzZustand {
    /// erster Start läuft noch (`laden` blockiert; yabridge/Wine bis ~8 s)
    Laedt,
    Laeuft,
    /// abgestürzt oder `neu_starten`: Prozess startet neu, die Spur spielt ohne Plugin
    Neustart,
    /// zu oft abgestürzt (oder Neustart misslungen): kein automatischer Neustart mehr,
    /// [`Host::neu_starten`] versucht es noch einmal
    Fehler(String),
}

/// Abstürze in diesem Fenster zählen …
const ABSTURZ_FENSTER: Duration = Duration::from_secs(30);
/// … ab so vielen kein Neustart mehr.
const ABSTURZ_GRENZE: usize = 3;
/// Zustand spätestens so oft sichern, falls ein Plugin Änderungen nicht über Events meldet (W4:
/// vorher 1 s – verursacht bei großen Plugins wie Kontakt/Serum unnötige Dauerlast; echte
/// Änderungen sichern weiter nach `SICHERN_NACH_AENDERUNG` sowie explizit vor Speichern/Export).
const SICHERN_ALLE: Duration = Duration::from_secs(30);
/// nach einer Parameteränderung so lange warten (weitere Änderungen bündeln)
const SICHERN_NACH_AENDERUNG: Duration = Duration::from_millis(250);
/// kein Block fertig seit … = Prozess hängt
const HAENGT_NACH: Duration = Duration::from_secs(3);

/// Laufzeitdaten des aktuellen Prozesses, die die Aufsicht ohne die Steuer-Sperre braucht.
#[derive(Clone)]
struct Kanal {
    pidfd: Arc<OwnedFd>,
    shm: Arc<Shm>,
    pid: u32,
}

struct Instanz {
    id: String,
    plugin: Plugin,
    spec: PluginSpec,
    abtastrate: u32,
    platz: Arc<PluginPlatz>,
    /// Steuerkanal zum Prozess (Anfragen nacheinander)
    worker: Mutex<Option<Worker>>,
    kanal: Mutex<Option<Kanal>>,
    zustand: Mutex<InstanzZustand>,
    /// Serialisiert `neu_starten` und `absturz`, damit nie zwei Worker gleichzeitig starten (W10)
    start_sperre: Mutex<()>,
    /// zuletzt gesicherter Zustand (für Neustart und, während des Neustarts, zum Speichern)
    gesichert: Mutex<Option<Vec<u8>>>,
    /// Zeit der letzten Sicherung
    gesichert_um: Mutex<Instant>,
    ende: AtomicBool,
    /// Plugin-Fenster ist offen (für `FensterGeschlossen` nach einem Absturz)
    fenster_offen: AtomicBool,
    /// Zeitpunkte der letzten Abstürze (für Backoff und die Grenze 3 in 30 s)
    abstuerze: Mutex<Vec<Instant>>,
    geteilt: Arc<Geteilt>,
}

const MAX_HOST_EREIGNISSE: usize = 4096;

#[inline]
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Default)]
struct Geteilt {
    ereignisse: Mutex<Vec<HostEreignis>>,
}
impl Geteilt {
    fn melden(&self, e: HostEreignis) {
        let mut v = lock(&self.ereignisse);
        if v.len() < MAX_HOST_EREIGNISSE {
            v.push(e);
        }
    }
}

pub struct Host {
    abtastrate: u32,
    instanzen: Mutex<HashMap<String, Arc<Instanz>>>,
    geteilt: Arc<Geteilt>,
}

impl Host {
    pub fn neu(abtastrate: u32) -> Host {
        crate::fenster_ebene::anmelden();
        Host { abtastrate, instanzen: Mutex::new(HashMap::new()), geteilt: Arc::new(Geteilt::default()) }
    }

    pub fn abtastrate(&self) -> u32 {
        self.abtastrate
    }

    /// Prozess für ein Gerät starten und Zustand setzen. Blockiert bis geladen
    /// (Wine beim ersten Mal bis ~8 s); nie im Audio-Thread aufrufen.
    /// Schlüssel ist `plugin.id` (die Instanz-ID im Projekt).
    /// Der Zustand ist gesetzt, bevor der Platz zurückkommt, also vor dem ersten Block.
    ///
    /// Gleichzeitige Aufträge für dieselbe ID: Der neueste gewinnt. Eine ältere Instanz unter
    /// derselben ID (z. B. noch im Laden) wird beendet; ein Auftrag, der während des Startens
    /// überholt oder entfernt wurde, beendet seinen eigenen Prozess und meldet einen Fehler.
    /// So bleibt nie ein Prozess ohne Eintrag zurück.
    pub fn laden(&self, plugin: &Plugin, zustand: Option<&[u8]>) -> Result<Arc<PluginPlatz>, String> {
        if plugin.format == PluginFormat::Eigen {
            return Err("Eigene Geräte laufen in der Engine, nicht in einem Plugin-Prozess".into());
        }
        let pfad = plugin_pfad_pruefen(plugin.format, &plugin.pfad)?;
        let spec = spec_fuer(plugin, pfad);
        let platz = Arc::new(PluginPlatz::neu(plugin.instrument));
        let inst = Arc::new(Instanz {
            id: plugin.id.clone(),
            plugin: plugin.clone(),
            spec,
            abtastrate: self.abtastrate,
            platz: platz.clone(),
            worker: Mutex::new(None),
            kanal: Mutex::new(None),
            zustand: Mutex::new(InstanzZustand::Laedt),
            start_sperre: Mutex::new(()),
            gesichert: Mutex::new(zustand.map(|z| z.to_vec())),
            gesichert_um: Mutex::new(Instant::now()),
            ende: AtomicBool::new(false),
            fenster_offen: AtomicBool::new(false),
            abstuerze: Mutex::new(Vec::new()),
            geteilt: self.geteilt.clone(),
        });
        platz.umgangen.store(plugin.umgangen, Ordering::Relaxed);
        // schon während des Starts sichtbar: `zustand()` liefert `Laedt`
        let alt = lock(&self.instanzen).insert(plugin.id.clone(), inst.clone());
        if let Some(alt) = alt {
            beenden(&alt);
        }
        let start = inst.starten();
        {
            let mut m = lock(&self.instanzen);
            let noch_aktuell = m.get(&plugin.id).is_some_and(|i| Arc::ptr_eq(i, &inst));
            if !noch_aktuell {
                drop(m);
                beenden(&inst);
                return Err(format!("Laden von {} wurde überholt oder abgebrochen", plugin.name));
            }
            if let Err(e) = start {
                m.remove(&plugin.id);
                drop(m);
                beenden(&inst);
                return Err(e);
            }
        }
        // Nach dem Laden einmal sichern: so gibt es auch ohne Projektzustand einen Stand für den Neustart
        if zustand.is_none() {
            let _ = inst.sichern();
        }
        let i2 = inst.clone();
        if let Err(e) = std::thread::Builder::new()
            .name(format!("osynth-aufsicht-{}", plugin.id))
            .spawn(move || i2.aufsicht())
        {
            lock(&self.instanzen).remove(&plugin.id);
            beenden(&inst);
            return Err(e.to_string());
        }
        Ok(platz)
    }

    /// Instanz mit dem zuletzt gesicherten Zustand erneut starten und den Absturzzähler
    /// zurücksetzen (Knopf „Neu starten“ am Gerät). Gedacht für `InstanzZustand::Fehler`;
    /// läuft der Prozess noch, wird er erst beendet. Blockiert bis geladen; nie im Audio-Thread.
    /// Meldet `NeuGestartet { ms }` bzw. `Fehler`. Ein offenes Fenster bleibt zu.
    pub fn neu_starten(&self, plugin_id: &str) -> Result<(), String> {
        let i = self.instanz(plugin_id)?;
        let _start_guard = lock(&i.start_sperre);
        if i.ende.load(Ordering::Acquire) {
            return Err("Plugin wurde bereits entfernt".into());
        }
        {
            let mut z = lock(&i.zustand);
            if matches!(*z, InstanzZustand::Neustart | InstanzZustand::Laedt) {
                return Err("Plugin startet gerade".into());
            }
            *z = InstanzZustand::Neustart;
        }
        lock(&i.abstuerze).clear();
        let t0 = Instant::now();
        // laufenden Prozess beenden, ohne dass die Aufsicht das als Absturz zählt
        i.platz.als_tot_markieren();
        *lock(&i.kanal) = None;
        if let Some(mut w) = lock(&i.worker).take() {
            w.beenden_sanft();
        }
        if i.fenster_offen.swap(false, Ordering::AcqRel) {
            i.geteilt.melden(HostEreignis::FensterGeschlossen { plugin_id: i.id.clone() });
        }
        match i.starten() {
            Ok(_) => {
                if i.ende.load(Ordering::Acquire) {
                    beenden(&i);
                    return Err("Plugin wurde während des Neustarts entfernt".into());
                }
                i.geteilt.melden(HostEreignis::NeuGestartet { plugin_id: i.id.clone(), name: i.plugin.name.clone(), ms: t0.elapsed().as_millis() as u32 });
                Ok(())
            }
            Err(e) => {
                let text = format!("Neustart: {e}");
                *lock(&i.zustand) = InstanzZustand::Fehler(text.clone());
                i.geteilt.melden(HostEreignis::Fehler { plugin_id: i.id.clone(), text: text.clone() });
                Err(text)
            }
        }
    }

    /// Prozess beenden und Platz freigeben. Der Audio-Thread muss den Platz vorher losgelassen haben
    /// (die Engine tauscht erst den Graphen, dann ruft sie `entfernen`).
    pub fn entfernen(&self, plugin_id: &str) {
        let inst = lock(&self.instanzen).remove(plugin_id);
        if let Some(i) = inst {
            beenden(&i);
        }
    }

    /// Wie [`Self::entfernen`], aber ohne den Aufrufer (z. B. `Steuerung::pflegen` unter `g.innen`)
    /// durch einen hängenden Worker-Socket oder `beenden_sanft` (bis zu 400 ms / 30 s) zu blockieren.
    pub fn entfernen_asynchron(&self, plugin_id: &str) {
        let inst = lock(&self.instanzen).remove(plugin_id);
        if let Some(i) = inst {
            i.ende.store(true, Ordering::Release);
            i.platz.als_tot_markieren();
            if std::thread::Builder::new()
                .name("osynth-plugin-ende".into())
                .spawn(move || beenden(&i))
                .is_err()
            {
                // Thread-Start fehlgeschlagen: letzter Ausweg synchron abräumen
            }
        }
    }

    /// Aktuellen Zustand des Plugins holen (für Speichern und Neustart). Während eines Neustarts
    /// (oder nach `Fehler`) kommt der zuletzt gesicherte Zustand.
    pub fn zustand_holen(&self, plugin_id: &str) -> Result<Vec<u8>, String> {
        let i = self.instanz(plugin_id)?;
        match i.sichern() {
            Ok(z) => Ok(z),
            Err(e) => lock(&i.gesichert).clone().ok_or(e),
        }
    }

    /// Zuletzt gesicherter Zustand, ohne den Prozess zu fragen (die Aufsicht sichert jede
    /// Sekunde und kurz nach Änderungen). Blockiert nicht auf den Steuerkanal; für Stellen, die
    /// nicht warten dürfen (Neu-Verbinden der Engine). `None` = noch nie gesichert.
    pub fn gesicherter_zustand(&self, plugin_id: &str) -> Option<Vec<u8>> {
        let i = lock(&self.instanzen).get(plugin_id).cloned()?;
        lock(&i.gesichert).clone()
    }

    /// Zustand im laufenden Plugin setzen (Version wiederhergestellt, Autosicherung übernommen).
    /// Gilt auch als „zuletzt gesichert“, ein Neustart nach einem Absturz nimmt ihn also mit.
    /// Blockiert bis das Plugin ihn übernommen hat; nie im Audio-Thread.
    pub fn zustand_setzen(&self, plugin_id: &str, zustand: &[u8]) -> Result<(), String> {
        let i = self.instanz(plugin_id)?;
        *lock(&i.gesichert) = Some(zustand.to_vec());
        let state_b64 = base64::engine::general_purpose::STANDARD.encode(zustand);
        let r = i.anfrage(&Request::SetState { state_b64 }, Duration::from_secs(30))?;
        if !r.ok {
            return Err(r.error.unwrap_or_else(|| "Zustand nicht übernommen".into()));
        }
        // die Aufsicht sichert danach den Zustand, wie das Plugin ihn jetzt meldet
        *lock(&i.gesichert_um) = Instant::now().checked_sub(SICHERN_ALLE).unwrap_or_else(Instant::now);
        Ok(())
    }

    /// Alle sichtbaren Parameter mit Name, Wert (normiert), Standard, Text und Stufen.
    pub fn parameter(&self, plugin_id: &str) -> Result<Vec<ParamInfo>, String> {
        let i = self.instanz(plugin_id)?;
        let r = i.anfrage(&Request::Params, Duration::from_secs(10))?;
        let liste = r.info.as_ref().and_then(|v| v.get("params")).and_then(|v| v.as_array()).cloned().unwrap_or_default();
        Ok(liste
            .iter()
            .map(|p| ParamInfo {
                id: p["id"].as_u64().unwrap_or(0) as u32,
                name: p["name"].as_str().unwrap_or("").to_string(),
                wert: p["value"].as_f64().unwrap_or(0.0),
                standard: p["default"].as_f64().unwrap_or(0.0),
                text: p["text"].as_str().unwrap_or("").to_string(),
                stufen: p["steps"].as_u64().unwrap_or(0) as u32,
                automatisierbar: p["automatable"].as_bool().unwrap_or(false),
            })
            .collect())
    }

    /// Plugin-Fenster schwebend öffnen (Titel = Plugin-Name). `skalierung` = Faktor des Monitors.
    pub fn fenster_oeffnen(&self, plugin_id: &str, skalierung: f64) -> Result<(), String> {
        let name = self.instanz(plugin_id)?.plugin.name.clone();
        self.fenster_oeffnen_titel(plugin_id, skalierung, &name)
    }

    /// Wie [`Host::fenster_oeffnen`], mit eigenem Fenstertitel, z. B. „Serum 2 – Bass“
    /// (`fenstertitel(plugin, spur)`).
    pub fn fenster_oeffnen_titel(&self, plugin_id: &str, skalierung: f64, titel: &str) -> Result<(), String> {
        let i = self.instanz(plugin_id)?;
        let ebene = crate::fenster_ebene::einrichten();
        let above = ebene == crate::fenster_ebene::FensterEbene::UeberAllem;
        let r = i.anfrage(&Request::OpenWindow { scale: skalierung, title: titel.to_string(), above }, Duration::from_secs(20))?;
        if r.ok {
            i.fenster_offen.store(true, Ordering::Release);
            Ok(())
        } else {
            Err(r.error.unwrap_or_default())
        }
    }

    /// Wie Plugin-Fenster über OSYNTH bleiben (KWin-Skript oder „über allem“). Lädt beim ersten
    /// Aufruf das KWin-Skript.
    pub fn fenster_ebene(&self) -> crate::fenster_ebene::FensterEbene {
        crate::fenster_ebene::einrichten()
    }

    pub fn fenster_schliessen(&self, plugin_id: &str) {
        if let Ok(i) = self.instanz(plugin_id) {
            i.fenster_offen.store(false, Ordering::Release);
            let _ = i.anfrage(&Request::CloseGui, Duration::from_secs(5));
        }
    }

    pub fn zustand(&self, plugin_id: &str) -> Option<InstanzZustand> {
        let i = lock(&self.instanzen).get(plugin_id).cloned()?;
        Some(lock(&i.zustand).clone())
    }

    /// Ereignisse seit dem letzten Aufruf (Abstürze, Neustarts, Parameter aus dem Fenster).
    pub fn ereignisse(&self) -> Vec<HostEreignis> {
        std::mem::take(&mut *lock(&self.geteilt.ereignisse))
    }

    /// Prozess-ID des laufenden Plugin-Prozesses (für Anzeige und Tests).
    pub fn pid(&self, plugin_id: &str) -> Option<u32> {
        let i = lock(&self.instanzen).get(plugin_id).cloned()?;
        lock(&i.kanal).as_ref().map(|k| k.pid)
    }

    /// Plugin im laufenden Prozess neu aktivieren, wie es ein CLAP-Plugin mit `request_restart`
    /// verlangt (deactivate/activate). Für Tests und Diagnose; die Spur spielt währenddessen
    /// ohne Plugin. Nur CLAP.
    pub fn neu_aktivieren(&self, plugin_id: &str) -> Result<(), String> {
        let i = self.instanz(plugin_id)?;
        let r = i.anfrage(&Request::Reactivate, Duration::from_secs(5))?;
        if r.ok { Ok(()) } else { Err(r.error.unwrap_or_default()) }
    }

    /// Info-Antwort des Prozesses (Name, Busse, Latenz, Fenster-Arten) als JSON, für Diagnose.
    pub fn info(&self, plugin_id: &str) -> Result<serde_json::Value, String> {
        let i = self.instanz(plugin_id)?;
        let r = i.anfrage(&Request::Info, Duration::from_secs(10))?;
        r.info.ok_or(r.error.unwrap_or_default())
    }

    fn instanz(&self, plugin_id: &str) -> Result<Arc<Instanz>, String> {
        lock(&self.instanzen).get(plugin_id).cloned().ok_or_else(|| format!("keine Instanz {plugin_id}"))
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        let ids: Vec<String> = lock(&self.instanzen).keys().cloned().collect();
        for id in ids {
            self.entfernen(&id);
        }
        crate::fenster_ebene::abmelden();
    }
}

/// Fenstertitel nach Vorgabe: „<Plugin> – <Spur>“.
pub fn fenstertitel(plugin: &str, spur: &str) -> String {
    if spur.is_empty() { plugin.to_string() } else { format!("{plugin} – {spur}") }
}

fn spec_fuer(plugin: &Plugin, pfad: String) -> PluginSpec {
    let pid = plugin.plugin_id.trim();
    let vst3_cid = pid.len() == 32 && pid.bytes().all(|b| b.is_ascii_hexdigit());
    PluginSpec {
        format: match plugin.format {
            PluginFormat::Clap => "clap".into(),
            PluginFormat::Vst3 => "vst3".into(),
            // eigene Geräte laufen in der Engine; `laden` weist sie vorher ab
            PluginFormat::Eigen => "osynth".into(),
        },
        path: pfad,
        id: match plugin.format {
            PluginFormat::Clap if !pid.is_empty() => Some(pid.to_string()),
            PluginFormat::Vst3 if vst3_cid => Some(pid.to_string()),
            _ => None,
        },
        label: plugin.name.clone(),
    }
}

/// Prüft einen externen Plugin-Pfad gegen die vertrauenswürdigen System-/Nutzer-Plugin-Ordner
/// (`SuchOptionen::default()` plus `CLAP_PATH`/`VST3_PATH`), bevor ein Worker-Prozess gestartet
/// oder `dlopen` aufgerufen wird.
///
/// Gibt bei Erfolg den aufgelösten, normalisierten Pfad zurück.
pub fn plugin_pfad_pruefen(format: PluginFormat, pfad: &str) -> Result<String, String> {
    if format == PluginFormat::Eigen {
        return Err("Eigene Geräte haben keinen externen Plugin-Pfad".into());
    }
    let aufgeloest = pfad_grundpruefung_und_aufloesen(pfad)?;
    if let Some(test_so) = ist_cargo_test_plugin(format, &aufgeloest) {
        return Ok(test_so);
    }
    let wurzeln = vertrauenswuerdige_wurzeln(format);
    plugin_pfad_pruefen_mit_wurzeln(format, pfad, &wurzeln)
}

/// Wie [`plugin_pfad_pruefen`], aber mit explizit übergebenen vertrauenswürdigen Wurzelordnern
/// (für deterministische Tests ohne Umgebungsvariablen).
pub fn plugin_pfad_pruefen_mit_wurzeln(
    format: PluginFormat,
    pfad: &str,
    wurzeln: &[PathBuf],
) -> Result<String, String> {
    let ext = match format {
        PluginFormat::Clap => "clap",
        PluginFormat::Vst3 => "vst3",
        PluginFormat::Eigen => return Err("Eigene Geräte haben keinen externen Plugin-Pfad".into()),
    };
    let aufgeloest = pfad_grundpruefung_und_aufloesen(pfad)?;
    if aufgeloest.extension().and_then(OsStr::to_str) != Some(ext) {
        return Err(format!(
            "Ungültiger Plugin-Pfad (erwartete Endung .{ext}): {pfad}"
        ));
    }
    let dateiname = aufgeloest
        .file_name()
        .ok_or_else(|| format!("Ungültiger Plugin-Pfad (kein Dateiname): {pfad}"))?;
    let eltern = aufgeloest
        .parent()
        .ok_or_else(|| format!("Ungültiger Plugin-Pfad (kein Elternordner): {pfad}"))?;

    let canon_wurzeln: Vec<PathBuf> = wurzeln
        .iter()
        .filter(|w| w.is_absolute() && !w.components().any(|c| matches!(c, Component::ParentDir)))
        .filter_map(|w| std::fs::canonicalize(w).ok())
        .filter(|w| w.is_dir())
        .collect();

    let norm_eltern = kanonisiere_vorfahren(eltern)?;
    let norm_bundle = norm_eltern.join(dateiname);

    let in_wurzel = |p: &Path| canon_wurzeln.iter().any(|w| p != w && p.starts_with(w));
    if !in_wurzel(&norm_bundle) {
        return Err(format!(
            "Ungültiger Plugin-Pfad (liegt außerhalb der vertrauenswürdigen Plugin-Ordner): {pfad}"
        ));
    }

    // Ist das Bundle selbst ein Symlink (ohne abschließenden Slash geprüft), darf das Ziel nicht
    // aus den vertrauenswürdigen Ordnern ausbrechen oder ins Leere zeigen. Interne Symlinks
    // innerhalb realer VST3-Ordner (z. B. yabridge) bleiben unberührt.
    match std::fs::symlink_metadata(&norm_bundle) {
        Ok(meta) if meta.file_type().is_symlink() => {
            let ziel = std::fs::canonicalize(&norm_bundle).map_err(|e| {
                format!("Ungültiger Plugin-Pfad (Symlink-Ziel nicht auflösbar: {e}): {pfad}")
            })?;
            if !in_wurzel(&ziel) {
                return Err(format!(
                    "Ungültiger Plugin-Pfad (Symlink verlässt die vertrauenswürdigen Plugin-Ordner): {pfad}"
                ));
            }
            if ziel.extension().and_then(OsStr::to_str) != Some(ext) {
                return Err(format!(
                    "Ungültiger Plugin-Pfad (Symlink-Ziel hat nicht die Endung .{ext}): {pfad}"
                ));
            }
            return Ok(ziel.to_string_lossy().into_owned());
        }
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => {
            return Err(format!(
                "Ungültiger Plugin-Pfad (Zugriff fehlgeschlagen: {e}): {pfad}"
            ));
        }
    }

    Ok(norm_bundle.to_string_lossy().into_owned())
}

fn home_absolut() -> Result<String, String> {
    let home = std::env::var("HOME")
        .ok()
        .filter(|h| !h.is_empty() && h.starts_with('/') && !h.chars().any(|c| c.is_control()))
        .ok_or_else(|| "Ungültiger Plugin-Pfad: HOME ist nicht gesetzt oder ungültig".to_string())?;
    if home.split('/').any(|s| s == "..")
        || Path::new(&home).components().any(|c| matches!(c, Component::ParentDir))
    {
        return Err("Ungültiger Plugin-Pfad: HOME enthält '..'".into());
    }
    Ok(home)
}

fn pfad_grundpruefung_und_aufloesen(pfad: &str) -> Result<PathBuf, String> {
    if pfad.is_empty() {
        return Err("Ungültiger Plugin-Pfad: leer".into());
    }
    if pfad.chars().any(|c| c.is_control()) {
        return Err("Ungültiger Plugin-Pfad: enthält Steuer- oder NUL-Zeichen".into());
    }
    if pfad.split('/').any(|s| s == "..")
        || Path::new(pfad).components().any(|c| matches!(c, Component::ParentDir))
    {
        return Err(format!("Ungültiger Plugin-Pfad (enthält '..'): {pfad}"));
    }
    let aufgeloest = if let Some(rest) = pfad.strip_prefix("~/") {
        let home = home_absolut()?;
        format!("{}/{}", home.trim_end_matches('/'), rest)
    } else if pfad.starts_with('/') {
        pfad.to_string()
    } else {
        return Err(format!(
            "Ungültiger Plugin-Pfad (muss absolut oder ~/… sein): {pfad}"
        ));
    };
    if aufgeloest.split('/').any(|s| s == "..")
        || Path::new(&aufgeloest).components().any(|c| matches!(c, Component::ParentDir))
    {
        return Err(format!("Ungültiger Plugin-Pfad (enthält '..'): {pfad}"));
    }
    let bereinigt = aufgeloest.trim_end_matches('/');
    if bereinigt.is_empty() {
        return Err(format!("Ungültiger Plugin-Pfad: {pfad}"));
    }
    let p = PathBuf::from(bereinigt);
    if !p.is_absolute() {
        return Err(format!("Ungültiger Plugin-Pfad (nicht absolut): {pfad}"));
    }
    Ok(p)
}

/// Kanonisiert `ordner` bzw. den nächsten existierenden Vorfahren, wenn `ordner` noch nicht
/// existiert. Tote oder unauflösbare Symlinks im Elternpfad werden abgewiesen, damit sie nicht
/// als vermeintlich unexistierende Unterordner innerhalb einer vertrauenswürdigen Wurzel gelten.
fn kanonisiere_vorfahren(ordner: &Path) -> Result<PathBuf, String> {
    let mut cur = ordner;
    let mut rest: Vec<&OsStr> = Vec::new();
    loop {
        match std::fs::canonicalize(cur) {
            Ok(mut basis) => {
                for teil in rest.into_iter().rev() {
                    basis.push(teil);
                }
                return Ok(basis);
            }
            Err(e) => {
                match std::fs::symlink_metadata(cur) {
                    Ok(meta) if meta.file_type().is_symlink() => {
                        return Err(format!(
                            "Ungültiger Plugin-Pfad (unauflösbarer Symlink im Elternpfad '{}': {e})",
                            cur.display()
                        ));
                    }
                    Err(me) if me.kind() == std::io::ErrorKind::NotFound => {}
                    Ok(_) => {
                        return Err(format!(
                            "Ungültiger Plugin-Pfad (Elternpfad '{}' nicht kanonisierbar: {e})",
                            cur.display()
                        ));
                    }
                    Err(me) => {
                        return Err(format!(
                            "Ungültiger Plugin-Pfad (Elternpfad '{}' nicht lesbar: {me})",
                            cur.display()
                        ));
                    }
                }
                let Some(name) = cur.file_name() else {
                    return Err(format!(
                        "Ungültiger Plugin-Pfad (Wurzelpfad nicht kanonisierbar: {e})"
                    ));
                };
                rest.push(name);
                let Some(p) = cur.parent() else {
                    return Err(format!(
                        "Ungültiger Plugin-Pfad (Wurzelpfad nicht kanonisierbar: {e})"
                    ));
                };
                cur = p;
            }
        }
    }
}

fn env_pfade_parsen(val: &OsStr) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for eintrag in std::env::split_paths(val) {
        if eintrag.as_os_str().is_empty() {
            continue;
        }
        let p = match eintrag.to_str() {
            Some(s) if s.chars().any(|c| c.is_control()) => continue,
            Some(s) if s.starts_with("~/") => {
                let Ok(home) = home_absolut() else { continue };
                PathBuf::from(format!("{}/{}", home.trim_end_matches('/'), &s[2..]))
            }
            _ => eintrag,
        };
        if p.is_absolute() && !p.components().any(|c| matches!(c, Component::ParentDir)) {
            out.push(p);
        }
    }
    out
}

fn vertrauenswuerdige_wurzeln(format: PluginFormat) -> Vec<PathBuf> {
    let opt = SuchOptionen::default();
    let (basis, env_var) = match format {
        PluginFormat::Clap => (opt.clap, "CLAP_PATH"),
        PluginFormat::Vst3 => (opt.vst3, "VST3_PATH"),
        PluginFormat::Eigen => return Vec::new(),
    };
    let mut wurzeln: Vec<PathBuf> = basis
        .into_iter()
        .filter(|p| p.is_absolute() && !p.components().any(|c| matches!(c, Component::ParentDir)))
        .collect();
    if let Some(val) = std::env::var_os(env_var) {
        wurzeln.extend(env_pfade_parsen(&val));
    }
    wurzeln
}

/// Liefert `<target>/<profil>`, aber NUR wenn das laufende Programm ein Cargo-Test-Binary ist
/// (`…/<profil>/deps/<bin>` oder Cargo 1.9x `…/<profil>/build/<paket>/<hash>/out/<bin>`).
/// Produktive Binaries (`osynth`, `osynth-plugin-worker`, …) liegen nie in diesen Ordnern.
fn cargo_test_profil_ordner() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    let parent = exe.parent()?;
    if parent.file_name() == Some(OsStr::new("deps")) {
        return parent.parent().map(Path::to_path_buf);
    }
    if parent.file_name() == Some(OsStr::new("out"))
        && exe.ancestors().nth(4).and_then(Path::file_name) == Some(OsStr::new("build"))
    {
        return exe.ancestors().nth(5).map(Path::to_path_buf);
    }
    None
}

/// Erlaubt ausschließlich den eigenen Workspace-Test-Plugins (`libosynth_testplugin.so`,
/// `libosynth_messplatz_pruefplugin.so`) direkt neben dem Profil-Ordner laufender Cargo-Tests
/// (bei `--release`-Tests auch im Geschwister-Profil `target/debug` desselben Target-Ordners,
/// weil Integrations-Tests das Test-Plugin per `cargo build -p osynth-testplugin` bauen).
fn ist_cargo_test_plugin(format: PluginFormat, pfad: &Path) -> Option<String> {
    if format != PluginFormat::Clap {
        return None;
    }
    let name = pfad.file_name()?.to_str()?;
    if !matches!(name, "libosynth_testplugin.so" | "libosynth_messplatz_pruefplugin.so") {
        return None;
    }
    let profil_dir = cargo_test_profil_ordner()?.canonicalize().ok()?;
    let canon = std::fs::canonicalize(pfad).ok()?;
    if !canon.is_file() {
        return None;
    }
    if canon.file_name().and_then(OsStr::to_str) != Some(name) {
        return None;
    }
    let ist_gleiches_profil = canon.parent() == Some(profil_dir.as_path());
    let ist_debug_geschwister = profil_dir.file_name() == Some(OsStr::new("release"))
        && profil_dir
            .parent()
            .and_then(|t| t.join("debug").canonicalize().ok())
            .is_some_and(|debug_dir| canon.parent() == Some(debug_dir.as_path()));
    if !ist_gleiches_profil && !ist_debug_geschwister {
        return None;
    }
    Some(canon.to_string_lossy().into_owned())
}

/// Schon gemeldet, dass sich ein Speicherblock nicht sperren ließ (einmal je Programmlauf).
static UNGESPERRT_GEMELDET: AtomicBool = AtomicBool::new(false);

/// Klartext, wenn `mlock` für den Speicherblock eines Plugins scheitert (OSY-90). `grenze` =
/// `RLIMIT_MEMLOCK` des Prozesses in Bytes.
pub fn sperr_hinweis(name: &str, grenze: Option<u64>) -> String {
    let grenze = match grenze {
        Some(g) => format!("{} MB je Programm", g / (1024 * 1024)),
        None => "unbekannt".into(),
    };
    format!(
        "Der Speicher für {name} lässt sich nicht im Arbeitsspeicher festhalten (Grenze des Systems: {grenze}). \
         OSYNTH läuft weiter; lagert das System Speicher aus, kann es Aussetzer geben. \
         Abhilfe: den Benutzer in die Gruppe „realtime“ aufnehmen (Paket realtime-privileges) und neu anmelden."
    )
}

fn sperrgrenze() -> Option<u64> {
    let mut r = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
    (unsafe { libc::getrlimit(libc::RLIMIT_MEMLOCK, &mut r) } == 0).then_some(r.rlim_cur as u64)
}

impl Instanz {
    /// Prozess starten, gesicherten Zustand setzen, Block einhängen. Blockiert.
    fn starten(&self) -> Result<u32, String> {
        let t0 = Instant::now();
        let vorrat = if self.plugin.instrument { osynth_ipc::NEBEN_VORRAT_INSTRUMENT } else { osynth_ipc::NEBEN_VORRAT_STANDARD };
        let mut w = Worker::spawn_mit_vorrat(&self.spec, self.abtastrate, vorrat)?;
        // OSY-90: nicht still ungesperrt weiterlaufen (die Grenze reicht für etwa 35 Plugins)
        if !w.shm.gesperrt() && !UNGESPERRT_GEMELDET.swap(true, Ordering::Relaxed) {
            self.geteilt.melden(HostEreignis::Fehler { plugin_id: self.id.clone(), text: sperr_hinweis(&self.plugin.name, sperrgrenze()) });
        }
        if let Some(z) = lock(&self.gesichert).clone() {
            let b64 = base64::engine::general_purpose::STANDARD.encode(&z);
            if let Err(e) = w.set_state(&b64) {
                // Plugin läuft trotzdem, nur ohne den Zustand: melden, nicht abbrechen
                self.geteilt.melden(HostEreignis::Fehler { plugin_id: self.id.clone(), text: format!("Zustand setzen: {e}") });
            }
        }
        let pidfd = Arc::new(w.pidfd.try_clone().map_err(|e| e.to_string())?);
        let kanal = Kanal { pidfd, shm: w.shm.clone(), pid: w.pid() };
        self.platz.einhaengen(w.shm.clone());
        *lock(&self.worker) = Some(w);
        *lock(&self.kanal) = Some(kanal);
        *lock(&self.zustand) = InstanzZustand::Laeuft;
        *lock(&self.gesichert_um) = Instant::now();
        Ok(t0.elapsed().as_millis() as u32)
    }

    /// Anfrage über den Steuerkanal. Antwortet der Prozess nicht in der Frist, gilt er als
    /// hängend und wird beendet (die Aufsicht startet ihn dann neu).
    fn anfrage(&self, r: &Request, frist: Duration) -> Result<osynth_ipc::Reply, String> {
        let mut g = lock(&self.worker);
        let w = g.as_mut().ok_or_else(|| match &*lock(&self.zustand) {
            InstanzZustand::Fehler(t) => format!("Plugin ausgefallen: {t}"),
            _ => "Plugin startet gerade neu".to_string(),
        })?;
        match w.request_frist(r, frist) {
            Ok(rep) => Ok(rep),
            Err(e) => {
                if w.is_alive() {
                    // Antwort käme zu spät und brächte das Zeilenprotokoll durcheinander
                    let _ = crate::worker::pidfd_sigkill(&w.pidfd);
                }
                Err(e)
            }
        }
    }

    /// Zustand holen und als „zuletzt gesichert“ ablegen.
    fn sichern(&self) -> Result<Vec<u8>, String> {
        let r = self.anfrage(&Request::GetState, Duration::from_secs(10))?;
        let b64 = r.state_b64.ok_or(r.error.unwrap_or_else(|| "kein Zustand".into()))?;
        let z = base64::engine::general_purpose::STANDARD.decode(b64).map_err(|e| e.to_string())?;
        *lock(&self.gesichert) = Some(z.clone());
        *lock(&self.gesichert_um) = Instant::now();
        Ok(z)
    }

    /// Wie `sichern`, aber nur, wenn der Steuerkanal gerade frei ist (sonst nächste Runde).
    fn sichern_wenn_frei(&self) -> bool {
        let frei = match self.worker.try_lock() {
            Ok(g) => g.is_some(),
            Err(_) => false,
        };
        frei && self.sichern().is_ok()
    }

    fn aufsicht(self: Arc<Self>) {
        let mut letzte_seq = 0u32;
        let mut aenderung_seit: Option<Instant> = None;
        let mut haengt_seit: Option<(u32, Instant)> = None;
        let mut params: Vec<(u32, f64)> = Vec::new();
        // Prozesslokale Ring-Lesezeiger je Worker-PID (Null-Vertrauen-IPC gegen korrupte SHM-Zeiger)
        let mut ring_pid: Option<u32> = None;
        let mut ring_lies = [0u32; 2];
        while !self.ende.load(Ordering::Acquire) {
            let Some(k) = lock(&self.kanal).clone() else {
                std::thread::sleep(Duration::from_millis(10));
                continue;
            };
            if ring_pid != Some(k.pid) {
                ring_pid = Some(k.pid);
                ring_lies = [0, 0];
            }
            // 1. Tod erkennen
            let mut pfd = libc::pollfd { fd: k.pidfd.as_raw_fd(), events: libc::POLLIN, revents: 0 };
            let r = unsafe { libc::poll(&mut pfd, 1, 10) };
            let tot = r > 0 && pfd.revents != 0;
            // 2. Rückmeldungen lesen (streng begrenzt auf höchstens RING_SLOTS je Tick & Ring)
            let h = k.shm.header();
            let mut sichern_bald = false;
            for (ri, ring) in [&h.ring_rt, &h.ring_main].into_iter().enumerate() {
                for _ in 0..osynth_ipc::RING_SLOTS {
                    let Some(e) = ring.pop_lokal(&mut ring_lies[ri]) else { break };
                    match e.art {
                        OUT_PARAM if e.wert.is_finite() => match params.iter_mut().find(|p| p.0 == e.id) {
                            Some(p) => p.1 = e.wert,
                            None => params.push((e.id, e.wert)),
                        },
                        OUT_PARAM => {}
                        OUT_FENSTER_ZU => {
                            self.fenster_offen.store(false, Ordering::Release);
                            self.geteilt.melden(HostEreignis::FensterGeschlossen { plugin_id: self.id.clone() })
                        }
                        OUT_LATENZ => {
                            let lat = if e.wert.is_finite() && e.wert >= 0.0 {
                                (e.wert as u64).min(osynth_ipc::MAX_PLUGIN_LATENZ as u64) as u32
                            } else {
                                0
                            };
                            self.platz.latenz.store(lat, Ordering::Relaxed);
                        }
                        OUT_ZUSTAND | osynth_ipc::OUT_PARAMS_NEU => sichern_bald = true,
                        OUT_GESTE_BEGINN | OUT_GESTE_ENDE => {
                            // Reihenfolge wahren: erst die Werte, die vor der Geste kamen
                            self.parameter_melden(&mut params);
                            let beginn = e.art == OUT_GESTE_BEGINN;
                            self.geteilt.melden(HostEreignis::ParameterGeste { plugin_id: self.id.clone(), param_id: e.id, beginn });
                            sichern_bald |= !beginn;
                        }
                        _ => {}
                    }
                }
            }
            self.parameter_melden(&mut params);
            if tot {
                // Absichtlich beendet (neu_starten, entfernen)? Dann ist der Kanal schon ein anderer.
                let aktuell = lock(&self.kanal).as_ref().map(|c| c.pid) == Some(k.pid);
                if !aktuell {
                    continue;
                }
                self.absturz();
                letzte_seq = 0;
                aenderung_seit = None;
                haengt_seit = None;
                continue;
            }
            // 3. Hängt der Prozess? (Block angefordert, aber seit 3 s nicht fertig)
            let (req, done) = (h.req.load(Ordering::Acquire), h.done.load(Ordering::Acquire));
            if req != done {
                match haengt_seit {
                    Some((r, t)) if r == req => {
                        if t.elapsed() > HAENGT_NACH {
                            self.geteilt.melden(HostEreignis::Fehler { plugin_id: self.id.clone(), text: format!("{} reagiert nicht, wird beendet", self.plugin.name) });
                            let _ = crate::worker::pidfd_sigkill(&k.pidfd);
                            haengt_seit = None;
                        }
                    }
                    _ => haengt_seit = Some((req, Instant::now())),
                }
            } else {
                haengt_seit = None;
            }
            // 4. Zustand sichern: jede Sekunde, und kurz nach Parameteränderungen
            let seq = h.param_seq.load(Ordering::Relaxed);
            if seq != letzte_seq || sichern_bald {
                letzte_seq = seq;
                aenderung_seit.get_or_insert_with(Instant::now);
            }
            let faellig = lock(&self.gesichert_um).elapsed() >= SICHERN_ALLE
                || aenderung_seit.map(|t| t.elapsed() >= SICHERN_NACH_AENDERUNG).unwrap_or(false);
            if faellig && self.sichern_wenn_frei() {
                aenderung_seit = None;
            }
        }
    }

    /// Gesammelte Parameterwerte (je Parameter der letzte) melden und die Liste leeren.
    fn parameter_melden(&self, params: &mut Vec<(u32, f64)>) {
        for (id, wert) in params.drain(..) {
            if wert.is_finite() {
                self.geteilt.melden(HostEreignis::ParameterGeaendert { plugin_id: self.id.clone(), param_id: id, wert });
            }
        }
    }

    fn absturz(&self) {
        let _start_guard = lock(&self.start_sperre);
        if self.ende.load(Ordering::Acquire) {
            return;
        }
        self.platz.als_tot_markieren();
        *lock(&self.kanal) = None;
        if let Some(mut w) = lock(&self.worker).take() {
            w.kill(); // Prozess ist tot; einsammeln
        }
        if self.ende.load(Ordering::Acquire) {
            return;
        }
        self.geteilt.melden(HostEreignis::Abgestuerzt { plugin_id: self.id.clone(), name: self.plugin.name.clone() });
        // Das Fenster ist mit dem Prozess weg und wird nach dem Neustart nicht wieder geöffnet
        if self.fenster_offen.swap(false, Ordering::AcqRel) {
            self.geteilt.melden(HostEreignis::FensterGeschlossen { plugin_id: self.id.clone() });
        }
        let mut t_absturz = Instant::now();
        loop {
            let anzahl = {
                let mut a = lock(&self.abstuerze);
                a.push(Instant::now());
                a.retain(|t| t.elapsed() < ABSTURZ_FENSTER);
                a.len()
            };
            if anzahl >= ABSTURZ_GRENZE {
                let text = format!("{} ist {} Mal in {} s abgestürzt, kein Neustart mehr", self.plugin.name, anzahl, ABSTURZ_FENSTER.as_secs());
                *lock(&self.zustand) = InstanzZustand::Fehler(text.clone());
                self.geteilt.melden(HostEreignis::Fehler { plugin_id: self.id.clone(), text });
                return;
            }
            *lock(&self.zustand) = InstanzZustand::Neustart;
            // Backoff: erster Neustart sofort, danach 1 s Pause
            if anzahl > 1 {
                let bis = Instant::now() + Duration::from_secs(1);
                while Instant::now() < bis {
                    if self.ende.load(Ordering::Acquire) {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
            }
            match self.starten() {
                Ok(_) => {
                    if self.ende.load(Ordering::Acquire) {
                        // während des Neustarts entfernt
                        self.platz.als_tot_markieren();
                        *lock(&self.kanal) = None;
                        if let Some(mut w) = lock(&self.worker).take() {
                            w.kill();
                        }
                        return;
                    }
                    let ms = t_absturz.elapsed().as_millis() as u32;
                    self.geteilt.melden(HostEreignis::NeuGestartet { plugin_id: self.id.clone(), name: self.plugin.name.clone(), ms });
                    return;
                }
                Err(e) => {
                    self.geteilt.melden(HostEreignis::Fehler { plugin_id: self.id.clone(), text: format!("Neustart: {e}") });
                    t_absturz = Instant::now();
                }
            }
        }
    }
}

pub use crate::suche::suchen;

/// Instanz endgültig beenden: Aufsicht stoppen, Platz tot, Prozess beenden und einsammeln.
fn beenden(i: &Instanz) {
    i.ende.store(true, Ordering::Release);
    i.platz.als_tot_markieren();
    *lock(&i.kanal) = None;
    if let Some(mut w) = lock(&i.worker).take() {
        w.beenden_sanft();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// OSY-90: Der Hinweis nennt das Plugin, die Grenze und die Abhilfe.
    #[test]
    fn sperr_hinweis_nennt_grenze_und_abhilfe() {
        let t = sperr_hinweis("Serum 2", Some(8 * 1024 * 1024));
        assert!(t.contains("Serum 2") && t.contains("8 MB") && t.contains("realtime") && t.contains("neu anmelden"), "{t}");
        assert!(!t.contains("  "), "keine Lücken aus dem Zeilenumbruch: {t}");
    }

    fn test_plugin(format: PluginFormat, pfad: &str) -> Plugin {
        Plugin {
            id: "pl-sech1".into(),
            name: "Evil".into(),
            hersteller: String::new(),
            format,
            pfad: pfad.into(),
            plugin_id: "evil.id".into(),
            instrument: false,
            umgangen: false,
            zustand: None,
            makros: Vec::new(),
            parameter: Vec::new(),
            sidechain: Vec::new(),
            eigen: None,
        }
    }

    /// SECH-1: Unvertrauenswürdige Plugin-Pfade müssen VOR dem Start eines Worker-Prozesses
    /// abgewiesen werden (kein `dlopen` beliebiger `.so`-Dateien).
    #[test]
    fn host_laden_weist_unsichere_pfade_vor_worker_start_ab() {
        let host = Host::neu(48000);
        for pfad in [
            "/tmp/untrusted.so",
            "/tmp/evil.clap",
            "~/.clap/../../tmp/evil.so",
            "relative/evil.clap",
            "/usr/lib/clap/foo\0.clap",
        ] {
            let p = test_plugin(PluginFormat::Clap, pfad);
            let err = host.laden(&p, None).err().expect("unsicherer Pfad muss scheitern");
            assert!(
                !err.contains("beim Laden beendet") && !err.starts_with("Start "),
                "Worker wurde für {pfad:?} gestartet statt vorher abgewiesen: {err}"
            );
            assert!(
                err.contains("Plugin-Pfad"),
                "erwartete Pfad-Prüfungs-Meldung für {pfad:?}, erhielt: {err}"
            );
        }
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("osynth-host-sech1-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn plugin_pfad_pruefen_lehnt_ausbrueche_und_symlinks_ab_und_erlaubt_vertrauenswuerdige() {
        let basis = temp_dir("wurzeln");
        let clap_root = basis.join("clap");
        let vst3_root = basis.join("vst3");
        let sibling_evil = basis.join("clap_evil");
        let extern_dir = basis.join("extern");
        std::fs::create_dir_all(&clap_root).unwrap();
        std::fs::create_dir_all(vst3_root.join("yabridge/Foo.vst3/Contents/x86_64-linux")).unwrap();
        std::fs::create_dir_all(vst3_root.join("yabridge/Foo.vst3/Contents/x86_64-win")).unwrap();
        std::fs::create_dir_all(&sibling_evil).unwrap();
        std::fs::create_dir_all(&extern_dir).unwrap();

        // Gültiges CLAP-Bundle direkt in der Wurzel und im Unterordner
        let valid_clap = clap_root.join("Good.clap");
        std::fs::write(&valid_clap, b"dummy").unwrap();
        std::fs::create_dir_all(clap_root.join("vendor")).unwrap();
        let valid_sub_clap = clap_root.join("vendor/Sub.clap");
        std::fs::write(&valid_sub_clap, b"dummy").unwrap();

        // Gültiger Symlink innerhalb der Wurzel auf anderes gültiges .clap in der Wurzel
        let valid_sym = clap_root.join("Alias.clap");
        std::os::unix::fs::symlink(&valid_sub_clap, &valid_sym).unwrap();

        // Gültiges VST3-Bundle unter yabridge/ mit internem Symlink außerhalb der Wurzel
        let wine_target = extern_dir.join("Foo.vst3");
        std::fs::write(&wine_target, b"win-dummy").unwrap();
        std::os::unix::fs::symlink(
            &wine_target,
            vst3_root.join("yabridge/Foo.vst3/Contents/x86_64-win/Foo.vst3"),
        )
        .unwrap();
        let valid_yabridge = vst3_root.join("yabridge/Foo.vst3");

        // Angriffe außerhalb der Wurzel
        let evil_ext_clap = extern_dir.join("evil.clap");
        std::fs::write(&evil_ext_clap, b"evil").unwrap();
        let evil_ext_vst3 = extern_dir.join("Evil.vst3");
        std::fs::create_dir_all(&evil_ext_vst3).unwrap();
        let evil_sibling = sibling_evil.join("evil.clap");
        std::fs::write(&evil_sibling, b"evil").unwrap();
        let evil_in_root_so = clap_root.join("evil.so");
        std::fs::write(&evil_in_root_so, b"evil").unwrap();

        // Symlink in vertrauenswürdiger Wurzel zeigt nach draußen
        let escape_sym = clap_root.join("escape.clap");
        std::os::unix::fs::symlink(&evil_ext_clap, &escape_sym).unwrap();
        // Symlink-Ordner in vertrauenswürdiger Wurzel zeigt nach draußen
        let escape_dir_sym = clap_root.join("dir_escape");
        std::os::unix::fs::symlink(&extern_dir, &escape_dir_sym).unwrap();
        // Toter Symlink-Ordner und toter Symlink-Bundle
        let dangling_dir = clap_root.join("dangling_dir");
        std::os::unix::fs::symlink(extern_dir.join("missing_dir"), &dangling_dir).unwrap();
        let dangling_bundle = clap_root.join("dangling.clap");
        std::os::unix::fs::symlink(extern_dir.join("missing.clap"), &dangling_bundle).unwrap();
        // Symlink in Wurzel auf .so-Datei innerhalb der Wurzel
        let wrong_ext_sym = clap_root.join("to_so.clap");
        std::os::unix::fs::symlink(&evil_in_root_so, &wrong_ext_sym).unwrap();
        // Symlink auf externes VST3 mit abschließendem Slash (lstat-Falle)
        let escape_vst3_sym = vst3_root.join("Escape.vst3");
        std::os::unix::fs::symlink(&evil_ext_vst3, &escape_vst3_sym).unwrap();

        // Gesymlinkte Wurzel selbst (z. B. ~/.clap -> /mnt/data/clap)
        let symlinked_root = basis.join("linked_clap_root");
        std::os::unix::fs::symlink(&clap_root, &symlinked_root).unwrap();

        let clap_w = vec![clap_root.clone()];
        let vst3_w = vec![vst3_root.clone()];

        // Akzeptierte Fälle
        assert!(plugin_pfad_pruefen_mit_wurzeln(PluginFormat::Clap, &valid_clap.to_string_lossy(), &clap_w).is_ok());
        assert!(plugin_pfad_pruefen_mit_wurzeln(PluginFormat::Clap, &valid_sub_clap.to_string_lossy(), &clap_w).is_ok());
        assert!(plugin_pfad_pruefen_mit_wurzeln(PluginFormat::Clap, &valid_sym.to_string_lossy(), &clap_w).is_ok());
        assert!(plugin_pfad_pruefen_mit_wurzeln(PluginFormat::Vst3, &valid_yabridge.to_string_lossy(), &vst3_w).is_ok());
        assert!(plugin_pfad_pruefen_mit_wurzeln(
            PluginFormat::Clap,
            &symlinked_root.join("Good.clap").to_string_lossy(),
            std::slice::from_ref(&symlinked_root),
        )
        .is_ok());
        // Nicht existierendes Bundle innerhalb einer existierenden vertrauenswürdigen Wurzel
        assert!(plugin_pfad_pruefen_mit_wurzeln(
            PluginFormat::Clap,
            &clap_root.join("NochNichtDa.clap").to_string_lossy(),
            &clap_w,
        )
        .is_ok());

        // Abgewiesene Fälle
        let abgelehnte_clap = [
            "".to_string(),
            "relative/evil.clap".to_string(),
            "./evil.clap".to_string(),
            "~evil/foo.clap".to_string(),
            "/tmp/evil.so".to_string(),
            "/tmp/evil.clap".to_string(),
            "/nicht/vorhanden/comp.clap".to_string(),
            "~/.clap/../../tmp/evil.so".to_string(),
            format!("{}/../extern/evil.clap", clap_root.display()),
            format!("{}/foo\0.clap", clap_root.display()),
            format!("{}/foo\n.clap", clap_root.display()),
            evil_in_root_so.to_string_lossy().into_owned(),
            clap_root.join(".clap").to_string_lossy().into_owned(),
            clap_root.to_string_lossy().into_owned(),
            evil_ext_clap.to_string_lossy().into_owned(),
            evil_sibling.to_string_lossy().into_owned(),
            escape_sym.to_string_lossy().into_owned(),
            escape_dir_sym.join("evil.clap").to_string_lossy().into_owned(),
            dangling_dir.join("evil.clap").to_string_lossy().into_owned(),
            dangling_bundle.to_string_lossy().into_owned(),
            wrong_ext_sym.to_string_lossy().into_owned(),
            valid_yabridge.to_string_lossy().into_owned(), // falsches Format (.vst3 für Clap)
        ];
        for p in &abgelehnte_clap {
            assert!(
                plugin_pfad_pruefen_mit_wurzeln(PluginFormat::Clap, p, &clap_w).is_err(),
                "CLAP-Pfad hätte abgewiesen werden müssen: {p:?}"
            );
        }

        // Trailing-Slash-Symlink-Ausbruch für VST3 und Format-Mismatch
        let escape_vst3_slash = format!("{}/", escape_vst3_sym.display());
        assert!(plugin_pfad_pruefen_mit_wurzeln(PluginFormat::Vst3, &escape_vst3_slash, &vst3_w).is_err());
        assert!(plugin_pfad_pruefen_mit_wurzeln(PluginFormat::Vst3, &valid_clap.to_string_lossy(), &vst3_w).is_err());
        assert!(plugin_pfad_pruefen_mit_wurzeln(PluginFormat::Eigen, &valid_clap.to_string_lossy(), &clap_w).is_err());

        // Falsche libosynth_testplugin.so außerhalb des Cargo-Profil-Ordners bleibt abgewiesen
        let fake_testplugin = extern_dir.join("libosynth_testplugin.so");
        std::fs::write(&fake_testplugin, b"fake").unwrap();
        assert!(plugin_pfad_pruefen(PluginFormat::Clap, &fake_testplugin.to_string_lossy()).is_err());

        // Echtes Workspace-Testplugin im Cargo-Profil-Ordner (und bei --release-Tests im
        // Geschwisterordner target/debug) wird im Cargo-Test akzeptiert.
        if let Some(profil) = cargo_test_profil_ordner() {
            for ordner in [
                Some(profil.clone()),
                (profil.file_name() == Some(OsStr::new("release")))
                    .then(|| profil.parent().map(|t| t.join("debug")))
                    .flatten(),
            ]
            .into_iter()
            .flatten()
            {
                let echtes = ordner.join("libosynth_testplugin.so");
                if echtes.is_file() {
                    assert!(
                        plugin_pfad_pruefen(PluginFormat::Clap, &echtes.to_string_lossy()).is_ok(),
                        "Workspace-Testplugin {} muss im Cargo-Test erlaubt bleiben",
                        echtes.display()
                    );
                }
            }
        }

        let _ = std::fs::remove_dir_all(&basis);
    }

    #[test]
    fn env_pfade_filtert_leere_relative_und_traversal_eintraege() {
        let parsed = env_pfade_parsen(OsStr::new(":/opt/clap:relative:.:/a/../b:/usr/lib/clap\n:/custom/clap"));
        assert_eq!(parsed, vec![PathBuf::from("/opt/clap"), PathBuf::from("/custom/clap")]);
    }

    #[test]
    fn out_param_nicht_endlich_wird_verworfen() {
        use osynth_ipc::OutEv;
        use std::os::fd::FromRawFd;

        let efd = unsafe { libc::eventfd(0, libc::EFD_CLOEXEC) };
        assert!(efd >= 0);
        let pidfd = Arc::new(unsafe { OwnedFd::from_raw_fd(efd) });
        let shm = Arc::new(Shm::create_mit_vorrat("osynth-test-nan", 48000, 0).unwrap());
        let plugin = Plugin {
            id: "pl-1".into(),
            name: "Test".into(),
            hersteller: String::new(),
            format: PluginFormat::Clap,
            pfad: String::new(),
            plugin_id: String::new(),
            instrument: false,
            umgangen: false,
            zustand: None,
            parameter: Vec::new(),
            makros: Vec::new(),
            sidechain: Vec::new(),
            eigen: None,
        };
        let geteilt = Arc::new(Geteilt::default());
        let inst = Arc::new(Instanz {
            id: plugin.id.clone(),
            spec: spec_fuer(&plugin, String::new()),
            plugin,
            abtastrate: 48000,
            platz: Arc::new(PluginPlatz::neu(false)),
            worker: Mutex::new(None),
            kanal: Mutex::new(Some(Kanal { pidfd, shm: shm.clone(), pid: 999_999 })),
            zustand: Mutex::new(InstanzZustand::Laeuft),
            start_sperre: Mutex::new(()),
            gesichert: Mutex::new(None),
            gesichert_um: Mutex::new(Instant::now()),
            ende: AtomicBool::new(false),
            fenster_offen: AtomicBool::new(false),
            abstuerze: Mutex::new(Vec::new()),
            geteilt: geteilt.clone(),
        });

        let h = shm.header();
        assert!(h.ring_rt.push(OutEv { art: OUT_PARAM, id: 1, wert: f64::NAN }));
        assert!(h.ring_rt.push(OutEv { art: OUT_PARAM, id: 2, wert: f64::INFINITY }));
        assert!(h.ring_main.push(OutEv { art: OUT_PARAM, id: 3, wert: f64::NEG_INFINITY }));
        assert!(h.ring_main.push(OutEv { art: OUT_PARAM, id: 4, wert: 0.75 }));
        // Gültiger Wert zuerst, dann NaN für denselben Parameter: NaN darf nicht überschreiben
        assert!(h.ring_rt.push(OutEv { art: OUT_PARAM, id: 5, wert: 0.25 }));
        assert!(h.ring_rt.push(OutEv { art: OUT_PARAM, id: 5, wert: f64::NAN }));

        let i2 = inst.clone();
        let t = std::thread::spawn(move || i2.aufsicht());
        std::thread::sleep(Duration::from_millis(40));
        inst.ende.store(true, Ordering::Release);
        t.join().unwrap();

        let evs = std::mem::take(&mut *lock(&geteilt.ereignisse));
        let mut projekt = osynth_modell::Projekt::neu("NaN-Test", 120.0);
        let spur = projekt.spur_hinzufuegen("S1", osynth_modell::SpurArt::Audio);
        let sid = spur.id.clone();
        projekt.spur_mut(&sid).unwrap().kanal.geraete.push(inst.plugin.clone());

        for ev in &evs {
            if let HostEreignis::ParameterGeaendert { plugin_id, param_id, wert } = ev {
                assert!(wert.is_finite(), "Nicht-endlicher Parameterwert durchgelassen: {ev:?}");
                for k in projekt.kanaele_mut() {
                    for g in k.geraete.iter_mut().filter(|g| g.id == *plugin_id) {
                        g.parameter.push(osynth_modell::Parameter { id: *param_id, name: String::new(), wert: *wert });
                    }
                }
            }
        }
        assert!(projekt.als_json_geprueft().is_ok(), "Projekt-JSON durch OUT_PARAM vergiftet");
        assert!(evs.iter().any(|e| matches!(e, HostEreignis::ParameterGeaendert { param_id: 4, wert, .. } if (*wert - 0.75).abs() < 1e-12)));
        assert!(evs.iter().any(|e| matches!(e, HostEreignis::ParameterGeaendert { param_id: 5, wert, .. } if (*wert - 0.25).abs() < 1e-12)));
    }

    #[test]
    fn plugin_pfad_pruefen_erlaubt_leerzeichen_yabridge_und_trailing_slash() {
        let basis = temp_dir("realworld");
        let clap_root = basis.join("clap");
        let vst3_root = basis.join("vst3");
        let wine_dir = basis.join("wine_vst3");
        std::fs::create_dir_all(&clap_root).unwrap();
        std::fs::create_dir_all(vst3_root.join("yabridge/FabFilter Pro-L 2.vst3/Contents/x86_64-linux")).unwrap();
        std::fs::create_dir_all(vst3_root.join("yabridge/FabFilter Pro-L 2.vst3/Contents/x86_64-win")).unwrap();
        std::fs::create_dir_all(&wine_dir).unwrap();

        let clap_space = clap_root.join("Spectral Shift.clap");
        std::fs::write(&clap_space, b"dummy").unwrap();
        let wine_target = wine_dir.join("FabFilter Pro-L 2.vst3");
        std::fs::write(&wine_target, b"win").unwrap();
        std::os::unix::fs::symlink(
            &wine_target,
            vst3_root.join("yabridge/FabFilter Pro-L 2.vst3/Contents/x86_64-win/FabFilter Pro-L 2.vst3"),
        )
        .unwrap();

        let yab_bundle = vst3_root.join("yabridge/FabFilter Pro-L 2.vst3");
        assert!(plugin_pfad_pruefen_mit_wurzeln(
            PluginFormat::Clap,
            &clap_space.to_string_lossy(),
            std::slice::from_ref(&clap_root),
        )
        .is_ok());
        assert!(plugin_pfad_pruefen_mit_wurzeln(
            PluginFormat::Vst3,
            &yab_bundle.to_string_lossy(),
            std::slice::from_ref(&vst3_root),
        )
        .is_ok());
        assert!(plugin_pfad_pruefen_mit_wurzeln(
            PluginFormat::Vst3,
            &format!("{}/", yab_bundle.display()),
            std::slice::from_ref(&vst3_root),
        )
        .is_ok());

        let _ = std::fs::remove_dir_all(&basis);
    }
}
