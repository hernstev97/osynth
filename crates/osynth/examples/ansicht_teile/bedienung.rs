//! Bilder für den Bericht zu OSY-118 bis OSY-123 (`docs/bilder/osy-118-bedienung/`), ohne
//! Fenster und nie hörbar:
//! * Alle 9 eigenen Geräte in ihrer direkt bedienbaren Form im Geräte-Bereich (OSY-118)
//! * Fester Logic-Inspektor links mit zwei Kanalzügen + Plugins-Leiste rechts daneben (OSY-119)
//! * Inspektor mit Klick auf Send → Send-Bus rechts + durchsuchbares Insert-Menü am Platz (OSY-119)
//! * Insert-Kontextmenü mit „Ersetzen …“ (OSY-120)
use crate::{kanal_eq, limiter, multiband};
use eframe::egui::{self, Event, Modifiers, PointerButton, Pos2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::app::{App, Start};
use osynth::eigen;
use osynth::mixer::KanalId;
use osynth::theme;
use osynth::zustand::UntenReiter;
use osynth_geraete::{Geteilt, Instanz};
use osynth_modell::*;
use std::f32::consts::TAU;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;

pub fn dabei(szene: &str) -> bool {
    szene.starts_with("bed-")
}

/// Erzeugt ein musikalisches Drum+Bass-Prüfsignal und schickt es offline durch `Instanz`, damit
/// Verläufe, Spitzen- und Pegelminderungs-Meter realistische Werte zeigen.
fn dsp_fuettern(e: &EigenGeraet, bloecke: usize) -> Arc<Geteilt> {
    let t = Geteilt::neu(e);
    let sr = 48_000.0;
    let n = 256usize;
    let mut inst = Instanz::neu(t.clone(), sr, n);
    let mut l = vec![0.0f32; n];
    let mut r = vec![0.0f32; n];
    let mut sample_i = 0usize;
    let schlag = (sr * 0.25) as usize; // Sechzehntel bei 120 BPM
    for _ in 0..bloecke {
        for k in 0..n {
            let pos = sample_i % schlag;
            let stufe = (sample_i / schlag) % 8;
            let ts = pos as f32 / sr as f32;
            let schlag_env = if stufe % 2 == 0 { (-ts * 22.0).exp() } else { 0.45 * (-ts * 38.0).exp() };
            let f_kick = 54.0 + 130.0 * (-ts * 45.0).exp();
            let kick = (TAU * f_kick * ts).sin() * schlag_env * 0.92;
            let t_ges = sample_i as f32 / sr as f32;
            let bass = (TAU * 110.0 * t_ges).sin() * 0.32 + (TAU * 220.0 * t_ges).sin() * 0.14;
            let hi = ((TAU * 4200.0 * t_ges).sin() * 0.16 + (TAU * 6800.0 * t_ges).sin() * 0.10) * (-ts * 55.0).exp();
            l[k] = (kick + bass + hi * 1.1) * 0.95;
            r[k] = (kick + bass * 0.92 + hi * 0.85) * 0.95;
            sample_i += 1;
        }
        inst.prozess(&mut l, &mut r, None);
    }
    t
}

fn demo_harness(b: f32, h: f32, ppp: f32) -> Harness<'static, App> {
    let app = App::aufbauen(&egui::Context::default(), None, Start::Demo(None));
    let mut hh = Harness::builder()
        .with_size(vec2(b, h))
        .with_pixels_per_point(ppp)
        .with_step_dt(1.0 / 60.0)
        .with_accessibility_check(false)
        .with_context_setup(|ctx| theme::einrichten(ctx))
        .wgpu()
        .build_ui_state(|ui, app: &mut App| app.zeichnen(ui, None), app);
    osynth::geraete::plugin_liste_setzen(&hh.ctx, Vec::new());
    for _ in 0..6 {
        hh.step();
    }
    hh
}

fn klick_pos(hh: &mut Harness<App>, p: Pos2) {
    hh.event(Event::PointerMoved(p));
    hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    hh.step();
    hh.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    for _ in 0..6 {
        hh.step();
    }
}

