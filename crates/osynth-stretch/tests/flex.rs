//! Flex Time (OSY-55): Zeitabbildung, Klick-Test mit wechselndem Faktor, Drum-Loop mit
//! verschobenem Marker, Pegel an den Markern, Transientenerkennung. Alles offline.

use osynth_stretch::{
    FlexAbbildung, FlexMarker, FrameAbbildung, Stereo, StretchModus, Verfahren, rendern, rendern_flex, rendern_flex_mit,
    transienten,
};

const SR: u32 = 48_000;

fn wav(name: &str) -> Stereo {
    let pfad = format!("{}/../../material/{name}", env!("CARGO_MANIFEST_DIR"));
    let mut r = hound::WavReader::open(pfad).unwrap();
    let spec = r.spec();
    assert_eq!(spec.sample_rate, SR);
    let werte: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => r.samples::<f32>().map(Result::unwrap).collect(),
        hound::SampleFormat::Int => {
            let skala = (1i64 << (spec.bits_per_sample - 1)) as f32;
            r.samples::<i32>().map(|s| s.unwrap() as f32 / skala).collect()
        }
    };
    let c = spec.channels as usize;
    let l: Vec<f32> = werte.iter().step_by(c).copied().collect();
    let rr: Vec<f32> = if c > 1 { werte.iter().skip(1).step_by(c).copied().collect() } else { l.clone() };
    [l, rr]
}

fn m(q: f64, z: f64) -> FlexMarker {
    FlexMarker { quelle_s: q, ziel_s: z }
}

/// Klickzug: Einzel-Frame-Impulse an unregelmäßigen Stellen (Sekunden).
fn klicks(stellen: &[f64], sekunden: f64) -> Stereo {
    let mut v = vec![0.0f32; (sekunden * SR as f64) as usize];
    for &s in stellen {
        v[(s * SR as f64) as usize] = 0.9;
    }
    [v.clone(), v]
}

/// Lage des Energie-Maximums (über ±0,5 ms geglättet) im Fenster ±`fenster_s` um `soll` (Frames).
fn spitze(x: &[f32], soll: f64, fenster_s: f64) -> f64 {
    let g = (0.0005 * SR as f64) as isize;
    let f = (fenster_s * SR as f64) as isize;
    let mitte = soll.round() as isize;
    let e = |i: isize| -> f64 {
        (i - g..=i + g).map(|j| x.get(j.max(0) as usize).map(|&s| (s as f64).powi(2)).unwrap_or(0.0)).sum()
    };
    let mut best = (f64::MIN, 0isize);
    for lag in -f..=f {
        let v = e(mitte + lag);
        if v > best.0 {
            best = (v, lag);
        }
    }
    (mitte + best.1) as f64
}

#[test]
fn frame_abbildung() {
    let flex = FlexAbbildung::aus_markern(&[m(0.5, 0.5), m(1.0, 1.25), m(2.0, 2.0)]);
    let a = FrameAbbildung::neu(&flex, SR, 2.0, 3 * SR as usize);
    assert_eq!(a.punkte.len(), 5);
    assert_eq!(a.n_aus(), 6 * SR as usize, "Zeitfaktor 2, Ende verankert");
    assert!((a.ausgang(SR as f64) - 2.5 * SR as f64).abs() < 1e-6);
    for i in 0..300 {
        let e = i as f64 * 500.0;
        assert!((a.eingang(a.ausgang(e)) - e).abs() < 1e-6);
    }
    // Marker hinter dem Ende fallen als Stützpunkt weg, das Ende folgt der Abbildung
    let flex = FlexAbbildung::aus_markern(&[m(0.5, 0.6), m(5.0, 5.0)]);
    let a = FrameAbbildung::neu(&flex, SR, 1.0, SR as usize);
    assert_eq!(a.punkte.len(), 3);
    assert_eq!(a.n_aus(), (flex.ziel(1.0) * SR as f64).round() as usize, "wie die Abbildung im Modell (Oberfläche)");
}

#[test]
fn ohne_marker_wie_bisher() {
    let ein = wav("drums_120bpm.wav");
    let leer = FlexAbbildung::default();
    let nur_anker = FlexAbbildung::aus_markern(&[m(0.5, 0.5), m(1.0, 1.0)]);
    for modus in [StretchModus::Rhythmisch, StretchModus::Tonal] {
        assert_eq!(rendern_flex(&ein, SR, modus, 1.0, 0.0, &leer, &|| false).unwrap(), ein, "bitgleich");
        assert_eq!(rendern_flex(&ein, SR, modus, 1.0, 0.0, &nur_anker, &|| false).unwrap(), ein, "Anker allein ändern nichts");
    }
    let a = rendern_flex(&ein, SR, StretchModus::Rhythmisch, 1.2, 0.0, &nur_anker, &|| false).unwrap();
    let b = rendern(&ein, SR, StretchModus::Rhythmisch, 1.2, 0.0, &|| false).unwrap();
    assert_eq!(a, b, "Anker allein: genau das gewöhnliche Dehnen");
}

