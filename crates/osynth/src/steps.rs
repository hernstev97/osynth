//! Step-Sequencer im FL-Stil (OSY-26), unten im Reiter „Editor“ für Muster-Clips.
//!
//! Entwurf: `design/automation-steps/steps.html` (Vorschlag A, Stevens Entscheidungen 35 und 38):
//! Zeilen mit Name, M, S, Regler und Step-Knöpfen in Vierergruppen; in der Leiste Schritt,
//! Länge, Swing und der Anschlag-Bereich.
//!
//! * Klick und Ziehen malt bzw. löscht Steps (der erste Step bestimmt, was gemalt wird; die
//!   rechte Maustaste löscht wie in FL).
//! * „Anschlag“ blendet unter den Zeilen den Anschlag der gewählten Zeile als Balken ein (FL:
//!   Graph-Editor); Ziehen ändert, auch als Linie über mehrere Steps.
//! * Der Zeilenname: Klick wählt die Zeile und spielt sie als Note über die Spur an (Stevens
//!   Antwort st-m-05): so, wie sie im Mix klingt, mit Lautstärke, Pan und Tonhöhe des Klangs,
//!   Effekten und Fader der Spur; auf Spuren mit Plugin-Instrument die Note der Zeile. Derselbe
//!   Weg wie das Anspielen in der Pianoroll (`Befehl::NoteVorhoeren`), also durch den Master mit
//!   Ausgangsschutz und Kopfhörer-Deckel. Doppelklick benennt um, senkrecht ziehen sortiert um,
//!   Rechtsklick: duplizieren, löschen, füllen, schieben, leeren und die Werte des Klangs (Pan,
//!   Tonhöhe, Choke-Gruppe) bzw. den Ton der Zeile.
//! * Ein Sample aus der Leiste oder von außen auf eine Zeile ziehen ersetzt den Klang dieser
//!   Zeile (wie Abletons Drum Rack, Stevens Antwort st-m-07); im leeren Bereich unter den Zeilen
//!   abgelegt, entsteht eine neue Zeile (und der Klang im Drum-Kit der Spur). Beim Ziehen zeigt
//!   die Markierung, was passiert: Zeile umrandet = ersetzen, Einfügelinie = neue Zeile.
//! * Der laufende Step leuchtet bei Wiedergabe.
//!
//! Alles ändert nur das Projekt; Rückgängig läuft über den Verlauf wie überall.
//!
//! Dieses Modul enthält auch, was Arrangement und Leiste vom Step-Sequencer brauchen: Muster
//! über das Rechtsklick-Menü der Spurfläche anlegen ([`flaechen_menue`]; der Stift zeichnet
//! immer MIDI-Clips, Stevens Antwort st-m-02), aus der Leiste ablegen ([`muster_ablegen`]), die
//! Vorschau im Clip ([`clip_vorschau`]) und ein Sample als Zeile ([`klang_als_zeile`]) bzw. als
//! neuer Klang einer vorhandenen Zeile ([`klang_ersetzen`]).
use crate::aktion::{Aktion, Ziehgut};
use crate::bearbeiten as b;
use crate::malen::{self, GrpArt, Segment};
use crate::tasten::Taste;
use crate::theme;
use crate::widgets::{self, Schalter};
use crate::zustand::Auswahl;
use eframe::egui::{self, Align2, Color32, CursorIcon, Id, Painter, Pos2, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use osynth_engine::{Befehl, Status};
use osynth_modell::muster::{
    self, CHOKE_MAX, HALBTOENE_MAX, HUELL_ATTACK_MAX_MS, HUELL_DECAY_MAX_MS, HUELL_DECAY_MIN_MS, HUELL_HOLD_MAX_MS, MAX_STEPS, NOTENLAENGE_MAX,
    NOTENLAENGE_MIN, PEGEL_MAX_DB, PEGEL_MIN_DB, STANDARD_ANSCHLAG, STEP_HALBTOENE_MAX,
};
use osynth_modell::{Clip, ClipInhalt, DrumKit, KlangHuellkurve, Muster, Projekt, SampleVerweis, Schrittweite, Spur, SpurArt, Step, Taktart};
use std::path::PathBuf;
use std::time::Duration;

// ---------------------------------------------------------------------------
// Maße (Entwurf `frage.css`: .srow, .steps)
// ---------------------------------------------------------------------------

/// Höhe einer Zeile
pub const ZEILE_H: f32 = 30.0;
/// Breite des Namensfelds (mit Farbpunkt)
pub const NAME_B: f32 = 128.0;
/// Step-Knopf
pub const STEP_B: f32 = 26.0;
pub const STEP_H: f32 = 20.0;
pub const STEP_ABSTAND: f32 = 3.0;
/// zusätzlicher Abstand nach jeder Gruppe
pub const GRUPPE_ABSTAND: f32 = 5.0;
/// Höhe des Anschlag-Bereichs
pub const ANSCHLAG_H: f32 = 88.0;
const RAND: f32 = 10.0;
const LUECKE: f32 = 8.0;
const MS_B: f32 = 18.0;
const MS_H: f32 = 15.0;
const REGLER: f32 = 16.0;
/// Breite des Rechtsklick-Menüs einer Zeile
const MENUE_B: f32 = 236.0;

/// Maße der Zeilen und Step-Knöpfe. [`Masse::NORMAL`] ist der Step-Sequencer (Entwurf
/// `.srow`, `.steps`), [`Masse::KOMPAKT`] die Ansicht neben dem Drummer (OSY-27, Entwurf
/// `drummer.html`, `.gen`): schmalere Zeilen, kleinere Knöpfe, ohne M, S und Regler.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Masse {
    pub zeile_h: f32,
    pub name_b: f32,
    pub step_b: f32,
    pub step_h: f32,
    /// M, S und Regler je Zeile zeigen
    pub bedienung: bool,
}

impl Masse {
    pub const NORMAL: Masse = Masse { zeile_h: ZEILE_H, name_b: NAME_B, step_b: STEP_B, step_h: STEP_H, bedienung: true };
    pub const KOMPAKT: Masse = Masse { zeile_h: 27.0, name_b: 86.0, step_b: 22.0, step_h: 17.0, bedienung: false };

    /// Abstand der linken Kante des Steps `nr` vom ersten Step.
    pub fn versatz(&self, nr: u16, gruppe: usize) -> f32 {
        nr as f32 * (self.step_b + STEP_ABSTAND) + (nr as usize / gruppe.max(1)) as f32 * GRUPPE_ABSTAND
    }

    /// Breite von `n` Steps.
    pub fn breite(&self, n: u16, gruppe: usize) -> f32 {
        if n == 0 { 0.0 } else { self.versatz(n - 1, gruppe) + self.step_b }
    }

    /// Abstand vom linken Rand der Fläche bis zum ersten Step.
    pub fn steps_ab(&self, regler: usize) -> f32 {
        let bedienung = if self.bedienung { 2.0 * (MS_B + LUECKE) + regler as f32 * (REGLER + LUECKE) } else { 0.0 };
        RAND + self.name_b + LUECKE + bedienung + 6.0
    }
}

/// Wie sich der Step-Sequencer in diesem Bild zeigt. Die Vorgabe ist der gewöhnliche
/// Step-Sequencer. Der Drummer (OSY-27, `drummer.rs`) stellt sie vor jedem Bild ein: kompakte
/// Maße, Steps gesperrt (er schreibt sie), nur die Zeilen mit Schlägen.
#[derive(Clone, Debug, PartialEq)]
pub struct Ansicht {
    pub masse: Masse,
    /// Steps und Zeilen lassen sich nicht von Hand ändern (anhören und wählen geht). Ein
    /// Versuch setzt [`StepEditor::hand_nehmen`].
    pub gesperrt: bool,
    /// Nur diese Zeilen zeigen (IDs); `None` = alle
    pub sichtbar: Option<Vec<String>>,
    /// Kopfzeile ohne Schritt, Länge, Swing und Anschlag (nur Name, Spur, Länge)
    pub ohne_werte: bool,
    /// Nur dieses Fenster der Steps zeigen (erster Step, Anzahl), ohne waagrechten Bildlauf:
    /// Der Drummer zeigt ganze Takte und blättert.
    pub fenster: Option<(u16, u16)>,
}

impl Default for Ansicht {
    fn default() -> Self {
        Ansicht { masse: Masse::NORMAL, gesperrt: false, sichtbar: None, ohne_werte: false, fenster: None }
    }
}

/// Welche Regler eine Zeile zeigt. Der Entwurf zeigt einen (Lautstärke); Pan und Tonhöhe
/// stehen dann im Rechtsklick-Menü der Zeile. `Drei` zeigt alle drei in der Zeile (näher an
/// FL, das Pan und Lautstärke nebeneinander hat). Frage an Steven im Bericht.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZeilenRegler {
    Lautstaerke,
    Drei,
}

/// Vorgabe für [`StepEditor::regler`].
pub const REGLER_JE_ZEILE: ZeilenRegler = ZeilenRegler::Lautstaerke;

/// Eintrag im Rechtsklick-Menü der Spurfläche, der an der Klickstelle ein leeres Muster
/// anlegt (Stevens Antwort st-m-02: Der Stift zeichnet immer MIDI-Clips, Muster kommen aus der
/// Leiste „Steps“ oder aus diesem Menü). Wortlaut wie „+ Leeres Muster“ in der Leiste.
pub const MENUE_LEERES_MUSTER: &str = "Leeres Muster hier anlegen";

/// Heißt ein dupliziertes Muster (Leiste „Steps“ → „Duplizieren“) wie ein eigenständig
/// gemachtes, also „Beat A (Kopie)“? Sonst wie bisher „Beat A 2“. Frage an Steven im Bericht.
pub const DUPLIKAT_HEISST_KOPIE: bool = true;

/// Kürzeste Note beim Anspielen einer Zeile über ihren Namen, in Sekunden. Sonst ist sie so
/// lang wie ein Step des Musters (so lang wie im Mix); ein One-Shot des Drum-Kits klingt ohnehin aus.
pub const ANSPIEL_MIN_S: f64 = 0.05;

/// Zeilen eines neuen Musters auf einer Spur mit Plugin-Instrument: General-MIDI-Lage der
/// vier wichtigsten Schlagzeugklänge (C1 Kick, D1 Snare, F#1 Hat zu, A#1 Hat offen). Der Ton
/// jeder Zeile lässt sich im Rechtsklick-Menü ändern.
pub const STANDARD_TOENE: [u8; 4] = [36, 38, 42, 46];

/// Name neuer Muster („Muster 1“, „Muster 2“ …) und der Spur, die ein Muster ohne Zielspur anlegt.
pub const MUSTER_NAME: &str = "Muster";
pub const DRUM_SPUR: &str = "Drums";

// ---------------------------------------------------------------------------
// Logik ohne Bild
// ---------------------------------------------------------------------------

/// Neue MIDI-Spur mit leerem Drum-Kit am Ende („Drums“, „Drums 2“ …). Liefert ihren Index.
pub fn drum_spur_anlegen(p: &mut Projekt) -> usize {
    let name = std::iter::once(DRUM_SPUR.to_string())
        .chain((2..).map(|n| format!("{DRUM_SPUR} {n}")))
        .find(|n| !p.spuren.iter().any(|s| &s.name == n))
        .expect("endlos viele Namen");
    p.spur_hinzufuegen(&name, SpurArt::Midi).drumkit = Some(DrumKit::default());
    p.spuren.len() - 1
}

/// Hat das Muster noch keine Zeilen, bekommt es welche passend zur Spur: je Klang des
/// Drum-Kits eine, auf einer Spur mit Plugin-Instrument die [`STANDARD_TOENE`].
pub fn zeilen_fuer_spur(p: &mut Projekt, muster_id: &str, spur: usize) {
    let Projekt { muster, spuren, .. } = p;
    let (Some(m), Some(s)) = (muster.iter_mut().find(|m| m.id == muster_id), spuren.get(spur)) else { return };
    if !m.zeilen.is_empty() {
        return;
    }
    match s.drumkit_aktiv() {
        Some(kit) => m.zeilen_aus_kit(kit),
        None if s.plugin_instrument() => {
            for (i, ton) in STANDARD_TOENE.into_iter().enumerate() {
                m.zeile_hinzufuegen(&b::notenname(ton), ton, [0, 1, 2, 2][i]);
            }
        }
        None => {}
    }
}

/// Eine MIDI-Spur ohne Instrument bekommt das eingebaute Drum-Kit (Entscheidung 38).
fn kit_sichern(s: &mut Spur) {
    if s.art == SpurArt::Midi && !s.plugin_instrument() && s.drumkit.is_none() {
        s.drumkit = Some(DrumKit::default());
    }
}

/// Neues leeres Muster für eine MIDI-Spur: ein Takt lang, Zeilen passend zur Spur. Liefert die ID.
pub fn leeres_muster(p: &mut Projekt, spur: usize) -> Option<String> {
    let s = p.spuren.get_mut(spur)?;
    if s.art != SpurArt::Midi {
        return None;
    }
    kit_sichern(s);
    let name = p.muster_name_frei(MUSTER_NAME);
    let id = p.muster_anlegen(&name);
    let takt = p.taktart.schlaege_pro_takt();
    if let Some(m) = p.muster_mut(&id) {
        m.laenge = ((takt / m.schritt.schlaege()).round() as u16).clamp(1, MAX_STEPS);
    }
    zeilen_fuer_spur(p, &id, spur);
    Some(id)
}

/// Stelle in der Spurfläche, an der das Rechtsklick-Menü aufging: Spur (`None` = unter den
/// Spuren), gerasterter Schlag und die Länge eines Takts dort (so lang zeichnet der Stift
/// einen neuen Clip).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenueOrt {
    pub spur: Option<usize>,
    pub schlag: f64,
    pub takt: f64,
}

/// Leeres Muster mit Clip an einer Stelle der Spur anlegen (Rechtsklick-Menü der Spurfläche):
/// neues Muster (ein Takt, Zeilen passend zur Spur), der Clip ist `laenge` Schläge lang.
/// Liefert die ID des Clips; `None`, wenn die Spur keine MIDI-Spur ist.
pub fn muster_hier_anlegen(p: &mut Projekt, spur: usize, position: f64, laenge: f64) -> Option<String> {
    let id = leeres_muster(p, spur)?;
    p.muster_clip_anlegen(spur, &id, position, laenge.max(b::MIN_CLIP))
}

/// Eintrag [`MENUE_LEERES_MUSTER`] im Rechtsklick-Menü der leeren Spurfläche. Gesperrt, wenn
/// die Stelle nicht auf einer MIDI-Spur liegt.
pub fn flaechen_menue(ui: &mut egui::Ui, p: &mut Projekt, auswahl: &mut Auswahl, ort: Option<MenueOrt>) {
    let ziel = ort.and_then(|o| o.spur.filter(|&si| p.spuren.get(si).is_some_and(|s| s.art == SpurArt::Midi)).map(|si| (si, o)));
    let resp = malen::menue_eintrag(ui, MENUE_LEERES_MUSTER, "", ziel.is_some());
    let Some((si, o)) = ziel else {
        resp.on_hover_text("Muster liegen auf MIDI-Spuren");
        return;
    };
    if resp.clicked() {
        if let Some(id) = muster_hier_anlegen(p, si, o.schlag, o.takt) {
            auswahl.clips = vec![id];
            auswahl.spur = Some(p.spuren[si].id.clone());
        }
        ui.close();
    }
}

/// Muster aus der Leiste „Steps“ auf eine Spur ablegen. `muster` = `None`: neues leeres
/// Muster. `spur` = `None`: neue Spur mit Drum-Kit. Der Clip ist einen Durchgang lang.
/// Liefert die ID des Clips; `None`, wenn die Spur keine MIDI-Spur ist.
pub fn muster_ablegen(p: &mut Projekt, auswahl: &mut Auswahl, spur: Option<usize>, schlag: f64, muster: Option<&str>) -> Option<String> {
    if spur.is_some_and(|si| p.spuren.get(si).is_none_or(|s| s.art != SpurArt::Midi)) {
        return None;
    }
    if muster.is_some_and(|id| p.muster(id).is_none()) {
        return None;
    }
    let si = spur.unwrap_or_else(|| drum_spur_anlegen(p));
    let id = match muster {
        Some(id) => {
            kit_sichern(&mut p.spuren[si]);
            zeilen_fuer_spur(p, id, si);
            id.to_string()
        }
        None => leeres_muster(p, si)?,
    };
    let dauer = p.muster(&id)?.dauer();
    let clip = p.muster_clip_anlegen(si, &id, schlag, dauer)?;
    auswahl.clips = vec![clip.clone()];
    auswahl.spur = Some(p.spuren[si].id.clone());
    Some(clip)
}

/// Ein Sample des Projekts als Klang ins Drum-Kit der Spur des Muster-Clips `clip_id` legen und
/// im Muster eine Zeile dafür anlegen. Liefert die ID der Zeile. `Err` mit Klartext, wenn die
/// Spur über ein Plugin spielt oder das Kit voll ist.
pub fn klang_als_zeile(p: &mut Projekt, clip_id: &str, name: &str, sample: SampleVerweis) -> Result<String, String> {
    let (si, ci) = b::clip_finden(p, clip_id).ok_or("Den Clip gibt es nicht mehr")?;
    let ClipInhalt::Muster(mc) = &p.spuren[si].clips[ci].inhalt else { return Err("Kein Muster-Clip".into()) };
    let muster_id = mc.muster.clone();
    let spur = &mut p.spuren[si];
    if let Some(g) = spur.kanal.geraete.iter().find(|g| g.instrument) {
        return Err(format!("„{}“ spielt über {}. Samples kommen nur ins eingebaute Drum-Kit.", spur.name, g.name));
    }
    let kit = spur.drumkit_mut().ok_or("Samples passen nur auf eine MIDI-Spur")?;
    let ton = kit.klang_hinzufuegen(name, sample).ok_or("Das Drum-Kit ist voll (128 Klänge)")?;
    let farbe = kit.klang(ton).map(|k| k.farbe).unwrap_or(0);
    let m = p.muster_mut(&muster_id).ok_or("Das Muster gibt es nicht mehr")?;
    Ok(m.zeile_hinzufuegen(name, ton, farbe))
}

/// Stammt der Name eines Klangs noch von seinem Sample (Dateiname ohne Endung, bei einem
/// Werks-Klang der Name der Rolle)? Dann folgt er einem neuen Sample; sonst hat ihn jemand von
/// Hand vergeben, und er bleibt ([`klang_ersetzen`]).
pub fn name_vom_sample(k: &osynth_modell::Klang) -> bool {
    let stamm = std::path::Path::new(&k.sample.datei).file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    k.name == stamm || crate::werkskit::ist_werksname(&k.name, &k.sample.datei)
}

