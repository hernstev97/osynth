//! Clip- und Notenoperationen ohne Bild (Teilen, Kopieren, Löschen, Ränder, Quantisieren).
//! Arrangement und Pianoroll rufen nur diese Funktionen auf, damit alles testbar bleibt.
use osynth_modell::{AudioClip, Clip, ClipInhalt, MidiClip, Note, Projekt, Schleife, Spur, SpurArt, neue_id};

/// Kürzeste Cliplänge in Schlägen.
pub const MIN_CLIP: f64 = 1.0 / 16.0;
/// Kürzeste Notenlänge in Schlägen.
pub const MIN_NOTE: f64 = 1.0 / 64.0;

/// (Spurindex, Clipindex) eines Clips.
pub fn clip_finden(p: &Projekt, id: &str) -> Option<(usize, usize)> {
    p.spuren
        .iter()
        .enumerate()
        .find_map(|(si, s)| s.clips.iter().position(|c| c.id == id).map(|ci| (si, ci)))
}

pub fn clip<'a>(p: &'a Projekt, id: &str) -> Option<&'a Clip> {
    clip_finden(p, id).map(|(s, c)| &p.spuren[s].clips[c])
}

pub fn clip_mut<'a>(p: &'a mut Projekt, id: &str) -> Option<&'a mut Clip> {
    clip_finden(p, id).map(|(s, c)| &mut p.spuren[s].clips[c])
}

/// Passt die Clip-Art zur Spur-Art?
pub fn passt(art: SpurArt, inhalt: &ClipInhalt) -> bool {
    matches!((art, inhalt), (SpurArt::Audio, ClipInhalt::Audio(_)) | (SpurArt::Midi, ClipInhalt::Midi(_)))
}

pub fn clips_loeschen(p: &mut Projekt, ids: &[String]) -> usize {
    let mut n = 0;
    for s in &mut p.spuren {
        let vorher = s.clips.len();
        s.clips.retain(|c| !ids.contains(&c.id));
        n += vorher - s.clips.len();
    }
    n
}

/// Kopien der Clips an gleicher Stelle anlegen; liefert die neuen IDs in gleicher Reihenfolge.
pub fn clips_kopieren(p: &mut Projekt, ids: &[String]) -> Vec<String> {
    let mut neu = Vec::new();
    for id in ids {
        if let Some((si, ci)) = clip_finden(p, id) {
            let mut c = p.spuren[si].clips[ci].clone();
            c.id = neue_id("clip");
            neu.push(c.id.clone());
            p.spuren[si].clips.push(c);
        }
    }
    neu
}

/// Sekunden im Original-Sample pro Schlag im Arrangement.
pub fn sample_sekunden_pro_schlag(a: &AudioClip, tempo: f64) -> f64 {
    60.0 / tempo / a.zeitfaktor(tempo)
}

/// Länge eines Audioclips in Schlägen für ein Sample von `dauer_s` Sekunden.
pub fn audio_laenge(a: &AudioClip, dauer_s: f64, tempo: f64) -> f64 {
    (dauer_s - a.versatz_s).max(0.0) / sample_sekunden_pro_schlag(a, tempo)
}

/// Rechten Rand setzen (Länge), mindestens [`MIN_CLIP`].
pub fn laenge_setzen(c: &mut Clip, laenge: f64) {
    c.laenge = laenge.max(MIN_CLIP);
}

/// Linken Rand auf `anfang` setzen; der Inhalt bleibt an seiner Stelle im Song
/// (Audio: Versatz ins Sample, MIDI: Noten wandern relativ zum Clip).
pub fn anfang_setzen(c: &mut Clip, anfang: f64, tempo: f64) {
    let ende = c.position + c.laenge;
    let anfang = anfang.min(ende - MIN_CLIP).max(0.0);
    let d = anfang - c.position;
    // Loop: das Fenster gleitet über den Durchgang, der Inhalt bleibt an seiner Stelle
    // (auch nach links über den Anfang des Durchgangs hinaus)
    if let Some(s) = c.loop_werte() {
        c.schleife = Some(Schleife { laenge: s.laenge, versatz: (s.versatz + d).rem_euclid(s.laenge) });
        c.position = anfang;
        c.laenge = ende - anfang;
        schleife_pruefen(c, tempo);
        return;
    }
    match &mut c.inhalt {
        ClipInhalt::Audio(a) => {
            let s = sample_sekunden_pro_schlag(a, tempo);
            let v = a.versatz_s + d * s;
            if v < 0.0 {
                // nicht vor den Sample-Anfang
                let d2 = -a.versatz_s / s;
                a.versatz_s = 0.0;
                c.position += d2;
                c.laenge = ende - c.position;
                return;
            }
            a.versatz_s = v;
        }
        ClipInhalt::Midi(m) => {
            for n in &mut m.noten {
                n.start -= d;
            }
        }
    }
    c.position = anfang;
    c.laenge = ende - anfang;
}

