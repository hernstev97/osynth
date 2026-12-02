//! Kandidaten aus `osynth-geraete`: Kanal-EQ und Kompressor.
mod kandidat_hilfe;
use kandidat_hilfe::{rauschen, rms_db, sinus};
use osynth_messplatz::kandidat::eigen::EigenKandidat;
use osynth_messplatz::kandidat::{Kandidat, oeffnen};
use osynth_modell::{EigenGeraet, eq_param, komp_param};

const FS: u32 = 48_000;

/// Kanal-EQ mit einem Band: Glocke 1 kHz, +6 dB, Q 1.
fn eq_mit_glocke(block: usize) -> Box<dyn Kandidat> {
    let mut k = oeffnen("eigen:kanal-eq", FS, block).unwrap();
    k.parameter_setzen_text(eq_param::band(0, eq_param::FREQUENZ), "1000").unwrap();
    k.parameter_setzen_text(eq_param::band(0, eq_param::GAIN), "6").unwrap();
    k
}

/// Verstärkung eines Sinus in dB, gemessen über die zweite Hälfte von einer Sekunde.
fn verstaerkung_db(k: &mut dyn Kandidat, frequenz: f64) -> f64 {
    k.neu_starten().unwrap();
    let ein = sinus(frequenz, FS, 0.25, FS as usize);
    let aus = k.rechnen(&ein).unwrap();
    assert_eq!(aus.l, aus.r, "beide Kanäle gleich");
    let h = FS as usize / 2;
    rms_db(&aus.l[h..]) - rms_db(&ein.l[h..])
}

#[test]
fn kanal_eq_glocke_hebt_1_khz_um_6_db() {
    let mut k = eq_mit_glocke(512);
    assert_eq!(k.latenz(), 0);
    let g1k = verstaerkung_db(k.as_mut(), 1000.0);
    assert!((g1k - 6.0).abs() < 0.05, "1 kHz: {g1k:.4} dB statt 6");
    let g100 = verstaerkung_db(k.as_mut(), 100.0);
    assert!(g100.abs() < 0.1, "100 Hz: {g100:.4} dB statt 0");
    let g10k = verstaerkung_db(k.as_mut(), 10_000.0);
    assert!(g10k.abs() < 0.1, "10 kHz: {g10k:.4} dB statt 0");
    // ohne Band reicht der EQ durch
    let mut leer = oeffnen("eigen:kanal-eq", FS, 512).unwrap();
    let g = verstaerkung_db(leer.as_mut(), 1000.0);
    assert!(g.abs() < 1e-6, "Werkseinstellung: {g} dB");
}

#[test]
fn kanal_eq_parameter_und_info() {
    let mut k = oeffnen("eigen:kanal-eq", FS, 512).unwrap();
    let ids = |k: &mut Box<dyn Kandidat>| k.parameter().unwrap().iter().map(|p| p.id).collect::<Vec<_>>();
    // global: Ausgang, Gain-Skalierung und seit OSY-59 Phasenmodus, Auflösung, Charakter, Auto Gain,
    // Balance, Balance-Art, Phase drehen (IDs 0 bis 8)
    assert_eq!(ids(&mut k), (0..=eq_param::PHASE_DREHEN).collect::<Vec<u32>>(), "Werkseinstellung: kein Band");
    let frequenz = eq_param::band(0, eq_param::FREQUENZ);
    let gain = eq_param::band(0, eq_param::GAIN);
    assert_eq!((frequenz, gain), (19, 20));
    // Ein Band-Parameter legt das Band an
    k.parameter_setzen_text(frequenz, "1 kHz").unwrap();
    let liste = k.parameter().unwrap();
    // je Band die 14 Parameter des ersten Blocks, dazu Form und Steilwand im zweiten (ab ID 400)
    // neun globale, 14 im ersten Block des Bands, im zweiten 2 von Q1 und 8 von Q2 (Dynamik)
    assert_eq!(liste.len(), 9 + eq_param::BELEGT as usize + 2 + 9);
    let p = |id: u32| liste.iter().find(|p| p.id == id).unwrap();
    assert_eq!((p(eq_param::band(0, eq_param::BENUTZT)).text.as_str(), p(eq_param::band(0, eq_param::AN)).text.as_str()), ("An", "An"));
    assert_eq!((p(frequenz).name.as_str(), p(frequenz).text.as_str(), p(frequenz).stufen), ("Band 1 Frequenz", "1,00 kHz", 0));
    assert_eq!((p(eq_param::band(0, eq_param::TYP)).text.as_str(), p(eq_param::band(0, eq_param::TYP)).stufen), ("Glocke", 7));
    assert_eq!(p(eq_param::band(0, eq_param::AN)).stufen, 1);
    // normiert und Text
    k.parameter_setzen(gain, 0.6).unwrap();
    assert_eq!(k.parameter_text(gain, 0.6).unwrap(), "6,0 dB");
    k.parameter_setzen_text(eq_param::band(0, eq_param::TYP), "Höhen-Shelf").unwrap();
    k.parameter_setzen_text(eq_param::band(0, eq_param::FLANKE), "24 dB/Okt").unwrap();
    let info = k.info();
    assert_eq!(info.name, "OSYNTH Kanal-EQ");
    assert_eq!(info.spec, "eigen:kanal-eq");
    let gesetzt: Vec<(u32, &str)> = info.parameter.iter().map(|p| (p.id, p.text.as_str())).collect();
    assert_eq!(gesetzt, [(19, "1,00 kHz"), (20, "6,0 dB"), (18, "Höhen-Shelf"), (22, "24 dB/Okt")]);
    assert!((info.parameter[1].normiert - 0.6).abs() < 1e-12);
    // Fehler: außerhalb, falsche Einheit, unbekannte ID, unbekannte Stufe
    assert!(k.parameter_setzen_text(gain, "40").unwrap_err().contains("außerhalb"));
    assert!(k.parameter_setzen_text(gain, "6 Hz").unwrap_err().contains("Einheit"));
    assert!(k.parameter_setzen(9, 0.5).unwrap_err().contains("gibt es nicht"));
    assert!(k.parameter_setzen_text(eq_param::band(0, eq_param::TYP), "Hupe").unwrap_err().contains("Stufen"));
    assert_eq!(k.info().parameter.len(), 4, "Fehler ändern nichts");
}

