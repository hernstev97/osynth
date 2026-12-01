//! Rückfrage beim Löschen eines Busses (af-41, OSY-12; Steven 1.12.).
//!
//! Solange noch Spuren oder andere Busse auf einen Bus geleitet sind, fragt OSYNTH vor dem
//! Löschen nach; ein Bus, auf den nichts geleitet ist, verschwindet weiter sofort. „Geleitet“
//! heißt: Der Ausgang des Kanals zeigt auf den Bus, oder der Kanal schickt mit einem Send mit
//! Pegel auf ihn ([`zufluss`]). Beide Wege zum Löschen gehen hier durch ([`anfragen`]): „Bus
//! löschen“ im Kontextmenü des Mixers und Entf bei ausgewähltem Bus ([`entf`]).
//!
//! Der Dialog sieht aus wie die Tempo-Nachfrage beim Import (`App::tempo_frage_zeigen`):
//! Titel, ein Satz, rechts unten „Abbrechen“ und „Löschen“. Eingabe = Löschen, Esc = Abbrechen.
//! Strg+Z holt nach dem Löschen wie bisher alles zurück (ein Schritt im Verlauf).
use crate::malen;
use crate::mixer;
use crate::tasten::{self, Taste};
use crate::theme;
use crate::zustand::Auswahl;
use eframe::egui::{self, Id, vec2};
use osynth_modell::{Ausgang, Kanal, Projekt};

/// Zählen Sends mit Pegel als „auf den Bus geleitet“? `false` = nur Ausgänge lösen die
/// Rückfrage aus. Leicht änderbare Stelle (Frage an Steven im Bericht).
pub const SENDS_ZAEHLEN: bool = true;

/// Wer auf einen Bus geleitet ist.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Zufluss {
    /// Spuren, deren Ausgang auf den Bus zeigt
    pub spuren: usize,
    /// andere Busse, deren Ausgang auf den Bus zeigt
    pub busse: usize,
    /// Kanäle (Spuren, Busse), die mit einem Send mit Pegel auf den Bus schicken
    pub sends: usize,
}

impl Zufluss {
    /// Ist noch etwas auf den Bus geleitet? Dann fragt OSYNTH vor dem Löschen nach.
    pub fn vorhanden(&self) -> bool {
        self.spuren + self.busse + self.sends > 0
    }
}

/// Hat der Kanal einen Send mit Pegel auf den Bus (nicht ausgeschaltet, nicht auf −∞)?
fn sendet_auf(k: &Kanal, bus_id: &str) -> bool {
    SENDS_ZAEHLEN && k.sends.iter().any(|s| s.ziel == bus_id && !s.aus && s.pegel_db > crate::widgets::FADER_BODEN_DB)
}

/// Was auf den Bus `bus_id` geleitet ist: Ausgänge von Spuren und Bussen, Sends mit Pegel.
pub fn zufluss(p: &Projekt, bus_id: &str) -> Zufluss {
    let ziel = Ausgang::Bus(bus_id.to_string());
    let spuren = p.spuren.iter().map(|s| &s.kanal);
    let busse = p.busse.iter().filter(|b| b.id != bus_id).map(|b| &b.kanal);
    Zufluss {
        spuren: spuren.clone().filter(|k| k.ausgang == ziel).count(),
        busse: busse.clone().filter(|k| k.ausgang == ziel).count(),
        sends: spuren.chain(busse).filter(|k| sendet_auf(k, bus_id)).count(),
    }
}

/// Titel der Rückfrage: „Bus „Drums“ löschen?“
pub fn titel(name: &str) -> String {
    format!("Bus „{name}“ löschen?")
}

/// Text der Rückfrage: „3 Spuren sind auf ihn geleitet und gehen danach auf den Master.“,
/// dazu bei Sends „2 Kanäle senden auf ihn; ihre Sends fallen weg.“
pub fn text(z: &Zufluss) -> String {
    let mut saetze: Vec<String> = Vec::new();
    let mut wer: Vec<String> = Vec::new();
    match z.spuren {
        0 => {}
        1 => wer.push("1 Spur".into()),
        n => wer.push(format!("{n} Spuren")),
    }
    match z.busse {
        0 => {}
        1 => wer.push("1 Bus".into()),
        n => wer.push(format!("{n} Busse")),
    }
    if !wer.is_empty() {
        let verben = if z.spuren + z.busse == 1 { ("ist", "geht") } else { ("sind", "gehen") };
        saetze.push(format!("{} {} auf ihn geleitet und {} danach auf den Master.", wer.join(" und "), verben.0, verben.1));
    }
    match z.sends {
        0 => {}
        1 => saetze.push("1 Kanal sendet auf ihn; sein Send fällt weg.".into()),
        n => saetze.push(format!("{n} Kanäle senden auf ihn; ihre Sends fallen weg.")),
    }
    saetze.join(" ")
}

