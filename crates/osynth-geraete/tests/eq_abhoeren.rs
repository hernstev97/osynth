//! Abhören am Kanal-EQ (OSY-59, Paket Q2): „Band abhören“ für jede Form und jeden Kanalweg,
//! „Auslöser abhören“ in den Dynamik-Modi, knackfreies Umblenden, unveränderte Latenz in allen
//! drei Phasenmodi, kein Speicher im Audio-Weg, gleiche Rechnung bei jeder Blockgröße.
mod eq_hilfe;
use assert_no_alloc::assert_no_alloc;
use eq_hilfe::*;
use osynth_geraete::eq::abhoerer::{self, Bild};
use osynth_geraete::eq::{Abhoeren, abhoeren_code};
use osynth_geraete::Geteilt;
use osynth_modell::{DynAusloeser, DynModus, DynQuelle, EQ_BAENDER, EQ_FLANKEN, EigenGeraet, EqAufloesung, EqBand, EqCharakter, EqEinstellung, EqKanal, EqPhasenmodus, EqTyp};
use std::f64::consts::TAU;
use std::sync::Arc;
use std::sync::atomic::Ordering;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const FS: f64 = 48_000.0;

/// Summe von Tönen (Frequenz in Hz, Spitze), `n` Samples.
fn toene(t: &[(f64, f64)], n: usize) -> Vec<f32> {
    (0..n).map(|i| t.iter().map(|&(f, a)| a * (TAU * f * i as f64 / FS).sin()).sum::<f64>() as f32).collect()
}

/// Spitze des Tons `f` (ganze Hz) in der letzten Sekunde von `x`, mit Vorzeichen des
/// Sinusanteils (der Kosinusanteil zählt in den Betrag).
fn spitze(x: &[f32], f: f64) -> f64 {
    let n = FS as usize;
    let ab = x.len() - n;
    let (mut s, mut c) = (0.0, 0.0);
    for i in 0..n {
        let w = TAU * f * (ab + i) as f64 / FS;
        s += x[ab + i] as f64 * w.sin();
        c += x[ab + i] as f64 * w.cos();
    }
    2.0 * (s * s + c * c).sqrt() / n as f64
}

fn db(a: f64) -> f64 {
    20.0 * a.max(1e-12).log10()
}

fn abhoeren(g: &Arc<Geteilt>, platz: u8, art: Abhoeren) {
    g.abhoeren.store(abhoeren_code(platz, art), Ordering::Relaxed);
}

fn bild(b: &EqBand) -> Bild {
    Bild { benutzt: true, typ: b.typ, stand: b.stand, frequenz: b.frequenz, q: b.q, kanal: b.kanal, modus: b.dyn_modus, ausloeser: b.dyn_ausloeser, tief: b.ausloeser_tief, hoch: b.ausloeser_hoch, quelle: b.dyn_quelle }
}

/// Zwei Sekunden dreier Töne durch den EQ, Band 0 abgehört: gemessener Gain je Ton in dB.
fn gains(e: &EqEinstellung, art: Abhoeren, frequenzen: &[f64]) -> Vec<f64> {
    let (g, mut inst) = instanz(e, FS);
    abhoeren(&g, 0, art);
    let t: Vec<(f64, f64)> = frequenzen.iter().map(|&f| (f, 0.1)).collect();
    let mut l = toene(&t, 2 * FS as usize);
    let mut r = l.clone();
    durchlauf(&mut inst, &mut l, &mut r, None, BLOCK);
    frequenzen.iter().map(|&f| db(spitze(&l, f) / 0.1)).collect()
}

