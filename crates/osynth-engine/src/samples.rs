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
    umrechnen_um(x, nach as f64 / von as f64)
}

/// Obergrenze für die Länge gerenderter/umgerechneter Sample-Puffer je Kanal (~512 MB für
/// Stereo-f32, deckungsgleich mit `osynth_stretch::MAX_STRETCH_FRAMES`).
pub(crate) const MAX_UMRECHNEN_SAMPLES: usize = 64_000_000;

/// Wie [`umrechnen`], mit freiem Verhältnis `r` = Ausgangslänge / Eingangslänge (Varispeed
/// wie ein Band: `r` < 1 ist schneller und höher).
pub(crate) fn umrechnen_um(x: &[f32], r: f64) -> Vec<f32> {
    if x.is_empty() || !(r.is_finite() && r > 0.0) || r == 1.0 {
        return x.to_vec();
    }
    const Z: usize = 32;
    const O: usize = 512;
    static TAB: std::sync::OnceLock<Box<[f64]>> = std::sync::OnceLock::new();
    let tab = TAB.get_or_init(|| {
        let beta = 9.0;
        let i0b = bessel_i0(beta);
        (0..=Z * O + 1)
            .map(|i| {
                let t = i as f64 / O as f64;
                let sinc = if t == 0.0 { 1.0 } else { (std::f64::consts::PI * t).sin() / (std::f64::consts::PI * t) };
                let u = t / Z as f64;
                let w = if u >= 1.0 { 0.0 } else { bessel_i0(beta * (1.0 - u * u).sqrt()) / i0b };
                sinc * w
            })
            .collect::<Vec<f64>>()
            .into_boxed_slice()
    });
    let fc = r.min(1.0) * 0.97;
    let breite = Z as f64 / fc;
    let n_f = (x.len() as f64 * r).round();
    if !(n_f > 0.0 && n_f <= MAX_UMRECHNEN_SAMPLES as f64) {
        return Vec::new();
    }
    let n_aus = n_f as usize;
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
    /// Entlang der Tempo-Karte gedehnt (OSY-23) statt mit festem Zeitfaktor
    pub karte: Option<KartenSchluessel>,
    /// Danach wie ein Band umgerechnet (OSY-22): Geschwindigkeit × 10⁹, 10⁹ = unverändert
    pub band: i64,
    /// Nicht-destruktiv rückwärts (OSY-130): spiegelt das Quell-Audio vor Dehnung/Flex/Trim
    pub rueckwaerts: bool,
}

/// Ausschnitt der Tempo-Karte, entlang dessen ein Clip gedehnt wird. Alles in Millionsteln,
/// damit gleiche Karten gleiche Schlüssel geben.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct KartenSchluessel {
    /// Schlag, an dem der Inhalt bei 0 s steht
    pub b0: i64,
    /// Originaltempo des Clips
    pub qt: i64,
    /// Stücke `(von, bis, Tempo am Anfang, Tempo am Ende)`
    pub stuecke: Vec<(i64, i64, i64, i64)>,
}

const EINS: i64 = 1_000_000_000;

impl RenderSchluessel {
    /// Festes Projekttempo `tempo`, ohne Varispeed.
    #[allow(dead_code)] // Tests
    pub fn neu(a: &osynth_modell::AudioClip, tempo: f64, rate: u32) -> Self {
        RenderSchluessel::fest(a, a.zeitfaktor(tempo), None, rate)
    }

    /// Entlang der Tempo-Karte: Inhalt 0 bei Schlag `b0`, Originaltempo `qt`.
    pub fn karte(a: &osynth_modell::AudioClip, b0: f64, qt: f64, stuecke: &[osynth_modell::TempoStueck], band: Option<f64>, rate: u32) -> Self {
        let mio = |x: f64| (x * 1e6).round() as i64;
        let mut k = RenderSchluessel::fest(a, 1.0, band, rate);
        k.karte = Some(KartenSchluessel { b0: mio(b0), qt: mio(qt), stuecke: stuecke.iter().map(|s| (mio(s.von), mio(s.bis), mio(s.bpm_von), mio(s.bpm_bis))).collect() });
        k.modus = match a.modus {
            StretchModus::Rhythmisch => 0,
            StretchModus::Tonal => 1,
        };
        k
    }

