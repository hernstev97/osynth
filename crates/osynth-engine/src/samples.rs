//! Samples: dekodieren, auf die Engine-Rate umrechnen, dehnen/verschieben, zwischenspeichern.
//!
//! Alles hier läuft in Hintergrund-Threads ([`Werkstatt`]). Ergebnis ist ein
//! [`Gerendert`] je (Inhalt, Zeitfaktor, Halbtöne, Modus, Rate, Flex-Marker). Bis es fertig ist, spielt
//! der Clip still; danach tauscht die Steuerung die Clip-Liste der Spur atomar aus.
use crate::clips::Gerendert;
use osynth_modell::{Inhalt, StretchModus};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex};

/// Dekodiertes Sample in Originalrate, nicht verschränkt.
pub(crate) struct Roh {
    pub kanaele: Vec<Vec<f32>>,
    pub rate: u32,
}

/// Datei dekodieren. WAV über `hound` (sicher, alle PCM- und Float-Formate), sonst `symphonia`
/// (FLAC, MP3, OGG/Vorbis, AIFF und WAV als Rückfall). NaN/Inf im Inhalt werden zu 0.
pub(crate) fn dekodieren(pfad: &Path) -> Result<Roh, String> {
    let ist_wav = pfad.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("wav")).unwrap_or(false);
    let mut roh = if ist_wav {
        match wav_lesen(pfad) {
            Ok(r) => r,
            Err(_) => symphonia_lesen(pfad)?,
        }
    } else {
        symphonia_lesen(pfad)?
    };
    // symphonia 0.5.5 liefert bei AIFF zwei Frames zu viel: Länge aus dem COMM-Block nehmen
    if let Some(n) = aiff_frames(pfad) {
        for k in roh.kanaele.iter_mut() {
            k.truncate(n);
        }
    }
    for k in roh.kanaele.iter_mut() {
        for x in k.iter_mut() {
            if !x.is_finite() {
                *x = 0.0;
            }
        }
    }
    if roh.kanaele.is_empty() || roh.rate == 0 {
        return Err(format!("{}: keine Audiodaten", pfad.display()));
    }
    Ok(roh)
}

/// Anzahl der Sample-Frames aus dem COMM-Block einer AIFF/AIFC-Datei.
fn aiff_frames(pfad: &Path) -> Option<usize> {
    use std::io::Read;
    let mut f = std::fs::File::open(pfad).ok()?;
    let mut kopf = [0u8; 12];
    f.read_exact(&mut kopf).ok()?;
    if &kopf[0..4] != b"FORM" || !(&kopf[8..12] == b"AIFF" || &kopf[8..12] == b"AIFC") {
        return None;
    }
    // COMM steht praktisch immer vorn; höchstens 64 KiB durchsuchen
    let mut rest = Vec::new();
    f.take(65536).read_to_end(&mut rest).ok()?;
    let mut i = 0;
    while i + 8 <= rest.len() {
        let id = &rest[i..i + 4];
        let groesse = u32::from_be_bytes(rest[i + 4..i + 8].try_into().ok()?) as usize;
        if id == b"COMM" {
            let d = rest.get(i + 8..i + 14)?;
            return Some(u32::from_be_bytes(d[2..6].try_into().ok()?) as usize);
        }
        i += 8 + groesse + (groesse & 1);
    }
    None
}

fn wav_lesen(pfad: &Path) -> Result<Roh, String> {
    let mut r = hound::WavReader::open(pfad).map_err(|e| e.to_string())?;
    let spec = r.spec();
    let k = spec.channels.max(1) as usize;
    let werte: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => r.samples::<f32>().collect::<Result<_, _>>().map_err(|e| e.to_string())?,
        hound::SampleFormat::Int => {
            let skala = 1.0 / (1u64 << (spec.bits_per_sample.clamp(1, 32) - 1)) as f32;
            r.samples::<i32>().map(|s| s.map(|v| v as f32 * skala)).collect::<Result<_, _>>().map_err(|e| e.to_string())?
        }
    };
    let mut kanaele = vec![Vec::with_capacity(werte.len() / k); k];
    for (i, v) in werte.into_iter().enumerate() {
        kanaele[i % k].push(v);
    }
    Ok(Roh { kanaele, rate: spec.sample_rate })
}

