//! Spuren als Ganzes (Arbeitsfluss, Paket S): duplizieren (OSY-9), umsortieren (OSY-8),
//! Plugins aus der Leiste ablegen und dabei Spuren anlegen (OSY-2).
//!
//! Reine Funktionen auf dem Projekt, damit Arrangement, Mixer und App dieselben Regeln
//! benutzen und Tests ohne Oberfläche auskommen.
use crate::aktion::Ziehgut;
use crate::tasten::Taste;
use crate::theme;
use crate::zustand::Auswahl;
use eframe::egui::{self, Painter, Rect};
use osynth_modell::{AutomationsZiel, Projekt, Spur, SpurArt, neue_id};
use osynth_plugin_host::PluginInfo;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

// ---------------------------------------------------------------------------------------
// O(T) Ordner- & Sichtbarkeits-Übersicht (OSY-31, OSY-225)
// ---------------------------------------------------------------------------------------

/// Vorberechnete O(T)-Sichtbarkeits- und Ordner-Beziehungen aller Spuren eines Projekts.
/// Ersetzt wiederholte O(T²)-Aufrufe von `spur_im_arrangement_sichtbar`, `spur_sichtbar`,
/// `ordner_kinder` und `ordner_eltern` pro Bild in Arrangement, Mixer und Automation.
pub struct SpurUebersicht {
    pub eltern: Vec<Option<usize>>,
    pub kinder_anzahl: Vec<usize>,
    pub kinder_indizes: Vec<Vec<usize>>,
    pub sichtbar_mixer: Vec<bool>,
    pub sichtbar_arr: Vec<bool>,
}

impl SpurUebersicht {
    pub fn bauen(p: &Projekt) -> Self {
        let n = p.spuren.len();
        let mut id_zu_idx: HashMap<&str, usize> = HashMap::with_capacity(n);
        for (i, s) in p.spuren.iter().enumerate() {
            id_zu_idx.entry(s.id.as_str()).or_insert(i);
        }
        let mut eltern: Vec<Option<usize>> = vec![None; n];
        let mut kinder_anzahl: Vec<usize> = vec![0; n];
        let mut kinder_indizes: Vec<Vec<usize>> = vec![Vec::new(); n];
        for (i, s) in p.spuren.iter().enumerate() {
            if let Some(eid) = s.eltern_id.as_deref()
                && let Some(&pi) = id_zu_idx.get(eid)
            {
                kinder_anzahl[pi] += 1;
                kinder_indizes[pi].push(i);
                if eid != s.id && p.spuren[pi].ist_ordner() {
                    eltern[i] = Some(pi);
                }
            }
        }
        let mut vis_m_state = vec![0u8; n];
        fn calc_mixer(i: usize, p: &Projekt, eltern: &[Option<usize>], state: &mut [u8]) -> bool {
            match state[i] {
                2 => return false,
                3 | 1 => return true,
                _ => {}
            }
            state[i] = 1;
            let res = match eltern[i] {
                None => true,
                Some(pi) => {
                    if p.spuren[pi].ordner.as_ref().is_some_and(|o| o.eingeklappt) {
                        false
                    } else {
                        calc_mixer(pi, p, eltern, state)
                    }
                }
            };
            state[i] = if res { 3 } else { 2 };
            res
        }
        let mut sichtbar_mixer = Vec::with_capacity(n);
        for i in 0..n {
            sichtbar_mixer.push(calc_mixer(i, p, &eltern, &mut vis_m_state));
        }

        let sichtbar_arr = if !p.versteckte_spuren_ausblenden {
            sichtbar_mixer.clone()
        } else {
            let mut vis_a_state = vec![0u8; n];
            fn calc_arr(i: usize, p: &Projekt, eltern: &[Option<usize>], vis_m: &[bool], state: &mut [u8]) -> bool {
                match state[i] {
                    2 => return false,
                    3 | 1 => return true,
                    _ => {}
                }
                if !vis_m[i] || p.spuren[i].versteckt {
                    state[i] = 2;
                    return false;
                }
                state[i] = 1;
                let res = match eltern[i] {
                    None => true,
                    Some(pi) => calc_arr(pi, p, eltern, vis_m, state),
                };
                state[i] = if res { 3 } else { 2 };
                res
            }
            let mut out = Vec::with_capacity(n);
            for i in 0..n {
                out.push(calc_arr(i, p, &eltern, &sichtbar_mixer, &mut vis_a_state));
            }
            out
        };

        SpurUebersicht { eltern, kinder_anzahl, kinder_indizes, sichtbar_mixer, sichtbar_arr }
    }
}

