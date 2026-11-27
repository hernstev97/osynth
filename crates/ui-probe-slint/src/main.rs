slint::slint! {
    export component Probe inherits Window {
        title: "OSYNTH · Durchstich Slint";
        preferred-width: 1100px;
        preferred-height: 700px;
        background: #16181c;
        VerticalLayout {
            padding: 16px; spacing: 6px; alignment: start;
            Text { text: "OSYNTH · Durchstich · Slint 1.19 + femtovg · nur Wayland"; font-size: 18px; color: #e6e8ec; }
            Text { text: "Skalierung: 1px = " + round(1px / 1phx * 1000) / 1000 + " phx"; font-size: 12px; color: #ffaa3c; }
            for s in [10, 11, 12, 14, 18]: Text {
                text: s + " px: Spur Bass · Serum 2 · Cutoff −6,0 dB · 128 BPM · Äöü ß 0123456789";
                font-size: s * 1px; color: #e6e8ec;
            }
            HorizontalLayout {
                alignment: start; spacing: 12px;
                Rectangle {
                    width: 220px; height: 70px; background: black;
                    for i in 188: Rectangle { x: i * 2phx; y: 0; width: 1phx; height: 70px; background: white; }
                }
                Text { text: "<- Streifen, je 1 physisches Pixel breit (Einheit phx)."; font-size: 12px; color: #8c929c; }
            }
        }
    }
}

fn main() -> Result<(), slint::PlatformError> {
    Probe::new()?.run()
}
