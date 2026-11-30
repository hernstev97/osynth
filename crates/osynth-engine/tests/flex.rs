//! Flex Time (OSY-55) in der Engine: Der Drum-Loop mit einem verschobenen Flex-Marker spielt
//! den Schlag an der Zielstelle, alle anderen bleiben, zusammen mit Projekttempo, Loop,
//! Blenden und Lautstärke; der Export ist bitgleich mit der Wiedergabe. Alles offline.
#![cfg(feature = "stretch")]
mod hilfe;
use hilfe::*;
use osynth_engine::{Engine, Export};
use osynth_modell::*;

fn drums() -> Vec<Vec<f32>> {
    let pfad = format!("{}/../../material/drums_120bpm.wav", env!("CARGO_MANIFEST_DIR"));
    let mut r = hound::WavReader::open(pfad).unwrap();
    let spec = r.spec();
    let skala = (1i64 << (spec.bits_per_sample - 1)) as f32;
    let werte: Vec<f32> = r.samples::<i32>().map(|s| s.unwrap() as f32 / skala).collect();
    let l: Vec<f32> = werte.iter().step_by(2).copied().collect();
    let rr: Vec<f32> = werte.iter().skip(1).step_by(2).copied().collect();
    vec![l, rr]
}

fn lesen(pfad: &std::path::Path) -> Vec<f32> {
    let mut r = hound::WavReader::open(pfad).unwrap();
    r.samples::<f32>().map(Result::unwrap).collect()
}

/// Energie der ersten Differenz, 0,25 ms geglättet (Hüllkurve der Anschläge).
fn huelle(x: &[f32]) -> Vec<f64> {
    let w = 12;
    let d: Vec<f64> = std::iter::once(0.0).chain(x.windows(2).map(|p| (p[1] - p[0]) as f64)).collect();
    let mut summe = vec![0.0; d.len() + 1];
    for (i, v) in d.iter().enumerate() {
        summe[i + 1] = summe[i] + v * v;
    }
    (0..d.len()).map(|i| ((summe[(i + w / 2).min(d.len())] - summe[i.saturating_sub(w / 2)]) / w as f64).sqrt()).collect()
}

/// Versatz in ms des Anschlags bei `o` (Original) zu seiner Lage im Ergebnis um `soll`
/// (größte normierte Korrelation der Hüllkurven −5 … +25 ms, die des Originals um `zf`
/// gedehnt wie der Clip; Suche ±10 ms).
fn versatz_ms(h_orig: &[f64], o: usize, h_aus: &[f64], soll: f64, zf: f64) -> f64 {
    let ms = |v: f64| (v * SR as f64 / 1000.0) as isize;
    let soll = soll.round() as isize;
    let mut best = (f64::MIN, 0isize);
    for lag in -ms(10.0)..=ms(10.0) {
        let (mut sxy, mut syy) = (0.0, 0.0);
        for k in -ms(5.0)..ms(25.0) {
            let x = h_orig[(o as f64 + k as f64 / zf).round() as usize];
            let y = h_aus.get((soll + lag + k).max(0) as usize).copied().unwrap_or(0.0);
            sxy += x * y;
            syy += y * y;
        }
        let r = sxy / syy.sqrt().max(1e-12);
        if r > best.0 {
            best = (r, lag);
        }
    }
    best.1 as f64 * 1000.0 / SR as f64
}

/// Projekt 100 BPM, Drum-Loop (120 BPM, folgt dem Tempo: Faktor 1,2) ab Schlag 1, zwei
/// Durchgänge als Loop, −6 dB, Einblende; Snare bei 0,5 s um 30 ms nach hinten, Anker an den
/// Nachbarschlägen.
fn projekt(modus: StretchModus, s: SampleVerweis, marker: &[FlexMarker]) -> Projekt {
    let mut p = Projekt::neu("Flex", 100.0);
    let t = p.spur_hinzufuegen("Drums", SpurArt::Audio);
    let mut a = AudioClip::neu(s);
    a.quell_tempo = Some(120.0);
    a.modus = modus;
    a.pegel_db = -6.0;
    a.einblenden = 0.25;
    a.flex = true;
    a.flex_marker = marker.to_vec();
    t.clip_hinzufuegen("Beat", 1.0, 16.0, ClipInhalt::Audio(a)).schleife = Some(Schleife { laenge: 8.0, versatz: 0.0 });
    p
}

