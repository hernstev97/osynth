//! Splice-Sammlung klassifizieren, als Probelauf berichten und (nach Freigabe) per btrfs-Reflink
//! inkrementell in die OSYNTH-Bibliothek einsortieren (Auftrag 0289, Teil B).
//!
//! Grundregeln:
//! * **Quelle nur lesen:** Der Splice-Ordner wird niemals verändert, umbenannt oder gelöscht.
//! * **Probelauf schreibt nichts in die Bibliothek:** Er erzeugt ausschließlich den Bericht
//!   (Standard: `docs/splice-import-probelauf.md`).
//! * **Import kopiert ausschließlich als Reflink (`cp --reflink=always`):** Schlägt Reflink fehl,
//!   wird **nicht** normal kopiert, sondern ein Fehler gemeldet.
//! * **Inkrementell:** `<Bibliothek>/Splice-Import.json` merkt sich bereits importierte
//!   Quellpfade (relativ zu `packs/`), sodass spätere Durchläufe nur neue Splice-Downloads
//!   einsortieren.
//! * **Schlagworte:** BPM, Tonart, Pack, Art (`loop`/`one-shot`) und Such-Schlagworte landen
//!   in `<Bibliothek>/Schlagworte.json` für die Suche und Vorschau in OSYNTH.
use crate::bibliothek::{self, Bibliothek};
use crate::sample_info::{self, KlangMerkmale, SampleInfo};
use crate::schlagworte::{self, SampleEintrag};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Instant, UNIX_EPOCH};

/// Standard-Quellordner der Splice-Sammlung (nur lesen).
pub const STANDARD_QUELLE: &str = ".wine-splice/drive_c/users/steamuser/Documents/Splice/Samples/packs";

/// Manifest-Datei im Bibliotheks-Wurzelordner für inkrementelle Läufe (erst beim echten Import).
pub const MANIFEST_DATEI: &str = "Splice-Import.json";

/// Vorgeschlagene flache Zielstruktur (höchstens 2 Ebenen unter `Samples/`, innerhalb der
/// zehn vorgefertigten Ordner der Bibliothek).
pub const ZIELORDNER: [&str; 23] = [
    "Kicks",
    "Snares und Claps/Snares",
    "Snares und Claps/Claps und Snaps",
    "Hi-Hats und Becken/Hi-Hats",
    "Hi-Hats und Becken/Becken",
    "Percussion",
    "Bass/808",
    "Bass/One-Shots",
    "Synths/One-Shots",
    "Synths/Keys",
    "Synths/Gitarren",
    "Synths/Pads",
    "Loops/Drums",
    "Loops/Top und Perc",
    "Loops/Bass",
    "Loops/Synths und Keys",
    "Loops/Gitarren",
    "Loops/Vocals",
    "Loops/Sonstige",
    "FX/Risers und Impacts",
    "FX/Atmos und Drones",
    "FX/Geräusche und Foley",
    "FX/Glitch und Sonstige",
];

/// Zusätzliche Vocal-Unterordner (separat aufgeführt für die klare Übersicht).
pub const VOCAL_ORDNER: [&str; 3] = [
    "Vocals/Phrasen und Hooks",
    "Vocals/One-Shots und Chops",
    "Vocals/Beatbox",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sicherheit {
    Sicher,
    Mittel,
    Unsicher,
}

impl Sicherheit {
    pub fn text(self) -> &'static str {
        match self {
            Sicherheit::Sicher => "sicher",
            Sicherheit::Mittel => "mittel",
            Sicherheit::Unsicher => "unsicher",
        }
    }
}

/// Ergebnis der Einordnung einer einzelnen Splice-Datei.
#[derive(Clone, Debug)]
pub struct Einordnung {
    pub quell_abs: PathBuf,
    pub quell_rel: String,
    pub pack: String,
    pub dateiname: String,
    pub groesse: u64,
    pub ziel_ordner: String,
    pub ist_loop: bool,
    pub bpm: Option<f64>,
    pub tonart: Option<String>,
    pub dauer_s: f64,
    pub schlagworte: Vec<String>,
    pub sicherheit: Sicherheit,
    pub grund: String,
    pub klang_kurz: String,
}

/// Inkrementelles Import-Manifest (`Bibliothek/Splice-Import.json`).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ImportManifest {
    #[serde(default = "eins")]
    pub version: u32,
    /// Relativer Quellpfad unter `packs/` → importiertes Ziel + Fingerabdruck
    #[serde(default)]
    pub importiert: BTreeMap<String, ManifestEintrag>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ManifestEintrag {
    pub ziel_rel: String,
    pub groesse: u64,
    pub mtime_s: u64,
}

fn eins() -> u32 {
    1
}

/// Standardpfad zur Splice-Quelle (`$HOME/.wine-splice/...`).
pub fn standard_quelle() -> PathBuf {
    let heim = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    heim.join(STANDARD_QUELLE)
}

/// Sammelt alle Audiodateien rekursiv (nur lesend), sortiert nach relativem Pfad.
pub fn dateien_sammeln(wurzel: &Path) -> Result<Vec<(PathBuf, String)>, String> {
    if !wurzel.is_dir() {
        return Err(format!("Quellordner ‚{}‘ gibt es nicht", wurzel.display()));
    }
    let mut aus = Vec::new();
    rekursiv_sammeln(wurzel, wurzel, &mut aus);
    aus.sort_by(|a, b| a.1.cmp(&b.1));
    Ok(aus)
}

fn rekursiv_sammeln(basis: &Path, ordner: &Path, aus: &mut Vec<(PathBuf, String)>) {
    let Ok(rd) = fs::read_dir(ordner) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_dir() {
            rekursiv_sammeln(basis, &p, aus);
        } else if (ft.is_file() || (ft.is_symlink() && p.is_file())) && bibliothek::ist_audio(&p) {
            let rel = p.strip_prefix(basis).unwrap_or(&p).to_string_lossy().replace('\\', "/");
            aus.push((p, rel));
        }
    }
}

/// Klassifiziert alle Dateien parallel über alle verfügbaren CPU-Kerne (rein lesend).
pub fn analysieren_alle(quelle: &Path) -> Result<Vec<Einordnung>, String> {
    let dateien = dateien_sammeln(quelle)?;
    let n_threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 16);
    if dateien.is_empty() {
        return Ok(Vec::new());
    }
    let chunk = dateien.len().div_ceil(n_threads);
    let mut ergebnisse = Vec::with_capacity(dateien.len());
    std::thread::scope(|s| {
        let mut handles = Vec::new();
        for teil in dateien.chunks(chunk) {
            handles.push(s.spawn(move || {
                teil.iter().map(|(abs, rel)| klassifizieren(abs, rel)).collect::<Vec<_>>()
            }));
        }
        for h in handles {
            if let Ok(mut v) = h.join() {
                ergebnisse.append(&mut v);
            }
        }
    });
    ergebnisse.sort_by(|a, b| a.quell_rel.cmp(&b.quell_rel));
    Ok(ergebnisse)
}

/// Einordnung einer einzelnen Splice-Datei aus Pack, Ordnern, Dateiname und Klanganalyse.
pub fn klassifizieren(abs: &Path, rel: &str) -> Einordnung {
    let groesse = fs::metadata(abs).map(|m| m.len()).unwrap_or(0);
    let teile: Vec<&str> = rel.split('/').collect();
    let pack = teile.first().copied().unwrap_or("").to_string();
    let dateiname = teile.last().copied().unwrap_or("").to_string();
    let stamm = Path::new(&dateiname).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let ordner_teile: Vec<&str> = if teile.len() > 2 { teile[1..teile.len() - 1].to_vec() } else { Vec::new() };
    let nah_ordner = ordner_teile.last().copied().unwrap_or("");
    let ordner_gesamt = ordner_teile.join(" ");

    let w_pack = sample_info::woerter(&pack);
    let w_ordner = sample_info::woerter(&ordner_gesamt);
    let w_nah = sample_info::woerter(nah_ordner);
    let w_datei = sample_info::woerter(&stamm);

    // 1. Audio + Metadaten analysieren
    let info: SampleInfo = sample_info::analysieren(abs, None, true);
    let klang = sample_info::klang_analysieren(abs);
    let dauer_s = if info.dauer_s > 0.0 { info.dauer_s } else { klang.map(|k| k.dauer_s).unwrap_or(0.0) };

    // 2. Loop vs. One-Shot (konservativ wie in Teil A, plus Splice-Ordner-Kontext)
    let explizit_oneshot = hat_eins(&w_datei, &["oneshot", "oneshots", "shot", "shots", "hit", "hits", "stab", "stabs", "riser", "risers", "impact", "impacts", "downer", "uplifter", "downlifter", "sweep", "sweeps", "sweeper", "whoosh", "foley", "sfx", "tail", "stinger", "reverse", "rev"])
        || (w_datei.windows(2).any(|w| w[0] == "one" && w[1] == "shot"))
        || (hat_eins(&w_nah, &["oneshot", "oneshots", "shots", "hits"]) && !hat_eins(&w_datei, &["loop", "loops", "toploop", "drumloop"]));

    let explizit_loop = !explizit_oneshot
        && (hat_eins(&w_datei, &["loop", "loops", "toploop", "drumloop", "breakbeat", "groove", "vocalloops", "drumloops", "bassloops", "synthloops", "percloops"])
            || hat_eins(&w_nah, &["loop", "loops", "drumloops", "toploops", "breaks", "beats"])
            || (hat_eins(&w_ordner, &["loop", "loops"]) && !hat_eins(&w_ordner, &["oneshot", "oneshots", "shots", "hits"])));

    let ist_loop = if explizit_oneshot || dauer_s < sample_info::LOOP_MIN_S || dauer_s > sample_info::LOOP_MAX_S {
        false
    } else if info.ist_loop {
        true
    } else if explizit_loop {
        // Auch freie Loops aus einem Loops-Ordner, wenn sie durchklingen und nicht nur ein kurzer Schlag sind
        klang.is_none_or(|k| k.haelt_durch() || dauer_s >= 1.5)
    } else {
        false
    };

    // 3. Kategorie bestimmen (Dateiname > naher Ordner > Ordnerpfad > Pack > Klanganalyse)
    let (ziel_ordner, sicherheit, grund, extra_tags) = kategorie_waehlen(
        &pack,
        &w_pack,
        &w_ordner,
        &w_nah,
        &w_datei,
        ist_loop,
        dauer_s,
        klang.as_ref(),
    );

    // 4. Schlagworte (BPM, Tonart, Pack, Art, Kategorie, Genre-Hinweise)
    let mut tags = BTreeSet::new();
    tags.insert(if ist_loop { "loop".to_string() } else { "one-shot".to_string() });
    for teil in ziel_ordner.split('/') {
        for w in sample_info::woerter(teil) {
            if w.len() >= 2 && w != "und" {
                tags.insert(w);
            }
        }
    }
    for t in extra_tags {
        tags.insert(t);
    }
    for g in genres_aus(&w_pack, &w_ordner, &w_datei) {
        tags.insert(g.to_string());
    }

    let klang_kurz = match klang {
        Some(k) => format!(
            "{:.2}s, Sub {:.0}%, Mid {:.0}%, High {:.0}%, Centroid {:.0} Hz, {:.1} Eins./s",
            k.dauer_s,
            (k.baender[0] + k.baender[1]) * 100.0,
            (k.baender[2] + k.baender[3]) * 100.0,
            (k.baender[4] + k.baender[5]) * 100.0,
            k.schwerpunkt_hz,
            k.einsaetze_pro_s
        ),
        None => format!("{dauer_s:.2}s (ohne Klanganalyse)"),
    };

    Einordnung {
        quell_abs: abs.to_path_buf(),
        quell_rel: rel.to_string(),
        pack,
        dateiname,
        groesse,
        ziel_ordner,
        ist_loop,
        bpm: info.bpm,
        tonart: info.tonart,
        dauer_s,
        schlagworte: tags.into_iter().collect(),
        sicherheit,
        grund,
        klang_kurz,
    }
}

