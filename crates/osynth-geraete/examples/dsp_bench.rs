//! Deterministischer DSP-Mikrobenchmark aller eigenen OSYNTH-Geräte (Release-Profil).
//!
//! Aufruf:
//! `nice -n 19 ionice -c3 env OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party cargo run --release -p osynth-geraete --example dsp_bench -j 4`
//!
//! Offline und stumm. Misst ns/Sample und Anteil eines 48-kHz-Echtzeit-Kerns (20833 ns/Sample)
//! sowohl unter aktivem Stereo-Signal als auch im eingeschwungenen Stille-/Leerlauf-Zustand.
use osynth_geraete::analyse::SpektrumRechner;
use osynth_geraete::bausteine::denormal::Schutz;
use osynth_geraete::{Geteilt, Instanz, SamplerAudio, SamplerDaten};
use osynth_modell::sampler::{LoopModus, SamplerFilterTyp};
use osynth_modell::{
    AnalyseEinstellung, AufAbEinstellung, ChorusEinstellung, ChorusModus, ClipEinstellung,
    ClipUeberabtastung, DelayCharakter, DelayEinstellung, DynModus, EigenGeraet, EqBand,
    EqCharakter, EqEinstellung, EqPhasenmodus, EqTyp, FlangerEinstellung, FlangerModus,
    KompEinstellung, KompTyp, LfoEinstellung, LfoFilterTyp, LimiterEinstellung,
    LimiterUeberabtastung, MbBand, MbEinstellung, MbModus, MbUeberabtastung, PhaserEinstellung,
    PhaserModus, ReverbAera, ReverbEinstellung, ReverbModus, SamplerEinstellung,
    TransientEinstellung, WerkzeugEinstellung,
};
use std::hint::black_box;
use std::sync::Arc;
use std::time::Instant;

const SR: f64 = 48_000.0;
const BLOCK: usize = 256;
const WARM_BLOECKE: usize = 64;
const MESS_BLOECKE: usize = 400; // 102.400 Samples = 2,13 s Audio

fn test_signal(n: usize) -> (Vec<f32>, Vec<f32>) {
    let mut l = vec![0.0f32; n];
    let mut r = vec![0.0f32; n];
    for i in 0..n {
        let t = i as f64 / SR;
        let a = (2.0 * std::f64::consts::PI * 110.0 * t).sin() * 0.35
            + (2.0 * std::f64::consts::PI * 443.0 * t).sin() * 0.25
            + (2.0 * std::f64::consts::PI * 2317.0 * t).sin() * 0.15
            + (2.0 * std::f64::consts::PI * 7821.0 * t).sin() * 0.08;
        let b = (2.0 * std::f64::consts::PI * 110.5 * t).sin() * 0.35
            + (2.0 * std::f64::consts::PI * 511.0 * t).sin() * 0.25
            + (2.0 * std::f64::consts::PI * 2689.0 * t).sin() * 0.15
            + (2.0 * std::f64::consts::PI * 8431.0 * t).sin() * 0.08;
        l[i] = a as f32;
        r[i] = b as f32;
    }
    (l, r)
}

