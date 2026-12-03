//! Eingang je Spur wählen (OSY-17, Paket E): Auswahlfeld „Eingang“ im Kanalzug des Reiters
//! „Geräte“ (wie Logic im Kanalzug/Inspector).
//!
//! * Audiospur: alle Aufnahme-Eingänge des Audio-Servers, nach Gerät gruppiert, als
//!   Stereopaare und einzeln. Die Zählung („Eingang 1–2“) ist die von OSYNTH: zuerst das
//!   Eingangsgerät (Einstellungen, sonst das Gerät, das wie der Ausgang heißt), dann die übrigen.
//! * MIDI-Spur: alle MIDI-Eingänge (Standard) oder ein Port, dazu wahlweise ein Kanal 1–16.
//!   Fehlt der gewählte Port (Keyboard abgezogen), hört die Spur solange auf alle MIDI-Eingänge;
//!   das Feld zeigt dann „Alle MIDI“ mit einem Bernstein-Punkt, die Wahl im Projekt bleibt
//!   ([`ersatz_fuer`], af-32).
//! * Ohne Audio-Server zeigt das Feld „Kein Audio“ statt leerer Listen.
//!
//! Die Geräteliste fragt den Audio-Server höchstens einmal je Sekunde ([`geraete`]).
use crate::malen;
use crate::theme;
use eframe::egui::{self, Id, Ui};
use osynth_engine::{Engine, Geraete, GeraetePort};
use osynth_modell::{Eingang, SpurArt};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// So alt darf die Geräteliste werden, bevor sie neu geholt wird.
const FRISCH: Duration = Duration::from_secs(1);

fn speicher_id() -> Id {
    Id::unique("osynth-e-geraete")
}

/// Geräte des Audio-Servers, je Sekunde einmal geholt und im egui-Speicher gehalten.
pub fn geraete(ctx: &egui::Context, engine: &Engine) -> Arc<Geraete> {
    let alt: Option<(Option<Instant>, Arc<Geraete>)> = ctx.data(|d| d.get_temp(speicher_id()));
    if let Some((t, g)) = &alt
        && t.is_none_or(|t| t.elapsed() < FRISCH)
    {
        return g.clone();
    }
    let g = Arc::new(engine.geraete());
    ctx.data_mut(|d| d.insert_temp(speicher_id(), (Some(Instant::now()), g.clone())));
    g
}

/// Geräteliste beim nächsten Bild neu holen (nach einer Änderung der Verkabelung). Eine
/// vorgegebene Liste bleibt.
pub fn auffrischen(ctx: &egui::Context) {
    let alt: Option<(Option<Instant>, Arc<Geraete>)> = ctx.data(|d| d.get_temp(speicher_id()));
    if alt.is_some_and(|(t, _)| t.is_some()) {
        ctx.data_mut(|d| d.remove_temp::<(Option<Instant>, Arc<Geraete>)>(speicher_id()));
    }
}

/// Geräteliste fest vorgeben statt den Audio-Server zu fragen (Bedientests und Bilder ohne
/// Audio-Gerät).
pub fn vorgeben(ctx: &egui::Context, g: Geraete) {
    ctx.data_mut(|d| d.insert_temp(speicher_id(), (None::<Instant>, Arc::new(g))));
}

/// Geräteliste wie auf Stevens Rechner (30.11.): Komplete Audio 6 MK2, Onboard-Audio, MIDI.
/// Für Bedientests und Bilder ohne Audio-Gerät.
pub fn beispiel_geraete() -> Geraete {
    let p = osynth_engine::port_lesbar;
    let ka = "Komplete Audio 6 MK2 Analog Stereo Input 1/2";
    let kw = "Komplete Audio 6 MK2 Analog Stereo 1/2";
    Geraete {
        verbunden: true,
        audio_ein: ["capture_FL", "capture_FR", "capture_AUX0", "capture_AUX1", "capture_AUX2", "capture_AUX3"]
            .iter()
            .map(|k| p(&format!("{ka}:{k}")))
            .chain(["Internes Audio Pro:capture_AUX0", "Internes Audio Pro:capture_AUX1"].iter().map(|n| p(n)))
            .collect(),
        audio_aus: ["playback_FL", "playback_FR", "playback_AUX0", "playback_AUX1", "playback_AUX2", "playback_AUX3"]
            .iter()
            .map(|k| p(&format!("{kw}:{k}")))
            .chain(["Internes Audio Pro:playback_AUX0", "Internes Audio Pro:playback_AUX1"].iter().map(|n| p(n)))
            .collect(),
        ausgang: Some([format!("{kw}:playback_FL"), format!("{kw}:playback_FR")]),
        midi_ein: vec![
            (p("Midi-Bridge:Komplete Audio 6 MK2: MIDI 1 (capture)"), true),
            (p("Midi-Bridge:Midi Through: Port-0 (capture)"), true),
            (p("Midi-Bridge:Virtual Raw MIDI 0-0:VirMIDI 0-0 (capture)"), false),
            (p("BLE MIDI 1:out"), true),
        ],
        abtastrate: 48000,
        puffer: 256,
    }
}

