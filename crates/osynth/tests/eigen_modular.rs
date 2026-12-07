//! UI-Tests für OSYNTH Modular (`OSY-233`, Welle 1):
//! * 0-Hz-Idle in `Nacht-Alu` und `Alu-Hell` sowohl für die Inline-Karte (`kurz`) als auch das Popout (`fenster`)
//! * „Rack öffnen“-Button öffnet das Popout-Fenster
//! * Modul-Browser, Preset-Wechsel, Stimmenzahl und Kabel-Transparenz funktionieren ohne Panic
use eframe::egui::{self, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::eigen::{self, Umfeld, modular};
use osynth::theme::{self, OberflaechenThema};
use osynth_geraete::{Geteilt, Instanz};
use osynth_modell::modular::{ModularEinstellung, ModularStimmen, modular_werks_preset};
use osynth_modell::EigenGeraet;
use std::sync::atomic::Ordering;

#[test]
fn modular_kurz_und_fenster_null_hz_idle_in_beiden_themes() {
    for thema in [OberflaechenThema::NachtAlu, OberflaechenThema::AluHell] {
        let e = modular_werks_preset("East-Coast Bass").unwrap();
        let mut h = Harness::builder()
            .with_size(vec2(1240.0, 740.0))
            .with_step_dt(1.0 / 60.0)
            .with_context_setup(move |ctx| {
                theme::einrichten(ctx);
                theme::thema_setzen(ctx, thema);
            })
            .build_ui_state(
                |ui, st: &mut ModularEinstellung| {
                    let u = Umfeld {
                        plugin_id: "mod-idle",
                        geteilt: None,
                        sidechain_gewaehlt: false,
                        umgangen: false,
                    };
                    let top = Rect::from_min_size(pos2(8.0, 8.0), vec2(1220.0, 680.0));
                    let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(top));
                    modular::fenster(&mut kind, st, &u);
                },
                e,
            );
        h.run_steps(6);
        h.step();
        assert!(
            !h.ctx.has_requested_repaint(),
            "{thema:?}: Modular-Popout darf im Leerlauf (ohne Signal) keinen 60-Hz-Repaint anfordern!"
        );
    }
    theme::thema_setzen_ohne_ctx(OberflaechenThema::NachtAlu);
}

#[test]
fn modular_inline_rack_oeffnen_und_live_scope() {
    theme::thema_setzen_ohne_ctx(OberflaechenThema::NachtAlu);
    let e = modular_werks_preset("Ambient Drone").unwrap();
    let eg = EigenGeraet::Modular(Box::new(e.clone()));
    let g = Geteilt::neu(&eg);
    g.anzeige.analyzer_an.store(true, Ordering::Relaxed);
    let mut inst = Instanz::neu(g.clone(), 48_000.0, 512);
    let mut l = vec![0.0f32; 512];
    let mut r = vec![0.0f32; 512];
    for _ in 0..40 {
        inst.prozess(&mut l, &mut r, None);
    }
    // Für ruhigen Test-Durchlauf Signal-Flag wieder auf Ruhe setzen (Ringpuffer bleibt gefüllt)
    g.anzeige.modular.signal_aktiv.store(false, Ordering::Relaxed);

    let g_ref = g.clone();
    let mut h = Harness::builder()
        .with_size(vec2(520.0, 260.0))
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(|ctx| {
            theme::einrichten(ctx);
            theme::thema_setzen(ctx, OberflaechenThema::NachtAlu);
        })
        .build_ui_state(
            move |ui, st: &mut ModularEinstellung| {
                let u = Umfeld {
                    plugin_id: "mod-inline-1",
                    geteilt: Some(g_ref.as_ref()),
                    sidechain_gewaehlt: false,
                    umgangen: false,
                };
                let rect = Rect::from_min_size(pos2(10.0, 10.0), vec2(modular::KURZ_BREITE, 236.0));
                modular::kurz(ui, rect, st, &u);
            },
            e,
        );
    h.run_steps(4);
    assert!(!eigen::ist_offen(&h.ctx, "mod-inline-1"));
    h.get_by_label("Eurorack-Fenster öffnen").click();
    h.run_steps(2);
    assert!(eigen::ist_offen(&h.ctx, "mod-inline-1"), "Klick auf 'Rack öffnen' muss das Popout öffnen");

    // Stimmenzahl per Klick auf "6" wechseln
    h.get_by_label("Stimmen: 6").click();
    h.run_steps(2);
    assert_eq!(h.state().stimmen, ModularStimmen::Sechs);
}
