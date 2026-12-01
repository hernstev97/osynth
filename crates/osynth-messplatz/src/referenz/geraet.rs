//! Das Prüfgerät im Zeitbereich: rechnet Blöcke, Stereo, mit getrenntem Zustand je Kanal.
//!
//! Rechnen, Zurücksetzen und Umstellen ([`Geraet::einstellen`]) reservieren keinen Speicher; das
//! Gerät läuft auch im Audio-Thread des Plugin-Prozesses. Speicher brauchen nur die Verzögerung
//! (N Samples je Kanal) und der Kompressor (eine Viertelperiode je Kanal). Er wird beim Anlegen
//! geholt: [`Geraet::neu`] nimmt genau so viel, wie das Gerät braucht, [`Geraet::mit_vorrat`]
//! hält einen Vorrat für spätere Umstellungen.
use super::filter::{Biquad, MAX_ABSCHNITTE, kette};
use super::{Referenz, ReferenzFehler};

/// Was je Sample zu rechnen ist, mit allen vorab ausgerechneten Festwerten.
#[derive(Clone, Copy, Debug)]
enum Kern {
    Durch,
    Verzoegerung,
    Filter { n: usize, abschnitte: [Biquad; MAX_ABSCHNITTE] },
    Kubik,
    Clip { schwelle: f64 },
    Tanh { drive: f64 },
    Kompressor { schwelle_db: f64, steigung: f64, knie_db: f64, alpha_attack: f64, alpha_release: f64, aufholung_db: f64 },
}

/// Ein Prüfgerät für eine Abtastrate.
#[derive(Clone, Debug)]
pub struct Geraet {
    referenz: Referenz,
    abtastrate: u32,
    kern: Kern,
    /// Speicher der Biquads je Kanal
    z: [[[f64; 2]; MAX_ABSCHNITTE]; 2],
    /// geglättete Pegelminderung des Kompressors in dB je Kanal (≤ 0)
    g: [f64; 2],
    /// Ringpuffer je Kanal (Verzögerung: N Samples, Kompressor: P/4 Samples); nur die ersten
    /// `ring_n` Plätze sind in Gebrauch
    ring: [Vec<f32>; 2],
    ring_n: usize,
    pos: [usize; 2],
}

/// Sollminderung c = y(p) − p des Kompressors (≤ 0) für den Detektorpegel `p` in dB.
#[inline]
fn sollminderung(p: f64, schwelle_db: f64, steigung: f64, knie_db: f64) -> f64 {
    let unten = schwelle_db - knie_db / 2.0;
    let oben = schwelle_db + knie_db / 2.0;
    if p <= unten {
        0.0
    } else if p < oben {
        let d = p - unten;
        (steigung - 1.0) * (d * d) / (2.0 * knie_db)
    } else {
        (steigung - 1.0) * (p - schwelle_db)
    }
}

impl Geraet {
    /// Gerät anlegen. Ungültige Werte ergeben einen Fehler (siehe [`Referenz::pruefen`]).
    pub fn neu(referenz: &Referenz, abtastrate: u32) -> Result<Geraet, ReferenzFehler> {
        referenz.pruefen(abtastrate)?;
        let mut g = Geraet::mit_vorrat(referenz.speicher());
        g.einstellen(referenz, abtastrate)?;
        Ok(g)
    }

    /// Durchleitung mit einem Vorrat von `vorrat` Samples je Kanal für spätere Umstellungen auf
    /// eine Verzögerung (bis `vorrat` Samples) oder einen Kompressor (Periode bis 4 · `vorrat`).
    pub fn mit_vorrat(vorrat: usize) -> Geraet {
        Geraet {
            referenz: Referenz::Durch,
            abtastrate: 1,
            kern: Kern::Durch,
            z: [[[0.0; 2]; MAX_ABSCHNITTE]; 2],
            g: [0.0; 2],
            ring: [vec![0.0; vorrat], vec![0.0; vorrat]],
            ring_n: 0,
            pos: [0; 2],
        }
    }

