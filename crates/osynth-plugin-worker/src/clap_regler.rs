//! MIDI-Regler für CLAP-Plugins, deren Noten-Eingang **keinen MIDI-Dialekt** anmeldet (OSY-24).
//!
//! Plugins mit MIDI-Dialekt bekommen CC, Pitchbend und Aftertouch als MIDI-Ereignisse (das
//! macht `clap_host` direkt). Plugins, die nur den CLAP-Dialekt kennen, können damit nichts
//! anfangen. Für sie übersetzt dieses Modul, was sich übersetzen lässt:
//!
//! * Pitchbend → Noten-Expression **Tuning** für den ganzen Kanal, ±[`BEND_HALBTOENE`]
//! * Kanal-Aftertouch → **Pressure**
//! * CC 1 → **Vibrato**, CC 7 → **Volume**, CC 10 → **Pan**, CC 11 → **Expression**,
//!   CC 74 → **Brightness**
//! * CC 64 (Sustain): Der CLAP-Dialekt kennt kein Pedal. Der Host bildet es nach: Solange das
//!   Pedal unten ist, hält er Note-Offs zurück und schickt sie beim Loslassen.
//! * CC 120/123 → Note-Off für alle Tasten des Kanals
//!
//! Andere Controller haben im CLAP-Dialekt keine Entsprechung und entfallen.
//!
//! Alles ohne Speicherreservierung (läuft im Audio-Thread des Workers).
use clack_host::events::event_types::NoteExpressionType;

/// Pitchbend-Bereich für Plugins ohne MIDI-Dialekt in Halbtönen (MIDI-Standard: ±2).
pub const BEND_HALBTOENE: f64 = 2.0;

/// Was das Plugin im CLAP-Dialekt bekommt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Aus {
    NoteAn { kanal: u8, ton: u8, anschlag: f64 },
    /// `ton == None`: alle Tasten des Kanals
    NoteAus { kanal: u8, ton: Option<u8>, anschlag: f64 },
    Ausdruck { kanal: u8, art: NoteExpressionType, wert: f64 },
}

/// Noten-Expression zu einem MIDI-Regler, sonst `None`.
pub fn ausdruck(status: u8, d1: u8, d2: u8) -> Option<(NoteExpressionType, f64)> {
    let v = |x: u8| (x & 0x7F) as f64 / 127.0;
    match status & 0xF0 {
        0xE0 => {
            let roh = (((d2 & 0x7F) as i32) << 7) | (d1 & 0x7F) as i32;
            Some((NoteExpressionType::Tuning, (roh - 8192) as f64 / 8192.0 * BEND_HALBTOENE))
        }
        0xD0 => Some((NoteExpressionType::Pressure, v(d1))),
        0xB0 => match d1 {
            1 => Some((NoteExpressionType::Vibrato, v(d2))),
            // CLAP: 0 … 4, 1 = unverändert. CC 7 = 100 ist der MIDI-Normalwert.
            7 => Some((NoteExpressionType::Volume, ((d2 & 0x7F) as f64 / 100.0).powi(2).min(4.0))),
            10 => Some((NoteExpressionType::Pan, v(d2))),
            11 => Some((NoteExpressionType::Expression, v(d2))),
            74 => Some((NoteExpressionType::Brightness, v(d2))),
            _ => None,
        },
        _ => None,
    }
}

/// Zustand der Pedal-Nachbildung je MIDI-Kanal.
#[derive(Default)]
pub struct Uebersetzer {
    /// Bit k: Pedal auf Kanal k ist unten
    unten: u16,
    /// je Kanal: Tasten, deren Note-Off zurückgehalten wird
    gehalten: [u128; 16],
}