// ---------------------------------------------------------------------------------------
// Duplizieren (OSY-9)
// ---------------------------------------------------------------------------------------

/// Name der Kopie: „Bass“ → „Bass (Kopie)“, gibt es den schon: „Bass (Kopie 2)“ …
/// Aus einer Kopie wird keine Kopie der Kopie („Bass (Kopie)“ → „Bass (Kopie 2)“).
/// Die Regel selbst steht im Modell (`osynth_modell::namen::kopie_name`), Muster benutzen sie auch.
pub fn kopie_name(p: &Projekt, name: &str) -> String {
    osynth_modell::namen::kopie_name(name, |n| p.spuren.iter().any(|s| s.name == n))
}

/// Kopie einer Spur mit neuen IDs für Spur, Plugins und Sends (Logic „Neue Spur mit gleichen
/// Einstellungen“). Die Plugins behalten ihren Zustand (`zustand` verweist auf denselben
/// Inhalt im Projektspeicher, die Engine lädt ihn für die neue Instanz), ihre Parameter und
/// Makros. Mit `mit_clips` kommen auch die Clips mit (neue IDs, Namen bleiben wie bei Kopien
/// üblich). Aufnahmebereitschaft (R) wird nicht übernommen: sonst nähme die Kopie beim
/// nächsten Mal doppelt auf.
pub fn spur_kopie(p: &Projekt, quelle: &Spur, mit_clips: bool) -> Spur {
    let mut s = quelle.clone();
    s.id = neue_id("spur");
    s.name = kopie_name(p, &quelle.name);
    s.aufnahme = false;
    // alte → neue IDs merken: Die Automation der Kopie zeigt sonst auf Plugins und Sends der Quelle
    let mut umbenannt: Vec<(String, String)> = Vec::new();
    for g in &mut s.kanal.geraete {
        let neu = neue_id("plugin");
        umbenannt.push((std::mem::replace(&mut g.id, neu.clone()), neu));
    }
    for send in &mut s.kanal.sends {
        let neu = neue_id("send");
        umbenannt.push((std::mem::replace(&mut send.id, neu.clone()), neu));
    }
    for k in &mut s.kanal.automation.kurven {
        let id = match &mut k.ziel {
            AutomationsZiel::Parameter { plugin, .. } => plugin,
            AutomationsZiel::Send { send } => send,
            AutomationsZiel::Lautstaerke | AutomationsZiel::Pan | AutomationsZiel::Stumm => continue,
        };
        if let Some((_, neu)) = umbenannt.iter().find(|(alt, _)| alt == id) {
            *id = neu.clone();
        }
    }
    if mit_clips {
        for c in &mut s.clips {
            c.id = neue_id("clip");
        }
    } else {
        s.clips.clear();
    }
    s
}

/// Spur `id` duplizieren; die Kopie liegt direkt darunter und wird ausgewählt. Liefert den
/// Index der Kopie.
pub fn spur_duplizieren(p: &mut Projekt, auswahl: &mut Auswahl, id: &str, mit_clips: bool) -> Option<usize> {
    let i = p.spuren.iter().position(|s| s.id == id)?;
    let kopie = spur_kopie(p, &p.spuren[i], mit_clips);
    auswahl.spur = Some(kopie.id.clone());
    auswahl.clips.clear();
    p.spuren.insert(i + 1, kopie);
    Some(i + 1)
}

/// Ein Duplizieren wartet auf die aktuellen Zustände der laufenden Plugins der Spur
/// (wie beim Sichern: `Befehl::PluginZustaendeHolen`, höchstens 2 s).
#[derive(Clone, Debug)]
pub struct DuplizierenWartet {
    pub spur: String,
    pub mit_clips: bool,
    /// Plugin-IDs, deren Zustand noch fehlt
    pub offen: Vec<String>,
    pub seit: Instant,
}

impl DuplizierenWartet {
    pub const FRIST: Duration = Duration::from_secs(2);

    /// Zustand eines Plugins ist da.
    pub fn zustand_da(&mut self, plugin_id: &str) {
        self.offen.retain(|x| x != plugin_id);
    }

    pub fn fertig(&self) -> bool {
        self.offen.is_empty() || self.seit.elapsed() > Self::FRIST
    }
}

// ---------------------------------------------------------------------------------------
// Löschen (OSY-53)
// ---------------------------------------------------------------------------------------

