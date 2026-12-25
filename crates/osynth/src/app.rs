//! Das Programm: Sitzung, Engine, Aufbau des Fensters nach Version F, Tastenkürzel,
//! Aktionen, Dateidialoge, Drag & Drop, Undo, Meldungen.
use crate::aktion::Aktion;
use crate::arrangement::{ArrDaten, Arrangement};
use crate::audioeditor::AudioEditor;
use crate::bearbeiten as b;
use crate::dnd::DndEreignis;
use crate::export::ExportDialog;
use crate::kopf::{Kopf, KopfDaten};
use crate::leiste::{LISTE_B, Leiste};
use crate::malen::{self, GrpArt, Segment};
use crate::pianoroll::{Pianoroll, RollDaten};
use crate::raster;
use crate::sitzung::Sitzung;
use crate::tasten::{self, Taste};
use crate::theme;
use crate::verlauf::Verlauf;
use crate::wellenform::Wellenformen;
use crate::zustand::{Auswahl, UntenReiter};
use eframe::egui::{self, Align2, CornerRadius, CursorIcon, Id, Pos2, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use osynth_engine::{Befehl, Engine, Ereignis, Konfig, PluginZustand, Schutz, Status};
use osynth_modell::{AudioClip, ClipInhalt, MidiClip, Projekt, SpurArt};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

// OSY-26: Step-Sequencer (Aktionen, Ablegen von außen)
mod steps_app;
// OSY-27: Drummer und Werks-Kits
mod drummer_app;
// OSY-99: OSYNTH Sampler (Import, Analyse, Recorder, MIDI-Muster)
mod sampler_app;

/// Womit das Programm startet.
pub enum Start {
    /// letzte Sitzung oder neues Projekt
    Normal,
    /// Demo wie Version F, optional mit einer Vorschau-Ansicht für Screenshots
    /// ("editor", "audio", "geraete", "export", "schutz", "versionen", "projekt", "samples")
    Demo(Option<String>),
    /// Leistungsprobe: so viele Spuren und Clips je Spur
    Gross(usize, usize),
    /// Vorführung (Video): neues leeres Projekt in `ordner`, Engine ohne Audio-Gerät,
    /// Master-Ausgang wird nach `mitschnitt` geschrieben. Nie hörbar. Gibt es `ordner` schon,
    /// wird das Projekt dort geöffnet wie beim Programmstart (Tests: beenden, neu starten).
    Vorfuehrung { ordner: PathBuf, mitschnitt: PathBuf },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Bereich {
    Arrangement,
    Unten,
    Leiste,
}

enum Dialog {
    Audio { pfade: Vec<PathBuf>, spur: Option<usize>, position: f64 },
    SamplerAudio { plugin_id: String, pfad: PathBuf, art: osynth_modell::ImportArt },
    Oeffnen(PathBuf),
    Neu(PathBuf),
}

struct Meldung {
    text: String,
    fehler: bool,
    seit: Instant,
}

pub struct App {
    sitzung: Sitzung,
    engine: Option<Engine>,
    engine_fehler: Option<String>,
    konfig: Konfig,
    status: Status,
    verlauf: Verlauf,
    auswahl: Auswahl,
    reiter: UntenReiter,
    /// Höhe des unteren Bereichs je Reiter (Mixer, Geräte, Editor) als Anteil an der
    /// Höhe unter der Kopfzeile (Stevens Entscheidung 30.11.: richtet sich nach dem Fenster,
    /// Ziehen ändert den Anteil)
    unten_anteil: [f32; 3],
    unten_zu: bool,
    fokus: Bereich,
    kopf: Kopf,
    leiste: Leiste,
    arr: Arrangement,
    roll: Pianoroll,
    audio: AudioEditor,
    /// Step-Sequencer für Muster-Clips im Reiter „Editor“ (OSY-26)
    steps: crate::steps::StepEditor,
    /// Drummer neben dem Step-Sequencer (OSY-27)
    drummer: crate::drummer::DrummerEditor,
    wellen: Wellenformen,
    export: ExportDialog,
    meldungen: Vec<Meldung>,
    dialog_tx: Sender<Dialog>,
    dialog_rx: Receiver<Dialog>,
    dnd_rx: Option<Receiver<DndEreignis>>,
    dnd_pos: Option<Pos2>,
    zuletzt: Vec<PathBuf>,
    schutz_zaehler: u32,
    titel: String,
    demo: bool,
    messen: Option<(Instant, u32, f32)>,
    /// Vorschau-Ansicht (nur Demo): Ausgangsschutz ausgelöst zeigen
    vorschau_schutz: bool,
    /// Sichern wartet auf Plugin-Zustände: (Name, noch offene Plugin-IDs, seit)
    sichern_wartet: Option<(Option<String>, Vec<String>, Instant)>,
    /// zuletzt an die Engine gemeldete ausgewählte Spur
    gemeldete_spur: Option<Option<String>>,
    /// Nachfrage nach dem ersten Import: (Tempo, Dateiname)
    tempo_frage: Option<(f64, String)>,
    /// Laufende Aufnahme: Anfang in Schlägen (für den wachsenden roter Clip)
    aufnahme_start: Option<f64>,
    /// Clips, die die letzte Aufnahme angelegt hat (Cycle: ältere Durchgänge stumm)
    aufnahme_lauf: Vec<String>,
    /// Projekt ließ sich nicht öffnen (z. B. gesperrt): Ordner, Grund
    oeffnen_fehler: Option<(PathBuf, String)>,
    autosicherung_fehler: bool,
    /// Projektzeit (OSY-107): In diesem Bild meldete ein fremdes Plugin-Fenster eine Bedienung
    zeit_plugin_bedient: bool,
    /// Startmarker in Schlägen: Hier beginnt Play, hierhin kehrt Stop zurück (nicht im Projekt
    /// gespeichert, wie Logics Playhead-Position)
    startmarker: f64,
    /// Spur duplizieren wartet auf die aktuellen Plugin-Zustände (OSY-9)
    duplizieren_wartet: Option<crate::spuren::DuplizierenWartet>,
    /// Spur löschen wartet auf die aktuellen Plugin-Zustände (OSY-53)
    loeschen_wartet: Option<crate::spuren::LoeschenWartet>,
    /// Projektwechsel wartet auf die aktuellen Plugin-Zustände des alten Projekts, damit ein
    /// Preset-Wechsel ohne Strg+S nicht verloren geht: neue Sitzung, Ordner, offene IDs, seit
    wechsel_wartet: Option<(Sitzung, Option<PathBuf>, Vec<String>, Instant)>,
    /// Beenden läuft (OSY-18): seit wann, noch offene Plugin-IDs
    beenden: Option<(Instant, Vec<String>)>,
    /// Autosicherung wartet auf die aktuellen Plugin-Zustände (OSY-51)
    autosichern_wartet: Option<crate::plugin_zustaende::Warten<()>>,
    export_wartet: Option<crate::plugin_zustaende::Warten<()>>,
    /// OSY-41: Preset/Kette sichern wartet auf frische Zustände laufender Fremd-Plugins
    preset_wartet: Option<crate::plugin_zustaende::Warten<crate::presets::PresetAktion>>,
    /// OSY-96: Alt+Ziehen eines laufenden Fremd-Plugins wartet auf dessen aktuellen Zustand
    insert_kopie_wartet: Vec<crate::plugin_zustaende::Warten<crate::mixer::InsertKopieAuftrag>>,
    /// OSY-120: Entfernen/Ersetzen eines laufenden Fremd-Plugins holt erst seinen Zustand fürs Undo
    insert_entfernen_wartet: Vec<crate::plugin_zustaende::Warten<crate::mixer::InsertEntfernenAuftrag>>,
    /// OSY-119: Inspektor-Spalte links (zwei Kanalzüge: gewählte Spur + Ziel/Send)
    inspektor: crate::inspektor::Inspektor,
    /// Wiederherstellen einer Version wartet auf die aktuellen Plugin-Zustände, damit der
    /// Stand davor vollständig als Version bleibt (OSY-51)
    wiederherstellen_wartet: Option<crate::plugin_zustaende::Warten<u32>>,
    /// Beenden wartet darauf, dass Wiedergabe und Aufnahme stehen (OSY-77): seit wann
    beenden_stoppt: Option<Instant>,
    /// Projektwechsel wartet darauf, dass Wiedergabe und Aufnahme stehen (OSY-77): neue Sitzung,
    /// Ordner, seit wann
    wechsel_stoppt: Option<(Sitzung, Option<PathBuf>, Instant)>,
    /// Gesichert, das Fenster darf zu
    beenden_frei: bool,
    /// Sichern beim Beenden schlug fehl: das nächste Schließen beendet ohne Sichern
    beenden_fehlgeschlagen: bool,
    /// Programmeinstellungen (OSY-16, `einstellungen.rs`)
    einst: crate::einstellungen::Einstellungen,
    /// Datei der Einstellungen; `None` = nur im Speicher (Demo, Vorführung, Tests ohne
    /// `OSYNTH_EINSTELLUNGEN`)
    einst_datei: Option<PathBuf>,
    /// geändert, noch nicht geschrieben (seit wann)
    einst_offen: Option<Instant>,
    /// Kopfhörer und Puffer aus den Einstellungen schon an Oberfläche und Engine gegeben
    einst_angewandt: bool,
    einst_dialog: crate::einstellungen_dialog::Dialog,
    /// Leistungsprofil des Systems darf gehalten werden: nur beim normalen Programmstart, nie in
    /// Demo, Vorführung oder Tests (OSY-90)
    leistungsprofil_erlaubt: bool,
    /// gehaltenes Leistungsprofil (`leistungsprofil.rs`), solange die Einstellung an ist
    leistungsprofil: Option<crate::leistungsprofil::Halter>,
    /// Übersicht aller Tastenkürzel als Overlay (OSY-93)
    kuerzel_overlay: crate::kuerzel_overlay::KuerzelOverlay,
    /// Werkzeuge (OSY-54): Wiedergabe eines Marquee-Bereichs stoppt hier; Solo-Werkzeug läuft
    werkzeug_lauf: crate::arrangement::werkzeuge::Lauf,
    /// Automation (OSY-21): Anzeigewerte der Regler, Aufzeichnung (Touch, Latch, Write)
    automation: crate::automation::Zustand,
    /// Engine-Wecker auf den echten `egui::Context` gebunden (echter 0-Hz-Idle)
    wecker_gebunden: bool,
    /// Letzte `Verlauf::stand_gen`, die unverändert an die Engine geschickt wurde
    engine_gesendet_gen: Option<u64>,
    /// Cache für `sitzung.ungespeichert()` je `(basis_gen, stand_gen)`
    ungespeichert_gen: Option<(u64, u64)>,
    ungespeichert_wert: bool,
    /// Cache für `sitzung.platte_abweichend()` je `(platte_gen, stand_gen)`
    platte_gen_cache: Option<(u64, u64)>,
    platte_abweichend_wert: bool,
    /// Zähler für laufende Bearbeitungen (invalidiert MIDI-Vorschau-Cache sofort bei Eingaben)
    modell_edit_gen: u64,
}

/// Unterordner im Projekt, in den die Engine aufnimmt.
pub const AUFNAHMEN: &str = "Aufnahmen";

/// Aufgenommene Noten und Regler (CC, Pitchbend, Aftertouch; OSY-24) als neuen MIDI-Clip auf
/// die Spur legen. Länge auf ganze Takte ab dem Taktanfang der ersten Note (Logic); auch eine
/// Aufnahme nur mit Reglern ergibt einen Clip. `lauf` = Clips derselben Aufnahme (Cycle).
pub fn midi_aufnahme_uebernehmen(p: &mut Projekt, spur_id: &str, noten: Vec<osynth_modell::Note>, regler: Vec<osynth_modell::ReglerSpur>, position: f64, lauf: &mut Vec<String>) {
    let zk = p.zeitkarte();
    let Some(s) = p.spur_mut(spur_id) else { return };
    let ende = noten.iter().map(|n| n.start + n.laenge).chain(regler.iter().flat_map(|r| r.punkte.iter().map(|p| p.zeit))).fold(0.0, f64::max);
    let clip = osynth_modell::Clip {
        id: osynth_modell::neue_id("clip"),
        name: b::aufnahme_name(s),
        position,
        // Länge auf ganze Takte ab dem Taktanfang der ersten Note (Logic), entlang der Taktartwechsel
        laenge: raster::takt_aufrunden(position + ende, &zk).max(raster::takt_vor(position, &zk)) - position,
        farbe: None,
        stumm: false,
        inhalt: ClipInhalt::Midi(MidiClip { noten, regler, ..Default::default() }),
        schleife: None,
    };
    let id = b::aufnahme_einhaengen(s, clip, lauf);
    lauf.push(id);
}

/// Aufgenommene Datei ins Projekt übernehmen (die Sitzung kopiert sie nach Inhalt), Clip
/// „<Spur>“, weitere „<Spur> (01)“ … an `position`; ältere Durchgänge derselben Aufnahme (`lauf`) darunter
/// werden stumm. Liegt die Rohdatei im Aufnahmeordner des Projekts, wird sie danach
/// gelöscht (der Inhalt steht im Projektspeicher).
pub fn aufnahme_uebernehmen(s: &mut Sitzung, spur_id: &str, datei: &Path, position: f64, lauf: &mut Vec<String>) -> Result<(), String> {
    let info = s.sample_importieren(datei)?;
    // Aufgenommen im Tempo der Karte an dieser Stelle: Bleibt es über die Aufnahme gleich, folgt
    // der Clip späteren Tempoänderungen. Wechselt das Tempo mittendrin, gibt es kein einzelnes
    // Originaltempo; dann läuft der Clip in Echtzeit (OSY-23).
    // W3e: Mit Varispeed „Nur Geschwindigkeit“ oder „Band und MIDI“ lief die Aufnahme im schnelleren
    // Tempo (im Modus „Band“ rechnet die Bandmaschine den Eingang bereits intern um).
    let v = s.projekt.varispeed;
    let schneller = if v.wirksam()
        && matches!(v.modus, osynth_modell::VarispeedModus::NurGeschwindigkeit | osynth_modell::VarispeedModus::BandUndMidi)
    {
        v.faktor()
    } else {
        1.0
    };
    let zk = s.projekt.zeitkarte().skaliert(schneller);
    let ende = zk.schlag(zk.sekunde(position) + info.dauer_s);
    let fest = zk.tempo_im_bereich(position, ende);
    let tempo = fest.unwrap_or_else(|| zk.tempo_bei(position.max(0.0)));
    let spur = s.projekt.spur_mut(spur_id).ok_or("Spur gibt es nicht mehr")?;
    let mut a = AudioClip::neu(info.sample.clone());
    a.quell_tempo = fest;
    a.folgt_tempo = fest.is_some();
    let clip = osynth_modell::Clip {
        id: osynth_modell::neue_id("clip"),
        name: b::aufnahme_name(spur),
        position,
        laenge: if fest.is_some() { info.dauer_s * tempo / 60.0 } else { ende - position }.max(b::MIN_CLIP),
        farbe: None,
        stumm: false,
        inhalt: ClipInhalt::Audio(a),
        schleife: None,
    };
    let id = b::aufnahme_einhaengen(spur, clip, lauf);
    lauf.push(id);
    if datei.starts_with(s.ordner().join(AUFNAHMEN)) {
        let _ = std::fs::remove_file(datei);
    }
    Ok(())
}

fn demo_ordner() -> PathBuf {
    // Überschreibbar, damit mehrere Testläufe nebeneinander (eigene Worktrees) sich nicht
    // denselben Ordner und dessen Sperre teilen.
    if let Some(o) = std::env::var_os("OSYNTH_DEMO_ORDNER") {
        return PathBuf::from(o);
    }
    std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("osynth-demo")
}

impl App {
    pub fn neu(cc: &eframe::CreationContext, start: Start) -> App {
        use raw_window_handle::HasDisplayHandle;
        let display = cc.display_handle().ok().map(|h| h.as_raw());
        App::aufbauen(&cc.egui_ctx, display, start)
    }

    /// Für Vorführung und Tests: Teile der Oberfläche und des Zustands lesen.
    /// Automation (OSY-21): Aufzeichnung und gehaltene Ziele (für Tests).
    pub fn automation(&self) -> &crate::automation::Zustand {
        &self.automation
    }

    /// Arrangement zum Einstellen (Bilder, Tests).
    pub fn arrangement_mut(&mut self) -> &mut Arrangement {
        &mut self.arr
    }

    pub fn arrangement(&self) -> &Arrangement {
        &self.arr
    }
    /// Audio-Editor im Reiter „Editor“ (für Vorschaubilder, OSY-55)
    pub fn audio_editor(&self) -> &AudioEditor {
        &self.audio
    }
    pub fn pianoroll(&self) -> &Pianoroll {
        &self.roll
    }
    pub fn projekt(&self) -> &Projekt {
        &self.sitzung.projekt
    }
    pub fn sitzung(&self) -> &Sitzung {
        &self.sitzung
    }
    /// Für Vorschauen (Beispiel `ansicht`): Projekt und Samples direkt einrichten.
    pub fn sitzung_mut(&mut self) -> &mut Sitzung {
        self.modell_edit_gen = self.modell_edit_gen.wrapping_add(1);
        &mut self.sitzung
    }
    pub fn engine(&self) -> Option<&Engine> {
        self.engine.as_ref()
    }
    pub fn status(&self) -> &Status {
        &self.status
    }
    pub fn auswahl(&self) -> &Auswahl {
        &self.auswahl
    }
    pub fn unten_reiter(&self) -> UntenReiter {
        self.reiter
    }
    pub fn unten_offen(&self) -> bool {
        !self.unten_zu
    }
    /// Für Tests und Bilder: Projekt, Auswahl und unteren Reiter direkt einstellen
    /// (wie eine Folge von Bedienschritten; geht durch den normalen Abgleich mit der Engine).
    pub fn einstellen(&mut self, f: impl FnOnce(&mut Projekt, &mut Auswahl, &mut UntenReiter)) {
        self.modell_edit_gen = self.modell_edit_gen.wrapping_add(1);
        f(&mut self.sitzung.projekt, &mut self.auswahl, &mut self.reiter);
    }
    /// Audiodateien importieren wie nach dem Dateidialog (ganz am Ende, neue Spur).
    pub fn importieren(&self, pfade: Vec<PathBuf>) {
        let _ = self.dialog_tx.send(Dialog::Audio { pfade, spur: None, position: 0.0 });
    }

    /// Wie [`App::neu`], ohne eframe: `display` nur für Drag & Drop unter Wayland.
    pub fn aufbauen(ctx: &egui::Context, display: Option<raw_window_handle::RawDisplayHandle>, start: Start) -> App {
        theme::einrichten(ctx);
        crate::beenden::kontext_setzen(ctx);
        let zuletzt = crate::sitzung::zuletzt();
        let mut meldungen = Vec::new();
        let mut demo = false;
        let mut oeffnen_fehler: Option<(PathBuf, String)> = None;
        let start_art = match &start {
            Start::Normal => 0,
            Start::Demo(_) => 1,
            Start::Gross(..) => 2,
            Start::Vorfuehrung { .. } => 3,
        };
        let mitschnitt = match &start {
            Start::Vorfuehrung { mitschnitt, .. } => Some(mitschnitt.clone()),
            _ => None,
        };
        let vorschau = match &start {
            Start::Demo(v) => v.clone(),
            _ => None,
        };
        let mut sitzung = match start {
            Start::Demo(_) => {
                demo = true;
                crate::demo::sitzung(&demo_ordner()).unwrap_or_else(|e| {
                    meldungen.push(Meldung { text: format!("Demo: {e}"), fehler: true, seit: Instant::now() });
                    Sitzung::neu(&demo_ordner(), "Demo").expect("Sitzung")
                })
            }
            Start::Gross(n, c) => {
                // Demo vervielfacht: n Spuren mit je c Clips (Audio und MIDI gemischt)
                demo = true;
                let mut si = crate::demo::sitzung(&demo_ordner()).expect("Demo");
                si.projekt = crate::demo::vervielfachen(&si.projekt, n, c);
                si
            }
            Start::Vorfuehrung { ordner, .. } if ordner.exists() => Sitzung::oeffnen(&ordner).expect("Vorführung: Projekt öffnen"),
            Start::Vorfuehrung { ordner, .. } => {
                let mut s = Sitzung::neu(&ordner, "Vorführung").expect("Vorführung: Projekt anlegen");
                s.projekt.tempo = 100.0;
                s
            }
            Start::Normal => {
                // letzte Sitzung; ist sie gesperrt oder kaputt, sagen wir es und legen neu an
                let letzte = zuletzt.first().map(|z| (z.clone(), Sitzung::oeffnen(z)));
                match letzte {
                    Some((_, Ok(s))) => s,
                    andere => {
                        if let Some((z, Err(e))) = andere {
                            oeffnen_fehler = Some((z, e));
                        }
                        let o = crate::sitzung::neuer_projektordner("Unbenannt");
                        let s = Sitzung::neu(&o, "Unbenannt").unwrap_or_else(|e| {
                            meldungen.push(Meldung { text: e, fehler: true, seit: Instant::now() });
                            Sitzung::neu(&crate::sitzung::neuer_projektordner_in(&std::env::temp_dir(), "OSYNTH Unbenannt"), "Unbenannt").expect("Sitzung")
                        });
                        let _ = crate::sitzung::zuletzt_merken(s.ordner());
                        s
                    }
                }
            }
        };
        for h in sitzung.hinweise_abholen() {
            meldungen.push(Meldung { text: h, fehler: true, seit: Instant::now() });
        }
        // Programmeinstellungen (OSY-16): Demo, Vorführung und Tests schreiben sie nie nach
        // ~/.config, nur wenn OSYNTH_EINSTELLUNGEN einen Pfad vorgibt
        let einst_datei = (start_art == 0 || crate::einstellungen::pfad_vorgegeben()).then(crate::einstellungen::pfad);
        let (einst, einst_fehler) = match &einst_datei {
            Some(p) => crate::einstellungen::laden(p),
            None => (crate::einstellungen::Einstellungen::default(), None),
        };
        if let Some(f) = einst_fehler {
            meldungen.push(Meldung { text: f, fehler: true, seit: Instant::now() });
        }
        crate::kuerzel::anwenden(&einst.kuerzel);
        theme::thema_setzen(ctx, einst.thema);
        let basis = Konfig {
            kopfhoerer: einst.kopfhoerer,
            kopfhoerer_deckel_db: einst.kopfhoerer().deckel_db,
            schutz_grenze_db: einst.schutz_grenze_db(),
            verkabelung: einst.verkabelung(),
            ..Konfig::default()
        };
        // Demo: Ohren schützen – nicht verbinden, leise
        let konfig = if demo {
            Konfig { verbinden: false, ausgang_db: -30.0, ..basis }
        } else if mitschnitt.is_some() {
            Konfig { verbinden: false, mitschnitt: mitschnitt.clone(), ..basis }
        } else {
            basis
        };
        // Demo und Vorschauen nie hörbar: ohne Audio-Gerät. Sonst JACK; geht das nicht,
        // läuft das Programm ohne Ton weiter (und meldet es).
        let (engine, engine_fehler) = if demo || mitschnitt.is_some() {
            (Some(Engine::ohne_audio(konfig.clone(), sitzung.sample_quelle())), None)
        } else {
            match Engine::starten(konfig.clone(), sitzung.sample_quelle()) {
                Ok(e) => (Some(e), None),
                Err(e) => (Some(Engine::ohne_audio_bis_jack(konfig.clone(), sitzung.sample_quelle())), Some(e)),
            }
        };
        // Drag & Drop unter Wayland
        use raw_window_handle::RawDisplayHandle;
        let dnd_rx = match display {
            // SAFETY: der wl_display gehört eframe/winit und lebt so lange wie das Fenster
            Some(RawDisplayHandle::Wayland(w)) => match unsafe { crate::dnd::starten(w.display.as_ptr(), ctx.clone()) } {
                Ok(rx) => Some(rx),
                Err(e) => {
                    eprintln!("osynth: Drag & Drop nicht verfügbar: {e}");
                    None
                }
            },
            _ => None,
        };
        let (dialog_tx, dialog_rx) = channel();
        let verlauf = Verlauf::neu(&sitzung.projekt);
        let mut auswahl = Auswahl::default();
        if demo {
            // wie in F: Bass gewählt, „Bass Drop“ ausgewählt, Playhead bei 17 3 2 120
            if let Some(s) = sitzung.projekt.spuren.iter().find(|s| s.name == "Bass") {
                auswahl.spur = Some(s.id.clone());
                if let Some(c) = s.clips.get(1) {
                    auswahl.clips.push(c.id.clone());
                }
            }
        }
        let app = App {
            sitzung,
            engine,
            engine_fehler,
            konfig,
            status: Status::default(),
            verlauf,
            auswahl,
            reiter: UntenReiter::Mixer,
            unten_anteil: theme::UNTEN_ANTEIL,
            unten_zu: false,
            fokus: Bereich::Arrangement,
            kopf: Kopf::default(),
            leiste: Leiste::default(),
            arr: Arrangement::default(),
            roll: Pianoroll::default(),
            audio: AudioEditor::default(),
            steps: Default::default(),
            drummer: Default::default(),
            wellen: Wellenformen::default(),
            export: ExportDialog::default(),
            meldungen,
            dialog_tx,
            dialog_rx,
            dnd_rx,
            dnd_pos: None,
            zuletzt,
            schutz_zaehler: 0,
            titel: String::new(),
            demo,
            messen: std::env::var_os("OSYNTH_FPS").map(|_| (Instant::now(), 0, 0.0)),
            vorschau_schutz: false,
            sichern_wartet: None,
            gemeldete_spur: None,
            tempo_frage: None,
            aufnahme_start: None,
            aufnahme_lauf: Vec::new(),
            oeffnen_fehler,
            autosicherung_fehler: false,
            zeit_plugin_bedient: false,
            startmarker: 0.0,
            duplizieren_wartet: None,
            loeschen_wartet: None,
            wechsel_wartet: None,
            beenden: None,
            autosichern_wartet: None,
            export_wartet: None,
            preset_wartet: None,
            insert_kopie_wartet: Vec::new(),
            insert_entfernen_wartet: Vec::new(),
            inspektor: crate::inspektor::Inspektor::default(),
            wiederherstellen_wartet: None,
            beenden_stoppt: None,
            wechsel_stoppt: None,
            beenden_frei: false,
            beenden_fehlgeschlagen: false,
            einst,
            einst_datei,
            leistungsprofil_erlaubt: start_art == 0,
            leistungsprofil: None,
            einst_offen: None,
            einst_angewandt: false,
            einst_dialog: Default::default(),
            kuerzel_overlay: Default::default(),
            werkzeug_lauf: Default::default(),
            automation: Default::default(),
            wecker_gebunden: false,
            engine_gesendet_gen: None,
            ungespeichert_gen: None,
            ungespeichert_wert: false,
            platte_gen_cache: None,
            platte_abweichend_wert: false,
            modell_edit_gen: 0,
        };
        let mut app = app;
        // af-60: gemerkte Werkzeuge (Linksklick, Strg+Klick) aus den Programmeinstellungen
        app.arr.werkzeug = app.einst.werkzeug_links();
        app.arr.werkzeug_strg = app.einst.werkzeug_strg();
        app.engine_einstellen();
        app.bibliothek_starten(start_art == 0);
        app.zuletzt = crate::sitzung::zuletzt();
        app.vorschau(vorschau.as_deref());
        if matches!(start_art, 2) && let Some(e) = &app.engine {
            e.projekt(&app.sitzung.projekt);
            e.befehl(Befehl::Abspielen);
        }
        if demo && let Some(e) = &app.engine {
            let pos = crate::raster::aus_takt_position(crate::raster::TaktPosition { takt: 17, schlag: 3, teil: 2, tick: 120 }, app.sitzung.projekt.taktart);
            e.projekt(&app.sitzung.projekt);
            e.befehl(Befehl::Springen(pos));
        }
        if demo {
            app.startmarker = crate::raster::aus_takt_position(crate::raster::TaktPosition { takt: 17, schlag: 3, teil: 2, tick: 120 }, app.sitzung.projekt.taktart);
        }
        app
    }

    /// Vorschau-Ansichten für Screenshots (`osynth --demo editor` …).
    fn vorschau(&mut self, v: Option<&str>) {
        let p = &self.sitzung.projekt;
        let clip = |spur: &str, i: usize| p.spuren.iter().find(|s| s.name == spur).and_then(|s| s.clips.get(i)).map(|c| c.id.clone());
        match v {
            Some("editor") => {
                if let Some(id) = clip("Bass", 1) {
                    self.aktion(Aktion::EditorOeffnen(id), &egui::Context::default());
                    self.roll.auswahl = vec![2, 3, 4];
                }
            }
            Some("audio") => {
                if let Some(id) = clip("Vocal Chop", 0) {
                    let s = self.sitzung.projekt.spuren.iter().find(|s| s.name == "Vocal Chop").map(|s| s.id.clone());
                    self.aktion(Aktion::EditorOeffnen(id), &egui::Context::default());
                    self.auswahl.spur = s;
                }
            }
            Some("geraete") => self.reiter = UntenReiter::Geraete,
            Some("export") => self.export.oeffnen(&self.sitzung.projekt, self.sitzung.ordner()),
            Some("schutz") => self.vorschau_schutz = true,
            // UI-Feinschliff K2: Zustände der Dialoge und Meldungen, die sonst nur über einen
            // echten Export, einen Absturz oder ein gesperrtes Projekt zu sehen sind
            Some(v @ ("export-laeuft" | "export-fertig" | "export-stems-fertig" | "export-fehler")) => {
                use osynth_engine::ExportStand;
                self.export.oeffnen(&self.sitzung.projekt, self.sitzung.ordner());
                let ziel = PathBuf::from("~/Musik/OSYNTH/Nachtfahrt/Bounces");
                self.export.stand_vorgeben(match v {
                    "export-laeuft" => ExportStand::Laeuft(0.42),
                    "export-fertig" => ExportStand::Fertig { datei: ziel.join("Nachtfahrt.wav"), spitze_db: -0.3 },
                    "export-stems-fertig" => ExportStand::FertigMehrere { ordner: ziel.join("Nachtfahrt Stems"), dateien: (0..12).map(|i| (ziel.join(format!("{i}.wav")), -3.0)).collect() },
                    _ => ExportStand::Fehler("Zieldatei ~/Musik/OSYNTH/Nachtfahrt/Bounces/Nachtfahrt.wav lässt sich nicht schreiben: Keine Berechtigung (os error 13)".into()),
                });
            }
            Some("tempo-frage") => self.tempo_frage = Some((128.0, "Drums 128bpm.wav".into())),
            Some("oeffnen-gesperrt") => {
                self.oeffnen_fehler = Some((
                    PathBuf::from("~/Musik/OSYNTH/Nachtfahrt"),
                    "Das Projekt ist gerade in „OSYNTH“ geöffnet (Prozess 48211, seit heute 21:14) – dort speichern oder das Programm schließen".into(),
                ));
            }
            Some("oeffnen-fehler") => {
                self.oeffnen_fehler = Some((PathBuf::from("~/Musik/OSYNTH/Alte Skizze"), "projekt.json ist beschädigt (Zeile 212: unerwartetes Dateiende) und es gibt keine gesicherte Version".into()));
            }
            Some("meldungen") => {
                self.melden("v15 gesichert", false);
                self.melden("Serum 2 ist abgestürzt und startet neu. Die Spur spielt ohne das Plugin weiter.", true);
                self.melden("Serum 2 läuft wieder (412 ms)", false);
                self.melden("Import: Lange Aufnahme vom Proberaum 2026-11-28 (zweiter Versuch).flac lässt sich nicht lesen: unbekanntes Format", true);
            }
            Some("versionen") => {
                self.sitzung.projekt.tempo = 130.0;
                self.kopf.oeffnen = Some("versionen");
            }
            Some("projekt") => self.kopf.oeffnen = Some("projekt"),
            Some("samples") => self.leiste.offen = Some(crate::leiste::Liste::Samples),
            Some("aufnahme") => {
                // Engine ohne Audio-Gerät: nimmt Stille auf, kein Mikrofon
                for s in self.sitzung.projekt.spuren.iter_mut().filter(|s| s.name == "Vocal Chop" || s.name == "Lead") {
                    s.aufnahme = true;
                }
                self.sitzung.projekt.metronom.einzaehler_takte = 0;
                if let Some(e) = &self.engine {
                    e.projekt(&self.sitzung.projekt);
                    e.befehl(Befehl::Springen(64.0));
                    e.befehl(Befehl::Aufnahme);
                }
            }
            _ => {}
        }
    }

    fn melden(&mut self, text: impl Into<String>, fehler: bool) {
        self.meldungen.push(Meldung { text: text.into(), fehler, seit: Instant::now() });
    }

    fn befehl(&self, b: Befehl) {
        if let Some(e) = &self.engine {
            e.befehl(b);
        }
    }

    /// Transport mit Startmarker (Stevens Entscheidung 30.11.):
    /// * Jeder Sprung, den der Nutzer auslöst (Klick ins Lineal, Takt vor/zurück, Positionsfeld,
    ///   Eingabe), setzt den Startmarker; während der Wiedergabe springt sie mit.
    /// * Play und Aufnahme beginnen immer am Startmarker.
    /// * Stop führt den Playhead zum Startmarker zurück (Logic „Zur letzten Startposition“).
    ///   Stop im Stillstand setzt den Startmarker an den Anfang bzw. den Cycle-Anfang (Logic:
    ///   zweimal Stop).
    fn transport(&mut self, b: Befehl) {
        match b {
            Befehl::Springen(s) => {
                self.startmarker = s.max(0.0);
                self.befehl(Befehl::Springen(self.startmarker));
            }
            Befehl::Abspielen | Befehl::Aufnahme => {
                if !self.status.spielt {
                    self.befehl(Befehl::Springen(self.startmarker));
                    // Lautheitsmessung der Limiter beginnt mit der Wiedergabe neu (wo nicht
                    // abgeschaltet). Der Rechenkern eines Geräts sieht den Transport nicht;
                    // die Anwendung setzt den Zähler, den sein Audio-Thread je Block liest.
                    if let Some(e) = &self.engine {
                        crate::eigen::limiter::messungen_bei_start_zuruecksetzen(&self.sitzung.projekt, |id| e.geraet(id));
                    }
                }
                self.befehl(b);
            }
            Befehl::Stop => {
                let lief = self.status.spielt || self.status.nimmt_auf;
                self.befehl(Befehl::Stop);
                if !lief {
                    let l = self.sitzung.projekt.loop_bereich;
                    self.startmarker = if l.an { l.start } else { 0.0 };
                }
                self.befehl(Befehl::Springen(self.startmarker));
                // sofort anzeigen, nicht erst mit dem nächsten Status der Engine
                self.status.spielt = false;
                self.status.nimmt_auf = false;
                self.status.position = self.startmarker;
            }
            andere => self.befehl(andere),
        }
    }

    /// Solo-Werkzeug (OSY-54, Logic): solange gedrückt, spielt nur dieser Clip ab `schlag`
    /// (durch Ausgangsschutz und Kopfhörer-Deckel wie jede Wiedergabe). Loslassen stoppt, der
    /// Playhead kehrt zum Startmarker zurück, der Startmarker bleibt unberührt.
    fn clip_solo(&mut self, clip: Option<String>, schlag: f64) {
        let an = clip.is_some();
        if an == self.werkzeug_lauf.solo {
            return;
        }
        self.werkzeug_lauf.solo = an;
        self.werkzeug_lauf.bereich_ende = None;
        self.befehl(Befehl::ClipSolo { clip_id: clip });
        // gleich abgleichen, damit nicht ein Stück der ganze Mix erklingt
        if let Some(e) = &self.engine {
            e.projekt(&self.sitzung.projekt);
        }
        if an {
            self.befehl(Befehl::Springen(schlag.max(0.0)));
            self.befehl(Befehl::Abspielen);
        } else {
            self.befehl(Befehl::Stop);
            self.befehl(Befehl::Springen(self.startmarker));
            self.status.spielt = false;
            self.status.position = self.startmarker;
        }
    }

    /// Läuft gerade das Solo-Werkzeug? (Tests)
    pub fn clip_solo_laeuft(&self) -> bool {
        self.werkzeug_lauf.solo
    }

    /// Startmarker in Schlägen (für Tests und Vorführung).
    pub fn startmarker(&self) -> f64 {
        self.startmarker
    }

    // -------------------------------------------------------------------------------------
    // Eingänge: Engine-Ereignisse, Dialoge, Drag & Drop
    // -------------------------------------------------------------------------------------

    fn ereignisse(&mut self, ctx: &egui::Context) {
        let Some(e) = &self.engine else { return };
        for ev in e.ereignisse() {
            match ev {
                Ereignis::AudioAufgenommen { spur_id, datei, position } => self.audio_aufnahme_uebernehmen(&spur_id, &datei, position),
                Ereignis::SamplerAufgenommen { plugin_id, datei } => self.sampler_aufnahme_uebernehmen(&plugin_id, &datei, ctx),
                Ereignis::MidiAufgenommen { spur_id, noten, regler, position } => {
                    midi_aufnahme_uebernehmen(&mut self.sitzung.projekt, &spur_id, noten, regler, position, &mut self.aufnahme_lauf);
                }
                Ereignis::ParameterGeaendert { plugin_id, param_id, wert } => {
                    if !wert.is_finite() {
                        continue;
                    }
                    // Projektzeit (OSY-107): Drehen im Fenster eines fremden Plugins ist Arbeit
                    self.zeit_plugin_bedient = true;
                    // Automation (OSY-21): ein Dreh im Plugin-Fenster kann aufgezeichnet werden
                    self.automation.plugin_wert(&self.sitzung.projekt, self.status.position, &plugin_id, param_id, wert);
                    plugin_parameter_uebernehmen(&mut self.sitzung.projekt, &plugin_id, param_id, wert);
                }
                Ereignis::PluginZustand { plugin_id, zustand } => {
                    match self.sitzung.zustand_ablegen(&plugin_id, &zustand) {
                        // kein eigener Rückgängig-Schritt (OSY-51)
                        Ok(()) => self.verlauf.zustand_uebernehmen(&plugin_id, &osynth_modell::Inhalt::von_bytes(&zustand)),
                        Err(e) => self.melden(format!("Plugin-Zustand: {e}"), true),
                    }
                    if let Some(w) = &mut self.autosichern_wartet {
                        w.da(&plugin_id);
                    }
                    if let Some(w) = &mut self.export_wartet {
                        w.da(&plugin_id);
                    }
                    if let Some(w) = &mut self.preset_wartet {
                        w.da(&plugin_id);
                    }
                    for w in &mut self.insert_kopie_wartet {
                        w.da(&plugin_id);
                    }
                    if self.insert_entfernen_wartet.iter_mut().any(|w| {
                        let treffer = w.wartet_auf(&plugin_id);
                        w.da(&plugin_id);
                        treffer
                    }) {
                        self.verlauf.plugin_zustand_uebernehmen(&self.sitzung.projekt, &plugin_id);
                    }
                    if let Some(w) = &mut self.wiederherstellen_wartet {
                        w.da(&plugin_id);
                    }
                    if let Some((_, offen, _)) = &mut self.sichern_wartet {
                        offen.retain(|id| id != &plugin_id);
                    }
                    if let Some(w) = &mut self.duplizieren_wartet {
                        w.zustand_da(&plugin_id);
                    }
                    // OSY-53: Zustände, die fürs Löschen geholt wurden, sind kein Bedienschritt
                    if let Some(w) = &mut self.loeschen_wartet {
                        w.zustand_da(&plugin_id);
                        self.verlauf.plugin_zustand_uebernehmen(&self.sitzung.projekt, &plugin_id);
                    }
                    if let Some((_, _, offen, _)) = &mut self.wechsel_wartet {
                        offen.retain(|id| id != &plugin_id);
                    }
                    if let Some((_, offen)) = &mut self.beenden {
                        offen.retain(|id| id != &plugin_id);
                    }
                }
                // OSY-21: Regler im Plugin-Fenster angefasst bzw. losgelassen (Touch, Latch)
                Ereignis::ParameterGeste { plugin_id, param_id, beginn } => {
                    self.zeit_plugin_bedient = true;
                    self.automation.plugin_geste(&self.sitzung.projekt, &plugin_id, param_id, beginn)
                }
                Ereignis::PluginFensterGeschlossen { .. } => {}
                Ereignis::SchutzAusgeloest { grund } => {
                    self.schutz_zaehler += 1;
                    self.melden(format!("Ausgangsschutz: {grund}"), true);
                }
                Ereignis::PluginAbgestuerzt { name, .. } => self.melden(format!("{name} ist abgestürzt und startet neu. Die Spur spielt ohne das Plugin weiter."), true),
                Ereignis::PluginNeuGestartet { name, ms, .. } => self.melden(format!("{name} läuft wieder ({ms} ms)"), false),
                Ereignis::Fehler(e) => {
                    if let Some((pid, _)) = e.strip_prefix("Zustand von ").and_then(|r| r.split_once(": ")) {
                        for w in &mut self.insert_kopie_wartet {
                            w.da(pid);
                        }
                        for w in &mut self.insert_entfernen_wartet {
                            w.da(pid);
                        }
                    }
                    self.melden(e, true);
                }
            }
        }
    }

    fn dialoge(&mut self, ctx: &egui::Context) {
        while let Ok(d) = self.dialog_rx.try_recv() {
            match d {
                Dialog::Audio { pfade, spur, position } => self.dateien_einfuegen(pfade, spur, position, true),
                Dialog::SamplerAudio { plugin_id, pfad, art } => self.sampler_datei_laden(&plugin_id, &pfad, art, ctx),
                Dialog::Oeffnen(p) => self.projekt_oeffnen(ctx, p),
                Dialog::Neu(p) => {
                    let titel = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Unbenannt".into());
                    self.projekt_wechseln(ctx, Sitzung::neu(&p, &titel), Some(p))
                }
            }
        }
    }

    fn dnd(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.dnd_rx else { return };
        let ereignisse: Vec<DndEreignis> = rx.try_iter().collect();
        let sampler_alt = crate::eigen::sampler::SAMPLER_ABLAGE_TASTE_ALT && ctx.input(|i| i.modifiers.alt);
        for e in ereignisse {
            match e {
                DndEreignis::Ueber(p) => self.dnd_pos = Some(p),
                DndEreignis::Weg => self.dnd_pos = None,
                DndEreignis::Abgelegt(pfade, pos) => {
                    self.dnd_pos = None;
                    // auf ein offenes OSYNTH-Sampler-Fenster (Original / Optimiert, OSY-99)
                    if self.sampler_ablegen(&pfade, pos, ctx) {
                        continue;
                    }
                    // auf einen Ordner der Bibliothek (OSY-5): nur dorthin kopieren
                    if self.bibliothek_ablegen(&pfade, pos) {
                        continue;
                    }
                    // auf den Step-Sequencer (OSY-26): je Datei eine Zeile im Drum-Kit
                    if self.steps_ablegen(&pfade, pos) {
                        continue;
                    }
                    match self.arr.ziel_bei(pos, &self.sitzung.projekt) {
                        Some((None, _)) if sampler_alt && !pfade.is_empty() => {
                            for pfad in &pfade {
                                self.sampler_aktion(
                                    crate::eigen::sampler::SamplerAktion::NeueSpurMitDatei {
                                        pfad: pfad.clone(),
                                        art: osynth_modell::ImportArt::Original,
                                    },
                                    ctx,
                                );
                            }
                        }
                        Some((spur, schlag)) => self.dateien_einfuegen(pfade.clone(), spur, schlag, true),
                        None => self.dateien_einfuegen(pfade.clone(), None, self.status.position, true),
                    }
                    // von außen direkt auf eine Spur: zusätzlich eine Kopie in die Ablage
                    self.ablage_kopieren(&pfade);
                }
            }
        }
    }

    /// Dateidialog in einem eigenen Thread (xdg-desktop-portal), Ergebnis über den Kanal.
    fn dialog_starten(&self, f: impl FnOnce() -> Option<Dialog> + Send + 'static, ctx: &egui::Context) {
        let tx = self.dialog_tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            if let Some(d) = f() {
                let _ = tx.send(d);
                ctx.request_repaint();
            }
        });
    }

    // -------------------------------------------------------------------------------------
    // Projekt- und Dateiaktionen
    // -------------------------------------------------------------------------------------

    /// Projekt öffnen. Ist es schon das offene Projekt, nichts tun (sonst meldete die
    /// eigene Sperre „gerade in OSYNTH geöffnet“, weil die neue Sitzung vor dem Loslassen
    /// der alten öffnet).
    fn projekt_oeffnen(&mut self, ctx: &egui::Context, p: PathBuf) {
        if !self.demo && gleicher_ordner(&p, self.sitzung.ordner()) {
            self.melden(format!("„{}“ ist schon geöffnet", self.sitzung.projekt.titel), false);
            return;
        }
        self.projekt_wechseln(ctx, Sitzung::oeffnen(&p), Some(p));
    }

    fn projekt_wechseln(&mut self, ctx: &egui::Context, s: Result<Sitzung, String>, ordner: Option<PathBuf>) {
        let neu = match s {
            Ok(s) => s,
            Err(e) => {
                // klar sagen, warum (gesperrt, beschädigt, neueres Format)
                self.oeffnen_fehler = Some((ordner.unwrap_or_default(), e));
                return;
            }
        };
        if self.wechsel_wartet.is_some() || self.wechsel_stoppt.is_some() {
            return;
        }
        // läuft Wiedergabe oder Aufnahme: erst stoppen wie mit der Leertaste, damit die Aufnahme
        // und ein Durchgang der Automation noch ins alte Projekt kommen (OSY-77)
        if !self.demo && self.transport_laeuft() {
            self.befehl(Befehl::Stop);
            self.wechsel_stoppt = Some((neu, ordner, Instant::now()));
            return;
        }
        // erst die aktuellen Plugin-Zustände holen (wie Strg+S und Beenden), dann sichern und
        // wechseln ([`App::wechsel_pruefen`], höchstens 2 s)
        let laufend: Vec<String> = if self.demo || self.engine.is_none() {
            Vec::new()
        } else {
            crate::plugin_zustaende::laufende(&self.status.plugins, &self.sitzung.projekt)
        };
        if !laufend.is_empty() {
            self.befehl(Befehl::PluginZustaendeHolen);
            self.wechsel_wartet = Some((neu, ordner, laufend, Instant::now()));
            return;
        }
        self.projekt_wechseln_jetzt(ctx, neu, ordner);
    }

    fn wechsel_pruefen(&mut self, ctx: &egui::Context) {
        if let Some(seit) = self.wechsel_stoppt.as_ref().map(|w| w.2) {
            let laeuft = self.transport_laeuft();
            self.stop_abschliessen(ctx);
            if (!laeuft || seit.elapsed() > crate::beenden::STOP_FRIST)
                && let Some((neu, ordner, _)) = self.wechsel_stoppt.take()
            {
                self.projekt_wechseln(ctx, Ok(neu), ordner);
            }
        }
        let fertig = match &self.wechsel_wartet {
            Some((_, _, offen, seit)) => offen.is_empty() || seit.elapsed() > Duration::from_secs(2),
            None => false,
        };
        if fertig && let Some((neu, ordner, _, _)) = self.wechsel_wartet.take() {
            self.projekt_wechseln_jetzt(ctx, neu, ordner);
        }
    }

    fn projekt_wechseln_jetzt(&mut self, ctx: &egui::Context, neu: Sitzung, ordner: Option<PathBuf>) {
        // ungesicherte Änderungen als Version behalten, nichts geht verloren
        if !self.demo && self.sitzung.ungespeichert() {
            match self.sitzung.speichern(Some("Automatisch vor Projektwechsel")) {
                Ok(Some(n)) => self.melden(format!("Änderungen in „{}“ als v{n} gesichert", self.sitzung.projekt.titel), false),
                Ok(None) => {}
                Err(e) => return self.melden(format!("Nicht gewechselt, Sichern fehlgeschlagen: {e}"), true),
            }
        }
        self.befehl(Befehl::Stop);
        self.befehl(Befehl::VorhoerenStopp);
        self.sampler_aufnahmen_stoppen(ctx);
        self.leiste.vorhoeren_gestoppt();
        self.befehl(Befehl::Springen(0.0));
        self.startmarker = 0.0;
        self.sitzung = neu;
        for h in self.sitzung.hinweise_abholen() {
            self.melden(h, true);
        }
        self.verlauf.zuruecksetzen(&self.sitzung.projekt);
        self.auswahl = Auswahl::default();
        self.arr = Arrangement::default();
        // W2 / af-60: gemerkte Werkzeuge aus den Einstellungen nach dem Zurücksetzen sofort wiederherstellen
        self.arr.werkzeug = self.einst.werkzeug_links();
        self.arr.werkzeug_strg = self.einst.werkzeug_strg();
        self.arr.werkzeug_rechts = self.einst.rechte_maustaste;
        self.roll = Pianoroll::default();
        self.audio = AudioEditor::default();
        self.steps = Default::default();
        // W2: alle projektbezogenen Dialoge, Caches und Wartezustände zurücksetzen
        self.drummer = Default::default();
        self.wellen = Wellenformen::default();
        self.export = ExportDialog::default();
        self.automation = Default::default();
        self.tempo_frage = None;
        self.aufnahme_start = None;
        self.aufnahme_lauf.clear();
        self.gemeldete_spur = None;
        self.sichern_wartet = None;
        self.duplizieren_wartet = None;
        self.loeschen_wartet = None;
        self.autosichern_wartet = None;
        self.wiederherstellen_wartet = None;
        self.export_wartet = None;
        self.preset_wartet = None;
        self.insert_kopie_wartet.clear();
        self.insert_entfernen_wartet.clear();
        self.inspektor.projekt_zuruecksetzen();
        crate::mixer::insert_zustand_zuruecksetzen(ctx);
        crate::eigen::sampler::zuruecksetzen(ctx);
        crate::flex::zuruecksetzen(ctx);
        crate::arrangement::caches_zuruecksetzen(ctx);
        crate::steps::caches_zuruecksetzen(ctx);
        crate::geraete::param_cache_zuruecksetzen(ctx);
        crate::widgets::pegel_zuruecksetzen(ctx);
        self.engine_gesendet_gen = None;
        self.ungespeichert_gen = None;
        self.platte_gen_cache = None;
        self.modell_edit_gen = self.modell_edit_gen.wrapping_add(1);
        self.demo = false;
        // Engine behält ihre Verbindung, nur die Sample-Quelle wechselt
        match &self.engine {
            Some(_) => self.engine_einstellen(),
            None => self.engine_starten(),
        }
        let _ = ordner;
        if let Err(e) = crate::sitzung::zuletzt_merken(self.sitzung.ordner()) {
            self.melden(format!("„Zuletzt“: {e}"), true);
        }
        self.zuletzt = crate::sitzung::zuletzt();
    }

    fn engine_starten(&mut self) {
        if self.demo {
            return;
        }
        match Engine::starten(self.konfig.clone(), self.sitzung.sample_quelle()) {
            Ok(e) => {
                // alte (stumme) Engine erst freigeben, wenn die neue läuft
                self.engine = Some(e);
                self.wecker_gebunden = false;
                self.engine_gesendet_gen = None;
                self.engine_einstellen();
                self.engine_fehler = None;
                self.melden("Audio verbunden", false);
            }
            Err(e) => {
                self.engine_fehler = Some(e.clone());
                if self.engine.is_none() {
                    self.engine = Some(Engine::ohne_audio_bis_jack(self.konfig.clone(), self.sitzung.sample_quelle()));
                    self.wecker_gebunden = false;
                    self.engine_gesendet_gen = None;
                }
                self.melden(format!("Audio-Engine startet nicht, weiter ohne Ton: {e}"), true);
            }
        }
    }

    /// Sichern: erst die Plugin-Zustände holen (`PluginZustaendeHolen`), dann eine Version
    /// anlegen, sobald alle laufenden Plugins geantwortet haben (höchstens 2 s warten).
    fn sichern_anstossen(&mut self, name: Option<String>) {
        let laufend: Vec<String> = crate::plugin_zustaende::laufende(&self.status.plugins, &self.sitzung.projekt);
        if laufend.is_empty() || self.engine.is_none() {
            return self.sichern_jetzt(name);
        }
        self.befehl(Befehl::PluginZustaendeHolen);
        self.sichern_wartet = Some((name, laufend, Instant::now()));
    }

    fn sichern_pruefen(&mut self) {
        let fertig = match &self.sichern_wartet {
            Some((_, offen, seit)) => offen.is_empty() || seit.elapsed() > Duration::from_secs(2),
            None => false,
        };
        if fertig && let Some((name, _, _)) = self.sichern_wartet.take() {
            self.sichern_jetzt(name);
        }
    }

    /// IDs der laufenden Plugins (deren Zustände sich holen lassen).
    fn laufende_plugins(&self) -> Vec<String> {
        if self.demo || self.engine.is_none() {
            return Vec::new();
        }
        crate::plugin_zustaende::laufende(&self.status.plugins, &self.sitzung.projekt)
    }

    /// Autosicherung alle 30 s (OSY-51): erst die Plugin-Zustände holen (im Hintergrund,
    /// höchstens 2 s), dann den Arbeitsstand schreiben. Vorher kamen Plugin-Änderungen nur mit
    /// Strg+S, Beenden oder Projektwechsel in den Arbeitsstand; nach einem Absturz war beim
    /// Wiederherstellen ein alter Plugin-Zustand da.
    fn autosichern_schritt(&mut self) {
        if self.autosichern_wartet.is_none() && self.sitzung.autosicherung_faellig() {
            let laufend = self.laufende_plugins();
            // solange die Wiederherstellen-Frage offen ist, schreibt die Autosicherung nichts
            if !laufend.is_empty() && self.sitzung.wiederherstellbar().is_none() {
                self.befehl(Befehl::PluginZustaendeHolen);
                self.autosichern_wartet = Some(crate::plugin_zustaende::Warten::neu((), laufend));
                return;
            }
            let r = self.sitzung.autosichern();
            return self.autosicherung_melden(r);
        }
        if self.autosichern_wartet.as_ref().is_some_and(|w| w.fertig()) {
            self.autosichern_wartet = None;
            let r = self.sitzung.autosichern();
            self.autosicherung_melden(r);
        }
    }

    fn autosicherung_melden(&mut self, r: Result<bool, String>) {
        match r {
            Ok(_) => self.autosicherung_fehler = false,
            Err(e) if !self.autosicherung_fehler => {
                self.autosicherung_fehler = true;
                self.melden(format!("Automatisch sichern fehlgeschlagen: {e}"), true);
            }
            Err(_) => {}
        }
    }

    fn wiederherstellen_pruefen(&mut self) {
        if self.wiederherstellen_wartet.as_ref().is_some_and(|w| w.fertig())
            && let Some(w) = self.wiederherstellen_wartet.take()
        {
            self.version_wiederherstellen(w.danach);
        }
    }

    /// Version `n` wiederherstellen (ungesicherte Änderungen werden vorher eine Version) und
    /// ihre Plugin-Zustände in die laufenden Plugins setzen (OSY-51).
    fn version_wiederherstellen(&mut self, n: u32) {
        if self.sitzung.ungespeichert()
            && let Err(e) = self.sitzung.speichern(None)
        {
            return self.melden(format!("Sichern vor dem Wiederherstellen fehlgeschlagen: {e}"), true);
        }
        match self.sitzung.wiederherstellen(n) {
            Ok(()) => {
                self.verlauf.zuruecksetzen(&self.sitzung.projekt);
                self.auswahl_bereinigen();
                self.befehl(Befehl::PluginZustaendeUebernehmen);
                self.melden(format!("v{n} wiederhergestellt"), false);
            }
            Err(e) => self.melden(e, true),
        }
    }

    /// Zuletzt gesicherte Zustände der Plugin-Aufsicht ablegen, ohne die Plugins zu fragen
    /// (`nur`: nur diese IDs). Für das Beenden, wenn keine Zeit mehr zum Abfragen bleibt.
    fn gesicherte_zustaende_ablegen(&mut self, nur: Option<&[String]>) {
        if self.demo {
            return;
        }
        let Some(e) = &self.engine else { return };
        for (id, z) in e.gesicherte_plugin_zustaende() {
            if nur.is_some_and(|n| !n.contains(&id)) {
                continue;
            }
            if self.sitzung.zustand_ablegen(&id, &z).is_ok() {
                self.verlauf.zustand_uebernehmen(&id, &osynth_modell::Inhalt::von_bytes(&z));
            }
        }
    }

    // -------------------------------------------------------------------------------------
    // Beenden (OSY-18, siehe `beenden.rs`)
    // -------------------------------------------------------------------------------------

    /// Beenden anstoßen: Plugin-Zustände holen (höchstens [`crate::beenden::PLUGIN_FRIST`]),
    /// danach sichern und das Fenster schließen ([`App::beenden_schritt`]).
    fn beenden_anstossen(&mut self) {
        if self.beenden.is_some() || self.beenden_frei || self.beenden_stoppt.is_some() {
            return;
        }
        // läuft Wiedergabe oder Aufnahme: erst stoppen wie mit der Leertaste (OSY-77). Sonst fehlt
        // die Aufnahme im Projekt, und ein Write-Durchgang der Automation bleibt halb fertig.
        if !self.demo && self.transport_laeuft() {
            self.befehl(Befehl::Stop);
            self.beenden_stoppt = Some(Instant::now());
            return;
        }
        self.beenden_plugins_holen();
    }

    /// Wiedergabe oder Aufnahme läuft, oder eine Aufnahme ist noch nicht bei der Oberfläche
    /// angekommen (frisch aus der Engine gelesen).
    fn transport_laeuft(&mut self) -> bool {
        let Some(e) = &self.engine else { return false };
        self.status = e.status();
        self.status.spielt || self.status.nimmt_auf || self.status.aufnahme_offen
    }

    /// Was ein Stop hinterlässt, ins Projekt holen: fertige Aufnahmen und den Durchgang der
    /// Automation (ausdünnen, Write wird Touch). Braucht einen frischen `status`.
    fn stop_abschliessen(&mut self, ctx: &egui::Context) {
        self.ereignisse(ctx);
        if let Some(ziele) = self.automation.bild_ende(ctx, &mut self.sitzung.projekt, &self.status) {
            self.befehl(Befehl::AutomationHalten { ziele });
        }
    }

    /// Zweiter Schritt des Beendens: Plugin-Zustände holen, danach sichert [`App::beenden_schritt`].
    fn beenden_plugins_holen(&mut self) {
        let laufend: Vec<String> = if self.demo || self.engine.is_none() {
            Vec::new()
        } else {
            crate::plugin_zustaende::laufende(&self.status.plugins, &self.sitzung.projekt)
        };
        if !laufend.is_empty() {
            self.befehl(Befehl::PluginZustaendeHolen);
        }
        self.beenden = Some((Instant::now(), laufend));
    }

    /// Jedes Bild (auch ohne Zeichnen aus `eframe::App::logic`): Close-Request, Strg+Q und
    /// Signale annehmen, auf Plugin-Zustände warten, sichern, schließen.
    fn beenden_schritt(&mut self, ctx: &egui::Context) {
        if self.beenden_frei {
            return;
        }
        let fenster_zu = ctx.input(|i| i.viewport().close_requested());
        let signal = crate::beenden::abholen();
        if fenster_zu || signal {
            if self.beenden_fehlgeschlagen {
                // zweiter Versuch nach einem Fehler: beenden, Autosicherung bleibt
                self.beenden_frei = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            if fenster_zu {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
            self.sampler_aufnahmen_stoppen(ctx);
            self.beenden_anstossen();
        }
        // erst muss der Transport stehen und die Aufnahme im Projekt sein (OSY-77)
        if let Some(seit) = self.beenden_stoppt {
            let laeuft = self.transport_laeuft();
            self.stop_abschliessen(ctx);
            if laeuft && seit.elapsed() < crate::beenden::STOP_FRIST {
                ctx.request_repaint_after(Duration::from_millis(16));
                return;
            }
            self.beenden_stoppt = None;
            self.beenden_plugins_holen();
        }
        let Some((seit, offen)) = &self.beenden else { return };
        if !offen.is_empty() && seit.elapsed() < crate::beenden::PLUGIN_FRIST {
            // Plugin-Zustände abholen (auch wenn das Fenster gerade nicht gezeichnet wird)
            self.ereignisse(ctx);
            ctx.request_repaint_after(Duration::from_millis(16));
            return;
        }
        if !offen.is_empty() {
            // nicht rechtzeitig geantwortet: zuletzt gesicherter Stand der Aufsicht (≤ 1 s alt)
            let offen = offen.clone();
            self.gesicherte_zustaende_ablegen(Some(&offen));
        }
        self.beenden = None;
        match self.beim_beenden_sichern() {
            Ok(_) => {
                self.beenden_frei = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(e) => {
                self.beenden_fehlgeschlagen = true;
                // wenigstens den Arbeitsstand schreiben, dann bleibt er wiederherstellbar
                let _ = self.sitzung.autosichern();
                self.melden(format!("Nicht beendet, Sichern fehlgeschlagen: {e}. Noch einmal schließen beendet trotzdem; der letzte automatische Stand bleibt wiederherstellbar."), true);
            }
        }
        ctx.request_repaint();
    }

    /// Ungesicherte Änderungen als Version „Automatisch beim Beenden“ anlegen (ohne Dialog).
    fn beim_beenden_sichern(&mut self) -> Result<Option<u32>, String> {
        if self.demo {
            return Ok(None);
        }
        self.einstellungen_schreiben(true);
        self.sitzung.beim_beenden(crate::beenden::VERSION_NAME)
    }

    // -------------------------------------------------------------------------------------
    // Programmeinstellungen (OSY-16, `einstellungen.rs`, `einstellungen_dialog.rs`)
    // -------------------------------------------------------------------------------------

    /// Jedes Bild: beim ersten Mal Kopfhörer und Puffer aus den Einstellungen anwenden; danach
    /// Änderungen am Kopfhörer-Modus im Mixer übernehmen und geänderte Einstellungen schreiben.
    fn einstellungen_abgleichen(&mut self, ctx: &egui::Context) {
        // af-60: gewählte Werkzeuge (Menüs, Buchstaben) merken
        if self.einst.werkzeuge_merken(self.arr.werkzeug, self.arr.werkzeug_strg) {
            self.einst_offen.get_or_insert_with(Instant::now);
        }
        if theme::thema() != self.einst.thema {
            theme::thema_setzen(ctx, self.einst.thema);
        }
        self.leistungsprofil_abgleichen();
        let Some(e) = &self.engine else { return };
        if !self.einst_angewandt {
            self.einst_angewandt = true;
            crate::lautheit::kopfhoerer_setzen(ctx, e, self.einst.kopfhoerer());
            e.befehl(Befehl::SchutzGrenze(self.einst.schutz_grenze_db()));
            if let Some(n) = self.einst.audio.puffer
                && self.engine_fehler.is_none()
                && !self.demo
                && let Err(f) = e.puffer_setzen(n)
            {
                self.melden(f, true);
            }
        }
        self.konfig.schutz_grenze_db = self.einst.schutz_grenze_db();
        let k = crate::lautheit::kopfhoerer(ctx);
        if k != self.einst.kopfhoerer() {
            self.einst.kopfhoerer_setzen(k);
            self.einst_offen.get_or_insert_with(Instant::now);
        }
        let haelt = ctx.input(|i| i.pointer.any_down());
        if !haelt {
            self.einstellungen_schreiben(false);
        }
    }

    /// Geänderte Einstellungen schreiben (gesammelt: frühestens 0,3 s nach der Änderung).
    fn einstellungen_schreiben(&mut self, sofort: bool) {
        let Some(seit) = self.einst_offen else { return };
        if !sofort && seit.elapsed() < Duration::from_millis(300) {
            return;
        }
        self.einst_offen = None;
        if let Some(p) = &self.einst_datei
            && let Err(e) = crate::einstellungen::speichern(p, &self.einst)
        {
            self.melden(e, true);
        }
    }

    /// Für Tests: die Programmeinstellungen.
    pub fn einstellungen(&self) -> &crate::einstellungen::Einstellungen {
        &self.einst
    }

    /// Oberfläche live umschalten (für Tests und Bildvorschau).
    pub fn thema_setzen(&mut self, ctx: &egui::Context, t: crate::theme::OberflaechenThema) {
        self.einst.thema = t;
        theme::thema_setzen(ctx, t);
    }

    /// Für Tests und Bilder: Ist der Einstellungen-Dialog offen, auf welchem Reiter?
    pub fn einstellungen_dialog(&self) -> Option<crate::einstellungen_dialog::Reiter> {
        self.einst_dialog.offen.then_some(self.einst_dialog.reiter)
    }

    /// Für Tests und Bilder: Ist die Tastenkürzel-Übersicht (OSY-93) offen?
    pub fn kuerzel_overlay_offen(&self) -> bool {
        self.kuerzel_overlay.offen
    }

    /// Für Tests: aktuelles Export-Ziel im Export-Dialog.
    pub fn export_ziel(&self) -> Option<&Path> {
        self.export.ziel().map(PathBuf::as_path)
    }

    /// Leistungsprofil halten oder freigeben, je nach Einstellung (OSY-90). Nur beim normalen
    /// Programmstart; Demo, Vorführung und Tests fassen das System nie an.
    fn leistungsprofil_abgleichen(&mut self) {
        let soll = self.leistungsprofil_erlaubt && self.einst.audio.leistungsprofil;
        match (soll, self.leistungsprofil.is_some()) {
            (true, false) => self.leistungsprofil = Some(crate::leistungsprofil::Halter::starten()),
            (false, true) => self.leistungsprofil = None,
            _ => {}
        }
    }

    fn einstellungen_dialog_zeigen(&mut self, ctx: &egui::Context, aktionen: &mut Vec<Aktion>) {
        if !self.einst_dialog.offen {
            return;
        }
        let geraete = match &self.engine {
            Some(e) => crate::eingangswahl::geraete(ctx, e),
            None => Default::default(),
        };
        use crate::leistungsprofil::Stand;
        let profil = match self.leistungsprofil.as_mut().map(|h| h.stand()) {
            _ if !self.einst.audio.leistungsprofil => "aus: das System bestimmt den Prozessortakt".to_string(),
            Some(Stand::Gehalten) => "„Leistung“ gehalten, solange OSYNTH läuft".to_string(),
            Some(Stand::NichtVerfuegbar(warum)) => format!("nicht verfügbar: {warum}"),
            None if !self.leistungsprofil_erlaubt => "gilt beim normalen Programmstart".to_string(),
            None => String::new(),
        };
        let d = crate::einstellungen_dialog::Daten {
            einst: &mut self.einst,
            engine: self.engine.as_ref(),
            status: &self.status,
            geraete: &geraete,
            datei: self.einst_datei.as_deref(),
            aktionen,
            leistungsprofil: &profil,
        };
        if self.einst_dialog.zeichnen(ctx, d) {
            self.einst_offen.get_or_insert_with(Instant::now);
            // neue Verkabelung sofort in den Auswahlfeldern zeigen
            crate::eingangswahl::auffrischen(ctx);
        }
    }

    /// Für Tests: Das Beenden ist durch, das Fenster darf zu.
    pub fn darf_schliessen(&self) -> bool {
        self.beenden_frei
    }

    fn sichern_jetzt(&mut self, name: Option<String>) {
        match self.sitzung.speichern(name.as_deref()) {
            Ok(Some(n)) => self.melden(format!("v{n} gesichert"), false),
            Ok(None) => self.melden("Nichts geändert seit der letzten Version", false),
            Err(e) => self.melden(format!("Sichern fehlgeschlagen: {e}"), true),
        }
    }

    /// Audiodateien als Clips einfügen. `spur` = Ziel (Audiospur), sonst neue Spur.
    /// Tempo- und Modus-Vorschlag des Imports werden übernommen.
    fn dateien_einfuegen(&mut self, pfade: Vec<PathBuf>, spur: Option<usize>, position: f64, vorschlag: bool) {
        let mut pos = position;
        let mut ziel = spur.filter(|&i| self.sitzung.projekt.spuren.get(i).is_some_and(|s| s.art == SpurArt::Audio));
        let leer = self.sitzung.projekt.spuren.iter().all(|s| s.clips.is_empty());
        for pfad in pfade {
            let info = match self.sitzung.sample_importieren(&pfad) {
                Ok(i) => i,
                Err(e) => {
                    self.melden(format!("Import: {e}"), true);
                    continue;
                }
            };
            let name = pfad.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| info.sample.datei.clone());
            if vorschlag && leer && self.tempo_frage.is_none() && let Some(t) = info.tempo_vorschlag
                && (t - self.sitzung.projekt.tempo).abs() > 1e-6
            {
                // wie Logic: beim ersten Import fragen, ob das Projekt das Tempo übernimmt
                self.tempo_frage = Some((t, name.clone()));
            }
            let p = &mut self.sitzung.projekt;
            let si = match ziel {
                Some(i) => i,
                None => {
                    p.spur_hinzufuegen(&name, SpurArt::Audio);
                    p.spuren.len() - 1
                }
            };
            ziel = Some(si);
            // Entscheidung 22: mit Tempo-Vorschlag folgt der Clip dem Projekttempo im
            // vorgeschlagenen Modus; das Projekttempo ändert sich nur nach der Nachfrage
            let mut a = if vorschlag { info.audioclip() } else { AudioClip::neu(info.sample.clone()) };
            a.folgt_tempo = a.quell_tempo.is_some();
            let laenge = if vorschlag { info.laenge_schlaege(b::tempo_bei(p, pos)) } else { b::audio_laenge_bei(&a, info.dauer_s, pos, &p.zeitkarte()) };
            let name = b::clip_name(&p.spuren[si], &name);
            let id = p.spuren[si].clip_hinzufuegen(&name, pos, laenge, ClipInhalt::Audio(a)).id.clone();
            self.auswahl.clips = vec![id];
            self.auswahl.spur = Some(p.spuren[si].id.clone());
            pos += laenge;
        }
    }

    fn audio_aufnahme_uebernehmen(&mut self, spur_id: &str, datei: &Path, position: f64) {
        if let Err(e) = aufnahme_uebernehmen(&mut self.sitzung, spur_id, datei, position, &mut self.aufnahme_lauf) {
            self.melden(format!("Aufnahme übernehmen: {e}"), true);
        }
    }

    /// Engine auf das aktuelle Projekt einstellen: Sample-Quelle, Aufnahmeordner und Schutzgrenze.
    fn engine_einstellen(&self) {
        if let Some(e) = &self.engine {
            e.samples_setzen(self.sitzung.sample_quelle());
            e.aufnahme_ordner_setzen(self.sitzung.ordner().join(AUFNAHMEN));
            e.befehl(Befehl::SchutzGrenze(self.einst.schutz_grenze_db()));
        }
    }

    fn sample_einfuegen(&mut self, sample: osynth_modell::SampleVerweis, spur: usize, position: f64) {
        let p = &mut self.sitzung.projekt;
        // Einstellungen eines vorhandenen Clips mit demselben Sample übernehmen
        let vorbild = p.spuren.iter().flat_map(|s| s.clips.iter()).find_map(|c| match &c.inhalt {
            ClipInhalt::Audio(a) if a.sample.inhalt == sample.inhalt => Some(a.clone()),
            _ => None,
        });
        let mut a = AudioClip::neu(sample.clone());
        if let Some(v) = vorbild {
            a.quell_tempo = v.quell_tempo;
            a.folgt_tempo = v.folgt_tempo;
            a.modus = v.modus;
        }
        // OSY-19: Länge für alle Importformate (nicht nur WAV) lesen
        let dauer = self.sitzung.sample_dauer(&sample).unwrap_or(4.0);
        let p = &mut self.sitzung.projekt;
        let laenge = b::audio_laenge_bei(&a, dauer, position, &p.zeitkarte());
        let name = Path::new(&sample.datei).file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if let Some(s) = p.spuren.get_mut(spur) {
            let name = b::clip_name(s, &name);
            let id = s.clip_hinzufuegen(&name, position, laenge, ClipInhalt::Audio(a)).id.clone();
            self.auswahl.clips = vec![id];
            self.auswahl.spur = Some(s.id.clone());
        }
    }

    /// OSY-118: Eigenes Gerät im Geräte-Bereich zeigen (Reiter nach vorn, hinscrollen, kein Fenster).
    pub(super) fn eigen_in_geraeten_zeigen(&mut self, ctx: &egui::Context, plugin_id: &str) {
        self.reiter = UntenReiter::Geraete;
        self.unten_zu = false;
        crate::geraete::scroll_zu_setzen(ctx, plugin_id);
        ctx.request_repaint();
    }

    fn plugin_einfuegen(&mut self, spur: usize, info: osynth_plugin_host::PluginInfo, ctx: &egui::Context) {
        let Some(s) = self.sitzung.projekt.spuren.get_mut(spur) else { return };
        if info.instrument && s.art == SpurArt::Audio {
            return self.melden(format!("{} ist ein Instrument und passt nur auf eine MIDI-Spur", info.name), true);
        }
        let k = &mut s.kanal;
        let mut g = {
            let g = k.plugin_hinzufuegen(info.format, &info.pfad, &info.plugin_id, &info.name);
            g.instrument = info.instrument;
            g.hersteller = info.hersteller.clone();
            crate::eigen::einrichten(g);
            g.clone()
        };
        let gid = g.id.clone();
        k.geraete.pop();
        if info.instrument {
            // ein Instrument pro Spur, vorne in der Kette (wie Logic)
            k.geraete.retain(|x| !x.instrument);
            g.instrument = true;
            k.geraete.insert(0, g);
        } else {
            k.geraete.push(g);
        }
        let name = s.name.clone();
        self.auswahl.spur = Some(s.id.clone());
        if info.format == osynth_modell::PluginFormat::Eigen {
            self.eigen_in_geraeten_zeigen(ctx, &gid);
        }
        self.melden(format!("{} auf „{name}“", info.name), false);
    }

    /// Spur duplizieren (OSY-9): erst die aktuellen Zustände ihrer laufenden Plugins holen
    /// (wie beim Sichern), dann kopieren; ohne laufende Plugins sofort.
    fn spur_duplizieren_anstossen(&mut self, spur: Option<String>, mit_clips: bool) {
        let Some(id) = spur.or_else(|| self.auswahl.spur.clone()) else { return };
        let Some(s) = self.sitzung.projekt.spur(&id) else { return };
        let laufend: Vec<String> = s
            .kanal
            .geraete
            .iter()
            .filter(|g| g.eigen.is_none() && self.status.plugins.iter().any(|(pid, z)| pid == &g.id && *z == PluginZustand::Laeuft))
            .map(|g| g.id.clone())
            .collect();
        let w = crate::spuren::DuplizierenWartet { spur: id, mit_clips, offen: laufend, seit: Instant::now() };
        if !w.offen.is_empty() && self.engine.is_some() {
            self.befehl(Befehl::PluginZustaendeHolen);
        }
        self.duplizieren_wartet = Some(w);
        self.duplizieren_pruefen();
    }

    fn duplizieren_pruefen(&mut self) {
        if !self.duplizieren_wartet.as_ref().is_some_and(|w| w.fertig()) {
            return;
        }
        let Some(w) = self.duplizieren_wartet.take() else { return };
        if crate::spuren::spur_duplizieren(&mut self.sitzung.projekt, &mut self.auswahl, &w.spur, w.mit_clips).is_none() {
            self.melden("Die Spur gibt es nicht mehr", true);
        }
    }

    /// Spur löschen (OSY-53): wie beim Duplizieren erst die aktuellen Zustände ihrer laufenden
    /// Plugins holen, damit Strg+Z sie so zurückbringt; ohne laufende Plugins sofort. Läuft
    /// schon ein Löschen, zählt der neue Wunsch nicht (doppelter Tastendruck).
    fn spur_loeschen_anstossen(&mut self, spur: Option<String>) {
        if self.loeschen_wartet.is_some() {
            return;
        }
        let Some(id) = spur.or_else(|| self.auswahl.spur.clone()) else { return };
        let Some(s) = self.sitzung.projekt.spur(&id) else { return };
        let laufend: Vec<String> = s
            .kanal
            .geraete
            .iter()
            .filter(|g| g.eigen.is_none() && self.status.plugins.iter().any(|(pid, z)| pid == &g.id && *z == PluginZustand::Laeuft))
            .map(|g| g.id.clone())
            .collect();
        let w = crate::spuren::LoeschenWartet { spur: id, offen: laufend, seit: Instant::now() };
        if !w.offen.is_empty() && self.engine.is_some() {
            self.befehl(Befehl::PluginZustaendeHolen);
        }
        self.loeschen_wartet = Some(w);
        self.loeschen_pruefen();
    }

    fn loeschen_pruefen(&mut self) {
        if !self.loeschen_wartet.as_ref().is_some_and(|w| w.fertig()) {
            return;
        }
        let Some(w) = self.loeschen_wartet.take() else { return };
        if crate::spuren::spur_loeschen(&mut self.sitzung.projekt, &mut self.auswahl, &w.spur).is_none() {
            return;
        }
        // Entf nach einem Klick in den Spurkopf: die Nachbarspur gilt als angeklickt (Logic)
        if self.arr.kopf_geklickt.as_deref() == Some(w.spur.as_str()) {
            self.arr.kopf_geklickt = self.auswahl.spur.clone();
        }
        self.auswahl_bereinigen();
    }

    /// Entf löscht die Spur statt Clips (OSY-53): zuletzt in den Kopf der ausgewählten Spur
    /// geklickt, keine Clips gewählt, Fokus im Arrangement (im Mixer löscht Entf Busse, im
    /// Editor Noten).
    fn entf_loescht_spur(&self) -> bool {
        self.fokus == Bereich::Arrangement && self.auswahl.clips.is_empty() && self.auswahl.spur.is_some() && self.arr.kopf_geklickt == self.auswahl.spur
    }

    fn aktion(&mut self, a: Aktion, ctx: &egui::Context) {
        match a {
            Aktion::Engine(b) => self.transport(b),
            Aktion::Sichern(name) => self.sichern_anstossen(name),
            Aktion::VersionWiederherstellen(n) => {
                // erst die aktuellen Plugin-Zustände holen, damit der Stand davor vollständig
                // als Version bleibt (OSY-51), dann wiederherstellen
                let laufend = self.laufende_plugins();
                if laufend.is_empty() {
                    self.version_wiederherstellen(n);
                } else if self.wiederherstellen_wartet.is_none() {
                    self.befehl(Befehl::PluginZustaendeHolen);
                    self.wiederherstellen_wartet = Some(crate::plugin_zustaende::Warten::neu(n, laufend));
                }
            }
            Aktion::NeuesProjekt => {
                let start = crate::sitzung::neuer_projektordner("Unbenannt");
                self.dialog_starten(
                    move || {
                        let mut d = rfd::FileDialog::new().set_title("Neues Projekt").set_file_name(start.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
                        if let Some(p) = start.parent().filter(|p| p.exists()) {
                            d = d.set_directory(p);
                        }
                        d.save_file().map(Dialog::Neu)
                    },
                    ctx,
                );
            }
            Aktion::ProjektOeffnen => self.dialog_starten(|| rfd::FileDialog::new().set_title("Projekt öffnen").pick_folder().map(Dialog::Oeffnen), ctx),
            Aktion::ZuletztOeffnen(p) => self.projekt_oeffnen(ctx, p),
            Aktion::ExportDialog => {
                // Export rechnet mit den Zuständen im Projekt: die aktuellen holen (OSY-51) und
                // den Export-Start warten lassen, bis sie da sind (W2)
                let laufend = self.laufende_plugins();
                if !laufend.is_empty() {
                    self.befehl(Befehl::PluginZustaendeHolen);
                    self.export_wartet = Some(crate::plugin_zustaende::Warten::neu((), laufend));
                } else {
                    self.export_wartet = None;
                }
                self.export.oeffnen(&self.sitzung.projekt, self.sitzung.ordner());
            }
            Aktion::AudioImportieren { spur, position } => {
                let spur = spur.or_else(|| self.auswahl.spur.as_deref().and_then(|id| self.sitzung.projekt.spuren.iter().position(|s| s.id == id)));
                self.dialog_starten(
                    move || {
                        rfd::FileDialog::new()
                            .set_title("Audiodatei importieren")
                            .add_filter("Audio", &["wav", "wave", "aif", "aiff", "flac", "mp3", "ogg"])
                            .pick_files()
                            .map(|pfade| Dialog::Audio { pfade, spur, position })
                    },
                    ctx,
                );
            }
            Aktion::DateienEinfuegen { pfade, spur, position } => self.dateien_einfuegen(pfade, spur, position, true),
            Aktion::SampleEinfuegen { sample, spur, position } => self.sample_einfuegen(sample, spur, position),
            Aktion::PluginEinfuegen { spur, plugin } => self.plugin_einfuegen(spur, plugin, ctx),
            Aktion::EditorOeffnen(id) => {
                if let Some((si, _)) = b::clip_finden(&self.sitzung.projekt, &id) {
                    self.auswahl.spur = Some(self.sitzung.projekt.spuren[si].id.clone());
                }
                self.auswahl.clips = vec![id.clone()];
                self.roll.oeffnen(&id);
                self.reiter = UntenReiter::Editor;
                self.unten_zu = false;
                self.fokus = Bereich::Unten;
            }
            Aktion::Reiter(r) => self.reiter = r,
            Aktion::Meldung(t) => self.melden(t, false),
            Aktion::Fehler(t) => self.melden(t, true),
            Aktion::Rueckgaengig => {
                if self.verlauf.zurueck(&mut self.sitzung.projekt) {
                    self.auswahl_bereinigen();
                }
            }
            Aktion::Wiederholen => {
                if self.verlauf.vor(&mut self.sitzung.projekt) {
                    self.auswahl_bereinigen();
                }
            }
            Aktion::EngineNeuStarten => self.engine_starten(),
            Aktion::SpurDuplizieren { spur, mit_clips } => self.spur_duplizieren_anstossen(spur, mit_clips),
            Aktion::SpurLoeschen { spur } => self.spur_loeschen_anstossen(spur),
            Aktion::Einstellungen(r) => self.einst_dialog.oeffnen(r),
            Aktion::ThemaWechseln(t) => {
                if self.einst.thema != t {
                    self.einst.thema = t;
                    theme::thema_setzen(ctx, t);
                    self.einst_offen.get_or_insert_with(Instant::now);
                }
            }
            Aktion::KuerzelUebersicht => self.kuerzel_overlay.oeffnen(),
            Aktion::Beenden => self.beenden_anstossen(),
            Aktion::ClipSolo { clip, schlag } => self.clip_solo(clip, schlag),
            Aktion::ClipSoloSpringen(s) => self.befehl(Befehl::Springen(s)),
            Aktion::AudioKleben(ids) => {
                let sr = if self.status.abtastrate > 0 { self.status.abtastrate } else { 48_000 };
                match crate::arrangement::werkzeuge::audio_kleben_rendern(&mut self.sitzung, &ids, sr) {
                    Ok(id) => self.auswahl.clips = vec![id],
                    Err(e) => self.melden(format!("Kleben: {e}"), true),
                }
            }
            Aktion::Steps(a) => self.steps_aktion(a),
            Aktion::Drummer(a) => self.drummer_aktion(a),
            Aktion::Kit(a) => self.kit_aktion(a),
            Aktion::Preset(a) => self.preset_aktion_anstossen(a, ctx),
            Aktion::OrdnerAnlegen { spuren, art } => {
                if let Some(ordner_id) = self.sitzung.projekt.ordner_anlegen(&spuren, art) {
                    self.auswahl.spur_setzen(ordner_id);
                    self.auswahl.clips.clear();
                }
            }
            Aktion::OrdnerAufloesen(id) => {
                let erstes_kind = self.sitzung.projekt.ordner_kinder(&id).first().map(|s| s.id.clone());
                if self.sitzung.projekt.ordner_aufloesen(&id) {
                    if let Some(k) = erstes_kind {
                        self.auswahl.spur_setzen(k);
                    } else {
                        self.auswahl_bereinigen();
                    }
                }
            }
            Aktion::SpurEinfrieren { spur, mit_effekten } => self.spur_einfrieren(&spur, mit_effekten),
            Aktion::SpurAuftauen(spur) => {
                if let Some(s) = self.sitzung.projekt.spur_mut(&spur)
                    && s.eingefroren.take().is_some()
                {
                    let name = s.name.clone();
                    self.melden(format!("Spur „{name}“ aufgetaut"), false);
                }
            }
            Aktion::Sampler(a) => self.sampler_aktion(a, ctx),
        }
    }

    /// OSY-32: Spur offline als 32-Bit-WAV rendern, ins Projektspeicher-Objektlager importieren
    /// und `Spur::eingefroren` setzen. Sichert vorher die aktuellen Plugin-Zustände, damit
    /// sowohl das Einfrieren als auch das spätere Auftauen exakt denselben Stand verwenden.
    fn spur_einfrieren(&mut self, spur_id: &str, mit_effekten: bool) {
        if let Some(e) = &self.engine {
            for (id, bytes) in e.gesicherte_plugin_zustaende() {
                let _ = self.sitzung.zustand_ablegen(&id, &bytes);
            }
        }
        let sr = if self.status.abtastrate > 0 { self.status.abtastrate } else { 48_000 };
        let tmp = self.sitzung.ordner().join(format!(".freeze-{}.wav", osynth_modell::neue_id("frz")));
        let quelle = self.sitzung.sample_quelle();
        let erg = Engine::spur_einfrieren(&self.sitzung.projekt, spur_id, &*quelle, &tmp, sr, mit_effekten, 2.0, &mut |_| {});
        let (start_schlaege, ende_schlaege) = match erg {
            Ok(v) => v,
            Err(e) => {
                let _ = std::fs::remove_file(&tmp);
                self.melden(format!("Einfrieren: {e}"), true);
                return;
            }
        };
        let info = self.sitzung.sample_importieren(&tmp);
        let _ = std::fs::remove_file(&tmp);
        let info = match info {
            Ok(i) => i,
            Err(e) => {
                self.melden(format!("Einfrieren: {e}"), true);
                return;
            }
        };
        if let Some(s) = self.sitzung.projekt.spur_mut(spur_id) {
            s.eingefroren = Some(osynth_modell::Eingefroren {
                sample: info.sample,
                start_schlaege,
                ende_schlaege,
                mit_effekten,
            });
            s.aufnahme = false;
            s.mithoeren = false;
            let name = s.name.clone();
            let art = if mit_effekten { "" } else { " (nur Instrument)" };
            self.melden(format!("Spur „{name}“ eingefroren{art}"), false);
        }
    }

    /// OSY-41: Beim Sichern laufender Fremd-Plugins erst frische Zustände holen (wie Strg+S).
    fn preset_aktion_anstossen(&mut self, a: crate::presets::PresetAktion, ctx: &egui::Context) {
        use crate::presets::PresetAktion;
        let offen: Vec<String> = match &a {
            PresetAktion::GeraetSichern { plugin_id, .. } => self
                .sitzung
                .projekt
                .plugins()
                .filter(|(_, g)| g.id == *plugin_id && g.eigen.is_none())
                .filter(|(_, g)| self.status.plugins.iter().any(|(pid, z)| pid == &g.id && *z == PluginZustand::Laeuft))
                .map(|(_, g)| g.id.clone())
                .collect(),
            PresetAktion::KetteSichern { kanal, .. } => crate::mixer::kanal(&self.sitzung.projekt, kanal)
                .map(|k| {
                    k.geraete
                        .iter()
                        .filter(|g| g.eigen.is_none() && self.status.plugins.iter().any(|(pid, z)| pid == &g.id && *z == PluginZustand::Laeuft))
                        .map(|g| g.id.clone())
                        .collect()
                })
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        if !offen.is_empty() && self.engine.is_some() {
            self.befehl(Befehl::PluginZustaendeHolen);
            self.preset_wartet = Some(crate::plugin_zustaende::Warten::neu(a, offen));
        } else {
            self.preset_aktion(a, ctx);
        }
    }

    fn preset_pruefen(&mut self, ctx: &egui::Context) {
        if !self.preset_wartet.as_ref().is_some_and(|w| w.fertig()) {
            return;
        }
        if let Some(w) = self.preset_wartet.take() {
            self.preset_aktion(w.danach, ctx);
        }
    }

    /// OSY-96: Alt+Ziehen eines laufenden Fremd-Plugins holt erst seinen aktuellen Zustand
    /// (`Befehl::PluginZustaendeHolen`), bevor die Kopie angelegt wird.
    fn insert_kopie_anstossen(&mut self, a: crate::mixer::InsertKopieAuftrag, ctx: &egui::Context) {
        let fremd_laeuft = !self.demo
            && self.engine.is_some()
            && crate::mixer::kanal(&self.sitzung.projekt, &a.quelle)
                .and_then(|k| k.geraete.iter().find(|g| g.id == a.plugin_id))
                .is_some_and(|g| {
                    g.eigen.is_none()
                        && self.status.plugins.iter().any(|(pid, z)| pid == &g.id && *z == PluginZustand::Laeuft)
                });
        if fremd_laeuft {
            let pid = a.plugin_id.clone();
            self.befehl(Befehl::PluginZustaendeHolen);
            self.insert_kopie_wartet.push(crate::plugin_zustaende::Warten::neu(a, vec![pid]));
            ctx.request_repaint_after(Duration::from_millis(16));
        } else if let Some((_, idx)) = crate::mixer::insert_kopieren(&mut self.sitzung.projekt, &a.quelle, &a.plugin_id, &a.ziel, a.vor) {
            crate::mixer::insert_scroll_zeigen(ctx, a.ziel.pegel_id(), idx, a.sichtbar);
        }
    }

    fn insert_kopie_pruefen(&mut self, ctx: &egui::Context) {
        if self.insert_kopie_wartet.is_empty() {
            return;
        }
        let mut fertig = Vec::new();
        let mut rest = Vec::new();
        for w in self.insert_kopie_wartet.drain(..) {
            if w.fertig() {
                fertig.push(w.danach);
            } else {
                rest.push(w);
            }
        }
        self.insert_kopie_wartet = rest;
        if !self.insert_kopie_wartet.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
        for a in fertig {
            if let Some((_, idx)) = crate::mixer::insert_kopieren(&mut self.sitzung.projekt, &a.quelle, &a.plugin_id, &a.ziel, a.vor) {
                crate::mixer::insert_scroll_zeigen(ctx, a.ziel.pegel_id(), idx, a.sichtbar);
            }
        }
    }

    /// OSY-120: Plugin entfernen oder ersetzen (Alt+Klick / Rechtsklick). Läuft ein fremdes
    /// Plugin, holt OSYNTH erst seinen aktuellen Zustand und übernimmt ihn in den vorherigen
    /// Undo-Stand, damit Strg+Z den Zustand mit wiederherstellt.
    fn insert_entfernen_anstossen(&mut self, a: crate::mixer::InsertEntfernenAuftrag, ctx: &egui::Context) {
        let fremd_laeuft = !self.demo
            && self.engine.is_some()
            && crate::mixer::kanal(&self.sitzung.projekt, &a.kanal)
                .and_then(|k| k.geraete.iter().find(|g| g.id == a.plugin_id))
                .is_some_and(|g| g.eigen.is_none() && self.status.plugins.iter().any(|(pid, z)| pid == &g.id && *z == PluginZustand::Laeuft));
        if fremd_laeuft {
            let pid = a.plugin_id.clone();
            self.befehl(Befehl::PluginZustaendeHolen);
            self.insert_entfernen_wartet.push(crate::plugin_zustaende::Warten::neu(a, vec![pid]));
            ctx.request_repaint_after(Duration::from_millis(16));
        } else {
            self.insert_entfernen_ausfuehren(&a, ctx);
        }
    }

    fn insert_entfernen_pruefen(&mut self, ctx: &egui::Context) {
        if self.insert_entfernen_wartet.is_empty() {
            return;
        }
        let mut fertig = Vec::new();
        let mut rest = Vec::new();
        for w in self.insert_entfernen_wartet.drain(..) {
            if w.fertig() {
                fertig.push(w.danach);
            } else {
                rest.push(w);
            }
        }
        self.insert_entfernen_wartet = rest;
        if !self.insert_entfernen_wartet.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
        for a in fertig {
            self.insert_entfernen_ausfuehren(&a, ctx);
        }
    }

    fn insert_entfernen_ausfuehren(&mut self, a: &crate::mixer::InsertEntfernenAuftrag, ctx: &egui::Context) {
        if let Some(neu_id) = crate::mixer::insert_entfernen_oder_ersetzen(&mut self.sitzung.projekt, a)
            && a.ersetzen.as_ref().is_some_and(|info| info.format == osynth_modell::PluginFormat::Eigen)
        {
            a.kanal.auswaehlen(&mut self.auswahl);
            self.eigen_in_geraeten_zeigen(ctx, &neu_id);
        }
    }

    /// OSY-41: Presets einzelner Geräte und kompletter Geräte-Ketten sichern, laden, löschen.
    fn preset_aktion(&mut self, a: crate::presets::PresetAktion, ctx: &egui::Context) {
        use crate::presets::{self, PresetAktion};
        match a {
            PresetAktion::GeraetSichern { plugin_id, name } => {
                let Some(pl) = self.sitzung.projekt.plugins().find(|(_, p)| p.id == plugin_id).map(|(_, p)| p.clone()) else {
                    return;
                };
                let bytes = pl.zustand.as_ref().and_then(|z| self.sitzung.zustand_laden(z).ok());
                match presets::geraet_sichern(&pl, &name, bytes.as_deref()) {
                    Ok(_) => {
                        presets::aktives_preset_setzen(ctx, &plugin_id, Some(name.clone()));
                        self.melden(format!("Preset „{name}“ gesichert"), false);
                    }
                    Err(e) => self.melden(format!("Preset: {e}"), true),
                }
            }
            PresetAktion::GeraetLaden { plugin_id, name } => {
                let Some(pl_snap) = self.sitzung.projekt.plugins().find(|(_, p)| p.id == plugin_id).map(|(_, p)| p.clone()) else {
                    return;
                };
                match presets::geraet_laden(&pl_snap, &name) {
                    Ok(preset) => {
                        let mut zustand_bytes: Option<Vec<u8>> = None;
                        if let Some(b64) = &preset.zustand_b64 {
                            match presets::base64_dekodieren(b64) {
                                Ok(b) => zustand_bytes = Some(b),
                                Err(e) => {
                                    self.melden(format!("Preset: {e}"), true);
                                    return;
                                }
                            }
                        }
                        if let Some(pl) = self.plugin_mut(&plugin_id) {
                            if let Some(eigen) = &preset.eigen {
                                pl.eigen = Some(eigen.clone());
                            }
                            if !preset.makros.is_empty() {
                                pl.makros = preset.makros.clone();
                            }
                        }
                        if let Some(bytes) = zustand_bytes {
                            if let Err(e) = self.sitzung.zustand_ablegen(&plugin_id, &bytes) {
                                self.melden(format!("Preset: {e}"), true);
                                return;
                            }
                        }
                        presets::aktives_preset_setzen(ctx, &plugin_id, Some(name.clone()));
                        self.melden(format!("Preset „{name}“ geladen"), false);
                    }
                    Err(e) => self.melden(format!("Preset: {e}"), true),
                }
            }
            PresetAktion::GeraetLoeschen { plugin_id, name } => {
                let Some(pl) = self.sitzung.projekt.plugins().find(|(_, p)| p.id == plugin_id).map(|(_, p)| p.clone()) else {
                    return;
                };
                match presets::geraet_loeschen(&pl, &name) {
                    Ok(()) => {
                        if presets::aktives_preset(ctx, &plugin_id).as_deref() == Some(name.as_str()) {
                            presets::aktives_preset_setzen(ctx, &plugin_id, None);
                        }
                        self.melden(format!("Preset „{name}“ gelöscht"), false);
                    }
                    Err(e) => self.melden(format!("Preset: {e}"), true),
                }
            }
            PresetAktion::KetteSichern { kanal, name } => {
                let Some(k) = crate::mixer::kanal(&self.sitzung.projekt, &kanal).cloned() else { return };
                match presets::kette_sichern(&name, &k, |pl| pl.zustand.as_ref().and_then(|z| self.sitzung.zustand_laden(z).ok())) {
                    Ok(_) => self.melden(format!("Geräte-Kette „{name}“ gesichert"), false),
                    Err(e) => self.melden(format!("Geräte-Kette: {e}"), true),
                }
            }
            PresetAktion::KetteLaden { kanal, name, anhaengen } => match presets::kette_laden(&name) {
                Ok(kette) => {
                    let mut abzulegen: Vec<(String, Vec<u8>)> = Vec::new();
                    let ergebnis = if let Some(k) = crate::mixer::kanal_mut(&mut self.sitzung.projekt, &kanal) {
                        presets::kette_anwenden(&kette, k, anhaengen, |id, bytes| {
                            abzulegen.push((id.to_string(), bytes.to_vec()));
                            Ok(())
                        })
                    } else {
                        Err("Kanal nicht gefunden".into())
                    };
                    match ergebnis {
                        Ok(n) => {
                            for (id, bytes) in abzulegen {
                                if let Err(e) = self.sitzung.zustand_ablegen(&id, &bytes) {
                                    self.melden(format!("Geräte-Kette: {e}"), true);
                                    return;
                                }
                            }
                            self.melden(format!("Geräte-Kette „{name}“ geladen ({n} Geräte)"), false);
                        }
                        Err(e) => self.melden(format!("Geräte-Kette: {e}"), true),
                    }
                }
                Err(e) => self.melden(format!("Geräte-Kette: {e}"), true),
            },
            PresetAktion::KetteLoeschen { name } => match presets::kette_loeschen(&name) {
                Ok(()) => self.melden(format!("Geräte-Kette „{name}“ gelöscht"), false),
                Err(e) => self.melden(format!("Geräte-Kette: {e}"), true),
            },
        }
    }

    fn plugin_mut(&mut self, plugin_id: &str) -> Option<&mut osynth_modell::Plugin> {
        let p = &mut self.sitzung.projekt;
        for s in &mut p.spuren {
            if let Some(g) = s.kanal.geraete.iter_mut().find(|g| g.id == plugin_id) {
                return Some(g);
            }
            if let Some(kit) = &mut s.drumkit {
                for kl in &mut kit.klaenge {
                    if let Some(g) = kl.kanal.geraete.iter_mut().find(|g| g.id == plugin_id) {
                        return Some(g);
                    }
                }
            }
            for na in &mut s.neben_ausgaenge {
                if let Some(g) = na.kanal.geraete.iter_mut().find(|g| g.id == plugin_id) {
                    return Some(g);
                }
            }
        }
        for b in &mut p.busse {
            if let Some(g) = b.kanal.geraete.iter_mut().find(|g| g.id == plugin_id) {
                return Some(g);
            }
        }
        p.master.geraete.iter_mut().find(|g| g.id == plugin_id)
    }

    fn auswahl_bereinigen(&mut self) {
        let p = &self.sitzung.projekt;
        if self.auswahl.clips.len() > 8 {
            let clip_ids: std::collections::HashSet<&str> =
                p.spuren.iter().flat_map(|s| s.clips.iter().map(|c| c.id.as_str())).collect();
            self.auswahl.clips.retain(|id| clip_ids.contains(id.as_str()));
        } else {
            self.auswahl.clips.retain(|id| b::clip(p, id).is_some());
        }
        if self.auswahl.spuren.len() > 8 {
            let spur_ids: std::collections::HashSet<&str> = p.spuren.iter().map(|s| s.id.as_str()).collect();
            self.auswahl.spuren.retain(|id| spur_ids.contains(id.as_str()));
        } else {
            self.auswahl.spuren.retain(|id| p.spur(id).is_some());
        }
        if self.auswahl.spur.as_deref().is_some_and(|id| p.spur(id).is_none()) {
            self.auswahl.spur = self.auswahl.spuren.first().cloned();
        }
        if let Some((spur, klang)) = &self.auswahl.kit_zeile
            && (self.auswahl.spur.as_deref() != Some(spur.as_str()) || p.kit_klang(spur, klang).is_none())
        {
            self.auswahl.kit_zeile = None;
        }
        if let Some((spur, aus)) = &self.auswahl.neben_ausgang
            && (self.auswahl.spur.as_deref() != Some(spur.as_str()) || p.neben_ausgang(spur, aus).is_none())
        {
            self.auswahl.neben_ausgang = None;
        }
        if self.roll.clip.as_deref().is_some_and(|id| b::clip(p, id).is_none()) {
            self.roll.clip = None;
        }
        if let Some(id) = &self.roll.clip
            && let Some(ClipInhalt::Midi(m)) = b::clip(p, id).map(|c| &c.inhalt)
        {
            self.roll.auswahl.retain(|&i| i < m.noten.len());
        }
    }

    // -------------------------------------------------------------------------------------
    // Tastenkürzel
    // -------------------------------------------------------------------------------------

    /// Bereich, auf den C den Cycle setzt (OSY-52): Hat der Editor unten den Fokus, die
    /// gewählten Noten, ohne Notenauswahl (oder im Audio-Editor) der Clip im Editor; sonst
    /// die gewählten Clips im Arrangement. `None` = keine Auswahl, C schaltet nur.
    fn cycle_bereich(&self) -> Option<(f64, f64)> {
        let p = &self.sitzung.projekt;
        let editor = self.fokus == Bereich::Unten && self.reiter == UntenReiter::Editor && !self.unten_zu;
        if editor && let Some(id) = self.roll.clip.as_deref() {
            return crate::cycle::bereich_noten(p, id, &self.roll.auswahl).or_else(|| crate::cycle::bereich_clips(p, &[id.to_string()]));
        }
        crate::cycle::bereich_clips(p, &self.auswahl.clips)
    }

    fn tasten(&mut self, ctx: &egui::Context, aktionen: &mut Vec<Aktion>) {
        // offener Dialog: keine Kürzel (Leertaste soll dort nicht abspielen)
        if self.einst_dialog.offen || self.kuerzel_overlay.offen || self.export.offen || self.tempo_frage.is_some() || self.oeffnen_fehler.is_some() || self.sitzung.wiederherstellbar().is_some() {
            return;
        }
        // Rückfrage „Bus löschen“ (af-41): Eingabe und Esc gehören dem Dialog
        if crate::bus_frage::offen(ctx).is_some() {
            return;
        }
        // offenes Werkzeugmenü (OSY-54): Buchstaben wählen dort ein Werkzeug
        if self.arr.werkzeugmenue_offen() {
            return;
        }
        for t in tasten::abholen(ctx) {
            let st = &self.status;
            let zk = self.sitzung.projekt.zeitkarte();
            match t {
                // Marquee (OSY-54, Logic): spielt den Bereich und stoppt an seinem Ende
                Taste::PlayStop if !st.spielt && self.arr.marquee_bereich().is_some() => {
                    let (a, e) = self.arr.marquee_bereich().unwrap_or_default();
                    aktionen.push(Aktion::Engine(Befehl::Springen(a)));
                    aktionen.push(Aktion::Engine(Befehl::Abspielen));
                    self.werkzeug_lauf.bereich_ende = Some(e);
                    self.werkzeug_lauf.bereich_lief = false;
                }
                Taste::PlayStop => aktionen.push(Aktion::Engine(if st.spielt { Befehl::Stop } else { Befehl::Abspielen })),
                Taste::Aufnahme => aktionen.push(Aktion::Engine(if st.nimmt_auf { Befehl::Stop } else { Befehl::Aufnahme })),
                Taste::Cycle => {
                    // Marquee-Bereich (OSY-54) vor gewählten Clips/Noten (OSY-52), sonst Schalter;
                    // liegt der Cycle schon genau dort, schaltet C ihn aus
                    let bereich = self.arr.marquee_bereich().or_else(|| self.cycle_bereich());
                    crate::cycle::taste_c(&mut self.sitzung.projekt.loop_bereich, bereich);
                }
                Taste::Metronom => self.sitzung.projekt.metronom.an = !self.sitzung.projekt.metronom.an,
                // A blendet die Unterspuren der Automation ein und aus (OSY-21, Logic)
                Taste::Automation => self.arr.automation_mut().umschalten(),
                Taste::ZumAnfang => aktionen.push(Aktion::Engine(Befehl::Springen(0.0))),
                Taste::TaktZurueck => aktionen.push(Aktion::Engine(Befehl::Springen(raster::takt_zurueck(st.position, &zk)))),
                Taste::TaktVor => aktionen.push(Aktion::Engine(Befehl::Springen(raster::takt_vor(st.position, &zk)))),
                Taste::MarkerZurueck => {
                    if let Some(ziel) = b::marker_ziel(&self.sitzung.projekt.marker, st.position, false) {
                        aktionen.push(Aktion::Engine(Befehl::Springen(ziel)));
                    }
                }
                Taste::MarkerVor => {
                    if let Some(ziel) = b::marker_ziel(&self.sitzung.projekt.marker, st.position, true) {
                        aktionen.push(Aktion::Engine(Befehl::Springen(ziel)));
                    }
                }
                Taste::SpurStumm => {
                    let ids = self.auswahl.gewaehlte_spuren();
                    if !ids.is_empty() {
                        let ziel = ids.iter().filter_map(|id| self.sitzung.projekt.spur(id)).any(|s| !s.kanal.stumm);
                        for id in &ids {
                            if let Some(s) = self.sitzung.projekt.spur_mut(id) {
                                s.kanal.stumm = ziel;
                                crate::automation::regler::stumm_geklickt(ctx, id, ziel);
                            }
                        }
                    } else if let Some(bid) = self.auswahl.bus.clone()
                        && let Some(bus) = self.sitzung.projekt.busse.iter_mut().find(|b| b.id == bid)
                    {
                        bus.kanal.stumm = !bus.kanal.stumm;
                    }
                }
                Taste::SpurSolo => {
                    let ids = self.auswahl.gewaehlte_spuren();
                    if !ids.is_empty() {
                        let ziel = ids.iter().filter_map(|id| self.sitzung.projekt.spur(id)).any(|s| !s.kanal.solo);
                        for id in &ids {
                            if let Some(s) = self.sitzung.projekt.spur_mut(id) {
                                s.kanal.solo = ziel;
                            }
                        }
                    } else if let Some(bid) = self.auswahl.bus.clone()
                        && let Some(bus) = self.sitzung.projekt.busse.iter_mut().find(|b| b.id == bid)
                    {
                        bus.kanal.solo = !bus.kanal.solo;
                    }
                }
                Taste::SpurAufnahme => {
                    let ids = self.auswahl.gewaehlte_spuren();
                    let ziel = ids
                        .iter()
                        .filter_map(|id| self.sitzung.projekt.spur(id))
                        .filter(|s| !s.ist_ordner() && !s.ist_eingefroren())
                        .any(|s| !s.aufnahme);
                    for id in &ids {
                        if let Some(s) = self.sitzung.projekt.spur_mut(id)
                            && !s.ist_ordner()
                            && !s.ist_eingefroren()
                        {
                            s.aufnahme = ziel;
                        }
                    }
                }
                Taste::Sichern => aktionen.push(Aktion::Sichern(None)),
                Taste::Rueckgaengig => aktionen.push(Aktion::Rueckgaengig),
                Taste::Wiederholen => aktionen.push(Aktion::Wiederholen),
                Taste::Export => aktionen.push(Aktion::ExportDialog),
                Taste::AudioImportieren => aktionen.push(Aktion::AudioImportieren { spur: None, position: st.position }),
                Taste::Oeffnen => aktionen.push(Aktion::ProjektOeffnen),
                Taste::Neu => aktionen.push(Aktion::NeuesProjekt),
                Taste::Beenden => self.beenden_anstossen(),
                Taste::Einstellungen => aktionen.push(Aktion::Einstellungen(None)),
                Taste::KuerzelUebersicht => self.kuerzel_overlay.umschalten(),
                Taste::Inspektor => self.inspektor.offen = !self.inspektor.offen,
                Taste::Mixer | Taste::Geraete | Taste::Editor | Taste::Pianoroll => {
                    let r = match t {
                        Taste::Mixer => UntenReiter::Mixer,
                        Taste::Geraete => UntenReiter::Geraete,
                        Taste::Editor | Taste::Pianoroll => UntenReiter::Editor,
                        _ => unreachable!(),
                    };
                    // OSY-121: X (Mixer), D (Geräte), E (Editor), P (Pianoroll) blenden ein und aus.
                    // Ist der Editor schon offen, aber ein anderer Clip gewählt, wechselt E/P zu ihm.
                    let ziel_clip = if r == UntenReiter::Editor {
                        self.auswahl.clips.first().cloned().or_else(|| {
                            self.auswahl
                                .spur
                                .as_deref()
                                .and_then(|sid| self.sitzung.projekt.spur(sid))
                                .and_then(|s| s.clips.first())
                                .map(|c| c.id.clone())
                        })
                    } else {
                        None
                    };
                    let clip_wechseln = r == UntenReiter::Editor
                        && ziel_clip.as_deref().is_some()
                        && ziel_clip.as_deref() != self.roll.clip.as_deref();
                    if self.reiter == r && !self.unten_zu && !clip_wechseln {
                        self.unten_zu = true;
                    } else {
                        self.reiter = r;
                        self.unten_zu = false;
                        if let Some(id) = ziel_clip {
                            self.roll.oeffnen(&id);
                        }
                    }
                }
                Taste::SpurStapel => {
                    let ids = self.auswahl.gewaehlte_spuren();
                    if !ids.is_empty() {
                        aktionen.push(Aktion::OrdnerAnlegen { spuren: ids, art: osynth_modell::OrdnerArt::SummenStapel });
                    }
                }
                Taste::SpurDuplizieren => aktionen.push(Aktion::SpurDuplizieren { spur: self.auswahl.spur.clone(), mit_clips: false }),
                // OSY-53: Strg+Rücktaste löscht die ausgewählte Spur, auch mit gewählten Clips
                Taste::SpurLoeschen => aktionen.push(Aktion::SpurLoeschen { spur: self.auswahl.spur.clone() }),
                Taste::GlobaleSpuren => self.arr.tempospur.umschalten(),
                Taste::SpurenVerstecken => self.arr.verstecken_umschalten(&mut self.sitzung.projekt),
                // Entf löscht einen gewählten Tempopunkt (OSY-23), vor Clips und Spuren
                Taste::Loeschen if self.arr.tempospur.loeschen(&mut self.sitzung.projekt) => {}
                Taste::Loeschen if self.entf_loescht_spur() => aktionen.push(Aktion::SpurLoeschen { spur: self.auswahl.spur.clone() }),
                // Entf im Mixer löscht einen ausgewählten Bus (OSY-12)
                Taste::Loeschen
                    if self.fokus == Bereich::Unten
                        && self.reiter == UntenReiter::Mixer
                        && !self.unten_zu
                        && crate::bus_frage::entf(ctx, &mut self.sitzung.projekt, &mut self.auswahl) => {}
                Taste::Abbrechen if st.vorhoeren.is_some() => {
                    aktionen.push(Aktion::Engine(Befehl::VorhoerenStopp));
                    self.leiste.vorhoeren_gestoppt();
                }
                Taste::Hoch if self.fokus == Bereich::Leiste && self.leiste.navigieren(-1, &self.sitzung, aktionen) => {}
                Taste::Runter if self.fokus == Bereich::Leiste && self.leiste.navigieren(1, &self.sitzung, aktionen) => {}
                andere => {
                    let editor = self.fokus == Bereich::Unten && self.reiter == UntenReiter::Editor && !self.unten_zu;
                    let midi = self.roll.clip.as_deref().and_then(|id| b::clip(&self.sitzung.projekt, id)).is_some_and(|c| matches!(c.inhalt, ClipInhalt::Midi(_)));
                    // OSY-26: hat der Step-Sequencer den Fokus, gehen die Kürzel an ihn
                    let muster = self.roll.clip.clone().filter(|id| editor && b::clip(&self.sitzung.projekt, id).is_some_and(|c| matches!(c.inhalt, ClipInhalt::Muster(_))));
                    if let Some(id) = muster {
                        self.steps.taste(andere, &mut self.sitzung.projekt, &id);
                    } else if andere == Taste::Abbrechen && crate::mixer::insert_ziehen_abbrechen(ctx) {
                        // laufenden Insert-Zug im Mixer abbrechen, Clip-Auswahl bleibt erhalten
                    } else if tasten::weiche(editor, midi) == tasten::Weiche::Editor {
                        // wie im Arrangement: Text in die System-Zwischenablage, sonst liefert
                        // egui-winit Strg+V nicht als Ereignis
                        let n = self.roll.auswahl.len();
                        if matches!(andere, Taste::Kopieren | Taste::Ausschneiden) && n > 0 {
                            ctx.copy_text(if n == 1 { "OSYNTH: 1 Note".into() } else { format!("OSYNTH: {n} Noten") });
                        }
                        self.roll.taste(andere, &mut self.sitzung.projekt, st.position);
                    } else if andere == Taste::Abbrechen {
                        self.auswahl.clips.clear();
                        self.arr.marquee_aufheben();
                    } else if editor
                        && !midi
                        && self.auswahl.clips.is_empty()
                        && matches!(andere, Taste::OktaveHoch | Taste::OktaveRunter | Taste::HalbtonHoch | Taste::HalbtonRunter)
                        && let Some(id) = self.roll.clip.clone()
                    {
                        // OSY-123: im Audio-Editor ohne Clip-Auswahl den offenen Audioclip transponieren
                        let d = match andere {
                            Taste::OktaveHoch => 12,
                            Taste::OktaveRunter => -12,
                            Taste::HalbtonHoch => 1,
                            Taste::HalbtonRunter => -1,
                            _ => 0,
                        };
                        b::clips_transponieren(&mut self.sitzung.projekt, &[id], d);
                    } else if andere == Taste::ClipKleben {
                        if self.auswahl.clips.len() >= 2 {
                            let g = crate::arrangement::werkzeuge::kleben(&mut self.sitzung.projekt, &self.auswahl.clips);
                            if !g.neu.is_empty() {
                                self.auswahl.clips = g.neu;
                            }
                            for ids in g.rendern {
                                aktionen.push(Aktion::AudioKleben(ids));
                            }
                        }
                    } else {
                        let pos = st.position;
                        crate::spuren::zwischenablage_melden(ctx, andere, &self.auswahl);
                        if self.arr.marquee_bereich().is_some() && matches!(andere, Taste::Kopieren | Taste::Ausschneiden) {
                            ctx.copy_text("OSYNTH: Bereich".into());
                        }
                        self.arr.taste(andere, &mut self.sitzung.projekt, &mut self.auswahl, pos);
                    }
                }
            }
        }
    }

    // -------------------------------------------------------------------------------------
    // Unterer Bereich: Reiter Mixer · Geräte · Editor
    // -------------------------------------------------------------------------------------

    fn unten(&mut self, ui: &mut egui::Ui, rect: Rect, aktionen: &mut Vec<Aktion>) {
        let p = ui.painter().with_clip_rect(rect);
        let ppp = p.pixels_per_point();
        let rl = theme::RADIUS_L as u8;
        p.rect_filled(rect, theme::ecke_l(), theme::panel());
        let innen = rect.shrink(theme::linie(ppp));
        let kopf = Rect::from_min_size(innen.min, vec2(innen.width(), theme::WERKZEUG_H));
        p.rect_filled(kopf, CornerRadius { nw: rl, ne: rl, sw: 0, se: 0 }, theme::head());
        malen::hstrich(&p, kopf.min.x, kopf.max.x, kopf.max.y - theme::linie(ppp), theme::line());
        let cy = kopf.center().y;
        let reiter = [UntenReiter::Mixer, UntenReiter::Geraete, UntenReiter::Editor];
        let segs: Vec<Segment> = ["Mixer", "Geräte", "Editor"]
            .iter()
            .zip(reiter)
            .map(|(n, r)| {
                let k = match r {
                    UntenReiter::Mixer => format!("Mixer ({})", tasten::text(Taste::Mixer)),
                    UntenReiter::Geraete => format!("Geräte ({})", tasten::text(Taste::Geraete)),
                    UntenReiter::Editor => format!("Editor ({} / {})", tasten::text(Taste::Editor), tasten::text(Taste::Pianoroll)),
                };
                Segment::text(*n).an(self.reiter == r && !self.unten_zu).tipp(k)
            })
            .collect();
        let (rs, gr) = malen::grp(ui, Id::unique("unten-reiter"), pos2(kopf.min.x + theme::abstand::L, cy), GrpArt::Klein, &segs);
        for (i, r) in reiter.into_iter().enumerate() {
            if rs[i].clicked() {
                if self.reiter == r && !self.unten_zu {
                    self.unten_zu = true;
                } else {
                    self.reiter = r;
                    self.unten_zu = false;
                    if r == UntenReiter::Editor {
                        if let Some(id) = self.auswahl.clips.first().cloned() {
                            self.roll.oeffnen(&id);
                        } else if self.roll.clip.is_none()
                            && let Some(id) = self
                                .auswahl
                                .spur
                                .as_deref()
                                .and_then(|sid| self.sitzung.projekt.spur(sid))
                                .and_then(|s| s.clips.first())
                                .map(|c| c.id.clone())
                        {
                            self.roll.oeffnen(&id);
                        }
                    }
                }
            }
        }
        let info_x = gr.max.x + theme::abstand::L;
        let info_r = Rect::from_min_max(pos2(info_x, kopf.min.y), pos2(kopf.max.x - theme::abstand::L, kopf.max.y));
        let projekt = &mut self.sitzung.projekt;
        match self.reiter {
            UntenReiter::Mixer => {
                // Inhalt der Kopfzeile kommt von C2
                p.text(pos2(info_x, cy), Align2::LEFT_CENTER, crate::mixer::kopf_info(projekt), theme::schrift(theme::FS_BASIS), theme::t_2());
                let rechts = Rect::from_min_max(pos2(info_x, kopf.min.y), pos2(kopf.max.x - theme::abstand::L, kopf.max.y));
                let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(rechts).layout(egui::Layout::right_to_left(egui::Align::Center)));
                if let Some(bus) = crate::mixer::kopf_rechts(&mut kind, projekt) {
                    self.auswahl.bus = Some(bus);
                }
            }
            UntenReiter::Geraete => {
                if let Some((name, rest)) = crate::geraete::kopf_info(projekt, &self.auswahl) {
                    let nb = malen::textbreite(&p, &name, theme::schrift_semibold(theme::FS_BASIS));
                    p.text(pos2(info_x, cy), Align2::LEFT_CENTER, &name, theme::schrift_semibold(theme::FS_BASIS), theme::t_hi());
                    p.text(pos2(info_x + nb, cy), Align2::LEFT_CENTER, format!(" · {rest}"), theme::schrift(theme::FS_BASIS), theme::t_2());
                }
                let rechts = Rect::from_min_max(pos2(info_x, kopf.min.y), pos2(kopf.max.x - theme::abstand::L, kopf.max.y));
                let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(rechts).layout(egui::Layout::right_to_left(egui::Align::Center)));
                crate::presets::ketten_knopf(&mut kind, projekt, &self.auswahl);
            }
            UntenReiter::Editor => {
                let audio = self.roll.clip.as_deref().and_then(|id| b::clip(projekt, id)).is_some_and(|c| matches!(c.inhalt, ClipInhalt::Audio(_)));
                let muster = self.roll.clip.as_deref().and_then(|id| b::clip(projekt, id)).is_some_and(|c| matches!(c.inhalt, ClipInhalt::Muster(_)));
                if audio {
                    let id = self.roll.clip.clone().unwrap();
                    self.audio.kopfleiste(ui, info_r, projekt, &id, &self.auswahl.clips);
                } else if muster {
                    // OSY-26: Step-Sequencer; OSY-27: dazu der Schalter „Drummer“ bzw. dessen Knöpfe
                    let id = self.roll.clip.clone().unwrap();
                    self.drummer.kopfleiste(ui, info_r, projekt, &id, &mut self.steps, self.leiste.drummer.gewaehlt, aktionen);
                } else {
                    self.roll.kopfleiste(ui, info_r, projekt);
                }
            }
        }

        let inhalt = Rect::from_min_max(pos2(innen.min.x, kopf.max.y), innen.max);
        self.steps.ausgeblendet();
        // st-m-05: Note-Aus einer angespielten Zeile, auch wenn der Step-Sequencer nicht zu sehen ist
        self.steps.anhoeren_pflegen(ui.ctx(), aktionen);
        if !self.unten_zu && inhalt.height() > 4.0 {
            let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(inhalt).id_salt(("unten", self.reiter as u8)));
            kind.set_clip_rect(inhalt.intersect(ui.clip_rect()));
            let projekt = &mut self.sitzung.projekt;
            match (self.reiter, &self.engine) {
                (UntenReiter::Editor, _) => {
                    let id = self.roll.clip.clone();
                    let audio = id.as_deref().and_then(|id| b::clip(projekt, id)).is_some_and(|c| matches!(c.inhalt, ClipInhalt::Audio(_)));
                    let muster = id.as_deref().and_then(|id| b::clip(projekt, id)).is_some_and(|c| matches!(c.inhalt, ClipInhalt::Muster(_)));
                    if muster {
                        // OSY-26: Step-Sequencer für Muster-Clips
                        let mut projekt = std::mem::replace(&mut self.sitzung.projekt, Projekt::neu("", 120.0));
                        // OSY-27: links der Drummer, wenn er das Muster schreibt; rechts die Steps
                        let inhalt = self.drummer.zeichnen(&mut kind, inhalt, &mut projekt, &self.status, id.as_deref().unwrap(), &mut self.steps, aktionen);
                        let d = crate::steps::StepDaten { projekt: &mut projekt, status: &self.status, aktionen, extern_ziehen: self.dnd_pos };
                        self.steps.zeichnen(&mut kind, inhalt, d, id.as_deref().unwrap());
                        self.sitzung.projekt = projekt;
                    } else if audio {
                        let mut projekt = std::mem::replace(&mut self.sitzung.projekt, Projekt::neu("", 120.0));
                        let sitzung = &self.sitzung;
                        let pfad = |s: &osynth_modell::SampleVerweis| sitzung.sample_pfad(s);
                        self.audio.zeichnen(&mut kind, inhalt, &mut projekt, &self.status, id.as_deref().unwrap(), &mut self.wellen, &pfad, aktionen);
                        self.sitzung.projekt = projekt;
                    } else {
                        // ein Schalter „Mitlaufen“ für Arrangement und Pianoroll (OSY-3)
                        self.roll.folgen = self.arr.mitlaufen;
                        self.roll.zeichnen(&mut kind, inhalt, RollDaten { projekt, status: &self.status, aktionen });
                    }
                }
                (UntenReiter::Mixer, Some(e)) => crate::mixer::mixer(&mut kind, projekt, &self.status, e, &mut self.auswahl),
                (UntenReiter::Geraete, Some(e)) => crate::geraete::geraete(&mut kind, projekt, &self.status, e, &mut self.auswahl),
                (_, None) => {
                    p.text(inhalt.center(), Align2::CENTER_CENTER, "Ohne Audio-Engine nicht verfügbar", theme::schrift(theme::FS_BASIS), theme::t_3());
                }
            }
        }
        malen::panel_rand(&p, rect);
    }

    fn meldungen_zeichnen(&mut self, ui: &egui::Ui, unten_rechts: Pos2) {
        self.meldungen.retain(|m| m.seit.elapsed() < Duration::from_secs(if m.fehler { 10 } else { 4 }));
        let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("meldungen")));
        let ppp = p.pixels_per_point();
        let mut y = unten_rechts.y;
        let mut weg = None;
        let rl = theme::RADIUS_L as u8;
        // Einheitliche Breite für gestapelte Meldungen (keine zackige Treppe)
        let gestapelt = self.meldungen.len() > 1;
        let feste_b = 360.0f32;
        for (i, m) in self.meldungen.iter().enumerate().rev().take(4) {
            let font = theme::schrift(theme::FS_TEXT);
            let max_text_b = feste_b - theme::abstand::XL - theme::abstand::L;
            let g = p.layout(m.text.clone(), font, theme::t(), max_text_b);
            let b = if gestapelt { feste_b } else { (g.size().x + theme::abstand::XL + theme::abstand::L).clamp(180.0, feste_b) };
            let h = (g.size().y + 2.0 * theme::abstand::M).max(theme::H_L);
            let r = malen::px_rect(Rect::from_min_size(pos2(unten_rechts.x - b, y - h), vec2(b, h)), ppp);
            p.rect_filled(r, theme::ecke_l(), theme::head());
            p.rect_filled(
                Rect::from_min_size(r.min + vec2(theme::linie(ppp), theme::linie(ppp)), vec2(3.0, r.height() - 2.0 * theme::linie(ppp))),
                CornerRadius { nw: rl, sw: rl, ne: 0, se: 0 },
                if m.fehler { theme::red() } else { theme::green() },
            );
            malen::rahmen(&p, r, theme::RADIUS_L, theme::fenster_rand());
            p.galley(pos2(r.min.x + theme::abstand::XL, r.center().y - g.size().y / 2.0), g, theme::t());
            if ui.ctx().input(|inp| inp.pointer.primary_clicked() && inp.pointer.interact_pos().is_some_and(|q| r.contains(q))) {
                weg = Some(i);
            }
            y = r.min.y - theme::abstand::M;
        }
        if let Some(i) = weg {
            self.meldungen.remove(i);
        }
        if !self.meldungen.is_empty() {
            ui.ctx().request_repaint_after(Duration::from_millis(250));
        }
    }

    /// „Projekttempo auf 128 BPM setzen?“ (Steven: nachfragen wie Logic)
    fn tempo_frage_zeigen(&mut self, ctx: &egui::Context) {
        let Some((t, name)) = self.tempo_frage.clone() else { return };
        let mut antwort = None;
        let tt = theme::zahl(t, if t.fract() == 0.0 { 0 } else { 2 });
        egui::Modal::new(Id::unique("tempo-frage"))
            .frame(malen::dialog_rahmen())
            .backdrop_color(theme::SCHLEIER)
            .show(ctx, |ui| {
                ui.set_width(420.0);
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                if malen::dialog_kopf(ui, &format!("Projekttempo auf {tt} BPM setzen?"), Some("Tempo-Frage schließen")) {
                    antwort = Some(false);
                }
                egui::Frame::NONE.inner_margin(egui::Margin::same(theme::abstand::XL as i8)).show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(format!("„{name}“ ist in {tt} BPM. Das Projekt steht auf {} BPM; der Clip folgt dem Projekttempo so oder so.", theme::zahl(self.sitzung.projekt.tempo, 0)))
                            .font(theme::schrift(theme::FS_BASIS))
                            .color(theme::t_2()),
                    );
                });
                malen::dialog_fuss(ui, None, |ui| {
                    if malen::knopf(ui, "Ja", true).clicked() {
                        antwort = Some(true);
                    }
                    if malen::knopf(ui, "Nein", false).clicked() {
                        antwort = Some(false);
                    }
                });
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    antwort = Some(false);
                }
            });
        if let Some(ja) = antwort {
            if ja {
                let vorher = self.sitzung.projekt.zeitkarte();
                self.sitzung.projekt.tempo = t;
                crate::zeitfeld::clips_nachfuehren(&mut self.sitzung.projekt, &vorher);
            }
            self.tempo_frage = None;
        }
    }

    /// Stevens Entscheidung 20: „Ungesicherte Änderungen von heute 21:14 wiederherstellen?“
    fn wiederherstellen_frage(&mut self, ctx: &egui::Context) {
        let Some(w) = self.sitzung.wiederherstellbar() else { return };
        let mut antwort = None;
        egui::Modal::new(Id::unique("wiederherstellen-frage"))
            .frame(malen::dialog_rahmen())
            .backdrop_color(theme::SCHLEIER)
            .show(ctx, |ui| {
                ui.set_width(460.0);
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                let _ = malen::dialog_kopf(ui, &format!("Änderungen von {} wiederherstellen?", w.zeit), None);
                egui::Frame::NONE.inner_margin(egui::Margin::same(theme::abstand::XL as i8)).show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(theme::abstand::M, theme::abstand::S);
                    ui.label(egui::RichText::new("OSYNTH wurde beendet, ohne diese Änderungen als Version zu sichern.").font(theme::schrift(theme::FS_BASIS)).color(theme::t_2()));
                    ui.add_space(theme::abstand::XS);
                    for a in w.aenderungen.iter().take(6) {
                        ui.label(egui::RichText::new(format!("· {a}")).font(theme::schrift(theme::FS_TEXT)).color(theme::t()));
                    }
                    if w.aenderungen.len() > 6 {
                        ui.label(egui::RichText::new(format!("… und {} weitere", w.aenderungen.len() - 6)).font(theme::schrift(theme::FS_TEXT)).color(theme::t_3()));
                    }
                });
                malen::dialog_fuss(ui, None, |ui| {
                    if malen::knopf(ui, "Wiederherstellen", true).clicked() {
                        antwort = Some(true);
                    }
                    if malen::knopf(ui, "Letzte Version", false).clicked() {
                        antwort = Some(false);
                    }
                });
            });
        match antwort {
            Some(true) => {
                self.sitzung.autosicherung_uebernehmen();
                self.verlauf.zuruecksetzen(&self.sitzung.projekt);
                // die Plugins laufen schon mit der letzten Version: Zustände der Autosicherung setzen
                self.befehl(Befehl::PluginZustaendeUebernehmen);
            }
            Some(false) => {
                if let Err(e) = self.sitzung.autosicherung_verwerfen() {
                    self.melden(e, true);
                }
            }
            None => {}
        }
    }

    /// Projekt ließ sich nicht öffnen (gesperrt, beschädigt …): klar sagen, mit Ordner.
    fn oeffnen_fehler_zeigen(&mut self, ctx: &egui::Context) {
        let Some((ordner, grund)) = self.oeffnen_fehler.clone() else { return };
        let mut zu = false;
        let name = ordner.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let titel = if grund.contains("geöffnet") { format!("„{name}“ ist gesperrt") } else { format!("„{name}“ lässt sich nicht öffnen") };
        egui::Modal::new(Id::unique("oeffnen-fehler"))
            .frame(malen::dialog_rahmen())
            .backdrop_color(theme::SCHLEIER)
            .show(ctx, |ui| {
                ui.set_width(460.0);
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                if malen::dialog_kopf(ui, &titel, Some("Meldung schließen")) {
                    zu = true;
                }
                egui::Frame::NONE.inner_margin(egui::Margin::same(theme::abstand::XL as i8)).show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(theme::abstand::M, theme::abstand::M);
                    ui.label(egui::RichText::new(&grund).font(theme::schrift(theme::FS_BASIS)).color(theme::t()));
                    ui.label(egui::RichText::new(ordner.display().to_string()).font(theme::schrift(theme::FS_NEBEN)).color(theme::t_3()));
                });
                malen::dialog_fuss(ui, None, |ui| {
                    if malen::knopf(ui, "OK", true).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::Enter)) {
                        zu = true;
                    }
                });
            });
        if zu {
            self.oeffnen_fehler = None;
        }
    }

    fn fenstertitel(&mut self, ctx: &egui::Context) {
        let t = format!("{}{} – OSYNTH", self.sitzung.projekt.titel, if self.ungespeichert_wert { " •" } else { "" });
        if t != self.titel {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(t.clone()));
            self.titel = t;
        }
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // läuft auch, wenn das Fenster verdeckt ist und nicht gezeichnet wird
        self.beenden_schritt(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let cpu = frame.info().cpu_usage;
        self.zeichnen(ui, cpu);
    }

    /// Letztes Netz: schließt eframe das Fenster auf einem anderen Weg, wird hier noch
    /// gesichert (ohne Plugin-Zustände abzuwarten).
    fn on_exit(&mut self) {
        // nicht über den normalen Weg beendet (der hat die Zustände schon geholt): keine Zeit
        // zum Abfragen, also die zuletzt gesicherten der Aufsicht (≤ 1 s alt)
        if !self.beenden_frei {
            self.gesicherte_zustaende_ablegen(None);
        }
        if let Err(e) = self.beim_beenden_sichern() {
            eprintln!("osynth: Sichern beim Beenden fehlgeschlagen: {e}");
            let _ = self.sitzung.autosichern();
        }
    }
}

