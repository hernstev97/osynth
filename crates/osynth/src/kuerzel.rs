//! Tastenkürzel änderbar (OSY-16, Paket E; Stevens Entscheidung 3: Logic-Standard mit Strg
//! statt Cmd, später änderbar).
//!
//! Die Vorgabe ist die Tabelle [`tasten::KUERZEL`] (Bedeutung und Logic-Standard bleiben dort).
//! Hier liegt die **gültige Belegung**: Vorgabe plus eigene Kürzel aus den Einstellungen
//! (`Einstellungen::kuerzel`, nur geänderte Aktionen). [`tasten::abholen`] und
//! [`tasten::text`] lesen [`belegung`]. Die Oberfläche läuft in einem Thread; die Belegung
//! gilt je Thread (Tests laufen damit unabhängig voneinander).
//!
//! Neue Kürzel (z. B. aus Paket S) brauchen nur einen Eintrag in `tasten::KUERZEL` und hier
//! einen Namen in [`AKTIONEN`]; der Test `jede_aktion_hat_einen_namen` erinnert daran.
use crate::tasten::{self, Kuerzel, Taste};
use eframe::egui::Key;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

/// Eine Tastenkombination (Strg, Alt und/oder Umschalt + Taste, OSY-169).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kombination {
    pub taste: Key,
    pub strg: bool,
    pub alt: bool,
    pub umschalt: bool,
}

impl Kombination {
    pub fn von(k: &Kuerzel) -> Kombination {
        Kombination { taste: k.taste, strg: k.strg, alt: k.alt, umschalt: k.umschalt }
    }
}

/// Aktionen mit Namen und Gruppe für den Reiter „Kürzel“, in Anzeigereihenfolge.
pub const AKTIONEN: &[(Taste, &str, &str)] = &[
    (Taste::PlayStop, "Abspielen / Stoppen", "Transport"),
    (Taste::Aufnahme, "Aufnahme", "Transport"),
    (Taste::Cycle, "Cycle an/aus", "Transport"),
    (Taste::Metronom, "Metronom an/aus", "Transport"),
    (Taste::ZumAnfang, "Zum Anfang", "Transport"),
    (Taste::TaktZurueck, "Einen Takt zurück", "Transport"),
    (Taste::TaktVor, "Einen Takt vor", "Transport"),
    (Taste::MarkerZurueck, "Vorheriger Marker", "Transport"),
    (Taste::MarkerVor, "Nächster Marker", "Transport"),
    (Taste::Rueckgaengig, "Rückgängig", "Bearbeiten"),
    (Taste::Wiederholen, "Wiederholen", "Bearbeiten"),
    (Taste::AllesAuswaehlen, "Alles auswählen", "Bearbeiten"),
    (Taste::Kopieren, "Kopieren", "Bearbeiten"),
    (Taste::Einfuegen, "Einfügen", "Bearbeiten"),
    (Taste::Duplizieren, "Duplizieren", "Bearbeiten"),
    (Taste::Ausschneiden, "Ausschneiden", "Bearbeiten"),
    (Taste::Loeschen, "Löschen", "Bearbeiten"),
    (Taste::LoopUmschalten, "Loop umschalten", "Bearbeiten"),
    (Taste::ClipStumm, "Clip / Note stummschalten", "Bearbeiten"),
    (Taste::ClipKleben, "Clips / Noten kleben", "Bearbeiten"),
    (Taste::TeilenAmPlayhead, "Teilen am Playhead", "Bearbeiten"),
    (Taste::Quantisieren, "Quantisieren", "Bearbeiten"),
    (Taste::Einrasten, "Einrasten an/aus", "Bearbeiten"),
    (Taste::SpurStumm, "Spur stummschalten", "Bearbeiten"),
    (Taste::SpurSolo, "Spur Solo", "Bearbeiten"),
    (Taste::SpurAufnahme, "Spur aufnahmebereit", "Bearbeiten"),
    (Taste::SpurDuplizieren, "Spur duplizieren", "Bearbeiten"),
    (Taste::SpurStapel, "Summen-Stapel anlegen", "Bearbeiten"),
    (Taste::SpurLoeschen, "Spur löschen", "Bearbeiten"),
    (Taste::Abbrechen, "Auswahl aufheben", "Bearbeiten"),
    (Taste::Werkzeugmenue, "Werkzeugmenü an der Maus", "Bearbeiten"),
    (Taste::StrgWerkzeugmenue, "Strg+Klick-Werkzeugmenü", "Bearbeiten"),
    (Taste::OktaveHoch, "Eine Oktave hoch", "Bearbeiten"),
    (Taste::OktaveRunter, "Eine Oktave runter", "Bearbeiten"),
    (Taste::HalbtonHoch, "Einen Halbton hoch", "Bearbeiten"),
    (Taste::HalbtonRunter, "Einen Halbton runter", "Bearbeiten"),
    (Taste::Inspektor, "Inspektor ein/aus", "Ansicht"),
    (Taste::Mixer, "Mixer ein/aus", "Ansicht"),
    (Taste::Geraete, "Geräte ein/aus", "Ansicht"),
    (Taste::Editor, "Editor ein/aus", "Ansicht"),
    (Taste::Pianoroll, "Pianoroll ein/aus", "Ansicht"),
    (Taste::GlobaleSpuren, "Tempo-Spur ein/aus", "Ansicht"),
    (Taste::Automation, "Automation ein/aus", "Ansicht"),
    (Taste::SpurenVerstecken, "Versteckte Spuren ein/aus", "Ansicht"),
    (Taste::ZoomAuswahl, "Auf Auswahl zoomen", "Ansicht"),
    (Taste::Hoch, "Auswahl hoch", "Navigation"),
    (Taste::Runter, "Auswahl runter", "Navigation"),
    (Taste::Links, "Auswahl links", "Navigation"),
    (Taste::Rechts, "Auswahl rechts", "Navigation"),
    (Taste::Sichern, "Sichern (Version)", "Projekt"),
    (Taste::Export, "Exportieren", "Projekt"),
    (Taste::AudioImportieren, "Audiodatei importieren", "Projekt"),
    (Taste::Neu, "Neues Projekt", "Projekt"),
    (Taste::Oeffnen, "Projekt öffnen", "Projekt"),
    (Taste::Einstellungen, "Einstellungen", "Projekt"),
    (Taste::KuerzelUebersicht, "Tastenkürzel-Übersicht", "Projekt"),
    (Taste::Beenden, "OSYNTH beenden", "Projekt"),
];