/// Spur `id` löschen. Sidechain-Quellen, die auf sie zeigen, fallen weg (Sends zeigen nur auf
/// Busse). Danach ist die Nachbarspur ausgewählt (Logic: die darunter, bei der letzten die
/// darüber), Clips der Spur sind nicht mehr gewählt. Die Engine beendet die Plugin-Prozesse
/// der Spur beim nächsten Abgleich, weil ihre Plugins nicht mehr im Projekt stehen; Strg+Z
/// bringt Spur, Plugins (mit dem Zustand im Projekt) und Sidechain-Quellen zurück, weil der
/// Verlauf ganze Projektstände festhält. Liefert die gelöschte Spur.
pub fn spur_loeschen(p: &mut Projekt, auswahl: &mut Auswahl, id: &str) -> Option<Spur> {
    let i = p.spuren.iter().position(|s| s.id == id)?;
    let s = p.spuren.remove(i);
    let mut weg: Vec<&str> = vec![id];
    if let Some(kit) = &s.drumkit {
        weg.extend(kit.klaenge.iter().map(|k| k.id.as_str()));
    }
    weg.extend(s.neben_ausgaenge.iter().map(|a| a.id.as_str()));
    let reinigen = |k: &mut osynth_modell::Kanal| {
        for g in k.geraete.iter_mut() {
            g.sidechain.retain(|q| !weg.contains(&q.kanal.as_str()));
        }
    };
    for sp in &mut p.spuren {
        // OSY-31: wird eine Ordner-Spur gelöscht, werden ihre Kinder wieder eigenständig
        if sp.eltern_id.as_deref() == Some(id) {
            sp.eltern_id = None;
        }
        reinigen(&mut sp.kanal);
        if let Some(kit) = &mut sp.drumkit {
            for kl in &mut kit.klaenge {
                reinigen(&mut kl.kanal);
            }
        }
        for na in &mut sp.neben_ausgaenge {
            reinigen(&mut na.kanal);
        }
    }
    for b in &mut p.busse {
        reinigen(&mut b.kanal);
    }
    reinigen(&mut p.master);
    auswahl.spuren.retain(|x| x != id);
    if auswahl.spur.as_deref() == Some(id) {
        auswahl.spur = p.spuren.get(i.min(p.spuren.len().saturating_sub(1))).map(|s| s.id.clone());
    }
    if auswahl.kit_zeile.as_ref().is_some_and(|(sp, _)| sp == id) {
        auswahl.kit_zeile = None;
    }
    if auswahl.neben_ausgang.as_ref().is_some_and(|(sp, _)| sp == id) {
        auswahl.neben_ausgang = None;
    }
    auswahl.clips.retain(|c| !s.clips.iter().any(|x| &x.id == c));
    Some(s)
}

/// Ein Löschen wartet auf die aktuellen Zustände der laufenden Plugins der Spur (wie beim
/// Duplizieren, höchstens 2 s), damit Strg+Z sie mit dem Zustand von eben zurückbringt.
#[derive(Clone, Debug)]
pub struct LoeschenWartet {
    pub spur: String,
    /// Plugin-IDs, deren Zustand noch fehlt
    pub offen: Vec<String>,
    pub seit: Instant,
}

impl LoeschenWartet {
    pub fn zustand_da(&mut self, plugin_id: &str) {
        self.offen.retain(|x| x != plugin_id);
    }

    pub fn fertig(&self) -> bool {
        self.offen.is_empty() || self.seit.elapsed() > DuplizierenWartet::FRIST
    }
}

// ---------------------------------------------------------------------------------------
// Umsortieren (OSY-8)
// ---------------------------------------------------------------------------------------

/// Spur `von` vor die Lücke `vor` (0 … Anzahl) setzen. Liefert true, wenn sich etwas
/// geändert hat.
pub fn spur_verschieben(p: &mut Projekt, von: usize, vor: usize) -> bool {
    let n = p.spuren.len();
    if von >= n || vor > n || vor == von || vor == von + 1 {
        return false;
    }
    let s = p.spuren.remove(von);
    let ziel = if vor > von { vor - 1 } else { vor };
    p.spuren.insert(ziel, s);
    true
}

// ---------------------------------------------------------------------------------------
// Plugins ablegen (OSY-2)
// ---------------------------------------------------------------------------------------

/// Was gerade aus der Leiste gezogen wird. Nimmt auch eine nackte `PluginInfo` an (so legen
/// Mixer und Geräte-Kette ihre Nutzlast fest).
pub fn gezogen(ctx: &egui::Context) -> Option<Ziehgut> {
    if let Some(g) = egui::DragAndDrop::payload::<Ziehgut>(ctx) {
        return Some((*g).clone());
    }
    egui::DragAndDrop::payload::<PluginInfo>(ctx).map(|i| Ziehgut::Plugin((*i).clone()))
}

