//! Oberfläche der Multiband-Dynamik (OSY-61).
//!
//! Zwei Orte:
//! * [`fenster`]: das große Fenster im Aussehen des Vorbilds Pro-MB (bewusste Ausnahme vom
//!   Designsystem, siehe `AGENTS.md` und [`super::vorbild`]). Maße, Farben und Verhalten:
//!   `docs/geraete-recherche/aussehen-multiband.md`.
//! * [`kurz`]: Bänder und Pegelminderung in klein in der Geräte-Kette (Designsystem von OSYNTH).
//!
//! ## Aufteilung
//! * dieses Modul: Maße, Farbwelt ([`PAL`]), Zustand der Bedienung, Zugriff auf das Modell durch
//!   die Automation-Naht ([`super::zeigen`], [`super::bedient`]), Handlungen an den Bändern.
//! * [`logik`]: Lage der Bänder (schieben, stauchen, einrasten, teilen, lösen), ohne egui.
//! * [`anzeige`]: das Display (Hintergrund, Raster, Skalen, Bandstreifen, Kurven, Punkte,
//!   Knöpfe im Streifen, alle Gesten).
//! * [`feld`]: das schwebende Band-Bedienfeld mit Expertenteil und der Linie des freien
//!   Erkennungsbereichs.
//! * [`leisten`]: Kopfleiste, Fußleiste, Analyzer- und Ausgangsfeld, Pegelanzeige.
//! * [`analyzer`]: Spektren vor und nach der Bearbeitung und der Sidechain.
//! * [`teile`]: Bausteine, die es in [`super::vorbild`] noch nicht gibt (zweiteiliger Schalter,
//!   Schieber ohne Griff, Pegelring, Doppelregler).
//! * [`klein`]: Kurzfassung.
//!
//! ## Bedienung im Display (Vorbild: Handbuch „Display and workflow“)
//! * Klick ins leere Display legt das erste Band an; sind schon Bänder da, wählt er ab und der
//!   Doppelklick legt an. Über einer freien Stelle oder einem Band erscheint oben ein `+`: Es
//!   legt in der Lücke ein Band an bzw. teilt das Band an der Maus. Ziehen an der gelben Kurve
//!   legt ein Band an und zieht es gleich.
//! * Punkt ziehen: waagerecht die Lage des ganzen Bands, senkrecht sein Pegel, für alle
//!   gewählten Bänder gemeinsam. Zunächst nur in einer Richtung; Alt gibt beide frei. Umschalt
//!   stellt fein. Andere Bänder werden erst gestaucht, dann mitgeschoben. Kommt ein Band einem
//!   anderen oder dem Rand nahe, rastet es ein.
//! * Mausrad oder Strg + senkrecht ziehen: Breite des Bands.
//! * Grenzen an den gestrichelten Linien ziehen; an einer gemeinsamen Grenze erscheinen oben
//!   „Teilen“ (neues Band dazwischen) und „Lösen“ (kleine Lücke).
//! * Im überfahrenen Band: S und M (Klick schaltet, gedrückt halten wirkt nur so lange,
//!   Strg-Klick ausschließlich), die Flankenknöpfe an beiden Grenzen (ziehen stellt stufenlos,
//!   Umschalt fein; Klick öffnet die üblichen Stufen; Mausrad geht zur nächsten Stufe), die
//!   Bereichslinie (ziehen). Im Modus „Minimal“ zeigen Knopf und Kurve die Flanke, die
//!   wirklich gerechnet wird (Stufen von 12 dB/Okt).
//! * Klick wählt, Strg-Klick nimmt dazu oder heraus, Umschalt-Klick wählt die Reihe, ein Rahmen
//!   auf dem Hintergrund wählt die Bänder darin. Entf löscht die Auswahl.
//! * Doppelklick auf Punkt, Grenze, Flankenknopf oder Bereichslinie: Wert eintippen (am Punkt
//!   erst der Pegel, mit Tab die Mittenfrequenz).
//! * Rechtsklick auf ein Band: Art, Solo, Stumm, an/aus, Flanken, teilen, löschen.
//! * Die Frequenzachse unten: senkrecht ziehen zoomt, waagerecht verschiebt, Doppelklick stellt
//!   zurück.
use super::Umfeld;
use super::kurve::Achsen;
use super::vorbild::{Palette, hex};
use crate::malen;
use crate::widgets::Spitzenhaltung;
use eframe::egui::{self, Color32, Id, Rect, Response, Sense, Ui, Vec2, pos2, vec2};
use logik::Lage;
use osynth_geraete::multiband::filter::Kante;
use osynth_modell::{EigenGeraet, MB_BAENDER, MbArt, MbBand, MbEinstellung, MbModus, multiband_param as mp};

pub mod analyzer;
pub mod anzeige;
mod feld;
mod klein;
mod leisten;
pub mod logik;
pub mod teile;

pub use klein::kurz;

/// Breite der Kurzfassung in der Geräte-Kette (OSY-118: Bänder + direkte Bedienung)
pub const KURZ_BREITE: f32 = 468.0;
/// Größe des großen Fensters beim ersten Öffnen: die mittlere Größe des Vorbilds (1,54 : 1)
pub const GRUNDGROESSE: egui::Vec2 = vec2(900.0, 584.0);
/// Kleinste Größe: Das Bedienfeld mit Expertenteil passt noch hinein.
pub const MINDESTGROESSE: egui::Vec2 = vec2(640.0, 420.0);

