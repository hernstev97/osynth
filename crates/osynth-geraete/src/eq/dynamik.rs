//! Dynamik eines EQ-Bands: Der Gain des Bands folgt dem Pegel in seinem Frequenzbereich.
//!
//! ```text
//! Quelle (eigenes Signal oder Sidechain, vor dem EQ)
//!   → Detektorfilter um die Bandfrequenz
//!   → Leistung, über den Takt gemittelt und einpolig geglättet → Pegel in dBFS
//!   → Kennlinie (Schwelle, weiches Knie, Spanne) → Anteil 0 … 1
//!   → Attack/Release → Versatz = Dynamik · Anteil
//! ```
//!
//! Der Versatz wird im Takt des EQ (alle 16 Samples) neu bestimmt; das Band entwirft damit
//! seine Koeffizienten neu und gleitet innerhalb des Takts linear dorthin. So gibt es weder
//! Zipper noch Seitenbänder vom Schalten.
//!
//! # Annahmen
//! FabFilter veröffentlicht weder Detektor noch Zeitkonstanten, Knie oder die Regel der
//! automatischen Schwelle (Recherche, Teil A2). Alles hier ist eigener Entwurf nach dem dort
//! beschriebenen gängigen Aufbau; die Stellgrößen stehen als Konstanten oben und sind nach
//! Gehör zu stimmen:
//!
//! * **Detektorfilter:** Glocke → Bandpass vierter Ordnung (zwei Stufen, 12 dB/Okt je Seite)
//!   bei der Bandfrequenz, so breit wie das Band (−3 dB bei der Güte des Bands, begrenzt auf
//!   [`DETEKTOR_Q_MIN`] … [`DETEKTOR_Q_MAX`]); Tiefen-Shelf → Tiefpass, Höhen-Shelf → Hochpass
//!   vierter Ordnung an der Shelf-Frequenz. Durchlass 0 dB: Ein Sinus mit der Spitze 0 dBFS im
//!   Band ergibt den Pegel 0 dBFS.
//! * **Pegel:** Bei der Glocke die Hüllkurve aus Bandpass und seinen beiden um 90° gedrehten
//!   Ausgängen (`bp² − tp·hp`): Für einen einzelnen Ton ist sie frei von Welligkeit, das Band
//!   moduliert also nicht mit der doppelten Signalfrequenz. Beim Shelf das Quadrat des
//!   Detektorsignals. In beiden Fällen (Stereo: Mittel beider Kanäle) zweifach einpolig
//!   geglättet mit zusammen [`PEGEL_PERIODEN`] Perioden der Bandfrequenz (zwischen 1 und 30 ms).
//! * **Kennlinie:** Unter der Schwelle 0. Darüber wächst der Versatz mit 1 dB je dB Pegel bis
//!   zur vollen Dynamik, bei kleinen Werten flacher: Die volle Dynamik ist [`SPANNE_MIN_DB`]
//!   über der Schwelle erreicht (bei mehr als 12 dB Dynamik entsprechend später). Knie von
//!   [`KNIE_DB`] Breite an beiden Enden.
//! * **Zeiten:** `attack_ms` und `release_ms` sind Zeitkonstanten (63 % des Wegs). Attack gilt,
//!   wenn der Betrag des Versatzes wächst, Release, wenn er fällt. Schneller als die
//!   Pegelglättung kann das Band nicht reagieren.
//! * **Automatische Schwelle:** [`AUTO_SCHWELLE_ABSTAND_DB`] unter der über [`AUTO_ZEIT_S`]
//!   gemittelten Leistung des Detektorsignals (Pausen unter [`AUTO_TOR_DB`] zählen nicht). Das
//!   Band arbeitet also schon bei gleichmäßigem Material mit einem Teil seiner Dynamik und mit
//!   der vollen, wo es im Band deutlich lauter wird als im Durchschnitt (Stevens Antwort vom
//!   1.12.2026; vorher lag die Schwelle auf dem Durchschnitt selbst).
use crate::bausteine::filter::{Art, Entwerfer, Kaskade, Q0, Satz, Vorgabe};
use crate::bausteine::glaettung::Einpol;
use osynth_modell::{EqKanal, EqTyp};

