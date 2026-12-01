//! OSY-88 Gebogene Blendenkurven: Die Engine rechnet Ein- und Ausblenden eines Audioclips mit
//! einer Biegung (−1 hohl … +1 bauchig, 0 = gerade Linie).
//!
//! * Biegung 0 klingt **bitgleich** wie vor OSY-88: Die Prüfsumme unten stammt vom Stand
//!   `cc31d44` (vor der Änderung an der Blendenrechnung), mit Ein- und Ausblende, Überblendung,
//!   Clip-Pegel, Loop und der 2-ms-Kantenblende.
//! * Die gebogene Blende folgt der gemeinsamen Formel `osynth_modell::blendenkurve`.
//! * Wiedergabe (Prüfstand, beliebige Blockgröße) und Export sind bitgleich.
//! * Im Audio-Thread wird dabei kein Speicher reserviert (`assert_no_alloc`).
mod hilfe;
use assert_no_alloc::{assert_no_alloc, violation_count};
use hilfe::*;
use osynth_engine::{Befehl, Engine, Export};
use osynth_modell::*;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

/// Ein Schlag bei 120 BPM in Samples
const SPB: usize = SR as usize / 2;

/// Festes Rauschen ohne Winkelfunktionen (auf jedem Rechner dieselben Werte).
fn rauschen(n: usize, saat: u32) -> Vec<f32> {
    let mut z = saat;
    (0..n)
        .map(|_| {
            z = z.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((z >> 8) as f32 / 16_777_216.0 - 0.5) * 0.8
        })
        .collect()
}

/// Projekt mit allem, was an einer Blende hängt. `biegen` setzt die Biegungen der Clips
/// (Reihenfolge: A, B auf Spur 1; Loop und Kante auf Spur 2).
fn projekt(d: &std::path::Path, biegen: impl Fn(usize, &mut AudioClip)) -> Projekt {
    let s = wav(d, "rauschen.wav", &[rauschen(4 * SR as usize, 7), rauschen(4 * SR as usize, 99)], SR);
    let kurz = wav(d, "kurz.wav", &[rauschen(SR as usize / 2, 3)], SR);
    let mut p = Projekt::neu("Blenden", 120.0);
    let t = p.spur_hinzufuegen("Eins", SpurArt::Audio);
    t.kanal.pan = -0.25;
    // A und B überblenden bei Schlag 2 (je ein halber Schlag links und rechts der Grenze)
    let mut a = AudioClip::neu(s.clone());
    a.pegel_db = -3.0;
    a.einblenden = 0.75;
    a.ausblenden = 0.5;
    a.ueber_ende = 0.5;
    biegen(0, &mut a);
    t.clip_hinzufuegen("A", 0.0, 2.0, ClipInhalt::Audio(a));
    let mut b = AudioClip::neu(s.clone());
    b.versatz_s = 1.0;
    b.einblenden = 0.5;
    b.ueber_anfang = 0.5;
    b.ausblenden = 1.25;
    biegen(1, &mut b);
    t.clip_hinzufuegen("B", 2.0, 3.0, ClipInhalt::Audio(b));
    let u = p.spur_hinzufuegen("Zwei", SpurArt::Audio);
    u.kanal.lautstaerke_db = -2.0;
    // Loop mit Blenden über den ganzen Clip
    let mut l = AudioClip::neu(kurz.clone());
    l.einblenden = 1.0;
    l.ausblenden = 1.5;
    biegen(2, &mut l);
    u.clip_hinzufuegen("Loop", 0.5, 3.0, ClipInhalt::Audio(l)).schleife = Some(Schleife { laenge: 0.75, versatz: 0.25 });
    // ohne eigene Blende: nur die 2-ms-Kantenblende (bleibt immer gerade)
    let mut k = AudioClip::neu(kurz);
    biegen(3, &mut k);
    u.clip_hinzufuegen("Kante", 4.0, 0.75, ClipInhalt::Audio(k));
    p
}

fn wiedergabe(d: &std::path::Path, p: &Projekt, block: usize) -> [Vec<f32>; 2] {
    let mut ps = pruefstand(d);
    starten(&mut ps, p);
    ps.rendern(6 * SPB, block)
}