/// **Sample auf eine vorhandene Zeile** (Stevens Antwort st-m-07, wie Abletons Drum Rack): Das
/// Sample ersetzt den Klang, den die Zeile `zeile_id` im Muster des Clips `clip_id` spielt.
/// Steps, Stumm und Solo der Zeile und Lautstärke, Pan, Tonhöhe, Choke-Gruppe und Farbe des
/// Klangs bleiben. Der Name folgt dem neuen Sample, außer er wurde von Hand vergeben
/// ([`name_vom_sample`]). Der Klang gehört dem Kit der Spur: Er klingt danach in allen Mustern
/// der Spur neu. Hat die Zeile noch keinen Klang im Kit, bekommt ihr Ton einen. `Err` mit
/// Klartext, wenn die Spur über ein Plugin spielt.
pub fn klang_ersetzen(p: &mut Projekt, clip_id: &str, zeile_id: &str, name: &str, sample: SampleVerweis) -> Result<String, String> {
    let (si, ci) = b::clip_finden(p, clip_id).ok_or("Den Clip gibt es nicht mehr")?;
    let ClipInhalt::Muster(mc) = &p.spuren[si].clips[ci].inhalt else { return Err("Kein Muster-Clip".into()) };
    let muster_id = mc.muster.clone();
    let Projekt { muster, spuren, .. } = p;
    let spur = &mut spuren[si];
    if let Some(g) = spur.kanal.geraete.iter().find(|g| g.instrument) {
        return Err(format!("„{}“ spielt über {}. Samples kommen nur ins eingebaute Drum-Kit.", spur.name, g.name));
    }
    let z = muster.iter_mut().find(|m| m.id == muster_id).and_then(|m| m.zeile_mut(zeile_id)).ok_or("Die Zeile gibt es nicht mehr")?;
    let kit = spur.drumkit_mut().ok_or("Samples passen nur auf eine MIDI-Spur")?;
    match kit.klang_mut(z.ton) {
        Some(k) => {
            if name_vom_sample(k) {
                k.name = name.to_string();
                z.name = name.to_string();
            }
            k.sample = sample;
        }
        None => {
            let mut k = osynth_modell::Klang::neu(name, z.ton, sample);
            k.farbe = z.farbe;
            kit.klang_setzen(k);
            z.name = name.to_string();
        }
    }
    Ok(zeile_id.to_string())
}

/// Muster umbenennen. Clips, die wie das Muster hießen, heißen danach wie das Muster.
pub fn muster_umbenennen(p: &mut Projekt, id: &str, neu: &str) {
    let neu = neu.trim();
    let Some(m) = p.muster_mut(id) else { return };
    if neu.is_empty() || m.name == neu {
        return;
    }
    let alt = std::mem::replace(&mut m.name, neu.to_string());
    for c in p.spuren.iter_mut().flat_map(|s| s.clips.iter_mut()) {
        if matches!(&c.inhalt, ClipInhalt::Muster(mc) if mc.muster == id) && c.name == alt {
            c.name = neu.to_string();
        }
    }
}

/// „1 Takt“, „2 Takte“, „1,5 Takte“ für die Länge eines Musters.
pub fn laenge_text(schlaege: f64, t: Taktart) -> String {
    let takte = schlaege / t.schlaege_pro_takt();
    let stellen = if (takte - takte.round()).abs() < 1e-9 { 0 } else if (takte * 2.0 - (takte * 2.0).round()).abs() < 1e-9 { 1 } else { 2 };
    format!("{} {}", theme::zahl(takte, stellen), if (takte - 1.0).abs() < 1e-9 { "Takt" } else { "Takte" })
}

/// Step, der gerade läuft: der Clip unter dem Playhead, der dieses Muster spielt.
pub fn laufender_step(p: &Projekt, m: &Muster, status: &Status) -> Option<u16> {
    if !status.spielt {
        return None;
    }
    p.spuren.iter().flat_map(|s| s.clips.iter()).filter(|c| !c.stumm && matches!(&c.inhalt, ClipInhalt::Muster(mc) if mc.muster == m.id)).find_map(|c| {
        let t = status.position - c.position;
        (t >= 0.0 && t < c.laenge).then(|| {
            let s = muster::clip_schleife(c, m);
            m.step_bei((t + s.versatz).rem_euclid(s.laenge))
        })
    })
}

/// Aktionen des Step-Sequencers, die die Sitzung brauchen (Sample importieren).
#[derive(Clone, Debug)]
pub enum StepsAktion {
    /// Sample des Projekts als neue Zeile; mit `zeile` ersetzt es den Klang dieser Zeile (st-m-07)
    Sample { clip: String, sample: SampleVerweis, zeile: Option<String> },
    /// Datei (Bibliothek oder von außen) importieren und als neue Zeile bzw. als neuer Klang
    /// der Zeile `zeile`
    Datei { clip: String, pfad: PathBuf, zeile: Option<String> },
    /// Liste „Steps“: neues leeres Muster im Projekt (ohne Clip)
    MusterNeu,
    MusterUmbenennen(String, String),
    MusterDuplizieren(String),
    /// Muster aus dem Projekt nehmen. Nur ohne Clips ([`loesch_sperre`], st-o-03).
    MusterLoeschen(String),
}

/// Kann der Muster-Clip `clip_id` ein Sample als Zeile annehmen? (Die Spur spielt über das
/// eingebaute Drum-Kit bzw. hat noch kein Instrument.) Sonst der Grund als Klartext.
pub fn kit_moeglich(p: &Projekt, clip_id: &str) -> Result<(), String> {
    let (si, ci) = b::clip_finden(p, clip_id).ok_or("Den Clip gibt es nicht mehr")?;
    if !matches!(p.spuren[si].clips[ci].inhalt, ClipInhalt::Muster(_)) {
        return Err("Kein Muster-Clip".into());
    }
    let spur = &p.spuren[si];
    match spur.kanal.geraete.iter().find(|g| g.instrument) {
        Some(g) => Err(format!("„{}“ spielt über {}. Samples kommen nur ins eingebaute Drum-Kit.", spur.name, g.name)),
        None => Ok(()),
    }
}

/// Warum sich ein Muster nicht löschen lässt (Stevens Antwort st-o-03: Löschen nur, wenn kein
/// Clip das Muster benutzt): „Wird von 3 Clips benutzt“. `None` = es lässt sich löschen.
pub fn loesch_sperre(p: &Projekt, id: &str) -> Option<String> {
    match p.muster_clips(id) {
        0 => None,
        1 => Some("Wird von einem Clip benutzt".into()),
        n => Some(format!("Wird von {n} Clips benutzt")),
    }
}

/// Muster aus dem Projekt nehmen, wenn kein Clip es benutzt. Sonst bleibt alles, wie es ist,
/// und der Grund kommt als Klartext zurück.
pub fn muster_loeschen(p: &mut Projekt, id: &str) -> Result<(), String> {
    if let Some(grund) = loesch_sperre(p, id) {
        let name = p.muster(id).map(|m| m.name.clone()).unwrap_or_default();
        return Err(format!("„{name}“ bleibt: {grund}. Erst die Clips löschen."));
    }
    p.muster_entfernen(id);
    Ok(())
}

/// Muster duplizieren (eigene IDs, Name „Beat A (Kopie)“ wie beim Eigenständig-Machen, siehe
/// [`DUPLIKAT_HEISST_KOPIE`]), ohne Clip. Liefert die ID der Kopie.
pub fn muster_duplizieren(p: &mut Projekt, id: &str) -> Option<String> {
    let i = p.muster.iter().position(|m| m.id == id)?;
    let mut kopie = p.muster[i].clone();
    kopie.id = osynth_modell::neue_id("muster");
    for z in &mut kopie.zeilen {
        z.id = osynth_modell::neue_id("zeile");
    }
    kopie.name = if DUPLIKAT_HEISST_KOPIE {
        p.muster_kopie_name(&kopie.name)
    } else {
        let basis = match kopie.name.rsplit_once(' ') {
            Some((b, nr)) if !b.is_empty() && nr.parse::<u32>().is_ok() => b.to_string(),
            _ => kopie.name.clone(),
        };
        (2..).map(|n| format!("{basis} {n}")).find(|n| !p.muster.iter().any(|m| &m.name == n)).expect("endlos viele Namen")
    };
    let neu = kopie.id.clone();
    p.muster.insert(i + 1, kopie);
    Some(neu)
}

/// Einträge für Muster-Clips im Kontextmenü eines Clips im Arrangement: „Eigenständig machen“
/// trennt für die gewählten Clips eine Kopie des Musters ab (Logic: „In neues Pattern umwandeln“).
pub fn clip_menue(ui: &mut egui::Ui, p: &mut Projekt, clip_id: &str) {
    let Some(c) = b::clip(p, clip_id) else { return };
    let ClipInhalt::Muster(mc) = &c.inhalt else { return };
    let geteilt = p.muster_clips(&mc.muster) > 1;
    let tipp = if geteilt { "Dieser Clip bekommt eine eigene Kopie des Musters" } else { "Nur dieser Clip benutzt das Muster" };
    if malen::menue_eintrag(ui, "Eigenständig machen", "", geteilt).on_hover_text(tipp).clicked() {
        p.muster_eigenstaendig(clip_id);
        ui.close();
    }
}

impl crate::sitzung::Sitzung {
    /// **Drum-Kit einer Spur aus einer Datei befüllen** (Drummer, OSY-27; in der Oberfläche das
    /// Ziehen eines Samples in den Step-Sequencer): Die Datei kommt als Sample ins Projekt (das
    /// Projekt behält seine eigene Kopie), der Klang ins Kit der Spur `spur_id` (angelegt, wenn
    /// sie noch keins hat). `ton` = `Some`: der Klang auf diesem Ton wird ersetzt bzw. angelegt;
    /// `None`: Ton nach dem Namen (`muster::klang_vorschlag`), sonst der nächste freie.
    /// Liefert den Ton des Klangs. Lautstärke, Pan, Tonhöhe und Choke-Gruppe danach über
    /// `Spur::drumkit` → `DrumKit::klang_mut(ton)`.
    pub fn kit_klang_importieren(&mut self, spur_id: &str, datei: &std::path::Path, name: &str, ton: Option<u8>) -> Result<u8, String> {
        if self.projekt.spur(spur_id).is_none_or(|s| s.art != SpurArt::Midi) {
            return Err("Ein Drum-Kit gibt es nur auf MIDI-Spuren".into());
        }
        let info = self.sample_importieren(datei)?;
        let kit = self.projekt.spur_mut(spur_id).and_then(|s| s.drumkit_mut()).ok_or("Die Spur gibt es nicht mehr")?;
        match ton {
            Some(ton) => {
                kit.klang_setzen(osynth_modell::Klang::neu(name, ton, info.sample));
                Ok(ton.min(127))
            }
            None => kit.klang_hinzufuegen(name, info.sample).ok_or_else(|| "Das Drum-Kit ist voll (128 Klänge)".into()),
        }
    }
}

// ---------------------------------------------------------------------------
// Vorschau im Clip (Arrangement)
// ---------------------------------------------------------------------------

const STEP_TILE_PX: f32 = 1024.0;
const STEP_CACHE_MAX: usize = 512;

#[derive(Clone)]
struct StepCacheEintrag {
    lokal: std::sync::Arc<egui::Mesh>,
    zuletzt_pos: Option<(u32, u32)>,
    verschoben: Option<std::sync::Arc<egui::Mesh>>,
    zuletzt: u64,
}

#[derive(Clone, Default)]
struct StepMeshCache {
    eintraege: std::collections::HashMap<u64, StepCacheEintrag>,
    takt: u64,
}

fn step_mesh_cache_id() -> Id {
    Id::unique("osynth-steps-clip-mesh-cache")
}

/// Projektwechsel: zwischengespeicherte Step-Clip-Meshes freigeben.
pub fn caches_zuruecksetzen(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        d.remove_temp::<StepMeshCache>(step_mesh_cache_id());
    });
}

fn step_mesh_schluessel(
    c: &Clip,
    m: &Muster,
    hoehe_px: u32,
    px_pro_schlag: f64,
    ppp: f32,
    hell: bool,
    tile: u32,
) -> u64 {
    use std::hash::{Hash, Hasher};
    struct Fnv(u64);
    impl Hasher for Fnv {
        fn finish(&self) -> u64 {
            self.0
        }
        fn write(&mut self, bytes: &[u8]) {
            for &b in bytes {
                self.0 ^= b as u64;
                self.0 = self.0.wrapping_mul(0x0000_0100_0000_01B3);
            }
        }
    }
    let mut h = Fnv(0xcbf2_9ce4_8422_2325);
    c.id.hash(&mut h);
    c.laenge.to_bits().hash(&mut h);
    if let Some(s) = c.loop_werte() {
        1u8.hash(&mut h);
        s.laenge.to_bits().hash(&mut h);
        s.versatz.to_bits().hash(&mut h);
    } else {
        0u8.hash(&mut h);
    }
    hoehe_px.hash(&mut h);
    px_pro_schlag.to_bits().hash(&mut h);
    ppp.to_bits().hash(&mut h);
    hell.hash(&mut h);
    tile.hash(&mut h);
    m.id.hash(&mut h);
    m.laenge.hash(&mut h);
    (m.schritt as u8).hash(&mut h);
    m.swing.to_bits().hash(&mut h);
    m.zeilen.len().hash(&mut h);
    for z in &m.zeilen {
        m.hoerbar(z).hash(&mut h);
        z.steps.len().hash(&mut h);
        for s in &z.steps {
            s.nr.hash(&mut h);
            s.anschlag.hash(&mut h);
        }
    }
    h.finish()
}

/// Steps eines Musters im Clipkörper: je Zeile eine Reihe kurzer Striche, in jedem Durchgang
/// (Entwurf: `punkte()` in `gemeinsam.js`). `cr` = Rechteck des Clips.
/// Gebündelt in einem Clip-lokalen `egui::Mesh` (pixelgleich zu `CornerRadius = 0.0`,
/// gekachelt und beim Scrollen ohne Neubau wiederverwendet).
pub fn clip_vorschau(pa: &Painter, cr: Rect, c: &Clip, m: &Muster, px_pro_schlag: f64) {
    let kopf = 17.0f32.min(cr.height());
    let koerper = Rect::from_min_max(pos2(cr.min.x, cr.min.y + kopf), cr.max);
    let n = m.zeilen.len();
    if n == 0 || koerper.height() < 4.0 {
        return;
    }
    let clip_r = koerper.intersect(pa.clip_rect());
    if !clip_r.is_positive() {
        return;
    }
    let pa = pa.with_clip_rect(clip_r);
    let sichtbar = pa.clip_rect();
    let ppp = pa.pixels_per_point();
    let hell = theme::ist_hell();
    let origin = pos2(malen::px(cr.min.x, ppp), malen::px(cr.min.y, ppp));
    let origin_key = (origin.x.to_bits(), origin.y.to_bits());
    let clip_w = ((c.laenge * px_pro_schlag) as f32).max(cr.width());
    let vis_l0 = (sichtbar.min.x - origin.x).max(0.0);
    let vis_l1 = (sichtbar.max.x - origin.x).min(clip_w);
    if vis_l1 <= vis_l0 {
        return;
    }
    let tile_a = (vis_l0 / STEP_TILE_PX).floor().max(0.0) as u32;
    let tile_b = (vis_l1 / STEP_TILE_PX).ceil().max(0.0) as u32;
    let hoehe_px = (cr.height() * ppp).round().max(0.0) as u32;
    let cache_id = step_mesh_cache_id();

    let zh = ((koerper.height() - 4.0) / n as f32).min(9.0);
    let oben_lokal = (koerper.center().y - origin.y) - zh * n as f32 / 2.0;
    // (OSY-79: bei stark verkleinerter Oberfläche ist ein Bildpunkt größer als 4 Punkte)
    let h = (zh * 0.55).min(4.0).max(1.0 / ppp);
    let schritt = m.schritt.schlaege();
    let b = ((schritt * px_pro_schlag) as f32 * 0.7).max(1.5);
    let steps = m.steps();

    for tile in tile_a..tile_b {
        let tx0 = tile as f32 * STEP_TILE_PX;
        let tx1 = ((tile + 1) as f32 * STEP_TILE_PX).min(clip_w);
        if tx1 <= tx0 {
            continue;
        }
        let key = step_mesh_schluessel(c, m, hoehe_px, px_pro_schlag, ppp, hell, tile);
        let treffer: Option<std::sync::Arc<egui::Mesh>> = pa.ctx().data_mut(|d| {
            let cache = d.get_temp_mut_or_default::<StepMeshCache>(cache_id);
            let e = cache.eintraege.get_mut(&key)?;
            cache.takt = cache.takt.wrapping_add(1);
            e.zuletzt = cache.takt;
            if e.zuletzt_pos == Some(origin_key)
                && let Some(ref v) = e.verschoben
            {
                return Some(std::sync::Arc::clone(v));
            }
            if e.lokal.vertices.is_empty() {
                e.zuletzt_pos = Some(origin_key);
                e.verschoben = Some(std::sync::Arc::clone(&e.lokal));
                return Some(std::sync::Arc::clone(&e.lokal));
            }
            let mut kopie = (*e.lokal).clone();
            kopie.translate(vec2(origin.x, origin.y));
            let arc = std::sync::Arc::new(kopie);
            e.zuletzt_pos = Some(origin_key);
            e.verschoben = Some(std::sync::Arc::clone(&arc));
            Some(arc)
        });
        if let Some(netz) = treffer {
            if !netz.vertices.is_empty() {
                pa.add(egui::Shape::Mesh(netz));
            }
            continue;
        }

        let mut mesh = egui::Mesh::default();
        for ab in muster::clip_abschnitte(c, m) {
            let xa = (ab.anfang * px_pro_schlag) as f32;
            let xe = (ab.ende * px_pro_schlag) as f32;
            if xe < tx0 {
                continue;
            }
            if xa > tx1 {
                break;
            }
            for (zi, z) in m.zeilen.iter().enumerate() {
                let y = oben_lokal + zi as f32 * zh + (zh - h) / 2.0;
                let hoerbar = m.hoerbar(z);
                for s in z.steps.iter().filter(|s| s.nr < steps) {
                    let t = m.step_zeit(s.nr);
                    if t < ab.inhalt || t >= ab.inhalt + (ab.ende - ab.anfang) {
                        continue;
                    }
                    let x = xa + ((t - ab.inhalt) * px_pro_schlag) as f32 + 1.0;
                    if x >= tx1 || x + b <= tx0 {
                        continue;
                    }
                    let deck = if hoerbar { 0.45 + 0.5 * s.anschlag as f32 / 127.0 } else { 0.25 };
                    let r = malen::px_rect(Rect::from_min_size(pos2(x, y), vec2(b.min((xe - x).max(1.0)), h)), ppp);
                    // Auf Kachelgrenzen klemmen, damit keine Step-Linie an der Naht doppelt gezeichnet wird
                    let rx0 = r.min.x.max(tx0);
                    let rx1 = r.max.x.min(tx1);
                    if rx1 <= rx0 {
                        continue;
                    }
                    let step_f = if hell {
                        theme::t_hi().gamma_multiply(deck * 0.78)
                    } else {
                        theme::WEISS.gamma_multiply(deck)
                    };
                    let i = mesh.vertices.len() as u32;
                    mesh.colored_vertex(pos2(rx0, r.min.y), step_f);
                    mesh.colored_vertex(pos2(rx1, r.min.y), step_f);
                    mesh.colored_vertex(pos2(rx1, r.max.y), step_f);
                    mesh.colored_vertex(pos2(rx0, r.max.y), step_f);
                    mesh.add_triangle(i, i + 1, i + 2);
                    mesh.add_triangle(i, i + 2, i + 3);
                }
            }
        }
        let lokal = std::sync::Arc::new(mesh);
        let verschoben = if lokal.vertices.is_empty() {
            std::sync::Arc::clone(&lokal)
        } else {
            let mut kopie = (*lokal).clone();
            kopie.translate(vec2(origin.x, origin.y));
            std::sync::Arc::new(kopie)
        };
        pa.ctx().data_mut(|d| {
            let cache = d.get_temp_mut_or_default::<StepMeshCache>(cache_id);
            cache.takt = cache.takt.wrapping_add(1);
            if cache.eintraege.len() >= STEP_CACHE_MAX && !cache.eintraege.contains_key(&key) {
                let mut alt: Vec<(u64, u64)> = cache.eintraege.iter().map(|(&k, v)| (v.zuletzt, k)).collect();
                let entfernen = (STEP_CACHE_MAX / 4).min(alt.len());
                if entfernen > 0 {
                    alt.select_nth_unstable_by_key(entfernen - 1, |(t, _)| *t);
                    for (_, k) in alt.into_iter().take(entfernen) {
                        cache.eintraege.remove(&k);
                    }
                }
            }
            cache.eintraege.insert(
                key,
                StepCacheEintrag {
                    lokal,
                    zuletzt_pos: Some(origin_key),
                    verschoben: Some(std::sync::Arc::clone(&verschoben)),
                    zuletzt: cache.takt,
                },
            );
        });
        if !verschoben.vertices.is_empty() {
            pa.add(egui::Shape::Mesh(verschoben));
        }
    }
}

