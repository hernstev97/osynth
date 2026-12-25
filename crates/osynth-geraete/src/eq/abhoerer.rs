//! Abhören am Kanal-EQ (OSY-59, Paket Q2): „Band abhören“ und „Auslöser abhören“.
//!
//! Die Oberfläche setzt [`crate::Geteilt::abhoeren`], solange die Maus hält; die Instanz reicht
//! den Wert über [`crate::Geraet::abhoeren`] hierher. Im Projekt steht nichts davon.
//!
//! # Was man hört
//! **Band abhören** (wie das Solo des Vorbilds; Handbuch: „you will hear the part of the
//! frequency spectrum that is being affected by that band“, bei Low Cut und High Cut „the
//! frequencies that are being cut away instead of the frequencies that pass“). Die anderen
//! Bänder und der Ausgang (Pegel, Balance, Polarität, Auto Gain, Charakter) wirken dabei nicht:
//!
//! | Form | zu hören (vom Eingang des EQ) |
//! |---|---|
//! | Glocke, Kerbe, Bandpass | Bandpass um die Bandfrequenz, so breit wie das Band (zwei Stufen, 12 dB/Okt je Seite) |
//! | Tiefen-Shelf, Hochpass (Low Cut) | alles unter der Bandfrequenz (Tiefpass 24 dB/Okt) |
//! | Höhen-Shelf, Tiefpass (High Cut) | alles über der Bandfrequenz (Hochpass 24 dB/Okt) |
//! | Kippe, Kipp-Shelf, Flache Kippe, Allpass | das ganze Signal (das Band wirkt überall) |
//!
//! (A) Das Handbuch nennt nur die Regel und die Ausnahme der Cuts; Breite und Flanke des
//! Abhörfilters sind eigener Entwurf ([`SOLO_Q_GRENZEN`], [`BUTTERWORTH4`]).
//!
//! **Auslöser abhören:** genau das Signal, auf das die Dynamik des Bands hört: die Quelle
//! (eigener Eingang oder Sidechain; ohne anliegende Sidechain der eigene Eingang, wie beim
//! Detektor) durch das Detektorfilter des Dynamik-Modus. Modus „Band“ und „Spektral“: das
//! Filter aus [`super::bandregler::Detektor`] (Bandpass, Tief- oder Hochpass zweiter Ordnung
//! mit der gemessenen Güte, oder bei „Frei“ Hoch- und Tiefpass an den Grenzen). Modus
//! „Klassisch“: der zweistufige Bandpass bzw. das Filter vierter Ordnung des alten Entwurfs.
//! Ein Band, dessen Form keine Dynamik kennt, klingt hier wie bei „Band abhören“.
//!
//! **Kanalweg:** Ein Band auf Mitte, Seite, Links oder Rechts lässt nur diesen Weg hören: Mitte
//! auf beiden Kanälen gleich, Seite gegenphasig, Links nur links, Rechts nur rechts.
//!
//! # Wie es rechnet
//! Der EQ rechnet unverändert weiter (Dynamik, Kerne, Glätter bleiben auf Stand). Daneben läuft
//! der Eingang durch einen Verzug in der Länge der gemeldeten Latenz und dann durch das
//! Abhörfilter; am Ende des EQ blendet [`Abhoerer::rechnen`] in [`BLENDE_S`] auf dieses Signal
//! um und zurück. Die Latenz ändert sich nie, und das Abgehörte liegt zeitlich genau dort, wo
//! der EQ sein Signal abliefert, in jedem Phasenmodus. Der Verzug wird immer gefüllt, sobald es
//! eine Latenz gibt: So steht beim Einschalten sofort Signal an, nicht erst nach der Latenz.
//!
//! Frequenz und Güte des abgehörten Bands gleiten ([`GLEITZEIT_S`]), die Koeffizienten des
//! Filters von Sample zu Sample. Wechselt, was abgehört wird (anderes Band, andere Art, Form,
//! Kanalweg, Quelle), blendet der Abhörer aus, baut um und blendet wieder ein.
//!
//! Kein Speicher im Audio-Weg: Der Verzug entsteht in [`Abhoerer::einrasten`].
use super::bandregler::{Detektor, DetektorArt};
use super::dynamik::{DETEKTOR_Q_MAX, DETEKTOR_Q_MIN, FREI_Q, detektor_guete, guete_vorbild};
use super::{Abhoeren, BLENDE_S, GLEITZEIT_S, TAKT};
use crate::bausteine::glaettung::{LogRampe, Rampe};
use osynth_modell::{DynAusloeser, DynModus, DynQuelle, EQ_BAENDER, EQ_STAND, EqKanal, EqTyp, eq_param};