/// Klicks mit wechselndem Faktor: Jeder Klick liegt nach dem Rendern bei
/// Zeitfaktor × Abbildung(Stelle). Gemessen über beide Verfahren, drei Zeitfaktoren und
/// Tonhöhen, der mittlere Klick nach vorn und nach hinten verschoben.
#[test]
fn klicks_landen_an_der_zielstelle() {
    let stellen = [0.31, 0.62, 0.87, 1.21, 1.50, 1.83, 2.11, 2.47];
    let ein = klicks(&stellen, 3.0);
    let mut schlimmster = 0.0f64;
    for verfahren in [Verfahren::Signalsmith, Verfahren::RubberBand] {
        for (zf, ht) in [(1.0, 0.0), (1.25, 0.0), (0.8, 0.0), (1.0, -3.0), (1.1, 4.0)] {
            for verschub in [0.06, -0.08, 0.15] {
                // Anker an den Nachbarklicks, Marker auf dem Klick bei 1,21 s (kurz davor)
                let flex = FlexAbbildung::aus_markern(&[m(0.87 - 0.002, 0.87 - 0.002), m(1.21 - 0.002, 1.21 - 0.002 + verschub), m(1.50 - 0.002, 1.50 - 0.002)]);
                let aus = rendern_flex_mit(verfahren, &ein, SR, zf, ht, &flex, &|| false).unwrap();
                let abb = FrameAbbildung::neu(&flex, SR, zf, ein[0].len());
                assert_eq!(aus[0].len(), abb.n_aus());
                let mut fehler = Vec::new();
                for &s in &stellen {
                    let soll = abb.ausgang(s * SR as f64);
                    let ist = spitze(&aus[0], soll, 0.02);
                    fehler.push((ist - soll) / SR as f64 * 1000.0);
                }
                let max = fehler.iter().fold(0.0f64, |a, &b| a.max(b.abs()));
                eprintln!("{verfahren:?} zf {zf} ht {ht} verschub {verschub}: max {max:.2} ms {fehler:.2?}");
                // Toleranz: gewöhnliche Verschiebungen (Faktor 0,7 … 1,3) 2 ms, gemessen höchstens
                // 1,5 ms (Rubber Band mit +4 Halbtönen, davon 0,6 ms schon ohne Flex). Starkes Stauchen (150 ms auf 290 ms, Faktor 0,48) 5 ms, gemessen
                // Signalsmith 4,2 ms, Rubber Band 2,5 ms: Der Stretcher verschmiert einen Schlag
                // dort über seinen Block. Beides liegt unter der Schwelle, ab der zwei Schläge
                // als „Flam“ hörbar werden (etwa 10 ms), und weit unter jedem Rasterschritt
                // (1/64 bei 120 BPM = 31 ms).
                let grenze = if verschub == 0.15 { 5.0 } else { 2.0 };
                assert!(max <= grenze, "{verfahren:?} zf {zf} ht {ht} verschub {verschub}: {max:.2} ms > {grenze} ms");
                schlimmster = schlimmster.max(max);
            }
        }
    }
    eprintln!("schlimmster Fall {schlimmster:.2} ms");
}

