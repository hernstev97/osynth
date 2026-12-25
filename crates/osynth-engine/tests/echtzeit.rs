//! Echtzeit-Nachweis: der Audio-Kern reserviert keinen Speicher, auch nicht beim Abgleich
//! mit dem Projekt und beim Tausch des Graphen. Gegenprobe: eine absichtliche Reservierung
//! wird gezählt.
mod hilfe;
use assert_no_alloc::{assert_no_alloc, violation_count};
use hilfe::*;
use osynth_engine::{Befehl, MidiEin};
use osynth_modell::*;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

#[test]
fn kern_reserviert_nichts() {
    let d = ordner("echtzeit");
    let s = wav(&d, "loop.wav", &gleich(0.2, -0.2, 2.0), SR);
    let mono = wav(&d, "mono.wav", &[vec![0.1; SR as usize]], 44100);
    let mut p = Projekt::neu("Echtzeit", 128.0);
    p.loop_bereich = LoopBereich { an: true, start: 0.0, ende: 3.0 };
    p.metronom.an = true;
    let bus = p.bus_hinzufuegen("Hall").id.clone();
    let t = p.spur_hinzufuegen("Loop", SpurArt::Audio);
    let mut a = AudioClip::neu(s);
    a.quell_tempo = Some(120.0);
    a.wiederholen = true;
    a.einblenden = 0.1;
    t.clip_hinzufuegen("Loop", 0.0, 8.0, ClipInhalt::Audio(a));
    t.kanal.sends.push(osynth_modell::Send { id: neue_id("send"), ziel: bus.clone(), pegel_db: -6.0, vor_fader: false, aus: false });
    let m = p.spur_hinzufuegen("Keys", SpurArt::Midi);
    m.aufnahme = true;
    let noten: Vec<Note> = (0..32).map(|i| Note { tonhoehe: 48 + (i % 12) as u8, start: i as f64 * 0.25, laenge: 0.3, anschlag: 90, kanal: 0, stumm: false }).collect();
    m.clip_hinzufuegen("Noten", 0.0, 8.0, ClipInhalt::Midi(MidiClip { noten, ..Default::default() }));
    let mut ps = pruefstand(&d);
    ps.projekt(&p);
    ps.warten(std::time::Duration::from_secs(20)).unwrap();
    ps.befehl(Befehl::Aufnahme);
    ps.pflegen();
    let mut l = vec![0f32; 128];
    let mut r = vec![0f32; 128];
    let ein = vec![0.05f32; 128];
    let midi = [MidiEin::neu(3, [0x90, 64, 80]), MidiEin::neu(90, [0x80, 64, 0])];
    let vorher = violation_count();
    let mut graphen = 0;
    for b in 0..6000usize {
        // außerhalb des Audio-Threads: Abgleich, Neuaufbau, Pflege (darf reservieren)
        if b % 40 == 0 {
            p.spuren[0].kanal.lautstaerke_db = -(((b / 40) % 12) as f64);
            p.spuren[0].kanal.pan = ((b / 40) % 5) as f64 * 0.2 - 0.4;
            p.spuren[1].kanal.stumm = b % 80 == 0;
        }
        if b % 300 == 0 {
            p.spuren[1].clips[0].inhalt = ClipInhalt::Midi(MidiClip {
                noten: (0..(b / 300 + 1)).map(|i| Note { tonhoehe: 60 + i as u8 % 12, start: i as f64 * 0.5, laenge: 0.4, anschlag: 100, kanal: 0, stumm: false }).collect(),
                ..Default::default()
            });
        }
        if b % 500 == 250 {
            // Aufbau ändern: Bus dazu oder weg, Spur dazu → neuer Graph
            if p.busse.len() == 1 {
                p.bus_hinzufuegen("Extra");
                let t = p.spur_hinzufuegen("Mono", SpurArt::Audio);
                audio_clip(t, mono.clone(), 1.0, 2.0);
            } else {
                p.busse.pop();
                p.spuren.pop();
            }
            graphen += 1;
        }
        if b % 1000 == 999 {
            p.tempo = if p.tempo == 128.0 { 96.0 } else { 128.0 };
        }
        if b == 3000 {
            ps.befehl(Befehl::Springen(1.0));
        }
        ps.projekt(&p);
        ps.pflegen();
        let midi_jetzt: &[MidiEin] = if b % 50 == 0 { &midi } else { &[] };
        // im Audio-Thread: nichts reservieren
        assert_no_alloc(|| {
            ps.block_mit(&[&ein, &ein], midi_jetzt, &mut l, &mut r);
        });
    }
    let reservierungen = violation_count() - vorher;
    let st = ps.status();
    assert!(st.spielt && st.nimmt_auf);
    assert!(graphen >= 10);
    assert_eq!(reservierungen, 0, "Reservierungen im Audio-Kern");
    // Gegenprobe: die Prüfung schlägt wirklich an
    let vorher = violation_count();
    assert_no_alloc(|| {
        let v: Vec<u8> = Vec::with_capacity(64);
        std::hint::black_box(&v);
    });
    assert!(violation_count() - vorher >= 1, "Gegenprobe nicht gezählt");
}

