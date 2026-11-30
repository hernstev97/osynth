//! Schreibt die Werks-Kits als WAV-Dateien und zeigt ihre Messwerte.
//!
//! `cargo run --release -p osynth-drummer --example kits_schreiben -- <ordner>`
//!
//! Es entsteht `<ordner>/<kit>/<rolle>.wav` (Mono, 48 kHz, 24 Bit). Ohne Ordner
//! werden nur die Messwerte gezeigt. Abgespielt wird nichts.
//!
//! Mit `genau` als zweiter Angabe (oder statt des Ordners) kommen je Klang die
//! Energie in vier Bändern, die Hüllkurve und die ersten Samples dazu.

use std::fs;
use std::io;
use std::path::Path;

use osynth_drummer::klang::{self, KitArt, Klang};
use osynth_drummer::{Rolle, messung};

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let genau = args.iter().any(|a| a == "genau");
    let ordner = args.into_iter().find(|a| a != "genau");
    for art in KitArt::ALLE {
        let start = std::time::Instant::now();
        let kit = klang::kit(art);
        let dauer = start.elapsed();
        println!(
            "Kit „{}“ – {} (gerechnet in {:.0} ms)",
            art.name(),
            art.beschreibung(),
            dauer.as_secs_f64() * 1000.0
        );
        println!(
            "  {:<10} {:>7} {:>8} {:>8} {:>9} {:>11} {:>9} {:>9}",
            "Rolle", "Länge", "Spitze", "RMS", "Gleich", "Schwerpunkt", "Grundton", "−40 dB in"
        );
        for k in &kit.klaenge {
            println!("  {}", zeile(k));
            if genau {
                println!("{}", einzelheiten(k));
            }
        }
        if let Some(ordner) = &ordner {
            let ziel = Path::new(ordner).join(art.kennung());
            fs::create_dir_all(&ziel)?;
            for k in &kit.klaenge {
                fs::write(ziel.join(format!("{}.wav", k.rolle.kennung())), k.wav_bytes())?;
            }
            println!("  geschrieben nach {}", ziel.display());
        }
        println!();
    }
    if ordner.is_none() {
        println!("Kein Ordner angegeben, nichts geschrieben.");
    }
    Ok(())
}

fn zeile(k: &Klang) -> String {
    let x = &k.samples;
    let sr = k.abtastrate;
    // Grundton nur für Rollen mit Tonhöhe, gemessen im Ausklang, wenn die Tonhöhe
    // angekommen ist (bei der Snare der Körper kurz nach dem Anschlag).
    let grundton = match k.rolle {
        Rolle::Kick | Rolle::TomTief | Rolle::TomHoch | Rolle::Perc => {
            Some(messung::grundton_hz(x, sr, 0.12, 0.4, 30.0, 1000.0))
        }
        Rolle::Snare => Some(messung::grundton_hz(x, sr, 0.02, 0.12, 100.0, 500.0)),
        _ => None,
    };
    format!(
        "{:<10} {:>5.2} s {:>5.1} dB {:>5.1} dB {:>6.0} dB {:>8.0} Hz {:>9} {:>7.3} s",
        k.rolle.name(),
        k.dauer_s(),
        messung::spitze_dbfs(x),
        messung::rms_dbfs(x),
        messung::db(messung::gleichanteil(x).abs()),
        messung::schwerpunkt_hz(x, sr),
        grundton.map_or("–".to_string(), |f| format!("{f:.0} Hz")),
        messung::ausklingzeit_s(x, sr, 40.0),
    )
}

/// Bänder, Hüllkurve und Anfang eines Klangs als Zahlen.
fn einzelheiten(k: &Klang) -> String {
    let x = &k.samples;
    let sr = k.abtastrate;
    let baender = [(0.0, 200.0), (200.0, 1000.0), (1000.0, 5000.0), (5000.0, 24_000.0)];
    let anteile: Vec<String> = baender
        .iter()
        .map(|&(von, bis)| format!("{:>3.0} %", 100.0 * messung::band_anteil(x, sr, von, bis)))
        .collect();
    // Hüllkurve: Spitze in Fenstern von 10 ms, in dB unter der Spitze des Klangs.
    let max = f64::from(messung::spitze(x));
    let huelle: Vec<String> = [0.0, 0.01, 0.02, 0.05, 0.1, 0.2, 0.4, 0.8]
        .iter()
        .filter_map(|&t| {
            let a = (t * f64::from(sr)) as usize;
            let b = (a + sr as usize / 100).min(x.len());
            (a < b).then(|| {
                let pegel = messung::db(f64::from(messung::spitze(&x[a..b])) / max);
                format!("{:.0} ms {:.0}", t * 1000.0, pegel)
            })
        })
        .collect();
    let anfang: Vec<String> = x.iter().take(8).map(|s| format!("{s:+.4}")).collect();
    let ende: Vec<String> = x[x.len().saturating_sub(3)..]
        .iter()
        .map(|s| format!("{s:+.5}"))
        .collect();
    format!(
        "      Bänder <200 | <1k | <5k | >5k: {}\n      Hüllkurve (dB): {}\n      Spitze nach {:.1} ms · Anfang {} · Ende {}",
        anteile.join(" | "),
        huelle.join(" · "),
        messung::anstieg_s(x, sr) * 1000.0,
        anfang.join(" "),
        ende.join(" "),
    )
}
