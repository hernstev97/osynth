//! Zugesicherte Eigenschaften des Kompressors (OSY-58, Stile nach Messung OSY-62), jede mit Grenzwert. Die Messwerte dazu
//! stehen in `docs/messungen/geraete/kompressor/bericht.md`.
mod kompressor_hilfe;

use kompressor_hilfe::*;
use osynth_geraete::kompressor::{Schaltung, auto_gain_db, kennlinie_db, regler_verfuegbar};
use osynth_modell::*;
use std::sync::atomic::Ordering;

/// Fremdanteile (alles Nichtharmonische) im hörbaren Band bis 20 kHz, dB unter der Grundwelle
fn fremd_hoerbar(e: &KompEinstellung, hz: f64, spitze_db: f64) -> (f64, f64) {
    let k = linie_bei(hz);
    let x = sinus(linie_hz(k), spitze_db, 3 * N);
    let y = Pruefling::neu(e).lauf(&x);
    let kl = klirr_bis(&y[2 * N..], k, (20_000.0 * N as f64 / SR) as usize);
    (kl.thd_db(), kl.fremd_db())
}

/// Zielwerte je Stil aus der Black-Box-Messung des Vorbilds (OSY-62, Schwelle −24 dB, 4:1,
/// Knie 0, Attack 10 ms, Release 100 ms, Sprung −40 → −6 dBFS): Attack t63, Release t63 nach
/// 30 ms und nach 2 s Last, Auto-Release t63 nach 30 ms und nach 2 s, alles in ms.
/// Quelle: `docs/messungen/geraete/kompressor/proc3-vergleich.md`.
const VORBILD_ZEITEN: [(KompTyp, f64, f64, f64, f64, f64); 8] = [
    (KompTyp::Klar, 5.9, 36.0, 66.0, 47.0, 86.0),
    (KompTyp::Punch, 6.4, 61.0, 61.0, 45.0, 44.0),
    (KompTyp::Klassik, 7.2, 71.0, 398.0, 74.0, 363.0),
    (KompTyp::Opto, 7.7, 55.0, 57.0, 59.0, 61.0),
    (KompTyp::Gesang, 18.7, 16.0, 142.0, 12.0, 115.0),
    (KompTyp::Master, 10.9, 196.0, 266.0, 207.0, 278.0),
    (KompTyp::Bus, 4.3, 59.0, 353.0, 55.0, 354.0),
    (KompTyp::Pumpen, 2.7, 87.0, 87.0, 99.0, 99.0),
];

#[test]
fn null_test_bei_ratio_1_ist_bitgleich() {
    // OSY-62: Kein Stil färbt (das Vorbild auch nicht). Ohne Pegelminderung ist jeder Stil
    // Bit für Bit neutral, Stille bleibt exakt 0.0.
    let x = musik(2 * N, -1.0);
    let stille = vec![0.0f32; 4096];
    for typ in KompTyp::ALLE {
        for fall in 0..5 {
            let mut e = einstellung(typ);
            let mut signal = x.clone();
            e.ratio = 1.0;
            match fall {
                1 => e.mix = 0.5,
                2 => e.messart = Messart::Rms,
                3 => {
                    e.limiter = true;
                    signal.iter_mut().for_each(|v| *v *= 0.8);
                }
                4 => {
                    // weit unter der Schwelle (Gesang: das breite Knie setzt 21,5 dB darunter ein)
                    if typ == KompTyp::Gesang {
                        continue;
                    }
                    (e.ratio, e.schwelle_db, e.knee) = (8.0, -10.0, 0.2);
                    signal.iter_mut().for_each(|v| *v *= 0.05);
                }
                _ => {}
            }
            let y = Pruefling::neu(&e).lauf(&signal);
            assert_eq!(rest_db(&signal, &y), None, "{typ:?} Fall {fall}: Ausgang ungleich Eingang");
        }
        let ys = Pruefling::neu(&einstellung(typ)).lauf(&stille);
        assert!(ys.iter().all(|v| *v == 0.0), "{typ:?}: Stille muss exakt 0.0 bleiben");
    }
}

#[test]
fn statische_kennlinie_entspricht_der_anzeige() {
    for typ in KompTyp::ALLE {
        // 1-kHz-Versatz des Detektors (Mischung aus Spitze und RMS, Detektor-Voicing)
        let mut e_det = einstellung(typ);
        (e_det.schwelle_db, e_det.ratio, e_det.knee, e_det.attack_ms, e_det.release_ms) = (-30.0, 4.0, 0.0, 5.0, 200.0);
        let det_1k = {
            let k = linie_bei(1000.0);
            let x = sinus(linie_hz(k), -10.0, 3 * N);
            let mut p = Pruefling::neu(&e_det);
            p.lauf(&x);
            p.geteilt.anzeige.detektor_db.lesen() as f64 - detektor_pegel(&e_det, -10.0)
        };
        if !matches!(Schaltung::von(typ).detektor_voicing, osynth_geraete::kompressor::schaltung::DetektorVoicing::TiefenShelf1 { .. }) {
            assert!(det_1k.abs() < 0.1, "{typ:?}: Detektor bei 1 kHz {det_1k:.3} dB neben der Rechnung");
        }
        for (schwelle, ratio, knee) in [(-30.0, 4.0, 0.3), (-20.0, 8.0, 0.0), (-30.0, 2.0, 1.0)] {
            let mut e = einstellung(typ);
            (e.schwelle_db, e.ratio, e.knee, e.attack_ms, e.release_ms) = (schwelle, ratio, knee, 5.0, 200.0);
            for pegel in [-48.0, -36.0, -27.0, -18.0, -9.0, 0.0] {
                let ist = kennlinie_messen(&e, pegel);
                let det = detektor_pegel(&e, pegel) + det_1k;
                let soll = pegel - (det - kennlinie_db(&e, det));
                let tol = if Schaltung::von(typ).spitze_anteil < 1.0 { 0.25 } else { 0.06 };
                assert!((ist - soll).abs() < tol, "{typ:?} T {schwelle} R {ratio} K {knee} bei {pegel} dB: {ist:.3} statt {soll:.3}");
            }
        }
    }
    // Rechenbeispiel aus dem Handbuch: −20 dB, 4:1, Spitze −16 dB → −19 dB (Stil mit genauer Kennlinie)
    let mut e = einstellung(KompTyp::Master);
    (e.schwelle_db, e.ratio, e.knee, e.release_ms) = (-20.0, 4.0, 0.0, 200.0);
    assert!((kennlinie_messen(&e, -16.0) + 19.0).abs() < 0.02);
}