/// Dasselbe mit einem echten Plugin-Prozess (Dragonfly Hall) und Frist wie in Echtzeit.
#[test]
fn kern_mit_plugin_reserviert_nichts() {
    let Some(pfad) = plugin("~/.clap/DragonflyHallReverb.clap") else {
        eprintln!("Dragonfly Hall fehlt, Test übersprungen");
        return;
    };
    if !worker_bereit() {
        eprintln!("osynth-plugin-worker nicht gebaut, Test übersprungen");
        return;
    }
    let d = ordner("echtzeit-plugin");
    let s = wav(&d, "loop.wav", &gleich(0.1, 0.1, 1.0), SR);
    let mut p = Projekt::neu("Echtzeit", 120.0);
    let hall = p.bus_hinzufuegen("Hall").id.clone();
    let pl = p.busse[0].kanal.plugin_hinzufuegen(PluginFormat::Clap, &pfad, "", "Dragonfly Hall Reverb");
    let pl_id = pl.id.clone();
    let t = p.spur_hinzufuegen("Loop", SpurArt::Audio);
    let mut a = AudioClip::neu(s);
    a.wiederholen = true;
    t.clip_hinzufuegen("Loop", 0.0, 64.0, ClipInhalt::Audio(a));
    t.kanal.sends.push(osynth_modell::Send { id: neue_id("send"), ziel: hall, pegel_db: -6.0, vor_fader: false, aus: false });
    let mut ps = osynth_engine::Pruefstand::mit(
        SR,
        Box::new(Quelle(d.clone())),
        osynth_engine::PruefOptionen { echtzeit_frist: Some(0.6), ..Default::default() },
    );
    ps.projekt(&p);
    ps.warten(std::time::Duration::from_secs(20)).unwrap();
    ps.befehl(Befehl::Abspielen);
    let mut l = vec![0f32; 128];
    let mut r = vec![0f32; 128];
    let vorher = violation_count();
    let dauer = std::time::Duration::from_secs_f64(128.0 / SR as f64);
    let mut naechst = std::time::Instant::now();
    for b in 0..1500usize {
        if b % 100 == 0 {
            p.busse[0].kanal.lautstaerke_db = -((b / 100) as f64);
            ps.projekt(&p);
            ps.befehl(Befehl::PluginParameter { plugin_id: pl_id.clone(), param_id: 0, wert: (b % 7) as f64 / 7.0 });
        }
        ps.pflegen();
        assert_no_alloc(|| ps.block(&mut l, &mut r));
        // im Takt der Blockdauer, wie ein Audio-Gerät
        naechst += dauer;
        if let Some(w) = naechst.checked_duration_since(std::time::Instant::now()) {
            std::thread::sleep(w);
        }
    }
    assert_eq!(violation_count() - vorher, 0, "Reservierungen im Audio-Kern mit Plugin");
    let st = ps.status();
    assert!(st.plugins.iter().any(|(id, z)| *id == pl_id && *z == osynth_engine::PluginZustand::Laeuft), "{:?}", st.plugins);
    let cpu = st.plugin_cpu.iter().find(|(id, _)| *id == pl_id).map(|x| x.1).unwrap_or(0.0);
    eprintln!("Dragonfly: CPU {cpu:.1} % der Blockdauer");
    assert!(cpu > 0.0);
}

