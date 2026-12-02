//! Zeigt das OSYNTH-Sampler-Fenster (Classic, Stereo-Wellenform, Loop, Filter, LFO) als echtes
//! Wayland-Fenster ohne Audio-Gerät und ohne Fremd-Plugins — für `tools/ui_shots.sh` auf DP-2 und HDMI-A-1.
use eframe::egui;
use osynth::{eigen, theme};
use osynth_engine::Status;
use osynth_geraete::Geteilt;
use osynth_modell::{EigenArt, EigenGeraet, Inhalt, LoopModus, ModZiel, Plugin, SampleVerweis, SamplerFilterTyp};
use std::sync::Arc;
use std::sync::atomic::Ordering;

struct Schau {
    pl: Plugin,
    geteilt: Arc<Geteilt>,
    status: Status,
}

impl eframe::App for Schau {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let mut d = eigen::Inhalt {
            pl: &mut self.pl,
            kanal_name: "Sampler",
            kanal_farbe: osynth::theme::spurfarbe(3),
            sc_wahl: &[],
            status: &self.status,
            geteilt: Some(&self.geteilt),
            schliessbar: false,
            instanzen: &[],
        };
        eigen::inhalt(ui, &mut d);
    }
}

fn main() -> eframe::Result {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("OSYNTH Sampler")
            .with_app_id("osynth-sampler-schau")
            .with_inner_size(eigen::sampler::GRUNDGROESSE + egui::vec2(0.0, eigen::KOPF_H)),
        ..Default::default()
    };
    eframe::run_native(
        "OSYNTH Sampler",
        opts,
        Box::new(|cc| {
            theme::einrichten(&cc.egui_ctx);
            let sr = 48_000u32;
            let n = sr as usize * 2;
            let mut l = vec![0.0f32; n];
            let mut r = vec![0.0f32; n];
            for i in 0..n {
                let t = i as f64 / sr as f64;
                let env = if t < 0.04 { (t / 0.04) as f32 } else { (-(t - 0.04) * 0.55).exp().max(0.28) as f32 };
                let w = (std::f64::consts::TAU * 261.63 * t).sin() * 0.65
                    + (std::f64::consts::TAU * 523.25 * t).sin() * 0.25
                    + (std::f64::consts::TAU * 784.88 * t).sin() * 0.10;
                l[i] = w as f32 * env * 0.88;
                r[i] = (w * 0.94 + (std::f64::consts::TAU * 262.4 * t).sin() * 0.08) as f32 * env * 0.84;
            }
            let inhalt = Inhalt::von_bytes(b"sampler-schau-pad");
            eigen::sampler::uebersicht_eintragen(&cc.egui_ctx, inhalt.clone(), &l, &r, sr);

            let mut kanal = osynth_modell::Kanal::default();
            let mut pl = kanal.eigenes_geraet_hinzufuegen(EigenArt::Sampler).clone();
            if let Some(EigenGeraet::Sampler(e)) = &mut pl.eigen {
                e.sample = Some(SampleVerweis { datei: "Analog Pad C3.wav".into(), inhalt, bytes: (n * 8) as u64 });
                e.sample_frames = n as u64;
                e.sample_rate = sr;
                e.start = 0.03;
                e.ende = 0.96;
                e.fade_in = 0.05;
                e.fade_out = 0.08;
                e.loop_modus = LoopModus::Vorwaerts;
                e.loop_start = 0.28;
                e.loop_ende = 0.78;
                e.loop_xfade = 0.12;
                e.filter_an = true;
                e.filter_typ = SamplerFilterTyp::Lp24Warm;
                e.filter_cutoff_hz = 3_200.0;
                e.filter_reso = 0.24;
                e.filter_drive = 0.18;
                e.filter_env_tiefe = 0.45;
                e.lfo[0].an = true;
                e.lfo[0].rate_hz = 2.4;
                e.lfo[0].tiefe = 0.35;
                e.lfo[0].ziel = ModZiel::FilterCutoff;
            }
            let geteilt = Geteilt::neu(pl.eigen.as_ref().unwrap());
            geteilt.anzeige.sampler.stimmen_aktiv.store(3, Ordering::Relaxed);
            geteilt.anzeige.sampler.abspielkoepfe[0].setzen(0.41);
            geteilt.anzeige.sampler.abspielkoepfe[1].setzen(0.56);
            geteilt.anzeige.sampler.abspielkoepfe[2].setzen(0.68);
            geteilt.anzeige.sampler.lfo_wert[0].setzen(0.62);
            Ok(Box::new(Schau { pl, geteilt, status: Status::default() }))
        }),
    )
}