fn klick_label(hh: &mut Harness<App>, label: &str) {
    hh.step();
    let p = hh
        .query_all_by_label(label)
        .last()
        .map(|n| n.rect().center())
        .unwrap_or_else(|| panic!("„{label}“ fehlt"));
    klick_pos(hh, p);
}

fn rechtsklick_label(hh: &mut Harness<App>, label: &str) {
    hh.step();
    let p = hh
        .query_all_by_label(label)
        .last()
        .map(|n| n.rect().center())
        .unwrap_or_else(|| panic!("„{label}“ fehlt"));
    hh.event(Event::PointerMoved(p));
    hh.event(Event::PointerButton { pos: p, button: PointerButton::Secondary, pressed: true, modifiers: Modifiers::NONE });
    hh.step();
    hh.event(Event::PointerButton { pos: p, button: PointerButton::Secondary, pressed: false, modifiers: Modifiers::NONE });
    for _ in 0..6 {
        hh.step();
    }
}

fn ausschnitt_speichern(hh: &mut Harness<App>, pfad: &Path, rect_pt: Option<egui::Rect>, ppp: f32) {
    let img = hh.render().unwrap();
    let (iw, ih) = (img.width(), img.height());
    img.save(pfad).unwrap();
    if let Some(r) = rect_pt {
        let x = ((r.left().max(0.0) * ppp).floor() as u32).min(iw.saturating_sub(1));
        let y = ((r.top().max(0.0) * ppp).floor() as u32).min(ih.saturating_sub(1));
        let w = ((r.width() * ppp).ceil() as u32).min(iw.saturating_sub(x)).max(1);
        let h = ((r.height() * ppp).ceil() as u32).min(ih.saturating_sub(y)).max(1);
        let ok = std::process::Command::new("magick")
            .arg(pfad)
            .args(["-crop", &format!("{w}x{h}+{x}+{y}"), "+repage"])
            .arg(pfad)
            .status()
            .expect("magick")
            .success();
        assert!(ok, "magick crop fehlgeschlagen für {}", pfad.display());
    }
    println!("{}", pfad.display());
}

