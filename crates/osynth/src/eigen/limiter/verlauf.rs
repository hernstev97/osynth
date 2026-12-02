//! Speicher der laufenden Pegelanzeige des Limiters, ohne egui.
//!
//! Der Rechenkern schreibt 400 Punkte je Sekunde in einen Ring von gut 20 s
//! (`osynth_geraete::limiter::Verlauf`). Die Oberfläche holt je Bild nur das Neue
//! ([`Speicher::lesen`]) und hält es selbst länger vor, weil die langsamen Anzeigearten auf einem
//! breiten Fenster weiter zurückreichen als der Ring.
//!
//! **Ruhig laufen, nicht flimmern.** Zwei Dinge sorgen dafür:
//! * Die Spalten der Anzeige sind an der Zeit ausgerichtet, nicht am Bildschirm: Spalte `k`
//!   fasst immer die Punkte `k·m … (k+1)·m − 1` zusammen ([`Speicher::spalten`]). Eine Zacke
//!   steckt deshalb in jedem Bild in derselben Spalte und behält ihre Höhe; beim Laufen wird das
//!   fertige Bild nur verschoben. Zusammengefasst wird mit dem Größtwert, keine Spitze geht
//!   verloren.
//! * Der Kopf der Anzeige ([`Speicher::kopf`]) läuft mit der Uhr des Bildschirms gleichmäßig und
//!   wird nur sanft an den Stand des Rechenkerns herangeführt. Der Rechenkern liefert blockweise
//!   (bei 1024 Samples alle 21 ms acht Punkte auf einmal); ohne den geglätteten Kopf ruckte das
//!   Bild im Takt der Blöcke.
//!
//! **Zacken** der Pegelminderung findet der Speicher beim Lesen ([`Zacke`]); welche davon ein
//! Schild bekommen, entscheidet [`schilder`] (die größte zuerst, mit Mindestabstand).
//!
//! **„Alles“** (Anzeigeart des Vorbilds: alles seit dem Einschalten) sammelt [`Alles`] in einer
//! festen Zahl von Spalten und legt je zwei zusammen, sobald sie voll sind.
use osynth_geraete::limiter::{Verlauf, VerlaufPunkt};
use std::collections::VecDeque;

/// Punkte je Sekunde im Verlauf des Rechenkerns
pub const PUNKTE_JE_S: f64 = 1.0 / Verlauf::PUNKT_S;
/// So viele Punkte hält der Speicher vor (120 s)
pub const KAPAZITAET: usize = 48_000;
/// Pegel, unter dem ein Punkt als still gilt (dBFS)
pub const STILLE_DB: f32 = -90.0;
/// Kleinste Pegelminderung, die als Inhalt und als Zacke zählt (dB)
pub const MINDERUNG_MIN_DB: f32 = 0.05;
/// So viele Punkte muss die Minderung unter einer Spitze bleiben, damit sie als Zacke gilt (75 ms)
pub const ZACKE_FENSTER: u64 = 30;
/// Kleinste Zacke, die ein Schild bekommen kann (dB)
pub const ZACKE_MIN_DB: f32 = 0.1;
/// So viele Punkte bleibt der geglättete Kopf hinter dem Ende des Speichers (80 ms: mehr als ein
/// Block von 2048 Samples)
pub const KOPF_VORRAT: f64 = 32.0;
/// Spalten der Anzeigeart „Alles“
pub const ALLES_SPALTEN: usize = 2048;
/// Nach so vielen stillen Punkten hält „Alles“ an (2 s), bis wieder Signal kommt
pub const ALLES_STILLE: u64 = 800;

fn db(lin: f32) -> f32 {
    if lin > 1.0e-7 && lin.is_finite() { 20.0 * lin.log10() } else { -200.0 }
}

/// Ein Punkt (oder eine Spalte aus mehreren) der Anzeige, alle Pegel in dB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Punkt {
    /// Eingang vor der Verstärkung, dBFS
    pub ein_db: f32,
    /// Ausgang, dBFS (wahre Spitze, wenn True Peak an ist)
    pub aus_db: f32,
    /// Pegelminderung, dB ≥ 0
    pub minderung_db: f32,
    /// Lautheit momentan, Kurzzeit, integriert in LUFS (unter −100: keine)
    pub lufs: [f32; 3],
}