#[test]
fn kennlinie_trifft_das_vorbild() {
    // Pegelminderung eines 1-kHz-Sinus bei Schwelle −24 dB, 4:1, Knie 0 (Messung am Vorbild)
    let soll: [(KompTyp, [f64; 3]); 8] = [
        (KompTyp::Klar, [3.1, 11.6, 16.1]),
        (KompTyp::Punch, [3.9, 12.5, 17.0]),
        (KompTyp::Klassik, [3.3, 12.6, 17.4]),
        (KompTyp::Opto, [3.9, 12.9, 17.3]),
        (KompTyp::Gesang, [8.5, 18.1, 23.6]),
        (KompTyp::Master, [4.5, 13.5, 18.0]),
        (KompTyp::Bus, [4.5, 13.5, 18.0]),
        (KompTyp::Pumpen, [4.5, 13.5, 18.0]),
    ];
    for (typ, gr) in soll {
        let mut e = einstellung(typ);
        (e.schwelle_db, e.ratio, e.knee, e.attack_ms, e.release_ms) = (-24.0, 4.0, 0.0, 10.0, 100.0);
        for (pegel, g) in [-18.0, -6.0, 0.0].into_iter().zip(gr) {
            let ist = pegel - kennlinie_messen(&e, pegel);
            assert!((ist - g).abs() < 0.8, "{typ:?} bei {pegel} dBFS: {ist:.2} dB statt {g} dB (Vorbild)");
        }
    }
}

#[test]
fn reduktionsgrenzen_je_typ() {
    // tiefste Schwelle, 30:1, Ton 20 dB über Vollaussteuerung: Grenze 60 dB wie die Range des Vorbilds
    for typ in KompTyp::ALLE {
        let mut e = einstellung(typ);
        (e.schwelle_db, e.ratio, e.knee, e.eingang_db, e.release_ms) = (-50.0, 30.0, 0.0, 30.0, 200.0);
        let minderung = -10.0 + 30.0 - kennlinie_messen(&e, -10.0);
        assert!(minderung <= 60.15 && minderung > 58.8, "{typ:?}: größte Minderung {minderung:.2} statt 60");
    }
}

#[test]
fn zeiten_je_stil_wie_beim_vorbild() {
    for (typ, attack, kurz, lang, auto_kurz, auto_lang) in VORBILD_ZEITEN {
        let messen = |auto: bool, dauer: f64| {
            let mut e = einstellung(typ);
            (e.schwelle_db, e.ratio, e.knee, e.attack_ms, e.release_ms, e.auto_release) = (-24.0, 4.0, 0.0, 10.0, 100.0, auto);
            sprung_messen(&e, -40.0, -6.0, dauer, 2.5)
        };
        let (k, l, ak, al) = (messen(false, 0.03), messen(false, 2.0), messen(true, 0.03), messen(true, 2.0));
        println!(
            "{typ:?}: Attack {:.1} ({attack}) | Release {:.0}/{:.0} ({kurz}/{lang}) | Auto {:.0}/{:.0} ({auto_kurz}/{auto_lang})",
            l.attack_63, k.release_63, l.release_63, ak.release_63, al.release_63
        );
        let nah = |ist: f64, soll: f64, was: &str| assert!((ist - soll).abs() <= 0.25 * soll + 1.0, "{typ:?} {was}: {ist:.1} ms statt {soll} ms (Vorbild)");
        nah(l.attack_63, attack, "Attack");
        nah(k.release_63, kurz, "Release nach 30 ms");
        nah(l.release_63, lang, "Release nach 2 s");
        nah(ak.release_63, auto_kurz, "Auto-Release nach 30 ms");
        nah(al.release_63, auto_lang, "Auto-Release nach 2 s");
        assert!(l.gr_max - l.gr_ende < 0.3, "{typ:?}: Überschwingen {:.2} dB", l.gr_max - l.gr_ende);
        // Programmabhängigkeit wie beim Vorbild: lang ÷ kurz innerhalb ±35 %
        let (q_ist, q_soll) = (l.release_63 / k.release_63, lang / kurz);
        assert!((q_ist / q_soll - 1.0).abs() < 0.35, "{typ:?}: Programmabhängigkeit {q_ist:.2}× statt {q_soll:.2}×");
    }
    // Attack 0 ms beim schnellsten Stil: die volle Minderung liegt nach spätestens einer Viertel Millisekunde an
    let mut e = einstellung(KompTyp::Pumpen);
    (e.schwelle_db, e.ratio, e.knee, e.attack_ms) = (-40.0, 4.0, 0.0, 0.0);
    let s = sprung_messen(&e, -60.0, -20.0, 0.3, 0.5);
    assert!(s.attack_63 < 0.25, "Attack 0: {:.3} ms", s.attack_63);
}

#[test]
fn feedback_stil_regelt_mit_hoeherer_ratio_schneller_ein() {
    let attack = |typ: KompTyp, ratio: f64| {
        let mut e = einstellung(typ);
        (e.schwelle_db, e.ratio, e.knee, e.attack_ms, e.release_ms) = (-40.0, ratio, 0.0, 20.0, 100.0);
        sprung_messen(&e, -60.0, -20.0, 0.5, 0.5).attack_63
    };
    // Klassik ist rückgekoppelt
    let (langsam, schnell) = (attack(KompTyp::Klassik, 2.0), attack(KompTyp::Klassik, 20.0));
    assert!(schnell < 0.4 * langsam, "Klassik: Attack bei 2:1 {langsam:.2} ms, bei 20:1 {schnell:.2} ms");
    // Feed-forward: unabhängig von der Ratio
    for typ in [KompTyp::Master, KompTyp::Bus, KompTyp::Pumpen, KompTyp::Punch] {
        let (a, b) = (attack(typ, 2.0), attack(typ, 20.0));
        assert!((a - b).abs() < 0.1 * a, "{typ:?}: Attack bei 2:1 {a:.2} ms, bei 20:1 {b:.2} ms");
    }
    // Reihenfolge beim Vorbild: Pumpen < Bus < Klar < Master < Gesang
    let r = [KompTyp::Pumpen, KompTyp::Bus, KompTyp::Klar, KompTyp::Master, KompTyp::Gesang].map(|t| attack(t, 4.0));
    assert!(r.windows(2).all(|w| w[0] < w[1]), "Attack-Reihenfolge {r:?}");
}

