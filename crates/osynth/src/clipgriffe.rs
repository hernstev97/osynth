//! Griffe direkt am Clip im Arrangement (Paket K: OSY-10 Blenden und Clip-Pegel, OSY-11 Loop).
//!
//! Version F zeigt diese Griffe nicht. Gebaut ist die Logic-nahe Lösung, alles an dieser
//! einen Stelle, damit Steven Lage und Verhalten leicht ändern kann:
//!
//! * **Blenden** (nur Audio): runde Griffe an den oberen Ecken des Clipkörpers, sichtbar beim
//!   Überfahren (Logic 11). Ziehen nach innen erzeugt die Blende, Doppelklick entfernt sie.
//!   Gezeichnet als flache Linie (der wirkliche, lineare Verlauf) mit abgedunkelter Fläche.
//! * **Clip-Pegel** (nur Audio): flacher Griff oben in der Mitte (wie der Lautstärkegriff in
//!   Cubase/Studio One; Logic hat dafür nur den Inspector). Senkrecht ziehen, Umschalt fein,
//!   Doppelklick 0 dB. Mehrfachauswahl ändert alle gewählten Clips relativ.
//! * **Loop**: obere Hälfte der rechten Kante (Logic: Loop-Zeiger). Ziehen erzeugt
//!   Wiederholungen; die untere Hälfte bleibt die Längenänderung.
//! * **Durchgang** (nur mit Loop): untere Hälfte der ersten Loop-Grenze (Logic: Ende der
//!   Region) ändert die Länge eines Durchgangs, das Clipende bleibt.
//!
//! Die Änderungen selbst stehen in `bearbeiten.rs`; Rückgängig fasst jedes Ziehen zu einem
//! Schritt zusammen (`verlauf.rs`).
use crate::bearbeiten as b;
use crate::malen;
use crate::theme;
use eframe::egui::{Align2, Color32, CornerRadius, CursorIcon, Painter, Pos2, Rect, Stroke, StrokeKind, pos2, vec2};
use osynth_modell::{Clip, ClipInhalt, Projekt};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Griff {
    Einblenden,
    Ausblenden,
    Pegel,
    Schleife,
    Durchgang,
}

/// Fangradius der runden Blendengriffe (Punkte)
pub const FANG: f32 = 7.0;
/// Lage eines Blendengriffs ohne Blende: so weit innen von der Ecke
pub const ECKE: f32 = 7.0;
/// Breite der Kantenzone (Loop, Durchgang); wie die Längenzone im Arrangement
pub const KANTE: f32 = 6.0;
/// dB je Punkt beim Ziehen des Pegelgriffs, mit Umschalt ein Zehntel davon
pub const DB_PRO_PUNKT: f64 = 0.25;
/// Schmalere oder niedrigere Clips zeigen keine Blenden- und Pegelgriffe
pub const MIN_BREITE: f32 = 40.0;
pub const MIN_HOEHE: f32 = 30.0;

/// Höhe des Clipkopfs (muss zu `arrangement::clip_zeichnen` passen).
pub fn kopf_h(cr: Rect) -> f32 {
    17.0f32.min(cr.height())
}

fn kante(cr: Rect) -> f32 {
    (cr.width() / 4.0).min(KANTE)
}

/// Mitte der Punktgriffe eines Audioclips: Einblenden, Pegel, Ausblenden (auf der Oberkante
/// des Clipkörpers, unter dem Kopf mit dem Namen).
pub fn punkte(cr: Rect, c: &Clip, px: f64) -> Option<[(Griff, Pos2); 3]> {
    let ClipInhalt::Audio(a) = &c.inhalt else { return None };
    if cr.width() < MIN_BREITE || cr.height() < MIN_HOEHE {
        return None;
    }
    let y = cr.min.y + kopf_h(cr);
    let ein = (a.einblenden.max(0.0) * px) as f32;
    let aus = (a.ausblenden.max(0.0) * px) as f32;
    let xe = (cr.min.x + ein.max(ECKE)).min(cr.max.x - ECKE);
    let xa = (cr.max.x - aus.max(ECKE)).max(cr.min.x + ECKE);
    Some([(Griff::Einblenden, pos2(xe, y)), (Griff::Pegel, pos2(cr.center().x, y)), (Griff::Ausblenden, pos2(xa, y))])
}