fn symphonia_lesen(pfad: &Path) -> Result<Roh, String> {
    use symphonia::core::audio::SampleBuffer;
    use symphonia::core::codecs::{CODEC_TYPE_NULL, DecoderOptions};
    use symphonia::core::errors::Error;
    use symphonia::core::formats::FormatOptions;
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    use symphonia::core::probe::Hint;

    let datei = std::fs::File::open(pfad).map_err(|e| format!("{}: {e}", pfad.display()))?;
    let mss = MediaSourceStream::new(Box::new(datei), Default::default());
    let mut hint = Hint::new();
    if let Some(e) = pfad.extension().and_then(|e| e.to_str()) {
        hint.with_extension(e);
    }
    let probe = symphonia::default::get_probe()
        .format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default())
        .map_err(|e| format!("{}: Format nicht erkannt ({e})", pfad.display()))?;
    let mut format = probe.format;
    let spur = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| format!("{}: keine Audiospur", pfad.display()))?;
    let spur_id = spur.id;
    let mut rate = spur.codec_params.sample_rate.unwrap_or(0);
    let mut dec = symphonia::default::get_codecs()
        .make(&spur.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("{}: Codec ({e})", pfad.display()))?;
    let mut kanaele: Vec<Vec<f32>> = Vec::new();
    let mut puf: Option<SampleBuffer<f32>> = None;
    loop {
        let paket = match format.next_packet() {
            Ok(p) => p,
            Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(Error::ResetRequired) => break,
            Err(e) => return Err(format!("{}: {e}", pfad.display())),
        };
        if paket.track_id() != spur_id {
            continue;
        }
        match dec.decode(&paket) {
            Ok(b) => {
                let spec = *b.spec();
                rate = spec.rate;
                let k = spec.channels.count().max(1);
                if kanaele.len() != k {
                    kanaele = vec![Vec::new(); k];
                }
                let sb = match &mut puf {
                    Some(sb) if sb.capacity() >= b.capacity() => sb,
                    _ => puf.insert(SampleBuffer::<f32>::new(b.capacity() as u64, spec)),
                };
                sb.copy_interleaved_ref(b);
                for (i, v) in sb.samples().iter().enumerate() {
                    kanaele[i % k].push(*v);
                }
            }
            Err(Error::DecodeError(_)) => continue,
            Err(e) => return Err(format!("{}: {e}", pfad.display())),
        }
    }
    Ok(Roh { kanaele, rate })
}

/// Bandbegrenzte Abtastratenwandlung (Kaiser-gefensterter Sinc, 32 Nullstellen je Seite,
/// tabelliert). Für die Vorbereitung im Hintergrund, nicht für den Audio-Thread.
pub(crate) fn umrechnen(x: &[f32], von: u32, nach: u32) -> Vec<f32> {
    if von == nach || x.is_empty() || von == 0 || nach == 0 {
        return x.to_vec();
    }
    const Z: usize = 32;
    const O: usize = 512;
    let beta = 9.0;
    let i0b = bessel_i0(beta);
    let tab: Vec<f64> = (0..=Z * O + 1)
        .map(|i| {
            let t = i as f64 / O as f64;
            let sinc = if t == 0.0 { 1.0 } else { (std::f64::consts::PI * t).sin() / (std::f64::consts::PI * t) };
            let u = t / Z as f64;
            let w = if u >= 1.0 { 0.0 } else { bessel_i0(beta * (1.0 - u * u).sqrt()) / i0b };
            sinc * w
        })
        .collect();
    let r = nach as f64 / von as f64;
    let fc = r.min(1.0) * 0.97;
    let breite = Z as f64 / fc;
    let n_aus = (x.len() as f64 * r).round() as usize;
    let mut aus = Vec::with_capacity(n_aus);
    let last = x.len() as i64 - 1;
    for j in 0..n_aus {
        let t = j as f64 / r;
        let k0 = ((t - breite).ceil() as i64).max(0);
        let k1 = ((t + breite).floor() as i64).min(last);
        let mut s = 0.0;
        for k in k0..=k1 {
            let p = (t - k as f64).abs() * fc * O as f64;
            let i = p as usize;
            if i >= Z * O {
                continue;
            }
            let f = p - i as f64;
            s += x[k as usize] as f64 * (tab[i] + (tab[i + 1] - tab[i]) * f);
        }
        aus.push((s * fc) as f32);
    }
    aus
}

