//! Export: Projekt offline als WAV, FLAC oder MP3 rendern — als Master oder als Stems je
//! Spur/Bus, optional normalisiert (OSY-35). Nutzt immer denselben `Kern::prozess` wie der Echtbetrieb.
use crate::export_kodierer as kod;
use crate::kern::{Frist, KernOptionen};
use crate::samples::GeteilterSampleCache;
use crate::steuerung::{SteuerOptionen, paar_mit};
use crate::{Befehl, Export, ExportErgebnis, ExportFormat, ExportOptionen, ExportQuelle, Normalisieren, SampleQuelle, Schutz, StemZiel};
use osynth_modell::Projekt;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::Duration;

/// Wartezeit je Plugin und Block beim Export (nicht echtzeitkritisch)
const EXPORT_FRIST_NS: u64 = 20_000_000_000;
const BLOCK: usize = 1024;

pub(crate) fn exportieren(
    projekt: &Projekt,
    samples: &dyn SampleQuelle,
    export: &Export,
    fortschritt: &mut dyn FnMut(f32),
) -> Result<PathBuf, String> {
    let opt = ExportOptionen {
        ziel: export.ziel.clone(),
        bereich: export.bereich,
        abtastrate: export.abtastrate,
        format: ExportFormat::Wav { bits: export.bits },
        ausklang_s: export.ausklang_s,
        normalisieren: Normalisieren::Aus,
        quelle: ExportQuelle::Master,
    };
    let erg = exportieren_erweitert(projekt, samples, &opt, fortschritt)?;
    erg.dateien
        .into_iter()
        .next()
        .map(|(p, _)| p)
        .ok_or_else(|| "Export erzeugte keine Datei".into())
}

pub(crate) fn exportieren_erweitert(
    projekt: &Projekt,
    samples: &dyn SampleQuelle,
    opt: &ExportOptionen,
    fortschritt: &mut dyn FnMut(f32),
) -> Result<ExportErgebnis, String> {
    format_pruefen(opt.format, opt.abtastrate)?;
    match &opt.quelle {
        ExportQuelle::Master => {
            let (mut l, mut r) = rendern(projekt, samples, opt.bereich, opt.abtastrate, opt.ausklang_s, fortschritt)?;
            let spitze_db = kod::normalisieren_anwenden(&mut l, &mut r, opt.normalisieren);
            kod::datei_schreiben(&opt.ziel, opt.abtastrate, opt.format, &l, &r)?;
            fortschritt(1.0);
            Ok(ExportErgebnis { dateien: vec![(opt.ziel.clone(), spitze_db)] })
        }
        ExportQuelle::Stems { ziele, mit_master_fx } => {
            if ziele.is_empty() {
                return Err("Keine Spuren oder Busse für den Stem-Export gewählt".into());
            }
            std::fs::create_dir_all(&opt.ziel).map_err(|e| format!("Export-Ordner {}: {e}", opt.ziel.display()))?;
            // Bereich vor dem Beschneiden vom gesamten Projekt bestimmen, damit alle Stems
            // identische Länge erhalten (auch wenn ein beschnittener Stem keine eigenen Clips hat).
            let bereich = opt.bereich.or_else(|| Some((0.0, projekt.ende())));
            // Gemeinsamer Sample-Cache über alle Stems: Audiodateien werden einmalig dekodiert,
            // umgerechnet und gedehnt statt S-fach.
            let sample_cache = GeteilterSampleCache::default();
            let gesamt = ziele.len() as f32;
            let mut genutzt: HashSet<String> = HashSet::new();
            let mut dateien = Vec::with_capacity(ziele.len());
            for (idx, z) in ziele.iter().enumerate() {
                let (stem_projekt, basis_name) = stem_projekt_bauen(projekt, z, *mit_master_fx)?;
                let nr = format!("{:02}", idx + 1);
                let sauber = sicherer_stem_name(&basis_name);
                let mut dateiname = format!("{nr} - {sauber}");
                let mut anhang = 2u32;
                while !genutzt.insert(dateiname.to_lowercase()) {
                    dateiname = format!("{nr} - {sauber} ({anhang})");
                    anhang += 1;
                }
                let pfad = opt.ziel.join(format!("{dateiname}.{}", opt.format.endung()));
                let basis_f = idx as f32 / gesamt;
                let mut teil_f = |f: f32| fortschritt((basis_f + f / gesamt).min(0.999));
                let (mut l, mut r) = rendern_mit_cache(
                    &stem_projekt,
                    samples,
                    bereich,
                    opt.abtastrate,
                    opt.ausklang_s,
                    Some(&sample_cache),
                    &mut teil_f,
                )?;
                let spitze_db = kod::normalisieren_anwenden(&mut l, &mut r, opt.normalisieren);
                kod::datei_schreiben(&pfad, opt.abtastrate, opt.format, &l, &r)?;
                dateien.push((pfad, spitze_db));
            }
            fortschritt(1.0);
            Ok(ExportErgebnis { dateien })
        }
    }
}