impl App {
    /// Ein Bild der ganzen Oberfläche. Ohne `eframe::Frame`, damit es auch ohne Fenster läuft
    /// (Vorführung, Tests). `eframe_cpu` nur für die Leistungsmessung (`OSYNTH_FPS`).
    pub fn zeichnen(&mut self, ui: &mut egui::Ui, eframe_cpu: Option<f32>) {
        let t0 = Instant::now();
        let ctx = ui.ctx().clone();
        if !self.wecker_gebunden
            && let Some(e) = &self.engine
        {
            let c = ctx.clone();
            e.wecker_setzen(Some(std::sync::Arc::new(move || c.request_repaint())));
            self.wecker_gebunden = true;
        }
        let mut aktionen = Vec::new();
        // Projektzeit (OSY-107): Eingabe im Hauptfenster, bevor Dialoge und Kürzel sie verbrauchen
        let eingabe = ctx.input(|i| !i.events.is_empty() || i.pointer.any_down());
        self.beenden_schritt(&ctx);

        // Eingänge
        self.dialoge(&ctx);
        self.dnd(&ctx);
        self.ereignisse(&ctx);
        if self.wellen.abholen() {
            ctx.request_repaint();
        }
        if let Some(e) = &self.engine {
            self.status = e.status();
        }
        // Automation (OSY-21): Kurvenwerte an der Abspielposition für die Regler
        self.automation.bild_anfang(&ctx, &self.sitzung.projekt, &self.status, self.engine.as_ref());
        // Aufnahme beginnt/endet: Anfang merken, Liste der Durchgänge neu
        match (self.status.nimmt_auf, self.aufnahme_start) {
            (true, None) => {
                self.aufnahme_start = Some(self.status.position.max(0.0));
                self.aufnahme_lauf.clear();
            }
            (false, Some(_)) => self.aufnahme_start = None,
            _ => {}
        }
        if self.vorschau_schutz {
            self.status.schutz = Schutz::Ausgeloest { grund: "NaN von Serum 2 auf Bass".into() };
        }
        let schutz_aus = matches!(self.status.schutz, Schutz::Ausgeloest { .. });
        // Marquee-Wiedergabe (OSY-54) stoppt am Ende des Bereichs
        if self.werkzeug_lauf.bereich_pruefen(&self.status) {
            aktionen.push(Aktion::Engine(Befehl::Stop));
        }
        // Fenster der eigenen Geräte (OSY-29), vor den Kürzeln: Entf und Esc gehören dort dem Gerät
        // Q-Zählung des Kanal-EQ ist eine Programmeinstellung (OSY-83)
        crate::eigen::eq::guete_zaehlung_setzen(&ctx, self.einst.eq_guete);
        crate::eigen::verlauf_melden(&ctx, self.verlauf.kann_zurueck(), self.verlauf.kann_vor());
        // Sampler (OSY-99): Kontext für sein Fenster
        self.sampler_kontext_vorbereiten(&ctx);
        crate::eigen::fenster_zeigen(&ctx, &mut self.sitzung.projekt, &self.status, self.engine.as_ref());
        // Projektzeit (OSY-107) weiterzählen, vor der Kopfzeile, die sie im Projektmenü zeigt
        let taetig = eingabe || crate::eigen::eingabe(&ctx) || std::mem::take(&mut self.zeit_plugin_bedient) || es_laeuft_etwas(&self.status);
        self.sitzung.zeit_tick(Instant::now(), taetig);
        self.tasten(&ctx, &mut aktionen);

        // Aufbau nach F + OSY-119: Kopf 56, Leiste 60, Inspektor fest links (204), dann ggf.
        // ausgeklappte Seitenleiste (Samples/Plugins/Steps/Drummer) rechts daneben, dann Hauptbereich.
        crate::mixer::insert_zug_rahmen_start(&ctx, &self.sitzung.projekt);
        let voll = ui.max_rect();
        let p = ui.painter().clone();
        p.rect_filled(voll, 0.0, theme::app());
        let kopf_r = Rect::from_min_size(voll.min, vec2(voll.width(), theme::KOPF_H));
        let leiste_r = Rect::from_min_max(pos2(voll.min.x, kopf_r.max.y), pos2(voll.min.x + theme::LEISTE_B, voll.max.y));
        let mut links = leiste_r.max.x;
        let inspektor_r = (self.inspektor.offen && voll.width() >= 700.0).then(|| {
            let r = Rect::from_min_max(pos2(links, kopf_r.max.y), pos2(links + crate::inspektor::BREITE, voll.max.y - 6.0));
            links = r.max.x + 6.0;
            r
        });
        let liste_r = self.leiste.offen.map(|_| {
            let r = Rect::from_min_max(pos2(links, kopf_r.max.y), pos2(links + LISTE_B, voll.max.y - 6.0));
            links = r.max.x + 6.0;
            r
        });
        let haupt = Rect::from_min_max(pos2(links, kopf_r.max.y), pos2(voll.max.x - 6.0, voll.max.y - 6.0));
        let unten_h = if self.unten_zu { 40.0 + 2.0 } else { theme::unten_hoehe(self.unten_anteil[self.reiter as usize], haupt.height()) };
        let unten_r = Rect::from_min_max(pos2(haupt.min.x, haupt.max.y - unten_h), haupt.max);
        let arr_r = Rect::from_min_max(haupt.min, pos2(haupt.max.x, unten_r.min.y - 6.0));

        // Fokus: wohin zuletzt geklickt wurde
        if let Some(m) = ctx.input(|i| if i.pointer.any_pressed() { i.pointer.interact_pos() } else { None }) {
            if liste_r.is_some_and(|r| r.contains(m)) {
                self.fokus = Bereich::Leiste;
            } else if arr_r.contains(m) {
                self.fokus = Bereich::Arrangement;
            } else if unten_r.contains(m) {
                self.fokus = Bereich::Unten;
            }
        }

        if self.ungespeichert_gen != Some((self.sitzung.basis_gen(), self.verlauf.stand_gen())) {
            self.ungespeichert_wert = self.sitzung.ungespeichert();
        }
        let zuletzt = self.zuletzt.clone();
        self.kopf.zeichnen(
            ui,
            kopf_r,
            KopfDaten {
                sitzung: &mut self.sitzung,
                status: &self.status,
                engine_fehler: self.engine_fehler.as_deref(),
                zuletzt: &zuletzt,
                aktionen: &mut aktionen,
                schutz_zaehler: self.schutz_zaehler,
                ungespeichert: self.ungespeichert_wert,
                stand_gen: (!self.automation.schreibt()).then_some(self.verlauf.stand_gen()),
            },
        );
        // OSY-27: die Liste „Drummer“ markiert den Stil des Clips, der im Editor offen ist
        self.leiste.drummer.offen = self.roll.clip.clone().filter(|_| self.reiter == UntenReiter::Editor && !self.unten_zu);
        if self.leiste.zeichnen(ui, leiste_r, self.inspektor.offen) {
            self.inspektor.offen = !self.inspektor.offen;
        }
        if let Some(r) = inspektor_r {
            self.inspektor.zeichnen(ui, r, &mut self.sitzung.projekt, &self.status, self.engine.as_ref(), &mut self.auswahl);
        }
        if let Some(r) = liste_r {
            self.leiste.liste(ui, r, &self.sitzung, &self.status, self.dnd_pos, &mut aktionen);
        }

        // Arrangement
        {
            let modell_aenderung_moeglich = ctx.input(|i| {
                i.pointer.any_down()
                    || i.pointer.any_released()
                    || i.events
                        .iter()
                        .any(|e| matches!(e, egui::Event::Key { .. } | egui::Event::Text(_) | egui::Event::Paste(_)))
            });
            if modell_aenderung_moeglich {
                self.modell_edit_gen = self.modell_edit_gen.wrapping_add(1);
            }
            let modell_gen = self.verlauf.stand_gen().wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ self.modell_edit_gen;
            crate::arrangement::modell_gen_setzen(&ctx, modell_gen);
            // Projekt kurz herausnehmen, damit die Sitzung für Sample-Pfade lesbar bleibt
            let mut projekt = std::mem::replace(&mut self.sitzung.projekt, Projekt::neu("", 120.0));
            let sitzung = &self.sitzung;
            let pfad2 = |s: &osynth_modell::SampleVerweis| sitzung.sample_pfad(s);
            // rechte Maustaste als drittes Werkzeug (OSY-54, Einstellung)
            self.arr.werkzeug_rechts = self.einst.rechte_maustaste;
            self.arr.zeichnen(
                ui,
                arr_r,
                ArrDaten {
                    projekt: &mut projekt,
                    status: &self.status,
                    auswahl: &mut self.auswahl,
                    aktionen: &mut aktionen,
                    wellen: &mut self.wellen,
                    sample_pfad: &pfad2,
                    extern_ziehen: self.dnd_pos,
                    aufnahme: self.aufnahme_start.map(|a| (a, self.status.position)),
                    startmarker: self.startmarker,
                },
            );
            self.sitzung.projekt = projekt;
        }

        // Trenner zum unteren Bereich: ziehen ändert die Höhe
        let trenner = Rect::from_min_max(pos2(haupt.min.x, arr_r.max.y), pos2(haupt.max.x, unten_r.min.y));
        let tr = ui.interact(trenner, Id::unique("unten-trenner"), Sense::drag()).on_hover_cursor(CursorIcon::ResizeVertical);
        if tr.dragged() && !self.unten_zu {
            let i = self.reiter as usize;
            let neu = theme::unten_hoehe((unten_h - tr.drag_delta().y) / haupt.height().max(1.0), haupt.height());
            self.unten_anteil[i] = neu / haupt.height().max(1.0);
        }
        self.unten(ui, unten_r, &mut aktionen);
        // Gemeinsamen Insert-Zug von Inspektor und Mixer abschließen (Linie, Chip, Verschieben/Kopieren)
        crate::mixer::insert_zug_rahmen_ende(&ctx, &mut self.sitzung.projekt, &self.status);

        // Dialoge und Meldungen
        if self.export_wartet.as_ref().is_some_and(|w| w.fertig()) {
            self.export_wartet = None;
        }
        let export_bereit = self.export_wartet.is_none();
        let sitzung = &self.sitzung;
        self.export.zeichnen(&ctx, &sitzung.projekt, export_bereit, || sitzung.sample_quelle());
        self.tempo_frage_zeigen(&ctx);
        self.wiederherstellen_frage(&ctx);
        self.oeffnen_fehler_zeigen(&ctx);
        self.einstellungen_dialog_zeigen(&ctx, &mut aktionen);
        self.kuerzel_overlay.zeichnen(&ctx, &self.einst, &mut aktionen);
        self.meldungen_zeichnen(ui, pos2(arr_r.max.x - 16.0, arr_r.max.y - 16.0));
        if schutz_aus {
            // zusätzlich ein roter Rahmen ums Fenster: unübersehbar
            p.rect_stroke(voll, 0.0, Stroke::new(3.0, theme::red()), StrokeKind::Inside);
        }

        for pa in crate::presets::abholen(&ctx) {
            aktionen.push(Aktion::Preset(pa));
        }
        for sa in crate::eigen::sampler::aktionen_abholen(&ctx) {
            aktionen.push(Aktion::Sampler(sa));
        }
        for ka in crate::mixer::insert_kopien_abholen(&ctx) {
            self.insert_kopie_anstossen(ka, &ctx);
        }
        for ea in crate::mixer::insert_entfernen_abholen(&ctx) {
            self.insert_entfernen_anstossen(ea, &ctx);
        }
        if let Some(ez) = crate::geraete::eigen_zeigen_abholen(&ctx) {
            ez.kanal.auswaehlen(&mut self.auswahl);
            self.eigen_in_geraeten_zeigen(&ctx, &ez.plugin_id);
        }
        for a in aktionen {
            self.aktion(a, &ctx);
        }

        self.sichern_pruefen();
        self.duplizieren_pruefen();
        self.loeschen_pruefen();
        self.wechsel_pruefen(&ctx);
        self.wiederherstellen_pruefen();
        self.preset_pruefen(&ctx);
        self.insert_kopie_pruefen(&ctx);
        self.insert_entfernen_pruefen(&ctx);
        self.einstellungen_abgleichen(&ctx);
        if !self.demo {
            self.autosichern_schritt();
        }
        // Live-MIDI spielt auf der ausgewählten Spur (Stevens Entscheidung 8)
        if self.gemeldete_spur.as_ref() != Some(&self.auswahl.spur) {
            self.gemeldete_spur = Some(self.auswahl.spur.clone());
            self.befehl(Befehl::SpurAusgewaehlt { spur_id: self.auswahl.spur.clone() });
        }
        // OSY-27: Die Länge eines Drummer-Musters folgt seinen Clips
        crate::drummer::laengen_abgleichen(&mut self.sitzung.projekt);
        // OSY-26: Muster-Clips wiederholen ihr Muster (Länge des Durchgangs folgt dem Muster)
        self.sitzung.projekt.muster_clips_abgleichen();
        // eigene Geräte, die in diesem Bild in eine Kette kamen, bekommen ihre Einstellungen
        crate::eigen::pflegen(&mut self.sitzung.projekt);
        // Automation (OSY-21): Meldungen der Regler, Aufzeichnung; gehaltene Ziele an die Engine
        if let Some(ziele) = self.automation.bild_ende(&ctx, &mut self.sitzung.projekt, &self.status) {
            self.befehl(Befehl::AutomationHalten { ziele });
        }
        // solange die Automation schreibt, bleibt es ein Rückgängig-Schritt
        // af-02: eine Sitzung im Aufklappfeld „Quantisieren“ ist ein Schritt
        let haelt = ctx.input(|i| i.pointer.any_down()) || ctx.text_edit_focused() || self.automation.schreibt() || crate::eigen::haelt(&ctx) || self.roll.quant_feld_offen(&ctx);
        self.verlauf.bild_ende(&self.sitzung.projekt, haelt);
        let stand_gen = self.verlauf.stand_gen();
        // Engine abgleichen: ohne Änderung im Modell (`!haelt` und unveränderte `stand_gen`)
        // sparen wir den tiefen Projekt-Vergleich und das Mutex-Lock je Bild.
        if let Some(e) = &self.engine
            && (haelt || self.engine_gesendet_gen != Some(stand_gen))
        {
            e.projekt(&self.sitzung.projekt);
            self.engine_gesendet_gen = if haelt { None } else { Some(stand_gen) };
        }
        let basis_key = (self.sitzung.basis_gen(), stand_gen);
        if haelt || self.ungespeichert_gen != Some(basis_key) {
            self.ungespeichert_wert = self.sitzung.ungespeichert();
            self.ungespeichert_gen = if haelt { None } else { Some(basis_key) };
        }
        let platte_key = (self.sitzung.platte_gen(), stand_gen);
        if haelt || self.platte_gen_cache != Some(platte_key) {
            self.platte_abweichend_wert = self.sitzung.platte_abweichend();
            self.platte_gen_cache = if haelt { None } else { Some(platte_key) };
        }
        self.fenstertitel(&ctx);

        // Strenger 0-Hz-Idle: nur neu zeichnen oder Timer setzen, wenn tatsächlich Bewegung,
        // ausstehende Arbeit oder ungesicherter Arbeitsstand vorliegt. Ereignisse und Live-Signal
        // im Stillstand wecken die Oberfläche über `Engine::wecker_setzen`.
        let wartet = self.sichern_wartet.is_some()
            || self.duplizieren_wartet.is_some()
            || self.loeschen_wartet.is_some()
            || self.wechsel_wartet.is_some()
            || self.wechsel_stoppt.is_some()
            || self.beenden.is_some()
            || self.beenden_stoppt.is_some()
            || self.autosichern_wartet.is_some()
            || self.export_wartet.is_some()
            || self.preset_wartet.is_some()
            || !self.insert_kopie_wartet.is_empty()
            || !self.insert_entfernen_wartet.is_empty()
            || self.wiederherstellen_wartet.is_some()
            || self.status.aufnahme_offen;
        if self.status.spielt || self.status.nimmt_auf || self.status.vorhoeren.is_some() {
            ctx.request_repaint();
        } else if wartet {
            ctx.request_repaint_after(Duration::from_millis(50));
        } else if self.status.plugins.iter().any(|(_, z)| matches!(z, PluginZustand::Laedt | PluginZustand::Neustart)) {
            ctx.request_repaint_after(Duration::from_millis(120));
        } else if self.einst_offen.is_some() {
            ctx.request_repaint_after(Duration::from_millis(250));
        } else if !self.demo && self.platte_abweichend_wert {
            ctx.request_repaint_after(self.sitzung.autosicherung_rest().max(Duration::from_secs(1)));
        }
        if let Some((seit, bilder, summe)) = &mut self.messen {
            *bilder += 1;
            *summe += t0.elapsed().as_secs_f32();
            if seit.elapsed() > Duration::from_secs(2) {
                eprintln!(
                    "osynth: {} Bilder in {:.1} s, Oberfläche im Mittel {:.2} ms/Bild (eframe: {:.2} ms)",
                    bilder,
                    seit.elapsed().as_secs_f32(),
                    *summe / *bilder as f32 * 1000.0,
                    eframe_cpu.unwrap_or(0.0) * 1000.0
                );
                *seit = Instant::now();
                *bilder = 0;
                *summe = 0.0;
            }
            ctx.request_repaint();
        }
    }
}