/// Clip bei `schlag` (absolut) teilen. Liefert die ID des rechten Teils.
/// MIDI: Noten vor dem Schnitt bleiben links (gekürzt auf den Schnitt), die übrigen gehen
/// nach rechts.
pub fn clip_teilen(p: &mut Projekt, id: &str, schlag: f64) -> Option<String> {
    let tempo = p.tempo;
    let (si, ci) = clip_finden(p, id)?;
    let c = &mut p.spuren[si].clips[ci];
    if schlag <= c.position + MIN_CLIP / 2.0 || schlag >= c.position + c.laenge - MIN_CLIP / 2.0 {
        return None;
    }
    let mut rechts = c.clone();
    rechts.id = neue_id("clip");
    let d = schlag - c.position;
    rechts.position = schlag;
    rechts.laenge = c.laenge - d;
    c.laenge = d;
    if let Some(s) = c.loop_werte() {
        // Loop: beide Teile behalten den Inhalt, der rechte beginnt mitten im Durchgang
        rechts.schleife = Some(Schleife { laenge: s.laenge, versatz: (s.versatz + d).rem_euclid(s.laenge) });
        if let ClipInhalt::Audio(ra) = &mut rechts.inhalt {
            ra.einblenden = 0.0;
        }
        if let ClipInhalt::Audio(la) = &mut c.inhalt {
            la.ausblenden = 0.0;
        }
        schleife_pruefen(c, tempo);
        schleife_pruefen(&mut rechts, tempo);
        let rid = rechts.id.clone();
        p.spuren[si].clips.insert(ci + 1, rechts);
        return Some(rid);
    }
    match (&mut c.inhalt, &mut rechts.inhalt) {
        (ClipInhalt::Audio(_), ClipInhalt::Audio(ra)) => {
            ra.versatz_s += d * sample_sekunden_pro_schlag(ra, tempo);
            ra.einblenden = 0.0;
        }
        (ClipInhalt::Midi(lm), ClipInhalt::Midi(rm)) => {
            let alle = std::mem::take(&mut lm.noten);
            rm.noten.clear();
            for mut n in alle {
                if n.start < d {
                    n.laenge = n.laenge.min(d - n.start);
                    lm.noten.push(n);
                } else {
                    n.start -= d;
                    rm.noten.push(n);
                }
            }
        }
        _ => {}
    }
    if let ClipInhalt::Audio(la) = &mut c.inhalt {
        la.ausblenden = 0.0;
    }
    let rid = rechts.id.clone();
    p.spuren[si].clips.insert(ci + 1, rechts);
    Some(rid)
}

/// Neuen, leeren MIDI-Clip auf einer Spur anlegen. Liefert die ID.
pub fn midi_clip_anlegen(p: &mut Projekt, spur: usize, position: f64, laenge: f64) -> Option<String> {
    let s = p.spuren.get_mut(spur)?;
    if s.art != SpurArt::Midi {
        return None;
    }
    let name = clip_name(s, &s.name);
    let c = s.clip_hinzufuegen(&name, position.max(0.0), laenge.max(MIN_CLIP), ClipInhalt::Midi(MidiClip::default()));
    Some(c.id.clone())
}