/// Eine Spur offline als 32-Bit-Float-WAV einfrieren (OSY-32, vor Fader/Pan/Sends).
/// Startet nur die Plugins dieser Spur (plus etwaige Sidechain-Quellen eingefrorener Effekte).
/// Liefert `(start_schlaege, ende_schlaege)` inkl. Ausklang.
#[allow(clippy::too_many_arguments)]
pub(crate) fn spur_einfrieren(
    projekt: &Projekt,
    spur_id: &str,
    samples: &dyn SampleQuelle,
    ziel_wav: &Path,
    sr: u32,
    mit_effekten: bool,
    ausklang_s: f64,
    fortschritt: &mut dyn FnMut(f32),
) -> Result<(f64, f64), String> {
    format_pruefen(ExportFormat::Wav { bits: 32 }, sr)?;
    let quelle_spur = projekt
        .spur(spur_id)
        .ok_or_else(|| format!("Spur „{spur_id}“ zum Einfrieren nicht gefunden"))?;
    if quelle_spur.ist_ordner() {
        return Err("Ordner-Spuren können nicht direkt eingefroren werden".into());
    }
    let ende_spur = quelle_spur
        .clips
        .iter()
        .filter(|c| !c.stumm && c.laenge > 0.0 && c.position.is_finite())
        .map(|c| c.position + c.laenge)
        .fold(0.0, f64::max);
    if !(ende_spur > 0.0) {
        return Err("Die Spur enthält keine aktiven Clips zum Einfrieren".into());
    }

    // Transitiv benötigte Sidechain-Quellen der eingefrorenen Geräte sammeln, damit unbeteiligte
    // Spuren/Busse für das Einfrieren keine Plugin-Prozesse starten müssen.
    let mut benoetigt: HashSet<String> = HashSet::new();
    benoetigt.insert(spur_id.to_string());
    let mut offen: Vec<String> = Vec::new();
    for g in quelle_spur.kanal.geraete.iter().filter(|g| mit_effekten || g.instrument) {
        for q in &g.sidechain {
            if benoetigt.insert(q.kanal.clone()) {
                offen.push(q.kanal.clone());
            }
        }
    }
    if let Some(kit) = quelle_spur.drumkit_aktiv() {
        for kl in crate::drumkit::aktive_klaenge(kit) {
            for g in &kl.kanal.geraete {
                for q in &g.sidechain {
                    if benoetigt.insert(q.kanal.clone()) {
                        offen.push(q.kanal.clone());
                    }
                }
            }
        }
    }
    while let Some(id) = offen.pop() {
        // Falls `id` ein Bus oder Summen-Stapel ist, alle einspeisenden Spuren/Busse mitnehmen
        for s in &projekt.spuren {
            let speist = matches!(&s.kanal.ausgang, osynth_modell::Ausgang::Bus(b) if *b == id)
                || s.kanal.sends.iter().any(|x| x.ziel == id)
                || s.eltern_id.as_deref() == Some(id.as_str());
            if speist && benoetigt.insert(s.id.clone()) {
                offen.push(s.id.clone());
            }
            if s.id == id {
                for g in &s.kanal.geraete {
                    for q in &g.sidechain {
                        if benoetigt.insert(q.kanal.clone()) {
                            offen.push(q.kanal.clone());
                        }
                    }
                }
            }
        }
        for b in &projekt.busse {
            let speist = matches!(&b.kanal.ausgang, osynth_modell::Ausgang::Bus(z) if *z == id)
                || b.kanal.sends.iter().any(|x| x.ziel == id);
            if speist && benoetigt.insert(b.id.clone()) {
                offen.push(b.id.clone());
            }
            if b.id == id {
                for g in &b.kanal.geraete {
                    for q in &g.sidechain {
                        if benoetigt.insert(q.kanal.clone()) {
                            offen.push(q.kanal.clone());
                        }
                    }
                }
            }
        }
    }

    let mut p = projekt.clone();
    p.spuren.retain(|s| benoetigt.contains(&s.id));
    p.busse.retain(|b| benoetigt.contains(&b.id));
    for s in &mut p.spuren {
        s.kanal.solo = false;
        if let Some(kit) = &mut s.drumkit {
            for kl in &mut kit.klaenge {
                kl.kanal.solo = false;
            }
        }
        for na in &mut s.neben_ausgaenge {
            na.kanal.solo = false;
        }
    }
    for b in &mut p.busse {
        b.kanal.solo = false;
    }
    if let Some(s) = p.spuren.iter_mut().find(|s| s.id == spur_id) {
        s.eingefroren = None;
        s.kanal.lautstaerke_db = 0.0;
        s.kanal.pan = 0.0;
        s.kanal.stumm = false;
        s.kanal.solo = true;
        s.kanal.sends.clear();
        s.kanal.ausgang = osynth_modell::Ausgang::Master;
        s.eltern_id = None;
        if !mit_effekten {
            s.kanal.geraete.retain(|g| g.instrument);
        }
        // Fader-/Pan-/Stumm-/Send-Automation bleibt live; nur Plugin-Automation eingefrorener
        // Geräte wird mit eingebacken.
        let behalten_ids: HashSet<String> = s.kanal.geraete.iter().map(|g| g.id.clone()).collect();
        s.kanal.automation.kurven.retain(|k| {
            matches!(&k.ziel, osynth_modell::AutomationsZiel::Parameter { plugin, .. } if behalten_ids.contains(plugin))
        });
    }
    p.master = osynth_modell::Kanal::master();
    p.varispeed = osynth_modell::Varispeed::default();

    let (l, r) = rendern(&p, samples, Some((0.0, ende_spur)), sr, ausklang_s.max(0.0), fortschritt)?;
    let dauer_s = l.len() as f64 / sr as f64;
    let ende_schlaege = p.zeitkarte().schlag(dauer_s).max(ende_spur);
    kod::datei_schreiben(ziel_wav, sr, ExportFormat::Wav { bits: 32 }, &l, &r)?;
    fortschritt(1.0);
    Ok((0.0, ende_schlaege))
}

