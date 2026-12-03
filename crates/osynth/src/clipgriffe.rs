//! Griffe direkt am Clip im Arrangement (Paket K: OSY-10 Blenden und Clip-Pegel, OSY-11 Loop).
//!
//! Version F zeigt diese Griffe nicht. Gebaut ist die Logic-nahe Lösung, alles an dieser
//! einen Stelle, damit Steven Lage und Verhalten leicht ändern kann:
//!
//! * **Blenden** (nur Audio): runde Griffe an den oberen Ecken des Clipkörpers, sichtbar beim
//!   Überfahren (Logic 11). Ziehen nach innen erzeugt die Blende, Doppelklick entfernt sie.
//!   Gezeichnet als flache Linie (der wirkliche Verlauf, mit Biegung als Kurve: OSY-88, die
//!   Formel ist `osynth_modell::blendenkurve` wie in der Engine) mit abgedunkelter Fläche.
//!   Gebogen wird mit dem Blende-Werkzeug (`arrangement/werkzeuge.rs`).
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
use eframe::egui::{Align2, Color32, CursorIcon, Painter, Pos2, Rect, Stroke, StrokeKind, pos2, vec2};
use osynth_modell::{AudioClip, Clip, ClipInhalt, Projekt};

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
        let hell = theme::deckend(theme::WEISS, 0.055);
        let kante = theme::deckend(theme::SCHWARZ, 0.59);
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
    for anfang in [true, false] {
        blende_zeichnen(pa, cr, oben, c, a, px, anfang);
    }
}

/// Länge einer Blende im Clip und wie weit sie als Überblendung über die Clipgrenze reicht
/// (Schläge), dazu ihre Biegung: die Einblende (`anfang`) oder die Ausblende.
fn blende_werte(c: &Clip, a: &AudioClip, anfang: bool) -> (f64, f64, f64) {
    let (innen, ueber, biegung) = if anfang { (a.einblenden, a.ueber_anfang, a.einblenden_biegung) } else { (a.ausblenden, a.ueber_ende, a.ausblenden_biegung) };
    (innen.max(0.0).min(c.laenge.max(0.0)), ueber.max(0.0), biegung)
}

/// Verstärkung der Blenden an der Clipzeit `t` (Schläge): dieselbe Kurve wie in der Engine
/// (`osynth_modell::blendenkurve`). Die Wellenform im Clip folgt ihr.
pub fn blenden_faktor(c: &Clip, a: &AudioClip, t: f64) -> f32 {
    let mut g = 1.0;
    // mit Überblendung (OSY-54) ist die Blende länger und reicht über die Clipgrenze
    for (anfang, weg) in [(true, t), (false, c.laenge - t)] {
        let (innen, ueber, biegung) = blende_werte(c, a, anfang);
        if innen > 0.0 && weg < innen {
            g *= osynth_modell::blendenkurve(((weg + ueber) / (innen + ueber)).max(0.0), biegung);
        }
    }
    g as f32
}

