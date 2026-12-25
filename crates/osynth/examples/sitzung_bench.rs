//! Reproduzierbarer Release-Benchmark für `Sitzung::oeffnen`, `Sitzung::speichern`,
//! `aktuelle_version()`, `versionen()` und 60× Versions-Popup-Diffs (`Kopf::zeichnen`).
//! Offline, stumm, ohne Audio-Gerät und ohne GPU/Fenster.
//!
//! Aufruf:
//! `cargo run --release -p osynth --example sitzung_bench`

use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use eframe::egui::{self, Rect, pos2, vec2};
use osynth::kopf::{Kopf, KopfDaten};
use osynth::sitzung::Sitzung;
use osynth::verlauf::Verlauf;
use osynth_engine::Status;
use osynth_modell::{
    ClipInhalt, MidiClip, Note, PluginFormat, Projekt, ReglerArt, ReglerPunkt, ReglerSpur,
    SpurArt,
};
use projektstand::{PluginBearbeiten, vergleiche};

struct Rng(u64);
impl Rng {
    fn neu(saat: u64) -> Self {
        Self(saat)
    }
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
}

fn proc_rss_hwm_kb() -> (u64, u64) {
    let mut rss = 0u64;
    let mut hwm = 0u64;
    if let Ok(txt) = std::fs::read_to_string("/proc/self/status") {
        for line in txt.lines() {
            if let Some(rest) = line.strip_prefix("VmRSS:") {
                rss = rest.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0);
            } else if let Some(rest) = line.strip_prefix("VmHWM:") {
                hwm = rest.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0);
            }
        }
    }
    (rss, hwm)
}

fn proc_io_rchar_wchar() -> (u64, u64) {
    let mut rchar = 0u64;
    let mut wchar = 0u64;
    if let Ok(txt) = std::fs::read_to_string("/proc/self/io") {
        for line in txt.lines() {
            if let Some(rest) = line.strip_prefix("rchar:") {
                rchar = rest.trim().parse().unwrap_or(0);
            } else if let Some(rest) = line.strip_prefix("wchar:") {
                wchar = rest.trim().parse().unwrap_or(0);
            }
        }
    }
    (rchar, wchar)
}

