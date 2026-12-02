//! Anzeige der Dynamik des Kanal-EQ und „Dynamik umgehen“ (OSY-59, Paket Q2): Pegel am Auslöser
//! und wirksame Schwelle je Band in allen drei Dynamik-Modi, Regelung je Frequenz der spektralen
//! Bänder, und das Umgehen der Dynamik ohne Knacken, ohne Speicher im Audio-Weg und ohne
//! Änderung der Latenz.
mod eq_hilfe;
use assert_no_alloc::assert_no_alloc;
use eq_hilfe::*;
use osynth_geraete::eq::anzeige::{KEIN_PEGEL_DB, SPEKTRAL_PUNKTE, SpektralKurve};
use osynth_modell::{DynModus, EQ_BAENDER, EigenGeraet, EqBand, EqEinstellung, EqTyp, eq_param};
use std::f64::consts::TAU;
use std::sync::atomic::Ordering;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const FS: f64 = 48_000.0;

fn ton(f: f64, spitze_db: f64, n: usize) -> Vec<f32> {
    let a = 10f64.powf(spitze_db / 20.0);
    (0..n).map(|i| (a * (TAU * f * i as f64 / FS).sin()) as f32).collect()
}

/// Dynamisches Band bei 1 kHz, −12 dB, Schwelle −40 dBFS von Hand.
fn dyn_band(modus: DynModus) -> EqBand {
    EqBand { dyn_modus: modus, dynamik_db: -12.0, schwelle_db: -40.0, schwelle_auto: false, spektral_neigung: false, ..band(EqTyp::Glocke, 1000.0, 0.0, 0.7071, 12) }
}

#[test]
fn pegel_am_ausloeser_und_schwelle_in_allen_modi() {
    for modus in DynModus::ALLE {
        // Band 0 dynamisch, Band 1 statisch
        let e = eq(&[dyn_band(modus), band(EqTyp::Glocke, 3000.0, 3.0, 1.0, 12)]);
        let (g, mut inst) = instanz(&e, FS);
        let az = &g.anzeige.eq;
        // ohne große Anzeige schreibt der Audio-Thread nichts
        let mut l = ton(1000.0, -20.0, 48_000);
        let mut r = l.clone();
        durchlauf(&mut inst, &mut l, &mut r, None, BLOCK);
        assert_eq!((az.ausloeser_db(0), az.schwelle_db(0)), (KEIN_PEGEL_DB, KEIN_PEGEL_DB), "{modus:?}: ohne Anzeige");
        g.anzeige.analyzer_an.store(true, Ordering::Relaxed);
        // Ton −20 dBFS in der Bandmitte: Der Auslöser liest −20 dBFS (spektral: um die
        // Ableseunschärfe eines Tons zwischen zwei Linien darunter)
        let mut l = ton(1000.0, -20.0, 48_000);
        let mut r = l.clone();
        durchlauf(&mut inst, &mut l, &mut r, None, BLOCK);
        let (pegel, schwelle) = (az.ausloeser_db(0), az.schwelle_db(0));
        assert!((pegel + 20.0).abs() < if modus == DynModus::Spektral { 2.0 } else { 0.3 }, "{modus:?}: Pegel {pegel}");
        assert_eq!(schwelle, -40.0, "{modus:?}: Schwelle von Hand");
        assert!(pegel > schwelle);
        // Spitze: der größte Wert seit dem letzten Lesen; danach leiser weiter
        let _ = az.ausloeser_spitze_holen(0);
        let mut l = ton(1000.0, -20.0, 4800);
        l.extend(ton(1000.0, -50.0, 48_000));
        let mut r = l.clone();
        durchlauf(&mut inst, &mut l, &mut r, None, BLOCK);
        let (jetzt, spitze) = (az.ausloeser_db(0), az.ausloeser_spitze_holen(0));
        assert!((spitze + 20.0).abs() < 2.0 && jetzt < -45.0, "{modus:?}: jetzt {jetzt}, Spitze {spitze}");
        assert!(az.ausloeser_spitze_holen(0) <= jetzt + 0.5, "{modus:?}: Spitze ist nach dem Lesen zurückgesetzt");
        // das statische Band und Plätze ohne Band zeigen nichts
        assert_eq!((az.ausloeser_db(1), az.schwelle_db(1), az.ausloeser_db(5)), (KEIN_PEGEL_DB, KEIN_PEGEL_DB, KEIN_PEGEL_DB), "{modus:?}");
        assert_eq!(az.ausloeser_db(200), KEIN_PEGEL_DB);
    }
    // automatische Schwelle: die wirksame Schwelle folgt dem Pegel (Modus Band: die volle
    // Dynamik unter einem gleichbleibenden Pegel)
    let mut b = dyn_band(DynModus::Band);
    b.schwelle_auto = true;
    let (g, mut inst) = instanz(&eq(&[b]), FS);
    g.anzeige.analyzer_an.store(true, Ordering::Relaxed);
    let mut l = ton(1000.0, -20.0, 96_000);
    let mut r = l.clone();
    durchlauf(&mut inst, &mut l, &mut r, None, BLOCK);
    let schwelle = g.anzeige.eq.schwelle_db(0);
    assert!((schwelle + 32.0).abs() < 0.3, "automatische Schwelle {schwelle}");
    // andere Geräte haben keine EQ-Anzeige
    let andere = osynth_geraete::Geteilt::neu(&osynth_modell::EigenArt::Limiter.standard());
    assert_eq!(andere.anzeige.eq.ausloeser_db(0), KEIN_PEGEL_DB);
    assert!(andere.anzeige.eq.spektral(0).is_none());
}