#[test]
fn regelklirr_je_stil_wie_beim_vorbild() {
    // Das Vorbild färbt nicht: Obertöne entstehen nur aus der Regelung selbst (Welligkeit der
    // Pegelminderung), symmetrisch, also ungerade. Messung: −10 dBFS, Schwelle −26 dB, 4:1.
    let messen = |typ: KompTyp, hz: f64| {
        let mut e = einstellung(typ);
        (e.schwelle_db, e.ratio, e.knee, e.attack_ms, e.release_ms) = (-26.0, 4.0, 0.0, 10.0, 100.0);
        klirr_messen(&e, hz, -10.0)
    };
    for typ in KompTyp::ALLE {
        let k100 = messen(typ, 100.0);
        let k1 = messen(typ, 1000.0);
        println!("{typ:?}: THD 100 Hz {:.1} dB, 1 kHz {:.1} dB (H2 {:.1}, H3 {:.1})", k100.thd_db(), k1.thd_db(), k1.h_db(2), k1.h_db(3));
        // keine geraden Obertöne aus der Regelung, tiefe Töne wellen stärker als hohe
        assert!(k100.h_db(2) < k100.h_db(3) - 20.0, "{typ:?}: H2 {:.1} gegen H3 {:.1} bei 100 Hz", k100.h_db(2), k100.h_db(3));
        assert!(k100.thd_db() >= k1.thd_db() - 1.0, "{typ:?}: 100 Hz {:.1} sauberer als 1 kHz {:.1}", k100.thd_db(), k1.thd_db());
        assert!(k100.thd_db() < -35.0, "{typ:?}: THD 100 Hz {:.1} dB", k100.thd_db());
    }
    // Master und Pumpen sind beim Vorbild praktisch frei von Regel-Klirr, Klar/Punch/Klassik wellen bei 100 Hz
    assert!(messen(KompTyp::Master, 100.0).thd_db() < -120.0);
    assert!(messen(KompTyp::Master, 1000.0).thd_db() < -120.0);
    assert!(messen(KompTyp::Pumpen, 100.0).thd_db() < -70.0);
    for typ in [KompTyp::Klar, KompTyp::Punch, KompTyp::Klassik] {
        let t = messen(typ, 100.0).thd_db();
        assert!((-75.0..-40.0).contains(&t), "{typ:?}: THD 100 Hz {t:.1} dB (Vorbild −40 … −41 dB)");
    }
    // Klar mit RMS-Messung: sauber
    let mut e = einstellung(KompTyp::Klar);
    (e.messart, e.schwelle_db, e.ratio, e.attack_ms, e.release_ms) = (Messart::Rms, -36.0, 8.0, 10.0, 100.0);
    for hz in [1000.0, 10_000.0, 15_000.0] {
        let k = klirr_messen(&e, hz, -10.0);
        assert!(k.thd_db() < -90.0 && k.fremd_db() < -100.0, "RMS {hz} Hz: THD {:.1}, fremd {:.1}", k.thd_db(), k.fremd_db());
    }
}

#[test]
fn regelung_erzeugt_kaum_aliasing() {
    // hohe Töne, schnellste Zeiten, 18 dB Minderung: Fremdanteile im hörbaren Band
    for typ in KompTyp::ALLE {
        for hz in [1000.0, 5000.0, 10_000.0] {
            let mut e = einstellung(typ);
            (e.schwelle_db, e.ratio, e.knee, e.attack_ms, e.release_ms) = (-30.0, 8.0, 0.0, 0.0, 5.0);
            let (_, fremd) = fremd_hoerbar(&e, hz, -6.0);
            assert!(fremd < -72.0, "{typ:?} bei {hz} Hz: Fremdanteile {fremd:.1} dB");
        }
    }
}

#[test]
fn auto_gain_nach_der_formel() {
    for (modus, schwelle, ratio, soll) in [(AutoGain::NullDb, -10.0, 2.0, 5.0), (AutoGain::Minus12Db, -15.0, 3.0, 2.0), (AutoGain::NullDb, -24.0, 4.0, 18.0), (AutoGain::Minus12Db, -6.0, 4.0, 0.0)] {
        let mut e = einstellung(KompTyp::Master);
        (e.schwelle_db, e.ratio, e.auto_gain, e.knee) = (schwelle, ratio, modus, 0.0);
        assert!((auto_gain_db(&e) - soll).abs() < 1e-9);
        // gemessen an einem leisen Ton unter der Schwelle
        let gemessen = kennlinie_messen(&e, -70.0) + 70.0;
        assert!((gemessen - soll).abs() < 0.01, "{modus:?} T {schwelle} R {ratio}: {gemessen:.3} statt {soll}");
        // ein Ton am Bezugspegel kommt beim harten Knie mit dem Bezugspegel heraus
        let bezug = if modus == AutoGain::NullDb { 0.0 } else { -12.0 };
        if schwelle < bezug {
            e.release_ms = 200.0;
            assert!((kennlinie_messen(&e, bezug) - bezug).abs() < 0.05);
        }
    }
    // Make-up und Auto Gain addieren sich
    let mut e = einstellung(KompTyp::Master);
    (e.schwelle_db, e.ratio, e.auto_gain, e.makeup_db) = (-10.0, 2.0, AutoGain::NullDb, 3.0);
    assert!((kennlinie_messen(&e, -70.0) + 70.0 - 8.0).abs() < 0.01);
}


