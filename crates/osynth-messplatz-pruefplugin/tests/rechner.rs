//! Rechenkern und Parameter des Prüf-Plugins ohne Plugin-Prozess (OSY-63, Paket Referenz):
//! Abbildung zwischen Parametern und Beschreibung, Anzeige, exakte normierte Werte, und dass
//! Rechnen und Umstellen im Audio-Thread keinen Speicher reservieren.
use assert_no_alloc::{assert_no_alloc, violation_count};
use osynth_messplatz::aufnahme::Stereo;
use osynth_messplatz::kandidat::Kandidat;
use osynth_messplatz::referenz::{Referenz, ReferenzKandidat};
use osynth_messplatz_pruefplugin::*;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

/// Je Geräteart eine Einstellung, mit krummen Zahlen.
fn alle() -> Vec<Referenz> {
    vec![
        Referenz::Durch,
        Referenz::Verzoegerung { samples: 0 },
        Referenz::Verzoegerung { samples: 4097 },
        Referenz::Verzoegerung { samples: MAX_SAMPLES },
        Referenz::Glocke { f0: 1000.0 * 2f64.powf(1.0 / 3.0), q: 1.1 / 2f64.sqrt(), gain_db: 6.0 },
        Referenz::TiefenShelf { f0: 200.3, q: 0.71, gain_db: -7.25 },
        Referenz::HoehenShelf { f0: 6000.7, q: 0.9, gain_db: 12.0 },
        Referenz::Hochpass { f0: 301.1, ordnung: 8 },
        Referenz::Tiefpass { f0: 2999.9, ordnung: 1 },
        Referenz::Kubik,
        Referenz::Clip { schwelle: 0.3 },
        Referenz::Tanh { drive: 3.7 },
        Referenz::Kompressor { schwelle_db: -18.0, ratio: 3.3, knie_db: 6.6, attack_s: 0.0013, release_s: 0.047, aufholung_db: 3.5, periode: 48 },
        Referenz::Bandkompressor { schwelle_db: -18.0, ratio: 3.3, knie_db: 6.6, attack_s: 0.0013, release_s: 0.047, periode: 48, kamm: 12, sidechain: false },
        Referenz::Bandkompressor { schwelle_db: -18.0, ratio: 3.3, knie_db: 6.6, attack_s: 0.0013, release_s: 0.047, periode: 192, kamm: 0, sidechain: true },
        Referenz::LinFir { f0: 500.0, samples: 100 },
        Referenz::LinFir { f0: 200.0, samples: 1500 },
        Referenz::Weiche { f0: 1234.5, typ: 2, zweig: 3 },
        Referenz::Weiche { f0: 800.0, typ: 1, zweig: 2 },
        Referenz::Weiche { f0: 2000.0, typ: 0, zweig: 4 },
    ]
}

fn rauschen(n: usize) -> Stereo {
    let mut s = 0x9E37_79B9_7F4A_7C15u64;
    let mut naechstes = move || {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((s >> 40) as f64 / (1u64 << 24) as f64) * 2.0 - 1.0
    };
    let l = (0..n).map(|i| (naechstes() * [1.0, 0.03, 0.4][(i / 2000) % 3]) as f32).collect();
    let r = (0..n).map(|i| (naechstes() * [0.2, 1.0, 0.01][(i / 2000) % 3]) as f32).collect();
    Stereo { l, r }
}

fn bits(v: &[f32]) -> Vec<u32> {
    v.iter().map(|x| x.to_bits()).collect()
}

