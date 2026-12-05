//! `osynth --leistung <projektordner>`: Messlauf ohne Fenster und ohne Ton (OSY-90).
//!
//! Öffnet eine **Kopie** des Projekts (das Original bleibt unberührt und darf in einem
//! laufenden OSYNTH offen sein), startet die Engine wie das Programm über JACK/PipeWire, lässt
//! das Projekt eine Weile im Cycle laufen und zählt, was Knistern macht:
//!
//! * Aussetzer des Audio-Servers (xruns),
//! * Blöcke, deren Rechnung länger dauerte als der Block,
//! * Plugin-Blöcke, die ein Plugin-Prozess nicht rechtzeitig geliefert hat,
//! * die Verteilung der Rechenzeit je Block und die Spitzen je Plugin-Prozess (Rechenzeit,
//!   Weckzeit, Rundlauf).
//!
//! **Nichts ist zu hören:** Die Ausgänge von OSYNTH werden mit keinem Gerät verbunden
//! (`verbinden: false`), Eingänge und MIDI auch nicht. Der JACK-Client heißt „OSYNTH-Messung“.
//!
//! Aufruf:
//! ```text
//! osynth --leistung ORDNER [--sekunden 20] [--puffer 256] [--mal N] [--eq-komp]
//!        [--drumzeilen N] [--steht] [--frist ANTEIL] [--leistungsprofil] [--ohne-vorab]
//!        [--bericht DATEI.json]
//! ```
//! * `--puffer N`: Puffergröße anfragen (wie die Einstellung im Programm).
//! * `--mal N`: jede Spur N-mal (ein größeres Projekt aus demselben Material).
//! * `--eq-komp`: auf jede Spur ohne Kanal-EQ bzw. Kompressor einen setzen.
//! * `--drumzeilen N`: jedes Muster auf N Zeilen bringen (alle Sechzehntel gesetzt, reihum).
//! * `--steht`: nicht abspielen (Leerlauf messen).
//! * `--frist A`: Anteil der Blockdauer, den der Audio-Thread auf Plugins wartet.
//! * `--leistungsprofil`: das Leistungsprofil des Systems für die Dauer des Laufs halten, wie
//!   es das Programm mit der Einstellung „Leistungsprofil“ tut. Ohne die Angabe bleibt das
//!   System, wie es ist.
//! * `--ohne-vorab`: Gegenprobe, Plugins späterer Ebenen nicht vorab anstoßen (Stand vor
//!   OSY-90; zusammen mit `--frist 0.6` das alte Verhalten).
//! * `--puffer` gilt wie im Programm für alles, was am selben Gerät hängt: nicht benutzen,
//!   solange ein anderes OSYNTH spielt.
use crate::sitzung::Sitzung;
use osynth_engine::{Befehl, Engine, Konfig, LAST_STUFEN, PluginZustand};
use osynth_modell::{EigenArt, Projekt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Was der Aufruf verlangt.
#[derive(Clone, Debug)]
pub struct Auftrag {
    pub ordner: PathBuf,
    pub sekunden: f64,
    pub puffer: Option<u32>,
    pub mal: usize,
    pub eq_komp: bool,
    pub drumzeilen: Option<usize>,
    pub steht: bool,
    pub frist: Option<f64>,
    /// Leistungsprofil des Systems halten wie das Programm (`leistungsprofil.rs`)
    pub leistungsprofil: bool,
    /// Gegenprobe: Plugins späterer Ebenen nicht vorab anstoßen (Stand vor OSY-90)
    pub ohne_vorab: bool,
    pub bericht: Option<PathBuf>,
}

impl Auftrag {
    /// Aus den Argumenten hinter `--leistung`.
    pub fn aus(args: &[String]) -> Result<Auftrag, String> {
        let ordner = args.first().filter(|a| !a.starts_with("--")).map(PathBuf::from).ok_or("Projektordner fehlt: osynth --leistung ORDNER")?;
        let wert = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
        let zahl = |name: &str| -> Result<Option<f64>, String> {
            match wert(name) {
                Some(w) => w.replace(',', ".").parse::<f64>().map(Some).map_err(|_| format!("{name}: „{w}“ ist keine Zahl")),
                None => Ok(None),
            }
        };
        Ok(Auftrag {
            ordner,
            sekunden: zahl("--sekunden")?.unwrap_or(20.0).clamp(1.0, 3600.0),
            puffer: zahl("--puffer")?.map(|p| p as u32),
            mal: zahl("--mal")?.map(|m| m as usize).unwrap_or(1).clamp(1, 64),
            eq_komp: args.iter().any(|a| a == "--eq-komp"),
            drumzeilen: zahl("--drumzeilen")?.map(|z| (z as usize).clamp(1, 64)),
            steht: args.iter().any(|a| a == "--steht"),
            frist: zahl("--frist")?,
            leistungsprofil: args.iter().any(|a| a == "--leistungsprofil"),
            ohne_vorab: args.iter().any(|a| a == "--ohne-vorab"),
            bericht: wert("--bericht").map(PathBuf::from),
        })
    }
}

/// Rechenzeit je Thread dieses Prozesses in Sekunden (Name, Benutzer- plus Systemzeit), aus
/// `/proc/self/task`. Gleichnamige Threads werden zusammengezählt.
fn thread_zeiten() -> std::collections::BTreeMap<String, f64> {
    let mut m = std::collections::BTreeMap::new();
    let takt = unsafe { libc::sysconf(libc::_SC_CLK_TCK) }.max(1) as f64;
    let Ok(dir) = std::fs::read_dir("/proc/self/task") else { return m };
    for e in dir.flatten() {
        let name = std::fs::read_to_string(e.path().join("comm")).unwrap_or_default().trim().to_string();
        let stat = std::fs::read_to_string(e.path().join("stat")).unwrap_or_default();
        // Felder hinter dem Namen in Klammern: utime ist das 12., stime das 13. danach
        let Some(rest) = stat.rsplit_once(')').map(|(_, r)| r) else { continue };
        let f: Vec<&str> = rest.split_whitespace().collect();
        let ticks = f.get(11).and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.0) + f.get(12).and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.0);
        *m.entry(name).or_insert(0.0) += ticks / takt;
    }
    m
}