fn format_pruefen(format: ExportFormat, sr: u32) -> Result<(), String> {
    if !(8000..=384_000).contains(&sr) {
        return Err(format!("Export: Abtastrate {sr} Hz ist ungültig"));
    }
    match format {
        ExportFormat::Wav { bits } if ![16, 24, 32].contains(&bits) => {
            Err(format!("Export: {bits} Bit wird nicht unterstützt (16, 24 oder 32 Float)"))
        }
        ExportFormat::Flac { bits } if ![16, 24].contains(&bits) => {
            Err(format!("FLAC-Export: {bits} Bit wird nicht unterstützt (16 oder 24 Bit)"))
        }
        ExportFormat::Mp3 { kbps } if ![128, 192, 256, 320].contains(&kbps) => {
            Err(format!("MP3-Export: {kbps} kbit/s wird nicht unterstützt (128, 192, 256 oder 320)"))
        }
        ExportFormat::Mp3 { .. } if sr > 48_000 => {
            Err(format!("MP3-Export unterstützt höchstens 48 kHz (gewählt: {sr} Hz)"))
        }
        _ => Ok(()),
    }
}

fn sicherer_stem_name(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_') { c } else { '_' }).collect();
    let s = s.trim().to_string();
    if s.is_empty() { "Stem".into() } else { s }
}

/// Erstellt eine isolierte, auf die transitive Abhängigkeits-Hülle beschnittene Projektkopie
/// für genau eine Spur oder einen Bus (nutzt den vollständigen Solo-Graph aus
/// `graph::Stummschaltung`, sodass Return-Busse, Summen-/Ordner-Stapel, Sidechains,
/// Drum-Kit-Zeilen und Multi-Out-Kanäle bitgleich erhalten bleiben und unbeteiligte Spuren/Busse
/// weder Samples laden noch Plugins starten).
fn stem_projekt_bauen(projekt: &Projekt, ziel: &StemZiel, mit_master_fx: bool) -> Result<(Projekt, String), String> {
    let mut p = projekt.clone();
    for s in &mut p.spuren {
        s.kanal.solo = false;
        if let Some(kit) = &mut s.drumkit {
            for kl in &mut kit.klaenge {
                kl.kanal.solo = false;
            }
        }
        for na in &mut s.neben_ausgaenge {
            na.kanal.solo = false;
        }
    }
    for b in &mut p.busse {
        b.kanal.solo = false;
    }
    p.master.stumm = false;
    if !mit_master_fx {
        p.master.geraete.clear();
        p.master.lautstaerke_db = 0.0;
        p.master.pan = 0.0;
    }
    let name = match ziel {
        StemZiel::Spur(id) => {
            let s = p.spuren.iter_mut().find(|s| s.id == *id).ok_or_else(|| format!("Stem-Spur „{id}“ nicht gefunden"))?;
            s.kanal.solo = true;
            s.kanal.stumm = false;
            s.name.clone()
        }
        StemZiel::Bus(id) => {
            let b = p.busse.iter_mut().find(|b| b.id == *id).ok_or_else(|| format!("Stem-Bus „{id}“ nicht gefunden"))?;
            b.kanal.solo = true;
            b.kanal.stumm = false;
            format!("Bus {}", b.name)
        }
    };
    stem_projekt_beschneiden(&mut p, ziel);
    Ok((p, name))
}

