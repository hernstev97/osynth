//! Wächter des Designsystems (UI-Feinschliff, 2.12.2026, `theme.rs`).
//!
//! Liest den Quelltext der Oberfläche und scheitert, wenn außerhalb von `theme.rs` eine
//! Schriftgröße, ein Eckenradius, eine Farbe oder eine 1-Punkt-Linie als lose Zahl steht.
//! So bleibt das System ein System: Wer eine neue Größe oder Farbe braucht, legt sie im
//! Thema als Stufe oder Rolle an.
//!
//! Ausnahmen:
//! - `analog_rack.rs`, `eigen/kompressor.rs`, `eigen/opto2a.rs`, `eigen/passiv_eq1a.rs` und
//!   `eigen/rack.rs`: die farbigen 1:1-Analog-Hardware-Module (Kompressor, Opto-2A, Passiv-EQ 1A,
//!   Clipper, Transient-Shaper) mit eigenem statischem Material-Atlas.
//! - `eigen/vorbild.rs` und das große Fenster des Kanal-EQ (`eigen/eq/`, außer `klein.rs`):
//!   im Aussehen der Vorbilder (Stevens Entscheidung vom 02.12.2026, `AGENTS.md`). Kurzfassung
//!   und Mixer-Vorschau des Kanal-EQ (`eigen/eq/klein.rs`) bleiben im Designsystem und werden
//!   geprüft. Dasselbe gilt für die großen Fenster der Multiband-Dynamik (`eigen/multiband/`)
//!   und des Limiters (`eigen/limiter/`), jeweils außer ihrer Kurzfassung `klein.rs`.
//! - eine Zeile mit `// ds:ok <Grund>`: begründete Einzelfälle.
//! - Dateien in `tests/designsystem_offen.txt` (noch nicht umgestellt; am Ende leer).
//!
//! Nur einen Teil prüfen (während der Arbeit an einem Bereich):
//! `DESIGNSYSTEM_NUR="mixer.rs geraete.rs" cargo test -p osynth --test designsystem`
use std::path::{Path, PathBuf};

const AUSNAHMEN: [&str; 7] = [
    "theme.rs",
    "analog_rack.rs",
    "eigen/kompressor.rs",
    "eigen/opto2a.rs",
    "eigen/passiv_eq1a.rs",
    "eigen/rack.rs",
    "eigen/vorbild.rs",
];

/// Ganze Ordner im Aussehen eines Vorbilds; `AUSSER` nennt die Dateien darin, die trotzdem
/// zum Designsystem gehören.
const AUSNAHME_ORDNER: [&str; 3] = ["eigen/eq/", "eigen/multiband/", "eigen/limiter/"];
const AUSSER: [&str; 3] = ["eigen/eq/klein.rs", "eigen/multiband/klein.rs", "eigen/limiter/klein.rs"];

fn ausgenommen(rel: &str) -> bool {
    AUSNAHMEN.contains(&rel) || (AUSNAHME_ORDNER.iter().any(|o| rel.starts_with(o)) && !AUSSER.contains(&rel))
}

fn quelldateien(ordner: &Path, aus: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(ordner).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            quelldateien(&p, aus);
        } else if p.extension().is_some_and(|x| x == "rs") {
            aus.push(p);
        }
    }
}

/// Zeile ohne Kommentar und ohne den Inhalt von Zeichenketten (Länge bleibt gleich).
fn ohne_kommentar_und_text(zeile: &str) -> String {
    let mut aus = String::with_capacity(zeile.len());
    let z: Vec<char> = zeile.chars().collect();
    let mut i = 0;
    let mut im_text = false;
    while i < z.len() {
        let c = z[i];
        if im_text {
            if c == '\\' {
                aus.push_str("  ");
                i += 2;
                continue;
            }
            if c == '"' {
                im_text = false;
                aus.push('"');
            } else {
                aus.push(' ');
            }
        } else if c == '"' {
            im_text = true;
            aus.push('"');
        } else if c == '/' && z.get(i + 1) == Some(&'/') {
            break;
        } else {
            aus.push(c);
        }
        i += 1;
    }
    aus
}