#[test]
fn band_abhoeren_je_form() {
    let frequenzen = [100.0, 500.0, 1000.0, 2000.0, 8000.0];
    for typ in EqTyp::ALLE {
        // ein zweites Band hebt 100 Hz um 12 dB an, der Ausgang steht auf −6 dB: Beides darf
        // beim Abhören nicht zu hören sein
        let b = band(typ, 1000.0, 6.0, 1.0, 24);
        let mut e = eq(&[b.clone(), band(EqTyp::Glocke, 100.0, 12.0, 1.0, 12)]);
        e.ausgang_db = -6.0;
        let p = abhoerer::plan(&bild(&b), Abhoeren::Band).unwrap();
        let ist = gains(&e, Abhoeren::Band, &frequenzen);
        for (f, ist) in frequenzen.iter().zip(&ist) {
            let soll = db(abhoerer::plan_betrag(&p, *f));
            if soll > -30.0 {
                assert!((ist - soll).abs() < 0.5, "{typ:?} {f} Hz: {ist:.2} statt {soll:.2} dB");
            } else {
                assert!(*ist < -29.0, "{typ:?} {f} Hz: {ist:.2} dB, soll {soll:.1}");
            }
        }
        // was man je Form hört: der Bereich, auf den das Band wirkt; bei den Cuts das Weggeschnittene
        let (tief, mitte, hoch) = (ist[0], ist[2], ist[4]);
        match typ {
            EqTyp::Glocke | EqTyp::Kerbe | EqTyp::Bandpass => assert!(mitte.abs() < 0.1 && tief < -30.0 && hoch < -30.0, "{typ:?}"),
            EqTyp::TiefenRegal | EqTyp::Hochpass => assert!(tief.abs() < 0.1 && hoch < -60.0, "{typ:?}"),
            EqTyp::HoehenRegal | EqTyp::Tiefpass => assert!(hoch.abs() < 0.1 && tief < -60.0, "{typ:?}"),
            EqTyp::Kippe | EqTyp::KippRegal | EqTyp::FlachKippe | EqTyp::Allpass => assert!(ist.iter().all(|g| g.abs() < 1e-4), "{typ:?}: {ist:?}"),
        }
    }
    // ohne Abhören wirkt der EQ (Gegenprobe: 100 Hz +12 dB − 6 dB)
    let e = {
        let mut e = eq(&[band(EqTyp::Glocke, 1000.0, 6.0, 1.0, 24), band(EqTyp::Glocke, 100.0, 12.0, 1.0, 12)]);
        e.ausgang_db = -6.0;
        e
    };
    let (_g, mut inst) = instanz(&e, FS);
    let mut l = toene(&[(100.0, 0.1)], 2 * FS as usize);
    let mut r = l.clone();
    durchlauf(&mut inst, &mut l, &mut r, None, BLOCK);
    assert!((db(spitze(&l, 100.0) / 0.1) - 6.0).abs() < 0.3);
    // ein Band, das es nicht gibt, lässt sich nicht abhören: Der EQ bleibt, wie er ist
    let (g, mut inst) = instanz(&e, FS);
    abhoeren(&g, 7, Abhoeren::Band);
    let mut l2 = toene(&[(100.0, 0.1)], 2 * FS as usize);
    let mut r2 = l2.clone();
    durchlauf(&mut inst, &mut l2, &mut r2, None, BLOCK);
    assert_eq!(l, l2);
}

#[test]
fn band_abhoeren_je_kanalweg() {
    // links 0,2, rechts 0,1 (gleichphasig): Mitte 0,15, Seite 0,05
    for art in [Abhoeren::Band, Abhoeren::Ausloeser] {
        for kanal in EqKanal::ALLE {
            let mut b = band(EqTyp::Glocke, 1000.0, -6.0, 1.0, 12);
            b.kanal = kanal;
            b.dynamik_db = -6.0;
            let (g, mut inst) = instanz(&eq(&[b]), FS);
            abhoeren(&g, 0, art);
            let mut l = toene(&[(1000.0, 0.2)], 2 * FS as usize);
            let mut r = toene(&[(1000.0, 0.1)], 2 * FS as usize);
            durchlauf(&mut inst, &mut l, &mut r, None, BLOCK);
            let (al, ar) = (spitze(&l, 1000.0), spitze(&r, 1000.0));
            // gegenphasig? Summe der Kanäle verschwindet
            let summe: Vec<f32> = l.iter().zip(&r).map(|(a, b)| a + b).collect();
            let (sl, sr, gegen) = match kanal {
                EqKanal::Stereo => (0.2, 0.1, false),
                EqKanal::Links => (0.2, 0.0, false),
                EqKanal::Rechts => (0.0, 0.1, false),
                EqKanal::Mitte => (0.15, 0.15, false),
                EqKanal::Seite => (0.05, 0.05, true),
            };
            assert!((al - sl).abs() < 2e-4 && (ar - sr).abs() < 2e-4, "{art:?} {kanal:?}: {al:.4} / {ar:.4}");
            assert_eq!(spitze(&summe, 1000.0) < 1e-4, gegen, "{art:?} {kanal:?}");
        }
    }
}