/// Runde 2: Latenzausgleich mit Latenzwechseln, Kopfhörer-Modus, Auswahl, Mithören, Kantenblende,
/// Tempowechsel mit Ersatzfassung – alles unter `assert_no_alloc`.
#[test]
fn runde2_reserviert_nichts() {
    let d = ordner("echtzeit-r2");
    let s = wav(&d, "loop.wav", &gleich(0.1, 0.1, 1.0), SR);
    let mut p = Projekt::neu("R2", 120.0);
    let hall = p.bus_hinzufuegen("Hall").id.clone();
    let a = p.spur_hinzufuegen("A", SpurArt::Audio);
    let mut c = AudioClip::neu(s);
    c.quell_tempo = Some(120.0);
    c.wiederholen = true;
    a.clip_hinzufuegen("A", 0.0, 64.0, ClipInhalt::Audio(c));
    a.mithoeren = true;
    a.aufnahme = true;
    let fake = a.kanal.plugin_hinzufuegen(PluginFormat::Clap, "/gibt/es/nicht.clap", "", "Verzögerer").id.clone();
    a.kanal.sends.push(osynth_modell::Send { id: neue_id("send"), ziel: hall, pegel_db: -6.0, vor_fader: false, aus: false });
    let m = p.spur_hinzufuegen("Keys", SpurArt::Midi);
    let keys = m.id.clone();
    let mut ps = osynth_engine::Pruefstand::mit(
        SR,
        Box::new(Quelle(d.clone())),
        osynth_engine::PruefOptionen { kopfhoerer: true, geraet_latenz: (256, 512), aufnahme_korrektur: 32, aufnahme_ordner: Some(d.clone()), ..Default::default() },
    );
    ps.projekt(&p);
    ps.warten(std::time::Duration::from_secs(20)).unwrap();
    ps.befehl(Befehl::Abspielen);
    ps.befehl(Befehl::SpurAusgewaehlt { spur_id: Some(keys.clone()) });
    let mut l = vec![0f32; 128];
    let mut r = vec![0f32; 128];
    let ein = vec![0.01f32; 128];
    let midi = [MidiEin::neu(3, [0x90, 64, 80])];
    let vorher = violation_count();
    for b in 0..4000usize {
        if b % 400 == 0 {
            ps.latenz_vorgeben(&fake, Some((b / 400) * 700 % 3000));
        }
        if b % 300 == 150 {
            ps.befehl(Befehl::KopfhoererModus { an: true, deckel_db: -(((b / 300) % 20) as f64) });
            ps.befehl(Befehl::SpurAusgewaehlt { spur_id: if b % 600 == 150 { None } else { Some(keys.clone()) } });
        }
        if b % 1000 == 500 {
            p.tempo = if p.tempo == 120.0 { 97.0 } else { 120.0 };
            ps.projekt(&p);
        }
        // Runde 3: Aufnahme mit Gerätelatenz-Ausgleich, Auto-Input-Monitoring an/aus
        if b == 1200 {
            ps.befehl(Befehl::Aufnahme);
        }
        if b % 700 == 350 {
            ps.befehl(Befehl::AutoMithoeren(b % 1400 == 350));
        }
        if b == 3500 {
            ps.befehl(Befehl::Stop);
        }
        ps.pflegen();
        let mj: &[MidiEin] = if b % 50 == 0 { &midi } else { &[] };
        assert_no_alloc(|| ps.block_mit(&[&ein, &ein], mj, &mut l, &mut r));
    }
    assert_eq!(violation_count() - vorher, 0, "Reservierungen im Audio-Kern (Runde 2)");
}

