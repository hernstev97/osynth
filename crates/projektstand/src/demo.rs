//! Vorführung: das ganze Szenario einmal durchspielen, mit lesbarer Ausgabe.
//! Die DAW-Bedienung wird hier durch direkte Änderungen am Projektmodell ersetzt.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use projektstand::sicherung::ziel_einrichten;
use projektstand::vergleich::als_text;
use projektstand::modell::{Makro, Note, Send, StretchModus, neue_id};
use projektstand::{
    ClipInhalt, Fehler, KanalBearbeiten, MidiClip, PluginBearbeiten, PluginFormat, Projekt, ProjektBearbeiten,
    Projektspeicher, SpurArt, SpurBearbeiten,
};

use crate::{
    Abbruch, sample_text, spur_suchen_text, status, varianten_text, wiederherstellen_text,
    zeitleiste,
};

const MARKE: &str = ".projektstand-demo";

fn titel(t: &str) {
    println!("\n━━━ {t} ━━━");
}

fn eingerueckt(text: &str) {
    for z in text.lines() {
        println!("  {z}");
    }
}

/// Einfache 16-Bit-Mono-WAV-Datei.
fn wav(pfad: &Path, sekunden: f64, mut signal: impl FnMut(f64) -> f64) -> std::io::Result<()> {
    let rate = 44_100u32;
    let n = (sekunden * rate as f64) as u32;
    let mut daten = Vec::with_capacity(44 + n as usize * 2);
    daten.extend_from_slice(b"RIFF");
    daten.extend_from_slice(&(36 + n * 2).to_le_bytes());
    daten.extend_from_slice(b"WAVEfmt ");
    daten.extend_from_slice(&16u32.to_le_bytes());
    daten.extend_from_slice(&1u16.to_le_bytes()); // PCM
    daten.extend_from_slice(&1u16.to_le_bytes()); // mono
    daten.extend_from_slice(&rate.to_le_bytes());
    daten.extend_from_slice(&(rate * 2).to_le_bytes());
    daten.extend_from_slice(&2u16.to_le_bytes());
    daten.extend_from_slice(&16u16.to_le_bytes());
    daten.extend_from_slice(b"data");
    daten.extend_from_slice(&(n * 2).to_le_bytes());
    for i in 0..n {
        let t = i as f64 / rate as f64;
        let s = (signal(t).clamp(-1.0, 1.0) * 32_000.0) as i16;
        daten.extend_from_slice(&s.to_le_bytes());
    }
    fs::write(pfad, daten)
}

/// Acht Achtel, A-Moll-Arpeggio
fn hook() -> Vec<Note> {
    [57u8, 60, 64, 69, 64, 60, 57, 52]
        .iter()
        .enumerate()
        .map(|(i, &t)| Note { tonhoehe: t, start: i as f64 * 0.5, laenge: 0.5, anschlag: 100, kanal: 0, stumm: false })
        .collect()
}

fn kick(tiefe: f64) -> impl FnMut(f64) -> f64 {
    move |t| {
        (std::f64::consts::TAU * (tiefe + 120.0 * (-t * 30.0).exp()) * t).sin() * (-t * 8.0).exp()
    }
}

