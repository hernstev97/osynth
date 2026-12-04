//! Zeitachse und Mixer-Rechnung.
//!
//! ## Zeit
//! Der Kern zählt die Abspielposition in **Samples der Zeitachse** (`i64`). Schläge und Samples
//! hängen über die Tempo-Karte zusammen ([`Zeitachse`]): `sample(b) = versatz + round(S(b))`.
//! Jedes Ereignis (Note, Clip-Anfang, Klick) bekommt so genau ein Sample, egal wie die Blöcke
//! liegen. Ändert sich die Karte, wird an der aktuellen Position neu angeschlossen.
//!
//! ## Pan
//! * **Mono-Quellen** (Audiospur mit nur Mono-Samples bzw. Mono-Eingang): Gesetz mit gleicher
//!   Leistung, Mitte −3 dB je Seite (`cos`/`sin`). Ganz links: links 0 dB, rechts still.
//! * **Stereo-Quellen** (Instrumente, Stereo-Samples, Busse, Master): **Balance** wie in Logic.
//!   Mitte 0 dB auf beiden Seiten, Drehen dämpft nur die Gegenseite (Sinus-Verlauf, halb
//!   gedreht −3 dB, ganz gedreht still). So ändert ein Stereo-Signal in der Mitte seinen Pegel nicht.
use osynth_modell::{Takt, Taktart, Takte, Zeitkarte};
use std::f32::consts::FRAC_PI_2;
use std::f32::consts::FRAC_PI_4;

/// Ein Stück der Tempo-Karte in Samples: festes Tempo oder Rampe.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Abschnitt {
    /// Schlag am Anfang
    b0: f64,
    /// Samples am Anfang (ungerundet, ohne `versatz`)
    s0: f64,
    /// Samples pro Schlag am Anfang
    spb: f64,
    /// Tempo am Anfang und Änderung je Schlag (0 = festes Tempo)
    bpm: f64,
    m: f64,
}

impl Abschnitt {
    /// Samples (ungerundet) am Schlag `b`.
    #[inline]
    fn roh(&self, b: f64, sr: f64) -> f64 {
        let u = if b.is_finite() { b - self.b0 } else { 0.0 };
        if self.m.abs() < 1e-12 || !self.m.is_finite() || u < 0.0 {
            self.s0 + u * self.spb
        } else {
            let arg = (self.m * u / self.bpm).max(-1.0 + 1e-15);
            self.s0 + sr * 60.0 / self.m * arg.ln_1p()
        }
    }

    /// Schlag am (ungerundeten) Sample `x`.
    #[inline]
    fn schlag(&self, x: f64, sr: f64) -> f64 {
        let d = if x.is_finite() { x - self.s0 } else { 0.0 };
        if self.m.abs() < 1e-12 || !self.m.is_finite() || d < 0.0 {
            self.b0 + d / self.spb
        } else {
            let arg = (self.m * d / sr / 60.0).clamp(-700.0, 700.0);
            self.b0 + self.bpm * arg.exp_m1() / self.m
        }
    }
}

/// Zeitachse des Kerns: Schläge ↔ Samples über die Tempo-Karte (OSY-23).
///
/// `sample(b) = versatz + round(S(b))`, wobei `S` die Tempo-Karte in Samples ist (Rampen exakt
/// integriert). Jedes Ereignis bekommt so genau ein Sample, egal wie die Blöcke liegen. Ändert
/// sich die Karte während des Laufens, hält `versatz` die aktuelle Position am selben Schlag
/// fest. Ohne Tempowechsel und ab Position 0 ist `sample(b) = round(b · spb)` wie vor OSY-23.
///
/// Lesen (`sample`, `schlag`, `spb_bei`, `takt_bei`) reserviert nichts. Bauen und Freigeben
/// gehören in die Steuerung; der Kern bekommt eine fertige Achse und gibt die alte zurück.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Zeitachse {
    abtastrate: f64,
    tab: Vec<Abschnitt>,
    versatz: i64,
    /// Takte und Tempo zum Nachschlagen (Metronom, Transport-Info der Plugins)
    karte: Zeitkarte,
}

