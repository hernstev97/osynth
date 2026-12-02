//! Projektzeit (OSY-107, wie der Projekttimer in FL Studio): zwei Zähler je Projekt.
//!
//! * **Geöffnet:** so lange war das Projekt in OSYNTH offen, gleich was geschah.
//! * **Gearbeitet:** so lange davon wurde gearbeitet. Das gilt, solange etwas läuft oder
//!   klingt (Wiedergabe, Aufnahme, Vorhören, Ton am Master) oder die letzte Eingabe höchstens
//!   [`LEERLAUF_SCHWELLE`] her ist.
//!
//! Dieses Modul zählt nur ([`Projektzeit`]) und schreibt Zeiten als Text ([`text`]). Abgelegt
//! wird im Projektordner neben den Versionen (`projektstand::arbeitszeit`), nicht im
//! Projektstand: Die Zeit läuft über Versionen fort und macht das Projekt nicht „ungesichert“.
//! Die Anzeige steht im Projektmenü (`kopf.rs`), die Kopfzeile bleibt unverändert (Stevens
//! Entscheidung vom 2.12.).
//!
//! ## Warum eine Minute
//! Zwischen zwei Handgriffen liegt beim Arbeiten oft eine Pause: hinhören, überlegen, im
//! Plugin-Fenster nach einem Klang suchen. Solche Pausen dauern Sekunden, selten länger als
//! eine Minute. Wer länger nichts anfasst und nichts hört, ist weg vom Platz. Die Schwelle
//! steht an einer Stelle und ist leicht zu ändern.
//!
//! Gezählt wird mit der Uhr des Systems, die im Ruhezustand des Rechners stehen bleibt
//! (`Instant`): Ein über Nacht zugeklappter Rechner zählt nicht als geöffnet.
use projektstand::Arbeitszeit;
use std::time::{Duration, Instant};

/// So lange nach der letzten Eingabe zählt die Zeit noch als gearbeitet.
pub const LEERLAUF_SCHWELLE: Duration = Duration::from_secs(60);

/// Ton am Master ab diesem Spitzenpegel (linear, −60 dBFS) gilt als „es klingt etwas“.
pub const TON_SCHWELLE: f32 = 0.001;

/// Die laufenden Zähler eines geöffneten Projekts.
#[derive(Clone, Debug)]
pub struct Projektzeit {
    geoeffnet: Duration,
    aktiv: Duration,
    /// Zeitpunkt des letzten [`tick`](Self::tick)
    zuletzt: Option<Instant>,
    /// bis hierhin zählt die Zeit als gearbeitet (letzte Tätigkeit + Schwelle)
    aktiv_bis: Option<Instant>,
}

impl Projektzeit {
    /// Weiterzählen ab dem Stand aus dem Projektordner.
    pub fn neu(stand: Arbeitszeit) -> Projektzeit {
        Projektzeit { geoeffnet: Duration::from_secs(stand.geoeffnet_s), aktiv: Duration::from_secs(stand.aktiv_s.min(stand.geoeffnet_s)), zuletzt: None, aktiv_bis: None }
    }

    /// Einmal je Bild: Zeit seit dem letzten Aufruf verbuchen. `taetig`: In diesem Bild gab es
    /// eine Eingabe, oder es läuft oder klingt etwas. Der erste Aufruf setzt nur den Anfang.
    pub fn tick(&mut self, jetzt: Instant, taetig: bool) {
        if let Some(vorher) = self.zuletzt {
            self.geoeffnet += jetzt.saturating_duration_since(vorher);
            if let Some(bis) = self.aktiv_bis {
                self.aktiv += jetzt.min(bis).saturating_duration_since(vorher);
            }
        }
        if taetig {
            self.aktiv_bis = Some(jetzt + LEERLAUF_SCHWELLE);
        }
        self.zuletzt = Some(jetzt);
    }

    /// Stand in ganzen Sekunden (für die Anzeige und zum Ablegen).
    pub fn stand(&self) -> Arbeitszeit {
        let geoeffnet_s = self.geoeffnet.as_secs();
        Arbeitszeit { geoeffnet_s, aktiv_s: self.aktiv.as_secs().min(geoeffnet_s) }
    }

    /// Zählt „Gearbeitet“ zum Zeitpunkt `jetzt` noch weiter?
    pub fn arbeitet(&self, jetzt: Instant) -> bool {
        self.aktiv_bis.is_some_and(|bis| jetzt < bis)
    }
}

