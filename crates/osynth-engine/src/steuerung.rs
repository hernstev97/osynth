//! Steuerung: die Seite außerhalb des Audio-Threads.
//!
//! Gleicht das Projektmodell ab (Werte → Atomics, Clips → neue Clip-Liste, Aufbau → neuer
//! Graph), lädt Plugins im Hintergrund, sammelt gerenderte Samples ein, gibt den Müll des
//! Audio-Threads frei und übersetzt seine Meldungen in [`Ereignis`]se.
use crate::aufnahme::{AufnahmeSpur, SchreibBefehl, Schreiber};
use crate::sampler_aufnahme::{SamplerCache, SamplerSchreibBefehl, SamplerSchreiber};
use crate::clips::ClipListe;
use crate::gemeinsam::*;
use crate::graph::{self, BauUmgebung, Layout, MASTER_ID, Stummschaltung};
use crate::kern::{Kern, KernOptionen};
use crate::messung::Lautheit;
use crate::samples::{GeteilterSampleCache, RenderSchluessel, Samples};
use crate::tempoclips::{Bezug, Tempolauf};
use crate::zeit::Zeitachse;
use crate::{Befehl, Ereignis, PluginZustand, SampleQuelle, Schutz, Status};
use osynth_modell::{Ausgang, ClipInhalt, Eingang, Inhalt, Note, Plugin, PluginFormat, Projekt, SpurArt};
use osynth_plugin_host::{Host, HostEreignis, InstanzZustand, PluginPlatz};
use rtrb::{Consumer, Producer, RingBuffer};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

/// Zustand, den der Pflege-Thread mit der letzten Runde vergleicht, um die Oberfläche bei
/// Änderungen im Stillstand gezielt zu wecken (echter 0-Hz-Idle ohne 5-Hz-Polling).
#[derive(Default, PartialEq)]
pub(crate) struct UiWeckStand {
    spielt: bool,
    nimmt_auf: bool,
    verbunden: bool,
    schutz: bool,
    vorhoeren: bool,
    aufnahme_offen: bool,
    plugins_laedt: usize,
    ereignisse_len: usize,
}

impl Steuerung {
    /// Prüft im Pflege-Thread, ob sich für die Oberfläche etwas geändert hat (neue Ereignisse,
    /// Transport-/Schutz-/Plugin-Zustand oder Live-Signal im Stillstand).
    pub(crate) fn ui_wecken_noetig(&self, alt: &mut UiWeckStand) -> bool {
        let spielt = self.anzeige.spielt.load(Ordering::Relaxed);
        let nimmt_auf = self.anzeige.nimmt_auf.load(Ordering::Relaxed);
        let verbunden = self.anzeige.verbunden.load(Ordering::Relaxed);
        let schutz = self.anzeige.schutz.load(Ordering::Acquire) || !matches!(self.schutz, Schutz::Bereit);
        let vorhoeren = self.vorhoerer.aktuell(&self.anzeige).is_some();
        let aufnahme_offen = nimmt_auf
            || self.takes_offen > 0
            || self.midi_take.is_some()
            || self.sampler_takes_offen > 0
            || self.sampler_rec.as_ref().is_some_and(|r| r.aufnahme);
        let plugins_laedt = self
            .plugins
            .iter()
            .filter(|(id, e)| {
                matches!(e.zustand, Ladezustand::Laedt)
                    || matches!(self.host.zustand(id), Some(InstanzZustand::Laedt | InstanzZustand::Neustart))
            })
            .count();
        let ereignisse_len = self.ereignisse.len();
        let neu = UiWeckStand {
            spielt,
            nimmt_auf,
            verbunden,
            schutz,
            vorhoeren,
            aufnahme_offen,
            plugins_laedt,
            ereignisse_len,
        };
        let geaendert = neu != *alt;
        *alt = neu;
        if geaendert || ereignisse_len > 0 {
            return true;
        }
        // Live-Eingang / MIDI-Keyboard / Hallfahne im Stillstand oberhalb −72 dBFS:
        // weckt die UI, die über `status()` die Spitzenwerte abholt und danach bei Stille wieder ruht.
        !spielt && self.kanal_steuer.values().any(|k| k.spitze_max() > 2.5e-4)
    }
}

#[derive(Clone)]
pub(crate) struct SteuerOptionen {
    pub kern: KernOptionen,
    /// manuelle Korrektur der Aufnahme in Samples (Logic „Recording Delay“), zusätzlich zum
    /// automatischen Ausgleich der Gerätelatenz
    pub aufnahme_korrektur: i64,
    pub aufnahme_ordner: Option<PathBuf>,
    pub lautheit: bool,
}

/// Letztes Feld: Art und Latenz eines eigenen Geräts (`crate::eigen::struktur`)
type GeraetSchluessel = (String, PluginFormat, String, String, bool, Vec<osynth_modell::SidechainQuelle>, Option<(osynth_modell::EigenArt, usize)>);
type SendSchl = (String, String, bool);

/// Was sich nur mit Neuaufbau ändern lässt.
#[derive(PartialEq, Debug)]
struct Struktur {
    /// Spur-Struktur inkl. Drum-Kit (OSY-26), Ordner-/Summen-Stapel (OSY-31, ohne `eingeklappt`)
    /// und Einfrieren (OSY-32)
    spuren: Vec<(
        String,
        SpurArt,
        Vec<GeraetSchluessel>,
        Vec<SendSchl>,
        Ausgang,
        bool,
        Option<osynth_modell::OrdnerArt>,
        Option<String>,
        Option<osynth_modell::Eingefroren>,
    )>,
    /// OSY-91: Zeilen-Kanäle aktiver Drum-Kits (Spur-ID, Klang-ID, Geräte, Sends)
    kit_zeilen: Vec<(String, String, Vec<GeraetSchluessel>, Vec<SendSchl>)>,
    /// OSY-34: Zusätzliche Ausgangskanäle von Multi-Out-Instrumenten
    neben_ausgaenge: Vec<(String, String, usize, Vec<GeraetSchluessel>, Vec<SendSchl>, Ausgang)>,
    busse: Vec<(String, Vec<GeraetSchluessel>, Vec<SendSchl>, Ausgang)>,
    master: Vec<GeraetSchluessel>,
}

fn geraete_schl(k: &osynth_modell::Kanal, sr: u32) -> Vec<GeraetSchluessel> {
    k.geraete
        .iter()
        .map(|g| (g.id.clone(), g.format, g.pfad.clone(), g.plugin_id.clone(), g.instrument, g.sidechain.clone(), crate::eigen::struktur(g, sr)))
        .collect()
}

fn geraete_schl_spur(s: &osynth_modell::Spur, sr: u32) -> Vec<GeraetSchluessel> {
    s.kanal
        .geraete
        .iter()
        .filter(|g| !s.geraet_eingefroren(g))
        .map(|g| (g.id.clone(), g.format, g.pfad.clone(), g.plugin_id.clone(), g.instrument, g.sidechain.clone(), crate::eigen::struktur(g, sr)))
        .collect()
}

fn sends_schl(k: &osynth_modell::Kanal) -> Vec<SendSchl> {
    k.sends.iter().map(|s| (s.id.clone(), s.ziel.clone(), s.vor_fader)).collect()
}

fn geraet_schl_gleich(a: &GeraetSchluessel, g: &Plugin, sr: u32) -> bool {
    a.0 == g.id
        && a.1 == g.format
        && a.2 == g.pfad
        && a.3 == g.plugin_id
        && a.4 == g.instrument
        && a.5 == g.sidechain
        && a.6 == crate::eigen::struktur(g, sr)
}

fn geraete_schl_gleich(a: &[GeraetSchluessel], k: &osynth_modell::Kanal, sr: u32) -> bool {
    a.len() == k.geraete.len() && a.iter().zip(&k.geraete).all(|(x, g)| geraet_schl_gleich(x, g, sr))
}

fn geraete_schl_spur_gleich(a: &[GeraetSchluessel], s: &osynth_modell::Spur, sr: u32) -> bool {
    let mut it = s.kanal.geraete.iter().filter(|g| !s.geraet_eingefroren(g));
    for x in a {
        let Some(g) = it.next() else { return false };
        if !geraet_schl_gleich(x, g, sr) {
            return false;
        }
    }
    it.next().is_none()
}

fn sends_schl_gleich(a: &[SendSchl], k: &osynth_modell::Kanal) -> bool {
    a.len() == k.sends.len()
        && a.iter()
            .zip(&k.sends)
            .all(|((id, ziel, vf), s)| id == &s.id && ziel == &s.ziel && *vf == s.vor_fader)
}

/// Haben zwei Drum-Kits dieselben klangerzeugenden Parameter (ohne Zeilen-Mixerkanal und
/// UI-Aufklappzustand)? So schickt ein Faderzug auf einer Drum-Kit-Zeile keine unnötige `KitDef`.
fn kit_klang_gleich(a: &osynth_modell::DrumKit, b: &osynth_modell::DrumKit) -> bool {
    a.klaenge.len() == b.klaenge.len()
        && a.klaenge.iter().zip(&b.klaenge).all(|(x, y)| {
            x.id == y.id
                && x.ton == y.ton
                && x.sample == y.sample
                && x.lautstaerke_db == y.lautstaerke_db
                && x.pan == y.pan
                && x.halbtoene == y.halbtoene
                && x.choke == y.choke
                && x.huellkurve == y.huellkurve
        })
}

impl Struktur {
    /// Zero-Alloc-Strukturvergleich gegen ein Projekt, bevor `Struktur::aus` überhaupt
    /// allokiert wird.
    fn gleich(&self, p: &Projekt, sr: u32) -> bool {
        if self.spuren.len() != p.spuren.len() || self.busse.len() != p.busse.len() {
            return false;
        }
        if !geraete_schl_gleich(&self.master, &p.master, sr) {
            return false;
        }
        for (a, b) in self.busse.iter().zip(&p.busse) {
            if a.0 != b.id
                || a.3 != b.kanal.ausgang
                || !geraete_schl_gleich(&a.1, &b.kanal, sr)
                || !sends_schl_gleich(&a.2, &b.kanal)
            {
                return false;
            }
        }
        let mut ki = 0usize;
        let mut ni = 0usize;
        for (a, s) in self.spuren.iter().zip(&p.spuren) {
            let live_kit = graph::drumkit_live(s);
            if a.0 != s.id
                || a.1 != s.art
                || a.4 != s.kanal.ausgang
                || a.5 != live_kit.is_some()
                || a.6 != s.ordner.as_ref().map(|o| o.art)
                || a.7 != s.eltern_id
                || a.8 != s.eingefroren
                || !geraete_schl_spur_gleich(&a.2, s, sr)
                || !sends_schl_gleich(&a.3, &s.kanal)
            {
                return false;
            }
            if let Some(kit) = live_kit {
                for kl in crate::drumkit::aktive_klaenge_iter(kit) {
                    let Some(ak) = self.kit_zeilen.get(ki) else { return false };
                    if ak.0 != s.id
                        || ak.1 != kl.id
                        || !geraete_schl_gleich(&ak.2, &kl.kanal, sr)
                        || !sends_schl_gleich(&ak.3, &kl.kanal)
                    {
                        return false;
                    }
                    ki += 1;
                }
            }
            if !s.ist_eingefroren() {
                for na in &s.neben_ausgaenge {
                    let Some(an) = self.neben_ausgaenge.get(ni) else { return false };
                    if an.0 != s.id
                        || an.1 != na.id
                        || an.2 != na.bus
                        || an.5 != na.kanal.ausgang
                        || !geraete_schl_gleich(&an.3, &na.kanal, sr)
                        || !sends_schl_gleich(&an.4, &na.kanal)
                    {
                        return false;
                    }
                    ni += 1;
                }
            }
        }
        ki == self.kit_zeilen.len() && ni == self.neben_ausgaenge.len()
    }

    fn aus(p: &Projekt, sr: u32) -> Struktur {
        let mut kit_zeilen = Vec::new();
        let mut neben_ausgaenge = Vec::new();
        for s in &p.spuren {
            if let Some(kit) = graph::drumkit_live(s) {
                for kl in crate::drumkit::aktive_klaenge_iter(kit) {
                    kit_zeilen.push((s.id.clone(), kl.id.clone(), geraete_schl(&kl.kanal, sr), sends_schl(&kl.kanal)));
                }
            }
            if !s.ist_eingefroren() {
                for na in &s.neben_ausgaenge {
                    neben_ausgaenge.push((
                        s.id.clone(),
                        na.id.clone(),
                        na.bus,
                        geraete_schl(&na.kanal, sr),
                        sends_schl(&na.kanal),
                        na.kanal.ausgang.clone(),
                    ));
                }
            }
        }
        Struktur {
            spuren: p
                .spuren
                .iter()
                .map(|s| {
                    (
                        s.id.clone(),
                        s.art,
                        geraete_schl_spur(s, sr),
                        sends_schl(&s.kanal),
                        s.kanal.ausgang.clone(),
                        graph::drumkit_live(s).is_some(),
                        s.ordner.as_ref().map(|o| o.art),
                        s.eltern_id.clone(),
                        s.eingefroren.clone(),
                    )
                })
                .collect(),
            kit_zeilen,
            neben_ausgaenge,
            busse: p
                .busse
                .iter()
                .map(|b| (b.id.clone(), geraete_schl(&b.kanal, sr), sends_schl(&b.kanal), b.kanal.ausgang.clone()))
                .collect(),
            master: geraete_schl(&p.master, sr),
        }
    }
}

fn gleiches_plugin(a: &Plugin, b: &Plugin) -> bool {
    a.format == b.format && a.pfad == b.pfad && a.plugin_id == b.plugin_id && a.instrument == b.instrument
}

#[derive(Clone, Debug, PartialEq)]
enum Ladezustand {
    Laedt,
    Laeuft,
    Fehler(String),
}

struct PluginEintrag {
    def: Plugin,
    /// Zustand, mit dem zuletzt geladen wurde (für den Neustart von Hand)
    zustand_bytes: Option<Vec<u8>>,
    /// Prüfsumme des Zustands, mit dem das Plugin geladen wurde, den es zuletzt bekam oder
    /// zuletzt meldete (`Ereignis::PluginZustand`). Vergleich für
    /// `Befehl::PluginZustaendeUebernehmen`.
    inhalt: Option<Inhalt>,
    platz: Option<Arc<PluginPlatz>>,
    zustand: Ladezustand,
    version: u64,
}

struct LadeAuftrag {
    plugin: Plugin,
    zustand: Option<Vec<u8>>,
    version: u64,
    host: Arc<Host>,
    art: LadeArt,
}

enum LadeArt {
    Laden,
    /// statt laden: `Host::neu_starten` (gleicher Platz, letzter gesicherter Zustand)
    NeuStarten,
    /// `zustand` im laufenden Plugin setzen (`Host::zustand_setzen`); Fehler gehen als
    /// `Ereignis::Fehler` an die Oberfläche
    ZustandSetzen(mpsc::Sender<Ereignis>),
}