/// Projektzeit (OSY-107): Läuft oder klingt gerade etwas? Wiedergabe, Aufnahme, Vorhören aus
/// der Bibliothek oder Ton am Master (jemand spielt ein Instrument oder sucht im Fenster eines
/// Plugins nach einem Klang). Dann zählt die Zeit als gearbeitet, auch ohne Eingabe.
pub fn es_laeuft_etwas(st: &Status) -> bool {
    st.spielt
        || st.nimmt_auf
        || st.vorhoeren.is_some()
        || st.pegel.iter().any(|(id, p)| id == "master" && p.spitze.iter().any(|s| *s >= crate::projektzeit::TON_SCHWELLE))
}

// ---------------------------------------------------------------------------
// Bibliothek (OSY-5)
// ---------------------------------------------------------------------------

impl App {
    /// Bibliothek öffnen (beim ersten Mal anlegen). Im normalen Start immer; in Demo,
    /// Vorführung und Tests nur, wenn `OSYNTH_BIBLIOTHEK` gesetzt ist – so legt kein Test
    /// und keine Bildvorschau etwas in Stevens echter Bibliothek an.
    fn bibliothek_starten(&mut self, normaler_start: bool) {
        if normaler_start || std::env::var_os(crate::bibliothek::UMGEBUNG).is_some_and(|v| !v.is_empty()) {
            self.leiste.bibliothek_oeffnen_hintergrund(None);
        }
    }

