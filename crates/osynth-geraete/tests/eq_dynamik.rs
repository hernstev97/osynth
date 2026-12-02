//! Dynamische Bänder des Kanal-EQ im Modus „Klassisch“ (Projekte vor OSY-59) am echten Gerät:
//! Kennlinie, Zeiten, Sidechain, Sauberkeit. Der Modus „Band“ steht in `eq_dynamik_band.rs`.
mod eq_hilfe;
use eq_hilfe::*;
use osynth_geraete::eq::{dynamik, soll};
use osynth_geraete::{Geteilt, Instanz, messung};
use osynth_modell::{DynModus, DynQuelle, EqBand, EqKanal, EqTyp};
use std::sync::Arc;

fn dyn_band(typ: EqTyp, f: f64, gain: f64, dynamik_db: f64, schwelle: f64, attack: f64, release: f64) -> EqBand {
    EqBand { dyn_modus: DynModus::Klassisch, dynamik_db, schwelle_db: schwelle, schwelle_auto: false, attack_ms: attack, release_ms: release, ..band(typ, f, gain, 1.0, 12) }
}

/// Sinus der Spitze `pegel_db` für `sekunden` durch das Gerät; liefert (Eingang, Ausgang links).
fn ton(inst: &mut Instanz, sinus: &mut messung::Sinus, pegel_db: f64, sekunden: f64, fs: f64, sc: Option<&mut messung::Sinus>) -> (Vec<f32>, Vec<f32>) {
    let n = (sekunden * fs) as usize;
    sinus.amplitude = 10f64.powf(pegel_db / 20.0);
    let mut ein = vec![0.0; n];
    sinus.fuellen(&mut ein);
    let (mut l, mut r) = (ein.clone(), ein.clone());
    let seite = sc.map(|s| {
        let mut x = vec![0.0; n];
        s.fuellen(&mut x);
        x
    });
    durchlauf(inst, &mut l, &mut r, seite.as_ref().map(|x| (&x[..], &x[..])), 64);
    (ein, l)
}

fn versatz(g: &Arc<Geteilt>, platz: usize) -> f64 {
    g.anzeige.band_dyn_db[platz].lesen() as f64
}

#[test]
fn statische_kennlinie_pegel_zu_versatz() {
    let fs = 48_000.0;
    for (dynamik_db, gain) in [(-6.0, 0.0), (9.0, 0.0), (-12.0, 4.0), (-24.0, 0.0)] {
        let b = dyn_band(EqTyp::Glocke, 1000.0, gain, dynamik_db, -30.0, 5.0, 50.0);
        let (g, mut inst) = instanz(&eq(&[b.clone()]), fs);
        let mut s = messung::Sinus::neu(1000.0, fs, 0.0);
        for pegel in [-60.0, -40.0, -33.0, -30.0, -27.0, -24.0, -20.0, -15.0, -10.0, -3.0] {
            let (ein, aus) = ton(&mut inst, &mut s, pegel, 0.6, fs, None);
            let n = ein.len();
            let gemessen = messung::uebertragung(&ein[n / 2..], &aus[n / 2..], 1000.0, fs).db();
            let erwartet = dynamik::kennlinie_db(pegel, -30.0, dynamik_db);
            // der Gain des Bands bei seiner Frequenz ist Gain + Versatz
            assert!((gemessen - (gain + erwartet)).abs() < 0.1, "Dynamik {dynamik_db} dB bei {pegel} dBFS: {gemessen:.3} statt {:.3}", gain + erwartet);
            assert!((versatz(&g, 0) - erwartet).abs() < 0.1, "Anzeige bei {pegel}: {} statt {erwartet}", versatz(&g, 0));
        }
    }
    // statisches Band: Anzeige 0
    let (g, mut inst) = instanz(&eq(&[band(EqTyp::Glocke, 1000.0, 6.0, 1.0, 12)]), fs);
    ton(&mut inst, &mut messung::Sinus::neu(1000.0, fs, 0.5), -6.0, 0.2, fs, None);
    assert_eq!(versatz(&g, 0), 0.0);
}