/// Name einer Aktion für Anzeige (fehlt einer, der Rust-Name).
pub fn name(a: Taste) -> String {
    AKTIONEN.iter().find(|x| x.0 == a).map(|x| x.1.to_string()).unwrap_or_else(|| format!("{a:?}"))
}

/// Schlüssel einer Aktion in der Einstellungsdatei (stabil: der Rust-Name, z. B. „PlayStop“).
pub fn aktion_id(a: Taste) -> String {
    format!("{a:?}")
}

/// Alle Aktionen, die die Vorgabe kennt, in Anzeigereihenfolge (erst [`AKTIONEN`], dann
/// noch unbenannte aus `tasten::KUERZEL`).
pub fn alle_aktionen() -> Vec<Taste> {
    let mut v: Vec<Taste> = AKTIONEN.iter().map(|x| x.0).collect();
    for k in tasten::KUERZEL {
        if !v.contains(&k.aktion) {
            v.push(k.aktion);
        }
    }
    v
}

fn aktion_aus_id(id: &str) -> Option<Taste> {
    alle_aktionen().into_iter().find(|a| aktion_id(*a) == id)
}

// ---------------------------------------------------------------------------
// Text ↔ Kombination
// ---------------------------------------------------------------------------

const NAMEN: &[(Key, &str)] = &[
    (Key::Space, "Leertaste"),
    (Key::Enter, "Eingabe"),
    (Key::Delete, "Entf"),
    (Key::Backspace, "Rücktaste"),
    (Key::Escape, "Esc"),
    (Key::Tab, "Tab"),
    (Key::Comma, ","),
    (Key::Period, "."),
    (Key::Minus, "-"),
    (Key::Plus, "+"),
    (Key::ArrowUp, "↑"),
    (Key::ArrowDown, "↓"),
    (Key::ArrowLeft, "←"),
    (Key::ArrowRight, "→"),
    (Key::Home, "Pos1"),
    (Key::End, "Ende"),
    (Key::PageUp, "Bild↑"),
    (Key::PageDown, "Bild↓"),
    (Key::Insert, "Einfg"),
];