/// Höhe von Kopf- und Fußleiste und Breite der Pegelanzeige (Punkte, fest)
pub const KOPF_H: f32 = 33.0;
pub const FUSS_H: f32 = 25.0;
pub const METER_B: f32 = 27.0;
/// Frequenz am linken und am rechten Rand des Displays: 279 Punkte je Dekade bei 900 Punkten
/// Fensterbreite, 100 Hz bei x 162,5 (gemessen am Vorbild).
pub const ACHSE_F_MIN: f64 = 26.156;
pub const ACHSE_F_MAX: f64 = 35_203.0;
/// Abstand von +Bereich zur Oberkante und der grauen −100 dB zur Unterkante des Displays
const RAND_OBEN: f32 = 17.0;
const RAND_UNTEN: f32 = 29.0;
/// Anteil des Kurvenfelds, den die gelbe Skala belegt (darunter Analyzer und Bedienfeld)
const BEREICH_ANTEIL: f32 = 0.6;
/// Fangweite beim Einrasten in Punkten
pub const FANG_PX: f32 = 7.0;

/// Anzeigebereiche der Kurven in dB
pub const BEREICHE: [f64; 4] = osynth_modell::MB_ANZEIGEBEREICHE;
pub(crate) const BEREICH_NAMEN: [&str; 4] = ["±3 dB", "±6 dB", "±12 dB", "±30 dB"];

/// Farbwelt des Fensters (OSYNTH A-Linie): tiefschwarzes OLED-Plotfeld (#090A0D),
/// gefrästes Aluminium (#16181D), Signal-Orange (#FF5A1F) und Warmweiß (#F3F0E6).
pub const PAL: Palette = Palette {
    grund: [hex(0x090a0d), hex(0x0c0e13), hex(0x090a0d)],
    grund_mitte: Color32::TRANSPARENT,
    raster: Color32::from_rgba_premultiplied(24, 26, 32, 24),
    leiste: hex(0x16181d),
    leiste_kante: hex(0x2a2e38),
    lasche: hex(0x1d2027),
    lasche_rand: hex(0x2f3440),
    feld: hex(0x181b22),
    tafel: [hex(0x1f222a), hex(0x171920)],
    tafel_kante: hex(0x323744),
    tafel_deck: 0.98,
    klappe: hex(0x1a1d24),
    knopf: hex(0x242832),
    knopf_hell: hex(0x313644),
    knopf_klein: hex(0x222630),
    schalter: [hex(0x353a48), hex(0x262a34)],
    schaltfeld_aus: hex(0x4c5262),
    kappe: [hex(0x2e333e), hex(0x22262e)],
    kappe_rand: hex(0x484f5f),
    bahn: hex(0x121419),
    bahn_rand: hex(0x2a2e38),
    kuppe: [hex(0x353b47), hex(0x232730)],
    keil: hex(0xf3f0e6),
    keil_strich: hex(0x16181d),
    ring: hex(0x20242d),
    ring_strich: hex(0x464d5c),
    text: hex(0xe2e5ec),
    text_hell: hex(0xf3f0e6),
    text_matt: hex(0x9ca2b0),
    text_schwach: hex(0x7d8392),
    text_aus: hex(0x4d5260),
    skala: hex(0x888e9c),
    mikro: hex(0x707684),
    zeichen: hex(0xc7ccd6),
    akzent: hex(0xff5a1f),
    rot: hex(0xc62d26),
    rot_hell: hex(0xff3b30),
    blau: hex(0x4c82f7),
    orange: hex(0xff5a1f),
    kennfarbe: hex(0xff5a1f),
    meter: [hex(0x178f63), hex(0x1bb37d), hex(0xd99b26)],
    meter_spitze: hex(0xf3f0e6),
    schacht: hex(0x0b0c0e),
    schacht_kante: hex(0x22252b),
    segment_aus: hex(0x1b1d21),
    wertfeld: hex(0xf3f0e6),
    wertfeld_text: hex(0x121418),
    schild: [hex(0xff5a1f), hex(0xd94b16)],
    schild_text: hex(0xffffff),
};

/// Summenkurve (Warmweiß) und Skala (Ocker)
pub const KURVE: Color32 = hex(0xf3f0e6);
pub const SKALA_GELB: Color32 = hex(0xd99b26);
/// Bandfarben nach Platz (Punktmitte): Magenta, Blau, Hellgrün, Violett, Rot, Türkis.
const BANDFARBEN: [Color32; MB_BAENDER] = [hex(0xff39fe), hex(0x67a5fd), hex(0x95f76b), hex(0xa070ff), hex(0xef4e60), hex(0x41eefb)];
/// Kräftige Farbe der Bandkurven nach Platz
const KURVENFARBEN: [Color32; MB_BAENDER] = [hex(0xba28be), hex(0x2682e5), hex(0x3ed110), hex(0x8a44e2), hex(0xd8384c), hex(0x1fc3d4)];
/// Kante am Pfeil des Bedienfelds, wenn mehrere Bänder gewählt sind
pub(crate) const MEHRERE: Color32 = hex(0xf7cd01);

/// Farbe eines Bands im großen Fenster (Punkt, Streifen).
pub fn bandfarbe(platz: u8) -> Color32 {
    BANDFARBEN[platz as usize % MB_BAENDER]
}

/// Farbe der Kurven eines Bands.
pub fn kurvenfarbe(platz: u8) -> Color32 {
    KURVENFARBEN[platz as usize % MB_BAENDER]
}

/// Fläche des Displays im Fenster-Inhalt `gesamt`: zwischen Kopf- und Fußleiste, links der
/// Pegelanzeige.
pub fn display_flaeche(gesamt: Rect) -> Rect {
    Rect::from_min_max(pos2(gesamt.left(), gesamt.top() + KOPF_H), pos2(gesamt.right() - METER_B, gesamt.bottom() - FUSS_H))
}

/// Achsen des Displays in `rect` ([`display_flaeche`]); auch für Bedientests: Wo liegt welche
/// Frequenz, welcher Pegel? `zoom`: gezoomter Ausschnitt der Frequenzachse.
pub fn achsen_gross(rect: Rect, bereich_db: f64, zoom: Option<(f64, f64)>) -> Achsen {
    let feld = (rect.height() - RAND_OBEN - RAND_UNTEN).max(40.0);
    let (f0, f1) = zoom.unwrap_or((ACHSE_F_MIN, ACHSE_F_MAX));
    Achsen::neu(rect, f0, f1, bereich_db, RAND_OBEN, rect.height() - RAND_OBEN - feld * BEREICH_ANTEIL)
}