impl Punkt {
    pub const LEER: Punkt = Punkt { ein_db: -200.0, aus_db: -200.0, minderung_db: 0.0, lufs: [-200.0; 3] };

    /// Aus einem Punkt des Rechenkerns. Die Anzeige zeigt den Eingang wie das Vorbild **vor**
    /// der Verstärkung; der Rechenkern liefert ihn so mit ([`VerlaufPunkt::ein_roh`]), zeitgleich
    /// zum Ausgang. (Früher zog die Oberfläche die Verstärkung des Augenblicks ab: Beim Drehen
    /// am Regler rutschte damit auch der schon gezeichnete Eingang.)
    pub fn von(p: &VerlaufPunkt) -> Punkt {
        Punkt { ein_db: db(p.ein_roh), aus_db: db(p.aus), minderung_db: if p.minderung_db.is_finite() { p.minderung_db.max(0.0) } else { 0.0 }, lufs: [p.lufs, p.lufs_kurzzeit, p.lufs_integriert] }
    }

    /// Hat der Punkt etwas zu zeigen (Signal oder Pegelminderung)?
    pub fn inhalt(&self) -> bool {
        self.ein_db > STILLE_DB || self.aus_db > STILLE_DB || self.minderung_db > MINDERUNG_MIN_DB
    }

    /// Mit einem späteren Punkt zusammenfassen: Größtwerte der Pegel, die Lautheit des späteren.
    pub fn dazu(&mut self, p: &Punkt) {
        self.ein_db = self.ein_db.max(p.ein_db);
        self.aus_db = self.aus_db.max(p.aus_db);
        self.minderung_db = self.minderung_db.max(p.minderung_db);
        self.lufs = p.lufs;
    }
}

/// Eine Zacke der Pegelminderung: der Punkt ihrer Spitze und ihre Tiefe.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zacke {
    /// Nummer des Punkts im Speicher
    pub n: u64,
    pub db: f32,
}

/// Anzeigeart „Alles“: der ganze Verlauf seit [`Alles::beginnen`] in höchstens
/// [`ALLES_SPALTEN`] Spalten.
#[derive(Clone, Debug)]
pub struct Alles {
    /// Nummer des ersten Punkts
    pub start: u64,
    /// Punkte je Spalte (verdoppelt sich bei jedem Zusammenlegen)
    pub m: u64,
    pub spalten: Vec<Punkt>,
    teil: Punkt,
    teil_n: u64,
    /// stille Punkte in Folge (nach [`ALLES_STILLE`] ruht die Sammlung)
    still: u64,
    /// Zacken seit dem Beginn (Nummern auf der eigenen Zeitachse: Punkte seit `start`, ohne die
    /// ausgelassene Stille)
    pub zacken: Vec<Zacke>,
    /// Punkte, die gezählt wurden (die Zeitachse von „Alles“)
    pub laenge: u64,
}

impl Default for Alles {
    fn default() -> Self {
        Alles { start: 0, m: 2, spalten: Vec::with_capacity(ALLES_SPALTEN), teil: Punkt::LEER, teil_n: 0, still: 0, zacken: Vec::new(), laenge: 0 }
    }
}

impl Alles {
    /// Neu beginnen (die Anzeigeart wurde gewählt oder die Messung zurückgesetzt).
    pub fn beginnen(&mut self, start: u64) {
        *self = Alles { start, ..Default::default() };
    }

    /// Einen Punkt anhängen. Liefert `false`, wenn er wegen anhaltender Stille ausgelassen wurde.
    pub fn schieben(&mut self, p: &Punkt) -> bool {
        if p.inhalt() {
            self.still = 0;
        } else {
            self.still += 1;
            if self.still > ALLES_STILLE {
                return false;
            }
        }
        if self.teil_n == 0 {
            self.teil = *p;
        } else {
            self.teil.dazu(p);
        }
        self.teil_n += 1;
        self.laenge += 1;
        if self.teil_n >= self.m {
            self.spalten.push(self.teil);
            self.teil_n = 0;
            if self.spalten.len() >= ALLES_SPALTEN {
                // voll: je zwei Spalten zusammenlegen, ab jetzt doppelt so viele Punkte je Spalte
                let halb: Vec<Punkt> = self
                    .spalten
                    .chunks(2)
                    .map(|c| {
                        let mut a = c[0];
                        if let Some(b) = c.get(1) {
                            a.dazu(b);
                        }
                        a
                    })
                    .collect();
                self.spalten = halb;
                self.m *= 2;
            }
        }
        true
    }

