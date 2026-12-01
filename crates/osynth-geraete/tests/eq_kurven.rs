//! Der Kanal-EQ trifft seine Soll-Kurven: gemessen am echten Gerät über `Instanz::prozess`
//! (Impulsantwort, daraus der Frequenzgang).
mod eq_hilfe;
use eq_hilfe::*;
use osynth_geraete::eq::soll;
use osynth_geraete::messung;
use osynth_modell::{EQ_FLANKEN, EigenGeraet, EqKanal, EqTyp};

/// Größte Abweichung in dB zwischen Messung und Soll bis `bis` Hz, wo das Soll über `boden` liegt.
fn abweichung(e: &osynth_modell::EqEinstellung, fs: f64, n: usize, bis: f64, boden: f64) -> (f64, f64) {
    let f = messung::frequenzen_log(20.0, bis.min(0.49 * fs), 240);
    let ist = frequenzgang(e, fs, n, &f);
    let mut max: f64 = 0.0;
    let mut wo = 0.0;
    for (f, h) in f.iter().zip(ist) {
        let s = soll::gesamt_db(e, *f) + e.ausgang_db;
        if s > boden {
            let d = (h.db() - s).abs();
            if d > max {
                max = d;
                wo = *f;
            }
        }
    }
    (max, wo)
}

#[test]
fn glocke_und_shelf_treffen_das_soll_auf_ein_zwanzigstel_db() {
    for fs in [44_100.0, 48_000.0, 96_000.0] {
        for f0 in [30.0, 1000.0, 10_000.0, 16_000.0, 20_000.0] {
            for (typ, gain, q, flanke) in [
                (EqTyp::Glocke, 6.0, 1.0, 12),
                (EqTyp::Glocke, -12.0, 4.0, 12),
                (EqTyp::Glocke, 12.0, 0.71, 12),
                (EqTyp::TiefenRegal, 6.0, 0.71, 12),
                (EqTyp::HoehenRegal, -9.0, 0.71, 12),
                (EqTyp::HoehenRegal, 6.0, 1.0, 24),
                (EqTyp::TiefenRegal, 4.0, 0.71, 6),
            ] {
                let b = band(typ, f0, gain, q, flanke);
                let (d, wo) = abweichung(&eq(&[b.clone()]), fs, laenge(&b, fs), 20_000.0, -200.0);
                assert!(d < 0.05, "{typ:?} {f0} Hz {gain} dB Q {q} {flanke} dB/Okt bei {fs}: {d:.4} dB bei {wo:.0} Hz");
            }
        }
    }
}

#[test]
fn paesse_kippe_bandpass_und_alle_flanken() {
    for fs in [44_100.0, 48_000.0, 96_000.0] {
        for f0 in [30.0, 1000.0, 10_000.0] {
            for flanke in EQ_FLANKEN {
                for typ in [EqTyp::Hochpass, EqTyp::Tiefpass, EqTyp::TiefenRegal, EqTyp::HoehenRegal] {
                    let b = band(typ, f0, 6.0, 0.71, flanke);
                    let (d, wo) = abweichung(&eq(&[b.clone()]), fs, laenge(&b, fs), 20_000.0, -80.0);
                    assert!(d < 0.15, "{typ:?} {f0} Hz {flanke} dB/Okt bei {fs}: {d:.4} dB bei {wo:.0} Hz");
                }
            }
            for (typ, gain, q) in [(EqTyp::Kippe, 6.0, 1.0), (EqTyp::Kippe, -3.0, 1.0), (EqTyp::Bandpass, 0.0, 2.0), (EqTyp::Hochpass, 0.0, 2.0), (EqTyp::Tiefpass, 0.0, 1.5)] {
                let b = band(typ, f0, gain, q, 24);
                let (d, wo) = abweichung(&eq(&[b.clone()]), fs, laenge(&b, fs), 20_000.0, -80.0);
                assert!(d < 0.1, "{typ:?} {f0} Hz bei {fs}: {d:.4} dB bei {wo:.0} Hz");
            }
        }
    }
}

#[test]
fn kerbe_loescht_ihre_frequenz() {
    let fs = 48_000.0;
    for f0 in [100.0, 1000.0, 12_000.0] {
        let e = eq(&[band(EqTyp::Kerbe, f0, 0.0, 4.0, 12)]);
        let h = frequenzgang(&e, fs, 1 << 17, &[f0, f0 * 0.5, f0 * 1.5]);
        assert!(h[0].db() < -90.0, "Kerbe bei {f0}: {}", h[0].db());
        for (h, f) in h[1..].iter().zip([f0 * 0.5, f0 * 1.5]) {
            assert!((h.db() - soll::gesamt_db(&e, f)).abs() < 0.02, "{f0}: bei {f} {} statt {}", h.db(), soll::gesamt_db(&e, f));
        }
    }
}

