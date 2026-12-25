//! Werks-Kits im eingebauten Drum-Kit (OSY-27, Stevens Entscheidung 38).
//!
//! OSYNTH bringt drei Elektro-Kits mit, die das Crate `osynth-drummer` zur Laufzeit aus
//! Drum-Synthese rechnet (im Repo liegt keine Audiodatei). Hier werden sie zu Klängen eines
//! Drum-Kits: Jeder Klang wird **wie jedes Sample ins Projekt importiert**. Das Projekt behält
//! seine Kopie; Neu-Öffnen, Wiedergabe und Export hängen danach nicht mehr am Drummer-Crate,
//! und ein später nachgestimmtes Kit ändert kein bestehendes Projekt.
//!
//! Die Kits stehen überall zur Wahl, wo ein Drum-Kit entsteht oder befüllt wird:
//! * „+“ über den Spurköpfen: „Spur mit Werks-Kit“ ([`spur_menue`]),
//! * Rechtsklick auf einen Spurkopf: „Werks-Kit laden“ ([`kopf_menue`], Kit wechseln),
//! * „+ Zeile“ im Step-Sequencer: einzelne Werks-Klänge als neue Zeile ([`zeilen_menue`]),
//! * Leiste „Drummer“: Ein Stil bringt sein Kit mit, wenn die Spur noch keins hat.
//!
//! Jeder Klang liegt auf dem Ton seiner Rolle nach General MIDI ([`ton`]); so passt ein Muster
//! des Drummers auf das Kit und ebenso auf ein Drum-Plugin.
use crate::aktion::Aktion;
use crate::malen::{self, GrpArt, Segment};
use crate::sitzung::Sitzung;
use eframe::egui::{self, Id};
use osynth_drummer::klang::{self, Kit};
use osynth_modell::drummer::{KitArt, Rolle};
use osynth_modell::{Klang, SampleVerweis, Spur, SpurArt};
use std::sync::OnceLock;

/// Wie die Kits in der Oberfläche heißen. Frage an Steven (Bericht des Drummer-Kerns, Frage 1):
/// eigene Namen oder die Modellnummern, die jeder Produzent kennt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KitNamen {
    /// „Rund“, „Druck“, „Hart“
    Eigene,
    /// „808“, „909“, „Modern“
    Modellnummern,
}

/// Vorgabe: die eigenen Namen (empfohlen im Bericht des Kerns).
pub const KIT_NAMEN: KitNamen = KitNamen::Eigene;

/// Name eines Werks-Kits in Menüs und im Spurkopf.
pub fn name(art: KitArt) -> &'static str {
    match (KIT_NAMEN, art) {
        (KitNamen::Eigene, a) => a.name(),
        (KitNamen::Modellnummern, KitArt::Rund) => "808",
        (KitNamen::Modellnummern, KitArt::Druck) => "909",
        (KitNamen::Modellnummern, KitArt::Hart) => "Modern",
    }
}

/// Zwei Worte zum Charakter, rechts im Menü.
pub fn charakter(art: KitArt) -> &'static str {
    match art {
        KitArt::Rund => "analog, weich",
        KitArt::Druck => "kurz, kräftig",
        KitArt::Hart => "modern, scharf",
    }
}

/// Aussteuerungsreserve der Werks-Klänge in dB. Der Drummer-Kern normiert die Kick auf
/// −1 dBFS; spielen Kick, Snare und Hats zusammen mit vollem Anschlag, läge die Summe einer
/// Spur bei Fader 0 dB sonst über 0 dBFS (gemessen bis +2,6 dBFS, `tests/drummer_pegel.rs`).
/// Mit der Reserve bleibt ein Drummer-Clip auch im lautesten Eck des Felds darunter, und für
/// Bass und Synths ist im Mix noch Platz.
pub const WERKS_PEGEL_DB: f64 = -6.0;

/// Ton, auf dem der Klang einer Rolle im Kit liegt: die Schlagzeug-Belegung nach General MIDI.
pub fn ton(rolle: Rolle) -> u8 {
    rolle.gm_note()
}

