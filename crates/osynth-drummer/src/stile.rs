//! Die Stile als Daten.
//!
//! ## Schreibweise einer Spur
//! Eine Spur beschreibt ein Instrument über einen oder mehrere Takte in 4/4. Je Takt
//! stehen 16 Zeichen (Sechzehntel) oder 32 Zeichen (Zweiunddreißigstel); Leerzeichen
//! trennen nur die Zählzeiten fürs Auge, `|` trennt Takte. Eine Spur mit weniger
//! Takten als das Grundmuster wiederholt sich.
//!
//! - `.` kein Schlag.
//! - `0` Schlag gehört zum Gerüst und ist immer da.
//! - `1`…`9` Schlag kommt dazu, sobald die Dichte der Gruppe (Feld „komplex“ plus
//!   Regler der Gruppe) etwa ein Zehntel der Ziffer erreicht. `3` kommt also früh,
//!   `8` erst weit rechts im Feld. Die Saat verschiebt jeden Schlag um bis zu eine
//!   Stufe, damit die Schläge einzeln und nicht alle auf einmal kommen.
//!
//! `betont` hat dieselbe Form und gibt je Schlag die Betonung an (`9` voll, `1`
//! sehr leicht). Ohne Angabe sind Schläge auf der Zählzeit voll und spätere Stufen
//! etwas leichter. `ab_laut` lässt eine Spur erst ab dieser Stelle im Feld „laut“
//! mitspielen (offene Hats, Ride, Snare unter dem Clap).
//!
//! ## Fills
//! Eine Fill-Figur beschreibt den letzten Takt einer Phrase. Die Ziffern sind hier
//! die Betonung (`1`…`9`, meist ansteigend). Gespielt wird nur das Ende der Figur,
//! so lang wie der Regler „Größe“ es will.

use crate::einstellungen::{Stil, TempoBereich};
use crate::klang::KitArt;
use crate::typen::{Rolle, Schrittweite};

use Rolle::*;

/// Art einer Spur.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpurArt {
    /// Normale Schläge.
    Haupt,
    /// Leise Zwischenschläge. Ihre Dichte hängt am Regler „Ghosts“.
    Ghost,
    /// Wirbel (z. B. Hat-Roll): Alle Schläge einer Zählzeit kommen gemeinsam.
    Roll,
}

/// Eine Spur eines Grundmusters (siehe Modulbeschreibung).
#[derive(Clone, Copy, Debug)]
pub struct Spur {
    pub rolle: Rolle,
    pub art: SpurArt,
    pub stufen: &'static str,
    pub betont: &'static str,
    pub ab_laut: f32,
}

impl Spur {
    const fn betont(self, betont: &'static str) -> Spur {
        Spur { betont, ..self }
    }

    const fn ab_laut(self, ab_laut: f32) -> Spur {
        Spur { ab_laut, ..self }
    }
}

const fn h(rolle: Rolle, stufen: &'static str) -> Spur {
    Spur {
        rolle,
        art: SpurArt::Haupt,
        stufen,
        betont: "",
        ab_laut: 0.0,
    }
}

const fn ghost(rolle: Rolle, stufen: &'static str) -> Spur {
    Spur {
        art: SpurArt::Ghost,
        ..h(rolle, stufen)
    }
}

const fn roll(rolle: Rolle, stufen: &'static str) -> Spur {
    Spur {
        art: SpurArt::Roll,
        ..h(rolle, stufen)
    }
}

/// Ein Grundmuster: das Gerüst eines Stils samt allem, was das Feld dazuholen kann.
#[derive(Clone, Copy, Debug)]
pub struct Grundmuster {
    pub name: &'static str,
    pub spuren: &'static [Spur],
}

/// Eine Zeile einer Fill-Figur.
#[derive(Clone, Copy, Debug)]
pub struct FillSpur {
    pub rolle: Rolle,
    pub schlaege: &'static str,
}

const fn f(rolle: Rolle, schlaege: &'static str) -> FillSpur {
    FillSpur { rolle, schlaege }
}

/// Eine Fill-Figur für den letzten Takt einer Phrase.
#[derive(Clone, Copy, Debug)]
pub struct FillFigur {
    pub name: &'static str,
    pub spuren: &'static [FillSpur],
    /// Die Kick setzt im Fill aus (höchstens die letzten zwei Zählzeiten).
    pub kick_pause: bool,
}

/// Alles, was einen Stil ausmacht.
#[derive(Clone, Copy, Debug)]
pub struct StilDaten {
    pub stil: Stil,
    pub name: &'static str,
    pub beschreibung: &'static str,
    pub tempo: TempoBereich,
    pub schrittweite: Schrittweite,
    pub swing: f32,
    pub kit: KitArt,
    pub grundmuster: &'static [Grundmuster],
    pub fills: &'static [FillFigur],
}