fn bessel_i0(x: f64) -> f64 {
    let mut s = 1.0;
    let mut t = 1.0;
    for k in 1..60 {
        t *= (x / 2.0) / k as f64;
        s += t * t;
    }
    s
}

/// Schlüssel des Render-Caches.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct RenderSchluessel {
    pub inhalt: Inhalt,
    /// Zeitfaktor × 10⁹
    pub zeitfaktor: i64,
    /// Halbtöne × 10⁶
    pub halbtoene: i64,
    /// 0 = Rhythmisch, 1 = Tonal; bei Faktor 1, 0 Halbtönen und ohne Flex immer 0 (keine Dehnung)
    pub modus: u8,
    pub rate: u32,
    /// Flex Time (OSY-55): wirksame Marker als (Original, Ziel) in Mikrosekunden; leer = kein Flex
    pub flex: Vec<(i64, i64)>,
}

impl RenderSchluessel {
    pub fn neu(a: &osynth_modell::AudioClip, tempo: f64, rate: u32) -> Self {
        let zf = (a.zeitfaktor(tempo) * 1e9).round() as i64;
        let ht = if a.halbtoene.is_finite() { (a.halbtoene * 1e6).round() as i64 } else { 0 };
        let abb = a.flex_abbildung();
        let flex: Vec<(i64, i64)> = if abb.wirksam() {
            abb.punkte.iter().map(|p| ((p.quelle_s * 1e6).round() as i64, (p.ziel_s * 1e6).round() as i64)).collect()
        } else {
            Vec::new()
        };
        let modus = if zf == 1_000_000_000 && ht == 0 && flex.is_empty() {
            0
        } else {
            match a.modus {
                StretchModus::Rhythmisch => 0,
                StretchModus::Tonal => 1,
            }
        };
        RenderSchluessel { inhalt: a.sample.inhalt.clone(), zeitfaktor: zf, halbtoene: ht, modus, rate, flex }
    }

    /// Die Flex-Abbildung aus dem Schlüssel (dieselbe, mit der gerendert wird).
    fn flex_abbildung(&self) -> osynth_modell::FlexAbbildung {
        let marker: Vec<osynth_modell::FlexMarker> = self
            .flex
            .iter()
            .map(|&(q, z)| osynth_modell::FlexMarker { quelle_s: q as f64 / 1e6, ziel_s: z as f64 / 1e6 })
            .collect();
        osynth_modell::FlexAbbildung::aus_markern(&marker)
    }

    fn zeitfaktor(&self) -> f64 {
        self.zeitfaktor as f64 / 1e9
    }

    #[cfg_attr(not(feature = "stretch"), allow(dead_code))]
    fn halbtoene(&self) -> f64 {
        self.halbtoene as f64 / 1e6
    }

    #[cfg_attr(not(feature = "stretch"), allow(dead_code))]
    fn modus(&self) -> StretchModus {
        if self.modus == 1 { StretchModus::Tonal } else { StretchModus::Rhythmisch }
    }

    fn gedehnt(&self) -> bool {
        self.zeitfaktor != 1_000_000_000 || self.halbtoene != 0 || !self.flex.is_empty()
    }
}

struct Auftrag {
    schluessel: RenderSchluessel,
    pfad: PathBuf,
    abbrechen: Arc<AtomicBool>,
}

pub(crate) struct Ergebnis {
    pub schluessel: RenderSchluessel,
    pub daten: Result<Arc<Gerendert>, String>,
}

type Dekodiert = Arc<Mutex<HashMap<(Inhalt, u32), Arc<Gerendert>>>>;

/// Hintergrund-Threads für Dekodieren und Rendern.
pub(crate) struct Werkstatt {
    schlange: Arc<(Mutex<(VecDeque<Auftrag>, bool)>, Condvar)>,
    threads: Vec<std::thread::JoinHandle<()>>,
    pub ergebnisse: mpsc::Receiver<Ergebnis>,
}