#[test]
fn regelung_je_frequenz_eines_spektralen_bands() {
    let e = eq(&[dyn_band(DynModus::Spektral), dyn_band(DynModus::Band)]);
    let (g, mut inst) = instanz(&e, FS);
    g.anzeige.analyzer_an.store(true, Ordering::Relaxed);
    let kurve = g.anzeige.eq.spektral(0).unwrap();
    assert_eq!(kurve.bereich_hz().0, 0.0, "vor dem ersten Spektrum leer");
    // lauter Ton bei 1 kHz (30 dB über der Schwelle): rund um 1 kHz −12 dB, weit weg 0
    let mut l = ton(1000.0, -10.0, 96_000);
    let mut r = l.clone();
    durchlauf(&mut inst, &mut l, &mut r, None, BLOCK);
    let (von, bis) = kurve.bereich_hz();
    assert!(von > 100.0 && von < 600.0 && bis > 1800.0 && bis < 12_000.0, "Bereich {von} … {bis} Hz");
    let stand = kurve.stand.load(Ordering::Relaxed);
    assert!(stand > 10);
    let punkte: Vec<(f32, f32)> = (0..SPEKTRAL_PUNKTE).map(|i| (SpektralKurve::frequenz(von, bis, i), kurve.db[i].lesen())).collect();
    assert!((punkte[0].0 - von).abs() < 1e-3 && (punkte[SPEKTRAL_PUNKTE - 1].0 / bis - 1.0).abs() < 1e-5);
    assert!(punkte.windows(2).all(|p| p[1].0 > p[0].0), "Frequenzen steigen");
    let bei = |f: f32| punkte.iter().min_by(|a, b| (a.0 - f).abs().total_cmp(&(b.0 - f).abs())).unwrap().1;
    assert!((bei(1000.0) + 12.0).abs() < 0.5, "bei 1 kHz {} dB", bei(1000.0));
    assert!(bei(1040.0) < -8.0 && bei(960.0) < -8.0, "neben dem Ton wird mitgeregelt: {} / {}", bei(960.0), bei(1040.0));
    assert!(bei(700.0) == 0.0 && bei(1500.0) == 0.0, "weit weg regelt nichts: {} / {}", bei(700.0), bei(1500.0));
    assert!(punkte.iter().all(|p| p.1 <= 0.0 && p.1 >= -12.01), "Absenkung: negativ, höchstens die Dynamik");
    // dasselbe wie der Versatz in `band_dyn_db` (größte Regelung im Band)
    let groesste = punkte.iter().map(|p| p.1).fold(0.0f32, f32::min);
    assert!((groesste - g.anzeige.band_dyn_db[0].lesen()).abs() < 0.3);
    // Anhebung: positives Vorzeichen
    let mut b = dyn_band(DynModus::Spektral);
    b.dynamik_db = 6.0;
    let (g2, mut inst2) = instanz(&eq(&[b]), FS);
    g2.anzeige.analyzer_an.store(true, Ordering::Relaxed);
    let mut l = ton(1000.0, -10.0, 96_000);
    let mut r = l.clone();
    durchlauf(&mut inst2, &mut l, &mut r, None, BLOCK);
    let k2 = g2.anzeige.eq.spektral(0).unwrap();
    let groesste = (0..SPEKTRAL_PUNKTE).map(|i| k2.db[i].lesen()).fold(0.0f32, f32::max);
    assert!((groesste - 6.0).abs() < 0.3, "Anhebung {groesste}");
    // das Band im Modus „Band“ hat keine Kurve
    assert_eq!(g.anzeige.eq.spektral(1).unwrap().bereich_hz(), (0.0, 0.0));
    // Stille: Die Regelung läuft aus, die Kurve geht auf 0
    let mut l = vec![0.0f32; 96_000];
    let mut r = l.clone();
    durchlauf(&mut inst, &mut l, &mut r, None, BLOCK);
    assert!((0..SPEKTRAL_PUNKTE).all(|i| kurve.db[i].lesen().abs() < 0.05));
    assert!(kurve.stand.load(Ordering::Relaxed) > stand);
}

