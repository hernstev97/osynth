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

    #[inline]
    fn still(&self) -> bool {
        self.ic1[0].abs() < 1e-18
            && self.ic1[1].abs() < 1e-18
            && self.ic2[0].abs() < 1e-18
            && self.ic2[1].abs() < 1e-18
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

    /// Filter- und Detektorzustand leeren, aber gelernte automatische Schwelle bewahren.
    pub fn leise_leeren(&mut self) {
        self.filter.zuruecksetzen();
        self.bp[0].zuruecksetzen();
        self.bp[1].zuruecksetzen();
        self.summe = 0.0;
        self.anzahl = 0;
        self.leistung = 0.0;
        self.leistung2 = 0.0;
        self.anteil = 0.0;
        self.pegel_db = -300.0;
    }

    /// Sind alle Filter-, Pegel- und Regelungszustände abgeklungen?
    #[inline]
    pub fn still(&self) -> bool {
        self.summe == 0.0
            && self.anzahl == 0
            && self.leistung == 0.0
            && self.leistung2 == 0.0
            && self.anteil == 0.0
            && !self.filter.gleitet()
            && self.filter.still()
            && self.bp[0].still()
            && self.bp[1].still()
    }

    /// Passt das entworfene Detektorfilter bereits zu `(typ, frequenz, q)`?
    #[inline]
    pub fn entworfen_aktuell(&self, typ: EqTyp, frequenz: f64, q: f64) -> bool {
        let art = Dynamik::detektor_art(typ);
        let q = if art == Art::Bandpass { q.clamp(DETEKTOR_Q_MIN, DETEKTOR_Q_MAX) } else { Q0 };
        self.entworfen == (art, frequenz, q)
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
        // Summe im Takt fortführen (nicht je Stück neu beginnen): So hängt die Reihenfolge der
        // Additionen nicht davon ab, wie die Blockgrenzen den Takt teilen. Für ein ganzes Stück
        // von 16 Samples ist das dieselbe Rechnung wie zuvor.
        let mut s = self.summe;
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
        self.summe = s;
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

// ===========================================================================
// Modus „Band“ (OSY-59, Paket Q2): Kennlinie, Zeiten und automatische Schwelle nach Messung
// ===========================================================================
//
// Alles ab hier beschreibt das Verhalten, das am Vorbild (Pro-Q 4) gemessen wurde
// (`docs/messungen/messplatz/q2-eq-dynamik/bericht.md`, Referenzdaten daneben). (M) = gemessen,
// (B) = belegt (Handbuch), (A) = angenommen. Der klassische Modus oben bleibt, wie er war.
//
// ```text
// Quelle → Detektorfilter → Hüllkurve (Spitze) → Pegel in dBFS
//   → Kennlinie: Betrag = min(Knie(Pegel − Schwelle), |Dynamik|)        [dB]
//   → Zeitglied (Halten, Attack ein Pol, Release zwei Zustände)         [dB]
//   → Mischung zwischen dem Filter mit Gain und dem Filter mit Gain + Dynamik
// ```

/// Güte in der Zählung des Vorbilds je Güte des Modells: Eine Glocke mit Q 1 am Vorbild hat
/// die Form unserer Glocke mit Q 0,7071 (M, Fall `n_form_voll`: größte Abweichung 0,02 dB).
pub const Q_ZAEHLUNG: f64 = std::f64::consts::SQRT_2;
/// Güte des Detektorfilters je Güte des Bands in der Zählung des Vorbilds (M: Bandpass,
/// Tief- und Hochpass zweiter Ordnung; 50 Hz … 6 kHz auf 0,1 dB).
pub const DETEKTOR_Q_FAKTOR: f64 = 1.073;
/// Grenzen der Detektorgüte
pub const DETEKTOR_Q_GRENZEN: (f64, f64) = (0.05, 80.0);

/// Güte eines Bands in der Zählung des Vorbilds: Art, Rechenstand ([`osynth_modell::EqBand::stand`])
/// und Güte des Modells. Im aktuellen Rechenstand ist das für jede Art √2 · q (das Gesetz des
/// Shelfs steckt dort im Filter). Ein Shelf aus einem alten Projekt (Rechenstand r521) ist der
/// klassische Shelf; dieselbe Kurve heißt am Vorbild rund `(q / Q0)²` (M: Plateau neben der
/// Eckfrequenz, `k_knie_tief_*`: sein Q 0,4 / 0,71 / 1,2 ist dort q 0,46 / 0,60 / 0,77).
/// Alle Gesetze dieses Abschnitts rechnen mit der Güte in der Zählung des Vorbilds.
pub fn guete_vorbild(typ: EqTyp, stand: u8, q: f64) -> f64 {
    osynth_modell::EqGueteZaehlung::Vorbild.anzeige_band(typ, stand, q)
}

/// Güte des Detektorfilters für ein Band mit der Güte `q_vorbild` (Zählung des Vorbilds). (M)
pub fn detektor_guete(q_vorbild: f64) -> f64 {
    (DETEKTOR_Q_FAKTOR * q_vorbild).clamp(DETEKTOR_Q_GRENZEN.0, DETEKTOR_Q_GRENZEN.1)
}
/// Güte der beiden Filter des freien Auslösers, Hoch- und Tiefpass zweiter Ordnung (M)
pub const FREI_Q: f64 = 0.81;
/// Knie: Anteil, der mit der Dynamik wächst, in dB je dB² (M: 1 … 30 dB auf 0,25 dB)
pub const KNIE_JE_DB2: f64 = 0.047;
/// Knie der Glocke ohne diesen Anteil über der Güte in der Zählung des Vorbilds (M)
pub const KNIE_GLOCKE: [(f64, f64); 8] = [(0.1, 18.0), (0.2, 17.0), (0.3, 13.5), (0.5, 9.25), (0.71, 6.45), (1.0, 3.9), (1.41, 2.97), (2.0, 2.95)];
/// Knie der Shelfs ohne diesen Anteil (M bei 1 kHz, jede Flanke und Güte; A für andere Frequenzen)
pub const KNIE_TIEF_DB: f64 = 11.0;
pub const KNIE_HOCH_DB: f64 = 8.75;
/// Längste Attack-Zeit (100 %) in ms über der wirksamen Frequenz (M)
pub const ATTACK_MAX_MS: [(f64, f64); 8] = [(10.0, 110.6), (30.0, 108.5), (100.0, 93.4), (300.0, 59.7), (1000.0, 38.3), (3000.0, 27.4), (12_000.0, 19.9), (40_000.0, 17.0)];
/// Faktor von der Bandfrequenz zur wirksamen Frequenz über der Güte (Zählung des Vorbilds) (M)
pub const ATTACK_FREQ_FAKTOR: [(f64, f64); 6] = [(0.1, 0.1), (0.3, 0.3), (1.0, 1.0), (3.0, 2.3), (10.0, 3.1), (40.0, 3.9)];
/// Kürzeste Attack-Zeit (0 %) der Glocke in ms über der Güte (Zählung des Vorbilds) (M)
pub const ATTACK_MIN_MS: [(f64, f64); 5] = [(0.1, 4.45), (0.3, 3.38), (1.0, 1.07), (3.0, 0.12), (10.0, 0.10)];
/// Nahe der halben Abtastrate reagiert das Vorbild schneller und mit engerem Knie (M bei
/// 12 kHz und 48 kHz Abtastrate: Attack 0 % bei Q 0,1 / 0,3 / 1 / 3 in 3,11 / 1,96 / 0,81 /
/// 0,12 ms statt 4,4 / 3,3 / 1,04 / 0,22 ms bei 3 kHz; Knie bei Q 1 wie sonst ab Q 1,41). Bis
/// [`HOCH_VON_HZ`] gelten die Tabellen oben, ab [`HOCH_BIS_HZ`] diese, dazwischen gleitet es
/// über den Logarithmus der Frequenz. (A: Zwischen 3 und 12 kHz gibt es keine Messung, und ob
/// es an der Frequenz oder am Abstand zur halben Abtastrate hängt, auch nicht.)
pub const HOCH_VON_HZ: f64 = 3000.0;
pub const HOCH_BIS_HZ: f64 = 12_000.0;
/// Kürzeste Attack-Zeit (0 %) der Glocke in ms über der Güte bei [`HOCH_BIS_HZ`] (M)
pub const ATTACK_MIN_HOCH_MS: [(f64, f64); 5] = [(0.1, 3.1), (0.3, 1.96), (1.0, 0.80), (3.0, 0.05), (10.0, 0.10)];
/// Bei [`HOCH_BIS_HZ`] zählt für das Knie die Güte mal diesem Faktor (M bei Q 1; A sonst)
pub const KNIE_HOCH_FAKTOR: f64 = 1.41;
/// Shelf: kürzeste Attack-Zeit in ms und Faktor zur wirksamen Frequenz (M bei 1 kHz, A sonst)
pub const ATTACK_TIEF: (f64, f64) = (2.73, 0.04);
pub const ATTACK_HOCH: (f64, f64) = (2.17, 3.0);
/// Release über dem Reglerstand: (Anteil, langsamer Pol in ms, schneller Pol in ms), dazwischen
/// linear. (M bei 1 kHz, Q 1 in 5-%-Schritten: Die Zeiten wachsen stückweise linear mit Knicken
/// bei 1/7, 5/14 und 5/7 des Reglerwegs; mit dem Haltezustand davor trifft das den Rücklauf nach
/// langem Halten bei jedem Stand auf 0,03 dB.)
pub const RELEASE_STUETZEN: [(f64, f64, f64); 5] = [(0.0, 110.4, 0.4), (1.0 / 7.0, 113.4, 1.4), (5.0 / 14.0, 181.6, 25.4), (5.0 / 7.0, 336.0, 81.5), (1.0, 616.2, 183.3)];
/// Faktor auf den schnellen Pol über der Bandfrequenz (M: unter 1 kHz länger; 30 Hz … 12 kHz)
pub const RELEASE_KURZ_FAKTOR: [(f64, f64); 4] = [(30.0, 1.5), (100.0, 1.4), (300.0, 1.1), (1000.0, 1.0)];
/// Tiefen-Shelf: Faktoren auf den langsamen und den schnellen Pol (M bei 1 kHz)
pub const RELEASE_TIEF_FAKTOR: (f64, f64) = (1.07, 1.12);
/// Haltezustand: Zeit in ms, mit der das Ziel der Regelung nach einem Pegelabfall nachgibt, über
/// der Bandfrequenz (M aus dem Rücklauf bei Release 0 %; unabhängig von Sprunghöhe, Dynamik,
/// Attack und Release: 9,2 … 12,1 ms bei 1 kHz). Am Vorbild hält das Ziel bei tiefen Frequenzen
/// länger (aus dem Rücklauf allein: 16,7 ms bei 300 Hz, 27,7 ms bei 100 Hz, 45 ms bei 30 Hz); den
/// größten Teil davon bringt hier das Ausklingen des Detektorfilters selbst mit, die Tabelle
/// nennt nur den Rest (am Gerät gegen die Rückläufe bei 30 … 300 Hz abgeglichen).
pub const HALTEN_MS: [(f64, f64); 7] = [(30.0, 17.0), (40.0, 15.0), (100.0, 16.0), (300.0, 13.5), (1000.0, 11.3), (3000.0, 10.4), (12_000.0, 9.75)];
/// Ladezeit des langsamen Zustands in ms über dem Reglerstand des Attack `p`:
/// `a + b · (1 − p)^c`. (M aus Stößen von 2 bis 250 ms bei Attack 0 / 50 / 100 %:
/// 127 / 56,5 / 50,5 ms; A: der Verlauf dazwischen)
pub const LADEN_MS: (f64, f64, f64) = (50.5, 76.5, 3.7);
/// Automatische Schwelle: Der Bezugspegel zählt nie tiefer als dieser Pegel in dBFS (M)
pub const AUTO_BODEN_DB: f64 = -40.0;
/// Automatische Schwelle: Zeit, in der der Bezugspegel einem lauteren Pegel folgt (A: am
/// Vorbild nicht messbar gewesen, es war nach 10 s angekommen)
pub const AUTO_ANSTIEG_S: f64 = 0.100;
/// Automatische Schwelle: So schnell fällt der Bezugspegel zum leiseren Pegel, dB je Sekunde:
/// `a + b · (1 − exp(−Abstand / c))` (M: 0,8 dB/s bei 1 dB Abstand, 1,85 dB/s bei 18 dB)
pub const AUTO_ABFALL: (f64, f64, f64) = (0.72, 1.3, 9.0);

/// Wert einer Tabelle `(x, y)` bei `x`, zwischen den Punkten linear über log x, außerhalb der
/// letzte Wert.
pub fn tabelle(x: f64, punkte: &[(f64, f64)]) -> f64 {
    let Some(letzter) = punkte.last() else { return 0.0 };
    if !(x > punkte[0].0) {
        return punkte[0].1;
    }
    for p in punkte.windows(2) {
        if x <= p[1].0 {
            let t = (x / p[0].0).ln() / (p[1].0 / p[0].0).ln();
            return p[0].1 + (p[1].1 - p[0].1) * t;
        }
    }
    letzter.1
}

/// Anteil 0 … 1, mit dem bei der Bandfrequenz `frequenz` die Werte nahe der halben Abtastrate
/// gelten ([`HOCH_VON_HZ`] … [`HOCH_BIS_HZ`]).
fn hoch_anteil(frequenz: f64) -> f64 {
    ((frequenz.max(1.0) / HOCH_VON_HZ).ln() / (HOCH_BIS_HZ / HOCH_VON_HZ).ln()).clamp(0.0, 1.0)
}

/// Breite des Knies in dB für ein Band der Art `typ` bei `frequenz` mit der Güte `q_vorbild`
/// (Zählung des Vorbilds, [`guete_vorbild`]) und der Dynamik `dynamik_db`. (M)
pub fn knie_breite(typ: EqTyp, frequenz: f64, q_vorbild: f64, dynamik_db: f64) -> f64 {
    let grund = match typ {
        EqTyp::TiefenRegal => KNIE_TIEF_DB,
        EqTyp::HoehenRegal => KNIE_HOCH_DB,
        _ => {
            let t = hoch_anteil(frequenz);
            let unten = tabelle(q_vorbild, &KNIE_GLOCKE);
            if t > 0.0 { unten + t * (tabelle(q_vorbild * KNIE_HOCH_FAKTOR, &KNIE_GLOCKE) - unten) } else { unten }
        }
    };
    grund + KNIE_JE_DB2 * dynamik_db * dynamik_db
}

/// Statische Kennlinie im Modus „Band“: Betrag des Versatzes in dB (0 … |Dynamik|) bei
/// `ueber` dB über der Schwelle. Über dem Knie 1 dB je dB (wie ein Begrenzer), hart
/// abgeschnitten bei der vollen Dynamik. (M)
pub fn kennlinie2_betrag(ueber: f64, dynamik_db: f64, knie_db: f64) -> f64 {
    knie(ueber, knie_db.max(1e-6)).min(dynamik_db.abs())
}

/// Versatz des Gains in dB (mit Vorzeichen der Dynamik) beim Pegel `pegel_db`.
pub fn kennlinie2_db(pegel_db: f64, schwelle_db: f64, dynamik_db: f64, knie_db: f64) -> f64 {
    kennlinie2_betrag(pegel_db - schwelle_db, dynamik_db, knie_db).copysign(dynamik_db)
}

/// Wirksame Frequenz eines Bands für die Zeiten (Glocke: Frequenz mal Faktor der Güte). (M)
fn wirksame_frequenz(typ: EqTyp, frequenz: f64, q_vorbild: f64) -> f64 {
    match typ {
        EqTyp::TiefenRegal => frequenz * ATTACK_TIEF.1,
        EqTyp::HoehenRegal => frequenz * ATTACK_HOCH.1,
        _ => frequenz * tabelle(q_vorbild, &ATTACK_FREQ_FAKTOR),
    }
}

/// Zeitkonstante des Attack in Sekunden beim Reglerstand `anteil` (0 … 1):
/// `kurz + anteil⁴ · (lang − kurz)`. (M: 1 kHz, Q 1 in 5-%-Schritten auf 2 %)
pub fn attack_s(typ: EqTyp, frequenz: f64, q_vorbild: f64, anteil: f64) -> f64 {
    let kurz = match typ {
        EqTyp::TiefenRegal => ATTACK_TIEF.0,
        EqTyp::HoehenRegal => ATTACK_HOCH.0,
        _ => {
            let t = hoch_anteil(frequenz);
            let unten = tabelle(q_vorbild, &ATTACK_MIN_MS);
            if t > 0.0 { unten + t * (tabelle(q_vorbild, &ATTACK_MIN_HOCH_MS) - unten) } else { unten }
        }
    };
    let lang = tabelle(wirksame_frequenz(typ, frequenz, q_vorbild), &ATTACK_MAX_MS).max(kurz);
    let p = anteil.clamp(0.0, 1.0);
    (kurz + p * p * p * p * (lang - kurz)) * 1e-3
}

/// Die beiden Zeitkonstanten des Release in Sekunden (langsam, schnell) beim Reglerstand
/// `anteil` (0 … 1), siehe [`RELEASE_STUETZEN`]. (M)
pub fn release_s(typ: EqTyp, frequenz: f64, anteil: f64) -> (f64, f64) {
    let p = anteil.clamp(0.0, 1.0);
    let (mut lang, mut kurz) = (RELEASE_STUETZEN[4].1, RELEASE_STUETZEN[4].2);
    for w in RELEASE_STUETZEN.windows(2) {
        if p <= w[1].0 {
            let t = (p - w[0].0) / (w[1].0 - w[0].0);
            (lang, kurz) = (w[0].1 + t * (w[1].1 - w[0].1), w[0].2 + t * (w[1].2 - w[0].2));
            break;
        }
    }
    kurz *= tabelle(frequenz, &RELEASE_KURZ_FAKTOR);
    if typ == EqTyp::TiefenRegal {
        lang *= RELEASE_TIEF_FAKTOR.0;
        kurz *= RELEASE_TIEF_FAKTOR.1;
    }
    (lang * 1e-3, kurz * 1e-3)
}

/// Zeitkonstante des Haltezustands in Sekunden, siehe [`HALTEN_MS`]. Breite Glocken (Güte unter
/// 1 am Vorbild) halten wie ein Band entsprechend tieferer Frequenz (M: Q 0,3 bei 1 kHz wie
/// 300 Hz; darunter nicht weiter). Schmale Bänder halten wie Q 1: Was am Vorbild dazukommt
/// (rund 2 ms bei Q 10 und 40), bringt hier das Ausklingen des Detektorfilters selbst mit.
pub fn halten_s(typ: EqTyp, frequenz: f64, q_vorbild: f64) -> f64 {
    let f = match typ {
        EqTyp::TiefenRegal | EqTyp::HoehenRegal => frequenz,
        _ => frequenz * q_vorbild.clamp(0.3, 1.0),
    };
    tabelle(f, &HALTEN_MS) * 1e-3
}

/// Ladezeit des langsamen Zustands in Sekunden beim Reglerstand `attack` (0 … 1), siehe
/// [`LADEN_MS`].
pub fn laden_s(attack: f64) -> f64 {
    (LADEN_MS.0 + LADEN_MS.1 * (1.0 - attack.clamp(0.0, 1.0)).powf(LADEN_MS.2)) * 1e-3
}

/// Zeitverhalten des Versatzes (Beträge in dB). Vier Zustände hintereinander, so am Vorbild
/// gemessen (Stöße von 2 bis 250 ms bei Attack 0 / 50 / 100 % und Release 0 / 50 / 100 %:
/// Effektivwert der Abweichung 0,16 dB; Rücklauf nach langem Halten: unter 0,03 dB):
///
/// * `halten`: das Ziel der Regelung. Es springt sofort nach oben und gibt nach einem
///   Pegelabfall mit einer festen, kurzen Zeit nach ([`halten_s`], rund 11 ms bei 1 kHz).
/// * `anstieg`: läuft mit dem Attack zu `halten` hinauf (ein Pol; M: unabhängig von der
///   Sprunghöhe) und fällt mit ihm sofort. Nach einem kurzen Stoß steigt der Versatz deshalb
///   noch einige Millisekunden weiter, bis er `halten` trifft.
/// * `langsam`: lädt sich aus `halten` mit der Ladezeit ([`laden_s`], je nach Attack 50 bis
///   127 ms) und fällt mit dem langsamen Release-Pol zu `halten`.
/// * `schnell` ist der Ausgang: folgt `anstieg` nach oben sofort und fällt mit dem schnellen
///   Release-Pol zum größeren aus `anstieg` und `langsam`.
///
/// Nach langem Halten sind alle gleich, und der Rücklauf ist die Antwort dreier Pole
/// hintereinander (Halten, langsam, schnell; S-förmig). Nach einem kurzen Stoß ist `langsam`
/// kaum geladen: Der Rücklauf beginnt schnell und läuft langsam aus.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Zeitglied {
    pub halten: f64,
    pub anstieg: f64,
    pub langsam: f64,
    pub schnell: f64,
}

/// Koeffizienten des Zeitglieds für eine feste Schrittweite.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZeitKoeffizienten {
    pub attack: f64,
    pub halten: f64,
    pub laden: f64,
    pub lang: f64,
    pub kurz: f64,
}

