//! Prüfgeräte als Kandidat (OSY-63, Paket Referenz): Blockgröße ändert nichts, Kanäle sind
//! getrennt, Neustart leert den Zustand, ungültige Werte werden abgelehnt, die Verzögerung
//! meldet ihre Latenz, der Zustand ist das JSON der Beschreibung.
use osynth_messplatz::aufnahme::Stereo;
use osynth_messplatz::kandidat::{self, Kandidat};
use osynth_messplatz::referenz::{Geraet, MAX_PERIODE, MAX_VERZOEGERUNG, Referenz, ReferenzFehler, ReferenzKandidat};

/// Je Geräteart mindestens eine Einstellung.
fn alle() -> Vec<Referenz> {
    vec![
        Referenz::Durch,
        Referenz::Verzoegerung { samples: 0 },
        Referenz::Verzoegerung { samples: 1 },
        Referenz::Verzoegerung { samples: 64 },
        Referenz::Verzoegerung { samples: 4097 },
        Referenz::Glocke { f0: 1000.0, q: 2.0, gain_db: 9.0 },
        Referenz::TiefenShelf { f0: 200.0, q: 0.7071, gain_db: -6.0 },
        Referenz::HoehenShelf { f0: 6000.0, q: 0.7071, gain_db: 6.0 },
        Referenz::Hochpass { f0: 300.0, ordnung: 1 },
        Referenz::Hochpass { f0: 300.0, ordnung: 8 },
        Referenz::Tiefpass { f0: 3000.0, ordnung: 2 },
        Referenz::Tiefpass { f0: 3000.0, ordnung: 4 },
        Referenz::Kubik,
        Referenz::Clip { schwelle: 0.5 },
        Referenz::Tanh { drive: 4.0 },
        Referenz::Kompressor { schwelle_db: -18.0, ratio: 4.0, knie_db: 6.0, attack_s: 0.001, release_s: 0.05, aufholung_db: 3.0, periode: 48 },
        Referenz::Kompressor { schwelle_db: -30.0, ratio: 20.0, knie_db: 0.0, attack_s: 0.01, release_s: 0.5, aufholung_db: 0.0, periode: 480 },
    ]
}

/// Festes Rauschen (linearer Kongruenzgenerator), links und rechts verschieden, Pegel schwankt
/// in Stufen, damit der Kompressor arbeitet.
fn rauschen(n: usize) -> Stereo {
    let mut s = 0x2545_F491_4F6C_DD1Du64;
    let mut naechstes = move || {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((s >> 40) as f64 / (1u64 << 24) as f64) * 2.0 - 1.0
    };
    let pegel = |i: usize| [1.0, 0.05, 0.5, 0.002][(i / 3000) % 4];
    let l = (0..n).map(|i| (naechstes() * pegel(i)) as f32).collect();
    let r = (0..n).map(|i| (naechstes() * pegel(i + 1500)) as f32).collect();
    Stereo { l, r }
}

fn bits(v: &[f32]) -> Vec<u32> {
    v.iter().map(|x| x.to_bits()).collect()
}

#[test]
fn blockgroesse_aendert_nichts() {
    let ein = rauschen(3 * 4096 + 123);
    for geraet in alle() {
        let mut bezug: Option<Stereo> = None;
        for block in [1, 64, 512, 4096] {
            let mut k = ReferenzKandidat::versuchen(geraet.clone(), 48000, block).unwrap();
            assert_eq!(k.blockgroesse(), block);
            let aus = k.rechnen(&ein).unwrap();
            assert_eq!(aus.len(), ein.len());
            assert_eq!(k.blockzeiten_ns().len(), ein.len().div_ceil(block));
            assert!(aus.l.iter().chain(&aus.r).all(|x| x.is_finite()), "{geraet:?}");
            match &bezug {
                None => bezug = Some(aus),
                Some(b) => {
                    assert_eq!(bits(&aus.l), bits(&b.l), "{geraet:?}, Blockgröße {block}, links");
                    assert_eq!(bits(&aus.r), bits(&b.r), "{geraet:?}, Blockgröße {block}, rechts");
                }
            }
        }
    }
}

