//! WAV-Export wie Logics „Bounce“: Projektmenü oder Strg+B → Dialog mit Bereich,
//! Bittiefe, Abtastrate, Ziel → Fortschritt. Gerechnet wird mit `Engine::exportieren`
//! in einem Hintergrund-Thread.
use crate::malen;
use crate::theme;
use eframe::egui::{self, Align2, CornerRadius, Id, Rect, Sense, pos2, vec2};
use osynth_engine::{Engine, Export, ExportStand, SampleQuelle};
use osynth_modell::Projekt;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bereich {
    Projekt,
    Cycle,
}

pub struct ExportDialog {
    pub offen: bool,
    bereich: Bereich,
    bits: u16,
    abtastrate: u32,
    ausklang_s: f64,
    ziel: Option<PathBuf>,
    stand: Option<Arc<Mutex<ExportStand>>>,
    datei_rx: Option<Receiver<Option<PathBuf>>>,
    /// Nutzer hat „Exportieren“ geklickt, während noch frische Plugin-Zustände geholt werden (W2)
    start_wartet: bool,
}

impl Default for ExportDialog {
    fn default() -> Self {
        ExportDialog { offen: false, bereich: Bereich::Projekt, bits: 24, abtastrate: 48000, ausklang_s: 2.0, ziel: None, stand: None, datei_rx: None, start_wartet: false }
    }
}

/// Dateiname ohne Zeichen, die im Dateisystem stören.
pub fn dateiname(titel: &str) -> String {
    let s: String = titel.chars().map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_') { c } else { '_' }).collect();
    let s = s.trim().to_string();
    if s.is_empty() { "Export".into() } else { s }
}

/// Bereich in Schlägen für die Engine.
pub fn bereich_schlaege(b: Bereich, p: &Projekt) -> Option<(f64, f64)> {
    match b {
        Bereich::Projekt => None,
        Bereich::Cycle => Some((p.loop_bereich.start, p.loop_bereich.ende)),
    }
}

/// zt-o-06 (OSY-22, Steven 1.12.): Wert für die Hinweiszeile des Dialogs, wenn Varispeed die
/// Datei verändert („+6 %“, in der Anzeige „Verstimmung“ „−1 HT“ wie im Feld der Kopfzeile).
/// `None`, wenn Varispeed aus ist oder auf 0 % steht: Dann steht im Dialog nichts.
pub fn varispeed_hinweis(p: &Projekt) -> Option<String> {
    p.varispeed.wirksam().then(|| crate::zeitfeld::varispeed_kurz(&p.varispeed))
}

/// Was hinter dem Wert in der Hinweiszeile steht.
const VARISPEED_NACHSATZ: &str = "wird mitgerechnet";

impl ExportDialog {
    pub fn oeffnen(&mut self, projekt: &Projekt, ordner: &std::path::Path) {
        self.offen = true;
        self.stand = None;
        self.start_wartet = false;
        if self.ziel.is_none() {
            self.ziel = Some(ordner.join("Bounces").join(format!("{}.wav", dateiname(&projekt.titel))));
        }
        self.bereich = if projekt.loop_bereich.an { Bereich::Cycle } else { Bereich::Projekt };
    }

    pub fn ziel(&self) -> Option<&PathBuf> {
        self.ziel.as_ref()
    }

    pub fn laeuft(&self) -> bool {
        self.start_wartet || self.stand.as_ref().is_some_and(|s| matches!(*s.lock().unwrap(), ExportStand::Laeuft(_)))
    }

