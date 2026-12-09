//! Oberfläche des Kompressors (OSY-58).
//!
//! * [`fenster`]: das große Fenster als Frontplatte eines Rack-Geräts (Bausteine in [`rack`]).
//!   Aufteilung wie beim Vorbild: oben die acht Stile (OSY-62) und der Umschalter
//!   „Sidechain | Ausgang“, links Eingangs-Meter und Eingang, in der Mitte das Anzeigefeld
//!   (Zeiger oder Kurve) und darunter die Regler, rechts Limiter, Verzerrung und Mix bzw. die
//!   Seite „Sidechain“, ganz rechts Ausgangs-Meter und Ausgang. Der Inhalt skaliert mit dem
//!   Fenster im festen Seitenverhältnis von [`GRUNDGROESSE`].
//! * [`kurz`]: die flache Kurzfassung für die Geräte-Kette (Version F).
//!
//! Wo was steht:
//! * Beschriftungen: [`texte`]. Namen der Stile: `KompTyp::NAMEN_ZEILEN` im Modell.
//! * Welcher Stil welche Regler hat: [`TYP_REGLER`] (folgt der Tabelle der Schaltungen).
//! * Lage aller Teile in Grundmaßen: [`lage`].
//! * Farben: [`rack::Palette`].
//!
//! Jeder Regler und Schalter mit Parameter-ID zeigt seinen Wert über [`super::zeigen`] und
//! meldet Bewegungen über [`super::bedient`] (Naht für die Automation).
use super::Umfeld;
use crate::analog_rack::{self, LampeArt, PlattenStil, PotiArt, PotiOpt, VuModus};
use crate::{theme, widgets};
use eframe::egui::{self, Align2, Color32, Id, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, pos2, vec2};
use osynth_geraete::kompressor::{KNIE_MAX_DB, kennlinie_db};
use osynth_modell::{
    AutoGain, EigenArt, EigenGeraet, Erkennung, KompAnzeige, KompEinstellung, KompSeite, KompTyp, Messart, ParamBereich, ParamEinheit, ParamSkala,
    ScFilterTyp, Verzerrung, komp_param, param_bereich,
};
use std::collections::VecDeque;
use std::sync::atomic::Ordering;

use super::rack;
use rack::{Marke, Mass, Palette};

/// Breite der Kurzfassung in der Geräte-Kette (OSY-118: farbige 1:1-Frontplatte, Glas-VU, 6 Bakelit-Potis, Schalter)
pub const KURZ_BREITE: f32 = 412.0;
/// Größe des großen Fensters beim ersten Öffnen (Punkte). Der Inhalt skaliert mit dem Fenster
/// im festen Seitenverhältnis (Frontplatte eines Rack-Geräts).
pub const GRUNDGROESSE: egui::Vec2 = egui::vec2(960.0, 628.0);
/// Kleinste sinnvolle Größe des Fensters: Darunter werden die Skalenzahlen zu klein.
pub const MINDESTGROESSE: egui::Vec2 = egui::vec2(720.0, 471.0);

// ---------------------------------------------------------------------------
// Beschriftungen
// ---------------------------------------------------------------------------

/// Beschriftungen der Frontplatte. **Die eine Stelle für die Texte** (die Namen der
/// Stile stehen im Modell: `KompTyp::NAMEN_ZEILEN`).
pub mod texte {
    use osynth_modell::komp_param::*;

    pub const MARKE: &str = "OSYNTH";
    pub const GERAET: &str = "Kompressor";

    /// Aufdruck über einem Regler (wird in Großbuchstaben gesetzt)
    pub fn regler(id: u32) -> &'static str {
        match id {
            SCHWELLE | LIMITER_SCHWELLE => "Schwelle",
            RATIO => "Ratio",
            MAKEUP => "Make-up",
            KNEE => "Knie",
            ATTACK => "Attack",
            RELEASE => "Release",
            EINGANG => "Eingang",
            AUSGANG => "Ausgang",
            VERZERRUNG => "Verzerrung",
            MIX => "Mix",
            SC_FREQUENZ => "Frequenz",
            SC_Q => "Q",
            SC_GAIN => "Gain",
            _ => "",
        }
    }

    pub const AUTO_GAIN: &str = "Auto Gain";
    /// Tasten unter „Auto Gain“ (Reihenfolge wie `AutoGain::ALLE`)
    pub const AUTO_GAIN_STUFEN: [&str; 3] = ["Aus", "0 dB", "−12 dB"];
    /// Taste neben Release
    pub const AUTO_RELEASE: &str = "Auto";
    pub const LIMITER: &str = "Limiter";
    pub const AN: &str = "An";
    /// Rastungen des Reglers „Verzerrung“ (Reihenfolge wie `Verzerrung::ALLE`)
    pub const VERZERRUNG_STUFEN: [&str; 4] = ["Aus", "Weich", "Hart", "Clip"];
    /// Mix: links, Mitte, rechts
    pub const MIX_SKALA: [&str; 3] = ["Eingang", "1:1", "Ausgang"];
    /// Umschalter im Anzeigefeld (Reihenfolge wie `KompAnzeige`)
    pub const ANZEIGE: [&str; 2] = ["Zeiger", "Kurve"];
    /// Umschalter oben rechts (Reihenfolge wie `KompSeite`)
    pub const SEITEN: [&str; 2] = ["Sidechain", "Ausgang"];
    pub const PEGELMINDERUNG: &str = "Pegelminderung";
    pub const EXTERN: &str = "Extern";
    pub const ERKENNUNG: &str = "Erkennung";
    pub const ERKENNUNG_STUFEN: [&str; 2] = ["Max", "Summe"];
    pub const MESSART_STUFEN: [&str; 2] = ["Peak", "RMS"];
    pub const FILTER: &str = "Filter";
    pub const ABHOEREN: &str = "Abhören";
    /// Hinweis an gedimmten Reglern; `{}` = Name des Stils
    pub const FEST: &str = "Bei „{}“ fest eingestellt";
    pub const NUR_BEI: &str = "Nur bei „{}“ wählbar";
    pub const GAIN_NUR: &str = "Gain wirkt nur bei Glocke und Höhen-Shelf";
    /// Kurzfassung in der Geräte-Kette
    pub const KURZ_TYP: &str = "Stil";
    /// Schnellwahl in der Kurzfassung: Aufschrift und Stil
    pub const SCHNELLWAHL: [(&str, osynth_modell::KompTyp); 3] = [("KLAR", osynth_modell::KompTyp::Klar), ("OPTO", osynth_modell::KompTyp::Opto), ("BUS", osynth_modell::KompTyp::Bus)];
}

// ---------------------------------------------------------------------------
// Typ → verfügbare Regler
// ---------------------------------------------------------------------------

/// Welche Regler ein Stil hat. Fehlende Regler sind gedimmt und nicht bedienbar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TypRegler {
    /// Knie einstellbar
    pub knie: bool,
    /// Attack und Release einstellbar
    pub zeiten: bool,
    /// Taste „Auto“ (Release automatisch)
    pub auto_release: bool,
    /// Peak/RMS wählbar
    pub messart: bool,
}

/// **Stil → verfügbare Regler** (OSY-62). Grundlage ist die Messung am Vorbild: Bei „Klassik“
/// und „Gesang“ ändert der Knie-Regler die Kennlinie nicht (festes Knie), alle anderen Regler
/// wirken bei jedem Stil. Peak/RMS ist nur bei „Klar“ wählbar.
pub const TYP_REGLER: [(KompTyp, TypRegler); 8] = [
    (KompTyp::Klar, TypRegler { knie: true, zeiten: true, auto_release: true, messart: true }),
    (KompTyp::Punch, TypRegler { knie: true, zeiten: true, auto_release: true, messart: false }),
    (KompTyp::Klassik, TypRegler { knie: false, zeiten: true, auto_release: true, messart: false }),
    (KompTyp::Opto, TypRegler { knie: true, zeiten: true, auto_release: true, messart: false }),
    (KompTyp::Gesang, TypRegler { knie: false, zeiten: true, auto_release: true, messart: false }),
    (KompTyp::Master, TypRegler { knie: true, zeiten: true, auto_release: true, messart: false }),
    (KompTyp::Bus, TypRegler { knie: true, zeiten: true, auto_release: true, messart: false }),
    (KompTyp::Pumpen, TypRegler { knie: true, zeiten: true, auto_release: true, messart: false }),
];

/// Maßgeblich ist das Gerät selbst (`osynth_geraete::kompressor::regler_verfuegbar`, Tabelle
/// der Schaltungen); [`TYP_REGLER`] ist die lesbare Übersicht dazu, ein Test hält beide gleich.
pub fn typ_regler(typ: KompTyp) -> TypRegler {
    use osynth_geraete::kompressor::regler_verfuegbar as v;
    TypRegler {
        knie: v(typ, komp_param::KNEE),
        zeiten: v(typ, komp_param::ATTACK) && v(typ, komp_param::RELEASE),
        auto_release: v(typ, komp_param::AUTO_RELEASE),
        messart: v(typ, komp_param::MESSART),
    }
}

/// Ist der Regler `id` bei diesen Einstellungen bedienbar? Sonst der Grund als Text.
pub fn verfuegbar(e: &KompEinstellung, id: u32) -> Result<(), String> {
    use komp_param::*;
    let t = typ_regler(e.typ);
    let fest = || Err(texte::FEST.replace("{}", e.typ.name()));
    match id {
        KNEE if !t.knie => fest(),
        ATTACK | RELEASE if !t.zeiten => fest(),
        AUTO_RELEASE if !t.auto_release => fest(),
        MESSART if !t.messart => Err(texte::NUR_BEI.replace("{}", KompTyp::Klar.name())),
        SC_GAIN if !matches!(e.sc_filter_typ, ScFilterTyp::Glocke | ScFilterTyp::HoehenRegal) => Err(texte::GAIN_NUR.to_string()),
        _ => Ok(()),
    }
}

// ---------------------------------------------------------------------------
// Lage aller Teile (Grundmaße bei 960 × 628)
// ---------------------------------------------------------------------------

