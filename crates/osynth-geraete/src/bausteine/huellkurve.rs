//! Pegel-Detektoren und Ballistik für Dynamikgeräte (Kompressor, später Limiter, Multiband).
//!
//! Grundlage: Giannoulis, Massberg, Reiss, „Digital Dynamic Range Compressor Design“, JAES 2012
//! (im Folgenden GMR12, Gleichungsnummern von dort) und das Folgepapier von 2013 (GMR13); siehe
//! `docs/geraete-recherche/kompressor-design.md`, Abschnitte 1 und 2.
//!
//! ## Zeitkonstanten
//!
//! Alle Zeiten sind **Zeitkonstanten `tau`**: die Zeit, nach der ein einpoliges Glied
//! `1 − 1/e` (63 %) eines Sprungs zurückgelegt hat (GMR12 Gl. 5 bis 7). Der Koeffizient dazu ist
//! [`koeff`]: `alpha = exp(−1 / (tau · fs))`. Die Anstiegszeit von 10 % auf 90 % ist
//! `tau · ln 9 = 2,197 · tau` ([`LN9`]). `tau = 0` heißt: sofort (`alpha = 0`).
//!
//! Die Glieder sind sprunginvariant diskretisiert, ihr Zustand ist die „Kondensatorspannung“.
//! Darum dürfen die Koeffizienten in jedem Sample wechseln, ohne dass es knackt (GMR12).
//!
//! ## Wo die Ballistik sitzt
//!
//! Die Ballistik-Glieder hier glätten eine beliebige Größe. Für einen sauberen Kompressor ist
//! das die **Pegelminderung in dB hinter dem Gain-Computer** (Log-Domäne, GMR12 Gl. 23): Sie
//! geht von selbst auf 0 zurück, das Release ist glatt und hängt nicht von der Tiefe der
//! Kompression ab.
//!
//! ## Echtzeit
//! Keine Speicherreservierung. Denormale Zustände fängt der Aufrufer mit
//! [`super::denormal::Schutz`] ab; zusätzlich rasten die Glieder unter [`RUHE`] auf 0 ein.

use super::ueberabtastung::Hoch4;

/// `ln 9`: Anstiegszeit 10 … 90 % = `tau · LN9`.
pub const LN9: f64 = 2.197_224_577_336_219_6;

/// Untergrenze für lineare Pegel vor dem Logarithmus (−200 dB). Stille ergibt so einen
/// endlichen Pegel statt −∞.
pub const BODEN: f64 = 1.0e-10;

/// Unter diesem Betrag rastet ein Zustand auf 0 ein (Schutz vor Denormalen, auch ohne FTZ/DAZ).
pub const RUHE: f64 = 1.0e-9;

const LN10_20: f64 = std::f64::consts::LN_10 / 20.0;

/// Koeffizient eines einpoligen Glieds zur Zeitkonstante `tau_s` (Sekunden, 63 %) bei der
/// Abtastrate `abtastrate`: `exp(−1 / (tau · fs))`. `tau_s <= 0` ergibt 0 (sofort).
#[inline]
pub fn koeff(tau_s: f64, abtastrate: f64) -> f64 {
    if tau_s <= 0.0 { 0.0 } else { (-1.0 / (tau_s * abtastrate)).exp() }
}

/// Linearer Betrag → dBFS, nach unten auf −200 dB begrenzt.
#[inline]
pub fn db(linear: f64) -> f64 {
    20.0 * linear.max(BODEN).log10()
}

/// Leistung (Quadrat) → dBFS, nach unten auf −200 dB begrenzt.
#[inline]
pub fn db_leistung(leistung: f64) -> f64 {
    10.0 * leistung.max(BODEN * BODEN).log10()
}

/// dB → linearer Faktor.
#[inline]
pub fn linear(db: f64) -> f64 {
    (db * LN10_20).exp()
}

/// Wie zwei Kanäle zu einem Detektorsignal werden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verknuepfung {
    /// Der lautere Kanal bestimmt („dominante“ Sidechain). Gegenphasige Anteile zählen voll.
    Max,
    /// Mono-Summe `(l + r) / 2`: Ein Mono-Signal (l = r) misst gleich wie bei `Max`,
    /// gegenphasige Anteile löschen sich aus und lösen nichts aus.
    Summe,
}

/// Spitzenwert-Detektor: gleichgerichtetes Detektorsignal beider Kanäle (linear, ≥ 0).
#[inline]
pub fn spitze(l: f64, r: f64, v: Verknuepfung) -> f64 {
    match v {
        Verknuepfung::Max => l.abs().max(r.abs()),
        Verknuepfung::Summe => (0.5 * (l + r)).abs(),
    }
}

/// Augenblicksleistung beider Kanäle für den RMS-Detektor (Quadrat, ≥ 0).
#[inline]
pub fn leistung(l: f64, r: f64, v: Verknuepfung) -> f64 {
    match v {
        Verknuepfung::Max => (l * l).max(r * r),
        Verknuepfung::Summe => {
            let m = 0.5 * (l + r);
            m * m
        }
    }
}

/// Spitzenwert-Detektor ohne Latenz, der auch die Spitzen **zwischen** den Samples sieht.
///
/// Ein Detektor, der nur die Samples ansieht, misst einen hohen Ton je nach Lage der Samples
/// zur Schwingung verschieden hoch (bei 5 kHz und 48 kHz um bis zu 0,47 dB, bei 10 kHz um
/// 1,9 dB). Die gemessene Spitze schwebt dann im Takt der Differenz zur Abtastrate, und mit ihr
/// die Pegelminderung: Das sind nichtharmonische Seitenbänder im Nutzsignal (Aliasing des
/// Detektors). Ein analoger Detektor sieht die wahre Spitze der Schwingung.
///
/// Rechenweg: Das Detektorsignal wird 4-fach überabgetastet (IIR ohne Latenz), an jedem
/// örtlichen Maximum des Betrags wird die Spitze mit einer Parabel durch drei Punkte
/// geschätzt. Der Ausgang ist das Maximum daraus **und** aus dem Betrag des aktuellen Samples.
/// So reagiert der Detektor auf einen Einsatz sofort (kein Sample Verzögerung), und die genaue
/// Spitze folgt mit der Laufzeit des Aufwärtstasters (etwa 2 Samples bei tiefen Frequenzen).
///
/// Für einen Sinus bis 10 kHz liegt der Fehler unter 0,01 dB, bis 19 kHz unter 0,03 dB (Test).
#[derive(Clone, Copy, Debug)]
pub struct WahreSpitze {
    hoch: [Hoch4; 2],
    v1: f64,
    v2: f64,
}

