//! Das Prüf-Plugin durch den echten Plugin-Host (OSY-63, Paket Referenz): Jeder Test startet
//! einen `osynth-plugin-worker`, lädt das gebaute Bundle als CLAP-Plugin und rechnet Blöcke über
//! den gemeinsamen Speicher (`osynth_ipc::engine_roundtrip`), wie die Engine es tut.
//!
//! Gezeigt wird: Zustand setzen und rechnen ist bitgleich zum `ReferenzKandidat`; dasselbe über
//! Parameter-Ereignisse; ein Parameter wirkt genau ab seinem Sample; die Verzögerungen melden
//! ihre Latenz im `Header` und verzögern genau so. Nichts ist hörbar.
use base64::Engine as _;
use osynth_ipc::{EV_PARAM, Ev, Outcome, Request, engine_roundtrip};
use osynth_messplatz::aufnahme::Stereo;
use osynth_messplatz::kandidat::Kandidat;
use osynth_messplatz::referenz::{Referenz, ReferenzKandidat};
use osynth_messplatz::soll;
use osynth_messplatz_pruefplugin::*;
use osynth_plugin_host::{PluginSpec, Worker};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

/// Baut Bundle und Plugin-Prozess (einmal je Testlauf) und nennt den Pfad des Bundles.
fn bundle() -> String {
    static GEBAUT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    GEBAUT
        .get_or_init(|| {
            let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
            let exe = std::env::current_exe().unwrap();
            let release = exe.components().any(|c| c.as_os_str() == "release");
            let mut befehl = std::process::Command::new(cargo);
            befehl.args(["build", "-p", "osynth-messplatz-pruefplugin", "-p", "osynth-plugin-worker"]).current_dir(env!("CARGO_MANIFEST_DIR"));
            if release {
                befehl.arg("--release");
            }
            assert!(befehl.status().expect("cargo").success(), "Prüf-Plugin oder Plugin-Prozess ließ sich nicht bauen");
            let worker = osynth_plugin_host::worker::worker_binary();
            assert!(worker.is_file(), "osynth-plugin-worker fehlt: {}", worker.display());
            let so = worker.parent().unwrap().join(BUNDLE_DATEI);
            so.canonicalize().unwrap_or_else(|_| panic!("{} fehlt", so.display())).to_string_lossy().to_string()
        })
        .clone()
}

/// Ein Plugin im eigenen Prozess.
struct Platz {
    w: Worker,
}

impl Platz {
    fn starten(id: &str, abtastrate: u32) -> Platz {
        let spec = PluginSpec { format: "clap".into(), path: bundle(), id: Some(id.into()), label: format!("Prüf-Plugin {id}") };
        Platz { w: Worker::spawn(&spec, abtastrate).expect("Plugin-Prozess startet") }
    }

    /// Einen Block rechnen (höchstens 4096 Samples), mit Parameter-Ereignissen.
    fn block(&mut self, l: &[f32], r: &[f32], ereignisse: &[Ev]) -> (Vec<f32>, Vec<f32>) {
        self.block_mit(l, r, ereignisse, 0)
    }

    /// Wie `block`; `neben_gefuellt` sagt dem Plugin-Prozess, welche Neben-Eingänge gefüllt sind.
    fn block_mit(&mut self, l: &[f32], r: &[f32], ereignisse: &[Ev], neben_gefuellt: u32) -> (Vec<f32>, Vec<f32>) {
        let n = l.len();
        let h = self.w.shm.header();
        let nev = unsafe {
            h.input_mut(0, n).copy_from_slice(l);
            h.input_mut(1, n).copy_from_slice(r);
            h.events_copy_from(ereignisse)
        };
        h.n_events.store(nev as u32, Ordering::Release);
        h.neben_ein_gefuellt.store(neben_gefuellt, Ordering::Release);
        let (ergebnis, _) = engine_roundtrip(h, n as u32, 5_000_000_000);
        assert_eq!(ergebnis, Outcome::Ok, "Block ist ausgefallen");
        unsafe { (h.output_slice(0, n).to_vec(), h.output_slice(1, n).to_vec()) }
    }

