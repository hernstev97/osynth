//! Drummer für elektronische Musik (OSY-27, Stevens Entscheidung 37): Drummer und Steps in
//! einer Ansicht.
//!
//! Ein **Drummer-Clip** ist ein Muster-Clip, dessen Muster einen eingeschalteten Drummer hat
//! (`Muster::drummer`). Im Reiter „Editor“ stehen links das Feld (laut/leise × einfach/komplex),
//! daneben die Regler je Instrument und die Drehregler Fills, Swing und Ghosts, rechts der
//! vorhandene Step-Sequencer (`steps.rs`) mit den Steps, die der Drummer gerade schreibt.
//! Entwurf: `design/automation-steps/drummer.html`, obere Hälfte.
//!
//! ## Wann geschrieben wird
//! Die Steps liegen im Muster. Neu geschrieben werden sie **nur** hier, in [`schreiben`], und
//! nur aus zwei Anlässen:
//! * jemand bewegt den Drummer (Feld, Regler, Schalter, Drehregler, „Neu würfeln“, Stil,
//!   Einschalten): alle Steps neu;
//! * ein Drummer-Clip wird länger ([`laengen_abgleichen`]): nur die neuen Takte kommen dazu,
//!   die vorhandenen bleiben, wie sie sind.
//!
//! Laden, Abspielen und Exportieren erzeugen nichts. Eine spätere Korrektur an einem Stil
//! ändert deshalb kein bestehendes Projekt.
//!
//! ## Leicht änderbare Stellen (Fragen an Steven, siehe Bericht)
//! [`HAND_BEI_DRUMMER`], [`FILL_REGLER`], [`WUERFELN_WECHSELT_GRUNDMUSTER`], [`LEERE_ZEILEN`],
//! [`SWING_BEI_32STEL`], [`NEUER_CLIP_TAKTE`], [`KIT_ERGAENZEN`]; die Namen der Kits in
//! `werkskit.rs`.
use crate::aktion::Aktion;
use crate::bearbeiten as b;
use crate::malen::{self, GrpArt, Segment};
use crate::steps::{self, Ansicht, Masse, StepEditor};
use crate::theme;
use crate::widgets::{self, ReglerStil};
use crate::zustand::Auswahl;
use eframe::egui::{self, Align2, Color32, CornerRadius, Id, Pos2, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use osynth_drummer::erzeuge;
use osynth_engine::Status;
use osynth_modell::drummer::{DrummerEinstellungen, Gruppe, MusterDrummer, Rolle, Stil};
use osynth_modell::muster::{MAX_STEPS, klang_vorschlag};
use osynth_modell::{ClipInhalt, Muster, Projekt, Schrittweite, SpurArt, Step, Zeile};

// ---------------------------------------------------------------------------
// Leicht änderbare Stellen
// ---------------------------------------------------------------------------

/// Was geschieht, wenn jemand bei eingeschaltetem Drummer einen Step von Hand ändert.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandBeiDrummer {
    /// Wie Logic (Drummer-Regionen lassen sich erst nach dem Umwandeln bearbeiten): Die Steps
    /// sind gesperrt, ein Hinweis nennt „Von Hand weiter“.
    Gesperrt,
    /// Der erste Handgriff schaltet den Drummer für dieses Muster ab und gilt schon.
    SchaltetAb,
}

/// Vorgabe: gesperrt mit Hinweis (Logic).
pub const HAND_BEI_DRUMMER: HandBeiDrummer = HandBeiDrummer::Gesperrt;

/// Ein Drehregler „Fills“ wie im Entwurf oder zwei (wie oft, wie groß).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FillRegler {
    Einer,
    Zwei,
}

/// Vorgabe: ein Regler (Entwurf; Bericht des Kerns, Frage 3).
pub const FILL_REGLER: FillRegler = FillRegler::Einer;

/// „Neu würfeln“ wechselt mit der Saat auch das Grundmuster („Techno · Gerade“ wird
/// „Techno · Treibend“); der Name des Musters zeigt es an. `false`: Das Grundmuster ist eine
/// eigene Auswahl unter dem Stil in der Leiste „Drummer“, Würfeln ändert nur die Verzierungen
/// (Bericht des Kerns, Frage 5).
pub const WUERFELN_WECHSELT_GRUNDMUSTER: bool = true;

/// Was der Editor mit Zeilen ohne Schlag macht.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeereZeilen {
    /// Nur Zeilen mit Schlägen; eine Zeile bleibt stehen, solange der Clip offen ist, damit
    /// beim Ziehen am Feld nichts springt.
    Ausblenden,
    /// Immer alle Zeilen, die der Stil kennt.
    Zeigen,
}

/// Vorgabe: ausblenden (Bericht des Kerns, Frage 6).
pub const LEERE_ZEILEN: LeereZeilen = LeereZeilen::Ausblenden;

/// Swing bei Stilen, die in 1/32 schreiben (Trap). Der Swing des Step-Sequencers verschiebt
/// jeden zweiten Step, bei 1/32 also die 32stel statt der Sechzehntel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwingBei32 {
    /// Kein Swing, der Drehregler ruht (empfohlen in beiden Berichten).
    Aus,
    /// Der Regler wirkt und verschiebt die 32stel.
    Zweiunddreissigstel,
}

/// Vorgabe: bei 1/32 kein Swing.
pub const SWING_BEI_32STEL: SwingBei32 = SwingBei32::Aus;

/// So viele Takte hat ein Drummer-Clip, den ein Stil aus der Leiste anlegt (Logic: 8). Bei
/// weniger Platz bis zum nächsten Clip entsprechend kürzer.
pub const NEUER_CLIP_TAKTE: u32 = 8;

/// Hat die Spur schon ein Drum-Kit mit eigenen Klängen, füllt ein Stil nur die Töne, auf denen
/// noch nichts liegt (sonst blieben Zeilen des Drummers still). `false`: Das Kit bleibt, wie
/// es ist.
pub const KIT_ERGAENZEN: bool = true;

// ---------------------------------------------------------------------------
// Logik ohne Bild
// ---------------------------------------------------------------------------

/// Länge eines Takts in Schlägen. Die eine Stelle, an der der Drummer Takte misst; mit
/// Taktartwechseln (OSY-23) gehört hierher die Taktart an der Stelle des Clips.
pub fn takt_schlaege(p: &Projekt) -> f64 {
    p.taktart.schlaege_pro_takt()
}

fn taktart(p: &Projekt) -> osynth_drummer::Taktart {
    osynth_drummer::Taktart::neu(p.taktart.zaehler, p.taktart.nenner)
}

fn schrittweite(s: osynth_drummer::Schrittweite) -> Schrittweite {
    use osynth_drummer::Schrittweite as D;
    match s {
        D::Achtel => Schrittweite::Achtel,
        D::Sechzehntel => Schrittweite::Sechzehntel,
        D::Zweiunddreissigstel => Schrittweite::Zweiunddreissigstel,
        D::AchtelTriole => Schrittweite::AchtelTriole,
        D::SechzehntelTriole => Schrittweite::SechzehntelTriole,
    }
}

/// Steps je Takt eines Stils in der Taktart des Projekts.
pub fn steps_je_takt(p: &Projekt, stil: Stil) -> u32 {
    ((takt_schlaege(p) / schrittweite(stil.schrittweite()).schlaege()).round() as u32).max(1)
}

/// Wirkt der Swing bei diesem Stil? (Siehe [`SWING_BEI_32STEL`].)
pub fn swing_wirkt(stil: Stil) -> bool {
    stil.schrittweite() != osynth_drummer::Schrittweite::Zweiunddreissigstel || SWING_BEI_32STEL == SwingBei32::Zweiunddreissigstel
}

/// Swing, den das Muster bekommt (auf Tausendstel gerundet, damit aus `f32` kein Rauschen in
/// die Projektdatei kommt).
fn muster_swing(e: &DrummerEinstellungen) -> f64 {
    if !swing_wirkt(e.stil) || !e.swing.is_finite() {
        return 0.0;
    }
    (e.swing.clamp(0.0, 1.0) as f64 * 1000.0).round() / 1000.0
}

/// Name, den der Drummer seinem Muster gibt: „Techno · Treibend“ (Stil und Grundmuster).
pub fn muster_name(e: &DrummerEinstellungen) -> String {
    let namen = e.stil.grundmuster_namen();
    match namen.get(e.grundmuster_index()) {
        Some(g) => format!("{} \u{00b7} {g}", e.stil.name()),
        None => e.stil.name().to_string(),
    }
}