impl Uebersetzer {
    /// Ein MIDI-Ereignis übersetzen; `aus` wird für jedes Ergebnis aufgerufen (in der
    /// Reihenfolge, in der es das Plugin bekommen soll).
    pub fn midi(&mut self, status: u8, d1: u8, d2: u8, aus: &mut dyn FnMut(Aus)) {
        let kanal = status & 0x0F;
        let k = kanal as usize;
        let ton = d1 & 0x7F;
        let bit = 1u128 << ton;
        match status & 0xF0 {
            0x90 if d2 > 0 => {
                // Taste klingt noch am Pedal: erst beenden, dann neu anschlagen
                if self.gehalten[k] & bit != 0 {
                    self.gehalten[k] &= !bit;
                    aus(Aus::NoteAus { kanal, ton: Some(ton), anschlag: 0.0 });
                }
                aus(Aus::NoteAn { kanal, ton, anschlag: d2 as f64 / 127.0 });
            }
            0x80 | 0x90 => {
                if self.unten & (1 << k) != 0 {
                    self.gehalten[k] |= bit;
                } else {
                    let anschlag = if status & 0xF0 == 0x80 { d2 as f64 / 127.0 } else { 0.0 };
                    aus(Aus::NoteAus { kanal, ton: Some(ton), anschlag });
                }
            }
            0xB0 if d1 == 64 => {
                if d2 >= 64 {
                    self.unten |= 1 << k;
                } else {
                    self.unten &= !(1 << k);
                    let mut b = std::mem::take(&mut self.gehalten[k]);
                    while b != 0 {
                        let t = b.trailing_zeros() as u8;
                        b &= b - 1;
                        aus(Aus::NoteAus { kanal, ton: Some(t), anschlag: 0.0 });
                    }
                }
            }
            0xB0 if d1 == 120 || d1 == 123 => {
                self.gehalten[k] = 0;
                aus(Aus::NoteAus { kanal, ton: None, anschlag: 0.0 });
            }
            _ => {
                if let Some((art, wert)) = ausdruck(status, d1, d2) {
                    aus(Aus::Ausdruck { kanal, art, wert });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lauf(u: &mut Uebersetzer, ev: &[[u8; 3]]) -> Vec<Aus> {
        let mut v = Vec::new();
        for e in ev {
            u.midi(e[0], e[1], e[2], &mut |a| v.push(a));
        }
        v
    }

    #[test]
    fn regler_werden_ausdruck() {
        assert_eq!(ausdruck(0xE0, 0, 64), Some((NoteExpressionType::Tuning, 0.0)), "Mitte");
        assert_eq!(ausdruck(0xE0, 0, 0), Some((NoteExpressionType::Tuning, -2.0)));
        let (_, oben) = ausdruck(0xE3, 127, 127).unwrap();
        assert!((oben - 2.0).abs() < 0.001, "{oben}");
        assert_eq!(ausdruck(0xD0, 127, 0), Some((NoteExpressionType::Pressure, 1.0)));
        assert_eq!(ausdruck(0xB0, 1, 127), Some((NoteExpressionType::Vibrato, 1.0)));
        assert_eq!(ausdruck(0xB0, 7, 100), Some((NoteExpressionType::Volume, 1.0)));
        assert_eq!(ausdruck(0xB0, 11, 0), Some((NoteExpressionType::Expression, 0.0)));
        assert_eq!(ausdruck(0xB0, 20, 99), None, "ohne Entsprechung");
        assert_eq!(ausdruck(0x90, 60, 100), None);
    }

    #[test]
    fn pedal_haelt_note_offs_zurueck() {
        let mut u = Uebersetzer::default();
        let aus = lauf(
            &mut u,
            &[
                [0x90, 60, 127],
                [0xB0, 64, 127],
                [0x80, 60, 0],  // zurückgehalten
                [0x91, 62, 127], // anderer Kanal, kein Pedal
                [0x81, 62, 0],
                [0x90, 64, 127],
                [0x90, 64, 0], // Note-On mit Anschlag 0 = Note-Off: zurückgehalten
                [0x90, 60, 127], // gehaltene Taste neu: erst aus, dann an
                [0x80, 60, 0],
                [0xB0, 64, 0], // Pedal hoch: 60 und 64 enden
            ],
        );
        use Aus::*;
        assert_eq!(
            aus,
            vec![
                NoteAn { kanal: 0, ton: 60, anschlag: 1.0 },
                NoteAn { kanal: 1, ton: 62, anschlag: 1.0 },
                NoteAus { kanal: 1, ton: Some(62), anschlag: 0.0 },
                NoteAn { kanal: 0, ton: 64, anschlag: 1.0 },
                NoteAus { kanal: 0, ton: Some(60), anschlag: 0.0 },
                NoteAn { kanal: 0, ton: 60, anschlag: 1.0 },
                NoteAus { kanal: 0, ton: Some(60), anschlag: 0.0 },
                NoteAus { kanal: 0, ton: Some(64), anschlag: 0.0 },
            ]
        );
        // danach wirkt ein Note-Off wieder sofort
        assert_eq!(lauf(&mut u, &[[0x90, 70, 127], [0x80, 70, 64]]).len(), 2);
        // alle Noten aus
        assert_eq!(lauf(&mut u, &[[0xB2, 123, 0]]), vec![NoteAus { kanal: 2, ton: None, anschlag: 0.0 }]);
    }
}