#[test]
fn limiter_haelt_jedes_sample_unter_der_schwelle() {
    for schwelle in [0.0, -3.0, -10.0] {
        let rauschen: Vec<f32> = {
            let mut z = Zufall(3);
            (0..N).map(|_| (linear(schwelle + 12.0) * z.naechster()) as f32).collect()
        };
        for (name, signal) in [("Musik", musik(2 * N, schwelle + 12.0)), ("Rauschen", rauschen), ("Sinus 11 kHz", sinus(11_025.0, schwelle + 6.0, N)), ("Sinus 60 Hz", sinus(60.0, schwelle + 9.0, N))] {
            let mut e = einstellung(KompTyp::Master);
            (e.ratio, e.limiter, e.limiter_schwelle_db) = (1.0, true, schwelle);
            let mut p = Pruefling::neu(&e);
            let y = p.lauf(&signal);
            let ueber = db(spitze(&y)) - schwelle;
            assert!(ueber <= 1.0e-5, "{name} bei {schwelle} dB: Spitze {ueber:.6} dB über der Schwelle");
            assert!(ueber > -1.5, "{name}: der Limiter senkt nicht mehr als nötig ({ueber:.2} dB)");
            assert!(p.geteilt.anzeige.limiter_aktiv.swap(false, Ordering::Relaxed), "{name}: Anzeige „Limiter aktiv“");
        }
    }
    // anhaltender Ton: der Limiter regelt, ohne zu verzerren
    let mut e = einstellung(KompTyp::Master);
    (e.ratio, e.limiter) = (1.0, true);
    for hz in [50.0, 1000.0] {
        let k = klirr_messen(&e, hz, 6.0);
        assert!(k.thd_db() < -100.0 && k.fremd_db() < -100.0, "{hz} Hz 6 dB über der Schwelle: THD {:.1}, fremd {:.1}", k.thd_db(), k.fremd_db());
        assert!((db(k.grund) - 0.0).abs() < 0.05, "Pegel an der Decke: {:.3}", db(k.grund));
    }
    // unter der Schwelle (und unter dem Knie) meldet er nichts
    let mut p = Pruefling::neu(&e);
    p.lauf(&sinus(1000.0, -3.0, 4800));
    assert!(!p.geteilt.anzeige.limiter_aktiv.load(Ordering::Relaxed));
}

#[test]
fn verzerrung_pegel_decke_und_sauberkeit() {
    let bis = (20_000.0 * N as f64 / SR) as usize;
    for (v, vor) in [(Verzerrung::Weich, 3.0), (Verzerrung::Hart, 1.5), (Verzerrung::Clip, 0.0)] {
        let mut e = einstellung(KompTyp::Master);
        (e.ratio, e.verzerrung) = (1.0, v);
        // weit unter der Decke: nur der Zusatzpegel, Frequenzgang flach bis 20 kHz, kein Klirr
        for hz in [30.0, 1000.0, 10_000.0, 20_000.0] {
            let k = klirr_messen(&e, hz, -40.0);
            assert!((db(k.grund) + 40.0 - vor).abs() < 0.01, "{v:?} bei {hz} Hz: Pegel {:.4} statt {vor}", db(k.grund) + 40.0);
            assert!(k.thd_db() < -120.0, "{v:?}: THD unter der Decke {:.1}", k.thd_db());
        }
        // weit über der Decke: die Grundwelle nähert sich der eines Rechtecks (4/π = +2,1 dB)
        let k = klirr_messen(&e, 1000.0, 18.0);
        assert!((db(k.grund) - 2.1).abs() < 0.3, "{v:?}: Grundwelle bei Übersteuerung {:.2} dBFS", db(k.grund));
        assert!(k.h_db(2) < -100.0, "{v:?}: nur ungerade Harmonische");
        // Aliasing im hörbaren Band, Sinus 12 dB über der Decke, gegen naives Abschneiden
        for hz in [1000.0, 3000.0, 5000.0] {
            let kk = linie_bei(hz);
            let x = sinus(linie_hz(kk), 12.0, 3 * N);
            let y = Pruefling::neu(&e).lauf(&x);
            let fremd = klirr_bis(&y[2 * N..], kk, bis).fremd_db();
            let naiv: Vec<f32> = x.iter().map(|s| s.clamp(-1.0, 1.0)).collect();
            let fremd_naiv = klirr_bis(&naiv[2 * N..], kk, bis).fremd_db();
            assert!(fremd < -90.0 && fremd < fremd_naiv - 55.0, "{v:?} bei {hz} Hz: Fremdanteile {fremd:.1} dB (naiv {fremd_naiv:.1})");
        }
    }
    // „Clip“ lässt alles unter 0 dBFS unberührt (bis auf die Laufzeit der Filter)
    let mut e = einstellung(KompTyp::Master);
    (e.ratio, e.verzerrung) = (1.0, Verzerrung::Clip);
    let k = klirr_messen(&e, 1000.0, -0.5);
    assert!((db(k.grund) + 0.5).abs() < 0.005 && k.thd_db() < -110.0, "knapp unter der Decke: {:.4} dB, THD {:.1}", db(k.grund), k.thd_db());
}

#[test]
fn mix_ist_phasenstarr() {
    let x = musik(2 * N, -3.0);
    for typ in KompTyp::ALLE {
        for v in [Verzerrung::Aus, Verzerrung::Hart] {
            let mut e = einstellung(typ);
            (e.schwelle_db, e.ratio, e.makeup_db, e.verzerrung) = (-30.0, 6.0, 6.0, v);
            let nass = Pruefling::neu(&e).lauf(&x);
            e.mix = 0.0;
            let trocken = Pruefling::neu(&e).lauf(&x);
            e.mix = 0.5;
            let halb = Pruefling::neu(&e).lauf(&x);
            let soll: Vec<f32> = nass.iter().zip(&trocken).map(|(n, t)| (0.5 * *n as f64 + 0.5 * *t as f64) as f32).collect();
            let rest = rest_db(&halb, &soll).unwrap_or(-400.0);
            assert!(rest < -130.0, "{typ:?} {v:?}: Mix 50 % weicht um {rest:.1} dBFS von der Summe ab");
            if v == Verzerrung::Aus {
                assert_eq!(rest_db(&trocken, &x), None, "{typ:?}: Mix 0 % ist der Eingang");
            }
        }
    }
    // kein Kammfilter: Ratio 1, Mix 50 %, Verzerrung an → Frequenzgang flach
    let mut e = einstellung(KompTyp::Master);
    (e.ratio, e.mix, e.verzerrung) = (1.0, 0.5, Verzerrung::Clip);
    for hz in [50.0, 2000.0, 10_000.0, 16_000.0, 20_000.0] {
        let k = klirr_messen(&e, hz, -24.0);
        assert!((db(k.grund) + 24.0).abs() < 0.01, "Mix 50 % mit Verzerrung bei {hz} Hz: {:.4} dB", db(k.grund) + 24.0);
    }
}