/// Gerätename ohne die Zusätze von PipeWire („Komplete Audio 6 MK2 Analog Stereo Input 1/2“
/// → „Komplete Audio 6 MK2“).
pub fn geraet_kurz(name: &str) -> &str {
    let mut ende = name.len();
    for zusatz in [" Analog Stereo", " Digital Stereo", " Analog Surround", " Analoges Stereo", " Digitales Stereo", " Mono", " Multichannel"] {
        if let Some(i) = name.find(zusatz) {
            ende = ende.min(i);
        }
    }
    name[..ende].trim()
}

/// MIDI-Port lesbar: „Komplete Audio 6 MK2 · MIDI 1“.
pub fn midi_name(port: &str) -> String {
    let p = osynth_engine::port_lesbar(port);
    if p.kanal.is_empty() { p.geraet } else { format!("{} · {}", p.geraet, p.kanal) }
}

/// Erster Kanal und Anzahl, die die Engine für diesen Eingang nimmt. Standard = Eingang 1–2
/// des ersten Geräts; hat das nur einen Eingang (Headset-Mikrofon), Eingang 1. Ein Paar über
/// zwei Geräte gibt es nicht.
fn audio_kanaele(e: &Eingang, g: &Geraete) -> (usize, usize) {
    match e {
        Eingang::Audio { erster, stereo } => (*erster as usize, if *stereo { 2 } else { 1 }),
        _ => {
            let erstes = g.audio_ein.first().map(|a| g.audio_ein.iter().take_while(|p| p.geraet == a.geraet).count());
            (0, if erstes == Some(1) { 1 } else { 2 })
        }
    }
}

fn audio_name(erster: usize, anzahl: usize) -> String {
    if anzahl == 2 { format!("Eingang {}–{}", erster + 1, erster + 2) } else { format!("Eingang {}", erster + 1) }
}

/// af-32 (OSY-16/OSY-17, Steven 1.12.): Der gewählte MIDI-Port fehlt am Audio-Server (Keyboard
/// abgezogen) und die Spur hört deshalb auf alle MIDI-Eingänge. Liefert den lesbaren Namen des
/// fehlenden Ports. Die Wahl im Projekt bleibt stehen; steckt das Gerät wieder, gilt es wieder.
/// Ein Port, der da ist, aber in den Einstellungen ausgeschaltet, zählt nicht („(aus)“).
/// Die Engine entscheidet genauso (`osynth_engine::FEHLENDER_MIDI_PORT_HOERT_ALLE`).
pub fn ersatz_fuer(art: SpurArt, e: &Eingang, g: &Geraete) -> Option<String> {
    if !osynth_engine::FEHLENDER_MIDI_PORT_HOERT_ALLE || !g.verbunden || art != SpurArt::Midi {
        return None;
    }
    match e {
        Eingang::Midi { port, .. } if !port.is_empty() && !g.midi_ein.iter().any(|(p, _)| &p.name == port) => Some(midi_name(port)),
        _ => None,
    }
}

/// Tooltip am Feld, solange der Rückfall gilt.
pub fn ersatz_tipp(name: &str) -> String {
    format!("„{name}“ fehlt. Die Spur hört solange auf alle MIDI-Eingänge.")
}

/// Text des Felds für Bedienhilfen und Tests: „Alle MIDI · K2, Arturia KeyStep 37 fehlt“.
pub fn beschriftung(text: &str, ersatz: Option<&str>) -> String {
    match ersatz {
        Some(name) => format!("Eingang: {text}, {name} fehlt"),
        None => format!("Eingang: {text}"),
    }
}