/// Gezogenes Plugin, egal ob als `Ziehgut::Plugin` (Leiste) oder als `PluginInfo`.
pub fn gezogenes_plugin(ctx: &egui::Context) -> Option<PluginInfo> {
    match gezogen(ctx)? {
        Ziehgut::Plugin(i) => Some(i),
        Ziehgut::Sample(_) | Ziehgut::Datei(_) | Ziehgut::Muster(_) | Ziehgut::Stil(_) => None,
    }
}

/// Wird das Gezogene in diesem Bild losgelassen?
pub fn losgelassen(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.pointer.any_released())
}

/// Für Ablagestellen mit eigenem `Response` (Insert im Mixer, Geräte-Kette): Plugin über dem
/// Element? Ersetzt `resp.dnd_hover_payload::<PluginInfo>()`, das ein Plugin aus der Leiste
/// (`Ziehgut::Plugin`) nicht erkennt.
pub fn plugin_hover(resp: &egui::Response) -> Option<Arc<PluginInfo>> {
    if !resp.contains_pointer() {
        return None;
    }
    gezogenes_plugin(&resp.ctx).map(Arc::new)
}

/// Plugin wird auf dem Element losgelassen: nimmt die Nutzlast. Ersetzt
/// `resp.dnd_release_payload::<PluginInfo>()` (das die Nutzlast einer anderen Art verwirft).
pub fn plugin_release(resp: &egui::Response) -> Option<Arc<PluginInfo>> {
    if !resp.contains_pointer() || !losgelassen(&resp.ctx) {
        return None;
    }
    let info = gezogenes_plugin(&resp.ctx)?;
    egui::DragAndDrop::clear_payload(&resp.ctx);
    Some(Arc::new(info))
}

/// Art der Spur, die ein Plugin braucht: Instrument → MIDI, Effekt → Audio.
pub fn spur_art_fuer(info: &PluginInfo) -> SpurArt {
    if info.instrument { SpurArt::Midi } else { SpurArt::Audio }
}

/// Text der Ablagefläche unter den Spuren: „Neue MIDI-Spur mit Serum 2“.
pub fn neue_spur_text(info: &PluginInfo) -> String {
    match spur_art_fuer(info) {
        SpurArt::Midi => format!("Neue MIDI-Spur mit {}", info.name),
        SpurArt::Audio => format!("Neue Audiospur mit {}", info.name),
    }
}

/// Name einer neuen Spur wie beim „+“ über den Spurköpfen: „MIDI 3“, „Audio 2“.
pub fn neuer_spurname(p: &Projekt, art: SpurArt) -> String {
    let n = p.spuren.iter().filter(|s| s.art == art).count() + 1;
    match art {
        SpurArt::Audio => format!("Audio {n}"),
        SpurArt::Midi => format!("MIDI {n}"),
    }
}

/// af-11 (OSY-2, Steven 1.12.): Eine Spur, die beim Ablegen eines Plugins im leeren Bereich
/// entsteht, heißt nach dem Gerät („Serum 2“, wie Ableton). `false` = wie beim „+“ („MIDI 2“).
pub const ABLAGE_SPUR_HEISST_NACH_GERAET: bool = true;

/// Freier Spurname: `basis`, gibt es den schon: „basis 2“, „basis 3“ … (wie „Drums“,
/// „Drums 2“ beim Step-Sequencer und die Muster des Drummers).
pub fn freier_spurname(p: &Projekt, basis: &str) -> String {
    let frei = |n: &str| !p.spuren.iter().any(|s| s.name == n);
    if frei(basis) {
        return basis.to_string();
    }
    (2..).map(|k| format!("{basis} {k}")).find(|n| frei(n)).expect("unendlich viele Namen")
}

/// Name der Spur, die beim Ablegen von `info` im leeren Bereich entsteht (Arrangement unter
/// den Spuren, Mixer neben den Kanälen): der Name des Geräts, bei Gleichstand hochgezählt.
/// Gilt für fremde Plugins und eigene Geräte.
pub fn spurname_fuer_plugin(p: &Projekt, info: &PluginInfo) -> String {
    let basis = info.name.trim();
    if !ABLAGE_SPUR_HEISST_NACH_GERAET || basis.is_empty() {
        return neuer_spurname(p, spur_art_fuer(info));
    }
    freier_spurname(p, basis)
}

/// Neue Spur am Ende mit dem Plugin darauf (Instrument → MIDI-Spur, Effekt → Audiospur).
/// Liefert den Index der Spur.
pub fn spur_mit_plugin(p: &mut Projekt, info: &PluginInfo) -> usize {
    let art = spur_art_fuer(info);
    let name = spurname_fuer_plugin(p, info);
    let s = p.spur_hinzufuegen(&name, art);
    let g = s.kanal.plugin_hinzufuegen(info.format, &info.pfad, &info.plugin_id, &info.name);
    g.instrument = info.instrument;
    g.hersteller = info.hersteller.clone();
    crate::eigen::einrichten(g);
    p.spuren.len() - 1
}