    /// Die Lage des Inhalts aus dem Schlüssel (dieselbe, mit der gerendert wird).
    pub fn warp(&self) -> Option<crate::tempoclips::Warp> {
        let k = self.karte.as_ref()?;
        let mut stuecke: Vec<osynth_modell::TempoStueck> = k
            .stuecke
            .iter()
            .map(|&(von, bis, a, e)| osynth_modell::TempoStueck { von: von as f64 / 1e6, bis: bis as f64 / 1e6, bpm_von: a as f64 / 1e6, bpm_bis: e as f64 / 1e6, sek_von: 0.0 })
            .filter(|s| s.bis > s.von && s.bpm_von > 0.0 && s.bpm_bis > 0.0)
            .collect();
        let mut sek = 0.0;
        for s in stuecke.iter_mut() {
            s.sek_von = sek;
            sek += s.sekunden_bis(s.bis);
        }
        Some(crate::tempoclips::Warp {
            b0: k.b0 as f64 / 1e6,
            qt: (k.qt as f64 / 1e6).clamp(osynth_modell::tempo::TEMPO_MIN, osynth_modell::tempo::TEMPO_MAX),
            stuecke,
        })
    }

    fn band(&self) -> Option<f64> {
        (self.band != EINS && self.band > 0).then(|| self.band as f64 / 1e9)
    }

    /// Fester Zeitfaktor `zeitfaktor`; `band` = danach wie ein Band auf diese Geschwindigkeit.
    pub fn fest(a: &osynth_modell::AudioClip, zeitfaktor: f64, band: Option<f64>, rate: u32) -> Self {
        let zf_wert = if zeitfaktor.is_finite() && zeitfaktor > 0.0 {
            zeitfaktor.clamp(1.0 / 64.0, 64.0)
        } else {
            1.0
        };
        let zf = (zf_wert * 1e9).round() as i64;
        #[cfg(feature = "stretch")]
        let ht_wert = osynth_stretch::halbtoene_bereinigen(a.halbtoene);
        #[cfg(not(feature = "stretch"))]
        let ht_wert = if a.halbtoene.is_finite() { a.halbtoene.clamp(-48.0, 48.0) } else { 0.0 };
        let ht = (ht_wert * 1e6).round() as i64;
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
        let band = band.filter(|v| v.is_finite() && *v > 0.0).map(|v| (v * 1e9).round() as i64).unwrap_or(EINS);
        RenderSchluessel { inhalt: a.sample.inhalt.clone(), zeitfaktor: zf, halbtoene: ht, modus, rate, flex, karte: None, band, rueckwaerts: a.rueckwaerts }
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
        self.zeitfaktor != 1_000_000_000 || self.halbtoene != 0 || !self.flex.is_empty() || self.karte.is_some()
    }

    /// Stützpunkte `(Eingangs-Frame, Ausgangs-Frame)` der Dehnung entlang der Karte, mit Flex
    /// zusammengesetzt: Original → Clipinhalt (Flex) → Zeit auf der Karte. Streng steigend,
    /// mit (0, 0) und dem Ende des Eingangs.
    fn karten_abbildung(&self, n_in: usize) -> Option<Vec<(f64, f64)>> {
        let w = self.warp()?;
        let flex = self.flex_abbildung();
        let sr = self.rate.max(1) as f64;
        let ende_s = n_in as f64 / sr;
        let inhalt_ende = flex.ziel(ende_s);
        // Stützstellen im Original: Flex-Marker und die Grenzen der Karte
        let mut q: Vec<f64> = flex.punkte.iter().map(|p| p.quelle_s).collect();
        q.extend(w.stuetzen(inhalt_ende).into_iter().map(|(inhalt, _)| flex.quelle(inhalt)));
        q.retain(|x| x.is_finite() && *x > 0.0 && *x < ende_s);
        q.sort_by(|a, b| a.total_cmp(b));
        let mut punkte = vec![(0.0, 0.0)];
        for x in q.into_iter().chain(std::iter::once(ende_s)) {
            let p = (x * sr, w.sekunden(flex.ziel(x)) * sr);
            let v = *punkte.last().expect("nie leer");
            if p.0.is_finite() && p.1.is_finite() && p.0 > v.0 + 0.5 && p.1 > v.1 + 1e-3 {
                punkte.push(p);
            } else if x == ende_s && punkte.len() > 1 {
                // Ende fällt auf den letzten Stützpunkt: der bleibt
            }
        }
        // das Ende des Eingangs gehört immer dazu
        if punkte.last().map(|p| p.0) != Some(n_in as f64) {
            let aus = w.sekunden(inhalt_ende) * sr;
            let v = *punkte.last().expect("nie leer");
            if aus.is_finite() && n_in as f64 > v.0 && aus > v.1 {
                punkte.push((n_in as f64, aus));
            }
        }
        Some(punkte)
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
    /// Länge des Originals in Frames der Engine-Rate
    pub original_frames: usize,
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
                                let mut q = m.lock().unwrap_or_else(|e| e.into_inner());
                                loop {
                                    if q.1 {
                                        return;
                                    }
                                    if let Some(a) = q.0.pop_front() {
                                        break a;
                                    }
                                    q = cv.wait(q).unwrap_or_else(|e| e.into_inner());
                                }
                            };
                            if a.abbrechen.load(Ordering::Relaxed) {
                                continue;
                            }
                            let mut original_frames = 0;
                            if let Some(daten) = rendern(&a, &dek, &mut original_frames) {
                                let _ = tx.send(Ergebnis { schluessel: a.schluessel, daten, original_frames });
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
        m.lock().unwrap_or_else(|e| e.into_inner()).0.push_back(a);
        cv.notify_one();
    }
}