fn speicher_id() -> Id {
    Id::unique("osynth-bus-loeschen-frage")
}

/// Offene Rückfrage: Bus und das Bild, in dem sie zuletzt gezeigt (oder geöffnet) wurde.
fn stand(ctx: &egui::Context) -> Option<(String, u64)> {
    ctx.data(|d| d.get_temp::<(String, u64)>(speicher_id()))
}

/// Bus, für den die Rückfrage gerade offen ist. Eine Rückfrage, die seit mehr als einem Bild
/// nicht mehr gezeigt wurde (der Mixer ist nicht mehr zu sehen), gilt als geschlossen: Sie
/// sperrt keine Kürzel und taucht später nicht wieder auf.
pub fn offen(ctx: &egui::Context) -> Option<String> {
    let (id, bild) = stand(ctx)?;
    (ctx.cumulative_frame_nr().saturating_sub(bild) <= 1).then_some(id)
}

fn oeffnen(ctx: &egui::Context, bus_id: &str) {
    // erst lesen, dann schreiben: der Kontext ist innerhalb von `data_mut` gesperrt
    let bild = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| d.insert_temp(speicher_id(), (bus_id.to_string(), bild)));
}

fn schliessen(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove_temp::<(String, u64)>(speicher_id()));
}

/// Bus löschen wollen: Ist nichts auf ihn geleitet, sofort löschen (`true`); sonst die
/// Rückfrage öffnen (`false`), gelöscht wird erst nach „Löschen“ in [`zeigen`].
pub fn anfragen(ctx: &egui::Context, p: &mut Projekt, auswahl: &mut Auswahl, bus_id: &str) -> bool {
    if p.bus(bus_id).is_none() {
        return false;
    }
    if zufluss(p, bus_id).vorhanden() {
        oeffnen(ctx, bus_id);
        ctx.request_repaint();
        return false;
    }
    mixer::bus_loeschen(p, auswahl, bus_id)
}

/// Entf im Mixer: den ausgewählten Bus löschen wollen (nicht den Master). `true` = die Taste
/// ist verbraucht (gelöscht oder Rückfrage offen).
pub fn entf(ctx: &egui::Context, p: &mut Projekt, auswahl: &mut Auswahl) -> bool {
    if !mixer::ENTF_LOESCHT_BUS || auswahl.spur.is_some() {
        return false;
    }
    match auswahl.bus.clone() {
        Some(id) if id != "master" && p.bus(&id).is_some() => {
            anfragen(ctx, p, auswahl, &id);
            true
        }
        _ => false,
    }
}

