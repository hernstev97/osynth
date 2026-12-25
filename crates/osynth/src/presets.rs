//! Presets für einzelne Geräte und ganze Geräte-Ketten sichern und laden (OSY-41).
//!
//! Ablage: `$XDG_DATA_HOME/osynth/presets/` (sonst `~/.local/share/osynth/presets/`), überschreibbar
//! mit der Umgebungsvariable `OSYNTH_PRESETS` oder für isolierte Tests mit [`ordner_vorgeben`].
//!
//! * `geraete/<schluessel>/<name>.json`: Einzel-Presets (eigene Geräte als JSON, fremde Plugins
//!   mit Base64-kodiertem Rohzustand, sodass Presets projektübergreifend funktionieren).
//! * `ketten/<name>.json`: komplette Geräte-Kette einer Spur, eines Busses oder des Masters.
//! * `baender/multiband/<name>.json`: Band-Vorlagen der Multiband-Dynamik (OSY-61): die
//!   Einstellungen eines einzelnen Bands. Die Vorlage „Standard“ gilt für neue Bänder.
//!
//! Geschrieben wird atomar (`tmp -> fsync -> rename -> dir-fsync`), Namen werden gegen
//! Pfad-Ausbruch bereinigt, defekte Dateien werden beim Auflisten übersprungen.
use crate::malen;
use crate::mixer::{self, KanalId};
use crate::theme;
use crate::widgets;
use crate::zustand::Auswahl;
use eframe::egui::{self, Align2, Id, Rect, Sense, Ui, pos2, vec2};
use osynth_modell::{EigenGeraet, Inhalt, Kanal, Makro, MbBand, Parameter, Plugin, PluginFormat, Projekt, neue_id};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;

/// Umgebungsvariable für einen eigenen Preset-Ordner (Tests, portable Nutzung).
pub const PFAD_VARIABLE: &str = "OSYNTH_PRESETS";

pub const PRESET_FORMAT: u32 = 1;

thread_local! {
    static TEST_ORDNER: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

/// Preset-Ordner für den aktuellen Thread vorgeben (isoliert parallele Tests).
pub fn ordner_vorgeben(pfad: Option<PathBuf>) {
    TEST_ORDNER.with(|o| *o.borrow_mut() = pfad);
}

/// Basis-Ordner für Presets und Geräte-Ketten.
pub fn basis_ordner() -> PathBuf {
    if let Some(p) = TEST_ORDNER.with(|o| o.borrow().clone()) {
        return p;
    }
    if let Some(p) = std::env::var_os(PFAD_VARIABLE).filter(|v| !v.is_empty()) {
        return PathBuf::from(p);
    }
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(xdg).join("osynth").join("presets");
    }
    if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(home).join(".local").join("share").join("osynth").join("presets");
    }
    PathBuf::from(".osynth-presets")
}

// ---------------------------------------------------------------------------
// Datenformat
// ---------------------------------------------------------------------------

/// Gespeichertes Preset eines einzelnen Geräts (eigenes Gerät oder fremdes Plugin).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GeraetePreset {
    #[serde(default = "format_eins")]
    pub format: u32,
    pub name: String,
    pub plugin_format: PluginFormat,
    pub plugin_id: String,
    pub plugin_name: String,
    #[serde(default)]
    pub hersteller: String,
    #[serde(default)]
    pub pfad: String,
    #[serde(default)]
    pub instrument: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eigen: Option<EigenGeraet>,
    /// Rohzustand fremder Plugins (Base64), damit Presets projektunabhängig sind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zustand_b64: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub makros: Vec<Makro>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parameter: Vec<Parameter>,
}

/// Gespeicherte Geräte-Kette eines Kanals (Spur, Bus oder Master).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct KettenPreset {
    #[serde(default = "format_eins")]
    pub format: u32,
    pub name: String,
    #[serde(default)]
    pub geraete: Vec<GeraetePreset>,
}

fn format_eins() -> u32 {
    PRESET_FORMAT
}

/// Aktionen, die aus dem Geräte-Fenster, der Geräte-Kette oder dem Ketten-Menü an `App` gehen.
#[derive(Clone, Debug)]
pub enum PresetAktion {
    GeraetSichern { plugin_id: String, name: String },
    GeraetLaden { plugin_id: String, name: String },
    GeraetLoeschen { plugin_id: String, name: String },
    KetteSichern { kanal: KanalId, name: String },
    KetteLaden { kanal: KanalId, name: String, anhaengen: bool },
    KetteLoeschen { name: String },
}

fn aktionen_id() -> Id {
    Id::unique("osynth-preset-aktionen")
}

/// Preset-Aktion für diesen Frame vormerken (`App` holt sie nach dem Zeichnen ab).
pub fn melden(ctx: &egui::Context, a: PresetAktion) {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Vec<PresetAktion>>(aktionen_id()).push(a);
    });
}

/// Alle vorgemerkten Preset-Aktionen abholen.
pub fn abholen(ctx: &egui::Context) -> Vec<PresetAktion> {
    ctx.data_mut(|d| std::mem::take(d.get_temp_mut_or_default::<Vec<PresetAktion>>(aktionen_id())))
}

/// Zuletzt geladenen/gesicherten Preset-Namen je Plugin-Instanz merken (nur Anzeige).
fn aktiv_id(plugin_id: &str) -> Id {
    Id::unique(("osynth-preset-aktiv", plugin_id))
}

pub fn aktives_preset(ctx: &egui::Context, plugin_id: &str) -> Option<String> {
    ctx.data(|d| d.get_temp::<Option<String>>(aktiv_id(plugin_id))).flatten()
}

pub fn aktives_preset_setzen(ctx: &egui::Context, plugin_id: &str, name: Option<String>) {
    ctx.data_mut(|d| d.insert_temp(aktiv_id(plugin_id), name));
}

// ---------------------------------------------------------------------------
// Dateinamen, Schlüssel, atomares Schreiben, Base64
// ---------------------------------------------------------------------------

/// Sicheren Dateinamen aus einem Nutzer-Namen bilden (kein Pfad-Ausbruch, keine Steuerzeichen).
pub fn sicherer_dateiname(name: &str) -> Option<String> {
    if name.contains("..") {
        return None;
    }
    let sauber: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.' | '+' | '(' | ')') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let sauber = sauber.trim().trim_matches('.').trim().to_string();
    if sauber.is_empty() { None } else { Some(sauber) }
}