pub fn vorfuehren(arbeitsordner: &Path) -> Result<(), Abbruch> {
    let io = |e: std::io::Error| Abbruch::Fehler(Fehler::Io(e));
    if arbeitsordner.exists() {
        if !arbeitsordner.join(MARKE).exists() {
            return Err(Abbruch::Text(format!(
                "‚{}‘ gibt es schon und ist kein Demo-Ordner – bitte einen anderen Ordner angeben",
                arbeitsordner.display()
            )));
        }
        fs::remove_dir_all(arbeitsordner).map_err(io)?;
    }
    fs::create_dir_all(arbeitsordner).map_err(io)?;
    fs::write(
        arbeitsordner.join(MARKE),
        "Von ‚projektstand demo‘ angelegt, darf gelöscht werden.\n",
    )
    .map_err(io)?;

    // „Downloads“-Ordner mit Samples, die später verschwinden
    let downloads = arbeitsordner.join("Downloads");
    let neue_samples = arbeitsordner.join("Neue Samples");
    fs::create_dir_all(&downloads).map_err(io)?;
    fs::create_dir_all(&neue_samples).map_err(io)?;
    wav(&downloads.join("kick.wav"), 0.5, kick(50.0)).map_err(io)?;
    let mut zufall = 12345u32;
    wav(&downloads.join("vocal.wav"), 2.0, move |t| {
        zufall = zufall.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        let rauschen = (zufall >> 16) as f64 / 32_768.0 - 1.0;
        0.4 * (std::f64::consts::TAU * 220.0 * t).sin() + 0.05 * rauschen
    })
    .map_err(io)?;
    fs::copy(
        downloads.join("kick.wav"),
        arbeitsordner.join("kick-kopie.wav"),
    )
    .map_err(io)?;
    wav(&neue_samples.join("kick.wav"), 0.5, kick(45.0)).map_err(io)?;

    let ordner = arbeitsordner.join("Nachtfahrt");

    // ── 1 ──────────────────────────────────────────────────────────────
    titel("1. Projekt anlegen, Samples übernehmen, speichern");
    let mut p = Projekt::neu("Nachtfahrt", 120.0);
    let s = Projektspeicher::anlegen(&ordner, &p)?;
    println!("Projekt „Nachtfahrt“ angelegt in {}", ordner.display());

    let (kick_s, neu) = s.sample_uebernehmen_mit_info(&downloads.join("kick.wav"))?;
    println!("{}", sample_text(&kick_s.datei, kick_s.bytes, neu));
    let (vocal_s, neu) = s.sample_uebernehmen_mit_info(&downloads.join("vocal.wav"))?;
    println!("{}", sample_text(&vocal_s.datei, vocal_s.bytes, neu));
    let (_, neu) = s.sample_uebernehmen_mit_info(&arbeitsordner.join("kick-kopie.wav"))?;
    println!("{}", sample_text("kick-kopie.wav", 0, neu));

    let drums = p.spur_hinzufuegen("Drums", SpurArt::Audio);
    drums.kanal.lautstaerke_db = -6.0;
    drums.audioclip_hinzufuegen(kick_s.clone(), 0.0, 16.0);

    let serum_zustand = s.zustand_ablegen(b"SERUM2\0preset=Night Lead;wavetable=Basic Shapes")?;
    let synth = p.spur_hinzufuegen("Synth", SpurArt::Midi);
    let serum = synth.kanal.plugin_hinzufuegen(
        PluginFormat::Vst3,
        "~/.vst3/Serum2.vst3",
        "56535458667350736572756d20320000",
        "Serum 2",
    );
    serum.instrument = true;
    serum
        .parameter_setzen("Cutoff", 0.40)
        .parameter_setzen("Resonance", 0.20);
    serum.zustand = Some(serum_zustand);
    synth.clip_hinzufuegen("Hook", 0.0, 16.0, ClipInhalt::Midi(MidiClip { noten: hook(), ..Default::default() }));

    let surge_zustand = s.zustand_ablegen(b"<surge patch='Warm Pad' />")?;
    let pad = p.spur_hinzufuegen("Pad", SpurArt::Midi);
    pad.kanal.lautstaerke_db = -9.0;
    pad.kanal.pan = -0.3;
    let surge = pad.kanal.plugin_hinzufuegen(
        PluginFormat::Clap,
        "~/.clap/Surge XT.clap",
        "org.surge-synth-team.surge-xt",
        "Surge XT",
    );
    surge.instrument = true;
    surge.parameter_setzen("Filter 1 Cutoff", 0.55);
    surge.zustand = Some(surge_zustand);

    let vocals = p.spur_hinzufuegen("Vocals", SpurArt::Audio);
    vocals.audioclip_hinzufuegen(vocal_s.clone(), 16.0, 32.0);

    println!("Speichern → {}", s.speichern(&p, None)?.text());
    println!(
        "Nochmal speichern ohne Änderung → {}",
        s.speichern(&p, None)?.text()
    );

    // ── 2 ──────────────────────────────────────────────────────────────
    titel("2. Weiterarbeiten und speichern");
    p.tempo = 128.0;
    p.spur_nach_name_mut("Drums").expect("Drums").kanal.lautstaerke_db = -3.5;
    let lead = p.spur_nach_name_mut("Synth").expect("Synth");
    lead.name = "Lead".into();
    lead.kanal
        .plugin_nach_name_mut("Serum 2")
        .expect("Serum")
        .parameter_setzen("Cutoff", 0.62);
    let vocals = p.spur_nach_name_mut("Vocals").expect("Vocals");
    vocals
        .kanal
        .plugin_hinzufuegen(PluginFormat::Vst3, "~/.vst3/yabridge/FabFilter Pro-Q 4.vst3", "pro-q-4", "Pro-Q 4")
        .parameter_setzen("Band 1 Gain", 0.45);
    p.spur_hinzufuegen("Bass", SpurArt::Midi);
    println!("Speichern → {}", s.speichern(&p, None)?.text());
    println!("Was hat sich geändert? (Version 1 → Version 2)");
    eingerueckt(&als_text(&s.vergleichen(1, 2)?));

    // ── 3 ──────────────────────────────────────────────────────────────
    titel("3. Mixen und arrangieren: Bus, Send, Noten, Stretch, Makro, Loop");
    let hall = p.bus_hinzufuegen("Hall").id.clone();
    let vocals = p.spur_nach_name_mut("Vocals").expect("Vocals");
    vocals.kanal.sends.push(Send { id: neue_id("send"), ziel: hall, pegel_db: -12.0, vor_fader: false, aus: false });
    if let ClipInhalt::Audio(a) = &mut vocals.clips[0].inhalt {
        a.modus = StretchModus::Tonal;
        a.halbtoene = 2.0;
        a.quell_tempo = Some(120.0);
    }
    let lead = p.spur_nach_name_mut("Lead").expect("Lead");
    if let ClipInhalt::Midi(m) = &mut lead.clips[0].inhalt {
        for n in m.noten.iter_mut().skip(3) {
            n.tonhoehe += 2;
        }
    }
    lead.clips[0].laenge = 32.0;
    let serum = lead.kanal.plugin_nach_name_mut("Serum 2").expect("Serum");
    serum.makros.push(Makro { name: "Filter".into(), param_id: 0 });
    p.loop_bereich.an = true;
    p.loop_bereich.ende = 16.0;
    p.master.lautstaerke_db = -1.0;
    println!("Speichern → {}", s.speichern(&p, None)?.text());
    println!("Was hat sich geändert? (Version 2 → Version 3)");
    eingerueckt(&als_text(&s.vergleichen(2, 3)?));

    // ── 4 ──────────────────────────────────────────────────────────────
    titel("4. Kick austauschen, Pad löschen, als „Mixdown 1“ speichern");
    let (kick_neu, _) = s.sample_uebernehmen_mit_info(&neue_samples.join("kick.wav"))?;
    if let ClipInhalt::Audio(a) = &mut p.spur_nach_name_mut("Drums").expect("Drums").clips[0].inhalt {
        a.sample = kick_neu;
    }
    p.spur_entfernen("Pad");
    println!(
        "Speichern als „Mixdown 1“ → {}",
        s.speichern(&p, Some("Mixdown 1"))?.text()
    );
    println!("Was hat sich geändert? (Version 3 → Version 4)");
    eingerueckt(&als_text(&s.vergleichen(3, 4)?));

    // ── 5 ──────────────────────────────────────────────────────────────
    titel("5. Original-Samples löschen – ist trotzdem alles da?");
    fs::remove_dir_all(&downloads).map_err(io)?;
    fs::remove_dir_all(&neue_samples).map_err(io)?;
    fs::remove_file(arbeitsordner.join("kick-kopie.wav")).map_err(io)?;
    println!("Ordner ‚Downloads‘ und ‚Neue Samples‘ gelöscht.");
    println!("Ist alles gesichert?");
    eingerueckt(&s.pruefen(true)?.to_string());

    // ── 6 ──────────────────────────────────────────────────────────────
    titel("6. „Wo ist meine Pad-Spur?“ – eine Spur zurückholen");
    println!("{}", spur_suchen_text(&s, "Pad")?);
    let r = s.spur_zurueckholen(3, "Pad")?;
    println!("Spur ‚Pad‘ aus Version 3 zurückholen → {}", r.text());
    println!("Was hat sich geändert? (Version 4 → Version 5)");
    eingerueckt(&als_text(&s.vergleichen(4, 5)?));

    // ── 7 ──────────────────────────────────────────────────────────────
    titel("7. Variante „Remix-Idee“ von Version 3");
    let mut remix = s.variante_anlegen("Remix-Idee", Some(3))?;
    println!("Variante „Remix-Idee“ von Version 3 angelegt – jetzt aktiv.");
    remix.tempo = 140.0;
    remix.spur_nach_name_mut("Drums").expect("Drums").kanal.stumm = true;
    println!("Speichern → {}", s.speichern(&remix, None)?.text());
    println!("Was ist in der Remix-Idee anders als in Version 3?");
    eingerueckt(&als_text(&s.vergleichen(3, 6)?));
    print!("{}", zeitleiste(&s, "Remix-Idee")?);

    println!();
    let original = s.variante_wechseln("Original")?;
    println!(
        "Zurück zur Variante „Original“ → Stand von Version 5 (Tempo {}, Spuren: {})",
        original.tempo,
        original
            .spuren
            .iter()
            .map(|s| s.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    );
    let r = s.wiederherstellen(1)?;
    println!(
        "Version 1 wiederherstellen → {}",
        wiederherstellen_text(1, &r)
    );
    print!("{}", zeitleiste(&s, "Original")?);
    print!("{}", varianten_text(&s)?);

    // ── 8 ──────────────────────────────────────────────────────────────
    titel("8. Sicherung auf die zweite Platte");
    let platte = arbeitsordner.join("Sicherungsplatte");
    fs::create_dir_all(&platte).map_err(io)?;
    ziel_einrichten(&platte)?;
    println!("‚{}‘ als Sicherungsziel eingerichtet.", platte.display());
    println!("Erste Sicherung:");
    eingerueckt(&s.sichern(&platte, true)?.to_string());
    println!("Zweite Sicherung (nichts Neues):");
    eingerueckt(&s.sichern(&platte, false)?.to_string());
    let nicht_da = arbeitsordner.join("Platte-nicht-eingesteckt");
    match s.sichern(&nicht_da, false) {
        Err(e) => println!("Sicherung auf nicht angeschlossene Platte → ⚠ {e}"),
        Ok(_) => println!("(unerwartet: Sicherung ohne Platte hat geklappt)"),
    }
    print!("{}", status(&s)?);

    // ── 9 ──────────────────────────────────────────────────────────────
    titel("9. Ein Sample wird auf der Platte beschädigt");
    let kaputt = s.lager().pfad(&kick_s.inhalt);
    fs::set_permissions(&kaputt, fs::Permissions::from_mode(0o644)).map_err(io)?;
    let mut bytes = fs::read(&kaputt).map_err(io)?;
    bytes[1000] ^= 0xFF;
    fs::write(&kaputt, bytes).map_err(io)?;
    println!("(Ein Byte in ‚kick.wav‘ im Projekt verändert – wie ein Plattenfehler)");
    println!("Ist alles gesichert?");
    eingerueckt(&s.pruefen(true)?.to_string());
    let sicherung = Projektspeicher::oeffnen(&platte.join("Nachtfahrt"))?;
    println!("Reparieren aus der Sicherung:");
    eingerueckt(&s.reparieren(&sicherung)?.to_string());
    println!("Ist alles gesichert?");
    eingerueckt(&s.pruefen(true)?.to_string());

    println!("\nFertig. Alles liegt in {}", arbeitsordner.display());
    Ok(())
}