fn geraet_bild(aus: &Path, datei: &str, art: EigenArt) {
    let (b, h, ppp) = (1600.0f32, 900.0f32, 1.5f32);
    let mut hh = demo_harness(b, h, ppp);
    // Inspektor für den fokussierten Geräte-Ausschnitt ausblenden, damit die Kette links sauber beginnt
    hh.state_mut().inspektor_mut().offen = false;

    let mut eq_mat: Option<(Arc<Geteilt>, EqEinstellung)> = None;
    let mut mb_mat: Option<(Arc<Geteilt>, MbEinstellung)> = None;
    let mut lim_mat: Option<(Arc<Geteilt>, LimiterEinstellung)> = None;

    let (bass_id, pid) = {
        // Für den Sampler zuerst ein erzeugtes Sample im Projekt speichern
        let sampler_ref = if art == EigenArt::Sampler {
            let sr = 48_000u32;
            let n = sr as usize; // 1 s musikalischer Synth-Chord mit Transienten
            let mut sl = Vec::with_capacity(n);
            let mut sr_buf = Vec::with_capacity(n);
            for i in 0..n {
                let t = i as f32 / sr as f32;
                let huelle = (1.0 - (-t * 90.0).exp()) * (-t * 2.2).exp();
                let beat = (t * 4.0).fract();
                let puls = 0.55 + 0.45 * (-beat * 9.0).exp();
                let sig = ((TAU * 220.0 * t).sin() * 0.45 + (TAU * 277.18 * t).sin() * 0.30 + (TAU * 329.63 * t).sin() * 0.25) * huelle * puls;
                sl.push(sig * 0.88);
                sr_buf.push(sig * 0.82);
            }
            let tmp_wav = aus.join("Analog Pad C3.wav");
            let spec = hound::WavSpec { channels: 2, sample_rate: sr, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
            let mut w = hound::WavWriter::create(&tmp_wav, spec).unwrap();
            for i in 0..n {
                w.write_sample(sl[i]).unwrap();
                w.write_sample(sr_buf[i]).unwrap();
            }
            w.finalize().unwrap();
            let imp = hh.state_mut().sitzung_mut().sample_importieren(&tmp_wav).unwrap();
            let _ = std::fs::remove_file(&tmp_wav);
            osynth::eigen::sampler::uebersicht_eintragen(&hh.ctx, imp.sample.inhalt.clone(), &sl, &sr_buf, sr);
            Some((imp.sample, n as u64, sr))
        } else {
            None
        };

        let p = &mut hh.state_mut().sitzung_mut().projekt;
        let s = p.spuren.iter_mut().find(|s| s.name == "Bass").expect("Bass-Spur");
        s.kanal.geraete.clear();
        let pl = s.kanal.eigenes_geraet_hinzufuegen(art);
        let t = match art {
            EigenArt::KanalEq => {
                let e = kanal_eq::vier();
                pl.eigen = Some(EigenGeraet::KanalEq(e.clone()));
                let g = Geteilt::neu(pl.eigen.as_ref().unwrap());
                eq_mat = Some((g.clone(), e));
                g
            }
            EigenArt::Kompressor => {
                if let Some(EigenGeraet::Kompressor(k)) = &mut pl.eigen {
                    k.typ = KompTyp::Klassik;
                    k.schwelle_db = -18.0;
                    k.ratio = 4.5;
                    k.makeup_db = 3.5;
                    k.attack_ms = 8.0;
                    k.release_ms = 85.0;
                    k.limiter = true;
                }
                dsp_fuettern(pl.eigen.as_ref().unwrap(), 90)
            }
            EigenArt::Werkzeug => {
                if let Some(EigenGeraet::Werkzeug(w)) = &mut pl.eigen {
                    w.gain_db = -1.5;
                    w.breite = 1.28;
                    w.bass_mono = true;
                    w.bass_mono_hz = 135.0;
                    w.dc_filter = true;
                }
                let g = Geteilt::neu(pl.eigen.as_ref().unwrap());
                g.anzeige.aus_spitze[0].setzen(0.68);
                g.anzeige.aus_spitze[1].setzen(0.61);
                g.anzeige.korrelation.setzen(0.74);
                g
            }
            EigenArt::Limiter => {
                let l = limiter::einstellung("lim-lauf");
                pl.eigen = Some(EigenGeraet::Limiter(l.clone()));
                let g = Geteilt::neu(pl.eigen.as_ref().unwrap());
                lim_mat = Some((g.clone(), l));
                g
            }
            EigenArt::Multiband => {
                let m = multiband::drei();
                pl.eigen = Some(EigenGeraet::Multiband(m.clone()));
                let g = Geteilt::neu(pl.eigen.as_ref().unwrap());
                mb_mat = Some((g.clone(), m));
                g
            }
            EigenArt::Sampler => {
                if let (Some(EigenGeraet::Sampler(e)), Some((v, frames, sr))) = (&mut pl.eigen, sampler_ref) {
                    e.sample = Some(v);
                    e.sample_frames = frames;
                    e.sample_rate = sr;
                    e.modus = SamplerModus::Classic;
                    e.start = 0.04;
                    e.ende = 0.92;
                    e.loop_modus = LoopModus::Vorwaerts;
                    e.loop_start = 0.25;
                    e.loop_ende = 0.72;
                    e.filter_an = true;
                    e.filter_cutoff_hz = 3_400.0;
                    e.filter_reso = 0.28;
                }
                let g = Geteilt::neu(pl.eigen.as_ref().unwrap());
                g.anzeige.sampler.stimmen_aktiv.store(2, Ordering::Relaxed);
                g.anzeige.sampler.abspielkoepfe[0].setzen(0.36);
                g.anzeige.sampler.abspielkoepfe[1].setzen(0.58);
                g
            }
            EigenArt::Clipper => {
                if let Some(EigenGeraet::Clipper(c)) = &mut pl.eigen {
                    c.eingang_db = 6.5;
                    c.decke_db = -3.0;
                    c.weichheit = 0.35;
                    c.ueberabtastung = LimiterUeberabtastung::X4;
                }
                dsp_fuettern(pl.eigen.as_ref().unwrap(), 900)
            }
            EigenArt::Transient => {
                if let Some(EigenGeraet::Transient(tr)) = &mut pl.eigen {
                    tr.attack = 0.58;
                    tr.sustain = -0.32;
                    tr.ausgang_db = -1.0;
                }
                dsp_fuettern(pl.eigen.as_ref().unwrap(), 900)
            }
            EigenArt::AufAb => {
                if let Some(EigenGeraet::AufAb(a)) = &mut pl.eigen {
                    a.tiefe = 0.55;
                    a.zeit = 0.85;
                    a.eingang_db = 2.0;
                }
                dsp_fuettern(pl.eigen.as_ref().unwrap(), 140)
            }
            EigenArt::LfoTool => {
                if let Some(EigenGeraet::LfoTool(l)) = &mut pl.eigen
                    && let Some(p) = osynth_modell::lfo_werks_preset("Trance Gate · 1/16 Klassik")
                {
                    **l = p;
                }
                dsp_fuettern(pl.eigen.as_ref().unwrap(), 140)
            }
            EigenArt::Reverb => {
                if let Some(EigenGeraet::Reverb(r)) = &mut pl.eigen
                    && let Some(p) = osynth_modell::reverb_werks_preset("Platte · Studio Vocal Gold")
                {
                    **r = p;
                }
                dsp_fuettern(pl.eigen.as_ref().unwrap(), 140)
            }
            EigenArt::Delay => {
                if let Some(EigenGeraet::Delay(d)) = &mut pl.eigen
                    && let Some(p) = osynth_modell::delay_werks_preset("Tape · Warmes Band-Echo")
                {
                    **d = p;
                }
                dsp_fuettern(pl.eigen.as_ref().unwrap(), 140)
            }
            EigenArt::Chorus => {
                if let Some(EigenGeraet::Chorus(c)) = &mut pl.eigen
                    && let Some(p) = osynth_modell::chorus_werks_preset("Vintage · Juno-60 Modus II")
                {
                    **c = p;
                }
                dsp_fuettern(pl.eigen.as_ref().unwrap(), 140)
            }
            EigenArt::Flanger => {
                if let Some(EigenGeraet::Flanger(f)) = &mut pl.eigen
                    && let Some(p) = osynth_modell::flanger_werks_preset("TZF · Abbey Road Nullpunkt")
                {
                    **f = p;
                }
                dsp_fuettern(pl.eigen.as_ref().unwrap(), 140)
            }
            EigenArt::Phaser => {
                if let Some(EigenGeraet::Phaser(ph)) = &mut pl.eigen
                    && let Some(p) = osynth_modell::phaser_werks_preset("Barberpole · Endlos Aufstieg ↑")
                {
                    **ph = p;
                }
                dsp_fuettern(pl.eigen.as_ref().unwrap(), 140)
            }
            EigenArt::Analyse => {
                if let Some(EigenGeraet::Analyse(an)) = &mut pl.eigen
                    && let Some(p) = osynth_modell::analyse_werks_preset("Master · Master Check")
                {
                    **an = p;
                }
                dsp_fuettern(pl.eigen.as_ref().unwrap(), 180)
            }
            EigenArt::Modular => {
                if let Some(EigenGeraet::Modular(mo)) = &mut pl.eigen
                    && let Some(p) = osynth_modell::modular_werks_preset("Ambient Drone")
                {
                    **mo = p;
                }
                dsp_fuettern(pl.eigen.as_ref().unwrap(), 40)
            }
            EigenArt::Opto2a => {
                if let Some(EigenGeraet::Opto2a(op)) = &mut pl.eigen
                    && let Some(p) = osynth_modell::opto2a_werks_preset("Vocals · Pop Lead Präsenz")
                {
                    **op = p;
                }
                dsp_fuettern(pl.eigen.as_ref().unwrap(), 140)
            }
            EigenArt::PassivEq1a => {
                if let Some(EigenGeraet::PassivEq1a(pe)) = &mut pl.eigen
                    && let Some(p) = osynth_modell::passiv_eq1a_werks_preset("Kick · Klassik-Trick 60 Hz")
                {
                    **pe = p;
                }
                dsp_fuettern(pl.eigen.as_ref().unwrap(), 140)
            }
        };
        let pid = pl.id.clone();
        let sid = s.id.clone();
        eigen::anzeige_vorgeben(&hh.ctx, &pid, t);
        (sid, pid)
    };

    hh.state_mut().einstellen(|_, auswahl, reiter| {
        KanalId::Spur(bass_id).auswaehlen(auswahl);
        *reiter = UntenReiter::Geraete;
    });
    hh.step();

    // Gerät-spezifische Auswahl & Live-Anzeige auffüllen
    if let Some((t, e)) = eq_mat {
        eigen::eq::waehlen(&hh.ctx, &pid, Some(1));
        let mut z = kanal_eq::Zufall(0x9E37_79B9_7F4A_7C15);
        for _ in 0..14 {
            kanal_eq::material(&t, &e, &mut z, 14.0, kanal_eq::form_mischung, true);
            hh.step();
        }
    } else if let Some((t, m)) = mb_mat {
        eigen::multiband::band_waehlen(&hh.ctx, &pid, 1);
        let mut z = kanal_eq::Zufall(0x9E37_79B9_7F4A_7C15);
        for _ in 0..14 {
            multiband::material(&t, &m, &mut z, 1.0);
            hh.step();
        }
    } else if let Some((t, l)) = lim_mat {
        let mut mat = limiter::Material::neu(-1.5, 0.55);
        for _ in 0..14 {
            mat.schritte(&t, &l, 400);
            hh.step();
        }
        for i in 0..32 {
            mat.schritte(&t, &l, if i % 3 == 0 { 6 } else { 7 });
            hh.step();
        }
    } else {
        for _ in 0..8 {
            hh.step();
        }
    }

    hh.event(Event::PointerMoved(pos2(-10.0, -10.0)));
    for _ in 0..3 {
        hh.step();
    }

    // Sauberer Ausschnitt des Geräte-Bereichs inkl. Reiter-Leiste, Gerätekarte und „+“-Feld
    let r_reiter = hh.query_all_by_label("Mixer").last().map(|n| n.rect()).unwrap_or(egui::Rect::from_min_size(pos2(60.0, h - 300.0), vec2(50.0, 24.0)));
    let r_plus = hh.query_all_by_label("Gerät hinzufügen").last().map(|n| n.rect()).unwrap_or(egui::Rect::from_min_size(pos2(620.0, h - 260.0), vec2(44.0, 200.0)));
    let crop = egui::Rect::from_min_max(
        pos2((r_reiter.left() - 20.0).max(58.0), (r_reiter.top() - 10.0).max(0.0)),
        pos2((r_plus.right() + 28.0).min(b), h),
    );
    ausschnitt_speichern(&mut hh, &aus.join(datei), Some(crop), ppp);
}

fn inspektor_demo_aufbereiten(hh: &mut Harness<App>) -> (String, Option<String>) {
    let p = &mut hh.state_mut().sitzung_mut().projekt;
    for b in &mut p.busse {
        if b.name.contains("Return") {
            b.ist_return = true;
        }
        if b.name == "Music Bus" {
            b.kanal.geraete.clear();
            b.kanal.eigenes_geraet_hinzufuegen(EigenArt::Limiter);
        }
    }
    let s = p.spuren.iter_mut().find(|s| s.name == "Bass").expect("Bass");
    s.kanal.geraete.clear();
    let eq = s.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
    eq.eigen = Some(EigenGeraet::KanalEq(kanal_eq::vier()));
    s.kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor);
    (s.id.clone(), s.clips.first().map(|c| c.id.clone()))
}