struct LadeErgebnis {
    id: String,
    version: u64,
    ergebnis: Result<Arc<PluginPlatz>, String>,
}

/// Lade-Threads für Plugins (starten erst beim ersten externen Plugin). Sie leben so lange wie
/// die Engine: Der Plugin-Prozess stirbt mit dem Thread, der ihn gestartet hat
/// (`PR_SET_PDEATHSIG` gilt pro Thread).
struct Lader {
    anzahl: usize,
    arx: Option<Arc<Mutex<mpsc::Receiver<LadeAuftrag>>>>,
    etx: Option<mpsc::Sender<LadeErgebnis>>,
    tx: mpsc::Sender<LadeAuftrag>,
    rx: mpsc::Receiver<LadeErgebnis>,
}

impl Lader {
    fn neu(anzahl: usize) -> Lader {
        let (tx, arx) = mpsc::channel::<LadeAuftrag>();
        let (etx, rx) = mpsc::channel();
        Lader {
            anzahl: anzahl.max(1),
            arx: Some(Arc::new(Mutex::new(arx))),
            etx: Some(etx),
            tx,
            rx,
        }
    }

    fn senden(&mut self, auftrag: LadeAuftrag) {
        if let (Some(arx), Some(etx)) = (self.arx.take(), self.etx.take()) {
            for i in 0..self.anzahl {
                let arx = arx.clone();
                let etx = etx.clone();
                let _ = std::thread::Builder::new().name(format!("osynth-plugin-lader-{i}")).spawn(move || {
                    loop {
                        let a = match arx.lock().unwrap().recv() {
                            Ok(a) => a,
                            Err(_) => break,
                        };
                        match &a.art {
                            LadeArt::Laden => {}
                            LadeArt::NeuStarten => {
                                // Ergebnis meldet die Aufsicht selbst (NeuGestartet bzw. Fehler)
                                let _ = a.host.neu_starten(&a.plugin.id);
                                continue;
                            }
                            LadeArt::ZustandSetzen(melden) => {
                                if let Some(z) = &a.zustand {
                                    match a.host.zustand_setzen(&a.plugin.id, z) {
                                        // danach den Zustand melden, wie das Plugin ihn jetzt hat: kommt
                                        // nach einer älteren, noch laufenden Abfrage an und ersetzt sie
                                        Ok(()) => {
                                            if let Ok(z) = a.host.zustand_holen(&a.plugin.id) {
                                                let _ = melden.send(Ereignis::PluginZustand { plugin_id: a.plugin.id.clone(), zustand: z });
                                            }
                                        }
                                        Err(e) => {
                                            let _ = melden.send(Ereignis::Fehler(format!("Zustand von {} setzen: {e}", a.plugin.name)));
                                        }
                                    }
                                }
                                continue;
                            }
                        }
                        let ergebnis = a.host.laden(&a.plugin, a.zustand.as_deref());
                        if etx.send(LadeErgebnis { id: a.plugin.id.clone(), version: a.version, ergebnis }).is_err() {
                            break;
                        }
                    }
                    // Prozesse dieses Threads leben weiter, bis der Thread endet. Die Steuerung hat sie
                    // vorher mit `Host::entfernen` beendet.
                });
            }
        }
        let _ = self.tx.send(auftrag);
    }
}

struct MidiTake {
    start: f64,
    /// (Quelle, Kanal, Ton) → (Anfang, Anschlag)
    offen: HashMap<(u8, u8, u8), (f64, u8)>,
    /// (Kanal, Quelle, Note)
    noten: Vec<(u8, u8, Note)>,
    /// (Spur-ID, Kanal-Filter, Port-Filter wie `KanalSteuerung::midi_quelle`)
    spuren: Vec<(String, u8, u32)>,
    /// CC, Pitchbend, Aftertouch (OSY-24)
    regler: crate::regler::ReglerTake,
}

/// af-32 (OSY-16/OSY-17, Steven 1.12.): Fehlt der gewählte MIDI-Port einer Spur am Audio-Server
/// (Keyboard abgezogen), hört die Spur auf alle MIDI-Eingänge, bis er wieder da ist. Die Wahl
/// im Projekt bleibt stehen. `false` = die Spur hört dann nichts (Stand vor dem 1.12.).
pub const FEHLENDER_MIDI_PORT_HOERT_ALLE: bool = true;

/// Port-Filter einer Spur (`KanalSteuerung::midi_quelle`): 0 = alle, q + 1 = Quelle q,
/// `u32::MAX` = nichts. `quellen` = Geräte-Port je verbundener MIDI-Quelle, `vorhanden` = alle
/// MIDI-Ports, die der Audio-Server gerade anbietet.
///
/// * Port verbunden: nur diese Quelle.
/// * Port am Server da, aber nicht verbunden (in den Einstellungen ausgeschaltet oder kein
///   Platz frei): nichts, wie bisher.
/// * Port fehlt (Gerät abgezogen): alle Quellen ([`FEHLENDER_MIDI_PORT_HOERT_ALLE`]).
///
/// Läuft außerhalb des Audio-Threads; der Kern liest nur die fertige Zahl.
fn midi_quelle_filter(e: &Eingang, quellen: &[Option<String>], vorhanden: &[String]) -> u32 {
    match e {
        Eingang::Midi { port, .. } if !port.is_empty() => match quellen.iter().position(|q| q.as_deref() == Some(port.as_str())) {
            Some(q) => q as u32 + 1,
            None if FEHLENDER_MIDI_PORT_HOERT_ALLE && !vorhanden.iter().any(|v| v == port) => 0,
            None => u32::MAX,
        },
        _ => 0,
    }
}

#[cfg(test)]
pub(crate) fn midi_quelle_filter_pruefen(e: &Eingang, quellen: &[Option<String>], vorhanden: &[String]) -> u32 {
    midi_quelle_filter(e, quellen, vorhanden)
}

/// Kanäle des Standard-Eingangs einer Audiospur (ab Eingang 1): zwei, aber nicht mehr, als
/// es Eingänge gibt, und nicht mehr, als das erste Eingangsgerät hat.
pub(crate) fn standard_eingaenge(n_ein: usize, erstes_geraet: usize) -> usize {
    n_ein.min(erstes_geraet.max(1)).min(2)
}

/// Bitmaske für `anzahl` Eingänge ab `erster` (Bit i = Eingang i+1).
pub(crate) fn eingang_maske(erster: usize, anzahl: usize) -> u32 {
    (erster..erster + anzahl).filter(|&i| i < MAX_EINGAENGE).fold(0, |m, i| m | 1 << i)
}

/// Aktiver Sampler-Recorder auf Steuerungs-Seite (OSY-99 / OSY-74).
#[derive(Clone, Debug)]
struct SamplerRecZustand {
    plugin_id: String,
    erster: u16,
    anzahl: u8,
    aufnahme: bool,
    mithoeren: bool,
    schwelle_lin: Option<f32>,
}

pub(crate) struct Steuerung {
    pub sr: u32,
    n_ein: usize,
    /// Audio-Eingänge, die gerade eine Spur braucht (Bit i = Eingang i+1): Audiospuren, die
    /// scharf sind oder mithören. Nur diese verbindet der Treiber mit dem Gerät.
    ein_gebraucht: u32,
    /// Eingänge des ersten Eingangsgeräts (dort beginnt „Eingang 1“): Der Standard-Eingang
    /// einer Spur bleibt in diesem Gerät. Unbekannt (ohne Audio-Gerät): keine Grenze.
    ein_erstes_geraet: usize,
    aufnahme_ordner: PathBuf,
    zu_kern: Producer<ZuKern>,
    rueckstau: VecDeque<ZuKern>,
    von_kern: Consumer<VonKern>,
    pub anzeige: Arc<Anzeige>,
    generation: u64,
    letztes: Option<Projekt>,
    /// Solo-Werkzeug (OSY-54): nur dieser Clip klingt
    clip_solo: Option<String>,
    struktur: Option<Struktur>,
    neu_bauen: bool,
    layout: Arc<Layout>,
    alte_layouts: VecDeque<Arc<Layout>>,
    kanal_steuer: HashMap<String, Arc<KanalSteuerung>>,
    send_steuer: HashMap<String, HashMap<String, Arc<SendSteuerung>>>,
    plugins: HashMap<String, PluginEintrag>,
    /// eigene Geräte (OSY-29): geteilter Zustand je `Plugin::id`; sie gehen nicht an den Host
    eigene: crate::eigen::EigeneGeraete,
    plugin_version: u64,
    /// `Befehl::PluginZustaendeUebernehmen` gilt für den nächsten Projektstand
    zustaende_uebernehmen: bool,
    /// Zustände, die beim nächsten Laden vor `Plugin::zustand` gelten: die zuletzt gesicherten
    /// der alten Steuerung beim Neu-Verbinden ([`Steuerung::uebernehmen`]), damit Änderungen
    /// seit dem letzten Sichern nicht verloren gehen
    zustand_vorrang: HashMap<String, Vec<u8>>,
    pub host: Arc<Host>,
    lader: Lader,
    samples: Samples,
    /// Drum-Kit je Spur, wie es zuletzt an den Kern ging (OSY-26)
    spur_kits: HashMap<String, osynth_modell::DrumKit>,
    tw: Option<TransportWerte>,
    /// Tempo-Karte (mit Varispeed), nach der Clip-Listen und der Kern gerade rechnen
    bezug: Option<Bezug>,
    /// Varispeed (OSY-22), soweit es Karte und Clips betrifft
    lauf: Tempolauf,
    /// Varispeed als Bandmaschine: Geschwindigkeit, die der Kern zuletzt bekam (1 = aus)
    band: f64,
    ereignisse: Vec<Ereignis>,
    schutz: Schutz,
    entfernen: Vec<(String, u64)>,
    routing_meldungen: Vec<String>,
    schreiber: Option<Schreiber>,
    midi_take: Option<MidiTake>,
    midi_spuren: Vec<(String, u8, u32)>,
    /// MIDI-Quelle je Port `midi_in_<q+1>`: Name des Geräte-Ports (vom Treiber)
    midi_quellen: Vec<Option<String>>,
    /// Alle MIDI-Ports, die der Audio-Server anbietet (auch nicht verbundene); af-32
    midi_vorhanden: Vec<String>,
    lautheit: Option<(Consumer<f32>, Lautheit)>,
    lufs: (f32, f32, f32, f32),
    verloren_gemeldet: u64,
    /// Audiospuren der Aufnahme-Sitzung beim Schreiber: so viele Dateien entstehen je Take (OSY-77)
    aufnahme_spuren: usize,
    /// Aufnahme wurde beauftragt und noch nicht gestoppt (K4: zweiter Aufnahmebefehl ignoriert)
    aufnahme_beauftragt: bool,
    /// Dateien gestarteter Takes, die der Schreiber noch nicht als fertig gemeldet hat (OSY-77)
    takes_offen: usize,
    asynchron: (mpsc::Sender<Ereignis>, mpsc::Receiver<Ereignis>),
    render_fehler_gemeldet: HashSet<RenderSchluessel>,
    plugin_cpu: HashMap<String, f32>,
    kopfhoerer: (bool, f64),
    schutz_grenze_db: f64,
    ausgewaehlt: Option<String>,
    /// Latenz je Plugin, mit der der aktuelle Graph gebaut ist
    latenz_gebaut: HashMap<String, usize>,
    /// letzter latenzbedingter Neuaufbau je Plugin (bremst fehlerhaft oszillierende Worker)
    latenz_neu_um: HashMap<String, Instant>,
    /// vorgegebene Latenz je Plugin (Tests, Diagnose); geht vor der gemeldeten
    latenz_vorgabe: HashMap<String, usize>,
    /// Latenz des Audio-Geräts: Audio-Eingang, Ausgang, MIDI-Eingang (Samples, von JACK)
    geraet_latenz: (u32, u32, u32),
    aufnahme_korrektur: i64,
    auto_mithoeren: bool,
    /// Samples vorhören (OSY-20): Dekodieren im Hintergrund
    vorhoerer: crate::vorhoeren::Vorhoerer,
    /// Automation (OSY-21): was beim Kern liegt und was gerade von Hand gehalten wird
    auto: crate::automation::AutoSteuerung,
    /// OSY-99: vorbereitete Sample-/Mipmap-/Slice-Caches für eigene Sampler
    sampler_cache: SamplerCache,
    /// OSY-99 / OSY-74: aktiver Recorder-Zustand eines Samplers (`None` = Eingang zu!)
    sampler_rec: Option<SamplerRecZustand>,
    sampler_schreiber: Option<SamplerSchreiber>,
    sampler_takes_offen: usize,
}

fn plugin_latenz(plugins: &HashMap<String, PluginEintrag>, vorgabe: &HashMap<String, usize>, id: &str) -> usize {
    if let Some(&l) = vorgabe.get(id) {
        return l.min(graph::MAX_LATENZ);
    }
    plugins
        .get(id)
        .and_then(|e| e.platz.as_ref())
        .map(|p| (p.latenz.load(Ordering::Relaxed) as usize).min(graph::MAX_LATENZ))
        .unwrap_or(0)
}

/// Sample eines Drum-Kit-Klangs als Auftrag für den Zwischenspeicher (OSY-26): unverändert,
/// nur auf die Abtastrate der Engine umgerechnet. Tonhöhe und Lautstärke macht das Kit selbst.
fn kit_clip(s: &osynth_modell::SampleVerweis) -> osynth_modell::AudioClip {
    osynth_modell::AudioClip::neu(s.clone())
}

/// Samples der spielenden Drum-Kits: (Spur-ID, Schlüssel im Zwischenspeicher).
fn kit_schluessel(p: &Projekt, sr: u32) -> impl Iterator<Item = (&str, RenderSchluessel)> {
    p.spuren.iter().flat_map(move |s| graph::drumkit_live(s).into_iter().flat_map(move |k| k.klaenge.iter().map(move |x| (s.id.as_str(), kit_fassung(&x.sample, sr)))))
}

/// Fassung eines Kit-Samples im Zwischenspeicher. Sie hängt nicht am Tempo (der Klang folgt ihm
/// nicht), deshalb steht hier ein fester Wert.
fn kit_fassung(s: &osynth_modell::SampleVerweis, sr: u32) -> RenderSchluessel {
    RenderSchluessel::neu(&kit_clip(s), 120.0, sr)
}

/// Steuerung und Kern als Paar anlegen (verbunden über die Ringe).
pub(crate) fn paar(sr: u32, opt: SteuerOptionen) -> (Steuerung, Kern) {
    paar_mit(sr, opt, None, true)
}

