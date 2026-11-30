//! Automation aufzeichnen (OSY-21): Touch, Latch und Write wie in Logic.
//!
//! Reine Logik ohne Oberfläche. Je Bild bekommt [`Aufzeichnung::schritt`] den Transport
//! (spielt, gehörte Position) und was die Regler gemeldet haben ([`ReglerEreignis`]). Sie
//! schreibt Punkte ins Projekt und führt die Liste der Ziele, die gerade von Hand geführt
//! werden ([`Aufzeichnung::gehalten`]); die gehen als `Befehl::AutomationHalten` an die Engine,
//! damit die alte Kurve nicht gegen die Hand arbeitet.
//!
//! * **Read:** Ein gehaltener Regler gilt, solange er gehalten wird, geschrieben wird nichts.
//! * **Touch:** schreibt, solange gehalten wird. Beim Loslassen springt die Kurve zurück auf
//!   das, was vorher da war.
//! * **Latch:** wie Touch, schreibt aber nach dem Loslassen mit dem letzten Wert weiter bis Stop.
//! * **Write:** Bei laufender Wiedergabe wird jede Kurve des Kanals überschrieben, auch ohne
//!   Berührung (mit dem Wert vom Start). Nach dem Stop wechselt der Kanal auf [`NACH_WRITE`].
//! * Schalter (Stumm) haben keine Haltedauer; für sie wirkt Touch wie Latch
//!   ([`SCHALTER_TOUCH_WIE_LATCH`]).
//!
//! Gibt es für ein bewegtes Ziel noch keine Kurve, legt die Aufzeichnung sie an (die Unterspur
//! erscheint von selbst, Entscheidung 36). Am Ende eines Durchgangs wird ausgedünnt
//! ([`AUSDUENNEN`]), damit aus einer Fahrt wenige Punkte werden.
use super::{kanal, kanal_mut, modellwert, modellwert_setzen};
use osynth_modell::automation::wert_bei;
use osynth_modell::{AutomationsModus, AutomationsZiel, Projekt, Punkt, Skala};
use std::time::{Duration, Instant};

/// Toleranz beim Ausdünnen, normiert: 1,2 % des Reglerwegs (am Fader um 0 dB rund 0,5 dB)
pub const AUSDUENNEN: f64 = 0.012;
/// Toleranz für Plugin-Parameter: 3 % des Wertebereichs. Werte aus dem Plugin-Fenster kommen
/// in Schüben von etwa 10 ms an, ihre Zeitpunkte streuen entsprechend; mit der engen Toleranz
/// bliebe fast jeder Punkt stehen.
pub const AUSDUENNEN_PARAMETER: f64 = 0.03;
/// Ein Wert ohne Haltemeldung (Mausrad, Doppelklick, Plugin ohne Gesten) gilt so lange als gehalten
pub const FRIST: Duration = Duration::from_millis(400);
/// Modus nach einem Write-Durchgang (Logic-Vorgabe „Write-Modus wechselt zu: Touch“)
pub const NACH_WRITE: AutomationsModus = AutomationsModus::Touch;
/// Touch behandelt Schalter wie Latch (ein Klick hat keine Dauer)
pub const SCHALTER_TOUCH_WIE_LATCH: bool = true;

