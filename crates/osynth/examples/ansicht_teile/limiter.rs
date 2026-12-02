//! Bilder des Limiters im Aussehen seines Vorbilds (OSY-60, Auftrag 0291, Paket UI-L), ohne
//! Fenster und nie hörbar: Verlauf, Pegel und Lautheit kommen aus erzeugtem Material, nicht aus
//! der Engine.
//!
//! Szenen mit dem Fenster allein (Breite × Höhe ist die Fenstergröße; die mittlere Größe des
//! Vorbilds ist 950 × 570):
//! `lim-leer` (Ruhe: neu eingefügt, kein Signal), `lim-lauf` (laufende Begrenzung),
//! `lim-erweitert` (Erweitert-Feld offen), `lim-stil` (Stil-Menü offen), `lim-ziel`
//! (Lautheit am Ziel), `lim-ueber` (Lautheit über dem Ziel), `lim-integriert` (Zeitskala
//! „Integriert“ mit Lautheitsbereich, Ziel der EBU), `lim-art-langsam-bis-voll`,
//! `lim-art-schnell`, `lim-art-langsam`, `lim-art-alles`, `lim-art-aus` (die fünf Anzeigearten),
//! `lim-art-reihe` (Reihe der Anzeigearten aufgeklappt), `lim-db16`, `lim-db32`, `lim-db48`,
//! `lim-k14` (Maßstäbe ohne Lautheitsfeld), `lim-massstab` (Menü des Maßstabs offen),
//! `lim-differenz` (Differenz abhören an, Ausgangsfeld offen), `lim-einheit` (1:1 Abhören:
//! Ausgangsmeter gelb), `lim-dither` (Dither-Feld offen), `lim-umgangen`, `lim-klein`
//! (kleinste Fenstergröße), `lim-vorbild` (derselbe Zustand wie die große Herstelleransicht des
//! Vorbilds, für den Vergleich nebeneinander), `lim-vorbild-stark` (wie die Handbuchabbildung
//! mit starker Begrenzung), `lim-vorbild-ebu` (wie die Handbuchabbildung des Lautheitsfelds).
//!
//! Szenen mit der ganzen App (Breite × Höhe ist der Monitor; Demo „Nachtfahrt“): `lim-app`
//! (Fenster über dem Arrangement), `lim-app-kette` (Kurzfassung in der Geräte-Kette).
use crate::kanal_eq::Zufall;
use eframe::egui::{self, Event, Modifiers, PointerButton, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::app::App;
use osynth::eigen::limiter::{self, Anzeigeart, Massstab};
use osynth::eigen::{self, vorbild};
use osynth::theme;
use osynth_geraete::Geteilt;
use osynth_geraete::limiter::VerlaufPunkt;
use osynth_modell::*;
use std::sync::Arc;
use std::sync::atomic::Ordering;

pub fn dabei(szene: &str) -> bool {
    szene.starts_with("lim-")
}

pub fn app_szene(szene: &str) -> bool {
    szene.starts_with("lim-app")
}

// ---------------------------------------------------------------------------
// Erzeugtes Material (statt Ton aus der Engine)
// ---------------------------------------------------------------------------

/// Erzeugt den Verlauf eines Stücks: Schläge mit Ausklang über einem Teppich, 400 Punkte je
/// Sekunde, und rechnet daraus Ausgang, Pegelminderung und Lautheit, wie der Limiter sie meldet.
pub struct Material {
    z: Zufall,
    n: u64,
    /// Pegel des Stücks vor der Verstärkung: Spitzen der Schläge in dBFS
    pub spitze_db: f32,
    /// wie dicht das Stück ist (0 = nur Schläge, 1 = dichter Teppich)
    pub dichte: f32,
    huelle: f32,
    ausklang: f32,
    minderung: f32,
    quadrat_m: f32,
    quadrat_s: f32,
    summe_i: f64,
    zahl_i: u64,
    max_tp: f32,
    max_gr: f32,
    max_m: f32,
    max_s: f32,
}

impl Material {
    pub fn neu(spitze_db: f32, dichte: f32) -> Material {
        Material { z: Zufall(0x9E37_79B9_7F4A_7C15), n: 0, spitze_db, dichte, huelle: 0.0, ausklang: 0.1, minderung: 0.0, quadrat_m: 0.0, quadrat_s: 0.0, summe_i: 0.0, zahl_i: 0, max_tp: 0.0, max_gr: 0.0, max_m: -200.0, max_s: -200.0 }
    }

    /// Den nächsten Punkt erzeugen und in die Anzeige des Limiters schreiben.
    pub fn schritt(&mut self, t: &Geteilt, l: &LimiterEinstellung) {
        let az = &t.anzeige.limiter;
        let zeit = self.n as f32 * 0.0025;
        // Schläge: Sechzehntel bei 124 BPM; Viertel betont, die anderen fallen zufällig aus oder leiser
        let schritt = 60.0 / 124.0 / 4.0;
        let nr = (zeit / schritt) as u32;
        if zeit % schritt < 0.0025 {
            let wurf = self.z.f();
            let stark = match nr % 4 {
                0 => 0.80 + 0.20 * self.z.f(),
                2 if wurf < 0.8 => 0.45 + 0.45 * self.z.f(),
                _ if wurf < 0.35 => 0.25 + 0.5 * self.z.f(),
                _ => 0.0,
            };
            // ab und zu ein Schlag, der deutlich herausragt
            let stark = if self.z.f() < 0.1 { stark * 1.16 } else { stark };
            self.huelle = self.huelle.max(stark);
            self.ausklang = 0.05 + 0.10 * self.z.f();
        }
        // Ausklang und Rauigkeit
        self.huelle *= 1.0 - 0.0025 / self.ausklang;
        let teppich = self.dichte * (0.26 + 0.10 * (zeit * 0.9).sin() + 0.07 * (zeit * 3.7).sin() + 0.12 * self.z.f());
        let roh = (self.huelle * (0.80 + 0.20 * self.z.f())).max(teppich).max(0.004);
        let vor = roh * 10f32.powf(self.spitze_db / 20.0);
        let ein = vor * 10f32.powf(l.verstaerkung_db as f32 / 20.0);
        let deckel = 10f32.powf(l.deckel_db as f32 / 20.0);
        // Pegelminderung: sofort hinunter, mit Release zurück
        let soll = if ein > deckel { 20.0 * (ein / deckel).log10() } else { 0.0 };
        self.minderung = soll.max(self.minderung * (1.0 - 0.0025 / 0.06));
        let aus = (ein * 10f32.powf(-self.minderung / 20.0)).min(deckel);
        // Lautheit: gleitende Mittel über 400 ms und 3 s, alles seit Beginn
        let q = (aus * 0.5).powi(2).max(1.0e-12);
        self.quadrat_m += (q - self.quadrat_m) * (0.0025 / 0.4);
        self.quadrat_s += (q - self.quadrat_s) * (0.0025 / 3.0);
        self.summe_i += q as f64;
        self.zahl_i += 1;
        let lufs = |x: f32| 10.0 * x.max(1.0e-12).log10() + 3.0;
        let (m, s, i) = (lufs(self.quadrat_m), lufs(self.quadrat_s.max(self.quadrat_m * 0.2)), lufs((self.summe_i / self.zahl_i as f64) as f32));
        az.verlauf.schieben(VerlaufPunkt { ein, aus, minderung_db: self.minderung, lufs: m, lufs_kurzzeit: s, lufs_integriert: i, ein_roh: vor });
        self.n += 1;
        // Meter
        let db = |x: f32| 20.0 * x.max(1.0e-9).log10();
        self.max_tp = self.max_tp.max(aus);
        self.max_gr = self.max_gr.max(self.minderung);
        self.max_m = self.max_m.max(m);
        self.max_s = self.max_s.max(s);
        for k in 0..2 {
            let kanal = if k == 0 { 1.0 } else { 0.93 };
            az.aus_spitze_db[k].anheben(db(aus * kanal) - 0.3);
            az.aus_wahre_spitze_db[k].anheben(db(aus * kanal));
            az.minderung_db[k].setzen(self.minderung * kanal);
            az.kanal_momentan[k].setzen(m - 1.5 - k as f32 * 0.7);
        }
        az.minderung_max_db.anheben(self.minderung);
        az.minderung_hoechst_db.setzen(self.max_gr);
        az.wahre_spitze_hoechst_db.setzen(db(self.max_tp));
        az.spitze_hoechst_db.setzen(db(self.max_tp) - 0.3);
        az.lufs_momentan.setzen(m);
        az.lufs_kurzzeit.setzen(s);
        az.lufs_integriert.setzen(i);
        az.lufs_momentan_hoechst.setzen(self.max_m);
        az.lufs_kurzzeit_hoechst.setzen(self.max_s);
        az.lautheitsbereich_lu.setzen(3.4);
        // Grenzen des Bereichs: unsymmetrisch um die integrierte Lautheit, wie bei Musik üblich
        let integriert = az.lufs_integriert.lesen();
        az.lautheitsbereich_von_lufs.setzen(integriert - 2.3);
        az.lautheitsbereich_bis_lufs.setzen(integriert + 1.1);
        az.latenz_samples.store(412, Ordering::Relaxed);
        t.anzeige.abtastrate.store(48_000, Ordering::Relaxed);
    }

    pub fn schritte(&mut self, t: &Geteilt, l: &LimiterEinstellung, n: usize) {
        for _ in 0..n {
            self.schritt(t, l);
        }
    }
}

pub fn einstellung(szene: &str) -> LimiterEinstellung {
    let mut l = LimiterEinstellung { verstaerkung_db: 10.5, deckel_db: 0.0, stil: LimiterStil::Klar, lookahead_ms: 0.36, attack_ms: 256.0, release_ms: 300.0, kopplung_transienten: 0.6, kopplung_release: 1.0, ueberabtastung: LimiterUeberabtastung::X8, dither: LimiterDither::Bit16, ..Default::default() };
    match szene {
        "lim-leer" => l = LimiterEinstellung::default(),
        "lim-ziel" => l.verstaerkung_db = 8.5,
        "lim-ueber" | "lim-vorbild-stark" => {
            l.verstaerkung_db = if szene == "lim-ueber" { 14.0 } else { 10.5 };
            (l.ueberabtastung, l.dither) = (LimiterUeberabtastung::Aus, LimiterDither::Aus);
        }
        "lim-integriert" | "lim-vorbild-ebu" => {
            l.lautheit.zeit = LimiterLautheitsZeit::Integriert;
            l.lautheit.ziel = LimiterLautheitsZiel::Ebu;
            l.verstaerkung_db = 4.0;
            (l.ueberabtastung, l.dither) = (LimiterUeberabtastung::Aus, LimiterDither::Aus);
        }
        "lim-art-langsam" => l.lautheit.zeit = LimiterLautheitsZeit::Kurzzeit,
        "lim-art-alles" => l.lautheit.zeit = LimiterLautheitsZeit::Integriert,
        "lim-differenz" => l.differenz_abhoeren = true,
        "lim-einheit" => l.einheit_abhoeren = true,
        _ => {}
    }
    l
}

/// Pegel und Dichte des Stücks je Szene: (Spitzen vor der Verstärkung in dBFS, Dichte).
fn stueck(szene: &str) -> (f32, f32) {
    match szene {
        "lim-vorbild-stark" | "lim-ueber" => (-6.0, 0.75),
        "lim-ziel" => (-9.2, 0.62),
        "lim-integriert" | "lim-vorbild-ebu" => (-9.0, 0.25),
        _ => (-9.3, 0.5),
    }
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

fn wo(hh: &mut Harness<Allein>, name: &str) -> egui::Rect {
    hh.step();
    hh.query_all_by_label(name).last().map(|n| n.rect()).unwrap_or_else(|| panic!("{name} fehlt"))
}

fn klick(hh: &mut Harness<Allein>, name: &str) {
    let p = wo(hh, name).center();
    hh.event(Event::PointerMoved(p));
    hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    hh.step();
    hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    hh.step();
}

pub fn bild(aus: &std::path::Path, b: f32, h: f32, ppp: f32, szene: &str) {
    // Presets nie aus dem echten Ordner des Benutzers
    osynth::presets::ordner_vorgeben(Some(aus.join(format!("presets-{szene}-{b}"))));
    let mut kanal = Kanal::default();
    let pl = kanal.eigenes_geraet_hinzufuegen(EigenArt::Limiter);
    let leer = szene == "lim-leer";
    let l = einstellung(szene);
    pl.eigen = Some(EigenGeraet::Limiter(l.clone()));
    pl.umgangen = szene == "lim-umgangen";
    if szene == "lim-differenz" {
        pl.sidechain.push(SidechainQuelle { kanal: "master-roh".into(), abgriff: Abgriff::VorFader });
    }
    let geteilt = (!leer).then(|| Geteilt::neu(&EigenGeraet::Limiter(l.clone())));
    let wahl = vec![osynth_engine::SidechainWahl { kanal: "master-roh".into(), name: "Master roh".into(), bus: true, gesperrt: None }];
    let zustand = Allein { pl: pl.clone(), status: osynth_engine::Status::default(), wahl, geteilt: geteilt.clone() };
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
                let mut d = eigen::Inhalt { pl: &mut z.pl, kanal_name: "Master", kanal_farbe: theme::spurfarbe(3), sc_wahl: &z.wahl, status: &z.status, geteilt: z.geteilt.as_deref(), schliessbar: false, instanzen: &[] };
                eigen::inhalt(&mut kind, &mut d);
            },
            zustand,
        );
    // Zustand der Bedienung je Szene
    let art = match szene {
        "lim-art-langsam-bis-voll" => Anzeigeart::LangsamBisVoll,
        "lim-art-langsam" => Anzeigeart::Langsam,
        "lim-art-alles" => Anzeigeart::Alles,
        "lim-art-aus" => Anzeigeart::Aus,
        _ => Anzeigeart::Schnell,
    };
    limiter::anzeigeart_setzen(&hh.ctx, &id, art);
    let massstab = match szene {
        "lim-db16" => Massstab::Db16,
        "lim-db32" | "lim-massstab" => Massstab::Db32,
        "lim-db48" => Massstab::Db48,
        "lim-k14" => Massstab::K14,
        _ => Massstab::Lautheit,
    };
    limiter::massstab_setzen(&hh.ctx, &id, massstab);
    if matches!(szene, "lim-erweitert" | "lim-stil" | "lim-vorbild" | "lim-vorbild-stark" | "lim-klein") {
        limiter::erweitert_setzen(&hh.ctx, &id, true);
    }
    match szene {
        "lim-differenz" => vorbild::klappe_setzen(&hh.ctx, limiter::ausgang_feld_id(&id), true),
        "lim-dither" => vorbild::klappe_setzen(&hh.ctx, limiter::dither_feld_id(&id), true),
        _ => {}
    }
    hh.step();
    // Material: erst ein Stück Vorlauf auf einmal, dann Bild für Bild weiter (wie im Betrieb)
    let (spitze, dichte) = stueck(szene);
    let mut m = Material::neu(spitze, dichte);
    let vorlauf = match art {
        Anzeigeart::Alles => 26,
        Anzeigeart::Langsam => 19,
        Anzeigeart::LangsamBisVoll => 9,
        _ => 14,
    };
    let schritt = |hh: &mut Harness<Allein>, m: &mut Material, n: usize| {
        for bild in 0..n {
            if let Some(t) = hh.state().geteilt.clone() {
                let l = match &hh.state().pl.eigen {
                    Some(EigenGeraet::Limiter(l)) => l.clone(),
                    _ => unreachable!(),
                };
                m.schritte(&t, &l, if bild % 3 == 0 { 6 } else { 7 });
            }
            hh.step();
        }
    };
    if let Some(t) = &geteilt {
        // in Blöcken von einer Sekunde, damit die Oberfläche nichts verliert (ihr Ring fasst 20 s)
        for _ in 0..vorlauf {
            m.schritte(t, &l, 400);
            hh.step();
        }
    }
    schritt(&mut hh, &mut m, 40);
    match szene {
        "lim-stil" => klick(&mut hh, "Stil: Klar"),
        "lim-massstab" => klick(&mut hh, "Maßstab: 32 dB"),
        "lim-art-reihe" => klick(&mut hh, "Anzeigeart: Schnell"),
        _ => {}
    }
    if !matches!(szene, "lim-stil" | "lim-massstab") {
        hh.event(Event::PointerMoved(pos2(-10.0, -10.0)));
    }
    schritt(&mut hh, &mut m, 4);
    let img = hh.render().unwrap();
    let ziel = aus.join(format!("{szene}-{b}x{h}@{ppp}.png"));
    img.save(&ziel).unwrap();
    println!("{}", ziel.display());
}