/// Ordner-Schlüssel für ein Gerät (eindeutig je Plugin-Art/ID, dateisystemsicher).
pub fn geraet_schluessel(pl: &Plugin) -> String {
    if pl.format == PluginFormat::Eigen {
        let slug: String = pl.plugin_id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect();
        return format!("eigen-{slug}");
    }
    let fmt = match pl.format {
        PluginFormat::Clap => "clap",
        PluginFormat::Vst3 => "vst3",
        PluginFormat::Eigen => "eigen",
    };
    let hash = Inhalt::von_bytes(pl.plugin_id.as_bytes());
    format!("{fmt}-{}", hash.kurz())
}

fn geraete_ordner(pl: &Plugin) -> PathBuf {
    basis_ordner().join("geraete").join(geraet_schluessel(pl))
}

fn ketten_ordner() -> PathBuf {
    basis_ordner().join("ketten")
}

static TMP_ZAEHLER: AtomicU64 = AtomicU64::new(0);

/// Atomares Schreiben: Temp-Datei im Zielordner → fsync → rename → Verzeichnis-fsync.
fn schreiben_atomar(ziel: &Path, inhalt: &[u8]) -> Result<(), String> {
    let ordner = ziel.parent().ok_or_else(|| "ungültiger Preset-Pfad".to_string())?;
    std::fs::create_dir_all(ordner).map_err(|e| format!("Ordner anlegen: {e}"))?;
    let nr = TMP_ZAEHLER.fetch_add(1, Ordering::Relaxed);
    let tmp = ordner.join(format!(".preset-tmp-{}-{nr}.json", std::process::id()));
    let mut f = std::fs::File::create(&tmp).map_err(|e| format!("Preset schreiben: {e}"))?;
    f.write_all(inhalt).map_err(|e| format!("Preset schreiben: {e}"))?;
    f.sync_all().map_err(|e| format!("Preset synchronisieren: {e}"))?;
    drop(f);
    std::fs::rename(&tmp, ziel).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("Preset umbenennen: {e}")
    })?;
    if let Ok(dir) = std::fs::File::open(ordner) {
        let _ = dir.sync_all();
    }
    dir_cache_invalidieren(ordner);
    Ok(())
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64_kodieren(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64[((n >> 18) & 63) as usize] as char);
        out.push(B64[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { B64[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { B64[(n & 63) as usize] as char } else { '=' });
    }
    out
}

pub fn base64_dekodieren(s: &str) -> Result<Vec<u8>, String> {
    let bytes: Vec<u8> = s.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if !bytes.len().is_multiple_of(4) {
        return Err("ungültige Base64-Länge".into());
    }
    let val = |b: u8| -> Result<u32, String> {
        match b {
            b'A'..=b'Z' => Ok((b - b'A') as u32),
            b'a'..=b'z' => Ok((b - b'a' + 26) as u32),
            b'0'..=b'9' => Ok((b - b'0' + 52) as u32),
            b'+' => Ok(62),
            b'/' => Ok(63),
            _ => Err(format!("ungültiges Base64-Zeichen: {}", b as char)),
        }
    };
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for chunk in bytes.chunks_exact(4) {
        let c0 = val(chunk[0])?;
        let c1 = val(chunk[1])?;
        let pad2 = chunk[2] == b'=';
        let pad3 = chunk[3] == b'=';
        let c2 = if pad2 { 0 } else { val(chunk[2])? };
        let c3 = if pad3 { 0 } else { val(chunk[3])? };
        let n = (c0 << 18) | (c1 << 12) | (c2 << 6) | c3;
        out.push(((n >> 16) & 0xff) as u8);
        if !pad2 {
            out.push(((n >> 8) & 0xff) as u8);
        }
        if !pad3 {
            out.push((n & 0xff) as u8);
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Laden, Sichern, Auflisten, Löschen
// ---------------------------------------------------------------------------

pub fn geraete_preset_bauen(pl: &Plugin, name: &str, zustand_bytes: Option<&[u8]>) -> GeraetePreset {
    GeraetePreset {
        format: PRESET_FORMAT,
        name: name.trim().to_string(),
        plugin_format: pl.format,
        plugin_id: pl.plugin_id.clone(),
        plugin_name: pl.name.clone(),
        hersteller: pl.hersteller.clone(),
        pfad: pl.pfad.clone(),
        instrument: pl.instrument,
        eigen: pl.eigen.clone(),
        zustand_b64: zustand_bytes.map(base64_kodieren),
        makros: pl.makros.clone(),
        parameter: pl.parameter.clone(),
    }
}

pub fn geraet_sichern(pl: &Plugin, name: &str, zustand_bytes: Option<&[u8]>) -> Result<PathBuf, String> {
    if matches!(&pl.eigen, Some(EigenGeraet::Unbekannt(_))) {
        return Err("Für unbekannte Geräte können keine Presets gespeichert werden".into());
    }
    let datei = sicherer_dateiname(name).ok_or_else(|| "Bitte einen gültigen Preset-Namen eingeben".to_string())?;
    let preset = geraete_preset_bauen(pl, name, zustand_bytes);
    let json = serde_json::to_vec_pretty(&preset).map_err(|e| format!("Preset serialisieren: {e}"))?;
    let ziel = geraete_ordner(pl).join(format!("{datei}.json"));
    schreiben_atomar(&ziel, &json)?;
    Ok(ziel)
}

pub fn geraet_listen(pl: &Plugin) -> Vec<String> {
    (*json_namen_im_ordner_arc(&geraete_ordner(pl))).clone()
}

pub fn geraet_listen_arc(pl: &Plugin) -> Arc<Vec<String>> {
    json_namen_im_ordner_arc(&geraete_ordner(pl))
}

pub fn geraet_laden(pl: &Plugin, name: &str) -> Result<GeraetePreset, String> {
    let datei = sicherer_dateiname(name).ok_or_else(|| "ungültiger Preset-Name".to_string())?;
    let pfad = geraete_ordner(pl).join(format!("{datei}.json"));
    let text = std::fs::read_to_string(&pfad).map_err(|e| format!("Preset lesen: {e}"))?;
    let preset: GeraetePreset = serde_json::from_str(&text).map_err(|e| format!("Preset beschädigt: {e}"))?;
    if preset.plugin_format != pl.format || preset.plugin_id != pl.plugin_id {
        return Err(format!("Preset „{name}“ gehört zu „{}“, nicht zu „{}“", preset.plugin_name, pl.name));
    }
    Ok(preset)
}

pub fn geraet_loeschen(pl: &Plugin, name: &str) -> Result<(), String> {
    let datei = sicherer_dateiname(name).ok_or_else(|| "ungültiger Preset-Name".to_string())?;
    let ordner = geraete_ordner(pl);
    let pfad = ordner.join(format!("{datei}.json"));
    if pfad.exists() {
        std::fs::remove_file(&pfad).map_err(|e| format!("Preset löschen: {e}"))?;
        dir_cache_invalidieren(&ordner);
    }
    Ok(())
}

/// Wendet ein Geräte-Preset auf eine bestehende Instanz an.
pub fn preset_anwenden(
    preset: &GeraetePreset,
    pl: &mut Plugin,
    mut zustand_ablegen: impl FnMut(&str, &[u8]) -> Result<(), String>,
) -> Result<(), String> {
    if matches!(&pl.eigen, Some(EigenGeraet::Unbekannt(_))) {
        return Err("Auf unbekannte Geräte können keine Presets angewendet werden".into());
    }
    if let Some(EigenGeraet::Unbekannt(u)) = &preset.eigen {
        return Err(format!("Preset gehört zu einem unbekannten Gerät („{}“)", u.art));
    }
    if let Some(eigen) = &preset.eigen {
        pl.eigen = Some(eigen.clone());
    }
    if let Some(b64) = &preset.zustand_b64 {
        let bytes = base64_dekodieren(b64)?;
        zustand_ablegen(&pl.id, &bytes)?;
    }
    if !preset.makros.is_empty() {
        pl.makros = preset.makros.clone();
    }
    if !preset.parameter.is_empty() {
        pl.parameter = preset.parameter.clone();
    }
    Ok(())
}

pub fn kette_sichern(
    name: &str,
    kanal: &Kanal,
    zustand_lesen: impl Fn(&Plugin) -> Option<Vec<u8>>,
) -> Result<PathBuf, String> {
    let datei = sicherer_dateiname(name).ok_or_else(|| "Bitte einen gültigen Ketten-Namen eingeben".to_string())?;
    if kanal.geraete.is_empty() {
        return Err("Die Geräte-Kette ist leer".into());
    }
    let geraete = kanal
        .geraete
        .iter()
        .map(|pl| {
            let bytes = zustand_lesen(pl);
            geraete_preset_bauen(pl, &pl.name, bytes.as_deref())
        })
        .collect();
    let kette = KettenPreset { format: PRESET_FORMAT, name: name.trim().to_string(), geraete };
    let json = serde_json::to_vec_pretty(&kette).map_err(|e| format!("Kette serialisieren: {e}"))?;
    let ziel = ketten_ordner().join(format!("{datei}.json"));
    schreiben_atomar(&ziel, &json)?;
    Ok(ziel)
}

pub fn kette_listen() -> Vec<String> {
    (*json_namen_im_ordner_arc(&ketten_ordner())).clone()
}

pub fn kette_listen_arc() -> Arc<Vec<String>> {
    json_namen_im_ordner_arc(&ketten_ordner())
}

pub fn kette_laden(name: &str) -> Result<KettenPreset, String> {
    let datei = sicherer_dateiname(name).ok_or_else(|| "ungültiger Ketten-Name".to_string())?;
    let pfad = ketten_ordner().join(format!("{datei}.json"));
    let text = std::fs::read_to_string(&pfad).map_err(|e| format!("Kette lesen: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("Geräte-Kette beschädigt: {e}"))
}

pub fn kette_loeschen(name: &str) -> Result<(), String> {
    let datei = sicherer_dateiname(name).ok_or_else(|| "ungültiger Ketten-Name".to_string())?;
    let ordner = ketten_ordner();
    let pfad = ordner.join(format!("{datei}.json"));
    if pfad.exists() {
        std::fs::remove_file(&pfad).map_err(|e| format!("Kette löschen: {e}"))?;
        dir_cache_invalidieren(&ordner);
    }
    Ok(())
}

/// Lädt eine gespeicherte Geräte-Kette in `kanal` (ersetzend oder anhängend), legt neue
/// Instanz-IDs an und speichert etwaige Plugin-Zustände im Projekt.
/// Externe Plugin-Pfade werden über `osynth_plugin_host::plugin_pfad_pruefen` geprüft;
/// unvertrauenswürdige Einträge werden übersprungen.
pub fn kette_anwenden(
    kette: &KettenPreset,
    kanal: &mut Kanal,
    anhaengen: bool,
    zustand_ablegen: impl FnMut(&str, &[u8]) -> Result<(), String>,
) -> Result<usize, String> {
    kette_anwenden_mit(kette, kanal, anhaengen, zustand_ablegen, osynth_plugin_host::plugin_pfad_pruefen)
}

fn kette_anwenden_mit(
    kette: &KettenPreset,
    kanal: &mut Kanal,
    anhaengen: bool,
    mut zustand_ablegen: impl FnMut(&str, &[u8]) -> Result<(), String>,
    pfad_pruefen: impl Fn(PluginFormat, &str) -> Result<String, String>,
) -> Result<usize, String> {
    let mut neue_plugins = Vec::with_capacity(kette.geraete.len());
    let mut zustaende: Vec<(String, Vec<u8>)> = Vec::new();
    for gp in &kette.geraete {
        if gp.plugin_format != PluginFormat::Eigen
            && pfad_pruefen(gp.plugin_format, &gp.pfad).is_err()
        {
            continue;
        }
        let id = neue_id("pl");
        let mut pl = Plugin {
            id: id.clone(),
            name: gp.plugin_name.clone(),
            hersteller: gp.hersteller.clone(),
            format: gp.plugin_format,
            pfad: gp.pfad.clone(),
            plugin_id: gp.plugin_id.clone(),
            instrument: gp.instrument,
            umgangen: false,
            zustand: None,
            makros: gp.makros.clone(),
            parameter: gp.parameter.clone(),
            sidechain: Vec::new(),
            eigen: gp.eigen.clone(),
        };
        crate::eigen::einrichten(&mut pl);
        if let Some(b64) = &gp.zustand_b64 {
            let bytes = base64_dekodieren(b64)?;
            zustaende.push((id, bytes));
        }
        neue_plugins.push(pl);
    }
    let anzahl = neue_plugins.len();
    if !anhaengen && (!neue_plugins.is_empty() || kette.geraete.is_empty()) {
        kanal.geraete.clear();
    }
    kanal.geraete.extend(neue_plugins);
    for (id, bytes) in zustaende {
        zustand_ablegen(&id, &bytes)?;
    }
    Ok(anzahl)
}

struct DirCacheEintrag {
    mtime: Option<SystemTime>,
    namen: Arc<Vec<String>>,
}

const MAX_DIR_CACHE: usize = 256;

fn dir_cache() -> &'static Mutex<HashMap<PathBuf, DirCacheEintrag>> {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, DirCacheEintrag>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn dir_cache_invalidieren(ordner: &Path) {
    if let Ok(mut c) = dir_cache().lock() {
        c.remove(ordner);
    }
}

static DIR_SCANS: AtomicU64 = AtomicU64::new(0);

/// Anzahl echter `fs::read_dir`-Durchläufe in den Preset-Ordnern (für Benchmarks/Tests).
pub fn dir_scans_zaehler() -> u64 {
    DIR_SCANS.load(Ordering::Relaxed)
}

fn json_namen_im_ordner_arc(ordner: &Path) -> Arc<Vec<String>> {
    let mtime = std::fs::metadata(ordner).ok().and_then(|m| m.modified().ok());
    if let Ok(c) = dir_cache().lock()
        && let Some(e) = c.get(ordner)
        && e.mtime == mtime
    {
        return Arc::clone(&e.namen);
    }
    DIR_SCANS.fetch_add(1, Ordering::Relaxed);
    let namen = Arc::new(match std::fs::read_dir(ordner) {
        Ok(rd) => {
            let mut namen: Vec<String> = rd
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.extension().and_then(|x| x.to_str()) == Some("json"))
                .filter(|p| !p.file_name().and_then(|n| n.to_str()).unwrap_or("").starts_with('.'))
                .filter_map(|p| p.file_stem().map(|s| s.to_string_lossy().to_string()))
                .collect();
            namen.sort_by_key(|n| n.to_lowercase());
            namen
        }
        Err(_) => Vec::new(),
    });
    if let Ok(mut c) = dir_cache().lock() {
        if c.len() >= MAX_DIR_CACHE && !c.contains_key(ordner) {
            c.clear();
        }
        c.insert(ordner.to_path_buf(), DirCacheEintrag { mtime, namen: Arc::clone(&namen) });
    }
    namen
}

// ---------------------------------------------------------------------------
// Band-Vorlagen der Multiband-Dynamik (OSY-61)
// ---------------------------------------------------------------------------

/// Gespeicherte Einstellungen eines einzelnen Bands der Multiband-Dynamik. Platz und Grenzen
/// stehen mit darin, gelten beim Anwenden aber nicht (das Band behält seine Lage).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BandVorlage {
    pub format: u32,
    pub name: String,
    pub band: MbBand,
}

/// Name der Vorlage, die für neue Bänder gilt (wie „Default“ im Vorbild).
pub const BAND_STANDARD: &str = "Standard";

fn band_ordner() -> PathBuf {
    basis_ordner().join("baender").join("multiband")
}

pub fn band_sichern(name: &str, band: &MbBand) -> Result<PathBuf, String> {
    let datei = sicherer_dateiname(name).ok_or_else(|| "Bitte einen gültigen Namen eingeben".to_string())?;
    let vorlage = BandVorlage { format: PRESET_FORMAT, name: name.trim().to_string(), band: band.clone() };
    let json = serde_json::to_vec_pretty(&vorlage).map_err(|e| format!("Vorlage serialisieren: {e}"))?;
    let ziel = band_ordner().join(format!("{datei}.json"));
    schreiben_atomar(&ziel, &json)?;
    Ok(ziel)
}

pub fn band_listen() -> Vec<String> {
    (*json_namen_im_ordner_arc(&band_ordner())).clone()
}

pub fn band_listen_arc() -> Arc<Vec<String>> {
    json_namen_im_ordner_arc(&band_ordner())
}

pub fn band_laden(name: &str) -> Result<MbBand, String> {
    let datei = sicherer_dateiname(name).ok_or_else(|| "ungültiger Name".to_string())?;
    let text = std::fs::read_to_string(band_ordner().join(format!("{datei}.json"))).map_err(|e| format!("Vorlage lesen: {e}"))?;
    let vorlage: BandVorlage = serde_json::from_str(&text).map_err(|e| format!("Vorlage beschädigt: {e}"))?;
    Ok(vorlage.band)
}

pub fn band_loeschen(name: &str) -> Result<(), String> {
    let datei = sicherer_dateiname(name).ok_or_else(|| "ungültiger Name".to_string())?;
    let ordner = band_ordner();
    let pfad = ordner.join(format!("{datei}.json"));
    if pfad.exists() {
        std::fs::remove_file(&pfad).map_err(|e| format!("Vorlage löschen: {e}"))?;
        dir_cache_invalidieren(&ordner);
    }
    Ok(())
}

/// Teil des Menüs „Bandeinstellungen“ im Fenster der Multiband-Dynamik: gespeicherte Vorlagen
/// laden und löschen, das Band `aktuell` unter einem Namen sichern. Liefert das Band einer
/// angeklickten Vorlage; der Aufrufer überträgt es auf die gewählten Bänder.
pub fn band_vorlagen_popup(ui: &mut Ui, aktuell: &MbBand, eingabe_id: Id) -> Option<MbBand> {
    malen::menue_buendig(ui);
    let mut geladen = None;
    let liste = band_listen_arc();
    if !liste.is_empty() {
        malen::menue_titel(ui, "Vorlagen");
        for name in liste.iter() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = theme::abstand::XS;
                let w = (ui.available_width() - theme::H_M - theme::abstand::XS).max(120.0);
                let (zr, r) = ui.allocate_exact_size(vec2(w, theme::H_M), Sense::click());
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Vorlage laden: {name}")));
                let z = theme::Zustand::von(&r);
                if let (Some(bg), _) = theme::knopf_farben(theme::Knopf::Still, z) {
                    ui.painter().rect_filled(zr, theme::ecke_m(), bg);
                }
                let fg = if z.hover || z.gedrueckt { theme::t_hi() } else { theme::t() };
                malen::text_in(ui.painter(), zr.shrink2(vec2(theme::abstand::M, 0.0)), name, theme::schrift(theme::FS_BASIS), fg);
                if r.clicked() {
                    geladen = band_laden(name).ok();
                    ui.close();
                }
                let (dr, dr_resp) = ui.allocate_exact_size(vec2(theme::H_M, theme::H_M), Sense::click());
                dr_resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Vorlage löschen: {name}")));
                let dz = theme::Zustand::von(&dr_resp);
                if let (Some(bg), _) = theme::knopf_farben(theme::Knopf::Still, dz) {
                    ui.painter().rect_filled(dr, theme::ecke_m(), bg);
                }
                let (m, s) = (dr.center(), 3.5);
                let f = if dz.hover || dz.gedrueckt { theme::red() } else { theme::t_3() };
                ui.painter().line_segment([m + vec2(-s, -s), m + vec2(s, s)], theme::strich_stark(ui.pixels_per_point(), f));
                ui.painter().line_segment([m + vec2(-s, s), m + vec2(s, -s)], theme::strich_stark(ui.pixels_per_point(), f));
                if dr_resp.clicked() {
                    let _ = band_loeschen(name);
                }
            });
        }
        malen::menue_trenner(ui);
    }
    malen::menue_titel(ui, "Als Vorlage sichern");
    let mut name: String = ui.data(|d| d.get_temp(eingabe_id)).unwrap_or_default();
    let mut sichern = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = theme::abstand::S;
        ui.add_space(theme::abstand::XS);
        let (feld_r, _) = ui.allocate_exact_size(vec2(150.0, theme::H_M), Sense::hover());
        let te = malen::eingabefeld(ui, feld_r, eingabe_id.with("feld"), &mut name, "Name …", theme::schrift(theme::FS_TEXT), false);
        te.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Vorlagen-Name"));
        let enter = te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let gueltig = sicherer_dateiname(&name).is_some();
        let art = if gueltig { theme::Knopf::Akzent } else { theme::Knopf::Normal };
        if (malen::knopf_art(ui, "Sichern", art, gueltig).clicked() || enter) && gueltig {
            sichern = true;
        }
    });
    ui.horizontal(|ui| {
        ui.add_space(theme::abstand::M);
        ui.label(egui::RichText::new(format!("„{BAND_STANDARD}“ gilt für neue Bänder")).font(theme::schrift(theme::FS_NEBEN)).color(theme::t_3()));
    });
    if sichern {
        let _ = band_sichern(name.trim(), aktuell);
        name.clear();
        ui.close();
    }
    ui.data_mut(|d| d.insert_temp(eingabe_id, name));
    geladen
}