#[allow(clippy::too_many_arguments)]
fn kategorie_waehlen(
    pack: &str,
    w_pack: &[String],
    w_ordner: &[String],
    w_nah: &[String],
    w_datei: &[String],
    ist_loop: bool,
    dauer_s: f64,
    klang: Option<&KlangMerkmale>,
) -> (String, Sicherheit, String, Vec<String>) {
    let mut tags = Vec::new();
    let pack_klein = pack.to_lowercase();

    // --- Sonderpacks mit klarer Natur ---
    // 1. Beatbox (Human Beatbox Samples)
    if hat_eins(w_pack, &["beatbox"]) || hat_eins(w_datei, &["beatbox"]) {
        if ist_loop {
            tags.push("beatbox".into());
            return ("Loops/Drums".into(), Sicherheit::Sicher, "Beatbox-Loop".into(), tags);
        }
        tags.push("beatbox".into());
        return ("Vocals/Beatbox".into(), Sicherheit::Sicher, "Pack/Name: Beatbox".into(), tags);
    }

    // 2. Kawaii Voice („Kawaii One Shots by Varien“ / „kimi_no_koe“ = japanische Stimme!)
    if pack_klein.contains("kawaii") && hat_eins(w_ordner, &["koe", "kimi"]) {
        tags.push("vocal".into());
        tags.push("japanisch".into());
        return ("Vocals/One-Shots und Chops".into(), Sicherheit::Sicher, "Pack: Kawaii Voice (kimi no koe)".into(), tags);
    }

    // 3. Reine Geräusch-/Tier-/UI-/Game-/Horror-/Küchen-/Spray-/Crowd-Packs
    let ist_foley_pack = hat_eins(
        w_pack,
        &[
            "spray", "sprays", "aerosol", "monkey", "horror", "kitchen", "kueche", "crowds", "mobs", "daycare", "foley", "ui", "game", "pixie", "thunder", "rain", "water", "fire", "nature", "animal", "animals", "bird", "birds", "door", "glass", "metal", "car", "engine", "weapon", "gun", "sword", "footstep", "footsteps", "cartoon", "comedy", "office", "household", "tools", "traffic", "city", "forest", "ocean", "wind", "monster", "zombie", "gore", "creepy", "haunted", "scifi", "sci", "robot", "mech", "machine", "machinery", "clock", "belltree", "farm", "dog", "cat", "insect", "coin", "paper", "cloth", "zipper", "switch", "button", "click", "camera", "phone", "cellphones", "cellphone", "typewriter", "kitchenware", "dishes", "cutlery", "boiling", "frying", "noises", "rust",
        ],
    ) || pack_klein.contains("advanced ui")
        || pack_klein.contains("vibrant game")
        || pack_klein.contains("empire game")
        || pack_klein.contains("little monkey")
        || pack_klein.contains("body noises");

    let ist_whale_pack = pack_klein.contains("whale sounds");
    if ist_whale_pack {
        tags.push("whale".into());
        tags.push("foley".into());
        if ist_loop {
            if hat_eins(w_nah, &["drum", "drums", "perc"]) || hat_eins(w_datei, &["drum", "perc"]) {
                return ("Loops/Top und Perc".into(), Sicherheit::Sicher, "Whale-Perc-Loop".into(), tags);
            }
            return ("Loops/Sonstige".into(), Sicherheit::Sicher, "Whale-Tonal-Loop".into(), tags);
        }
        if hat_eins(w_nah, &["textures", "atmos", "ambient"]) {
            return ("FX/Atmos und Drones".into(), Sicherheit::Sicher, "Whale-Texture".into(), tags);
        }
        if hat_eins(w_nah, &["drums", "perc"]) || hat_eins(w_datei, &["perc", "drum"]) {
            return ("Percussion".into(), Sicherheit::Sicher, "Whale-Perc One-Shot".into(), tags);
        }
        return ("FX/Geräusche und Foley".into(), Sicherheit::Sicher, "Pack: Whale Sounds".into(), tags);
    }

    // --- Eindeutige LOOPS (One-Shots und Loops strikt getrennt!) ---
    if ist_loop {
        // Reihenfolge: spezifisches Instrument im Dateinamen vor Ordner
        if hat_eins(w_datei, &["guitar", "gtr", "acoustic", "strat", "tele"]) || hat_eins(w_nah, &["guitar", "guitars", "gtr"]) {
            tags.push("gitarre".into());
            return ("Loops/Gitarren".into(), Sicherheit::Sicher, "Name/Ordner: Gitarren-Loop".into(), tags);
        }
        if hat_eins(w_datei, &["vocal", "vocals", "vox", "acapella", "hook", "phrase", "choir", "sing", "singer", "voice", "chant", "spoken", "rap", "adlib", "harmonies", "chorus", "vocalloops"])
            || (hat_eins(w_nah, &["vocal", "vocals", "vox", "hooks", "phrases", "acapella", "choir"])
                && !hat_eins(w_datei, &["acid", "synth", "bass", "drum", "kick", "snare", "hat", "guitar", "piano", "keys"]))
        {
            tags.push("vocal".into());
            return ("Loops/Vocals".into(), Sicherheit::Sicher, "Name/Ordner: Vocal-Loop".into(), tags);
        }
        if hat_eins(w_datei, &["bass", "808", "sub", "reese", "bassline", "bassloops"])
            || hat_eins(w_nah, &["bass", "808", "808s", "bassloops", "basslines"])
        {
            tags.push("bass".into());
            if hat_eins(w_datei, &["808"]) || hat_eins(w_nah, &["808", "808s"]) {
                tags.push("808".into());
            }
            return ("Loops/Bass".into(), Sicherheit::Sicher, "Name/Ordner: Bass-Loop".into(), tags);
        }
        // Top- / Hi-Hat- / Percussion- / Shaker-Loops vor allgemeinen Drum-Loops!
        if hat_eins(w_datei, &["top", "tops", "toploop", "hat", "hats", "hihat", "hihats", "perc", "percussion", "shaker", "shakers", "tamb", "tambourine", "conga", "bongo", "cowbell", "clave", "quica", "cymbal", "cyms", "ride", "percloops", "cajonico", "cajon"])
            || hat_eins(w_nah, &["top", "tops", "toploops", "hihat", "hihats", "hat", "hats", "perc", "percussion", "shaker", "shakers", "percloops", "quica"])
        {
            tags.push("drums".into());
            tags.push("percussion".into());
            return ("Loops/Top und Perc".into(), Sicherheit::Sicher, "Name/Ordner: Top-/Perc-Loop".into(), tags);
        }
        // Volle Drum-Loops, Breaks, Beats, Fills
        if hat_eins(w_datei, &["drum", "drums", "drumloop", "drumloops", "break", "breaks", "breakbeat", "beat", "beats", "full", "groove", "fill", "fills", "kick", "snare", "clap", "starter", "drumkit"])
            || hat_eins(w_nah, &["drum", "drums", "drumloops", "breaks", "beats", "full", "fills", "starter", "kit"])
            || (hat_eins(w_ordner, &["drum", "drums"]) && !hat_eins(w_datei, &["synth", "melody", "melodic", "chord", "piano", "keys", "pad", "arp", "lead", "music", "tonal", "fx", "swoosh"]))
        {
            tags.push("drums".into());
            return ("Loops/Drums".into(), Sicherheit::Sicher, "Name/Ordner: Drum-Loop".into(), tags);
        }
        // Synth-, Keys-, Melodie-, Chord-, Arp-, Music-Loops
        if hat_eins(w_datei, &["synth", "synths", "synthloops", "acid", "keys", "key", "piano", "rhodes", "organ", "wurli", "wurlitzer", "clav", "epiano", "melody", "melodic", "chord", "chords", "progression", "arp", "arpeggio", "arpeggios", "lead", "pluck", "pad", "pads", "bell", "bells", "brass", "horn", "string", "strings", "flute", "sax", "music", "tonal", "harmonica", "mallet", "marimba", "kalimba", "riff", "combi", "menacing"])
            || hat_eins(w_nah, &["synth", "synths", "synthloops", "keys", "piano", "melodic", "melody", "music", "chords", "arp", "pads", "tonal", "instruments", "instrumental", "menacing"])
            || hat_eins(w_ordner, &["melodic", "melodics", "synths", "music", "tonal", "keys", "piano"])
        {
            tags.push("melodic".into());
            return ("Loops/Synths und Keys".into(), Sicherheit::Sicher, "Name/Ordner: Synth-/Keys-/Melodie-Loop".into(), tags);
        }
        // FX-/Atmos-/Texture-Loops
        if hat_eins(w_datei, &["fx", "swoosh", "alarm", "chimes", "atmos", "atmosphere", "ambient", "ambience", "drone", "texture", "soundscape"])
            || hat_eins(w_pack, &["ambient", "omniscape"])
        {
            tags.push("fx".into());
            return ("Loops/Sonstige".into(), Sicherheit::Mittel, "FX-/Atmos-/Texture-Loop".into(), tags);
        }
        // Klanganalyse als Entscheidungshilfe bei namenlosen Loops (z. B. „Turbine_120bpm_-_Loop“)
        if let Some(k) = klang {
            if k.rhythmisch && k.einsaetze_pro_s >= 2.0 {
                if k.baender[0] + k.baender[1] < 0.22 && k.schwerpunkt_hz > 2200.0 {
                    tags.push("drums".into());
                    return ("Loops/Top und Perc".into(), Sicherheit::Mittel, "Loop + Klanganalyse (perkussiv, wenig Bass)".into(), tags);
                }
                tags.push("drums".into());
                return ("Loops/Drums".into(), Sicherheit::Mittel, "Loop + Klanganalyse (rhythmisch/Drums)".into(), tags);
            }
            if k.baender[0] + k.baender[1] >= 0.58 && k.flachheit < 0.025 {
                tags.push("bass".into());
                return ("Loops/Bass".into(), Sicherheit::Mittel, "Loop + Klanganalyse (tieffrequent/Bass)".into(), tags);
            }
            if k.flachheit < 0.02 {
                tags.push("melodic".into());
                return ("Loops/Synths und Keys".into(), Sicherheit::Mittel, "Loop + Klanganalyse (tonal)".into(), tags);
            }
        }
        return ("Loops/Sonstige".into(), Sicherheit::Unsicher, "Loop ohne eindeutiges Instrument".into(), tags);
    }

    // --- ONE-SHOTS, FX, ATMOS, FOLEY, VOCALS ---

    // 1. Risers, Sweeps, Impacts, Sub-Drops, Transitions (aber keine kurzen „Kick_Boom“-Kicks!)
    let ist_kurze_kick = hat_eins(w_datei, &["kick", "kicks"]) && dauer_s < 1.2 && !hat_eins(w_datei, &["riser", "impact", "subdrop", "sweep"]);
    if !ist_kurze_kick
        && (hat_eins(w_datei, &["riser", "risers", "uplifter", "uplifters", "downlifter", "downlifters", "downer", "downers", "impact", "impacts", "sweep", "sweeps", "sweeper", "whoosh", "whooshes", "subdrop", "transition", "transitions", "swell", "swells", "build", "buildup", "boom", "trailer", "stinger", "drop"])
            || hat_eins(w_nah, &["riser", "risers", "impact", "impacts", "sweeps", "sweep", "uplifters", "downlifters", "downers", "transitions", "whooshes", "trailer", "subdrops"])
            || hat_eins(w_pack, &["sweeps"])
            || (w_datei.windows(2).any(|w| (w[0] == "sub" && w[1] == "drop") || (w[0] == "sweep" && (w[1] == "up" || w[1] == "down")))))
    {
        tags.push("fx".into());
        tags.push("transition".into());
        return ("FX/Risers und Impacts".into(), Sicherheit::Sicher, "Name/Ordner: Riser/Impact/Sweep".into(), tags);
    }

    // 2. Atmos, Drones, Ambience, Soundscapes, Textures
    if hat_eins(w_datei, &["atmos", "atmosphere", "atmospheres", "drone", "drones", "ambience", "ambient", "soundscape", "soundscapes", "texture", "textures", "interference"])
        || hat_eins(w_nah, &["atmos", "atmosphere", "atmospheres", "drone", "drones", "ambience", "ambient", "soundscapes", "textures", "madness", "interference"])
        || hat_eins(w_pack, &["drone", "drones", "omniscape"])
        || (hat_eins(w_pack, &["textures"]) && dauer_s >= 4.0)
    {
        tags.push("atmos".into());
        return ("FX/Atmos und Drones".into(), Sicherheit::Sicher, "Name/Ordner/Pack: Atmos/Drone/Texture".into(), tags);
    }

    // 3. Explizites Foley / Geräusche / UI / Horror / Tiere / Küche / Sprays
    if hat_eins(w_datei, &["foley", "spray", "aerosol", "crowd", "crowds", "mob", "chirp", "chirping", "monkey", "rain", "thunder", "water", "door", "glass", "footstep", "footsteps", "sizzle", "steam", "anvil", "blacksmith", "button", "ui", "cartoon", "cough", "sneeze", "applause", "cheer", "laugh", "siren", "alarm", "horn", "engine", "gun", "reload", "sword", "slash", "metal", "wood", "crack", "crunch", "splash", "bubble", "fire", "wind", "bird", "dog", "bark", "cat", "meow", "clock", "tick", "phone", "cellphone", "ring", "typewriter", "camera", "shutter", "zipper", "coin", "paper", "kitchen", "knife", "pan", "pot", "pour", "drink", "eat", "chew", "horror", "creepy", "monster", "growl", "roar", "screech", "desk", "squeal", "tire", "mouth"])
        || hat_eins(w_nah, &["foley", "ui", "professions", "chirping", "vocalizations", "crowds", "designed", "horror", "ambience", "nature", "animals", "kitchen", "sprays"])
        || ist_foley_pack
    {
        let explizit_musik_im_name = hat_eins(w_datei, &["kick", "snare", "clap", "hihat", "hat", "cymbal", "crash", "ride", "tom", "808", "bass", "synth", "piano", "guitar", "pad", "vocal", "vocals", "vox"]);
        if !explizit_musik_im_name {
            tags.push("foley".into());
            tags.push("geraeusch".into());
            return ("FX/Geräusche und Foley".into(), Sicherheit::Sicher, "Pack/Ordner/Name: Geräusch/Foley/UI".into(), tags);
        }
    }

    // 4. Drum One-Shots: 808 vor Bass/Kick, dann Kick, Snare, Clap, Hat, Becken, Percussion
    // 808 One-Shots
    if hat_eins(w_datei, &["808", "808s"]) || hat_eins(w_nah, &["808", "808s"]) {
        // Ausnahme: „808 From Mars“ hat auch 808-Snares/Hats/Cowbells (aber kein 2-Buchstaben-„rs“-Label-Präfix!)
        if hat_eins(w_datei, &["snare", "sd", "clap", "cp", "hat", "hihat", "hh", "cymbal", "crash", "ride", "tom", "cowbell", "cb", "rim", "rimshot", "maraca", "clave", "conga", "shaker", "perc"]) {
            // fällt durch zu den spezifischen Drum-Regeln unten
        } else if hat_eins(w_datei, &["kick", "bd"]) && dauer_s < 0.45 && klang.is_some_and(|k| k.ausklang_verhaeltnis < 0.08) {
            tags.push("808".into());
            return ("Kicks".into(), Sicherheit::Sicher, "Kurze 808-Kick".into(), tags);
        } else {
            tags.push("808".into());
            tags.push("bass".into());
            return ("Bass/808".into(), Sicherheit::Sicher, "Name/Ordner: 808".into(), tags);
        }
    }

    // Kicks
    if hat_eins(w_datei, &["kick", "kicks", "bd", "bassdrum", "kik"]) || hat_eins(w_nah, &["kick", "kicks", "bassdrums"]) {
        tags.push("drums".into());
        return ("Kicks".into(), Sicherheit::Sicher, "Name/Ordner: Kick".into(), tags);
    }

    // Claps & Snaps (vor Snares, falls „clap“ im Namen steht)
    if hat_eins(w_datei, &["clap", "claps", "cp", "snap", "snaps", "fingersnap"]) || hat_eins(w_nah, &["clap", "claps", "snap", "snaps"]) {
        tags.push("drums".into());
        return ("Snares und Claps/Claps und Snaps".into(), Sicherheit::Sicher, "Name/Ordner: Clap/Snap".into(), tags);
    }

    // Snares & Rimshots
    if hat_eins(w_datei, &["snare", "snares", "sd", "snr", "rim", "rimshot", "rimshots", "sidestick"]) || hat_eins(w_nah, &["snare", "snares", "rim", "rims", "rimshots"]) {
        tags.push("drums".into());
        return ("Snares und Claps/Snares".into(), Sicherheit::Sicher, "Name/Ordner: Snare/Rim".into(), tags);
    }

    // Becken (Crashes, Rides, Cymbals, China, Splash) vor Hi-Hats
    if hat_eins(w_datei, &["crash", "crashes", "ride", "rides", "cymbal", "cymbals", "china", "bellcym"])
        || (hat_eins(w_nah, &["cymbal", "cymbals", "crash", "crashes", "ride", "rides"]) && !hat_eins(w_datei, &["hat", "hihat", "hh", "open", "closed"]))
    {
        tags.push("drums".into());
        tags.push("becken".into());
        return ("Hi-Hats und Becken/Becken".into(), Sicherheit::Sicher, "Name/Ordner: Becken/Crash/Ride".into(), tags);
    }

    // Hi-Hats („oh“/„ch“ nur im Drum-/Hat-Kontext, nicht bei „choir_2_oh“!)
    let ist_drum_kontext = hat_eins(w_ordner, &["hat", "hats", "hihat", "hihats", "drum", "drums", "cymbal", "cymbals"])
        && !hat_eins(w_datei, &["choir", "vocal", "vox", "melodic", "synth", "pad", "chord", "bass"]);
    if hat_eins(w_datei, &["hat", "hats", "hihat", "hihats", "hh", "openhat", "closedhat"])
        || (hat_eins(w_datei, &["oh", "ch"]) && ist_drum_kontext)
        || (hat_eins(w_nah, &["hat", "hats", "hihat", "hihats", "open", "closed"]) && hat_eins(w_ordner, &["hat", "hats", "hihat", "hihats", "drum", "drums"]))
    {
        tags.push("drums".into());
        return ("Hi-Hats und Becken/Hi-Hats".into(), Sicherheit::Sicher, "Name/Ordner: Hi-Hat".into(), tags);
    }

    // Percussion (inkl. prc, taiko, quad, flam, vibraslap, frame drum, Roland 606 Toms lt/mt/ht, Drum-Clicks)
    if (hat_eins(w_datei, &["perc", "percs", "prc", "percussion", "tom", "toms", "lt", "mt", "ht", "conga", "congas", "bongo", "bongos", "cowbell", "cowbells", "shaker", "shakers", "tamb", "tambourine", "clave", "claves", "woodblock", "agogo", "timbale", "cabasa", "guiro", "maraca", "maracas", "djembe", "tabla", "taiko", "quad", "quads", "flam", "vibraslap", "triangle", "rattle", "clack", "bamboo", "stick", "block", "bell", "chime", "bang", "click"])
        && !hat_eins(w_datei, &["synth", "pad", "keys", "piano", "bass", "vocal", "vocals", "vox", "choir", "fill", "fills"]))
        || (hat_eins(w_nah, &["perc", "percs", "percussion", "toms", "cowbell", "cowbells", "shakers", "rattle", "clack", "quads", "quad", "antidrum", "orchestral"])
            && !hat_eins(w_datei, &["vocal", "vocals", "vox", "choir"]))
        || (hat_eins(w_datei, &["drum", "drums"]) && hat_eins(w_datei, &["frame", "taiko", "roll"]))
    {
        // Glocken-Synths/Keys nicht verschlucken, wenn sie eindeutig tonal/lang sind
        if hat_eins(w_datei, &["bell", "chime"]) && dauer_s > 1.2 && klang.is_some_and(|k| k.flachheit < 0.01) {
            tags.push("keys".into());
            return ("Synths/Keys".into(), Sicherheit::Mittel, "Tonale Glocke/Bell (Keys)".into(), tags);
        }
        tags.push("drums".into());
        return ("Percussion".into(), Sicherheit::Sicher, "Name/Ordner: Percussion".into(), tags);
    }

    // 5. Vocals (Phrasen/Hooks vs. One-Shots/Chops; kein Pack-Kürzel „vph“ als Vocal werten!)
    if hat_eins(w_datei, &["vocal", "vocals", "vox", "acapella", "voice", "sing", "singer", "choir", "chant", "adlib", "adlibs", "shout", "spoken", "dialogue", "whisper", "breath", "yell", "yelling", "scream", "moan", "phrase", "phrases", "hook", "hooks", "chorus", "harmonies", "rap", "lyric", "asmr"])
        || hat_eins(w_nah, &["vocal", "vocals", "vox", "acapella", "phrases", "hooks", "adlibs", "chants", "chops", "choir", "spoken", "screams"])
        || ((hat_eins(w_ordner, &["vocal", "vocals", "vox"]) || hat_eins(w_pack, &["vocal", "vocals"]))
            && !hat_eins(w_datei, &["kick", "snare", "hat", "bass", "synth", "fx", "riser", "impact", "drum", "clap", "perc", "fill", "fills", "chord", "lead", "pluck", "pad", "808", "guitar", "piano", "keys"]))
    {
        tags.push("vocal".into());
        let ist_phrase = hat_eins(w_datei, &["phrase", "phrases", "hook", "hooks", "chorus", "acapella", "spoken", "dialogue", "verse", "line", "asmr", "harmonies", "yelling"])
            || hat_eins(w_nah, &["phrases", "hooks", "acapella", "spoken", "verses"])
            || dauer_s >= 2.2;
        if ist_phrase {
            return ("Vocals/Phrasen und Hooks".into(), Sicherheit::Sicher, "Name/Ordner/Länge: Vocal-Phrase/Hook".into(), tags);
        }
        return ("Vocals/One-Shots und Chops".into(), Sicherheit::Sicher, "Name/Ordner: Vocal One-Shot/Chop".into(), tags);
    }

    // 6. Gitarren One-Shots
    if hat_eins(w_datei, &["guitar", "guitars", "gtr", "acoustic", "strat", "tele", "ukulele", "banjo", "harp", "sitar", "koto", "pluckstring"])
        || hat_eins(w_nah, &["guitar", "guitars", "gtr"])
    {
        tags.push("gitarre".into());
        return ("Synths/Gitarren".into(), Sicherheit::Sicher, "Name/Ordner: Gitarre".into(), tags);
    }

    // 7. Keys One-Shots (Piano, Rhodes, Organ, Wurlitzer, Mallets, Bells)
    if hat_eins(w_datei, &["piano", "keys", "key", "rhodes", "organ", "wurli", "wurlitzer", "clav", "epiano", "keyboard", "harpsichord", "celesta", "mallet", "mallets", "marimba", "kalimba", "vibe", "vibraphone", "glockenspiel", "harmonica"])
        || hat_eins(w_nah, &["piano", "keys", "rhodes", "organ", "mallets", "bells", "harmonica"])
    {
        tags.push("keys".into());
        return ("Synths/Keys".into(), Sicherheit::Sicher, "Name/Ordner: Keys/Piano".into(), tags);
    }

    // 8. Pads One-Shots
    if hat_eins(w_datei, &["pad", "pads", "choirpad", "warmpad"]) || hat_eins(w_nah, &["pad", "pads"]) {
        tags.push("pad".into());
        return ("Synths/Pads".into(), Sicherheit::Sicher, "Name/Ordner: Pad".into(), tags);
    }

    // 9. Bass One-Shots (inkl. Bass-Glitches, Sub, Reese, Acid-Bass)
    if hat_eins(w_datei, &["bass", "sub", "reese", "wobble", "growl", "donk", "acid"])
        || hat_eins(w_nah, &["bass", "sub", "reese", "bass_one_shots", "bass_glitches"])
        || (hat_eins(w_ordner, &["bass"]) && !hat_eins(w_datei, &["synth", "fx", "drum", "vocal", "kick", "snare"]))
    {
        tags.push("bass".into());
        return ("Bass/One-Shots".into(), Sicherheit::Sicher, "Name/Ordner: Bass One-Shot".into(), tags);
    }

    // 10. Glitch & allgemeine FX (vor allgemeinen Synths, damit „Synth_FX“ in FX landet!)
    if hat_eins(w_datei, &["fx", "sfx", "glitch", "glitches", "laser", "zap", "zaps", "noise", "vinyl", "scratch", "scratches", "tape", "reverse", "rev", "exhaust", "siren", "static", "crackle", "radio", "distortion", "distort", "error", "cyber", "alien", "warp", "pitch", "faller"])
        || hat_eins(w_nah, &["fx", "sfx", "glitch", "glitches", "noise", "fx_shots", "synth_fx"])
        || (hat_eins(w_ordner, &["fx", "sfx"]) && !hat_eins(w_datei, &["synth", "chord", "lead", "pluck", "bass", "kick", "snare"]))
    {
        // Ausnahme: „Memphis Rap Tapes“ enthält „tape“ im Namen jedes Samples → nur echtes FX werten!
        let nur_memphis_tape = w_datei.iter().any(|w| w == "tape")
            && hat_eins(w_pack, &["tapes"])
            && !hat_eins(w_datei, &["fx", "sfx", "glitch", "laser", "zap", "noise", "vinyl", "scratch", "reverse", "crackle", "stop"]);
        if !nur_memphis_tape {
            tags.push("fx".into());
            return ("FX/Glitch und Sonstige".into(), Sicherheit::Sicher, "Name/Ordner: FX/Glitch".into(), tags);
        }
    }

    // 11. Synth & Melodic One-Shots (Chords, Stabs, Plucks, Leads, Brass, Strings, Notes, Flöten, Seq/Arp)
    if hat_eins(w_datei, &["synth", "synths", "chord", "chords", "stab", "stabs", "pluck", "plucks", "lead", "leads", "arp", "arps", "arpeggio", "arpeggios", "sine", "seq", "note", "notes", "melodic", "melody", "brass", "horn", "horns", "trumpet", "sax", "string", "strings", "violin", "cello", "flute", "ney", "orchestra", "tonal", "sting", "hit"])
        || hat_eins(w_nah, &["synth", "synths", "chords", "stabs", "plucks", "leads", "notes", "melodic", "tonal", "brass", "strings", "phrases"])
        || hat_eins(w_ordner, &["melodics", "melodic", "tonal", "synths", "presets"])
        || hat_eins(w_pack, &["flute"])
    {
        // Wenn lang und langsam einschwingend → Pad!
        if dauer_s >= 3.0 && klang.is_some_and(|k| k.anstieg_ms >= 90.0 && k.einsaetze_pro_s < 1.2) {
            tags.push("pad".into());
            return ("Synths/Pads".into(), Sicherheit::Mittel, "Melodic + Klanganalyse (langer langsamer Einschwingvorgang → Pad)".into(), tags);
        }
        tags.push("synth".into());
        return ("Synths/One-Shots".into(), Sicherheit::Sicher, "Name/Ordner: Synth/Chord/Melodic".into(), tags);
    }

    // 12. Drum-Fills (One-Shot Fills)
    if hat_eins(w_datei, &["fill", "fills"]) || hat_eins(w_nah, &["fill", "fills"]) {
        tags.push("drums".into());
        tags.push("fill".into());
        return ("Percussion".into(), Sicherheit::Mittel, "Drum-Fill (kurz/One-Shot)".into(), tags);
    }

    // --- 13. FALLBACK: Reine Klanganalyse (generische Namen wie „SL_One_Shot_80.wav“, „Drum_Hit_04.wav“) ---
    if let Some(k) = klang {
        let sub_low = k.baender[0] + k.baender[1];
        let high = k.baender[4] + k.baender[5];
        // Riser durch steigende Hüllkurve
        if k.steigend() && dauer_s >= 1.0 {
            tags.push("fx".into());
            return ("FX/Risers und Impacts".into(), Sicherheit::Mittel, "Klanganalyse: steigende Hüllkurve (Riser)".into(), tags);
        }
        // Kurze perkussive One-Shots: Kick / 808 / Hat / Snare / Percussion unterscheiden
        if dauer_s <= 1.4 && k.anstieg_ms < 35.0 {
            if sub_low >= 0.62 && k.schwerpunkt_hz < 520.0 {
                if dauer_s >= 0.65 && k.baender[0] >= 0.50 && k.flachheit < 0.015 {
                    tags.push("808".into());
                    return ("Bass/808".into(), Sicherheit::Mittel, "Klanganalyse: tiefer tonaler Sub-Schlag (808)".into(), tags);
                }
                tags.push("drums".into());
                return ("Kicks".into(), Sicherheit::Mittel, "Klanganalyse: tiefer kurzer Impuls (Kick)".into(), tags);
            }
            if high >= 0.58 || k.schwerpunkt_hz >= 4800.0 {
                tags.push("drums".into());
                if dauer_s <= 0.6 {
                    return ("Hi-Hats und Becken/Hi-Hats".into(), Sicherheit::Mittel, "Klanganalyse: hochfrequenter kurzer Schlag (Hi-Hat)".into(), tags);
                }
                return ("Hi-Hats und Becken/Becken".into(), Sicherheit::Mittel, "Klanganalyse: hochfrequenter Ausklang (Becken)".into(), tags);
            }
            if k.flachheit >= 0.03 && k.schwerpunkt_hz >= 700.0 && k.schwerpunkt_hz < 4500.0 && dauer_s <= 0.9 {
                tags.push("drums".into());
                return ("Snares und Claps/Snares".into(), Sicherheit::Unsicher, "Klanganalyse: rauschartiger Mittenschlag (Snare/Perc?)".into(), tags);
            }
            if k.flachheit < 0.012 && k.baender[2] + k.baender[3] >= 0.50 {
                return ("Synths/One-Shots".into(), Sicherheit::Unsicher, "Klanganalyse: tonaler One-Shot (unklarer Name)".into(), tags);
            }
            return ("Percussion".into(), Sicherheit::Unsicher, "Klanganalyse: kurzer unbenannter Schlag".into(), tags);
        }
        // Längere Klänge: Impact, Pad, Atmos, Bass oder Glitch/FX
        if dauer_s >= 3.0 && k.anstieg_ms >= 80.0 && k.einsaetze_pro_s < 1.2 {
            if k.flachheit < 0.018 {
                return ("Synths/Pads".into(), Sicherheit::Unsicher, "Klanganalyse: langer tonaler Klang (Pad?)".into(), tags);
            }
            return ("FX/Atmos und Drones".into(), Sicherheit::Unsicher, "Klanganalyse: langer rauschartiger Klang (Atmos?)".into(), tags);
        }
        if sub_low >= 0.55 && k.flachheit < 0.02 {
            return ("Bass/One-Shots".into(), Sicherheit::Unsicher, "Klanganalyse: tiefer tonaler Klang (Bass?)".into(), tags);
        }
        if k.flachheit < 0.015 {
            return ("Synths/One-Shots".into(), Sicherheit::Unsicher, "Klanganalyse: tonaler Klang (unklarer Name)".into(), tags);
        }
    }

    ("FX/Glitch und Sonstige".into(), Sicherheit::Unsicher, "Weder Name/Ordner noch Klang eindeutig".into(), tags)
}

