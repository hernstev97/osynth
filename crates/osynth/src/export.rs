//! Audio-Export wie Logics „Bounce“ & Stem-Export (OSY-35):
//! Projektmenü oder Strg+B → Dialog mit Quelle (Master / Stems je Spur oder Bus), Bereich,
//! Format (WAV / FLAC / MP3), Qualität, Abtastrate, Normalisieren, Ausklang, Ziel → Fortschritt.
//! Gerechnet wird mit `Engine::exportieren_erweitert` in einem Hintergrund-Thread.
use crate::malen;
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Id, Rect, Sense, pos2, vec2};
use osynth_engine::{Engine, ExportFormat, ExportOptionen, ExportQuelle, ExportStand, Normalisieren, SampleQuelle, StemZiel};
use osynth_modell::Projekt;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bereich {
    Projekt,
    Cycle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatWahl {
    Wav,
    Flac,
    Mp3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuelleWahl {
    Master,
    Spuren,
    Busse,
    Alle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NormWahl {
    Aus,
    Uebersteuerung,
    Spitze,
}

pub struct ExportDialog {
    pub offen: bool,
    quelle: QuelleWahl,
    /// Abgewählte Stem-IDs (Standard: alle der gewählten Gruppe aktiv)
    abgewaehlt: BTreeSet<String>,
    stems_mit_master_fx: bool,
    bereich: Bereich,
    format: FormatWahl,
    bits: u16,
    mp3_kbps: u16,
    abtastrate: u32,
    norm: NormWahl,
    norm_db: f64,
    ausklang_s: f64,
    ziel: Option<PathBuf>,
    stem_ordner: Option<PathBuf>,
    stand: Option<Arc<Mutex<ExportStand>>>,
    datei_rx: Option<Receiver<Option<PathBuf>>>,
    /// Nutzer hat „Exportieren“ geklickt, während noch frische Plugin-Zustände geholt werden (W2)
    start_wartet: bool,
}

impl Default for ExportDialog {
    fn default() -> Self {
        ExportDialog {
            offen: false,
            quelle: QuelleWahl::Master,
            abgewaehlt: BTreeSet::new(),
            stems_mit_master_fx: false,
            bereich: Bereich::Projekt,
            format: FormatWahl::Wav,
            bits: 24,
            mp3_kbps: 320,
            abtastrate: 48000,
            norm: NormWahl::Aus,
            norm_db: -1.0,
            ausklang_s: 2.0,
            ziel: None,
            stem_ordner: None,
            stand: None,
            datei_rx: None,
            start_wartet: false,
        }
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
        let ext = self.export_format().endung();
        if self.ziel.is_none() {
            self.ziel = Some(ordner.join("Bounces").join(format!("{}.{ext}", dateiname(&projekt.titel))));
        }
        if self.stem_ordner.is_none() {
            self.stem_ordner = Some(ordner.join("Bounces").join(format!("{} Stems", dateiname(&projekt.titel))));
        }
        self.bereich = if projekt.loop_bereich.an { Bereich::Cycle } else { Bereich::Projekt };
    }

    /// Für Bilder und Tests: Stand eines Exports vorgeben, ohne zu rechnen (läuft, fertig, Fehler).
    pub fn stand_vorgeben(&mut self, stand: ExportStand) {
        self.stand = Some(Arc::new(Mutex::new(stand)));
    }

    pub fn ziel(&self) -> Option<&PathBuf> {
        if self.quelle == QuelleWahl::Master { self.ziel.as_ref() } else { self.stem_ordner.as_ref() }
    }

    pub fn laeuft(&self) -> bool {
        self.start_wartet || self.stand.as_ref().is_some_and(|s| matches!(*s.lock().unwrap_or_else(|e| e.into_inner()), ExportStand::Laeuft(_)))
    }

    pub fn export_format(&self) -> ExportFormat {
        match self.format {
            FormatWahl::Wav => ExportFormat::Wav { bits: self.bits },
            FormatWahl::Flac => ExportFormat::Flac { bits: if self.bits == 16 { 16 } else { 24 } },
            FormatWahl::Mp3 => ExportFormat::Mp3 { kbps: self.mp3_kbps },
        }
    }

    pub fn normalisieren(&self) -> Normalisieren {
        match self.norm {
            NormWahl::Aus => Normalisieren::Aus,
            NormWahl::Uebersteuerung => Normalisieren::Uebersteuerung { ziel_db: self.norm_db },
            NormWahl::Spitze => Normalisieren::Spitze { ziel_db: self.norm_db },
        }
    }

    fn endung_anpassen(&mut self) {
        let ext = self.export_format().endung();
        if let Some(z) = &mut self.ziel {
            z.set_extension(ext);
        }
    }

    fn gewaehlte_stems(&self, projekt: &Projekt) -> Vec<StemZiel> {
        let mut out = Vec::new();
        if matches!(self.quelle, QuelleWahl::Spuren | QuelleWahl::Alle) {
            for s in &projekt.spuren {
                if !self.abgewaehlt.contains(&s.id) {
                    out.push(StemZiel::Spur(s.id.clone()));
                }
            }
        }
        if matches!(self.quelle, QuelleWahl::Busse | QuelleWahl::Alle) {
            for b in &projekt.busse {
                if !self.abgewaehlt.contains(&b.id) {
                    out.push(StemZiel::Bus(b.id.clone()));
                }
            }
        }
        out
    }

    pub fn zeichnen(&mut self, ctx: &egui::Context, projekt: &Projekt, zustaende_bereit: bool, samples: impl FnOnce() -> Box<dyn SampleQuelle>) {
        if !self.offen {
            self.start_wartet = false;
            return;
        }
        let mut samples = Some(samples);
        if self.start_wartet && zustaende_bereit {
            self.start_wartet = false;
            if let Some(ziel) = self.ziel().cloned()
                && let Some(holen) = samples.take()
            {
                self.starten(projekt, holen(), ziel, ctx.clone());
            }
        }
        if let Some(rx) = &self.datei_rx
            && let Ok(r) = rx.try_recv()
        {
            if let Some(mut p) = r {
                if self.quelle == QuelleWahl::Master {
                    if p.extension().is_none() {
                        p.set_extension(self.export_format().endung());
                    }
                    self.ziel = Some(p);
                } else {
                    self.stem_ordner = Some(p);
                }
            }
            self.datei_rx = None;
        }
        let modal = egui::Modal::new(Id::unique("export-dialog"))
            .frame(malen::dialog_rahmen())
            .backdrop_color(theme::SCHLEIER);
        let antwort = modal.show(ctx, |ui| {
            ui.set_width(536.0);
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            let gesperrt = self.laeuft();
            let mut schliessen = malen::dialog_kopf(ui, "Exportieren", (!gesperrt).then_some("Exportieren schließen"));
            let stand = self.stand.as_ref().map(|s| s.lock().unwrap_or_else(|e| e.into_inner()).clone());
            egui::Frame::NONE.inner_margin(egui::Margin::same(theme::abstand::XL as i8)).show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(theme::abstand::M, theme::abstand::M);
                let zeile = |ui: &mut egui::Ui, name: &str, inhalt: &mut dyn FnMut(&mut egui::Ui)| {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(116.0, theme::H_M), Sense::hover());
                        ui.painter().text(pos2(r.min.x, r.center().y), Align2::LEFT_CENTER, name, theme::schrift(theme::FS_BASIS), theme::t_2());
                        inhalt(ui);
                    });
                };
                let auswahl = |ui: &mut egui::Ui, id: &str, optionen: &[String], gewaehlt: usize| -> Option<usize> {
                    let segs: Vec<malen::Segment> = optionen
                        .iter()
                        .enumerate()
                        .map(|(i, o)| malen::Segment { text: Some(o.clone()), an: i == gewaehlt, aus: gesperrt, ..Default::default() })
                        .collect();
                    let (r, _) = ui.allocate_exact_size(vec2(malen::grp_breite(ui.painter(), malen::GrpArt::Klein, &segs), theme::H_M), Sense::hover());
                    let (rs, _) = malen::grp(ui, Id::unique(("export", id)), pos2(r.min.x, r.center().y), malen::GrpArt::Klein, &segs);
                    if gesperrt {
                        return None;
                    }
                    rs.iter().position(|x| x.clicked())
                };

                // Quelle: Master vs Stems (OSY-35)
                zeile(ui, "Quelle", &mut |ui| {
                    let opt = [QuelleWahl::Master, QuelleWahl::Spuren, QuelleWahl::Busse, QuelleWahl::Alle];
                    let g = opt.iter().position(|&q| q == self.quelle).unwrap_or(0);
                    if let Some(i) = auswahl(ui, "quelle", &["Master".into(), "Spuren".into(), "Busse".into(), "Spuren & Busse".into()], g) {
                        self.quelle = opt[i];
                    }
                });

                // Stem-Auswahl (wenn Stems aktiv)
                if self.quelle != QuelleWahl::Master {
                    let mut eintr: Vec<(String, String, bool)> = Vec::new();
                    if matches!(self.quelle, QuelleWahl::Spuren | QuelleWahl::Alle) {
                        for s in &projekt.spuren {
                            eintr.push((s.id.clone(), s.name.clone(), false));
                        }
                    }
                    if matches!(self.quelle, QuelleWahl::Busse | QuelleWahl::Alle) {
                        for b in &projekt.busse {
                            eintr.push((b.id.clone(), format!("Bus: {}", b.name), true));
                        }
                    }
                    ui.horizontal_top(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(116.0, theme::H_S), Sense::hover());
                        ui.painter().text(pos2(r.min.x, r.center().y), Align2::LEFT_CENTER, "Kanäle", theme::schrift(theme::FS_BASIS), theme::t_2());
                        ui.vertical(|ui| {
                            ui.set_width(380.0);
                            ui.spacing_mut().item_spacing = vec2(theme::abstand::XS, theme::abstand::XS);
                            if eintr.is_empty() {
                                ui.label(egui::RichText::new("Keine Kanäle vorhanden").font(theme::schrift(theme::FS_TEXT)).color(theme::t_3()));
                            } else {
                                let mut zeilen_inhalt = |ui: &mut egui::Ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = vec2(theme::abstand::XS, theme::abstand::XS);
                                        for (id, name, _bus) in &eintr {
                                            let an = !self.abgewaehlt.contains(id);
                                            let tb = malen::textbreite(ui.painter(), name, theme::schrift_medium(theme::FS_NEBEN));
                                            let (r, resp) = ui.allocate_exact_size(vec2((tb + theme::abstand::XL).min(168.0), theme::H_S), if gesperrt { Sense::hover() } else { Sense::click() });
                                            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, !gesperrt, an, format!("Stem {name}")));
                                            let z = theme::Zustand::von(&resp).an(an).aus(gesperrt);
                                            let p = ui.painter();
                                            let ppp = p.pixels_per_point();
                                            let rr = malen::px_rect(r, ppp);
                                            let bg = if an {
                                                theme::knopf_farben(theme::Knopf::Normal, z).0.unwrap_or(theme::ctl_hi())
                                            } else if z.hover && !gesperrt {
                                                theme::ctl()
                                            } else {
                                                theme::well()
                                            };
                                            p.rect_filled(rr, theme::ecke_m(), bg);
                                            malen::rahmen(p, rr, theme::RADIUS_M, if an { theme::fenster_rand() } else { theme::hair() });
                                            widgets::text_gekuerzt(
                                                p,
                                                rr.shrink2(vec2(theme::abstand::S, 0.0)),
                                                Align2::CENTER_CENTER,
                                                name,
                                                theme::schrift_medium(theme::FS_NEBEN),
                                                if an { theme::t_hi() } else { theme::t_3() },
                                            );
                                            if resp.clicked() && !gesperrt {
                                                if an {
                                                    self.abgewaehlt.insert(id.clone());
                                                } else {
                                                    self.abgewaehlt.remove(id);
                                                }
                                            }
                                        }
                                    });
                                };
                                if eintr.len() > 16 {
                                    egui::ScrollArea::vertical()
                                        .id_salt("export-stems-liste")
                                        .min_scrolled_height(104.0)
                                        .max_height(112.0)
                                        .show(ui, zeilen_inhalt);
                                } else {
                                    zeilen_inhalt(ui);
                                }
                            }
                        });
                    });
                    zeile(ui, "Master-Effekte", &mut |ui| {
                        let g = usize::from(self.stems_mit_master_fx);
                        if let Some(i) = auswahl(ui, "master-fx", &["Aus (trocken)".into(), "Mitrechnen".into()], g) {
                            self.stems_mit_master_fx = i == 1;
                        }
                    });
                }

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

                // Format: WAV / FLAC / MP3 (OSY-35)
                zeile(ui, "Format", &mut |ui| {
                    let opt = [FormatWahl::Wav, FormatWahl::Flac, FormatWahl::Mp3];
                    let g = opt.iter().position(|&f| f == self.format).unwrap_or(0);
                    if let Some(i) = auswahl(ui, "format", &["WAV".into(), "FLAC".into(), "MP3".into()], g) {
                        self.format = opt[i];
                        if self.format == FormatWahl::Flac && self.bits == 32 {
                            self.bits = 24;
                        }
                        if self.format == FormatWahl::Mp3 && self.abtastrate > 48_000 {
                            self.abtastrate = 48_000;
                        }
                        self.endung_anpassen();
                    }
                });

                match self.format {
                    FormatWahl::Wav => {
                        zeile(ui, "Bittiefe", &mut |ui| {
                            let opt = [16u16, 24, 32];
                            let g = opt.iter().position(|&b| b == self.bits).unwrap_or(1);
                            if let Some(i) = auswahl(ui, "bits", &["16 Bit".into(), "24 Bit".into(), "32 Bit Float".into()], g) {
                                self.bits = opt[i];
                            }
                        });
                    }
                    FormatWahl::Flac => {
                        zeile(ui, "Bittiefe", &mut |ui| {
                            let opt = [16u16, 24];
                            let g = opt.iter().position(|&b| b == self.bits).unwrap_or(1);
                            if let Some(i) = auswahl(ui, "flac-bits", &["16 Bit".into(), "24 Bit".into()], g) {
                                self.bits = opt[i];
                            }
                        });
                    }
                    FormatWahl::Mp3 => {
                        zeile(ui, "Bitrate", &mut |ui| {
                            let opt = [128u16, 192, 256, 320];
                            let g = opt.iter().position(|&b| b == self.mp3_kbps).unwrap_or(3);
                            if let Some(i) = auswahl(ui, "mp3-kbps", &["128".into(), "192".into(), "256".into(), "320 kbit/s".into()], g) {
                                self.mp3_kbps = opt[i];
                            }
                        });
                    }
                }

                zeile(ui, "Abtastrate", &mut |ui| {
                    if self.format == FormatWahl::Mp3 {
                        let opt = [44100u32, 48000];
                        let g = opt.iter().position(|&b| b == self.abtastrate).unwrap_or(1);
                        if let Some(i) = auswahl(ui, "rate-mp3", &["44,1 kHz".into(), "48 kHz".into()], g) {
                            self.abtastrate = opt[i];
                        }
                    } else {
                        let opt = [44100u32, 48000, 96000];
                        let g = opt.iter().position(|&b| b == self.abtastrate).unwrap_or(1);
                        if let Some(i) = auswahl(ui, "rate", &["44,1 kHz".into(), "48 kHz".into(), "96 kHz".into()], g) {
                            self.abtastrate = opt[i];
                        }
                    }
                });

                // Normalisieren (OSY-35)
                zeile(ui, "Normalisieren", &mut |ui| {
                    let opt = [NormWahl::Aus, NormWahl::Uebersteuerung, NormWahl::Spitze];
                    let g = opt.iter().position(|&n| n == self.norm).unwrap_or(0);
                    if let Some(i) = auswahl(ui, "norm", &["Aus".into(), "Übersteuerung".into(), "Spitze".into()], g) {
                        self.norm = opt[i];
                    }
                });
                if self.norm != NormWahl::Aus {
                    zeile(ui, "Zielpegel", &mut |ui| {
                        let opt = [-0.1f64, -1.0, -3.0];
                        let g = opt.iter().position(|&d| (d - self.norm_db).abs() < 0.05).unwrap_or(1);
                        if let Some(i) = auswahl(ui, "norm-db", &["−0,1 dB".into(), "−1,0 dB".into(), "−3,0 dB".into()], g) {
                            self.norm_db = opt[i];
                        }
                    });
                }

                zeile(ui, "Ausklang", &mut |ui| {
                    let opt = [0.0, 2.0, 5.0];
                    let g = opt.iter().position(|&b| b == self.ausklang_s).unwrap_or(1);
                    if let Some(i) = auswahl(ui, "ausklang", &["aus".into(), "2 s".into(), "5 s".into()], g) {
                        self.ausklang_s = opt[i];
                    }
                });

                let akt_ziel = self.ziel().cloned();
                let ziel_text = akt_ziel.as_ref().map(|z| z.display().to_string()).unwrap_or_default();
                let ziel_label = if self.quelle == QuelleWahl::Master { "Ziel" } else { "Zielordner" };
                zeile(ui, ziel_label, &mut |ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(284.0, theme::H_M), Sense::hover());
                    let p = ui.painter();
                    let rr = malen::px_rect(r, p.pixels_per_point());
                    p.rect_filled(rr, theme::ecke_m(), theme::well());
                    malen::rahmen(p, rr, theme::RADIUS_M, theme::hair());
                    let name = akt_ziel.as_ref().and_then(|z| z.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    widgets::text_gekuerzt(p, rr.shrink2(vec2(theme::abstand::M, 0.0)), Align2::LEFT_CENTER, &name, theme::schrift(theme::FS_TEXT), theme::t());
                    ui.interact(rr, Id::unique("export-ziel"), Sense::hover()).on_hover_text(&ziel_text);
                    if malen::knopf_art(ui, "Ändern …", theme::Knopf::Normal, !gesperrt && self.datei_rx.is_none()).clicked() {
                        let (tx, rx) = channel();
                        let start = akt_ziel.clone();
                        let ist_stems = self.quelle != QuelleWahl::Master;
                        let fmt = self.export_format();
                        std::thread::spawn(move || {
                            let res = if ist_stems {
                                let mut d = rfd::FileDialog::new().set_title("Zielordner für Stems");
                                if let Some(s) = &start {
                                    let dir = if s.exists() { Some(s.as_path()) } else { s.parent().filter(|p| p.exists()) };
                                    if let Some(dir) = dir {
                                        d = d.set_directory(dir);
                                    }
                                }
                                d.pick_folder()
                            } else {
                                let (fname, ext) = match fmt {
                                    ExportFormat::Wav { .. } => ("WAV", "wav"),
                                    ExportFormat::Flac { .. } => ("FLAC", "flac"),
                                    ExportFormat::Mp3 { .. } => ("MP3", "mp3"),
                                };
                                let mut d = rfd::FileDialog::new().set_title(format!("{fname} exportieren")).add_filter(fname, &[ext]);
                                if let Some(s) = &start {
                                    if let Some(dir) = s.parent().filter(|d| d.exists()) {
                                        d = d.set_directory(dir);
                                    }
                                    if let Some(n) = s.file_name() {
                                        d = d.set_file_name(n.to_string_lossy());
                                    }
                                }
                                d.save_file()
                            };
                            let _ = tx.send(res);
                        });
                        self.datei_rx = Some(rx);
                    }
                });

                // zt-o-06: Varispeed steckt in der Datei, der Dialog sagt es (kein Schalter)
                if let Some(wert) = varispeed_hinweis(projekt) {
                    zeile(ui, "Varispeed", &mut |ui| {
                        let mut job = egui::text::LayoutJob::default();
                        let format = |farbe| egui::TextFormat { font_id: theme::schrift(theme::FS_BASIS), color: farbe, ..Default::default() };
                        job.append(&wert, 0.0, format(theme::t()));
                        job.append(VARISPEED_NACHSATZ, theme::abstand::S, format(theme::t_2()));
                        let galley = ui.painter().layout_job(job);
                        let (r, resp) = ui.allocate_exact_size(vec2(galley.size().x, theme::H_M), Sense::hover());
                        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("Varispeed {wert} {VARISPEED_NACHSATZ}")));
                        ui.painter().galley(pos2(r.min.x, r.center().y - galley.size().y / 2.0), galley, theme::t());
                        resp.on_hover_text(format!("Modus: {}. Ändern im Varispeed-Feld der Kopfzeile.", projekt.varispeed.modus.text()));
                    });
                }

                // Fortschritt / Ergebnis
                match &stand {
                    Some(ExportStand::Laeuft(f)) => {
                        ui.add_space(theme::abstand::XS);
                        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), theme::abstand::S), Sense::hover());
                        ui.painter().rect_filled(r, theme::ecke_s(), theme::well());
                        ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(r.width() * f.clamp(0.0, 1.0), theme::abstand::S)), theme::ecke_s(), theme::akzent());
                        ui.label(egui::RichText::new(format!("Exportiere … {} %", (f * 100.0).round() as i32)).font(theme::schrift(theme::FS_TEXT)).color(theme::t_2()));
                        ctx.request_repaint_after(std::time::Duration::from_millis(50));
                    }
                    Some(ExportStand::Fertig { datei, spitze_db }) => {
                        ui.add_space(theme::abstand::XS);
                        ui.label(egui::RichText::new(format!("Fertig: {} (Spitze {})", datei.display(), theme::db(*spitze_db as f64))).font(theme::schrift(theme::FS_TEXT)).color(theme::green()));
                    }
                    Some(ExportStand::FertigMehrere { ordner, dateien }) => {
                        ui.add_space(theme::abstand::XS);
                        ui.label(egui::RichText::new(format!("Fertig: {} Stems in {}", dateien.len(), ordner.display())).font(theme::schrift(theme::FS_TEXT)).color(theme::green()));
                    }
                    Some(ExportStand::Fehler(e)) => {
                        ui.add_space(theme::abstand::XS);
                        ui.label(egui::RichText::new(format!("Export fehlgeschlagen: {e}")).font(theme::schrift(theme::FS_TEXT)).color(theme::red()));
                    }
                    None => {}
                }
            });

            let fertig = matches!(stand, Some(ExportStand::Fertig { .. } | ExportStand::FertigMehrere { .. }));
            let kann_starten = !gesperrt && (self.quelle == QuelleWahl::Master || !self.gewaehlte_stems(projekt).is_empty());
            malen::dialog_fuss(ui, None, |ui| {
                // right_to_left: Hauptknopf ganz rechts
                if malen::knopf_art(ui, "Exportieren", theme::Knopf::Akzent, kann_starten).clicked()
                    && let Some(ziel) = self.ziel().cloned()
                {
                    if zustaende_bereit {
                        if let Some(holen) = samples.take() {
                            self.starten(projekt, holen(), ziel, ctx.clone());
                        }
                    } else {
                        self.start_wartet = true;
                        ctx.request_repaint_after(std::time::Duration::from_millis(20));
                    }
                }
                if malen::knopf_art(ui, if fertig { "Schließen" } else { "Abbrechen" }, theme::Knopf::Normal, !gesperrt).clicked() {
                    schliessen = true;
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
        let quelle = if self.quelle == QuelleWahl::Master {
            ExportQuelle::Master
        } else {
            ExportQuelle::Stems { ziele: self.gewaehlte_stems(projekt), mit_master_fx: self.stems_mit_master_fx }
        };
        let ist_master = matches!(quelle, ExportQuelle::Master);
        let opt = ExportOptionen {
            ziel: ziel.clone(),
            bereich: bereich_schlaege(self.bereich, projekt),
            abtastrate: self.abtastrate,
            format: self.export_format(),
            ausklang_s: self.ausklang_s,
            normalisieren: self.normalisieren(),
            quelle,
        };
        let projekt = projekt.clone();
        std::thread::Builder::new()
            .name("osynth-export".into())
            .spawn(move || {
                let s2 = stand.clone();
                let c2 = ctx.clone();
                let mut fortschritt = move |f: f32| {
                    *s2.lock().unwrap_or_else(|e| e.into_inner()) = ExportStand::Laeuft(f);
                    c2.request_repaint();
                };
                let r = Engine::exportieren_erweitert(&projekt, samples.as_ref(), &opt, &mut fortschritt);
                *stand.lock().unwrap_or_else(|e| e.into_inner()) = match r {
                    Ok(erg) if ist_master => {
                        let (datei, spitze_db) = erg.dateien.into_iter().next().unwrap_or((ziel, f32::NEG_INFINITY));
                        ExportStand::Fertig { datei, spitze_db }
                    }
                    Ok(erg) => ExportStand::FertigMehrere { ordner: ziel, dateien: erg.dateien },
                    Err(e) => ExportStand::Fehler(e),
                };
                ctx.request_repaint();
            })
            .ok();
    }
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
        assert_eq!(varispeed_hinweis(&p), None);
        p.varispeed.prozent = -5.6126;
        assert_eq!(varispeed_hinweis(&p).as_deref(), Some("−1 HT"));
    }
}
