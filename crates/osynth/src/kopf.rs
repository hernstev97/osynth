//! Kopfzeile nach Version F: Wortmarke, Projekt (Projektmenü), Abtastrate, Versionen und
//! Sichern, Transport, LCD-Anzeige (Takt/Schlag/Teil/Tick, Zeit, Tempo, Taktart, Tonart),
//! Cycle, Metronom, Ausgangsschutz, Master-Pegel mit LUFS, CPU.
use crate::aktion::Aktion;
use crate::malen::{self, GrpArt, Icon, Segment};
use crate::raster;
use crate::sitzung::Sitzung;
use crate::tasten::{self, Taste};
use crate::theme;
use crate::zeitfeld;
use eframe::egui::{self, Align2, Color32, CornerRadius, Id, PopupCloseBehavior, Pos2, Rect, Sense, pos2, vec2};
use osynth_engine::{Befehl, Schutz, Status};
use osynth_modell::Taktart;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Feld {
    Tempo,
    Taktart,
    Position,
    Varispeed,
}

/// Zustand der Kopfzeile zwischen den Bildern.
#[derive(Default)]
pub struct Kopf {
    /// Menü einmal öffnen (Vorschau-Ansichten für Screenshots): "projekt" oder "versionen"
    pub oeffnen: Option<&'static str>,
    bearbeiten: Option<(Feld, String, bool)>,
    zieh_rest: f32,
    /// das laufende Ziehen am Taktart-Feld ändert den Nenner (sonst den Zähler)
    zieh_nenner: bool,
    versionsname: String,
    titel: Option<String>,
    /// Aussetzer (OSY-90): zuletzt gesehener Zählerstand und wann er zuletzt gestiegen ist
    aussetzer: Option<u64>,
    aussetzer_um: Option<std::time::Instant>,
}

pub struct KopfDaten<'a> {
    pub sitzung: &'a mut Sitzung,
    pub status: &'a Status,
    /// Engine nicht gestartet: Grund
    pub engine_fehler: Option<&'a str>,
    pub zuletzt: &'a [PathBuf],
    pub aktionen: &'a mut Vec<Aktion>,
    /// wie oft der Schutz in dieser Sitzung ausgelöst hat
    pub schutz_zaehler: u32,
}

/// Tonarten für das Menü (Anzeige, keine Wirkung auf den Klang).
const DUR: [&str; 12] = ["C", "Des", "D", "Es", "E", "F", "Fis", "G", "As", "A", "B", "H"];
const MOLL: [&str; 12] = ["C", "Cis", "D", "Es", "E", "F", "Fis", "G", "Gis", "A", "B", "H"];

fn tempo_text(t: f64) -> String {
    if (t - t.round()).abs() < 1e-6 { format!("{}", t.round() as i64) } else { theme::zahl(t, 2).trim_end_matches('0').to_string() }
}

/// Zahl wie „128“ oder „128,5“ lesen.
pub fn zahl_lesen(s: &str) -> Option<f64> {
    s.trim().replace(',', ".").replace('−', "-").parse().ok()
}

/// „4/4“, „6/8“ lesen.
pub fn taktart_lesen(s: &str) -> Option<Taktart> {
    let (a, b) = s.trim().split_once('/')?;
    let zaehler: u8 = a.trim().parse().ok()?;
    let nenner: u8 = b.trim().parse().ok()?;
    ((1..=32).contains(&zaehler) && matches!(nenner, 1 | 2 | 4 | 8 | 16 | 32)).then_some(Taktart { zaehler, nenner })
}

/// „17 3 2 120“ (oder mit Punkten) lesen; fehlende Teile = 1.
pub fn position_lesen(s: &str, t: impl osynth_modell::Takte) -> Option<f64> {
    let z: Vec<i64> = s.split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty()).filter_map(|x| x.parse().ok()).collect();
    if z.is_empty() {
        return None;
    }
    let g = |i: usize| z.get(i).copied().unwrap_or(1).max(1);
    Some(raster::aus_takt_position(raster::TaktPosition { takt: g(0), schlag: g(1), teil: g(2), tick: g(3) }, t))
}

/// af-30 (OSY-16/OSY-18, Steven 1.12.): „OSYNTH beenden“ ganz unten im Projektmenü, durch eine
/// Trennlinie abgesetzt, rechts das Kürzel (Strg+Q oder die umbelegte Taste). Geht denselben
/// Weg wie Strg+Q (`App::beenden_anstossen`, siehe `beenden.rs`).
fn projektmenue_beenden(ui: &mut egui::Ui, aktionen: &mut Vec<Aktion>) {
    ui.add_space(4.0);
    malen::menue_trenner(ui);
    if malen::menue_eintrag(ui, "OSYNTH beenden", &tasten::text(Taste::Beenden), true).clicked() {
        aktionen.push(Aktion::Beenden);
        ui.close();
    }
}