// ---------------------------------------------------------------------------
// Oberfläche: Einzel-Preset (Fensterkopf & Kette) und Ketten-Menü
// ---------------------------------------------------------------------------

/// Kompakter Preset-Knopf im Kopf eines eigenen Geräte-Fensters (OSY-41).
pub fn eigen_preset_knopf(ui: &mut Ui, rect: Rect, id: Id, pl: &mut Plugin) {
    let resp = ui.interact(rect, id, Sense::click());
    let aktiv = aktives_preset(ui.ctx(), &pl.id);
    let label = aktiv.as_deref().unwrap_or("Standard");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, format!("Preset: {label}")));
    let offen = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    let p = ui.painter();
    let z = theme::Zustand::von(&resp).an(offen);
    let bg = if z.gedrueckt {
        theme::well()
    } else if z.hover || offen {
        theme::mischen(theme::well(), theme::WEISS, 0.05)
    } else {
        theme::well()
    };
    p.rect_filled(rect, theme::ecke_m(), bg);
    if offen || z.hover {
        malen::rahmen(p, rect, theme::RADIUS_M, if offen { theme::akzent() } else { theme::hair() });
    }
    p.text(rect.left_center() + vec2(theme::abstand::M, 0.0), Align2::LEFT_CENTER, "Preset", theme::schrift(theme::FS_TEXT), theme::t_3());
    let pfeil = Rect::from_center_size(pos2(rect.right() - theme::abstand::L, rect.center().y), vec2(theme::ICON_M, theme::ICON_M));
    widgets::text_gekuerzt(
        p,
        Rect::from_x_y_ranges(rect.left() + 56.0..=pfeil.left() - theme::abstand::XS, rect.y_range()),
        Align2::LEFT_CENTER,
        label,
        theme::schrift(theme::FS_TEXT),
        if aktiv.is_some() { theme::t() } else { theme::t_2() },
    );
    widgets::icon(p, pfeil, widgets::Icon::Pfeil, if z.hover || offen { theme::t_hi() } else { theme::t_2() });

    egui::Popup::menu(&resp)
        .frame(malen::menue_rahmen())
        .gap(theme::abstand::XS)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .width(264.0)
        .show(|ui| {
            geraet_preset_popup(ui, pl, id.with("eingabe"));
        });
}