/// OSY-10/11: Loops (Audio und MIDI), Blenden und Clip-Pegel, auch beim Ändern während der
/// Wiedergabe und mit Cycle – unter `assert_no_alloc`.
#[test]
fn loops_und_blenden_reservieren_nichts() {
    let d = ordner("echtzeit-loop");
    let s = wav(&d, "loop.wav", &gleich(0.1, -0.1, 0.7), SR);
    let mut p = Projekt::neu("Loop", 120.0);
    p.loop_bereich = LoopBereich { an: true, start: 1.0, ende: 7.5 };
    let a = p.spur_hinzufuegen("A", SpurArt::Audio);
    let mut c = AudioClip::neu(s);
    c.einblenden = 0.5;
    c.ausblenden = 1.0;
    c.pegel_db = -3.0;
    a.clip_hinzufuegen("A", 0.5, 12.0, ClipInhalt::Audio(c)).schleife = Some(Schleife { laenge: 1.5, versatz: 0.25 });
    let m = p.spur_hinzufuegen("Keys", SpurArt::Midi);
    // dichte Noten, die über die Grenze ragen, und dieselbe Note an der Grenze
    let mut noten: Vec<Note> = (0..24).map(|i| Note { tonhoehe: 48 + (i % 7) as u8, start: i as f64 / 6.0, laenge: 0.9, anschlag: 90, kanal: (i % 3) as u8, stumm: false }).collect();
    noten.push(Note { tonhoehe: 60, start: 0.0, laenge: 4.0, anschlag: 100, kanal: 0, stumm: false });
    m.clip_hinzufuegen("Noten", 0.0, 16.0, ClipInhalt::Midi(MidiClip { noten, ..Default::default() })).schleife = Some(Schleife { laenge: 2.0, versatz: 0.0 });
    let mut ps = pruefstand(&d);
    ps.projekt(&p);
    ps.warten(std::time::Duration::from_secs(20)).unwrap();
    ps.befehl(Befehl::Abspielen);
    ps.pflegen();
    let mut l = vec![0f32; 128];
    let mut r = vec![0f32; 128];
    let vorher = violation_count();
    for b in 0..3000usize {
        if b % 250 == 0 {
            // Bedienung während der Wiedergabe: Loop länger/kürzer, Blenden, Pegel
            let k = (b / 250) as f64;
            p.spuren[0].clips[0].schleife = Some(Schleife { laenge: 0.75 + (k % 4.0) * 0.5, versatz: 0.25 });
            p.spuren[1].clips[0].schleife = if b % 500 == 0 { Some(Schleife { laenge: 1.0 + (k % 3.0), versatz: k % 2.0 * 0.5 }) } else { None };
            if let ClipInhalt::Audio(x) = &mut p.spuren[0].clips[0].inhalt {
                x.pegel_db = -(k % 12.0);
                x.einblenden = k % 3.0 * 0.25;
            }
            ps.projekt(&p);
        }
        if b == 1700 {
            ps.befehl(Befehl::Springen(5.9));
        }
        ps.pflegen();
        assert_no_alloc(|| ps.block(&mut l, &mut r));
        assert!(l.iter().chain(r.iter()).all(|x| x.is_finite()));
    }
    assert_eq!(violation_count() - vorher, 0, "Reservierungen im Audio-Kern mit Loops");
}