impl Drop for Werkstatt {
    fn drop(&mut self) {
        {
            let (m, cv) = &*self.schlange;
            m.lock().unwrap_or_else(|e| e.into_inner()).1 = true;
            cv.notify_all();
        }
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
    }
}

/// `None` = abgebrochen.
fn rendern(a: &Auftrag, dek: &Dekodiert, original_frames: &mut usize) -> Option<Result<Arc<Gerendert>, String>> {
    let k = &a.schluessel;
    let basis = {
        let vorhanden = dek.lock().unwrap_or_else(|e| e.into_inner()).get(&(k.inhalt.clone(), k.rate)).cloned();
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
                if roh.kanaele.is_empty() || roh.kanaele[0].is_empty() || roh.rate == 0 {
                    return Some(Err("Audio-Datei enthält keine gültigen Frames".into()));
                }
                let mono = roh.kanaele.len() == 1;
                let l = umrechnen(&roh.kanaele[0], roh.rate, k.rate);
                let r = if mono { l.clone() } else { umrechnen(&roh.kanaele[1], roh.rate, k.rate) };
                let b = Arc::new(Gerendert { l, r, mono, zeitfaktor: 1.0, warp: None, band: None });
                let mut d = dek.lock().unwrap_or_else(|e| e.into_inner());
                // nur wenige dekodierte Originale behalten
                if d.len() > 16 {
                    d.clear();
                }
                d.insert((k.inhalt.clone(), k.rate), b.clone());
                b
            }
        }
    };
    *original_frames = basis.l.len().min(basis.r.len());
    if !k.gedehnt() && k.band().is_none() && !k.rueckwaerts {
        return Some(Ok(basis));
    }
    let mut eingang = [basis.l.clone(), basis.r.clone()];
    if k.rueckwaerts {
        // OSY-130: Quell-Audio vor Flex, Stretch, Tempo-Karte und Varispeed spiegeln,
        // damit Trimmen (`versatz_s`), Loops, Blenden und Flex-Marker exakt zusammenpassen.
        eingang[0].reverse();
        eingang[1].reverse();
    }
    let abbrechen = a.abbrechen.clone();
    let flex = k.flex_abbildung();
    let karte = k.karten_abbildung(eingang[0].len().max(eingang[1].len()));
    let aus = if !k.gedehnt() {
        eingang
    } else if let Some(punkte) = karte {
        match entlang_der_karte(k, &eingang, punkte, &abbrechen) {
            Some(a) => a,
            None if abbrechen.load(Ordering::Relaxed) => return None,
            None => return Some(Err("Sample-Dehnung überschreitet das Größenlimit".into())),
        }
    } else {
        #[cfg(feature = "stretch")]
        let aus = {
            let abbrechen_cb = abbrechen.clone();
            match osynth_stretch::rendern_flex(&eingang, k.rate, k.modus(), k.zeitfaktor(), k.halbtoene(), &flex, &move || abbrechen_cb.load(Ordering::Relaxed)) {
                Some(a) => a,
                None if abbrechen.load(Ordering::Relaxed) => return None,
                None => return Some(Err("Sample-Dehnung überschreitet das Größenlimit".into())),
            }
        };
        #[cfg(not(feature = "stretch"))]
        let aus = match ohne_stretch(&eingang, k.rate, k.zeitfaktor(), &flex, &abbrechen) {
            Some(a) => a,
            None if abbrechen.load(Ordering::Relaxed) => return None,
            None => return Some(Err("Sample-Dehnung überschreitet das Größenlimit".into())),
        };
        aus
    };
    let [mut l, mut r] = aus;
    // Band (OSY-22): schneller = kürzer und höher, reine Umrechnung der fertigen Fassung
    if let Some(v) = k.band() {
        if abbrechen.load(Ordering::Relaxed) {
            return None;
        }
        r = if basis.mono { Vec::new() } else { umrechnen_um(&r, 1.0 / v) };
        l = umrechnen_um(&l, 1.0 / v);
        if basis.mono {
            r = l.clone();
        }
    }
    Some(Ok(Arc::new(Gerendert { l, r, mono: basis.mono, zeitfaktor: k.zeitfaktor(), warp: k.warp(), band: k.band() })))
}

