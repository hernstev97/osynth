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
use std::io::{self, Write};
use std::path::Path;

use osynth_drummer::klang::{self, KitArt, Klang};
use osynth_drummer::messung;

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let genau = args.iter().any(|a| a == "genau");
    let ordner = args.into_iter().find(|a| a != "genau");
    for art in KitArt::ALLE {
        let kit = klang::kit(art);
        println!("Kit „{}“ – {}", art.name(), art.beschreibung());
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
                wav_schreiben(&ziel.join(format!("{}.wav", k.rolle.kennung())), k)?;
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
    // Grundton im Ausklang, wenn die Tonhöhe angekommen ist.
    let grundton = messung::grundton_hz(x, sr, 0.12, 0.4, 30.0, 4000.0);
    format!(
        "{:<10} {:>5.2} s {:>5.1} dB {:>5.1} dB {:>6.0} dB {:>8.0} Hz {:>6.0} Hz {:>7.3} s",
        k.rolle.name(),
        k.dauer_s(),
        messung::spitze_dbfs(x),
        messung::rms_dbfs(x),
        messung::db(messung::gleichanteil(x).abs()),
        messung::schwerpunkt_hz(x, sr),
        grundton,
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

/// WAV mit 24 Bit PCM, Mono.
fn wav_schreiben(pfad: &Path, k: &Klang) -> io::Result<()> {
    let daten_bytes = (k.samples.len() * 3) as u32;
    let mut b = Vec::with_capacity(44 + daten_bytes as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + daten_bytes).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes()); // PCM
    b.extend_from_slice(&1u16.to_le_bytes()); // Mono
    b.extend_from_slice(&k.abtastrate.to_le_bytes());
    b.extend_from_slice(&(k.abtastrate * 3).to_le_bytes());
    b.extend_from_slice(&3u16.to_le_bytes());
    b.extend_from_slice(&24u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&daten_bytes.to_le_bytes());
    for s in &k.samples {
        let wert = (f64::from(s.clamp(-1.0, 1.0)) * 8_388_607.0).round() as i32;
        b.extend_from_slice(&wert.to_le_bytes()[..3]);
    }
    fs::File::create(pfad)?.write_all(&b)
}