/// Seitenfehler (klein, groß) der Audio-Threads seit ihrem Start: des eigenen (`data-loop…`, der
/// JACK-Thread von PipeWire) und der Plugin-Prozesse (`osynth-plugin-a…`, Kindprozesse).
/// Ein großer Seitenfehler holt eine ausgelagerte Seite zurück (Auslagerungsspeicher, zram) und
/// hält den Audio-Thread so lange auf; mit gesperrtem Speicher (`mlock`) gäbe es keine.
fn seitenfehler() -> [(u64, u64); 2] {
    fn threads(pid: &str, name: &str) -> (u64, u64) {
        let mut summe = (0, 0);
        let Ok(dir) = std::fs::read_dir(format!("/proc/{pid}/task")) else { return summe };
        for e in dir.flatten() {
            if !std::fs::read_to_string(e.path().join("comm")).unwrap_or_default().starts_with(name) {
                continue;
            }
            let stat = std::fs::read_to_string(e.path().join("stat")).unwrap_or_default();
            let Some(rest) = stat.rsplit_once(')').map(|(_, r)| r) else { continue };
            let f: Vec<&str> = rest.split_whitespace().collect();
            let zahl = |i: usize| f.get(i).and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
            summe.0 += zahl(7);
            summe.1 += zahl(9);
        }
        summe
    }
    let mut plugins = (0, 0);
    if let Ok(dir) = std::fs::read_dir("/proc/self/task") {
        for e in dir.flatten() {
            for kind in std::fs::read_to_string(e.path().join("children")).unwrap_or_default().split_whitespace() {
                let (a, b) = threads(kind, "osynth-plugin-a");
                plugins.0 += a;
                plugins.1 += b;
            }
        }
    }
    [threads("self", "data-loop"), plugins]
}

/// Ordner rekursiv kopieren (ohne die Sitzungssperre des Originals anzufassen).
fn kopieren(von: &Path, nach: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(nach)?;
    for e in std::fs::read_dir(von)? {
        let e = e?;
        let ziel = nach.join(e.file_name());
        let art = e.file_type()?;
        if art.is_dir() {
            kopieren(&e.path(), &ziel)?;
        } else if art.is_file() {
            std::fs::copy(e.path(), &ziel)?;
        }
    }
    Ok(())
}

