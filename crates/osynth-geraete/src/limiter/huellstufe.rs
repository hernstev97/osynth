//! Hüllstufe des Limiters: die langsamere der beiden Stufen. Sie folgt der Anforderung (wie
//! viele dB der Pegel über dem Deckel liegt) mit Attack, Haltezeit und Release und nimmt der
//! schnellen Transientenstufe so einen Teil der Arbeit ab. Je mehr sie übernimmt, desto weniger
//! regelt die Transientenstufe innerhalb einzelner Schwingungen; je weniger, desto lauter und
//! kantiger wird es.
//!
//! ## Rechenweg (A: eigenes Modell, an den Messungen des Vorbilds ausgeglichen, Paket L)
//! Die Stufe besteht aus bis zu drei **Folgern**, die alle dieselbe Anforderung `v` (dB ≥ 0)
//! sehen. Jeder Folger hat einen Zustand `s` (dB):
//!
//! ```text
//! ziel = anteil · v
//! ziel > s:        s nähert sich dem Ziel mit der Attack-Zeitkonstante; der Haltevorrat wächst
//! sonst, Haltezeit läuft:  s bleibt
//! sonst:           s fällt mit der Release-Zeitkonstante auf das Ziel
//! ```
//!
//! Der Ausgang ist das **Maximum** der Folger. So entsteht ein Release, das vom Programm
//! abhängt, ohne dass ein Zustand springt: Nach einer kurzen Spitze hat nur der schnelle Folger
//! geladen, und er gibt schnell frei; nach anhaltender Begrenzung hält der langsame.
//!
//! Die Zeitkonstanten jedes Folgers hängen über `fest + faktor · Regler^hoch` (alles in ms) an
//! den Reglern Attack und Release. Die Haltezeit wächst mit der Dauer der Begrenzung bis zu
//! ihrem Höchstwert ([`Folger::halt_lade_ms`]).
//!
//! Zwei Zusätze, beide am Vorbild gemessen (M, `bericht.md` Abschnitt „Zweiter Schritt“):
//! * [`Folger::zweipolig`]: Der Folger lädt über zwei Pole hintereinander. Sein Anstieg beginnt
//!   dann flach und wird steiler (S-Form): Nach einer kurzen Spitze hat er fast nichts
//!   geladen, nach einer langen alles.
//! * [`HuellProfil::attack_aus_ms`]: Bei langem Attack blendet die Stufe aus; die
//!   Transientenstufe arbeitet dann allein.
//!
//! ## Echtzeit
//! Keine Speicherreservierung. [`Huellstufe::einstellen`] rechnet die Koeffizienten (mit `exp`),
//! [`Huellstufe::schritt`] nur noch Additionen und Multiplikationen.
use crate::bausteine::huellkurve::RUHE;

/// Anzahl der Folger je Stil
pub const FOLGER: usize = 3;

/// Ein Folger der Hüllstufe. Zeiten in ms; `[fest, faktor, hoch]` heißt
/// `fest + faktor · Regler^hoch` mit dem Regler in ms.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Folger {
    /// Anteil der Anforderung, auf den dieser Folger lädt (0 = aus; über 1 = nimmt mehr weg als nötig)
    pub anteil: f64,
    /// Attack-Zeitkonstante aus dem Attack-Regler
    pub an: [f64; 3],
    /// Release-Zeitkonstante aus dem Release-Regler
    pub ab: [f64; 3],
    /// längste Haltezeit aus dem Release-Regler
    pub halt: [f64; 3],
    /// so lange muss begrenzt werden, bis die Haltezeit voll ist (0 = sofort)
    pub halt_lade_ms: f64,
    /// Laden über zwei Pole hintereinander (jeder mit der Attack-Zeitkonstante): S-förmiger Anstieg
    pub zweipolig: bool,
}

impl Folger {
    pub const AUS: Folger = Folger { anteil: 0.0, an: [1.0, 0.0, 1.0], ab: [1.0, 0.0, 1.0], halt: [0.0, 0.0, 1.0], halt_lade_ms: 0.0, zweipolig: false };