fn hat_eins(woerter: &[String], nadeln: &[&str]) -> bool {
    woerter.iter().any(|w| nadeln.contains(&w.as_str()))
}

fn genres_aus(w_pack: &[String], w_ordner: &[String], w_datei: &[String]) -> Vec<&'static str> {
    const GENRES: [(&str, &str); 21] = [
        ("house", "house"),
        ("garage", "garage"),
        ("drill", "drill"),
        ("trap", "trap"),
        ("phonk", "phonk"),
        ("techno", "techno"),
        ("eurodance", "eurodance"),
        ("afro", "afro"),
        ("afrobeat", "afro"),
        ("dnb", "dnb"),
        ("drum", "drums"),
        ("rnb", "rnb"),
        ("lofi", "lofi"),
        ("ambient", "ambient"),
        ("cyber", "cyber"),
        ("hardstyle", "hardstyle"),
        ("rave", "rave"),
        ("acid", "acid"),
        ("dub", "dub"),
        ("memphis", "memphis"),
        ("hip", "hip-hop"),
    ];
    let mut out = Vec::new();
    for (nadel, tag) in GENRES {
        if w_pack.iter().chain(w_ordner).chain(w_datei).any(|w| w == nadel) && !out.contains(&tag) {
            out.push(tag);
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Probelauf-Bericht (`docs/splice-import-probelauf.md`)
// ---------------------------------------------------------------------------

/// Führt den reinen Lese-Probelauf aus und schreibt den Markdown-Bericht (nichts in die Bibliothek!).
pub fn probelauf_bericht(quelle: &Path, bericht_pfad: &Path) -> Result<String, String> {
    let t0 = Instant::now();
    let alle = analysieren_alle(quelle)?;
    let laufzeit = t0.elapsed();

    let gesamt = alle.len();
    let packs: BTreeSet<&str> = alle.iter().map(|e| e.pack.as_str()).collect();
    let gesamt_bytes: u64 = alle.iter().map(|e| e.groesse).sum();
    let n_loops = alle.iter().filter(|e| e.ist_loop).count();
    let n_oneshots = gesamt - n_loops;
    let n_bpm = alle.iter().filter(|e| e.bpm.is_some()).count();
    let n_tonart = alle.iter().filter(|e| e.tonart.is_some()).count();
    let n_sicher = alle.iter().filter(|e| e.sicherheit == Sicherheit::Sicher).count();
    let n_mittel = alle.iter().filter(|e| e.sicherheit == Sicherheit::Mittel).count();
    let unsicher: Vec<&Einordnung> = alle.iter().filter(|e| e.sicherheit == Sicherheit::Unsicher).collect();

    let mut je_ordner: BTreeMap<String, Vec<&Einordnung>> = BTreeMap::new();
    for o in ZIELORDNER.iter().chain(VOCAL_ORDNER.iter()) {
        je_ordner.entry((*o).to_string()).or_default();
    }
    for e in &alle {
        je_ordner.entry(e.ziel_ordner.clone()).or_default().push(e);
    }

    // Reflink-Tauglichkeit zwischen Quelle und Ziel-Dateisystem prüfen (rein lesend via statfs/dev!)
    let reflink_status = reflink_vorpruefung(quelle, &bibliothek::standard_pfad());

    let mut md = String::with_capacity(64 * 1024);
    md.push_str("# Splice-Import: Probelauf (ohne Schreiben in die Bibliothek)\n\n");
    md.push_str("Dieser Bericht ist das Ergebnis des reinen Lese-Probelaufs über Stevens Splice-Sammlung.\n");
    md.push_str("**In `~/Musik/OSYNTH/Bibliothek/` wurde noch nichts geschrieben**, und der Splice-Ordner blieb vollständig unverändert.\n\n");

    md.push_str("## Überblick\n\n");
    md.push_str(&format!("- **Quelle (nur gelesen):** `{}`\n", quelle.display()));
    md.push_str(&format!("- **Dateien gesamt:** **{}** ({:.2} GB) aus **{}** Packs\n", gesamt, gesamt_bytes as f64 / 1e9, packs.len()));
    md.push_str(&format!("- **Aufteilung:** **{}** One-Shots / FX / Vocals · **{}** echte Loops\n", n_oneshots, n_loops));
    md.push_str(&format!("- **Erkannte Metadaten:** BPM bei **{}** Dateien ({:.1} %), Tonart bei **{}** Dateien ({:.1} %)\n", n_bpm, pct(n_bpm, gesamt), n_tonart, pct(n_tonart, gesamt)));
    md.push_str(&format!(
        "- **Sicherheit der Einordnung:** sicher **{}** ({:.1} %) · mittel **{}** ({:.1} %) · unsicher **{}** ({:.1} %)\n",
        n_sicher,
        pct(n_sicher, gesamt),
        n_mittel,
        pct(n_mittel, gesamt),
        unsicher.len(),
        pct(unsicher.len(), gesamt),
    ));
    md.push_str(&format!("- **Laufzeit der Vollanalyse (inkl. Klanganalyse aller {} Dateien):** {:.1} s\n\n", gesamt, laufzeit.as_secs_f64()));

    // 1. Vorgeschlagene Ordnerstruktur
    md.push_str("## 1. Vorgeschlagene Ordnerstruktur\n\n");
    md.push_str("Alle zehn vorhandenen Hauptordner der OSYNTH-Bibliothek (`Kicks`, `Snares und Claps`, `Hi-Hats und Becken`, `Percussion`, `Bass`, `Synths`, `Loops`, `FX`, `Vocals`, `Ablage`) bleiben erhalten. Wo ein Ordner sonst Hunderte gemischter Klänge enthielte, gibt es genau **eine** flache Unterebene (maximal 2 Ebenen tief). **One-Shots und Loops sind strikt getrennt** (alle Loops unter `Loops/`, alle One-Shots/FX/Vocals in den jeweiligen Fachordnern). `Ablage` bleibt frei für eigene manuelle Importe.\n\n");
    md.push_str("```text\n");
    md.push_str("Bibliothek/\n");
    md.push_str("  Samples/\n");
    md.push_str("    Kicks/                         ← Kick One-Shots\n");
    md.push_str("    Snares und Claps/\n");
    md.push_str("      Snares/                      ← Snares & Rimshots\n");
    md.push_str("      Claps und Snaps/             ← Claps & Finger Snaps\n");
    md.push_str("    Hi-Hats und Becken/\n");
    md.push_str("      Hi-Hats/                     ← Closed & Open Hi-Hats\n");
    md.push_str("      Becken/                      ← Crashes, Rides, Cymbals\n");
    md.push_str("    Percussion/                    ← Toms, Cowbells, Shakers, Congas, Bongos, Perc\n");
    md.push_str("    Bass/\n");
    md.push_str("      808/                         ← 808 One-Shots\n");
    md.push_str("      One-Shots/                   ← Synth-/Sub-/Reese-/Glitch-Bass One-Shots\n");
    md.push_str("    Synths/\n");
    md.push_str("      One-Shots/                   ← Synth Shots, Chords, Stabs, Plucks, Leads\n");
    md.push_str("      Keys/                        ← Piano, Rhodes, Organ, Wurlitzer, Bells, Mallets\n");
    md.push_str("      Gitarren/                    ← Gitarren- & Saiten-One-Shots\n");
    md.push_str("      Pads/                        ← Pads & lange tonale Flächen\n");
    md.push_str("    Loops/\n");
    md.push_str("      Drums/                       ← Volle Drum-Loops, Breaks, Beats\n");
    md.push_str("      Top und Perc/                ← Top-Loops, Hi-Hat-, Shaker- & Percussion-Loops\n");
    md.push_str("      Bass/                        ← Bass- & 808-Loops\n");
    md.push_str("      Synths und Keys/             ← Synth-, Melodie-, Chord-, Arp- & Keys-Loops\n");
    md.push_str("      Gitarren/                    ← Gitarren-Loops\n");
    md.push_str("      Vocals/                      ← Vocal-Loops & gesungene Hooks im Takt\n");
    md.push_str("      Sonstige/                    ← Gemischte Construction-Kit- & Texture-Loops\n");
    md.push_str("    FX/\n");
    md.push_str("      Risers und Impacts/          ← Risers, Sweeps, Uplifters, Downers, Impacts, Drops\n");
    md.push_str("      Atmos und Drones/            ← Atmos, Drones, Ambience, Textures, Soundscapes\n");
    md.push_str("      Geräusche und Foley/         ← Foley, Horror, Küche, Sprays, Tiere, UI/Game, Crowds\n");
    md.push_str("      Glitch und Sonstige/         ← Glitch, Laser, Zap, Scratch, Vinyl, Tape, Reverse\n");
    md.push_str("    Vocals/\n");
    md.push_str("      Phrasen und Hooks/           ← Vocal-Phrasen, Hooks, Spoken, Acapella-Teile\n");
    md.push_str("      One-Shots und Chops/         ← Vocal One-Shots, Chops, Adlibs, Shouts, Kawaii Voice\n");
    md.push_str("      Beatbox/                     ← Human-Beatbox-Samples & Kits\n");
    md.push_str("    Ablage/                        ← bleibt unverändert (Stevens bestehende Dateien)\n");
    md.push_str("  Schlagworte.json                 ← BPM, Tonart, Pack, Art & Schlagworte für die Suche\n");
    md.push_str("  Splice-Import.json               ← Merker bereits importierter Splice-Dateien (inkrementell)\n");
    md.push_str("```\n\n");

    // 2. Anzahl je Ordner
    md.push_str("## 2. Anzahl je Ordner\n\n");
    md.push_str("| Zielordner | Anzahl | Anteil | Loops | Sicher | Mittel | Unsicher |\n");
    md.push_str("|---|---:|---:|---:|---:|---:|---:|\n");
    let mut geordnet: Vec<&str> = ZIELORDNER.iter().chain(VOCAL_ORDNER.iter()).copied().collect();
    for k in je_ordner.keys() {
        if !geordnet.contains(&k.as_str()) {
            geordnet.push(k.as_str());
        }
    }
    for ordner in &geordnet {
        let liste = je_ordner.get(*ordner).map(Vec::as_slice).unwrap_or(&[]);
        let loops_hier = liste.iter().filter(|e| e.ist_loop).count();
        let s_hier = liste.iter().filter(|e| e.sicherheit == Sicherheit::Sicher).count();
        let m_hier = liste.iter().filter(|e| e.sicherheit == Sicherheit::Mittel).count();
        let u_hier = liste.iter().filter(|e| e.sicherheit == Sicherheit::Unsicher).count();
        md.push_str(&format!(
            "| `{ordner}` | {} | {:.1} % | {} | {} | {} | {} |\n",
            liste.len(),
            pct(liste.len(), gesamt),
            loops_hier,
            s_hier,
            m_hier,
            u_hier
        ));
    }
    md.push_str(&format!("| **Gesamt** | **{gesamt}** | **100,0 %** | **{n_loops}** | **{n_sicher}** | **{n_mittel}** | **{}** |\n\n", unsicher.len()));

    // 3. Stichproben je Ordner (gleichmäßig verteilt, bis zu 6 je Ordner)
    md.push_str("## 3. Stichproben je Ordner\n\n");
    for ordner in &geordnet {
        let liste = je_ordner.get(*ordner).map(Vec::as_slice).unwrap_or(&[]);
        if liste.is_empty() {
            continue;
        }
        md.push_str(&format!("### `{ordner}` ({} Dateien)\n\n", liste.len()));
        md.push_str("| Datei | Pack | Art | BPM | Tonart | Dauer | Begründung |\n");
        md.push_str("|---|---|---|---:|---|---:|---|\n");
        let n_proben = 6usize.min(liste.len());
        for idx in 0..n_proben {
            let pos = if n_proben <= 1 { 0 } else { idx * (liste.len() - 1) / (n_proben - 1) };
            let e = liste[pos];
            let bpm_t = e.bpm.map(|b| format!("{:.0}", b)).unwrap_or_else(|| "–".into());
            let ton_t = e.tonart.as_deref().unwrap_or("–");
            let art_t = if e.ist_loop { "Loop" } else { "One-Shot" };
            md.push_str(&format!(
                "| `{}` | {} | {} | {} | {} | {:.2} s | {} |\n",
                md_escape(&e.dateiname),
                md_escape(&e.pack),
                art_t,
                bpm_t,
                ton_t,
                e.dauer_s,
                md_escape(&e.grund),
            ));
        }
        md.push('\n');
    }

    // 4. Unsichere Fälle (vollständig aufgelistet!)
    md.push_str(&format!("## 4. Unsichere Fälle ({} Dateien)\n\n", unsicher.len()));
    if unsicher.is_empty() {
        md.push_str("Keine unsicheren Fälle gefunden.\n\n");
    } else {
        md.push_str("Diese Dateien hatten weder einen eindeutigen Ordner-/Dateinamen noch eine zweifelsfreie Einordnung (z. B. generische Namen wie `One_Shot_01.wav` oder unklare Sound-Design-Packs). Sie sind nach Klanganalyse vorläufig zugeordnet und können vor oder nach dem Import geprüft werden:\n\n");
        md.push_str("| Vorschlag | Quelle (relativ zu `packs/`) | Art | BPM | Tonart | Klanganalyse | Grund |\n");
        md.push_str("|---|---|---|---:|---|---|---|\n");
        for e in &unsicher {
            let bpm_t = e.bpm.map(|b| format!("{:.0}", b)).unwrap_or_else(|| "–".into());
            let ton_t = e.tonart.as_deref().unwrap_or("–");
            let art_t = if e.ist_loop { "Loop" } else { "One-Shot" };
            md.push_str(&format!(
                "| `{}` | `{}` | {} | {} | {} | {} | {} |\n",
                e.ziel_ordner,
                md_escape(&e.quell_rel),
                art_t,
                bpm_t,
                ton_t,
                md_escape(&e.klang_kurz),
                md_escape(&e.grund),
            ));
        }
        md.push('\n');
    }

    // 5. Wie die Kopien entstehen & inkrementelle Wiederholung
    md.push_str("## 5. Wie die Kopien entstehen (nach Freigabe)\n\n");
    md.push_str(&format!("- **Reflink-Vorprüfung:** {reflink_status}\n"));
    md.push_str("- **Technik:** Jede Datei wird per `cp --reflink=always` zunächst als versteckte temporäre Datei im Zielordner angelegt und anschließend atomar umbenannt (`rename`). Auf btrfs (`/home`) entstehen reine Copy-on-Write-Reflinks, die **0 Byte zusätzlichen Speicherplatz** belegen (statt 7,5+ GB).\n");
    md.push_str("- **Sicherheitsabbruch bei Reflink-Fehler:** Schlägt `cp --reflink=always` fehl (z. B. falsches Dateisystem oder anderer Mount), wird **niemals normal kopiert** – der Import bricht sofort mit klarer Fehlermeldung ab und hinterlässt keine halben Dateien.\n");
    md.push_str("- **Splice-Ordner bleibt unverändert:** Alle Dateien unter `~/.wine-splice/.../Splice/Samples/packs/` werden ausschließlich gelesen, damit Splice weiter synchronisieren kann.\n");
    md.push_str("- **Namenskonflikte:** Bestehende Dateien werden nie überschrieben. Bei identischem Inhalt entsteht keine zweite Kopie; bei gleichem Namen und anderem Inhalt vergibt OSYNTH automatisch Nummern (`Name (01).wav`, `Name (02).wav` …).\n");
    md.push_str("- **Schlagworte für die Suche:** BPM, Tonart, Pack, Art (`loop`/`one-shot`), Dauer und Kategorie-/Genre-Schlagworte werden atomar in `~/Musik/OSYNTH/Bibliothek/Schlagworte.json` gespeichert. OSYNTH durchsucht diese Schlagworte live in der Bibliotheksleiste (auch Mehrfachbegriffe wie `120 drum`, `dm vocal`, `eliminate 808`) und zieht Einträge beim Verschieben/Umbenennen in der Bibliothek mit.\n");
    md.push_str("- **Spätere Splice-Downloads (inkrementell):** `~/Musik/OSYNTH/Bibliothek/Splice-Import.json` protokolliert alle bereits importierten Quellpfade. Ein späterer Aufruf von `osynth --splice-import` überspringt alles Bekannte (auch wenn Steven Dateien inzwischen in der Bibliothek umsortiert hat) und sortiert ausschließlich neue Splice-Downloads ein.\n\n");
    md.push_str("### Befehl nach Freigabe\n\n");
    md.push_str("```bash\nosynth --splice-import\n```\n");

    if let Some(eltern) = bericht_pfad.parent()
        && !eltern.as_os_str().is_empty()
    {
        fs::create_dir_all(eltern).map_err(|e| format!("Bericht-Ordner anlegen: {e}"))?;
    }
    fs::write(bericht_pfad, &md).map_err(|e| format!("Bericht schreiben: {e}"))?;
    Ok(format!(
        "Probelauf fertig ({:.1} s): {gesamt} Dateien ({n_oneshots} One-Shots, {n_loops} Loops, {} unsicher) → {}",
        laufzeit.as_secs_f64(),
        unsicher.len(),
        bericht_pfad.display()
    ))
}

fn reflink_vorpruefung(quelle: &Path, ziel: &Path) -> String {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let qm = fs::metadata(quelle).ok();
        let zm = fs::metadata(ziel).ok().or_else(|| ziel.parent().and_then(|p| fs::metadata(p).ok()));
        if let (Some(q), Some(z)) = (qm, zm) {
            if q.dev() == z.dev() {
                return format!("Quelle und Bibliothek liegen auf demselben Gerät (dev {}), btrfs-Reflink (`cp --reflink=always`) ist direkt möglich.", q.dev());
            }
            return format!("ACHTUNG: Unterschiedliche Geräte/Mountpoints (Quelle dev {}, Ziel dev {}) – `cp --reflink=always` würde fehlschlagen und der Import bricht ohne Kopie ab.", q.dev(), z.dev());
        }
    }
    "Dateisystem-Prüfung erfolgt beim echten Lauf direkt über `cp --reflink=always`.".into()
}

fn pct(a: usize, b: usize) -> f64 {
    if b == 0 { 0.0 } else { a as f64 * 100.0 / b as f64 }
}

fn md_escape(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ")
}

// ---------------------------------------------------------------------------
// Echter Reflink-Import (erst nach Stevens Freigabe!)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct ImportErgebnis {
    pub neu_kopiert: usize,
    pub uebersprungen_manifest: usize,
    pub duplikat_inhalt: usize,
    pub gesamt_quelle: usize,
}

