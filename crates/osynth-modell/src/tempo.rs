//! Tempo-Karte und Taktartwechsel (OSY-23).
//!
//! `Projekt.tempo` und `Projekt.taktart` gelten am Songanfang. Dazu kommen
//! * **Tempopunkte** ([`TempoPunkt`]) in Schlägen: Ab dem Punkt gilt sein Tempo. Ohne `rampe`
//!   springt das Tempo am Punkt, mit `rampe` läuft es vom vorigen Punkt (oder vom Songanfang)
//!   **linear über die Schläge** auf den Wert des Punkts.
//! * **Taktartwechsel** ([`Taktwechsel`]) an Taktnummern: Ab diesem Takt gilt die neue Taktart.
//!   Ein Wechsel liegt damit immer auf einer Taktgrenze.
//!
//! Gerechnet wird über die [`Zeitkarte`], die man mit [`Projekt::zeitkarte`] bekommt:
//! Schlag ↔ Sekunde (über Rampen exakt integriert), Schlag ↔ Takt/Zählzeit/Teil/Tick, Tempo und
//! Taktart an einer Stelle. Vor Schlag 0 (Einzähler) gelten Tempo und Taktart des Songanfangs.
//!
//! ## Rampe
//! Zwischen zwei Punkten `(b₀, T₀)` und `(b₁, T₁)` ist `T(b) = T₀ + m·(b − b₀)` mit
//! `m = (T₁ − T₀)/(b₁ − b₀)`. Aus `dt = 60/T(b)·db` folgt
//! `t(b) = 60/m · ln(1 + m·(b − b₀)/T₀)` und umgekehrt `b(t) = b₀ + T₀·(e^(m·t/60) − 1)/m`.
use serde::{Deserialize, Serialize};

use crate::{AudioClip, Projekt, Taktart};

/// Kleinstes und größtes Tempo eines Tempopunkts (Logic: 5 bis 990).
pub const TEMPO_MIN: f64 = 5.0;
pub const TEMPO_MAX: f64 = 999.0;

/// Ticks pro Viertelnote (Logic) und pro Teil (Sechzehntel).
pub const TICKS_PRO_SCHLAG: i64 = 960;
pub const TICKS_PRO_TEIL: i64 = 240;

/// Tempo am Songanfang, wie es Engine und Oberfläche lesen: Unsinn im Modell wird 120.
pub fn tempo_gueltig(tempo: f64) -> f64 {
    if tempo.is_finite() && tempo > 1.0 { tempo.min(TEMPO_MAX) } else { 120.0 }
}

/// Taktart, wie Engine und Oberfläche sie lesen: Zähler mindestens 1, Nenner 0 wird 4.
pub fn taktart_gueltig(t: Taktart) -> Taktart {
    Taktart { zaehler: t.zaehler.max(1), nenner: if t.nenner == 0 { 4 } else { t.nenner } }
}

/// Nenner, die das Taktart-Feld anbietet.
pub const NENNER: [u8; 5] = [2, 4, 8, 16, 32];

fn nein(b: &bool) -> bool {
    !*b
}

/// Ein Punkt der Tempo-Spur.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TempoPunkt {
    /// Schläge ab Songanfang, größer als 0 (am Songanfang gilt `Projekt.tempo`)
    pub schlag: f64,
    /// Schläge pro Minute ab diesem Punkt
    pub bpm: f64,
    /// `true`: Das Tempo läuft vom vorigen Punkt linear auf diesen Wert. `false`: Es springt hier.
    #[serde(default, skip_serializing_if = "nein")]
    pub rampe: bool,
}

/// Ein Taktartwechsel: Ab Takt `takt` (1-basiert, mindestens 2) gilt `zaehler`/`nenner`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Taktwechsel {
    pub takt: u32,
    pub zaehler: u8,
    pub nenner: u8,
}

impl Taktwechsel {
    pub fn taktart(&self) -> Taktart {
        Taktart { zaehler: self.zaehler, nenner: self.nenner }
    }
}

/// Ein Takt im Song.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Takt {
    /// 1-basiert; vor Schlag 0 (Einzähler) 0, −1, …
    pub nummer: i64,
    /// Anfang in Schlägen
    pub anfang: f64,
    pub taktart: Taktart,
}

impl Takt {
    pub fn laenge(&self) -> f64 {
        self.taktart.schlaege_pro_takt()
    }

    pub fn ende(&self) -> f64 {
        self.anfang + self.laenge()
    }

    /// Länge einer Zählzeit in Schlägen (6/8 → 0,5).
    pub fn zaehlzeit(&self) -> f64 {
        4.0 / self.taktart.nenner.max(1) as f64
    }
}

/// Wer weiß, wo die Takte liegen: eine feste [`Taktart`] oder die [`Zeitkarte`]. Raster,
/// Lineal und Anzeigen rechnen darüber, damit sie nach einem Taktartwechsel stimmen.
pub trait Takte {
    /// Takt, in dem `schlag` liegt.
    fn takt_bei(&self, schlag: f64) -> Takt;
    /// Takt mit der Nummer `nummer` (1-basiert).
    fn takt(&self, nummer: i64) -> Takt;