/// Wie [`paar`], optional mit geteiltem Sample-Cache und deaktivierbarem DSP-Worker-Pool
/// (für beschnittene Offline-Stems).
pub(crate) fn paar_mit(
    sr: u32,
    opt: SteuerOptionen,
    sample_cache: Option<GeteilterSampleCache>,
    mit_pool: bool,
) -> (Steuerung, Kern) {
    let (zu_p, zu_c) = RingBuffer::new(1024);
    let (von_p, von_c) = RingBuffer::new(8192);
    let anzeige = Arc::new(Anzeige::default());
    let n_ein = opt.kern.eingaenge.min(MAX_EINGAENGE);
    let mut kopt = opt.kern.clone();
    kopt.eingaenge = n_ein;
    let (rec_p, schreiber) = if n_ein > 0 {
        let (p, c) = RingBuffer::new(sr as usize * n_ein * 4);
        (Some(p), Some(Schreiber::neu(c, n_ein, sr)))
    } else {
        (None, None)
    };
    let (srec_p, sampler_schreiber) = if n_ein > 0 {
        let (p, c) = RingBuffer::new(sr as usize * 2 * 4);
        (Some(p), Some(SamplerSchreiber::neu(c, sr)))
    } else {
        (None, None)
    };
    let (l_p, lautheit) = if opt.lautheit {
        let (p, c) = RingBuffer::new(sr as usize * 2);
        (Some(p), Some((c, Lautheit::neu(sr))))
    } else {
        (None, None)
    };
    let kern = Kern::neu_mit_pool(sr, kopt, zu_c, von_p, anzeige.clone(), rec_p, srec_p, l_p, mit_pool);
    let st = Steuerung {
        sr,
        n_ein,
        ein_gebraucht: 0,
        ein_erstes_geraet: usize::MAX,
        aufnahme_ordner: opt.aufnahme_ordner.unwrap_or_else(|| std::env::temp_dir().join("osynth-aufnahmen")),
        zu_kern: zu_p,
        rueckstau: VecDeque::new(),
        von_kern: von_c,
        anzeige,
        generation: 0,
        letztes: None,
        clip_solo: None,
        struktur: None,
        neu_bauen: false,
        layout: Arc::new(Layout::default()),
        alte_layouts: VecDeque::new(),
        kanal_steuer: HashMap::new(),
        send_steuer: HashMap::new(),
        plugins: HashMap::new(),
        eigene: Default::default(),
        plugin_version: 0,
        zustaende_uebernehmen: false,
        zustand_vorrang: HashMap::new(),
        host: Arc::new(Host::neu(sr)),
        lader: Lader::neu(3),
        samples: Samples::neu_mit_cache(sr, sample_cache),
        spur_kits: HashMap::new(),
        tw: None,
        bezug: None,
        lauf: Tempolauf::Normal,
        band: 1.0,
        ereignisse: Vec::new(),
        schutz: Schutz::Bereit,
        entfernen: Vec::new(),
        routing_meldungen: Vec::new(),
        schreiber,
        midi_take: None,
        midi_spuren: Vec::new(),
        midi_quellen: Vec::new(),
        midi_vorhanden: Vec::new(),
        lautheit,
        lufs: (f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY, 0.0),
        verloren_gemeldet: 0,
        aufnahme_spuren: 0,
        aufnahme_beauftragt: false,
        takes_offen: 0,
        asynchron: mpsc::channel(),
        render_fehler_gemeldet: HashSet::new(),
        plugin_cpu: HashMap::new(),
        kopfhoerer: (opt.kern.kopfhoerer, opt.kern.deckel_db.min(0.0)),
        schutz_grenze_db: schutz_grenze_klemmen(opt.kern.schutz_grenze_db),
        ausgewaehlt: None,
        latenz_gebaut: HashMap::new(),
        latenz_neu_um: HashMap::new(),
        latenz_vorgabe: HashMap::new(),
        geraet_latenz: (0, 0, 0),
        aufnahme_korrektur: opt.aufnahme_korrektur,
        auto_mithoeren: opt.kern.auto_mithoeren,
        vorhoerer: crate::vorhoeren::Vorhoerer::neu(sr),
        auto: Default::default(),
        sampler_cache: SamplerCache::default(),
        sampler_rec: None,
        sampler_schreiber,
        sampler_takes_offen: 0,
    };
    let mut st = st;
    st.aufnahme_latenz_senden();
    (st, kern)
}

fn db_text(faktor: f32) -> String {
    let db = osynth_modell::faktor_zu_db(faktor as f64);
    format!("{db:+.1} dBFS").replace('.', ",").replace('-', "\u{2212}")
}

/// Solo-Werkzeug (OSY-54, Logic): Projekt, in dem nur der Clip `clip_id` klingt. Alle anderen
/// Clips sind stumm, die Spur des Clips steht auf Solo (Busse, Sends und Master wie bei einem
/// normalen Spur-Solo), der Clip selbst und seine Spur sind nicht stumm. Gibt es den Clip nicht,
/// bleibt das Projekt unverändert.
pub fn clip_solo_projekt(p: &Projekt, clip_id: &str) -> Projekt {
    let mut q = p.clone();
    if !q.spuren.iter().any(|s| s.clips.iter().any(|c| c.id == clip_id)) {
        return q;
    }
    for s in &mut q.spuren {
        let hat = s.clips.iter().any(|c| c.id == clip_id);
        s.kanal.solo = hat;
        if hat {
            s.kanal.stumm = false;
        }
        for c in &mut s.clips {
            c.stumm = c.id != clip_id;
        }
    }
    for b in &mut q.busse {
        b.kanal.solo = false;
    }
    q
}

impl Steuerung {
    fn senden(&mut self, m: ZuKern) {
        if !self.rueckstau.is_empty() {
            self.rueckstau.push_back(m);
            return;
        }
        if let Err(rtrb::PushError::Full(m)) = self.zu_kern.push(m) {
            self.rueckstau.push_back(m);
        }
    }

    fn rueckstau_leeren(&mut self) {
        while let Some(m) = self.rueckstau.pop_front() {
            if let Err(rtrb::PushError::Full(m)) = self.zu_kern.push(m) {
                self.rueckstau.push_front(m);
                break;
            }
        }
    }

    /// Projekt abgleichen. Mit Clip-Solo (Solo-Werkzeug) gilt das daraus abgeleitete Projekt
    /// ([`clip_solo_projekt`]).
    pub fn projekt(&mut self, p: &Projekt, quelle: &dyn SampleQuelle) {
        match self.clip_solo.clone() {
            Some(id) => self.projekt_abgleichen(&clip_solo_projekt(p, &id), quelle),
            None => self.projekt_abgleichen(p, quelle),
        }
    }

    fn kanal_feld_abgleichen_schnell(
        id: &str,
        alt_k: &mut osynth_modell::Kanal,
        p_k: &osynth_modell::Kanal,
        kanal_steuer: &mut HashMap<String, Arc<KanalSteuerung>>,
        send_steuer: &mut HashMap<String, HashMap<String, Arc<SendSteuerung>>>,
        stumm_neu: &mut bool,
        geraete_neu: &mut bool,
        samples_geaendert: &mut bool,
        auto_geaendert: &mut Vec<String>,
    ) {
        if alt_k.lautstaerke_db != p_k.lautstaerke_db {
            alt_k.lautstaerke_db = p_k.lautstaerke_db;
            let st = if let Some(st) = kanal_steuer.get(id) {
                st
            } else {
                kanal_steuer.entry(id.to_string()).or_insert_with(|| Arc::new(KanalSteuerung::neu()))
            };
            let db = if p_k.lautstaerke_db.is_finite() { p_k.lautstaerke_db.min(24.0) } else { -200.0 };
            st.faktor.setzen(osynth_modell::db_zu_faktor(db) as f32);
        }
        if alt_k.pan != p_k.pan {
            alt_k.pan = p_k.pan;
            let st = if let Some(st) = kanal_steuer.get(id) {
                st
            } else {
                kanal_steuer.entry(id.to_string()).or_insert_with(|| Arc::new(KanalSteuerung::neu()))
            };
            st.pan.setzen(if p_k.pan.is_finite() { p_k.pan as f32 } else { 0.0 });
        }
        if alt_k.stumm != p_k.stumm {
            alt_k.stumm = p_k.stumm;
            *stumm_neu = true;
        }
        if alt_k.solo != p_k.solo {
            alt_k.solo = p_k.solo;
            *stumm_neu = true;
        }
        if alt_k.sends.len() == p_k.sends.len() {
            for (alt_s, p_s) in alt_k.sends.iter_mut().zip(&p_k.sends) {
                if alt_s.pegel_db != p_s.pegel_db {
                    alt_s.pegel_db = p_s.pegel_db;
                    let ss = send_steuer
                        .get(id)
                        .and_then(|m| m.get(p_s.id.as_str()))
                        .cloned()
                        .unwrap_or_else(|| {
                            send_steuer
                                .entry(id.to_string())
                                .or_default()
                                .entry(p_s.id.clone())
                                .or_insert_with(|| Arc::new(SendSteuerung::neu()))
                                .clone()
                        });
                    let db = if p_s.pegel_db.is_finite() { p_s.pegel_db.min(24.0) } else { -200.0 };
                    ss.faktor.setzen(osynth_modell::db_zu_faktor(db) as f32);
                }
                if alt_s.aus != p_s.aus {
                    alt_s.aus = p_s.aus;
                    *stumm_neu = true;
                }
            }
        } else {
            alt_k.sends.clone_from(&p_k.sends);
            *stumm_neu = true;
        }
        if alt_k.geraete != p_k.geraete {
            if alt_k.geraete.len() != p_k.geraete.len() {
                *samples_geaendert = true;
            } else {
                for (ag, pg) in alt_k.geraete.iter().zip(&p_k.geraete) {
                    if matches!(
                        (&ag.eigen, &pg.eigen),
                        (Some(osynth_modell::EigenGeraet::Sampler(a)), Some(osynth_modell::EigenGeraet::Sampler(b))) if a.sample != b.sample
                    ) {
                        *samples_geaendert = true;
                    }
                }
            }
            alt_k.geraete.clone_from(&p_k.geraete);
            *geraete_neu = true;
        }
        if alt_k.automation != p_k.automation {
            if alt_k.automation.modus != p_k.automation.modus
                || alt_k.automation.kurve(&osynth_modell::AutomationsZiel::Stumm)
                    != p_k.automation.kurve(&osynth_modell::AutomationsZiel::Stumm)
            {
                *stumm_neu = true;
            }
            alt_k.automation.clone_from(&p_k.automation);
            auto_geaendert.push(id.to_string());
        }
    }

    fn spur_mono(&self, s: &osynth_modell::Spur) -> bool {
        if s.art != SpurArt::Audio || s.ist_eingefroren() {
            return false;
        }
        let mut hat_audio = false;
        for c in &s.clips {
            if let ClipInhalt::Audio(a) = &c.inhalt {
                hat_audio = true;
                if !self.samples.mono(&a.sample.inhalt).unwrap_or(false) {
                    return false;
                }
            }
        }
        if hat_audio {
            true
        } else {
            matches!(s.eingang, Eingang::Audio { stereo: false, .. })
        }
    }

    fn stumm_anwenden(&mut self, p: &Projekt) {
        let auto = &self.auto;
        let kanal_steuer = &mut self.kanal_steuer;
        let send_steuer = &mut self.send_steuer;
        Stummschaltung::anwenden(
            p,
            &|id, k| auto.stumm_fest(id, k),
            |id, st| {
                if let Some(ks) = kanal_steuer.get(id) {
                    ks.stumm_haupt.store(st, Ordering::Relaxed);
                }
            },
            |kid, sid, st| {
                if let Some(ss) = send_steuer.get(kid).and_then(|m| m.get(sid)) {
                    ss.stumm.store(st, Ordering::Relaxed);
                }
            },
        );
    }

    fn eingaenge_setzen(&mut self, p: &Projekt) {
        let mut gebraucht = 0u32;
        for s in &p.spuren {
            let Some(st) = self.kanal_steuer.get(&s.id) else { continue };
            let eingefroren = s.ist_eingefroren();
            st.scharf.store(s.aufnahme && !eingefroren, Ordering::Relaxed);
            st.ausgewaehlt.store(self.ausgewaehlt.as_deref() == Some(s.id.as_str()) && !eingefroren, Ordering::Relaxed);
            st.mithoeren.store(s.mithoeren && s.art == SpurArt::Audio && !eingefroren, Ordering::Relaxed);
            let (erster, anzahl) = match &s.eingang {
                Eingang::Audio { erster, stereo } => (*erster as usize, if *stereo { 2 } else { 1 }),
                _ => (0, standard_eingaenge(self.n_ein, self.ein_erstes_geraet)),
            };
            let anzahl = if erster + anzahl <= self.n_ein { anzahl } else { 0 };
            st.ein_erster.store(erster as u32, Ordering::Relaxed);
            st.ein_anzahl.store(anzahl as u32, Ordering::Relaxed);
            if s.art == SpurArt::Audio && !eingefroren && (s.aufnahme || s.mithoeren) {
                gebraucht |= eingang_maske(erster, anzahl);
            }
            let filter = match &s.eingang {
                Eingang::Midi { kanal: Some(k), .. } => (*k).clamp(1, 16) as u32,
                _ => 0,
            };
            st.midi_kanal.store(filter, Ordering::Relaxed);
            st.midi_quelle.store(midi_quelle_filter(&s.eingang, &self.midi_quellen, &self.midi_vorhanden), Ordering::Relaxed);
            st.mono.store(self.spur_mono(s), Ordering::Relaxed);
        }
        // OSY-99 / OSY-74: Eingänge für den Sampler-Recorder NUR öffnen, solange Aufnahme oder
        // ausdrückliches Mithören aktiv ist (niemals im Ruhezustand oder beim bloßen Öffnen).
        if let Some(sr) = &self.sampler_rec
            && (sr.aufnahme || sr.mithoeren)
        {
            let e = sr.erster as usize;
            let a = sr.anzahl as usize;
            if e + a <= self.n_ein {
                gebraucht |= eingang_maske(e, a);
            }
        }
        self.ein_gebraucht = gebraucht;
    }