/// Clip an eine andere Spur hängen (nur gleiche Art). Liefert false, wenn es nicht passt.
pub fn clip_umhaengen(p: &mut Projekt, id: &str, ziel: usize) -> bool {
    let Some((si, ci)) = clip_finden(p, id) else { return false };
    if si == ziel {
        return true;
    }
    let Some(zs) = p.spuren.get(ziel) else { return false };
    if !passt(zs.art, &p.spuren[si].clips[ci].inhalt) {
        return false;
    }
    let c = p.spuren[si].clips.remove(ci);
    p.spuren[ziel].clips.push(c);
    true
}

// ---------------------------------------------------------------------------
// Loop, Blenden, Clip-Pegel (OSY-10, OSY-11)
// ---------------------------------------------------------------------------

/// Bereich des Clip-Pegels in dB
pub const PEGEL_MIN_DB: f64 = -60.0;
pub const PEGEL_MAX_DB: f64 = 12.0;

/// Clip-Pegel begrenzen und auf 0,1 dB runden.
pub fn pegel_begrenzen(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    (db.clamp(PEGEL_MIN_DB, PEGEL_MAX_DB) * 10.0).round() / 10.0
}

/// Loop aufheben, wenn der Clip nichts mehr wiederholt (er endet vor der ersten Grenze).
/// Der Inhalt bleibt dabei an seiner Stelle im Song. Ungültige Werte heben den Loop auf.
pub fn schleife_pruefen(c: &mut Clip, tempo: f64) {
    let Some(s) = c.loop_werte() else {
        c.schleife = None;
        return;
    };
    if c.laenge > s.laenge - s.versatz + 1e-9 {
        c.schleife = Some(s);
        return;
    }
    c.schleife = None;
    if s.versatz > 0.0 {
        match &mut c.inhalt {
            ClipInhalt::Audio(a) => a.versatz_s += s.versatz * sample_sekunden_pro_schlag(a, tempo),
            ClipInhalt::Midi(m) => {
                for n in &mut m.noten {
                    n.start -= s.versatz;
                }
            }
        }
    }
}

/// Loop-Griff (oben rechts, Logic): Clipende auf `ende` (Schlag, absolut) ziehen; der Inhalt
/// des ersten Durchgangs wiederholt sich. Kürzer als der erste Durchgang geht es mit diesem
/// Griff nicht; zurück bis an dessen Ende hebt den Loop auf.
pub fn schleife_ziehen(c: &mut Clip, ursprung: &Clip, ende: f64, tempo: f64) {
    *c = ursprung.clone();
    let s = ursprung.loop_werte().unwrap_or(Schleife { laenge: ursprung.laenge.max(MIN_CLIP), versatz: 0.0 });
    let erstes_ende = (s.laenge - s.versatz).min(ursprung.laenge);
    c.schleife = Some(s);
    c.laenge = (ende - c.position).max(erstes_ende).max(MIN_CLIP);
    schleife_pruefen(c, tempo);
}

/// Länge eines Durchgangs ändern (Griff unten an der ersten Loop-Grenze, Logic: Ende der
/// Region): `grenze` ist der neue Schlag (absolut) dieser Grenze. Das Clipende bleibt.
pub fn durchgang_setzen(c: &mut Clip, ursprung: &Clip, grenze: f64, tempo: f64) {
    *c = ursprung.clone();
    let Some(s) = ursprung.loop_werte() else { return };
    let laenge = (grenze - c.position + s.versatz).max(s.versatz + MIN_CLIP);
    c.schleife = Some(Schleife { laenge, versatz: s.versatz });
    schleife_pruefen(c, tempo);
}

/// Einblenden in Schlägen setzen (nur Audio); Ein- und Ausblende zusammen höchstens so lang wie der Clip.
pub fn einblenden_setzen(c: &mut Clip, schlaege: f64) {
    let laenge = c.laenge;
    if let ClipInhalt::Audio(a) = &mut c.inhalt {
        a.einblenden = if schlaege.is_finite() { schlaege.min(laenge - a.ausblenden).max(0.0) } else { 0.0 };
    }
}

/// Ausblenden in Schlägen setzen (nur Audio), siehe [`einblenden_setzen`].
pub fn ausblenden_setzen(c: &mut Clip, schlaege: f64) {
    let laenge = c.laenge;
    if let ClipInhalt::Audio(a) = &mut c.inhalt {
        a.ausblenden = if schlaege.is_finite() { schlaege.min(laenge - a.einblenden).max(0.0) } else { 0.0 };
    }
}