    /// Schläge → Takt/Zählzeit/Teil/Tick (alle ab 1, 960 Ticks je Viertel, Teil = Sechzehntel).
    fn position(&self, schlaege: f64) -> TaktPosition {
        // Die Engine rechnet in Samples; ein Sample ist bei 128 BPM/48 kHz rund 0,04 Ticks.
        // Eine Toleranz von 0,05 Tick verhindert, dass „120“ als „119“ erscheint.
        let b = schlaege.max(0.0) + 0.05 / TICKS_PRO_SCHLAG as f64;
        let t = self.takt_bei(b);
        let ticks = ((b - t.anfang) * TICKS_PRO_SCHLAG as f64).floor().max(0.0) as i64;
        let pro_schlag = 4 * TICKS_PRO_SCHLAG / t.taktart.nenner.max(1) as i64;
        let schlag = ticks / pro_schlag;
        let rest = ticks - schlag * pro_schlag;
        let teil = rest / TICKS_PRO_TEIL;
        let tick = rest - teil * TICKS_PRO_TEIL;
        TaktPosition { takt: t.nummer, schlag: schlag + 1, teil: teil + 1, tick: tick + 1 }
    }

    /// Umkehrung von [`position`](Self::position).
    fn schlaege(&self, p: TaktPosition) -> f64 {
        let t = self.takt(p.takt);
        let pro_schlag = 4 * TICKS_PRO_SCHLAG / t.taktart.nenner.max(1) as i64;
        let ticks = (p.schlag - 1) * pro_schlag + (p.teil - 1) * TICKS_PRO_TEIL + (p.tick - 1);
        t.anfang + ticks as f64 / TICKS_PRO_SCHLAG as f64
    }
}

impl Takte for Taktart {
    fn takt_bei(&self, schlag: f64) -> Takt {
        let t = taktart_gueltig(*self);
        let spt = t.schlaege_pro_takt();
        let schlag = if schlag.is_finite() { schlag.clamp(-1e12, 1e12) } else { 0.0 };
        let k = (schlag / spt + 1e-9).floor();
        let ki = (k as i64).clamp(i64::MIN / 2, i64::MAX / 2);
        Takt { nummer: ki.saturating_add(1), anfang: ki as f64 * spt, taktart: t }
    }

    fn takt(&self, nummer: i64) -> Takt {
        let t = taktart_gueltig(*self);
        Takt { nummer, anfang: nummer.saturating_sub(1) as f64 * t.schlaege_pro_takt(), taktart: t }
    }
}

impl<T: Takte + ?Sized> Takte for &T {
    fn takt_bei(&self, schlag: f64) -> Takt {
        (**self).takt_bei(schlag)
    }
    fn takt(&self, nummer: i64) -> Takt {
        (**self).takt(nummer)
    }
}

/// Position zur Anzeige: Takt, Zählzeit (in der Einheit des Nenners), Teil (Sechzehntel), Tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TaktPosition {
    pub takt: i64,
    pub schlag: i64,
    pub teil: i64,
    pub tick: i64,
}

/// Ein Stück der Tempo-Karte mit gleichbleibendem Tempo oder einer Rampe.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TempoStueck {
    /// Schläge; das letzte Stück reicht bis `f64::INFINITY`
    pub von: f64,
    pub bis: f64,
    pub bpm_von: f64,
    pub bpm_bis: f64,
    /// Sekunde am Anfang des Stücks (0 bei Schlag 0)
    pub sek_von: f64,
}

impl TempoStueck {
    pub fn ist_rampe(&self) -> bool {
        self.bis.is_finite() && self.bpm_von != self.bpm_bis
    }

    /// Tempoänderung je Schlag (0 ohne Rampe).
    pub fn steigung(&self) -> f64 {
        if self.ist_rampe() {
            let db = self.bis - self.von;
            if db > 1e-9 {
                let m = (self.bpm_bis - self.bpm_von) / db;
                if m.is_finite() { return m; }
            }
        }
        0.0
    }

    pub fn tempo_bei(&self, schlag: f64) -> f64 {
        if self.ist_rampe() {
            let u = (schlag - self.von).clamp(0.0, (self.bis - self.von).max(0.0));
            (self.bpm_von + self.steigung() * u).clamp(TEMPO_MIN, TEMPO_MAX)
        } else {
            self.bpm_von
        }
    }

    /// Sekunden vom Anfang des Stücks bis `schlag`.
    pub fn sekunden_bis(&self, schlag: f64) -> f64 {
        let u = if schlag.is_finite() {
            let raw = schlag - self.von;
            if self.bis.is_finite() { raw.clamp(0.0, (self.bis - self.von).max(0.0)) } else { raw }
        } else {
            0.0
        };
        let m = self.steigung();
        if m.abs() < 1e-12 || !m.is_finite() {
            u * 60.0 / self.bpm_von
        } else {
            let arg = (m * u / self.bpm_von).max(-1.0 + 1e-15);
            60.0 / m * arg.ln_1p()
        }
    }