    /// Derselbe Folger, der über zwei Pole lädt
    pub const fn zweipolig(mut self) -> Folger {
        self.zweipolig = true;
        self
    }
}

/// `fest + faktor · regler^hoch`, nie negativ
#[inline]
pub fn zeit_ms(k: &[f64; 3], regler_ms: f64) -> f64 {
    (k[0] + k[1] * regler_ms.max(0.0).powf(k[2])).max(0.0)
}

/// Einstellung der Hüllstufe für einen Stil.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HuellProfil {
    pub folger: [Folger; FOLGER],
    /// So viel fehlt der Hüllstufe bei Release 0 zur ganzen Anforderung (Anteil 0…1); mit
    /// längerem Release schrumpft der Fehlbetrag: `mangel / (1 + Release / mangel_ms)`
    pub mangel: f64,
    pub mangel_ms: f64,
    /// Solange die Anforderung ansteht, folgen die Folger ihr mit der Attack-Zeit auch nach
    /// unten. Bei einem tiefen Ton steht die Hüllstufe dann beim **Mittel** der Anforderung über
    /// die Schwingung, und die Transientenstufe regelt jede Halbwelle (lauter, mehr Klirr im
    /// Bass). Haltezeit und Release gelten erst, wenn die Anforderung ganz weg ist.
    pub mittelt: bool,
    /// Ab diesem Stand des Attack-Reglers (ms) blendet die Stufe aus: Ihr Anteil ist hier
    /// halbiert, beim Doppelten fast null (`1 / (1 + (Attack / attack_aus_ms)⁸)`). 0 = nie.
    /// (M: Bei Attack 2 s nimmt die langsame Stufe von Transparent und Dynamic auch nach 3 s
    /// nichts; bei 275 ms arbeitet sie voll. A: wo dazwischen sie ausblendet.)
    pub attack_aus_ms: f64,
}

impl HuellProfil {
    /// Anteil der Stufe beim Stand `attack_ms` des Attack-Reglers gegenüber kurzem Attack (0 … 1)
    pub fn attack_anteil(&self, attack_ms: f64) -> f64 {
        if self.attack_aus_ms > 0.0 { 1.0 / (1.0 + (attack_ms.max(0.0) / self.attack_aus_ms).powi(8)) } else { 1.0 }
    }
}

/// Fertig gerechnete Koeffizienten eines Folgers.
#[derive(Clone, Copy, Debug, Default)]
struct Koeff {
    anteil: f64,
    /// `exp(−1 / (tau · fs))`
    an: f64,
    ab: f64,
    /// längste Haltezeit in Samples
    halt_max: f64,
    /// Zuwachs des Haltevorrats je Sample Begrenzung
    halt_zuwachs: f64,
    zweipolig: bool,
}

/// Zustand eines Folgers in einem Kanal.
#[derive(Clone, Copy, Debug, Default)]
struct Zustand {
    s: f64,
    /// Stand des ersten Pols (nur bei zweipoligem Laden)
    vor: f64,
    /// Haltevorrat in Samples
    vorrat: f64,
    /// Rest der laufenden Haltezeit in Samples
    rest: f64,
}

/// Hüllstufe für zwei Kanäle. Siehe die Doku des Moduls.
#[derive(Clone, Copy, Debug)]
pub struct Huellstufe {
    k: [Koeff; FOLGER],
    z: [[Zustand; FOLGER]; 2],
    mittelt: bool,
}

impl Default for Huellstufe {
    fn default() -> Self {
        Huellstufe::neu()
    }
}

#[inline]
fn pol(tau_ms: f64, fs: f64) -> f64 {
    if tau_ms <= 0.0 { 0.0 } else { (-1000.0 / (tau_ms * fs)).exp() }
}

impl Huellstufe {
    pub fn neu() -> Huellstufe {
        Huellstufe { k: [Koeff::default(); FOLGER], z: [[Zustand::default(); FOLGER]; 2], mittelt: false }
    }