#[test]
fn parameter_tabelle() {
    assert_eq!(PARAMETER.len(), ANZAHL);
    for (i, b) in PARAMETER.iter().enumerate() {
        assert_eq!(b.id as usize, i + 1, "ID = Index + 1");
        assert_eq!(beschreibung(b.id), Some(b));
        assert!(b.min < b.max && b.standard >= b.min && b.standard <= b.max, "{}", b.name);
    }
    assert_eq!(beschreibung(0), None);
    assert_eq!(beschreibung(ANZAHL as u32 + 1), None);
    for (id, name) in [(PARAM_KAMM, "kamm"), (PARAM_SIDECHAIN, "sidechain"), (PARAM_TYP, "typ"), (PARAM_ZWEIG, "zweig")] {
        assert_eq!(beschreibung(id).unwrap().name, name);
    }
    let ids = [PARAM_GERAET, PARAM_F0, PARAM_Q, PARAM_GAIN_DB, PARAM_ORDNUNG, PARAM_SAMPLES, PARAM_SCHWELLE, PARAM_DRIVE, PARAM_SCHWELLE_DB, PARAM_RATIO, PARAM_KNIE_DB, PARAM_ATTACK_S, PARAM_RELEASE_S, PARAM_AUFHOLUNG_DB, PARAM_PERIODE];
    let namen = ["geraet", "f0", "q", "gain_db", "ordnung", "samples", "schwelle", "drive", "schwelle_db", "ratio", "knie_db", "attack_s", "release_s", "aufholung_db", "periode"];
    for (id, name) in ids.iter().zip(namen) {
        assert_eq!(beschreibung(*id).unwrap().name, name);
    }
    // Werkseinstellung: Durchleitung
    assert_eq!(referenz_aus_werten(&standardwerte()), Referenz::Durch);
    // die JSON-Namen der Gerätearten sind die von `Referenz`
    for (i, (_, json)) in GERAETE.iter().enumerate() {
        let mut w = standardwerte();
        w[PARAM_GERAET as usize - 1] = i as f64;
        let j = serde_json::to_value(referenz_aus_werten(&w)).unwrap();
        assert_eq!(j["geraet"], *json);
    }
}

#[test]
fn beschreibung_und_werte_hin_und_zurueck() {
    for r in alle() {
        let w = werte_aus_referenz(&r).unwrap();
        assert_eq!(referenz_aus_werten(&w), r);
        // dieselben Werte als Ereignisse auf die Werkseinstellung
        let mut rechner = Rechner::neu(48000, standardwerte());
        for (id, wert) in einstellung(&r) {
            assert_eq!(rechner.wert_setzen(id, wert), Some(wert), "{r:?}: Parameter {id} nimmt {wert} unverändert");
        }
        rechner.uebernehmen();
        assert_eq!(rechner.fehler(), None, "{r:?}");
        assert_eq!(rechner.referenz(), &r);
        assert_eq!(rechner.latenz(), r.latenz());
    }
    // außerhalb der Bereiche: keine exakte Darstellung, also Fehler mit dem Namen des Felds
    assert!(werte_aus_referenz(&Referenz::Glocke { f0: 70000.0, q: 1.0, gain_db: 0.0 }).unwrap_err().contains("f0"));
    assert!(werte_aus_referenz(&Referenz::Glocke { f0: 1000.0, q: 1.0, gain_db: 80.0 }).unwrap_err().contains("gain_db"));
    assert!(werte_aus_referenz(&Referenz::Verzoegerung { samples: MAX_SAMPLES + 1 }).unwrap_err().contains("samples"));
    assert!(werte_aus_referenz(&Referenz::Tanh { drive: f64::NAN }).is_err());
}