impl Default for WahreSpitze {
    fn default() -> Self {
        WahreSpitze::neu()
    }
}

impl WahreSpitze {
    pub fn neu() -> WahreSpitze {
        WahreSpitze { hoch: [Hoch4::neu(); 2], v1: 0.0, v2: 0.0 }
    }

    /// Ein Stereo-Sample; liefert den Spitzenwert (linear, ≥ 0) für dieses Sample.
    #[inline]
    pub fn schritt(&mut self, l: f64, r: f64, v: Verknuepfung) -> f64 {
        let (ul, ur) = (self.hoch[0].schritt(l), self.hoch[1].schritt(r));
        let mut m = spitze(l, r, v);
        for i in 0..4 {
            let y = spitze(ul[i], ur[i], v);
            if self.v1 >= self.v2 && self.v1 > y {
                // örtliches Maximum bei v1: Scheitel der Parabel durch (v2, v1, y)
                let nenner = 2.0 * self.v1 - self.v2 - y;
                let scheitel = if nenner > 1.0e-30 { self.v1 + (self.v2 - y) * (self.v2 - y) / (8.0 * nenner) } else { self.v1 };
                m = m.max(scheitel.min(1.05 * self.v1));
            }
            self.v2 = self.v1;
            self.v1 = y;
        }
        m
    }

    pub fn zuruecksetzen(&mut self) {
        *self = WahreSpitze::neu();
    }

    pub fn beruhigen(&mut self) {
        self.hoch[0].beruhigen();
        self.hoch[1].beruhigen();
    }
}

/// Gleitendes Maximum über die letzten `fenster` Samples: die Haltezeit eines Detektors.
///
/// Solange innerhalb des Fensters eine gleich hohe oder höhere Spitze nachkommt, bleibt der
/// Ausgang stehen. Für einen periodischen Ton, dessen Halbwelle kürzer ist als das Fenster,
/// ist der Ausgang damit **konstant**: Die Pegelminderung folgt der einzelnen Schwingung nicht
/// mehr, es entsteht kein Klirr durch die Regelung. Fällt der Pegel, folgt der Ausgang nach
/// Ablauf des Fensters dem höchsten Wert, der noch im Fenster liegt (kein Einbruch auf den
/// Augenblickswert).
///
/// Rechenweg: monotone Schlange in einem Ring (jeder Wert wird höchstens einmal eingereiht und
/// einmal entfernt, im Mittel also konstante Kosten je Sample). Reserviert beim Anlegen für
/// das größte Fenster, danach nicht mehr.
#[derive(Clone, Debug)]
pub struct GleitMaximum {
    wert: Box<[f64]>,
    zeit: Box<[u64]>,
    kopf: usize,
    anzahl: usize,
    jetzt: u64,
    fenster: u64,
}

impl GleitMaximum {
    /// `max_fenster`: größte Fensterlänge in Samples, die je eingestellt wird
    pub fn neu(max_fenster: usize) -> GleitMaximum {
        let lang = (max_fenster + 2).next_power_of_two();
        GleitMaximum { wert: vec![0.0; lang].into_boxed_slice(), zeit: vec![0; lang].into_boxed_slice(), kopf: 0, anzahl: 0, jetzt: 0, fenster: 1 }
    }

    /// Fensterlänge in Samples setzen (1 = nur das aktuelle Sample, also keine Haltezeit)
    pub fn fenster(&mut self, samples: usize) {
        self.fenster = samples.clamp(1, self.wert.len() - 1) as u64;
    }

    #[inline]
    pub fn schritt(&mut self, x: f64) -> f64 {
        let maske = self.wert.len() - 1;
        // alles, was nicht größer ist als der neue Wert, kann nie mehr das Maximum sein
        while self.anzahl > 0 && self.wert[(self.kopf + self.anzahl - 1) & maske] <= x {
            self.anzahl -= 1;
        }
        let platz = (self.kopf + self.anzahl) & maske;
        self.wert[platz] = x;
        self.zeit[platz] = self.jetzt;
        self.anzahl += 1;
        // vorn: was aus dem Fenster gefallen ist
        while self.zeit[self.kopf] + self.fenster <= self.jetzt {
            self.kopf = (self.kopf + 1) & maske;
            self.anzahl -= 1;
        }
        self.jetzt += 1;
        self.wert[self.kopf]
    }

    pub fn zuruecksetzen(&mut self) {
        self.kopf = 0;
        self.anzahl = 0;
        self.jetzt = 0;
    }
}

/// RMS-Detektor als Leistungsmittel: einpoliger Tiefpass über das Quadrat (GMR12 Gl. 10).
///
/// Ohne Latenz. Der Pegel dazu ist [`Leistungsmittel::pegel_db`]. Ein Sinus mit Spitze `A`
/// misst `A / √2`, also 3,01 dB unter seinem Spitzenwert.
///
/// Zeitverhalten: Attack und Release sind fest aneinander gekoppelt. In dB fällt der Pegel im
/// Release als Gerade mit `10 · log10(e) / tau = 4,34 / tau` dB/s; der Attack ist umso
/// schneller, je größer der Pegelsprung ist (THAT 2252, dbx 160).
#[derive(Clone, Copy, Debug, Default)]
pub struct Leistungsmittel {
    z: f64,
}

impl Leistungsmittel {
    /// Ein Sample Augenblicksleistung `p` (Quadrat) mit dem Koeffizienten `alpha` mitteln.
    #[inline]
    pub fn schritt(&mut self, p: f64, alpha: f64) -> f64 {
        self.z = p + alpha * (self.z - p);
        if self.z < BODEN * BODEN * 1.0e-6 {
            self.z = 0.0;
        }
        self.z
    }

    /// gemittelte Leistung
    #[inline]
    pub fn leistung(&self) -> f64 {
        self.z
    }

    /// RMS-Pegel in dBFS
    #[inline]
    pub fn pegel_db(&self) -> f64 {
        db_leistung(self.z)
    }