/// Was ein Regler in einem Bild meldet.
#[derive(Clone, Debug, PartialEq)]
pub enum ReglerEreignis {
    /// Regler in diesem Bild gehalten (Maustaste unten). Bleibt die Meldung im nächsten Bild
    /// aus, ist er losgelassen.
    Gehalten { kanal: String, ziel: AutomationsZiel },
    /// Geste aus dem Plugin-Fenster: gehalten bis `an == false`
    Geste { kanal: String, ziel: AutomationsZiel, an: bool },
    /// Neuer Wert (normiert). `vorher`: Wert vor der Bewegung, falls bekannt.
    Wert { kanal: String, ziel: AutomationsZiel, wert: f64, vorher: Option<f64> },
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Halt {
    Keiner,
    /// muss jedes Bild neu gemeldet werden
    Bild,
    /// bis zum Ende der Geste
    Geste,
    /// bis zu diesem Zeitpunkt
    Frist(Instant),
}

#[derive(Clone, Debug)]
struct Durchgang {
    von: f64,
    bis: f64,
    /// Punkte der Kurve vor dem Durchgang
    vorher: Vec<Punkt>,
    /// Wert vor dem Durchgang, falls es noch keine Punkte gab
    vor_wert: f64,
}

#[derive(Clone, Debug)]
struct Lauf {
    kanal: String,
    ziel: AutomationsZiel,
    halt: Halt,
    gesehen: bool,
    wert: f64,
    /// Wert, bevor der Nutzer den Regler bewegt hat
    start_wert: f64,
    /// schreibt nach dem Loslassen weiter (Latch, Write)
    eingerastet: bool,
    durchgang: Option<Durchgang>,
}

#[derive(Default)]
pub struct Aufzeichnung {
    laeufe: Vec<Lauf>,
    war_spielt: bool,
    letzte_pos: f64,
}

fn runden(x: f64) -> f64 {
    (x * 1e6).round() / 1e6
}

impl Aufzeichnung {
    /// Ziele, die gerade von Hand geführt werden (gehalten oder im Schreiben).
    pub fn gehalten(&self) -> Vec<(String, AutomationsZiel)> {
        self.laeufe.iter().map(|l| (l.kanal.clone(), l.ziel.clone())).collect()
    }

    pub fn ist_gehalten(&self, kanal: &str, ziel: &AutomationsZiel) -> bool {
        self.laeufe.iter().any(|l| l.kanal == kanal && &l.ziel == ziel)
    }

    /// Wird gerade geschrieben? Dann hält der Verlauf den Rückgängig-Schritt offen.
    pub fn schreibt(&self) -> bool {
        self.laeufe.iter().any(|l| l.durchgang.is_some())
    }

    fn lauf(&mut self, p: &Projekt, k: &str, z: &AutomationsZiel, start: Option<f64>) -> Option<&mut Lauf> {
        if let Some(i) = self.laeufe.iter().position(|l| l.kanal == k && &l.ziel == z) {
            return Some(&mut self.laeufe[i]);
        }
        let kan = kanal(p, k)?;
        let w = start.or_else(|| modellwert(kan, z)).unwrap_or(0.0);
        self.laeufe.push(Lauf { kanal: k.to_string(), ziel: z.clone(), halt: Halt::Keiner, gesehen: false, wert: w, start_wert: w, eingerastet: false, durchgang: None });
        self.laeufe.last_mut()
    }

