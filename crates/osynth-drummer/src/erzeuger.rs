//! Der Erzeuger: aus Einstellungen wird ein Muster.
//!
//! ## Wie ein Schlag entsteht
//! Die Stil-Daten ([`crate::stile`]) geben jedem möglichen Schlag eine Stufe 0…9.
//! Jeder Schlag bekommt daraus eine feste **Schwelle** zwischen 0 und 1; wo genau
//! sie um ihre Stufe herum liegt, bestimmt die Saat. Die Schwellen einer Spur
//! werden dabei gleichmäßig verteilt, damit sie sich nirgends häufen. Der Schlag spielt, sobald
//! die Dichte seiner Gruppe die Schwelle erreicht. Die Schwelle hängt nicht vom
//! Feld ab. Daraus folgt:
//!
//! - **Stetig:** Eine kleine Bewegung am Feld überschreitet nur wenige Schwellen.
//! - **Mehr „komplex“ nimmt nie Schläge weg**, mehr „laut“ macht nie leiser.
//! - **Gleiche Einstellungen, gleiches Muster:** Es gibt keinen Würfel, der
//!   mitläuft; jede Stelle fragt ihren Wert aus der Saat ab.
//!
//! Dasselbe Prinzip gilt für Spuren, die erst ab einer Lautstärke mitspielen, für
//! Fills (wie oft, wie groß) und für die kleinen Unterschiede im Anschlag.
//!
//! ## Abwechslung über die Takte
//! Das Gerüst (Stufe 0) steht in jedem Takt so, wie die Stil-Daten es schreiben
//! (ein oder zwei Takte lang). Was das Feld dazuholt, wiederholt sich alle vier
//! Takte (Stufen 1 bis 7) oder alle acht (ab Stufe 8): Innerhalb von vier Takten
//! hat jeder Takt eigene Schwellen, die Takte unterscheiden sich also dort leicht,
//! wo das Feld gerade eine Stufe durchquert.

use std::fmt;

use crate::einstellungen::DrummerEinstellungen;
use crate::stile::{FillFigur, Spur, SpurArt, lies};
use crate::typen::{DrumMuster, Gruppe, Rolle, Step, Taktart, Zeile};
use crate::zufall::{einheit, wahl};

/// Längstes Muster in Takten. Längere Anfragen werden auf diesen Wert gekürzt.
pub const MAX_TAKTE: u32 = 64;

// Zwecke für die Zufallsquelle: jede Entscheidung fragt ihre eigene Stelle ab.
pub(crate) const ZWECK_GRUNDMUSTER: u64 = 1;
const ZWECK_STUFE: u64 = 2;
const ZWECK_LAUT: u64 = 3;
const ZWECK_ANSCHLAG: u64 = 4;
const ZWECK_FILL_OB: u64 = 5;
const ZWECK_FILL_GROESSE: u64 = 6;
const ZWECK_FILL_FIGUR: u64 = 7;
const ZWECK_FILL_STUFE: u64 = 8;

/// Rollen, die ein Fill im Bereich des Fills ersetzt. Kick und Hats spielen weiter
/// (außer die Figur verlangt eine Kick-Pause).
const FILL_ERSETZT: [Rolle; 7] = [
    Rolle::Snare,
    Rolle::Clap,
    Rolle::Rim,
    Rolle::TomTief,
    Rolle::TomHoch,
    Rolle::Shaker,
    Rolle::Perc,
];

/// Warum kein Muster entstehen konnte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrummerFehler {
    /// Der Drummer spielt nur Taktarten mit Vierteln als Zählzeit, 2/4 bis 7/4.
    TaktartNichtUnterstuetzt(Taktart),
}

impl fmt::Display for DrummerFehler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DrummerFehler::TaktartNichtUnterstuetzt(t) => write!(
                f,
                "Der Drummer spielt die Taktart {t} nicht (möglich sind 2/4 bis 7/4)."
            ),
        }
    }
}

impl std::error::Error for DrummerFehler {}

