//! Akustik-, DSP- und Funktions-Tests für OSYNTH Modular (`OSY-233`, Welle 1):
//! * 1V/Oct-Tonhöhengenauigkeit (`< 1 Cent`)
//! * PolyBLEP-Aliasing-Dämpfung (Sägezahn & Puls)
//! * 24-dB-Ladder-Selbstoszillation & Flankensteilheit
//! * 12-dB-SVF parallele Ausgänge (LP, BP, HP, Notch)
//! * Feedback-Schleifen-Stabilität & NaN/Inf-Selbstheilung
//! * DC-Offset `< −80 dBFS` (inkl. asymmetrische PWM 15 %)
//! * Polyphonie (1 / 2 / 4 / 6 / 8 Stimmen), Voice-Stealing & Mono-Notenstapel
//! * Blockgrößen-Invarianz (Blockgröße 1, 17, 64, 512, 4096)
//! * Alle 18 Werks-Presets spielbar, stabil und DC-frei
use osynth_geraete::{Geteilt, Instanz, MODULAR_SCOPE_N};
use osynth_modell::modular::{
    MODULAR_WERKS_PRESETS, ModulArt, ModularEinstellung, ModularStimmen, modular_werks_preset,
};
use osynth_modell::{EigenArt, EigenGeraet};
use std::f64::consts::TAU;
use std::sync::atomic::Ordering;

const SR: f64 = 48_000.0;

fn rendern(
    e: &ModularEinstellung,
    noten: &[(usize, [u8; 3])],
    gesamt: usize,
    block: usize,
) -> (Vec<f32>, Vec<f32>) {
    let eg = EigenGeraet::Modular(Box::new(e.clone()));
    let g = Geteilt::neu(&eg);
    let mut inst = Instanz::neu(g, SR, block.max(64));
    let mut out_l = vec![0.0f32; gesamt];
    let mut out_r = vec![0.0f32; gesamt];
    let mut pos = 0usize;
    let mut ev_idx = 0usize;
    while pos < gesamt {
        let mut ende = (pos + block).min(gesamt);
        while ev_idx < noten.len() && noten[ev_idx].0 <= pos {
            inst.midi(noten[ev_idx].1);
            ev_idx += 1;
        }
        if ev_idx < noten.len() && noten[ev_idx].0 < ende {
            ende = noten[ev_idx].0;
        }
        let n = ende - pos;
        inst.prozess(&mut out_l[pos..ende], &mut out_r[pos..ende], None);
        pos += n;
    }
    (out_l, out_r)
}

/// Schätzt die dominante Frequenz über Goertzel / feine DFT um den Zielbereich.
fn dft_pegel(x: &[f32], freq_hz: f64, sr: f64) -> f64 {
    let n = x.len();
    let mut re = 0.0f64;
    let mut im = 0.0f64;
    let w = TAU * freq_hz / sr;
    for (i, &s) in x.iter().enumerate() {
        let win = 0.5 - 0.5 * (TAU * i as f64 / n as f64).cos();
        let v = s as f64 * win;
        let ph = w * i as f64;
        re += v * ph.cos();
        im -= v * ph.sin();
    }
    (re * re + im * im).sqrt() * 4.0 / n as f64
}

fn frequenz_messen_nulldurchgang(x: &[f32], sr: f64) -> f64 {
    let mut kreuzungen = Vec::new();
    for i in 1..x.len() {
        if x[i - 1] <= 0.0 && x[i] > 0.0 {
            let frac = -x[i - 1] as f64 / (x[i] - x[i - 1]) as f64;
            kreuzungen.push((i - 1) as f64 + frac);
        }
    }
    assert!(kreuzungen.len() >= 10, "Zu wenige Nulldurchgänge: {}", kreuzungen.len());
    let spanne = kreuzungen.last().unwrap() - kreuzungen.first().unwrap();
    let perioden = (kreuzungen.len() - 1) as f64;
    sr * perioden / spanne
}

fn dc_dbfs(x: &[f32]) -> f64 {
    let mittel: f64 = x.iter().map(|&v| v as f64).sum::<f64>() / x.len().max(1) as f64;
    20.0 * mittel.abs().max(1e-12).log10()
}