/// Güte des Abhör-Bandpasses in der Zählung des Vorbilds: Grenzen (A)
pub const SOLO_Q_GRENZEN: (f64, f64) = (0.3, 40.0);
/// Güten der beiden Stufen eines Butterworth-Filters vierter Ordnung
pub const BUTTERWORTH4: [f64; 2] = [0.541_196_100_146_197, 1.306_562_964_876_376_5];
/// Güte je Stufe eines zweistufigen Bandpasses, bezogen auf die Güte des Ganzen: √(√2 − 1)
const STUFEN_Q: f64 = 0.643_594_252_905_582_6;

/// Welchen Ausgang eine Filterstufe liefert.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Abgriff {
    /// Bandpass, 0 dB in der Mitte
    Bandpass,
    Tiefpass,
    Hochpass,
}

/// Eine Stufe des Abhörfilters: Art, Frequenz in Hz und Güte.
pub type StufenPlan = (Abgriff, f64, f64);

/// Was zu einem Band abzuhören ist: bis zu zwei Filterstufen hintereinander, der Kanalweg und
/// die Quelle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub anzahl: usize,
    pub stufen: [StufenPlan; 2],
    pub kanal: EqKanal,
    /// Quelle ist die externe Sidechain (wenn eine anliegt)
    pub sidechain: bool,
}

/// Einstellungen eines Bands, soweit das Abhören sie braucht.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bild {
    pub benutzt: bool,
    pub typ: EqTyp,
    /// Rechenstand des Bands (bestimmt, wie die Güte des Shelfs zählt)
    pub stand: u8,
    pub frequenz: f64,
    pub q: f64,
    pub kanal: EqKanal,
    pub modus: DynModus,
    pub ausloeser: DynAusloeser,
    pub tief: f64,
    pub hoch: f64,
    pub quelle: DynQuelle,
}

impl Default for Bild {
    fn default() -> Bild {
        Bild {
            benutzt: false,
            typ: EqTyp::Glocke,
            stand: EQ_STAND,
            frequenz: 1000.0,
            q: 1.0,
            kanal: EqKanal::Stereo,
            modus: DynModus::Klassisch,
            ausloeser: DynAusloeser::Band,
            tief: eq_param::AUSLOESER_MIN,
            hoch: eq_param::AUSLOESER_MAX,
            quelle: DynQuelle::Eigen,
        }
    }
}

const LEER: StufenPlan = (Abgriff::Bandpass, 1000.0, 1.0);

/// Filter für „Band abhören“ (siehe Modulkopf).
pub fn band_stufen(b: &Bild) -> (usize, [StufenPlan; 2]) {
    let f = b.frequenz;
    match b.typ {
        EqTyp::Glocke | EqTyp::Kerbe | EqTyp::Bandpass => {
            let q = guete_vorbild(b.typ, b.stand, b.q).clamp(SOLO_Q_GRENZEN.0, SOLO_Q_GRENZEN.1) * STUFEN_Q;
            (2, [(Abgriff::Bandpass, f, q); 2])
        }
        EqTyp::TiefenRegal | EqTyp::Hochpass => (2, [(Abgriff::Tiefpass, f, BUTTERWORTH4[0]), (Abgriff::Tiefpass, f, BUTTERWORTH4[1])]),
        EqTyp::HoehenRegal | EqTyp::Tiefpass => (2, [(Abgriff::Hochpass, f, BUTTERWORTH4[0]), (Abgriff::Hochpass, f, BUTTERWORTH4[1])]),
        EqTyp::Kippe | EqTyp::KippRegal | EqTyp::FlachKippe | EqTyp::Allpass => (0, [LEER; 2]),
    }
}