impl StilDaten {
    /// Rollen, die der Stil spielen kann (Grundmuster, Fills und das Becken am
    /// Phrasenanfang), in der Reihenfolge von [`Rolle::ALLE`].
    pub fn rollen(&self) -> Vec<Rolle> {
        Rolle::ALLE
            .into_iter()
            .filter(|&r| {
                r == Becken
                    || self
                        .grundmuster
                        .iter()
                        .any(|g| g.spuren.iter().any(|s| s.rolle == r))
                    || self
                        .fills
                        .iter()
                        .any(|fi| fi.spuren.iter().any(|s| s.rolle == r))
            })
            .collect()
    }
}

/// Liest eine Spur: je Takt eine Liste, je Platz die Ziffer oder `None`.
pub(crate) fn lies(text: &str) -> Vec<Vec<Option<u8>>> {
    text.split('|')
        .map(|takt| {
            takt.chars()
                .filter(|c| !c.is_whitespace())
                .map(|c| c.to_digit(10).map(|d| d as u8))
                .collect()
        })
        .collect()
}

pub(crate) fn daten(stil: Stil) -> &'static StilDaten {
    match stil {
        Stil::House => &HOUSE,
        Stil::TechHouse => &TECH_HOUSE,
        Stil::Techno => &TECHNO,
        Stil::Trap => &TRAP,
        Stil::DrumAndBass => &DRUM_AND_BASS,
        Stil::UkGarage => &UK_GARAGE,
        Stil::HipHop => &HIP_HOP,
        Stil::Electro => &ELECTRO,
    }
}

const fn tempo(von: f32, bis: f32, typisch: f32) -> TempoBereich {
    TempoBereich { von, bis, typisch }
}

// Bausteine, die mehrere Stile gleich schreiben.
const ZWEI_UND_VIER: &str = ".... 0... .... 0...";
const OFFBEAT: &str = "..0. ..0. ..0. ..0.";
const ACHTEL: &str = "0.0. 0.0. 0.0. 0.0.";

// ---------------------------------------------------------------------------
// House
// ---------------------------------------------------------------------------

static HOUSE: StilDaten = StilDaten {
    stil: Stil::House,
    name: "House",
    beschreibung: "Kick auf jeder Zählzeit, Clap auf 2 und 4, Hats im Off.",
    tempo: tempo(118.0, 128.0, 124.0),
    schrittweite: Schrittweite::Sechzehntel,
    swing: 0.12,
    kit: KitArt::Druck,
    grundmuster: &[
        Grundmuster {
            name: "Klassisch",
            spuren: &[
                h(Kick, "0... 0... 0... 0.7."),
                h(Clap, ZWEI_UND_VIER),
                h(Snare, ZWEI_UND_VIER).ab_laut(0.7),
                ghost(Snare, "...5 ..3. .4.. ..2."),
                h(HatZu, "5807 5907 5807 5907").betont("4395 4395 4395 4395"),
                h(HatOffen, OFFBEAT).ab_laut(0.45).betont("..8. ..8. ..8. ..9."),
                h(Ride, ACHTEL).ab_laut(0.85).betont("5.8. 5.8. 5.8. 5.8."),
                h(Shaker, "2436 2436 2436 2436").betont("6384 6384 6384 6384"),
                h(Rim, "...4 ..5. ..6. ...."),
                h(Perc, ".7.. .... .7.. ...8"),
            ],
        },
        Grundmuster {
            name: "Deep",
            spuren: &[
                h(Kick, "0... 0... 0... 0... | 0... 0... 0... 0.6."),
                h(Clap, ZWEI_UND_VIER),
                h(Rim, "..4. ...3 .5.. ..6. | ..4. ...3 .5.. 6..7"),
                ghost(Snare, ".... ...3 .... .5.2 | .... ...3 .6.. .5.2"),
                h(HatZu, "4.06 4.06 4.06 4.06").betont("3.84 3.84 3.84 3.84"),
                h(HatOffen, OFFBEAT).ab_laut(0.55),
                h(Ride, ACHTEL).ab_laut(0.9).betont("5.8. 5.8. 5.8. 5.8."),
                h(Shaker, "1537 1537 1537 1537").betont("5283 5283 5283 5283"),
                h(Perc, "...6 .... ..7. .8.. | .7.6 .... ..7. ...."),
            ],
        },
        Grundmuster {
            name: "Jackin",
            spuren: &[
                h(Kick, "0... 0..6 0... 0.5."),
                h(Clap, ".... 0... .... 0..7"),
                h(Snare, ZWEI_UND_VIER).ab_laut(0.6),
                ghost(Snare, ".4.. ..5. .3.. ..62"),
                h(HatZu, "2703 2803 2703 2803").betont("5394 5394 5394 5394"),
                h(HatOffen, OFFBEAT).ab_laut(0.35),
                h(Rim, "..5. .4.. ...5 .6.."),
                h(TomTief, ".... ...7 .... ..8."),
                h(Shaker, "4.6. 4.6. 4.6. 4.6."),
            ],
        },
    ],
    fills: &[
        FillFigur {
            name: "Snare-Wirbel",
            spuren: &[f(Snare, "2.3. 4.5. 6.67 7889")],
            kick_pause: false,
        },
        FillFigur {
            name: "Clap-Auftakt",
            spuren: &[f(Clap, ".... .... 5..6 .7.9"), f(Snare, ".... .... .... 6.78")],
            kick_pause: true,
        },
        FillFigur {
            name: "Toms",
            spuren: &[
                f(TomHoch, "6..6 ..6. 7..7 ...."),
                f(TomTief, ".... 5..5 .... 7.89"),
                f(Snare, ".... .... .... ...8"),
            ],
            kick_pause: false,
        },
    ],
};