impl Zeitachse {
    /// Festes Tempo, 4/4.
    pub fn neu(abtastrate: f64, tempo: f64) -> Self {
        Zeitachse::aus_karte(abtastrate, Zeitkarte::fest(tempo, Taktart::default()))
    }

    /// Aus der Tempo-Karte des Projekts. Reserviert Speicher: nur in der Steuerung aufrufen.
    pub fn aus_karte(abtastrate: f64, karte: Zeitkarte) -> Self {
        let mut tab = Vec::with_capacity(karte.stuecke().len());
        let mut s0 = 0.0f64;
        for st in karte.stuecke() {
            let a = Abschnitt { b0: st.von, s0, spb: abtastrate * 60.0 / st.bpm_von, bpm: st.bpm_von, m: st.steigung() };
            if st.bis.is_finite() {
                s0 = a.roh(st.bis, abtastrate);
            }
            tab.push(a);
        }
        Zeitachse { abtastrate, tab, versatz: 0, karte }
    }

    #[inline]
    fn roh(&self, schlag: f64) -> f64 {
        let b = if schlag.is_finite() { schlag.clamp(-1e12, 1e12) } else { 0.0 };
        let i = self.tab.partition_point(|a| a.b0 <= b).max(1) - 1;
        self.tab[i].roh(b, self.abtastrate)
    }

    #[inline]
    pub fn sample(&self, schlag: f64) -> i64 {
        let s = self.roh(schlag);
        let r = if s.is_finite() { s.round() as i64 } else { 0 };
        self.versatz.saturating_add(r)
    }

    #[inline]
    pub fn schlag(&self, sample: i64) -> f64 {
        let x = sample.saturating_sub(self.versatz) as f64;
        let i = self.tab.partition_point(|a| a.s0 <= x).max(1) - 1;
        self.tab[i].schlag(x, self.abtastrate)
    }

    /// Samples pro Schlag an der Stelle `sample`.
    #[inline]
    pub fn spb_bei(&self, sample: i64) -> f64 {
        if self.tab.len() == 1 {
            return self.tab[0].spb;
        }
        self.abtastrate * 60.0 / self.karte.tempo_bei(self.schlag(sample))
    }

    /// Länge von `laenge` Schlägen ab `von` in Samples (ungerundet). Bei festem Tempo genau
    /// `laenge · spb` wie vor OSY-23, sonst der Abstand auf der Tempo-Karte.
    #[inline]
    pub fn dauer(&self, von: f64, laenge: f64) -> f64 {
        if self.tab.len() == 1 {
            return laenge * self.tab[0].spb;
        }
        self.roh(von + laenge) - self.roh(von)
    }

    /// Tempo an der Stelle `schlag`.
    #[inline]
    pub fn tempo_bei(&self, schlag: f64) -> f64 {
        self.karte.tempo_bei(schlag)
    }

    /// Takt, in dem `schlag` liegt (Metronom, Einzähler, Transport-Info).
    #[inline]
    pub fn takt_bei(&self, schlag: f64) -> Takt {
        self.karte.takt_bei(schlag)
    }

    #[inline]
    pub fn takt(&self, nummer: i64) -> Takt {
        self.karte.takt(nummer)
    }

    /// Eine Taktart und ein Tempo im ganzen Song (dann rechnen Kern und Metronom wie vor OSY-23).
    #[inline]
    pub fn fest(&self) -> bool {
        self.tab.len() == 1 && self.karte.taktart_fest()
    }

    /// Diese (neue) Achse an die Stelle der `alten` setzen: Die Position `jetzt` bleibt am
    /// selben Schlag. Reserviert nichts.
    pub fn anschliessen(&mut self, alte: &Zeitachse, jetzt: i64) {
        let b = alte.schlag(jetzt);
        self.versatz = jetzt - self.roh(b).round() as i64;
    }