/// Zeit in ms, bis der Versatz nach einem Pegelsprung `anteil` des Wegs zurückgelegt hat.
fn zeit_bis(g: &Arc<Geteilt>, inst: &mut Instanz, s: &mut messung::Sinus, pegel: f64, start: f64, ziel: f64, anteil: f64, fs: f64) -> f64 {
    s.amplitude = 10f64.powf(pegel / 20.0);
    let schwelle = start + (ziel - start) * anteil;
    for takt in 0..200_000 {
        let mut l = [0.0f32; 16];
        s.fuellen(&mut l);
        let mut r = l;
        inst.prozess(&mut l, &mut r, None);
        let v = versatz(g, 0);
        if (ziel > start && v >= schwelle) || (ziel < start && v <= schwelle) {
            return (takt + 1) as f64 * 16.0 / fs * 1000.0;
        }
    }
    f64::INFINITY
}

#[test]
fn attack_und_release_sind_zeitkonstanten() {
    let fs = 48_000.0;
    for (attack, release) in [(5.0, 50.0), (20.0, 150.0), (100.0, 400.0)] {
        let b = dyn_band(EqTyp::Glocke, 1000.0, 0.0, -12.0, -40.0, attack, release);
        let (g, mut inst) = instanz(&eq(&[b]), fs);
        let mut s = messung::Sinus::neu(1000.0, fs, 0.0);
        ton(&mut inst, &mut s, -80.0, 0.3, fs, None);
        // Sprung auf 0 dBFS: voller Versatz −12 dB; 63 % nach der Attack-Zeit (plus die
        // Pegelglättung von 1,5 ms)
        let t = zeit_bis(&g, &mut inst, &mut s, 0.0, 0.0, -12.0, 0.632, fs);
        assert!(t > 0.8 * attack && t < 1.25 * attack + 3.0, "Attack {attack} ms: gemessen {t:.1} ms");
        ton(&mut inst, &mut s, 0.0, 1.5, fs, None);
        assert!((versatz(&g, 0) + 12.0).abs() < 0.01);
        // zurück auf Stille: 63 % des Rückwegs nach der Release-Zeit
        let t = zeit_bis(&g, &mut inst, &mut s, -100.0, -12.0, 0.0, 0.632, fs);
        assert!(t > 0.8 * release && t < 1.25 * release + 6.0, "Release {release} ms: gemessen {t:.1} ms");
    }
}