/// Interaktive Preset-Zeile in der Geräte-Kette (für Instrumente und Geräte, OSY-41).
pub fn geraet_preset_zeile(ui: &mut Ui, rect: Rect, id: Id, pl: &mut Plugin) {
    eigen_preset_knopf(ui, rect, id, pl);
}

/// Inhalt eines Geräte-Preset-Menüs: Werkseinstellung (bei eigenen Geräten), gespeicherte
/// Presets laden/löschen, aktuelles Gerät als Preset sichern.
pub fn geraet_preset_popup(ui: &mut Ui, pl: &mut Plugin, eingabe_id: Id) {
    malen::menue_buendig(ui);
    malen::menue_titel(ui, &format!("Presets · {}", pl.name));
    if let Some(art) = pl.eigen_art() {
        if malen::menue_eintrag(ui, "Standard (Werkseinstellung)", "", true).clicked() {
            pl.eigen = Some(art.standard());
            aktives_preset_setzen(ui.ctx(), &pl.id, None);
            ui.close();
        }
    }
    let liste = geraet_listen_arc(pl);
    let aktiv = aktives_preset(ui.ctx(), &pl.id);
    if !liste.is_empty() {
        malen::menue_trenner(ui);
        for name in liste.iter() {
            let ist_aktiv = aktiv.as_deref() == Some(name.as_str());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = theme::abstand::XS;
                let w = (ui.available_width() - theme::H_M - theme::abstand::XS).max(120.0);
                let (zr, r) = ui.allocate_exact_size(vec2(w, theme::H_M), Sense::click());
                r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, ist_aktiv, format!("Preset laden: {name}")));
                let z = theme::Zustand::von(&r);
                if let (Some(bg), _) = theme::knopf_farben(theme::Knopf::Still, z) {
                    ui.painter().rect_filled(zr, theme::ecke_m(), bg);
                }
                let fg = if ist_aktiv { theme::akzent() } else if z.hover || z.gedrueckt { theme::t_hi() } else { theme::t() };
                malen::text_in(ui.painter(), zr.shrink2(vec2(theme::abstand::M, 0.0)), name, theme::schrift(theme::FS_BASIS), fg);
                if r.clicked() {
                    if pl.eigen.is_some() {
                        if let Ok(preset) = geraet_laden(pl, name) {
                            let _ = preset_anwenden(&preset, pl, |_, _| Ok(()));
                            aktives_preset_setzen(ui.ctx(), &pl.id, Some(name.clone()));
                        }
                    } else {
                        melden(ui.ctx(), PresetAktion::GeraetLaden { plugin_id: pl.id.clone(), name: name.clone() });
                    }
                    ui.close();
                }
                let (dr, dr_resp) = ui.allocate_exact_size(vec2(theme::H_M, theme::H_M), Sense::click());
                dr_resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Preset löschen: {name}")));
                let dz = theme::Zustand::von(&dr_resp);
                if let (Some(bg), _) = theme::knopf_farben(theme::Knopf::Still, dz) {
                    ui.painter().rect_filled(dr, theme::ecke_m(), bg);
                }
                let (m, s) = (dr.center(), 3.5);
                let f = if dz.hover || dz.gedrueckt { theme::red() } else { theme::t_3() };
                ui.painter().line_segment([m + vec2(-s, -s), m + vec2(s, s)], egui::Stroke::new(1.4, f));
                ui.painter().line_segment([m + vec2(-s, s), m + vec2(s, -s)], egui::Stroke::new(1.4, f));
                if dr_resp.clicked() {
                    melden(ui.ctx(), PresetAktion::GeraetLoeschen { plugin_id: pl.id.clone(), name: name.clone() });
                }
            });
        }
    } else {
        ui.add_space(theme::abstand::XS);
        ui.horizontal(|ui| {
            ui.add_space(theme::abstand::M);
            ui.label(egui::RichText::new("Noch keine eigenen Presets").font(theme::schrift(theme::FS_NEBEN)).color(theme::t_3()));
        });
        ui.add_space(theme::abstand::XS);
    }
    malen::menue_trenner(ui);
    malen::menue_titel(ui, "Als Preset sichern");
    let mut name: String = ui.data(|d| d.get_temp(eingabe_id)).unwrap_or_default();
    let mut sichern = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = theme::abstand::S;
        ui.add_space(theme::abstand::XS);
        let (feld_r, _) = ui.allocate_exact_size(vec2(160.0, theme::H_M), Sense::hover());
        let te = malen::eingabefeld(ui, feld_r, eingabe_id.with("feld"), &mut name, "Preset-Name …", theme::schrift(theme::FS_TEXT), false);
        te.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Preset-Name"));
        let enter = te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let gueltig = sicherer_dateiname(&name).is_some();
        let art = if gueltig { theme::Knopf::Akzent } else { theme::Knopf::Normal };
        if (malen::knopf_art(ui, "Sichern", art, gueltig).clicked() || enter) && gueltig {
            sichern = true;
        }
    });
    if sichern {
        let sauber = name.trim().to_string();
        if pl.eigen.is_some() {
            if geraet_sichern(pl, &sauber, None).is_ok() {
                aktives_preset_setzen(ui.ctx(), &pl.id, Some(sauber));
            }
        } else {
            melden(ui.ctx(), PresetAktion::GeraetSichern { plugin_id: pl.id.clone(), name: sauber });
        }
        name.clear();
        ui.close();
    }
    ui.data_mut(|d| d.insert_temp(eingabe_id, name));
}

