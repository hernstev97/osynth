//! Clip- und Notenoperationen ohne Bild (Teilen, Kopieren, Löschen, Ränder, Quantisieren).
//! Arrangement und Pianoroll rufen nur diese Funktionen auf, damit alles testbar bleibt.
use osynth_modell::{AudioClip, Clip, ClipInhalt, MidiClip, Note, Projekt, Schleife, Spur, SpurArt, neue_id};
use std::collections::{HashMap, HashSet};

/// Kürzeste Cliplänge in Schlägen (Standard mit Raster).
pub const MIN_CLIP: f64 = 1.0 / 16.0;
/// Kürzeste Cliplänge beim Alt-Fein-Trim (OSY-226): 1 Tick (> 0, stufenlos bei starkem Zoom).
pub const MIN_CLIP_FEIN: f64 = 1.0 / 960.0;
/// Kürzeste Notenlänge in Schlägen (Standard).
pub const MIN_NOTE: f64 = 1.0 / 64.0;
/// Kürzeste Notenlänge beim Alt-Fein-Trim (OSY-226): 1 Tick (> 0).
pub const MIN_NOTE_FEIN: f64 = 1.0 / 960.0;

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
    matches!((art, inhalt), (SpurArt::Audio, ClipInhalt::Audio(_)) | (SpurArt::Midi, ClipInhalt::Midi(_)) | (SpurArt::Midi, ClipInhalt::Muster(_)))
}

pub fn clips_loeschen(p: &mut Projekt, ids: &[String]) -> usize {
    if ids.is_empty() {
        return 0;
    }
    let id_set: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let mut n = 0;
    for s in &mut p.spuren {
        let vorher = s.clips.len();
        s.clips.retain(|c| !id_set.contains(c.id.as_str()));
        n += vorher - s.clips.len();
    }
    n
}

/// Kopien der Clips an gleicher Stelle anlegen; liefert die neuen IDs in gleicher Reihenfolge.
pub fn clips_kopieren(p: &mut Projekt, ids: &[String]) -> Vec<String> {
    if ids.is_empty() {
        return Vec::new();
    }
    if ids.len() <= 8 {
        let mut neu = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some((si, ci)) = clip_finden(p, id) {
                let mut c = p.spuren[si].clips[ci].clone();
                c.id = neue_id("clip");
                neu.push(c.id.clone());
                p.spuren[si].clips.push(c);
            }
        }
        return neu;
    }
    let mut index: HashMap<String, (usize, usize)> = HashMap::new();
    for (si, s) in p.spuren.iter().enumerate() {
        for (ci, c) in s.clips.iter().enumerate() {
            index.entry(c.id.clone()).or_insert((si, ci));
        }
    }
    let mut neu = Vec::with_capacity(ids.len());
    for id in ids {
        if let Some(&(si, ci)) = index.get(id) {
            let mut c = p.spuren[si].clips[ci].clone();
            c.id = neue_id("clip");
            neu.push(c.id.clone());
            p.spuren[si].clips.push(c);
        }
    }
    neu
}

/// Tempo der Tempo-Karte an der Stelle `schlag` (OSY-23). Rechnungen an einem Clip nehmen das
/// Tempo an seinem Anfang.
pub fn tempo_bei(p: &Projekt, schlag: f64) -> f64 {
    p.zeitkarte().tempo_bei(schlag.max(0.0))
}

/// Länge eines Audioclips in Schlägen, der bei `position` beginnt (über die Tempo-Karte:
/// folgt er dem Tempo, zählt nur sein Originaltempo, sonst die Zeit auf der Karte).
pub fn audio_laenge_bei(a: &AudioClip, dauer_s: f64, position: f64, karte: &osynth_modell::Zeitkarte) -> f64 {
    karte.inhalt_schlag(a, position, (dauer_s - a.versatz_s).max(0.0)) - position
}

/// Sekunden im Original-Sample pro Schlag im Arrangement, beim Tempo `tempo` an der Stelle
/// des Clips.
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

/// Rechten Rand stufenlos setzen (Alt-Fein-Trim, OSY-226): ohne Mindestschrittweite, nur > 0 ([`MIN_CLIP_FEIN`]).
pub fn laenge_setzen_fein(c: &mut Clip, laenge: f64) {
    c.laenge = laenge.max(MIN_CLIP_FEIN);
}

/// Linken Rand auf `anfang` setzen; der Inhalt bleibt an seiner Stelle im Song
/// (Audio: Versatz ins Sample, MIDI: Noten wandern relativ zum Clip).
pub fn anfang_setzen(c: &mut Clip, anfang: f64, tempo: f64) {
    anfang_setzen_mit_min(c, anfang, tempo, MIN_CLIP);
}