/// Der Host rechnet `min + normiert · (max − min)`. Für alle nicht negativen Größen gibt es zu
/// jedem Wert einen normierten Wert, der exakt zurückkommt; bei den dB-Größen für alle Werte,
/// deren Abstand zum Bereichsanfang ohne Rundung darstellbar ist.
#[test]
fn normierte_werte_sind_exakt() {
    let mut krumm = 0.12345678901234568f64;
    for _ in 0..2000 {
        krumm = (krumm * 3.9999).fract() + 1e-9;
        for b in PARAMETER.iter().filter(|b| b.min == 0.0 && !b.gestuft) {
            let wert = krumm * b.max;
            let n = normiert(b.id, wert).unwrap();
            assert!((0.0..=1.0).contains(&n));
            assert_eq!(natuerlich(b.id, n), Some(wert), "{}: {wert} über normiert {n}", b.name);
        }
        for b in PARAMETER.iter().filter(|b| b.gestuft) {
            let wert = (b.min + krumm * (b.max - b.min)).round();
            assert_eq!(natuerlich(b.id, normiert(b.id, wert).unwrap()), Some(wert), "{}: {wert}", b.name);
        }
    }
    for b in PARAMETER.iter().filter(|b| b.min < 0.0) {
        for wert in [-18.0, -12.5, -0.25, 0.0, 3.5, 6.0, -30.0, 1.0 / 1024.0] {
            if wert >= b.min && wert <= b.max {
                assert_eq!(natuerlich(b.id, normiert(b.id, wert).unwrap()), Some(wert), "{}: {wert}", b.name);
            }
        }
        // krumme dB-Werte kommen bis auf die Rundung des normierten Werts an
        let wert = 20.0 * 1.5f64.log10() * if b.max > 0.0 { 1.0 } else { -1.0 };
        let zurueck = natuerlich(b.id, normiert(b.id, wert).unwrap()).unwrap();
        assert!((zurueck - wert).abs() <= 2e-14, "{}: {wert} kommt als {zurueck} an", b.name);
    }
    assert_eq!(normiert(PARAM_F0, 1000.0), Some(1000.0 / 65536.0));
    assert_eq!(normiert(99, 0.5), None);
    assert_eq!(natuerlich(PARAM_GERAET, 2.0 / 13.0), Some(GERAET_GLOCKE));
    // außerhalb des Bereichs wird begrenzt
    assert_eq!(begrenzen(PARAM_ORDNUNG, 3.4), Some(3.0));
    assert_eq!(begrenzen(PARAM_ORDNUNG, 99.0), Some(8.0));
    assert_eq!(begrenzen(PARAM_F0, -5.0), Some(0.0));
    assert_eq!(begrenzen(PARAM_F0, f64::NAN), None);
}

#[test]
fn anzeige_und_zurueck() {
    assert_eq!(text_string(PARAM_GERAET, GERAET_GLOCKE), "Glocke");
    assert_eq!(text_string(PARAM_GERAET, GERAET_TIEFEN_SHELF), "Tiefen-Shelf");
    assert_eq!(text_string(PARAM_F0, 1000.0), "1000 Hz");
    assert_eq!(text_string(PARAM_GAIN_DB, 6.0), "+6 dB");
    assert_eq!(text_string(PARAM_SCHWELLE_DB, -18.5), "-18.5 dB");
    assert_eq!(text_string(PARAM_Q, 0.71), "0.71");
    assert_eq!(text_string(PARAM_RATIO, 4.0), "4 : 1");
    assert_eq!(text_string(PARAM_ATTACK_S, 0.01), "0.01 s");
    assert_eq!(text_string(PARAM_SAMPLES, 64.0), "64 Samples");
    assert_eq!(wert_aus_text(PARAM_GERAET, "Glocke"), Some(GERAET_GLOCKE));
    assert_eq!(wert_aus_text(PARAM_GERAET, "höhen-shelf"), Some(GERAET_HOEHEN_SHELF));
    assert_eq!(wert_aus_text(PARAM_GERAET, "tiefen_shelf"), Some(GERAET_TIEFEN_SHELF));
    assert_eq!(wert_aus_text(PARAM_GERAET, "10"), Some(GERAET_KOMPRESSOR));
    assert_eq!(wert_aus_text(PARAM_GERAET, "Hall"), None);
    assert_eq!(wert_aus_text(PARAM_F0, "1000 Hz"), Some(1000.0));
    assert_eq!(wert_aus_text(PARAM_F0, " 1e3"), Some(1000.0));
    assert_eq!(wert_aus_text(PARAM_F0, "1,5e3 Hz"), Some(1500.0));
    assert_eq!(wert_aus_text(PARAM_GAIN_DB, "+6 dB"), Some(6.0));
    assert_eq!(wert_aus_text(PARAM_GAIN_DB, "-12.5dB"), Some(-12.5));
    assert_eq!(wert_aus_text(PARAM_RATIO, "4:1"), Some(4.0));
    assert_eq!(wert_aus_text(PARAM_ORDNUNG, "8"), Some(8.0));
    assert_eq!(wert_aus_text(PARAM_F0, "viel"), None);
    assert_eq!(wert_aus_text(PARAM_F0, ""), None);
    // jede Anzeige liest sich auf das Bit genau zurück
    for r in alle() {
        for (id, wert) in einstellung(&r) {
            assert_eq!(wert_aus_text(id, &text_string(id, wert)), Some(wert), "{r:?}: Parameter {id}, Anzeige „{}“", text_string(id, wert));
        }
    }
}