/// Drum-Loop: Transient bei Schlag 2 (Snare, 0,5 s) um 30 ms nach hinten. Danach liegt der
/// Einsatz an der Zielstelle, alle anderen bleiben, und an den Markern springt der Pegel nicht.
/// Gemessen wird die Lage jedes Schlags: Die Hüllkurve des Anschlags im Original (Energie der
/// ersten Differenz, −5 … +25 ms um den Einsatz) wird im Ergebnis um die Zielstelle gesucht
/// (größte Korrelation, ±10 ms). Das misst den ganzen Anschlag, nicht nur seinen ersten
/// Anstieg, den der Stretcher etwas nach vorn verschmiert (Vorecho).
#[test]
fn drum_loop_marker_verschoben() {
    let ein = wav("drums_120bpm.wav");
    let tr = transienten(&ein, SR);
    let s = |f: usize| f as f64 / SR as f64;
    let i = tr.iter().position(|t| (s(t.frame) - 0.5).abs() < 0.01).expect("Snare bei 0,5 s");
    let (vor, mitte, nach) = (s(tr[i - 1].frame), s(tr[i].frame), s(tr[i + 1].frame));
    let flex = FlexAbbildung::aus_markern(&[m(vor, vor), m(mitte, mitte + 0.03), m(nach, nach)]);
    let mono = |x: &Stereo| -> Vec<f32> { x[0].iter().zip(&x[1]).map(|(a, b)| 0.5 * (a + b)).collect() };
    let orig = mono(&ein);
    // Toleranz 2 bzw. 3 ms wie im Klick-Test (gewöhnliches Dehnen ohne Flex liegt schon bei
    // ±0,6 ms), weit unter der Hörschwelle für einen „Flam“ (etwa 10 ms)
    for (modus, grenze) in [(StretchModus::Rhythmisch, 0.002), (StretchModus::Tonal, 0.003)] {
        let aus = rendern_flex(&ein, SR, modus, 1.0, 0.0, &flex, &|| false).unwrap();
        assert_eq!(aus[0].len(), ein[0].len(), "Ende verankert, Länge bleibt");
        let neu = mono(&aus);
        let mut max = 0.0f64;
        let mut gemessen = 0;
        let (h_orig, h_neu) = (anschlag_huelle(&orig), anschlag_huelle(&neu));
        for t in &tr {
            let o = t.frame;
            if o < SR as usize / 100 || o + SR as usize / 20 > orig.len() {
                continue;
            }
            let soll = flex.ziel(s(o));
            let d = lage(&h_orig, o, &h_neu, soll * SR as f64) / SR as f64;
            if (s(o) - mitte).abs() < 0.01 {
                eprintln!("{modus:?}: verschobener Schlag {:.4} s → {:.4} s, gemessen {:+.2} ms daneben", s(o), soll, d * 1000.0);
            }
            max = max.max(d.abs());
            gemessen += 1;
        }
        eprintln!("{modus:?}: {gemessen} Schläge, höchstens {:.2} ms neben der Zielstelle", max * 1000.0);
        assert!(gemessen >= tr.len() - 2, "zu wenige Schläge messbar: {gemessen} von {}", tr.len());
        assert!(max < grenze, "{modus:?}: Schlag {:.2} ms daneben", max * 1000.0);
        // Kein Knacks und keine Lücke an den Markern: Im Ergebnis springt der Pegel zwischen
        // zwei 1-ms-Fenstern (±24 ms um den Marker) höchstens 6 dB stärker als irgendwo im
        // selben Bereich des Originals, und das leiseste Fenster liegt höchstens 6 dB unter dem
        // leisesten des Originals. Gemessen: höchstens +3,2 dB (Rubber Band schärft die
        // Hi-Hat-Anschläge etwas); ein Knacks im Ausklang (um −40 dB) gäbe über 20 dB.
        let pegel = |x: &[f32], a: f64| -> Vec<f64> {
            let n = (0.001 * SR as f64) as usize;
            (-24..24)
                .map(|k| {
                    let von = ((a + k as f64 * 0.001) * SR as f64) as usize;
                    10.0 * ((von..von + n).map(|j| (x[j] as f64).powi(2)).sum::<f64>() / n as f64 + 1e-12).log10()
                })
                .collect()
        };
        let sprung = |v: &[f64]| v.windows(2).map(|p| (p[1] - p[0]).abs()).fold(0.0f64, f64::max);
        let tiefst = |v: &[f64]| v.iter().copied().fold(f64::MAX, f64::min);
        for grenze in [vor, mitte, nach] {
            let o = pegel(&orig, grenze);
            let n = pegel(&neu, flex.ziel(grenze));
            eprintln!(
                "{modus:?}: Marker bei {grenze:.3} s: größter Sprung {:.1} dB (Original {:.1}), leisestes Fenster {:.1} dB (Original {:.1})",
                sprung(&n), sprung(&o), tiefst(&n), tiefst(&o)
            );
            assert!(sprung(&n) <= sprung(&o) + 6.0, "Pegelsprung am Marker {grenze:.3} s");
            assert!(tiefst(&n) >= tiefst(&o) - 6.0, "Lücke am Marker {grenze:.3} s");
        }
    }
}

/// Energie der ersten Differenz, 0,25 ms geglättet (Hüllkurve der Anschläge).
fn anschlag_huelle(x: &[f32]) -> Vec<f64> {
    let w = 12;
    let d: Vec<f64> = std::iter::once(0.0).chain(x.windows(2).map(|p| (p[1] - p[0]) as f64)).collect();
    let mut summe = vec![0.0; d.len() + 1];
    for (i, v) in d.iter().enumerate() {
        summe[i + 1] = summe[i] + v * v;
    }
    (0..d.len()).map(|i| (summe[(i + w / 2).min(d.len())] - summe[i.saturating_sub(w / 2)]) / w as f64).collect()
}