// ---------------------------------------------------------------------------
// Zustand der Bedienung (nicht im Projekt)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ZiehArt {
    /// Punkt: Lage und Pegel der gewählten Bänder
    Punkt,
    /// eine Bandgrenze
    Grenze { obere: bool },
    /// Bereichslinie
    Bereich,
    /// Flankenknopf
    Flanke { obere: bool },
    /// Griffe und Mittelstück des freien Erkennungsbereichs
    ScVon,
    ScBis,
    ScBeide,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Zieh {
    pub platz: u8,
    pub art: ZiehArt,
    /// Weg der Maus seit Beginn in Punkten (mit Umschalt langsamer als die Maus)
    pub weg: Vec2,
    /// daraus: Versatz in Oktaven und in dB (unabhängig davon, ob Zoom oder Anzeigebereich
    /// während des Ziehens wechseln)
    pub d_okt: f64,
    pub d_db: f64,
    /// Lage aller Bänder beim Beginn: Jeder Schritt rechnet von hier
    pub anfang: Vec<Lage>,
    /// (Platz, Pegel, Bereich) der gewählten Bänder beim Beginn
    pub werte: Vec<(u8, f64, f64)>,
    /// gewählte Richtung: `Some(true)` = waagerecht; `None` = noch offen (oder mit Alt: beide)
    pub waagerecht: Option<bool>,
    /// Strg beim Beginn: senkrecht ändert die Breite
    pub breite: bool,
    /// Wert beim Beginn (Flanke; Grenzen des Erkennungsbereichs in Oktaven)
    pub start: (f64, f64),
}

/// Ein Schalter, der nur gilt, solange die Maustaste gehalten wird.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Gehalten {
    pub param: u32,
    /// Wert vor dem Drücken
    pub vorher: f64,
    pub seit: f64,
}

#[derive(Clone)]
pub(crate) struct Zustand {
    /// gewählte Bänder (Plätze); das zuletzt gewählte steht am Ende
    pub gewaehlt: Vec<u8>,
    pub zieh: Option<Zieh>,
    /// Auswahlrahmen: Anfang und jetzige Ecke
    pub rahmen: Option<(egui::Pos2, egui::Pos2)>,
    /// eben angelegt (Platz, Zeit): Der zweite Klick eines Doppelklicks tippt nicht
    pub neu: Option<(u8, f64)>,
    /// Analyzer eingefroren (hält das Maximum)
    pub eingefroren: bool,
    pub gehalten: Option<Gehalten>,
    /// der andere Zustand des A/B-Vergleichs und ob gerade B zu hören ist
    pub ab: Option<MbEinstellung>,
    pub ab_b: bool,
    pub pegel_db: [f32; 2],
    pub halt: [Spitzenhaltung; 2],
    pub max_db: f32,
    pub pegel_bild: u64,
    /// geglätteter Pegel am Detektor je Platz (Ring am Schwellen-Regler)
    pub detektor_db: [f32; MB_BAENDER],
}

impl Default for Zustand {
    fn default() -> Self {
        Zustand {
            gewaehlt: Vec::new(),
            zieh: None,
            rahmen: None,
            neu: None,
            eingefroren: false,
            gehalten: None,
            ab: None,
            ab_b: false,
            pegel_db: [-144.0; 2],
            halt: Default::default(),
            max_db: -144.0,
            pegel_bild: u64::MAX,
            detektor_db: [-144.0; MB_BAENDER],
        }
    }
}

fn zustand_id_von(plugin_id: &str) -> Id {
    Id::unique(("osynth-mb-zustand", plugin_id))
}

fn zustand_von(ctx: &egui::Context, plugin_id: &str) -> Zustand {
    ctx.data(|d| d.get_temp(zustand_id_von(plugin_id))).unwrap_or_default()
}

pub(crate) fn zustand(ctx: &egui::Context, u: &Umfeld) -> Zustand {
    zustand_von(ctx, u.plugin_id)
}

pub(crate) fn zustand_setzen(ctx: &egui::Context, u: &Umfeld, z: Zustand) {
    ctx.data_mut(|d| d.insert_temp(zustand_id_von(u.plugin_id), z));
}

fn zustand_aendern(ctx: &egui::Context, plugin_id: &str, f: impl FnOnce(&mut Zustand)) {
    let mut z = zustand_von(ctx, plugin_id);
    f(&mut z);
    ctx.data_mut(|d| d.insert_temp(zustand_id_von(plugin_id), z));
}

/// Alle gewählten Bänder (Plätze), das zuletzt gewählte am Ende. Für Tests und Bilder.
pub fn auswahl(ctx: &egui::Context, plugin_id: &str) -> Vec<u8> {
    zustand_von(ctx, plugin_id).gewaehlt
}

/// Bänder auswählen (Bilder; in der Oberfläche wählt ein Klick ins Band).
pub fn auswahl_setzen(ctx: &egui::Context, plugin_id: &str, plaetze: &[u8]) {
    zustand_aendern(ctx, plugin_id, |z| z.gewaehlt = plaetze.to_vec());
}

/// Ein Band auswählen (Bilder, Tests).
pub fn band_waehlen(ctx: &egui::Context, plugin_id: &str, platz: u8) {
    auswahl_setzen(ctx, plugin_id, &[platz]);
}

/// IDs der beiden Aufklappfelder über der Fußleiste ([`super::vorbild::klappe_setzen`]).
pub fn analyzer_feld_id(plugin_id: &str) -> Id {
    Id::unique(("osynth-mb-klappe-analyzer", plugin_id))
}
pub fn ausgang_feld_id(plugin_id: &str) -> Id {
    Id::unique(("osynth-mb-klappe-ausgang", plugin_id))
}