#[test]
fn sidechain_steuert_das_band() {
    let fs = 48_000.0;
    let mut b = dyn_band(EqTyp::Glocke, 1000.0, 0.0, -9.0, -30.0, 5.0, 50.0);
    b.dyn_quelle = DynQuelle::Sidechain;
    let messen = |b: &EqBand, sc_freq: Option<f64>, sc_pegel: f64, eigen_pegel: f64| -> (f64, f64) {
        let (g, mut inst) = instanz(&eq(&[b.clone()]), fs);
        let mut s = messung::Sinus::neu(1000.0, fs, 0.0);
        let mut sc = sc_freq.map(|f| messung::Sinus::neu(f, fs, 10f64.powf(sc_pegel / 20.0)));
        let (ein, aus) = ton(&mut inst, &mut s, eigen_pegel, 0.8, fs, sc.as_mut());
        let n = ein.len();
        assert_eq!(g.anzeige.sidechain_da.load(std::sync::atomic::Ordering::Relaxed), sc_freq.is_some());
        (messung::uebertragung(&ein[n / 2..], &aus[n / 2..], 1000.0, fs).db(), versatz(&g, 0))
    };
    // leises eigenes Signal, laute Sidechain im Band: das Band senkt voll ab
    let (gain, v) = messen(&b, Some(1000.0), -6.0, -50.0);
    assert!((gain + 9.0).abs() < 0.1 && (v + 9.0).abs() < 0.1, "Sidechain im Band: {gain} {v}");
    // laute Sidechain weit außerhalb des Bands: nichts
    let (gain, v) = messen(&b, Some(60.0), -6.0, -50.0);
    assert!(gain.abs() < 0.1 && v.abs() < 0.1, "Sidechain außerhalb: {gain} {v}");
    // leise Sidechain, lautes eigenes Signal: nichts (das Band hört nur auf die Sidechain)
    let (gain, _) = messen(&b, Some(1000.0), -60.0, -6.0);
    assert!(gain.abs() < 0.1, "leise Sidechain: {gain}");
    // keine Sidechain angeschlossen: das Band hört auf das eigene Signal
    let (gain, _) = messen(&b, None, 0.0, -6.0);
    assert!((gain + 9.0).abs() < 0.1, "ohne Sidechain: {gain}");
    // Quelle „eigenes Signal“: eine laute Sidechain ändert nichts
    b.dyn_quelle = DynQuelle::Eigen;
    let (gain, _) = messen(&b, Some(1000.0), 0.0, -50.0);
    assert!(gain.abs() < 0.1, "Quelle eigen: {gain}");
}

#[test]
fn shelf_und_kanalwege_sind_dynamisch() {
    let fs = 48_000.0;
    // Höhen-Shelf: der Detektor hört die Höhen, nicht die Tiefen
    let b = dyn_band(EqTyp::HoehenRegal, 4000.0, 0.0, -6.0, -30.0, 5.0, 50.0);
    for (freq, erwartet) in [(10_000.0, -6.0), (200.0, 0.0)] {
        let (g, mut inst) = instanz(&eq(&[b.clone()]), fs);
        ton(&mut inst, &mut messung::Sinus::neu(freq, fs, 0.0), -6.0, 0.6, fs, None);
        assert!((versatz(&g, 0) - erwartet as f64).abs() < 0.15, "Höhen-Shelf bei {freq}: {}", versatz(&g, 0));
    }
    // und der Shelf-Gain folgt: bei 10 kHz liegt das volle Shelf an
    let (_g, mut inst) = instanz(&eq(&[b.clone()]), fs);
    let (ein, aus) = ton(&mut inst, &mut messung::Sinus::neu(10_000.0, fs, 0.0), -6.0, 0.8, fs, None);
    let n = ein.len();
    let gain = messung::uebertragung(&ein[n / 2..], &aus[n / 2..], 10_000.0, fs).db();
    assert!((gain - soll::band_db(&b, -6.0, 10_000.0)).abs() < 0.1, "{gain}");
    // Seite-Band: reine Mitte löst nichts aus
    let mut s = dyn_band(EqTyp::Glocke, 1000.0, 0.0, -6.0, -30.0, 5.0, 50.0);
    s.kanal = EqKanal::Seite;
    let (g, mut inst) = instanz(&eq(&[s]), fs);
    ton(&mut inst, &mut messung::Sinus::neu(1000.0, fs, 0.0), -6.0, 0.6, fs, None);
    assert!(versatz(&g, 0).abs() < 0.01, "Seite bei reiner Mitte: {}", versatz(&g, 0));
    // Arten ohne Dynamik bleiben statisch
    let k = dyn_band(EqTyp::Hochpass, 1000.0, 0.0, -6.0, -30.0, 5.0, 50.0);
    let (g, mut inst) = instanz(&eq(&[k]), fs);
    ton(&mut inst, &mut messung::Sinus::neu(1000.0, fs, 0.0), -6.0, 0.3, fs, None);
    assert_eq!(versatz(&g, 0), 0.0);
}

