//! Bilder des Kanal-EQ im Aussehen seines Vorbilds (OSY-59, Auftrag 0291, Paket UI-Q), ohne
//! Fenster und nie hörbar: Das Spektrum kommt aus erzeugtem Material, nicht aus der Engine.
//!
//! Szenen mit dem Fenster allein (Breite × Höhe ist die Fenstergröße; die mittlere Größe des
//! Vorbilds ist 1149 × 690):
//! `eq-leer` (neu eingefügt), `eq-vier` (vier Bänder, Spektrum, nichts gewählt), `eq-band`
//! (Glocke gewählt, Bedienfeld), `eq-dynamik` (dynamisches Band, Dynamikteil aufgeklappt),
//! `eq-spektral` (spektrales Band mit Dichte und Neigung), `eq-ausloeser` (Auslöser „Frei“ mit
//! der Linie über dem Feld), `eq-klassisch` (Band im alten Dynamik-Modus), `eq-formleiste`
//! (Leiste mit den Formsymbolen an der Parameteranzeige), `eq-angleich-1` (Angleich nimmt auf),
//! `eq-angleich-2` (beide Spektren stehen, Differenz als weiße Linie), `eq-angleich-3` (Bänder
//! vorgeschlagen),
//! `eq-mehrere` (drei Bänder gewählt), `eq-punkt` (Maus über einem Punkt: Parameteranzeige),
//! `eq-analyzer` (Analyzer-Feld offen), `eq-ausgang` (Ausgangsfeld offen), `eq-greifen`
//! (Spektrum eingefroren, Schilder an den Spitzen), `eq-kollision` (Spektrum einer anderen
//! Instanz und die Kollisionen damit), `eq-instanzen` (Liste aller Kanal-EQs), `eq-klaviatur`
//! (Klaviatur statt der Frequenzzahlen), `eq-kanal` (Bänder für links und rechts, Kanal-Menü
//! offen), `eq-kontext` (Rechtsklick-Menü eines Bands), `eq-umgangen`, `eq-vorbild` (derselbe
//! Zustand wie die große Herstelleransicht des Vorbilds, für den Vergleich nebeneinander),
//! `eq-vorbild-band` (wie die Handbuchabbildung des Bedienfelds), `eq-bausteine` (Musterblatt
//! der gemeinsamen Bausteine aus `eigen/vorbild.rs`: flache und plastische Regler, Knöpfe,
//! Schalter, Meter mit und ohne Segmente).
//!
//! Szenen mit der ganzen App (Breite × Höhe ist der Monitor; Demo „Nachtfahrt“): `eq-app`
//! (Fenster über dem Arrangement, Band gewählt), `eq-app-kette` (Kurzfassung in der
//! Geräte-Kette), `eq-app-mixer` (Vorschau im Kanalzug).
use eframe::egui::{self, Event, Modifiers, PointerButton, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::app::App;
use osynth::eigen::{self, vorbild};
use osynth::theme;
use osynth_geraete::eq::soll;
use osynth_geraete::{AbgriffOrt, Geteilt};
use osynth_modell::*;
use std::sync::Arc;
use std::sync::atomic::Ordering;

pub fn dabei(szene: &str) -> bool {
    szene.starts_with("eq-")
}

pub fn app_szene(szene: &str) -> bool {
    szene.starts_with("eq-app")
}

// ---------------------------------------------------------------------------
// Einstellungen
// ---------------------------------------------------------------------------

fn band(e: &mut EqEinstellung, platz: u8, f: f64, typ: EqTyp, gain: f64, q: f64) -> &mut EqBand {
    let mut b = EqBand::neu(platz, f);
    (b.typ, b.gain_db, b.q) = (typ, gain, q);
    e.baender.push(b);
    e.baender.sort_by_key(|b| b.platz);
    e.band_mut(platz).unwrap()
}

/// Vier Bänder nacheinander angelegt: Grün, Blau, Magenta, Gelbgrün.
pub fn vier() -> EqEinstellung {
    let mut e = EqEinstellung::default();
    band(&mut e, 0, 34.0, EqTyp::Hochpass, 0.0, 0.707).flanke = 24;
    band(&mut e, 1, 260.0, EqTyp::Glocke, -4.5, 1.4);
    band(&mut e, 2, 1900.0, EqTyp::Glocke, 3.5, 0.9);
    band(&mut e, 3, 9500.0, EqTyp::HoehenRegal, 4.0, 0.707);
    e
}

/// Der Zustand der großen Herstelleransicht des Vorbilds: Tiefen-Shelf steil bei 20 Hz,
/// schmale Anhebung bei 80 Hz, Kerbe bei 190 Hz, dynamische Glocke bei 730 Hz, dynamische
/// Glocke bei 2,1 kHz, dynamisches Höhen-Shelf. Kerbe und die beiden Glocken sind gewählt.
pub fn wie_vorbild() -> EqEinstellung {
    let mut e = EqEinstellung::default();
    band(&mut e, 3, 20.0, EqTyp::TiefenRegal, -10.5, 0.707).flanke = 48;
    band(&mut e, 4, 81.0, EqTyp::Glocke, 4.0, 4.5);
    band(&mut e, 1, 190.0, EqTyp::Kerbe, 0.0, 2.6);
    let b = band(&mut e, 2, 730.0, EqTyp::Glocke, 9.5, 0.75);
    b.dynamik_db = -4.0;
    let b = band(&mut e, 5, 2080.0, EqTyp::Glocke, 0.0, 0.85);
    b.dynamik_db = -6.2;
    let b = band(&mut e, 6, 7700.0, EqTyp::HoehenRegal, 1.6, 0.707);
    b.dynamik_db = 5.0;
    b.flanke = 6;
    e
}

// ---------------------------------------------------------------------------
// Erzeugtes Material für den Analyzer (statt Ton aus der Engine)
// ---------------------------------------------------------------------------

/// Kleiner Zufallsgenerator (xorshift), damit die Bilder gleich bleiben.
pub struct Zufall(pub u64);
impl Zufall {
    pub fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// Inverse FFT (Radix 2) an Ort und Stelle; `re`/`im` haben eine Zweierpotenz als Länge.
fn ifft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let w = std::f32::consts::TAU / len as f32;
        for start in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (s, c) = (w * k as f32).sin_cos();
                let (a, b) = (start + k, start + k + len / 2);
                let (tr, ti) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
            }
        }
        len <<= 1;
    }
}