/// Breite des weichen Knies an Schwelle und Vollausschlag, dB
pub const KNIE_DB: f64 = 6.0;
/// So viele dB über der Schwelle ist die volle Dynamik frühestens erreicht
pub const SPANNE_MIN_DB: f64 = 12.0;
/// Pegelglättung in Perioden der Bandfrequenz
pub const PEGEL_PERIODEN: f64 = 1.5;
/// Grenzen der Pegelglättung in Sekunden
pub const PEGEL_ZEIT_MIN_S: f64 = 0.001;
pub const PEGEL_ZEIT_MAX_S: f64 = 0.030;
/// Mittelungszeit der automatischen Schwelle in Sekunden
pub const AUTO_ZEIT_S: f64 = 3.0;
/// Die automatische Schwelle liegt so viele dB **unter** dem Durchschnittspegel im Band
/// ([`Dynamik::mittel_db`]). **Nach Gehör zu stimmen** (Steven); FabFilter veröffentlicht sein
/// Verfahren nicht, der Wert ist ein begründeter Startwert:
///
/// Die Kennlinie braucht [`SPANNE_MIN_DB`] = 12 dB von der Schwelle bis zur vollen Dynamik.
/// Mit 6 dB Abstand liegt gleichmäßiges Material genau in der Mitte dieser Spanne: Ein
/// ausgehaltener Ton bekommt die halbe Dynamik (50 %), rosa Rauschen im Mittel 53 bis 60 %
/// (sein Pegel im Band schwankt, und das Band spricht schneller an, als es zurückläuft).
/// Nach oben und unten bleibt gleich viel Weg: 6 dB über dem Durchschnitt greift das Band
/// voll (94 %), 6 dB darunter kaum noch (6 %); Rauschen, das um ±6 dB an- und abschwillt,
/// nutzt 23 bis 82 % und steht nie am Anschlag. Kleinere Abstände lassen gleichmäßiges
/// Material fast unbearbeitet (3 dB: Ton 25 %, 0 dB wie bisher: 6 %), größere machen das Band
/// beinahe statisch (9 dB: Ton 75 %, bewegtes Material ein Fünftel bis ein Drittel der Zeit
/// am Anschlag; 12 dB: 94 %). Der Detektor misst die Leistung im Band (wie ein Effektivwert
/// über anderthalb Perioden), und die Schwelle bezieht sich auf dessen eigenes Mittel: Der
/// Scheitelfaktor des Materials kürzt sich heraus, es zählt nur, wie stark der Pegel schwankt.
/// Bei mehr als 12 dB Dynamik wächst die Spanne mit; gleichmäßiges Material bekommt dann
/// 6 dB Versatz. Messung: `docs/messungen/geraete/eq/auto_schwelle.png` und der Abschnitt
/// „Automatische Schwelle“ im Messbericht; Test
/// `auto_schwelle_bearbeitet_gleichmaessiges_material_zur_haelfte`.
pub const AUTO_SCHWELLE_ABSTAND_DB: f64 = 6.0;
/// Unter diesem Pegel lernt die automatische Schwelle nicht (Pausen)
pub const AUTO_TOR_DB: f64 = -80.0;
/// Grenzen der Güte des Detektor-Bandpasses
pub const DETEKTOR_Q_MIN: f64 = 0.5;
pub const DETEKTOR_Q_MAX: f64 = 12.0;
/// Güte je Stufe des zweistufigen Bandpasses, bezogen auf die Güte des Ganzen: √(√2 − 1)
const STUFEN_Q: f64 = 0.643_594_252_905_582_6;

