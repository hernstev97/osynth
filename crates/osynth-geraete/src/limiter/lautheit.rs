//! Lautheitsmessung nach ITU-R BS.1770-4 und EBU R 128 für Stereo: momentan (400 ms), Kurzzeit
//! (3 s), integriert mit beiden Toren, Lautheitsbereich (LRA nach EBU Tech 3342) und die
//! Höchstwerte.
//!
//! ## Rechenweg (B)
//! * **K-Bewertung** je Kanal: Höhen-Kuhschwanz (+4 dB, 1682 Hz) und Hochpass (38 Hz). Die
//!   Koeffizienten der Empfehlung gelten für 48 kHz; für andere Raten werden die analogen
//!   Vorbilder der beiden Filter bilinear umgerechnet (Frequenz, Güte und Gain aus den
//!   48-kHz-Koeffizienten zurückgerechnet), bei 48 kHz ergibt das die abgedruckten Werte auf
//!   besser als 1e-9 (Test).
//! * **Leistung** je Kanal als Mittel der Quadrate, beide Kanäle mit Gewicht 1 addiert,
//!   Lautheit `−0,691 + 10·log10(Leistung)` LUFS.
//! * **Zeitraster:** Teilblöcke von 10 ms. Momentan ist das Mittel über die letzten 40
//!   Teilblöcke, Kurzzeit über die letzten 300; beide sind damit 100-mal je Sekunde neu. Ein
//!   Torblock ist 400 ms lang und beginnt alle 100 ms (75 % Überlappung). Das feine Raster
//!   braucht es für die Höchstwerte: Ein Ton von 400 ms Dauer fällt so bis auf 5 ms in ein
//!   Fenster (Fehler höchstens 0,06 LU; EBU Tech 3341 verlangt ±0,1).
//! * **Integriert:** absolutes Tor bei −70 LUFS, dann relatives Tor 10 LU unter dem Mittel der
//!   Blöcke über dem absoluten Tor; das Ergebnis ist das Leistungsmittel der Blöcke über beiden.
//! * **Lautheitsbereich:** Kurzzeitwerte alle 100 ms, absolutes Tor −70 LUFS, relatives Tor
//!   20 LU unter ihrem Leistungsmittel; Bereich = 95. Perzentil − 10. Perzentil.
//!
//! ## Tor ohne Speicherreservierung
//! Statt alle Blöcke aufzuheben, zählt ein Histogramm mit 1600 Fächern von 0,05 LU zwischen −70 und
//! +10 LUFS je Fach die Blöcke und summiert ihre Leistung. Das Mittel über die Fächer oberhalb
//! des relativen Tors ist damit genau; nur die Entscheidung am Tor selbst ist auf 0,05 LU
//! gerastert (das Fach, in dem das Tor liegt, zählt ganz mit, wenn seine Mitte darüber liegt).
//! Die Messung kann so beliebig lange laufen. Geprüft gegen die erzeugbaren Signale aus
//! EBU Tech 3341 und 3342 mit deren Toleranzen (`tests/limiter_lautheit.rs`).
//!
//! ## Echtzeit
//! Reserviert beim Anlegen (zwei Histogramme, zusammen etwa 40 kB), danach nicht mehr. Je
//! Sample vier Biquads; je Teilblock 680 Additionen; die Tore rechnen zehnmal je Sekunde über
//! 1600 Fächer.
use std::f64::consts::PI;

/// Unter diesem Wert gilt eine Lautheit als „keine“ (Stille, noch nichts gemessen).
pub const KEINE: f32 = -200.0;

const TEILBLOCK_S: f64 = 0.010;
const TEILE_MOMENTAN: usize = 40;
const TEILE_KURZZEIT: usize = 300;
/// alle so viele Teilblöcke beginnt ein Torblock (100 ms)
const TEILE_TORSCHRITT: usize = 10;
const TOR_ABSOLUT: f64 = -70.0;
const FACH_LU: f64 = 0.05;
const FACH_UNTEN: f64 = -70.0;
/// Fächer von −70 bis +10 LUFS
const FAECHER: usize = 1600;