/// Entfernt alle Spuren, Busse, Neben-Ausgänge und unbenutzten Geräte, die nach `Stummschaltung`
/// weder über Hauptausgang/Send noch über Sidechain, Summen-/Ordner-Stapel, Drum-Kit oder
/// Multi-Out Einfluss auf den Master-Ausgang des Stems haben.
fn stem_projekt_beschneiden(p: &mut Projekt, ziel: &StemZiel) {
    use crate::graph::{MASTER_ID, Stummschaltung, drumkit_live, send_schluessel};
    use osynth_modell::Ausgang;

    let auto = crate::automation::AutoSteuerung::default();
    let st = Stummschaltung::neu_mit(p, &|id, k| auto.stumm_fest(id, k));

    let mut zufluss: HashMap<String, Vec<String>> = HashMap::new();
    let mut kante = |ziel_id: &str, quelle_id: &str| {
        zufluss.entry(ziel_id.to_string()).or_default().push(quelle_id.to_string());
    };
    fn ausgang_ziel(a: &Ausgang) -> &str {
        match a {
            Ausgang::Bus(b) => b.as_str(),
            Ausgang::Master => MASTER_ID,
        }
    }

    for s in &p.spuren {
        if !s.ist_ordner_stapel() {
            if !st.haupt.get(&s.id).copied().unwrap_or(s.kanal.stumm) {
                let z = p.summen_eltern(s).map(|e| e.id.as_str()).unwrap_or_else(|| ausgang_ziel(&s.kanal.ausgang));
                kante(z, &s.id);
            }
            for snd in &s.kanal.sends {
                if !st.sends.get(&send_schluessel(&s.id, &snd.id)).copied().unwrap_or(true) {
                    kante(&snd.ziel, &s.id);
                }
            }
            for g in s.kanal.geraete.iter().filter(|g| !s.geraet_eingefroren(g) && !g.umgangen) {
                for q in &g.sidechain {
                    kante(&s.id, &q.kanal);
                }
            }
        }
        if let Some(kit) = drumkit_live(s) {
            for kl in crate::drumkit::aktive_klaenge(kit) {
                if !st.haupt.get(&kl.id).copied().unwrap_or(kl.kanal.stumm) {
                    kante(&s.id, &kl.id);
                }
                for snd in &kl.kanal.sends {
                    if !st.sends.get(&send_schluessel(&kl.id, &snd.id)).copied().unwrap_or(true) {
                        kante(&snd.ziel, &kl.id);
                    }
                }
                for g in kl.kanal.geraete.iter().filter(|g| !g.umgangen) {
                    for q in &g.sidechain {
                        kante(&kl.id, &q.kanal);
                    }
                }
                // Drum-Kit-Zeile wird vom MIDI/RtKit der Eltern-Spur erzeugt
                kante(&kl.id, &s.id);
            }
        }
        if !s.ist_eingefroren() {
            for na in &s.neben_ausgaenge {
                if !st.haupt.get(&na.id).copied().unwrap_or(na.kanal.stumm) {
                    kante(ausgang_ziel(&na.kanal.ausgang), &na.id);
                }
                for snd in &na.kanal.sends {
                    if !st.sends.get(&send_schluessel(&na.id, &snd.id)).copied().unwrap_or(true) {
                        kante(&snd.ziel, &na.id);
                    }
                }
                for g in na.kanal.geraete.iter().filter(|g| !g.umgangen) {
                    for q in &g.sidechain {
                        kante(&na.id, &q.kanal);
                    }
                }
                // Multi-Out-Kanal wird vom Instrument der Eltern-Spur gespeist
                kante(&na.id, &s.id);
            }
        }
    }

    for b in &p.busse {
        if !st.haupt.get(&b.id).copied().unwrap_or(b.kanal.stumm) {
            kante(ausgang_ziel(&b.kanal.ausgang), &b.id);
        }
        for snd in &b.kanal.sends {
            if !st.sends.get(&send_schluessel(&b.id, &snd.id)).copied().unwrap_or(true) {
                kante(&snd.ziel, &b.id);
            }
        }
        for g in b.kanal.geraete.iter().filter(|g| !g.umgangen) {
            for q in &g.sidechain {
                kante(&b.id, &q.kanal);
            }
        }
    }

    for g in p.master.geraete.iter().filter(|g| !g.umgangen) {
        for q in &g.sidechain {
            kante(MASTER_ID, &q.kanal);
        }
    }

    // Rückwärts-Hülle ab Master
    let mut aktiv: HashSet<String> = HashSet::new();
    let mut offen: Vec<String> = vec![MASTER_ID.to_string()];
    aktiv.insert(MASTER_ID.to_string());
    while let Some(id) = offen.pop() {
        if let Some(quellen) = zufluss.get(&id) {
            for q in quellen {
                if aktiv.insert(q.clone()) {
                    offen.push(q.clone());
                }
            }
        }
    }

    if aktiv.len() <= 1 {
        p.spuren.clear();
        p.busse.clear();
        return;
    }

    let mut behalten_busse: HashSet<String> = p.busse.iter().filter(|b| aktiv.contains(&b.id)).map(|b| b.id.clone()).collect();
    let mut behalten_spuren: HashSet<String> = p.spuren.iter().filter(|s| aktiv.contains(&s.id)).map(|s| s.id.clone()).collect();

    // Solo-Anker (Ziel-Spur/-Bus) behalten, damit `solo` nie leer wird und stumme Sidechain-
    // Quellen oder Send-Geber nicht versehentlich entstummt werden.
    match ziel {
        StemZiel::Spur(id) => {
            behalten_spuren.insert(id.clone());
        }
        StemZiel::Bus(id) => {
            behalten_busse.insert(id.clone());
        }
    }

    // Übergeordnete Ordner-/Summen-Stapel aller behaltenen Spuren mitnehmen (erhält Eltern-Stumm
    // und Ordner-Solo-Semantik).
    let eltern_karte: HashMap<String, String> = p
        .spuren
        .iter()
        .filter_map(|s| p.ordner_eltern(s).map(|e| (s.id.clone(), e.id.clone())))
        .collect();
    let mut eltern_offen: Vec<String> = behalten_spuren.iter().cloned().collect();
    while let Some(id) = eltern_offen.pop() {
        if let Some(eid) = eltern_karte.get(&id)
            && behalten_spuren.insert(eid.clone())
        {
            eltern_offen.push(eid.clone());
        }
    }

    // Falls ein aktiver, nicht-stummer Kanal über seinen Ausgang in einen noch fehlenden Bus
    // läuft (Solo-Kette bei NachFader-Sidechain), dessen Bus-Kette als Hülle mitnehmen.
    let bus_ausgang: HashMap<String, String> = p
        .busse
        .iter()
        .filter_map(|b| match &b.kanal.ausgang {
            Ausgang::Bus(z) => Some((b.id.clone(), z.clone())),
            Ausgang::Master => None,
        })
        .collect();
    let mut pfad_offen: Vec<String> = Vec::new();
    for s in &p.spuren {
        if behalten_spuren.contains(&s.id)
            && !st.haupt.get(&s.id).copied().unwrap_or(true)
            && p.summen_eltern(s).is_none()
            && let Ausgang::Bus(b) = &s.kanal.ausgang
            && behalten_busse.insert(b.clone())
        {
            pfad_offen.push(b.clone());
        }
    }
    for b in &p.busse {
        if behalten_busse.contains(&b.id)
            && !st.haupt.get(&b.id).copied().unwrap_or(true)
            && let Ausgang::Bus(z) = &b.kanal.ausgang
            && behalten_busse.insert(z.clone())
        {
            pfad_offen.push(z.clone());
        }
    }
    while let Some(b) = pfad_offen.pop() {
        if let Some(z) = bus_ausgang.get(&b)
            && behalten_busse.insert(z.clone())
        {
            pfad_offen.push(z.clone());
        }
    }

    p.spuren.retain(|s| behalten_spuren.contains(&s.id));
    p.busse.retain(|b| behalten_busse.contains(&b.id));

    for s in &mut p.spuren {
        if !aktiv.contains(&s.id) {
            s.clips.clear();
            s.kanal.geraete.clear();
            s.kanal.sends.clear();
            s.drumkit = None;
            s.neben_ausgaenge.clear();
            s.eingefroren = None;
        } else {
            s.kanal.sends.retain(|x| behalten_busse.contains(&x.ziel));
            s.neben_ausgaenge.retain(|na| aktiv.contains(&na.id));
            for na in &mut s.neben_ausgaenge {
                na.kanal.sends.retain(|x| behalten_busse.contains(&x.ziel));
            }
            if let Some(kit) = &mut s.drumkit {
                for kl in &mut kit.klaenge {
                    if !aktiv.contains(&kl.id) {
                        kl.kanal.geraete.clear();
                        kl.kanal.sends.clear();
                    } else {
                        kl.kanal.sends.retain(|x| behalten_busse.contains(&x.ziel));
                    }
                }
            }
        }
    }
    for b in &mut p.busse {
        if !aktiv.contains(&b.id) {
            b.kanal.geraete.clear();
            b.kanal.sends.clear();
        } else {
            b.kanal.sends.retain(|x| behalten_busse.contains(&x.ziel));
        }
    }
}