/// Führt den echten inkrementellen Reflink-Import in `bib_wurzel` aus.
/// Kopiert **ausschließlich** per `cp --reflink=always`; schlägt Reflink fehl, wird sofort
/// abgebrochen (niemals normale Kopie!).
pub fn import_ausfuehren(quelle: &Path, bib_wurzel: &Path) -> Result<ImportErgebnis, String> {
    let bib = Bibliothek::oeffnen(bib_wurzel)?;
    let manifest_pfad = bib.wurzel().join(MANIFEST_DATEI);
    let mut manifest = manifest_laden(&manifest_pfad)?;
    let mut sw = schlagworte::lesen_streng(bib.wurzel())?;

    let dateien = dateien_sammeln(quelle)?;
    let mut erg = ImportErgebnis { gesamt_quelle: dateien.len(), ..Default::default() };

    // Nur noch nicht importierte Quellpfade analysieren (inkrementell!)
    let mut neu_liste = Vec::new();
    for (abs, rel) in dateien {
        if manifest.importiert.contains_key(&rel) {
            erg.uebersprungen_manifest += 1;
        } else {
            neu_liste.push((abs, rel));
        }
    }
    if neu_liste.is_empty() {
        return Ok(erg);
    }

    // Neue Dateien parallel klassifizieren
    let n_threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 16);
    let chunk = neu_liste.len().div_ceil(n_threads);
    let mut klassifiziert = Vec::with_capacity(neu_liste.len());
    std::thread::scope(|s| {
        let mut handles = Vec::new();
        for teil in neu_liste.chunks(chunk) {
            handles.push(s.spawn(move || teil.iter().map(|(a, r)| klassifizieren(a, r)).collect::<Vec<_>>()));
        }
        for h in handles {
            if let Ok(mut v) = h.join() {
                klassifiziert.append(&mut v);
            }
        }
    });
    klassifiziert.sort_by(|a, b| a.quell_rel.cmp(&b.quell_rel));

    for e in klassifiziert {
        let ziel_ordner = bib.ordner_pfad(Path::new(&e.ziel_ordner))?;
        fs::create_dir_all(&ziel_ordner).map_err(|err| format!("Ordner ‚{}‘ anlegen: {err}", ziel_ordner.display()))?;
        let abgelegt = reflink_kopieren(&e.quell_abs, &ziel_ordner, &e.dateiname)?;
        let ziel_rel = bib
            .rel_pfad(&abgelegt.pfad)
            .map(|r| schlagworte::schluessel(&r))
            .ok_or_else(|| format!("Ziel ‚{}‘ liegt außerhalb der Bibliothek", abgelegt.pfad.display()))?;
        if abgelegt.neu {
            erg.neu_kopiert += 1;
        } else {
            erg.duplikat_inhalt += 1;
        }
        let mtime_s = fs::metadata(&e.quell_abs)
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        manifest.importiert.insert(e.quell_rel, ManifestEintrag { ziel_rel: ziel_rel.clone(), groesse: e.groesse, mtime_s });
        sw.eintraege.insert(
            ziel_rel,
            SampleEintrag {
                bpm: e.bpm,
                tonart: e.tonart,
                pack: Some(e.pack),
                art: Some(if e.ist_loop { "loop".into() } else { "one-shot".into() }),
                schlagworte: e.schlagworte,
                dauer_s: Some(e.dauer_s),
            },
        );
    }

    schlagworte::schreiben(bib.wurzel(), &sw)?;
    manifest_schreiben(&manifest_pfad, &manifest)?;
    Ok(erg)
}