/// Knopf „Ketten ⌄“ rechts in der Kopfzeile des Reiters „Geräte“ (OSY-41).
pub fn ketten_knopf(ui: &mut Ui, projekt: &Projekt, auswahl: &Auswahl) {
    let Some(kanal_id) = KanalId::aus_auswahl(auswahl).filter(|k| mixer::kanal(projekt, k).is_some()) else {
        return;
    };
    let hat_geraete = mixer::kanal(projekt, &kanal_id).is_some_and(|k| !k.geraete.is_empty());
    let seg = malen::Segment {
        text: Some("Ketten".into()),
        chevron: true,
        tipp: Some("Geräte-Ketten sichern und laden (OSY-41)".into()),
        ..Default::default()
    };
    let b = malen::grp_breite(ui.painter(), malen::GrpArt::Klein, std::slice::from_ref(&seg));
    let (r, _) = ui.allocate_exact_size(vec2(b, theme::GRP_SM_H), Sense::hover());
    let (rs, _) = malen::grp(ui, Id::unique("geraete-ketten-knopf"), pos2(r.min.x, r.center().y), malen::GrpArt::Klein, &[seg]);
    rs[0].widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Geräte-Ketten"));
    egui::Popup::menu(&rs[0])
        .frame(malen::menue_rahmen())
        .gap(theme::abstand::XS)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .width(284.0)
        .show(|ui| {
            malen::menue_buendig(ui);
            malen::menue_titel(ui, "Geräte-Ketten");
            let liste = kette_listen_arc();
            if liste.is_empty() {
                ui.add_space(theme::abstand::XS);
                ui.horizontal(|ui| {
                    ui.add_space(theme::abstand::M);
                    ui.label(egui::RichText::new("Noch keine Ketten gesichert").font(theme::schrift(theme::FS_NEBEN)).color(theme::t_3()));
                });
                ui.add_space(theme::abstand::XS);
            } else {
                for name in liste.iter() {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = theme::abstand::XS;
                        let w = (ui.available_width() - 2.0 * theme::H_M - 2.0 * theme::abstand::XS).max(110.0);
                        let (zr, resp) = ui.allocate_exact_size(vec2(w, theme::H_M), Sense::click());
                        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Kette laden: {name}")));
                        let z = theme::Zustand::von(&resp);
                        if let (Some(bg), _) = theme::knopf_farben(theme::Knopf::Still, z) {
                            ui.painter().rect_filled(zr, theme::ecke_m(), bg);
                        }
                        malen::text_in(ui.painter(), zr.shrink2(vec2(theme::abstand::M, 0.0)), name, theme::schrift(theme::FS_BASIS), if z.hover || z.gedrueckt { theme::t_hi() } else { theme::t() });
                        if resp.on_hover_text("Klick ersetzt die Geräte-Kette dieses Kanals").clicked() {
                            melden(ui.ctx(), PresetAktion::KetteLaden { kanal: kanal_id.clone(), name: name.clone(), anhaengen: false });
                            ui.close();
                        }
                        // „+“ hängt die Kette hinten an
                        let (ar, ar_resp) = ui.allocate_exact_size(vec2(theme::H_M, theme::H_M), Sense::click());
                        ar_resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Kette anhängen: {name}")));
                        let az = theme::Zustand::von(&ar_resp);
                        let (abg, afg) = theme::knopf_farben(theme::Knopf::Still, az);
                        if let Some(bg) = abg {
                            ui.painter().rect_filled(ar, theme::ecke_m(), bg);
                        }
                        widgets::icon(ui.painter(), Rect::from_center_size(ar.center(), vec2(theme::ICON_S, theme::ICON_S)), widgets::Icon::Plus, afg);
                        if ar_resp.on_hover_text("An bestehende Kette anhängen").clicked() {
                            melden(ui.ctx(), PresetAktion::KetteLaden { kanal: kanal_id.clone(), name: name.clone(), anhaengen: true });
                            ui.close();
                        }
                        // ✕ löscht
                        let (dr, dr_resp) = ui.allocate_exact_size(vec2(theme::H_M, theme::H_M), Sense::click());
                        dr_resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Kette löschen: {name}")));
                        let dz = theme::Zustand::von(&dr_resp);
                        if let (Some(bg), _) = theme::knopf_farben(theme::Knopf::Still, dz) {
                            ui.painter().rect_filled(dr, theme::ecke_m(), bg);
                        }
                        let (m, s) = (dr.center(), 3.5);
                        let f = if dz.hover || dz.gedrueckt { theme::red() } else { theme::t_3() };
                        ui.painter().line_segment([m + vec2(-s, -s), m + vec2(s, s)], egui::Stroke::new(1.4, f));
                        ui.painter().line_segment([m + vec2(-s, s), m + vec2(s, -s)], egui::Stroke::new(1.4, f));
                        if dr_resp.on_hover_text("Gespeicherte Kette löschen").clicked() {
                            melden(ui.ctx(), PresetAktion::KetteLoeschen { name: name.clone() });
                        }
                    });
                }
            }
            malen::menue_trenner(ui);
            malen::menue_titel(ui, "Aktuelle Kette sichern");
            let eid = Id::unique("osynth-kette-name");
            let mut kname: String = ui.data(|d| d.get_temp(eid)).unwrap_or_default();
            let mut sichern = false;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = theme::abstand::S;
                ui.add_space(theme::abstand::XS);
                let (feld_r, _) = ui.allocate_exact_size(vec2(178.0, theme::H_M), Sense::hover());
                let te = ui
                    .add_enabled_ui(hat_geraete, |ui| {
                        malen::eingabefeld(
                            ui,
                            feld_r,
                            eid.with("feld"),
                            &mut kname,
                            if hat_geraete { "Ketten-Name …" } else { "Kette ist leer" },
                            theme::schrift(theme::FS_TEXT),
                            false,
                        )
                    })
                    .inner;
                te.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, hat_geraete, "Ketten-Name"));
                let enter = hat_geraete && te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let ok = hat_geraete && sicherer_dateiname(&kname).is_some();
                let art = if ok { theme::Knopf::Akzent } else { theme::Knopf::Normal };
                if (malen::knopf_art(ui, "Sichern", art, ok).clicked() || enter) && ok {
                    sichern = true;
                }
            });
            if sichern {
                melden(ui.ctx(), PresetAktion::KetteSichern { kanal: kanal_id.clone(), name: kname.trim().to_string() });
                kname.clear();
                ui.close();
            }
            ui.data_mut(|d| d.insert_temp(eid, kname));
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use osynth_modell::{EigenArt, EqEinstellung, KompEinstellung, SpurArt};

    static TEST_SPERRE: Mutex<()> = Mutex::new(());

    fn temp_ordner(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("osynth-presets-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn band_vorlagen_sichern_laden_loeschen() {
        let _sperre = TEST_SPERRE.lock().unwrap_or_else(|e| e.into_inner());
        ordner_vorgeben(Some(temp_ordner("band")));
        assert!(band_listen().is_empty());
        assert!(band_laden(BAND_STANDARD).is_err(), "ohne Vorlage gilt die Werkseinstellung");
        let mut b = MbBand::neu(3, 200.0, 2000.0);
        b.schwelle_db = -31.5;
        b.ratio = 8.0;
        band_sichern("Weich & breit", &b).unwrap();
        band_sichern(BAND_STANDARD, &b).unwrap();
        assert_eq!(band_listen(), vec!["Standard".to_string(), "Weich _ breit".to_string()]);
        assert_eq!(band_laden("Weich & breit").unwrap(), b);
        // kein Ausbruch aus dem Ordner, kaputte Datei wird gemeldet statt übernommen
        assert!(band_sichern("../oben", &b).is_err() && band_laden("../oben").is_err());
        std::fs::write(band_ordner().join("Kaputt.json"), b"{nicht json").unwrap();
        assert!(band_laden("Kaputt").is_err());
        band_loeschen(BAND_STANDARD).unwrap();
        assert!(band_laden(BAND_STANDARD).is_err());
        ordner_vorgeben(None);
    }

    #[test]
    fn base64_und_dateinamen_sicher() {
        for daten in [b"".as_slice(), b"a", b"ab", b"abc", b"OSYNTH\x00\xff\xfe12345"] {
            let enc = base64_kodieren(daten);
            let dec = base64_dekodieren(&enc).unwrap();
            assert_eq!(dec, daten);
        }
        assert!(base64_dekodieren("abc").is_err());
        assert_eq!(sicherer_dateiname("  Bass Warm  "), Some("Bass Warm".into()));
        assert_eq!(sicherer_dateiname("../geheim"), None);
        assert_eq!(sicherer_dateiname("..."), None);
        assert_eq!(sicherer_dateiname("a/b\\c"), Some("a_b_c".into()));
    }

    #[test]
    fn geraete_preset_und_kette_rundlauf() {
        let _sperre = TEST_SPERRE.lock().unwrap_or_else(|e| e.into_inner());
        let dir = temp_ordner("rundlauf");
        ordner_vorgeben(Some(dir.clone()));

        let mut p = Projekt::neu("Test", 120.0);
        let s = p.spur_hinzufuegen("Bass", SpurArt::Audio);
        let eq = s.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
        if let Some(EigenGeraet::KanalEq(e)) = &mut eq.eigen {
            e.ausgang_db = -3.5;
        }
        let eq_clone = eq.clone();

        // Einzel-Preset sichern & laden
        geraet_sichern(&eq_clone, "Warm Bass", None).unwrap();
        assert_eq!(geraet_listen(&eq_clone), vec!["Warm Bass"]);

        let mut eq2 = eq_clone.clone();
        eq2.eigen = Some(EigenGeraet::KanalEq(EqEinstellung::default()));
        let geladen = geraet_laden(&eq2, "Warm Bass").unwrap();
        preset_anwenden(&geladen, &mut eq2, |_, _| Ok(())).unwrap();
        assert_eq!(eq2.eigen, eq_clone.eigen);

        // Kette mit eigenem Gerät + fremdem Plugin mit Zustand sichern & auf neuen Kanal laden
        let komp = s.kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor);
        if let Some(EigenGeraet::Kompressor(k)) = &mut komp.eigen {
            k.schwelle_db = -18.0;
        }
        let clap_root = dir.join("clap");
        std::fs::create_dir_all(&clap_root).unwrap();
        let fake_pfad = clap_root.join("fake.clap").to_string_lossy().to_string();
        let fremd = s.kanal.plugin_hinzufuegen(PluginFormat::Clap, &fake_pfad, "id.fake", "FakeFX");
        let fremd_id = fremd.id.clone();

        kette_sichern("Vocal Strip", &s.kanal, |pl| {
            (pl.id == fremd_id).then(|| vec![1u8, 2, 3, 250, 0, 42])
        })
        .unwrap();
        assert_eq!(kette_listen(), vec!["Vocal Strip"]);

        let mut ziel_kanal = Kanal::default();
        let kp = kette_laden("Vocal Strip").unwrap();
        let mut abgelegt: Vec<(String, Vec<u8>)> = Vec::new();
        let n = kette_anwenden_mit(
            &kp,
            &mut ziel_kanal,
            false,
            |id, bytes| {
                abgelegt.push((id.to_string(), bytes.to_vec()));
                Ok(())
            },
            |fmt, pfad| osynth_plugin_host::plugin_pfad_pruefen_mit_wurzeln(fmt, pfad, std::slice::from_ref(&clap_root)),
        )
        .unwrap();
        assert_eq!(n, 3);
        assert_eq!(ziel_kanal.geraete.len(), 3);
        assert_ne!(ziel_kanal.geraete[0].id, eq_clone.id, "neue Instanz-ID");
        assert_eq!(ziel_kanal.geraete[0].eigen, eq_clone.eigen);
        assert!(matches!(&ziel_kanal.geraete[1].eigen, Some(EigenGeraet::Kompressor(KompEinstellung { schwelle_db, .. })) if (*schwelle_db - -18.0).abs() < 1e-9));
        assert_eq!(abgelegt.len(), 1);
        assert_eq!(abgelegt[0].0, ziel_kanal.geraete[2].id);
        assert_eq!(abgelegt[0].1, vec![1u8, 2, 3, 250, 0, 42]);

        // Anhängen lässt bestehende Geräte stehen
        let n2 = kette_anwenden_mit(
            &kp,
            &mut ziel_kanal,
            true,
            |_, _| Ok(()),
            |fmt, pfad| osynth_plugin_host::plugin_pfad_pruefen_mit_wurzeln(fmt, pfad, std::slice::from_ref(&clap_root)),
        )
        .unwrap();
        assert_eq!(n2, 3);
        assert_eq!(ziel_kanal.geraete.len(), 6);

        // Löschen
        geraet_loeschen(&eq_clone, "Warm Bass").unwrap();
        assert!(geraet_listen(&eq_clone).is_empty());
        kette_loeschen("Vocal Strip").unwrap();
        assert!(kette_listen().is_empty());

        ordner_vorgeben(None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn kette_anwenden_blockiert_unsicheren_plugin_pfad() {
        let mut p = Projekt::neu("Test", 120.0);
        let s = p.spur_hinzufuegen("Spur", SpurArt::Audio);
        let eq = s.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq).clone();
        let kette = KettenPreset {
            format: PRESET_FORMAT,
            name: "Hostile".into(),
            geraete: vec![
                geraete_preset_bauen(&eq, "EQ", None),
                GeraetePreset {
                    format: PRESET_FORMAT,
                    name: "EvilSo".into(),
                    plugin_format: PluginFormat::Clap,
                    plugin_id: "evil.so".into(),
                    plugin_name: "EvilSo".into(),
                    hersteller: String::new(),
                    pfad: "/tmp/evil.so".into(),
                    instrument: false,
                    eigen: None,
                    zustand_b64: Some(base64_kodieren(b"payload")),
                    makros: Vec::new(),
                    parameter: Vec::new(),
                },
                GeraetePreset {
                    format: PRESET_FORMAT,
                    name: "EvilTraversal".into(),
                    plugin_format: PluginFormat::Clap,
                    plugin_id: "evil.trav".into(),
                    plugin_name: "EvilTraversal".into(),
                    hersteller: String::new(),
                    pfad: "~/.clap/../../tmp/evil.so".into(),
                    instrument: false,
                    eigen: None,
                    zustand_b64: None,
                    makros: Vec::new(),
                    parameter: Vec::new(),
                },
                GeraetePreset {
                    format: PRESET_FORMAT,
                    name: "EvilClapTmp".into(),
                    plugin_format: PluginFormat::Clap,
                    plugin_id: "evil.clap".into(),
                    plugin_name: "EvilClapTmp".into(),
                    hersteller: String::new(),
                    pfad: "/tmp/evil.clap".into(),
                    instrument: false,
                    eigen: None,
                    zustand_b64: None,
                    makros: Vec::new(),
                    parameter: Vec::new(),
                },
                GeraetePreset {
                    format: PRESET_FORMAT,
                    name: "EvilRel".into(),
                    plugin_format: PluginFormat::Vst3,
                    plugin_id: "evil.rel".into(),
                    plugin_name: "EvilRel".into(),
                    hersteller: String::new(),
                    pfad: "relative/evil.vst3".into(),
                    instrument: false,
                    eigen: None,
                    zustand_b64: None,
                    makros: Vec::new(),
                    parameter: Vec::new(),
                },
            ],
        };
        let mut ziel = Kanal::default();
        let mut abgelegt = Vec::new();
        let n = kette_anwenden(&kette, &mut ziel, false, |id, b| {
            abgelegt.push((id.to_string(), b.to_vec()));
            Ok(())
        })
        .unwrap();
        assert_eq!(n, 1, "nur das eigene Gerät darf übernommen werden, unsichere externe Pfade nicht");
        assert_eq!(ziel.geraete.len(), 1);
        assert_eq!(ziel.geraete[0].format, PluginFormat::Eigen);
        assert!(abgelegt.is_empty(), "Zustand eines abgewiesenen Plugins darf nicht abgelegt werden");

        // Eine Kette, die ausschließlich unsichere Plugins enthält, löscht bestehende Geräte nicht
        let nur_boese = KettenPreset {
            format: PRESET_FORMAT,
            name: "NurBoese".into(),
            geraete: vec![kette.geraete[1].clone()],
        };
        let n2 = kette_anwenden(&nur_boese, &mut ziel, false, |_, _| Ok(())).unwrap();
        assert_eq!(n2, 0);
        assert_eq!(ziel.geraete.len(), 1, "bestehender EQ bleibt erhalten");
    }

    #[test]
    fn dir_cache_spart_read_dir_und_invalidiert_bei_aenderung() {
        let _sperre = TEST_SPERRE.lock().unwrap_or_else(|e| e.into_inner());
        let dir = temp_ordner("dircache");
        ordner_vorgeben(Some(dir.clone()));

        let mut p = Projekt::neu("Test", 120.0);
        let s = p.spur_hinzufuegen("Bass", SpurArt::Audio);
        let eq = s.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq).clone();

        geraet_sichern(&eq, "Alpha", None).unwrap();
        let vorher = dir_scans_zaehler();
        for _ in 0..20 {
            assert_eq!(geraet_listen(&eq), vec!["Alpha"]);
        }
        assert_eq!(dir_scans_zaehler() - vorher, 1, "20 Aufrufe dürfen nur 1× read_dir ausführen");

        geraet_sichern(&eq, "Beta", None).unwrap();
        assert_eq!(geraet_listen(&eq), vec!["Alpha", "Beta"]);
        geraet_loeschen(&eq, "Alpha").unwrap();
        assert_eq!(geraet_listen(&eq), vec!["Beta"]);

        ordner_vorgeben(None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