fn messen_instanz(
    name: &str,
    mut inst: Instanz,
    aktiv_l: &[f32],
    aktiv_r: &[f32],
    mit_sidechain: bool,
    stille_testen: bool,
    bloecke: usize,
) -> (f64, Option<f64>) {
    let _schutz = Schutz::an();
    let mut l = vec![0.0f32; BLOCK];
    let mut r = vec![0.0f32; BLOCK];
    let mut sc_l = vec![0.0f32; BLOCK];
    let mut sc_r = vec![0.0f32; BLOCK];

    // Einschwingen
    for b in 0..WARM_BLOECKE {
        let off = (b * BLOCK) % (aktiv_l.len() - BLOCK);
        l.copy_from_slice(&aktiv_l[off..off + BLOCK]);
        r.copy_from_slice(&aktiv_r[off..off + BLOCK]);
        if mit_sidechain {
            sc_l.copy_from_slice(&aktiv_r[off..off + BLOCK]);
            sc_r.copy_from_slice(&aktiv_l[off..off + BLOCK]);
        }
        inst.transport(128.0, true, (b * BLOCK) as f64 / SR * 128.0 / 60.0);
        inst.prozess(&mut l, &mut r, mit_sidechain.then_some([&sc_l[..], &sc_r[..]]));
    }

    // Aktiv messen (Median aus 3 Läufen für reproduzierbare Werte)
    let mut best_aktiv = f64::INFINITY;
    let mut acc = 0.0f64;
    for _ in 0..3 {
        let t0 = Instant::now();
        for b in 0..bloecke {
            let off = (b * BLOCK) % (aktiv_l.len() - BLOCK);
            l.copy_from_slice(&aktiv_l[off..off + BLOCK]);
            r.copy_from_slice(&aktiv_r[off..off + BLOCK]);
            if mit_sidechain {
                sc_l.copy_from_slice(&aktiv_r[off..off + BLOCK]);
                sc_r.copy_from_slice(&aktiv_l[off..off + BLOCK]);
            }
            inst.transport(128.0, true, (b * BLOCK) as f64 / SR * 128.0 / 60.0);
            inst.prozess(&mut l, &mut r, mit_sidechain.then_some([&sc_l[..], &sc_r[..]]));
            acc += l[0] as f64 + r[BLOCK - 1] as f64;
        }
        let dt = t0.elapsed().as_nanos() as f64 / (bloecke * BLOCK) as f64;
        if dt < best_aktiv {
            best_aktiv = dt;
        }
    }
    black_box(acc);

    let stille_ns = if stille_testen {
        inst.zuruecksetzen();
        sc_l.fill(0.0);
        sc_r.fill(0.0);
        for _ in 0..32 {
            l.fill(0.0);
            r.fill(0.0);
            inst.prozess(&mut l, &mut r, mit_sidechain.then_some([&sc_l[..], &sc_r[..]]));
        }
        let mut best_s = f64::INFINITY;
        let mut sacc = 0.0f64;
        for _ in 0..3 {
            let t0 = Instant::now();
            for _ in 0..bloecke {
                l.fill(0.0);
                r.fill(0.0);
                inst.prozess(&mut l, &mut r, mit_sidechain.then_some([&sc_l[..], &sc_r[..]]));
                sacc += l[0] as f64 + r[BLOCK - 1] as f64;
            }
            let dt = t0.elapsed().as_nanos() as f64 / (bloecke * BLOCK) as f64;
            if dt < best_s {
                best_s = dt;
            }
        }
        black_box(sacc);
        Some(best_s)
    } else {
        None
    };

    let rt_pct = best_aktiv / (1e9 / SR) * 100.0;
    match stille_ns {
        Some(s) => {
            let s_pct = s / (1e9 / SR) * 100.0;
            println!(
                "{:<34} aktiv: {:7.1} ns/smp ({:5.2} % RT) | stille: {:7.1} ns/smp ({:5.2} % RT)",
                name, best_aktiv, rt_pct, s, s_pct
            );
        }
        None => {
            println!(
                "{:<34} aktiv: {:7.1} ns/smp ({:5.2} % RT)",
                name, best_aktiv, rt_pct
            );
        }
    }
    (best_aktiv, stille_ns)
}

fn eq_8band_dyn(phase: EqPhasenmodus, spektral: bool, charakter: EqCharakter) -> EigenGeraet {
    let freqs = [60.0, 140.0, 320.0, 750.0, 1600.0, 3400.0, 7200.0, 13000.0];
    let baender = freqs
        .iter()
        .enumerate()
        .map(|(i, &f)| {
            let mut b = EqBand::neu(i as u8, f);
            b.typ = match i {
                0 => EqTyp::Hochpass,
                7 => EqTyp::HoehenRegal,
                _ => EqTyp::Glocke,
            };
            b.gain_db = if i % 2 == 0 { 2.5 } else { -2.0 };
            b.dynamik_db = if i >= 1 && i <= 4 { -4.0 } else { 0.0 };
            if spektral && i == 3 {
                b.dyn_modus = DynModus::Spektral;
            }
            b
        })
        .collect();
    EigenGeraet::KanalEq(EqEinstellung {
        baender,
        phasenmodus: phase,
        charakter,
        ..Default::default()
    })
}