/// Zeiten des Zeitglieds in Sekunden.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zeiten {
    pub attack_s: f64,
    pub halten_s: f64,
    pub laden_s: f64,
    pub lang_s: f64,
    pub kurz_s: f64,
}

impl Zeiten {
    /// Zeiten eines Bands der Art `typ` mit der Güte `q_vorbild` (Zählung des Vorbilds) bei den
    /// Reglerständen `attack` und `release` (0 … 1).
    pub fn neu(typ: EqTyp, frequenz: f64, q_vorbild: f64, attack: f64, release: f64) -> Zeiten {
        let (lang_s, kurz_s) = release_s(typ, frequenz, release);
        Zeiten { attack_s: attack_s(typ, frequenz, q_vorbild, attack), halten_s: halten_s(typ, frequenz, q_vorbild), laden_s: laden_s(attack), lang_s, kurz_s }
    }
}

impl ZeitKoeffizienten {
    /// `rate`: Schritte je Sekunde.
    pub fn neu(z: &Zeiten, rate: f64) -> ZeitKoeffizienten {
        ZeitKoeffizienten {
            attack: Einpol::koeffizient(z.attack_s, rate),
            halten: Einpol::koeffizient(z.halten_s, rate),
            laden: Einpol::koeffizient(z.laden_s, rate),
            lang: Einpol::koeffizient(z.lang_s, rate),
            kurz: Einpol::koeffizient(z.kurz_s, rate),
        }
    }
}

