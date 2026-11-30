//! Werks-Klänge: Drum-Synthese im Code, keine Samples im Repo.
//!
//! [`kit`] rechnet ein ganzes Kit, [`klang`] einen einzelnen Klang. Die Klänge sind
//! Mono, 48 kHz, `f32`, und bei jedem Aufruf Sample für Sample gleich. Ein Kit zu
//! rechnen dauert einige Millisekunden bis wenige zehn; wer die Klänge öfter
//! braucht, hebt das [`Kit`] auf.
//!
//! Jeder Klang beginnt und endet bei 0 (kein Knacken), hat keinen Gleichanteil und
//! ist auf den Pegel seiner Rolle normiert ([`ziel_pegel_dbfs`]). Die Pegel sind so
//! gewählt, dass ein Kit ohne Nachregeln ausgewogen klingt: Kick vorn, Hats und
//! Shaker deutlich darunter.

mod bausteine;
mod kits;
mod stimmen;

use serde::{Deserialize, Serialize};

use crate::typen::Rolle;

/// Abtastrate aller Werks-Klänge.
pub const ABTASTRATE: u32 = 48_000;

/// Die Werks-Kits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KitArt {
    /// Analog und weich: lange Kick, dünne Snare, Kuhglocke.
    Rund,
    /// Kurz und kräftig: Kick mit Schub, kräftige Snare, helle Becken.
    Druck,
    /// Modern: verzerrte Kick, breite Snare, scharfe Hats.
    Hart,
}

impl KitArt {
    pub const ALLE: [KitArt; 3] = [KitArt::Rund, KitArt::Druck, KitArt::Hart];

    /// Anzeigename.
    pub fn name(self) -> &'static str {
        match self {
            KitArt::Rund => "Rund",
            KitArt::Druck => "Druck",
            KitArt::Hart => "Hart",
        }
    }

    /// Kennung für Ordner und Schlüssel (wie in der Serde-Form).
    pub fn kennung(self) -> &'static str {
        match self {
            KitArt::Rund => "rund",
            KitArt::Druck => "druck",
            KitArt::Hart => "hart",
        }
    }

    pub fn beschreibung(self) -> &'static str {
        match self {
            KitArt::Rund => "Analog und weich: lange Kick, dünne Snare, Kuhglocke.",
            KitArt::Druck => "Kurz und kräftig: Kick mit Schub, kräftige Snare, helle Becken.",
            KitArt::Hart => "Modern: verzerrte Kick, breite Snare, scharfe Hats.",
        }
    }
}

/// Ein fertiger Klang: Mono, [`ABTASTRATE`], Werte innerhalb ±1.
#[derive(Clone, Debug, PartialEq)]
pub struct Klang {
    pub rolle: Rolle,
    pub abtastrate: u32,
    pub samples: Vec<f32>,
}

impl Klang {
    pub fn dauer_s(&self) -> f64 {
        self.samples.len() as f64 / f64::from(self.abtastrate)
    }
}

/// Ein Kit: ein Klang je Rolle, in der Reihenfolge von [`Rolle::ALLE`].
#[derive(Clone, Debug, PartialEq)]
pub struct Kit {
    pub art: KitArt,
    pub klaenge: Vec<Klang>,
}

impl Kit {
    pub fn klang(&self, rolle: Rolle) -> &Klang {
        &self.klaenge[rolle as usize]
    }
}

/// Spitzenpegel, auf den der Klang einer Rolle normiert ist (dBFS).
pub fn ziel_pegel_dbfs(rolle: Rolle) -> f32 {
    match rolle {
        Rolle::Kick => -1.0,
        Rolle::Snare => -3.0,
        Rolle::Clap => -4.0,
        Rolle::HatZu => -9.0,
        Rolle::HatOffen => -10.0,
        Rolle::Ride => -11.0,
        Rolle::Becken => -8.0,
        Rolle::Rim => -6.0,
        Rolle::TomTief => -4.0,
        Rolle::TomHoch => -5.0,
        Rolle::Shaker => -12.0,
        Rolle::Perc => -8.0,
    }
}

/// Rechnet den Klang einer Rolle in einem Kit.
pub fn klang(art: KitArt, rolle: Rolle) -> Klang {
    let roh = kits::roh(art, rolle);
    Klang {
        rolle,
        abtastrate: ABTASTRATE,
        samples: bausteine::abschluss(roh, f64::from(ziel_pegel_dbfs(rolle))),
    }
}

/// Rechnet ein ganzes Kit.
pub fn kit(art: KitArt) -> Kit {
    Kit {
        art,
        klaenge: Rolle::ALLE.into_iter().map(|r| klang(art, r)).collect(),
    }
}
