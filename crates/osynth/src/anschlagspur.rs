//! Anschlag-Spur unter den Noten (OSY-13), nur die Logik ohne Zeichnung: Lage der Balken,
//! Treffer, Ziehen eines Balkens (Mehrfachauswahl relativ), Linie über mehrere Noten
//! zeichnen (wie FL und Ableton), gleichzeitige Noten.
//!
//! Wo die Spur sitzt und wie sie aussieht, entscheidet Steven (Plan „Arbeitsfluss“,
//! Punkt D). Die Pianoroll zeichnet sie erst, wenn das feststeht; bis dahin ist hier alles
//! vorbereitet und getestet.
use crate::bearbeiten as b;
use crate::raster::Zeitachse;
use eframe::egui::{Pos2, Rect, pos2};
use osynth_modell::Note;

/// Halbe Breite der Trefferzone um einen Balken in Punkten.
pub const TREFFER_PX: f32 = 5.0;

/// Lage der Spur auf dem Bildschirm: Fläche, Zeitachse der Pianoroll, Clipanfang.
#[derive(Clone, Copy, Debug)]
pub struct Spur {
    pub rect: Rect,
    pub achse: Zeitachse,
    /// Lage des Clips im Song (Schläge); Notenanfänge sind relativ dazu
    pub clip_pos: f64,
}

impl Spur {
    /// x des Balkens einer Note (am Notenanfang).
    pub fn x(&self, n: &Note) -> f32 {
        self.rect.min.x + self.achse.x(self.clip_pos + n.start)
    }

    /// Schlag (relativ zum Clip) bei x.
    pub fn schlag(&self, x: f32) -> f64 {
        self.achse.schlag(x - self.rect.min.x) - self.clip_pos
    }

    /// Höhe der Balkenspitze für einen Anschlag (1…127): 127 ganz oben, 0 am Boden.
    pub fn y(&self, anschlag: u8) -> f32 {
        self.rect.max.y - self.rect.height() * anschlag as f32 / 127.0
    }

    /// Anschlag bei y, begrenzt auf 1…127.
    pub fn anschlag(&self, y: f32) -> u8 {
        b::anschlag(((self.rect.max.y - y) / self.rect.height().max(1.0) * 127.0) as f64)
    }

    /// Spitze des Balkens einer Note.
    pub fn spitze(&self, n: &Note) -> Pos2 {
        pos2(self.x(n), self.y(n.anschlag))
    }

