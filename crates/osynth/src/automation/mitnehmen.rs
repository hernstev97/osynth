//! Automation mit Clips bewegen (Logic: „Automation mit Regionen bewegen“, Einstellung
//! Nie / Immer / Fragen).
//!
//! Gebaut ist die Logic-Vorgabe **Nie**: Clips verschieben lässt die Kurven stehen. „Immer“
//! ist fertig und über [`MITNEHMEN`] einschaltbar (Frage an Steven im Bericht). Dann wandern
//! beim Verschieben eines Clips die Punkte aller Kurven der Spur mit, die unter dem Clip liegen;
//! davor und dahinter bleibt der Verlauf, wie er war. Wechselt der Clip die Spur, wandern nur
//! Lautstärke, Pan und Stumm mit (Sends und Plugins gibt es auf der anderen Spur nicht).
use osynth_modell::automation::wert_bei;
use osynth_modell::{AutomationsZiel, Projekt, Punkt};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mitnehmen {
    Nie,
    Immer,
}

/// Logic-Vorgabe
pub const MITNEHMEN: Mitnehmen = Mitnehmen::Nie;

/// Nach dem Verschieben von Clips aufrufen: `urspruenge` = (Clip-ID, Spur vorher, Position vorher).
pub fn clips_bewegt(p: &mut Projekt, urspruenge: &[(String, usize, f64)]) {
    clips_bewegt_mit(p, urspruenge, MITNEHMEN);
}

pub fn clips_bewegt_mit(p: &mut Projekt, urspruenge: &[(String, usize, f64)], art: Mitnehmen) {
    if art == Mitnehmen::Nie {
        return;
    }
    for (id, spur_von, pos_von) in urspruenge {
        let Some((spur_nach, pos_nach, laenge)) = p.spuren.iter().enumerate().find_map(|(si, s)| s.clips.iter().find(|c| &c.id == id).map(|c| (si, c.position, c.laenge))) else { continue };
        if (spur_nach, pos_nach) != (*spur_von, *pos_von) {
            bereich_bewegen(p, *spur_von, spur_nach, *pos_von, pos_nach, laenge);
        }
    }
}

/// Punkte in `[von, von + laenge]` aller Kurven der Spur `spur_von` um `nach − von` verschieben.
pub fn bereich_bewegen(p: &mut Projekt, spur_von: usize, spur_nach: usize, von: f64, nach: f64, laenge: f64) {
    if spur_von >= p.spuren.len() || spur_nach >= p.spuren.len() || !(laenge > 0.0) {
        return;
    }
    let (a, e, d) = (von, von + laenge, nach - von);
    let ziele: Vec<AutomationsZiel> = p.spuren[spur_von].kanal.automation.kurven.iter().filter(|k| !k.punkte.is_empty()).map(|k| k.ziel.clone()).collect();
    for ziel in ziele {
        let kanalweit = matches!(ziel, AutomationsZiel::Lautstaerke | AutomationsZiel::Pan | AutomationsZiel::Stumm);
        if spur_von != spur_nach && !kanalweit {
            continue;
        }
        // herausnehmen: der Verlauf davor und dahinter bleibt
        let quelle = p.spuren[spur_von].kanal.automation.kurve_mut(&ziel).unwrap();
        let (Some(wa), Some(we)) = (wert_bei(&quelle.punkte, a), wert_bei(&quelle.punkte, e)) else { continue };
        let mut mit: Vec<Punkt> = quelle.punkte.iter().filter(|q| q.schlag >= a && q.schlag <= e).copied().collect();
        if mit.is_empty() {
            continue;
        }
        quelle.punkte.retain(|q| q.schlag < a || q.schlag > e);
        quelle.einfuegen(Punkt::neu(a, wa));
        quelle.einfuegen(Punkt::neu(e, we));
        // einsetzen: was am Ziel lag, weicht; an den Rändern springt die Kurve hinein und heraus
        for q in &mut mit {
            q.schlag += d;
        }
        let ziel_kurve = p.spuren[spur_nach].kanal.automation.kurve_oder_neu(&ziel);
        let (za, ze) = (wert_bei(&ziel_kurve.punkte, a + d), wert_bei(&ziel_kurve.punkte, e + d));
        ziel_kurve.punkte.retain(|q| q.schlag < a + d || q.schlag > e + d);
        if let Some(w) = za {
            ziel_kurve.einfuegen(Punkt::neu(a + d, w));
        }
        ziel_kurve.einfuegen(Punkt::neu(a + d, wa));
        for q in mit {
            if q.schlag > a + d && q.schlag < e + d {
                ziel_kurve.einfuegen(q);
            }
        }
        ziel_kurve.einfuegen(Punkt::neu(e + d, we));
        if let Some(w) = ze {
            ziel_kurve.einfuegen(Punkt::neu(e + d, w));
        }
        // doppelte Punkte (gleiche Stelle, gleicher Wert) entfernen
        ziel_kurve.punkte.dedup_by(|b, a| a.schlag == b.schlag && a.wert == b.wert && a.form == b.form);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use osynth_modell::{ClipInhalt, MidiClip, SpurArt};

    #[test]
    fn punkte_wandern_mit_dem_clip() {
        let mut p = Projekt::neu("T", 120.0);
        let s = p.spur_hinzufuegen("Bass", SpurArt::Midi);
        let id = s.clip_hinzufuegen("A", 4.0, 4.0, ClipInhalt::Midi(MidiClip::default())).id.clone();
        s.kanal.automation.kurve_oder_neu(&AutomationsZiel::Lautstaerke).punkte = vec![Punkt::neu(0.0, 0.5), Punkt::neu(5.0, 0.9), Punkt::neu(7.0, 0.3), Punkt::neu(20.0, 0.5)];
        let vorher = p.clone();
        // Logic-Vorgabe: die Automation bleibt stehen
        p.spuren[0].clips[0].position = 12.0;
        clips_bewegt(&mut p, &[(id.clone(), 0, 4.0)]);
        assert_eq!(p.spuren[0].kanal.automation, vorher.spuren[0].kanal.automation);
        // „Immer“: die Punkte unter dem Clip (Schlag 5 und 7) liegen jetzt bei 13 und 15
        clips_bewegt_mit(&mut p, &[(id, 0, 4.0)], Mitnehmen::Immer);
        let k = &p.spuren[0].kanal.automation.kurven[0];
        assert_eq!(k.wert_bei(13.0), Some(0.9));
        assert_eq!(k.wert_bei(15.0), Some(0.3));
        // an der alten Stelle ist die Beule weg, davor und dahinter stimmt der Verlauf
        let alt = &vorher.spuren[0].kanal.automation.kurven[0];
        assert_eq!(k.wert_bei(2.0), alt.wert_bei(2.0));
        assert!(k.wert_bei(5.0).unwrap() < 0.7);
        assert_eq!(k.wert_bei(20.0), Some(0.5));
        assert!(k.punkte.windows(2).all(|w| w[0].schlag <= w[1].schlag));
    }
}