    fn projekt_abgleichen(&mut self, p: &Projekt, quelle: &dyn SampleQuelle) {
        // Schnellpfad bei unveränderter Struktur (z. B. 60-Hz-Fader/Pan/Send-Ziehen):
        // Kein `Projekt::clone()`, kein `Struktur::aus()`, kein `Stummschaltung::neu_mit()`,
        // kein `p.samples()`-Scan und kein `samples_aufraeumen()`, wenn nur Regler bewegt wurden.
        if !self.neu_bauen
            && !self.zustaende_uebernehmen
            && self.letztes.is_some()
            && self.struktur.as_ref().is_some_and(|st| st.gleich(p, self.sr))
        {
            let mut alt = self.letztes.take().expect("oben geprüft");
            let tempo_neu = alt.tempo != p.tempo;
            let karte_felder_neu = tempo_neu
                || alt.taktart != p.taktart
                || alt.tempo_punkte != p.tempo_punkte
                || alt.taktwechsel != p.taktwechsel
                || alt.varispeed != p.varispeed;
            let muster_neu = alt.muster != p.muster;

            let mut stumm_neu = false;
            let mut geraete_neu = false;
            let mut eingang_neu = false;
            let mut samples_geaendert = false;
            let mut clips_geaendert: Vec<usize> = Vec::new();
            let mut kits_geaendert: Vec<usize> = Vec::new();
            let mut auto_geaendert: Vec<String> = Vec::new();

            for (si, (alt_s, p_s)) in alt.spuren.iter_mut().zip(&p.spuren).enumerate() {
                Self::kanal_feld_abgleichen_schnell(
                    &p_s.id,
                    &mut alt_s.kanal,
                    &p_s.kanal,
                    &mut self.kanal_steuer,
                    &mut self.send_steuer,
                    &mut stumm_neu,
                    &mut geraete_neu,
                    &mut samples_geaendert,
                    &mut auto_geaendert,
                );
                if alt_s.aufnahme != p_s.aufnahme || alt_s.mithoeren != p_s.mithoeren || alt_s.eingang != p_s.eingang {
                    alt_s.aufnahme = p_s.aufnahme;
                    alt_s.mithoeren = p_s.mithoeren;
                    alt_s.eingang.clone_from(&p_s.eingang);
                    eingang_neu = true;
                }
                if alt_s.clips != p_s.clips {
                    alt_s.clips.clone_from(&p_s.clips);
                    clips_geaendert.push(si);
                    samples_geaendert = true;
                }
                if alt_s.drumkit != p_s.drumkit {
                    let klang_anders = match (graph::drumkit_live(alt_s), graph::drumkit_live(p_s)) {
                        (Some(a), Some(b)) => !kit_klang_gleich(a, b),
                        (None, None) => false,
                        _ => true,
                    };
                    if klang_anders {
                        kits_geaendert.push(si);
                        samples_geaendert = true;
                    }
                    if let (Some(a_kit), Some(p_kit)) = (alt_s.drumkit.as_mut(), p_s.drumkit.as_ref()) {
                        if a_kit.klaenge.len() == p_kit.klaenge.len()
                            && a_kit.klaenge.iter().zip(&p_kit.klaenge).all(|(a, b)| a.id == b.id)
                        {
                            for (a_kl, p_kl) in a_kit.klaenge.iter_mut().zip(&p_kit.klaenge) {
                                Self::kanal_feld_abgleichen_schnell(
                                    &p_kl.id,
                                    &mut a_kl.kanal,
                                    &p_kl.kanal,
                                    &mut self.kanal_steuer,
                                    &mut self.send_steuer,
                                    &mut stumm_neu,
                                    &mut geraete_neu,
                                    &mut samples_geaendert,
                                    &mut auto_geaendert,
                                );
                                if a_kl.name != p_kl.name {
                                    a_kl.name.clone_from(&p_kl.name);
                                }
                                a_kl.ton = p_kl.ton;
                                if a_kl.sample != p_kl.sample {
                                    a_kl.sample.clone_from(&p_kl.sample);
                                    samples_geaendert = true;
                                }
                                a_kl.lautstaerke_db = p_kl.lautstaerke_db;
                                a_kl.pan = p_kl.pan;
                                a_kl.halbtoene = p_kl.halbtoene;
                                a_kl.choke = p_kl.choke;
                                a_kl.farbe = p_kl.farbe;
                                a_kl.huellkurve = p_kl.huellkurve;
                            }
                            a_kit.werk = p_kit.werk;
                            a_kit.aufgeklappt = p_kit.aufgeklappt;
                        } else {
                            alt_s.drumkit.clone_from(&p_s.drumkit);
                            stumm_neu = true;
                            geraete_neu = true;
                            samples_geaendert = true;
                        }
                    } else {
                        alt_s.drumkit.clone_from(&p_s.drumkit);
                        stumm_neu = true;
                        geraete_neu = true;
                        samples_geaendert = true;
                    }
                }
                if alt_s.neben_ausgaenge != p_s.neben_ausgaenge {
                    if alt_s.neben_ausgaenge.len() == p_s.neben_ausgaenge.len()
                        && alt_s.neben_ausgaenge.iter().zip(&p_s.neben_ausgaenge).all(|(a, b)| a.id == b.id)
                    {
                        for (a_na, p_na) in alt_s.neben_ausgaenge.iter_mut().zip(&p_s.neben_ausgaenge) {
                            Self::kanal_feld_abgleichen_schnell(
                                &p_na.id,
                                &mut a_na.kanal,
                                &p_na.kanal,
                                &mut self.kanal_steuer,
                                &mut self.send_steuer,
                                &mut stumm_neu,
                                &mut geraete_neu,
                                &mut samples_geaendert,
                                &mut auto_geaendert,
                            );
                            if a_na.name != p_na.name {
                                a_na.name.clone_from(&p_na.name);
                            }
                            a_na.farbe = p_na.farbe;
                        }
                    } else {
                        alt_s.neben_ausgaenge.clone_from(&p_s.neben_ausgaenge);
                        stumm_neu = true;
                        geraete_neu = true;
                    }
                }
                if alt_s.name != p_s.name {
                    alt_s.name.clone_from(&p_s.name);
                }
                alt_s.farbe = p_s.farbe;
                alt_s.hoehe = p_s.hoehe;
                alt_s.skala = p_s.skala;
                if alt_s.ordner != p_s.ordner {
                    alt_s.ordner.clone_from(&p_s.ordner);
                }
                alt_s.versteckt = p_s.versteckt;
            }
            for (alt_b, p_b) in alt.busse.iter_mut().zip(&p.busse) {
                Self::kanal_feld_abgleichen_schnell(
                    &p_b.id,
                    &mut alt_b.kanal,
                    &p_b.kanal,
                    &mut self.kanal_steuer,
                    &mut self.send_steuer,
                    &mut stumm_neu,
                    &mut geraete_neu,
                    &mut samples_geaendert,
                    &mut auto_geaendert,
                );
                if alt_b.name != p_b.name {
                    alt_b.name.clone_from(&p_b.name);
                }
                alt_b.farbe = p_b.farbe;
                alt_b.ist_return = p_b.ist_return;
                alt_b.im_arrangement = p_b.im_arrangement;
            }
            Self::kanal_feld_abgleichen_schnell(
                MASTER_ID,
                &mut alt.master,
                &p.master,
                &mut self.kanal_steuer,
                &mut self.send_steuer,
                &mut stumm_neu,
                &mut geraete_neu,
                &mut samples_geaendert,
                &mut auto_geaendert,
            );

            // Globale Felder in `alt` in-place nachführen
            alt.format = p.format;
            if alt.titel != p.titel {
                alt.titel.clone_from(&p.titel);
            }
            alt.tempo = p.tempo;
            alt.taktart = p.taktart;
            if alt.tonart != p.tonart {
                alt.tonart.clone_from(&p.tonart);
            }
            alt.loop_bereich = p.loop_bereich;
            alt.metronom = p.metronom;
            if alt.marker != p.marker {
                alt.marker.clone_from(&p.marker);
            }
            alt.master_im_arrangement = p.master_im_arrangement;
            alt.versteckte_spuren_ausblenden = p.versteckte_spuren_ausblenden;
            if muster_neu {
                alt.muster.clone_from(&p.muster);
            }
            if karte_felder_neu {
                alt.tempo_punkte.clone_from(&p.tempo_punkte);
                alt.taktwechsel.clone_from(&p.taktwechsel);
                alt.varispeed = p.varispeed;
            }

            if samples_geaendert {
                for (_, s) in p.samples() {
                    if !self.samples.hat_pfad(&s.inhalt) {
                        self.samples.pfad_merken(&s.inhalt, quelle.pfad(s));
                    }
                }
            }

            let mut karte_neu = false;
            let mut lauf_neu = false;
            if karte_felder_neu || self.bezug.is_none() {
                let v = p.varispeed;
                let (lauf, band) = match (v.wirksam(), v.modus) {
                    (false, _) => (Tempolauf::Normal, 1.0),
                    (true, osynth_modell::VarispeedModus::NurGeschwindigkeit) => (Tempolauf::Tempo(v.faktor()), 1.0),
                    (true, osynth_modell::VarispeedModus::Band) => (Tempolauf::Normal, v.faktor()),
                    (true, osynth_modell::VarispeedModus::BandUndMidi) => (Tempolauf::Band(v.faktor()), 1.0),
                };
                self.lauf = lauf;
                if self.band != band {
                    self.band = band;
                    self.senden(ZuKern::Band(band));
                }
                let bezug = Bezug::aus(p, self.lauf);
                karte_neu = self.bezug.as_ref() != Some(&bezug);
                lauf_neu = self.bezug.as_ref().map(|b| b.lauf) != Some(bezug.lauf);
                if karte_neu {
                    self.bezug = Some(bezug);
                }
            }

            if geraete_neu {
                self.eigene.abgleichen(p);
                self.sampler_cache.abgleichen(p, self.sr, &mut self.samples, &self.eigene);
                if let Some(sr) = &self.sampler_rec
                    && !self.eigene.hat(&sr.plugin_id)
                {
                    self.sampler_rec = None;
                    self.senden(ZuKern::SamplerAufnahme(None));
                }
                if !self.plugins.is_empty() {
                    for (_, k) in p.kanaele_mit_id() {
                        for g in &k.geraete {
                            if let Some(pl) = self.plugins.get(&g.id).and_then(|e| e.platz.as_ref()) {
                                pl.umgangen.store(g.umgangen, Ordering::Relaxed);
                            }
                        }
                    }
                }
            } else if tempo_neu {
                self.sampler_cache.abgleichen(p, self.sr, &mut self.samples, &self.eigene);
            }

            if stumm_neu {
                self.stumm_anwenden(p);
            }
            if eingang_neu {
                self.eingaenge_setzen(p);
            } else if !clips_geaendert.is_empty() {
                for &si in &clips_geaendert {
                    let s = &p.spuren[si];
                    if let Some(st) = self.kanal_steuer.get(&s.id) {
                        st.mono.store(self.spur_mono(s), Ordering::Relaxed);
                    }
                }
            }

            if karte_neu || lauf_neu || muster_neu {
                for (si, s) in p.spuren.iter().enumerate() {
                    let hat_audio = s.clips.iter().any(|c| matches!(c.inhalt, ClipInhalt::Audio(_)));
                    let hat_muster = muster_neu && s.clips.iter().any(|c| matches!(c.inhalt, ClipInhalt::Muster(_)));
                    if clips_geaendert.contains(&si) || (karte_neu && hat_audio) || lauf_neu || hat_muster {
                        self.clips_senden(s, &p.muster);
                    }
                }
            } else {
                for &si in &clips_geaendert {
                    self.clips_senden(&p.spuren[si], &p.muster);
                }
            }
            for &si in &kits_geaendert {
                self.kit_senden(&p.spuren[si]);
            }

            if self.auto.hat_neu() {
                self.automation_senden(p);
            } else if !auto_geaendert.is_empty() {
                for (id, k) in p.kanaele_mit_id() {
                    if auto_geaendert.iter().any(|x| x == id)
                        && let Some(m) = self.auto.abgleichen_kanal(id, k, &self.layout, self.generation)
                    {
                        self.senden(m);
                    }
                }
            }

            if karte_neu && let Some(b) = &self.bezug {
                let achse = Zeitachse::aus_karte(self.sr as f64, b.karte.clone());
                self.senden(ZuKern::Zeit(Box::new(achse)));
            }
            let tw = TransportWerte::aus(p);
            if self.tw != Some(tw) {
                self.tw = Some(tw);
                self.senden(ZuKern::Transport(tw));
            }
            self.letztes = Some(alt);
            if samples_geaendert || karte_neu || lauf_neu {
                self.samples_aufraeumen();
            }
            return;
        }

        // Vollpfad: erster Abgleich, Strukturänderung oder `PluginZustaendeUebernehmen`
        if self.letztes.as_ref() == Some(p) && !self.zustaende_uebernehmen {
            return;
        }
        for (_, s) in p.samples() {
            self.samples.pfad_merken(&s.inhalt, quelle.pfad(s));
        }
        self.plugins_abgleichen(p, quelle);
        if !self.struktur.as_ref().is_some_and(|st| st.gleich(p, self.sr)) {
            self.struktur = Some(Struktur::aus(p, self.sr));
            self.neu_bauen = true;
        }
        let tw = TransportWerte::aus(p);
        // Varispeed (OSY-22): „Nur Geschwindigkeit“ und „Varispeed und MIDI“ über Karte und
        // Clips, die Bandmaschine im Kern
        let v = p.varispeed;
        let (lauf, band) = match (v.wirksam(), v.modus) {
            (false, _) => (Tempolauf::Normal, 1.0),
            (true, osynth_modell::VarispeedModus::NurGeschwindigkeit) => (Tempolauf::Tempo(v.faktor()), 1.0),
            (true, osynth_modell::VarispeedModus::Band) => (Tempolauf::Normal, v.faktor()),
            (true, osynth_modell::VarispeedModus::BandUndMidi) => (Tempolauf::Band(v.faktor()), 1.0),
        };
        self.lauf = lauf;
        if self.band != band {
            self.band = band;
            self.senden(ZuKern::Band(band));
        }
        let bezug = Bezug::aus(p, self.lauf);
        let karte_neu = self.bezug.as_ref() != Some(&bezug);
        let lauf_neu = self.bezug.as_ref().map(|b| b.lauf) != Some(bezug.lauf);
        if karte_neu {
            self.bezug = Some(bezug);
        }
        // OSY-26: ein geändertes Muster ändert die Noten aller Clips, die darauf verweisen
        let muster_neu = self.letztes.as_ref().is_none_or(|l| l.muster != p.muster);
        self.werte_setzen(p);
        if !self.neu_bauen {
            for s in &p.spuren {
                let hat_audio = s.clips.iter().any(|c| matches!(c.inhalt, ClipInhalt::Audio(_)));
                let hat_muster = muster_neu && s.clips.iter().any(|c| matches!(c.inhalt, ClipInhalt::Muster(_)));
                let clips_anders = self.letztes.as_ref().and_then(|l| l.spur(&s.id)).is_none_or(|alt| alt.clips != s.clips);
                if clips_anders || (karte_neu && hat_audio) || lauf_neu || hat_muster {
                    self.clips_senden(s, &p.muster);
                }
                if let Some(k) = graph::drumkit_live(s)
                    && !self.spur_kits.get(&s.id).is_some_and(|alt| kit_klang_gleich(alt, k))
                {
                    self.kit_senden(s);
                }
            }
            self.automation_senden(p);
        }
        if karte_neu && let Some(b) = &self.bezug {
            let achse = Zeitachse::aus_karte(self.sr as f64, b.karte.clone());
            self.senden(ZuKern::Zeit(Box::new(achse)));
        }
        if self.tw != Some(tw) {
            self.tw = Some(tw);
            self.senden(ZuKern::Transport(tw));
        }
        self.letztes = Some(p.clone());
        if self.neu_bauen {
            self.bauen();
        }
        self.samples_aufraeumen();
    }