pub fn tasten_name(k: Key) -> String {
    NAMEN.iter().find(|(x, _)| *x == k).map(|(_, n)| n.to_string()).unwrap_or_else(|| k.name().to_string())
}

/// „Strg+Alt+Umschalt+Z“, „Leertaste“, „Alt+,“.
pub fn text_von(k: Kombination) -> String {
    let mut s = String::new();
    if k.strg {
        s.push_str("Strg+");
    }
    if k.alt {
        s.push_str("Alt+");
    }
    if k.umschalt {
        s.push_str("Umschalt+");
    }
    s.push_str(&tasten_name(k.taste));
    s
}

/// Umkehrung von [`text_von`] (auch englische Tastennamen von egui).
pub fn lesen(text: &str) -> Option<Kombination> {
    let mut rest = text.trim();
    let mut k = Kombination { taste: Key::Space, strg: false, alt: false, umschalt: false };
    loop {
        if let Some(r) = rest.strip_prefix("Strg+") {
            k.strg = true;
            rest = r;
        } else if let Some(r) = rest.strip_prefix("Alt+") {
            k.alt = true;
            rest = r;
        } else if let Some(r) = rest.strip_prefix("Umschalt+") {
            k.umschalt = true;
            rest = r;
        } else {
            break;
        }
    }
    k.taste = NAMEN.iter().find(|(_, n)| *n == rest).map(|(x, _)| *x).or_else(|| Key::from_name(rest))?;
    Some(k)
}

// ---------------------------------------------------------------------------
// Belegung
// ---------------------------------------------------------------------------

/// Vorgabe plus eigene Kürzel (Einstellungsdatei) → gültige Tabelle. Unbekannte Aktionen und
/// unlesbare Tasten in der Datei werden übergangen.
pub fn berechnen(eigene: &BTreeMap<String, Vec<String>>) -> Vec<Kuerzel> {
    let mut v: Vec<Kuerzel> = tasten::KUERZEL.to_vec();
    for (id, tasten) in eigene {
        let Some(a) = aktion_aus_id(id) else { continue };
        v.retain(|k| k.aktion != a);
        for t in tasten {
            if let Some(k) = lesen(t) {
                v.push(Kuerzel { taste: k.taste, strg: k.strg, alt: k.alt, umschalt: k.umschalt, aktion: a });
            }
        }
    }
    v
}

thread_local! {
    static BELEGUNG: RefCell<Rc<Vec<Kuerzel>>> = RefCell::new(Rc::new(tasten::KUERZEL.to_vec()));
}

/// Die gültige Belegung (für `tasten.rs`).
pub fn belegung() -> Rc<Vec<Kuerzel>> {
    BELEGUNG.with(|b| b.borrow().clone())
}

/// Eigene Kürzel aus den Einstellungen anwenden.
pub fn anwenden(eigene: &BTreeMap<String, Vec<String>>) {
    let v = berechnen(eigene);
    BELEGUNG.with(|b| *b.borrow_mut() = Rc::new(v));
}

/// Kombinationen einer Aktion in einer Belegung.
pub fn von_aktion(b: &[Kuerzel], a: Taste) -> Vec<Kombination> {
    b.iter().filter(|k| k.aktion == a).map(Kombination::von).collect()
}

/// Welche andere Aktion hat diese Kombination schon?
pub fn belegt_von(b: &[Kuerzel], k: Kombination, ausser: Taste) -> Option<Taste> {
    b.iter().find(|x| x.aktion != ausser && Kombination::von(x) == k).map(|x| x.aktion)
}