/// Signal, dessen Spektrum im Analyzer (mit 4,5 dB/Okt Neigung) der Form `ziel_db(f)` folgt.
/// `rauh`: Streuung je Frequenzlinie in dB.
pub fn signal(z: &mut Zufall, rauh: f32, ziel_db: impl Fn(f32) -> f32) -> Vec<f32> {
    const N: usize = 8192;
    let sr = 48_000.0;
    let (mut re, mut im) = (vec![0.0f32; N], vec![0.0f32; N]);
    for k in 1..N / 2 {
        let f = k as f32 * sr / N as f32;
        let neigung = 4.5 * (f / 1000.0).log2();
        let db = ziel_db(f) - neigung + (z.f() - 0.5) * rauh;
        let a = 10f32.powf(db / 20.0) * 0.5;
        let ph = z.f() * std::f32::consts::TAU;
        (re[k], im[k]) = (a * ph.cos(), a * ph.sin());
        (re[N - k], im[N - k]) = (re[k], -im[k]);
    }
    ifft(&mut re, &mut im);
    // periodisch: zweimal hintereinander füllt den Abgriff für eine ganze FFT
    let mut s = re.clone();
    s.extend_from_slice(&re);
    s
}

/// Mischung: kräftiger Bass, sanft fallende Mitten, Luft bis 16 kHz.
pub fn form_mischung(f: f32) -> f32 {
    let okt = (f / 1000.0).log2();
    let mut db = -47.0 - 1.2 * okt;
    db += 9.0 * (-((f / 70.0).log2()).powi(2) / 1.2).exp();
    db += 4.0 * (-((f / 2600.0).log2()).powi(2) / 0.5).exp();
    if f < 38.0 {
        db -= 30.0 * (38.0 / f).log2();
    }
    if f > 15_000.0 {
        db -= 40.0 * (f / 15_000.0).log2();
    }
    db
}

/// Gezupfte Saite: Grundton bei 196 Hz mit Obertönen bis in die Höhen, unregelmäßig stark,
/// dazwischen tiefe Täler.
pub fn form_saite(f: f32) -> f32 {
    let mut db: f32 = -96.0;
    for n in 1..=80u32 {
        // Obertöne über dem achten: nur etwa zwei von dreien, mit streuender Stärke
        let wurf = (n.wrapping_mul(2_654_435_761) >> 8) % 97;
        if n > 8 && wurf % 3 == 0 {
            continue;
        }
        let fo = 196.0 * n as f32;
        let hoehe = -40.0 - 4.2 * (n as f32).log2() + if n == 3 || n == 5 { 7.0 } else { 0.0 } + (wurf as f32 / 97.0 - 0.5) * if n > 4 { 14.0 } else { 3.0 };
        let breite = 0.05 / (n as f32).sqrt() + 0.012;
        db = db.max(hoehe - 50.0 * ((f / fo).log2() / breite).powi(2).min(1.0));
    }
    if f < 170.0 {
        db = db.max(-70.0 - 5.0 * (170.0 / f).log2());
    }
    if f > 14_000.0 {
        db -= 70.0 * (f / 14_000.0).log2();
    }
    db
}

/// Bezug für den Angleich: die Mischung mit mehr Bauch bei 200 Hz, weniger Präsenz bei 3 kHz
/// und mehr Luft über 8 kHz.
pub fn form_bezug(f: f32) -> f32 {
    let glocke = |mitte: f32, db: f32, breite: f32| db * (-((f / mitte).log2()).powi(2) / breite).exp();
    form_mischung(f) + glocke(200.0, 6.0, 0.6) + glocke(3000.0, -5.0, 0.5) + 4.0 / (1.0 + (9000.0 / f).powi(2))
}