    pub fn zuruecksetzen(&mut self) {
        self.z = 0.0;
    }

    /// Zustand vorgeben (z. B. beim Wechsel der Messart ohne Sprung)
    pub fn setzen(&mut self, leistung: f64) {
        self.z = leistung.max(0.0);
    }
}

/// Geglätteter verzweigter Detektor (GMR12 Gl. 16): ein Zustand, der mit `alpha_a` steigt und
/// mit `alpha_r` fällt, beides **auf das Eingangssignal zu**.
///
/// Liefert die eingestellte Release-Zeit genau. Beim Umschalten zwischen Attack und Release
/// hat die Kurve einen Knick in der Steigung; der Klirr bei tiefen Tönen und schnellen Zeiten
/// ist etwas höher als beim entkoppelten Detektor (GMR12 Abb. 9).
#[derive(Clone, Copy, Debug, Default)]
pub struct Verzweigt {
    pub y: f64,
}

impl Verzweigt {
    #[inline]
    pub fn schritt(&mut self, x: f64, alpha_a: f64, alpha_r: f64) -> f64 {
        let a = if x > self.y { alpha_a } else { alpha_r };
        self.y = x + a * (self.y - x);
        if self.y.abs() < RUHE {
            self.y = 0.0;
        }
        self.y
    }

    pub fn zuruecksetzen(&mut self) {
        self.y = 0.0;
    }
}

/// Geglätteter entkoppelter Detektor (GMR12 Gl. 17), die Empfehlung des Papers: ein
/// Spitzenwerthalter mit sofortigem Attack und Release auf das Eingangssignal zu, dahinter ein
/// Tiefpass für den Attack.
///
/// Kein Knick beim Umschalten, der geringste Klirr der vier Varianten. Weil der Attack-Tiefpass
/// auch auf das Release wirkt, ist die gemessene Release-Zeit etwa `tau_r + tau_a`. Wer die
/// eingestellte Zeit treffen will, gibt dem Halter `tau_r − tau_a` ([`release_entkoppelt`],
/// GMR13).
#[derive(Clone, Copy, Debug, Default)]
pub struct Entkoppelt {
    /// Spitzenwerthalter
    pub y1: f64,
    /// Ausgang hinter dem Attack-Tiefpass
    pub y: f64,
}

impl Entkoppelt {
    #[inline]
    pub fn schritt(&mut self, x: f64, alpha_a: f64, alpha_r: f64) -> f64 {
        self.y1 = x.max(x + alpha_r * (self.y1 - x));
        if self.y1.abs() < RUHE {
            self.y1 = 0.0;
        }
        self.glaetten(self.y1, alpha_a)
    }

    /// Nur der Attack-Tiefpass (wenn der Halter von außen kommt, z. B. aus [`ZweiStufen`]).
    #[inline]
    pub fn glaetten(&mut self, gehalten: f64, alpha_a: f64) -> f64 {
        self.y = gehalten + alpha_a * (self.y - gehalten);
        if self.y.abs() < RUHE {
            self.y = 0.0;
        }
        self.y
    }

    pub fn zuruecksetzen(&mut self) {
        *self = Entkoppelt::default();
    }
}

/// Zeitkonstante für den Halter des entkoppelten Detektors, damit die **gemessene**
/// Release-Zeit der eingestellten entspricht: `tau_r − tau_a`, mindestens ein Zehntel von
/// `tau_r` (GMR13, Abschnitt 1.8 der Recherche).
#[inline]
pub fn release_entkoppelt(tau_r_s: f64, tau_a_s: f64) -> f64 {
    (tau_r_s - tau_a_s).max(0.1 * tau_r_s)
}

/// Zeitwerte für [`ZweiStufen`], als Koeffizienten ([`koeff`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZweiStufenZeit {
    /// Attack der schnellen Stufe (0 = sofort: die schnelle Stufe ist dann ein Spitzenwerthalter)
    pub attack: f64,
    /// Release der schnellen Stufe (nach kurzen Spitzen)
    pub release_schnell: f64,
    /// Wie schnell sich die langsame Stufe auflädt („Übergangszeit“: so lange muss das Signal
    /// in Kompression sein, bis das langsame Release greift)
    pub uebergang: f64,
    /// Release der langsamen Stufe (nach anhaltender Kompression)
    pub release_langsam: f64,
    /// Anteil des Eingangs, auf den sich die langsame Stufe auflädt: 0 = einstufig (nur die
    /// schnelle Stufe), 1 = programmabhängiges Release („Auto“ wie beim Bus-Kompressor),
    /// etwa 0,5 = zweistufiges Release einer Opto-Zelle (die erste Hälfte fällt schnell, der
    /// Rest langsam)
    pub anteil: f64,
}

/// Programmabhängiges bzw. zweistufiges Release aus zwei Zuständen; der Ausgang ist das
/// Maximum beider.
///
/// * Die **schnelle** Stufe folgt dem Eingang mit `attack` und `release_schnell` (verzweigt,
///   GMR12 Gl. 16).
/// * Die **langsame** Stufe lädt sich mit `uebergang` auf `anteil · Eingang` auf und entlädt
///   sich mit `release_langsam`.
///
/// Wirkung: Nach einer kurzen Spitze hat sich die langsame Stufe kaum geladen, das Release ist
/// schnell. Nach anhaltender Kompression hält sie den Ausgang und gibt ihn langsam frei. Das
/// sind die drei Größen, mit denen Universal Audio programmabhängiges Release beschreibt
/// (schnelle Zeit, langsame Zeit, Übergangszeit; Recherche Abschnitt 2.2). Der Rechenweg selbst
/// ist eine **Annahme** (eigener Vorschlag der Recherche, kein vermessenes Gerät).
#[derive(Clone, Copy, Debug, Default)]
pub struct ZweiStufen {
    pub schnell: f64,
    pub langsam: f64,
}

impl ZweiStufen {
    #[inline]
    pub fn schritt(&mut self, x: f64, z: &ZweiStufenZeit) -> f64 {
        let a = if x > self.schnell { z.attack } else { z.release_schnell };
        self.schnell = x + a * (self.schnell - x);
        if self.schnell.abs() < RUHE {
            self.schnell = 0.0;
        }
        let ziel = z.anteil * x;
        let b = if ziel > self.langsam { z.uebergang } else { z.release_langsam };
        self.langsam = ziel + b * (self.langsam - ziel);
        if self.langsam.abs() < RUHE {
            self.langsam = 0.0;
        }
        self.schnell.max(self.langsam)
    }