// ---------------------------------------------------------------------------
// Lage der Zeilen und Steps
// ---------------------------------------------------------------------------

/// Wo Zeilen und Steps im letzten Bild lagen (Bildschirmkoordinaten). Für die Bedienung und
/// für Tests und Bilder.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lage {
    /// Fläche der Zeilen (ohne Anschlag-Bereich und Bildlaufleisten)
    pub flaeche: Rect,
    /// linke Kante des ersten Steps ohne Bildlauf
    pub steps_x: f32,
    pub scroll_x: f32,
    pub scroll_y: f32,
    /// Steps je Gruppe (4, bei Triolen 3)
    pub gruppe: usize,
    pub zeilen: usize,
    pub steps: u16,
    /// Anschlag-Bereich, wenn er offen ist
    pub anschlag: Option<Rect>,
    /// Maße dieses Bilds (OSY-27: kompakt neben dem Drummer)
    pub masse: Masse,
}

impl Default for Lage {
    fn default() -> Self {
        Lage { flaeche: Rect::NOTHING, steps_x: 0.0, scroll_x: 0.0, scroll_y: 0.0, gruppe: 4, zeilen: 0, steps: 16, anschlag: None, masse: Masse::NORMAL }
    }
}

/// Abstand der linken Kante des Steps `nr` vom ersten Step (gewöhnliche Maße).
pub fn step_versatz(nr: u16, gruppe: usize) -> f32 {
    Masse::NORMAL.versatz(nr, gruppe)
}

/// Breite von `n` Steps (gewöhnliche Maße).
pub fn steps_breite(n: u16, gruppe: usize) -> f32 {
    Masse::NORMAL.breite(n, gruppe)
}

impl Lage {
    /// Obere Kante der Zeile `i`.
    pub fn zeile_y(&self, i: usize) -> f32 {
        self.flaeche.min.y + i as f32 * self.masse.zeile_h - self.scroll_y
    }

    /// Zeile unter y (auch die „+ Zeile“-Zeile zählt nicht).
    pub fn zeile_bei(&self, y: f32) -> Option<usize> {
        let i = ((y - self.flaeche.min.y + self.scroll_y) / self.masse.zeile_h).floor();
        (i >= 0.0 && (i as usize) < self.zeilen).then_some(i as usize)
    }

    pub fn step_x(&self, nr: u16) -> f32 {
        self.steps_x - self.scroll_x + self.masse.versatz(nr, self.gruppe)
    }

    /// Knopf des Steps `nr` in Zeile `i`.
    pub fn step_rect(&self, i: usize, nr: u16) -> Rect {
        let m = self.masse;
        Rect::from_min_size(pos2(self.step_x(nr), self.zeile_y(i) + (m.zeile_h - m.step_h) / 2.0), vec2(m.step_b, m.step_h))
    }

    /// Step unter x: die Lücke rechts neben einem Knopf gehört noch zu ihm (Malen ohne Löcher).
    pub fn step_bei(&self, x: f32) -> Option<u16> {
        let rel = x - self.steps_x + self.scroll_x;
        if rel < 0.0 {
            return None;
        }
        let m = self.masse;
        (0..self.steps).rev().find(|&nr| rel >= m.versatz(nr, self.gruppe)).filter(|&nr| nr + 1 < self.steps || rel <= m.versatz(nr, self.gruppe) + m.step_b + STEP_ABSTAND)
    }

    /// Namensfeld der Zeile `i`.
    pub fn name_rect(&self, i: usize) -> Rect {
        Rect::from_min_size(pos2(self.flaeche.min.x + RAND, self.zeile_y(i)), vec2(self.masse.name_b, self.masse.zeile_h))
    }

    fn ms_x(&self) -> f32 {
        self.flaeche.min.x + RAND + self.masse.name_b + LUECKE
    }

    /// Knopf „M“ der Zeile `i`.
    pub fn stumm_rect(&self, i: usize) -> Rect {
        Rect::from_min_size(pos2(self.ms_x(), self.zeile_y(i) + (self.masse.zeile_h - MS_H) / 2.0), vec2(MS_B, MS_H))
    }

    /// Knopf „S“ der Zeile `i`.
    pub fn solo_rect(&self, i: usize) -> Rect {
        self.stumm_rect(i).translate(vec2(MS_B + LUECKE, 0.0))
    }

    /// Regler Nummer `k` (0 = Lautstärke, 1 = Pan, 2 = Tonhöhe) der Zeile `i`.
    pub fn regler_rect(&self, i: usize, k: usize) -> Rect {
        let x = self.ms_x() + 2.0 * (MS_B + LUECKE) + k as f32 * (REGLER + LUECKE);
        Rect::from_min_size(pos2(x, self.zeile_y(i) + (self.masse.zeile_h - REGLER) / 2.0), vec2(REGLER, REGLER))
    }

    /// Zeile „+ Zeile“ unter den Zeilen.
    pub fn plus_rect(&self) -> Rect {
        Rect::from_min_size(pos2(self.flaeche.min.x, self.zeile_y(self.zeilen)), vec2(self.flaeche.width(), self.masse.zeile_h))
    }
}

// ---------------------------------------------------------------------------
// Editor
// ---------------------------------------------------------------------------

pub struct StepDaten<'a> {
    pub projekt: &'a mut Projekt,
    pub status: &'a Status,
    pub aktionen: &'a mut Vec<Aktion>,
    /// Position einer Datei, die gerade von außen über das Fenster gezogen wird
    pub extern_ziehen: Option<Pos2>,
}

#[derive(Clone, Debug)]
struct Malen {
    zeile: String,
    /// `Some(anschlag)` = setzen, `None` = löschen
    wert: Option<u8>,
}

/// Welche Unterspur der Graph-Editor unten zeigt (OSY-69).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum StepSpur {
    #[default]
    Anschlag,
    Pan,
    Tonhoehe,
}

/// Was im Editor passiert ist (nach dem Zeichnen auf das Projekt angewandt).
#[derive(Clone, Debug)]
enum Tat {
    Step(String, u16, Option<u8>),
    Anschlag(String, u16, u8),
    StepPan(String, u16, i8),
    StepHalbtoene(String, u16, i8),
    Notenlaenge(String, f64),
    Huellkurve(String, KlangHuellkurve),
    Stumm(String),
    Solo(String),
    Pegel(String, f64),
    Pan(String, f64),
    Halbtoene(String, f64),
    Choke(String, u8),
    Ton(String, u8),
    Waehlen(String),
    Anhoeren(String),
    Umbenennen(String, String),
    Duplizieren(String),
    Loeschen(String),
    Fuellen(String, u16),
    Schieben(String, i32),
    Leeren(String),
    Verschieben(String, usize),
    ZeileNeu(Option<u8>),
}

impl Tat {
    /// Ändert die Tat Steps oder Zeilen des Musters? (Anhören, Wählen und die Werte des Klangs
    /// im Kit nicht: Die schreibt der Drummer nicht.)
    fn schreibt(&self) -> bool {
        matches!(
            self,
            Tat::Step(..)
                | Tat::Anschlag(..)
                | Tat::StepPan(..)
                | Tat::StepHalbtoene(..)
                | Tat::Notenlaenge(..)
                | Tat::Ton(..)
                | Tat::Umbenennen(..)
                | Tat::Duplizieren(_)
                | Tat::Loeschen(_)
                | Tat::Fuellen(..)
                | Tat::Schieben(..)
                | Tat::Leeren(_)
                | Tat::Verschieben(..)
                | Tat::ZeileNeu(_)
        )
    }
}

/// Zustand des Step-Sequencers zwischen den Bildern.
pub struct StepEditor {
    /// gewählte Zeile (ID): ihr Anschlag steht im Anschlag-Bereich
    pub zeile: Option<String>,
    /// Graph-Editor unten offen (Knopf „Anschlag“ in der Leiste)
    pub anschlag_an: bool,
    /// Welche Größe der Graph-Editor unten bearbeitet (OSY-69: Anschlag, Pan, Tonhöhe)
    pub spur_modus: StepSpur,
    /// Regler je Zeile, Vorgabe [`REGLER_JE_ZEILE`]
    pub regler: ZeilenRegler,
    /// Anschlag neu gesetzter Steps
    pub anschlag_neu: u8,
    scroll_x: f32,
    scroll_y: f32,
    malen: Option<Malen>,
    /// letzter Punkt beim Ziehen im Anschlag-Bereich (für die Linie über mehrere Steps)
    anschlag_zug: Option<Pos2>,
    /// Zeile wird am Namen gezogen
    zeile_ziehen: Option<String>,
    umbenennen: Option<(String, String, bool)>,
    /// Strg+C: Steps einer Zeile
    ablage: Vec<Step>,
    /// Note, die gerade über die Spur angespielt wird (Klick auf einen Zeilennamen)
    klingt: Option<Angespielt>,
    swing_rest: f32,
    laenge_rest: f32,
    lage: Lage,
    /// Fläche des Editors im letzten Bild und der Clip darin (Ablegen von außen)
    ablage_ziel: Option<(Rect, String)>,
    /// Zeilen des letzten Bilds (IDs in der Reihenfolge der Anzeige), deren Klang ein
    /// abgelegtes Sample ersetzen kann; leer auf Spuren mit Plugin-Instrument (st-m-07)
    ablage_zeilen: Vec<String>,
    /// Darstellung dieses Bilds (OSY-27); die Vorgabe ist der gewöhnliche Step-Sequencer
    pub ansicht: Ansicht,
    /// Jemand hat Steps oder Zeilen von Hand geändert bzw. es bei gesperrter Ansicht versucht
    hand: bool,
    /// Werks-Kit, dessen Klänge „+ Zeile“ anbietet (OSY-27)
    pub werk: osynth_modell::drummer::KitArt,
}

impl Default for StepEditor {
    fn default() -> Self {
        StepEditor {
            zeile: None,
            anschlag_an: false,
            spur_modus: StepSpur::Anschlag,
            regler: REGLER_JE_ZEILE,
            anschlag_neu: STANDARD_ANSCHLAG,
            scroll_x: 0.0,
            scroll_y: 0.0,
            malen: None,
            anschlag_zug: None,
            zeile_ziehen: None,
            umbenennen: None,
            ablage: Vec::new(),
            klingt: None,
            swing_rest: 0.0,
            laenge_rest: 0.0,
            lage: Lage::default(),
            ablage_ziel: None,
            ablage_zeilen: Vec::new(),
            ansicht: Ansicht::default(),
            hand: false,
            werk: osynth_modell::drummer::KitArt::Druck,
        }
    }
}

/// Eine Note, die der Klick auf einen Zeilennamen über die Spur angespielt hat.
#[derive(Clone, Debug, PartialEq)]
struct Angespielt {
    spur: String,
    ton: u8,
    /// Zeit der Oberfläche (`egui::InputState::time`), zu der das Note-Aus fällig ist
    bis: f64,
}

/// Wem die Werte einer Zeile gehören: dem Klang im Drum-Kit oder (Plugin-Instrument) der Zeile.
struct ZeileInfo {
    name: String,
    /// Klang im Kit: (Lautstärke, Pan, Halbtöne, Choke, Sample, Hüllkurve)
    klang: Option<(f64, f64, f64, u8, SampleVerweis, KlangHuellkurve)>,
}

fn zeile_info(z: &osynth_modell::Zeile, kit: Option<&DrumKit>) -> ZeileInfo {
    match kit.and_then(|k| k.klang(z.ton)) {
        Some(k) => ZeileInfo { name: k.name.clone(), klang: Some((k.lautstaerke_db, k.pan, k.halbtoene, k.choke, k.sample.clone(), k.huellkurve)) },
        None => ZeileInfo { name: z.name.clone(), klang: None },
    }
}

fn step_farbe(farbe: Color32, anschlag: u8, grund: Color32) -> Color32 {
    // leiser Anschlag = blasser (Entwurf: `.lo` mit 55 % Deckkraft)
    let t = 0.5 + 0.5 * (anschlag.clamp(1, 127) as f32 - 1.0) / 126.0;
    theme::mischen(grund, farbe, t)
}

impl StepEditor {
    /// Lage der Zeilen und Steps im letzten Bild.
    pub fn lage(&self) -> Lage {
        self.lage
    }

    /// Was ein Sample macht, das im letzten Bild an `pos` abgelegt wird: der Clip des Editors
    /// und, wenn `pos` auf einer Zeile liegt, deren ID (ihr Klang wird ersetzt, st-m-07). Ohne
    /// Zeile entsteht eine neue. `None` = außerhalb des Step-Sequencers.
    pub fn ablage_bei(&self, pos: Pos2) -> Option<(String, Option<String>)> {
        let (_, clip) = self.ablage_ziel.as_ref().filter(|(r, _)| r.contains(pos))?;
        Some((clip.clone(), self.ersetzen_bei(&self.lage, pos).and_then(|i| self.ablage_zeilen.get(i).cloned())))
    }

    /// Zeile unter `pos`, deren Klang ein abgelegtes Sample ersetzt (Index in der Anzeige).
    fn ersetzen_bei(&self, lage: &Lage, pos: Pos2) -> Option<usize> {
        if self.ablage_zeilen.is_empty() || !lage.flaeche.contains(pos) {
            return None;
        }
        lage.zeile_bei(pos.y)
    }

    /// Hat seit dem letzten Aufruf jemand Steps oder Zeilen von Hand geändert (oder es bei
    /// gesperrter Ansicht versucht)? Setzt die Marke zurück.
    pub fn hand_nehmen(&mut self) -> bool {
        std::mem::take(&mut self.hand)
    }

    /// Waagrechter Bildlauf der Steps in Punkten; [`Lage::masse`] rechnet Steps um.
    pub fn bildlauf_x(&self) -> f32 {
        self.scroll_x
    }

    /// Bildlauf setzen (wird beim Zeichnen auf den Inhalt begrenzt).
    pub fn bildlauf_x_setzen(&mut self, x: f32) {
        self.scroll_x = x.max(0.0);
    }

    /// Wird der Editor in diesem Bild nicht gezeichnet (anderer Reiter, anderer Clip), gibt es
    /// dort kein Ablageziel.
    pub fn ausgeblendet(&mut self) {
        self.ablage_ziel = None;
        self.ablage_zeilen.clear();
    }

    fn muster_von(p: &Projekt, clip_id: &str) -> Option<(usize, String)> {
        let (si, ci) = b::clip_finden(p, clip_id)?;
        match &p.spuren[si].clips[ci].inhalt {
            ClipInhalt::Muster(mc) => Some((si, mc.muster.clone())),
            _ => None,
        }
    }

    // ------------------------------------------------------------ Leiste

