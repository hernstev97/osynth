//! Marquee (OSY-54, Logic: Marquee-Werkzeug): ein Zeitbereich über eine oder mehrere Spuren,
//! unabhängig von Clipgrenzen.
//!
//! * Ziehen mit dem Marquee-Werkzeug wählt den Bereich (rastet ein, Alt+Umschalt frei), Umschalt
//!   erweitert, ein Klick setzt den Playhead/Startmarker, Esc hebt den Bereich auf.
//! * **Entf** löscht den Inhalt im Bereich (Clips an den Grenzen geteilt) und hebt den Bereich
//!   auf ([`ENTF_HEBT_BEREICH_AUF`]), **Strg+X/C** schneiden aus bzw. kopieren (mit Lücken,
//!   mehrere Spuren), **Strg+V** fügt am Playhead ein (der Bereichsanfang landet am Playhead) und
//!   leert vorher den Zielbereich ([`EINFUEGEN_LEERT_ZIEL`], [`ziel_leeren`]), **Strg+R**
//!   wiederholt den Bereich dahinter.
//! * **Strg+T** oder ein Klick mit der Schere teilt an den Bereichsgrenzen, ein Klick mit dem
//!   Zeiger in den Bereich ebenso und wählt die Stücke (Logic).
//! * **C** setzt den Cycle auf den Bereich, die **Leertaste** spielt ihn und stoppt am Ende
//!   (`app.rs` über [`Arrangement::marquee_bereich`]), **Z** zoomt darauf.
//!
//! Geteilt wird mit `bearbeiten::clip_teilen`, also mit Loops (`Clip.schleife`) und Blenden wie
//! beim Teilen am Playhead. Alles läuft über das Projekt und ist mit Strg+Z rückgängig.
use super::Arrangement;
use crate::bearbeiten as b;
use crate::malen;
use crate::tasten::Taste;
use crate::zustand::Auswahl;
use eframe::egui::{Color32, Painter, Pos2, Rect, Stroke, StrokeKind, pos2};
use osynth_modell::{Clip, Projekt, neue_id};

/// Ein Marquee-Bereich: Schläge `a..e` auf den Spuren `spuren` (IDs, zusammenhängend).
#[derive(Clone, Debug, PartialEq)]
pub struct Marquee {
    pub a: f64,
    pub e: f64,
    pub spuren: Vec<String>,
}

/// Toleranz an den Grenzen (Schläge)
const NAH: f64 = 1e-6;

/// Stevens Antwort af-52 (1.12.): Entf hebt den Bereich nach dem Löschen mit auf. Die Rücktaste
/// ist dieselbe Aktion (`Taste::Loeschen`). `false` = der Bereich bleibt stehen (Logic).
pub const ENTF_HEBT_BEREICH_AUF: bool = true;
/// Strg+X mit Bereich: Die Antwort af-52 nennt nur Entf, der Bereich bleibt nach dem
/// Ausschneiden stehen (wie bisher). `true` = Strg+X hebt ihn wie Entf auf.
pub const AUSSCHNEIDEN_HEBT_BEREICH_AUF: bool = false;
/// Stevens Antwort af-51 (1.12.): Strg+V nach einer Marquee-Kopie leert erst den Zielbereich,
/// dann wird eingefügt. `false` = die Kopie liegt über dem, was am Ziel liegt (Logic).
pub const EINFUEGEN_LEERT_ZIEL: bool = true;

/// Was eine Marquee-Kopie abdeckt: Länge in Schlägen und Zahl der Spuren (Zeilen). Zusammen mit
/// Anfang und oberster Spur (`Arrangement::ablage_anfang`) der Bereich, der beim Einfügen am
/// Ziel geleert wird.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spanne {
    pub laenge: f64,
    pub zeilen: usize,
}

impl Marquee {
    /// Bereich `a..e` über die Spuren `s0..=s1` (Indizes). `None`, wenn leer.
    pub fn neu(p: &Projekt, a: f64, e: f64, s0: usize, s1: usize) -> Option<Marquee> {
        let spuren: Vec<String> = p.spuren.get(s0..=s1.min(p.spuren.len().checked_sub(1)?))?.iter().map(|s| s.id.clone()).collect();
        (e - a > NAH && !spuren.is_empty()).then_some(Marquee { a: a.max(0.0), e, spuren })
    }

