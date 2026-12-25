//! Dynamik eines Bands im Modus „Band“ (OSY-59, Paket Q2): Detektor, Regelung und die
//! Mischung, mit der das Band seinen Gain bewegt.
//!
//! # Wie das Vorbild ein dynamisches Band bewegt (M)
//! Am Vorbild gemessen (Fälle `n_form_*`, `f_voll_*`): Das Band entwirft sein Filter nicht mit
//! einem wandernden Gain neu, sondern **mischt zwischen zwei festen Filtern**, dem mit dem
//! eingestellten Gain (`H0`) und dem mit Gain + Dynamik (`H1`):
//!
//! ```text
//! H = H0 + m · (H1 − H0)        m = 0 … 1
//! ```
//!
//! `m` ist so gewählt, dass der Gain in der Mitte des Bands (beim Shelf: auf dem Plateau) in dB
//! der Kennlinie folgt. Neben der Mitte ist die Kurve bei halber Regelung deshalb schmaler als
//! eine Glocke mit halbem Gain (gemessen bis 1,0 dB Unterschied, die Mischung trifft es auf
//! 0,2 dB). Die Filter selbst stehen still; es bewegt sich nur ein Faktor je Sample. Das ist
//! auch der Grund für die geringe Verzerrung.
//!
//! # Einbau
//! Der [`Bandregler`] rechnet nur die Differenz `m · (H1 − H0)` auf dem Eingang des Bands und
//! addiert sie hinter dem Band ([`Bandregler::merken`] vor, [`Bandregler::rechnen`] nach
//! `Band::rechnen`). Das Band selbst bleibt dabei statisch (`H0`), mit allem, was es kann
//! (Blenden, Umbau). Wechselt Art, Flanke oder Kanal eines regelnden Bands, blendet der Regler
//! seine Dynamik in 5 ms aus, baut seine Filter neu und blendet in 5 ms wieder ein; Versatz
//! und Bezugspegel bleiben dabei stehen (das Band selbst überblendet wie immer ohne Lücke). `H0` rechnet der Regler ein zweites Mal selbst, damit er von den
//! Übergängen des Bands unabhängig ist; ein dynamisches Band kostet so drei Filter statt einem.
//! Die Einstellungen bekommt er wie das Band über die Parameter und glättet sie genauso.
//!
//! # Detektor (M)
//! * Glocke: Bandpass zweiter Ordnung bei der Bandfrequenz, Güte 1,073 · Q (Zählung des
//!   Vorbilds, siehe `dynamik::guete_vorbild`).
//! * Shelf: Tief- bzw. Hochpass zweiter Ordnung bei der Shelf-Frequenz, gleiche Güte, bei
//!   jeder Flanke des Shelfs.
//! * Auslöser „Frei“: Hochpass an der unteren und Tiefpass an der oberen Grenze, beide zweiter
//!   Ordnung mit Güte 0,81; das Bandfilter entfällt. Zwischen den Grenzen heben die beiden
//!   Filter zusammen leicht an (0,45 dB bei 400 … 2500 Hz), das Vorbild bleibt dort flach und
//!   stimmt an Ecken und Flanken trotzdem mit ihnen überein (M: 13 Frequenzen). Ein flacher
//!   Ausgleich in der Mitte des Bereichs ([`Detektor::frei_ausgleich`]) nimmt die Anhebung
//!   heraus: größte Abweichung danach 0,15 dB statt 0,5 dB.
//!
//! # Hüllkurve (A, eigenes Verfahren)
//! Gesucht ist das Quadrat der Spitze des Detektorsignals `y`, ohne Welligkeit für einen Ton
//! (das Band soll nicht mit der doppelten Signalfrequenz modulieren) und richtig für gemischtes
//! Material. Dazu braucht es zu `y` den um 90° gedrehten Anteil `ŷ`: Hüllkurve² = `y² + ŷ²`.
//!
//! Das Filter (Zustandsvariablenfilter) liefert Bandpass `b`, Tiefpass `t` und Hochpass `h`.
//! Für einen Ton sind `t` und `h` gegenphasig und gegen `b` um 90° gedreht; ihre Spitzen `T`,
//! `B`, `H` erfüllen `B² = T·H`. Geglättet schwanken `⟨t²⟩`, `⟨h²⟩` und `⟨−t·h⟩` im Gleichtakt,
//! ihre Quotienten sind also frei von Welligkeit und liefern die Verhältnisse `T/H` usw.:
//!
//! * Glocke (`y = b`): `ŷ² = ½ · (t² · ⟨−t·h⟩/⟨t²⟩ + h² · ⟨−t·h⟩/⟨h²⟩)`; beide Summanden sind für
//!   einen Ton genau `B² sin²`.
//! * Tiefpass (`y = t`): `ŷ² = b² · ⟨t²⟩/⟨−t·h⟩`, Hochpass (`y = h`): `ŷ² = b² · ⟨h²⟩/⟨−t·h⟩`,
//!   begrenzt auf das Vierfache der eigenen mittleren Leistung.
//!
//! Für einen Ton ist das genau die Spitze, ohne Welligkeit. Bei gemischtem Material stimmt der
//! Mittelwert mit der wahren Hüllkurve (Hilbert) auf 0,2 dB, die Spitzen meist auf 1 dB (rosa
//! Rauschen, Bass mit Becken ohne Mitten, zwei Töne weit auseinander, Rauschen mit Ton,
//! Schläge; Glocke mit Güte 0,3 … 4, Shelfs bei 200 Hz … 5 kHz).
//!
//! Bis zum zweiten Schritt stand hier für die Glocke `b² − t·h` (für einen Ton dasselbe) und
//! für die Shelfs `(b² − t·h) · √(⟨t²⟩/⟨h²⟩)`. Im Produkt `t·h` multipliziert sich aber alles
//! unter dem Band mit allem darüber: Bei breitbandigem Material las die Glocke zu hoch (rosa
//! Rauschen +0,8 dB im Mittel, mit Güte 0,3 +3,2 dB; Bass und Becken ohne Mitten +10 dB) und
//! das Shelf 5 bis 7 dB zu tief. Mit einzelnen Tönen, wie am Messplatz, fällt das nicht auf.
//!
//! Der Pegel ist der Spitzenwert: Ein Sinus mit der Spitze −20 dBFS im Durchlass ergibt −20 dBFS.
use super::dynamik::{AUTO_ANSTIEG_S, AutoBezug, FREI_Q, ZeitKoeffizienten, Zeiten, Zeitglied, detektor_guete, guete_vorbild, kennlinie2_betrag, knie_breite};
use super::{BLENDE_S, GLEITZEIT_S, TAKT};
use crate::bausteine::filter::{Entwerfer, Kaskade, Satz, Vorgabe};
use crate::bausteine::glaettung::{Einpol, LogRampe, Rampe};
use osynth_modell::{DynAusloeser, DynModus, DynQuelle, EQ_FLANKEN, EQ_STAND, EQ_STAND_R521, EqKanal, EqTyp, eq_param, eq_wirksame_flanke};