/// Rolle, die auf einem Ton liegt.
pub fn rolle_fuer_ton(t: u8) -> Option<Rolle> {
    Rolle::ALLE.into_iter().find(|r| ton(*r) == t)
}

/// Die Klänge eines Werks-Kits. Das erste Mal wird gerechnet (in der Release-Fassung etwa
/// 55 ms), danach liegt das Kit im Speicher des Programms.
pub fn kit(art: KitArt) -> &'static Kit {
    static KITS: [OnceLock<Kit>; 3] = [OnceLock::new(), OnceLock::new(), OnceLock::new()];
    KITS[art as usize].get_or_init(|| klang::kit(art))
}

/// Dateiname, unter dem ein Werks-Klang im Projekt liegt: „Hart Kick.wav“.
pub fn dateiname(art: KitArt, rolle: Rolle) -> String {
    format!("{} {}.wav", name(art), rolle.name())
}

/// Trägt ein Klang noch den Namen, den ihm ein Werks-Kit gegeben hat („Kick“ mit dem Sample
/// „Hart Kick.wav“, als zweiter Klang derselben Rolle „Kick Hart“)? Dann hat ihn niemand von
/// Hand benannt (`steps::klang_ersetzen`).
pub fn ist_werksname(klang_name: &str, datei: &str) -> bool {
    KitArt::ALLE.into_iter().any(|a| Rolle::ALLE.into_iter().any(|r| dateiname(a, r) == datei && (r.name() == klang_name || format!("{} {}", r.name(), name(a)) == klang_name)))
}

/// Was [`Sitzung::werkskit_laden`] mit Klängen macht, die schon auf einem Ton liegen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KitModus {
    /// Kit wechseln: Die Klänge auf den zwölf Tönen der Rollen werden ersetzt. Lautstärke, Pan
    /// und Choke-Gruppe eines ersetzten Klangs bleiben, seine Tonhöhe geht auf 0 zurück (sie
    /// gehörte zum alten Sample). Klänge auf anderen Tönen bleiben liegen.
    Ersetzen,
    /// Nur Töne füllen, auf denen noch nichts liegt.
    NurFehlende,
}

impl Sitzung {
    /// Einen Werks-Klang rechnen und wie jedes Sample direkt im Objektlager des Projekts ablegen
    /// (atomar über `verlauf/tmp`, ohne weltbeschreibbaren `/tmp`-Umweg).
    pub fn werksklang_importieren(&mut self, art: KitArt, rolle: Rolle) -> Result<SampleVerweis, String> {
        let faktor = 10f64.powf(WERKS_PEGEL_DB / 20.0) as f32;
        let k = kit(art).klang(rolle);
        let samples: Vec<f32> = k.samples.iter().map(|x| x * faktor).collect();
        let wav = klang::wav_bytes(&samples, k.abtastrate);
        let (inhalt, _) = self.speicher().lager().ablegen_bytes(&wav).map_err(|e| format!("Werks-Klang: {e}"))?;
        Ok(SampleVerweis {
            datei: dateiname(art, rolle),
            inhalt,
            bytes: wav.len() as u64,
        })
    }

    /// **Werks-Kit in das Drum-Kit einer Spur laden.** Jede der zwölf Rollen kommt als eigenes
    /// Sample ins Projekt und als Klang auf ihren Ton ([`ton`]). Liefert, wie viele Klänge
    /// gesetzt wurden. Die Spur bekommt das Kit, wenn sie noch keins hat.
    pub fn werkskit_laden(&mut self, spur_id: &str, art: KitArt, modus: KitModus) -> Result<usize, String> {
        if self.projekt.spur(spur_id).is_none_or(|s| s.art != SpurArt::Midi) {
            return Err("Ein Drum-Kit gibt es nur auf MIDI-Spuren".into());
        }
        let mut gesetzt = 0;
        for rolle in Rolle::ALLE {
            let t = ton(rolle);
            let alt = self.projekt.spur(spur_id).and_then(|s| s.drumkit.as_ref()).and_then(|k| k.klang(t)).cloned();
            if modus == KitModus::NurFehlende && alt.is_some() {
                continue;
            }
            let sample = self.werksklang_importieren(art, rolle)?;
            let mut k = Klang::neu(rolle.name(), t, sample);
            if let Some(alt) = alt {
                k.lautstaerke_db = alt.lautstaerke_db;
                k.pan = alt.pan;
                k.choke = alt.choke;
            }
            let kit = self.projekt.spur_mut(spur_id).and_then(|s| s.drumkit_mut()).ok_or("Die Spur gibt es nicht mehr")?;
            kit.klang_setzen(k);
            gesetzt += 1;
        }
        if let Some(kit) = self.projekt.spur_mut(spur_id).and_then(|s| s.drumkit_mut())
            && (modus == KitModus::Ersetzen || kit.werk.is_none() && gesetzt == Rolle::ALLE.len())
        {
            kit.werk = Some(art);
        }
        Ok(gesetzt)
    }
}