    /// Auf ein anderes Gerät umstellen, mit leerem Zustand. Reserviert keinen Speicher; reicht
    /// der Vorrat nicht, gibt es einen Fehler. Bei einem Fehler bleibt das Gerät, wie es war.
    pub fn einstellen(&mut self, referenz: &Referenz, abtastrate: u32) -> Result<(), ReferenzFehler> {
        referenz.pruefen(abtastrate)?;
        let noetig = referenz.speicher();
        if noetig > self.vorrat() {
            return Err(ReferenzFehler::Vorrat { noetig, vorhanden: self.vorrat() });
        }
        let fs = abtastrate as f64;
        let kern = match *referenz {
            Referenz::Durch => Kern::Durch,
            Referenz::Verzoegerung { .. } => Kern::Verzoegerung,
            Referenz::Kubik => Kern::Kubik,
            Referenz::Clip { schwelle } => Kern::Clip { schwelle },
            Referenz::Tanh { drive } => Kern::Tanh { drive },
            Referenz::Kompressor { schwelle_db, ratio, knie_db, attack_s, release_s, aufholung_db, .. } => Kern::Kompressor {
                schwelle_db,
                steigung: 1.0 / ratio,
                knie_db,
                alpha_attack: (-1.0 / (attack_s * fs)).exp(),
                alpha_release: (-1.0 / (release_s * fs)).exp(),
                aufholung_db,
            },
            Referenz::Glocke { .. } | Referenz::TiefenShelf { .. } | Referenz::HoehenShelf { .. } | Referenz::Hochpass { .. } | Referenz::Tiefpass { .. } => {
                // `pruefen` war erfolgreich, also gibt es die Kette
                let Some(k) = kette(referenz, abtastrate)? else { return Err(ReferenzFehler::Abtastrate) };
                let mut abschnitte = [Biquad::EINS; MAX_ABSCHNITTE];
                abschnitte[..k.abschnitte().len()].copy_from_slice(k.abschnitte());
                Kern::Filter { n: k.abschnitte().len(), abschnitte }
            }
        };
        self.referenz = referenz.clone();
        self.abtastrate = abtastrate;
        self.kern = kern;
        self.ring_n = noetig;
        self.zuruecksetzen();
        Ok(())
    }

    /// Zustand leeren (Filter, Ringpuffer, Pegelminderung), Einstellung behalten.
    pub fn zuruecksetzen(&mut self) {
        self.z = [[[0.0; 2]; MAX_ABSCHNITTE]; 2];
        self.g = [0.0; 2];
        self.pos = [0; 2];
        for r in self.ring.iter_mut() {
            r[..self.ring_n].fill(0.0);
        }
    }

    /// Latenz in Samples: N bei der Verzögerung, sonst 0.
    pub fn latenz(&self) -> u32 {
        self.referenz.latenz()
    }

    pub fn referenz(&self) -> &Referenz {
        &self.referenz
    }

    pub fn abtastrate(&self) -> u32 {
        self.abtastrate
    }

    /// Größe des Vorrats in Samples je Kanal.
    pub fn vorrat(&self) -> usize {
        self.ring[0].len()
    }

    /// Einen Block rechnen, an Ort und Stelle. Beide Kanäle haben eigenen Zustand.
    pub fn rechnen(&mut self, links: &mut [f32], rechts: &mut [f32]) {
        self.kanal(0, links);
        self.kanal(1, rechts);
    }

    /// Einen Block eines Kanals rechnen (0 = links, 1 = rechts), an Ort und Stelle.
    pub fn kanal(&mut self, kanal: usize, puffer: &mut [f32]) {
        let c = kanal.min(1);
        match self.kern {
            Kern::Durch => {}
            Kern::Verzoegerung => {
                let n = self.ring_n;
                if n == 0 {
                    return;
                }
                let ring = &mut self.ring[c][..n];
                let mut pos = self.pos[c];
                for x in puffer.iter_mut() {
                    // heraus kommt, was vor N Samples hineinging
                    std::mem::swap(&mut ring[pos], x);
                    pos += 1;
                    if pos == n {
                        pos = 0;
                    }
                }
                self.pos[c] = pos;
            }
            Kern::Filter { n, abschnitte } => {
                let z = &mut self.z[c];
                for x in puffer.iter_mut() {
                    let mut v = *x as f64;
                    for (a, z) in abschnitte[..n].iter().zip(z.iter_mut()) {
                        v = a.schritt(z, v);
                    }
                    *x = v as f32;
                }
            }
            Kern::Kubik => {
                for x in puffer.iter_mut() {
                    let v = *x as f64;
                    *x = (v - v * v * v / 3.0) as f32;
                }
            }
            Kern::Clip { schwelle } => {
                for x in puffer.iter_mut() {
                    *x = (*x as f64).max(-schwelle).min(schwelle) as f32;
                }
            }
            Kern::Tanh { drive } => {
                for x in puffer.iter_mut() {
                    *x = (drive * *x as f64).tanh() as f32;
                }
            }
            Kern::Kompressor { schwelle_db, steigung, knie_db, alpha_attack, alpha_release, aufholung_db } => {
                let n = self.ring_n;
                if n == 0 {
                    return;
                }
                let ring = &mut self.ring[c][..n];
                let mut pos = self.pos[c];
                let mut g = self.g[c];
                for x in puffer.iter_mut() {
                    let v = *x as f64;
                    let viertel = ring[pos] as f64;
                    ring[pos] = *x;
                    pos += 1;
                    if pos == n {
                        pos = 0;
                    }
                    let e2 = v * v + viertel * viertel;
                    let pegel = (10.0 * e2.log10()).max(-200.0);
                    let soll = sollminderung(pegel, schwelle_db, steigung, knie_db);
                    let alpha = if soll < g { alpha_attack } else { alpha_release };
                    g = alpha * g + (1.0 - alpha) * soll;
                    *x = (v * 10f64.powf((g + aufholung_db) / 20.0)) as f32;
                }
                self.pos[c] = pos;
                self.g[c] = g;
            }
        }
    }
}
