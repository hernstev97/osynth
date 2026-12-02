//! Ausgang des Kanal-EQ (OSY-59): Auto Gain wie am Vorbild gemessen, Gain-Skalierung, Balance
//! (Links/Rechts und Mitte/Seite), Polarität. Am echten Gerät über `Instanz::prozess`.
mod eq_hilfe;
use eq_hilfe::*;
use osynth_geraete::eq::{auto_gain_db, soll};
use osynth_modell::{EigenGeraet, EqBalanceArt, EqBand, EqEinstellung, EqTyp};
use std::f64::consts::PI;

const Q0: f64 = std::f64::consts::FRAC_1_SQRT_2;

fn liste(json: &str, name: &str) -> Vec<f64> {
    let rest = &json[json.find(&format!("\"{name}\"")).unwrap()..];
    rest[rest.find('[').unwrap() + 1..rest.find(']').unwrap()].split(',').map(|z| z.trim().parse::<f64>().unwrap()).collect()
}

fn referenz(fall: &str) -> (Vec<f64>, Vec<f64>) {
    let pfad = format!("{}/../../docs/messungen/messplatz/q1-eq-filter-phase/referenz/{fall}/proq4/daten.json", env!("CARGO_MANIFEST_DIR"));
    let json = std::fs::read_to_string(&pfad).unwrap_or_else(|e| panic!("{pfad}: {e}"));
    (liste(&json, "frequenz_hz"), liste(&json, "betrag_db"))
}

/// Band mit den angezeigten Werten des Vorbilds.
fn b(typ: EqTyp, f: f64, gain: f64, q: f64, flanke: u32) -> EqBand {
    band(typ, f, gain, q * Q0, flanke)
}