/// Gain des Tons bei 1 kHz in dB in der letzten halben Sekunde.
fn gain(l: &[f32], spitze_db: f64) -> f64 {
    let n = 24_000;
    let ab = l.len() - n;
    let (mut s, mut c) = (0.0, 0.0);
    for i in 0..n {
        let w = TAU * 1000.0 * (ab + i) as f64 / FS;
        s += l[ab + i] as f64 * w.sin();
        c += l[ab + i] as f64 * w.cos();
    }
    20.0 * (2.0 * (s * s + c * c).sqrt() / n as f64).log10() - spitze_db
}

#[test]
fn dynamik_umgehen_laesst_das_band_statisch_und_knackt_nicht() {
    for modus in DynModus::ALLE {
        // Band mit +3 dB Gain und −12 dB Dynamik; Ton 20 dB über der Schwelle
        let mut b = dyn_band(modus);
        b.gain_db = 3.0;
        let mut e = eq(&[b]);
        let (g, mut inst) = instanz(&e, FS);
        g.anzeige.analyzer_an.store(true, Ordering::Relaxed);
        let latenz = inst.latenz();
        let n = 96_000;
        let schritt = |inst: &mut osynth_geraete::Instanz| {
            let mut l = ton(1000.0, -20.0, n);
            let mut r = l.clone();
            durchlauf(inst, &mut l, &mut r, None, 64);
            l
        };
        let l = schritt(&mut inst);
        assert!((gain(&l, -20.0) + 9.0).abs() < 0.5, "{modus:?}: mit Dynamik {:.2} dB", gain(&l, -20.0));
        // umgehen: nur noch der eingestellte Gain, Anzeige 0, Latenz bleibt
        e.baender[0].dyn_umgehen = true;
        g.abgleichen(&EigenGeraet::KanalEq(e.clone()));
        let l2 = schritt(&mut inst);
        assert!((gain(&l2, -20.0) - 3.0).abs() < 0.05, "{modus:?}: umgangen {:.2} dB", gain(&l2, -20.0));
        assert_eq!(g.anzeige.band_dyn_db[0].lesen(), 0.0, "{modus:?}");
        assert_eq!(g.anzeige.eq.ausloeser_db(0), KEIN_PEGEL_DB, "{modus:?}: umgangen hört das Band auf nichts");
        assert_eq!(inst.latenz(), latenz, "{modus:?}");
        assert_eq!(osynth_geraete::latenz(&EigenGeraet::KanalEq(e.clone()), FS), latenz, "{modus:?}: Latenz im Modell");
        // wieder an
        e.baender[0].dyn_umgehen = false;
        g.abgleichen(&EigenGeraet::KanalEq(e.clone()));
        let l3 = schritt(&mut inst);
        assert!((gain(&l3, -20.0) + 9.0).abs() < 0.5, "{modus:?}: wieder mit Dynamik {:.2} dB", gain(&l3, -20.0));
        // kein Knacken beim Umschalten: Die Hüllkurve des Tons ändert sich von Sample zu Sample
        // nur wenig (größter Schritt des Tons selbst bei +3 dB: 0,1 · 1,41 · 2π · 1000 / 48000 = 0,0185)
        for (name, x) in [("aus", &l2), ("an", &l3)] {
            let schritt = (1..x.len()).map(|i| (x[i] - x[i - 1]).abs()).fold(0.0f32, f32::max);
            assert!(schritt < 0.0195, "{modus:?} {name}: größter Schritt {schritt}");
        }
    }
    // der Parameter: Name, Bereich, im Projekt nur wenn gesetzt
    let id = eq_param::band_ext(2, eq_param::DYN_UMGEHEN);
    assert_eq!(eq_param::name(id).unwrap(), "Band 3 Dynamik umgehen");
    let mut g = EigenGeraet::KanalEq(eq(&[dyn_band(DynModus::Band)]));
    assert_eq!(g.wert(eq_param::band_ext(0, eq_param::DYN_UMGEHEN)), Some(0.0));
    assert!(g.setzen(eq_param::band_ext(0, eq_param::DYN_UMGEHEN), 1.0));
    assert_eq!(g.wert(eq_param::band_ext(0, eq_param::DYN_UMGEHEN)), Some(1.0));
    let EigenGeraet::KanalEq(e) = &g else { unreachable!() };
    assert!(e.baender[0].dyn_umgehen && e.baender[0].dynamisch());
}