// ---------------------------------------------------------------------------
// Modell lesen und ändern (durch die Automation-Naht)
// ---------------------------------------------------------------------------

/// Parameter im Modell setzen (begrenzt, Stufen gerundet, wie `EigenGeraet::setzen`).
pub(crate) fn setzen(m: &mut MbEinstellung, id: u32, wert: f64) {
    let mut g = EigenGeraet::Multiband(std::mem::take(m));
    g.setzen(id, wert);
    if let EigenGeraet::Multiband(neu) = g {
        *m = neu;
    }
}

pub(crate) fn lesen(m: &MbEinstellung, id: u32) -> f64 {
    EigenGeraet::Multiband(m.clone()).wert(id).unwrap_or(0.0)
}

/// Wert eines Parameters, wie er gezeigt wird (Naht `eigen::zeigen`).
fn gezeigter_wert(ctx: &egui::Context, u: &Umfeld, id: u32, modell: f64) -> f64 {
    let Some(b) = mp::bereich(id) else { return modell };
    let n = b.normiert(modell);
    let g = super::zeigen(ctx, u.plugin_id, id, n);
    if g == n { modell } else { b.wert(g) }
}

/// Die Einstellungen, wie das Display sie zeichnet: Werte aus `eigen::zeigen`.
pub(crate) fn gezeigt(ctx: &egui::Context, u: &Umfeld, m: &MbEinstellung) -> MbEinstellung {
    use mp::*;
    let mut g = m.clone();
    g.mix = gezeigter_wert(ctx, u, MIX, m.mix);
    for b in &mut g.baender {
        let p = b.platz;
        if usize::from(p) >= MB_BAENDER {
            continue;
        }
        b.von_hz = gezeigter_wert(ctx, u, band(p, VON), b.von_hz);
        b.bis_hz = gezeigter_wert(ctx, u, band(p, BIS), b.bis_hz);
        b.pegel_db = gezeigter_wert(ctx, u, band(p, PEGEL), b.pegel_db);
        b.bereich_db = gezeigter_wert(ctx, u, band(p, BEREICH), b.bereich_db);
    }
    g
}

/// Ein Bedienelement hat einen Parameter bewegt: der Automation melden und ins Modell schreiben.
pub(crate) fn aendern(ctx: &egui::Context, m: &mut MbEinstellung, u: &Umfeld, resp: &Response, id: u32, wert: f64) {
    let Some(b) = mp::bereich(id) else { return };
    let alt = lesen(m, id);
    let neu = b.begrenzen(wert);
    if neu == alt {
        return;
    }
    let gezeigt = super::zeigen(ctx, u.plugin_id, id, b.normiert(alt));
    super::bedient(ctx, resp, u.plugin_id, id, gezeigt, b.normiert(neu));
    setzen(m, id, neu);
}

/// `f` darf die Einstellungen ersetzen (Preset laden, A/B wechseln, Werkseinstellung); die
/// Ansicht des Fensters (Anzeigebereich, Expertenteil, Zoom, Analyzer) bleibt dabei, wie sie ist.
pub(crate) fn ansicht_behalten(pl: &mut osynth_modell::Plugin, f: impl FnOnce(&mut osynth_modell::Plugin)) {
    let vorher = match &pl.eigen {
        Some(EigenGeraet::Multiband(m)) => Some((m.ansicht, m.analyzer)),
        _ => None,
    };
    f(pl);
    if let (Some((ansicht, analyzer)), Some(EigenGeraet::Multiband(m))) = (vorher, &mut pl.eigen) {
        (m.ansicht, m.analyzer) = (ansicht, analyzer);
    }
}

