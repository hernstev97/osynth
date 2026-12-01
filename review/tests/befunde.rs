//! Empirische Nachweise für die Befunde aus `docs/review-neon-2026-12-01.md`.
//!
//! Alle Tests laufen offline ohne Audio-Ausgabe und ausschließlich in temporären Verzeichnissen
//! (`tempfile::TempDir`). Kein Eingriff in `crates/` oder in `~/Musik/OSYNTH/Bibliothek/`.

use osynth::bibliothek::Bibliothek;
use osynth_engine::{Befehl, Ereignis, PruefOptionen, Pruefstand, Schutz};
use osynth_geraete::kompressor::faerbung::Faerbung;
use osynth_geraete::{Geteilt, Instanz};
use osynth_messplatz::analyse::auswerten;
use osynth_messplatz::ergebnis::Ergebnis;
use osynth_messplatz::messung::{aufnehmen, plan_impuls_laenge};
use osynth_messplatz::referenz::{Referenz, ReferenzKandidat};
use osynth_modell::geraete::{
    AutoGain, EigenGeraet, KompEinstellung, KompTyp, Verzerrung,
};
use osynth_modell::varispeed::{Varispeed, VarispeedModus};
use osynth_modell::{
    AudioClip, ClipInhalt, Eingang, Inhalt, Projekt, SampleVerweis, SpurArt,
};
use projektstand::Projektspeicher;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn sample_verweis_fuer(pfad: &Path) -> SampleVerweis {
    let bytes = std::fs::read(pfad).unwrap();
    SampleVerweis {
        datei: pfad.file_name().unwrap().to_string_lossy().into_owned(),
        inhalt: Inhalt::von_bytes(&bytes),
        bytes: bytes.len() as u64,
    }
}

/// Beleg K3: `Inhalt` wird über `#[serde(transparent)]` ohne Hex-Prüfung deserialisiert.
/// 1) Path-Traversal (sowohl relativ mit `..` als auch absolut via `00/absoluter/pfad` wegen
///    `Path::join`!) entkommt aus `<projekt>/verlauf/objekte/`.
/// 2) Kurze oder nicht-ASCII-Zeichenketten lösen eine Panic in `Objektlager::pfad` aus.
#[test]
fn beleg_k3_inhalt_path_traversal_und_panic() {
    let dir = tempfile::tempdir().unwrap();
    let speicher = Projektspeicher::anlegen(dir.path(), &Projekt::neu("Probe", 120.0)).unwrap();
    let lager = speicher.lager();

    let geheim = dir.path().join("ausserhalb.txt");
    std::fs::write(&geheim, b"VERTRAULICH").unwrap();

    // 1a) Absoluter Pfad-Ausbruch: `&h[2..]` beginnt mit `/` → `Path::join` verwirft den Basis-Pfad!
    let abs_json = serde_json::to_string(&format!("00{}", geheim.display())).unwrap();
    let abs_hash: Inhalt = serde_json::from_str(&abs_json).unwrap();
    assert_eq!(lager.pfad(&abs_hash), geheim);
    // `hat()` prüft Existenz beliebiger Dateien auf dem System; `sample_pfad()` reicht den
    // Fremdpfad ungeprüft an die Audio-Engine (`samples.rs`) weiter:
    assert!(lager.hat(&abs_hash));
    let sv = SampleVerweis { datei: "fremd.wav".into(), inhalt: abs_hash.clone(), bytes: 11 };
    assert_eq!(speicher.sample_pfad(&sv), geheim);
    // Selbst `lager.lesen()` öffnet und liest die Fremddatei zuerst ein (scheitert erst beim
    // Hash-Vergleich mit `Beschaedigt`, nicht mit `Fehlt`!):
    let err_abs = lager.lesen(&abs_hash).unwrap_err();
    assert!(
        format!("{err_abs:?}").contains("Beschaedigt"),
        "erwartete Beschaedigt nach Lesen der Fremddatei, erhalten: {err_abs:?}"
    );

    // 1b) Relativer Path-Traversal: `&h[..2] = ".."`, `&h[2..] = "../ausserhalb.txt"`
    //     -> `<projekt>/verlauf/objekte/../../ausserhalb.txt` -> `<dir>/ausserhalb.txt`
    let rel_hash: Inhalt = serde_json::from_str(r#""..../ausserhalb.txt""#).unwrap();
    assert!(lager.hat(&rel_hash));
    let err_rel = lager.lesen(&rel_hash).unwrap_err();
    assert!(format!("{err_rel:?}").contains("Beschaedigt"));
    println!(
        "[K3] Absoluter Ausbruch ({}) & relativer Traversal: sample_pfad/hat/lesen greifen außerhalb des Projekts zu.",
        lager.pfad(&abs_hash).display(),
    );

    // 2) Kurze Zeichenkette und Mehrbyte-UTF-8-Zeichenkette führen zu Panics.
    let kurz: Inhalt = serde_json::from_str(r#""a""#).unwrap();
    let panic_kurz = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| lager.pfad(&kurz)));
    assert!(panic_kurz.is_err(), "erwartete Panic bei 1-Byte-Inhalt");

    let utf8: Inhalt = serde_json::from_str(r#""aä""#).unwrap();
    let panic_utf8 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| lager.pfad(&utf8)));
    assert!(panic_utf8.is_err(), "erwartete Panic an UTF-8-Zeichengrenze");
    println!("[K3] Panics bei \"a\" und \"aä\" bestätigt.");
}