    /// Ein Signal in Blöcken rechnen; `ereignisse` nennt (Sample im Signal, ID, natürlicher Wert).
    fn rechnen(&mut self, ein: &Stereo, blockgroesse: usize, ereignisse: &[(usize, u32, f64)]) -> Stereo {
        let mut aus = Stereo::default();
        let mut start = 0;
        while start < ein.len() {
            let ende = (start + blockgroesse).min(ein.len());
            let ev: Vec<Ev> = ereignisse
                .iter()
                .filter(|(t, _, _)| (start..ende).contains(t))
                .map(|(t, id, wert)| Ev { offset: (t - start) as u32, kind: EV_PARAM, param_id: *id, value: normiert(*id, *wert).unwrap(), ..Default::default() })
                .collect();
            let (l, r) = self.block(&ein.l[start..ende], &ein.r[start..ende], &ev);
            aus.l.extend(l);
            aus.r.extend(r);
            start = ende;
        }
        aus
    }

    fn zustand_setzen(&mut self, r: &Referenz) -> Result<(), String> {
        self.zustand_setzen_roh(&serde_json::to_vec(r).unwrap())
    }

    fn zustand_setzen_roh(&mut self, daten: &[u8]) -> Result<(), String> {
        self.w.set_state(&base64::engine::general_purpose::STANDARD.encode(daten))
    }

    fn zustand(&mut self) -> Referenz {
        let b64 = self.w.get_state().expect("Zustand holen");
        serde_json::from_slice(&base64::engine::general_purpose::STANDARD.decode(b64).unwrap()).expect("Zustand ist eine Beschreibung")
    }

    /// Latenz, wie die Engine sie sieht.
    fn latenz(&self) -> u32 {
        self.w.shm.header().plugin_latency.load(Ordering::Acquire)
    }

    /// Wartet, bis der Plugin-Prozess die Latenz `soll` gemeldet hat (höchstens 3 s).
    fn latenz_abwarten(&self, soll: u32) -> Duration {
        let t0 = Instant::now();
        while self.latenz() != soll {
            assert!(t0.elapsed() < Duration::from_secs(3), "Latenz im Header ist {}, erwartet {soll}", self.latenz());
            std::thread::sleep(Duration::from_millis(1));
        }
        t0.elapsed()
    }

    /// Parameterliste des Plugin-Prozesses: (ID, normiert, Anzeige).
    fn parameter(&mut self) -> Vec<(u32, f64, String)> {
        let antwort = self.w.request(&Request::Params).unwrap();
        let info = antwort.info.expect("Parameterliste");
        info["params"].as_array().unwrap().iter().map(|p| (p["id"].as_u64().unwrap() as u32, p["value"].as_f64().unwrap(), p["text"].as_str().unwrap().to_string())).collect()
    }
}

/// Je Geräteart eine Einstellung, mit krummen Zahlen (17 Stellen im JSON).
fn alle() -> Vec<Referenz> {
    vec![
        Referenz::Durch,
        Referenz::Verzoegerung { samples: 100 },
        Referenz::Glocke { f0: 1000.0 * 2f64.powf(1.0 / 3.0), q: 1.1 / 2f64.sqrt(), gain_db: 20.0 * 1.5f64.log10() },
        Referenz::TiefenShelf { f0: 200.3, q: 0.71, gain_db: -7.3 },
        Referenz::HoehenShelf { f0: 6000.7, q: 0.9, gain_db: 12.1 },
        Referenz::Hochpass { f0: 301.1, ordnung: 8 },
        Referenz::Tiefpass { f0: 2999.9, ordnung: 1 },
        Referenz::Tiefpass { f0: 5000.0 / 3.0, ordnung: 4 },
        Referenz::Kubik,
        Referenz::Clip { schwelle: 0.3 },
        Referenz::Tanh { drive: 3.7 },
        Referenz::Kompressor { schwelle_db: -18.1, ratio: 3.3, knie_db: 6.6, attack_s: 0.0013, release_s: 0.047, aufholung_db: 3.7, periode: 48 },
        Referenz::Bandkompressor { schwelle_db: -18.1, ratio: 3.3, knie_db: 6.6, attack_s: 0.0013, release_s: 0.047, periode: 48, kamm: 12, sidechain: false },
        Referenz::LinFir { f0: 500.0, samples: 0 },
        Referenz::Weiche { f0: 1234.5, typ: 2, zweig: 3 },
        Referenz::Weiche { f0: 800.0, typ: 1, zweig: 2 },
        Referenz::Weiche { f0: 2000.0, typ: 0, zweig: 4 },
    ]
}

