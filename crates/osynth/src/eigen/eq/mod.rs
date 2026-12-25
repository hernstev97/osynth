//! Oberfläche des Kanal-EQ (OSY-29, OSY-59).
//!
//! Drei Orte:
//! * [`fenster`]: das große Fenster im Aussehen des Vorbilds Pro-Q 4 (bewusste Ausnahme vom
//!   Designsystem, siehe `AGENTS.md` und [`super::vorbild`]). Maße und Farben:
//!   `docs/geraete-recherche/aussehen-eq.md`.
//! * [`kurz`]: Kurve mit ziehbaren Punkten in der Geräte-Kette (Designsystem von OSYNTH).
//! * [`vorschau`]: Summenkurve im Kanalzug des Mixers (Designsystem von OSYNTH).
//!
//! ## Aufteilung
//! * dieses Modul: Maße, Achsen, Zustand der Bedienung, Zugriff auf das Modell durch die
//!   Automation-Naht ([`super::zeigen`], [`super::bedient`]), Auswahl, Zwischenablage.
//! * [`anzeige`]: das Display (Hintergrund, Raster, Skalen, Kurven, Bandpunkte,
//!   Parameteranzeige am Punkt, Gesten).
//! * [`feld`]: das schwebende Band-Bedienfeld.
//! * [`leisten`]: Kopfzone, Fußleiste, Ausgangs- und Analyzer-Feld, Pegelanzeige.
//! * [`analyzer`]: Spektren, Spitzen greifen, Kollisionsanzeige.
//! * [`instanzen`]: Liste aller Kanal-EQs des Projekts.
//! * [`angleich`]: EQ-Angleich (Bezug wählen, aufnehmen, Bänder vorschlagen, übernehmen).
//! * [`klavier`]: Klaviatur am unteren Rand, Notennamen.
//! * [`klein`]: Kurzfassung und Mixer-Vorschau.
//!
//! ## Bedienung im Display (Vorbild: `eq-pro-q4-und-filter.md`, Teil A5)
//! * Über dem leeren Display zeigt eine dünne Kurve, welches Band ein Klick anlegt. Ist kein
//!   Band gewählt, legt schon der einfache Klick an; sonst wählt er ab (die Vorschau ist dann
//!   gestrichelt) und der Doppelklick oder Strg-Klick legt an. Die Art hängt von der Stelle ab
//!   ([`art_fuer_stelle`]). Mit Alt entsteht gleich ein dynamisches Band.
//! * Ziehen an der Summenkurve legt ein Band an und zieht es gleich.
//! * Punkt ziehen: Frequenz und Gain aller gewählten Bänder (Gain im Verhältnis); bei Hochpass,
//!   Tiefpass, Kerbe und Bandpass Frequenz und Q. Umschalt = fein, Alt sperrt eine Achse,
//!   Strg + senkrecht ziehen ändert Q.
//! * Mausrad über dem Punkt: Q (Hoch- und Tiefpass: Flanke in Stufen). Strg + Mausrad: Gain,
//!   Alt + Mausrad: Dynamik-Bereich, Umschalt = fein.
//! * Klick wählt aus, Strg-Klick nimmt dazu oder heraus, Umschalt-Klick wählt die Reihe bis
//!   dorthin, ein Rahmen auf dem Hintergrund wählt alle Bänder darin. Entf löscht die Auswahl.
//! * Alt-Klick schaltet das Band aus und ein, Strg+Alt-Klick wechselt zur nächsten Art,
//!   Alt+Umschalt-Klick zur nächsten Flanke.
//! * Doppelklick auf einen Punkt: Werte eintippen (Frequenz, mit Tab weiter zu Gain und Q).
//! * Rechtsklick auf einen Punkt: Art, Flanke, Kanal, dynamisch, teilen, kopieren, ein/aus,
//!   löschen. Rechtsklick ins Leere: einfügen, alle kopieren.
//! * Dynamische Bänder: zweite Kurve bei Gain plus Bereich, dazwischen kräftig gefüllt; die
//!   Dreiecksmarke darauf zieht den Bereich.
//!
//! ## Lage der Punkte
//! * Glocke: auf (Frequenz, Gain). Shelf: auf der Kurve bei der Bandfrequenz, also auf halbem
//!   Gain, wie im Vorbild ([`punkt_anteil`]); wer den Punkt zieht, stellt deshalb den doppelten
//!   Weg als Gain ein. Hochpass, Tiefpass, Kerbe, Bandpass: auf der Nulllinie.
//!
//! ## Annahmen (nicht aus der Recherche belegt)
//! * Der Punkt einer Kippe steht auf der Höhe ihres Gains, nicht auf der Kurve (die dort 0 dB hat).
//! * Die Dynamik im Augenblick (`Anzeige::band_dyn_db`) zählt unskaliert zum skalierten Gain.
use super::Umfeld;
use super::kurve::Achsen;
use super::vorbild::{self, Palette, hex};
use crate::malen;
use crate::widgets::Spitzenhaltung;
use eframe::egui::{self, Color32, Id, Pos2, Rect, Response, Sense, Ui, pos2};
use osynth_geraete::eq::soll;
use osynth_modell::{DynModus, EQ_BAENDER, EQ_FLANKEN, EigenGeraet, EqBand, EqEinstellung, EqGueteZaehlung, EqKanal, EqTyp, ParamBereich, ParamEinheit, eq_param};

pub mod analyzer;
pub mod angleich;
pub mod anzeige;
mod feld;
pub use feld::schwellen_anzeige;
mod instanzen;
pub mod klavier;
mod klein;
mod leisten;

pub use klein::{kurz, vorschau};

/// Breite des Geräts in der Geräte-Kette (OSY-118: Kurve + direkte Bedienzeile)
pub const KURZ_BREITE: f32 = 472.0;
/// Größe des großen Fensters beim ersten Öffnen: die mittlere Größe des Vorbilds (5 : 3)
pub const GRUNDGROESSE: egui::Vec2 = egui::vec2(1149.0, 690.0);
/// Kleinste Größe des Fensters: Das aufgeklappte Band-Bedienfeld passt noch ganz hinein.
pub const MINDESTGROESSE: egui::Vec2 = egui::vec2(800.0, 460.0);

/// Anzeigebereiche der Kurve in dB
pub const BEREICHE: [f64; 4] = [3.0, 6.0, 12.0, 30.0];
pub(crate) const BEREICH_NAMEN: [&str; 4] = ["±3 dB", "±6 dB", "±12 dB", "±30 dB"];

/// Unterhalb dieser Frequenz legt ein Klick einen Hochpass an, oberhalb [`TIEFPASS_AB`] einen
/// Tiefpass; bis [`TIEFEN_SHELF_BIS`] ein Tiefen-Shelf, ab [`HOEHEN_SHELF_AB`] ein Höhen-Shelf.
/// Die eine Stelle für diese Regel.
pub const HOCHPASS_BIS: f64 = 20.0;
pub const TIEFEN_SHELF_BIS: f64 = 50.0;
pub const HOEHEN_SHELF_AB: f64 = 12_000.0;
pub const TIEFPASS_AB: f64 = 20_000.0;
/// Dynamik-Bereich eines Bands, das dynamisch gemacht wird
pub const DYNAMIK_START_DB: f64 = -6.0;