/// Kopiert `quelle` ausschließlich per `cp --reflink=always` in `ziel_ordner` (atomar über
/// versteckte Temp-Datei; bei Namenskonflikt gleicher Inhalt → keine Kopie, sonst Nummer).
/// Schlägt Reflink fehl, wird **niemals normal kopiert**, sondern ein Fehler zurückgegeben.
pub fn reflink_kopieren(quelle: &Path, ziel_ordner: &Path, name: &str) -> Result<bibliothek::Abgelegt, String> {
    let sauber = dateiname_sauber(name);
    let ziel = match freier_platz(ziel_ordner, &sauber, quelle)? {
        Ok(p) => p,
        Err(vorhanden) => return Ok(bibliothek::Abgelegt { pfad: vorhanden, neu: false }),
    };
    let tmp = ziel_ordner.join(format!(".{sauber}.{}.osynth-reflink", std::process::id()));
    let _ = fs::remove_file(&tmp);
    let out = Command::new("cp")
        .arg("--reflink=always")
        .arg("--")
        .arg(quelle)
        .arg(&tmp)
        .output()
        .map_err(|e| format!("cp --reflink=always konnte nicht gestartet werden: {e}"))?;
    if !out.status.success() {
        let _ = fs::remove_file(&tmp);
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(format!(
            "Reflink-Kopie fehlgeschlagen (keine normale Kopie angelegt!) für ‚{}‘ → ‚{}‘: {stderr}",
            quelle.display(),
            ziel.display()
        ));
    }
    if ziel.exists() {
        let _ = fs::remove_file(&tmp);
        return Err(format!("Ziel ‚{}‘ ist während des Kopierens entstanden", ziel.display()));
    }
    fs::rename(&tmp, &ziel).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("Umbenennen nach ‚{}‘: {e}", ziel.display())
    })?;
    Ok(bibliothek::Abgelegt { pfad: ziel, neu: true })
}