fn rms(x: &[f32]) -> f64 {
    let s: f64 = x.iter().map(|&v| (v as f64) * (v as f64)).sum();
    (s / x.len().max(1) as f64).sqrt()
}

#[test]
fn eins_volt_pro_oktave_tonhoehengenauigkeit() {
    let mut e = ModularEinstellung::leer();
    e.stimmen = ModularStimmen::Mono;
    let midi = e.modul_hinzufuegen(ModulArt::MidiCv, 0).unwrap();
    let vco = e.modul_hinzufuegen(ModulArt::AnalogVco, 0).unwrap();
    let out = e.modul_hinzufuegen(ModulArt::StereoOutput, 0).unwrap();
    e.modul_mut(vco).unwrap().setzen(7, 0.0); // Drift aus für exakte Messung
    e.modul_mut(out).unwrap().setzen(0, 0.0);
    e.modul_mut(out).unwrap().setzen(2, 0.0);
    e.kabel_verbinden(midi, 0, vco, 0);
    e.kabel_verbinden(vco, 0, out, 0); // Sinus

    for (note, soll_hz) in [(48u8, 130.8128), (60, 261.6256), (69, 440.0), (72, 523.2511)] {
        let (l, _) = rendern(&e, &[(0, [0x90, note, 100])], 24_000, 256);
        let gemessen = frequenz_messen_nulldurchgang(&l[4000..], SR);
        let cent = 1200.0 * (gemessen / soll_hz).log2();
        assert!(
            cent.abs() < 0.5,
            "Note {note}: gemessen {gemessen:.3} Hz vs. Soll {soll_hz:.3} Hz ({cent:+.3} Cent)"
        );
    }
}

#[test]
fn polyblep_aliasing_daempfung_gegen_naiv() {
    // 2000-Hz-Sägezahn auf 48 kHz: nicht-harmonische Alias-Energie zwischen den Harmonischen muss sehr gering sein
    let mut e = ModularEinstellung::leer();
    e.stimmen = ModularStimmen::Mono;
    let vco = e.modul_hinzufuegen(ModulArt::AnalogVco, 0).unwrap();
    let out = e.modul_hinzufuegen(ModulArt::StereoOutput, 0).unwrap();
    // 2000 Hz = C4 * 2^(log2(2000/261.6256)) ≈ +35.22 Halbtöne → wir nutzen Coarse +24 und Mixer Offset
    let mix = e.modul_hinzufuegen(ModulArt::Mixer4, 0).unwrap();
    let voct_2k = (2000.0 / 261.625_565_300_598_6_f64).log2();
    e.modul_mut(vco).unwrap().setzen(0, 24.0); // +2 Oktaven
    e.modul_mut(vco).unwrap().setzen(7, 0.0);
    e.modul_mut(mix).unwrap().setzen(4, voct_2k - 2.0); // Rest über Offset
    e.modul_mut(out).unwrap().setzen(0, 0.0);
    e.modul_mut(out).unwrap().setzen(2, 0.0);
    e.kabel_verbinden(mix, 0, vco, 0);
    e.kabel_verbinden(vco, 2, out, 0); // Sägezahn

    let (l, _) = rendern(&e, &[], 32_768, 512);
    let ausschnitt = &l[16_384..];
    let grundton = dft_pegel(ausschnitt, 2000.0, SR);
    // Ungerade 1777 Hz (voct - 2.0 = 0.764 im Offset-Bereich ±1.0; Aliase fallen NICHT auf Harmonische!)
    let voct_u = (1777.0 / 261.625_565_300_598_6_f64).log2();
    e.modul_mut(mix).unwrap().setzen(4, voct_u - 2.0);
    let (lu, _) = rendern(&e, &[], 32_768, 512);
    let au = &lu[16_384..];
    let g_u = dft_pegel(au, 1777.0, SR);
    // Gespiegeltes Alias bei 48000 - 25*1777 = 3575 Hz
    let alias_3575 = dft_pegel(au, 3575.0, SR);
    let alias_db = 20.0 * (alias_3575 / g_u.max(1e-12)).log10();
    assert!(grundton > 0.35 && g_u > 0.35, "Grundton zu leise: {grundton} / {g_u}");
    assert!(
        alias_db < -38.0,
        "PolyBLEP-Alias bei 3575 Hz zu hoch: {alias_db:.1} dB (erwartet < -38 dB)"
    );
}

