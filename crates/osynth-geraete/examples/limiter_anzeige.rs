//! Lässt den Limiter über eine WAV-Datei laufen und gibt aus, was seine Anzeige danach meldet:
//! Lautheit (momentan, Kurzzeit, integriert, Bereich, Höchstwerte), wahre Spitze, Sample-Spitze,
//! größte Minderung. Zum Gegenprüfen der Anzeige mit dem Messplatz, der dieselbe Datei
//! (`stimulus.wav` einer Messung mit `--rohdaten`) und die Antwort des Limiters unabhängig misst
//! (`tools/messplatz/l_limiter_bericht2.py`).
//!
//! ```text
//! cargo run --release -p osynth-geraete --example limiter_anzeige -- stimulus.wav 0=10 1=-1 2=0
//! ```
//! Hinter der Datei stehen Parameter als `ID=Wert` (natürliche Werte, siehe
//! `osynth_modell::limiter_param`). Die Datei muss 32 Bit Gleitkomma haben, Mono oder Stereo.
use osynth_geraete::{Geteilt, Instanz};
use osynth_modell::{EigenArt, limiter_param};

fn wav_lesen(pfad: &str) -> Result<(Vec<f32>, Vec<f32>, f64), String> {
    let b = std::fs::read(pfad).map_err(|e| format!("{pfad}: {e}"))?;
    let finden = |marke: &[u8]| b.windows(4).position(|w| w == marke).ok_or_else(|| format!("{pfad}: kein Abschnitt {}", String::from_utf8_lossy(marke)));
    let fmt = finden(b"fmt ")?;
    let u16_bei = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]) as usize;
    let u32_bei = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as usize;
    let (code, kanaele, rate, bits) = (u16_bei(fmt + 8), u16_bei(fmt + 10), u32_bei(fmt + 12), u16_bei(fmt + 22));
    if !(code == 3 || code == 65534) || bits != 32 || !(1..=2).contains(&kanaele) {
        return Err(format!("{pfad}: erwartet 32 Bit Gleitkomma, Mono oder Stereo (ist Format {code}, {bits} Bit, {kanaele} Kanäle)"));
    }
    let daten = finden(b"data")?;
    let n = u32_bei(daten + 4).min(b.len() - daten - 8);
    let werte: Vec<f32> = b[daten + 8..daten + 8 + n].chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
    let (l, r) = if kanaele == 1 { (werte.clone(), werte) } else { (werte.iter().step_by(2).copied().collect(), werte.iter().skip(1).step_by(2).copied().collect()) };
    Ok((l, r, rate as f64))
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let pfad = args.first().ok_or("Aufruf: limiter_anzeige <datei.wav> [ID=Wert …]")?;
    let (mut l, mut r, rate) = wav_lesen(pfad)?;
    let mut geraet = EigenArt::Limiter.standard();
    for a in &args[1..] {
        let (id, wert) = a.split_once('=').ok_or_else(|| format!("„{a}“: erwartet ID=Wert"))?;
        let id: u32 = id.parse().map_err(|_| format!("„{a}“: ID ist keine Zahl"))?;
        let wert: f64 = wert.parse().map_err(|_| format!("„{a}“: Wert ist keine Zahl"))?;
        if id >= limiter_param::ANZAHL || !geraet.setzen(id, wert) {
            return Err(format!("Parameter {id} gibt es nicht"));
        }
    }
    let g = Geteilt::neu(&geraet);
    let mut inst = Instanz::neu(g.clone(), rate, 512);
    // die Latenz hinten anhängen, damit die Anzeige das ganze Signal gesehen hat
    let latenz = inst.latenz();
    l.extend(std::iter::repeat_n(0.0, latenz));
    r.extend(std::iter::repeat_n(0.0, latenz));
    let az = &g.anzeige.limiter;
    for (a, b) in l.chunks_mut(512).zip(r.chunks_mut(512)) {
        inst.prozess(a, b, None);
    }
    println!(
        "{{\"latenz\":{latenz},\"integriert_lufs\":{},\"momentan_max_lufs\":{},\"kurzzeit_max_lufs\":{},\"lra_lu\":{},\"true_peak_dbtp\":{},\"sample_dbfs\":{},\"minderung_max_db\":{},\"sekunden\":{}}}",
        az.lufs_integriert.lesen(),
        az.lufs_momentan_hoechst.lesen(),
        az.lufs_kurzzeit_hoechst.lesen(),
        az.lautheitsbereich_lu.lesen(),
        az.wahre_spitze_hoechst_db.lesen(),
        az.spitze_hoechst_db.lesen(),
        az.minderung_hoechst_db.lesen(),
        az.mess_sekunden.lesen()
    );
    Ok(())
}