/// Beleg K2: Ein nicht vertrauenswürdiger Plugin-Worker kann `header.neben_vorrat` im
/// gemeinsamen Speicher vergrößern; der Host-Prozess vertraut diesem Feld in `Shm::neben_kanal`
/// statt seiner lokalen Mapping-Größe `self.groesse` und stürzt mit SIGSEGV ab.
#[test]
fn beleg_k2_shm_neben_kanal_host_crash_durch_worker() {
    use std::os::unix::process::ExitStatusExt;

    let exe = env!("CARGO_BIN_EXE_shm_oob_probe");
    let out = std::process::Command::new(exe)
        .output()
        .expect("shm_oob_probe starten");
    assert!(
        !out.status.success(),
        "erwarteter Absturz durch Out-of-Bounds-Write"
    );
    let sig = out.status.signal();
    assert!(
        matches!(sig, Some(libc::SIGSEGV) | Some(libc::SIGBUS)),
        "erwartet SIGSEGV/SIGBUS durch manipuliertes neben_vorrat, erhalten: status={:?}",
        out.status
    );
    println!("[K2] Host-Prozess durch Worker-Header-Manipulation mit Signal {sig:?} abgestürzt.");
}

/// Beleg K1: `RunLoop` in `osynth-plugin-worker` trägt beim Öffnen eines Plugin-Fensters
/// `win.fd()` in `extra_fds` ein, entfernt ihn aber beim Schließen nie wieder (`remove_extra_fd`
/// fehlt). Nach `X11Window::drop` ist der FD geschlossen; `libc::poll(..., 100)` kehrt sofort mit
/// `POLLNVAL` zurück → 100 % CPU-Endlosschleife (plus FD-Wiederverwendungs-Risiko).
#[test]
fn beleg_k1_runloop_geschlossener_fd_pollnval_spin() {
    let mut fds = [-1i32; 2];
    assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
    // Auf hohe FD-Nummer kopieren, damit parallele Tests im selben Prozess ihn nicht wiederverwenden.
    let high_fd = unsafe { libc::fcntl(fds[0], libc::F_DUPFD, 900) };
    assert!(high_fd >= 900);
    unsafe {
        libc::close(fds[0]);
        libc::close(fds[1]);
        libc::close(high_fd);
    }

    // Exaktes Muster aus `crates/osynth-plugin-worker/src/runloop.rs:108-132`:
    // 50 Durchläufe mit je 100 ms Timeout bräuchten ohne Fehler ~5 Sekunden.
    let t0 = Instant::now();
    let mut pollnval_hits = 0usize;
    for _ in 0..50 {
        let mut pfd = libc::pollfd {
            fd: high_fd,
            events: libc::POLLIN,
            revents: 0,
        };
        let rc = unsafe { libc::poll(&mut pfd, 1, 100) };
        assert_eq!(rc, 1);
        if (pfd.revents & libc::POLLNVAL) != 0 {
            pollnval_hits += 1;
        }
    }
    let dauer = t0.elapsed();
    assert_eq!(pollnval_hits, 50);
    assert!(
        dauer < Duration::from_millis(50),
        "50× poll(100ms) auf geschlossenem FD kehrte sofort zurück ({dauer:?}) → Busy-Spin"
    );
    println!("[K1] 50× poll(100ms) auf geschlossenem FD dauerte nur {dauer:?} (50× POLLNVAL).");
}