// ---------------------------------------------------------------------------
// Tech House
// ---------------------------------------------------------------------------

static TECH_HOUSE: StilDaten = StilDaten {
    stil: Stil::TechHouse,
    name: "Tech House",
    beschreibung: "Gerade Kick mit Clap, dazu rollende Toms, Rim und geshuffelte Hats.",
    tempo: tempo(122.0, 128.0, 125.0),
    schrittweite: Schrittweite::Sechzehntel,
    swing: 0.2,
    kit: KitArt::Druck,
    grundmuster: &[
        Grundmuster {
            name: "Groove",
            spuren: &[
                h(Kick, "0... 0... 0... 0..7"),
                h(Clap, ZWEI_UND_VIER),
                ghost(Snare, "...3 .... .5.4 ..2."),
                h(HatZu, "3701 3801 3701 3801").betont("4293 4293 4293 4293"),
                h(HatOffen, OFFBEAT).ab_laut(0.3),
                h(Ride, ACHTEL).ab_laut(0.9).betont("5.8. 5.8. 5.8. 5.8."),
                h(Rim, "..2. .2.. 4..2 .5.."),
                h(TomTief, "...5 .... ...6 ..7."),
                h(Shaker, "4656 4858 4656 4858").betont("6384 6384 6384 6384"),
                h(Perc, ".6.. ..6. .... .7.8"),
            ],
        },
        Grundmuster {
            name: "Rollend",
            spuren: &[
                h(Kick, "0... 0... 0... 0... | 0... 0... 0... 0.6."),
                h(Clap, ZWEI_UND_VIER),
                h(Snare, ".... .... .... ...5 | .... .... .... .6.5"),
                ghost(Snare, "..4. ...3 .5.. ...."),
                h(HatZu, "2601 2701 2601 2701").betont("5294 5294 5294 5294"),
                h(HatOffen, OFFBEAT).ab_laut(0.4),
                h(TomTief, "..3. ...4 ..3. .5.. | ..3. ...4 ..3. .5.6"),
                h(TomHoch, ".... .6.. .... ...7"),
                h(Perc, "...4 ..5. .4.. ..5."),
                h(Shaker, "3858 3959 3858 3959").betont("6384 6384 6384 6384"),
            ],
        },
        Grundmuster {
            name: "Minimal",
            spuren: &[
                h(Kick, "0... 0... 0... 0.7."),
                h(Clap, ZWEI_UND_VIER),
                ghost(Snare, ".... ...4 .... ..3."),
                h(HatZu, "6.03 6.03 6.03 6.03").betont("3.94 3.94 3.94 3.94"),
                h(HatOffen, OFFBEAT).ab_laut(0.5),
                h(Rim, "...2 ..3. ...2 .4.5"),
                h(Perc, ".5.. .... .5.6 ...."),
                h(Shaker, "4.7. 4.7. 4.7. 4.7."),
                h(TomTief, ".... ..7. .... ...7"),
            ],
        },
    ],
    fills: &[
        FillFigur {
            name: "Snare-Wirbel",
            spuren: &[f(Snare, "2.3. 4.5. 6.67 7889")],
            kick_pause: false,
        },
        FillFigur {
            name: "Tom-Lauf",
            spuren: &[
                f(TomTief, "5.5. 6.6. 6.67 7.89"),
                f(TomHoch, ".... ...6 .... .8.."),
            ],
            kick_pause: false,
        },
        FillFigur {
            name: "Pause mit Clap",
            spuren: &[f(Clap, ".... .... ..6. 7.99")],
            kick_pause: true,
        },
        FillFigur {
            name: "Rim-Lauf",
            spuren: &[f(Rim, "..4. 5.5. 6.66 7788")],
            kick_pause: false,
        },
    ],
};

// ---------------------------------------------------------------------------
// Techno
// ---------------------------------------------------------------------------