/// Höhe der Fußleiste und der Kopfzone (Punkte, fest)
pub const FUSS_H: f32 = 23.0;
pub const KOPF_ZONE_H: f32 = 38.0;
/// Frequenz am linken und am rechten Rand des Displays: 313,5 Punkte je Dekade bei 1149
/// Punkten Breite, 100 Hz bei 28,6 % der Breite (gemessen am Vorbild).
pub const ACHSE_F_MIN: f64 = 8.924;
pub const ACHSE_F_MAX: f64 = 41_265.0;
/// Abstand von +Bereich zur Oberkante und des Kurvenfelds zur Unterkante des Displays
const RAND_OBEN: f32 = 54.5;
pub(crate) const RAND_UNTEN: f32 = 22.0;

/// Farbwelt des Fensters (OSYNTH A-Linie)
pub const PAL: Palette = Palette::EQ;
/// Summenkurve in Warmweiß (#F3F0E6)
pub const KURVE: Color32 = hex(0xf3f0e6);
/// Bandfarben nach Platz (OSYNTH A-Linie): Kobalt, Signal-Orange, Ocker, Smaragd, Violett, Signalrot, Eis.
const BANDFARBEN: [Color32; 7] = [hex(0x4c82f7), hex(0xff5a1f), hex(0xd99b26), hex(0x1bb37d), hex(0xa66bff), hex(0xff3b30), hex(0x4aa8d8)];

/// Farbe eines Bands im großen Fenster.
pub fn bandfarbe(platz: u8) -> Color32 {
    BANDFARBEN[platz as usize % BANDFARBEN.len()]
}

/// Farbe einer Kanalgruppe (Punkt im Kanal-Menü, Summenkurve der Gruppe): alle Kanäle gelb,
/// links weiß, rechts rot, Mitte grün, Seite hellblau.
pub fn kanalfarbe(k: EqKanal) -> Color32 {
    match k {
        EqKanal::Stereo => hex(0xecc631),
        EqKanal::Links => hex(0xf7f6f9),
        EqKanal::Rechts => hex(0xe54b4d),
        EqKanal::Mitte => hex(0x64d865),
        EqKanal::Seite => hex(0x49c7e6),
    }
}

/// Art eines neuen Bands bei der Frequenz `f`.
pub fn art_fuer(f: f64) -> EqTyp {
    if f < HOCHPASS_BIS {
        EqTyp::Hochpass
    } else if f > TIEFPASS_AB {
        EqTyp::Tiefpass
    } else if f < TIEFEN_SHELF_BIS {
        EqTyp::TiefenRegal
    } else if f > HOEHEN_SHELF_AB {
        EqTyp::HoehenRegal
    } else {
        EqTyp::Glocke
    }
}

/// Art eines neuen Bands an einer Stelle des Displays: wie [`art_fuer`], dazu weit unten (unter
/// dem Anzeigebereich) eine Kerbe.
pub fn art_fuer_stelle(f: f64, db: f64, bereich_db: f64) -> EqTyp {
    match art_fuer(f) {
        EqTyp::Glocke if db < -bereich_db * 1.08 => EqTyp::Kerbe,
        t => t,
    }
}

/// Die Arten, die das Formmenü für dieses Band anbietet: alle außer der alten „Kippe“ (sie ist
/// das Kipp-Shelf mit 6 dB/Okt und bleibt nur für alte Projekte; ein Band, das sie hat, zeigt
/// sie weiter).
pub(crate) fn formen_fuer(b: &EqBand) -> Vec<EqTyp> {
    EqTyp::ALLE.into_iter().filter(|t| *t != EqTyp::Kippe || b.typ == EqTyp::Kippe).collect()
}

/// Stufen des Flankenmenüs einer Art: (Name, Flanke in dB/Okt, Steilwand). Hoch- und Tiefpass
/// haben als letzte Stufe die Steilwand. Leer: Die Art hat keine Wahl.
pub(crate) fn flanken_stufen(t: EqTyp) -> Vec<(String, u32, bool)> {
    let mut v: Vec<(String, u32, bool)> = t.flanken().iter().map(|f| (format!("{f} dB/Okt"), *f, false)).collect();
    if t.hat_steilwand() {
        v.push(("Steilwand".to_string(), *t.flanken().last().unwrap_or(&96), true));
    }
    v
}

/// Flanke eines Bands als Text, wie es rechnet: „24 dB/Okt“ oder „Steilwand“.
pub(crate) fn flanke_text(b: &EqBand) -> String {
    if b.ist_steilwand() { "Steilwand".to_string() } else { format!("{} dB/Okt", b.wirksame_flanke()) }
}

/// Stelle des Bands in [`flanken_stufen`].
pub(crate) fn flanke_stelle(b: &EqBand) -> usize {
    let stufen = flanken_stufen(b.typ);
    stufen.iter().position(|s| if b.ist_steilwand() { s.2 } else { !s.2 && s.1 == b.wirksame_flanke() }).unwrap_or(0)
}

/// Flanke eines Bands eine Stufe steiler (`+1`) oder flacher (`−1`) stellen (Mausrad).
pub(crate) fn flanke_schritt(ctx: &egui::Context, e: &mut EqEinstellung, u: &Umfeld, resp: &Response, b: &EqBand, schritt: i32) {
    let stufen = flanken_stufen(b.typ);
    if stufen.is_empty() {
        return;
    }
    let i = (flanke_stelle(b) as i32 + schritt).clamp(0, stufen.len() as i32 - 1) as usize;
    flanke_setzen(ctx, e, u, resp, b.platz, stufen[i].1, stufen[i].2);
}

/// Flanke eines Bands setzen (eine Stufe aus [`flanken_stufen`]).
pub(crate) fn flanke_setzen(ctx: &egui::Context, e: &mut EqEinstellung, u: &Umfeld, resp: &Response, platz: u8, db_okt: u32, steilwand: bool) {
    aendern(ctx, e, u, resp, eq_param::band_ext(platz, eq_param::STEILWAND), steilwand as u8 as f64);
    if !steilwand {
        let i = EQ_FLANKEN.iter().position(|f| *f == db_okt).unwrap_or(1);
        // ein Band im alten Rechenstand (Glocke, Kerbe, Bandpass: immer 12 dB/Okt) kann auf
        // seiner gespeicherten Flanke stehen; dann ändert erst das Setzen den Stand
        if e.band(platz).is_some_and(|b| b.flanke == db_okt && b.wirksame_flanke() != db_okt) {
            setzen(e, eq_param::band(platz, eq_param::FLANKE), i as f64);
        }
        aendern(ctx, e, u, resp, eq_param::band(platz, eq_param::FLANKE), i as f64);
    }
}

// ---------------------------------------------------------------------------
// Q-Zählung (Programmeinstellung, OSY-83)
// ---------------------------------------------------------------------------

/// Zählung von Q in Anzeige und Eingabe, solange die Einstellungen nichts anderes sagen: wie
/// das Vorbild (angezeigtes Q = inneres Q · √2), weil Steven dessen Werte kennt. Innen
/// (Projekt, Parameter, DSP) gilt immer die eigene Zählung.
pub const GUETE_VORGABE: EqGueteZaehlung = EqGueteZaehlung::Vorbild;

fn guete_id() -> Id {
    Id::unique("osynth-eq-guete-zaehlung")
}