#[test]
fn auto_gain_gleicht_aus_wie_das_vorbild() {
    use EqTyp::*;
    // (M) 25 Einstellungen am Vorbild mit Auto Gain gemessen. Der Versatz der gemessenen Kurve
    // gegen das Soll ohne Auto Gain ist der Ausgleich des Vorbilds.
    let faelle: Vec<(Vec<EqBand>, f64, &str)> = vec![
        (vec![b(Glocke, 1000.0, 12.0, 1.0, 12)], 1.0, "glocke_1000hz_+12db_q1_12dbokt_zl_autogain"),
        (vec![b(Glocke, 1000.0, 6.0, 1.0, 12)], 1.0, "glocke_1000hz_+6db_q1_12dbokt_zl_autogain"),
        (vec![b(Glocke, 1000.0, -12.0, 1.0, 12)], 1.0, "glocke_1000hz_-12db_q1_12dbokt_zl_autogain"),
        (vec![b(Glocke, 1000.0, 12.0, 4.0, 12)], 1.0, "glocke_1000hz_+12db_q4_12dbokt_zl_autogain"),
        (vec![b(Glocke, 1000.0, 12.0, 0.25, 12)], 1.0, "glocke_1000hz_+12db_q0p25_12dbokt_zl_autogain"),
        (vec![b(Glocke, 100.0, 12.0, 1.0, 12)], 1.0, "glocke_100hz_+12db_q1_12dbokt_zl_autogain"),
        (vec![b(Glocke, 10_000.0, 12.0, 1.0, 12)], 1.0, "glocke_10000hz_+12db_q1_12dbokt_zl_autogain"),
        (vec![b(Glocke, 30.0, 12.0, 1.0, 12)], 1.0, "glocke_30hz_+12db_q1_12dbokt_zl_autogain"),
        (vec![b(TiefenRegal, 100.0, 6.0, 1.0, 12)], 1.0, "tiefenshelf_100hz_+6db_q1_12dbokt_zl_autogain"),
        (vec![b(TiefenRegal, 1000.0, 6.0, 1.0, 12)], 1.0, "tiefenshelf_1000hz_+6db_q1_12dbokt_zl_autogain"),
        (vec![b(TiefenRegal, 1000.0, 12.0, 1.0, 12)], 1.0, "tiefenshelf_1000hz_+12db_q1_12dbokt_zl_autogain"),
        (vec![b(HoehenRegal, 8000.0, 6.0, 1.0, 12)], 1.0, "hoehenshelf_8000hz_+6db_q1_12dbokt_zl_autogain"),
        (vec![b(HoehenRegal, 1000.0, 6.0, 1.0, 12)], 1.0, "hoehenshelf_1000hz_+6db_q1_12dbokt_zl_autogain"),
        (vec![b(Hochpass, 100.0, 0.0, 1.0, 24)], 1.0, "hochpass_100hz_q1_24dbokt_zl_autogain"),
        (vec![b(Hochpass, 1000.0, 0.0, 1.0, 24)], 1.0, "hochpass_1000hz_q1_24dbokt_zl_autogain"),
        (vec![b(Tiefpass, 8000.0, 0.0, 1.0, 24)], 1.0, "tiefpass_8000hz_q1_24dbokt_zl_autogain"),
        (vec![b(Tiefpass, 1000.0, 0.0, 1.0, 24)], 1.0, "tiefpass_1000hz_q1_24dbokt_zl_autogain"),
        (vec![b(KippRegal, 1000.0, 6.0, 1.0, 12)], 1.0, "kippshelf_1000hz_+6db_q1_12dbokt_zl_autogain"),
        (vec![b(FlachKippe, 1000.0, 6.0, 1.0, 12)], 1.0, "flachkippe_1000hz_+6db_q1_12dbokt_zl_autogain"),
        (vec![b(Kerbe, 1000.0, 0.0, 1.0, 12)], 1.0, "kerbe_1000hz_q1_12dbokt_zl_autogain"),
        (vec![b(Bandpass, 1000.0, 0.0, 1.0, 12)], 1.0, "bandpass_1000hz_q1_12dbokt_zl_autogain"),
        (vec![b(Glocke, 200.0, 6.0, 1.0, 12), b(Glocke, 5000.0, 6.0, 1.0, 12)], 1.0, "glocke_200hz_+6db_q1_12dbokt+glocke_5000hz_+6db_q1_12dbokt_zl_autogain"),
        (vec![b(Glocke, 1000.0, 12.0, 1.0, 12), b(Glocke, 1000.0, -12.0, 1.0, 12)], 1.0, "glocke_1000hz_+12db_q1_12dbokt+glocke_1000hz_-12db_q1_12dbokt_zl_autogain"),
        // die Gain-Skalierung zählt mit: +12 dB bei 50 % wie +6 dB
        (vec![b(Glocke, 1000.0, 12.0, 1.0, 12)], 0.5, "glocke_1000hz_+12db_q1_12dbokt_zl_autogain_skala50"),
        (vec![], 1.0, "ohne_band_zl_autogain"),
    ];
    let (mut groesste, mut summe) = (0.0f64, 0.0);
    for (baender, skalierung, fall) in &faelle {
        let e = EqEinstellung { skalierung: *skalierung, auto_gain: true, ..eq(baender) };
        let (f, db) = referenz(fall);
        // Ausgleich des Vorbilds: Median von gemessen − Soll, wo das Soll über −40 dB liegt (bis 10 kHz,
        // darüber verbiegt „Zero Latency“ des Vorbilds die Kurve)
        let mut versatz: Vec<f64> = (0..f.len()).filter(|i| f[*i] >= 20.0 && f[*i] <= 10_000.0).filter_map(|i| Some(db[i] - soll::gesamt_db(&e, f[i])).filter(|_| soll::gesamt_db(&e, f[i]) > -40.0)).collect();
        versatz.sort_by(f64::total_cmp);
        let vorbild = versatz[versatz.len() / 2];
        let eigen = auto_gain_db(&e);
        groesste = groesste.max((eigen - vorbild).abs());
        summe += (eigen - vorbild).powi(2);
        assert!((eigen - vorbild).abs() < 0.2, "{fall}: Ausgleich {eigen:.3} dB, Vorbild {vorbild:.3} dB");
    }
    let rms = (summe / faelle.len() as f64).sqrt();
    eprintln!("Auto Gain gegen das Vorbild: größte Abweichung {groesste:.3} dB, RMS {rms:.3} dB über {} Fälle", faelle.len());
    assert!(rms < 0.1);
}