/// Dezenter Hinweis im Feld, dass gerade ein Ersatz gilt: ein kleiner Bernstein-Punkt links
/// vom Wert, dessen linke Kante bei `x` liegt.
pub fn ersatz_punkt(p: &egui::Painter, x: f32, y: f32) {
    p.circle_filled(egui::pos2(x - 7.0, y), 2.5, theme::amber());
}

/// Text im Feld. Ohne Audio-Server: „Kein Audio“.
pub fn text(art: SpurArt, e: &Eingang, g: &Geraete) -> String {
    if !g.verbunden {
        return "Kein Audio".into();
    }
    let ersatz = ersatz_fuer(art, e, g).is_some();
    match art {
        SpurArt::Audio => {
            let (erster, anzahl) = audio_kanaele(e, g);
            let name = audio_name(erster, anzahl);
            if erster + anzahl > g.audio_ein.len() { format!("{name} (fehlt)") } else { name }
        }
        SpurArt::Midi => {
            let (port, kanal) = match e {
                Eingang::Midi { port, kanal } => (port.as_str(), *kanal),
                _ => ("", None),
            };
            let quelle = if port.is_empty() || ersatz {
                "Alle MIDI".to_string()
            } else {
                let n = midi_name(port);
                match g.midi_ein.iter().find(|(p, _)| p.name == port) {
                    Some((_, true)) => n,
                    Some((_, false)) => format!("{n} (aus)"),
                    None => format!("{n} (fehlt)"),
                }
            };
            match kanal {
                Some(k) => format!("{quelle} · K{k}"),
                None => quelle,
            }
        }
    }
}

/// Inhalt des Menüs. Gibt den neuen Eingang zurück, wenn einer gewählt wurde.
pub fn menue(ui: &mut Ui, art: SpurArt, e: &Eingang, g: &Geraete) -> Option<Eingang> {
    // feste Breite: Einträge nehmen sonst die ganze verfügbare Breite
    ui.set_width(300.0);
    ui.spacing_mut().item_spacing.y = 0.0;
    if !g.verbunden {
        malen::menue_titel(ui, "Kein Audio");
        ui.add(egui::Label::new(egui::RichText::new("OSYNTH ist nicht mit dem Audio-Server (PipeWire) verbunden. Die Eingänge erscheinen hier, sobald die Verbindung steht.").font(theme::schrift(theme::FS_TEXT)).color(theme::t_2())).wrap());
        return None;
    }
    match art {
        SpurArt::Audio => audio_menue(ui, e, g),
        SpurArt::Midi => midi_menue(ui, e, g),
    }
}

fn audio_menue(ui: &mut Ui, e: &Eingang, g: &Geraete) -> Option<Eingang> {
    let mut neu = None;
    let (jetzt_erster, jetzt_anzahl) = audio_kanaele(e, g);
    if g.audio_ein.is_empty() {
        malen::menue_titel(ui, "Keine Aufnahme-Eingänge");
        return None;
    }
    // nach Gerät gruppieren (die Liste ist schon nach Gerät geordnet)
    let mut gruppen: Vec<(&str, std::ops::Range<usize>)> = Vec::new();
    for (i, p) in g.audio_ein.iter().enumerate() {
        match gruppen.last_mut() {
            Some((geraet, r)) if *geraet == p.geraet => r.end = i + 1,
            _ => gruppen.push((p.geraet.as_str(), i..i + 1)),
        }
    }
    let kanal = |p: &GeraetePort| p.kanal.clone();
    for (geraet, r) in gruppen {
        malen::menue_titel(ui, geraet_kurz(geraet));
        // Stereopaare innerhalb des Geräts (1–2, 3–4 …), dann einzeln
        let mut i = r.start;
        while i + 1 < r.end {
            let haken = if jetzt_anzahl == 2 && jetzt_erster == i { malen::HAKEN } else { "" };
            let rechts = if haken.is_empty() { format!("{} · {}", kanal(&g.audio_ein[i]), kanal(&g.audio_ein[i + 1])) } else { haken.to_string() };
            if malen::menue_eintrag(ui, &audio_name(i, 2), &rechts, true).clicked() {
                neu = Some(Eingang::Audio { erster: i as u16, stereo: true });
                ui.close();
            }
            i += 2;
        }
        for i in r.clone() {
            let haken = if jetzt_anzahl == 1 && jetzt_erster == i { malen::HAKEN.to_string() } else { kanal(&g.audio_ein[i]) };
            if malen::menue_eintrag(ui, &audio_name(i, 1), &haken, true).clicked() {
                neu = Some(Eingang::Audio { erster: i as u16, stereo: false });
                ui.close();
            }
        }
    }
    neu
}