/// Einstellungen der Dynamik eines Bands (aus den Parametern).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DynEinstellung {
    pub dynamik_db: f64,
    pub schwelle_db: f64,
    pub schwelle_auto: bool,
    pub attack_ms: f64,
    pub release_ms: f64,
}

/// Weicher Übergang von 0 auf die Steigung 1 um `d = 0` (Knie der Breite `knie`).
#[inline]
fn knie(d: f64, knie: f64) -> f64 {
    if d <= -0.5 * knie {
        0.0
    } else if d >= 0.5 * knie {
        d
    } else {
        let u = d + 0.5 * knie;
        u * u / (2.0 * knie)
    }
}

/// Spanne in dB über der Schwelle, nach der die volle Dynamik erreicht ist.
pub fn spanne_db(dynamik_db: f64) -> f64 {
    dynamik_db.abs().max(SPANNE_MIN_DB)
}

/// Statische Kennlinie: Anteil 0 … 1 der Dynamik beim Pegel `pegel_db` (dBFS).
pub fn anteil(pegel_db: f64, schwelle_db: f64, dynamik_db: f64) -> f64 {
    let s = spanne_db(dynamik_db);
    let d = pegel_db - schwelle_db;
    ((knie(d, KNIE_DB) - knie(d - s, KNIE_DB)) / s).clamp(0.0, 1.0)
}

/// Statische Kennlinie: Versatz des Gains in dB beim Pegel `pegel_db` im Band.
pub fn kennlinie_db(pegel_db: f64, schwelle_db: f64, dynamik_db: f64) -> f64 {
    dynamik_db * anteil(pegel_db, schwelle_db, dynamik_db)
}

/// Bandpass zweiter Ordnung des Detektors (Zustandsvariablenfilter, bilinear mit vorverzerrter
/// Mittenfrequenz; Stauchung nahe Nyquist stört einen Detektor nicht), zwei Kanäle.
#[derive(Clone, Copy, Debug, Default)]
struct DetektorBp {
    a1: f64,
    a2: f64,
    a3: f64,
    k: f64,
    ic1: [f64; 2],
    ic2: [f64; 2],
}

impl DetektorBp {
    fn setzen(&mut self, frequenz: f64, q: f64, abtastrate: f64) {
        let g = (std::f64::consts::PI * frequenz.clamp(1.0, 0.45 * abtastrate) / abtastrate).tan();
        self.k = 1.0 / q;
        self.a1 = 1.0 / (1.0 + g * (g + self.k));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }

    /// Ein Sample auf Kanal `c`: liefert (Bandpass, Tiefpass, Hochpass), Bandpass mit Spitze 0 dB.
    #[inline]
    fn schritt(&mut self, c: usize, v0: f64) -> (f64, f64, f64) {
        let v3 = v0 - self.ic2[c];
        let v1 = self.a1 * self.ic1[c] + self.a2 * v3;
        let v2 = self.ic2[c] + self.a2 * self.ic1[c] + self.a3 * v3;
        self.ic1[c] = 2.0 * v1 - self.ic1[c];
        self.ic2[c] = 2.0 * v2 - self.ic2[c];
        (self.k * v1, self.k * v2, self.k * (v0 - self.k * v1 - v2))
    }

    fn zuruecksetzen(&mut self) {
        self.ic1 = [0.0; 2];
        self.ic2 = [0.0; 2];
    }

    /// Zustände unter −600 dBFS zu 0 (kein Rechnen mit denormalen Zahlen in der Stille).
    fn ohne_winzig(&mut self) {
        for v in self.ic1.iter_mut().chain(&mut self.ic2) {
            if v.abs() < 1e-30 {
                *v = 0.0;
            }
        }
    }
}