fn rendern(
    projekt: &Projekt,
    samples: &dyn SampleQuelle,
    bereich: Option<(f64, f64)>,
    sr: u32,
    ausklang_s: f64,
    fortschritt: &mut dyn FnMut(f32),
) -> Result<(Vec<f32>, Vec<f32>), String> {
    rendern_mit_cache(projekt, samples, bereich, sr, ausklang_s, None, fortschritt)
}

fn rendern_mit_cache(
    projekt: &Projekt,
    samples: &dyn SampleQuelle,
    bereich: Option<(f64, f64)>,
    sr: u32,
    ausklang_s: f64,
    sample_cache: Option<&GeteilterSampleCache>,
    fortschritt: &mut dyn FnMut(f32),
) -> Result<(Vec<f32>, Vec<f32>), String> {
    let mut p = projekt.clone();
    p.loop_bereich.an = false;
    p.metronom.an = false;
    for s in &mut p.spuren {
        s.aufnahme = false;
    }
    let tempo = crate::gemeinsam::TransportWerte::aus(&p).tempo;
    let (a, e) = match bereich {
        Some((a, e)) => (a.max(0.0), e),
        None => (0.0, p.ende()),
    };
    if !(e > a) {
        return Err("Nichts zu exportieren: der Bereich ist leer".into());
    }
    let opt = SteuerOptionen {
        kern: KernOptionen {
            frist: Frist::Fest(EXPORT_FRIST_NS),
            eingaenge: 0,
            ausgang_db: 0.0,
            einblenden: false,
            klick: false,
            kopfhoerer: false,
            deckel_db: 0.0,
            schutz_grenze_db: crate::SCHUTZ_GRENZE_STANDARD_DB,
            auto_mithoeren: true,
        },
        aufnahme_ordner: None,
        lautheit: false,
        aufnahme_korrektur: 0,
    };
    let mit_pool = p.spuren.len() + p.busse.len() >= 8;
    let (mut st, mut kern) = paar_mit(sr, opt, sample_cache.cloned(), mit_pool);
    st.projekt(&p, samples);
    st.warten(Duration::from_secs(300))?;
    let fehler = st.ladefehler();
    if !fehler.is_empty() {
        return Err(format!("Export abgebrochen: {}", fehler.join("; ")));
    }
    st.befehl(Befehl::Springen(a));
    st.befehl(Befehl::Abspielen);
    st.pflegen();
    let wache: Vec<Wache> = p
        .kanaele()
        .flat_map(|(_, k)| k.geraete.iter())
        .filter(|g| !g.umgangen)
        .filter_map(|g| st.platz(&g.id).map(|pl| Wache::neu(&g.name, pl)))
        .collect();

    let karte = p.zeitkarte();
    let dauer_s = if karte.tempo_fest() { (e - a) * 60.0 / tempo } else { karte.dauer(a, e) };
    let v = p.varispeed.faktor();
    let dauer_s = if v == 1.0 { dauer_s } else { dauer_s / v };
    if !dauer_s.is_finite() || dauer_s < 0.0 || !ausklang_s.is_finite() {
        return Err("Ungültige Export-Länge".into());
    }
    const MAX_EXPORT_SAMPLES: usize = 120_000_000; // ~41 min bei 48 kHz (~960 MB Stereo f32)
    let haupt_n = (dauer_s * sr as f64).round();
    let ausklang_n = (ausklang_s.max(0.0) * sr as f64).round();
    if !(haupt_n >= 0.0 && haupt_n <= MAX_EXPORT_SAMPLES as f64)
        || !(ausklang_n >= 0.0 && ausklang_n <= MAX_EXPORT_SAMPLES as f64)
    {
        return Err("Export überschreitet die zulässige Höchstlänge".into());
    }
    let gesamt = (haupt_n as usize)
        .checked_add(ausklang_n as usize)
        .filter(|&n| n <= MAX_EXPORT_SAMPLES)
        .ok_or_else(|| "Export überschreitet die zulässige Höchstlänge".to_string())?;

    let mut out_l = Vec::new();
    let mut out_r = Vec::new();
    out_l.try_reserve_exact(gesamt).map_err(|_| "Zu wenig Arbeitsspeicher für den Export".to_string())?;
    out_r.try_reserve_exact(gesamt).map_err(|_| "Zu wenig Arbeitsspeicher für den Export".to_string())?;
    let mut l = vec![0f32; BLOCK];
    let mut r = vec![0f32; BLOCK];
    let mut fertig = 0usize;
    let mut bloecke = 0usize;
    let mut vorlauf: Option<usize> = None;

    while fertig < gesamt {
        let m = (gesamt - fertig + vorlauf.unwrap_or(0)).min(BLOCK);
        kern.prozess(m, &[], &[], &mut l[..m], &mut r[..m]);
        let band = if p.varispeed.wirksam() && p.varispeed.modus == osynth_modell::VarispeedModus::Band { v } else { 1.0 };
        let rest = vorlauf.get_or_insert_with(|| {
            let latenz = kern.anzeige.latenz.load(Ordering::Relaxed) as f64;
            if band == 1.0 { latenz as usize } else { (latenz / band).round() as usize }
        });
        let ab = (*rest).min(m);
        *rest -= ab;
        let bis = m.min(ab + gesamt - fertig);
        if let Some(name) = wache.iter().find(|x| x.gestoert()).map(|x| x.name.clone()) {
            return Err(format!(
                "Export abgebrochen: „{name}“ ist während des Exports ausgefallen, die Datei hätte Lücken. Bitte erneut exportieren."
            ));
        }
        if kern.anzeige.schutz.load(Ordering::Acquire) {
            st.pflegen();
            let grund = match st.schutz() {
                Schutz::Ausgeloest { grund } => grund.clone(),
                Schutz::Bereit => "Ausgangsschutz ausgelöst".into(),
            };
            return Err(format!("Ausgangsschutz: {grund}. Export abgebrochen, keine Datei geschrieben."));
        }
        out_l.extend_from_slice(&l[ab..bis]);
        out_r.extend_from_slice(&r[ab..bis]);
        fertig += bis - ab;
        bloecke += 1;
        if bloecke.is_multiple_of(32) {
            st.pflegen();
            fortschritt((fertig as f32 / gesamt as f32) * 0.95);
        }
    }
    Ok((out_l, out_r))
}