    /// Kopfzeile rechts neben den Reitern: Name, Spur, Länge; rechts Schritt, Länge, Swing, Anschlag.
    pub fn kopfleiste(&mut self, ui: &mut egui::Ui, r: Rect, p: &mut Projekt, clip_id: &str) {
        let Some((si, mid)) = Self::muster_von(p, clip_id) else { return };
        let pa = ui.painter().with_clip_rect(r);
        let cy = r.center().y;
        let Some(m) = p.muster(&mid).cloned() else {
            pa.text(pos2(r.min.x, cy), Align2::LEFT_CENTER, "Das Muster dieses Clips fehlt", theme::schrift(theme::FS_BASIS), theme::t_3());
            return;
        };
        let mut rechts_ende = r.max.x;
        // OSY-27: neben dem Drummer stehen rechts dessen Knöpfe, Schritt und Länge gibt er vor
        if !self.ansicht.ohne_werte {
            // rechts nach links: Anschlag, Swing, Länge, Schritt
            let beschriftung = |pa: &Painter, x: f32, text: &str| -> f32 {
                let b = malen::textbreite(pa, text, theme::schrift(theme::FS_TEXT));
                pa.text(pos2(x - theme::abstand::M - b, cy), Align2::LEFT_CENTER, text, theme::schrift(theme::FS_TEXT), theme::t_2());
                x - theme::abstand::M - b
            };
            let mut x = r.max.x;
            let seg = Segment { text: Some("Anschlag".into()), chevron: true, an: self.anschlag_an, tipp: Some("Anschlag der gewählten Zeile als Balken zeigen und bearbeiten".into()), ..Default::default() };
            x -= malen::grp_breite(&pa, GrpArt::Klein, std::slice::from_ref(&seg));
            let (rs, _) = malen::grp(ui, Id::unique("steps-anschlag"), pos2(x, cy), GrpArt::Klein, &[seg]);
            if rs[0].clicked() {
                self.anschlag_an = !self.anschlag_an;
            }
            x -= theme::abstand::L;

            // Swing: senkrecht ziehen, Doppelklick = 0; bei Triolen ohne Wirkung
            let triole = m.schritt.triole();
            let swing = (m.swing_wert() * 100.0).round();
            let text = if triole { "–".to_string() } else { format!("{} %", theme::zahl(swing, 0)) };
            let seg = Segment { text: Some(text), min_b: Some(56.0), aus: triole, tipp: Some("Swing: 0 % gerade, 100 % triolisch (jeder zweite Step bei zwei Dritteln). Senkrecht ziehen, Doppelklick = 0 %".into()), ..Default::default() };
            x -= malen::grp_breite(&pa, GrpArt::Klein, std::slice::from_ref(&seg));
            let (rs, _) = malen::grp(ui, Id::unique("steps-swing"), pos2(x, cy), GrpArt::Klein, &[seg]);
            if !triole {
                let zr = rs[0].clone().interact(Sense::click_and_drag()).on_hover_cursor(CursorIcon::ResizeVertical);
                let mut neu = swing;
                if zr.dragged() {
                    self.swing_rest -= zr.drag_delta().y;
                    let d = (self.swing_rest / 2.0).trunc();
                    self.swing_rest -= d * 2.0;
                    neu += d as f64;
                }
                if zr.hovered() {
                    neu += widgets::mausrad(ui, &zr).round() as f64;
                }
                if zr.double_clicked() {
                    neu = 0.0;
                }
                if zr.drag_stopped() {
                    self.swing_rest = 0.0;
                }
                let neu = neu.clamp(0.0, 100.0);
                if neu != swing
                    && let Some(m) = p.muster_mut(&mid)
                {
                    m.swing = neu / 100.0;
                }
            }
            x = beschriftung(&pa, x, "Swing") - theme::abstand::L;

            // Länge in Steps: Menü mit üblichen Werten, senkrecht ziehen in einzelnen Steps
            let seg = Segment { text: Some(m.steps().to_string()), chevron: true, min_b: Some(56.0), tipp: Some("Länge in Steps: klicken für übliche Werte, senkrecht ziehen für einzelne Steps".into()), ..Default::default() };
            x -= malen::grp_breite(&pa, GrpArt::Klein, std::slice::from_ref(&seg));
            let (rs, _) = malen::grp(ui, Id::unique("steps-laenge"), pos2(x, cy), GrpArt::Klein, &[seg]);
            let mut laenge = m.steps();
            let zr = rs[0].clone().interact(Sense::drag());
            if zr.dragged() {
                self.laenge_rest -= zr.drag_delta().y;
                let d = (self.laenge_rest / 6.0).trunc();
                self.laenge_rest -= d * 6.0;
                laenge = (laenge as i32 + d as i32).clamp(1, MAX_STEPS as i32) as u16;
            }
            if zr.drag_stopped() {
                self.laenge_rest = 0.0;
            }
            egui::Popup::menu(&rs[0]).frame(malen::menue_rahmen()).gap(theme::abstand::XS).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                ui.set_min_width(170.0);
                ui.set_max_width(170.0);
                let g = m.schritt.gruppe() as u16;
                let werte: &[u16] = if g == 3 { &[3, 6, 12, 24, 48, 96] } else { &[4, 8, 12, 16, 24, 32, 48, 64] };
                for &w in werte {
                    let takte = laenge_text(w as f64 * m.schritt.schlaege(), p.taktart);
                    let neben = if w == laenge { malen::HAKEN.to_string() } else { takte };
                    if malen::menue_eintrag(ui, &format!("{w} Steps"), &neben, true).clicked() {
                        laenge = w;
                        ui.close();
                    }
                }
                malen::menue_trenner(ui);
                if malen::menue_eintrag(ui, "Ein Step mehr", "", laenge < MAX_STEPS).clicked() {
                    laenge += 1;
                }
                if malen::menue_eintrag(ui, "Ein Step weniger", "", laenge > 1).clicked() {
                    laenge -= 1;
                }
            });
            if laenge != m.steps()
                && let Some(m) = p.muster_mut(&mid)
            {
                m.laenge = laenge;
                p.muster_clips_abgleichen();
            }
            x = beschriftung(&pa, x, "Länge") - theme::abstand::L;