/// Detektor und Regelung eines dynamischen Bands.
#[derive(Clone, Debug)]
pub struct Dynamik {
    /// Shelf: Tief- bzw. Hochpass vierter Ordnung
    filter: Kaskade,
    satz: Satz,
    /// Glocke: zwei Bandpass-Stufen
    bp: [DetektorBp; 2],
    /// wofür das Detektorfilter entworfen ist
    entworfen: (Art, f64, f64),
    /// zweite Stufe der Pegelglättung
    leistung2: f64,
    /// Summe der Quadrate und Zahl der Samples seit dem letzten Takt
    summe: f64,
    anzahl: u32,
    /// geglättete Leistung des Detektorsignals
    leistung: f64,
    pegel_a: f64,
    /// Langzeitmittel der Leistung (automatische Schwelle) und Zahl der Takte darin
    lang: f64,
    lang_takte: u32,
    /// Anteil 0 … 1 nach Attack/Release
    anteil: f64,
    /// zuletzt bestimmter Pegel in dBFS (für Tests und Anzeige)
    pegel_db: f64,
}

impl Default for Dynamik {
    fn default() -> Self {
        Dynamik::neu()
    }
}

impl Dynamik {
    pub fn neu() -> Dynamik {
        Dynamik {
            filter: Kaskade::neu(),
            satz: Satz::DURCHLASS,
            bp: [DetektorBp::default(); 2],
            entworfen: (Art::Bandpass, 0.0, 0.0),
            leistung2: 0.0,
            summe: 0.0,
            anzahl: 0,
            leistung: 0.0,
            pegel_a: 1.0,
            lang: 0.0,
            lang_takte: 0,
            anteil: 0.0,
            pegel_db: -200.0,
        }
    }

    /// Alles vergessen (Filterzustand, Pegel, gelernte Schwelle).
    pub fn zuruecksetzen(&mut self) {
        self.filter.zuruecksetzen();
        self.bp[0].zuruecksetzen();
        self.bp[1].zuruecksetzen();
        self.summe = 0.0;
        self.anzahl = 0;
        self.leistung = 0.0;
        self.leistung2 = 0.0;
        self.lang = 0.0;
        self.lang_takte = 0;
        self.anteil = 0.0;
        self.pegel_db = -200.0;
    }

    /// Filterart des Detektors für die Art eines Bands (Glocke: Bandpass, Shelf: Tief- bzw.
    /// Hochpass).
    pub fn detektor_art(typ: EqTyp) -> Art {
        match typ {
            EqTyp::TiefenRegal => Art::Tiefpass,
            EqTyp::HoehenRegal => Art::Hochpass,
            _ => Art::Bandpass,
        }
    }

    /// Der Detektor hört ab jetzt etwas anderes (andere Filterart oder anderer Kanalweg, Umbau
    /// des Bands): Die Zustände der Detektorfilter werden geleert, und die automatische Schwelle
    /// lernt neu. Der geglättete Pegel und der Stand der Regelung bleiben, damit der Versatz des
    /// Bands nicht springt.
    pub fn umstimmen(&mut self) {
        self.filter.zuruecksetzen();
        self.bp[0].zuruecksetzen();
        self.bp[1].zuruecksetzen();
        self.lang = 0.0;
        self.lang_takte = 0;
    }

    /// Anteil 0 … 1 im Augenblick.
    pub fn anteil(&self) -> f64 {
        self.anteil
    }

    /// Pegel des Detektorsignals in dBFS im Augenblick.
    pub fn pegel_db(&self) -> f64 {
        self.pegel_db
    }

    /// Durchschnittspegel des Detektorsignals in dBFS: seine über [`AUTO_ZEIT_S`] gemittelte
    /// Leistung (`None`, solange nichts gelernt ist).
    pub fn mittel_db(&self) -> Option<f64> {
        (self.lang_takte > 0).then(|| 10.0 * (2.0 * self.lang).max(1e-30).log10())
    }