    #[inline]
    pub fn wert(&self) -> f64 {
        self.schnell.max(self.langsam)
    }

    pub fn zuruecksetzen(&mut self) {
        *self = ZweiStufen::default();
    }
}

/// Zeit- und Gedächtnisparameter für [`OptoZelle`] (physikalisches T4B-Optozellenmodell:
/// Elektrolumineszenz-Panel + CdS-Fotowiderstand mit flachen und tiefen Haftstellen).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OptoZelleZeit {
    /// 1. Pol des S-förmigen Attacks (EL-Panel-Nachleuchten beim Anstieg)
    pub a_el_auf: f64,
    /// Schnelles Abdimmen des EL-Panels bei Signalabfall
    pub a_el_ab: f64,
    /// 2. Pol des S-förmigen Attacks (CdS-Ladungsträgeraufbau)
    pub a_attack: f64,
    /// Schnelles Release der flachen CdS-Haftstellen (~40–80 ms für die erste Hälfte)
    pub a_rel_schnell: f64,
    /// Aufladezeitkonstante der tiefen Haftstellen (Gedächtnis bei anhaltender Last)
    pub a_lade: f64,
    /// Stationärer Anteil der tiefen Haftstellen (~0,27 → 50 % Abfall in ~60 ms, Rest langsam)
    pub anteil_langsam: f64,
    /// Kürzeste langsame Release-Zeitkonstante in Sekunden (bei leerem Gedächtnis)
    pub tau_lang_min_s: f64,
    /// Längste langsame Release-Zeitkonstante in Sekunden (bei vollem Gedächtnis)
    pub tau_lang_max_s: f64,
    /// Gedächtnis-Aufladekoeffizient (Dauer × Kompressionstiefe)
    pub a_mem_auf: f64,
    /// Gedächtnis-Abklingkoeffizient
    pub a_mem_ab: f64,
    /// Bezugs-Kompressionstiefe in dB für volle Gedächtnis-Skalierung
    pub bezug_db: f64,
    /// Programmskalierung des Attacks bei starken Transienten (0 = aus, ~0,03 = LA-2A-typisch)
    pub sprung_beschleunigung: f64,
    /// Kehrwert der Abtastrate `1 / fs`
    pub inv_sr: f64,
}

impl OptoZelleZeit {
    /// Authentische T4B-Optozelle (LA-2A-Klasse): weicher S-Attack ~10 ms, erste ~50 % Release in
    /// ~55–65 ms, langsamer Gedächtnis-Nachlauf 0,45–2,6 s proportional zu Dauer × Tiefe.
    pub fn t4b(abtastrate: f64) -> OptoZelleZeit {
        let sr = abtastrate.max(1.0);
        let tau_a = 0.010;
        let tau_schnell = 0.055;
        OptoZelleZeit {
            a_el_auf: koeff(0.35 * tau_a, sr),
            a_el_ab: koeff(0.15 * tau_schnell, sr),
            a_attack: koeff(0.70 * tau_a, sr),
            a_rel_schnell: koeff(tau_schnell, sr),
            a_lade: koeff(0.45, sr),
            anteil_langsam: 0.27,
            tau_lang_min_s: 0.45,
            tau_lang_max_s: 2.60,
            a_mem_auf: koeff(0.75, sr),
            a_mem_ab: koeff(3.0, sr),
            bezug_db: 10.0,
            sprung_beschleunigung: 0.025,
            inv_sr: 1.0 / sr,
        }
    }

    /// T4B-Optozelle mit einstellbarem Attack/Release (für `OSYNTH Kompressor` / `KompTyp::Opto`).
    /// `attack_s` ist die wirksame Attack-Zeitkonstante (inkl. Feedback-Schleife), `release_s`
    /// der Nennwert des Release-Reglers. `auto_release` behält die T4B-Zweistufenkurve bei und
    /// verlängert das Gedächtnis sanfter.
    pub fn aus_zeiten(attack_s: f64, release_s: f64, auto_release: bool, abtastrate: f64) -> OptoZelleZeit {
        let sr = abtastrate.max(1.0);
        let tau_a = attack_s.max(0.0);
        let tau_r = release_s.max(0.005);
        let tau_schnell = (0.55 * tau_r).clamp(0.012, 0.450);
        let auto_fak = if auto_release { 1.45 } else { 1.0 };
        OptoZelleZeit {
            a_el_auf: koeff(0.35 * tau_a, sr),
            a_el_ab: koeff(0.15 * tau_schnell, sr),
            a_attack: koeff(0.70 * tau_a, sr),
            a_rel_schnell: koeff(tau_schnell, sr),
            a_lade: koeff((4.5 * tau_r).clamp(0.18, 1.5), sr),
            anteil_langsam: if auto_release { 0.30 } else { 0.27 },
            tau_lang_min_s: (4.5 * tau_r).clamp(0.18, 1.8) * auto_fak,
            tau_lang_max_s: (24.0 * tau_r).clamp(0.70, 4.2) * auto_fak,
            a_mem_auf: koeff(0.75, sr),
            a_mem_ab: koeff((18.0 * tau_r).clamp(0.6, 2.5), sr),
            bezug_db: 10.0,
            sprung_beschleunigung: 0.0,
            inv_sr: 1.0 / sr,
        }
    }
}

/// Physikalisches T4B-Optozellenmodell: gekoppeltes 2-Zustands-Release (flache + tiefe
/// CdS-Haftstellen) mit Ladungsgedächtnis (Dauer × Tiefe) und weichem S-förmigem Attack.
///
/// * Stationär gilt exakt `schnell + langsam == x` (null statischer Kennlinienfehler).
/// * Nach kurzen Impulsen (~30 ms) sind die tiefen Haftstellen kaum geladen → schnelles Release.
/// * Nach anhaltender Kompression (~2,5 s) fällt die erste Hälfte schnell (~40–80 ms), der Rest
///   klingt gedächtnisabhängig über 0,5–4 s aus (nicht-exponentiell, `tau_r2 < 0,90`).
/// * Bei Stille rasten alle Zustände sauber unter [`RUHE`] auf exakt `0.0` ein.
#[derive(Clone, Copy, Debug, Default)]
pub struct OptoZelle {
    /// EL-Panel-Leuchtdichte (1. Pol des S-förmigen Attacks)
    pub el: f64,
    /// Flache CdS-Haftstellen (schneller Anteil)
    pub schnell: f64,
    /// Tiefe CdS-Haftstellen (langsamer Gedächtnis-Nachlauf)
    pub langsam: f64,
    /// Ladungsgedächtnis (0 … 1,5), proportional zu Dauer × Kompressionstiefe
    pub gedaechtnis: f64,
}

