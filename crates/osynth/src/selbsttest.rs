//! `osynth --selbsttest <ordner>`: schneller Rauchtest ohne Fenster und ohne Ton.
//!
//! Legt in `<ordner>` ein Projekt an, importiert einen erzeugten Drum-Loop (Tempo aus dem
//! Dateinamen), legt Serum 2 aus der Plugin-Suche auf eine MIDI-Spur, setzt Noten, holt
//! den Plugin-Zustand, sichert zwei Versionen, öffnet das Projekt wieder und exportiert
//! eine WAV. Jede Stufe meldet sich mit einer Zeile; Exit-Code 0 = alles gut, 1 = Fehler.
//!
//! Instrument: `--plugin <Name>` wählt eines ausdrücklich (auch über yabridge). Sonst Serum 2,
//! sonst das erste native Instrument (CLAP/VST3 ohne Wine). Windows-Plugins über yabridge
//! werden nie von selbst gewählt: Sie laden langsam und können in Wine abstürzen, das
//! sagt nichts über OSYNTH. Gibt es kein passendes Instrument, wird der Plugin-Teil
//! übersprungen (mit Hinweis), der Rest läuft weiter.
use crate::sitzung::Sitzung;
use osynth_engine::{Befehl, Engine, Ereignis, Export, Konfig, PluginZustand};
use osynth_modell::{ClipInhalt, MidiClip, Note, SpurArt};
use std::path::Path;
use std::time::{Duration, Instant};

fn schritt<T>(name: &str, r: Result<T, String>) -> Result<T, String> {
    match &r {
        Ok(_) => println!("  ok      {name}"),
        Err(e) => println!("  FEHLER  {name}: {e}"),
    }
    r
}

fn pruefen(bedingung: bool, text: impl Into<String>) -> Result<(), String> {
    if bedingung { Ok(()) } else { Err(text.into()) }
}

/// Führt den Selbsttest aus und liefert den Exit-Code.
pub fn ausfuehren(ordner: &Path, plugin: Option<&str>) -> i32 {
    println!("OSYNTH Selbsttest in {}", ordner.display());
    let t0 = Instant::now();
    match ablauf(ordner, plugin) {
        Ok(()) => {
            println!("Selbsttest bestanden ({:.1} s)", t0.elapsed().as_secs_f32());
            0
        }
        Err(e) => {
            println!("Selbsttest fehlgeschlagen: {e}");
            1
        }
    }
}