fn inspektor_bilder(aus: &Path) {
    let (b, h, ppp) = (1920.0f32, 1080.0f32, 1.5f32);

    // 1) Volle Ansicht: Fester Inspektor links (Bass + Music Bus, Clip-Abschnitt offen, Sends + Inserts) + Plugins-Leiste rechts daneben
    {
        let mut hh = demo_harness(b, h, ppp);
        let (bass_id, clip_id) = inspektor_demo_aufbereiten(&mut hh);
        hh.state_mut().einstellen(|_, auswahl, reiter| {
            KanalId::Spur(bass_id).auswaehlen(auswahl);
            if let Some(cid) = clip_id {
                auswahl.clips = vec![cid];
            }
            *reiter = UntenReiter::Mixer;
        });
        for _ in 0..4 {
            hh.step();
        }
        klick_label(&mut hh, "Plugins");
        hh.event(Event::PointerMoved(pos2(-10.0, -10.0)));
        for _ in 0..4 {
            hh.step();
        }
        ausschnitt_speichern(&mut hh, &aus.join("inspektor-leiste.png"), None, ppp);
    }

    // 2) Inspektor: Klick auf Send „Hall“ zeigt rechts den Send-Bus, Klick auf leeren Insert öffnet durchsuchbare Plugin-Liste am Platz
    {
        let mut hh = demo_harness(b, h, ppp);
        let (bass_id, _) = inspektor_demo_aufbereiten(&mut hh);
        hh.state_mut().einstellen(|_, auswahl, reiter| {
            KanalId::Spur(bass_id).auswaehlen(auswahl);
            *reiter = UntenReiter::Mixer;
        });
        for _ in 0..4 {
            hh.step();
        }
        klick_label(&mut hh, "Inspektor Send Bass: Hall Return");
        klick_label(&mut hh, "Inspektor Insert hinzufügen (Bass)");
        hh.event(Event::PointerMoved(pos2(-10.0, -10.0)));
        for _ in 0..4 {
            hh.step();
        }
        let crop = egui::Rect::from_min_size(pos2(0.0, 48.0), vec2(620.0, h - 48.0));
        ausschnitt_speichern(&mut hh, &aus.join("inspektor-send-menue.png"), Some(crop), ppp);
    }

    // 3) Insert-Kontextmenü (OSY-120): Rechtsklick auf Kanal-EQ im Inspektor zeigt „Fenster öffnen“, „Ersetzen …“, „Umgehen“, „Entfernen“
    {
        let mut hh = demo_harness(b, h, ppp);
        let (bass_id, _) = inspektor_demo_aufbereiten(&mut hh);
        hh.state_mut().einstellen(|_, auswahl, reiter| {
            KanalId::Spur(bass_id).auswaehlen(auswahl);
            *reiter = UntenReiter::Mixer;
        });
        for _ in 0..4 {
            hh.step();
        }
        rechtsklick_label(&mut hh, "Inspektor Insert Bass: Kanal-EQ");
        let crop = egui::Rect::from_min_size(pos2(0.0, 48.0), vec2(520.0, 560.0));
        ausschnitt_speichern(&mut hh, &aus.join("insert-kontextmenue.png"), Some(crop), ppp);
    }
}