#[test]
fn das_geraet_wendet_auto_gain_an_und_gleitet() {
    let fs = 48_000.0;
    let mut e = EqEinstellung { auto_gain: true, ..eq(&[b(EqTyp::Glocke, 1000.0, 12.0, 1.0, 12), b(EqTyp::TiefenRegal, 200.0, 6.0, 1.0, 12)]) };
    let ausgleich = auto_gain_db(&e);
    assert!(ausgleich < -3.0 && ausgleich > -9.0, "{ausgleich}");
    // eingerastet: Kurve = Soll + Ausgleich
    let f = [50.0, 1000.0, 9000.0];
    let ist = frequenzgang(&e, fs, 1 << 15, &f);
    for (f, h) in f.iter().zip(&ist) {
        assert!((h.db() - soll::gesamt_db(&e, *f) - ausgleich).abs() < 0.02, "{f} Hz: {:.3}", h.db() - soll::gesamt_db(&e, *f));
    }
    // im Lauf: Gain ändern → der Ausgleich folgt, ohne Sprung; Auto Gain aus → gleitet auf 0 dB
    let (g, mut inst) = instanz(&e, fs);
    let n = 48_000;
    let ton = |i: usize| (0.2 * (2.0 * PI * 8000.0 * i as f64 / fs).sin()) as f32;
    let mut l: Vec<f32> = (0..n).map(ton).collect();
    let mut r = l.clone();
    for (start, tat) in [(0usize, 0), (12_000, 1), (24_000, 2), (36_000, 3)] {
        match tat {
            1 => e.baender[0].gain_db = -6.0,
            2 => e.auto_gain = false,
            3 => e.auto_gain = true,
            _ => {}
        }
        g.abgleichen(&EigenGeraet::KanalEq(e.clone()));
        durchlauf(&mut inst, &mut l[start..start + 12_000], &mut r[start..start + 12_000], None, 256);
        // nach 100 ms eingeschwungen: 8 kHz liegt neben den Bändern, der Pegel zeigt den Ausgleich
        // Amplitude aus dem Effektivwert (bei 8 kHz liegen nur sechs Samples auf einer Periode)
        let stueck = &l[start + 8000..start + 12_000];
        let spitze = (2.0 * stueck.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / stueck.len() as f64).sqrt();
        let soll_db = soll::gesamt_db(&e, 8000.0) + if e.auto_gain { auto_gain_db(&e) } else { 0.0 };
        assert!((20.0 * (spitze / 0.2).log10() - soll_db).abs() < 0.03, "Schritt {tat}: {:.3} statt {soll_db:.3} dB", 20.0 * (spitze / 0.2).log10());
    }
    // kein Sprung: 8 kHz mit höchstens rund 0,2 · 2 → Schritt je Sample höchstens ω·A
    let grenze = 2.0 * PI * 8000.0 / fs * 0.2 * 2.0 * 1.05;
    for i in 1..n {
        assert!(((l[i] - l[i - 1]).abs() as f64) < grenze, "Sprung bei {i}");
    }
}

