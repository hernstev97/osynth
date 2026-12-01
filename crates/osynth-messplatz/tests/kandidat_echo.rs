//! Kandidat `echo`: Plugin-Prozess ohne Plugin. Prüft den Weg über den gemeinsamen Speicher
//! (bitgleich), die abgelesene Blockzeit und das Verhalten bei Ausfall.
mod kandidat_hilfe;
use kandidat_hilfe::rauschen;
use osynth_messplatz::kandidat::plugin::PluginKandidat;
use osynth_messplatz::kandidat::{Kandidat, oeffnen};

#[test]
fn echo_ist_bitgleich_bei_jeder_blockgroesse() {
    for block in [64usize, 512, 4096] {
        let mut k = oeffnen("echo", 48_000, block).unwrap();
        assert_eq!((k.abtastrate(), k.blockgroesse(), k.latenz()), (48_000, block, 0));
        k.neu_starten().unwrap();
        // viele Blöcke, Länge kein Vielfaches der Blockgröße
        let n = 37 * block + block / 2 + 13;
        let ein = rauschen(n, block as u64);
        let aus = k.rechnen(&ein).unwrap();
        assert_eq!(aus.l.len(), n);
        assert!(aus == ein, "Blockgröße {block}: Ausgang weicht vom Eingang ab");
        assert_eq!(k.blockzeiten_ns().len(), 38, "37 volle Blöcke und ein Rest");
        // zwei Aufrufe hintereinander sind ein langes Signal
        let aus2 = k.rechnen(&ein).unwrap();
        assert!(aus2 == ein);
        let info = k.info();
        assert_eq!((info.name.as_str(), info.spec.as_str()), ("Echo (ohne Plugin)", "echo"));
        assert!(info.parameter.is_empty() && info.zustand_sha256.is_none());
        assert!(k.cpu_sekunden().is_some());
    }
}

#[test]
fn echo_mit_last_zeigt_die_blockzeit() {
    // Toleranzen, Abschnitt 8: Median zwischen Last und Last + 5 µs + 1 %
    for last_us in [100u64, 500] {
        let mut k = oeffnen(&format!("echo:{last_us}"), 48_000, 512).unwrap();
        k.neu_starten().unwrap();
        k.rechnen(&rauschen(301 * 512, 1)).unwrap();
        let mut z: Vec<u64> = k.blockzeiten_ns()[10..].to_vec();
        z.sort_unstable();
        let median = z[z.len() / 2];
        let (unten, oben) = (last_us * 1000, last_us * 1000 + 5_000 + last_us * 10);
        assert!((unten..=oben).contains(&median), "echo:{last_us}: Median {median} ns nicht in {unten}…{oben} ns");
    }
}

#[test]
fn unbekannte_beschreibung_nennt_die_erlaubten() {
    let e = oeffnen("lv2:/irgendwo", 48_000, 512).err().unwrap();
    for form in ["clap:<pfad>", "vst3:<pfad>", "echo[:<µs>]", "eigen:kanal-eq", "eigen:kompressor", "referenz:<json>"] {
        assert!(e.contains(form), "{form} fehlt in: {e}");
    }
    assert!(oeffnen("clap:/gibt/es/nicht.clap", 48_000, 512).err().unwrap().contains("nicht gefunden"));
    assert!(oeffnen("echo", 48_000, 4097).err().unwrap().contains("4096"));
    assert!(oeffnen("echo", 48_000, 0).is_err());
    assert!(oeffnen("eigen:hall", 48_000, 512).err().unwrap().contains("eigen:kanal-eq"));
}

#[test]
fn echo_hat_keine_parameter_aber_einen_zustand() {
    let mut k = PluginKandidat::oeffnen("echo", 44_100, 256).unwrap();
    assert!(k.parameter().unwrap().is_empty());
    assert!(k.parameter_setzen(1, 0.5).unwrap_err().contains("gibt es nicht"));
    assert!(k.parameter_setzen_text(1, "50 %").is_err());
    assert!(k.parameter_text(1, 0.5).is_err());
    assert_eq!(k.zustand_holen().unwrap(), b"echo");
    k.zustand_setzen(b"irgendwas").unwrap();
    // SHA-256 von „irgendwas“
    let sha = k.info().zustand_sha256.unwrap();
    assert_eq!(sha.len(), 64);
    let pid = k.pid().unwrap();
    k.neu_starten().unwrap();
    assert_ne!(k.pid().unwrap(), pid, "echter Neustart: neuer Prozess");
    assert_eq!(k.starts(), 2);
    assert_eq!(k.info().zustand_sha256.unwrap(), sha, "Zustand bleibt über den Neustart gemerkt");
}

#[test]
fn schnelle_betriebsart_behaelt_den_prozess() {
    let mut k = PluginKandidat::oeffnen("echo", 48_000, 512).unwrap();
    k.einlauf_setzen(0.1);
    k.schnell_setzen(true);
    let pid = k.pid().unwrap();
    k.neu_starten().unwrap();
    k.neu_starten().unwrap();
    assert_eq!(k.pid().unwrap(), pid);
    assert_eq!(k.starts(), 1);
    let ein = rauschen(5000, 3);
    assert!(k.rechnen(&ein).unwrap() == ein);
    k.schnell_setzen(false);
    k.neu_starten().unwrap();
    assert_ne!(k.pid().unwrap(), pid);
}

#[test]
fn toter_prozess_ist_ein_fehler_und_keine_luecke() {
    let mut k = PluginKandidat::oeffnen("echo", 48_000, 512).unwrap();
    k.neu_starten().unwrap();
    let ein = rauschen(4 * 512, 7);
    assert!(k.rechnen(&ein).unwrap() == ein);
    // Prozess von außen beenden
    let pid = k.pid().unwrap() as i32;
    unsafe { libc::kill(pid, libc::SIGKILL) };
    let e = k.rechnen(&ein).unwrap_err();
    assert!(e.contains("beendet"), "{e}");
    // danach bleibt es ein Fehler mit klarem Text, bis neu gestartet wird
    let e = k.rechnen(&ein).unwrap_err();
    assert!(e.contains("läuft nicht") && e.contains("neu_starten"), "{e}");
    assert!(k.parameter().is_err());
    assert!(k.cpu_sekunden().is_none());
    // auch die schnelle Betriebsart startet dann einen neuen Prozess
    k.schnell_setzen(true);
    k.neu_starten().unwrap();
    assert!(k.rechnen(&ein).unwrap() == ein);
}

#[test]
fn verpasste_frist_ist_ein_fehler() {
    // 20 ms Last je Block, Frist 5 ms
    let mut k = PluginKandidat::oeffnen("echo:20000", 48_000, 512).unwrap();
    k.frist_setzen(std::time::Duration::from_millis(5));
    let e = k.rechnen(&rauschen(1024, 1)).unwrap_err();
    assert!(e.contains("kam nicht innerhalb"), "{e}");
    assert!(k.pid().is_none(), "nach verpasster Frist läuft kein Prozess mehr");
}