#[test]
fn ausloeser_abhoeren_ist_das_signal_des_detektors() {
    let frequenzen = [200.0, 500.0, 1000.0, 2000.0, 4000.0];
    // Modus „Band“, Glocke 1 kHz mit Q 1 in der Zählung des Vorbilds: der Detektor, wie am
    // Vorbild gemessen (Referenz `d_q1_*`)
    let mut b = band(EqTyp::Glocke, 1000.0, 0.0, std::f64::consts::FRAC_1_SQRT_2, 12);
    b.dyn_modus = DynModus::Band;
    b.dynamik_db = -6.0;
    let ist = gains(&eq(std::slice::from_ref(&b)), Abhoeren::Ausloeser, &frequenzen);
    for (ist, soll) in ist.iter().zip([-14.45, -5.55, 0.0, -5.54, -12.69]) {
        assert!((ist - soll).abs() < 0.3, "Band: {ist:.2} statt {soll}");
    }
    // spektral: dasselbe Filter
    let mut s = b.clone();
    s.dyn_modus = DynModus::Spektral;
    let spektral = gains(&eq(&[s]), Abhoeren::Ausloeser, &frequenzen);
    for (a, b) in ist.iter().zip(&spektral) {
        assert!((a - b).abs() < 0.01, "spektral: {b:.2} statt {a:.2}");
    }
    // Auslöser frei 400 … 2500 Hz (Referenz `f_400_2500_*`)
    let mut f = b.clone();
    f.dyn_ausloeser = DynAusloeser::Frei;
    (f.ausloeser_tief, f.ausloeser_hoch) = (400.0, 2500.0);
    let ist = gains(&eq(&[f]), Abhoeren::Ausloeser, &[200.0, 1000.0, 4000.0]);
    for (ist, soll) in ist.iter().zip([-11.7, 0.0, -8.12]) {
        assert!((ist - soll).abs() < 0.6, "frei: {ist:.2} statt {soll}");
    }
    // Shelf: Tiefpass zweiter Ordnung (Referenz `d_tief_*`, Q 0,71 am Vorbild ist q 0,502)
    let mut t = b.clone();
    t.typ = EqTyp::TiefenRegal;
    t.q = 0.71 * std::f64::consts::FRAC_1_SQRT_2;
    let ist = gains(&eq(&[t]), Abhoeren::Ausloeser, &[100.0, 1000.0, 2000.0, 4000.0]);
    for (ist, soll) in ist.iter().zip([0.0, -2.43, -12.1, -24.5]) {
        assert!((ist - soll).abs() < 0.6, "Shelf: {ist:.2} statt {soll}");
    }
    // klassisch: der zweistufige Bandpass des alten Entwurfs, −3 dB an der Kante des Bands
    let mut k = band(EqTyp::Glocke, 1000.0, 0.0, 2.0, 12);
    k.dyn_modus = DynModus::Klassisch;
    k.dynamik_db = -6.0;
    let kante = 1281.0; // 1000 · (1/(2Q) + √(1 + 1/(4Q²))) bei Q 2
    let ist = gains(&eq(&[k]), Abhoeren::Ausloeser, &[1000.0, kante]);
    assert!(ist[0].abs() < 0.05 && (ist[1] + 3.01).abs() < 0.1, "klassisch: {ist:?}");
}

