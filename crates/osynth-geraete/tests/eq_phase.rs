//! Phasenmodi des Kanal-EQ (OSY-59): Latenz, Betrag und Phase in „Natürliche Phase“ und
//! „Lineare Phase“, Vergleich mit den Messdaten des Vorbilds, Umgehen, Parameterfahrten,
//! Blockgrößen, Selbstheilung. Alles am echten Gerät über `Instanz::prozess`.
mod eq_hilfe;
use eq_hilfe::*;
use osynth_geraete::eq::soll::{self, Komplex};
use osynth_geraete::{Geteilt, Instanz};
use osynth_modell::{EigenGeraet, EqAufloesung, EqBand, EqEinstellung, EqKanal, EqPhasenmodus, EqTyp, eq_param};
use std::f64::consts::PI;
use std::sync::atomic::Ordering;

const Q0: f64 = std::f64::consts::FRAC_1_SQRT_2;

fn mit_modus(baender: &[EqBand], modus: EqPhasenmodus, aufloesung: EqAufloesung) -> EqEinstellung {
    EqEinstellung { phasenmodus: modus, aufloesung, ..eq(baender) }
}

/// Komplexe Antwort bei den Frequenzen `f`, die gemeldete Latenz herausgerechnet.
fn antwort(e: &EqEinstellung, fs: f64, n: usize, f: &[f64]) -> Vec<Komplex> {
    let lat = e.latenz(fs);
    let (h, _) = impulsantwort(e, fs, n + lat, 1.0, 1.0);
    f.iter()
        .map(|f| {
            let w = 2.0 * PI * f / fs;
            let (mut re, mut im) = (0.0, 0.0);
            for (i, v) in h.iter().enumerate().skip(lat.saturating_sub(n)) {
                let t = i as f64 - lat as f64;
                re += *v as f64 * (w * t).cos();
                im -= *v as f64 * (w * t).sin();
            }
            Komplex::neu(re, im)
        })
        .collect()
}

fn grad(a: Komplex, b: Komplex) -> f64 {
    let d = (a.phase() - b.phase()).to_degrees().rem_euclid(360.0);
    d.min(360.0 - d)
}

#[test]
fn latenz_ist_gemeldet_und_sample_genau() {
    use EqAufloesung::*;
    use EqPhasenmodus::*;
    let b = band(EqTyp::Glocke, 1000.0, 6.0, 1.0, 12);
    for (fs, modus, aufl, soll) in [
        (48_000.0, OhneLatenz, Mittel, 0usize),
        (48_000.0, Natuerlich, Mittel, 320),
        (44_100.0, Natuerlich, Maximal, 320),
        (96_000.0, Natuerlich, Mittel, 320),
        (48_000.0, Linear, Niedrig, 3072),
        (48_000.0, Linear, Mittel, 5120),
        (44_100.0, Linear, Hoch, 9216),
        (48_000.0, Linear, SehrHoch, 17_408),
        (48_000.0, Linear, Maximal, 66_560),
        (96_000.0, Linear, Mittel, 10_240),
    ] {
        let e = mit_modus(&[b.clone()], modus, aufl);
        let g = EigenGeraet::KanalEq(e.clone());
        let inst = Instanz::neu(Geteilt::neu(&g), fs, BLOCK);
        assert_eq!((osynth_geraete::latenz(&g, fs), inst.latenz()), (soll, soll), "{modus:?} {aufl:?} bei {fs}");
        // Die Spitze der Impulsantwort einer Glocke liegt genau bei der Latenz (wie beim Vorbild)
        let (h, hr) = impulsantwort(&e, fs, soll + 2048, 1.0, 1.0);
        let spitze = (0..h.len()).max_by(|a, b| h[*a].abs().total_cmp(&h[*b].abs())).unwrap();
        assert_eq!(spitze, soll, "{modus:?} {aufl:?} bei {fs}");
        assert_eq!(h, hr);
        // ohne Band: reine Verzögerung, Bit für Bit
        let leer = mit_modus(&[], modus, aufl);
        let (h, _) = impulsantwort(&leer, fs, soll + 64, 0.37, -0.2);
        for (i, v) in h.iter().enumerate() {
            assert_eq!(*v, if i == soll { 0.37 } else { 0.0 }, "{modus:?} {aufl:?}: Sample {i}");
        }
    }
}