/// Erzeugt das Muster zu den Einstellungen.
///
/// `takte` ist die Länge (1…[`MAX_TAKTE`], Werte außerhalb werden begrenzt).
/// Gleiche Eingaben ergeben immer dasselbe Muster. Ein längeres Muster beginnt mit
/// denselben Takten wie ein kürzeres. Phrasen zählen ab dem ersten Takt des Musters.
pub fn erzeuge(
    einstellungen: &DrummerEinstellungen,
    takte: u32,
    taktart: Taktart,
) -> Result<DrumMuster, DrummerFehler> {
    if !taktart.unterstuetzt() {
        return Err(DrummerFehler::TaktartNichtUnterstuetzt(taktart));
    }
    let e = einstellungen.bereinigt();
    let takte = takte.clamp(1, MAX_TAKTE);
    let daten = e.stil.daten();
    let gm_index = e.grundmuster_index();
    let grundmuster = &daten.grundmuster[gm_index];

    let mut bau = Bau::neu(&e, takte, taktart, daten.schrittweite.steps_je_viertel() as usize);
    for (spur_index, spur) in grundmuster.spuren.iter().enumerate() {
        bau.spur_schreiben(gm_index, spur_index, spur);
    }
    bau.becken_schreiben();
    bau.fills_schreiben(daten.fills);
    bau.hats_bereinigen();

    let zeilen = daten
        .rollen()
        .into_iter()
        .filter(|r| e.gruppe(r.gruppe()).an)
        .map(|rolle| Zeile {
            rolle,
            steps: std::mem::take(&mut bau.zeilen[rolle as usize]),
        })
        .collect();

    Ok(DrumMuster {
        takte,
        taktart,
        schrittweite: daten.schrittweite,
        steps_je_takt: bau.steps_je_takt,
        swing: e.swing,
        zeilen,
    })
}

/// Arbeitsstand während des Erzeugens: alle Rollen auf dem Raster.
struct Bau<'a> {
    e: &'a DrummerEinstellungen,
    takte: usize,
    zaehler: usize,
    /// Steps je Viertel.
    je_viertel: usize,
    steps_je_takt: usize,
    zeilen: Vec<Vec<Step>>,
}

impl<'a> Bau<'a> {
    fn neu(e: &'a DrummerEinstellungen, takte: u32, taktart: Taktart, je_viertel: usize) -> Self {
        let zaehler = taktart.zaehler as usize;
        let steps_je_takt = zaehler * je_viertel;
        let takte = takte as usize;
        Bau {
            e,
            takte,
            zaehler,
            je_viertel,
            steps_je_takt,
            zeilen: vec![vec![Step::AUS; takte * steps_je_takt]; Rolle::ALLE.len()],
        }
    }

    /// Dichte einer Gruppe 0…1: Feld „komplex“ plus Regler der Gruppe.
    fn dichte(&self, gruppe: Gruppe) -> f32 {
        (self.e.komplex + self.e.gruppe(gruppe).menge - 0.5).clamp(0.0, 1.0)
    }

    fn setze(&mut self, rolle: Rolle, index: usize, anschlag: u8) {
        let step = &mut self.zeilen[rolle as usize][index];
        if !step.an || step.anschlag < anschlag {
            *step = Step::an(anschlag);
        }
    }

    fn loesche(&mut self, rolle: Rolle, index: usize) {
        self.zeilen[rolle as usize][index] = Step::AUS;
    }

