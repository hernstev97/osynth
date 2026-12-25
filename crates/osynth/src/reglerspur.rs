//! Regler-Bereich unter den Noten der Pianoroll (OSY-24): Pitchbend, Modulation, Sustain und
//! weitere CCs an der Stelle der Anschlag-Spur, wie Logics Bereich in der Pianoroll.
//!
//! * [`Wahl`] und [`menue`]: Was der Bereich zeigt (Anschlag oder ein Regler), gewählt über
//!   das Aufklappfeld am Knopf in der Editor-Leiste. Regler mit Punkten im Clip stehen oben.
//! * [`Flaeche`]: Lage auf dem Bildschirm, Treffer.
//! * Rechnung ohne Zeichnung, mit Unit-Tests: [`punkt_setzen`], [`punkte_ziehen`],
//!   [`linie_zeichnen`], dazu was Clips mit ihren Reglern tun, wenn man sie teilt
//!   ([`teilen`]), am Anfang kürzt ([`verschieben`]) oder klebt ([`kleben`]).
//! * [`malen`] und [`Zustand::bedienen`]: Zeichnung (Punkte und Linien für stetige Regler,
//!   Blöcke an/aus für Schalter) und Maus. Bedienung wie die Automation (Paket A): Klick
//!   setzt einen Punkt, Ziehen verschiebt, Doppelklick oder Entf löscht, der Stift zeichnet
//!   frei, Alt+Umschalt hebt das Einrasten auf.
//!
//! Die Pianoroll ruft das hier nur auf; Gestaltung wie die Anschlag-Spur (Version F).
use crate::malen::{self as ml, schattieren};
use crate::raster::Zeitachse;
use crate::tasten::Taste;
use crate::theme;
use eframe::egui::{self, Align2, Color32, CursorIcon, Id, Painter, PointerButton, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, pos2, vec2};
use osynth_modell::{Clip, ClipInhalt, MidiClip, ReglerArt, ReglerPunkt, ReglerSpur};
use std::collections::HashSet;

/// Halbe Breite der Trefferzone um einen Punkt in Punkten.
pub const TREFFER_PX: f32 = 6.0;
/// Zwei Zeiten gelten als dieselbe Stelle (Schläge).
const GLEICH: f64 = 1e-6;

/// Was der Bereich unter den Noten zeigt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Wahl {
    #[default]
    Anschlag,
    Regler(ReglerArt),
}

impl Wahl {
    /// Text des Knopfs in der Editor-Leiste.
    pub fn name(self) -> String {
        match self {
            Wahl::Anschlag => "Anschlag".into(),
            Wahl::Regler(a) => a.name(),
        }
    }

    pub fn art(self) -> Option<ReglerArt> {
        match self {
            Wahl::Anschlag => None,
            Wahl::Regler(a) => Some(a),
        }
    }
}

// ---------------------------------------------------------------------------------------
// Clips: Anfang kürzen, teilen, kleben
// ---------------------------------------------------------------------------------------

/// Linker Clip-Rand wandert um `d` Schläge nach rechts (wie die Noten): Der Inhalt bleibt an
/// seiner Stelle im Song. Punkte vor dem neuen Anfang bleiben erhalten; sie sind unsichtbar,
/// bestimmen aber weiter den Wert am Anfang.
pub fn verschieben(m: &mut MidiClip, d: f64) {
    for r in &mut m.regler {
        for p in &mut r.punkte {
            p.zeit -= d;
        }
    }
}

/// Punkt für die Zeit `t` mit dem Wert, der dort gerade gilt.
fn punkt_bei(r: &ReglerSpur, t: f64) -> Option<ReglerPunkt> {
    r.wert_bei(t).map(|w| ReglerPunkt { zeit: t, wert: r.art.begrenzen(w) })
}

/// Clip bei `d` (Schläge ab Clip-Anfang) teilen: `links` behält die Punkte davor, `rechts`
/// bekommt die übrigen. Beide Teile klingen wie vorher: Der rechte beginnt mit dem Wert, der
/// am Schnitt galt, eine Linie über den Schnitt endet links auf dem Schnitt.
pub fn teilen(links: &mut MidiClip, rechts: &mut MidiClip, d: f64) {
    let alle = std::mem::take(&mut links.regler);
    rechts.regler.clear();
    for r in alle {
        let am_schnitt = punkt_bei(&r, d);
        let mut l = ReglerSpur::neu(r.art, r.kanal);
        let mut re = ReglerSpur::neu(r.art, r.kanal);
        for p in &r.punkte {
            if p.zeit < d - GLEICH {
                l.punkte.push(*p);
            } else {
                re.punkte.push(ReglerPunkt { zeit: (p.zeit - d).max(0.0), wert: p.wert });
            }
        }
        if let Some(s) = am_schnitt {
            // links: Ende der Linie (nur wenn sie über den Schnitt läuft)
            if !r.art.schalter() && !re.punkte.is_empty() && l.punkte.last().is_some_and(|p| p.wert != s.wert) {
                l.punkte.push(s);
            }
            // rechts: Anfangswert, wenn dort nicht schon ein Punkt liegt und er nicht ohnehin gilt
            let hat_anfang = re.punkte.first().is_some_and(|p| p.zeit < GLEICH);
            if !hat_anfang && r.art.ruhe() != Some(s.wert) {
                re.punkte.insert(0, ReglerPunkt { zeit: 0.0, wert: s.wert });
            }
        }
        if !l.punkte.is_empty() {
            links.regler.push(l);
        }
        if !re.punkte.is_empty() {
            rechts.regler.push(re);
        }
    }
}

/// Überflüssige Punkte entfernen; am Klang ändert das nichts.
///
/// * Mehrere Punkte an derselben Stelle: Nur der erste (Ende der Linie davor) und der letzte
///   (neuer Wert) zählen, bei Schaltern nur der letzte.
/// * Schalter: Punkte, die den Zustand nicht ändern.
/// * Stetige Regler: der mittlere von drei Punkten, wenn er auf der Linie der beiden anderen
///   liegt (z. B. der Punkt, den das Teilen auf den Schnitt gelegt hat).
fn ausduennen(art: ReglerArt, punkte: &mut Vec<ReglerPunkt>) {
    let gleichzeitig = |a: &ReglerPunkt, b: &ReglerPunkt| (a.zeit - b.zeit).abs() < GLEICH;
    let mut v: Vec<ReglerPunkt> = Vec::with_capacity(punkte.len());
    let mut i = 0;
    while i < punkte.len() {
        let mut j = i;
        while j + 1 < punkte.len() && gleichzeitig(&punkte[i], &punkte[j + 1]) {
            j += 1;
        }
        if !art.schalter() && punkte[i].wert != punkte[j].wert {
            v.push(punkte[i]);
        }
        v.push(punkte[j]);
        i = j + 1;
    }
    if art.schalter() {
        *punkte = v;
        schalter_ohne_wiederholung(art, punkte);
        return;
    }
    let mut i = 1;
    while i + 1 < v.len() {
        let (a, b, c) = (v[i - 1], v[i], v[i + 1]);
        let auf_der_linie = if c.zeit - a.zeit < GLEICH { false } else { (a.wert as f64 + (c.wert as f64 - a.wert as f64) * (b.zeit - a.zeit) / (c.zeit - a.zeit) - b.wert as f64).abs() <= 0.5 };
        if auf_der_linie && b.zeit - a.zeit >= GLEICH && c.zeit - b.zeit >= GLEICH {
            v.remove(i);
        } else {
            i += 1;
        }
    }
    *punkte = v;
}

fn schalter_ohne_wiederholung(art: ReglerArt, punkte: &mut Vec<ReglerPunkt>) {
    let mut vor: u16 = art.grundwert();
    punkte.retain(|p| {
        let bleibt = p.wert != vor;
        vor = p.wert;
        bleibt
    });
}