    /// Die angefangene Spalte (noch nicht voll), falls es sie gibt.
    pub fn teil(&self) -> Option<Punkt> {
        (self.teil_n > 0).then_some(self.teil)
    }

    /// Anteil der Breite, den der Verlauf füllt (0…1).
    pub fn gefuellt(&self) -> f32 {
        (self.laenge as f64 / (ALLES_SPALTEN as u64 * self.m) as f64).min(1.0) as f32
    }

    fn zacke(&mut self, db: f32, zurueck: u64) {
        self.zacken.push(Zacke { n: self.laenge.saturating_sub(zurueck), db });
        if self.zacken.len() > 4096 {
            // sehr langer Lauf: die kleinere Hälfte fällt weg
            let mut werte: Vec<f32> = self.zacken.iter().map(|z| z.db).collect();
            werte.sort_by(f32::total_cmp);
            let mitte = werte[werte.len() / 2];
            self.zacken.retain(|z| z.db >= mitte);
        }
    }
}

/// Speicher der Anzeige eines Limiters. Siehe die Doku des Moduls.
#[derive(Clone, Debug)]
pub struct Speicher {
    /// Zähler des Rechenkerns, bis zu dem gelesen ist
    gelesen: u64,
    /// Nummer von `punkte[0]`
    erster: u64,
    punkte: VecDeque<Punkt>,
    /// Nummer des letzten Punkts mit Inhalt
    pub letzter_inhalt: Option<u64>,
    pub zacken: VecDeque<Zacke>,
    /// laufende Spitze der Minderung, die noch keine Zacke ist
    kandidat: Option<Zacke>,
    /// tiefster Wert der Minderung seit der letzten Zacke
    tal: f32,
    pub alles: Alles,
    /// „Alles“ sammelt (die Anzeigeart ist gewählt)
    pub alles_an: bool,
    /// geglätteter Kopf: die Nummer (mit Bruchteil), bis zu der die Anzeige gerade zeigt
    pub kopf: f64,
    /// Nummer am rechten Rand in der Anzeigeart „Langsam bis voll“
    pub anker: f64,
    /// Stand des Kopfs, bis zu dem der Anker mitgelaufen ist
    pub anker_kopf: f64,
    /// laufender Rücksprung: (Anker am Beginn, Anker am Ziel, Zeit des Beginns)
    pub ruecksprung: Option<(f64, f64, f64)>,
    /// Zeit, zu der der Kopf zuletzt geführt wurde, und ob er sich dabei bewegt hat
    kopf_zeit: f64,
    kopf_bewegt: bool,
    /// „Alles“: Stand (Spalten, Punkte je Spalte), der zuletzt gezeichnet wurde
    pub alles_gezeigt: (usize, u64),
}

impl Default for Speicher {
    fn default() -> Self {
        Speicher { gelesen: 0, erster: 0, punkte: VecDeque::new(), letzter_inhalt: None, zacken: VecDeque::new(), kandidat: None, tal: 0.0, alles: Alles::default(), alles_an: false, kopf: 0.0, anker: 0.0, anker_kopf: 0.0, ruecksprung: None, kopf_zeit: f64::NEG_INFINITY, kopf_bewegt: false, alles_gezeigt: (0, 0) }
    }
}

impl Speicher {
    /// Nummer hinter dem letzten Punkt (so viele Punkte kamen je an).
    pub fn ende(&self) -> u64 {
        self.erster + self.punkte.len() as u64
    }

    pub fn erster(&self) -> u64 {
        self.erster
    }

    pub fn punkt(&self, n: u64) -> Option<&Punkt> {
        n.checked_sub(self.erster).and_then(|i| self.punkte.get(i as usize))
    }