#[test]
fn natuerliche_phase_trifft_betrag_und_phase_des_vorbilds() {
    use EqTyp::*;
    for fs in [44_100.0f64, 48_000.0, 96_000.0] {
        for (typ, f0, gain, q, flanke) in [
            (Glocke, 10_000.0, 6.0, Q0, 12),
            (Glocke, 18_000.0, 6.0, Q0, 12),
            (Glocke, 1000.0, -12.0, 4.0, 12),
            (Glocke, 4000.0, 9.0, 2.0, 48),
            (Tiefpass, 8000.0, 0.0, Q0, 24),
            (Tiefpass, 16_000.0, 0.0, 1.5, 12),
            (Hochpass, 100.0, 0.0, Q0, 24),
            (HoehenRegal, 16_000.0, 6.0, Q0, 12),
            (TiefenRegal, 300.0, -6.0, 1.0, 18),
            (KippRegal, 2000.0, 4.0, Q0, 12),
            (FlachKippe, 1000.0, 6.0, 1.0, 12),
            (Allpass, 1000.0, 0.0, Q0, 12),
            (Allpass, 6000.0, 0.0, 2.0, 24),
            (Kerbe, 9000.0, 0.0, 4.0, 12),
            (Bandpass, 12_000.0, 0.0, 2.0, 24),
        ] {
            let b = band(typ, f0, gain, q, flanke);
            let e = mit_modus(&[b.clone()], EqPhasenmodus::Natuerlich, EqAufloesung::Mittel);
            // (M) wie am Vorbild gemessen: bis 0,96 · halbe Abtastrate; geprüft bis 0,95 und 20 kHz
            let bis = (0.95 * 0.5 * fs).min(20_000.0);
            let f: Vec<f64> = (0..160).map(|i| 20.0 * (bis / 20.0f64).powf(i as f64 / 159.0)).collect();
            let ist = antwort(&e, fs, laenge(&b, fs).max(1 << 14), &f);
            let (mut max_db, mut max_grad) = (0.0f64, 0.0f64);
            for (f, h) in f.iter().zip(&ist) {
                let s = soll::band_antwort(&b, gain, *f);
                if s.db() > -70.0 {
                    max_db = max_db.max((h.db() - s.db()).abs());
                    max_grad = max_grad.max(grad(*h, s));
                }
            }
            assert!(max_db < 0.03 && max_grad < 0.3, "{typ:?} {f0} Hz {gain} dB Q {q} {flanke} bei {fs}: {max_db:.4} dB, {max_grad:.3}° neben dem analogen Vorbild");
        }
    }
}

#[test]
fn ohne_latenz_weicht_die_phase_nahe_nyquist_ab_natuerliche_phase_nicht() {
    // Das ist der Unterschied der beiden Modi: derselbe Betrag, aber ohne Latenz ist die Phase
    // die eines digitalen minimalphasigen Filters (bei 20 kHz rund 13° neben dem Vorbild).
    let b = band(EqTyp::Glocke, 10_000.0, 6.0, Q0, 12);
    let f = [5000.0, 15_000.0, 20_000.0];
    let s: Vec<Komplex> = f.iter().map(|f| soll::band_antwort(&b, 6.0, *f)).collect();
    let ohne = antwort(&mit_modus(&[b.clone()], EqPhasenmodus::OhneLatenz, EqAufloesung::Mittel), 48_000.0, 1 << 14, &f);
    let nat = antwort(&mit_modus(&[b.clone()], EqPhasenmodus::Natuerlich, EqAufloesung::Mittel), 48_000.0, 1 << 14, &f);
    for i in 0..3 {
        assert!((ohne[i].db() - s[i].db()).abs() < 0.01 && (nat[i].db() - s[i].db()).abs() < 0.01);
    }
    assert!(grad(ohne[2], s[2]) > 8.0 && grad(ohne[1], s[1]) > 4.0, "ohne Latenz: {:.2}° bei 20 kHz", grad(ohne[2], s[2]));
    assert!(grad(nat[2], s[2]) < 0.1 && grad(nat[1], s[1]) < 0.1, "natürliche Phase: {:.3}° bei 20 kHz", grad(nat[2], s[2]));
}

