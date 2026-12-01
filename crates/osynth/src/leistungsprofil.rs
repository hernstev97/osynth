//! Leistungsprofil des Systems halten, solange OSYNTH läuft (OSY-90).
//!
//! **Warum:** Im Profil „Ausgewogen“ taktet der Prozessor bei Audio-Last nicht hoch. Audio ist
//! stoßweise Arbeit (ein paar Millisekunden rechnen, dann warten), das sieht für die
//! Taktregelung nach wenig Last aus. Gemessen am 1.12.2026 auf dem i7-13700F (`intel_pstate`,
//! „balance_performance“): Serum 2 brauchte für denselben Block bis zu 4,5 ms statt 1,8 ms,
//! der ganze Audio-Block im Mittel 39 % statt 16 % der Blockdauer. Das war die Hauptursache
//! für das Knistern schon bei kleinen Projekten (`docs/leistung-knistern-2026-12-01.md`).
//!
//! **Wie:** über den `power-profiles-daemon` (bzw. `tuned-ppd`), denselben Weg wie Spiele:
//! ein *gehaltenes* Profil („performance“) gilt nur, solange der Halter lebt. Es wird nichts
//! dauerhaft im System verstellt; die Energieanzeige von Plasma zeigt, dass OSYNTH das Profil
//! hält. Wählt der Nutzer dort von Hand ein anderes Profil, endet das Halten (der Daemon gibt es
//! frei), und OSYNTH nimmt es nicht wieder.
//!
//! Umsetzung ohne eigene D-Bus-Anbindung: `powerprofilesctl launch -p performance … -- cat`
//! als Kindprozess, dessen Eingabe eine Röhre von OSYNTH ist. `launch` hält das Profil, solange
//! das gestartete Kommando läuft; `cat` läuft, solange die Röhre offen ist. Endet OSYNTH, auch
//! durch Absturz oder `kill -9`, schließt der Kernel die Röhre, `cat` endet und das Profil ist
//! wieder frei. Fehlt `powerprofilesctl`, bleibt alles wie bisher ([`Stand::NichtVerfuegbar`]).
use std::process::{Child, Command, Stdio};

/// Grund, den die Energieanzeige des Systems zeigt.
const GRUND: &str = "Echtzeit-Audio";
const APP_ID: &str = "osynth";

/// Ob das Profil gehalten wird.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stand {
    /// Der Halter läuft: Das System steht auf „Leistung“ (bis der Nutzer es von Hand ändert)
    Gehalten,
    /// `powerprofilesctl` fehlt oder hat abgelehnt; mit Klartext für die Einstellungen
    NichtVerfuegbar(String),
}

/// Hält das Leistungsprofil, solange es lebt. Beim Freigeben endet das Halten sofort.
pub struct Halter {
    kind: Option<Child>,
    stand: Stand,
}

/// Das Kommando, das das Profil hält (ohne die Röhre).
pub fn befehl() -> Command {
    let mut c = Command::new("powerprofilesctl");
    c.args(["launch", "--profile", "performance", "--reason", GRUND, "--appid", APP_ID, "--", "cat"]);
    c
}

impl Halter {
    /// Leistungsprofil anfordern. Blockiert nicht: Der Daemon wird im Kindprozess gefragt.
    pub fn starten() -> Halter {
        Halter::mit(befehl())
    }

    /// Wie [`Halter::starten`], mit einem beliebigen Kommando, das bis zum Ende seiner Eingabe
    /// läuft (Tests).
    pub fn mit(mut c: Command) -> Halter {
        match c.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
            Ok(kind) => Halter { kind: Some(kind), stand: Stand::Gehalten },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Halter { kind: None, stand: Stand::NichtVerfuegbar("powerprofilesctl fehlt (Paket power-profiles-daemon)".into()) },
            Err(e) => Halter { kind: None, stand: Stand::NichtVerfuegbar(e.to_string()) },
        }
    }

    /// Aktueller Stand. Ist der Kindprozess von selbst zu Ende (kein Daemon, Profil
    /// „performance“ gibt es nicht), gilt das Halten als nicht verfügbar.
    pub fn stand(&mut self) -> Stand {
        if let Some(k) = self.kind.as_mut()
            && let Ok(Some(status)) = k.try_wait()
        {
            self.kind = None;
            self.stand = Stand::NichtVerfuegbar(if status.success() { "vom System freigegeben".into() } else { "das System bietet kein Leistungsprofil an".into() });
        }
        self.stand.clone()
    }

    /// Prozess-ID des Halters (Tests).
    pub fn pid(&self) -> Option<u32> {
        self.kind.as_ref().map(|k| k.id())
    }
}

impl Drop for Halter {
    fn drop(&mut self) {
        let Some(mut k) = self.kind.take() else { return };
        // Röhre schließen: `cat` sieht das Ende der Eingabe, `launch` gibt das Profil frei
        drop(k.stdin.take());
        let bis = std::time::Instant::now() + std::time::Duration::from_secs(2);
        loop {
            match k.try_wait() {
                Ok(Some(_)) | Err(_) => return,
                Ok(None) if std::time::Instant::now() > bis => {
                    let _ = k.kill();
                    let _ = k.wait();
                    return;
                }
                Ok(None) => std::thread::sleep(std::time::Duration::from_millis(10)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lebt(pid: u32) -> bool {
        // Signal 0: nur prüfen, ob es den Prozess gibt
        unsafe { libc::kill(pid as i32, 0) == 0 }
    }

    /// Der Halter lebt genau so lange wie das Objekt: Nach dem Freigeben ist der Kindprozess
    /// weg (und damit das gehaltene Profil). Mit `cat` statt `powerprofilesctl`, damit der Test
    /// nichts am System verstellt.
    #[test]
    fn halter_endet_mit_dem_objekt() {
        let mut h = Halter::mit(Command::new("cat"));
        let pid = h.pid().expect("cat startet");
        assert_eq!(h.stand(), Stand::Gehalten);
        assert!(lebt(pid));
        drop(h);
        assert!(!lebt(pid), "Halter läuft nach dem Freigeben weiter");
    }

    /// Endet das Kommando von selbst (Daemon lehnt ab), meldet der Halter „nicht verfügbar“.
    #[test]
    fn abgelehnt_ist_nicht_verfuegbar() {
        let mut h = Halter::mit(Command::new("false"));
        let bis = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while h.stand() == Stand::Gehalten && std::time::Instant::now() < bis {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(matches!(h.stand(), Stand::NichtVerfuegbar(_)));
    }

    #[test]
    fn fehlendes_programm_ist_nicht_verfuegbar() {
        let mut h = Halter::mit(Command::new("/gibt/es/nicht/powerprofilesctl"));
        assert!(matches!(h.stand(), Stand::NichtVerfuegbar(_)));
        assert!(h.pid().is_none());
    }

    /// Das Kommando hält „performance“ und endet mit seiner Eingabe.
    #[test]
    fn befehl_haelt_performance_bis_eingabe_endet() {
        let c = befehl();
        assert_eq!(c.get_program(), "powerprofilesctl");
        let a: Vec<String> = c.get_args().map(|x| x.to_string_lossy().to_string()).collect();
        assert_eq!(a, ["launch", "--profile", "performance", "--reason", "Echtzeit-Audio", "--appid", "osynth", "--", "cat"]);
    }
}