    /// Dateien von außen auf einen Ordner der Bibliothek abgelegt? Dann dorthin kopieren.
    fn bibliothek_ablegen(&mut self, pfade: &[PathBuf], pos: Pos2) -> bool {
        let Some(ordner) = self.leiste.ordner_bei(pos) else { return false };
        for m in self.leiste.extern_ablegen(pfade, &ordner) {
            match m {
                Ok(t) => self.melden(t, false),
                Err(e) => self.melden(e, true),
            }
        }
        true
    }

    /// Von außen direkt auf eine Spur gezogen: Kopie in „Ablage“ (Entscheidung 28).
    fn ablage_kopieren(&mut self, pfade: &[PathBuf]) {
        for e in self.leiste.in_ablage(pfade) {
            self.melden(e, true);
        }
    }

    pub fn leiste(&self) -> &Leiste {
        &self.leiste
    }

    pub fn leiste_mut(&mut self) -> &mut Leiste {
        &mut self.leiste
    }

    pub fn inspektor(&self) -> &crate::inspektor::Inspektor {
        &self.inspektor
    }

    pub fn inspektor_mut(&mut self) -> &mut crate::inspektor::Inspektor {
        &mut self.inspektor
    }

    /// Wie ein Wayland-Drop von außen (Tests): Dateien an `pos` ablegen.
    pub fn extern_ablegen(&mut self, pfade: Vec<PathBuf>, pos: Pos2) {
        if self.bibliothek_ablegen(&pfade, pos) || self.steps_ablegen(&pfade, pos) {
            return;
        }
        match self.arr.ziel_bei(pos, &self.sitzung.projekt) {
            Some((spur, schlag)) => self.dateien_einfuegen(pfade.clone(), spur, schlag, true),
            None => self.dateien_einfuegen(pfade.clone(), None, self.status.position, true),
        }
        self.ablage_kopieren(&pfade);
    }
}

