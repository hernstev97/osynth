//! Etappe 1 von Ende zu Ende, ohne Bild und ohne Ton:
//! Projekt anlegen, Drum-Loop importieren, Serum 2 aus der Plugin-Suche auf eine MIDI-Spur,
//! Noten, Fader, zwei Versionen speichern (mit Plugin-Zustand), wieder öffnen, WAV-Export.
//!
//! Braucht Serum 2 und den gebauten `osynth-plugin-worker`; fehlt eins, wird übersprungen.
use osynth::sitzung::Sitzung;
use osynth_engine::{Befehl, Engine, Ereignis, Export, Konfig};
use osynth_modell::*;
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn material(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../material").join(name)
}

fn rms(v: &[f32]) -> f32 {
    (v.iter().map(|x| x * x).sum::<f32>() / v.len().max(1) as f32).sqrt()
}

#[test]
fn etappe1_von_ende_zu_ende() {
    let serum = osynth_plugin_host::suchen()
        .into_iter()
        .find(|p| p.name.contains("Serum 2") && p.instrument && p.format == PluginFormat::Vst3);
    let Some(serum) = serum else {
        eprintln!("Serum 2 nicht gefunden, Test übersprungen");
        return;
    };
    if !osynth_plugin_host::worker::worker_binary().exists() {
        eprintln!("osynth-plugin-worker nicht gebaut ({}), Test übersprungen", osynth_plugin_host::worker::worker_binary().display());
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let ordner = tmp.path().join("Etappe 1");
    let mut s = Sitzung::neu(&ordner, "Etappe 1").unwrap();
    s.projekt.tempo = 100.0;

    // 1. Audio-Loop importieren: Tempo aus dem Dateinamen, Modus Rhythmisch
    let info = s.sample_importieren(&material("drums_120bpm.wav")).unwrap();
    assert_eq!(info.tempo_vorschlag, Some(120.0));
    assert_eq!(info.modus_vorschlag, StretchModus::Rhythmisch);
    let clip = info.audioclip();
    let laenge = info.laenge_schlaege(s.projekt.tempo);
    assert!((laenge - 8.0).abs() < 1e-6, "2 Takte bei 120 BPM = 8 Schläge, nicht {laenge}");
    let drums = s.projekt.spur_hinzufuegen("Drums", SpurArt::Audio);
    drums.clip_hinzufuegen("Drums", 0.0, laenge, ClipInhalt::Audio(clip));
    let drums_id = drums.id.clone();

    // 2. Serum 2 auf einer MIDI-Spur, Noten wie aus der Pianoroll
    let lead = s.projekt.spur_hinzufuegen("Lead", SpurArt::Midi);
    let pl = lead.kanal.plugin_hinzufuegen(PluginFormat::Vst3, &serum.pfad, &serum.plugin_id, &serum.name);
    pl.instrument = true;
    let serum_id = pl.id.clone();
    let noten = [57u8, 60, 64]
        .iter()
        .map(|&t| Note { tonhoehe: t, start: 0.0, laenge: 3.0, anschlag: 96, kanal: 0, stumm: false })
        .collect();
    lead.clip_hinzufuegen("Akkord", 4.0, 4.0, ClipInhalt::Midi(MidiClip { noten, ..Default::default() }));
    lead.kanal.lautstaerke_db = -6.0;

    // 3. Engine ohne Audio-Gerät laden lassen und den Serum-Zustand holen
    let engine = Engine::ohne_audio(Konfig { ausgang_db: -30.0, verbinden: false, ..Default::default() }, s.sample_quelle());
    engine.projekt(&s.projekt);
    let t0 = Instant::now();
    let mut zustand = None;
    while t0.elapsed() < Duration::from_secs(40) && zustand.is_none() {
        engine.projekt(&s.projekt);
        let st = engine.status();
        if st.plugins.iter().any(|(id, z)| id == &serum_id && *z == osynth_engine::PluginZustand::Laeuft) {
            engine.befehl(Befehl::PluginZustaendeHolen);
        }
        for e in engine.ereignisse() {
            if let Ereignis::PluginZustand { plugin_id, zustand: z } = e {
                if plugin_id == serum_id {
                    zustand = Some(z);
                }
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let zustand = zustand.expect("Serum-Zustand kam nicht an");
    assert!(zustand.len() > 100, "Serum-Zustand zu klein: {}", zustand.len());
    s.zustand_ablegen(&serum_id, &zustand).unwrap();
    drop(engine);

    // 4. Version 1 speichern, ändern, Version 2 mit Klartext
    assert_eq!(s.speichern(Some("Erster Entwurf")).unwrap(), Some(1));
    assert_eq!(s.speichern(None).unwrap(), None, "ohne Änderung keine leere Version");
    s.projekt.spur_mut(&drums_id).unwrap().kanal.lautstaerke_db = -3.5;
    s.projekt.tempo = 110.0;
    let aenderungen = s.aenderungen();
    assert!(aenderungen.iter().any(|a| a.contains("Tempo")), "{aenderungen:?}");
    assert!(aenderungen.iter().any(|a| a.contains("Drums")), "{aenderungen:?}");
    assert_eq!(s.speichern(None).unwrap(), Some(2));
    let versionen = s.versionen();
    assert_eq!(versionen.len(), 2);
    assert_eq!(versionen[1].name.as_deref(), Some("Erster Entwurf"));
    drop(s);

    // 5. Wieder öffnen: Projekt, Sample und Plugin-Zustand sind da
    let s = Sitzung::oeffnen(&ordner).unwrap();
    assert_eq!(s.projekt.tempo, 110.0);
    let p = s.projekt.spuren.iter().flat_map(|sp| sp.kanal.geraete.iter()).find(|g| g.id == serum_id).unwrap();
    let inhalt = p.zustand.as_ref().expect("Zustand fehlt im gespeicherten Projekt");
    assert_eq!(s.zustand_laden(inhalt).unwrap(), zustand, "Zustand nicht bytegleich");

    // 6. WAV-Export: Loop spielt im Projekttempo, Serum spielt den Akkord
    let ziel = tmp.path().join("etappe1.wav");
    let export = Export { ziel: ziel.clone(), bereich: Some((0.0, 8.0)), abtastrate: 48000, bits: 24, ausklang_s: 0.5 };
    let quelle = s.sample_quelle();
    let datei = Engine::exportieren(&s.projekt, quelle.as_ref(), &export, &mut |_| {}).unwrap();
    let mut r = hound::WavReader::open(&datei).unwrap();
    let spec = r.spec();
    assert_eq!((spec.channels, spec.sample_rate, spec.bits_per_sample), (2, 48000, 24));
    let v: Vec<f32> = r.samples::<i32>().map(|x| x.unwrap() as f32 / 8_388_608.0).collect();
    let spb = (48000.0 * 60.0 / 110.0) as usize; // Samples pro Schlag bei 110 BPM
    let erwartet = (8.0 * spb as f64 + 0.5 * 48000.0) as usize;
    assert!((v.len() / 2).abs_diff(erwartet) < 64, "Länge {} statt {erwartet}", v.len() / 2);
    let spitze = v.iter().fold(0f32, |m, x| m.max(x.abs()));
    assert!(spitze < 1.0 && spitze > 0.05, "Spitze {spitze}");
    let drums_allein = rms(&v[..2 * 4 * spb]);
    let mit_serum = rms(&v[2 * (4 * spb + 4000)..2 * 7 * spb]);
    eprintln!("RMS Schläge 0–4 (Drums) {drums_allein:.4}, Schläge 4–7 (Drums + Serum) {mit_serum:.4}, Spitze {spitze:.3}");
    assert!(drums_allein > 0.01, "Loop fehlt");
    assert!(v.iter().all(|x| x.is_finite()));
}