/// Regler eines MIDI-Clips, wie die Engine sie spielt (Schläge ab Clip-Anfang): alle
/// Durchgänge eines Loops ausgeschrieben, der Wert am Anfang jedes Durchgangs als Punkt, am
/// Clip-Ende zurück auf den Ruhewert. Gegenstück zu `midi_noten_im_song` für das Kleben.
pub fn im_song(c: &Clip, m: &MidiClip) -> Vec<ReglerSpur> {
    let mut aus = Vec::new();
    for r in &m.regler {
        let mut quelle = r.clone();
        quelle.sortieren();
        if quelle.punkte.is_empty() {
            continue;
        }
        let ruhe = r.art.ruhe();
        let mut v: Vec<ReglerPunkt> = Vec::new();
        let mut letzter_durchgang_ende = 0.0;
        for ab in c.abschnitte() {
            let bis = ab.inhalt + (ab.ende - ab.anfang);
            // Anfang des Durchgangs: Wert, der dort gilt, sonst Ruhe
            let start = quelle.wert_bei(ab.inhalt).map(|w| r.art.begrenzen(w)).or(ruhe);
            if let Some(w) = start {
                v.push(ReglerPunkt { zeit: ab.anfang, wert: w });
            }
            // vor dem ersten Punkt gilt der Ruhewert bis genau dorthin (keine Linie zum Punkt)
            let mut vor_erstem = quelle.wert_bei(ab.inhalt).is_none() && !r.art.schalter();
            for p in quelle.punkte.iter().filter(|p| p.zeit > ab.inhalt + GLEICH && p.zeit < bis - GLEICH) {
                let zeit = ab.anfang + (p.zeit - ab.inhalt);
                if std::mem::take(&mut vor_erstem)
                    && let Some(w) = ruhe
                {
                    v.push(ReglerPunkt { zeit, wert: w });
                }
                v.push(ReglerPunkt { zeit, wert: p.wert });
            }
            // Ende des Durchgangs: bis hierhin gilt die Linie bzw. der letzte Wert
            if !r.art.schalter()
                && let Some(w) = quelle.wert_bei(bis)
            {
                v.push(ReglerPunkt { zeit: ab.ende, wert: r.art.begrenzen(w) });
            }
            letzter_durchgang_ende = ab.ende;
        }
        if let Some(w) = ruhe {
            v.push(ReglerPunkt { zeit: letzter_durchgang_ende, wert: w });
        }
        ausduennen(r.art, &mut v);
        if !v.is_empty() {
            aus.push(ReglerSpur { art: r.art, kanal: r.kanal, punkte: v });
        }
    }
    aus
}

/// Regler für einen geklebten Clip ab Schlag `anfang`: die Regler aller Clips der Gruppe, so wie
/// sie gespielt wurden; stumme Clips zählen mit, als wären sie nicht stumm (af-53,
/// `werkzeuge::KLEBEN_MIT_STUMMEN`).
pub fn kleben(gruppe: &[Clip], anfang: f64) -> Vec<ReglerSpur> {
    let mut aus: Vec<ReglerSpur> = Vec::new();
    for c in gruppe.iter().filter(|c| crate::arrangement::werkzeuge::klebt_mit(c)) {
        let ClipInhalt::Midi(m) = &c.inhalt else { continue };
        for r in im_song(c, m) {
            let d = c.position - anfang;
            let punkte = r.punkte.iter().map(|p| ReglerPunkt { zeit: p.zeit + d, wert: p.wert });
            match aus.iter_mut().find(|x| x.art == r.art && x.kanal == r.kanal) {
                Some(x) => x.punkte.extend(punkte),
                None => aus.push(ReglerSpur { art: r.art, kanal: r.kanal, punkte: punkte.collect() }),
            }
        }
    }
    for r in &mut aus {
        r.sortieren();
        let art = r.art;
        ausduennen(art, &mut r.punkte);
    }
    aus
}

// ---------------------------------------------------------------------------------------
// Punkte bearbeiten (reine Rechnung)
// ---------------------------------------------------------------------------------------

/// Punkt setzen. Liegt an der Stelle schon einer, bekommt der den Wert. Liefert den Index.
pub fn punkt_setzen(r: &mut ReglerSpur, zeit: f64, wert: u16) -> usize {
    let zeit = zeit.max(0.0);
    let wert = r.art.begrenzen(wert as f64);
    if let Some(i) = r.punkte.iter().rposition(|p| (p.zeit - zeit).abs() < GLEICH) {
        r.punkte[i].wert = wert;
        return i;
    }
    r.einfuegen(zeit, wert)
}

/// Zwei nach `zeit` sortierte Punktlisten (`ungew` und um `(dt, dw)` verschobene `gew`)
/// stabil in O(N) zusammenführen; schreibt die neuen Punkte und Auswahlindizes direkt in
/// `aus_punkte` und `aus_wahl`.
fn punkte_zusammenfuehren(
    art: ReglerArt,
    ungew: &[(usize, ReglerPunkt)],
    gew: &[(usize, ReglerPunkt)],
    dt: f64,
    dw: f64,
    aus_punkte: &mut Vec<ReglerPunkt>,
    aus_wahl: &mut Vec<usize>,
) {
    aus_punkte.clear();
    aus_punkte.reserve(ungew.len() + gew.len());
    aus_wahl.clear();
    aus_wahl.reserve(gew.len());
    let (mut ui, mut gi) = (0usize, 0usize);
    while ui < ungew.len() && gi < gew.len() {
        let (u_orig, up) = ungew[ui];
        let (g_orig, gp) = gew[gi];
        let g_verschoben = ReglerPunkt { zeit: (gp.zeit + dt).max(0.0), wert: art.begrenzen(gp.wert as f64 + dw) };
        let ord = up.zeit.total_cmp(&g_verschoben.zeit).then(u_orig.cmp(&g_orig));
        if ord.is_le() {
            aus_punkte.push(up);
            ui += 1;
        } else {
            aus_wahl.push(aus_punkte.len());
            aus_punkte.push(g_verschoben);
            gi += 1;
        }
    }
    while ui < ungew.len() {
        aus_punkte.push(ungew[ui].1);
        ui += 1;
    }
    while gi < gew.len() {
        let (_, gp) = gew[gi];
        aus_wahl.push(aus_punkte.len());
        aus_punkte.push(ReglerPunkt { zeit: (gp.zeit + dt).max(0.0), wert: art.begrenzen(gp.wert as f64 + dw) });
        gi += 1;
    }
}

/// Gewählte Punkte um `dt` Schläge und `dw` Wertstufen verschieben, ausgehend vom Stand
/// `vorher` beim Griff (über viele Bilder addiert sich nichts auf). Jeder Punkt wird für sich
/// begrenzt. Liefert die neuen Punkte (nach Zeit sortiert) und die neuen Indizes der Auswahl.
pub fn punkte_ziehen(art: ReglerArt, vorher: &[ReglerPunkt], auswahl: &[usize], dt: f64, dw: f64) -> (Vec<ReglerPunkt>, Vec<usize>) {
    let mut gew_maske = vec![false; vorher.len()];
    for &i in auswahl {
        if let Some(b) = gew_maske.get_mut(i) {
            *b = true;
        }
    }
    let sortiert = vorher.windows(2).all(|w| w[0].zeit.total_cmp(&w[1].zeit).is_le());
    if sortiert {
        let mut ungew = Vec::with_capacity(vorher.len());
        let mut gew = Vec::with_capacity(auswahl.len());
        for (i, &p) in vorher.iter().enumerate() {
            if gew_maske[i] {
                gew.push((i, p));
            } else {
                ungew.push((i, p));
            }
        }
        let mut aus_punkte = Vec::with_capacity(vorher.len());
        let mut aus_wahl = Vec::with_capacity(gew.len());
        punkte_zusammenfuehren(art, &ungew, &gew, dt, dw, &mut aus_punkte, &mut aus_wahl);
        return (aus_punkte, aus_wahl);
    }
    let mut alle: Vec<(ReglerPunkt, bool)> = vorher
        .iter()
        .enumerate()
        .map(|(i, p)| if gew_maske[i] { (ReglerPunkt { zeit: (p.zeit + dt).max(0.0), wert: art.begrenzen(p.wert as f64 + dw) }, true) } else { (*p, false) })
        .collect();
    alle.sort_by(|a, b| a.0.zeit.total_cmp(&b.0.zeit));
    let neu = alle.iter().enumerate().filter(|(_, x)| x.1).map(|(i, _)| i).collect();
    (alle.into_iter().map(|x| x.0).collect(), neu)
}

/// Punkte löschen.
pub fn punkte_loeschen(r: &mut ReglerSpur, auswahl: &[usize]) {
    if auswahl.is_empty() {
        return;
    }
    let mut weg = vec![false; r.punkte.len()];
    for &idx in auswahl {
        if let Some(b) = weg.get_mut(idx) {
            *b = true;
        }
    }
    let mut i = 0;
    r.punkte.retain(|_| {
        let loeschen = weg[i];
        i += 1;
        !loeschen
    });
}

/// Schalter: Punkte, die nichts ändern (gleicher Zustand wie davor), fallen weg.
pub fn schalter_vereinfachen(r: &mut ReglerSpur) {
    let art = r.art;
    schalter_ohne_wiederholung(art, &mut r.punkte);
}

/// Mit dem Stift von (`t0`, `w0`) nach (`t1`, `w1`) zeichnen (Schläge ab Clip-Anfang, Werte):
/// Punkte im überstrichenen Bereich werden durch die Linie ersetzt, mit Punkten an den Enden
/// und auf jedem Vielfachen von `schritt` dazwischen.
pub fn linie_zeichnen(r: &mut ReglerSpur, (t0, w0): (f64, f64), (t1, w1): (f64, f64), schritt: f64) {
    let ((ta, wa), (te, we)) = if t0 <= t1 { ((t0, w0), (t1, w1)) } else { ((t1, w1), (t0, w0)) };
    let (ta, te) = (ta.max(0.0), te.max(0.0));
    r.punkte.retain(|p| p.zeit < ta - GLEICH || p.zeit > te + GLEICH);
    let wert = |t: f64| if te - ta < GLEICH { we } else { wa + (we - wa) * (t - ta) / (te - ta) };
    // bei einem senkrechten Strich (eine Stelle) gilt der zuletzt gezeichnete Wert
    let mut neu = vec![(ta, if te - ta < GLEICH { w1 } else { wa })];
    if schritt > GLEICH {
        let mut k = (ta / schritt + 1e-9).floor() + 1.0;
        while k * schritt < te - GLEICH {
            neu.push((k * schritt, wert(k * schritt)));
            k += 1.0;
        }
    }
    if te - ta >= GLEICH {
        neu.push((te, we));
    }
    for (t, w) in neu {
        r.einfuegen(t, r.art.begrenzen(w));
    }
}

