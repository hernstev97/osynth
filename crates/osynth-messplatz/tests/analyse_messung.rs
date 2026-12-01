//! Messablauf: Rohaufnahme mit vollständigem Fall, Fehlerfälle, Wiederholbarkeit aufs Bit,
//! CPU-Messung.
use osynth_messplatz::analyse::auswerten;
use osynth_messplatz::aufnahme::{Aufnahme, KandidatInfo, Plan, SCHEMA, Stereo};
use osynth_messplatz::ergebnis::Ergebnis;
use osynth_messplatz::kandidat::{FnKandidat, Kandidat, Parameter};
use osynth_messplatz::messung::{aufnehmen, leistung, plan_impuls_laenge, plan_kennlinie, plan_sprung, plan_sweep_dauer, plan_ton_frei};
use osynth_messplatz::referenz::Referenz;
use osynth_messplatz::signal;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

type Geraet = Box<dyn FnMut(&mut [f32], &mut [f32])>;

fn durchleitung(fs: u32, block: usize, latenz: u32) -> FnKandidat<Geraet> {
    FnKandidat::neu(fs, block, latenz, Box::new(|| Box::new(|_: &mut [f32], _: &mut [f32]| {}) as Geraet))
}

/// Ein Gerät mit Gedächtnis und Verzerrung: Verzögerung um `latenz`, Tiefpass erster Ordnung,
/// dann x − x³/3 und eine träge Pegelminderung. Reicht, um jede Art Messung zu füllen.
fn bunt(fs: u32, latenz: usize) -> FnKandidat<Geraet> {
    FnKandidat::neu(
        fs,
        256,
        latenz as u32,
        Box::new(move || {
            let neu = || (VecDeque::from(vec![0.0f32; latenz]), 0.0f64, 0.0f64);
            let mut zustand = [neu(), neu()];
            Box::new(move |l: &mut [f32], r: &mut [f32]| {
                for (kanal, puffer) in [l, r].into_iter().enumerate() {
                    let (verzoegerung, tief, huelle) = &mut zustand[kanal];
                    for v in puffer.iter_mut() {
                        verzoegerung.push_back(*v);
                        let x = verzoegerung.pop_front().unwrap() as f64;
                        *tief += 0.6 * (x - *tief);
                        let y = *tief - *tief * *tief * *tief / 3.0;
                        *huelle += 0.002 * (y.abs() - *huelle);
                        *v = (y / (1.0 + 2.0 * *huelle)) as f32;
                    }
                }
            }) as Geraet
        }),
    )
}

fn plaene(fs: u32) -> Vec<(&'static str, Plan)> {
    vec![
        ("impuls", plan_impuls_laenge(fs, 8192)),
        ("sweep", plan_sweep_dauer(fs, fs as usize / 2, fs as usize / 8)),
        ("ton", plan_ton_frei(fs, &[1000.0, 5000.0], &[-6.0, 0.0], 8192, 0.1)),
        ("kennlinie", plan_kennlinie(fs, 48, -40.0, 0.0, 2.0, 0.05, 0.01)),
        ("sprung", plan_sprung(fs, 48, &[-30.0, -6.0, -30.0], &[0.1, 0.2, 0.3])),
    ]
}