fn dateiname_sauber(name: &str) -> String {
    let s: String = name.chars().map(|c| if c == '/' || c == '\0' || c.is_control() { '-' } else { c }).collect();
    let s = s.trim().trim_start_matches('.').trim().to_string();
    if s.is_empty() { "Sample.wav".into() } else { s }
}

/// `Ok(frei)` = freier Pfad, `Err(gleich)` = inhaltsgleiche Datei liegt schon dort.
fn freier_platz(ordner: &Path, name: &str, quelle: &Path) -> Result<Result<PathBuf, PathBuf>, String> {
    let p = Path::new(name);
    let stamm = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let endung = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    for i in 0..10_000 {
        let kandidat = if i == 0 { ordner.join(name) } else { ordner.join(format!("{stamm} ({i:02}){endung}")) };
        if !kandidat.exists() {
            return Ok(Ok(kandidat));
        }
        if gleicher_inhalt(&kandidat, quelle).map_err(|e| format!("‚{}‘: {e}", kandidat.display()))? {
            return Ok(Err(kandidat));
        }
    }
    Err(format!("Zu viele Dateien namens ‚{name}‘"))
}

fn gleicher_inhalt(a: &Path, b: &Path) -> std::io::Result<bool> {
    use std::io::Read;
    let (ma, mb) = (fs::metadata(a)?, fs::metadata(b)?);
    if !ma.is_file() || !mb.is_file() || ma.len() != mb.len() {
        return Ok(false);
    }
    let (mut fa, mut fb) = (File::open(a)?, File::open(b)?);
    let (mut ba, mut bb) = (vec![0u8; 64 * 1024], vec![0u8; 64 * 1024]);
    loop {
        let na = fa.read(&mut ba)?;
        let nb = fb.read(&mut bb)?;
        if na != nb || ba[..na] != bb[..nb] {
            return Ok(false);
        }
        if na == 0 {
            return Ok(true);
        }
    }
}