/// Eine Blende zeichnen: ihr Verlauf als Linie (gebogen als Kurve), die Fläche darüber
/// abgedunkelt. Überblendung (OSY-54): An der Clipgrenze ist der Pegel noch nicht null, die
/// Linie endet dort auf der Höhe des Verlaufs.
fn blende_zeichnen(pa: &Painter, cr: Rect, oben: f32, c: &Clip, a: &AudioClip, px: f64, anfang: bool) {
    let (innen, ueber, biegung) = blende_werte(c, a, anfang);
    let breite = (innen * px) as f32;
    if breite < 1.0 {
        return;
    }
    let h = cr.max.y - oben;
    // Fortschritt der Blende an der Clipgrenze (0 ohne Überblendung) und Punkt zum Fortschritt
    // `f` zwischen Grenze (0) und Ende der Blende im Clip (1)
    let f0 = ueber / (innen + ueber);
    let punkt = |f: f64| {
        let weg = breite * f as f32;
        let y = cr.max.y - h * osynth_modell::blendenkurve(f0 + (1.0 - f0) * f, biegung) as f32;
        pos2(if anfang { cr.min.x + weg } else { cr.max.x - weg }, y)
    };
    let mut fs: Vec<f64> = vec![0.0, 1.0];
    if osynth_modell::blende_biegung_begrenzen(biegung) != 0.0 {
        // Stützstellen der Kurve: gleichmäßig in der Breite und gleichmäßig in der Höhe, damit
        // auch das steile Ende rund wird; nur im sichtbaren Teil
        let sicht = pa.clip_rect();
        let (xa, xe) = if anfang { (cr.min.x, cr.min.x + breite) } else { (cr.max.x - breite, cr.max.x) };
        let (sa, se) = (sicht.min.x.max(xa) - 2.0, sicht.max.x.min(xe) + 2.0);
        let (fa, fe) = if anfang { (((sa - xa) / breite) as f64, ((se - xa) / breite) as f64) } else { (((xe - se) / breite) as f64, ((xe - sa) / breite) as f64) };
        let (fa, fe) = (fa.clamp(0.0, 1.0), fe.clamp(0.0, 1.0));
        let n = (((fe - fa) as f32 * breite / KURVE_SCHRITT).ceil() as usize).clamp(2, 2000);
        fs.extend((1..n).map(|i| fa + (fe - fa) * i as f64 / n as f64));
        let exponent = osynth_modell::blende_exponent(biegung);
        let m = ((h / KURVE_SCHRITT).ceil() as usize).clamp(2, 400);
        fs.extend((1..m).map(|i| ((i as f64 / m as f64).powf(1.0 / exponent) - f0) / (1.0 - f0)).filter(|f| *f > fa && *f < fe));
        fs.sort_by(f64::total_cmp);
        fs.dedup_by(|x, y| (*x - *y).abs() < 1e-9);
    }
    let pts: Vec<Pos2> = fs.iter().map(|f| punkt(*f)).collect();
    // Fläche über der Kurve
    let schatten = theme::deckend(theme::SCHWARZ, 0.31);
    let mut mesh = eframe::egui::Mesh::default();
    for q in &pts {
        mesh.colored_vertex(pos2(q.x, oben), schatten);
        mesh.colored_vertex(*q, schatten);
    }
    for k in 0..pts.len() as u32 - 1 {
        mesh.add_triangle(2 * k, 2 * k + 2, 2 * k + 3);
        mesh.add_triangle(2 * k, 2 * k + 3, 2 * k + 1);
    }
    pa.add(eframe::egui::Shape::mesh(mesh));
    pa.add(eframe::egui::Shape::line(pts, Stroke::new(1.25, theme::deckend(theme::WEISS, 0.75))));
}

/// Abstand der Stützstellen einer gebogenen Blendenlinie (Punkte)
const KURVE_SCHRITT: f32 = 1.5;

/// Liegt `m` im Inneren einer Blende des Clips (im Clipkörper unter dem Kopf, im Bereich der
/// Blende)? Liefert, ob es die Einblende ist. Dort biegt das Blende-Werkzeug (OSY-88).
pub fn blende_bei(m: Pos2, cr: Rect, c: &Clip, px: f64) -> Option<bool> {
    let ClipInhalt::Audio(a) = &c.inhalt else { return None };
    if !cr.contains(m) || m.y < cr.min.y + kopf_h(cr) {
        return None;
    }
    let breite = |anfang: bool| (blende_werte(c, a, anfang).0 * px) as f32;
    let (ein, aus) = (breite(true), breite(false));
    let in_ein = ein >= 1.0 && m.x <= cr.min.x + ein;
    let in_aus = aus >= 1.0 && m.x >= cr.max.x - aus;
    match (in_ein, in_aus) {
        // beide (sehr kurzer Clip): die nähere Kante
        (true, true) => Some(m.x - cr.min.x <= cr.max.x - m.x),
        (true, false) => Some(true),
        (false, true) => Some(false),
        _ => None,
    }
}

/// Biegung als Text: „gerade“, „bauchig 50 %“, „hohl 25 %“ (wie im Klartext der Versionen).
pub fn biegung_text(biegung: f64) -> String {
    let prozent = (osynth_modell::blende_biegung_begrenzen(biegung).abs() * 100.0).round();
    if prozent == 0.0 { "gerade".into() } else { format!("{} {} %", if biegung > 0.0 { "bauchig" } else { "hohl" }, theme::zahl(prozent, 0)) }
}