    pub fn zeichnen(&mut self, ctx: &egui::Context, projekt: &Projekt, zustaende_bereit: bool, samples: impl FnOnce() -> Box<dyn SampleQuelle>) {
        if !self.offen {
            self.start_wartet = false;
            return;
        }
        let mut samples = Some(samples);
        if self.start_wartet && zustaende_bereit {
            self.start_wartet = false;
            if let Some(ziel) = self.ziel.clone() {
                self.starten(projekt, (samples.take().unwrap())(), ziel, ctx.clone());
            }
        }
        if let Some(rx) = &self.datei_rx
            && let Ok(r) = rx.try_recv()
        {
            if let Some(mut p) = r {
                if p.extension().is_none() {
                    p.set_extension("wav");
                }
                self.ziel = Some(p);
            }
            self.datei_rx = None;
        }
        let modal = egui::Modal::new(Id::unique("export-dialog")).frame(malen::menue_rahmen().inner_margin(egui::Margin::same(18))).backdrop_color(egui::Color32::from_black_alpha(110));
        let antwort = modal.show(ctx, |ui| {
            ui.set_width(440.0);
            ui.spacing_mut().item_spacing = vec2(8.0, 10.0);
            ui.label(egui::RichText::new("Als WAV exportieren").font(theme::schrift_semibold(15.0)).color(theme::T_HI));
            let gesperrt = self.laeuft();
            let zeile = |ui: &mut egui::Ui, name: &str, inhalt: &mut dyn FnMut(&mut egui::Ui)| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(110.0, 26.0), Sense::hover());
                    ui.painter().text(pos2(r.min.x, r.center().y), Align2::LEFT_CENTER, name, theme::schrift(13.0), theme::T_2);
                    inhalt(ui);
                });
            };
            let auswahl = |ui: &mut egui::Ui, id: &str, optionen: &[String], gewaehlt: usize| -> Option<usize> {
                let segs: Vec<malen::Segment> = optionen.iter().enumerate().map(|(i, o)| malen::Segment::text(o.clone()).an(i == gewaehlt)).collect();
                let (r, _) = ui.allocate_exact_size(vec2(malen::grp_breite(ui.painter(), malen::GrpArt::Klein, &segs), 26.0), Sense::hover());
                let (rs, _) = malen::grp(ui, Id::unique(("export", id)), pos2(r.min.x, r.center().y), malen::GrpArt::Klein, &segs);
                if gesperrt {
                    return None;
                }
                rs.iter().position(|x| x.clicked())
            };
            let zk = projekt.zeitkarte();
            let cycle_text = format!(
                "Cycle (Takt {}–{})",
                crate::raster::takte_bis(projekt.loop_bereich.start, &zk).floor() as i64 + 1,
                crate::raster::takte_bis(projekt.loop_bereich.ende, &zk).ceil() as i64 + 1
            );
            zeile(ui, "Bereich", &mut |ui| {
                let g = if self.bereich == Bereich::Projekt { 0 } else { 1 };
                if let Some(i) = auswahl(ui, "bereich", &["Ganzes Projekt".into(), cycle_text.clone()], g) {
                    self.bereich = if i == 0 { Bereich::Projekt } else { Bereich::Cycle };
                }
            });
            zeile(ui, "Bittiefe", &mut |ui| {
                let opt = [16u16, 24, 32];
                let g = opt.iter().position(|&b| b == self.bits).unwrap_or(1);
                if let Some(i) = auswahl(ui, "bits", &["16 Bit".into(), "24 Bit".into(), "32 Bit Float".into()], g) {
                    self.bits = opt[i];
                }
            });
            zeile(ui, "Abtastrate", &mut |ui| {
                let opt = [44100u32, 48000, 96000];
                let g = opt.iter().position(|&b| b == self.abtastrate).unwrap_or(1);
                if let Some(i) = auswahl(ui, "rate", &["44,1 kHz".into(), "48 kHz".into(), "96 kHz".into()], g) {
                    self.abtastrate = opt[i];
                }
            });
            zeile(ui, "Ausklang", &mut |ui| {
                let opt = [0.0, 2.0, 5.0];
                let g = opt.iter().position(|&b| b == self.ausklang_s).unwrap_or(1);
                if let Some(i) = auswahl(ui, "ausklang", &["aus".into(), "2 s".into(), "5 s".into()], g) {
                    self.ausklang_s = opt[i];
                }
            });
            let ziel_text = self.ziel.as_ref().map(|z| z.display().to_string()).unwrap_or_default();
            zeile(ui, "Ziel", &mut |ui| {
                let (r, _) = ui.allocate_exact_size(vec2(230.0, 26.0), Sense::hover());
                ui.painter().rect_filled(r, CornerRadius::same(4), theme::WELL);
                let name = self.ziel.as_ref().and_then(|z| z.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                malen::text_in(ui.painter(), r.shrink2(vec2(8.0, 0.0)), &name, theme::schrift(12.5), theme::T);
                ui.interact(r, Id::unique("export-ziel"), Sense::hover()).on_hover_text(&ziel_text);
                if malen::knopf(ui, "Ändern …", false).clicked() && !gesperrt && self.datei_rx.is_none() {
                    let (tx, rx) = channel();
                    let start = self.ziel.clone();
                    std::thread::spawn(move || {
                        let mut d = rfd::FileDialog::new().set_title("WAV exportieren").add_filter("WAV", &["wav"]);
                        if let Some(s) = &start {
                            if let Some(dir) = s.parent().filter(|d| d.exists()) {
                                d = d.set_directory(dir);
                            }
                            if let Some(n) = s.file_name() {
                                d = d.set_file_name(n.to_string_lossy());
                            }
                        }
                        let _ = tx.send(d.save_file());
                    });
                    self.datei_rx = Some(rx);
                }
            });
            // zt-o-06: Varispeed steckt in der Datei, der Dialog sagt es (kein Schalter)
            if let Some(wert) = varispeed_hinweis(projekt) {
                zeile(ui, "Varispeed", &mut |ui| {
                    let mut job = egui::text::LayoutJob::default();
                    let format = |farbe| egui::TextFormat { font_id: theme::schrift(13.0), color: farbe, ..Default::default() };
                    job.append(&wert, 0.0, format(theme::T));
                    job.append(VARISPEED_NACHSATZ, 6.0, format(theme::T_2));
                    let galley = ui.painter().layout_job(job);
                    let (r, resp) = ui.allocate_exact_size(vec2(galley.size().x, 26.0), Sense::hover());
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("Varispeed {wert} {VARISPEED_NACHSATZ}")));
                    ui.painter().galley(pos2(r.min.x, r.center().y - galley.size().y / 2.0), galley, theme::T);
                    resp.on_hover_text(format!("Modus: {}. Ändern im Varispeed-Feld der Kopfzeile.", projekt.varispeed.modus.text()));
                });
            }
            // Fortschritt / Ergebnis
            let stand = self.stand.as_ref().map(|s| s.lock().unwrap().clone());
            match &stand {
                Some(ExportStand::Laeuft(f)) => {
                    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::hover());
                    ui.painter().rect_filled(r, CornerRadius::same(3), theme::WELL);
                    ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(r.width() * f.clamp(0.0, 1.0), 6.0)), CornerRadius::same(3), theme::AMBER);
                    ui.label(egui::RichText::new(format!("Exportiere … {} %", (f * 100.0).round() as i32)).font(theme::schrift(12.0)).color(theme::T_2));
                    ctx.request_repaint_after(std::time::Duration::from_millis(50));
                }
                Some(ExportStand::Fertig { datei, spitze_db }) => {
                    ui.label(egui::RichText::new(format!("Fertig: {} (Spitze {})", datei.display(), theme::db(*spitze_db as f64))).font(theme::schrift(12.0)).color(theme::GREEN));
                }
                Some(ExportStand::Fehler(e)) => {
                    ui.label(egui::RichText::new(format!("Export fehlgeschlagen: {e}")).font(theme::schrift(12.0)).color(theme::RED));
                }
                None => {}
            }
            ui.add_space(4.0);
            let mut schliessen = false;
            ui.horizontal(|ui| {
                let breite = ui.available_width();
                ui.add_space(breite - 200.0);
                if malen::knopf(ui, if matches!(stand, Some(ExportStand::Fertig { .. })) { "Schließen" } else { "Abbrechen" }, false).clicked() && !gesperrt {
                    schliessen = true;
                }
                if malen::knopf(ui, "Exportieren", true).clicked() && !gesperrt && let Some(ziel) = self.ziel.clone() {
                    if zustaende_bereit {
                        self.starten(projekt, (samples.take().unwrap())(), ziel, ctx.clone());
                    } else {
                        self.start_wartet = true;
                        ctx.request_repaint_after(std::time::Duration::from_millis(20));
                    }
                }
            });
            schliessen
        });
        if antwort.inner || (antwort.should_close() && !self.laeuft()) {
            self.offen = false;
        }
    }

    fn starten(&mut self, projekt: &Projekt, samples: Box<dyn SampleQuelle>, ziel: PathBuf, ctx: egui::Context) {
        let stand = Arc::new(Mutex::new(ExportStand::Laeuft(0.0)));
        self.stand = Some(stand.clone());
        let export = Export { ziel: ziel.clone(), bereich: bereich_schlaege(self.bereich, projekt), abtastrate: self.abtastrate, bits: self.bits, ausklang_s: self.ausklang_s };
        let projekt = projekt.clone();
        std::thread::Builder::new()
            .name("osynth-export".into())
            .spawn(move || {
                if let Some(d) = ziel.parent() {
                    let _ = std::fs::create_dir_all(d);
                }
                let s2 = stand.clone();
                let c2 = ctx.clone();
                let mut fortschritt = move |f: f32| {
                    *s2.lock().unwrap() = ExportStand::Laeuft(f);
                    c2.request_repaint();
                };
                let r = Engine::exportieren(&projekt, samples.as_ref(), &export, &mut fortschritt);
                *stand.lock().unwrap() = match r {
                    Ok(datei) => ExportStand::Fertig { spitze_db: spitze(&datei).unwrap_or(f32::NEG_INFINITY), datei },
                    Err(e) => ExportStand::Fehler(e),
                };
                ctx.request_repaint();
            })
            .ok();
    }
}