fn export(d: &std::path::Path, p: &Projekt) -> [Vec<f32>; 2] {
    let ziel = d.join("export.wav");
    let e = Export { ziel: ziel.clone(), bereich: Some((0.0, 6.0)), abtastrate: SR, bits: 32, ausklang_s: 0.0 };
    Engine::exportieren(p, &Quelle(d.to_path_buf()), &e, &mut |_| {}).unwrap();
    let v: Vec<f32> = hound::WavReader::open(&ziel).unwrap().samples::<f32>().map(|x| x.unwrap()).collect();
    [v.iter().step_by(2).copied().collect(), v.iter().skip(1).step_by(2).copied().collect()]
}

/// FNV-1a über die Bits beider Kanäle.
fn pruefsumme(v: &[Vec<f32>; 2]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for x in v[0].iter().chain(v[1].iter()) {
        for b in x.to_bits().to_le_bytes() {
            h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    h
}

/// Prüfsumme der Wiedergabe von [`projekt`] ohne Biegung, aufgenommen vor OSY-88 (`cc31d44`).
const HEUTE: u64 = 0x51e4_9b22_5edf_dea6;

#[test]
fn biegung_null_ist_bitgleich_wie_bisher() {
    let d = ordner("blendenkurve-null");
    let p = projekt(&d, |_, _| {});
    let v = wiedergabe(&d, &p, 256);
    assert!(v[0].iter().any(|x| x.abs() > 0.1), "es klingt etwas");
    assert_eq!(pruefsumme(&v), HEUTE, "gerade Blenden klingen anders als vor OSY-88: {:#x}", pruefsumme(&v));
    // und der Export ebenso
    assert_eq!(pruefsumme(&export(&d, &p)), HEUTE, "Export");
}

/// Biegungen, die [`projekt`] für die Vergleiche bekommt: jede Blende anders.
fn gebogen(i: usize, a: &mut AudioClip) {
    let b = [(0.5, -1.0), (1.0, 0.33), (-0.5, 0.5), (0.8, -0.8)][i];
    (a.einblenden_biegung, a.ausblenden_biegung) = b;
}

/// Die gebogene Blende folgt der gemeinsamen Formel, sample-genau: Einblende bauchig (+0,5 =
/// Wurzel), Ausblende hohl (−1 = vierte Potenz).
#[test]
fn gebogene_blende_folgt_der_formel() {
    let d = ordner("blendenkurve-formel");
    let s = wav(&d, "dc.wav", &gleich(0.5, 0.5, 4.0), SR);
    let mut p = Projekt::neu("Formel", 120.0);
    let t = p.spur_hinzufuegen("T", SpurArt::Audio);
    let mut a = AudioClip::neu(s);
    a.einblenden = 1.0;
    a.einblenden_biegung = 0.5;
    a.ausblenden = 2.0;
    a.ausblenden_biegung = -1.0;
    t.clip_hinzufuegen("C", 1.0, 4.0, ClipInhalt::Audio(a));
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    let [l, r] = ps.rendern(6 * SPB, 200);
    assert_eq!(l, r);
    let (anfang, ende) = (SPB, 5 * SPB);
    assert!(l[..anfang].iter().all(|&x| x == 0.0));
    for t in (0..SPB).step_by(113) {
        let soll = 0.5 * blendenkurve(t as f64 / SPB as f64, 0.5) as f32;
        assert_eq!(l[anfang + t], soll, "Einblende bei {t}");
    }
    // Viertel der Einblende: Wurzel aus 0,25 = halber Pegel (gerade wäre es ein Viertel)
    assert!((l[anfang + SPB / 4] - 0.25).abs() < 1e-6, "{}", l[anfang + SPB / 4]);
    assert_eq!(l[anfang + SPB], 0.5, "nach der Einblende voller Pegel");
    assert_eq!(l[ende - 2 * SPB - 1], 0.5, "vor der Ausblende voller Pegel");
    for rest in (0..2 * SPB).step_by(197) {
        let soll = 0.5 * blendenkurve(rest as f64 / (2 * SPB) as f64, -1.0) as f32;
        assert_eq!(l[ende - 1 - rest], soll, "Ausblende, Rest {rest}");
    }
    // Mitte der Ausblende: 0,5 hoch 4 = ein Sechzehntel
    assert!((l[ende - 1 - SPB] - 0.5 / 16.0).abs() < 1e-6);
    assert_eq!(l[ende - 1], 0.0);
    assert!(l[ende..].iter().all(|&x| x == 0.0));
}

/// Überblendung mit +0,5 auf beiden Seiten: gleiche Leistung. Bei gleichem Signal in beiden
/// Clips ist die Summe der Pegel √x + √(1−x), also in der Mitte +3 dB; die Summe der Quadrate
/// der beiden Blenden bleibt 1.
#[test]
fn ueberblendung_mit_gleicher_leistung() {
    let d = ordner("blendenkurve-ueber");
    let s = wav(&d, "dc.wav", &gleich(0.25, 0.25, 4.0), SR);
    let bau = |biegung: f64| {
        let mut p = Projekt::neu("Ueber", 120.0);
        let t = p.spur_hinzufuegen("T", SpurArt::Audio);
        let mut a = AudioClip::neu(s.clone());
        (a.ausblenden, a.ueber_ende, a.ausblenden_biegung) = (0.5, 0.5, biegung);
        a.ohne_kantenblende = true;
        let mut b = AudioClip::neu(s.clone());
        (b.versatz_s, b.einblenden, b.ueber_anfang, b.einblenden_biegung) = (1.0, 0.5, 0.5, biegung);
        b.ohne_kantenblende = true;
        t.clip_hinzufuegen("A", 0.0, 2.0, ClipInhalt::Audio(a));
        t.clip_hinzufuegen("B", 2.0, 2.0, ClipInhalt::Audio(b));
        p
    };
    let render = |p: &Projekt| {
        let mut ps = pruefstand(&d);
        starten(&mut ps, p);
        ps.rendern(4 * SPB, 256)[0].clone()
    };
    let (gerade, wurzel) = (render(&bau(0.0)), render(&bau(BLENDE_GLEICHE_LEISTUNG)));
    // die Überblendung reicht von 1,5 bis 2,5 Schlägen
    let (von, laenge) = (SPB * 3 / 2, SPB);
    for i in (1..laenge).step_by(211) {
        let x = i as f64 / laenge as f64;
        assert!((gerade[von + i] - 0.25).abs() < 1e-4, "gerade: gleiche Summe bei {i}: {}", gerade[von + i]);
        let soll = 0.25 * (x.sqrt() + (1.0 - x).sqrt());
        assert!((wurzel[von + i] as f64 - soll).abs() < 1e-4, "gleiche Leistung bei {i}: {} statt {soll}", wurzel[von + i]);
    }
    let mitte = wurzel[von + laenge / 2] as f64;
    assert!((20.0 * (mitte / 0.25).log10() - 3.0103).abs() < 0.01, "Mitte +3 dB bei gleichem Signal: {mitte}");
    // außerhalb der Überblendung ändert die Biegung nichts
    assert_eq!(gerade[..von], wurzel[..von]);
    assert_eq!(gerade[von + laenge + 1..], wurzel[von + laenge + 1..]);
}

/// Wiedergabe bei jeder Blockgröße und Export sind mit gebogenen Blenden bitgleich; die
/// Biegung ändert nur die Blenden, und die 2-ms-Kantenblende bleibt gerade.
#[test]
fn wiedergabe_gleich_export_mit_biegung() {
    let d = ordner("blendenkurve-export");
    let p = projekt(&d, gebogen);
    let ex = export(&d, &p);
    assert_ne!(pruefsumme(&ex), HEUTE, "die Biegung ist zu hören");
    for block in [64, 333, 4096] {
        let v = wiedergabe(&d, &p, block);
        assert_eq!(pruefsumme(&v), pruefsumme(&ex), "Blockgröße {block}");
        assert!(v == ex, "Blockgröße {block}: Wiedergabe und Export unterscheiden sich");
    }
    assert!(ex[0].iter().chain(ex[1].iter()).all(|x| x.is_finite()));
    // nur der Clip „Kante“ (ohne eigene Blende) gebogen: klingt wie ohne Biegung
    let nur_kante = projekt(&d, |i, a| {
        if i == 3 {
            gebogen(i, a)
        }
    });
    assert_eq!(pruefsumme(&wiedergabe(&d, &nur_kante, 256)), HEUTE, "die Kantenblende bleibt gerade");
    // Spur 2 allein, Schläge 1,5 bis 2 (hinter der Einblende, vor der Ausblende des Loops):
    // dort klingt es gebogen wie gerade
    let solo = |biegen: &dyn Fn(usize, &mut AudioClip)| {
        let mut q = projekt(&d, biegen);
        q.spuren[0].kanal.stumm = true;
        wiedergabe(&d, &q, 256)
    };
    let (g, b) = (solo(&|_, _| {}), solo(&gebogen));
    assert_eq!(g[0][SPB * 3 / 2 + 10..2 * SPB - 10], b[0][SPB * 3 / 2 + 10..2 * SPB - 10]);
    assert_ne!(g[0][SPB / 2..SPB * 3 / 2], b[0][SPB / 2..SPB * 3 / 2], "in der Einblende klingt es anders");
}

/// Eine Biegung, die während der Wiedergabe geändert wird, kommt in der Engine an: Danach
/// klingt es wie ein Projekt, das von Anfang an gebogen war.
#[test]
fn biegung_aendern_waehrend_der_wiedergabe() {
    let d = ordner("blendenkurve-aendern");
    let (gerade, krumm) = (projekt(&d, |_, _| {}), projekt(&d, gebogen));
    // erst `a` einen Schlag lang spielen, dann `b` laden (die neue Clip-Liste gilt ab dem
    // nächsten Block, wie bei jeder Änderung am Projekt) und von vorn
    let lauf = |a: &Projekt, b: &Projekt| {
        let mut ps = pruefstand(&d);
        starten(&mut ps, a);
        ps.rendern(SPB, 256);
        ps.projekt(b);
        ps.pflegen();
        ps.rendern(256, 256);
        ps.befehl(Befehl::Springen(0.0));
        ps.pflegen();
        ps.rendern(6 * SPB, 256)
    };
    let (gg, gk, kk) = (lauf(&gerade, &gerade), lauf(&gerade, &krumm), lauf(&krumm, &krumm));
    assert!(gg != gk, "die neue Biegung ist zu hören");
    assert!(gk == kk, "nach dem Ändern klingt es wie von Anfang an gebogen");
}

/// Echtzeit: Gebogene Blenden (auch Überblendung und Loop) reservieren im Audio-Thread nichts,
/// auch wenn sich die Biegung während der Wiedergabe ändert.
#[test]
fn gebogene_blenden_reservieren_nichts() {
    let d = ordner("blendenkurve-echtzeit");
    let mut p = projekt(&d, gebogen);
    p.loop_bereich = LoopBereich { an: true, start: 0.0, ende: 5.0 };
    let mut ps = pruefstand(&d);
    ps.projekt(&p);
    ps.warten(std::time::Duration::from_secs(20)).unwrap();
    ps.befehl(Befehl::Abspielen);
    ps.pflegen();
    let mut l = vec![0f32; 128];
    let mut r = vec![0f32; 128];
    let vorher = violation_count();
    let mut laut = 0f32;
    for b in 0..3000usize {
        if b % 200 == 0 {
            // Bedienung während der Wiedergabe: jede Blende anders biegen (außerhalb des Audio-Threads)
            let k = (b / 200) as f64;
            for c in p.spuren.iter_mut().flat_map(|s| &mut s.clips) {
                if let ClipInhalt::Audio(a) = &mut c.inhalt {
                    a.einblenden_biegung = (k * 0.37).sin();
                    a.ausblenden_biegung = (k * 0.61).cos();
                }
            }
            ps.projekt(&p);
        }
        ps.pflegen();
        assert_no_alloc(|| ps.block(&mut l, &mut r));
        assert!(l.iter().chain(r.iter()).all(|x| x.is_finite()));
        laut = l.iter().fold(laut, |m, x| m.max(x.abs()));
    }
    assert!(laut > 0.1, "es klingt etwas: {laut}");
    assert_eq!(violation_count() - vorher, 0, "Reservierungen im Audio-Kern mit gebogenen Blenden");
}