/// Beim Biegen einer Blende (OSY-88): ihr Wert als kleines Feld in der Blende.
pub fn biegung_zeigen(pa: &Painter, cr: Rect, c: &Clip, px: f64, anfang: bool) {
    let ClipInhalt::Audio(a) = &c.inhalt else { return };
    let (innen, _, biegung) = blende_werte(c, a, anfang);
    let halb = (innen * px) as f32 / 2.0;
    let x = if anfang { cr.min.x + halb } else { cr.max.x - halb };
    wert_zeigen(&pa.with_clip_rect(cr.intersect(pa.clip_rect())), cr, pos2(x, cr.min.y + kopf_h(cr) + 2.0), &biegung_text(biegung));
}

/// Beim Überfahren und Ziehen: die Griffe des Clips; `aktiv` = Griff unter der Maus bzw. in der Hand.
pub fn griffe_zeichnen(pa: &Painter, cr: Rect, c: &Clip, px: f64, aktiv: Option<Griff>) {
    let ppp = pa.pixels_per_point();
    let rand = theme::strich(ppp, theme::deckend(theme::SCHWARZ, 0.63));
    if let Some(pk) = punkte(cr, c, px) {
        for (g, p) in pk {
            let an = aktiv == Some(g);
            let farbe = if an { theme::t_hi() } else { theme::t() };
            match g {
                Griff::Pegel => {
                    let r = Rect::from_center_size(p, vec2(if an { 18.0 } else { 14.0 }, 4.0));
                    pa.rect_filled(r, theme::ecke_s(), farbe);
                    pa.rect_stroke(r, theme::ecke_s(), rand, StrokeKind::Outside);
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
    let hi = theme::deckend(theme::WEISS, 0.86);
    match aktiv {
        Some(Griff::Schleife) => {
            let x = cr.max.x - 1.0;
            pa.rect_filled(Rect::from_min_max(pos2(x - 1.0, cr.min.y + 2.0), pos2(x + 1.0, cr.center().y)), theme::ecke_s(), hi);
            schleifen_zeichen(pa, pos2(cr.max.x - 12.0, cr.min.y + kopf_h(cr) + 9.0), hi);
        }
        Some(Griff::Durchgang) => {
            if let Some(x) = erste_grenze(cr, c, px) {
                pa.rect_filled(Rect::from_min_max(pos2(x - 1.0, cr.center().y), pos2(x + 1.0, cr.max.y - 2.0)), theme::ecke_s(), hi);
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
    let font = theme::schrift_medium(theme::FS_NEBEN);
    let b = malen::textbreite(pa, text, font.clone()) + 2.0 * theme::abstand::S;
    let mut r = Rect::from_center_size(pos2(unter.x, unter.y + 15.0), vec2(b, theme::H_XS));
    if r.max.x > cr.max.x - theme::abstand::XXS {
        r = r.translate(vec2(cr.max.x - theme::abstand::XXS - r.max.x, 0.0));
    }
    if r.min.x < cr.min.x + theme::abstand::XXS {
        r = r.translate(vec2(cr.min.x + theme::abstand::XXS - r.min.x, 0.0));
    }
    let r = malen::px_rect(r, pa.pixels_per_point());
    pa.rect_filled(r, theme::ecke_s(), theme::head());
    malen::rahmen(pa, r, theme::RADIUS_S, theme::fenster_rand());
    pa.text(r.center(), Align2::CENTER_CENTER, text, font, theme::t_hi());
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
    /// Alle gewählten Clips beim Start eines Loop-Zugs (OSY-122: Mehrfachauswahl)
    pub schleifen: Vec<Clip>,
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
    let schleifen = if g == Griff::Schleife {
        let mut ids: Vec<String> = auswahl.to_vec();
        if !ids.iter().any(|x| x == id) {
            ids.push(id.to_string());
        }
        ids.into_iter().filter_map(|cid| b::clip(p, &cid).cloned()).collect()
    } else {
        Vec::new()
    };
    let ueber = ueber_beginnen(p, id, g, dauer);
    Some(GriffZiehen { griff: g, id: id.to_string(), ursprung: c, start: m, pegel, schleifen, ueber })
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
        Griff::Schleife => {
            // OSY-122: Sind mehrere Clips markiert, werden alle um denselben Zuwachs geloopt
            let delta = schlag - (z.ursprung.position + z.ursprung.laenge);
            if z.schleifen.is_empty() {
                if let Some(c) = b::clip_mut(p, &z.id) {
                    b::schleife_ziehen(c, &z.ursprung, schlag, tempo);
                }
            } else {
                for orig in &z.schleifen {
                    let t = b::tempo_bei(p, orig.position);
                    if let Some(c) = b::clip_mut(p, &orig.id) {
                        b::schleife_ziehen(c, orig, orig.position + orig.laenge + delta, t);
                    }
                }
            }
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
                Griff::Durchgang => b::durchgang_setzen(c, &z.ursprung, schlag, tempo),
                Griff::Pegel | Griff::Schleife => {}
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
                // OSY-88: mit der Blende geht ihre Biegung, eine neue beginnt gerade
                if let ClipInhalt::Audio(a) = &mut c.inhalt {
                    if g == Griff::Einblenden {
                        a.einblenden_biegung = 0.0;
                    } else {
                        a.ausblenden_biegung = 0.0;
                    }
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

    /// OSY-88: Inneres einer Blende (dort biegt das Blende-Werkzeug), Faktor nach der
    /// gemeinsamen Formel, Text der Biegung.
    #[test]
    fn blende_innen_faktor_und_text() {
        // Clip 8 Schläge à 20 Punkte = 160 breit, 60 hoch
        let cr = Rect::from_min_size(pos2(100.0, 50.0), vec2(160.0, 60.0));
        let mut c = audio();
        assert_eq!(blende_bei(pos2(110.0, 90.0), cr, &c, 20.0), None, "ohne Blende kein Inneres");
        if let ClipInhalt::Audio(a) = &mut c.inhalt {
            (a.einblenden, a.einblenden_biegung) = (2.0, 0.5);
            (a.ausblenden, a.ausblenden_biegung) = (1.0, -1.0);
        }
        assert_eq!(blende_bei(pos2(110.0, 90.0), cr, &c, 20.0), Some(true));
        assert_eq!(blende_bei(pos2(139.0, 105.0), cr, &c, 20.0), Some(true));
        assert_eq!(blende_bei(pos2(141.0, 90.0), cr, &c, 20.0), None, "hinter der Einblende");
        assert_eq!(blende_bei(pos2(250.0, 90.0), cr, &c, 20.0), Some(false));
        assert_eq!(blende_bei(pos2(239.0, 90.0), cr, &c, 20.0), None);
        assert_eq!(blende_bei(pos2(110.0, 60.0), cr, &c, 20.0), None, "der Kopf mit dem Namen gehört nicht dazu");
        let ClipInhalt::Audio(a) = &c.inhalt else { panic!() };
        // Einblende bauchig 50 % = Wurzel: nach einem Viertel halber Pegel
        assert!((blenden_faktor(&c, a, 0.5) - 0.5).abs() < 1e-6);
        assert_eq!(blenden_faktor(&c, a, 4.0), 1.0);
        // Ausblende ganz hohl = vierte Potenz: in der Mitte ein Sechzehntel
        assert!((blenden_faktor(&c, a, 7.5) - 0.0625).abs() < 1e-6);
        // Überblendung: die Blende reicht über die Grenze, an der Grenze ist sie schon halb
        let mut u = audio();
        if let ClipInhalt::Audio(a) = &mut u.inhalt {
            (a.einblenden, a.ueber_anfang, a.einblenden_biegung) = (1.0, 1.0, 0.5);
        }
        let ClipInhalt::Audio(a) = &u.inhalt else { panic!() };
        assert!((blenden_faktor(&u, a, 0.0) as f64 - 0.5f64.sqrt()).abs() < 1e-6);
        assert_eq!(biegung_text(0.0), "gerade");
        assert_eq!(biegung_text(0.5), "bauchig 50 %");
        assert_eq!(biegung_text(-0.25), "hohl 25 %");
        assert_eq!(biegung_text(0.004), "gerade");
    }

    #[test]
    fn pegeltext() {
        assert_eq!(pegel_text(1.5), "+1,5 dB");
        assert_eq!(pegel_text(0.0), "0,0 dB");
        assert_eq!(pegel_text(-6.0), "−6,0 dB");
    }
}