#[derive(Clone, Copy, Debug, Default)]
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    z: [f64; 2],
}

impl Biquad {
    #[inline]
    fn schritt(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

/// Die beiden Biquads der K-Bewertung für die Abtastrate `fs`: (Kuhschwanz, Hochpass).
/// Koeffizienten `(b0, b1, b2, a1, a2)`.
pub fn k_bewertung(fs: f64) -> [[f64; 5]; 2] {
    // Stufe 1: Höhen-Kuhschwanz
    let f0 = 1681.974450955533;
    let g = 3.999843853973347;
    let q = 0.7071752369554196;
    let k = (PI * f0 / fs).tan();
    let vh = 10f64.powf(g / 20.0);
    let vb = vh.powf(0.4996667741545416);
    let a0 = 1.0 + k / q + k * k;
    let stufe1 = [(vh + vb * k / q + k * k) / a0, 2.0 * (k * k - vh) / a0, (vh - vb * k / q + k * k) / a0, 2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0];
    // Stufe 2: Hochpass
    let f0 = 38.13547087602444;
    let q = 0.5003270373238773;
    let k = (PI * f0 / fs).tan();
    let a0 = 1.0 + k / q + k * k;
    let stufe2 = [1.0, -2.0, 1.0, 2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0];
    [stufe1, stufe2]
}

/// Leistung (Mittel der Quadrate, Summe beider Kanäle) → LUFS.
#[inline]
pub fn lufs(leistung: f64) -> f64 {
    if leistung > 1.0e-20 { -0.691 + 10.0 * leistung.log10() } else { KEINE as f64 }
}

#[cfg(test)]
fn leistung_aus_lufs(l: f64) -> f64 {
    10f64.powf((l + 0.691) / 10.0)
}

/// Histogramm über Lautheitswerte: je Fach Anzahl und Summe der Leistung.
struct Histogramm {
    anzahl: Box<[u32]>,
    leistung: Box<[f64]>,
    gesamt: u64,
}

impl Histogramm {
    fn neu() -> Histogramm {
        Histogramm { anzahl: vec![0; FAECHER].into_boxed_slice(), leistung: vec![0.0; FAECHER].into_boxed_slice(), gesamt: 0 }
    }

    fn leeren(&mut self) {
        self.anzahl.fill(0);
        self.leistung.fill(0.0);
        self.gesamt = 0;
    }

    /// Einen Block eintragen, wenn er über dem absoluten Tor liegt.
    fn eintragen(&mut self, leistung: f64) {
        let l = lufs(leistung);
        if l <= TOR_ABSOLUT {
            return;
        }
        let fach = (((l - FACH_UNTEN) / FACH_LU) as usize).min(FAECHER - 1);
        self.anzahl[fach] = self.anzahl[fach].saturating_add(1);
        self.leistung[fach] += leistung;
        self.gesamt += 1;
    }

    /// Mitte des Fachs in LUFS
    fn mitte(fach: usize) -> f64 {
        FACH_UNTEN + (fach as f64 + 0.5) * FACH_LU
    }

    /// Leistungsmittel aller Blöcke ab Fach `ab` und ihre Anzahl.
    fn mittel_ab(&self, ab: usize) -> (f64, u64) {
        let (mut summe, mut n) = (0.0, 0u64);
        for i in ab..FAECHER {
            summe += self.leistung[i];
            n += self.anzahl[i] as u64;
        }
        (if n > 0 { summe / n as f64 } else { 0.0 }, n)
    }

    /// Erstes Fach, dessen Mitte über `schwelle` LUFS liegt.
    fn fach_ueber(schwelle: f64) -> usize {
        let roh = (schwelle - FACH_UNTEN) / FACH_LU - 0.5;
        if roh < 0.0 { 0 } else { (roh.floor() as usize + 1).min(FAECHER) }
    }

    /// Mittel über dem relativen Tor: `abstand_lu` unter dem Mittel aller Blöcke im Histogramm.
    /// Liefert (LUFS, erstes Fach über dem Tor).
    fn mit_relativem_tor(&self, abstand_lu: f64) -> (f64, usize) {
        let (alle, n) = self.mittel_ab(0);
        if n == 0 {
            return (KEINE as f64, FAECHER);
        }
        let ab = Self::fach_ueber(lufs(alle) - abstand_lu);
        let (mittel, m) = self.mittel_ab(ab);
        (if m > 0 { lufs(mittel) } else { KEINE as f64 }, ab)
    }

    /// Lautheit, unter der der Anteil `p` (0…1) der Blöcke ab Fach `ab` liegt.
    fn perzentil(&self, ab: usize, p: f64) -> f64 {
        let n: u64 = self.anzahl[ab.min(FAECHER)..].iter().map(|a| *a as u64).sum();
        if n == 0 {
            return KEINE as f64;
        }
        // EBU Tech 3342: Rang = round((n − 1) · p), gezählt ab 0
        let rang = ((n - 1) as f64 * p).round() as u64;
        let mut lauf = 0u64;
        for i in ab..FAECHER {
            lauf += self.anzahl[i] as u64;
            if lauf > rang {
                return Self::mitte(i);
            }
        }
        Self::mitte(FAECHER - 1)
    }
}

/// Stand der Messung zum Lesen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lautheitswerte {
    /// momentan (400 ms), LUFS
    pub momentan: f32,
    /// Kurzzeit (3 s), LUFS
    pub kurzzeit: f32,
    /// integriert seit dem Zurücksetzen, LUFS ([`KEINE`], solange kein Block über dem Tor liegt)
    pub integriert: f32,
    /// Lautheitsbereich (LRA) in LU
    pub bereich_lu: f32,
    /// seine untere und obere Grenze in LUFS (10. und 95. Perzentil der Kurzzeitwerte über dem
    /// Tor, EBU Tech 3342); [`KEINE`], solange es keinen Bereich gibt
    pub bereich_von: f32,
    pub bereich_bis: f32,
    /// höchster momentaner Wert seit dem Zurücksetzen
    pub momentan_max: f32,
    /// höchster Kurzzeitwert seit dem Zurücksetzen
    pub kurzzeit_max: f32,
    /// K-bewerteter Pegel je Kanal über 400 ms, als Lautheit dieses Kanals allein (LUFS)
    pub kanal_momentan: [f32; 2],
    /// Dauer der Messung seit dem Zurücksetzen in Sekunden
    pub sekunden: f32,
}

impl Default for Lautheitswerte {
    fn default() -> Self {
        Lautheitswerte { momentan: KEINE, kurzzeit: KEINE, integriert: KEINE, bereich_lu: 0.0, bereich_von: KEINE, bereich_bis: KEINE, momentan_max: KEINE, kurzzeit_max: KEINE, kanal_momentan: [KEINE; 2], sekunden: 0.0 }
    }
}

/// Lautheitsmesser für ein Stereo-Signal. Siehe die Doku des Moduls.
pub struct Lautheitsmesser {
    fs: f64,
    filter: [[Biquad; 2]; 2],
    teil_laenge: usize,
    teil_zaehler: usize,
    teil_summe: [f64; 2],
    /// Leistungssummen der letzten Teilblöcke (Summe der Quadrate, nicht gemittelt), je Kanal
    ring: [Box<[f64]>; 2],
    ring_pos: usize,
    /// Noch verbleibende Teilblöcke mit Nicht-Null-Energie im 3-s-Ring (0 = Ring komplett leer)
    ring_aktiv: usize,
    /// gefüllte Teilblöcke seit dem Zurücksetzen
    teile: u64,
    tor: Histogramm,
    bereich: Histogramm,
    werte: Lautheitswerte,
}

impl Lautheitsmesser {
    pub fn neu(abtastrate: f64) -> Lautheitsmesser {
        let fs = abtastrate.max(1000.0);
        let k = k_bewertung(fs);
        let b = |c: [f64; 5]| Biquad { b: [c[0], c[1], c[2]], a: [c[3], c[4]], z: [0.0; 2] };
        Lautheitsmesser {
            fs,
            filter: [[b(k[0]), b(k[1])], [b(k[0]), b(k[1])]],
            teil_laenge: (fs * TEILBLOCK_S).round().max(1.0) as usize,
            teil_zaehler: 0,
            teil_summe: [0.0; 2],
            ring: [vec![0.0; TEILE_KURZZEIT].into_boxed_slice(), vec![0.0; TEILE_KURZZEIT].into_boxed_slice()],
            ring_pos: 0,
            ring_aktiv: 0,
            teile: 0,
            tor: Histogramm::neu(),
            bereich: Histogramm::neu(),
            werte: Lautheitswerte::default(),
        }
    }

