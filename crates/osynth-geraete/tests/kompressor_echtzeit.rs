//! Echtzeit-Nachweis für den Kompressor: `Instanz::prozess` reserviert keinen Speicher, für
//! alle acht Stile, mit Parameterfahrten, Schaltern, Stilwechseln, externer
//! Sidechain und Umgehen.
//!
//! `assert_no_alloc` ist hier ohne Zählmodus eingebunden: Eine Reservierung im geschützten
//! Bereich **bricht den Testlauf ab**. Läuft der Test durch, wurde nichts reserviert.
mod kompressor_hilfe;

use assert_no_alloc::assert_no_alloc;
use kompressor_hilfe::{SR, Zufall, musik};
use osynth_geraete::{Geteilt, Instanz};
use osynth_modell::*;
use std::sync::atomic::Ordering;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

#[test]
fn prozess_reserviert_nichts() {
    let x = musik(48_000, 0.0);
    let seite = musik(48_000, -6.0);
    let mut zufall = Zufall(11);
    let mut bloecke = 0usize;
    for typ in KompTyp::ALLE {
        let mut modell = EigenGeraet::Kompressor(KompEinstellung { typ, schwelle_db: -30.0, ratio: 4.0, ..Default::default() });
        let geteilt = Geteilt::neu(&modell);
        geteilt.anzeige.analyzer_an.store(true, Ordering::Relaxed);
        // außerhalb des Audio-Threads: anlegen (darf reservieren)
        let mut inst = Instanz::neu(geteilt.clone(), SR, 512);
        let mut l = vec![0.0f32; 512];
        let mut r = vec![0.0f32; 512];
        for b in 0..600usize {
            // Steuerung (außerhalb des Audio-Threads): Parameter fahren und schalten
            for id in 0..komp_param::ANZAHL {
                let bereich = komp_param::bereich(id).unwrap();
                if b % 7 == (id as usize) % 7 {
                    modell.setzen(id, bereich.wert(0.5 + 0.5 * zufall.naechster()));
                }
            }
            if b % 50 == 0 {
                modell.setzen(komp_param::TYP, ((b / 50) % KompTyp::ALLE.len()) as f64);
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
                    // Automation: normierte Werte zeitgenau
                    inst.parameter_normiert(komp_param::SCHWELLE, (b % 100) as f64 / 100.0);
                    inst.parameter_normiert(komp_param::MIX, (b % 13) as f64 / 13.0);
                }
                inst.prozess(&mut l[..n], &mut r[..n], sc);
                if b % 200 == 199 {
                    inst.zuruecksetzen();
                }
            });
            assert!(l[..n].iter().chain(r[..n].iter()).all(|v| v.is_finite()), "{typ:?}: Block {b} enthält ungültige Werte");
            bloecke += 1;
        }
    }
    assert_eq!(bloecke, KompTyp::ALLE.len() * 600);
}
