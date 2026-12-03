//! Tastenkürzel an einer Stelle (Logic-Standard mit Strg statt Cmd, Stevens Entscheidung
//! vom 27.11.). [`KUERZEL`] ist die Vorgabe; die gültige Belegung (Vorgabe plus eigene Kürzel
//! aus den Einstellungen) liefert `crate::kuerzel::belegung` (Paket E, OSY-16).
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
    /// E: Editor (Pianoroll bei MIDI, Audio-Editor bei Audio, OSY-121)
    Editor,
    /// D: Geräte-Reiter ein/aus (OSY-121)
    Geraete,
    /// P: Editor/Pianoroll ein/aus (bleibt neben E, OSY-121)
    Pianoroll,
    /// B: Inspektor-Spalte links ein/aus (OSY-119; I ist Mithören)
    Inspektor,
    Loeschen,
    /// L: Loop für alle gewählten Clips umschalten (OSY-122)
    LoopUmschalten,
    TeilenAmPlayhead,
    AllesAuswaehlen,
    Kopieren,
    Einfuegen,
    Duplizieren,
    /// Strg+X: Auswahl kopieren und löschen (OSY-7)
    Ausschneiden,
    Quantisieren,
    /// Einrasten an/aus im Editor mit Fokus (Magnet-Knopf, OSY-4)
    Einrasten,
    AudioImportieren,
    Oeffnen,
    Neu,
    /// Z: auf die Auswahl zoomen, ohne Auswahl auf das ganze Projekt; noch einmal Z kehrt
    /// zur vorigen Ansicht zurück (OSY-3, Logic)
    ZoomAuswahl,
    /// Strg+Umschalt+D: Ordner-/Summen-Stapel für die gewählten Spuren anlegen (OSY-31, Logic)
    SpurStapel,
    /// Strg+D: Spur duplizieren (Logic „Neue Spur mit gleichen Einstellungen“, OSY-9)
    SpurDuplizieren,
    /// Strg+Rücktaste: ausgewählte Spur löschen (Logic Cmd+Rücktaste, OSY-53); Entf löscht
    /// sie nur, wenn zuletzt in ihren Spurkopf geklickt wurde und keine Clips gewählt sind
    SpurLoeschen,
    Hoch,
    Runter,
    Links,
    Rechts,
    /// Strg+↑/↓: gewählte Clips bzw. Noten eine Oktave hoch/runter (OSY-123)
    OktaveHoch,
    OktaveRunter,
    /// Umschalt+↑/↓: gewählte Clips bzw. Noten einen Halbton hoch/runter (OSY-123)
    HalbtonHoch,
    HalbtonRunter,
    Abbrechen,
    Beenden,
    Einstellungen,
    /// T: Werkzeugmenü an der Maus (Logic, OSY-54)
    Werkzeugmenue,
    /// Umschalt+T: Strg+Klick-Werkzeugmenü an der Maus (OSY-92)
    StrgWerkzeugmenue,
    /// F1: Übersicht aller Tastenkürzel als Overlay (OSY-93)
    KuerzelUebersicht,
    /// A: Unterspuren der Automation ein- und ausblenden (Logic, OSY-21)
    Automation,
    /// G: globale Spur (Tempo und Taktart) ein- und ausblenden (Logic, OSY-23)
    GlobaleSpuren,
    /// H: versteckte Spuren im Arrangement ein- und ausblenden (Logic Hide-Modus, OSY-225)
    SpurenVerstecken,
    /// M: ausgewählte Spur(en) stummschalten (OSY-169)
    SpurStumm,
    /// S: ausgewählte Spur(en) Solo (OSY-169)
    SpurSolo,
    /// Umschalt+R: ausgewählte Spur(en) aufnahmebereit schalten (OSY-169)
    SpurAufnahme,
    /// Alt+M: gewählte Clips (Arrangement) bzw. Noten (Pianoroll) stummschalten (OSY-169)
    ClipStumm,
    /// Strg+J: gewählte Clips (Arrangement) bzw. Noten gleicher Tonhöhe (Pianoroll) kleben (OSY-169)
    ClipKleben,
    /// Alt+,: Playhead zum vorherigen Marker springen (OSY-169)
    MarkerZurueck,
    /// Alt+.: Playhead zum nächsten Marker springen (OSY-169)
    MarkerVor,
}

#[derive(Clone, Copy, Debug)]
pub struct Kuerzel {
    pub taste: Key,
    pub strg: bool,
    pub alt: bool,
    pub umschalt: bool,
    pub aktion: Taste,
}