/// Lage der Teile auf der Frontplatte in Grundmaßen ([`GRUNDGROESSE`]).
pub mod lage {
    /// Trennrillen: Eingang | Mitte | Seite | Ausgang
    pub const RILLEN: [f32; 3] = [128.0, 706.0, 832.0];
    pub const RILLE_Y: (f32, f32) = (86.0, 606.0);
    /// Spaltenmitten
    pub const EINGANG_X: f32 = 64.0;
    pub const SEITE_X: f32 = 769.0;
    pub const AUSGANG_X: f32 = 896.0;
    /// Kopfzeile: Typ-Tasten (x, y, Breite, Höhe der ganzen Reihe)
    pub const TYPEN: (f32, f32, f32, f32) = (141.0, 21.0, 552.0, 44.0);
    /// Umschalter „Sidechain | Ausgang“
    pub const SEITEN: (f32, f32, f32, f32) = (735.0, 29.0, 196.0, 28.0);
    /// Anzeigefeld mit Rahmen
    pub const ANZEIGE: (f32, f32, f32, f32) = (141.0, 88.0, 552.0, 214.0);
    /// Umschalter „Zeiger | Kurve“ im Anzeigefeld
    pub const ANZEIGE_WAHL: (f32, f32, f32, f32) = (327.0, 111.0, 180.0, 23.0);
    /// Reihen: Aufdruck und Reglermitte der großen und der kleinen Regler
    pub const REIHE_1: (f32, f32) = (330.0, 405.0);
    pub const REIHE_2: (f32, f32) = (486.0, 553.0);
    /// Spalten der Regler in der Mitte
    pub const SPALTEN: [f32; 3] = [229.0, 379.0, 529.0];
    pub const AUTO_X: f32 = 643.0;
    pub const RADIUS_GROSS: f32 = 35.0;
    pub const RADIUS_KLEIN: f32 = 26.0;
    /// Meter: Oberkante, Unterkante der Balken; Wertfeld darüber
    pub const METER_Y: (f32, f32) = (128.0, 462.0);
    pub const WERTFELD_Y: (f32, f32) = (90.0, 21.0);
}

// ---------------------------------------------------------------------------
// Parameter lesen und setzen
// ---------------------------------------------------------------------------

fn param(id: u32) -> ParamBereich {
    param_bereich(EigenArt::Kompressor, id).expect("Parameter des Kompressors")
}

/// Natürlicher Wert eines Parameters.
fn wert(e: &KompEinstellung, id: u32) -> f64 {
    EigenGeraet::Kompressor(e.clone()).wert(id).unwrap_or(0.0)
}

fn setzen(e: &mut KompEinstellung, id: u32, w: f64) {
    let mut g = EigenGeraet::Kompressor(e.clone());
    g.setzen(id, w);
    if let EigenGeraet::Kompressor(k) = g {
        *e = k;
    }
}

/// Wert auf die Auflösung der Anzeige runden (0,1 dB, 0,1 ms …), damit im Projekt keine
/// krummen Zahlen stehen.
pub fn runden(b: &ParamBereich, w: f64) -> f64 {
    let auf = |x: f64, schritt: f64| (x / schritt).round() * schritt;
    let r = match b.einheit {
        ParamEinheit::Db => auf(w, 0.1),
        ParamEinheit::Ms => {
            if w < 100.0 {
                auf(w, 0.1)
            } else {
                auf(w, 1.0)
            }
        }
        ParamEinheit::Verhaeltnis => {
            if w < 10.0 {
                auf(w, 0.1)
            } else {
                auf(w, 0.5)
            }
        }
        ParamEinheit::Hz => {
            let stelle = 10f64.powf(w.abs().max(1.0).log10().floor() - 2.0);
            auf(w, stelle)
        }
        ParamEinheit::Prozent | ParamEinheit::Keine => auf(w, 0.01),
        _ => w,
    };
    // Rundungsreste der Gleitkommazahl entfernen (−12,300000000000001)
    b.begrenzen((r * 1e6).round() / 1e6)
}

/// Eingetippte Zahl lesen: deutsches Komma, echtes Minus, Einheit erlaubt („−12,5 dB“,
/// „1,5k“, „2 s“, „4:1“, „50 %“). `None` = nicht lesbar.
pub fn eingabe_lesen(b: &ParamBereich, text: &str) -> Option<f64> {
    let t = text.trim().to_lowercase().replace('−', "-").replace(',', ".");
    let zahl_ende = t.char_indices().find(|(i, c)| !(c.is_ascii_digit() || *c == '.' || ((*c == '-' || *c == '+') && *i == 0))).map(|(i, _)| i).unwrap_or(t.len());
    let zahl: f64 = t[..zahl_ende].parse().ok()?;
    let rest = t[zahl_ende..].trim();
    let w = match b.einheit {
        ParamEinheit::Hz if rest.starts_with('k') => zahl * 1000.0,
        ParamEinheit::Ms if rest == "s" => zahl * 1000.0,
        ParamEinheit::Prozent => zahl / 100.0,
        _ => zahl,
    };
    w.is_finite().then(|| b.begrenzen(w))
}

/// Zahl an einer Skala: „−20“, „1,4“, „0,2“, „2k“.
fn skalenzahl(w: f64) -> String {
    if w.abs() >= 1000.0 {
        let k = w / 1000.0;
        return format!("{}k", theme::zahl(k, if (k - k.round()).abs() < 1e-9 { 0 } else { 1 }));
    }
    let stellen = if (w - w.round()).abs() < 1e-9 { 0 } else { 1 };
    theme::zahl(w, stellen)
}

/// Skala aus den Stützpunkten des Reglerwegs (Ratio, Make-up, Attack, Release): Jeder
/// Stützpunkt ist eine Zahl am Regler.
fn marken_aus_weg(b: &ParamBereich) -> Vec<Marke> {
    match b.skala {
        ParamSkala::Stuetzen(p) => p.iter().map(|(n, w)| Marke::zahl(*n, skalenzahl(*w))).collect(),
        _ => Vec::new(),
    }
}

/// Skala aus natürlichen Werten: `zahlen` mit Beschriftung, `striche` ohne.
fn marken(b: &ParamBereich, zahlen: &[f64], striche: &[f64]) -> Vec<Marke> {
    let mut m: Vec<Marke> = zahlen.iter().map(|w| Marke::zahl(b.normiert(*w), skalenzahl(*w))).collect();
    m.extend(striche.iter().map(|w| Marke::strich(b.normiert(*w))));
    m
}

// ---------------------------------------------------------------------------
// Anzeigen über die Bilder hinweg (Meter, Zeiger, Verlauf)
// ---------------------------------------------------------------------------

/// Skala des Zeigerinstruments: (Pegelminderung in dB, Stelle 0 = links … 1 = rechts). Oben
/// gespreizt wie beim Vorbild: 0 bis 10 dB bekommt die halbe Skala. Annahme, die Recherche
/// belegt die Teilung nicht (Abschnitt 1.5).
pub const ZEIGER_SKALA: [(f32, f32); 6] = [(0.0, 1.0), (5.0, 0.76), (10.0, 0.5), (20.0, 0.335), (30.0, 0.17), (50.0, 0.0)];
/// Striche ohne Zahl
const ZEIGER_STRICHE: [f32; 11] = [1.0, 2.0, 3.0, 4.0, 6.0, 7.0, 8.0, 9.0, 15.0, 25.0, 40.0];

/// Pegelminderung in dB (≥ 0) → Stelle des Zeigers (1 = Ruhe rechts bei 0 dB, 0 = links bei 50 dB).
pub fn zeiger_stelle(minderung_db: f32) -> f32 {
    let g = if minderung_db.is_finite() { minderung_db.max(0.0) } else { 0.0 };
    for i in 1..ZEIGER_SKALA.len() {
        let (a, b) = (ZEIGER_SKALA[i - 1], ZEIGER_SKALA[i]);
        if g <= b.0 {
            return a.1 + (g - a.0) / (b.0 - a.0) * (b.1 - a.1);
        }
    }
    0.0
}

/// Dauer des mitlaufenden Verlaufs der Pegelminderung in Sekunden
pub const VERLAUF_S: f32 = 6.0;
/// Schritte je Sekunde im Verlauf
const VERLAUF_RATE: f32 = 30.0;
/// Nachleuchten der Limiter-LED in Sekunden
const LIMITER_NACH_S: f32 = 0.14;
/// Bleibt der Blockzähler der Engine so lange stehen, gilt das Gerät als angehalten
const STILL_S: f32 = 0.25;

/// Zustand der Anzeigen eines Kompressors über die Bilder hinweg (je `Plugin::id`).
#[derive(Clone, Debug)]
pub struct Lauf {
    bild: u64,
    bloecke: u64,
    still_s: f32,
    /// Pegel-Meter: Anzeige mit Rücklauf, Spitzenmarke, höchste Spitze seit dem Zurücksetzen (dBFS)
    pub ein: [f32; 2],
    pub ein_halt: [widgets::Spitzenhaltung; 2],
    pub ein_max: f32,
    pub aus: [f32; 2],
    pub aus_halt: [widgets::Spitzenhaltung; 2],
    pub aus_max: f32,
    /// Zeiger des Instruments (Lage auf der Skala)
    pub zeiger: rack::Zeiger,
    /// Pegelminderung im Augenblick, dB ≥ 0
    pub minderung: f32,
    /// Pegel am Detektor, dBFS (−200 = kein Signal)
    pub detektor: f32,
    /// Limiter-LED 0…1
    pub limiter: f32,
    /// An der Sidechain liegt eine externe Quelle an
    pub sidechain_da: bool,
    /// Verlauf der Pegelminderung, ältester Wert zuerst
    pub verlauf: VecDeque<f32>,
    verlauf_rest: f32,
    verlauf_max: f32,
}

impl Default for Lauf {
    fn default() -> Self {
        Lauf {
            bild: u64::MAX,
            bloecke: 0,
            still_s: 1.0,
            ein: [-144.0; 2],
            ein_halt: Default::default(),
            ein_max: -144.0,
            aus: [-144.0; 2],
            aus_halt: Default::default(),
            aus_max: -144.0,
            zeiger: rack::Zeiger::ruhe(1.0),
            minderung: 0.0,
            detektor: -200.0,
            limiter: 0.0,
            sidechain_da: false,
            verlauf: VecDeque::new(),
            verlauf_rest: 0.0,
            verlauf_max: 0.0,
        }
    }
}

fn lauf_id(plugin_id: &str) -> Id {
    Id::unique(("osynth-komp-lauf", plugin_id))
}