    /// Schreibt eine Spur des Grundmusters über alle Takte.
    fn spur_schreiben(&mut self, gm_index: usize, spur_index: usize, spur: &Spur) {
        let gruppe = spur.rolle.gruppe();
        if !self.e.gruppe(gruppe).an {
            return;
        }
        let dichte_gruppe = self.dichte(gruppe);
        let dichte = match spur.art {
            SpurArt::Haupt | SpurArt::Roll => dichte_gruppe,
            // Ghost-Notes hängen am eigenen Regler; das Feld holt weitere dazu.
            SpurArt::Ghost => self.e.ghosts * (0.35 + 0.65 * dichte_gruppe),
        };
        let stufen = lies(spur.stufen);
        let betont = lies(spur.betont);
        let saat = self.e.saat;
        let ort = [gm_index as u64, spur_index as u64];

        for takt in 0..self.takte {
            let stufen_takt = &stufen[takt % stufen.len()];
            let betont_takt = betont.get(takt % betont.len().max(1));
            let aufl = stufen_takt.len();
            let je_viertel_daten = (aufl / 4).max(1);
            // Ein Roll kommt als Ganzes: alle Schläge einer Zählzeit teilen eine Schwelle.
            let platz = |i: usize| match spur.art {
                SpurArt::Roll => (i / je_viertel_daten) as u64,
                _ => i as u64,
            };
            let plaetze = |stufe: Option<u8>| -> Vec<u64> {
                stufen_takt
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| s.is_some() && (stufe.is_none() || **s == stufe))
                    .map(|(i, _)| platz(i))
                    .collect()
            };
            // Lage jedes Schlags im Bereich seiner Stufe (0…1), gleichmäßig verteilt.
            let lagen_stufe: Vec<Vec<(u64, f32)>> = (0..=9u8)
                .map(|stufe| {
                    gleichmaessig(&plaetze(Some(stufe)), |p| {
                        let klasse = takt_klasse(takt, stufe);
                        einheit(saat, &[ZWECK_STUFE, ort[0], ort[1], klasse, u64::from(stufe), p])
                    })
                })
                .collect();
            let lagen_laut = gleichmaessig(&plaetze(None), |p| {
                einheit(saat, &[ZWECK_LAUT, ort[0], ort[1], takt as u64 % 4, p])
            });

            for (i, stufe) in stufen_takt.iter().enumerate() {
                let Some(stufe) = *stufe else { continue };
                if stufe > 0 {
                    // Die Schwellen einer Stufe streuen um ± eine Stufe. So kommen ihre
                    // Schläge nach und nach, und benachbarte Stufen greifen ineinander.
                    // Bei Dichte 0 spielt nur das Gerüst, bei 1 alles.
                    let lage = lage_von(&lagen_stufe[stufe as usize], platz(i));
                    let schwelle = (f32::from(stufe) - 0.95 + 1.9 * lage) / 10.0;
                    if dichte < schwelle {
                        continue;
                    }
                }
                if spur.ab_laut > 0.0 {
                    // Die Schläge der Spur kommen über einen Bereich von 0,3 um
                    // `ab_laut` nach und nach dazu; ganz laut sind alle da.
                    let von = (spur.ab_laut - 0.15).max(0.02);
                    let bis = (spur.ab_laut + 0.15).min(0.98);
                    let schwelle = von + lage_von(&lagen_laut, platz(i)) * (bis - von);
                    if self.e.laut < schwelle {
                        continue;
                    }
                }
                let betonung = betont_takt.and_then(|b| b.get(i).copied().flatten());
                for step in self.ziele(aufl, i) {
                    let akzent = match betonung {
                        Some(b) => (f32::from(b) + 1.0) / 10.0,
                        None => self.akzent_ohne_angabe(spur.art, stufe, step),
                    };
                    let index = takt * self.steps_je_takt + step;
                    let anschlag = self.anschlag(spur.art, akzent, spur.rolle, index);
                    self.setze(spur.rolle, index, anschlag);
                }
            }
        }
    }

    /// Steps im Takt, auf die Platz `i` einer Spur mit `aufl` Plätzen je 4/4-Takt
    /// fällt. In 4/4 ist das genau einer. Kürzere Takte schneiden ab, längere
    /// setzen den 4/4-Takt von vorn fort.
    fn ziele(&self, aufl: usize, i: usize) -> impl Iterator<Item = usize> + use<> {
        let je_viertel_daten = (aufl / 4).max(1);
        let viertel = i / je_viertel_daten;
        let rest = i % je_viertel_daten;
        let je_viertel = self.je_viertel;
        let passt = (rest * je_viertel).is_multiple_of(je_viertel_daten);
        let versatz = rest * je_viertel / je_viertel_daten;
        (0..self.zaehler)
            .filter(move |z| passt && z % 4 == viertel)
            .map(move |z| z * je_viertel + versatz)
    }

    fn akzent_ohne_angabe(&self, art: SpurArt, stufe: u8, step: usize) -> f32 {
        match art {
            SpurArt::Ghost => 0.5,
            _ => {
                let auf_zaehlzeit = step.is_multiple_of(self.je_viertel);
                let basis = if auf_zaehlzeit { 1.0 } else { 0.85 };
                basis - 0.04 * f32::from(stufe)
            }
        }
    }

    /// Anschlag 1…127 aus Betonung (0…1) und Feld „laut“. Steigt mit „laut“.
    fn anschlag(&self, art: SpurArt, akzent: f32, rolle: Rolle, index: usize) -> u8 {
        let laut = self.e.laut;
        let u = einheit(self.e.saat, &[ZWECK_ANSCHLAG, rolle as u64, index as u64]);
        // Kleine feste Unterschiede von Schlag zu Schlag; die Kick bleibt gleichmäßiger.
        let streuung = if rolle == Rolle::Kick { 4.0 } else { 8.0 };
        let wert = match art {
            SpurArt::Ghost => 16.0 + 16.0 * akzent + 22.0 * laut + (u - 0.5) * 6.0,
            _ => {
                let leise = 32.0 + 43.0 * akzent;
                let voll = 62.0 + 65.0 * akzent;
                leise + (voll - leise) * laut + (u - 0.5) * streuung
            }
        };
        wert.round().clamp(1.0, 127.0) as u8
    }

    /// Becken am Anfang großer Abschnitte, wenn es laut genug ist.
    fn becken_schreiben(&mut self) {
        if !self.e.hats.an {
            return;
        }
        let phrase = self.e.fills.phrase.takte() as usize;
        for takt in (0..self.takte).step_by(phrase) {
            let ab_laut = if takt % 16 == 0 {
                0.6
            } else if takt % 8 == 0 {
                0.75
            } else {
                0.9
            };
            if self.e.laut >= ab_laut {
                let index = takt * self.steps_je_takt;
                let anschlag = self.anschlag(SpurArt::Haupt, 0.95, Rolle::Becken, index);
                self.setze(Rolle::Becken, index, anschlag);
            }
        }
    }

    /// Fills in den letzten Takt von Phrasen schreiben.
    fn fills_schreiben(&mut self, figuren: &[FillFigur]) {
        let fills = self.e.fills;
        if fills.haeufigkeit <= 0.0 {
            return;
        }
        let phrase = fills.phrase.takte() as usize;
        let saat = self.e.saat;
        // Nur Figuren, von denen bei den eingeschalteten Gruppen etwas zu hören ist.
        let moeglich: Vec<&FillFigur> = figuren
            .iter()
            .filter(|fi| fi.spuren.iter().any(|s| self.e.gruppe(s.rolle.gruppe()).an))
            .collect();
        if moeglich.is_empty() {
            return;
        }

        for takt in 0..self.takte {
            let ende = takt + 1;
            if ende % phrase != 0 {
                continue;
            }
            let nummer = (ende / phrase) as u64;
            // Große Abschnitte bekommen zuerst ein Fill.
            let basis = if ende % 16 == 0 {
                0.1
            } else if ende % 8 == 0 {
                0.3
            } else {
                0.6
            };
            let schwelle = basis + (einheit(saat, &[ZWECK_FILL_OB, nummer]) - 0.5) * 0.2;
            if fills.haeufigkeit < schwelle {
                continue;
            }

            // Größe: halbe Zählzeit, eine, zwei oder vier Zählzeiten.
            let u = einheit(saat, &[ZWECK_FILL_GROESSE, nummer]);
            let groesse = (fills.groesse + (u - 0.5) * 0.2).clamp(0.0, 0.999);
            let laengen = [
                self.je_viertel / 2,
                self.je_viertel,
                2 * self.je_viertel,
                4 * self.je_viertel,
            ];
            let laenge = laengen[(groesse * 4.0) as usize].min(self.steps_je_takt);
            let figur = moeglich[wahl(saat, &[ZWECK_FILL_FIGUR, nummer], moeglich.len())];
            self.fill_schreiben(takt, laenge, figur);
        }
    }

    fn fill_schreiben(&mut self, takt: usize, laenge: usize, figur: &FillFigur) {
        let takt_anfang = takt * self.steps_je_takt;
        let ab = self.steps_je_takt - laenge;

        for rolle in FILL_ERSETZT {
            for step in ab..self.steps_je_takt {
                self.loesche(rolle, takt_anfang + step);
            }
        }
        if figur.kick_pause {
            let pause = laenge.min(2 * self.je_viertel);
            for step in self.steps_je_takt - pause..self.steps_je_takt {
                self.loesche(Rolle::Kick, takt_anfang + step);
            }
        }

        let achtel = (self.je_viertel / 2).max(1);
        for spur in figur.spuren {
            let gruppe = spur.rolle.gruppe();
            if !self.e.gruppe(gruppe).an {
                continue;
            }
            let dichte = self.dichte(gruppe);
            let Some(schlaege) = lies(spur.schlaege).into_iter().next() else {
                continue;
            };
            let aufl = schlaege.len();
            for (i, betonung) in schlaege.iter().enumerate() {
                let Some(betonung) = *betonung else { continue };
                // Die Figur wird am Taktende ausgerichtet.
                let vom_ende = (aufl - i) * 4 * self.je_viertel;
                if !vom_ende.is_multiple_of(aufl) {
                    continue;
                }
                let vom_ende = vom_ende / aufl;
                if vom_ende > laenge {
                    continue;
                }
                let step = self.steps_je_takt - vom_ende;
                // Schläge zwischen den Achteln kommen erst mit mehr Dichte dazu.
                if !step.is_multiple_of(achtel) && betonung < 8 {
                    let u = einheit(
                        self.e.saat,
                        &[ZWECK_FILL_STUFE, takt as u64, spur.rolle as u64, step as u64],
                    );
                    if dichte < 0.05 + 0.35 * u {
                        continue;
                    }
                }
                let akzent = 0.4 + 0.6 * f32::from(betonung) / 9.0;
                let index = takt_anfang + step;
                let anschlag = self.anschlag(SpurArt::Haupt, akzent, spur.rolle, index);
                self.setze(spur.rolle, index, anschlag);
            }
        }
    }

    /// Eine offene Hat ersetzt die geschlossene auf demselben Step (ein Becken kann
    /// nicht gleichzeitig offen und zu sein). Sie übernimmt den lauteren Anschlag.
    fn hats_bereinigen(&mut self) {
        for index in 0..self.takte * self.steps_je_takt {
            let zu = self.zeilen[Rolle::HatZu as usize][index];
            let offen = self.zeilen[Rolle::HatOffen as usize][index];
            if zu.an && offen.an {
                self.zeilen[Rolle::HatOffen as usize][index] =
                    Step::an(offen.anschlag.max(zu.anschlag));
                self.loesche(Rolle::HatZu, index);
            }
        }
    }
}