/// x der ersten Loop-Grenze im Clip (Ende des ersten Durchgangs), wenn sie im Clip liegt.
fn erste_grenze(cr: Rect, c: &Clip, px: f64) -> Option<f32> {
    let s = c.loop_werte()?;
    let x = cr.min.x + ((s.laenge - s.versatz) * px) as f32;
    (x < cr.max.x - kante(cr)).then_some(x)
}

/// Griff unter der Maus (`cr` = Rechteck des Clips auf dem Bildschirm).
pub fn griff_bei(m: Pos2, cr: Rect, c: &Clip, px: f64) -> Option<Griff> {
    if !cr.contains(m) {
        return None;
    }
    if let Some(pk) = punkte(cr, c, px) {
        let mut best: Option<(f32, Griff)> = None;
        for (g, p) in pk {
            let d = m.distance(p);
            let trifft = match g {
                Griff::Pegel => (m.x - p.x).abs() <= 11.0 && (m.y - p.y).abs() <= FANG,
                _ => d <= FANG,
            };
            if trifft && best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, g));
            }
        }
        if let Some((_, g)) = best {
            return Some(g);
        }
    }
    if m.x >= cr.max.x - kante(cr) && m.y < cr.center().y {
        return Some(Griff::Schleife);
    }
    if let Some(x) = erste_grenze(cr, c, px)
        && (m.x - x).abs() <= 4.0
        && m.y >= cr.center().y
        // OSY-26: beim Muster-Clip bestimmt das Muster die Länge eines Durchgangs
        && !matches!(c.inhalt, ClipInhalt::Muster(_))
    {
        return Some(Griff::Durchgang);
    }
    None
}

pub fn zeiger(g: Griff) -> CursorIcon {
    match g {
        Griff::Einblenden | Griff::Ausblenden | Griff::Durchgang => CursorIcon::ResizeHorizontal,
        Griff::Pegel => CursorIcon::ResizeVertical,
        // egui kennt keinen Loop-Zeiger; „Alias“ (Pfeil mit gebogenem Pfeil) kommt ihm am nächsten
        Griff::Schleife => CursorIcon::Alias,
    }
}

/// Hinweis beim Überfahren.
pub fn tipp(g: Griff) -> &'static str {
    match g {
        Griff::Einblenden => "Einblenden: nach rechts ziehen, Doppelklick entfernt",
        Griff::Ausblenden => "Ausblenden: nach links ziehen, Doppelklick entfernt",
        Griff::Pegel => "Clip-Lautstärke: senkrecht ziehen (Umschalt fein), Doppelklick 0 dB",
        Griff::Schleife => "Loop: nach rechts ziehen wiederholt den Clip",
        Griff::Durchgang => "Länge eines Durchgangs ändern",
    }
}

/// Wo der Inhalt eines Clips im Song liegt: (Anfang, Länge) in Schlägen. Mit Loop der erste
/// Durchgang (beginnt nach Teilen vor dem Clip), sonst der Clip selbst. Die Pianoroll zeigt und
/// bearbeitet nur diesen Bereich.
pub fn inhalt_bereich(c: &Clip) -> (f64, f64) {
    match c.loop_werte() {
        Some(s) => (c.position - s.versatz, s.laenge),
        None => (c.position, c.laenge),
    }
}

// -------------------------------------------------------------------------------------
// Zeichnen
// -------------------------------------------------------------------------------------

/// Immer sichtbar: Wiederholungen eines Loops (etwas heller, feine Trennkante an jeder Grenze)
/// und Blenden (Verlauf als Linie, Fläche darüber abgedunkelt). Nach dem Inhalt zeichnen.
pub fn ueberlagerung(pa: &Painter, cr: Rect, c: &Clip, px: f64) {
    ueberlagerung_mit_kopf(pa, cr, c, px, kopf_h(cr));
}

