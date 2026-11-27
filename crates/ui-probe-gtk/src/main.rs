use gtk4::prelude::*;
use gtk4::{glib, Application, ApplicationWindow, Box as GBox, DrawingArea, Label, Orientation};

fn main() -> glib::ExitCode {
    // Wayland erzwingen, kein X11-Fallback
    unsafe { std::env::set_var("GDK_BACKEND", "wayland") };
    let app = Application::builder().application_id("de.osynth.probe.gtk").build();
    app.connect_activate(|app| {
        let vb = GBox::new(Orientation::Vertical, 6);
        vb.set_margin_start(16); vb.set_margin_top(16);
        let title = Label::new(None);
        title.set_markup("<span size='13.5pt' foreground='#e6e8ec'>OSYNTH · Durchstich · GTK 4 + gtk4-rs · nur Wayland</span>");
        title.set_xalign(0.0); vb.append(&title);
        let scale_lbl = Label::new(Some("…")); scale_lbl.set_xalign(0.0); vb.append(&scale_lbl);
        for s in [10, 11, 12, 14, 18] {
            let l = Label::new(None);
            l.set_markup(&format!("<span font='{}px' foreground='#e6e8ec'>{} px: Spur Bass · Serum 2 · Cutoff −6,0 dB · 128 BPM · Äöü ß 0123456789</span>", s, s));
            l.set_xalign(0.0); vb.append(&l);
        }
        let da = DrawingArea::new();
        da.set_content_width(220); da.set_content_height(70); da.set_halign(gtk4::Align::Start);
        da.set_draw_func(move |w, cr, width, height| {
            let scale = w.native().and_then(|n| n.surface()).map(|s| s.scale()).unwrap_or(1.0);
            cr.set_source_rgb(0.0, 0.0, 0.0); cr.paint().ok();
            cr.set_source_rgb(1.0, 1.0, 1.0);
            let px = 1.0 / scale;
            let n = (width as f64 * scale) as i32;
            let mut i = 0; while i < n { cr.rectangle(i as f64 * px, 0.0, px, height as f64); i += 2; }
            cr.fill().ok();
        });
        vb.append(&da);
        let win = ApplicationWindow::builder().application(app).title("OSYNTH · Durchstich GTK").default_width(1100).default_height(700).child(&vb).build();
        let provider = gtk4::CssProvider::new();
        provider.load_from_string("window { background: #16181c; } label { color: #e6e8ec; }");
        gtk4::style_context_add_provider_for_display(&gtk4::gdk::Display::default().unwrap(), &provider, gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION);
        let sl = scale_lbl.clone();
        win.connect_scale_factor_notify(move |_| {});
        win.present();
        glib::timeout_add_local(std::time::Duration::from_millis(500), move || {
            if let Some(s) = sl.native().and_then(|n| n.surface()) {
                sl.set_markup(&format!("<span font_family='monospace' size='9pt' foreground='#ffaa3c'>Skalierung GdkSurface::scale = {:.3}</span>", s.scale()));
            }
            glib::ControlFlow::Continue
        });
    });
    app.run()
}