/// Ablagefläche „Neue … Spur mit …“: flach wie F, Bernstein-Linie oben (dort erscheint die
/// Spur), Fläche leicht getönt, Text mittig.
pub fn ablageflaeche(pa: &Painter, r: Rect, text: &str) {
    let ppp = pa.pixels_per_point();
    let r = crate::malen::px_rect(r, ppp);
    pa.rect_filled(r, 0.0, ablage_toenung());
    einfuegelinie(pa, r.min.x, r.max.x, r.min.y);
    ablage_text(pa, r, text);
}

/// Getönte Fläche der Ablage (Signal-Orange, sehr zurückhaltend)
pub use theme::ablage_toenung;

fn ablage_text(pa: &Painter, r: Rect, text: &str) {
    if r.height() > 14.0 {
        pa.with_clip_rect(r.intersect(pa.clip_rect())).text(r.center(), egui::Align2::CENTER_CENTER, text, theme::schrift_medium(theme::FS_TEXT), theme::amber());
    }
}

/// Waagerechte Einfügelinie (2 px stark auf beiden Skalierungen, aufs Pixelraster gelegt).
pub fn einfuegelinie(pa: &Painter, x0: f32, x1: f32, y: f32) {
    let ppp = pa.pixels_per_point();
    let px = 2.0f32.max((2.0 * ppp).round()) / ppp;
    let oben = (y * ppp).round() / ppp - px / 2.0;
    let oben = (oben * ppp).round() / ppp;
    pa.rect_filled(Rect::from_x_y_ranges(x0..=x1, oben..=oben + px), 0.0, theme::amber());
}

/// Senkrechte Einfügelinie (Mixer: wo der neue Kanal erscheint).
pub fn einfuegelinie_senkrecht(pa: &Painter, x: f32, y0: f32, y1: f32) {
    let ppp = pa.pixels_per_point();
    let px = 2.0f32.max((2.0 * ppp).round()) / ppp;
    let links = ((x - px / 2.0) * ppp).round() / ppp;
    pa.rect_filled(Rect::from_x_y_ranges(links..=links + px, y0..=y1), 0.0, theme::amber());
}

/// Mixer (OSY-2): Plugin im leeren Bereich neben den Kanälen ablegen legt eine Spur an.
/// `leer` = Fläche, die als Ablage dient; `linie_x` = wo der neue Kanal erscheint (hinter der
/// letzten Spur). Liefert true, wenn eine Spur angelegt wurde.
pub fn mixer_ablage(ui: &egui::Ui, leer: Rect, linie_x: f32, spuren: Rect, p: &mut Projekt, auswahl: &mut Auswahl) -> bool {
    let ctx = ui.ctx();
    let Some(info) = gezogenes_plugin(ctx) else { return false };
    let Some(m) = ctx.pointer_latest_pos() else { return false };
    if !leer.contains(m) || !ui.clip_rect().contains(m) {
        return false;
    }
    let pa = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("osynth-mixer-ablage")));
    // deckend über den Feldern daneben (Lautheit, Ausgangsschutz), Rahmen statt Linie oben:
    // wo der Kanal erscheint, zeigt die senkrechte Linie
    let r = crate::malen::px_rect(leer.shrink(6.0), pa.pixels_per_point());
    pa.rect_filled(leer, 0.0, theme::panel());
    pa.rect_filled(r, 0.0, ablage_toenung());
    pa.rect_stroke(r, 0.0, theme::strich_stark(pa.pixels_per_point(), theme::amber()), egui::StrokeKind::Inside);
    ablage_text(&pa, r, &neue_spur_text(&info));
    einfuegelinie_senkrecht(&pa, linie_x, spuren.min.y, spuren.max.y);
    if losgelassen(ctx) {
        egui::DragAndDrop::clear_payload(ctx);
        let i = spur_mit_plugin(p, &info);
        let sid = p.spuren[i].id.clone();
        auswahl.spur = Some(sid.clone());
        auswahl.bus = None;
        if info.format == osynth_modell::PluginFormat::Eigen
            && let Some(pl) = p.spuren[i].kanal.geraete.last()
        {
            crate::geraete::eigen_zeigen_anfordern(ctx, crate::mixer::KanalId::Spur(sid), pl.id.clone());
        }
        return true;
    }
    false
}