static TECHNO: StilDaten = StilDaten {
    stil: Stil::Techno,
    name: "Techno",
    beschreibung: "Harte gerade Kick, Hats im Off und in Sechzehnteln, sparsame Claps, Ride wenn es laut wird.",
    tempo: tempo(128.0, 140.0, 132.0),
    schrittweite: Schrittweite::Sechzehntel,
    swing: 0.0,
    kit: KitArt::Hart,
    grundmuster: &[
        Grundmuster {
            name: "Gerade",
            spuren: &[
                h(Kick, "0... 0... 0... 0... | 0... 0... 0... 0..7"),
                h(HatZu, "3704 3804 3704 3804").betont("5394 5394 5394 5394"),
                h(HatOffen, OFFBEAT).ab_laut(0.35),
                h(Clap, ".... 2... .... 2..."),
                ghost(Snare, ".... ...5 .... .6.3"),
                h(Ride, ACHTEL).ab_laut(0.75).betont("5.8. 5.8. 5.8. 5.8."),
                h(Rim, "...4 ..4. .5.. 4..6"),
                h(TomTief, "..6. .... ..7. ...6"),
                h(Perc, ".6.. .7.. .6.. .7.8"),
            ],
        },
        Grundmuster {
            name: "Treibend",
            spuren: &[
                h(Kick, "0... 0... 0... 0..8"),
                h(Clap, ZWEI_UND_VIER),
                h(Snare, ZWEI_UND_VIER).ab_laut(0.75),
                ghost(Snare, "...4 .... ...4 ..5."),
                h(HatZu, "2301 2401 2301 2401").betont("6395 6395 6395 6395"),
                h(HatOffen, OFFBEAT).ab_laut(0.3),
                h(Ride, ACHTEL).ab_laut(0.7).betont("5.8. 5.8. 5.8. 5.8."),
                h(Rim, ".4.. .4.. .4.. .4.5"),
                h(TomTief, "...5 ...5 ...5 ..66"),
                h(Perc, "..7. ...7 ..7. ...."),
            ],
        },
        Grundmuster {
            name: "Hypnotisch",
            spuren: &[
                h(Kick, "0... 0... 0... 0... | 0... 0... 0... 0.8."),
                h(HatZu, "5.06 5.06 5.06 5.06").betont("3.94 3.94 3.94 3.94"),
                h(HatOffen, OFFBEAT).ab_laut(0.5),
                h(Clap, ".... 3... .... 3..."),
                ghost(Snare, ".... .... .... .5.4"),
                h(Ride, ACHTEL).ab_laut(0.85).betont("5.8. 5.8. 5.8. 5.8."),
                h(Rim, "...1 ..1. ...3 ..4. | ...1 ..1. .5.3 ..4."),
                h(TomTief, ".5.. .... .5.. .... | .5.. .... .5.. ..7."),
                h(TomHoch, ".... ..6. .... .... | .... ..6. .... 7..."),
                h(Perc, "..4. .... ..4. ...5"),
            ],
        },
        Grundmuster {
            name: "Wuchtig",
            spuren: &[
                h(Kick, "0... 0... 0... 0.6."),
                h(Snare, ".... 1... .... 1..."),
                ghost(Snare, "...4 .... ...5 ..3."),
                h(Clap, ZWEI_UND_VIER).ab_laut(0.5),
                h(HatZu, "0204 0204 0204 0204").betont("5294 5294 5294 5294"),
                h(HatOffen, OFFBEAT).ab_laut(0.25),
                h(Ride, "0000 0000 0000 0000").ab_laut(0.8).betont("7494 7494 7494 7494"),
                h(Rim, "..5. .5.. ..5. .5.."),
                h(TomTief, "...3 ..5. ...3 ..56"),
                h(Perc, ".7.7 .... .7.7 ...."),
            ],
        },
    ],
    fills: &[
        FillFigur {
            name: "Snare-Wirbel",
            spuren: &[f(Snare, "2.3. 3.4. 5.56 6789")],
            kick_pause: true,
        },
        FillFigur {
            name: "Clap-Wirbel",
            spuren: &[f(Clap, ".... .... 5.6. 7899")],
            kick_pause: false,
        },
        FillFigur {
            name: "Toms",
            spuren: &[
                f(TomTief, "6..6 ..6. 7..7 .7.9"),
                f(TomHoch, "..5. .5.. ..6. 8..."),
            ],
            kick_pause: false,
        },
        FillFigur {
            name: "Rim-Lauf",
            spuren: &[f(Rim, ".... 5.5. 6.6. 6789")],
            kick_pause: true,
        },
    ],
};

// ---------------------------------------------------------------------------
// Trap
// ---------------------------------------------------------------------------