#[test]
fn verschobener_marker_spielt_an_der_zielstelle_und_export_ist_bitgleich() {
    let d = ordner("flex");
    let roh = drums();
    let s = wav(&d, "drums.wav", &roh, SR);
    let mono: Vec<f32> = roh[0].iter().zip(&roh[1]).map(|(a, b)| 0.5 * (a + b)).collect();
    let tr = osynth_stretch::transienten(&[roh[0].clone(), roh[1].clone()], SR);
    let sek = |f: usize| f as f64 / SR as f64;
    let i = tr.iter().position(|t| (sek(t.frame) - 0.5).abs() < 0.01).expect("Snare bei 0,5 s");
    let (vor, mitte, nach) = (sek(tr[i - 1].frame), sek(tr[i].frame), sek(tr[i + 1].frame));
    let marker = [
        FlexMarker { quelle_s: vor, ziel_s: vor },
        FlexMarker { quelle_s: mitte, ziel_s: mitte + 0.03 },
        FlexMarker { quelle_s: nach, ziel_s: nach },
    ];
    let flex = FlexAbbildung::aus_markern(&marker);
    let h_orig = huelle(&mono);
    let spb = SR as f64 * 60.0 / 100.0; // Samples je Schlag bei 100 BPM
    let zf = 1.2;
    // Gemessen wird jeder Schlag mit und ohne Flex (sonst gleicher Clip): Ohne Flex zeigt die
    // Messung, was das gewöhnliche Dehnen auf 100 BPM schon verschiebt. Kräftige Schläge (Kick,
    // Snare, Achtel-Hats; Stärke ≥ 0,5) darf Flex daran höchstens 2 ms (Rhythmisch) bzw. 3 ms
    // (Tonal) ändern, die verschobene Snare eingeschlossen (Toleranz wie im Klick-Test in
    // osynth-stretch). Leise Sechzehntel-Hats unter dem Ausklang lassen sich nur auf etwa
    // ±2,5 ms messen (so streut schon das gewöhnliche Dehnen): für sie 4 ms.
    for (modus, grenze) in [(StretchModus::Rhythmisch, 2.0), (StretchModus::Tonal, 3.0)] {
        let p = projekt(modus, s.clone(), &marker);
        let n = (18.0 * spb) as usize;
        let mut ps = pruefstand(&d);
        starten(&mut ps, &p);
        let [l, r] = ps.rendern(n, 333);
        let aus: Vec<f32> = l.iter().zip(&r).map(|(a, b)| 0.5 * (a + b)).collect();
        let mut ohne = p.clone();
        if let ClipInhalt::Audio(a) = &mut ohne.spuren[0].clips[0].inhalt {
            a.flex = false;
        }
        let mut ps0 = pruefstand(&d);
        starten(&mut ps0, &ohne);
        let [l0, r0] = ps0.rendern(n, 333);
        let aus0: Vec<f32> = l0.iter().zip(&r0).map(|(a, b)| 0.5 * (a + b)).collect();
        let (h_aus, h_ohne) = (huelle(&aus), huelle(&aus0));
        let mut max = 0.0f64;
        let mut max_ohne = 0.0f64;
        for durchgang in 0..2 {
            for t in &tr {
                if t.frame < SR as usize / 100 || t.frame + SR as usize / 20 > mono.len() {
                    continue;
                }
                let anfang = spb * (1.0 + 8.0 * durchgang as f64);
                let soll = anfang + zf * flex.ziel(sek(t.frame)) * SR as f64;
                let soll_ohne = anfang + zf * t.frame as f64;
                if durchgang == 0 && soll_ohne < spb * 1.3 {
                    continue; // in der Einblende
                }
                let v = versatz_ms(&h_orig, t.frame, &h_aus, soll, zf);
                let v0 = versatz_ms(&h_orig, t.frame, &h_ohne, soll_ohne, zf);
                if (sek(t.frame) - mitte).abs() < 0.01 {
                    eprintln!("{modus:?} Durchgang {durchgang}: verschobene Snare {v:+.2} ms neben der Zielstelle (ohne Flex {v0:+.2} ms)");
                }
                let erlaubt = if t.staerke >= 0.5 { grenze } else { 4.0 };
                assert!(
                    (v - v0).abs() <= erlaubt,
                    "{modus:?} Durchgang {durchgang}: Schlag bei {:.4} s (Stärke {:.2}) {v:+.2} ms, ohne Flex {v0:+.2} ms",
                    sek(t.frame),
                    t.staerke
                );
                if t.staerke >= 0.5 {
                    max = max.max((v - v0).abs());
                }
                max_ohne = max_ohne.max(v0.abs());
            }
        }
        eprintln!("{modus:?}: Flex verschiebt die kräftigen Schläge höchstens {max:.2} ms gegen ihre Zielstelle (gewöhnliches Dehnen allein, alle Schläge: bis {max_ohne:.2} ms)");
        // Lautstärke folgt dem Clip-Pegel: Pegel der Snare (verschoben) gegen das Original
        let spitze = |x: &[f32], a: usize, b: usize| x[a..b].iter().fold(0.0f32, |m, v| m.max(v.abs()));
        let o = (mitte * SR as f64) as usize;
        let ziel = (spb + zf * flex.ziel(mitte) * SR as f64) as usize;
        let verhaeltnis = 20.0 * (spitze(&aus, ziel, ziel + 2400) / spitze(&mono, o, o + 2400)).log10();
        eprintln!("{modus:?}: Snare-Spitze {verhaeltnis:+.1} dB gegen das Original (Clip −6 dB)");
        assert!((verhaeltnis + 6.0).abs() < 2.0, "Pegel {verhaeltnis:.1} dB");
        // Ende des Clips still
        assert!(l[(17.0 * spb) as usize + 10..].iter().all(|&x| x == 0.0), "nach dem Clip still");

        // Export: bitgleich mit der Wiedergabe
        let ziel = d.join(format!("flex-{modus:?}.wav"));
        let e = Export { ziel: ziel.clone(), bereich: None, abtastrate: SR, bits: 32, ausklang_s: 0.0 };
        Engine::exportieren(&p, &Quelle(d.clone()), &e, &mut |_| {}).unwrap();
        let v = lesen(&ziel);
        assert_eq!(v.len(), 2 * (17.0 * spb) as usize, "bis zum Clipende");
        for k in 0..v.len() / 2 {
            assert_eq!((v[2 * k], v[2 * k + 1]), (l[k], r[k]), "{modus:?}: Export weicht bei Sample {k} ab");
        }
    }
}