    /// Automation (OSY-21): geänderte Kurven ohne Neuaufbau an den Kern.
    fn automation_senden(&mut self, p: &Projekt) {
        for m in self.auto.abgleichen(p, &self.layout, self.generation) {
            self.senden(m);
        }
    }

    fn clips_senden(&mut self, s: &osynth_modell::Spur, muster: &[osynth_modell::Muster]) {
        let Some(&kanal) = self.layout.index.get(&s.id) else { return };
        let Some(bezug) = self.bezug.clone() else { return };
        let liste = self.clip_liste(s, muster, &bezug);
        let generation = self.generation;
        self.senden(ZuKern::Clips { generation, kanal, liste: Box::new(liste) });
    }

    /// Drum-Kit einer Spur (OSY-26) neu an den Kern geben: Klänge, Lautstärke, Pan, Tonhöhe und
    /// die inzwischen geladenen Samples. Ohne Neuaufbau; klingende Stimmen laufen weiter.
    fn kit_senden(&mut self, s: &osynth_modell::Spur) {
        let (Some(&kanal), Some(kit)) = (self.layout.index.get(&s.id), graph::drumkit_live(s)) else { return };
        let def = self.kit_def(kit);
        self.spur_kits.insert(s.id.clone(), kit.clone());
        let generation = self.generation;
        self.senden(ZuKern::Kit { generation, kanal, kit: Box::new(def) });
    }

    /// Definition eines Drum-Kits mit den Samples, die schon geladen sind; stößt fehlende an.
    fn kit_def(&mut self, kit: &osynth_modell::DrumKit) -> crate::drumkit::KitDef {
        let samples = &mut self.samples;
        let sr = self.sr;
        crate::drumkit::KitDef::aus(kit, &mut |v| samples.holen(&kit_fassung(v, sr)))
    }

    /// Clip-Liste einer Spur entlang der Tempo-Karte; stößt fehlende Fassungen an.
    fn clip_liste(&mut self, s: &osynth_modell::Spur, muster: &[osynth_modell::Muster], bezug: &Bezug) -> ClipListe {
        let sr = self.sr;
        let dauern: HashMap<osynth_modell::Inhalt, f64> = s
            .clips
            .iter()
            .filter_map(|c| match &c.inhalt {
                ClipInhalt::Audio(a) => self.samples.dauer(&a.sample.inhalt).map(|d| (a.sample.inhalt.clone(), d)),
                _ => None,
            })
            .collect();
        let samples = &mut self.samples;
        ClipListe::aus_spur_bezug(s, muster, bezug, sr, &mut |_, k| samples.holen(k), &|i| dauern.get(i).copied())
    }

    fn samples_aufraeumen(&mut self) {
        let (Some(p), Some(bezug)) = (&self.letztes, &self.bezug) else { return };
        let mut gebraucht: HashSet<RenderSchluessel> = HashSet::new();
        for s in &p.spuren {
            if let Some(ef) = &s.eingefroren {
                gebraucht.insert(crate::clips::freeze_schluessel(ef, bezug, self.sr));
                continue;
            }
            let mut ueber = None;
            for c in &s.clips {
                if let ClipInhalt::Audio(a) = &c.inhalt {
                    crate::tempoclips::schluessel_eintragen(
                        s,
                        c,
                        a,
                        bezug,
                        self.sr,
                        self.samples.dauer(&a.sample.inhalt),
                        &mut ueber,
                        &mut gebraucht,
                    );
                }
            }
        }
        for (_, k) in kit_schluessel(p, self.sr) {
            gebraucht.insert(k);
        }
        for k in crate::sampler_aufnahme::alle_schluessel(p, self.sr) {
            gebraucht.insert(k);
        }
        self.samples.aufraeumen(&gebraucht);
    }

    fn plugins_abgleichen(&mut self, p: &Projekt, quelle: &dyn SampleQuelle) {
        let uebernehmen = std::mem::take(&mut self.zustaende_uebernehmen);
        let mut im_projekt = HashSet::new();
        for (_, g) in graph::aktive_plugins(p) {
                // eigene Geräte rechnen in der Engine (`werte_setzen`), nie in einem Worker-Prozess
                // (auch bei unbekannten eigenen Geräten oder `format == PluginFormat::Eigen` ohne `eigen`)
                if g.format == osynth_modell::PluginFormat::Eigen || g.eigen.is_some() {
                    continue;
                }
                im_projekt.insert(g.id.clone());
                let mut gleich = self.plugins.get(&g.id).map(|e| gleiches_plugin(&e.def, g)).unwrap_or(false);
                if gleich && uebernehmen {
                    gleich = self.zustand_uebernehmen(g, quelle);
                }
                if gleich {
                    continue;
                }
                if self.plugins.contains_key(&g.id) {
                    self.host.entfernen(&g.id);
                }
                self.plugin_version += 1;
                let (zustand, inhalt) = match self.zustand_vorrang.remove(&g.id) {
                    Some(z) => {
                        let i = Inhalt::von_bytes(&z);
                        (Some(z), Some(i))
                    }
                    None => {
                        let z = g.zustand.as_ref().and_then(|z| quelle.zustand(z));
                        let i = if z.is_some() { g.zustand.clone() } else { None };
                        (z, i)
                    }
                };
                self.plugins.insert(
                    g.id.clone(),
                    PluginEintrag {
                        def: g.clone(),
                        zustand_bytes: zustand.clone(),
                        inhalt,
                        platz: None,
                        zustand: Ladezustand::Laedt,
                        version: self.plugin_version,
                    },
                );
                self.lader.senden(LadeAuftrag {
                    plugin: g.clone(),
                    zustand,
                    version: self.plugin_version,
                    host: self.host.clone(),
                    art: LadeArt::Laden,
                });
        }
        let weg: Vec<String> = self.plugins.keys().filter(|id| !im_projekt.contains(*id)).cloned().collect();
        for id in weg {
            self.plugins.remove(&id);
            self.entfernen.push((id, self.generation + 1));
        }
    }

    /// `Befehl::PluginZustaendeUebernehmen` für ein unverändertes Gerät: Weicht
    /// `Plugin::zustand` von dem ab, was das Plugin hat, bekommt ein laufendes Plugin den
    /// Zustand gesetzt (im Lade-Thread, blockiert hier nicht). Lädt es noch oder ist es
    /// ausgefallen, wird es mit dem Zustand neu geladen, ebenso ohne Zustand (`None`: so wie
    /// frisch eingefügt). Liefert `false`, wenn neu geladen werden soll.
    fn zustand_uebernehmen(&mut self, g: &Plugin, quelle: &dyn SampleQuelle) -> bool {
        let Some(e) = self.plugins.get_mut(&g.id) else { return false };
        if g.zustand == e.inhalt {
            return true;
        }
        let Some(inhalt) = &g.zustand else { return false };
        let Some(bytes) = quelle.zustand(inhalt) else {
            // nicht lesbar: lieber den laufenden Stand behalten als auf den Init-Zustand fallen
            return true;
        };
        e.inhalt = Some(inhalt.clone());
        e.zustand_bytes = Some(bytes.clone());
        if e.zustand != Ladezustand::Laeuft {
            return false;
        }
        self.lader.senden(LadeAuftrag {
            plugin: e.def.clone(),
            zustand: Some(bytes),
            version: e.version,
            host: self.host.clone(),
            art: LadeArt::ZustandSetzen(self.asynchron.0.clone()),
        });
        true
    }

    fn werte_setzen(&mut self, p: &Projekt) {
        // eigene Geräte: anlegen, Einstellungen und Umgehen abgleichen (ohne Neuaufbau)
        self.eigene.abgleichen(p);
        // OSY-99: Sample-Daten (Mipmaps, Stretch, Slices) für alle aktiven Sampler abgleichen
        self.sampler_cache.abgleichen(p, self.sr, &mut self.samples, &self.eigene);
        if let Some(sr) = &self.sampler_rec
            && !self.eigene.hat(&sr.plugin_id)
        {
            self.sampler_rec = None;
            self.senden(ZuKern::SamplerAufnahme(None));
        }
        for (id, k) in p.kanaele_mit_id() {
            let st = if let Some(st) = self.kanal_steuer.get(id) {
                st
            } else {
                self.kanal_steuer.entry(id.to_string()).or_insert_with(|| Arc::new(KanalSteuerung::neu()))
            };
            let db = if k.lautstaerke_db.is_finite() { k.lautstaerke_db.min(24.0) } else { -200.0 };
            st.faktor.setzen(osynth_modell::db_zu_faktor(db) as f32);
            st.pan.setzen(if k.pan.is_finite() { k.pan as f32 } else { 0.0 });
            for s in &k.sends {
                let ss = if let Some(ss) = self.send_steuer.get(id).and_then(|m| m.get(s.id.as_str())) {
                    ss
                } else {
                    self.send_steuer
                        .entry(id.to_string())
                        .or_default()
                        .entry(s.id.clone())
                        .or_insert_with(|| Arc::new(SendSteuerung::neu()))
                };
                let db = if s.pegel_db.is_finite() { s.pegel_db.min(24.0) } else { -200.0 };
                ss.faktor.setzen(osynth_modell::db_zu_faktor(db) as f32);
            }
            if !self.plugins.is_empty() {
                for g in &k.geraete {
                    if let Some(pl) = self.plugins.get(&g.id).and_then(|e| e.platz.as_ref()) {
                        pl.umgangen.store(g.umgangen, Ordering::Relaxed);
                    }
                }
            }
        }
        self.stumm_anwenden(p);
        self.eingaenge_setzen(p);
    }

    /// Welche Audio-Eingänge das Projekt gerade braucht (Bit i = Eingang i+1). Ohne scharfe
    /// oder mithörende Audiospur: 0, dann öffnet OSYNTH kein Aufnahmegerät.
    pub fn eingaenge_gebraucht(&self) -> u32 {
        self.ein_gebraucht
    }

    fn bauen(&mut self) {
        let Some(p) = self.letztes.take() else { return };
        self.generation += 1;
        let bezug = self.bezug.clone().unwrap_or_else(|| Bezug::aus(&p, self.lauf));
        // Fassungen vorab holen (die Umgebung unten leiht `self` schon aus)
        let mut listen: HashMap<String, ClipListe> = p.spuren.iter().map(|s| (s.id.clone(), self.clip_liste(s, &p.muster, &bezug))).collect();
        // Drum-Kits (OSY-26) holen ihre Samples aus demselben Zwischenspeicher wie die Clips
        let sr = self.sr;
        let mut kits: HashMap<String, Box<crate::drumkit::RtKit>> =
            p.spuren.iter().filter_map(|s| graph::drumkit_live(s).map(|k| (s.id.clone(), Box::new(crate::drumkit::RtKit::neu(sr, self.kit_def(k)))))).collect();
        let plugins = &self.plugins;
        let plaetze = |id: &str| plugins.get(id).and_then(|e| e.platz.clone());
        let vorgabe = &self.latenz_vorgabe;
        let latenz_von = |id: &str| plugin_latenz(plugins, vorgabe, id);
        let neben_von = |id: &str| plugins.get(id).and_then(|e| e.platz.as_ref()).is_some_and(|p| !p.neben_eingaenge().is_empty());
        let latenz_gebaut: HashMap<String, usize> = plugins.keys().map(|id| (id.clone(), latenz_von(id))).collect();
        let eigene = &self.eigene;
        let eigen_von = |id: &str| eigene.platz(id).cloned();
        let mut clips = |s: &osynth_modell::Spur| listen.remove(&s.id).unwrap_or_default();
        let mut kit = |s: &osynth_modell::Spur| kits.remove(&s.id);
        let alt = self.layout.clone();
        let mut u = BauUmgebung {
            generation: self.generation,
            kanal_steuer: &mut self.kanal_steuer,
            send_steuer: &mut self.send_steuer,
            plaetze: &plaetze,
            latenz: &latenz_von,
            neben: &neben_von,
            eigene: &eigen_von,
            abtastrate: sr as f64,
            clips: &mut clips,
            kit: &mut kit,
            alt: Some(&alt),
        };
        let (mut g, layout, meldungen) = graph::bauen(&p, &mut u);
        self.auto.einsetzen(&mut g, &layout, &p);
        self.latenz_gebaut = latenz_gebaut;
        self.spur_kits = p.spuren.iter().filter_map(|s| graph::drumkit_live(s).map(|k| (s.id.clone(), k.clone()))).collect();
        self.senden(ZuKern::Graph(g));
        self.alte_layouts.push_back(std::mem::replace(&mut self.layout, Arc::new(layout)));
        while self.alte_layouts.len() > 8 {
            self.alte_layouts.pop_front();
        }
        for m in &meldungen {
            if !self.routing_meldungen.contains(m) {
                self.ereignisse.push(Ereignis::Fehler(m.clone()));
            }
        }
        self.routing_meldungen = meldungen;
        // Sends/Kanäle, die es nicht mehr gibt, vergessen
        let ids: HashSet<&String> = self.layout.kanal_ids.iter().collect();
        self.kanal_steuer.retain(|k, _| ids.contains(k));
        self.send_steuer.retain(|k, _| ids.contains(k));
        self.neu_bauen = false;
        self.sampler_rec_an_kern();
        self.letztes = Some(p);
    }

    fn sampler_rec_an_kern(&mut self) {
        let bef = self.sampler_rec.as_ref().and_then(|sr| {
            let &(kanal, geraet) = self.layout.plugin_ort.get(&sr.plugin_id)?;
            Some(SamplerAufnahmeBefehl {
                generation: self.generation,
                kanal,
                geraet,
                erster: sr.erster,
                anzahl: sr.anzahl,
                aufnahme: sr.aufnahme,
                mithoeren: sr.mithoeren,
                schwelle_lin: sr.schwelle_lin,
            })
        });
        self.senden(ZuKern::SamplerAufnahme(bef));
    }