    /// Neues festes Tempo ab der Position `jetzt` (Sample der Zeitachse). Nur für Achsen mit
    /// festem Tempo (Tests und Werkzeuge); der Kern bekommt sonst eine neue Achse.
    #[allow(dead_code)]
    pub fn tempo_setzen(&mut self, abtastrate: f64, tempo: f64, jetzt: i64) {
        let b = self.schlag(jetzt);
        let karte = Zeitkarte::fest(tempo, self.karte.taktart_anfang());
        let mut neu = Zeitachse::aus_karte(abtastrate, karte);
        neu.versatz = jetzt - neu.roh(b).round() as i64;
        *self = neu;
    }
}

/// Pan-Faktoren (links, rechts) für `pan` in −1…+1.
#[inline]
pub(crate) fn pan_faktoren(pan: f32, mono: bool) -> (f32, f32) {
    let p = if pan.is_finite() { pan.clamp(-1.0, 1.0) } else { 0.0 };
    if mono {
        let w = (p + 1.0) * FRAC_PI_4;
        (w.cos(), w.sin())
    } else if p > 0.0 {
        ((p * FRAC_PI_2).cos(), 1.0)
    } else {
        (1.0, (-p * FRAC_PI_2).cos())
    }
}

/// `x *= g`, linear von `von` nach `nach` über den Block.
#[inline]
pub(crate) fn rampe_anwenden(x: &mut [f32], von: f32, nach: f32) {
    let n = x.len();
    if n == 0 {
        return;
    }
    if von == nach {
        if nach != 1.0 {
            for v in x {
                *v *= nach;
            }
        }
        return;
    }
    let d = (nach - von) / n as f32;
    for (i, v) in x.iter_mut().enumerate() {
        *v *= von + d * (i + 1) as f32;
    }
}

