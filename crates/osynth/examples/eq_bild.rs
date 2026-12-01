//! Bilder des Kanal-EQ und der Verankerung eigener Geräte, ohne Fenster (egui_kittest/wgpu).
//! Nie hörbar: Die App läuft ohne Audio-Gerät, das Spektrum kommt aus erzeugtem Material.
//!
//! `cargo run -p osynth --example eq_bild -- <ordner> <breite> <hoehe> <ppp> <szene>`
//!
//! Szenen mit dem Fenster allein (Breite × Höhe ist die Fenstergröße):
//! `fenster` (mehrere Bänder, Spektrum, nichts gewählt), `fenster-band` (Glocke gewählt,
//! Bedienfeld offen), `fenster-dynamik` (dynamisches Band gewählt, zweite Zeile des
//! Bedienfelds), `fenster-leer` (neu eingefügt, ohne Daten aus der Engine), `fenster-umgangen`,
//! `fenster-auto` (dynamisches Band mit automatischer Schwelle auf gleichmäßigem Material: Das
//! Band arbeitet mit der halben Dynamik, ge-16).
//! Szenen mit der ganzen App (Breite × Höhe ist der Monitor): `app-fenster` (Fenster über dem
//! Arrangement), `kette` (Geräte-Kette mit Kurzfassung), `mixer` (EQ-Vorschau im Kanalzug),
//! `mixer-viele` (20 Kanäle), `menue` (Plugin-Menü mit der Gruppe „OSYNTH“), `leiste` (Leiste
//! „Plugins“), `insert-klick` und `insert-klick-kompressor` (Mixer nach einem einfachen Klick
//! auf den Insert des Kanal-EQ bzw. des Kompressors von „Bass“: Das Fenster ist offen, ge-06).
//! Mit `OSYNTH_BILD_DEMO=1` laufen die App-Szenen (außer `mixer-viele`) im Demo-Projekt
//! „Nachtfahrt“ statt in einem Projekt ohne Clips: Kanal-EQs und Kompressoren kommen auf dessen
//! Spuren, „Bass“ hört auf „Kick“.
//! Ergebnis: `<ordner>/<szene>-<breite>x<hoehe>@<ppp>.png` (physische Pixel).
use eframe::egui::{self, Event, Modifiers, PointerButton, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::app::{App, Start};
use osynth::eigen;
use osynth::theme;
use osynth::zustand::UntenReiter;
use osynth_geraete::eq::soll;
use osynth_geraete::{AbgriffOrt, Geteilt};
use osynth_modell::*;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;

/// Beispiel-Einstellung: Hochpass, Tiefen-Shelf, zwei Glocken (eine dynamisch an der
/// Sidechain), Höhen-Shelf, eine ausgeschaltete Kerbe.
fn beispiel() -> EqEinstellung {
    let mut e = EqEinstellung::default();
    let band = |e: &mut EqEinstellung, f: f64, typ: EqTyp, gain: f64, q: f64| {
        let p = e.band_anlegen(f).unwrap();
        let b = e.band_mut(p).unwrap();
        b.typ = typ;
        b.gain_db = gain;
        b.q = q;
        p
    };
    let hp = band(&mut e, 32.0, EqTyp::Hochpass, 0.0, 0.707);
    e.band_mut(hp).unwrap().flanke = 24;
    band(&mut e, 95.0, EqTyp::TiefenRegal, 3.5, 0.707);
    band(&mut e, 280.0, EqTyp::Glocke, -4.5, 1.6);
    let d = band(&mut e, 2400.0, EqTyp::Glocke, 3.0, 0.9);
    {
        let b = e.band_mut(d).unwrap();
        b.dynamik_db = -6.0;
        b.dyn_quelle = DynQuelle::Sidechain;
        b.schwelle_auto = false;
        b.schwelle_db = -32.0;
    }
    band(&mut e, 9500.0, EqTyp::HoehenRegal, 4.0, 0.707);
    let k = band(&mut e, 640.0, EqTyp::Kerbe, 0.0, 6.0);
    e.band_mut(k).unwrap().an = false;
    e
}

/// Einfache Einstellungen für die Vorschau im Mixer.
fn kurve(nr: usize) -> EqEinstellung {
    let mut e = EqEinstellung::default();
    let mut band = |f: f64, typ: EqTyp, gain: f64, q: f64| {
        let p = e.band_anlegen(f).unwrap();
        let b = e.band_mut(p).unwrap();
        (b.typ, b.gain_db, b.q) = (typ, gain, q);
    };
    match nr % 4 {
        0 => {
            band(45.0, EqTyp::Hochpass, 0.0, 0.707);
            band(3200.0, EqTyp::Glocke, 4.0, 1.2);
        }
        1 => {
            band(120.0, EqTyp::TiefenRegal, 5.0, 0.707);
            band(600.0, EqTyp::Glocke, -5.0, 2.0);
            band(8000.0, EqTyp::HoehenRegal, 3.0, 0.707);
        }
        2 => {
            band(250.0, EqTyp::Glocke, -3.5, 0.8);
            band(12_000.0, EqTyp::Tiefpass, 0.0, 0.707);
        }
        _ => {
            band(80.0, EqTyp::Glocke, 6.0, 1.4);
            band(1500.0, EqTyp::Glocke, -2.5, 0.7);
            band(10_000.0, EqTyp::HoehenRegal, 4.5, 0.707);
        }
    }
    e
}

// ---------------------------------------------------------------------------
// Erzeugtes Material für den Analyzer (statt Ton aus der Engine)
// ---------------------------------------------------------------------------

/// Kleiner Zufallsgenerator (xorshift), damit die Bilder gleich bleiben.
struct Zufall(u64);
impl Zufall {
    fn f(&mut self) -> f32 {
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

/// Signal, dessen Spektrum im Analyzer (mit dessen Neigung) der Form `ziel_db(f)` folgt.
fn signal(z: &mut Zufall, ziel_db: impl Fn(f32) -> f32) -> Vec<f32> {
    const N: usize = 8192;
    let sr = 48_000.0;
    let (mut re, mut im) = (vec![0.0f32; N], vec![0.0f32; N]);
    for k in 1..N / 2 {
        let f = k as f32 * sr / N as f32;
        let neigung = 4.5 * (f / 1000.0).log2();
        let db = ziel_db(f) - neigung + (z.f() - 0.5) * 14.0;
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

/// Ein Bild lang „Ton“: Abgriffe vor und nach dem EQ und der Sidechain füllen, Pegel setzen.
fn material(t: &Geteilt, e: &EqEinstellung, z: &mut Zufall) {
    let az = &t.anzeige;
    az.abtastrate.store(48_000, Ordering::Relaxed);
    az.sidechain_da.store(true, Ordering::Relaxed);
    az.bloecke.fetch_add(1, Ordering::Relaxed);
    // Mischung: kräftiger Bass, sanft fallende Mitten, Luft bis 16 kHz
    let form = |f: f32| {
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
    };
    let dyn_db: Vec<(EqBand, f64)> = e.baender.iter().filter(|b| b.dynamisch()).map(|b| (b.clone(), az.band_dyn_db[b.platz as usize].lesen() as f64)).collect();
    let mut seed = Zufall(z.0);
    let vor = signal(z, form);
    // dasselbe Material (gleiche Zufallsfolge) durch die Kurve des EQ
    let nach = signal(&mut seed, |f| {
        let mut db = form(f) + soll::gesamt_db(e, f as f64) as f32;
        for (b, d) in &dyn_db {
            db += (soll::band_db(b, soll::band_gain(e, b) + d, f as f64) - soll::band_db(b, soll::band_gain(e, b), f as f64)) as f32;
        }
        db
    });
    // Sidechain: Kick mit Grundton bei 55 Hz und etwas Anschlag
    let sc = signal(z, |f| {
        let mut db = -30.0 - 13.0 * ((f / 55.0).log2()).abs().powf(1.15);
        db = db.max(-78.0 + 14.0 * (-((f / 3500.0).log2()).powi(2) / 1.5).exp());
        if f > 12_000.0 {
            db -= 30.0 * (f / 12_000.0).log2();
        }
        db
    });
    az.abgriff(AbgriffOrt::Vor).schreiben(&vor, &vor);
    az.abgriff(AbgriffOrt::Nach).schreiben(&nach, &nach);
    az.abgriff(AbgriffOrt::Sidechain).schreiben(&sc, &sc);
    az.aus_spitze[0].setzen(0.42);
    az.aus_spitze[1].setzen(0.36);
}

fn geteilt_fuer(e: &EqEinstellung) -> Arc<Geteilt> {
    let t = Geteilt::neu(&EigenGeraet::KanalEq(e.clone()));
    for b in e.baender.iter().filter(|b| b.dynamisch()) {
        t.anzeige.band_dyn_db[b.platz as usize].setzen(-3.4);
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
}

fn fenster_allein(aus: &std::path::Path, b: f32, h: f32, ppp: f32, szene: &str) {
    let mut kanal = Kanal::default();
    let pl = kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
    let leer = szene == "fenster-leer";
    if !leer {
        let mut e = beispiel();
        if szene == "fenster-auto" {
            // dynamische Glocke hört auf das eigene Signal, Schwelle automatisch
            let b = e.band_mut(3).unwrap();
            b.schwelle_auto = true;
            b.dyn_quelle = DynQuelle::Eigen;
        }
        pl.eigen = Some(EigenGeraet::KanalEq(e));
        pl.sidechain.push(SidechainQuelle { kanal: "kick".into(), abgriff: Abgriff::VorFader });
    }
    pl.umgangen = szene == "fenster-umgangen";
    let e = match &pl.eigen {
        Some(EigenGeraet::KanalEq(e)) => e.clone(),
        _ => unreachable!(),
    };
    let geteilt = (!leer).then(|| geteilt_fuer(&e));
    if let (true, Some(t)) = (szene == "fenster-auto", &geteilt) {
        // gleichmäßiges Material: halbe Dynamik (die Schwelle liegt 6 dB unter dem Durchschnitt)
        t.anzeige.band_dyn_db[3].setzen(-3.0);
    }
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
                let mut d = eigen::Inhalt { pl: &mut z.pl, kanal_name: "Bass", sc_wahl: &z.wahl, status: &z.status, geteilt: z.geteilt.as_deref(), schliessbar: false };
                eigen::inhalt(&mut kind, &mut d);
            },
            zustand,
        );
    match szene {
        "fenster-band" => eigen::eq::waehlen(&hh.ctx, &id, Some(2)),
        "fenster-dynamik" | "fenster-auto" => eigen::eq::waehlen(&hh.ctx, &id, Some(3)),
        _ => {}
    }
    let mut z = Zufall(0x9E37_79B9_7F4A_7C15);
    for _ in 0..14 {
        if let Some(t) = hh.state().geteilt.clone() {
            material(&t, &e, &mut z);
        }
        hh.step();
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
// Ganze App
// ---------------------------------------------------------------------------

fn klick_bei(hh: &mut Harness<App>, p: egui::Pos2) {
    hh.event(Event::PointerMoved(p));
    hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    hh.step();
    hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    for _ in 0..4 {
        hh.step();
    }
}

fn klick(hh: &mut Harness<App>, name: &str) {
    hh.step();
    let p = hh.query_all_by_label(name).last().map(|n| n.rect().center()).unwrap_or_else(|| panic!("{name} fehlt"));
    klick_bei(hh, p);
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let aus = PathBuf::from(&a[1]);
    let (b, h, ppp): (f32, f32, f32) = (a[2].parse().unwrap(), a[3].parse().unwrap(), a[4].parse().unwrap());
    let szene = a[5].clone();
    std::fs::create_dir_all(&aus).unwrap();
    if szene.starts_with("fenster") {
        return fenster_allein(&aus, b, h, ppp, &szene);
    }
    let tmp = std::env::temp_dir().join(format!("osynth-eq-bild-{}-{szene}-{b}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let demo = std::env::var_os("OSYNTH_BILD_DEMO").is_some() && szene != "mixer-viele";
    let start = if demo { Start::Demo(None) } else { Start::Vorfuehrung { ordner: tmp.join("Projekt"), mitschnitt: tmp.join("leer.wav") } };
    let app = App::aufbauen(&egui::Context::default(), None, start);
    let mut hh = Harness::builder()
        .with_size(vec2(b, h))
        .with_pixels_per_point(ppp)
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(theme::einrichten)
        .wgpu()
        .build_ui_state(|ui, app: &mut App| app.zeichnen(ui, None), app);
    for _ in 0..5 {
        hh.step();
    }
    // Projekt: ein paar Spuren und Busse, Kanal-EQs mit verschiedenen Kurven
    let viele = szene == "mixer-viele";
    let mut eq_id = String::new();
    hh.state_mut().einstellen(|p, auswahl, reiter| {
        if demo {
            // Demo „Nachtfahrt“: Geräte auf die vorhandenen Spuren, Busse und den Master
            for (i, s) in p.spuren.iter_mut().enumerate() {
                if i % 3 != 1 {
                    let g = s.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
                    g.eigen = Some(EigenGeraet::KanalEq(if s.name == "Bass" { beispiel() } else { kurve(i) }));
                    g.umgangen = s.name == "Lead";
                    if s.name == "Bass" {
                        eq_id = g.id.clone();
                    }
                }
                if s.name == "Bass" || s.name == "Vocal Chop" {
                    s.kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor);
                }
            }
            if let Some(bus) = p.busse.first_mut() {
                bus.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq).eigen = Some(EigenGeraet::KanalEq(kurve(1)));
            }
            p.master.eigenes_geraet_hinzufuegen(EigenArt::KanalEq).eigen = Some(EigenGeraet::KanalEq(kurve(2)));
            let kick = p.spuren[0].id.clone();
            let bass = p.spuren.iter_mut().find(|s| s.name == "Bass").unwrap();
            auswahl.spur = Some(bass.id.clone());
            if let Some(g) = bass.kanal.geraete.iter_mut().find(|g| g.id == eq_id) {
                g.sidechain.push(SidechainQuelle { kanal: kick, abgriff: Abgriff::VorFader });
            }
            *reiter = if matches!(szene.as_str(), "kette" | "menue") { UntenReiter::Geraete } else { UntenReiter::Mixer };
            return;
        }
        let namen: Vec<String> = if viele {
            (1..=17).map(|i| ["Kick", "Snare", "Hats", "Toms", "Bass", "Sub", "Pad", "Keys", "Lead", "Pluck", "Vox", "Chor", "Gitarre", "FX", "Perc", "Stab", "Atmo"][i - 1].to_string()).collect()
        } else {
            ["Kick", "Snare", "Hats", "Bass", "Pad", "Lead", "Vox"].iter().map(|s| s.to_string()).collect()
        };
        for (i, n) in namen.iter().enumerate() {
            let art = if matches!(n.as_str(), "Bass" | "Pad" | "Lead" | "Keys" | "Sub" | "Pluck" | "Stab") { SpurArt::Midi } else { SpurArt::Audio };
            let s = p.spur_hinzufuegen(n, art);
            s.farbe = (i % 9) as u8;
            if i % 3 != 1 {
                let g = s.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
                g.eigen = Some(EigenGeraet::KanalEq(if n == "Bass" { beispiel() } else { kurve(i) }));
                g.umgangen = n == "Lead";
                if n == "Bass" {
                    eq_id = g.id.clone();
                }
            }
            if n == "Bass" || n == "Vox" {
                s.kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor);
            }
            s.kanal.lautstaerke_db = [-3.0, -6.5, -9.0, -4.0, -8.0, -5.5, -2.0][i % 7];
        }
        let drums = p.bus_hinzufuegen("Drums");
        drums.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq).eigen = Some(EigenGeraet::KanalEq(kurve(1)));
        let drums = drums.id.clone();
        p.bus_hinzufuegen("Hall").ist_return = true;
        for s in p.spuren.iter_mut().take(3) {
            s.kanal.ausgang = Ausgang::Bus(drums.clone());
        }
        p.master.eigenes_geraet_hinzufuegen(EigenArt::KanalEq).eigen = Some(EigenGeraet::KanalEq(kurve(2)));
        let bass = p.spuren.iter().find(|s| s.name == "Bass").unwrap();
        let kick = p.spuren[0].id.clone();
        auswahl.spur = Some(bass.id.clone());
        *reiter = if matches!(szene.as_str(), "kette" | "menue") { UntenReiter::Geraete } else { UntenReiter::Mixer };
        let bass_id = bass.id.clone();
        if let Some(g) = p.spur_mut(&bass_id).and_then(|s| s.kanal.geraete.first_mut()) {
            g.sidechain.push(SidechainQuelle { kanal: kick, abgriff: Abgriff::VorFader });
        }
    });
    for _ in 0..4 {
        hh.step();
    }
    let e = beispiel();
    let t = geteilt_fuer(&e);
    eigen::anzeige_vorgeben(&hh.ctx, &eq_id, t.clone());
    match szene.as_str() {
        "app-fenster" => {
            eigen::oeffnen(&hh.ctx, &eq_id);
            eigen::eq::waehlen(&hh.ctx, &eq_id, Some(2));
        }
        "menue" => klick(&mut hh, "Gerät hinzufügen"),
        "leiste" => klick(&mut hh, "Plugins"),
        "insert-klick" | "insert-klick-kompressor" => {
            // ein einfacher Klick auf den Insert im Kanalzug von „Bass“ (Kanal-EQ, darunter der
            // Kompressor): Das Fenster geht auf. Die Inserts stehen unter der EQ-Vorschau.
            hh.step();
            let bass = hh.state().projekt().spuren.iter().filter(|s| s.kanal.geraete.iter().any(|g| g.eigen_art() == Some(EigenArt::KanalEq))).position(|s| s.name == "Bass").expect("Bass hat einen Kanal-EQ");
            let feld = hh.query_all_by_label("Kanal-EQ öffnen").nth(bass).expect("EQ-Vorschau von Bass").rect();
            let reihe = if szene == "insert-klick" { 0.0 } else { 1.0 };
            klick_bei(&mut hh, egui::pos2(feld.center().x + 10.0, feld.bottom() + 5.0 + 9.5 + 24.0 * reihe));
            let offen: Vec<bool> = hh.state().projekt().spuren.iter().find(|s| s.name == "Bass").unwrap().kanal.geraete.iter().map(|g| eigen::ist_offen(&hh.ctx, &g.id)).collect();
            assert_eq!(offen, if szene == "insert-klick" { [true, false] } else { [false, true] }, "der Klick auf den Insert hat das Fenster nicht geöffnet");
        }
        _ => {}
    }
    let mut z = Zufall(0x9E37_79B9_7F4A_7C15);
    for _ in 0..if szene == "leiste" || szene == "menue" { 70 } else { 14 } {
        material(&t, &e, &mut z);
        hh.step();
        if szene == "leiste" || szene == "menue" {
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
    }
    // (bei den Insert-Szenen bleibt die Maus auf dem geklickten Insert stehen)
    if !szene.starts_with("insert-klick") {
        hh.event(Event::PointerMoved(egui::pos2(-10.0, -10.0)));
    }
    for _ in 0..3 {
        material(&t, &e, &mut z);
        hh.step();
    }
    speichern(&mut hh, &aus, &szene, b, h, ppp);
    let _ = std::fs::remove_dir_all(&tmp);
}