/// Der Rechner rechnet dasselbe wie der `ReferenzKandidat`, gleich nach dem Anlegen und nach
/// dem Umstellen von einem anderen Gerät (Zustand leer).
#[test]
fn rechner_gleich_referenzkandidat() {
    let ein = rauschen(9000);
    let mut rechner = Rechner::neu(44100, standardwerte());
    for r in alle() {
        let soll = ReferenzKandidat::versuchen(r.clone(), 44100, 512).unwrap().rechnen(&ein).unwrap();
        // über alle Werte (Zustand)
        rechner.alle_setzen(&werte_aus_referenz(&r).unwrap());
        let mut aus = ein.clone();
        rechner.rechnen(&mut aus.l, &mut aus.r);
        assert_eq!(bits(&aus.l), bits(&soll.l), "{r:?} über Zustand, links");
        assert_eq!(bits(&aus.r), bits(&soll.r), "{r:?} über Zustand, rechts");
        // über einzelne Parameter, von einem anderen Gerät mit gefülltem Zustand aus
        rechner.alle_setzen(&werte_aus_referenz(&Referenz::Tiefpass { f0: 500.0, ordnung: 4 }).unwrap());
        let mut muell = ein.clone();
        rechner.rechnen(&mut muell.l, &mut muell.r);
        for (id, wert) in einstellung(&r) {
            rechner.wert_setzen(id, wert);
        }
        assert!(rechner.uebernehmen());
        let mut aus = ein.clone();
        rechner.rechnen(&mut aus.l, &mut aus.r);
        assert_eq!(bits(&aus.l), bits(&soll.l), "{r:?} über Parameter, links");
        assert_eq!(bits(&aus.r), bits(&soll.r), "{r:?} über Parameter, rechts");
    }
}

/// Ein Parameter, den das eingestellte Gerät nicht hat, lässt den Zustand in Ruhe; derselbe
/// Wert noch einmal auch. Ein Parameter des Geräts leert ihn.
#[test]
fn nur_aenderungen_der_beschreibung_leeren_den_zustand() {
    let ein = rauschen(4000);
    let glocke = Referenz::Glocke { f0: 800.0, q: 3.0, gain_db: 9.0 };
    let ganz = ReferenzKandidat::versuchen(glocke.clone(), 48000, 512).unwrap().rechnen(&ein).unwrap();
    let mut rechner = Rechner::neu(48000, werte_aus_referenz(&glocke).unwrap());
    let mut aus = ein.clone();
    rechner.rechnen(&mut aus.l[..2000], &mut aus.r[..2000]);
    rechner.wert_setzen(PARAM_DRIVE, 7.0);
    rechner.wert_setzen(PARAM_ORDNUNG, 8.0);
    rechner.wert_setzen(PARAM_F0, 800.0);
    assert!(!rechner.uebernehmen(), "nichts am Gerät geändert");
    rechner.rechnen(&mut aus.l[2000..], &mut aus.r[2000..]);
    assert_eq!(bits(&aus.l), bits(&ganz.l));
    // jetzt ein Feld des Geräts: ab hier ein frisches Gerät
    rechner.wert_setzen(PARAM_GAIN_DB, 9.5);
    assert!(rechner.uebernehmen());
    let frisch = ReferenzKandidat::versuchen(Referenz::Glocke { f0: 800.0, q: 3.0, gain_db: 9.5 }, 48000, 512).unwrap().rechnen(&ein).unwrap();
    let mut aus = ein.clone();
    rechner.rechnen(&mut aus.l, &mut aus.r);
    assert_eq!(bits(&aus.l), bits(&frisch.l));
}

