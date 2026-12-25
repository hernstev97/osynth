//! Audioclips entlang der Tempo-Karte (OSY-23) und mit Varispeed (OSY-22).
//!
//! Ein Audioclip mit „folgt Tempo“ wird so gedehnt, dass sein Inhalt an jedem Schlag stimmt:
//! Der Inhalt hängt nur am Originaltempo (`quell_tempo`), die Zeit an der Tempo-Karte.
//!
//! * Bleibt das Tempo über den ganzen Clip gleich, spielt er wie vor OSY-23 aus einer Fassung
//!   mit festem Zeitfaktor (derselbe Render-Schlüssel, bitgleich).
//! * Liegt ein Tempowechsel oder eine Rampe im Clip, wird er in **Stücke** geteilt: je
//!   Loop-Durchgang eins. Stücke mit festem Tempo nehmen die Fassung mit festem Zeitfaktor;
//!   ein Stück, in dem sich das Tempo ändert, bekommt eine eigene Fassung, die **in einem Zug**
//!   entlang der Karte gedehnt ist ([`Warp`], gerechnet in `samples.rs` über dieselbe
//!   Abbildung wie Flex). Ein Clip ohne Loop ist ein einziges Stück, also ohne Naht.
//! * Clips ohne „folgt Tempo“ laufen in Echtzeit; ihr Inhalt je Schlag ändert sich mit dem
//!   Tempo, gedehnt wird nichts.
//!
//! Der Audio-Thread spielt weiter nur fertige Puffer ab.
use crate::clips::{Gerendert, KANTENBLENDE_S, RtAudioClip, UeberIndex, ueberblendung_mit};
use crate::samples::RenderSchluessel;
use osynth_modell::{AudioClip, Clip, Inhalt, Projekt, Spur, TempoStueck, Zeitkarte};
use std::collections::HashSet;
use std::sync::Arc;

/// Holt die fertige Fassung zu einem Render-Schlüssel (oder stößt das Rendern an).
pub(crate) type Holen<'a> = dyn FnMut(&AudioClip, &RenderSchluessel) -> Option<Arc<Gerendert>> + 'a;

/// Varispeed (OSY-22), wie die Engine es braucht.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub(crate) enum Tempolauf {
    /// aus, oder der Kern macht es selbst (Bandmaschine: der Ausgang wird umgerechnet)
    #[default]
    Normal,
    /// „Nur Geschwindigkeit“: Tempo mal Faktor, Tonhöhe bleibt
    Tempo(f64),
    /// „Varispeed und MIDI“: Audioclips wie ein Band (Tempo und Tonhöhe), Noten um ganze
    /// Halbtöne versetzt
    Band(f64),
}

/// Worauf sich Clip-Listen und Renderaufträge beziehen: die Tempo-Karte, die gerade gilt.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Bezug {
    /// Karte, nach der abgespielt wird (mit Varispeed schon mal Faktor)
    pub karte: Zeitkarte,
    pub lauf: Tempolauf,
}

impl Bezug {
    #[allow(dead_code)] // Tests und der Aufruf mit festem Tempo
    pub fn fest(tempo: f64) -> Bezug {
        Bezug { karte: Zeitkarte::fest(tempo, Default::default()), lauf: Tempolauf::Normal }
    }

    pub fn aus(p: &Projekt, lauf: Tempolauf) -> Bezug {
        let karte = p.zeitkarte();
        match lauf {
            Tempolauf::Normal => Bezug { karte, lauf },
            Tempolauf::Tempo(v) | Tempolauf::Band(v) => Bezug { karte: karte.skaliert(v), lauf },
        }
    }

    fn band(&self) -> Option<f64> {
        match self.lauf {
            Tempolauf::Band(v) => Some(v),
            _ => None,
        }
    }

    /// Tonhöhe einer Note („Varispeed und MIDI“: um ganze Halbtöne versetzt wie in Logic).
    pub fn tonhoehe(&self, t: u8) -> u8 {
        match self.band() {
            Some(v) => (t as i32 + (12.0 * v.log2()).round() as i32).clamp(0, 127) as u8,
            None => t,
        }
    }

