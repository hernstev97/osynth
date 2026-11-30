//! OSY-51: Plugin-Zustände in der Engine, offline mit dem Prüfstand (nichts hörbar).
//!
//! * Neu-Verbinden (anderer Puffer, andere Rate, JACK kam wieder) startet die Plugins mit ihrem
//!   zuletzt gesicherten Zustand, nicht mit dem älteren aus dem Projekt.
//! * `Befehl::PluginZustaendeUebernehmen` setzt den Zustand einer wiederhergestellten Version im
//!   laufenden Plugin; ohne den Befehl lässt ein neuer `Plugin::zustand` das Plugin in Ruhe.
//!
//! Braucht Dragonfly Room Reverb (CLAP) und den gebauten `osynth-plugin-worker`.
mod hilfe;
use hilfe::*;
use osynth_engine::{Befehl, Ereignis, PruefOptionen, Pruefstand, SampleQuelle};
use osynth_modell::*;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Quelle mit Plugin-Zuständen (wie das Objektlager eines Projekts).
#[derive(Clone, Default)]
struct Lager(Arc<Mutex<HashMap<Inhalt, Vec<u8>>>>);

impl Lager {
    fn ablegen(&self, b: &[u8]) -> Inhalt {
        let i = Inhalt::von_bytes(b);
        self.0.lock().unwrap().insert(i.clone(), b.to_vec());
        i
    }
}

impl SampleQuelle for Lager {
    fn pfad(&self, s: &SampleVerweis) -> PathBuf {
        PathBuf::from(&s.datei)
    }
    fn zustand(&self, inhalt: &Inhalt) -> Option<Vec<u8>> {
        self.0.lock().unwrap().get(inhalt).cloned()
    }
}

struct Aufbau {
    ps: Pruefstand,
    p: Projekt,
    id: String,
    param: u32,
    lager: Lager,
}

fn aufbau() -> Option<Aufbau> {
    let pfad = plugin("~/.clap/DragonflyRoomReverb.clap")?;
    if !worker_bereit() {
        eprintln!("osynth-plugin-worker nicht gebaut, Test übersprungen");
        return None;
    }
    let lager = Lager::default();
    let mut p = Projekt::neu("Zustand", 120.0);
    let s = p.spur_hinzufuegen("Hall", SpurArt::Audio);
    let id = s.kanal.plugin_hinzufuegen(PluginFormat::Clap, &pfad, "", "Dragonfly Room Reverb").id.clone();
    let mut ps = Pruefstand::mit(SR, Box::new(lager.clone()), PruefOptionen { metronom: false, ..Default::default() });
    ps.projekt(&p);
    ps.warten(Duration::from_secs(30)).unwrap();
    let param = ps.plugin_parameter(&id).iter().find(|q| q.name == "Size").expect("Parameter Size").id;
    Some(Aufbau { ps, p, id, param, lager })
}

impl Aufbau {
    fn wert(&mut self) -> f64 {
        self.ps.plugin_parameter(&self.id).iter().find(|q| q.id == self.param).map(|q| q.wert).unwrap()
    }

    /// Blöcke rechnen (Parameter gehen mit dem nächsten Block ins Plugin), bis `soll` anliegt.
    fn bis_wert(&mut self, soll: f64) -> f64 {
        let t = Instant::now();
        loop {
            self.ps.rendern(4800, 256);
            self.ps.pflegen();
            let ist = self.wert();
            if (ist - soll).abs() < 1e-3 || t.elapsed() > Duration::from_secs(10) {
                return ist;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn setzen(&mut self, wert: f64) {
        self.ps.befehl(Befehl::PluginParameter { plugin_id: self.id.clone(), param_id: self.param, wert });
        assert!((self.bis_wert(wert) - wert).abs() < 1e-3, "Parameter kam nicht an");
    }

    /// Zustand holen wie beim Sichern und im Projekt ablegen.
    fn sichern(&mut self) -> Vec<u8> {
        self.ps.ereignisse();
        self.ps.befehl(Befehl::PluginZustaendeHolen);
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(10) {
            self.ps.pflegen();
            for e in self.ps.ereignisse() {
                if let Ereignis::PluginZustand { plugin_id, zustand } = e
                    && plugin_id == self.id
                {
                    let inhalt = self.lager.ablegen(&zustand);
                    self.plugin_mut().zustand = Some(inhalt);
                    return zustand;
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("kein Zustand");
    }

    fn plugin_mut(&mut self) -> &mut Plugin {
        &mut self.p.spuren[0].kanal.geraete[0]
    }
}

#[test]
fn neu_verbinden_behaelt_ungesicherte_aenderung() {
    let Some(mut a) = aufbau() else { return };
    // gesichert bei 0,25, danach ungesichert auf 0,75
    a.setzen(0.25);
    a.sichern();
    a.ps.projekt(&a.p);
    a.setzen(0.75);
    // die Aufsicht sichert jede Sekunde
    std::thread::sleep(Duration::from_millis(1500));
    a.ps.neu_aufsetzen(SR);
    a.ps.warten(Duration::from_secs(30)).unwrap();
    let ist = a.bis_wert(0.75);
    assert!((ist - 0.75).abs() < 1e-3, "nach dem Neu-Verbinden steht Size auf {ist} statt 0,75 (0,25 = Stand des letzten Sicherns)");
}

#[test]
fn wiederhergestellter_zustand_kommt_ins_laufende_plugin() {
    let Some(mut a) = aufbau() else { return };
    a.setzen(0.25);
    let alt = a.p.clone();
    a.sichern();
    let v1 = a.p.clone(); // „Version 1“ mit Size 0,25
    a.ps.projekt(&a.p);
    a.setzen(0.75);
    a.sichern(); // „Version 2“ mit Size 0,75
    a.ps.projekt(&a.p);
    assert!(alt != v1);

    // Ein neuer Plugin::zustand ohne den Befehl ändert das laufende Plugin nicht (er kommt
    // im Normalfall vom Plugin selbst)
    a.ps.projekt(&v1);
    assert!((a.bis_wert(0.25) - 0.75).abs() < 1e-3, "ohne Befehl darf sich nichts ändern");

    // Version 1 wiederhergestellt: Befehl, dann der Projektstand
    a.ps.befehl(Befehl::PluginZustaendeUebernehmen);
    a.ps.projekt(&v1);
    let ist = a.bis_wert(0.25);
    assert!((ist - 0.25).abs() < 1e-3, "wiederhergestellte Version: Size {ist} statt 0,25");
    // derselbe Prozess, kein Neuladen
    assert!(a.ps.status().plugins.iter().all(|(_, z)| *z == osynth_engine::PluginZustand::Laeuft));

    // Version ohne Zustand (Plugin frisch eingefügt): Plugin startet neu im Init-Zustand
    let mut ohne = v1.clone();
    ohne.spuren[0].kanal.geraete[0].zustand = None;
    a.ps.befehl(Befehl::PluginZustaendeUebernehmen);
    a.ps.projekt(&ohne);
    a.ps.warten(Duration::from_secs(30)).unwrap();
    let standard = a.ps.plugin_parameter(&a.id).iter().find(|q| q.id == a.param).map(|q| q.standard).unwrap();
    let ist = a.bis_wert(standard);
    assert!((ist - standard).abs() < 1e-3, "ohne Zustand: Size {ist} statt Standard {standard}");
}