    /// Automatische Schwelle in dBFS im Augenblick: [`AUTO_SCHWELLE_ABSTAND_DB`] unter dem
    /// Durchschnittspegel (`None`, solange nichts gelernt ist).
    pub fn auto_schwelle_db(&self) -> Option<f64> {
        self.mittel_db().map(|m| m - AUTO_SCHWELLE_ABSTAND_DB)
    }

    /// Detektorfilter an Art, Frequenz und Güte des Bands anpassen (im Takt; billig, wenn sich
    /// nichts geändert hat). `sofort`: nicht gleiten.
    pub fn filter_anpassen(&mut self, e: &Entwerfer, typ: EqTyp, frequenz: f64, q: f64, takt: u32, takt_rate: f64, sofort: bool) {
        let art = Dynamik::detektor_art(typ);
        let q = if art == Art::Bandpass { q.clamp(DETEKTOR_Q_MIN, DETEKTOR_Q_MAX) } else { Q0 };
        if self.entworfen == (art, frequenz, q) && !sofort {
            return;
        }
        self.entworfen = (art, frequenz, q);
        if art == Art::Bandpass {
            // zwei gleiche Stufen: zusammen −3 dB dort, wo ein Bandpass der Güte q sie hätte
            let q_stufe = q * STUFEN_Q;
            for b in &mut self.bp {
                b.setzen(frequenz, q_stufe, e.abtastrate());
            }
        } else {
            e.entwerfen(&Vorgabe::neu(art, frequenz, 0.0, q, 4), &mut self.satz);
            if sofort {
                self.filter.setzen(&self.satz);
            } else {
                self.filter.ziel(&self.satz, takt);
            }
        }
        let zeit = (PEGEL_PERIODEN / frequenz.max(1.0)).clamp(PEGEL_ZEIT_MIN_S, PEGEL_ZEIT_MAX_S);
        self.pegel_a = Einpol::koeffizient(0.5 * zeit, takt_rate);
    }

    /// Leistung eines Kanals nach den beiden Bandpass-Stufen, ohne Welligkeit für einen Ton.
    #[inline]
    fn huellkurve(&mut self, c: usize, x: f64) -> f64 {
        let (b1, _, _) = self.bp[0].schritt(c, x);
        let (b2, t2, h2) = self.bp[1].schritt(c, b1);
        // Spitze² des Tons; die halbe Spitze² ist die Leistung
        0.5 * (b2 * b2 - t2 * h2).max(0.0)
    }

    /// Ein Stück der Quelle anhören (höchstens 16 Samples, `l.len() == r.len()`).
    #[inline]
    pub fn hoeren(&mut self, l: &[f64], r: &[f64], kanal: EqKanal) {
        let n = l.len().min(r.len()).min(16);
        let mut a = [0.0; 16];
        let mut b = [0.0; 16];
        let stereo = kanal == EqKanal::Stereo;
        match kanal {
            EqKanal::Stereo => {
                a[..n].copy_from_slice(&l[..n]);
                b[..n].copy_from_slice(&r[..n]);
            }
            EqKanal::Links => a[..n].copy_from_slice(&l[..n]),
            EqKanal::Rechts => a[..n].copy_from_slice(&r[..n]),
            EqKanal::Mitte => {
                for i in 0..n {
                    a[i] = 0.5 * (l[i] + r[i]);
                }
            }
            EqKanal::Seite => {
                for i in 0..n {
                    a[i] = 0.5 * (l[i] - r[i]);
                }
            }
        }
        let mut s = 0.0;
        if self.entworfen.0 == Art::Bandpass {
            for i in 0..n {
                s += if stereo { 0.5 * (self.huellkurve(0, a[i]) + self.huellkurve(1, b[i])) } else { self.huellkurve(0, a[i]) };
            }
        } else if stereo {
            self.filter.prozess_stereo(&mut a[..n], &mut b[..n]);
            for i in 0..n {
                s += 0.5 * (a[i] * a[i] + b[i] * b[i]);
            }
        } else {
            self.filter.prozess_mono(&mut a[..n]);
            for v in &a[..n] {
                s += v * v;
            }
        }
        self.summe += s;
        self.anzahl += n as u32;
    }