    /// Ein Bild. `position` = gehörte Abspielposition in Schlägen.
    pub fn schritt(&mut self, p: &mut Projekt, spielt: bool, position: f64, ereignisse: Vec<ReglerEreignis>, jetzt: Instant) {
        // Stop oder Sprung zurück (Cycle): offene Durchgänge enden an ihrer letzten Stelle
        let gestoppt = !spielt && self.war_spielt;
        let sprung = spielt && self.war_spielt && position < self.letzte_pos - 1e-9;
        if gestoppt || sprung {
            for l in self.laeufe.iter_mut() {
                schliessen(p, l);
            }
        }
        if gestoppt {
            for l in self.laeufe.iter_mut() {
                l.eingerastet = false;
            }
            // Write: nach dem Durchgang weiter mit Touch (Logic)
            for id in kanal_ids(p) {
                if let Some(k) = kanal_mut(p, &id)
                    && k.automation.modus == AutomationsModus::Write
                {
                    k.automation.modus = NACH_WRITE;
                }
            }
        }

        // Meldungen der Regler
        for l in self.laeufe.iter_mut() {
            l.gesehen = false;
        }
        for e in ereignisse {
            match e {
                ReglerEreignis::Gehalten { kanal, ziel } => {
                    if let Some(l) = self.lauf(p, &kanal, &ziel, None) {
                        l.halt = Halt::Bild;
                        l.gesehen = true;
                    }
                }
                ReglerEreignis::Geste { kanal, ziel, an } => {
                    if an {
                        if let Some(l) = self.lauf(p, &kanal, &ziel, None) {
                            l.halt = Halt::Geste;
                        }
                    } else if let Some(l) = self.laeufe.iter_mut().find(|l| l.kanal == kanal && l.ziel == ziel)
                        && l.halt == Halt::Geste
                    {
                        l.halt = Halt::Keiner;
                    }
                }
                ReglerEreignis::Wert { kanal, ziel, wert, vorher } => {
                    if let Some(l) = self.lauf(p, &kanal, &ziel, vorher) {
                        l.wert = wert.clamp(0.0, 1.0);
                        if matches!(l.halt, Halt::Keiner | Halt::Frist(_)) {
                            l.halt = Halt::Frist(jetzt + FRIST);
                        }
                    }
                }
            }
        }
        for l in self.laeufe.iter_mut() {
            match l.halt {
                Halt::Bild if !l.gesehen => l.halt = Halt::Keiner,
                Halt::Frist(t) if jetzt >= t => l.halt = Halt::Keiner,
                _ => {}
            }
        }

        // Write: jede Kurve des Kanals wird geführt, auch ohne Berührung
        if spielt {
            for id in kanal_ids(p) {
                let Some(k) = kanal(p, &id) else { continue };
                if k.automation.modus != AutomationsModus::Write {
                    continue;
                }
                let ziele: Vec<(AutomationsZiel, f64)> =
                    k.automation.kurven.iter().filter_map(|c| c.wert_bei(position).map(|w| (c.ziel.clone(), w))).filter(|(z, _)| !self.ist_gehalten(&id, z)).collect();
                for (z, w) in ziele {
                    // der feste Wert übernimmt den Stand der Kurve: so klingt es weiter wie eben
                    if let Some(k) = kanal_mut(p, &id) {
                        modellwert_setzen(k, &z, w);
                    }
                    if let Some(l) = self.lauf(p, &id, &z, Some(w)) {
                        l.wert = w;
                        l.eingerastet = true;
                    }
                }
            }
        }

        // schreiben
        for l in self.laeufe.iter_mut() {
            let modus = kanal(p, &l.kanal).map(|k| k.automation.modus).unwrap_or_default();
            let rastet = match modus {
                AutomationsModus::Latch | AutomationsModus::Write => true,
                AutomationsModus::Touch => SCHALTER_TOUCH_WIE_LATCH && l.ziel.skala() == Skala::Schalter,
                _ => false,
            };
            let aktiv = l.halt != Halt::Keiner || (rastet && l.eingerastet);
            if spielt && modus.schreibt() && aktiv {
                if l.durchgang.is_none() {
                    beginnen(p, l, position);
                    l.eingerastet = rastet;
                } else {
                    fortsetzen(p, l, position);
                }
            } else {
                // losgelassen: der letzte Wert gehört noch dazu (kommt oft im selben Bild)
                if spielt && modus.schreibt() {
                    fortsetzen(p, l, position);
                }
                schliessen(p, l);
                l.eingerastet = false;
            }
        }
        self.laeufe.retain(|l| l.halt != Halt::Keiner || l.durchgang.is_some());
        self.war_spielt = spielt;
        self.letzte_pos = position;
    }
}

fn kanal_ids(p: &Projekt) -> Vec<String> {
    p.spuren.iter().map(|s| s.id.clone()).chain(p.busse.iter().map(|b| b.id.clone())).chain(std::iter::once(super::MASTER.to_string())).collect()
}

fn beginnen(p: &mut Projekt, l: &mut Lauf, pos: f64) {
    let Some(k) = kanal_mut(p, &l.kanal) else { return };
    let pos = runden(pos.max(0.0));
    // fehlt die Kurve, entsteht sie hier (und damit die Unterspur)
    let kurve = k.automation.kurve_oder_neu(&l.ziel);
    let vorher = kurve.punkte.clone();
    let vor_wert = runden(wert_bei(&vorher, pos).unwrap_or(l.start_wert));
    let wert = runden(l.wert);
    // Anker: was vor dieser Stelle klang, bleibt
    let anker = vorher.is_empty() || vor_wert != wert;
    if anker {
        kurve.einfuegen(Punkt::neu(pos, vor_wert));
    }
    if !anker || vor_wert != wert {
        kurve.einfuegen(Punkt::neu(pos, wert));
    }
    l.durchgang = Some(Durchgang { von: pos, bis: pos, vorher, vor_wert });
}

fn fortsetzen(p: &mut Projekt, l: &mut Lauf, pos: f64) {
    let Some(d) = l.durchgang.as_mut() else { return };
    let pos = runden(pos);
    if pos <= d.bis {
        return;
    }
    let Some(kurve) = kanal_mut(p, &l.kanal).and_then(|k| k.automation.kurve_mut(&l.ziel)) else { return };
    kurve.bereich_leeren(d.bis, pos);
    kurve.einfuegen(Punkt::neu(pos, runden(l.wert)));
    d.bis = pos;
}

fn schliessen(p: &mut Projekt, l: &mut Lauf) {
    let Some(d) = l.durchgang.take() else { return };
    let Some(kurve) = kanal_mut(p, &l.kanal).and_then(|k| k.automation.kurve_mut(&l.ziel)) else { return };
    if d.bis <= d.von {
        // nichts geschrieben: Kurve wie vorher (eine neu angelegte Unterspur bleibt leer stehen)
        kurve.punkte = d.vorher;
        return;
    }
    // zurück zu dem, was vorher an dieser Stelle galt
    let alt = runden(wert_bei(&d.vorher, d.bis).unwrap_or(d.vor_wert));
    if alt != runden(l.wert) {
        kurve.einfuegen(Punkt::neu(d.bis, alt));
    }
    let toleranz = if matches!(l.ziel, AutomationsZiel::Parameter { .. }) { AUSDUENNEN_PARAMETER } else { AUSDUENNEN };
    kurve.ausduennen(d.von, d.bis, toleranz);
}

#[cfg(test)]
mod tests {
    use super::*;
    use osynth_modell::{Kurve, SpurArt};

