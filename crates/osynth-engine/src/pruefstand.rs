//! Prüfstand: derselbe Audio-Kern wie im Echtbetrieb, ohne Audio-Gerät, Block für Block.
//!
//! Für Tests und Messungen. `block` reserviert keinen Speicher (wie der JACK-Callback);
//! `projekt`, `befehl`, `pflegen` laufen auf der Steuerungs-Seite.
use crate::gemeinsam::MidiEin;
use crate::kern::{Frist, Kern, KernOptionen};
use crate::steuerung::{SteuerOptionen, Steuerung, paar};
use crate::{Befehl, Ereignis, SampleQuelle, Status};
use osynth_modell::Projekt;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct PruefOptionen {
    pub eingaenge: usize,
    /// Einblendung beim Start wie im Echtbetrieb
    pub einblenden: bool,
    pub metronom: bool,
    /// `Some(a)`: Frist wie in Echtzeit (Anteil der Blockdauer); `None`: großzügig (5 s)
    pub echtzeit_frist: Option<f64>,
    pub aufnahme_ordner: Option<PathBuf>,
    pub ausgang_db: f64,
    /// Kopfhörer-Modus (Deckel `deckel_db`; Schutzgrenze über `schutz_grenze_db`)
    pub kopfhoerer: bool,
    pub deckel_db: f64,
    /// Grenze des Ausgangsschutzes im Mix, dBFS (Standard +18 dBFS)
    pub schutz_grenze_db: f64,
    /// Auto-Input-Monitoring (Logic-Standard an)
    pub auto_mithoeren: bool,
    /// künstliche Latenz des Audio-Geräts (Eingang, Ausgang), Samples – für Loopback-Tests
    pub geraet_latenz: (u32, u32),
    /// manuelle Korrektur der Aufnahme, Samples
    pub aufnahme_korrektur: i64,
}

impl Default for PruefOptionen {
    fn default() -> Self {
        PruefOptionen {
            eingaenge: 2,
            einblenden: false,
            metronom: true,
            echtzeit_frist: None,
            aufnahme_ordner: None,
            ausgang_db: 0.0,
            kopfhoerer: false,
            deckel_db: -12.0,
            schutz_grenze_db: crate::SCHUTZ_GRENZE_STANDARD_DB,
            auto_mithoeren: true,
            geraet_latenz: (0, 0),
            aufnahme_korrektur: 0,
        }
    }
}

pub struct Pruefstand {
    st: Steuerung,
    kern: Kern,
    quelle: Box<dyn SampleQuelle>,
    opt: SteuerOptionen,
}

impl Pruefstand {
    /// MIDI-Quellen wie nach dem Verkabeln mit JACK: Index = `MidiEin::quelle`, Wert = Name
    /// des Geräte-Ports. Spuren mit `Eingang::Midi { port, .. }` filtern danach.
    pub fn midi_quellen_setzen(&mut self, quellen: Vec<Option<String>>) {
        self.st.midi_quellen_setzen(quellen);
    }

    /// MIDI-Ports, die der Audio-Server anbietet, auch nicht verbundene (in den Einstellungen
    /// ausgeschaltet). Ein gewählter Port, der weder hier noch in den Quellen steht, gilt als
    /// abgezogen: Die Spur hört dann auf alle MIDI-Eingänge (af-32).
    pub fn midi_vorhanden_setzen(&mut self, ports: Vec<String>) {
        self.st.midi_vorhanden_setzen(ports);
    }

    pub fn neu(abtastrate: u32, samples: Box<dyn SampleQuelle>) -> Pruefstand {
        Pruefstand::mit(abtastrate, samples, PruefOptionen::default())
    }

    pub fn mit(abtastrate: u32, samples: Box<dyn SampleQuelle>, o: PruefOptionen) -> Pruefstand {
        let opt = SteuerOptionen {
            kern: KernOptionen {
                frist: match o.echtzeit_frist {
                    Some(a) => Frist::Anteil(a),
                    None => Frist::Fest(5_000_000_000),
                },
                eingaenge: o.eingaenge,
                ausgang_db: o.ausgang_db,
                einblenden: o.einblenden,
                klick: o.metronom,
                kopfhoerer: o.kopfhoerer,
                deckel_db: o.deckel_db,
                schutz_grenze_db: o.schutz_grenze_db,
                auto_mithoeren: o.auto_mithoeren,
            },
            aufnahme_ordner: o.aufnahme_ordner,
            lautheit: true,
            aufnahme_korrektur: o.aufnahme_korrektur,
        };
        let (mut st, kern) = paar(abtastrate, opt.clone());
        st.geraet_latenz_setzen(o.geraet_latenz.0, o.geraet_latenz.1, 0);
        Pruefstand { st, kern, quelle: samples, opt }
    }