/// Projekt vergrößern: jede Spur `mal`-mal, EQ und Kompressor auf jeder Spur, mehr Drum-Zeilen.
pub fn vergroessern(p: &mut Projekt, mal: usize, eq_komp: bool, drumzeilen: Option<usize>) {
    if let Some(n) = drumzeilen {
        for m in p.muster.iter_mut() {
            let Some(vorlage) = m.zeilen.first().cloned() else { continue };
            let schritte = m.laenge;
            while m.zeilen.len() < n {
                let i = m.zeilen.len();
                let mut z = vorlage.clone();
                z.id = osynth_modell::neue_id("zeile");
                // Töne der vorhandenen Zeilen reihum: Die Klänge des Kits spielen mehrfach
                z.ton = m.zeilen[i % m.zeilen.len().max(1)].ton;
                z.steps = (0..schritte).filter(|s| (*s as usize + i) % 2 == 0).map(|nr| osynth_modell::Step::neu(nr, 90)).collect();
                m.zeilen.push(z);
            }
        }
    }
    if mal > 1 {
        let ids: Vec<String> = p.spuren.iter().map(|s| s.id.clone()).collect();
        let mut auswahl = crate::zustand::Auswahl::default();
        for id in ids {
            for _ in 1..mal {
                crate::spuren::spur_duplizieren(p, &mut auswahl, &id, true);
            }
        }
    }
    if eq_komp {
        for s in p.spuren.iter_mut() {
            for art in [EigenArt::KanalEq, EigenArt::Kompressor] {
                if !s.kanal.geraete.iter().any(|g| g.eigen_art() == Some(art)) {
                    s.kanal.eigenes_geraet_hinzufuegen(art);
                }
            }
        }
    }
}

/// Führt den Messlauf aus und liefert den Exit-Code (0 = gelaufen, 1 = Fehler beim Aufbau).
pub fn ausfuehren(a: &Auftrag) -> i32 {
    match ablauf(a) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("osynth --leistung: {e}");
            1
        }
    }
}

fn ablauf(a: &Auftrag) -> Result<(), String> {
    let temp = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join(format!("osynth-leistung-{}", std::process::id()));
    let kopie = temp.join("Projekt");
    kopieren(&a.ordner, &kopie).map_err(|e| format!("{} kopieren: {e}", a.ordner.display()))?;
    let ergebnis = messen(a, &kopie);
    let _ = std::fs::remove_dir_all(&temp);
    ergebnis
}