/// Eine Zahlenliste `"name": [ … ]` aus einer `daten.json` des Messplatzes.
fn liste(json: &str, name: &str) -> Vec<f64> {
    let rest = &json[json.find(&format!("\"{name}\"")).unwrap()..];
    rest[rest.find('[').unwrap() + 1..rest.find(']').unwrap()].split(',').map(|z| z.trim().parse::<f64>().unwrap()).collect()
}

fn referenz(fall: &str) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
    let pfad = format!("{}/../../docs/messungen/messplatz/q1-eq-filter-phase/referenz/{fall}/proq4/daten.json", env!("CARGO_MANIFEST_DIR"));
    let json = std::fs::read_to_string(&pfad).unwrap_or_else(|e| panic!("{pfad}: {e}"));
    (liste(&json, "frequenz_hz"), liste(&json, "betrag_db"), liste(&json, "phase_grad"))
}

#[test]
fn lineare_phase_deckt_sich_mit_dem_vorbild_in_jeder_aufloesung() {
    use EqAufloesung::*;
    // Tiefe, schmale Filter: Hier zeigt sich die endliche Kernlänge. Derselbe Kern (Betrag des
    // analogen Vorbilds, Hann-Fenster der gemessenen Länge) gibt dieselbe Kurve wie das Original.
    let glocke = band(EqTyp::Glocke, 100.0, 12.0, 4.0 * Q0, 12);
    let hochpass = band(EqTyp::Hochpass, 30.0, 0.0, Q0, 48);
    let tief = band(EqTyp::Hochpass, 100.0, 0.0, Q0, 24);
    for (b, name, grenze) in [(&glocke, "glocke_100hz_+12db_q4_12dbokt", 0.05), (&hochpass, "hochpass_30hz_q1_48dbokt", 0.25), (&tief, "hochpass_100hz_q1_24dbokt", 0.1)] {
        for (aufl, kurz) in [(Niedrig, "low"), (Mittel, "medium"), (Hoch, "high"), (SehrHoch, "veryhigh"), (Maximal, "maximum")] {
            let (f, db, phase) = referenz(&format!("{name}_lp_{kurz}"));
            let e = mit_modus(&[b.clone()], EqPhasenmodus::Linear, aufl);
            let punkte: Vec<usize> = (0..f.len()).filter(|i| f[*i] >= 15.0 && f[*i] <= 20_000.0 && db[*i] > -50.0).step_by(3).collect();
            let fr: Vec<f64> = punkte.iter().map(|i| f[*i]).collect();
            let ist = antwort(&e, 48_000.0, e.latenz(48_000.0), &fr);
            let (mut max_db, mut max_grad, mut wo) = (0.0f64, 0.0f64, 0.0);
            for (j, i) in punkte.iter().enumerate() {
                let d = (ist[j].db() - db[*i]).abs();
                if d > max_db {
                    (max_db, wo) = (d, f[*i]);
                }
                max_grad = max_grad.max(grad(ist[j], Komplex::neu(phase[*i].to_radians().cos(), phase[*i].to_radians().sin())));
            }
            assert!(max_db < grenze && max_grad < 0.5, "{name} {aufl:?}: {max_db:.4} dB (bei {wo:.0} Hz), {max_grad:.3}° neben dem Vorbild");
        }
    }
}