impl OptoZelle {
    /// Ein Sample durch die Optozelle rechnen (`x >= 0`, typisch Pegelminderung in dB).
    #[inline]
    pub fn schritt(&mut self, x: f64, z: &OptoZelleZeit) -> f64 {
        let x = x.max(0.0);
        // 1. EL-Panel (1. Pol des weichen S-förmigen Attacks; optional leicht programmabhängig)
        let ae = if x > self.el {
            if z.sprung_beschleunigung > 0.0 && z.a_el_auf > 0.0 {
                let beschl = 1.0 + z.sprung_beschleunigung * (x - self.el).min(24.0);
                // a^beschl schnell genähert ohne powf im Normalbereich: 1 - (1 - a) * beschl
                (1.0 - (1.0 - z.a_el_auf) * beschl).clamp(0.0, z.a_el_auf)
            } else {
                z.a_el_auf
            }
        } else {
            z.a_el_ab
        };
        self.el = x + ae * (self.el - x);
        if self.el < RUHE {
            self.el = 0.0;
        }

        // 2. Ladungsgedächtnis (Dauer × Kompressionstiefe)
        let mem_ziel = (self.el / z.bezug_db.max(1.0)).min(1.5);
        let am = if mem_ziel > self.gedaechtnis { z.a_mem_auf } else { z.a_mem_ab };
        self.gedaechtnis = mem_ziel + am * (self.gedaechtnis - mem_ziel);
        if self.gedaechtnis < RUHE {
            self.gedaechtnis = 0.0;
        }

        // 3. Tiefe Haftstellen (langsamer Gedächtnis-Zweig)
        let ziel_langsam = z.anteil_langsam * self.el;
        if ziel_langsam > self.langsam {
            self.langsam = ziel_langsam + z.a_lade * (self.langsam - ziel_langsam);
        } else {
            let tau_lang = z.tau_lang_min_s + self.gedaechtnis.min(1.0) * (z.tau_lang_max_s - z.tau_lang_min_s);
            let inv = z.inv_sr / tau_lang.max(1.0e-4);
            let a_lang = if inv < 0.01 { 1.0 - inv + 0.5 * inv * inv } else { (-inv).exp() };
            self.langsam = ziel_langsam + a_lang * (self.langsam - ziel_langsam);
        }
        if self.langsam < RUHE {
            self.langsam = 0.0;
        }

        // 4. Flache Haftstellen (schneller Zweig: folgt `el - langsam`, sodass `schnell + langsam == el` stationär!)
        let ziel_schnell = (self.el - self.langsam).max(0.0);
        let af = if ziel_schnell > self.schnell { z.a_attack } else { z.a_rel_schnell };
        self.schnell = ziel_schnell + af * (self.schnell - ziel_schnell);
        if self.schnell < RUHE {
            self.schnell = 0.0;
        }

        self.schnell + self.langsam
    }

    #[inline]
    pub fn wert(&self) -> f64 {
        self.schnell + self.langsam
    }