#[test]
fn ausloeser_abhoeren_nimmt_die_sidechain() {
    let mut b = band(EqTyp::Glocke, 1000.0, 0.0, std::f64::consts::FRAC_1_SQRT_2, 12);
    b.dyn_modus = DynModus::Band;
    b.dynamik_db = -6.0;
    b.dyn_quelle = DynQuelle::Sidechain;
    for (modus, charakter) in [(EqPhasenmodus::OhneLatenz, EqCharakter::Sauber), (EqPhasenmodus::Natuerlich, EqCharakter::Dezent), (EqPhasenmodus::Linear, EqCharakter::Sauber)] {
        let mut e = eq(std::slice::from_ref(&b));
        e.phasenmodus = modus;
        e.charakter = charakter;
        let n = 3 * FS as usize;
        let sc = toene(&[(500.0, 0.2)], n);
        // mit Sidechain: zu hören ist die Sidechain durch das Detektorfilter, nichts vom Eingang
        let (g, mut inst) = instanz(&e, FS);
        abhoeren(&g, 0, Abhoeren::Ausloeser);
        let mut l = toene(&[(1000.0, 0.1)], n);
        let mut r = l.clone();
        durchlauf(&mut inst, &mut l, &mut r, Some((&sc, &sc)), BLOCK);
        assert!((db(spitze(&l, 500.0) / 0.2) + 5.55).abs() < 0.3, "{modus:?}: {:.2}", db(spitze(&l, 500.0) / 0.2));
        assert!(db(spitze(&l, 1000.0)) < -100.0, "{modus:?}: Eingang zu hören");
        // „Band abhören“ nimmt immer den Eingang
        let (g, mut inst) = instanz(&e, FS);
        abhoeren(&g, 0, Abhoeren::Band);
        let mut l = toene(&[(1000.0, 0.1)], n);
        let mut r = l.clone();
        durchlauf(&mut inst, &mut l, &mut r, Some((&sc, &sc)), BLOCK);
        assert!(db(spitze(&l, 1000.0) / 0.1).abs() < 0.1 && db(spitze(&l, 500.0)) < -100.0, "{modus:?}");
        // ohne anliegende Sidechain hört der Detektor den Eingang, das Abhören auch
        let (g, mut inst) = instanz(&e, FS);
        abhoeren(&g, 0, Abhoeren::Ausloeser);
        let mut l = toene(&[(1000.0, 0.1)], n);
        let mut r = l.clone();
        durchlauf(&mut inst, &mut l, &mut r, None, BLOCK);
        assert!(db(spitze(&l, 1000.0) / 0.1).abs() < 0.1, "{modus:?}");
    }
}

/// EQ in jedem Phasenmodus, mit und ohne spektrales Band und Charakter; Band 0 ist ein
/// Kipp-Shelf (beim Abhören: das ganze Signal).
fn aufstellungen() -> Vec<(&'static str, EqEinstellung)> {
    let kipp = band(EqTyp::KippRegal, 1000.0, 4.0, 1.0, 12);
    let glocke = band(EqTyp::Glocke, 300.0, -5.0, 1.2, 12);
    let mut spektral = EqBand { dyn_modus: DynModus::Spektral, dynamik_db: -12.0, schwelle_auto: false, schwelle_db: -40.0, ..band(EqTyp::Glocke, 3000.0, 0.0, 0.7, 12) };
    spektral.spektral_neigung = false;
    let mut liste = Vec::new();
    for (name, modus, charakter, mit_spektral) in [
        ("ohne Latenz", EqPhasenmodus::OhneLatenz, EqCharakter::Sauber, false),
        ("ohne Latenz, Charakter", EqPhasenmodus::OhneLatenz, EqCharakter::Warm, false),
        ("ohne Latenz, spektral", EqPhasenmodus::OhneLatenz, EqCharakter::Sauber, true),
        ("natürlich", EqPhasenmodus::Natuerlich, EqCharakter::Sauber, false),
        ("natürlich, spektral, Charakter", EqPhasenmodus::Natuerlich, EqCharakter::Dezent, true),
        ("linear", EqPhasenmodus::Linear, EqCharakter::Sauber, false),
        ("linear, spektral", EqPhasenmodus::Linear, EqCharakter::Sauber, true),
    ] {
        let mut baender = vec![kipp.clone(), glocke.clone()];
        if mit_spektral {
            baender.push(spektral.clone());
        }
        let mut e = eq(&baender);
        e.phasenmodus = modus;
        e.charakter = charakter;
        e.aufloesung = EqAufloesung::Mittel;
        liste.push((name, e));
    }
    liste
}