fn rauschen(n: usize) -> Stereo {
    let mut s = 0xD1B5_4A32_D192_ED03u64;
    let mut naechstes = move || {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((s >> 40) as f64 / (1u64 << 24) as f64) * 2.0 - 1.0
    };
    let l = (0..n).map(|i| (naechstes() * [1.0, 0.03, 0.4][(i / 2500) % 3]) as f32).collect();
    let r = (0..n).map(|i| (naechstes() * [0.2, 1.0, 0.01][(i / 2500) % 3]) as f32).collect();
    Stereo { l, r }
}

fn bits(v: &[f32]) -> Vec<u32> {
    v.iter().map(|x| x.to_bits()).collect()
}

fn gleich(a: &Stereo, b: &Stereo, was: &str) {
    assert_eq!(a.len(), b.len(), "{was}: Länge");
    if let Some(i) = (0..a.len()).find(|i| a.l[*i].to_bits() != b.l[*i].to_bits() || a.r[*i].to_bits() != b.r[*i].to_bits()) {
        panic!("{was}: erstes abweichendes Sample {i}: ({}, {}) gegen ({}, {})", a.l[i], a.r[i], b.l[i], b.r[i]);
    }
}

fn referenz(r: &Referenz, abtastrate: u32, ein: &Stereo) -> Stereo {
    ReferenzKandidat::versuchen(r.clone(), abtastrate, 512).unwrap().rechnen(ein).unwrap()
}

/// Der Neben-Eingang (Sidechain) kommt beim Gerät an: Der Bandkompressor regelt nach dem Ton an
/// der Sidechain, bitgleich zum Gerät im selben Programm. Ohne gefüllten Neben-Eingang sieht
/// sein Detektor Stille und lässt das Hauptsignal unverändert.
#[test]
fn sidechain_erreicht_das_geraet() {
    use osynth_messplatz::referenz::Geraet;
    let fs = 48000;
    let n = 20_000usize;
    let ton = |amplitude: f32| -> Vec<f32> { (0..n).map(|i| amplitude * (2.0 * std::f32::consts::PI * (i % 48) as f32 / 48.0).sin()).collect() };
    let haupt = Stereo::doppelt(ton(0.1));
    let neben = Stereo::doppelt(ton(0.3));
    let r = Referenz::Bandkompressor { schwelle_db: -30.0, ratio: 4.0, knie_db: 6.0, attack_s: 0.01, release_s: 0.1, periode: 48, kamm: 0, sidechain: true };
    let mut p = Platz::starten(ID_PRUEFGERAET, fs);
    p.zustand_setzen(&r).unwrap();
    let h = p.w.shm.header();
    let bus = h.neben_ein_bus(0).expect("das Prüf-Plugin meldet einen Neben-Eingang");
    assert_eq!((bus.kanaele, bus.im_vorrat), (2, 2));
    let block = 512;
    let mut aus = Stereo::default();
    let mut geraet = Geraet::neu(&r, fs).unwrap();
    let mut soll = haupt.clone();
    for start in (0..n).step_by(block) {
        let ende = (start + block).min(n);
        for (c, kanal) in [&neben.l, &neben.r].into_iter().enumerate() {
            unsafe { p.w.shm.neben_kanal(bus.erster as usize + c).unwrap()[..ende - start].copy_from_slice(&kanal[start..ende]) };
        }
        let (l, r_aus) = p.block_mit(&haupt.l[start..ende], &haupt.r[start..ende], &[], 1);
        aus.l.extend(l);
        aus.r.extend(r_aus);
        geraet.kanal_mit(0, &mut soll.l[start..ende], Some(&neben.l[start..ende]));
        geraet.kanal_mit(1, &mut soll.r[start..ende], Some(&neben.r[start..ende]));
    }
    gleich(&aus, &soll, "Bandkompressor mit Sidechain");
    // eingeschwungen: Auslöser bei −10,46 dBFS, Schwelle −30, Ratio 4 → Minderung 0,75 · 19,54 dB
    let verstaerkung = 20.0 * (aus.l[n - 12].abs() as f64 / haupt.l[n - 12].abs() as f64).log10();
    let erwartet = -0.75 * (20.0 * 0.3f64.log10() + 30.0);
    assert!((verstaerkung - erwartet).abs() < 1e-3, "{verstaerkung} dB statt {erwartet} dB");
    // ohne Neben-Eingang: frisches Gerät, Hauptsignal bleibt
    p.zustand_setzen(&r).unwrap();
    gleich(&p.rechnen(&haupt, block, &[]), &haupt, "Bandkompressor ohne Sidechain-Signal");
}