impl Werkstatt {
    pub fn neu(anzahl: usize) -> Werkstatt {
        let schlange: Arc<(Mutex<(VecDeque<Auftrag>, bool)>, Condvar)> = Arc::new((Mutex::new((VecDeque::new(), false)), Condvar::new()));
        let dekodiert: Dekodiert = Arc::new(Mutex::new(HashMap::new()));
        let (tx, rx) = mpsc::channel();
        let threads = (0..anzahl.max(1))
            .map(|i| {
                let s = schlange.clone();
                let tx = tx.clone();
                let dek = dekodiert.clone();
                std::thread::Builder::new()
                    .name(format!("osynth-samples-{i}"))
                    .spawn(move || {
                        loop {
                            let a = {
                                let (m, cv) = &*s;
                                let mut q = m.lock().unwrap();
                                loop {
                                    if q.1 {
                                        return;
                                    }
                                    if let Some(a) = q.0.pop_front() {
                                        break a;
                                    }
                                    q = cv.wait(q).unwrap();
                                }
                            };
                            if a.abbrechen.load(Ordering::Relaxed) {
                                continue;
                            }
                            if let Some(daten) = rendern(&a, &dek) {
                                let _ = tx.send(Ergebnis { schluessel: a.schluessel, daten });
                            }
                        }
                    })
                    .expect("Thread")
            })
            .collect();
        Werkstatt { schlange, threads, ergebnisse: rx }
    }

    fn auftrag(&self, a: Auftrag) {
        let (m, cv) = &*self.schlange;
        m.lock().unwrap().0.push_back(a);
        cv.notify_one();
    }
}

impl Drop for Werkstatt {
    fn drop(&mut self) {
        {
            let (m, cv) = &*self.schlange;
            m.lock().unwrap().1 = true;
            cv.notify_all();
        }
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
    }
}

/// `None` = abgebrochen.
fn rendern(a: &Auftrag, dek: &Dekodiert) -> Option<Result<Arc<Gerendert>, String>> {
    let k = &a.schluessel;
    let basis = {
        let vorhanden = dek.lock().unwrap().get(&(k.inhalt.clone(), k.rate)).cloned();
        match vorhanden {
            Some(b) => b,
            None => {
                let roh = match dekodieren(&a.pfad) {
                    Ok(r) => r,
                    Err(e) => return Some(Err(e)),
                };
                if a.abbrechen.load(Ordering::Relaxed) {
                    return None;
                }
                let mono = roh.kanaele.len() == 1;
                let l = umrechnen(&roh.kanaele[0], roh.rate, k.rate);
                let r = if mono { l.clone() } else { umrechnen(&roh.kanaele[1], roh.rate, k.rate) };
                let b = Arc::new(Gerendert { l, r, mono, zeitfaktor: 1.0 });
                let mut d = dek.lock().unwrap();
                // nur wenige dekodierte Originale behalten
                if d.len() > 16 {
                    d.clear();
                }
                d.insert((k.inhalt.clone(), k.rate), b.clone());
                b
            }
        }
    };
    if !k.gedehnt() {
        return Some(Ok(basis));
    }
    let eingang = [basis.l.clone(), basis.r.clone()];
    let abbrechen = a.abbrechen.clone();
    let flex = k.flex_abbildung();
    #[cfg(feature = "stretch")]
    let aus = osynth_stretch::rendern_flex(&eingang, k.rate, k.modus(), k.zeitfaktor(), k.halbtoene(), &flex, &move || {
        abbrechen.load(Ordering::Relaxed)
    })?;
    #[cfg(not(feature = "stretch"))]
    let aus = ohne_stretch(&eingang, k.rate, k.zeitfaktor(), &flex, &abbrechen)?;
    let [l, r] = aus;
    Some(Ok(Arc::new(Gerendert { l, r, mono: basis.mono, zeitfaktor: k.zeitfaktor() })))
}

/// Ersatz ohne Stretch-Bibliotheken: lineare Umrechnung (Tempo und Tonhöhe gekoppelt),
/// mit Flex stückweise nach der Abbildung.
#[cfg(not(feature = "stretch"))]
fn ohne_stretch(e: &[Vec<f32>; 2], rate: u32, zf: f64, flex: &osynth_modell::FlexAbbildung, abbrechen: &Arc<AtomicBool>) -> Option<[Vec<f32>; 2]> {
    let sr = rate.max(1) as f64;
    let n = (flex.ziel(e[0].len() as f64 / sr) * sr * zf).round() as usize;
    let mut aus = [vec![0f32; n], vec![0f32; n]];
    for (k, a) in aus.iter_mut().enumerate() {
        for (i, s) in a.iter_mut().enumerate() {
            if i % 65536 == 0 && abbrechen.load(Ordering::Relaxed) {
                return None;
            }
            let x = flex.quelle(i as f64 / zf / sr) * sr;
            let j = x.floor() as usize;
            let f = (x - j as f64) as f32;
            let p = e[k].get(j).copied().unwrap_or(0.0);
            let q = e[k].get(j + 1).copied().unwrap_or(0.0);
            *s = p + (q - p) * f;
        }
    }
    Some(aus)
}

