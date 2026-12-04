//! Reproduzierbarer 56-Spuren-Engine-Stress-Benchmark (offline, stumm, deterministisch).
//!
//! Baut ein voll ausgebautes Großprojekt (56 Spuren, 4 Gruppenbusse, 4 FX-Return-Busse, Master,
//! Audio-/MIDI-/Muster-Clips, Automationen, Sends, Sidechain, mehrere Instanzen von Raumhall,
//! Echo, Modulations-FX, Analyse, Kanal-EQ, Kompressor, Multiband, Limiter, Sampler, L-Faux,
//! Clipper, Transient, AufAb) und misst Block-Rechenzeiten am echten Audio-Kern (`Pruefstand`).
//!
//! Aufruf:
//! `nice -n 19 ionice -c3 env OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party cargo run --release -p osynth-engine --example stress_bench -j 4`
use assert_no_alloc::{AllocDisabler, assert_no_alloc};
use osynth_engine::{Befehl, PruefOptionen, Pruefstand, SampleQuelle};
use osynth_modell::automation::{AutomationsModus, AutomationsZiel, Kurve, Punkt};
use osynth_modell::{
    Abgriff, AudioClip, Ausgang, ChorusEinstellung, ChorusModus, Clip, ClipInhalt, DelayCharakter,
    DelayEinstellung, DrumKit, EigenArt, EigenGeraet, EqBand, EqEinstellung, EqTyp,
    FlangerEinstellung, FlangerModus, Inhalt, Klang, KompEinstellung, KompTyp, LfoEinstellung,
    LfoFilterTyp, LimiterEinstellung, LimiterUeberabtastung, MbBand, MbEinstellung, MidiClip,
    Muster, MusterClip, Note, PhaserEinstellung, PhaserModus, Projekt, ReverbAera,
    ReverbEinstellung, ReverbModus, SampleVerweis, Send, SidechainQuelle, SpurArt, Step,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[global_allocator]
static ALLOC: AllocDisabler = AllocDisabler;

const SR: u32 = 48_000;
const BLOCK: usize = 256;
const WARM_BLOECKE: usize = 128;
const MESS_BLOECKE: usize = 600; // 3,2 s Echtzeit-Audio

struct TempSamples {
    pfade: HashMap<Inhalt, PathBuf>,
}

impl SampleQuelle for TempSamples {
    fn pfad(&self, sample: &SampleVerweis) -> PathBuf {
        self.pfade.get(&sample.inhalt).cloned().unwrap_or_default()
    }
}

fn wav_schreiben(pfad: &Path, freq: f64, dauer_s: f64) -> SampleVerweis {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: SR,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(pfad, spec).expect("wav");
    let n = (dauer_s * SR as f64) as usize;
    for i in 0..n {
        let t = i as f64 / SR as f64;
        let env = (t * 25.0).min(1.0) * (1.0 - (t / dauer_s) * 0.3);
        let l = ((2.0 * std::f64::consts::PI * freq * t).sin() * 0.3
            + (2.0 * std::f64::consts::PI * freq * 2.01 * t).sin() * 0.15)
            * env;
        let r = ((2.0 * std::f64::consts::PI * (freq * 1.003) * t).sin() * 0.3
            + (2.0 * std::f64::consts::PI * freq * 3.01 * t).sin() * 0.12)
            * env;
        w.write_sample((l.clamp(-1.0, 1.0) * 32000.0) as i16).unwrap();
        w.write_sample((r.clamp(-1.0, 1.0) * 32000.0) as i16).unwrap();
    }
    w.finalize().unwrap();
    let bytes = std::fs::metadata(pfad).map(|m| m.len()).unwrap_or(0);
    let hex = format!("{:064x}", (freq as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15));
    SampleVerweis {
        datei: pfad.file_name().unwrap().to_string_lossy().into_owned(),
        inhalt: Inhalt::aus_hex(&hex).unwrap(),
        bytes,
    }
}

fn eq_aktiv(f1: f64, f2: f64, dyn_an: bool) -> EigenGeraet {
    let mut b0 = EqBand::neu(0, 45.0);
    b0.typ = EqTyp::Hochpass;
    let mut b1 = EqBand::neu(1, f1);
    b1.gain_db = -2.5;
    if dyn_an {
        b1.dynamik_db = -3.0;
    }
    let mut b2 = EqBand::neu(2, f2);
    b2.gain_db = 2.0;
    let mut b3 = EqBand::neu(3, 11_000.0);
    b3.typ = EqTyp::HoehenRegal;
    b3.gain_db = 1.5;
    EigenGeraet::KanalEq(EqEinstellung { baender: vec![b0, b1, b2, b3], ..Default::default() })
}

fn mb_4band() -> EigenGeraet {
    let grenzen = [(20.0, 120.0), (120.0, 600.0), (600.0, 3500.0), (3500.0, 20_000.0)];
    let baender = grenzen
        .iter()
        .enumerate()
        .map(|(i, &(a, b))| {
            let mut band = MbBand::neu(i as u8, a, b);
            band.schwelle_db = -22.0;
            band.ratio = 2.5;
            band
        })
        .collect();
    EigenGeraet::Multiband(MbEinstellung { baender, ..Default::default() })
}

fn stress_projekt_bauen(temp_dir: &Path) -> (Projekt, TempSamples) {
    let mut p = Projekt::neu("OSYNTH Stress 56", 128.0);
    p.loop_bereich.an = true;
    p.loop_bereich.start = 0.0;
    p.loop_bereich.ende = 16.0;

    let mut pfade = HashMap::new();
    let freqs = [65.4, 98.0, 130.8, 196.0, 261.6, 392.0, 523.2, 784.0];
    let mut samples = Vec::new();
    for (i, &f) in freqs.iter().enumerate() {
        let pfad = temp_dir.join(format!("stem_{i}.wav"));
        let sv = wav_schreiben(&pfad, f, 4.0);
        pfade.insert(sv.inhalt.clone(), pfad);
        samples.push(sv);
    }

    // 4 Gruppenbusse + 4 FX-Return-Busse
    let mut bus_ids = Vec::new();
    let bus_namen = [
        "Drums Bus",
        "Bass Bus",
        "Synth Bus",
        "Atmo Bus",
        "FX Hall",
        "FX Platte",
        "FX Echo",
        "FX Mod",
    ];
    for (bi, &name) in bus_namen.iter().enumerate() {
        let bus = p.bus_hinzufuegen(name);
        bus.ist_return = bi >= 4;
        bus.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq).eigen =
            Some(eq_aktiv(220.0, 3200.0, bi < 4));
        match bi {
            0 => {
                bus.kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor).eigen =
                    Some(EigenGeraet::Kompressor(KompEinstellung {
                        typ: KompTyp::BusVca,
                        schwelle_db: -18.0,
                        ..Default::default()
                    }));
                bus.kanal.eigenes_geraet_hinzufuegen(EigenArt::Transient);
            }
            1 | 2 => {
                bus.kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor);
                bus.kanal.eigenes_geraet_hinzufuegen(EigenArt::Multiband).eigen = Some(mb_4band());
            }
            3 => {
                bus.kanal.eigenes_geraet_hinzufuegen(EigenArt::AufAb);
                bus.kanal.eigenes_geraet_hinzufuegen(EigenArt::Analyse);
            }
            4 => {
                let mut rv = ReverbEinstellung::default();
                rv.modus = ReverbModus::Konzertsaal;
                rv.aera = ReverbAera::Era1980s;
                rv.nur_wet = true;
                bus.kanal.eigenes_geraet_hinzufuegen(EigenArt::Reverb).eigen =
                    Some(EigenGeraet::Reverb(Box::new(rv)));
            }
            5 => {
                let mut rv = ReverbEinstellung::default();
                rv.modus = ReverbModus::Plattenhall;
                rv.aera = ReverbAera::Era1970s;
                rv.nur_wet = true;
                bus.kanal.eigenes_geraet_hinzufuegen(EigenArt::Reverb).eigen =
                    Some(EigenGeraet::Reverb(Box::new(rv)));
            }
            6 => {
                let mut dl = DelayEinstellung::default();
                dl.charakter = DelayCharakter::Tape;
                dl.nur_wet = true;
                bus.kanal.eigenes_geraet_hinzufuegen(EigenArt::Delay).eigen =
                    Some(EigenGeraet::Delay(Box::new(dl)));
            }
            _ => {
                let mut ch = ChorusEinstellung::default();
                ch.modus = ChorusModus::Ensemble;
                bus.kanal.eigenes_geraet_hinzufuegen(EigenArt::Chorus).eigen =
                    Some(EigenGeraet::Chorus(Box::new(ch)));
                let mut ph = PhaserEinstellung::default();
                ph.modus = PhaserModus::Stufen12;
                bus.kanal.eigenes_geraet_hinzufuegen(EigenArt::Phaser).eigen =
                    Some(EigenGeraet::Phaser(Box::new(ph)));
            }
        }
        bus_ids.push(bus.id.clone());
    }

    // 56 Spuren: 48 Audio-Spuren + 4 Drum-Muster-Spuren + 4 MIDI-Sampler-Spuren
    let mut kick_spur_id = String::new();
    for si in 0..56usize {
        let ist_drum = (48..52).contains(&si);
        let ist_midi = si >= 52;
        let art = if ist_drum || ist_midi { SpurArt::Midi } else { SpurArt::Audio };
        let muster_opt = if ist_drum {
            let mut m = Muster::neu(&format!("Beat {si}"));
            for (zi, zeile) in m.zeilen.iter_mut().enumerate() {
                zeile.steps = (0..m.laenge)
                    .filter(|st| (*st as usize + zi) % 4 == 0)
                    .map(|nr| Step::neu(nr, 100))
                    .collect();
            }
            let mid = m.id.clone();
            p.muster.push(m);
            Some(mid)
        } else {
            None
        };

        let s = p.spur_hinzufuegen(&format!("Spur {:02}", si + 1), art);
        if si == 0 {
            kick_spur_id = s.id.clone();
        }
        s.kanal.ausgang = Ausgang::Bus(bus_ids[si % 4].clone());
        s.kanal.lautstaerke_db = -14.0;
        s.kanal.pan = ((si % 9) as f64 - 4.0) * 0.18;

        let eq_id = {
            let pl = s.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
            pl.eigen = Some(eq_aktiv(180.0 + (si as f64) * 15.0, 2400.0 + (si as f64) * 40.0, si % 4 == 0));
            pl.id.clone()
        };
        if si % 2 == 0 {
            let komp = s.kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor);
            if si % 8 == 2 && !kick_spur_id.is_empty() {
                komp.sidechain.push(SidechainQuelle {
                    kanal: kick_spur_id.clone(),
                    abgriff: Abgriff::NachFader,
                });
            }
        }
        match si % 12 {
            1 => {
                let mut rv = ReverbEinstellung::default();
                rv.modus = if si % 24 == 1 { ReverbModus::Konzertsaal } else { ReverbModus::Raum };
                s.kanal.eigenes_geraet_hinzufuegen(EigenArt::Reverb).eigen =
                    Some(EigenGeraet::Reverb(Box::new(rv)));
            }
            3 => {
                let mut dl = DelayEinstellung::default();
                dl.charakter = DelayCharakter::VintageLoFi;
                s.kanal.eigenes_geraet_hinzufuegen(EigenArt::Delay).eigen =
                    Some(EigenGeraet::Delay(Box::new(dl)));
            }
            5 => {
                let mut ch = ChorusEinstellung::default();
                ch.modus = ChorusModus::Ensemble;
                s.kanal.eigenes_geraet_hinzufuegen(EigenArt::Chorus).eigen =
                    Some(EigenGeraet::Chorus(Box::new(ch)));
            }
            7 => {
                let mut fl = FlangerEinstellung::default();
                fl.modus = FlangerModus::Tape;
                s.kanal.eigenes_geraet_hinzufuegen(EigenArt::Flanger).eigen =
                    Some(EigenGeraet::Flanger(Box::new(fl)));
            }
            9 => {
                let mut ph = PhaserEinstellung::default();
                ph.modus = PhaserModus::BarberpoleAuf;
                s.kanal.eigenes_geraet_hinzufuegen(EigenArt::Phaser).eigen =
                    Some(EigenGeraet::Phaser(Box::new(ph)));
            }
            10 => {
                let mut lfo = LfoEinstellung::default();
                lfo.filter_typ = LfoFilterTyp::Tiefpass;
                s.kanal.eigenes_geraet_hinzufuegen(EigenArt::LfoTool).eigen =
                    Some(EigenGeraet::LfoTool(Box::new(lfo)));
            }
            11 => {
                s.kanal.eigenes_geraet_hinzufuegen(EigenArt::Analyse);
            }
            _ => {}
        }
        if si % 16 == 6 {
            s.kanal.eigenes_geraet_hinzufuegen(EigenArt::Clipper);
        }

        s.kanal.sends.push(Send {
            id: format!("send-{si}-a"),
            ziel: bus_ids[4 + (si % 4)].clone(),
            pegel_db: -18.0,
            vor_fader: false,
            aus: false,
        });

        if si % 2 == 0 {
            s.kanal.automation.modus = AutomationsModus::Read;
            let k_vol = Kurve {
                ziel: AutomationsZiel::Lautstaerke,
                punkte: if si % 4 == 0 {
                    vec![Punkt::neu(0.0, 0.72), Punkt::neu(64.0, 0.72)]
                } else {
                    vec![
                        Punkt::neu(0.0, 0.65),
                        Punkt::neu(4.0, 0.78),
                        Punkt::neu(8.0, 0.70),
                        Punkt::neu(16.0, 0.75),
                    ]
                },
            };
            s.kanal.automation.kurven.push(k_vol);
            s.kanal.automation.kurven.push(Kurve {
                ziel: AutomationsZiel::Parameter { plugin: eq_id, param: 0 },
                punkte: vec![Punkt::neu(0.0, 0.5), Punkt::neu(8.0, 0.55), Punkt::neu(16.0, 0.5)],
            });
        }

        if let Some(mid) = muster_opt {
            let mut kit = DrumKit::default();
            for (k, ton) in [36u8, 38, 42, 46].iter().enumerate() {
                let mut kl = Klang::neu(&format!("Hit {k}"), *ton, samples[k % samples.len()].clone());
                kl.lautstaerke_db = -12.0;
                kit.klang_setzen(kl);
            }
            s.drumkit = Some(kit);
            for ci in 0..8 {
                s.clips.push(Clip {
                    id: format!("clip-{si}-{ci}"),
                    name: format!("Beat {ci}"),
                    position: ci as f64 * 4.0,
                    laenge: 4.0,
                    inhalt: ClipInhalt::Muster(MusterClip { muster: mid.clone() }),
                    schleife: None,
                    farbe: None,
                    stumm: false,
                });
            }
        } else if ist_midi {
            s.kanal.eigenes_geraet_hinzufuegen(EigenArt::Sampler);
            for ci in 0..8 {
                let noten = (0..8)
                    .map(|k| Note {
                        tonhoehe: 48 + ((si + k * 3) % 24) as u8,
                        start: k as f64 * 0.5,
                        laenge: 0.4,
                        anschlag: 96,
                        kanal: 0,
                        stumm: false,
                    })
                    .collect();
                s.clips.push(Clip {
                    id: format!("clip-{si}-{ci}"),
                    name: format!("MIDI {ci}"),
                    position: ci as f64 * 4.0,
                    laenge: 4.0,
                    inhalt: ClipInhalt::Midi(MidiClip { noten, regler: Vec::new(), skala: None }),
                    schleife: None,
                    farbe: None,
                    stumm: false,
                });
            }
        } else {
            let sv = samples[si % samples.len()].clone();
            for ci in 0..8 {
                let mut ac = AudioClip::neu(sv.clone());
                ac.pegel_db = -6.0;
                ac.einblenden = 0.05;
                ac.ausblenden = 0.05;
                s.clips.push(Clip {
                    id: format!("clip-{si}-{ci}"),
                    name: format!("Audio {ci}"),
                    position: ci as f64 * 8.0,
                    laenge: 7.5,
                    inhalt: ClipInhalt::Audio(ac),
                    schleife: None,
                    farbe: None,
                    stumm: false,
                });
            }
        }
    }

    // Master-Kette: Kanal-EQ + Multiband + Limiter (4x OS) + Analyse
    p.master.eigenes_geraet_hinzufuegen(EigenArt::KanalEq).eigen = Some(eq_aktiv(120.0, 8000.0, true));
    p.master.eigenes_geraet_hinzufuegen(EigenArt::Multiband).eigen = Some(mb_4band());
    let mut lim = LimiterEinstellung::default();
    lim.verstaerkung_db = 3.0;
    lim.ueberabtastung = LimiterUeberabtastung::X4;
    lim.true_peak = true;
    p.master.eigenes_geraet_hinzufuegen(EigenArt::Limiter).eigen = Some(EigenGeraet::Limiter(lim));
    p.master.eigenes_geraet_hinzufuegen(EigenArt::Analyse);

    (p, TempSamples { pfade })
}