/// Was im Spurkopf neben dem Namen steht: das Plugin-Instrument, sonst „Drum-Kit“ bzw.
/// „Drum-Kit · Hart“, wenn das Kit aus einem Werks-Kit stammt.
pub fn instrument_text(spur: &Spur) -> Option<String> {
    let name = crate::spurkopf::instrument_name(spur)?;
    match spur.drumkit_aktiv().and_then(|k| k.werk) {
        Some(art) => Some(format!("{name} \u{00b7} {}", self::name(art))),
        None => Some(name.to_string()),
    }
}

/// Aktionen rund um Werks-Kits und den Drummer, die die Sitzung brauchen (Samples importieren).
#[derive(Clone, Debug)]
pub enum KitAktion {
    /// Neue Spur „Drums“ mit diesem Werks-Kit
    SpurNeu(KitArt),
    /// Werks-Kit in das Drum-Kit der Spur (ID) laden: Kit wechseln
    Laden { spur: String, art: KitArt },
    /// Ein Werks-Klang als neue Zeile im Muster des Clips (und als Klang im Kit der Spur)
    Zeile { clip: String, art: KitArt, rolle: Rolle },
}

/// „+“ über den Spurköpfen: Einträge „Spur mit Werks-Kit“.
pub fn spur_menue(ui: &mut egui::Ui, aktionen: &mut Vec<Aktion>) {
    malen::menue_trenner(ui);
    malen::menue_titel(ui, "Spur mit Werks-Kit");
    for art in KitArt::ALLE {
        if malen::menue_eintrag(ui, &format!("Drum-Kit {}", name(art)), charakter(art), true).on_hover_text(art.beschreibung()).clicked() {
            aktionen.push(Aktion::Kit(KitAktion::SpurNeu(art)));
            ui.close();
        }
    }
}

/// Rechtsklick auf den Spurkopf einer MIDI-Spur ohne Plugin-Instrument: „Werks-Kit laden“.
pub fn kopf_menue(ui: &mut egui::Ui, spur: &Spur, aktionen: &mut Vec<Aktion>) {
    if spur.art != SpurArt::Midi || spur.plugin_instrument() {
        return;
    }
    malen::menue_trenner(ui);
    malen::menue_titel(ui, "Werks-Kit laden");
    let jetzt = spur.drumkit.as_ref().and_then(|k| k.werk);
    for art in KitArt::ALLE {
        let neben = if jetzt == Some(art) { malen::HAKEN } else { charakter(art) };
        if malen::menue_eintrag(ui, &format!("Drum-Kit {}", name(art)), neben, true).on_hover_text(art.beschreibung()).clicked() {
            aktionen.push(Aktion::Kit(KitAktion::Laden { spur: spur.id.clone(), art }));
            ui.close();
        }
    }
}