    /// Zeitfaktor, den die Dehnung eines Clips beim Tempo `tempo` der Karte leisten muss.
    /// Folgt der Clip: Originaltempo / Projekttempo wie bisher (das Band-Tempo kommt danach
    /// durch Umrechnen dazu). Folgt er nicht: 1, bei „Nur Geschwindigkeit“ 1 / Faktor.
    fn zeitfaktor(&self, a: &AudioClip, tempo: f64) -> f64 {
        let projekt_tempo = match self.band() {
            Some(v) => tempo / v,
            None => tempo,
        };
        match (a.folgt(), self.lauf) {
            (Some(_), _) => a.zeitfaktor(projekt_tempo),
            (None, Tempolauf::Tempo(v)) => 1.0 / v,
            (None, _) => 1.0,
        }
    }
}

/// Lage des Inhalts in einer Fassung, die entlang der Tempo-Karte gedehnt ist.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Warp {
    /// Schlag, an dem der Inhalt bei 0 s steht (Anfang des Puffers)
    pub b0: f64,
    /// Originaltempo des Clips
    pub qt: f64,
    /// Karte ab `b0`, lückenlos; dahinter läuft sie mit dem letzten Tempo weiter
    pub stuecke: Vec<TempoStueck>,
}

impl Warp {
    /// Sekunden ab `b0` bis zum Schlag `b`.
    pub fn zeit(&self, b: f64) -> f64 {
        let Some(erstes) = self.stuecke.first() else { return (b - self.b0) * 60.0 / self.qt };
        if b <= erstes.von {
            return (b - erstes.von) * 60.0 / erstes.bpm_von;
        }
        let i = self.stuecke.partition_point(|s| s.von <= b).max(1) - 1;
        let s = &self.stuecke[i];
        if b <= s.bis {
            s.sek_von + s.sekunden_bis(b)
        } else {
            s.sek_von + s.sekunden_bis(s.bis) + (b - s.bis) * 60.0 / s.bpm_bis
        }
    }

    /// Schlag, an dem der Inhalt bei `inhalt_s` steht.
    pub fn schlag(&self, inhalt_s: f64) -> f64 {
        self.b0 + inhalt_s * self.qt / 60.0
    }

    /// Sekunden im Puffer, an denen der Inhalt `inhalt_s` liegt.
    pub fn sekunden(&self, inhalt_s: f64) -> f64 {
        self.zeit(self.schlag(inhalt_s))
    }

    /// Stützpunkte `(Inhalt in Sekunden, Puffer in Sekunden)` bis `inhalt_ende`: an jeder
    /// Grenze der Karte, Rampen in Schritten von 1/32 Schlag (Fehler der Geraden dazwischen
    /// unter 0,05 ms auch bei steilen Rampen).
    pub fn stuetzen(&self, inhalt_ende: f64) -> Vec<(f64, f64)> {
        const SCHRITT: f64 = 1.0 / 32.0;
        let mut v = Vec::new();
        let b_ende = self.schlag(inhalt_ende);
        for s in &self.stuecke {
            let mut lagen = vec![s.von];
            if s.ist_rampe() {
                let n = (((s.bis - s.von) / SCHRITT).ceil() as usize).clamp(1, 1 << 16);
                lagen.extend((1..n).map(|i| s.von + (s.bis - s.von) * i as f64 / n as f64));
            }
            lagen.push(s.bis);
            for b in lagen {
                if b > self.b0 && b < b_ende {
                    v.push(((b - self.b0) * 60.0 / self.qt, self.zeit(b)));
                }
            }
        }
        // Grenzen zwischen zwei Stücken nur einmal
        v.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-12);
        v
    }
}

/// Bis zu welchem Schlag eine Fassung entlang der Karte reicht: aufgerundet, damit sie beim
/// Ziehen am Clipende nicht bei jedem Schritt neu gerechnet wird.
fn karten_ende(schlag: f64) -> f64 {
    (schlag / 4.0).ceil() * 4.0
}

/// Kürzestes Stück in Schlägen; kleinere Reste fallen weg.
const MIN_STUECK: f64 = 1e-9;