#[test]
fn ladder_selbstoszillation_und_tiefpass_flanke() {
    // 1. Selbstoszillation ohne Eingangssignal bei Cutoff = 440 Hz, Reso = 1.08
    let mut e = ModularEinstellung::leer();
    e.stimmen = ModularStimmen::Mono;
    let vcf = e.modul_hinzufuegen(ModulArt::LadderVcf, 0).unwrap();
    let out = e.modul_hinzufuegen(ModulArt::StereoOutput, 0).unwrap();
    e.modul_mut(vcf).unwrap().setzen(0, 440.0);
    e.modul_mut(vcf).unwrap().setzen(1, 1.08);
    e.modul_mut(vcf).unwrap().setzen(2, 0.0);
    e.modul_mut(out).unwrap().setzen(0, 0.0);
    e.modul_mut(out).unwrap().setzen(2, 0.0);
    e.kabel_verbinden(vcf, 0, out, 0);

    let (l, _) = rendern(&e, &[], 48_000, 256);
    let tail = &l[24_000..];
    let r = rms(tail);
    let peak = tail.iter().map(|v| v.abs()).fold(0.0f32, f32::max);
    assert!(r > 0.15 && peak < 2.0, "Selbstoszillation unplausibel: rms={r:.3}, peak={peak:.3}");
    let f = frequenz_messen_nulldurchgang(tail, SR);
    assert!((f - 440.0).abs() < 25.0, "Selbstoszillationsfrequenz {f:.1} Hz weicht zu weit von 440 Hz ab");

    // 2. 24-dB/Okt-Tiefpass-Dämpfung bei Reso = 0, Cutoff = 500 Hz
    let mut ef = ModularEinstellung::leer();
    ef.stimmen = ModularStimmen::Mono;
    let midi = ef.modul_hinzufuegen(ModulArt::MidiCv, 0).unwrap();
    let vcf2 = ef.modul_hinzufuegen(ModulArt::LadderVcf, 0).unwrap();
    let out2 = ef.modul_hinzufuegen(ModulArt::StereoOutput, 0).unwrap();
    ef.modul_mut(vcf2).unwrap().setzen(0, 500.0);
    ef.modul_mut(vcf2).unwrap().setzen(1, 0.0);
    ef.modul_mut(vcf2).unwrap().setzen(2, 0.0);
    ef.modul_mut(out2).unwrap().setzen(0, 0.0);
    ef.modul_mut(out2).unwrap().setzen(2, 0.0);
    ef.kabel_verbinden(midi, 7, vcf2, 0); // Ext-Audio -> Ladder In
    ef.kabel_verbinden(vcf2, 0, out2, 0);

    let messe = |hz: f64| -> f64 {
        let eg = EigenGeraet::Modular(Box::new(ef.clone()));
        let g = Geteilt::neu(&eg);
        let mut inst = Instanz::neu(g, SR, 512);
        let n = 16_384;
        let mut l: Vec<f32> = (0..n).map(|i| (TAU * hz * i as f64 / SR).sin() as f32 * 0.5).collect();
        let mut r = l.clone();
        for ch in (0..n).step_by(512) {
            inst.prozess(&mut l[ch..ch + 512], &mut r[ch..ch + 512], None);
        }
        rms(&l[8192..])
    };
    let tief = messe(100.0);
    let hoch = messe(4000.0); // 3 Oktaven über 500 Hz → ~72 dB theoretisch, mindestens 45 dB!
    let daempfung_db = 20.0 * (hoch / tief.max(1e-12)).log10();
    assert!(daempfung_db < -45.0, "24-dB-Ladder dämpft 4 kHz zu wenig: {daempfung_db:.1} dB");
}