fn mb_6band(modus: MbModus, os: MbUeberabtastung) -> EigenGeraet {
    let grenzen = [
        (20.0, 90.0),
        (90.0, 260.0),
        (260.0, 850.0),
        (850.0, 2600.0),
        (2600.0, 7500.0),
        (7500.0, 20_000.0),
    ];
    let baender = grenzen
        .iter()
        .enumerate()
        .map(|(i, &(a, b))| {
            let mut band = MbBand::neu(i as u8, a, b);
            band.schwelle_db = -24.0;
            band.ratio = 3.0;
            band
        })
        .collect();
    EigenGeraet::Multiband(MbEinstellung {
        baender,
        modus,
        ueberabtastung: os,
        ..Default::default()
    })
}

fn sampler_instanz(stimmen: usize) -> Instanz {
    let mut e = SamplerEinstellung::default();
    e.loop_modus = LoopModus::Vorwaerts;
    e.filter_an = true;
    e.filter_typ = SamplerFilterTyp::Lp24Warm;
    e.filter_cutoff_hz = 2400.0;
    e.filter_reso = 0.35;
    e.filter_drive = 0.25;
    e.amp_env.release_ms = 2000.0;
    let geteilt = Geteilt::neu(&EigenGeraet::Sampler(Box::new(e)));
    if let Some(br) = &geteilt.sampler_bruecke {
        let len = 48_000;
        let mut sl = vec![0.0f32; len];
        let mut sr = vec![0.0f32; len];
        for i in 0..len {
            let t = i as f64 / SR;
            sl[i] = ((2.0 * std::f64::consts::PI * 220.0 * t).sin() * 0.5) as f32;
            sr[i] = ((2.0 * std::f64::consts::PI * 221.0 * t).sin() * 0.5) as f32;
        }
        br.setzen(Some(SamplerDaten {
            audio: Arc::new(SamplerAudio::neu(&sl, &sr, 48_000)),
            slices: Box::new([]),
            gedehnt: false,
        }));
    }
    let mut inst = Instanz::neu(geteilt, SR, BLOCK);
    let mut z0 = [0.0f32; BLOCK];
    let mut z1 = [0.0f32; BLOCK];
    inst.prozess(&mut z0, &mut z1, None);
    for i in 0..stimmen {
        let note = 36u8.saturating_add((i % 48) as u8);
        inst.midi([0x90, note, 110]);
    }
    inst
}