#[test]
fn skalierung_wirkt_auf_alle_arten_mit_gain() {
    // (M) wie am Vorbild: 200 % von +6 dB ist dieselbe Kurve wie +12 dB, auch bei Kipp-Shelf und
    // flacher Kippe; Arten ohne Gain bleiben unberührt
    for typ in [EqTyp::Glocke, EqTyp::TiefenRegal, EqTyp::KippRegal, EqTyp::FlachKippe, EqTyp::Kippe] {
        let doppelt = EqEinstellung { skalierung: 2.0, ..eq(&[b(typ, 1000.0, 6.0, 1.0, 12)]) };
        let direkt = eq(&[b(typ, 1000.0, 12.0, 1.0, 12)]);
        for f in [30.0, 400.0, 1000.0, 2500.0, 15_000.0] {
            assert!((soll::gesamt_db(&doppelt, f) - soll::gesamt_db(&direkt, f)).abs() < 1e-9, "{typ:?} bei {f}");
        }
        let ist = frequenzgang(&doppelt, 48_000.0, 1 << 15, &[400.0, 2500.0]);
        assert!((ist[0].db() - soll::gesamt_db(&direkt, 400.0)).abs() < 0.02 && (ist[1].db() - soll::gesamt_db(&direkt, 2500.0)).abs() < 0.02, "{typ:?}");
    }
    let kerbe = EqEinstellung { skalierung: 0.0, ..eq(&[b(EqTyp::Hochpass, 1000.0, 0.0, 1.0, 24)]) };
    assert!(soll::gesamt_db(&kerbe, 500.0) < -20.0);
}

#[test]
fn balance_und_polaritaet() {
    let fs = 48_000.0;
    let pegel = |e: &EqEinstellung, links: f32, rechts: f32| {
        let (_g, mut inst) = instanz(e, fs);
        let (mut l, mut r) = (vec![links; 4096], vec![rechts; 4096]);
        durchlauf(&mut inst, &mut l, &mut r, None, 256);
        (l[4095] as f64, r[4095] as f64)
    };
    let nah = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6;
    // (M) Links/Rechts wie das Vorbild: halb nach links → rechts −6,02 dB, links voll
    let mut e = EqEinstellung { balance: -0.5, ..Default::default() };
    assert!(nah(pegel(&e, 0.5, 0.5), (0.5, 0.25)));
    e.balance = 1.0;
    assert!(nah(pegel(&e, 0.5, 0.5), (0.0, 0.5)));
    // Mitte/Seite: ganz zur Mitte → die Seite verschwindet (mono), ganz zur Seite → die Mitte
    e.balance_art = EqBalanceArt::MitteSeite;
    e.balance = -1.0;
    assert!(nah(pegel(&e, 0.6, 0.2), (0.4, 0.4)));
    e.balance = 1.0;
    assert!(nah(pegel(&e, 0.6, 0.2), (0.2, -0.2)));
    e.balance = 0.0;
    assert!(nah(pegel(&e, 0.6, 0.2), (0.6, 0.2)));
    // Polarität
    e.phase_drehen = true;
    assert!(nah(pegel(&e, 0.6, 0.2), (-0.6, -0.2)));
    // Umschalten im Lauf: gleitet durch 0, kein Sprung
    let mut e = EqEinstellung::default();
    let (g, mut inst) = instanz(&e, fs);
    let mut l = vec![0.5f32; 9600];
    let mut r = vec![0.5f32; 9600];
    durchlauf(&mut inst, &mut l[..2400], &mut r[..2400], None, 256);
    e.phase_drehen = true;
    e.balance = 0.4;
    e.balance_art = EqBalanceArt::MitteSeite;
    g.abgleichen(&EigenGeraet::KanalEq(e.clone()));
    durchlauf(&mut inst, &mut l[2400..], &mut r[2400..], None, 256);
    for i in 1..9600 {
        assert!((l[i] - l[i - 1]).abs() < 0.003 && (r[i] - r[i - 1]).abs() < 0.003, "Sprung bei {i}: {} → {}", l[i - 1], l[i]);
    }
    // Mitte 0,5 mit Faktor 0,6, Seite 0, gedreht
    assert!((l[9599] + 0.3).abs() < 1e-6 && (r[9599] + 0.3).abs() < 1e-6, "{} {}", l[9599], r[9599]);
}