            // Schrittweite
            let breit = Schrittweite::ALLE.iter().map(|s| malen::grp_breite(&pa, GrpArt::Klein, &[Segment { text: Some(s.name().into()), chevron: true, ..Default::default() }])).fold(0.0, f32::max);
            let seg = Segment { text: Some(m.schritt.name().into()), chevron: true, min_b: Some(breit), tipp: Some("Schrittweite eines Steps".into()), ..Default::default() };
            x -= malen::grp_breite(&pa, GrpArt::Klein, std::slice::from_ref(&seg));
            let (rs, _) = malen::grp(ui, Id::unique("steps-schritt"), pos2(x, cy), GrpArt::Klein, &[seg]);
            let mut schritt = m.schritt;
            egui::Popup::menu(&rs[0]).frame(malen::menue_rahmen()).gap(theme::abstand::XS).show(|ui| {
                ui.set_min_width(140.0);
                for s in Schrittweite::ALLE {
                    if malen::menue_eintrag(ui, s.name(), if s == schritt { malen::HAKEN } else { "" }, true).clicked() {
                        schritt = s;
                        ui.close();
                    }
                }
            });
            if schritt != m.schritt
                && let Some(m) = p.muster_mut(&mid)
            {
                m.schritt = schritt;
                p.muster_clips_abgleichen();
            }
            rechts_ende = beschriftung(&pa, x, "Schritt") - theme::abstand::L;
        }

        // Links: Name (Doppelklick benennt um), daneben Spur und Länge (sauber gekürzt vor rechts)
        let font = theme::schrift_semibold(theme::FS_BASIS);
        let max_b = (rechts_ende - r.min.x).max(0.0);
        let nb = malen::textbreite(&pa, &m.name, font.clone()).min(max_b);
        let nr = Rect::from_min_size(pos2(r.min.x, cy - theme::H_M / 2.0), vec2(nb.max(40.0).min(max_b.max(40.0)), theme::H_M));
        let feld = Id::unique("steps-muster-name");
        let mut neu_name = m.name.clone();
        if !widgets::umbenennen_feld(ui, nr.expand2(vec2(theme::abstand::XS, 0.0)).translate(vec2(-theme::abstand::XS, 0.0)), feld, &mut neu_name, font.clone()) {
            let w = widgets::text_gekuerzt(&pa, Rect::from_x_y_ranges(r.min.x..=rechts_ende.max(r.min.x), r.min.y..=r.max.y), Align2::LEFT_CENTER, &m.name, font, theme::t_hi());
            let resp = ui.interact(nr, Id::unique("steps-muster-name-klick"), Sense::click()).on_hover_text("Doppelklick: Muster umbenennen");
            if resp.double_clicked() {
                widgets::umbenennen_starten(ui.ctx(), feld, &m.name);
            }
            if r.min.x + w + 16.0 < rechts_ende {
                let anzahl = p.muster_clips(&mid);
                let mehrfach = if anzahl > 1 { format!(" · {anzahl} Clips") } else { String::new() };
                let neben = format!(" · {} · {}{mehrfach}", p.spuren[si].name, laenge_text(m.dauer(), p.taktart));
                widgets::text_gekuerzt(&pa, Rect::from_x_y_ranges(r.min.x + w..=rechts_ende, r.min.y..=r.max.y), Align2::LEFT_CENTER, &neben, theme::schrift(theme::FS_BASIS), theme::t_2());
            }
        }
        if neu_name != m.name {
            muster_umbenennen(p, &mid, &neu_name);
        }
    }

    // ------------------------------------------------------------ Zeilen

    pub fn zeichnen(&mut self, ui: &mut egui::Ui, rect: Rect, d: StepDaten, clip_id: &str) {
        let StepDaten { projekt: p, status, aktionen, extern_ziehen } = d;
        let pa = ui.painter().with_clip_rect(rect);
        let ppp = ui.ctx().pixels_per_point();
        pa.rect_filled(rect, 0.0, theme::panel());
        self.ablage_ziel = None;
        let Some((si, mid)) = Self::muster_von(p, clip_id) else { return };
        let Some(mut m) = p.muster(&mid).cloned() else {
            pa.text(rect.center(), Align2::CENTER_CENTER, "Das Muster dieses Clips fehlt im Projekt", theme::schrift(theme::FS_BASIS), theme::t_3());
            return;
        };
        // OSY-27: Darstellung dieses Bilds (neben dem Drummer kompakt, gesperrt, nur Zeilen mit Schlägen)
        let ma = self.ansicht.masse;
        let gesperrt = self.ansicht.gesperrt;
        if let Some(ids) = &self.ansicht.sichtbar {
            m.zeilen.retain(|z| ids.contains(&z.id));
        }
        let m = m;
        if !gesperrt {
            self.ablage_ziel = Some((rect, clip_id.to_string()));
        }
        let spur = &p.spuren[si];
        let kit = spur.drumkit_aktiv().cloned();
        let plugin = spur.kanal.geraete.iter().find(|g| g.instrument).map(|g| g.name.clone());
        let gruppe = m.schritt.gruppe();
        let steps = m.steps();
        if self.zeile.as_deref().is_some_and(|id| m.zeile(id).is_none()) {
            self.zeile = None;
        }
        let laufend = laufender_step(p, &m, status);
        let mut taten: Vec<Tat> = Vec::new();

        // Aufteilung: Zeilen, darunter (wenn offen) der Anschlag-Bereich; Bildlaufleisten bei Bedarf
        let regler_n = if self.regler == ZeilenRegler::Drei { 3 } else { 1 };
        let steps_x = rect.min.x + ma.steps_ab(regler_n);
        let anschlag_r = (self.anschlag_an && ma.bedienung && rect.height() > ANSCHLAG_H + 2.0 * ZEILE_H).then(|| Rect::from_min_max(pos2(rect.min.x, rect.max.y - ANSCHLAG_H), rect.max));
        let unten = anschlag_r.map(|a| a.min.y).unwrap_or(rect.max.y);
        let inhalt_b = ma.breite(steps, gruppe) + RAND;
        // die Zeile „+ Zeile“ gibt es nur, wenn man Zeilen anlegen kann
        let inhalt_h = (m.zeilen.len() + usize::from(!gesperrt)) as f32 * ma.zeile_h;
        // af-09: Die Leisten liegen über der Fläche und nehmen keinen Platz weg
        let bl = 0.0;
        // OSY-27: mit Fenster kein Bildlauf, nur dessen Steps sind zu sehen
        let fenster = if steps == 0 {
            None
        } else {
            self.ansicht.fenster.map(|(von, anzahl)| {
                let von = von.min(steps - 1);
                (von, anzahl.clamp(1, steps - von))
            })
        };
        let waag = fenster.is_none() && inhalt_b > rect.max.x - steps_x;
        let senk = inhalt_h > unten - rect.min.y - if waag { bl } else { 0.0 };
        let flaeche = Rect::from_min_max(rect.min, pos2(rect.max.x - if senk { bl } else { 0.0 }, unten - if waag { bl } else { 0.0 }));
        let sicht_b = (flaeche.max.x - steps_x).max(1.0);
        self.scroll_x = match fenster {
            Some((von, _)) => ma.versatz(von, gruppe),
            None => self.scroll_x.clamp(0.0, (inhalt_b - sicht_b).max(0.0)),
        };
        self.scroll_y = self.scroll_y.clamp(0.0, (inhalt_h - flaeche.height()).max(0.0));
        let steps_rechts = match fenster {
            Some((von, anzahl)) => (steps_x + ma.versatz(von + anzahl - 1, gruppe) - ma.versatz(von, gruppe) + ma.step_b + 2.0).min(flaeche.max.x),
            None => flaeche.max.x,
        };
        let lage = Lage { flaeche, steps_x, scroll_x: self.scroll_x, scroll_y: self.scroll_y, gruppe, zeilen: m.zeilen.len(), steps, anschlag: anschlag_r, masse: ma };
        self.lage = lage;

        // Wird gerade ein Sample über den Editor gezogen (aus der Leiste oder von außen)? Auf
        // einer Zeile ersetzt es deren Klang, sonst entsteht eine neue Zeile (st-m-07).
        self.ablage_zeilen = if gesperrt || plugin.is_some() { Vec::new() } else { m.zeilen.iter().map(|z| z.id.clone()).collect() };
        let gezogen = crate::spuren::gezogen(ui.ctx()).filter(|g| matches!(g, Ziehgut::Sample(_) | Ziehgut::Datei(_)));
        let maus = ui.ctx().pointer_latest_pos();
        let ziel_leiste = gezogen.is_some() && maus.is_some_and(|m| rect.contains(m)) && ui.ctx().layer_id_at(maus.unwrap_or_default()).is_none_or(|l| l == ui.layer_id());
        let ziel_extern = extern_ziehen.is_some_and(|m| rect.contains(m));
        let ziel = (ziel_leiste || ziel_extern) && !gesperrt;
        let ziel_pos = if ziel_leiste { maus } else { extern_ziehen };
        let ersetzen = ziel_pos.filter(|_| ziel).and_then(|pos| self.ersetzen_bei(&lage, pos));

        // Mausrad: Zeilen senkrecht, mit Umschalt die Steps waagrecht
        if let Some(maus) = ui.ctx().pointer_hover_pos()
            && flaeche.contains(maus)
            && ui.ctx().layer_id_at(maus) == Some(ui.layer_id())
        {
            let (rad, mods) = ui.input(|i| (i.smooth_scroll_delta, i.modifiers));
            let (dx, dy) = if mods.shift { (rad.y + rad.x, 0.0) } else { (rad.x, rad.y) };
            if fenster.is_none() {
                self.scroll_x = (self.scroll_x - dx).clamp(0.0, (inhalt_b - sicht_b).max(0.0));
            }
            self.scroll_y = (self.scroll_y - dy).clamp(0.0, (inhalt_h - flaeche.height()).max(0.0));
        }

        let zp = pa.with_clip_rect(flaeche.intersect(pa.clip_rect()));
        let steps_clip = Rect::from_min_max(pos2(steps_x - 2.0, flaeche.min.y), pos2(steps_rechts, flaeche.max.y));
        let sp = pa.with_clip_rect(steps_clip.intersect(pa.clip_rect()));
        let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(flaeche).id_salt(("steps-zeilen", clip_id)));
        kind.set_clip_rect(flaeche.intersect(ui.clip_rect()));

        // Fläche der Steps: eine Bedienfläche für Malen und Löschen über alle Zeilen
        let gitter = Rect::from_min_max(pos2(steps_x, flaeche.min.y), pos2(steps_rechts, (lage.zeile_y(m.zeilen.len())).min(flaeche.max.y)));
        let gitter_resp = (gitter.is_positive()).then(|| kind.interact(gitter, Id::unique(("steps-gitter", clip_id)), Sense::click_and_drag()));

        for (i, z) in m.zeilen.iter().enumerate() {
            let y = lage.zeile_y(i);
            if y > flaeche.max.y || y + ma.zeile_h < flaeche.min.y {
                continue;
            }
            let zr = Rect::from_min_size(pos2(flaeche.min.x, y), vec2(flaeche.width(), ma.zeile_h));
            let info = zeile_info(z, kit.as_ref());
            let gewaehlt = self.zeile.as_deref() == Some(z.id.as_str());
            let hoerbar = m.hoerbar(z);
            if gewaehlt {
                // dezent, damit die leeren Step-Knöpfe (0x303034) darauf sichtbar bleiben
                zp.rect_filled(zr, 0.0, theme::step_zeile_aktiv());
            }
            malen::hstrich(&zp, zr.min.x, zr.max.x, zr.max.y - 1.0, theme::div());
            let farbe = theme::spurfarbe(z.farbe);
            let cy = zr.center().y;

            // Name mit Farbpunkt
            let nr = lage.name_rect(i);
            let umbenennen = self.umbenennen.as_ref().is_some_and(|(id, _, _)| id == &z.id);
            zp.circle_filled(pos2(nr.min.x + 4.0, cy), 4.0, if hoerbar { farbe } else { theme::t_3() });
            if umbenennen {
                self.umbenennen_feld(&mut kind, Rect::from_min_max(pos2(nr.min.x + 12.0, nr.min.y + 4.0), pos2(nr.max.x, nr.max.y - 4.0)), &mut taten);
            } else {
                let tr = Rect::from_min_max(pos2(nr.min.x + 15.0, nr.min.y), nr.max);
                widgets::text_gekuerzt(&zp, tr, Align2::LEFT_CENTER, &info.name, theme::schrift_medium(theme::FS_TEXT), if hoerbar { theme::t_hi() } else { theme::t_3() });
                let resp = kind.interact(nr, Id::unique(("steps-name", z.id.as_str())), Sense::click_and_drag());
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &info.name));
                let resp = resp.on_hover_text(if gesperrt { "Klick: anhören" } else { "Klick: wählen und anhören · Doppelklick: umbenennen · ziehen: umsortieren" });
                if resp.double_clicked() && !gesperrt {
                    self.umbenennen = Some((z.id.clone(), info.name.clone(), true));
                } else if resp.clicked() {
                    taten.push(Tat::Waehlen(z.id.clone()));
                    taten.push(Tat::Anhoeren(z.id.clone()));
                }
                if resp.drag_started() && !gesperrt {
                    self.zeile_ziehen = Some(z.id.clone());
                    taten.push(Tat::Waehlen(z.id.clone()));
                }
                if !gesperrt {
                    self.zeilen_menue(&resp, z, &info, steps, plugin.is_some(), &mut taten);
                }
            }

            // M, S und Regler (neben dem Drummer ausgeblendet, OSY-27)
            if ma.bedienung {
                if widgets::schalter(&mut kind, lage.stumm_rect(i), Id::unique(("steps-m", z.id.as_str())), Schalter::Stumm, z.stumm).on_hover_text("Zeile in diesem Muster stumm").clicked() {
                    taten.push(Tat::Stumm(z.id.clone()));
                }
                if widgets::schalter(&mut kind, lage.solo_rect(i), Id::unique(("steps-s", z.id.as_str())), Schalter::Solo, z.solo).on_hover_text("Nur diese Zeile (Solo in diesem Muster)").clicked() {
                    taten.push(Tat::Solo(z.id.clone()));
                }

                // Regler: Lautstärke (Klang im Kit bzw. Zeile), bei `Drei` dazu Pan und Tonhöhe des Klangs
                let (db, max_db) = match &info.klang {
                    Some(k) => (k.0, PEGEL_MAX_DB),
                    None => (z.lautstaerke_db, 0.0),
                };
                let tipp = if info.klang.is_some() { format!("Lautstärke {} (gilt für alle Muster der Spur)", theme::db(db)) } else { format!("Lautstärke {} (über den Anschlag, nur dieses Muster)", theme::db(db)) };
                let mut w = ((db - PEGEL_MIN_DB) / (max_db - PEGEL_MIN_DB)).clamp(0.0, 1.0).powf(2.0);
                let standard = ((0.0 - PEGEL_MIN_DB) / (max_db - PEGEL_MIN_DB)).powf(2.0);
                if kleiner_regler(&mut kind, lage.regler_rect(i, 0), Id::unique(("steps-pegel", z.id.as_str())), &mut w, standard, false, &tipp) {
                    let neu = ((PEGEL_MIN_DB + w.sqrt() * (max_db - PEGEL_MIN_DB)) * 10.0).round() / 10.0;
                    taten.push(Tat::Pegel(z.id.clone(), neu));
                }
                if regler_n == 3
                    && let Some(k) = &info.klang
                {
                    let mut w = (k.1 + 1.0) / 2.0;
                    if kleiner_regler(&mut kind, lage.regler_rect(i, 1), Id::unique(("steps-pan", z.id.as_str())), &mut w, 0.5, true, &format!("Pan {}", theme::pan(k.1))) {
                        taten.push(Tat::Pan(z.id.clone(), ((w * 2.0 - 1.0) * 100.0).round() / 100.0));
                    }
                    let mut w = (k.2 + HALBTOENE_MAX) / (2.0 * HALBTOENE_MAX);
                    if kleiner_regler(&mut kind, lage.regler_rect(i, 2), Id::unique(("steps-ht", z.id.as_str())), &mut w, 0.5, true, &format!("Tonhöhe {}", halbtoene_text(k.2))) {
                        taten.push(Tat::Halbtoene(z.id.clone(), ((w * 2.0 - 1.0) * HALBTOENE_MAX).round()));
                    }
                }
            }

            // Steps
            for nr in 0..steps {
                let sr = lage.step_rect(i, nr);
                if sr.max.x < steps_clip.min.x {
                    continue;
                }
                if sr.min.x > steps_clip.max.x {
                    break;
                }
                let sr = malen::px_rect(sr, ppp);
                let grund = if (nr as usize / gruppe) % 2 == 1 { theme::step_aus_gruppe() } else { theme::step_aus() };
                let laeuft = laufend == Some(nr);
                let st = z.step(nr);
                let c = match st {
                    Some(s) => {
                        let c = step_farbe(farbe, s.anschlag, grund);
                        let c = if hoerbar { c } else { step_farbe(theme::t_3(), s.anschlag, grund) };
                        if laeuft { malen::schattieren(c, 0.45) } else { c }
                    }
                    None if laeuft => malen::schattieren(grund, 0.16),
                    None => grund,
                };
                sp.rect_filled(sr, theme::ecke_s(), c);
                // Dezente Markierung, wenn der Step eigenen Pan- oder Tonhöhen-Versatz trägt (OSY-69)
                if let Some(s) = st
                    && (s.pan != 0 || s.halbtoene != 0)
                {
                    let dot = Rect::from_center_size(pos2(sr.center().x, sr.max.y - 3.5), vec2(4.0, 2.0));
                    sp.rect_filled(dot, theme::ecke_s(), theme::t_hi());
                }
            }
        }

        // Markierung der Ablage (st-m-07): Zeile umrandet = ihr Klang wird ersetzt;
        // Einfügelinie unter den Zeilen = neue Zeile. Im Stil der Ablage im Arrangement.
        let neue_zeile = ziel && plugin.is_none() && ersetzen.is_none();
        if let Some(i) = ersetzen {
            let zr = Rect::from_min_size(pos2(flaeche.min.x, lage.zeile_y(i)), vec2(flaeche.width(), ma.zeile_h - 1.0));
            zp.rect_stroke(malen::px_rect(zr, ppp), 0.0, Stroke::new(2.0, theme::amber()), StrokeKind::Inside);
        }
        let ersetzt_name = ersetzen.and_then(|i| m.zeilen.get(i)).map(|z| zeile_info(z, kit.as_ref()).name);

        // Zeile „+ Zeile“ mit Hinweis
        let pr = lage.plus_rect();
        if neue_zeile {
            let y = pr.min.y.min(flaeche.max.y - 1.0);
            if pr.min.y < flaeche.max.y {
                zp.rect_filled(Rect::from_min_max(pos2(pr.min.x, y), pos2(pr.max.x, pr.max.y.min(flaeche.max.y))), 0.0, crate::spuren::ablage_toenung());
            }
            crate::spuren::einfuegelinie(&zp, flaeche.min.x, flaeche.max.x, y);
        }
        if !gesperrt && pr.min.y < flaeche.max.y {
            let cy = pr.center().y;
            let plus_r = Rect::from_min_size(pos2(pr.min.x + RAND, pr.min.y), vec2(ma.name_b, ma.zeile_h));
            let resp = kind.interact(plus_r, Id::unique(("steps-plus", clip_id)), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "+ Zeile"));
            let farbe = if neue_zeile { theme::amber() } else if resp.hovered() { theme::t_hi() } else { theme::t_3() };
            zp.text(pos2(plus_r.min.x, cy), Align2::LEFT_CENTER, "+ Zeile", theme::schrift(theme::FS_TEXT), farbe);
            let was = gezogen.as_ref().map(ziehgut_name).filter(|n| !n.is_empty());
            let hinweis = match (&was, ziel, &plugin) {
                (Some(n), true, None) if ersetzt_name.is_some() => format!("Ersetzt den Klang von „{}“: {n}", ersetzt_name.as_deref().unwrap_or_default()),
                (None, true, None) if ersetzt_name.is_some() => format!("Ersetzt den Klang von „{}“", ersetzt_name.as_deref().unwrap_or_default()),
                (Some(n), true, None) => format!("Neue Zeile: {n}"),
                (_, true, None) => "Neue Zeile mit diesem Sample".to_string(),
                (_, true, Some(n)) => format!("Die Spur spielt über {n}: Samples kommen nur ins Drum-Kit"),
                (_, false, Some(n)) => format!("Eine Zeile ist eine Note für {n}"),
                (_, false, None) => "Sample hierher ziehen: neue Zeile · auf eine Zeile: ersetzt ihren Klang".to_string(),
            };
            zp.text(pos2(steps_x, cy), Align2::LEFT_CENTER, hinweis, theme::schrift(theme::FS_NEBEN), if ziel { theme::amber() } else { theme::t_3() });
            // Klick: Klang aus dem Kit, der in diesem Muster noch fehlt, bzw. eine weitere Note
            let fehlend: Vec<(u8, String)> = kit.iter().flat_map(|k| k.klaenge.iter()).filter(|k| m.zeile_fuer_ton(k.ton).is_none()).map(|k| (k.ton, k.name.clone())).collect();
            if kit.is_some() && plugin.is_none() {
                // bleibt offen, bis ein Eintrag gewählt oder daneben geklickt ist (Wahl des Werks-Kits)
                egui::Popup::menu(&resp).frame(malen::menue_rahmen()).gap(4.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                    ui.set_min_width(220.0);
                    ui.set_max_width(220.0);
                    malen::menue_titel(ui, "Klang aus dem Drum-Kit");
                    if fehlend.is_empty() {
                        malen::menue_eintrag(ui, if kit.as_ref().is_some_and(|k| k.klaenge.is_empty()) { "Das Kit ist noch leer" } else { "Alle Klänge des Kits haben eine Zeile" }, "", false);
                    }
                    for (ton, name) in &fehlend {
                        if malen::menue_eintrag(ui, name, &b::notenname(*ton), true).clicked() {
                            taten.push(Tat::ZeileNeu(Some(*ton)));
                            ui.close();
                        }
                    }
                    // OSY-27: einzelne Klänge der Werks-Kits als neue Zeile
                    crate::werkskit::zeilen_menue(ui, &mut self.werk, clip_id, aktionen);
                });
            } else if resp.clicked() {
                taten.push(Tat::ZeileNeu(None));
            }
        }

        // Malen und Löschen in der Step-Fläche
        if let Some(resp) = &gitter_resp {
            let (druck_l, druck_r, unten_l, unten_r, pos) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.secondary_pressed(), i.pointer.primary_down(), i.pointer.secondary_down(), i.pointer.latest_pos()));
            if (druck_l || druck_r) && resp.hovered()
                && let Some(pos) = pos
                && let (Some(zi), Some(nr)) = (lage.zeile_bei(pos.y), lage.step_bei(pos.x))
            {
                let z = &m.zeilen[zi];
                let wert = if druck_r || z.anschlag(nr).is_some() { None } else { Some(self.anschlag_neu) };
                self.malen = Some(Malen { zeile: z.id.clone(), wert });
                taten.push(Tat::Waehlen(z.id.clone()));
            }
            match (&self.malen, unten_l || unten_r, pos) {
                (Some(ma), true, Some(pos)) => {
                    // Malen bleibt in der Zeile, in der es begonnen hat
                    if let Some(nr) = lage.step_bei(pos.x.clamp(gitter.min.x, (gitter.max.x - 1.0).max(gitter.min.x)))
                        && let Some(z) = m.zeile(&ma.zeile)
                        && z.anschlag(nr).is_some() != ma.wert.is_some()
                    {
                        taten.push(Tat::Step(ma.zeile.clone(), nr, ma.wert));
                    }
                    // am Rand mitscrollen
                    if pos.x > gitter.max.x - 12.0 {
                        self.scroll_x += 6.0;
                    } else if pos.x < gitter.min.x + 12.0 {
                        self.scroll_x = (self.scroll_x - 6.0).max(0.0);
                    }
                }
                (Some(_), false, _) => self.malen = None,
                _ => {}
            }
        }

        // Zeile am Namen ziehen: Einfügelinie, beim Loslassen umsortieren
        if let Some(id) = self.zeile_ziehen.clone() {
            let (maus, unten, los) = ui.input(|i| (i.pointer.latest_pos(), i.pointer.primary_down(), i.pointer.any_released()));
            if let (Some(maus), Some(von)) = (maus, m.zeilen.iter().position(|z| z.id == id)) {
                let vor = (((maus.y - flaeche.min.y + self.scroll_y) / ma.zeile_h).round().max(0.0) as usize).min(m.zeilen.len());
                ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                if vor != von && vor != von + 1 {
                    crate::spuren::einfuegelinie(&zp, flaeche.min.x, flaeche.max.x, lage.zeile_y(vor));
                }
                if los || !unten {
                    taten.push(Tat::Verschieben(id, vor));
                    self.zeile_ziehen = None;
                }
            } else if los || !unten {
                self.zeile_ziehen = None;
            }
        }

        // Bildlaufleisten
        if waag {
            let r = Rect::from_min_max(pos2(steps_x, flaeche.max.y - widgets::BILDLAUF_B), flaeche.max);
            if let Some(v) = widgets::bildlaufleiste(ui, r, Id::unique("steps-bildlauf-x"), widgets::Richtung::Waagerecht, inhalt_b as f64, sicht_b as f64, self.scroll_x as f64) {
                self.scroll_x = v as f32;
            }
        }
        if senk {
            let r = Rect::from_min_max(pos2(flaeche.max.x - widgets::BILDLAUF_B, flaeche.min.y), flaeche.max);
            if let Some(v) = widgets::bildlaufleiste(ui, r, Id::unique("steps-bildlauf-y"), widgets::Richtung::Senkrecht, inhalt_h as f64, flaeche.height() as f64, self.scroll_y as f64) {
                self.scroll_y = v as f32;
            }
        }

        // Anschlag-Bereich
        if let Some(ar) = anschlag_r {
            self.anschlag_bereich(ui, ar, &lage, &m, kit.as_ref(), &mut taten);
        }

        // Spur mit Plugin-Instrument: Samples passen hier nicht, grauer Rahmen (wie bisher)
        if ziel && plugin.is_some() {
            pa.rect_stroke(rect.shrink(1.0), 0.0, Stroke::new(2.0, theme::t_3()), StrokeKind::Inside);
        }
        // Loslassen: auf einer Zeile ihren Klang ersetzen, sonst neue Zeile
        if ziel_leiste && !gesperrt && crate::spuren::losgelassen(ui.ctx()) {
            egui::DragAndDrop::clear_payload(ui.ctx());
            let zeile = ersetzen.and_then(|i| m.zeilen.get(i)).map(|z| z.id.clone());
            match gezogen {
                Some(Ziehgut::Sample(sample)) => aktionen.push(Aktion::Steps(StepsAktion::Sample { clip: clip_id.to_string(), sample, zeile })),
                Some(Ziehgut::Datei(pfad)) => aktionen.push(Aktion::Steps(StepsAktion::Datei { clip: clip_id.to_string(), pfad, zeile })),
                _ => {}
            }
        }

        for t in taten {
            // st-m-05: Klick auf den Zeilennamen spielt die Zeile als Note über die Spur
            if let Tat::Anhoeren(id) = &t {
                self.anspielen(ui.ctx(), p, si, &mid, clip_id, id, aktionen);
                continue;
            }
            // OSY-27: Änderungen von Hand merken; neben dem Drummer sind sie gesperrt
            if t.schreibt() {
                self.hand = true;
                if gesperrt {
                    continue;
                }
            }
            self.anwenden(t, p, si, &mid);
        }
    }

    /// **Zeile anspielen** (Stevens Antwort st-m-05): die Note der Zeile über die Spur, auf dem
    /// Weg der Pianoroll (`Befehl::NoteVorhoeren`). Das Instrument der Spur spielt sie, das
    /// Drum-Kit also mit Lautstärke, Pan und Tonhöhe des Klangs, danach Effekte, Fader und Pan
    /// der Spur, Busse und Master mit Ausgangsschutz und Kopfhörer-Deckel. Der Anschlag ist der
    /// eines neu gesetzten Steps (mit der Lautstärke der Zeile), die Länge ein Step: so, wie die
    /// Zeile im Mix klingt. Das Note-Aus schickt [`StepEditor::anhoeren_pflegen`].
    #[allow(clippy::too_many_arguments)]
    fn anspielen(&mut self, ctx: &egui::Context, p: &Projekt, si: usize, mid: &str, clip_id: &str, zeile_id: &str, aktionen: &mut Vec<Aktion>) {
        let (Some(m), Some(spur)) = (p.muster(mid), p.spuren.get(si)) else { return };
        let Some(z) = m.zeile(zeile_id) else { return };
        // eine noch klingende Note zuerst beenden (wie in der Pianoroll)
        self.anhoeren_beenden(aktionen);
        let anschlag = muster::anschlag_mit_pegel(self.anschlag_neu, z.lautstaerke_db);
        let ab = b::clip(p, clip_id).map(|c| c.position.max(0.0)).unwrap_or(0.0);
        let dauer = p.zeitkarte().dauer(ab, ab + m.schritt.schlaege()).max(ANSPIEL_MIN_S);
        aktionen.push(Aktion::Engine(Befehl::NoteVorhoeren { spur_id: spur.id.clone(), tonhoehe: z.ton, anschlag, an: true }));
        self.klingt = Some(Angespielt { spur: spur.id.clone(), ton: z.ton, bis: ctx.input(|i| i.time) + dauer });
        ctx.request_repaint_after(Duration::from_secs_f64(dauer));
    }

    fn anhoeren_beenden(&mut self, aktionen: &mut Vec<Aktion>) {
        if let Some(a) = self.klingt.take() {
            aktionen.push(Aktion::Engine(Befehl::NoteVorhoeren { spur_id: a.spur, tonhoehe: a.ton, anschlag: 0, an: false }));
        }
    }

    /// Note-Aus für eine angespielte Zeile, sobald ihre Länge um ist. Die App ruft das in jedem
    /// Bild auf, auch wenn der Step-Sequencer gerade nicht zu sehen ist: Auf einer Spur mit
    /// Plugin-Instrument bliebe die Note sonst hängen, wenn man gleich den Reiter wechselt.
    pub fn anhoeren_pflegen(&mut self, ctx: &egui::Context, aktionen: &mut Vec<Aktion>) {
        let Some(a) = &self.klingt else { return };
        let rest = a.bis - ctx.input(|i| i.time);
        if rest <= 0.0 {
            self.anhoeren_beenden(aktionen);
        } else {
            ctx.request_repaint_after(Duration::from_secs_f64(rest));
        }
    }

    /// Klingt gerade eine angespielte Zeile? (Spur-ID und Ton; für Tests)
    pub fn angespielt(&self) -> Option<(&str, u8)> {
        self.klingt.as_ref().map(|a| (a.spur.as_str(), a.ton))
    }

    fn umbenennen_feld(&mut self, ui: &mut egui::Ui, r: Rect, taten: &mut Vec<Tat>) {
        let Some((id, text, fokus)) = &mut self.umbenennen else { return };
        ui.painter().rect_filled(r, theme::ecke_m(), theme::well());
        malen::rahmen(ui.painter(), r, theme::RADIUS_M, theme::akzent());
        let te = egui::TextEdit::singleline(text)
            .id(Id::unique("steps-umbenennen"))
            .font(theme::schrift_medium(theme::FS_TEXT))
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::symmetric(5, 0))
            .align(egui::Align2::LEFT_CENTER)
            .text_color(theme::t_hi())
            .min_size(r.size())
            .desired_width(r.width());
        let resp = ui.put(r, te);
        if *fokus {
            resp.request_focus();
            *fokus = false;
        }
        let (esc, enter) = ui.input(|i| (i.key_pressed(egui::Key::Escape), i.key_pressed(egui::Key::Enter)));
        if esc {
            self.umbenennen = None;
        } else if enter || resp.lost_focus() {
            taten.push(Tat::Umbenennen(id.clone(), text.clone()));
            self.umbenennen = None;
        }
    }

    /// Rechtsklick-Menü einer Zeile.
    fn zeilen_menue(&mut self, resp: &egui::Response, z: &osynth_modell::Zeile, info: &ZeileInfo, steps: u16, plugin: bool, taten: &mut Vec<Tat>) {
        let id = z.id.clone();
        // bleibt offen, bis daneben geklickt wird: mehrmals schieben und die Wertfelder ziehen
        egui::Popup::context_menu(resp).frame(malen::menue_rahmen()).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            // feste Breite: ohne Obergrenze wächst das Menü mit jeder Zeile, die die ganze Breite nimmt
            ui.set_min_width(MENUE_B);
            ui.set_max_width(MENUE_B);
            malen::menue_titel(ui, "Zeile");
            if malen::menue_eintrag(ui, "Umbenennen", "", true).clicked() {
                self.umbenennen = Some((id.clone(), info.name.clone(), true));
                ui.close();
            }
            if malen::menue_eintrag(ui, "Duplizieren", "", true).clicked() {
                taten.push(Tat::Duplizieren(id.clone()));
                ui.close();
            }
            if malen::menue_eintrag(ui, "Löschen", "", true).clicked() {
                taten.push(Tat::Loeschen(id.clone()));
                ui.close();
            }
            malen::menue_trenner(ui);
            malen::menue_titel(ui, "Steps");
            for jeder in [2u16, 4, 8] {
                if malen::menue_eintrag(ui, &format!("Jeden {jeder}. Step füllen"), "", steps >= jeder).clicked() {
                    taten.push(Tat::Fuellen(id.clone(), jeder));
                    ui.close();
                }
            }
            // bleiben offen: mehrmals schieben ohne neu zu öffnen
            if malen::menue_eintrag(ui, "Nach links schieben", "", !z.steps.is_empty()).clicked() {
                taten.push(Tat::Schieben(id.clone(), -1));
            }
            if malen::menue_eintrag(ui, "Nach rechts schieben", "", !z.steps.is_empty()).clicked() {
                taten.push(Tat::Schieben(id.clone(), 1));
            }
            if malen::menue_eintrag(ui, "Leeren", "", !z.steps.is_empty()).clicked() {
                taten.push(Tat::Leeren(id.clone()));
                ui.close();
            }
            // OSY-69: Notenlänge je Zeile (0,125 … 16 Steps)
            let nl = z.notenlaenge_wert();
            let nl_text = notenlaenge_text(nl);
            if let Some(d) = menue_wert(ui, ("steps-menue-nl", id.as_str()), "Notenlänge", &nl_text, 6.0) {
                let neu = match d {
                    Some(delta) => notenlaenge_schritt(nl, delta as i32),
                    None => 1.0,
                };
                taten.push(Tat::Notenlaenge(id.clone(), neu));
            }
            malen::menue_trenner(ui);
            match &info.klang {
                Some((_, pan, ht, choke, _, huell)) => {
                    malen::menue_titel(ui, "Klang im Drum-Kit");
                    if let Some(d) = menue_wert(ui, ("steps-menue-pan", id.as_str()), "Pan", &theme::pan(*pan), 0.0) {
                        taten.push(Tat::Pan(id.clone(), d.map(|d| ((pan + d * 0.01) * 100.0).round() / 100.0).unwrap_or(0.0)));
                    }
                    if let Some(d) = menue_wert(ui, ("steps-menue-ht", id.as_str()), "Tonhöhe", &halbtoene_text(*ht), 4.0) {
                        taten.push(Tat::Halbtoene(id.clone(), d.map(|d| ht + d).unwrap_or(0.0)));
                    }
                    let text = if *choke == 0 { "keine".to_string() } else { choke.to_string() };
                    if let Some(d) = menue_wert(ui, ("steps-menue-choke", id.as_str()), "Choke-Gruppe", &text, 8.0) {
                        taten.push(Tat::Choke(id.clone(), d.map(|d| (*choke as f64 + d).clamp(0.0, CHOKE_MAX as f64) as u8).unwrap_or(0)));
                    }
                    malen::menue_trenner(ui);
                    malen::menue_titel(ui, "Hüllkurve (Drum-Kit)");
                    let mut h = *huell;
                    if malen::menue_eintrag(ui, "Hüllkurve aktiv", if h.an { malen::HAKEN } else { "Aus" }, true).clicked() {
                        h.an = !h.an;
                        taten.push(Tat::Huellkurve(id.clone(), h));
                    }
                    if h.an {
                        if let Some(d) = menue_wert(ui, ("steps-menue-att", id.as_str()), "Attack", &ms_text(h.attack_ms), 2.0) {
                            h.attack_ms = d.map(|d| (h.attack_ms + d * 2.0).clamp(0.0, HUELL_ATTACK_MAX_MS)).unwrap_or(0.0);
                            taten.push(Tat::Huellkurve(id.clone(), h));
                        }
                        if let Some(d) = menue_wert(ui, ("steps-menue-hold", id.as_str()), "Hold", &ms_text(h.hold_ms), 2.0) {
                            h.hold_ms = d.map(|d| (h.hold_ms + d * 5.0).clamp(0.0, HUELL_HOLD_MAX_MS)).unwrap_or(50.0);
                            taten.push(Tat::Huellkurve(id.clone(), h));
                        }
                        if let Some(d) = menue_wert(ui, ("steps-menue-dec", id.as_str()), "Decay", &ms_text(h.decay_ms), 2.0) {
                            h.decay_ms = d.map(|d| (h.decay_ms + d * 10.0).clamp(HUELL_DECAY_MIN_MS, HUELL_DECAY_MAX_MS)).unwrap_or(250.0);
                            taten.push(Tat::Huellkurve(id.clone(), h));
                        }
                        if malen::menue_eintrag(ui, "Note-Aus (Gate)", if h.note_aus { malen::HAKEN } else { "Aus" }, true).clicked() {
                            h.note_aus = !h.note_aus;
                            taten.push(Tat::Huellkurve(id.clone(), h));
                        }
                    }
                }
                None => {
                    malen::menue_titel(ui, if plugin { "Note für das Instrument" } else { "Note" });
                    if let Some(d) = menue_wert(ui, ("steps-menue-ton", id.as_str()), "Ton", &b::notenname(z.ton), 4.0) {
                        taten.push(Tat::Ton(id.clone(), d.map(|d| (z.ton as f64 + d).clamp(0.0, 127.0) as u8).unwrap_or(z.ton)));
                    }
                }
            }
        });
    }

    /// Graph-Editor der gewählten Zeile unter den Steps: Anschlag, Pan und Tonhöhe je Step (OSY-69).
    fn anschlag_bereich(&mut self, ui: &mut egui::Ui, r: Rect, lage: &Lage, m: &Muster, kit: Option<&DrumKit>, taten: &mut Vec<Tat>) {
        let pa = ui.painter().with_clip_rect(r);
        let ppp = pa.pixels_per_point();
        pa.rect_filled(r, 0.0, theme::well());
        malen::hstrich(&pa, r.min.x, r.max.x, r.min.y, theme::line());
        let balken = Rect::from_min_max(pos2(lage.steps_x, r.min.y + 10.0), pos2(r.max.x, r.max.y - 10.0));

        // Modus-Umschalter links: Anschlag | Pan | Tonhöhe (OSY-69)
        let modi = [(StepSpur::Anschlag, "Anschlag"), (StepSpur::Pan, "Pan"), (StepSpur::Tonhoehe, "Tonhöhe")];
        let mut bx = r.min.x + RAND;
        let by = r.min.y + theme::abstand::M;
        for (modus, titel) in modi {
            let b = (malen::textbreite(&pa, titel, theme::schrift_medium(theme::FS_KLEIN)) + 2.0 * theme::abstand::S).max(34.0);
            let br = Rect::from_min_size(pos2(bx, by), vec2(b, theme::H_S));
            let resp = ui.interact(br, Id::unique(("steps-graph-modus", titel)), Sense::click());
            let aktiv = self.spur_modus == modus;
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, aktiv, format!("Graph {titel}")));
            let (bg, fg) = theme::knopf_farben(theme::Knopf::Normal, theme::Zustand::von(&resp).an(aktiv));
            pa.rect_filled(br, theme::ecke_m(), bg.unwrap_or(theme::ctl()));
            pa.text(br.center(), Align2::CENTER_CENTER, titel, theme::schrift_medium(theme::FS_KLEIN), fg);
            if resp.clicked() {
                self.spur_modus = modus;
            }
            bx = br.max.x + theme::abstand::XS;
        }

        // Skala rechts neben der Sidebar
        match self.spur_modus {
            StepSpur::Anschlag => {
                for (wert, text) in [(127.0, "127"), (64.0, "64"), (1.0, "1")] {
                    let y = balken.max.y - (wert - 1.0) / 126.0 * balken.height();
                    pa.text(pos2(lage.steps_x - theme::abstand::L, y), Align2::RIGHT_CENTER, text, theme::schrift(theme::FS_KLEIN), theme::t_3());
                    malen::hstrich(&pa, lage.steps_x - theme::abstand::S, r.max.x, y, theme::hair());
                }
            }
            StepSpur::Pan => {
                for (frac, text) in [(1.0f32, "R"), (0.5, "C"), (0.0, "L")] {
                    let y = balken.max.y - frac * balken.height();
                    pa.text(pos2(lage.steps_x - theme::abstand::L, y), Align2::RIGHT_CENTER, text, theme::schrift(theme::FS_KLEIN), theme::t_3());
                    malen::hstrich(&pa, lage.steps_x - theme::abstand::S, r.max.x, y, if frac == 0.5 { theme::section() } else { theme::hair() });
                }
            }
            StepSpur::Tonhoehe => {
                for (frac, text) in [(1.0f32, "+24"), (0.5, "0"), (0.0, "−24")] {
                    let y = balken.max.y - frac * balken.height();
                    pa.text(pos2(lage.steps_x - theme::abstand::L, y), Align2::RIGHT_CENTER, text, theme::schrift(theme::FS_KLEIN), theme::t_3());
                    malen::hstrich(&pa, lage.steps_x - theme::abstand::S, r.max.x, y, if frac == 0.5 { theme::section() } else { theme::hair() });
                }
            }
        }

        let Some(z) = self.zeile.as_deref().and_then(|id| m.zeile(id)) else {
            pa.text(pos2(lage.steps_x, r.center().y), Align2::LEFT_CENTER, "Zeile anklicken, um Anschlag, Pan oder Tonhöhe zu bearbeiten", theme::schrift(theme::FS_NEBEN), theme::t_3());
            return;
        };
        let info = zeile_info(z, kit);
        widgets::text_gekuerzt(&pa, Rect::from_min_size(pos2(r.min.x + RAND, r.min.y + 36.0), vec2(NAME_B + 32.0, theme::H_XS)), Align2::LEFT_CENTER, &info.name, theme::schrift(theme::FS_NEBEN), theme::t_2());
        let mut zusatz = format!("Länge {}", notenlaenge_text(z.notenlaenge_wert()));
        if info.klang.as_ref().is_some_and(|k| k.5.an) {
            zusatz.push_str(" · Hüllk.");
        }
        widgets::text_gekuerzt(&pa, Rect::from_min_size(pos2(r.min.x + RAND, r.min.y + 54.0), vec2(NAME_B + 32.0, theme::H_XS)), Align2::LEFT_CENTER, &zusatz, theme::schrift(theme::FS_KLEIN), theme::t_3());

        let farbe = theme::spurfarbe(z.farbe);
        let bp = pa.with_clip_rect(Rect::from_min_max(pos2(lage.steps_x - 2.0, r.min.y), r.max).intersect(pa.clip_rect()));
        let mid_y = balken.center().y;
        for s in z.steps.iter().filter(|s| s.nr < lage.steps) {
            let x = lage.step_x(s.nr);
            match self.spur_modus {
                StepSpur::Anschlag => {
                    let h = ((s.anschlag as f32 - 1.0) / 126.0 * balken.height()).max(2.0);
                    let br = malen::px_rect(Rect::from_min_max(pos2(x, balken.max.y - h), pos2(x + lage.masse.step_b, balken.max.y)), ppp);
                    bp.rect_filled(br, 0.0, malen::schattieren(farbe, -0.25));
                    bp.rect_filled(Rect::from_min_size(br.min, vec2(br.width(), (2.0f32).min(br.height()))), 0.0, farbe);
                }
                StepSpur::Pan => {
                    let norm = (s.pan as f32 / 100.0).clamp(-1.0, 1.0);
                    let y = mid_y - norm * (balken.height() * 0.5);
                    let (y0, y1) = if y < mid_y { (y, mid_y) } else { (mid_y, y) };
                    let br = malen::px_rect(Rect::from_min_max(pos2(x, y0), pos2(x + lage.masse.step_b, y1.max(y0 + 2.0))), ppp);
                    bp.rect_filled(br, 0.0, if s.pan == 0 { theme::ctl() } else { malen::schattieren(theme::amber(), -0.25) });
                    let kante_y = if norm >= 0.0 { br.min.y } else { (br.max.y - 2.0).max(br.min.y) };
                    bp.rect_filled(Rect::from_min_size(pos2(br.min.x, kante_y), vec2(br.width(), 2.0)), 0.0, if s.pan == 0 { theme::t_3() } else { theme::amber() });
                }
                StepSpur::Tonhoehe => {
                    let norm = (s.halbtoene as f32 / STEP_HALBTOENE_MAX as f32).clamp(-1.0, 1.0);
                    let y = mid_y - norm * (balken.height() * 0.5);
                    let (y0, y1) = if y < mid_y { (y, mid_y) } else { (mid_y, y) };
                    let br = malen::px_rect(Rect::from_min_max(pos2(x, y0), pos2(x + lage.masse.step_b, y1.max(y0 + 2.0))), ppp);
                    bp.rect_filled(br, 0.0, if s.halbtoene == 0 { theme::ctl() } else { malen::schattieren(farbe, -0.2) });
                    let kante_y = if norm >= 0.0 { br.min.y } else { (br.max.y - 2.0).max(br.min.y) };
                    bp.rect_filled(Rect::from_min_size(pos2(br.min.x, kante_y), vec2(br.width(), 2.0)), 0.0, if s.halbtoene == 0 { theme::t_3() } else { farbe });
                }
            }
        }
        // Ziehen setzt den Wert der Steps unter der Maus; Doppelklick auf Pan/Tonhöhe setzt zurück auf 0
        let fl = Rect::from_min_max(pos2(lage.steps_x, r.min.y), r.max);
        let resp = ui.interact(fl, Id::unique("steps-anschlag-flaeche"), Sense::click_and_drag());
        let anschlag_wert = |y: f32| (1.0 + (balken.max.y - y) / balken.height() * 126.0).round().clamp(1.0, 127.0) as u8;
        let pan_wert = |y: f32| (((mid_y - y) / (balken.height() * 0.5)) * 100.0).round().clamp(-100.0, 100.0) as i8;
        let ht_wert = |y: f32| (((mid_y - y) / (balken.height() * 0.5)) * STEP_HALBTOENE_MAX as f32).round().clamp(-(STEP_HALBTOENE_MAX as f32), STEP_HALBTOENE_MAX as f32) as i8;
        let pos = resp.interact_pointer_pos();
        if resp.double_clicked()
            && let Some(pos) = pos
            && let Some(nr) = lage.step_bei(pos.x.max(fl.min.x))
            && z.anschlag(nr).is_some()
        {
            match self.spur_modus {
                StepSpur::Anschlag => taten.push(Tat::Anschlag(z.id.clone(), nr, STANDARD_ANSCHLAG)),
                StepSpur::Pan => taten.push(Tat::StepPan(z.id.clone(), nr, 0)),
                StepSpur::Tonhoehe => taten.push(Tat::StepHalbtoene(z.id.clone(), nr, 0)),
            }
        } else if (resp.dragged() || resp.clicked() || resp.drag_started())
            && let Some(pos) = pos
        {
            let von = self.anschlag_zug.unwrap_or(pos);
            let (a, e) = (lage.step_bei(von.x.max(fl.min.x)), lage.step_bei(pos.x.max(fl.min.x)));
            if let (Some(a), Some(e)) = (a, e) {
                for nr in a.min(e)..=a.max(e) {
                    if z.anschlag(nr).is_none() {
                        continue;
                    }
                    let t = if a == e { 1.0 } else { (nr as f32 - a as f32) / (e as f32 - a as f32) };
                    let y = von.y + (pos.y - von.y) * t;
                    match self.spur_modus {
                        StepSpur::Anschlag => taten.push(Tat::Anschlag(z.id.clone(), nr, anschlag_wert(y))),
                        StepSpur::Pan => taten.push(Tat::StepPan(z.id.clone(), nr, pan_wert(y))),
                        StepSpur::Tonhoehe => taten.push(Tat::StepHalbtoene(z.id.clone(), nr, ht_wert(y))),
                    }
                }
                if let Some(st) = z.step(e) {
                    let tipp = match self.spur_modus {
                        StepSpur::Anschlag => format!("Anschlag {}", if resp.dragged() { anschlag_wert(pos.y) } else { st.anschlag }),
                        StepSpur::Pan => format!("Pan {}", theme::pan((if resp.dragged() { pan_wert(pos.y) } else { st.pan }) as f64 / 100.0)),
                        StepSpur::Tonhoehe => format!("Tonhöhe {}", halbtoene_text((if resp.dragged() { ht_wert(pos.y) } else { st.halbtoene }) as f64)),
                    };
                    resp.clone().on_hover_text_at_pointer(tipp);
                }
            }
            self.anschlag_zug = Some(pos);
        }
        if !ui.input(|i| i.pointer.any_down()) {
            self.anschlag_zug = None;
        }
    }

    fn anwenden(&mut self, t: Tat, p: &mut Projekt, si: usize, mid: &str) {
        let Projekt { muster, spuren, .. } = p;
        let Some(m) = muster.iter_mut().find(|m| m.id == mid) else { return };
        let Some(spur) = spuren.get_mut(si) else { return };
        // Klang im Kit zur Zeile (nur wenn das Kit die Spur spielt)
        let aktiv = spur.drumkit_aktiv().is_some();
        macro_rules! klang {
            ($id:expr) => {
                m.zeile($id).map(|z| z.ton).filter(|_| aktiv).and_then(|ton| spur.drumkit.as_mut().and_then(|k| k.klang_mut(ton)))
            };
        }
        match t {
            Tat::Step(id, nr, wert) => {
                if let Some(z) = m.zeile_mut(&id) {
                    z.setzen(nr, wert);
                }
            }
            Tat::Anschlag(id, nr, a) => {
                if let Some(z) = m.zeile_mut(&id)
                    && z.anschlag(nr).is_some()
                {
                    z.setzen(nr, Some(a));
                    self.anschlag_neu = a.clamp(1, 127);
                }
            }
            Tat::StepPan(id, nr, pan) => {
                if let Some(z) = m.zeile_mut(&id) {
                    z.step_pan_setzen(nr, pan);
                }
            }
            Tat::StepHalbtoene(id, nr, ht) => {
                if let Some(z) = m.zeile_mut(&id) {
                    z.step_halbtoene_setzen(nr, ht);
                }
            }
            Tat::Notenlaenge(id, nl) => {
                if let Some(z) = m.zeile_mut(&id) {
                    z.notenlaenge = nl.clamp(NOTENLAENGE_MIN, NOTENLAENGE_MAX);
                }
            }
            Tat::Huellkurve(id, mut h) => {
                h.begrenzen();
                if let Some(k) = klang!(&id) {
                    k.huellkurve = h;
                }
            }
            Tat::Stumm(id) => {
                if let Some(z) = m.zeile_mut(&id) {
                    z.stumm = !z.stumm;
                }
            }
            Tat::Solo(id) => {
                if let Some(z) = m.zeile_mut(&id) {
                    z.solo = !z.solo;
                }
            }
            Tat::Pegel(id, db) => match klang!(&id) {
                Some(k) => k.lautstaerke_db = db.clamp(PEGEL_MIN_DB, PEGEL_MAX_DB),
                None => {
                    if let Some(z) = m.zeile_mut(&id) {
                        z.lautstaerke_db = db.clamp(PEGEL_MIN_DB, 0.0);
                    }
                }
            },
            Tat::Pan(id, pan) => {
                if let Some(k) = klang!(&id) {
                    k.pan = pan.clamp(-1.0, 1.0);
                }
            }
            Tat::Halbtoene(id, ht) => {
                if let Some(k) = klang!(&id) {
                    k.halbtoene = ht.round().clamp(-HALBTOENE_MAX, HALBTOENE_MAX);
                }
            }
            Tat::Choke(id, c) => {
                if let Some(k) = klang!(&id) {
                    k.choke = c.min(CHOKE_MAX);
                }
            }
            Tat::Ton(id, ton) => {
                if let Some(z) = m.zeile_mut(&id)
                    && z.ton != ton
                {
                    // hieß die Zeile wie ihr Ton, heißt sie jetzt wie der neue
                    if z.name == b::notenname(z.ton) {
                        z.name = b::notenname(ton);
                    }
                    z.ton = ton.min(127);
                }
            }
            Tat::Waehlen(id) => self.zeile = Some(id),
            // läuft über [`StepEditor::anspielen`], bevor die Taten angewandt werden
            Tat::Anhoeren(_) => {}
            Tat::Umbenennen(id, name) => {
                let name = name.trim();
                if name.is_empty() {
                    return;
                }
                if let Some(k) = klang!(&id) {
                    k.name = name.to_string();
                }
                if let Some(z) = m.zeile_mut(&id) {
                    z.name = name.to_string();
                }
            }
            Tat::Duplizieren(id) => {
                if let Some(neu) = m.zeile_duplizieren(&id) {
                    self.zeile = Some(neu);
                }
            }
            Tat::Loeschen(id) => {
                m.zeilen.retain(|z| z.id != id);
                if self.zeile.as_deref() == Some(id.as_str()) {
                    self.zeile = None;
                }
            }
            Tat::Fuellen(id, jeder) => {
                let n = m.steps();
                if let Some(z) = m.zeile_mut(&id) {
                    z.fuellen(jeder, n);
                }
            }
            Tat::Schieben(id, d) => {
                let n = m.steps();
                if let Some(z) = m.zeile_mut(&id) {
                    z.schieben(d, n);
                }
            }
            Tat::Leeren(id) => {
                if let Some(z) = m.zeile_mut(&id) {
                    z.leeren();
                }
            }
            Tat::Verschieben(id, vor) => {
                m.zeile_verschieben(&id, vor);
            }
            Tat::ZeileNeu(ton) => {
                let neu = match (ton, spur.drumkit_aktiv()) {
                    // Klang aus dem Kit
                    (Some(ton), Some(kit)) => kit.klang(ton).map(|k| m.zeile_hinzufuegen(&k.name, k.ton, k.farbe)),
                    // weitere Note: einen Halbton über der höchsten Zeile, sonst C1
                    _ => {
                        let ton = m.zeilen.iter().map(|z| z.ton).max().map(|t| (t + 1).min(127)).unwrap_or(STANDARD_TOENE[0]);
                        Some(m.zeile_hinzufuegen(&b::notenname(ton), ton, (m.zeilen.len() % 11) as u8))
                    }
                };
                if neu.is_some() {
                    self.zeile = neu;
                }
            }
        }
    }

    /// Tastenkürzel, solange der Step-Sequencer den Fokus hat: Entf leert die gewählte Zeile,
    /// Strg+C/X/V kopieren ihre Steps, ↑/↓ wählen die Zeile. Alles andere bleibt ohne Wirkung
    /// (insbesondere löscht Entf hier nicht den Clip im Arrangement).
    pub fn taste(&mut self, t: Taste, p: &mut Projekt, clip_id: &str) {
        let Some((_, mid)) = Self::muster_von(p, clip_id) else { return };
        // OSY-27: neben dem Drummer wählen die Pfeile weiter die Zeile, alles andere ist gesperrt
        if self.ansicht.gesperrt && !matches!(t, Taste::Hoch | Taste::Runter) {
            self.hand |= matches!(t, Taste::Loeschen | Taste::Ausschneiden | Taste::Einfuegen | Taste::Links | Taste::Rechts);
            return;
        }
        let Some(m) = p.muster_mut(&mid) else { return };
        let n = m.steps();
        let idx = self.zeile.as_deref().and_then(|id| m.zeilen.iter().position(|z| z.id == id));
        match t {
            Taste::Hoch | Taste::Runter if !m.zeilen.is_empty() => {
                let neu = match (idx, t) {
                    (Some(i), Taste::Hoch) => i.saturating_sub(1),
                    (Some(i), _) => (i + 1).min(m.zeilen.len() - 1),
                    (None, _) => 0,
                };
                self.zeile = Some(m.zeilen[neu].id.clone());
            }
            Taste::Loeschen => {
                if let Some(i) = idx {
                    m.zeilen[i].steps.retain(|s| s.nr >= n);
                }
            }
            Taste::Kopieren | Taste::Ausschneiden => {
                if let Some(i) = idx {
                    self.ablage = m.zeilen[i].steps.iter().copied().filter(|s| s.nr < n).collect();
                    if t == Taste::Ausschneiden {
                        m.zeilen[i].steps.retain(|s| s.nr >= n);
                    }
                }
            }
            Taste::Einfuegen => {
                if let Some(i) = idx
                    && !self.ablage.is_empty()
                {
                    m.zeilen[i].steps.retain(|s| s.nr >= n);
                    for s in self.ablage.iter().filter(|s| s.nr < n) {
                        m.zeilen[i].setzen(s.nr, Some(s.anschlag));
                    }
                }
            }
            Taste::Links | Taste::Rechts => {
                if let Some(i) = idx {
                    m.zeilen[i].schieben(if t == Taste::Links { -1 } else { 1 }, n);
                }
            }
            _ => {}
        }
    }
}