    pub fn befehl(&mut self, b: Befehl) {
        match b {
            Befehl::KopfhoererModus { an, deckel_db } => {
                let d = if deckel_db.is_finite() { deckel_db.clamp(-60.0, 0.0) } else { -12.0 };
                self.kopfhoerer = (an, d);
                let deckel = osynth_modell::db_zu_faktor(d) as f32;
                self.senden(ZuKern::Kopfhoerer { an, deckel });
            }
            Befehl::SchutzGrenze(db) => {
                let d = schutz_grenze_klemmen(db);
                self.schutz_grenze_db = d;
                self.senden(ZuKern::SchutzGrenze(schutz_grenze_faktor(d)));
            }
            Befehl::SpurAusgewaehlt { spur_id } => {
                self.ausgewaehlt = spur_id;
                if let Some(p) = self.letztes.take() {
                    self.werte_setzen(&p);
                    self.letztes = Some(p);
                }
            }
            Befehl::ClipSolo { clip_id } => self.clip_solo = clip_id,
            Befehl::AutomationHalten { ziele } => {
                if self.auto.halten(ziele)
                    && let Some(p) = self.letztes.take()
                {
                    // Stumm-Taste und Kurven neu bewerten; ein fälliger Neuaufbau nimmt es selbst mit
                    self.werte_setzen(&p);
                    if !self.neu_bauen {
                        self.automation_senden(&p);
                    }
                    self.letztes = Some(p);
                }
            }
            Befehl::AutoMithoeren(an) => {
                self.auto_mithoeren = an;
                self.senden(ZuKern::AutoMithoeren(an));
            }
            Befehl::LautheitZuruecksetzen => {
                if let Some((_, m)) = self.lautheit.as_mut() {
                    m.zuruecksetzen();
                }
            }
            Befehl::PluginNeuStarten { plugin_id } => self.plugin_neu_starten(&plugin_id),
            Befehl::SampleVorhoeren { pfad, quell_tempo, loop_an, im_takt, modus, start_anteil } => {
                // Laufendes Vorhören sofort ausblenden, während das neue vorbereitet wird
                self.senden(ZuKern::Vorhoeren(None));
                let hier = self.anzeige.position.lesen();
                let projekt_tempo = self.bezug.as_ref().map(|b| b.karte.tempo_bei(hier)).unwrap_or(120.0);
                self.vorhoerer.starten(crate::vorhoeren::VorhoerAuftrag {
                    pfad,
                    quell_tempo,
                    projekt_tempo,
                    loop_an,
                    im_takt,
                    modus,
                    start_anteil,
                });
            }
            Befehl::VorhoerLoop(an) => {
                self.senden(ZuKern::VorhoerLoop(an));
            }
            Befehl::VorhoerenStopp => {
                self.vorhoerer.stoppen();
                self.senden(ZuKern::Vorhoeren(None));
            }
            Befehl::VorhoerPegel(db) => {
                let f = if db.is_finite() { osynth_modell::db_zu_faktor(db.min(6.0)) as f32 } else { 0.0 };
                self.senden(ZuKern::VorhoerPegel(f));
            }
            Befehl::Abspielen => self.senden(ZuKern::Befehl(KernBefehl::Abspielen)),
            Befehl::Stop => {
                self.aufnahme_beauftragt = false;
                self.senden(ZuKern::Befehl(KernBefehl::Stop));
            }
            Befehl::Aufnahme => {
                // K4: Läuft bereits eine Aufnahme, keinen zweiten Sitzung-Befehl nachschieben
                if self.aufnahme_beauftragt || self.anzeige.nimmt_auf.load(Ordering::Relaxed) {
                    return;
                }
                self.aufnahme_beauftragt = true;
                self.aufnahme_vorbereiten();
                self.senden(ZuKern::Befehl(KernBefehl::Aufnahme));
            }
            Befehl::Springen(s) => self.senden(ZuKern::Befehl(KernBefehl::Springen(s))),
            Befehl::SchutzZuruecksetzen => {
                self.pflegen();
                self.schutz = Schutz::Bereit;
                self.senden(ZuKern::Befehl(KernBefehl::SchutzZuruecksetzen));
            }
            // eigene Geräte haben kein Fenster beim Host (die Oberfläche zeichnet sie selbst)
            Befehl::PluginFensterOeffnen { plugin_id, .. } | Befehl::PluginFensterSchliessen { plugin_id } if self.eigene.hat(&plugin_id) => {}
            Befehl::PluginFensterOeffnen { plugin_id, skalierung } => {
                let host = self.host.clone();
                let tx = self.asynchron.0.clone();
                // Titel „<Plugin> – <Spur>“
                let titel = self
                    .letztes
                    .as_ref()
                    .and_then(|p| {
                        p.kanaele()
                            .find_map(|(n, k)| k.geraete.iter().find(|g| g.id == plugin_id).map(|g| (g.name.clone(), n.to_string())))
                    })
                    .map(|(g, s)| osynth_plugin_host::host::fenstertitel(&g, &s))
                    .unwrap_or_default();
                std::thread::spawn(move || {
                    if let Err(e) = host.fenster_oeffnen_titel(&plugin_id, skalierung, &titel) {
                        let _ = tx.send(Ereignis::Fehler(format!("Plugin-Fenster: {e}")));
                    }
                });
            }
            Befehl::PluginFensterSchliessen { plugin_id } => {
                let host = self.host.clone();
                std::thread::spawn(move || host.fenster_schliessen(&plugin_id));
            }
            Befehl::PluginParameter { plugin_id, param_id, wert } => {
                if let Some(&(kanal, geraet)) = self.layout.plugin_ort.get(&plugin_id) {
                    let generation = self.generation;
                    let wert = if wert.is_finite() { wert.clamp(0.0, 1.0) } else { return };
                    self.senden(ZuKern::Parameter { generation, kanal, geraet, param_id, wert });
                }
            }
            Befehl::NoteVorhoeren { spur_id, tonhoehe, anschlag, an } => {
                if let Some(&kanal) = self.layout.index.get(&spur_id) {
                    let generation = self.generation;
                    let t = tonhoehe.min(127);
                    let (status, d2) = if an { (0x90, anschlag.clamp(1, 127)) } else { (0x80, 0) };
                    self.senden(ZuKern::Note { generation, kanal, status, d1: t, d2 });
                }
            }
            Befehl::PluginZustaendeUebernehmen => self.zustaende_uebernehmen = true,
            Befehl::PluginZustaendeHolen => {
                let host = self.host.clone();
                let tx = self.asynchron.0.clone();
                let ids: Vec<String> = self
                    .plugins
                    .iter()
                    .filter(|(_, e)| e.zustand == Ladezustand::Laeuft)
                    .map(|(id, _)| id.clone())
                    .collect();
                std::thread::spawn(move || {
                    for id in ids {
                        match host.zustand_holen(&id) {
                            Ok(z) => {
                                let _ = tx.send(Ereignis::PluginZustand { plugin_id: id, zustand: z });
                            }
                            Err(e) => {
                                let _ = tx.send(Ereignis::Fehler(format!("Zustand von {id}: {e}")));
                            }
                        }
                    }
                });
            }
            Befehl::SamplerAufnahmeStart { plugin_id, erster, stereo, mithoeren, schwelle_db } => {
                if self.n_ein == 0 {
                    self.ereignisse.push(Ereignis::Fehler("Kein Audio-Eingang verfügbar".into()));
                    return;
                }
                let anzahl = if stereo && (erster as usize) + 2 <= self.n_ein { 2 } else { 1 };
                let schwelle_lin = schwelle_db.map(|db| osynth_modell::db_zu_faktor(db.clamp(-60.0, 0.0)) as f32);
                if let Some(w) = &self.sampler_schreiber {
                    w.senden(SamplerSchreibBefehl::Start {
                        plugin_id: plugin_id.clone(),
                        ordner: self.aufnahme_ordner.clone(),
                        kanaele: anzahl as u16,
                    });
                    self.sampler_takes_offen += 1;
                }
                self.sampler_rec = Some(SamplerRecZustand {
                    plugin_id,
                    erster,
                    anzahl,
                    aufnahme: true,
                    mithoeren,
                    schwelle_lin,
                });
                self.sampler_rec_an_kern();
                if let Some(p) = self.letztes.take() {
                    self.werte_setzen(&p);
                    self.letztes = Some(p);
                }
            }
            Befehl::SamplerAufnahmeStop { plugin_id } => {
                if self.sampler_rec.as_ref().is_some_and(|r| r.plugin_id == plugin_id) {
                    self.sampler_rec = None;
                    self.senden(ZuKern::SamplerAufnahme(None));
                    if let Some(p) = self.letztes.take() {
                        self.werte_setzen(&p);
                        self.letztes = Some(p);
                    }
                }
            }
            Befehl::SamplerMithoeren { plugin_id, erster, stereo, an } => {
                if an {
                    if self.n_ein == 0 {
                        return;
                    }
                    let anzahl = if stereo && (erster as usize) + 2 <= self.n_ein { 2 } else { 1 };
                    let laeuft_rec = self.sampler_rec.as_ref().is_some_and(|r| r.plugin_id == plugin_id && r.aufnahme);
                    if laeuft_rec {
                        if let Some(r) = self.sampler_rec.as_mut() {
                            r.mithoeren = true;
                        }
                    } else {
                        self.sampler_rec = Some(SamplerRecZustand {
                            plugin_id,
                            erster,
                            anzahl,
                            aufnahme: false,
                            mithoeren: true,
                            schwelle_lin: None,
                        });
                    }
                } else if let Some(r) = self.sampler_rec.as_mut()
                    && r.plugin_id == plugin_id
                {
                    if r.aufnahme {
                        r.mithoeren = false;
                    } else {
                        self.sampler_rec = None;
                    }
                }
                self.sampler_rec_an_kern();
                if let Some(p) = self.letztes.take() {
                    self.werte_setzen(&p);
                    self.letztes = Some(p);
                }
            }
        }
    }

    /// Plugin von Hand neu starten (nach wiederholten Abstürzen), mit dem letzten Zustand.
    /// AUSTAUSCHEN gegen `Host::neu_starten(plugin_id)`, sobald Paket B es liefert.
    fn plugin_neu_starten(&mut self, plugin_id: &str) {
        let Some(e) = self.plugins.get_mut(plugin_id) else { return };
        // Läuft die Instanz beim Host (auch nach wiederholten Abstürzen): `Host::neu_starten`
        // im dauerhaften Lade-Thread (der Prozess lebt so lange wie sein startender Thread).
        // Derselbe Platz bleibt im Graphen, kein Umbau nötig.
        if e.platz.is_some() && self.host.zustand(plugin_id).is_some() {
            let def = e.def.clone();
            let version = e.version;
            let host = self.host.clone();
            self.lader.senden(LadeAuftrag {
                plugin: def,
                zustand: None,
                version,
                host,
                art: LadeArt::NeuStarten,
            });
            return;
        }
        // Erstes Laden war misslungen: neu laden, mit dem letzten bekannten Zustand
        // aktueller Zustand, wenn der Prozess noch antwortet, sonst der zuletzt bekannte
        if let Ok(z) = self.host.zustand_holen(plugin_id) {
            e.zustand_bytes = Some(z);
        }
        self.host.entfernen(plugin_id);
        self.plugin_version += 1;
        e.version = self.plugin_version;
        e.platz = None;
        e.zustand = Ladezustand::Laedt;
        let def = e.def.clone();
        let zustand = e.zustand_bytes.clone();
        let version = self.plugin_version;
        let host = self.host.clone();
        self.lader.senden(LadeAuftrag {
            plugin: def,
            zustand,
            version,
            host,
            art: LadeArt::Laden,
        });
        // bis zum Laden spielt die Spur ohne das Plugin
        self.neu_bauen = true;
        self.pflegen();
    }

    fn aufnahme_vorbereiten(&mut self) {
        let Some(p) = &self.letztes else { return };
        let n = self.n_ein;
        let audio: Vec<AufnahmeSpur> = p
            .spuren
            .iter()
            .filter(|s| s.art == SpurArt::Audio && s.aufnahme && !s.ist_eingefroren())
            .filter_map(|s| {
                let k: Vec<usize> = match &s.eingang {
                    Eingang::Audio { erster, stereo } => {
                        let e = *erster as usize;
                        if *stereo { vec![e, e + 1] } else { vec![e] }
                    }
                    _ => (0..standard_eingaenge(n, self.ein_erstes_geraet).max(1)).collect(),
                };
                let k: Vec<usize> = k.into_iter().filter(|&c| c < n).collect();
                (!k.is_empty()).then(|| AufnahmeSpur { id: s.id.clone(), name: s.name.clone(), kanaele: k })
            })
            .collect();
        self.midi_spuren = p
            .spuren
            .iter()
            .filter(|s| s.art == SpurArt::Midi && s.aufnahme && !s.ist_eingefroren())
            .map(|s| {
                let f = match &s.eingang {
                    Eingang::Midi { kanal: Some(k), .. } => (*k).clamp(1, 16),
                    _ => 0,
                };
                (s.id.clone(), f, midi_quelle_filter(&s.eingang, &self.midi_quellen, &self.midi_vorhanden))
            })
            .collect();
        if let Some(w) = &self.schreiber {
            self.aufnahme_spuren = audio.len();
            w.senden(SchreibBefehl::Sitzung { spuren: audio, ordner: self.aufnahme_ordner.clone() });
        }
    }

    /// Neue Aufnahmen landen ab der nächsten Aufnahme in `ordner`.
    pub fn aufnahme_ordner_setzen(&mut self, ordner: PathBuf) {
        self.aufnahme_ordner = ordner;
    }

    /// Welcher Geräte-Port an welcher MIDI-Quelle hängt (Treiber, nach dem Verkabeln).
    /// Spuren mit `Eingang::Midi { port, .. }` filtern danach.
    /// Wie viele Eingänge das erste Eingangsgerät hat (aus der Verkabelung). Der
    /// Standard-Eingang einer Audiospur ist „Eingang 1–2“ dieses Geräts, bei einem Gerät mit
    /// nur einem Eingang (Headset-Mikrofon) „Eingang 1“, nie ein Paar über zwei Geräte.
    pub fn eingangsgeraet_setzen(&mut self, eingaenge: usize) {
        if self.ein_erstes_geraet == eingaenge {
            return;
        }
        self.ein_erstes_geraet = eingaenge;
        if let Some(p) = self.letztes.take() {
            self.werte_setzen(&p);
            self.letztes = Some(p);
        }
    }

    pub fn midi_quellen_setzen(&mut self, quellen: Vec<Option<String>>) {
        if self.midi_quellen == quellen {
            return;
        }
        self.midi_quellen = quellen;
        if let Some(p) = self.letztes.take() {
            self.werte_setzen(&p);
            self.letztes = Some(p);
        }
    }

    /// Welche MIDI-Ports der Audio-Server gerade anbietet, ob OSYNTH sie annimmt oder nicht
    /// (Treiber, nach dem Verkabeln). Ein gewählter Port, der hier fehlt, gilt als abgezogen:
    /// Die Spur hört dann auf alle MIDI-Eingänge (af-32, [`FEHLENDER_MIDI_PORT_HOERT_ALLE`]).
    pub fn midi_vorhanden_setzen(&mut self, ports: Vec<String>) {
        if self.midi_vorhanden == ports {
            return;
        }
        self.midi_vorhanden = ports;
        if let Some(p) = self.letztes.take() {
            self.werte_setzen(&p);
            self.letztes = Some(p);
        }
    }

