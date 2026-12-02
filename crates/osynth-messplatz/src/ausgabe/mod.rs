//! Ausgabe: Rohaufnahmen (WAV, `fall.json`), Ergebnisse (`daten.json`), Bilder (SVG), Berichte
//! (Markdown) und der Vergleich zweier Ergebnisse. Alles bytegenau wiederholbar. Paket Ausgabe.
//!
//! ## Dateien eines Falls ([`fall_schreiben`])
//!
//! | Datei | Inhalt |
//! |---|---|
//! | `fall.json` | [`crate::aufnahme::Fall`] |
//! | `stimulus.wav`, `antwort.wav` | Stereo, 32 Bit Gleitkomma, bitgenau |
//! | `daten.json` | [`Messdatei`] |
//! | `bericht.md` | Bericht mit Kennzahlen, Warnungen und den Bildern |
//! | Frequenzgang | `betrag.svg`, `phase.svg`, `gruppenlaufzeit.svg`, `impulsantwort.svg` (nur Impulsverfahren) |
//! | Obertöne | `spektrum_NN.svg` je Ton, `thd.svg` ab zwei Tönen |
//! | Kennlinie | `kennlinie.svg`, `verstaerkung.svg` |
//! | Zeitverhalten | `verlauf.svg`, `sprung_NN.svg` je Sprung mit Zeiten |
//! | mit Bezug | zusätzlich `abweichung.svg` (Obertöne: `abweichung_NN.svg` je Ton) |
//! | `leistung.json`, `leistung.md` | CPU-Messung ([`leistung_schreiben`]), nicht wiederholbar |
//!
//! ## Dateien eines Vergleichs ([`vergleich_schreiben`])
//!
//! `vergleich.json` ([`Vergleich`]), `vergleich.md` und je nach Art `betrag.svg`, `phase.svg`,
//! `gruppenlaufzeit.svg` / `spektrum_NN.svg`, `thd.svg` / `kennlinie.svg`, `verstaerkung.svg` /
//! `verlauf.svg`, `sprung_NN.svg`.
//!
//! ## JSON
//!
//! Die Dateien sind gültiges JSON mit fester Feldreihenfolge. Zahlenreihen stehen in einer
//! Zeile. Jede f64-Zahl steht in der kürzesten eindeutigen Darstellung und wird von
//! [`aufnahme_lesen`] und [`messdatei_lesen`] exakt zurückgelesen. Wer die Dateien selbst mit
//! `serde_json::from_str` liest, bekommt ohne das Merkmal `float_roundtrip` bei etwa jeder
//! zehnten Zahl das letzte Bit falsch.
use crate::aufnahme::{Aufnahme, Fall, Plan, SCHEMA};
use crate::ergebnis::{Ergebnis, Leistung, Messdatei, Vergleich};
use std::path::Path;

mod bericht;
mod bilder;
mod json;
mod svg;
mod uebersicht;
mod vergleich;
mod wav;
mod zahl;

pub use uebersicht::{hashes, uebersicht_schreiben};

fn schreiben(pfad: &Path, inhalt: &str) -> Result<(), String> {
    std::fs::write(pfad, inhalt).map_err(|e| format!("{}: {e}", pfad.display()))
}

fn lesen(pfad: &Path) -> Result<String, String> {
    std::fs::read_to_string(pfad).map_err(|e| format!("{}: {e}", pfad.display()))
}

fn json_lesen<T: serde::de::DeserializeOwned>(pfad: &Path) -> Result<T, String> {
    json::lesen(&lesen(pfad)?).map_err(|e| format!("{}: {e}", pfad.display()))
}

/// JSON-Text eines Werts. Prüft, dass der Text sich wieder lesen lässt und denselben Wert
/// ergibt; sonst steht in den Daten etwas, das JSON nicht kann (NaN, unendlich).
fn json_text<T: serde::Serialize + serde::de::DeserializeOwned + PartialEq>(wert: &T, datei: &str) -> Result<String, String> {
    let text = json::text(wert)?;
    match json::lesen::<T>(&text) {
        Ok(zurueck) if zurueck == *wert => Ok(text),
        Ok(_) => Err(format!("{datei}: Die Daten lassen sich nicht verlustfrei als JSON schreiben (NaN oder unendlich in einem Feld?)")),
        Err(e) => Err(format!("{datei}: Die Daten lassen sich nicht als JSON schreiben und zurücklesen (NaN oder unendlich in einer Zahlenreihe?): {e}")),
    }
}

