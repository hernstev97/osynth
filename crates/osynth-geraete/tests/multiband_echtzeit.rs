//! Echtzeit-Nachweis für die Multiband-Dynamik: `Instanz::prozess` reserviert keinen Speicher,
//! in allen drei Modi, mit und ohne Überabtastung, mit Parameterfahrten, An- und Abschalten und
//! Anlegen von Bändern, Automation, externer Sidechain, Umgehen und Blockgrößen von 1 bis 512.
//!
//! `assert_no_alloc` ist hier ohne Zählmodus eingebunden: Eine Reservierung im geschützten
//! Bereich **bricht den Testlauf ab**. Läuft der Test durch, wurde nichts reserviert.
use assert_no_alloc::assert_no_alloc;
use osynth_geraete::{Geteilt, Instanz};
use osynth_modell::multiband_param as mp;
use osynth_modell::*;
use std::sync::atomic::Ordering;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const SR: f64 = 48_000.0;

#[test]
fn prozess_reserviert_nichts() {
    let w = std::f64::consts::TAU / SR;
    let x: Vec<f32> = (0..48_000).map(|i| ((w * 110.0 * i as f64).sin() * 0.5 * (-((i % 9600) as f64) / 900.0).exp() + (w * 2400.0 * i as f64).sin() * 0.2) as f32).collect();
    let seite: Vec<f32> = x.iter().rev().map(|v| v * 0.7).collect();
    let mut z = 99u64;
    let mut zufall = move || {
        z = z.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((z >> 33) as f64) / (1u64 << 31) as f64
    };
    let mut bloecke = 0usize;
    for modus in MbModus::ALLE {
        for os in MbUeberabtastung::ALLE {
            let mut modell = EigenArt::Multiband.standard();
            modell.setzen(mp::MODUS, modus as u8 as f64);
            modell.setzen(mp::UEBERABTASTUNG, os as u8 as f64);
            for (platz, von, bis) in [(0u8, 30.0, 200.0), (1, 200.0, 2000.0), (2, 4000.0, 12_000.0)] {
                modell.setzen(mp::band(platz, mp::VON), von);
                modell.setzen(mp::band(platz, mp::BIS), bis);
                modell.setzen(mp::band(platz, mp::BEREICH), -12.0);
                modell.setzen(mp::band(platz, mp::SCHWELLE), -30.0);
            }
            let geteilt = Geteilt::neu(&modell);
            geteilt.anzeige.analyzer_an.store(true, Ordering::Relaxed);
            // außerhalb des Audio-Threads: anlegen (darf reservieren)
            let mut inst = Instanz::neu(geteilt.clone(), SR, 512);
            let mut l = vec![0.0f32; 512];
            let mut r = vec![0.0f32; 512];
            let runden = if os == MbUeberabtastung::X4 { 250 } else { 500 };
            for b in 0..runden {
                // Steuerung (außerhalb des Audio-Threads): Regler fahren, Bänder schalten und anlegen
                let platz = (b % 5) as u8;
                for k in 0..mp::BELEGT {
                    if b % 9 == (k as usize) % 9 && (k != mp::BENUTZT || b % 45 == 0) {
                        let bereich = mp::bereich(mp::band(platz, k)).unwrap();
                        modell.setzen(mp::band(platz, k), bereich.wert(zufall()));
                    }
                }
                if b % 31 == 0 {
                    modell.setzen(mp::MIX, 2.0 * zufall());
                    modell.setzen(mp::EINGANG, -6.0 + 12.0 * zufall());
                }
                geteilt.abgleichen(&modell);
                geteilt.umgangen.store(b % 97 > 90, Ordering::Relaxed);
                let n = [512, 64, 1, 333][b % 4];
                let start = (b * 512) % (48_000 - 512);
                l[..n].copy_from_slice(&x[start..start + n]);
                r[..n].copy_from_slice(&x[start..start + n]);
                let sc = (b % 3 != 0).then(|| [&seite[start..start + n], &seite[start..start + n]]);
                // Audio-Thread
                assert_no_alloc(|| {
                    if b % 11 == 0 {
                        // Automation: normierte Werte zeitgenau (auch die Schalter, die ein
                        // laufendes Gerät nicht übernimmt)
                        inst.parameter_normiert(mp::band(1, mp::SCHWELLE), (b % 100) as f64 / 100.0);
                        inst.parameter_normiert(mp::band(1, mp::VON), (b % 37) as f64 / 37.0);
                        inst.parameter_normiert(mp::MODUS, (b % 3) as f64 / 2.0);
                        inst.parameter_normiert(mp::LOOKAHEAD_AN, (b % 2) as f64);
                    }
                    inst.prozess(&mut l[..n], &mut r[..n], sc);
                    if b % 200 == 199 {
                        inst.zuruecksetzen();
                    }
                });
                assert!(l[..n].iter().chain(r[..n].iter()).all(|v| v.is_finite()), "{modus:?} {os:?}: Block {b} enthält ungültige Werte");
                bloecke += 1;
            }
            // die Latenz steht für die Lebensdauer fest, was auch die Automation schaltet
            assert_eq!(inst.latenz(), osynth_geraete::multiband::latenz_aus(modus, os.faktor(), true, SR));
        }
    }
    assert_eq!(bloecke, 3 * (500 + 500 + 250));
}
