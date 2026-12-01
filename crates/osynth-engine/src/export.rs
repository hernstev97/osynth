//! Export: Projekt offline als WAV, FLAC oder MP3 rendern — als Master oder als Stems je
//! Spur/Bus, optional normalisiert (OSY-35). Nutzt immer denselben `Kern::prozess` wie der Echtbetrieb.
use crate::export_kodierer as kod;
use crate::kern::{Frist, KernOptionen};
use crate::steuerung::{SteuerOptionen, paar};
use crate::{Befehl, Export, ExportErgebnis, ExportFormat, ExportOptionen, ExportQuelle, Normalisieren, SampleQuelle, Schutz, StemZiel};
use osynth_modell::Projekt;
use std::collections::HashSet;
use std::path::PathBuf;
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
                let (mut l, mut r) = rendern(&stem_projekt, samples, opt.bereich, opt.abtastrate, opt.ausklang_s, &mut teil_f)?;
                let spitze_db = kod::normalisieren_anwenden(&mut l, &mut r, opt.normalisieren);
                kod::datei_schreiben(&pfad, opt.abtastrate, opt.format, &l, &r)?;
                dateien.push((pfad, spitze_db));
            }
            fortschritt(1.0);
            Ok(ExportErgebnis { dateien })
        }
    }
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

/// Erstellt eine isolierte Projektkopie für genau eine Spur oder einen Bus (nutzt den
/// vollständigen Solo-Graph aus `graph::Stummschaltung`, sodass Return-Busse rein wet
/// und Bus-Stems mit allen einspeisenden Spuren gerendert werden).
fn stem_projekt_bauen(projekt: &Projekt, ziel: &StemZiel, mit_master_fx: bool) -> Result<(Projekt, String), String> {
    let mut p = projekt.clone();
    for s in &mut p.spuren {
        s.kanal.solo = false;
        if let Some(kit) = &mut s.drumkit {
            for kl in &mut kit.klaenge {
                kl.kanal.solo = false;
            }
        }
    }
    for b in &mut p.busse {
        b.kanal.solo = false;
    }
    p.master.stumm = false;
    if !mit_master_fx {
        for g in &mut p.master.geraete {
            g.umgangen = true;
        }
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
    Ok((p, name))
}

fn rendern(
    projekt: &Projekt,
    samples: &dyn SampleQuelle,
    bereich: Option<(f64, f64)>,
    sr: u32,
    ausklang_s: f64,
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
    let (mut st, mut kern) = paar(sr, opt);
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
    let gesamt = (dauer_s * sr as f64).round() as usize + (ausklang_s.max(0.0) * sr as f64).round() as usize;

    let mut out_l = Vec::with_capacity(gesamt);
    let mut out_r = Vec::with_capacity(gesamt);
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