/// Ein Stück eines Clips, das ohne Sprung im Inhalt aus einer Fassung spielt.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stueck {
    /// Schläge, absolut
    pub start: f64,
    pub ende: f64,
    pub schluessel: RenderSchluessel,
    /// Inhalt (Sekunden) am Schlag `anker`
    pub inhalt_s: f64,
    /// `start`, oder bei einem Loop mit festem Tempo der Anfang des ersten Durchgangs
    pub anker: f64,
    /// Loop über mehrere Durchgänge mit festem Tempo: Länge eines Durchgangs, sonst 0
    pub schleife: f64,
    pub wiederholen: bool,
}

/// Was ein Clip zum Abspielen braucht.
pub(crate) struct Plan {
    /// Überblendung in Schlägen vorne und hinten
    pub vor: f64,
    pub nach: f64,
    pub stuecke: Vec<Stueck>,
}

/// Einen Audioclip mit „folgt Tempo“, in dem sich das Tempo ändert, in Stücke teilen.
/// `vor`/`nach` = gewünschte Überblendung, `dauer` = Länge des Samples in Sekunden (Original).
fn plan(c: &Clip, a: &AudioClip, qt: f64, bz: &Bezug, rate: u32, wunsch: (f64, f64), dauer: Option<f64>) -> Plan {
    let qt = if qt.is_finite() && qt > 0.0 { qt } else { 120.0 };
    let schleife = c.loop_werte();
    let anker = c.position - schleife.map(|s| s.versatz).unwrap_or(0.0);
    let versatz_s = if a.versatz_s.is_finite() { a.versatz_s.max(0.0) } else { 0.0 };
    let je_schlag = 60.0 / qt;
    // Länge des Inhalts (Sekunden wie `versatz_s`), sobald das Sample bekannt ist
    let inhalt_dauer = dauer
        .filter(|d| d.is_finite() && *d > 0.0)
        .map(|d| a.flex_ziel(d))
        .filter(|d| d.is_finite() && *d > 0.0);
    let (mut vor, mut nach) = wunsch;
    if schleife.is_none() {
        vor = vor.min(versatz_s / je_schlag).min(c.position.max(0.0));
        if let Some(d) = inhalt_dauer
            && !a.wiederholen
        {
            nach = nach.min(((d - versatz_s) / je_schlag - c.laenge).max(0.0));
        }
    }
    let (vor, nach) = (vor.max(0.0), nach.max(0.0));
    let mut stuecke: Vec<Stueck> = Vec::new();
    let max_stuecke = osynth_modell::MAX_LOOP_ABSCHNITTE as usize;
    let fest = |von: f64, bis: f64, inhalt_s: f64, ank: f64, schl: f64, tempo: f64| Stueck {
        start: von,
        ende: bis,
        schluessel: RenderSchluessel::fest(a, bz.zeitfaktor(a, tempo), bz.band(), rate),
        inhalt_s,
        anker: ank,
        schleife: schl,
        wiederholen: a.wiederholen,
    };
    let abschnitte: Vec<_> = c.abschnitte().collect();
    let letzter = abschnitte.len().saturating_sub(1);
    for (i, ab) in abschnitte.iter().enumerate() {
        if stuecke.len() >= max_stuecke {
            break;
        }
        // Stück in Schlägen, vorne und hinten um die Überblendung verlängert
        let sa = c.position + ab.anfang - if i == 0 && schleife.is_none() { vor } else { 0.0 };
        let se = c.position + ab.ende + if i == letzter { nach } else { 0.0 };
        if !sa.is_finite() || !se.is_finite() || !(se > sa) {
            continue;
        }
        // Schlag, an dem dieser Durchgang den Inhalt `versatz_s` hat
        let ps = c.position + ab.anfang - ab.inhalt;
        if let Some(tempo) = bz.karte.tempo_im_bereich(sa, se) {
            // festes Tempo: Durchgänge hintereinander mit demselben Tempo zu einem Loop legen
            if let Some(l) = schleife
                && let Some(v) = stuecke.last_mut()
                && v.schleife > 0.0
                && (v.ende - sa).abs() < MIN_STUECK
                && v.schluessel == RenderSchluessel::fest(a, bz.zeitfaktor(a, tempo), bz.band(), rate)
                && l.laenge == v.schleife
            {
                v.ende = se;
                continue;
            }
            match schleife {
                Some(l) => stuecke.push(fest(sa, se, versatz_s, anker, l.laenge, tempo)),
                None => stuecke.push(fest(sa, se, versatz_s + (sa - ps) * je_schlag, sa, 0.0, tempo)),
            }
            continue;
        }
        // Tempo ändert sich im Durchgang. Mit „Wiederholen“ zusätzlich dort teilen, wo das
        // Sample von vorn beginnt (jede Wiederholung liegt an einer anderen Stelle der Karte).
        let mut von = sa;
        while von < se - MIN_STUECK && stuecke.len() < max_stuecke {
            let inhalt = versatz_s + (von - ps) * je_schlag;
            let (inhalt, bis) = match inhalt_dauer {
                Some(d) if a.wiederholen && d > 0.001 => {
                    let runde = (inhalt / d + 1e-9).floor();
                    let naechste = ps + ((runde + 1.0) * d - versatz_s) / je_schlag;
                    (inhalt - runde * d, naechste.min(se).max(von + MIN_STUECK))
                }
                _ => (inhalt, se),
            };
            if !(bis > von) || !bis.is_finite() {
                break;
            }
            if let Some(tempo) = bz.karte.tempo_im_bereich(von, bis) {
                let mut s = fest(von, bis, inhalt, von, 0.0, tempo);
                s.wiederholen = false;
                stuecke.push(s);
            } else {
                let b0 = von - inhalt / je_schlag;
                let karte = bz.karte.ausschnitt(b0, karten_ende(bis).max(b0));
                stuecke.push(Stueck {
                    start: von,
                    ende: bis,
                    schluessel: RenderSchluessel::karte(a, b0, qt, &karte, bz.band(), rate),
                    inhalt_s: inhalt,
                    anker: von,
                    schleife: 0.0,
                    wiederholen: false,
                });
            }
            von = bis;
        }
    }
    Plan { vor, nach, stuecke }
}