pub(crate) fn zehntel(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

pub(crate) fn hundertstel(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// Neue Lage der Bänder ins Modell schreiben: nur die Grenzen, die sich geändert haben.
pub(crate) fn lagen_schreiben(ctx: &egui::Context, m: &mut MbEinstellung, u: &Umfeld, resp: &Response, neu: &[Lage]) {
    let jetzt = logik::lagen(m);
    for n in neu {
        let alt = jetzt.iter().find(|x| x.platz == n.platz);
        if alt.is_none_or(|a| (a.von - n.von).abs() > 1.0e-7) {
            aendern(ctx, m, u, resp, mp::band(n.platz, mp::VON), logik::hz(n.von));
        }
        if alt.is_none_or(|a| (a.bis - n.bis).abs() > 1.0e-7) {
            aendern(ctx, m, u, resp, mp::band(n.platz, mp::BIS), logik::hz(n.bis));
        }
    }
}

/// Einstellungen eines Bands auf ein anderes übertragen: alles außer Platz und Grenzen.
pub(crate) fn vorlage_anwenden(ziel: &mut MbBand, v: &MbBand) {
    let (platz, von, bis) = (ziel.platz, ziel.von_hz, ziel.bis_hz);
    *ziel = MbBand { platz, von_hz: von, bis_hz: bis, ..v.clone() };
}

/// Neues Band mit den Grenzen `von`…`bis` (Oktaven) anlegen. Gibt es die Band-Vorlage
/// „Standard“ (`presets::BAND_STANDARD`), beginnt es mit deren Einstellungen, sonst mit der
/// Werkseinstellung. Liefert den Platz.
pub(crate) fn band_anlegen(m: &mut MbEinstellung, von: f64, bis: f64) -> Option<u8> {
    let platz = m.band_anlegen(logik::hz(von), logik::hz(bis))?;
    if let (Ok(v), Some(b)) = (crate::presets::band_laden(crate::presets::BAND_STANDARD), m.band_mut(platz)) {
        vorlage_anwenden(b, &v);
        // eine Vorlage soll kein neues Band stumm, solo oder abgehört anlegen
        (b.an, b.solo, b.stumm, b.abhoeren) = (true, false, false, false);
    }
    Some(platz)
}

/// Balance zwischen Mitte und Seite, die zum Pegel `pegel_db` eines Bands gehört, das nur die
/// Mitte oder nur die Seite bearbeitet (Kopplung über 100 %): Der andere Anteil bekommt den
/// Pegel nur anteilig, so wie er auch die Regelung nur anteilig bekommt; bei 200 % bleibt er
/// unverändert. Wie Alt am OUTPUT-Regler des Vorbilds. Die Balance kann nur absenken, deshalb
/// wirkt das bei positivem Pegel; bei negativem bleibt sie in der Mitte.
pub fn balance_gekoppelt(pegel_db: f64, kopplung: f64, kanal: osynth_modell::MbKanal) -> f64 {
    let p = (kopplung - 1.0).clamp(0.0, 1.0);
    let lin = 10f64.powf(pegel_db / 20.0);
    // Faktor des anderen Anteils gegenüber dem vollen Pegel
    let f = (((1.0 - p) * lin + p) / lin).clamp(0.0, 1.0);
    let b = 1.0 - f;
    if kanal == osynth_modell::MbKanal::Seite { b } else { -b }
}

/// Neues Band an der Frequenz `f`: in einer Lücke mit Standardbreite, in einem Band durch
/// Teilen an dieser Stelle (`teilen`). Liefert den Platz des neuen Bands.
pub(crate) fn band_anlegen_bei(ctx: &egui::Context, m: &mut MbEinstellung, u: &Umfeld, resp: &Response, f: f64, teilen: bool) -> Option<u8> {
    m.freier_platz()?;
    let l = logik::lagen(m);
    let x = f.clamp(mp::FREQ_MIN, mp::FREQ_MAX).log2();
    if let Some((von, bis)) = logik::luecke_bei(&l, x, logik::STANDARD_OKT) {
        return band_anlegen(m, von, bis);
    }
    if !teilen {
        return None;
    }
    let i = l.iter().position(|b| x >= b.von && x <= b.bis)?;
    let (neu, (von, bis)) = logik::teilen_in(&l, i, x)?;
    let vorlage = m.band(l[i].platz)?.clone();
    lagen_schreiben(ctx, m, u, resp, &neu);
    let platz = band_anlegen(m, von, bis)?;
    // das neue Band übernimmt die Flanke der Grenze, die es vom alten erbt
    m.band_mut(platz)?.flanke_oben = vorlage.flanke_oben;
    Some(platz)
}

/// Kann an der Frequenz `f` ein Band entstehen ([`band_anlegen_bei`])?
pub(crate) fn anlegbar(m: &MbEinstellung, f: f64) -> bool {
    if m.freier_platz().is_none() {
        return false;
    }
    let l = logik::lagen(m);
    let x = f.clamp(mp::FREQ_MIN, mp::FREQ_MAX).log2();
    logik::luecke_bei(&l, x, logik::STANDARD_OKT).is_some() || l.iter().position(|b| x >= b.von && x <= b.bis).is_some_and(|i| logik::teilen_in(&l, i, x).is_some())
}

/// „Teilen“ an der gemeinsamen Grenze über dem Band `platz`: neues Band zwischen den beiden.
pub(crate) fn zwischen_teilen(ctx: &egui::Context, m: &mut MbEinstellung, u: &Umfeld, resp: &Response, platz: u8) -> Option<u8> {
    m.freier_platz()?;
    let l = logik::lagen(m);
    let i = l.iter().position(|b| b.platz == platz)?;
    let (neu, (von, bis)) = logik::teilen_zwischen(&l, i)?;
    lagen_schreiben(ctx, m, u, resp, &neu);
    band_anlegen(m, von, bis)
}

/// „Lösen“ an der gemeinsamen Grenze über dem Band `platz`.
pub(crate) fn grenze_loesen(ctx: &egui::Context, m: &mut MbEinstellung, u: &Umfeld, resp: &Response, platz: u8) -> bool {
    let l = logik::lagen(m);
    let Some(neu) = l.iter().position(|b| b.platz == platz).and_then(|i| logik::loesen(&l, i)) else { return false };
    lagen_schreiben(ctx, m, u, resp, &neu);
    true
}

/// Einem Band, das beim Ordnen keinen Platz bekommen hat ([`logik::ohne_platz`]), an seiner
/// Stelle Platz schaffen: Das Band darunter endet dort, Bänder darüber weichen. Liefert, ob es
/// danach einen Platz hat.
pub(crate) fn platz_schaffen(ctx: &egui::Context, m: &mut MbEinstellung, u: &Umfeld, resp: &Response, platz: u8) -> bool {
    let l = logik::lagen(m);
    let Some(o) = logik::ohne_platz(m).into_iter().find(|x| x.platz == platz) else { return false };
    let Some(neu) = logik::einfuegen(&l, o) else { return false };
    lagen_schreiben(ctx, m, u, resp, &neu);
    logik::lagen(m).iter().any(|x| x.platz == platz)
}

/// Flanke einer Grenze des Bands `platz` setzen. An einer gemeinsamen Grenze gilt im Rechenkern
/// die Flanke des unteren Bands; der Nachbar bekommt denselben Wert, damit nach dem Lösen
/// nichts springt.
pub(crate) fn flanke_setzen(ctx: &egui::Context, m: &mut MbEinstellung, u: &Umfeld, resp: &Response, platz: u8, obere: bool, db_okt: f64) {
    let l = logik::lagen(m);
    let Some(i) = l.iter().position(|b| b.platz == platz) else { return };
    let w = db_okt.clamp(mp::FLANKE_MIN, mp::FLANKE_MAX);
    aendern(ctx, m, u, resp, mp::band(platz, if obere { mp::FLANKE_OBEN } else { mp::FLANKE_UNTEN }), w);
    if obere && logik::geteilt(&l, i) {
        aendern(ctx, m, u, resp, mp::band(l[i + 1].platz, mp::FLANKE_UNTEN), w);
    } else if !obere && i > 0 && logik::geteilt(&l, i - 1) {
        aendern(ctx, m, u, resp, mp::band(l[i - 1].platz, mp::FLANKE_OBEN), w);
    }
}

/// Flanke, die an einer Grenze des Bands gilt (an einer gemeinsamen die des unteren Bands).
pub(crate) fn flanke_wirksam(m: &MbEinstellung, l: &[Lage], platz: u8, obere: bool) -> f64 {
    let Some(i) = l.iter().position(|b| b.platz == platz) else { return 24.0 };
    let eigen = m.band(platz).map_or(24.0, |b| if obere { b.flanke_oben } else { b.flanke_unten });
    if !obere && i > 0 && logik::geteilt(l, i - 1) { m.band(l[i - 1].platz).map_or(eigen, |b| b.flanke_oben) } else { eigen }
}

/// Flanke, mit der eine Grenze in diesem Modus gerechnet wird: „Minimal“ rechnet wie das
/// Vorbild in Stufen von 12 dB/Okt (unter 9 dB/Okt: 6), die anderen Modi stufenlos.
pub fn flanke_gerechnet(modus: MbModus, db_okt: f64) -> f64 {
    if modus == MbModus::Minimal { 6.0 * Kante::aus_flanke(db_okt).weichen_m() as f64 } else { db_okt.clamp(mp::FLANKE_MIN, mp::FLANKE_MAX) }
}

/// Die Einstellungen, wie die Kurven sie zeichnen: mit den Flanken, die der Modus wirklich rechnet.
pub(crate) fn fuer_kurve(m: &MbEinstellung) -> std::borrow::Cow<'_, MbEinstellung> {
    if m.modus != MbModus::Minimal {
        return std::borrow::Cow::Borrowed(m);
    }
    let mut g = m.clone();
    for b in &mut g.baender {
        b.flanke_unten = flanke_gerechnet(m.modus, b.flanke_unten);
        b.flanke_oben = flanke_gerechnet(m.modus, b.flanke_oben);
    }
    std::borrow::Cow::Owned(g)
}

/// „24 dB/Okt“, „19,5 dB/Okt“
pub(crate) fn flanke_text(db_okt: f64) -> String {
    mp::bereich(mp::band(0, mp::FLANKE_OBEN)).map(|b| b.text(db_okt)).unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Rechtsklick-Menü eines Bands
// ---------------------------------------------------------------------------

pub(crate) enum Tat {
    /// Parameter im Band (`mp::…`), natürlicher Wert
    Param(u32, f64),
    /// Flanke (obere Grenze?, dB/Okt)
    Flanke(bool, f64),
    Teilen,
    Loeschen,
}

/// Die üblichen Stufen der Flanke in dB/Okt (Menü, Mausrad); dazwischen stellt Ziehen stufenlos.
pub(crate) const FLANKEN_STUFEN: [f64; 8] = [6.0, 12.0, 18.0, 24.0, 30.0, 36.0, 42.0, 48.0];

pub(crate) fn band_menue(ui: &mut Ui, m: &MbEinstellung, b: &MbBand) -> Option<Tat> {
    let mut tat = None;
    let l = logik::lagen(m);
    malen::menue_buendig(ui);
    ui.set_max_width(230.0);
    malen::menue_titel(ui, &format!("Band {}", usize::from(b.platz) + 1));
    for (i, name) in MbArt::NAMEN.iter().enumerate() {
        if malen::menue_eintrag(ui, name, if b.art as usize == i { malen::HAKEN } else { "" }, true).clicked() {
            tat = Some(Tat::Param(mp::ART, i as f64));
            ui.close();
        }
    }
    malen::menue_trenner(ui);
    for (obere, titel) in [(false, "Flanke unten"), (true, "Flanke oben")] {
        let jetzt = flanke_wirksam(m, &l, b.platz, obere);
        ui.menu_button(titel, |ui| {
            malen::menue_buendig(ui);
            for f in FLANKEN_STUFEN {
                if malen::menue_eintrag(ui, &format!("{f} dB/Okt"), if (jetzt - f).abs() < 0.05 { malen::HAKEN } else { "" }, true).clicked() {
                    tat = Some(Tat::Flanke(obere, f));
                    ui.close();
                }
            }
        });
    }
    malen::menue_trenner(ui);
    for (k, name, an) in [(mp::SOLO, "Solo", b.solo), (mp::STUMM, "Stumm", b.stumm), (mp::AN, "Eingeschaltet", b.an)] {
        if malen::menue_eintrag(ui, name, if an { malen::HAKEN } else { "" }, true).clicked() {
            tat = Some(Tat::Param(k, (!an) as u8 as f64));
            ui.close();
        }
    }
    malen::menue_trenner(ui);
    let teilbar = m.freier_platz().is_some() && l.iter().position(|x| x.platz == b.platz).is_some_and(|i| logik::teilen_in(&l, i, l[i].mitte()).is_some());
    if malen::menue_eintrag(ui, "In zwei Bänder teilen", "", teilbar).clicked() {
        tat = Some(Tat::Teilen);
        ui.close();
    }
    if malen::menue_eintrag(ui, "Löschen", "", true).clicked() {
        tat = Some(Tat::Loeschen);
        ui.close();
    }
    tat
}

// ---------------------------------------------------------------------------
// Fenster
// ---------------------------------------------------------------------------

/// Inhalt des großen Fensters: füllt `ui.available_rect_before_wrap()`. Die Multiband-Dynamik
/// zeichnet ihre Kopfleiste selbst (wie das Vorbild). Liefert `true`, wenn der Schließen-Knopf
/// geklickt wurde.
pub fn fenster(ui: &mut Ui, d: &mut super::Inhalt) -> bool {
    let gesamt = ui.available_rect_before_wrap();
    ui.allocate_rect(gesamt, Sense::hover());
    let ctx = ui.ctx().clone();
    let plugin_id = d.pl.id.clone();
    let u = Umfeld { plugin_id: &plugin_id, geteilt: d.geteilt, sidechain_gewaehlt: !d.pl.sidechain.is_empty(), umgangen: d.pl.umgangen };
    // Anzeigebereich und Zoom stehen im Projekt (`MbEinstellung::ansicht`)
    let ansicht = match &d.pl.eigen {
        Some(EigenGeraet::Multiband(m)) => m.ansicht.gueltig(),
        _ => return false,
    };
    let plan = anzeige::Plan::neu(gesamt, ansicht.bereich_db, ansicht.zoom, ui.pixels_per_point());

    if let Some(EigenGeraet::Multiband(m)) = &mut d.pl.eigen {
        // Entf löscht die gewählten Bänder (nur wenn dieses Fenster die Tastatur hat)
        if super::tastatur_hier(&ctx, u.plugin_id) && !ctx.text_edit_focused() && !super::bedien::eingabe_laeuft(&ctx) {
            let entf = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Delete) | i.consume_key(egui::Modifiers::NONE, egui::Key::Backspace));
            if entf {
                let mut z = zustand(&ctx, &u);
                for p in z.gewaehlt.drain(..) {
                    m.band_entfernen(p);
                }
                zustand_setzen(&ctx, &u, z);
            }
        }
        anzeige::zeichnen(ui, &plan, m, &u);
    }
    // die Sidechain-Quelle des Geräts wählt das Bedienfeld im Expertenteil: Es braucht dafür das Gerät
    feld::bedienfeld(ui, &plan, d, &u);
    let zu = leisten::kopf(ui, &plan, d, &u);
    if let Some(EigenGeraet::Multiband(m)) = &mut d.pl.eigen
        && leisten::fuss(ui, &plan, m, &u)
    {
        d.pl.umgangen = !d.pl.umgangen;
    }
    zu
}