#[test]
fn aufnahme_fuellt_den_fall() {
    let fs = 44100;
    let latenz = 37usize;
    let mut k = bunt(fs, latenz);
    let soll = Some(Referenz::Glocke { f0: 1000.0, q: 1.0, gain_db: 3.0 });
    for (art, plan) in plaene(fs) {
        let a = aufnehmen(&mut k, &format!("fall-1_{art}.a+b"), plan.clone(), soll.clone()).unwrap();
        assert_eq!(a.fall.schema, SCHEMA);
        assert_eq!(a.fall.name, format!("fall-1_{art}.a+b"));
        assert_eq!(a.fall.abtastrate, fs);
        assert_eq!(a.fall.blockgroesse, 256);
        assert_eq!(a.fall.latenz_gemeldet, latenz as u32);
        assert_eq!(a.fall.kandidat, KandidatInfo { name: "Funktion".into(), spec: "fn".into(), ..Default::default() });
        assert_eq!(a.fall.plan, plan);
        assert_eq!(a.fall.plan.art(), art);
        assert_eq!(a.fall.soll, soll);
        // Testsignal: beide Kanäle gleich, um die Latenz länger als der Plan, am Ende Stille
        let laenge = signal::laenge(&plan);
        assert_eq!(a.stimulus.len(), laenge + latenz);
        assert_eq!(a.stimulus.l, a.stimulus.r);
        assert_eq!(a.stimulus.l, signal::erzeugen(&plan, fs, latenz as u32));
        assert!(a.stimulus.l[laenge..].iter().all(|v| *v == 0.0));
        assert_eq!(a.antwort.l.len(), laenge + latenz);
        assert_eq!(a.antwort.r.len(), laenge + latenz);
        // fall.json lässt sich schreiben und wieder lesen. Verglichen wird ohne die Gleitkommawerte
        // des Plans: serde_json liest sie ohne das Feature `float_roundtrip` nur auf 1 ulp genau.
        let json = serde_json::to_string(&a.fall).unwrap();
        let gelesen: osynth_messplatz::aufnahme::Fall = serde_json::from_str(&json).unwrap();
        assert_eq!(signal::laenge(&gelesen.plan), laenge);
        assert_eq!((gelesen.name, gelesen.abtastrate, gelesen.latenz_gemeldet, gelesen.soll), (a.fall.name.clone(), fs, latenz as u32, soll.clone()));
        assert!(json.contains(&format!("\"art\":\"{art}\"")));
    }
}

#[test]
fn zweimal_messen_ergibt_dieselben_bits() {
    let fs = 48000;
    for (art, plan) in plaene(fs) {
        let lauf = |latenz: usize| {
            let mut k = bunt(fs, latenz);
            // dasselbe Gerät zweimal hintereinander: neu_starten stellt den Anfangszustand her
            let erste = aufnehmen(&mut k, "lauf", plan.clone(), None).unwrap();
            let zweite = aufnehmen(&mut k, "lauf", plan.clone(), None).unwrap();
            assert_eq!(erste, zweite, "{art}: Rohaufnahme nicht wiederholbar");
            let json_1 = serde_json::to_string(&auswerten(&erste).unwrap()).unwrap();
            let json_2 = serde_json::to_string(&auswerten(&zweite).unwrap()).unwrap();
            assert_eq!(json_1, json_2, "{art}: Ergebnis nicht wiederholbar");
            // und ein frisch gebautes Gerät liefert wieder dasselbe
            let dritte = aufnehmen(&mut bunt(fs, latenz), "lauf", plan.clone(), None).unwrap();
            assert_eq!(serde_json::to_string(&auswerten(&dritte).unwrap()).unwrap(), json_1, "{art}: frisches Gerät weicht ab");
            // gültiges JSON, das sich wieder lesen lässt: ein NaN stünde als null in einem
            // Zahlenfeld und ließe das Lesen scheitern
            let gelesen: Ergebnis = serde_json::from_str(&json_1).unwrap_or_else(|e| panic!("{art}: {e}"));
            assert_eq!(gelesen.art(), auswerten(&erste).unwrap().art());
            json_1
        };
        let ohne = lauf(0);
        let mit = lauf(123);
        assert!(ohne.starts_with(&format!("{{\"art\":\"{}\"", match art {
            "impuls" | "sweep" => "frequenzgang",
            "ton" => "harmonische",
            "kennlinie" => "kennlinie",
            _ => "zeitverhalten",
        })));
        // Ton, Kennlinie und Sprung schieben ihre Fenster um die Latenz: dasselbe Ergebnis
        if matches!(art, "ton" | "kennlinie" | "sprung") {
            assert_eq!(ohne, mit, "{art}: Latenz ändert das Ergebnis");
        }
    }
}