/// Zwei Aufrufe hintereinander sind ein langes Signal; `neu_starten` leert den Zustand.
#[test]
fn rechnen_haengt_an_und_neustart_leert() {
    let ein = rauschen(9000);
    let teil = |von: usize, bis: usize| Stereo { l: ein.l[von..bis].to_vec(), r: ein.r[von..bis].to_vec() };
    for geraet in alle() {
        let mut k = ReferenzKandidat::versuchen(geraet.clone(), 44100, 256).unwrap();
        let ganz = k.rechnen(&ein).unwrap();
        k.neu_starten().unwrap();
        let a = k.rechnen(&teil(0, 5000)).unwrap();
        let b = k.rechnen(&teil(5000, 9000)).unwrap();
        assert_eq!(bits(&[a.l, b.l].concat()), bits(&ganz.l), "{geraet:?}");
        assert_eq!(bits(&[a.r, b.r].concat()), bits(&ganz.r), "{geraet:?}");
        // ohne Neustart hinge der zweite Lauf am Zustand des ersten
        k.neu_starten().unwrap();
        assert_eq!(bits(&k.rechnen(&ein).unwrap().l), bits(&ganz.l), "{geraet:?}: Neustart ergibt denselben Lauf");
    }
}

/// Jeder Kanal hat eigenen Zustand: Der linke Ausgang hängt nur vom linken Eingang ab.
#[test]
fn kanaele_sind_getrennt() {
    let ein = rauschen(6000);
    let vertauscht = Stereo { l: ein.r.clone(), r: ein.l.clone() };
    let nur_links = Stereo { l: ein.l.clone(), r: vec![0.0; ein.len()] };
    for geraet in alle() {
        let rechne = |s: &Stereo| ReferenzKandidat::versuchen(geraet.clone(), 48000, 512).unwrap().rechnen(s).unwrap();
        let (a, b, c) = (rechne(&ein), rechne(&vertauscht), rechne(&nur_links));
        assert_eq!(bits(&a.l), bits(&b.r), "{geraet:?}");
        assert_eq!(bits(&a.r), bits(&b.l), "{geraet:?}");
        assert_eq!(bits(&a.l), bits(&c.l), "{geraet:?}");
    }
}

#[test]
fn verzoegerung_meldet_latenz_und_verzoegert_genau() {
    let ein = rauschen(10000);
    for n in [0usize, 1, 64, 1000, 4097] {
        let mut k = ReferenzKandidat::versuchen(Referenz::Verzoegerung { samples: n as u32 }, 48000, 512).unwrap();
        assert_eq!(k.latenz(), n as u32);
        let aus = k.rechnen(&ein).unwrap();
        assert!(aus.l[..n].iter().all(|x| *x == 0.0));
        assert_eq!(bits(&aus.l[n..]), bits(&ein.l[..ein.len() - n]));
        assert_eq!(bits(&aus.r[n..]), bits(&ein.r[..ein.len() - n]));
    }
    // alle anderen Geräte melden 0
    for geraet in alle().into_iter().filter(|g| !matches!(g, Referenz::Verzoegerung { .. })) {
        assert_eq!(ReferenzKandidat::neu(geraet.clone(), 48000, 512).latenz(), 0, "{geraet:?}");
        assert_eq!(Geraet::neu(&geraet, 48000).unwrap().latenz(), 0);
    }
}

#[test]
fn statische_geraete_rechnen_die_vorschrift() {
    let x: Vec<f32> = vec![-1.5, -1.0, -0.5, -0.25, 0.0, 0.1, 0.5, 0.75, 1.0, 2.0];
    let rechne = |g: Referenz| ReferenzKandidat::versuchen(g, 48000, 4).unwrap().rechnen(&Stereo::doppelt(x.clone())).unwrap().l;
    assert_eq!(rechne(Referenz::Durch), x);
    assert_eq!(rechne(Referenz::Kubik), x.iter().map(|v| (*v as f64 - (*v as f64).powi(3) / 3.0) as f32).collect::<Vec<_>>());
    assert_eq!(rechne(Referenz::Clip { schwelle: 0.5 }), vec![-0.5, -0.5, -0.5, -0.25, 0.0, 0.1, 0.5, 0.5, 0.5, 0.5]);
    assert_eq!(rechne(Referenz::Tanh { drive: 4.0 }), x.iter().map(|v| (4.0 * *v as f64).tanh() as f32).collect::<Vec<_>>());
}

