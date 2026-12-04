//! Strenger Echtzeit-Nachweis (`assert_no_alloc`) für:
//! * alle Bausteine in `zeit_kern`
//! * OSY-124 Raumhall: alle 5 Topologien + alle 30 Werks-Presets (inkl. Parameterfahrten, Freeze, Moduswechsel, Blockgröße 1…512)
//! * OSY-125 Echo: alle 5 Klang-Charaktere + alle 30 Werks-Presets (inkl. 115 % Feedback, Freeze, Zeitwechsel, Blockgröße 1…512)
use assert_no_alloc::assert_no_alloc;
use osynth_geraete::zeit_kern::*;
use osynth_geraete::{Geteilt, Instanz};
use osynth_modell::analyse::{ANALYSE_WERKS_PRESETS, AnalyseAbhoeren, AnalyseEinstellung, analyse_werks_preset};
use osynth_modell::chorus::{CHORUS_WERKS_PRESETS, ChorusCharakter, ChorusEinstellung, ChorusModus, chorus_werks_preset};
use osynth_modell::delay::{DELAY_WERKS_PRESETS, DelayCharakter, DelayEinstellung, delay_werks_preset};
use osynth_modell::flanger::{FLANGER_WERKS_PRESETS, FlangerEinstellung, FlangerModus, flanger_werks_preset};
use osynth_modell::phaser::{PHASER_WERKS_PRESETS, PhaserCharakter, PhaserEinstellung, PhaserModus, phaser_werks_preset};
use osynth_modell::reverb::{REVERB_WERKS_PRESETS, ReverbEinstellung, ReverbModus, reverb_werks_preset};
use osynth_modell::{EigenGeraet, param_bereich};
use std::f64::consts::TAU;
use std::sync::atomic::Ordering;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const SR: f64 = 48_000.0;

#[test]
fn zeit_kern_bausteine_reservieren_nichts() {
    let mut verz = Verzoegerung::neu(4096);
    let mut gleit = GleitVerzoegerung::neu(4096, SR, ZeitWechselModus::BandRepitch);
    let mut ap1 = Allpass1::neu(1024);
    let mut apb1 = AllpassBiquad1::neu(0.4);
    let mut apb2 = AllpassBiquad2::neu(1800.0, 1.2, SR);
    let mut disp = DispersionsKette::neu(SR, 16, 2100.0, 1.5);
    let mut diff = DiffusorKette4::neu(SR, [4.7, 7.1, 11.3, 15.9]);
    let mut lfo = MehrphasenLfo::neu(0.0);
    let mut damp = DaempfungsFilter::neu();
    let mut dc = DcBlocker::neu(SR);
    let mut svf = TptSvf::neu(1200.0, 1.2, SR);
    let mut duck = DuckingFolger::neu(SR);
    let mut tape = TapeStufe::neu(SR);
    let mut bbd = BbdStufe::neu(SR);
    let mut vdig = VintageDigitalStufe::neu(SR, VintageDigitalModus::Era1970s);
    let mut lim = FeedbackLimiter::neu(SR, 1.0);
    let mut hilb = HilbertFreqShifter::neu(SR);
    let mut ps = DualWindowPitchShifter::neu(SR);
    let mut ens = EnsembleLfo::neu(0.0);
    let mut bp = BarberpoleKette::neu(SR);
    let mut fet = FetStufe::neu(SR);
    let mut opto = OptoStufe::neu(SR);

    assert_no_alloc(|| {
        damp.konfigurieren(0.04, 2.5, 1.2, 320.0, 5000.0, false, SR);
        gleit.ziel_setzen(400.0);
        for i in 0..2048 {
            let x = (TAU * 440.0 * i as f64 / SR).sin() * 0.4;
            if i == 700 {
                vdig.modus_setzen(VintageDigitalModus::Era1980s);
            }
            if i == 1000 {
                gleit.modus_setzen(ZeitWechselModus::SanftCrossfade);
                gleit.ziel_setzen(900.0);
                vdig.modus_setzen(VintageDigitalModus::LoFi);
            }
            lfo.weiter(1.2, SR);
            ens.weiter(0.65, 6.0, SR);
            if i % 32 == 0 {
                bp.aktualisieren(i as f64 * 0.0005, 900.0, 1.5, 1.0);
            }
            let q = lfo.quadratur();
            let ev = ens.werte(0.24, 0.25);
            verz.schreiben(x);
            let a = verz.lesen_hermite(25.3 + q.0 * 2.0 + ev[0]) + verz.lesen_lagrange(41.7);
            gleit.schreiben(a);
            let b = gleit.lesen_und_weiter(q.1 * 3.0);
            let c = ap1.schritt_moduliert(b, 120.0 + q.0 * 4.0, 0.65);
            let d = bp.schritt(disp.schritt(apb2.schritt(apb1.schritt(c))));
            let e = diff.schritt(d, (0.65, 0.6), 1.0, q, 0.5);
            let f = svf.tiefpass(dc.schritt(damp.schritt(e)));
            let (tl, tr) = tape.schritt(f, -f, 0.6);
            let _ = tape.wow_flutter_ms(0.5);
            let (bl, br) = bbd.schritt(tl, tr);
            let (fl, fr) = fet.schritt(bl, br, 0.7);
            let (ol, or) = opto.schritt(fl, fr, 0.7);
            let (vl, vr) = vdig.schritt(ol, or);
            let (ll, lr) = lim.schritt(vl * 1.1, vr * 1.1);
            let (hl, hr) = hilb.schritt(ll, lr, 35.0, 0.2);
            let (pl, pr) = ps.schritt_zweiklang(hl, hr, 12.0, 7.0, 0.4);
            let dg = duck.schritt(x, x, 0.5);
            let mut h16 = [pl * dg; 16];
            hadamard_16(&mut h16);
            let mut h8 = [pr * dg; 8];
            hadamard_8(&mut h8);
            assert!(h16[0].is_finite() && h8[0].is_finite());
        }
    });
}