fn main() {
    println!("=== OSYNTH DSP-Mikrobenchmark (48 kHz, Block {}, {} Blöcke) ===", BLOCK, MESS_BLOECKE);
    let (sig_l, sig_r) = test_signal(SR as usize);

    let mut summe_aktiv = 0.0;

    // 1. Reverb (alle Hauptmodi)
    for (label, modus, aera) in [
        ("Reverb · Konzertsaal (80s)", ReverbModus::Konzertsaal, ReverbAera::Era1980s),
        ("Reverb · Plattenhall (70s)", ReverbModus::Plattenhall, ReverbAera::Era1970s),
        ("Reverb · Raum (Jetzt)", ReverbModus::Raum, ReverbAera::Jetzt),
        ("Reverb · Shimmer (Jetzt)", ReverbModus::Shimmer, ReverbAera::Jetzt),
    ] {
        let mut r = ReverbEinstellung::default();
        r.modus = modus;
        r.aera = aera;
        r.ducking = 0.35;
        let g = Geteilt::neu(&EigenGeraet::Reverb(Box::new(r)));
        summe_aktiv += messen_instanz(label, Instanz::neu(g, SR, BLOCK), &sig_l, &sig_r, false, true, MESS_BLOECKE).0;
    }

    // 2. Delay (Tape + VintageLoFi)
    for (label, ch) in [
        ("Delay · Tape", DelayCharakter::Tape),
        ("Delay · VintageLoFi", DelayCharakter::VintageLoFi),
    ] {
        let mut d = DelayEinstellung::default();
        d.charakter = ch;
        d.ducking = 0.3;
        let g = Geteilt::neu(&EigenGeraet::Delay(Box::new(d)));
        summe_aktiv += messen_instanz(label, Instanz::neu(g, SR, BLOCK), &sig_l, &sig_r, false, true, MESS_BLOECKE).0;
    }

    // 3. Modulations-FX
    {
        let mut c = ChorusEinstellung::default();
        c.modus = ChorusModus::Ensemble;
        let g = Geteilt::neu(&EigenGeraet::Chorus(Box::new(c)));
        summe_aktiv += messen_instanz("Chorus · Ensemble", Instanz::neu(g, SR, BLOCK), &sig_l, &sig_r, false, true, MESS_BLOECKE).0;
    }
    {
        let mut f = FlangerEinstellung::default();
        f.modus = FlangerModus::Tape;
        let g = Geteilt::neu(&EigenGeraet::Flanger(Box::new(f)));
        summe_aktiv += messen_instanz("Flanger · Tape", Instanz::neu(g, SR, BLOCK), &sig_l, &sig_r, false, true, MESS_BLOECKE).0;
    }
    for (label, m) in [
        ("Phaser · 12-Stufen", PhaserModus::Stufen12),
        ("Phaser · BarberpoleAuf", PhaserModus::BarberpoleAuf),
    ] {
        let mut p = PhaserEinstellung::default();
        p.modus = m;
        let g = Geteilt::neu(&EigenGeraet::Phaser(Box::new(p)));
        summe_aktiv += messen_instanz(label, Instanz::neu(g, SR, BLOCK), &sig_l, &sig_r, false, true, MESS_BLOECKE).0;
    }

    // 4. Kanal-EQ (8B Dyn, 8B Dyn+Warm, 8B Linear, 8B Spektral)
    for (label, eq, bl) in [
        ("Kanal-EQ · 8B Dyn (ZeroLat)", eq_8band_dyn(EqPhasenmodus::OhneLatenz, false, EqCharakter::Sauber), MESS_BLOECKE),
        ("Kanal-EQ · 8B Dyn + Warm", eq_8band_dyn(EqPhasenmodus::OhneLatenz, false, EqCharakter::Warm), MESS_BLOECKE),
        ("Kanal-EQ · 8B Linear Phase", eq_8band_dyn(EqPhasenmodus::Linear, false, EqCharakter::Sauber), MESS_BLOECKE / 2),
        ("Kanal-EQ · 8B Spektral", eq_8band_dyn(EqPhasenmodus::OhneLatenz, true, EqCharakter::Sauber), MESS_BLOECKE / 2),
    ] {
        let g = Geteilt::neu(&eq);
        summe_aktiv += messen_instanz(label, Instanz::neu(g, SR, BLOCK), &sig_l, &sig_r, false, true, bl).0;
    }

    // 5. Multiband (6B Dyn 1x, 6B Dyn 4x, 6B Linear 1x)
    for (label, mb, bl) in [
        ("Multiband · 6B Dyn 1x", mb_6band(MbModus::Dynamisch, MbUeberabtastung::Aus), MESS_BLOECKE),
        ("Multiband · 6B Dyn 4x", mb_6band(MbModus::Dynamisch, MbUeberabtastung::X4), MESS_BLOECKE / 2),
        ("Multiband · 6B Linear 1x", mb_6band(MbModus::Linear, MbUeberabtastung::Aus), MESS_BLOECKE / 2),
    ] {
        let g = Geteilt::neu(&mb);
        summe_aktiv += messen_instanz(label, Instanz::neu(g, SR, BLOCK), &sig_l, &sig_r, false, true, bl).0;
    }

    // 6. Limiter (4x + 8x)
    for (label, os, bl) in [
        ("Limiter · 4x OS + TruePeak", LimiterUeberabtastung::X4, MESS_BLOECKE),
        ("Limiter · 8x OS + TruePeak", LimiterUeberabtastung::X8, MESS_BLOECKE / 2),
    ] {
        let mut lim = LimiterEinstellung::default();
        lim.verstaerkung_db = 6.0;
        lim.ueberabtastung = os;
        lim.true_peak = true;
        let g = Geteilt::neu(&EigenGeraet::Limiter(lim));
        summe_aktiv += messen_instanz(label, Instanz::neu(g, SR, BLOCK), &sig_l, &sig_r, false, true, bl).0;
    }

    // 7. Kompressor (4x OS intern), Clipper (8x OS), Transient, AufAb, LfoTool, Werkzeug
    {
        let mut k = KompEinstellung::default();
        k.typ = KompTyp::StudioFet;
        k.schwelle_db = -18.0;
        let g = Geteilt::neu(&EigenGeraet::Kompressor(k));
        summe_aktiv += messen_instanz("Kompressor · FET (4x OS)", Instanz::neu(g, SR, BLOCK), &sig_l, &sig_r, true, true, MESS_BLOECKE).0;
    }
    {
        let mut c = ClipEinstellung::default();
        c.eingang_db = 4.0;
        c.ueberabtastung = ClipUeberabtastung::X8;
        let g = Geteilt::neu(&EigenGeraet::Clipper(c));
        summe_aktiv += messen_instanz("Clipper · 8x OS", Instanz::neu(g, SR, BLOCK), &sig_l, &sig_r, false, true, MESS_BLOECKE).0;
    }
    {
        let mut t = TransientEinstellung::default();
        t.attack = 4.0;
        t.sustain = -3.0;
        let g = Geteilt::neu(&EigenGeraet::Transient(t));
        summe_aktiv += messen_instanz("Transient-Shaper", Instanz::neu(g, SR, BLOCK), &sig_l, &sig_r, false, true, MESS_BLOECKE).0;
    }
    {
        let mut a = AufAbEinstellung::default();
        a.tiefe = 0.6;
        let g = Geteilt::neu(&EigenGeraet::AufAb(a));
        summe_aktiv += messen_instanz("AufAb · 3-Band", Instanz::neu(g, SR, BLOCK), &sig_l, &sig_r, false, true, MESS_BLOECKE).0;
    }
    {
        let mut lfo = LfoEinstellung::default();
        lfo.filter_typ = LfoFilterTyp::Tiefpass;
        lfo.filter_mod = 0.7;
        lfo.pan_tiefe = 0.5;
        let g = Geteilt::neu(&EigenGeraet::LfoTool(Box::new(lfo)));
        summe_aktiv += messen_instanz("L-Faux · Kurve+Filter+Pan", Instanz::neu(g, SR, BLOCK), &sig_l, &sig_r, false, true, MESS_BLOECKE).0;
    }
    {
        let g = Geteilt::neu(&EigenGeraet::Werkzeug(WerkzeugEinstellung::default()));
        summe_aktiv += messen_instanz("Kanal-Werkzeug", Instanz::neu(g, SR, BLOCK), &sig_l, &sig_r, false, false, MESS_BLOECKE).0;
    }

    // 8. Sampler (32 Stimmen + 0 Stimmen Leerlauf)
    {
        let inst = sampler_instanz(32);
        summe_aktiv += messen_instanz("Sampler · 32 Stimmen + Filter", inst, &sig_l, &sig_r, false, false, MESS_BLOECKE / 4).0;
    }
    {
        let inst = sampler_instanz(0);
        messen_instanz("Sampler · 0 Stimmen (Leerlauf)", inst, &sig_l, &sig_r, false, false, MESS_BLOECKE);
    }

    // 9. Analyse (Audio-Thread + UI SpektrumRechner 16384-pt FFT)
    {
        let g = Geteilt::neu(&EigenGeraet::Analyse(Box::new(AnalyseEinstellung::default())));
        let inst = Instanz::neu(g.clone(), SR, BLOCK);
        summe_aktiv += messen_instanz("Analyse · Audio-Thread", inst, &sig_l, &sig_r, false, true, MESS_BLOECKE).0;

        // UI-Thread SpektrumRechner 16384 FFT benchmark
        let ab = &g.anzeige.analyse.abgriff;
        for b in 0..80 {
            let off = (b * BLOCK) % (sig_l.len() - BLOCK);
            ab.schreiben(&sig_l[off..off + BLOCK], &sig_r[off..off + BLOCK]);
        }
        let mut rechner = SpektrumRechner::neu(16_384);
        let t0 = Instant::now();
        let n_ui = 60usize;
        for i in 0..n_ui {
            let off = (i * BLOCK) % (sig_l.len() - BLOCK);
            ab.schreiben(&sig_l[off..off + BLOCK], &sig_r[off..off + BLOCK]);
            black_box(rechner.aktualisieren(ab, SR as f32, 1.0 / 60.0, 16_384, 15.0, false, true));
        }
        let ms_frame = t0.elapsed().as_secs_f64() * 1000.0 / n_ui as f64;
        println!(
            "{:<34} UI-Frame: {:6.3} ms/Frame (16384-FFT + 5 Spuren + Präfixe)",
            "Analyse · SpektrumRechner", ms_frame
        );
    }

    println!("--------------------------------------------------------------------------------");
    println!(
        "Summe aktiver Suite (1 Instanz je Fall): {:.1} ns/smp ({:.1} % eines 48-kHz-Kerns)",
        summe_aktiv,
        summe_aktiv / (1e9 / SR) * 100.0
    );
}