#[test]
fn lineare_phase_aendert_nur_den_betrag() {
    use EqTyp::*;
    for fs in [44_100.0f64, 96_000.0] {
        let baender = [band(Glocke, 2000.0, 8.0, 1.5, 24), band(HoehenRegal, 9000.0, -5.0, Q0, 12), band(Tiefpass, 15_000.0, 0.0, Q0, 48), band(Allpass, 800.0, 0.0, 2.0, 24)];
        let e = mit_modus(&baender, EqPhasenmodus::Linear, EqAufloesung::Mittel);
        let f: Vec<f64> = (0..120).map(|i| 200.0 * 100f64.powf(i as f64 / 119.0)).collect();
        let ist = antwort(&e, fs, e.latenz(fs), &f);
        for (f, h) in f.iter().zip(&ist) {
            // Soll: Produkt der Beträge; der Allpass wirkt nicht
            let s: f64 = baender.iter().map(|b| soll::band_db(b, b.gain_db, *f)).sum();
            if s > -60.0 {
                assert!((h.db() - s).abs() < 0.03, "{fs}, {f:.0} Hz: {:.4} statt {s:.4} dB", h.db());
                assert!(h.im.abs() < 1e-4 * h.betrag() && h.re > 0.0, "{fs}, {f:.0} Hz: Phase {:.4}°", h.phase().to_degrees());
            }
        }
        // symmetrische Impulsantwort um die Latenz
        let lat = e.latenz(fs);
        let (h, _) = impulsantwort(&e, fs, 2 * lat + 1, 1.0, 1.0);
        let spitze = h[lat].abs();
        for i in 1..lat.min(6000) {
            assert!((h[lat - i] - h[lat + i]).abs() < 2e-7 * spitze, "{fs}: Sample ±{i}");
        }
    }
}

#[test]
fn kanalwege_in_beiden_modi() {
    // Links, Rechts, Mitte, Seite zugleich. Soll: je Frequenz die 2×2-Matrix der Bänder in der
    // Reihenfolge ihrer Plätze, mit der komplexen Antwort des Vorbilds (Natürliche Phase) bzw.
    // ihrem Betrag (Lineare Phase).
    type Z = (f64, f64);
    let mal = |a: Z, b: Z| (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0);
    let mut baender = vec![band(EqTyp::Glocke, 500.0, 9.0, 2.0, 12), band(EqTyp::Glocke, 3000.0, -6.0, 2.0, 12), band(EqTyp::HoehenRegal, 6000.0, 5.0, Q0, 12), band(EqTyp::Glocke, 1200.0, 7.0, 3.0, 24)];
    baender[0].kanal = EqKanal::Links;
    baender[1].kanal = EqKanal::Rechts;
    baender[2].kanal = EqKanal::Mitte;
    baender[3].kanal = EqKanal::Seite;
    let fs = 48_000.0;
    for modus in [EqPhasenmodus::Natuerlich, EqPhasenmodus::Linear] {
        // hohe Auflösung: Die Spitze der Glocke bei 500 Hz ist sonst vom kurzen Kern verrundet
        let e = mit_modus(&baender, modus, EqAufloesung::Hoch);
        let lat = e.latenz(fs);
        let n = 2 * lat + 8192;
        // Eingang nur links bzw. nur rechts: vier Wege
        let (ll, rl) = impulsantwort(&e, fs, n, 1.0, 0.0);
        let (lr, rr) = impulsantwort(&e, fs, n, 0.0, 1.0);
        let wert = |h: &[f32], f: f64| -> Z {
            let w = 2.0 * PI * f / fs;
            let (mut re, mut im) = (0.0, 0.0);
            for (i, v) in h.iter().enumerate() {
                let t = i as f64 - lat as f64;
                re += *v as f64 * (w * t).cos();
                im -= *v as f64 * (w * t).sin();
            }
            (re, im)
        };
        const GRENZE_NP: f64 = 0.015;
        let mut groesster = 0.0f64;
        for f in [200.0, 500.0, 1200.0, 3000.0, 9000.0, 16_000.0] {
            // m[zeile][spalte]: Zeile = Ausgang, Spalte = Eingang
            let mut m: [[Z; 2]; 2] = [[(1.0, 0.0), (0.0, 0.0)], [(0.0, 0.0), (1.0, 0.0)]];
            for b in &baender {
                let h = soll::band_antwort(b, b.gain_db, f);
                let c: Z = if modus == EqPhasenmodus::Linear { (h.betrag(), 0.0) } else { (h.re, h.im) };
                match b.kanal {
                    EqKanal::Links => m[0] = [mal(m[0][0], c), mal(m[0][1], c)],
                    EqKanal::Rechts => m[1] = [mal(m[1][0], c), mal(m[1][1], c)],
                    k => {
                        let vz = if k == EqKanal::Mitte { 1.0 } else { -1.0 };
                        let h = (0.5 * (c.0 - 1.0), 0.5 * c.1);
                        for s in 0..2 {
                            let d = mal(h, (m[0][s].0 + vz * m[1][s].0, m[0][s].1 + vz * m[1][s].1));
                            m[0][s] = (m[0][s].0 + d.0, m[0][s].1 + d.1);
                            m[1][s] = (m[1][s].0 + vz * d.0, m[1][s].1 + vz * d.1);
                        }
                    }
                }
            }
            for (name, h, s) in [("LL", &ll, m[0][0]), ("RL", &rl, m[1][0]), ("LR", &lr, m[0][1]), ("RR", &rr, m[1][1])] {
                let x = wert(h, f);
                let d = (x.0 - s.0).hypot(x.1 - s.1);
                // Natürliche Phase: Bänder auf Links/Rechts und auf Mitte/Seite vertauschen
                // nicht; die Korrektur ist dort seit dem vierten Schritt eine Näherung, die
                // nie verstärkt (`phase::NATUERLICH_NIE_LAUTER`). Mit der früheren, genauen
                // Korrektur waren es hier 0,004; die wurde mit vielen Bändern beliebig laut.
                let grenze = if modus == EqPhasenmodus::Natuerlich { GRENZE_NP } else { 0.004 };
                groesster = groesster.max(d);
                assert!(d < grenze, "{modus:?} {name} bei {f}: {x:?} statt {s:?} ({d:.4})");
            }
        }
        println!("{modus:?}: größter Abstand {groesster:.4}");
    }
}