/// Filter für „Auslöser abhören“ (siehe Modulkopf).
pub fn ausloeser_stufen(b: &Bild) -> (usize, [StufenPlan; 2]) {
    if !b.typ.kann_dynamik() {
        return band_stufen(b);
    }
    let f = b.frequenz;
    if b.modus == DynModus::Klassisch {
        return match b.typ {
            EqTyp::TiefenRegal => (2, [(Abgriff::Tiefpass, f, BUTTERWORTH4[0]), (Abgriff::Tiefpass, f, BUTTERWORTH4[1])]),
            EqTyp::HoehenRegal => (2, [(Abgriff::Hochpass, f, BUTTERWORTH4[0]), (Abgriff::Hochpass, f, BUTTERWORTH4[1])]),
            _ => (2, [(Abgriff::Bandpass, f, b.q.clamp(DETEKTOR_Q_MIN, DETEKTOR_Q_MAX) * STUFEN_Q); 2]),
        };
    }
    let art = Detektor::art_fuer(b.typ, b.ausloeser);
    let q = detektor_guete(guete_vorbild(b.typ, b.stand, b.q));
    match art {
        DetektorArt::Bandpass => (1, [(Abgriff::Bandpass, f, q), LEER]),
        DetektorArt::Tiefpass => (1, [(Abgriff::Tiefpass, f, q), LEER]),
        DetektorArt::Hochpass => (1, [(Abgriff::Hochpass, f, q), LEER]),
        DetektorArt::Frei => (2, [(Abgriff::Hochpass, b.tief.min(b.hoch), FREI_Q), (Abgriff::Tiefpass, b.hoch.max(b.tief), FREI_Q)]),
    }
}

/// Der ganze Plan zu einem Band; `None`, wenn es das Band nicht gibt.
pub fn plan(b: &Bild, art: Abhoeren) -> Option<Plan> {
    if !b.benutzt {
        return None;
    }
    let (anzahl, stufen) = match art {
        Abhoeren::Band => band_stufen(b),
        Abhoeren::Ausloeser => ausloeser_stufen(b),
    };
    Some(Plan { anzahl, stufen, kanal: b.kanal, sidechain: art == Abhoeren::Ausloeser && b.quelle == DynQuelle::Sidechain })
}

/// Betrag des Abhörfilters bei der Frequenz `f` (analoges Vorbild; für Oberfläche und Tests).
pub fn plan_betrag(p: &Plan, f: f64) -> f64 {
    p.stufen[..p.anzahl].iter().fold(1.0, |h, &(abgriff, f0, q)| {
        let w = f / f0.max(1e-9);
        let nenner = ((1.0 - w * w).powi(2) + (w / q).powi(2)).sqrt().max(1e-300);
        h * match abgriff {
            Abgriff::Bandpass => (w / q) / nenner,
            Abgriff::Tiefpass => 1.0 / nenner,
            Abgriff::Hochpass => w * w / nenner,
        }
    })
}

/// Eine Stufe: Zustandsvariablenfilter zweiter Ordnung (TPT), zwei Kanäle, Koeffizienten
/// gleiten je Sample.
#[derive(Clone, Copy, Debug)]
struct Stufe {
    abgriff: Abgriff,
    frequenz: LogRampe,
    q: LogRampe,
    g: f64,
    k: f64,
    g_ziel: f64,
    k_ziel: f64,
    g_schritt: f64,
    k_schritt: f64,
    rest: u32,
    a1: f64,
    a2: f64,
    a3: f64,
    ic1: [f64; 2],
    ic2: [f64; 2],
}