fn echtzeit_durchlauf(mut modelle: Vec<EigenGeraet>) {
    let w = TAU / SR;
    let x: Vec<f32> = (0..16_384)
        .map(|i| ((w * 220.0 * i as f64).sin() * 0.45 + (w * 1760.0 * i as f64).sin() * 0.2) as f32)
        .collect();
    let mut z = 12345u64;
    let mut zufall = move || {
        z = z.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((z >> 33) as f64) / (1u64 << 31) as f64
    };

    for modell in &mut modelle {
        let art = modell.art().unwrap();
        let geteilt = Geteilt::neu(modell);
        geteilt.anzeige.analyzer_an.store(true, Ordering::Relaxed);
        let mut inst = Instanz::neu(geteilt.clone(), SR, 512);
        let mut l = vec![0.0f32; 512];
        let mut r = vec![0.0f32; 512];
        let sc = vec![0.2f32; 512];
        for b in 0..28usize {
            let id = (b as u32) % art.param_anzahl();
            if let Some(bereich) = param_bereich(art, id) {
                modell.setzen(id, bereich.wert(zufall()));
            }
            geteilt.abgleichen(modell);
            geteilt.umgangen.store(b == 19, Ordering::Relaxed);
            let n = [512, 64, 1, 257][b % 4];
            let start = (b * 256) % (x.len() - 512);
            l[..n].copy_from_slice(&x[start..start + n]);
            r[..n].copy_from_slice(&x[start + 5..start + 5 + n]);
            assert_no_alloc(|| {
                inst.transport(120.0 + (b % 5) as f64 * 8.0, true, b as f64 * 0.25);
                if b % 6 == 0 {
                    inst.parameter_normiert(id, zufall());
                }
                let sidechain = if b % 3 == 0 { Some([&sc[..n], &sc[..n]]) } else { None };
                inst.prozess(&mut l[..n], &mut r[..n], sidechain);
                if b == 23 {
                    inst.zuruecksetzen();
                }
            });
            assert!(l[..n].iter().chain(&r[..n]).all(|v| v.is_finite()), "{art:?}: ungültiger Wert in Block {b}");
        }
    }
}