/// Q-Zählung für alle Fenster des Kanal-EQ vorgeben (die App reicht die Programmeinstellung durch).
pub fn guete_zaehlung_setzen(ctx: &egui::Context, z: EqGueteZaehlung) {
    ctx.data_mut(|d| d.insert_temp(guete_id(), z));
}

pub fn guete_zaehlung(ctx: &egui::Context) -> EqGueteZaehlung {
    ctx.data(|d| d.get_temp(guete_id())).unwrap_or(GUETE_VORGABE)
}

/// Bereich des angezeigten Q dieses Bands in der Zählung `z` (für Texteingabe und
/// Wertanzeige). Art und Rechenstand zählen mit: Ein Shelf aus einem alten Projekt hat in der
/// Zählung des Vorbilds andere Zahlen als alle anderen Bänder ([`EqGueteZaehlung::anzeige_band`]).
pub(crate) fn guete_bereich(z: EqGueteZaehlung, b: &EqBand) -> ParamBereich {
    let zeigen = |q: f64| z.anzeige_band(b.typ, b.stand, q);
    ParamBereich::log(zeigen(eq_param::Q_MIN), zeigen(eq_param::Q_MAX), zeigen(1.0), ParamEinheit::Keine)
}

/// Bereich, in dem der Parameter `param` dieses Kanal-EQ außerhalb seines Fensters gezeigt
/// wird (Wert in der Unterspur der Automation). `Some` nur für das Q eines Bands: Es steht
/// überall in der Zählung der Programmeinstellung, wie im Fenster. Die normierte Stellung
/// bleibt dieselbe, nur die Zahl ändert sich (beide Zählungen sind auf der logarithmischen
/// Achse gegeneinander verschoben bzw. gestreckt).
pub fn bereich_gezeigt(ctx: &egui::Context, e: &EqEinstellung, param: u32) -> Option<ParamBereich> {
    let (platz, k) = eq_param::zerlegen(param)?;
    (k == eq_param::Q).then(|| e.band(platz).map(|b| guete_bereich(guete_zaehlung(ctx), b)))?
}

/// Inneres Q dieses Bands → angezeigtes Q in der Zählung `z`.
pub(crate) fn guete_zeigen(z: EqGueteZaehlung, b: &EqBand, q_innen: f64) -> f64 {
    z.anzeige_band(b.typ, b.stand, q_innen)
}

/// Angezeigtes Q dieses Bands → inneres Q (auf den Bereich des Parameters begrenzt).
pub(crate) fn guete_innen(z: EqGueteZaehlung, b: &EqBand, q_anzeige: f64) -> f64 {
    z.innen_band(b.typ, b.stand, q_anzeige)
}

/// Auf welchem Anteil seines Gains der Punkt eines Bands liegt: beim Shelf auf dem halben (dort
/// läuft die Kurve bei der Bandfrequenz durch), sonst auf dem ganzen.
pub fn punkt_anteil(t: EqTyp) -> f64 {
    if matches!(t, EqTyp::TiefenRegal | EqTyp::HoehenRegal) { 0.5 } else { 1.0 }
}

/// Anteil des Kurvenfelds, den der Anzeigebereich (+Bereich bis −Bereich) belegt: 72 % bei
/// hohen Fenstern (darunter schwebt das Bedienfeld), die ganze Höhe bei sehr niedrigen.
fn bereich_anteil(hoehe: f32) -> f32 {
    let t = ((hoehe - 400.0) / 160.0).clamp(0.0, 1.0);
    1.0 - 0.28 * t
}

/// Achsen des großen Displays in `rect` (auch für Bedientests: Wo liegt welche Frequenz?).
/// `rect` ist [`display_flaeche`], also das Fenster ohne Fußleiste.
pub fn achsen_gross(rect: Rect, bereich_db: f64) -> Achsen {
    let feld = (rect.height() - RAND_OBEN - RAND_UNTEN).max(40.0);
    let unten = RAND_OBEN + feld * bereich_anteil(rect.height());
    Achsen::neu(rect, ACHSE_F_MIN, ACHSE_F_MAX, bereich_db, RAND_OBEN, rect.height() - unten)
}

/// Fläche des großen Displays im Fenster-Inhalt `gesamt`: alles über der Fußleiste.
pub fn display_flaeche(gesamt: Rect) -> Rect {
    Rect::from_min_max(gesamt.min, pos2(gesamt.right(), gesamt.bottom() - FUSS_H))
}

/// Was das große Fenster neben [`Umfeld`] braucht.
pub(crate) struct Rahmen<'a> {
    pub kanal_name: &'a str,
    pub kanal_farbe: Color32,
    /// alle Kanal-EQs des Projekts, auch dieser
    pub instanzen: &'a [super::Instanz],
}

// ---------------------------------------------------------------------------
// Zustand der Bedienung (nicht im Projekt)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ZiehArt {
    Punkt,
    Dynamik,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Zieh {
    pub platz: u8,
    pub art: ZiehArt,
    /// Lage des Punkts ohne Rundung (bei Umschalt langsamer als die Maus)
    pub roh: Pos2,
    pub start: Pos2,
    /// Q beim Beginn (Arten ohne Gain und Strg-Ziehen ändern Q relativ dazu)
    pub q0: f64,
    /// mit Alt gesperrt: true = nur waagerecht
    pub nur_waagerecht: Option<bool>,
    /// Werte aller gewählten Bänder beim Beginn: (Platz, Frequenz, Gain, Q). Das gezogene Band
    /// gibt Verhältnis und Versatz vor, die anderen folgen.
    pub anfang: Vec<(u8, f64, f64, f64)>,
}

#[derive(Clone, Default)]
pub(crate) struct Zustand {
    /// gewählte Bänder (Plätze); das zuletzt gewählte steht am Ende und bestimmt das Bedienfeld
    pub gewaehlt: Vec<u8>,
    pub zieh: Option<Zieh>,
    /// Auswahlrahmen: Anfang und jetzige Ecke
    pub rahmen: Option<(Pos2, Pos2)>,
    /// eben per Klick angelegt (Platz, Zeit): Der zweite Klick eines Doppelklicks tippt nicht
    pub neu: Option<(u8, f64)>,
    /// Band, dessen Parameteranzeige offen ist
    pub anzeige: Option<u8>,
    /// Bänder mit aufgeklapptem Dynamikteil (Bit je Platz)
    pub dyn_offen: u32,
    /// Liste der Instanzen liegt über dem Display
    pub instanzen_offen: bool,
    /// der andere Zustand des A/B-Vergleichs und ob gerade B zu hören ist
    pub ab: Option<EqEinstellung>,
    pub ab_b: bool,
    /// externes Spektrum: `Plugin::id` einer anderen Instanz; `None` = Sidechain-Eingang
    pub fremd: Option<String>,
    /// Analyzer eingefroren (hält das Maximum; nicht im Projekt)
    pub eingefroren: bool,
    /// Leiste mit den Formsymbolen unter der Parameteranzeige ist ausgeklappt
    pub formleiste: bool,
    /// was im letzten Bild abgehört wurde ([`osynth_geraete::eq::abhoeren_code`], 0 = nichts):
    /// Das Display hebt das Band hervor
    pub abhoert: u32,
    /// die Einstellungen am Ende des letzten Bilds, solange es einen zweiten A/B-Zustand gibt
    /// (daran erkennt die Kopfzone, dass Rückgängig den Wechsel zurückgenommen hat)
    pub ab_stand: Option<EqEinstellung>,
    /// Parameteranzeige am Punkt zeigen (Hilfe-Menü)
    pub ohne_parameteranzeige: bool,
    /// Anzeigebereich wächst nicht von selbst (Hilfe-Menü)
    pub ohne_bereich_auto: bool,
    pub pegel_db: [f32; 2],
    pub halt: [Spitzenhaltung; 2],
    pub max_db: f32,
    pub pegel_bild: u64,
}

