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

const MAX_AUDIO_SAMPLE_RATE: u32 = 768_000;
const MAX_AUDIO_FRAMES: usize = 120_000_000;
const MAX_INITIAL_CAPACITY: usize = 65_536;

/// WAV lesen. Verlangt Stereo, 32 Bit Gleitkomma und die erwartete Abtastrate.
pub(crate) fn lesen(pfad: &Path, abtastrate: u32) -> Result<Stereo, String> {
    let mut r = hound::WavReader::open(pfad).map_err(|e| fehler(pfad, e))?;
    let spec = r.spec();
    if spec.sample_rate == 0 || spec.sample_rate > MAX_AUDIO_SAMPLE_RATE {
        return Err(fehler(pfad, format!("Abtastrate {} Hz außerhalb des gültigen Bereichs", spec.sample_rate)));
    }
    if spec.bits_per_sample == 0 || spec.bits_per_sample > 32 {
        return Err(fehler(pfad, format!("ungültige Bittiefe {} Bit", spec.bits_per_sample)));
    }
    if spec.channels != 2 || spec.bits_per_sample != 32 || spec.sample_format != hound::SampleFormat::Float {
        return Err(fehler(
            pfad,
            format!("erwartet Stereo mit 32 Bit Gleitkomma, gefunden {} Kanäle, {} Bit, {:?}", spec.channels, spec.bits_per_sample, spec.sample_format),
        ));
    }
    if spec.sample_rate != abtastrate {
        return Err(fehler(pfad, format!("Abtastrate {} Hz, erwartet {} Hz", spec.sample_rate, abtastrate)));
    }
    let bytes_per_frame = (spec.channels as usize).saturating_mul((spec.bits_per_sample as usize) / 8).max(1);
    let datei_len = std::fs::metadata(pfad).map(|m| m.len() as usize).unwrap_or(0);
    let n = (datei_len / bytes_per_frame).min(r.duration() as usize).min(MAX_INITIAL_CAPACITY);
    let mut aus = Stereo { l: Vec::with_capacity(n), r: Vec::with_capacity(n) };
    let mut links = true;
    for s in r.samples::<f32>() {
        let s = s.map_err(|e| fehler(pfad, e))?;
        if links {
            if aus.l.len() >= MAX_AUDIO_FRAMES {
                return Err(fehler(pfad, format!("Datei überschreitet das Limit von {MAX_AUDIO_FRAMES} Frames")));
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn wav_44(fmt_tag: u16, channels: u16, sample_rate: u32, bits_per_sample: u16, data_len: u32) -> Vec<u8> {
        let block_align = channels.saturating_mul(bits_per_sample / 8).max(1);
        let byte_rate = sample_rate.saturating_mul(block_align as u32);
        let mut d = Vec::with_capacity(44);
        d.extend_from_slice(b"RIFF");
        d.extend_from_slice(&36u32.saturating_add(data_len).to_le_bytes());
        d.extend_from_slice(b"WAVEfmt ");
        d.extend_from_slice(&16u32.to_le_bytes());
        d.extend_from_slice(&fmt_tag.to_le_bytes());
        d.extend_from_slice(&channels.to_le_bytes());
        d.extend_from_slice(&sample_rate.to_le_bytes());
        d.extend_from_slice(&byte_rate.to_le_bytes());
        d.extend_from_slice(&block_align.to_le_bytes());
        d.extend_from_slice(&bits_per_sample.to_le_bytes());
        d.extend_from_slice(b"data");
        d.extend_from_slice(&data_len.to_le_bytes());
        assert_eq!(d.len(), 44);
        d
    }

    #[test]
    fn wav_44_bytes_data_len_0xffff_fff8_kein_oom() {
        let p = std::env::temp_dir().join(format!("osynth-mp-oom-{}.wav", std::process::id()));
        std::fs::write(&p, wav_44(3, 2, 48_000, 32, 0xFFFF_FFF8)).unwrap();
        let start = std::time::Instant::now();
        let erg = lesen(&p, 48_000);
        let _ = std::fs::remove_file(&p);
        assert!(erg.is_err(), "abgeschnittene 44-Byte-WAV mit data_len=0xFFFF_FFF8 darf nicht OOMen oder Ok liefern");
        assert!(start.elapsed().as_millis() < 200, "darf nicht lange blockieren");
    }

    #[test]
    fn wav_rate_ueber_limit_abgelehnt() {
        let p = std::env::temp_dir().join(format!("osynth-mp-rate-{}.wav", std::process::id()));
        std::fs::write(&p, wav_44(3, 2, 1_000_000, 32, 0)).unwrap();
        let erg = lesen(&p, 1_000_000);
        let _ = std::fs::remove_file(&p);
        assert!(erg.is_err(), "Abtastrate > 768 kHz muss abgelehnt werden");
    }
}