/// Ungültige Einstellungen: der Ausgang ist still, bis die Werte wieder gültig sind.
#[test]
fn ungueltige_einstellung_ist_still() {
    let ein = rauschen(1000);
    let mut rechner = Rechner::neu(44100, standardwerte());
    let rechne = |rechner: &mut Rechner| {
        let mut aus = ein.clone();
        rechner.rechnen(&mut aus.l, &mut aus.r);
        aus
    };
    assert_eq!(rechne(&mut rechner), ein, "Werkseinstellung: Durchleitung");
    for (id, wert, grund) in [(PARAM_F0, 22050.0, "f0"), (PARAM_F0, 0.0, "f0"), (PARAM_Q, 0.0, "q")] {
        rechner.alle_setzen(&werte_aus_referenz(&Referenz::Glocke { f0: 1000.0, q: 1.0, gain_db: 6.0 }).unwrap());
        rechner.wert_setzen(id, wert);
        rechner.uebernehmen();
        assert!(rechner.fehler().unwrap().to_string().contains(grund));
        let aus = rechne(&mut rechner);
        assert!(aus.l.iter().chain(&aus.r).all(|x| *x == 0.0), "{grund} = {wert}: still");
    }
    for (geraet, id, wert) in [(GERAET_TIEFPASS, PARAM_ORDNUNG, 3.0), (GERAET_KOMPRESSOR, PARAM_PERIODE, 50.0), (GERAET_KOMPRESSOR, PARAM_RATIO, 0.5), (GERAET_CLIP, PARAM_SCHWELLE, 0.0), (GERAET_TANH, PARAM_DRIVE, 0.0)] {
        let mut rechner = Rechner::neu(48000, standardwerte());
        rechner.wert_setzen(PARAM_GERAET, geraet);
        rechner.wert_setzen(id, wert);
        rechner.uebernehmen();
        assert!(rechner.fehler().is_some(), "Geräteart {geraet}, Parameter {id} = {wert}");
        assert!(rechne(&mut rechner).l.iter().all(|x| *x == 0.0));
    }
    // wieder gültig: frisches Gerät
    rechner.wert_setzen(PARAM_F0, 1000.0);
    rechner.wert_setzen(PARAM_Q, 1.0);
    assert!(rechner.uebernehmen());
    assert_eq!(rechner.fehler(), None);
    let soll = ReferenzKandidat::versuchen(Referenz::Glocke { f0: 1000.0, q: 1.0, gain_db: 6.0 }, 44100, 512).unwrap().rechnen(&ein).unwrap();
    assert_eq!(bits(&rechne(&mut rechner).l), bits(&soll.l));
}

/// Rechnen, Parameter setzen, Umstellen (auch auf die längste Verzögerung und den Kompressor)
/// und Zurücksetzen reservieren keinen Speicher.
#[test]
fn keine_reservierung_im_audio_thread() {
    let ein = rauschen(4096);
    let mut rechner = Rechner::neu(48000, standardwerte());
    let alle = alle();
    let einstellungen: Vec<Vec<(u32, f64)>> = alle.iter().map(einstellung).collect();
    let werte: Vec<Werte> = alle.iter().map(|r| werte_aus_referenz(r).unwrap()).collect();
    let mut puffer = ein.clone();
    let vorher = violation_count();
    assert_no_alloc(|| {
        for (e, w) in einstellungen.iter().zip(&werte) {
            for (id, wert) in e {
                rechner.wert_setzen(*id, *wert);
            }
            rechner.uebernehmen();
            rechner.rechnen(&mut puffer.l, &mut puffer.r);
            rechner.zuruecksetzen();
            let _ = rechner.latenz();
            rechner.alle_setzen(w);
            rechner.rechnen(&mut puffer.l[..100], &mut puffer.r[..100]);
            // ungültig und zurück
            rechner.wert_setzen(PARAM_GERAET, GERAET_TIEFPASS);
            rechner.wert_setzen(PARAM_ORDNUNG, 3.0);
            rechner.uebernehmen();
            rechner.rechnen(&mut puffer.l[..100], &mut puffer.r[..100]);
            let _ = rechner.fehler();
        }
    });
    assert_eq!(violation_count(), vorher, "Reservierung im Rechenweg");
    // Gegenprobe: die Zählung arbeitet
    assert_no_alloc(|| drop(std::hint::black_box(vec![0u8; 64])));
    assert!(violation_count() > vorher, "assert_no_alloc zählt nicht");
}