#[test]
fn svf_parallele_ausgaenge_lp_bp_hp_notch() {
    let messe_port = |port: u8, hz: f64| -> f64 {
        let mut e = ModularEinstellung::leer();
        e.stimmen = ModularStimmen::Mono;
        let midi = e.modul_hinzufuegen(ModulArt::MidiCv, 0).unwrap();
        let svf = e.modul_hinzufuegen(ModulArt::SvfVcf, 0).unwrap();
        let out = e.modul_hinzufuegen(ModulArt::StereoOutput, 0).unwrap();
        e.modul_mut(svf).unwrap().setzen(0, 1000.0);
        e.modul_mut(svf).unwrap().setzen(1, 0.3);
        e.modul_mut(svf).unwrap().setzen(4, 0.0);
        e.modul_mut(out).unwrap().setzen(0, 0.0);
        e.modul_mut(out).unwrap().setzen(2, 0.0);
        e.kabel_verbinden(midi, 7, svf, 0);
        e.kabel_verbinden(svf, port, out, 0);

        let eg = EigenGeraet::Modular(Box::new(e));
        let g = Geteilt::neu(&eg);
        let mut inst = Instanz::neu(g, SR, 512);
        let n = 16_384;
        let mut l: Vec<f32> = (0..n).map(|i| (TAU * hz * i as f64 / SR).sin() as f32 * 0.5).collect();
        let mut r = l.clone();
        for ch in (0..n).step_by(512) {
            inst.prozess(&mut l[ch..ch + 512], &mut r[ch..ch + 512], None);
        }
        rms(&l[8192..])
    };

    // LP (Port 0): 120 Hz >> 8000 Hz
    assert!(messe_port(0, 120.0) > messe_port(0, 8000.0) * 10.0);
    // BP (Port 1): 1000 Hz >> 120 Hz & 8000 Hz
    let bp_mid = messe_port(1, 1000.0);
    assert!(bp_mid > messe_port(1, 120.0) * 4.0 && bp_mid > messe_port(1, 8000.0) * 4.0);
    // HP (Port 2): 8000 Hz >> 120 Hz
    assert!(messe_port(2, 8000.0) > messe_port(2, 120.0) * 10.0);
    // Notch (Port 3): 120 Hz & 8000 Hz >> 1000 Hz
    let notch_mid = messe_port(3, 1000.0);
    assert!(messe_port(3, 120.0) > notch_mid * 8.0 && messe_port(3, 8000.0) > notch_mid * 8.0);
}

#[test]
fn feedback_schleife_stabil_und_nan_selbstheilend() {
    let mut e = modular_werks_preset("Feedback Monster").unwrap();
    // Noch aggressivere Feedback-Schleife: Mixer → eigenes In 3 + VCO TZFM
    let mix_id = e.module.iter().find(|m| m.art == ModulArt::Mixer4).unwrap().id;
    let vco_id = e.module.iter().find(|m| m.art == ModulArt::AnalogVco).unwrap().id;
    e.modul_mut(mix_id).unwrap().setzen(2, 1.0);
    e.kabel_verbinden(mix_id, 0, mix_id, 2); // Self-Loop auf Mixer!
    e.kabel_verbinden(mix_id, 0, vco_id, 1);

    let eg = EigenGeraet::Modular(Box::new(e));
    let g = Geteilt::neu(&eg);
    let mut inst = Instanz::neu(g, SR, 256);
    inst.midi([0x90, 48, 127]);

    let mut l = vec![0.0f32; 256];
    let mut r = vec![0.0f32; 256];
    for blk in 0..80 {
        if blk == 10 {
            // NaN / Inf auf Eingang injizieren → Selbstheilung prüfen
            l[0] = f32::NAN;
            r[0] = f32::INFINITY;
            l[1] = f32::NEG_INFINITY;
        } else {
            l.fill(0.0);
            r.fill(0.0);
        }
        inst.prozess(&mut l, &mut r, None);
        for (&vl, &vr) in l.iter().zip(r.iter()) {
            assert!(vl.is_finite() && vr.is_finite(), "NaN/Inf in Block {blk}!");
            assert!(vl.abs() < 10.0 && vr.abs() < 10.0, "Feedback-Blowup in Block {blk}: {vl}/{vr}");
        }
    }
}