/// Anzeigen für dieses Bild: Werte aus der Engine holen, glätten, Zeiger und Verlauf
/// weiterrechnen. Läuft je Bild genau einmal, auch wenn Fenster und Kurzfassung desselben
/// Geräts zugleich zu sehen sind (die Spitzenwerte der Engine gibt es nur einmal). Fordert ein
/// neues Bild an, solange sich etwas bewegt.
pub fn lauf(ctx: &egui::Context, u: &Umfeld) -> Lauf {
    let bild = ctx.cumulative_frame_nr();
    let dt = ctx.input(|i| i.stable_dt).clamp(0.0, 0.1);
    let (l, bewegt) = ctx.data_mut(|d| {
        let l = d.get_temp_mut_or_default::<Lauf>(lauf_id(u.plugin_id));
        if l.bild == bild {
            return (l.clone(), false);
        }
        l.bild = bild;
        let mut bewegt = false;
        // Rohwerte aus der Engine; ohne Engine ruht alles
        let mut ein = [-144.0f32; 2];
        let mut aus = [-144.0f32; 2];
        let (mut minderung, mut detektor, mut limiter) = (0.0f32, -200.0f32, false);
        l.sidechain_da = false;
        if let Some(g) = u.geteilt {
            let az = &g.anzeige;
            let bloecke = az.bloecke.load(Ordering::Relaxed);
            if bloecke != l.bloecke {
                l.bloecke = bloecke;
                l.still_s = 0.0;
            } else {
                l.still_s = (l.still_s + dt).min(10.0);
            }
            let rechnet = l.still_s < STILL_S;
            for k in 0..2 {
                ein[k] = widgets::lin_zu_db(az.ein_spitze[k].tauschen(0.0));
                aus[k] = widgets::lin_zu_db(az.aus_spitze[k].tauschen(0.0));
            }
            let spitze = az.minderung_max_db.tauschen(0.0);
            let lim = az.limiter_aktiv.swap(false, Ordering::Relaxed);
            // umgangen rechnet das Gerät nicht: die letzten Werte der Engine gelten nicht mehr
            if rechnet && !u.umgangen {
                let m = az.minderung_db.lesen().max(spitze);
                minderung = if m.is_finite() { m.clamp(0.0, 99.0) } else { 0.0 };
                let dk = az.detektor_db.lesen();
                detektor = if dk.is_finite() { dk } else { -200.0 };
                limiter = lim;
                l.sidechain_da = az.sidechain_da.load(Ordering::Relaxed);
            }
        }
        for k in 0..2 {
            l.ein[k] = widgets::ruecklauf(l.ein[k], ein[k], dt);
            l.ein_halt[k].schritt(ein[k], dt);
            l.ein_max = l.ein_max.max(ein[k]);
            l.aus[k] = widgets::ruecklauf(l.aus[k], aus[k], dt);
            l.aus_halt[k].schritt(aus[k], dt);
            l.aus_max = l.aus_max.max(aus[k]);
            bewegt |= l.ein[k] > -60.0 || l.aus[k] > -60.0 || l.ein_halt[k].db > -60.0 || l.aus_halt[k].db > -60.0;
        }
        l.minderung = minderung;
        l.detektor = detektor;
        bewegt |= l.zeiger.schritt(zeiger_stelle(minderung), dt);
        if limiter {
            l.limiter = 1.0;
        } else if l.limiter > 0.0 {
            l.limiter = (l.limiter - dt / LIMITER_NACH_S).max(0.0);
        }
        bewegt |= l.limiter > 0.0;
        // Verlauf: läuft, solange gemindert wird oder noch etwas im Bild steht
        l.verlauf_max = l.verlauf_max.max(minderung);
        let im_bild = l.verlauf.iter().any(|v| *v > 0.01);
        if minderung > 0.01 || im_bild {
            bewegt = true;
            l.verlauf_rest += dt;
            let voll = (VERLAUF_S * VERLAUF_RATE) as usize;
            while l.verlauf_rest >= 1.0 / VERLAUF_RATE {
                l.verlauf_rest -= 1.0 / VERLAUF_RATE;
                l.verlauf.push_back(l.verlauf_max);
                l.verlauf_max = minderung;
                while l.verlauf.len() > voll {
                    l.verlauf.pop_front();
                }
            }
        } else {
            l.verlauf.clear();
            l.verlauf_rest = 0.0;
            l.verlauf_max = 0.0;
        }
        (l.clone(), bewegt)
    });
    if bewegt {
        ctx.request_repaint();
    }
    l
}

/// Stand der Anzeigen ohne weiterzurechnen (für Tests und Bilder).
pub fn lauf_stand(ctx: &egui::Context, plugin_id: &str) -> Lauf {
    ctx.data(|d| d.get_temp::<Lauf>(lauf_id(plugin_id))).unwrap_or_default()
}

fn lauf_aendern(ctx: &egui::Context, plugin_id: &str, f: impl FnOnce(&mut Lauf)) {
    ctx.data_mut(|d| f(d.get_temp_mut_or_default::<Lauf>(lauf_id(plugin_id))));
}

/// Spitzenwert als Text: „−3,2 dB“, „+1,4 dB“, „−∞ dB“.
fn spitze_text(db: f32) -> String {
    if db <= -99.0 {
        return "−∞ dB".into();
    }
    let s = theme::zahl(db as f64, 1);
    if db >= 0.05 { format!("+{s} dB") } else { format!("{s} dB") }
}

// ---------------------------------------------------------------------------
// Das große Fenster
// ---------------------------------------------------------------------------

/// Zahl eintippen: welcher Regler gerade ein Textfeld zeigt.
#[derive(Clone, Default)]
struct Eingabe {
    param: Option<u32>,
    text: String,
    neu: bool,
}

fn poti_art_fuer_typ(typ: KompTyp) -> PotiArt {
    match typ {
        KompTyp::Klassik | KompTyp::Gesang | KompTyp::Bus | KompTyp::Master => PotiArt::BakelitMassiv,
        KompTyp::Opto | KompTyp::Punch | KompTyp::Pumpen | KompTyp::Klar => PotiArt::BakelitGeriffelt,
    }
}

struct Bild<'a, 'b> {
    e: &'a mut KompEinstellung,
    u: &'a Umfeld<'b>,
    m: Mass,
    pal: Palette,
    stil: PlattenStil,
    lauf: Lauf,
}

impl Bild<'_, '_> {
    fn id(&self, was: &str) -> Id {
        Id::unique(("osynth-komp", self.u.plugin_id, was))
    }

    /// Gezeigter Wert eines Parameters, normiert (über die Naht der Automation).
    fn gezeigt(&self, ctx: &egui::Context, id: u32) -> f64 {
        super::zeigen(ctx, self.u.plugin_id, id, param(id).normiert(wert(self.e, id)))
    }

    /// Gezeigte Stufe eines Schalters oder einer Auswahl.
    fn stufe(&self, ctx: &egui::Context, id: u32) -> usize {
        param(id).wert(self.gezeigt(ctx, id)).round().max(0.0) as usize
    }

    /// Schalter oder Auswahl auf `stufe` setzen und der Automation melden.
    fn stufe_setzen(&mut self, ctx: &egui::Context, resp: &Response, id: u32, stufe: usize) {
        let b = param(id);
        let gezeigt = self.gezeigt(ctx, id);
        let neu = b.normiert(stufe as f64);
        setzen(self.e, id, stufe as f64);
        super::bedient(ctx, resp, self.u.plugin_id, id, gezeigt, neu);
    }

    /// Aufdruck (Großbuchstaben, gesperrt), mittig um `(x, y)`.
    fn aufdruck(&self, p: &Painter, x: f32, y: f32, s: &str, matt: bool) -> Rect {
        let farbe = if matt { self.pal.druck_matt } else { self.pal.druck };
        rack::text(p, self.m.p(x, y), Align2::CENTER_CENTER, &s.to_uppercase(), self.m.schrift_semibold(11.5), farbe, 1.0 * self.m.s)
    }

