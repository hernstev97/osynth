//! Bilder der Multiband-Dynamik im Aussehen ihres Vorbilds (OSY-61, Auftrag 0291, Paket UI-MB),
//! ohne Fenster und nie hörbar: Spektrum, Pegel und Regelung kommen aus erzeugtem Material,
//! nicht aus der Engine.
//!
//! Szenen mit dem Fenster allein (Breite × Höhe ist die Fenstergröße; die mittlere Größe des
//! Vorbilds ist 900 × 584):
//! `mb-leer` (neu eingefügt), `mb-drei` (drei Bänder, nichts gewählt), `mb-band` (Band gewählt,
//! Bedienfeld), `mb-experte` (Expertenteil offen, freie Erkennung mit Linie und Griffen),
//! `mb-luecke` (Bänder mit Lücke, zwei teilen eine Grenze), `mb-regelung` (laufende Regelung:
//! Summenkurve zwischen Pegel- und Bereichskurve, Pegelring, Pegelanzeige), `mb-ueber` (Maus
//! über einem Band: S, M, Flankenknöpfe, Bereichslinie, `+`), `mb-teilen` (Maus an einer
//! gemeinsamen Grenze: Teilen und Lösen), `mb-mehrere` (zwei Bänder gewählt), `mb-analyzer`
//! (Analyzer-Feld offen), `mb-ausgang` (Ausgangsfeld offen), `mb-kontext` (Rechtsklick-Menü
//! eines Bands), `mb-umgangen`, `mb-sechs` (alle sechs Bänder aneinander), `mb-ohne-platz` (ein
//! Band ohne Platz als Punkt mit Hinweis), `mb-minimal` (Modus „Minimal“: der Flankenknopf zeigt
//! die Stufe, die gerechnet wird), `mb-vorlage` (Menü der Bandeinstellungen mit benannten
//! Vorlagen), `mb-vorbild`
//! (derselbe Zustand wie die große Herstelleransicht des Vorbilds, für den Vergleich
//! nebeneinander), `mb-vorbild-band` (wie die Handbuchabbildung des Bedienfelds).
//!
//! Szenen mit der ganzen App (Breite × Höhe ist der Monitor; Demo „Nachtfahrt“): `mb-app`
//! (Fenster über dem Arrangement, Band gewählt), `mb-app-kette` (Kurzfassung in der
//! Geräte-Kette).
use crate::kanal_eq::{Zufall, form_mischung, signal};
use eframe::egui::{self, Event, Modifiers, PointerButton, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::app::App;
use osynth::eigen::{self, multiband, vorbild};
use osynth::theme;
use osynth_geraete::multiband::kurve_db;
use osynth_geraete::{AbgriffOrt, Geteilt};
use osynth_modell::*;
use std::sync::Arc;
use std::sync::atomic::Ordering;

pub fn dabei(szene: &str) -> bool {
    szene.starts_with("mb-")
}

pub fn app_szene(szene: &str) -> bool {
    szene.starts_with("mb-app")
}

// ---------------------------------------------------------------------------
// Einstellungen
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn band(m: &mut MbEinstellung, platz: u8, von: f64, bis: f64, pegel: f64, bereich: f64, flanken: (f64, f64)) -> &mut MbBand {
    let mut b = MbBand::neu(platz, von, bis);
    (b.pegel_db, b.bereich_db, b.flanke_unten, b.flanke_oben) = (pegel, bereich, flanken.0, flanken.1);
    m.baender.push(b);
    m.baender.sort_by_key(|b| b.platz);
    m.band_mut(platz).unwrap()
}

/// Drei Bänder: Bass bis 120 Hz, schmales Band in den unteren Mitten, breites Band in den Höhen.
pub fn drei() -> MbEinstellung {
    let mut m = MbEinstellung::default();
    band(&mut m, 0, 30.0, 121.0, 0.0, -12.0, (24.0, 12.0)).schwelle_db = -30.0;
    band(&mut m, 1, 398.0, 810.0, 0.0, -10.0, (24.0, 24.0)).schwelle_db = -14.0;
    let b = band(&mut m, 2, 1518.0, 9165.0, -4.5, 7.6, (6.0, 36.0));
    b.art = MbArt::Expansion;
    b.schwelle_db = -36.0;
    m
}

/// Der Zustand der großen Herstelleransicht des Vorbilds: wie [`drei`], das mittlere Band mit
/// freier Erkennung von 160 bis 780 Hz und den Reglerstellungen des Bilds.
pub fn wie_vorbild() -> MbEinstellung {
    let mut m = drei();
    let b = m.band_mut(1).unwrap();
    b.sc_frei = true;
    (b.sc_von_hz, b.sc_bis_hz) = (160.0, 778.0);
    (b.attack, b.release, b.ratio, b.knie_db, b.lookahead_ms) = (0.08, 0.72, 4.0, 24.0, 0.0);
    m
}

/// Mit Lücke: zwei Bänder teilen eine Grenze, das dritte steht frei.
fn mit_luecke() -> MbEinstellung {
    let mut m = MbEinstellung::default();
    band(&mut m, 0, 60.0, 250.0, 2.0, -8.0, (24.0, 24.0));
    band(&mut m, 1, 250.0, 1200.0, -3.0, -6.0, (24.0, 18.0));
    band(&mut m, 2, 3500.0, 12_000.0, 0.0, 9.0, (12.0, 48.0)).art = MbArt::Expansion;
    m
}

/// Alle sechs Bänder aneinander, über das ganze Spektrum.
fn sechs() -> MbEinstellung {
    let mut m = MbEinstellung::default();
    let grenzen = [30.0, 90.0, 260.0, 800.0, 2400.0, 7000.0, 30_000.0];
    for i in 0..6 {
        band(&mut m, i as u8, grenzen[i], grenzen[i + 1], [1.5, -2.0, 0.0, 2.5, -1.0, 3.0][i], [-8.0, -6.0, 6.0, -9.0, -5.0, -7.0][i], (24.0, 24.0));
    }
    m
}

// ---------------------------------------------------------------------------
// Erzeugtes Material (statt Ton aus der Engine)
// ---------------------------------------------------------------------------

pub fn geteilt_fuer(m: &MbEinstellung) -> Arc<Geteilt> {
    Geteilt::neu(&EigenGeraet::Multiband(m.clone()))
}

/// Regelung im Augenblick je Platz für die Bilder: ein fester Anteil des Bereichs.
fn regelung(m: &MbEinstellung, anteil: f64) -> [f64; MB_BAENDER] {
    let mut d = [0.0; MB_BAENDER];
    for b in &m.baender {
        d[b.platz as usize] = b.bereich_db * anteil * [0.33, 0.6, 0.8, 0.5, 0.7, 0.4][b.platz as usize];
    }
    d
}

/// Ein Bild lang „Ton“: Abgriffe vor und nach der Bearbeitung und der Sidechain füllen, Pegel
/// und Regelung je Band setzen.
pub fn material(t: &Geteilt, m: &MbEinstellung, z: &mut Zufall, anteil: f64) {
    let az = &t.anzeige;
    az.abtastrate.store(48_000, Ordering::Relaxed);
    az.sidechain_da.store(false, Ordering::Relaxed);
    az.bloecke.fetch_add(1, Ordering::Relaxed);
    let d = regelung(m, anteil);
    let mut g = [0.0; MB_BAENDER];
    for b in &m.baender {
        let i = b.platz as usize;
        let a = &az.multiband.band[i];
        a.aktiv.store(true, Ordering::Relaxed);
        a.gain_db[0].setzen(d[i] as f32);
        a.gain_db[1].setzen(d[i] as f32);
        a.detektor_db.setzen((b.schwelle_db + 6.0) as f32);
        a.detektor_max_db.setzen((b.schwelle_db + 6.0) as f32);
        g[i] = if b.an { m.mix * (b.pegel_db + d[i]) } else { 0.0 };
    }
    let mut seed = Zufall(z.0);
    let vor = signal(z, 12.0, form_mischung);
    // dasselbe Material (gleiche Zufallsfolge) durch die Kurve des Geräts
    let nach = signal(&mut seed, 12.0, |f| form_mischung(f) + kurve_db(m, &g, f as f64) as f32);
    az.abgriff(AbgriffOrt::Vor).schreiben(&vor, &vor);
    az.abgriff(AbgriffOrt::Nach).schreiben(&nach, &nach);
    az.aus_spitze[0].setzen(0.05);
    az.aus_spitze[1].setzen(0.03);
}

// ---------------------------------------------------------------------------
// Fenster allein
// ---------------------------------------------------------------------------

struct Allein {
    pl: Plugin,
    status: osynth_engine::Status,
    wahl: Vec<osynth_engine::SidechainWahl>,
    geteilt: Option<Arc<Geteilt>>,
}

fn maus(hh: &mut Harness<Allein>, p: egui::Pos2, taste: Option<PointerButton>) {
    hh.event(Event::PointerMoved(p));
    if let Some(t) = taste {
        hh.event(Event::PointerButton { pos: p, button: t, pressed: true, modifiers: Modifiers::NONE });
        hh.step();
        hh.event(Event::PointerButton { pos: p, button: t, pressed: false, modifiers: Modifiers::NONE });
    }
    hh.step();
}

fn wo(hh: &mut Harness<Allein>, name: &str) -> egui::Rect {
    hh.step();
    hh.query_all_by_label(name).last().map(|n| n.rect()).unwrap_or_else(|| panic!("{name} fehlt"))
}

pub fn bild(aus: &std::path::Path, b: f32, h: f32, ppp: f32, szene: &str) {
    // Presets nie aus dem echten Ordner des Benutzers
    osynth::presets::ordner_vorgeben(Some(aus.join(format!("presets-{szene}-{b}"))));
    let mut kanal = Kanal::default();
    let pl = kanal.eigenes_geraet_hinzufuegen(EigenArt::Multiband);
    let leer = szene == "mb-leer";
    let mut m = match szene {
        "mb-leer" => MbEinstellung::default(),
        "mb-luecke" | "mb-teilen" => mit_luecke(),
        "mb-sechs" => sechs(),
        "mb-ohne-platz" => {
            // Band 1 reicht bis ganz oben, Band 2 liegt darin und bekommt keinen Platz
            let mut m = MbEinstellung::default();
            band(&mut m, 0, 800.0, 30_000.0, 0.0, -8.0, (24.0, 24.0));
            band(&mut m, 1, 4000.0, 9000.0, 3.0, -6.0, (24.0, 24.0));
            band(&mut m, 2, 60.0, 250.0, 0.0, -6.0, (24.0, 24.0));
            m
        }
        "mb-vorbild" | "mb-experte" => wie_vorbild(),
        "mb-vorbild-band" => {
            // Handbuchabbildung: ein Band, blau (Platz 2), Regler wie dort
            let mut m = MbEinstellung::default();
            let x = band(&mut m, 1, 250.0, 2000.0, 0.0, -10.0, (24.0, 24.0));
            (x.schwelle_db, x.attack, x.release, x.ratio, x.knie_db, x.lookahead_ms) = (-18.0, 0.12, 0.7, 4.0, 24.0, 0.0);
            m
        }
        _ => drei(),
    };
    match szene {
        // der Expertenteil ist Ansicht und steht im Modell
        "mb-vorbild" | "mb-experte" => {
            m.band_mut(1).unwrap().quelle = DynQuelle::Eigen;
            m.ansicht.experte = true;
        }
        // Modus „Minimal“ rechnet in Stufen von 12 dB/Okt: gestellt 21, es gelten 24
        "mb-minimal" => {
            m.modus = MbModus::Minimal;
            m.band_mut(2).unwrap().flanke_unten = 21.0;
            m.band_mut(2).unwrap().flanke_oben = 15.0;
        }
        _ => {}
    }
    if szene == "mb-vorlage" {
        // zwei gespeicherte Band-Vorlagen im (vorgegebenen) Preset-Ordner
        let mut v = MbBand::neu(0, 200.0, 2000.0);
        v.schwelle_db = -30.0;
        let _ = osynth::presets::band_sichern("Bass zähmen", &v);
        let _ = osynth::presets::band_sichern("Standard", &v);
    }
    pl.eigen = Some(EigenGeraet::Multiband(m.clone()));
    if !leer {
        pl.sidechain.push(SidechainQuelle { kanal: "kick".into(), abgriff: Abgriff::VorFader });
    }
    pl.umgangen = szene == "mb-umgangen";
    let geteilt = (!leer).then(|| geteilt_fuer(&m));
    let wahl = vec![osynth_engine::SidechainWahl { kanal: "kick".into(), name: "Kick".into(), bus: false, gesperrt: None }];
    let zustand = Allein { pl: pl.clone(), status: osynth_engine::Status::default(), wahl, geteilt };
    let id = zustand.pl.id.clone();
    let mut hh = Harness::builder()
        .with_size(vec2(b, h))
        .with_pixels_per_point(ppp)
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(theme::einrichten)
        .wgpu()
        .build_ui_state(
            |ui, z: &mut Allein| {
                // wie ein echtes Fenster: der Inhalt füllt es ganz (kittest lässt sonst 8 Punkte Rand)
                let r = ui.ctx().content_rect();
                let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(r));
                kind.set_clip_rect(r);
                let mut d = eigen::Inhalt { pl: &mut z.pl, kanal_name: "Bass", kanal_farbe: theme::spurfarbe(3), sc_wahl: &z.wahl, status: &z.status, geteilt: z.geteilt.as_deref(), schliessbar: false, instanzen: &[] };
                eigen::inhalt(&mut kind, &mut d);
            },
            zustand,
        );
    match szene {
        "mb-band" | "mb-regelung" | "mb-vorbild-band" | "mb-analyzer" | "mb-ausgang" => multiband::band_waehlen(&hh.ctx, &id, 1),
        "mb-experte" | "mb-vorbild" | "mb-vorlage" => multiband::band_waehlen(&hh.ctx, &id, 1),
        "mb-mehrere" => multiband::auswahl_setzen(&hh.ctx, &id, &[1, 2]),
        _ => {}
    }
    match szene {
        "mb-analyzer" => vorbild::klappe_setzen(&hh.ctx, multiband::analyzer_feld_id(&id), true),
        "mb-ausgang" => vorbild::klappe_setzen(&hh.ctx, multiband::ausgang_feld_id(&id), true),
        _ => {}
    }
    // Anteil der Regelung: in den ruhigen Szenen keine, sonst wie in der Herstelleransicht
    let anteil = match szene {
        "mb-drei" | "mb-band" | "mb-luecke" | "mb-teilen" | "mb-ueber" | "mb-kontext" | "mb-mehrere" | "mb-vorbild-band" | "mb-ohne-platz" | "mb-minimal" | "mb-vorlage" => 0.0,
        _ => 1.0,
    };
    let mut z = Zufall(0x9E37_79B9_7F4A_7C15);
    let mut schritt = |hh: &mut Harness<Allein>, n: usize| {
        for _ in 0..n {
            if let Some(t) = hh.state().geteilt.clone() {
                let m = match &hh.state().pl.eigen {
                    Some(EigenGeraet::Multiband(m)) => m.clone(),
                    _ => unreachable!(),
                };
                material(&t, &m, &mut z, anteil);
            }
            hh.step();
        }
    };
    schritt(&mut hh, 14);
    let display = wo(&mut hh, "Multiband Display");
    let a = multiband::achsen_gross(display, 12.0, None);
    match szene {
        "mb-ueber" => {
            maus(&mut hh, pos2(a.x_von(3200.0), a.y_von(7.0)), None);
            schritt(&mut hh, 4);
        }
        "mb-teilen" => {
            maus(&mut hh, pos2(a.x_von(250.0) + 3.0, display.top() + 60.0), None);
            schritt(&mut hh, 4);
        }
        "mb-kontext" => {
            let p = wo(&mut hh, "Band 2").center();
            maus(&mut hh, p, Some(PointerButton::Secondary));
            schritt(&mut hh, 4);
        }
        "mb-ohne-platz" => {
            let p = wo(&mut hh, "Band 2 ohne Platz").center();
            maus(&mut hh, p, None);
            schritt(&mut hh, 4);
        }
        "mb-minimal" => {
            maus(&mut hh, pos2(a.x_von(3200.0), a.y_von(7.0)), None);
            schritt(&mut hh, 2);
            let p = wo(&mut hh, "Band 3 Flanke unten").center();
            maus(&mut hh, p, None);
            schritt(&mut hh, 4);
        }
        "mb-vorlage" => {
            let p = wo(&mut hh, "Band-Vorlage").center();
            maus(&mut hh, p, Some(PointerButton::Primary));
            schritt(&mut hh, 4);
        }
        _ => {}
    }
    if !matches!(szene, "mb-ueber" | "mb-teilen" | "mb-kontext" | "mb-ohne-platz" | "mb-minimal" | "mb-vorlage") {
        hh.event(Event::PointerMoved(pos2(-10.0, -10.0)));
        schritt(&mut hh, 3);
    }
    let img = hh.render().unwrap();
    let ziel = aus.join(format!("{szene}-{b}x{h}@{ppp}.png"));
    img.save(&ziel).unwrap();
    println!("{}", ziel.display());
}