/// Cache der gerenderten Samples (Steuerungs-Seite).
pub(crate) struct Samples {
    pub rate: u32,
    gerendert: HashMap<RenderSchluessel, Arc<Gerendert>>,
    laufend: HashMap<RenderSchluessel, Arc<AtomicBool>>,
    pub fehler: HashMap<RenderSchluessel, String>,
    pfade: HashMap<Inhalt, PathBuf>,
    mono: HashMap<Inhalt, bool>,
    /// zuletzt fertig gerenderte Fassungen je Sample (neueste zuerst): spielen weiter,
    /// solange eine neue Fassung (anderes Tempo, andere Tonhöhe) noch rendert
    letzte: HashMap<Inhalt, Vec<RenderSchluessel>>,
    werkstatt: Werkstatt,
}

impl Samples {
    pub fn neu(rate: u32) -> Samples {
        let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).clamp(1, 4) / 2;
        Samples {
            rate,
            gerendert: HashMap::new(),
            laufend: HashMap::new(),
            fehler: HashMap::new(),
            pfade: HashMap::new(),
            mono: HashMap::new(),
            letzte: HashMap::new(),
            werkstatt: Werkstatt::neu(n.max(1)),
        }
    }

    pub fn pfad_merken(&mut self, inhalt: &Inhalt, pfad: PathBuf) {
        self.pfade.insert(inhalt.clone(), pfad);
    }

    /// Fertiges Sample holen oder das Rendern anstoßen.
    pub fn holen(&mut self, a: &osynth_modell::AudioClip, tempo: f64) -> Option<Arc<Gerendert>> {
        let k = RenderSchluessel::neu(a, tempo, self.rate);
        if let Some(g) = self.gerendert.get(&k) {
            return Some(g.clone());
        }
        if !self.laufend.contains_key(&k) && !self.fehler.contains_key(&k)
            && let Some(pfad) = self.pfade.get(&a.sample.inhalt).cloned() {
                let abbrechen = Arc::new(AtomicBool::new(false));
                self.laufend.insert(k.clone(), abbrechen.clone());
                self.werkstatt.auftrag(Auftrag { schluessel: k.clone(), pfad, abbrechen });
            }
        self.ersatz(&k)
    }

    /// Vorige Fassung desselben Samples, bevorzugt mit gleicher Tonhöhe und gleichem Modus.
    fn ersatz(&self, k: &RenderSchluessel) -> Option<Arc<Gerendert>> {
        let v = self.letzte.get(&k.inhalt)?;
        let passend = v.iter().find(|x| x.halbtoene == k.halbtoene && x.modus == k.modus && x.rate == k.rate);
        passend
            .or_else(|| v.iter().find(|x| x.rate == k.rate))
            .and_then(|x| self.gerendert.get(x))
            .cloned()
    }

    pub fn mono(&self, inhalt: &Inhalt) -> Option<bool> {
        self.mono.get(inhalt).copied()
    }

    /// Fertige Ergebnisse einsammeln. Liefert die Schlüssel, die neu fertig (oder fehlerhaft) sind.
    pub fn einsammeln(&mut self) -> Vec<(RenderSchluessel, Option<String>)> {
        let mut neu = Vec::new();
        while let Ok(e) = self.werkstatt.ergebnisse.try_recv() {
            if self.laufend.remove(&e.schluessel).is_none() {
                continue; // abgebrochen und nicht mehr gebraucht
            }
            match e.daten {
                Ok(d) => {
                    self.mono.insert(e.schluessel.inhalt.clone(), d.mono);
                    self.gerendert.insert(e.schluessel.clone(), d);
                    let v = self.letzte.entry(e.schluessel.inhalt.clone()).or_default();
                    v.retain(|x| x != &e.schluessel);
                    v.insert(0, e.schluessel.clone());
                    v.truncate(4);
                    neu.push((e.schluessel, None));
                }
                Err(f) => {
                    self.fehler.insert(e.schluessel.clone(), f.clone());
                    neu.push((e.schluessel, Some(f)));
                }
            }
        }
        neu
    }

    /// Nicht mehr gebrauchte Aufträge abbrechen und alte Ergebnisse vergessen.
    pub fn aufraeumen(&mut self, gebraucht: &HashSet<RenderSchluessel>) {
        self.laufend.retain(|k, ab| {
            let behalten = gebraucht.contains(k);
            if !behalten {
                ab.store(true, Ordering::Relaxed);
            }
            behalten
        });
        // Ersatzfassungen der gebrauchten Samples bleiben, bis die neue fertig ist
        let inhalte: HashSet<&Inhalt> = gebraucht.iter().map(|k| &k.inhalt).collect();
        self.letzte.retain(|i, _| inhalte.contains(i));
        let ersatz: HashSet<RenderSchluessel> = self.letzte.values().flat_map(|v| v.iter().cloned()).collect();
        if self.gerendert.len() > gebraucht.len() + 8 {
            self.gerendert.retain(|k, _| gebraucht.contains(k) || ersatz.contains(k));
        }
        self.fehler.retain(|k, _| gebraucht.contains(k));
    }

    pub fn beschaeftigt(&self) -> bool {
        !self.laufend.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn umrechnen_erhaelt_sinus() {
        let von = 44100;
        let nach = 48000;
        let f = 1000.0;
        let x: Vec<f32> = (0..44100).map(|i| (std::f64::consts::TAU * f * i as f64 / von as f64).sin() as f32 * 0.5).collect();
        let y = umrechnen(&x, von, nach);
        assert_eq!(y.len(), 48000);
        let mut fehler = 0f64;
        for (j, v) in y.iter().enumerate().skip(200).take(47000) {
            let soll = (std::f64::consts::TAU * f * j as f64 / nach as f64).sin() * 0.5;
            fehler = fehler.max((*v as f64 - soll).abs());
        }
        assert!(fehler < 1e-3, "max. Fehler {fehler}");
    }

    #[test]
    fn wav_dekodieren() {
        let d = std::env::temp_dir().join(format!("osynth-dek-{}.wav", std::process::id()));
        let spec = hound::WavSpec { channels: 2, sample_rate: 44100, bits_per_sample: 24, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(&d, spec).unwrap();
        for i in 0..100 {
            w.write_sample(i * 1000).unwrap();
            w.write_sample(-i * 1000).unwrap();
        }
        w.finalize().unwrap();
        let r = dekodieren(&d).unwrap();
        assert_eq!(r.rate, 44100);
        assert_eq!(r.kanaele.len(), 2);
        assert!((r.kanaele[0][10] - 10000.0 / 8388608.0).abs() < 1e-7);
        assert!((r.kanaele[1][10] + 10000.0 / 8388608.0).abs() < 1e-7);
        let _ = std::fs::remove_file(d);
    }
}

#[cfg(test)]
mod aiff_tests {
    use super::*;

    #[test]
    fn aiff_genaue_laenge() {
        let d = std::env::temp_dir().join(format!("osynth-aiff-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let wav = d.join("q.wav");
        let spec = hound::WavSpec { channels: 1, sample_rate: 48000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(&wav, spec).unwrap();
        for i in 0..12345 {
            w.write_sample(((i % 100) * 100) as i16).unwrap();
        }
        w.finalize().unwrap();
        let aiff = d.join("q.aiff");
        let ok = std::process::Command::new("ffmpeg")
            .args(["-y", "-loglevel", "error", "-i"])
            .arg(&wav)
            .arg(&aiff)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !ok {
            eprintln!("ffmpeg fehlt, übersprungen");
            return;
        }
        let roh = symphonia_lesen(&aiff).unwrap();
        eprintln!("symphonia allein: {} Frames", roh.kanaele[0].len());
        assert_eq!(aiff_frames(&aiff), Some(12345));
        assert_eq!(dekodieren(&aiff).unwrap().kanaele[0].len(), 12345);
        let _ = std::fs::remove_dir_all(d);
    }
}