/// Festes Tempo über den ganzen Clip? Dann spielt er wie vor OSY-23.
fn festes_tempo(c: &Clip, a: &AudioClip, bz: &Bezug) -> Option<f64> {
    if a.folgt().is_none() {
        // läuft in Echtzeit: nichts hängt am Tempo außer den Grenzen in Schlägen
        return Some(bz.karte.tempo_bei(c.position.max(0.0)));
    }
    let anker = c.position - c.loop_werte().map(|s| s.versatz).unwrap_or(0.0);
    let von = anker.min(c.position - a.ueber_anfang.max(0.0));
    bz.karte.tempo_im_bereich(von, c.position + c.laenge + a.ueber_ende.max(0.0))
}

/// Alle Render-Schlüssel, die ein Clip braucht, direkt in `aus` eintragen (ohne Zwischen-`Vec`,
/// mit vorberechnetem/träge gebautem O(log C)-`UeberIndex` je Spur).
#[allow(clippy::too_many_arguments)]
pub(crate) fn schluessel_eintragen<'a>(
    spur: &'a Spur,
    c: &Clip,
    a: &AudioClip,
    bz: &Bezug,
    rate: u32,
    dauer: Option<f64>,
    ueber: &mut Option<UeberIndex<'a>>,
    aus: &mut HashSet<RenderSchluessel>,
) {
    if let Some(tempo) = festes_tempo(c, a, bz) {
        aus.insert(RenderSchluessel::fest(a, bz.zeitfaktor(a, tempo), bz.band(), rate));
        return;
    }
    let qt = a.folgt().unwrap_or(120.0);
    let idx = ueber.get_or_insert_with(|| UeberIndex::neu(spur));
    for s in plan(c, a, qt, bz, rate, idx.wunsch(c, a), dauer).stuecke {
        aus.insert(s.schluessel);
    }
}

/// Alle Render-Schlüssel, die ein Clip braucht (Tests). Dieselbe Rechnung wie in [`audio`].
#[cfg(test)]
pub(crate) fn schluessel(spur: &Spur, c: &Clip, a: &AudioClip, bz: &Bezug, rate: u32, dauer: Option<f64>) -> Vec<RenderSchluessel> {
    if let Some(tempo) = festes_tempo(c, a, bz) {
        return vec![RenderSchluessel::fest(a, bz.zeitfaktor(a, tempo), bz.band(), rate)];
    }
    let qt = a.folgt().unwrap_or(120.0);
    let ueber = UeberIndex::neu(spur);
    plan(c, a, qt, bz, rate, ueber.wunsch(c, a), dauer).stuecke.into_iter().map(|s| s.schluessel).collect()
}