    fn midi_take_beenden(&mut self, schlag: f64) {
        let Some(mut t) = self.midi_take.take() else { return };
        let offen: Vec<_> = t.offen.drain().collect();
        for ((q, k, ton), (s, v)) in offen {
            let e = if schlag > s { schlag } else { s + 0.25 };
            t.noten.push((k, q, Note { tonhoehe: ton, start: s, laenge: e - s, anschlag: v, kanal: k, stumm: false }));
        }
        if t.noten.is_empty() && t.regler.leer() {
            return;
        }
        // nicht vor Schlag 0 (der Latenzausgleich kann die ersten Noten knapp davor legen)
        let position = t.noten.iter().map(|(_, _, n)| n.start).chain(t.regler.anfang()).fold(t.start, f64::min).max(0.0);
        for (id, filter, port) in &t.spuren {
            let mut noten: Vec<Note> = t
                .noten
                .iter()
                .filter(|(k, q, _)| (*filter == 0 || *k + 1 == *filter) && crate::gemeinsam::quelle_passt(*port, *q))
                .map(|(_, _, n)| {
                    let start = (n.start - position).max(0.0);
                    let laenge = (n.start + n.laenge - position - start).max(1.0 / 64.0);
                    Note { start, laenge, ..*n }
                })
                .collect();
            noten.sort_by(|a, b| a.start.total_cmp(&b.start));
            let regler = t.regler.spuren(*filter, *port, position);
            if !noten.is_empty() || !regler.is_empty() {
                self.ereignisse.push(Ereignis::MidiAufgenommen { spur_id: id.clone(), noten, regler, position });
            }
        }
    }

    fn midi_ein(&mut self, schlag: f64, d: [u8; 3], q: u8) {
        let loop_ende = self.tw.filter(|t| t.loop_an).map(|t| t.loop_ende);
        let Some(t) = self.midi_take.as_mut() else { return };
        t.regler.midi_ein(schlag, d, q);
        let k = d[0] & 0x0F;
        let art = d[0] & 0xF0;
        let schliessen = |t: &mut MidiTake, s: f64, v: u8, ende: f64| {
            let e = if ende > s { ende } else { loop_ende.filter(|&le| le > s).unwrap_or(s + 0.25) };
            t.noten.push((k, q, Note { tonhoehe: d[1], start: s, laenge: e - s, anschlag: v.max(1), kanal: k, stumm: false }));
        };
        if art == 0x90 && d[2] > 0 {
            if let Some((s, v)) = t.offen.remove(&(q, k, d[1])) {
                schliessen(t, s, v, schlag);
            }
            t.offen.insert((q, k, d[1]), (schlag, d[2]));
        } else if (art == 0x80 || art == 0x90)
            && let Some((s, v)) = t.offen.remove(&(q, k, d[1])) {
                schliessen(t, s, v, schlag);
            }
    }

    fn grund(&self, m: &SchutzMeldung) -> String {
        let layout = std::iter::once(&self.layout)
            .chain(self.alte_layouts.iter().rev())
            .find(|l| l.generation == m.generation);
        let Some(l) = layout else { return "Ausgangsschutz ausgelöst".into() };
        let id = l.kanal_ids.get(m.kanal).map(String::as_str).unwrap_or("");
        let kanal = if id == MASTER_ID {
            "Master".to_string()
        } else {
            self.letztes
                .as_ref()
                .and_then(|p| p.spur(id).map(|s| s.name.clone()).or_else(|| p.bus(id).map(|b| b.name.clone())))
                .or_else(|| l.kanal_namen.get(m.kanal).cloned())
                .unwrap_or_else(|| id.to_string())
        };
        let geraet = m.geraet.and_then(|g| l.geraete.get(m.kanal).and_then(|v| v.get(g))).map(|(_, n)| n.clone());
        let ort = match geraet {
            Some(g) => format!("aus {g} auf {kanal}"),
            None if id == MASTER_ID => "am Master".to_string(),
            None => format!("auf {kanal}"),
        };
        match m.art {
            SchutzArt::NaN => format!("NaN {ort}"),
            SchutzArt::Inf => format!("Inf {ort}"),
            SchutzArt::Pegel => format!("Pegel {} {ort}", db_text(m.wert)),
        }
    }

    /// Hintergrundarbeit: Müll freigeben, Meldungen, Plugins, Samples, Neuaufbau.
    pub fn pflegen(&mut self) {
        self.rueckstau_leeren();
        for v in self.vorhoerer.abholen() {
            match v {
                Ok(p) => self.senden(ZuKern::Vorhoeren(Some(p))),
                Err(e) => {
                    self.senden(ZuKern::Vorhoeren(None));
                    self.ereignisse.push(Ereignis::Fehler(e));
                }
            }
        }
        let kern_gen = self.anzeige.generation.load(Ordering::Acquire);
        while let Ok(m) = self.von_kern.pop() {
            match m {
                VonKern::Muell(x) => drop(x),
                VonKern::Schutz(m) => {
                    if self.schutz == Schutz::Bereit {
                        let grund = self.grund(&m);
                        self.schutz = Schutz::Ausgeloest { grund: grund.clone() };
                        self.ereignisse.push(Ereignis::SchutzAusgeloest { grund });
                    }
                }
                VonKern::AufnahmeStart { schlag, midi_schlag, frame } => {
                    if let Some(w) = &self.schreiber {
                        // Ausgleich der Latenz könnte den Anfang vor Schlag 0 legen: dort abschneiden
                        let (schlag, ueberspringen) = if schlag < 0.0 {
                            // vor Schlag 0 gilt das Tempo des Songanfangs
                            let tempo = self.bezug.as_ref().map(|b| b.karte.tempo_anfang()).unwrap_or(120.0);
                            let spb = self.sr as f64 * 60.0 / tempo;
                            (0.0, (-schlag * spb).round() as u64)
                        } else {
                            (schlag, 0)
                        };
                        w.senden(SchreibBefehl::Start { frame, schlag, ueberspringen });
                        // je Audiospur eine Datei, jede meldet der Schreiber genau einmal (OSY-77)
                        self.takes_offen += self.aufnahme_spuren;
                    }
                    if self.midi_take.is_none() && !self.midi_spuren.is_empty() {
                        self.midi_take = Some(MidiTake {
                            start: midi_schlag,
                            offen: HashMap::new(),
                            noten: Vec::new(),
                            spuren: self.midi_spuren.clone(),
                            regler: Default::default(),
                        });
                    }
                }
                VonKern::AufnahmeStop { schlag, frame, ende } => {
                    if let Some(w) = &self.schreiber {
                        w.senden(SchreibBefehl::Stop { frame });
                    }
                    if ende {
                        self.midi_take_beenden(schlag);
                    } else if let Some(t) = self.midi_take.as_mut() {
                        // Cycle: nächster Durchgang
                        t.regler.naechster_durchgang();
                    }
                }
                VonKern::SamplerAufnahmeStop { frames } => {
                    if let Some(w) = &self.sampler_schreiber {
                        if frames > 0 {
                            w.senden(SamplerSchreibBefehl::Stop { frames });
                        } else {
                            w.senden(SamplerSchreibBefehl::Abbrechen);
                            self.sampler_takes_offen = self.sampler_takes_offen.saturating_sub(1);
                        }
                    }
                    if self.sampler_rec.as_ref().is_some_and(|r| r.aufnahme) {
                        self.sampler_rec = None;
                        if let Some(p) = self.letztes.take() {
                            self.werte_setzen(&p);
                            self.letztes = Some(p);
                        }
                    }
                }
                VonKern::MidiEin { schlag, daten, quelle } => self.midi_ein(schlag, daten, quelle),
            }
        }
        // geladene Plugins
        let mut neu_geladen = false;
        while let Ok(r) = self.lader.rx.try_recv() {
            match self.plugins.get_mut(&r.id) {
                Some(e) if e.version == r.version => {
                    match r.ergebnis {
                        Ok(pl) => {
                            pl.umgangen.store(e.def.umgangen, Ordering::Relaxed);
                            e.platz = Some(pl);
                            e.zustand = Ladezustand::Laeuft;
                        }
                        Err(f) => {
                            self.ereignisse.push(Ereignis::Fehler(format!("{} konnte nicht geladen werden: {f}", e.def.name)));
                            e.zustand = Ladezustand::Fehler(f);
                        }
                    }
                    neu_geladen = true;
                }
                Some(_) => {}
                None => {
                    if r.ergebnis.is_ok() {
                        self.host.entfernen(&r.id);
                    }
                }
            }
        }
        if neu_geladen {
            self.neu_bauen = true;
        }
        // gerenderte Samples
        let fertig = self.samples.einsammeln();
        if !fertig.is_empty() {
            for (k, f) in &fertig {
                if let Some(f) = f
                    && self.render_fehler_gemeldet.insert(k.clone()) {
                        self.ereignisse.push(Ereignis::Fehler(format!("Sample: {f}")));
                    }
            }
            if let Some(p) = self.letztes.take() {
                // jede Spur, die eines der fertigen Samples spielt (auch als Ersatzfassung oder
                // weil jetzt seine Länge bekannt ist)
                let inhalte: HashSet<&osynth_modell::Inhalt> = fertig.iter().map(|(k, _)| &k.inhalt).collect();
                if !self.neu_bauen {
                    for s in &p.spuren {
                        let betroffen = s.eingefroren.as_ref().is_some_and(|ef| inhalte.contains(&ef.sample.inhalt))
                            || (!s.ist_eingefroren()
                                && s.clips.iter().any(|c| match &c.inhalt {
                                    ClipInhalt::Audio(a) => inhalte.contains(&a.sample.inhalt),
                                    _ => false,
                                }));
                        if betroffen {
                            self.clips_senden(s, &p.muster);
                        }
                    }
                    // OSY-26: Samples eines Drum-Kits sind fertig geladen
                    let schl: HashSet<&RenderSchluessel> = fertig.iter().map(|(k, _)| k).collect();
                    let kits: Vec<String> = kit_schluessel(&p, self.sr).filter(|(_, k)| schl.contains(k)).map(|(id, _)| id.to_string()).collect();
                    for s in p.spuren.iter().filter(|s| kits.contains(&s.id)) {
                        self.kit_senden(s);
                    }
                }
                self.werte_setzen(&p);
                self.letztes = Some(p);
            }
        }
        // Meldungen der Plugin-Aufsicht
        for e in self.host.ereignisse() {
            if matches!(e, HostEreignis::ParameterGeaendert { wert, .. } if !wert.is_finite()) {
                continue;
            }
            self.ereignisse.push(match e {
                HostEreignis::Abgestuerzt { plugin_id, name } => Ereignis::PluginAbgestuerzt { plugin_id, name },
                HostEreignis::NeuGestartet { plugin_id, name, ms } => Ereignis::PluginNeuGestartet { plugin_id, name, ms },
                HostEreignis::ParameterGeaendert { plugin_id, param_id, wert } => {
                    Ereignis::ParameterGeaendert { plugin_id, param_id, wert }
                }
                HostEreignis::ParameterGeste { plugin_id, param_id, beginn } => Ereignis::ParameterGeste { plugin_id, param_id, beginn },
                HostEreignis::FensterGeschlossen { plugin_id } => Ereignis::PluginFensterGeschlossen { plugin_id },
                HostEreignis::Fehler { plugin_id, text } => Ereignis::Fehler(format!("Plugin {plugin_id}: {text}")),
            });
        }
        while let Ok(e) = self.asynchron.1.try_recv() {
            if let Ereignis::PluginZustand { plugin_id, zustand } = &e
                && let Some(p) = self.plugins.get_mut(plugin_id) {
                    p.zustand_bytes = Some(zustand.clone());
                    p.inhalt = Some(Inhalt::von_bytes(zustand));
                }
            self.ereignisse.push(e);
        }
        // entfernte Plugins asynchron beenden, sobald der Audio-Thread sie nicht mehr hat
        // (blockiert niemals `g.innen`, Oberfläche oder `VonKern`-Abholung durch hängende Worker)
        let host = self.host.clone();
        let plugins = &self.plugins;
        self.entfernen.retain(|(id, g)| {
            if plugins.contains_key(id) {
                return false;
            }
            if kern_gen >= *g {
                host.entfernen_asynchron(id);
                false
            } else {
                true
            }
        });
        // Latenz eines Plugins geändert (z. B. Einstellung im Plugin): Ausgleich neu bauen.
        // Explizite Vorgaben (`latenz_vorgabe`) wirken sofort; gemeldete Worker-Änderungen werden
        // nach der ersten Anpassung 150 ms gedrosselt, damit ein pendelnder Worker kein Dauer-Stumm auslöst.
        if !self.neu_bauen {
            let jetzt = Instant::now();
            let mut geaendert = Vec::new();
            for id in self.plugins.keys() {
                let neu_lat = plugin_latenz(&self.plugins, &self.latenz_vorgabe, id);
                let alt_lat = self.latenz_gebaut.get(id).copied().unwrap_or(0);
                if neu_lat != alt_lat {
                    let erlaubt = self.latenz_vorgabe.contains_key(id)
                        || self
                            .latenz_neu_um
                            .get(id)
                            .is_none_or(|t| jetzt.saturating_duration_since(*t) >= Duration::from_millis(150));
                    if erlaubt {
                        geaendert.push(id.clone());
                    }
                }
            }
            if !geaendert.is_empty() {
                for id in geaendert {
                    if !self.latenz_vorgabe.contains_key(&id) {
                        self.latenz_neu_um.insert(id, jetzt);
                    }
                }
                self.neu_bauen = true;
            }
        }
        if self.neu_bauen && self.letztes.is_some() {
            self.bauen();
        }
        // Lautheit (direkt auf den Ring-Slices ohne Zwischen-`Vec`, wenn gerade geteilt)
        if let Some((c, m)) = self.lautheit.as_mut() {
            // integriert zählt über mehrere Abspielvorgänge weiter (Stevens Entscheidung);
            // neu beginnt sie nur mit `Befehl::LautheitZuruecksetzen`
            let n = c.slots() & !1;
            if n > 0
                && let Ok(chunk) = c.read_chunk(n)
            {
                let (s1, s2) = chunk.as_slices();
                if s1.len().is_multiple_of(2) {
                    if !s1.is_empty() {
                        m.verarbeiten(s1);
                    }
                    if !s2.is_empty() {
                        m.verarbeiten(s2);
                    }
                    chunk.commit_all();
                } else {
                    let v: Vec<f32> = chunk.into_iter().collect();
                    m.verarbeiten(&v);
                }
            }
            self.lufs = (m.kurz(), m.integriert(), m.true_peak_db(), m.lra());
        }
        // fertige Aufnahmen
        if let Some(w) = &self.schreiber {
            while let Ok(r) = w.fertig.try_recv() {
                self.takes_offen = self.takes_offen.saturating_sub(1);
                self.ereignisse.push(match r {
                    Ok(f) => Ereignis::AudioAufgenommen { spur_id: f.spur_id, datei: f.datei, position: f.position },
                    Err(e) => Ereignis::Fehler(e),
                });
            }
        }
        if let Some(w) = &self.sampler_schreiber {
            while let Ok(r) = w.fertig.try_recv() {
                self.sampler_takes_offen = self.sampler_takes_offen.saturating_sub(1);
                self.ereignisse.push(match r {
                    Ok(f) => Ereignis::SamplerAufgenommen { plugin_id: f.plugin_id, datei: f.datei },
                    Err(e) => Ereignis::Fehler(e),
                });
            }
        }
        let verloren = self.anzeige.aufnahme_verloren.load(Ordering::Relaxed);
        if verloren > self.verloren_gemeldet {
            self.verloren_gemeldet = verloren;
            self.ereignisse.push(Ereignis::Fehler(format!("Aufnahme: {verloren} Samples verloren (Platte zu langsam?)")));
        }
    }