#[test]
fn regelung_ist_sauber_ohne_seitenbaender() {
    // Dauerton mitten in der Spanne (halber Versatz): Welligkeit des Pegels würde den Gain
    // modulieren und Seitenbänder machen. Gemessen als THD+N des Ausgangs.
    let fs = 48_000.0;
    for (freq, attack, release) in [(1000.0, 20.0, 150.0), (1000.0, 1.0, 20.0), (100.0, 20.0, 150.0), (5000.0, 5.0, 50.0)] {
        let b = dyn_band(EqTyp::Glocke, freq, 0.0, -12.0, -30.0, attack, release);
        let (_g, mut inst) = instanz(&eq(&[b]), fs);
        let mut s = messung::Sinus::neu(freq, fs, 0.0);
        ton(&mut inst, &mut s, -24.0, 1.5, fs, None);
        let (_, aus) = ton(&mut inst, &mut s, -24.0, 1.0, fs, None);
        let thd = messung::db(messung::thd_n(&aus, freq, fs));
        eprintln!("Dynamik eingeschwungen, {freq} Hz, Attack {attack} ms, Release {release} ms: THD+N {thd:.1} dB");
        assert!(thd < -80.0, "{freq} Hz, Attack {attack} ms: THD+N {thd:.1} dB");
    }
}

#[test]
fn auto_schwelle_bearbeitet_gleichmaessiges_material_zur_haelfte() {
    // ge-16 (Stevens Antwort vom 1.12.2026): Die automatische Schwelle liegt einige dB unter
    // dem Durchschnittspegel, damit das Band schon bei gleichmäßigem Material arbeitet:
    // spürbar, aber nicht voll. Vorher (Schwelle = Durchschnitt) blieb ein gleichmäßiger Ton
    // bei 6 % der Dynamik.
    let fs = 48_000.0;
    assert!((3.0..=9.0).contains(&dynamik::AUTO_SCHWELLE_ABSTAND_DB), "Abstand {} dB: außerhalb davon ist gleichmäßiges Material fast unbearbeitet oder fast voll bearbeitet", dynamik::AUTO_SCHWELLE_ABSTAND_DB);
    let dyn_db = -8.0;
    let mut b = dyn_band(EqTyp::Glocke, 1000.0, 0.0, dyn_db, 0.0, 20.0, 150.0);
    b.schwelle_auto = true;
    // 1. ausgehaltener Ton: 40 bis 60 % der Dynamik, an der Anzeige und am Ausgang gemessen
    let (g, mut inst) = instanz(&eq(&[b.clone()]), fs);
    let mut s = messung::Sinus::neu(1000.0, fs, 0.0);
    let (ein, aus) = ton(&mut inst, &mut s, -30.0, 4.0, fs, None);
    let anteil = versatz(&g, 0) / dyn_db;
    let n = ein.len();
    let gemessen = messung::uebertragung(&ein[n - 9600..], &aus[n - 9600..], 1000.0, fs).db();
    eprintln!("ausgehaltener Ton: {:.1} % der Dynamik, am Ausgang {gemessen:.2} dB", anteil * 100.0);
    assert!((0.40..=0.60).contains(&anteil), "ausgehaltener Ton: {:.1} % der Dynamik", anteil * 100.0);
    assert!((gemessen - versatz(&g, 0)).abs() < 0.1, "Ausgang {gemessen} dB, Anzeige {} dB", versatz(&g, 0));
    // die Anzeige ist der Wert der Kennlinie beim eingestellten Abstand (derselbe Wert in DSP
    // und Oberfläche)
    let erwartet = dynamik::kennlinie_db(0.0, -dynamik::AUTO_SCHWELLE_ABSTAND_DB, dyn_db);
    assert!((versatz(&g, 0) - erwartet).abs() < 0.1, "Versatz {} statt {erwartet}", versatz(&g, 0));
    // 2. deutlich lauter als der Durchschnitt: voll; deutlich leiser: fast nichts
    ton(&mut inst, &mut s, -20.0, 0.25, fs, None);
    assert!(versatz(&g, 0) / dyn_db > 0.9, "10 dB lauter: {:.1} %", versatz(&g, 0) / dyn_db * 100.0);
    let (g, mut inst) = instanz(&eq(&[b.clone()]), fs);
    ton(&mut inst, &mut s, -30.0, 4.0, fs, None);
    ton(&mut inst, &mut s, -40.0, 1.0, fs, None);
    assert!(versatz(&g, 0) / dyn_db < 0.1, "10 dB leiser: {:.1} %", versatz(&g, 0) / dyn_db * 100.0);
    // 3. rosa Rauschen (gleichmäßig, aber der Pegel im Band schwankt): im Mittel 35 bis 65 %,
    // weder dauernd unbearbeitet noch dauernd voll
    for (name, band) in [("Glocke 1 kHz", b.clone()), ("Glocke 100 Hz", EqBand { frequenz: 100.0, ..b.clone() }), ("Höhen-Shelf 4 kHz", EqBand { typ: EqTyp::HoehenRegal, frequenz: 4000.0, q: 0.71, ..b.clone() })] {
        let (g, mut inst) = instanz(&eq(&[band]), fs);
        let x = rosa(10 * fs as usize, 0.5, 77);
        let (mut l, mut r) = (x.clone(), x);
        let mut werte = Vec::new();
        for pos in (0..l.len()).step_by(64) {
            inst.prozess(&mut l[pos..pos + 64], &mut r[pos..pos + 64], None);
            if pos >= 4 * fs as usize {
                werte.push(versatz(&g, 0) / dyn_db);
            }
        }
        let mittel = werte.iter().sum::<f64>() / werte.len() as f64;
        let voll = werte.iter().filter(|v| **v > 0.9).count() as f64 / werte.len() as f64;
        let nichts = werte.iter().filter(|v| **v < 0.1).count() as f64 / werte.len() as f64;
        eprintln!("rosa Rauschen, {name}: im Mittel {:.1} % der Dynamik, {:.1} % der Zeit voll, {:.1} % der Zeit fast nichts", mittel * 100.0, voll * 100.0, nichts * 100.0);
        assert!((0.35..=0.65).contains(&mittel), "rosa Rauschen, {name}: im Mittel {:.1} % der Dynamik", mittel * 100.0);
        assert!(voll < 0.10 && nichts < 0.10, "rosa Rauschen, {name}: {:.1} % der Zeit voll, {:.1} % fast nichts", voll * 100.0, nichts * 100.0);
    }
}