fn zustand_id_von(plugin_id: &str) -> Id {
    Id::unique(("osynth-eq-zustand", plugin_id))
}

fn zustand_von(ctx: &egui::Context, plugin_id: &str) -> Zustand {
    ctx.data(|d| d.get_temp(zustand_id_von(plugin_id))).unwrap_or_else(|| Zustand { pegel_db: [-144.0; 2], max_db: -144.0, ..Default::default() })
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

/// Gewähltes Band (Platz) dieses Geräts: das zuletzt gewählte. Für Tests und Bilder.
pub fn gewaehlt(ctx: &egui::Context, plugin_id: &str) -> Option<u8> {
    zustand_von(ctx, plugin_id).gewaehlt.last().copied()
}

/// Alle gewählten Bänder (Plätze), das zuletzt gewählte am Ende.
pub fn auswahl(ctx: &egui::Context, plugin_id: &str) -> Vec<u8> {
    zustand_von(ctx, plugin_id).gewaehlt
}

/// Band auswählen (Bilder; in der Oberfläche wählt ein Klick auf den Punkt).
pub fn waehlen(ctx: &egui::Context, plugin_id: &str, platz: Option<u8>) {
    zustand_aendern(ctx, plugin_id, |z| z.gewaehlt = platz.into_iter().collect());
}

/// Mehrere Bänder auswählen (Bilder).
pub fn auswahl_setzen(ctx: &egui::Context, plugin_id: &str, plaetze: &[u8]) {
    zustand_aendern(ctx, plugin_id, |z| z.gewaehlt = plaetze.to_vec());
}

/// Liste der Instanzen über dem Display zeigen oder schließen (Bilder; in der Oberfläche der
/// Knopf in der Mitte der Fußleiste).
pub fn instanzliste_setzen(ctx: &egui::Context, plugin_id: &str, offen: bool) {
    zustand_aendern(ctx, plugin_id, |z| z.instanzen_offen = offen);
}

pub fn instanzliste_offen(ctx: &egui::Context, plugin_id: &str) -> bool {
    zustand_von(ctx, plugin_id).instanzen_offen
}

/// Dynamikteil des Bedienfelds für ein Band auf- oder zuklappen (Bilder).
pub fn dynamik_aufklappen(ctx: &egui::Context, plugin_id: &str, platz: u8, offen: bool) {
    if usize::from(platz) >= EQ_BAENDER {
        return;
    }
    let Some(bit) = 1u32.checked_shl(u32::from(platz)) else { return };
    zustand_aendern(ctx, plugin_id, |z| {
        if offen {
            z.dyn_offen |= bit;
        } else {
            z.dyn_offen &= !bit;
        }
    });
}

/// Externes Spektrum wählen: eine andere Instanz (`Plugin::id`) oder `None` für den
/// Sidechain-Eingang (Bilder, Tests; in der Oberfläche das Menü am Schalter „SC“).
pub fn fremd_setzen(ctx: &egui::Context, plugin_id: &str, fremd: Option<&str>) {
    zustand_aendern(ctx, plugin_id, |z| z.fremd = fremd.map(str::to_string));
}

/// Gewähltes externes Spektrum (`Plugin::id` einer anderen Instanz).
pub fn fremd(ctx: &egui::Context, plugin_id: &str) -> Option<String> {
    zustand_von(ctx, plugin_id).fremd
}

/// Die andere Instanz, deren Analyzer für dieses Fenster mitlaufen muss: der Bezug eines
/// laufenden Angleichs, sonst das gewählte externe Spektrum.
pub fn fremde_instanz(ctx: &egui::Context, plugin_id: &str) -> Option<String> {
    angleich::bezug_instanz(ctx, plugin_id).or_else(|| fremd(ctx, plugin_id))
}

/// IDs der beiden Aufklappfelder über der Fußleiste ([`vorbild::klappe_setzen`]).
pub fn analyzer_feld_id(plugin_id: &str) -> Id {
    Id::unique(("osynth-eq-klappe-analyzer", plugin_id))
}
pub fn ausgang_feld_id(plugin_id: &str) -> Id {
    Id::unique(("osynth-eq-klappe-ausgang", plugin_id))
}

// ---------------------------------------------------------------------------
// Abhören (Solo), solange ein Kopfhörer-Knopf gehalten wird
// ---------------------------------------------------------------------------

fn abhoer_id(plugin_id: &str) -> Id {
    Id::unique(("osynth-eq-abhoeren", plugin_id))
}

/// Ein Kopfhörer-Knopf wird in diesem Bild gehalten: `code` aus
/// [`osynth_geraete::eq::abhoeren_code`]. [`fenster`] reicht ihn am Ende des Bilds an die Engine.
pub(crate) fn abhoeren_wuenschen(ctx: &egui::Context, plugin_id: &str, code: u32) {
    ctx.data_mut(|d| d.insert_temp(abhoer_id(plugin_id), code));
}

/// Was dieses Fenster gerade abhören lässt (0 = nichts). Für Tests.
pub fn abhoert(ctx: &egui::Context, plugin_id: &str) -> u32 {
    zustand_von(ctx, plugin_id).abhoert
}

// ---------------------------------------------------------------------------
// Modell lesen und ändern (durch die Automation-Naht)
// ---------------------------------------------------------------------------

/// Parameter im Modell setzen (begrenzt, Stufen gerundet, wie `EigenGeraet::setzen`).
pub(crate) fn setzen(e: &mut EqEinstellung, id: u32, wert: f64) {
    let mut g = EigenGeraet::KanalEq(std::mem::take(e));
    g.setzen(id, wert);
    if let EigenGeraet::KanalEq(neu) = g {
        *e = neu;
    }
}

pub(crate) fn lesen(e: &EqEinstellung, id: u32) -> f64 {
    EigenGeraet::KanalEq(e.clone()).wert(id).unwrap_or(0.0)
}

/// Wert eines Parameters, wie er gezeigt wird (Naht `eigen::zeigen`).
fn gezeigter_wert(ctx: &egui::Context, u: &Umfeld, id: u32, modell: f64) -> f64 {
    let Some(b) = eq_param::bereich(id) else { return modell };
    let n = b.normiert(modell);
    let g = super::zeigen(ctx, u.plugin_id, id, n);
    if g == n { modell } else { b.wert(g) }
}

/// Die Einstellungen, wie das Display sie zeichnet: Werte aus `eigen::zeigen`.
pub(crate) fn gezeigt(ctx: &egui::Context, u: &Umfeld, e: &EqEinstellung) -> EqEinstellung {
    use eq_param::*;
    let mut g = e.clone();
    g.ausgang_db = gezeigter_wert(ctx, u, AUSGANG, e.ausgang_db);
    g.skalierung = gezeigter_wert(ctx, u, SKALIERUNG, e.skalierung);
    for b in &mut g.baender {
        let p = b.platz;
        if usize::from(p) >= EQ_BAENDER {
            continue;
        }
        b.frequenz = gezeigter_wert(ctx, u, band(p, FREQUENZ), b.frequenz);
        b.gain_db = gezeigter_wert(ctx, u, band(p, GAIN), b.gain_db);
        b.q = gezeigter_wert(ctx, u, band(p, Q), b.q);
        b.dynamik_db = gezeigter_wert(ctx, u, band(p, DYNAMIK), b.dynamik_db);
    }
    g
}

/// Ein Bedienelement hat einen Parameter bewegt: der Automation melden und ins Modell schreiben.
pub(crate) fn aendern(ctx: &egui::Context, e: &mut EqEinstellung, u: &Umfeld, resp: &Response, id: u32, wert: f64) {
    let Some(b) = eq_param::bereich(id) else { return };
    let alt = lesen(e, id);
    let neu = b.begrenzen(wert);
    if neu == alt {
        return;
    }
    if !eq_param::automatisierbar(id) {
        // ändert die Latenz (Phasenmodus, Charakter, Dynamik-Modus): Die Engine baut neu, die
        // Automation kennt diese Parameter nicht
        setzen(e, id, neu);
        return;
    }
    let gezeigt = super::zeigen(ctx, u.plugin_id, id, b.normiert(alt));
    super::bedient(ctx, resp, u.plugin_id, id, gezeigt, b.normiert(neu));
    setzen(e, id, neu);
}

/// Dynamik-Bereich eines Bands setzen. Wird ein statisches Band dabei dynamisch, bekommt es den
/// Modus „Band“ (Kennlinie und Zeiten nach dem Vorbild), auch wenn es aus einem alten Projekt
/// als „Klassisch“ geladen ist. Ein Band, das schon dynamisch und „Klassisch“ ist, bleibt es.
pub(crate) fn dynamik_setzen(ctx: &egui::Context, e: &mut EqEinstellung, u: &Umfeld, resp: &Response, platz: u8, db: f64) {
    let war_statisch = e.band(platz).is_some_and(|b| b.dynamik_db == 0.0);
    if war_statisch && db != 0.0 {
        // ein Band, das dynamisch wird, regelt auch: „Dynamik umgehen“ bleibt nicht von früher stehen
        setzen(e, eq_param::band_ext(platz, eq_param::DYN_UMGEHEN), 0.0);
        setzen(e, eq_param::band_ext(platz, eq_param::DYN_MODUS), DynModus::Band as u8 as f64);
    }
    aendern(ctx, e, u, resp, eq_param::band(platz, eq_param::DYNAMIK), db);
}

/// Auf `stellen` gültige Stellen runden (Frequenz und Q aus der Maus: glatte Zahlen).
pub(crate) fn gueltig(v: f64, stellen: i32) -> f64 {
    if v <= 0.0 || !v.is_finite() {
        return v;
    }
    let f = 10f64.powi(stellen - 1 - v.log10().floor() as i32);
    (v * f).round() / f
}

pub(crate) fn zehntel(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// Art eines Bands wechseln. Q bedeutet bei Shelf, Hoch- und Tiefpass die Überhöhung an der
/// Eckfrequenz (0,707 = ohne), sonst die Bandbreite (1 = Standard): Wechselt die Bedeutung,
/// beginnt Q beim jeweiligen Standard.
pub(crate) fn art_setzen(ctx: &egui::Context, e: &mut EqEinstellung, u: &Umfeld, resp: &Response, platz: u8, neu: EqTyp) {
    let Some(alt) = e.band(platz).map(|b| b.typ) else { return };
    if alt == neu {
        return;
    }
    // der Parameter „Form“ kennt alle Arten (der alte „Art“ nur die acht bis r521, OSY-59)
    aendern(ctx, e, u, resp, eq_param::band_ext(platz, eq_param::FORM), neu as u8 as f64);
    if alt.hat_flanke() != neu.hat_flanke() {
        aendern(ctx, e, u, resp, eq_param::band(platz, eq_param::Q), if neu.hat_flanke() { soll::Q0 } else { 1.0 });
    }
}

/// Das Band, das ein Klick an der Stelle `pos` des Displays anlegt (noch ohne Platz).
pub(crate) fn band_fuer_stelle(e: &EqEinstellung, a: &Achsen, pos: Pos2, dynamisch: bool) -> EqBand {
    let f = gueltig(a.f_von(pos.x).clamp(eq_param::FREQ_MIN, eq_param::FREQ_MAX), 3);
    let db_roh = a.db_von(pos.y);
    let mut b = EqBand::neu(0, f);
    b.typ = art_fuer_stelle(f, db_roh, a.bereich_db);
    if b.typ.hat_flanke() {
        b.q = soll::Q0;
    }
    if b.typ == EqTyp::Kerbe {
        b.q = 4.0;
    }
    if b.typ.hat_gain() {
        // der Punkt soll unter der Maus liegen
        let db = db_roh.clamp(-a.bereich_db, a.bereich_db) / punkt_anteil(b.typ);
        let skal = e.skalierung;
        b.gain_db = zehntel(if skal > 0.05 { db / skal } else { db }).clamp(-eq_param::GAIN_MAX, eq_param::GAIN_MAX);
    }
    if dynamisch && b.typ.kann_dynamik() {
        b.dynamik_db = DYNAMIK_START_DB;
    }
    b
}

/// Neues Band an der Stelle `pos` des Displays. Liefert den Platz.
pub(crate) fn band_anlegen(e: &mut EqEinstellung, a: &Achsen, pos: Pos2, dynamisch: bool) -> Option<u8> {
    let vorlage = band_fuer_stelle(e, a, pos, dynamisch);
    let platz = e.band_anlegen(vorlage.frequenz)?;
    *e.band_mut(platz)? = EqBand { platz, ..vorlage };
    Some(platz)
}

/// Band in ein linkes und ein rechtes teilen (aus Mitte oder Seite: Mitte und Seite). Das
/// Band selbst wird das erste, das neue bekommt den nächsten freien Platz. Liefert dessen Platz.
pub(crate) fn band_teilen(e: &mut EqEinstellung, platz: u8) -> Option<u8> {
    let alt = e.band(platz)?.clone();
    let (erster, zweiter) = match alt.kanal {
        EqKanal::Mitte | EqKanal::Seite => (EqKanal::Mitte, EqKanal::Seite),
        _ => (EqKanal::Links, EqKanal::Rechts),
    };
    let neu = e.band_anlegen(alt.frequenz)?;
    *e.band_mut(neu)? = EqBand { platz: neu, kanal: zweiter, ..alt };
    e.band_mut(platz)?.kanal = erster;
    Some(neu)
}

// ---------------------------------------------------------------------------
// Zwischenablage für Bänder (gilt für alle Instanzen)
// ---------------------------------------------------------------------------

#[derive(Clone, Default)]
struct Ablage(Vec<EqBand>);

fn ablage_id() -> Id {
    Id::unique("osynth-eq-zwischenablage")
}

/// Bänder in die Zwischenablage legen.
pub(crate) fn kopieren(ctx: &egui::Context, baender: Vec<EqBand>) {
    ctx.data_mut(|d| d.insert_temp(ablage_id(), Ablage(baender)));
}

pub(crate) fn ablage_voll(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<Ablage>(ablage_id())).is_some_and(|a| !a.0.is_empty())
}

/// Bänder aus der Zwischenablage auf freie Plätze einfügen. Liefert die neuen Plätze.
pub(crate) fn einfuegen(ctx: &egui::Context, e: &mut EqEinstellung) -> Vec<u8> {
    let Some(Ablage(baender)) = ctx.data(|d| d.get_temp::<Ablage>(ablage_id())) else { return Vec::new() };
    let mut neu = Vec::new();
    for b in baender {
        let Some(platz) = e.band_anlegen(b.frequenz) else { break };
        if let Some(ziel) = e.band_mut(platz) {
            *ziel = EqBand { platz, ..b };
            neu.push(platz);
        }
    }
    neu
}

// ---------------------------------------------------------------------------
// Rechtsklick-Menü eines Bands
// ---------------------------------------------------------------------------

pub(crate) enum Tat {
    Art(EqTyp),
    /// Flanke in dB/Okt, Steilwand
    Flanke(u32, bool),
    /// Parameter im Band (`eq_param::…`), natürlicher Wert
    Param(u32, f64),
    /// Dynamik-Bereich in dB (0 = statisch), über [`dynamik_setzen`]
    Dynamik(f64),
    Teilen,
    Kopieren,
    Einfuegen,
    Loeschen,
}

/// Rechtsklick auf einen Punkt. `gross`: im großen Fenster (mit Teilen und Kopieren).
pub(crate) fn band_menue(ui: &mut Ui, b: &EqBand, gross: bool, ablage: bool) -> Option<Tat> {
    let mut tat = None;
    malen::menue_buendig(ui);
    ui.menu_button("Art", |ui| {
        malen::menue_buendig(ui);
        for t in formen_fuer(b) {
            if malen::menue_eintrag(ui, t.name(), if b.typ == t { malen::HAKEN } else { "" }, true).clicked() {
                tat = Some(Tat::Art(t));
                ui.close();
            }
        }
    });
    let stufen = flanken_stufen(b.typ);
    if !stufen.is_empty() {
        let jetzt = flanke_stelle(b);
        ui.menu_button("Flanke", |ui| {
            malen::menue_buendig(ui);
            for (i, (name, f, steil)) in stufen.iter().enumerate() {
                if malen::menue_eintrag(ui, name, if i == jetzt { malen::HAKEN } else { "" }, true).clicked() {
                    tat = Some(Tat::Flanke(*f, *steil));
                    ui.close();
                }
            }
        });
    }
    ui.menu_button("Kanal", |ui| {
        malen::menue_buendig(ui);
        for (i, k) in EqKanal::ALLE.iter().enumerate() {
            if malen::menue_eintrag(ui, k.name(), if b.kanal == *k { malen::HAKEN } else { "" }, true).clicked() {
                tat = Some(Tat::Param(eq_param::KANAL, i as f64));
                ui.close();
            }
        }
    });
    malen::menue_trenner(ui);
    if b.typ.kann_dynamik() {
        let text = if b.dynamisch() { "Statisch machen" } else { "Dynamisch machen" };
        if malen::menue_eintrag(ui, text, "", true).clicked() {
            tat = Some(Tat::Dynamik(if b.dynamisch() { 0.0 } else { DYNAMIK_START_DB }));
            ui.close();
        }
    }
    if gross && malen::menue_eintrag(ui, "Teilen", "", true).on_hover_text("Macht aus dem Band zwei: eines für links, eines für rechts (bei Mitte oder Seite: Mitte und Seite)").clicked() {
        tat = Some(Tat::Teilen);
        ui.close();
    }
    if malen::menue_eintrag(ui, "Eingeschaltet", if b.an { malen::HAKEN } else { "" }, true).clicked() {
        tat = Some(Tat::Param(eq_param::AN, (!b.an) as u8 as f64));
        ui.close();
    }
    if gross {
        malen::menue_trenner(ui);
        if malen::menue_eintrag(ui, "Kopieren", "", true).clicked() {
            tat = Some(Tat::Kopieren);
            ui.close();
        }
        if malen::menue_eintrag(ui, "Einfügen", "", ablage).clicked() {
            tat = Some(Tat::Einfuegen);
            ui.close();
        }
    }
    malen::menue_trenner(ui);
    if malen::menue_eintrag(ui, "Löschen", "", true).clicked() {
        tat = Some(Tat::Loeschen);
        ui.close();
    }
    tat
}

// ---------------------------------------------------------------------------
// Fenster
// ---------------------------------------------------------------------------

/// Inhalt des großen Fensters: füllt `ui.available_rect_before_wrap()`. Der Kanal-EQ zeichnet
/// seinen Kopf selbst (Kopfzone im Display, wie das Vorbild). Liefert `true`, wenn der
/// Schließen-Knopf geklickt wurde.
pub fn fenster(ui: &mut Ui, d: &mut super::Inhalt) -> bool {
    let gesamt = ui.available_rect_before_wrap();
    ui.allocate_rect(gesamt, Sense::hover());
    let ctx = ui.ctx().clone();
    let plugin_id = d.pl.id.clone();
    let u = Umfeld { plugin_id: &plugin_id, geteilt: d.geteilt, sidechain_gewaehlt: !d.pl.sidechain.is_empty(), umgangen: d.pl.umgangen };
    let rahmen = Rahmen { kanal_name: d.kanal_name, kanal_farbe: d.kanal_farbe, instanzen: d.instanzen };
    let liste = zustand(&ctx, &u).instanzen_offen;
    let bereich = match &d.pl.eigen {
        Some(EigenGeraet::KanalEq(e)) => e.bereich_db,
        _ => return false,
    };
    let plan = anzeige::Plan::neu(gesamt, bereich, ui.pixels_per_point());

    if let Some(EigenGeraet::KanalEq(e)) = &mut d.pl.eigen {
        // Entf löscht die gewählten Bänder (nur wenn dieses Fenster die Tastatur hat)
        if super::tastatur_hier(&ctx, u.plugin_id) && !ctx.text_edit_focused() && !super::bedien::eingabe_laeuft(&ctx) {
            let entf = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Delete) | i.consume_key(egui::Modifiers::NONE, egui::Key::Backspace));
            if entf {
                let mut z = zustand(&ctx, &u);
                for p in z.gewaehlt.drain(..) {
                    e.band_entfernen(p);
                }
                zustand_setzen(&ctx, &u, z);
            }
        }
        // A/B: Hat Rückgängig (oder Wiederholen) den Wechsel zurückgenommen, stehen die
        // Einstellungen wieder auf dem anderen Zustand; dann folgt der Buchstabe
        let mut z = zustand(&ctx, &u);
        if let (Some(anderer), Some(stand)) = (&z.ab, &z.ab_stand)
            && *e != *stand
            && *e == *anderer
        {
            z.ab = Some(stand.clone());
            z.ab_b = !z.ab_b;
            zustand_setzen(&ctx, &u, z);
        }
        let angleichen = angleich::offen(&ctx, u.plugin_id);
        anzeige::zeichnen(ui, &plan, e, &u, &rahmen, !liste && !angleichen);
        if angleichen && !liste {
            angleich::zeichnen(ui, &plan, e, &u, &rahmen);
        } else if !liste {
            feld::bedienfeld(ui, &plan, e, &u);
        }
    }
    if liste {
        instanzen::liste(ui, &plan, &u, &rahmen);
    }
    let zu = leisten::kopf(ui, &plan, d, &u);
    if let Some(EigenGeraet::KanalEq(e)) = &mut d.pl.eigen
        && leisten::fuss(ui, &plan, e, &u, &rahmen)
    {
        d.pl.umgangen = !d.pl.umgangen;
    }
    // Abhören: nur solange ein Kopfhörer-Knopf gehalten wird und das Fenster die Eingabe hat
    let wunsch: u32 = ctx.data_mut(|d| d.remove_temp(abhoer_id(u.plugin_id))).unwrap_or(0);
    let code = if ctx.input(|i| i.focused) { wunsch } else { 0 };
    if let Some(t) = u.geteilt {
        t.abhoeren.store(code, std::sync::atomic::Ordering::Relaxed);
    }
    let mut z = zustand(&ctx, &u);
    if z.abhoert != code {
        z.abhoert = code;
        ctx.request_repaint();
    }
    // A/B: Stand merken, solange es den zweiten Zustand gibt
    z.ab_stand = match (&z.ab, &d.pl.eigen) {
        (Some(_), Some(EigenGeraet::KanalEq(e))) => Some(e.clone()),
        _ => None,
    };
    zustand_setzen(&ctx, &u, z);
    zu
}