/// Dauer als „0:04:12“, „12:34:56“, „123:45:06“ (Stunden ohne führende Null).
pub fn text(sekunden: u64) -> String {
    format!("{}:{:02}:{:02}", sekunden / 3600, sekunden / 60 % 60, sekunden % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    #[test]
    fn geoeffnet_zaehlt_immer_gearbeitet_nur_mit_taetigkeit() {
        let t0 = Instant::now();
        let mut z = Projektzeit::neu(Arbeitszeit::default());
        z.tick(t0, false);
        assert_eq!(z.stand(), Arbeitszeit::default(), "der erste Aufruf setzt nur den Anfang");
        // fünf Minuten offen, nie etwas angefasst
        z.tick(t0 + s(300), false);
        assert_eq!(z.stand(), Arbeitszeit { geoeffnet_s: 300, aktiv_s: 0 });
        assert!(!z.arbeitet(t0 + s(300)));
    }

    #[test]
    fn eingaben_in_kurzen_abstaenden_zaehlen_durch() {
        let t0 = Instant::now();
        let mut z = Projektzeit::neu(Arbeitszeit::default());
        // alle 20 s ein Handgriff, zehn Minuten lang
        for i in 0..=30 {
            z.tick(t0 + s(20 * i), true);
        }
        assert_eq!(z.stand(), Arbeitszeit { geoeffnet_s: 600, aktiv_s: 600 });
        assert!(z.arbeitet(t0 + s(600 + 59)));
        assert!(!z.arbeitet(t0 + s(600 + 60)));
    }

    #[test]
    fn nach_der_schwelle_steht_gearbeitet_still() {
        let t0 = Instant::now();
        let mut z = Projektzeit::neu(Arbeitszeit::default());
        z.tick(t0, true);
        // die App zeichnet weiter (alle 200 ms), niemand fasst etwas an
        let mut t = t0;
        while t < t0 + s(600) {
            t += Duration::from_millis(200);
            z.tick(t, false);
        }
        let stand = z.stand();
        assert_eq!(stand.geoeffnet_s, 600);
        assert_eq!(stand.aktiv_s, LEERLAUF_SCHWELLE.as_secs(), "nach der letzten Eingabe zählt genau die Schwelle");
        // dann wieder eine Eingabe: Die Pause dazwischen kommt nicht nachträglich dazu
        z.tick(t + s(1), true);
        z.tick(t + s(11), false);
        assert_eq!(z.stand(), Arbeitszeit { geoeffnet_s: 611, aktiv_s: 70 });
    }

    #[test]
    fn eine_lange_luecke_zwischen_zwei_bildern_zaehlt_nur_bis_zur_schwelle() {
        // Fenster verdeckt: Zwischen zwei Bildern liegt eine Stunde
        let t0 = Instant::now();
        let mut z = Projektzeit::neu(Arbeitszeit::default());
        z.tick(t0, true);
        z.tick(t0 + s(3600), true);
        assert_eq!(z.stand(), Arbeitszeit { geoeffnet_s: 3600, aktiv_s: 60 });
    }

    #[test]
    fn wiedergabe_zaehlt_ohne_eingabe() {
        let t0 = Instant::now();
        let mut z = Projektzeit::neu(Arbeitszeit::default());
        // 3 Minuten Wiedergabe: jedes Bild meldet „es läuft etwas“
        for i in 0..=180 {
            z.tick(t0 + s(i), true);
        }
        assert_eq!(z.stand(), Arbeitszeit { geoeffnet_s: 180, aktiv_s: 180 });
    }

    #[test]
    fn zaehlt_ab_dem_gespeicherten_stand_weiter() {
        let t0 = Instant::now();
        let mut z = Projektzeit::neu(Arbeitszeit { geoeffnet_s: 7200, aktiv_s: 3600 });
        assert_eq!(z.stand(), Arbeitszeit { geoeffnet_s: 7200, aktiv_s: 3600 });
        z.tick(t0, true);
        z.tick(t0 + s(30), false);
        assert_eq!(z.stand(), Arbeitszeit { geoeffnet_s: 7230, aktiv_s: 3630 });
        // Bruchteile gehen im Speicher nicht verloren: 4 × 0,3 s = 1 s
        let mut z = Projektzeit::neu(Arbeitszeit::default());
        for i in 0..=4 {
            z.tick(t0 + Duration::from_millis(300 * i), true);
        }
        assert_eq!(z.stand(), Arbeitszeit { geoeffnet_s: 1, aktiv_s: 1 });
    }

    #[test]
    fn uhr_die_rueckwaerts_geht_zaehlt_nichts() {
        let t0 = Instant::now() + s(100);
        let mut z = Projektzeit::neu(Arbeitszeit::default());
        z.tick(t0, true);
        z.tick(t0 - s(50), true);
        assert_eq!(z.stand(), Arbeitszeit::default());
    }

    #[test]
    fn zeiten_als_text() {
        assert_eq!(text(0), "0:00:00");
        assert_eq!(text(252), "0:04:12");
        assert_eq!(text(45_296), "12:34:56");
        assert_eq!(text(445_506), "123:45:06");
    }
}