/// Spitzenpegel einer fertigen WAV-Datei in dBFS (für die Meldung).
fn spitze(datei: &std::path::Path) -> Option<f32> {
    let u = crate::wellenform::berechnen(datei).ok()?;
    let s = u.stufen.last()?;
    let m = s.min.iter().map(|v| v.abs()).chain(s.max.iter().map(|v| v.abs())).fold(0.0f32, f32::max);
    Some(if m > 0.0 { 20.0 * m.log10() } else { f32::NEG_INFINITY })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn namen_und_bereich() {
        assert_eq!(dateiname("Nachtfahrt v2/Mix"), "Nachtfahrt v2_Mix");
        assert_eq!(dateiname("  "), "Export");
        let mut p = Projekt::neu("T", 120.0);
        p.loop_bereich = osynth_modell::LoopBereich { an: true, start: 64.0, ende: 96.0 };
        assert_eq!(bereich_schlaege(Bereich::Cycle, &p), Some((64.0, 96.0)));
        assert_eq!(bereich_schlaege(Bereich::Projekt, &p), None);
    }

    #[test]
    fn varispeed_zeile() {
        use osynth_modell::{Varispeed, VarispeedAnzeige, VarispeedModus};
        let mut p = Projekt::neu("T", 120.0);
        assert_eq!(varispeed_hinweis(&p), None);
        p.varispeed = Varispeed { an: true, modus: VarispeedModus::NurGeschwindigkeit, prozent: 6.0, anzeige: VarispeedAnzeige::Prozent };
        assert_eq!(varispeed_hinweis(&p).as_deref(), Some("+6 %"));
        p.varispeed.an = false;
        assert_eq!(varispeed_hinweis(&p), None);
        p.varispeed = Varispeed { an: true, modus: VarispeedModus::Band, prozent: 0.0, anzeige: VarispeedAnzeige::Verstimmung };
        assert_eq!(varispeed_hinweis(&p), None, "0 % verändert nichts");
        p.varispeed.halbtoene_setzen(-2.0);
        assert_eq!(varispeed_hinweis(&p).as_deref(), Some("−2 HT"));
    }
}