    /// Koeffizienten aus Profil und Reglern rechnen. Darf im Audio-Thread laufen (kein
    /// Speicher), kostet aber `exp` und `powf`: nur rufen, wenn sich etwas geändert hat.
    pub fn einstellen(&mut self, p: &HuellProfil, attack_ms: f64, release_ms: f64, abtastrate: f64) {
        let fs = abtastrate.max(1.0);
        self.mittelt = p.mittelt;
        let gesamt = (1.0 - p.mangel / (1.0 + release_ms.max(0.0) / p.mangel_ms.max(1e-3))) * p.attack_anteil(attack_ms);
        for (k, f) in self.k.iter_mut().zip(&p.folger) {
            let halt_max = zeit_ms(&f.halt, release_ms) * 0.001 * fs;
            *k = Koeff {
                anteil: f.anteil * gesamt,
                an: pol(zeit_ms(&f.an, attack_ms), fs),
                ab: pol(zeit_ms(&f.ab, release_ms), fs),
                halt_max,
                halt_zuwachs: if f.halt_lade_ms > 0.0 { halt_max / (f.halt_lade_ms * 0.001 * fs) } else { halt_max },
                zweipolig: f.zweipolig,
            };
        }
    }

    /// Ein Sample für Kanal `kanal`: Anforderung `v` in dB (≥ 0) → Minderung der Hüllstufe in dB.
    #[inline]
    pub fn schritt(&mut self, kanal: usize, v: f64) -> f64 {
        let mut aus = 0.0f64;
        for (k, z) in self.k.iter().zip(self.z[kanal].iter_mut()) {
            if k.anteil <= 0.0 {
                // (ein ausgeblendeter Folger behält nichts: sonst stünde sein alter Stand wieder
                // da, sobald der Attack-Regler ihn zurückholt)
                z.s = 0.0;
                z.vor = 0.0;
                continue;
            }
            let ziel = k.anteil * v;
            if ziel > z.s || (self.mittelt && ziel > 0.0) {
                // laden; mit `mittelt` auch nach unten, solange die Anforderung ansteht (der
                // Folger steht dann beim Mittel der Anforderung statt bei ihrer Spitze)
                if k.zweipolig {
                    z.vor = ziel + k.an * (z.vor - ziel);
                    z.s = z.vor + k.an * (z.s - z.vor);
                } else {
                    z.s = ziel + k.an * (z.s - ziel);
                }
                z.vorrat = (z.vorrat + k.halt_zuwachs).min(k.halt_max);
                z.rest = z.vorrat;
            } else if ziel >= z.s - 1.0e-3 && ziel > 0.0 {
                // die Anforderung steht noch an: Haltezeit bleibt aufgezogen
                z.vorrat = (z.vorrat + k.halt_zuwachs).min(k.halt_max);
                z.rest = z.vorrat;
            } else if z.rest >= 1.0 {
                // (der erste Pol behält während der Haltezeit seinen Stand: Schwankt die
                // Anforderung nur, etwa zwischen den Halbwellen eines Tons, geht das Laden danach
                // weiter, statt jedes Mal neu zu beginnen)
                z.rest -= 1.0;
            } else {
                z.s = ziel + k.ab * (z.s - ziel);
                z.vor = z.s;
                z.vorrat = 0.0;
                if z.s < RUHE {
                    z.s = 0.0;
                    z.vor = 0.0;
                }
            }
            aus = aus.max(z.s);
        }
        aus
    }

    /// Stand der Minderung von Kanal `kanal` ohne weiterzurechnen
    pub fn wert(&self, kanal: usize) -> f64 {
        self.z[kanal].iter().zip(&self.k).filter(|(_, k)| k.anteil > 0.0).fold(0.0, |m, (z, _)| m.max(z.s))
    }

    pub fn zuruecksetzen(&mut self) {
        self.z = [[Zustand::default(); FOLGER]; 2];
    }