/// „+ Zeile“ im Step-Sequencer: die Klänge eines Werks-Kits als neue Zeile. Oben wählt man
/// das Kit, das Menü bleibt dabei offen.
pub fn zeilen_menue(ui: &mut egui::Ui, wahl: &mut KitArt, clip_id: &str, aktionen: &mut Vec<Aktion>) {
    malen::menue_trenner(ui);
    malen::menue_titel(ui, "Werks-Klang");
    let segs: Vec<Segment> = KitArt::ALLE.into_iter().map(|a| Segment::text(name(a)).an(a == *wahl).tipp(a.beschreibung())).collect();
    let b = malen::grp_breite(ui.painter(), GrpArt::Klein, &segs);
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width().max(b + 16.0), crate::theme::GRP_SM_H + 8.0), egui::Sense::hover());
    let (rs, _) = malen::grp(ui, Id::unique("werkskit-wahl"), egui::pos2(r.min.x + 8.0, r.center().y), GrpArt::Klein, &segs);
    for (art, resp) in KitArt::ALLE.into_iter().zip(rs) {
        if resp.clicked() {
            *wahl = art;
        }
    }
    // zwei Spalten, damit das Menü nicht höher wird als das Fenster
    let breite = ui.available_width().max(220.0);
    for paar in Rolle::ALLE.chunks(2) {
        let (zeile, _) = ui.allocate_exact_size(egui::vec2(breite, crate::theme::H_M), egui::Sense::hover());
        for (i, rolle) in paar.iter().enumerate() {
            let r = egui::Rect::from_min_size(egui::pos2(zeile.min.x + i as f32 * breite / 2.0, zeile.min.y), egui::vec2(breite / 2.0, crate::theme::H_M));
            let resp = ui.interact(r, Id::unique(("werksklang", rolle.kennung())), egui::Sense::click());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Werks-Klang {}", rolle.name())));
            let z = crate::theme::Zustand::von(&resp);
            let (bg, fg) = crate::theme::knopf_farben(crate::theme::Knopf::Still, z);
            if let Some(bg) = bg {
                ui.painter().rect_filled(r, crate::theme::ecke_m(), if z.gedrueckt { bg } else { crate::theme::ctl_hover() });
            }
            ui.painter().text(egui::pos2(r.min.x + crate::theme::abstand::M, r.center().y), egui::Align2::LEFT_CENTER, rolle.name(), crate::theme::schrift(crate::theme::FS_BASIS), if z.hover || z.gedrueckt { fg } else { crate::theme::t() });
            if resp.on_hover_text(format!("{} aus dem Kit „{}“ als neue Zeile ({})", rolle.name(), name(*wahl), crate::bearbeiten::notenname(ton(*rolle)))).clicked() {
                aktionen.push(Aktion::Kit(KitAktion::Zeile { clip: clip_id.to_string(), art: *wahl, rolle: *rolle }));
                ui.close();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn werksklang_import_nutzt_kein_temp_dir_und_legt_im_projektlager_ab() {
        let tmp = tempfile::tempdir().unwrap();
        let ordner = tmp.path().join("WerkskitTest");
        let mut s = Sitzung::neu(&ordner, "WerkskitTest").unwrap();

        let praefix = format!("osynth-werkskit-{}-", std::process::id());
        let vorher: BTreeSet<_> = std::fs::read_dir(std::env::temp_dir())
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .filter(|n| n.to_string_lossy().starts_with(&praefix))
            .collect();

        let verweis = s.werksklang_importieren(KitArt::Hart, Rolle::Kick).unwrap();
        assert_eq!(verweis.datei, dateiname(KitArt::Hart, Rolle::Kick));
        assert!(verweis.bytes > 44);
        let pfad = s.sample_pfad(&verweis);
        assert!(pfad.starts_with(&ordner) && pfad.is_file());
        assert!(s.sample_dauer(&verweis).unwrap() > 0.05);
        assert_eq!(
            s.speicher().lager().pruefen(&verweis.inhalt),
            projektstand::inhalt::Objektzustand::InOrdnung { bytes: verweis.bytes }
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let modus = std::fs::metadata(&pfad).unwrap().permissions().mode() & 0o777;
            assert_eq!(modus, 0o444, "Objekt im Lager muss schreibgeschützt (0o444) sein");
        }
        assert_eq!(
            std::fs::read_dir(ordner.join("verlauf").join("tmp")).unwrap().count(),
            0,
            "verlauf/tmp muss danach leer sein"
        );

        let nachher: BTreeSet<_> = std::fs::read_dir(std::env::temp_dir())
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .filter(|n| n.to_string_lossy().starts_with(&praefix))
            .collect();
        assert_eq!(vorher, nachher, "es darf nichts unter temp_dir entstehen");
    }
}