pub fn bild(aus: &Path, _b: f32, _h: f32, _ppp: f32, szene: &str) {
    let geraete: &[(&str, &str, EigenArt)] = &[
        ("bed-geraet-kanal-eq", "geraet-kanal-eq.png", EigenArt::KanalEq),
        ("bed-geraet-kompressor", "geraet-kompressor.png", EigenArt::Kompressor),
        ("bed-geraet-werkzeug", "geraet-werkzeug.png", EigenArt::Werkzeug),
        ("bed-geraet-limiter", "geraet-limiter.png", EigenArt::Limiter),
        ("bed-geraet-multiband", "geraet-multiband.png", EigenArt::Multiband),
        ("bed-geraet-sampler", "geraet-sampler.png", EigenArt::Sampler),
        ("bed-geraet-clipper", "geraet-clipper.png", EigenArt::Clipper),
        ("bed-geraet-transient", "geraet-transient.png", EigenArt::Transient),
        ("bed-geraet-aufab", "geraet-aufab.png", EigenArt::AufAb),
    ];
    if szene == "bed-alle" {
        for &(_, datei, art) in geraete {
            geraet_bild(aus, datei, art);
        }
        inspektor_bilder(aus);
        return;
    }
    if szene == "bed-inspektor" {
        inspektor_bilder(aus);
        return;
    }
    for &(name, datei, art) in geraete {
        if szene == name {
            geraet_bild(aus, datei, art);
            return;
        }
    }
    panic!("unbekannte Szene: {szene}");
}