fn passt(plan: &Plan, ergebnis: &Ergebnis) -> bool {
    matches!(
        (plan, ergebnis),
        (Plan::Impuls { .. } | Plan::Sweep { .. }, Ergebnis::Frequenzgang(_))
            | (Plan::Ton { .. }, Ergebnis::Harmonische(_))
            | (Plan::Kennlinie { .. }, Ergebnis::Kennlinie(_))
            | (Plan::Sprung { .. } | Plan::Band { .. }, Ergebnis::Zeitverhalten(_))
            | (Plan::Vorecho { .. }, Ergebnis::Vorecho(_))
            | (Plan::Spitzen { .. }, Ergebnis::Spitzen(_))
            | (Plan::Lautheit { .. }, Ergebnis::Lautheit(_))
            | (Plan::Aliasprofil { .. }, Ergebnis::Aliasprofil(_))
            | (Plan::Zweiton { .. }, Ergebnis::Zweiton(_))
    )
}

/// Einen Fall vollständig in `ordner` schreiben: `fall.json`, `stimulus.wav`, `antwort.wav`,
/// `daten.json`, `bericht.md` und die Bilder. Der Ordner wird angelegt.
///
/// Dateien, die schon im Ordner liegen und diesmal nicht entstehen (etwa `spektrum_05.svg` aus
/// einer früheren Messung mit mehr Tönen), bleiben liegen.
pub fn fall_schreiben(ordner: &Path, aufnahme: &Aufnahme, ergebnis: &Ergebnis) -> Result<(), String> {
    fall_schreiben_mit_bezug(ordner, aufnahme, ergebnis, None)
}

/// Wie [`fall_schreiben`], dazu ein Bezug: ein zweites Ergebnis derselben Art mit Namen, zum
/// Beispiel die ausgerechnete Sollkurve eines Prüfgeräts. Der Bezug kommt als zweite Linie in
/// die Bilder; die Abweichung (Messung minus Bezug) bekommt eigene Bilder (`abweichung*.svg`)
/// und eine Tabelle im Bericht. Fehler, wenn der Bezug eine andere Art hat oder nicht zum
/// Ergebnis passt (andere Töne, kein gemeinsamer Punkt).
pub fn fall_schreiben_mit_bezug(ordner: &Path, aufnahme: &Aufnahme, ergebnis: &Ergebnis, bezug: Option<(&str, &Ergebnis)>) -> Result<(), String> {
    let fall = &aufnahme.fall;
    if !passt(&fall.plan, ergebnis) {
        return Err(format!("Fall {}: Ein Ergebnis der Art {} passt nicht zum Plan der Art {}", fall.name, ergebnis.art(), fall.plan.art()));
    }
    let (ns, na) = (aufnahme.stimulus.len(), aufnahme.antwort.len());
    if ns != na || aufnahme.stimulus.r.len() != ns || aufnahme.antwort.r.len() != na {
        return Err(format!("Fall {}: Testsignal und Antwort müssen auf beiden Kanälen gleich lang sein ({ns} und {na} Samples links)", fall.name));
    }
    let messdatei = Messdatei { schema: SCHEMA, fall: fall.clone(), ergebnis: ergebnis.clone() };
    let fall_text = json_text(fall, "fall.json")?;
    let daten_text = json_text(&messdatei, "daten.json")?;

    let bezug_vergleich = match bezug {
        Some((name, b)) => Some(vergleich::ergebnisse(name, b, &fall.kandidat.name, ergebnis)?),
        None => None,
    };
    let bilder = bilder::fall(&fall.kandidat.name, ergebnis, bezug.zip(bezug_vergleich.as_ref()).map(|((name, b), (v, _))| (name, b, v)));
    let mit_leistung = ordner.join("leistung.json").is_file();
    let bericht = bericht::fall(fall, ergebnis, &bilder, bezug_vergleich.as_ref().map(|(v, h)| (v, h.as_slice())), mit_leistung);

    std::fs::create_dir_all(ordner).map_err(|e| format!("{}: {e}", ordner.display()))?;
    schreiben(&ordner.join("fall.json"), &fall_text)?;
    wav::schreiben(&ordner.join("stimulus.wav"), &aufnahme.stimulus, fall.abtastrate)?;
    wav::schreiben(&ordner.join("antwort.wav"), &aufnahme.antwort, fall.abtastrate)?;
    schreiben(&ordner.join("daten.json"), &daten_text)?;
    if let Some(sc) = crate::signal::sidechain(&fall.plan, fall.latenz_gemeldet) {
        wav::schreiben(&ordner.join("sidechain.wav"), &sc, fall.abtastrate)?;
    }
    for bild in &bilder {
        schreiben(&ordner.join(&bild.name), &bild.svg)?;
    }
    schreiben(&ordner.join("bericht.md"), &bericht)
}