/// Übernimmt einen Plugin-Parameterwert ins Projektmodell. Verwirft nicht-endliche Werte
/// (`NaN`/`Inf`), damit kein defektes Plugin `Projekt::als_json_geprueft()` dauerhaft blockiert.
fn plugin_parameter_uebernehmen(projekt: &mut osynth_modell::Projekt, plugin_id: &str, param_id: u32, wert: f64) -> bool {
    if !wert.is_finite() {
        return false;
    }
    for k in projekt.kanaele_mut() {
        for g in k.geraete.iter_mut().filter(|g| g.id == plugin_id) {
            match g.parameter.iter_mut().find(|x| x.id == param_id) {
                Some(x) => x.wert = wert,
                None => g.parameter.push(osynth_modell::Parameter { id: param_id, name: String::new(), wert }),
            }
        }
    }
    true
}

/// Zeigen zwei Pfade auf denselben Ordner (auch über Verweise)?
fn gleicher_ordner(a: &std::path::Path, b: &std::path::Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

#[cfg(test)]
mod tests_ordner {
    #[test]
    fn gleicher_ordner_erkennt_verweise() {
        let t = tempfile::tempdir().unwrap();
        let a = t.path().join("Projekt");
        std::fs::create_dir(&a).unwrap();
        let b = t.path().join("Verweis");
        std::os::unix::fs::symlink(&a, &b).unwrap();
        assert!(super::gleicher_ordner(&a, &b));
        assert!(super::gleicher_ordner(&a, &a.join(".")));
        assert!(!super::gleicher_ordner(&a, t.path()));
    }

    #[test]
    fn plugin_parameter_uebernehmen_verwirft_nan_und_inf() {
        let mut p = osynth_modell::Projekt::neu("Param-Guard", 120.0);
        let sid = p.spur_hinzufuegen("S1", osynth_modell::SpurArt::Audio).id.clone();
        p.spur_mut(&sid).unwrap().kanal.geraete.push(osynth_modell::Plugin {
            id: "pl-1".into(),
            format: osynth_modell::PluginFormat::Clap,
            pfad: String::new(),
            plugin_id: String::new(),
            name: "Test".into(),
            hersteller: String::new(),
            instrument: false,
            umgangen: false,
            parameter: Vec::new(),
            makros: Vec::new(),
            zustand: None,
            sidechain: Vec::new(),
            eigen: None,
        });
        assert!(!super::plugin_parameter_uebernehmen(&mut p, "pl-1", 1, f64::NAN));
        assert!(!super::plugin_parameter_uebernehmen(&mut p, "pl-1", 2, f64::INFINITY));
        assert!(!super::plugin_parameter_uebernehmen(&mut p, "pl-1", 3, f64::NEG_INFINITY));
        assert!(super::plugin_parameter_uebernehmen(&mut p, "pl-1", 4, 0.5));
        // Nach gültigem Wert darf ein anschließendes NaN den gespeicherten Wert nicht überschreiben
        assert!(!super::plugin_parameter_uebernehmen(&mut p, "pl-1", 4, f64::NAN));
        assert!(p.als_json_geprueft().is_ok(), "Projekt muss speicherbar bleiben");
        let params = &p.spur(&sid).unwrap().kanal.geraete[0].parameter;
        assert_eq!(params.len(), 1);
        assert_eq!(params[0].id, 4);
        assert_eq!(params[0].wert, 0.5);
    }
}