fn manifest_laden(pfad: &Path) -> Result<ImportManifest, String> {
    match fs::read_to_string(pfad) {
        Ok(t) => serde_json::from_str(&t).map_err(|e| format!("Splice-Import.json beschädigt: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(ImportManifest { version: 1, importiert: BTreeMap::new() }),
        Err(e) => Err(format!("Splice-Import.json lesen: {e}")),
    }
}

fn manifest_schreiben(pfad: &Path, m: &ImportManifest) -> Result<(), String> {
    let text = serde_json::to_string_pretty(m).map_err(|e| e.to_string())?;
    let tmp = pfad.with_file_name(format!(".{MANIFEST_DATEI}.{}.tmp", std::process::id()));
    (|| -> std::io::Result<()> {
        let mut f = File::create(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        fs::rename(&tmp, pfad)?;
        if let Some(eltern) = pfad.parent()
            && let Ok(dir) = File::open(eltern)
        {
            let _ = dir.sync_all();
        }
        Ok(())
    })()
    .map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("Splice-Import.json sichern: {e}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testaudio;

    #[test]
    fn klassifikation_trennt_loops_oneshots_und_kategorien() {
        let tmp = tempfile::tempdir().unwrap();
        let sr = 48_000u32;
        let anlegen = |rel: &str, sek: f64, hz: f32| {
            let p = tmp.path().join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            testaudio::wav(&p, sr, (sek * sr as f64) as usize, testaudio::sinus(sr, hz, 0.4));
            (p, rel.to_string())
        };
        let (p1, r1) = anlegen("Eliminate - Cyber Trap/one_shots/kicks/EL_kick_heavy.wav", 0.35, 55.0);
        let e1 = klassifizieren(&p1, &r1);
        assert_eq!(e1.ziel_ordner, "Kicks");
        assert!(!e1.ist_loop);

        let (p2, r2) = anlegen("THE ENDS - UK DRILL/Loops/Drum_Loops/TE_140_drum_loop_hard.wav", 6.857, 200.0);
        let e2 = klassifizieren(&p2, &r2);
        assert_eq!(e2.ziel_ordner, "Loops/Drums");
        assert!(e2.ist_loop);
        assert_eq!(e2.bpm, Some(140.0));

        let (p3, r3) = anlegen("Aerosol Sprays/Spray_Short_01.wav", 0.6, 5000.0);
        let e3 = klassifizieren(&p3, &r3);
        assert_eq!(e3.ziel_ordner, "FX/Geräusche und Foley");
        assert!(!e3.ist_loop);

        let (p4, r4) = anlegen("808 Essentials/808_Sub_Dm.wav", 1.1, 45.0);
        let e4 = klassifizieren(&p4, &r4);
        assert_eq!(e4.ziel_ordner, "Bass/808");
        assert_eq!(e4.tonart.as_deref(), Some("Dm"));

        let (p5, r5) = anlegen("Human Beatbox Samples/Kicks/BB_Kick_01.wav", 0.3, 80.0);
        let e5 = klassifizieren(&p5, &r5);
        assert_eq!(e5.ziel_ordner, "Vocals/Beatbox");
    }

    #[test]
    fn reflink_und_inkrementeller_import_auf_btrfs() {
        // Test im aktuellen Worktree (liegt auf /home = btrfs), niemals in Stevens Bibliothek!
        let basis = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-splice-reflink");
        let _ = fs::remove_dir_all(&basis);
        let quelle = basis.join("packs");
        let bib = basis.join("Bibliothek");
        let f1 = quelle.join("TestPack/One_Shots/Kicks/Test_Kick_01.wav");
        fs::create_dir_all(f1.parent().unwrap()).unwrap();
        testaudio::wav(&f1, 48_000, 12_000, testaudio::sinus(48_000, 60.0, 0.4));

        // 1. Lauf: importiert 1 Datei als Reflink + schreibt Schlagworte + Manifest
        let r1 = import_ausfuehren(&quelle, &bib).unwrap();
        assert_eq!(r1.neu_kopiert, 1);
        assert_eq!(r1.uebersprungen_manifest, 0);
        assert!(bib.join("Samples/Kicks/Test_Kick_01.wav").is_file());
        assert!(f1.is_file(), "Quelle bleibt unverändert");
        let idx = schlagworte::SchlagwortIndex::laden(&bib);
        assert!(idx.eintrag(Path::new("Kicks/Test_Kick_01.wav")).is_some());

        // 2. Lauf ohne neue Dateien: alles übersprungen, nichts doppelt kopiert
        let r2 = import_ausfuehren(&quelle, &bib).unwrap();
        assert_eq!(r2.neu_kopiert, 0);
        assert_eq!(r2.uebersprungen_manifest, 1);

        // 3. Neue Datei kommt dazu → nur die neue wird einsortiert
        let f2 = quelle.join("TestPack/Loops/Drum_Loops/Break_120bpm.wav");
        fs::create_dir_all(f2.parent().unwrap()).unwrap();
        testaudio::wav(&f2, 48_000, 48_000 * 4, testaudio::sinus(48_000, 220.0, 0.3));
        let r3 = import_ausfuehren(&quelle, &bib).unwrap();
        assert_eq!(r3.neu_kopiert, 1);
        assert_eq!(r3.uebersprungen_manifest, 1);
        assert!(bib.join("Samples/Loops/Drums/Break_120bpm.wav").is_file());

        let _ = fs::remove_dir_all(&basis);
    }

    #[test]
    fn reflink_bricht_bei_unmoeglichem_reflink_ohne_kopie_ab() {
        // /tmp ist tmpfs (unterstützt kein Reflink), Ziel liegt auf btrfs (/home) → Reflink MUSS scheitern!
        let tmp = tempfile::tempdir_in("/tmp").unwrap();
        let ziel_basis = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-splice-crossfs");
        let _ = fs::remove_dir_all(&ziel_basis);
        fs::create_dir_all(&ziel_basis).unwrap();
        let quelle = tmp.path().join("Cross.wav");
        testaudio::wav(&quelle, 48_000, 4800, testaudio::sinus(48_000, 440.0, 0.2));

        let err = reflink_kopieren(&quelle, &ziel_basis, "Cross.wav").unwrap_err();
        assert!(err.contains("Reflink-Kopie fehlgeschlagen"), "{err}");
        assert!(!ziel_basis.join("Cross.wav").exists(), "Bei Reflink-Fehler darf keine normale Kopie entstehen!");
        let _ = fs::remove_dir_all(&ziel_basis);
    }
}
