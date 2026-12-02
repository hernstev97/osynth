//! Das Prüfgerät im Zeitbereich: rechnet Blöcke, Stereo, mit getrenntem Zustand je Kanal.
//!
//! Rechnen, Zurücksetzen und Umstellen ([`Geraet::einstellen`]) reservieren keinen Speicher; das
//! Gerät läuft auch im Audio-Thread des Plugin-Prozesses. Speicher brauchen nur die Verzögerung
//! (N Samples je Kanal) und der Kompressor (eine Viertelperiode je Kanal). Er wird beim Anlegen
//! geholt: [`Geraet::neu`] nimmt genau so viel, wie das Gerät braucht, [`Geraet::mit_vorrat`]
//! hält einen Vorrat für spätere Umstellungen.
use super::filter::{Biquad, MAX_ABSCHNITTE, kette, linfir, weiche};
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
    /// `kamm` Samples Kammfilter, `viertel` = P/4, `norm` = 1 / (Verstärkung des Kammfilters)²
    Bandkompressor { schwelle_db: f64, steigung: f64, knie_db: f64, alpha_attack: f64, alpha_release: f64, kamm: usize, viertel: usize, norm: f64, sidechain: bool },
    /// 2·`halb` + 1 Koeffizienten in `Geraet::koeff`
    LinFir { halb: usize },
    /// Tief- und Hochpass nebeneinander; Ausgang = `g_tief` · tief + `g_hoch` · hoch
    Weiche { n: usize, tief: [Biquad; MAX_ABSCHNITTE], hoch: [Biquad; MAX_ABSCHNITTE], g_tief: f64, g_hoch: f64 },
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
    /// zweiter Zeiger je Kanal (Bandkompressor: Viertelperiode hinter dem Kammfilter)
    pos2: [usize; 2],
    /// Speicher der Biquads des Hochpass-Zweigs der Weiche je Kanal
    z2: [[[f64; 2]; MAX_ABSCHNITTE]; 2],
    /// Koeffizienten des FIR (Vorrat wie `ring`)
    koeff: Vec<f64>,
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
            pos2: [0; 2],
            z2: [[[0.0; 2]; MAX_ABSCHNITTE]; 2],
            koeff: vec![0.0; vorrat],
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
            Referenz::Bandkompressor { schwelle_db, ratio, knie_db, attack_s, release_s, periode, kamm, sidechain } => {
                // Verstärkung des Kammfilters 1 − z^(−kamm) bei der Frequenz des Auslösers
                let k = if kamm == 0 { 1.0 } else { 2.0 * (std::f64::consts::PI * (kamm % periode) as f64 / periode as f64).sin().abs() };
                Kern::Bandkompressor {
                    schwelle_db,
                    steigung: 1.0 / ratio,
                    knie_db,
                    alpha_attack: (-1.0 / (attack_s * fs)).exp(),
                    alpha_release: (-1.0 / (release_s * fs)).exp(),
                    kamm: kamm as usize,
                    viertel: (periode / 4) as usize,
                    norm: 1.0 / (k * k),
                    sidechain,
                }
            }
            Referenz::LinFir { f0, samples } => {
                linfir(f0, samples as usize, fs, &mut self.koeff);
                Kern::LinFir { halb: samples as usize }
            }
            Referenz::Weiche { f0, typ, zweig } => {
                let (t, h) = (weiche(false, typ, f0, fs), weiche(true, typ, f0, fs));
                let (mut tief, mut hoch) = ([Biquad::EINS; MAX_ABSCHNITTE], [Biquad::EINS; MAX_ABSCHNITTE]);
                tief[..t.abschnitte().len()].copy_from_slice(t.abschnitte());
                hoch[..h.abschnitte().len()].copy_from_slice(h.abschnitte());
                let (g_tief, g_hoch) = super::weichen_anteile(zweig);
                Kern::Weiche { n: t.abschnitte().len(), tief, hoch, g_tief, g_hoch }
            }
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
        self.pos2 = [0; 2];
        self.z2 = [[[0.0; 2]; MAX_ABSCHNITTE]; 2];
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
        self.kanal_mit(kanal, puffer, None);
    }

    /// Wie [`Geraet::kanal`], dazu derselbe Kanal des Neben-Eingangs (Sidechain), gleich lang wie
    /// `puffer`. Nur der Bandkompressor mit `sidechain` hört darauf; ohne Neben-Eingang sieht
    /// sein Detektor Stille.
    pub fn kanal_mit(&mut self, kanal: usize, puffer: &mut [f32], neben: Option<&[f32]>) {
        let c = kanal.min(1);
        match self.kern {
            Kern::Bandkompressor { schwelle_db, steigung, knie_db, alpha_attack, alpha_release, kamm, viertel, norm, sidechain } => {
                if viertel == 0 {
                    return;
                }
                let (ring_kamm, ring_viertel) = self.ring[c][..kamm + viertel].split_at_mut(kamm);
                let (mut pos, mut pos2) = (self.pos[c], self.pos2[c]);
                let mut g = self.g[c];
                for (i, x) in puffer.iter_mut().enumerate() {
                    let v = *x as f64;
                    let roh: f32 = if sidechain { neben.and_then(|s| s.get(i)).copied().unwrap_or(0.0) } else { *x };
                    // Kammfilter: d[n] − d[n − kamm]
                    let d = if kamm == 0 {
                        roh as f64
                    } else {
                        let alt = ring_kamm[pos] as f64;
                        ring_kamm[pos] = roh;
                        pos += 1;
                        if pos == kamm {
                            pos = 0;
                        }
                        roh as f64 - alt
                    };
                    let viertel_davor = ring_viertel[pos2] as f64;
                    ring_viertel[pos2] = d as f32;
                    pos2 += 1;
                    if pos2 == viertel {
                        pos2 = 0;
                    }
                    let e2 = (d * d + viertel_davor * viertel_davor) * norm;
                    let pegel = (10.0 * e2.log10()).max(-200.0);
                    let soll = sollminderung(pegel, schwelle_db, steigung, knie_db);
                    let alpha = if soll < g { alpha_attack } else { alpha_release };
                    g = alpha * g + (1.0 - alpha) * soll;
                    *x = (v * 10f64.powf(g / 20.0)) as f32;
                }
                self.pos[c] = pos;
                self.pos2[c] = pos2;
                self.g[c] = g;
            }
            Kern::LinFir { halb } => {
                let n = 2 * halb + 1;
                let ring = &mut self.ring[c][..n];
                let koeff = &self.koeff[..n];
                let mut pos = self.pos[c];
                for x in puffer.iter_mut() {
                    // ring[pos] wird das neueste Sample; davor liegen die älteren, rückwärts
                    ring[pos] = *x;
                    let mut summe = 0.0f64;
                    let (vorn, hinten) = ring.split_at(pos + 1);
                    // x[n − i] für i = 0 … pos, dann weiter am Ende des Rings
                    for (h, v) in koeff.iter().zip(vorn.iter().rev().chain(hinten.iter().rev())) {
                        summe += h * *v as f64;
                    }
                    *x = summe as f32;
                    pos += 1;
                    if pos == n {
                        pos = 0;
                    }
                }
                self.pos[c] = pos;
            }
            Kern::Weiche { n, tief, hoch, g_tief, g_hoch } => {
                let (zt, zh) = (&mut self.z[c], &mut self.z2[c]);
                for x in puffer.iter_mut() {
                    let (mut t, mut h) = (*x as f64, *x as f64);
                    for (a, z) in tief[..n].iter().zip(zt.iter_mut()) {
                        t = a.schritt(z, t);
                    }
                    for (a, z) in hoch[..n].iter().zip(zh.iter_mut()) {
                        h = a.schritt(z, h);
                    }
                    *x = (g_tief * t + g_hoch * h) as f32;
                }
            }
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