    pub fn status(&mut self) -> Status {
        self.pflegen();
        let a = &self.anzeige;
        let mut pegel = Vec::with_capacity(self.layout.kanal_ids.len());
        for id in &self.layout.kanal_ids {
            if let Some(s) = self.kanal_steuer.get(id) {
                pegel.push((id.clone(), s.abholen()));
            }
        }
        let schutz = if a.schutz.load(Ordering::Acquire) && self.schutz == Schutz::Bereit {
            Schutz::Ausgeloest { grund: "Ausgangsschutz ausgelöst".into() }
        } else {
            self.schutz.clone()
        };
        let mut plugins: Vec<(String, PluginZustand)> = self
            .plugins
            .iter()
            .map(|(id, e)| {
                let z = match &e.zustand {
                    Ladezustand::Laedt => PluginZustand::Laedt,
                    Ladezustand::Fehler(f) => PluginZustand::Fehler(f.clone()),
                    Ladezustand::Laeuft => match self.host.zustand(id) {
                        Some(InstanzZustand::Neustart) => PluginZustand::Neustart,
                        Some(InstanzZustand::Laedt) => PluginZustand::Laedt,
                        Some(InstanzZustand::Fehler(f)) => PluginZustand::Fehler(f),
                        _ => PluginZustand::Laeuft,
                    },
                };
                (id.clone(), z)
            })
            .collect();
        // eigene Geräte laufen immer
        plugins.extend(self.eigene.alle().map(|(id, _)| (id.clone(), PluginZustand::Laeuft)));
        plugins.sort_by(|a, b| a.0.cmp(&b.0));
        // Rechenzeit je Plugin, geglättet
        let block_ns = a.puffer.load(Ordering::Relaxed).max(1) as f64 / self.sr as f64 * 1e9;
        let mut plugin_cpu = Vec::new();
        for (id, e) in &self.plugins {
            let Some(pl) = &e.platz else { continue };
            let jetzt = (pl.rechenzeit_ns.load(Ordering::Relaxed) as f64 / block_ns * 100.0) as f32;
            let g = self.plugin_cpu.entry(id.clone()).or_insert(jetzt);
            *g = 0.8 * *g + 0.2 * jetzt;
            plugin_cpu.push((id.clone(), *g));
        }
        for (id, pl) in self.eigene.alle() {
            let jetzt = (pl.rechenzeit_ns.load(Ordering::Relaxed) as f64 / block_ns * 100.0) as f32;
            let g = self.plugin_cpu.entry(id.clone()).or_insert(jetzt);
            *g = 0.8 * *g + 0.2 * jetzt;
            plugin_cpu.push((id.clone(), *g));
        }
        self.plugin_cpu.retain(|id, _| self.plugins.contains_key(id) || self.eigene.hat(id));
        plugin_cpu.sort_by(|a, b| a.0.cmp(&b.0));
        let mut neben_eingaenge: Vec<(String, Vec<u32>)> = self
            .plugins
            .iter()
            .filter_map(|(id, e)| e.platz.as_ref().map(|p| (id.clone(), p.neben_eingaenge())))
            // eigene Geräte: immer ein Stereo-Neben-Eingang
            .chain(self.eigene.alle().map(|(id, _)| (id.clone(), vec![2])))
            .collect();
        neben_eingaenge.sort_by(|a, b| a.0.cmp(&b.0));
        let mut neben_ausgaenge: Vec<(String, Vec<u32>)> = self
            .plugins
            .iter()
            .filter_map(|(id, e)| e.platz.as_ref().map(|p| (id.clone(), p.neben_ausgaenge())))
            .filter(|(_, v)| !v.is_empty())
            .collect();
        neben_ausgaenge.sort_by(|a, b| a.0.cmp(&b.0));
        Status {
            verbunden: a.verbunden.load(Ordering::Relaxed),
            abtastrate: self.sr,
            puffer: a.puffer.load(Ordering::Relaxed),
            spielt: a.spielt.load(Ordering::Relaxed),
            nimmt_auf: a.nimmt_auf.load(Ordering::Relaxed),
            position: a.position.lesen(),
            cpu: a.last.mittel.lesen(),
            cpu_spitze: a.last.spitze.lesen(),
            aussetzer: a.aussetzer.load(Ordering::Relaxed),
            ueberlast: a.last.ueberlast.load(Ordering::Relaxed),
            plugin_verpasst: a.last.plugin_verpasst.load(Ordering::Relaxed),
            schutz,
            pegel,
            lufs_kurz: self.lufs.0,
            lufs_integriert: self.lufs.1,
            true_peak_db: self.lufs.2,
            plugins,
            plugin_cpu,
            kopfhoerer: self.kopfhoerer.0,
            kopfhoerer_deckel_db: self.kopfhoerer.1,
            schutz_grenze_db: self.schutz_grenze_db,
            schutz_ausloesungen: a.ausloesungen.load(Ordering::Relaxed),
            lra: self.lufs.3,
            vorhoeren: self.vorhoerer.aktuell(&self.anzeige),
            vorhoer_pos: self.vorhoerer.zustand(&self.anzeige).0,
            vorhoer_wartet: self.vorhoerer.zustand(&self.anzeige).1,
            neben_eingaenge,
            neben_ausgaenge,
            aufnahme_offen: a.nimmt_auf.load(Ordering::Relaxed)
                || self.takes_offen > 0
                || self.midi_take.is_some()
                || self.sampler_takes_offen > 0
                || self.sampler_rec.as_ref().is_some_and(|r| r.aufnahme),
        }
    }

    pub fn ereignisse(&mut self) -> Vec<Ereignis> {
        self.pflegen();
        std::mem::take(&mut self.ereignisse)
    }

    /// Höchstwerte je Plugin-Prozess seit dem letzten Aufruf (OSY-90, Messläufe).
    pub fn plugin_spitzen(&mut self) -> Vec<crate::PluginSpitze> {
        let mut v: Vec<crate::PluginSpitze> = self
            .plugins
            .iter()
            .filter_map(|(id, e)| {
                let pl = e.platz.as_ref()?;
                let (rechnen, wecken, rundlauf) = pl.spitzen_holen();
                Some(crate::PluginSpitze {
                    plugin_id: id.clone(),
                    rechnen_max_ms: rechnen as f32 / 1e6,
                    wecken_max_ms: wecken as f32 / 1e6,
                    rundlauf_max_ms: rundlauf as f32 / 1e6,
                    bloecke_ok: pl.bloecke_ok.load(Ordering::Relaxed),
                    bloecke_ohne: pl.bloecke_ohne.load(Ordering::Relaxed),
                })
            })
            .collect();
        v.sort_by(|a, b| a.plugin_id.cmp(&b.plugin_id));
        v
    }

    pub fn schutz(&self) -> &Schutz {
        &self.schutz
    }

    /// Alles geladen und gerendert, alle Nachrichten beim Kern?
    pub fn bereit(&self) -> bool {
        self.rueckstau.is_empty()
            && !self.neu_bauen
            && !self.samples.beschaeftigt()
            && !self.plugins.values().any(|e| e.zustand == Ladezustand::Laedt)
    }

    /// Fehler beim Laden (Plugins, Samples), z. B. für den Export.
    pub fn ladefehler(&self) -> Vec<String> {
        let mut v: Vec<String> = self
            .plugins
            .values()
            .filter_map(|e| match &e.zustand {
                Ladezustand::Fehler(f) => Some(format!("{}: {f}", e.def.name)),
                _ => None,
            })
            .collect();
        v.extend(self.samples.fehler.values().cloned());
        v
    }

    /// Warten, bis alles geladen ist (Export, Tests). `pflegen` läuft dabei weiter.
    pub fn warten(&mut self, max: Duration) -> Result<(), String> {
        let t0 = Instant::now();
        loop {
            self.pflegen();
            if self.bereit() {
                return Ok(());
            }
            if t0.elapsed() > max {
                return Err("Zeitüberschreitung beim Laden von Plugins oder Samples".into());
            }
            std::thread::sleep(Duration::from_micros(250));
        }
    }

    fn aufnahme_latenz_senden(&mut self) {
        let (ein, aus, midi) = self.geraet_latenz;
        let audio = ein as i64 + aus as i64 + self.aufnahme_korrektur;
        let midi = midi as i64 + aus as i64;
        self.senden(ZuKern::AufnahmeLatenz { audio, midi });
    }

    /// Latenz des Audio-Geräts (von JACK: Eingang, Ausgang, MIDI-Eingang in Samples).
    /// Die Aufnahme wird um Eingang + Ausgang (+ Korrektur) früher gelegt, damit sie auf dem
    /// Raster liegt; MIDI um MIDI-Eingang + Ausgang.
    pub fn geraet_latenz_setzen(&mut self, ein: u32, aus: u32, midi: u32) {
        if self.geraet_latenz != (ein, aus, midi) {
            self.geraet_latenz = (ein, aus, midi);
            self.aufnahme_latenz_senden();
        }
    }

    /// Zustand einer alten Steuerung übernehmen (Neu-Verbinden, andere Abtastrate): Projekt,
    /// Einstellungen, Auswahl, Transport. Plugins laden neu, Samples rendern neu.
    pub fn uebernehmen(&mut self, alt: &mut Steuerung, quelle: &dyn SampleQuelle) {
        self.aufnahme_ordner = alt.aufnahme_ordner.clone();
        self.aufnahme_korrektur = alt.aufnahme_korrektur;
        self.latenz_vorgabe = alt.latenz_vorgabe.clone();
        let (an, deckel_db) = alt.kopfhoerer;
        self.befehl(Befehl::KopfhoererModus { an, deckel_db });
        self.befehl(Befehl::SchutzGrenze(alt.schutz_grenze_db));
        self.befehl(Befehl::AutoMithoeren(alt.auto_mithoeren));
        self.ausgewaehlt = alt.ausgewaehlt.clone();
        self.aufnahme_latenz_senden();
        // eigene Geräte behalten ihren geteilten Zustand (die Oberfläche hält ihn fest)
        self.eigene.uebernehmen(&alt.eigene);
        // OSY-51: Plugins starten mit ihrem zuletzt gesicherten Zustand (die Aufsicht sichert
        // jede Sekunde), nicht mit dem aus dem Projekt; der ist nur so neu wie das letzte Sichern.
        for (id, e) in &alt.plugins {
            if let Some(z) = alt.host.gesicherter_zustand(id).or_else(|| e.zustand_bytes.clone()) {
                self.zustand_vorrang.insert(id.clone(), z);
            }
        }
        if let Some(p) = alt.letztes.clone() {
            self.projekt(&p, quelle);
        }
        self.zustand_vorrang.clear();
        let pos = alt.anzeige.position.lesen();
        self.befehl(Befehl::Springen(pos.max(0.0)));
        if alt.anzeige.spielt.load(Ordering::Relaxed) {
            self.befehl(Befehl::Abspielen);
        }
    }

    /// Latenz eines Plugins vorgeben (Tests, Diagnose). `None` = wieder die gemeldete.
    pub fn latenz_vorgeben(&mut self, plugin_id: &str, samples: Option<usize>) {
        match samples {
            Some(s) => self.latenz_vorgabe.insert(plugin_id.to_string(), s),
            None => self.latenz_vorgabe.remove(plugin_id),
        };
        self.pflegen();
    }

    /// Zuletzt gesicherte Zustände der laufenden Plugins, ohne die Prozesse zu fragen (die
    /// Aufsicht sichert jede Sekunde). Für das Beenden, wenn keine Zeit zum Abfragen bleibt.
    pub fn gesicherte_zustaende(&self) -> Vec<(String, Vec<u8>)> {
        self.plugins
            .iter()
            .filter(|(_, e)| e.zustand == Ladezustand::Laeuft)
            .filter_map(|(id, _)| self.host.gesicherter_zustand(id).map(|z| (id.clone(), z)))
            .collect()
    }

    /// Geteilter Zustand eines eigenen Geräts (OSY-29); `None`: kein eigenes Gerät mit dieser
    /// ID im zuletzt abgeglichenen Projekt.
    pub fn eigenes_geraet(&self, plugin_id: &str) -> Option<Arc<osynth_geraete::Geteilt>> {
        self.eigene.platz(plugin_id).map(|pl| pl.geteilt.clone())
    }

    /// Parameter eines eigenen Geräts mit den Werten aus dem zuletzt abgeglichenen Projekt;
    /// `None`: kein eigenes Gerät mit dieser ID.
    pub fn eigen_parameter(&self, plugin_id: &str) -> Option<Vec<osynth_plugin_host::ParamInfo>> {
        let p = self.letztes.as_ref()?;
        let (_, g) = p.plugins().find(|(_, g)| g.id == plugin_id)?;
        g.eigen.as_ref().map(crate::eigen::parameter_infos)
    }

    /// Generation des Graphen, den der Audio-Thread gerade rechnet (wächst mit jedem Neuaufbau).
    pub fn kern_generation(&self) -> u64 {
        self.anzeige.generation.load(Ordering::Acquire)
    }

    /// Plugin-Platz einer Instanz (für Tests und Diagnose).
    #[allow(dead_code)]
    pub fn platz(&self, plugin_id: &str) -> Option<Arc<PluginPlatz>> {
        self.plugins.get(plugin_id).and_then(|e| e.platz.clone())
    }
}

impl Drop for Steuerung {
    fn drop(&mut self) {
        for id in self.plugins.keys() {
            self.host.entfernen(id);
        }
        for (id, _) in &self.entfernen {
            self.host.entfernen(id);
        }
    }
}