/// Abstand in Samples, in dem die Regelung einen neuen Wert bestimmt; dazwischen gleitet die
/// Mischung linear. Vier Samples sind bei 48 kHz 83 µs, die kürzeste Zeitkonstante ist 100 µs.
pub const UNTERTAKT: usize = 4;
/// Glättung der Leistungen für die Hüllkurve von Tief- und Hochpass in Sekunden
const VERHAELTNIS_ZEIT_S: f64 = 0.005;

/// Zustandsvariablenfilter zweiter Ordnung (TPT), zwei Kanäle.
#[derive(Clone, Copy, Debug, Default)]
struct Svf {
    k: f64,
    a1: f64,
    a2: f64,
    a3: f64,
    ic1: [f64; 2],
    ic2: [f64; 2],
}

impl Svf {
    fn setzen(&mut self, frequenz: f64, q: f64, abtastrate: f64) {
        let g = (std::f64::consts::PI * frequenz.clamp(1.0, 0.45 * abtastrate) / abtastrate).tan();
        self.k = 1.0 / q.max(1e-3);
        self.a1 = 1.0 / (1.0 + g * (g + self.k));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }

    /// Ein Sample auf Kanal `c`: (Bandpass ohne Normierung, Tiefpass, Hochpass). Für einen Ton
    /// sind Tief- und Hochpass gegenphasig und gegen den Bandpass um 90° gedreht, und
    /// `bp² − tp·hp` ist das Quadrat der Spitze des Bandpasses.
    #[inline]
    fn schritt(&mut self, c: usize, v0: f64) -> (f64, f64, f64) {
        let v3 = v0 - self.ic2[c];
        let v1 = self.a1 * self.ic1[c] + self.a2 * v3;
        let v2 = self.ic2[c] + self.a2 * self.ic1[c] + self.a3 * v3;
        self.ic1[c] = 2.0 * v1 - self.ic1[c];
        self.ic2[c] = 2.0 * v2 - self.ic2[c];
        (v1, v2, v0 - self.k * v1 - v2)
    }

    fn zuruecksetzen(&mut self) {
        self.ic1 = [0.0; 2];
        self.ic2 = [0.0; 2];
    }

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

/// Welches Filter der Detektor benutzt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetektorArt {
    Bandpass,
    Tiefpass,
    Hochpass,
    /// Hochpass an der unteren, Tiefpass an der oberen Grenze
    Frei,
}

/// Detektor: Filter und Hüllkurve, liefert das Quadrat der Spitze.
#[derive(Clone, Copy, Debug)]
pub struct Detektor {
    art: DetektorArt,
    /// Bandfilter bzw. beim freien Auslöser der Tiefpass an der oberen Grenze
    haupt: Svf,
    /// freier Auslöser: Hochpass an der unteren Grenze
    vor: Svf,
    /// freier Auslöser: Ausgleich in der Mitte des Bereichs (Bandpass, dessen Ausgang mit
    /// `mitte_anteil` dazukommt; 0 = kein Ausgleich)
    mitte: Svf,
    mitte_anteil: f64,
    /// geglättete Leistung von Tief- und Hochpass und ihr geglättetes Produkt (mal −1) je Kanal
    e_tief: [f64; 2],
    e_hoch: [f64; 2],
    e_kreuz: [f64; 2],
    glatt: f64,
    entworfen: (DetektorArt, f64, f64, f64),
}

impl Detektor {
    pub fn neu(abtastrate: f64) -> Detektor {
        Detektor {
            art: DetektorArt::Bandpass,
            haupt: Svf::default(),
            vor: Svf::default(),
            mitte: Svf::default(),
            mitte_anteil: 0.0,
            e_tief: [0.0; 2],
            e_hoch: [0.0; 2],
            e_kreuz: [0.0; 2],
            glatt: Einpol::koeffizient(VERHAELTNIS_ZEIT_S, abtastrate),
            entworfen: (DetektorArt::Bandpass, 0.0, 0.0, 0.0),
        }
    }

    /// Filterart für die Art des Bands und den Auslöser.
    pub fn art_fuer(typ: EqTyp, ausloeser: DynAusloeser) -> DetektorArt {
        match (ausloeser, typ) {
            (DynAusloeser::Frei, _) => DetektorArt::Frei,
            (_, EqTyp::TiefenRegal) => DetektorArt::Tiefpass,
            (_, EqTyp::HoehenRegal) => DetektorArt::Hochpass,
            _ => DetektorArt::Bandpass,
        }
    }

    /// Filter einstellen. Band: `frequenz` und Güte des Bands in der Zählung des Vorbilds
    /// ([`guete_vorbild`]). Frei: `tief` und `hoch` in Hz.
    /// Billig, wenn sich nichts geändert hat. Wechselt die Filterart, beginnt der Zustand leer.
    pub fn einstellen(&mut self, art: DetektorArt, frequenz: f64, q: f64, tief: f64, hoch: f64, abtastrate: f64) {
        let (a, b) = if art == DetektorArt::Frei { (tief.min(hoch), hoch.max(tief)) } else { (frequenz, 0.0) };
        let neu = (art, a, b, q);
        if neu == self.entworfen {
            return;
        }
        if art != self.art {
            self.zuruecksetzen();
        }
        self.art = art;
        self.entworfen = neu;
        if art == DetektorArt::Frei {
            self.vor.setzen(a, FREI_Q, abtastrate);
            self.haupt.setzen(b, FREI_Q, abtastrate);
            let (mitte, guete, anteil) = Detektor::frei_ausgleich(a, b, abtastrate);
            self.mitte.setzen(mitte, guete, abtastrate);
            self.mitte_anteil = anteil;
        } else {
            self.haupt.setzen(frequenz, detektor_guete(q), abtastrate);
        }
    }