impl Zeitglied {
    /// Alle Zustände auf denselben Wert (wie nach langem Halten).
    pub fn auf(wert: f64) -> Zeitglied {
        Zeitglied { halten: wert, anstieg: wert, langsam: wert, schnell: wert }
    }

    /// Ein Schritt zum Ziel `ziel` (Betrag in dB, ≥ 0); liefert den Ausgang.
    #[inline]
    pub fn schritt(&mut self, ziel: f64, k: &ZeitKoeffizienten) -> f64 {
        if ziel > self.halten {
            self.halten = ziel;
        } else {
            self.halten += (ziel - self.halten) * k.halten;
        }
        if self.halten > self.anstieg {
            self.anstieg += (self.halten - self.anstieg) * k.attack;
        } else {
            self.anstieg = self.halten;
        }
        self.langsam += (self.halten - self.langsam) * if self.halten > self.langsam { k.laden } else { k.lang };
        if self.anstieg > self.schnell {
            self.schnell = self.anstieg;
        } else {
            self.schnell += (self.anstieg.max(self.langsam) - self.schnell) * k.kurz;
        }
        // in der Ruhe genau 0 (keine denormalen Zahlen, das Band kann abschalten)
        if ziel == 0.0 && self.schnell < 1e-7 && self.halten < 1e-7 {
            self.schnell = 0.0;
            self.halten = 0.0;
            self.anstieg = 0.0;
            if self.langsam < 1e-7 {
                self.langsam = 0.0;
            }
        }
        self.schnell
    }