/// Clip-Pegel mehrerer Clips relativ ändern: jeder bekommt seinen Ausgangswert plus `delta_db`
/// (Mehrfachauswahl wie in Logic). `ausgang` = (Clip-ID, Pegel beim Start der Geste).
pub fn pegel_relativ(p: &mut Projekt, ausgang: &[(String, f64)], delta_db: f64) {
    for (id, db) in ausgang {
        if let Some(c) = clip_mut(p, id)
            && let ClipInhalt::Audio(a) = &mut c.inhalt
        {
            a.pegel_db = pegel_begrenzen(db + delta_db);
        }
    }
}

/// Clip-Pegel der Audioclips unter `ids` (für [`pegel_relativ`]).
pub fn pegel_ausgang(p: &Projekt, ids: &[String]) -> Vec<(String, f64)> {
    ids.iter()
        .filter_map(|id| match clip(p, id).map(|c| &c.inhalt) {
            Some(ClipInhalt::Audio(a)) => Some((id.clone(), a.pegel_db)),
            _ => None,
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Aufnahme
// ---------------------------------------------------------------------------

/// Name für einen neuen Clip auf `spur` (Stevens Entscheidung 30.11.): Der erste heißt wie
/// die Vorlage („MIDI 1“), jeder weitere mit demselben Namen bekommt eine zweistellige
/// Nummer in Klammern: „MIDI 1 (01)“, „MIDI 1 (02)“ … Lücken werden nicht aufgefüllt,
/// gezählt wird ab der höchsten vorhandenen Nummer. Kopien behalten ihren Namen (Logic).
pub fn clip_name(spur: &Spur, basis: &str) -> String {
    let basis = basis.trim();
    let mut belegt = false;
    let mut hoechste = 0u32;
    for c in &spur.clips {
        if c.name == basis {
            belegt = true;
        } else if let Some(rest) = c.name.strip_prefix(basis).and_then(|r| r.strip_prefix(" (")).and_then(|r| r.strip_suffix(')'))
            && rest.len() >= 2
            && let Ok(n) = rest.parse::<u32>()
        {
            belegt = true;
            hoechste = hoechste.max(n);
        }
    }
    if !belegt { basis.to_string() } else { format!("{basis} ({:02})", hoechste + 1) }
}

/// Name für den nächsten aufgenommenen Clip einer Spur: wie [`clip_name`] mit dem Spurnamen.
pub fn aufnahme_name(spur: &Spur) -> String {
    clip_name(spur, &spur.name)
}

/// Aufgenommenen Clip einhängen. Cycle-Aufnahme ohne Take-Ordner (M1): der neueste
/// Durchgang liegt oben und klingt, ältere Durchgänge derselben Aufnahme (`lauf`), die er
/// überdeckt, werden stummgeschaltet und bleiben darunter liegen.
pub fn aufnahme_einhaengen(spur: &mut Spur, clip: Clip, lauf: &[String]) -> String {
    let (a, e) = (clip.position, clip.position + clip.laenge);
    for c in spur.clips.iter_mut().filter(|c| lauf.contains(&c.id)) {
        if c.position < e && c.position + c.laenge > a {
            c.stumm = true;
        }
    }
    let id = clip.id.clone();
    spur.clips.push(clip);
    id
}

// ---------------------------------------------------------------------------
// Noten
// ---------------------------------------------------------------------------

/// Notenanfänge auf `schritt` quantisieren (Logic: Q). Längen bleiben.
pub fn noten_quantisieren(noten: &mut [Note], auswahl: &[usize], schritt: f64) {
    if schritt <= 0.0 {
        return;
    }
    for &i in auswahl {
        if let Some(n) = noten.get_mut(i) {
            n.start = ((n.start / schritt).round() * schritt).max(0.0);
        }
    }
}

/// Noten löschen; liefert die übrigen in alter Reihenfolge.
pub fn noten_loeschen(noten: &mut Vec<Note>, auswahl: &[usize]) {
    let mut i = 0;
    noten.retain(|_| {
        let weg = auswahl.contains(&i);
        i += 1;
        !weg
    });
}

/// Ausgewählte Noten kopieren (hinten anhängen); liefert die Indizes der Kopien.
pub fn noten_kopieren(noten: &mut Vec<Note>, auswahl: &[usize]) -> Vec<usize> {
    let mut neu = Vec::new();
    for &i in auswahl {
        if let Some(n) = noten.get(i).copied() {
            noten.push(n);
            neu.push(noten.len() - 1);
        }
    }
    neu
}

/// Anschlag in 1…127 begrenzen.
pub fn anschlag(v: f64) -> u8 {
    v.round().clamp(1.0, 127.0) as u8
}

/// Notenname in Logic-Zählung: 60 = C3.
pub fn notenname(t: u8) -> String {
    // Inter hat kein ♯, darum „#“ wie in Logic
    const N: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "H"];
    let oktave = t as i32 / 12 - 2;
    let o = if oktave < 0 { format!("−{}", -oktave) } else { oktave.to_string() };
    format!("{}{}", N[t as usize % 12], o)
}

pub fn ist_schwarz(t: u8) -> bool {
    matches!(t % 12, 1 | 3 | 6 | 8 | 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clip_namen_mit_nummer_in_klammern() {
        let mut p = Projekt::neu("T", 120.0);
        p.spur_hinzufuegen("MIDI 1", SpurArt::Midi);
        let namen: Vec<String> = (0..12)
            .map(|i| {
                let id = midi_clip_anlegen(&mut p, 0, i as f64 * 4.0, 4.0).unwrap();
                p.spuren[0].clips.iter().find(|c| c.id == id).unwrap().name.clone()
            })
            .collect();
        assert_eq!(namen[0], "MIDI 1");
        assert_eq!(namen[1], "MIDI 1 (01)");
        assert_eq!(namen[2], "MIDI 1 (02)");
        assert_eq!(namen[11], "MIDI 1 (11)");
        // Kopie mit gleichem Namen zählt nicht doppelt, gezählt wird ab der höchsten Nummer
        let s = &p.spuren[0];
        assert_eq!(clip_name(s, "MIDI 1"), "MIDI 1 (12)");
        assert_eq!(clip_name(s, "Neu"), "Neu");
        // „MIDI 10“ ist ein anderer Name, „MIDI 1 (x)“ keine Nummer
        assert_eq!(clip_name(s, "MIDI 10"), "MIDI 10");
    }
    use osynth_modell::{Inhalt, SampleVerweis};

    fn projekt() -> (Projekt, String, String) {
        let mut p = Projekt::neu("T", 120.0);
        let s = p.spur_hinzufuegen("Bass", SpurArt::Midi);
        let noten = vec![
            Note { tonhoehe: 40, start: 0.0, laenge: 1.0, anschlag: 100, kanal: 0 },
            Note { tonhoehe: 43, start: 1.5, laenge: 1.0, anschlag: 90, kanal: 0 },
            Note { tonhoehe: 45, start: 3.0, laenge: 0.5, anschlag: 80, kanal: 0 },
        ];
        let m = s.clip_hinzufuegen("A", 4.0, 4.0, ClipInhalt::Midi(MidiClip { noten })).id.clone();
        let a = p.spur_hinzufuegen("Loop", SpurArt::Audio);
        let mut ac = AudioClip::neu(SampleVerweis { datei: "l.wav".into(), inhalt: Inhalt::von_bytes(b"l"), bytes: 1 });
        ac.quell_tempo = Some(60.0);
        let au = a.clip_hinzufuegen("Loop", 0.0, 8.0, ClipInhalt::Audio(ac)).id.clone();
        (p, m, au)
    }

    #[test]
    fn teilen_midi() {
        let (mut p, m, _) = projekt();
        let r = clip_teilen(&mut p, &m, 5.75).unwrap();
        let l = clip(&p, &m).unwrap();
        assert_eq!((l.position, l.laenge), (4.0, 1.75));
        let ClipInhalt::Midi(lm) = &l.inhalt else { panic!() };
        assert_eq!(lm.noten.len(), 2);
        assert_eq!(lm.noten[1].laenge, 0.25); // gekürzt auf den Schnitt
        let rc = clip(&p, &r).unwrap();
        assert_eq!((rc.position, rc.laenge), (5.75, 2.25));
        let ClipInhalt::Midi(rm) = &rc.inhalt else { panic!() };
        assert_eq!(rm.noten.len(), 1);
        assert_eq!(rm.noten[0].start, 1.25);
        // Schnitt am Rand: nichts
        assert!(clip_teilen(&mut p, &m, 4.0).is_none());
    }

    #[test]
    fn teilen_audio_versatz() {
        let (mut p, _, au) = projekt();
        // Quelle 60 BPM, Projekt 120 BPM: ein Schlag im Song = 0,5 s Projektzeit, Zeitfaktor
        // 0,5 → 1 s im Original
        let r = clip_teilen(&mut p, &au, 2.0).unwrap();
        let ClipInhalt::Audio(a) = &clip(&p, &r).unwrap().inhalt else { panic!() };
        assert!((a.versatz_s - 2.0).abs() < 1e-12);
    }

    #[test]
    fn linker_rand() {
        let (mut p, m, au) = projekt();
        let c = clip_mut(&mut p, &m).unwrap();
        anfang_setzen(c, 5.0, 120.0);
        assert_eq!((c.position, c.laenge), (5.0, 3.0));
        let ClipInhalt::Midi(mm) = &c.inhalt else { panic!() };
        assert_eq!(mm.noten[0].start, -1.0); // Note bleibt an ihrer Stelle im Song
        // Audio: nicht vor den Sample-Anfang
        let c = clip_mut(&mut p, &au).unwrap();
        anfang_setzen(c, 2.0, 120.0);
        anfang_setzen(c, 0.0, 120.0);
        let ClipInhalt::Audio(a) = &c.inhalt else { panic!() };
        assert_eq!(a.versatz_s, 0.0);
        assert_eq!((c.position, c.laenge), (0.0, 8.0));
        // Mindestlänge
        anfang_setzen(c, 100.0, 120.0);
        assert!((c.laenge - MIN_CLIP).abs() < 1e-12);
    }

    #[test]
    fn kopieren_loeschen_umhaengen() {
        let (mut p, m, au) = projekt();
        let neu = clips_kopieren(&mut p, std::slice::from_ref(&m));
        assert_eq!(neu.len(), 1);
        assert_ne!(neu[0], m);
        assert_eq!(p.spuren[0].clips.len(), 2);
        assert!(!clip_umhaengen(&mut p, &m, 1)); // MIDI nicht auf Audio
        assert_eq!(clips_loeschen(&mut p, &[m.clone(), au.clone()]), 2);
        assert!(clip(&p, &m).is_none());
        let id = midi_clip_anlegen(&mut p, 0, 8.0, 4.0).unwrap();
        assert!(clip(&p, &id).is_some());
        assert!(midi_clip_anlegen(&mut p, 1, 0.0, 4.0).is_none());
    }

    #[test]
    fn audio_laenge_folgt_tempo() {
        let mut a = AudioClip::neu(SampleVerweis { datei: "l.wav".into(), inhalt: Inhalt::von_bytes(b"l"), bytes: 1 });
        // 4 s Loop bei 120 BPM = 8 Schläge; Projekt 128 BPM: bleibt 8 Schläge (folgt Tempo)
        a.quell_tempo = Some(120.0);
        assert!((audio_laenge(&a, 4.0, 128.0) - 8.0).abs() < 1e-9);
        a.folgt_tempo = false;
        assert!((audio_laenge(&a, 4.0, 128.0) - 4.0 * 128.0 / 60.0).abs() < 1e-9);
    }

    #[test]
    fn aufnahme_takes() {
        let (mut p, m, _) = projekt();
        let s = &mut p.spuren[0];
        assert_eq!(aufnahme_name(s), "Bass");
        let neu = |name: &str, pos: f64| Clip { id: neue_id("clip"), name: name.into(), position: pos, laenge: 8.0, farbe: None, stumm: false, inhalt: ClipInhalt::Midi(MidiClip::default()), schleife: None };
        let mut lauf = Vec::new();
        let n = aufnahme_name(s);
        lauf.push(aufnahme_einhaengen(s, neu(&n, 16.0), &lauf));
        let n = aufnahme_name(s);
        assert_eq!(n, "Bass (01)");
        let zweiter = aufnahme_einhaengen(s, neu(&n, 16.0), &lauf);
        lauf.push(zweiter.clone());
        // erster Durchgang stumm, zweiter klingt, alter Clip „A“ (nicht aus dieser Aufnahme) bleibt
        assert!(s.clips.iter().find(|c| c.id == lauf[0]).unwrap().stumm);
        assert!(!s.clips.iter().find(|c| c.id == zweiter).unwrap().stumm);
        assert!(!s.clips.iter().find(|c| c.id == m).unwrap().stumm);
        assert_eq!(s.clips.last().unwrap().id, zweiter, "neuester liegt oben");
    }

    #[test]
    fn noten() {
        let mut n = vec![
            Note { tonhoehe: 60, start: 0.13, laenge: 0.2, anschlag: 100, kanal: 0 },
            Note { tonhoehe: 62, start: 0.9, laenge: 0.2, anschlag: 100, kanal: 0 },
        ];
        noten_quantisieren(&mut n, &[0, 1], 0.25);
        assert_eq!((n[0].start, n[1].start), (0.25, 1.0));
        let k = noten_kopieren(&mut n, &[1]);
        assert_eq!(k, vec![2]);
        noten_loeschen(&mut n, &[0]);
        assert_eq!(n.len(), 2);
        assert_eq!(n[0].tonhoehe, 62);
        assert_eq!(notenname(60), "C3");
        assert_eq!(notenname(0), "C−2");
        assert_eq!(notenname(70), "A#3");
        assert!(ist_schwarz(61) && !ist_schwarz(64));
        assert_eq!(anschlag(300.0), 127);
        assert_eq!(anschlag(-3.0), 1);
    }

    // ------------------------------------------------------------- Loop, Blenden, Pegel

    fn schleife(c: &Clip) -> Option<(f64, f64)> {
        c.schleife.map(|s| (s.laenge, s.versatz))
    }

    #[test]
    fn loop_griff_zieht_und_hebt_auf() {
        let (mut p, m, _) = projekt();
        let ursprung = clip(&p, &m).unwrap().clone(); // 4..8
        let c = clip_mut(&mut p, &m).unwrap();
        schleife_ziehen(c, &ursprung, 17.0, 120.0);
        assert_eq!((c.laenge, schleife(c)), (13.0, Some((4.0, 0.0))));
        // zurück bis vor das Ende des ersten Durchgangs: kein Loop, Länge wie vorher
        schleife_ziehen(c, &ursprung, 6.0, 120.0);
        assert_eq!((c.laenge, schleife(c)), (4.0, None));
        // aus einem Loop heraus weiterziehen behält den Durchgang
        schleife_ziehen(c, &ursprung, 16.0, 120.0);
        let mit_loop = c.clone();
        schleife_ziehen(c, &mit_loop, 24.0, 120.0);
        assert_eq!((c.laenge, schleife(c)), (20.0, Some((4.0, 0.0))));
        // unterer Rand verkürzt auch über die Durchgänge hinweg; ohne Wiederholung kein Loop
        laenge_setzen(c, 3.0);
        schleife_pruefen(c, 120.0);
        assert_eq!((c.laenge, schleife(c)), (3.0, None));
    }

    #[test]
    fn durchgang_aendern() {
        let (mut p, m, _) = projekt();
        let ursprung = clip(&p, &m).unwrap().clone();
        let c = clip_mut(&mut p, &m).unwrap();
        schleife_ziehen(c, &ursprung, 20.0, 120.0); // 4..20, Durchgang 4
        let u = c.clone();
        durchgang_setzen(c, &u, 6.0, 120.0); // erste Grenze von 8 auf 6
        assert_eq!((c.position, c.laenge, schleife(c)), (4.0, 16.0, Some((2.0, 0.0))));
        // Grenze hinter das Clipende: nichts mehr zu wiederholen
        durchgang_setzen(c, &u, 25.0, 120.0);
        assert_eq!((c.laenge, schleife(c)), (16.0, None));
    }

    #[test]
    fn loop_teilen_und_linker_rand() {
        let (mut p, m, au) = projekt();
        let ursprung = clip(&p, &m).unwrap().clone();
        schleife_ziehen(clip_mut(&mut p, &m).unwrap(), &ursprung, 20.0, 120.0); // 4..20, Durchgang 4
        let r = clip_teilen(&mut p, &m, 13.0).unwrap();
        let l = clip(&p, &m).unwrap();
        assert_eq!((l.position, l.laenge, schleife(l)), (4.0, 9.0, Some((4.0, 0.0))));
        let rc = clip(&p, &r).unwrap();
        assert_eq!((rc.position, rc.laenge, schleife(rc)), (13.0, 7.0, Some((4.0, 1.0))));
        // Noten bleiben unverändert (der Inhalt ist der Durchgang)
        assert_eq!(rc.inhalt, ursprung.inhalt);
        // Inhalt an derselben Stelle im Song: Schlag 16 ist in beiden Fällen Durchgangsanfang
        assert_eq!(rc.inhalt_bei(16.0 - 13.0), 0.0);
        // linker Rand des rechten Teils nach rechts in den letzten Durchgang: keine Wiederholung
        // mehr, Loop aufgehoben, Noten wandern wie bei einem gewöhnlichen Clip
        let c = clip_mut(&mut p, &r).unwrap();
        anfang_setzen(c, 17.0, 120.0);
        assert_eq!((c.position, c.laenge, schleife(c)), (17.0, 3.0, None));
        let ClipInhalt::Midi(mm) = &c.inhalt else { panic!() };
        assert_eq!(mm.noten[0].start, -1.0);
        assert_eq!(mm.noten[1].start, 0.5);
        // Audio mit Loop: linker Rand nach links über den Durchgang hinaus (Fenster gleitet)
        let ua = clip(&p, &au).unwrap().clone(); // 0..8
        let c = clip_mut(&mut p, &au).unwrap();
        c.position = 4.0;
        let ua = Clip { position: 4.0, ..ua };
        schleife_ziehen(c, &ua, 20.0, 120.0); // 4..20, Durchgang 8
        anfang_setzen(c, 2.0, 120.0);
        assert_eq!((c.position, c.laenge, schleife(c)), (2.0, 18.0, Some((8.0, 6.0))));
        let ClipInhalt::Audio(a) = &c.inhalt else { panic!() };
        assert_eq!(a.versatz_s, 0.0, "Sample-Versatz bleibt");
    }

    #[test]
    fn blenden_und_pegel() {
        let (mut p, m, au) = projekt();
        let c = clip_mut(&mut p, &au).unwrap(); // 8 Schläge
        einblenden_setzen(c, 3.0);
        ausblenden_setzen(c, 7.0);
        let ClipInhalt::Audio(a) = &c.inhalt else { panic!() };
        assert_eq!((a.einblenden, a.ausblenden), (3.0, 5.0), "zusammen höchstens die Cliplänge");
        einblenden_setzen(c, -1.0);
        let ClipInhalt::Audio(a) = &c.inhalt else { panic!() };
        assert_eq!(a.einblenden, 0.0);
        // MIDI-Clips haben keine Blenden
        let mc = clip_mut(&mut p, &m).unwrap();
        let vorher = mc.clone();
        einblenden_setzen(mc, 1.0);
        assert_eq!(*mc, vorher);
        // Pegel relativ für alle gewählten Audioclips, MIDI wird übergangen
        let zweiter = clips_kopieren(&mut p, std::slice::from_ref(&au)).remove(0);
        if let ClipInhalt::Audio(a) = &mut clip_mut(&mut p, &zweiter).unwrap().inhalt {
            a.pegel_db = -10.0;
        }
        let aus = pegel_ausgang(&p, &[au.clone(), zweiter.clone(), m.clone()]);
        assert_eq!(aus.len(), 2);
        pegel_relativ(&mut p, &aus, -3.04);
        let db = |p: &Projekt, id: &str| match &clip(p, id).unwrap().inhalt {
            ClipInhalt::Audio(a) => a.pegel_db,
            _ => unreachable!(),
        };
        assert_eq!((db(&p, &au), db(&p, &zweiter)), (-3.0, -13.0));
        pegel_relativ(&mut p, &aus, 100.0);
        assert_eq!((db(&p, &au), db(&p, &zweiter)), (PEGEL_MAX_DB, PEGEL_MAX_DB));
    }
}