#[test]
fn zustand_ist_das_geraet_als_json() {
    let mut a = eq_mit_glocke(256);
    let z = a.zustand_holen().unwrap();
    let g: EigenGeraet = serde_json::from_slice(&z).unwrap();
    let EigenGeraet::KanalEq(e) = &g else { panic!("kein EQ") };
    assert_eq!((e.baender.len(), e.baender[0].frequenz, e.baender[0].gain_db), (1, 1000.0, 6.0));
    // derselbe Zustand in einem zweiten Gerät: gleicher Klang, auch nach dem Neustart
    let mut b = oeffnen("eigen:kanal-eq", FS, 256).unwrap();
    b.parameter_setzen_text(eq_param::AUSGANG, "-3").unwrap();
    b.zustand_setzen(&z).unwrap();
    assert!(b.info().parameter.is_empty(), "ein neuer Zustand verwirft die gesetzten Parameter");
    assert_eq!(b.info().zustand_sha256.as_deref().map(str::len), Some(64));
    let ein = rauschen(10_000, 4);
    a.neu_starten().unwrap();
    b.neu_starten().unwrap();
    let (ya, yb) = (a.rechnen(&ein).unwrap(), b.rechnen(&ein).unwrap());
    assert!(ya == yb);
    assert!(ya != ein);
    // danach gesetzte Parameter gelten zusätzlich
    b.parameter_setzen_text(eq_param::AUSGANG, "-6").unwrap();
    b.neu_starten().unwrap();
    let yc = b.rechnen(&ein).unwrap();
    let d = rms_db(&yc.l) - rms_db(&ya.l);
    assert!((d + 6.0).abs() < 1e-3, "Ausgang −6 dB: {d}");
    // falsche Art, kaputtes JSON
    let mut komp = oeffnen("eigen:kompressor", FS, 256).unwrap();
    assert!(komp.zustand_setzen(&z).unwrap_err().contains("gehört zu"));
    assert!(komp.zustand_setzen(b"{").is_err());
}

#[test]
fn kompressor_mindert_und_nennt_seine_parameter() {
    let mut k = oeffnen("eigen:kompressor", FS, 512).unwrap();
    assert_eq!(k.info().name, "OSYNTH Kompressor");
    assert_eq!(k.parameter().unwrap().len(), komp_param::ANZAHL as usize);
    k.parameter_setzen_text(komp_param::SCHWELLE, "-30 dB").unwrap();
    k.parameter_setzen_text(komp_param::RATIO, "4:1").unwrap();
    k.parameter_setzen_text(komp_param::TYP, "Klar Digital").unwrap();
    assert_eq!(k.info().parameter[1].text, "4,0:1");
    k.neu_starten().unwrap();
    // Sinus bei −6 dBFS, 24 dB über der Schwelle: deutlich leiser, aber nicht still
    let ein = sinus(1000.0, FS, 0.5, FS as usize);
    let aus = k.rechnen(&ein).unwrap();
    let h = FS as usize / 2;
    let g = rms_db(&aus.l[h..]) - rms_db(&ein.l[h..]);
    assert!((-20.0..-10.0).contains(&g), "Minderung {g:.2} dB");
    assert_eq!(k.blockzeiten_ns().len(), (FS as usize).div_ceil(512));
    assert!(k.cpu_sekunden().is_none(), "kein eigener Prozess");
}

#[test]
fn zwei_laeufe_sind_bitgleich() {
    let ein = rauschen(FS as usize + 777, 33);
    let lauf = |k: &mut dyn Kandidat| {
        k.neu_starten().unwrap();
        k.rechnen(&ein).unwrap()
    };
    let mut eq = eq_mit_glocke(512);
    let (a, b) = (lauf(eq.as_mut()), lauf(eq.as_mut()));
    assert!(a == b, "Kanal-EQ: zwei Läufe unterscheiden sich");
    assert!(a != ein);
    let mut eq2 = eq_mit_glocke(512);
    assert!(lauf(eq2.as_mut()) == a, "ein zweites Gerät mit denselben Einstellungen");

    let mut komp = oeffnen("eigen:kompressor", FS, 512).unwrap();
    komp.parameter_setzen_text(komp_param::SCHWELLE, "-30").unwrap();
    let (a, b) = (lauf(komp.as_mut()), lauf(komp.as_mut()));
    assert!(a == b, "Kompressor: zwei Läufe unterscheiden sich");
    assert!(a != ein);
}

#[test]
fn neu_starten_rastet_parameter_ein() {
    // Ohne Neustart gleitet der Gain; nach dem Neustart steht er vom ersten Sample an.
    let mut k = EigenKandidat::oeffnen("eigen:kanal-eq", FS, 64).unwrap();
    k.parameter_setzen_text(eq_param::AUSGANG, "-20").unwrap();
    k.neu_starten().unwrap();
    let ein = osynth_messplatz::aufnahme::Stereo::doppelt(vec![0.5; 64]);
    let aus = k.rechnen(&ein).unwrap();
    assert!((aus.l[0] - 0.05).abs() < 1e-6, "erstes Sample schon bei −20 dB: {}", aus.l[0]);
    assert_eq!(k.geraet().wert(eq_param::AUSGANG), Some(-20.0));
}