// ---------------------------------------------------------------------------
// Ganze App (Demo „Nachtfahrt“)
// ---------------------------------------------------------------------------

/// Multiband-Dynamik auf „Bass“ der Demo, mit Material; je Szene Fenster oder Geräte-Kette.
pub fn app(hh: &mut Harness<App>, szene: &str, klick: &dyn Fn(&mut Harness<App>, &str)) {
    let m = drei();
    let (id, t) = {
        let p = &mut hh.state_mut().sitzung_mut().projekt;
        let s = p.spuren.iter_mut().find(|s| s.name == "Bass").expect("Demo hat eine Spur „Bass“");
        s.kanal.geraete.retain(|g| g.eigen_art() != Some(EigenArt::Multiband));
        let pl = s.kanal.eigenes_geraet_hinzufuegen(EigenArt::Multiband);
        pl.eigen = Some(EigenGeraet::Multiband(m.clone()));
        (pl.id.clone(), geteilt_fuer(&m))
    };
    eigen::anzeige_vorgeben(&hh.ctx, &id, t.clone());
    hh.step();
    if szene == "mb-app-kette" {
        let i = hh.state().projekt().spuren.iter().position(|s| s.name == "Bass").unwrap();
        let kopf = hh.state().arrangement().kopf_lage(i).unwrap().center();
        hh.event(Event::PointerMoved(kopf));
        hh.event(Event::PointerButton { pos: kopf, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
        hh.step();
        hh.event(Event::PointerButton { pos: kopf, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
        for _ in 0..3 {
            hh.step();
        }
        klick(hh, "Geräte");
    } else {
        eigen::oeffnen(&hh.ctx, &id);
        multiband::band_waehlen(&hh.ctx, &id, 1);
    }
    let mut z = Zufall(0x9E37_79B9_7F4A_7C15);
    for _ in 0..14 {
        material(&t, &m, &mut z, 1.0);
        hh.step();
    }
    hh.event(Event::PointerMoved(pos2(-10.0, -10.0)));
    for _ in 0..3 {
        material(&t, &m, &mut z, 1.0);
        hh.step();
    }
}