    /// Messung von vorn beginnen (Filterzustände bleiben, damit nichts knackt).
    pub fn zuruecksetzen(&mut self) {
        self.teil_zaehler = 0;
        self.teil_summe = [0.0; 2];
        self.ring[0].fill(0.0);
        self.ring[1].fill(0.0);
        self.ring_pos = 0;
        self.ring_aktiv = 0;
        self.teile = 0;
        self.tor.leeren();
        self.bereich.leeren();
        self.werte = Lautheitswerte::default();
    }

    /// Auch die Filter leeren (nach einem Sprung im Transport).
    pub fn alles_zuruecksetzen(&mut self) {
        for kanal in self.filter.iter_mut() {
            for f in kanal.iter_mut() {
                f.z = [0.0; 2];
            }
        }
        self.zuruecksetzen();
    }

    /// Sind alle K-Bewertungs-Filter vollständig auf < 1e-18 abgeklungen?
    #[inline]
    pub fn filter_still(&self) -> bool {
        self.filter.iter().all(|ch| ch.iter().all(|f| f.z[0].abs() < 1.0e-18 && f.z[1].abs() < 1.0e-18))
    }

    /// Filterzustände auf exakt 0 leeren (Messung/Histogramme bleiben unberührt).
    pub fn filter_leeren(&mut self) {
        for kanal in self.filter.iter_mut() {
            for f in kanal.iter_mut() {
                f.z = [0.0; 2];
            }
        }
    }