    #[inline]
    pub fn still(&self) -> bool {
        self.halten == 0.0 && self.anstieg == 0.0 && self.langsam == 0.0 && self.schnell == 0.0
    }
}

/// Bezugspegel der automatischen Schwelle im Modus „Band“.
///
/// Die Schwelle liegt die volle Dynamik unter dem Bezugspegel: Ein gleichbleibender Pegel
/// bekommt die ganze Dynamik, und wird es leiser, lässt das Band nach, bis der Bezugspegel
/// nachgekommen ist (M: Ton nach 15 s um 2 … 22 dB leiser). Unter [`AUTO_BODEN_DB`] zählt der
/// Bezugspegel nicht: Leises Material bleibt unbearbeitet (M: aus der Stille bei −50 dBFS nur
/// der Anfang des Knies, bei −60 dBFS nichts).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutoBezug {
    /// Bezugspegel in dBFS
    pub pegel_db: f64,
}

impl Default for AutoBezug {
    fn default() -> Self {
        AutoBezug { pegel_db: -200.0 }
    }
}

impl AutoBezug {
    /// Ein Schritt der Dauer `dt` Sekunden mit dem Pegel `pegel_db` am Detektor.
    #[inline]
    pub fn schritt(&mut self, pegel_db: f64, dt: f64, anstieg: f64) {
        let abstand = self.pegel_db - pegel_db;
        if abstand < 0.0 {
            self.pegel_db -= abstand * anstieg;
        } else if abstand > 0.0 {
            // unter dem Boden gibt es nichts zu verfolgen: dort wartet der Bezug auf Signal
            let rate = AUTO_ABFALL.0 + AUTO_ABFALL.1 * (1.0 - (-abstand / AUTO_ABFALL.2).exp());
            self.pegel_db = (self.pegel_db - rate * dt).max(pegel_db).max(AUTO_BODEN_DB - 60.0);
        }
    }