    /// Einen Punkt anhängen (auch für Tests und Bilder).
    pub fn schieben(&mut self, p: Punkt) {
        let n = self.ende();
        if self.punkte.len() >= KAPAZITAET {
            self.punkte.pop_front();
            self.erster += 1;
        }
        self.punkte.push_back(p);
        if p.inhalt() {
            self.letzter_inhalt = Some(n);
        }
        let gezaehlt = self.alles_an && self.alles.schieben(&p);
        // Zacken: eine Spitze der Minderung, die ZACKE_FENSTER Punkte lang nicht übertroffen wird.
        // Auf der fallenden Flanke danach entsteht keine neue: Dazu muss die Minderung erst
        // wieder um ZACKE_MIN_DB über ihr Tal steigen.
        let g = p.minderung_db;
        match self.kandidat {
            Some(k) if g > k.db => self.kandidat = Some(Zacke { n, db: g }),
            Some(k) if n - k.n >= ZACKE_FENSTER => {
                self.zacken.push_back(k);
                if gezaehlt {
                    self.alles.zacke(k.db, n - k.n);
                }
                self.kandidat = None;
                self.tal = g;
            }
            Some(_) => {}
            None => {
                self.tal = self.tal.min(g);
                if g >= ZACKE_MIN_DB && g > self.tal + ZACKE_MIN_DB {
                    self.kandidat = Some(Zacke { n, db: g });
                }
            }
        }
        while self.zacken.front().is_some_and(|z| z.n < self.erster) {
            self.zacken.pop_front();
        }
    }

    /// Neues aus dem Verlauf des Rechenkerns holen. Liefert die Zahl der neuen Punkte.
    pub fn lesen(&mut self, v: &Verlauf, puffer: &mut Vec<VerlaufPunkt>) -> usize {
        let stand = v.stand();
        if stand < self.gelesen {
            // der Rechenkern hat neu begonnen (Gerät neu angelegt): weiter ab seinem Anfang
            self.gelesen = 0;
        }
        if stand == self.gelesen {
            return 0;
        }
        puffer.clear();
        self.gelesen = v.lesen_ab(self.gelesen, puffer);
        for p in puffer.iter() {
            self.schieben(Punkt::von(p));
        }
        puffer.len()
    }

    /// Den Kopf um `dt` Sekunden weiterführen: mit der Uhr, sanft an das Ende des Speichers
    /// herangeführt, nie darüber hinaus. Liefert `true`, solange er sich bewegt.
    pub fn kopf_fuehren(&mut self, dt: f32) -> bool {
        let ende = self.ende() as f64;
        let vorher = self.kopf;
        if (ende - self.kopf).abs() > PUNKTE_JE_S * 0.5 || self.kopf > ende {
            // weit weg (Pause, Neubeginn): springen statt nachlaufen
            self.kopf = ende;
        } else if self.kopf < ende {
            let dt = dt.clamp(0.0, 0.1) as f64;
            // Sollabstand zum Ende: ein Vorrat, damit der Kopf zwischen zwei Blöcken nicht anstößt (80 ms)
            let ziel = ende - KOPF_VORRAT;
            let mut k = self.kopf + dt * PUNKTE_JE_S;
            k += (ziel - k) * (1.0 - (-dt / 0.35).exp());
            // steht der Rechenkern, läuft der Kopf den Rest aus
            self.kopf = k.max(vorher + dt * PUNKTE_JE_S * 0.25).min(ende);
        }
        self.kopf != vorher
    }

    /// Den Kopf bis zur Zeit `jetzt` (Sekunden der Oberfläche) führen. Mehrere Ansichten desselben
    /// Limiters (Fenster, Kurzfassung) dürfen in einem Bild fragen: Geführt wird nur einmal.
    /// Liefert, ob sich der Kopf in diesem Bild bewegt hat.
    pub fn kopf_bis(&mut self, jetzt: f64) -> bool {
        let dt = jetzt - self.kopf_zeit;
        if dt.abs() >= 0.004 {
            self.kopf_zeit = jetzt;
            self.kopf_bewegt = self.kopf_fuehren(dt.clamp(0.0, 0.1) as f32);
        }
        self.kopf_bewegt
    }