// ---------------------------------------------------------------------------------------
// Lage auf dem Bildschirm
// ---------------------------------------------------------------------------------------

/// Lage des Bereichs: Fläche der Werte, Zeitachse der Pianoroll, Inhaltsanfang des Clips.
#[derive(Clone, Copy, Debug)]
pub struct Flaeche {
    /// Fläche der Werte: oben der größte Wert, unten 0
    pub rect: Rect,
    pub achse: Zeitachse,
    /// Schlag im Song, an dem die Zeit 0 der Punkte liegt (wie bei den Noten)
    pub null: f64,
    pub art: ReglerArt,
}

impl Flaeche {
    pub fn x(&self, zeit: f64) -> f32 {
        self.rect.min.x + self.achse.x(self.null + zeit)
    }

    /// Zeit (Schläge ab Clip-Anfang) bei x.
    pub fn zeit(&self, x: f32) -> f64 {
        self.achse.schlag(x - self.rect.min.x) - self.null
    }

    pub fn y(&self, wert: u16) -> f32 {
        self.rect.max.y - self.rect.height() * wert.min(self.art.max()) as f32 / self.art.max() as f32
    }

    /// Wert bei y ohne Begrenzung (für Differenzen beim Ziehen).
    pub fn wert_roh(&self, y: f32) -> f64 {
        ((self.rect.max.y - y) / self.rect.height().max(1.0)) as f64 * self.art.max() as f64
    }

    /// Wert bei y, begrenzt; Schalter: obere Hälfte an, untere aus.
    pub fn wert(&self, y: f32) -> u16 {
        self.art.begrenzen(self.wert_roh(y))
    }

    pub fn pos(&self, p: &ReglerPunkt) -> Pos2 {
        pos2(self.x(p.zeit), self.y(p.wert))
    }

    /// Punkt unter `m`: der nächste innerhalb von [`TREFFER_PX`], bei Gleichstand ein gewählter.
    pub fn treffer(&self, punkte: &[ReglerPunkt], auswahl: &[usize], m: Pos2) -> Option<usize> {
        let min_t = self.zeit(m.x - TREFFER_PX - 1.0);
        let max_t = self.zeit(m.x + TREFFER_PX + 1.0);
        let lo = punkte.partition_point(|p| p.zeit < min_t);
        let hi = punkte.partition_point(|p| p.zeit <= max_t);
        let mut kandidaten: Vec<(usize, f32)> = Vec::new();
        for (offset, p) in punkte[lo..hi].iter().enumerate() {
            let q = self.pos(p);
            let (dx, dy) = ((q.x - m.x).abs(), (q.y - m.y).abs());
            if dx > TREFFER_PX || dy > TREFFER_PX {
                continue;
            }
            kandidaten.push((lo + offset, dx + dy));
        }
        if kandidaten.is_empty() {
            return None;
        }
        if kandidaten.len() == 1 {
            return Some(kandidaten[0].0);
        }
        let gew_fenster = if !auswahl.is_empty() && hi > lo && kandidaten.len().saturating_mul(auswahl.len()) > (hi - lo) + auswahl.len() {
            let mut m = vec![false; hi - lo];
            for &idx in auswahl {
                if idx >= lo && idx < hi {
                    m[idx - lo] = true;
                }
            }
            Some(m)
        } else {
            None
        };
        let mut best: Option<(usize, f32, bool)> = None;
        for (i, d) in kandidaten {
            let gew = if auswahl.is_empty() {
                false
            } else if let Some(ref m) = gew_fenster {
                m[i - lo]
            } else {
                auswahl.contains(&i)
            };
            if best.is_none_or(|(_, bd, bg)| d < bd - 0.5 || ((d - bd).abs() <= 0.5 && gew && !bg)) {
                best = Some((i, d, gew));
            }
        }
        best.map(|b| b.0)
    }
}

/// Beschriftung der Skala links: oben, Mitte, unten.
pub fn skala_texte(art: ReglerArt) -> [String; 3] {
    if art.schalter() {
        ["an".into(), String::new(), "aus".into()]
    } else {
        let mitte = if art == ReglerArt::Pitchbend { osynth_modell::PITCHBEND_MITTE } else { 64 };
        [art.wert_text(art.max()), art.wert_text(mitte), art.wert_text(0)]
    }
}

// ---------------------------------------------------------------------------------------
// Zeichnung
// ---------------------------------------------------------------------------------------

/// Was [`malen`] braucht.
pub struct Bild<'a> {
    pub pa: &'a Painter,
    pub ppp: f32,
    /// Spalte links (wo sonst 127/64/1 steht)
    pub skala: Rect,
    /// ganzer Bereich rechts davon (Hintergrund und Raster sind schon gezeichnet)
    pub bereich: Rect,
    pub fl: Flaeche,
    /// Länge des Inhalts (ein Durchgang) in Schlägen
    pub clip_len: f64,
    pub farbe: Color32,
}