fn midi_menue(ui: &mut Ui, e: &Eingang, g: &Geraete) -> Option<Eingang> {
    let mut neu = None;
    let (port, kanal) = match e {
        Eingang::Midi { port, kanal } => (port.clone(), *kanal),
        _ => (String::new(), None),
    };
    let mit = |port: String, kanal: Option<u8>| if port.is_empty() && kanal.is_none() { Eingang::Standard } else { Eingang::Midi { port, kanal } };
    malen::menue_titel(ui, "Port");
    if malen::menue_eintrag(ui, "Alle MIDI-Eingänge", if port.is_empty() { malen::HAKEN } else { "" }, true).clicked() {
        neu = Some(mit(String::new(), kanal));
        ui.close();
    }
    for (p, an) in &g.midi_ein {
        let name = if p.kanal.is_empty() { p.geraet.clone() } else { format!("{} · {}", p.geraet, p.kanal) };
        let rechts = if port == p.name { malen::HAKEN } else if *an { "" } else { "aus" };
        let r = malen::menue_eintrag(ui, &name, rechts, *an);
        let r = if *an { r } else { r.on_hover_text("In den Einstellungen ausgeschaltet") };
        if r.clicked() {
            neu = Some(mit(p.name.clone(), kanal));
            ui.close();
        }
    }
    if !port.is_empty() && !g.midi_ein.iter().any(|(p, _)| p.name == port) {
        malen::menue_eintrag(ui, &format!("{} (fehlt)", midi_name(&port)), malen::HAKEN, false);
        // af-32: sagen, was solange gilt
        if ersatz_fuer(SpurArt::Midi, e, g).is_some() {
            menue_hinweis(ui, "Solange das Gerät fehlt, hört die Spur auf alle MIDI-Eingänge.");
        }
    }
    malen::menue_trenner(ui);
    malen::menue_titel(ui, "Kanal");
    // Alle, 1–16 als kleines Raster
    // zwei Reihen zu je 9 gleichen Feldern: „Alle“ (doppelt breit) 1–7, dann 8–16
    let (b, luecke) = (31.0, theme::abstand::XXS);
    let mut wahl: Option<Option<u8>> = None;
    let reihen: [Vec<Option<u8>>; 2] = [std::iter::once(None).chain((1..=7).map(Some)).collect(), (8..=16).map(Some).collect()];
    for (ri, reihe) in reihen.iter().enumerate() {
        if ri > 0 {
            ui.add_space(luecke);
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = luecke;
            for w in reihe {
                let t = w.map(|k| k.to_string()).unwrap_or_else(|| "Alle".into());
                let breite = if w.is_none() { 2.0 * b + luecke } else { b };
                if kanal_knopf(ui, &t, kanal == *w, egui::vec2(breite, theme::H_S)).clicked() {
                    wahl = Some(*w);
                }
            }
        });
    }
    if let Some(k) = wahl {
        neu = Some(mit(port, k));
    }
    neu
}

/// Kleine erklärende Zeile in einem Menü (umbrochen, zurückhaltend).
fn menue_hinweis(ui: &mut Ui, text: &str) {
    egui::Frame::NONE.inner_margin(egui::Margin { left: 8, right: 8, top: 2, bottom: 5 }).show(ui, |ui| {
        // linksbündig: im Menü (Blocksatz-Layout) zöge egui die Wörter sonst auseinander
        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.add(egui::Label::new(egui::RichText::new(text).font(theme::schrift(theme::FS_NEBEN)).color(theme::t_2())).wrap());
        });
    });
}

