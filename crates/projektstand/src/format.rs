//! Lesen von `projekt.json` und alten Projektständen, mit Anheben älterer Formate.
//!
//! * **Format 1** (Skizze aus dem Durchstich, `crates/projektstand` vor M1): Spuren mit
//!   Lautstärke/Pan/Stumm direkt an der Spur, Clips in Takten ab 1 (4/4), nur Audio,
//!   Plugins ohne Pfad. Wird beim Lesen nach Format 2 gehoben; der alte Stand im Verlauf
//!   bleibt unverändert liegen.
//! * **Format 2** (Meilenstein 1): `osynth_modell::Projekt`.
//!
//! Ein Projekt aus einem neueren Programm (Format > 2) wird nicht geöffnet, statt Felder
//! stillschweigend zu verlieren.

use serde::Deserialize;

use osynth_modell::{
    self as m, AudioClip, ClipInhalt, FORMAT, Inhalt, Kanal, Parameter, PluginFormat, Projekt, SampleVerweis,
    SpurArt,
};

use crate::fehler::{Ergebnis, Fehler};

#[derive(Deserialize)]
struct Kopf {
    #[serde(default = "eins")]
    format: u32,
}

fn eins() -> u32 {
    1
}

/// Liest ein Projekt in einem beliebigen bekannten Format.
pub fn projekt_lesen(bytes: &[u8]) -> Ergebnis<Projekt> {
    // Einmal-Durchlauf für das aktuelle Format (Format 2..=FORMAT): `Projekt::format` hat
    // keinen Default, daher fallen Format 1 (ohne Feld oder format == 1) sowie inkompatible
    // neuere Formate sauber in den Kopf-Fallback zurück.
    match serde_json::from_slice::<Projekt>(bytes) {
        Ok(p) if (2..=FORMAT).contains(&p.format) => return Ok(p),
        Ok(p) if p.format > FORMAT => return Err(Fehler::FormatZuNeu(p.format)),
        Ok(_) | Err(_) => {}
    }
    let kopf: Kopf = serde_json::from_slice(bytes)?;
    match kopf.format {
        0 | 1 => Ok(anheben(serde_json::from_slice::<Projekt1>(bytes)?)),
        f if f <= FORMAT => Ok(serde_json::from_slice(bytes)?),
        f => Err(Fehler::FormatZuNeu(f)),
    }
}

// ---------- Format 1 ----------

#[derive(Deserialize)]
struct Projekt1 {
    titel: String,
    tempo: f64,
    spuren: Vec<Spur1>,
}

#[derive(Deserialize)]
struct Spur1 {
    id: String,
    name: String,
    art: SpurArt,
    lautstaerke_db: f64,
    pan: f64,
    stumm: bool,
    #[serde(default)]
    clips: Vec<Clip1>,
    #[serde(default)]
    geraete: Vec<Plugin1>,
}

#[derive(Deserialize)]
struct Clip1 {
    id: String,
    /// Takt, 1 = Anfang
    position_takt: f64,
    laenge_takte: f64,
    sample: SampleVerweis,
}

#[derive(Deserialize)]
struct Plugin1 {
    id: String,
    format: PluginFormat,
    plugin_id: String,
    name: String,
    #[serde(default)]
    umgangen: bool,
    #[serde(default)]
    parameter: Vec<Parameter>,
    #[serde(default)]
    zustand: Option<Inhalt>,
}

/// Format 1 kannte nur 4/4: Takt t (ab 1) liegt bei Schlag (t − 1) × 4.
fn anheben(p: Projekt1) -> Projekt {
    let mut neu = Projekt::neu(&p.titel, p.tempo);
    for (i, s) in p.spuren.into_iter().enumerate() {
        let geraete = s
            .geraete
            .into_iter()
            .enumerate()
            .map(|(k, g)| m::Plugin {
                id: g.id,
                format: g.format,
                pfad: String::new(),
                plugin_id: g.plugin_id,
                name: g.name,
                hersteller: String::new(),
                // Format 1 kannte keine Instrumente: das erste Plugin einer MIDI-Spur ist eins.
                instrument: s.art == SpurArt::Midi && k == 0,
                umgangen: g.umgangen,
                parameter: g.parameter,
                makros: Vec::new(),
                zustand: g.zustand,
                sidechain: Vec::new(),
                eigen: None,
            })
            .collect();
        let clips = s
            .clips
            .into_iter()
            .map(|c| m::Clip {
                id: c.id,
                name: anzeigename(&c.sample.datei),
                position: (c.position_takt - 1.0) * 4.0,
                laenge: c.laenge_takte * 4.0,
                farbe: None,
                stumm: false,
                inhalt: ClipInhalt::Audio(AudioClip::neu(c.sample)),
                schleife: None,
            })
            .collect();
        neu.spuren.push(m::Spur {
            id: s.id,
            name: s.name,
            art: s.art,
            farbe: (i % 11) as m::Farbe,
            kanal: Kanal {
                lautstaerke_db: s.lautstaerke_db,
                pan: s.pan,
                stumm: s.stumm,
                geraete,
                ..Kanal::default()
            },
            aufnahme: false,
            mithoeren: false,
            hoehe: None,
            eingang: m::Eingang::Standard,
            clips,
            drumkit: None,
            skala: None,
            ordner: None,
            eltern_id: None,
            eingefroren: None,
            neben_ausgaenge: Vec::new(),
            versteckt: false,
        });
    }
    neu
}

/// „kick.wav“ → „kick“
pub fn anzeigename(datei: &str) -> String {
    match datei.rsplit_once('.') {
        Some((stamm, endung)) if !stamm.is_empty() && endung.len() <= 5 => stamm.to_string(),
        _ => datei.to_string(),
    }
}