#[test]
fn reverb_alle_5_modi_und_alle_30_presets_reservieren_nichts() {
    let mut modelle: Vec<EigenGeraet> = ReverbModus::ALLE
        .iter()
        .map(|&m| EigenGeraet::Reverb(Box::new(ReverbEinstellung { modus: m, ..Default::default() })))
        .collect();
    for info in REVERB_WERKS_PRESETS {
        modelle.push(EigenGeraet::Reverb(Box::new(reverb_werks_preset(info.name).unwrap())));
    }
    echtzeit_durchlauf(modelle);
}

#[test]
fn delay_alle_5_charaktere_und_alle_30_presets_reservieren_nichts() {
    let mut modelle: Vec<EigenGeraet> = DelayCharakter::ALLE
        .iter()
        .map(|&c| EigenGeraet::Delay(Box::new(DelayEinstellung { charakter: c, ..Default::default() })))
        .collect();
    for info in DELAY_WERKS_PRESETS {
        modelle.push(EigenGeraet::Delay(Box::new(delay_werks_preset(info.name).unwrap())));
    }
    echtzeit_durchlauf(modelle);
}

#[test]
fn chorus_alle_modi_charaktere_und_alle_24_presets_reservieren_nichts() {
    let mut modelle: Vec<EigenGeraet> = Vec::new();
    for &modus in &ChorusModus::ALLE {
        for &charakter in &ChorusCharakter::ALLE {
            modelle.push(EigenGeraet::Chorus(Box::new(ChorusEinstellung { modus, charakter, ..Default::default() })));
        }
    }
    for info in CHORUS_WERKS_PRESETS {
        modelle.push(EigenGeraet::Chorus(Box::new(chorus_werks_preset(info.name).unwrap())));
    }
    echtzeit_durchlauf(modelle);
}

#[test]
fn flanger_alle_modi_und_alle_24_presets_reservieren_nichts() {
    let mut modelle: Vec<EigenGeraet> = FlangerModus::ALLE
        .iter()
        .map(|&modus| EigenGeraet::Flanger(Box::new(FlangerEinstellung { modus, ..Default::default() })))
        .collect();
    for info in FLANGER_WERKS_PRESETS {
        modelle.push(EigenGeraet::Flanger(Box::new(flanger_werks_preset(info.name).unwrap())));
    }
    echtzeit_durchlauf(modelle);
}

#[test]
fn phaser_alle_modi_charaktere_und_alle_24_presets_reservieren_nichts() {
    let mut modelle: Vec<EigenGeraet> = Vec::new();
    for &modus in &PhaserModus::ALLE {
        for &charakter in &PhaserCharakter::ALLE {
            modelle.push(EigenGeraet::Phaser(Box::new(PhaserEinstellung { modus, charakter, ..Default::default() })));
        }
    }
    for info in PHASER_WERKS_PRESETS {
        modelle.push(EigenGeraet::Phaser(Box::new(phaser_werks_preset(info.name).unwrap())));
    }
    echtzeit_durchlauf(modelle);
}

#[test]
fn analyse_alle_abhoer_modi_und_alle_16_presets_reservieren_nichts() {
    let mut modelle: Vec<EigenGeraet> = AnalyseAbhoeren::ALLE
        .iter()
        .map(|&abhoeren| EigenGeraet::Analyse(Box::new(AnalyseEinstellung { abhoeren, ..Default::default() })))
        .collect();
    for info in ANALYSE_WERKS_PRESETS {
        modelle.push(EigenGeraet::Analyse(Box::new(analyse_werks_preset(info.name).unwrap())));
    }
    echtzeit_durchlauf(modelle);
}