fn messen(a: &Auftrag, kopie: &Path) -> Result<(), String> {
    // wie das Programm: Profil halten, bevor die Engine startet; endet mit diesem Lauf
    let mut profil = a.leistungsprofil.then(crate::leistungsprofil::Halter::starten);
    osynth_engine::plugins_vorab_anstossen(!a.ohne_vorab);
    let mut s = Sitzung::oeffnen(kopie)?;
    vergroessern(&mut s.projekt, a.mal, a.eq_komp, a.drumzeilen);
    let p = &mut s.projekt;
    if !a.steht && !p.loop_bereich.an {
        // ohne Cycle liefe das Projekt aus dem Material heraus: die ersten vier Takte im Kreis
        p.loop_bereich.an = true;
        p.loop_bereich.start = 0.0;
        p.loop_bereich.ende = 16.0;
    }
    let alle_geraete = |p: &Projekt| -> (usize, usize) {
        let mut fremde = 0usize;
        let mut eigene = 0usize;
        let mut zaehlen = |g: &osynth_modell::Plugin| {
            if g.eigen.is_some() {
                eigene += 1;
            } else {
                fremde += 1;
            }
        };
        for sp in &p.spuren {
            for g in &sp.kanal.geraete {
                if !sp.geraet_eingefroren(g) {
                    zaehlen(g);
                }
            }
            if !sp.ist_eingefroren() {
                if let Some(kit) = sp.drumkit_aktiv() {
                    for kl in &kit.klaenge {
                        for g in &kl.kanal.geraete {
                            zaehlen(g);
                        }
                    }
                }
                for na in &sp.neben_ausgaenge {
                    for g in &na.kanal.geraete {
                        zaehlen(g);
                    }
                }
            }
        }
        for b in &p.busse {
            for g in &b.kanal.geraete {
                zaehlen(g);
            }
        }
        for g in &p.master.geraete {
            zaehlen(g);
        }
        (fremde, eigene)
    };
    let (fremde, eigene) = alle_geraete(p);
    println!("OSYNTH Messlauf: „{}“, {} Spuren, {} Busse, {} Plugin-Prozesse, {} eigene Geräte", p.titel, p.spuren.len(), p.busse.len(), fremde, eigene);

    // Nie hörbar: nichts verbinden. Eigener Client-Name, damit man ihn in pw-top erkennt.
    let standard = Konfig::default();
    let konfig = Konfig {
        client_name: "OSYNTH-Messung".into(),
        verbinden: false,
        eingaenge_verbinden: false,
        neu_verbinden_s: None,
        frist_anteil: a.frist.unwrap_or(standard.frist_anteil),
        aufnahme_ordner: kopie.join("Aufnahmen"),
        ..standard
    };
    let engine = Engine::starten(konfig, s.sample_quelle())?;
    if let Some(n) = a.puffer {
        engine.puffer_setzen(n)?;
    }
    // laden: bis alle Plugins laufen (oder eines scheitert)
    let t = Instant::now();
    loop {
        engine.projekt(&s.projekt);
        let st = engine.status();
        let _ = engine.ereignisse();
        if let Some((id, PluginZustand::Fehler(e))) = st.plugins.iter().find(|(_, z)| matches!(z, PluginZustand::Fehler(_))) {
            return Err(format!("Plugin {id}: {e}"));
        }
        if st.plugins.iter().all(|(_, z)| *z == PluginZustand::Laeuft) && t.elapsed() > Duration::from_millis(500) {
            break;
        }
        if t.elapsed() > Duration::from_secs(120) {
            return Err("Plugins nach 120 s nicht geladen".into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    println!("  geladen nach {:.1} s", t.elapsed().as_secs_f32());
    // einschwingen, dann zählen
    if !a.steht {
        engine.befehl(Befehl::Springen(s.projekt.loop_bereich.start));
        engine.befehl(Befehl::Abspielen);
    }
    let warm = Instant::now();
    while warm.elapsed() < Duration::from_secs(2) {
        engine.projekt(&s.projekt);
        let _ = (engine.status(), engine.ereignisse());
        std::thread::sleep(Duration::from_millis(16));
    }
    engine.last_zuruecksetzen();
    let spitzen_vorher: std::collections::HashMap<String, (u64, u64)> = engine
        .plugin_spitzen()
        .into_iter()
        .map(|sp| (sp.plugin_id, (sp.bloecke_ok, sp.bloecke_ohne)))
        .collect();
    let zeiten_vorher = thread_zeiten();
    let fehler_vorher = seitenfehler();
    let start = Instant::now();
    let mut anzeige_wechsel = 0u32;
    let mut letzte = (f32::NAN, f32::NAN);
    let mut abfragen = 0u32;
    let mut plugin_cpu: std::collections::BTreeMap<String, (f64, u32)> = Default::default();
    let mut st = engine.status();
    while start.elapsed().as_secs_f64() < a.sekunden {
        // wie die Oberfläche: je Bild Projekt abgleichen, Status und Ereignisse holen
        engine.projekt(&s.projekt);
        st = engine.status();
        let _ = engine.ereignisse();
        abfragen += 1;
        if (st.cpu, st.cpu_spitze) != letzte {
            anzeige_wechsel += 1;
            letzte = (st.cpu, st.cpu_spitze);
        }
        for (id, c) in &st.plugin_cpu {
            let e = plugin_cpu.entry(id.clone()).or_default();
            e.0 += *c as f64;
            e.1 += 1;
        }
        std::thread::sleep(Duration::from_millis(7));
    }
    let dauer = start.elapsed().as_secs_f64();
    let zeiten_nachher = thread_zeiten();
    let fehler_nachher = seitenfehler();
    let fehler = |i: usize| (fehler_nachher[i].0.saturating_sub(fehler_vorher[i].0), fehler_nachher[i].1.saturating_sub(fehler_vorher[i].1));
    let last = engine.last();
    let mut spitzen = engine.plugin_spitzen();
    for sp in &mut spitzen {
        if let Some(&(ok0, ohne0)) = spitzen_vorher.get(&sp.plugin_id) {
            sp.bloecke_ok = sp.bloecke_ok.saturating_sub(ok0);
            sp.bloecke_ohne = sp.bloecke_ohne.saturating_sub(ohne0);
        }
    }
    if !a.steht {
        engine.befehl(Befehl::Stop);
    }
    let block_ms = st.puffer as f64 / st.abtastrate.max(1) as f64 * 1000.0;
    let profil_text = match profil.as_mut().map(|h| h.stand()) {
        Some(crate::leistungsprofil::Stand::Gehalten) => "gehalten".to_string(),
        Some(crate::leistungsprofil::Stand::NichtVerfuegbar(w)) => format!("nicht verfügbar ({w})"),
        None => "nicht angefordert".to_string(),
    };
    println!("  {} Hz, Puffer {} ({:.2} ms je Block), {:.1} s gemessen, {} Blöcke, spielt: {}, Leistungsprofil: {}", st.abtastrate, st.puffer, block_ms, dauer, last.bloecke, st.spielt, profil_text);
    println!(
        "  Auslastung je Block: Mittel {:.1} %, 50 % der Blöcke unter {} %, 99 % unter {} %, 99,9 % unter {} %, Höchstwert {:.1} % ({:.2} ms)",
        last.mittel_prozent,
        grenze(last.quantil(0.5)),
        grenze(last.quantil(0.99)),
        grenze(last.quantil(0.999)),
        last.max_prozent,
        last.max_ms
    );
    println!("  Aussetzer: Audio-Server (xruns) {}, Blöcke über 100 % {}, verpasste Plugin-Blöcke {}", st.aussetzer, last.ueberlast, last.plugin_verpasst);
    println!("  Takt der Aufrufe: größte Verspätung {:.2} ms, {} Aufrufe über eine halbe Blockdauer zu spät", last.takt_max_ms, last.takt_spaet);
    let name = |id: &str| {
        s.projekt
            .spuren
            .iter()
            .find_map(|sp| {
                sp.kanal
                    .geraete
                    .iter()
                    .find(|g| g.id == id)
                    .map(|g| format!("{} · {}", sp.name, g.name))
                    .or_else(|| {
                        sp.drumkit_aktiv().and_then(|kit| {
                            kit.klaenge.iter().find_map(|kl| kl.kanal.geraete.iter().find(|g| g.id == id).map(|g| format!("{} / {} · {}", sp.name, kl.name, g.name)))
                        })
                    })
                    .or_else(|| sp.neben_ausgaenge.iter().find_map(|na| na.kanal.geraete.iter().find(|g| g.id == id).map(|g| format!("{} / {} · {}", sp.name, na.name, g.name))))
            })
            .or_else(|| s.projekt.busse.iter().find_map(|b| b.kanal.geraete.iter().find(|g| g.id == id).map(|g| format!("Bus {} · {}", b.name, g.name))))
            .or_else(|| s.projekt.master.geraete.iter().find(|g| g.id == id).map(|g| format!("Master · {}", g.name)))
            .unwrap_or_else(|| id.to_string())
    };
    for sp in &spitzen {
        println!(
            "  Plugin-Prozess {:<28} Rechnen max {:.2} ms, Wecken max {:.2} ms, Rundlauf max {:.2} ms, ohne Ergebnis {} von {}",
            name(&sp.plugin_id),
            sp.rechnen_max_ms,
            sp.wecken_max_ms,
            sp.rundlauf_max_ms,
            sp.bloecke_ohne,
            sp.bloecke_ok + sp.bloecke_ohne
        );
    }
    // Rechenzeit der eigenen Threads, in Prozent eines Kerns (Audio-Thread von JACK: „data-loop“;
    // der Haupt-Thread fragt hier ab wie die Oberfläche je Bild)
    let mut threads: Vec<(String, f64)> = zeiten_nachher.iter().map(|(n, t)| (n.clone(), (t - zeiten_vorher.get(n).copied().unwrap_or(0.0)) / dauer * 100.0)).filter(|(_, p)| *p >= 0.05).collect();
    threads.sort_by(|a, b| b.1.total_cmp(&a.1));
    let zeile: Vec<String> = threads.iter().map(|(n, p)| format!("{n} {p:.1} %")).collect();
    println!("  Threads von OSYNTH (Prozent eines Kerns): {}", zeile.join(", "));
    println!(
        "  Seitenfehler in den Audio-Threads während der Messung: Engine {} kleine, {} große; Plugin-Prozesse {} kleine, {} große (Sperrgrenze für Speicher: {})",
        fehler(0).0,
        fehler(0).1,
        fehler(1).0,
        fehler(1).1,
        sperrgrenze_text()
    );
    println!("  Anzeige (Mittel/Spitze) wechselte {:.1}-mal je Sekunde bei {:.0} Abfragen je Sekunde", anzeige_wechsel as f64 / dauer, abfragen as f64 / dauer);
    if let Some(datei) = &a.bericht {
        let verteilung: Vec<serde_json::Value> = last
            .verteilung
            .iter()
            .enumerate()
            .map(|(i, n)| serde_json::json!({ "bis_prozent": LAST_STUFEN.get(i), "bloecke": n }))
            .collect();
        let j = serde_json::json!({
            "projekt": s.projekt.titel,
            "spuren": s.projekt.spuren.len(),
            "plugin_prozesse": fremde,
            "eigene_geraete": eigene,
            "abtastrate": st.abtastrate,
            "puffer": st.puffer,
            "sekunden": dauer,
            "spielt": st.spielt,
            "leistungsprofil": profil_text,
            "frist_anteil": a.frist.unwrap_or(Konfig::default().frist_anteil),
            "plugins_vorab_anstossen": !a.ohne_vorab,
            "bloecke": last.bloecke,
            "auslastung_mittel_prozent": last.mittel_prozent,
            "auslastung_max_prozent": last.max_prozent,
            "block_max_ms": last.max_ms,
            "xruns": st.aussetzer,
            "bloecke_ueber_100_prozent": last.ueberlast,
            "plugin_bloecke_verpasst": last.plugin_verpasst,
            "takt_max_ms": last.takt_max_ms,
            "takt_spaet": last.takt_spaet,
            "verteilung": verteilung,
            "plugins": spitzen.iter().map(|sp| serde_json::json!({
                "name": name(&sp.plugin_id),
                "rechnen_max_ms": sp.rechnen_max_ms,
                "wecken_max_ms": sp.wecken_max_ms,
                "rundlauf_max_ms": sp.rundlauf_max_ms,
                "bloecke_ok": sp.bloecke_ok,
                "bloecke_ohne": sp.bloecke_ohne,
                "cpu_mittel_prozent": plugin_cpu.get(&sp.plugin_id).map(|(s, n)| s / (*n).max(1) as f64),
            })).collect::<Vec<_>>(),
            "eigene": st.plugin_cpu.iter().filter(|(id, _)| !spitzen.iter().any(|sp| &sp.plugin_id == id)).map(|(id, _)| serde_json::json!({
                "name": name(id),
                "cpu_mittel_prozent": plugin_cpu.get(id).map(|(s, n)| s / (*n).max(1) as f64),
            })).collect::<Vec<_>>(),
            "seitenfehler_audio_threads": { "engine_klein": fehler(0).0, "engine_gross": fehler(0).1, "plugins_klein": fehler(1).0, "plugins_gross": fehler(1).1 },
            "sperrgrenze_speicher": sperrgrenze_text(),
            "anzeige_wechsel_je_sekunde": anzeige_wechsel as f64 / dauer,
            "threads_prozent_eines_kerns": threads.iter().map(|(n, p)| serde_json::json!({ "name": n, "prozent": p })).collect::<Vec<_>>(),
        });
        if let Some(o) = datei.parent() {
            let _ = std::fs::create_dir_all(o);
        }
        std::fs::write(datei, serde_json::to_string_pretty(&j).unwrap_or_default()).map_err(|e| format!("{}: {e}", datei.display()))?;
        println!("  Bericht: {}", datei.display());
    }
    drop(engine);
    Ok(())
}

/// `RLIMIT_MEMLOCK` dieses Prozesses als Text.
fn sperrgrenze_text() -> String {
    let mut r = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
    if unsafe { libc::getrlimit(libc::RLIMIT_MEMLOCK, &mut r) } != 0 {
        return "unbekannt".into();
    }
    if r.rlim_cur == libc::RLIM_INFINITY { "unbegrenzt".into() } else { format!("{} MB", r.rlim_cur / (1024 * 1024)) }
}

fn grenze(g: f32) -> String {
    if g.is_finite() { format!("{g:.0}") } else { ">100".into() }
}
