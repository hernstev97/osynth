//! Kopfzeile nach Version F: Wortmarke, Projekt (Projektmenü), Abtastrate, Versionen und
//! Sichern, Transport, LCD-Anzeige (Takt/Schlag/Teil/Tick, Zeit, Tempo, Taktart, Tonart),
//! Cycle, Metronom, Ausgangsschutz, Master-Pegel mit LUFS, CPU.
use crate::aktion::Aktion;
use crate::dotmatrix::{self, LedFarbe, MatrixPinsel};
use crate::malen::{self, GrpArt, Icon, Segment};
use crate::raster;
use crate::sitzung::Sitzung;
use crate::tasten::{self, Taste};
use crate::theme;
use crate::widgets;
use crate::zeitfeld;
use eframe::egui::{self, Align2, Id, PopupCloseBehavior, Pos2, Rect, Sense, pos2, vec2};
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
    /// zwischengespeichertes `sitzung.ungespeichert()` (spart doppelten `Projekt == Projekt`-Vergleich)
    pub ungespeichert: bool,
    /// Generation des Modellstands (`Verlauf::stand_gen`), um `aenderungen()` im Versions-Popup zu cachen
    pub stand_gen: Option<u64>,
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

/// Projektzeit (OSY-107, wie der Projekttimer in FL Studio) im Projektmenü: zwei stille Zeilen
/// unter dem Projektnamen, „Geöffnet“ und „Gearbeitet“. Nur Anzeige, nichts zu klicken. Solange
/// „Gearbeitet“ weiterzählt, steht die Zahl in heller Schrift, im Leerlauf gedämpft. Die
/// Kopfzeile selbst bleibt unverändert (Stevens Entscheidung vom 2.12.).
fn projektmenue_zeit(ui: &mut egui::Ui, zeit: projektstand::Arbeitszeit, arbeitet: bool) {
    ui.add_space(4.0);
    malen::menue_trenner(ui);
    malen::menue_titel(ui, "Projektzeit");
    let schwelle = crate::projektzeit::LEERLAUF_SCHWELLE.as_secs();
    let zeilen = [
        ("Geöffnet", zeit.geoeffnet_s, theme::t_2(), "So lange war dieses Projekt insgesamt in OSYNTH geöffnet.".to_string()),
        (
            "Gearbeitet",
            zeit.aktiv_s,
            if arbeitet { theme::t_hi() } else { theme::t_2() },
            format!("So lange wurde an diesem Projekt gearbeitet: Wiedergabe, Aufnahme und alles, was klingt, zählt; dazu jede Eingabe und die {schwelle} Sekunden danach. Leerlauf zählt nicht."),
        ),
    ];
    for (name, sekunden, farbe, hilfe) in zeilen {
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width().max(220.0), theme::H_S), Sense::hover());
        let wert = crate::projektzeit::text(sekunden);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{name}: {wert}")));
        let p = ui.painter();
        p.text(pos2(rect.min.x + theme::abstand::M, rect.center().y), Align2::LEFT_CENTER, name, theme::schrift(theme::FS_TEXT), theme::t_2());
        p.text(pos2(rect.max.x - theme::abstand::M, rect.center().y), Align2::RIGHT_CENTER, &wert, theme::schrift(theme::FS_TEXT), farbe);
        resp.on_hover_text(hilfe);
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
            let dy = resp.drag_delta().y;
            if dy.is_finite() {
                if !self.zieh_rest.is_finite() {
                    self.zieh_rest = 0.0;
                }
                self.zieh_rest -= dy;
                let n = (self.zieh_rest / 3.0).trunc().clamp(-200.0, 200.0) as i32;
                if n != 0 {
                    self.zieh_rest -= n as f32 * 3.0;
                    let s = n.signum();
                    for _ in 0..n.unsigned_abs() {
                        zeitfeld::varispeed_schritt(&mut projekt.varispeed, s, fein);
                    }
                }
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
        let schmal = rect.width() < 2050.0;
        let mut x = rect.min.x + theme::abstand::XL;
        let r = malen::text_gesperrt(&p, pos2(x, cy), Align2::LEFT_CENTER, "OSYNTH", theme::schrift_bold(theme::FS_ANZEIGE), theme::t_hi(), 2.5);
        x = r.max.x + theme::abstand::L;

        // Projekt (Projektmenü) – stiller Knopf mit Hover/Druck
        let titel = d.sitzung.projekt.titel.clone();
        let tb = malen::textbreite(&p, &titel, theme::schrift_semibold(theme::FS_BASIS));
        let pr = malen::px_rect(
            Rect::from_min_size(pos2(x, cy - theme::H_M / 2.0), vec2(theme::abstand::M + tb + theme::abstand::XS + theme::ICON_S + theme::abstand::S, theme::H_M)),
            ppp,
        );
        let presp = ui.interact(pr, id.with("projekt"), Sense::click());
        presp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Projektmenü: {titel}")));
        let projekt_offen = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&presp));
        let pz = theme::Zustand::von(&presp).an(projekt_offen);
        let (pbg, pfg) = theme::knopf_farben(theme::Knopf::Still, pz);
        if let Some(bg) = pbg {
            p.rect_filled(pr, theme::ecke_m(), bg);
        }
        let tx = pr.min.x + theme::abstand::M;
        p.text(pos2(tx, cy), Align2::LEFT_CENTER, &titel, theme::schrift_semibold(theme::FS_BASIS), if projekt_offen { pfg } else { theme::t_hi() });
        malen::icon(&p, Icon::Chevron, pos2(tx + tb + theme::abstand::XS + theme::ICON_S / 2.0, cy), theme::ICON_S, if projekt_offen { pfg.gamma_multiply(0.84) } else if pz.hover { theme::t_2() } else { theme::t_3() });
        let (zeit, arbeitet) = (d.sitzung.projektzeit(), d.sitzung.zeit_arbeitet(std::time::Instant::now()));
        self.projektmenue(&presp, &mut d.sitzung.projekt.titel, d.zuletzt, d.aktionen, zeit, arbeitet);
        x = pr.max.x + theme::abstand::S;

        let kopf_kompakt = theme::vorschlag("kopf-kompakt");
        let meta = if d.engine_fehler.is_some() {
            "ohne Audio".to_string()
        } else if kopf_kompakt || schmal {
            format!("{}k/{}", theme::zahl(d.status.abtastrate as f64 / 1000.0, if d.status.abtastrate.is_multiple_of(1000) { 0 } else { 1 }), d.status.puffer)
        } else {
            format!("{} kHz · Puffer {}", theme::zahl(d.status.abtastrate as f64 / 1000.0, if d.status.abtastrate.is_multiple_of(1000) { 0 } else { 1 }), d.status.puffer)
        };
        // Klick öffnet die Einstellungen auf dem Reiter Audio (Stevens Entscheidung B, 30.11.)
        let mb = malen::textbreite(&p, &meta, theme::schrift(theme::FS_TEXT));
        let mr = malen::px_rect(Rect::from_min_size(pos2(x, cy - theme::H_M / 2.0), vec2(mb + 2.0 * theme::abstand::M, theme::H_M)), ppp);
        let mresp = ui.interact(mr, id.with("audio-einstellungen"), Sense::click()).on_hover_text("Audio-Einstellungen");
        mresp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Audio-Einstellungen: {meta}")));
        let mz = theme::Zustand::von(&mresp);
        let (mbg, _) = theme::knopf_farben(theme::Knopf::Still, mz);
        if let Some(bg) = mbg {
            p.rect_filled(mr, theme::ecke_m(), bg);
        }
        if mresp.clicked() {
            d.aktionen.push(Aktion::Einstellungen(Some(crate::einstellungen_dialog::Reiter::Audio)));
        }
        p.text(pos2(mr.min.x + theme::abstand::M, cy), Align2::LEFT_CENTER, &meta, theme::schrift(theme::FS_TEXT), if mz.hover || mz.gedrueckt { theme::t_2() } else { theme::t_3() });
        x = mr.max.x + theme::abstand::M;

        // Versionen und Sichern (schmaler Untertitel bei < 2050 px, damit rechts nichts kollidiert)
        let akt = d.sitzung.aktuelle_version();
        let ungesichert = d.ungespeichert;
        let (vt, vk) = match &akt {
            Some(v) => (format!("v{}", v.nummer), v.name.clone().unwrap_or_else(|| v.zusammenfassung.clone())),
            None => ("Neu".to_string(), "noch nicht gesichert".to_string()),
        };
        let max_zeichen = if schmal { 16 } else { 26 };
        let vk: String = if vk.chars().count() > max_zeichen { vk.chars().take(max_zeichen - 1).chain(std::iter::once('…')).collect() } else { vk };
        let segs = [
            Segment { icon: Some(Icon::History), text: Some(vt), klein: Some(vk), chevron: true, ..Default::default() },
            Segment { icon: Some(Icon::Save), text: Some("Sichern".into()), tipp: Some(format!("Version anlegen ({})", tasten::text(Taste::Sichern))), ..Default::default() },
        ];
        let (rs, grect) = malen::grp(ui, id.with("version"), pos2(x, cy), GrpArt::Normal, &segs);
        if ungesichert {
            // kleiner Punkt: es gibt Änderungen seit der letzten Version
            p.circle_filled(pos2(rs[1].rect.max.x - theme::abstand::S, rs[1].rect.min.y + theme::abstand::S), 3.0, theme::akzent());
        }
        if rs[1].clicked() {
            d.aktionen.push(Aktion::Sichern(None));
        }
        self.versionsmenue(&rs[0], d.sitzung, ungesichert, d.stand_gen, d.aktionen);
        let links_ende = grect.max.x + theme::abstand::L;

        // ---------- Mitte: Transport, LCD, Cycle/Metronom ----------
        let projekt = &mut d.sitzung.projekt;
        let st = d.status;
        let tp1 = [
            Segment::icon(Icon::Back).tipp(format!("Zum Anfang ({})", tasten::text(Taste::ZumAnfang))),
            Segment::icon(Icon::Rew).tipp(format!("Einen Takt zurück ({})", tasten::text(Taste::TaktZurueck))),
            Segment::icon(Icon::Fwd).tipp(format!("Einen Takt vor ({})", tasten::text(Taste::TaktVor))),
        ];
        let mut play = Segment::icon(Icon::Play).farbe(theme::green()).min_b(50.0).an(st.spielt && !st.nimmt_auf).tipp(format!("Abspielen ({})", tasten::text(Taste::PlayStop)));
        play.icon_groesse = Some(theme::ICON_L);
        play.an_flaeche = Some((theme::ctl_hi(), theme::green()));
        let mut rec = Segment::icon(Icon::Rec).farbe(theme::red()).an(st.nimmt_auf).tipp(format!("Aufnahme ({})", tasten::text(Taste::Aufnahme)));
        rec.an_flaeche = Some((theme::red(), theme::WEISS));
        let tp2 = [Segment::icon(Icon::Stop).tipp("Stop".to_string()), play, rec];
        let amber = Some((theme::akzent(), theme::akzent_text()));
        let tp3 = [
            Segment { icon: Some(Icon::Loop), an: projekt.loop_bereich.an, an_flaeche: amber, tipp: Some(format!("Cycle ({})", tasten::text(Taste::Cycle))), ..Default::default() },
            Segment { icon: Some(Icon::Metro), an: projekt.metronom.an, an_flaeche: amber, tipp: Some(format!("Metronom ({}), Rechtsklick: Einzähler und Lautstärke", tasten::text(Taste::Metronom))), ..Default::default() },
        ];
        let b1 = malen::grp_breite(&p, GrpArt::Transport, &tp1);
        let b2 = malen::grp_breite(&p, GrpArt::Transport, &tp2);
        let b3 = malen::grp_breite(&p, GrpArt::Transport, &tp3);
        let luecke = theme::abstand::M;
        // schmale Fenster (1920 Punkte auf HDMI-A-1): die Anzeige rückt enger zusammen, damit
        // Ausgangsschutz, Master-Pegel und CPU ohne Überlappung passen
        let lcd = Lcd::messen(&p, projekt, st, schmal);
        let gesamt = b1 + b2 + lcd.breite + b3 + 3.0 * luecke;
        // ---------- rechts ----------
        // Schneller Live-Umschalter Nacht-Alu / Alu-Hell ganz rechts (feste Breite 28 px, 0 Jitter)
        let thema_b = 28.0;
        let thema_r = malen::px_rect(
            Rect::from_min_size(pos2(rect.max.x - theme::abstand::XL - thema_b, cy - theme::H_M / 2.0), vec2(thema_b, theme::H_M)),
            ppp,
        );
        let thema_akt = theme::thema();
        let tresp = ui
            .interact(thema_r, id.with("thema"), Sense::click())
            .on_hover_text(format!("Oberfläche: {} (Klick wechselt zu {})", thema_akt.name(), thema_akt.umschalten().name()));
        tresp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Oberfläche: {}", thema_akt.name())));
        let (tbg, tfg) = theme::knopf_farben(theme::Knopf::Normal, theme::Zustand::von(&tresp));
        p.rect_filled(thema_r, theme::ecke_m(), tbg.unwrap_or(theme::ctl()));
        malen::rahmen(&p, thema_r, theme::CTL_RADIUS, theme::key_edge());
        // Geometrisches Kontrast-Symbol (halbierter Kreis: Nacht-Alu dunkel, Alu-Hell hell/orange)
        let mc = thema_r.center();
        let mr = 5.5;
        p.circle_stroke(mc, mr, egui::Stroke::new(1.3, tfg));
        let halb_rechts = thema_akt == theme::OberflaechenThema::AluHell;
        let mut pts = Vec::with_capacity(11);
        for i in 0..=10 {
            let a = (-90.0 + 180.0 * i as f32 / 10.0).to_radians();
            let dx = a.cos() * (mr - 0.6);
            let dy = a.sin() * (mr - 0.6);
            pts.push(pos2(mc.x + if halb_rechts { dx } else { -dx }, mc.y + dy));
        }
        p.add(egui::Shape::convex_polygon(
            pts,
            if halb_rechts { theme::akzent() } else { tfg },
            egui::Stroke::NONE,
        ));
        if tresp.clicked() {
            d.aktionen.push(Aktion::ThemaWechseln(thema_akt.umschalten()));
        }

        let rechts_ende = thema_r.min.x - theme::abstand::S;
        // CPU-Anzeige mit festem Platz, rechtsbündig: Die Zahlen wechseln ihre Breite und dürfen
        // die Kopfzeile nicht verschieben. Links der Mittelwert (Engine: etwa dreimal je Sekunde
        // ein neuer Wert), unten/rechts die Spitze, die 2 s stehen bleibt (OSY-90). Hier wird
        // nur gezeichnet, was die Engine liefert: kein zusätzliches Neuzeichnen.
        let st = d.status;
        let spitze = spitze_text(st.cpu_spitze);
        let cpu_kurz = cpu_matrix_text(st.cpu);
        let cpu_b = 76.0;
        // Aussetzer: Nach jedem neuen bleibt die Anzeige 3 s rot (man sieht, was man gehört hat)
        let gesamt_aussetzer = st.aussetzer as u64 + st.ueberlast as u64 + st.plugin_verpasst as u64;
        if self.aussetzer.is_some_and(|alt| gesamt_aussetzer > alt) {
            self.aussetzer_um = Some(std::time::Instant::now());
        }
        self.aussetzer = Some(gesamt_aussetzer);
        let frisch = self.aussetzer_um.is_some_and(|t| t.elapsed() < AUSSETZER_ROT);
        let mut rx = rechts_ende - cpu_b - theme::abstand::S;
        // Schmale Fenster (z. B. 1920 Punkte auf HDMI-A-1) oder ausgelöster Schutz: erst das Wort
        // „Ausgangsschutz“ weglassen (Schild und Grenze bleiben, Rest im Tooltip), dann den
        // Master-Pegel schmal zeichnen (Stevens Entscheidung 30.11.: nie ganz weglassen).
        let frei = rx - (links_ende + gesamt + theme::abstand::L);
        let wort_b = 46.0;
        let schutz_kompakt_b = 62.0;
        let ausgel = matches!(st.schutz, Schutz::Ausgeloest { .. });
        let (kompakt, pegel_b) = if ausgel {
            // Ausgelöstes rotes Banner braucht Platz: Pegel schmal, wenn der Raum eng ist
            let voll_pegel = theme::abstand::XL + PEGEL_BREIT + theme::abstand::XL + 300.0;
            (true, if frei >= voll_pegel { PEGEL_BREIT } else { PEGEL_SCHMAL })
        } else if kopf_kompakt {
            let (_, pb) = kopf_rechts_aufteilung(frei, schutz_kompakt_b, 0.0);
            (true, pb)
        } else {
            kopf_rechts_aufteilung(frei, schutz_kompakt_b, wort_b)
        };
        let r_gap = theme::abstand::M;
        // Rechte Master-/Schutz-/CPU-Anzeige in einheitlicher eingelassener OLED-/Dot-Matrix-Fassung
        let oled_mit_schutz = !ausgel && d.engine_fehler.is_none();
        let schutz_teil_b = if kompakt { schutz_kompakt_b } else { schutz_kompakt_b + wort_b };
        let oled_links = if oled_mit_schutz {
            rx - r_gap - pegel_b - r_gap - schutz_teil_b - theme::abstand::S
        } else {
            rx - r_gap - pegel_b - theme::abstand::S
        };
        let oled_r = Rect::from_min_max(pos2(oled_links, cy - 22.0), pos2(rechts_ende, cy + 22.0));
        let oled_innen = dotmatrix::fassung(&p, ui.ctx(), oled_r, 1.9);
        // Trennlinie zwischen Pegel und CPU im OLED-Statusdisplay
        malen::vlinie(&p, rx - r_gap * 0.5, oled_innen.min.y + 4.0, oled_innen.max.y - 4.0, theme::oled_bezel());
        // CPU als scharfe 5×7 Dot-Matrix oben + saubere Klein-Typo „CPU · max …“ darunter
        let cpu_bereich = Rect::from_min_max(pos2(rx, oled_innen.min.y), pos2(rechts_ende - theme::abstand::S, oled_innen.max.y));
        let cpu_led = if frisch {
            LedFarbe::Rot
        } else if st.cpu >= 75.0 {
            LedFarbe::Orange
        } else {
            LedFarbe::Weiss
        };
        let mut cpu_pinsel = MatrixPinsel::fuer_painter(&p, oled_innen, 1.9).mit_clip(cpu_bereich);
        cpu_pinsel.text(&cpu_kurz, pos2(cpu_bereich.center().x, cpu_bereich.min.y + 12.0), Align2::CENTER_CENTER, cpu_led, false);
        cpu_pinsel.zeichnen(&p);
        let cpu_sub = format!("CPU · {}", spitze.to_uppercase());
        p.text(
            pos2(cpu_bereich.center().x, cpu_bereich.max.y - 7.0),
            Align2::CENTER_CENTER,
            &cpu_sub,
            theme::schrift_semibold(theme::FS_MIKRO),
            if frisch { theme::DM_RED } else { theme::OLED_DIM },
        );
        let resp = ui.interact(cpu_bereich, id.with("cpu"), Sense::hover());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Status, true, "CPU-Auslastung"));
        resp.on_hover_ui(|ui| {
            ui.label(format!(
                "Auslastung des Audio-Threads in Prozent der Blockdauer ({} Samples).\nOben der Mittelwert, unten die höchste Auslastung eines Blocks in den letzten 2 Sekunden.",
                st.puffer
            ));
            ui.label(aussetzer_text(st));
        });
        rx -= r_gap + pegel_b;
        self.master_pegel(&p, pos2(rx, cy), d.status, ppp, pegel_b);
        if oled_mit_schutz {
            malen::vlinie(&p, rx - r_gap * 0.5, oled_innen.min.y + 4.0, oled_innen.max.y - 4.0, theme::oled_bezel());
        }
        rx -= r_gap;
        let max_schutz_b = (rx - (links_ende + gesamt + theme::abstand::L)).max(150.0);
        let schutz_links = self.schutz(ui, &p, rx, cy, d.status, d.engine_fehler, d.schutz_zaehler, d.aktionen, kompakt, max_schutz_b);
        let rechts_anfang = schutz_links.min(oled_r.min.x) - theme::abstand::L;

        let mut mx = ((links_ende + rechts_anfang) / 2.0 - gesamt / 2.0).clamp(links_ende, (rechts_anfang - gesamt).max(links_ende));
        let (r1, _) = malen::grp(ui, id.with("tp1"), pos2(mx, cy), GrpArt::Transport, &tp1);
        mx += b1 + luecke;
        let (r2, _) = malen::grp(ui, id.with("tp2"), pos2(mx, cy), GrpArt::Transport, &tp2);
        mx += b2 + luecke;
        self.lcd(ui, &p, &lcd, pos2(mx, cy), projekt, st, d.aktionen);
        mx += lcd.breite + luecke;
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

    #[allow(clippy::too_many_arguments)]
    fn projektmenue(&mut self, resp: &egui::Response, titel: &mut String, zuletzt: &[PathBuf], aktionen: &mut Vec<Aktion>, zeit: projektstand::Arbeitszeit, arbeitet: bool) {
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
                let naechstes = theme::thema().umschalten();
                if malen::menue_eintrag(ui, &format!("Oberfläche: {}", naechstes.name()), "", true).clicked() {
                    aktionen.push(Aktion::ThemaWechseln(naechstes));
                    ui.close();
                }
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
                let (er, _) = ui.allocate_exact_size(vec2(ui.available_width(), theme::H_M), Sense::hover());
                let r = malen::eingabefeld(ui, er.shrink2(vec2(theme::abstand::M, 0.0)), Id::unique("kopf-projektname"), t, "Projektname", theme::schrift(theme::FS_BASIS), false);
                if r.lost_focus() || r.changed() {
                    let neu = t.trim();
                    if !neu.is_empty() && neu != titel {
                        *titel = neu.to_string();
                    }
                }
                if r.lost_focus() {
                    self.titel = None;
                }
                projektmenue_zeit(ui, zeit, arbeitet);
                projektmenue_beenden(ui, aktionen);
            });
    }

    fn versionsmenue(
        &mut self,
        resp: &egui::Response,
        s: &mut Sitzung,
        ungesichert: bool,
        stand_gen: Option<u64>,
        aktionen: &mut Vec<Aktion>,
    ) {
        if self.oeffnen == Some("versionen") {
            self.oeffnen = None;
            egui::Popup::open_id(&resp.ctx, egui::Popup::default_response_id(resp));
        }
        egui::Popup::menu(resp)
            .frame(malen::menue_rahmen())
            .gap(theme::abstand::S)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_width(380.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                let aenderungen = if ungesichert { s.aenderungen_gecacht(stand_gen) } else { Vec::new() };
                if ungesichert {
                    malen::menue_titel(ui, "Ungesichert");
                    let liste = if aenderungen.is_empty() { vec!["Änderungen seit der letzten Version".to_string()] } else { aenderungen };
                    for a in liste.iter().take(8) {
                        ui.add_space(theme::abstand::XXS);
                        ui.horizontal(|ui| {
                            ui.add_space(theme::abstand::M);
                            ui.label(egui::RichText::new(a).font(theme::schrift(theme::FS_TEXT)).color(theme::t_2()));
                        });
                    }
                    ui.add_space(theme::abstand::S);
                    ui.horizontal(|ui| {
                        ui.add_space(theme::abstand::M);
                        let (er, _) = ui.allocate_exact_size(vec2(260.0, theme::H_M), Sense::hover());
                        let r = malen::eingabefeld(ui, er, Id::unique("kopf-versionsname"), &mut self.versionsname, "Name der Version (optional)", theme::schrift(theme::FS_BASIS), false);
                        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if malen::knopf(ui, "Sichern", true).clicked() || enter {
                            let n = self.versionsname.trim().to_string();
                            aktionen.push(Aktion::Sichern((!n.is_empty()).then_some(n)));
                            self.versionsname.clear();
                            ui.close();
                        }
                    });
                    ui.add_space(theme::abstand::XS);
                    malen::menue_trenner(ui);
                }
                malen::menue_titel(ui, "Versionen");
                let versionen = s.versionen();
                if versionen.is_empty() {
                    ui.horizontal(|ui| {
                        ui.add_space(theme::abstand::M);
                        ui.label(egui::RichText::new("Noch keine Version. „Sichern“ legt die erste an.").font(theme::schrift(theme::FS_TEXT)).color(theme::t_3()));
                    });
                    ui.add_space(theme::abstand::S);
                }
                let aktuell = versionen.first().map(|v| v.nummer);
                egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                    for v in versionen {
                        let ist_aktuell = Some(v.nummer) == aktuell;
                        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), if ist_aktuell { Sense::hover() } else { Sense::click() });
                        let p = ui.painter();
                        let z = theme::Zustand::von(&r).aus(ist_aktuell);
                        let (bg, _) = theme::knopf_farben(theme::Knopf::Still, z);
                        if let Some(bg) = bg {
                            p.rect_filled(rect, theme::ecke_m(), if z.gedrueckt { bg } else { theme::ctl_hover() });
                        }
                        let titel = v.name.clone().unwrap_or_else(|| v.zusammenfassung.clone());
                        p.text(pos2(rect.min.x + theme::abstand::M, rect.min.y + 14.0), Align2::LEFT_CENTER, format!("v{}", v.nummer), theme::schrift_semibold(theme::FS_BASIS), theme::t_hi());
                        let rechts_platz = if ist_aktuell { 58.0 } else if r.hovered() { 124.0 } else { theme::abstand::M };
                        widgets::text_gekuerzt(
                            p,
                            Rect::from_min_max(pos2(rect.min.x + 48.0, rect.min.y + theme::abstand::XS), pos2(rect.max.x - rechts_platz, rect.min.y + 24.0)),
                            Align2::LEFT_CENTER,
                            &titel,
                            theme::schrift_medium(theme::FS_BASIS),
                            if z.hover { theme::t_hi() } else { theme::t() },
                        );
                        let unter = if v.name.is_some() { format!("{} · {}", v.zeit, v.zusammenfassung) } else { v.zeit.clone() };
                        widgets::text_gekuerzt(
                            p,
                            Rect::from_min_max(pos2(rect.min.x + 48.0, rect.min.y + 24.0), pos2(rect.max.x - theme::abstand::M, rect.min.y + 40.0)),
                            Align2::LEFT_CENTER,
                            &unter,
                            theme::schrift(theme::FS_NEBEN),
                            theme::t_3(),
                        );
                        if ist_aktuell {
                            p.text(pos2(rect.max.x - theme::abstand::M, rect.min.y + 14.0), Align2::RIGHT_CENTER, "aktuell", theme::schrift(theme::FS_NEBEN), theme::t_3());
                        } else if r.hovered() {
                            let br = Rect::from_min_size(pos2(rect.max.x - 116.0 - theme::abstand::M, rect.min.y + theme::abstand::XS), vec2(116.0, theme::H_S));
                            p.rect_filled(br, theme::ecke_m(), if z.gedrueckt { theme::ctl_druck() } else { theme::ctl_hi() });
                            p.text(br.center(), Align2::CENTER_CENTER, "Wiederherstellen", theme::schrift_medium(theme::FS_TEXT), theme::t_hi());
                        }
                        if r.clicked() && !ist_aktuell {
                            aktionen.push(Aktion::VersionWiederherstellen(v.nummer));
                            ui.close();
                        }
                    }
                });
            });
    }

    fn master_pegel(&self, p: &egui::Painter, links: Pos2, st: &Status, ppp: f32, breite: f32) {
        // zwei 4-px-Balken im OLED-Statusdisplay, harte Farbgrenzen bezogen auf die ganze Breite
        let spitze = st.pegel.iter().find(|(i, _)| i == "master").map(|(_, l)| l.spitze).unwrap_or([0.0; 2]);
        let y0 = links.y - 13.0;
        for (k, s) in spitze.iter().enumerate() {
            let r = malen::px_rect(Rect::from_min_size(pos2(links.x, y0 + k as f32 * (theme::abstand::XS + theme::abstand::XXS)), vec2(breite, theme::abstand::XS)), ppp);
            p.rect_filled(r, theme::ecke_s(), theme::DM_OFF);
            let db = if *s > 0.0 { 20.0 * s.log10() } else { -100.0 };
            let anteil = ((db + 60.0) / 60.0).clamp(0.0, 1.0);
            let teile = [(0.0, 0.74, theme::green()), (0.74, 0.90, theme::yellow()), (0.90, 1.0, theme::red())];
            for (a, b, c) in teile {
                if anteil > a {
                    let e = anteil.min(b);
                    let fr = malen::px_rect(Rect::from_min_max(pos2(r.min.x + breite * a, r.min.y), pos2(r.min.x + breite * e, r.max.y)), ppp);
                    p.rect_filled(fr, 0.0, c);
                }
            }
        }
        let ly = links.y + 10.0;
        let lufs_val = if st.lufs_integriert.is_finite() && st.lufs_integriert > -70.0 {
            theme::zahl(st.lufs_integriert as f64, 1)
        } else {
            "--,-".into()
        };
        if breite >= PEGEL_BREIT {
            p.text(pos2(links.x, ly), Align2::LEFT_CENTER, "LUFS", theme::schrift_semibold(theme::FS_MIKRO), theme::OLED_DIM);
        }
        let clip_r = Rect::from_min_max(pos2(links.x, links.y), pos2(links.x + breite, links.y + 20.0));
        let mut pinsel = MatrixPinsel::fuer_painter(p, clip_r, 1.5);
        pinsel.text(&lufs_val, pos2(links.x + breite, ly), Align2::RIGHT_CENTER, LedFarbe::Weiss, false);
        pinsel.zeichnen(p);
    }

    /// Ausgangsschutz rechts oben. Liefert die linke Kante. Ausgelöst: rote Fläche mit Grund
    /// und Knopf „Freigeben“ (unübersehbar), begrenzt auf `max_b`, damit Transport nie überdeckt wird.
    #[allow(clippy::too_many_arguments)]
    fn schutz(&self, ui: &mut egui::Ui, p: &egui::Painter, rechts: f32, cy: f32, st: &Status, engine_fehler: Option<&str>, zaehler: u32, aktionen: &mut Vec<Aktion>, kompakt: bool, max_b: f32) -> f32 {
        let id = Id::unique("kopf-schutz");
        let ppp = p.pixels_per_point();
        if let Schutz::Ausgeloest { grund } = &st.schutz {
            let knopf = "Freigeben";
            let fb = (malen::textbreite(p, knopf, theme::schrift_semibold(theme::FS_TEXT)) + 2.0 * theme::abstand::M).round();
            let titel_lang = "Ausgang stumm";
            let titel_kurz = "Stumm";
            let tb_lang = malen::textbreite(p, titel_lang, theme::schrift_semibold(theme::FS_BASIS));
            let fest_lang = theme::abstand::M + theme::ICON_L + theme::abstand::S + tb_lang + theme::abstand::M + fb + theme::abstand::XS;
            let (titel, tb) = if fest_lang + 48.0 <= max_b {
                (titel_lang, tb_lang)
            } else {
                (titel_kurz, malen::textbreite(p, titel_kurz, theme::schrift_semibold(theme::FS_BASIS)))
            };
            let fest = theme::abstand::M + theme::ICON_L + theme::abstand::S + tb + theme::abstand::M + fb + theme::abstand::XS;
            let gb_voll = malen::textbreite(p, grund, theme::schrift(theme::FS_TEXT)).min(240.0);
            let gb = gb_voll.min((max_b - fest - theme::abstand::M).max(0.0));
            let mit_grund = gb >= 36.0;
            let b = (fest + if mit_grund { theme::abstand::M + gb } else { 0.0 }).min(max_b);
            let r = malen::px_rect(Rect::from_min_size(pos2(rechts - b, cy - theme::H_L / 2.0), vec2(b, theme::H_L)), ppp);
            p.rect_filled(r, theme::ecke_m(), theme::red());
            let mut x = r.min.x + theme::abstand::M;
            malen::icon(p, Icon::Warnung, pos2(x + theme::ICON_L / 2.0, cy), theme::ICON_L, theme::WEISS);
            x += theme::ICON_L + theme::abstand::S;
            p.text(pos2(x, cy), Align2::LEFT_CENTER, titel, theme::schrift_semibold(theme::FS_BASIS), theme::WEISS);
            x += tb + theme::abstand::M;
            let br = malen::px_rect(Rect::from_min_size(pos2(r.max.x - theme::abstand::XS - fb, cy - theme::H_S / 2.0), vec2(fb, theme::H_S)), ppp);
            if mit_grund {
                let gr = Rect::from_min_max(pos2(x, r.min.y), pos2((br.min.x - theme::abstand::M).max(x), r.max.y));
                widgets::text_gekuerzt(p, gr, Align2::LEFT_CENTER, grund, theme::schrift(theme::FS_TEXT), theme::SCHUTZ_TEXT);
            }
            let resp = ui.interact(br, id.with("frei"), Sense::click()).on_hover_text(format!("Ausgang wieder freigeben ({grund})"));
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Ausgang freigeben"));
            let bg = theme::farbe_im_zustand(theme::SCHUTZ_KNOPF, theme::Zustand::von(&resp));
            p.rect_filled(br, theme::ecke_m(), bg);
            p.text(br.center(), Align2::CENTER_CENTER, knopf, theme::schrift_semibold(theme::FS_TEXT), theme::WEISS);
            if resp.clicked() {
                aktionen.push(Aktion::Engine(Befehl::SchutzZuruecksetzen));
            }
            // ganzer roter Balken zeigt den vollen Grund im Tooltip
            ui.interact(Rect::from_min_max(r.min, pos2(br.min.x, r.max.y)), id.with("grund-tipp"), Sense::hover())
                .on_hover_text(format!("Ausgangsschutz ausgelöst: {grund}"));
            return r.min.x;
        }
        if let Some(f) = engine_fehler {
            let t = "Kein Audio";
            let tb = malen::textbreite(p, t, theme::schrift(theme::FS_BASIS));
            let x = rechts - tb - theme::ICON_L - theme::abstand::M;
            let r = malen::px_rect(Rect::from_min_max(pos2(x - theme::abstand::S, cy - theme::H_M / 2.0), pos2(rechts + theme::abstand::S, cy + theme::H_M / 2.0)), ppp);
            let resp = ui.interact(r, id.with("fehler"), Sense::click()).on_hover_text(format!("{f}\nKlicken: erneut verbinden"));
            let (bg, _) = theme::knopf_farben(theme::Knopf::Still, theme::Zustand::von(&resp));
            if let Some(bg) = bg {
                p.rect_filled(r, theme::ecke_m(), bg);
            }
            malen::icon(p, Icon::Warnung, pos2(x + theme::ICON_L / 2.0, cy), theme::ICON_L, theme::akzent());
            p.text(pos2(x + theme::ICON_L + theme::abstand::M, cy), Align2::LEFT_CENTER, t, theme::schrift(theme::FS_BASIS), theme::t());
            if resp.clicked() {
                aktionen.push(Aktion::EngineNeuStarten);
            }
            return x;
        }
        // Grenze kommt von der Engine (Standard +18 dBFS, in den Einstellungen anpassbar)
        let grenze = if st.abtastrate > 0 { st.schutz_grenze_db } else { osynth_engine::SCHUTZ_GRENZE_STANDARD_DB };
        let klein_s = format!("{}{} dBFS", if grenze > 0.0 { "+" } else { "" }, theme::zahl(grenze, 0));
        let dm_wert = format!("{}{}", if grenze > 0.0 { "+" } else { "" }, theme::zahl(grenze, 0));
        let teil_b = if kompakt { 62.0 } else { 108.0 };
        let x = rechts - teil_b;
        let bereich = Rect::from_min_max(pos2(x, cy - 20.0), pos2(rechts, cy + 20.0));
        // Oben: Schild + Grenze in 5×7 Dot-Matrix, darunter klare Klein-Typo „SCHUTZ“
        let schild_x = bereich.min.x + theme::ICON_M * 0.5 + 2.0;
        malen::icon(p, Icon::Shield, pos2(schild_x, cy - 6.0), theme::ICON_M, theme::DM_GREEN);
        let mut sp = MatrixPinsel::fuer_painter(p, bereich, 1.9);
        let dm_text = if kompakt { dm_wert } else { format!("{dm_wert} dB") };
        sp.text(&dm_text, pos2(bereich.max.x - 2.0, cy - 6.0), Align2::RIGHT_CENTER, LedFarbe::Gruen, false);
        sp.zeichnen(p);
        let etikett = if kompakt { "SCHUTZ" } else { "AUSGANGSSCHUTZ" };
        malen::text_gesperrt(
            p,
            pos2(bereich.center().x, cy + 11.0),
            Align2::CENTER_CENTER,
            etikett,
            theme::schrift_semibold(theme::FS_MIKRO),
            theme::OLED_DIM,
            0.6,
        );
        ui.interact(bereich, id.with("bereit"), Sense::hover())
            .on_hover_text(format!("Ausgangsschutz bereit: schaltet bei Pegeln über {klein_s}, NaN oder Inf sofort stumm.\nSeit Programmstart ausgelöst: {} ×", zaehler.max(st.schutz_ausloesungen)));
        x
    }

    #[allow(clippy::too_many_arguments)]
    fn lcd(&mut self, ui: &mut egui::Ui, p: &egui::Painter, l: &Lcd, links: Pos2, projekt: &mut osynth_modell::Projekt, st: &Status, aktionen: &mut Vec<Aktion>) {
        let ppp = p.pixels_per_point();
        let karte_vorher = projekt.zeitkarte();
        let r = malen::px_rect(Rect::from_min_size(pos2(links.x, links.y - 22.0), vec2(l.breite, 44.0)), ppp);
        let innen = dotmatrix::fassung(p, ui.ctx(), r, l.pitch);
        let wert_y = innen.min.y + 13.0;
        let etikett_y = innen.max.y - 7.0;
        // Alle leuchtenden LEDs des Haupt-LCDs phasengleich in genau 1 Mesh (1 Draw-Call)
        let mut pinsel = MatrixPinsel::fuer_painter(p, innen, l.pitch);
        let mut x = r.min.x;
        for (bi, block) in l.bloecke.iter().enumerate() {
            if bi > 0 {
                malen::vlinie(p, x, innen.min.y + 4.0, innen.max.y - 4.0, theme::oled_bezel());
            }
            let mut cx = x + l.rand / 2.0;
            for (zi, z) in block.zellen.iter().enumerate() {
                let mitte = cx + z.breite / 2.0;
                let feld = match bi {
                    0 => Some(Feld::Position),
                    2 => Some(Feld::Tempo),
                    3 => Some(Feld::Taktart),
                    5 => Some(Feld::Varispeed),
                    _ => None,
                };
                let zr = Rect::from_min_max(pos2(cx - theme::abstand::XS, r.min.y), pos2(cx + z.breite + theme::abstand::XS, r.max.y));
                let interaktiv = bi != 1;
                if interaktiv && ui.rect_contains_pointer(zr) && self.bearbeiten.is_none() {
                    let hr = malen::px_rect(zr.shrink2(vec2(1.0, theme::abstand::XS)), ppp);
                    p.rect_filled(hr, theme::ecke_s(), theme::OLED_GLAS);
                }
                let bearbeitet = matches!(&self.bearbeiten, Some((f, _, _)) if Some(*f) == feld && (feld != Some(Feld::Position) || zi == 0));
                if bearbeitet {
                    let (f, puffer, neu) = self.bearbeiten.as_mut().unwrap();
                    let f = *f;
                    let breite = if f == Feld::Position { block.breite - theme::abstand::XXL } else { z.breite + theme::abstand::XXL };
                    let er = Rect::from_min_size(pos2(if f == Feld::Position { x + theme::abstand::L } else { mitte - breite / 2.0 }, innen.min.y + 2.0), vec2(breite, 22.0));
                    p.rect_filled(er, theme::ecke_m(), theme::oled());
                    malen::rahmen(p, er, theme::RADIUS_M, theme::akzent());
                    let te = egui::TextEdit::singleline(puffer)
                        .font(theme::schrift_medium(theme::FS_TITEL))
                        .align(egui::Align2::CENTER_CENTER)
                        .frame(egui::Frame::NONE)
                        .text_color(theme::OLED_TEXT)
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
                    pinsel.text(&z.wert, pos2(mitte, wert_y), Align2::CENTER_CENTER, z.led, false);
                }
                // Unter-Beschriftungen als gestochen scharfe Klein-Typo direkt darunter (optimale Lesbarkeit)
                malen::text_gesperrt(p, pos2(mitte, etikett_y), Align2::CENTER_CENTER, &z.etikett, theme::schrift_semibold(theme::FS_MIKRO), theme::OLED_DIM, 0.7);
                // Bedienung
                let zid = Id::unique(("lcd", bi, zi));
                match bi {
                    0 => {
                        let resp = ui.interact(zr, zid, Sense::click()).on_hover_text("Doppelklick: Position eingeben");
                        if resp.double_clicked() {
                            let tp = raster::takt_position(st.position, &projekt.zeitkarte());
                            self.bearbeiten = Some((Feld::Position, format!("{} {} {} {}", tp.takt, tp.schlag, tp.teil, tp.tick), true));
                        }
                    }
                    2 | 3 => {
                        let ist_tempo = bi == 2;
                        let tipp = if ist_tempo {
                            "Tempo an der Abspielposition. Ziehen: ändern (Umschalt fein), Doppelklick: eingeben"
                        } else {
                            "Taktart an der Abspielposition. Links ziehen: Zähler, rechts ziehen: Nenner, Doppelklick: eingeben"
                        };
                        let resp = ui.interact(zr, zid, Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::ResizeVertical).on_hover_text(tipp);
                        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, if ist_tempo { "Tempo" } else { "Taktart" }));
                        if resp.drag_started() {
                            self.zieh_rest = 0.0;
                            // Taktart: links vom Schrägstrich der Zähler, rechts der Nenner (OSY-23)
                            self.zieh_nenner = !ist_tempo && resp.interact_pointer_pos().is_some_and(|m| m.x > mitte);
                        }
                        if resp.dragged() {
                            let fein = ui.input(|i| i.modifiers.shift);
                            let dy = resp.drag_delta().y;
                            if dy.is_finite() {
                                if !self.zieh_rest.is_finite() {
                                    self.zieh_rest = 0.0;
                                }
                                self.zieh_rest -= dy;
                                let schritt = if ist_tempo { if fein { 10.0 } else { 3.0 } } else { 8.0 };
                                let n = (self.zieh_rest / schritt).trunc().clamp(-200.0, 200.0) as i32;
                                if n != 0 {
                                    self.zieh_rest -= n as f32 * schritt;
                                    let s = n.signum();
                                    for _ in 0..n.unsigned_abs() {
                                        if ist_tempo {
                                            let d = if fein { 0.1 } else { 1.0 };
                                            let alt = zeitfeld::tempo_wert(projekt, st.position);
                                            zeitfeld::tempo_setzen(projekt, st.position, ((alt + s as f64 * d) * 100.0).round().clamp(2000.0, 40000.0) / 100.0);
                                        } else {
                                            let alt = projekt.zeitkarte().taktart_bei(st.position.max(0.0));
                                            zeitfeld::taktart_setzen(projekt, st.position, zeitfeld::taktart_schritt(alt, self.zieh_nenner, s));
                                        }
                                    }
                                }
                            }
                        }
                        if resp.double_clicked() {
                            let zk = projekt.zeitkarte();
                            let ta = zk.taktart_bei(st.position.max(0.0));
                            let t = if ist_tempo { tempo_text(zeitfeld::tempo_wert(projekt, st.position)) } else { format!("{}/{}", ta.zaehler, ta.nenner) };
                            self.bearbeiten = Some((if ist_tempo { Feld::Tempo } else { Feld::Taktart }, t, true));
                        }
                    }
                    5 => self.varispeed(ui, zr, zid, projekt, st),
                    4 => {
                        let resp = ui.interact(zr, zid, Sense::click());
                        egui::Popup::menu(&resp).frame(malen::menue_rahmen()).gap(theme::abstand::S).show(|ui| {
                            ui.spacing_mut().item_spacing = vec2(theme::abstand::XXS, theme::abstand::XXS);
                            for moll in [false, true] {
                                malen::menue_titel(ui, if moll { "Moll" } else { "Dur" });
                                ui.horizontal_wrapped(|ui| {
                                    ui.set_max_width(6.0 * 50.0);
                                    for t in if moll { MOLL } else { DUR } {
                                        let anzeige = format!("{t}-{}", if moll { "Moll" } else { "Dur" });
                                        let (rr, rs) = ui.allocate_exact_size(vec2(48.0, theme::H_S), Sense::click());
                                        let an = projekt.tonart.as_deref() == Some(anzeige.as_str());
                                        let (bg, fg) = theme::knopf_farben(theme::Knopf::Still, theme::Zustand::von(&rs).an(an));
                                        if let Some(bg) = bg {
                                            ui.painter().rect_filled(rr, theme::ecke_m(), bg);
                                        }
                                        ui.painter().text(rr.center(), Align2::CENTER_CENTER, t, theme::schrift_medium(theme::FS_TEXT), fg);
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
        pinsel.zeichnen(p);
        // Logic: Clips, die in Echtzeit laufen, behalten bei einer Tempoänderung ihre Dauer
        zeitfeld::clips_nachfuehren(projekt, &karte_vorher);
    }
}


struct Zelle {
    wert: String,
    etikett: String,
    breite: f32,
    led: LedFarbe,
}

struct Block {
    zellen: Vec<Zelle>,
    abstand: f32,
    breite: f32,
}

struct Lcd {
    bloecke: Vec<Block>,
    breite: f32,
    /// Einheitlicher LED-Zellabstand des gesamten Haupt-Displays
    pitch: f32,
    /// Rand eines Blocks links und rechts zusammen
    rand: f32,
}

impl Lcd {
    fn messen(p: &egui::Painter, projekt: &osynth_modell::Projekt, st: &Status, eng: bool) -> Lcd {
        // Position, Zeit, Tempo, Taktart, Tonart und Varispeed an der Abspielposition (OSY-23)
        let ppp = p.pixels_per_point();
        let zk = projekt.zeitkarte();
        let tp = raster::takt_position(st.position, &zk);
        let hier = st.position.max(0.0);
        let taktart = zk.taktart_bei(hier);
        // Einheitliches physisches LED-Raster für alle 6 Blöcke (1,0× wie 1,7× DP-2 ohne Moiré)
        let pitch_wunsch = if eng { 1.85 } else { 2.12 };
        let (pitch_q, dot_q) = dotmatrix::raster_einrasten(pitch_wunsch, ppp);
        let zelle = |wert: String, etikett: &str, muster: &str, led: LedFarbe| {
            let mb = dotmatrix::text_breite_raster(muster, pitch_q, dot_q, false);
            let wb = dotmatrix::text_breite_raster(&wert, pitch_q, dot_q, false);
            let eb = malen::textbreite(p, &etikett.to_uppercase(), theme::schrift_semibold(theme::FS_MIKRO)) + 0.7 * etikett.len() as f32;
            Zelle { wert, etikett: etikett.to_uppercase(), breite: mb.max(wb).max(eb).ceil() + 2.0, led }
        };
        let pos_led = if st.nimmt_auf { LedFarbe::Rot } else { LedFarbe::Weiss };
        // Feste Musterbreiten und reine 5×7-Großbuchstaben (z. B. FIS-MOLL), damit nichts
        // klebt, überlappt oder beim Abspielen springt
        let pos = vec![
            zelle(tp.takt.to_string(), "Takt", "000", pos_led),
            zelle(tp.schlag.to_string(), "Schlag", "00", pos_led),
            zelle(tp.teil.to_string(), "Teil", "00", pos_led),
            zelle(tp.tick.to_string(), "Tick", "000", pos_led),
        ];
        let zeit = vec![zelle(raster::zeit_text(zk.sekunde(st.position)), "Zeit", "0:00:00,000", LedFarbe::Weiss)];
        let bpm = vec![zelle(tempo_text((zk.tempo_bei(hier) * 10.0).round() / 10.0), "BPM", "000,0", LedFarbe::Orange)];
        let takt_art = vec![zelle(format!("{}/{}", taktart.zaehler, taktart.nenner), "Taktart", "12/8", LedFarbe::Weiss)];
        let tonart_wert = projekt.tonart.as_deref().map(str::to_uppercase).unwrap_or_else(|| "–".into());
        let tonart = vec![zelle(tonart_wert, "Tonart", "FIS-MOLL", LedFarbe::Weiss)];
        let varispeed = {
            let v = &projekt.varispeed;
            let (wert, led) = if v.an {
                (zeitfeld::varispeed_text(v, zk.tempo_bei(hier)).to_uppercase(), LedFarbe::Orange)
            } else {
                ("AUS".to_string(), LedFarbe::Gedimmt)
            };
            vec![zelle(wert, "Varispeed", "+12,00 HT", led)]
        };
        let rand = if eng { 14.0 } else { 18.0 };
        let pos_abstand = if eng { 6.0 } else { 8.0 };
        let mut bloecke = Vec::with_capacity(6);
        for (i, zellen) in [pos, zeit, bpm, takt_art, tonart, varispeed].into_iter().enumerate() {
            let abstand = if i == 0 { pos_abstand } else { 0.0 };
            let inhalt: f32 = zellen.iter().map(|z| z.breite).sum::<f32>() + abstand * (zellen.len().saturating_sub(1)) as f32;
            bloecke.push(Block { breite: inhalt + rand, zellen, abstand });
        }
        let breite = bloecke.iter().map(|b| b.breite).sum();
        Lcd { bloecke, breite, pitch: pitch_wunsch, rand }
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
#[allow(dead_code)]
fn cpu_text(cpu: f32) -> String {
    let c = cpu.round();
    if !c.is_finite() || c < 0.0 { "CPU – %".into() } else if c > 100.0 { "CPU >100 %".into() } else { format!("CPU {} %", c as i32) }
}

/// Kompakter Dot-Matrix-Text der CPU-Anzeige im OLED-Statusdisplay.
fn cpu_matrix_text(cpu: f32) -> String {
    let c = cpu.round();
    if !c.is_finite() || c < 0.0 { "--%".into() } else if c > 100.0 { ">100%".into() } else { format!("{}%", c as i32) }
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
                    kopf.zeichnen(ui, r, KopfDaten { ungespeichert: s.ungespeichert(), stand_gen: None, sitzung: &mut s, status: &st, engine_fehler: None, zuletzt: &[], aktionen: &mut aktionen, schutz_zaehler: 0 });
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

    #[test]
    fn kopfzeile_ohne_ueberlappung_bei_schutz_und_hdmi() {
        let tmp = tempfile::tempdir().unwrap();
        for (breite, schutz) in [
            (2259.0f32, Schutz::Bereit),
            (1920.0, Schutz::Bereit),
            (2259.0, Schutz::Ausgeloest { grund: "NaN von Serum 2 auf Bass".into() }),
            (1920.0, Schutz::Ausgeloest { grund: "NaN von Serum 2 auf Bass".into() }),
        ] {
            let ordner = tmp.path().join(format!("p-{breite}-{}", matches!(schutz, Schutz::Ausgeloest { .. })));
            let mut s = Sitzung::neu(&ordner, "Nachtfahrt").unwrap();
            let st = Status { schutz: schutz.clone(), schutz_grenze_db: osynth_engine::SCHUTZ_GRENZE_STANDARD_DB, abtastrate: 48_000, puffer: 256, ..Default::default() };
            let mut kopf = Kopf::default();
            let mut h = Harness::builder().with_size(egui::vec2(breite, 56.0)).build_ui(|ui| {
                crate::theme::einrichten(ui.ctx());
                let mut aktionen = Vec::new();
                let r = ui.max_rect();
                kopf.zeichnen(ui, r, KopfDaten { ungespeichert: s.ungespeichert(), stand_gen: None, sitzung: &mut s, status: &st, engine_fehler: None, zuletzt: &[], aktionen: &mut aktionen, schutz_zaehler: 0 });
            });
            h.run_steps(2);
            let metro = h.query_all_by_label_contains("Metronom").next().expect("Metronom fehlt").rect();
            if matches!(schutz, Schutz::Ausgeloest { .. }) {
                let frei = h.query_all_by_label("Ausgang freigeben").next().expect("Freigeben fehlt").rect();
                assert!(metro.max.x <= frei.min.x, "Metronom ({metro:?}) überlappt Freigeben ({frei:?}) bei {breite}");
            }
            let cpu = h.query_all_by_label("CPU-Auslastung").next().expect("CPU fehlt").rect();
            assert!(metro.max.x < cpu.min.x, "Metronom überlappt CPU bei {breite}");
        }
    }

    #[test]
    fn kopfzeile_springt_nicht_bei_tempo_und_varispeed() {
        let tmp = tempfile::tempdir().unwrap();
        let ordner = tmp.path().join("p-lcd-fest");
        let mut s = Sitzung::neu(&ordner, "Nachtfahrt").unwrap();
        let st = Status { abtastrate: 48_000, puffer: 256, ..Default::default() };
        let mut lagen = Vec::new();
        for (tempo, vs_an, vs_pct) in [(98.0, false, 0.0), (128.5, true, 6.0), (140.0, true, -25.0)] {
            s.projekt.tempo = tempo;
            s.projekt.varispeed.an = vs_an;
            s.projekt.varispeed.prozent = vs_pct;
            let mut kopf = Kopf::default();
            let mut h = Harness::builder().with_size(egui::vec2(2259.0, 56.0)).build_ui(|ui| {
                crate::theme::einrichten(ui.ctx());
                let mut aktionen = Vec::new();
                let r = ui.max_rect();
                kopf.zeichnen(ui, r, KopfDaten { ungespeichert: s.ungespeichert(), stand_gen: None, sitzung: &mut s, status: &st, engine_fehler: None, zuletzt: &[], aktionen: &mut aktionen, schutz_zaehler: 0 });
            });
            h.run_steps(2);
            let metro = h.query_all_by_label_contains("Metronom").next().unwrap().rect();
            lagen.push(metro);
        }
        assert_eq!(lagen[0], lagen[1], "Transport/LCD springt beim Einschalten von Varispeed");
        assert_eq!(lagen[1], lagen[2], "Transport/LCD springt beim Ändern von Tempo/Varispeed");
    }
}