fn ziehgut_name(g: &Ziehgut) -> String {
    match g {
        Ziehgut::Sample(s) => s.datei.clone(),
        Ziehgut::Datei(p) => p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
        _ => String::new(),
    }
}

/// „+2 HT“, „−12 HT“, „0 HT“.
pub fn halbtoene_text(ht: f64) -> String {
    let z = theme::zahl(ht, if ht.fract() == 0.0 { 0 } else { 1 });
    if ht > 0.0 { format!("+{z} HT") } else { format!("{z} HT") }
}

const NOTENLAENGE_STUFEN: [f64; 12] = [0.125, 0.25, 0.5, 0.75, 1.0, 1.5, 2.0, 3.0, 4.0, 6.0, 8.0, 16.0];

fn notenlaenge_text(nl: f64) -> String {
    if (nl - 0.125).abs() < 0.01 {
        "1/8 Step".into()
    } else if (nl - 0.25).abs() < 0.01 {
        "1/4 Step".into()
    } else if (nl - 0.5).abs() < 0.01 {
        "1/2 Step".into()
    } else if (nl - 0.75).abs() < 0.01 {
        "3/4 Step".into()
    } else if (nl - 1.0).abs() < 0.01 {
        "1 Step".into()
    } else if nl.fract().abs() < 0.01 {
        format!("{} Steps", theme::zahl(nl, 0))
    } else {
        format!("{} Steps", theme::zahl(nl, 1))
    }
}