    /// Ausgleich des freien Auslösers für die Grenzen `tief` < `hoch`: (Frequenz, Güte, Anteil).
    /// Hoch- und Tiefpass heben in der Mitte zwischen den Grenzen zusammen um `G` an (wenn die
    /// Grenzen einige Oktaven auseinanderliegen und nicht zu weit); ein Bandpass in der
    /// geometrischen Mitte, mit dem Anteil `1/G − 1` dazugemischt, nimmt genau das heraus. Seine
    /// Güte ist so gewählt, dass er an den Grenzen selbst kaum noch wirkt (15 % seiner Tiefe).
    pub fn frei_ausgleich(tief: f64, hoch: f64, abtastrate: f64) -> (f64, f64, f64) {
        let grenze = |f: f64| (std::f64::consts::PI * f.clamp(1.0, 0.45 * abtastrate) / abtastrate).tan();
        let (gt, gh) = (grenze(tief), grenze(hoch));
        let mitte = (tief.max(1.0) * hoch.max(1.0)).sqrt();
        if !(gh > gt) {
            return (mitte, 1.0, 0.0);
        }
        let gm = grenze(mitte);
        // Betrag von Hochpass (bei gm/gt) und Tiefpass (bei gm/gh), beide mit der Güte FREI_Q
        let nenner = |w: f64| ((1.0 - w * w).powi(2) + (w / FREI_Q).powi(2)).sqrt();
        let (wt, wh) = (gm / gt, gm / gh);
        let anhebung = wt * wt / nenner(wt) / nenner(wh);
        if anhebung <= 1.0 {
            return (mitte, 1.0, 0.0);
        }
        let weite = (gh / gt).sqrt();
        (mitte, (2.25 / (weite - 1.0 / weite)).clamp(0.3, 8.0), 1.0 / anhebung - 1.0)
    }

    pub fn zuruecksetzen(&mut self) {
        self.haupt.zuruecksetzen();
        self.vor.zuruecksetzen();
        self.mitte.zuruecksetzen();
        self.e_tief = [0.0; 2];
        self.e_hoch = [0.0; 2];
        self.e_kreuz = [0.0; 2];
    }

    pub fn ohne_winzig(&mut self) {
        self.haupt.ohne_winzig();
        self.vor.ohne_winzig();
        self.mitte.ohne_winzig();
        for v in self.e_tief.iter_mut().chain(&mut self.e_hoch).chain(&mut self.e_kreuz) {
            if v.abs() < 1e-60 {
                *v = 0.0;
            }
        }
    }

    #[inline]
    pub fn still(&self) -> bool {
        self.haupt.still()
            && self.vor.still()
            && self.mitte.still()
            && self.e_tief[0] < 1e-36
            && self.e_tief[1] < 1e-36
            && self.e_hoch[0] < 1e-36
            && self.e_hoch[1] < 1e-36
            && self.e_kreuz[0].abs() < 1e-36
            && self.e_kreuz[1].abs() < 1e-36
    }

    /// Ein Sample auf Kanal `c`: Quadrat der Spitze des Detektorsignals.
    #[inline]
    pub fn schritt(&mut self, c: usize, x: f64) -> f64 {
        let (v, tp, hp) = match self.art {
            DetektorArt::Frei => {
                let (_, _, mut h) = self.vor.schritt(c, x);
                if self.mitte_anteil != 0.0 {
                    let (b, _, _) = self.mitte.schritt(c, h);
                    h += self.mitte_anteil * self.mitte.k * b;
                }
                self.haupt.schritt(c, h)
            }
            _ => self.haupt.schritt(c, x),
        };
        // geglättete Leistungen und ihr Produkt: daraus die Verhältnisse der Spitzen
        self.e_tief[c] += (tp * tp - self.e_tief[c]) * self.glatt;
        self.e_hoch[c] += (hp * hp - self.e_hoch[c]) * self.glatt;
        self.e_kreuz[c] += (-tp * hp - self.e_kreuz[c]) * self.glatt;
        let (et, eh, ex) = (self.e_tief[c], self.e_hoch[c], self.e_kreuz[c]);
        let gueltig = ex > 1e-60;
        match self.art {
            DetektorArt::Bandpass => {
                // gedrehter Anteil des Bandpasses aus Tief- und Hochpass je für sich
                let mut quer = 0.0;
                if gueltig {
                    if et > 1e-60 {
                        quer += tp * tp * (ex / et);
                    }
                    if eh > 1e-60 {
                        quer += hp * hp * (ex / eh);
                    }
                }
                // Spitze 0 dB in der Mitte: mal 1/Q
                self.haupt.k * self.haupt.k * (v * v + 0.5 * quer)
            }
            art => {
                let (y, eigen) = if art == DetektorArt::Hochpass { (hp, eh) } else { (tp, et) };
                let quer = if gueltig { (v * v * (eigen / ex)).min(4.0 * eigen) } else { (v * v).min(4.0 * eigen) };
                y * y + quer
            }
        }
    }
}

/// Aufbau, mit dem der Regler gerade rechnet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Aufbau {
    typ: EqTyp,
    ordnung: usize,
    kanal: EqKanal,
    /// Rechenstand bis r521 (wie `Band`: bestimmt Flanke und Entwurf)
    alt: bool,
}

/// Dynamik eines Bands im Modus „Band“. Siehe den Modulkopf.
pub struct Bandregler {
    // --- Einstellungen (Ziel) ---
    benutzt: bool,
    an: bool,
    modus: DynModus,
    typ: EqTyp,
    flanke_db: u32,
    stand: u8,
    kanal: EqKanal,
    frequenz: LogRampe,
    gain: Rampe,
    q: LogRampe,
    dynamik_db: Rampe,
    schwelle_db: f64,
    schwelle_auto: bool,
    attack: f64,
    release: f64,
    ausloeser: DynAusloeser,
    tief: f64,
    hoch: f64,
    quelle: DynQuelle,
    /// Dynamik umgehen: Der Regler ruht (blendet aus), das Band bleibt statisch
    umgehen: bool,
    /// Der EQ rechnet in linearer Phase: Die Bänder filtern nicht selbst (ihre Kurve steckt im
    /// Kern der Faltung), der Regler mischt deshalb gegen den Durchlass (siehe [`Bandregler::linear`])
    linear: bool,
    // --- Lauf ---
    lauf: Option<Aufbau>,
    /// Anteil der Dynamik, 0 … 1 (Blende beim Ein- und Ausschalten und beim Umbau), je Sample
    blende: Rampe,
    h0: Kaskade,
    h1: Kaskade,
    satz: Satz,
    /// zuletzt entworfen für (Frequenz, Gain von H0, Gain von H1, Q)
    entworfen: (f64, f64, f64, f64),
    /// zuletzt eingestellte Regelungsparameter (spart Detektor- & Zeiten-Neuberechnung alle 16 Samples)
    regelung_cache: (EqTyp, u8, f64, f64, f64, f64, f64, DynAusloeser, f64, f64),
    detektor: Detektor,
    zeit: Zeitglied,
    auto: AutoBezug,
    koeff: ZeitKoeffizienten,
    anstieg: f64,
    knie_db: f64,
    /// lineare Verstärkung in der Mitte von H0 und H1 (für die Mischung)
    a0: f64,
    a1: f64,
    /// Gain von H0 mal Skalierung in dB und die Skalierung
    g0: f64,
    skalierung: f64,
    /// Mischung im Augenblick, ihr Schritt je Sample und die Samples bis zum nächsten Untertakt
    m: f64,
    m_schritt: f64,
    unter_rest: usize,
    /// größtes Quadrat der Spitze seit dem letzten Untertakt
    spitze2: f64,
    /// Betrag des Versatzes im Augenblick, dB (ohne Skalierung), und der Pegel am Detektor
    betrag_db: f64,
    pegel_db: f64,
    /// größter Pegel am Detektor seit dem letzten [`Bandregler::anzeige`]
    pegel_max_db: f64,
    /// Eingang des Bands im laufenden Stück
    vor_l: [f64; TAKT],
    vor_r: [f64; TAKT],
    abtastrate: f64,
}

