//! Eigene Geräte (OSY-29 Kanal-EQ, OSY-58 Kompressor) im Audio-Kern: Wirkung in der Kette,
//! Wertänderung ohne Neuaufbau und ohne Knacken, Umgehen, Reihenfolge mit einem fremden Plugin,
//! Sidechain, Umbau des Graphen bei laufendem Ton, Neu-Verbinden, keine Reservierung im
//! Audio-Thread, Denormal-Schutz.
//!
//! Die Tests prüfen Eigenschaften, die für jedes richtige Gerät gelten (Ausgang −12 dB senkt den
//! Pegel um 12 dB, umgangen ist bitgleich zum Eingang, kein Sprung zwischen zwei Samples). Sie
//! hängen nicht davon ab, wie EQ und Kompressor im Einzelnen klingen.
//!
//! Nichts ist hörbar: alles rendert in Puffer.
mod hilfe;
use assert_no_alloc::{assert_no_alloc, violation_count};
use hilfe::*;
use osynth_engine::{Befehl, Ereignis, PluginZustand, Pruefstand, sidechain_quellen};
use osynth_geraete::AbgriffOrt;
use osynth_modell::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

/// Amplitude des Testtons
const AMP: f32 = 0.5;
/// Größter erlaubter Schritt der Hüllkurve zwischen zwei Samples. Ein harter Sprung um 12 dB
/// wäre 0,37; eine Glättung, die langsamer als etwa 1 ms ist, bleibt weit darunter.
const SCHRITT_MAX: f32 = 0.01;

/// Quadratur-Ton: links Sinus, rechts Kosinus. Die Hüllkurve `sqrt(l² + r²)` ist konstant
/// [`AMP`], solange beide Kanäle gleich behandelt werden; eine Pegeländerung zeigt sich in ihr
/// Sample für Sample, ein Knacken als Sprung.
fn quadratur(d: &Path, sek: f64, rate: u32) -> SampleVerweis {
    let n = (rate as f64 * sek) as usize;
    let w = std::f64::consts::TAU * 100.0 / rate as f64;
    let l: Vec<f32> = (0..n).map(|i| ((w * i as f64).sin() * AMP as f64) as f32).collect();
    let r: Vec<f32> = (0..n).map(|i| ((w * i as f64).cos() * AMP as f64) as f32).collect();
    wav(d, "quadratur.wav", &[l, r], rate)
}

fn huelle(l: &[f32], r: &[f32]) -> Vec<f32> {
    l.iter().zip(r).map(|(a, b)| (a * a + b * b).sqrt()).collect()
}

fn groesster_schritt(h: &[f32]) -> f32 {
    h.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max)
}

fn in_db(x: f32) -> f64 {
    20.0 * (x as f64).log10()
}

/// Audiospur mit dem Quadratur-Ton (`sek` Sekunden ab Schlag 0, ohne Kantenblende).
fn ton_spur(p: &mut Projekt, d: &Path, name: &str, sek: f64) -> usize {
    let s = quadratur(d, sek, SR);
    let t = p.spur_hinzufuegen(name, SpurArt::Audio);
    let mut a = AudioClip::neu(s);
    a.ohne_kantenblende = true;
    t.clip_hinzufuegen("Ton", 0.0, sek * 2.0, ClipInhalt::Audio(a));
    p.spuren.len() - 1
}

/// Audiospur mit Gleichspannung (links `l`, rechts `r`).
fn gleich_spur(p: &mut Projekt, d: &Path, name: &str, l: f32, r: f32, sek: f64) -> usize {
    let s = wav(d, &format!("{name}.wav"), &gleich(l, r, sek), SR);
    let t = p.spur_hinzufuegen(name, SpurArt::Audio);
    let mut a = AudioClip::neu(s);
    a.ohne_kantenblende = true;
    t.clip_hinzufuegen(name, 0.0, sek * 2.0, ClipInhalt::Audio(a));
    p.spuren.len() - 1
}

fn plugin_mut<'a>(p: &'a mut Projekt, id: &str) -> &'a mut Plugin {
    p.spuren
        .iter_mut()
        .map(|s| &mut s.kanal)
        .chain(p.busse.iter_mut().map(|b| &mut b.kanal))
        .chain(std::iter::once(&mut p.master))
        .flat_map(|k| k.geraete.iter_mut())
        .find(|g| g.id == id)
        .expect("Gerät im Projekt")
}

/// Parameter eines eigenen Geräts im Modell setzen (natürlicher Wert).
fn setzen(p: &mut Projekt, id: &str, param: u32, wert: f64) {
    assert!(plugin_mut(p, id).eigen.as_mut().expect("eigenes Gerät").setzen(param, wert), "Parameter {param}");
}

fn eq(k: &mut Kanal) -> String {
    k.eigenes_geraet_hinzufuegen(EigenArt::KanalEq).id.clone()
}

fn komp(k: &mut Kanal) -> String {
    k.eigenes_geraet_hinzufuegen(EigenArt::Kompressor).id.clone()
}

fn fehler(ev: &[Ereignis]) -> Vec<String> {
    ev.iter()
        .filter_map(|e| match e {
            Ereignis::Fehler(f) => Some(f.clone()),
            _ => None,
        })
        .collect()
}

/// Alle Werte der Hüllkurve liegen `soll_db` unter [`AMP`] (auf 0,05 dB).
fn pegel_pruefen(h: &[f32], soll_db: f64, wo: &str) {
    for (i, x) in h.iter().enumerate() {
        let ist = in_db(*x / AMP);
        assert!((ist - soll_db).abs() < 0.05, "{wo}: Sample {i} liegt bei {ist:.3} dB statt {soll_db} dB");
    }
}

#[test]
fn eq_wirkt_in_der_kette_und_wird_gemeldet() {
    let d = ordner("eigen-wirkt");
    let mut p = Projekt::neu("Eigen", 120.0);
    let t = ton_spur(&mut p, &d, "Ton", 2.0);
    let id = eq(&mut p.spuren[t].kanal);
    let kp = komp(&mut p.master);
    plugin_mut(&mut p, &kp).umgangen = true;
    setzen(&mut p, &id, eq_param::AUSGANG, -12.0);
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    let [l, r] = ps.rendern(24_000, 256);
    // von Anfang an auf dem Wert aus dem Projekt (kein Einschwingen von 0 dB her)
    pegel_pruefen(&huelle(&l, &r), -12.0, "EQ mit Ausgang −12 dB");

    // Meldungen an die Oberfläche
    let st = ps.status();
    for g in [&id, &kp] {
        assert!(st.plugins.contains(&(g.clone(), PluginZustand::Laeuft)), "{:?}", st.plugins);
        assert!(st.neben_eingaenge.contains(&(g.clone(), vec![2])), "{:?}", st.neben_eingaenge);
        assert!(st.plugin_cpu.iter().any(|(i, c)| i == g && c.is_finite() && *c >= 0.0), "{:?}", st.plugin_cpu);
    }
    let geteilt = ps.geraet(&id).expect("geteilter Zustand");
    assert_eq!(geteilt.art, EigenArt::KanalEq);
    assert_eq!(geteilt.anzeige.abtastrate.load(Ordering::Relaxed), SR);
    assert_eq!(geteilt.anzeige.bloecke.load(Ordering::Relaxed), 24_000u64.div_ceil(256));
    let ein = geteilt.anzeige.ein_spitze[0].tauschen(0.0);
    let aus = geteilt.anzeige.aus_spitze[0].tauschen(0.0);
    assert!((ein - AMP).abs() < 1e-3, "Spitze am Eingang {ein}");
    assert!((in_db(aus / ein) + 12.0).abs() < 0.05, "Spitze am Ausgang {aus}");
    assert!(ps.geraet("gibt-es-nicht").is_none());

    // Parameterliste wie bei fremden Plugins: normiert, mit Text
    let liste = ps.plugin_parameter(&id);
    let bereich = param_bereich(EigenArt::KanalEq, eq_param::AUSGANG).unwrap();
    let a = liste.iter().find(|q| q.id == eq_param::AUSGANG).expect("Ausgang in der Liste");
    assert_eq!(a.text, "−12,0 dB");
    assert!((a.wert - bereich.normiert(-12.0)).abs() < 1e-12 && (a.standard - bereich.normiert(bereich.standard)).abs() < 1e-12);
    assert!(a.automatisierbar && a.stufen == 0 && !a.name.is_empty());
    let liste = ps.plugin_parameter(&kp);
    let typ = liste.iter().find(|q| q.id == komp_param::TYP).expect("Typ in der Liste");
    assert_eq!(typ.stufen, KompTyp::ALLE.len() as u32);
    assert_eq!(liste.len(), EigenArt::Kompressor.standard().parameter().len());

    // nichts davon geht an den Plugin-Host: kein Ladefehler, kein Zustand, kein Fenster
    ps.befehl(Befehl::PluginZustaendeHolen);
    ps.befehl(Befehl::PluginFensterOeffnen { plugin_id: id.clone(), skalierung: 1.0 });
    ps.befehl(Befehl::PluginFensterSchliessen { plugin_id: id.clone() });
    ps.befehl(Befehl::PluginNeuStarten { plugin_id: id.clone() });
    std::thread::sleep(Duration::from_millis(300));
    let ev = ps.ereignisse();
    assert!(ev.is_empty(), "eigene Geräte sind beim Plugin-Host gelandet: {ev:?}");
    assert!(ps.status().plugins.contains(&(id.clone(), PluginZustand::Laeuft)));
}