/// Werkseinstellung: Durchleitung, bitgleich, Latenz 0.
#[test]
fn werkseinstellung_ist_durchleitung() {
    let ein = rauschen(10000);
    let mut p = Platz::starten(ID_PRUEFGERAET, 48000);
    assert_eq!(p.latenz(), 0);
    assert_eq!(p.zustand(), Referenz::Durch);
    gleich(&p.rechnen(&ein, 4096, &[]), &ein, "Durchleitung");
    let info = p.w.info().unwrap();
    assert_eq!(info["id"], ID_PRUEFGERAET);
    // Haupt-Eingang und Neben-Eingang (Sidechain)
    assert_eq!(info["audio_ports_in"], serde_json::json!([2, 2]));
    assert_eq!(info["audio_ports_out"], serde_json::json!([2]));
    assert_eq!(info["latency_samples"], 0);
}

/// Zustand setzen (JSON der Beschreibung) und rechnen: bitgleich zum `ReferenzKandidat`, für
/// jede Geräteart, bei drei Abtastraten und verschiedenen Blockgrößen.
#[test]
fn zustand_setzen_ist_bitgleich() {
    let ein = rauschen(3 * 4096 + 777);
    for (fs, block) in [(44100, 512), (48000, 4096), (96000, 100)] {
        let mut p = Platz::starten(ID_PRUEFGERAET, fs);
        for r in alle() {
            p.zustand_setzen(&r).unwrap_or_else(|e| panic!("{r:?}: {e}"));
            assert_eq!(p.zustand(), r, "Zustand kommt auf das Bit genau zurück");
            gleich(&p.rechnen(&ein, block, &[]), &referenz(&r, fs, &ein), &format!("{r:?} bei {fs} Hz, Block {block}"));
        }
        // derselbe Zustand noch einmal: wieder ein frisches Gerät
        let glocke = alle()[2].clone();
        p.zustand_setzen(&glocke).unwrap();
        p.rechnen(&ein, block, &[]);
        p.zustand_setzen(&glocke).unwrap();
        gleich(&p.rechnen(&ein, block, &[]), &referenz(&glocke, fs, &ein), "Zustand zweimal gesetzt");
    }
}