impl Stufe {
    fn neu(abtastrate: f64) -> Stufe {
        let takt_rate = abtastrate / TAKT as f64;
        let mut s = Stufe {
            abgriff: Abgriff::Bandpass,
            frequenz: LogRampe::neu(1000.0, GLEITZEIT_S, takt_rate),
            q: LogRampe::neu(1.0, GLEITZEIT_S, takt_rate),
            g: 0.0,
            k: 1.0,
            g_ziel: 0.0,
            k_ziel: 1.0,
            g_schritt: 0.0,
            k_schritt: 0.0,
            rest: 0,
            a1: 1.0,
            a2: 0.0,
            a3: 0.0,
            ic1: [0.0; 2],
            ic2: [0.0; 2],
        };
        s.setzen((Abgriff::Bandpass, 1000.0, 1.0), abtastrate);
        s
    }

    fn g_k(f: f64, q: f64, abtastrate: f64) -> (f64, f64) {
        ((std::f64::consts::PI * f.clamp(1.0, 0.45 * abtastrate) / abtastrate).tan(), 1.0 / q.max(1e-3))
    }

    fn koeffizienten(&mut self) {
        self.a1 = 1.0 / (1.0 + self.g * (self.g + self.k));
        self.a2 = self.g * self.a1;
        self.a3 = self.g * self.a2;
    }

    /// Sofort auf den Plan, Zustand leer.
    fn setzen(&mut self, (abgriff, f, q): StufenPlan, abtastrate: f64) {
        self.abgriff = abgriff;
        self.frequenz.ziel(f);
        self.frequenz.einrasten();
        self.q.ziel(q);
        self.q.einrasten();
        (self.g, self.k) = Stufe::g_k(self.frequenz.wert(), self.q.wert(), abtastrate);
        (self.g_ziel, self.k_ziel) = (self.g, self.k);
        self.rest = 0;
        self.koeffizienten();
        self.ic1 = [0.0; 2];
        self.ic2 = [0.0; 2];
    }

    /// Im Takt: Frequenz und Güte einen Schritt zum Plan, die Koeffizienten gleiten dorthin.
    fn gleiten(&mut self, (_, f, q): StufenPlan, abtastrate: f64) {
        self.frequenz.ziel(f);
        self.q.ziel(q);
        let (g, k) = Stufe::g_k(self.frequenz.weiter(), self.q.weiter(), abtastrate);
        if (g, k) != (self.g_ziel, self.k_ziel) || self.rest > 0 {
            (self.g_ziel, self.k_ziel) = (g, k);
            self.g_schritt = (g - self.g) / TAKT as f64;
            self.k_schritt = (k - self.k) / TAKT as f64;
            self.rest = TAKT as u32;
        }
    }

    /// `n` Samples an Ort und Stelle; `zwei`: beide Kanäle, sonst nur der erste.
    #[inline]
    fn rechnen(&mut self, x: &mut [[f64; TAKT]; 2], n: usize, zwei: bool) {
        let kanaele = if zwei { 2 } else { 1 };
        for i in 0..n {
            if self.rest > 0 {
                self.rest -= 1;
                if self.rest == 0 {
                    (self.g, self.k) = (self.g_ziel, self.k_ziel);
                } else {
                    self.g += self.g_schritt;
                    self.k += self.k_schritt;
                }
                self.koeffizienten();
            }
            for (c, kanal) in x.iter_mut().enumerate().take(kanaele) {
                let v0 = kanal[i];
                let v3 = v0 - self.ic2[c];
                let v1 = self.a1 * self.ic1[c] + self.a2 * v3;
                let v2 = self.ic2[c] + self.a2 * self.ic1[c] + self.a3 * v3;
                self.ic1[c] = 2.0 * v1 - self.ic1[c];
                self.ic2[c] = 2.0 * v2 - self.ic2[c];
                kanal[i] = match self.abgriff {
                    Abgriff::Bandpass => self.k * v1,
                    Abgriff::Tiefpass => v2,
                    Abgriff::Hochpass => v0 - self.k * v1 - v2,
                };
            }
        }
        if !(self.ic1[0].is_finite() && self.ic2[0].is_finite() && self.ic1[1].is_finite() && self.ic2[1].is_finite()) {
            self.ic1 = [0.0; 2];
            self.ic2 = [0.0; 2];
        }
    }
}