#[test]
fn wertaenderung_ohne_neuaufbau_und_ohne_knacken() {
    let d = ordner("eigen-wert");
    let mut p = Projekt::neu("Eigen", 120.0);
    let t = ton_spur(&mut p, &d, "Ton", 4.0);
    let id = eq(&mut p.spuren[t].kanal);
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    let [l, r] = ps.rendern(9_600, 128);
    pegel_pruefen(&huelle(&l, &r), 0.0, "EQ mit Werkseinstellung");
    let generation = ps.generation();
    assert!(generation > 0);

    // Wert im Modell ändern: gleitet ohne Sprung zum neuen Pegel, der Graph bleibt
    setzen(&mut p, &id, eq_param::AUSGANG, -12.0);
    ps.projekt(&p);
    ps.pflegen();
    let [l, r] = ps.rendern(24_000, 128);
    let h = huelle(&l, &r);
    assert_eq!(ps.generation(), generation, "eine Wertänderung hat den Graphen neu gebaut");
    assert!(groesster_schritt(&h) < SCHRITT_MAX, "Knacken bei der Wertänderung: Schritt {}", groesster_schritt(&h));
    assert!(h[0] > AMP * 0.9, "der Wert ist gesprungen statt zu gleiten: {}", h[0]);
    pegel_pruefen(&h[19_200..], -12.0, "nach der Wertänderung");

    // dasselbe zeitgenau als Befehl (Weg der Makros und der Automation), normiert 0…1
    let bereich = param_bereich(EigenArt::KanalEq, eq_param::AUSGANG).unwrap();
    ps.befehl(Befehl::PluginParameter { plugin_id: id.clone(), param_id: eq_param::AUSGANG, wert: bereich.normiert(-6.0) });
    let [l, r] = ps.rendern(24_000, 128);
    let h = huelle(&l, &r);
    assert_eq!(ps.generation(), generation);
    assert!(groesster_schritt(&h) < SCHRITT_MAX, "Knacken beim Parameter-Befehl: Schritt {}", groesster_schritt(&h));
    pegel_pruefen(&h[19_200..], -6.0, "nach dem Parameter-Befehl");
    // ein anderer Wert im Modell überschreibt den Befehl nicht …
    setzen(&mut p, &id, eq_param::SKALIERUNG, 0.5);
    ps.projekt(&p);
    let [l, r] = ps.rendern(9_600, 128);
    pegel_pruefen(&huelle(&l, &r)[4_800..], -6.0, "anderer Wert im Modell geändert");
    // … derselbe schon
    setzen(&mut p, &id, eq_param::AUSGANG, -3.0);
    ps.projekt(&p);
    let [l, r] = ps.rendern(24_000, 128);
    pegel_pruefen(&huelle(&l, &r)[19_200..], -3.0, "Ausgang im Modell geändert");
    assert_eq!(ps.generation(), generation);
    assert!(fehler(&ps.ereignisse()).is_empty());
}

#[test]
fn umgehen_blendet_und_ist_danach_bitgleich() {
    let d = ordner("eigen-umgehen");
    // Vergleich: dasselbe Projekt ohne Gerät
    let mut ohne = Projekt::neu("Eigen", 120.0);
    let t = ton_spur(&mut ohne, &d, "Ton", 4.0);
    ohne.spuren[t].kanal.lautstaerke_db = -3.0;
    ohne.spuren[t].kanal.pan = 0.25;
    let mut ps = pruefstand(&d);
    starten(&mut ps, &ohne);
    let [vl, vr] = ps.rendern(72_000, 256);

    let mut p = ohne.clone();
    let id = eq(&mut p.spuren[t].kanal);
    let kp = komp(&mut p.spuren[t].kanal);
    setzen(&mut p, &id, eq_param::AUSGANG, -12.0);
    // der Kompressor ist von Anfang an umgangen
    plugin_mut(&mut p, &kp).umgangen = true;
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    let mut l = Vec::new();
    let mut r = Vec::new();
    let mut weiter = |ps: &mut Pruefstand, n: usize| {
        let [a, b] = ps.rendern(n, 256);
        l.extend(a);
        r.extend(b);
    };
    weiter(&mut ps, 12_800);
    let generation = ps.generation();
    // EQ umgehen: Blende ohne Sprung, danach bitgleich zum Projekt ohne Gerät
    plugin_mut(&mut p, &id).umgangen = true;
    ps.projekt(&p);
    weiter(&mut ps, 12_800);
    weiter(&mut ps, 12_800);
    // wieder einschalten: Blende zurück auf −12 dB
    plugin_mut(&mut p, &id).umgangen = false;
    ps.projekt(&p);
    weiter(&mut ps, 12_800);
    assert_eq!(ps.generation(), generation, "Umgehen hat den Graphen neu gebaut");

    let h = huelle(&l, &r);
    let v = huelle(&vl, &vr);
    assert!(groesster_schritt(&h) < SCHRITT_MAX, "Knacken beim Umgehen: Schritt {}", groesster_schritt(&h));
    for i in 0..12_800 {
        assert!((in_db(h[i] / v[i]) + 12.0).abs() < 0.05, "Gerät an, Sample {i}");
    }
    for i in 25_600..38_400 {
        assert!(l[i].to_bits() == vl[i].to_bits() && r[i].to_bits() == vr[i].to_bits(), "umgangen nicht bitgleich bei Sample {i}: {} statt {}", l[i], vl[i]);
    }
    for i in 46_400..51_200 {
        assert!((in_db(h[i] / v[i]) + 12.0).abs() < 0.05, "Gerät wieder an, Sample {i}");
    }

    // von Anfang an umgangen: ab dem ersten Sample bitgleich
    plugin_mut(&mut p, &id).umgangen = true;
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    let [l, r] = ps.rendern(12_800, 256);
    assert!(l.iter().zip(&vl).chain(r.iter().zip(&vr)).all(|(a, b)| a.to_bits() == b.to_bits()), "von Anfang an umgangen: nicht bitgleich");
}

