//! Eigene Geräte von OSYNTH in der Engine (OSY-29 Kanal-EQ, OSY-58 Kompressor).
//!
//! Ein eigenes Gerät ist im Modell ein `Plugin` mit `eigen: Some(..)`. Es läuft nicht in einem
//! Plugin-Prozess, sondern rechnet im Audio-Thread an seinem Platz in der Geräte-Kette
//! (`osynth_geraete::Instanz`). Dieses Modul hält, was dafür neu ist; `steuerung`, `graph` und
//! `kern` rufen nur hierher:
//!
//! * [`EigeneGeraete`] (Steuerung): je `Plugin::id` ein [`EigenPlatz`] mit dem geteilten
//!   Zustand (`osynth_geraete::Geteilt`). Er entsteht, wenn das Gerät zum ersten Mal im Projekt
//!   auftaucht, und verschwindet mit ihm. Er überlebt den Neuaufbau des Graphen und das
//!   Neu-Verbinden ([`EigeneGeraete::uebernehmen`]), damit die Oberfläche ihre Anzeige behält.
//! * [`instanz_uebernehmen`] (Audio-Thread, beim Tausch des Graphen): Die laufende Instanz
//!   wandert in den neuen Graphen, Filterzustände und Hüllkurven reißen nicht ab.
//! * [`stufe_rechnen`] (Audio-Thread): den Block rechnen, an den Parameter-Ereignissen geteilt.
//!
//! Werte kommen aus dem Modell über `Geteilt::abgleichen` (kein Neuaufbau), zeitgenaue
//! Änderungen (`Befehl::PluginParameter`, Automation OSY-21) als Parameter-Ereignisse über
//! [`stufe_rechnen`].
use crate::graph::{GeraetArt, Graph, RtSidechain};
use osynth_geraete::{Geteilt, Instanz};
use osynth_ipc::Ev;
use osynth_modell::{EigenArt, EigenGeraet, Plugin, Projekt};
use osynth_plugin_host::ParamInfo;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

/// Was Steuerung und Audio-Thread je eigenem Gerät teilen.
#[derive(Clone)]
pub(crate) struct EigenPlatz {
    pub geteilt: Arc<Geteilt>,
    /// Rechenzeit des letzten Blocks in ns (schreibt der Audio-Thread)
    pub rechenzeit_ns: Arc<AtomicU32>,
}

/// Die eigenen Geräte des zuletzt abgeglichenen Projekts, je `Plugin::id`. Nur Steuerung.
#[derive(Default)]
pub(crate) struct EigeneGeraete {
    plaetze: HashMap<String, EigenPlatz>,
}

impl EigeneGeraete {
    /// Mit dem Projekt abgleichen: neue Geräte anlegen, verschwundene vergessen, Einstellungen
    /// und Umgehen an den Audio-Thread geben. Billig, wenn sich nichts geändert hat; baut nie
    /// den Graphen neu.
    pub fn abgleichen(&mut self, p: &Projekt) {
        let mut da: HashSet<&str> = HashSet::new();
        for (_, g) in crate::graph::aktive_plugins(p) {
            let Some(e) = &g.eigen else { continue };
            let Some(art) = e.art() else { continue };
            da.insert(g.id.as_str());
            // dieselbe ID mit anderer Art (kommt nur aus kaputten Projekten): neu anlegen
            if self.plaetze.get(&g.id).is_some_and(|pl| pl.geteilt.art != art) {
                self.plaetze.remove(&g.id);
            }
            let pl = self
                .plaetze
                .entry(g.id.clone())
                .or_insert_with(|| EigenPlatz { geteilt: Geteilt::neu(e), rechenzeit_ns: Arc::new(AtomicU32::new(0)) });
            pl.geteilt.abgleichen(e);
            pl.geteilt.umgangen.store(g.umgangen, Ordering::Relaxed);
        }
        self.plaetze.retain(|id, _| da.contains(id.as_str()));
    }