/// Skala und Verlauf zeichnen. `spur` = die Punkte, `None` oder leer = noch keine.
pub fn malen(b: &Bild, spur: Option<&ReglerSpur>, z: &Zustand) {
    let (pa, fl, art) = (b.pa, &b.fl, b.fl.art);
    // Skala
    let [oben, mitte, unten] = skala_texte(art);
    let x = b.skala.max.x - theme::abstand::S;
    pa.text(pos2(x, fl.rect.min.y - theme::abstand::XXS), Align2::RIGHT_TOP, oben, theme::schrift(theme::FS_KLEIN), theme::t_3());
    pa.text(pos2(x, fl.rect.center().y), Align2::RIGHT_CENTER, mitte, theme::schrift(theme::FS_KLEIN), theme::t_3());
    pa.text(pos2(x, fl.rect.max.y + theme::abstand::XXS), Align2::RIGHT_BOTTOM, unten, theme::schrift(theme::FS_KLEIN), theme::t_3());

    let sp = pa.with_clip_rect(b.bereich);
    // Mittellinie beim Pitchbend
    if art == ReglerArt::Pitchbend {
        ml::hstrich(&sp, b.bereich.min.x, b.bereich.max.x, fl.y(osynth_modell::PITCHBEND_MITTE), theme::ctl());
    }
    let leer: &[ReglerPunkt] = &[];
    let punkte = spur.map(|s| s.punkte.as_slice()).unwrap_or(leer);
    let (xa, xe) = (fl.x(0.0), fl.x(b.clip_len));
    let (links, rechts) = (b.bereich.min.x - 20.0, b.bereich.max.x + 20.0);
    let links_t = fl.zeit(links);
    let rechts_t = fl.zeit(rechts);
    let first_in = punkte.partition_point(|p| p.zeit < links_t);
    let last_in = punkte.partition_point(|p| p.zeit <= rechts_t);
    let ruhe_farbe = b.farbe.gamma_multiply(0.45);
    // Ruhewert, solange kein Punkt gilt: feine Linie über den Clip
    let erster_x = punkte.first().map(|p| fl.x(p.zeit)).unwrap_or(xe);
    if let Some(r) = art.ruhe()
        && erster_x > xa
        && !art.schalter()
    {
        ml::hstrich(&sp, xa.max(links), erster_x.min(xe).min(rechts), fl.y(r), ruhe_farbe);
    }
    if art.schalter() {
        // Blöcke von „an“ bis „aus“ (bzw. Clip-Ende), wie die Balken der Anschlag-Spur
        ml::hstrich(&sp, xa.max(links), xe.min(rechts), fl.rect.max.y - 1.0, ruhe_farbe);
        let start = if first_in > 0 && punkte[first_in - 1].wert >= 64 { first_in - 1 } else { first_in };
        let mut naechstes_aus = start;
        for (offset, p) in punkte[start..last_in].iter().enumerate() {
            let i = start + offset;
            if p.wert < 64 {
                continue;
            }
            if naechstes_aus <= i {
                naechstes_aus = i + 1;
                while naechstes_aus < punkte.len() && punkte[naechstes_aus].wert >= 64 {
                    naechstes_aus += 1;
                }
            }
            let bis = punkte.get(naechstes_aus).map(|q| fl.x(q.zeit)).unwrap_or(xe);
            let (x0, x1) = (fl.x(p.zeit).max(links), bis.min(rechts));
            if x1 <= x0 {
                continue;
            }
            let r = ml::px_rect(Rect::from_min_max(pos2(x0, fl.rect.min.y), pos2(x1, fl.rect.max.y)), b.ppp);
            sp.rect_filled(r, 0.0, b.farbe.gamma_multiply(0.55));
            sp.rect_filled(Rect::from_min_size(r.min, vec2(r.width(), 2.0)), 0.0, b.farbe);
        }
    } else if !punkte.is_empty() && last_in > 0 {
        // Linienzug nur über den sichtbaren Bereich (mit 1 Nachbarpunkt links/rechts und exakter Kanten-Interpolation)
        let mut weg: Vec<Pos2> = Vec::new();
        if first_in == punkte.len() {
            // Alle Punkte liegen links des Sichtbereichs: hinter dem letzten waagrecht bis Clip-Ende
            if xe > links {
                let y = fl.y(punkte[punkte.len() - 1].wert);
                weg.push(pos2(links, y));
                weg.push(pos2(xe.min(rechts), y));
            }
        } else {
            let start = first_in.saturating_sub(1);
            let end = (last_in + 1).min(punkte.len());
            let ausschnitt = &punkte[start..end];
            weg.reserve(ausschnitt.len() + 2);
            for (k, p) in ausschnitt.iter().enumerate() {
                let q = fl.pos(p);
                if k == 0 && q.x < links {
                    if let Some(nach) = ausschnitt.get(1) {
                        let qn = fl.pos(nach);
                        if qn.x > links && nach.zeit > p.zeit {
                            let t = ((links_t - p.zeit) / (nach.zeit - p.zeit)).clamp(0.0, 1.0);
                            let w = p.wert as f64 + (nach.wert as f64 - p.wert as f64) * t;
                            let y = fl.rect.max.y - fl.rect.height() * (w as f32) / fl.art.max() as f32;
                            weg.push(pos2(links, y));
                            continue;
                        }
                    }
                }
                if k + 1 == ausschnitt.len() && q.x > rechts {
                    if let Some(vor) = k.checked_sub(1).and_then(|j| ausschnitt.get(j)) {
                        if p.zeit > vor.zeit {
                            let t = ((rechts_t - vor.zeit) / (p.zeit - vor.zeit)).clamp(0.0, 1.0);
                            let w = vor.wert as f64 + (p.wert as f64 - vor.wert as f64) * t;
                            let y = fl.rect.max.y - fl.rect.height() * (w as f32) / fl.art.max() as f32;
                            weg.push(pos2(rechts, y));
                            continue;
                        }
                    }
                }
                weg.push(q);
            }
            if end == punkte.len()
                && let Some(&letzter) = weg.last()
                && xe > letzter.x
                && letzter.x < rechts
            {
                weg.push(pos2(xe.min(rechts), letzter.y));
            }
        }
        // Fläche zwischen Linie und Grundlinie (Pitchbend: Mitte, sonst unten), ohne Kantenglättung
        if weg.len() >= 2 {
            let basis = if art == ReglerArt::Pitchbend { fl.y(osynth_modell::PITCHBEND_MITTE) } else { fl.rect.max.y };
            let fuellung = b.farbe.gamma_multiply(0.22);
            let mut mesh = egui::Mesh::default();
            mesh.vertices.reserve(weg.len() * 6);
            let mut dreieck = |a: Pos2, b_: Pos2, c: Pos2| {
                let i = mesh.vertices.len() as u32;
                mesh.colored_vertex(a, fuellung);
                mesh.colored_vertex(b_, fuellung);
                mesh.colored_vertex(c, fuellung);
                mesh.add_triangle(i, i + 1, i + 2);
            };
            for w in weg.windows(2) {
                let (p, q) = (w[0], w[1]);
                if q.x < links || p.x > rechts || q.x - p.x < 0.01 {
                    continue;
                }
                let (dp, dq) = (p.y - basis, q.y - basis);
                if dp * dq < 0.0 {
                    // Linie kreuzt die Grundlinie: zwei Dreiecke
                    let k = pos2(p.x + (q.x - p.x) * dp / (dp - dq), basis);
                    dreieck(p, k, pos2(p.x, basis));
                    dreieck(k, q, pos2(q.x, basis));
                } else {
                    dreieck(p, q, pos2(q.x, basis));
                    dreieck(p, pos2(q.x, basis), pos2(p.x, basis));
                }
            }
            sp.add(Shape::mesh(mesh));
            sp.add(Shape::line(weg, Stroke::new(1.5, b.farbe)));
        }
    }
    // Punkte: nur sichtbarer Zeitbereich + O(1)-Auswahlmaske; bei dichten Folgen nur jeden, der Platz hat
    let gew_fenster = if last_in > first_in && z.auswahl.len() > 8 {
        let mut m = vec![false; last_in - first_in];
        for &idx in &z.auswahl {
            if idx >= first_in && idx < last_in {
                m[idx - first_in] = true;
            }
        }
        Some(m)
    } else {
        None
    };
    let punkt_rand = theme::strich(b.ppp, theme::well());
    let farbe_hover = schattieren(b.farbe, 0.6);
    let farbe_norm = schattieren(b.farbe, 0.35);
    let mut letzter_x = f32::MIN;
    for (offset, p) in punkte[first_in..last_in].iter().enumerate() {
        let i = first_in + offset;
        let q = fl.pos(p);
        if q.x < links || q.x > rechts {
            continue;
        }
        let gew = match &gew_fenster {
            Some(m) => m[offset],
            None => z.auswahl.contains(&i),
        };
        let schwebt = z.schwebend == Some(i);
        if !gew && !schwebt && q.x - letzter_x < 5.0 {
            continue;
        }
        letzter_x = q.x;
        let ausserhalb = p.zeit < -GLEICH || p.zeit > b.clip_len + GLEICH;
        let (radius, fl_farbe) = match (gew, schwebt) {
            (true, _) => (3.5, theme::WEISS),
            (false, true) => (3.5, farbe_hover),
            _ => (3.0, farbe_norm),
        };
        let fl_farbe = if ausserhalb { fl_farbe.gamma_multiply(0.4) } else { fl_farbe };
        sp.circle(q, radius, fl_farbe, punkt_rand);
    }
    // außerhalb des Clips abdunkeln wie im Notengitter
    let dunkel = theme::deckend(theme::SCHWARZ, 0.27);
    if xa > b.bereich.min.x {
        sp.rect_filled(Rect::from_min_max(b.bereich.min, pos2(xa, b.bereich.max.y)), 0.0, dunkel);
    }
    if xe < b.bereich.max.x {
        sp.rect_filled(Rect::from_min_max(pos2(xe, b.bereich.min.y), b.bereich.max), 0.0, dunkel);
    }
    // Gummiband
    if let Some(Ziehen::Gummiband { start, jetzt, .. }) = &z.ziehen {
        let g = Rect::from_two_pos(*start, *jetzt);
        sp.rect_filled(g, 0.0, theme::deckend(theme::WEISS, 0.06));
        sp.rect_stroke(g, 0.0, theme::strich(b.ppp, theme::deckend(theme::WEISS, 0.35)), StrokeKind::Inside);
    }
}

// ---------------------------------------------------------------------------------------
// Auswahl des Bereichs (Aufklappfeld)
// ---------------------------------------------------------------------------------------

/// Tooltip und Name des Pfeils am Knopf in der Editor-Leiste.
pub const MENUE_TIPP: &str = "Bereich wählen: Anschlag, Pitchbend, Modulation, Sustain, weitere CCs";

/// Inhalt des Aufklappfelds. `vorhanden` = Regler mit Punkten im Clip (stehen zuerst).
/// Liefert true, wenn etwas gewählt wurde (dann schließt das Feld).
pub fn menue(ui: &mut egui::Ui, z: &mut Zustand, vorhanden: &[ReglerArt]) -> bool {
    ui.set_width(240.0);
    let haken = |an: bool| if an { ml::HAKEN } else { "" };
    let mut gewaehlt = None;
    if z.menue_alle {
        // alle Controller, zum Blättern
        if ml::menue_eintrag(ui, "‹ Zurück", "", true).clicked() {
            z.menue_alle = false;
        }
        ml::menue_trenner(ui);
        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
            for nr in 0..120u8 {
                let art = ReglerArt::Cc(nr);
                if ml::menue_eintrag(ui, &art.name_lang(), haken(z.wahl == Wahl::Regler(art)), true).clicked() {
                    gewaehlt = Some(Wahl::Regler(art));
                }
            }
        });
    } else {
        if ml::menue_eintrag(ui, "Anschlag", haken(z.wahl == Wahl::Anschlag), true).clicked() {
            gewaehlt = Some(Wahl::Anschlag);
        }
        let mut eintrag = |ui: &mut egui::Ui, art: ReglerArt| {
            if ml::menue_eintrag(ui, &art.name_lang(), haken(z.wahl == Wahl::Regler(art)), true).clicked() {
                gewaehlt = Some(Wahl::Regler(art));
            }
        };
        if !vorhanden.is_empty() {
            ml::menue_trenner(ui);
            ml::menue_titel(ui, "Im Clip");
            for &art in vorhanden {
                eintrag(ui, art);
            }
        }
        let uebrige: Vec<ReglerArt> = ReglerArt::STANDARD.iter().copied().filter(|a| !vorhanden.contains(a)).collect();
        if !uebrige.is_empty() {
            ml::menue_trenner(ui);
            ml::menue_titel(ui, "Regler");
            for art in uebrige {
                eintrag(ui, art);
            }
        }
        ml::menue_trenner(ui);
        if ml::menue_eintrag(ui, "Weitere CCs …", "", true).clicked() {
            z.menue_alle = true;
        }
    }
    if let Some(w) = gewaehlt {
        z.waehlen(w);
        z.menue_alle = false;
        return true;
    }
    false
}