    /// Spalten für die Punkte `von` bis `bis` (ausschließlich), je `m` Punkte eine Spalte, an
    /// Vielfachen von `m` ausgerichtet. `ziel` bekommt je Spalte ihre Nummer `k` (sie beginnt
    /// beim Punkt `k·m`) und ihren Inhalt; Spalten ohne Punkte fehlen.
    pub fn spalten(&self, von: i64, bis: i64, m: u64, ziel: &mut Vec<(u64, Punkt)>) {
        ziel.clear();
        let m = m.max(1);
        let a = (von.max(self.erster as i64).max(0) as u64) / m * m;
        let b = (bis.max(0) as u64).min(self.ende());
        let mut n = a.max(self.erster);
        while n < b {
            let k = n / m;
            let grenze = ((k + 1) * m).min(b);
            let mut s = self.punkte[(n - self.erster) as usize];
            for i in n + 1..grenze {
                s.dazu(&self.punkte[(i - self.erster) as usize]);
            }
            ziel.push((k, s));
            n = grenze;
        }
    }

    /// Liegt ab dem Punkt `von` etwas, das man sähe (oder das gleich ins Bild läuft: Der Kopf
    /// der Anzeige liegt etwas hinter dem Ende des Speichers)?
    pub fn inhalt_ab(&self, von: f64) -> bool {
        self.letzter_inhalt.is_some_and(|n| (n as f64) >= von)
    }
}