    pub fn platz(&self, plugin_id: &str) -> Option<&EigenPlatz> {
        self.plaetze.get(plugin_id)
    }

    pub fn hat(&self, plugin_id: &str) -> bool {
        self.plaetze.contains_key(plugin_id)
    }

    pub fn alle(&self) -> impl Iterator<Item = (&String, &EigenPlatz)> {
        self.plaetze.iter()
    }

    /// Neu-Verbinden: die Plätze der alten Steuerung weiterbenutzen (dieselben `Arc`), damit
    /// die Oberfläche ihre Anzeige behält. Die Instanzen entstehen mit dem neuen Graphen neu
    /// (andere Abtastrate möglich).
    pub fn uebernehmen(&mut self, alt: &EigeneGeraete) {
        self.plaetze = alt.plaetze.clone();
    }
}

/// Teil des Strukturschlüssels der Steuerung: Ändert sich die Art oder die gemeldete Latenz
/// eines eigenen Geräts, muss der Graph neu gebaut werden (Latenzausgleich). `None` bei
/// fremden Plugins.
pub(crate) fn struktur(g: &Plugin, abtastrate: u32) -> Option<(EigenArt, usize)> {
    g.eigen.as_ref().and_then(|e| Some((e.art()?, osynth_geraete::latenz(e, abtastrate as f64))))
}

/// Parameter eines eigenen Geräts, wie [`crate::Engine::plugin_parameter`] sie für fremde
/// Plugins liefert: Wert und Standard normiert, Text mit Einheit.
pub(crate) fn parameter_infos(e: &EigenGeraet) -> Vec<ParamInfo> {
    let Some(art) = e.art() else { return Vec::new() };
    e.parameter()
        .into_iter()
        .map(|p| {
            let wert = e.wert(p.id).unwrap_or(p.bereich.standard);
            ParamInfo {
                id: p.id,
                name: p.name,
                wert: p.bereich.normiert(wert),
                standard: p.bereich.normiert(p.bereich.standard),
                text: p.bereich.text(wert),
                stufen: p.bereich.stufen(),
                // was die Latenz ändert (Phasenmodus, Auflösung, Charakter des Kanal-EQ), nimmt ein
                // laufendes Gerät nicht an: nicht zur Automation anbieten
                automatisierbar: osynth_modell::param_automatisierbar(art, p.id),
            }
        })
        .collect()
}

/// Audio-Thread, beim Tausch des Graphen: Rechnet `alt` dasselbe Gerät (derselbe geteilte
/// Zustand) mit derselben Abtastrate und Latenz, wandert die laufende Instanz in den neuen
/// Graphen. Die frisch gebaute geht ungenutzt mit dem alten Graphen zurück und wird außerhalb
/// des Audio-Threads freigegeben. Reserviert nichts (zwei Zeiger tauschen).
#[inline]
pub(crate) fn instanz_uebernehmen(neu: &mut Box<Instanz>, alt: &mut Box<Instanz>) {
    if Arc::ptr_eq(neu.geteilt(), alt.geteilt()) && neu.abtastrate() == alt.abtastrate() && neu.latenz() == alt.latenz() {
        std::mem::swap(neu, alt);
    }
}

/// Audio-Thread, nach dem Zurücksetzen des Ausgangsschutzes: Zustand aller eigenen Geräte
/// löschen (Filter, Hüllkurven). Ein NaN oder Inf, das den Schutz ausgelöst hat, bliebe sonst
/// in rekursiven Filtern hängen und löste ihn sofort wieder aus. Einstellungen bleiben.
pub(crate) fn alle_zuruecksetzen(g: &mut Graph) {
    for k in g.kanaele.iter_mut() {
        for d in k.geraete.iter_mut() {
            if let GeraetArt::Eigen(instanz) = &mut d.art {
                instanz.zuruecksetzen();
            }
        }
    }
}