impl Bandregler {
    pub fn neu(abtastrate: f64) -> Bandregler {
        let takt_rate = abtastrate / TAKT as f64;
        Bandregler {
            benutzt: false,
            an: true,
            modus: DynModus::Klassisch,
            typ: EqTyp::Glocke,
            flanke_db: 12,
            stand: EQ_STAND,
            kanal: EqKanal::Stereo,
            frequenz: LogRampe::neu(1000.0, GLEITZEIT_S, takt_rate),
            gain: Rampe::neu(0.0, GLEITZEIT_S, takt_rate),
            q: LogRampe::neu(1.0, GLEITZEIT_S, takt_rate),
            dynamik_db: Rampe::neu(0.0, GLEITZEIT_S, takt_rate),
            schwelle_db: -30.0,
            schwelle_auto: true,
            attack: 0.5,
            release: 0.5,
            ausloeser: DynAusloeser::Band,
            tief: eq_param::AUSLOESER_MIN,
            hoch: eq_param::AUSLOESER_MAX,
            quelle: DynQuelle::Eigen,
            umgehen: false,
            linear: false,
            lauf: None,
            blende: Rampe::neu(0.0, BLENDE_S, abtastrate),
            h0: Kaskade::neu(),
            h1: Kaskade::neu(),
            satz: Satz::DURCHLASS,
            entworfen: (0.0, 0.0, 0.0, 0.0),
            regelung_cache: (EqTyp::Glocke, 255, f64::NAN, f64::NAN, f64::NAN, f64::NAN, f64::NAN, DynAusloeser::Band, f64::NAN, f64::NAN),
            detektor: Detektor::neu(abtastrate),
            zeit: Zeitglied::default(),
            auto: AutoBezug::default(),
            koeff: ZeitKoeffizienten::neu(&Zeiten::neu(EqTyp::Glocke, 1000.0, 1.0, 0.5, 0.5), abtastrate / UNTERTAKT as f64),
            anstieg: Einpol::koeffizient(AUTO_ANSTIEG_S, abtastrate / UNTERTAKT as f64),
            knie_db: 4.0,
            a0: 1.0,
            a1: 1.0,
            g0: 0.0,
            skalierung: 1.0,
            m: 0.0,
            m_schritt: 0.0,
            unter_rest: 0,
            spitze2: 0.0,
            betrag_db: 0.0,
            pegel_db: -200.0,
            pegel_max_db: -200.0,
            vor_l: [0.0; TAKT],
            vor_r: [0.0; TAKT],
            abtastrate,
        }
    }

    /// Parameter des ersten Blocks eines Bands (`eq_param`, k 0 … 15); was den Regler nicht
    /// betrifft, übergeht er.
    pub fn parameter(&mut self, k: u32, wert: f64) {
        use eq_param::*;
        let an = wert >= 0.5;
        let stufe = wert.round().max(0.0) as usize;
        match k {
            BENUTZT => self.benutzt = an,
            AN => self.an = an,
            // der alte Parameter kennt nur die acht alten Arten (wie im Gerät)
            TYP => self.typ = EqTyp::aus_index(stufe.min(EqTyp::NAMEN_ALT.len() - 1)),
            FREQUENZ => self.frequenz.ziel(wert),
            GAIN => self.gain.ziel(wert),
            Q => self.q.ziel(wert),
            FLANKE => self.flanke_db = EQ_FLANKEN[stufe.min(EQ_FLANKEN.len() - 1)],
            KANAL => self.kanal = EqKanal::ALLE[stufe.min(EqKanal::ALLE.len() - 1)],
            DYNAMIK => self.dynamik_db.ziel(wert),
            SCHWELLE => self.schwelle_db = wert,
            SCHWELLE_AUTO => self.schwelle_auto = an,
            DYN_QUELLE => self.quelle = if an { DynQuelle::Sidechain } else { DynQuelle::Eigen },
            _ => {}
        }
    }

    /// Parameter des zweiten Blocks eines Bands (`eq_param`): Form und Rechenstand von Q1,
    /// k 8 … 15 von Q2.
    pub fn parameter_ext(&mut self, k: u32, wert: f64) {
        use eq_param::*;
        match k {
            FORM => self.typ = EqTyp::aus_index(wert.round().max(0.0) as usize),
            STAND => self.stand = wert.round().max(0.0) as u8,
            DYN_MODUS => self.modus = DynModus::ALLE[(wert.round().max(0.0) as usize).min(DynModus::ALLE.len() - 1)],
            DYN_ATTACK => self.attack = wert.clamp(0.0, 1.0),
            DYN_RELEASE => self.release = wert.clamp(0.0, 1.0),
            DYN_AUSLOESER => self.ausloeser = if wert >= 0.5 { DynAusloeser::Frei } else { DynAusloeser::Band },
            AUSLOESER_TIEF => self.tief = wert,
            AUSLOESER_HOCH => self.hoch = wert,
            DYN_UMGEHEN => self.umgehen = wert >= 0.5,
            _ => {}
        }
    }

    /// Lineare Phase (beim Einrichten des Geräts): Die Kurve des Bands mit seinem eingestellten
    /// Gain rechnet dann der Kern der Faltung hinter den Bändern. Der Regler mischt hier
    /// zwischen dem Durchlass und einem Filter, das nur die Dynamik als Gain hat; in der Mitte
    /// des Bands kommt so derselbe Gain heraus (Gain + Versatz, in dB genau). Die Dynamik
    /// selbst bleibt minimalphasig und wirkt ohne Verzug.
    pub fn linear(&mut self, an: bool) {
        self.linear = an;
    }

    /// Soll der Regler wirken?
    fn soll(&self) -> bool {
        self.benutzt && self.an && !self.umgehen && self.modus == DynModus::Band && self.typ.kann_dynamik() && (self.dynamik_db.wert() != 0.0 || self.dynamik_db.ziel_wert() != 0.0)
    }