impl Kopf {
    /// Varispeed-Feld (OSY-22), wie in Logics Anzeige: Klick öffnet das Menü mit An/Aus, Modus
    /// und Anzeige; senkrecht ziehen ändert den Wert (und schaltet ein), Doppelklick: eingeben.
    fn varispeed(&mut self, ui: &mut egui::Ui, zr: Rect, zid: Id, projekt: &mut osynth_modell::Projekt, st: &Status) {
        use osynth_modell::{VarispeedAnzeige, VarispeedModus};
        let resp = ui.interact(zr, zid, Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::ResizeVertical);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, "Varispeed"));
        let offen = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
        let resp = if offen { resp } else { resp.on_hover_text("Varispeed: Klick für An/Aus, Modus und Anzeige. Ziehen: Wert ändern (Umschalt fein), Doppelklick: eingeben") };
        if resp.drag_started() {
            self.zieh_rest = 0.0;
        }
        if resp.dragged() {
            let fein = ui.input(|i| i.modifiers.shift);
            self.zieh_rest -= resp.drag_delta().y;
            while self.zieh_rest.abs() >= 3.0 {
                let s = self.zieh_rest.signum();
                self.zieh_rest -= s * 3.0;
                zeitfeld::varispeed_schritt(&mut projekt.varispeed, s as i32, fein);
            }
        }
        if resp.double_clicked() {
            let tempo = projekt.zeitkarte().tempo_bei(st.position.max(0.0));
            self.bearbeiten = Some((Feld::Varispeed, zeitfeld::varispeed_text(&projekt.varispeed, tempo), true));
            egui::Popup::close_id(ui.ctx(), egui::Popup::default_response_id(&resp));
        }
        egui::Popup::menu(&resp).frame(malen::menue_rahmen()).gap(6.0).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_width(300.0);
            let v = &mut projekt.varispeed;
            if malen::menue_eintrag(ui, "Varispeed", if v.an { malen::HAKEN } else { "" }, true).clicked() {
                v.an = !v.an;
            }
            malen::menue_trenner(ui);
            malen::menue_titel(ui, "Modus");
            for m in VarispeedModus::ALLE {
                if malen::menue_eintrag(ui, m.text(), if v.modus == m { malen::HAKEN } else { "" }, true).clicked() {
                    v.modus = m;
                }
            }
            malen::menue_trenner(ui);
            malen::menue_titel(ui, "Anzeige");
            for a in VarispeedAnzeige::ALLE {
                if malen::menue_eintrag(ui, a.text(), if v.anzeige == a { malen::HAKEN } else { "" }, true).clicked() {
                    v.anzeige = a;
                }
            }
            malen::menue_trenner(ui);
            if malen::menue_eintrag(ui, "Zurücksetzen (0 %)", "", v.prozent != 0.0).clicked() {
                v.prozent = 0.0;
                ui.close();
            }
        });
    }

    pub fn zeichnen(&mut self, ui: &mut egui::Ui, rect: Rect, d: KopfDaten) {
        let p = ui.painter().with_clip_rect(rect);
        let ppp = ui.ctx().pixels_per_point();
        let cy = rect.center().y;
        let id = Id::unique("kopf");

        // ---------- links ----------
        let mut x = rect.min.x + 20.0;
        let r = malen::text_gesperrt(&p, pos2(x, cy), Align2::LEFT_CENTER, "OSYNTH", theme::schrift_bold(17.0), theme::T_HI, 2.5);
        x = r.max.x + 6.0 + 12.0;

        // Projekt (Projektmenü)
        let titel = d.sitzung.projekt.titel.clone();
        let tb = malen::textbreite(&p, &titel, theme::schrift_semibold(13.0));
        let pr = Rect::from_min_size(pos2(x, cy - 12.0), vec2(tb + 5.0 + 13.0, 24.0));
        let presp = ui.interact(pr, id.with("projekt"), Sense::click());
        presp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Projektmenü: {titel}")));
        p.text(pos2(x, cy), Align2::LEFT_CENTER, &titel, theme::schrift_semibold(13.0), if presp.hovered() { Color32::WHITE } else { theme::T_HI });
        malen::icon(&p, Icon::Chevron, pos2(x + tb + 5.0 + 6.5, cy), 13.0, theme::T_3);
        self.projektmenue(&presp, &mut d.sitzung.projekt.titel, d.zuletzt, d.aktionen);
        x = pr.max.x + 12.0;

        let meta = if d.engine_fehler.is_some() {
            "ohne Audio".to_string()
        } else {
            format!("{} kHz · Puffer {}", theme::zahl(d.status.abtastrate as f64 / 1000.0, if d.status.abtastrate.is_multiple_of(1000) { 0 } else { 1 }), d.status.puffer)
        };
        // Klick öffnet die Einstellungen auf dem Reiter Audio (Stevens Entscheidung B, 30.11.)
        let mb = malen::textbreite(&p, &meta, theme::schrift(12.0));
        let mr = Rect::from_min_size(pos2(x - 6.0, cy - 12.0), vec2(mb + 12.0, 24.0));
        let mresp = ui.interact(mr, id.with("audio-einstellungen"), Sense::click()).on_hover_text("Audio-Einstellungen");
        mresp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Audio-Einstellungen: {meta}")));
        if mresp.hovered() {
            p.rect_filled(mr, CornerRadius::same(4), theme::CTL);
        }
        if mresp.clicked() {
            d.aktionen.push(Aktion::Einstellungen(Some(crate::einstellungen_dialog::Reiter::Audio)));
        }
        let r = p.text(pos2(x, cy), Align2::LEFT_CENTER, &meta, theme::schrift(12.0), if mresp.hovered() { theme::T_2 } else { theme::T_3 });
        x = r.max.x + 6.0 + 12.0;

        // Versionen und Sichern
        let akt = d.sitzung.aktuelle_version();
        let ungesichert = d.sitzung.ungespeichert();
        let (vt, vk) = match &akt {
            Some(v) => (format!("v{}", v.nummer), v.name.clone().unwrap_or_else(|| v.zusammenfassung.clone())),
            None => ("Neu".to_string(), "noch nicht gesichert".to_string()),
        };
        let vk: String = if vk.chars().count() > 28 { vk.chars().take(27).chain(std::iter::once('…')).collect() } else { vk };
        let segs = [
            Segment { icon: Some(Icon::History), text: Some(vt), klein: Some(vk), chevron: true, ..Default::default() },
            Segment { icon: Some(Icon::Save), text: Some("Sichern".into()), tipp: Some(format!("Version anlegen ({})", tasten::text(Taste::Sichern))), ..Default::default() },
        ];
        let (rs, grect) = malen::grp(ui, id.with("version"), pos2(x, cy), GrpArt::Normal, &segs);
        if ungesichert {
            // kleiner Punkt: es gibt Änderungen seit der letzten Version
            p.circle_filled(pos2(rs[1].rect.max.x - 7.0, rs[1].rect.min.y + 7.0), 3.0, theme::AMBER);
        }
        if rs[1].clicked() {
            d.aktionen.push(Aktion::Sichern(None));
        }
        self.versionsmenue(&rs[0], d.sitzung, d.aktionen);
        let links_ende = grect.max.x + 12.0;

        // ---------- Mitte: Transport, LCD, Cycle/Metronom ----------
        let projekt = &mut d.sitzung.projekt;
        let st = d.status;
        let tp1 = [
            Segment::icon(Icon::Back).tipp(format!("Zum Anfang ({})", tasten::text(Taste::ZumAnfang))),
            Segment::icon(Icon::Rew).tipp(format!("Einen Takt zurück ({})", tasten::text(Taste::TaktZurueck))),
            Segment::icon(Icon::Fwd).tipp(format!("Einen Takt vor ({})", tasten::text(Taste::TaktVor))),
        ];
        let mut play = Segment::icon(Icon::Play).farbe(theme::GREEN).min_b(50.0).an(st.spielt && !st.nimmt_auf).tipp(format!("Abspielen ({})", tasten::text(Taste::PlayStop)));
        play.icon_groesse = Some(17.0);
        play.an_flaeche = Some((theme::CTL_HI, theme::GREEN));
        let mut rec = Segment::icon(Icon::Rec).farbe(theme::RED).an(st.nimmt_auf).tipp(format!("Aufnahme ({})", tasten::text(Taste::Aufnahme)));
        rec.an_flaeche = Some((theme::RED, theme::T_HI));
        let tp2 = [Segment::icon(Icon::Stop).tipp("Stop".to_string()), play, rec];
        let amber = Some((theme::AMBER, theme::AMBER_TEXT));
        let tp3 = [
            Segment { icon: Some(Icon::Loop), an: projekt.loop_bereich.an, an_flaeche: amber, tipp: Some(format!("Cycle ({})", tasten::text(Taste::Cycle))), ..Default::default() },
            Segment { icon: Some(Icon::Metro), an: projekt.metronom.an, an_flaeche: amber, tipp: Some(format!("Metronom ({}), Rechtsklick: Einzähler und Lautstärke", tasten::text(Taste::Metronom))), ..Default::default() },
        ];
        let b1 = malen::grp_breite(&p, GrpArt::Transport, &tp1);
        let b2 = malen::grp_breite(&p, GrpArt::Transport, &tp2);
        let b3 = malen::grp_breite(&p, GrpArt::Transport, &tp3);
        // schmale Fenster (1920 Punkte auf HDMI-A-1): die Anzeige rückt enger zusammen, damit
        // das Varispeed-Feld (OSY-22) Platz hat
        let lcd = Lcd::messen(&p, projekt, st, rect.width() < 2000.0);
        let gesamt = b1 + b2 + lcd.breite + b3 + 30.0;
        // ---------- rechts ----------
        let rechts_ende = rect.max.x - 14.0;
        // CPU-Anzeige mit festem Platz, rechtsbündig: Die Zahlen wechseln ihre Breite und dürfen
        // die Kopfzeile nicht verschieben. Links der Mittelwert (Engine: etwa dreimal je Sekunde
        // ein neuer Wert), rechts kleiner die Spitze, die 2 s stehen bleibt (OSY-90). Hier wird
        // nur gezeichnet, was die Engine liefert: kein zusätzliches Neuzeichnen.
        let st = d.status;
        let spitze = spitze_text(st.cpu_spitze);
        let spitze_b = malen::textbreite(&p, &spitze_text(1000.0), theme::schrift(11.0));
        let cpu = cpu_text(st.cpu);
        let cpu_b = malen::textbreite(&p, &cpu_text(1000.0), theme::schrift(12.0)) + 8.0 + spitze_b;
        // Aussetzer: Nach jedem neuen bleibt die Anzeige 3 s rot (man sieht, was man gehört hat)
        let gesamt_aussetzer = st.aussetzer as u64 + st.ueberlast as u64 + st.plugin_verpasst as u64;
        if self.aussetzer.is_some_and(|alt| gesamt_aussetzer > alt) {
            self.aussetzer_um = Some(std::time::Instant::now());
        }
        self.aussetzer = Some(gesamt_aussetzer);
        let frisch = self.aussetzer_um.is_some_and(|t| t.elapsed() < AUSSETZER_ROT);
        let (f_cpu, f_spitze) = if frisch { (theme::RED, theme::RED) } else { (theme::T_2, theme::T_3) };
        // die Spitze linksbündig in ihrem festen Platz: Sie steht so immer gleich nah an der Zahl
        p.text(pos2(rechts_ende - spitze_b, cy), Align2::LEFT_CENTER, &spitze, theme::schrift(11.0), f_spitze);
        p.text(pos2(rechts_ende - spitze_b - 8.0, cy), Align2::RIGHT_CENTER, &cpu, theme::schrift(12.0), f_cpu);
        let cpu_r = Rect::from_min_max(pos2(rechts_ende - cpu_b, cy - 12.0), pos2(rechts_ende, cy + 12.0));
        let resp = ui.interact(cpu_r, id.with("cpu"), Sense::hover());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Status, true, "CPU-Auslastung"));
        resp.on_hover_ui(|ui| {
            ui.label(format!(
                "Auslastung des Audio-Threads in Prozent der Blockdauer ({} Samples).\nLinks der Mittelwert, rechts die höchste Auslastung eines Blocks in den letzten 2 Sekunden.",
                st.puffer
            ));
            ui.label(aussetzer_text(st));
        });
        let mut rx = rechts_ende - cpu_b;
        // Schmale Fenster (z. B. 1920 Punkte auf HDMI-A-1): erst das Wort „Ausgangsschutz“
        // weglassen (Schild und Grenze bleiben, Rest im Tooltip), dann den Master-Pegel
        // schmal zeichnen (Stevens Entscheidung 30.11.: nie ganz weglassen).
        let frei = rx - (links_ende + gesamt + 24.0);
        let wort_b = malen::textbreite(&p, "Ausgangsschutz", theme::schrift(13.0)) + 8.0;
        let schutz_kompakt_b = 16.0 + 8.0 + 70.0;
        let (kompakt, pegel_b) = kopf_rechts_aufteilung(frei, schutz_kompakt_b, wort_b);
        rx -= 16.0 + pegel_b;
        self.master_pegel(&p, pos2(rx, cy), d.status, ppp, pegel_b);
        rx -= 16.0;
        let rechts_anfang = self.schutz(ui, &p, rx, cy, d.status, d.engine_fehler, d.schutz_zaehler, d.aktionen, kompakt) - 12.0;

        let mut mx = ((links_ende + rechts_anfang) / 2.0 - gesamt / 2.0).max(links_ende);
        let (r1, _) = malen::grp(ui, id.with("tp1"), pos2(mx, cy), GrpArt::Transport, &tp1);
        mx += b1 + 10.0;
        let (r2, _) = malen::grp(ui, id.with("tp2"), pos2(mx, cy), GrpArt::Transport, &tp2);
        mx += b2 + 10.0;
        self.lcd(ui, &p, &lcd, pos2(mx, cy), projekt, st, d.aktionen);
        mx += lcd.breite + 10.0;
        let (r3, _) = malen::grp(ui, id.with("tp3"), pos2(mx, cy), GrpArt::Transport, &tp3);

        let zk = projekt.zeitkarte();
        if r1[0].clicked() {
            d.aktionen.push(Aktion::Engine(Befehl::Springen(0.0)));
        }
        if r1[1].clicked() {
            d.aktionen.push(Aktion::Engine(Befehl::Springen(raster::takt_zurueck(st.position, &zk))));
        }
        if r1[2].clicked() {
            d.aktionen.push(Aktion::Engine(Befehl::Springen(raster::takt_vor(st.position, &zk))));
        }
        if r2[0].clicked() {
            d.aktionen.push(Aktion::Engine(Befehl::Stop));
        }
        if r2[1].clicked() && !st.spielt {
            d.aktionen.push(Aktion::Engine(Befehl::Abspielen));
        }
        if r2[2].clicked() {
            d.aktionen.push(Aktion::Engine(if st.nimmt_auf { Befehl::Stop } else { Befehl::Aufnahme }));
        }
        if r3[0].clicked() {
            projekt.loop_bereich.an = !projekt.loop_bereich.an;
        }
        if r3[1].clicked() {
            projekt.metronom.an = !projekt.metronom.an;
        }
        // Rechtsklick aufs Metronom: Einzähler und Lautstärke (Logic: Metronom-Einstellungen)
        r3[1].context_menu(|ui| {
            ui.set_min_width(220.0);
            malen::menue_titel(ui, "Einzähler vor der Aufnahme");
            for (n, text) in [(0u8, "Aus"), (1, "1 Takt"), (2, "2 Takte")] {
                let haken = if projekt.metronom.einzaehler_takte == n { malen::HAKEN } else { "" };
                if malen::menue_eintrag(ui, text, haken, true).clicked() {
                    projekt.metronom.einzaehler_takte = n;
                    ui.close();
                }
            }
            malen::menue_trenner(ui);
            malen::menue_titel(ui, "Klick-Lautstärke");
            for db in [-24.0, -18.0, -12.0, -6.0] {
                let haken = if (projekt.metronom.pegel_db - db).abs() < 0.01 { malen::HAKEN } else { "" };
                if malen::menue_eintrag(ui, &theme::db(db), haken, true).clicked() {
                    projekt.metronom.pegel_db = db;
                    ui.close();
                }
            }
        });
        let _ = ppp;
    }

    fn projektmenue(&mut self, resp: &egui::Response, titel: &mut String, zuletzt: &[PathBuf], aktionen: &mut Vec<Aktion>) {
        if self.oeffnen == Some("projekt") {
            self.oeffnen = None;
            egui::Popup::open_id(&resp.ctx, egui::Popup::default_response_id(resp));
        }
        egui::Popup::menu(resp)
            .frame(malen::menue_rahmen())
            .gap(6.0)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_min_width(280.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                if malen::menue_eintrag(ui, "Neues Projekt …", &tasten::text(Taste::Neu), true).clicked() {
                    aktionen.push(Aktion::NeuesProjekt);
                    ui.close();
                }
                if malen::menue_eintrag(ui, "Öffnen …", &tasten::text(Taste::Oeffnen), true).clicked() {
                    aktionen.push(Aktion::ProjektOeffnen);
                    ui.close();
                }
                if !zuletzt.is_empty() {
                    malen::menue_titel(ui, "Zuletzt");
                    for z in zuletzt.iter().take(8) {
                        let name = z.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                        if malen::menue_eintrag(ui, &name, "", true).on_hover_text(z.display().to_string()).clicked() {
                            aktionen.push(Aktion::ZuletztOeffnen(z.clone()));
                            ui.close();
                        }
                    }
                }
                malen::menue_trenner(ui);
                if malen::menue_eintrag(ui, "Audiodatei importieren …", &tasten::text(Taste::AudioImportieren), true).clicked() {
                    aktionen.push(Aktion::AudioImportieren { spur: None, position: 0.0 });
                    ui.close();
                }
                if malen::menue_eintrag(ui, "Exportieren …", &tasten::text(Taste::Export), true).clicked() {
                    aktionen.push(Aktion::ExportDialog);
                    ui.close();
                }
                malen::menue_trenner(ui);
                if malen::menue_eintrag(ui, "Einstellungen …", &tasten::text(Taste::Einstellungen), true).clicked() {
                    aktionen.push(Aktion::Einstellungen(None));
                    ui.close();
                }
                if malen::menue_eintrag(ui, "Tastenkürzel …", &tasten::text(Taste::KuerzelUebersicht), true).clicked() {
                    aktionen.push(Aktion::KuerzelUebersicht);
                    ui.close();
                }
                malen::menue_trenner(ui);
                malen::menue_titel(ui, "Projektname");
                let t = self.titel.get_or_insert_with(|| titel.clone());
                let r = ui.add(egui::TextEdit::singleline(t).font(theme::schrift(13.0)).desired_width(f32::INFINITY).margin(egui::Margin::symmetric(8, 5)));
                if r.lost_focus() || r.changed() {
                    let neu = t.trim();
                    if !neu.is_empty() && neu != titel {
                        *titel = neu.to_string();
                    }
                }
                if r.lost_focus() {
                    self.titel = None;
                }
                projektmenue_beenden(ui, aktionen);
            });
    }

    fn versionsmenue(&mut self, resp: &egui::Response, s: &mut Sitzung, aktionen: &mut Vec<Aktion>) {
        if self.oeffnen == Some("versionen") {
            self.oeffnen = None;
            egui::Popup::open_id(&resp.ctx, egui::Popup::default_response_id(resp));
        }
        egui::Popup::menu(resp)
            .frame(malen::menue_rahmen())
            .gap(6.0)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_width(380.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                let aenderungen = if s.ungespeichert() { s.aenderungen() } else { Vec::new() };
                if s.ungespeichert() {
                    malen::menue_titel(ui, "Ungesichert");
                    let liste = if aenderungen.is_empty() { vec!["Änderungen seit der letzten Version".to_string()] } else { aenderungen };
                    for a in liste.iter().take(8) {
                        ui.add_space(2.0);
                        ui.horizontal(|ui| {
                            ui.add_space(8.0);
                            ui.label(egui::RichText::new(a).font(theme::schrift(12.0)).color(theme::T_2));
                        });
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.add_space(8.0);
                        let r = ui.add(
                            egui::TextEdit::singleline(&mut self.versionsname)
                                .hint_text("Name der Version (optional)")
                                .font(theme::schrift(13.0))
                                .desired_width(250.0)
                                .margin(egui::Margin::symmetric(8, 5)),
                        );
                        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if malen::knopf(ui, "Sichern", true).clicked() || enter {
                            let n = self.versionsname.trim().to_string();
                            aktionen.push(Aktion::Sichern((!n.is_empty()).then_some(n)));
                            self.versionsname.clear();
                            ui.close();
                        }
                    });
                    ui.add_space(4.0);
                    malen::menue_trenner(ui);
                }
                malen::menue_titel(ui, "Versionen");
                let versionen = s.versionen();
                if versionen.is_empty() {
                    ui.horizontal(|ui| {
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new("Noch keine Version. „Sichern“ legt die erste an.").font(theme::schrift(12.0)).color(theme::T_3));
                    });
                    ui.add_space(6.0);
                }
                let aktuell = s.aktuelle_version().map(|v| v.nummer);
                egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                    for v in versionen {
                        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
                        let p = ui.painter();
                        if r.hovered() {
                            p.rect_filled(rect, CornerRadius::same(4), theme::CTL);
                        }
                        let titel = v.name.clone().unwrap_or_else(|| v.zusammenfassung.clone());
                        p.text(pos2(rect.min.x + 8.0, rect.min.y + 14.0), Align2::LEFT_CENTER, format!("v{}", v.nummer), theme::schrift_semibold(13.0), theme::T_HI);
                        malen::text_in(p, Rect::from_min_max(pos2(rect.min.x + 48.0, rect.min.y + 4.0), pos2(rect.max.x - 120.0, rect.min.y + 24.0)), &titel, theme::schrift_medium(13.0), theme::T);
                        let unter = if v.name.is_some() { format!("{} · {}", v.zeit, v.zusammenfassung) } else { v.zeit.clone() };
                        malen::text_in(p, Rect::from_min_max(pos2(rect.min.x + 48.0, rect.min.y + 24.0), pos2(rect.max.x - 8.0, rect.min.y + 40.0)), &unter, theme::schrift(11.5), theme::T_3);
                        if Some(v.nummer) == aktuell {
                            p.text(pos2(rect.max.x - 8.0, rect.min.y + 14.0), Align2::RIGHT_CENTER, "aktuell", theme::schrift(11.5), theme::T_3);
                        } else if r.hovered() {
                            let br = Rect::from_min_size(pos2(rect.max.x - 116.0, rect.min.y + 4.0), vec2(108.0, 22.0));
                            p.rect_filled(br, CornerRadius::same(4), theme::CTL_HI);
                            p.text(br.center(), Align2::CENTER_CENTER, "Wiederherstellen", theme::schrift_medium(12.0), theme::T_HI);
                        }
                        if r.clicked() && Some(v.nummer) != aktuell {
                            aktionen.push(Aktion::VersionWiederherstellen(v.nummer));
                            ui.close();
                        }
                    }
                });
            });
    }

    fn master_pegel(&self, p: &egui::Painter, links: Pos2, st: &Status, ppp: f32, breite: f32) {
        // zwei 4-px-Balken, harte Farbgrenzen bezogen auf die ganze Breite (wie F)
        let spitze = st.pegel.iter().find(|(i, _)| i == "master").map(|(_, l)| l.spitze).unwrap_or([0.0; 2]);
        let y0 = links.y - 12.0;
        for (k, s) in spitze.iter().enumerate() {
            let r = malen::px_rect(Rect::from_min_size(pos2(links.x, y0 + k as f32 * 7.0), vec2(breite, 4.0)), ppp);
            p.rect_filled(r, CornerRadius::same(1), theme::WELL);
            let db = if *s > 0.0 { 20.0 * s.log10() } else { -100.0 };
            let anteil = ((db + 60.0) / 60.0).clamp(0.0, 1.0);
            let teile = [(0.0, 0.74, theme::GREEN), (0.74, 0.90, theme::YELLOW), (0.90, 1.0, theme::RED)];
            for (a, b, c) in teile {
                if anteil > a {
                    let e = anteil.min(b);
                    let fr = malen::px_rect(Rect::from_min_max(pos2(r.min.x + breite * a, r.min.y), pos2(r.min.x + breite * e, r.max.y)), ppp);
                    p.rect_filled(fr, 0.0, c);
                }
            }
        }
        let ly = links.y + 8.5;
        let lufs = if st.lufs_integriert.is_finite() && st.lufs_integriert > -70.0 { format!("{} LUFS", theme::zahl(st.lufs_integriert as f64, 1)) } else { "– LUFS".into() };
        // schmal: nur der LUFS-Wert, „Master“ entfällt
        if breite >= PEGEL_BREIT {
            p.text(pos2(links.x, ly), Align2::LEFT_CENTER, "Master", theme::schrift(11.0), theme::T_3);
        }
        p.text(pos2(links.x + breite, ly), Align2::RIGHT_CENTER, lufs, theme::schrift_medium(11.0), theme::T_2);
    }

    /// Ausgangsschutz rechts oben. Liefert die linke Kante. Ausgelöst: rote Fläche mit Grund
    /// und Knopf „Freigeben“ (unübersehbar).
    #[allow(clippy::too_many_arguments)]
    #[allow(clippy::too_many_arguments)]
    fn schutz(&self, ui: &mut egui::Ui, p: &egui::Painter, rechts: f32, cy: f32, st: &Status, engine_fehler: Option<&str>, zaehler: u32, aktionen: &mut Vec<Aktion>, kompakt: bool) -> f32 {
        let id = Id::unique("kopf-schutz");
        if let Schutz::Ausgeloest { grund } = &st.schutz {
            let titel = "Ausgang stumm";
            let knopf = "Freigeben";
            let fb = malen::textbreite(p, knopf, theme::schrift_semibold(12.0)) + 20.0;
            let gb = malen::textbreite(p, grund, theme::schrift(12.0)).min(260.0);
            let tb = malen::textbreite(p, titel, theme::schrift_semibold(13.0));
            let b = 10.0 + 16.0 + 8.0 + tb + 8.0 + gb + 12.0 + fb + 4.0;
            let r = Rect::from_min_size(pos2(rechts - b, cy - 17.0), vec2(b, 34.0));
            p.rect_filled(r, CornerRadius::same(theme::CTL_RADIUS as u8), theme::RED);
            let mut x = r.min.x + 10.0;
            malen::icon(p, Icon::Warnung, pos2(x + 8.0, cy), 16.0, Color32::WHITE);
            x += 24.0;
            p.text(pos2(x, cy), Align2::LEFT_CENTER, titel, theme::schrift_semibold(13.0), Color32::WHITE);
            x += tb + 8.0;
            malen::text_in(p, Rect::from_min_max(pos2(x, cy - 9.0), pos2(x + gb, cy + 9.0)), grund, theme::schrift(12.0), Color32::from_rgb(0xff, 0xe4, 0xe1));
            let br = Rect::from_min_size(pos2(r.max.x - 4.0 - fb, cy - 13.0), vec2(fb, 26.0));
            let resp = ui.interact(br, id.with("frei"), Sense::click()).on_hover_text("Ausgang wieder freigeben");
            let bg = if resp.hovered() { Color32::from_rgb(0x8e, 0x22, 0x1b) } else { Color32::from_rgb(0xa8, 0x2c, 0x24) };
            p.rect_filled(br, CornerRadius::same(4), bg);
            p.text(br.center(), Align2::CENTER_CENTER, knopf, theme::schrift_semibold(12.0), Color32::WHITE);
            if resp.clicked() {
                aktionen.push(Aktion::Engine(Befehl::SchutzZuruecksetzen));
            }
            return r.min.x;
        }
        if let Some(f) = engine_fehler {
            let t = "Kein Audio";
            let tb = malen::textbreite(p, t, theme::schrift(13.0));
            let x = rechts - tb - 24.0;
            malen::icon(p, Icon::Warnung, pos2(x + 8.0, cy), 16.0, theme::AMBER);
            p.text(pos2(x + 24.0, cy), Align2::LEFT_CENTER, t, theme::schrift(13.0), theme::T);
            let r = Rect::from_min_max(pos2(x, cy - 12.0), pos2(rechts, cy + 12.0));
            if ui.interact(r, id.with("fehler"), Sense::click()).on_hover_text(format!("{f}\nKlicken: erneut verbinden")).clicked() {
                aktionen.push(Aktion::EngineNeuStarten);
            }
            return x;
        }
        // Grenze kommt von der Engine (Standard +18 dBFS, in den Einstellungen anpassbar)
        let grenze = if st.abtastrate > 0 { st.schutz_grenze_db } else { osynth_engine::SCHUTZ_GRENZE_STANDARD_DB };
        let klein_s = format!("{}{} dBFS", if grenze > 0.0 { "+" } else { "" }, theme::zahl(grenze, 0));
        let klein = klein_s.as_str();
        let kb = malen::textbreite(p, klein, theme::schrift(12.0));
        let tb = malen::textbreite(p, "Ausgangsschutz", theme::schrift(13.0));
        let mut x = rechts - kb;
        p.text(pos2(x, cy), Align2::LEFT_CENTER, klein, theme::schrift(12.0), theme::T_3);
        if !kompakt {
            x -= 8.0 + tb;
            p.text(pos2(x, cy), Align2::LEFT_CENTER, "Ausgangsschutz", theme::schrift(13.0), theme::T);
        }
        x -= 8.0 + 16.0;
        malen::icon(p, Icon::Shield, pos2(x + 8.0, cy), 16.0, theme::GREEN);
        let r = Rect::from_min_max(pos2(x, cy - 12.0), pos2(rechts, cy + 12.0));
        ui.interact(r, id.with("bereit"), Sense::hover())
            .on_hover_text(format!("Ausgangsschutz bereit: schaltet bei Pegeln über {klein}, NaN oder Inf sofort stumm.\nSeit Programmstart ausgelöst: {} ×", zaehler.max(st.schutz_ausloesungen)));
        x
    }

    #[allow(clippy::too_many_arguments)]
    fn lcd(&mut self, ui: &mut egui::Ui, p: &egui::Painter, l: &Lcd, links: Pos2, projekt: &mut osynth_modell::Projekt, st: &Status, aktionen: &mut Vec<Aktion>) {
        let ppp = p.pixels_per_point();
        let karte_vorher = projekt.zeitkarte();
        let r = malen::px_rect(Rect::from_min_size(pos2(links.x, links.y - 22.0), vec2(l.breite, 44.0)), ppp);
        p.rect_filled(r, CornerRadius::same(theme::CTL_RADIUS as u8), theme::WELL);
        let mut x = r.min.x;
        for (bi, block) in l.bloecke.iter().enumerate() {
            if bi > 0 {
                malen::vstrich(p, x, r.min.y, r.max.y, theme::HAIR);
            }
            let mut cx = x + l.rand / 2.0;
            for (zi, z) in block.zellen.iter().enumerate() {
                let mitte = cx + z.breite / 2.0;
                let (nh, gr) = (z.groesse, z.groesse);
                let hoehe = nh + 4.0 + 11.0;
                let top = r.center().y - hoehe / 2.0;
                let feld = match (bi, zi) {
                    (0, _) => Some(Feld::Position),
                    (2, 0) => Some(Feld::Tempo),
                    (2, 1) => Some(Feld::Taktart),
                    (2, 3) => Some(Feld::Varispeed),
                    _ => None,
                };
                let zr = Rect::from_min_max(pos2(cx - 4.0, r.min.y), pos2(cx + z.breite + 4.0, r.max.y));
                let bearbeitet = matches!(&self.bearbeiten, Some((f, _, _)) if Some(*f) == feld && (feld != Some(Feld::Position) || zi == 0));
                if bearbeitet {
                    let (f, puffer, neu) = self.bearbeiten.as_mut().unwrap();
                    let f = *f;
                    let breite = if f == Feld::Position { block.breite - 24.0 } else { z.breite + 24.0 };
                    let er = Rect::from_min_size(pos2(if f == Feld::Position { x + 12.0 } else { mitte - breite / 2.0 }, top - 3.0), vec2(breite, nh + 6.0));
                    p.rect_filled(er, CornerRadius::same(3), theme::CTL);
                    let te = egui::TextEdit::singleline(puffer)
                        .font(theme::schrift_medium(gr))
                        .align(egui::Align2::CENTER_CENTER)
                        .frame(egui::Frame::NONE)
                        .text_color(theme::T_HI)
                        .desired_width(breite);
                    let resp = ui.put(er, te);
                    if *neu {
                        resp.request_focus();
                        *neu = false;
                    }
                    let fertig = resp.lost_focus();
                    let abbrechen = ui.input(|i| i.key_pressed(egui::Key::Escape));
                    if fertig {
                        let text = puffer.clone();
                        self.bearbeiten = None;
                        if !abbrechen {
                            match f {
                                Feld::Tempo => {
                                    if let Some(t) = zahl_lesen(&text) {
                                        zeitfeld::tempo_setzen(projekt, st.position, t.clamp(20.0, 400.0));
                                    }
                                }
                                Feld::Taktart => {
                                    if let Some(t) = taktart_lesen(&text) {
                                        zeitfeld::taktart_setzen(projekt, st.position, t);
                                    }
                                }
                                Feld::Varispeed => {
                                    let tempo = projekt.zeitkarte().tempo_bei(st.position.max(0.0));
                                    zeitfeld::varispeed_lesen(&mut projekt.varispeed, &text, tempo);
                                }
                                Feld::Position => {
                                    if let Some(b) = position_lesen(&text, &projekt.zeitkarte()) {
                                        aktionen.push(Aktion::Engine(Befehl::Springen(b)));
                                    }
                                }
                            }
                        }
                    }
                } else if !(feld == Some(Feld::Position) && self.bearbeiten.as_ref().is_some_and(|b| b.0 == Feld::Position)) {
                    p.text(pos2(mitte, top + nh / 2.0), Align2::CENTER_CENTER, &z.wert, theme::schrift_medium(gr), z.farbe);
                }
                malen::text_gesperrt(p, pos2(mitte, top + nh + 4.0 + 5.5), Align2::CENTER_CENTER, &z.etikett, theme::schrift_semibold(8.5), theme::T_3, 0.8);
                // Bedienung
                let zid = Id::unique(("lcd", bi, zi));
                match (bi, zi) {
                    (0, _) => {
                        let resp = ui.interact(zr, zid, Sense::click()).on_hover_text("Doppelklick: Position eingeben");
                        if resp.double_clicked() {
                            let tp = raster::takt_position(st.position, &projekt.zeitkarte());
                            self.bearbeiten = Some((Feld::Position, format!("{} {} {} {}", tp.takt, tp.schlag, tp.teil, tp.tick), true));
                        }
                    }
                    (2, 0) | (2, 1) => {
                        let tipp = if zi == 0 {
                            "Tempo an der Abspielposition. Ziehen: ändern (Umschalt fein), Doppelklick: eingeben"
                        } else {
                            "Taktart an der Abspielposition. Links ziehen: Zähler, rechts ziehen: Nenner, Doppelklick: eingeben"
                        };
                        let resp = ui.interact(zr, zid, Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::ResizeVertical).on_hover_text(tipp);
                        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, if zi == 0 { "Tempo" } else { "Taktart" }));
                        if resp.drag_started() {
                            self.zieh_rest = 0.0;
                            // Taktart: links vom Schrägstrich der Zähler, rechts der Nenner (OSY-23)
                            self.zieh_nenner = zi == 1 && resp.interact_pointer_pos().is_some_and(|m| m.x > mitte);
                        }
                        if resp.dragged() {
                            let fein = ui.input(|i| i.modifiers.shift);
                            self.zieh_rest -= resp.drag_delta().y;
                            let schritt = if zi == 0 { if fein { 10.0 } else { 3.0 } } else { 8.0 };
                            while self.zieh_rest.abs() >= schritt {
                                let s = self.zieh_rest.signum();
                                self.zieh_rest -= s * schritt;
                                if zi == 0 {
                                    let d = if fein { 0.1 } else { 1.0 };
                                    let alt = zeitfeld::tempo_wert(projekt, st.position);
                                    zeitfeld::tempo_setzen(projekt, st.position, ((alt + s as f64 * d) * 100.0).round().clamp(2000.0, 40000.0) / 100.0);
                                } else {
                                    let alt = projekt.zeitkarte().taktart_bei(st.position.max(0.0));
                                    zeitfeld::taktart_setzen(projekt, st.position, zeitfeld::taktart_schritt(alt, self.zieh_nenner, s as i32));
                                }
                            }
                        }
                        if resp.double_clicked() {
                            let zk = projekt.zeitkarte();
                            let ta = zk.taktart_bei(st.position.max(0.0));
                            let t = if zi == 0 { tempo_text(zeitfeld::tempo_wert(projekt, st.position)) } else { format!("{}/{}", ta.zaehler, ta.nenner) };
                            self.bearbeiten = Some((if zi == 0 { Feld::Tempo } else { Feld::Taktart }, t, true));
                        }
                    }
                    (2, 3) => self.varispeed(ui, zr, zid, projekt, st),
                    (2, 2) => {
                        let resp = ui.interact(zr, zid, Sense::click());
                        egui::Popup::menu(&resp).frame(malen::menue_rahmen()).gap(6.0).show(|ui| {
                            ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
                            for moll in [false, true] {
                                malen::menue_titel(ui, if moll { "Moll" } else { "Dur" });
                                ui.horizontal_wrapped(|ui| {
                                    ui.set_max_width(6.0 * 50.0);
                                    for t in if moll { MOLL } else { DUR } {
                                        let anzeige = format!("{t}-{}", if moll { "Moll" } else { "Dur" });
                                        let (rr, rs) = ui.allocate_exact_size(vec2(48.0, 24.0), Sense::click());
                                        let an = projekt.tonart.as_deref() == Some(anzeige.as_str());
                                        if an || rs.hovered() {
                                            ui.painter().rect_filled(rr, CornerRadius::same(3), if an { theme::CTL_HI } else { theme::CTL });
                                        }
                                        ui.painter().text(rr.center(), Align2::CENTER_CENTER, t, theme::schrift_medium(12.0), theme::T);
                                        if rs.clicked() {
                                            projekt.tonart = Some(anzeige);
                                            ui.close();
                                        }
                                    }
                                });
                            }
                            malen::menue_trenner(ui);
                            if malen::menue_eintrag(ui, "Keine Tonart", "", true).clicked() {
                                projekt.tonart = None;
                                ui.close();
                            }
                        });
                    }
                    _ => {}
                }
                cx += z.breite + block.abstand;
            }
            x += block.breite;
        }
        // Logic: Clips, die in Echtzeit laufen, behalten bei einer Tempoänderung ihre Dauer
        zeitfeld::clips_nachfuehren(projekt, &karte_vorher);
    }
}