    /// Welcher Balken liegt unter `m`? Mehrere Balken an derselben Stelle (Akkorde,
    /// gleichzeitige Noten): der, dessen Spitze am nächsten an `m` liegt; bei Gleichstand
    /// eine gewählte Note vor einer nicht gewählten.
    pub fn treffer(&self, noten: &[Note], auswahl: &[usize], m: Pos2) -> Option<usize> {
        if !self.rect.expand(TREFFER_PX).contains(m) {
            return None;
        }
        let mut kandidaten: Vec<(usize, f32)> = Vec::new();
        for (i, n) in noten.iter().enumerate() {
            let dx = (self.x(n) - m.x).abs();
            if dx > TREFFER_PX {
                continue;
            }
            let dy = (self.y(n.anschlag) - m.y).abs();
            kandidaten.push((i, dx + dy));
        }
        if kandidaten.is_empty() {
            return None;
        }
        if kandidaten.len() == 1 {
            return Some(kandidaten[0].0);
        }
        let maske = if !auswahl.is_empty() && kandidaten.len().saturating_mul(auswahl.len()) > noten.len() {
            let mut m = vec![false; noten.len()];
            for &idx in auswahl {
                if let Some(b) = m.get_mut(idx) {
                    *b = true;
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
            } else if let Some(ref m) = maske {
                m[i]
            } else {
                auswahl.contains(&i)
            };
            let besser = match best {
                None => true,
                Some((_, bd, bg)) => d < bd - 0.5 || ((d - bd).abs() <= 0.5 && gew && !bg),
            };
            if besser {
                best = Some((i, d, gew));
            }
        }
        best.map(|b| b.0)
    }

    /// Alle Noten, deren Balken zwischen x0 und x1 liegt (für die Linie).
    pub fn zwischen(&self, noten: &[Note], x0: f32, x1: f32) -> Vec<usize> {
        let (a, e) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
        noten.iter().enumerate().filter(|(_, n)| (a..=e).contains(&self.x(n))).map(|(i, _)| i).collect()
    }
}

/// Einen Balken ziehen: die gegriffene Note bekommt `neu`, alle anderen in `urspruenge`
/// (die Auswahl beim Griff) ändern sich um denselben Betrag (relativ, wie Logic und
/// Ableton). Begrenzt auf 1…127, jede Note für sich.
pub fn balken_ziehen(noten: &mut [Note], urspruenge: &[(usize, u8)], gegriffen: usize, neu: u8) {
    let Some(&(_, alt)) = urspruenge.iter().find(|u| u.0 == gegriffen) else { return };
    let d = neu as f64 - alt as f64;
    for &(j, a) in urspruenge {
        if let Some(n) = noten.get_mut(j) {
            n.anschlag = b::anschlag(a as f64 + d);
        }
    }
}

/// Linie von (`s0`, `v0`) nach (`s1`, `v1`) zeichnen (Schläge relativ zum Clip, Anschläge):
/// jede Note mit Anfang dazwischen bekommt den Wert der Linie an ihrem Anfang. Gleichzeitige
/// Noten bekommen denselben Wert. `nur` begrenzt auf diese Noten (z. B. die Auswahl), leer =
/// alle. Liefert die geänderten Noten.
pub fn linie(noten: &mut [Note], nur: &[usize], (s0, v0): (f64, f64), (s1, v1): (f64, f64)) -> Vec<usize> {
    let ((sa, va), (se, ve)) = if s0 <= s1 { ((s0, v0), (s1, v1)) } else { ((s1, v1), (s0, v0)) };
    let erlaubt = if nur.is_empty() {
        None
    } else {
        let mut m = vec![false; noten.len()];
        for &idx in nur {
            if let Some(b) = m.get_mut(idx) {
                *b = true;
            }
        }
        Some(m)
    };
    let mut geaendert = Vec::new();
    for (i, n) in noten.iter_mut().enumerate() {
        if let Some(ref m) = erlaubt
            && !m[i]
        {
            continue;
        }
        if n.start < sa - 1e-9 || n.start > se + 1e-9 {
            continue;
        }
        let t = if se - sa < 1e-9 { 1.0 } else { (n.start - sa) / (se - sa) };
        n.anschlag = b::anschlag(va + (ve - va) * t);
        geaendert.push(i);
    }
    geaendert
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::vec2;

    fn note(ton: u8, start: f64, anschlag: u8) -> Note {
        Note { tonhoehe: ton, start, laenge: 0.5, anschlag, kanal: 0, stumm: false }
    }

    /// Spur 800 × 127 Punkte (1 Punkt je Anschlagstufe), 100 Punkte je Schlag, Clip bei 4.
    fn spur() -> Spur {
        Spur { rect: Rect::from_min_size(pos2(100.0, 500.0), vec2(800.0, 127.0)), achse: Zeitachse { px_pro_schlag: 100.0, links: 4.0 }, clip_pos: 4.0 }
    }

    #[test]
    fn lage_und_umrechnung() {
        let s = spur();
        let n = note(60, 1.0, 100);
        assert_eq!(s.x(&n), 200.0);
        assert_eq!(s.y(127), 500.0);
        assert_eq!(s.y(0), 627.0);
        assert_eq!(s.anschlag(s.y(100)), 100);
        assert_eq!(s.anschlag(400.0), 127, "über der Spur: oben begrenzt");
        assert_eq!(s.anschlag(700.0), 1, "unter der Spur: nie 0");
        assert!((s.schlag(250.0) - 1.5).abs() < 1e-9);
    }

    #[test]
    fn treffer_und_gleichzeitige_noten() {
        let s = spur();
        // Akkord bei Schlag 1 (laut und leise), dazu eine Note bei 2
        let noten = vec![note(60, 1.0, 110), note(64, 1.0, 40), note(67, 2.0, 80)];
        assert_eq!(s.treffer(&noten, &[], s.spitze(&noten[2])), Some(2));
        // am Akkord entscheidet die Höhe: nahe der leisen Spitze → die leise Note
        assert_eq!(s.treffer(&noten, &[], s.spitze(&noten[1]) + vec2(2.0, 3.0)), Some(1));
        assert_eq!(s.treffer(&noten, &[], s.spitze(&noten[0])), Some(0));
        // zwischen den Spitzen gleich weit: die gewählte gewinnt
        let mitte = pos2(s.x(&noten[0]), (s.y(110) + s.y(40)) / 2.0);
        assert_eq!(s.treffer(&noten, &[1], mitte), Some(1));
        assert_eq!(s.treffer(&noten, &[0], mitte), Some(0));
        // daneben und außerhalb der Spur: nichts
        assert_eq!(s.treffer(&noten, &[], pos2(s.x(&noten[0]) + 30.0, 560.0)), None);
        assert_eq!(s.treffer(&noten, &[], pos2(s.x(&noten[0]), 300.0)), None);
    }

    #[test]
    fn balken_ziehen_relativ() {
        let mut noten = vec![note(60, 0.0, 100), note(62, 1.0, 60), note(64, 2.0, 120), note(65, 3.0, 50)];
        // Auswahl 0, 1, 2; die erste wird auf 80 gezogen (−20): alle −20, die vierte bleibt
        let urspruenge: Vec<(usize, u8)> = [0, 1, 2].iter().map(|&i| (i, noten[i].anschlag)).collect();
        balken_ziehen(&mut noten, &urspruenge, 0, 80);
        assert_eq!(noten.iter().map(|n| n.anschlag).collect::<Vec<_>>(), vec![80, 40, 100, 50]);
        // weiter ziehen über viele Bilder addiert nicht auf (Ausgangswerte zählen)
        balken_ziehen(&mut noten, &urspruenge, 0, 120);
        assert_eq!(noten.iter().map(|n| n.anschlag).collect::<Vec<_>>(), vec![120, 80, 127, 50]);
        // nach unten: jede Note für sich auf 1 begrenzt
        balken_ziehen(&mut noten, &urspruenge, 0, 1);
        assert_eq!(noten.iter().map(|n| n.anschlag).collect::<Vec<_>>(), vec![1, 1, 21, 50]);
        // unbekannte gegriffene Note: nichts
        balken_ziehen(&mut noten, &urspruenge, 3, 99);
        assert_eq!(noten[3].anschlag, 50);
    }

    #[test]
    fn linie_ueber_mehrere_noten() {
        // Rampe von 20 auf 120 über Schlag 0…4, Akkord bei 2 bekommt zweimal 70
        let mut noten = vec![note(60, 0.0, 100), note(60, 1.0, 100), note(60, 2.0, 100), note(64, 2.0, 30), note(60, 4.0, 100), note(60, 5.0, 77)];
        let g = linie(&mut noten, &[], (0.0, 20.0), (4.0, 120.0));
        assert_eq!(g, vec![0, 1, 2, 3, 4]);
        assert_eq!(noten.iter().map(|n| n.anschlag).collect::<Vec<_>>(), vec![20, 45, 70, 70, 120, 77]);
        // rückwärts gezogen: dasselbe Ergebnis
        let mut r = vec![note(60, 0.0, 1), note(60, 4.0, 1)];
        linie(&mut r, &[], (4.0, 120.0), (0.0, 20.0));
        assert_eq!((r[0].anschlag, r[1].anschlag), (20, 120));
        // nur die Auswahl
        let mut n = vec![note(60, 0.0, 100), note(60, 1.0, 100)];
        assert_eq!(linie(&mut n, &[1], (0.0, 10.0), (1.0, 10.0)), vec![1]);
        assert_eq!((n[0].anschlag, n[1].anschlag), (100, 10));
        // senkrechter Strich an einer Stelle (Klick): Endwert
        let mut n = vec![note(60, 1.0, 100), note(64, 1.0, 50)];
        linie(&mut n, &[], (1.0, 30.0), (1.0, 90.0));
        assert_eq!((n[0].anschlag, n[1].anschlag), (90, 90));
    }

    #[test]
    fn zwischen_findet_balken_im_bereich() {
        let s = spur();
        let noten = vec![note(60, 0.0, 1), note(60, 1.0, 1), note(60, 3.0, 1)];
        assert_eq!(s.zwischen(&noten, 250.0, 95.0), vec![0, 1]);
    }
}
