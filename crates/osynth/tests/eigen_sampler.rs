//! Echte App-, Persistenz-, Drag-&-Drop- und Export-Tests für OSY-99 OSYNTH Sampler.
mod hilfe;

use eframe::egui::Key;
use hilfe::{STRG, app};
use osynth::eigen::sampler::{SamplerAktion, SamplerAnalyse};
use osynth_engine::{Engine, Export};
use osynth_modell::{
    Clip, ClipInhalt, EigenArt, EigenGeraet, ImportArt, LoopModus, MidiClip, Note, SampleVerweis, SamplerFilterTyp, SamplerModus, SliceArt, SpurArt,
    neue_id,
};
use std::f64::consts::TAU;
use std::path::Path;

fn test_wav_schreiben(pfad: &Path, sr: u32, freq_hz: f64, dauer_s: f64, vorlauf_stille_s: f64, pegel: f32) {
    let spec = hound::WavSpec { channels: 2, sample_rate: sr, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
    let mut w = hound::WavWriter::create(pfad, spec).unwrap();
    let stille = (sr as f64 * vorlauf_stille_s) as usize;
    let ton = (sr as f64 * dauer_s) as usize;
    for _ in 0..stille {
        w.write_sample(0.0f32).unwrap();
        w.write_sample(0.0f32).unwrap();
    }
    for i in 0..ton {
        let ph = TAU * freq_hz * i as f64 / sr as f64;
        let v = (ph.sin() * 0.75 + (2.0 * ph).sin() * 0.25) as f32 * pegel;
        w.write_sample(v).unwrap();
        w.write_sample(v * 0.92).unwrap();
    }
    for _ in 0..(stille / 2) {
        w.write_sample(0.0f32).unwrap();
        w.write_sample(0.0f32).unwrap();
    }
    w.finalize().unwrap();
}

fn perkussiv_loop_wav(pfad: &Path, sr: u32) {
    let spec = hound::WavSpec { channels: 2, sample_rate: sr, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
    let mut w = hound::WavWriter::create(pfad, spec).unwrap();
    let frames = sr as usize * 2; // 2 s bei 120 BPM = 4 Schläge
    let schlag_f = sr as usize / 2;
    for i in 0..frames {
        let lokal = i % schlag_f;
        let t = lokal as f64 / sr as f64;
        let env = (-t * 28.0).exp() as f32;
        let f = if (i / schlag_f) % 2 == 0 { 95.0 } else { 220.0 };
        let v = (TAU * f * t).sin() as f32 * env * 0.85;
        w.write_sample(v).unwrap();
        w.write_sample(v).unwrap();
    }
    w.finalize().unwrap();
}

#[test]
fn osy99_sampler_ui_optimiert_slice_midi_undo_und_neustart() {
    let mut a = app();
    let dir = tempfile::tempdir().unwrap();
    let pad_wav = dir.path().join("pad_a4.wav");
    test_wav_schreiben(&pad_wav, 48_000, 440.0, 1.0, 0.15, 0.25);

    // 1. Spur mit OSYNTH Sampler anlegen (wie aus dem „+“-Menü)
    osynth::eigen::sampler::aktion_melden(&a.h.ctx, SamplerAktion::NeueSpurLeer);
    a.schritte(4);
    assert_eq!(a.app().projekt().spuren.len(), 1);
    assert_eq!(a.app().projekt().spuren[0].art, SpurArt::Midi);
    let pid = a.app().projekt().spuren[0].kanal.geraete[0].id.clone();
    assert!(a.app().projekt().spuren[0].kanal.geraete[0].instrument);
    // OSY-118: Beim Einfügen kommt der Geräte-Reiter nach vorn, kein schwebendes Fenster
    assert!(!osynth::eigen::ist_offen(&a.h.ctx, &pid), "Beim Einfügen öffnet noch kein schwebendes Sampler-Fenster");
    assert!(a.wo("Fenster öffnen: OSYNTH Sampler").x > 0.0, "Popout-Knopf im Geräte-Bereich fehlt");
    // Popout-Knopf öffnet das ausführliche Sampler-Fenster
    a.klick_auf("Fenster öffnen: OSYNTH Sampler");
    a.schritte(4);
    assert!(osynth::eigen::ist_offen(&a.h.ctx, &pid), "Popout öffnet das Sampler-Fenster");

    // 2. Sample im Modus „Optimiert“ laden -> projektspeicher + Analyse (A4 = 69, Stille weg, Pegel hoch, Loop gefunden)
    osynth::eigen::sampler::aktion_melden(&a.h.ctx, SamplerAktion::DateiLaden { plugin_id: pid.clone(), pfad: pad_wav.clone(), art: ImportArt::Optimiert });
    a.schritte(4);
    let lesen = |a: &hilfe::Probe| {
        let g = a.app().projekt().spuren[0].kanal.geraete[0].eigen.clone().unwrap();
        let EigenGeraet::Sampler(s) = g else { panic!("erwartete Sampler") };
        *s
    };
    let s = lesen(&a);
    let sample_ref = s.sample.clone().expect("Sample muss geladen sein");
    assert!(a.app().sitzung().sample_pfad(&sample_ref).exists(), "Sample liegt im Projektspeicher");
    assert_eq!(s.import_art, ImportArt::Optimiert);
    assert_eq!(s.root_key, 69, "YIN muss A4 (MIDI 69) erkennen");
    assert!(s.start > 0.05 && s.ende < 0.99, "Stille am Rand wurde abgeschnitten: {}..{}", s.start, s.ende);
    assert!(s.sample_gain_db > 8.0, "Pegel wurde optimiert: {} dB", s.sample_gain_db);
    assert_eq!(s.loop_modus, LoopModus::Vorwaerts, "Gehaltener Klang bekommt automatischen Loop");

    // 3. UI-Bedienung im Fenster: Filter einschalten, Modus Slice, Recorder
    a.klick_auf("Filter einschalten");
    a.schritte(2);
    assert!(lesen(&a).filter_an, "Filter-Power im Sampler-Fenster");

    // Rückgängig schaltet Filter wieder aus
    a.taste(Key::Z, STRG);
    a.schritte(2);
    assert!(!lesen(&a).filter_an, "Strg+Z macht Filter-Klick rückgängig");

    // Wiederholen schaltet Filter wieder ein
    a.taste(Key::Z, STRG | eframe::egui::Modifiers::SHIFT);
    a.schritte(2);
    assert!(lesen(&a).filter_an, "Strg+Umschalt+Z stellt Filter wieder her");

    // 4. Drum-Loop laden, in Slice-Modus wechseln, Transienten erkennen & MIDI-Muster erzeugen
    let loop_wav = dir.path().join("beats.wav");
    perkussiv_loop_wav(&loop_wav, 48_000);
    osynth::eigen::sampler::aktion_melden(&a.h.ctx, SamplerAktion::DateiLaden { plugin_id: pid.clone(), pfad: loop_wav, art: ImportArt::Original });
    a.schritte(3);
    a.klick_auf("Modus: Slice");
    a.schritte(4);
    let s_slice = lesen(&a);
    assert_eq!(s_slice.modus, SamplerModus::Slice);
    assert_eq!(s_slice.slice_art, SliceArt::Transienten);
    assert!(s_slice.slices.len() >= 3, "Transienten-Slices erkannt: {:?}", s_slice.slices);

    a.klick_auf("MIDI-Muster erzeugen");
    a.schritte(3);
    assert_eq!(a.app().projekt().spuren[0].clips.len(), 1, "MIDI-Muster-Clip wurde angelegt");
    let ClipInhalt::Midi(mc) = &a.app().projekt().spuren[0].clips[0].inhalt else { panic!("erwartete MIDI-Clip") };
    assert_eq!(mc.noten.len(), s_slice.slices.len());
    assert_eq!(mc.noten[0].tonhoehe, s_slice.slice_start_taste);

    // 5. Auf Start–Ende zuschneiden (Crop) & Tempo ableiten
    {
        let p = &mut a.h.state_mut().sitzung_mut().projekt;
        if let Some(EigenGeraet::Sampler(e)) = &mut p.spuren[0].kanal.geraete[0].eigen {
            e.start = 0.25;
            e.ende = 0.75;
        }
    }
    osynth::eigen::sampler::aktion_melden(&a.h.ctx, SamplerAktion::Analyse { plugin_id: pid.clone(), art: SamplerAnalyse::Zuschneiden });
    a.schritte(3);
    let s_crop = lesen(&a);
    assert!((s_crop.start - 0.0).abs() < 1e-6 && (s_crop.ende - 1.0).abs() < 1e-6);
    assert!(s_crop.sample_frames < 60_000, "Beschnittenes Sample ist halb so lang: {}", s_crop.sample_frames);

    // 6. Speichern & in frischer Sitzung neu laden (samt Sample im Objektlager)
    let kopie_projekt = a.app().projekt().clone();
    let sample_quelldatei = a.app().sitzung().sample_pfad(s_crop.sample.as_ref().unwrap());
    assert!(sample_quelldatei.exists(), "Beschnittenes Sample liegt im Projektspeicher");
    let neustart_dir = dir.path().join("Neustart");
    {
        let mut s = osynth::sitzung::Sitzung::neu(&neustart_dir, "SamplerNeustart").unwrap();
        let imp = s.sample_importieren(&sample_quelldatei).unwrap();
        s.projekt = kopie_projekt;
        if let Some(EigenGeraet::Sampler(e)) = &mut s.projekt.spuren[0].kanal.geraete[0].eigen {
            e.sample = Some(imp.sample);
        }
        s.speichern(Some("OSYNTH Sampler")).unwrap();
    }
    let neu = osynth::sitzung::Sitzung::oeffnen(&neustart_dir).unwrap();
    let g_neu = neu.projekt.spuren[0].kanal.geraete[0].eigen.clone().unwrap();
    let EigenGeraet::Sampler(s_neu) = g_neu else { panic!("Sampler nach Neustart fehlt") };
    assert!(s_neu.filter_an);
    assert_eq!(s_neu.modus, SamplerModus::Slice);
    assert!(s_neu.sample.is_some());
    assert!(neu.sample_pfad(s_neu.sample.as_ref().unwrap()).exists());
}

#[test]
fn osy99_sampler_instrument_filter_auf_bus_und_export() {
    // 1. OSYNTH Sampler ist Instrument -> erscheint nicht auf Bus/Master, wohl aber in MIDI-Instrumenten
    let infos = osynth::eigen::plugin_infos();
    let sampler_info = infos.iter().find(|i| i.plugin_id == osynth_modell::SAMPLER_KENNUNG).expect("OSYNTH Sampler in Liste");
    assert!(sampler_info.instrument);

    // 2. End-to-End Offline-Export mit MIDI-Noten, Filter und Transposition
    let dir = tempfile::tempdir().unwrap();
    let wav_pfad = dir.path().join("ton_c3.wav");
    test_wav_schreiben(&wav_pfad, 48_000, 261.625_565, 0.8, 0.0, 0.5);

    let mut p = osynth_modell::Projekt::neu("SamplerExport", 120.0);
    let sp = p.spur_hinzufuegen("Sampler", SpurArt::Midi);
    let g = sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Sampler);
    if let Some(EigenGeraet::Sampler(e)) = &mut g.eigen {
        e.sample = Some(SampleVerweis { datei: "ton_c3.wav".into(), inhalt: osynth_modell::Inhalt::von_bytes(b"ton_c3"), bytes: 0 });
        e.sample_frames = 38_400;
        e.sample_rate = 48_000;
        e.root_key = 60;
        e.filter_an = true;
        e.filter_typ = SamplerFilterTyp::Lp24Warm;
        e.filter_cutoff_hz = 2_400.0;
        e.filter_drive = 0.25;
    }
    sp.clips.push(Clip {
        id: neue_id("clip"),
        name: "Akkord".into(),
        position: 0.0,
        laenge: 2.0,
        inhalt: ClipInhalt::Midi(MidiClip {
            noten: vec![
                Note { tonhoehe: 60, start: 0.0, laenge: 1.5, anschlag: 110, kanal: 0, stumm: false },
                Note { tonhoehe: 64, start: 0.0, laenge: 1.5, anschlag: 100, kanal: 0, stumm: false },
                Note { tonhoehe: 67, start: 0.0, laenge: 1.5, anschlag: 100, kanal: 0, stumm: false },
            ],
            regler: Vec::new(),
            skala: None,
        }),
        schleife: None,
        stumm: false,
        farbe: None,
    });

    struct Q(std::path::PathBuf);
    impl osynth_engine::SampleQuelle for Q {
        fn pfad(&self, _v: &SampleVerweis) -> std::path::PathBuf {
            self.0.clone()
        }
    }
    let ziel = dir.path().join("aus.wav");
    Engine::exportieren(
        &p,
        &Q(wav_pfad),
        &Export { ziel: ziel.clone(), bereich: Some((0.0, 2.0)), abtastrate: 48_000, bits: 32, ausklang_s: 0.1 },
        &mut |_| {},
    )
    .unwrap();

    let samples: Vec<f32> = hound::WavReader::open(&ziel).unwrap().samples::<f32>().map(|x| x.unwrap()).collect();
    assert!(samples.len() > 48_000);
    assert!(samples.iter().all(|s| s.is_finite()), "Keine NaN/Inf im Export");
    let peak = samples.iter().map(|s| s.abs()).fold(0.0f32, f32::max);
    assert!(peak > 0.05 && peak < 1.2, "Export-Pegel plausibel: {peak}");
}

/// Erzeugt ein 64-Stimmen-Projekt (4 OSYNTH-Sampler-Instanzen × je 16 gleichzeitige Stimmen
/// mit Filter, Drive, Loop und LFO) für `osynth --leistung`.
/// Aufruf: `OSYNTH_BENCH_DIR=/tmp/osynth-sampler-bench cargo test -p osynth --test eigen_sampler bench_projekt_erzeugen -- --ignored`
#[test]
#[ignore]
fn bench_projekt_erzeugen() {
    let ziel = std::path::PathBuf::from(std::env::var("OSYNTH_BENCH_DIR").unwrap_or_else(|_| "/tmp/osynth-sampler-bench".into()));
    let _ = std::fs::remove_dir_all(&ziel);
    let wav = std::env::temp_dir().join("osynth-bench-pad.wav");
    test_wav_schreiben(&wav, 48_000, 220.0, 2.0, 0.0, 0.45);
    let mut s = osynth::sitzung::Sitzung::neu(&ziel, "Sampler 64 Stimmen").unwrap();
    let imp = s.sample_importieren(&wav).unwrap();
    let _ = std::fs::remove_file(&wav);
    s.projekt.tempo = 120.0;

    let filter = [
        SamplerFilterTyp::Lp24Warm,
        SamplerFilterTyp::Lp24Fett,
        SamplerFilterTyp::Lp12Rau,
        SamplerFilterTyp::Bp24Kantig,
    ];
    for (idx, ftyp) in filter.into_iter().enumerate() {
        let sp = s.projekt.spur_hinzufuegen(&format!("Sampler {}", idx + 1), SpurArt::Midi);
        let g = sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Sampler);
        if let Some(EigenGeraet::Sampler(e)) = &mut g.eigen {
            e.sample = Some(imp.sample.clone());
            e.sample_frames = 96_000;
            e.sample_rate = 48_000;
            e.root_key = 57;
            e.loop_modus = LoopModus::Vorwaerts;
            e.loop_start = 0.2;
            e.loop_ende = 0.8;
            e.loop_xfade = 0.08;
            e.filter_an = true;
            e.filter_typ = ftyp;
            e.filter_cutoff_hz = 1800.0 + idx as f64 * 450.0;
            e.filter_reso = 0.35;
            e.filter_drive = 0.30;
            e.filter_env_tiefe = 0.4;
            e.lfo[0].an = true;
            e.lfo[0].rate_hz = 1.8 + idx as f64 * 0.5;
            e.lfo[0].tiefe = 0.3;
            e.lfo[0].ziel = osynth_modell::ModZiel::FilterCutoff;
            e.amp_pegel_db = -18.0;
            e.amp_env.release_ms = 250.0;
        }
        // 16 gleichzeitige Stimmen über den ganzen 8-Schläge-Cycle
        let noten: Vec<Note> = (0..16)
            .map(|v| Note { tonhoehe: 42 + (v as u8) * 2, start: (v as f64) * 0.02, laenge: 7.5, anschlag: 96, kanal: 0, stumm: false })
            .collect();
        sp.clips.push(Clip {
            id: neue_id("clip"),
            name: format!("16 Stimmen {}", idx + 1),
            position: 0.0,
            laenge: 8.0,
            inhalt: ClipInhalt::Midi(MidiClip { noten, regler: Vec::new(), skala: None }),
            schleife: None,
            stumm: false,
            farbe: None,
        });
    }
    s.speichern(Some("Benchmark 64 Stimmen")).unwrap();
}