    /// Erste und letzte Spur (Indizes) im Projekt.
    pub fn spur_spanne(&self, p: &Projekt) -> Option<(usize, usize)> {
        let idx: Vec<usize> = self.spuren.iter().filter_map(|id| p.spuren.iter().position(|s| &s.id == id)).collect();
        Some((*idx.iter().min()?, *idx.iter().max()?))
    }

    pub fn enthaelt(&self, p: &Projekt, schlag: f64, spur: usize) -> bool {
        schlag >= self.a && schlag <= self.e && p.spuren.get(spur).is_some_and(|s| self.spuren.contains(&s.id))
    }

    pub fn laenge(&self) -> f64 {
        self.e - self.a
    }
}

/// Clips im Bereich an den Grenzen teilen; liefert die IDs aller Stücke, die ganz im Bereich liegen.
pub fn teilen(p: &mut Projekt, m: &Marquee) -> Vec<String> {
    for sid in &m.spuren {
        let ids: Vec<String> = p.spur(sid).map(|s| s.clips.iter().map(|c| c.id.clone()).collect()).unwrap_or_default();
        for id in ids {
            let Some(c) = b::clip(p, &id) else { continue };
            let (cp, ce) = (c.position, c.position + c.laenge);
            let mut rechts = id.clone();
            if cp < m.a - NAH && ce > m.a + NAH
                && let Some(r) = b::clip_teilen(p, &id, m.a)
            {
                rechts = r;
            }
            if cp < m.e - NAH && ce > m.e + NAH {
                b::clip_teilen(p, &rechts, m.e);
            }
        }
    }
    drin(p, m)
}

/// IDs der Clips, die ganz im Bereich liegen.
pub fn drin(p: &Projekt, m: &Marquee) -> Vec<String> {
    m.spuren
        .iter()
        .filter_map(|sid| p.spur(sid))
        .flat_map(|s| s.clips.iter())
        .filter(|c| c.position >= m.a - NAH && c.position + c.laenge <= m.e + NAH)
        .map(|c| c.id.clone())
        .collect()
}

/// Inhalt des Bereichs löschen (Clips an den Grenzen geteilt). Liefert die Anzahl gelöschter Stücke.
pub fn loeschen(p: &mut Projekt, m: &Marquee) -> usize {
    let ids = teilen(p, m);
    b::clips_loeschen(p, &ids)
}

/// Inhalt des Bereichs kopieren, ohne das Projekt zu ändern: (Spurindex, Clip) mit Lage im Song.
pub fn kopieren(p: &Projekt, m: &Marquee) -> Vec<(usize, Clip)> {
    let mut q = p.clone();
    let ids = teilen(&mut q, m);
    ids.iter().filter_map(|id| b::clip_finden(&q, id).map(|(s, c)| (s, q.spuren[s].clips[c].clone()))).collect()
}

/// Kopierten Inhalt einfügen: `anfang` ist der Bereichsanfang beim Kopieren, er landet bei
/// `ziel`; Spuren bleiben dieselben. Liefert die neuen IDs.
pub fn einfuegen(p: &mut Projekt, ablage: &[(usize, Clip)], anfang: f64, ziel: f64) -> Vec<String> {
    let mut neu = Vec::new();
    for (si, c) in ablage {
        let Some(sp) = p.spuren.get_mut(*si) else { continue };
        if !b::passt(sp.art, &c.inhalt) {
            continue;
        }
        let mut c = c.clone();
        c.id = neue_id("clip");
        c.position = ziel + (c.position - anfang);
        neu.push(c.id.clone());
        sp.clips.push(c);
    }
    neu
}