/// Auswerten und schreiben in einem: das Ergebnis des ersten Ausgangs nach `ordner` wie
/// [`fall_schreiben`], bei einem Fall mit Kanal-Weg zusätzlich das Ergebnis des zweiten Ausgangs
/// in den Unterordner mit seinem Namen (`rechts` oder `seite`; dort `fall.json`, `daten.json`,
/// Bericht und Bilder, keine Rohaufnahmen). Liefert beide Ergebnisse als [`Messdatei`].
pub fn fall_auswerten_und_schreiben(ordner: &Path, aufnahme: &Aufnahme) -> Result<(Messdatei, Option<Messdatei>), String> {
    let ergebnis = crate::analyse::auswerten(aufnahme)?;
    fall_schreiben(ordner, aufnahme, &ergebnis)?;
    let erste = Messdatei { schema: SCHEMA, fall: aufnahme.fall.clone(), ergebnis };
    let zweite = match crate::analyse::auswerten_zweit(aufnahme)? {
        Some((name, e)) => Some(zweiten_ausgang_schreiben(&ordner.join(name), &aufnahme.fall, name, &e)?),
        None => None,
    };
    Ok((erste, zweite))
}

/// Ergebnis des zweiten Ausgangs in seinen Unterordner schreiben.
pub fn zweiten_ausgang_schreiben(ordner: &Path, fall: &Fall, name: &str, ergebnis: &Ergebnis) -> Result<Messdatei, String> {
    let mut fall = fall.clone();
    fall.ausgang = Some(name.to_string());
    fall.name = format!("{}_{name}", fall.name);
    let messdatei = Messdatei { schema: SCHEMA, fall: fall.clone(), ergebnis: ergebnis.clone() };
    let fall_text = json_text(&fall, "fall.json")?;
    let daten_text = json_text(&messdatei, "daten.json")?;
    let bilder = bilder::fall(&fall.kandidat.name, ergebnis, None);
    let bericht = bericht::fall(&fall, ergebnis, &bilder, None, false);
    std::fs::create_dir_all(ordner).map_err(|e| format!("{}: {e}", ordner.display()))?;
    schreiben(&ordner.join("fall.json"), &fall_text)?;
    schreiben(&ordner.join("daten.json"), &daten_text)?;
    for bild in &bilder {
        schreiben(&ordner.join(&bild.name), &bild.svg)?;
    }
    schreiben(&ordner.join("bericht.md"), &bericht)?;
    Ok(messdatei)
}

/// Rohaufnahme eines Falls lesen (`fall.json`, `stimulus.wav`, `antwort.wav`).
pub fn aufnahme_lesen(ordner: &Path) -> Result<Aufnahme, String> {
    let fall: Fall = json_lesen(&ordner.join("fall.json"))?;
    let stimulus = wav::lesen(&ordner.join("stimulus.wav"), fall.abtastrate)?;
    let antwort = wav::lesen(&ordner.join("antwort.wav"), fall.abtastrate)?;
    if stimulus.len() != antwort.len() {
        return Err(format!("{}: Testsignal und Antwort sind verschieden lang ({} und {} Samples)", ordner.display(), stimulus.len(), antwort.len()));
    }
    Ok(Aufnahme { fall, stimulus, antwort })
}

/// `daten.json` eines Falls lesen.
pub fn messdatei_lesen(ordner: &Path) -> Result<Messdatei, String> {
    json_lesen(&ordner.join("daten.json"))
}