/// Kopieren/Ausschneiden im Arrangement: Text in die System-Zwischenablage legen, damit
/// Strg+V danach sicher als Einfügen ankommt (egui-winit meldet Strg+V nur bei Text in der
/// Zwischenablage).
pub fn zwischenablage_melden(ctx: &egui::Context, t: Taste, auswahl: &Auswahl) {
    let n = auswahl.clips.len();
    if matches!(t, Taste::Kopieren | Taste::Ausschneiden) && n > 0 {
        ctx.copy_text(if n == 1 { "OSYNTH: 1 Clip".into() } else { format!("OSYNTH: {n} Clips") });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use osynth_modell::{ClipInhalt, MidiClip, PluginFormat, Punkt, Send};

    fn info(instrument: bool) -> PluginInfo {
        PluginInfo {
            format: PluginFormat::Clap,
            pfad: "/x/serum.clap".into(),
            plugin_id: "com.x.serum".into(),
            name: if instrument { "Serum 2".into() } else { "Pro-Q 4".into() },
            hersteller: "Xfer".into(),
            instrument,
            yabridge: false,
        }
    }

    #[test]
    fn kopie_namen() {
        let mut p = Projekt::neu("t", 120.0);
        p.spur_hinzufuegen("Bass", SpurArt::Midi);
        assert_eq!(kopie_name(&p, "Bass"), "Bass (Kopie)");
        p.spur_hinzufuegen("Bass (Kopie)", SpurArt::Midi);
        assert_eq!(kopie_name(&p, "Bass"), "Bass (Kopie 2)");
        assert_eq!(kopie_name(&p, "Bass (Kopie)"), "Bass (Kopie 2)");
    }

    #[test]
    fn loeschen_mit_sidechain_und_nachbar() {
        use osynth_modell::{Abgriff, SidechainQuelle};
        let mut p = Projekt::neu("t", 120.0);
        let kick = p.spur_hinzufuegen("Kick", SpurArt::Audio).id.clone();
        let bass = p.spur_hinzufuegen("Bass", SpurArt::Midi).id.clone();
        let pad = p.spur_hinzufuegen("Pad", SpurArt::Midi).id.clone();
        let clip = p.spuren[0].clip_hinzufuegen("Kick", 0.0, 4.0, ClipInhalt::Midi(MidiClip::default())).id.clone();
        let andere = p.spuren[1].clip_hinzufuegen("Bass", 0.0, 4.0, ClipInhalt::Midi(MidiClip::default())).id.clone();
        // Kick ist Sidechain-Quelle eines Kompressors auf dem Bass und eines auf einem Bus
        let g = p.spuren[1].kanal.plugin_hinzufuegen(PluginFormat::Vst3, "/c", "comp", "Pro-C 3");
        g.sidechain.push(SidechainQuelle { kanal: kick.clone(), abgriff: Abgriff::NachFader });
        g.sidechain.push(SidechainQuelle { kanal: pad.clone(), abgriff: Abgriff::VorFader });
        let bus = p.bus_hinzufuegen("Bus 1");
        bus.kanal.plugin_hinzufuegen(PluginFormat::Vst3, "/c", "comp", "Pro-C 3").sidechain.push(SidechainQuelle { kanal: kick.clone(), abgriff: Abgriff::VorFader });
        let vorher = p.clone();
        let mut a = Auswahl { spur: Some(kick.clone()), clips: vec![clip.clone(), andere.clone()], ..Default::default() };

        let weg = spur_loeschen(&mut p, &mut a, &kick).unwrap();
        assert_eq!(weg, vorher.spuren[0]);
        assert_eq!(p.spuren.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Bass", "Pad"]);
        // Sidechain-Quellen auf die Spur fallen weg, andere bleiben
        let sc = &p.spuren[0].kanal.geraete[0].sidechain;
        assert_eq!(sc.len(), 1);
        assert_eq!(sc[0].kanal, pad);
        assert!(p.busse[0].kanal.geraete[0].sidechain.is_empty());
        // Nachbar darunter ausgewählt, Clips der gelöschten Spur nicht mehr gewählt
        assert_eq!(a.spur.as_deref(), Some(bass.as_str()));
        assert_eq!(a.clips, [andere]);

        // letzte Spur: der Nachbar darüber
        a.spur = Some(pad.clone());
        spur_loeschen(&mut p, &mut a, &pad).unwrap();
        assert_eq!(a.spur.as_deref(), Some(bass.as_str()));
        // eine nicht ausgewählte Spur löschen lässt die Auswahl stehen
        let neu = p.spur_hinzufuegen("Neu", SpurArt::Audio).id.clone();
        spur_loeschen(&mut p, &mut a, &neu).unwrap();
        assert_eq!(a.spur.as_deref(), Some(bass.as_str()));
        // die einzige Spur: danach ist keine ausgewählt
        spur_loeschen(&mut p, &mut a, &bass).unwrap();
        assert!(p.spuren.is_empty());
        assert_eq!(a.spur, None);
        assert!(spur_loeschen(&mut p, &mut a, &bass).is_none());
    }

    #[test]
    fn duplizieren_mit_neuen_ids() {
        let mut p = Projekt::neu("t", 120.0);
        p.spur_hinzufuegen("Kick", SpurArt::Audio);
        let s = p.spur_hinzufuegen("Bass", SpurArt::Midi);
        s.farbe = 3;
        s.aufnahme = true;
        s.kanal.lautstaerke_db = -4.8;
        s.kanal.ausgang = osynth_modell::Ausgang::Bus("bus-1".into());
        s.kanal.sends.push(Send { id: "send-1".into(), ziel: "bus-2".into(), pegel_db: -12.0, vor_fader: false, aus: false });
        let g = s.kanal.plugin_hinzufuegen(PluginFormat::Vst3, "/s", "serum", "Serum 2");
        g.instrument = true;
        g.zustand = Some(osynth_modell::Inhalt::von_bytes(b"preset"));
        let plugin_id = g.id.clone();
        s.kanal.automation.kurve_oder_neu(&AutomationsZiel::Lautstaerke).punkte = vec![Punkt::neu(0.0, 0.5)];
        s.kanal.automation.kurve_oder_neu(&AutomationsZiel::Parameter { plugin: plugin_id, param: 7 }).punkte = vec![Punkt::neu(0.0, 0.2), Punkt::neu(4.0, 0.9)];
        s.kanal.automation.kurve_oder_neu(&AutomationsZiel::Send { send: "send-1".into() }).punkte = vec![Punkt::neu(1.0, 0.3)];
        s.clip_hinzufuegen("Bass A", 0.0, 4.0, ClipInhalt::Midi(MidiClip::default()));
        let alt = p.spuren[1].clone();
        let mut a = Auswahl::default();

        let i = spur_duplizieren(&mut p, &mut a, &alt.id, false).unwrap();
        assert_eq!(i, 2);
        let k = &p.spuren[2];
        assert_eq!(k.name, "Bass (Kopie)");
        assert_ne!(k.id, alt.id);
        assert_eq!(a.spur.as_deref(), Some(k.id.as_str()));
        assert_eq!((k.farbe, k.kanal.lautstaerke_db, &k.kanal.ausgang), (3, -4.8, &alt.kanal.ausgang));
        assert!(!k.aufnahme);
        assert!(k.clips.is_empty());
        assert_ne!(k.kanal.geraete[0].id, alt.kanal.geraete[0].id);
        assert_eq!(k.kanal.geraete[0].zustand, alt.kanal.geraete[0].zustand);
        assert_ne!(k.kanal.sends[0].id, "send-1");
        assert_eq!(k.kanal.sends[0].ziel, "bus-2");
        // Automation der Kopie steuert Plugin und Send der Kopie, nicht die der Quelle
        let ziele: Vec<&AutomationsZiel> = k.kanal.automation.kurven.iter().map(|c| &c.ziel).collect();
        assert_eq!(
            ziele,
            [
                &AutomationsZiel::Lautstaerke,
                &AutomationsZiel::Parameter { plugin: k.kanal.geraete[0].id.clone(), param: 7 },
                &AutomationsZiel::Send { send: k.kanal.sends[0].id.clone() },
            ]
        );
        assert_eq!(k.kanal.automation.kurven[1].punkte, alt.kanal.automation.kurven[1].punkte);
        assert_eq!(p.spuren[1], alt, "Original unverändert");

        // mit Clips: neue Clip-IDs, gleiche Namen; landet direkt unter der Quelle
        let i = spur_duplizieren(&mut p, &mut a, &alt.id, true).unwrap();
        assert_eq!(i, 2);
        assert_eq!(p.spuren[2].name, "Bass (Kopie 2)");
        assert_eq!(p.spuren[2].clips.len(), 1);
        assert_ne!(p.spuren[2].clips[0].id, alt.clips[0].id);
        assert_eq!(p.spuren[2].clips[0].name, "Bass A");
    }

    #[test]
    fn verschieben() {
        let mut p = Projekt::neu("t", 120.0);
        for n in ["A", "B", "C", "D"] {
            p.spur_hinzufuegen(n, SpurArt::Audio);
        }
        let namen = |p: &Projekt| p.spuren.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join("");
        assert!(!spur_verschieben(&mut p, 1, 1));
        assert!(!spur_verschieben(&mut p, 1, 2));
        assert!(spur_verschieben(&mut p, 0, 4));
        assert_eq!(namen(&p), "BCDA");
        assert!(spur_verschieben(&mut p, 3, 0));
        assert_eq!(namen(&p), "ABCD");
        assert!(spur_verschieben(&mut p, 1, 3));
        assert_eq!(namen(&p), "ACBD");
    }

    #[test]
    fn neue_spur_fuer_plugin() {
        let mut p = Projekt::neu("t", 120.0);
        p.spur_hinzufuegen("MIDI 1", SpurArt::Midi);
        assert_eq!(neue_spur_text(&info(true)), "Neue MIDI-Spur mit Serum 2");
        assert_eq!(neue_spur_text(&info(false)), "Neue Audiospur mit Pro-Q 4");
        // af-11: die Spur heißt nach dem Gerät, bei Gleichstand hochgezählt
        let i = spur_mit_plugin(&mut p, &info(true));
        assert_eq!((i, p.spuren[i].art, p.spuren[i].name.as_str()), (1, SpurArt::Midi, "Serum 2"));
        assert!(p.spuren[i].kanal.geraete[0].instrument);
        let i = spur_mit_plugin(&mut p, &info(false));
        assert_eq!((p.spuren[i].art, p.spuren[i].name.as_str()), (SpurArt::Audio, "Pro-Q 4"));
        assert_eq!(p.spuren[i].kanal.geraete[0].name, "Pro-Q 4");
        let i = spur_mit_plugin(&mut p, &info(true));
        assert_eq!(p.spuren[i].name, "Serum 2 2");
        let i = spur_mit_plugin(&mut p, &info(true));
        assert_eq!(p.spuren[i].name, "Serum 2 3");
        // ein Gerät ohne Namen: wie beim „+“
        let ohne = PluginInfo { name: "  ".into(), ..info(false) };
        assert_eq!(spurname_fuer_plugin(&p, &ohne), "Audio 2");
        assert_eq!(neuer_spurname(&p, SpurArt::Midi), "MIDI 5");
    }

    #[test]
    fn spur_uebersicht_stimmt_mit_modell_ueberein() {
        use osynth_modell::{OrdnerArt, OrdnerInfo};
        let mut p = Projekt::neu("ordner", 120.0);
        let f1 = p.spur_hinzufuegen("Top", SpurArt::Audio).id.clone();
        p.spur_mut(&f1).unwrap().ordner = Some(OrdnerInfo { art: OrdnerArt::SummenStapel, eingeklappt: false });
        let f2 = p.spur_hinzufuegen("Sub", SpurArt::Audio).id.clone();
        {
            let s = p.spur_mut(&f2).unwrap();
            s.eltern_id = Some(f1.clone());
            s.ordner = Some(OrdnerInfo { art: OrdnerArt::OrdnerStapel, eingeklappt: true });
        }
        let k1 = p.spur_hinzufuegen("Kind eingeklappt", SpurArt::Audio).id.clone();
        p.spur_mut(&k1).unwrap().eltern_id = Some(f2.clone());
        let k2 = p.spur_hinzufuegen("Kind versteckt", SpurArt::Midi).id.clone();
        {
            let s = p.spur_mut(&k2).unwrap();
            s.eltern_id = Some(f1.clone());
            s.versteckt = true;
        }
        let f3 = p.spur_hinzufuegen("Versteckter Ordner", SpurArt::Audio).id.clone();
        {
            let s = p.spur_mut(&f3).unwrap();
            s.ordner = Some(OrdnerInfo { art: OrdnerArt::SummenStapel, eingeklappt: false });
            s.versteckt = true;
        }
        let k3 = p.spur_hinzufuegen("Kind in verstecktem Ordner", SpurArt::Audio).id.clone();
        p.spur_mut(&k3).unwrap().eltern_id = Some(f3.clone());

        for hide in [false, true] {
            p.versteckte_spuren_ausblenden = hide;
            let ub = SpurUebersicht::bauen(&p);
            for (i, s) in p.spuren.iter().enumerate() {
                assert_eq!(ub.sichtbar_mixer[i], p.spur_sichtbar(&s.id), "mixer {i} hide={hide}");
                assert_eq!(ub.sichtbar_arr[i], p.spur_im_arrangement_sichtbar(&s.id), "arr {i} hide={hide}");
                assert_eq!(ub.kinder_anzahl[i], p.ordner_kinder(&s.id).len(), "kinder {i}");
                assert_eq!(ub.eltern[i].map(|ei| p.spuren[ei].id.as_str()), p.ordner_eltern(s).map(|e| e.id.as_str()), "eltern {i}");
            }
        }
    }
}