/// Spur, auf der die Zeile `spur` einer Marquee-Kopie beim Einfügen landet. Dieselbe Regel wie
/// beim Einfügen in `Arrangement::taste`: Die oberste Zeile (`erste`) kommt auf die gewählte
/// Spur `ziel`, die übrigen mit demselben Abstand darunter; passt die Art der Spur nicht zum
/// Inhalt der Zeile, bleibt die Zeile auf ihrer Ursprungsspur. Eine Zeile ohne Clips (Lücke
/// über die ganze Länge) geht mit dem Abstand mit. `None`: Die Spur gibt es nicht.
fn zielspur(p: &Projekt, ablage: &[(usize, Clip)], erste: usize, spur: usize, ziel: Option<usize>) -> Option<usize> {
    let versuch = ziel.map(|z| (z as i64 + spur as i64 - erste as i64).max(0) as usize);
    let inhalt = ablage.iter().find(|(s, _)| *s == spur).map(|(_, c)| &c.inhalt);
    let si = match inhalt {
        Some(i) => versuch.filter(|&v| p.spuren.get(v).is_some_and(|sp| b::passt(sp.art, i))).unwrap_or(spur),
        None => versuch.unwrap_or(spur),
    };
    (si < p.spuren.len()).then_some(si)
}

/// Zielbereich einer Marquee-Kopie leeren (af-51): dieselbe Zeitspanne (`spanne.laenge` ab
/// `position`) auf den Spuren, auf denen die Zeilen der Kopie landen ([`zielspur`]). Clips an
/// den Grenzen werden geteilt, der Teil im Bereich entfällt, wie Entf mit Marquee. `erste` ist
/// die oberste Spur des kopierten Bereichs, `ziel` die gewählte Spur. Liefert den geleerten
/// Bereich (`None`: nichts zu leeren).
pub fn ziel_leeren(p: &mut Projekt, ablage: &[(usize, Clip)], erste: usize, spanne: Spanne, ziel: Option<usize>, position: f64) -> Option<Marquee> {
    let mut spuren: Vec<String> = Vec::new();
    for spur in erste..erste + spanne.zeilen {
        if let Some(si) = zielspur(p, ablage, erste, spur, ziel)
            && !spuren.contains(&p.spuren[si].id)
        {
            spuren.push(p.spuren[si].id.clone());
        }
    }
    let m = Marquee { a: position.max(0.0), e: position.max(0.0) + spanne.laenge, spuren };
    if m.spuren.is_empty() || m.laenge() <= NAH {
        return None;
    }
    loeschen(p, &m);
    Some(m)
}

impl Arrangement {
    /// Bereich in die Ablage kopieren (Strg+C/X): Inhalt, Anfang und oberste Spur, Spanne.
    fn marquee_ablegen(&mut self, p: &Projekt, m: &Marquee) {
        let (s0, s1) = m.spur_spanne(p).unwrap_or((0, 0));
        self.ablage = kopieren(p, m);
        self.ablage_anfang = Some((m.a, s0));
        self.ablage_spanne = Some(Spanne { laenge: m.laenge(), zeilen: s1 - s0 + 1 });
    }

    /// Strg+V: Stammt die Ablage aus einem Marquee-Bereich, vor dem Einfügen den Zielbereich
    /// leeren (af-51). Normal kopierte Clips (`ablage_anfang` ist `None`) leeren nichts. `ziel`
    /// ist die gewählte Spur, `position` die Einfügestelle; beides wie beim Einfügen selbst.
    pub(super) fn marquee_ziel_leeren(&self, p: &mut Projekt, ziel: Option<usize>, position: f64) {
        if !EINFUEGEN_LEERT_ZIEL {
            return;
        }
        if let (Some((_, erste)), Some(spanne)) = (self.ablage_anfang, self.ablage_spanne) {
            ziel_leeren(p, &self.ablage, erste, spanne, ziel, position);
        }
    }

    /// Marquee-Bereich (Schläge), falls einer steht (Cycle mit C, Wiedergabe mit der Leertaste).
    pub fn marquee_bereich(&self) -> Option<(f64, f64)> {
        self.wz.marquee.as_ref().map(|m| (m.a, m.e))
    }

    /// Der ganze Marquee-Bereich (für Tests und Bilder).
    pub fn marquee(&self) -> Option<&Marquee> {
        self.wz.marquee.as_ref()
    }

    /// Esc: Bereich aufheben.
    pub fn marquee_aufheben(&mut self) {
        self.wz.marquee = None;
    }

    /// Bereich setzen (Vorführung, Bilder).
    pub fn marquee_setzen(&mut self, p: &Projekt, a: f64, e: f64, s0: usize, s1: usize) {
        self.wz.marquee = Marquee::neu(p, a, e, s0, s1);
    }