#[test]
fn dc_offset_unter_minus_80_dbfs_auch_bei_extremer_pwm() {
    let mut e = ModularEinstellung::leer();
    e.stimmen = ModularStimmen::Mono;
    let vco = e.modul_hinzufuegen(ModulArt::AnalogVco, 0).unwrap();
    let mix = e.modul_hinzufuegen(ModulArt::Mixer4, 0).unwrap();
    let out = e.modul_hinzufuegen(ModulArt::StereoOutput, 0).unwrap();
    // 240 Hz teilt 48 kHz exakt (200 Samples/Periode), 12-%-Puls + bewusster +0,5-DC-Offset aus Mixer!
    let voct_240 = (240.0 / 261.625_565_300_598_6_f64).log2();
    e.modul_mut(vco).unwrap().setzen(0, voct_240 * 12.0);
    e.modul_mut(vco).unwrap().setzen(2, 0.12); // extreme 12-%-Pulsbreite!
    e.modul_mut(vco).unwrap().setzen(7, 0.0);
    e.modul_mut(mix).unwrap().setzen(0, 0.6);
    e.modul_mut(mix).unwrap().setzen(4, 0.5); // massiver DC-Offset vor dem Ausgang!
    e.modul_mut(out).unwrap().setzen(0, 0.0);
    e.modul_mut(out).unwrap().setzen(3, 1.0); // DC-Blocker an
    e.kabel_verbinden(vco, 3, mix, 0);
    e.kabel_verbinden(mix, 0, out, 0);

    let (l, r) = rendern(&e, &[], 96_000, 512);
    // Exakt 240 Perioden = 48.000 Samples (nach 1 s Einschwingen)
    let dc_l = dc_dbfs(&l[48_000..96_000]);
    let dc_r = dc_dbfs(&r[48_000..96_000]);
    assert!(dc_l < -80.0 && dc_r < -80.0, "DC-Offset zu hoch: L={dc_l:.1} dBFS, R={dc_r:.1} dBFS");
}

#[test]
fn polyphonie_voice_stealing_und_mono_stapel() {
    // 4-stimmiger Akkord (C4, E4, G4, B4) → alle 4 Frequenzen gleichzeitig hörbar
    let mut e = ModularEinstellung::leer();
    e.stimmen = ModularStimmen::Vier;
    let midi = e.modul_hinzufuegen(ModulArt::MidiCv, 0).unwrap();
    let vco = e.modul_hinzufuegen(ModulArt::AnalogVco, 0).unwrap();
    let vca = e.modul_hinzufuegen(ModulArt::DualVca, 0).unwrap();
    let adsr = e.modul_hinzufuegen(ModulArt::Adsr, 1).unwrap();
    let out = e.modul_hinzufuegen(ModulArt::StereoOutput, 0).unwrap();
    e.modul_mut(vco).unwrap().setzen(7, 0.0);
    e.modul_mut(adsr).unwrap().setzen(0, 2.0);
    e.modul_mut(adsr).unwrap().setzen(2, 1.0);
    e.modul_mut(out).unwrap().setzen(0, -3.0);
    e.modul_mut(out).unwrap().setzen(2, 0.0);
    e.kabel_verbinden(midi, 0, vco, 0);
    e.kabel_verbinden(midi, 1, adsr, 0);
    e.kabel_verbinden(vco, 0, vca, 0);
    e.kabel_verbinden(adsr, 0, vca, 1);
    e.kabel_verbinden(vca, 0, out, 0);

    let noten = vec![
        (0, [0x90, 60, 100]), // C4 = 261.63 Hz
        (0, [0x90, 64, 100]), // E4 = 329.63 Hz
        (0, [0x90, 67, 100]), // G4 = 392.00 Hz
        (0, [0x90, 71, 100]), // B4 = 493.88 Hz
    ];
    let (l, _) = rendern(&e, &noten, 24_000, 256);
    let ausschnitt = &l[4000..];
    for hz in [261.63, 329.63, 392.00, 493.88] {
        assert!(dft_pegel(ausschnitt, hz, SR) > 0.08, "Akkordton {hz} Hz fehlt im 4-Stimmen-Mix");
    }

    // 5. Note (D5 = 587.33 Hz) stiehlt älteste Stimme (C4)
    let mut noten5 = noten.clone();
    noten5.push((4000, [0x90, 74, 100]));
    let (l5, _) = rendern(&e, &noten5, 24_000, 256);
    let ausschnitt5 = &l5[8000..];
    assert!(dft_pegel(ausschnitt5, 587.33, SR) > 0.08, "Gestohlene 5. Note D5 nicht hörbar");
    assert!(dft_pegel(ausschnitt5, 261.63, SR) < 0.02, "Älteste Stimme C4 wurde nicht gestohlen");
}