    fn aufbau(&self) -> Aufbau {
        // Ordnung aus der wirksamen Flanke, wie `Band`
        let ordnung = ((eq_wirksame_flanke(self.typ, self.flanke_db, self.stand) as usize + 3) / 6).clamp(1, 16);
        Aufbau { typ: self.typ, ordnung, kanal: self.kanal, alt: self.stand == EQ_STAND_R521 }
    }

    /// Ruht der Regler ganz (kein Takt, keine Rechenzeit)?
    #[inline]
    pub fn ruht(&self) -> bool {
        self.lauf.is_none() && !self.soll()
    }

    /// Braucht der Regler in diesem Block eine Quelle für seinen Detektor, und welche?
    pub fn braucht_quelle(&self) -> Option<DynQuelle> {
        (!self.ruht()).then_some(self.quelle)
    }

    /// Versatz des Gains durch die Dynamik im Augenblick in dB (mit Skalierung und Blende).
    pub fn versatz_db(&self) -> f64 {
        if self.lauf.is_none() {
            return 0.0;
        }
        self.betrag_db.copysign(self.dynamik_db.wert()) * self.skalierung * self.blende.wert()
    }

    /// Pegel am Detektor im Augenblick in dBFS (für Tests und Anzeige).
    pub fn pegel_db(&self) -> f64 {
        self.pegel_db
    }

    /// Für die Anzeige: Pegel am Detektor im Augenblick, der größte seit dem letzten Aufruf und
    /// die wirksame Schwelle, alles in dBFS; `None`, solange der Regler nicht läuft.
    pub fn anzeige(&mut self) -> Option<(f64, f64, f64)> {
        self.lauf?;
        let spitze = self.pegel_max_db.max(self.pegel_db);
        self.pegel_max_db = -200.0;
        Some((self.pegel_db, spitze, self.schwelle_db()))
    }

    /// Schwelle im Augenblick in dBFS (die eingestellte oder die automatische).
    pub fn schwelle_db(&self) -> f64 {
        if self.schwelle_auto { self.auto.schwelle_db(self.dynamik_db.wert()) } else { self.schwelle_db }
    }

    /// Zahl der Filterabschnitte zweiter Ordnung, die gerade rechnen.
    pub fn abschnitte(&self) -> usize {
        self.h0.abschnitte() + self.h1.abschnitte()
    }

    /// Beide Filter entwerfen (im Takt gleitend oder sofort).
    fn entwerfen(&mut self, e: &Entwerfer, a: Aufbau, skalierung: f64, sofort: bool) {
        let (f, q) = (self.frequenz.wert(), self.q.wert());
        let gain = if self.linear { 0.0 } else { self.gain.wert() };
        let g0 = (gain * skalierung).clamp(-90.0, 90.0);
        let g1 = ((gain + self.dynamik_db.wert()) * skalierung).clamp(-90.0, 90.0);
        self.g0 = g0;
        self.skalierung = skalierung;
        if (f, g0, g1, q) == self.entworfen && !sofort {
            return;
        }
        self.a0 = crate::bausteine::glaettung::db_zu_faktor(g0);
        self.a1 = crate::bausteine::glaettung::db_zu_faktor(g1);
        self.entworfen = (f, g0, g1, q);
        let art = super::band::art(a.typ);
        for (kaskade, gain) in [(&mut self.h0, g0), (&mut self.h1, g1)] {
            e.entwerfen(&Vorgabe { art, frequenz: f, gain_db: gain, q, ordnung: a.ordnung, steilwand: false, alt: a.alt }, &mut self.satz);
            if sofort {
                kaskade.setzen(&Satz::DURCHLASS);
                kaskade.setzen(&self.satz);
            } else {
                kaskade.ziel(&self.satz, TAKT as u32);
            }
        }
    }

    /// Detektor und Zeiten an die Einstellungen anpassen (überspringt, wenn unverändert).
    fn regelung_einstellen(&mut self, a: Aufbau, sofort: bool) {
        // Güte in der Zählung des Vorbilds; sie hängt beim Shelf vom Rechenstand des Bands ab
        let (f, q) = (self.frequenz.wert(), guete_vorbild(a.typ, self.stand, self.q.wert()));
        let dyn_db = self.dynamik_db.wert();
        let schluessel = (a.typ, self.stand, f, q, self.attack, self.release, dyn_db, self.ausloeser, self.tief, self.hoch);
        if !sofort && schluessel == self.regelung_cache {
            return;
        }
        self.regelung_cache = schluessel;
        self.detektor.einstellen(Detektor::art_fuer(a.typ, self.ausloeser), f, q, self.tief, self.hoch, self.abtastrate);
        let rate = self.abtastrate / UNTERTAKT as f64;
        self.koeff = ZeitKoeffizienten::neu(&Zeiten::neu(a.typ, f, q, self.attack, self.release), rate);
        self.knie_db = knie_breite(a.typ, f, q, dyn_db);
    }

    /// Mit dem Ziel-Aufbau neu aufsetzen: Filter leer, Blende von 0. `behalten`: Die Regelung
    /// (Versatz, Bezugspegel der automatischen Schwelle) läuft weiter, wo sie war (Umbau am
    /// laufenden Band); sonst beginnt auch sie von vorn.
    fn aufsetzen(&mut self, e: &Entwerfer, skalierung: f64, behalten: bool) {
        let a = self.aufbau();
        self.lauf = Some(a);
        self.frequenz.einrasten();
        self.gain.einrasten();
        self.q.einrasten();
        self.dynamik_db.einrasten();
        self.entwerfen(e, a, skalierung, true);
        self.regelung_einstellen(a, true);
        self.unter_rest = 0;
        if behalten {
            return;
        }
        self.detektor.zuruecksetzen();
        self.zeit = Zeitglied::default();
        self.auto = AutoBezug::default();
        self.m = 0.0;
        self.m_schritt = 0.0;
        self.spitze2 = 0.0;
        self.betrag_db = 0.0;
        self.pegel_db = -200.0;
    }

    /// Alles sofort auf die Einstellungen setzen (ohne Gleiten und Blenden).
    pub fn einrasten(&mut self, e: &Entwerfer, skalierung: f64) {
        if self.soll() {
            self.aufsetzen(e, skalierung, false);
            self.blende.setzen(1.0);
        } else {
            self.lauf = None;
            self.blende.setzen(0.0);
            self.betrag_db = 0.0;
        }
    }