const fn k(taste: Key, strg: bool, umschalt: bool, aktion: Taste) -> Kuerzel {
    Kuerzel { taste, strg, alt: false, umschalt, aktion }
}

const fn k_alt(taste: Key, strg: bool, umschalt: bool, aktion: Taste) -> Kuerzel {
    Kuerzel { taste, strg, alt: true, umschalt, aktion }
}

/// Die Tabelle. Reihenfolge zählt: längere Kombinationen (mit Umschalt/Alt) zuerst.
pub const KUERZEL: &[Kuerzel] = &[
    k(Key::Z, true, true, Taste::Wiederholen),
    k(Key::D, true, true, Taste::SpurStapel),
    k(Key::I, true, true, Taste::AudioImportieren),
    k(Key::T, false, true, Taste::StrgWerkzeugmenue),
    k(Key::R, false, true, Taste::SpurAufnahme),
    k(Key::ArrowUp, false, true, Taste::HalbtonHoch),
    k(Key::ArrowDown, false, true, Taste::HalbtonRunter),
    k_alt(Key::M, false, false, Taste::ClipStumm),
    k_alt(Key::Comma, false, false, Taste::MarkerZurueck),
    k_alt(Key::Period, false, false, Taste::MarkerVor),
    k(Key::Space, false, false, Taste::PlayStop),
    k(Key::R, false, false, Taste::Aufnahme),
    k(Key::C, false, false, Taste::Cycle),
    k(Key::K, false, false, Taste::Metronom),
    k(Key::Enter, false, false, Taste::ZumAnfang),
    k(Key::Comma, false, false, Taste::TaktZurueck),
    k(Key::Period, false, false, Taste::TaktVor),
    k(Key::S, true, false, Taste::Sichern),
    k(Key::S, false, false, Taste::SpurSolo),
    k(Key::M, false, false, Taste::SpurStumm),
    k(Key::J, true, false, Taste::ClipKleben),
    k(Key::Z, true, false, Taste::Rueckgaengig),
    k(Key::B, true, false, Taste::Export),
    k(Key::B, false, false, Taste::Inspektor),
    k(Key::X, false, false, Taste::Mixer),
    k(Key::E, false, false, Taste::Editor),
    k(Key::D, false, false, Taste::Geraete),
    k(Key::P, false, false, Taste::Pianoroll),
    k(Key::L, false, false, Taste::LoopUmschalten),
    k(Key::Delete, false, false, Taste::Loeschen),
    k(Key::Backspace, false, false, Taste::Loeschen),
    k(Key::T, true, false, Taste::TeilenAmPlayhead),
    k(Key::A, true, false, Taste::AllesAuswaehlen),
    k(Key::C, true, false, Taste::Kopieren),
    k(Key::V, true, false, Taste::Einfuegen),
    k(Key::R, true, false, Taste::Duplizieren),
    k(Key::X, true, false, Taste::Ausschneiden),
    k(Key::D, true, false, Taste::SpurDuplizieren),
    k(Key::Backspace, true, false, Taste::SpurLoeschen),
    k(Key::Z, false, false, Taste::ZoomAuswahl),
    // OSY-123: Strg+↑/↓ transponiert um eine Oktave (Pfeil-Zoom abgeschafft)
    k(Key::ArrowUp, true, false, Taste::OktaveHoch),
    k(Key::ArrowDown, true, false, Taste::OktaveRunter),
    k(Key::Q, false, false, Taste::Quantisieren),
    k(Key::N, false, false, Taste::Einrasten),
    k(Key::O, true, false, Taste::Oeffnen),
    k(Key::N, true, false, Taste::Neu),
    k(Key::Q, true, false, Taste::Beenden),
    k(Key::Comma, true, false, Taste::Einstellungen),
    k(Key::ArrowUp, false, false, Taste::Hoch),
    k(Key::ArrowDown, false, false, Taste::Runter),
    k(Key::ArrowLeft, false, false, Taste::Links),
    k(Key::ArrowRight, false, false, Taste::Rechts),
    k(Key::Escape, false, false, Taste::Abbrechen),
    k(Key::T, false, false, Taste::Werkzeugmenue),
    k(Key::F1, false, false, Taste::KuerzelUebersicht),
    k(Key::A, false, false, Taste::Automation),
    k(Key::G, false, false, Taste::GlobaleSpuren),
    k(Key::H, false, false, Taste::SpurenVerstecken),
];

/// Kürzel als Text für Menüs („Strg+B“).
pub fn text(aktion: Taste) -> String {
    let b = crate::kuerzel::belegung();
    b.iter().find(|k| k.aktion == aktion).map(|k| crate::kuerzel::text_von(crate::kuerzel::Kombination::von(k))).unwrap_or_default()
}