    /// Im Takt: Pegel fortschreiben und den Versatz des Gains in dB bestimmen.
    pub fn takt(&mut self, e: &DynEinstellung, takt_rate: f64) -> f64 {
        for b in &mut self.bp {
            b.ohne_winzig();
        }
        if self.anzahl > 0 {
            let p = self.summe / self.anzahl as f64;
            self.summe = 0.0;
            self.anzahl = 0;
            self.leistung2 += (p - self.leistung2) * self.pegel_a;
            self.leistung += (self.leistung2 - self.leistung) * self.pegel_a;
            if !(self.leistung > 1e-60) {
                self.leistung = 0.0;
            }
            if !(self.leistung2 > 1e-60) {
                self.leistung2 = 0.0;
            }
            // automatische Schwelle lernen (Pausen zählen nicht)
            if 2.0 * p > 10f64.powf(AUTO_TOR_DB / 10.0) {
                let a = Einpol::koeffizient(AUTO_ZEIT_S, takt_rate).max(1.0 / (self.lang_takte as f64 + 1.0));
                self.lang += (p - self.lang) * a;
                self.lang_takte = self.lang_takte.saturating_add(1);
            }
        }
        self.pegel_db = 10.0 * (2.0 * self.leistung).max(1e-30).log10();
        let schwelle = if e.schwelle_auto { self.auto_schwelle_db().unwrap_or(f64::INFINITY) } else { e.schwelle_db };
        let ziel = anteil(self.pegel_db, schwelle, e.dynamik_db);
        let d = ziel - self.anteil;
        if d != 0.0 {
            if d.abs() < 1e-6 {
                self.anteil = ziel;
            } else {
                let ms = if d > 0.0 { e.attack_ms } else { e.release_ms };
                self.anteil += d * Einpol::koeffizient(ms * 1e-3, takt_rate);
            }
        }
        e.dynamik_db * self.anteil
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kennlinie_ist_null_unter_der_schwelle_und_saettigt_weich() {
        // weit unter der Schwelle nichts, weit darüber die volle Dynamik
        assert_eq!(kennlinie_db(-60.0, -30.0, -6.0), 0.0);
        assert_eq!(kennlinie_db(0.0, -30.0, -6.0), -6.0);
        assert_eq!(kennlinie_db(0.0, -30.0, 9.0), 9.0);
        // in der Mitte der Spanne die halbe Dynamik
        assert!((kennlinie_db(-24.0, -30.0, -6.0) + 3.0).abs() < 1e-9);
        // monoton und ohne Sprung
        let mut vor = 0.0;
        for i in 0..=600 {
            let v = anteil(-40.0 + i as f64 * 0.05, -30.0, -6.0);
            assert!(v >= vor && v - vor < 0.01, "{i}: {vor} → {v}");
            vor = v;
        }
        // große Dynamik: höchstens 1 dB Versatz je dB Pegel
        assert_eq!(spanne_db(-30.0), 30.0);
        let steigung = (kennlinie_db(-10.0, -30.0, -30.0) - kennlinie_db(-11.0, -30.0, -30.0)).abs();
        assert!((steigung - 1.0).abs() < 1e-9, "{steigung}");
    }

    fn ton(d: &mut Dynamik, freq: f64, amp: f64, fs: f64, takte: usize, e: &DynEinstellung, phase: &mut f64) -> f64 {
        let mut v = 0.0;
        for _ in 0..takte {
            let mut x = [0.0; 16];
            for s in x.iter_mut() {
                *s = amp * phase.sin();
                *phase += 2.0 * std::f64::consts::PI * freq / fs;
            }
            d.hoeren(&x, &x, EqKanal::Stereo);
            v = d.takt(e, fs / 16.0);
        }
        v
    }

    #[test]
    fn pegel_im_band_und_versatz() {
        let fs = 48_000.0;
        let ent = Entwerfer::ohne_korrektur(fs);
        let e = DynEinstellung { dynamik_db: -6.0, schwelle_db: -30.0, schwelle_auto: false, attack_ms: 5.0, release_ms: 50.0 };
        let mut d = Dynamik::neu();
        d.filter_anpassen(&ent, EqTyp::Glocke, 1000.0, 2.0, 16, fs / 16.0, true);
        let mut ph = 0.0;
        // Sinus bei der Bandfrequenz mit −12 dBFS: Pegel −12 dBFS, voller Versatz (18 dB über der Schwelle)
        let v = ton(&mut d, 1000.0, 0.25118864, fs, 3000, &e, &mut ph);
        assert!((d.pegel_db() + 12.0).abs() < 0.1, "Pegel {}", d.pegel_db());
        assert!((v + 6.0).abs() < 0.01, "Versatz {v}");
        // derselbe Pegel weit außerhalb des Bands: der Detektor hört ihn kaum
        let mut d2 = Dynamik::neu();
        d2.filter_anpassen(&ent, EqTyp::Glocke, 1000.0, 2.0, 16, fs / 16.0, true);
        let v2 = ton(&mut d2, 60.0, 0.25118864, fs, 3000, &e, &mut ph);
        assert!(d2.pegel_db() < -40.0 && v2.abs() < 0.01, "Pegel {} Versatz {v2}", d2.pegel_db());
        // Stille: Versatz läuft zurück
        let v3 = ton(&mut d, 1000.0, 0.0, fs, 3000, &e, &mut ph);
        assert_eq!(v3, 0.0);
    }

    #[test]
    fn automatische_schwelle_liegt_unter_dem_mittleren_pegel() {
        let fs = 48_000.0;
        let ent = Entwerfer::ohne_korrektur(fs);
        let e = DynEinstellung { dynamik_db: -8.0, schwelle_db: 0.0, schwelle_auto: true, attack_ms: 5.0, release_ms: 50.0 };
        let mut d = Dynamik::neu();
        d.filter_anpassen(&ent, EqTyp::Glocke, 2000.0, 1.0, 16, fs / 16.0, true);
        assert_eq!(d.auto_schwelle_db(), None);
        let mut ph = 0.0;
        // gleichmäßiger Ton mit −20 dBFS: Der Durchschnitt ist sein Pegel, die Schwelle liegt
        // den Abstand darunter, und das Band arbeitet mit dem Anteil, den die Kennlinie dort hat
        // (6 dB über der Schwelle: die Hälfte)
        let v = ton(&mut d, 2000.0, 0.1, fs, 9000, &e, &mut ph);
        assert!((d.mittel_db().unwrap() + 20.0).abs() < 0.2, "{:?}", d.mittel_db());
        assert!((d.auto_schwelle_db().unwrap() - (-20.0 - AUTO_SCHWELLE_ABSTAND_DB)).abs() < 0.2, "{:?}", d.auto_schwelle_db());
        assert!((v - kennlinie_db(-20.0, -20.0 - AUTO_SCHWELLE_ABSTAND_DB, -8.0)).abs() < 0.1, "gleichmäßig: {v}");
        assert!((v + 4.0).abs() < 0.1, "gleichmäßig: {v} statt der halben Dynamik");
        // 14 dB lauter: das Band greift voll
        let v = ton(&mut d, 2000.0, 0.5, fs, 300, &e, &mut ph);
        assert!(v < -7.5, "laut: {v}");
        // Pause: die Schwelle bleibt stehen
        let s = d.auto_schwelle_db().unwrap();
        ton(&mut d, 2000.0, 0.0, fs, 3000, &e, &mut ph);
        assert!((d.auto_schwelle_db().unwrap() - s).abs() < 0.3);
    }
}