/// Dehnen nach Stützpunkten `(Eingangs-Frame, Ausgangs-Frame)`.
fn entlang_der_karte(k: &RenderSchluessel, eingang: &[Vec<f32>; 2], punkte: Vec<(f64, f64)>, abbrechen: &Arc<AtomicBool>) -> Option<[Vec<f32>; 2]> {
    let n_f = punkte.last().map(|p| p.1.round()).unwrap_or(0.0);
    if !n_f.is_finite() || n_f < 0.0 || n_f > MAX_UMRECHNEN_SAMPLES as f64 {
        return None;
    }
    #[cfg(feature = "stretch")]
    {
        let abb = osynth_stretch::FrameAbbildung { punkte };
        let abbrechen = abbrechen.clone();
        osynth_stretch::rendern_abbildung(eingang, k.rate, k.modus(), k.halbtoene(), &abb, &move || abbrechen.load(Ordering::Relaxed))
    }
    #[cfg(not(feature = "stretch"))]
    {
        // Ersatz ohne Stretch-Bibliotheken: lineare Umrechnung entlang der Stützpunkte
        let _ = k;
        let n = n_f as usize;
        if n == 0 || punkte.is_empty() {
            return Some([vec![0f32; n], vec![0f32; n]]);
        }
        let ein = |o: f64| -> f64 {
            let i = punkte.partition_point(|q| q.1 <= o).clamp(1, punkte.len().max(2) - 1);
            let (a, b) = (punkte[i - 1], punkte[i.min(punkte.len() - 1)]);
            if b.1 > a.1 { a.0 + (o - a.1) * (b.0 - a.0) / (b.1 - a.1) } else { a.0 }
        };
        let mut aus = [vec![0f32; n], vec![0f32; n]];
        for (c, a) in aus.iter_mut().enumerate() {
            for (i, s) in a.iter_mut().enumerate() {
                if i % 65536 == 0 && abbrechen.load(Ordering::Relaxed) {
                    return None;
                }
                let x = ein(i as f64);
                if !x.is_finite() || x < 0.0 {
                    *s = 0.0;
                    continue;
                }
                let j = x.floor() as usize;
                let f = (x - j as f64) as f32;
                let p = eingang[c].get(j).copied().unwrap_or(0.0);
                let q = eingang[c].get(j + 1).copied().unwrap_or(0.0);
                *s = p + (q - p) * f;
            }
        }
        Some(aus)
    }
}