/// Dasselbe über Parameter-Ereignisse am ersten Sample: Das Plugin rechnet bitgleich das Gerät
/// zu den Werten, die bei ihm ankommen. Für die nicht negativen Größen kommt jeder Wert exakt
/// an; ein krummer dB-Wert kommt um die Rundung des normierten Werts verschoben an, was den
/// Frequenzgang um weniger als 10⁻⁹ dB ändert.
#[test]
fn parameter_ereignisse_sind_bitgleich() {
    let ein = rauschen(2 * 4096 + 321);
    let frequenzen: Vec<f64> = (0..20).map(|i| 20.0 * 1000f64.powf(i as f64 / 19.0)).collect();
    let mut groesste_db = 0f64;
    let mut exakt = 0;
    for (fs, block) in [(44100, 512), (96000, 4096)] {
        for r in alle() {
            // die Werte, die nach der Umrechnung des Hosts beim Plugin ankommen
            let angekommen: Vec<(u32, f64)> = einstellung(&r).into_iter().map(|(id, wert)| (id, natuerlich(id, normiert(id, wert).unwrap()).unwrap())).collect();
            let mut werte = standardwerte();
            for (id, wert) in &angekommen {
                werte[*id as usize - 1] = *wert;
            }
            let wirklich = referenz_aus_werten(&werte);
            if wirklich == r {
                exakt += 1;
            } else {
                // nur dB-Größen dürfen abweichen, und nur um die Rundung
                for ((id, soll), (_, ist)) in einstellung(&r).iter().zip(&angekommen) {
                    assert!(soll == ist || (beschreibung(*id).unwrap().min < 0.0 && (soll - ist).abs() <= 2e-14), "{r:?}: Parameter {id} kommt als {ist} an statt {soll}");
                }
                if let (Some(a), Some(b)) = (soll::frequenzgang(&r, fs, &frequenzen), soll::frequenzgang(&wirklich, fs, &frequenzen)) {
                    for (a, b) in a.iter().zip(&b) {
                        let d = (20.0 * (a.0.hypot(a.1) / b.0.hypot(b.1)).log10()).abs();
                        groesste_db = groesste_db.max(d);
                        assert!(d <= 1e-9, "{r:?}: Frequenzgang weicht {d:e} dB ab");
                    }
                }
            }
            let mut p = Platz::starten(ID_PRUEFGERAET, fs);
            let ereignisse: Vec<(usize, u32, f64)> = einstellung(&r).into_iter().map(|(id, wert)| (0, id, wert)).collect();
            let aus = p.rechnen(&ein, block, &ereignisse);
            gleich(&aus, &referenz(&wirklich, fs, &ein), &format!("{r:?} über Parameter bei {fs} Hz"));
            // der Hauptthread kennt die Werte: Zustand und Parameterliste
            assert_eq!(p.zustand(), wirklich);
            let liste = p.parameter();
            assert_eq!(liste.len(), ANZAHL);
            for (id, wert) in &angekommen {
                let (_, n, anzeige) = liste.iter().find(|(i, _, _)| i == id).unwrap();
                assert_eq!(natuerlich(*id, *n), Some(*wert), "{r:?}: Parameter {id}");
                assert_eq!(anzeige, &text_string(*id, *wert));
            }
        }
    }
    println!("Parameter: {exakt} von {} Einstellungen kommen exakt an; die übrigen (krumme dB-Werte) ändern den Frequenzgang um höchstens {groesste_db:.3e} dB", 2 * alle().len());
}

/// Ein Parameter wirkt ohne Glättung genau ab dem Sample seines Ereignisses: davor das alte
/// Gerät, ab dort das neue mit leerem Zustand.
#[test]
fn parameter_wirkt_ab_dem_sample() {
    let ein = rauschen(3 * 512);
    let ab = |von: usize| Stereo { l: ein.l[von..].to_vec(), r: ein.r[von..].to_vec() };
    let glocke = Referenz::Glocke { f0: 1500.0, q: 2.0, gain_db: 9.0 };
    let glocke2 = Referenz::Glocke { f0: 1500.0, q: 2.0, gain_db: -6.0 };
    let (t1, t2) = (512 + 37, 2 * 512 + 499);
    let mut p = Platz::starten(ID_PRUEFGERAET, 48000);
    let mut ereignisse: Vec<(usize, u32, f64)> = einstellung(&glocke).into_iter().map(|(id, wert)| (t1, id, wert)).collect();
    // ein Parameter, den die Glocke nicht hat, mittendrin: ändert nichts
    ereignisse.push((t1 + 100, PARAM_DRIVE, 9.0));
    ereignisse.push((t2, PARAM_GAIN_DB, -6.0));
    let aus = p.rechnen(&ein, 512, &ereignisse);
    // bis t1 Durchleitung
    assert_eq!(bits(&aus.l[..t1]), bits(&ein.l[..t1]));
    assert_eq!(bits(&aus.r[..t1]), bits(&ein.r[..t1]));
    // ab t1 eine frische Glocke, die das Signal ab t1 bekommt
    let a = referenz(&glocke, 48000, &ab(t1));
    assert_eq!(bits(&aus.l[t1..t2]), bits(&a.l[..t2 - t1]));
    assert_eq!(bits(&aus.r[t1..t2]), bits(&a.r[..t2 - t1]));
    // ab t2 eine frische Glocke mit dem neuen Gain
    let b = referenz(&glocke2, 48000, &ab(t2));
    assert_eq!(bits(&aus.l[t2..]), bits(&b.l));
    assert_eq!(bits(&aus.r[t2..]), bits(&b.r));
    assert_eq!(p.zustand(), glocke2);
}