/// Was gerade läuft: Daran erkennt der Abhörer, dass er umbauen muss.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Form {
    platz: u8,
    art: Abhoeren,
    anzahl: usize,
    abgriffe: [Abgriff; 2],
    kanal: EqKanal,
    sidechain: bool,
}

impl Form {
    fn von(platz: u8, art: Abhoeren, p: &Plan) -> Form {
        Form { platz, art, anzahl: p.anzahl, abgriffe: [p.stufen[0].0, p.stufen[1].0], kanal: p.kanal, sidechain: p.sidechain }
    }
}

/// Das Abhören des Kanal-EQ. Siehe den Modulkopf.
pub struct Abhoerer {
    abtastrate: f64,
    bild: [Bild; EQ_BAENDER],
    wunsch: Option<(u8, Abhoeren)>,
    lauf: Option<Form>,
    /// Anteil des Abgehörten am Ausgang, 0 … 1, je Sample
    blende: Rampe,
    stufen: [Stufe; 2],
    /// Verzug des Eingangs und der Sidechain in der Länge der gemeldeten Latenz (leer = keine)
    eigen: [Box<[f64]>; 2],
    fremd: [Box<[f64]>; 2],
    pos: usize,
    /// so viele Samples der Sidechain stehen lückenlos im Verzug (höchstens seine Länge)
    fremd_gueltig: usize,
    /// die Quelle des laufenden Stücks, schon verzögert
    x: [[f64; TAKT]; 2],
    n: usize,
}

impl Abhoerer {
    pub fn neu(abtastrate: f64) -> Abhoerer {
        let leer = || Vec::new().into_boxed_slice();
        Abhoerer {
            abtastrate,
            bild: [Bild::default(); EQ_BAENDER],
            wunsch: None,
            lauf: None,
            blende: Rampe::neu(0.0, BLENDE_S, abtastrate),
            stufen: [Stufe::neu(abtastrate); 2],
            eigen: [leer(), leer()],
            fremd: [leer(), leer()],
            pos: 0,
            fremd_gueltig: 0,
            x: [[0.0; TAKT]; 2],
            n: 0,
        }
    }

    /// Parameter des ersten Blocks eines Bands (`eq_param`, k 0 … 15).
    pub fn parameter(&mut self, platz: usize, k: u32, wert: f64) {
        use eq_param::*;
        let Some(b) = self.bild.get_mut(platz) else { return };
        let stufe = wert.round().max(0.0) as usize;
        match k {
            BENUTZT => b.benutzt = wert >= 0.5,
            TYP => b.typ = EqTyp::aus_index(stufe.min(EqTyp::NAMEN_ALT.len() - 1)),
            FREQUENZ => b.frequenz = wert,
            Q => b.q = wert,
            KANAL => b.kanal = EqKanal::ALLE[stufe.min(EqKanal::ALLE.len() - 1)],
            DYN_QUELLE => b.quelle = if wert >= 0.5 { DynQuelle::Sidechain } else { DynQuelle::Eigen },
            _ => {}
        }
    }

    /// Parameter des zweiten Blocks eines Bands.
    pub fn parameter_ext(&mut self, platz: usize, k: u32, wert: f64) {
        use eq_param::*;
        let Some(b) = self.bild.get_mut(platz) else { return };
        let stufe = wert.round().max(0.0) as usize;
        match k {
            FORM => b.typ = EqTyp::aus_index(stufe),
            STAND => b.stand = stufe as u8,
            DYN_MODUS => b.modus = DynModus::ALLE[stufe.min(DynModus::ALLE.len() - 1)],
            DYN_AUSLOESER => b.ausloeser = if wert >= 0.5 { DynAusloeser::Frei } else { DynAusloeser::Band },
            AUSLOESER_TIEF => b.tief = wert,
            AUSLOESER_HOCH => b.hoch = wert,
            _ => {}
        }
    }