/// Versatz (Frames) des Anschlags bei `o` im Original zu seiner Lage im Ergebnis um `soll`:
/// größte normierte Korrelation der Hüllkurven (−5 … +25 ms) im Bereich ±10 ms.
fn lage(h_orig: &[f64], o: usize, h_neu: &[f64], soll: f64) -> f64 {
    let ms = |v: f64| (v * SR as f64 / 1000.0) as isize;
    let muster: Vec<f64> = (-ms(5.0)..ms(25.0)).map(|k| h_orig[(o as isize + k) as usize].sqrt()).collect();
    let soll = soll.round() as isize;
    let mut best = (f64::MIN, 0isize);
    for lag in -ms(10.0)..=ms(10.0) {
        let mut sxy = 0.0;
        let mut syy = 0.0;
        for (j, k) in (-ms(5.0)..ms(25.0)).enumerate() {
            let y = h_neu.get((soll + lag + k).max(0) as usize).copied().unwrap_or(0.0).sqrt();
            sxy += muster[j] * y;
            syy += y * y;
        }
        let r = sxy / syy.sqrt().max(1e-12);
        if r > best.0 {
            best = (r, lag);
        }
    }
    best.1 as f64
}

/// Gehaltener Ton (Sinus 375 Hz, Periode genau 128 Frames) mit stark verschobenem Marker:
/// keine Lücke, kein Knacks. Prüft die Hüllkurve (RMS über 4 Perioden) und die größte
/// Differenz aufeinanderfolgender Samples.
#[test]
fn keine_luecke_im_gehaltenen_ton() {
    let n = 3 * SR as usize;
    let v: Vec<f32> = (0..n).map(|i| (0.5 * (std::f64::consts::TAU * i as f64 / 128.0).sin()) as f32).collect();
    let ein = [v.clone(), v];
    let flex = FlexAbbildung::aus_markern(&[m(1.0, 1.0), m(1.5, 1.8), m(2.0, 2.0)]);
    for modus in [StretchModus::Rhythmisch, StretchModus::Tonal] {
        let aus = rendern_flex(&ein, SR, modus, 1.0, 0.0, &flex, &|| false).unwrap();
        let w = 512;
        let mut min_rms = f64::MAX;
        let mut max_rms = 0.0f64;
        for a in (SR as usize / 2..(5 * SR as usize) / 2).step_by(w / 4) {
            let r = ((a..a + w).map(|j| (aus[0][j] as f64).powi(2)).sum::<f64>() / w as f64).sqrt();
            min_rms = min_rms.min(r);
            max_rms = max_rms.max(r);
        }
        let sprung = aus[0][SR as usize / 2..(5 * SR as usize) / 2].windows(2).map(|p| (p[1] - p[0]).abs()).fold(0.0f32, f32::max);
        let soll_rms = 0.5 / 2f64.sqrt();
        let db = |x: f64| 20.0 * (x / soll_rms).log10();
        eprintln!("{modus:?}: RMS {:.2} … {:.2} dB zum Original, größter Schritt {sprung:.4}", db(min_rms), db(max_rms));
        assert!(db(min_rms) > -1.5 && db(max_rms) < 1.5, "{modus:?}: Pegel schwankt {:.2} … {:.2} dB", db(min_rms), db(max_rms));
        // Amplitude 0,5, Periode 128: größter Schritt 0,5 × 2π / 128 ≈ 0,0245
        assert!(sprung < 0.035, "{modus:?}: Knacks, Schritt {sprung}");
    }
}

#[test]
fn abbrechen() {
    let ein = wav("drums_120bpm.wav");
    let flex = FlexAbbildung::aus_markern(&[m(0.5, 0.6)]);
    let zaehler = std::cell::Cell::new(0);
    for v in [Verfahren::Signalsmith, Verfahren::RubberBand] {
        zaehler.set(0);
        let r = rendern_flex_mit(v, &ein, SR, 1.0, 0.0, &flex, &|| {
            zaehler.set(zaehler.get() + 1);
            zaehler.get() > 3
        });
        assert!(r.is_none(), "{v:?} bricht ab");
    }
}