static TRAP: StilDaten = StilDaten {
    stil: Stil::Trap,
    name: "Trap",
    beschreibung: "Halftime: Clap und Snare auf der 3, versetzte tiefe Kick, Hats in Achteln mit 32stel-Rolls.",
    tempo: tempo(130.0, 160.0, 140.0),
    schrittweite: Schrittweite::Zweiunddreissigstel,
    swing: 0.0,
    kit: KitArt::Rund,
    grundmuster: &[
        Grundmuster {
            name: "Klassisch",
            spuren: &[
                h(Kick, "0... ...3 ..0. .... | 0... .... ..05 ..4."),
                h(Clap, ".... .... 0... ...."),
                h(Snare, ".... .... 0... ....").ab_laut(0.55),
                h(Snare, ".... .... .... ..6. | .... .... .... .6.7"),
                ghost(Snare, ".... .4.. .... ...3 | ...5 .... .... .3.."),
                h(HatZu, ACHTEL).betont("9.6. 8.6. 9.6. 8.6."),
                h(HatZu, ".4.. .... .5.. ...6 | .... .4.. .... .5..").betont(".4.. .... .4.. ...4 | .... .4.. .... .4.."),
                roll(HatZu, "........ ....3333 ........ ........ | ........ ........ ........ ....4444")
                    .betont("........ ....4579 ........ ........ | ........ ........ ........ ....4579"),
                roll(HatZu, "........ ........ ........ 6666.... | ........ 7777.... ........ ........")
                    .betont("........ ........ ........ 7543.... | ........ 7543.... ........ ........"),
                h(HatOffen, ".... .... .... ..0. | .... ..0. .... ....").ab_laut(0.5),
                h(Rim, "...7 .... .... .7.."),
                h(Perc, ".... ..6. .... .... | .... .... ...6 ...."),
            ],
        },
        Grundmuster {
            name: "Dunkel",
            spuren: &[
                h(Kick, "0... .... ...0 .... | 0..4 .... ..0. ..5."),
                h(Clap, ".... .... 0... ...."),
                h(Snare, ".... .... 0... ....").ab_laut(0.6),
                ghost(Snare, ".... ..4. .... .... | .... .... .... 5..3"),
                h(HatZu, ACHTEL).betont("9.6. 8.6. 9.6. 8.6."),
                h(HatZu, "...4 .... ...5 .... | .5.. .... .4.. ....").betont("...4 .... ...4 .... | .4.. .... .4.. ...."),
                roll(HatZu, "........ ........ ....4444 ........ | ........ ....5555 ........ ..666666")
                    .betont("........ ........ ....4579 ........ | ........ ....7543 ........ ..345679"),
                h(HatOffen, ".... .... .... .... | .... .... .... ..0.").ab_laut(0.45),
                h(Rim, ".... ...4 .... .... | .... .... .... .5.."),
                h(Perc, "..7. .... .... ...7"),
            ],
        },
        Grundmuster {
            name: "Hüpfend",
            spuren: &[
                h(Kick, "0..0 .... ..0. .... | 0... ..4. ..0. 5..."),
                h(Clap, ".... .... 0... ...."),
                h(Snare, ".... .... 0... ....").ab_laut(0.5),
                h(Snare, ".... .... .... ...6 | .... .... .... ..77"),
                ghost(Snare, ".... ...4 .... ...."),
                h(HatZu, ACHTEL).betont("9.6. 8.6. 9.6. 8.6."),
                h(HatZu, ".3.. .3.. .... .3.. | .3.. .... .3.. ....").betont(".4.. .4.. .... .4.. | .4.. .... .4.. ...."),
                roll(HatZu, "........ ......44 ........ ........ | ........ ........ ......55 ....6666")
                    .betont("........ ......57 ........ ........ | ........ ........ ......57 ....4579"),
                h(HatOffen, "..0. .... .... .... | .... .... ..0. ....").ab_laut(0.5),
                h(TomTief, ".... .... .... .6.. | .... .... .... ...."),
                h(Perc, ".... .5.. .... .... | .... .... .5.. ...."),
            ],
        },
    ],
    fills: &[
        FillFigur {
            name: "Snare-Roll",
            spuren: &[f(Snare, "........ ........ 4.4.5.5. 66778899")],
            kick_pause: false,
        },
        FillFigur {
            name: "Hat-Wirbel",
            spuren: &[
                f(HatZu, "........ ........ 5.5.6.6. 67788999"),
                f(Snare, ".... .... .... 7.79"),
            ],
            kick_pause: false,
        },
        FillFigur {
            name: "Tom-Abgang",
            spuren: &[
                f(TomHoch, ".... .... 7.7. ...."),
                f(TomTief, ".... .... .... 7.89"),
            ],
            kick_pause: false,
        },
        FillFigur {
            name: "Stopp",
            spuren: &[f(Clap, ".... .... .... ..89")],
            kick_pause: true,
        },
    ],
};

// ---------------------------------------------------------------------------
// Drum & Bass
// ---------------------------------------------------------------------------