    /// Filter- und Detektorzustand löschen, Einstellungen bleiben.
    pub fn zuruecksetzen(&mut self) {
        self.h0.zuruecksetzen();
        self.h1.zuruecksetzen();
        self.detektor.zuruecksetzen();
        self.zeit = Zeitglied::default();
        self.auto = AutoBezug::default();
        self.m = 0.0;
        self.m_schritt = 0.0;
        self.spitze2 = 0.0;
        self.betrag_db = 0.0;
    }

    /// Darf der Stille-Schnellpfad diesen Bandregler überspringen?
    #[inline]
    pub fn stille_bereit(&self, skalierung: f64) -> bool {
        if self.ruht() {
            return true;
        }
        let Some(a) = self.lauf else {
            return false;
        };
        if !self.soll()
            || a != self.aufbau()
            || self.blende.wert() != 1.0
            || self.blende.laeuft()
            || self.frequenz.laeuft()
            || self.gain.laeuft()
            || self.q.laeuft()
            || self.dynamik_db.laeuft()
            || self.h0.gleitet()
            || self.h1.gleitet()
            || self.m != 0.0
            || self.m_schritt != 0.0
            || self.betrag_db != 0.0
            || self.spitze2 != 0.0
            || !self.zeit.still()
            || self.skalierung != skalierung
        {
            return false;
        }
        let (f, q_mod) = (self.frequenz.wert(), self.q.wert());
        let gain = if self.linear { 0.0 } else { self.gain.wert() };
        let dyn_db = self.dynamik_db.wert();
        let g0 = (gain * skalierung).clamp(-90.0, 90.0);
        let g1 = ((gain + dyn_db) * skalierung).clamp(-90.0, 90.0);
        if (f, g0, g1, q_mod) != self.entworfen {
            return false;
        }
        let q_v = guete_vorbild(a.typ, self.stand, q_mod);
        let schluessel = (a.typ, self.stand, f, q_v, self.attack, self.release, dyn_db, self.ausloeser, self.tief, self.hoch);
        if schluessel != self.regelung_cache {
            return false;
        }
        let schwelle = if self.schwelle_auto { self.auto.schwelle_db(dyn_db) } else { self.schwelle_db };
        kennlinie2_betrag(-300.0 - schwelle, dyn_db, self.knie_db) == 0.0
    }

    #[inline]
    pub fn zustand_still(&self) -> bool {
        self.ruht()
            || (self.h0.still()
                && self.h1.still()
                && self.detektor.still()
                && self.zeit.still()
                && self.m == 0.0
                && self.m_schritt == 0.0
                && self.betrag_db == 0.0
                && self.spitze2 == 0.0)
    }

    /// Leert Filter- und Detektorreste in der Stille (bewahrt `auto` und `unter_rest`).
    pub fn leise_leeren(&mut self) {
        self.h0.zuruecksetzen();
        self.h1.zuruecksetzen();
        self.detektor.zuruecksetzen();
        self.zeit = Zeitglied::default();
        self.m = 0.0;
        self.m_schritt = 0.0;
        self.spitze2 = 0.0;
        self.betrag_db = 0.0;
        self.pegel_db = -300.0;
    }

    /// O(1)-Fortschritt über `n` stille Samples (hält `unter_rest` und `auto` exakt synchron).
    #[inline]
    pub fn vorruecken_stille(&mut self, n: usize) {
        if self.lauf.is_none() || n == 0 {
            return;
        }
        if n <= self.unter_rest {
            self.unter_rest -= n;
        } else {
            let nach = n - self.unter_rest;
            let schritte = 1 + (nach - 1) / UNTERTAKT;
            let rest_nach = (nach - 1) % UNTERTAKT;
            self.unter_rest = UNTERTAKT - 1 - rest_nach;
            self.pegel_db = -300.0;
            if self.pegel_db > self.pegel_max_db {
                self.pegel_max_db = self.pegel_db;
            }
            if self.schwelle_auto {
                self.auto.vorruecken_stille(schritte, UNTERTAKT as f64 / self.abtastrate, -300.0);
            }
        }
    }

    /// Im Takt (alle [`TAKT`] Samples): Ein- und Ausschalten, Umbau, Glättung, Koeffizienten.
    pub fn takt(&mut self, e: &Entwerfer, skalierung: f64) {
        let soll = self.soll();
        let Some(a) = self.lauf else {
            if soll {
                self.aufsetzen(e, skalierung, false);
                self.blende.setzen(0.0);
                self.blende.ziel(1.0);
            }
            return;
        };
        if !soll || a != self.aufbau() {
            // ausblenden; danach ruhen oder mit dem neuen Aufbau von vorn
            self.blende.ziel(0.0);
            if self.blende.wert() == 0.0 && !self.blende.laeuft() {
                self.lauf = None;
                if soll {
                    // Umbau: neue Filter, die Regelung läuft weiter
                    self.aufsetzen(e, skalierung, true);
                    self.blende.ziel(1.0);
                } else {
                    self.betrag_db = 0.0;
                }
            }
            return;
        }
        self.blende.ziel(1.0);
        self.frequenz.weiter();
        self.q.weiter();
        self.gain.weiter();
        self.dynamik_db.weiter();
        self.entwerfen(e, a, skalierung, false);
        self.regelung_einstellen(a, false);
        self.detektor.ohne_winzig();
    }

    /// Den Eingang des Bands für dieses Stück merken (vor `Band::rechnen`).
    #[inline]
    pub fn merken(&mut self, l: &[f64], r: &[f64]) {
        if self.lauf.is_none() {
            return;
        }
        let n = l.len().min(r.len()).min(TAKT);
        self.vor_l[..n].copy_from_slice(&l[..n]);
        self.vor_r[..n].copy_from_slice(&r[..n]);
    }

    /// Ein Schritt der Regelung: aus der Spitze seit dem letzten Untertakt die neue Mischung.
    #[inline]
    fn regeln(&mut self) {
        let dynamik = self.dynamik_db.wert();
        let spitze2 = if self.spitze2.is_finite() { self.spitze2 } else { 0.0 };
        self.spitze2 = 0.0;
        self.pegel_db = if spitze2 > 1e-30 { 10.0 * spitze2.log10() } else { -300.0 };
        if self.pegel_db > self.pegel_max_db {
            self.pegel_max_db = self.pegel_db;
        }
        let schwelle = if self.schwelle_auto {
            self.auto.schritt(self.pegel_db, UNTERTAKT as f64 / self.abtastrate, self.anstieg);
            self.auto.schwelle_db(dynamik)
        } else {
            self.schwelle_db
        };
        let ziel = kennlinie2_betrag(self.pegel_db - schwelle, dynamik, self.knie_db);
        self.betrag_db = self.zeit.schritt(ziel, &self.koeff);
        // Mischung, mit der die Mitte des Bands den Gain g0 + Versatz hat
        let spanne = self.a1 - self.a0;
        let m_ziel = if self.betrag_db == 0.0 || spanne.abs() < 1e-12 {
            0.0
        } else {
            ((10f64.powf((self.g0 + self.betrag_db.copysign(dynamik) * self.skalierung) / 20.0) - self.a0) / spanne).clamp(0.0, 1.0)
        };
        self.m_schritt = (m_ziel - self.m) / UNTERTAKT as f64;
        self.unter_rest = UNTERTAKT;
    }