    /// O(1)-Fortschritt über `n` stille Samples bei leeren K-Bewertungsfiltern (exakt identische
    /// Zeitstempel, Teilblöcke und Histogramme wie Sample-für-Sample).
    #[inline]
    pub fn vorruecken_stille(&mut self, mut n: usize) {
        if n == 0 {
            return;
        }
        // Solange noch Teilsumme oder Energie im 3-s-Ring liegt, Teilblock-Grenzen normal auswerten
        while n > 0 && (self.ring_aktiv > 0 || self.teil_summe[0] > 0.0 || self.teil_summe[1] > 0.0) {
            let bis_grenze = self.teil_laenge - self.teil_zaehler;
            if n < bis_grenze {
                self.teil_zaehler += n;
                return;
            }
            n -= bis_grenze;
            self.teilblock_fertig();
        }
        if n == 0 {
            return;
        }
        // Ring und Filter sind komplett 0: beliebig viele Teilblöcke in O(1) vorrücken
        let gesamt = self.teil_zaehler + n;
        let ganze = gesamt / self.teil_laenge;
        self.teil_zaehler = gesamt % self.teil_laenge;
        if ganze > 0 {
            self.teile += ganze as u64;
            self.ring_pos = (self.ring_pos + ganze) % TEILE_KURZZEIT;
            let w = &mut self.werte;
            w.momentan = KEINE;
            w.kurzzeit = KEINE;
            w.kanal_momentan = [KEINE; 2];
            w.sekunden = (self.teile as f64 * self.teil_laenge as f64 / self.fs) as f32;
        }
    }