#[test]
fn umgehen_bleibt_latenzgleich() {
    for (modus, aufl) in [(EqPhasenmodus::Natuerlich, EqAufloesung::Mittel), (EqPhasenmodus::Linear, EqAufloesung::Niedrig)] {
        let e = mit_modus(&[band(EqTyp::Glocke, 1000.0, 6.0, 1.0, 12)], modus, aufl);
        let (g, mut inst) = instanz(&e, 48_000.0);
        let lat = inst.latenz();
        g.umgangen.store(true, Ordering::Relaxed);
        let n = lat + 4000;
        let x = rauschen(n, 0.5, 7);
        let (mut l, mut r) = (x.clone(), x.clone());
        // die Instanz war beim Anlegen noch nicht umgangen: erst ausblenden lassen
        durchlauf(&mut inst, &mut l, &mut r, None, 64);
        for i in lat + 1000..n {
            assert_eq!(l[i], x[i - lat], "{modus:?}: umgangen ist das Signal um die Latenz verzögert, Sample {i}");
        }
    }
}

#[test]
fn blockgroesse_aendert_das_ergebnis_nicht() {
    // Fahrten, An und Aus, ein dynamisches Band: bei jeder Blockgröße Bit für Bit dasselbe
    for (modus, aufl) in [(EqPhasenmodus::Natuerlich, EqAufloesung::Mittel), (EqPhasenmodus::Linear, EqAufloesung::Niedrig)] {
        let mut baender = vec![band(EqTyp::Glocke, 800.0, 6.0, 2.0, 12), band(EqTyp::HoehenRegal, 7000.0, 4.0, Q0, 12), band(EqTyp::Tiefpass, 12_000.0, 0.0, Q0, 24), band(EqTyp::Glocke, 3000.0, 0.0, 2.0, 12)];
        baender[3].dynamik_db = -9.0;
        baender[2].kanal = EqKanal::Mitte;
        let e0 = mit_modus(&baender, modus, aufl);
        let n = 30_000;
        let (xl, xr) = (rauschen(n, 0.4, 51), rauschen(n, 0.4, 52));
        let mut erster: Option<(Vec<f32>, Vec<f32>)> = None;
        for block in [1usize, 7, 64, 333, 512] {
            let (g, mut inst) = instanz(&e0, 48_000.0);
            let mut e = e0.clone();
            let (mut l, mut r) = (xl.clone(), xr.clone());
            let mut pos = 0;
            // Einstellungen ändern sich an festen Stellen im Signal
            while pos < n {
                let naechste = ((pos / 2000) + 1) * 2000;
                let bis = (pos + block).min(n).min(naechste);
                if pos % 2000 == 0 {
                    let t = (pos / 2000) as f64;
                    e.baender[0].gain_db = 6.0 * (0.9 * t).cos();
                    e.baender[1].frequenz = 7000.0 * 1.3f64.powf((0.7 * t).sin());
                    e.baender[2].an = (pos / 6000) % 2 == 0;
                    e.ausgang_db = -2.0 * (0.3 * t).sin();
                    g.abgleichen(&EigenGeraet::KanalEq(e.clone()));
                }
                inst.prozess(&mut l[pos..bis], &mut r[pos..bis], None);
                pos = bis;
            }
            assert!(l.iter().chain(&r).all(|v| v.is_finite()));
            match &erster {
                None => erster = Some((l, r)),
                Some((el, er)) => {
                    let ungleich = (0..n).find(|i| l[*i] != el[*i] || r[*i] != er[*i]);
                    assert_eq!(ungleich, None, "{modus:?}, Block {block}: weicht ab Sample {ungleich:?} ab");
                }
            }
        }
    }
}