    /// Wunsch der Oberfläche: `None` = nichts abhören.
    pub fn wunsch(&mut self, wunsch: Option<(u8, Abhoeren)>) {
        self.wunsch = wunsch;
    }

    /// Plan zum Wunsch, wenn es das Band gibt.
    fn wunsch_plan(&self) -> Option<(Form, Plan)> {
        let (platz, art) = self.wunsch?;
        let p = plan(self.bild.get(platz as usize)?, art)?;
        Some((Form::von(platz, art, &p), p))
    }

    /// Gibt es gerade nichts zu tun (kein Abhören, kein Verzug zu füllen)?
    #[inline]
    pub fn ruht(&self) -> bool {
        self.lauf.is_none() && self.eigen[0].is_empty() && (self.wunsch.is_none() || self.wunsch_plan().is_none())
    }

    /// Kein Abhören aktiv oder angefordert (Verzug darf bei Latenz existieren, bleibt in Stille leer).
    #[inline]
    pub fn stille_bereit(&self) -> bool {
        self.lauf.is_none() && (self.wunsch.is_none() || self.wunsch_plan().is_none())
    }

    /// Wird gerade abgehört (auch während der Blenden)?
    pub fn aktiv(&self) -> bool {
        self.lauf.is_some()
    }

    /// Braucht das Abhören in diesem Block die externe Sidechain?
    pub fn braucht_quelle(&self) -> Option<DynQuelle> {
        let fremd = self.lauf.is_some_and(|f| f.sidechain) || self.wunsch_plan().is_some_and(|(f, _)| f.sidechain);
        fremd.then_some(DynQuelle::Sidechain)
    }

    fn aufsetzen(&mut self, form: Form, p: &Plan) {
        self.lauf = Some(form);
        for (s, plan) in self.stufen.iter_mut().zip(p.stufen) {
            s.setzen(plan, self.abtastrate);
        }
    }

    /// Außerhalb des Audio-Threads: Verzug in der Länge `latenz` anlegen (nur wenn sie sich
    /// geändert hat) und sofort auf den Wunsch stellen.
    pub fn einrasten(&mut self, latenz: usize) {
        if self.eigen[0].len() != latenz {
            let puffer = || vec![0.0f64; latenz].into_boxed_slice();
            self.eigen = [puffer(), puffer()];
            self.fremd = [puffer(), puffer()];
            self.pos = 0;
            self.fremd_gueltig = 0;
        }
        match self.wunsch_plan() {
            Some((form, p)) => {
                self.aufsetzen(form, &p);
                self.blende.setzen(1.0);
            }
            None => {
                self.lauf = None;
                self.blende.setzen(0.0);
            }
        }
    }

    /// Filter und Verzug leeren, Einstellungen bleiben.
    pub fn zuruecksetzen(&mut self) {
        for s in &mut self.stufen {
            s.ic1 = [0.0; 2];
            s.ic2 = [0.0; 2];
        }
        for p in self.eigen.iter_mut().chain(&mut self.fremd) {
            p.fill(0.0);
        }
        self.fremd_gueltig = 0;
    }

    /// Leert Filter und Verzugspuffer bei Stille, bewahrt aber `pos` und `fremd_gueltig`.
    pub fn leise_leeren(&mut self) {
        for s in &mut self.stufen {
            s.ic1 = [0.0; 2];
            s.ic2 = [0.0; 2];
        }
        for p in self.eigen.iter_mut().chain(&mut self.fremd) {
            p.fill(0.0);
        }
    }

    /// O(1)-Fortschritt über `n` stille Samples bei leeren Verzugspuffern.
    #[inline]
    pub fn vorruecken_stille(&mut self, n: usize, mit_sidechain: bool) {
        let len = self.eigen[0].len();
        if len > 0 && n > 0 {
            self.pos = (self.pos + n) % len;
            self.fremd_gueltig = if mit_sidechain { (self.fremd_gueltig + n).min(len) } else { 0 };
        }
    }