#[test]
fn anzeige_und_umgehen_reservieren_im_audio_weg_nichts() {
    let mut baender = Vec::new();
    for i in 0..EQ_BAENDER {
        let mut b = dyn_band(DynModus::ALLE[i % 3]);
        b.frequenz = 60.0 * 1.28f64.powi(i as i32);
        b.schwelle_auto = i % 2 == 0;
        baender.push(b);
    }
    let mut e: EqEinstellung = eq(&baender);
    let (g, mut inst) = instanz(&e, FS);
    g.anzeige.analyzer_an.store(true, Ordering::Relaxed);
    let mut l = vec![0.0f32; BLOCK];
    let mut r = vec![0.0f32; BLOCK];
    for nr in 0..400usize {
        // Steuerung (darf reservieren): Dynamik einzelner Bänder umgehen und wieder einschalten
        if nr % 5 == 0 {
            let i = (nr / 5) % EQ_BAENDER;
            e.baender[i].dyn_umgehen = !e.baender[i].dyn_umgehen;
            g.abgleichen(&EigenGeraet::KanalEq(e.clone()));
        }
        g.anzeige.analyzer_an.store(nr % 40 < 30, Ordering::Relaxed);
        l.copy_from_slice(&rauschen(BLOCK, 0.3, nr as u64 + 1));
        r.copy_from_slice(&rauschen(BLOCK, 0.3, nr as u64 + 1000));
        assert_no_alloc(|| inst.prozess(&mut l, &mut r, None));
        assert!(l.iter().chain(&r).all(|v| v.is_finite()));
        // die Oberfläche liest nebenher
        for platz in 0..EQ_BAENDER as u8 {
            let _ = (g.anzeige.eq.ausloeser_db(platz), g.anzeige.eq.ausloeser_spitze_holen(platz), g.anzeige.eq.schwelle_db(platz));
        }
    }
    // rosa Rauschen regelt: wenigstens ein spektrales Band zeigt eine Kurve
    assert!((0..EQ_BAENDER as u8).any(|p| g.anzeige.eq.spektral(p).unwrap().bereich_hz().0 > 0.0));
}