    /// Wie die Engine beim Neu-Verbinden (anderer Puffer, andere Abtastrate, JACK kam wieder):
    /// neue Steuerung und neuer Kern, die den Stand der alten übernehmen; Plugins starten in
    /// neuen Prozessen. Danach wie gewohnt [`Pruefstand::warten`].
    pub fn neu_aufsetzen(&mut self, abtastrate: u32) {
        let (mut st, kern) = paar(abtastrate, self.opt.clone());
        st.uebernehmen(&mut self.st, &*self.quelle);
        std::mem::swap(&mut self.st, &mut st);
        self.kern = kern;
        // alte Steuerung beendet ihre Plugin-Prozesse
        drop(st);
    }

    pub fn abtastrate(&self) -> u32 {
        self.st.sr
    }

    pub fn projekt(&mut self, p: &Projekt) {
        self.st.projekt(p, &*self.quelle);
    }

    pub fn befehl(&mut self, b: Befehl) {
        self.st.befehl(b);
    }

    /// Hintergrundarbeit der Steuerung (Müll, Meldungen, Plugins, Samples).
    pub fn pflegen(&mut self) {
        self.st.pflegen();
    }

    /// Warten, bis Plugins geladen und Samples gerendert sind.
    pub fn warten(&mut self, max: Duration) -> Result<(), String> {
        self.st.warten(max)
    }

    /// Einen Block rechnen (Länge = `aus_l.len()`, höchstens 4096). Reserviert nichts.
    pub fn block(&mut self, aus_l: &mut [f32], aus_r: &mut [f32]) {
        let n = aus_l.len().min(aus_r.len());
        self.kern.prozess(n, &[], &[], aus_l, aus_r);
    }

    /// Einen Block mit Eingängen und MIDI rechnen.
    pub fn block_mit(&mut self, eingang: &[&[f32]], midi: &[MidiEin], aus_l: &mut [f32], aus_r: &mut [f32]) {
        let n = aus_l.len().min(aus_r.len());
        self.kern.prozess(n, eingang, midi, aus_l, aus_r);
    }

    /// `n` Samples in Blöcken der Größe `block` rendern (bequem für Tests).
    pub fn rendern(&mut self, n: usize, block: usize) -> [Vec<f32>; 2] {
        let mut l = vec![0f32; n];
        let mut r = vec![0f32; n];
        let mut i = 0;
        while i < n {
            let m = (n - i).min(block).min(crate::gemeinsam::MAX_BLOCK);
            self.kern.prozess(m, &[], &[], &mut l[i..i + m], &mut r[i..i + m]);
            i += m;
        }
        [l, r]
    }

    /// Latenz eines Plugins (`Plugin.id`) vorgeben, statt der gemeldeten (Tests des
    /// Latenzausgleichs). Ein Gerät, das nicht geladen ist, wirkt dann wie eine reine Verzögerung.
    pub fn latenz_vorgeben(&mut self, plugin_id: &str, samples: Option<usize>) {
        self.st.latenz_vorgeben(plugin_id, samples);
    }

    /// Parameter eines geladenen Plugins oder eigenen Geräts (wie
    /// [`crate::Engine::plugin_parameter`]).
    pub fn plugin_parameter(&mut self, plugin_id: &str) -> Vec<osynth_plugin_host::ParamInfo> {
        if let Some(v) = self.st.eigen_parameter(plugin_id) {
            return v;
        }
        self.st.host.parameter(plugin_id).unwrap_or_default()
    }

    /// Prozess-ID des laufenden Plugin-Workers (für Robustheits- und Absturztests).
    pub fn plugin_pid(&self, plugin_id: &str) -> Option<u32> {
        self.st.host.pid(plugin_id)
    }

    /// Geteilter Zustand eines eigenen Geräts (wie [`crate::Engine::geraet`]).
    pub fn geraet(&self, plugin_id: &str) -> Option<std::sync::Arc<osynth_geraete::Geteilt>> {
        self.st.eigenes_geraet(plugin_id)
    }

    /// Generation des Graphen, den der Kern gerade rechnet. Wächst mit jedem Neuaufbau; bleibt
    /// sie gleich, ist eine Änderung ohne Neuaufbau angekommen.
    pub fn generation(&self) -> u64 {
        self.st.kern_generation()
    }

    pub fn status(&mut self) -> Status {
        self.st.status()
    }

    pub fn ereignisse(&mut self) -> Vec<Ereignis> {
        self.st.ereignisse()
    }

    /// Welche Audio-Eingänge das Projekt gerade offen hält (OSY-74; Bit i = Eingang i+1).
    pub fn eingaenge_gebraucht(&self) -> u32 {
        self.st.eingaenge_gebraucht()
    }
}