// ---------------------------------------------------------------------------------------
// Zustand und Bedienung
// ---------------------------------------------------------------------------------------

#[derive(Clone, Debug)]
enum Ziehen {
    /// gewählte Punkte verschieben; einmalig beim Griff in gewählte/ungewählte getrennt
    Punkte {
        start: Pos2,
        vorher_len: usize,
        ungew: Vec<(usize, ReglerPunkt)>,
        gew: Vec<(usize, ReglerPunkt)>,
        griff: ReglerPunkt,
        sortiert: bool,
        dt_min: f64,
        dt_max: f64,
        hat_ueberholt: bool,
    },
    /// Stift: letzte Stelle (Zeit, Wert)
    Stift { letzter: (f64, f64) },
    Gummiband { start: Pos2, jetzt: Pos2, vorher: Vec<usize>, vorher_set: HashSet<usize> },
}

/// Kopierte Punkte.
#[derive(Clone, Debug, PartialEq)]
struct Ablage {
    art: ReglerArt,
    /// Zeiten ab dem ersten kopierten Punkt
    punkte: Vec<ReglerPunkt>,
    /// Abstand des ersten Punkts zur ersten mitkopierten Note (0 ohne Noten)
    versatz: f64,
}

/// Zustand des Regler-Bereichs in der Pianoroll.
#[derive(Default)]
pub struct Zustand {
    pub wahl: Wahl,
    /// gewählte Punkte der gezeigten Regler-Spur (Indizes)
    pub auswahl: Vec<usize>,
    ziehen: Option<Ziehen>,
    ablage: Option<Ablage>,
    menue_alle: bool,
    schwebend: Option<usize>,
    /// Clip, für den die Auswahl gilt
    clip: Option<String>,
}

impl Zustand {
    /// Bereich umschalten; die Auswahl gilt nur für den gezeigten Regler.
    pub fn waehlen(&mut self, w: Wahl) {
        if self.wahl != w {
            self.wahl = w;
            self.auswahl.clear();
            self.ziehen = None;
            self.schwebend = None;
        }
    }

    /// Wird gerade gezogen oder gezeichnet?
    pub fn zieht(&self) -> bool {
        self.ziehen.is_some()
    }

    /// Klick oder Zug im Notengitter ohne Umschalt: Die Punkte sind nicht mehr gewählt (sonst
    /// löschte Entf nach einem Klick auf eine Note auch Punkte).
    pub fn gitter_klick(&mut self, resp: &egui::Response, mods: &egui::Modifiers) {
        if !mods.shift && (resp.clicked() || resp.drag_started_by(PointerButton::Primary)) {
            self.auswahl.clear();
        }
    }

