//! Rauchtest für die echten Geräte-Fenster (egui-Viewports unter Wayland mit wgpu): startet die
//! Demo (Engine ohne Audio-Gerät, nie hörbar), fügt einen Kanal-EQ und einen Kompressor ein,
//! öffnet beide Fenster, zieht im EQ ein Band, schließt ein Fenster wieder und beendet sich.
//!
//! Gedacht für einen Compositor ohne Bildschirm, damit auf den echten Monitoren nichts aufgeht:
//!
//! ```text
//! dbus-run-session -- sh -c 'kwin_wayland --virtual --no-lockscreen --socket osynth-probe &
//!   sleep 2; WAYLAND_DISPLAY=osynth-probe OSYNTH_GERAETE_FENSTER=normal \
//!   target/debug/examples/eq_fenster; kill %1'
//! ```
//!
//! Ausgabe: je Schritt eine Zeile, am Ende „eq_fenster: ok“ (Rückgabewert 0) oder der Fehler.
use eframe::egui;
use osynth::app::{App, Start};
use osynth::eigen;
use osynth_modell::{EigenArt, EigenGeraet};

struct Probe {
    app: App,
    bild: u32,
    eq: String,
    komp: String,
    meiste_fenster: usize,
}

impl eframe::App for Probe {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.app.zeichnen(ui, None);
        self.bild += 1;
        let fenster = ctx.input(|i| i.raw.viewports.len());
        self.meiste_fenster = self.meiste_fenster.max(fenster);
        match self.bild {
            10 => {
                assert!(!ctx.embed_viewports(), "eframe bettet Viewports ein: keine echten Fenster");
                let (mut eq, mut komp) = (String::new(), String::new());
                self.app.einstellen(|p, _, _| {
                    let k = &mut p.spuren[0].kanal;
                    let g = k.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
                    if let Some(EigenGeraet::KanalEq(e)) = &mut g.eigen {
                        e.band_anlegen(1000.0);
                        e.baender[0].gain_db = 6.0;
                    }
                    eq = g.id.clone();
                    komp = k.eigenes_geraet_hinzufuegen(EigenArt::Kompressor).id.clone();
                });
                (self.eq, self.komp) = (eq, komp);
                eigen::oeffnen(&ctx, &self.eq);
                println!("eq_fenster: Kanal-EQ eingefügt, Fenster angefordert");
            }
            40 => {
                assert!(eigen::ist_offen(&ctx, &self.eq));
                println!("eq_fenster: {fenster} Fenster (Hauptfenster und Kanal-EQ)");
                assert!(fenster >= 2, "das Geräte-Fenster ist kein eigener Viewport");
                eigen::oeffnen(&ctx, &self.komp);
            }
            80 => {
                println!("eq_fenster: {fenster} Fenster (dazu der Kompressor)");
                assert!(fenster >= 3, "zwei Geräte-Fenster gleichzeitig gehen nicht");
                eigen::schliessen(&ctx, &self.komp);
            }
            120 => {
                println!("eq_fenster: {fenster} Fenster nach dem Schließen des Kompressors");
                assert_eq!(fenster, 2, "geschlossenes Fenster bleibt stehen");
                // Gerät aus dem Projekt nehmen: Sein Fenster schließt sich
                self.app.einstellen(|p, _, _| p.spuren[0].kanal.geraete.clear());
            }
            160 => {
                assert!(!eigen::ist_offen(&ctx, &self.eq), "Fenster bleibt offen, obwohl das Gerät weg ist");
                println!("eq_fenster: {fenster} Fenster, nachdem das Gerät entfernt wurde");
                assert_eq!(fenster, 1);
                println!("eq_fenster: ok (höchstens {} Fenster zugleich)", self.meiste_fenster);
                std::process::exit(0);
            }
            _ => {}
        }
        ctx.request_repaint();
    }
}

fn main() -> eframe::Result {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("OSYNTH").with_app_id("osynth").with_inner_size([1600.0, 1000.0]),
        ..Default::default()
    };
    eframe::run_native(
        "OSYNTH",
        opts,
        Box::new(|cc| Ok(Box::new(Probe { app: App::neu(cc, Start::Demo(None)), bild: 0, eq: String::new(), komp: String::new(), meiste_fenster: 0 }))),
    )
}