/// Beleg K4: Zwei aufnahmebereite Spuren mit gleichem bereinigtem Namen („Audio 1“ und „Audio_1“)
/// erzeugen im selben Take in `crates/osynth-engine/src/aufnahme.rs:134-143` denselben Dateipfad;
/// beide `WavWriter` öffnen dieselbe Datei und zerstören die Aufnahme.
#[test]
fn beleg_k4_aufnahme_ueberschreibt_wav_bei_gleichem_bereinigtem_namen() {
    let dir = tempfile::tempdir().unwrap();
    let sr = 48_000;
    let mut opt = PruefOptionen::default();
    opt.eingaenge = 2;
    opt.aufnahme_ordner = Some(dir.path().to_path_buf());
    opt.metronom = false;

    let mut p = Projekt::neu("Kollision", 120.0);
    p.metronom.einzaehler_takte = 0;
    {
        let s1 = p.spur_hinzufuegen("Audio 1", SpurArt::Audio);
        s1.eingang = Eingang::Audio { erster: 0, stereo: false };
        s1.aufnahme = true;
    }
    {
        let s2 = p.spur_hinzufuegen("Audio_1", SpurArt::Audio);
        s2.eingang = Eingang::Audio { erster: 1, stereo: false };
        s2.aufnahme = true;
    }

    let mut ps = Pruefstand::mit(sr, Box::new(|_: &SampleVerweis| PathBuf::new()), opt);
    ps.projekt(&p);
    ps.warten(Duration::from_secs(5)).unwrap();
    ps.befehl(Befehl::Aufnahme);
    ps.pflegen();

    // Eingang 0: konstantes +0.5; Eingang 1: konstantes -0.25.
    let ein0 = vec![0.5f32; 256];
    let ein1 = vec![-0.25f32; 256];
    let mut aus_l = vec![0.0f32; 256];
    let mut aus_r = vec![0.0f32; 256];
    for _ in 0..40 {
        ps.block_mit(&[&ein0, &ein1], &[], &mut aus_l, &mut aus_r);
    }
    ps.befehl(Befehl::Stop);

    // Auf Schreib-Thread warten (wie `eingang.rs`: weiter Blöcke + pflegen).
    let mut aufnahmen = Vec::new();
    let frist = Instant::now() + Duration::from_secs(3);
    while aufnahmen.len() < 2 && Instant::now() < frist {
        ps.block_mit(&[&ein0, &ein1], &[], &mut aus_l, &mut aus_r);
        ps.pflegen();
        for e in ps.ereignisse() {
            if let Ereignis::AudioAufgenommen { spur_id, datei, .. } = e {
                aufnahmen.push((spur_id, datei));
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }

    assert_eq!(aufnahmen.len(), 2, "beide Spuren melden AudioAufgenommen");
    assert_eq!(
        aufnahmen[0].1, aufnahmen[1].1,
        "BELEGT: beide Spuren schreiben in exakt dieselbe WAV-Datei!"
    );
    let mut r = hound::WavReader::open(&aufnahmen[0].1).unwrap();
    let samples: Vec<f32> = r.samples::<f32>().map(|s| s.unwrap()).collect();
    assert!(
        !samples.is_empty() && samples.iter().all(|&x| (x - (-0.25)).abs() < 1e-4),
        "Spur 1 (+0.5) wurde vollständig von Spur 2 (−0.25) überschrieben!"
    );
    println!(
        "[K4] Kollision auf {:?}: beide Takes teilen denselben Pfad, {} Samples enthalten nur Spur 2 (-0.25).",
        aufnahmen[0].1.file_name().unwrap(),
        samples.len()
    );
}

/// Beleg K5: Ein einziges `f32::NAN` auf dem linken Kanal (während rechts endlich bleibt)
/// umgeht die NaN-Erkennung in `Kompressor::prozess` (`kern.rs:518-521`), weil `f64::max`
/// NaN ignoriert. Die IIR-Zustände im linken Signalpfad (`verzerrer` / `faerbung`) bleiben
/// für den Rest der Sitzung dauerhaft `NaN`.
#[test]
fn beleg_k5_kompressor_einzelkanal_nan_vergiftet_dauerhaft() {
    let sr = 48_000.0;
    let einstellung = KompEinstellung {
        typ: KompTyp::StudioFet,
        verzerrung: Verzerrung::Weich,
        ..KompEinstellung::default()
    };
    let geteilt = Geteilt::neu(&EigenGeraet::Kompressor(einstellung));
    let mut inst = Instanz::neu(geteilt, sr, 256);

    let mut l = vec![0.0f32; 256];
    let mut r = vec![0.0f32; 256];
    for i in 0..256 {
        let s = 0.25 * (2.0 * std::f64::consts::PI * 440.0 * i as f64 / sr).sin() as f32;
        l[i] = if i == 0 { f32::NAN } else { s };
        r[i] = s;
    }
    inst.prozess(&mut l, &mut r, None);

    for b in 1..=100usize {
        for i in 0..256 {
            let t = (b * 256 + i) as f64 / sr;
            let s = 0.25 * (2.0 * std::f64::consts::PI * 440.0 * t).sin() as f32;
            l[i] = s;
            r[i] = s;
        }
        inst.prozess(&mut l, &mut r, None);
    }

    assert!(
        l.iter().all(|x| x.is_nan()),
        "BELEGT: linker Kanal bleibt dauerhaft NaN (erster Wert: {})",
        l[0]
    );
    assert!(
        r.iter().all(|x| x.is_finite()),
        "rechter Kanal bleibt unauffällig endlich"
    );
    println!("[K5] Nach 1× NaN links und 100 sauberen Blöcken: L=100% NaN, R=100% endlich.");
}

/// Beleg W6a: `Kompressor::prozess` setzt bei `still(&dl[..m])` das Sidechain-Filter zurück
/// (`kern.rs:362-364`). Bei konstantem DC-Anteil am Eingang klingt der HPF-Ausgang unter 1e-15 ab,
/// während der Integrator intern noch den DC-Wert hält. `zuruecksetzen()` löscht den Integrator —
/// im nächsten Block knallt der DC-Wert als voller Sprung ins Sidechain-Filter und löst
/// periodische Fehl-Kompression sowie Blockgrößen-Abhängigkeit aus!
#[test]
fn beleg_w6a_kompressor_still_reset_dc_impuls_und_blockgroessen_bruch() {
    let sr = 48_000.0;
    let einstellung = KompEinstellung {
        typ: KompTyp::Digital,
        schwelle_db: -24.0,
        ratio: 10.0,
        attack_ms: 0.5,
        release_ms: 50.0,
        auto_gain: AutoGain::Aus,
        sc_filter: true,
        sc_frequenz: 500.0,
        ..KompEinstellung::default()
    };

    // 1 Sekunde konstantes DC = 0.5: nach ~50 ms ist der 500-Hz-HPF-Ausgang < 1e-15,
    // die Gain-Reduction sollte danach dauerhaft 0 dB bleiben!
    let n = 48_000;
    let quelle = vec![0.5f32; n];

    let mut g256 = Instanz::neu(Geteilt::neu(&EigenGeraet::Kompressor(einstellung.clone())), sr, 256);
    let mut l256 = quelle.clone();
    let mut r256 = quelle.clone();
    for c in 0..(n / 256) {
        let s = c * 256;
        g256.prozess(&mut l256[s..s + 256], &mut r256[s..s + 256], None);
    }

    let mut g64 = Instanz::neu(Geteilt::neu(&EigenGeraet::Kompressor(einstellung)), sr, 256);
    let mut l64 = quelle.clone();
    let mut r64 = quelle.clone();
    for c in 0..(n / 64) {
        let s = c * 64;
        g64.prozess(&mut l64[s..s + 64], &mut r64[s..s + 64], None);
    }

    // In der zweiten Hälfte (0,5 s bis 1,0 s) müsste das Signal ungedämpft 0.5 bleiben!
    let min_256 = l256[n / 2..].iter().copied().fold(f32::INFINITY, f32::min);
    let max_diff = l256[n / 2..]
        .iter()
        .zip(&l64[n / 2..])
        .map(|(a, b)| (a - b).abs())
        .fold(0.0f32, f32::max);
    assert!(
        min_256 < 0.25,
        "BELEGT: still()-Reset erzeugt periodische Fehl-Kompression auf stationärem DC (min={min_256:.4} statt 0.5)"
    );
    assert!(
        max_diff > 0.1,
        "BELEGT: Blockgröße 256 vs. 64 weicht drastisch ab (max_diff={max_diff:.4})"
    );
    println!(
        "[W6a] Stationäres DC=0.5 nach 0.5 s: Pegel bricht auf {min_256:.4} ein (Fehl-Kompression!), Block 256 vs. 64 max_diff={max_diff:.4}."
    );
}

/// Beleg W6b: `Faerbung` addiert `e * ungerade(v/e, h3, h5)` zum unveränderten Nutzsignal `x`.
/// Weil `T3(c) = 4c³ - 3c` und `T5(c) = 16c⁵ - 20c³ + 5c` lineare Terme enthalten, entsteht bei
/// kleinem Momentanpegel (`|x| << huelle`, z. B. im 200-ms-Release nach einem Transienten) ein
/// verzögerter Grundtonanteil (`+(3·h3 + 5·h5)·x_verzögert = +15 %` bei StudioFet), der mit `x`
/// einen hörbaren Kammfilter (~±1,2 dB) bildet.
#[test]
fn beleg_w6b_kompressor_faerbung_kammfilter_bei_niedrigem_pegel() {
    let sr = 48_000.0;
    let (h3, h5) = (0.03, 0.012); // StudioFet

    let messe_db = |freq_hz: f64| -> f64 {
        let mut f = Faerbung::neu(sr);
        for _ in 0..64 {
            let _ = f.schritt(1.0, h3, h5);
        }
        let n = 960;
        let amp = 0.01;
        let mut re = 0.0;
        let mut im = 0.0;
        for k in 0..n {
            let w = 2.0 * std::f64::consts::PI * freq_hz * k as f64 / sr;
            let x = amp * w.sin();
            // Genau wie `Kompressor::prozess` (`kern.rs:483-485`): trockenes Signal + Zusatz!
            let y = x + f.schritt(x, h3, h5);
            if k >= n / 2 {
                re += y * w.sin();
                im += y * w.cos();
            }
        }
        let m = (n / 2) as f64;
        let mag = (re * re + im * im).sqrt() * 2.0 / m;
        20.0 * (mag / amp).log10()
    };

    let mut min_db = f64::INFINITY;
    let mut max_db = f64::NEG_INFINITY;
    for &freq in &[100.0, 500.0, 1000.0, 2000.0, 3500.0, 5000.0, 7000.0, 10_000.0] {
        let g = messe_db(freq);
        min_db = min_db.min(g);
        max_db = max_db.max(g);
    }
    let welligkeit_db = max_db - min_db;
    assert!(
        welligkeit_db > 1.5,
        "BELEGT: Kammfilter-Welligkeit im Grundton = {welligkeit_db:.2} dB"
    );
    println!(
        "[W6b] Faerbung (StudioFet, |x|<<huelle): Grundton-Welligkeit = {welligkeit_db:.2} dB (min={min_db:+.2} dB, max={max_db:+.2} dB)"
    );
}

/// Beleg W3 & W12:
/// (a) Bei `Varispeed::Band` läuft `ausgang()` (Schutzgrenze +6 dBFS = 1.99526) VOR dem
///     Sinc-Resampler (`band.ausgeben()`). Ein steiler Sprung unter +6 dBFS überschwingt im
///     Sinc-Filter über +6 dBFS, ohne dass `Schutz` auslöst.
/// (b) `TruePeak` (`messung.rs:82-94`) nutzt ein geradzahliges 48-Tap-Polyphasenfilter (Mitte
///     23,5 → keine Phase liegt auf t = 0) und prüft Rohsamples nicht mit → ein einzelner
///     0-dBFS-Impuls wird mit ca. −0,23 dBTP zu niedrig gemeldet.
#[test]
fn beleg_w3_w12_bandmaschine_ueberschwingen_und_true_peak_impuls() {
    let dir = tempfile::tempdir().unwrap();
    let sr = 48_000;

    // --- Teil A: Bandmaschine-Overshoot nach Ausgangsschutz ---
    let sprung_wav = dir.path().join("sprung.wav");
    {
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: sr,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        let mut w = hound::WavWriter::create(&sprung_wav, spec).unwrap();
        for i in 0..8192 {
            let v = if (i / 64) % 2 == 0 { 1.90f32 } else { -1.90f32 };
            w.write_sample(v).unwrap();
            w.write_sample(v).unwrap();
        }
        w.finalize().unwrap();
    }
    let sv_sprung = sample_verweis_fuer(&sprung_wav);

    let mut p = Projekt::neu("BandOvershoot", 120.0);
    p.varispeed = Varispeed {
        an: true,
        modus: VarispeedModus::Band,
        prozent: 37.0,
        ..Varispeed::default()
    };
    let s = p.spur_hinzufuegen("Audio", SpurArt::Audio);
    let mut a = AudioClip::neu(sv_sprung);
    a.folgt_tempo = false;
    a.ohne_kantenblende = true;
    s.clip_hinzufuegen("Sprung", 0.0, 2.0, ClipInhalt::Audio(a));

    let mut opt = PruefOptionen::default();
    opt.metronom = false;
    let pfad_a = sprung_wav.clone();
    let mut ps = Pruefstand::mit(sr, Box::new(move |_: &SampleVerweis| pfad_a.clone()), opt);
    ps.projekt(&p);
    ps.warten(Duration::from_secs(5)).unwrap();
    ps.befehl(Befehl::Abspielen);
    ps.pflegen();
    let [aus_l, _] = ps.rendern(4096, 256);
    let spitze = aus_l.iter().map(|x| x.abs()).fold(0.0f32, f32::max);
    let schutz_grenze = 10f32.powf(6.0 / 20.0); // 1.9952623
    assert!(
        spitze > schutz_grenze,
        "BELEGT: Sinc-Overshoot hinter ausgang() erreicht {spitze:.4} (> +6 dBFS = {schutz_grenze:.4})"
    );
    assert_eq!(
        ps.status().schutz,
        Schutz::Bereit,
        "Ausgangsschutz hat trotz Ausgabe > +6 dBFS nicht ausgelöst!"
    );
    println!(
        "[W3] Bandmaschine-Ausgangsspitze = {spitze:.4} ({:+.2} dBFS), Schutz = {:?}",
        20.0 * (spitze as f64).log10(),
        ps.status().schutz
    );

    // --- Teil B: TruePeak unterschätzt 0-dBFS-Einzelimpuls ---
    let impuls_wav = dir.path().join("impuls.wav");
    {
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: sr,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        let mut w = hound::WavWriter::create(&impuls_wav, spec).unwrap();
        for i in 0..4800 {
            let v = if i == 100 { 1.0f32 } else { 0.0f32 };
            w.write_sample(v).unwrap();
            w.write_sample(v).unwrap();
        }
        w.finalize().unwrap();
    }
    let sv_imp = sample_verweis_fuer(&impuls_wav);

    let mut p2 = Projekt::neu("TruePeak", 120.0);
    let s2 = p2.spur_hinzufuegen("Impuls", SpurArt::Audio);
    let mut a2 = AudioClip::neu(sv_imp);
    a2.folgt_tempo = false;
    a2.ohne_kantenblende = true;
    s2.clip_hinzufuegen("Imp", 0.0, 2.0, ClipInhalt::Audio(a2));

    let mut opt2 = PruefOptionen::default();
    opt2.metronom = false;
    let pfad_b = impuls_wav.clone();
    let mut ps2 = Pruefstand::mit(sr, Box::new(move |_: &SampleVerweis| pfad_b.clone()), opt2);
    ps2.projekt(&p2);
    ps2.warten(Duration::from_secs(5)).unwrap();
    ps2.befehl(Befehl::Abspielen);
    ps2.pflegen();
    let _ = ps2.rendern(4800, 256);
    // Mess-Thread kurz verarbeiten lassen
    std::thread::sleep(Duration::from_millis(50));
    ps2.pflegen();
    let tp = ps2.status().true_peak_db;
    assert!(
        tp > -1.0 && tp < -0.15,
        "BELEGT: TruePeak meldet 0-dBFS-Impuls als {tp:.3} dBTP (statt >= 0,0 dBTP)"
    );
    println!("[W12] TruePeak für 0-dBFS-Einzelimpuls = {tp:+.3} dBTP (Fehler ~0,23 dB).");
}

/// Beleg W9: `osynth-messplatz` ignoriert `latenz` beim Befüllen von `impulsantwort` (nimmt
/// `h[..2048]`) und bei `abkling_db` (rechnet auf `h[..laenge]` statt `h[latenz..latenz+laenge]`).
#[test]
fn beleg_w9_messplatz_impulsantwort_und_abkling_bei_latenz() {
    let sr = 48_000;
    let plan = plan_impuls_laenge(sr, 16_384);

    let mut k1 = ReferenzKandidat::neu(Referenz::Verzoegerung { samples: 4096 }, sr, 256);
    let a1 = aufnehmen(&mut k1, "latenz-4096", plan.clone(), None).unwrap();
    let Ergebnis::Frequenzgang(fg1) = auswerten(&a1).unwrap() else {
        panic!("erwartete Frequenzgang");
    };
    assert_eq!(fg1.latenz_spitze, Some(4096));
    assert_eq!(fg1.impulsantwort.len(), 2048);
    assert!(
        fg1.impulsantwort.iter().all(|&v| v == 0.0),
        "BELEGT: impulsantwort besteht bei 4096 Samples Latenz aus 2048 Nullen!"
    );

    let mut k2 = ReferenzKandidat::neu(Referenz::Verzoegerung { samples: 15_000 }, sr, 256);
    let a2 = aufnehmen(&mut k2, "latenz-15000", plan, None).unwrap();
    let Ergebnis::Frequenzgang(fg2) = auswerten(&a2).unwrap() else {
        panic!("erwartete Frequenzgang");
    };
    assert_eq!(fg2.latenz_spitze, Some(15_000));
    let abkling = fg2.abkling_db.unwrap();
    assert!(
        abkling.abs() < 1e-6,
        "BELEGT: abkling_db meldet {abkling:.2} dB (0 dB!) für einen reinen Impuls mit 15000 Samples Latenz"
    );
    println!(
        "[W9] Latenz 4096 -> impulsantwort=2048×0.0; Latenz 15000 -> abkling_db={abkling:+.2} dB (statt -400 dB)."
    );
}

/// Beleg K7:
/// (a) `Bibliothek::verschieben` prüft in `gleicher_inhalt` `canonicalize(a) == canonicalize(b)`.
///     Liegt im Zielordner ein Symlink auf die Quelldatei, liefert das `Platz::Gleich` und
///     `fs::remove_file(datei)` löscht die ECHTE Audiodatei dauerhaft → toter Symlink!
/// (b) Eine leicht beschädigte `Plugins.json` wird beim nächsten Schreiben stillschweigend
///     durch eine leere Liste ersetzt (Totalverlust der Plugin-Ordner).
#[test]
fn beleg_k7_bibliothek_symlink_loescht_original_und_plugins_json_verlust() {
    let dir = tempfile::tempdir().unwrap();
    let bib = Bibliothek::oeffnen(dir.path()).unwrap();
    // „Samples/Kicks“ und „Samples/Ablage“ sind vorgefertigte Ordner der Bibliothek.
    let original = dir.path().join("Samples").join("Kicks").join("Kick.wav");
    std::fs::write(&original, b"RIFF-ECHTES-AUDIO-SAMPLE").unwrap();

    let link = dir.path().join("Samples").join("Ablage").join("Kick.wav");
    std::os::unix::fs::symlink(Path::new("../Kicks/Kick.wav"), &link).unwrap();
    assert!(original.exists());
    assert!(link.exists());

    let erg = bib.verschieben(&original, Path::new("Ablage")).unwrap();
    assert_eq!(erg.pfad, link);
    assert!(!original.exists(), "Originaldatei wurde gelöscht!");
    assert!(
        !erg.pfad.exists() && erg.pfad.symlink_metadata().is_ok(),
        "BELEGT: zurückgegebener Pfad ist ein defekter (dangling) Symlink — Sample verloren!"
    );

    let pjson = dir.path().join("Plugins.json");
    std::fs::write(&pjson, "{ \"ordner\": [kaputt").unwrap();
    bib.plugin_ordner_anlegen(Some("Neu")).unwrap();
    let ordner = bib.plugin_ordner();
    assert_eq!(ordner.len(), 1);
    assert_eq!(ordner[0].name, "Neu");
    let eintraege: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        !eintraege.iter().any(|n| n.contains("kaputt") || n.contains("bak")),
        "keine Sicherungskopie von Plugins.json angelegt: {eintraege:?}"
    );
    println!("[K7] Symlink-Move löschte Originaldatei; kaputte Plugins.json ohne Backup überschrieben.");
}

/// Beleg W13:
/// (a) Ein `f64::NAN` im `Projekt` wird von `serde_json` als `null` geschrieben; das gespeicherte
///     Projekt lässt sich danach nie wieder mit `Projekt::aus_json` öffnen.
/// (b) `Einstellungen.rechte_maustaste` fehlt `#[serde(deserialize_with = "werkzeug_nachsichtig")]`,
///     sodass ein unbekannter Werkzeugname dort die komplette `einstellungen.json` verwirft und
///     alle eigenen Tastenkürzel löscht.
#[test]
fn beleg_w13_projekt_nan_unlesbar_und_einstellungen_rechte_maustaste() {
    let mut p = Projekt::neu("NaNTest", 120.0);
    p.tempo = f64::NAN;
    let json = p.als_json();
    assert!(json.contains("\"tempo\": null"));
    let neu = Projekt::aus_json(&json);
    assert!(
        neu.is_err(),
        "BELEGT: gespeichertes Projekt mit NaN lässt sich nicht wieder laden"
    );

    let dir = tempfile::tempdir().unwrap();
    let f1 = dir.path().join("ok.json");
    std::fs::write(
        &f1,
        r#"{ "kuerzel": { "transport.start": ["F9"] }, "werkzeug_links": "Zukunftswerkzeug" }"#,
    )
    .unwrap();
    let (e1, hinweis1) = osynth::einstellungen::laden(&f1);
    assert!(hinweis1.is_none());
    assert_eq!(
        e1.kuerzel.get("transport.start"),
        Some(&vec!["F9".to_string()])
    );

    let f2 = dir.path().join("kaputt_durch_rmb.json");
    std::fs::write(
        &f2,
        r#"{ "kuerzel": { "transport.start": ["F9"] }, "rechte_maustaste": "Zukunftswerkzeug" }"#,
    )
    .unwrap();
    let (e2, hinweis2) = osynth::einstellungen::laden(&f2);
    assert!(
        hinweis2.is_some(),
        "BELEGT: unbekannte rechte_maustaste verwirft die gesamte einstellungen.json"
    );
    assert!(
        e2.kuerzel.is_empty(),
        "alle benutzerdefinierten Tastenkürzel gingen dabei verloren!"
    );
    println!("[W13] Projekt-NaN → unlesbares JSON; unbekannte rechte_maustaste verwirft einstellungen.json.");
}