/// OSY-55: Flex Time. Ein Clip mit Flex-Markern (Tempo-Dehnung, Loop, Blende, Pegel); die
/// Marker ändern sich während der Wiedergabe, der neue Stand rendert im Hintergrund und wird
/// getauscht, Flex geht aus und wieder an – unter `assert_no_alloc`.
#[test]
fn flex_reserviert_nichts() {
    let d = ordner("echtzeit-flex");
    let n = SR as usize;
    // Klicks mit Ausklang alle 0,25 s
    let ton: Vec<f32> = (0..n).map(|i| (-((i % 12000) as f32) / 600.0).exp() * if (i / 7) % 2 == 0 { 0.3 } else { -0.3 }).collect();
    let s = wav(&d, "klicks.wav", &[ton.clone(), ton], SR);
    let mut p = Projekt::neu("Flex", 110.0);
    p.loop_bereich = LoopBereich { an: true, start: 0.5, ende: 6.0 };
    let a = p.spur_hinzufuegen("A", SpurArt::Audio);
    let mut c = AudioClip::neu(s);
    c.quell_tempo = Some(120.0);
    c.einblenden = 0.25;
    c.pegel_db = -3.0;
    c.flex = true;
    c.flex_marker = vec![FlexMarker { quelle_s: 0.25, ziel_s: 0.25 }, FlexMarker { quelle_s: 0.5, ziel_s: 0.55 }, FlexMarker { quelle_s: 0.75, ziel_s: 0.75 }];
    a.clip_hinzufuegen("A", 0.25, 8.0, ClipInhalt::Audio(c)).schleife = Some(Schleife { laenge: 2.0, versatz: 0.0 });
    let mut ps = pruefstand(&d);
    ps.projekt(&p);
    ps.warten(std::time::Duration::from_secs(20)).unwrap();
    ps.befehl(Befehl::Abspielen);
    ps.pflegen();
    let mut l = vec![0f32; 128];
    let mut r = vec![0f32; 128];
    let vorher = violation_count();
    for b in 0..3000usize {
        if b % 300 == 0 {
            // außerhalb des Audio-Threads: Marker ziehen, Flex aus/an
            let k = (b / 300) as f64;
            if let ClipInhalt::Audio(x) = &mut p.spuren[0].clips[0].inhalt {
                x.flex_marker[1].ziel_s = 0.42 + (k % 5.0) * 0.04;
                x.flex = b % 900 != 0;
            }
            ps.projekt(&p);
            if b % 600 == 0 {
                // neuer Stand fertig gerendert und getauscht (Warten ist außerhalb des Audio-Threads)
                ps.warten(std::time::Duration::from_secs(20)).unwrap();
            }
        }
        ps.pflegen();
        assert_no_alloc(|| ps.block(&mut l, &mut r));
        assert!(l.iter().chain(r.iter()).all(|x| x.is_finite()));
    }
    assert_eq!(violation_count() - vorher, 0, "Reservierungen im Audio-Kern mit Flex");
}