    /// Kürzel bei stehendem Bereich. `true` = erledigt (das normale Kürzel entfällt).
    pub(super) fn marquee_taste(&mut self, t: Taste, p: &mut Projekt, auswahl: &mut Auswahl) -> bool {
        let Some(m) = self.wz.marquee.clone() else { return false };
        // Spuren, die es nicht mehr gibt, fallen heraus
        if m.spur_spanne(p).is_none() {
            self.wz.marquee = None;
            return false;
        }
        match t {
            Taste::Loeschen => {
                loeschen(p, &m);
                auswahl.clips.clear();
                if ENTF_HEBT_BEREICH_AUF {
                    self.wz.marquee = None;
                }
            }
            Taste::TeilenAmPlayhead => {
                auswahl.clips = teilen(p, &m);
            }
            Taste::Kopieren => self.marquee_ablegen(p, &m),
            Taste::Ausschneiden => {
                self.marquee_ablegen(p, &m);
                loeschen(p, &m);
                auswahl.clips.clear();
                if AUSSCHNEIDEN_HEBT_BEREICH_AUF {
                    self.wz.marquee = None;
                }
            }
            Taste::Duplizieren => {
                // Logic „Wiederholen“: Inhalt direkt hinter den Bereich, der Bereich wandert mit
                let inhalt = kopieren(p, &m);
                auswahl.clips = einfuegen(p, &inhalt, m.a, m.e);
                self.wz.marquee = Some(Marquee { a: m.e, e: m.e + m.laenge(), spuren: m.spuren.clone() });
            }
            Taste::ZoomAuswahl => {
                let (s0, s1) = m.spur_spanne(p).unwrap_or((0, 0));
                if let Some((vorher, gesetzt)) = self.zoom_vorher.take()
                    && gesetzt == self.ansicht()
                {
                    self.ansicht_setzen(vorher);
                } else {
                    let vorher = self.ansicht();
                    self.zoom_auf(p, m.a, m.e, s0, s1);
                    self.zoom_vorher = Some((vorher, self.ansicht()));
                }
            }
            Taste::AllesAuswaehlen => {
                self.wz.marquee = None;
                return false;
            }
            _ => return false,
        }
        true
    }

    /// Klick mit Zeiger oder Schere in den Bereich: an den Grenzen teilen, Stücke wählen (Logic).
    /// `false`, wenn der Klick nicht im Bereich liegt.
    pub(super) fn marquee_klick(&mut self, p: &mut Projekt, auswahl: &mut Auswahl, schlag: f64, spur: Option<usize>) -> bool {
        let Some(m) = self.wz.marquee.clone() else { return false };
        if !spur.is_some_and(|s| m.enthaelt(p, schlag, s)) {
            return false;
        }
        auswahl.clips = teilen(p, &m);
        self.wz.marquee = None;
        true
    }

    /// Bereich zeichnen: heller Bereich mit feiner Kante (über den Clips).
    pub(super) fn marquee_zeichnen(&self, pa: &Painter, p: &Projekt) {
        let Some(m) = &self.wz.marquee else { return };
        let Some((s0, s1)) = m.spur_spanne(p) else { return };
        let r = self.spuren_rect;
        let y0 = r.min.y + self.zeilen.y(s0) - self.scroll_y;
        let y1 = r.min.y + self.zeilen.y(s1) + self.zeilen.h(s1) - self.scroll_y - 1.0;
        let x0 = r.min.x + self.achse.x(m.a);
        let x1 = r.min.x + self.achse.x(m.e);
        let ppp = pa.pixels_per_point();
        let mr = malen::px_rect(Rect::from_min_max(pos2(x0, y0), pos2(x1.max(x0 + 1.0), y1)), ppp);
        let pa = pa.with_clip_rect(r.intersect(pa.clip_rect()));
        pa.rect_filled(mr, 0.0, Color32::from_white_alpha(34));
        pa.rect_stroke(mr, 0.0, Stroke::new(1.0 / ppp * ppp.round().max(1.0), Color32::from_white_alpha(170)), StrokeKind::Inside);
    }