#[test]
fn fahrten_und_umschalten_ohne_knacken() {
    // Ein Ton läuft, Gain, Frequenz und An/Aus ändern sich: Der Ausgang macht keine Sprünge,
    // und am Ende steht die neue Einstellung.
    let fs = 48_000.0;
    for (modus, aufl) in [(EqPhasenmodus::Natuerlich, EqAufloesung::Mittel), (EqPhasenmodus::Linear, EqAufloesung::Niedrig), (EqPhasenmodus::Linear, EqAufloesung::Mittel)] {
        let e0 = mit_modus(&[band(EqTyp::Glocke, 1000.0, 12.0, 1.0, 12), band(EqTyp::TiefenRegal, 200.0, 6.0, Q0, 12)], modus, aufl);
        let (g, mut inst) = instanz(&e0, fs);
        let lat = inst.latenz();
        let n = 4 * 48_000;
        let ton = |i: usize| (0.25 * (2.0 * PI * 1000.0 * i as f64 / fs).sin()) as f32;
        let mut l: Vec<f32> = (0..n).map(ton).collect();
        let mut r = l.clone();
        let mut e = e0.clone();
        let mut pos = 0;
        while pos < n {
            let bis = (pos + 128).min(n);
            let vorher = e.clone();
            match pos {
                48_000 => e.baender[0].gain_db = -12.0,
                72_000 => e.baender[0].an = false,
                96_000 => e.baender[0].an = true,
                120_000 => e.baender[0].frequenz = 3000.0,
                132_096 => {
                    e.baender.remove(1);
                }
                _ => {}
            }
            if e != vorher {
                g.abgleichen(&EigenGeraet::KanalEq(e.clone()));
            }
            inst.prozess(&mut l[pos..bis], &mut r[pos..bis], None);
            pos = bis;
        }
        // Ein 1-kHz-Ton mit höchstens +12 dB: von Sample zu Sample ändert er sich höchstens um
        // 2π·1000/48000 · Amplitude. Ein Knacken wäre ein größerer Schritt.
        let grenze = 2.0 * PI * 1000.0 / fs * 0.25 * 4.0 * 1.08;
        for i in lat + 2000..n {
            let d = (l[i] - l[i - 1]).abs() as f64;
            assert!(d < grenze, "{modus:?} {aufl:?}: Sprung {d:.4} bei Sample {i}");
            assert_eq!(l[i], r[i]);
        }
        // eingeschwungen am Ende: Glocke bei 3 kHz mit −12 dB, kein Shelf mehr
        let ende = &l[n - 4800..];
        let amp = ende.iter().fold(0.0f32, |m, v| m.max(v.abs())) as f64;
        let soll_db = soll::gesamt_db(&e, 1000.0);
        assert!((20.0 * (amp / 0.25).log10() - soll_db).abs() < 0.05, "{modus:?} {aufl:?}: am Ende {:.3} statt {soll_db:.3} dB", 20.0 * (amp / 0.25).log10());
    }
}