    /// Schläge vom Anfang des Stücks nach `sekunden`.
    pub fn schlaege_nach(&self, sekunden: f64) -> f64 {
        let sek = if sekunden.is_finite() { sekunden } else { 0.0 };
        let m = self.steigung();
        if m.abs() < 1e-12 || !m.is_finite() {
            sek * self.bpm_von / 60.0
        } else {
            let x = (m * sek / 60.0).clamp(-700.0, 700.0);
            let out = self.bpm_von * x.exp_m1() / m;
            if self.bis.is_finite() { out.clamp(0.0, (self.bis - self.von).max(0.0)) } else { out }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct TaktAbschnitt {
    /// Nummer des ersten Takts (1-basiert)
    takt: i64,
    /// Anfang in Schlägen
    schlag: f64,
    taktart: Taktart,
}

/// Tempo und Takte eines Projekts, fertig zum Rechnen. Billig zu bauen (einmal je Bild oder
/// je Abgleich), unveränderlich.
#[derive(Clone, Debug, PartialEq)]
pub struct Zeitkarte {
    stuecke: Vec<TempoStueck>,
    takte: Vec<TaktAbschnitt>,
}

impl Zeitkarte {
    /// Aus den Feldern des Projekts. Unbrauchbare Einträge (NaN, Punkt bei oder vor Schlag 0,
    /// Wechsel vor Takt 2) fallen weg; die Reihenfolge im Modell ist egal.
    pub fn neu(tempo: f64, taktart: Taktart, punkte: &[TempoPunkt], wechsel: &[Taktwechsel]) -> Zeitkarte {
        let mut p: Vec<TempoPunkt> = punkte
            .iter()
            .copied()
            .filter(|p| p.schlag.is_finite() && p.schlag > 0.0 && p.bpm.is_finite() && p.bpm > 0.0)
            .map(|p| TempoPunkt { bpm: p.bpm.clamp(TEMPO_MIN, TEMPO_MAX), ..p })
            .collect();
        p.sort_by(|a, b| a.schlag.total_cmp(&b.schlag));
        let mut stuecke = Vec::with_capacity(p.len() + 1);
        let (mut b, mut bpm, mut sek) = (0.0f64, tempo_gueltig(tempo), 0.0f64);
        for q in p {
            if q.schlag - b > 1e-9 {
                let s = TempoStueck { von: b, bis: q.schlag, bpm_von: bpm, bpm_bis: if q.rampe { q.bpm } else { bpm }, sek_von: sek };
                sek += s.sekunden_bis(q.schlag);
                stuecke.push(s);
                b = q.schlag;
            }
            bpm = q.bpm;
        }
        stuecke.push(TempoStueck { von: b, bis: f64::INFINITY, bpm_von: bpm, bpm_bis: bpm, sek_von: sek });

        let mut w: Vec<Taktwechsel> = wechsel.iter().copied().filter(|w| w.takt >= 2).collect();
        w.sort_by_key(|w| w.takt);
        let mut takte = vec![TaktAbschnitt { takt: 1, schlag: 0.0, taktart: taktart_gueltig(taktart) }];
        for x in w {
            let vor = *takte.last().expect("nie leer");
            let t = taktart_gueltig(x.taktart());
            if x.takt as i64 == vor.takt {
                // zwei Wechsel am selben Takt: der letzte gilt
                takte.last_mut().expect("nie leer").taktart = t;
                continue;
            }
            if t == vor.taktart {
                continue;
            }
            let schlag = vor.schlag + (x.takt as i64 - vor.takt) as f64 * vor.taktart.schlaege_pro_takt();
            takte.push(TaktAbschnitt { takt: x.takt as i64, schlag, taktart: t });
        }
        Zeitkarte { stuecke, takte }
    }

    /// Festes Tempo, feste Taktart.
    pub fn fest(tempo: f64, taktart: Taktart) -> Zeitkarte {
        Zeitkarte::neu(tempo, taktart, &[], &[])
    }

    /// Kein Tempowechsel im ganzen Song.
    pub fn tempo_fest(&self) -> bool {
        self.stuecke.len() == 1
    }

    /// Die Stücke der Tempo-Karte, lückenlos ab Schlag 0.
    pub fn stuecke(&self) -> &[TempoStueck] {
        &self.stuecke
    }

    fn stueck(&self, schlag: f64) -> &TempoStueck {
        let i = self.stuecke.partition_point(|s| s.von <= schlag).max(1) - 1;
        &self.stuecke[i]
    }

    /// Tempo am Songanfang.
    pub fn tempo_anfang(&self) -> f64 {
        self.stuecke[0].bpm_von
    }

    /// Tempo an der Stelle `schlag` (auf einem Punkt: das Tempo ab dem Punkt).
    pub fn tempo_bei(&self, schlag: f64) -> f64 {
        if schlag < 0.0 { self.tempo_anfang() } else { self.stueck(schlag).tempo_bei(schlag) }
    }

    /// Schlag → Sekunden ab Songanfang. Vor Schlag 0 mit dem Tempo des Songanfangs (negativ).
    pub fn sekunde(&self, schlag: f64) -> f64 {
        if schlag < 0.0 {
            return schlag * 60.0 / self.tempo_anfang();
        }
        let s = self.stueck(schlag);
        s.sek_von + s.sekunden_bis(schlag)
    }

    /// Sekunden ab Songanfang → Schlag.
    pub fn schlag(&self, sekunde: f64) -> f64 {
        if sekunde < 0.0 {
            return sekunde * self.tempo_anfang() / 60.0;
        }
        let i = self.stuecke.partition_point(|s| s.sek_von <= sekunde).max(1) - 1;
        let s = &self.stuecke[i];
        s.von + s.schlaege_nach(sekunde - s.sek_von)
    }

    /// Dauer des Bereichs `[von, bis]` in Sekunden.
    pub fn dauer(&self, von: f64, bis: f64) -> f64 {
        self.sekunde(bis) - self.sekunde(von)
    }

    /// Schläge, die ab `von` in `sekunden` vergehen.
    pub fn schlaege_ab(&self, von: f64, sekunden: f64) -> f64 {
        self.schlag(self.sekunde(von) + sekunden) - von
    }

    /// Bleibt das Tempo im Bereich `[von, bis]` gleich? Dann liefert es dieses Tempo.
    pub fn tempo_im_bereich(&self, von: f64, bis: f64) -> Option<f64> {
        let (von, bis) = (von.max(0.0), bis.max(0.0));
        let a = self.stueck(von);
        // ein Bereich, der genau am Ende eines Stücks aufhört, gehört noch ganz zu ihm
        (!a.ist_rampe() && bis <= a.bis).then_some(a.bpm_von)
    }

    /// Die Tempo-Karte im Bereich `[von, bis]` als lückenlose Stücke, an den Rändern
    /// abgeschnitten (`sek_von` zählt ab `von`). Für Renderaufträge: gleicher Ausschnitt,
    /// gleiches Ergebnis, egal was davor oder dahinter in der Karte steht.
    pub fn ausschnitt(&self, von: f64, bis: f64) -> Vec<TempoStueck> {
        let bis = bis.max(von);
        let mut aus = Vec::new();
        if von < 0.0 {
            let e = bis.min(0.0);
            let t = self.tempo_anfang();
            aus.push(TempoStueck { von, bis: e, bpm_von: t, bpm_bis: t, sek_von: 0.0 });
        }
        if bis > 0.0 {
            let start = if von <= 0.0 {
                0
            } else {
                self.stuecke.partition_point(|s| s.bis <= von)
            };
            for s in &self.stuecke[start..] {
                if s.von >= bis {
                    break;
                }
                let a = s.von.max(von);
                let e = s.bis.min(bis);
                if e > a {
                    aus.push(TempoStueck { von: a, bis: e, bpm_von: s.tempo_bei(a), bpm_bis: if s.ist_rampe() { s.tempo_bei(e) } else { s.bpm_von }, sek_von: 0.0 });
                }
            }
        }
        if aus.is_empty() {
            let t = self.tempo_bei(von);
            aus.push(TempoStueck { von, bis: von, bpm_von: t, bpm_bis: t, sek_von: 0.0 });
        }
        // gleiche Stücke nebeneinander zusammenlegen, Sekunden auffüllen
        let mut glatt: Vec<TempoStueck> = Vec::with_capacity(aus.len());
        for s in aus {
            match glatt.last_mut() {
                Some(v) if !v.ist_rampe() && !s.ist_rampe() && v.bpm_von == s.bpm_von => v.bis = s.bis,
                _ => glatt.push(s),
            }
        }
        let mut sek = 0.0;
        for s in glatt.iter_mut() {
            s.sek_von = sek;
            // das letzte Stück eines Ausschnitts ist keine Rampe ins Unendliche
            sek += TempoStueck { bis: s.bis.max(s.von), ..*s }.sekunden_bis(s.bis);
        }
        glatt
    }

    /// Dieselbe Karte mit allen Tempi mal `faktor` (Varispeed). Takte bleiben.
    pub fn skaliert(&self, faktor: f64) -> Zeitkarte {
        if !(faktor.is_finite() && faktor > 0.0) || faktor == 1.0 {
            return self.clone();
        }
        let mut stuecke = self.stuecke.clone();
        let mut sek = 0.0;
        for s in stuecke.iter_mut() {
            s.bpm_von *= faktor;
            s.bpm_bis *= faktor;
            s.sek_von = sek;
            if s.bis.is_finite() {
                sek += s.sekunden_bis(s.bis);
            }
        }
        Zeitkarte { stuecke, takte: self.takte.clone() }
    }

    /// Taktart an der Stelle `schlag`.
    pub fn taktart_bei(&self, schlag: f64) -> Taktart {
        self.takt_bei(schlag).taktart
    }

    /// Taktart am Songanfang.
    pub fn taktart_anfang(&self) -> Taktart {
        self.takte[0].taktart
    }

    /// Nur eine Taktart im ganzen Song.
    pub fn taktart_fest(&self) -> bool {
        self.takte.len() == 1
    }

    /// Die Taktartwechsel als (Taktnummer, Schlag, Taktart), der erste ist der Songanfang.
    pub fn taktarten(&self) -> impl Iterator<Item = Takt> + '_ {
        self.takte.iter().map(|a| Takt { nummer: a.takt, anfang: a.schlag, taktart: a.taktart })
    }

    /// Alle Takte, die den Bereich `[von, bis)` berühren, der Reihe nach.
    pub fn takte(&self, von: f64, bis: f64) -> impl Iterator<Item = Takt> + '_ {
        let gueltig = von.is_finite() && bis.is_finite() && bis > von;
        let mut t = self.takt_bei(if gueltig { von } else { 0.0 });
        let mut erster = true;
        let mut schritte = 0usize;
        std::iter::from_fn(move || {
            if !gueltig || schritte >= 1_000_000 {
                return None;
            }
            if !erster {
                let naechster = t.nummer.checked_add(1)?;
                t = self.takt(naechster);
            }
            erster = false;
            schritte += 1;
            (t.anfang < bis).then_some(t)
        })
    }

    /// Inhalt eines Audioclips: Wie viele Sekunden des Inhalts (Einheit wie `versatz_s`)
    /// vergehen zwischen den Schlägen `anker` und `schlag`? Folgt der Clip dem Tempo, hängt
    /// das nur an seinem Originaltempo; sonst läuft der Inhalt in Echtzeit.
    pub fn inhalt_sekunden(&self, a: &AudioClip, anker: f64, schlag: f64) -> f64 {
        match a.folgt() {
            Some(q) => (schlag - anker) * 60.0 / q,
            None => self.sekunde(schlag) - self.sekunde(anker),
        }
    }

    /// Umkehrung von [`inhalt_sekunden`](Self::inhalt_sekunden): der Schlag, an dem ab `anker`
    /// `sekunden` Inhalt vergangen sind.
    pub fn inhalt_schlag(&self, a: &AudioClip, anker: f64, sekunden: f64) -> f64 {
        match a.folgt() {
            Some(q) => anker + sekunden * q / 60.0,
            None => self.schlag(self.sekunde(anker) + sekunden),
        }
    }
}

impl Takte for Zeitkarte {
    fn takt_bei(&self, schlag: f64) -> Takt {
        let schlag = if schlag.is_finite() { schlag.clamp(-1e12, 1e12) } else { 0.0 };
        let i = self.takte.partition_point(|a| a.schlag <= schlag + 1e-9).max(1) - 1;
        let a = &self.takte[i];
        let spt = a.taktart.schlaege_pro_takt();
        let mut k = (((schlag - a.schlag) / spt + 1e-9).floor() as i64).clamp(i64::MIN / 2, i64::MAX / 2);
        if let Some(n) = self.takte.get(i + 1) {
            k = k.min(n.takt.saturating_sub(a.takt).saturating_sub(1));
        }
        Takt { nummer: a.takt.saturating_add(k), anfang: a.schlag + k as f64 * spt, taktart: a.taktart }
    }