static DRUM_AND_BASS: StilDaten = StilDaten {
    stil: Stil::DrumAndBass,
    name: "Drum & Bass",
    beschreibung: "Two-Step bei etwa 174 BPM: Snare auf 2 und 4, Kick auf der 1 und synkopiert vor der 4.",
    tempo: tempo(168.0, 178.0, 174.0),
    schrittweite: Schrittweite::Sechzehntel,
    swing: 0.0,
    kit: KitArt::Hart,
    grundmuster: &[
        Grundmuster {
            name: "Two-Step",
            spuren: &[
                h(Kick, "0... .... ..0. .... | 0... .... ..0. ..5."),
                h(Kick, ".... ..6. .... .... | ...7 .... .... ...."),
                h(Snare, ZWEI_UND_VIER),
                h(Clap, ZWEI_UND_VIER).ab_laut(0.7),
                ghost(Snare, ".... ...3 .4.. ...5 | .... ...3 .4.. .6.2"),
                h(HatZu, "0503 0503 0503 0503").betont("8395 8395 8395 8395"),
                h(HatOffen, "..0. .... ..0. ....").ab_laut(0.5),
                h(Ride, ACHTEL).ab_laut(0.75).betont("6.9. 6.9. 6.9. 6.9."),
                h(Shaker, "4.6. 4.6. 4.6. 4.6."),
                h(Rim, "...6 .... .... .7.."),
                h(Perc, ".... ..7. .... ..8."),
            ],
        },
        Grundmuster {
            name: "Roller",
            spuren: &[
                h(Kick, "0... .... ..0. ...."),
                h(Kick, ".... .... .... ..3. | ..5. .... .... ..3."),
                h(Snare, ZWEI_UND_VIER),
                h(Clap, ZWEI_UND_VIER).ab_laut(0.65),
                ghost(Snare, "..5. ..42 .3.4 ..6."),
                h(HatZu, "0102 0102 0102 0102").betont("8496 8496 8496 8496"),
                h(HatOffen, ".... ..0. .... ..0.").ab_laut(0.55),
                h(Ride, ACHTEL).ab_laut(0.8).betont("6.9. 6.9. 6.9. 6.9."),
                h(Shaker, "3647 3647 3647 3647").betont("6384 6384 6384 6384"),
                h(Perc, "...6 .... .7.. ...."),
            ],
        },
        Grundmuster {
            name: "Amen",
            spuren: &[
                h(Kick, "0.2. .... ..02 .... | 0.2. .... ..0. ..4."),
                h(Snare, ZWEI_UND_VIER),
                ghost(Snare, ".... ...1 .1.. ...2 | .... ...1 .1.. .3.2"),
                h(HatZu, "0.06 0.06 0.06 0.06").betont("8.95 8.95 8.95 8.95"),
                h(HatOffen, ".... .... .... ..0.").ab_laut(0.5),
                h(Ride, ACHTEL).ab_laut(0.6).betont("6.9. 6.9. 6.9. 6.9."),
                h(Rim, "..5. .... .... .6.."),
                h(TomTief, ".... .... .... .... | .... .... .... ..7."),
            ],
        },
    ],
    fills: &[
        FillFigur {
            name: "Snare-Wirbel",
            spuren: &[f(Snare, "..3. 4.4. 5.56 6789")],
            kick_pause: false,
        },
        FillFigur {
            name: "Amen-Schnitt",
            spuren: &[f(Snare, ".... 6..5 .6.. 7.89"), f(Kick, ".... .... 7.7. ....")],
            kick_pause: false,
        },
        FillFigur {
            name: "Toms",
            spuren: &[
                f(TomHoch, ".... 7.7. .7.. ...."),
                f(TomTief, ".... .... ..7. 7.89"),
            ],
            kick_pause: false,
        },
        FillFigur {
            name: "Pause",
            spuren: &[f(Snare, ".... .... .... 6789")],
            kick_pause: true,
        },
    ],
};

// ---------------------------------------------------------------------------
// UK Garage
// ---------------------------------------------------------------------------

static UK_GARAGE: StilDaten = StilDaten {
    stil: Stil::UkGarage,
    name: "UK Garage",
    beschreibung: "2-Step: Kick auf der 1 und versetzt vor der 4, Snare auf 2 und 4, stark geshuffelte Hats.",
    tempo: tempo(128.0, 136.0, 132.0),
    schrittweite: Schrittweite::Sechzehntel,
    swing: 0.4,
    kit: KitArt::Druck,
    grundmuster: &[
        Grundmuster {
            name: "2-Step",
            spuren: &[
                h(Kick, "0... .... ..0. .... | 0... ...4 ..0. ...."),
                h(Kick, "...6 .... .... ..5."),
                h(Snare, ZWEI_UND_VIER),
                h(Clap, ZWEI_UND_VIER).ab_laut(0.55),
                ghost(Snare, "...4 ...3 .5.. ...2 | ..4. ...3 .5.. .6.2"),
                h(HatZu, "6.02 6.03 6.02 6.03").betont("3.95 3.95 3.95 3.95"),
                h(HatOffen, OFFBEAT).ab_laut(0.5),
                h(Rim, ".... ..4. ...5 .... | .... ..4. .... .6.."),
                h(Shaker, "5.37 5.37 5.37 5.37").betont("6.84 6.84 6.84 6.84"),
                h(Perc, ".6.. .... .7.. ...."),
            ],
        },
        Grundmuster {
            name: "Skippy",
            spuren: &[
                h(Kick, "0... ..0. .... .... | 0... .... ..0. .5.."),
                h(Kick, ".... .... ...4 .... | ...6 .... .... ...."),
                h(Snare, ZWEI_UND_VIER),
                h(Clap, ZWEI_UND_VIER).ab_laut(0.6),
                ghost(Snare, ".4.. ...3 .... .5.2"),
                h(HatZu, "5.03 5.02 5.03 5.02").betont("3.95 3.95 3.95 3.95"),
                h(HatOffen, ".... ..0. .... ..0.").ab_laut(0.45),
                h(Rim, "...3 .... .4.. ...5"),
                h(Shaker, "4.36 4.36 4.36 4.36").betont("6.84 6.84 6.84 6.84"),
                h(Perc, ".... .6.. .... ..7."),
            ],
        },
        Grundmuster {
            name: "Dunkel",
            spuren: &[
                h(Kick, "0... .... ...0 .... | 0... .... ..0. ...."),
                h(Kick, "..5. .... .... .6.."),
                h(Snare, ZWEI_UND_VIER),
                ghost(Snare, ".... ...4 .... .5.3"),
                h(HatZu, "..03 ..04 ..03 ..04").betont("..95 ..95 ..95 ..95"),
                h(HatOffen, "..0. .... ..0. ....").ab_laut(0.6),
                h(Rim, "...3 .... .4.. ...4 | .3.. ...4 .... ..5."),
                h(TomTief, ".... .... .... ..6. | .... ..7. .... ...."),
                h(Perc, ".5.. .... .... .... | .... .... .5.. ...."),
            ],
        },
    ],
    fills: &[
        FillFigur {
            name: "Snare-Stolperer",
            spuren: &[f(Snare, ".... ..5. .6.. 7.89")],
            kick_pause: false,
        },
        FillFigur {
            name: "Rim-Lauf",
            spuren: &[f(Rim, "..5. .5.. 6.6. .789")],
            kick_pause: false,
        },
        FillFigur {
            name: "Toms",
            spuren: &[
                f(TomHoch, ".... ...6 ..7. ...."),
                f(TomTief, ".... .... .... 7.89"),
            ],
            kick_pause: false,
        },
        FillFigur {
            name: "Pause mit Clap",
            spuren: &[f(Clap, ".... .... .... 7..9")],
            kick_pause: true,
        },
    ],
};