#[test]
fn automatische_schwelle_gewoehnt_sich_an_einen_neuen_pegel() {
    let fs = 48_000.0;
    let mut b = dyn_band(EqTyp::Glocke, 1000.0, 0.0, -8.0, 0.0, 5.0, 50.0);
    b.schwelle_auto = true;
    let (g, mut inst) = instanz(&eq(&[b]), fs);
    let mut s = messung::Sinus::neu(1000.0, fs, 0.0);
    // gleichmäßiger Ton: die halbe Dynamik (Schwelle 6 dB unter dem Durchschnitt)
    ton(&mut inst, &mut s, -30.0, 3.0, fs, None);
    assert!((versatz(&g, 0) + 4.0).abs() < 0.5, "gleichmäßig: {}", versatz(&g, 0));
    // 15 dB lauter: das Band greift voll
    ton(&mut inst, &mut s, -15.0, 0.2, fs, None);
    assert!(versatz(&g, 0) < -7.5, "laut: {}", versatz(&g, 0));
    // bleibt es laut, gewöhnt sich die Schwelle daran: wieder die halbe Dynamik
    ton(&mut inst, &mut s, -15.0, 20.0, fs, None);
    assert!((versatz(&g, 0) + 4.0).abs() < 0.7, "nach 20 s: {}", versatz(&g, 0));
}
