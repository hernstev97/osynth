//! Zeigt Muster des Drummers als Text.
//!
//! `cargo run -p osynth-drummer --example muster_zeigen -- [stil] [laut] [komplex] [saat] [takte] [grundmuster]`
//!
//! Ohne Angaben: alle Stile mit dem Feld in der Mitte, 4 Takte.
//! `X` = laut (ab 100), `x` = mittel, `o` = leise (unter 50), `.` = aus.

use osynth_drummer::{DrummerEinstellungen, Stil, Taktart, erzeuge};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let stile: Vec<Stil> = match args.first() {
        Some(name) => {
            let gesucht = name.to_lowercase().replace([' ', '-', '_', '&'], "");
            let treffer: Vec<Stil> = Stil::ALLE
                .into_iter()
                .filter(|s| {
                    s.name()
                        .to_lowercase()
                        .replace([' ', '-', '_', '&'], "")
                        .starts_with(&gesucht)
                })
                .collect();
            if treffer.is_empty() {
                let namen: Vec<&str> = Stil::ALLE.iter().map(|s| s.name()).collect();
                eprintln!("Unbekannter Stil „{name}“. Es gibt: {}", namen.join(", "));
                std::process::exit(2);
            }
            treffer
        }
        None => Stil::ALLE.to_vec(),
    };
    let zahl = |i: usize, vorgabe: f32| -> f32 {
        args.get(i).and_then(|a| a.parse().ok()).unwrap_or(vorgabe)
    };
    let takte = args.get(4).and_then(|a| a.parse().ok()).unwrap_or(4);

    for stil in stile {
        let mut e = DrummerEinstellungen::fuer_stil(stil);
        e.laut = zahl(1, 0.5);
        e.komplex = zahl(2, 0.5);
        e.saat = args.get(3).and_then(|a| a.parse().ok()).unwrap_or(1);
        e.grundmuster = args.get(5).and_then(|a| a.parse().ok());
        let muster = erzeuge(&e, takte, Taktart::VIER_VIERTEL).expect("4/4 geht immer");
        let tempo = stil.tempo();
        println!(
            "{} · {} · {} Takte {} · {} · Swing {:.0} % · {:.0}–{:.0} BPM · laut {:.2} · komplex {:.2} · Saat {}",
            stil.name(),
            stil.grundmuster_namen()[e.grundmuster_index()],
            muster.takte,
            muster.taktart,
            muster.schrittweite.name(),
            muster.swing * 100.0,
            tempo.von,
            tempo.bis,
            e.laut,
            e.komplex,
            e.saat,
        );
        print!("{}", muster.als_text());
        println!();
    }
}