#[test]
fn name_und_plan_werden_geprueft() {
    let mut k = durchleitung(48000, 512, 0);
    let plan = plan_impuls_laenge(48000, 1024);
    for name in ["", "Groß", "mit leer", "ä", "a/b"] {
        assert!(aufnehmen(&mut k, name, plan.clone(), None).unwrap_err().contains("Name"), "{name:?}");
    }
    let schlecht = Plan::Kennlinie { periode: 50, segmente: vec![] };
    assert!(aufnehmen(&mut k, "x", schlecht, None).unwrap_err().contains("durch 4"));
    assert!(aufnehmen(&mut k, "x", plan_kennlinie(48000, 48, 0.0, -10.0, 1.0, 0.01, 0.01), None).unwrap_err().contains("keine Segmente"));
}

/// Kandidat, der einen anderen einpackt und Fehler einstreut.
struct Stoerer {
    innen: FnKandidat<Geraet>,
    /// Latenz, die er ab dem ersten `rechnen` meldet
    latenz_danach: u32,
    gerechnet: bool,
    /// so viele Samples schneidet er von der Antwort ab
    kuerzen: usize,
    neustarts: usize,
}

impl Kandidat for Stoerer {
    fn info(&self) -> KandidatInfo {
        self.innen.info()
    }
    fn abtastrate(&self) -> u32 {
        self.innen.abtastrate()
    }
    fn blockgroesse(&self) -> usize {
        self.innen.blockgroesse()
    }
    fn latenz(&mut self) -> u32 {
        if self.gerechnet { self.latenz_danach } else { self.innen.latenz() }
    }
    fn neu_starten(&mut self) -> Result<(), String> {
        self.neustarts += 1;
        self.gerechnet = false;
        self.innen.neu_starten()
    }
    fn rechnen(&mut self, ein: &Stereo) -> Result<Stereo, String> {
        self.gerechnet = true;
        let mut aus = self.innen.rechnen(ein)?;
        aus.l.truncate(ein.len() - self.kuerzen);
        aus.r.truncate(ein.len() - self.kuerzen);
        Ok(aus)
    }
    fn blockzeiten_ns(&self) -> &[u64] {
        self.innen.blockzeiten_ns()
    }
    fn parameter(&mut self) -> Result<Vec<Parameter>, String> {
        self.innen.parameter()
    }
    fn parameter_setzen(&mut self, id: u32, normiert: f64) -> Result<(), String> {
        self.innen.parameter_setzen(id, normiert)
    }
    fn parameter_setzen_text(&mut self, id: u32, text: &str) -> Result<(), String> {
        self.innen.parameter_setzen_text(id, text)
    }
    fn parameter_text(&mut self, id: u32, normiert: f64) -> Result<String, String> {
        self.innen.parameter_text(id, normiert)
    }
    fn zustand_holen(&mut self) -> Result<Vec<u8>, String> {
        self.innen.zustand_holen()
    }
    fn zustand_setzen(&mut self, daten: &[u8]) -> Result<(), String> {
        self.innen.zustand_setzen(daten)
    }
}

#[test]
fn geaenderte_latenz_ist_ein_fehler() {
    let plan = plan_impuls_laenge(48000, 1024);
    let mut gut = Stoerer { innen: durchleitung(48000, 512, 64), latenz_danach: 64, gerechnet: false, kuerzen: 0, neustarts: 0 };
    let a = aufnehmen(&mut gut, "x", plan.clone(), None).unwrap();
    assert_eq!(a.fall.latenz_gemeldet, 64);
    assert_eq!(gut.neustarts, 1, "vor jeder Aufnahme genau ein Neustart");

    let mut wechselt = Stoerer { innen: durchleitung(48000, 512, 64), latenz_danach: 128, gerechnet: false, kuerzen: 0, neustarts: 0 };
    let fehler = aufnehmen(&mut wechselt, "x", plan.clone(), None).unwrap_err();
    assert!(fehler.contains("Latenz") && fehler.contains("64") && fehler.contains("128"), "{fehler}");

    let mut kurz = Stoerer { innen: durchleitung(48000, 512, 0), latenz_danach: 0, gerechnet: false, kuerzen: 5, neustarts: 0 };
    let fehler = aufnehmen(&mut kurz, "x", plan, None).unwrap_err();
    assert!(fehler.contains("Samples"), "{fehler}");
}