    fn punkte<'a>(&self, m: &'a MidiClip) -> &'a [ReglerPunkt] {
        self.wahl.art().and_then(|a| m.regler_spur(a)).map(|r| r.punkte.as_slice()).unwrap_or(&[])
    }

    /// Maus im Bereich. `stift` = Stift-Werkzeug, `fang` = Rasterschritt (`None` = frei),
    /// `noten_auswahl` = Auswahl der Noten (ein Klick auf einen Punkt ohne Umschalt hebt sie auf).
    #[allow(clippy::too_many_arguments)]
    pub fn bedienen(&mut self, ui: &mut egui::Ui, bereich: Rect, fl: &Flaeche, clip_id: &str, m: &mut MidiClip, stift: bool, fang: Option<f64>, noten_auswahl: &mut Vec<usize>) {
        let art = fl.art;
        if self.clip.as_deref() != Some(clip_id) {
            self.clip = Some(clip_id.to_string());
            self.auswahl.clear();
            self.ziehen = None;
        }
        let anzahl = self.punkte(m).len();
        self.auswahl.retain(|&i| i < anzahl);
        let resp = ui.interact(bereich, Id::unique("roll-regler-spur"), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Regler-Spur"));
        let mods = ui.input(|i| i.modifiers);
        let frei = crate::raster::einrasten_aus(&mods);
        let rast = |t: f64| match fang {
            Some(q) if !frei => ((t / q).round() * q).max(0.0),
            _ => t.max(0.0),
        };
        // Schrittweite des Stifts: Raster, ohne Raster alle 4 Punkte
        let stift_schritt = match fang {
            Some(q) if !frei => q,
            _ => 4.0 / fl.achse.px_pro_schlag,
        };
        self.schwebend = None;
        if let Some(p) = resp.hover_pos()
            && self.ziehen.is_none()
        {
            self.schwebend = fl.treffer(self.punkte(m), &self.auswahl, p);
            if stift {
                ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
            } else if self.schwebend.is_some() {
                ui.ctx().set_cursor_icon(CursorIcon::Grab);
            }
        }
        // ---- Druck
        let druck = ui.input(|i| i.pointer.press_origin());
        if (resp.drag_started_by(PointerButton::Primary) || resp.clicked())
            && self.ziehen.is_none()
            && let Some(p) = druck.or(resp.interact_pointer_pos())
        {
            let hit = fl.treffer(self.punkte(m), &self.auswahl, p);
            if stift {
                let (t, w) = (rast(fl.zeit(p.x)), fl.wert(p.y));
                let i = punkt_setzen(m.regler_spur_mut(art), t, w);
                self.auswahl = vec![i];
                noten_auswahl.clear();
                self.ziehen = Some(Ziehen::Stift { letzter: (t, w as f64) });
            } else if let Some(i) = hit {
                if mods.shift && resp.clicked() {
                    match self.auswahl.iter().position(|&x| x == i) {
                        Some(k) => {
                            self.auswahl.remove(k);
                        }
                        None => self.auswahl.push(i),
                    }
                } else if !self.auswahl.contains(&i) {
                    if !mods.shift {
                        self.auswahl.clear();
                        noten_auswahl.clear();
                    }
                    self.auswahl.push(i);
                } else if resp.clicked() && !mods.shift {
                    self.auswahl = vec![i];
                    noten_auswahl.clear();
                }
                let pts = self.punkte(m);
                let mut gew_maske = vec![false; pts.len()];
                for &idx in &self.auswahl {
                    if let Some(b) = gew_maske.get_mut(idx) {
                        *b = true;
                    }
                }
                let sortiert = pts.windows(2).all(|w| w[0].zeit.total_cmp(&w[1].zeit).is_le());
                let mut ungew = Vec::with_capacity(pts.len().saturating_sub(self.auswahl.len()));
                let mut gew = Vec::with_capacity(self.auswahl.len());
                let mut dt_min = f64::NEG_INFINITY;
                let mut dt_max = f64::INFINITY;
                let mut prev_ungew: Option<f64> = None;
                for (idx, &q) in pts.iter().enumerate() {
                    if gew_maske[idx] {
                        if let Some(v) = prev_ungew
                            && v > 0.0
                        {
                            dt_min = dt_min.max(v - q.zeit);
                        }
                        gew.push((idx, q));
                    } else {
                        prev_ungew = Some(q.zeit);
                        ungew.push((idx, q));
                    }
                }
                let mut next_ungew: Option<f64> = None;
                for (idx, &q) in pts.iter().enumerate().rev() {
                    if !gew_maske[idx] {
                        next_ungew = Some(q.zeit);
                    } else if let Some(nach) = next_ungew {
                        if nach < 0.0 {
                            dt_max = f64::NEG_INFINITY;
                        } else {
                            dt_max = dt_max.min(nach - q.zeit);
                        }
                    }
                }
                if let Some(&griff) = pts.get(i) {
                    self.ziehen = Some(Ziehen::Punkte {
                        start: p,
                        vorher_len: pts.len(),
                        ungew,
                        gew,
                        griff,
                        sortiert,
                        dt_min,
                        dt_max,
                        hat_ueberholt: false,
                    });
                }
            } else if resp.clicked() {
                // Klick ins Leere setzt einen Punkt (wie bei der Automation)
                if !mods.shift {
                    let i = punkt_setzen(m.regler_spur_mut(art), rast(fl.zeit(p.x)), fl.wert(p.y));
                    self.auswahl = vec![i];
                    noten_auswahl.clear();
                }
            } else {
                let vorher = if mods.shift { self.auswahl.clone() } else { Vec::new() };
                let vorher_set: HashSet<usize> = vorher.iter().copied().collect();
                self.ziehen = Some(Ziehen::Gummiband { start: p, jetzt: p, vorher, vorher_set });
            }
        }
        // ---- Ziehen
        let mut tipp: Option<u16> = None;
        if (resp.dragged() || resp.clicked() || resp.drag_stopped())
            && let Some(p) = resp.interact_pointer_pos().or(ui.ctx().pointer_latest_pos())
        {
            match &mut self.ziehen {
                Some(Ziehen::Punkte { start, vorher_len, ungew, gew, griff, sortiert, dt_min, dt_max, hat_ueberholt }) if resp.dragged() || resp.drag_stopped() => {
                    let dt = rast(griff.zeit + fl.zeit(p.x) - fl.zeit(start.x)) - griff.zeit;
                    let dw = fl.wert_roh(p.y) - fl.wert_roh(start.y);
                    tipp = Some(art.begrenzen(griff.wert as f64 + dw));
                    let spur = m.regler_spur_mut(art);
                    if *sortiert && !*hat_ueberholt && dt >= *dt_min && dt <= *dt_max && spur.punkte.len() == *vorher_len {
                        // Kein Überholen von Nachbarn: O(M) In-Place-Update ohne Allokation
                        for &(idx, gp) in gew.iter() {
                            if let Some(ziel) = spur.punkte.get_mut(idx) {
                                ziel.zeit = (gp.zeit + dt).max(0.0);
                                ziel.wert = art.begrenzen(gp.wert as f64 + dw);
                            }
                        }
                    } else if *sortiert {
                        *hat_ueberholt = true;
                        punkte_zusammenfuehren(art, ungew, gew, dt, dw, &mut spur.punkte, &mut self.auswahl);
                    } else {
                        *hat_ueberholt = true;
                        let mut alle: Vec<(ReglerPunkt, bool)> = Vec::with_capacity(ungew.len() + gew.len());
                        alle.extend(ungew.iter().map(|&(_, q)| (q, false)));
                        alle.extend(gew.iter().map(|&(_, q)| (ReglerPunkt { zeit: (q.zeit + dt).max(0.0), wert: art.begrenzen(q.wert as f64 + dw) }, true)));
                        alle.sort_by(|a, b| a.0.zeit.total_cmp(&b.0.zeit));
                        self.auswahl = alle.iter().enumerate().filter(|(_, x)| x.1).map(|(i, _)| i).collect();
                        spur.punkte = alle.into_iter().map(|x| x.0).collect();
                    }
                }
                Some(Ziehen::Stift { letzter }) => {
                    let jetzt = (rast(fl.zeit(p.x)), fl.wert(p.y) as f64);
                    if jetzt != *letzter {
                        linie_zeichnen(m.regler_spur_mut(art), *letzter, jetzt, stift_schritt);
                        *letzter = jetzt;
                    }
                    tipp = Some(jetzt.1 as u16);
                    let r = m.regler_spur_mut(art);
                    self.auswahl = r.punkte.iter().rposition(|q| (q.zeit - jetzt.0).abs() < GLEICH).into_iter().collect();
                }
                Some(Ziehen::Gummiband { start, jetzt, vorher, vorher_set }) => {
                    *jetzt = p;
                    let g = Rect::from_two_pos(*start, p);
                    self.auswahl.clear();
                    self.auswahl.extend_from_slice(vorher);
                    let punkte = self.wahl.art().and_then(|a| m.regler_spur(a)).map(|r| r.punkte.as_slice()).unwrap_or(&[]);
                    let min_t = fl.zeit(g.min.x - 1.0);
                    let max_t = fl.zeit(g.max.x + 1.0);
                    let lo = punkte.partition_point(|q| q.zeit < min_t);
                    let hi = punkte.partition_point(|q| q.zeit <= max_t);
                    for (offset, q) in punkte[lo..hi].iter().enumerate() {
                        let i = lo + offset;
                        if g.contains(fl.pos(q)) && !vorher_set.contains(&i) {
                            self.auswahl.push(i);
                        }
                    }
                }
                _ => {}
            }
        }
        if let Some(w) = tipp {
            let text = format!("{} {}", art.name(), art.wert_text(w));
            egui::Tooltip::always_open(ui.ctx().clone(), ui.layer_id(), Id::unique("roll-regler-tipp"), egui::PopupAnchor::Pointer).show(|ui| {
                ui.label(text);
            });
        }
        // ---- Loslassen
        if resp.drag_stopped() || resp.clicked() {
            if matches!(self.ziehen, Some(Ziehen::Stift { .. })) && art.schalter() {
                schalter_vereinfachen(m.regler_spur_mut(art));
                self.auswahl.clear();
            }
            self.ziehen = None;
        }
        // Doppelklick auf einen Punkt löscht ihn
        if resp.double_clicked()
            && !stift
            && let Some(p) = resp.interact_pointer_pos()
            && let Some(i) = fl.treffer(self.punkte(m), &self.auswahl, p)
        {
            punkte_loeschen(m.regler_spur_mut(art), &[i]);
            self.auswahl.clear();
        }
        if self.ziehen.is_none() {
            m.regler_aufraeumen();
        }
        let anzahl = self.punkte(m).len();
        self.auswahl.retain(|&i| i < anzahl);
    }

    /// Spanne der gewählten Noten (`a`, `e`) um die gewählten Punkte erweitern (Duplizieren).
    pub fn spanne(&self, m: &MidiClip, a: f64, e: f64) -> (f64, f64) {
        let p = self.punkte(m);
        self.auswahl.iter().filter_map(|&i| p.get(i)).fold((a, e), |(a, e), q| (a.min(q.zeit), e.max(q.zeit)))
    }

    /// Gewählte Punkte um `d` Schläge versetzt verdoppeln; die Kopien sind danach gewählt.
    pub fn duplizieren(&mut self, m: &mut MidiClip, d: f64) {
        let Some(art) = self.wahl.art() else { return };
        let mut kopien: Vec<ReglerPunkt> = self.auswahl.iter().filter_map(|&i| self.punkte(m).get(i).copied()).collect();
        if kopien.is_empty() {
            return;
        }
        // aufsteigend einfügen: Jede Kopie landet hinter den früheren, deren Indizes bleiben
        kopien.sort_by(|a, b| a.zeit.total_cmp(&b.zeit));
        let r = m.regler_spur_mut(art);
        self.auswahl = kopien.iter().map(|p| r.einfuegen(p.zeit + d, p.wert)).collect();
    }

    /// Gewählte Punkte in die Ablage legen. `noten_anfang` = Anfang der ersten mitkopierten
    /// Note. Ohne gewählte Punkte ist die Ablage danach leer.
    pub fn kopieren(&mut self, m: &MidiClip, noten_anfang: Option<f64>) -> bool {
        self.ablage = None;
        let Some(art) = self.wahl.art() else { return false };
        let p = self.punkte(m);
        let mut punkte: Vec<ReglerPunkt> = self.auswahl.iter().filter_map(|&i| p.get(i).copied()).collect();
        if punkte.is_empty() {
            return false;
        }
        punkte.sort_by(|a, b| a.zeit.total_cmp(&b.zeit));
        let a = punkte[0].zeit;
        for q in &mut punkte {
            q.zeit -= a;
        }
        self.ablage = Some(Ablage { art, punkte, versatz: noten_anfang.map(|n| a - n).unwrap_or(0.0) });
        true
    }

    /// Kopieren und löschen (Strg+X). Liefert true, wenn Punkte ausgeschnitten wurden.
    pub fn ausschneiden(&mut self, m: &mut MidiClip, noten_anfang: Option<f64>) -> bool {
        if !self.kopieren(m, noten_anfang) {
            return false;
        }
        self.loeschen(m);
        true
    }

    fn loeschen(&mut self, m: &mut MidiClip) {
        if let Some(art) = self.wahl.art()
            && !self.auswahl.is_empty()
        {
            punkte_loeschen(m.regler_spur_mut(art), &self.auswahl);
            m.regler_aufraeumen();
        }
        self.auswahl.clear();
    }

    /// Ablage bei `ziel` (Schläge ab Clip-Anfang, dort landet die erste Note bzw. der erste
    /// Punkt) einfügen. Vorhandene Punkte im überdeckten Bereich werden ersetzt.
    pub fn einfuegen(&mut self, m: &mut MidiClip, ziel: f64) {
        let Some(ab) = self.ablage.clone() else { return };
        let anfang = (ziel + ab.versatz).max(0.0);
        let ende = anfang + ab.punkte.last().map(|p| p.zeit).unwrap_or(0.0);
        let r = m.regler_spur_mut(ab.art);
        r.punkte.retain(|p| p.zeit < anfang - GLEICH || p.zeit > ende + GLEICH);
        for p in &ab.punkte {
            r.einfuegen(anfang + p.zeit, p.wert);
        }
        if self.wahl == Wahl::Regler(ab.art) {
            self.auswahl = r.punkte.iter().enumerate().filter(|(_, p)| p.zeit >= anfang - GLEICH && p.zeit <= ende + GLEICH).map(|(i, _)| i).collect();
        }
    }

    /// Tastenkürzel der Pianoroll für die Punkte (läuft vor der Behandlung der Noten).
    /// `noten` = gewählte Noten als (Index, Anfang); `ziel` = Einfügestelle ab Clip-Anfang.
    pub fn taste(&mut self, t: Taste, m: &mut MidiClip, noten: &[f64], schritt: f64, ziel: f64) {
        let noten_anfang = noten.iter().copied().min_by(f64::total_cmp);
        match t {
            Taste::Loeschen => self.loeschen(m),
            Taste::AllesAuswaehlen => self.auswahl = (0..self.punkte(m).len()).collect(),
            Taste::Abbrechen => self.auswahl.clear(),
            Taste::Kopieren => {
                self.kopieren(m, noten_anfang);
            }
            Taste::Einfuegen => self.einfuegen(m, ziel),
            Taste::Links | Taste::Rechts => {
                if let Some(art) = self.wahl.art()
                    && !self.auswahl.is_empty()
                {
                    let d = if t == Taste::Links { -schritt } else { schritt };
                    let (neu, wahl) = punkte_ziehen(art, self.punkte(m), &self.auswahl, d, 0.0);
                    m.regler_spur_mut(art).punkte = neu;
                    self.auswahl = wahl;
                }
            }
            // mit Noten zusammen verdoppelt die Pianoroll (gemeinsamer Abstand)
            Taste::Duplizieren if noten.is_empty() => {
                let (a, e) = self.spanne(m, f64::MAX, f64::MIN);
                if a < f64::MAX {
                    let d = (((e - a) / schritt).ceil() * schritt).max(schritt);
                    self.duplizieren(m, d);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use osynth_modell::{Note, Projekt, Schleife, SpurArt};

    fn spur(art: ReglerArt, punkte: &[(f64, u16)]) -> ReglerSpur {
        ReglerSpur { art, kanal: 0, punkte: punkte.iter().map(|&(zeit, wert)| ReglerPunkt { zeit, wert }).collect() }
    }

    fn werte(r: &ReglerSpur) -> Vec<(f64, u16)> {
        r.punkte.iter().map(|p| (p.zeit, p.wert)).collect()
    }

    fn clip(position: f64, laenge: f64, regler: Vec<ReglerSpur>) -> Clip {
        let mut p = Projekt::neu("T", 120.0);
        p.spur_hinzufuegen("M", SpurArt::Midi).clip_hinzufuegen("C", position, laenge, ClipInhalt::Midi(MidiClip { noten: Vec::new(), regler, ..Default::default() })).clone()
    }

    fn midi(c: &Clip) -> &MidiClip {
        match &c.inhalt {
            ClipInhalt::Midi(m) => m,
            _ => unreachable!(),
        }
    }

    /// Wert des Reglers im Song (Schläge ab Clip-Anfang), wie die Engine ihn spielt.
    fn gespielt(c: &Clip, art: ReglerArt, t: f64) -> Option<f64> {
        let Some(r) = midi(c).regler_spur(art) else { return art.ruhe().map(|w| w as f64) };
        if t < 0.0 || t >= c.laenge {
            return art.ruhe().map(|w| w as f64);
        }
        r.wert_bei(c.inhalt_bei(t)).or(art.ruhe().map(|w| w as f64))
    }

    #[test]
    fn teilen_behaelt_den_klang() {
        // Pitchbend-Linie über den Schnitt, Pedal über den Schnitt, CC 74 nur links
        let regler = vec![
            spur(ReglerArt::Pitchbend, &[(0.0, 8192), (4.0, 12192)]),
            spur(ReglerArt::SUSTAIN, &[(1.0, 127), (3.0, 0)]),
            spur(ReglerArt::Cc(74), &[(0.5, 90)]),
            spur(ReglerArt::MODULATION, &[(3.5, 50)]),
        ];
        let ganz = clip(0.0, 4.0, regler);
        let mut l = midi(&ganz).clone();
        let mut r = l.clone();
        teilen(&mut l, &mut r, 2.0);
        assert_eq!(werte(l.regler_spur(ReglerArt::Pitchbend).unwrap()), vec![(0.0, 8192), (2.0, 10192)], "links endet die Linie auf dem Schnitt");
        assert_eq!(werte(r.regler_spur(ReglerArt::Pitchbend).unwrap()), vec![(0.0, 10192), (2.0, 12192)], "rechts beginnt sie dort");
        assert_eq!(werte(l.regler_spur(ReglerArt::SUSTAIN).unwrap()), vec![(1.0, 127)]);
        assert_eq!(werte(r.regler_spur(ReglerArt::SUSTAIN).unwrap()), vec![(0.0, 127), (1.0, 0)], "Pedal bleibt über den Schnitt unten");
        assert_eq!(werte(r.regler_spur(ReglerArt::Cc(74)).unwrap()), vec![(0.0, 90)], "ohne Ruhewert: der rechte Teil trägt den Wert selbst");
        assert!(l.regler_spur(ReglerArt::MODULATION).is_none(), "links keine leere Spur");
        assert_eq!(werte(r.regler_spur(ReglerArt::MODULATION).unwrap()), vec![(1.5, 50)], "rechts kein unnötiger Anfangspunkt");
        // beide Teile zusammen klingen wie der ganze Clip
        let (cl, cr) = (clip(0.0, 2.0, l.regler.clone()), clip(2.0, 2.0, r.regler.clone()));
        for art in [ReglerArt::Pitchbend, ReglerArt::SUSTAIN, ReglerArt::MODULATION] {
            for i in 0..40 {
                let t = i as f64 * 0.1;
                let soll = gespielt(&ganz, art, t);
                let ist = if t < 2.0 { gespielt(&cl, art, t) } else { gespielt(&cr, art, t - 2.0) };
                let nah = match (soll, ist) {
                    (Some(a), Some(b)) => (a - b).abs() < 1.0,
                    (a, b) => a == b,
                };
                assert!(nah, "{art:?} bei {t}: {ist:?} statt {soll:?}");
            }
        }
    }

    #[test]
    fn anfang_kuerzen_behaelt_den_wert() {
        let mut c = clip(0.0, 4.0, vec![spur(ReglerArt::SUSTAIN, &[(0.5, 127), (3.0, 0)])]);
        crate::bearbeiten::anfang_setzen(&mut c, 1.0, 120.0);
        assert_eq!(werte(midi(&c).regler_spur(ReglerArt::SUSTAIN).unwrap()), vec![(-0.5, 127), (2.0, 0)]);
        assert_eq!(gespielt(&c, ReglerArt::SUSTAIN, 0.0), Some(127.0), "Pedal ist am neuen Anfang schon unten");
    }

    #[test]
    fn kleben_schreibt_aus_wie_gespielt() {
        // Clip A (Schlag 0–2): Modulation 100 ab 0,5; Clip B (Schlag 3–5, Loop über 1 Schlag):
        // Pedal an bei 0,5 in jedem Durchgang
        let a = clip(0.0, 2.0, vec![spur(ReglerArt::MODULATION, &[(0.5, 100)])]);
        let mut b = clip(3.0, 2.0, vec![spur(ReglerArt::SUSTAIN, &[(0.5, 127)])]);
        b.schleife = Some(Schleife { laenge: 1.0, versatz: 0.0 });
        let v = kleben(&[a.clone(), b.clone()], 0.0);
        let m = v.iter().find(|r| r.art == ReglerArt::MODULATION).unwrap();
        assert_eq!(werte(m), vec![(0.0, 0), (0.5, 0), (0.5, 100), (2.0, 100), (2.0, 0)], "am alten Clip-Ende zurück auf 0, ohne Linie dorthin");
        let s = v.iter().find(|r| r.art == ReglerArt::SUSTAIN).unwrap();
        assert_eq!(werte(s), vec![(3.5, 127), (4.0, 0), (4.5, 127), (5.0, 0)], "jeder Durchgang ausgeschrieben");
        // der geklebte Clip klingt wie die beiden einzelnen
        let ganz = clip(0.0, 5.0, v);
        for i in 0..50 {
            let t = i as f64 * 0.1 + 0.01;
            for (art, alt) in [(ReglerArt::MODULATION, &a), (ReglerArt::SUSTAIN, &b)] {
                let soll = gespielt(alt, art, t - alt.position);
                assert_eq!(gespielt(&ganz, art, t).map(f64::round), soll.map(f64::round), "{art:?} bei {t}");
            }
        }
        // af-53: Ein stummer Clip der Gruppe zählt mit, als wäre er nicht stumm
        let mut stumm = a.clone();
        stumm.stumm = true;
        assert_eq!(kleben(&[stumm, b.clone()], 0.0), kleben(&[a, b], 0.0));
    }

    #[test]
    fn punkte_setzen_ziehen_loeschen() {
        let mut r = spur(ReglerArt::MODULATION, &[(0.0, 10), (1.0, 50), (2.0, 90)]);
        assert_eq!(punkt_setzen(&mut r, 1.0, 60), 1, "gleiche Stelle: Wert ersetzt");
        assert_eq!(punkt_setzen(&mut r, 1.5, 300), 2, "neuer Punkt, Wert begrenzt");
        assert_eq!(werte(&r), vec![(0.0, 10), (1.0, 60), (1.5, 127), (2.0, 90)]);
        // Punkte 1 und 2 um einen Schlag nach rechts und 20 nach unten: sie überholen Punkt 3
        let vorher = r.punkte.clone();
        let (neu, wahl) = punkte_ziehen(r.art, &vorher, &[1, 2], 1.0, -20.0);
        assert_eq!(neu.iter().map(|p| (p.zeit, p.wert)).collect::<Vec<_>>(), vec![(0.0, 10), (2.0, 40), (2.0, 90), (2.5, 107)]);
        assert_eq!(wahl, vec![1, 3]);
        // weiter ziehen geht vom Stand beim Griff aus; links bei 0 und unten bei 0 begrenzt
        let (neu, _) = punkte_ziehen(r.art, &vorher, &[1, 2], -5.0, -500.0);
        assert_eq!(neu.iter().map(|p| (p.zeit, p.wert)).collect::<Vec<_>>(), vec![(0.0, 10), (0.0, 0), (0.0, 0), (2.0, 90)]);
        punkte_loeschen(&mut r, &[0, 3]);
        assert_eq!(werte(&r), vec![(1.0, 60), (1.5, 127)]);
        // Schalter: Werte werden an oder aus
        let mut p = spur(ReglerArt::SUSTAIN, &[]);
        punkt_setzen(&mut p, 1.0, 80);
        punkt_setzen(&mut p, 2.0, 20);
        assert_eq!(werte(&p), vec![(1.0, 127), (2.0, 0)]);
    }

    #[test]
    fn stift_zeichnet_linie_und_ersetzt() {
        let mut r = spur(ReglerArt::MODULATION, &[(0.0, 5), (0.6, 99), (1.2, 99), (3.0, 7)]);
        // von (0,5; 0) nach (1,5; 100) mit Raster 1/4: Punkte bei 0,5 / 0,75 / 1,0 / 1,25 / 1,5
        linie_zeichnen(&mut r, (0.5, 0.0), (1.5, 100.0), 0.25);
        assert_eq!(werte(&r), vec![(0.0, 5), (0.5, 0), (0.75, 25), (1.0, 50), (1.25, 75), (1.5, 100), (3.0, 7)]);
        // rückwärts gezeichnet: dasselbe
        let mut q = spur(ReglerArt::MODULATION, &[(0.0, 5), (0.6, 99), (1.2, 99), (3.0, 7)]);
        linie_zeichnen(&mut q, (1.5, 100.0), (0.5, 0.0), 0.25);
        assert_eq!(werte(&q), werte(&r));
        // senkrechter Strich: ein Punkt mit dem letzten Wert
        linie_zeichnen(&mut r, (3.0, 7.0), (3.0, 64.0), 0.25);
        assert_eq!(*werte(&r).last().unwrap(), (3.0, 64));
        // Schalter: an und aus, überflüssige Punkte fallen weg
        let mut p = spur(ReglerArt::SUSTAIN, &[]);
        linie_zeichnen(&mut p, (1.0, 127.0), (2.0, 127.0), 0.25);
        linie_zeichnen(&mut p, (2.0, 127.0), (2.5, 0.0), 0.25);
        schalter_vereinfachen(&mut p);
        assert_eq!(werte(&p), vec![(1.0, 127), (2.5, 0)]);
    }

    #[test]
    fn lage_treffer_und_skala() {
        let fl = Flaeche { rect: Rect::from_min_size(pos2(100.0, 500.0), vec2(800.0, 127.0)), achse: Zeitachse { px_pro_schlag: 100.0, links: 4.0 }, null: 4.0, art: ReglerArt::MODULATION };
        assert_eq!(fl.x(1.0), 200.0);
        assert!((fl.zeit(250.0) - 1.5).abs() < 1e-9);
        assert_eq!(fl.y(127), 500.0);
        assert_eq!(fl.y(0), 627.0);
        assert_eq!(fl.wert(fl.y(100)), 100);
        assert_eq!(fl.wert(300.0), 127);
        assert_eq!(fl.wert(900.0), 0);
        let punkte = spur(ReglerArt::MODULATION, &[(1.0, 100), (1.0, 20), (2.0, 64)]).punkte;
        assert_eq!(fl.treffer(&punkte, &[], fl.pos(&punkte[2]) + vec2(3.0, -2.0)), Some(2));
        assert_eq!(fl.treffer(&punkte, &[], fl.pos(&punkte[1]) + vec2(1.0, 1.0)), Some(1));
        assert_eq!(fl.treffer(&punkte, &[], pos2(300.0, 520.0)), None);
        let pb = Flaeche { art: ReglerArt::Pitchbend, ..fl };
        assert_eq!(pb.wert(pb.rect.center().y), 8192, "Mitte der Fläche ist die Mitte des Pitchbends");
        assert_eq!(skala_texte(ReglerArt::Pitchbend), ["+8191".to_string(), "0".into(), "\u{2212}8192".into()]);
        assert_eq!(skala_texte(ReglerArt::MODULATION), ["127".to_string(), "64".into(), "0".into()]);
        assert_eq!(skala_texte(ReglerArt::SUSTAIN), ["an".to_string(), String::new(), "aus".into()]);
        let sw = Flaeche { art: ReglerArt::SUSTAIN, ..fl };
        assert_eq!((sw.wert(520.0), sw.wert(600.0)), (127, 0), "Schalter: obere Hälfte an");
    }

    #[test]
    fn kopieren_mit_den_noten_und_einfuegen() {
        let mut m = MidiClip {
            noten: vec![Note { tonhoehe: 60, start: 1.0, laenge: 1.0, anschlag: 100, kanal: 0, stumm: false }],
            regler: vec![spur(ReglerArt::MODULATION, &[(0.5, 10), (1.5, 80), (3.0, 5), (6.5, 77)])],
            ..Default::default()
        };
        let mut z = Zustand { wahl: Wahl::Regler(ReglerArt::MODULATION), auswahl: vec![0, 1], ..Default::default() };
        // Note beginnt bei 1,0, der erste Punkt eine halbe davor: Abstand bleibt beim Einfügen
        z.taste(Taste::Kopieren, &mut m, &[1.0], 0.25, 0.0);
        z.taste(Taste::Einfuegen, &mut m, &[1.0], 0.25, 6.0);
        assert_eq!(werte(&m.regler[0]), vec![(0.5, 10), (1.5, 80), (3.0, 5), (5.5, 10), (6.5, 80)], "Punkt bei 6,5 ersetzt");
        assert_eq!(z.auswahl, vec![3, 4]);
        // Duplizieren ohne Noten: um die Spanne, aufgerundet auf das Raster
        z.auswahl = vec![0, 1];
        z.taste(Taste::Duplizieren, &mut m, &[], 0.25, 0.0);
        assert_eq!(werte(&m.regler[0])[..4], [(0.5, 10), (1.5, 80), (1.5, 10), (2.5, 80)], "Kopie schließt an: Linie, Sprung, Linie");
        assert_eq!(z.auswahl, vec![2, 3]);
        // Entf löscht die Auswahl, eine leere Spur verschwindet aus dem Clip
        z.taste(Taste::AllesAuswaehlen, &mut m, &[], 0.25, 0.0);
        z.taste(Taste::Loeschen, &mut m, &[], 0.25, 0.0);
        assert!(m.regler.is_empty());
        // Ausschneiden
        m.regler.push(spur(ReglerArt::MODULATION, &[(0.0, 1), (1.0, 2)]));
        z.auswahl = vec![1];
        assert!(z.ausschneiden(&mut m, None));
        assert_eq!(werte(&m.regler[0]), vec![(0.0, 1)]);
        z.einfuegen(&mut m, 2.0);
        assert_eq!(werte(&m.regler[0]), vec![(0.0, 1), (2.0, 2)]);
    }

    #[test]
    fn punkte_ziehen_stabil_bei_negativen_zeiten_und_gleichstand() {
        // Negative Zeit (gekürzter Clipanfang), Überholen, Gleichstand und unsortierter Rückfall
        let vorher = vec![
            ReglerPunkt { zeit: -0.5, wert: 10 },
            ReglerPunkt { zeit: 1.0, wert: 40 },
            ReglerPunkt { zeit: 2.0, wert: 80 },
            ReglerPunkt { zeit: 2.0, wert: 100 },
        ];
        // Punkt 0 (-0.5) wird auf 0.0 geklemmt, bleibt nach -0.5 nicht vorhanden -> vor 1.0
        let (neu, wahl) = punkte_ziehen(ReglerArt::MODULATION, &vorher, &[0, 2], 0.2, 10.0);
        assert_eq!(neu.iter().map(|p| (p.zeit, p.wert)).collect::<Vec<_>>(), vec![(0.0, 20), (1.0, 40), (2.0, 100), (2.2, 90)]);
        assert_eq!(wahl, vec![0, 3]);
        // Doppelte & ungültige Indizes in auswahl
        let mut r = spur(ReglerArt::MODULATION, &[(0.0, 1), (1.0, 2), (2.0, 3)]);
        punkte_loeschen(&mut r, &[1, 1, 99]);
        assert_eq!(werte(&r), vec![(0.0, 1), (2.0, 3)]);
    }
}