    pub fn zuruecksetzen(&mut self) {
        *self = OptoZelle::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f64 = 48_000.0;

    /// Zeit in Sekunden, bis `f` nach einem Sprung von `von` auf `nach` den Anteil `anteil`
    /// des Wegs zurückgelegt hat.
    fn zeit_bis(mut f: impl FnMut(f64) -> f64, von: f64, nach: f64, anteil: f64) -> f64 {
        for _ in 0..(SR as usize * 20) {
            f(von);
        }
        let grenze = von + (nach - von) * anteil;
        for n in 1..(SR as usize * 30) {
            let y = f(nach);
            if (nach > von && y >= grenze) || (nach < von && y <= grenze) {
                return n as f64 / SR;
            }
        }
        f64::NAN
    }

    #[test]
    fn koeffizient_und_umrechnung() {
        assert_eq!(koeff(0.0, SR), 0.0);
        assert!((koeff(0.010, SR) - (-1.0f64 / 480.0).exp()).abs() < 1e-15);
        assert!((db(1.0)).abs() < 1e-12);
        assert!((db(0.5) + 6.0206).abs() < 1e-4);
        assert_eq!(db(0.0), -200.0);
        assert!((linear(-6.0206) - 0.5).abs() < 1e-5);
        assert!((linear(db(0.123)) - 0.123).abs() < 1e-12);
        assert!((db_leistung(0.25) - db(0.5)).abs() < 1e-12);
    }

    #[test]
    fn verknuepfung_max_und_summe() {
        // Mono: beide gleich
        assert_eq!(spitze(0.5, 0.5, Verknuepfung::Max), 0.5);
        assert_eq!(spitze(0.5, 0.5, Verknuepfung::Summe), 0.5);
        // gegenphasig: Summe löscht aus, Max nicht
        assert_eq!(spitze(0.5, -0.5, Verknuepfung::Max), 0.5);
        assert_eq!(spitze(0.5, -0.5, Verknuepfung::Summe), 0.0);
        // nur ein Kanal: Max voll, Summe 6 dB darunter
        assert_eq!(spitze(-0.8, 0.0, Verknuepfung::Max), 0.8);
        assert_eq!(spitze(-0.8, 0.0, Verknuepfung::Summe), 0.4);
        assert_eq!(leistung(0.5, -0.5, Verknuepfung::Summe), 0.0);
        assert_eq!(leistung(0.5, 0.2, Verknuepfung::Max), 0.25);
    }

    #[test]
    fn wahre_spitze_misst_unabhaengig_von_der_lage_der_samples() {
        for sr in [44_100.0f64, 48_000.0] {
            for hz in [997.0f64, 5_003.0, 10_007.0, 15_013.0, 19_001.0] {
                let mut d = WahreSpitze::neu();
                let periode = (sr / hz).ceil() as usize + 1;
                // Maximum je Schwingung, einmal mit dem Detektor, einmal nur aus den Samples
                let (mut d_min, mut d_max, mut s_min) = (f64::MAX, 0.0f64, f64::MAX);
                let (mut fenster_d, mut fenster_s) = (0.0f64, 0.0f64);
                for n in 0..40_000usize {
                    let x = (std::f64::consts::TAU * hz * n as f64 / sr).sin();
                    fenster_d = fenster_d.max(d.schritt(x, x, Verknuepfung::Max));
                    fenster_s = fenster_s.max(x.abs());
                    if n % periode == periode - 1 {
                        if n > 4000 {
                            d_min = d_min.min(fenster_d);
                            d_max = d_max.max(fenster_d);
                            s_min = s_min.min(fenster_s);
                        }
                        fenster_d = 0.0;
                        fenster_s = 0.0;
                    }
                }
                let grenze = if hz > 12_000.0 { 0.03 } else { 0.01 };
                assert!(db(d_min) > -grenze && db(d_max) < grenze, "{hz} Hz bei {sr}: {} … {} dB", db(d_min), db(d_max));
                if hz > 12_000.0 {
                    assert!(db(s_min) < -0.2, "Gegenprobe: nur Samples messen {} dB", db(s_min));
                }
            }
        }
        // ein Einsatz wird im selben Sample gesehen
        let mut d = WahreSpitze::neu();
        assert_eq!(d.schritt(0.0, 0.0, Verknuepfung::Max), 0.0);
        assert!(d.schritt(0.8, -0.1, Verknuepfung::Max) >= 0.8);
        // Summe: gegenphasig löscht aus
        let mut d = WahreSpitze::neu();
        for n in 0..2000 {
            let x = (n as f64 * 0.3).sin();
            assert!(d.schritt(x, -x, Verknuepfung::Summe) < 1e-12);
        }
        // Stille bleibt Stille
        let mut d = WahreSpitze::neu();
        d.schritt(1.0, 1.0, Verknuepfung::Max);
        let mut letzter = 1.0;
        for _ in 0..20_000 {
            letzter = d.schritt(0.0, 0.0, Verknuepfung::Max);
        }
        assert!(letzter < 1e-12);
    }

    #[test]
    fn gleitmaximum_gegen_einfaches_nachrechnen() {
        let mut zustand = 99u64;
        let mut zufall = move || {
            zustand = zustand.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (zustand >> 40) as f64 / (1u64 << 24) as f64
        };
        for fenster in [1usize, 2, 7, 64, 720] {
            let mut g = GleitMaximum::neu(720);
            g.fenster(fenster);
            let x: Vec<f64> = (0..5000).map(|i| if i % 900 < 300 { zufall() } else { 0.2 * zufall() * (i as f64 * 0.01).sin().abs() }).collect();
            for i in 0..x.len() {
                let soll = x[i.saturating_sub(fenster - 1)..=i].iter().fold(0.0f64, |a, v| a.max(*v));
                assert_eq!(g.schritt(x[i]), soll, "Fenster {fenster}, Sample {i}");
            }
        }
        // periodischer Ton mit Halbwelle kürzer als das Fenster: konstanter Ausgang
        let mut g = GleitMaximum::neu(720);
        g.fenster(720);
        let mut werte = Vec::new();
        for n in 0..20_000 {
            let y = g.schritt((std::f64::consts::TAU * 40.0 * n as f64 / SR).sin().abs());
            if n > 2000 {
                werte.push(y);
            }
        }
        let (min, max) = werte.iter().fold((f64::MAX, 0.0f64), |(a, b), v| (a.min(*v), b.max(*v)));
        assert!(max - min < 1.0e-4 && min > 0.9999, "40 Hz über 15 ms: {min} … {max}");
        // das Fenster lässt sich im Betrieb verkleinern
        g.fenster(10);
        for _ in 0..10 {
            g.schritt(0.0);
        }
        assert_eq!(g.schritt(0.0), 0.0);
    }

    #[test]
    fn zeitkonstante_ist_63_prozent_und_ln9() {
        for tau in [0.001, 0.010, 0.100] {
            let a = koeff(tau, SR);
            let mut v = Verzweigt::default();
            let t63 = zeit_bis(|x| v.schritt(x, a, a), 0.0, 1.0, 1.0 - (-1.0f64).exp());
            assert!((t63 - tau).abs() <= tau * 0.01 + 1.5 / SR, "tau {tau}: 63 % nach {t63}");
            let mut v = Verzweigt::default();
            let t10 = zeit_bis(|x| v.schritt(x, a, a), 0.0, 1.0, 0.1);
            let mut v = Verzweigt::default();
            let t90 = zeit_bis(|x| v.schritt(x, a, a), 0.0, 1.0, 0.9);
            assert!(((t90 - t10) - tau * LN9).abs() <= tau * 0.02 + 2.0 / SR, "tau {tau}: 10–90 % in {}", t90 - t10);
        }
    }

    #[test]
    fn verzweigt_trifft_attack_und_release() {
        let (ta, tr) = (0.005, 0.080);
        let (a, r) = (koeff(ta, SR), koeff(tr, SR));
        let e63 = 1.0 - (-1.0f64).exp();
        let mut v = Verzweigt::default();
        let auf = zeit_bis(|x| v.schritt(x, a, r), 0.0, 10.0, e63);
        let mut v = Verzweigt::default();
        let ab = zeit_bis(|x| v.schritt(x, a, r), 10.0, 0.0, e63);
        assert!((auf - ta).abs() < ta * 0.02 + 1.5 / SR, "Attack {auf}");
        assert!((ab - tr).abs() < tr * 0.02 + 1.5 / SR, "Release {ab}");
        // Release auf einen Zwischenpegel läuft mit derselben Zeit (kein Abbruch, GMR12 Gl. 16)
        let mut v = Verzweigt::default();
        let ab = zeit_bis(|x| v.schritt(x, a, r), 10.0, 4.0, e63);
        assert!((ab - tr).abs() < tr * 0.02 + 1.5 / SR, "Release auf Zwischenpegel {ab}");
    }

    #[test]
    fn entkoppelt_release_ist_summe_und_laesst_sich_ausgleichen() {
        let (ta, tr) = (0.010, 0.100);
        let e63 = 1.0 - (-1.0f64).exp();
        let a = koeff(ta, SR);
        // unausgeglichen: zwei Glieder hintereinander, deutlich länger als tau_r
        let r = koeff(tr, SR);
        let mut d = Entkoppelt::default();
        let roh = zeit_bis(|x| d.schritt(x, a, r), 10.0, 0.0, e63);
        assert!(roh > tr * 1.05 && roh < tr + 2.5 * ta, "unausgeglichen {roh}");
        // ausgeglichen: Halter mit tau_r − tau_a
        let r = koeff(release_entkoppelt(tr, ta), SR);
        let mut d = Entkoppelt::default();
        let ab = zeit_bis(|x| d.schritt(x, a, r), 10.0, 0.0, e63);
        assert!((ab - tr).abs() < tr * 0.06, "ausgeglichen {ab} statt {tr}");
        // Attack: der Halter folgt sofort, der Tiefpass bestimmt die Zeit
        let mut d = Entkoppelt::default();
        let auf = zeit_bis(|x| d.schritt(x, a, r), 0.0, 10.0, e63);
        assert!((auf - ta).abs() < ta * 0.02 + 1.5 / SR, "Attack {auf}");
        assert_eq!(release_entkoppelt(0.005, 0.2), 0.0005);
    }

    #[test]
    fn entkoppelt_haelt_die_spitze_eines_sinus() {
        // gleichgerichteter Sinus mit Spitze 12: der Ausgang pendelt knapp unter 12 und der
        // Rippel ist kleiner als beim verzweigten Detektor
        let (a, r) = (koeff(0.001, SR), koeff(0.050, SR));
        let mut d = Entkoppelt::default();
        let mut v = Verzweigt::default();
        let (mut dmin, mut dmax, mut vmin, mut vmax) = (f64::MAX, 0.0f64, f64::MAX, 0.0f64);
        for n in 0..96_000 {
            let x = 12.0 * (std::f64::consts::TAU * 100.0 * n as f64 / SR).sin().abs();
            let yd = d.schritt(x, a, r);
            let yv = v.schritt(x, a, r);
            if n > 48_000 {
                dmin = dmin.min(yd);
                dmax = dmax.max(yd);
                vmin = vmin.min(yv);
                vmax = vmax.max(yv);
            }
        }
        assert!(dmax <= 12.0 && dmax > 11.0, "entkoppelt Spitze {dmax}");
        assert!(dmax - dmin < vmax - vmin, "Rippel entkoppelt {} gegen verzweigt {}", dmax - dmin, vmax - vmin);
        // der verzweigte Detektor erreicht die Spitze nicht ganz (Attack bremst), bleibt aber stabil
        assert!(vmax < 12.0 && vmin > 0.0);
    }

    #[test]
    fn zwei_stufen_kurze_spitze_schnell_lange_kompression_langsam() {
        let z = ZweiStufenZeit {
            attack: koeff(0.001, SR),
            release_schnell: koeff(0.050, SR),
            uebergang: koeff(0.500, SR),
            release_langsam: koeff(1.000, SR),
            anteil: 1.0,
        };
        // Zeit, bis der Ausgang nach `dauer` Sekunden auf 10 wieder unter 3,68 gefallen ist
        let release_nach = |dauer: f64| {
            let mut s = ZweiStufen::default();
            for _ in 0..(dauer * SR) as usize {
                s.schritt(10.0, &z);
            }
            let mut n = 0;
            while s.schritt(0.0, &z) > 10.0 * (-1.0f64).exp() {
                n += 1;
            }
            n as f64 / SR
        };
        let kurz = release_nach(0.020);
        let lang = release_nach(5.0);
        assert!((kurz - 0.050).abs() < 0.010, "nach kurzer Spitze {kurz}");
        assert!((lang - 1.000).abs() < 0.030, "nach langer Kompression {lang}");
        // dazwischen wächst die Zeit stetig mit der Dauer
        let mittel = release_nach(0.300);
        assert!(mittel > kurz && mittel < lang, "mittel {mittel}");
    }

    #[test]
    fn zwei_stufen_mit_anteil_null_ist_einstufig_und_mit_halbem_anteil_zweistufig() {
        let (a, r) = (koeff(0.002, SR), koeff(0.060, SR));
        let mut z = ZweiStufenZeit { attack: a, release_schnell: r, uebergang: koeff(0.2, SR), release_langsam: koeff(2.0, SR), anteil: 0.0 };
        let mut s = ZweiStufen::default();
        let mut v = Verzweigt::default();
        for n in 0..48_000 {
            let x = if n < 20_000 { 8.0 } else { 0.0 };
            assert_eq!(s.schritt(x, &z), v.schritt(x, a, r));
        }
        // Opto-artig: die erste Hälfte fällt schnell, der Rest langsam
        z.anteil = 0.5;
        let mut s = ZweiStufen::default();
        for _ in 0..(5.0 * SR) as usize {
            s.schritt(8.0, &z);
        }
        let mut nach = [0.0; 3];
        for n in 0..(2.0 * SR) as usize {
            let y = s.schritt(0.0, &z);
            if n == (0.2 * SR) as usize {
                nach[0] = y;
            }
            if n == (1.0 * SR) as usize {
                nach[1] = y;
            }
        }
        nach[2] = s.wert();
        // nach 200 ms ist die schnelle Hälfte weg (8 → etwa 4 · e^(−0,1)), danach geht es langsam
        assert!(nach[0] < 4.0 && nach[0] > 3.0, "nach 200 ms: {}", nach[0]);
        assert!(nach[1] > 2.0 && nach[1] < 3.0, "nach 1 s: {}", nach[1]);
        assert!(nach[2] > 1.2 && nach[2] < 2.0, "nach 2 s: {}", nach[2]);
    }

    #[test]
    fn leistungsmittel_misst_rms_und_faellt_linear_in_db() {
        let tau = 0.035;
        let a = koeff(tau, SR);
        let mut m = Leistungsmittel::default();
        // Sinus mit Spitze 1: RMS −3,01 dB (Mittel über die letzte halbe Sekunde, der Rippel
        // bei der doppelten Frequenz mittelt sich heraus)
        let mut summe = 0.0;
        for n in 0..96_000 {
            let x = (std::f64::consts::TAU * 1000.0 * n as f64 / SR).sin();
            let p = m.schritt(x * x, a);
            if n >= 72_000 {
                summe += p;
            }
        }
        assert!((db_leistung(summe / 24_000.0) + 3.0103).abs() < 0.01);
        // Release: Gerade mit 4,34 / tau dB/s
        let mut m = Leistungsmittel::default();
        for _ in 0..48_000 {
            m.schritt(1.0, a);
        }
        for _ in 0..4_800 {
            m.schritt(0.0, a);
        }
        let erwartet = -10.0 * std::f64::consts::E.log10() / tau * 0.1;
        assert!((m.pegel_db() - erwartet).abs() < 0.05, "nach 100 ms: {} statt {erwartet}", m.pegel_db());
        // Attack hängt vom Sprung ab: 63 % (in dB) eines Sprungs um D dB nach der Formel aus der
        // Recherche (Abschnitt 5.3), die die Handbuchwerte des dbx 160 trifft
        for (d, soll_ms) in [(10.0f64, 16.3), (20.0, 6.9), (30.0, 2.9)] {
            let mut m = Leistungsmittel::default();
            for _ in 0..96_000 {
                m.schritt(1.0e-4, a);
            }
            let start = m.pegel_db();
            let p1 = 1.0e-4 * 10f64.powf(d / 10.0);
            let mut n = 0;
            while m.pegel_db() < start + 0.63 * d {
                m.schritt(p1, a);
                n += 1;
            }
            let ms = n as f64 / SR * 1000.0;
            assert!((ms - soll_ms).abs() < 0.6, "Sprung {d} dB: {ms} ms statt {soll_ms}");
        }
    }

    #[test]
    fn zustaende_rasten_bei_stille_auf_null_ein() {
        let a = koeff(0.01, SR);
        let mut v = Verzweigt { y: 20.0 };
        let mut d = Entkoppelt { y1: 20.0, y: 20.0 };
        let mut s = ZweiStufen { schnell: 20.0, langsam: 20.0 };
        let mut m = Leistungsmittel::default();
        m.setzen(1.0);
        let z = ZweiStufenZeit { attack: a, release_schnell: a, uebergang: a, release_langsam: a, anteil: 1.0 };
        for _ in 0..96_000 {
            v.schritt(0.0, a, a);
            d.schritt(0.0, a, a);
            s.schritt(0.0, &z);
            m.schritt(0.0, a);
        }
        assert_eq!(v.y, 0.0);
        assert_eq!(d.y, 0.0);
        assert_eq!(s.wert(), 0.0);
        assert_eq!(m.leistung(), 0.0);
    }

    #[test]
    fn optozelle_t4b_hat_50_50_abfall_gedaechtnis_und_r2_unter_090() {
        let z = OptoZelleZeit::t4b(SR);
        let messen = |dauer_s: f64, tiefe_db: f64| -> (f64, f64, f64, f64) {
            let mut o = OptoZelle::default();
            let mut anstieg = Vec::new();
            for _ in 0..(dauer_s * SR) as usize {
                anstieg.push(o.schritt(tiefe_db, &z));
            }
            let peak = *anstieg.last().unwrap();
            let t63_a = anstieg.iter().position(|&v| v >= 0.632 * peak).unwrap_or(0) as f64 / SR;
            let n_off = (5.0 * SR) as usize;
            let mut abfall = Vec::with_capacity(n_off);
            for i in 0..n_off {
                abfall.push((i as f64 / SR, o.schritt(0.0, &z) / peak.max(1e-9)));
            }
            let t10 = abfall.iter().find(|(_, y)| *y <= 0.9).map(|(t, _)| *t).unwrap();
            let t50 = abfall.iter().find(|(_, y)| *y <= 0.5).map(|(t, _)| *t).unwrap();
            let t90 = abfall.iter().find(|(_, y)| *y <= 0.1).map(|(t, _)| *t).unwrap();
            let pts: Vec<(f64, f64)> = abfall
                .iter()
                .filter(|(t, y)| *t >= t10 && *t <= t90 && *y > 1e-9)
                .step_by(48)
                .map(|(t, y)| (*t, y.ln()))
                .collect();
            let n = pts.len() as f64;
            let tm = pts.iter().map(|p| p.0).sum::<f64>() / n;
            let lm = pts.iter().map(|p| p.1).sum::<f64>() / n;
            let (mut stt, mut stl, mut sll) = (0.0, 0.0, 0.0);
            for (t, l) in &pts {
                stt += (t - tm) * (t - tm);
                stl += (t - tm) * (l - lm);
                sll += (l - lm) * (l - lm);
            }
            let m = stl / stt;
            let rest: f64 = pts.iter().map(|(t, l)| (l - lm - m * (t - tm)).powi(2)).sum();
            let r2 = 1.0 - rest / sll;
            (t63_a, t50, t90 - t10, r2)
        };
        let (_, t50_kurz, t90_10_kurz, _) = messen(0.030, 10.0);
        let (att_lang, t50_lang, t90_10_lang, r2_lang) = messen(2.500, 10.0);
        // S-förmiger Attack um ~10 ms
        assert!(att_lang > 0.005 && att_lang < 0.018, "Attack {att_lang:.4} s");
        // 50/50-Abfall: erste Hälfte in 40–85 ms
        assert!(t50_lang > 0.040 && t50_lang < 0.090, "t50 lang {t50_lang:.4} s (kurz {t50_kurz:.4} s)");
        // Gedächtnis-Release ≥ 3× länger nach 2,5 s Last vs. 30 ms Impuls
        assert!(
            t90_10_lang >= 3.0 * t90_10_kurz,
            "Gedächtnis-Faktor {:.2}× (lang {t90_10_lang:.3} s vs kurz {t90_10_kurz:.3} s)",
            t90_10_lang / t90_10_kurz
        );
        // Nicht-exponentiell: einpoliger Fit R² < 0,90
        assert!(r2_lang < 0.90, "T4B tau_r2 = {r2_lang:.4} muss < 0.90 sein");
        // Stille rastet auf exakt 0.0 ein
        let mut o = OptoZelle::default();
        for _ in 0..4800 {
            assert_eq!(o.schritt(0.0, &z), 0.0);
        }
    }
}