/// Welche Zacken ein Schild bekommen: die tiefste zuerst, jede weitere nur mit mindestens
/// `abstand` Punkten zu allen schon gewählten. Das Ergebnis hängt nur von den Zacken ab, nicht
/// vom Bildschirm; beim Laufen wandern die Schilder deshalb mit, ohne zu springen.
pub fn schilder(zacken: impl Iterator<Item = Zacke>, abstand: f64) -> Vec<Zacke> {
    let mut alle: Vec<Zacke> = zacken.filter(|z| z.db >= ZACKE_MIN_DB).collect();
    alle.sort_by(|a, b| b.db.total_cmp(&a.db).then(a.n.cmp(&b.n)));
    let mut wahl: Vec<Zacke> = Vec::new();
    for z in alle {
        if wahl.iter().all(|w| (w.n as f64 - z.n as f64).abs() >= abstand) {
            wahl.push(z);
        }
    }
    wahl
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(ein_db: f32, gr: f32) -> Punkt {
        Punkt { ein_db, aus_db: ein_db.min(0.0), minderung_db: gr, lufs: [-14.0, -15.0, -16.0] }
    }

    #[test]
    fn eingang_steht_vor_der_verstaerkung() {
        // nach der Verstärkung +6 dBFS, davor −4 dBFS: gezeigt wird der Wert davor, den der
        // Rechenkern mitliefert
        let roh = VerlaufPunkt { ein: 2.0, aus: 0.5, minderung_db: 6.0, lufs: -12.0, lufs_kurzzeit: -13.0, lufs_integriert: -14.0, ein_roh: 0.630_957 };
        let q = Punkt::von(&roh);
        assert!((q.ein_db + 4.0).abs() < 1e-3 && (q.aus_db + 6.0206).abs() < 1e-3);
        assert_eq!((q.minderung_db, q.lufs), (6.0, [-12.0, -13.0, -14.0]));
        // Stille bleibt Stille, NaN wird keine Minderung
        let still = Punkt::von(&VerlaufPunkt { minderung_db: f32::NAN, ..Default::default() });
        assert!(!still.inhalt() && still.ein_db < -190.0 && still.minderung_db == 0.0);
    }

    #[test]
    fn spalten_sind_an_der_zeit_ausgerichtet_und_verlieren_keine_spitze() {
        let mut s = Speicher::default();
        for i in 0..100u32 {
            // eine einzelne Spitze bei Punkt 37
            s.schieben(p(if i == 37 { -1.0 } else { -30.0 }, 0.0));
        }
        let mut a = Vec::new();
        let mut b = Vec::new();
        // dasselbe Fenster, um drei Punkte verschoben: Die Spitze bleibt in Spalte 37 / 5 = 7
        s.spalten(10, 90, 5, &mut a);
        s.spalten(13, 93, 5, &mut b);
        for liste in [&a, &b] {
            let spitze: Vec<u64> = liste.iter().filter(|(_, q)| q.ein_db > -2.0).map(|(k, _)| *k).collect();
            assert_eq!(spitze, [7], "die Spitze ist verschwunden oder gewandert");
        }
        // gemeinsame Spalten haben in beiden Bildern denselben Inhalt (nichts flimmert)
        for (k, q) in &a {
            if let Some((_, r)) = b.iter().find(|(kb, _)| kb == k)
                && *k >= 3
                && *k < 18
            {
                assert_eq!(q, r, "Spalte {k} ändert sich beim Laufen");
            }
        }
        // die letzte, angefangene Spalte enthält, was schon da ist
        s.spalten(0, 1000, 8, &mut a);
        assert_eq!(a.len(), 13);
        assert_eq!(a.last().unwrap().0, 12);
    }

    #[test]
    fn speicher_haelt_die_letzten_punkte() {
        let mut s = Speicher::default();
        for i in 0..KAPAZITAET + 500 {
            s.schieben(p(-20.0 - (i % 7) as f32, 0.0));
        }
        assert_eq!((s.erster(), s.ende()), (500, (KAPAZITAET + 500) as u64));
        assert!(s.punkt(499).is_none() && s.punkt(500).is_some());
        assert_eq!(s.letzter_inhalt, Some(s.ende() - 1));
        assert!(s.inhalt_ab(s.ende() as f64 - 10.0));
        for _ in 0..50 {
            s.schieben(Punkt::LEER);
        }
        assert!(!s.inhalt_ab(s.ende() as f64 - 10.0), "Stille gilt als Inhalt");
    }

    #[test]
    fn lesen_holt_nur_das_neue_und_uebersteht_einen_neubeginn() {
        let t = osynth_geraete::Geteilt::neu(&osynth_modell::EigenArt::Limiter.standard());
        let v = &t.anzeige.limiter.verlauf;
        let mut s = Speicher::default();
        let mut puffer = Vec::new();
        assert_eq!(s.lesen(v, &mut puffer), 0);
        for _ in 0..40 {
            v.schieben(VerlaufPunkt { ein: 0.5, ein_roh: 0.5, aus: 0.5, ..Default::default() });
        }
        assert_eq!(s.lesen(v, &mut puffer), 40);
        assert_eq!(s.lesen(v, &mut puffer), 0);
        // nach der Verstärkung 0 dBFS, davor −6 dBFS: gezeigt wird der Wert davor
        v.schieben(VerlaufPunkt { ein: 1.0, ein_roh: 0.501_187, aus: 1.0, ..Default::default() });
        assert_eq!(s.lesen(v, &mut puffer), 1);
        assert_eq!(s.ende(), 41);
        assert!((s.punkt(40).unwrap().ein_db + 6.0).abs() < 1e-4);
        // ein neu angelegtes Gerät zählt wieder ab null: Der Speicher läuft weiter
        let t2 = osynth_geraete::Geteilt::neu(&osynth_modell::EigenArt::Limiter.standard());
        for _ in 0..5 {
            t2.anzeige.limiter.verlauf.schieben(VerlaufPunkt { ein: 0.25, ein_roh: 0.25, aus: 0.25, ..Default::default() });
        }
        assert_eq!(s.lesen(&t2.anzeige.limiter.verlauf, &mut puffer), 5);
        assert_eq!(s.ende(), 46);
    }

    #[test]
    fn kopf_laeuft_gleichmaessig_obwohl_die_punkte_in_bloecken_kommen() {
        let mut s = Speicher::default();
        // Vorlauf: eine Sekunde Material, der Kopf rastet ein
        for _ in 0..400 {
            s.schieben(p(-12.0, 0.0));
        }
        s.kopf_fuehren(1.0 / 60.0);
        let mut schritte = Vec::new();
        // 3 s lang alle 21,3 ms ein Block von 8,53 Punkten (1024 Samples bei 48 kHz), 60 Bilder je Sekunde
        let (mut zeit_block, mut rest) = (0.0f64, 0.0f64);
        for bild in 0..180 {
            let t = bild as f64 / 60.0;
            while zeit_block <= t {
                rest += 1024.0 / 48_000.0 * PUNKTE_JE_S;
                while rest >= 1.0 {
                    s.schieben(p(-12.0, 0.0));
                    rest -= 1.0;
                }
                zeit_block += 1024.0 / 48_000.0;
            }
            let vorher = s.kopf;
            assert!(s.kopf_fuehren(1.0 / 60.0));
            if bild >= 60 {
                schritte.push(s.kopf - vorher);
            }
            assert!(s.kopf <= s.ende() as f64);
        }
        // eingeschwungen: je Bild 6,67 Punkte, kaum Schwankung (roh wären es 0 bis 17)
        let mittel = schritte.iter().sum::<f64>() / schritte.len() as f64;
        let (min, max) = schritte.iter().fold((f64::MAX, f64::MIN), |(a, b), x| (a.min(*x), b.max(*x)));
        assert!((mittel - PUNKTE_JE_S / 60.0).abs() < 0.1, "mittlerer Schritt {mittel}");
        assert!(max - min < 1.2, "der Kopf ruckt: Schritte von {min} bis {max}");
        // der Rechenkern steht: Der Kopf läuft aus und bleibt am Ende stehen
        let mut bilder = 0;
        while s.kopf_fuehren(1.0 / 60.0) {
            bilder += 1;
            assert!(bilder < 60, "der Kopf kommt nicht zur Ruhe");
        }
        assert_eq!(s.kopf, s.ende() as f64);
    }

    #[test]
    fn zacken_finden_spitzen_aber_keine_flanken() {
        let mut s = Speicher::default();
        // zwei Zacken mit langer fallender Flanke, dazwischen Ruhe
        let form = |i: i64, mitte: i64, tiefe: f32| -> f32 {
            let d = i - mitte;
            if d < -4 { 0.0 } else if d <= 0 { tiefe * (1.0 + d as f32 / 4.0) } else { tiefe * (-(d as f32) / 120.0).exp() }
        };
        for i in 0..1200i64 {
            s.schieben(p(-3.0, form(i, 100, 6.0).max(form(i, 700, 2.5))));
        }
        let z: Vec<(u64, f32)> = s.zacken.iter().map(|z| (z.n, z.db)).collect();
        assert_eq!(z.len(), 2, "auf der fallenden Flanke entstehen Zacken: {z:?}");
        assert_eq!((z[0].0, z[1].0), (100, 700));
        assert!((z[0].1 - 6.0).abs() < 1e-4 && (z[1].1 - 2.5).abs() < 0.2);
        // Schilder: die tiefste zuerst, nahe kleinere fallen weg
        let alle = [Zacke { n: 100, db: 6.0 }, Zacke { n: 180, db: 3.0 }, Zacke { n: 700, db: 2.5 }, Zacke { n: 720, db: 0.05 }];
        let wahl = schilder(alle.into_iter(), 400.0);
        assert_eq!(wahl.iter().map(|z| z.n).collect::<Vec<_>>(), [100, 700]);
        assert_eq!(schilder(alle.into_iter(), 50.0).len(), 3, "unter 0,1 dB gibt es kein Schild");
    }

    #[test]
    fn alles_verdichtet_und_ruht_bei_stille() {
        let mut a = Alles::default();
        a.beginnen(0);
        // erste Füllung: 2 Punkte je Spalte
        for i in 0..(ALLES_SPALTEN as u64 * 2 - 2) {
            assert!(a.schieben(&p(if i == 1000 { -0.5 } else { -20.0 }, 0.0)));
        }
        assert_eq!((a.m, a.spalten.len()), (2, ALLES_SPALTEN - 1));
        for _ in 0..2 {
            a.schieben(&p(-20.0, 0.0));
        }
        // voll: zusammengelegt, die Spitze ist noch da (Punkt 1000 → Spalte 250)
        assert_eq!((a.m, a.spalten.len()), (4, ALLES_SPALTEN / 2));
        assert!((a.spalten[250].ein_db + 0.5).abs() < 1e-6);
        assert!((a.gefuellt() - 0.5).abs() < 1e-3);
        // Stille: zwei Sekunden lang zählt sie mit, danach ruht die Sammlung
        let vorher = a.laenge;
        let mut gezaehlt = 0;
        for _ in 0..3000 {
            if a.schieben(&Punkt::LEER) {
                gezaehlt += 1;
            }
        }
        assert_eq!((gezaehlt, a.laenge), (ALLES_STILLE, vorher + ALLES_STILLE));
        assert!(a.schieben(&p(-6.0, 0.0)), "nach der Stille läuft die Sammlung nicht weiter");
    }
}