    /// Aufdruck über einem Regler; beim Überfahren und Ziehen steht dort der Wert. Doppelklick
    /// auf den Aufdruck öffnet ein Feld zum Eintippen.
    #[allow(clippy::too_many_arguments)]
    fn regler_aufdruck(&mut self, ui: &mut Ui, id: u32, x: f32, y: f32, breite: f32, regler: &Response, aktiv: bool) {
        let b = param(id);
        let m = self.m;
        let ctx = ui.ctx().clone();
        let eingabe_id = self.id("eingabe");
        let mut ein: Eingabe = ctx.data(|d| d.get_temp(eingabe_id)).unwrap_or_default();
        let flaeche = Rect::from_center_size(m.p(x, y), vec2(m.l(breite), m.l(19.0)));
        if ein.param == Some(id) {
            // Textfeld
            let feld = Rect::from_center_size(m.p(x, y), vec2(m.l(breite.min(76.0)), m.l(20.0)));
            ui.painter().rect_filled(feld, m.l(3.0), self.pal.schacht);
            ui.painter().rect_stroke(feld, m.l(3.0), Stroke::new(m.px().max(m.l(1.0)), rack::deckkraft(self.pal.leuchte, 0.8)), egui::StrokeKind::Inside);
            let te = egui::TextEdit::singleline(&mut ein.text)
                .id(self.id("eingabe-feld"))
                .font(m.schrift_medium(11.5))
                .frame(egui::Frame::NONE)
                .margin(egui::Margin::symmetric(2, 0))
                .align(Align2::CENTER_CENTER)
                .text_color(rack::mischen(self.pal.leuchte, Color32::WHITE, 0.25));
            let mut aus = ui.scope_builder(egui::UiBuilder::new().max_rect(feld), |ui| te.show(ui)).inner;
            if ein.neu {
                aus.response.request_focus();
                aus.state.cursor.set_char_range(Some(egui::text::CCursorRange::select_all_str(&ein.text)));
                aus.state.store(&ctx, aus.response.id);
                ein.neu = false;
            }
            let name = komp_param::name(id).unwrap_or_default();
            aus.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, format!("{name} eingeben")));
            let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
            let fertig = aus.response.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Enter));
            if esc {
                ein.param = None;
            } else if fertig {
                if let Some(w) = eingabe_lesen(&b, &ein.text) {
                    let gezeigt = self.gezeigt(&ctx, id);
                    setzen(self.e, id, w);
                    super::bedient(&ctx, &aus.response, self.u.plugin_id, id, gezeigt, b.normiert(w));
                }
                ein.param = None;
            }
            ctx.data_mut(|d| d.insert_temp(eingabe_id, ein));
            return;
        }
        let name = komp_param::name(id).unwrap_or_default();
        let resp = ui.interact(flaeche, self.id("aufdruck").with(id), if aktiv { Sense::click() } else { Sense::hover() });
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, aktiv, format!("{name} Wert")));
        if aktiv && resp.double_clicked() {
            // Zahl ohne Einheit vorlegen, ganz markiert
            let w = wert(self.e, id);
            let roh = b.text(w);
            let zahl: String = roh.chars().take_while(|c| c.is_ascii_digit() || matches!(c, ',' | '−' | '-')).collect();
            ein = Eingabe { param: Some(id), text: if b.einheit == ParamEinheit::Ms { skalenzahl_ms(w) } else { zahl }, neu: true };
            ctx.data_mut(|d| d.insert_temp(eingabe_id, ein));
            return;
        }
        let p = ui.painter();
        let zeigt_wert = aktiv && (regler.hovered() || regler.dragged() || resp.hovered());
        if zeigt_wert {
            let w = b.wert(self.gezeigt(&ctx, id));
            let t = b.text(runden(&b, w));
            let wert_col = if self.stil.ist_hell { self.stil.akzent } else { rack::mischen(self.pal.leuchte, Color32::WHITE, 0.25) };
            rack::text(p, m.p(x, y), Align2::CENTER_CENTER, &t, m.schrift_semibold(12.0), wert_col, 0.0);
        } else {
            self.aufdruck(p, x, y, texte::regler(id), !aktiv);
        }
    }

    /// Drehregler eines Parameters samt Aufdruck. `aufdruck_y` = Mitte des Aufdrucks.
    #[allow(clippy::too_many_arguments)]
    fn regler(&mut self, ui: &mut Ui, id: u32, x: f32, y: f32, radius: f32, marken: &[Marke], einheit: &str, zahl: f32, halbwinkel: f32, aufdruck_y: f32) -> Response {
        let b = param(id);
        let ctx = ui.ctx().clone();
        let gezeigt = self.gezeigt(&ctx, id);
        let frei = verfuegbar(self.e, id);
        let aktiv = frei.is_ok();
        let bild = rack::ReglerBild { mitte: self.m.p(x, y), radius: self.m.l(radius), s: self.m.s, halbwinkel, marken, einheit, zahl, aktiv, betont: false };
        let name = komp_param::name(id).unwrap_or_default();
        let art = if id == komp_param::VERZERRUNG { PotiArt::Chickenhead } else { poti_art_fuer_typ(self.e.typ) };
        let (resp, neu) = rack::regler_mit_art(ui, &self.pal, self.id("regler").with(id), &bild, name, b.wert(gezeigt), gezeigt, b.normiert(b.standard), b.stufen(), art);
        if aktiv {
            if neu != gezeigt {
                setzen(self.e, id, runden(&b, b.wert(neu)));
                super::bedient(&ctx, &resp, self.u.plugin_id, id, gezeigt, neu);
            } else if resp.dragged() || resp.drag_stopped() {
                super::bedient(&ctx, &resp, self.u.plugin_id, id, gezeigt, gezeigt);
            }
        }
        // kleine Regler stehen eng nebeneinander: schmalere Fläche
        self.regler_aufdruck(ui, id, x, aufdruck_y, (2.0 * radius + 26.0).min(92.0), &resp, aktiv);
        match frei {
            Err(grund) => resp.on_hover_text(grund),
            Ok(()) => resp,
        }
    }

    /// Taste eines Schalters (`an` = Stufe 1) oder einer Stufe einer Auswahl.
    #[allow(clippy::too_many_arguments)]
    fn taste(&mut self, ui: &mut Ui, id: u32, stufe: Option<usize>, r: (f32, f32, f32, f32), zeilen: &[&str], schrift: f32, name: &str) -> Response {
        let ctx = ui.ctx().clone();
        let jetzt = self.stufe(&ctx, id);
        let an = match stufe {
            Some(s) => jetzt == s,
            None => jetzt >= 1,
        };
        let frei = verfuegbar(self.e, id);
        let rect = self.m.r(r.0, r.1, r.2, r.3);
        let resp = rack::taste(ui, &self.pal, self.id(name), rect, self.m.s, zeilen, schrift, an, frei.is_ok(), name);
        if resp.clicked() {
            let ziel = match stufe {
                Some(s) => s,
                None => usize::from(!an),
            };
            if ziel != jetzt {
                self.stufe_setzen(&ctx, &resp, id, ziel);
            }
        }
        match frei {
            Err(grund) => resp.on_hover_text(grund),
            Ok(()) => resp,
        }
    }

    // --- Kopfzeile: Marke, Schaltungstypen, Seitenwahl

    fn kopfzeile(&mut self, ui: &mut Ui) {
        let m = self.m;
        let p = ui.painter().clone();
        rack::text(&p, m.p(lage::EINGANG_X - 8.0, 35.0), Align2::CENTER_CENTER, texte::MARKE, m.schrift_bold(12.5), self.pal.druck, 2.4 * m.s);
        rack::text(&p, m.p(lage::EINGANG_X - 8.0, 51.5), Align2::CENTER_CENTER, &texte::GERAET.to_uppercase(), m.schrift_medium(7.5), self.pal.druck_2, 1.5 * m.s);
        analog_rack::pilot_lampe(&p, ui.ctx(), m.p(116.0, 42.5), m.l(6.8), LampeArt::JuwelRot, !self.u.umgangen);

        let (x, y, b, h) = lage::TYPEN;
        let luecke = 3.0;
        let n = KompTyp::ALLE.len();
        let tb = (b - luecke * (n as f32 - 1.0)) / n as f32;
        for (i, typ) in KompTyp::ALLE.into_iter().enumerate() {
            let (z1, z2) = KompTyp::NAMEN_ZEILEN[i];
            self.taste(ui, komp_param::TYP, Some(i), (x + i as f32 * (tb + luecke), y, tb, h), &[z1, z2], 11.5, typ.name());
        }

        let (x, y, b, h) = lage::SEITEN;
        let gewaehlt = match self.e.seite {
            KompSeite::Sidechain => 0,
            KompSeite::Ausgang => 1,
        };
        let namen = ["Seite Sidechain", "Seite Ausgang"];
        if let Some(i) = rack::umschalter(ui, &self.pal, self.id("seite"), m.r(x, y, b, h), m.s, &texte::SEITEN, &namen, 11.5, gewaehlt, true) {
            self.e.seite = if i == 0 { KompSeite::Sidechain } else { KompSeite::Ausgang };
        }
    }

    // --- Pegelzug links (Eingang) und rechts (Ausgang): Wertfeld, Meter, Regler

    fn pegelzug(&mut self, ui: &mut Ui, eingang: bool) {
        let m = self.m;
        let cx = if eingang { lage::EINGANG_X } else { lage::AUSGANG_X };
        let (db, halt, max) = if eingang {
            (self.lauf.ein, [self.lauf.ein_halt[0].db, self.lauf.ein_halt[1].db], self.lauf.ein_max)
        } else {
            (self.lauf.aus, [self.lauf.aus_halt[0].db, self.lauf.aus_halt[1].db], self.lauf.aus_max)
        };
        let (wy, wh) = lage::WERTFELD_Y;
        let name = if eingang { "Eingang Spitze" } else { "Ausgang Spitze" };
        let feld = rack::wertfeld(ui, &self.pal, self.id(name), m.r(cx - 30.0, wy, 60.0, wh), m.s, &spitze_text(max), max > 0.0, name);
        if feld.on_hover_text("Spitzenwert, Klick setzt zurück").clicked() {
            let pid = self.u.plugin_id.to_string();
            lauf_aendern(ui.ctx(), &pid, |l| if eingang { l.ein_max = -144.0 } else { l.aus_max = -144.0 });
        }
        let (y0, y1) = lage::METER_Y;
        rack::meter(ui.painter(), &self.pal, m.r(cx + 3.0, y0, 23.0, y1 - y0), m.s, &rack::MeterBild { db, halt });
        let id = if eingang { komp_param::EINGANG } else { komp_param::AUSGANG };
        let b = param(id);
        let skala = marken(&b, &[-30.0, 0.0, 30.0], &[-20.0, -10.0, 10.0, 20.0]);
        let (ay, ry) = lage::REIHE_2;
        self.regler(ui, id, cx, ry, lage::RADIUS_KLEIN - 1.0, &skala, "dB", 10.0, rack::REGLER_HALBWINKEL, ay);
    }

    // --- Anzeigefeld: Zeiger oder Kurve

    fn anzeige(&mut self, ui: &mut Ui) {
        let m = self.m;
        let (x, y, b, h) = lage::ANZEIGE;
        let p = ui.painter().clone();
        let feld = rack::anzeigefeld(&p, &self.pal, m.r(x, y, b, h), m.s, if self.u.umgangen { 0.30 } else { 1.0 });
        match self.e.anzeige {
            KompAnzeige::Zeiger => {
                let mut skala: Vec<Marke> = ZEIGER_SKALA.iter().map(|(db, stelle)| Marke::zahl(*stelle as f64, if *db == 0.0 { "0".to_string() } else { format!("−{}", *db as i32) })).collect();
                skala.extend(ZEIGER_STRICHE.iter().map(|db| Marke::strich(zeiger_stelle(*db) as f64)));
                rack::zeigerinstrument(&p, &self.pal, feld, m.s, &skala, self.lauf.zeiger.lage, 78.0, &format!("{} · dB", texte::PEGELMINDERUNG.to_uppercase()));
            }
            KompAnzeige::Kurve => self.kurve(&p, feld),
        }
        let (x, y, b, h) = lage::ANZEIGE_WAHL;
        let gewaehlt = match self.e.anzeige {
            KompAnzeige::Zeiger => 0,
            KompAnzeige::Kurve => 1,
        };
        let namen = ["Anzeige Zeiger", "Anzeige Kurve"];
        if let Some(i) = rack::umschalter_anzeige(ui, &self.pal, self.id("anzeige"), m.r(x, y, b, h), m.s, &texte::ANZEIGE, &namen, 12.0, gewaehlt) {
            self.e.anzeige = if i == 0 { KompAnzeige::Zeiger } else { KompAnzeige::Kurve };
        }
    }

    /// Kurven-Ansicht: links die Kennlinie (Eingang → Ausgang in dB) mit Schwelle, Knie und
    /// Arbeitspunkt, rechts der mitlaufende Verlauf der Pegelminderung.
    fn kurve(&self, p: &Painter, feld: Rect) {
        let m = self.m;
        let s = m.s;
        let tinte = self.pal.tinte;
        let p = &p.with_clip_rect(feld.intersect(p.clip_rect()));
        let ppp = p.pixels_per_point();
        let lb = widgets::linienbreite(ppp);
        let fein = |a: f32| Stroke::new(lb, rack::deckkraft(tinte, a));
        let zahl_schrift = m.schrift_medium(9.0);

        // Kennlinie: −60 … 0 dB auf beiden Achsen
        let plot = m.r(185.0, 122.0, 140.0, 140.0);
        const MIN_DB: f64 = -60.0;
        let px = |db: f64| plot.left() + ((db - MIN_DB) / -MIN_DB) as f32 * plot.width();
        let py = |db: f64| plot.bottom() - ((db - MIN_DB) / -MIN_DB) as f32 * plot.height();
        p.rect_filled(plot, 0.0, rack::deckkraft(self.pal.anzeige_hell, 0.45));
        // Knie als Band um die Schwelle
        let knie = self.e.knee.clamp(0.0, 1.0) * KNIE_MAX_DB;
        let t = self.e.schwelle_db;
        if knie > 0.0 && verfuegbar(self.e, komp_param::KNEE).is_ok() {
            let (a, b) = (px((t - knie / 2.0).max(MIN_DB)), px((t + knie / 2.0).min(0.0)));
            p.rect_filled(Rect::from_min_max(pos2(a, plot.top()), pos2(b, plot.bottom())), 0.0, rack::deckkraft(tinte, 0.09));
        }
        for db in [-40.0, -20.0] {
            let (x, y) = (widgets::linie_lage(px(db), ppp), widgets::linie_lage(py(db), ppp));
            p.line_segment([pos2(x, plot.top()), pos2(x, plot.bottom())], fein(0.16));
            p.line_segment([pos2(plot.left(), y), pos2(plot.right(), y)], fein(0.16));
        }
        // 1:1
        p.line_segment([plot.left_bottom(), plot.right_top()], fein(0.30));
        // Schwelle: gestrichelt, mit kleinem Dreieck an der Achse
        let tx = px(t);
        p.extend(Shape::dashed_line(&[pos2(tx, plot.top()), pos2(tx, plot.bottom())], Stroke::new(lb, rack::deckkraft(tinte, 0.62)), 3.0 * s, 2.5 * s));
        p.add(Shape::convex_polygon(vec![pos2(tx, plot.bottom() - 5.0 * s), pos2(tx + 3.5 * s, plot.bottom()), pos2(tx - 3.5 * s, plot.bottom())], tinte, Stroke::NONE));
        // Kennlinie
        let kurve: Vec<Pos2> = (0..=120).map(|i| {
            let ein = MIN_DB + i as f64 * 0.5;
            pos2(px(ein), py(kennlinie_db(self.e, ein).clamp(MIN_DB, 0.0)))
        }).collect();
        p.add(Shape::line(kurve, Stroke::new((2.0 * s).max(1.2 / ppp), tinte)));
        p.rect_stroke(plot, 0.0, Stroke::new(lb, rack::deckkraft(tinte, 0.70)), egui::StrokeKind::Inside);
        for db in [-60.0f64, -40.0, -20.0, 0.0] {
            let t = skalenzahl(db);
            rack::text(p, pos2(px(db), plot.bottom() + 8.5 * s), Align2::CENTER_CENTER, &t, zahl_schrift.clone(), rack::deckkraft(tinte, 0.78), 0.0);
            if db > MIN_DB {
                rack::text(p, pos2(plot.left() - 5.0 * s, py(db)), Align2::RIGHT_CENTER, &t, zahl_schrift.clone(), rack::deckkraft(tinte, 0.78), 0.0);
            }
        }
        // Arbeitspunkt: Pegel am Detektor auf der Kennlinie
        let det = self.lauf.detektor as f64;
        if det > MIN_DB {
            let det = det.min(0.0);
            let c = pos2(px(det), py(kennlinie_db(self.e, det).clamp(MIN_DB, 0.0)));
            p.circle_filled(c, 5.2 * s, self.pal.anzeige_hell);
            p.circle_filled(c, 3.9 * s, rack::mischen(self.pal.rot, tinte, 0.18));
            p.circle_stroke(c, 5.2 * s, Stroke::new((1.1 * s).max(lb), tinte));
        }

        // Verlauf der Pegelminderung
        let v = m.r(354.0, 154.0, 286.0, 108.0);
        let spitze = self.lauf.verlauf.iter().fold(self.lauf.minderung, |a, b| a.max(*b));
        let (voll, schritt) = if spitze > 20.0 { (40.0f32, 10.0f32) } else { (20.0, 5.0) };
        let vy = |g: f32| v.top() + (g.clamp(0.0, voll) / voll) * v.height();
        rack::text(p, pos2(v.left(), v.top() - 11.0 * s), Align2::LEFT_CENTER, &texte::PEGELMINDERUNG.to_uppercase(), m.schrift_semibold(8.5), rack::deckkraft(tinte, 0.66), 1.1 * s);
        let jetzt = if self.lauf.minderung >= 0.05 { format!("−{} dB", theme::zahl(self.lauf.minderung as f64, 1)) } else { "0,0 dB".to_string() };
        rack::text(p, pos2(v.right(), v.top() - 11.5 * s), Align2::RIGHT_CENTER, &jetzt, m.schrift_semibold(12.0), tinte, 0.0);
        p.rect_filled(v, 0.0, rack::deckkraft(self.pal.anzeige_hell, 0.45));
        let mut g = schritt;
        while g < voll - 0.01 {
            let y = widgets::linie_lage(vy(g), ppp);
            p.line_segment([pos2(v.left(), y), pos2(v.right(), y)], fein(0.16));
            g += schritt;
        }
        let mut g = 0.0;
        while g <= voll + 0.01 {
            let t = if g == 0.0 { "0".to_string() } else { format!("−{}", g as i32) };
            rack::text(p, pos2(v.right() + 5.0 * s, vy(g)), Align2::LEFT_CENTER, &t, zahl_schrift.clone(), rack::deckkraft(tinte, 0.78), 0.0);
            g += schritt;
        }
        let n = (VERLAUF_S * VERLAUF_RATE) as usize;
        let werte = &self.lauf.verlauf;
        if !werte.is_empty() {
            // neuester Wert rechts; Fläche hängt von der 0-dB-Linie herab
            let dx = v.width() / (n - 1) as f32;
            let x0 = v.right() - dx * (werte.len() - 1) as f32;
            let mut netz = egui::Mesh::default();
            let mut linie = Vec::with_capacity(werte.len());
            let fuell = rack::deckkraft(rack::mischen(tinte, self.pal.rot, 0.35), 0.42);
            for (i, w) in werte.iter().enumerate() {
                let x = x0 + dx * i as f32;
                let y = vy(*w);
                netz.colored_vertex(pos2(x, v.top()), fuell);
                netz.colored_vertex(pos2(x, y), fuell);
                if i > 0 {
                    let k = (2 * i) as u32;
                    netz.add_triangle(k - 2, k - 1, k);
                    netz.add_triangle(k - 1, k + 1, k);
                }
                linie.push(pos2(x, y));
            }
            p.add(Shape::mesh(netz));
            p.add(Shape::line(linie, Stroke::new((1.4 * s).max(1.0 / ppp), tinte)));
        }
        p.rect_stroke(v, 0.0, Stroke::new(lb, rack::deckkraft(tinte, 0.70)), egui::StrokeKind::Inside);
        rack::text(p, pos2(v.left(), v.bottom() + 8.5 * s), Align2::LEFT_CENTER, &format!("−{} s", VERLAUF_S as i32), zahl_schrift.clone(), rack::deckkraft(tinte, 0.78), 0.0);
        rack::text(p, pos2(v.right(), v.bottom() + 8.5 * s), Align2::RIGHT_CENTER, "jetzt", zahl_schrift, rack::deckkraft(tinte, 0.78), 0.0);
    }

    // --- Mitte: Schwelle, Ratio, Make-up, Knie, Attack, Release, Auto Gain, Auto

    fn hauptregler(&mut self, ui: &mut Ui) {
        use komp_param::*;
        let (a1, r1) = lage::REIHE_1;
        let (a2, r2) = lage::REIHE_2;
        let [x1, x2, x3] = lage::SPALTEN;
        let hw = rack::REGLER_HALBWINKEL;
        let b = param(SCHWELLE);
        let skala = marken(&b, &[-50.0, -40.0, -30.0, -20.0, -10.0, 0.0], &[-45.0, -35.0, -25.0, -15.0, -5.0]);
        self.regler(ui, SCHWELLE, x1, r1, lage::RADIUS_GROSS, &skala, "dB", 10.5, hw, a1);
        self.regler(ui, RATIO, x2, r1, lage::RADIUS_GROSS, &marken_aus_weg(&param(RATIO)), ":1", 10.5, hw, a1);
        self.regler(ui, MAKEUP, x3, r1, lage::RADIUS_GROSS, &marken_aus_weg(&param(MAKEUP)), "dB", 10.5, hw, a1);
        let b = param(KNEE);
        let skala = marken(&b, &[0.0, 0.2, 0.4, 0.6, 0.8, 1.0], &[0.1, 0.3, 0.5, 0.7, 0.9]);
        self.regler(ui, KNEE, x1, r2, lage::RADIUS_KLEIN, &skala, "", 10.0, hw, a2);
        self.regler(ui, ATTACK, x2, r2, lage::RADIUS_KLEIN, &marken_aus_weg(&param(ATTACK)), "ms", 10.0, hw, a2);
        self.regler(ui, RELEASE, x3, r2, lage::RADIUS_KLEIN, &marken_aus_weg(&param(RELEASE)), "ms", 10.0, hw, a2);

        // Auto Gain: drei Tasten untereinander, mittig zur Reglerreihe
        let x = lage::AUTO_X;
        self.aufdruck(ui.painter(), x, a1, texte::AUTO_GAIN, false);
        let (tb, th, luecke) = (52.0, 27.0, 9.0);
        let oben = r1 - (3.0 * th + 2.0 * luecke) / 2.0 + 4.0;
        for (i, t) in texte::AUTO_GAIN_STUFEN.iter().enumerate() {
            self.taste(ui, AUTO_GAIN, Some(i), (x - tb / 2.0, oben + i as f32 * (th + luecke), tb, th), &[t], 11.5, &format!("Auto Gain {}", AutoGain::NAMEN[i]));
        }
        self.taste(ui, AUTO_RELEASE, None, (x - tb / 2.0, r2 - th / 2.0, tb, th), &[texte::AUTO_RELEASE], 11.5, "Release automatisch");
    }

    // --- Seite „Ausgang“: Limiter, Verzerrung, Mix

    fn seite_ausgang(&mut self, ui: &mut Ui) {
        use komp_param::*;
        let m = self.m;
        let x = lage::SEITE_X;
        let hw = rack::REGLER_HALBWINKEL;
        // Limiter: Aufdruck mit LED, Taste, Schwelle
        let p = ui.painter().clone();
        let t = self.aufdruck(&p, x - 7.0, 100.0, texte::LIMITER, false);
        let an = self.e.limiter && !self.u.umgangen;
        // LED: glimmt, wenn der Limiter an ist, leuchtet, wenn er begrenzt
        let hell = if an { 0.22 + 0.78 * self.lauf.limiter } else { 0.0 };
        rack::led(&p, &self.pal, pos2(t.right() + m.l(11.0), m.p(x, 100.0).y), m.l(4.2), hell, self.pal.rot);
        self.taste(ui, LIMITER, None, (x - 26.0, 117.0, 52.0, 27.0), &[texte::AN], 11.5, "Limiter");
        let b = param(LIMITER_SCHWELLE);
        let skala = marken(&b, &[-10.0, -8.0, -6.0, -4.0, -2.0, 0.0], &[-9.0, -7.0, -5.0, -3.0, -1.0]);
        self.regler(ui, LIMITER_SCHWELLE, x, 236.0, 23.0, &skala, "dB", 10.0, hw, 176.0);

        // Verzerrung: Rastregler mit vier Stellungen
        let (a1, r1) = lage::REIHE_1;
        let skala: Vec<Marke> = texte::VERZERRUNG_STUFEN.iter().enumerate().map(|(i, t)| Marke::zahl(i as f64 / 3.0, *t)).collect();
        self.regler(ui, VERZERRUNG, x, r1 + 4.0, lage::RADIUS_KLEIN, &skala, "", 10.0, VERZERRUNG_HALBWINKEL, a1);
        // Klick auf eine Stellung wählt sie
        for i in 0..Verzerrung::ALLE.len() {
            let c = {
                let w = (rack::regler_winkel(i as f32 / 3.0, VERZERRUNG_HALBWINKEL) - 90.0).to_radians();
                m.p(x, r1 + 4.0) + vec2(w.cos(), w.sin()) * m.l(lage::RADIUS_KLEIN + 20.0)
            };
            let r = ui.interact(Rect::from_center_size(c, vec2(m.l(32.0), m.l(16.0))), self.id("verzerrung").with(i), Sense::click());
            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, self.e.verzerrung as usize == i, format!("Verzerrung {}", Verzerrung::NAMEN[i])));
            if r.clicked() {
                let ctx = ui.ctx().clone();
                self.stufe_setzen(&ctx, &r, VERZERRUNG, i);
            }
        }

        // Mix
        let (a2, r2) = lage::REIHE_2;
        let skala = vec![
            Marke::zahl(0.0, texte::MIX_SKALA[0]),
            Marke::zahl(0.5, texte::MIX_SKALA[1]),
            Marke::zahl(1.0, texte::MIX_SKALA[2]),
            Marke::strich(0.125),
            Marke::strich(0.25),
            Marke::strich(0.375),
            Marke::strich(0.625),
            Marke::strich(0.75),
            Marke::strich(0.875),
        ];
        self.regler(ui, MIX, x, r2, lage::RADIUS_KLEIN - 1.0, &skala, "", 10.0, hw, a2);
    }

    // --- Seite „Sidechain“: Erkennung, Messart, Filter

    fn seite_sidechain(&mut self, ui: &mut Ui) {
        use komp_param::*;
        let m = self.m;
        let x = lage::SEITE_X;
        let hw = rack::REGLER_HALBWINKEL;
        let p = ui.painter().clone();
        let ctx = ui.ctx().clone();
        // Externe Quelle: LED glimmt, wenn eine gewählt ist, leuchtet, wenn sie anliegt
        let t = self.aufdruck(&p, x + 8.0, 100.0, texte::EXTERN, !self.u.sidechain_gewaehlt);
        let hell = if self.lauf.sidechain_da { 1.0 } else if self.u.sidechain_gewaehlt { 0.25 } else { 0.0 };
        rack::led(&p, &self.pal, pos2(t.left() - m.l(11.0), m.p(x, 100.0).y), m.l(4.2), hell, self.pal.leuchte);

        // Erkennung und Messart
        self.aufdruck(&p, x, 128.0, texte::ERKENNUNG, false);
        let (b, h) = (104.0, 24.0);
        let gewaehlt = self.stufe(&ctx, ERKENNUNG);
        let namen = [format!("Erkennung {}", Erkennung::NAMEN[0]), format!("Erkennung {}", Erkennung::NAMEN[1])];
        let namen: Vec<&str> = namen.iter().map(String::as_str).collect();
        let id = self.id("erkennung");
        if let Some(i) = rack::umschalter(ui, &self.pal, id, m.r(x - b / 2.0, 140.0, b, h), m.s, &texte::ERKENNUNG_STUFEN, &namen, 11.0, gewaehlt, true)
            && i != gewaehlt
        {
            let resp = ui.interact(m.r(x - b / 2.0, 140.0, b, h), id, Sense::hover());
            self.stufe_setzen(&ctx, &resp, ERKENNUNG, i);
        }
        let frei = verfuegbar(self.e, MESSART);
        let gewaehlt = self.stufe(&ctx, MESSART);
        let namen = [format!("Messart {}", Messart::NAMEN[0]), format!("Messart {}", Messart::NAMEN[1])];
        let namen: Vec<&str> = namen.iter().map(String::as_str).collect();
        let id = self.id("messart");
        let klick = rack::umschalter(ui, &self.pal, id, m.r(x - b / 2.0, 171.0, b, h), m.s, &texte::MESSART_STUFEN, &namen, 11.0, gewaehlt, frei.is_ok());
        let resp = ui.interact(m.r(x - b / 2.0, 171.0, b, h), id, Sense::hover());
        if let Some(i) = klick
            && i != gewaehlt
        {
            self.stufe_setzen(&ctx, &resp, MESSART, i);
        }
        if let Err(grund) = frei {
            resp.on_hover_text(grund);
        }

        // Filter: LED, An, Abhören, Art
        let t = self.aufdruck(&p, x - 7.0, 216.0, texte::FILTER, false);
        let an = self.e.sc_filter || self.e.abhoeren;
        rack::led(&p, &self.pal, pos2(t.right() + m.l(11.0), m.p(x, 216.0).y), m.l(4.2), if an { 1.0 } else { 0.0 }, self.pal.leuchte);
        self.taste(ui, SC_FILTER, None, (x - 52.0, 229.0, 38.0, h), &[texte::AN], 11.0, "Sidechain-Filter");
        self.taste(ui, ABHOEREN, None, (x - 11.0, 229.0, 63.0, h), &[texte::ABHOEREN], 11.0, "Sidechain abhören");
        let n = ScFilterTyp::ALLE.len();
        let luecke = 3.0;
        let tb = (b - luecke * (n as f32 - 1.0)) / n as f32;
        let jetzt = self.stufe(&ctx, SC_FILTER_TYP);
        for (i, typ) in ScFilterTyp::ALLE.into_iter().enumerate() {
            let r = (x - b / 2.0 + i as f32 * (tb + luecke), 260.0, tb, 23.0);
            let name = format!("Filterart {}", ScFilterTyp::NAMEN[i]);
            let resp = self.taste(ui, SC_FILTER_TYP, Some(i), r, &[], 11.0, &name);
            let rect = m.r(r.0, r.1, r.2, r.3);
            let farbe = if i == jetzt { rack::mischen(self.pal.leuchte, Color32::WHITE, 0.24) } else { Color32::from_rgb(0xe8, 0xe4, 0xd8) };
            filter_zeichen(ui.painter(), rect.shrink2(vec2(m.l(3.6), m.l(6.5))).translate(vec2(0.0, if i == jetzt { m.l(0.6) } else { 0.0 })), typ, Stroke::new(m.l(1.5).max(1.2 / m.ppp), farbe));
            resp.on_hover_text(ScFilterTyp::NAMEN[i]);
        }

        // Frequenz, Q, Gain
        let (a1, r1) = lage::REIHE_1;
        let b = param(SC_FREQUENZ);
        let skala = marken(&b, &[20.0, 200.0, 2000.0, 20000.0], &[50.0, 100.0, 500.0, 1000.0, 5000.0, 10000.0]);
        self.regler(ui, SC_FREQUENZ, x, r1 + 2.0, 24.0, &skala, "Hz", 10.0, hw, a1);
        let (a2, r2) = lage::REIHE_2;
        let b = param(SC_Q);
        let skala = marken(&b, &[0.1, 1.0, 10.0], &[0.2, 0.5, 2.0, 5.0]);
        self.regler(ui, SC_Q, x - 32.0, r2 - 3.0, 16.5, &skala, "", 9.0, hw, a2);
        let b = param(SC_GAIN);
        let skala = marken(&b, &[-18.0, 0.0, 18.0], &[-12.0, -6.0, 6.0, 12.0]);
        self.regler(ui, SC_GAIN, x + 32.0, r2 - 3.0, 16.5, &skala, "dB", 9.0, hw, a2);
    }
}