#[test]
fn latenz_bleibt_und_das_abgehoerte_liegt_zeitgleich() {
    for (name, e) in aufstellungen() {
        let latenz = osynth_geraete::latenz(&EigenGeraet::KanalEq(e.clone()), FS);
        let (g, mut inst) = instanz(&e, FS);
        assert_eq!(inst.latenz(), latenz, "{name}");
        let n = 40_000;
        let ein_l = rauschen(n, 0.3, 5);
        let ein_r = rauschen(n, 0.3, 6);
        let (mut l, mut r) = (ein_l.clone(), ein_r.clone());
        // erst ohne Abhören einlaufen, dann mitten im Lauf einschalten
        let ab = 20_000;
        durchlauf(&mut inst, &mut l[..ab], &mut r[..ab], None, 100);
        abhoeren(&g, 0, Abhoeren::Band);
        durchlauf(&mut inst, &mut l[ab..], &mut r[ab..], None, 100);
        assert_eq!(inst.latenz(), latenz, "{name}: Latenz beim Abhören");
        // 10 ms nach dem Einschalten (Blende 5 ms) steht der Eingang da, Bit für Bit, um genau
        // die Latenz verzögert: auch dann, wenn die Latenz länger ist als diese 10 ms
        for i in ab + 480..n {
            assert_eq!((l[i], r[i]), (ein_l[i - latenz], ein_r[i - latenz]), "{name}: Sample {i}");
        }
        // vor dem Einschalten war es der EQ, nicht der Eingang
        assert!((ab - 2000..ab).any(|i| l[i] != ein_l[i - latenz]), "{name}");
    }
}

#[test]
fn umblenden_knackt_nicht() {
    // 50 Hz mit der Spitze 0,5: größter Schritt des Tons 0,0033 je Sample. Band 1 ist ein
    // Höhen-Shelf bei 8 kHz: Abgehört bleibt vom Ton nichts. Ohne Blende spränge das Signal um
    // bis zu 0,5.
    for (name, mut e) in aufstellungen() {
        e.baender[1] = EqBand { platz: 1, dynamik_db: -6.0, dyn_modus: DynModus::Band, ..band(EqTyp::HoehenRegal, 8000.0, 3.0, 0.7, 12) };
        let (g, mut inst) = instanz(&e, FS);
        let n = 48_000;
        let mut l = toene(&[(50.0, 0.5)], n);
        let mut r = l.clone();
        // alle 3000 Samples etwas anderes: Band 0 (alles), Band 1 (nichts), Auslöser 1, aus …
        let folge = [abhoeren_code(0, Abhoeren::Band), abhoeren_code(1, Abhoeren::Band), abhoeren_code(1, Abhoeren::Ausloeser), 0, abhoeren_code(1, Abhoeren::Band), 0];
        let mut pos = 0;
        let mut nr = 0;
        while pos < n {
            // die ersten 12000 Samples einlaufen lassen (Latenz)
            if pos >= 12_000 {
                g.abhoeren.store(folge[nr % folge.len()], Ordering::Relaxed);
                nr += 1;
            }
            durchlauf(&mut inst, &mut l[pos..pos + 3000], &mut r[pos..pos + 3000], None, 64);
            pos += 3000;
        }
        let schritt = (12_001..n).map(|i| (l[i] - l[i - 1]).abs()).fold(0.0f32, f32::max);
        assert!(schritt < 0.008, "{name}: größter Schritt {schritt}");
        // und es wurde wirklich umgeschaltet: Bei Band 1 ist der Ton weg, danach wieder da
        let leise = (12_000 + 3000 + 2000..12_000 + 6000).map(|i| l[i].abs()).fold(0.0f32, f32::max);
        let laut = (12_000 + 9000 + 2000..12_000 + 12_000).map(|i| l[i].abs()).fold(0.0f32, f32::max);
        assert!(leise < 0.002 && laut > 0.3, "{name}: {leise} / {laut}");
    }
}