// ---------------------------------------------------------------------------
// Ganze App (Demo „Nachtfahrt“)
// ---------------------------------------------------------------------------

/// Limiter mit Material auf der Demo: als Fenster über dem Arrangement (auf dem Master) oder
/// als Kurzfassung in der Geräte-Kette (auf „Bass“).
pub fn app(hh: &mut Harness<App>, szene: &str, klick: &dyn Fn(&mut Harness<App>, &str)) {
    let l = einstellung("lim-lauf");
    let kette = szene == "lim-app-kette";
    let (id, t) = {
        let p = &mut hh.state_mut().sitzung_mut().projekt;
        let kanal = if kette { &mut p.spuren.iter_mut().find(|s| s.name == "Bass").expect("Demo hat eine Spur „Bass“").kanal } else { &mut p.master };
        kanal.geraete.retain(|g| g.eigen_art() != Some(EigenArt::Limiter));
        let pl = kanal.eigenes_geraet_hinzufuegen(EigenArt::Limiter);
        pl.eigen = Some(EigenGeraet::Limiter(l.clone()));
        (pl.id.clone(), Geteilt::neu(&EigenGeraet::Limiter(l.clone())))
    };
    eigen::anzeige_vorgeben(&hh.ctx, &id, t.clone());
    hh.step();
    if kette {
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
        limiter::erweitert_setzen(&hh.ctx, &id, true);
    }
    let (spitze, dichte) = stueck("lim-lauf");
    let mut m = Material::neu(spitze, dichte);
    for _ in 0..14 {
        m.schritte(&t, &l, 400);
        hh.step();
    }
    for bild in 0..40 {
        m.schritte(&t, &l, if bild % 3 == 0 { 6 } else { 7 });
        hh.step();
    }
    hh.event(Event::PointerMoved(pos2(-10.0, -10.0)));
    for _ in 0..3 {
        m.schritte(&t, &l, 7);
        hh.step();
    }
}