#[test]
fn sidechain_extern_filter_und_abhoeren() {
    let n = 2 * N;
    let k1 = linie_bei(1000.0);
    let ton = sinus(linie_hz(k1), -30.0, n);
    let still = vec![0.0f32; n];
    let laut = sinus(300.0, -6.0, n);
    let mut e = einstellung(KompTyp::Master);
    (e.schwelle_db, e.ratio, e.knee, e.release_ms) = (-20.0, 4.0, 0.0, 200.0);
    let pegel = |y: &[f32], k: usize| db(klirr(&y[N..], k).grund);
    // stille Sidechain: nichts passiert, auch wenn das eigene Signal laut wäre
    let lautes_signal = sinus(linie_hz(k1), -3.0, n);
    let (y, _) = Pruefling::neu(&e).lauf_stereo(&lautes_signal, &lautes_signal, Some((&still, &still)));
    assert_eq!(rest_db(&y, &lautes_signal), None, "stille Sidechain: Ausgang gleich Eingang");
    // laute Sidechain: Minderung nach der Kennlinie des Sidechain-Pegels (14 dB über der
    // Schwelle, 4:1 → 10,5 dB)
    let mut p = Pruefling::neu(&e);
    let (y, _) = p.lauf_stereo(&ton, &ton, Some((&laut, &laut)));
    assert!((pegel(&y, k1) + 30.0 + 10.5).abs() < 0.05, "externe Sidechain: {:.3} dB", pegel(&y, k1) + 30.0);
    assert!(p.geteilt.anzeige.sidechain_da.load(Ordering::Relaxed));
    assert!((p.geteilt.anzeige.detektor_db.lesen() as f64 + 6.0).abs() < 0.1, "Anzeige zeigt den Sidechain-Pegel");
    // Filter: Bass (60 Hz, −6 dB) löst aus, Mitten (1 kHz, −26 dB) nicht; Hochpass nimmt den
    // Bass aus der Detektion
    let k60 = linie_bei(60.0);
    let gemisch: Vec<f32> = sinus(linie_hz(k60), -6.0, n).iter().zip(&sinus(linie_hz(k1), -26.0, n)).map(|(a, b)| a + b).collect();
    let y = Pruefling::neu(&e).lauf(&gemisch);
    assert!(-26.0 - pegel(&y, k1) > 9.0, "ohne Filter drückt der Bass die Mitten");
    (e.sc_filter, e.sc_filter_typ, e.sc_frequenz) = (true, ScFilterTyp::Hochpass, 300.0);
    let y = Pruefling::neu(&e).lauf(&gemisch);
    assert!((-26.0 - pegel(&y, k1)).abs() < 0.05, "mit Hochpass keine Minderung: {:.3}", -26.0 - pegel(&y, k1));
    assert!((pegel(&y, k60) + 6.0).abs() < 0.05, "das Filter liegt nur im Detektorweg");
    // Anhebung im Detektor: mehr Minderung
    (e.sc_filter_typ, e.sc_frequenz, e.sc_q, e.sc_gain_db) = (ScFilterTyp::Glocke, 60.0, 1.0, 12.0);
    let y_glocke = Pruefling::neu(&e).lauf(&gemisch);
    e.sc_gain_db = 0.0;
    let y_flach = Pruefling::neu(&e).lauf(&gemisch);
    assert!(pegel(&y_glocke, k1) < pegel(&y_flach, k1) - 8.0, "Glocke +12 dB im Detektor: 9 dB mehr Minderung");
    // Abhören: am Ausgang liegt das gefilterte Detektorsignal, ohne Kompression
    (e.sc_filter_typ, e.sc_frequenz, e.sc_q, e.abhoeren) = (ScFilterTyp::Hochpass, 300.0, 0.71, true);
    let y = Pruefling::neu(&e).lauf(&gemisch);
    assert!(pegel(&y, k60) < -6.0 - 25.0, "Abhören: Bass gefiltert ({:.1})", pegel(&y, k60));
    assert!((pegel(&y, k1) + 26.0).abs() < 0.1, "Abhören: Mitten unverändert ({:.2})", pegel(&y, k1) + 26.0);
    // Abhören schaltet das Filter mit ein, und bei externer Sidechain hört man diese
    e.sc_filter = false;
    let (y, _) = Pruefling::neu(&e).lauf_stereo(&ton, &ton, Some((&gemisch, &gemisch)));
    assert!(pegel(&y, k60) < -31.0 && (pegel(&y, k1) + 26.0).abs() < 0.1);
}

#[test]
fn erkennung_max_und_summe() {
    let n = 2 * N;
    let k1 = linie_bei(1000.0);
    let x = sinus(linie_hz(k1), -6.0, n);
    let gegen: Vec<f32> = x.iter().map(|v| -v).collect();
    let still = vec![0.0f32; n];
    let minderung = |erk: Erkennung, r: &[f32]| {
        let mut e = einstellung(KompTyp::Master);
        (e.schwelle_db, e.ratio, e.knee, e.release_ms, e.erkennung) = (-20.0, 4.0, 0.0, 200.0, erk);
        let (y, yr) = Pruefling::neu(&e).lauf_stereo(&x, r, None);
        // beide Kanäle bekommen denselben Faktor
        let (a, b) = (db(klirr(&y[N..], k1).grund), db(klirr(&yr[N..], k1).grund));
        assert!(spitze(r) == 0.0 || (a - b).abs() < 1e-4);
        -6.0 - a
    };
    assert!((minderung(Erkennung::Max, &x) - 10.5).abs() < 0.03);
    assert!((minderung(Erkennung::Summe, &x) - 10.5).abs() < 0.03, "Mono misst bei Summe wie bei Max");
    assert!((minderung(Erkennung::Max, &gegen) - 10.5).abs() < 0.03, "Max: gegenphasig zählt voll");
    assert!(minderung(Erkennung::Summe, &gegen).abs() < 0.001, "Summe: gegenphasig löst nichts aus");
    assert!((minderung(Erkennung::Max, &still) - 10.5).abs() < 0.03, "Max: der lautere Kanal bestimmt");
    assert!((minderung(Erkennung::Summe, &still) - 0.75 * (14.0 - 6.02)).abs() < 0.05, "Summe: ein Kanal allein misst 6 dB weniger");
}