/// Wie [`ueberlagerung`], mit eigener Kopfhöhe (Audio-Editor: schmaler Farbstreifen).
pub fn ueberlagerung_mit_kopf(pa: &Painter, cr: Rect, c: &Clip, px: f64, kopf: f32) {
    let sicht = pa.clip_rect();
    if let Some(s) = c.loop_werte() {
        let breit = (s.laenge * px) as f32 >= 4.0;
        let hell = Color32::from_white_alpha(14);
        let kante = Color32::from_black_alpha(150);
        let mut erste_wdh: Option<f32> = None;
        for ab in c.abschnitte().filter(|a| a.anfang > 0.0) {
            let x = cr.min.x + (ab.anfang * px) as f32;
            if x > sicht.max.x {
                break;
            }
            erste_wdh.get_or_insert(x);
            let xe = (cr.min.x + (ab.ende * px) as f32).min(cr.max.x);
            if !breit || xe < sicht.min.x {
                continue;
            }
            pa.rect_filled(Rect::from_min_max(pos2(x, cr.min.y), pos2(xe, cr.max.y)), 0.0, hell);
            malen::vstrich(pa, x, cr.min.y, cr.max.y, kante);
        }
        // sehr kurze Durchgänge: eine helle Fläche statt vieler Striche
        if !breit && let Some(x) = erste_wdh {
            pa.rect_filled(Rect::from_min_max(pos2(x, cr.min.y), cr.max), 0.0, hell);
            malen::vstrich(pa, x, cr.min.y, cr.max.y, kante);
        }
    }
    let ClipInhalt::Audio(a) = &c.inhalt else { return };
    let oben = cr.min.y + kopf;
    if cr.max.y - oben < 3.0 {
        return;
    }
    let schatten = Color32::from_black_alpha(80);
    let linie = Stroke::new(1.25, Color32::from_white_alpha(190));
    // Überblendung (OSY-54): an der Clipgrenze ist der Pegel noch nicht null, die Linie endet
    // auf der Höhe `ueber / (blende + ueber)`
    let h = cr.max.y - oben;
    let rest = |blende: f64, ueber: f64| if ueber > 0.0 && blende + ueber > 0.0 { (ueber / (blende + ueber)) as f32 } else { 0.0 };
    let ein = (a.einblenden.max(0.0).min(c.laenge) * px) as f32;
    if ein >= 1.0 {
        let xe = cr.min.x + ein;
        let y0 = cr.max.y - h * rest(a.einblenden, a.ueber_anfang);
        malen::flaeche_fuellen(pa, &[pos2(cr.min.x, oben), pos2(xe, oben), pos2(cr.min.x, y0)], schatten);
        pa.line_segment([pos2(cr.min.x, y0), pos2(xe, oben)], linie);
    }
    let aus = (a.ausblenden.max(0.0).min(c.laenge) * px) as f32;
    if aus >= 1.0 {
        let xa = cr.max.x - aus;
        let y1 = cr.max.y - h * rest(a.ausblenden, a.ueber_ende);
        malen::flaeche_fuellen(pa, &[pos2(xa, oben), pos2(cr.max.x, oben), pos2(cr.max.x, y1)], schatten);
        pa.line_segment([pos2(xa, oben), pos2(cr.max.x, y1)], linie);
    }
}

/// Beim Überfahren und Ziehen: die Griffe des Clips; `aktiv` = Griff unter der Maus bzw. in der Hand.
pub fn griffe_zeichnen(pa: &Painter, cr: Rect, c: &Clip, px: f64, aktiv: Option<Griff>) {
    let rand = Stroke::new(1.0, Color32::from_black_alpha(160));
    if let Some(pk) = punkte(cr, c, px) {
        for (g, p) in pk {
            let an = aktiv == Some(g);
            let farbe = if an { theme::T_HI } else { theme::T };
            match g {
                Griff::Pegel => {
                    let r = Rect::from_center_size(p, vec2(if an { 18.0 } else { 14.0 }, 4.0));
                    pa.rect_filled(r, CornerRadius::same(2), farbe);
                    pa.rect_stroke(r, CornerRadius::same(2), rand, StrokeKind::Outside);
                }
                _ => {
                    pa.circle(p, if an { 4.5 } else { 3.5 }, farbe, rand);
                }
            }
        }
        if aktiv == Some(Griff::Pegel)
            && let ClipInhalt::Audio(a) = &c.inhalt
        {
            wert_zeigen(pa, cr, pk[1].1, &pegel_text(a.pegel_db));
        }
    }
    let hi = Color32::from_white_alpha(220);
    match aktiv {
        Some(Griff::Schleife) => {
            let x = cr.max.x - 1.0;
            pa.rect_filled(Rect::from_min_max(pos2(x - 1.0, cr.min.y + 2.0), pos2(x + 1.0, cr.center().y)), 1.0, hi);
            schleifen_zeichen(pa, pos2(cr.max.x - 12.0, cr.min.y + kopf_h(cr) + 9.0), hi);
        }
        Some(Griff::Durchgang) => {
            if let Some(x) = erste_grenze(cr, c, px) {
                pa.rect_filled(Rect::from_min_max(pos2(x - 1.0, cr.center().y), pos2(x + 1.0, cr.max.y - 2.0)), 1.0, hi);
            }
        }
        _ => {}
    }
}