/// Die festen Verzögerungen melden ihre Latenz ab dem Laden im `Header` und verzögern genau so.
#[test]
fn feste_verzoegerungen_melden_latenz_und_verzoegern_genau() {
    let ein = rauschen(3 * 4096 + 5);
    for (n, id) in FESTE_VERZOEGERUNGEN {
        assert_eq!(id_feste_verzoegerung(n), Some(id));
        for (fs, block) in [(44100, 4096), (96000, 512)] {
            let mut p = Platz::starten(id, fs);
            // sofort nach dem Start, ohne zu warten
            assert_eq!(p.latenz(), n, "{id}: Latenz im Header gleich nach dem Laden");
            assert_eq!(p.w.info().unwrap()["latency_samples"], n);
            let aus = p.rechnen(&ein, block, &[]);
            let n = n as usize;
            assert!(aus.l[..n].iter().chain(&aus.r[..n]).all(|x| *x == 0.0), "{id}: Stille am Anfang");
            assert_eq!(bits(&aus.l[n..]), bits(&ein.l[..ein.len() - n]), "{id}: links um {n} Samples verzögert");
            assert_eq!(bits(&aus.r[n..]), bits(&ein.r[..ein.len() - n]), "{id}: rechts um {n} Samples verzögert");
            gleich(&aus, &referenz(&Referenz::Verzoegerung { samples: n as u32 }, fs, &ein), id);
            assert_eq!(p.latenz(), n as u32);
            // feste Plugins haben weder Parameter noch Zustand
            assert!(p.parameter().is_empty());
            assert!(p.w.get_state().is_err());
        }
    }
    assert_eq!(id_feste_verzoegerung(63), None);
}

/// Verzögerung über den Zustand des einstellbaren Plugins: Die Latenz steht kurz nach dem
/// Setzen im `Header` (der Plugin-Prozess liest sie in seiner nächsten Runde), und es verzögert
/// genau so. Zurück auf ein anderes Gerät geht sie wieder auf 0.
#[test]
fn verzoegerung_ueber_zustand_meldet_latenz() {
    let ein = rauschen(3 * 4096 + 5);
    let mut laengste = Duration::ZERO;
    let mut p = Platz::starten(ID_PRUEFGERAET, 48000);
    assert_eq!(p.latenz(), 0);
    for n in [64u32, 4097, 1, 1000, MAX_SAMPLES] {
        let r = Referenz::Verzoegerung { samples: n };
        p.zustand_setzen(&r).unwrap();
        laengste = laengste.max(p.latenz_abwarten(n));
        assert_eq!(p.w.info().unwrap()["latency_samples"], n);
        if (n as usize) < ein.len() {
            gleich(&p.rechnen(&ein, 4096, &[]), &referenz(&r, 48000, &ein), &format!("Verzögerung {n} über Zustand"));
        }
        assert_eq!(p.latenz(), n);
        p.zustand_setzen(&Referenz::Kubik).unwrap();
        laengste = laengste.max(p.latenz_abwarten(0));
    }
    println!("Latenz über Zustand: längste Wartezeit, bis der Header den neuen Wert zeigt: {laengste:?}");
}

/// Verzögerung über Parameter-Ereignisse: verzögert ab dem Ereignis; die Latenz meldet der
/// Hauptthread des Plugins nach (`request_callback`).
#[test]
fn verzoegerung_ueber_parameter_meldet_latenz() {
    let ein = rauschen(2 * 4096);
    for n in [64u32, 4097] {
        let r = Referenz::Verzoegerung { samples: n };
        let mut p = Platz::starten(ID_PRUEFGERAET, 44100);
        let ereignisse: Vec<(usize, u32, f64)> = einstellung(&r).into_iter().map(|(id, wert)| (0, id, wert)).collect();
        gleich(&p.rechnen(&ein, 4096, &ereignisse), &referenz(&r, 44100, &ein), &format!("Verzögerung {n} über Parameter"));
        p.latenz_abwarten(n);
        assert_eq!(p.zustand(), r);
    }
}