#[test]
fn viele_baender_skalierung_und_ausgang() {
    let fs = 48_000.0;
    let mut e = eq(&[
        band(EqTyp::Hochpass, 40.0, 0.0, 0.71, 24),
        band(EqTyp::TiefenRegal, 120.0, 3.0, 0.71, 12),
        band(EqTyp::Glocke, 250.0, -4.0, 1.4, 12),
        band(EqTyp::Glocke, 800.0, 2.5, 1.0, 12),
        band(EqTyp::Glocke, 2400.0, -3.0, 2.0, 12),
        band(EqTyp::Glocke, 5000.0, 4.0, 1.0, 12),
        band(EqTyp::HoehenRegal, 9000.0, 5.0, 0.71, 12),
        band(EqTyp::Tiefpass, 18_000.0, 0.0, 0.71, 12),
    ]);
    let (d, wo) = abweichung(&e, fs, 1 << 17, 20_000.0, -80.0);
    assert!(d < 0.05, "acht Bänder: {d:.4} dB bei {wo:.0} Hz");
    // Skalierung: die Gains aller Bänder mal Faktor (das Soll rechnet genauso)
    for s in [0.0, 0.5, 2.0] {
        e.skalierung = s;
        let (d, wo) = abweichung(&e, fs, 1 << 17, 20_000.0, -80.0);
        assert!(d < 0.05, "Skalierung {s}: {d:.4} dB bei {wo:.0} Hz");
    }
    // Ausgang verschiebt alles
    e.skalierung = 1.0;
    e.ausgang_db = -7.5;
    let (d, _) = abweichung(&e, fs, 1 << 17, 20_000.0, -80.0);
    assert!(d < 0.05, "Ausgang: {d}");
    // ein ausgeschaltetes Band wirkt nicht
    e.baender[5].an = false;
    let (d, _) = abweichung(&e, fs, 1 << 17, 20_000.0, -80.0);
    assert!(d < 0.05, "Band aus: {d}");
}

#[test]
fn kanal_links_rechts_mitte_seite() {
    let fs = 48_000.0;
    let n = 1 << 14;
    let f = [200.0, 1000.0, 3000.0];
    let b = band(EqTyp::Glocke, 1000.0, 9.0, 1.0, 12);
    let nur = |kanal: EqKanal| eq(&[osynth_modell::EqBand { kanal, ..b.clone() }]);
    let soll_db: Vec<f64> = f.iter().map(|f| soll::band_db(&b, 9.0, *f)).collect();
    let gang = |x: &[f32]| -> Vec<f64> { messung::frequenzgang(x, 0.5, &f, fs).iter().map(|h| h.db()).collect() };
    let nah = |a: &[f64], b: &[f64]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.01);
    let roh = messung::impuls(0.5, n);
    // Links: nur der linke Kanal bekommt das Band, der rechte bleibt bitgleich
    let (l, r) = impulsantwort(&nur(EqKanal::Links), fs, n, 0.5, 0.5);
    assert!(nah(&gang(&l), &soll_db), "{:?}", gang(&l));
    assert_eq!(r, roh);
    let (l, r) = impulsantwort(&nur(EqKanal::Rechts), fs, n, 0.5, 0.5);
    assert!(nah(&gang(&r), &soll_db));
    assert_eq!(l, roh);
    // Mitte: gleiches Signal auf beiden Kanälen ist reine Mitte
    let (l, r) = impulsantwort(&nur(EqKanal::Mitte), fs, n, 0.5, 0.5);
    assert!(nah(&gang(&l), &soll_db) && l == r);
    // … gegenphasig ist reine Seite: bleibt bitgleich
    let (l, r) = impulsantwort(&nur(EqKanal::Mitte), fs, n, 0.5, -0.5);
    assert_eq!(l, roh);
    assert_eq!(r, messung::impuls(-0.5, n));
    // Seite: umgekehrt
    let (l, r) = impulsantwort(&nur(EqKanal::Seite), fs, n, 0.5, -0.5);
    assert!(nah(&gang(&l), &soll_db));
    assert!(l.iter().zip(&r).all(|(a, b)| *a == -*b));
    let (l, r) = impulsantwort(&nur(EqKanal::Seite), fs, n, 0.5, 0.5);
    assert_eq!((l, r), (roh.clone(), roh.clone()));
    // nur links ein Impuls: Mitte und Seite je zur Hälfte. Das Mitte-Band hebt die Mitte an:
    // L = M·H + S, R = M·H − S mit M = S = 0,25
    let (l, r) = impulsantwort(&nur(EqKanal::Mitte), fs, n, 0.5, 0.0);
    let (hl, hr) = (messung::frequenzgang(&l, 0.5, &f, fs), messung::frequenzgang(&r, 0.5, &f, fs));
    for i in 0..f.len() {
        let h = soll::band_antwort(&b, 9.0, f[i]);
        assert!((hl[i].re - (0.5 * h.re + 0.5)).abs() < 1e-3 && (hr[i].re - (0.5 * h.re - 0.5)).abs() < 1e-3, "{}: {:?} {:?}", f[i], hl[i], hr[i]);
    }
}