    /// Marquee unter der Maus? (für Zeiger und Schere)
    pub(super) fn ueber_marquee(&self, p: &Projekt, m: Pos2) -> bool {
        let n = p.spuren.len();
        self.wz.marquee.as_ref().is_some_and(|mq| self.spur_bei(m, n).is_some_and(|s| mq.enthaelt(p, self.schlag_bei(m), s)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use osynth_modell::{AudioClip, ClipInhalt, Inhalt, MidiClip, Note, SampleVerweis, Schleife, SpurArt};

    fn projekt() -> (Projekt, String, String) {
        let mut p = Projekt::neu("T", 120.0);
        let s = p.spur_hinzufuegen("A", SpurArt::Audio);
        let mut a = AudioClip::neu(SampleVerweis { datei: "x.wav".into(), inhalt: Inhalt::von_bytes(b"x"), bytes: 1 });
        a.einblenden = 1.0;
        a.ausblenden = 1.0;
        let ca = s.clip_hinzufuegen("A", 0.0, 8.0, ClipInhalt::Audio(a)).id.clone();
        let m = p.spur_hinzufuegen("M", SpurArt::Midi);
        let n = |start: f64| Note { tonhoehe: 60, start, laenge: 0.5, anschlag: 100, kanal: 0 };
        let c = m.clip_hinzufuegen("M", 2.0, 8.0, ClipInhalt::Midi(MidiClip { noten: vec![n(0.0), n(1.0)], ..Default::default() }));
        c.schleife = Some(Schleife { laenge: 2.0, versatz: 0.0 });
        let cm = c.id.clone();
        (p, ca, cm)
    }

    fn lagen(p: &Projekt, s: usize) -> Vec<(f64, f64)> {
        let mut v: Vec<(f64, f64)> = p.spuren[s].clips.iter().map(|c| (c.position, c.laenge)).collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v
    }

    #[test]
    fn loeschen_teilt_an_den_grenzen() {
        let (mut p, _, _) = projekt();
        let m = Marquee::neu(&p, 3.0, 5.0, 0, 1).unwrap();
        assert_eq!(loeschen(&mut p, &m), 2);
        assert_eq!(lagen(&p, 0), vec![(0.0, 3.0), (5.0, 3.0)]);
        assert_eq!(lagen(&p, 1), vec![(2.0, 1.0), (5.0, 5.0)]);
        // Loop: das rechte Stück beginnt mitten im Durchgang (Inhalt bleibt im Song an seiner Stelle)
        let r = p.spuren[1].clips.iter().find(|c| c.position == 5.0).unwrap();
        assert_eq!(r.loop_werte().unwrap(), Schleife { laenge: 2.0, versatz: 1.0 });
        // Blenden: außen bleiben sie, an den Schnitten nicht
        let a: Vec<(f64, f64)> = p.spuren[0].clips.iter().map(|c| match &c.inhalt {
            ClipInhalt::Audio(a) => (a.einblenden, a.ausblenden),
            _ => panic!(),
        }).collect();
        assert!(a.contains(&(1.0, 0.0)) && a.contains(&(0.0, 1.0)), "{a:?}");
    }

    #[test]
    fn kopieren_und_einfuegen_mit_luecke() {
        let (mut p, _, _) = projekt();
        // Bereich 1..4 auf beiden Spuren: Audio 1..4, MIDI 2..4 (Lücke 1..2 vorne)
        let m = Marquee::neu(&p, 1.0, 4.0, 0, 1).unwrap();
        let ablage = kopieren(&p, &m);
        assert_eq!(p.spuren[0].clips.len(), 1, "Kopieren ändert nichts");
        let neu = einfuegen(&mut p, &ablage, m.a, 20.0);
        assert_eq!(neu.len(), 2);
        assert!(lagen(&p, 0).contains(&(20.0, 3.0)));
        assert!(lagen(&p, 1).contains(&(21.0, 2.0)), "Lücke vorne bleibt: {:?}", lagen(&p, 1));
    }

    /// af-51: Zielbereich leeren, dann einfügen. Die Lücke der Kopie ist am Ziel auch leer.
    #[test]
    fn ziel_leeren_vor_dem_einfuegen() {
        let (mut p, _, _) = projekt();
        // Kopie 0..2 über beide Spuren: Audio 0..2, MIDI leer (der MIDI-Clip beginnt bei 2)
        let m = Marquee::neu(&p, 0.0, 2.0, 0, 1).unwrap();
        let ablage = kopieren(&p, &m);
        assert_eq!(ablage.len(), 1);
        let spanne = Spanne { laenge: m.laenge(), zeilen: 2 };
        // Ziel 4..6, gewählt ist Spur 0: beide Zeilen werden geleert, auch die ohne Clips
        let geleert = ziel_leeren(&mut p, &ablage, 0, spanne, Some(0), 4.0).unwrap();
        assert_eq!((geleert.a, geleert.e, geleert.spuren.len()), (4.0, 6.0, 2));
        assert_eq!(lagen(&p, 0), vec![(0.0, 4.0), (6.0, 2.0)]);
        assert_eq!(lagen(&p, 1), vec![(2.0, 2.0), (6.0, 4.0)]);
        einfuegen(&mut p, &ablage, m.a, 4.0);
        assert_eq!(lagen(&p, 0), vec![(0.0, 4.0), (4.0, 2.0), (6.0, 2.0)]);
        assert_eq!(lagen(&p, 1), vec![(2.0, 2.0), (6.0, 4.0)], "die Lücke bleibt leer");
    }

    /// af-51: Passt die gewählte Spur nicht zum Inhalt, bleibt die Zeile auf ihrer Ursprungsspur
    /// (wie beim Einfügen), und dort wird geleert. Ohne gewählte Spur genauso.
    #[test]
    fn ziel_leeren_folgt_der_zielspur() {
        let (mut p, _, _) = projekt();
        let inhalt = p.spuren[0].clips[0].inhalt.clone();
        p.spur_hinzufuegen("A2", SpurArt::Audio).clip_hinzufuegen("X", 0.0, 8.0, inhalt);
        let m = Marquee::neu(&p, 0.0, 2.0, 0, 0).unwrap();
        let ablage = kopieren(&p, &m);
        let spanne = Spanne { laenge: 2.0, zeilen: 1 };
        // gewählt ist die zweite Audiospur (Index 2): nur dort wird geleert
        let mut q = p.clone();
        ziel_leeren(&mut q, &ablage, 0, spanne, Some(2), 4.0);
        assert_eq!(lagen(&q, 2), vec![(0.0, 4.0), (6.0, 2.0)]);
        assert_eq!((lagen(&q, 0), lagen(&q, 1)), (lagen(&p, 0), lagen(&p, 1)));
        // gewählt ist die MIDI-Spur: Audio passt nicht, die Zeile bleibt auf Spur 0
        let mut q = p.clone();
        ziel_leeren(&mut q, &ablage, 0, spanne, Some(1), 4.0);
        assert_eq!(lagen(&q, 0), vec![(0.0, 4.0), (6.0, 2.0)]);
        assert_eq!((lagen(&q, 1), lagen(&q, 2)), (lagen(&p, 1), lagen(&p, 2)));
        // keine Spur gewählt: Ursprungsspur
        let mut q = p.clone();
        ziel_leeren(&mut q, &ablage, 0, spanne, None, 4.0);
        assert_eq!(lagen(&q, 0), vec![(0.0, 4.0), (6.0, 2.0)]);
        // die Kopie ragt unten über die letzte Spur hinaus: Die Zeile entfällt, kein Absturz
        let mut q = p.clone();
        let zwei = Spanne { laenge: 2.0, zeilen: 2 };
        let m2 = Marquee::neu(&p, 0.0, 2.0, 0, 1).unwrap();
        let geleert = ziel_leeren(&mut q, &kopieren(&p, &m2), 0, zwei, Some(2), 4.0).unwrap();
        assert_eq!(geleert.spuren.len(), 1);
    }

    #[test]
    fn nur_gewaehlte_spuren() {
        let (mut p, _, cm) = projekt();
        let m = Marquee::neu(&p, 3.0, 5.0, 0, 0).unwrap();
        let ids = teilen(&mut p, &m);
        assert_eq!(ids.len(), 1);
        assert_eq!(p.spuren[1].clips.len(), 1);
        assert!(b::clip(&p, &cm).is_some());
    }
}