fn notenlaenge_schritt(aktuell: f64, delta: i32) -> f64 {
    let i = NOTENLAENGE_STUFEN
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| (**a - aktuell).abs().total_cmp(&(**b - aktuell).abs()))
        .map(|(i, _)| i)
        .unwrap_or(4);
    let neu = (i as i32 + delta).clamp(0, NOTENLAENGE_STUFEN.len() as i32 - 1) as usize;
    NOTENLAENGE_STUFEN[neu]
}

fn ms_text(ms: f64) -> String {
    if ms >= 1000.0 {
        format!("{} s", theme::zahl(ms / 1000.0, 2))
    } else {
        format!("{} ms", theme::zahl(ms, 0))
    }
}

/// Kleiner Regler wie im Entwurf (`.kn`): Ring mit Zeiger, 16 Punkte. Senkrecht ziehen
/// (Umschalt fein), Mausrad, Doppelklick = Standard. `wert` 0…1; liefert true bei Änderung.
fn kleiner_regler(ui: &mut egui::Ui, r: Rect, id: Id, wert: &mut f64, standard: f64, zweipolig: bool, tipp: &str) -> bool {
    let resp = ui.interact(r.expand(2.0), id, Sense::click_and_drag());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, tipp));
    let alt = *wert;
    if resp.dragged() {
        let fein = ui.input(|i| i.modifiers.shift);
        *wert -= resp.drag_delta().y as f64 / if fein { 1500.0 } else { 150.0 };
    }
    let rad = widgets::mausrad(ui, &resp) as f64;
    if rad != 0.0 {
        *wert += rad * 0.02;
    }
    if resp.double_clicked() || (resp.clicked() && ui.input(|i| i.modifiers.command)) {
        *wert = standard;
    }
    *wert = wert.clamp(0.0, 1.0);
    let aktiv = resp.hovered() || resp.dragged();
    let p = ui.painter();
    let c = r.center();
    p.circle_stroke(c, REGLER / 2.0 - 1.0, Stroke::new(2.0, if aktiv { theme::t_3() } else { theme::step_regler() }));
    let grad = widgets::regler_winkel(*wert as f32) - 90.0;
    let (s, co) = grad.to_radians().sin_cos();
    let spitze = pos2(c.x + co * (REGLER / 2.0 - 1.5), c.y + s * (REGLER / 2.0 - 1.5));
    let fuss = pos2(c.x + co * 1.5, c.y + s * 1.5);
    p.line_segment([fuss, spitze], Stroke::new(2.0, theme::knob_pointer()));
    let _ = zweipolig;
    resp.on_hover_text(tipp);
    *wert != alt
}

/// Wertzeile in einem Menü: links der Name, rechts der Wert als Feld zum Ziehen (senkrecht
/// oder Mausrad), Doppelklick setzt zurück. `schritt_px` = Punkte je Schritt (0 = jeder Punkt
/// ein Schritt). Liefert `Some(Some(d))` für eine Änderung um `d` Schritte, `Some(None)` für
/// das Zurücksetzen.
fn menue_wert(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, name: &str, wert: &str, schritt_px: f32) -> Option<Option<f64>> {
    let b = ui.available_width().max(220.0);
    let (rect, _) = ui.allocate_exact_size(vec2(b, theme::H_M), Sense::hover());
    let p = ui.painter().clone();
    p.text(pos2(rect.min.x + theme::abstand::M, rect.center().y), Align2::LEFT_CENTER, name, theme::schrift(theme::FS_BASIS), theme::t());
    let fr = Rect::from_min_size(pos2(rect.max.x - 76.0 - theme::abstand::S, rect.center().y - theme::H_S / 2.0), vec2(76.0, theme::H_S));
    let id = Id::unique(id);
    let resp = ui.interact(fr, id, Sense::click_and_drag()).on_hover_cursor(CursorIcon::ResizeVertical);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, format!("{name} {wert}")));
    let (bg, fg) = theme::knopf_farben(theme::Knopf::Normal, theme::Zustand::von(&resp).an(resp.dragged()));
    p.rect_filled(fr, theme::ecke_m(), bg.unwrap_or(theme::ctl()));
    p.text(fr.center(), Align2::CENTER_CENTER, wert, theme::schrift_medium(theme::FS_TEXT), fg);
    if resp.double_clicked() {
        return Some(None);
    }
    let mut d = 0.0f64;
    if resp.dragged() {
        // Rest merken, damit langsames Ziehen nicht verloren geht
        let rest: f32 = ui.ctx().data(|x| x.get_temp(id)).unwrap_or(0.0) - resp.drag_delta().y;
        let schritt = schritt_px.max(1.0);
        let n = (rest / schritt).trunc();
        ui.ctx().data_mut(|x| x.insert_temp(id, rest - n * schritt));
        d += n as f64;
    } else if resp.drag_stopped() {
        ui.ctx().data_mut(|x| x.insert_temp(id, 0.0f32));
    }
    d += widgets::mausrad(ui, &resp).round() as f64;
    (d != 0.0).then_some(Some(d))
}

#[cfg(test)]
mod tests {
    use super::*;
    use osynth_modell::{Inhalt, MidiClip, PluginFormat};

    fn sample(name: &str) -> SampleVerweis {
        SampleVerweis { datei: format!("{name}.wav"), inhalt: Inhalt::von_bytes(name.as_bytes()), bytes: 1 }
    }

    #[test]
    fn lage_der_steps() {
        let l = Lage { flaeche: Rect::from_min_size(pos2(100.0, 200.0), vec2(900.0, 300.0)), steps_x: 328.0, scroll_x: 0.0, scroll_y: 0.0, gruppe: 4, zeilen: 3, steps: 16, anschlag: None, masse: Masse::NORMAL };
        // 26 breit, 3 Abstand, nach je vier Steps 5 mehr (Entwurf)
        assert_eq!(step_versatz(0, 4), 0.0);
        assert_eq!(step_versatz(3, 4), 87.0);
        assert_eq!(step_versatz(4, 4), 121.0);
        assert_eq!(steps_breite(16, 4), 15.0 * 29.0 + 3.0 * 5.0 + 26.0);
        assert_eq!(l.step_rect(1, 4).min, pos2(328.0 + 121.0, 200.0 + 30.0 + 5.0));
        // Treffer: Knopf und die Lücke rechts davon, hinter dem letzten Step nichts mehr
        assert_eq!(l.step_bei(328.0), Some(0));
        assert_eq!(l.step_bei(328.0 + 27.0), Some(0));
        assert_eq!(l.step_bei(328.0 + 29.0), Some(1));
        assert_eq!(l.step_bei(327.0), None);
        let ende = 328.0 + steps_breite(16, 4);
        assert_eq!(l.step_bei(ende - 1.0), Some(15));
        assert_eq!(l.step_bei(ende + 10.0), None);
        assert_eq!(l.zeile_bei(200.0), Some(0));
        assert_eq!(l.zeile_bei(289.9), Some(2));
        assert_eq!(l.zeile_bei(290.0), None, "„+ Zeile“ ist keine Zeile");
        // Triolen: Dreiergruppen
        assert_eq!(step_versatz(3, 3), 3.0 * 29.0 + 5.0);
    }