/// Halber Drehwinkel des Rastreglers „Verzerrung“ in Grad
const VERZERRUNG_HALBWINKEL: f32 = 72.0;

/// „1500“ statt „1,50 s“ für das Eingabefeld (Millisekunden ohne Einheit).
fn skalenzahl_ms(w: f64) -> String {
    theme::zahl(w, if w < 100.0 && (w - w.round()).abs() > 1e-9 { 1 } else { 0 })
}

/// Kleines Zeichen der Filterart (Verlauf des Filters) in `rect`.
fn filter_zeichen(p: &Painter, rect: Rect, typ: ScFilterTyp, strich: Stroke) {
    let f = |t: f32| -> f32 {
        // Höhe 0 (unten) … 1 (oben) über der Breite 0…1
        match typ {
            ScFilterTyp::Tiefpass => 0.78 * (1.0 - glatt((t - 0.45) / 0.45)),
            ScFilterTyp::Hochpass => 0.78 * glatt((t - 0.10) / 0.45),
            ScFilterTyp::Bandpass => 0.85 * (-((t - 0.5) / 0.22).powi(2)).exp(),
            ScFilterTyp::Glocke => 0.28 + 0.60 * (-((t - 0.5) / 0.17).powi(2)).exp(),
            ScFilterTyp::HoehenRegal => 0.22 + 0.60 * glatt((t - 0.28) / 0.44),
        }
    };
    let n = 20;
    let punkte: Vec<Pos2> = (0..=n).map(|i| {
        let t = i as f32 / n as f32;
        pos2(rect.left() + t * rect.width(), rect.bottom() - f(t) * rect.height())
    }).collect();
    p.add(Shape::line(punkte, strich));
}