fn baue_projekt(
    spuren_n: usize,
    clips_gesamt: usize,
    noten_gesamt: usize,
    cc_gesamt: usize,
    haupt_anteil_prozent: usize,
) -> Projekt {
    let mut rng = Rng::neu(0x5EED_10B0_2026);
    let mut p = Projekt::neu("Sitzung-Bench", 124.0);

    let haupt_noten = noten_gesamt * haupt_anteil_prozent / 100;
    let rest_noten = noten_gesamt - haupt_noten;
    let haupt_cc = cc_gesamt * haupt_anteil_prozent / 100;
    let rest_cc = cc_gesamt - haupt_cc;

    let mut verbleibende_clips = clips_gesamt;
    let mut rest_midi_clips = 0usize;
    let mut clips_pro_spur = Vec::with_capacity(spuren_n);
    for i in 0..spuren_n {
        let spuren_rest = spuren_n - i;
        let c = verbleibende_clips / spuren_rest;
        clips_pro_spur.push(c);
        verbleibende_clips -= c;
        if i > 0 && i % 2 == 0 {
            rest_midi_clips += c;
        }
    }
    if clips_pro_spur[0] > 1 {
        rest_midi_clips += clips_pro_spur[0] - 1;
    }

    let mut zu_verteilen_noten = rest_noten;
    let mut zu_verteilen_cc = rest_cc;
    let mut midi_clips_uebrig = rest_midi_clips.max(1);

    for s_idx in 0..spuren_n {
        let ist_midi = s_idx == 0 || s_idx % 2 == 0;
        let art = if ist_midi { SpurArt::Midi } else { SpurArt::Audio };
        let spur = p.spur_hinzufuegen(&format!("Spur {:02}", s_idx + 1), art);
        spur.kanal.lautstaerke_db = -3.0 + (s_idx % 7) as f64 * 0.5;
        let plugin = spur.kanal.plugin_hinzufuegen(
            PluginFormat::Clap,
            "",
            &format!("bench.fx.{s_idx}"),
            &format!("FX {:02}", s_idx + 1),
        );
        for k in 0..8 {
            plugin.parameter_setzen(&format!("Param {k}"), (k as f64) * 0.1);
        }

        for c_idx in 0..clips_pro_spur[s_idx] {
            let pos = c_idx as f64 * 16.0;
            if ist_midi {
                let (n_count, cc_count) = if s_idx == 0 && c_idx == 0 {
                    (haupt_noten, haupt_cc)
                } else {
                    let nc = zu_verteilen_noten / midi_clips_uebrig;
                    let cc = zu_verteilen_cc / midi_clips_uebrig;
                    zu_verteilen_noten -= nc;
                    zu_verteilen_cc -= cc;
                    midi_clips_uebrig = (midi_clips_uebrig - 1).max(1);
                    (nc, cc)
                };
                let mut noten = Vec::with_capacity(n_count);
                for j in 0..n_count {
                    let r = rng.next_u64();
                    noten.push(Note {
                        tonhoehe: 36 + (r % 48) as u8,
                        start: (j as f64) * 0.125,
                        laenge: 0.25 + ((r >> 8) % 4) as f64 * 0.125,
                        anschlag: 64 + ((r >> 16) % 60) as u8,
                        kanal: 0,
                        stumm: false,
                    });
                }
                let mut regler = Vec::new();
                if cc_count > 0 {
                    let mut punkte = Vec::with_capacity(cc_count);
                    for j in 0..cc_count {
                        let r = rng.next_u64();
                        punkte.push(ReglerPunkt {
                            zeit: (j as f64) * 0.25,
                            wert: (r % 128) as u16,
                        });
                    }
                    regler.push(ReglerSpur {
                        art: ReglerArt::MODULATION,
                        kanal: 0,
                        punkte,
                    });
                }
                spur.clip_hinzufuegen(
                    &format!("MIDI {s_idx}-{c_idx}"),
                    pos,
                    16.0,
                    ClipInhalt::Midi(MidiClip {
                        noten,
                        regler,
                        skala: None,
                    }),
                );
            } else {
                spur.clip_hinzufuegen(
                    &format!("Clip {s_idx}-{c_idx}"),
                    pos,
                    16.0,
                    ClipInhalt::Midi(MidiClip::default()),
                );
            }
        }
    }
    p
}