#[cfg(test)]
mod tests {
    use super::*;
    use osynth_geraete::multiband::kurve_db;
    use osynth_modell::MbModus;

    #[test]
    fn achsen_wie_im_vorbild() {
        // mittlere Größe: 900 × 584, davon 33 Punkte Kopf, 25 Fuß, 27 Pegelanzeige
        let rect = display_flaeche(Rect::from_min_size(pos2(0.0, 0.0), GRUNDGROESSE));
        assert_eq!((rect.width(), rect.height(), rect.top()), (873.0, 526.0, 33.0));
        let a = achsen_gross(rect, 12.0, None);
        // gemessen am Vorbild: 100 Hz bei x 162,5, 1 kHz bei 441,5, 10 kHz bei 720,5, 20 kHz bei 804,5
        for (f, x) in [(100.0, 162.5), (1000.0, 441.5), (10_000.0, 720.5), (20_000.0, 804.5)] {
            assert!((a.x_von(f) - x).abs() < 0.6, "{f} Hz liegt bei {} statt {x}", a.x_von(f));
        }
        // +12 dB bei y 50, 0 dB bei 194, −12 dB bei 338 (12 Punkte je dB)
        for (db, y) in [(12.0, 50.0), (0.0, 194.0), (-12.0, 338.0)] {
            assert!((a.y_von(db) - y).abs() < 0.6, "{db} dB liegt bei {} statt {y}", a.y_von(db));
        }
        // gezoomt: der Ausschnitt füllt die Breite
        let z = achsen_gross(rect, 12.0, Some((200.0, 2000.0)));
        assert!((z.x_von(200.0) - rect.left()).abs() < 0.01 && (z.x_von(2000.0) - rect.right()).abs() < 0.01);
    }