struct Zelle {
    wert: String,
    etikett: String,
    groesse: f32,
    breite: f32,
    farbe: Color32,
}

struct Block {
    zellen: Vec<Zelle>,
    abstand: f32,
    breite: f32,
}

struct Lcd {
    bloecke: Vec<Block>,
    breite: f32,
    /// Rand eines Blocks links und rechts zusammen
    rand: f32,
}

impl Lcd {
    fn messen(p: &egui::Painter, projekt: &osynth_modell::Projekt, st: &Status, eng: bool) -> Lcd {
        // Position, Zeit, Tempo und Taktart an der Abspielposition (OSY-23)
        let zk = projekt.zeitkarte();
        let tp = raster::takt_position(st.position, &zk);
        let hier = st.position.max(0.0);
        let taktart = zk.taktart_bei(hier);
        let zelle = |wert: String, etikett: &str, groesse: f32, min: f32, farbe: Color32| {
            let wb = malen::textbreite(p, &wert, theme::schrift_medium(groesse));
            let eb = malen::textbreite(p, &etikett.to_uppercase(), theme::schrift_semibold(8.5)) + 0.8 * etikett.len() as f32;
            Zelle { wert, etikett: etikett.to_uppercase(), groesse, breite: wb.max(eb).max(min), farbe }
        };
        // feste Mindestbreiten, damit die Anzeige beim Abspielen nicht springt
        let pos = vec![
            zelle(tp.takt.to_string(), "Takt", 23.0, 28.0f32.max(malen::textbreite(p, "000", theme::schrift_medium(23.0))), theme::T_HI),
            zelle(tp.schlag.to_string(), "Schlag", 23.0, 28.0, theme::T_HI),
            zelle(tp.teil.to_string(), "Teil", 23.0, 28.0, theme::T_HI),
            zelle(tp.tick.to_string(), "Tick", 23.0, 42.0f32.max(malen::textbreite(p, "000", theme::schrift_medium(23.0))), theme::T_HI),
        ];
        let zeit = vec![zelle(raster::zeit_text(zk.sekunde(st.position)), "Zeit", 16.0, malen::textbreite(p, "0:00:00,000", theme::schrift_medium(16.0)), theme::T)];
        let ton = vec![
            // feste Mindestbreite: Das Tempo läuft über eine Rampe, die Zeile darf nicht springen
            zelle(tempo_text((zk.tempo_bei(hier) * 10.0).round() / 10.0), "Tempo", 18.0, if zk.tempo_fest() { 0.0 } else { malen::textbreite(p, "000,0", theme::schrift_medium(18.0)) }, theme::T_HI),
            zelle(format!("{}/{}", taktart.zaehler, taktart.nenner), "Taktart", 18.0, 0.0, theme::T_HI),
            zelle(projekt.tonart.clone().unwrap_or_else(|| "–".into()), "Tonart", 18.0, 0.0, theme::T_HI),
            // Varispeed (OSY-22): aus = gedimmt, an = Bernstein wie in Logics Anzeige; feste
            // Breite, damit die Zeile beim Ziehen nicht springt
            {
                let v = &projekt.varispeed;
                let (wert, farbe) = if v.an { (zeitfeld::varispeed_text(v, zk.tempo_bei(hier)), theme::AMBER) } else { ("Aus".to_string(), theme::T_3) };
                let min = if v.an { malen::textbreite(p, "−50,00 %", theme::schrift_medium(15.0)) } else { 0.0 };
                zelle(wert, "Varispeed", 15.0, min, farbe)
            },
        ];
        let mut bloecke = Vec::new();
        let (rand, abstaende) = if eng { (24.0, [8.0, 14.0, 14.0]) } else { (32.0, [10.0, 14.0, 20.0]) };
        for (zellen, abstand) in [pos, zeit, ton].into_iter().zip(abstaende) {
            let inhalt: f32 = zellen.iter().map(|z| z.breite).sum::<f32>() + abstand * (zellen.len() - 1) as f32;
            bloecke.push(Block { breite: inhalt + rand, zellen, abstand });
        }
        let breite = bloecke.iter().map(|b| b.breite).sum();
        Lcd { bloecke, breite, rand }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eingaben_lesen() {
        assert_eq!(zahl_lesen("128,5"), Some(128.5));
        assert_eq!(taktart_lesen(" 6/8 "), Some(Taktart { zaehler: 6, nenner: 8 }));
        assert_eq!(taktart_lesen("5/3"), None);
        let t = Taktart::default();
        assert_eq!(position_lesen("17 3 2 120", t), Some(raster::aus_takt_position(raster::TaktPosition { takt: 17, schlag: 3, teil: 2, tick: 120 }, t)));
        assert_eq!(position_lesen("5", t), Some(16.0));
        assert_eq!(tempo_text(128.0), "128");
        assert_eq!(tempo_text(127.5), "127,5");
    }
}

/// Breite des Master-Pegels oben rechts wie in F, und schmal für enge Fenster.
const PEGEL_BREIT: f32 = 140.0;
const PEGEL_SCHMAL: f32 = 64.0;

/// Aufteilung rechts in der Kopfzeile bei `frei` Punkten Platz: (Ausgangsschutz kompakt?,
/// Breite des Master-Pegels). Reihenfolge beim Schrumpfen: erst das Wort „Ausgangsschutz“,
/// dann wird der Pegel schmal. Der Pegel entfällt nie.
fn kopf_rechts_aufteilung(frei: f32, schutz_kompakt_b: f32, wort_b: f32) -> (bool, f32) {
    let voll = 16.0 + PEGEL_BREIT + 16.0 + schutz_kompakt_b + wort_b;
    let ohne_wort = voll - wort_b;
    if frei >= voll {
        (false, PEGEL_BREIT)
    } else if frei >= ohne_wort {
        (true, PEGEL_BREIT)
    } else {
        (true, PEGEL_SCHMAL)
    }
}

#[cfg(test)]
mod tests_kopf_rechts {
    use super::*;