/// Test-Plugin und Worker bauen (schnell, wenn aktuell) und den Pfad des Bundles liefern.
fn testplugin() -> String {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let ok = std::process::Command::new(cargo)
        .args(["build", "-p", "osynth-testplugin", "-p", "osynth-plugin-worker"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .status()
        .expect("cargo")
        .success();
    assert!(ok, "Test-Plugin oder Worker ließ sich nicht bauen");
    assert!(worker_bereit(), "osynth-plugin-worker fehlt");
    let so = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/libosynth_testplugin.so");
    so.canonicalize().expect("libosynth_testplugin.so").to_string_lossy().to_string()
}

/// Erstes Sample, an dem die Hüllkurve unter [`AMP`] fällt.
fn erste_aenderung(h: &[f32]) -> usize {
    h.iter().position(|x| *x < AMP * (1.0 - 1e-4)).expect("der Pegel ändert sich nicht")
}

/// Kette: Kanal-EQ, fremdes Plugin (verzögert um 64 Samples, eigener Prozess), Kanal-EQ. Eine
/// Pegeländerung am hinteren EQ erscheint sofort am Ausgang, dieselbe am vorderen genau
/// 64 Samples später: Die Geräte rechnen in der Reihenfolge der Kette.
#[test]
fn kette_mit_fremdem_plugin_in_der_richtigen_reihenfolge() {
    let d = ordner("eigen-kette");
    let verz = osynth_testplugin_verzoegerung();
    let mut p = Projekt::neu("Kette", 120.0);
    let t = ton_spur(&mut p, &d, "Ton", 8.0);
    let vorn = eq(&mut p.spuren[t].kanal);
    let fremd = p.spuren[t].kanal.plugin_hinzufuegen(PluginFormat::Clap, &testplugin(), verz.0, "Verzögerung").id.clone();
    let hinten = eq(&mut p.spuren[t].kanal);
    let mut ps = pruefstand(&d);
    ps.projekt(&p);
    ps.warten(Duration::from_secs(30)).unwrap();
    // die Latenz des Plugins ist erst nach dem Laden bekannt: ein Abgleich baut den Graphen damit
    ps.pflegen();
    ps.befehl(Befehl::Abspielen);
    ps.pflegen();
    let st = ps.status();
    for g in [&vorn, &fremd, &hinten] {
        assert!(st.plugins.contains(&(g.clone(), PluginZustand::Laeuft)), "{:?}", st.plugins);
    }
    let [l, r] = ps.rendern(19_200, 256);
    pegel_pruefen(&huelle(&l, &r)[9_600..], 0.0, "Kette eingeschwungen");
    let generation = ps.generation();

    let versatz = |ps: &mut Pruefstand, p: &mut Projekt, id: &str| {
        setzen(p, id, eq_param::AUSGANG, -12.0);
        ps.projekt(p);
        let [l, r] = ps.rendern(19_200, 256);
        let h = huelle(&l, &r);
        pegel_pruefen(&h[14_400..], -12.0, "nach der Änderung");
        assert!(groesster_schritt(&h) < SCHRITT_MAX);
        setzen(p, id, eq_param::AUSGANG, 0.0);
        ps.projekt(p);
        let [l, r] = ps.rendern(19_200, 256);
        pegel_pruefen(&huelle(&l, &r)[14_400..], 0.0, "zurück auf 0 dB");
        erste_aenderung(&h)
    };
    let hinten_ab = versatz(&mut ps, &mut p, &hinten);
    let vorn_ab = versatz(&mut ps, &mut p, &vorn);
    assert_eq!(vorn_ab, hinten_ab + verz.1, "vorderer EQ wirkt ab Sample {vorn_ab}, hinterer ab {hinten_ab}");
    assert_eq!(ps.generation(), generation);

    // Zustände holen: nur das fremde Plugin wird gefragt
    ps.befehl(Befehl::PluginZustaendeHolen);
    std::thread::sleep(Duration::from_millis(500));
    for e in ps.ereignisse() {
        let text = format!("{e:?}");
        assert!(!text.contains(&vorn) && !text.contains(&hinten), "eigenes Gerät nach seinem Zustand gefragt: {text}");
    }
}

/// (CLAP-ID, Verzögerung und gemeldete Latenz in Samples) des Verzögerers im Test-Plugin
fn osynth_testplugin_verzoegerung() -> (&'static str, usize) {
    ("osynth.test.verzoegerung", 64)
}

/// Die letzten `n` Samples eines Analyzer-Abgriffs (Mono-Summe).
fn abgriff(g: &osynth_geraete::Geteilt, ort: AbgriffOrt, n: usize) -> Vec<f32> {
    let mut z = vec![0f32; n];
    g.anzeige.abgriff(ort).lesen(&mut z);
    z
}

#[test]
fn sidechain_quelle_kommt_am_geraet_an() {
    let d = ordner("eigen-sidechain");
    let mut p = Projekt::neu("SC", 120.0);
    // Quelle: links 0,3, rechts 0,1 → Mono-Summe 0,2. Stumm: der Abgriff vor dem Fader bleibt.
    let q = gleich_spur(&mut p, &d, "Quelle", 0.3, 0.1, 4.0);
    p.spuren[q].kanal.stumm = true;
    let quelle_id = p.spuren[q].id.clone();
    let z = gleich_spur(&mut p, &d, "Ziel", 0.5, 0.5, 4.0);
    let ziel_id = p.spuren[z].id.clone();
    let id = eq(&mut p.spuren[z].kanal);
    let kp = komp(&mut p.spuren[z].kanal);
    plugin_mut(&mut p, &kp).umgangen = true;
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    let g = ps.geraet(&id).unwrap();
    g.anzeige.analyzer_an.store(true, Ordering::Relaxed);
    ps.rendern(9_600, 256);
    assert!(!g.anzeige.sidechain_da.load(Ordering::Relaxed), "Sidechain gemeldet, obwohl keine Quelle gewählt ist");
    assert!(abgriff(&g, AbgriffOrt::Vor, 2048).iter().all(|x| (x - 0.5).abs() < 1e-6), "Abgriff am Eingang");

    // Quelle wählen (vor dem Fader): das Signal der Quelle liegt am Neben-Eingang
    plugin_mut(&mut p, &id).sidechain.push(SidechainQuelle { kanal: quelle_id.clone(), abgriff: Abgriff::VorFader });
    plugin_mut(&mut p, &kp).sidechain.push(SidechainQuelle { kanal: quelle_id.clone(), abgriff: Abgriff::VorFader });
    ps.projekt(&p);
    ps.pflegen();
    let [l, _] = ps.rendern(9_600, 256);
    assert!(g.anzeige.sidechain_da.load(Ordering::Relaxed), "Quelle gewählt, aber keine Sidechain am Gerät");
    assert!(ps.geraet(&kp).unwrap().anzeige.sidechain_da.load(Ordering::Relaxed), "umgangenes Gerät bekommt die Sidechain trotzdem");
    let sc = abgriff(&g, AbgriffOrt::Sidechain, 2048);
    assert!(sc.iter().all(|x| (x - 0.2).abs() < 1e-6), "Sidechain-Abgriff trägt nicht das Quellsignal: {:?}", &sc[..4]);
    assert!(abgriff(&g, AbgriffOrt::Vor, 2048).iter().all(|x| (x - 0.5).abs() < 1e-6));
    // derselbe geteilte Zustand über den Umbau hinweg, und die stumme Quelle bleibt unhörbar
    assert!(Arc::ptr_eq(&g, &ps.geraet(&id).unwrap()));
    assert!((l[9_599] - 0.5).abs() < 1e-3, "Ausgang {}", l[9_599]);

    // ein Bus als Quelle (nach dem Fader, −6 dB): wird vor der Spur gerechnet
    let bus = p.bus_hinzufuegen("Gruppe").id.clone();
    p.busse[0].kanal.lautstaerke_db = -6.0;
    p.spuren[q].kanal.stumm = false;
    p.spuren[q].kanal.ausgang = Ausgang::Bus(bus.clone());
    plugin_mut(&mut p, &id).sidechain = vec![SidechainQuelle { kanal: bus.clone(), abgriff: Abgriff::NachFader }];
    ps.projekt(&p);
    ps.pflegen();
    ps.rendern(9_600, 256);
    assert!(g.anzeige.sidechain_da.load(Ordering::Relaxed));
    let soll = 0.2 * db(-6.0);
    let sc = abgriff(&g, AbgriffOrt::Sidechain, 2048);
    assert!(sc.iter().all(|x| (x - soll).abs() < 1e-5), "Bus als Quelle: {} statt {soll}", sc[0]);
    assert!(fehler(&ps.ereignisse()).is_empty());

    // Schleifen werden verworfen wie bei fremden Plugins: das Ziel fließt in den Bus
    p.spuren[z].kanal.ausgang = Ausgang::Bus(bus.clone());
    ps.projekt(&p);
    ps.pflegen();
    ps.rendern(2_560, 256);
    assert!(!g.anzeige.sidechain_da.load(Ordering::Relaxed), "Schleife nicht verworfen");
    let f = fehler(&ps.ereignisse());
    assert!(f.iter().any(|m| m.contains("Schleife") && m.contains("Kanal-EQ")), "{f:?}");
    let wahl = sidechain_quellen(&p, &id);
    assert!(wahl.iter().find(|w| w.kanal == bus).unwrap().gesperrt.is_some());
    assert!(wahl.iter().find(|w| w.kanal == ziel_id).unwrap().gesperrt.is_some());
    assert!(wahl.iter().find(|w| w.kanal == quelle_id).unwrap().gesperrt.is_none());
    // der eigene Kanal als Quelle: ebenfalls verworfen
    p.spuren[z].kanal.ausgang = Ausgang::Master;
    plugin_mut(&mut p, &id).sidechain = vec![SidechainQuelle { kanal: ziel_id.clone(), abgriff: Abgriff::VorFader }];
    ps.projekt(&p);
    ps.pflegen();
    ps.rendern(2_560, 256);
    assert!(!g.anzeige.sidechain_da.load(Ordering::Relaxed));
    assert!(fehler(&ps.ereignisse()).iter().any(|m| m.contains("Schleife")));
}

/// Umbau des Graphen bei laufendem Ton: Die rechnende Instanz wandert in den neuen Graphen.
/// Eine frisch angelegte stünde sofort auf dem neuen Wert und knackte; die mitgenommene gleitet.
#[test]
fn umbau_bei_laufendem_ton_nimmt_die_instanz_mit() {
    let d = ordner("eigen-umbau");
    let mut p = Projekt::neu("Umbau", 120.0);
    let t = ton_spur(&mut p, &d, "Ton", 8.0);
    let id = eq(&mut p.spuren[t].kanal);
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    let g = ps.geraet(&id).unwrap();
    let mut l = Vec::new();
    let mut r = Vec::new();
    let mut weiter = |ps: &mut Pruefstand, n: usize| {
        ps.pflegen();
        let [a, b] = ps.rendern(n, 256);
        l.extend(a);
        r.extend(b);
    };
    weiter(&mut ps, 12_800);
    let generation = ps.generation();
    let bloecke = g.anzeige.bloecke.load(Ordering::Relaxed);

    // im selben Schritt: Wert ändern und eine Spur hinzufügen (neuer Graph)
    setzen(&mut p, &id, eq_param::AUSGANG, -12.0);
    p.spur_hinzufuegen("Neu", SpurArt::Audio);
    ps.projekt(&p);
    weiter(&mut ps, 25_600);
    assert!(ps.generation() > generation, "kein neuer Graph");
    let generation = ps.generation();
    // im selben Schritt: umgehen und die Spur wieder entfernen
    plugin_mut(&mut p, &id).umgangen = true;
    p.spuren.pop();
    ps.projekt(&p);
    weiter(&mut ps, 12_800);
    assert!(ps.generation() > generation, "kein neuer Graph");
    // und mit einem Bus dazu wieder einschalten
    plugin_mut(&mut p, &id).umgangen = false;
    p.bus_hinzufuegen("Bus");
    ps.projekt(&p);
    weiter(&mut ps, 12_800);

    let h = huelle(&l, &r);
    assert!(groesster_schritt(&h) < SCHRITT_MAX, "Knacken beim Umbau: Schritt {} bei Sample {:?}", groesster_schritt(&h), h.windows(2).position(|w| (w[1] - w[0]).abs() >= SCHRITT_MAX));
    pegel_pruefen(&h[..12_800], 0.0, "vor dem Umbau");
    pegel_pruefen(&h[32_000..38_400], -12.0, "nach dem ersten Umbau");
    pegel_pruefen(&h[46_400..51_200], 0.0, "umgangen nach dem zweiten Umbau");
    pegel_pruefen(&h[59_200..], -12.0, "wieder an nach dem dritten Umbau");
    // das Gerät hat jeden Block gerechnet, der geteilte Zustand ist derselbe geblieben
    assert_eq!(g.anzeige.bloecke.load(Ordering::Relaxed) - bloecke, (25_600 + 12_800 + 12_800) / 256);
    assert!(Arc::ptr_eq(&g, &ps.geraet(&id).unwrap()));
    assert!(fehler(&ps.ereignisse()).is_empty());
}

/// Das Gerät verschwindet mit dem Projekt-Eintrag; beim Neu-Verbinden (andere Abtastrate)
/// bleibt der geteilte Zustand derselbe, die Instanz rechnet mit der neuen Rate.
#[test]
fn neu_verbinden_und_entfernen() {
    let d = ordner("eigen-neu");
    let mut p = Projekt::neu("Neu", 120.0);
    let t = ton_spur(&mut p, &d, "Ton", 4.0);
    let id = eq(&mut p.spuren[t].kanal);
    setzen(&mut p, &id, eq_param::AUSGANG, -12.0);
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    ps.rendern(4_800, 256);
    let g = ps.geraet(&id).unwrap();
    assert_eq!(g.anzeige.abtastrate.load(Ordering::Relaxed), 48_000);

    ps.neu_aufsetzen(44_100);
    ps.warten(Duration::from_secs(20)).unwrap();
    ps.pflegen();
    assert!(Arc::ptr_eq(&g, &ps.geraet(&id).unwrap()), "Neu-Verbinden hat den geteilten Zustand ersetzt");
    let [l, r] = ps.rendern(22_050, 256);
    assert_eq!(g.anzeige.abtastrate.load(Ordering::Relaxed), 44_100);
    pegel_pruefen(&huelle(&l, &r)[11_025..], -12.0, "nach dem Neu-Verbinden");

    // Gerät aus dem Projekt nehmen: kein geteilter Zustand, keine Meldung mehr, Pegel wieder voll
    let weg = p.spuren[t].kanal.geraete.pop().unwrap();
    ps.projekt(&p);
    ps.pflegen();
    let [l, r] = ps.rendern(8_820, 256);
    assert!(ps.geraet(&id).is_none());
    let st = ps.status();
    assert!(!st.plugins.iter().any(|(i, _)| *i == id) && !st.neben_eingaenge.iter().any(|(i, _)| *i == id) && !st.plugin_cpu.iter().any(|(i, _)| *i == id));
    pegel_pruefen(&huelle(&l, &r)[4_410..], 0.0, "ohne Gerät");
    // Rückgängig: dasselbe Gerät kommt wieder, mit neuem Zustand und seinen Einstellungen
    p.spuren[t].kanal.geraete.push(weg);
    ps.projekt(&p);
    ps.pflegen();
    let [l, r] = ps.rendern(8_820, 256);
    assert!(!Arc::ptr_eq(&g, &ps.geraet(&id).expect("Gerät ist wieder da")));
    pegel_pruefen(&huelle(&l, &r)[4_410..], -12.0, "Gerät wieder da");
}

/// Die Engine rechnet den Latenzausgleich mit `osynth_geraete::latenz`; das Gerät selbst muss
/// dieselbe Latenz melden, sonst verschiebt sich die Zeit.
#[test]
fn gemeldete_latenz_passt_zum_geraet() {
    for art in EigenArt::ALLE {
        for rate in [44_100.0, 48_000.0, 96_000.0] {
            let e = art.standard();
            let inst = osynth_geraete::Instanz::neu(osynth_geraete::Geteilt::neu(&e), rate, 4096);
            assert_eq!(inst.latenz(), osynth_geraete::latenz(&e, rate), "{art:?} bei {rate} Hz");
        }
    }
}

/// Projekt mit allem, was eigene Geräte in der Engine berührt: EQ und Kompressor auf Spuren,
/// Bus und Master, Sidechain, Send.
fn grosses_projekt(d: &Path) -> (Projekt, Vec<String>) {
    let mut p = Projekt::neu("Echtzeit", 120.0);
    p.loop_bereich = LoopBereich { an: true, start: 0.0, ende: 4.0 };
    let bus = p.bus_hinzufuegen("Gruppe").id.clone();
    let a = ton_spur(&mut p, d, "A", 2.0);
    let b = gleich_spur(&mut p, d, "B", 0.2, -0.1, 2.0);
    let a_id = p.spuren[a].id.clone();
    let mut ids = vec![eq(&mut p.spuren[a].kanal), komp(&mut p.spuren[a].kanal), eq(&mut p.spuren[b].kanal), komp(&mut p.spuren[b].kanal)];
    p.spuren[b].kanal.ausgang = Ausgang::Bus(bus.clone());
    p.spuren[a].kanal.sends.push(osynth_modell::Send { id: neue_id("send"), ziel: bus, pegel_db: -6.0, vor_fader: false, aus: false });
    ids.push(komp(&mut p.busse[0].kanal));
    ids.push(eq(&mut p.master));
    ids.push(komp(&mut p.master));
    // der Kompressor auf B hört auf A, der EQ auf B dynamisch ebenso
    for i in [2, 3] {
        plugin_mut(&mut p, &ids[i]).sidechain.push(SidechainQuelle { kanal: a_id.clone(), abgriff: Abgriff::VorFader });
    }
    setzen(&mut p, &ids[0], eq_param::band(0, eq_param::GAIN), 4.0);
    setzen(&mut p, &ids[2], eq_param::band(3, eq_param::DYNAMIK), -6.0);
    setzen(&mut p, &ids[2], eq_param::band(3, eq_param::DYN_QUELLE), 1.0);
    setzen(&mut p, &ids[1], komp_param::SCHWELLE, -30.0);
    (p, ids)
}

/// Echtzeit: Der Audio-Block mit eigenen Geräten reserviert nichts, auch nicht bei
/// Wertänderungen, Umgehen, Parameter-Befehlen, mit Analyzer und beim Tausch des Graphen
/// (Instanz wandert, die unbenutzte geht als Müll zurück).
#[test]
fn eigene_geraete_reservieren_nichts() {
    let d = ordner("eigen-echtzeit");
    let (mut p, ids) = grosses_projekt(&d);
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    for id in &ids {
        ps.geraet(id).unwrap().anzeige.analyzer_an.store(true, Ordering::Relaxed);
    }
    let a_id = p.spuren[0].id.clone();
    let mut l = vec![0f32; 128];
    let mut r = vec![0f32; 128];
    let start = ps.generation();
    let vorher = violation_count();
    for b in 0..4000usize {
        // außerhalb des Audio-Threads: Abgleich, Neuaufbau, Pflege (darf reservieren)
        if b % 25 == 0 {
            let k = (b / 25) as f64;
            setzen(&mut p, &ids[0], eq_param::AUSGANG, -(k % 12.0));
            setzen(&mut p, &ids[0], eq_param::band(0, eq_param::FREQUENZ), 200.0 + (k % 9.0) * 500.0);
            setzen(&mut p, &ids[0], eq_param::band((b / 25 % 6) as u8, eq_param::GAIN), (k % 7.0) - 3.0);
            setzen(&mut p, &ids[1], komp_param::SCHWELLE, -10.0 - (k % 30.0));
            setzen(&mut p, &ids[1], komp_param::TYP, k % 7.0);
            setzen(&mut p, &ids[4], komp_param::RATIO, 1.0 + (k % 8.0));
            setzen(&mut p, &ids[6], komp_param::MIX, (k % 5.0) / 4.0);
        }
        if b % 90 == 45 {
            let g = plugin_mut(&mut p, &ids[(b / 90) % ids.len()]);
            g.umgangen = !g.umgangen;
        }
        if b % 400 == 200 {
            // Aufbau ändern: Spur mit eigenen Geräten dazu oder weg → neuer Graph
            if p.spuren.len() == 2 {
                let t = p.spur_hinzufuegen("Extra", SpurArt::Audio);
                eq(&mut t.kanal);
                komp(&mut t.kanal);
            } else {
                p.spuren.pop();
            }
        }
        if b % 700 == 350 {
            // Sidechain ändern → neuer Graph mit anderen Abgriffen
            let g = plugin_mut(&mut p, &ids[3]);
            if g.sidechain.is_empty() {
                g.sidechain.push(SidechainQuelle { kanal: a_id.clone(), abgriff: Abgriff::NachFader });
            } else {
                g.sidechain.clear();
            }
        }
        if b % 1000 == 500 {
            // Gerät in der Kette nach vorn holen
            p.spuren[0].kanal.geraete.swap(0, 1);
        }
        ps.projekt(&p);
        if b % 40 == 20 {
            ps.befehl(Befehl::PluginParameter { plugin_id: ids[5].clone(), param_id: eq_param::AUSGANG, wert: (b % 9) as f64 / 8.0 * 0.5 });
            ps.befehl(Befehl::PluginParameter { plugin_id: ids[6].clone(), param_id: komp_param::MAKEUP, wert: (b % 5) as f64 / 8.0 });
        }
        ps.pflegen();
        // im Audio-Thread: nichts reservieren
        assert_no_alloc(|| ps.block(&mut l, &mut r));
        assert!(l.iter().chain(r.iter()).all(|x| x.is_finite()), "Block {b}: Ausgang nicht endlich");
    }
    let reservierungen = violation_count() - vorher;
    assert!(ps.generation() >= start + 14, "zu wenige Graph-Tausche: {} → {}", start, ps.generation());
    assert_eq!(reservierungen, 0, "Reservierungen im Audio-Kern mit eigenen Geräten");
    let st = ps.status();
    assert!(st.spielt && st.schutz == osynth_engine::Schutz::Bereit, "{:?}", st.schutz);
    for id in &ids {
        assert!(ps.geraet(id).unwrap().anzeige.bloecke.load(Ordering::Relaxed) >= 3990, "Gerät {id} hat nicht jeden Block gerechnet");
    }
    // Gegenprobe: die Prüfung schlägt wirklich an
    let vorher = violation_count();
    assert_no_alloc(|| {
        let v: Vec<u8> = Vec::with_capacity(64);
        std::hint::black_box(&v);
    });
    assert!(violation_count() - vorher >= 1, "Gegenprobe nicht gezählt");
}

/// Denormal-Schutz: Im Audio-Block sind FTZ und DAZ gesetzt. Ein Clip aus denormalen Zahlen
/// (1e-39) kommt darum als exakte Null am Ausgang an; ohne den Schutz bliebe er denormal und
/// bremste jedes rekursive Filter. Nach dem Block ist der Thread wieder wie vorher.
#[test]
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
fn denormal_schutz_im_audio_block() {
    use osynth_geraete::bausteine::denormal::Schutz;
    let d = ordner("eigen-denormal");
    let klein = std::hint::black_box(1.0e-39f32);
    assert!(klein.is_subnormal());
    let s = wav(&d, "denormal.wav", &[vec![klein; SR as usize], vec![-klein; SR as usize]], SR);
    let mut p = Projekt::neu("Denormal", 120.0);
    let t = p.spur_hinzufuegen("Leise", SpurArt::Audio);
    let mut a = AudioClip::neu(s);
    a.ohne_kantenblende = true;
    t.clip_hinzufuegen("Leise", 0.0, 2.0, ClipInhalt::Audio(a));
    eq(&mut t.kanal);
    komp(&mut t.kanal);
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    assert!(!Schutz::aktiv(), "der Test-Thread hat den Schutz schon vor dem Block");
    let [l, r] = ps.rendern(24_000, 256);
    assert!(!Schutz::aktiv(), "der Schutz bleibt nach dem Block im Thread des Aufrufers stehen");
    let denormal = l.iter().chain(r.iter()).filter(|x| x.is_subnormal()).count();
    assert_eq!(denormal, 0, "denormale Zahlen am Ausgang: der Audio-Block läuft ohne FTZ/DAZ");
    assert!(l.iter().chain(r.iter()).all(|x| *x == 0.0));
    // Gegenprobe außerhalb des Blocks: dieselbe Rechnung bleibt denormal
    assert!((std::hint::black_box(klein) * std::hint::black_box(0.5f32)).is_subnormal());
}

/// Die Engine als Ganzes (ohne Audio-Gerät, der Leerlauf rechnet in Echtzeit, nichts ist
/// hörbar): Die öffentliche Schnittstelle liefert für eigene Geräte, was die Oberfläche braucht.
#[test]
fn engine_ohne_audio_mit_eigenen_geraeten() {
    use osynth_engine::{Engine, Konfig};
    let d = ordner("eigen-engine");
    let e = Engine::ohne_audio(Konfig { pm_qos_us: None, neu_verbinden_s: None, ..Default::default() }, Box::new(Quelle(d)));
    let mut p = Projekt::neu("Engine", 120.0);
    let t = p.spur_hinzufuegen("A", SpurArt::Audio);
    let id = eq(&mut t.kanal);
    let kp = komp(&mut p.master);
    e.projekt(&p);
    let g = e.geraet(&id).expect("geteilter Zustand gleich nach dem Abgleich");
    let t0 = std::time::Instant::now();
    while g.anzeige.bloecke.load(Ordering::Relaxed) < 10 {
        assert!(t0.elapsed() < Duration::from_secs(5), "das Gerät rechnet nicht im Leerlauf");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(g.anzeige.abtastrate.load(Ordering::Relaxed), 48_000);
    let st = e.status();
    for i in [&id, &kp] {
        assert!(st.plugins.contains(&(i.clone(), PluginZustand::Laeuft)), "{:?}", st.plugins);
        assert!(st.neben_eingaenge.contains(&(i.clone(), vec![2])));
    }
    // Wert ändern: kommt ohne Umweg über einen Plugin-Prozess am geteilten Zustand an
    setzen(&mut p, &id, eq_param::AUSGANG, -9.0);
    e.projekt(&p);
    assert_eq!(g.soll(eq_param::AUSGANG), Some(-9.0));
    let liste = e.plugin_parameter(&id);
    assert_eq!(liste.iter().find(|q| q.id == eq_param::AUSGANG).map(|q| q.text.as_str()), Some("−9,0 dB"));
    assert!(!e.plugin_parameter(&kp).is_empty());
    assert!(e.gesicherte_plugin_zustaende().is_empty());
    e.befehl(Befehl::PluginZustaendeHolen);
    std::thread::sleep(Duration::from_millis(200));
    let ev = e.ereignisse();
    assert!(ev.is_empty(), "{ev:?}");
    // aus dem Projekt genommen: weg
    p.master.geraete.clear();
    e.projekt(&p);
    assert!(e.geraet(&kp).is_none() && e.geraet(&id).is_some());
    assert!(e.plugin_parameter(&kp).is_empty());
}

/// OSY-124 Raumhall & OSY-125 Echo in der Engine: Wet-Fahne, Tempo-Sync, externes Sidechain-Ducking,
/// Zero-Alloc im Audio-Thread, Automation und Offline-Export-Parität.
#[test]
fn reverb_und_delay_in_kette_sidechain_und_zero_alloc() {
    let d = ordner("eigen-reverb-delay");
    let mut p = Projekt::neu("Raumhall+Echo", 120.0);

    // Kurzer Burst-Clip auf Spur 0 (0,15 s Ton, danach Stille)
    let n_clip = (SR as f64 * 0.8) as usize;
    let burst_l: Vec<f32> = (0..n_clip)
        .map(|i| if i < 4800 { (std::f64::consts::TAU * 440.0 * i as f64 / SR as f64).sin() as f32 * 0.5 } else { 0.0 })
        .collect();
    let burst_r = burst_l.clone();
    let s_burst = wav(&d, "burst.wav", &[burst_l, burst_r], SR);
    let sp0 = p.spur_hinzufuegen("Synth", SpurArt::Audio);
    sp0.id = "spur-synth".into();
    let mut ac = AudioClip::neu(s_burst);
    ac.ohne_kantenblende = true;
    sp0.clip_hinzufuegen("Burst", 0.0, 4.0, ClipInhalt::Audio(ac));

    // Sidechain-Quelle (konstanter Kick/Ton auf Spur 1, stumm zum Ausgang, als Sidechain-Trigger)
    let sc_idx = ton_spur(&mut p, &d, "SC", 1.0);
    p.spuren[sc_idx].id = "spur-sc".into();
    p.spuren[sc_idx].kanal.stumm = true;

    // Delay (Echo) + Reverb (Raumhall) auf Spur 0
    let del_id = p.spuren[0].kanal.eigenes_geraet_hinzufuegen(EigenArt::Delay).id.clone();
    let rev_id = p.spuren[0].kanal.eigenes_geraet_hinzufuegen(EigenArt::Reverb).id.clone();
    setzen(&mut p, &del_id, delay_param::CHARAKTER, DelayCharakter::Tape as u8 as f64);
    setzen(&mut p, &del_id, delay_param::SYNC, 1.0);
    setzen(&mut p, &del_id, delay_param::NOTE_L, DelayNote::Achtel as u8 as f64);
    setzen(&mut p, &del_id, delay_param::FEEDBACK, 0.55);
    setzen(&mut p, &del_id, delay_param::MIX, 0.5);
    setzen(&mut p, &rev_id, reverb_param::MODUS, ReverbModus::Plattenhall as u8 as f64);
    setzen(&mut p, &rev_id, reverb_param::DECAY, 1800.0);
    setzen(&mut p, &rev_id, reverb_param::MIX, 1.0);
    setzen(&mut p, &rev_id, reverb_param::NUR_WET, 1.0);
    setzen(&mut p, &rev_id, reverb_param::DUCKING, 0.85);
    // Automation auf Reverb-Dämpfung (stetig wirksam auch bei Nur-Wet)
    p.spuren[0].kanal.automation.kurve_oder_neu(&AutomationsZiel::Parameter { plugin: rev_id.clone(), param: reverb_param::DAEMPFUNG_HZ }).punkte =
        vec![Punkt::neu(0.0, 0.3), Punkt::neu(2.0, 0.85)];

    // Lauf 1: Ohne Sidechain -> satte Hall- & Delay-Fahne nach dem Burst, Zero-Alloc!
    let mut ps1 = pruefstand(&d);
    starten(&mut ps1, &p);
    let mut l1 = vec![0.0f32; 38_400];
    let mut r1 = vec![0.0f32; 38_400];
    let vor = violation_count();
    for a in (0..38_400).step_by(256) {
        assert_no_alloc(|| ps1.block(&mut l1[a..a + 256], &mut r1[a..a + 256]));
    }
    assert_eq!(violation_count(), vor, "Reverb+Delay im Audio-Thread darf nicht allokieren");
    assert!(l1.iter().chain(&r1).all(|x| x.is_finite()), "NaN/Inf in Reverb+Delay-Kette");
    let fahne_ohne_sc: f64 = l1[16_000..32_000].iter().map(|&v| (v as f64) * (v as f64)).sum();
    assert!(fahne_ohne_sc > 0.2, "Reverb+Delay erzeugt zu wenig Fahne: {fahne_ohne_sc}");

    // Lauf 2: Mit Sidechain von Spur 1 (Vor-Fader, auch wenn Spur stumm) -> Ducking dämpft die Fahne
    plugin_mut(&mut p, &rev_id).sidechain = vec![SidechainQuelle { kanal: "spur-sc".into(), abgriff: Abgriff::VorFader }];
    let mut ps2 = pruefstand(&d);
    starten(&mut ps2, &p);
    let mut l2 = vec![0.0f32; 38_400];
    let mut r2 = vec![0.0f32; 38_400];
    let vor2 = violation_count();
    for a in (0..38_400).step_by(256) {
        assert_no_alloc(|| ps2.block(&mut l2[a..a + 256], &mut r2[a..a + 256]));
    }
    assert_eq!(violation_count(), vor2, "Reverb+Delay mit Sidechain darf nicht allokieren");
    let fahne_mit_sc: f64 = l2[16_000..32_000].iter().map(|&v| (v as f64) * (v as f64)).sum();
    assert!(
        fahne_mit_sc < fahne_ohne_sc * 0.75,
        "Sidechain-Ducking wirkt nicht deutlich genug (ohne={fahne_ohne_sc:.4}, mit={fahne_mit_sc:.4})"
    );

    // Lauf 3: Export-Parität (Blockgröße 1024 vs 256 mit derselben Konfiguration)
    let mut ps3 = pruefstand(&d);
    starten(&mut ps3, &p);
    let [l3, _r3] = ps3.rendern(38_400, 1024);
    let max_diff = l2.iter().zip(&l3).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
    assert!(max_diff < 1e-4, "Export-Parität (256 vs 1024) weicht ab: {max_diff}");
}

/// OSY-139 Chorus, Flanger (inkl. Through-Zero PDC-Latenzausgleich!) & Phaser in der Engine:
/// Kette, Automation, Zero-Alloc, PDC-Phasenabgleich gegen parallele Spur und Export-Parität.
#[test]
fn chorus_flanger_phaser_in_engine_mit_through_zero_pdc_und_zero_alloc() {
    let d = ordner("eigen-modulation");
    let mut p = Projekt::neu("Modulation-PDC", 120.0);

    // Exakter Klick-Impuls auf Spur 0 (mit Through-Zero-Flanger, 5 ms = 240 Samples Latenz)
    // und identischer Klick auf Spur 1 (ohne Effekte, umgekehrt gepolt) -> mit PDC-Ausgleich
    // landen beide Impulse am Master zeitgleich auf demselben Sample!
    let n_clip = SR as usize;
    let mut klick = vec![0.0f32; n_clip];
    klick[1000] = 0.8;
    let s_klick = wav(&d, "klick.wav", &[klick.clone(), klick], SR);

    let sp0 = p.spur_hinzufuegen("FlangerSpur", SpurArt::Audio);
    let mut ac0 = AudioClip::neu(s_klick.clone());
    ac0.ohne_kantenblende = true;
    sp0.clip_hinzufuegen("Klick0", 0.0, 2.0, ClipInhalt::Audio(ac0));
    let fl_id = sp0.kanal.eigenes_geraet_hinzufuegen(EigenArt::Flanger).id.clone();
    setzen(&mut p, &fl_id, flanger_param::MODUS, FlangerModus::ThroughZero as u8 as f64);
    setzen(&mut p, &fl_id, flanger_param::MIX, 0.0); // 100 % Dry durch die 240-Sample TZF-Referenz!

    let sp1 = p.spur_hinzufuegen("ReferenzSpur", SpurArt::Audio);
    let mut ac1 = AudioClip::neu(s_klick);
    ac1.ohne_kantenblende = true;
    sp1.clip_hinzufuegen("Klick1", 0.0, 2.0, ClipInhalt::Audio(ac1));
    // Invertieren über Werkzeug-Phase drehen, oder wir messen einzeln: Spur 0 vs Spur 1 Peak-Index!
    let mut p_nur_fl = p.clone();
    p_nur_fl.spuren[1].kanal.stumm = true;
    let mut p_nur_ref = p.clone();
    p_nur_ref.spuren[0].kanal.stumm = true;

    let mut ps_fl = pruefstand(&d);
    starten(&mut ps_fl, &p_nur_fl);
    let [l_fl, _] = ps_fl.rendern(4096, 256);

    let mut ps_ref = pruefstand(&d);
    starten(&mut ps_ref, &p_nur_ref);
    let [l_ref, _] = ps_ref.rendern(4096, 256);

    let peak_fl = l_fl.iter().enumerate().max_by(|a, b| a.1.abs().total_cmp(&b.1.abs())).unwrap();
    let peak_ref = l_ref.iter().enumerate().max_by(|a, b| a.1.abs().total_cmp(&b.1.abs())).unwrap();
    assert_eq!(
        peak_fl.0, peak_ref.0,
        "Through-Zero-Flanger PDC-Ausgleich fehlt! Flanger-Spur bei {}, Referenz-Spur bei {}",
        peak_fl.0, peak_ref.0
    );
    assert!(peak_fl.0 >= 1000 + 240, "Master-Latenz muss mindestens 240 Samples ausgleichen ({})", peak_fl.0);

    // Jetzt komplette Modulations-Kette (Chorus -> Flanger TZF -> Phaser Barberpole) mit Automation & Zero-Alloc
    let mut p_kette = Projekt::neu("Mod-Kette", 124.0);
    let ton = ton_spur(&mut p_kette, &d, "Synth", 1.0);
    let ch_id = p_kette.spuren[ton].kanal.eigenes_geraet_hinzufuegen(EigenArt::Chorus).id.clone();
    let fl2_id = p_kette.spuren[ton].kanal.eigenes_geraet_hinzufuegen(EigenArt::Flanger).id.clone();
    let ph_id = p_kette.spuren[ton].kanal.eigenes_geraet_hinzufuegen(EigenArt::Phaser).id.clone();
    setzen(&mut p_kette, &ch_id, chorus_param::MODUS, ChorusModus::Ensemble as u8 as f64);
    setzen(&mut p_kette, &ch_id, chorus_param::CHARAKTER, ChorusCharakter::AnalogBbd as u8 as f64);
    setzen(&mut p_kette, &fl2_id, flanger_param::MODUS, FlangerModus::ThroughZero as u8 as f64);
    setzen(&mut p_kette, &fl2_id, flanger_param::FEEDBACK, 0.65);
    setzen(&mut p_kette, &ph_id, phaser_param::MODUS, PhaserModus::BarberpoleAuf as u8 as f64);
    setzen(&mut p_kette, &ph_id, phaser_param::CHARAKTER, PhaserCharakter::OptoWarm as u8 as f64);
    // Automation auf Phaser-Frequenz & Chorus-Mix
    p_kette.spuren[ton].kanal.automation.kurve_oder_neu(&AutomationsZiel::Parameter { plugin: ph_id, param: phaser_param::FREQUENZ_HZ }).punkte =
        vec![Punkt::neu(0.0, 0.2), Punkt::neu(2.0, 0.85)];
    p_kette.spuren[ton].kanal.automation.kurve_oder_neu(&AutomationsZiel::Parameter { plugin: ch_id, param: chorus_param::MIX }).punkte =
        vec![Punkt::neu(0.0, 0.3), Punkt::neu(2.0, 0.7)];

    let mut ps_k = pruefstand(&d);
    starten(&mut ps_k, &p_kette);
    let mut l_k = vec![0.0f32; 24_576];
    let mut r_k = vec![0.0f32; 24_576];
    let vor = violation_count();
    for a in (0..24_576).step_by(256) {
        assert_no_alloc(|| ps_k.block(&mut l_k[a..a + 256], &mut r_k[a..a + 256]));
    }
    assert_eq!(violation_count(), vor, "Chorus+Flanger+Phaser im Audio-Thread darf nicht allokieren");
    assert!(l_k.iter().chain(&r_k).all(|v| v.is_finite()));
    assert!(l_k[2000..].iter().any(|v| v.abs() > 0.05), "Modulations-Kette liefert kein Signal");

    // Export-Parität (256 vs 1024 Blockgröße)
    let mut ps_ex = pruefstand(&d);
    starten(&mut ps_ex, &p_kette);
    let [l_ex, _] = ps_ex.rendern(24_576, 1024);
    let max_diff = l_k.iter().zip(&l_ex).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
    assert!(max_diff < 1e-4, "Export-Parität (256 vs 1024) weicht ab: {max_diff}");
}

/// OSY-111 OSYNTH Analyse in der Engine: bitgenaues Pass-Through in `Stereo`, Abhör-Modi
/// (`Mono`/`Mid`/`Side`), Live-Messwerte (LUFS/True Peak/Korrelation/StereoAbgriff) & Zero-Alloc.
#[test]
fn analyse_in_engine_bitgenau_stereo_abhoeren_und_zero_alloc() {
    let d = ordner("eigen-analyse");
    let mut p_ohne = Projekt::neu("Analyse-Engine", 128.0);
    // Stereo-Clip mit unterschiedlichem L (440 Hz) und R (660 Hz)
    let n_clip = SR as usize * 2;
    let l_wav: Vec<f32> = (0..n_clip)
        .map(|i| (std::f64::consts::TAU * 440.0 * i as f64 / SR as f64).sin() as f32 * 0.25)
        .collect();
    let r_wav: Vec<f32> = (0..n_clip)
        .map(|i| (std::f64::consts::TAU * 660.0 * i as f64 / SR as f64).sin() as f32 * 0.15)
        .collect();
    let s = wav(&d, "stereo_analyse.wav", &[l_wav, r_wav], SR);
    let sp = p_ohne.spur_hinzufuegen("Synth", SpurArt::Audio);
    sp.clip_hinzufuegen("Stereo", 0.0, 4.0, ClipInhalt::Audio(AudioClip::neu(s)));

    let mut p_mit = p_ohne.clone();
    let an_id = p_mit.master.eigenes_geraet_hinzufuegen(EigenArt::Analyse).id.clone();

    // 1. Referenz ohne Analyse vs. mit Analyse in `Stereo`: bitgenau identisch (0,0 Fehler)
    let mut ps_ohne = pruefstand(&d);
    starten(&mut ps_ohne, &p_ohne);
    let [l_ref, r_ref] = ps_ohne.rendern(32_768, 256);

    let mut ps_mit = pruefstand(&d);
    starten(&mut ps_mit, &p_mit);
    let mut l_mit = vec![0.0f32; 32_768];
    let mut r_mit = vec![0.0f32; 32_768];
    let vor = violation_count();
    for a in (0..32_768).step_by(256) {
        assert_no_alloc(|| ps_mit.block(&mut l_mit[a..a + 256], &mut r_mit[a..a + 256]));
    }
    assert_eq!(violation_count(), vor, "OSYNTH Analyse im Audio-Thread darf nicht allokieren");
    assert_eq!(l_mit, l_ref, "Analyse in Stereo muss linken Kanal bitgenau durchreichen");
    assert_eq!(r_mit, r_ref, "Analyse in Stereo muss rechten Kanal bitgenau durchreichen");

    // 2. Live-Telemetrie (StereoAbgriff, Loudness, True Peak, Korrelation, Balance, BPM) gefüllt
    let g = ps_mit.geraet(&an_id).expect("Geteilt für Analyse");
    let az = &g.anzeige.analyse;
    assert!(az.abgriff.stand() >= 32_768);
    assert!(az.lufs_momentan.lesen() > -40.0, "LUFS Momentary: {}", az.lufs_momentan.lesen());
    assert!(az.tp_hoechst_db.lesen() > -20.0, "True Peak: {}", az.tp_hoechst_db.lesen());
    assert!((az.bpm.lesen() - 128.0).abs() < 0.1, "BPM: {}", az.bpm.lesen());
    assert!(az.balance.lesen() < -0.1, "L lauter als R -> Balance negativ: {}", az.balance.lesen());

    // 3. Abhör-Modus Side: L = -R am Ausgang
    let mut p_side = p_mit.clone();
    setzen(&mut p_side, &an_id, analyse_param::ABHOEREN, AnalyseAbhoeren::Side as u8 as f64);
    let mut ps_side = pruefstand(&d);
    starten(&mut ps_side, &p_side);
    let [ls, rs] = ps_side.rendern(8192, 256);
    for i in 2048..8192 {
        assert!((ls[i] + rs[i]).abs() < 1e-5, "Side-Abhören bei {i}: L={} R={}", ls[i], rs[i]);
    }
}

/// OSY-231 Opto-2A und OSY-232 Passiv-EQ 1A in der Engine: Kette mit Automation, Sidechain,
/// Zero-Alloc (`assert_no_alloc`), Live-Telemetrie und Export-Parität (256 vs. 1024).
#[test]
fn opto2a_und_passiv_eq1a_in_engine_zero_alloc_und_export_paritaet() {
    let d = ordner("eigen-analog-rack");
    let mut p = Projekt::neu("Analog-Rack-Engine", 124.0);
    let ton = ton_spur(&mut p, &d, "Vocal", 1.5);
    let sc = ton_spur(&mut p, &d, "Key", 1.5);
    let sc_id = p.spuren[sc].id.clone();

    let eq_id = p.spuren[ton].kanal.eigenes_geraet_hinzufuegen(EigenArt::PassivEq1a).id.clone();
    let op_id = p.spuren[ton].kanal.eigenes_geraet_hinzufuegen(EigenArt::Opto2a).id.clone();
    setzen(&mut p, &eq_id, passiv_eq1a_param::LOW_FREQ, PassivLowFreq::Hz60 as u8 as f64);
    setzen(&mut p, &eq_id, passiv_eq1a_param::LOW_BOOST, 6.0);
    setzen(&mut p, &eq_id, passiv_eq1a_param::LOW_ATTEN, 5.0);
    setzen(&mut p, &eq_id, passiv_eq1a_param::HIGH_FREQ, PassivHighFreq::Khz12 as u8 as f64);
    setzen(&mut p, &eq_id, passiv_eq1a_param::HIGH_BOOST, 3.5);
    setzen(&mut p, &eq_id, passiv_eq1a_param::ROEHRE, PassivRoehreModus::Warm as u8 as f64);

    setzen(&mut p, &op_id, opto2a_param::PEAK_REDUCTION, 58.0);
    setzen(&mut p, &op_id, opto2a_param::GAIN_DB, 4.0);
    setzen(&mut p, &op_id, opto2a_param::R37_EMPHASIS, 0.55);
    plugin_mut(&mut p, &op_id).sidechain = vec![SidechainQuelle { kanal: sc_id, abgriff: Abgriff::VorFader }];

    // Automation auf Passiv-EQ High Boost & Opto-2A Peak Reduction
    p.spuren[ton]
        .kanal
        .automation
        .kurve_oder_neu(&AutomationsZiel::Parameter { plugin: eq_id.clone(), param: passiv_eq1a_param::HIGH_BOOST })
        .punkte = vec![Punkt::neu(0.0, 0.2), Punkt::neu(2.0, 0.7)];
    p.spuren[ton]
        .kanal
        .automation
        .kurve_oder_neu(&AutomationsZiel::Parameter { plugin: op_id.clone(), param: opto2a_param::PEAK_REDUCTION })
        .punkte = vec![Punkt::neu(0.0, 0.35), Punkt::neu(2.0, 0.75)];

    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    let mut l = vec![0.0f32; 24_576];
    let mut r = vec![0.0f32; 24_576];
    let vor = violation_count();
    for a in (0..24_576).step_by(256) {
        assert_no_alloc(|| ps.block(&mut l[a..a + 256], &mut r[a..a + 256]));
    }
    assert_eq!(violation_count(), vor, "Opto-2A + Passiv-EQ 1A im Audio-Thread darf nicht allokieren");
    assert!(l.iter().chain(&r).all(|v| v.is_finite()));
    assert!(l[2000..].iter().any(|v| v.abs() > 0.05), "Analog-Rack-Kette liefert kein Signal");

    // Telemetrie aktiv
    let g_op = ps.geraet(&op_id).expect("Geteilt für Opto-2A");
    assert!(g_op.anzeige.opto2a.gr_max_db.lesen() > 1.0, "Opto-2A GR-Anzeige nicht befüllt");
    let g_eq = ps.geraet(&eq_id).expect("Geteilt für Passiv-EQ 1A");
    assert!(g_eq.anzeige.passiv_eq1a.aus_spitze.lesen() > 0.05, "Passiv-EQ Spitze nicht befüllt");

    // Export-Parität (256 vs. 1024)
    let mut ps_ex = pruefstand(&d);
    starten(&mut ps_ex, &p);
    let [l_ex, _] = ps_ex.rendern(24_576, 1024);
    let max_diff = l.iter().zip(&l_ex).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
    assert!(max_diff < 1e-4, "Export-Parität (256 vs 1024) weicht ab: {max_diff}");
}