/// „+1,5 dB“, „0,0 dB“, „−6,0 dB“ (echtes Minus über `theme::db`).
pub fn pegel_text(db: f64) -> String {
    if db > 0.0 { format!("+{}", theme::db(db)) } else { theme::db(db) }
}

/// Kleines Wertfeld unter einem Griff, im Clip gehalten.
fn wert_zeigen(pa: &Painter, cr: Rect, unter: Pos2, text: &str) {
    let font = theme::schrift_medium(11.0);
    let b = malen::textbreite(pa, text, font.clone()) + 12.0;
    let mut r = Rect::from_center_size(pos2(unter.x, unter.y + 15.0), vec2(b, 17.0));
    if r.max.x > cr.max.x - 2.0 {
        r = r.translate(vec2(cr.max.x - 2.0 - r.max.x, 0.0));
    }
    if r.min.x < cr.min.x + 2.0 {
        r = r.translate(vec2(cr.min.x + 2.0 - r.min.x, 0.0));
    }
    pa.rect_filled(r, CornerRadius::same(3), Color32::from_black_alpha(200));
    pa.text(r.center(), Align2::CENTER_CENTER, text, font, theme::T_HI);
}

/// Kreispfeil (Loop) als kleines Zeichen, Mitte `m`.
fn schleifen_zeichen(pa: &Painter, m: Pos2, farbe: Color32) {
    let r = 4.5;
    let n = 14;
    let (a0, a1) = (0.35f32, std::f32::consts::TAU - 0.5);
    let pts: Vec<Pos2> = (0..=n).map(|i| {
        let w = a0 + (a1 - a0) * i as f32 / n as f32;
        pos2(m.x + r * w.cos(), m.y - r * w.sin())
    }).collect();
    let ende = *pts.last().unwrap();
    pa.add(eframe::egui::Shape::line(pts, Stroke::new(1.5, farbe)));
    // Pfeilspitze am Ende, im Uhrzeigersinn weisend
    malen::flaeche_fuellen(pa, &[pos2(ende.x - 3.0, ende.y - 2.0), pos2(ende.x + 3.0, ende.y - 2.0), pos2(ende.x, ende.y + 2.5)], farbe);
}

// -------------------------------------------------------------------------------------
// Ziehen
// -------------------------------------------------------------------------------------

/// Ein laufendes Ziehen an einem Griff.
#[derive(Clone, Debug)]
pub struct GriffZiehen {
    pub griff: Griff,
    pub id: String,
    /// Clip beim Start der Geste
    pub ursprung: Clip,
    pub start: Pos2,
    /// Pegel aller betroffenen Clips beim Start (Mehrfachauswahl)
    pub pegel: Vec<(String, f64)>,
    /// Blendengriff an einer Überblendung (af-58): der andere Clip und das Material
    pub ueber: Option<UeberZiehen>,
}

/// Blendengriff an einer Überblendung (af-58, Stevens Antwort vom 1.12.): Sie bleibt mittig auf
/// der Clipgrenze, also folgt die andere Seite dem Griff.
#[derive(Clone, Debug)]
pub struct UeberZiehen {
    /// der andere Clip beim Start der Geste
    pub partner: Clip,
    /// Ton hinter dem Ende des linken und vor dem Anfang des rechten Clips (Schläge)
    pub nach_links: f64,
    pub vor_rechts: f64,
}

/// Die beiden Clips einer Überblendung als (links, rechts), vom gegriffenen Clip aus gesehen.
fn ueber_paar<'a>(g: Griff, eigener: &'a Clip, partner: &'a Clip) -> (&'a Clip, &'a Clip) {
    if g == Griff::Einblenden { (partner, eigener) } else { (eigener, partner) }
}