/// OSY-23: Tempo-Karte und Taktartwechsel. Sprünge, Rampen und Taktartwechsel mit Metronom,
/// Cycle über einen Wechsel, gedehnter Loop und Noten; die Karte ändert sich während der
/// Wiedergabe (neue Zeitachse wird getauscht, die alte geht als Müll zurück, neue Fassungen
/// der Clips rendern im Hintergrund) – unter `assert_no_alloc`.
#[test]
fn tempo_karte_reserviert_nichts() {
    let d = ordner("echtzeit-tempo");
    let n = SR as usize;
    let ton: Vec<f32> = (0..n).map(|i| (-((i % 12000) as f32) / 600.0).exp() * if (i / 7) % 2 == 0 { 0.3 } else { -0.3 }).collect();
    let s = wav(&d, "klicks.wav", &[ton.clone(), ton], SR);
    let tp = |schlag: f64, bpm: f64, rampe: bool| TempoPunkt { schlag, bpm, rampe };
    let mut p = Projekt::neu("Tempo", 110.0);
    p.metronom.an = true;
    p.loop_bereich = LoopBereich { an: true, start: 0.5, ende: 9.0 };
    p.tempo_punkte = vec![tp(2.0, 140.0, false), tp(6.0, 80.0, true), tp(7.0, 123.0, false)];
    p.taktwechsel = vec![Taktwechsel { takt: 2, zaehler: 7, nenner: 8 }, Taktwechsel { takt: 3, zaehler: 3, nenner: 4 }];
    let a = p.spur_hinzufuegen("A", SpurArt::Audio);
    let mut c = AudioClip::neu(s.clone());
    c.quell_tempo = Some(120.0);
    c.einblenden = 0.25;
    a.clip_hinzufuegen("A", 0.25, 10.0, ClipInhalt::Audio(c)).schleife = Some(Schleife { laenge: 2.0, versatz: 0.0 });
    // läuft in Echtzeit, mit „Wiederholen“
    let mut c = AudioClip::neu(s);
    c.wiederholen = true;
    a.clip_hinzufuegen("B", 10.5, 4.0, ClipInhalt::Audio(c));
    let m = p.spur_hinzufuegen("Keys", SpurArt::Midi);
    let noten: Vec<Note> = (0..40).map(|i| Note { tonhoehe: 48 + (i % 7) as u8, start: i as f64 / 4.0, laenge: 0.3, anschlag: 90, kanal: 0, stumm: false }).collect();
    m.clip_hinzufuegen("Noten", 0.0, 16.0, ClipInhalt::Midi(MidiClip { noten, ..Default::default() }));
    let mut ps = hilfe::pruefstand_mit_klick(&d);
    ps.projekt(&p);
    ps.warten(std::time::Duration::from_secs(30)).unwrap();
    ps.befehl(Befehl::Abspielen);
    ps.pflegen();
    let mut l = vec![0f32; 128];
    let mut r = vec![0f32; 128];
    let vorher = violation_count();
    let mut klick = false;
    for b in 0..4000usize {
        if b % 250 == 0 {
            // außerhalb des Audio-Threads: Tempopunkt ziehen, Rampe umschalten, Taktart ändern
            let k = (b / 250) as f64;
            if p.tempo_punkte.len() >= 2 {
                p.tempo_punkte[0].bpm = 100.0 + (k % 6.0) * 15.0;
                p.tempo_punkte[1].schlag = 4.5 + (k % 3.0) * 0.5;
                p.tempo_punkte[1].rampe = b % 500 == 0;
            }
            if let Some(w) = p.taktwechsel.first_mut() {
                w.zaehler = 5 + (b / 250 % 3) as u8;
            }
            if b == 2000 {
                p.tempo_punkte.clear();
                p.taktwechsel.clear();
            }
            if b == 2500 {
                p.tempo_punkte = vec![tp(1.0, 60.0, true), tp(3.0, 180.0, true)];
            }
            ps.projekt(&p);
            if b % 500 == 0 {
                ps.warten(std::time::Duration::from_secs(30)).unwrap();
            }
        }
        if b == 3000 {
            ps.befehl(Befehl::Springen(1.9));
        }
        ps.pflegen();
        assert_no_alloc(|| ps.block(&mut l, &mut r));
        assert!(l.iter().chain(r.iter()).all(|x| x.is_finite()));
        klick |= l.iter().any(|x| x.abs() > 0.05);
    }
    assert!(klick, "es klingt etwas");
    assert_eq!(violation_count() - vorher, 0, "Reservierungen im Audio-Kern mit Tempo-Karte");
}

/// Paralleler `DspPool`-Pfad (>= 4 Spuren, >= 8 eigene Geräte) reserviert im Audio-Thread nichts.
#[test]
fn dsp_pool_pfad_reserviert_nichts() {
    let d = ordner("echtzeit-dsp-pool");
    let s = wav(&d, "ton.wav", &gleich(0.15, -0.15, 1.0), SR);
    let mut p = Projekt::neu("DspPool", 120.0);
    for idx in 0..6 {
        let t = p.spur_hinzufuegen(&format!("S{idx}"), SpurArt::Audio);
        let mut c = AudioClip::neu(s.clone());
        c.wiederholen = true;
        t.clip_hinzufuegen("Clip", 0.0, 16.0, ClipInhalt::Audio(c));
        t.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
        t.kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor);
    }
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    let mut l = vec![0f32; 256];
    let mut r = vec![0f32; 256];
    let vorher = violation_count();
    for _ in 0..200 {
        ps.pflegen();
        assert_no_alloc(|| ps.block(&mut l, &mut r));
        assert!(l.iter().chain(r.iter()).all(|x| x.is_finite()));
    }
    assert_eq!(violation_count() - vorher, 0, "Reservierungen im parallelen DspPool-Audio-Pfad");
    assert!(l.iter().any(|x| x.abs() > 0.01), "Ausgang ist unerwartet still");
}