/// Beobachtet einen Plugin-Platz während des Exports: tot, neu eingehängt (Neustart) oder ein
/// Block ohne Ergebnis heißt, das Plugin fehlt in der Datei.
struct Wache {
    name: String,
    platz: std::sync::Arc<osynth_plugin_host::PluginPlatz>,
    einhaengungen: u32,
    ohne: u64,
}

impl Wache {
    fn neu(name: &str, platz: std::sync::Arc<osynth_plugin_host::PluginPlatz>) -> Wache {
        Wache {
            name: name.to_string(),
            einhaengungen: platz.einhaengungen.load(Ordering::Relaxed),
            ohne: platz.bloecke_ohne.load(Ordering::Relaxed),
            platz,
        }
    }

    fn gestoert(&self) -> bool {
        !self.platz.lebt()
            || self.platz.einhaengungen.load(Ordering::Relaxed) != self.einhaengungen
            || self.platz.bloecke_ohne.load(Ordering::Relaxed) != self.ohne
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use osynth_modell::{Abgriff, Ausgang, EigenArt, OrdnerArt, Send as ModellSend, SidechainQuelle, SpurArt, neue_id};

    #[test]
    fn stem_beschneiden_entfernt_unbeteiligte_und_behaelt_abhaengigkeiten() {
        let mut p = Projekt::neu("PruneTest", 120.0);
        let ret_a = {
            let b = p.bus_hinzufuegen("RetA");
            b.ist_return = true;
            b.id.clone()
        };
        let ret_b = {
            let b = p.bus_hinzufuegen("RetB");
            b.ist_return = true;
            b.id.clone()
        };
        let mut spur_ids = Vec::new();
        for i in 0..32usize {
            let s = p.spur_hinzufuegen(&format!("T{i}"), SpurArt::Audio);
            s.kanal.sends.push(ModellSend {
                id: neue_id("send"),
                ziel: if i % 2 == 0 { ret_a.clone() } else { ret_b.clone() },
                pegel_db: -12.0,
                vor_fader: false,
                aus: false,
            });
            spur_ids.push(s.id.clone());
        }
        // T0 bekommt Sidechain von T31 (ungerade, sonst nicht beteiligt)
        let comp = p.spur_mut(&spur_ids[0]).unwrap().kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor);
        comp.sidechain.push(SidechainQuelle { kanal: spur_ids[31].clone(), abgriff: Abgriff::VorFader });
        // Master bekommt ein Gerät mit Sidechain von T15
        let m_fx = p.master.eigenes_geraet_hinzufuegen(EigenArt::Kompressor);
        m_fx.sidechain.push(SidechainQuelle { kanal: spur_ids[15].clone(), abgriff: Abgriff::VorFader });

        // 1) Spur T2 (ohne Sidechain, sendet nur an RetA), mit_master_fx = false:
        //    nur T2 + RetA bleiben; Master-Geräte werden entfernt!
        let (pruned, _) = stem_projekt_bauen(&p, &StemZiel::Spur(spur_ids[2].clone()), false).unwrap();
        assert_eq!(pruned.spuren.len(), 1, "nur T2 behalten: {:?}", pruned.spuren.iter().map(|s| &s.name).collect::<Vec<_>>());
        assert_eq!(pruned.spuren[0].id, spur_ids[2]);
        assert_eq!(pruned.busse.len(), 1);
        assert_eq!(pruned.busse[0].id, ret_a);
        assert!(pruned.master.geraete.is_empty());

        // 2) Spur T0 (Sidechain von T31, sendet an RetA), mit_master_fx = false:
        //    T0 + T31 + RetA bleiben; alle anderen 30 Spuren & RetB entfallen!
        let (pruned0, _) = stem_projekt_bauen(&p, &StemZiel::Spur(spur_ids[0].clone()), false).unwrap();
        let ids0: HashSet<&str> = pruned0.spuren.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids0.len(), 2);
        assert!(ids0.contains(spur_ids[0].as_str()) && ids0.contains(spur_ids[31].as_str()));
        assert_eq!(pruned0.busse.len(), 1);
        assert_eq!(pruned0.busse[0].id, ret_a);