/// Zweite Stimme für die Kollisionsanzeige: kräftig zwischen 150 und 700 Hz.
pub fn form_zweite(f: f32) -> f32 {
    let mut db = -66.0 - 4.0 * (f / 1000.0).log2().abs();
    db += 30.0 * (-((f / 330.0).log2()).powi(2) / 0.9).exp();
    db += 8.0 * (-((f / 3200.0).log2()).powi(2) / 0.25).exp();
    if f > 9000.0 {
        db -= 40.0 * (f / 9000.0).log2();
    }
    db
}

/// Sidechain: Kick mit Grundton bei 55 Hz und etwas Anschlag.
pub fn form_kick(f: f32) -> f32 {
    let mut db = -30.0 - 13.0 * ((f / 55.0).log2()).abs().powf(1.15);
    db = db.max(-78.0 + 14.0 * (-((f / 3500.0).log2()).powi(2) / 1.5).exp());
    if f > 12_000.0 {
        db -= 30.0 * (f / 12_000.0).log2();
    }
    db
}

/// Ein Bild lang „Ton“ durch den echten Rechenkern des Kanal-EQ (offline, nie hörbar): Er
/// füllt die Abgriffe, die Bewegung der Bänder, den Pegel am Auslöser, die wirksame Schwelle
/// und die Regelung je Frequenz selbst. Für die Szenen mit Dynamik.
pub fn material_echt(kern: &mut osynth_geraete::Instanz, e: &EqEinstellung, z: &mut Zufall, rauh: f32, form: fn(f32) -> f32) {
    let t = kern.geteilt().clone();
    t.abgleichen(&EigenGeraet::KanalEq(e.clone()));
    t.anzeige.analyzer_an.store(true, Ordering::Relaxed);
    let (vor, sc) = (signal(z, rauh, form), signal(z, rauh, form_kick));
    // (das erzeugte Signal ist für den Analyzer gebaut und sehr laut: auf einen üblichen Pegel bringen)
    for (a, b) in vor.chunks(512).zip(sc.chunks(512)) {
        let leiser = |x: &[f32]| x.iter().map(|v| v * 0.1).collect::<Vec<f32>>();
        let (mut l, mut r, b) = (leiser(a), leiser(a), leiser(b));
        kern.prozess(&mut l, &mut r, Some([&b, &b]));
    }
}

/// Ein Bild lang „Ton“: Abgriffe vor und nach dem EQ und der Sidechain füllen, Pegel setzen.
pub fn material(t: &Geteilt, e: &EqEinstellung, z: &mut Zufall, rauh: f32, form: fn(f32) -> f32, sidechain: bool) {
    let az = &t.anzeige;
    az.abtastrate.store(48_000, Ordering::Relaxed);
    az.sidechain_da.store(sidechain, Ordering::Relaxed);
    az.bloecke.fetch_add(1, Ordering::Relaxed);
    let dyn_db: Vec<(EqBand, f64)> = e.baender.iter().filter(|b| b.dynamisch()).map(|b| (b.clone(), az.band_dyn_db[b.platz as usize].lesen() as f64)).collect();
    let mut seed = Zufall(z.0);
    let vor = signal(z, rauh, form);
    // dasselbe Material (gleiche Zufallsfolge) durch die Kurve des EQ
    let nach = signal(&mut seed, rauh, |f| {
        let mut db = form(f) + soll::gesamt_db(e, f as f64) as f32;
        for (b, d) in &dyn_db {
            db += (soll::band_db(b, soll::band_gain(e, b) + d, f as f64) - soll::band_db(b, soll::band_gain(e, b), f as f64)) as f32;
        }
        db
    });
    let sc = signal(z, rauh, form_kick);
    az.abgriff(AbgriffOrt::Vor).schreiben(&vor, &vor);
    az.abgriff(AbgriffOrt::Nach).schreiben(&nach, &nach);
    az.abgriff(AbgriffOrt::Sidechain).schreiben(&sc, &sc);
    az.aus_spitze[0].setzen(0.045);
    az.aus_spitze[1].setzen(0.04);
}

pub fn geteilt_fuer(e: &EqEinstellung, dyn_anteil: f64) -> Arc<Geteilt> {
    let t = Geteilt::neu(&EigenGeraet::KanalEq(e.clone()));
    for b in e.baender.iter().filter(|b| b.dynamisch()) {
        t.anzeige.band_dyn_db[b.platz as usize].setzen((b.dynamik_db * dyn_anteil) as f32);
    }
    t
}

// ---------------------------------------------------------------------------
// Fenster allein
// ---------------------------------------------------------------------------

struct Allein {
    pl: Plugin,
    status: osynth_engine::Status,
    wahl: Vec<osynth_engine::SidechainWahl>,
    geteilt: Option<Arc<Geteilt>>,
    instanzen: Vec<eigen::Instanz>,
    kanal: &'static str,
    farbe: egui::Color32,
}