/// Ersatz ohne Stretch-Bibliotheken: lineare Umrechnung (Tempo und Tonhöhe gekoppelt),
/// mit Flex stückweise nach der Abbildung.
#[cfg(any(test, not(feature = "stretch")))]
fn ohne_stretch(e: &[Vec<f32>; 2], rate: u32, zf: f64, flex: &osynth_modell::FlexAbbildung, abbrechen: &Arc<AtomicBool>) -> Option<[Vec<f32>; 2]> {
    if !(zf.is_finite() && zf > 0.0) {
        return None;
    }
    let sr = rate.max(1) as f64;
    let n_f = (flex.ziel(e[0].len() as f64 / sr) * sr * zf).round();
    if !n_f.is_finite() || n_f < 0.0 || n_f > MAX_UMRECHNEN_SAMPLES as f64 {
        return None;
    }
    let n = n_f as usize;
    let mut aus = [vec![0f32; n], vec![0f32; n]];
    for (k, a) in aus.iter_mut().enumerate() {
        for (i, s) in a.iter_mut().enumerate() {
            if i % 65536 == 0 && abbrechen.load(Ordering::Relaxed) {
                return None;
            }
            let x = flex.quelle(i as f64 / zf / sr) * sr;
            if !x.is_finite() || x < 0.0 {
                *s = 0.0;
                continue;
            }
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
    #[allow(dead_code)]
    pub rate: u32,
    gerendert: HashMap<RenderSchluessel, Arc<Gerendert>>,
    laufend: HashMap<RenderSchluessel, Arc<AtomicBool>>,
    pub fehler: HashMap<RenderSchluessel, String>,
    pfade: HashMap<Inhalt, PathBuf>,
    mono: HashMap<Inhalt, bool>,
    dauer: HashMap<Inhalt, f64>,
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
            dauer: HashMap::new(),
            letzte: HashMap::new(),
            werkstatt: Werkstatt::neu(n.max(1)),
        }
    }

    pub fn pfad_merken(&mut self, inhalt: &Inhalt, pfad: PathBuf) {
        self.pfade.insert(inhalt.clone(), pfad);
    }

    /// Fertiges Sample zu einem Schlüssel holen oder das Rendern anstoßen.
    pub fn holen(&mut self, k: &RenderSchluessel) -> Option<Arc<Gerendert>> {
        if let Some(g) = self.gerendert.get(k) {
            return Some(g.clone());
        }
        if !self.laufend.contains_key(k) && !self.fehler.contains_key(k)
            && let Some(pfad) = self.pfade.get(&k.inhalt).cloned() {
                let abbrechen = Arc::new(AtomicBool::new(false));
                self.laufend.insert(k.clone(), abbrechen.clone());
                self.werkstatt.auftrag(Auftrag { schluessel: k.clone(), pfad, abbrechen });
            }
        self.ersatz(k)
    }

    /// Länge des Samples in Sekunden (Original), sobald irgendeine Fassung fertig ist.
    pub fn dauer(&self, inhalt: &Inhalt) -> Option<f64> {
        self.dauer.get(inhalt).copied()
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
                    if e.original_frames > 0 && e.schluessel.rate > 0 {
                        self.dauer.insert(e.schluessel.inhalt.clone(), e.original_frames as f64 / e.schluessel.rate as f64);
                    }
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

    #[test]
    fn render_schluessel_kappt_halbtoene_und_zeitfaktor() {
        let mut a = osynth_modell::AudioClip::neu(osynth_modell::SampleVerweis {
            datei: "x.wav".into(),
            inhalt: Inhalt::von_bytes(b"x"),
            bytes: 1,
        });
        a.halbtoene = 10_000.0;
        let k_hi = RenderSchluessel::fest(&a, 1e9, None, 48_000);
        assert_eq!(k_hi.halbtoene, 48_000_000);
        assert_eq!(k_hi.zeitfaktor, 64 * EINS);

        a.halbtoene = -20_000.0;
        let k_lo = RenderSchluessel::fest(&a, 1e-9, None, 48_000);
        assert_eq!(k_lo.halbtoene, -48_000_000);
        assert_eq!(k_lo.zeitfaktor, (1e9 / 64.0f64).round() as i64);

        a.halbtoene = f64::NAN;
        let k_nan = RenderSchluessel::fest(&a, f64::NAN, None, 48_000);
        assert_eq!(k_nan.halbtoene, 0);
        assert_eq!(k_nan.zeitfaktor, EINS);
    }

    #[test]
    fn entlang_der_karte_und_ohne_stretch_weisen_extreme_laengen_ab() {
        let sig = vec![0.1f32; 1024];
        let ein = [sig.clone(), sig];
        let ab = Arc::new(AtomicBool::new(false));
        let a = osynth_modell::AudioClip::neu(osynth_modell::SampleVerweis {
            datei: "x.wav".into(),
            inhalt: Inhalt::von_bytes(b"x"),
            bytes: 1,
        });
        let k = RenderSchluessel::fest(&a, 1.0, None, 48_000);

        // entlang_der_karte: > MAX_UMRECHNEN_SAMPLES und Inf/NaN
        assert!(entlang_der_karte(&k, &ein, vec![(0.0, 0.0), (1024.0, (MAX_UMRECHNEN_SAMPLES + 1) as f64)], &ab).is_none());
        assert!(entlang_der_karte(&k, &ein, vec![(0.0, 0.0), (1024.0, 480_000_000_024_000.0)], &ab).is_none());
        assert!(entlang_der_karte(&k, &ein, vec![(0.0, 0.0), (1024.0, f64::INFINITY)], &ab).is_none());

        // ohne_stretch: feindlicher FlexMarker und ungültige Faktoren
        let flex = osynth_modell::FlexAbbildung::aus_markern(&[osynth_modell::FlexMarker { quelle_s: 0.01, ziel_s: 1e10 }]);
        assert!(ohne_stretch(&ein, 48_000, 1.0, &flex, &ab).is_none());
        assert!(ohne_stretch(&ein, 48_000, f64::INFINITY, &osynth_modell::FlexAbbildung::default(), &ab).is_none());
        assert!(ohne_stretch(&ein, 48_000, 0.0, &osynth_modell::FlexAbbildung::default(), &ab).is_none());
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