fn kanal_knopf(ui: &mut Ui, text: &str, an: bool, groesse: egui::Vec2) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(groesse, egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, an, text));
    let z = theme::Zustand::von(&resp).an(an);
    let (bg, fg) = if an {
        (theme::farbe_im_zustand(theme::akzent(), z), theme::akzent_text())
    } else {
        let (b, f) = theme::knopf_farben(theme::Knopf::Normal, z);
        (b.unwrap_or(theme::ctl()), f)
    };
    ui.painter().rect_filled(r, theme::ecke_m(), bg);
    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, text, theme::schrift(theme::FS_TEXT), fg);
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    fn port(name: &str) -> GeraetePort {
        osynth_engine::port_lesbar(name)
    }

    #[test]
    fn texte() {
        let leer = Geraete::default();
        assert_eq!(text(SpurArt::Audio, &Eingang::Standard, &leer), "Kein Audio");
        assert_eq!(text(SpurArt::Midi, &Eingang::Standard, &leer), "Kein Audio");
        let g = Geraete {
            verbunden: true,
            audio_ein: vec![port("Komplete Audio 6 MK2 Analog Stereo Input 1/2:capture_FL"), port("Komplete Audio 6 MK2 Analog Stereo Input 1/2:capture_FR"), port("Internes Audio Pro:capture_AUX0")],
            midi_ein: vec![(port("Midi-Bridge:Komplete Audio 6 MK2: MIDI 1 (capture)"), true), (port("BLE MIDI 1:out"), false)],
            ..Default::default()
        };
        assert_eq!(text(SpurArt::Audio, &Eingang::Standard, &g), "Eingang 1–2");
        // Headset als Ausgang: sein Mikrofon ist Eingang 1 und hat nur einen Kanal. Der
        // Standard bleibt in diesem Gerät, kein Paar mit dem Eingang der nächsten Karte.
        let headset = Geraete { verbunden: true, audio_ein: vec![port("HyperX Cloud III Wireless Mono:capture_MONO"), port("Internes Audio Pro:capture_AUX0")], ..Default::default() };
        assert_eq!(text(SpurArt::Audio, &Eingang::Standard, &headset), "Eingang 1");
        assert_eq!(text(SpurArt::Audio, &Eingang::Audio { erster: 2, stereo: false }, &g), "Eingang 3");
        assert_eq!(text(SpurArt::Audio, &Eingang::Audio { erster: 2, stereo: true }, &g), "Eingang 3–4 (fehlt)");
        assert_eq!(text(SpurArt::Midi, &Eingang::Standard, &g), "Alle MIDI");
        assert_eq!(text(SpurArt::Midi, &Eingang::Midi { port: String::new(), kanal: Some(10) }, &g), "Alle MIDI · K10");
        assert_eq!(text(SpurArt::Midi, &Eingang::Midi { port: "Midi-Bridge:Komplete Audio 6 MK2: MIDI 1 (capture)".into(), kanal: Some(2) }, &g), "Komplete Audio 6 MK2 · MIDI 1 · K2");
        assert_eq!(text(SpurArt::Midi, &Eingang::Midi { port: "BLE MIDI 1:out".into(), kanal: None }, &g), "BLE MIDI 1 · out (aus)");
        // af-32: Ein abgezogenes Gerät fällt auf alle MIDI-Eingänge zurück, der Kanal bleibt
        let weg = Eingang::Midi { port: "USB:weg".into(), kanal: None };
        assert_eq!(text(SpurArt::Midi, &weg, &g), "Alle MIDI");
        assert_eq!(ersatz_fuer(SpurArt::Midi, &weg, &g).as_deref(), Some("USB · weg"));
        assert_eq!(text(SpurArt::Midi, &Eingang::Midi { port: "USB:weg".into(), kanal: Some(3) }, &g), "Alle MIDI · K3");
        assert_eq!(beschriftung("Alle MIDI", Some("USB · weg")), "Eingang: Alle MIDI, USB · weg fehlt");
        // kein Rückfall: Port da, ausgeschaltet, Standard, Audiospur, kein Audio-Server
        assert_eq!(ersatz_fuer(SpurArt::Midi, &Eingang::Midi { port: "BLE MIDI 1:out".into(), kanal: None }, &g), None);
        assert_eq!(ersatz_fuer(SpurArt::Midi, &Eingang::Standard, &g), None);
        assert_eq!(ersatz_fuer(SpurArt::Audio, &Eingang::Audio { erster: 9, stereo: true }, &g), None);
        assert_eq!(ersatz_fuer(SpurArt::Midi, &weg, &leer), None);
        assert_eq!(geraet_kurz("Komplete Audio 6 MK2 Analog Stereo Input 1/2"), "Komplete Audio 6 MK2");
        assert_eq!(geraet_kurz("Internes Audio Pro"), "Internes Audio Pro");
        assert_eq!(geraet_kurz("AD104 High Definition Audio Controller Digitales Stereo (HDMI) [24MB56]"), "AD104 High Definition Audio Controller");
    }
}