fn instanz(name: &str, farbe: u8, e: EqEinstellung, umgangen: bool) -> eigen::Instanz {
    eigen::Instanz { plugin_id: neue_id("pl"), kanal_name: name.into(), farbe: theme::spurfarbe(farbe), umgangen, einstellung: e, geteilt: None }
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

fn wo(hh: &mut Harness<Allein>, name: &str) -> egui::Pos2 {
    hh.step();
    hh.query_all_by_label(name).last().map(|n| n.rect().center()).unwrap_or_else(|| panic!("{name} fehlt"))
}

pub fn bild(aus: &std::path::Path, b: f32, h: f32, ppp: f32, szene: &str) {
    if szene == "eq-bausteine" {
        return bausteine(aus, b, h, ppp);
    }
    // Presets nie aus dem echten Ordner des Benutzers
    osynth::presets::ordner_vorgeben(Some(aus.join(format!("presets-{szene}-{b}"))));
    let mut kanal = Kanal::default();
    let pl = kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
    let leer = szene == "eq-leer";
    let vorbild_szene = szene.starts_with("eq-vorbild");
    let mut e = match szene {
        "eq-leer" => EqEinstellung::default(),
        "eq-vorbild" => wie_vorbild(),
        _ => vier(),
    };
    match szene {
        "eq-dynamik" => {
            let band = e.band_mut(2).unwrap();
            band.dynamik_db = -6.0;
            band.schwelle_auto = false;
            band.schwelle_db = -32.0;
        }
        "eq-spektral" => {
            let band = e.band_mut(2).unwrap();
            band.dynamik_db = -10.0;
            band.q = 0.6;
            band.dyn_modus = DynModus::Spektral;
            band.spektral_dichte = 0.7;
        }
        "eq-ausloeser" => {
            let band = e.band_mut(2).unwrap();
            band.dynamik_db = -6.0;
            band.dyn_ausloeser = DynAusloeser::Frei;
            band.ausloeser_tief = 600.0;
            band.ausloeser_hoch = 3200.0;
        }
        "eq-klassisch" => {
            let band = e.band_mut(2).unwrap();
            band.dynamik_db = -6.0;
            band.dyn_modus = DynModus::Klassisch;
            band.attack_ms = 8.0;
        }
        "eq-kanal" => {
            e.band_mut(1).unwrap().kanal = EqKanal::Links;
            let band = band(&mut e, 4, 420.0, EqTyp::Glocke, 3.0, 1.4);
            band.kanal = EqKanal::Rechts;
        }
        "eq-klaviatur" => e.analyzer.klaviatur = true,
        "eq-kollision" => e.analyzer.kollision = true,
        "eq-vorbild" => {
            // wie in der Herstelleransicht: natürliche Phase
            e.phasenmodus = EqPhasenmodus::Natuerlich;
        }
        "eq-ausgang" => {
            e.phasenmodus = EqPhasenmodus::Linear;
            e.aufloesung = EqAufloesung::Hoch;
            e.charakter = EqCharakter::Warm;
            e.auto_gain = true;
            e.balance = -0.3;
            e.ausgang_db = -2.5;
        }
        "eq-vorbild-band" => {
            // Handbuchabbildung: ein Band, blau (Platz 2), Glocke
            e = EqEinstellung::default();
            band(&mut e, 1, 300.0, EqTyp::Glocke, 5.0, 1.0);
        }
        _ => {}
    }
    pl.eigen = Some(EigenGeraet::KanalEq(e.clone()));
    if !leer {
        pl.sidechain.push(SidechainQuelle { kanal: "kick".into(), abgriff: Abgriff::VorFader });
    }
    pl.umgangen = szene == "eq-umgangen";
    let geteilt = (!leer).then(|| geteilt_fuer(&e, 0.55));
    let wahl = vec![osynth_engine::SidechainWahl { kanal: "kick".into(), name: "Kick".into(), bus: false, gesperrt: None }];
    // andere Instanzen des Projekts (Instanzliste, Kollisionen)
    let mut instanzen = vec![
        instanz("Kick", 0, vier(), false),
        eigen::Instanz { plugin_id: pl.id.clone(), kanal_name: if vorbild_szene { "Gitarre".into() } else { "Bass".into() }, farbe: theme::spurfarbe(if vorbild_szene { 2 } else { 3 }), umgangen: pl.umgangen, einstellung: e.clone(), geteilt: geteilt.clone() },
        instanz("Gitarre links", 6, wie_vorbild(), false),
        instanz("Keys", 4, { let mut k = EqEinstellung::default(); band(&mut k, 0, 180.0, EqTyp::Hochpass, 0.0, 0.707); band(&mut k, 1, 3100.0, EqTyp::Glocke, 2.5, 1.1); k }, true),
        instanz("Stimme", 5, { let mut k = EqEinstellung::default(); band(&mut k, 0, 95.0, EqTyp::Hochpass, 0.0, 0.707).flanke = 18; band(&mut k, 1, 240.0, EqTyp::Glocke, -3.0, 1.8); band(&mut k, 2, 4200.0, EqTyp::Glocke, 3.0, 0.8); band(&mut k, 3, 11_000.0, EqTyp::HoehenRegal, 2.5, 0.707); k }, false),
        instanz("Hall", 7, { let mut k = EqEinstellung::default(); band(&mut k, 0, 300.0, EqTyp::Hochpass, 0.0, 0.707); band(&mut k, 1, 7000.0, EqTyp::Tiefpass, 0.0, 0.707); k }, false),
        instanz("Master", 9, { let mut k = EqEinstellung::default(); band(&mut k, 0, 45.0, EqTyp::Glocke, 1.5, 0.8); band(&mut k, 1, 14_000.0, EqTyp::HoehenRegal, 1.0, 0.707); k }, false),
    ];
    let fremd = geteilt_fuer(&instanzen[2].einstellung, 0.0);
    instanzen[2].geteilt = Some(fremd.clone());
    let fremd_id = instanzen[2].plugin_id.clone();
    let zustand = Allein { pl: pl.clone(), status: osynth_engine::Status::default(), wahl, geteilt, instanzen, kanal: if vorbild_szene { "Gitarre" } else { "Bass" }, farbe: theme::spurfarbe(if vorbild_szene { 2 } else { 3 }) };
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
                let mut d = eigen::Inhalt { pl: &mut z.pl, kanal_name: z.kanal, kanal_farbe: z.farbe, sc_wahl: &z.wahl, status: &z.status, geteilt: z.geteilt.as_deref(), schliessbar: false, instanzen: &z.instanzen };
                eigen::inhalt(&mut kind, &mut d);
            },
            zustand,
        );
    match szene {
        "eq-band" | "eq-kontext" | "eq-kanal" => eigen::eq::waehlen(&hh.ctx, &id, Some(1)),
        "eq-dynamik" | "eq-spektral" | "eq-ausloeser" | "eq-klassisch" => {
            eigen::eq::waehlen(&hh.ctx, &id, Some(2));
            eigen::eq::dynamik_aufklappen(&hh.ctx, &id, 2, true);
        }
        s if s.starts_with("eq-angleich") => {
            eigen::eq::angleich::oeffnen(&hh.ctx, &id);
            eigen::eq::angleich::bezug_setzen(&hh.ctx, &id, eigen::eq::angleich::Bezug::Instanz(fremd_id.clone()));
        }
        "eq-mehrere" => eigen::eq::auswahl_setzen(&hh.ctx, &id, &[1, 2, 3]),
        "eq-vorbild" => eigen::eq::auswahl_setzen(&hh.ctx, &id, &[1, 2, 5]),
        "eq-vorbild-band" => eigen::eq::waehlen(&hh.ctx, &id, Some(1)),
        "eq-analyzer" => vorbild::klappe_setzen(&hh.ctx, eigen::eq::analyzer_feld_id(&id), true),
        "eq-ausgang" => vorbild::klappe_setzen(&hh.ctx, eigen::eq::ausgang_feld_id(&id), true),
        "eq-instanzen" => eigen::eq::instanzliste_setzen(&hh.ctx, &id, true),
        "eq-kollision" => eigen::eq::fremd_setzen(&hh.ctx, &id, Some(&fremd_id)),
        _ => {}
    }
    let saite = vorbild_szene || szene == "eq-greifen" || szene == "eq-kollision";
    let form: fn(f32) -> f32 = if saite { form_saite } else { form_mischung };
    let rauh = if saite { 5.0 } else { 14.0 };
    let mut z = Zufall(0x9E37_79B9_7F4A_7C15);
    let mut zf = Zufall(0x1234_5678_9ABC_DEF1);
    // Szenen mit Dynamik rechnet der echte Kern: Pegel, Schwelle und gezackte Kurve sind dann echt
    let mut kern = matches!(szene, "eq-dynamik" | "eq-spektral" | "eq-ausloeser" | "eq-klassisch").then(|| osynth_geraete::Instanz::neu(hh.state().geteilt.clone().expect("Anzeige"), 48_000.0, 512));
    let mut schritt = |hh: &mut Harness<Allein>, n: usize| {
        for _ in 0..n {
            if let Some(t) = hh.state().geteilt.clone() {
                let e = match &hh.state().pl.eigen {
                    Some(EigenGeraet::KanalEq(e)) => e.clone(),
                    _ => unreachable!(),
                };
                match &mut kern {
                    Some(k) => material_echt(k, &e, &mut z, rauh, form),
                    None => material(&t, &e, &mut z, rauh, form, !saite),
                }
            }
            if szene == "eq-kollision" {
                fremd.anzeige.abtastrate.store(48_000, Ordering::Relaxed);
                let s = signal(&mut zf, 5.0, form_zweite);
                fremd.anzeige.abgriff(AbgriffOrt::Nach).schreiben(&s, &s);
            }
            if szene.starts_with("eq-angleich") {
                // der Bezug: dieselbe Mischung mit mehr Bauch, weniger Präsenz und mehr Luft
                fremd.anzeige.abtastrate.store(48_000, Ordering::Relaxed);
                let s = signal(&mut zf, 14.0, form_bezug);
                fremd.anzeige.abgriff(AbgriffOrt::Nach).schreiben(&s, &s);
            }
            hh.step();
        }
    };
    schritt(&mut hh, 14);
    if matches!(szene, "eq-dynamik" | "eq-spektral") {
        // Schwelle von Hand knapp unter den Pegel am Auslöser, den der Kern gerade meldet:
        // So regelt das Band im Bild sichtbar, aber nicht am Anschlag
        let pegel = hh.state().geteilt.as_ref().map(|t| t.anzeige.eq.ausloeser_db(2)).unwrap_or(-200.0) as f64;
        if pegel > -150.0
            && let Some(EigenGeraet::KanalEq(e)) = &mut hh.state_mut().pl.eigen
            && let Some(band) = e.band_mut(2)
        {
            band.schwelle_auto = false;
            band.schwelle_db = (pegel - if szene == "eq-spektral" { 10.0 } else { 5.0 }).round();
        }
        schritt(&mut hh, 14);
    }
    match szene {
        "eq-punkt" | "eq-klaviatur" => {
            let p = wo(&mut hh, "Band 3");
            maus(&mut hh, p, None);
            schritt(&mut hh, 4);
        }
        "eq-kontext" => {
            let p = wo(&mut hh, "Band 2");
            maus(&mut hh, p, Some(PointerButton::Secondary));
            schritt(&mut hh, 4);
        }
        "eq-kanal" => {
            let p = wo(&mut hh, "Kanal: Links");
            maus(&mut hh, p, Some(PointerButton::Primary));
            schritt(&mut hh, 4);
        }
        "eq-formleiste" => {
            let p = wo(&mut hh, "Band 3");
            maus(&mut hh, p, None);
            schritt(&mut hh, 4);
            let p = wo(&mut hh, "Form wählen");
            maus(&mut hh, p, Some(PointerButton::Primary));
            schritt(&mut hh, 4);
        }
        "eq-angleich-2" | "eq-angleich-3" => {
            // genug Material für beide Spektren
            schritt(&mut hh, 40);
            if szene == "eq-angleich-3" {
                let p = wo(&mut hh, "Angleichen ›");
                maus(&mut hh, p, Some(PointerButton::Primary));
                let t = std::time::Instant::now();
                while eigen::eq::angleich::vorschlag(&hh.ctx, &id).is_none() {
                    assert!(t.elapsed() < std::time::Duration::from_secs(60), "der Angleich rechnet nicht fertig");
                    std::thread::sleep(std::time::Duration::from_millis(30));
                    hh.step();
                }
                schritt(&mut hh, 3);
            }
        }
        "eq-greifen" => {
            // die Maus ruht über dem Spektrum: Nach der Wartezeit friert es ein
            let display = hh.query_all_by_label("Kanal-EQ Display").next().map(|n| n.rect()).expect("Display");
            let a = eigen::eq::achsen_gross(display, 12.0);
            maus(&mut hh, pos2(a.x_von(1200.0), display.bottom() - 90.0), None);
            schritt(&mut hh, (eigen::eq::analyzer::GREIF_VERZUG_S * 60.0) as usize + 12);
            assert!(eigen::eq::analyzer::gefroren(&hh.ctx, &id), "das Spektrum ist nicht eingefroren");
        }
        _ => {}
    }
    if !matches!(szene, "eq-punkt" | "eq-klaviatur" | "eq-kontext" | "eq-kanal" | "eq-greifen" | "eq-formleiste") {
        hh.event(Event::PointerMoved(pos2(-10.0, -10.0)));
        schritt(&mut hh, 3);
    }
    speichern(&mut hh, aus, szene, b, h, ppp);
}