/// Argumente eines Aufrufs ab der öffnenden Klammer bei `auf` (oberste Ebene, an Kommas
/// getrennt). `None`, wenn die Klammer im Text nicht schließt.
fn argumente(text: &str, auf: usize) -> Option<Vec<String>> {
    let b = text.as_bytes();
    let (mut tiefe, mut start, mut args) = (0i32, auf + 1, Vec::new());
    for i in auf..b.len() {
        match b[i] {
            b'(' | b'[' | b'{' => tiefe += 1,
            b')' | b']' | b'}' => {
                tiefe -= 1;
                if tiefe == 0 {
                    args.push(text[start..i].trim().to_string());
                    return Some(args);
                }
            }
            b',' if tiefe == 1 => {
                args.push(text[start..i].trim().to_string());
                start = i + 1;
            }
            _ => {}
        }
    }
    None
}

fn ist_zahl(s: &str) -> Option<f64> {
    let s = s.trim().trim_end_matches("f32").trim_end_matches('_');
    if s.is_empty() || !s.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return None;
    }
    s.parse().ok()
}

/// Alle Fundstellen von `nadel` in `text` (Byte-Positionen hinter der Nadel).
fn stellen(text: &str, nadel: &str) -> Vec<usize> {
    let mut aus = Vec::new();
    let mut ab = 0;
    while let Some(i) = text[ab..].find(nadel) {
        aus.push(ab + i + nadel.len());
        ab += i + nadel.len();
    }
    aus
}

fn zeile_von(text: &str, pos: usize) -> usize {
    text[..pos].matches('\n').count()
}