    fn takt(&self, nummer: i64) -> Takt {
        let i = self.takte.partition_point(|a| a.takt <= nummer).max(1) - 1;
        let a = &self.takte[i];
        Takt { nummer, anfang: a.schlag + nummer.saturating_sub(a.takt) as f64 * a.taktart.schlaege_pro_takt(), taktart: a.taktart }
    }
}

impl AudioClip {
    /// Originaltempo, wenn der Clip dem Projekttempo folgt (sonst `None`),
    /// gekappt auf `TEMPO_MIN..=TEMPO_MAX`.
    pub fn folgt(&self) -> Option<f64> {
        match (self.folgt_tempo, self.quell_tempo) {
            (true, Some(q)) if q.is_finite() && q > 0.0 => Some(q.clamp(TEMPO_MIN, TEMPO_MAX)),
            _ => None,
        }
    }
}

impl Projekt {
    /// Tempo und Takte des Projekts zum Rechnen.
    pub fn zeitkarte(&self) -> Zeitkarte {
        Zeitkarte::neu(self.tempo, self.taktart, &self.tempo_punkte, &self.taktwechsel)
    }

    /// Tempopunkte nach Lage ordnen (nach jeder Änderung durch die Oberfläche).
    pub fn tempo_punkte_ordnen(&mut self) {
        self.tempo_punkte.sort_by(|a, b| a.schlag.total_cmp(&b.schlag));
    }