    #[test]
    fn pegel_wird_schmal_statt_zu_verschwinden() {
        assert_eq!(kopf_rechts_aufteilung(1000.0, 94.0, 100.0), (false, PEGEL_BREIT));
        assert_eq!(kopf_rechts_aufteilung(300.0, 94.0, 100.0), (true, PEGEL_BREIT));
        assert_eq!(kopf_rechts_aufteilung(100.0, 94.0, 100.0), (true, PEGEL_SCHMAL));
        assert_eq!(kopf_rechts_aufteilung(-50.0, 94.0, 100.0), (true, PEGEL_SCHMAL));
    }
}

/// Text der CPU-Anzeige; Werte über 100 % (Überlast) werden als „>100 %“ gezeigt, damit der
/// feste Platz reicht.
fn cpu_text(cpu: f32) -> String {
    let c = cpu.round();
    if !c.is_finite() || c < 0.0 { "CPU – %".into() } else if c > 100.0 { "CPU >100 %".into() } else { format!("CPU {} %", c as i32) }
}

/// Text der Spitzenanzeige neben der CPU-Zahl.
fn spitze_text(spitze: f32) -> String {
    let c = spitze.round();
    if !c.is_finite() || c < 0.0 { "max –".into() } else if c > 100.0 { "max >100".into() } else { format!("max {}", c as i32) }
}

/// So lange bleibt die CPU-Anzeige nach einem Aussetzer rot.
const AUSSETZER_ROT: std::time::Duration = std::time::Duration::from_secs(3);

/// Aussetzer seit Programmstart als Klartext für den Tooltip der CPU-Anzeige.
fn aussetzer_text(st: &Status) -> String {
    let gesamt = st.aussetzer as u64 + st.ueberlast as u64 + st.plugin_verpasst as u64;
    if gesamt == 0 {
        return "Keine Aussetzer seit Programmstart.".into();
    }
    format!(
        "Aussetzer seit Programmstart: {} vom Audio-Server gemeldet, {} Blöcke mit Rechenzeit über der Blockdauer, {} Plugin-Blöcke zu spät (die Spur war für einen Block ohne das Plugin).",
        st.aussetzer, st.ueberlast, st.plugin_verpasst
    )
}

#[cfg(test)]
mod tests_ruhig {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    /// Die Kopfzeile darf sich nicht bewegen, wenn sich nur Anzeigewerte ändern (CPU, LUFS,
    /// Pegel, Position). Steven, 30.11.: „die Zahl der CPU-Usage bringt die ganze Top-Bar zum
    /// Jittern“. Geprüft an breiter (F) und schmaler Kopfzeile (HDMI-A-1).
    #[test]
    fn cpu_texte() {
        assert_eq!(cpu_text(12.4), "CPU 12 %");
        assert_eq!(cpu_text(250.0), "CPU >100 %");
        assert_eq!(spitze_text(31.6), "max 32");
        assert_eq!(spitze_text(140.0), "max >100");
        let ruhig = Status::default();
        assert_eq!(aussetzer_text(&ruhig), "Keine Aussetzer seit Programmstart.");
        let st = Status { aussetzer: 2, ueberlast: 1, plugin_verpasst: 731, ..Default::default() };
        let t = aussetzer_text(&st);
        assert!(t.contains("2 vom Audio-Server") && t.contains("1 Blöcke") && t.contains("731 Plugin-Blöcke"), "{t}");
    }