        // 3) Spur T2 mit mit_master_fx = true: Master-Sidechain-Quelle T15 bleibt zusätzlich erhalten!
        let (pruned_m, _) = stem_projekt_bauen(&p, &StemZiel::Spur(spur_ids[2].clone()), true).unwrap();
        let idsm: HashSet<&str> = pruned_m.spuren.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(idsm.len(), 2);
        assert!(idsm.contains(spur_ids[2].as_str()) && idsm.contains(spur_ids[15].as_str()));
        assert_eq!(pruned_m.master.geraete.len(), 1);

        // 4) Return-Bus RetB: genau die 16 ungeraden Spuren + RetB bleiben (RetA entfällt)
        let (pruned_ret, _) = stem_projekt_bauen(&p, &StemZiel::Bus(ret_b.clone()), false).unwrap();
        assert_eq!(pruned_ret.spuren.len(), 16);
        assert_eq!(pruned_ret.busse.len(), 1);
        assert_eq!(pruned_ret.busse[0].id, ret_b);

        // 5) Ordner-Stapel mit 2 Kindern: Solo auf dem Ordner behält Ordner + beide Kinder
        let mut p_ord = Projekt::neu("Ordner", 120.0);
        let a = p_ord.spur_hinzufuegen("A", SpurArt::Audio).id.clone();
        let b = p_ord.spur_hinzufuegen("B", SpurArt::Audio).id.clone();
        let c = p_ord.spur_hinzufuegen("C", SpurArt::Audio).id.clone();
        let ord = p_ord.ordner_anlegen(&[a.clone(), b.clone()], OrdnerArt::OrdnerStapel).unwrap();
        let (p_o, _) = stem_projekt_bauen(&p_ord, &StemZiel::Spur(ord.clone()), false).unwrap();
        let o_ids: HashSet<&str> = p_o.spuren.iter().map(|s| s.id.as_str()).collect();
        assert!(o_ids.contains(ord.as_str()) && o_ids.contains(a.as_str()) && o_ids.contains(b.as_str()));
        assert!(!o_ids.contains(c.as_str()), "unbeteiligte Spur C muss entfernt werden");

        // 6) Solo-Anker bei stummem Ziel-Bus + Master-Sidechain: T_bleed darf nicht entstummt werden!
        let mut p_anc = Projekt::neu("Anker", 120.0);
        let dead_bus = {
            let b = p_anc.bus_hinzufuegen("StummBus");
            b.kanal.stumm = true;
            b.id.clone()
        };
        let t_target = {
            let s = p_anc.spur_hinzufuegen("Target", SpurArt::Audio);
            s.kanal.ausgang = Ausgang::Bus(dead_bus.clone());
            s.id.clone()
        };
        let t_bleed = p_anc.spur_hinzufuegen("Bleed", SpurArt::Audio).id.clone();
        let mf = p_anc.master.eigenes_geraet_hinzufuegen(EigenArt::Kompressor);
        mf.sidechain.push(SidechainQuelle { kanal: t_bleed.clone(), abgriff: Abgriff::VorFader });
        let (p_a, _) = stem_projekt_bauen(&p_anc, &StemZiel::Spur(t_target.clone()), true).unwrap();
        let st_a = crate::graph::Stummschaltung::neu(&p_a);
        assert!(st_a.haupt[&t_bleed], "Sidechain-Spur muss durch Solo-Anker stumm bleiben");
    }
}