    /// Ein Stück (höchstens [`TAKT`] Samples) rechnen, nach `Band::rechnen`: Die Dynamik kommt
    /// auf `l`, `r` dazu. `eigen`: Eingang des EQ vor allen Bändern; `sidechain`: externe
    /// Quelle, wenn eine anliegt.
    #[inline]
    pub fn rechnen(&mut self, l: &mut [f64], r: &mut [f64], eigen: Option<(&[f64], &[f64])>, sidechain: Option<(&[f64], &[f64])>) {
        let Some(a) = self.lauf else { return };
        let n = l.len().min(r.len()).min(TAKT);
        let quelle = match (self.quelle, sidechain, eigen) {
            (DynQuelle::Sidechain, Some(sc), _) => Some(sc),
            (_, _, Some(e)) => Some(e),
            _ => None,
        };
        // --- Detektor und Regelung: Mischung je Sample ---
        let mut mm = [0.0; TAKT];
        let stereo = a.kanal == EqKanal::Stereo;
        for i in 0..n {
            if let Some((ql, qr)) = quelle {
                let p = match a.kanal {
                    EqKanal::Stereo => 0.5 * (self.detektor.schritt(0, ql[i]) + self.detektor.schritt(1, qr[i])),
                    EqKanal::Links => self.detektor.schritt(0, ql[i]),
                    EqKanal::Rechts => self.detektor.schritt(0, qr[i]),
                    EqKanal::Mitte => self.detektor.schritt(0, 0.5 * (ql[i] + qr[i])),
                    EqKanal::Seite => self.detektor.schritt(0, 0.5 * (ql[i] - qr[i])),
                };
                if p > self.spitze2 || !p.is_finite() {
                    self.spitze2 = p;
                }
            }
            if self.unter_rest == 0 {
                self.regeln();
            }
            self.unter_rest -= 1;
            self.m = (self.m + self.m_schritt).clamp(0.0, 1.0);
            mm[i] = self.m * self.blende.weiter();
        }
        if !self.detektor.haupt.ic1[0].is_finite() || (stereo && !self.detektor.haupt.ic1[1].is_finite()) {
            self.detektor.zuruecksetzen();
        }
        // --- beide Filter auf dem Eingang des Bands, ihre Differenz kommt dazu ---
        let (mut y0l, mut y0r, mut y1l, mut y1r) = ([0.0; TAKT], [0.0; TAKT], [0.0; TAKT], [0.0; TAKT]);
        match a.kanal {
            EqKanal::Stereo => {
                y0l[..n].copy_from_slice(&self.vor_l[..n]);
                y0r[..n].copy_from_slice(&self.vor_r[..n]);
                y1l[..n].copy_from_slice(&self.vor_l[..n]);
                y1r[..n].copy_from_slice(&self.vor_r[..n]);
                self.h0.prozess_stereo(&mut y0l[..n], &mut y0r[..n]);
                self.h1.prozess_stereo(&mut y1l[..n], &mut y1r[..n]);
                for i in 0..n {
                    l[i] += mm[i] * (y1l[i] - y0l[i]);
                    r[i] += mm[i] * (y1r[i] - y0r[i]);
                }
            }
            EqKanal::Links | EqKanal::Rechts => {
                let (vor, ziel) = if a.kanal == EqKanal::Links { (&self.vor_l, &mut *l) } else { (&self.vor_r, &mut *r) };
                y0l[..n].copy_from_slice(&vor[..n]);
                y1l[..n].copy_from_slice(&vor[..n]);
                self.h0.prozess_mono(&mut y0l[..n]);
                self.h1.prozess_mono(&mut y1l[..n]);
                for i in 0..n {
                    ziel[i] += mm[i] * (y1l[i] - y0l[i]);
                }
            }
            EqKanal::Mitte | EqKanal::Seite => {
                let vz = if a.kanal == EqKanal::Mitte { 1.0 } else { -1.0 };
                for i in 0..n {
                    y0l[i] = 0.5 * (self.vor_l[i] + vz * self.vor_r[i]);
                    y1l[i] = y0l[i];
                }
                self.h0.prozess_mono(&mut y0l[..n]);
                self.h1.prozess_mono(&mut y1l[..n]);
                for i in 0..n {
                    let d = mm[i] * (y1l[i] - y0l[i]);
                    l[i] += d;
                    r[i] += vz * d;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    /// Spitze, die der Detektor für einen Ton der Frequenz `f` mit der Spitze `a` meldet, in dB.
    fn pegel(d: &mut Detektor, f: f64, a: f64, fs: f64) -> (f64, f64) {
        let (mut kleinste, mut groesste) = (f64::INFINITY, 0.0f64);
        for i in 0..(fs as usize) {
            let p = d.schritt(0, a * (TAU * f * i as f64 / fs).sin());
            if i > fs as usize / 2 {
                kleinste = kleinste.min(p);
                groesste = groesste.max(p);
            }
        }
        (10.0 * (0.5 * (kleinste + groesste)).log10(), 10.0 * (groesste / kleinste).log10())
    }

    #[test]
    fn detektor_bandpass_hoert_wie_am_vorbild_gemessen() {
        let fs = 48_000.0;
        // Glocke 1 kHz, Q 1 am Vorbild: Dämpfung des Detektors (Referenz `d_q1_*`)
        for (f, soll) in [(50.0, -26.63), (100.0, -20.54), (200.0, -14.45), (500.0, -5.55), (800.0, -0.96), (1000.0, 0.0), (1500.0, -2.57), (2000.0, -5.54), (4000.0, -12.69), (12_000.0, -24.12)] {
            let mut d = Detektor::neu(fs);
            d.einstellen(DetektorArt::Bandpass, 1000.0, 1.0, 0.0, 0.0, fs);
            let (db, welligkeit) = pegel(&mut d, f, 0.1, fs);
            assert!((db + 20.0 - soll).abs() < 0.25, "{f} Hz: {:.2} statt {soll}", db + 20.0);
            assert!(welligkeit < 1e-6, "{f} Hz: Welligkeit {welligkeit} dB");
        }
        // Q 4 und Q 0,3 (Referenz `d_q4_*`, `d_q0p3_*`)
        for (q_v, f, soll) in [(4.0, 750.0, -8.62), (4.0, 1500.0, -11.42), (0.3, 200.0, -5.27), (0.3, 4000.0, -4.04)] {
            let mut d = Detektor::neu(fs);
            d.einstellen(DetektorArt::Bandpass, 1000.0, q_v, 0.0, 0.0, fs);
            let (db, _) = pegel(&mut d, f, 0.1, fs);
            assert!((db + 20.0 - soll).abs() < 0.3, "Q {q_v}, {f} Hz: {:.2} statt {soll}", db + 20.0);
        }
    }

    #[test]
    fn detektor_shelf_und_frei_ohne_welligkeit() {
        let fs = 48_000.0;
        // Tiefen-Shelf 1 kHz, Q 0,71 am Vorbild: Tiefpass (Referenz `d_tief_*`); Durchlass 0 dB
        for (art, f, soll) in [
            (DetektorArt::Tiefpass, 50.0, 0.0),
            (DetektorArt::Tiefpass, 1000.0, -2.43),
            (DetektorArt::Tiefpass, 2000.0, -12.1),
            (DetektorArt::Tiefpass, 4000.0, -24.5),
            (DetektorArt::Hochpass, 12_000.0, 0.0),
            (DetektorArt::Hochpass, 1000.0, -2.4),
            (DetektorArt::Hochpass, 500.0, -12.2),
            (DetektorArt::Hochpass, 200.0, -28.0),
        ] {
            let mut d = Detektor::neu(fs);
            d.einstellen(art, 1000.0, 0.71, 0.0, 0.0, fs);
            let (db, welligkeit) = pegel(&mut d, f, 0.1, fs);
            assert!((db + 20.0 - soll).abs() < 0.6, "{art:?} {f} Hz: {:.2} statt {soll}", db + 20.0);
            assert!(welligkeit < 0.01, "{art:?} {f} Hz: Welligkeit {welligkeit} dB");
        }
        // frei 400 … 2500 Hz (Referenz `f_400_2500_*`: Pegel, bei dem die halbe Dynamik
        // erreicht ist, gegen den bei Auslöser „Band“ in der Bandmitte)
        for (f, soll) in [(100.0, -23.93), (200.0, -11.67), (300.0, -5.06), (400.0, -1.79), (500.0, -0.55), (800.0, -0.07), (1000.0, 0.03), (1500.0, -0.08), (2400.0, -1.46), (3000.0, -3.74), (4000.0, -8.12), (6000.0, -15.85), (12_000.0, -31.49)] {
            let mut d = Detektor::neu(fs);
            d.einstellen(DetektorArt::Frei, 0.0, 0.0, 400.0, 2500.0, fs);
            let (db, welligkeit) = pegel(&mut d, f, 0.1, fs);
            assert!((db + 20.0 - soll).abs() < 0.3, "frei {f} Hz: {:.2} statt {soll}", db + 20.0);
            assert!(welligkeit < 0.01, "frei {f} Hz: Welligkeit {welligkeit} dB");
        }
        // frei 2000 … 8000 Hz: in der Mitte flach (Referenz `f_2000_8000_p12`); ganz offen
        // (10 Hz … 20 kHz) überall (Referenz `f_voll_*` bis 4 kHz)
        for (tief, hoch, f) in [(2000.0, 8000.0, 4000.0), (10.0, 20_000.0, 50.0), (10.0, 20_000.0, 1000.0), (10.0, 20_000.0, 4000.0)] {
            let mut d = Detektor::neu(fs);
            d.einstellen(DetektorArt::Frei, 0.0, 0.0, tief, hoch, fs);
            let (db, _) = pegel(&mut d, f, 0.1, fs);
            assert!((db + 20.0).abs() < 0.15, "frei {tief} … {hoch}, {f} Hz: {:.2}", db + 20.0);
        }
        // liegen die Grenzen eng beieinander, gibt es nichts auszugleichen
        assert_eq!(Detektor::frei_ausgleich(900.0, 1100.0, fs).2, 0.0);
        assert_eq!(Detektor::frei_ausgleich(1100.0, 900.0, fs).2, 0.0);
        // gemischtes Material: zwei gleich laute Töne (Spitze 0,1) bei 100 Hz und 5 kHz. Der
        // Tiefpass bei 1 kHz lässt nur den tiefen durch, der Hochpass nur den hohen, der offene
        // freie Auslöser beide, der Bandpass bei 1 kHz von beiden wenig: Der Pegel ist im Mittel
        // die Summe der Spitzenquadrate hinter dem Filter. (Vorher: Tiefpass und Hochpass −6,4 dB,
        // frei −2 dB, Bandpass +6,8 dB daneben.)
        for (art, tief, hoch, soll) in [
            (DetektorArt::Tiefpass, 0.0, 0.0, -20.0),
            (DetektorArt::Hochpass, 0.0, 0.0, -20.0),
            (DetektorArt::Frei, 10.0, 20_000.0, -16.99),
            (DetektorArt::Frei, 30.0, 400.0, -20.0),
            // Bandpass mit Güte 1,073 · 0,71: Spitzen 0,0131 und 0,0255 → −30,86 dBFS
            (DetektorArt::Bandpass, 0.0, 0.0, -30.86),
        ] {
            let mut d = Detektor::neu(fs);
            d.einstellen(art, 1000.0, 0.71, tief, hoch, fs);
            let (mut summe, mut n) = (0.0, 0);
            for i in 0..96_000usize {
                let t = i as f64 / fs;
                let p = d.schritt(0, 0.1 * (TAU * 100.0 * t).sin() + 0.1 * (TAU * 5000.0 * t).sin());
                if i >= 48_000 {
                    summe += p;
                    n += 1;
                }
            }
            let db = 10.0 * (summe / n as f64).log10();
            assert!((db - soll).abs() < 0.5, "{art:?} {tief} … {hoch}: gemischt {db:.2} statt {soll} dBFS");
        }
        // vertauschte Grenzen schaden nicht, Stille bleibt Stille
        let mut d = Detektor::neu(fs);
        d.einstellen(DetektorArt::Frei, 0.0, 0.0, 2500.0, 400.0, fs);
        assert!((pegel(&mut d, 1000.0, 0.1, fs).0 + 20.0).abs() < 0.1);
        let mut d = Detektor::neu(fs);
        d.einstellen(DetektorArt::Tiefpass, 1000.0, 0.5, 0.0, 0.0, fs);
        assert_eq!(d.schritt(0, 0.0), 0.0);
        assert_eq!(Detektor::art_fuer(EqTyp::Glocke, DynAusloeser::Frei), DetektorArt::Frei);
        assert_eq!(Detektor::art_fuer(EqTyp::HoehenRegal, DynAusloeser::Band), DetektorArt::Hochpass);
    }
}