    fn projekt(modus: AutomationsModus) -> (Projekt, String) {
        let mut p = Projekt::neu("T", 120.0);
        let s = p.spur_hinzufuegen("Bass", SpurArt::Audio);
        s.kanal.automation.modus = modus;
        let id = s.id.clone();
        (p, id)
    }

    const L: AutomationsZiel = AutomationsZiel::Lautstaerke;

    fn gehalten(k: &str) -> ReglerEreignis {
        ReglerEreignis::Gehalten { kanal: k.into(), ziel: L }
    }

    fn wert(k: &str, w: f64) -> ReglerEreignis {
        ReglerEreignis::Wert { kanal: k.into(), ziel: L, wert: w, vorher: None }
    }

    fn kurve<'a>(p: &'a Projekt, ziel: &AutomationsZiel) -> &'a Kurve {
        p.spuren[0].kanal.automation.kurve(ziel).expect("Kurve")
    }

    /// 60 Bilder je Sekunde bei 120 BPM: 1/30 Schlag je Bild
    const BILD: f64 = 1.0 / 30.0;

    #[test]
    fn touch_schreibt_solange_gehalten_und_kehrt_zurueck() {
        let (mut p, id) = projekt(AutomationsModus::Touch);
        let alt = Skala::Pegel.normiert(0.0);
        p.spuren[0].kanal.automation.kurve_oder_neu(&L).punkte = vec![Punkt::neu(0.0, alt), Punkt::neu(16.0, alt)];
        let vorher = kurve(&p, &L).clone();
        let mut a = Aufzeichnung::default();
        let t = Instant::now();
        a.schritt(&mut p, true, 3.9, vec![], t);
        assert!(a.gehalten().is_empty());
        // von Schlag 4 bis 6 gehalten und den Fader gleichmäßig heruntergezogen
        let n = (2.0 / BILD) as usize;
        for i in 0..=n {
            let pos = 4.0 + i as f64 * BILD;
            let w = alt - 0.4 * i as f64 / n as f64;
            a.schritt(&mut p, true, pos, vec![gehalten(&id), wert(&id, w)], t);
            assert_eq!(a.gehalten(), vec![(id.clone(), L)]);
            assert!(a.schreibt());
        }
        // losgelassen
        a.schritt(&mut p, true, 6.0 + BILD, vec![], t);
        assert!(a.gehalten().is_empty() && !a.schreibt());
        let k = kurve(&p, &L);
        // ausgedünnt: aus 61 Bildern werden wenige Punkte
        assert!(k.punkte.len() <= 6, "{} Punkte: {:?}", k.punkte.len(), k.punkte);
        // davor und dahinter gilt die alte Kurve, dazwischen die Fahrt
        assert!((k.wert_bei(3.99).unwrap() - vorher.wert_bei(3.99).unwrap()).abs() < 1e-6);
        assert!((k.wert_bei(5.0).unwrap() - (alt - 0.2)).abs() < 0.02, "{:?}", k.wert_bei(5.0));
        assert!((k.wert_bei(5.99).unwrap() - (alt - 0.4)).abs() < 0.02);
        assert!((k.wert_bei(6.1).unwrap() - alt).abs() < 1e-6, "nach dem Loslassen zurück zur alten Kurve");
        assert!((k.wert_bei(12.0).unwrap() - alt).abs() < 1e-6);
    }

    #[test]
    fn touch_ohne_kurve_legt_die_unterspur_an() {
        let (mut p, id) = projekt(AutomationsModus::Touch);
        p.spuren[0].kanal.lautstaerke_db = -6.0;
        let ruhe = Skala::Pegel.normiert(-6.0);
        let mut a = Aufzeichnung::default();
        let t = Instant::now();
        a.schritt(&mut p, true, 1.0, vec![gehalten(&id)], t);
        for i in 1..=30 {
            a.schritt(&mut p, true, 1.0 + i as f64 * BILD, vec![gehalten(&id), wert(&id, 0.9)], t);
        }
        a.schritt(&mut p, true, 2.1, vec![], t);
        let k = kurve(&p, &L);
        // vor dem Anfassen der alte feste Wert, während der Fahrt 0,9, danach zurück
        assert!((k.wert_bei(0.5).unwrap() - ruhe).abs() < 1e-6);
        assert_eq!(k.wert_bei(1.5), Some(0.9));
        assert!((k.wert_bei(3.0).unwrap() - ruhe).abs() < 1e-6);
        assert!(k.punkte.len() <= 5, "{:?}", k.punkte);
    }

    #[test]
    fn latch_haelt_bis_stop() {
        let (mut p, id) = projekt(AutomationsModus::Latch);
        p.spuren[0].kanal.automation.kurve_oder_neu(&L).punkte = vec![Punkt::neu(0.0, 0.2), Punkt::neu(16.0, 0.2)];
        let mut a = Aufzeichnung::default();
        let t = Instant::now();
        a.schritt(&mut p, true, 2.0, vec![gehalten(&id), wert(&id, 0.7)], t);
        a.schritt(&mut p, true, 2.5, vec![gehalten(&id), wert(&id, 0.7)], t);
        // losgelassen: Latch schreibt weiter
        for i in 0..20 {
            a.schritt(&mut p, true, 2.5 + (i + 1) as f64 * 0.1, vec![], t);
            assert!(a.schreibt(), "Latch schreibt nach dem Loslassen weiter");
            assert_eq!(a.gehalten().len(), 1);
        }
        // Stop bei 4,5
        a.schritt(&mut p, false, 4.5, vec![], t);
        assert!(!a.schreibt() && a.gehalten().is_empty());
        let k = kurve(&p, &L);
        assert_eq!(k.wert_bei(1.9), Some(0.2));
        assert_eq!(k.wert_bei(3.0), Some(0.7));
        assert_eq!(k.wert_bei(4.4), Some(0.7));
        assert_eq!(k.wert_bei(4.6), Some(0.2), "hinter dem Stop die alte Kurve");
        assert!(k.punkte.len() <= 6, "{:?}", k.punkte);
    }

    #[test]
    fn write_ueberschreibt_ab_start_und_wechselt_auf_touch() {
        let (mut p, id) = projekt(AutomationsModus::Write);
        p.spuren[0].kanal.automation.kurve_oder_neu(&L).punkte = vec![Punkt::neu(0.0, 0.2), Punkt::neu(2.0, 0.8), Punkt::neu(3.0, 0.1), Punkt::neu(8.0, 0.5)];
        p.spuren[0].kanal.automation.kurve_oder_neu(&AutomationsZiel::Pan).punkte = vec![Punkt::neu(0.0, 0.5), Punkt::neu(4.0, 1.0)];
        let mut a = Aufzeichnung::default();
        let t = Instant::now();
        // Start bei Schlag 1 (Kurve dort 0,5), nichts angefasst
        for i in 0..=30 {
            a.schritt(&mut p, true, 1.0 + i as f64 * 0.1, vec![], t);
        }
        assert_eq!(a.gehalten().len(), 2, "Write führt alle Kurven des Kanals");
        // ab Schlag 4 den Fader auf 0,9
        for i in 0..=10 {
            a.schritt(&mut p, true, 4.0 + i as f64 * 0.1, vec![gehalten(&id), wert(&id, 0.9)], t);
        }
        a.schritt(&mut p, false, 5.0, vec![], t);
        let k = kurve(&p, &L);
        assert!((k.wert_bei(0.5).unwrap() - 0.35).abs() < 1e-9, "vor dem Start unverändert");
        assert_eq!(k.wert_bei(2.0), Some(0.5), "ab Start gilt der Wert vom Start, die alten Punkte sind weg");
        assert_eq!(k.wert_bei(3.9), Some(0.5));
        assert_eq!(k.wert_bei(4.5), Some(0.9));
        assert!((k.wert_bei(6.0).unwrap() - 0.34).abs() < 1e-9, "hinter dem Stop die alte Kurve");
        // der feste Fader steht auf dem zuletzt geschriebenen Wert der Kurve vom Start
        let pan = kurve(&p, &AutomationsZiel::Pan);
        assert_eq!(pan.wert_bei(3.0), Some(0.625), "Pan gehalten auf dem Wert vom Start");
        assert_eq!(p.spuren[0].kanal.automation.modus, NACH_WRITE);
        assert!(a.gehalten().is_empty());
    }

    #[test]
    fn read_haelt_nur_und_schreibt_nichts() {
        let (mut p, id) = projekt(AutomationsModus::Read);
        p.spuren[0].kanal.automation.kurve_oder_neu(&L).punkte = vec![Punkt::neu(0.0, 0.2)];
        let vorher = p.clone();
        let mut a = Aufzeichnung::default();
        let t = Instant::now();
        a.schritt(&mut p, true, 1.0, vec![gehalten(&id), wert(&id, 0.9)], t);
        assert_eq!(a.gehalten(), vec![(id.clone(), L)]);
        assert!(!a.schreibt());
        a.schritt(&mut p, true, 1.1, vec![], t);
        assert!(a.gehalten().is_empty());
        assert_eq!(p, vorher, "Read schreibt keine Punkte");
        // im Stillstand schreibt auch Touch nichts
        p.spuren[0].kanal.automation.modus = AutomationsModus::Touch;
        let vorher = p.clone();
        a.schritt(&mut p, false, 1.0, vec![gehalten(&id), wert(&id, 0.9)], t);
        assert_eq!(a.gehalten().len(), 1);
        a.schritt(&mut p, false, 1.0, vec![], t);
        assert_eq!(p, vorher);
    }

    #[test]
    fn wert_ohne_halten_gilt_kurz_und_gesten_bis_zum_ende() {
        let (mut p, id) = projekt(AutomationsModus::Touch);
        let z = AutomationsZiel::Parameter { plugin: "plugin-x".into(), param: 3 };
        let mut a = Aufzeichnung::default();
        let t = Instant::now();
        // Plugin ohne Gesten: ein Wert hält 400 ms
        a.schritt(&mut p, true, 1.0, vec![ReglerEreignis::Wert { kanal: id.clone(), ziel: z.clone(), wert: 0.4, vorher: Some(0.1) }], t);
        assert!(a.schreibt());
        a.schritt(&mut p, true, 1.2, vec![], t + Duration::from_millis(200));
        assert!(a.schreibt(), "innerhalb der Frist");
        a.schritt(&mut p, true, 1.6, vec![], t + Duration::from_millis(500));
        assert!(!a.schreibt(), "Frist abgelaufen");
        let k = kurve(&p, &z);
        assert_eq!(k.wert_bei(0.5), Some(0.1), "davor der Wert vor der Bewegung");
        assert_eq!(k.wert_bei(1.1), Some(0.4));
        assert_eq!(k.wert_bei(2.0), Some(0.1));
        // Geste aus dem Plugin-Fenster: gehalten bis zum Ende, auch ohne neue Werte
        let g = |an| ReglerEreignis::Geste { kanal: id.clone(), ziel: z.clone(), an };
        a.schritt(&mut p, true, 4.0, vec![g(true), ReglerEreignis::Wert { kanal: id.clone(), ziel: z.clone(), wert: 0.8, vorher: None }], t);
        a.schritt(&mut p, true, 6.0, vec![], t + Duration::from_secs(5));
        assert!(a.schreibt(), "Geste läuft noch");
        a.schritt(&mut p, true, 6.5, vec![g(false)], t + Duration::from_secs(6));
        assert!(!a.schreibt());
        assert_eq!(kurve(&p, &z).wert_bei(5.0), Some(0.8));
        assert_eq!(kurve(&p, &z).wert_bei(7.0), Some(0.1));
    }

    #[test]
    fn schalter_und_cycle() {
        // Stumm in Touch: bleibt bis Stop geschrieben
        let (mut p, id) = projekt(AutomationsModus::Touch);
        let z = AutomationsZiel::Stumm;
        let mut a = Aufzeichnung::default();
        let t = Instant::now();
        a.schritt(&mut p, true, 1.0, vec![ReglerEreignis::Wert { kanal: id.clone(), ziel: z.clone(), wert: 1.0, vorher: Some(0.0) }], t);
        a.schritt(&mut p, true, 3.0, vec![], t + Duration::from_secs(1));
        assert!(a.schreibt(), "Schalter rastet in Touch ein");
        a.schritt(&mut p, false, 3.0, vec![], t + Duration::from_secs(1));
        let k = kurve(&p, &z);
        assert_eq!((k.wert_bei(0.9), k.wert_bei(2.0), k.wert_bei(3.5)), (Some(0.0), Some(1.0), Some(0.0)));
        // Latch im Cycle 4…8: der Sprung zurück beendet den Durchgang und beginnt einen neuen
        let (mut p, id) = projekt(AutomationsModus::Latch);
        let mut a = Aufzeichnung::default();
        a.schritt(&mut p, true, 6.0, vec![gehalten(&id), wert(&id, 0.6)], t);
        for pos in [6.5, 7.0, 7.5, 7.9, 4.1, 4.5, 5.0] {
            a.schritt(&mut p, true, pos, vec![], t);
            assert!(a.schreibt());
        }
        a.schritt(&mut p, false, 5.0, vec![], t);
        let k = kurve(&p, &L);
        assert_eq!(k.wert_bei(7.0), Some(0.6));
        assert_eq!(k.wert_bei(4.5), Some(0.6), "zweiter Durchgang ab dem Cycle-Anfang");
        assert!(k.punkte.windows(2).all(|w| w[0].schlag <= w[1].schlag), "sortiert: {:?}", k.punkte);
    }
}