/// Lauf mit wechselndem Abhören an festen Stellen, in Blöcken der Größe `block`.
fn lauf(e: &EqEinstellung, block: usize) -> (Vec<f32>, Vec<f32>) {
    let (g, mut inst) = instanz(e, FS);
    let n = 26_000;
    let mut l = rauschen(n, 0.3, 11);
    let mut r = rauschen(n, 0.3, 12);
    let sc_l = rauschen(n, 0.4, 13);
    let sc_r = rauschen(n, 0.4, 14);
    let wechsel = [(0usize, 0u32), (3001, abhoeren_code(0, Abhoeren::Band)), (9007, abhoeren_code(1, Abhoeren::Ausloeser)), (9100, abhoeren_code(2, Abhoeren::Band)), (15_013, abhoeren_code(1, Abhoeren::Band)), (20_000, 0), (n, 0)];
    for w in wechsel.windows(2) {
        g.abhoeren.store(w[0].1, Ordering::Relaxed);
        let (von, bis) = (w[0].0, w[1].0);
        durchlauf(&mut inst, &mut l[von..bis], &mut r[von..bis], Some((&sc_l[von..bis], &sc_r[von..bis])), block);
    }
    (l, r)
}

#[test]
fn abhoeren_rechnet_bei_jeder_blockgroesse_dasselbe() {
    for (name, mut e) in aufstellungen() {
        // Band 1: dynamisch mit Sidechain auf der Seite, Band 0: Glocke links
        e.baender[0] = EqBand { platz: 0, kanal: EqKanal::Links, ..band(EqTyp::Glocke, 700.0, 3.0, 2.0, 12) };
        e.baender[1] = EqBand { platz: 1, kanal: EqKanal::Seite, dynamik_db: -6.0, dyn_modus: DynModus::Band, dyn_quelle: DynQuelle::Sidechain, ..band(EqTyp::TiefenRegal, 400.0, 3.0, 0.7, 12) };
        if e.baender.len() < 3 {
            e.baender.push(EqBand { platz: 2, ..band(EqTyp::Hochpass, 150.0, 0.0, 0.7, 24) });
        }
        let bezug = lauf(&e, 64);
        // Mit Charakter und einem Phasenmodus weicht Blockgröße 1 in der Stille vor der Latenz
        // um bis zu 4 · 10⁻³¹ ab (auch ohne Abhören; Stufe Charakter, Paket Q1): dort zählt
        // „gleich bis auf 10⁻²⁴“.
        let grenze = if e.charakter == EqCharakter::Sauber { 0.0 } else { 1e-24 };
        for block in [1, 2, 15, 16, 17, 33, 100, 511] {
            let (l, r) = lauf(&e, block);
            let abstand = l.iter().zip(&bezug.0).chain(r.iter().zip(&bezug.1)).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
            assert!(abstand <= grenze, "{name}: Blockgröße {block} rechnet anders als 64 ({abstand:e})");
        }
        // und es wurde abgehört
        let (g, mut inst) = instanz(&e, FS);
        let _ = &g;
        let mut l = rauschen(26_000, 0.3, 11);
        let mut r = rauschen(26_000, 0.3, 12);
        durchlauf(&mut inst, &mut l, &mut r, None, 64);
        assert!(l != bezug.0, "{name}");
    }
}

