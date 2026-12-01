//! Drummer und Werks-Kits in der App (OSY-27): was die Sitzung braucht (die Klänge der
//! Werks-Kits kommen als Samples ins Projekt). Eigenes Modul, damit `app.rs` nur die Aufrufe
//! enthält.
use super::App;
use crate::aktion::Aktion;
use crate::drummer::{self, DrummerAktion};
use crate::steps;
use crate::werkskit::{self, KitAktion, KitModus};
use osynth_modell::ClipInhalt;
use osynth_modell::drummer::Stil;

impl App {
    /// Drummer-Editor im Reiter „Editor“ (für Tests und Bilder).
    pub fn drummer(&self) -> &drummer::DrummerEditor {
        &self.drummer
    }

    pub fn drummer_mut(&mut self) -> &mut drummer::DrummerEditor {
        &mut self.drummer
    }

    /// Das Drum-Kit einer Spur für den Drummer herrichten: Ohne Kit (oder mit leerem) bekommt
    /// sie das Werks-Kit des Stils; hat sie eigene Klänge, kommen nur die Töne dazu, auf denen
    /// noch nichts liegt ([`drummer::KIT_ERGAENZEN`]). Spuren mit Plugin-Instrument bleiben,
    /// wie sie sind: Dort schreibt der Drummer Noten.
    fn kit_fuer_drummer(&mut self, spur: usize, stil: Stil) -> Result<(), String> {
        let Some(s) = self.sitzung.projekt.spuren.get(spur) else { return Ok(()) };
        if s.plugin_instrument() {
            return Ok(());
        }
        let id = s.id.clone();
        let leer = s.drumkit.as_ref().is_none_or(|k| k.klaenge.is_empty());
        if leer {
            self.sitzung.werkskit_laden(&id, stil.kit(), KitModus::Ersetzen)?;
        } else if drummer::KIT_ERGAENZEN {
            self.sitzung.werkskit_laden(&id, stil.kit(), KitModus::NurFehlende)?;
        }
        Ok(())
    }

    pub(super) fn drummer_aktion(&mut self, a: DrummerAktion) {
        let ergebnis = match a {
            DrummerAktion::Ablegen { stil, spur, schlag } => self.stil_ablegen(stil, spur, schlag),
            DrummerAktion::Einschalten { clip, stil } => self.drummer_einschalten(&clip, stil),
            DrummerAktion::Stil { muster, stil } => drummer::stil_setzen(&mut self.sitzung.projekt, &muster, stil),
            DrummerAktion::Grundmuster { muster, index } => drummer::einstellen(&mut self.sitzung.projekt, &muster, |e| e.grundmuster = Some(index)),
        };
        if let Err(e) = ergebnis {
            self.melden(e, true);
        }
    }

    /// Stil aus der Leiste „Drummer“: Drummer-Clip auf der Spur bzw. auf einer neuen Spur mit
    /// Drum-Kit. Der Clip ist danach gewählt und im Editor offen.
    fn stil_ablegen(&mut self, stil: Stil, spur: Option<usize>, schlag: f64) -> Result<(), String> {
        let p = &mut self.sitzung.projekt;
        if spur.is_some_and(|i| p.spuren.get(i).is_none_or(|s| s.art != osynth_modell::SpurArt::Midi)) {
            return Err("Ein Drummer-Clip passt nur auf eine MIDI-Spur".into());
        }
        let neu = spur.is_none();
        let si = spur.unwrap_or_else(|| steps::drum_spur_anlegen(p));
        let ergebnis = self.kit_fuer_drummer(si, stil).and_then(|_| drummer::clip_anlegen(&mut self.sitzung.projekt, &mut self.auswahl, si, schlag, stil, drummer::neue_saat()));
        match ergebnis {
            Ok(clip) => {
                self.leiste.drummer.gewaehlt = stil;
                self.aktion(Aktion::EditorOeffnen(clip), &eframe::egui::Context::default());
                Ok(())
            }
            Err(e) => {
                // nichts Halbes: die eben angelegte Spur wieder weg
                if neu && self.sitzung.projekt.spuren.len() == si + 1 {
                    self.sitzung.projekt.spuren.pop();
                }
                Err(e)
            }
        }
    }

    /// Schalter „Drummer“ an einem gewöhnlichen Muster-Clip.
    fn drummer_einschalten(&mut self, clip: &str, stil: Stil) -> Result<(), String> {
        let p = &self.sitzung.projekt;
        let Some((si, ci)) = crate::bearbeiten::clip_finden(p, clip) else { return Ok(()) };
        let ClipInhalt::Muster(mc) = &p.spuren[si].clips[ci].inhalt else { return Ok(()) };
        let mid = mc.muster.clone();
        // ruhen Einstellungen im Muster, gilt deren Stil auch für das Kit
        let stil = p.muster(&mid).and_then(|m| m.drummer.as_ref()).map(|d| d.einstellungen.stil).unwrap_or(stil);
        self.kit_fuer_drummer(si, stil)?;
        drummer::einschalten(&mut self.sitzung.projekt, &mid, stil, drummer::neue_saat())
    }

    pub(super) fn kit_aktion(&mut self, a: KitAktion) {
        let ergebnis = match a {
            KitAktion::SpurNeu(art) => {
                let si = steps::drum_spur_anlegen(&mut self.sitzung.projekt);
                let id = self.sitzung.projekt.spuren[si].id.clone();
                self.auswahl.spur = Some(id.clone());
                self.sitzung.werkskit_laden(&id, art, KitModus::Ersetzen).map(|_| ())
            }
            KitAktion::Laden { spur, art } => self.sitzung.werkskit_laden(&spur, art, KitModus::Ersetzen).map(|_| ()),
            KitAktion::Zeile { clip, art, rolle } => steps::kit_moeglich(&self.sitzung.projekt, &clip).and_then(|_| {
                let sample = self.sitzung.werksklang_importieren(art, rolle)?;
                // gibt es den Namen im Kit schon, heißt der neue Klang nach seinem Kit („Kick Hart“)
                let schon = crate::bearbeiten::clip_finden(&self.sitzung.projekt, &clip)
                    .and_then(|(si, _)| self.sitzung.projekt.spuren[si].drumkit.as_ref())
                    .is_some_and(|k| k.klaenge.iter().any(|k| k.name == rolle.name()));
                let name = if schon { format!("{} {}", rolle.name(), werkskit::name(art)) } else { rolle.name().to_string() };
                let z = steps::klang_als_zeile(&mut self.sitzung.projekt, &clip, &name, sample)?;
                self.steps.zeile = Some(z);
                Ok(())
            }),
        };
        if let Err(e) = ergebnis {
            self.melden(e, true);
        }
    }
}