fn speichern<S>(hh: &mut Harness<S>, aus: &std::path::Path, szene: &str, b: f32, h: f32, ppp: f32) {
    let img = hh.render().unwrap();
    let ziel = aus.join(format!("{szene}-{b}x{h}@{ppp}.png"));
    img.save(&ziel).unwrap();
    println!("{}", ziel.display());
}

// ---------------------------------------------------------------------------
// Musterblatt der gemeinsamen Bausteine
// ---------------------------------------------------------------------------

fn bausteine(aus: &std::path::Path, b: f32, h: f32, ppp: f32) {
    use vorbild::{Buckelfeld, LaschenArt, Palette, ReglerBild, Symbol, Vorsatz};
    let mut hh = Harness::builder().with_size(vec2(b, h)).with_pixels_per_point(ppp).with_step_dt(1.0 / 60.0).with_context_setup(theme::einrichten).wgpu().build_ui(|ui| {
        let pal = Palette::EQ;
        let r = ui.ctx().content_rect();
        let p = ui.painter().clone();
        vorbild::grund(&p, &pal, r, r.center().y);
        let titel = |x: f32, y: f32, t: &str| {
            p.text(pos2(x, y), egui::Align2::LEFT_CENTER, t, theme::schrift_medium(theme::FS_NEBEN), pal.text_schwach);
        };
        let id = egui::Id::unique("muster");
        // Zeile 1: flache Regler
        titel(24.0, 22.0, "regler_flach: ab Anfang, ab Mitte, gedimmt, betont; bereichsring");
        for (k, (wert, ab_mitte, gedimmt, betont)) in [(0.3, false, false, false), (0.72, true, false, false), (0.3, true, false, false), (0.6, false, true, false), (0.8, false, false, true)].into_iter().enumerate() {
            let mut bild = ReglerBild::neu(pos2(64.0 + 86.0 * k as f32, 78.0), 54.0, [vorbild::hex(0x3f9be3), vorbild::hex(0xcc42e8), vorbild::hex(0x62e24c), vorbild::hex(0xffffff), vorbild::hex(0xc09112)][k]).gedimmt(gedimmt);
            bild.ab_mitte = ab_mitte;
            bild.betont = betont;
            vorbild::regler_flach_zeichnen(&p, &pal, &bild, wert);
        }
        let gm = pos2(64.0 + 86.0 * 5.0 + 20.0, 78.0);
        vorbild::bereichsring(&p, &pal, gm, 86.0, 9.0, Some((0.66, 0.42)), Some(0.55));
        vorbild::regler_flach_zeichnen(&p, &pal, &ReglerBild::neu(gm, 64.0, vorbild::hex(0xcc42e8)).ab_mitte(), 0.66);
        // Zeile 2: plastische Regler mit Keil
        titel(24.0, 138.0, "regler_plastisch: mit Ring 67, ohne Ring, klein mit Ring 49, betont");
        for (k, (wert, d, ring, betont)) in [(0.12, 54.0, 67.0, false), (0.5, 54.0, 0.0, false), (0.85, 38.0, 49.0, false), (0.65, 54.0, 67.0, true)].into_iter().enumerate() {
            let mut bild = ReglerBild::neu(pos2(70.0 + 96.0 * k as f32, 200.0), d, pal.akzent);
            bild.betont = betont;
            vorbild::regler_plastisch_zeichnen(&p, &pal, &bild, ring, wert);
        }
        // Meter
        titel(470.0, 138.0, "meter: Verlauf, Segmente");
        vorbild::meter(&p, &pal, egui::Rect::from_min_size(pos2(480.0, 156.0), vec2(6.0, 90.0)), 0.7, Some(0.84), None);
        vorbild::meter(&p, &pal, egui::Rect::from_min_size(pos2(492.0, 156.0), vec2(6.0, 90.0)), 0.55, Some(0.7), None);
        vorbild::meter(&p, &pal, egui::Rect::from_min_size(pos2(520.0, 156.0), vec2(12.5, 90.0)), 0.7, Some(0.84), Some((3.0, 1.0)));
        vorbild::meter(&p, &pal, egui::Rect::from_min_size(pos2(536.0, 156.0), vec2(12.5, 90.0)), 0.5, None, Some((3.0, 1.0)));
        // Zeile 3: Knöpfe und Schalter
        titel(24.0, 268.0, "symbolknopf, textknopf, textlink, leuchtschalter, schaltfeld, schieber");
        let mut x = 24.0;
        for (k, s) in [Symbol::Ein, Symbol::Kreuz, Symbol::Kopfhoerer, Symbol::Schere, Symbol::Zahnraeder, Symbol::Balken, Symbol::DoppelRechts, Symbol::Klaviatur, Symbol::Stift, Symbol::Vollbild, Symbol::Rueckgaengig, Symbol::Wiederholen, Symbol::Schneeflocke, Symbol::Phase, Symbol::Punkte, Symbol::Umgehen, Symbol::Greifen, Symbol::Kollision, Symbol::Extern, Symbol::Bereich, Symbol::Groesse, Symbol::Liste, Symbol::Welle].into_iter().enumerate() {
            vorbild::symbolknopf(ui, &pal, id.with(("s", k)), egui::Rect::from_min_size(pos2(x, 284.0), vec2(20.0, 20.0)), s, "Symbol", None, true);
            x += 26.0;
        }
        vorbild::textknopf(ui, &pal, id.with("t1"), egui::Rect::from_min_size(pos2(24.0, 318.0), vec2(84.0, 23.0)), Vorsatz::Symbol(Symbol::Bereich), "Frei", "Beispiel", false);
        vorbild::textknopf(ui, &pal, id.with("t2"), egui::Rect::from_min_size(pos2(116.0, 318.0), vec2(92.0, 23.0)), Vorsatz::SymbolPunkt(Symbol::Kreise(0), vorbild::hex(0xecc631)), "Stereo", "Beispiel", false);
        vorbild::textknopf(ui, &pal, id.with("t3"), egui::Rect::from_min_size(pos2(216.0, 318.0), vec2(84.0, 23.0)), Vorsatz::Punkt(vorbild::hex(0x62e24c)), "Gitarre", "Beispiel", true);
        vorbild::textlink(ui, &pal, id.with("l1"), pos2(330.0, 329.0), egui::Align2::LEFT_CENTER, "Kopieren", "Beispiel", pal.text, true);
        vorbild::textlink(ui, &pal, id.with("l2"), pos2(410.0, 329.0), egui::Align2::LEFT_CENTER, "Wiederholen", "Beispiel", pal.text, false);
        vorbild::leuchtschalter(ui, &pal, id.with("ls1"), egui::Rect::from_min_size(pos2(24.0, 352.0), vec2(46.0, 22.0)), None, "Vor", "Beispiel", true, vorbild::hex(0xedb809));
        vorbild::leuchtschalter(ui, &pal, id.with("ls2"), egui::Rect::from_min_size(pos2(76.0, 352.0), vec2(50.0, 22.0)), None, "Nach", "Beispiel", false, vorbild::hex(0xedb809));
        vorbild::leuchtschalter(ui, &pal, id.with("ls3"), egui::Rect::from_min_size(pos2(132.0, 352.0), vec2(96.0, 22.0)), Some(Symbol::Schneeflocke), "Einfrieren", "Beispiel", true, pal.blau);
        for (k, (s, an, farbe)) in [(Symbol::Phase, true, pal.blau), (Symbol::Punkte, false, pal.akzent), (Symbol::Punkte, true, vorbild::hex(0x8f8a96))].into_iter().enumerate() {
            vorbild::schaltfeld(ui, &pal, id.with(("sf", k)), egui::Rect::from_min_size(pos2(250.0 + 19.0 * k as f32, 356.0), vec2(19.0, 14.0)), Some(s), "", "Beispiel", an, farbe, (k == 0, k == 2));
        }
        vorbild::schieber(ui, &pal, id.with("sch"), egui::Rect::from_min_size(pos2(330.0, 359.0), vec2(58.0, 8.0)), "Beispiel", 0.5, 0.62, 0.5);
        vorbild::schieber_senkrecht(ui, &pal, id.with("schs"), egui::Rect::from_min_size(pos2(640.0, 290.0), vec2(7.0, 88.0)), "Beispiel", 0.0, 0.6, Some(0.45), (vorbild::hex(0x638e06), vorbild::hex(0xd98a1c)));
        vorbild::schild(&p, &pal, pos2(700.0, 350.0), "281 Hz", false);
        vorbild::schild(&p, &pal, pos2(760.0, 350.0), "A4", true);
        // Zeile 4: Buckelfeld, Lasche, Fußleiste, Aufklappfeld
        titel(24.0, 398.0, "buckelfeld, lasche (hängend, stehend), fussleiste, aufklappfeld");
        let feld = Buckelfeld { rect: egui::Rect::from_min_size(pos2(24.0, 440.0), vec2(300.0, 70.0)), buckel_x: 174.0, halb: 150.0, oben: 22.0, unten: 6.0, radius: 12.0 };
        vorbild::buckelfeld(&p, &pal, &feld, vorbild::hex(0x3f9be3));
        vorbild::lasche(&p, &pal, egui::Rect::from_min_size(pos2(390.0, 414.0), vec2(120.0, 34.0)), LaschenArt::Haengend, 30.0);
        let fuss = egui::Rect::from_min_max(pos2(0.0, r.bottom() - 23.0), r.max);
        vorbild::fussleiste(&p, &pal, fuss);
        vorbild::lasche(&p, &pal, egui::Rect::from_min_max(pos2(400.0, fuss.top() - 1.0), pos2(520.0, fuss.bottom())), LaschenArt::Stehend, 22.0);
        vorbild::strich_ueber(&p, 560.0, 600.0, fuss.top() - 2.0, pal.rot_hell);
        vorbild::aufklappfeld(ui, &pal, id.with("k"), egui::Rect::from_min_max(pos2(540.0, fuss.top() - 96.0), pos2(616.0, fuss.top())), 38.0);
    });
    hh.step();
    hh.step();
    speichern(&mut hh, aus, "eq-bausteine", b, h, ppp);
}

