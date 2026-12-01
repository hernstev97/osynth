//! Rohaufnahmen als WAV: Stereo, 32 Bit Gleitkomma. Jedes Sample geht mit seinem Bitmuster in
//! die Datei und kommt mit demselben Bitmuster zurück (auch −0.0 und denormalisierte Werte).
use crate::aufnahme::Stereo;
use std::path::Path;

fn fehler(pfad: &Path, e: impl std::fmt::Display) -> String {
    format!("{}: {e}", pfad.display())
}

/// Stereo-Signal als WAV schreiben.
pub(crate) fn schreiben(pfad: &Path, signal: &Stereo, abtastrate: u32) -> Result<(), String> {
    if signal.l.len() != signal.r.len() {
        return Err(fehler(pfad, format!("Kanäle verschieden lang ({} und {} Samples)", signal.l.len(), signal.r.len())));
    }
    let spec = hound::WavSpec { channels: 2, sample_rate: abtastrate, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
    let mut w = hound::WavWriter::create(pfad, spec).map_err(|e| fehler(pfad, e))?;
    for (l, r) in signal.l.iter().zip(&signal.r) {
        w.write_sample(*l).map_err(|e| fehler(pfad, e))?;
        w.write_sample(*r).map_err(|e| fehler(pfad, e))?;
    }
    w.finalize().map_err(|e| fehler(pfad, e))
}

/// WAV lesen. Verlangt Stereo, 32 Bit Gleitkomma und die erwartete Abtastrate.
pub(crate) fn lesen(pfad: &Path, abtastrate: u32) -> Result<Stereo, String> {
    let mut r = hound::WavReader::open(pfad).map_err(|e| fehler(pfad, e))?;
    let spec = r.spec();
    if spec.channels != 2 || spec.bits_per_sample != 32 || spec.sample_format != hound::SampleFormat::Float {
        return Err(fehler(
            pfad,
            format!("erwartet Stereo mit 32 Bit Gleitkomma, gefunden {} Kanäle, {} Bit, {:?}", spec.channels, spec.bits_per_sample, spec.sample_format),
        ));
    }
    if spec.sample_rate != abtastrate {
        return Err(fehler(pfad, format!("Abtastrate {} Hz, erwartet {} Hz", spec.sample_rate, abtastrate)));
    }
    let n = r.duration() as usize;
    let mut aus = Stereo { l: Vec::with_capacity(n), r: Vec::with_capacity(n) };
    let mut links = true;
    for s in r.samples::<f32>() {
        let s = s.map_err(|e| fehler(pfad, e))?;
        if links {
            aus.l.push(s);
        } else {
            aus.r.push(s);
        }
        links = !links;
    }
    if aus.l.len() != aus.r.len() {
        return Err(fehler(pfad, "ungerade Zahl von Samples"));
    }
    Ok(aus)
}
