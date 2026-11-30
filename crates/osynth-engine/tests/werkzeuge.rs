//! Werkzeuge (OSY-54) in der Engine: Clip-Solo (Solo-Werkzeug) und echte Überblendung
//! (Blende-Werkzeug über die Grenze zweier Audioclips). Offline gerendert, nie hörbar.
mod hilfe;
use assert_no_alloc::{assert_no_alloc, violation_count};
use hilfe::*;
use osynth_engine::Befehl;
use osynth_modell::*;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

/// Mittelwert links über `[a, b)` Samples.
fn mittel(x: &[f32], a: usize, b: usize) -> f32 {
    x[a..b].iter().sum::<f32>() / (b - a) as f32
}

/// Solo-Werkzeug: Nur der gehaltene Clip klingt (andere Spuren und andere Clips derselben Spur
/// still), danach klingt wieder alles. Der Audio-Kern reserviert dabei nichts.
#[test]
fn clip_solo_nur_dieser_clip_ohne_reservierung() {
    let d = ordner("clip-solo");
    let a = wav(&d, "a.wav", &gleich(0.25, 0.25, 4.0), SR);
    let b = wav(&d, "b.wav", &gleich(0.5, 0.5, 4.0), SR);
    let mut p = Projekt::neu("Solo", 120.0);
    let s1 = p.spur_hinzufuegen("Eins", SpurArt::Audio);
    let ca = audio_clip(s1, a.clone(), 0.0, 4.0);
    // zweiter Clip derselben Spur, gleichzeitig: muss beim Solo von `ca` schweigen
    audio_clip(s1, a, 0.0, 4.0);
    let s2 = p.spur_hinzufuegen("Zwei", SpurArt::Audio);
    audio_clip(s2, b, 0.0, 4.0);
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    let mut l = vec![0f32; 256];
    let mut r = vec![0f32; 256];
    // einschwingen lassen, dann alles zusammen: 0,25 + 0,25 + 0,5
    for _ in 0..20 {
        ps.block(&mut l, &mut r);
    }
    assert!((mittel(&l, 0, 256) - 1.0).abs() < 0.01, "ohne Solo: {}", mittel(&l, 0, 256));

    let vorher = violation_count();
    ps.befehl(Befehl::ClipSolo { clip_id: Some(ca.clone()) });
    ps.projekt(&p);
    ps.pflegen();
    let mut letzte = 0.0;
    for i in 0..60 {
        assert_no_alloc(|| ps.block(&mut l, &mut r));
        if i % 10 == 0 {
            ps.pflegen();
        }
        letzte = mittel(&l, 0, 256);
    }
    assert!((letzte - 0.25).abs() < 0.01, "mit Clip-Solo: {letzte}");
    assert!((mittel(&r, 0, 256) - 0.25).abs() < 0.01);

    // Solo aufheben: alles klingt wieder
    ps.befehl(Befehl::ClipSolo { clip_id: None });
    ps.projekt(&p);
    ps.pflegen();
    for i in 0..60 {
        assert_no_alloc(|| ps.block(&mut l, &mut r));
        if i % 10 == 0 {
            ps.pflegen();
        }
    }
    assert!((mittel(&l, 0, 256) - 1.0).abs() < 0.01, "nach dem Solo: {}", mittel(&l, 0, 256));
    assert_eq!(violation_count() - vorher, 0, "Reservierungen im Audio-Kern beim Clip-Solo");
}

/// Das abgeleitete Projekt: nur der Clip klingt, Spur auf Solo, nichts anderes verändert.
#[test]
fn clip_solo_projekt_ableiten() {
    let d = ordner("clip-solo-projekt");
    let a = wav(&d, "a.wav", &gleich(0.1, 0.1, 1.0), SR);
    let mut p = Projekt::neu("Solo", 120.0);
    let bus = p.bus_hinzufuegen("Hall").id.clone();
    p.busse[0].kanal.solo = true;
    let s1 = p.spur_hinzufuegen("Eins", SpurArt::Audio);
    s1.kanal.stumm = true;
    let c1 = audio_clip(s1, a.clone(), 0.0, 2.0);
    s1.clips[0].stumm = true;
    let s2 = p.spur_hinzufuegen("Zwei", SpurArt::Audio);
    s2.kanal.solo = true;
    audio_clip(s2, a, 0.0, 2.0);
    let q = osynth_engine::clip_solo_projekt(&p, &c1);
    assert!(q.spuren[0].kanal.solo && !q.spuren[0].kanal.stumm);
    assert!(!q.spuren[0].clips[0].stumm, "der gehaltene Clip klingt, auch wenn er stumm war");
    assert!(!q.spuren[1].kanal.solo && q.spuren[1].clips[0].stumm);
    assert!(!q.bus(&bus).unwrap().kanal.solo);
    // unbekannter Clip: nichts ändern
    assert_eq!(osynth_engine::clip_solo_projekt(&p, "gibt-es-nicht"), p);
    // das Original bleibt unberührt
    assert!(p.spuren[0].clips[0].stumm);
}