    #[inline]
    pub fn ruht(&self) -> bool {
        self.z.iter().all(|ch| ch.iter().all(|z| z.s == 0.0 && z.vor == 0.0 && z.rest == 0.0 && z.vorrat == 0.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FS: f64 = 48_000.0;

    fn ein_folger(an_ms: f64, ab_ms: f64, halt_ms: f64) -> HuellProfil {
        let f = Folger { anteil: 1.0, an: [an_ms, 0.0, 1.0], ab: [ab_ms, 0.0, 1.0], halt: [halt_ms, 0.0, 1.0], halt_lade_ms: 0.0, zweipolig: false };
        HuellProfil { folger: [f, Folger::AUS, Folger::AUS], mangel: 0.0, mangel_ms: 100.0, mittelt: false, attack_aus_ms: 0.0 }
    }

    /// `dauer_ms` lang 10 dB Anforderung, dann 0; liefert den Verlauf danach
    fn nach_burst(p: &HuellProfil, dauer_ms: f64, attack: f64, release: f64, lang_ms: f64) -> (f64, Vec<f64>) {
        let mut h = Huellstufe::neu();
        h.einstellen(p, attack, release, FS);
        let mut ende = 0.0;
        for _ in 0..(dauer_ms * 48.0) as usize {
            ende = h.schritt(0, 10.0);
        }
        (ende, (0..(lang_ms * 48.0) as usize).map(|_| h.schritt(0, 0.0)).collect())
    }

    #[test]
    fn laedt_mit_attack_haelt_und_faellt_mit_release() {
        let p = ein_folger(20.0, 100.0, 30.0);
        // nach einer Zeitkonstante 63 %
        let (ende, danach) = nach_burst(&p, 20.0, 0.0, 0.0, 400.0);
        assert!((ende - 6.32).abs() < 0.05, "nach 20 ms: {ende}");
        // 30 ms halten: unverändert
        assert_eq!(danach[(29.0 * 48.0) as usize], ende);
        // 100 ms nach dem Ende der Haltezeit: 1/e davon
        let wert = danach[((30.0 + 100.0) * 48.0) as usize];
        assert!((wert / ende - (-1.0f64).exp()).abs() < 0.01, "Release: {wert} von {ende}");
        // nach langer Zeit genau 0
        let (_, lang) = nach_burst(&p, 20.0, 0.0, 0.0, 4000.0);
        assert_eq!(*lang.last().unwrap(), 0.0);
        // Attack 0: sofort am Ziel, nie darüber
        let p0 = ein_folger(0.0, 50.0, 0.0);
        let mut h = Huellstufe::neu();
        h.einstellen(&p0, 0.0, 0.0, FS);
        assert_eq!(h.schritt(0, 7.5), 7.5);
        assert_eq!(h.schritt(1, 0.0), 0.0, "Kanäle sind getrennt");
        assert_eq!(h.wert(0), 7.5);
    }

    #[test]
    fn regler_stellen_die_zeiten_und_der_mangel_haengt_am_release() {
        let f = Folger { anteil: 1.0, an: [0.0, 0.3, 1.0], ab: [17.5, 0.33, 1.0], halt: [0.0, 0.0, 1.0], halt_lade_ms: 0.0, zweipolig: false };
        let p = HuellProfil { folger: [f, Folger::AUS, Folger::AUS], mangel: 0.2, mangel_ms: 215.0, mittelt: false, attack_aus_ms: 0.0 };
        // Attack 275 ms → tau 82,5 ms: nach 82,5 ms 63 % des erreichbaren Anteils
        let anteil_400 = 1.0 - 0.2 / (1.0 + 400.0 / 215.0);
        let (ende, _) = nach_burst(&p, 82.5, 275.0, 400.0, 1.0);
        assert!((ende - 10.0 * anteil_400 * 0.632).abs() < 0.05, "{ende}");
        // lange Begrenzung: der Anteil selbst, kürzeres Release nimmt weniger
        let (voll_400, _) = nach_burst(&p, 3000.0, 275.0, 400.0, 1.0);
        let (voll_0, _) = nach_burst(&p, 3000.0, 275.0, 0.0, 1.0);
        assert!((voll_400 - 10.0 * anteil_400).abs() < 0.01 && (voll_0 - 8.0).abs() < 0.01, "{voll_400} {voll_0}");
        // Release-Zeit: 17,5 + 0,33 · 400 = 149,5 ms
        let (ende, danach) = nach_burst(&p, 3000.0, 275.0, 400.0, 400.0);
        let wert = danach[(149.5 * 48.0) as usize];
        assert!((wert / ende - (-1.0f64).exp()).abs() < 0.01);
    }

    #[test]
    fn maximum_der_folger_gibt_ein_release_das_vom_programm_abhaengt() {
        let schnell = Folger { anteil: 1.0, an: [1.0, 0.0, 1.0], ab: [10.0, 0.0, 1.0], halt: [0.0, 0.0, 1.0], halt_lade_ms: 0.0, zweipolig: false };
        let langsam = Folger { anteil: 1.0, an: [200.0, 0.0, 1.0], ab: [400.0, 0.0, 1.0], halt: [0.0, 0.0, 1.0], halt_lade_ms: 0.0, zweipolig: false };
        let p = HuellProfil { folger: [schnell, langsam, Folger::AUS], mangel: 0.0, mangel_ms: 100.0, mittelt: false, attack_aus_ms: 0.0 };
        let zeit_bis_halb = |dauer: f64| {
            let (ende, danach) = nach_burst(&p, dauer, 0.0, 0.0, 3000.0);
            danach.iter().position(|v| *v < ende / 2.0).unwrap() as f64 / 48.0
        };
        let kurz = zeit_bis_halb(10.0);
        let lang = zeit_bis_halb(2000.0);
        assert!(kurz < 10.0, "nach kurzer Spitze: {kurz} ms");
        assert!(lang > 200.0, "nach langer Begrenzung: {lang} ms");
        // nie ein Sprung nach oben im Release
        let (_, danach) = nach_burst(&p, 300.0, 0.0, 0.0, 2000.0);
        assert!(danach.windows(2).all(|w| w[1] <= w[0] + 1e-12));
    }

    #[test]
    fn haltezeit_waechst_mit_der_dauer_der_begrenzung() {
        let mut p = ein_folger(0.0, 50.0, 200.0);
        p.folger[0].halt_lade_ms = 100.0;
        let halt = |dauer: f64| {
            let (ende, danach) = nach_burst(&p, dauer, 0.0, 0.0, 1000.0);
            danach.iter().position(|v| *v < ende - 1e-9).unwrap() as f64 / 48.0
        };
        assert!((halt(10.0) - 20.0).abs() < 2.0, "nach 10 ms: {} ms", halt(10.0));
        assert!((halt(50.0) - 100.0).abs() < 3.0, "nach 50 ms: {} ms", halt(50.0));
        assert!((halt(500.0) - 200.0).abs() < 3.0, "nach 500 ms: {} ms", halt(500.0));
    }

    #[test]
    fn zweipolig_steigt_der_folger_in_s_form() {
        // zwei Pole von je 20 ms: nach 10 ms erst 9 % (ein Pol: 39 %), nach 100 ms 96 %
        let mut p = ein_folger(20.0, 100.0, 0.0);
        let (ein_pol, _) = nach_burst(&p, 10.0, 0.0, 0.0, 1.0);
        p.folger[0] = p.folger[0].zweipolig();
        let (kurz, _) = nach_burst(&p, 10.0, 0.0, 0.0, 1.0);
        let (lang, danach) = nach_burst(&p, 100.0, 0.0, 0.0, 400.0);
        assert!((ein_pol - 3.93).abs() < 0.05 && (kurz - 0.90).abs() < 0.05, "nach 10 ms: ein Pol {ein_pol}, zwei Pole {kurz}");
        assert!((lang - 9.60).abs() < 0.05, "nach 100 ms: {lang}");
        // das Release beginnt beim erreichten Stand und fällt ohne Sprung
        assert!(danach[0] <= lang && danach.windows(2).all(|w| w[1] <= w[0] + 1e-12));
        // eine Anforderung, die jede vierte Probe aussetzt (6-kHz-Ton ohne gehaltene Anforderung),
        // lädt mit Haltezeit fast so weit wie eine stetige; ohne den Stand des ersten Pols zu
        // behalten, käme der Folger nicht vom Fleck
        let mut q = p;
        q.folger[0].halt = [5.0, 0.0, 1.0];
        let mut h = Huellstufe::neu();
        h.einstellen(&q, 0.0, 0.0, FS);
        let mut ende = 0.0;
        for n in 0..4800 {
            ende = h.schritt(0, if n % 4 == 3 { 0.0 } else { 10.0 });
        }
        assert!(ende > 8.5 && ende < lang, "mit Lücken: {ende} dB nach 100 ms (stetig {lang})");
        assert!((danach[(100.0 * 48.0) as usize] / lang - (-1.0f64).exp()).abs() < 0.01);
        // ein neuer Anstieg aus dem Release beginnt beim Stand, nicht bei null
        let mut h = Huellstufe::neu();
        h.einstellen(&p, 0.0, 0.0, FS);
        for _ in 0..9600 {
            h.schritt(0, 10.0);
        }
        for _ in 0..480 {
            h.schritt(0, 0.0);
        }
        let stand = h.wert(0);
        let weiter = h.schritt(0, 10.0);
        assert!(weiter >= stand && weiter < stand + 0.01, "{stand} → {weiter}");
    }

    #[test]
    fn langer_attack_blendet_die_stufe_aus() {
        let mut p = ein_folger(10.0, 100.0, 0.0);
        p.attack_aus_ms = 650.0;
        assert!((p.attack_anteil(275.0) - 1.0).abs() < 0.002 && (p.attack_anteil(650.0) - 0.5).abs() < 1e-12 && p.attack_anteil(2000.0) < 0.001);
        let (voll, _) = nach_burst(&p, 1000.0, 275.0, 0.0, 1.0);
        let (aus, _) = nach_burst(&p, 1000.0, 2000.0, 0.0, 1.0);
        assert!(voll > 9.9 && aus < 0.01, "Attack 275 ms: {voll}, 2 s: {aus}");
        // ohne die Angabe hängt der Anteil nicht am Attack
        p.attack_aus_ms = 0.0;
        assert_eq!(p.attack_anteil(10_000.0), 1.0);
    }

    #[test]
    fn mittelnd_steht_die_stufe_beim_mittel_der_anforderung() {
        // Anforderung wechselt alle 5 ms zwischen 4 und 12 dB (wie die Halbwellen eines tiefen Tons)
        let lauf = |mittelt: bool| {
            let mut p = ein_folger(50.0, 200.0, 100.0);
            p.mittelt = mittelt;
            let mut h = Huellstufe::neu();
            h.einstellen(&p, 0.0, 0.0, FS);
            let mut letzte = Vec::new();
            for n in 0..96_000usize {
                let v = if (n / 240) % 2 == 0 { 12.0 } else { 4.0 };
                let s = h.schritt(0, v);
                if n >= 91_200 {
                    letzte.push(s);
                }
            }
            (letzte.iter().sum::<f64>() / letzte.len() as f64, h)
        };
        let (spitze, _) = lauf(false);
        let (mittel, mut h) = lauf(true);
        assert!(spitze > 11.5, "ohne Mitteln hält der Folger die Spitze: {spitze}");
        assert!((mittel - 8.0).abs() < 0.3, "mit Mitteln das Mittel: {mittel}");
        // ist die Anforderung ganz weg, gelten Haltezeit und Release wie sonst
        let start = h.schritt(0, 0.0);
        let mut nach_halt = start;
        for _ in 0..(90.0 * 48.0) as usize {
            nach_halt = h.schritt(0, 0.0);
        }
        assert_eq!(nach_halt, start, "Haltezeit");
        for _ in 0..(210.0 * 48.0) as usize {
            nach_halt = h.schritt(0, 0.0);
        }
        assert!((nach_halt / start - (-1.0f64).exp()).abs() < 0.02, "Release nach der Haltezeit: {nach_halt} von {start}");
    }
}