fn projekt_mit_versionen_anlegen(
    ordner: &Path,
    spuren_n: usize,
    clips_n: usize,
    noten_n: usize,
    cc_n: usize,
    haupt_anteil_prozent: usize,
    versionen_n: usize,
) {
    let mut p = baue_projekt(spuren_n, clips_n, noten_n, cc_n, haupt_anteil_prozent);
    let sp = projektstand::Projektspeicher::anlegen(ordner, &p).expect("anlegen");
    for v in 1..=versionen_n {
        p.tempo = 120.0 + (v as f64) * 0.1;
        if let ClipInhalt::Midi(m) = &mut p.spuren[0].clips[0].inhalt {
            if !m.noten.is_empty() {
                let idx = (v * 31) % m.noten.len();
                m.noten[idx].anschlag = 40 + ((v * 7) % 80) as u8;
            }
            if let Some(r) = m.regler.first_mut()
                && !r.punkte.is_empty()
            {
                let idx = (v * 17) % r.punkte.len();
                r.punkte[idx].wert = ((v * 11) % 128) as u16;
            }
        }
        sp.speichern(&p, None).expect("version speichern");
    }
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn mb(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

fn messe_kind(ordner: &Path, modus: &str) {
    match modus {
        "versions-full" => {
            let s = Sitzung::oeffnen(ordner).expect("oeffnen");
            let (r0, _) = proc_io_rchar_wchar();
            let t0 = Instant::now();
            let liste = s.versionen();
            let d_ver = t0.elapsed();
            let (r1, _) = proc_io_rchar_wchar();
            let (rss, hwm) = proc_rss_hwm_kb();
            println!(
                "  Sitzung::versionen() [kalt, {:>2}v]:    {:>9.2} ms | rchar {:>6.1} MB | RSS {:>5.1} MB | Peak HWM {:>5.1} MB",
                liste.len(),
                ms(d_ver),
                mb(r1.saturating_sub(r0)),
                rss as f64 / 1024.0,
                hwm as f64 / 1024.0,
            );
        }
        "popup-60fps" => {
            let mut s = Sitzung::oeffnen(ordner).expect("oeffnen");
            // Verlauf vorwärmen (Popup ist bereits offen; wir messen 60 laufende Bilder)
            let _ = s.versionen();
            let mut verlauf = Verlauf::neu(&s.projekt);
            s.projekt.tempo += 2.0;
            if let ClipInhalt::Midi(m) = &mut s.projekt.spuren[0].clips[0].inhalt
                && !m.noten.is_empty()
            {
                m.noten[0].tonhoehe = m.noten[0].tonhoehe.saturating_add(2).min(120);
            }
            verlauf.bild_ende(&s.projekt, false);

            let ctx = egui::Context::default();
            osynth::theme::einrichten(&ctx);
            let mut kopf = Kopf::default();
            let st = Status { abtastrate: 48_000, puffer: 256, ..Default::default() };
            let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(2259.0, 600.0));

            // Frame 0: Popup öffnen
            kopf.oeffnen = Some("versionen");
            let ungespeichert = s.ungespeichert();
            let stand_gen = Some(verlauf.stand_gen());
            let mut raw = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
            let _ = ctx.run_ui(raw.clone(), |ui| {
                let mut aktionen = Vec::new();
                kopf.zeichnen(
                    ui,
                    Rect::from_min_size(pos2(0.0, 0.0), vec2(2259.0, 56.0)),
                    KopfDaten {
                        sitzung: &mut s,
                        status: &st,
                        engine_fehler: None,
                        zuletzt: &[],
                        aktionen: &mut aktionen,
                        schutz_zaehler: 0,
                        ungespeichert,
                        stand_gen,
                    },
                );
            });
            assert!(egui::Popup::is_any_open(&ctx), "Versions-Popup muss offen sein");

            // 60 Bilder mit offenem Versions-Popup messen
            let t0 = Instant::now();
            for frame in 0..60 {
                raw.time = Some((frame as f64 + 1.0) / 60.0);
                let out = ctx.run_ui(raw.clone(), |ui| {
                    let mut aktionen = Vec::new();
                    kopf.zeichnen(
                        ui,
                        Rect::from_min_size(pos2(0.0, 0.0), vec2(2259.0, 56.0)),
                        KopfDaten {
                            sitzung: &mut s,
                            status: &st,
                            engine_fehler: None,
                            zuletzt: &[],
                            aktionen: &mut aktionen,
                            schutz_zaehler: 0,
                            ungespeichert,
                            stand_gen,
                        },
                    );
                });
                assert!(egui::Popup::is_any_open(&ctx), "Versions-Popup schloss unerwartet");
                black_box(out.shapes.len());
            }
            let d_popup = t0.elapsed();
            println!(
                "  Versions-Popup 60 Frames (Kopf):     {:>9.2} ms gesamt ({:>6.2} ms/Frame)",
                ms(d_popup),
                ms(d_popup) / 60.0
            );
        }
        "open-and-save" => {
            // 1. Sitzung::oeffnen + aktuelle_version() (Kopfzeile Frame 1)
            let (r0, _) = proc_io_rchar_wchar();
            let t0 = Instant::now();
            let mut s = Sitzung::oeffnen(ordner).expect("oeffnen");
            let akt = s.aktuelle_version().expect("aktuelle_version");
            let d_open = t0.elapsed();
            let (r1, _) = proc_io_rchar_wchar();
            let (rss_open, hwm_open) = proc_rss_hwm_kb();
            black_box(&akt);

            // 2. Realistische Änderung + vergleiche()
            let basis = s.projekt.clone();
            s.projekt.tempo += 1.5;
            if let ClipInhalt::Midi(m) = &mut s.projekt.spuren[0].clips[0].inhalt {
                for i in 0..5.min(m.noten.len()) {
                    let idx = (i * m.noten.len()) / 5;
                    m.noten[idx].tonhoehe = m.noten[idx].tonhoehe.saturating_add(1).min(120);
                }
                if let Some(r) = m.regler.first_mut() {
                    for i in 0..10.min(r.punkte.len()) {
                        let idx = (i * r.punkte.len()) / 10;
                        r.punkte[idx].wert = (r.punkte[idx].wert + 5) % 128;
                    }
                }
            }
            let t_diff = Instant::now();
            let diff = vergleiche(&basis, &s.projekt);
            let d_diff = t_diff.elapsed();
            black_box(&diff);

            // 3. Sitzung::speichern + aktuelle_version() (Ctrl+S + nächstes Bild)
            let (r2, w2) = proc_io_rchar_wchar();
            let t_save = Instant::now();
            let neue_nr = s.speichern(None).expect("speichern").expect("neue version");
            let akt2 = s.aktuelle_version().expect("aktuelle_version nach save");
            let d_save = t_save.elapsed();
            let (r3, w3) = proc_io_rchar_wchar();
            let (rss_save, hwm_save) = proc_rss_hwm_kb();
            assert_eq!(akt2.nummer, neue_nr);

            println!(
                "  vergleiche() [lokal]:                {:>9.2} ms (Änderungen: {})",
                ms(d_diff),
                diff.len()
            );
            println!(
                "  Sitzung::oeffnen + aktuelle_version: {:>9.2} ms | rchar {:>6.1} MB | RSS {:>5.1} MB | Peak HWM {:>5.1} MB (v{})",
                ms(d_open),
                mb(r1.saturating_sub(r0)),
                rss_open as f64 / 1024.0,
                hwm_open as f64 / 1024.0,
                akt.nummer,
            );
            println!(
                "  Sitzung::speichern + aktuelle_ver.:  {:>9.2} ms | rchar {:>6.1} MB | wchar {:>5.1} MB | RSS {:>5.1} MB | Peak HWM {:>5.1} MB (v{})",
                ms(d_save),
                mb(r3.saturating_sub(r2)),
                mb(w3.saturating_sub(w2)),
                rss_save as f64 / 1024.0,
                hwm_save as f64 / 1024.0,
                akt2.nummer,
            );
        }
        other => panic!("unbekannter modus: {other}"),
    }
}

fn kind_starten(ordner: &Path, modus: &str) {
    let exe = std::env::current_exe().expect("current_exe");
    let status = Command::new(exe)
        .arg("--child")
        .arg(modus)
        .arg(ordner)
        .status()
        .expect("child process");
    assert!(status.success(), "child {modus} fehlgeschlagen");
}

#[allow(clippy::too_many_arguments)]
fn fall_laufen(
    name: &str,
    spuren_n: usize,
    clips_n: usize,
    noten_n: usize,
    cc_n: usize,
    haupt_anteil_prozent: usize,
    versionen_n: usize,
) {
    println!(
        "=== {name} ({spuren_n} Spuren, {clips_n} Clips, {noten_n} Noten, {cc_n} CC, {versionen_n} Versionen) ==="
    );
    let tmp = tempfile::tempdir().expect("tempdir");
    let ordner = tmp.path().join("P");
    let t_setup = Instant::now();
    projekt_mit_versionen_anlegen(
        &ordner,
        spuren_n,
        clips_n,
        noten_n,
        cc_n,
        haupt_anteil_prozent,
        versionen_n,
    );
    println!("  [Setup: {versionen_n} Versionen in {:.2} s erzeugt]", t_setup.elapsed().as_secs_f64());

    kind_starten(&ordner, "versions-full");
    kind_starten(&ordner, "popup-60fps");
    kind_starten(&ordner, "open-and-save");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--child") {
        let modus = args.get(2).expect("modus");
        let ordner = PathBuf::from(args.get(3).expect("ordner"));
        messe_kind(&ordner, modus);
        return;
    }
    fall_laufen("Case 1 (Realistic)", 30, 200, 10_000, 2_000, 50, 50);
    fall_laufen("Case 2 (Bad Condition — Large Scale)", 30, 200, 50_000, 10_000, 100, 80);
}
