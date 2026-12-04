//! Echtzeit-Nachweis für Clipper (OSY-108), Transient-Shaper (OSY-109) und Dreiband-Kompressor
//! (OSY-110): `Instanz::prozess` reserviert keinen Speicher, in allen Stufen der Überabtastung,
//! mit Parameterfahrten, Automation, Umgehen, Zurücksetzen und Blockgrößen von 1 bis 512.
//!
//! `assert_no_alloc` ist hier ohne Zählmodus eingebunden: Eine Reservierung im geschützten
//! Bereich **bricht den Testlauf ab**. Läuft der Test durch, wurde nichts reserviert.
use assert_no_alloc::assert_no_alloc;
use osynth_geraete::{Geteilt, Instanz};
use osynth_modell::*;
use std::sync::atomic::Ordering;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const SR: f64 = 48_000.0;

#[test]
fn prozess_reserviert_nichts() {
    let w = std::f64::consts::TAU / SR;
    let x: Vec<f32> = (0..48_000).map(|i| ((w * 110.0 * i as f64).sin() * 1.5 * (-((i % 9600) as f64) / 900.0).exp() + (w * 2400.0 * i as f64).sin() * 0.4) as f32).collect();
    let mut z = 4711u64;
    let mut zufall = move || {
        z = z.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((z >> 33) as f64) / (1u64 << 31) as f64
    };
    let mut modelle: Vec<EigenGeraet> = ClipUeberabtastung::ALLE.iter().map(|u| EigenGeraet::Clipper(ClipEinstellung { ueberabtastung: *u, ..Default::default() })).collect();
    modelle.push(EigenArt::Transient.standard());
    modelle.push(EigenArt::AufAb.standard());
    let mut bloecke = 0usize;
    for mut modell in modelle {
        let art = modell.art().unwrap();
        let geteilt = Geteilt::neu(&modell);
        geteilt.anzeige.analyzer_an.store(true, Ordering::Relaxed);
        // außerhalb des Audio-Threads: anlegen (darf reservieren)
        let mut inst = Instanz::neu(geteilt.clone(), SR, 512);
        let latenz = inst.latenz();
        let mut l = vec![0.0f32; 512];
        let mut r = vec![0.0f32; 512];
        for b in 0..300 {
            // Steuerung (außerhalb des Audio-Threads): Regler fahren, auch die Überabtastung
            let id = (b as u32) % art.param_anzahl();
            if let Some(bereich) = param_bereich(art, id) {
                modell.setzen(id, bereich.wert(zufall()));
            }
            geteilt.abgleichen(&modell);
            geteilt.umgangen.store(b % 97 > 90, Ordering::Relaxed);
            let n = [512, 64, 1, 333][b % 4];
            let start = (b * 512) % (48_000 - 512);
            l[..n].copy_from_slice(&x[start..start + n]);
            r[..n].copy_from_slice(&x[start + 7..start + 7 + n]);
            // Audio-Thread
            assert_no_alloc(|| {
                if b % 11 == 0 {
                    // Automation: normierte Werte zeitgenau, auch für den Schalter, den eine
                    // laufende Instanz nicht übernimmt
                    for id in 0..art.param_anzahl() {
                        inst.parameter_normiert(id, ((b + id as usize) % 10) as f64 / 9.0);
                    }
                }
                inst.prozess(&mut l[..n], &mut r[..n], None);
                if b % 100 == 99 {
                    inst.zuruecksetzen();
                }
            });
            assert!(l[..n].iter().chain(r[..n].iter()).all(|v| v.is_finite()), "{art:?}: Block {b} enthält ungültige Werte");
            bloecke += 1;
        }
        // die Latenz steht für die Lebensdauer fest, was auch Regler und Automation schalten
        assert_eq!(inst.latenz(), latenz, "{art:?}");
    }
    assert_eq!(bloecke, 8 * 300);
}