    /// O(1)-Fortschritt über `anzahl` stille Schritte bei Detektorpegel `pegel_db`.
    #[inline]
    pub fn vorruecken_stille(&mut self, anzahl: usize, dt: f64, pegel_db: f64) {
        if anzahl == 0 {
            return;
        }
        let boden = AUTO_BODEN_DB - 60.0;
        let abstand = self.pegel_db - pegel_db;
        if abstand <= 0.0 {
            return;
        }
        if self.pegel_db <= boden {
            self.pegel_db = boden.max(pegel_db);
            return;
        }
        let rate = AUTO_ABFALL.0 + AUTO_ABFALL.1 * (1.0 - (-abstand / AUTO_ABFALL.2).exp());
        self.pegel_db = (self.pegel_db - rate * (dt * anzahl as f64)).max(pegel_db).max(boden);
    }

    /// Schwelle in dBFS für die Dynamik `dynamik_db`.
    #[inline]
    pub fn schwelle_db(&self, dynamik_db: f64) -> f64 {
        self.pegel_db.max(AUTO_BODEN_DB) - dynamik_db.abs()
    }

    /// Wie [`AutoBezug::schwelle_db`] mit einem anderen Boden (spektrale Dynamik).
    #[inline]
    pub fn schwelle_mit_boden_db(&self, dynamik_db: f64, boden_db: f64) -> f64 {
        self.pegel_db.max(boden_db) - dynamik_db.abs()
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

    // --- Modus „Band“: Zahlen aus der Referenzmessung am Vorbild ---

    #[test]
    fn kennlinie2_trifft_die_messung_am_vorbild() {
        // Glocke 1 kHz, Q 1 am Vorbild (= 0,7071 im Modell), Schwelle −40 dBFS: Betrag des
        // Versatzes bei d dB über der Schwelle (Referenz `k1_dyn_*`)
        let q = 1.0;
        let messung: [(f64, &[(f64, f64)]); 5] = [
            (-3.0, &[(-2.0, 0.003), (-1.0, 0.157), (0.0, 0.541), (1.0, 1.155), (2.0, 1.998), (4.0, 2.998)]),
            (-9.0, &[(-3.0, 0.047), (-2.0, 0.222), (0.0, 0.960), (2.0, 2.218), (4.0, 3.993), (8.0, 7.990), (12.0, 8.999)]),
            (-12.0, &[(-4.0, 0.082), (-2.0, 0.517), (0.0, 1.327), (2.0, 2.513), (4.0, 4.075), (10.0, 9.989), (15.0, 11.999)]),
            (-30.0, &[(-12.0, 1.306), (-6.0, 3.129), (0.0, 5.735), (6.0, 9.125), (12.0, 13.299), (20.0, 20.084), (40.0, 30.0)]),
            (12.0, &[(-2.0, 0.517), (0.0, 1.327), (4.0, 4.075), (20.0, 12.0)]),
        ];
        for (dynamik, punkte) in messung {
            let w = knie_breite(EqTyp::Glocke, 1000.0, q, dynamik);
            for (d, soll) in punkte {
                let ist = kennlinie2_betrag(*d, dynamik, w);
                assert!((ist - soll).abs() < 0.06, "Dynamik {dynamik} dB, {d} dB über der Schwelle: {ist:.3} statt {soll:.3}");
                assert_eq!(kennlinie2_db(-40.0 + d, -40.0, dynamik, w), ist.copysign(dynamik));
            }
        }
        // weit unter der Schwelle genau 0, nie über die Dynamik, monoton
        assert_eq!(kennlinie2_betrag(-30.0, -9.0, 7.7), 0.0);
        let mut vor = 0.0;
        for i in 0..800 {
            let v = kennlinie2_betrag(-20.0 + i as f64 * 0.05, -9.0, 7.7);
            assert!(v >= vor && v <= 9.0 && v - vor <= 0.0501);
            vor = v;
        }
    }

    #[test]
    fn knie_folgt_guete_dynamik_und_art() {
        // (Güte am Vorbild, Dynamik, gemessene Breite), Referenz `k_knie_*`
        for (q_v, r, soll) in [(0.1, -3.0, 18.45), (0.3, -9.0, 17.35), (0.5, -18.0, 24.45), (0.71, -9.0, 10.30), (1.0, -3.0, 4.30), (1.0, -9.0, 7.75), (1.0, -18.0, 19.10), (1.41, -9.0, 6.85), (4.0, -9.0, 6.75), (40.0, -18.0, 18.20), (1.0, -30.0, 45.95)] {
            let ist = knie_breite(EqTyp::Glocke, 1000.0, q_v, r);
            assert!((ist - soll).abs() < 0.3, "Q {q_v}, Dynamik {r}: {ist:.2} statt {soll:.2}");
        }
        // Güte in der Zählung des Vorbilds. Aktueller Rechenstand: jede Art √2 · q. Shelf aus
        // einem alten Projekt (r521): rund (q / Q0)²
        use osynth_modell::{EQ_STAND, EQ_STAND_R521};
        for typ in [EqTyp::Glocke, EqTyp::TiefenRegal, EqTyp::HoehenRegal] {
            assert!((guete_vorbild(typ, EQ_STAND, 0.7071) - 1.0).abs() < 1e-4);
            assert!((guete_vorbild(typ, EQ_STAND, 0.2828) - 0.4).abs() < 1e-4, "{typ:?}: Q 0,4 am Vorbild ist q 0,283");
        }
        assert!((guete_vorbild(EqTyp::Glocke, EQ_STAND_R521, 0.7071) - 1.0).abs() < 1e-4);
        for (q, soll) in [(0.46, 0.4), (0.603, 0.71), (0.7071, 1.0), (0.7716, 1.2)] {
            for typ in [EqTyp::TiefenRegal, EqTyp::HoehenRegal] {
                let ist = guete_vorbild(typ, EQ_STAND_R521, q);
                assert!((ist / soll - 1.0).abs() < 0.02, "Shelf r521 q {q}: {ist}");
            }
        }
        assert!((detektor_guete(0.71) - 0.762).abs() < 0.005);
        assert_eq!((detektor_guete(1e-9), detektor_guete(1e9)), DETEKTOR_Q_GRENZEN);
        assert!((knie_breite(EqTyp::TiefenRegal, 1000.0, 0.5, -9.0) - 14.8).abs() < 0.2);
        assert!((knie_breite(EqTyp::HoehenRegal, 1000.0, 0.5, -9.0) - 12.55).abs() < 0.2);
        // nahe der halben Abtastrate ist das Knie enger (Referenz `k_knie_f_12000`: 6,75 dB)
        assert!((knie_breite(EqTyp::Glocke, 12_000.0, 1.0, -9.0) - 6.75).abs() < 0.1);
        assert_eq!(knie_breite(EqTyp::Glocke, 3000.0, 1.0, -9.0), knie_breite(EqTyp::Glocke, 100.0, 1.0, -9.0));
        // Tabelle: außerhalb der letzte Wert, dazwischen linear über log x
        assert_eq!(tabelle(0.01, &KNIE_GLOCKE), 18.0);
        assert_eq!(tabelle(99.0, &KNIE_GLOCKE), 2.95);
        assert!((tabelle((0.1f64 * 0.2).sqrt(), &KNIE_GLOCKE) - 17.5).abs() < 1e-9);
        assert_eq!(tabelle(f64::NAN, &KNIE_GLOCKE), 18.0);
    }

    #[test]
    fn zeiten_treffen_die_messung_am_vorbild() {
        // Attack: (Frequenz, Güte am Vorbild, Prozent, gemessen in ms), Referenz `z_att_*`
        for (f, q_v, p, soll) in [
            (1000.0, 1.0, 0.0, 1.08),
            (1000.0, 1.0, 50.0, 3.38),
            (1000.0, 1.0, 75.0, 12.84),
            (1000.0, 1.0, 100.0, 38.31),
            (1000.0, 1.0, 60.0, 5.89),
            (1000.0, 1.0, 80.0, 16.32),
            (1000.0, 1.0, 95.0, 31.40),
            (3000.0, 0.1, 50.0, 7.96),
            (3000.0, 0.1, 100.0, 60.60),
            (12_000.0, 0.3, 100.0, 26.34),
            (12_000.0, 0.1, 0.0, 3.11),
            (12_000.0, 0.3, 0.0, 1.96),
            (12_000.0, 0.3, 50.0, 3.48),
            (12_000.0, 1.0, 0.0, 0.81),
            (12_000.0, 1.0, 50.0, 1.99),
            (3000.0, 0.3, 0.0, 3.34),
            (300.0, 1.0, 100.0, 59.66),
            (100.0, 1.0, 100.0, 93.37),
            (1000.0, 3.0, 100.0, 29.78),
            (3000.0, 10.0, 75.0, 6.62),
            (12_000.0, 40.0, 100.0, 16.94),
        ] {
            let ist = attack_s(EqTyp::Glocke, f, q_v, p / 100.0) * 1e3;
            assert!((ist / soll - 1.0).abs() < 0.08, "Attack {f} Hz, Q {q_v}, {p} %: {ist:.2} ms statt {soll:.2} ms");
        }
        for (typ, p, soll) in [(EqTyp::TiefenRegal, 0.0, 2.73), (EqTyp::TiefenRegal, 50.0, 9.21), (EqTyp::TiefenRegal, 100.0, 106.4), (EqTyp::HoehenRegal, 50.0, 3.74), (EqTyp::HoehenRegal, 100.0, 27.46)] {
            let ist = attack_s(typ, 1000.0, 0.5, p / 100.0) * 1e3;
            assert!((ist / soll - 1.0).abs() < 0.05, "{typ:?} {p} %: {ist:.2} ms statt {soll:.2} ms");
        }
        // Release: (Prozent, langsamer Pol, schneller Pol in ms) aus der Anpassung mit dem
        // Haltezustand davor, Referenz `z2_release_*`, `z_rel_fein_*`
        for (p, lang, kurz) in [(5.0, 111.2, 1.0), (20.0, 131.6, 7.8), (30.0, 163.5, 18.9), (40.0, 200.2, 32.1), (50.0, 243.9, 47.1), (60.0, 286.6, 63.5), (70.0, 329.8, 79.2), (80.0, 420.3, 112.2), (90.0, 518.3, 148.2), (100.0, 616.2, 183.3)] {
            let (l, k) = release_s(EqTyp::Glocke, 1000.0, p / 100.0);
            assert!((l * 1e3 / lang - 1.0).abs() < 0.01 && (k * 1e3 - kurz).abs() < 1.0, "Release {p} %: {:.1}/{:.1} ms statt {lang}/{kurz}", l * 1e3, k * 1e3);
        }
        // unter 1 kHz ist der schnelle Pol länger (Referenz `z_rel_f_100_100`: 260 ms), und das
        // Ziel hält länger
        assert!((release_s(EqTyp::Glocke, 100.0, 1.0).1 * 1e3 - 260.0).abs() < 8.0);
        for (f, q_v, soll) in [(1000.0, 1.0, 11.3), (100.0, 1.0, 16.0), (300.0, 1.0, 13.5), (12_000.0, 1.0, 9.75), (1000.0, 0.3, 13.5), (1000.0, 10.0, 11.3)] {
            let ist = halten_s(EqTyp::Glocke, f, q_v) * 1e3;
            assert!((ist - soll).abs() < 0.5, "Halten {f} Hz, Q {q_v}: {ist:.1} ms statt {soll}");
        }
        // Ladezeit des langsamen Zustands bei Attack 0 / 50 / 100 %
        for (p, soll) in [(0.0, 127.0), (0.5, 56.5), (1.0, 50.5)] {
            assert!((laden_s(p) * 1e3 - soll).abs() < 0.5, "Laden {p}: {:.1} ms statt {soll}", laden_s(p) * 1e3);
        }
        // Reglerstand außerhalb von 0 … 1 wird begrenzt
        assert_eq!(attack_s(EqTyp::Glocke, 1000.0, 0.7, 5.0), attack_s(EqTyp::Glocke, 1000.0, 0.7, 1.0));
        assert_eq!(attack_s(EqTyp::Glocke, 1000.0, 0.7, -5.0), attack_s(EqTyp::Glocke, 1000.0, 0.7, 0.0));
    }

    /// Zeitglied mit Zielwerten je Abschnitt (dB, Sekunden) laufen lassen; liefert den Ausgang
    /// zu den Zeiten `wann` (Sekunden ab Anfang).
    fn verlauf(abschnitte: &[(f64, f64)], attack: f64, release: f64, wann: &[f64]) -> Vec<f64> {
        let rate = 12_000.0;
        let q = 1.0;
        let k = ZeitKoeffizienten::neu(&Zeiten::neu(EqTyp::Glocke, 1000.0, q, attack, release), rate);
        let mut z = Zeitglied::default();
        let mut aus = vec![f64::NAN; wann.len()];
        let mut schritt = 0u64;
        for (ziel, dauer) in abschnitte {
            for _ in 0..(dauer * rate) as u64 {
                let v = z.schritt(*ziel, &k);
                schritt += 1;
                for (a, w) in aus.iter_mut().zip(wann) {
                    if schritt == (w * rate).round() as u64 {
                        *a = v;
                    }
                }
            }
        }
        aus
    }

    #[test]
    fn zeitglied_attack_ein_pol_release_zwei_pole_und_stoesse() {
        // Attack 50 %: 63 % nach 3,4 ms, unabhängig von der Höhe (Referenz `z1_attack_50`, `z3_hoehe_*`)
        for hoehe in [3.25, 6.0, 12.0] {
            let v = verlauf(&[(hoehe, 0.1)], 0.5, 0.5, &[0.00338, 0.0078]);
            assert!((v[0] / hoehe - 0.632).abs() < 0.02 && (v[1] / hoehe - 0.9).abs() < 0.02, "Höhe {hoehe}: {v:?}");
        }
        // Release nach langem Halten von 12 dB (Referenz `z2_release_0`, `z1_attack_50`,
        // `z2_release_100`): Zeit nach dem Abfall in ms und Minderung in dB
        let nach = |release: f64, zeiten: &[f64]| {
            let wann: Vec<f64> = zeiten.iter().map(|t| 3.0 + t * 1e-3).collect();
            verlauf(&[(12.0, 3.0), (0.0, 5.0)], 0.5, release, &wann)
        };
        for (release, zeiten, soll) in [
            (0.0, [10.0, 20.0, 40.0, 100.0, 200.0, 500.0], [11.70, 10.95, 9.27, 5.41, 2.21, 0.15]),
            (0.5, [10.0, 20.0, 50.0, 100.0, 200.0, 500.0], [11.96, 11.88, 11.38, 9.91, 6.76, 1.99]),
            (1.0, [20.0, 100.0, 200.0, 500.0, 1000.0, 2000.0], [11.98, 11.61, 10.73, 7.36, 3.46, 0.66]),
        ] {
            let v = nach(release, &zeiten);
            for (ist, soll) in v.iter().zip(soll) {
                assert!((ist - soll).abs() < 0.12, "Release {release}: {v:?} statt {soll:?}");
            }
        }
        // Stöße (Referenz `z_stoesse_a*_r*`): Länge des Stoßes in ms, Attack, Release, Zeiten
        // nach dem Stoß in ms und Minderung in dB. Wie lange die Minderung anlag und wie der
        // Attack steht, bestimmt den Rücklauf.
        for (laenge, attack, release, zeiten, soll) in [
            (2.0, 0.0, 0.0, [5.0, 10.0, 20.0, 50.0, 100.0], [8.32, 4.96, 1.69, 0.80, 0.52]),
            (10.0, 0.0, 0.0, [5.0, 10.0, 20.0, 50.0, 100.0], [8.33, 4.96, 1.71, 1.28, 0.82]),
            (50.0, 0.0, 0.0, [5.0, 10.0, 20.0, 50.0, 100.0], [8.33, 4.96, 4.09, 3.24, 2.07]),
            (250.0, 0.0, 0.0, [5.0, 10.0, 20.0, 50.0, 100.0], [10.37, 10.15, 9.53, 7.39, 4.73]),
            (10.0, 0.0, 0.5, [10.0, 20.0, 50.0, 100.0, 200.0], [11.22, 9.65, 5.93, 2.95, 1.15]),
            (50.0, 0.0, 0.5, [10.0, 20.0, 50.0, 100.0, 200.0], [11.22, 9.94, 7.20, 4.72, 2.64]),
            (2.0, 0.5, 0.0, [5.0, 10.0, 20.0, 50.0, 100.0], [8.07, 4.96, 1.83, 1.46, 0.94]),
            (50.0, 0.5, 0.0, [5.0, 10.0, 20.0, 50.0, 100.0], [8.33, 7.21, 6.84, 5.33, 3.41]),
            (10.0, 0.5, 0.5, [10.0, 20.0, 50.0, 100.0, 200.0], [10.82, 9.41, 6.38, 3.80, 1.92]),
            (10.0, 0.5, 1.0, [10.0, 50.0, 100.0, 200.0, 400.0], [11.32, 9.70, 8.05, 5.69, 3.14]),
            (2.0, 1.0, 0.5, [10.0, 20.0, 50.0, 100.0, 200.0], [2.25, 2.36, 2.11, 1.75, 1.17]),
            (10.0, 1.0, 0.5, [10.0, 20.0, 50.0, 100.0, 200.0], [3.90, 3.79, 3.40, 2.82, 1.88]),
            (50.0, 1.0, 0.5, [10.0, 20.0, 50.0, 100.0, 200.0], [8.77, 8.54, 7.82, 6.57, 4.44]),
        ] {
            let ende = 0.5 + laenge * 1e-3;
            let wann: Vec<f64> = zeiten.iter().map(|t| ende + t * 1e-3).collect();
            let v = verlauf(&[(0.0, 0.5), (12.0, laenge * 1e-3), (0.0, 2.0)], attack, release, &wann);
            for (ist, soll) in v.iter().zip(soll) {
                assert!((ist - soll).abs() < 0.6, "Stoß {laenge} ms, Attack {attack}, Release {release}: {v:?} statt {soll:?}");
            }
        }
        // und kommt in der Ruhe genau bei 0 an
        let mut z = Zeitglied::auf(12.0);
        let k = ZeitKoeffizienten::neu(&Zeiten::neu(EqTyp::Glocke, 1000.0, 1.0, 0.5, 0.5), 12_000.0);
        for _ in 0..200_000 {
            z.schritt(0.0, &k);
        }
        assert_eq!(z, Zeitglied::default());
    }

    #[test]
    fn auto_bezug_haelt_gleichmaessiges_voll_und_laesst_bei_leiserem_nach() {
        let dt = 1.0 / 12_000.0;
        let anstieg = Einpol::koeffizient(AUTO_ANSTIEG_S, 12_000.0);
        let laufen = |b: &mut AutoBezug, pegel: f64, sekunden: f64| {
            for _ in 0..(sekunden / dt) as usize {
                b.schritt(pegel, dt, anstieg);
            }
        };
        let mut b = AutoBezug::default();
        // aus der Stille: unter dem Boden zählt −40 dBFS
        assert_eq!(b.schwelle_db(-12.0), -52.0);
        laufen(&mut b, -50.0, 5.0);
        assert_eq!(b.schwelle_db(-12.0), -52.0, "leises Material hebt die Schwelle nicht");
        // gleichbleibend −30 dBFS: Schwelle die volle Dynamik darunter
        laufen(&mut b, -30.0, 2.0);
        assert!((b.schwelle_db(-12.0) + 42.0).abs() < 0.01 && (b.schwelle_db(6.0) + 36.0).abs() < 0.01);
        // 10 dB leiser: der Bezug fällt mit 1,2 … 1,5 dB/s und ist nach gut 8 s da (gemessen:
        // Abstand 7,7 / 5,7 / 3,2 / 0,7 dB nach 1,5 / 3 / 5 / 7,5 s)
        b.pegel_db = -20.0;
        let mut zeit = 0.0;
        for (bis, soll) in [(1.5, 7.71), (3.0, 5.69), (5.0, 3.21), (7.5, 0.72)] {
            laufen(&mut b, -30.0, bis - zeit);
            zeit = bis;
            assert!((b.pegel_db + 30.0 - soll).abs() < 0.8, "nach {bis} s: Abstand {:.2} statt {soll}", b.pegel_db + 30.0);
        }
        laufen(&mut b, -30.0, 2.0);
        assert_eq!(b.pegel_db, -30.0, "kommt genau an und schwingt nicht über");
        // lauter: folgt schnell
        laufen(&mut b, -10.0, 0.5);
        assert!((b.pegel_db + 10.0).abs() < 0.2);
    }
}