#[test]
fn modus_steht_fuer_die_lebensdauer_des_geraets_fest() {
    // Die Latenz darf sich an einem laufenden Gerät nicht ändern: Ein neuer Modus im Modell
    // ändert `osynth_geraete::latenz` (die Engine baut den Graphen neu), nicht das alte Gerät.
    let mut e = mit_modus(&[band(EqTyp::Glocke, 1000.0, 6.0, 1.0, 12)], EqPhasenmodus::Natuerlich, EqAufloesung::Mittel);
    let (g, mut inst) = instanz(&e, 48_000.0);
    assert_eq!(inst.latenz(), 320);
    e.phasenmodus = EqPhasenmodus::Linear;
    let geraet = EigenGeraet::KanalEq(e.clone());
    g.abgleichen(&geraet);
    let (mut l, mut r) = (vec![0.1f32; 4096], vec![0.1f32; 4096]);
    inst.prozess(&mut l, &mut r, None);
    inst.parameter_normiert(eq_param::PHASENMODUS, 0.0);
    inst.parameter_normiert(eq_param::AUFLOESUNG, 1.0);
    inst.prozess(&mut l, &mut r, None);
    assert_eq!(inst.latenz(), 320);
    assert_eq!(osynth_geraete::latenz(&geraet, 48_000.0), 5120);
    // ein neues Gerät mit denselben geteilten Werten hat den neuen Modus
    assert_eq!(Instanz::neu(g.clone(), 48_000.0, BLOCK).latenz(), 5120);
}

#[test]
fn nan_und_inf_heilen_in_beiden_modi() {
    for (modus, aufl) in [(EqPhasenmodus::Natuerlich, EqAufloesung::Mittel), (EqPhasenmodus::Linear, EqAufloesung::Niedrig)] {
        let e = mit_modus(&[band(EqTyp::Glocke, 1000.0, 6.0, 4.0, 12), band(EqTyp::Hochpass, 60.0, 0.0, Q0, 48)], modus, aufl);
        let (_g, mut inst) = instanz(&e, 48_000.0);
        let lat = inst.latenz();
        let mut l = rauschen(3 * lat + 20_000, 0.3, 3);
        let mut r = l.clone();
        l[500] = f32::NAN;
        r[700] = f32::INFINITY;
        l[701] = f32::NEG_INFINITY;
        durchlauf(&mut inst, &mut l, &mut r, None, 256);
        assert!(l.iter().chain(&r).all(|v| v.is_finite()), "{modus:?}: Ausgang endlich");
        let ende = &l[l.len() - 4000..];
        assert!(ende.iter().any(|v| v.abs() > 0.01), "{modus:?}: Signal kommt wieder durch");
    }
}

#[test]
fn dynamisches_band_wirkt_in_der_linearen_phase() {
    // Naht für die dynamischen Bänder: Der Versatz kommt über den Kernbau an. Eine Glocke bei
    // 1 kHz senkt um bis zu 12 dB ab, wenn der Ton lauter ist als die Schwelle.
    let fs = 48_000.0;
    let mut b = band(EqTyp::Glocke, 1000.0, 0.0, 2.0, 12);
    b.dynamik_db = -12.0;
    b.schwelle_auto = false;
    b.schwelle_db = -40.0;
    let e = mit_modus(&[b], EqPhasenmodus::Linear, EqAufloesung::Niedrig);
    let (g, mut inst) = instanz(&e, fs);
    let n = 96_000;
    let mut pegel = Vec::new();
    for amp in [0.001f32, 0.5] {
        let mut l: Vec<f32> = (0..n).map(|i| amp * (2.0 * PI * 1000.0 * i as f64 / fs).sin() as f32).collect();
        let mut r = l.clone();
        durchlauf(&mut inst, &mut l, &mut r, None, 256);
        let spitze = l[n - 4800..].iter().fold(0.0f32, |m, v| m.max(v.abs()));
        pegel.push(20.0 * (spitze / amp).log10());
    }
    assert!(pegel[0].abs() < 0.1, "leise: Band ruht ({:.2} dB)", pegel[0]);
    assert!(pegel[1] < -10.0 && pegel[1] > -12.5, "laut: Band senkt ab ({:.2} dB)", pegel[1]);
    assert!(g.anzeige.band_dyn_db[0].lesen() < -10.0);
}