#[test]
fn durchlass_ist_bitgleich() {
    let fs = 44_100.0;
    let roh_l = rauschen(20_000, 0.9, 1);
    let roh_r = rauschen(20_000, 0.9, 2);
    let pruefe = |e: &osynth_modell::EqEinstellung, was: &str| {
        let (_g, mut inst) = instanz(e, fs);
        let (mut l, mut r) = (roh_l.clone(), roh_r.clone());
        durchlauf(&mut inst, &mut l, &mut r, None, 256);
        assert!(l == roh_l && r == roh_r, "{was}: nicht bitgleich");
    };
    pruefe(&eq(&[]), "ohne Bänder");
    // Bänder mit 0 dB Gain wirken nicht, in jedem Kanalweg
    let mut null = eq(&[
        band(EqTyp::Glocke, 1000.0, 0.0, 1.0, 12),
        band(EqTyp::HoehenRegal, 8000.0, 0.0, 0.71, 24),
        band(EqTyp::TiefenRegal, 100.0, 0.0, 0.71, 12),
        band(EqTyp::Kippe, 600.0, 0.0, 1.0, 12),
        band(EqTyp::Glocke, 3000.0, 0.0, 2.0, 12),
        band(EqTyp::Glocke, 300.0, 0.0, 2.0, 12),
    ]);
    null.baender[4].kanal = EqKanal::Mitte;
    null.baender[5].kanal = EqKanal::Links;
    pruefe(&null, "Bänder mit 0 dB");
    // ausgeschaltete Bänder und Skalierung 0
    let mut aus = eq(&[band(EqTyp::Glocke, 1000.0, 9.0, 1.0, 12), band(EqTyp::Hochpass, 100.0, 0.0, 0.71, 48)]);
    aus.baender[0].an = false;
    aus.baender[1].an = false;
    pruefe(&aus, "Bänder aus");
    let mut skala = eq(&[band(EqTyp::Glocke, 1000.0, 9.0, 1.0, 12), band(EqTyp::HoehenRegal, 5000.0, -6.0, 0.71, 12)]);
    skala.skalierung = 0.0;
    pruefe(&skala, "Skalierung 0");
}

#[test]
fn latenz_ist_null() {
    let e = eq(&[band(EqTyp::Glocke, 1000.0, 6.0, 1.0, 12), band(EqTyp::Tiefpass, 12_000.0, 0.0, 0.71, 96)]);
    let (_g, inst) = instanz(&e, 48_000.0);
    assert_eq!(inst.latenz(), 0);
    assert_eq!(osynth_geraete::latenz(&EigenGeraet::KanalEq(e.clone()), 48_000.0), 0);
    // der Impuls kommt im selben Sample an (Glocke allein: erster Wert der Antwort ist der größte)
    let (l, _) = impulsantwort(&eq(&[band(EqTyp::Glocke, 1000.0, 6.0, 1.0, 12)]), 48_000.0, 256, 0.5, 0.5);
    let groesster = l.iter().enumerate().max_by(|a, b| a.1.abs().total_cmp(&b.1.abs())).unwrap().0;
    assert_eq!(groesster, 0);
}

#[test]
fn phase_ist_minimalphasig_wie_das_vorbild() {
    // Unterhalb eines Viertels der Abtastrate folgt auch die Phase dem analogen Vorbild.
    let fs = 48_000.0;
    for b in [band(EqTyp::Glocke, 1000.0, 9.0, 2.0, 12), band(EqTyp::HoehenRegal, 4000.0, 6.0, 0.71, 12), band(EqTyp::Hochpass, 80.0, 0.0, 0.71, 24)] {
        let e = eq(&[b.clone()]);
        let f = messung::frequenzen_log(30.0, 10_000.0, 60);
        let ist = frequenzgang(&e, fs, laenge(&b, fs), &f);
        for (f, h) in f.iter().zip(ist) {
            let s = soll::band_antwort(&b, b.gain_db, *f);
            if s.db() < -60.0 {
                continue;
            }
            let mut d = (h.phase() - s.phase()).to_degrees();
            d = (d + 180.0).rem_euclid(360.0) - 180.0;
            assert!(d.abs() < 2.0, "{:?} bei {f:.0} Hz: Phase {d:.2}° daneben", b.typ);
        }
    }
}