/// Audio-Thread: ein eigenes Gerät an seiner Stufe der Kette rechnen, an Ort und Stelle in
/// `buf`. `ereignisse`: Parameter-Ereignisse dieses Blocks (normiert 0…1, wie bei fremden
/// Plugins; aus `Befehl::PluginParameter` und aus der Automation, OSY-21). `sidechain`: Summe
/// der gewählten Quellen (schon zeitgleich zum Eingang), `None` = keine Quelle gewählt.
/// Reserviert nichts.
///
/// **Zeitgenau:** Der Block wird an den Zeitpunkten der Ereignisse (`Ev::offset`) geteilt, jedes
/// Parameter- und MIDI-Ereignis wirkt ab seinem Sample. So klingt eine Automationsfahrt und
/// jede MIDI-Note bei jeder Blockgröße gleich (Wiedergabe, Export und Tests); das Gerät glättet
/// zusätzlich selbst, damit kein Sprung knackt.
#[inline]
pub(crate) fn stufe_rechnen(
    instanz: &mut Instanz,
    ereignisse: &mut [Ev],
    tr: &osynth_ipc::Transport,
    buf: &mut [Box<[f32]>; 2],
    sidechain: Option<&RtSidechain>,
    n: usize,
) {
    let [l, r] = buf;
    instanz.transport(tr.tempo, tr.playing != 0, tr.song_pos_beats);
    if ereignisse.is_empty() {
        instanz.prozess(&mut l[..n], &mut r[..n], sidechain.map(|sc| [&sc.buf[0][..n], &sc.buf[1][..n]]));
        return;
    }
    // Stabile Einfüge-Sortierung nach `offset`: O(E) wenn bereits sortiert, strikt Zero-Alloc,
    // eliminiert O(E²)-Scans bei vielen Automations- und MIDI-Ereignissen.
    for i in 1..ereignisse.len() {
        if ereignisse[i].offset < ereignisse[i - 1].offset {
            let e = ereignisse[i];
            let mut j = i;
            while j > 0 && ereignisse[j - 1].offset > e.offset {
                ereignisse[j] = ereignisse[j - 1];
                j -= 1;
            }
            ereignisse[j] = e;
        }
    }
    let anwenden = |inst: &mut Instanz, e: &Ev| match e.kind {
        osynth_ipc::EV_PARAM => inst.parameter_normiert(e.param_id, e.value),
        osynth_ipc::EV_MIDI => inst.midi([e.status, e.d1, e.d2]),
        _ => {}
    };
    let mut a = 0usize;
    let mut idx = 0usize;
    let len = ereignisse.len();
    loop {
        // Alles an Position `a` anwenden
        while idx < len && ereignisse[idx].offset as usize == a {
            let e = &ereignisse[idx];
            if e.kind == osynth_ipc::EV_PARAM || e.kind == osynth_ipc::EV_MIDI {
                anwenden(instanz, e);
            }
            idx += 1;
        }
        if a >= n {
            break;
        }
        // Nächstes wirksames Ereignis innerhalb des Blocks finden
        let mut naechst = n;
        let mut scan = idx;
        while scan < len {
            let e = &ereignisse[scan];
            let o = e.offset as usize;
            if o >= n {
                break;
            }
            if e.kind == osynth_ipc::EV_PARAM || e.kind == osynth_ipc::EV_MIDI {
                naechst = o;
                break;
            }
            scan += 1;
        }
        instanz.prozess(&mut l[a..naechst], &mut r[a..naechst], sidechain.map(|sc| [&sc.buf[0][a..naechst], &sc.buf[1][a..naechst]]));
        a = naechst;
    }
    // Ereignisse hinter dem Block gehen nicht verloren (gelten ab dem nächsten)
    while idx < len {
        let e = &ereignisse[idx];
        if e.kind == osynth_ipc::EV_PARAM || e.kind == osynth_ipc::EV_MIDI {
            anwenden(instanz, e);
        }
        idx += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use osynth_modell::{PluginFormat, SpurArt, eq_param, komp_param, param_bereich};

    #[test]
    fn plaetze_folgen_dem_projekt() {
        let mut p = Projekt::neu("t", 120.0);
        let s = p.spur_hinzufuegen("A", SpurArt::Audio);
        let eq = s.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq).id.clone();
        let fremd = s.kanal.plugin_hinzufuegen(PluginFormat::Clap, "/x.clap", "x", "X").id.clone();
        let komp = p.master.eigenes_geraet_hinzufuegen(EigenArt::Kompressor).id.clone();
        let mut e = EigeneGeraete::default();
        e.abgleichen(&p);
        assert!(e.hat(&eq) && e.hat(&komp) && !e.hat(&fremd));
        assert_eq!(e.alle().count(), 2);
        let g = e.platz(&eq).unwrap().geteilt.clone();
        assert_eq!(g.art, EigenArt::KanalEq);
        let version = g.version();

        // unverändert: derselbe Platz, keine neue Version
        e.abgleichen(&p);
        assert!(Arc::ptr_eq(&g, &e.platz(&eq).unwrap().geteilt));
        assert_eq!(g.version(), version);
        // Wert und Umgehen kommen an
        let plugin = &mut p.spuren[0].kanal.geraete[0];
        plugin.eigen.as_mut().unwrap().setzen(eq_param::AUSGANG, -7.0);
        plugin.umgangen = true;
        e.abgleichen(&p);
        assert!(Arc::ptr_eq(&g, &e.platz(&eq).unwrap().geteilt));
        assert_eq!(g.soll(eq_param::AUSGANG), Some(-7.0));
        assert!(g.version() > version && g.umgangen.load(Ordering::Relaxed));

        // Neu-Verbinden: dieselben Plätze
        let mut neu = EigeneGeraete::default();
        neu.uebernehmen(&e);
        neu.abgleichen(&p);
        assert!(Arc::ptr_eq(&g, &neu.platz(&eq).unwrap().geteilt));

        // dieselbe ID mit anderer Art: neuer Platz
        p.spuren[0].kanal.geraete[0].eigen = Some(EigenArt::Kompressor.standard());
        e.abgleichen(&p);
        assert_eq!(e.platz(&eq).unwrap().geteilt.art, EigenArt::Kompressor);
        // Gerät weg: Platz weg
        p.spuren[0].kanal.geraete.remove(0);
        e.abgleichen(&p);
        assert!(!e.hat(&eq) && e.hat(&komp));
    }

    #[test]
    fn strukturschluessel_traegt_art_und_latenz() {
        let mut p = Projekt::neu("t", 120.0);
        let s = p.spur_hinzufuegen("A", SpurArt::Audio);
        s.kanal.plugin_hinzufuegen(PluginFormat::Clap, "/x.clap", "x", "X");
        s.kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor);
        assert_eq!(struktur(&s.kanal.geraete[0], 48_000), None);
        let g = &s.kanal.geraete[1];
        let soll = osynth_geraete::latenz(g.eigen.as_ref().unwrap(), 48_000.0);
        assert_eq!(struktur(g, 48_000), Some((EigenArt::Kompressor, soll)));
        // ein Wert ändert den Schlüssel nicht, solange die Latenz bleibt
        let mut h = g.clone();
        h.eigen.as_mut().unwrap().setzen(komp_param::SCHWELLE, -40.0);
        if osynth_geraete::latenz(h.eigen.as_ref().unwrap(), 48_000.0) == soll {
            assert_eq!(struktur(&h, 48_000), struktur(g, 48_000));
        }
    }

    #[test]
    fn parameterliste_normiert_mit_text() {
        let mut e = EigenArt::KanalEq.standard();
        e.setzen(eq_param::band(2, eq_param::FREQUENZ), 1800.0);
        let liste = parameter_infos(&e);
        assert_eq!(liste.len(), e.parameter().len());
        let f = liste.iter().find(|q| q.id == eq_param::band(2, eq_param::FREQUENZ)).unwrap();
        let b = param_bereich(EigenArt::KanalEq, f.id).unwrap();
        assert_eq!(f.text, "1,80 kHz");
        assert!((b.wert(f.wert) - 1800.0).abs() < 1e-6 && (0.0..=1.0).contains(&f.standard) && f.automatisierbar);
        // Phasenmodus, Auflösung und Charakter ändern die Latenz: in der Liste, aber nicht automatisierbar
        for id in [eq_param::PHASENMODUS, eq_param::AUFLOESUNG, eq_param::CHARAKTER] {
            assert!(!liste.iter().find(|q| q.id == id).unwrap().automatisierbar, "{id}");
        }
        assert!(liste.iter().find(|q| q.id == eq_param::AUTO_GAIN).unwrap().automatisierbar);
        // der Dynamik-Modus eines Bands schaltet die spektrale Stufe (Latenz): nicht automatisierbar
        let mut mit_band = EigenArt::KanalEq.standard();
        mit_band.setzen(eq_param::band(0, eq_param::GAIN), 3.0);
        let liste_band = parameter_infos(&mit_band);
        if let Some(q) = liste_band.iter().find(|q| q.id == eq_param::band_ext(0, eq_param::DYN_MODUS)) {
            assert!(!q.automatisierbar);
        }
        assert!(!eq_param::automatisierbar(eq_param::band_ext(5, eq_param::DYN_MODUS)) && eq_param::automatisierbar(eq_param::band_ext(5, eq_param::DYN_ATTACK)));
        assert!(parameter_infos(&EigenArt::Kompressor.standard()).iter().all(|q| q.automatisierbar));
        // Multiband: Modus, Überabtastung und Lookahead-Schalter ändern die Latenz
        let mb = parameter_infos(&EigenArt::Multiband.standard());
        for id in [osynth_modell::multiband_param::MODUS, osynth_modell::multiband_param::UEBERABTASTUNG, osynth_modell::multiband_param::LOOKAHEAD_AN] {
            assert!(!mb.iter().find(|q| q.id == id).unwrap().automatisierbar, "{id}");
        }
        assert!(mb.iter().find(|q| q.id == osynth_modell::multiband_param::MIX).unwrap().automatisierbar);
        // Bänder, die nicht angelegt sind, stehen nicht in der Liste
        assert!(!liste.iter().any(|q| q.id == eq_param::band(7, eq_param::GAIN)));
        // Parameter-Ereignisse: nur Art 1 (Parameter) zählt, MIDI wird übergangen
        let geteilt = Geteilt::neu(&e);
        let mut inst = Instanz::neu(geteilt, 48_000.0, 64);
        let aus = param_bereich(EigenArt::KanalEq, eq_param::AUSGANG).unwrap();
        let mut ev = [
            Ev { kind: 0, param_id: eq_param::AUSGANG, value: 0.0, ..Default::default() },
            Ev { kind: 1, param_id: eq_param::AUSGANG, value: aus.normiert(-12.0), ..Default::default() },
            Ev { kind: 1, param_id: 999_999, value: 0.5, ..Default::default() },
        ];
        let tr = osynth_ipc::Transport::default();
        let neu_puffer = || [vec![0.5f32; 64].into_boxed_slice(), vec![0.5f32; 64].into_boxed_slice()];
        let mut buf = neu_puffer();
        stufe_rechnen(&mut inst, &mut ev, &tr, &mut buf, None, 64);
        for _ in 0..400 {
            buf = neu_puffer();
            stufe_rechnen(&mut inst, &mut [], &tr, &mut buf, None, 64);
        }
        let (l, r) = (&buf[0], &buf[1]);
        assert!((20.0 * (l[63] as f64 / 0.5).log10() + 12.0).abs() < 0.05, "{}", l[63]);
        assert_eq!(l, r);
    }
}