/// Kombinationen, die mehr als einer Aktion gehören (z. B. von Hand in der Datei).
pub fn konflikte(b: &[Kuerzel]) -> Vec<(Kombination, Vec<Taste>)> {
    let mut out: Vec<(Kombination, Vec<Taste>)> = Vec::new();
    for k in b {
        let c = Kombination::von(k);
        match out.iter_mut().find(|(x, _)| *x == c) {
            Some((_, v)) if !v.contains(&k.aktion) => v.push(k.aktion),
            Some(_) => {}
            None => out.push((c, vec![k.aktion])),
        }
    }
    out.retain(|(_, v)| v.len() > 1);
    out
}

/// Aktion `a` auf `k` legen (ersetzt ihre bisherigen Kürzel). Hat eine andere Aktion `k`,
/// verliert sie es (Logic: „Ersetzen“); die Oberfläche fragt vorher mit [`belegt_von`].
pub fn belegen(eigene: &mut BTreeMap<String, Vec<String>>, a: Taste, k: Kombination) {
    let jetzt = berechnen(eigene);
    if let Some(andere) = belegt_von(&jetzt, k, a) {
        let rest: Vec<String> = von_aktion(&jetzt, andere).into_iter().filter(|x| *x != k).map(text_von).collect();
        eigene.insert(aktion_id(andere), rest);
    }
    eigene.insert(aktion_id(a), vec![text_von(k)]);
    aufraeumen(eigene);
}

/// Aktion ohne Kürzel.
pub fn entfernen(eigene: &mut BTreeMap<String, Vec<String>>, a: Taste) {
    eigene.insert(aktion_id(a), Vec::new());
    aufraeumen(eigene);
}

/// Eine Aktion auf die Vorgabe zurück.
pub fn zuruecksetzen(eigene: &mut BTreeMap<String, Vec<String>>, a: Taste) {
    eigene.remove(&aktion_id(a));
}

/// Hat die Aktion ein eigenes Kürzel (weicht von der Vorgabe ab)?
pub fn geaendert(eigene: &BTreeMap<String, Vec<String>>, a: Taste) -> bool {
    eigene.contains_key(&aktion_id(a))
}