    /// Im Takt (alle [`TAKT`] Samples): ein- und ausblenden, umbauen, Filter nachführen.
    pub fn takt(&mut self) {
        let wunsch = self.wunsch_plan();
        let Some(form) = self.lauf else {
            if let Some((f, p)) = wunsch {
                self.aufsetzen(f, &p);
                self.blende.setzen(0.0);
                self.blende.ziel(1.0);
            }
            return;
        };
        match wunsch {
            Some((f, p)) if f == form => {
                self.blende.ziel(1.0);
                for (s, plan) in self.stufen.iter_mut().zip(p.stufen) {
                    s.gleiten(plan, self.abtastrate);
                }
            }
            _ => {
                // ausblenden; danach ruhen oder mit dem neuen Plan von vorn
                self.blende.ziel(0.0);
                if self.blende.wert() == 0.0 && !self.blende.laeuft() {
                    self.lauf = None;
                    if let Some((f, p)) = wunsch {
                        self.aufsetzen(f, &p);
                        self.blende.ziel(1.0);
                    }
                }
            }
        }
    }

    /// Vor den Bändern: den Eingang dieses Stücks (höchstens [`TAKT`] Samples) und, wenn sie
    /// anliegt, die Sidechain in den Verzug legen und die Quelle für [`Abhoerer::rechnen`]
    /// bereitstellen.
    #[inline]
    pub fn merken(&mut self, l: &[f64], r: &[f64], sidechain: Option<(&[f64], &[f64])>) {
        let n = l.len().min(r.len()).min(TAKT);
        self.n = n;
        let len = self.eigen[0].len();
        let fremd = self.lauf.is_some_and(|f| f.sidechain) && sidechain.is_some();
        if len == 0 {
            if self.lauf.is_some() {
                let (ql, qr) = match (fremd, sidechain) {
                    (true, Some(sc)) => sc,
                    _ => (l, r),
                };
                self.x[0][..n].copy_from_slice(&ql[..n]);
                self.x[1][..n].copy_from_slice(&qr[..n]);
            }
            return;
        }
        // Verzug: erst das älteste Sample lesen, dann an seine Stelle das neue schreiben
        let aktiv = self.lauf.is_some();
        let fremd_voll = self.fremd_gueltig >= len;
        let mut p = self.pos;
        for i in 0..n {
            if aktiv {
                self.x[0][i] = if !fremd {
                    self.eigen[0][p]
                } else if fremd_voll {
                    self.fremd[0][p]
                } else {
                    0.0
                };
                self.x[1][i] = if !fremd {
                    self.eigen[1][p]
                } else if fremd_voll {
                    self.fremd[1][p]
                } else {
                    0.0
                };
            }
            self.eigen[0][p] = l[i];
            self.eigen[1][p] = r[i];
            if let Some((sl, sr)) = sidechain {
                self.fremd[0][p] = sl[i];
                self.fremd[1][p] = sr[i];
            }
            p += 1;
            if p == len {
                p = 0;
            }
        }
        self.pos = p;
        self.fremd_gueltig = if sidechain.is_some() { (self.fremd_gueltig + n).min(len) } else { 0 };
    }