/// Die Rückfrage zeigen, solange sie offen ist (jedes Bild aus dem Mixer). Löscht den Bus
/// nach „Löschen“ oder Eingabe; „Abbrechen“ und Esc lassen alles, wie es ist.
pub fn zeigen(ctx: &egui::Context, p: &mut Projekt, auswahl: &mut Auswahl) {
    let Some(id) = offen(ctx) else {
        // veraltet (der Mixer war zwischendurch nicht zu sehen): nicht wieder aufmachen
        return schliessen(ctx);
    };
    oeffnen(ctx, &id);
    let Some(name) = p.bus(&id).map(|b| b.name.clone()) else {
        // der Bus ist inzwischen weg (Rückgängig, Projektwechsel)
        return schliessen(ctx);
    };
    let z = zufluss(p, &id);
    let mut antwort = None;
    egui::Modal::new(Id::unique("bus-loeschen-frage"))
        .frame(malen::menue_rahmen().inner_margin(egui::Margin::same(18)))
        .backdrop_color(egui::Color32::from_black_alpha(110))
        .show(ctx, |ui| {
            ui.set_width(400.0);
            ui.spacing_mut().item_spacing = vec2(8.0, 10.0);
            ui.label(egui::RichText::new(titel(&name)).font(theme::schrift_semibold(15.0)).color(theme::T_HI));
            ui.label(egui::RichText::new(text(&z)).font(theme::schrift(12.5)).color(theme::T_2));
            let zurueck = tasten::text(Taste::Rueckgaengig);
            if !zurueck.is_empty() {
                ui.label(egui::RichText::new(format!("{zurueck} holt ihn zurück.")).font(theme::schrift(12.5)).color(theme::T_3));
            }
            ui.horizontal(|ui| {
                let font = theme::schrift_medium(13.0);
                let breite = |t: &str| malen::textbreite(ui.painter(), t, font.clone()) + 24.0;
                let knoepfe = breite("Abbrechen") + ui.spacing().item_spacing.x + breite("Löschen");
                ui.add_space((ui.available_width() - knoepfe).max(0.0));
                if malen::knopf(ui, "Abbrechen", false).clicked() {
                    antwort = Some(false);
                }
                if malen::knopf(ui, "Löschen", true).clicked() {
                    antwort = Some(true);
                }
            });
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                antwort = Some(false);
            }
            if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                antwort = Some(true);
            }
        });
    if let Some(loeschen) = antwort {
        if loeschen {
            mixer::bus_loeschen(p, auswahl, &id);
        }
        schliessen(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use osynth_modell::{Send, SpurArt};

    fn send(ziel: &str, db: f64, aus: bool) -> Send {
        Send { id: osynth_modell::neue_id("send"), ziel: ziel.to_string(), pegel_db: db, vor_fader: false, aus }
    }

    #[test]
    fn zufluss_zaehlt_ausgaenge_und_sends_mit_pegel() {
        let mut p = Projekt::neu("T", 120.0);
        let drums = p.bus_hinzufuegen("Drums").id.clone();
        let hall = p.bus_hinzufuegen("Hall").id.clone();
        let leer = p.bus_hinzufuegen("Leer").id.clone();
        for name in ["Kick", "Snare", "Hat"] {
            p.spur_hinzufuegen(name, SpurArt::Audio).kanal.ausgang = Ausgang::Bus(drums.clone());
        }
        p.spur_hinzufuegen("Bass", SpurArt::Midi);
        p.busse[1].kanal.ausgang = Ausgang::Bus(drums.clone());
        // Sends auf den Hall: einer mit Pegel, einer auf −∞, einer ausgeschaltet, einer vom Bus
        p.spuren[0].kanal.sends.push(send(&hall, -12.0, false));
        p.spuren[1].kanal.sends.push(send(&hall, crate::widgets::STILLE_DB, false));
        p.spuren[2].kanal.sends.push(send(&hall, -6.0, true));
        p.busse[0].kanal.sends.push(send(&hall, 0.0, false));
        // zwei Sends desselben Kanals zählen als ein Kanal
        p.spuren[3].kanal.sends.push(send(&hall, -20.0, false));
        p.spuren[3].kanal.sends.push(send(&hall, -30.0, false));

        assert_eq!(zufluss(&p, &drums), Zufluss { spuren: 3, busse: 1, sends: 0 });
        assert_eq!(zufluss(&p, &hall), Zufluss { spuren: 0, busse: 0, sends: 3 });
        assert_eq!(zufluss(&p, &leer), Zufluss::default());
        assert!(zufluss(&p, &drums).vorhanden() && zufluss(&p, &hall).vorhanden());
        assert!(!zufluss(&p, &leer).vorhanden());
        assert!(!zufluss(&p, "gibt-es-nicht").vorhanden());
    }

    #[test]
    fn texte() {
        assert_eq!(titel("Drums"), "Bus „Drums“ löschen?");
        let t = |spuren, busse, sends| text(&Zufluss { spuren, busse, sends });
        assert_eq!(t(3, 0, 0), "3 Spuren sind auf ihn geleitet und gehen danach auf den Master.");
        assert_eq!(t(1, 0, 0), "1 Spur ist auf ihn geleitet und geht danach auf den Master.");
        assert_eq!(t(0, 1, 0), "1 Bus ist auf ihn geleitet und geht danach auf den Master.");
        assert_eq!(t(1, 1, 0), "1 Spur und 1 Bus sind auf ihn geleitet und gehen danach auf den Master.");
        assert_eq!(t(4, 2, 0), "4 Spuren und 2 Busse sind auf ihn geleitet und gehen danach auf den Master.");
        assert_eq!(t(0, 0, 1), "1 Kanal sendet auf ihn; sein Send fällt weg.");
        assert_eq!(t(0, 0, 5), "5 Kanäle senden auf ihn; ihre Sends fallen weg.");
        assert_eq!(t(2, 0, 1), "2 Spuren sind auf ihn geleitet und gehen danach auf den Master. 1 Kanal sendet auf ihn; sein Send fällt weg.");
    }
}
