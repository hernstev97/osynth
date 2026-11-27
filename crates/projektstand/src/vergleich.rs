//! Vergleich zweier Projektstände in Klartext.
//!
//! Spuren, Clips, Plugins und Parameter werden über ihre stabile ID einander zugeordnet.
//! Die Ausgabe ist eine Liste einzelner Änderungen; jede hat eine deutsche Textform
//! (`Display`). Die UI kann die Varianten des Enums auch einzeln darstellen (Symbole,
//! Gruppierung nach Spur …).

use std::fmt;

use crate::modell::{Clip, Plugin, Projekt, Spur};
use crate::text::{db, pan, zahl, zahl_kurz};

#[derive(Clone, Debug, PartialEq)]
pub enum Aenderung {
    Titel {
        alt: String,
        neu: String,
    },
    Tempo {
        alt: f64,
        neu: f64,
    },
    SpurNeu {
        spur: String,
    },
    SpurGeloescht {
        spur: String,
    },
    SpurUmbenannt {
        alt: String,
        neu: String,
    },
    SpurReihenfolge,
    Lautstaerke {
        spur: String,
        alt: f64,
        neu: f64,
    },
    Pan {
        spur: String,
        alt: f64,
        neu: f64,
    },
    Stumm {
        spur: String,
        stumm: bool,
    },
    PluginHinzugefuegt {
        spur: String,
        plugin: String,
    },
    PluginEntfernt {
        spur: String,
        plugin: String,
    },
    PluginUmgangen {
        spur: String,
        plugin: String,
        umgangen: bool,
    },
    PluginReihenfolge {
        spur: String,
    },
    Parameter {
        spur: String,
        plugin: String,
        parameter: String,
        alt: f64,
        neu: f64,
    },
    ParameterNeu {
        spur: String,
        plugin: String,
        parameter: String,
        wert: f64,
    },
    ParameterEntfaellt {
        spur: String,
        plugin: String,
        parameter: String,
    },
    PluginZustand {
        spur: String,
        plugin: String,
    },
    ClipNeu {
        spur: String,
        datei: String,
    },
    ClipEntfernt {
        spur: String,
        datei: String,
    },
    ClipVerschoben {
        spur: String,
        datei: String,
        alt: f64,
        neu: f64,
    },
    ClipLaenge {
        spur: String,
        datei: String,
        alt: f64,
        neu: f64,
    },
    SampleErsetzt {
        spur: String,
        alt: String,
        neu: String,
    },
}

impl fmt::Display for Aenderung {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use Aenderung::*;
        match self {
            Titel { alt, neu } => write!(f, "Projekttitel ‚{alt}‘ → ‚{neu}‘"),
            Tempo { alt, neu } => write!(f, "Tempo {} → {}", zahl_kurz(*alt), zahl_kurz(*neu)),
            SpurNeu { spur } => write!(f, "Spur ‚{spur}‘ neu"),
            SpurGeloescht { spur } => write!(f, "Spur ‚{spur}‘ gelöscht"),
            SpurUmbenannt { alt, neu } => write!(f, "Spur ‚{alt}‘ umbenannt in ‚{neu}‘"),
            SpurReihenfolge => write!(f, "Reihenfolge der Spuren geändert"),
            Lautstaerke { spur, alt, neu } => {
                write!(f, "Lautstärke ‚{spur}‘ {} → {}", db(*alt), db(*neu))
            }
            Pan { spur, alt, neu } => write!(f, "Pan ‚{spur}‘ {} → {}", pan(*alt), pan(*neu)),
            Stumm { spur, stumm: true } => write!(f, "Spur ‚{spur}‘ stummgeschaltet"),
            Stumm { spur, stumm: false } => write!(f, "Spur ‚{spur}‘ wieder hörbar"),
            PluginHinzugefuegt { spur, plugin } => {
                write!(f, "Plugin ‚{plugin}‘ auf ‚{spur}‘ hinzugefügt")
            }
            PluginEntfernt { spur, plugin } => write!(f, "Plugin ‚{plugin}‘ auf ‚{spur}‘ entfernt"),
            PluginUmgangen {
                spur,
                plugin,
                umgangen: true,
            } => {
                write!(f, "Plugin ‚{plugin}‘ auf ‚{spur}‘ umgangen (Bypass)")
            }
            PluginUmgangen {
                spur,
                plugin,
                umgangen: false,
            } => {
                write!(f, "Plugin ‚{plugin}‘ auf ‚{spur}‘ wieder eingeschaltet")
            }
            PluginReihenfolge { spur } => {
                write!(f, "Reihenfolge der Plugins auf ‚{spur}‘ geändert")
            }
            Parameter {
                spur,
                plugin,
                parameter,
                alt,
                neu,
            } => write!(
                f,
                "{plugin} auf ‚{spur}‘: Parameter ‚{parameter}‘ {} → {}",
                zahl(*alt, 2),
                zahl(*neu, 2)
            ),
            ParameterNeu {
                spur,
                plugin,
                parameter,
                wert,
            } => {
                write!(
                    f,
                    "{plugin} auf ‚{spur}‘: Parameter ‚{parameter}‘ neu ({})",
                    zahl(*wert, 2)
                )
            }
            ParameterEntfaellt {
                spur,
                plugin,
                parameter,
            } => {
                write!(f, "{plugin} auf ‚{spur}‘: Parameter ‚{parameter}‘ entfällt")
            }
            PluginZustand { spur, plugin } => {
                write!(
                    f,
                    "{plugin} auf ‚{spur}‘: interner Zustand geändert (Preset, Wavetable o. Ä.)"
                )
            }
            ClipNeu { spur, datei } => write!(f, "Clip ‚{datei}‘ auf ‚{spur}‘ hinzugefügt"),
            ClipEntfernt { spur, datei } => write!(f, "Clip ‚{datei}‘ auf ‚{spur}‘ entfernt"),
            ClipVerschoben {
                spur,
                datei,
                alt,
                neu,
            } => write!(
                f,
                "Clip ‚{datei}‘ auf ‚{spur}‘ verschoben: Takt {} → {}",
                zahl_kurz(*alt),
                zahl_kurz(*neu)
            ),
            ClipLaenge {
                spur,
                datei,
                alt,
                neu,
            } => write!(
                f,
                "Clip ‚{datei}‘ auf ‚{spur}‘: Länge {} → {} Takte",
                zahl_kurz(*alt),
                zahl_kurz(*neu)
            ),
            SampleErsetzt { spur, alt, neu } if alt == neu => {
                write!(f, "Sample ‚{alt}‘ auf ‚{spur}‘ ersetzt")
            }
            SampleErsetzt { spur, alt, neu } => {
                write!(f, "Sample ‚{alt}‘ auf ‚{spur}‘ ersetzt durch ‚{neu}‘")
            }
        }
    }
}