    /// Taktart ab Takt `takt` (1-basiert) setzen. Takt 1 ist die Taktart am Songanfang. Ein
    /// Wechsel, der nichts ändert (gleiche Taktart wie davor), wird nicht angelegt bzw. entfernt.
    pub fn taktart_setzen(&mut self, takt: u32, t: Taktart) {
        let t = taktart_gueltig(t);
        if takt <= 1 {
            self.taktart = t;
        } else {
            self.taktwechsel.retain(|w| w.takt != takt);
            self.taktwechsel.push(Taktwechsel { takt, zaehler: t.zaehler, nenner: t.nenner });
            self.taktwechsel.sort_by_key(|w| w.takt);
        }
        self.taktwechsel_aufraeumen();
    }

    /// Taktartwechsel an Takt `takt` entfernen (Takt 1 bleibt).
    pub fn taktwechsel_entfernen(&mut self, takt: u32) {
        self.taktwechsel.retain(|w| w.takt != takt);
        self.taktwechsel_aufraeumen();
    }

    /// Wechsel streichen, die dieselbe Taktart setzen wie der davor.
    fn taktwechsel_aufraeumen(&mut self) {
        let mut vor = taktart_gueltig(self.taktart);
        self.taktwechsel.retain(|w| {
            let t = taktart_gueltig(w.taktart());
            let bleibt = w.takt >= 2 && t != vor;
            if bleibt {
                vor = t;
            }
            bleibt
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tp(schlag: f64, bpm: f64, rampe: bool) -> TempoPunkt {
        TempoPunkt { schlag, bpm, rampe }
    }

    const VIER: Taktart = Taktart { zaehler: 4, nenner: 4 };

    #[test]
    fn festes_tempo() {
        let z = Zeitkarte::fest(120.0, VIER);
        assert!(z.tempo_fest() && z.taktart_fest());
        assert_eq!(z.sekunde(4.0), 2.0);
        assert_eq!(z.schlag(2.0), 4.0);
        assert_eq!(z.sekunde(-2.0), -1.0, "Einzähler vor Schlag 0");
        assert_eq!(z.schlag(-1.0), -2.0);
        assert_eq!(z.tempo_bei(1000.0), 120.0);
        assert_eq!(Zeitkarte::fest(f64::NAN, VIER).tempo_anfang(), 120.0);
        assert_eq!(Zeitkarte::fest(5000.0, VIER).tempo_anfang(), 999.0);
    }

    #[test]
    fn sprung() {
        // 120 bis Schlag 8, dann 60
        let z = Zeitkarte::neu(120.0, VIER, &[tp(8.0, 60.0, false)], &[]);
        assert_eq!(z.sekunde(8.0), 4.0);
        assert_eq!(z.sekunde(10.0), 6.0);
        assert_eq!(z.schlag(6.0), 10.0);
        assert_eq!(z.tempo_bei(7.999), 120.0);
        assert_eq!(z.tempo_bei(8.0), 60.0, "auf dem Punkt gilt das neue Tempo");
        assert_eq!(z.tempo_im_bereich(0.0, 8.0), Some(120.0));
        assert_eq!(z.tempo_im_bereich(4.0, 8.5), None);
        assert_eq!(z.tempo_im_bereich(8.0, 99.0), Some(60.0));
        assert_eq!(z.dauer(6.0, 10.0), 3.0);
        assert_eq!(z.schlaege_ab(6.0, 3.0), 4.0);
    }

    #[test]
    fn rampe_exakt_integriert() {
        // 120 → 60 linear über die Schläge 4 bis 12, danach 60
        let z = Zeitkarte::neu(120.0, VIER, &[tp(4.0, 120.0, false), tp(12.0, 60.0, true)], &[]);
        assert_eq!(z.tempo_bei(8.0), 90.0);
        // geschlossene Form: 60/m · ln(T1/T0) mit m = −7,5 BPM je Schlag
        let soll = 2.0 + 60.0 / -7.5 * (60.0f64 / 120.0).ln();
        assert!((z.sekunde(12.0) - soll).abs() < 1e-12, "{} statt {soll}", z.sekunde(12.0));
        // Gegenprobe: in sehr kleinen Schritten aufsummieren
        let n = 2_000_000;
        let mut t = 2.0;
        for i in 0..n {
            let b = 4.0 + (i as f64 + 0.5) * 8.0 / n as f64;
            t += 8.0 / n as f64 * 60.0 / z.tempo_bei(b);
        }
        assert!((z.sekunde(12.0) - t).abs() < 1e-9, "Summe {t}");
        // hin und zurück, auch über die Grenzen hinweg
        for i in 0..400 {
            let b = i as f64 * 0.05;
            assert!((z.schlag(z.sekunde(b)) - b).abs() < 1e-9, "Schlag {b}");
        }
        // hinter der Rampe läuft es mit 60 weiter
        assert!((z.sekunde(13.0) - z.sekunde(12.0) - 1.0).abs() < 1e-12);
        // eine Rampe gleich vom Songanfang
        let z = Zeitkarte::neu(100.0, VIER, &[tp(4.0, 200.0, true)], &[]);
        assert_eq!(z.tempo_bei(2.0), 150.0);
        assert!((z.sekunde(4.0) - 60.0 / 25.0 * 2.0f64.ln()).abs() < 1e-12);
    }

    #[test]
    fn rampe_dann_sprung_am_selben_schlag() {
        let z = Zeitkarte::neu(120.0, VIER, &[tp(4.0, 140.0, true), tp(4.0, 100.0, false)], &[]);
        assert_eq!(z.tempo_bei(2.0), 130.0);
        assert_eq!(z.tempo_bei(4.0), 100.0);
        assert_eq!(z.stuecke().len(), 2);
    }

    #[test]
    fn unsinn_faellt_weg() {
        let z = Zeitkarte::neu(120.0, VIER, &[tp(f64::NAN, 100.0, false), tp(0.0, 90.0, false), tp(-4.0, 90.0, true), tp(8.0, f64::INFINITY, false), tp(4.0, 2000.0, false), tp(2.0, 1.0, false)], &[Taktwechsel { takt: 1, zaehler: 3, nenner: 4 }, Taktwechsel { takt: 0, zaehler: 3, nenner: 4 }]);
        assert_eq!(z.stuecke().len(), 3);
        assert_eq!(z.tempo_bei(2.0), TEMPO_MIN);
        assert_eq!(z.tempo_bei(4.0), TEMPO_MAX);
        assert!(z.taktart_fest());
    }

    #[test]
    fn ausschnitt_haengt_nur_am_bereich() {
        let punkte = [tp(4.0, 120.0, false), tp(12.0, 60.0, true), tp(20.0, 90.0, false)];
        let z = Zeitkarte::neu(120.0, VIER, &punkte, &[]);
        let a = z.ausschnitt(-2.0, 10.0);
        assert_eq!(a.len(), 2, "{a:?}");
        assert_eq!((a[0].von, a[0].bis, a[0].bpm_von), (-2.0, 4.0, 120.0));
        assert_eq!((a[1].von, a[1].bis, a[1].bpm_von, a[1].bpm_bis), (4.0, 10.0, 120.0, 75.0));
        let dauer = a.last().map(|s| s.sek_von + s.sekunden_bis(s.bis)).unwrap();
        assert!((dauer - z.dauer(-2.0, 10.0)).abs() < 1e-12);
        // ein Punkt hinter dem Bereich ändert den Ausschnitt nicht
        let mut andere = punkte;
        andere[2].bpm = 200.0;
        assert_eq!(Zeitkarte::neu(120.0, VIER, &andere, &[]).ausschnitt(-2.0, 10.0), a);
        // ein Punkt davor auch nicht, solange das Tempo im Bereich gleich bleibt
        let z2 = Zeitkarte::neu(60.0, VIER, &[tp(1.0, 90.0, false), tp(16.0, 100.0, false)], &[]);
        let z3 = Zeitkarte::neu(90.0, VIER, &[tp(16.0, 100.0, false)], &[]);
        assert_eq!(z2.ausschnitt(2.0, 20.0), z3.ausschnitt(2.0, 20.0));
    }

    #[test]
    fn skaliert_fuer_varispeed() {
        let z = Zeitkarte::neu(120.0, VIER, &[tp(4.0, 60.0, true), tp(8.0, 90.0, false)], &[]);
        let s = z.skaliert(1.5);
        for b in [0.0, 1.0, 4.0, 6.5, 8.0, 30.0] {
            assert!((s.sekunde(b) - z.sekunde(b) / 1.5).abs() < 1e-12, "Schlag {b}");
            assert!((s.tempo_bei(b) - z.tempo_bei(b) * 1.5).abs() < 1e-12);
        }
        assert_eq!(z.skaliert(1.0), z);
    }

    #[test]
    fn taktartwechsel() {
        // 4/4, ab Takt 3 7/8, ab Takt 5 3/4
        let w = [Taktwechsel { takt: 5, zaehler: 3, nenner: 4 }, Taktwechsel { takt: 3, zaehler: 7, nenner: 8 }];
        let z = Zeitkarte::neu(120.0, VIER, &[], &w);
        assert_eq!(z.takt(1).anfang, 0.0);
        assert_eq!(z.takt(3).anfang, 8.0);
        assert_eq!(z.takt(4).anfang, 11.5);
        assert_eq!(z.takt(5).anfang, 15.0);
        assert_eq!(z.takt(6).anfang, 18.0);
        assert_eq!(z.takt_bei(7.99).nummer, 2);
        assert_eq!(z.takt_bei(8.0).nummer, 3);
        assert_eq!(z.takt_bei(11.49).nummer, 3);
        assert_eq!(z.takt_bei(14.99).nummer, 4);
        assert_eq!(z.takt_bei(15.0), Takt { nummer: 5, anfang: 15.0, taktart: Taktart { zaehler: 3, nenner: 4 } });
        assert_eq!(z.taktart_bei(9.0), Taktart { zaehler: 7, nenner: 8 });
        assert_eq!(z.takt_bei(-0.5).nummer, 0, "Einzähler");
        assert_eq!(z.takt_bei(-0.5).anfang, -4.0);
        // Position und zurück
        assert_eq!(z.position(8.5), TaktPosition { takt: 3, schlag: 2, teil: 1, tick: 1 });
        assert_eq!(z.position(11.5), TaktPosition { takt: 4, schlag: 1, teil: 1, tick: 1 });
        assert_eq!(z.position(16.25), TaktPosition { takt: 5, schlag: 2, teil: 2, tick: 1 });
        for b in [0.0, 3.99, 8.0, 9.123, 11.5, 14.9, 15.0, 40.7] {
            assert!((z.schlaege(z.position(b)) - b).abs() < 1.0 / 960.0 + 1e-9, "{b}");
        }
        let takte: Vec<i64> = z.takte(7.0, 15.5).map(|t| t.nummer).collect();
        assert_eq!(takte, vec![2, 3, 4, 5]);
        // feste Taktart rechnet wie die Karte ohne Wechsel
        let f = Zeitkarte::fest(120.0, Taktart { zaehler: 6, nenner: 8 });
        let t = Taktart { zaehler: 6, nenner: 8 };
        for b in [0.0, 0.75, 2.99, 3.0, 17.123] {
            assert_eq!(f.position(b), t.position(b));
            assert_eq!(f.takt_bei(b), t.takt_bei(b));
        }
    }

    #[test]
    fn taktart_setzen_und_entfernen() {
        let mut p = Projekt::neu("T", 120.0);
        p.taktart_setzen(5, Taktart { zaehler: 3, nenner: 4 });
        p.taktart_setzen(3, Taktart { zaehler: 7, nenner: 8 });
        assert_eq!(p.taktwechsel.iter().map(|w| w.takt).collect::<Vec<_>>(), vec![3, 5]);
        // gleiche Taktart wie davor: kein Wechsel
        p.taktart_setzen(9, Taktart { zaehler: 3, nenner: 4 });
        assert_eq!(p.taktwechsel.len(), 2);
        // Takt 1 ändert die Taktart am Songanfang
        p.taktart_setzen(1, Taktart { zaehler: 7, nenner: 8 });
        assert_eq!(p.taktart, Taktart { zaehler: 7, nenner: 8 });
        assert_eq!(p.taktwechsel.iter().map(|w| w.takt).collect::<Vec<_>>(), vec![5], "Wechsel an Takt 3 ändert nichts mehr");
        p.taktwechsel_entfernen(5);
        assert!(p.taktwechsel.is_empty());
    }

    /// Alte Projekte laden unverändert und bleiben beim Speichern bytegleich.
    #[test]
    fn felder_additiv() {
        let mut p = Projekt::neu("Test", 128.0);
        p.spur_hinzufuegen("Lead", crate::SpurArt::Midi);
        let j = p.als_json();
        assert!(!j.contains("tempo_punkte") && !j.contains("taktwechsel"), "ohne Wechsel kein neues Feld: {j}");
        let q = Projekt::aus_json(&j).unwrap();
        assert_eq!(q, p);
        assert_eq!(q.als_json(), j);
        p.tempo_punkte = vec![tp(16.0, 140.0, false), tp(32.0, 100.0, true)];
        p.taktwechsel = vec![Taktwechsel { takt: 9, zaehler: 6, nenner: 8 }];
        let j = p.als_json();
        let q = Projekt::aus_json(&j).unwrap();
        assert_eq!(q, p);
        assert_eq!(q.als_json(), j);
        assert_eq!(j.matches("\"rampe\"").count(), 1, "nur die Rampe schreibt das Feld");
        assert_eq!(q.zeitkarte().tempo_bei(24.0), 120.0);
    }

    #[test]
    fn inhalt_von_audioclips() {
        let z = Zeitkarte::neu(120.0, VIER, &[tp(8.0, 60.0, false)], &[]);
        let mut a = AudioClip::neu(crate::SampleVerweis { datei: "x.wav".into(), inhalt: crate::Inhalt::von_bytes(b"x"), bytes: 1 });
        // ohne Originaltempo: Echtzeit, also 2 s bis Schlag 8 und dann 1 s je Schlag
        assert_eq!(a.folgt(), None);
        assert_eq!(z.inhalt_sekunden(&a, 4.0, 10.0), 4.0);
        assert_eq!(z.inhalt_schlag(&a, 4.0, 4.0), 10.0);
        // folgt dem Tempo: nur das Originaltempo zählt
        a.quell_tempo = Some(100.0);
        assert_eq!(a.folgt(), Some(100.0));
        assert!((z.inhalt_sekunden(&a, 4.0, 10.0) - 3.6).abs() < 1e-12);
        assert!((z.inhalt_schlag(&a, 4.0, 3.6) - 10.0).abs() < 1e-12);
        a.folgt_tempo = false;
        assert_eq!(a.folgt(), None);
        // Extremwerte werden auf TEMPO_MIN..=TEMPO_MAX gekappt, ungültige abgelehnt
        a.folgt_tempo = true;
        a.quell_tempo = Some(1e9);
        assert_eq!(a.folgt(), Some(TEMPO_MAX));
        assert!((a.zeitfaktor(120.0) - TEMPO_MAX / 120.0).abs() < 1e-12);
        a.quell_tempo = Some(1e-12);
        assert_eq!(a.folgt(), Some(TEMPO_MIN));
        assert!((a.zeitfaktor(120.0) - TEMPO_MIN / 120.0).abs() < 1e-12);
        for ung in [0.0, -60.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            a.quell_tempo = Some(ung);
            assert_eq!(a.folgt(), None, "ungültiges quell_tempo={ung}");
            assert_eq!(a.zeitfaktor(120.0), 1.0);
        }
        a.quell_tempo = Some(120.0);
        assert_eq!(a.zeitfaktor(f64::NAN), 1.0);
        assert_eq!(a.zeitfaktor(f64::INFINITY), 1.0);
    }

    #[test]
    fn ausschnitt_binaere_suche_viele_stuecke() {
        let punkte: Vec<TempoPunkt> = (1..=200)
            .map(|i| tp(i as f64 * 4.0, 90.0 + (i % 50) as f64, i % 2 == 0))
            .collect();
        let z = Zeitkarte::neu(120.0, VIER, &punkte, &[]);
        for (von, bis) in [(-4.0, 10.0), (0.0, 0.0), (4.0, 4.0), (100.0, 100.0), (123.5, 147.25), (796.0, 900.0), (950.0, 1000.0)] {
            let a = z.ausschnitt(von, bis);
            assert!(!a.is_empty(), "({von}, {bis})");
            assert!((a[0].von - von).abs() < 1e-12);
            assert!((a.last().unwrap().bis - bis.max(von)).abs() < 1e-12);
            let dauer_a = a.last().unwrap().sek_von + a.last().unwrap().sekunden_bis(a.last().unwrap().bis);
            let dauer_z = z.dauer(von, bis.max(von));
            assert!((dauer_a - dauer_z).abs() < 1e-9, "({von}, {bis}): {dauer_a} vs {dauer_z}");
        }
    }
}
