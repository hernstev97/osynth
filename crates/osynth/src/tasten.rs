//! Tastenkürzel an einer Stelle (Logic-Standard mit Strg statt Cmd, Stevens Entscheidung
//! vom 27.11.). Später aus einer Einstellung ladbar: dafür nur [`KUERZEL`] ersetzen.
use eframe::egui::{self, Context, Key};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taste {
    PlayStop,
    Aufnahme,
    Cycle,
    Metronom,
    ZumAnfang,
    TaktZurueck,
    TaktVor,
    Sichern,
    Rueckgaengig,
    Wiederholen,
    Export,
    Mixer,
    Pianoroll,
    Loeschen,
    TeilenAmPlayhead,
    AllesAuswaehlen,
    Kopieren,
    Einfuegen,
    Duplizieren,
    Quantisieren,
    /// Einrasten an/aus im Editor mit Fokus (Magnet-Knopf, OSY-4)
    Einrasten,
    AudioImportieren,
    Oeffnen,
    Neu,
    ZoomRein,
    ZoomRaus,
    Hoch,
    Runter,
    Links,
    Rechts,
    OktaveHoch,
    OktaveRunter,
    Abbrechen,
}

#[derive(Clone, Copy, Debug)]
pub struct Kuerzel {
    pub taste: Key,
    pub strg: bool,
    pub umschalt: bool,
    pub aktion: Taste,
}

const fn k(taste: Key, strg: bool, umschalt: bool, aktion: Taste) -> Kuerzel {
    Kuerzel { taste, strg, umschalt, aktion }
}

/// Die Tabelle. Reihenfolge zählt: längere Kombinationen (mit Umschalt) zuerst.
pub const KUERZEL: &[Kuerzel] = &[
    k(Key::Z, true, true, Taste::Wiederholen),
    k(Key::I, true, true, Taste::AudioImportieren),
    k(Key::ArrowUp, false, true, Taste::OktaveHoch),
    k(Key::ArrowDown, false, true, Taste::OktaveRunter),
    k(Key::Space, false, false, Taste::PlayStop),
    k(Key::R, false, false, Taste::Aufnahme),
    k(Key::C, false, false, Taste::Cycle),
    k(Key::K, false, false, Taste::Metronom),
    k(Key::Enter, false, false, Taste::ZumAnfang),
    k(Key::Comma, false, false, Taste::TaktZurueck),
    k(Key::Period, false, false, Taste::TaktVor),
    k(Key::S, true, false, Taste::Sichern),
    k(Key::Z, true, false, Taste::Rueckgaengig),
    k(Key::B, true, false, Taste::Export),
    k(Key::X, false, false, Taste::Mixer),
    k(Key::P, false, false, Taste::Pianoroll),
    k(Key::Delete, false, false, Taste::Loeschen),
    k(Key::Backspace, false, false, Taste::Loeschen),
    k(Key::T, true, false, Taste::TeilenAmPlayhead),
    k(Key::A, true, false, Taste::AllesAuswaehlen),
    k(Key::C, true, false, Taste::Kopieren),
    k(Key::V, true, false, Taste::Einfuegen),
    k(Key::R, true, false, Taste::Duplizieren),
    k(Key::Q, false, false, Taste::Quantisieren),
    k(Key::N, false, false, Taste::Einrasten),
    k(Key::O, true, false, Taste::Oeffnen),
    k(Key::N, true, false, Taste::Neu),
    k(Key::ArrowRight, true, false, Taste::ZoomRein),
    k(Key::ArrowLeft, true, false, Taste::ZoomRaus),
    k(Key::ArrowUp, false, false, Taste::Hoch),
    k(Key::ArrowDown, false, false, Taste::Runter),
    k(Key::ArrowLeft, false, false, Taste::Links),
    k(Key::ArrowRight, false, false, Taste::Rechts),
    k(Key::Escape, false, false, Taste::Abbrechen),
];

/// Kürzel als Text für Menüs („Strg+B“).
pub fn text(aktion: Taste) -> String {
    let Some(k) = KUERZEL.iter().find(|k| k.aktion == aktion) else { return String::new() };
    let mut s = String::new();
    if k.strg {
        s.push_str("Strg+");
    }
    if k.umschalt {
        s.push_str("Umschalt+");
    }
    s.push_str(match k.taste {
        Key::Space => "Leertaste",
        Key::Enter => "Eingabe",
        Key::Delete => "Entf",
        Key::Comma => ",",
        Key::Period => ".",
        t => t.name(),
    });
    s
}

/// Gedrückte Kürzel dieses Bildes abholen und aus der Eingabe nehmen, damit kein Knopf mit
/// Fokus sie noch sieht. Bei Texteingabe: nichts.
pub fn abholen(ctx: &Context) -> Vec<Taste> {
    if ctx.text_edit_focused() {
        return Vec::new();
    }
    let mut out = Vec::new();
    ctx.input_mut(|i| {
        i.events.retain(|e| {
            let egui::Event::Key { key, pressed: true, modifiers, .. } = e else { return true };
            let strg = modifiers.ctrl || modifiers.command;
            match KUERZEL.iter().find(|k| k.taste == *key && k.strg == strg && k.umschalt == modifiers.shift && !modifiers.alt) {
                Some(k) => {
                    out.push(k.aktion);
                    false
                }
                None => true,
            }
        });
        // losgelassene Tasten der Kürzel ebenfalls schlucken
        i.events.retain(|e| !matches!(e, egui::Event::Key { key, pressed: false, .. } if KUERZEL.iter().any(|k| k.taste == *key)));
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eindeutig_und_lesbar() {
        for (i, a) in KUERZEL.iter().enumerate() {
            for b in &KUERZEL[i + 1..] {
                assert!(!(a.taste == b.taste && a.strg == b.strg && a.umschalt == b.umschalt), "{a:?} doppelt");
            }
        }
        assert_eq!(text(Taste::Export), "Strg+B");
        assert_eq!(text(Taste::Wiederholen), "Strg+Umschalt+Z");
        assert_eq!(text(Taste::PlayStop), "Leertaste");
    }
}