/// Vergleicht zwei Projektstände. Leere Liste = keine Unterschiede.
///
/// Reihenfolge: Projekt (Titel, Tempo) → Spuren in der neuen Reihenfolge
/// (neue Spuren und Änderungen je Spur) → gelöschte Spuren → Reihenfolge.
pub fn vergleiche(alt: &Projekt, neu: &Projekt) -> Vec<Aenderung> {
    let mut a = Vec::new();
    if alt.titel != neu.titel {
        a.push(Aenderung::Titel {
            alt: alt.titel.clone(),
            neu: neu.titel.clone(),
        });
    }
    if alt.tempo != neu.tempo {
        a.push(Aenderung::Tempo {
            alt: alt.tempo,
            neu: neu.tempo,
        });
    }
    for spur in &neu.spuren {
        match alt.spuren.iter().find(|s| s.id == spur.id) {
            None => a.push(Aenderung::SpurNeu {
                spur: spur.name.clone(),
            }),
            Some(vorher) => spur_vergleichen(vorher, spur, &mut a),
        }
    }
    for spur in &alt.spuren {
        if !neu.spuren.iter().any(|s| s.id == spur.id) {
            a.push(Aenderung::SpurGeloescht {
                spur: spur.name.clone(),
            });
        }
    }
    if reihenfolge_anders(
        alt.spuren.iter().map(|s| &s.id),
        neu.spuren.iter().map(|s| &s.id),
    ) {
        a.push(Aenderung::SpurReihenfolge);
    }
    a
}

/// Hat sich die Reihenfolge der gemeinsamen Einträge geändert?
fn reihenfolge_anders<'a>(
    alt: impl Iterator<Item = &'a String>,
    neu: impl Iterator<Item = &'a String>,
) -> bool {
    let alt: Vec<_> = alt.collect();
    let neu: Vec<_> = neu.collect();
    let alt_gemeinsam: Vec<_> = alt.iter().filter(|x| neu.contains(x)).collect();
    let neu_gemeinsam: Vec<_> = neu.iter().filter(|x| alt.contains(x)).collect();
    alt_gemeinsam != neu_gemeinsam
}

