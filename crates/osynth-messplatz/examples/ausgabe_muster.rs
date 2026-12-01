//! Schreibt je Art einen Musterfall und einen Vergleich nach `target/messplatz-muster/` (oder in
//! den Ordner, der als erstes Argument steht). Die Daten sind von Hand gebaut, nicht gemessen;
//! das Beispiel zeigt, wie Dateien, Bilder und Berichte des Messplatzes aussehen.
//!
//! `cargo run -p osynth-messplatz --example ausgabe_muster`
#[path = "../tests/ausgabe_muster/mod.rs"]
mod muster;

use muster::{KOMPRESSOR, Kompressor, kandidat, messdatei};
use osynth_messplatz::ausgabe;
use std::path::PathBuf;

fn main() -> Result<(), String> {
    let standard = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/messplatz-muster");
    let ziel = std::env::args().nth(1).map(PathBuf::from).unwrap_or_else(|| standard.clone());
    // Nur den eigenen Ordner unter target/ vorher leeren, nie einen Ordner aus dem Argument.
    if ziel == standard && ziel.exists() {
        std::fs::remove_dir_all(&ziel).map_err(|e| format!("{}: {e}", ziel.display()))?;
    }

    // Frequenzgang: Glocke +6 dB gegen ihre Sollkurve, dazu ein Hochpass mit Sperrbereich
    let laenge = 65_536 - 64;
    let (glocke_a, glocke_e) = muster::glockenfall("frequenzgang-glocke", "Prüfgerät Glocke", 1000.0, 6.0, laenge);
    let soll = muster::glocke_soll(1000.0, 6.0, laenge);
    ausgabe::fall_schreiben_mit_bezug(&ziel.join("frequenzgang-glocke"), &glocke_a, &glocke_e, Some(("Sollkurve aus der Formel", &soll)))?;
    ausgabe::leistung_schreiben(&ziel.join("frequenzgang-glocke"), &muster::leistung())?;

    let hochpass = [muster::hochpass(300.0, 0.541_196_1), muster::hochpass(300.0, 1.306_563)];
    let (a, e) = muster::impulsfall(
        "frequenzgang-hochpass",
        kandidat("Hochpass 300 Hz, 24 dB/Oktave", "referenz:{\"geraet\":\"hochpass\"}", &[]),
        &hochpass,
        0,
        laenge,
        true,
    );
    ausgabe::fall_schreiben(&ziel.join("frequenzgang-hochpass"), &a, &e)?;

    let (a, e) = muster::impulsfall(
        "frequenzgang-latenz",
        kandidat("Glocke mit 64 Samples Latenz", "clap:/pfad/zum/plugin.clap", &[("Gain", 0.4, "−6,0 dB")]),
        &[muster::glocke(3000.0, 1.0, -6.0)],
        64,
        laenge - 64,
        true,
    );
    ausgabe::fall_schreiben(&ziel.join("frequenzgang-latenz"), &a, &e)?;

    // Obertöne: tanh bei 1 kHz in drei Pegeln (gegen die Rechnung in 64 Bit), über der Frequenz
    // und als Raster aus Frequenz und Pegel
    let fenster = 16_384;
    let tanh = |drive: f64| move |x: f64| (drive * x).tanh();
    let pegel = |db: f64| 10f64.powf(db / 20.0);
    let k1 = 341; // rund 999 Hz
    let toene: Vec<(usize, f64)> = [-24.0, -12.0, 0.0].iter().map(|p| (k1, pegel(*p))).collect();
    let (ton_a, ton_e) = muster::obertonfall(
        "obertoene-pegel",
        kandidat("Verzerrer tanh", "referenz:{\"geraet\":\"tanh\",\"drive\":2.0}", &[]),
        fenster,
        &toene,
        tanh(2.0),
        true,
    );
    let (_, ton_soll) = muster::obertonfall("soll", kandidat("Soll", "", &[]), fenster, &toene, tanh(2.0), false);
    ausgabe::fall_schreiben_mit_bezug(&ziel.join("obertoene-pegel"), &ton_a, &ton_e, Some(("Rechnung in 64 Bit", &ton_soll)))?;

    let toene_f: Vec<(usize, f64)> = [35, 341, 1707, 3413].iter().map(|k| (*k, pegel(-6.0))).collect();
    let (a, e) = muster::obertonfall(
        "obertoene-frequenz",
        kandidat("Verzerrer tanh", "referenz:{\"geraet\":\"tanh\",\"drive\":2.0}", &[]),
        fenster,
        &toene_f,
        tanh(2.0),
        true,
    );
    ausgabe::fall_schreiben(&ziel.join("obertoene-frequenz"), &a, &e)?;

    let toene_r: Vec<(usize, f64)> = [35, 341, 1707].iter().flat_map(|k| [-18.0, -9.0, 0.0].map(|p| (*k, pegel(p)))).collect();
    let (a, e) = muster::obertonfall(
        "obertoene-raster",
        kandidat("Verzerrer Kubik", "referenz:{\"geraet\":\"kubik\"}", &[]),
        fenster,
        &toene_r,
        |x| x - x * x * x / 3.0,
        true,
    );
    ausgabe::fall_schreiben(&ziel.join("obertoene-raster"), &a, &e)?;

    // Kennlinie und Zeitverhalten eines Kompressors
    let (kenn_a, kenn_e) = muster::kennlinienfall("kennlinie-kompressor", "OSYNTH Kompressor", KOMPRESSOR, 0.02, true);
    let (_, kenn_soll) = muster::kennlinienfall("soll", "Soll", KOMPRESSOR, 0.0, true);
    ausgabe::fall_schreiben_mit_bezug(&ziel.join("kennlinie-kompressor"), &kenn_a, &kenn_e, Some(("Kennlinie aus der Formel", &kenn_soll)))?;

    let (zeit_a, zeit_e) = muster::sprungfall("zeitverhalten-kompressor", "OSYNTH Kompressor", KOMPRESSOR);
    ausgabe::fall_schreiben(&ziel.join("zeitverhalten-kompressor"), &zeit_a, &zeit_e)?;

    // Vergleiche: jeweils ein „Original“ gegen einen „Nachbau“, der leicht danebenliegt
    let (b_a, b_e) = muster::glockenfall("frequenzgang-glocke-nachbau", "Nachbau Glocke", 1000.0, 6.5, laenge);
    ausgabe::fall_schreiben(&ziel.join("frequenzgang-glocke-nachbau"), &b_a, &b_e)?;
    ausgabe::vergleich_schreiben(&ziel.join("vergleich-frequenzgang"), &messdatei(&glocke_a, &glocke_e), &messdatei(&b_a, &b_e))?;

    let (b_a, b_e) = muster::obertonfall(
        "obertoene-pegel-nachbau",
        kandidat("Nachbau Verzerrer", "eigen:verzerrer", &[]),
        fenster,
        &toene,
        |x| (2.2 * x).tanh() + 0.004 * x * x,
        true,
    );
    ausgabe::vergleich_schreiben(&ziel.join("vergleich-obertoene"), &messdatei(&ton_a, &ton_e), &messdatei(&b_a, &b_e))?;

    let nachbau = Kompressor { schwelle_db: -19.0, ratio: 3.6, knie_db: 8.0, attack_s: 0.013, release_s: 0.080, ..KOMPRESSOR };
    let (b_a, b_e) = muster::kennlinienfall("kennlinie-nachbau", "Nachbau Kompressor", nachbau, 0.0, true);
    ausgabe::vergleich_schreiben(&ziel.join("vergleich-kennlinie"), &messdatei(&kenn_a, &kenn_e), &messdatei(&b_a, &b_e))?;

    let (b_a, b_e) = muster::sprungfall("zeitverhalten-nachbau", "Nachbau Kompressor", nachbau);
    ausgabe::vergleich_schreiben(&ziel.join("vergleich-zeitverhalten"), &messdatei(&zeit_a, &zeit_e), &messdatei(&b_a, &b_e))?;

    let faelle = ausgabe::uebersicht_schreiben(
        &ziel,
        "Messplatz: Musterfälle",
        "Von Hand gebaute Beispiele für jede Art von Ergebnis. Die Zahlen sind nicht gemessen.",
    )?;
    let dateien = ausgabe::hashes(&ziel, &["leistung.json", "leistung.md"])?;
    println!("{faelle} Fälle, {} Dateien in {}", dateien.len(), ziel.display());
    Ok(())
}