#[test]
fn ungueltige_werte_werden_abgelehnt() {
    let kompressor = |ratio: f64, knie_db: f64, attack_s: f64, release_s: f64, periode: u32| Referenz::Kompressor { schwelle_db: -18.0, ratio, knie_db, attack_s, release_s, aufholung_db: 0.0, periode };
    let faelle: Vec<(Referenz, u32, &str)> = vec![
        (Referenz::Glocke { f0: 24000.0, q: 1.0, gain_db: 6.0 }, 48000, "f0"),
        (Referenz::Glocke { f0: 22050.0, q: 1.0, gain_db: 6.0 }, 44100, "f0"),
        (Referenz::Glocke { f0: 0.0, q: 1.0, gain_db: 6.0 }, 48000, "f0"),
        (Referenz::Glocke { f0: f64::NAN, q: 1.0, gain_db: 6.0 }, 48000, "f0"),
        (Referenz::Glocke { f0: 1000.0, q: 0.0, gain_db: 6.0 }, 48000, "q"),
        (Referenz::TiefenShelf { f0: 1000.0, q: -1.0, gain_db: 6.0 }, 48000, "q"),
        (Referenz::HoehenShelf { f0: 1000.0, q: 1.0, gain_db: f64::INFINITY }, 48000, "gain_db"),
        (Referenz::Hochpass { f0: 30000.0, ordnung: 2 }, 48000, "f0"),
        (Referenz::Hochpass { f0: 1000.0, ordnung: 3 }, 48000, "ordnung"),
        (Referenz::Tiefpass { f0: 1000.0, ordnung: 0 }, 48000, "ordnung"),
        (Referenz::Tiefpass { f0: 1000.0, ordnung: 16 }, 48000, "ordnung"),
        (Referenz::Verzoegerung { samples: MAX_VERZOEGERUNG + 1 }, 48000, "samples"),
        (Referenz::Clip { schwelle: 0.0 }, 48000, "schwelle"),
        (Referenz::Clip { schwelle: -0.5 }, 48000, "schwelle"),
        (Referenz::Tanh { drive: 0.0 }, 48000, "drive"),
        (Referenz::Tanh { drive: f64::NAN }, 48000, "drive"),
        (kompressor(0.5, 6.0, 0.01, 0.1, 48), 48000, "ratio"),
        (kompressor(4.0, -1.0, 0.01, 0.1, 48), 48000, "knie_db"),
        (kompressor(4.0, 6.0, 0.0, 0.1, 48), 48000, "attack_s"),
        (kompressor(4.0, 6.0, 0.01, -0.1, 48), 48000, "release_s"),
        (kompressor(4.0, 6.0, 0.01, 0.1, 50), 48000, "periode"),
        (kompressor(4.0, 6.0, 0.01, 0.1, 0), 48000, "periode"),
        (kompressor(4.0, 6.0, 0.01, 0.1, MAX_PERIODE + 4), 48000, "periode"),
        (Referenz::Durch, 0, "Abtastrate"),
    ];
    for (geraet, fs, wort) in faelle {
        let fehler = geraet.pruefen(fs).expect_err(&format!("{geraet:?} bei {fs} Hz müsste ungültig sein"));
        assert!(fehler.to_string().contains(wort), "{geraet:?}: Fehlertext „{fehler}“ nennt {wort} nicht");
        assert_eq!(Geraet::neu(&geraet, fs).unwrap_err().to_string(), fehler.to_string());
        if fs > 0 {
            assert!(ReferenzKandidat::versuchen(geraet.clone(), fs, 512).is_err());
            // der Kandidat aus `neu` meldet den Fehler beim Rechnen, statt falsch zu rechnen
            let mut k = ReferenzKandidat::neu(geraet.clone(), fs, 512);
            assert!(k.pruefen().unwrap_err().contains(wort));
            assert!(k.rechnen(&Stereo::stille(16)).is_err());
            assert!(k.neu_starten().is_err());
        }
    }
    // an der Grenze gültig
    assert!(Referenz::Glocke { f0: 23999.0, q: 1.0, gain_db: 0.0 }.pruefen(48000).is_ok());
    assert!(kompressor(1.0, 0.0, 1e-5, 1e-5, 4).pruefen(48000).is_ok());
    // Blockgröße 0 und ungleich lange Kanäle
    assert!(ReferenzKandidat::versuchen(Referenz::Durch, 48000, 0).is_err());
    let mut k = ReferenzKandidat::versuchen(Referenz::Durch, 48000, 64).unwrap();
    assert!(k.rechnen(&Stereo { l: vec![0.0; 3], r: vec![0.0; 4] }).is_err());
}