/// Zeichen der Bandform als Linienzug im Einheitsquadrat ([`vorbild::linienzug`]).
pub(crate) fn form_zeichen(t: EqTyp) -> &'static [(f32, f32)] {
    match t {
        EqTyp::Glocke => &[(0.0, 0.8), (0.18, 0.74), (0.34, 0.42), (0.5, 0.18), (0.66, 0.42), (0.82, 0.74), (1.0, 0.8)],
        EqTyp::TiefenRegal => &[(0.0, 0.25), (0.3, 0.25), (0.5, 0.5), (0.7, 0.75), (1.0, 0.75)],
        EqTyp::HoehenRegal => &[(0.0, 0.75), (0.3, 0.75), (0.5, 0.5), (0.7, 0.25), (1.0, 0.25)],
        EqTyp::Hochpass => &[(0.08, 0.95), (0.2, 0.5), (0.36, 0.3), (0.6, 0.25), (1.0, 0.25)],
        EqTyp::Tiefpass => &[(0.0, 0.25), (0.4, 0.25), (0.64, 0.3), (0.8, 0.5), (0.92, 0.95)],
        EqTyp::Kerbe => &[(0.0, 0.22), (0.26, 0.26), (0.42, 0.5), (0.5, 0.92), (0.58, 0.5), (0.74, 0.26), (1.0, 0.22)],
        EqTyp::Bandpass => &[(0.02, 0.9), (0.24, 0.5), (0.4, 0.26), (0.5, 0.2), (0.6, 0.26), (0.76, 0.5), (0.98, 0.9)],
        EqTyp::Kippe | EqTyp::KippRegal => &[(0.0, 0.8), (0.28, 0.74), (0.5, 0.5), (0.72, 0.26), (1.0, 0.2)],
        EqTyp::FlachKippe => &[(0.0, 0.82), (1.0, 0.18)],
        EqTyp::Allpass => &[(0.0, 0.5), (0.3, 0.5), (0.42, 0.2), (0.58, 0.8), (0.7, 0.5), (1.0, 0.5)],
    }
}