/// Flex aus (Marker bleiben gespeichert) und Flex an mit reinen Ankern klingen genau wie
/// ohne Flex: bitgleich das Original bei Faktor 1.
#[test]
fn flex_aus_und_anker_aendern_nichts() {
    let d = ordner("flex-aus");
    let roh = drums();
    let s = wav(&d, "drums.wav", &roh, SR);
    for (an, marker) in [
        (false, vec![FlexMarker { quelle_s: 0.5, ziel_s: 0.55 }]),
        (true, vec![FlexMarker { quelle_s: 0.25, ziel_s: 0.25 }, FlexMarker { quelle_s: 0.5, ziel_s: 0.5 }]),
    ] {
        let mut p = Projekt::neu("Flex", 120.0);
        let t = p.spur_hinzufuegen("Drums", SpurArt::Audio);
        let mut a = AudioClip::neu(s.clone());
        a.quell_tempo = Some(120.0);
        a.ohne_kantenblende = true;
        a.flex = an;
        a.flex_marker = marker;
        t.clip_hinzufuegen("Beat", 1.0, 8.0, ClipInhalt::Audio(a));
        let mut ps = pruefstand(&d);
        starten(&mut ps, &p);
        let [l, r] = ps.rendern(24000 + roh[0].len(), 512);
        for k in 0..roh[0].len() {
            assert_eq!((l[24000 + k], r[24000 + k]), (roh[0][k], roh[1][k]), "Flex an: {an}, Sample {k}");
        }
    }
}

/// Während ein neuer Flex-Stand rendert, spielt der Clip mit dem bisherigen weiter (keine
/// Lücke), danach mit dem neuen.
#[test]
fn bisheriger_stand_spielt_waehrend_des_renderns() {
    let d = ordner("flex-ersatz");
    let roh = drums();
    let s = wav(&d, "drums.wav", &roh, SR);
    let marker = |z: f64| vec![FlexMarker { quelle_s: 0.25, ziel_s: 0.25 }, FlexMarker { quelle_s: 0.5, ziel_s: z }, FlexMarker { quelle_s: 0.75, ziel_s: 0.75 }];
    let mut p = projekt(StretchModus::Rhythmisch, s, &marker(0.52));
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    let a = ps.rendern(28800 * 3, 512);
    if let ClipInhalt::Audio(x) = &mut p.spuren[0].clips[0].inhalt {
        x.flex_marker = marker(0.48);
    }
    ps.projekt(&p);
    ps.pflegen();
    // sofort weiter: der alte Stand spielt (nicht still)
    let b = ps.rendern(28800 * 3, 512);
    let pegel = |x: &[f32]| (x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len() as f64).sqrt();
    assert!(pegel(&b[0]) > 0.5 * pegel(&a[0][28800 * 2..]), "Clip spielt während des Renderns weiter");
    ps.warten(std::time::Duration::from_secs(30)).unwrap();
    ps.pflegen();
}