    /// st-m-02: Muster entstehen nicht mehr mit dem Stift, sondern (außer aus der Leiste) über
    /// den Eintrag im Rechtsklick-Menü der Spurfläche.
    #[test]
    fn leeres_muster_an_der_klickstelle() {
        let mut p = Projekt::neu("T", 120.0);
        p.spur_hinzufuegen("MIDI 1", SpurArt::Midi);
        p.spur_hinzufuegen("Audio 1", SpurArt::Audio);
        // MIDI-Spur ohne Instrument: Muster mit Clip, die Spur bekommt das Drum-Kit
        let id = muster_hier_anlegen(&mut p, 0, 4.0, 4.0).unwrap();
        let c = b::clip(&p, &id).unwrap().clone();
        assert!(matches!(c.inhalt, ClipInhalt::Muster(_)));
        assert_eq!((c.name.as_str(), c.position, c.laenge), ("Muster 1", 4.0, 4.0));
        assert_eq!(p.muster[0].steps(), 16, "ein Takt in 4/4");
        assert!(p.spuren[0].drumkit.is_some());
        // jedes Mal ein neues Muster
        muster_hier_anlegen(&mut p, 0, 12.0, 4.0).unwrap();
        assert_eq!(p.muster.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), vec!["Muster 1", "Muster 2"]);
        // Audiospur: nichts
        assert!(muster_hier_anlegen(&mut p, 1, 0.0, 4.0).is_none());
        assert_eq!(p.muster.len(), 2);
        // 3/4-Takt: ein Takt sind 12 Steps
        p.taktart = Taktart { zaehler: 3, nenner: 4 };
        muster_hier_anlegen(&mut p, 0, 16.0, 3.0).unwrap();
        assert_eq!(p.muster[2].steps(), 12);
    }

    /// st-o-03: Löschen nur ohne Clips. st-o-04: Kopien heißen „(Kopie)“.
    #[test]
    fn loeschen_nur_ohne_clips_und_kopie_namen() {
        let mut p = Projekt::neu("T", 120.0);
        let mut a = Auswahl::default();
        let c1 = muster_ablegen(&mut p, &mut a, None, 0.0, None).unwrap();
        let mid = p.muster[0].id.clone();
        muster_umbenennen(&mut p, &mid, "Beat A");
        assert_eq!(loesch_sperre(&p, &mid).as_deref(), Some("Wird von einem Clip benutzt"));
        let c2 = muster_ablegen(&mut p, &mut a, Some(0), 4.0, Some(&mid)).unwrap();
        let c3 = muster_ablegen(&mut p, &mut a, Some(0), 8.0, Some(&mid)).unwrap();
        assert_eq!(loesch_sperre(&p, &mid).as_deref(), Some("Wird von 3 Clips benutzt"));
        let e = muster_loeschen(&mut p, &mid).unwrap_err();
        assert!(e.contains("Beat A") && e.contains("3 Clips"), "{e}");
        assert_eq!((p.muster.len(), p.spuren[0].clips.len()), (1, 3), "nichts gelöscht");
        // Duplizieren in der Leiste und „Eigenständig machen“: dieselbe Namensregel
        let d = muster_duplizieren(&mut p, &mid).unwrap();
        assert_eq!(p.muster(&d).unwrap().name, "Beat A (Kopie)");
        let e = p.muster_eigenstaendig(&c3).unwrap();
        assert_eq!(p.muster(&e).unwrap().name, "Beat A (Kopie 2)");
        let d2 = muster_duplizieren(&mut p, &d).unwrap();
        assert_eq!(p.muster(&d2).unwrap().name, "Beat A (Kopie 3)", "keine Kopie der Kopie");
        // die Kopie ohne Clip lässt sich löschen, das Original erst ohne seine Clips
        assert_eq!(loesch_sperre(&p, &d), None);
        muster_loeschen(&mut p, &d).unwrap();
        assert!(p.muster(&d).is_none());
        b::clips_loeschen(&mut p, &[c1, c2]);
        assert_eq!(loesch_sperre(&p, &mid), None);
        muster_loeschen(&mut p, &mid).unwrap();
        assert!(p.muster(&mid).is_none());
    }

    #[test]
    fn neues_muster_bekommt_zeilen_der_spur() {
        let mut p = Projekt::neu("T", 120.0);
        let s = p.spur_hinzufuegen("Drums", SpurArt::Midi);
        let kit = s.drumkit_mut().unwrap();
        kit.klang_hinzufuegen("Kick", sample("k"));
        kit.klang_hinzufuegen("Hat zu", sample("h"));
        let id = leeres_muster(&mut p, 0).unwrap();
        assert_eq!(p.muster(&id).unwrap().zeilen.iter().map(|z| (z.name.as_str(), z.ton)).collect::<Vec<_>>(), vec![("Kick", 36), ("Hat zu", 42)]);
        // Spur mit Plugin-Instrument: vier Zeilen in General-MIDI-Lage, nach Noten benannt
        let s = p.spur_hinzufuegen("Bass", SpurArt::Midi);
        s.kanal.plugin_hinzufuegen(PluginFormat::Clap, "", "s", "Serum 2").instrument = true;
        let id = leeres_muster(&mut p, 1).unwrap();
        assert_eq!(p.muster(&id).unwrap().zeilen.iter().map(|z| z.name.clone()).collect::<Vec<_>>(), vec!["C1", "D1", "F#1", "A#1"]);
        assert!(p.spuren[1].drumkit.is_none(), "kein Kit neben dem Plugin");
    }

    #[test]
    fn muster_aus_der_leiste_ablegen() {
        let mut p = Projekt::neu("T", 120.0);
        let mut a = Auswahl::default();
        // unter die Spuren: neue Spur „Drums“ mit Kit und leerem Muster
        let c = muster_ablegen(&mut p, &mut a, None, 8.0, None).unwrap();
        assert_eq!(p.spuren.len(), 1);
        assert_eq!((p.spuren[0].name.as_str(), p.spuren[0].drumkit.is_some()), ("Drums", true));
        let clip = b::clip(&p, &c).unwrap().clone();
        assert_eq!((clip.position, clip.laenge), (8.0, 4.0));
        assert_eq!(a.clips, vec![c.clone()]);
        assert_eq!(a.spur.as_deref(), Some(p.spuren[0].id.as_str()));
        // dasselbe Muster noch einmal auf die Spur: zweiter Clip, kein zweites Muster
        let mid = p.muster[0].id.clone();
        let c2 = muster_ablegen(&mut p, &mut a, Some(0), 16.0, Some(&mid)).unwrap();
        assert_ne!(c, c2);
        assert_eq!((p.muster.len(), p.muster_clips(&mid)), (1, 2));
        // noch einmal unter die Spuren: „Drums 2“
        muster_ablegen(&mut p, &mut a, None, 0.0, Some(&mid)).unwrap();
        assert_eq!(p.spuren[1].name, "Drums 2");
        // Audiospur und unbekanntes Muster: nichts
        p.spur_hinzufuegen("Audio", SpurArt::Audio);
        assert!(muster_ablegen(&mut p, &mut a, Some(2), 0.0, Some(&mid)).is_none());
        assert!(muster_ablegen(&mut p, &mut a, Some(0), 0.0, Some("fehlt")).is_none());
        assert_eq!(p.spuren.len(), 3);
    }

    #[test]
    fn sample_wird_klang_und_zeile() {
        let mut p = Projekt::neu("T", 120.0);
        let mut a = Auswahl::default();
        let c = muster_ablegen(&mut p, &mut a, None, 0.0, None).unwrap();
        let z = klang_als_zeile(&mut p, &c, "Kick 909", sample("kick")).unwrap();
        let z2 = klang_als_zeile(&mut p, &c, "Hat offen", sample("oh")).unwrap();
        let kit = p.spuren[0].drumkit.as_ref().unwrap();
        assert_eq!(kit.klaenge.iter().map(|k| (k.name.as_str(), k.ton, k.choke)).collect::<Vec<_>>(), vec![("Kick 909", 36, 0), ("Hat offen", 46, 1)]);
        let m = &p.muster[0];
        assert_eq!((m.zeile(&z).unwrap().ton, m.zeile(&z2).unwrap().ton), (36, 46));
        assert_eq!(p.samples().count(), 2, "die Samples gehören jetzt zum Projekt");
        // ein zweites Muster auf der Spur bekommt gleich beide Zeilen
        let c2 = muster_ablegen(&mut p, &mut a, Some(0), 4.0, None).unwrap();
        let ClipInhalt::Muster(mc) = &b::clip(&p, &c2).unwrap().inhalt else { panic!() };
        assert_eq!(p.muster(&mc.muster).unwrap().zeilen.len(), 2);
        // Spur mit Plugin-Instrument: Klartext statt Klang
        p.spuren[0].kanal.plugin_hinzufuegen(PluginFormat::Clap, "", "s", "Serum 2").instrument = true;
        let e = klang_als_zeile(&mut p, &c, "Snare", sample("sn")).unwrap_err();
        assert!(e.contains("Serum 2"), "{e}");
        // kein Muster-Clip
        let mc = p.spuren[0].clip_hinzufuegen("M", 0.0, 4.0, ClipInhalt::Midi(MidiClip::default())).id.clone();
        assert!(klang_als_zeile(&mut p, &mc, "Snare", sample("sn")).is_err());
    }

    /// st-m-07: Ein Sample auf einer vorhandenen Zeile ersetzt deren Klang; der Name folgt dem
    /// Sample, solange ihn niemand von Hand vergeben hat.
    #[test]
    fn sample_ersetzt_den_klang_einer_zeile() {
        let mut p = Projekt::neu("T", 120.0);
        let mut a = Auswahl::default();
        let c = muster_ablegen(&mut p, &mut a, None, 0.0, None).unwrap();
        let z = klang_als_zeile(&mut p, &c, "Kick 909", sample("Kick 909")).unwrap();
        let hat = klang_als_zeile(&mut p, &c, "Hat offen", sample("Hat offen")).unwrap();
        {
            let k = p.spuren[0].drumkit.as_mut().unwrap().klang_mut(36).unwrap();
            (k.lautstaerke_db, k.pan, k.halbtoene, k.choke, k.farbe) = (-3.0, -0.5, 7.0, 2, 5);
            let zeile = p.muster[0].zeile_mut(&z).unwrap();
            zeile.setzen(4, Some(77));
            zeile.solo = true;
        }
        let id = p.spuren[0].drumkit.as_ref().unwrap().klang(36).unwrap().id.clone();
        assert_eq!(klang_ersetzen(&mut p, &c, &z, "Kick Sub", sample("Kick Sub")).unwrap(), z);
        let k = p.spuren[0].drumkit.as_ref().unwrap().klang(36).unwrap().clone();
        assert_eq!((k.sample.datei.as_str(), k.name.as_str(), k.id.as_str()), ("Kick Sub.wav", "Kick Sub", id.as_str()));
        assert_eq!((k.lautstaerke_db, k.pan, k.halbtoene, k.choke, k.farbe), (-3.0, -0.5, 7.0, 2, 5), "Werte des Klangs bleiben");
        let zeile = p.muster[0].zeile(&z).unwrap();
        assert_eq!((zeile.name.as_str(), zeile.ton, zeile.solo, zeile.anschlag(4)), ("Kick Sub", 36, true, Some(77)));
        assert_eq!((p.muster[0].zeilen.len(), p.spuren[0].drumkit.as_ref().unwrap().klaenge.len()), (2, 2), "nichts kommt dazu");
        // von Hand benannt: der Name bleibt (im Kit und in der Zeile)
        p.spuren[0].drumkit.as_mut().unwrap().klang_mut(46).unwrap().name = "Zisch".into();
        p.muster[0].zeile_mut(&hat).unwrap().name = "Zisch".into();
        assert!(!name_vom_sample(p.spuren[0].drumkit.as_ref().unwrap().klang(46).unwrap()));
        klang_ersetzen(&mut p, &c, &hat, "Ride", sample("Ride")).unwrap();
        let k = p.spuren[0].drumkit.as_ref().unwrap().klang(46).unwrap();
        assert_eq!((k.sample.datei.as_str(), k.name.as_str(), k.choke), ("Ride.wav", "Zisch", 1));
        assert_eq!(p.muster[0].zeile(&hat).unwrap().name, "Zisch");
        // Werks-Klang: „Kick“ mit „Hart Kick.wav“ ist kein Name von Hand
        let mut werk = osynth_modell::Klang::neu("Kick", 36, sample("Hart Kick"));
        assert!(name_vom_sample(&werk));
        werk.name = "Kick Hart".into();
        assert!(name_vom_sample(&werk), "zweiter Klang derselben Rolle");
        werk.name = "Meine Kick".into();
        assert!(!name_vom_sample(&werk));
        // Zeile ohne Klang im Kit (Ton 50): ihr Ton bekommt den Klang, mit der Farbe der Zeile
        let leer = p.muster[0].zeile_hinzufuegen("D2", 50, 7);
        klang_ersetzen(&mut p, &c, &leer, "Tom", sample("Tom")).unwrap();
        let k = p.spuren[0].drumkit.as_ref().unwrap().klang(50).unwrap();
        assert_eq!((k.name.as_str(), k.sample.datei.as_str(), k.farbe), ("Tom", "Tom.wav", 7));
        assert_eq!(p.muster[0].zeile(&leer).unwrap().name, "Tom");
        // unbekannte Zeile, Spur mit Plugin-Instrument: Klartext, nichts ändert sich
        assert!(klang_ersetzen(&mut p, &c, "fehlt", "X", sample("X")).is_err());
        p.spuren[0].kanal.plugin_hinzufuegen(PluginFormat::Clap, "", "s", "Serum 2").instrument = true;
        let e = klang_ersetzen(&mut p, &c, &z, "X", sample("X")).unwrap_err();
        assert!(e.contains("Serum 2"), "{e}");
        assert_eq!(p.spuren[0].drumkit.as_ref().unwrap().klang(36).unwrap().name, "Kick Sub");
    }

    /// Muster-Clips verhalten sich wie jeder Clip: kürzen, links kürzen, mit dem Loop-Griff
    /// aufziehen, teilen, kopieren, kleben. Der Inhalt bleibt dabei an seiner Stelle im Song.
    #[test]
    fn muster_clip_wie_jeder_clip() {
        use osynth_modell::Schleife;
        let mut p = Projekt::neu("T", 120.0);
        let mut a = Auswahl::default();
        let c = muster_ablegen(&mut p, &mut a, None, 4.0, None).unwrap();
        let mid = p.muster[0].id.clone();
        let z = p.muster[0].zeile_hinzufuegen("C1", 36, 0);
        for nr in [0, 6] {
            p.muster[0].zeile_mut(&z).unwrap().setzen(nr, Some(100));
        }
        // Noten im Song (Schläge ab Songanfang), wie die Engine sie spielt
        let im_song = |p: &Projekt| -> Vec<f64> {
            let mut v: Vec<f64> = p.spuren[0]
                .clips
                .iter()
                .flat_map(|c| {
                    let m = p.muster_von(c).unwrap();
                    let noten = m.noten();
                    muster::clip_abschnitte(c, m)
                        .flat_map(|ab| noten.iter().filter(move |n| n.start >= ab.inhalt && n.start < ab.inhalt + (ab.ende - ab.anfang)).map(move |n| c.position + ab.anfang + n.start - ab.inhalt).collect::<Vec<_>>())
                        .collect::<Vec<_>>()
                })
                .collect();
            v.sort_by(f64::total_cmp);
            v
        };
        assert_eq!(im_song(&p), vec![4.0, 5.5]);
        // rechts verlängern (untere Kante): das Muster wiederholt sich
        let clip = b::clip_mut(&mut p, &c).unwrap();
        b::laenge_setzen(clip, 10.0);
        b::schleife_pruefen(clip, 120.0);
        p.muster_clips_abgleichen();
        assert_eq!(b::clip(&p, &c).unwrap().schleife, Some(Schleife { laenge: 4.0, versatz: 0.0 }));
        assert_eq!(im_song(&p), vec![4.0, 5.5, 8.0, 9.5, 12.0, 13.5]);
        // Loop-Griff: zurück auf anderthalb Durchgänge
        let ursprung = b::clip(&p, &c).unwrap().clone();
        b::schleife_ziehen(b::clip_mut(&mut p, &c).unwrap(), &ursprung, 10.0, 120.0);
        assert_eq!(b::clip(&p, &c).unwrap().laenge, 6.0);
        assert_eq!(im_song(&p), vec![4.0, 5.5, 8.0, 9.5]);
        // linker Rand um einen Schlag nach rechts: der erste Step fällt weg, der Rest bleibt stehen
        b::anfang_setzen(b::clip_mut(&mut p, &c).unwrap(), 5.0, 120.0);
        p.muster_clips_abgleichen();
        assert_eq!(b::clip(&p, &c).unwrap().schleife, Some(Schleife { laenge: 4.0, versatz: 1.0 }));
        assert_eq!(im_song(&p), vec![5.5, 8.0, 9.5]);
        // der Griff für die Länge eines Durchgangs ändert bei Muster-Clips nichts
        let ursprung = b::clip(&p, &c).unwrap().clone();
        b::durchgang_setzen(b::clip_mut(&mut p, &c).unwrap(), &ursprung, 7.0, 120.0);
        assert_eq!(b::clip(&p, &c).unwrap(), &ursprung);
        // teilen bei Schlag 9: beide Teile spielen weiter dasselbe, an derselben Stelle
        let r = b::clip_teilen(&mut p, &c, 9.0).unwrap();
        assert_eq!(b::clip(&p, &r).unwrap().schleife, Some(Schleife { laenge: 4.0, versatz: 1.0 }));
        assert_eq!(im_song(&p), vec![5.5, 8.0, 9.5]);
        assert_eq!(p.muster_clips(&mid), 2);
        // kopieren: dasselbe Muster
        let k = b::clips_kopieren(&mut p, std::slice::from_ref(&r));
        assert_eq!(p.muster_clips(&mid), 3);
        b::clips_loeschen(&mut p, &k);
        // kleben: die beiden Teile werden ein MIDI-Clip mit denselben Noten an derselben Stelle
        let g = crate::arrangement::werkzeuge::kleben(&mut p, &[c.clone(), r.clone()]);
        assert_eq!(g.neu.len(), 1);
        let neu = b::clip(&p, &g.neu[0]).unwrap();
        let ClipInhalt::Midi(m) = &neu.inhalt else { panic!("Kleben macht aus Muster-Clips Noten") };
        assert_eq!(m.noten.iter().map(|n| neu.position + n.start).collect::<Vec<_>>(), vec![5.5, 8.0, 9.5]);
        assert_eq!(p.muster.len(), 1, "das Muster bleibt im Projekt");
    }

    #[test]
    fn umbenennen_nimmt_gleichnamige_clips_mit() {
        let mut p = Projekt::neu("T", 120.0);
        let mut a = Auswahl::default();
        let c1 = muster_ablegen(&mut p, &mut a, None, 0.0, None).unwrap();
        let mid = p.muster[0].id.clone();
        let c2 = muster_ablegen(&mut p, &mut a, Some(0), 4.0, Some(&mid)).unwrap();
        b::clip_mut(&mut p, &c2).unwrap().name = "Fill".into();
        muster_umbenennen(&mut p, &mid, " Beat A ");
        assert_eq!(p.muster[0].name, "Beat A");
        assert_eq!(b::clip(&p, &c1).unwrap().name, "Beat A");
        assert_eq!(b::clip(&p, &c2).unwrap().name, "Fill", "eigener Clipname bleibt");
        muster_umbenennen(&mut p, &mid, "  ");
        assert_eq!(p.muster[0].name, "Beat A");
    }

    #[test]
    fn texte() {
        let t = Taktart::default();
        assert_eq!(laenge_text(4.0, t), "1 Takt");
        assert_eq!(laenge_text(8.0, t), "2 Takte");
        assert_eq!(laenge_text(6.0, t), "1,5 Takte");
        assert_eq!(laenge_text(3.0, t), "0,75 Takte");
        assert_eq!(halbtoene_text(2.0), "+2 HT");
        assert_eq!(halbtoene_text(-12.0), "−12 HT");
        assert_eq!(halbtoene_text(0.0), "0 HT");
    }

    #[test]
    fn laufender_step_folgt_dem_playhead() {
        let mut p = Projekt::neu("T", 120.0);
        let mut a = Auswahl::default();
        let c = muster_ablegen(&mut p, &mut a, None, 8.0, None).unwrap();
        b::clip_mut(&mut p, &c).unwrap().laenge = 8.0;
        let m = p.muster[0].clone();
        let mut st = Status { spielt: true, position: 8.0, ..Default::default() };
        assert_eq!(laufender_step(&p, &m, &st), Some(0));
        st.position = 9.26;
        assert_eq!(laufender_step(&p, &m, &st), Some(5));
        st.position = 12.5; // zweiter Durchgang
        assert_eq!(laufender_step(&p, &m, &st), Some(2));
        st.position = 16.0; // hinter dem Clip
        assert_eq!(laufender_step(&p, &m, &st), None);
        st.position = 9.0;
        st.spielt = false;
        assert_eq!(laufender_step(&p, &m, &st), None);
    }
}