fn glatt(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Inhalt des großen Fensters: füllt `ui.available_rect_before_wrap()`.
/// Die farbige 1:1-Frontplatte wechselt live mit dem gewählten Stil (`e.typ`).
pub fn fenster(ui: &mut Ui, e: &mut KompEinstellung, u: &Umfeld) {
    let rect = ui.available_rect_before_wrap();
    ui.allocate_rect(rect, Sense::hover());
    let stil = PlattenStil::fuer_komp_typ(e.typ);
    let pal = Palette::fuer_komp_typ(e.typ);
    let m = Mass::einpassen(rect, GRUNDGROESSE, ui.pixels_per_point());
    let lauf = lauf(ui.ctx(), u);
    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    ui.set_clip_rect(rect.intersect(ui.clip_rect()));
    let ui = &mut ui;
    let p = ui.painter().clone();
    p.rect_filled(rect, 0.0, pal.hinter);
    rack::frontplatte_mit_stil(&p, &stil, m.platte(GRUNDGROESSE), m.s);
    let (y0, y1) = lage::RILLE_Y;
    for x in lage::RILLEN {
        rack::rille_v(&p, m.p(x, 0.0).x, m.p(0.0, y0).y, m.p(0.0, y1).y);
    }
    let mut b = Bild { e, u, m, pal, stil, lauf };
    b.kopfzeile(ui);
    b.pegelzug(ui, true);
    b.anzeige(ui);
    b.hauptregler(ui);
    match b.e.seite {
        KompSeite::Ausgang => b.seite_ausgang(ui),
        KompSeite::Sidechain => b.seite_sidechain(ui),
    }
    b.pegelzug(ui, false);
}

// ---------------------------------------------------------------------------
// Kurzfassung für die Geräte-Kette: Farbige 1:1-Analog-Frontplatte (live je KompTyp)
// ---------------------------------------------------------------------------

/// Höhe, die die Kurzfassung im Standard-Bedientest braucht (Punkte)
pub const KURZ_HOEHE: f32 = 236.0;

/// Kurzfassung in der Geräte-Kette (OSY-118 + Master-Studie): farbige 1:1-Frontplatte
/// (wechselt live mit `e.typ` über alle 8 Stile), warm glühbirnen-hinterleuchtetes
/// Glas-Analog-VU, rotes Glas-Juwel-Pilot-Licht, 6 Bakelit-Potis, KLAR/OPTO/BUS-Schnellwahl
/// und Hardware-Schalterzeile.
pub fn kurz(ui: &mut Ui, rect: Rect, e: &mut KompEinstellung, u: &Umfeld) {
    use komp_param::*;
    let ctx = ui.ctx().clone();
    let lauf = lauf(&ctx, u);
    let id = Id::unique(("osynth-komp-kurz", u.plugin_id));
    let stil = PlattenStil::fuer_komp_typ(e.typ);
    let poti_art = poti_art_fuer_typ(e.typ);

    // 1. Randlose farbige 1:1-Frontplatte + 4 verchromte Eckschrauben
    let p_bg = ui.painter().clone();
    analog_rack::frontplatte(&p_bg, &ctx, rect, &stil);
    analog_rack::schrauben_ecken(&p_bg, &ctx, rect, 9.0, 3.6);

    let innen = rect.shrink2(vec2(12.0, 6.0));
    if innen.width() < 160.0 || innen.height() < 80.0 {
        return;
    }
    let eng = innen.height() < 208.0;
    let gap = if eng { 4.0 } else { 6.0 };
    let mut y = innen.top();

    // 2. Kopfzeile: links Stil-Auswahl + KLAR/OPTO/BUS + rotes Juwel, rechts beleuchtetes Glas-VU
    let oben_h = if eng { 42.0 } else { 58.0 };
    {
        let links_b = ((innen.width() - gap) * 0.45).clamp(146.0, 178.0);
        let gezeigt = super::zeigen(&ctx, u.plugin_id, TYP, param(TYP).normiert(wert(e, TYP)));
        let typ_jetzt = param(TYP).wert(gezeigt).round() as usize;
        let alle_namen: Vec<&str> = KompTyp::ALLE.iter().map(|t| t.name()).collect();
        let wahl_h = if eng { 19.0 } else { 24.0 };
        let wahl_r = Rect::from_min_size(pos2(innen.left(), y), vec2(links_b, wahl_h));
        if let Some(i) = analog_rack::schaltung_auswahl(ui, wahl_r, id.with("typ"), "Kette Stil", &alle_namen, typ_jetzt, &stil) {
            setzen(e, TYP, i as f64);
            super::bedient(&ctx, &ui.interact(wahl_r, id.with("typ-auto"), Sense::hover()), u.plugin_id, TYP, gezeigt, param(TYP).normiert(i as f64));
        }

        // Darunter: rotes Glas-Juwel-Pilot-Licht + 1-Klick-Schnellwahl KLAR | OPTO | BUS
        let sub_y = wahl_r.bottom() + if eng { 3.0 } else { 6.0 };
        let sub_h = (y + oben_h - sub_y).max(17.0);
        let lampe_c = pos2(innen.left() + 10.0, sub_y + sub_h * 0.5);
        analog_rack::pilot_lampe(ui.painter(), &ctx, lampe_c, if eng { 5.2 } else { 6.0 }, LampeArt::JuwelRot, !u.umgangen);
        let tabs_l = innen.left() + 24.0;
        let tabs_b = (links_b - 24.0).max(96.0);
        let tab_w = (tabs_b - 4.0) / 3.0;
        for (ti, (kurz_lbl, ziel_typ)) in texte::SCHNELLWAHL.into_iter().enumerate() {
            let aktiv_match = e.typ == ziel_typ;
            let tr = Rect::from_min_size(pos2(tabs_l + ti as f32 * (tab_w + 2.0), sub_y), vec2(tab_w, sub_h));
            let hilfe = format!("Schnellwahl {kurz_lbl}");
            let r = analog_rack::metall_knopf(ui, tr, id.with(("schnell", ti)), kurz_lbl, &hilfe, aktiv_match, &stil);
            if r.clicked() {
                let idx = KompTyp::ALLE.iter().position(|t| *t == ziel_typ).unwrap_or(0);
                setzen(e, TYP, idx as f64);
                super::bedient(&ctx, &r, u.plugin_id, TYP, gezeigt, param(TYP).normiert(idx as f64));
            }
        }

        // Rechts: warm glühbirnen-hinterleuchtetes Glas-Analog-VU-Meter (GR live!)
        let vu_r = Rect::from_min_max(pos2(wahl_r.right() + gap, y), pos2(innen.right(), y + oben_h));
        let g = if u.umgangen { 0.0 } else { lauf.minderung };
        let badge = if g >= 0.05 { format!("GR −{} dB", theme::zahl(g as f64, 1)) } else { "GR 0,0 dB".to_string() };
        let nadel = if u.umgangen { 0.88 } else { (lauf.zeiger.lage * 0.88).clamp(0.04, 0.92) };
        analog_rack::analog_vu(ui.painter(), &ctx, vu_r, VuModus::Gr, nadel, &badge, stil.vu_metall_rahmen);
    }
    y += oben_h + gap;

    // 3. Zwei Reihen à 3 echte Bakelit-Potis (Schwelle, Ratio, Make-up / Attack, Release, Mix)
    let schalter_h = if eng { 19.0 } else { 21.0 };
    let ein_reihe = innen.bottom() - y < 102.0;
    let frei_h = if ein_reihe {
        (innen.bottom() - y).max(46.0)
    } else {
        (innen.bottom() - y - schalter_h - gap).max(94.0)
    };
    let reihe_h = if ein_reihe {
        frei_h.clamp(46.0, 68.0)
    } else {
        ((frei_h - gap) * 0.5).clamp(47.0, 68.0)
    };
    let poti_r = if reihe_h < 54.0 { 10.5 } else if reihe_h < 62.0 { 13.5 } else { 15.5 };

    let regler_reihe = |ui: &mut Ui, e: &mut KompEinstellung, ry: f32, spalten: [u32; 3]| {
        let fb = ((innen.width() - 2.0 * gap) / 3.0).max(80.0);
        for (i, pid) in spalten.into_iter().enumerate() {
            let b = param(pid);
            let frei = verfuegbar(e, pid);
            let aktiv = frei.is_ok();
            let feld = Rect::from_min_size(pos2(innen.left() + i as f32 * (fb + gap), ry), vec2(fb, reihe_h));
            let name = komp_param::name(pid).unwrap_or_default();
            let hilfe = format!("Kette {name}");
            let gezeigt = super::zeigen(&ctx, u.plugin_id, pid, b.normiert(wert(e, pid)));
            let mut wert_norm = gezeigt;
            let info_wert = b.wert(gezeigt);
            let mitte = pos2(feld.center().x, feld.top() + poti_r + if eng { 2.0 } else { 4.5 });
            let hit = Rect::from_center_size(mitte, vec2(poti_r * 2.5, poti_r * 2.5));
            let mut opt = PotiOpt::neu(&stil);
            opt.gedimmt = !aktiv || u.umgangen;
            opt.striche = 9;
            let resp = analog_rack::hardware_poti(
                ui,
                hit,
                mitte,
                poti_r,
                id.with(pid),
                &hilfe,
                info_wert,
                &mut wert_norm,
                b.normiert(b.standard),
                poti_art,
                &opt,
            );
            if aktiv {
                if (wert_norm - gezeigt).abs() > 1e-12 {
                    setzen(e, pid, runden(&b, b.wert(wert_norm)));
                    super::bedient(&ctx, &resp, u.plugin_id, pid, gezeigt, wert_norm);
                } else if resp.dragged() || resp.drag_stopped() {
                    super::bedient(&ctx, &resp, u.plugin_id, pid, gezeigt, gezeigt);
                }
            } else if let Err(grund) = frei {
                resp.on_hover_text(grund);
            }
            let lbl_txt = texte::regler(pid).to_uppercase();
            let val_txt = if !aktiv { "—".to_string() } else { b.text(runden(&b, b.wert(wert_norm))) };
            let p = ui.painter();
            let lbl_y = mitte.y + poti_r + if eng { 6.5 } else { 7.5 };
            analog_rack::siebdruck(p, pos2(feld.center().x, lbl_y), Align2::CENTER_CENTER, &lbl_txt, false, &stil, !aktiv || u.umgangen);
            let k_h = if eng { 12.0 } else { 13.5 };
            let kapsel = Rect::from_center_size(pos2(feld.center().x, (lbl_y + if eng { 10.5 } else { 11.5 }).min(feld.bottom() - k_h * 0.5)), vec2((fb - 6.0).min(74.0), k_h));
            analog_rack::wert_kapsel(p, kapsel, &val_txt, if pid == SCHWELLE && aktiv && !u.umgangen { Some(theme::SIGNAL_ORANGE) } else { None }, &stil);
        }
    };

    regler_reihe(ui, e, y, [SCHWELLE, RATIO, MAKEUP]);
    y += reihe_h + gap;
    if y + reihe_h <= innen.bottom() + 2.0 {
        regler_reihe(ui, e, y, [ATTACK, RELEASE, MIX]);
        y += reihe_h + gap;
    }

    // 4. Untere Hardware-Schalterzeile: Auto Gain, Verzerrung, Limiter, Auto Release
    if y + schalter_h <= innen.bottom() + 4.0 {
        let mut x = innen.left();
        let ag_b = 102.0;
        let ag_r = Rect::from_min_size(pos2(x, y), vec2(ag_b, schalter_h));
        let ag_gezeigt = super::zeigen(&ctx, u.plugin_id, AUTO_GAIN, param(AUTO_GAIN).normiert(wert(e, AUTO_GAIN)));
        let ag_idx = param(AUTO_GAIN).wert(ag_gezeigt).round() as usize;
        if let Some(i) = analog_rack::schaltung_auswahl(ui, ag_r, id.with("auto-gain"), "Kette Auto Gain", &AutoGain::NAMEN, ag_idx, &stil) {
            setzen(e, AUTO_GAIN, i as f64);
            super::bedient(&ctx, &ui.interact(ag_r, id.with("auto-gain-r"), Sense::hover()), u.plugin_id, AUTO_GAIN, ag_gezeigt, param(AUTO_GAIN).normiert(i as f64));
        }
        x += ag_b + gap;
        let vz_b = 96.0;
        let vz_r = Rect::from_min_size(pos2(x, y), vec2(vz_b, schalter_h));
        let vz_gezeigt = super::zeigen(&ctx, u.plugin_id, VERZERRUNG, param(VERZERRUNG).normiert(wert(e, VERZERRUNG)));
        let vz_idx = param(VERZERRUNG).wert(vz_gezeigt).round() as usize;
        if let Some(i) = analog_rack::schaltung_auswahl(ui, vz_r, id.with("verz"), "Kette Verzerrung", &texte::VERZERRUNG_STUFEN, vz_idx, &stil) {
            setzen(e, VERZERRUNG, i as f64);
            super::bedient(&ctx, &ui.interact(vz_r, id.with("verz-r"), Sense::hover()), u.plugin_id, VERZERRUNG, vz_gezeigt, param(VERZERRUNG).normiert(i as f64));
        }
        x += vz_b + gap;
        let lim_b = 64.0;
        let lim_r = Rect::from_min_size(pos2(x, y), vec2(lim_b, schalter_h));
        let lim_g = super::zeigen(&ctx, u.plugin_id, LIMITER, if e.limiter { 1.0 } else { 0.0 });
        let lim_an = lim_g >= 0.5;
        let lim_resp = analog_rack::metall_knopf(ui, lim_r, id.with("lim"), "LIMITER", "Kette Limiter", lim_an, &stil);
        if lim_resp.clicked() {
            let neu = !lim_an;
            setzen(e, LIMITER, if neu { 1.0 } else { 0.0 });
            super::bedient(&ctx, &lim_resp, u.plugin_id, LIMITER, lim_g, if neu { 1.0 } else { 0.0 });
        }
        x += lim_b + gap;
        let ar_r = Rect::from_min_size(pos2(x, y), vec2((innen.right() - x).max(44.0), schalter_h));
        let ar_frei = verfuegbar(e, AUTO_RELEASE).is_ok();
        let ar_g = super::zeigen(&ctx, u.plugin_id, AUTO_RELEASE, if e.auto_release { 1.0 } else { 0.0 });
        let ar_an = ar_frei && ar_g >= 0.5;
        let ar_resp = analog_rack::metall_knopf(ui, ar_r, id.with("ar"), "AUTO REL", "Kette Auto Release", ar_an, &stil);
        if ar_frei && ar_resp.clicked() {
            let neu = !ar_an;
            setzen(e, AUTO_RELEASE, if neu { 1.0 } else { 0.0 });
            super::bedient(&ctx, &ar_resp, u.plugin_id, AUTO_RELEASE, ar_g, if neu { 1.0 } else { 0.0 });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zeiger_skala() {
        assert_eq!(zeiger_stelle(0.0), 1.0);
        assert_eq!(zeiger_stelle(10.0), 0.5);
        assert_eq!(zeiger_stelle(50.0), 0.0);
        assert_eq!(zeiger_stelle(80.0), 0.0);
        assert_eq!(zeiger_stelle(-3.0), 1.0);
        assert_eq!(zeiger_stelle(f32::NAN), 1.0);
        assert!((zeiger_stelle(2.5) - 0.88).abs() < 1e-6);
        // fällt streng, je mehr gemindert wird
        let mut vor = 1.1;
        for i in 0..=100 {
            let s = zeiger_stelle(i as f32 * 0.5);
            assert!(s < vor);
            vor = s;
        }
    }

    #[test]
    fn typ_tabelle() {
        // jeder Typ steht genau einmal in der Tabelle, in der Reihenfolge der Tasten
        for (i, t) in KompTyp::ALLE.into_iter().enumerate() {
            assert_eq!(TYP_REGLER[i].0, t);
            assert_eq!(typ_regler(t), TYP_REGLER[i].1, "{t:?}: Übersicht und Gerät sind sich uneins");
        }
        let mut e = KompEinstellung::default();
        for id in 0..komp_param::ANZAHL {
            if id != komp_param::SC_GAIN {
                assert!(verfuegbar(&e, id).is_ok(), "Digital: {id}");
            }
        }
        e.typ = KompTyp::Klassik;
        for id in [komp_param::KNEE, komp_param::MESSART] {
            assert!(verfuegbar(&e, id).is_err(), "Klassik: {id}");
        }
        for id in [komp_param::SCHWELLE, komp_param::ATTACK, komp_param::RELEASE, komp_param::AUTO_RELEASE] {
            assert!(verfuegbar(&e, id).is_ok(), "Klassik: {id}");
        }
        assert!(verfuegbar(&e, komp_param::KNEE).unwrap_err().contains("Klassik"));
        assert!(verfuegbar(&e, komp_param::MESSART).unwrap_err().contains("„Klar“"));
        e.typ = KompTyp::Gesang;
        assert!(verfuegbar(&e, komp_param::KNEE).is_err());
        assert!(verfuegbar(&e, komp_param::ATTACK).is_ok());
        e.typ = KompTyp::Punch;
        // Gain des Sidechain-Filters nur bei Glocke und Höhen-Shelf
        assert!(verfuegbar(&e, komp_param::SC_GAIN).is_err());
        e.sc_filter_typ = ScFilterTyp::Glocke;
        assert!(verfuegbar(&e, komp_param::SC_GAIN).is_ok());
    }

    #[test]
    fn runden_und_eingabe() {
        let db = param(komp_param::SCHWELLE);
        assert_eq!(runden(&db, -12.3456), -12.3);
        assert_eq!(runden(&db, -80.0), -50.0);
        let ms = param(komp_param::RELEASE);
        assert_eq!(runden(&ms, 53.26), 53.3);
        assert_eq!(runden(&ms, 1234.4), 1234.0);
        let ratio = param(komp_param::RATIO);
        assert_eq!(runden(&ratio, 4.04), 4.0);
        assert_eq!(runden(&ratio, 12.3), 12.5);
        let hz = param(komp_param::SC_FREQUENZ);
        assert_eq!(runden(&hz, 1234.0), 1230.0);
        assert_eq!(runden(&hz, 87.26), 87.3);
        assert_eq!(eingabe_lesen(&db, "−12,5 dB"), Some(-12.5));
        assert_eq!(eingabe_lesen(&db, "-30"), Some(-30.0));
        assert_eq!(eingabe_lesen(&db, "7"), Some(0.0));
        assert_eq!(eingabe_lesen(&db, "abc"), None);
        assert_eq!(eingabe_lesen(&db, ""), None);
        assert_eq!(eingabe_lesen(&ms, "2 s"), Some(2000.0));
        assert_eq!(eingabe_lesen(&ms, "120 ms"), Some(120.0));
        assert_eq!(eingabe_lesen(&hz, "1,5k"), Some(1500.0));
        assert_eq!(eingabe_lesen(&hz, "2 kHz"), Some(2000.0));
        assert_eq!(eingabe_lesen(&ratio, "4:1"), Some(4.0));
        assert_eq!(eingabe_lesen(&param(komp_param::MIX), "50 %"), Some(0.5));
        assert_eq!(skalenzahl(-20.0), "−20");
        assert_eq!(skalenzahl(1.4), "1,4");
        assert_eq!(skalenzahl(2000.0), "2k");
        assert_eq!(skalenzahl(0.0), "0");
    }

    #[test]
    fn skala_aus_dem_reglerweg() {
        // die Stützpunkte des Modells sind die Zahlen am Regler
        let m = marken_aus_weg(&param(komp_param::RATIO));
        let texte: Vec<&str> = m.iter().map(|m| m.text.as_str()).collect();
        assert_eq!(texte, ["1", "1,4", "2", "3", "5", "8", "12", "20", "30"]);
        assert_eq!(m[4].stelle, 0.5);
        let m = marken_aus_weg(&param(komp_param::RELEASE));
        assert_eq!(m.last().unwrap().text, "5k");
        assert_eq!(m[0].text, "5");
    }
}