fn spur_vergleichen(alt: &Spur, neu: &Spur, a: &mut Vec<Aenderung>) {
    let name = neu.name.clone();
    if alt.name != neu.name {
        a.push(Aenderung::SpurUmbenannt {
            alt: alt.name.clone(),
            neu: neu.name.clone(),
        });
    }
    if alt.lautstaerke_db != neu.lautstaerke_db {
        a.push(Aenderung::Lautstaerke {
            spur: name.clone(),
            alt: alt.lautstaerke_db,
            neu: neu.lautstaerke_db,
        });
    }
    if alt.pan != neu.pan {
        a.push(Aenderung::Pan {
            spur: name.clone(),
            alt: alt.pan,
            neu: neu.pan,
        });
    }
    if alt.stumm != neu.stumm {
        a.push(Aenderung::Stumm {
            spur: name.clone(),
            stumm: neu.stumm,
        });
    }

    // Geräte-Kette
    for p in &neu.geraete {
        match alt.geraete.iter().find(|x| x.id == p.id) {
            None => a.push(Aenderung::PluginHinzugefuegt {
                spur: name.clone(),
                plugin: p.name.clone(),
            }),
            Some(vorher) => plugin_vergleichen(&name, vorher, p, a),
        }
    }
    for p in &alt.geraete {
        if !neu.geraete.iter().any(|x| x.id == p.id) {
            a.push(Aenderung::PluginEntfernt {
                spur: name.clone(),
                plugin: p.name.clone(),
            });
        }
    }
    if reihenfolge_anders(
        alt.geraete.iter().map(|p| &p.id),
        neu.geraete.iter().map(|p| &p.id),
    ) {
        a.push(Aenderung::PluginReihenfolge { spur: name.clone() });
    }

    // Clips
    for c in &neu.clips {
        match alt.clips.iter().find(|x| x.id == c.id) {
            None => a.push(Aenderung::ClipNeu {
                spur: name.clone(),
                datei: c.sample.datei.clone(),
            }),
            Some(vorher) => clip_vergleichen(&name, vorher, c, a),
        }
    }
    for c in &alt.clips {
        if !neu.clips.iter().any(|x| x.id == c.id) {
            a.push(Aenderung::ClipEntfernt {
                spur: name.clone(),
                datei: c.sample.datei.clone(),
            });
        }
    }
}

fn plugin_vergleichen(spur: &str, alt: &Plugin, neu: &Plugin, a: &mut Vec<Aenderung>) {
    let plugin = neu.name.clone();
    if alt.umgangen != neu.umgangen {
        a.push(Aenderung::PluginUmgangen {
            spur: spur.into(),
            plugin: plugin.clone(),
            umgangen: neu.umgangen,
        });
    }
    for p in &neu.parameter {
        match alt.parameter.iter().find(|x| x.id == p.id) {
            None => a.push(Aenderung::ParameterNeu {
                spur: spur.into(),
                plugin: plugin.clone(),
                parameter: p.name.clone(),
                wert: p.wert,
            }),
            Some(vorher) if vorher.wert != p.wert => a.push(Aenderung::Parameter {
                spur: spur.into(),
                plugin: plugin.clone(),
                parameter: p.name.clone(),
                alt: vorher.wert,
                neu: p.wert,
            }),
            Some(_) => {}
        }
    }
    for p in &alt.parameter {
        if !neu.parameter.iter().any(|x| x.id == p.id) {
            a.push(Aenderung::ParameterEntfaellt {
                spur: spur.into(),
                plugin: plugin.clone(),
                parameter: p.name.clone(),
            });
        }
    }
    if alt.zustand != neu.zustand {
        a.push(Aenderung::PluginZustand {
            spur: spur.into(),
            plugin,
        });
    }
}

fn clip_vergleichen(spur: &str, alt: &Clip, neu: &Clip, a: &mut Vec<Aenderung>) {
    if alt.sample.inhalt != neu.sample.inhalt {
        a.push(Aenderung::SampleErsetzt {
            spur: spur.into(),
            alt: alt.sample.datei.clone(),
            neu: neu.sample.datei.clone(),
        });
    }
    if alt.position_takt != neu.position_takt {
        a.push(Aenderung::ClipVerschoben {
            spur: spur.into(),
            datei: neu.sample.datei.clone(),
            alt: alt.position_takt,
            neu: neu.position_takt,
        });
    }
    if alt.laenge_takte != neu.laenge_takte {
        a.push(Aenderung::ClipLaenge {
            spur: spur.into(),
            datei: neu.sample.datei.clone(),
            alt: alt.laenge_takte,
            neu: neu.laenge_takte,
        });
    }
}

/// Mehrere Änderungen als Textblock („Keine Unterschiede“, wenn leer).
pub fn als_text(aenderungen: &[Aenderung]) -> String {
    if aenderungen.is_empty() {
        return "Keine Unterschiede".into();
    }
    aenderungen
        .iter()
        .map(|a| format!("• {a}"))
        .collect::<Vec<_>>()
        .join("\n")
}