// ---------------------------------------------------------------------------
// Hip-Hop / Boom Bap
// ---------------------------------------------------------------------------

static HIP_HOP: StilDaten = StilDaten {
    stil: Stil::HipHop,
    name: "Hip-Hop",
    beschreibung: "Boom Bap um 90 BPM: schwere Kick auf der 1 und synkopiert, Snare auf 2 und 4, geswingte Achtel-Hats.",
    tempo: tempo(84.0, 98.0, 90.0),
    schrittweite: Schrittweite::Sechzehntel,
    swing: 0.3,
    kit: KitArt::Rund,
    grundmuster: &[
        Grundmuster {
            name: "Boom Bap",
            spuren: &[
                h(Kick, "0... .... ..0. .... | 0... ..0. ..0. ...."),
                h(Kick, "...5 ...3 .... ...6 | .... .... ...4 .6.."),
                h(Snare, ZWEI_UND_VIER),
                h(Clap, ZWEI_UND_VIER).ab_laut(0.7),
                ghost(Snare, ".... ...4 .3.. ..5. | .... ...4 .3.. ...2"),
                h(HatZu, "0805 0805 0805 0805").betont("9363 9363 9363 9363"),
                h(HatOffen, ".... .... .... ..0. | .... ..0. .... ....").ab_laut(0.5),
                h(Ride, ACHTEL).ab_laut(0.9).betont("8.5. 8.5. 8.5. 8.5."),
                h(Rim, ".... .... .6.. .... | ...6 .... .... ...."),
                h(Shaker, "4.6. 4.6. 4.6. 4.6."),
                h(Perc, ".... ..7. .... .... | .... .... .... .7.."),
            ],
        },
        Grundmuster {
            name: "Staubig",
            spuren: &[
                h(Kick, "0... .... 0.0. .... | 0... ...0 ..0. ...."),
                h(Kick, ".... ...5 .... ..6. | ..6. .... .... ...5"),
                h(Snare, ZWEI_UND_VIER),
                h(Clap, ZWEI_UND_VIER).ab_laut(0.65),
                ghost(Snare, ".4.. ...3 .... .5.. | .4.. .... .3.. .5.2"),
                h(HatZu, "0.06 0.06 0.06 0.06").betont("9.63 9.63 9.63 9.63"),
                h(HatOffen, "..0. .... .... .... | .... .... ..0. ....").ab_laut(0.55),
                h(Rim, ".... .... .... ...5"),
                h(Shaker, "5747 5848 5747 5848").betont("6384 6384 6384 6384"),
                h(Perc, "..7. .... .... .... | .... .... ..7. ...."),
            ],
        },
        Grundmuster {
            name: "Kopfnicker",
            spuren: &[
                h(Kick, "0.0. .... ..0. .... | 0... ...0 .0.. ...."),
                h(Kick, ".... .... .... .5.. | .... .... .... ..5."),
                h(Snare, ZWEI_UND_VIER),
                h(Clap, ZWEI_UND_VIER).ab_laut(0.6),
                ghost(Snare, ".... ..4. .... ...3 | .... ..4. ...5 ...3"),
                h(HatZu, "0.07 0.05 0.07 0.05").betont("9.63 9.63 9.63 9.63"),
                h(HatOffen, ".... ..0. .... ....").ab_laut(0.5),
                h(Rim, "...6 .... ...6 ...."),
                h(Shaker, "4.6. 4.6. 4.6. 4.6."),
                h(TomTief, ".... .... .... .... | .... .... .... ..7."),
            ],
        },
    ],
    fills: &[
        FillFigur {
            name: "Snare-Flam",
            spuren: &[f(Snare, ".... .... .... 6.79")],
            kick_pause: false,
        },
        FillFigur {
            name: "Kick-Doppler",
            spuren: &[f(Kick, ".... .... 7.7. ..8."), f(Snare, ".... .... .... 8..9")],
            kick_pause: false,
        },
        FillFigur {
            name: "Tom-Abgang",
            spuren: &[
                f(TomHoch, ".... .... 7.7. ...."),
                f(TomTief, ".... .... .... 7.89"),
            ],
            kick_pause: false,
        },
        FillFigur {
            name: "Wirbel",
            spuren: &[f(Snare, ".... 3.4. 5.5. 6789")],
            kick_pause: true,
        },
    ],
};