/// Einen Audioclip für den Audio-Thread übersetzen und an `aus` hängen.
#[allow(clippy::too_many_arguments)]
pub(crate) fn audio(
    ueber: &UeberIndex<'_>,
    c: &Clip,
    a: &AudioClip,
    bz: &Bezug,
    abtastrate: u32,
    holen: &mut Holen,
    dauer: &dyn Fn(&Inhalt) -> Option<f64>,
    aus: &mut Vec<RtAudioClip>,
) {
    let ende = c.position + c.laenge;
    let pegel = osynth_modell::db_zu_faktor(a.pegel_db) as f32;
    let kante = if a.ohne_kantenblende { 0.0 } else { KANTENBLENDE_S * abtastrate as f64 };
    if let Some(tempo) = festes_tempo(c, a, bz) {
        // wie vor OSY-23 (dieselbe Rechnung, damit Projekte ohne Tempowechsel bitgleich klingen)
        let schleife = c.loop_werte();
        let soll = bz.zeitfaktor(a, tempo);
        let schluessel = RenderSchluessel::fest(a, soll, bz.band(), abtastrate);
        let daten = holen(a, &schluessel);
        // Versatz passend zur Fassung, die wirklich spielt (bei Tempowechsel vorerst die alte)
        let mut versatz = match daten.as_deref() {
            Some(d) => d.frame_bei(a.versatz_s.max(0.0), abtastrate),
            None => a.versatz_s.max(0.0) * soll * abtastrate as f64 / bz.band().unwrap_or(1.0),
        }
        .round() as usize;
        // Überblendung (OSY-54): über die Clipgrenze hinaus lesen, nur an einem direkt
        // angrenzenden Audioclip; vorne nur so weit, wie das Sample Ton hat
        let spb = 60.0 / tempo.max(1.0) * abtastrate as f64;
        let (vor, nach) = ueberblendung_mit(ueber, c, a, versatz, spb, daten.as_deref());
        if c.schleife.is_none() {
            versatz -= (vor * spb).round() as usize;
        }
        aus.push(RtAudioClip {
            start: c.position - vor,
            ende: ende + nach,
            daten,
            versatz,
            wiederholen: a.wiederholen,
            pegel,
            ein: a.einblenden.max(0.0) + vor,
            aus: a.ausblenden.max(0.0) + nach,
            ein_exp: osynth_modell::blende_exponent(a.einblenden_biegung),
            aus_exp: osynth_modell::blende_exponent(a.ausblenden_biegung),
            kante,
            schleife: schleife.map(|s| s.laenge).unwrap_or(0.0),
            schleife_anker: c.position - schleife.map(|s| s.versatz).unwrap_or(0.0),
            kopf: c.position - vor,
            fuss: ende + nach,
        });
        return;
    }
    let Some(qt) = a.folgt() else { return };
    let p = plan(c, a, qt, bz, abtastrate, ueber.wunsch(c, a), dauer(&a.sample.inhalt));
    for s in p.stuecke {
        let daten = holen(a, &s.schluessel);
        let versatz = match daten.as_deref() {
            Some(d) => d.frame_bei(s.inhalt_s, abtastrate).round().max(0.0) as usize,
            None => 0,
        };
        aus.push(RtAudioClip {
            start: s.start,
            ende: s.ende,
            daten,
            versatz,
            wiederholen: s.wiederholen,
            pegel,
            ein: a.einblenden.max(0.0) + p.vor,
            aus: a.ausblenden.max(0.0) + p.nach,
            ein_exp: osynth_modell::blende_exponent(a.einblenden_biegung),
            aus_exp: osynth_modell::blende_exponent(a.ausblenden_biegung),
            kante,
            schleife: s.schleife,
            schleife_anker: s.anker,
            kopf: c.position - p.vor,
            fuss: ende + p.nach,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use osynth_modell::{ClipInhalt, SampleVerweis, Schleife, SpurArt, Taktart, TempoPunkt};

    fn tp(schlag: f64, bpm: f64, rampe: bool) -> TempoPunkt {
        TempoPunkt { schlag, bpm, rampe }
    }

    fn projekt(position: f64, laenge: f64, schleife: Option<f64>) -> Projekt {
        let mut p = Projekt::neu("T", 120.0);
        let mut a = AudioClip::neu(SampleVerweis { datei: "x.wav".into(), inhalt: Inhalt::von_bytes(b"x"), bytes: 1 });
        a.quell_tempo = Some(120.0);
        let c = p.spur_hinzufuegen("A", SpurArt::Audio).clip_hinzufuegen("C", position, laenge, ClipInhalt::Audio(a));
        c.schleife = schleife.map(|l| Schleife { laenge: l, versatz: 0.0 });
        p
    }

    fn stuecke(p: &Projekt, dauer: Option<f64>) -> Vec<Stueck> {
        let bz = Bezug::aus(p, Tempolauf::Normal);
        let c = &p.spuren[0].clips[0];
        let ClipInhalt::Audio(a) = &c.inhalt else { unreachable!() };
        plan(c, a, 120.0, &bz, 48000, (0.0, 0.0), dauer).stuecke
    }

    #[test]
    fn warp_lage() {
        // Inhalt 0 bei Schlag 2; Karte 120 bis Schlag 4, dann 60
        let k = Zeitkarte::neu(120.0, Taktart::default(), &[tp(4.0, 60.0, false)], &[]);
        let w = Warp { b0: 2.0, qt: 120.0, stuecke: k.ausschnitt(2.0, 8.0) };
        assert_eq!(w.sekunden(0.0), 0.0);
        assert_eq!(w.sekunden(1.0), 1.0, "bis Schlag 4 unverändert");
        assert_eq!(w.sekunden(2.0), 3.0, "danach halbes Tempo: doppelt so lang");
        assert_eq!(w.sekunden(4.0), 7.0, "hinter dem Ausschnitt mit dem letzten Tempo weiter");
        assert_eq!(w.sekunden(-0.5), -0.5, "vor dem Anfang mit dem ersten Tempo");
        assert_eq!(w.stuetzen(10.0), vec![(1.0, 1.0), (3.0, 5.0)]);
        // Rampe: Stützpunkte dicht genug
        let k = Zeitkarte::neu(120.0, Taktart::default(), &[tp(4.0, 60.0, true)], &[]);
        let w = Warp { b0: 0.0, qt: 120.0, stuecke: k.ausschnitt(0.0, 8.0) };
        let st = w.stuetzen(10.0);
        assert!(st.len() >= 128, "{}", st.len());
        for i in 0..800 {
            let inhalt = i as f64 * 0.005;
            let j = st.partition_point(|p| p.0 <= inhalt);
            let (a, b) = (if j == 0 { (0.0, 0.0) } else { st[j - 1] }, st.get(j).copied().unwrap_or((4.0, w.sekunden(4.0))));
            let gerade = a.1 + (inhalt - a.0) * (b.1 - a.1) / (b.0 - a.0);
            assert!((gerade - w.sekunden(inhalt)).abs() < 5e-5, "Inhalt {inhalt}");
        }
    }

    #[test]
    fn ohne_wechsel_ein_schluessel_wie_bisher() {
        let p = projekt(4.0, 8.0, None);
        let bz = Bezug::aus(&p, Tempolauf::Normal);
        let c = &p.spuren[0].clips[0];
        let ClipInhalt::Audio(a) = &c.inhalt else { unreachable!() };
        assert_eq!(schluessel(&p.spuren[0], c, a, &bz, 48000, None), vec![RenderSchluessel::neu(a, 120.0, 48000)]);
        // ein Wechsel hinter dem Clip ändert nichts
        let mut q = p.clone();
        q.tempo_punkte = vec![tp(12.0, 90.0, false)];
        let bz = Bezug::aus(&q, Tempolauf::Normal);
        assert_eq!(schluessel(&q.spuren[0], c, a, &bz, 48000, None), vec![RenderSchluessel::neu(a, 120.0, 48000)]);
        // ein Wechsel davor: festes Tempo 90
        q.tempo_punkte = vec![tp(4.0, 90.0, false)];
        let bz = Bezug::aus(&q, Tempolauf::Normal);
        assert_eq!(schluessel(&q.spuren[0], c, a, &bz, 48000, None), vec![RenderSchluessel::neu(a, 90.0, 48000)]);
    }

    #[test]
    fn wechsel_im_clip_ein_stueck_entlang_der_karte() {
        let mut p = projekt(4.0, 8.0, None);
        p.tempo_punkte = vec![tp(8.0, 60.0, false)];
        let s = stuecke(&p, None);
        assert_eq!(s.len(), 1);
        assert_eq!((s[0].start, s[0].ende, s[0].inhalt_s), (4.0, 12.0, 0.0));
        let w = s[0].schluessel.warp().expect("entlang der Karte");
        assert_eq!((w.b0, w.qt), (4.0, 120.0));
        assert_eq!(w.sekunden(2.0), 2.0);
        assert_eq!(w.sekunden(3.0), 4.0);
        // Punkt weit hinter dem Clip: derselbe Schlüssel (kein neues Rendern)
        let mut q = p.clone();
        q.tempo_punkte.push(tp(64.0, 200.0, false));
        assert_eq!(stuecke(&q, None)[0].schluessel, s[0].schluessel);
    }

    #[test]
    fn loop_ueber_einen_wechsel() {
        // 2-Schläge-Loop von Schlag 0 bis 12; Tempowechsel bei Schlag 5 (mitten im 3. Durchgang)
        let mut p = projekt(0.0, 12.0, Some(2.0));
        p.tempo_punkte = vec![tp(5.0, 90.0, false)];
        let s = stuecke(&p, None);
        assert_eq!(s.len(), 3, "{s:#?}");
        // Durchgänge 1 und 2 als Loop mit 120, Durchgang 3 entlang der Karte, 4 bis 6 als Loop mit 90
        assert_eq!((s[0].start, s[0].ende, s[0].schleife, s[0].anker), (0.0, 4.0, 2.0, 0.0));
        assert!(s[0].schluessel.warp().is_none());
        assert_eq!((s[1].start, s[1].ende, s[1].schleife), (4.0, 6.0, 0.0));
        assert!(s[1].schluessel.warp().is_some());
        assert_eq!((s[2].start, s[2].ende, s[2].schleife, s[2].anker), (6.0, 12.0, 2.0, 0.0));
        let ClipInhalt::Audio(a) = &p.spuren[0].clips[0].inhalt else { unreachable!() };
        assert_eq!(s[2].schluessel, RenderSchluessel::neu(a, 90.0, 48000));
    }

    #[test]
    fn wiederholen_ueber_einen_wechsel() {
        // Sample 1 s lang (2 Schläge bei 120), Clip 6 Schläge mit „Wiederholen“, Rampe über alles
        let mut p = projekt(0.0, 6.0, None);
        if let ClipInhalt::Audio(a) = &mut p.spuren[0].clips[0].inhalt {
            a.wiederholen = true;
        }
        p.tempo_punkte = vec![tp(8.0, 60.0, true)];
        let s = stuecke(&p, Some(1.0));
        assert_eq!(s.iter().map(|x| (x.start, x.ende, x.inhalt_s)).collect::<Vec<_>>(), vec![(0.0, 2.0, 0.0), (2.0, 4.0, 0.0), (4.0, 6.0, 0.0)]);
        assert!(s.iter().all(|x| x.schluessel.warp().is_some()));
        assert_ne!(s[0].schluessel, s[1].schluessel, "jede Wiederholung an ihrer Stelle der Karte");
        // ohne bekannte Länge: ein Stück, bis das Sample dekodiert ist
        assert_eq!(stuecke(&p, None).len(), 1);
    }

    #[test]
    fn varispeed_faktoren() {
        let p = projekt(0.0, 4.0, None);
        let ClipInhalt::Audio(a) = &p.spuren[0].clips[0].inhalt else { unreachable!() };
        let mut frei = a.clone();
        frei.folgt_tempo = false;
        let tempo = Bezug::aus(&p, Tempolauf::Tempo(1.25));
        assert_eq!(tempo.karte.tempo_anfang(), 150.0);
        assert!((tempo.zeitfaktor(a, 150.0) - 0.8).abs() < 1e-12);
        assert!((tempo.zeitfaktor(&frei, 150.0) - 0.8).abs() < 1e-12, "auch Clips ohne „folgt Tempo“ werden schneller");
        assert_eq!(tempo.tonhoehe(60), 60);
        let band = Bezug::aus(&p, Tempolauf::Band(2f64.powf(2.0 / 12.0)));
        assert_eq!(band.zeitfaktor(a, band.karte.tempo_anfang()), 1.0, "das Band-Tempo kommt durch Umrechnen");
        assert_eq!(band.zeitfaktor(&frei, 999.0), 1.0);
        assert_eq!(band.tonhoehe(60), 62);
        assert_eq!(band.tonhoehe(127), 127);
        let aus = Bezug::aus(&p, Tempolauf::Normal);
        assert_eq!(aus.zeitfaktor(a, 96.0), 1.25);
    }

    #[test]
    fn plan_endet_schnell_bei_ulp_kollaps_und_extremem_quell_tempo() {
        // Fall 1: ULP-Kollaps bei position = 1e9, quell_tempo = 1e-6 (vorher Endlosschleife!)
        let mut p1 = projekt(1e9, 100.0, None);
        if let ClipInhalt::Audio(a) = &mut p1.spuren[0].clips[0].inhalt {
            a.folgt_tempo = true;
            a.quell_tempo = Some(1e-6);
            a.wiederholen = true;
        }
        p1.tempo_punkte = vec![tp(1e9 + 50.0, 60.0, false)];
        let bz1 = Bezug::aus(&p1, Tempolauf::Normal);
        let c1 = &p1.spuren[0].clips[0];
        let ClipInhalt::Audio(a1) = &c1.inhalt else { unreachable!() };
        let t0 = std::time::Instant::now();
        let pl1 = plan(c1, a1, 1e-6, &bz1, 48_000, (0.0, 0.0), Some(1.0));
        assert!(t0.elapsed() < std::time::Duration::from_millis(50), "ULP-Kollaps dauerte {:?}", t0.elapsed());
        assert!(pl1.stuecke.len() <= osynth_modell::MAX_LOOP_ABSCHNITTE as usize);

        // Fall 2: 4 Milliarden Iterationen bei position = 0.0, laenge = 4.0, quell_tempo = 1e-12
        let mut p2 = projekt(0.0, 4.0, None);
        if let ClipInhalt::Audio(a) = &mut p2.spuren[0].clips[0].inhalt {
            a.folgt_tempo = true;
            a.quell_tempo = Some(1e-12);
            a.wiederholen = true;
        }
        p2.tempo_punkte = vec![tp(2.0, 60.0, false)];
        let bz2 = Bezug::aus(&p2, Tempolauf::Normal);
        let c2 = &p2.spuren[0].clips[0];
        let ClipInhalt::Audio(a2) = &c2.inhalt else { unreachable!() };
        let t1 = std::time::Instant::now();
        let pl2 = plan(c2, a2, 1e-12, &bz2, 48_000, (0.0, 0.0), Some(1.0));
        assert!(t1.elapsed() < std::time::Duration::from_millis(50), "Extrem-Loop dauerte {:?}", t1.elapsed());
        assert!(pl2.stuecke.len() <= osynth_modell::MAX_LOOP_ABSCHNITTE as usize);

        // Fall 3: ULP-Kollaps selbst bei gültig gekapptem TEMPO_MIN (5.0) an position = 1e15
        let mut p3 = projekt(1e15, 100.0, None);
        if let ClipInhalt::Audio(a) = &mut p3.spuren[0].clips[0].inhalt {
            a.folgt_tempo = true;
            a.quell_tempo = Some(osynth_modell::tempo::TEMPO_MIN);
            a.wiederholen = true;
        }
        p3.tempo_punkte = vec![tp(1e15 + 50.0, 60.0, false)];
        let bz3 = Bezug::aus(&p3, Tempolauf::Normal);
        let c3 = &p3.spuren[0].clips[0];
        let ClipInhalt::Audio(a3) = &c3.inhalt else { unreachable!() };
        let t2 = std::time::Instant::now();
        let pl3 = plan(c3, a3, osynth_modell::tempo::TEMPO_MIN, &bz3, 48_000, (0.0, 0.0), Some(0.002));
        assert!(t2.elapsed() < std::time::Duration::from_millis(50), "1e15-ULP dauerte {:?}", t2.elapsed());
        assert!(pl3.stuecke.len() <= osynth_modell::MAX_LOOP_ABSCHNITTE as usize);
    }
}