/// Freier Name für ein Muster des Drummers: `basis`, sonst „basis 2“, „basis 3“ …
fn name_frei(p: &Projekt, basis: &str, ausser: Option<&str>) -> String {
    let belegt = |n: &str| p.muster.iter().any(|m| m.name == n && Some(m.id.as_str()) != ausser);
    if !belegt(basis) {
        return basis.to_string();
    }
    (2..).map(|n| format!("{basis} {n}")).find(|n| !belegt(n)).expect("endlos viele Namen")
}

/// Heißt das Muster noch so, wie der Drummer es genannt hat (auch mit Nummer dahinter)?
fn heisst_wie_vom_drummer(name: &str, e: &DrummerEinstellungen) -> bool {
    let basis = muster_name(e);
    name == basis || name.strip_prefix(&basis).and_then(|r| r.strip_prefix(' ')).is_some_and(|nr| nr.parse::<u32>().is_ok())
}

/// Neue Saat für „Neu würfeln“ und neue Clips.
pub fn neue_saat() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static Z: AtomicU64 = AtomicU64::new(0);
    let zeit = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0);
    // SplitMix64 über Zeit und Zähler: zwei Aufrufe im selben Augenblick ergeben Verschiedenes
    let mut x = zeit ^ Z.fetch_add(1, Ordering::Relaxed).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    // 53 Bit: so steht die Saat in JSON als ganze Zahl, die jedes Werkzeug genau liest
    (x ^ (x >> 31)) >> 11
}

/// So viele Takte brauchen die Clips, die das Muster spielen (der längste zählt, mit seinem
/// Versatz nach Teilen oder Kürzen am Anfang). `None` ohne Clip.
pub fn takte_der_clips(p: &Projekt, muster_id: &str) -> Option<u32> {
    let takt = takt_schlaege(p);
    p.spuren
        .iter()
        .flat_map(|s| s.clips.iter())
        .filter(|c| matches!(&c.inhalt, ClipInhalt::Muster(mc) if mc.muster == muster_id))
        .map(|c| {
            let versatz = c.schleife.map(|s| s.versatz).filter(|v| v.is_finite()).unwrap_or(0.0).max(0.0);
            (((versatz + c.laenge) / takt) - 1e-6).ceil().max(1.0) as u32
        })
        .max()
}

/// Stelle für eine neue Zeile der Rolle: hinter der letzten Zeile einer früheren Rolle, vor der
/// ersten einer späteren (Reihenfolge wie `Rolle::ALLE`: Kick, Snare, Clap, Hats …).
fn zeilen_platz(m: &Muster, rolle: Rolle) -> usize {
    let rang = |z: &Zeile| crate::werkskit::rolle_fuer_ton(z.ton).map(|r| r as usize);
    let ich = rolle as usize;
    match m.zeilen.iter().rposition(|z| rang(z).is_some_and(|r| r < ich)) {
        Some(i) => i + 1,
        None => m.zeilen.iter().position(|z| rang(z).is_some_and(|r| r > ich)).unwrap_or(m.zeilen.len()),
    }
}

/// **Der Drummer schreibt die Steps des Musters** nach seinen Einstellungen. Steps mit einer
/// Nummer unter `behalten_bis` bleiben, wie sie sind (0 = alles neu). Die Länge folgt den
/// Clips des Musters (ohne Clip der jetzigen Länge), begrenzt auf `MAX_STEPS`.
///
/// Je Rolle eine Zeile auf dem Ton nach General MIDI (`werkskit::ton`): auf einer Spur mit
/// Drum-Kit der Klang, auf einer Spur mit Plugin-Instrument die Note. Zeilen entstehen, sobald
/// ihre Rolle einen Schlag hat; vorhandene Zeilen bleiben mit Stumm, Solo und Farbe stehen und
/// werden höchstens leer. Zeilen auf anderen Tönen (von Hand angelegt) rührt der Drummer nicht an.
///
/// Ohne eingeschalteten Drummer passiert nichts. `Err` mit Klartext bei einer Taktart, die der
/// Drummer nicht spielt.
pub fn schreiben(p: &mut Projekt, muster_id: &str, behalten_bis: u16) -> Result<(), String> {
    let (takt, ta) = (takt_schlaege(p), taktart(p));
    let wunsch = takte_der_clips(p, muster_id);
    let Some(m) = p.muster_mut(muster_id) else { return Ok(()) };
    let Some(e) = m.drummer_an().cloned() else { return Ok(()) };
    let schritt = schrittweite(e.stil.schrittweite());
    let je_takt = ((takt / schritt.schlaege()).round() as u32).max(1);
    let max_takte = (MAX_STEPS as u32 / je_takt).max(1);
    let takte = wunsch.unwrap_or_else(|| ((m.dauer() / takt) - 1e-6).ceil().max(1.0) as u32).clamp(1, max_takte);
    let dm = erzeuge(&e, takte, ta).map_err(|f| f.to_string())?;
    // nur im selben Raster lassen sich vorhandene Steps behalten
    let ab = if m.schritt == schritt { behalten_bis.min(m.steps()) } else { 0 };
    m.schritt = schritt;
    m.laenge = (dm.steps_gesamt() as u32).clamp(1, MAX_STEPS as u32) as u16;
    m.swing = muster_swing(&e);
    for rolle in Rolle::ALLE {
        let ton = crate::werkskit::ton(rolle);
        let neu: Vec<Step> = dm
            .zeile(rolle)
            .into_iter()
            .flat_map(|z| z.schlaege())
            .filter(|(nr, _)| *nr >= ab as usize && *nr < m.laenge as usize)
            .map(|(nr, anschlag)| Step { nr: nr as u16, anschlag: anschlag.clamp(1, 127) })
            .collect();
        match m.zeilen.iter_mut().find(|z| z.ton == ton) {
            Some(z) => {
                z.steps.retain(|s| s.nr < ab);
                z.steps.extend(neu);
            }
            None if !neu.is_empty() || (LEERE_ZEILEN == LeereZeilen::Zeigen && dm.zeile(rolle).is_some()) => {
                let mut z = Zeile::neu(rolle.name(), ton, klang_vorschlag(rolle.name()).2);
                z.steps = neu;
                let i = zeilen_platz(m, rolle);
                m.zeilen.insert(i, z);
            }
            None => {}
        }
    }
    p.muster_clips_abgleichen();
    Ok(())
}

/// Nach jedem Bild: Die Länge jedes Drummer-Musters folgt seinen Clips. Wird ein Clip länger,
/// schreibt der Drummer die neuen Takte dazu (die vorhandenen bleiben); wird er kürzer, endet
/// das Muster früher (was dahinter stand, bleibt im Muster liegen und klingt nicht). Passt die
/// Länge schon, passiert nichts, also auch nichts beim Laden eines gesicherten Projekts.
pub fn laengen_abgleichen(p: &mut Projekt) {
    let takt = takt_schlaege(p);
    let arbeit: Vec<(String, u16, u16)> = p
        .muster
        .iter()
        .filter(|m| m.drummer_an().is_some())
        .filter_map(|m| {
            let je_takt = ((takt / m.schritt.schlaege()).round() as u32).max(1);
            let takte = takte_der_clips(p, &m.id)?.clamp(1, (MAX_STEPS as u32 / je_takt).max(1));
            let soll = (takte * je_takt).min(MAX_STEPS as u32) as u16;
            (soll != m.steps()).then(|| (m.id.clone(), m.steps(), soll))
        })
        .collect();
    for (id, ist, soll) in arbeit {
        if soll < ist {
            if let Some(m) = p.muster_mut(&id) {
                m.laenge = soll;
            }
        } else {
            // eine Taktart, die der Drummer nicht spielt: Das Muster bleibt, wie es ist
            let _ = schreiben(p, &id, ist);
        }
    }
}