/// Punkt 6 (Feinschliff 0300): Ziehen eines Samples aus der internen OSYNTH-Sample-Bibliothek
/// direkt auf den `OSYNTH Sampler` (Inline im Geräte-Bereich UND im Popout-Fenster) ersetzt
/// das Sample in genau diesem Sampler und legt KEINE neue Spur im Arrangement an.
/// Bestehendes Ablegen auf freier Fläche im Arrangement legt weiterhin eine neue Spur an.
#[test]
fn osy99_bibliothek_drag_drop_auf_sampler_inline_und_popout_ohne_neue_spur() {
    use eframe::egui::{self, pos2, vec2};
    use egui_kittest::kittest::Queryable;

    let mut a = app();
    let dir = tempfile::tempdir().unwrap();
    let bib_dir = dir.path().join("Bibliothek");
    let bib = osynth::bibliothek::Bibliothek::oeffnen(&bib_dir).unwrap();
    let alt_wav = bib.samples().join("Drums/kick_alt.wav");
    let neu_wav = bib.samples().join("Drums/cowbell_neu.wav");
    std::fs::create_dir_all(alt_wav.parent().unwrap()).unwrap();
    test_wav_schreiben(&alt_wav, 48_000, 110.0, 0.35, 0.0, 0.5);
    test_wav_schreiben(&neu_wav, 48_000, 520.0, 0.35, 0.0, 0.5);

    a.h.state_mut().leiste_mut().bibliothek_oeffnen(Some(bib.wurzel()));

    // 1. Genau eine MIDI-Spur mit OSYNTH Sampler anlegen und Start-Sample laden
    osynth::eigen::sampler::aktion_melden(&a.h.ctx, SamplerAktion::NeueSpurLeer);
    a.schritte(4);
    assert_eq!(a.app().projekt().spuren.len(), 1);
    let pid = a.app().projekt().spuren[0].kanal.geraete[0].id.clone();
    osynth::eigen::sampler::aktion_melden(
        &a.h.ctx,
        SamplerAktion::DateiLaden { plugin_id: pid.clone(), pfad: alt_wav.clone(), art: ImportArt::Original },
    );
    a.schritte(4);

    let sampler_datei = |a: &hilfe::Probe| -> Option<String> {
        let g = a.app().projekt().spuren[0].kanal.geraete[0].eigen.clone()?;
        let EigenGeraet::Sampler(s) = g else { return None };
        s.sample.map(|sv| sv.datei)
    };
    assert_eq!(sampler_datei(&a).as_deref(), Some("kick_alt.wav"));

    // 2. Sample-Bibliothek links öffnen und „Drums“-Ordner aufklappen
    a.klick_auf("Samples");
    a.schritte(4);
    if a.h.query_all_by_label("cowbell_neu.wav").next().is_none() {
        a.klick_auf("Drums");
        a.schritte(4);
    }

    // 3. Inline-Drop: Sample aus der Bibliothek auf die Inline-Sampler-Karte (Geräte-Bereich,
    //    sogar auf die Modus-/Kopfzeile außerhalb der Wellenform!) ziehen
    let von_neu = a.wo("cowbell_neu.wav");
    let ziel_inline = a.wo("Kette Sample laden");
    a.ziehen(von_neu, ziel_inline, 12);
    a.schritte(4);
    assert_eq!(
        a.app().projekt().spuren.len(),
        1,
        "Drop aus der Bibliothek auf Inline-Sampler darf KEINE neue Spur im Arrangement anlegen"
    );
    assert_eq!(
        sampler_datei(&a).as_deref(),
        Some("cowbell_neu.wav"),
        "Inline-Drop muss das Sample im Sampler ersetzen"
    );

    // 4. Popout-Drop: Sampler-Popout-Fenster öffnen (schwebt mitten über dem Arrangement!)
    //    und `kick_alt.wav` aus der Bibliothek direkt ins Popout-Fenster fallen lassen
    a.klick_auf("Fenster öffnen: OSYNTH Sampler");
    a.schritte(4);
    assert!(osynth::eigen::ist_offen(&a.h.ctx, &pid));

    let von_alt = a.wo("kick_alt.wav");
    // Mitte des Sampler-Popout-Fensters liegt geometrisch über dem Arrangement
    let popout_ziel = a.wo("Filter einschalten") + vec2(0.0, -140.0);
    a.ziehen(von_alt, popout_ziel, 12);
    a.schritte(4);
    assert_eq!(
        a.app().projekt().spuren.len(),
        1,
        "Drop aus der Bibliothek aufs Sampler-Popout darf KEINE neue Spur im Arrangement anlegen"
    );
    assert_eq!(
        sampler_datei(&a).as_deref(),
        Some("kick_alt.wav"),
        "Popout-Drop muss das Sample im Sampler ersetzen"
    );

    // 5. Gegenprobe: Popout schließen; Drop auf leere Arrangement-Fläche legt weiterhin eine neue Spur an
    osynth::eigen::schliessen(&a.h.ctx, &pid);
    a.schritte(3);
    let arr_leer = pos2(a.app().arrangement().x_von(4.0), a.app().arrangement().lineal_y() + 180.0);
    let von_neu2 = a.wo("cowbell_neu.wav");
    a.ziehen(von_neu2, arr_leer, 12);
    a.schritte(4);
    // Evtl. Tempo-Frage wegklicken
    if let Some(nein) = a.h.query_all_by_label("Nein").last().map(|n| n.rect().center()) {
        a.klick(nein);
        a.schritte(2);
    }
    assert_eq!(
        a.app().projekt().spuren.len(),
        2,
        "Drop auf leere Fläche im Arrangement muss weiterhin eine neue Audiospur anlegen"
    );
    let _ = egui::Pos2::ZERO;
}
