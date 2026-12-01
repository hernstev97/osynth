//! Export: Projekt offline als WAV rendern, mit denselben Bausteinen wie im Echtbetrieb.
use crate::kern::{Frist, KernOptionen};
use crate::steuerung::{SteuerOptionen, paar};
use crate::{Befehl, Export, SampleQuelle, Schutz};
use osynth_modell::Projekt;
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
    if ![16, 24, 32].contains(&export.bits) {
        return Err(format!("Export: {} Bit wird nicht unterstützt (16, 24 oder 32 float)", export.bits));
    }
    let sr = export.abtastrate;
    if !(8000..=384_000).contains(&sr) {
        return Err(format!("Export: Abtastrate {sr} Hz ist ungültig"));
    }
    let mut p = projekt.clone();
    p.loop_bereich.an = false;
    p.metronom.an = false;
    for s in &mut p.spuren {
        s.aufnahme = false;
    }
    let tempo = crate::gemeinsam::TransportWerte::aus(&p).tempo;
    let (a, e) = match export.bereich {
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
    // Plugins, die mitspielen: stürzt eines ab, fehlt es (oder kommt zu spät), wäre die Datei
    // lückenhaft. Dann lieber abbrechen als eine scheinbar fertige Datei liefern.
    let wache: Vec<Wache> = p
        .kanaele()
        .flat_map(|(_, k)| k.geraete.iter())
        .filter(|g| !g.umgangen)
        .filter_map(|g| st.platz(&g.id).map(|pl| Wache::neu(&g.name, pl)))
        .collect();

    // Länge über die Tempo-Karte (OSY-23); bei festem Tempo dieselbe Rechnung wie bisher
    let karte = p.zeitkarte();
    let dauer_s = if karte.tempo_fest() { (e - a) * 60.0 / tempo } else { karte.dauer(a, e) };
    // Varispeed (OSY-22) gilt im Export wie bei der Wiedergabe (Logic: Bounce): schneller = kürzer
    let v = p.varispeed.faktor();
    let dauer_s = if v == 1.0 { dauer_s } else { dauer_s / v };
    let gesamt = (dauer_s * sr as f64).round() as usize + (export.ausklang_s.max(0.0) * sr as f64).round() as usize;
    let mut teil = export.ziel.clone().into_os_string();
    teil.push(".teil");
    let teil = PathBuf::from(teil);
    if let Some(d) = export.ziel.parent()
        && !d.as_os_str().is_empty() {
            std::fs::create_dir_all(d).map_err(|e| format!("Export: {}: {e}", d.display()))?;
        }
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: sr,
        bits_per_sample: export.bits,
        sample_format: if export.bits == 32 { hound::SampleFormat::Float } else { hound::SampleFormat::Int },
    };
    let mut w = hound::WavWriter::create(&teil, spec).map_err(|e| format!("Export: {}: {e}", teil.display()))?;
    let mut l = vec![0f32; BLOCK];
    let mut r = vec![0f32; BLOCK];
    let mut fertig = 0usize;
    let mut zufall: u32 = 0x1234_5678;
    let mut rauschen = || {
        zufall = zufall.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (zufall >> 8) as f32 / (1u32 << 24) as f32
    };
    let abbruch = |w: hound::WavWriter<_>, grund: String| {
        drop(w);
        let _ = std::fs::remove_file(&teil);
        Err(grund)
    };
    let mut bloecke = 0usize;
    // Latenzausgleich: die ersten `latenz` Samples sind Vorlauf der Plugins und fallen weg
    let mut vorlauf: Option<usize> = None;
    while fertig < gesamt {
        let m = (gesamt - fertig + vorlauf.unwrap_or(0)).min(BLOCK);
        kern.prozess(m, &[], &[], &mut l[..m], &mut r[..m]);
        // (als Bandmaschine zählt die Latenz der Plugins in internen Samples: am Ausgang ÷ Faktor)
        let band = if p.varispeed.wirksam() && p.varispeed.modus == osynth_modell::VarispeedModus::Band { v } else { 1.0 };
        let rest = vorlauf.get_or_insert_with(|| {
            let latenz = kern.anzeige.latenz.load(Ordering::Relaxed) as f64;
            if band == 1.0 { latenz as usize } else { (latenz / band).round() as usize }
        });
        let ab = (*rest).min(m);
        *rest -= ab;
        let bis = m.min(ab + gesamt - fertig);
        if let Some(name) = wache.iter().find(|x| x.gestoert()).map(|x| x.name.clone()) {
            return abbruch(
                w,
                format!("Export abgebrochen: „{name}“ ist während des Exports ausgefallen, die Datei hätte Lücken. Bitte erneut exportieren."),
            );
        }
        if kern.anzeige.schutz.load(Ordering::Acquire) {
            st.pflegen();
            let grund = match st.schutz() {
                Schutz::Ausgeloest { grund } => grund.clone(),
                Schutz::Bereit => "Ausgangsschutz ausgelöst".into(),
            };
            return abbruch(w, format!("Ausgangsschutz: {grund}. Export abgebrochen, keine Datei geschrieben."));
        }
        let ergebnis: Result<(), hound::Error> = (|| {
            for i in ab..bis {
                for x in [l[i], r[i]] {
                    match export.bits {
                        32 => w.write_sample(x)?,
                        24 => w.write_sample((x.clamp(-1.0, 1.0) * 8_388_607.0).round() as i32)?,
                        _ => {
                            // TPDF-Dither, ±1 LSB
                            let d = rauschen() - rauschen();
                            let v = (x * 32_767.0 + d).round().clamp(-32_768.0, 32_767.0);
                            w.write_sample(v as i16)?
                        }
                    }
                }
            }
            Ok(())
        })();
        if let Err(e) = ergebnis {
            return abbruch(w, format!("Export: {e}"));
        }
        fertig += bis - ab;
        bloecke += 1;
        if bloecke.is_multiple_of(32) {
            st.pflegen();
            fortschritt(fertig as f32 / gesamt as f32);
        }
    }
    w.finalize().map_err(|e| format!("Export: {e}"))?;
    std::fs::rename(&teil, &export.ziel).map_err(|e| format!("Export: {}: {e}", export.ziel.display()))?;
    fortschritt(1.0);
    Ok(export.ziel.clone())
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