/// Ungültige Zustände lehnt das Plugin ab und rechnet weiter wie zuvor.
#[test]
fn ungueltiger_zustand_wird_abgelehnt() {
    let ein = rauschen(5000);
    let glocke = Referenz::Glocke { f0: 700.0, q: 1.5, gain_db: -4.0 };
    let mut p = Platz::starten(ID_PRUEFGERAET, 44100);
    p.zustand_setzen(&glocke).unwrap();
    for schlecht in [
        &b"kein json"[..],
        br#"{"geraet":"hall"}"#,
        br#"{"geraet":"glocke","f0":1000}"#,
        br#"{"geraet":"tiefpass","f0":1000,"ordnung":3}"#,
        br#"{"geraet":"glocke","f0":22050,"q":1,"gain_db":0}"#,
        br#"{"geraet":"glocke","f0":1000,"q":0,"gain_db":0}"#,
        br#"{"geraet":"glocke","f0":1000,"q":1,"gain_db":100}"#,
        br#"{"geraet":"verzoegerung","samples":65537}"#,
        br#"{"geraet":"kompressor","schwelle_db":-18,"ratio":4,"knie_db":6,"attack_s":0.01,"release_s":0.1,"aufholung_db":0,"periode":50}"#,
        br#"{"geraet":"clip","schwelle":0}"#,
    ] {
        assert!(p.zustand_setzen_roh(schlecht).is_err(), "{} müsste abgelehnt werden", String::from_utf8_lossy(schlecht));
        assert_eq!(p.zustand(), glocke, "nach {}", String::from_utf8_lossy(schlecht));
    }
    gleich(&p.rechnen(&ein, 512, &[]), &referenz(&glocke, 44100, &ein), "Glocke nach abgelehnten Zuständen");
}

/// Ergeben Parameter kein gültiges Gerät, ist der Ausgang still, bis sie wieder gültig sind.
#[test]
fn ungueltige_parameter_sind_still() {
    let ein = rauschen(3 * 512);
    let mut p = Platz::starten(ID_PRUEFGERAET, 48000);
    let ereignisse = [(0, PARAM_GERAET, GERAET_TIEFPASS), (0, PARAM_F0, 2000.0), (0, PARAM_ORDNUNG, 3.0), (700, PARAM_ORDNUNG, 4.0)];
    let aus = p.rechnen(&ein, 512, &ereignisse);
    assert!(aus.l[..700].iter().chain(&aus.r[..700]).all(|x| *x == 0.0), "Ordnung 3: still");
    let ab = Stereo { l: ein.l[700..].to_vec(), r: ein.r[700..].to_vec() };
    let soll = referenz(&Referenz::Tiefpass { f0: 2000.0, ordnung: 4 }, 48000, &ab);
    assert_eq!(bits(&aus.l[700..]), bits(&soll.l));
    assert_eq!(bits(&aus.r[700..]), bits(&soll.r));
}

/// Der Plugin-Prozess selbst reserviert beim Rechnen nichts (Zählung des Hosts), und zwei
/// frische Prozesse liefern dieselben Samples.
#[test]
fn wiederholbar_und_ohne_reservierung_im_host() {
    let ein = rauschen(4 * 4096);
    let r = Referenz::Kompressor { schwelle_db: -24.0, ratio: 4.0, knie_db: 6.0, attack_s: 0.005, release_s: 0.08, aufholung_db: 4.0, periode: 48 };
    let lauf = || {
        let mut p = Platz::starten(ID_PRUEFGERAET, 48000);
        p.zustand_setzen(&r).unwrap();
        let aus = p.rechnen(&ein, 4096, &[]);
        assert_eq!(p.w.shm.header().host_allocs.load(Ordering::Relaxed), 0, "Reservierung im Host-Code des Plugin-Prozesses");
        aus
    };
    let (a, b) = (lauf(), lauf());
    gleich(&a, &b, "zwei Läufe");
    gleich(&a, &referenz(&r, 48000, &ein), "Kompressor");
}
