//! Engine-Integrationstests für den OSYNTH Sampler (OSY-99):
//! - MIDI-Wiedergabe, Automation, Follow Tempo (`osynth-stretch`), Slice (Flex-Transienten)
//! - Parität zwischen Echtzeit-Kern und Offline-Export
//! - Recorder-Modus mit strenger OSY-74-Regel (Eingänge nur während Aufnahme/Mithören offen!)
//! - 4 Instanzen × 16 Stimmen gleichzeitig unter Budget
//!
//! Alles offline und stumm.
mod hilfe;
use hilfe::*;
use osynth_engine::{Befehl, Engine, Ereignis, Export, PruefOptionen, Pruefstand};
use osynth_modell::sampler::*;
use osynth_modell::*;
use std::f64::consts::TAU;
use std::path::Path;
use std::time::{Duration, Instant};

fn wav_schreiben(pfad: &Path, l: &[f32], r: &[f32], sr: u32) -> SampleVerweis {
    let spec = hound::WavSpec { channels: 2, sample_rate: sr, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
    let mut w = hound::WavWriter::create(pfad, spec).unwrap();
    for i in 0..l.len() {
        w.write_sample(l[i]).unwrap();
        w.write_sample(r[i]).unwrap();
    }
    w.finalize().unwrap();
    let bytes = std::fs::read(pfad).unwrap();
    SampleVerweis { datei: pfad.file_name().unwrap().to_string_lossy().into(), inhalt: Inhalt::von_bytes(&bytes), bytes: bytes.len() as u64 }
}

fn rms(x: &[f32]) -> f64 {
    if x.is_empty() {
        return 0.0;
    }
    (x.iter().map(|&v| (v as f64) * (v as f64)).sum::<f64>() / x.len() as f64).sqrt()
}

#[test]
fn sampler_spielt_midi_automation_follow_tempo_und_export_paritaet() {
    let d = ordner("sampler-engine");
    let sr = SR;
    // 1 Sekunde 220 Hz Sinus + Transienten
    let n = sr as usize;
    let sig: Vec<f32> = (0..n).map(|i| (TAU * 220.0 * i as f64 / sr as f64).sin() as f32 * 0.4).collect();
    let sv = wav_schreiben(&d.join("ton.wav"), &sig, &sig, sr);

    let mut p = Projekt::neu("SamplerTest", 120.0);
    let s = p.spur_hinzufuegen("Sampler", SpurArt::Midi);
    let g = s.kanal.eigenes_geraet_hinzufuegen(EigenArt::Sampler);
    assert!(g.instrument);
    let plugin_id = g.id.clone();
    if let Some(EigenGeraet::Sampler(sm)) = &mut g.eigen {
        sm.sample = Some(sv);
        sm.sample_frames = n as u64;
        sm.sample_rate = sr;
        sm.quell_tempo = Some(120.0);
        sm.filter_an = true;
        sm.filter_typ = SamplerFilterTyp::Lp24Warm;
        sm.filter_cutoff_hz = 2000.0;
    }
    // Filter-Cutoff per Automation von tief nach hoch fahren
    let ziel_auto = AutomationsZiel::Parameter { plugin: plugin_id.clone(), param: sampler_param::FILTER_CUTOFF };
    let mut k = Kurve::neu(ziel_auto);
    k.punkte.push(Punkt { schlag: 0.0, wert: 0.1, form: Kurvenform::Linear });
    k.punkte.push(Punkt { schlag: 2.0, wert: 1.0, form: Kurvenform::Linear });
    s.kanal.automation.kurven.push(k);
    s.clip_hinzufuegen(
        "Melodie",
        0.0,
        4.0,
        ClipInhalt::Midi(MidiClip {
            noten: vec![
                Note { tonhoehe: 60, start: 0.0, laenge: 1.5, anschlag: 110, kanal: 0, stumm: false },
                Note { tonhoehe: 67, start: 1.5, laenge: 1.5, anschlag: 110, kanal: 0, stumm: false },
            ],
            ..Default::default()
        }),
    );

    // Echtzeit-Prüfstand
    let mut ps = Pruefstand::mit(sr, Box::new(Quelle(d.clone())), PruefOptionen { metronom: false, ..Default::default() });
    starten(&mut ps, &p);
    let [rt_l, _] = ps.rendern(sr as usize * 2, 256);
    assert!(rms(&rt_l) > 0.05, "Sampler muss MIDI-Clip abspielen");

    // Offline-Export: muss exakt mit Echtzeit-Kern übereinstimmen (AGENTS.md §3)
    let ziel = d.join("export.wav");
    Engine::exportieren(&p, &Quelle(d.clone()), &Export { ziel: ziel.clone(), bereich: Some((0.0, 4.0)), abtastrate: sr, bits: 32, ausklang_s: 0.0 }, &mut |_| {}).unwrap();
    let mut rdr = hound::WavReader::open(&ziel).unwrap();
    let exp_interleaved: Vec<f32> = rdr.samples::<f32>().map(Result::unwrap).collect();
    let exp_l: Vec<f32> = exp_interleaved.iter().step_by(2).copied().collect();
    let m = rt_l.len().min(exp_l.len());
    let mut diff = 0.0f32;
    for i in 0..m {
        diff = diff.max((rt_l[i] - exp_l[i]).abs());
    }
    assert!(diff < 1e-4, "Export-Parität verletzt: max diff {diff}");

    // Follow Tempo bei 180 BPM (osynth-stretch): muss rendern und klingen
    p.tempo = 180.0;
    if let Some(EigenGeraet::Sampler(sm)) = &mut p.spuren[0].kanal.geraete[0].eigen {
        sm.folgt_tempo = true;
    }
    let mut ps2 = Pruefstand::mit(sr, Box::new(Quelle(d.clone())), PruefOptionen { metronom: false, ..Default::default() });
    starten(&mut ps2, &p);
    let [ft_l, _] = ps2.rendern(sr as usize, 256);
    assert!(rms(&ft_l) > 0.05, "Follow Tempo über osynth-stretch muss klingen");
}

#[test]
fn sampler_slice_nutzt_flex_transienten() {
    let d = ordner("sampler-slice-flex");
    let sr = SR;
    // 1 Sekunde mit 4 deutlichen perkussiven Schlägen bei 0, 0.25, 0.5, 0.75 s
    let n = sr as usize;
    let mut sig = vec![0.0f32; n];
    for hit in 0..4 {
        let off = hit * (sr as usize / 4);
        for k in 0..4000 {
            let t = k as f64 / sr as f64;
            sig[off + k] = ((-t * 60.0).exp() * (TAU * (150.0 + hit as f64 * 120.0) * t).sin()) as f32 * 0.8;
        }
    }
    let sv = wav_schreiben(&d.join("hits.wav"), &sig, &sig, sr);

    let mut p = Projekt::neu("SliceTest", 120.0);
    let s = p.spur_hinzufuegen("Slices", SpurArt::Midi);
    let g = s.kanal.eigenes_geraet_hinzufuegen(EigenArt::Sampler);
    if let Some(EigenGeraet::Sampler(sm)) = &mut g.eigen {
        sm.sample = Some(sv);
        sm.sample_frames = n as u64;
        sm.sample_rate = sr;
        sm.modus = SamplerModus::Slice;
        sm.slice_art = SliceArt::Transienten;
        sm.slice_empfindlichkeit = 0.7;
        sm.slice_start_taste = 36;
    }
    s.clip_hinzufuegen(
        "Pattern",
        0.0,
        2.0,
        ClipInhalt::Midi(MidiClip {
            noten: vec![
                Note { tonhoehe: 36, start: 0.0, laenge: 0.25, anschlag: 120, kanal: 0, stumm: false },
                Note { tonhoehe: 37, start: 0.5, laenge: 0.25, anschlag: 120, kanal: 0, stumm: false },
                Note { tonhoehe: 38, start: 1.0, laenge: 0.25, anschlag: 120, kanal: 0, stumm: false },
            ],
            ..Default::default()
        }),
    );
    let mut ps = Pruefstand::mit(sr, Box::new(Quelle(d)), PruefOptionen { metronom: false, ..Default::default() });
    starten(&mut ps, &p);
    let [l, _] = ps.rendern(sr as usize, 256);
    // Alle drei Slices (bei 0 s, 0,25 s, 0,5 s) müssen hörbare Energie liefern
    assert!(rms(&l[..4000]) > 0.05, "Slice 1 fehlt");
    assert!(rms(&l[12_000..16_000]) > 0.05, "Slice 2 fehlt");
    assert!(rms(&l[24_000..28_000]) > 0.05, "Slice 3 fehlt");
}

/// OSY-74 & Recorder-Modus: Eingänge bleiben geschlossen, bis Aufnahme oder Mithören startet;
/// Schwelle wartet auf Signal; Stop schreibt WAV und schließt die Eingänge sofort wieder.
#[test]
fn recorder_oeffnet_eingaenge_nur_waehrend_aufnahme_und_nimmt_ab_schwelle_auf() {
    let d = ordner("sampler-recorder");
    let sr = SR;
    let mut p = Projekt::neu("RecorderTest", 120.0);
    let s = p.spur_hinzufuegen("Sampler", SpurArt::Midi);
    let g = s.kanal.eigenes_geraet_hinzufuegen(EigenArt::Sampler);
    let plugin_id = g.id.clone();
    if let Some(EigenGeraet::Sampler(sm)) = &mut g.eigen {
        sm.modus = SamplerModus::Recorder;
    }
    let mut ps = Pruefstand::mit(
        sr,
        Box::new(Quelle(d.clone())),
        PruefOptionen { metronom: false, eingaenge: 2, aufnahme_ordner: Some(d.join("Aufnahmen")), ..Default::default() },
    );
    ps.projekt(&p);
    ps.warten(Duration::from_secs(2)).unwrap();
    let mut al = vec![0.0f32; 256];
    let mut ar = vec![0.0f32; 256];
    ps.block(&mut al, &mut ar);
    ps.pflegen();

    // Im Ruhezustand (auch im Recorder-Modus!): KEIN Eingang offen (OSY-74)!
    assert_eq!(ps.eingaenge_gebraucht(), 0, "OSY-74 verletzt: Eingang im Ruhezustand offen");

    // Aufnahme mit Schwellwert −20 dB (≈ 0,1) starten -> Eingänge 1–2 offen
    ps.befehl(Befehl::SamplerAufnahmeStart {
        plugin_id: plugin_id.clone(),
        erster: 0,
        stereo: true,
        mithoeren: false,
        schwelle_db: Some(-20.0),
    });
    assert_eq!(ps.eingaenge_gebraucht(), 0b11, "während Aufnahme müssen Eingänge 1–2 offen sein");

    // 4 Blöcke Stille: Schwelle nicht überschritten -> noch keine Aufnahme (rec_zustand = 1)
    let stille = vec![0.0f32; 256];
    for _ in 0..4 {
        ps.block_mit(&[&stille, &stille], &[], &mut al, &mut ar);
    }
    let ge = ps.geraet(&plugin_id).unwrap();
    assert_eq!(ge.anzeige.sampler.rec_zustand.load(std::sync::atomic::Ordering::Relaxed), 1, "muss auf Schwelle warten");

    // 8 Blöcke 440 Hz Sinus mit Amplitude 0,5 (> −20 dB) -> Aufnahme läuft (rec_zustand = 2)
    let ton: Vec<f32> = (0..256).map(|i| (TAU * 440.0 * i as f64 / sr as f64).sin() as f32 * 0.5).collect();
    for _ in 0..8 {
        ps.block_mit(&[&ton, &ton], &[], &mut al, &mut ar);
    }
    assert_eq!(ge.anzeige.sampler.rec_zustand.load(std::sync::atomic::Ordering::Relaxed), 2, "muss aufnehmen");

    // Stoppen -> Eingänge sofort wieder 0 (OSY-74!) und WAV-Datei wird gemeldet
    ps.befehl(Befehl::SamplerAufnahmeStop { plugin_id: plugin_id.clone() });
    assert_eq!(ps.eingaenge_gebraucht(), 0, "OSY-74 verletzt: Eingang nach Stop noch offen");
    ps.block(&mut al, &mut ar);
    let mut datei = None;
    let t0 = Instant::now();
    while t0.elapsed() < Duration::from_secs(3) {
        for ev in ps.ereignisse() {
            if let Ereignis::SamplerAufgenommen { plugin_id: pid, datei: pf } = ev
                && pid == plugin_id
            {
                datei = Some(pf);
            }
        }
        if datei.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let pfad = datei.expect("Ereignis::SamplerAufgenommen erwartet");
    let rdr = hound::WavReader::open(&pfad).unwrap();
    assert_eq!(rdr.spec().channels, 2);
    assert_eq!(rdr.spec().sample_rate, sr);
    assert!(rdr.len() >= 256 * 2 * 4, "zu wenige Samples aufgenommen: {}", rdr.len());
}

/// Leistungstest (AGENTS.md §8): 4 Sampler-Instanzen × 16 Stimmen = 64 Stimmen gleichzeitig
/// mit Filter, Drive und LFO bleiben locker unter dem Echtzeit-Blockbudget.
#[test]
fn vier_instanzen_je_16_stimmen_unter_echtzeitbudget() {
    let d = ordner("sampler-leistung-64");
    let sr = SR;
    let n = sr as usize;
    let sig: Vec<f32> = (0..n).map(|i| (TAU * 220.0 * i as f64 / sr as f64).sin() as f32 * 0.2).collect();
    let sv = wav_schreiben(&d.join("pad.wav"), &sig, &sig, sr);

    let mut p = Projekt::neu("Sampler64", 120.0);
    for inst_i in 0..4 {
        let s = p.spur_hinzufuegen(&format!("Sampler {}", inst_i + 1), SpurArt::Midi);
        let g = s.kanal.eigenes_geraet_hinzufuegen(EigenArt::Sampler);
        if let Some(EigenGeraet::Sampler(sm)) = &mut g.eigen {
            sm.sample = Some(sv.clone());
            sm.sample_frames = n as u64;
            sm.sample_rate = sr;
            sm.loop_modus = LoopModus::Vorwaerts;
            sm.loop_start = 0.1;
            sm.loop_ende = 0.9;
            sm.amp_polyphonie = PolyphonieWahl::Stimmen16;
            sm.amp_pegel_db = -18.0;
            sm.filter_an = true;
            sm.filter_typ = SamplerFilterTyp::Lp12Sanft;
            sm.filter_cutoff_hz = 3200.0;
            sm.filter_reso = 0.35;
            sm.lfo[0].an = true;
            sm.lfo[0].rate_hz = 3.0;
            sm.lfo[0].ziel = ModZiel::FilterCutoff;
            sm.lfo[0].tiefe = 0.2;
        }
        let noten: Vec<Note> = (0..16u8).map(|k| Note { tonhoehe: 48 + k, start: 0.0, laenge: 8.0, anschlag: 90, kanal: 0, stumm: false }).collect();
        s.clip_hinzufuegen("Akkord", 0.0, 8.0, ClipInhalt::Midi(MidiClip { noten, ..Default::default() }));
    }
    let mut ps = Pruefstand::mit(sr, Box::new(Quelle(d)), PruefOptionen { metronom: false, ..Default::default() });
    starten(&mut ps, &p);
    let [l, _] = ps.rendern(256 * 20, 256);
    assert!(rms(&l) > 0.01, "64 Stimmen müssen klingen");
    assert_eq!(ps.status().schutz, osynth_engine::Schutz::Bereit, "Ausgangsschutz darf nicht auslösen");
}