/// Greift `g` am Clip `id` eine Überblendung? Dann der andere Clip mit dem Material beider.
/// `dauer` = Länge des Samples eines Audioclips in Sekunden, soweit bekannt.
fn ueber_beginnen(p: &Projekt, id: &str, g: Griff, dauer: &mut dyn FnMut(&osynth_modell::AudioClip) -> Option<f64>) -> Option<UeberZiehen> {
    use crate::arrangement::werkzeuge as wz;
    if !wz::UEBERBLENDUNG_MITTIG || !matches!(g, Griff::Einblenden | Griff::Ausblenden) {
        return None;
    }
    let (si, ci) = b::clip_finden(p, id)?;
    let clips = &p.spuren[si].clips;
    let partner = &clips[wz::ueber_partner(clips, ci, g == Griff::Einblenden)?];
    let (links, rechts) = ueber_paar(g, &clips[ci], partner);
    let karte = p.zeitkarte();
    let mut material = |c: &Clip| match &c.inhalt {
        ClipInhalt::Audio(a) => wz::material(c, a, dauer(a), &karte),
        _ => (0.0, 0.0),
    };
    let (nach_links, vor_rechts) = (material(links).1, material(rechts).0);
    Some(UeberZiehen { partner: partner.clone(), nach_links, vor_rechts })
}

/// Ziehen an `g` beginnen. `auswahl` = gewählte Clips (der gegriffene ist schon darunter).
/// `dauer` = Länge des Samples eines Audioclips in Sekunden (für Überblendungen, af-58).
pub fn ziehen_beginnen(p: &Projekt, auswahl: &[String], id: &str, g: Griff, m: Pos2, dauer: &mut dyn FnMut(&osynth_modell::AudioClip) -> Option<f64>) -> Option<GriffZiehen> {
    let c = b::clip(p, id)?.clone();
    let pegel = if g == Griff::Pegel {
        let mut ids: Vec<String> = auswahl.to_vec();
        if !ids.iter().any(|x| x == id) {
            ids.push(id.to_string());
        }
        b::pegel_ausgang(p, &ids)
    } else {
        Vec::new()
    };
    let ueber = ueber_beginnen(p, id, g, dauer);
    Some(GriffZiehen { griff: g, id: id.to_string(), ursprung: c, start: m, pegel, ueber })
}

/// Ein Bild des Ziehens. `schlag` = Schlag unter der Maus, schon eingerastet (Loop, Durchgang);
/// Blenden folgen der Maus frei (wie in Logic).
pub fn ziehen(z: &GriffZiehen, p: &mut Projekt, m: Pos2, schlag: f64, px: f64, fein: bool) {
    let tempo = b::tempo_bei(p, z.ursprung.position);
    let dx = (m.x - z.start.x) as f64 / px;
    match z.griff {
        Griff::Pegel => {
            let d = -(m.y - z.start.y) as f64 * DB_PRO_PUNKT * if fein { 0.1 } else { 1.0 };
            b::pegel_relativ(p, &z.pegel, d);
        }
        g => {
            let (ein, aus) = match &z.ursprung.inhalt {
                ClipInhalt::Audio(a) => (a.einblenden, a.ausblenden),
                _ => (0.0, 0.0),
            };
            // af-58: An einer Überblendung zieht der Griff beide Seiten, sie bleibt mittig
            if let Some(u) = &z.ueber {
                let wunsch = if g == Griff::Einblenden { ein + dx } else { aus - dx };
                let (links, rechts) = ueber_paar(g, &z.ursprung, &u.partner);
                crate::arrangement::werkzeuge::ueberblendung_griff(p, links, rechts, wunsch, u.nach_links, u.vor_rechts);
                return;
            }
            let Some(c) = b::clip_mut(p, &z.id) else { return };
            match g {
                Griff::Einblenden => b::einblenden_setzen(c, ein + dx),
                Griff::Ausblenden => b::ausblenden_setzen(c, aus - dx),
                Griff::Schleife => b::schleife_ziehen(c, &z.ursprung, schlag, tempo),
                Griff::Durchgang => b::durchgang_setzen(c, &z.ursprung, schlag, tempo),
                Griff::Pegel => {}
            }
        }
    }
}

