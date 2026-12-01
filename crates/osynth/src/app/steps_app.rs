//! Step-Sequencer in der App (OSY-26): was die Sitzung braucht (Samples importieren), die
//! Aktionen der Liste „Steps“ und das Ablegen von Dateien von außen auf den Editor.
//! Eigenes Modul, damit `app.rs` nur die Aufrufe enthält.
use super::App;
use crate::steps::{self, StepsAktion};
use eframe::egui::Pos2;
use std::path::{Path, PathBuf};

fn stamm(datei: &str) -> String {
    Path::new(datei).file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| datei.to_string())
}

impl App {
    /// Step-Sequencer im Reiter „Editor“ (für Tests und Bilder).
    pub fn steps(&self) -> &steps::StepEditor {
        &self.steps
    }

    pub fn steps_mut(&mut self) -> &mut steps::StepEditor {
        &mut self.steps
    }

    /// Clip im Reiter „Editor“ öffnen wie nach einem Doppelklick (für Tests und Bilder).
    pub fn editor_oeffnen(&mut self, clip_id: &str) {
        self.aktion(crate::aktion::Aktion::EditorOeffnen(clip_id.to_string()), &eframe::egui::Context::default());
    }

    pub(super) fn steps_aktion(&mut self, a: StepsAktion) {
        match a {
            StepsAktion::Sample { clip, sample, zeile } => {
                let name = stamm(&sample.datei);
                self.steps_klang(&clip, zeile.as_deref(), &name, sample);
            }
            StepsAktion::Datei { clip, pfad, zeile } => {
                // erst prüfen, dann importieren: sonst läge ein Sample ohne Zweck im Projekt
                if let Err(e) = steps::kit_moeglich(&self.sitzung.projekt, &clip) {
                    return self.melden(e, true);
                }
                let info = match self.sitzung.sample_importieren(&pfad) {
                    Ok(i) => i,
                    Err(e) => return self.melden(format!("Import: {e}"), true),
                };
                let name = pfad.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| stamm(&info.sample.datei));
                self.steps_klang(&clip, zeile.as_deref(), &name, info.sample);
            }
            StepsAktion::MusterNeu => {
                let p = &mut self.sitzung.projekt;
                let name = p.muster_name_frei(steps::MUSTER_NAME);
                let id = p.muster_anlegen(&name);
                self.leiste.steps.gewaehlt = Some(id);
            }
            StepsAktion::MusterUmbenennen(id, name) => steps::muster_umbenennen(&mut self.sitzung.projekt, &id, &name),
            StepsAktion::MusterDuplizieren(id) => {
                if let Some(neu) = steps::muster_duplizieren(&mut self.sitzung.projekt, &id) {
                    self.leiste.steps.gewaehlt = Some(neu);
                }
            }
            StepsAktion::MusterLoeschen(id) => match steps::muster_loeschen(&mut self.sitzung.projekt, &id) {
                Ok(()) => self.auswahl_bereinigen(),
                // st-o-03: nur ohne Clips (der Menüeintrag ist dann schon gesperrt)
                Err(e) => self.melden(e, true),
            },
        }
    }

    /// Sample des Projekts in den Step-Sequencer: auf der Zeile `zeile` ersetzt es deren Klang
    /// (st-m-07), sonst entsteht eine neue Zeile. Ein Schritt im Verlauf.
    fn steps_klang(&mut self, clip: &str, zeile: Option<&str>, name: &str, sample: osynth_modell::SampleVerweis) {
        let p = &mut self.sitzung.projekt;
        let ergebnis = match zeile {
            Some(z) => steps::klang_ersetzen(p, clip, z, name, sample),
            None => steps::klang_als_zeile(p, clip, name, sample),
        };
        match ergebnis {
            Ok(z) => self.steps.zeile = Some(z),
            Err(e) => self.melden(e, true),
        }
    }

    /// Dateien von außen (Dolphin) auf den Step-Sequencer abgelegt? Auf einer Zeile ersetzt die
    /// erste Datei deren Klang (st-m-07), jede weitere und alles im leeren Bereich wird eine
    /// neue Zeile.
    pub(super) fn steps_ablegen(&mut self, pfade: &[PathBuf], pos: Pos2) -> bool {
        let Some((clip, mut zeile)) = self.steps.ablage_bei(pos) else { return false };
        for pfad in pfade {
            self.steps_aktion(StepsAktion::Datei { clip: clip.clone(), pfad: pfad.clone(), zeile: zeile.take() });
        }
        true
    }
}
