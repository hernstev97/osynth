//! Gemeinsame Tempo-Sync-Notenwerte für die Modulations-FX (`OSY-139`: Chorus, Flanger & Phaser).
use serde::{Deserialize, Serialize};

/// Tempo-Sync-Periodendauer für Modulations-LFOs (`1/16` bis `8 Takte`, inkl. punktiert/Triole).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModNote {
    Sechzehntel,
    AchtelTriole,
    Achtel,
    AchtelPunkt,
    ViertelTriole,
    Viertel,
    ViertelPunkt,
    HalbeTriole,
    Halbe,
    HalbePunkt,
    #[default]
    Takt1,
    Takte2,
    Takte4,
    Takte8,
}

impl ModNote {
    pub const ALLE: [ModNote; 14] = [
        ModNote::Sechzehntel,
        ModNote::AchtelTriole,
        ModNote::Achtel,
        ModNote::AchtelPunkt,
        ModNote::ViertelTriole,
        ModNote::Viertel,
        ModNote::ViertelPunkt,
        ModNote::HalbeTriole,
        ModNote::Halbe,
        ModNote::HalbePunkt,
        ModNote::Takt1,
        ModNote::Takte2,
        ModNote::Takte4,
        ModNote::Takte8,
    ];
    pub const NAMEN: [&'static str; 14] = [
        "1/16", "1/8 T", "1/8", "1/8.", "1/4 T", "1/4", "1/4.",
        "1/2 T", "1/2", "1/2.", "1 Takt", "2 Takte", "4 Takte", "8 Takte",
    ];
    pub const KURZ: [&'static str; 14] = [
        "1/16", "1/8T", "1/8", "1/8.", "1/4T", "1/4", "1/4.",
        "1/2T", "1/2", "1/2.", "1T", "2T", "4T", "8T",
    ];

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub const fn kurz(self) -> &'static str {
        Self::KURZ[self as usize]
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(ModNote::Takt1)
    }

    /// Dauer einer vollen LFO-Periode in Viertelschlägen (Beats).
    pub const fn schlaege(self) -> f64 {
        match self {
            ModNote::Sechzehntel => 0.25,
            ModNote::AchtelTriole => 1.0 / 3.0,
            ModNote::Achtel => 0.5,
            ModNote::AchtelPunkt => 0.75,
            ModNote::ViertelTriole => 2.0 / 3.0,
            ModNote::Viertel => 1.0,
            ModNote::ViertelPunkt => 1.5,
            ModNote::HalbeTriole => 4.0 / 3.0,
            ModNote::Halbe => 2.0,
            ModNote::HalbePunkt => 3.0,
            ModNote::Takt1 => 4.0,
            ModNote::Takte2 => 8.0,
            ModNote::Takte4 => 16.0,
            ModNote::Takte8 => 32.0,
        }
    }

    /// Umgerechnete Modulationsfrequenz in Hz bei `bpm` (sicher begrenzt auf `0,01…20 Hz`).
    pub fn hz_bei_bpm(self, bpm: f64) -> f64 {
        let tempo = bpm.clamp(20.0, 300.0);
        (tempo / (60.0 * self.schlaege())).clamp(0.01, 20.0)
    }
}