// ---------------------------------------------------------------------------
// Electro / Breakbeat
// ---------------------------------------------------------------------------

static ELECTRO: StilDaten = StilDaten {
    stil: Stil::Electro,
    name: "Electro",
    beschreibung: "Electro und Breakbeat: gebrochene Kick statt gerader Viertel, Snare auf 2 und 4, Hats in Sechzehnteln, Kuhglocke und Toms.",
    tempo: tempo(120.0, 135.0, 128.0),
    schrittweite: Schrittweite::Sechzehntel,
    swing: 0.0,
    kit: KitArt::Rund,
    grundmuster: &[
        Grundmuster {
            name: "Electro",
            spuren: &[
                h(Kick, "0... ..0. ..0. .... | 0... ..0. ..0. ..4."),
                h(Kick, "...5 .... .... ...."),
                h(Snare, ZWEI_UND_VIER),
                h(Clap, ZWEI_UND_VIER).ab_laut(0.5),
                ghost(Snare, ".... ...4 .... .5.3"),
                h(HatZu, "0103 0103 0103 0103").betont("8496 8496 8496 8496"),
                h(HatOffen, ".... ..0. .... ..0.").ab_laut(0.5),
                h(Perc, "..4. 4... .4.4 ..5."),
                h(Rim, "...6 .... ...6 .7.."),
                h(TomHoch, ".... .... .... 7..."),
                h(TomTief, ".... .... .... ..7."),
            ],
        },
        Grundmuster {
            name: "Breakbeat",
            spuren: &[
                h(Kick, "0... .... ..0. .... | 0.0. .... ..0. ...."),
                h(Kick, ".... ...4 .... .5.. | .... .... ...4 ..6."),
                h(Snare, ZWEI_UND_VIER),
                h(Snare, ".... .... .... ...5 | .... .... .... .6.5"),
                h(Clap, ZWEI_UND_VIER).ab_laut(0.7),
                ghost(Snare, ".... ...2 .3.. ...."),
                h(HatZu, "0.06 0.06 0.06 0.06").betont("8.95 8.95 8.95 8.95"),
                h(HatOffen, "..0. .... ..0. ....").ab_laut(0.45),
                h(Ride, ACHTEL).ab_laut(0.8).betont("6.9. 6.9. 6.9. 6.9."),
                h(Shaker, "3.5. 3.5. 3.5. 3.5."),
                h(Perc, ".... ..6. .... ...."),
            ],
        },
        Grundmuster {
            name: "Nu Skool",
            spuren: &[
                h(Kick, "0... ..0. ...0 .... | 0... .... ..0. ...."),
                h(Kick, ".... .... .... ..5. | ...5 .... .... ..4."),
                h(Snare, ZWEI_UND_VIER),
                h(Clap, ZWEI_UND_VIER).ab_laut(0.55),
                ghost(Snare, "..4. ...3 .... ...5 | ..4. ...3 .5.. ...."),
                h(HatZu, "0305 0305 0305 0305").betont("8496 8496 8496 8496"),
                h(HatOffen, OFFBEAT).ab_laut(0.6),
                h(Rim, ".... .5.. .... .... | .... .5.. .... 6..."),
                h(TomTief, ".... .... .... .... | .... .... .... ..7."),
                h(Perc, "...6 .... .6.. ...."),
            ],
        },
    ],
    fills: &[
        FillFigur {
            name: "Tom-Abgang",
            spuren: &[
                f(TomHoch, "7.7. .7.. 7.7. ...."),
                f(TomTief, ".... ...7 .... 7.89"),
            ],
            kick_pause: false,
        },
        FillFigur {
            name: "Snare-Wirbel",
            spuren: &[f(Snare, "..3. 4.5. 5.66 7889")],
            kick_pause: false,
        },
        FillFigur {
            name: "Kuhglocken-Lauf",
            spuren: &[f(Perc, "..5. 5.5. 6.66 .789")],
            kick_pause: false,
        },
        FillFigur {
            name: "Pause mit Clap",
            spuren: &[f(Clap, ".... .... ..7. 7.99")],
            kick_pause: true,
        },
    ],
};