fn ablauf(ordner: &Path, wunsch: Option<&str>) -> Result<(), String> {
    let projekt_ordner = ordner.join("Selbsttest");
    pruefen(!projekt_ordner.exists() || std::fs::read_dir(&projekt_ordner).map(|mut d| d.next().is_none()).unwrap_or(false), format!("{} gibt es schon, bitte einen leeren Ordner angeben", projekt_ordner.display()))?;
    let mut s = schritt("Projekt anlegen", Sitzung::neu(&projekt_ordner, "Selbsttest"))?;
    s.projekt.tempo = 100.0;

    // Loop: erzeugt, 2 Takte bei 128 BPM; das Tempo steht im Dateinamen
    let loop_datei = ordner.join("Quellen").join("Drums 128 BPM.wav");
    schritt("Drum-Loop erzeugen", crate::demo::drum_loop(&loop_datei))?;
    let info = schritt("Loop importieren", s.sample_importieren(&loop_datei))?;
    schritt("Tempo-Vorschlag 128 BPM", pruefen(info.tempo_vorschlag == Some(128.0), format!("Vorschlag {:?}", info.tempo_vorschlag)))?;
    let laenge = info.laenge_schlaege(s.projekt.tempo);
    let mut clip = info.audioclip();
    clip.folgt_tempo = true;
    s.projekt.spur_hinzufuegen("Drums", SpurArt::Audio).clip_hinzufuegen("Drums", 0.0, laenge, ClipInhalt::Audio(clip));
    schritt("Loop folgt dem Projekttempo (8 Schläge)", pruefen((laenge - 8.0).abs() < 1e-6, format!("{laenge} Schläge")))?;

    // Instrument aus der Suche: Wunsch, sonst Serum 2, sonst natives Instrument; nie von selbst yabridge
    let gefunden = osynth_plugin_host::suchen();
    let nativ = gefunden.iter().filter(|p| !p.yabridge).count();
    let instrumente: Vec<_> = gefunden.iter().filter(|p| p.instrument).collect();
    println!(
        "  info    Plugins: {} gefunden ({} nativ, {} über yabridge); Instrumente: {}",
        gefunden.len(),
        nativ,
        gefunden.len() - nativ,
        if instrumente.is_empty() { "keine".to_string() } else { instrumente.iter().map(|p| if p.yabridge { format!("{} (Wine)", p.name) } else { p.name.clone() }).collect::<Vec<_>>().join(", ") }
    );
    let instrument = match wunsch {
        Some(w) => {
            let w = w.to_lowercase();
            let treffer = gefunden.iter().find(|p| p.name.to_lowercase().contains(&w)).cloned();
            Some(schritt(&format!("Plugin „{w}“ gewählt"), treffer.ok_or_else(|| "nicht gefunden".to_string()))?)
        }
        None => instrumente
            .iter()
            .find(|p| p.name.contains("Serum 2") && !p.yabridge)
            .or_else(|| instrumente.iter().find(|p| !p.yabridge))
            .map(|p| (*p).clone()),
    };
    if instrument.as_ref().is_some_and(|i| !i.name.contains("Serum 2")) && wunsch.is_none() {
        println!("  hinweis Serum 2 nicht gefunden (erwartet in ~/.vst3/Serum2.vst3), nehme {}", instrument.as_ref().unwrap().name);
    }
    let mit_plugin = instrument.is_some();
    if let Some(instrument) = instrument {
        schritt("Plugin-Worker vorhanden", pruefen(osynth_plugin_host::worker::worker_binary().exists(), osynth_plugin_host::worker::worker_binary().display().to_string()))?;
        let spur = s.projekt.spur_hinzufuegen(&instrument.name, SpurArt::Midi);
        let g = spur.kanal.plugin_hinzufuegen(instrument.format, &instrument.pfad, &instrument.plugin_id, &instrument.name);
        g.instrument = instrument.instrument;
        let plugin_id = g.id.clone();
        let noten = [57u8, 60, 64].iter().map(|&t| Note { tonhoehe: t, start: 0.0, laenge: 3.0, anschlag: 96, kanal: 0, stumm: false }).collect();
        spur.clip_hinzufuegen("Akkord", 4.0, 4.0, ClipInhalt::Midi(MidiClip { noten, ..Default::default() }));
        println!("  ok      {}{} auf MIDI-Spur, Akkord A-Moll", instrument.name, if instrument.yabridge { " (über yabridge/Wine)" } else { "" });

        // Engine ohne Audio-Gerät: Plugin laden, Zustand holen (wie beim Sichern)
        let frist = if instrument.yabridge { 90 } else { 40 };
        let engine = Engine::ohne_audio(Konfig { ausgang_db: -30.0, verbinden: false, ..Default::default() }, s.sample_quelle());
        let t = Instant::now();
        let mut zustand = None;
        let mut letzter = None;
        while t.elapsed() < Duration::from_secs(frist) && zustand.is_none() {
            engine.projekt(&s.projekt);
            let st = engine.status();
            letzter = st.plugins.iter().find(|(id, _)| id == &plugin_id).map(|(_, z)| z.clone());
            if let Some(PluginZustand::Fehler(e)) = &letzter {
                return schritt("Plugin laden", Err(e.clone()));
            }
            if letzter == Some(PluginZustand::Laeuft) {
                engine.befehl(Befehl::PluginZustaendeHolen);
            }
            for e in engine.ereignisse() {
                if let Ereignis::PluginZustand { plugin_id: id, zustand: z } = e
                    && id == plugin_id
                {
                    zustand = Some(z);
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let zustand = schritt(
            &format!("Plugin geladen, Zustand geholt ({:.1} s)", t.elapsed().as_secs_f32()),
            zustand.ok_or_else(|| format!("kein Zustand nach {frist} s, Plugin {letzter:?}")),
        )?;
        schritt("Zustand ablegen", s.zustand_ablegen(&plugin_id, &zustand))?;
        drop(engine);
    } else {
        println!("  übersprungen  Plugin-Teil: kein natives Instrument gefunden (Serum 2 fehlt). Mit --plugin <Name> lässt sich ein bestimmtes prüfen, auch über yabridge.");
    }

    // Versionen
    let v1 = schritt("Version 1 sichern", s.speichern(Some("Selbsttest")))?;
    schritt("Version 1 angelegt", pruefen(v1 == Some(1), format!("{v1:?}")))?;
    s.projekt.tempo = 110.0;
    let v2 = schritt("Version 2 sichern (Tempo 110)", s.speichern(None))?;
    schritt("Version 2 angelegt", pruefen(v2 == Some(2), format!("{v2:?}")))?;
    drop(s);
    let s = schritt("Projekt wieder öffnen", Sitzung::oeffnen(&projekt_ordner))?;
    let zustand_da = s.projekt.spuren.iter().flat_map(|x| x.kanal.geraete.iter()).any(|g| g.zustand.is_some());
    schritt(
        if mit_plugin { "Stand und Plugin-Zustand da" } else { "Stand da" },
        pruefen(s.projekt.tempo == 110.0 && (zustand_da || !mit_plugin), "Tempo oder Zustand fehlt"),
    )?;

    // Export
    let ziel = projekt_ordner.join("Bounces").join("Selbsttest.wav");
    std::fs::create_dir_all(ziel.parent().unwrap()).map_err(|e| e.to_string())?;
    let export = Export { ziel: ziel.clone(), bereich: Some((0.0, 8.0)), abtastrate: 48000, bits: 24, ausklang_s: 0.5 };
    let quelle = s.sample_quelle();
    let t = Instant::now();
    let datei = schritt("WAV exportieren", Engine::exportieren(&s.projekt, quelle.as_ref(), &export, &mut |_| {}))?;
    let u = schritt("Export lesen", crate::wellenform::berechnen(&datei))?;
    let spitze = u.min_max(0.0, u.frames as f64).map(|(a, b)| a.abs().max(b.abs())).unwrap_or(0.0);
    let erwartet = 8.0 * 60.0 / 110.0 + 0.5;
    schritt(
        &format!("Export: {:.2} s, Spitze {:.2} ({:.1} s)", u.dauer_s(), spitze, t.elapsed().as_secs_f32()),
        pruefen((u.dauer_s() - erwartet).abs() < 0.01 && spitze > 0.05 && spitze < 1.0, format!("erwartet {erwartet:.2} s und Spitze zwischen 0,05 und 1")),
    )?;
    println!("  Datei: {}", datei.display());
    Ok(())
}