/// Doppelklick auf einen Griff: Blende entfernen bzw. Pegel auf 0 dB (alle gewählten Clips).
/// Liefert false, wenn der Griff keinen Doppelklick kennt (dann öffnet der Editor wie sonst).
pub fn doppelklick(p: &mut Projekt, auswahl: &[String], id: &str, g: Griff) -> bool {
    match g {
        Griff::Einblenden | Griff::Ausblenden => {
            // af-58: an einer Überblendung beide Seiten entfernen (wie Alt+Klick mit der Blende)
            let wz_ueber = crate::arrangement::werkzeuge::UEBERBLENDUNG_MITTIG
                && b::clip_finden(p, id).is_some_and(|(si, ci)| crate::arrangement::werkzeuge::ueber_partner(&p.spuren[si].clips, ci, g == Griff::Einblenden).is_some());
            if wz_ueber {
                crate::arrangement::werkzeuge::blende_entfernen(p, id, g == Griff::Einblenden);
            } else if let Some(c) = b::clip_mut(p, id) {
                if g == Griff::Einblenden {
                    b::einblenden_setzen(c, 0.0);
                } else {
                    b::ausblenden_setzen(c, 0.0);
                }
            }
            true
        }
        Griff::Pegel => {
            let mut ids: Vec<String> = auswahl.to_vec();
            if !ids.iter().any(|x| x == id) {
                ids.push(id.to_string());
            }
            let null: Vec<(String, f64)> = b::pegel_ausgang(p, &ids).into_iter().map(|(i, _)| (i, 0.0)).collect();
            b::pegel_relativ(p, &null, 0.0);
            true
        }
        Griff::Schleife | Griff::Durchgang => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use osynth_modell::{AudioClip, Inhalt, MidiClip, SampleVerweis, Schleife, SpurArt};

    fn audio() -> Clip {
        let mut p = Projekt::neu("T", 120.0);
        let a = AudioClip::neu(SampleVerweis { datei: "x.wav".into(), inhalt: Inhalt::von_bytes(b"x"), bytes: 1 });
        p.spur_hinzufuegen("A", SpurArt::Audio).clip_hinzufuegen("A", 0.0, 8.0, ClipInhalt::Audio(a)).clone()
    }

    #[test]
    fn griffe_finden() {
        // Clip 8 Schläge à 20 Punkte = 160 breit, 60 hoch
        let cr = Rect::from_min_size(pos2(100.0, 50.0), vec2(160.0, 60.0));
        let mut c = audio();
        let y = 50.0 + 17.0;
        assert_eq!(griff_bei(pos2(100.0 + ECKE, y), cr, &c, 20.0), Some(Griff::Einblenden));
        assert_eq!(griff_bei(pos2(260.0 - ECKE, y + 2.0), cr, &c, 20.0), Some(Griff::Ausblenden));
        assert_eq!(griff_bei(pos2(185.0, y - 3.0), cr, &c, 20.0), Some(Griff::Pegel));
        // rechte Kante: oben Loop, unten nichts (dort ändert das Arrangement die Länge)
        assert_eq!(griff_bei(pos2(258.0, 52.0), cr, &c, 20.0), Some(Griff::Schleife));
        assert_eq!(griff_bei(pos2(258.0, 100.0), cr, &c, 20.0), None);
        assert_eq!(griff_bei(pos2(180.0, 95.0), cr, &c, 20.0), None, "Mitte = Verschieben");
        // eine Blende versetzt den Griff nach innen
        if let ClipInhalt::Audio(a) = &mut c.inhalt {
            a.einblenden = 2.0;
        }
        assert_eq!(griff_bei(pos2(140.0, y), cr, &c, 20.0), Some(Griff::Einblenden));
        assert_eq!(griff_bei(pos2(100.0 + ECKE, y), cr, &c, 20.0), None);
        // Loop: untere Hälfte der ersten Grenze ändert den Durchgang
        c.schleife = Some(Schleife { laenge: 2.0, versatz: 0.0 });
        assert_eq!(griff_bei(pos2(141.0, 100.0), cr, &c, 20.0), Some(Griff::Durchgang));
        // MIDI: keine Blenden, kein Pegel
        let mut m = c.clone();
        m.inhalt = ClipInhalt::Midi(MidiClip::default());
        assert_eq!(griff_bei(pos2(100.0 + ECKE, y), cr, &m, 20.0), None);
        assert_eq!(griff_bei(pos2(258.0, 52.0), cr, &m, 20.0), Some(Griff::Schleife));
        // schmaler Clip: nur Kanten
        let klein = Rect::from_min_size(pos2(100.0, 50.0), vec2(30.0, 60.0));
        assert_eq!(griff_bei(pos2(105.0, y), klein, &c, 20.0), None);
    }

    #[test]
    fn pegeltext() {
        assert_eq!(pegel_text(1.5), "+1,5 dB");
        assert_eq!(pegel_text(0.0), "0,0 dB");
        assert_eq!(pegel_text(-6.0), "−6,0 dB");
    }
}