/// Echte Überblendung: Der linke Clip klingt über sein Ende hinaus weiter, der rechte setzt vor
/// seinem Anfang ein (Audio aus dem Sample vor dem Versatz). Bei gleichem Signal bleibt der Pegel
/// über die Grenze gleich (lineare Überblendung, Summe 1). Ohne Überblendung (nur Aus- und
/// Einblende) fällt er an der Grenze auf null.
#[test]
fn ueberblendung_liest_ueber_die_grenze() {
    let d = ordner("ueberblendung");
    let s = wav(&d, "s.wav", &gleich(0.5, 0.5, 4.0), SR);
    // 120 BPM: ein Schlag = 0,5 s = 24000 Samples
    let spb = SR as usize / 2;
    let bau = |ueber: bool, luecke: f64| {
        let mut p = Projekt::neu("Blende", 120.0);
        let t = p.spur_hinzufuegen("A", SpurArt::Audio);
        let mut a = AudioClip::neu(s.clone());
        a.ausblenden = 0.5;
        let mut b = AudioClip::neu(s.clone());
        b.versatz_s = 1.0;
        b.einblenden = 0.5;
        if ueber {
            a.ueber_ende = 0.5;
            b.ueber_anfang = 0.5;
        }
        t.clip_hinzufuegen("A", 0.0, 2.0, ClipInhalt::Audio(a));
        t.clip_hinzufuegen("B", 2.0 + luecke, 2.0, ClipInhalt::Audio(b));
        p
    };
    let render = |p: &Projekt| {
        let mut ps = pruefstand(&d);
        starten(&mut ps, p);
        ps.rendern(5 * spb, 256)
    };
    let [l, _] = render(&bau(true, 0.0));
    let g = 2 * spb; // Grenze
    // über den ganzen Überblendbereich (±½ Schlag) gleichmäßig 0,5
    for i in (g - spb / 2 + 200..g + spb / 2 - 200).step_by(97) {
        assert!((l[i] - 0.5).abs() < 0.01, "Überblendung bei {i}: {}", l[i]);
    }
    // vor der Überblendung: voller Pegel
    assert!((mittel(&l, g - spb, g - spb / 2 - 10) - 0.5).abs() < 0.005);

    // nur Aus- und Einblende: an der Grenze ein Loch
    let [l, _] = render(&bau(false, 0.0));
    assert!(l[g].abs() < 0.02, "ohne Überblendung sollte die Grenze leise sein: {}", l[g]);

    // Clips auseinandergeschoben: die Überblendung wirkt nicht mehr (nichts klingt in der Lücke)
    let [l, _] = render(&bau(true, 1.0));
    assert!(mittel(&l, g + 1000, g + spb - 1000).abs() < 1e-6, "Lücke muss still sein");
}

/// Überblendung und Clip-Solo während der Wiedergabe: keine Reservierung im Audio-Kern.
#[test]
fn ueberblendung_reserviert_nichts() {
    let d = ordner("ueberblendung-rt");
    let s = wav(&d, "s.wav", &gleich(0.3, -0.3, 3.0), SR);
    let mut p = Projekt::neu("Blende", 120.0);
    let t = p.spur_hinzufuegen("A", SpurArt::Audio);
    let mut a = AudioClip::neu(s.clone());
    a.ausblenden = 0.25;
    a.ueber_ende = 0.25;
    let mut b = AudioClip::neu(s);
    b.versatz_s = 0.5;
    b.einblenden = 0.25;
    b.ueber_anfang = 0.25;
    let ca = t.clip_hinzufuegen("A", 0.0, 1.0, ClipInhalt::Audio(a)).id.clone();
    t.clip_hinzufuegen("B", 1.0, 3.0, ClipInhalt::Audio(b));
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    let mut l = vec![0f32; 128];
    let mut r = vec![0f32; 128];
    let vorher = violation_count();
    for i in 0..1500usize {
        if i % 300 == 0 {
            let k = (i / 300) as f64;
            if let ClipInhalt::Audio(x) = &mut p.spuren[0].clips[0].inhalt {
                x.ueber_ende = 0.1 + k * 0.05;
            }
            ps.befehl(Befehl::ClipSolo { clip_id: (i % 600 == 0).then(|| ca.clone()) });
            ps.projekt(&p);
        }
        ps.pflegen();
        assert_no_alloc(|| ps.block(&mut l, &mut r));
        assert!(l.iter().all(|x| x.is_finite()));
    }
    assert_eq!(violation_count() - vorher, 0);
}