    #[test]
    fn kurve_folgt_den_bandgewichten() {
        let mut m = MbEinstellung::default();
        m.band_anlegen(200.0, 2000.0);
        let mut g = [0.0; MB_BAENDER];
        // neutral: 0 dB überall
        for f in [30.0, 632.0, 15_000.0] {
            assert!(kurve_db(&m, &g, f).abs() < 1e-9);
        }
        // −12 dB im Band: Mitte −11,5 dB, Kanten −4,07 dB (am Vorbild gemessen)
        g[0] = -12.0;
        assert!((kurve_db(&m, &g, 632.0) + 11.5).abs() < 0.01 && (kurve_db(&m, &g, 200.0) + 4.07).abs() < 0.01);
        // zwei Bänder nebeneinander, beide −6 dB: Dynamisch mit Beule, Linear flach
        m.baender[0].bis_hz = 1000.0;
        m.band_anlegen(1000.0, 5000.0);
        let g = [-6.0, -6.0, 0.0, 0.0, 0.0, 0.0];
        assert!((kurve_db(&m, &g, 1000.0) + 4.98).abs() < 0.02);
        m.modus = MbModus::Linear;
        assert!((kurve_db(&m, &g, 1000.0) + 6.0).abs() < 0.02);
    }

    #[test]
    fn balance_folgt_dem_pegel_bei_nur_mitte() {
        use osynth_modell::MbKanal;
        // 200 % (nur Mitte), +6 dB: Die Seite wird um 6 dB zurückgenommen und bleibt damit unverändert
        let b = balance_gekoppelt(6.0, 2.0, MbKanal::Mitte);
        assert!((b + (1.0 - 10f64.powf(-6.0 / 20.0))).abs() < 1e-12, "{b}");
        assert!((20.0 * (10f64.powf(6.0 / 20.0) * (1.0 + b)).log10()).abs() < 1e-9, "Seite netto 0 dB");
        // nur Seite: andere Richtung
        assert!((balance_gekoppelt(6.0, 2.0, MbKanal::Seite) + b).abs() < 1e-12);
        // gekoppelt bis 100 %: keine Balance; negativer Pegel: keine (sie kann nur absenken)
        assert_eq!(balance_gekoppelt(6.0, 1.0, MbKanal::Mitte), 0.0);
        assert_eq!(balance_gekoppelt(-6.0, 2.0, MbKanal::Mitte), 0.0);
        // 150 %: der andere Anteil bekommt den Pegel halb (linear gemischt)
        let h = balance_gekoppelt(6.0, 1.5, MbKanal::Mitte);
        assert!(h < 0.0 && h > b);
    }