/// `ziel += quelle · g`, linear von `von` nach `nach` über den Block.
#[inline]
pub(crate) fn rampe_addieren(quelle: &[f32], ziel: &mut [f32], von: f32, nach: f32) {
    let n = quelle.len().min(ziel.len());
    if n == 0 || (von == 0.0 && nach == 0.0) {
        return;
    }
    if von == nach {
        for i in 0..n {
            ziel[i] += quelle[i] * nach;
        }
        return;
    }
    let d = (nach - von) / n as f32;
    for i in 0..n {
        ziel[i] += quelle[i] * (von + d * (i + 1) as f32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zeitachse_eindeutig() {
        let mut z = Zeitachse::neu(48000.0, 120.0);
        assert_eq!(z.sample(1.0), 24000);
        assert_eq!(z.sample(0.25), 6000);
        assert!((z.schlag(36000) - 1.5).abs() < 1e-12);
        z.tempo_setzen(48000.0, 60.0, 48000);
        // bei Schlag 2 verankert, jetzt 48000 Samples pro Schlag
        assert_eq!(z.sample(2.0), 48000);
        assert_eq!(z.sample(3.0), 96000);
    }

    fn tp(schlag: f64, bpm: f64, rampe: bool) -> osynth_modell::TempoPunkt {
        osynth_modell::TempoPunkt { schlag, bpm, rampe }
    }

    /// Ohne Tempowechsel rechnet die Achse bitgleich wie die Formel vor OSY-23.
    #[test]
    fn festes_tempo_wie_vorher() {
        for (sr, tempo) in [(48000.0, 120.0), (44100.0, 127.3), (96000.0, 87.0), (48000.0, 174.0)] {
            let z = Zeitachse::neu(sr, tempo);
            let spb: f64 = sr * 60.0 / tempo;
            for i in -64..20000 {
                let b = i as f64 * 0.013 + (i % 7) as f64 / 3.0;
                assert_eq!(z.sample(b), (b * spb).round() as i64, "Schlag {b}");
            }
            for s in (-5000..5_000_000i64).step_by(977) {
                assert_eq!(z.schlag(s).to_bits(), (s as f64 / spb).to_bits(), "Sample {s}");
            }
            assert_eq!(z.dauer(3.7, 0.3).to_bits(), (0.3 * spb).to_bits());
            assert_eq!(z.spb_bei(12345).to_bits(), spb.to_bits());
        }
    }

    #[test]
    fn sprung_und_rampe() {
        // 120 bis Schlag 4, Rampe auf 60 bis Schlag 12, Sprung auf 180 bei Schlag 16
        let k = Zeitkarte::neu(120.0, Taktart::default(), &[tp(4.0, 120.0, false), tp(12.0, 60.0, true), tp(16.0, 180.0, false)], &[]);
        let z = Zeitachse::aus_karte(48000.0, k.clone());
        assert_eq!(z.sample(4.0), 96000);
        // jeder Schlag liegt auf dem Sample, das die Karte in Sekunden vorgibt
        for i in 0..2000 {
            let b = i as f64 * 0.0125;
            assert_eq!(z.sample(b), (k.sekunde(b) * 48000.0).round() as i64, "Schlag {b}");
        }
        // Rampe 120 → 60 über 8 Schläge: 8 · ln 2 Sekunden
        let ende = 96000.0 + 48000.0 * 8.0 * 2f64.ln();
        assert_eq!(z.sample(12.0), ende.round() as i64);
        assert_eq!(z.sample(16.0), (ende + 4.0 * 48000.0).round() as i64);
        assert_eq!(z.sample(17.0), (ende + 4.0 * 48000.0 + 16000.0).round() as i64);
        // hin und zurück auf weniger als ein Sample genau, auch über die Grenzen
        for s in (0..z.sample(20.0)).step_by(331) {
            let b = z.schlag(s);
            assert!((z.sample(b) - s).abs() <= 1, "Sample {s} → Schlag {b} → {}", z.sample(b));
        }
        assert!((z.spb_bei(z.sample(8.0)) - 48000.0 * 60.0 / 90.0).abs() < 1.0);
        assert_eq!(z.spb_bei(z.sample(18.0)), 16000.0);
        // Länge über die Grenze hinweg
        assert!((z.dauer(15.0, 2.0) - (48000.0 + 16000.0)).abs() < 1e-6);
        // Einzähler vor Schlag 0 mit dem Tempo des Songanfangs
        assert_eq!(z.sample(-4.0), -96000);
        assert_eq!(z.schlag(-48000), -2.0);
    }

    #[test]
    fn neue_karte_haelt_die_position() {
        let alt = Zeitachse::neu(48000.0, 120.0);
        let jetzt = 100_000; // Schlag 4,1666…
        let b = alt.schlag(jetzt);
        let mut neu = Zeitachse::aus_karte(48000.0, Zeitkarte::neu(90.0, Taktart::default(), &[tp(2.0, 150.0, true)], &[]));
        neu.anschliessen(&alt, jetzt);
        assert!((neu.schlag(jetzt) - b).abs() < 1e-4, "{} statt {b}", neu.schlag(jetzt));
        assert_eq!(neu.sample(b), jetzt);
        // danach läuft es mit 150 BPM weiter: 19200 Samples je Schlag
        assert_eq!(neu.sample(b + 1.0) - jetzt, 19200);
    }

    #[test]
    fn pan_gesetze() {
        let (l, r) = pan_faktoren(0.0, true);
        assert!((20.0 * l.log10() + 3.0103).abs() < 0.01);
        assert!((l - r).abs() < 1e-6);
        let (l, r) = pan_faktoren(-1.0, true);
        assert!((l - 1.0).abs() < 1e-6 && r.abs() < 1e-6);
        assert_eq!(pan_faktoren(0.0, false), (1.0, 1.0));
        let (l, r) = pan_faktoren(1.0, false);
        assert!(l.abs() < 1e-6 && r == 1.0);
        let (l, r) = pan_faktoren(-0.5, false);
        assert_eq!(l, 1.0);
        assert!((20.0 * r.log10() + 3.0103).abs() < 0.01);
    }
}