    #[test]
    fn kopfzeile_springt_nicht() {
        let tmp = tempfile::tempdir().unwrap();
        for breite in [2259.0f32, 1920.0, 1600.0] {
            let mut lagen: Vec<Vec<(String, egui::Rect)>> = Vec::new();
            for (cpu, lufs, pos) in [(0.0f32, -70.0f32, 0.0f64), (7.0, -8.4, 3.25), (57.0, -14.0, 67.5), (100.0, -23.0, 1003.9), (250.0, -1.0, 9.0)] {
                let ordner = tmp.path().join(format!("p-{breite}-{cpu}"));
                let mut s = Sitzung::neu(&ordner, "Nachtfahrt").unwrap();
                // auch Spitze und Aussetzer wechseln (OSY-90)
                let st = Status {
                    cpu,
                    cpu_spitze: cpu * 1.7,
                    aussetzer: cpu as u32,
                    plugin_verpasst: 3 * cpu as u32,
                    lufs_integriert: lufs,
                    position: pos,
                    schutz_grenze_db: osynth_engine::SCHUTZ_GRENZE_STANDARD_DB,
                    ..Default::default()
                };
                let mut kopf = Kopf::default();
                let mut h = Harness::builder().with_size(egui::vec2(breite, 56.0)).build_ui(|ui| {
                    crate::theme::einrichten(ui.ctx());
                    let mut aktionen = Vec::new();
                    let r = ui.max_rect();
                    kopf.zeichnen(ui, r, KopfDaten { sitzung: &mut s, status: &st, engine_fehler: None, zuletzt: &[], aktionen: &mut aktionen, schutz_zaehler: 0 });
                });
                h.run_steps(3);
                let mut l: Vec<(String, egui::Rect)> = h
                    .query_all_by_label_contains("")
                    .filter_map(|n| {
                        use egui_kittest::kittest::NodeT;
                        n.accesskit_node().label().map(|t| (t, n.rect()))
                    })
                    .filter(|(t, _)| !t.is_empty())
                    .collect();
                l.sort_by(|a, b| a.0.cmp(&b.0));
                lagen.push(l);
            }
            assert!(!lagen[0].is_empty(), "keine Bedienelemente gefunden");
            assert!(lagen[0].iter().any(|(t, _)| t == "CPU-Auslastung"), "CPU-Anzeige fehlt");
            for l in &lagen[1..] {
                assert_eq!(&lagen[0], l, "Kopfzeile bei Breite {breite} verschiebt sich mit den Anzeigewerten");
            }
        }
    }
}