    #[test]
    fn flanken_je_modus() {
        // Minimal rechnet in Stufen von 12 dB/Okt (unter 9: 6), die anderen stufenlos
        for (gestellt, gerechnet) in [(6.0, 6.0), (7.5, 6.0), (9.0, 12.0), (15.0, 12.0), (18.0, 24.0), (21.0, 24.0), (27.0, 24.0), (30.0, 36.0), (39.0, 36.0), (42.0, 48.0), (48.0, 48.0)] {
            assert_eq!(flanke_gerechnet(MbModus::Minimal, gestellt), gerechnet, "{gestellt} dB/Okt");
            assert_eq!(flanke_gerechnet(MbModus::Dynamisch, gestellt), gestellt);
            assert_eq!(flanke_gerechnet(MbModus::Linear, gestellt), gestellt);
        }
        assert_eq!(flanke_text(19.5), "19,5 dB/Okt");
        assert_eq!(flanke_text(24.0), "24 dB/Okt");
        let mut m = MbEinstellung::default();
        m.band_anlegen(200.0, 2000.0);
        m.baender[0].flanke_unten = 21.0;
        assert!(matches!(fuer_kurve(&m), std::borrow::Cow::Borrowed(_)));
        m.modus = MbModus::Minimal;
        assert_eq!(fuer_kurve(&m).baender[0].flanke_unten, 24.0);
        assert_eq!(m.baender[0].flanke_unten, 21.0, "das Modell behält den gestellten Wert");
    }

    #[test]
    fn modell_lesen_und_setzen() {
        let mut m = MbEinstellung::default();
        m.band_anlegen(200.0, 2000.0);
        setzen(&mut m, mp::band(0, mp::PEGEL), 99.0);
        assert_eq!(m.baender[0].pegel_db, 30.0, "auf den Bereich begrenzt");
        assert_eq!(lesen(&m, mp::band(0, mp::VON)), 200.0);
        setzen(&mut m, mp::AUSGANG, -3.0);
        assert_eq!(m.ausgang_db, -3.0);
    }

    #[test]
    fn anlegen_teilen_loesen_am_modell() {
        let ctx = egui::Context::default();
        let u = Umfeld { plugin_id: "t", geteilt: None, sidechain_gewaehlt: false, umgangen: false };
        // nie die Band-Vorlage „Standard“ aus dem echten Zuhause
        crate::presets::ordner_vorgeben(Some(std::env::temp_dir().join(format!("osynth-mb-test-{}", std::process::id()))));
        let mut m = MbEinstellung::default();
        let mut aus = None;
        let mut ausgabe = ctx.run_ui(Default::default(), |ui| {
            let resp = ui.interact(Rect::from_min_size(pos2(0.0, 0.0), vec2(1.0, 1.0)), Id::unique("t"), Sense::hover());
            // erstes Band: zwei Oktaven um 1 kHz
            let p0 = band_anlegen_bei(&ctx, &mut m, &u, &resp, 1000.0, true).unwrap();
            assert_eq!((m.band(p0).unwrap().von_hz, m.band(p0).unwrap().bis_hz), (500.0, 2000.0));
            // in einem Band: geteilt an der Stelle, das neue bekommt den oberen Teil
            assert!(anlegbar(&m, 1000.0));
            assert!(band_anlegen_bei(&ctx, &mut m, &u, &resp, 1000.0, false).is_none(), "ohne Teilen entsteht im Band nichts");
            let p1 = band_anlegen_bei(&ctx, &mut m, &u, &resp, 1000.0, true).unwrap();
            assert_eq!((m.band(p0).unwrap().bis_hz, m.band(p1).unwrap().von_hz, m.band(p1).unwrap().bis_hz), (1000.0, 1000.0, 2000.0));
            // lösen: kleine Lücke; danach teilen sie nichts mehr
            assert!(grenze_loesen(&ctx, &mut m, &u, &resp, p0));
            assert!(m.band(p0).unwrap().bis_hz < 1000.0 && m.band(p1).unwrap().von_hz > 1000.0);
            assert!(!grenze_loesen(&ctx, &mut m, &u, &resp, p0));
            // Flanke an einer gemeinsamen Grenze gilt für beide
            let mut m2 = MbEinstellung::default();
            m2.band_anlegen(100.0, 800.0);
            m2.band_anlegen(800.0, 6400.0);
            flanke_setzen(&ctx, &mut m2, &u, &resp, 1, false, 12.0);
            assert_eq!((m2.band(0).unwrap().flanke_oben, m2.band(1).unwrap().flanke_unten), (12.0, 12.0));
            assert_eq!(flanke_wirksam(&m2, &logik::lagen(&m2), 1, false), 12.0);
            // „Teilen“ dazwischen: drittes Band, alle drei aneinander
            let p2 = zwischen_teilen(&ctx, &mut m2, &u, &resp, 0).unwrap();
            let l = logik::lagen(&m2);
            assert_eq!(l.iter().map(|x| x.platz).collect::<Vec<_>>(), [0, p2, 1]);
            assert!(logik::geteilt(&l, 0) && logik::geteilt(&l, 1));
            aus = Some(());
        });
        ausgabe.textures_delta.clear();
        assert!(aus.is_some());
    }
}
