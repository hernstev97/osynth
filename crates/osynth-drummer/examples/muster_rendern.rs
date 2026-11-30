//! Rendert die Stile mit ihren Werks-Kits als WAV, zum Anhören ohne Step-Sequencer.
//!
//! `cargo run --release -p osynth-drummer --example muster_rendern -- <ordner> [takte] [laut] [komplex] [saat]`
//!
//! Es entsteht `<ordner>/<stil>.wav` (Mono, 48 kHz, 24 Bit) im typischen Tempo des
//! Stils, mit Swing, Spitze bei −12 dBFS. Abgespielt wird nichts. Beim Anhören
//! leise anfangen.
//!
//! Das ist ein schlichter Renderer nur für dieses Beispiel: Anschlag wird zu
//! Lautstärke, die geschlossene Hat schneidet die offene ab. In OSYNTH spielt der
//! Step-Sequencer die Muster.

use std::fs;
use std::io;
use std::path::Path;

use osynth_drummer::klang::{self, ABTASTRATE, Kit};
use osynth_drummer::{DrumMuster, DrummerEinstellungen, Rolle, Stil, Taktart, erzeuge};

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(ordner) = args.first() else {
        eprintln!("Aufruf: muster_rendern <ordner> [takte] [laut] [komplex] [saat]");
        std::process::exit(2);
    };
    let zahl = |i: usize, vorgabe: f32| args.get(i).and_then(|a| a.parse().ok()).unwrap_or(vorgabe);
    let takte = args.get(1).and_then(|a| a.parse().ok()).unwrap_or(8);
    fs::create_dir_all(ordner)?;

    for stil in Stil::ALLE {
        let mut e = DrummerEinstellungen::fuer_stil(stil);
        e.laut = zahl(2, 0.6);
        e.komplex = zahl(3, 0.5);
        e.saat = args.get(4).and_then(|a| a.parse().ok()).unwrap_or(1);
        e.fills.haeufigkeit = 1.0;
        let muster = erzeuge(&e, takte, Taktart::VIER_VIERTEL).expect("4/4 geht immer");
        let bpm = f64::from(stil.tempo().typisch);
        let kit = klang::kit(stil.kit());
        let audio = rendern(&muster, &kit, bpm);
        let pfad = Path::new(ordner).join(format!("{}.wav", stil.kennung()));
        fs::write(&pfad, klang::wav_bytes(&audio, ABTASTRATE))?;
        println!(
            "{} · {} · Kit {} · {bpm:.0} BPM · {takte} Takte → {}",
            stil.name(),
            stil.grundmuster_namen()[e.grundmuster_index()],
            kit.art.name(),
            pfad.display()
        );
        print!("{}", muster.als_text());
        println!();
    }
    Ok(())
}

/// Mischt das Muster mit den Klängen des Kits. Spitze bei −12 dBFS.
fn rendern(muster: &DrumMuster, kit: &Kit, bpm: f64) -> Vec<f32> {
    let sr = f64::from(ABTASTRATE);
    let je_schlag = 60.0 / bpm * sr;
    let laenge = (muster.laenge_in_schlaegen() * je_schlag) as usize + ABTASTRATE as usize;
    let mut aus = vec![0.0f32; laenge];
    let einsatz = |step: usize| (muster.step_in_schlaegen_mit_swing(step) * je_schlag) as usize;

    // Einsätze der geschlossenen Hat: Sie schneidet eine klingende offene Hat ab.
    let hat_zu: Vec<usize> = muster
        .zeile(Rolle::HatZu)
        .map(|z| z.schlaege().map(|(i, _)| einsatz(i)).collect())
        .unwrap_or_default();

    for zeile in &muster.zeilen {
        let klang = &kit.klang(zeile.rolle).samples;
        let einsaetze: Vec<(usize, u8)> = zeile.schlaege().map(|(i, a)| (einsatz(i), a)).collect();
        for (n, &(start, anschlag)) in einsaetze.iter().enumerate() {
            let pegel = (f32::from(anschlag) / 127.0).powf(1.5);
            // Ende: der nächste Schlag derselben Rolle, bei der offenen Hat auch die
            // nächste geschlossene.
            let mut ende = einsaetze.get(n + 1).map_or(usize::MAX, |&(s, _)| s);
            if zeile.rolle == Rolle::HatOffen
                && let Some(&zu) = hat_zu.iter().find(|&&s| s > start)
            {
                ende = ende.min(zu);
            }
            let blende = 240; // 5 ms
            for (i, s) in klang.iter().enumerate() {
                let ziel = start + i;
                if ziel >= aus.len() || ziel >= ende.saturating_add(blende) {
                    break;
                }
                let aus_blende = if ziel >= ende {
                    1.0 - (ziel - ende) as f32 / blende as f32
                } else {
                    1.0
                };
                aus[ziel] += s * pegel * aus_blende;
            }
        }
    }

    let spitze = aus.iter().fold(0.0f32, |m, s| m.max(s.abs())).max(1e-9);
    let faktor = 10f32.powf(-12.0 / 20.0) / spitze;
    aus.iter().map(|s| s * faktor).collect()
}