fn pruefen(datei: &str, roh: &str) -> Vec<String> {
    // Tests am Ende der Datei gehören nicht zur Oberfläche
    let ende = roh.find("#[cfg(test)]\nmod ").unwrap_or(roh.len());
    let roh = &roh[..ende];
    let erlaubt: Vec<bool> = roh.lines().map(|z| z.contains("// ds:ok")).collect();
    let text: String = roh.lines().map(ohne_kommentar_und_text).collect::<Vec<_>>().join("\n");
    let mut f = Vec::new();
    let mut melden = |pos: usize, was: String| {
        let z = zeile_von(&text, pos);
        if !erlaubt.get(z).copied().unwrap_or(false) {
            f.push(format!("{datei}:{}: {was}", z + 1));
        }
    };

    // 1) Schriftgrößen: nur Stufen aus dem Thema
    for nadel in ["schrift(", "schrift_medium(", "schrift_semibold(", "schrift_bold("] {
        for pos in stellen(&text, nadel) {
            let vor = text[..pos - nadel.len()].chars().last();
            if vor.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                continue; // anderer Name, der auf „schrift(“ endet
            }
            if let Some(a) = argumente(&text, pos - 1) {
                if let Some(v) = a.first().and_then(|s| ist_zahl(s)) {
                    melden(pos, format!("Schriftgröße {v} als lose Zahl; Stufe `theme::FS_*` benutzen"));
                }
            }
        }
    }
    for nadel in ["FontId::new(", "FontId::proportional(", "FontId::monospace("] {
        for pos in stellen(&text, nadel) {
            melden(pos, "Schrift direkt gebaut; `theme::schrift*(theme::FS_*)` benutzen".into());
        }
    }

    // 2) Eckenradien: nur 0 oder Stufen aus dem Thema
    for nadel in ["CornerRadius::same(", ".corner_radius("] {
        for pos in stellen(&text, nadel) {
            if let Some(v) = argumente(&text, pos - 1).and_then(|a| a.first().and_then(|s| ist_zahl(s))) {
                if v != 0.0 {
                    melden(pos, format!("Eckenradius {v} als lose Zahl; `theme::RADIUS_*` / `theme::ecke_*()` benutzen"));
                }
            }
        }
    }
    for nadel in ["rect_filled(", "rect_stroke(", ".rect("] {
        for pos in stellen(&text, nadel) {
            if let Some(v) = argumente(&text, pos - 1).and_then(|a| a.get(1).and_then(|s| ist_zahl(s))) {
                if v != 0.0 {
                    melden(pos, format!("Eckenradius {v} als lose Zahl; `theme::RADIUS_*` / `theme::ecke_*()` benutzen"));
                }
            }
        }
    }
    for nadel in ["nw: ", "ne: ", "sw: ", "se: "] {
        for pos in stellen(&text, nadel) {
            let rest: String = text[pos..].chars().take_while(|c| c.is_ascii_digit()).collect();
            let danach = text[pos + rest.len()..].chars().next();
            if !rest.is_empty() && rest != "0" && matches!(danach, Some(',' | ' ' | '}' | '\n')) {
                melden(pos, format!("Eckenradius {rest} als lose Zahl; `theme::RADIUS_*` benutzen"));
            }
        }
    }

    // 3) Farben: nur Rollen aus dem Thema
    for nadel in [
        "Color32::from_rgb(",
        "Color32::from_rgba_premultiplied(",
        "Color32::from_rgba_unmultiplied(",
        "Color32::from_gray(",
        "Color32::from_black_alpha(",
        "Color32::from_white_alpha(",
        "const fn rgb(",
        "rgb(0x",
    ] {
        for pos in stellen(&text, nadel) {
            melden(pos, format!("Farbe als lose Zahl (`{}…`); Rolle im Thema anlegen", nadel.trim_end_matches('(')));
        }
    }
    for name in ["WHITE", "BLACK", "RED", "GREEN", "BLUE", "YELLOW", "GRAY", "DARK_GRAY", "LIGHT_GRAY", "GOLD", "ORANGE", "BROWN", "KHAKI", "DARK_RED", "DARK_GREEN", "DARK_BLUE", "LIGHT_RED", "LIGHT_GREEN", "LIGHT_BLUE", "LIGHT_YELLOW"] {
        let nadel = format!("Color32::{name}");
        for pos in stellen(&text, &nadel) {
            if text[pos..].chars().next().is_some_and(|c| c.is_alphanumeric() || c == '_') {
                continue;
            }
            melden(pos, format!("`{nadel}`; Rolle aus dem Thema benutzen (z. B. `theme::WEISS`)"));
        }
    }

    // 4) Linien: 1-Punkt-Striche werden auf DP-2 (1,7) unscharf
    for pos in stellen(&text, "Stroke::new(") {
        if argumente(&text, pos - 1).and_then(|a| a.first().and_then(|s| ist_zahl(s))) == Some(1.0) {
            melden(pos, "Strich von 1 Punkt; `theme::strich(ppp, farbe)` oder `malen::rahmen` benutzen".into());
        }
    }
    f
}

fn wurzel() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

#[test]
fn oberflaeche_benutzt_nur_stufen_und_rollen() {
    let src = wurzel();
    let mut dateien = Vec::new();
    quelldateien(&src, &mut dateien);
    dateien.sort();
    let nur: Vec<String> = std::env::var("DESIGNSYSTEM_NUR").unwrap_or_default().split([' ', ',']).filter(|s| !s.is_empty()).map(String::from).collect();
    let offen_datei = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/designsystem_offen.txt");
    let offen: Vec<String> = std::fs::read_to_string(&offen_datei).unwrap_or_default().lines().map(str::trim).filter(|z| !z.is_empty() && !z.starts_with('#')).map(String::from).collect();
    let mut fehler = Vec::new();
    let mut geprueft = 0;
    for d in &dateien {
        let rel = d.strip_prefix(&src).unwrap().to_string_lossy().replace('\\', "/");
        if ausgenommen(&rel) {
            continue;
        }
        if nur.is_empty() {
            if offen.contains(&rel) {
                continue;
            }
        } else if !nur.iter().any(|n| &rel == n) {
            continue;
        }
        geprueft += 1;
        fehler.extend(pruefen(&rel, &std::fs::read_to_string(d).unwrap()));
    }
    assert!(geprueft > 0, "keine Datei geprüft (DESIGNSYSTEM_NUR falsch geschrieben? Pfade relativ zu crates/osynth/src)");
    for o in &offen {
        assert!(src.join(o).exists(), "designsystem_offen.txt nennt eine Datei, die es nicht gibt: {o}");
    }
    assert!(fehler.is_empty(), "{} Verstöße gegen das Designsystem (siehe theme.rs):\n{}", fehler.len(), fehler.join("\n"));
}