/// Fährt einen Parameter über seinen ganzen Bereich (neuer Wert je Block von 64 Samples),
/// Eingang ist ein Gleichsignal. Liefert den größten Sprung des Faktors zwischen zwei Samples
/// in dB und den Sprung, den eine ungeglättete Fahrt je Block hätte.
fn fahrt(id: u32, e: &KompEinstellung, dauer_s: f64) -> (f64, f64) {
    let b = komp_param::bereich(id).unwrap();
    let mut p = Pruefling::neu(e);
    p.block = 64;
    let bloecke = (dauer_s * SR / 64.0) as usize;
    let x = vec![linear(-12.0) as f32; 64];
    p.setzen(id, b.wert(0.0));
    for _ in 0..750 {
        p.lauf(&x);
    }
    let mut faktor = Vec::new();
    for i in 0..bloecke + 64 {
        p.setzen(id, b.wert((i as f64 / bloecke as f64).min(1.0)));
        faktor.extend(p.lauf(&x).iter().map(|v| db((*v as f64 / x[0] as f64).abs())));
    }
    let groesster = faktor.windows(2).fold(0.0f64, |m, w| m.max((w[1] - w[0]).abs()));
    (groesster, (faktor[faktor.len() - 1] - faktor[0]).abs() / bloecke as f64)
}

#[test]
fn parameterfahrten_ohne_zipper() {
    for (name, id) in [
        ("Schwelle", komp_param::SCHWELLE),
        ("Ratio", komp_param::RATIO),
        ("Knie", komp_param::KNEE),
        ("Make-up", komp_param::MAKEUP),
        ("Mix", komp_param::MIX),
        ("Eingang", komp_param::EINGANG),
        ("Ausgang", komp_param::AUSGANG),
        ("Limiter Schwelle", komp_param::LIMITER_SCHWELLE),
    ] {
        let mut e = einstellung(KompTyp::Master);
        (e.schwelle_db, e.ratio, e.attack_ms, e.release_ms) = (-30.0, 4.0, 1.0, 20.0);
        match id {
            komp_param::MIX => e.makeup_db = 12.0,
            komp_param::KNEE => e.schwelle_db = -12.0,
            komp_param::LIMITER_SCHWELLE => (e.ratio, e.limiter, e.eingang_db) = (1.0, true, 15.0),
            _ => {}
        }
        let (groesster, je_block) = fahrt(id, &e, 0.5);
        assert!(je_block > 0.003, "{name}: die Fahrt ändert den Pegel ({je_block:.5} dB je Block)");
        // Eine ungeglättete Fahrt spränge an jeder Blockgrenze um `je_block`. Geglättet verteilt
        // sich das auf die Samples des Blocks.
        assert!(groesster < 0.15 * je_block.max(0.02), "{name}: größter Sprung {groesster:.5} dB je Sample bei {je_block:.5} dB je Block");
    }
}

#[test]
fn umschalten_ohne_knacken() {
    // Knack-Maß: größte Änderung des Ausgangs zwischen zwei Samples in den 100 ms nach dem
    // Umschalten, bezogen auf die größte Änderung des eingeschwungenen Signals davor und danach
    let mut e = einstellung(KompTyp::Klar);
    (e.schwelle_db, e.ratio, e.attack_ms, e.release_ms) = (-30.0, 4.0, 5.0, 100.0);
    let mut p = Pruefling::neu(&e);
    p.block = 64;
    let x = sinus(100.0, -6.0, 2 * 4800);
    let steilheit = |y: &[f32]| y.windows(2).fold(0.0f64, |m, w| m.max((w[1] as f64 - w[0] as f64).abs()));
    let knack = |p: &mut Pruefling, id: u32, wert: f64| {
        let vorher = steilheit(&p.lauf(&x)[4800..]);
        p.setzen(id, wert);
        let y = p.lauf(&x);
        let nachher = steilheit(&p.lauf(&x)[4800..]);
        db(steilheit(&y[..4800]) / vorher.max(nachher).max(1.0e-9))
    };
    for _ in 0..2 {
        for typ in KompTyp::ALLE {
            let k = knack(&mut p, komp_param::TYP, typ as u8 as f64);
            assert!(k < 1.0, "Wechsel auf {typ:?}: Knack-Maß {k:.2} dB");
        }
        // auch quer (nicht nur der Reihe nach)
        for typ in [KompTyp::Opto, KompTyp::Master, KompTyp::Pumpen, KompTyp::Klassik, KompTyp::Gesang, KompTyp::Klar] {
            let k = knack(&mut p, komp_param::TYP, typ as u8 as f64);
            assert!(k < 1.0, "Wechsel auf {typ:?}: Knack-Maß {k:.2} dB");
        }
    }
    for (name, id, wert) in [
        ("Limiter an", komp_param::LIMITER, 1.0),
        ("Verzerrung Weich", komp_param::VERZERRUNG, 1.0),
        ("Verzerrung Clip", komp_param::VERZERRUNG, 3.0),
        ("Verzerrung aus", komp_param::VERZERRUNG, 0.0),
        ("Limiter aus", komp_param::LIMITER, 0.0),
        ("Messart RMS", komp_param::MESSART, 1.0),
        ("Messart Peak", komp_param::MESSART, 0.0),
        ("Auto Gain 0 dB", komp_param::AUTO_GAIN, 1.0),
        ("Auto Gain aus", komp_param::AUTO_GAIN, 0.0),
        ("Release automatisch", komp_param::AUTO_RELEASE, 1.0),
        ("Erkennung Summe", komp_param::ERKENNUNG, 1.0),
        ("Sidechain-Filter an", komp_param::SC_FILTER, 1.0),
        ("Sidechain-Filter Tiefpass", komp_param::SC_FILTER_TYP, 0.0),
        ("Abhören an", komp_param::ABHOEREN, 1.0),
        ("Abhören aus", komp_param::ABHOEREN, 0.0),
        ("Sidechain-Filter aus", komp_param::SC_FILTER, 0.0),
    ] {
        let k = knack(&mut p, id, wert);
        assert!(k < 1.0, "{name}: Knack-Maß {k:.2} dB");
    }
}