/// Wohin ein Kürzel geht, das kein Programm-Kürzel ist (Bearbeiten, Zoom, Z …).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weiche {
    /// Arrangement (`Arrangement::taste`)
    Arrangement,
    /// Editor unten, Pianoroll (`Pianoroll::taste`, gefüllt von Paket P: Z auf den Clip,
    /// Strg+↑/↓ senkrecht, Strg+X für Noten)
    Editor,
}

/// Die Weiche: Hat der Editor unten den Fokus (zuletzt dort geklickt, Reiter offen) und zeigt
/// er einen MIDI-Clip, gehen die Kürzel an die Pianoroll, sonst ans Arrangement.
pub fn weiche(editor_fokus: bool, editor_midi: bool) -> Weiche {
    if editor_fokus && editor_midi { Weiche::Editor } else { Weiche::Arrangement }
}

/// Gedrückte Kürzel dieses Bildes abholen und aus der Eingabe nehmen, damit kein Knopf mit
/// Fokus sie noch sieht. Bei Texteingabe: nichts.
pub fn abholen(ctx: &Context) -> Vec<Taste> {
    if ctx.text_edit_focused() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let belegung = crate::kuerzel::belegung();
    let kuerzel: &[Kuerzel] = &belegung;
    ctx.input_mut(|i| {
        i.events.retain(|e| {
            // egui-winit macht aus Strg+C/X/V eigene Ereignisse statt Tasten (Strg+V nur, wenn
            // die System-Zwischenablage Text hat): hier wieder zu Kürzeln
            let zwischenablage = match e {
                egui::Event::Copy => Some(Taste::Kopieren),
                egui::Event::Cut => Some(Taste::Ausschneiden),
                egui::Event::Paste(_) => Some(Taste::Einfuegen),
                _ => None,
            };
            if let Some(t) = zwischenablage {
                out.push(t);
                return false;
            }
            let egui::Event::Key { key, pressed: true, modifiers, .. } = e else { return true };
            let strg = modifiers.ctrl || modifiers.command;
            match kuerzel.iter().find(|k| k.taste == *key && k.strg == strg && k.alt == modifiers.alt && k.umschalt == modifiers.shift) {
                Some(k) => {
                    out.push(k.aktion);
                    false
                }
                None => true,
            }
        });
        // losgelassene Tasten der Kürzel ebenfalls schlucken
        i.events.retain(|e| !matches!(e, egui::Event::Key { key, pressed: false, .. } if kuerzel.iter().any(|k| k.taste == *key)));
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
                assert!(!(a.taste == b.taste && a.strg == b.strg && a.alt == b.alt && a.umschalt == b.umschalt), "{a:?} doppelt");
            }
        }
        assert_eq!(text(Taste::Export), "Strg+B");
        assert_eq!(text(Taste::Wiederholen), "Strg+Umschalt+Z");
        assert_eq!(text(Taste::PlayStop), "Leertaste");
        assert_eq!(text(Taste::OktaveHoch), "Strg+↑");
        assert_eq!(text(Taste::OktaveRunter), "Strg+↓");
        assert_eq!(text(Taste::HalbtonHoch), "Umschalt+↑");
        assert_eq!(text(Taste::HalbtonRunter), "Umschalt+↓");
        assert_eq!(text(Taste::Editor), "E");
        assert_eq!(text(Taste::Geraete), "D");
        assert_eq!(text(Taste::Inspektor), "B");
        assert_eq!(text(Taste::LoopUmschalten), "L");
        assert_eq!(text(Taste::Ausschneiden), "Strg+X");
        assert_eq!(text(Taste::SpurDuplizieren), "Strg+D");
        assert_eq!(text(Taste::SpurLoeschen), "Strg+Rücktaste");
    }

    #[test]
    fn weiche_nach_fokus() {
        assert_eq!(weiche(true, true), Weiche::Editor);
        assert_eq!(weiche(true, false), Weiche::Arrangement);
        assert_eq!(weiche(false, true), Weiche::Arrangement);
    }

    #[test]
    fn zwischenablage_wird_zu_kuerzeln() {
        let ctx = Context::default();
        let mut eingabe = egui::RawInput::default();
        eingabe.events = vec![egui::Event::Cut, egui::Event::Copy, egui::Event::Paste("x".into())];
        let mut gefunden = Vec::new();
        let mut aus = ctx.run_ui(eingabe, |ui| gefunden = abholen(ui.ctx()));
        aus.textures_delta.clear();
        assert_eq!(gefunden, vec![Taste::Ausschneiden, Taste::Kopieren, Taste::Einfuegen]);
    }
}