#[test]
fn ausnahmen_sind_eng_gefasst() {
    // das große Fenster des Kanal-EQ ist ausgenommen, seine zwei kleinen Orte nicht
    assert!(ausgenommen("eigen/vorbild.rs") && ausgenommen("eigen/eq/anzeige.rs") && ausgenommen("eigen/eq/mod.rs"));
    assert!(!ausgenommen("eigen/eq/klein.rs") && !ausgenommen("eigen/limiter.rs") && !ausgenommen("eigen/mod.rs") && !ausgenommen("mixer.rs"));
    assert!(ausgenommen("eigen/multiband/anzeige.rs") && ausgenommen("eigen/multiband/feld.rs") && !ausgenommen("eigen/multiband/klein.rs"));
    for d in AUSNAHMEN.iter().chain(&AUSSER) {
        assert!(wurzel().join(d).exists(), "Ausnahme nennt eine Datei, die es nicht gibt: {d}");
    }
}

#[test]
fn waechter_erkennt_lose_zahlen() {
    let f = pruefen(
        "probe.rs",
        r#"
fn a(p: &Painter) {
    p.text(pos, Align2::LEFT_CENTER, "x", theme::schrift(11.5), theme::T);
    p.rect_filled(Rect::from_min_size(pos2(1.0, 2.0), vec2(3.0, 4.0)), 3.0, theme::CTL);
    p.rect_filled(r, CornerRadius::same(5), Color32::from_rgb(1, 2, 3));
    p.rect_stroke(r, 0.0, Stroke::new(1.0, Color32::WHITE), StrokeKind::Inside);
    let c = CornerRadius { nw: 8, ne: 0, sw: 0, se: 0 };
}
"#,
    );
    let alle = f.join("\n");
    for erwartet in ["Schriftgröße 11.5", "Eckenradius 3 ", "Eckenradius 5 ", "Color32::from_rgb", "Color32::WHITE", "Strich von 1 Punkt", "Eckenradius 8 "] {
        assert!(alle.contains(erwartet), "„{erwartet}“ nicht erkannt:\n{alle}");
    }
    // erlaubt: Stufen, Rollen, gerechnete Radien, begründete Ausnahme, Kommentare, Texte
    let f = pruefen(
        "probe.rs",
        r#"
fn a(p: &Painter) {
    // theme::schrift(11.5) im Kommentar
    p.text(pos, Align2::LEFT_CENTER, "rgb(0x123456)", theme::schrift(theme::FS_NEBEN), theme::T);
    p.rect_filled(r, 0.0, theme::CTL);
    p.rect_filled(r, theme::ecke_m(), theme::CTL);
    p.rect_filled(r, h / 2.0, Color32::TRANSPARENT);
    p.rect_stroke(r, theme::RADIUS_M, theme::strich(ppp, theme::LINE), StrokeKind::Inside);
    p.line_segment([a, b], Stroke::new(1.5, theme::T));
    p.line_segment([a, b], Stroke::new(1.0, theme::T)); // ds:ok Probe
}
"#,
    );
    assert!(f.is_empty(), "falscher Alarm:\n{}", f.join("\n"));
}