#[test]
fn stille_laesst_nichts_zurueck() {
    // 1 s laut, dann Stille: der Ausgang ist nach kurzer Zeit exakt 0, die Anzeige geht auf 0
    // zurück, und das auch ohne FTZ/DAZ (die Zustände rasten selbst ein)
    for typ in KompTyp::ALLE {
        let mut e = einstellung(typ);
        (e.schwelle_db, e.ratio, e.release_ms, e.limiter, e.verzerrung, e.sc_filter, e.mix) = (-40.0, 8.0, 50.0, true, Verzerrung::Weich, true, 0.7);
        let geraet = EigenGeraet::Kompressor(e);
        let geteilt = osynth_geraete::Geteilt::neu(&geraet);
        let mut inst = osynth_geraete::Instanz::neu(geteilt.clone(), SR, 512);
        let laut = musik(48_000, 0.0);
        let mut letzter_ungleich_null = 0usize;
        for block in 0..(8 * 48_000 / 512) {
            let mut l = [0.0f32; 512];
            if block < 48_000 / 512 {
                l.copy_from_slice(&laut[block * 512..block * 512 + 512]);
            }
            let mut r = l;
            // bewusst ohne `Schutz`
            inst.prozess(&mut l, &mut r, None);
            assert!(l.iter().chain(r.iter()).all(|v| v.is_finite()));
            if block >= 48_000 / 512 && l.iter().chain(r.iter()).any(|v| *v != 0.0) {
                letzter_ungleich_null = (block - 48_000 / 512 + 1) * 512;
            }
        }
        assert!(letzter_ungleich_null < 9600, "{typ:?}: Ausgang erst nach {letzter_ungleich_null} Samples Stille exakt 0");
        assert_eq!(geteilt.anzeige.minderung_db.lesen(), 0.0, "{typ:?}: Pegelminderung zurück auf 0");
    }
}

#[test]
fn nan_am_eingang_vergiftet_den_kompressor_nicht() {
    let mut e = einstellung(KompTyp::Punch);
    (e.schwelle_db, e.limiter, e.sc_filter) = (-30.0, true, true);
    let mut p = Pruefling::neu(&e);
    let mut x = sinus(1000.0, -6.0, 4800);
    x[100] = f32::NAN;
    x[101] = f32::INFINITY;
    p.lauf(&x);
    let y = p.lauf(&sinus(1000.0, -6.0, 9600));
    assert!(y[4800..].iter().all(|v| v.is_finite()) && spitze(&y[4800..]) > 0.01, "nach NaN wieder ein gültiges Signal");
}

#[test]
fn latenz_ist_null() {
    for typ in KompTyp::ALLE {
        for v in Verzerrung::ALLE {
            let mut e = einstellung(typ);
            (e.verzerrung, e.limiter, e.sc_filter) = (v, true, true);
            assert_eq!(osynth_geraete::latenz(&EigenGeraet::Kompressor(e.clone()), SR), 0);
            assert_eq!(Pruefling::neu(&e).inst.latenz(), 0);
        }
        // ein Impuls kommt im selben Sample an (0 Samples Latenz): bei jedem Stil bitgleich
        // (kein Stil färbt, OSY-62).
        let mut e = einstellung(typ);
        let mut x = vec![0.0f32; 512];
        x[7] = 0.001;
        let y = Pruefling::neu(&e).lauf(&x);
        assert_eq!(rest_db(&x, &y), None, "{typ:?}: Impuls unverändert an derselben Stelle");
        (e.schwelle_db, e.ratio, e.attack_ms) = (-30.0, 8.0, 0.0);
        x[7] = 0.9;
        let y = Pruefling::neu(&e).lauf(&x);
        let wo = y.iter().enumerate().fold((0, 0.0f32), |(wi, wv), (i, v)| if v.abs() > wv { (i, v.abs()) } else { (wi, wv) }).0;
        assert_eq!(wo, 7, "{typ:?}: Impuls an derselben Stelle");
        assert!(y[..7].iter().all(|v| *v == 0.0), "{typ:?}: nichts vor dem Impuls");
        assert!(y.iter().enumerate().all(|(i, v)| i == 7 || (v.abs() as f64) < 1.0e-9), "{typ:?}: nichts nach dem Impuls");
    }
}

#[test]
fn anzeige_minderung_und_detektor() {
    let mut e = einstellung(KompTyp::Master);
    (e.schwelle_db, e.ratio, e.knee, e.release_ms) = (-20.0, 4.0, 0.0, 200.0);
    let mut p = Pruefling::neu(&e);
    let az = &p.geteilt.clone().anzeige;
    assert_eq!(az.minderung_db.lesen(), 0.0);
    p.lauf(&sinus(1000.0, -8.0, 48_000));
    assert!((az.minderung_db.lesen() - 9.0).abs() < 0.05, "Minderung im Augenblick {}", az.minderung_db.lesen());
    assert!((az.detektor_db.lesen() + 8.0).abs() < 0.05, "Detektorpegel {}", az.detektor_db.lesen());
    assert!((az.minderung_max_db.tauschen(0.0) - 9.0).abs() < 0.2);
    // RMS (nur im Stil Klar wählbar): der Detektor zeigt den Effektivwert
    p.setzen(komp_param::TYP, KompTyp::Klar as u8 as f64);
    p.setzen(komp_param::MESSART, 1.0);
    p.lauf(&sinus(1000.0, -8.0, 48_000));
    assert!((az.detektor_db.lesen() + 11.01).abs() < 0.05, "RMS-Pegel {}", az.detektor_db.lesen());
    // nach dem Ton: Minderung läuft zurück, der Höchstwert bleibt bis zum Lesen stehen
    az.minderung_max_db.tauschen(0.0);
    p.lauf(&sinus(1000.0, -8.0, 4800));
    p.lauf(&vec![0.0; 6 * 48_000]);
    assert_eq!(az.minderung_db.lesen(), 0.0);
    assert!(az.minderung_max_db.lesen() > 5.0);
}