/// `leistung.json` in den Ordner eines Falls schreiben, dazu `leistung.md` mit denselben Zahlen
/// in Worten. Liegt schon ein `bericht.md` im Ordner, bekommt er einen festen Abschnitt mit dem
/// Verweis auf `leistung.md`; die Zahlen selbst stehen nie im Bericht, damit er von Lauf zu Lauf
/// gleich bleibt. Für den Vergleich zweier Läufe gehören `leistung.json` und `leistung.md` in
/// die Ausnahmen von [`hashes`].
pub fn leistung_schreiben(ordner: &Path, leistung: &Leistung) -> Result<(), String> {
    let text = json_text(leistung, "leistung.json")?;
    std::fs::create_dir_all(ordner).map_err(|e| format!("{}: {e}", ordner.display()))?;
    schreiben(&ordner.join("leistung.json"), &text)?;
    schreiben(&ordner.join("leistung.md"), &bericht::leistung(leistung))?;
    // Den Bericht neu setzen, falls der Fall schon geschrieben ist. Dazu wird nichts neu
    // gerechnet: Bilder und Zahlen bleiben, nur der Verweis kommt dazu.
    let bericht_pfad = ordner.join("bericht.md");
    if bericht_pfad.is_file() {
        let alt = lesen(&bericht_pfad)?;
        if !alt.contains("(leistung.md)") {
            schreiben(&bericht_pfad, &format!("{}\n\n{}", alt.trim_end(), bericht::LEISTUNG_ABSCHNITT))?;
        }
    }
    Ok(())
}

/// `vergleich.json` aus dem Ordner eines Vergleichs lesen, Zahlen exakt.
pub fn vergleich_lesen(ordner: &Path) -> Result<Vergleich, String> {
    json_lesen(&ordner.join("vergleich.json"))
}

fn vergleichen_mit_hinweisen(a: &Messdatei, b: &Messdatei) -> Result<(Vergleich, Vec<String>), String> {
    let (na, nb) = bilder::seiten_namen(&a.fall.kandidat.name, &a.fall.name, &b.fall.kandidat.name, &b.fall.name);
    if a.ergebnis.art() != b.ergebnis.art() {
        return Err(format!("Vergleich nicht möglich: „{na}“ ist ein Ergebnis der Art {}, „{nb}“ der Art {}", a.ergebnis.art(), b.ergebnis.art()));
    }
    if a.fall.abtastrate != b.fall.abtastrate {
        return Err(format!("Vergleich nicht möglich: verschiedene Abtastraten ({} Hz und {} Hz)", a.fall.abtastrate, b.fall.abtastrate));
    }
    if a.fall.plan != b.fall.plan {
        return Err(format!("Vergleich nicht möglich: „{na}“ und „{nb}“ sind mit verschiedenen Testsignalen gemessen (Plan in fall.json)"));
    }
    vergleich::ergebnisse(&na, &a.ergebnis, &nb, &b.ergebnis)
}

/// Zwei Ergebnisse derselben Art vergleichen (Verfahren 7).
///
/// Fehler, wenn Art, Abtastrate oder Plan verschieden sind. Alle Differenzen sind B − A.
/// „Größte Abweichung“ und „mittlere Abweichung“ sind Beträge; Kennzahlen mit „B − A“ im Namen
/// tragen ein Vorzeichen. Haben zwei Frequenzgänge verschiedene Raster (ein Sweep hat Punkte
/// ausgelassen, oder die FFT-Längen sind wegen verschiedener Latenz verschieden), werden nur
/// Punkte mit exakt gleicher Frequenz verglichen; die Kennzahl „Raster: gemeinsame Punkte“
/// meldet das. Obertöne unter −120 dBFS zählen wie −120 dBFS.
pub fn vergleichen(a: &Messdatei, b: &Messdatei) -> Result<Vergleich, String> {
    vergleichen_mit_hinweisen(a, b).map(|(v, _)| v)
}

/// Vergleich in `ordner` schreiben: `vergleich.json`, `vergleich.md` und Bilder mit beiden
/// Kurven übereinander und der Differenz.
pub fn vergleich_schreiben(ordner: &Path, a: &Messdatei, b: &Messdatei) -> Result<Vergleich, String> {
    let (v, hinweise) = vergleichen_mit_hinweisen(a, b)?;
    let text = json_text(&v, "vergleich.json")?;
    let bilder = bilder::vergleich(&a.ergebnis, &b.ergebnis, &v);
    let bericht = bericht::vergleich(a, b, &v, &hinweise, &bilder);
    std::fs::create_dir_all(ordner).map_err(|e| format!("{}: {e}", ordner.display()))?;
    schreiben(&ordner.join("vergleich.json"), &text)?;
    for bild in &bilder {
        schreiben(&ordner.join(&bild.name), &bild.svg)?;
    }
    schreiben(&ordner.join("vergleich.md"), &bericht)?;
    Ok(v)
}