#[test]
fn abhoeren_reserviert_im_audio_weg_nichts_und_bleibt_endlich() {
    // 24 Bänder, alle Formen, Kanalwege und Dynamik-Modi; lineare Phase mit spektralem Band
    let mut baender = Vec::new();
    for i in 0..EQ_BAENDER {
        let mut b = band(EqTyp::ALLE[i % EqTyp::ALLE.len()], 40.0 * 1.3f64.powi(i as i32), if i % 2 == 0 { 4.0 } else { -3.0 }, 0.4 + 0.2 * i as f64, EQ_FLANKEN[i % 8]);
        b.kanal = EqKanal::ALLE[i % 5];
        b.dynamik_db = -6.0;
        b.dyn_modus = DynModus::ALLE[i % 3];
        b.dyn_quelle = if i % 4 == 0 { DynQuelle::Sidechain } else { DynQuelle::Eigen };
        if i % 3 == 1 {
            b.dyn_ausloeser = DynAusloeser::Frei;
            (b.ausloeser_tief, b.ausloeser_hoch) = (200.0, 3000.0);
        }
        baender.push(b);
    }
    for modus in EqPhasenmodus::ALLE {
        let mut e = eq(&baender);
        e.phasenmodus = modus;
        let (g, mut inst) = instanz(&e, FS);
        let latenz = inst.latenz();
        let sc = rauschen(BLOCK, 0.5, 23);
        let mut l = vec![0.0f32; BLOCK];
        let mut r = vec![0.0f32; BLOCK];
        for nr in 0..600usize {
            // die Oberfläche wechselt alle paar Blöcke, was sie abhört (auch Unsinn)
            let code = match nr % 7 {
                0 => 0,
                6 => 9999,
                k => abhoeren_code(((nr / 7 + k) % EQ_BAENDER) as u8, if k % 2 == 0 { Abhoeren::Band } else { Abhoeren::Ausloeser }),
            };
            g.abhoeren.store(code, Ordering::Relaxed);
            l.copy_from_slice(&rauschen(BLOCK, 0.3, nr as u64 + 100));
            r.copy_from_slice(&rauschen(BLOCK, 0.3, nr as u64 + 900));
            if nr % 50 == 49 {
                l[7] = f32::NAN;
                r[300] = f32::INFINITY;
            }
            let mit_sc = nr % 3 != 0;
            assert_no_alloc(|| {
                inst.prozess(&mut l, &mut r, mit_sc.then_some([&sc[..], &sc[..]]));
            });
            assert!(l.iter().chain(&r).all(|v| v.is_finite()), "{modus:?} Block {nr}");
            assert_eq!(inst.latenz(), latenz);
        }
    }
}

#[test]
fn frequenz_und_guete_gleiten_beim_abhoeren() {
    // Ton 1 kHz, Glocke abgehört; die Bandfrequenz springt im Modell von 1 kHz auf 4 kHz: Der
    // Ton verschwindet ohne Sprung (die Oberfläche zieht beim Abhören an der Frequenz)
    let mut e = eq(&[band(EqTyp::Glocke, 1000.0, 3.0, 2.0, 12)]);
    let (g, mut inst) = instanz(&e, FS);
    abhoeren(&g, 0, Abhoeren::Band);
    let n = 24_000;
    let mut l = toene(&[(1000.0, 0.5)], n);
    let mut r = l.clone();
    durchlauf(&mut inst, &mut l[..12_000], &mut r[..12_000], None, 64);
    e.baender[0].frequenz = 4000.0;
    g.abgleichen(&EigenGeraet::KanalEq(e.clone()));
    durchlauf(&mut inst, &mut l[12_000..], &mut r[12_000..], None, 64);
    // größter Schritt des Tons selbst: 0,5 · 2π · 1000 / 48000 = 0,065; während das Filter
    // wandert, dreht es die Phase des Tons (gemessen 0,076)
    let schritt = (1..n).map(|i| (l[i] - l[i - 1]).abs()).fold(0.0f32, f32::max);
    assert!(schritt < 0.09, "größter Schritt {schritt}");
    let vorher = l[10_000..12_000].iter().fold(0.0f32, |m, v| m.max(v.abs()));
    let nachher = l[22_000..].iter().fold(0.0f32, |m, v| m.max(v.abs()));
    assert!((vorher - 0.5).abs() < 0.01 && nachher < 0.02, "{vorher} / {nachher}");
}