#[test]
fn einrasten_zuruecksetzen_und_blockgroesse() {
    // neue Instanz: die Werte gelten ab dem ersten Sample (keine Fahrt vom Standard aus)
    let mut e = einstellung(KompTyp::Master);
    (e.ratio, e.makeup_db, e.ausgang_db, e.eingang_db) = (1.0, 6.0, -3.0, 2.0);
    let y = Pruefling::neu(&e).lauf(&[0.1; 16]);
    for v in &y {
        assert!((*v as f64 - 0.1 * linear(5.0)).abs() < 1e-7, "erstes Sample schon am Ziel: {v}");
    }
    // Blockgröße: dasselbe Ergebnis, Bit für Bit
    let x = musik(24_000, -3.0);
    for typ in [KompTyp::Master, KompTyp::Punch, KompTyp::Opto] {
        let mut e = einstellung(typ);
        (e.schwelle_db, e.ratio, e.limiter, e.verzerrung, e.mix, e.sc_filter) = (-30.0, 6.0, true, Verzerrung::Hart, 0.8, true);
        let mut bezug: Option<Vec<f32>> = None;
        for block in [1usize, 64, 333, 1024] {
            let mut p = Pruefling::neu(&e);
            p.block = block;
            let y = p.lauf(&x);
            if let Some(b) = &bezug {
                assert_eq!(rest_db(b, &y), None, "{typ:?}: Blockgröße {block} ändert das Ergebnis");
            } else {
                bezug = Some(y);
            }
        }
    }
    // zuruecksetzen: der Zustand ist weg, die Einstellungen bleiben
    let mut e = einstellung(KompTyp::Master);
    (e.schwelle_db, e.ratio, e.release_ms, e.makeup_db) = (-30.0, 8.0, 5000.0, 3.0);
    let mut p = Pruefling::neu(&e);
    p.lauf(&sinus(1000.0, 0.0, 48_000));
    assert!(p.geteilt.anzeige.minderung_db.lesen() > 20.0);
    p.inst.zuruecksetzen();
    let y = p.lauf(&[0.001; 64]);
    assert!((y[0] as f64 - 0.001 * linear(3.0)).abs() < 1e-9, "nach dem Zurücksetzen keine Minderung mehr, Make-up bleibt");
}

#[test]
fn andere_abtastraten() {
    for sr in [44_100.0, 96_000.0] {
        for typ in [KompTyp::Master, KompTyp::Klassik, KompTyp::Punch] {
            let mut e_flach = einstellung(typ);
            e_flach.ratio = 1.0;
            let x_f = sinus_bei(1000.0, -24.0, (1.0 * sr) as usize, sr);
            let y_f = Pruefling::bei(&e_flach, sr).lauf(&x_f);
            let voicing_1k = db(anteil(&y_f[(0.5 * sr) as usize..(0.9 * sr) as usize], 1000.0, sr)) + 24.0;

            let mut e = einstellung(typ);
            (e.schwelle_db, e.ratio, e.knee, e.attack_ms, e.release_ms) = (-30.0, 4.0, 0.0, 10.0, 200.0);
            let x = sinus_bei(1000.0, -10.0, (2.0 * sr) as usize, sr);
            let y = Pruefling::bei(&e, sr).lauf(&x);
            let teil = &y[(1.5 * sr) as usize..];
            let ist = db(anteil(&teil[..(0.4 * sr) as usize], 1000.0, sr)) - voicing_1k;
            let det = detektor_pegel(&e, -10.0);
            let soll = -10.0 - (det - kennlinie_db(&e, det));
            let tol = if typ == KompTyp::Master { 0.05 } else { 0.25 };
            assert!((ist - soll).abs() < tol, "{typ:?} bei {sr} Hz: {ist:.3} statt {soll:.3}");
        }
        // Zeiten hängen nicht von der Abtastrate ab: Gleichsignal-Sprung, Attack 10 ms
        let mut e = einstellung(KompTyp::Master);
        (e.schwelle_db, e.ratio, e.knee, e.attack_ms, e.release_ms) = (-40.0, 4.0, 0.0, 10.0, 100.0);
        let n = (0.2 * sr) as usize;
        let x: Vec<f32> = (0..2 * n).map(|i| if i < n { 0.001 } else { 0.1 }).collect();
        let y = Pruefling::bei(&e, sr).lauf(&x);
        let g = faktor_db(&x, &y);
        let ende = g[2 * n - 1];
        let wo = erreicht(&g, n, 0.632 * ende, true).unwrap();
        let ms = (wo - n) as f64 / sr * 1000.0;
        // (der Sprung eines Gleichsignals schwingt im Detektor über, darum etwas schneller
        // als mit dem Tonsprung der Zeitmessung)
        assert!((ms - 9.0).abs() < 1.5, "Attack bei {sr} Hz: {ms:.2} ms");
    }
}

#[test]
fn regler_ohne_wirkung_aendern_nichts() {
    let x = musik(N, -3.0);
    // Knie bei festen Knien
    for typ in [KompTyp::Klassik, KompTyp::Gesang] {
        let mut e = einstellung(typ);
        (e.schwelle_db, e.ratio, e.knee) = (-30.0, 4.0, 0.0);
        let a = Pruefling::neu(&e).lauf(&x);
        e.knee = 1.0;
        let b = Pruefling::neu(&e).lauf(&x);
        assert_eq!(rest_db(&a, &b), None, "{typ:?}: Knie wirkt nicht");
        assert!(!regler_verfuegbar(typ, komp_param::KNEE));
    }
    // Messart bei allen außer Klar
    for typ in KompTyp::ALLE {
        let mut e = einstellung(typ);
        (e.schwelle_db, e.ratio) = (-30.0, 4.0);
        let a = Pruefling::neu(&e).lauf(&x);
        e.messart = Messart::Rms;
        let b = Pruefling::neu(&e).lauf(&x);
        assert_eq!(rest_db(&a, &b).is_none(), typ != KompTyp::Klar, "{typ:?}: Messart");
        assert_eq!(regler_verfuegbar(typ, komp_param::MESSART), typ == KompTyp::Klar);
    }
    // Gain des Sidechain-Filters wirkt nur bei Glocke und Höhen-Shelf
    for typ in ScFilterTyp::ALLE {
        let mut e = einstellung(KompTyp::Master);
        (e.schwelle_db, e.ratio, e.sc_filter, e.sc_filter_typ, e.sc_frequenz) = (-30.0, 4.0, true, typ, 800.0);
        let a = Pruefling::neu(&e).lauf(&x);
        e.sc_gain_db = 12.0;
        let b = Pruefling::neu(&e).lauf(&x);
        assert_eq!(rest_db(&a, &b).is_some(), matches!(typ, ScFilterTyp::Glocke | ScFilterTyp::HoehenRegal), "{typ:?}: Gain");
    }
}