// ---------------------------------------------------------------------------
// Ganze App (Demo „Nachtfahrt“)
// ---------------------------------------------------------------------------

/// Kanal-EQ auf „Bass“ der Demo, mit Material; je Szene Fenster, Kette oder Mixer.
pub fn app(hh: &mut Harness<App>, szene: &str, klick: &dyn Fn(&mut Harness<App>, &str)) {
    let e = vier();
    let (id, t) = {
        let p = &mut hh.state_mut().sitzung_mut().projekt;
        let s = p.spuren.iter_mut().find(|s| s.name == "Bass").expect("Demo hat eine Spur „Bass“");
        s.kanal.geraete.retain(|g| g.eigen_art() != Some(EigenArt::KanalEq));
        let pl = s.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
        pl.eigen = Some(EigenGeraet::KanalEq(e.clone()));
        (pl.id.clone(), geteilt_fuer(&e, 0.0))
    };
    eigen::anzeige_vorgeben(&hh.ctx, &id, t.clone());
    hh.step();
    match szene {
        "eq-app-kette" => {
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
        }
        "eq-app-mixer" => {}
        _ => {
            eigen::oeffnen(&hh.ctx, &id);
            eigen::eq::waehlen(&hh.ctx, &id, Some(1));
        }
    }
    let mut z = Zufall(0x9E37_79B9_7F4A_7C15);
    for _ in 0..14 {
        material(&t, &e, &mut z, 14.0, form_mischung, true);
        hh.step();
    }
    hh.event(Event::PointerMoved(pos2(-10.0, -10.0)));
    for _ in 0..3 {
        material(&t, &e, &mut z, 14.0, form_mischung, true);
        hh.step();
    }
}