/// Linken Rand stufenlos setzen (Alt-Fein-Trim, OSY-226): ohne Mindestschrittweite, nur > 0
/// ([`MIN_CLIP_FEIN`]) und Audio-Sample-Grenze (`versatz_s >= 0`) bleiben gewahrt.
pub fn anfang_setzen_fein(c: &mut Clip, anfang: f64, tempo: f64) {
    anfang_setzen_mit_min(c, anfang, tempo, MIN_CLIP_FEIN);
}

fn anfang_setzen_mit_min(c: &mut Clip, anfang: f64, tempo: f64, min_laenge: f64) {
    let ende = c.position + c.laenge;
    let anfang = anfang.min(ende - min_laenge).max(0.0);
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
            crate::reglerspur::verschieben(m, d);
        }
        // OSY-26: Muster-Clips tragen immer `schleife` (Zweig oben), hier bleibt nichts zu tun
        ClipInhalt::Muster(_) => {}
    }
    c.position = anfang;
    c.laenge = ende - anfang;
}

/// Clip bei `schlag` (absolut) teilen. Liefert die ID des rechten Teils.
/// MIDI: Noten vor dem Schnitt bleiben links (gekürzt auf den Schnitt), die übrigen gehen
/// nach rechts.
pub fn clip_teilen(p: &mut Projekt, id: &str, schlag: f64) -> Option<String> {
    // OSY-26: Muster-Clips brauchen ihren Durchgang in `schleife`, damit der rechte Teil mitten
    // im Muster weiterspielt
    p.muster_clips_abgleichen();
    let karte = p.zeitkarte();
    let (si, ci) = clip_finden(p, id)?;
    let c = &mut p.spuren[si].clips[ci];
    let tempo = karte.tempo_bei(c.position.max(0.0));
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
            ra.ueber_anfang = 0.0;
            ra.einblenden_biegung = 0.0;
        }
        if let ClipInhalt::Audio(la) = &mut c.inhalt {
            la.ausblenden = 0.0;
            la.ueber_ende = 0.0;
            la.ausblenden_biegung = 0.0;
        }
        schleife_pruefen(c, tempo);
        schleife_pruefen(&mut rechts, tempo);
        let rid = rechts.id.clone();
        p.spuren[si].clips.insert(ci + 1, rechts);
        return Some(rid);
    }
    match (&mut c.inhalt, &mut rechts.inhalt) {
        (ClipInhalt::Audio(_), ClipInhalt::Audio(ra)) => {
            // über die Tempo-Karte: stimmt auch, wenn im Clip das Tempo wechselt
            ra.versatz_s += karte.inhalt_sekunden(ra, schlag - d, schlag);
            ra.einblenden = 0.0;
            ra.ueber_anfang = 0.0;
            ra.einblenden_biegung = 0.0;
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
            // Regler (OSY-24): beide Teile klingen wie vorher
            crate::reglerspur::teilen(lm, rm, d);
        }
        _ => {}
    }
    if let ClipInhalt::Audio(la) = &mut c.inhalt {
        la.ausblenden = 0.0;
        la.ueber_ende = 0.0;
        la.ausblenden_biegung = 0.0;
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
    // OSY-26: Ein Muster-Clip wiederholt sein Muster immer und behält den Versatz (der Inhalt
    // lässt sich nicht verschieben); `Projekt::muster_clips_abgleichen` hält das Feld passend
    if matches!(c.inhalt, ClipInhalt::Muster(_)) {
        return;
    }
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
            ClipInhalt::Muster(_) => {}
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

/// Ist der Clip geloopt (wiederholt er sich hinter dem ersten Durchgang)?
pub fn clip_geloopt(c: &Clip) -> bool {
    match c.inhalt {
        ClipInhalt::Muster(_) => c.loop_werte().is_some_and(|s| c.laenge > s.laenge - s.versatz + 1e-9),
        _ => c.schleife.is_some(),
    }
}

/// Loop für alle gewählten Clips umschalten (OSY-122, wie Logic `L`):
/// Ist mindestens ein Clip nicht geloopt, werden alle gewählten Clips geloopt (jeder bis zum
/// nächsten Clip derselben Spur oder mindestens zwei Durchgänge / Projektende).
/// Sind alle gewählten Clips schon geloopt, wird der Loop für alle aufgehoben (Länge zurück auf
/// einen Durchgang). Gibt den neuen Loop-Zustand zurück.
pub fn schleife_umschalten(p: &mut Projekt, ids: &[String]) -> bool {
    if ids.is_empty() {
        return false;
    }
    let id_set: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let mut gefunden = false;
    let mut alle_an = true;
    for s in &p.spuren {
        for c in &s.clips {
            if id_set.contains(c.id.as_str()) {
                gefunden = true;
                alle_an &= clip_geloopt(c);
            }
        }
    }
    if !gefunden {
        return false;
    }
    let ziel_an = !alle_an;
    let projekt_ende = p.ende();
    let karte = p.zeitkarte();
    for si in 0..p.spuren.len() {
        let pos_liste: Vec<(String, f64)> = p.spuren[si].clips.iter().map(|c| (c.id.clone(), c.position)).collect();
        for ci in 0..p.spuren[si].clips.len() {
            let cid = p.spuren[si].clips[ci].id.clone();
            if !id_set.contains(cid.as_str()) {
                continue;
            }
            let pos = p.spuren[si].clips[ci].position;
            let tempo = karte.tempo_bei(pos.max(0.0));
            let c = &mut p.spuren[si].clips[ci];
            if ziel_an {
                if clip_geloopt(c) {
                    continue;
                }
                let s = c.loop_werte().unwrap_or(Schleife { laenge: c.laenge.max(MIN_CLIP), versatz: 0.0 });
                let durchgang = (s.laenge - s.versatz).max(MIN_CLIP);
                let naechster = pos_liste
                    .iter()
                    .filter(|(oid, opos)| oid != &cid && *opos > pos + durchgang + 1e-6)
                    .map(|(_, opos)| *opos)
                    .fold(f64::INFINITY, f64::min);
                let ziel_ende = if naechster.is_finite() {
                    naechster
                } else {
                    projekt_ende.max(pos + 2.0 * durchgang)
                };
                c.schleife = Some(s);
                c.laenge = (ziel_ende - pos).max(durchgang + MIN_CLIP);
                schleife_pruefen(c, tempo);
            } else {
                let Some(s) = c.loop_werte() else { continue };
                c.laenge = (s.laenge - s.versatz).max(MIN_CLIP);
                schleife_pruefen(c, tempo);
            }
        }
    }
    ziel_an
}

/// Rückwärts-Wiedergabe für alle gewählten Audioclips umschalten (OSY-130):
/// sind alle gewählten Audioclips bereits rückwärts, werden alle zurückgestellt, sonst alle aktiviert.
/// Gibt den neuen Zustand zurück.
pub fn clips_rueckwaerts_umschalten(p: &mut Projekt, ids: &[String]) -> bool {
    if ids.is_empty() {
        return false;
    }
    let id_set: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let mut gefunden = false;
    let mut alle_an = true;
    for s in &p.spuren {
        for c in &s.clips {
            if id_set.contains(c.id.as_str())
                && let ClipInhalt::Audio(a) = &c.inhalt
            {
                gefunden = true;
                alle_an &= a.rueckwaerts;
            }
        }
    }
    if !gefunden {
        return false;
    }
    let ziel = !alle_an;
    for s in &mut p.spuren {
        for c in &mut s.clips {
            if id_set.contains(c.id.as_str())
                && let ClipInhalt::Audio(a) = &mut c.inhalt
            {
                a.rueckwaerts = ziel;
            }
        }
    }
    ziel
}

/// Gewählte Clips um `halbtoene` transponieren (OSY-123):
/// bei MIDI-Clips wandern alle Noten (0…127), bei Audio-Clips ändert sich `halbtoene` (−24…+24).
/// Muster-Clips (Drum-Kit) bleiben unverändert. Gibt die Anzahl geänderter Clips zurück.
pub fn clips_transponieren(p: &mut Projekt, ids: &[String], halbtoene: i32) -> usize {
    if halbtoene == 0 || ids.is_empty() {
        return 0;
    }
    let id_set: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let mut n = 0;
    for s in &mut p.spuren {
        for c in &mut s.clips {
            if !id_set.contains(c.id.as_str()) {
                continue;
            }
            match &mut c.inhalt {
                ClipInhalt::Midi(m) => {
                    for note in &mut m.noten {
                        note.tonhoehe = (note.tonhoehe as i32 + halbtoene).clamp(0, 127) as u8;
                    }
                    n += 1;
                }
                ClipInhalt::Audio(a) => {
                    a.halbtoene = (a.halbtoene + halbtoene as f64).clamp(-24.0, 24.0);
                    n += 1;
                }
                ClipInhalt::Muster(_) => {}
            }
        }
    }
    n
}

/// Länge eines Durchgangs ändern (Griff unten an der ersten Loop-Grenze, Logic: Ende der
/// Region): `grenze` ist der neue Schlag (absolut) dieser Grenze. Das Clipende bleibt.
pub fn durchgang_setzen(c: &mut Clip, ursprung: &Clip, grenze: f64, tempo: f64) {
    *c = ursprung.clone();
    // OSY-26: Die Länge eines Durchgangs gehört beim Muster-Clip dem Muster (Editor: „Länge“)
    if matches!(ursprung.inhalt, ClipInhalt::Muster(_)) {
        return;
    }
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

/// Stummschaltung für alle angegebenen Clips umschalten (OSY-169): Ist mindestens ein Clip
/// aktiv, werden alle stummgeschaltet; sind alle schon stumm, werden sie wieder aktiviert.
pub fn clips_stumm_umschalten(p: &mut Projekt, ids: &[String]) -> bool {
    if ids.is_empty() {
        return false;
    }
    let id_set: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let mut gueltig = false;
    let mut hat_aktiv = false;
    for s in &p.spuren {
        for c in &s.clips {
            if id_set.contains(c.id.as_str()) {
                gueltig = true;
                if !c.stumm {
                    hat_aktiv = true;
                }
            }
        }
    }
    if !gueltig {
        return false;
    }
    let ziel = hat_aktiv;
    let mut geaendert = false;
    for s in &mut p.spuren {
        for c in &mut s.clips {
            if id_set.contains(c.id.as_str()) && c.stumm != ziel {
                c.stumm = ziel;
                geaendert = true;
            }
        }
    }
    geaendert
}

/// Zielposition für Marker-Sprung (OSY-169): `vor = true` liefert den nächsten Marker nach
/// `pos`, `vor = false` den vorherigen Marker vor `pos` (oder `0.0`, falls keiner davor liegt).
pub fn marker_ziel(marker: &[osynth_modell::Marker], pos: f64, vor: bool) -> Option<f64> {
    const EPS: f64 = 1e-4;
    let mut posen: Vec<f64> = marker.iter().map(|m| m.position).filter(|x| x.is_finite() && *x >= 0.0).collect();
    posen.sort_by(f64::total_cmp);
    if vor {
        posen.into_iter().find(|&x| x > pos + EPS)
    } else {
        posen.into_iter().rev().find(|&x| x < pos - EPS).or_else(|| (pos > EPS).then_some(0.0))
    }
}

/// Slip-Editing (OSY-149): Verschiebt den Inhalt eines Clips um `delta_schlaege`
/// (positiv = Inhalt wandert nach rechts), während Clip-Position und Clip-Länge
/// unverändert bleiben.
///
/// * Geloopter Clip: rotiert `Schleife::versatz` modulo Durchgangslänge.
/// * Audio-Clip: passt `versatz_s` an (`>= 0.0`, bei bekannter Sample-Dauer nach oben begrenzt,
///   damit der Clip nicht ins Leere rutscht).
/// * MIDI-Clip: verschiebt alle Noten (`start += delta`) und Regler/CC-Kurven mit.
pub fn clip_inhalt_verschieben(c: &mut Clip, ursprung: &Clip, delta_schlaege: f64, tempo: f64, dauer_s: Option<f64>) {
    *c = ursprung.clone();
    if !delta_schlaege.is_finite() || delta_schlaege == 0.0 {
        return;
    }
    if let Some(s) = ursprung.loop_werte() {
        c.schleife = Some(Schleife {
            laenge: s.laenge,
            versatz: (s.versatz - delta_schlaege).rem_euclid(s.laenge),
        });
        return;
    }
    match (&mut c.inhalt, &ursprung.inhalt) {
        (ClipInhalt::Audio(a), ClipInhalt::Audio(ua)) => {
            let sps = sample_sekunden_pro_schlag(ua, tempo);
            let neu = ua.versatz_s - delta_schlaege * sps;
            let max_v = match dauer_s {
                Some(d) if d.is_finite() && d > 0.0 && !ua.wiederholen => {
                    let clip_s = ursprung.laenge * sps;
                    (d - clip_s.min(d * 0.95)).max(ua.versatz_s).max(0.0)
                }
                _ => f64::INFINITY,
            };
            a.versatz_s = neu.clamp(0.0, max_v);
        }
        (ClipInhalt::Midi(m), ClipInhalt::Midi(um)) => {
            for (n, orig) in m.noten.iter_mut().zip(&um.noten) {
                n.start = orig.start + delta_schlaege;
            }
            // reglerspur::verschieben subtrahiert d; -delta verschiebt Regler-Punkte mit den Noten nach rechts
            crate::reglerspur::verschieben(m, -delta_schlaege);
        }
        _ => {}
    }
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

/// Notenanfänge auf `schritt` quantisieren (Logic: Q), 100 %, ohne Swing. Längen bleiben.
pub fn noten_quantisieren(noten: &mut [Note], auswahl: &[usize], schritt: f64) {
    noten_quantisieren_mit(noten, auswahl, &Quantisierung { schritt, ..Quantisierung::default() });
}

/// Einstellungen fürs Quantisieren (OSY-14), wie Logics Q-Strength, Q-Swing und Abletons
/// „Notenenden quantisieren“.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quantisierung {
    /// Rasterschritt in Schlägen
    pub schritt: f64,
    /// 0…1: wie weit die Note zum Rasterpunkt rückt (1 = ganz)
    pub staerke: f64,
    /// Lage jedes zweiten Rasterpunkts im Paar, 0,5 = gerade, 2/3 = Triolen-Swing,
    /// 0,75 = punktiert (Logic Q-Swing 50–75 %)
    pub swing: f64,
    /// auch Notenenden auf das Raster setzen (sonst bleibt die Länge)
    pub enden: bool,
}

impl Default for Quantisierung {
    fn default() -> Self {
        Quantisierung { schritt: 0.25, staerke: 1.0, swing: 0.5, enden: false }
    }
}

/// Nächster Rasterpunkt zu `t` bei Schritt `schritt` und Swing `swing`: Rasterpunkte liegen
/// paarweise bei `k·2s` und `k·2s + 2s·swing`. Bei Gleichstand gewinnt der spätere (wie
/// `round`).
pub fn rasterpunkt(t: f64, schritt: f64, swing: f64) -> f64 {
    if schritt <= 0.0 {
        return t;
    }
    let paar = 2.0 * schritt;
    let k = (t / paar).floor();
    let mut best = t;
    let mut abstand = f64::MAX;
    for kk in [k - 1.0, k, k + 1.0] {
        for p in [kk * paar, kk * paar + paar * swing] {
            let d = (p - t).abs();
            if d <= abstand + 1e-12 {
                abstand = d;
                best = p;
            }
        }
    }
    best
}

/// Quantisieren mit Stärke, Swing und wahlweise Enden. Anfänge ab dem Clipanfang rutschen
/// nicht davor. Mit `enden` wird jede Note mindestens einen Rasterschritt lang, wenn Anfang
/// und Ende auf denselben Punkt fielen.
pub fn noten_quantisieren_mit(noten: &mut [Note], auswahl: &[usize], q: &Quantisierung) {
    if q.schritt <= 0.0 {
        return;
    }
    let st = q.staerke.clamp(0.0, 1.0);
    let swing = q.swing.clamp(0.0, 1.0);
    for &i in auswahl {
        let Some(n) = noten.get_mut(i) else { continue };
        let ende = n.start + n.laenge;
        let ziel = rasterpunkt(n.start, q.schritt, swing);
        let mut start = n.start + (ziel - n.start) * st;
        if n.start >= 0.0 {
            start = start.max(0.0);
        }
        if q.enden {
            let mut ziel_e = rasterpunkt(ende, q.schritt, swing);
            if ziel_e <= ziel + 1e-9 {
                ziel_e = rasterpunkt(ziel + q.schritt, q.schritt, swing).max(ziel + MIN_NOTE);
            }
            let e = ende + (ziel_e - ende) * st;
            n.laenge = (e - start).max(MIN_NOTE);
        }
        n.start = start;
    }
}

/// Linke Kante ziehen (OSY-15): Anfänge um `ds` verschieben, die Enden bleiben stehen.
/// `urspruenge` sind die Noten beim Griff (Index, Note), damit das Ziehen über viele Bilder
/// nicht aufsummiert. Jede Note behält mindestens `min` (höchstens ihre alte Länge, nie
/// unter [`MIN_NOTE`]) und rutscht nicht vor den Clipanfang (Noten, die schon davor liegen,
/// nicht weiter als bis dorthin, wo sie waren).
pub fn noten_anfang_ziehen(noten: &mut [Note], urspruenge: &[(usize, Note)], ds: f64, min: f64) {
    noten_anfang_ziehen_grenze(noten, urspruenge, ds, min, MIN_NOTE);
}

/// Linke Kante stufenlos ziehen (Alt-Fein-Trim, OSY-226): ohne Raster-Mindestschritt, bis [`MIN_NOTE_FEIN`].
pub fn noten_anfang_ziehen_fein(noten: &mut [Note], urspruenge: &[(usize, Note)], ds: f64) {
    noten_anfang_ziehen_grenze(noten, urspruenge, ds, MIN_NOTE_FEIN, MIN_NOTE_FEIN);
}

fn noten_anfang_ziehen_grenze(noten: &mut [Note], urspruenge: &[(usize, Note)], ds: f64, min: f64, untergrenze: f64) {
    for (j, n) in urspruenge {
        let Some(x) = noten.get_mut(*j) else { continue };
        let ende = n.start + n.laenge;
        let min_n = min.min(n.laenge).max(untergrenze);
        let start = (n.start + ds).min(ende - min_n).max(n.start.min(0.0));
        x.start = start;
        x.laenge = ende - start;
    }
}

/// Noten löschen; liefert die übrigen in alter Reihenfolge.
pub fn noten_loeschen(noten: &mut Vec<Note>, auswahl: &[usize]) {
    if auswahl.is_empty() {
        return;
    }
    let mut weg = vec![false; noten.len()];
    for &idx in auswahl {
        if let Some(b) = weg.get_mut(idx) {
            *b = true;
        }
    }
    let mut i = 0;
    noten.retain(|_| {
        let loeschen = weg[i];
        i += 1;
        !loeschen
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

/// Noten an `schlag` (relativ zum Clipanfang) teilen (OSY-133, Schere / Strg+T).
/// Jede betroffene Note aus `ziele`, über deren Innenbereich `schlag` liegt, wird geteilt;
/// Tonhöhe, Anschlag, Kanal und Stumm-Zustand bleiben in beiden Hälften erhalten.
/// Liefert die Indizes der neu entstandenen rechten Hälften.
pub fn noten_teilen(noten: &mut Vec<Note>, ziele: &[usize], schlag: f64) -> Vec<usize> {
    if !schlag.is_finite() {
        return Vec::new();
    }
    let orig_len = noten.len();
    let mut gesehen = vec![false; orig_len];
    let mut neu = Vec::new();
    for &i in ziele {
        if i >= orig_len || gesehen[i] {
            continue;
        }
        gesehen[i] = true;
        let orig = noten[i];
        let ende = orig.start + orig.laenge;
        if schlag >= orig.start + MIN_NOTE_FEIN && schlag <= ende - MIN_NOTE_FEIN {
            noten[i].laenge = schlag - orig.start;
            noten.push(Note { start: schlag, laenge: ende - schlag, ..orig });
            neu.push(noten.len() - 1);
        }
    }
    neu
}

/// Einzelnoten-Mute (OSY-133): Ist mindestens eine gewählte Note aktiv, werden alle gewählten
/// stummgeschaltet; sind alle gewählten schon stumm, werden sie wieder aktiviert.
/// Liefert `true`, wenn sich mindestens eine Note geändert hat.
pub fn noten_stumm_umschalten(noten: &mut [Note], auswahl: &[usize]) -> bool {
    let mut gueltig = false;
    let mut hat_aktiv = false;
    for &i in auswahl {
        if let Some(n) = noten.get(i) {
            gueltig = true;
            if !n.stumm {
                hat_aktiv = true;
            }
        }
    }
    if !gueltig {
        return false;
    }
    let ziel = hat_aktiv;
    let mut geaendert = false;
    for &i in auswahl {
        if let Some(n) = noten.get_mut(i)
            && n.stumm != ziel
        {
            n.stumm = ziel;
            geaendert = true;
        }
    }
    geaendert
}

/// Ausgewählte Noten derselben Tonhöhe zu jeweils einer durchgehenden Note kleben (OSY-133).
/// Beginn = frühester Anfang, Ende = spätestes Ende der Gruppe; Anschlag und Kanal kommen von
/// der frühesten Note. Ist mindestens eine Note der Gruppe aktiv, ist das Ergebnis aktiv.
/// Noten mit nur einer Auswahl ihrer Tonhöhe bleiben unverändert. Liefert die neuen Indizes
/// der Auswahl nach dem Kleben.
pub fn noten_kleben(noten: &mut Vec<Note>, auswahl: &[usize]) -> Vec<usize> {
    let mut gruppen: std::collections::BTreeMap<u8, Vec<usize>> = std::collections::BTreeMap::new();
    let mut gesehen = vec![false; noten.len()];
    let mut hat_eintrag = false;
    for &i in auswahl {
        if let Some(g) = gesehen.get_mut(i)
            && !*g
        {
            *g = true;
            hat_eintrag = true;
            gruppen.entry(noten[i].tonhoehe).or_default().push(i);
        }
    }
    if !hat_eintrag {
        return Vec::new();
    }
    let mut entfernen = vec![false; noten.len()];
    let mut behalten = vec![false; noten.len()];
    for (_, mut idxs) in gruppen {
        idxs.sort_by(|&a, &b| noten[a].start.total_cmp(&noten[b].start).then(a.cmp(&b)));
        let kopf = idxs[0];
        behalten[kopf] = true;
        if idxs.len() < 2 {
            continue;
        }
        let start = noten[kopf].start;
        let ende = idxs.iter().map(|&i| noten[i].start + noten[i].laenge).fold(start, f64::max);
        let alle_stumm = idxs.iter().all(|&i| noten[i].stumm);
        noten[kopf].start = start;
        noten[kopf].laenge = (ende - start).max(MIN_NOTE_FEIN);
        noten[kopf].stumm = alle_stumm;
        for &weg in &idxs[1..] {
            entfernen[weg] = true;
        }
    }
    let mut neue_auswahl = Vec::new();
    let mut alt_idx = 0usize;
    let mut neu_idx = 0usize;
    noten.retain(|_| {
        let i = alt_idx;
        alt_idx += 1;
        if entfernen[i] {
            return false;
        }
        if behalten[i] {
            neue_auswahl.push(neu_idx);
        }
        neu_idx += 1;
        true
    });
    neue_auswahl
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
            Note { tonhoehe: 40, start: 0.0, laenge: 1.0, anschlag: 100, kanal: 0, stumm: false },
            Note { tonhoehe: 43, start: 1.5, laenge: 1.0, anschlag: 90, kanal: 0, stumm: false },
            Note { tonhoehe: 45, start: 3.0, laenge: 0.5, anschlag: 80, kanal: 0, stumm: false },
        ];
        let m = s.clip_hinzufuegen("A", 4.0, 4.0, ClipInhalt::Midi(MidiClip { noten, ..Default::default() })).id.clone();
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

    fn note(start: f64, laenge: f64) -> Note {
        Note { tonhoehe: 60, start, laenge, anschlag: 100, kanal: 0, stumm: false }
    }

    fn nah(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn quantisieren_triolen() {
        // Achteltriolen (1/3 Schlag): 0,3 → 1/3, 0,7 → 2/3, 1,1 → 1
        let mut n = vec![note(0.3, 0.2), note(0.7, 0.2), note(1.1, 0.2)];
        let q = Quantisierung { schritt: 1.0 / 3.0, ..Default::default() };
        noten_quantisieren_mit(&mut n, &[0, 1, 2], &q);
        assert!(nah(n[0].start, 1.0 / 3.0) && nah(n[1].start, 2.0 / 3.0) && nah(n[2].start, 1.0));
        // Längen bleiben ohne „Enden“
        assert!(n.iter().all(|x| nah(x.laenge, 0.2)));
    }

    #[test]
    fn quantisieren_swing_achtel_und_sechzehntel() {
        // Achtel mit Triolen-Swing (2/3): jede zweite Achtel rückt von 0,5 auf 2/3
        let q = Quantisierung { schritt: 0.5, swing: 2.0 / 3.0, ..Default::default() };
        let mut n = vec![note(0.02, 0.25), note(0.52, 0.25), note(1.0, 0.25), note(1.45, 0.25)];
        noten_quantisieren_mit(&mut n, &[0, 1, 2, 3], &q);
        let s: Vec<f64> = n.iter().map(|x| x.start).collect();
        assert!(nah(s[0], 0.0) && nah(s[1], 2.0 / 3.0) && nah(s[2], 1.0) && nah(s[3], 1.0 + 2.0 / 3.0), "{s:?}");
        // Sechzehntel mit 75 %: ungerade Sechzehntel auf ·,375
        let q = Quantisierung { schritt: 0.25, swing: 0.75, ..Default::default() };
        let mut n = vec![note(0.26, 0.1), note(0.5, 0.1), note(0.8, 0.1)];
        noten_quantisieren_mit(&mut n, &[0, 1, 2], &q);
        let s: Vec<f64> = n.iter().map(|x| x.start).collect();
        assert!(nah(s[0], 0.375) && nah(s[1], 0.5) && nah(s[2], 0.875), "{s:?}");
        // 50 % = gerade, genau wie ohne Swing
        assert!(nah(rasterpunkt(0.26, 0.25, 0.5), 0.25));
        assert!(nah(rasterpunkt(0.125, 0.25, 0.5), 0.25), "Gleichstand: später wie round");
    }

    #[test]
    fn quantisieren_staerke() {
        // 50 %: halber Weg zum Rasterpunkt; 0 %: nichts
        let mut n = vec![note(0.1, 0.5), note(0.9, 0.5)];
        noten_quantisieren_mit(&mut n, &[0, 1], &Quantisierung { schritt: 0.25, staerke: 0.5, ..Default::default() });
        assert!(nah(n[0].start, 0.05) && nah(n[1].start, 0.95), "{:?}", n);
        let vorher = n.clone();
        noten_quantisieren_mit(&mut n, &[0, 1], &Quantisierung { schritt: 0.25, staerke: 0.0, ..Default::default() });
        assert_eq!(n, vorher);
        // nur die Auswahl
        let mut n = vec![note(0.1, 0.5), note(0.9, 0.5)];
        noten_quantisieren_mit(&mut n, &[1], &Quantisierung::default());
        assert!(nah(n[0].start, 0.1) && nah(n[1].start, 1.0));
    }

    #[test]
    fn quantisieren_enden() {
        // Anfang 0,1 → 0, Ende 0,6 → 0,5; Länge 0,5
        let mut n = vec![note(0.1, 0.5), note(1.02, 0.05), note(2.1, 0.8)];
        let q = Quantisierung { schritt: 0.25, enden: true, ..Default::default() };
        noten_quantisieren_mit(&mut n, &[0, 1, 2], &q);
        assert!(nah(n[0].start, 0.0) && nah(n[0].laenge, 0.5), "{:?}", n[0]);
        // fiele die Note auf null Länge: ein Rasterschritt
        assert!(nah(n[1].start, 1.0) && nah(n[1].laenge, 0.25), "{:?}", n[1]);
        // Ende 2,9 → 3,0 bei Anfang 2,0
        assert!(nah(n[2].start, 2.0) && nah(n[2].laenge, 1.0), "{:?}", n[2]);
        // mit 50 % Stärke: Ende halb, Anfang halb
        let mut n = vec![note(0.1, 0.5)];
        noten_quantisieren_mit(&mut n, &[0], &Quantisierung { staerke: 0.5, ..q });
        assert!(nah(n[0].start, 0.05) && nah(n[0].start + n[0].laenge, 0.55), "{:?}", n[0]);
        // Notenenden mit Swing: Ende auf den geswingten Punkt
        let mut n = vec![note(0.0, 0.6)];
        noten_quantisieren_mit(&mut n, &[0], &Quantisierung { schritt: 0.5, swing: 2.0 / 3.0, enden: true, staerke: 1.0 });
        assert!(nah(n[0].laenge, 2.0 / 3.0), "{:?}", n[0]);
    }

    #[test]
    fn linke_kante() {
        let n0 = vec![
            Note { tonhoehe: 60, start: 1.0, laenge: 1.0, anschlag: 100, kanal: 0, stumm: false },
            Note { tonhoehe: 64, start: 1.5, laenge: 0.5, anschlag: 100, kanal: 0, stumm: false },
            Note { tonhoehe: 67, start: 0.25, laenge: 0.5, anschlag: 100, kanal: 0, stumm: false },
        ];
        let urspruenge: Vec<(usize, Note)> = n0.iter().copied().enumerate().collect();
        // nach rechts: Ende bleibt, relativ für alle; zweite Note stößt an die Mindestlänge
        let mut n = n0.clone();
        noten_anfang_ziehen(&mut n, &urspruenge, 0.5, 0.25);
        assert_eq!((n[0].start, n[0].laenge), (1.5, 0.5));
        assert_eq!((n[1].start, n[1].laenge), (1.75, 0.25));
        assert_eq!((n[2].start, n[2].laenge), (0.5, 0.25));
        // nach links: länger, aber nicht vor den Clipanfang
        let mut n = n0.clone();
        noten_anfang_ziehen(&mut n, &urspruenge, -0.5, 0.25);
        assert_eq!((n[0].start, n[0].laenge), (0.5, 1.5));
        assert_eq!((n[2].start, n[2].laenge), (0.0, 0.75));
        // kürzere Note als das Raster bleibt so kurz, wie sie war, nicht kürzer
        let mut n = n0.clone();
        noten_anfang_ziehen(&mut n, &urspruenge[1..2], 5.0, 1.0);
        assert_eq!((n[1].start, n[1].laenge), (1.5, 0.5));
    }

    #[test]
    fn noten() {
        let mut n = vec![
            Note { tonhoehe: 60, start: 0.13, laenge: 0.2, anschlag: 100, kanal: 0, stumm: false },
            Note { tonhoehe: 62, start: 0.9, laenge: 0.2, anschlag: 100, kanal: 0, stumm: false },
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