/// Umstellen ohne Reservierung: Der Vorrat begrenzt Verzögerung und Periode; ein Fehler lässt
/// das Gerät, wie es war; nach dem Umstellen ist der Zustand leer.
#[test]
fn umstellen_im_vorrat() {
    let ein = rauschen(3000);
    let mut g = Geraet::mit_vorrat(1024);
    assert_eq!(g.vorrat(), 1024);
    assert_eq!(g.referenz(), &Referenz::Durch);
    g.einstellen(&Referenz::Verzoegerung { samples: 1024 }, 48000).unwrap();
    assert_eq!(g.latenz(), 1024);
    assert_eq!(g.einstellen(&Referenz::Verzoegerung { samples: 1025 }, 48000), Err(ReferenzFehler::Vorrat { noetig: 1025, vorhanden: 1024 }));
    assert_eq!(g.einstellen(&Referenz::Tiefpass { f0: 1000.0, ordnung: 3 }, 48000), Err(ReferenzFehler::Ordnung { ordnung: 3 }));
    assert_eq!(g.referenz(), &Referenz::Verzoegerung { samples: 1024 }, "nach einem Fehler unverändert");
    for geraet in alle().into_iter().filter(|g| g.speicher() <= 1024) {
        // erst etwas anderes rechnen, damit Zustand im Vorrat steht
        g.einstellen(&Referenz::Verzoegerung { samples: 1000 }, 48000).unwrap();
        let mut muell = ein.clone();
        g.rechnen(&mut muell.l, &mut muell.r);
        g.einstellen(&geraet, 48000).unwrap();
        let mut aus = ein.clone();
        g.rechnen(&mut aus.l, &mut aus.r);
        let frisch = ReferenzKandidat::versuchen(geraet.clone(), 48000, 3000).unwrap().rechnen(&ein).unwrap();
        assert_eq!(bits(&aus.l), bits(&frisch.l), "{geraet:?}");
        assert_eq!(bits(&aus.r), bits(&frisch.r), "{geraet:?}");
        // zurücksetzen ergibt wieder denselben Lauf
        g.zuruecksetzen();
        let mut nochmal = ein.clone();
        g.rechnen(&mut nochmal.l, &mut nochmal.r);
        assert_eq!(bits(&nochmal.l), bits(&frisch.l), "{geraet:?}");
    }
}

/// Die Beschreibung steht als JSON mit dem Feld `geraet` in `fall.json` und im Zustand.
#[test]
fn beschreibung_als_json_und_zustand() {
    let glocke = Referenz::Glocke { f0: 1000.0, q: 0.7071, gain_db: 6.0 };
    assert_eq!(serde_json::to_string(&glocke).unwrap(), r#"{"geraet":"glocke","f0":1000.0,"q":0.7071,"gain_db":6.0}"#);
    assert_eq!(serde_json::to_string(&Referenz::Durch).unwrap(), r#"{"geraet":"durch"}"#);
    assert_eq!(serde_json::from_str::<Referenz>(r#"{"geraet":"tiefen_shelf","f0":200,"q":1,"gain_db":-3}"#).unwrap(), Referenz::TiefenShelf { f0: 200.0, q: 1.0, gain_db: -3.0 });
    for geraet in alle() {
        let json = serde_json::to_string(&geraet).unwrap();
        assert_eq!(serde_json::from_str::<Referenz>(&json).unwrap(), geraet);
        // über die Beschreibung öffnen
        let mut k = kandidat::oeffnen(&format!("referenz:{json}"), 48000, 512).unwrap();
        assert_eq!(k.info().spec, format!("referenz:{json}"));
        assert_eq!(k.info().name, format!("Prüfgerät {}", geraet.name()));
        assert_eq!(k.zustand_holen().unwrap(), json.as_bytes());
        assert_eq!(k.latenz(), geraet.latenz());
    }
    // Zustand setzen stellt um und startet frisch; ungültiger Zustand ändert nichts
    let ein = rauschen(2000);
    let mut k = ReferenzKandidat::versuchen(Referenz::Tanh { drive: 2.0 }, 48000, 512).unwrap();
    k.rechnen(&ein).unwrap();
    k.zustand_setzen(serde_json::to_string(&glocke).unwrap().as_bytes()).unwrap();
    assert_eq!(k.referenz(), &glocke);
    let frisch = ReferenzKandidat::versuchen(glocke.clone(), 48000, 512).unwrap().rechnen(&ein).unwrap();
    assert_eq!(bits(&k.rechnen(&ein).unwrap().l), bits(&frisch.l));
    assert!(k.zustand_setzen(br#"{"geraet":"tiefpass","f0":1000,"ordnung":3}"#).unwrap_err().contains("ordnung"));
    assert!(k.zustand_setzen(b"kein json").is_err());
    assert_eq!(k.referenz(), &glocke);
    assert!(k.parameter().unwrap().is_empty());
    assert!(k.parameter_setzen(1, 0.5).is_err());
}