/// Eine Bewegung am Drummer: Einstellungen ändern, Steps neu schreiben. Heißt das Muster noch
/// so, wie der Drummer es genannt hat, bekommt es den Namen der neuen Einstellungen (Stil oder
/// Grundmuster gewechselt), seine gleichnamigen Clips mit.
pub fn einstellen(p: &mut Projekt, muster_id: &str, f: impl FnOnce(&mut DrummerEinstellungen)) -> Result<(), String> {
    let Some(m) = p.muster_mut(muster_id) else { return Ok(()) };
    let Some(d) = m.drummer.as_mut().filter(|d| d.an) else { return Ok(()) };
    let alt = d.einstellungen.clone();
    f(&mut d.einstellungen);
    d.einstellungen = d.einstellungen.bereinigt();
    let neu = d.einstellungen.clone();
    if neu == alt {
        return Ok(());
    }
    if heisst_wie_vom_drummer(&m.name, &alt) && muster_name(&alt) != muster_name(&neu) {
        let name = name_frei(p, &muster_name(&neu), Some(muster_id));
        steps::muster_umbenennen(p, muster_id, &name);
    }
    let ergebnis = schreiben(p, muster_id, 0);
    if ergebnis.is_err()
        && let Some(d) = p.muster_mut(muster_id).and_then(|m| m.drummer.as_mut())
    {
        // nichts geschrieben: Einstellungen und Steps bleiben beieinander
        d.einstellungen = alt;
    }
    ergebnis
}

/// „Neu würfeln“: neue Saat. Mit [`WUERFELN_WECHSELT_GRUNDMUSTER`] wechselt dabei auch das
/// Grundmuster, sonst bleibt es stehen.
pub fn wuerfeln(p: &mut Projekt, muster_id: &str, saat: u64) -> Result<(), String> {
    einstellen(p, muster_id, |e| {
        if !WUERFELN_WECHSELT_GRUNDMUSTER && e.grundmuster.is_none() {
            e.grundmuster = Some(e.grundmuster_index() as u8);
        }
        e.saat = saat;
    })
}

/// Anderer Stil: Swing des Stils, Feld, Regler und Saat bleiben.
pub fn stil_setzen(p: &mut Projekt, muster_id: &str, stil: Stil) -> Result<(), String> {
    einstellen(p, muster_id, |e| *e = e.clone().mit_stil(stil))
}

/// Drummer für ein Muster einschalten: Ruhen dort Einstellungen (nach „Von Hand weiter“),
/// gelten sie wieder, sonst die Vorgaben von `stil` mit `saat`. Die Steps des Musters werden
/// neu geschrieben.
pub fn einschalten(p: &mut Projekt, muster_id: &str, stil: Stil, saat: u64) -> Result<(), String> {
    if !taktart(p).unterstuetzt() {
        return Err(osynth_drummer::DrummerFehler::TaktartNichtUnterstuetzt(taktart(p)).to_string());
    }
    let Some(m) = p.muster_mut(muster_id) else { return Ok(()) };
    match &mut m.drummer {
        Some(d) => d.an = true,
        None => {
            let mut e = DrummerEinstellungen::fuer_stil(stil);
            e.saat = saat;
            m.drummer = Some(MusterDrummer::neu(e));
        }
    }
    schreiben(p, muster_id, 0)
}

/// „Von Hand weiter“: Der Drummer ist für dieses Muster aus, es ist ein gewöhnliches Muster.
/// Die geschriebenen Steps bleiben, Zeilen ohne Schlag fallen weg. Die Einstellungen ruhen im
/// Muster, bis jemand den Drummer wieder einschaltet.
pub fn abschalten(p: &mut Projekt, muster_id: &str) {
    let Some(m) = p.muster_mut(muster_id) else { return };
    let Some(d) = m.drummer.as_mut().filter(|d| d.an) else { return };
    d.an = false;
    let n = m.steps();
    m.zeilen.retain(|z| crate::werkskit::rolle_fuer_ton(z.ton).is_none() || z.steps.iter().any(|s| s.nr < n));
}

/// Länge eines neuen Drummer-Clips an `schlag`: [`NEUER_CLIP_TAKTE`], kürzer, wenn vorher ein
/// anderer Clip der Spur beginnt (mindestens ein Takt).
fn neue_laenge(p: &Projekt, spur: usize, schlag: f64) -> f64 {
    let takt = takt_schlaege(p);
    let voll = NEUER_CLIP_TAKTE as f64 * takt;
    let naechster = p.spuren[spur].clips.iter().map(|c| c.position).filter(|&a| a > schlag + 1e-9).fold(f64::INFINITY, f64::min);
    let frei = ((naechster - schlag) / takt + 1e-9).floor() * takt;
    if frei >= takt { voll.min(frei) } else { voll }
}

/// Drummer-Clip auf einer MIDI-Spur anlegen (Stil aus der Leiste „Drummer“): neues Muster mit
/// eingeschaltetem Drummer, Clip an `schlag`. Das Drum-Kit der Spur ist Sache des Aufrufers
/// (`App::drummer_aktion`, braucht die Sitzung). Liefert die ID des Clips.
pub fn clip_anlegen(p: &mut Projekt, auswahl: &mut Auswahl, spur: usize, schlag: f64, stil: Stil, saat: u64) -> Result<String, String> {
    if p.spuren.get(spur).is_none_or(|s| s.art != SpurArt::Midi) {
        return Err("Ein Drummer-Clip passt nur auf eine MIDI-Spur".into());
    }
    if !taktart(p).unterstuetzt() {
        return Err(osynth_drummer::DrummerFehler::TaktartNichtUnterstuetzt(taktart(p)).to_string());
    }
    let mut e = DrummerEinstellungen::fuer_stil(stil);
    e.saat = saat;
    let mut m = Muster::neu(&name_frei(p, &muster_name(&e), None));
    m.drummer = Some(MusterDrummer::neu(e));
    let id = m.id.clone();
    p.muster.push(m);
    let schlag = schlag.max(0.0);
    let laenge = neue_laenge(p, spur, schlag);
    let clip = p.muster_clip_anlegen(spur, &id, schlag, laenge).ok_or("Die Spur gibt es nicht mehr")?;
    schreiben(p, &id, 0)?;
    auswahl.clips = vec![clip.clone()];
    auswahl.spur = Some(p.spuren[spur].id.clone());
    Ok(clip)
}

/// Muster des Clips, wenn es ein Muster-Clip ist.
fn muster_id(p: &Projekt, clip_id: &str) -> Option<String> {
    match &b::clip(p, clip_id)?.inhalt {
        ClipInhalt::Muster(mc) => Some(mc.muster.clone()),
        _ => None,
    }
}

/// Drummer-Clips tragen im Arrangement ◆ vor dem Namen (Entscheidung 37). Liefert für so
/// einen Clip eine Kopie mit der Marke im Namen, sonst `None`.
pub fn clip_mit_marke(p: &Projekt, c: &osynth_modell::Clip) -> Option<osynth_modell::Clip> {
    p.drummer_clip(c).then(|| osynth_modell::Clip { name: format!("\u{25c6} {}", c.name), ..c.clone() })
}

/// Aktionen des Drummers, die die Sitzung brauchen (das Werks-Kit kommt als Samples ins Projekt).
#[derive(Clone, Debug)]
pub enum DrummerAktion {
    /// Stil aus der Leiste auf eine Spur (Index) bzw. unter die Spuren (`None`) gezogen
    Ablegen { stil: Stil, spur: Option<usize>, schlag: f64 },
    /// Schalter „Drummer“ an einem gewöhnlichen Muster-Clip
    Einschalten { clip: String, stil: Stil },
    /// Leiste „Drummer“: anderer Stil für das Muster (ID) des offenen Clips
    Stil { muster: String, stil: Stil },
    /// Leiste „Drummer“ (nur ohne [`WUERFELN_WECHSELT_GRUNDMUSTER`]): Grundmuster wählen
    Grundmuster { muster: String, index: u8 },
}

// ---------------------------------------------------------------------------
// Editor
// ---------------------------------------------------------------------------

/// Maße nach dem Entwurf (`drummer.html`: `.xy`, `.pad`, `.reg`, `.kn2`, `.gen`).
const FELD_SPALTE: f32 = 212.0;
const REGLER_SPALTE: f32 = 250.0;
const SPALTE_RAND: f32 = 14.0;
/// Band der Überschriften über Feld, Reglern und Steps; darunter beginnen alle drei auf einer Linie
const KOPF_H: f32 = 32.0;
const FELD_B: f32 = 184.0;
const FELD_H: f32 = 150.0;
const PUNKT_R: f32 = 9.0;
const ZEILE_H: f32 = 27.0;
const NAME_B: f32 = 74.0;
const SCHALTER_B: f32 = 26.0;
const SCHALTER_H: f32 = 15.0;
const KNOPF: f32 = 30.0;
const KNOPF_ABSTAND: f32 = 26.0;
/// Linien im Feld (Entwurf: #252528)
const FELD_GITTER: Color32 = Color32::from_rgb(0x25, 0x25, 0x28);
/// Schiene der Schieberegler (Entwurf: #3a3a3e)
const SCHIENE: Color32 = theme::KNOB_TRACK;