    /// Am Ende des EQ (hinter dem Ausgang): auf das Abgehörte umblenden.
    #[inline]
    pub fn rechnen(&mut self, l: &mut [f64], r: &mut [f64]) {
        let Some(form) = self.lauf else { return };
        let n = l.len().min(r.len()).min(self.n);
        let stereo = form.kanal == EqKanal::Stereo;
        match form.kanal {
            EqKanal::Stereo | EqKanal::Links => {}
            EqKanal::Rechts => self.x[0] = self.x[1],
            EqKanal::Mitte | EqKanal::Seite => {
                let vz = if form.kanal == EqKanal::Mitte { 1.0 } else { -1.0 };
                for i in 0..n {
                    self.x[0][i] = 0.5 * (self.x[0][i] + vz * self.x[1][i]);
                }
            }
        }
        for s in self.stufen.iter_mut().take(form.anzahl) {
            s.rechnen(&mut self.x, n, stereo);
        }
        for i in 0..n {
            let a = self.blende.weiter();
            let x = self.x[0][i];
            let (sl, sr) = match form.kanal {
                EqKanal::Stereo => (x, self.x[1][i]),
                EqKanal::Links => (x, 0.0),
                EqKanal::Rechts => (0.0, x),
                EqKanal::Mitte => (x, x),
                EqKanal::Seite => (x, -x),
            };
            if a == 1.0 {
                l[i] = sl;
                r[i] = sr;
            } else {
                l[i] += a * (sl - l[i]);
                r[i] += a * (sr - r[i]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bild(typ: EqTyp) -> Bild {
        Bild { benutzt: true, typ, ..Bild::default() }
    }

    #[test]
    fn plaene_je_form() {
        // Glocke: Bandpass um die Bandfrequenz, −3 dB bei der Güte des Bands (Zählung des Vorbilds)
        let p = plan(&bild(EqTyp::Glocke), Abhoeren::Band).unwrap();
        assert!((plan_betrag(&p, 1000.0) - 1.0).abs() < 1e-12);
        let q = guete_vorbild(EqTyp::Glocke, EQ_STAND, 1.0);
        let oben = 1000.0 * (1.0 / (2.0 * q) + (1.0 + 1.0 / (4.0 * q * q)).sqrt());
        assert!((20.0 * plan_betrag(&p, oben).log10() + 3.01).abs() < 0.01);
        assert!(20.0 * plan_betrag(&p, 100.0).log10() < -30.0);
        // Cuts: zu hören ist, was sie wegschneiden
        let p = plan(&bild(EqTyp::Hochpass), Abhoeren::Band).unwrap();
        assert!(plan_betrag(&p, 100.0) > 0.99 && plan_betrag(&p, 8000.0) < 0.001);
        let p = plan(&bild(EqTyp::Tiefpass), Abhoeren::Band).unwrap();
        assert!(plan_betrag(&p, 8000.0) > 0.99 && plan_betrag(&p, 100.0) < 0.001);
        // Butterworth: −3 dB an der Bandfrequenz
        assert!((20.0 * plan_betrag(&p, 1000.0).log10() + 3.01).abs() < 0.01);
        for typ in [EqTyp::Kippe, EqTyp::KippRegal, EqTyp::FlachKippe, EqTyp::Allpass] {
            assert_eq!(plan(&bild(typ), Abhoeren::Band).unwrap().anzahl, 0);
        }
        assert!(plan(&Bild::default(), Abhoeren::Band).is_none());
    }

    #[test]
    fn ausloeser_folgt_dem_dynamik_modus() {
        let mut b = bild(EqTyp::Glocke);
        b.quelle = DynQuelle::Sidechain;
        assert_eq!(plan(&b, Abhoeren::Ausloeser).unwrap().anzahl, 2);
        assert!(plan(&b, Abhoeren::Ausloeser).unwrap().sidechain);
        assert!(!plan(&b, Abhoeren::Band).unwrap().sidechain);
        b.modus = DynModus::Band;
        let p = plan(&b, Abhoeren::Ausloeser).unwrap();
        assert_eq!((p.anzahl, p.stufen[0].0), (1, Abgriff::Bandpass));
        assert_eq!(p.stufen[0].2, detektor_guete(std::f64::consts::SQRT_2));
        b.ausloeser = DynAusloeser::Frei;
        (b.tief, b.hoch) = (2500.0, 400.0);
        let p = plan(&b, Abhoeren::Ausloeser).unwrap();
        assert_eq!(p.stufen, [(Abgriff::Hochpass, 400.0, FREI_Q), (Abgriff::Tiefpass, 2500.0, FREI_Q)]);
        // Form ohne Dynamik: wie „Band abhören“
        let k = bild(EqTyp::Kerbe);
        assert_eq!(plan(&k, Abhoeren::Ausloeser).unwrap().stufen, plan(&k, Abhoeren::Band).unwrap().stufen);
    }
}