#[test]
fn auswertung_weist_kaputte_aufnahmen_ab() {
    let plan = plan_impuls_laenge(48000, 1024);
    let gut = aufnehmen(&mut durchleitung(48000, 512, 0), "x", plan, None).unwrap();
    assert!(auswerten(&gut).is_ok());
    let mut kurz: Aufnahme = gut.clone();
    kurz.antwort.l.pop();
    assert!(auswerten(&kurz).unwrap_err().contains("antwort"));
    let mut nan = gut.clone();
    nan.antwort.r[17] = f32::NAN;
    assert!(auswerten(&nan).unwrap_err().contains("Sample 17"));
    let mut unendlich = gut.clone();
    unendlich.antwort.l[3] = f32::INFINITY;
    assert!(auswerten(&unendlich).is_err());
    let mut plan_kaputt = gut;
    plan_kaputt.fall.plan = Plan::Impuls { vorlauf: 0, hoehe: 0.0, laenge: 1024 };
    assert!(auswerten(&plan_kaputt).unwrap_err().contains("hoehe"));
}

#[test]
fn leistung_zaehlt_volle_bloecke_ohne_die_ersten_zehn() {
    let (fs, block) = (48000u32, 512usize);
    let ergebnis = leistung(&mut durchleitung(fs, block, 0)).unwrap();
    assert_eq!(ergebnis.abtastrate, fs);
    assert_eq!(ergebnis.blockgroesse, block as u32);
    // 10 s = 480000 Samples = 937 volle Blöcke und ein halber; die ersten 10 zählen nicht
    assert_eq!(ergebnis.bloecke, 927);
    assert!((ergebnis.block_dauer_ns - 512.0 / 48000.0 * 1e9).abs() < 1e-6);
    assert!(ergebnis.median_ns <= ergebnis.p99_ns && ergebnis.p99_ns <= ergebnis.max_ns);
    assert!(ergebnis.mittel_ns <= ergebnis.max_ns && ergebnis.mittel_ns > 0.0);
    assert_eq!(ergebnis.last_median_prozent, ergebnis.median_ns / ergebnis.block_dauer_ns * 100.0);
    assert_eq!(ergebnis.last_max_prozent, ergebnis.max_ns / ergebnis.block_dauer_ns * 100.0);
    assert_eq!(ergebnis.cpu_sekunden, None);
    serde_json::to_string(&ergebnis).unwrap();
}

#[test]
fn leistung_liest_die_blockzeit_richtig_ab() {
    // Gerät mit künstlicher Last: jeder Block wartet 200 µs.
    let (fs, block) = (48000u32, 4096usize);
    let last = Duration::from_micros(200);
    let mut k: FnKandidat<Geraet> = FnKandidat::neu(
        fs,
        block,
        0,
        Box::new(move || {
            Box::new(move |_: &mut [f32], _: &mut [f32]| {
                let beginn = Instant::now();
                while beginn.elapsed() < last {
                    std::hint::spin_loop();
                }
            }) as Geraet
        }),
    );
    let ergebnis = leistung(&mut k).unwrap();
    assert_eq!(ergebnis.bloecke, 480000 / 4096 - 10);
    println!("MESSWERT CPU-Messung mit 200 µs Last: Median {:.1} µs, Mittel {:.1} µs, 99 % {:.1} µs, Maximum {:.1} µs, Last {:.3} %", ergebnis.median_ns / 1e3, ergebnis.mittel_ns / 1e3, ergebnis.p99_ns / 1e3, ergebnis.max_ns / 1e3, ergebnis.last_median_prozent);
    assert!(ergebnis.median_ns >= 200_000.0, "Median {} ns", ergebnis.median_ns);
    assert!(ergebnis.median_ns <= 200_000.0 + 50_000.0, "Median {} ns", ergebnis.median_ns);
    assert!(ergebnis.last_median_prozent >= 200e-6 / (4096.0 / 48000.0) * 100.0);

    // zu wenige Blöcke: klarer Fehler statt leerer Statistik
    let fehler = leistung(&mut durchleitung(fs, 48000, 0)).unwrap_err();
    assert!(fehler.contains("Blockzeiten"), "{fehler}");
}