/// Wo die Bedienelemente im letzten Bild lagen (für Tests und Bilder).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrummerLage {
    /// das Feld laut × komplex
    pub feld: Rect,
    /// Mitte des Punkts
    pub punkt: Pos2,
    /// Schieberegler und Schalter je Gruppe (Kick, Snare/Clap, Hats, Percussion)
    pub regler: [Rect; 4],
    pub schalter: [Rect; 4],
    /// Drehregler Fills, Swing, Ghosts (und Fill-Größe mit [`FillRegler::Zwei`])
    pub knoepfe: [Rect; 4],
    /// Knöpfe der Leiste: „Drummer“, „Neu würfeln“, „Von Hand weiter“
    pub leiste: [Rect; 3],
    /// Takt blättern: zurück, vor (leer, wenn alles auf einmal zu sehen ist)
    pub blaettern: [Rect; 2],
    /// erster und letzter sichtbarer Takt (ab 1) und die Zahl der Takte
    pub takte: (u32, u32, u32),
}

impl Default for DrummerLage {
    fn default() -> Self {
        DrummerLage { feld: Rect::NOTHING, punkt: Pos2::ZERO, regler: [Rect::NOTHING; 4], schalter: [Rect::NOTHING; 4], knoepfe: [Rect::NOTHING; 4], leiste: [Rect::NOTHING; 3], blaettern: [Rect::NOTHING; 2], takte: (1, 1, 1) }
    }
}

/// Zustand des Drummer-Editors zwischen den Bildern.
pub struct DrummerEditor {
    /// ein oder zwei Drehregler für die Fills, Vorgabe [`FILL_REGLER`] (hier umstellbar für
    /// Bilder der Alternative)
    pub fill_regler: FillRegler,
    /// Muster, das gerade offen ist, und seine Zeilen, die stehen bleiben (siehe [`LEERE_ZEILEN`])
    bleibt: (String, Vec<String>),
    lage: DrummerLage,
    /// letzter Hinweis „gesperrt“ (nicht bei jedem Bild eines Ziehens)
    hinweis: Option<std::time::Instant>,
    /// erster Step, der zu sehen ist (geblättert wird in ganzen Takten)
    start: u16,
    /// Folgt die Ansicht dem laufenden Step, merkt sie sich die Seite
    seite_gefolgt: Option<u16>,
}

impl Default for DrummerEditor {
    fn default() -> Self {
        DrummerEditor { fill_regler: FILL_REGLER, bleibt: Default::default(), lage: Default::default(), hinweis: None, start: 0, seite_gefolgt: None }
    }
}