/// Transienten: synthetische Schläge (Rauschstöße mit Abklingen) an bekannten Stellen
/// werden auf ±1 ms gefunden, kurz vor dem Einsatz, und keine dazwischen.
#[test]
fn transienten_synthetisch() {
    let stellen = [0.1, 0.35, 0.52, 0.9, 1.234, 1.6];
    let n = 2 * SR as usize;
    let mut v = vec![0.0f32; n];
    let mut z = 7u32;
    for &s in &stellen {
        let a = (s * SR as f64) as usize;
        for j in 0..(0.12 * SR as f64) as usize {
            z = z.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let r = (z >> 16) as f32 / 32_768.0 - 1.0;
            v[a + j] += r * 0.6 * (-(j as f32) / (0.02 * SR as f32)).exp();
        }
    }
    let tr = transienten(&[v.clone(), v], SR);
    let gefunden: Vec<f64> = tr.iter().map(|t| t.frame as f64 / SR as f64).collect();
    assert_eq!(gefunden.len(), stellen.len(), "{gefunden:?}");
    for (g, s) in gefunden.iter().zip(stellen) {
        // kurz davor: höchstens 2 ms Anlauf plus 0,5 ms Luft
        assert!(*g <= s && s - g < 0.003, "Einsatz bei {s}, gefunden {g}");
    }
    assert!(tr.iter().all(|t| t.staerke > 0.0 && t.staerke <= 1.0));
    // Stille und zu kurz: keine
    assert!(transienten(&[vec![0.0; SR as usize], vec![0.0; SR as usize]], SR).is_empty());
    assert!(transienten(&[vec![0.5; 100], vec![0.5; 100]], SR).is_empty());
}

/// Drum-Loop (120 BPM, Sechzehntel-Raster 0,125 s): Jede gefundene Transiente liegt kurz vor
/// einer Sechzehntel, und Kick/Snare auf den Vierteln fehlen nicht.
#[test]
fn transienten_drum_loop() {
    let ein = wav("drums_120bpm.wav");
    let tr = transienten(&ein, SR);
    let s: Vec<f64> = tr.iter().map(|t| t.frame as f64 / SR as f64).collect();
    eprintln!("{} Transienten: {:.3?}", s.len(), s);
    for (x, t) in s.iter().zip(&tr) {
        // Kick und Snare kurz vor ihrer Sechzehntel (die Samples beginnen dort, 0,5 ms Luft
        // davor); leise Hi-Hats unter dem Ausklang eines Schlags bis 4 ms danach (ihr
        // Hochton-Anschlag setzt später ein)
        let raster = (x / 0.125).round() * 0.125;
        let spaet = if t.staerke >= 0.5 { 0.0005 } else { 0.004 };
        assert!(x - raster > -0.003 && x - raster < spaet, "Transiente {x:.4} s (Stärke {:.2}) liegt nicht am Sechzehntel-Raster", t.staerke);
    }
    // die Eins bei 0 s ist der Anfang des Samples (kein Einsatz messbar, wie in Logic)
    for v in 1..8 {
        let viertel = v as f64 * 0.5;
        assert!(s.iter().any(|x| (x - viertel).abs() < 0.004), "Viertel {viertel} s fehlt");
    }
}

/// Vorhalt für Rubber Band messen (`cargo test --release -p osynth-stretch --test flex
/// vorhalt_messen -- --ignored --nocapture`): je Vorhalt die größte Abweichung im Klick-Test.
#[test]
#[ignore]
fn vorhalt_messen() {
    let stellen = [0.31, 0.62, 0.87, 1.21, 1.50, 1.83, 2.11, 2.47];
    let ein = klicks(&stellen, 3.0);
    for vorhalt in [0.0, 1024.0, 1536.0, 1600.0, 1664.0, 1728.0, 2048.0, 3072.0] {
        let mut schlimmst = 0.0f64;
        for (zf, ht) in [(1.0, 0.0), (1.25, 0.0), (0.8, 0.0), (1.0, -3.0), (1.1, 4.0)] {
            for verschub in [0.06, -0.08, 0.15] {
                let flex = FlexAbbildung::aus_markern(&[m(0.868, 0.868), m(1.208, 1.208 + verschub), m(1.498, 1.498)]);
                let abb = FrameAbbildung::neu(&flex, SR, zf, ein[0].len());
                let aus = osynth_stretch::rubberband_vorhalt(&ein[0], SR, zf, ht, &flex, vorhalt);
                for &s in &stellen {
                    let soll = abb.ausgang(s * SR as f64);
                    schlimmst = schlimmst.max(((spitze(&aus, soll, 0.02) - soll) / 48.0).abs());
                }
            }
        }
        eprintln!("Vorhalt {vorhalt}: höchstens {schlimmst:.2} ms");
    }
}