/// Einträge, die genau der Vorgabe entsprechen, aus der Datei nehmen.
fn aufraeumen(eigene: &mut BTreeMap<String, Vec<String>>) {
    let vorgabe = tasten::KUERZEL;
    eigene.retain(|id, tasten| {
        let Some(a) = aktion_aus_id(id) else { return true };
        let v: Vec<String> = von_aktion(vorgabe, a).into_iter().map(text_von).collect();
        *tasten != v
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jede_aktion_hat_einen_namen() {
        for k in tasten::KUERZEL {
            assert!(AKTIONEN.iter().any(|x| x.0 == k.aktion), "{:?} braucht einen Namen in kuerzel::AKTIONEN", k.aktion);
        }
    }

    #[test]
    fn texte_hin_und_zurueck() {
        for k in tasten::KUERZEL {
            let c = Kombination::von(k);
            assert_eq!(lesen(&text_von(c)), Some(c), "{}", text_von(c));
        }
        assert_eq!(lesen("Strg+Umschalt+Z"), Some(Kombination { taste: Key::Z, strg: true, alt: false, umschalt: true }));
        assert_eq!(lesen("Strg+Alt+Umschalt+M"), Some(Kombination { taste: Key::M, strg: true, alt: true, umschalt: true }));
        assert_eq!(lesen("Alt+,"), Some(Kombination { taste: Key::Comma, strg: false, alt: true, umschalt: false }));
        assert_eq!(lesen("Strg+,"), Some(Kombination { taste: Key::Comma, strg: true, alt: false, umschalt: false }));
        assert_eq!(lesen("ArrowUp"), Some(Kombination { taste: Key::ArrowUp, strg: false, alt: false, umschalt: false }));
        assert_eq!(lesen("Strg+Quatsch"), None);
    }

    #[test]
    fn vorgabe_ohne_konflikte_und_logic_standard() {
        let b = berechnen(&BTreeMap::new());
        assert!(konflikte(&b).is_empty(), "{:?}", konflikte(&b));
        let t = |a| von_aktion(&b, a).into_iter().map(text_von).collect::<Vec<_>>();
        // Entscheidung 3
        assert_eq!(t(Taste::PlayStop), ["Leertaste"]);
        assert_eq!(t(Taste::Aufnahme), ["R"]);
        assert_eq!(t(Taste::Cycle), ["C"]);
        assert_eq!(t(Taste::Metronom), ["K"]);
        assert_eq!(t(Taste::Sichern), ["Strg+S"]);
        assert_eq!(t(Taste::Rueckgaengig), ["Strg+Z"]);
        assert_eq!(t(Taste::Wiederholen), ["Strg+Umschalt+Z"]);
        assert_eq!(t(Taste::Export), ["Strg+B"]);
        assert_eq!(t(Taste::Mixer), ["X"]);
        assert_eq!(t(Taste::Pianoroll), ["P"]);
        assert_eq!(t(Taste::Loeschen), ["Entf", "Rücktaste"]);
        assert_eq!(t(Taste::TeilenAmPlayhead), ["Strg+T"]);
        assert_eq!(t(Taste::ZumAnfang), ["Eingabe"]);
        assert_eq!(t(Taste::Duplizieren), ["Strg+R"]);
        assert_eq!(t(Taste::Einstellungen), ["Strg+,"]);
        assert_eq!(t(Taste::Beenden), ["Strg+Q"]);
    }

    #[test]
    fn umbelegen_konflikt_zuruecksetzen() {
        let mut e = BTreeMap::new();
        let strg_k = Kombination { taste: Key::K, strg: true, alt: false, umschalt: false };
        // frei: einfach belegen
        belegen(&mut e, Taste::Metronom, strg_k);
        let b = berechnen(&e);
        assert_eq!(von_aktion(&b, Taste::Metronom), [strg_k]);
        assert_eq!(belegt_von(&b, Kombination { taste: Key::K, strg: false, alt: false, umschalt: false }, Taste::PlayStop), None, "K ist jetzt frei");
        // belegt: „C“ gehört Cycle
        let c = Kombination { taste: Key::C, strg: false, alt: false, umschalt: false };
        assert_eq!(belegt_von(&b, c, Taste::Metronom), Some(Taste::Cycle));
        belegen(&mut e, Taste::Metronom, c);
        let b = berechnen(&e);
        assert_eq!(von_aktion(&b, Taste::Metronom), [c]);
        assert!(von_aktion(&b, Taste::Cycle).is_empty(), "Cycle hat C abgegeben");
        assert!(konflikte(&b).is_empty());
        // zurücksetzen: Metronom wieder K; Cycle wieder C
        zuruecksetzen(&mut e, Taste::Metronom);
        zuruecksetzen(&mut e, Taste::Cycle);
        assert!(e.is_empty());
        // von Hand doppelt in der Datei: erkannt
        e.insert("Metronom".into(), vec!["C".into()]);
        let k = konflikte(&berechnen(&e));
        assert_eq!(k.len(), 1);
        assert_eq!(k[0].1, [Taste::Cycle, Taste::Metronom]);
        // zurück auf genau die Vorgabe: Eintrag verschwindet aus der Datei
        let mut e = BTreeMap::new();
        belegen(&mut e, Taste::Metronom, Kombination { taste: Key::K, strg: false, alt: false, umschalt: false });
        assert!(e.is_empty());
        // unbekannte Aktion in der Datei schadet nicht
        e.insert("GibtEsNicht".into(), vec!["Strg+J".into()]);
        assert_eq!(berechnen(&e).len(), tasten::KUERZEL.len());
    }

    #[test]
    fn tasten_lesen_die_belegung() {
        let mut e = BTreeMap::new();
        belegen(&mut e, Taste::Export, Kombination { taste: Key::E, strg: true, alt: false, umschalt: true });
        anwenden(&e);
        assert_eq!(tasten::text(Taste::Export), "Strg+Umschalt+E");
        anwenden(&BTreeMap::new());
        assert_eq!(tasten::text(Taste::Export), "Strg+B");
    }
}