fn woerter(v: f32, w: [&'static str; 4]) -> &'static str {
    if v <= 0.005 {
        w[0]
    } else if v < 0.34 {
        w[1]
    } else if v < 0.67 {
        w[2]
    } else {
        w[3]
    }
}

fn ueberschrift(pa: &egui::Painter, pos: Pos2, text: &str) {
    malen::text_gesperrt(pa, pos, Align2::LEFT_CENTER, &text.to_uppercase(), theme::schrift_semibold(10.0), theme::T_3, 0.6);
}

impl DrummerEditor {
    /// Lage der Bedienelemente im letzten Bild.
    pub fn lage(&self) -> DrummerLage {
        self.lage
    }

    /// Kopfzeile rechts neben den Reitern für einen Muster-Clip: bei eingeschaltetem Drummer
    /// Name, Spur und Länge, rechts „Drummer“, „Neu würfeln“, „Von Hand weiter“; sonst die
    /// Leiste des Step-Sequencers und rechts daneben der Schalter „Drummer“.
    #[allow(clippy::too_many_arguments)]
    pub fn kopfleiste(&mut self, ui: &mut egui::Ui, r: Rect, p: &mut Projekt, clip_id: &str, steps: &mut StepEditor, stil: Stil, aktionen: &mut Vec<Aktion>) {
        let Some(mid) = muster_id(p, clip_id) else { return };
        let an = p.muster(&mid).is_some_and(|m| m.drummer_an().is_some());
        let ruht = p.muster(&mid).is_some_and(|m| m.drummer.is_some());
        let pa = ui.painter().with_clip_rect(r);
        let cy = r.center().y;
        let mut x = r.max.x;
        let knopf = |ui: &mut egui::Ui, x: &mut f32, seg: Segment, id: &str| -> egui::Response {
            *x -= malen::grp_breite(&pa, GrpArt::Klein, std::slice::from_ref(&seg));
            let (mut rs, _) = malen::grp(ui, Id::unique(id), pos2(*x, cy), GrpArt::Klein, &[seg]);
            *x -= 8.0;
            rs.remove(0)
        };
        self.lage.leiste = [Rect::NOTHING; 3];
        if an {
            let hand = knopf(ui, &mut x, Segment::text("Von Hand weiter").tipp("Drummer für dieses Muster abschalten: Die Steps bleiben und gehören dir"), "drummer-hand");
            let wuerfel = knopf(ui, &mut x, Segment::text("Neu würfeln").tipp("Neue Saat: andere Verzierungen und ein anderes Grundmuster des Stils"), "drummer-wuerfeln");
            let seg = Segment { text: Some("Drummer".into()), an: true, an_flaeche: Some((theme::AMBER, theme::AMBER_TEXT)), tipp: Some("Der Drummer schreibt die Steps dieses Musters. Klick schaltet ihn ab (wie „Von Hand weiter“)".into()), ..Default::default() };
            let schalter = knopf(ui, &mut x, seg, "drummer-schalter");
            self.lage.leiste = [schalter.rect, wuerfel.rect, hand.rect];
            if wuerfel.clicked()
                && let Err(e) = wuerfeln(p, &mid, neue_saat())
            {
                aktionen.push(Aktion::Fehler(e));
            }
            if hand.clicked() || schalter.clicked() {
                abschalten(p, &mid);
            }
        } else {
            let tipp = if ruht { "Drummer wieder einschalten: Er schreibt die Steps dieses Musters neu" } else { "Drummer einschalten: Er schreibt die Steps dieses Musters neu (Stil aus der Leiste „Drummer“)" };
            let schalter = knopf(ui, &mut x, Segment::text("Drummer").tipp(tipp), "drummer-schalter");
            self.lage.leiste[0] = schalter.rect;
            if schalter.clicked() {
                aktionen.push(Aktion::Drummer(DrummerAktion::Einschalten { clip: clip_id.to_string(), stil }));
            }
            x -= 6.0;
        }
        steps.ansicht.ohne_werte = an;
        steps.kopfleiste(ui, Rect::from_min_max(r.min, pos2(x.max(r.min.x), r.max.y)), p, clip_id);
    }

    /// Den Drummer links in `rect` zeichnen und den Step-Sequencer für dieses Bild einstellen.
    /// Liefert die Fläche, in die der Aufrufer danach `StepEditor::zeichnen` setzt: bei einem
    /// gewöhnlichen Muster ganz `rect`.
    #[allow(clippy::too_many_arguments)]
    pub fn zeichnen(&mut self, ui: &mut egui::Ui, rect: Rect, p: &mut Projekt, status: &Status, clip_id: &str, steps: &mut StepEditor, aktionen: &mut Vec<Aktion>) -> Rect {
        let kopf_ohne_werte = steps.ansicht.ohne_werte;
        steps.ansicht = Ansicht { ohne_werte: kopf_ohne_werte, ..Default::default() };
        let hand = steps.hand_nehmen();
        let Some(mid) = muster_id(p, clip_id) else { return rect };
        let Some(e) = p.muster(&mid).and_then(|m| m.drummer_an()).cloned() else {
            self.bleibt = Default::default();
            self.seite_gefolgt = None;
            return rect;
        };
        // von Hand an den Steps (siehe HAND_BEI_DRUMMER)
        if hand {
            match HAND_BEI_DRUMMER {
                HandBeiDrummer::Gesperrt => {
                    if self.hinweis.is_none_or(|t| t.elapsed().as_secs_f32() > 2.5) {
                        aktionen.push(Aktion::Meldung("Der Drummer schreibt diese Steps. „Von Hand weiter“ schaltet ihn ab, dann gehört das Muster dir.".into()));
                        self.hinweis = Some(std::time::Instant::now());
                    }
                }
                HandBeiDrummer::SchaltetAb => {
                    abschalten(p, &mid);
                    aktionen.push(Aktion::Meldung("Drummer abgeschaltet: Das Muster gehört jetzt dir. Der Schalter „Drummer“ holt ihn zurück.".into()));
                    return rect;
                }
            }
        }

        let pa = ui.painter().with_clip_rect(rect);
        let ppp = ui.ctx().pixels_per_point();
        pa.rect_filled(rect, 0.0, theme::PANEL);
        let (x0, y0) = (rect.min.x, rect.min.y);
        let x1 = x0 + FELD_SPALTE;
        let x2 = x1 + REGLER_SPALTE;
        let kopf_y = y0 + KOPF_H / 2.0 + 1.0;
        let oben = y0 + KOPF_H;
        let mut neu = e.clone();
        let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(rect).id_salt(("drummer", clip_id)));
        kind.set_clip_rect(rect.intersect(ui.clip_rect()));

        // ---------------------------------------------------------------- Feld laut × komplex
        ueberschrift(&pa, pos2(x0 + SPALTE_RAND, kopf_y), "Laut \u{2191}  \u{00b7}  Komplex \u{2192}");
        let feld = malen::px_rect(Rect::from_min_size(pos2(x0 + SPALTE_RAND, oben), vec2(FELD_B, FELD_H)), ppp);
        pa.rect_filled(feld, CornerRadius::same(6), theme::WELL);
        for i in 1..4 {
            malen::vstrich(&pa, feld.min.x + feld.width() * i as f32 / 4.0, feld.min.y + 1.0, feld.max.y - 1.0, FELD_GITTER);
            malen::hstrich(&pa, feld.min.x + 1.0, feld.max.x - 1.0, feld.min.y + feld.height() * i as f32 / 4.0, FELD_GITTER);
        }
        pa.rect_stroke(feld, CornerRadius::same(6), Stroke::new(1.0, theme::LINE), StrokeKind::Inside);
        // der Punkt bleibt ganz im Feld
        let innen = feld.shrink(PUNKT_R + 3.0);
        let resp = kind.interact(feld, Id::unique(("drummer-feld", clip_id)), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, "Feld laut und komplex"));
        if resp.double_clicked() {
            (neu.laut, neu.komplex) = (0.5, 0.5);
        } else if (resp.is_pointer_button_down_on() || resp.clicked())
            && let Some(m) = resp.interact_pointer_pos()
        {
            neu.komplex = ((m.x - innen.min.x) / innen.width()).clamp(0.0, 1.0);
            neu.laut = ((innen.max.y - m.y) / innen.height()).clamp(0.0, 1.0);
            // auf Hundertstel: ruhige Werte in der Projektdatei und im Versionsvergleich
            neu.komplex = (neu.komplex * 100.0).round() / 100.0;
            neu.laut = (neu.laut * 100.0).round() / 100.0;
        }
        let punkt = pos2(innen.min.x + neu.komplex * innen.width(), innen.max.y - neu.laut * innen.height());
        let aktiv = resp.hovered() || resp.dragged();
        pa.circle_filled(punkt, PUNKT_R, if aktiv { malen::schattieren(theme::AMBER, 0.12) } else { theme::AMBER });
        pa.circle_stroke(punkt, PUNKT_R - 1.0, Stroke::new(2.0, theme::AMBER_TEXT));
        resp.on_hover_text(format!("laut {} % \u{00b7} komplex {} %\nZiehen: nach oben lauter, nach rechts komplexer. Doppelklick: Mitte", theme::zahl(neu.laut as f64 * 100.0, 0), theme::zahl(neu.komplex as f64 * 100.0, 0)));
        let achse_y = feld.max.y + 5.0 + 7.0;
        pa.text(pos2(feld.min.x, achse_y), Align2::LEFT_CENTER, "einfach", theme::schrift(10.5), theme::T_3);
        pa.text(pos2(feld.max.x, achse_y), Align2::RIGHT_CENTER, "komplex", theme::schrift(10.5), theme::T_3);
        self.lage.feld = feld;
        self.lage.punkt = punkt;
        malen::vstrich(&pa, x1 - 1.0, y0, rect.max.y, theme::LINE);

        // ---------------------------------------------------------------- Instrumente
        ueberschrift(&pa, pos2(x1 + SPALTE_RAND, kopf_y), "Instrumente");
        let links = x1 + SPALTE_RAND;
        let rechts = x2 - 1.0 - SPALTE_RAND;
        for (i, g) in Gruppe::ALLE.into_iter().enumerate() {
            let cy = oben + i as f32 * ZEILE_H + ZEILE_H / 2.0;
            let mut r = neu.gruppe(g);
            pa.text(pos2(links, cy), Align2::LEFT_CENTER, g.name(), theme::schrift_medium(12.0), if r.an { theme::T_HI } else { theme::T_3 });
            // Schalter
            let sr = malen::px_rect(Rect::from_min_size(pos2(rechts - SCHALTER_B, cy - SCHALTER_H / 2.0), vec2(SCHALTER_B, SCHALTER_H)), ppp);
            let sresp = kind.interact(sr.expand(3.0), Id::unique(("drummer-schalter", i)), Sense::click());
            sresp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{} an/aus", g.name())));
            if sresp.clicked() {
                r.an = !r.an;
            }
            let (grund, kappe, kx) = if r.an { (theme::AMBER, theme::AMBER_TEXT, sr.max.x - 2.0 - 5.5) } else { (if sresp.hovered() { theme::CTL_HI } else { theme::CTL }, theme::T_2, sr.min.x + 2.0 + 5.5) };
            pa.rect_filled(sr, CornerRadius::same(8), grund);
            pa.circle_filled(pos2(kx, sr.center().y), 5.5, kappe);
            sresp.on_hover_text(format!("{} {}", g.name(), if r.an { "ausschalten" } else { "einschalten" }));
            // Schieberegler: Menge und Variation der Gruppe
            let schiene = Rect::from_min_max(pos2(links + NAME_B + 8.0, cy - 1.5), pos2(sr.min.x - 8.0, cy + 1.5));
            let rr = Rect::from_min_max(pos2(schiene.min.x - 6.0, cy - 10.0), pos2(schiene.max.x + 6.0, cy + 10.0));
            let rresp = kind.interact(rr, Id::unique(("drummer-regler", i)), Sense::click_and_drag());
            rresp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, g.name()));
            if rresp.double_clicked() || (rresp.clicked() && kind.input(|i| i.modifiers.command)) {
                r.menge = 0.5;
            } else if (rresp.is_pointer_button_down_on() || rresp.clicked())
                && let Some(m) = rresp.interact_pointer_pos()
            {
                r.menge = (((m.x - schiene.min.x) / schiene.width()).clamp(0.0, 1.0) * 100.0).round() / 100.0;
            }
            let rad = widgets::mausrad(&kind, &rresp);
            if rad != 0.0 {
                r.menge = ((r.menge + rad * 0.02).clamp(0.0, 1.0) * 100.0).round() / 100.0;
            }
            let wx = schiene.min.x + schiene.width() * r.menge;
            pa.rect_filled(schiene, CornerRadius::same(2), SCHIENE);
            pa.rect_filled(Rect::from_min_max(schiene.min, pos2(wx, schiene.max.y)), CornerRadius::same(2), if r.an { theme::AMBER } else { theme::T_3 });
            let griff_aktiv = rresp.hovered() || rresp.dragged();
            pa.circle_filled(pos2(wx, cy), 5.5, if !r.an { theme::T_2 } else if griff_aktiv { Color32::WHITE } else { theme::T_HI });
            rresp.on_hover_text(format!("{}: {} %. Mitte folgt genau dem Feld, rechts dichter, links sparsamer. Doppelklick: Mitte", g.name(), theme::zahl(r.menge as f64 * 100.0, 0)));
            *neu.gruppe_mut(g) = r;
            self.lage.regler[i] = rr;
            self.lage.schalter[i] = sr;
        }
        // Drehregler Fills, Swing, Ghosts
        let trenn_y = oben + 4.0 * ZEILE_H + 8.0;
        malen::hstrich(&pa, links, rechts, trenn_y, theme::DIV);
        let ky = trenn_y + 1.0 + 9.0 + KNOPF / 2.0;
        let stil = ReglerStil { groesse: 35.0, breite: 3.0, wert_farbe: theme::AMBER, kappe: false, zweipolig: false, gedimmt: false };
        self.lage.knoepfe = [Rect::NOTHING; 4];
        let swing_an = swing_wirkt(neu.stil);
        let fill_regler = self.fill_regler;
        let mut nr = 0;
        // liefert den neuen Wert (auf Hundertstel), wenn jemand am Regler gedreht hat
        let mut dreh = |kind: &mut egui::Ui, nr: &mut usize, name: &str, wert: f32, standard: f32, text: String, an: bool, tipp: String| -> Option<f32> {
            let mitte = pos2(links + KNOPF / 2.0 + *nr as f32 * (KNOPF + KNOPF_ABSTAND), ky);
            let fl = Rect::from_center_size(mitte, vec2(KNOPF + 6.0, KNOPF + 6.0));
            let s = ReglerStil { gedimmt: !an, ..stil };
            let mut w = wert as f64;
            let mut bewegt = false;
            if an {
                let resp = widgets::regler(kind, fl, mitte, Id::unique(("drummer-knopf", name)), &mut w, standard as f64, &s);
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, name));
                bewegt = resp.changed();
                resp.on_hover_text(tipp);
            } else {
                widgets::regler_zeichnen(kind.painter(), mitte, 0.0, &s);
                kind.interact(fl, Id::unique(("drummer-knopf", name)), Sense::hover()).on_hover_text(tipp);
            }
            kind.painter().text(pos2(mitte.x, ky + KNOPF / 2.0 + 4.0 + 7.0), Align2::CENTER_CENTER, name, theme::schrift_medium(11.5), if an { theme::T_HI } else { theme::T_3 });
            kind.painter().text(pos2(mitte.x, ky + KNOPF / 2.0 + 4.0 + 21.0), Align2::CENTER_CENTER, text, theme::schrift(11.0), if an { theme::T_2 } else { theme::T_3 });
            self.lage.knoepfe[*nr] = fl;
            *nr += 1;
            bewegt.then(|| ((w * 100.0).round() / 100.0) as f32)
        };
        let oft = |v: f32| woerter(v, ["aus", "selten", "mittel", "oft"]).to_string();
        match fill_regler {
            FillRegler::Einer => {
                let v = neu.fills.regler();
                if let Some(v) = dreh(&mut kind, &mut nr, "Fills", v, 0.5, oft(v), true, "Fills am Ende von 4 und 8 Takten: mehr heißt öfter und größer. Doppelklick: mittel".into()) {
                    neu.fills = neu.fills.mit_regler(v);
                }
            }
            FillRegler::Zwei => {
                let v = neu.fills.haeufigkeit;
                if let Some(v) = dreh(&mut kind, &mut nr, "Fills", v, 0.5, oft(v), true, "Wie oft ein Fill kommt (am Ende von 4 und 8 Takten)".into()) {
                    neu.fills.haeufigkeit = v;
                }
                let v = neu.fills.groesse;
                if let Some(v) = dreh(&mut kind, &mut nr, "Größe", v, 0.5, woerter(v, ["winzig", "klein", "mittel", "groß"]).into(), true, "Wie groß ein Fill ist: von einer halben Zählzeit bis zum ganzen Takt".into()) {
                    neu.fills.groesse = v;
                }
            }
        }
        {
            let v = if swing_an { neu.swing } else { 0.0 };
            let text = if swing_an { format!("{} %", theme::zahl(v as f64 * 100.0, 0)) } else { "\u{2013}".to_string() };
            let tipp = if swing_an {
                "Swing: 0 % gerade, 100 % triolisch. Doppelklick: Vorgabe des Stils".to_string()
            } else {
                format!("{} schreibt in 1/32. Swing würde dort die 32stel verschieben und steht deshalb auf 0", neu.stil.name())
            };
            if let Some(v) = dreh(&mut kind, &mut nr, "Swing", v, neu.stil.swing(), text, swing_an, tipp) {
                neu.swing = v;
            }
        }
        {
            let v = neu.ghosts;
            if let Some(v) = dreh(&mut kind, &mut nr, "Ghosts", v, 0.3, woerter(v, ["keine", "wenig", "mittel", "viele"]).into(), true, "Ghost-Notes: leise Zwischenschläge, vor allem auf der Snare".into()) {
                neu.ghosts = v;
            }
        }
        malen::vstrich(&pa, x2 - 1.0, y0, rect.max.y, theme::LINE);

        if neu != e
            && let Err(f) = einstellen(p, &mid, |x| *x = neu)
        {
            aktionen.push(Aktion::Fehler(f));
        }

        // ---------------------------------------------------------------- Steps rechts
        let Some(m) = p.muster(&mid) else { return rect };
        let je_takt = steps_je_takt(p, e.stil) as u16;
        let gruppe = m.schritt.gruppe();
        let takte = (m.steps() as u32).div_ceil(je_takt as u32).max(1);
        // Step-Knöpfe so breit, dass ein Takt ganz zu sehen ist (höchstens wie im Entwurf)
        let mut masse = Masse::KOMPAKT;
        let platz = rect.max.x - x2 - masse.steps_ab(0) - 10.0;
        let luecken = ((je_takt as usize).div_ceil(gruppe).saturating_sub(1)) as f32 * steps::GRUPPE_ABSTAND;
        masse.step_b = ((platz - luecken) / je_takt as f32 - steps::STEP_ABSTAND).floor().clamp(12.0, Masse::KOMPAKT.step_b);
        // Zeilen mit Schlägen; was einmal zu sehen war, bleibt stehen, solange der Clip offen ist
        if self.bleibt.0 != mid {
            self.bleibt = (mid.clone(), Vec::new());
            self.seite_gefolgt = None;
            self.start = 0;
        }
        let n = m.steps();
        let sichtbar: Vec<String> = m
            .zeilen
            .iter()
            .filter(|z| LEERE_ZEILEN == LeereZeilen::Zeigen || z.steps.iter().any(|s| s.nr < n) || self.bleibt.1.contains(&z.id))
            .map(|z| z.id.clone())
            .collect();
        self.bleibt.1 = sichtbar.clone();
        steps.ansicht = Ansicht { masse, gesperrt: HAND_BEI_DRUMMER == HandBeiDrummer::Gesperrt, sichtbar: Some(sichtbar), ohne_werte: true, fenster: None };

        // Ganze Takte zeigen und blättern; der laufende Step bleibt sichtbar
        let sicht_b = (rect.max.x - x2 - masse.steps_ab(0) - 10.0).max(1.0);
        let passt = |k: u16| masse.breite(k.min(n), gruppe) <= sicht_b;
        let seite = if passt(je_takt) { je_takt } else if je_takt.is_multiple_of(2) && passt(je_takt / 2) { je_takt / 2 } else { gruppe as u16 }.clamp(1, n.max(1));
        let mut anzahl = seite;
        while anzahl + seite <= n && passt(anzahl + seite) {
            anzahl += seite;
        }
        let max_start = n - anzahl;
        self.start = (self.start.min(max_start) / seite) * seite;
        match steps::laufender_step(p, m, status) {
            Some(l) => {
                let s = ((l / anzahl) * anzahl).min(max_start);
                // jede Seite nur einmal anspringen: Wer beim Abspielen selbst blättert, bleibt
                // dort, bis der laufende Step die nächste Seite erreicht
                if (l < self.start || l >= self.start + anzahl) && self.seite_gefolgt != Some(s) {
                    self.start = s;
                }
                self.seite_gefolgt = Some(s);
            }
            None => self.seite_gefolgt = None,
        }
        self.lage.blaettern = [Rect::NOTHING; 2];
        if anzahl < n {
            let segs = [
                Segment { text: Some("\u{2039}".into()), aus: self.start == 0, min_b: Some(26.0), tipp: Some("Zurück blättern".into()), ..Default::default() },
                Segment { text: Some("\u{203a}".into()), aus: self.start >= max_start, min_b: Some(26.0), tipp: Some("Weiter blättern".into()), ..Default::default() },
            ];
            let b = malen::grp_breite(&pa, GrpArt::Klein, &segs);
            let (rs, _) = malen::grp(&mut kind, Id::unique("drummer-blaettern"), pos2(rect.max.x - 10.0 - b, kopf_y), GrpArt::Klein, &segs);
            self.lage.blaettern = [rs[0].rect, rs[1].rect];
            if rs[0].clicked() {
                self.start = self.start.saturating_sub(anzahl);
            }
            if rs[1].clicked() {
                self.start = (self.start + anzahl).min(max_start);
            }
        }
        let (takt_a, takt_e) = (self.start as u32 / je_takt as u32 + 1, (self.start + anzahl - 1) as u32 / je_takt as u32 + 1);
        let wo = if takte == 1 {
            "1 Takt".to_string()
        } else if anzahl == n {
            format!("Takt 1\u{2013}{takte}")
        } else if takt_a == takt_e {
            format!("Takt {takt_a} von {takte}")
        } else {
            format!("Takt {takt_a}\u{2013}{takt_e} von {takte}")
        };
        ueberschrift(&pa, pos2(x2 + 10.0, kopf_y), &format!("{wo}  \u{00b7}  geschrieben vom Drummer"));
        self.lage.takte = (takt_a, takt_e, takte);
        steps.ansicht.fenster = Some((self.start, anzahl));
        Rect::from_min_max(pos2(x2, oben), rect.max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use osynth_modell::Schleife;

    fn projekt() -> (Projekt, Auswahl) {
        let mut p = Projekt::neu("T", 128.0);
        p.spur_hinzufuegen("Drums", SpurArt::Midi);
        (p, Auswahl::default())
    }

    fn muster<'a>(p: &'a Projekt, clip: &str) -> &'a Muster {
        p.muster_von(b::clip(p, clip).unwrap()).unwrap()
    }

    fn bild(m: &Muster, ton: u8) -> Vec<u16> {
        m.zeile_fuer_ton(ton).map(|z| z.steps.iter().filter(|s| s.nr < m.steps()).map(|s| s.nr).collect()).unwrap_or_default()
    }

    /// Ein Stil auf eine Spur: Muster mit eingeschaltetem Drummer, Clip über acht Takte, die
    /// Zeilen auf den Tönen nach General MIDI, Techno mit Kick auf jeder Zählzeit.
    #[test]
    fn clip_anlegen_schreibt_das_muster() {
        let (mut p, mut a) = projekt();
        let clip = clip_anlegen(&mut p, &mut a, 0, 16.0, Stil::Techno, 7).unwrap();
        let c = b::clip(&p, &clip).unwrap().clone();
        assert_eq!((c.position, c.laenge), (16.0, 32.0));
        assert!(p.drummer_clip(&c));
        assert_eq!(a.clips, vec![clip.clone()]);
        let m = muster(&p, &clip);
        assert_eq!((m.schritt, m.steps(), m.swing), (Schrittweite::Sechzehntel, 128, 0.0));
        assert!(m.name.starts_with("Techno \u{00b7} "), "{}", m.name);
        assert_eq!(c.name, m.name);
        assert_eq!(c.schleife, Some(Schleife { laenge: 32.0, versatz: 0.0 }));
        let kick = bild(m, 36);
        // (der achte Takt endet mit einem Fill, dort darf die Kick anders fallen)
        for takt in 0..7u16 {
            for z in 0..4u16 {
                assert!(kick.contains(&(takt * 16 + z * 4)), "Techno: Kick auf jeder Zählzeit, Takt {} Zählzeit {}: {kick:?}", takt + 1, z + 1);
            }
        }
        // jede Zeile liegt auf dem Ton ihrer Rolle, in der Reihenfolge der Rollen, und keine ist leer
        let raenge: Vec<usize> = m.zeilen.iter().map(|z| crate::werkskit::rolle_fuer_ton(z.ton).expect("Rolle") as usize).collect();
        assert!(raenge.windows(2).all(|w| w[0] < w[1]), "{raenge:?}");
        assert!(m.zeilen.iter().all(|z| !z.steps.is_empty()));
        assert_eq!(clip_mit_marke(&p, &c).unwrap().name, format!("\u{25c6} {}", c.name));
        // Audiospur: kein Drummer-Clip
        p.spur_hinzufuegen("Audio", SpurArt::Audio);
        assert!(clip_anlegen(&mut p, &mut a, 1, 0.0, Stil::House, 1).is_err());
        assert_eq!(p.muster.len(), 1, "nichts halb angelegt");
    }

    /// Jede Bewegung schreibt neu und ist stetig: mehr „komplex“ nimmt keinen Schlag weg; eine
    /// ausgeschaltete Gruppe leert ihre Zeilen, die Zeilen bleiben stehen (Stumm bleibt).
    #[test]
    fn bewegung_schreibt_neu() {
        let (mut p, mut a) = projekt();
        let clip = clip_anlegen(&mut p, &mut a, 0, 0.0, Stil::House, 3).unwrap();
        let mid = muster(&p, &clip).id.clone();
        einstellen(&mut p, &mid, |e| e.komplex = 0.1).unwrap();
        let wenig: usize = muster(&p, &clip).zeilen.iter().map(|z| z.steps.len()).sum();
        let hat_wenig = bild(muster(&p, &clip), 42);
        einstellen(&mut p, &mid, |e| e.komplex = 0.9).unwrap();
        let viel: usize = muster(&p, &clip).zeilen.iter().map(|z| z.steps.len()).sum();
        assert!(viel > wenig, "komplexer: {viel} statt {wenig} Schläge");
        let hat_viel = bild(muster(&p, &clip), 42);
        assert!(hat_wenig.iter().all(|s| hat_viel.contains(s)), "mehr komplex nimmt keinen Schlag weg");
        // Hats stumm schalten, dann die Gruppe aus: Zeile leer, aber noch da und noch stumm
        let hat_id = muster(&p, &clip).zeile_fuer_ton(42).unwrap().id.clone();
        p.muster_mut(&mid).unwrap().zeile_mut(&hat_id).unwrap().stumm = true;
        einstellen(&mut p, &mid, |e| e.hats.an = false).unwrap();
        let m = muster(&p, &clip);
        assert!(bild(m, 42).is_empty() && bild(m, 46).is_empty());
        assert!(m.zeile(&hat_id).unwrap().stumm);
        assert!(!bild(m, 36).is_empty(), "die Kick bleibt");
        einstellen(&mut p, &mid, |e| e.hats.an = true).unwrap();
        assert_eq!(bild(muster(&p, &clip), 42), hat_viel);
        // gleiche Einstellungen: nichts ändert sich (kein Schritt im Verlauf)
        let vorher = p.clone();
        einstellen(&mut p, &mid, |e| e.komplex = 0.9).unwrap();
        assert_eq!(p, vorher);
    }

    /// „Neu würfeln“ ändert die Steps; wechselt dabei das Grundmuster, heißen Muster und Clip
    /// danach wie das neue. Ein Name von Hand bleibt.
    #[test]
    fn wuerfeln_und_namen() {
        let (mut p, mut a) = projekt();
        let clip = clip_anlegen(&mut p, &mut a, 0, 0.0, Stil::Techno, 1).unwrap();
        let mid = muster(&p, &clip).id.clone();
        let erst = muster(&p, &clip).clone();
        let mut namen = std::collections::BTreeSet::new();
        let mut bilder = std::collections::BTreeSet::new();
        for saat in 2..40u64 {
            wuerfeln(&mut p, &mid, saat).unwrap();
            let m = muster(&p, &clip);
            assert_eq!(m.name, muster_name(m.drummer_an().unwrap()), "Name folgt dem Grundmuster");
            assert_eq!(b::clip(&p, &clip).unwrap().name, m.name, "der Clip heißt wie sein Muster");
            namen.insert(m.name.clone());
            bilder.insert(format!("{:?}", m.zeilen.iter().map(|z| (z.ton, z.steps.clone())).collect::<Vec<_>>()));
        }
        assert!(namen.len() >= 3, "Würfeln wechselt das Grundmuster: {namen:?}");
        assert!(bilder.len() >= 20, "Würfeln ändert die Steps: {} verschiedene", bilder.len());
        assert_ne!(muster(&p, &clip).zeilen, erst.zeilen);
        // zweiter Clip desselben Stils: eigener Name
        let zweiter = clip_anlegen(&mut p, &mut a, 0, 64.0, Stil::Techno, 39).unwrap();
        assert_eq!(muster(&p, &zweiter).name, format!("{} 2", muster(&p, &clip).name));
        // von Hand benannt: bleibt beim Würfeln und beim Stilwechsel
        steps::muster_umbenennen(&mut p, &mid, "Aufbau");
        wuerfeln(&mut p, &mid, 1234).unwrap();
        stil_setzen(&mut p, &mid, Stil::House).unwrap();
        let m = muster(&p, &clip);
        assert_eq!(m.name, "Aufbau");
        assert_eq!(m.drummer_an().unwrap().stil, Stil::House);
        assert_eq!(m.swing, (Stil::House.swing() as f64 * 1000.0).round() / 1000.0, "Stilwechsel übernimmt den Swing des Stils");
    }

    /// Die Länge folgt dem Clip: länger ziehen hängt Takte an, die vorhandenen bleiben Step für
    /// Step; kürzer endet früher; wieder länger ist wie vorher. Passt die Länge, passiert nichts.
    #[test]
    fn laenge_folgt_dem_clip() {
        let (mut p, mut a) = projekt();
        let clip = clip_anlegen(&mut p, &mut a, 0, 0.0, Stil::House, 11).unwrap();
        let mid = muster(&p, &clip).id.clone();
        einstellen(&mut p, &mid, |e| e.fills = e.fills.mit_regler(1.0)).unwrap();
        let acht = muster(&p, &clip).clone();
        let vorher = p.clone();
        laengen_abgleichen(&mut p);
        assert_eq!(p, vorher, "Länge passt: nichts wird neu geschrieben");
        // auf vier Takte kürzen
        b::clip_mut(&mut p, &clip).unwrap().laenge = 16.0;
        laengen_abgleichen(&mut p);
        p.muster_clips_abgleichen();
        let m = muster(&p, &clip);
        assert_eq!(m.steps(), 64);
        assert_eq!(b::clip(&p, &clip).unwrap().schleife, Some(Schleife { laenge: 16.0, versatz: 0.0 }));
        for ton in [36u8, 39, 42] {
            let alt: Vec<u16> = bild(&acht, ton).into_iter().filter(|s| *s < 64).collect();
            assert_eq!(bild(m, ton), alt, "die ersten vier Takte bleiben (Ton {ton})");
        }
        // die vorhandenen Takte von Hand verändern (als hätte eine spätere Fassung des Stils
        // anders geschrieben): Verlängern rührt sie nicht an
        let kick = p.muster(&mid).unwrap().zeile_fuer_ton(36).unwrap().id.clone();
        p.muster_mut(&mid).unwrap().zeile_mut(&kick).unwrap().setzen(1, Some(99));
        b::clip_mut(&mut p, &clip).unwrap().laenge = 48.0;
        laengen_abgleichen(&mut p);
        let m = muster(&p, &clip);
        assert_eq!(m.steps(), 192, "zwölf Takte");
        assert_eq!(m.zeile(&kick).unwrap().anschlag(1), Some(99), "vorhandene Takte bleiben beim Verlängern");
        for ton in [36u8, 39, 42] {
            let alt: Vec<u16> = bild(&acht, ton);
            let neu: Vec<u16> = bild(m, ton).into_iter().filter(|s| (64..128).contains(s)).collect();
            assert_eq!(neu, alt.into_iter().filter(|s| *s >= 64).collect::<Vec<_>>(), "Takte 5 bis 8 wie vorher (Ton {ton})");
        }
        // über die Grenze des Step-Sequencers hinaus: 16 Takte, der Clip wiederholt
        b::clip_mut(&mut p, &clip).unwrap().laenge = 40.0 * 4.0;
        laengen_abgleichen(&mut p);
        assert_eq!(muster(&p, &clip).steps(), MAX_STEPS);
        // Trap schreibt in 1/32: acht Takte sind die Grenze
        stil_setzen(&mut p, &mid, Stil::Trap).unwrap();
        let m = muster(&p, &clip);
        assert_eq!((m.schritt, m.steps(), m.swing), (Schrittweite::Zweiunddreissigstel, 256, 0.0));
    }

    /// „Von Hand weiter“: Steps bleiben, leere Zeilen fallen weg, die Einstellungen ruhen;
    /// Einschalten bringt denselben Drummer zurück.
    #[test]
    fn von_hand_weiter_und_zurueck() {
        let (mut p, mut a) = projekt();
        let clip = clip_anlegen(&mut p, &mut a, 0, 0.0, Stil::UkGarage, 5).unwrap();
        let mid = muster(&p, &clip).id.clone();
        einstellen(&mut p, &mid, |e| e.percussion.an = false).unwrap();
        let geschrieben = muster(&p, &clip).clone();
        abschalten(&mut p, &mid);
        let m = muster(&p, &clip);
        assert!(m.drummer_an().is_none() && m.drummer.is_some());
        assert!(!p.drummer_clip(b::clip(&p, &clip).unwrap()));
        assert!(clip_mit_marke(&p, b::clip(&p, &clip).unwrap()).is_none(), "ohne Drummer keine Marke");
        assert!(m.zeilen.iter().all(|z| !z.steps.is_empty()), "leere Zeilen fallen weg");
        for z in &m.zeilen {
            assert_eq!(Some(z), geschrieben.zeile(&z.id), "die geschriebenen Steps bleiben");
        }
        assert_eq!(m.noten(), geschrieben.noten(), "es klingt wie vorher");
        // von Hand ändern; der Drummer schreibt nichts mehr, auch nicht beim Verlängern
        let kick = m.zeile_fuer_ton(36).unwrap().id.clone();
        p.muster_mut(&mid).unwrap().zeile_mut(&kick).unwrap().setzen(3, Some(64));
        b::clip_mut(&mut p, &clip).unwrap().laenge = 64.0;
        let vorher = p.clone();
        laengen_abgleichen(&mut p);
        einstellen(&mut p, &mid, |e| e.komplex = 1.0).unwrap();
        wuerfeln(&mut p, &mid, 99).unwrap();
        assert_eq!(p, vorher);
        // wieder einschalten: dieselben Einstellungen, die Steps kommen vom Drummer
        einschalten(&mut p, &mid, Stil::House, 1).unwrap();
        let m = muster(&p, &clip);
        assert_eq!(m.drummer_an().unwrap().stil, Stil::UkGarage);
        assert_eq!(m.zeile(&kick).unwrap().anschlag(3), geschrieben.zeile(&kick).unwrap().anschlag(3));
        assert_eq!(m.steps(), 256, "und die Länge folgt wieder dem Clip");
    }

    /// Eine Taktart, die der Drummer nicht spielt: Klartext, nichts wird angelegt.
    #[test]
    fn taktart_ohne_drummer() {
        let (mut p, mut a) = projekt();
        p.taktart = osynth_modell::Taktart { zaehler: 6, nenner: 8 };
        let e = clip_anlegen(&mut p, &mut a, 0, 0.0, Stil::House, 1).unwrap_err();
        assert!(e.contains("6/8"), "{e}");
        assert!(p.muster.is_empty() && p.spuren[0].clips.is_empty());
        // 3/4 geht: zwölf Steps je Takt
        p.taktart = osynth_modell::Taktart { zaehler: 3, nenner: 4 };
        let clip = clip_anlegen(&mut p, &mut a, 0, 0.0, Stil::House, 1).unwrap();
        assert_eq!(muster(&p, &clip).steps(), 96);
        assert_eq!(b::clip(&p, &clip).unwrap().laenge, 24.0);
    }

    /// Ein neuer Clip endet vor dem nächsten Clip der Spur.
    #[test]
    fn neuer_clip_nimmt_den_freien_platz() {
        let (mut p, mut a) = projekt();
        let erster = clip_anlegen(&mut p, &mut a, 0, 16.0, Stil::House, 1).unwrap();
        let davor = clip_anlegen(&mut p, &mut a, 0, 4.0, Stil::Techno, 2).unwrap();
        assert_eq!(b::clip(&p, &davor).unwrap().laenge, 12.0, "drei Takte bis zum nächsten Clip");
        assert_eq!(muster(&p, &davor).steps(), 48);
        assert_eq!(b::clip(&p, &erster).unwrap().laenge, 32.0);
    }

    #[test]
    fn saat_ist_jedes_mal_neu() {
        let s: std::collections::BTreeSet<u64> = (0..200).map(|_| neue_saat()).collect();
        assert_eq!(s.len(), 200);
        assert!(s.iter().all(|x| *x < 1 << 53));
    }
}