/// Verteilt Plätze gleichmäßig über 0…1: Die Saat bestimmt die Reihenfolge, jeder
/// Platz bekommt sein eigenes Fach. So häufen sich die Schwellen nirgends, und
/// eine kleine Bewegung am Feld überschreitet nie viele auf einmal.
fn gleichmaessig(plaetze: &[u64], wert: impl Fn(u64) -> f32) -> Vec<(u64, f32)> {
    let mut eindeutig = plaetze.to_vec();
    eindeutig.sort_unstable();
    eindeutig.dedup();
    let mut mit_wert: Vec<(u64, f32)> = eindeutig.into_iter().map(|p| (p, wert(p))).collect();
    mit_wert.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
    let anzahl = mit_wert.len() as f32;
    mit_wert
        .into_iter()
        .enumerate()
        .map(|(rang, (p, u))| (p, (rang as f32 + u) / anzahl))
        .collect()
}

fn lage_von(lagen: &[(u64, f32)], platz: u64) -> f32 {
    lagen
        .iter()
        .find(|(p, _)| *p == platz)
        .map_or(0.5, |(_, lage)| *lage)
}

/// Welche Takte sich eine Schwelle teilen (siehe Modulbeschreibung).
fn takt_klasse(takt: usize, stufe: u8) -> u64 {
    let periode = match stufe {
        0..=7 => 4,
        _ => 8,
    };
    (takt % periode) as u64
}