    pub fn werte(&self) -> &Lautheitswerte {
        &self.werte
    }

    /// Summe der letzten `n` Teilblöcke eines Kanals
    fn summe(&self, kanal: usize, n: usize) -> f64 {
        let lang = TEILE_KURZZEIT;
        let mut s = 0.0;
        let mut k = self.ring_pos;
        for _ in 0..n {
            k = if k == 0 { lang - 1 } else { k - 1 };
            s += self.ring[kanal][k];
        }
        s
    }

    /// Ein Stereo-Sample. Liefert `true`, wenn ein Teilblock fertig wurde (neue Werte).
    #[inline]
    pub fn schritt(&mut self, l: f64, r: f64) -> bool {
        let x = [l, r];
        for k in 0..2 {
            let a = self.filter[k][0].schritt(x[k]);
            let b = self.filter[k][1].schritt(a);
            self.teil_summe[k] += b * b;
        }
        self.teil_zaehler += 1;
        if self.teil_zaehler < self.teil_laenge {
            return false;
        }
        self.teilblock_fertig();
        true
    }

    fn teilblock_fertig(&mut self) {
        let mut hat_energie = false;
        for k in 0..2 {
            let s = self.teil_summe[k];
            let v = if s.is_finite() { s } else { 0.0 };
            self.ring[k][self.ring_pos] = v;
            if v > 0.0 {
                hat_energie = true;
            }
            if !s.is_finite() {
                // Selbstheilung: ein NaN im Filter bliebe sonst für immer
                self.filter[k][0].z = [0.0; 2];
                self.filter[k][1].z = [0.0; 2];
            }
            self.teil_summe[k] = 0.0;
        }
        if hat_energie {
            self.ring_aktiv = TEILE_KURZZEIT;
        } else if self.ring_aktiv > 0 {
            self.ring_aktiv -= 1;
        }
        self.teil_zaehler = 0;
        self.ring_pos = (self.ring_pos + 1) % TEILE_KURZZEIT;
        self.teile += 1;

        let n_m = (TEILE_MOMENTAN * self.teil_laenge) as f64;
        let n_k = (TEILE_KURZZEIT * self.teil_laenge) as f64;
        let m = [self.summe(0, TEILE_MOMENTAN) / n_m, self.summe(1, TEILE_MOMENTAN) / n_m];
        let leistung_m = m[0] + m[1];
        let leistung_k = (self.summe(0, TEILE_KURZZEIT) + self.summe(1, TEILE_KURZZEIT)) / n_k;
        let w = &mut self.werte;
        w.momentan = lufs(leistung_m) as f32;
        w.kurzzeit = lufs(leistung_k) as f32;
        w.kanal_momentan = [lufs(m[0]) as f32, lufs(m[1]) as f32];
        w.sekunden = (self.teile as f64 * self.teil_laenge as f64 / self.fs) as f32;
        // Höchstwerte erst, wenn das Fenster einmal voll war (sonst zählt der Anlauf)
        if self.teile >= TEILE_MOMENTAN as u64 {
            w.momentan_max = w.momentan_max.max(w.momentan);
        }
        if self.teile >= TEILE_KURZZEIT as u64 {
            w.kurzzeit_max = w.kurzzeit_max.max(w.kurzzeit);
        }
        // alle 100 ms: Torblock (400 ms) und Kurzzeitwert für den Lautheitsbereich
        if self.teile % TEILE_TORSCHRITT as u64 == 0 {
            if self.teile >= TEILE_MOMENTAN as u64 {
                self.tor.eintragen(leistung_m);
                self.werte.integriert = self.tor.mit_relativem_tor(10.0).0 as f32;
            }
            if self.teile >= TEILE_KURZZEIT as u64 {
                self.bereich.eintragen(leistung_k);
                let (_, ab) = self.bereich.mit_relativem_tor(20.0);
                let (tief, hoch) = (self.bereich.perzentil(ab, 0.10), self.bereich.perzentil(ab, 0.95));
                let gibt = tief > KEINE as f64 && hoch > KEINE as f64;
                self.werte.bereich_lu = if gibt { (hoch - tief).max(0.0) as f32 } else { 0.0 };
                self.werte.bereich_von = if gibt { tief.min(hoch) as f32 } else { KEINE };
                self.werte.bereich_bis = if gibt { hoch as f32 } else { KEINE };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn k_bewertung_trifft_bei_48_khz_die_empfehlung() {
        // ITU-R BS.1770-4, Tabellen 1 und 2
        let k = k_bewertung(48_000.0);
        let soll1 = [1.53512485958697, -2.69169618940638, 1.19839281085285, -1.69065929318241, 0.73248077421585];
        let soll2 = [1.0, -2.0, 1.0, -1.99004745483398, 0.99007225036621];
        for i in 0..5 {
            assert!((k[0][i] - soll1[i]).abs() < 1e-9, "Stufe 1, Koeffizient {i}: {} statt {}", k[0][i], soll1[i]);
            assert!((k[1][i] - soll2[i]).abs() < 1e-9, "Stufe 2, Koeffizient {i}: {} statt {}", k[1][i], soll2[i]);
        }
    }

    #[test]
    fn k_bewertung_ist_bei_anderen_raten_dieselbe_kurve() {
        // Betrag bei 100 Hz, 1 kHz und 10 kHz: bei 44,1 und 96 kHz wie bei 48 kHz
        let betrag = |fs: f64, hz: f64| {
            let k = k_bewertung(fs);
            let w = 2.0 * PI * hz / fs;
            let mut db = 0.0;
            for c in k {
                let (zr, zi) = (w.cos(), -w.sin());
                let (z2r, z2i) = ((2.0 * w).cos(), -(2.0 * w).sin());
                let (nr, ni) = (c[0] + c[1] * zr + c[2] * z2r, c[1] * zi + c[2] * z2i);
                let (dr, di) = (1.0 + c[3] * zr + c[4] * z2r, c[3] * zi + c[4] * z2i);
                db += 10.0 * ((nr * nr + ni * ni) / (dr * dr + di * di)).log10();
            }
            db
        };
        assert!((betrag(48_000.0, 997.0) - 0.691).abs() < 0.01, "1 kHz: {} dB", betrag(48_000.0, 997.0));
        for hz in [100.0, 1000.0, 10_000.0] {
            let soll = betrag(48_000.0, hz);
            for fs in [44_100.0, 88_200.0, 96_000.0] {
                assert!((betrag(fs, hz) - soll).abs() < 0.03, "{hz} Hz bei {fs}: {} statt {soll}", betrag(fs, hz));
            }
        }
    }

    #[test]
    fn histogramm_tor_und_perzentile() {
        let mut h = Histogramm::neu();
        assert_eq!(h.mit_relativem_tor(10.0).0, KEINE as f64);
        // 10 Blöcke bei −20, 10 bei −40, 5 bei −80 (unter dem absoluten Tor)
        for _ in 0..10 {
            h.eintragen(leistung_aus_lufs(-20.0));
            h.eintragen(leistung_aus_lufs(-40.0));
        }
        for _ in 0..5 {
            h.eintragen(leistung_aus_lufs(-80.0));
        }
        assert_eq!(h.gesamt, 20);
        // Mittel aller: etwa −23; relatives Tor bei −33: nur die Blöcke bei −20 bleiben
        let (l, ab) = h.mit_relativem_tor(10.0);
        assert!((l + 20.0).abs() < 1e-6, "{l}");
        assert!(Histogramm::mitte(ab) > -33.1 && Histogramm::mitte(ab) < -32.9);
        // Perzentile über alles
        assert!((h.perzentil(0, 0.10) + 40.0).abs() < 0.03);
        assert!((h.perzentil(0, 0.95) + 20.0).abs() < 0.03);
    }
}