/// Zeichen einer Kanalgruppe ([`vorbild::Symbol::Kreise`]).
pub(crate) fn kanal_zeichen(k: EqKanal) -> vorbild::Symbol {
    vorbild::Symbol::Kreise(match k {
        EqKanal::Stereo => 0,
        EqKanal::Links => 1,
        EqKanal::Rechts => 2,
        EqKanal::Mitte => 3,
        EqKanal::Seite => 4,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::vec2;

    #[test]
    fn regelung_je_frequenz_ohne_kurve_ist_null() {
        // ein Band, das nicht spektral regelt, meldet keine Kurve (`von == 0`): überall 0
        let az = osynth_geraete::eq::anzeige::EqAnzeige::neu(true);
        let k = az.spektral(3).expect("Platz 3");
        assert_eq!(k.bereich_hz(), (0.0, 0.0));
        assert_eq!(anzeige::spektral_regelung(k, &[100.0, 1000.0, 10_000.0]), [0.0, 0.0, 0.0]);
        // ein anderes Gerät als der Kanal-EQ hat keine Plätze
        assert!(osynth_geraete::eq::anzeige::EqAnzeige::neu(false).spektral(0).is_none());
    }

    #[test]
    fn q_ausserhalb_des_fensters() {
        let ctx = egui::Context::default();
        let mut e = EqEinstellung::default();
        e.band_anlegen(500.0);
        guete_zaehlung_setzen(&ctx, EqGueteZaehlung::Vorbild);
        let b = bereich_gezeigt(&ctx, &e, eq_param::band(0, eq_param::Q)).expect("Q");
        let innen = eq_param::bereich(eq_param::band(0, eq_param::Q)).unwrap();
        // dieselbe normierte Stellung, andere Zahl
        for q in [0.1, 1.0, 7.5] {
            assert!((b.wert(innen.normiert(q)) - q * std::f64::consts::SQRT_2).abs() < 1e-9, "Q {q}");
        }
        // nur das Q: Frequenz, Gain, der zweite Block und ein Platz ohne Band nicht
        assert!(bereich_gezeigt(&ctx, &e, eq_param::band(0, eq_param::FREQUENZ)).is_none());
        assert!(bereich_gezeigt(&ctx, &e, eq_param::band_ext(0, eq_param::DYN_ATTACK)).is_none());
        assert!(bereich_gezeigt(&ctx, &e, eq_param::band(5, eq_param::Q)).is_none());
        assert!(bereich_gezeigt(&ctx, &e, eq_param::AUSGANG).is_none());
    }

    #[test]
    fn guete_je_band_in_der_zaehlung_des_vorbilds() {
        let mut b = EqBand::neu(0, 1000.0);
        b.typ = EqTyp::Glocke;
        // alle Bänder im aktuellen Rechenstand: Q · √2
        let v = EqGueteZaehlung::Vorbild;
        assert!((guete_zeigen(v, &b, 1.0) - std::f64::consts::SQRT_2).abs() < 1e-12);
        assert!((guete_innen(v, &b, 1.0) - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-12);
        assert_eq!(guete_bereich(v, &b).text(guete_zeigen(v, &b, std::f64::consts::FRAC_1_SQRT_2)), "1,00");
        // Shelf aus einem alten Projekt: eigene Zahlen, hin und zurück dasselbe, und der
        // Bereich reicht so weit wie der Parameter (sonst kappt die Anzeige große Werte)
        (b.typ, b.stand) = (EqTyp::HoehenRegal, osynth_modell::EQ_STAND_R521);
        let gezeigt = guete_zeigen(v, &b, 2.0);
        assert!((gezeigt - (2.0f64 / std::f64::consts::FRAC_1_SQRT_2).powf(1.0 / osynth_modell::EQ_GUETE_SHELF)).abs() < 1e-9 && gezeigt > 2.0 * std::f64::consts::SQRT_2 * 2.0);
        assert!((guete_innen(v, &b, gezeigt) - 2.0).abs() < 1e-9);
        let bereich = guete_bereich(v, &b);
        assert!((bereich.max - guete_zeigen(v, &b, eq_param::Q_MAX)).abs() < 1e-6 && (bereich.begrenzen(gezeigt) - gezeigt).abs() < 1e-9);
        // eigene Zählung: immer das innere Q
        assert_eq!(guete_zeigen(EqGueteZaehlung::Eigen, &b, 2.0), 2.0);
        assert_eq!(guete_innen(EqGueteZaehlung::Eigen, &b, 2.0), 2.0);
    }

    #[test]
    fn art_nach_frequenz() {
        assert_eq!(art_fuer(12.0), EqTyp::Hochpass);
        assert_eq!(art_fuer(35.0), EqTyp::TiefenRegal);
        assert_eq!(art_fuer(60.0), EqTyp::Glocke);
        assert_eq!(art_fuer(1000.0), EqTyp::Glocke);
        assert_eq!(art_fuer(14_000.0), EqTyp::HoehenRegal);
        assert_eq!(art_fuer(25_000.0), EqTyp::Tiefpass);
        // weit unten im Display: Kerbe; an den Enden bleibt es bei Schnitt und Shelf
        assert_eq!(art_fuer_stelle(1000.0, -11.0, 12.0), EqTyp::Glocke);
        assert_eq!(art_fuer_stelle(1000.0, -16.0, 12.0), EqTyp::Kerbe);
        assert_eq!(art_fuer_stelle(15.0, -16.0, 12.0), EqTyp::Hochpass);
        assert_eq!(art_fuer_stelle(14_000.0, -16.0, 12.0), EqTyp::HoehenRegal);
    }

    #[test]
    fn runden() {
        assert_eq!(gueltig(1234.5, 3), 1230.0);
        assert_eq!(gueltig(87.66, 3), 87.7);
        assert_eq!(gueltig(0.7074, 3), 0.707);
        assert_eq!(gueltig(15_555.0, 4), 15_560.0);
        assert_eq!(zehntel(-3.26), -3.3);
    }

    #[test]
    fn achsen_wie_im_vorbild() {
        // mittlere Größe: 1149 × 690, davon 23 Punkte Fußleiste
        let rect = display_flaeche(Rect::from_min_size(pos2(0.0, 0.0), GRUNDGROESSE));
        assert_eq!(rect.height(), 667.0);
        let a = achsen_gross(rect, 12.0);
        // gemessen am Vorbild: 100 Hz bei x 329, 1 kHz bei 642,5, 10 kHz bei 956, 30 kHz bei 1105
        for (f, x) in [(100.0, 329.0), (1000.0, 642.5), (10_000.0, 956.0), (30_000.0, 1105.0)] {
            assert!((a.x_von(f) - x).abs() < 1.0, "{f} Hz liegt bei {} statt {x}", a.x_von(f));
        }
        // +12 dB bei y 54,5, 0 dB bei 267,5, −12 dB bei 480,5
        for (db, y) in [(12.0, 54.5), (0.0, 267.5), (-12.0, 480.5)] {
            assert!((a.y_von(db) - y).abs() < 1.5, "{db} dB liegt bei {} statt {y}", a.y_von(db));
        }
        // sehr niedriges Fenster: Der Anzeigebereich füllt das ganze Kurvenfeld
        let flach = achsen_gross(Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 380.0)), 12.0);
        assert!((flach.unten - (380.0 - RAND_UNTEN)).abs() < 0.5);
    }

    #[test]
    fn band_anlegen_nach_stelle() {
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 500.0));
        let a = achsen_gross(rect, 12.0);
        let mut e = EqEinstellung::default();
        let p = band_anlegen(&mut e, &a, pos2(a.x_von(1000.0), a.y_von(6.0)), false).unwrap();
        let b = e.band(p).unwrap();
        assert_eq!((b.typ, b.frequenz, b.gain_db, b.q), (EqTyp::Glocke, 1000.0, 6.0, 1.0));
        // ganz links: Hochpass ohne Gain, Butterworth
        let p = band_anlegen(&mut e, &a, pos2(a.x_von(15.0), a.y_von(-9.0)), false).unwrap();
        let b = e.band(p).unwrap();
        assert_eq!((b.typ, b.gain_db, b.q), (EqTyp::Hochpass, 0.0, soll::Q0));
        // Höhen-Shelf, dynamisch mit Alt; die Skalierung wird herausgerechnet. Der Punkt eines
        // Shelfs liegt auf der Kurve, also auf halbem Gain: 3 dB unter der Maus sind 6 dB Gain
        // (vorher lag er auf vollem Gain; geändert für das Aussehen des Vorbilds, OSY-59)
        e.skalierung = 0.5;
        let p = band_anlegen(&mut e, &a, pos2(a.x_von(15_000.0), a.y_von(3.0)), true).unwrap();
        let b = e.band(p).unwrap();
        assert_eq!((b.typ, b.gain_db, b.dynamik_db), (EqTyp::HoehenRegal, 12.0, DYNAMIK_START_DB));
        assert!(b.dynamisch());
        assert_eq!(p, 2);
        // weit unten: Kerbe ohne Gain
        e.skalierung = 1.0;
        let p = band_anlegen(&mut e, &a, pos2(a.x_von(700.0), a.unten + 30.0), false).unwrap();
        let b = e.band(p).unwrap();
        assert_eq!((b.typ, b.gain_db), (EqTyp::Kerbe, 0.0));
    }

    #[test]
    fn modell_lesen_und_setzen() {
        let mut e = EqEinstellung::default();
        e.band_anlegen(500.0);
        setzen(&mut e, eq_param::band(0, eq_param::GAIN), 99.0);
        assert_eq!(e.baender[0].gain_db, 30.0, "auf den Bereich begrenzt");
        assert_eq!(lesen(&e, eq_param::band(0, eq_param::FREQUENZ)), 500.0);
        setzen(&mut e, eq_param::AUSGANG, -3.0);
        assert_eq!(e.ausgang_db, -3.0);
    }

    #[test]
    fn teilen_und_zwischenablage() {
        let mut e = EqEinstellung::default();
        let p = e.band_anlegen(800.0).unwrap();
        e.band_mut(p).unwrap().gain_db = 4.0;
        let neu = band_teilen(&mut e, p).unwrap();
        assert_eq!((e.band(p).unwrap().kanal, e.band(neu).unwrap().kanal), (EqKanal::Links, EqKanal::Rechts));
        assert_eq!((e.band(neu).unwrap().frequenz, e.band(neu).unwrap().gain_db), (800.0, 4.0));
        // aus einem Mitte-Band werden Mitte und Seite
        e.band_mut(p).unwrap().kanal = EqKanal::Mitte;
        let s = band_teilen(&mut e, p).unwrap();
        assert_eq!((e.band(p).unwrap().kanal, e.band(s).unwrap().kanal), (EqKanal::Mitte, EqKanal::Seite));
        // kopieren und in eine andere Einstellung einfügen: neue Plätze, gleiche Werte
        let ctx = egui::Context::default();
        assert!(!ablage_voll(&ctx));
        kopieren(&ctx, e.baender.clone());
        assert!(ablage_voll(&ctx));
        let mut ziel = EqEinstellung::default();
        ziel.band_anlegen(100.0);
        let plaetze = einfuegen(&ctx, &mut ziel);
        assert_eq!(plaetze, [1, 2, 3]);
        assert_eq!(ziel.band(1).unwrap().frequenz, 800.0);
        assert_eq!(ziel.baender.len(), 4);
    }
}