fn main() {
    let temp = std::env::temp_dir().join(format!("osynth-stress-bench-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp);
    std::fs::create_dir_all(&temp).expect("temp dir");

    let (projekt, quelle) = stress_projekt_bauen(&temp);
    let eigene_gesamt = projekt.spuren.iter().map(|s| s.kanal.geraete.len()).sum::<usize>()
        + projekt.busse.iter().map(|b| b.kanal.geraete.len()).sum::<usize>()
        + projekt.master.geraete.len();
    let clips_gesamt: usize = projekt.spuren.iter().map(|s| s.clips.len()).sum();
    let auto_kurven: usize = projekt.spuren.iter().map(|s| s.kanal.automation.kurven.len()).sum();

    println!(
        "=== OSYNTH Engine 56-Spuren-Stress-Benchmark ({} Spuren, {} Busse, {} Clips, {} Auto-Kurven, {} eigene Geräte) ===",
        projekt.spuren.len(),
        projekt.busse.len(),
        clips_gesamt,
        auto_kurven,
        eigene_gesamt
    );

    let mut stand = Pruefstand::mit(
        SR,
        Box::new(quelle),
        PruefOptionen { metronom: false, ..Default::default() },
    );
    stand.projekt(&projekt);
    stand.warten(Duration::from_secs(30)).expect("samples laden");
    stand.befehl(Befehl::Springen(0.0));
    stand.befehl(Befehl::Abspielen);

    let mut l = vec![0.0f32; BLOCK];
    let mut r = vec![0.0f32; BLOCK];

    // Warmup
    for _ in 0..WARM_BLOECKE {
        stand.block(&mut l, &mut r);
    }

    // Messlauf mit strikter assert_no_alloc-Prüfung!
    let mut zeiten_us = Vec::with_capacity(MESS_BLOECKE);
    let mut peak = 0.0f32;
    let mut non_finite = 0usize;

    for _ in 0..MESS_BLOECKE {
        let t0 = Instant::now();
        assert_no_alloc(|| {
            stand.block(&mut l, &mut r);
        });
        zeiten_us.push(t0.elapsed().as_secs_f64() * 1e6);
        for (&a, &b) in l.iter().zip(r.iter()) {
            if !a.is_finite() || !b.is_finite() {
                non_finite += 1;
            }
            peak = peak.max(a.abs()).max(b.abs());
        }
    }

    zeiten_us.sort_by(|a, b| a.total_cmp(b));
    let budget_us = BLOCK as f64 / SR as f64 * 1e6; // 5333.33 us
    let mittel = zeiten_us.iter().sum::<f64>() / zeiten_us.len() as f64;
    let p50 = zeiten_us[zeiten_us.len() / 2];
    let p95 = zeiten_us[(zeiten_us.len() * 95) / 100];
    let p99 = zeiten_us[(zeiten_us.len() * 99) / 100];
    let max = *zeiten_us.last().unwrap();

    println!("  Blockgröße: {} Samples @ {} Hz (Budget: {:.2} µs)", BLOCK, SR, budget_us);
    println!("  Mittel: {:7.1} µs ({:5.1} % Budget)", mittel, mittel / budget_us * 100.0);
    println!("  p50:    {:7.1} µs ({:5.1} % Budget)", p50, p50 / budget_us * 100.0);
    println!("  p95:    {:7.1} µs ({:5.1} % Budget)", p95, p95 / budget_us * 100.0);
    println!("  p99:    {:7.1} µs ({:5.1} % Budget)", p99, p99 / budget_us * 100.0);
    println!("  Max:    {:7.1} µs ({:5.1} % Budget)", max, max / budget_us * 100.0);
    println!("  Peak: {:.4}, non-finite: {}, assert_no_alloc: OK", peak, non_finite);
    assert_eq!(non_finite, 0, "Audio-Kern lieferte NaN/Inf!");

    let _ = std::fs::remove_dir_all(&temp);
}