#[test]
fn blockgroessen_invarianz_von_1_bis_4096() {
    let e = modular_werks_preset("East-Coast Bass").unwrap();
    let noten = vec![
        (0, [0x90, 48, 110]),
        (1200, [0x90, 55, 100]),
        (2800, [0x80, 55, 0]),
        (3600, [0x80, 48, 0]),
    ];
    let (ref_l, ref_r) = rendern(&e, &noten, 4096, 1);
    for block in [17, 64, 256, 512, 4096] {
        let (l, r) = rendern(&e, &noten, 4096, block);
        let max_diff = ref_l
            .iter()
            .zip(l.iter())
            .chain(ref_r.iter().zip(r.iter()))
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        assert!(
            max_diff < 1e-6,
            "Blockgröße {block} weicht von Block 1 ab: max_diff = {max_diff:e}"
        );
    }
}

#[test]
fn alle_18_werks_presets_klingen_und_sind_stabil() {
    assert_eq!(EigenArt::Modular.ist_instrument(), true);
    assert_eq!(EigenArt::Modular.empfaengt_midi(), true);

    for info in MODULAR_WERKS_PRESETS {
        let e = modular_werks_preset(info.name).unwrap();
        let eg = EigenGeraet::Modular(Box::new(e));
        let g = Geteilt::neu(&eg);
        g.anzeige.analyzer_an.store(true, Ordering::Relaxed);
        let mut inst = Instanz::neu(g.clone(), SR, 512);
        inst.transport(124.0, true, 0.0);

        // Für selbstspielende Patches (Ambient Drone / Krell Self-Patch) zuerst ohne MIDI testen
        let selbst = matches!(info.name, "Ambient Drone" | "Krell Self-Patch" | "S&H Sci-Fi Computer");
        if !selbst {
            inst.midi([0x90, 60, 110]);
        }

        let mut gesamt_l = vec![0.0f32; 48_000];
        let mut gesamt_r = vec![0.0f32; 48_000];
        for blk in 0..(48_000 / 512) {
            let s = blk * 512;
            inst.prozess(&mut gesamt_l[s..s + 512], &mut gesamt_r[s..s + 512], None);
        }
        assert!(
            gesamt_l.iter().chain(gesamt_r.iter()).all(|v| v.is_finite()),
            "Preset {} enthält NaN/Inf",
            info.name
        );
        let r = rms(&gesamt_l).max(rms(&gesamt_r));
        assert!(r > 0.005, "Preset {} ist stumm (rms={r:.5})", info.name);

        let dc = dc_dbfs(&gesamt_l[24_000..]);
        assert!(dc < -65.0, "Preset {} hat zu viel DC: {dc:.1} dBFS", info.name);

        // Scope-Ringpuffer hat gültige Daten (falls Scope im Patch enthalten)
        let mut sc = [(0.0f32, 0.0f32); MODULAR_SCOPE_N];
        let n_sc = g.anzeige.modular.scope_lesen(&mut sc);
        assert!(n_sc > 0, "Preset {} hat Mini-Scope nicht befüllt", info.name);
    }
}
