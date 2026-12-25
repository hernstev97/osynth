//! Zentrales Sammel-Gate `osynth-messplatz abnahme <geraet>`:
//! prüft ein eigenes OSYNTH-Gerät oder externes Plugin über mehrere Abtastraten (44,1 / 48 / 96 kHz)
//! und Blockgrößen (64 / 256 / 512) gegen harte, maschinenlesbare Assertions:
//! 1. **Stabilität:** Zero `NaN` / `Inf` / Denormals (inkl. Stille-Test, Impuls-Abklingen, Rosa Rauschen, 0-dBFS-Burst und langer EDC-Antwort)
//! 2. **DC-Offset:** `< −80 dBFS` (Polaritäts-Inversion nach 1,0 s Einschwingen auf 997-Hz-Sinus und Rosa Rauschen)
//! 3. **Aliasing / THD+N:** Hochfrequenz-Sinus (`5–15 kHz`, beide Kanäle L/R) + Sweep-Spektrogramm-PNG
//! 4. **Zipper-Noise:** Automatisierte Parameterfahrt über Hauptparameter (L & R getrennt geprüft) + Spektrogramm-PNG
//! 5. **Latenz-/Phasen-Konsistenz:** gemeldete Latenz vs. gemessene Impuls-Spitze (L & R) über alle Raten & Blockgrößen
//!
//! Schreibt `abnahme.json`, `abnahme.md`, `sweep_spektrogramm.png`, `zipper_spektrogramm.png`,
//! `edc.png` und `impuls_spektrogramm.png` in den Zielordner.
use crate::analyse::{edc, farina, harmonische, spektrogramm, zipper};
use crate::aufnahme::Stereo;
use crate::ausgabe::png;
use crate::ergebnis::Edc;
use crate::kandidat::{Kandidat, Parameter};
use crate::messreihe::{self, KandidatAngabe};
use crate::{DB_BODEN, db, messung, signal};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// Optionen für das Abnahme-Gate.
#[derive(Clone, Debug)]
pub struct AbnahmeOptionen {
    pub kandidat: KandidatAngabe,
    pub aus: PathBuf,
    pub raten: Vec<u32>,
    pub bloecke: Vec<usize>,
    pub dc_grenze_dbfs: f64,
    pub alias_grenze_db: f64,
    pub thdn_grenze_db: Option<f64>,
    pub zipper_grenze_dbfs: f64,
    pub zipper_ueberhoehung_db: f64,
    pub latenz_toleranz_samples: u32,
    pub sweep_parameter: Vec<String>,
    pub edc_laenge_s: f64,
}

impl AbnahmeOptionen {
    pub fn standard(kandidat: KandidatAngabe, aus: PathBuf) -> Self {
        Self {
            kandidat,
            aus,
            raten: vec![44_100, 48_000, 96_000],
            bloecke: vec![64, 256, 512],
            dc_grenze_dbfs: -80.0,
            alias_grenze_db: -40.0,
            thdn_grenze_db: None,
            zipper_grenze_dbfs: -70.0,
            zipper_ueberhoehung_db: 10.0,
            latenz_toleranz_samples: 4,
            sweep_parameter: Vec::new(),
            edc_laenge_s: 2.5,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GateUrteil {
    pub id: String,
    pub name: String,
    pub bestanden: bool,
    pub messwert: String,
    pub grenze: String,
    pub details: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StabilitaetsPunkt {
    pub abtastrate: u32,
    pub blockgroesse: usize,
    pub nan_anzahl: usize,
    pub inf_anzahl: usize,
    pub denormal_anzahl: usize,
    pub stille_spitze_dbfs: f64,
    pub max_spitze_dbfs: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DcPunkt {
    pub abtastrate: u32,
    pub sinus_dc_dbfs: f64,
    pub rosa_dc_dbfs: f64,
    pub max_dc_dbfs: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HfTonPunkt {
    pub abtastrate: u32,
    pub frequenz_hz: f64,
    pub grundton_dbfs: f64,
    pub thd_db: f64,
    pub thd_n_db: f64,
    pub alias_db: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LatenzPunkt {
    pub abtastrate: u32,
    pub blockgroesse: usize,
    pub latenz_gemeldet: u32,
    pub latenz_gemessen: u32,
    pub abweichung_samples: u32,
    pub spitze_dbfs: f64,
    pub phase_1k_grad: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AbnahmeBericht {
    pub schema: u32,
    pub kandidat_name: String,
    pub kandidat_spec: String,
    pub bestanden: bool,
    pub raten: Vec<u32>,
    pub bloecke: Vec<usize>,
    pub gates: Vec<GateUrteil>,
    pub stabilitaet: Vec<StabilitaetsPunkt>,
    pub dc_offset: Vec<DcPunkt>,
    pub hf_aliasing: Vec<HfTonPunkt>,
    pub zipper: Vec<zipper::ZipperErgebnis>,
    pub latenz: Vec<LatenzPunkt>,
    pub edc_t20_s: Option<f64>,
    pub edc_t30_s: Option<f64>,
    pub bilder: Vec<String>,
}

fn zaehle_zahlenfehler(s: &Stereo) -> (usize, usize, usize, f64) {
    let (mut nan, mut inf, mut denorm) = (0usize, 0usize, 0usize);
    let mut spitze = 0.0f64;
    for &v in s.l.iter().chain(&s.r) {
        if v.is_nan() {
            nan += 1;
        } else if v.is_infinite() {
            inf += 1;
        } else {
            if v.is_subnormal() {
                denorm += 1;
            }
            spitze = spitze.max((v as f64).abs());
        }
    }
    (nan, inf, denorm, if spitze > 0.0 { db(spitze) } else { DB_BODEN })
}

fn pruefe_antwort_laenge(kontext: &str, soll: usize, aus: &Stereo) -> Result<(), String> {
    if aus.l.len() != soll || aus.r.len() != soll {
        return Err(format!("{kontext}: Antwort hat {}/{} Samples (erwartet {soll})", aus.l.len(), aus.r.len()));
    }
    Ok(())
}

/// Wählt sinnvolle stetige Hauptparameter für den Zipper-Noise-Check aus (exakte Treffer vor Teilstrings,
/// damit aktuelle Parameter wie „Deckel“ vor Legacy-Parametern wie „Deckel (alt)“ gewählt werden).
fn sweep_parameter_waehlen(spec: &str, alle: &[Parameter], vorgabe: &[String]) -> Vec<Parameter> {
    if !vorgabe.is_empty() {
        let mut gewaehlt = Vec::new();
        for w in vorgabe {
            if let Ok(id) = w.trim().parse::<u32>()
                && let Some(p) = alle.iter().find(|p| p.id == id)
            {
                gewaehlt.push(p.clone());
                continue;
            }
            let klein = w.trim().to_lowercase();
            if let Some(p) = alle
                .iter()
                .find(|p| p.name.to_lowercase() == klein)
                .or_else(|| alle.iter().find(|p| p.name.to_lowercase().contains(&klein)))
            {
                gewaehlt.push(p.clone());
            }
        }
        return gewaehlt;
    }

    let stetig: Vec<&Parameter> = alle.iter().filter(|p| p.stufen == 0 && !p.name.contains("(alt")).collect();
    let pool: Vec<&Parameter> = if stetig.is_empty() { alle.iter().filter(|p| p.stufen == 0).collect() } else { stetig };
    if pool.is_empty() {
        return Vec::new();
    }

    let bevorzugte: &[&str] = if spec.starts_with("eigen:clipper") {
        &["eingang", "ausgang", "weichheit", "decke"]
    } else if spec.starts_with("eigen:raumhall") || spec.starts_with("eigen:reverb") {
        &["mix", "höhen-dämpfung", "dämpfung", "ausgang"]
    } else if spec.starts_with("eigen:kompressor") {
        &["mix", "ausgang", "schwelle", "eingang"]
    } else if spec.starts_with("eigen:limiter") {
        &["verstärkung", "deckel", "attack"]
    } else if spec.starts_with("eigen:kanal-eq") {
        &["ausgang", "balance", "frequenz", "gain"]
    } else if spec.starts_with("eigen:multiband") {
        &["ausgang", "eingang", "mix"]
    } else {
        &["mix", "gain", "drive", "cutoff", "freq", "ausgang", "eingang", "output", "input", "threshold", "schwelle", "verstärkung", "level", "wet", "damp", "dämpfung"]
    };

    let mut gewaehlt: Vec<Parameter> = Vec::new();
    for schluessel in bevorzugte {
        if gewaehlt.len() >= 3 {
            break;
        }
        let treffer = pool
            .iter()
            .find(|p| p.name.to_lowercase() == *schluessel && !gewaehlt.iter().any(|g| g.id == p.id))
            .or_else(|| pool.iter().find(|p| p.name.to_lowercase().contains(schluessel) && !gewaehlt.iter().any(|g| g.id == p.id)));
        if let Some(p) = treffer {
            gewaehlt.push((*p).clone());
        }
    }
    if gewaehlt.is_empty() {
        for p in pool.into_iter().take(3) {
            gewaehlt.push(p.clone());
        }
    }
    gewaehlt
}

fn sichere_sweep_grenzen(p: &Parameter) -> (f64, f64) {
    let name = p.name.to_lowercase();
    if name.contains("ausgang") || name.contains("eingang") || name.contains("makeup") || name.contains("gain") || name.contains("verstärkung") {
        let lo = (p.standard - 0.25).clamp(0.05, 0.70);
        let hi = (p.standard + 0.25).clamp(lo + 0.20, 0.90);
        (lo, hi)
    } else if name.contains("deckel") {
        (0.65, 0.95)
    } else {
        (0.15, 0.85)
    }
}

fn phase_bei_1k(h: &[f64], fs: f64, latenz: usize) -> f64 {
    if h.is_empty() {
        return 0.0;
    }
    let n = h.len().next_power_of_two().max(1024);
    let mut buf: Vec<rustfft::num_complex::Complex<f64>> = h.iter().map(|&v| rustfft::num_complex::Complex::new(if v.is_finite() { v } else { 0.0 }, 0.0)).collect();
    buf.resize(n, rustfft::num_complex::Complex::new(0.0, 0.0));
    rustfft::FftPlanner::<f64>::new().plan_fft_forward(n).process(&mut buf);
    let k = ((1000.0 * n as f64 / fs).round() as usize).clamp(1, n / 2 - 1);
    let rest = (k as u64 * latenz as u64) % n as u64;
    let winkel = 2.0 * PI * rest as f64 / n as f64;
    let gedreht = buf[k] * rustfft::num_complex::Complex::new(winkel.cos(), winkel.sin());
    crate::wickeln(gedreht.im.atan2(gedreht.re).to_degrees())
}

fn md_feld(s: &str) -> String {
    let basis = crate::ausgabe::zahl::md(&s.replace('\\', "\\\\"));
    let chars: Vec<char> = basis.chars().collect();
    let mut out = String::with_capacity(basis.len());
    for (i, &c) in chars.iter().enumerate() {
        match c {
            '[' | ']' => {
                out.push('\\');
                out.push(c);
            }
            '<' if chars
                .get(i + 1)
                .is_some_and(|n| n.is_ascii_alphabetic() || matches!(n, '/' | '!' | '?')) =>
            {
                out.push('\\');
                out.push('<');
            }
            _ => out.push(c),
        }
    }
    out
}

fn md_code(s: &str) -> String {
    let sauber = s.replace(['\n', '\r'], " ");
    let mut max_run = 0usize;
    let mut run = 0usize;
    for b in sauber.bytes() {
        if b == b'`' {
            run += 1;
            max_run = max_run.max(run);
        } else {
            run = 0;
        }
    }
    let fence = "`".repeat(max_run + 1);
    if sauber.starts_with('`') || sauber.ends_with('`') || (sauber.starts_with(' ') && sauber.ends_with(' ')) {
        format!("{fence} {sauber} {fence}")
    } else {
        format!("{fence}{sauber}{fence}")
    }
}

fn md_bild_url(pfad: &str) -> String {
    let mut out = String::with_capacity(pfad.len());
    let mut fuehrend = true;
    for &b in pfad.as_bytes() {
        let erlaubt = b.is_ascii_alphanumeric()
            || matches!(b, b'.' | b'_' | b'-')
            || (b == b'/' && !fuehrend);
        if erlaubt {
            out.push(b as char);
            fuehrend = false;
        } else {
            let _ = write!(out, "%{b:02X}");
            if b != b'/' {
                fuehrend = false;
            }
        }
    }
    out
}

fn abnahme_md(b: &AbnahmeBericht, zipper_grenze_dbfs: f64, zipper_ueberhoehung_db: f64) -> String {
    let mut s = String::new();
    let status = if b.bestanden { "BESTANDEN" } else { "NICHT BESTANDEN" };
    let _ = writeln!(s, "# Abnahme-Gate: {} — **{status}**\n", md_feld(&b.kandidat_name));
    let _ = writeln!(s, "- Kandidat: {}", md_code(&b.kandidat_spec));
    let _ = writeln!(s, "- Abtastraten: {} Hz", b.raten.iter().map(|r| r.to_string()).collect::<Vec<_>>().join(", "));
    let _ = writeln!(s, "- Blockgrößen: {} Samples", b.bloecke.iter().map(|bl| bl.to_string()).collect::<Vec<_>>().join(", "));
    if let (Some(t20), Some(t30)) = (b.edc_t20_s, b.edc_t30_s) {
        let _ = writeln!(s, "- Nachhall (ISO 3382, Breitband): T20 = **{t20:.3} s**, T30 = **{t30:.3} s**");
    } else if let Some(t20) = b.edc_t20_s {
        let _ = writeln!(s, "- Nachhall (ISO 3382, Breitband): T20 = **{t20:.3} s**");
    }
    s.push_str("\n## Gate-Übersicht\n\n| Gate | Urteil | Messwert | Grenze | Details |\n|---|---|---|---|---|\n");
    for g in &b.gates {
        let u = if g.bestanden { "PASS" } else { "**FAIL**" };
        let _ = writeln!(
            s,
            "| {} | {} | {} | {} | {} |",
            md_feld(&g.name),
            u,
            md_feld(&g.messwert),
            md_feld(&g.grenze),
            md_feld(&g.details)
        );
    }

    s.push_str("\n## Stabilität & Latenz je Abtastrate und Blockgröße\n\n| Abtastrate | Block | NaN/Inf/Denorm | Stille-Spitze | Latenz gemeldet | Latenz gemessen | Abweichung | Phase (1 kHz) |\n|---:|---:|---:|---:|---:|---:|---:|---:|\n");
    for (st, la) in b.stabilitaet.iter().zip(&b.latenz) {
        let _ = writeln!(
            s,
            "| {} Hz | {} | {}/{}/{} | {:.1} dBFS | {} | {} | {} Samples | {:+.1}° |",
            st.abtastrate, st.blockgroesse, st.nan_anzahl, st.inf_anzahl, st.denormal_anzahl, st.stille_spitze_dbfs, la.latenz_gemeldet, la.latenz_gemessen, la.abweichung_samples, la.phase_1k_grad
        );
    }

    s.push_str("\n## DC-Offset\n\n| Abtastrate | Sinus 997 Hz | Rosa Rauschen | Maximum |\n|---:|---:|---:|---:|\n");
    for d in &b.dc_offset {
        let _ = writeln!(s, "| {} Hz | {:.1} dBFS | {:.1} dBFS | {:.1} dBFS |", d.abtastrate, d.sinus_dc_dbfs, d.rosa_dc_dbfs, d.max_dc_dbfs);
    }

    s.push_str("\n## Hochfrequenz-Aliasing & THD+N (5–15 kHz, −6 dBFS, max L/R)\n\n| Abtastrate | Frequenz | Grundton | THD | THD+N | Alias-Summe |\n|---:|---:|---:|---:|---:|---:|\n");
    for t in &b.hf_aliasing {
        let _ = writeln!(s, "| {} Hz | {:.0} Hz | {:.2} dBFS | {:.1} dB | {:.1} dB | {:.1} dB |", t.abtastrate, t.frequenz_hz, t.grundton_dbfs, t.thd_db, t.thd_n_db, t.alias_db);
    }

    if !b.zipper.is_empty() {
        s.push_str("\n## Zipper-Noise (Parameterfahrten, L & R getrennt geprüft)\n\n| Parameter | Bereich | Block | HP-Rest Spitze / Überh. | Blockgrenze Spitze / Überh. | Urteil |\n|---|---|---:|---:|---:|---|\n");
        for z in &b.zipper {
            let urteil = if z.bestanden(zipper_grenze_dbfs, zipper_ueberhoehung_db) { "PASS" } else { "**FAIL**" };
            let _ = writeln!(
                s,
                "| {} (ID {}) | {:.2} → {:.2} | {} | {:.1} dBFS / {:+.1} dB | {:.1} dBFS / {:+.1} dB | {} |",
                md_feld(&z.param_name),
                z.param_id,
                z.von_normiert,
                z.bis_normiert,
                z.blockgroesse,
                z.hochpass_rest_spitze_dbfs,
                z.hochpass_ueberhoehung_db,
                z.block_grenz_spitze_dbfs,
                z.block_grenz_ueberhoehung_db,
                urteil
            );
        }
    }

    if !b.bilder.is_empty() {
        s.push_str("\n## Visuelle Diagnostik (PNG)\n\n");
        for bild in &b.bilder {
            let _ = writeln!(s, "![{}]({})\n", md_feld(bild), md_bild_url(bild));
        }
    }
    s
}

/// Führt alle Abnahme-Gates aus und schreibt JSON, Markdown und PNGs nach `opt.aus`.
pub fn laufen(opt: &AbnahmeOptionen) -> Result<AbnahmeBericht, String> {
    let angabe = opt.kandidat.clone();
    laufen_mit_fabrik(opt, move |fs, block| {
        let mut k = messreihe::kandidat_oeffnen(&angabe, fs, block)?;
        messreihe::einstellen(k.as_mut(), &angabe.grundeinstellung)?;
        Ok(k)
    })
}

/// Wie [`laufen`], mit eigener Kandidaten-Fabrik (z. B. für synthetische Fehlertests).
pub fn laufen_mit_fabrik<F>(opt: &AbnahmeOptionen, mut oeffnen: F) -> Result<AbnahmeBericht, String>
where
    F: FnMut(u32, usize) -> Result<Box<dyn Kandidat>, String>,
{
    if opt.raten.is_empty() || opt.raten.contains(&0) {
        return Err("abnahme: alle Abtastraten müssen > 0 sein (mindestens eine erforderlich)".into());
    }
    if opt.bloecke.is_empty() || opt.bloecke.contains(&0) {
        return Err("abnahme: alle Blockgrößen müssen > 0 sein (mindestens eine erforderlich)".into());
    }
    if !opt.edc_laenge_s.is_finite() || opt.edc_laenge_s <= 0.0 {
        return Err(format!("abnahme: --edc-laenge muss endlich und > 0 sein (ist {})", opt.edc_laenge_s));
    }
    std::fs::create_dir_all(&opt.aus).map_err(|e| format!("{}: {e}", opt.aus.display()))?;

    let haupt_fs = if opt.raten.contains(&48_000) { 48_000 } else { opt.raten[0] };
    let mut kandidat_name = String::new();
    let mut stabilitaet = Vec::new();
    let mut latenz_punkte = Vec::new();
    let mut dc_punkte = Vec::new();
    let mut hf_punkte = Vec::new();
    let mut zipper_punkte = Vec::new();
    let mut bilder = Vec::new();

    // 1. Stabilität (NaN/Inf/Denormals inkl. Stille) & 5. Latenz-Konsistenz über alle Raten × Blockgrößen
    for &fs in &opt.raten {
        for &block in &opt.bloecke {
            let mut k: Box<dyn Kandidat> = oeffnen(fs, block)?;
            if kandidat_name.is_empty() {
                kandidat_name = k.info().name;
            }

            // (a) Stille-Test
            k.neu_starten()?;
            let stille_n = (fs as usize / 5).max(block * 2);
            let aus_stille = k.rechnen(&Stereo::stille(stille_n))?;
            pruefe_antwort_laenge("Stille-Test", stille_n, &aus_stille)?;
            let (n1, i1, d1, stille_spitze) = zaehle_zahlenfehler(&aus_stille);

            // (b) Impuls + Abklingen (deckt Denormals in Filtern/Hall und Latenz L & R in einem ab)
            k.neu_starten()?;
            let lat_gemeldet = k.latenz();
            let vorlauf = 256usize.max(block);
            let ir_laenge = (fs as usize / 4).max(2048);
            let imp_gesamt = vorlauf + ir_laenge + lat_gemeldet as usize;
            let mut imp = vec![0.0f32; imp_gesamt];
            imp[vorlauf] = 0.5;
            let aus_imp = k.rechnen(&Stereo::doppelt(imp))?;
            pruefe_antwort_laenge("Impuls-Test", imp_gesamt, &aus_imp)?;
            let (n2, i2, d2, imp_spitze_max) = zaehle_zahlenfehler(&aus_imp);

            let spitze_kanal = |kanal: &[f32]| -> (usize, f64) {
                let such = &kanal[vorlauf..];
                let (mut idx_max, mut amp_max) = (0usize, 0.0f64);
                for (idx, &v) in such.iter().enumerate() {
                    let a = if v.is_finite() { (v as f64).abs() } else { 0.0 };
                    if a > amp_max {
                        amp_max = a;
                        idx_max = idx;
                    }
                }
                (idx_max, amp_max)
            };
            let (sp_idx_l, sp_amp_l) = spitze_kanal(&aus_imp.l);
            let (sp_idx_r, sp_amp_r) = spitze_kanal(&aus_imp.r);
            let abw_l = (sp_idx_l as i64 - lat_gemeldet as i64).unsigned_abs() as u32;
            let abw_r = (sp_idx_r as i64 - lat_gemeldet as i64).unsigned_abs() as u32;
            let (sp_idx, abw) = if abw_r > abw_l { (sp_idx_r, abw_r) } else { (sp_idx_l, abw_l) };
            let sp_amp = sp_amp_l.min(sp_amp_r); // Beide Kanäle müssen den Impuls führen

            // Fenster für Phase bei 1 kHz relativ zu `lat_gemeldet` schneiden (funktioniert auch bei Latenz >= 8192!)
            let such_l = &aus_imp.l[vorlauf..];
            let rel_start = (lat_gemeldet as usize).saturating_sub(256).min(such_l.len());
            let lat_rel = (lat_gemeldet as usize).saturating_sub(rel_start);
            let h_lat: Vec<f64> = such_l[rel_start..].iter().take(ir_laenge.min(8192)).map(|&v| v as f64 / 0.5).collect();
            let ph_1k = if sp_amp_l > 0.0 { phase_bei_1k(&h_lat, fs as f64, lat_rel) } else { 0.0 };

            latenz_punkte.push(LatenzPunkt {
                abtastrate: fs,
                blockgroesse: block,
                latenz_gemeldet: lat_gemeldet,
                latenz_gemessen: sp_idx as u32,
                abweichung_samples: abw,
                spitze_dbfs: if sp_amp > 0.0 { db(sp_amp) } else { DB_BODEN },
                phase_1k_grad: ph_1k,
            });

            // (c) Rosa Rauschen (−6 dBFS) + 0-dBFS-Burst + Stille-Auslauf
            k.neu_starten()?;
            let rosa_len = (fs as usize / 4).max(block * 4);
            let rosa = signal::rosa_rauschen_stereo(fs, rosa_len, -6.0, 13);
            let aus_rosa = k.rechnen(&rosa)?;
            pruefe_antwort_laenge("Rosa-Rauschen-Test", rosa_len, &aus_rosa)?;
            let (n3, i3, d3, rosa_spitze) = zaehle_zahlenfehler(&aus_rosa);

            let burst_n = (fs as usize / 8).max(block * 2);
            let mut burst: Vec<f32> = (0..burst_n).map(|n| (2.0 * PI * 997.0 * n as f64 / fs as f64).sin() as f32).collect();
            burst.resize(burst_n * 2, 0.0);
            let aus_burst = k.rechnen(&Stereo::doppelt(burst))?;
            pruefe_antwort_laenge("Burst-Test", burst_n * 2, &aus_burst)?;
            let (n4, i4, d4, burst_spitze) = zaehle_zahlenfehler(&aus_burst);

            stabilitaet.push(StabilitaetsPunkt {
                abtastrate: fs,
                blockgroesse: block,
                nan_anzahl: n1 + n2 + n3 + n4,
                inf_anzahl: i1 + i2 + i3 + i4,
                denormal_anzahl: d1 + d2 + d3 + d4,
                stille_spitze_dbfs: stille_spitze,
                max_spitze_dbfs: imp_spitze_max.max(rosa_spitze).max(burst_spitze),
            });
        }

        // 2. DC-Offset & 3. HF-Aliasing/THD+N je Abtastrate (bei größter Blockgröße, typ. 512)
        let ref_block = *opt.bloecke.last().unwrap_or(&512);
        let mut k = oeffnen(fs, ref_block)?;

        // DC-Offset über Polaritäts-Inversion (+x und −x jeweils ab frischem `neu_starten()`)
        // mit 1,0 s Einschwingzeit, damit auch ein 5-Hz-DC-Blocker vollständig eingeschwungen ist.
        let dc_polaritaets_paar = |k: &mut dyn Kandidat, ein_pos: &Stereo, aktiv_start: usize, aktiv_n: usize| -> Result<f64, String> {
            k.neu_starten()?;
            let aus_pos = k.rechnen(ein_pos)?;
            pruefe_antwort_laenge("DC-Test (+)", ein_pos.len(), &aus_pos)?;
            let ein_neg = Stereo { l: ein_pos.l.iter().map(|v| -*v).collect(), r: ein_pos.r.iter().map(|v| -*v).collect() };
            k.neu_starten()?;
            let aus_neg = k.rechnen(&ein_neg)?;
            pruefe_antwort_laenge("DC-Test (−)", ein_neg.len(), &aus_neg)?;
            let kanal_dc = |a: &[f32], b: &[f32]| -> f64 {
                let ende = (aktiv_start + aktiv_n).min(a.len()).min(b.len());
                if ende <= aktiv_start {
                    return DB_BODEN;
                }
                let mut summe = 0.0f64;
                for i in aktiv_start..ende {
                    let va = if a[i].is_finite() { a[i] as f64 } else { 0.0 };
                    let vb = if b[i].is_finite() { b[i] as f64 } else { 0.0 };
                    summe += 0.5 * (va + vb);
                }
                let mittel = (summe / (ende - aktiv_start) as f64).abs();
                if mittel > 0.0 { db(mittel) } else { DB_BODEN }
            };
            Ok(kanal_dc(&aus_pos.l, &aus_neg.l).max(kanal_dc(&aus_pos.r, &aus_neg.r)))
        };

        k.neu_starten()?;
        let lat = k.latenz() as usize;
        let dc_plan = messung::plan_ton_frei(fs, &[997.0], &[-3.0], 16_384, 1.0);
        let crate::aufnahme::Plan::Ton { fenster: dc_m, segmente: dc_segs } = &dc_plan else { unreachable!() };
        let sinus_ein = signal::erzeugen_stereo(&dc_plan, fs, lat as u32);
        let sinus_start = dc_segs[0].start + dc_segs[0].einschwingen + lat;
        let sinus_dc = dc_polaritaets_paar(k.as_mut(), &sinus_ein, sinus_start, *dc_m)?;

        let rosa_n = (fs as usize / 2).max(16_384);
        let rosa_vor = (fs as usize).max(16_384); // 1,0 s Einschwingen (5-Hz-DC-Blocker)
        let rosa_roh = signal::rosa_rauschen_stereo(fs, rosa_vor + rosa_n + lat, -6.0, 29);
        let rosa_dc = dc_polaritaets_paar(k.as_mut(), &rosa_roh, rosa_vor + lat, rosa_n)?;
        dc_punkte.push(DcPunkt { abtastrate: fs, sinus_dc_dbfs: sinus_dc, rosa_dc_dbfs: rosa_dc, max_dc_dbfs: sinus_dc.max(rosa_dc) });

        // HF-Aliasing / THD+N bei 5 kHz, 10 kHz, 15 kHz (−6 dBFS), L & R getrennt ausgewertet (max L/R):
        let hf_freqs: Vec<f64> = [5000.0, 10_000.0, 15_000.0].into_iter().filter(|&f| f < 0.45 * fs as f64).collect();
        for f_hz in hf_freqs {
            let hf_plan = messung::plan_ton_frei(fs, &[f_hz], &[-6.0], 16_384, 16_384.0 / fs as f64);
            let hf_auf = messung::aufnehmen(k.as_mut(), "hf_alias", hf_plan.clone(), None)?;
            let crate::aufnahme::Plan::Ton { fenster: hf_m, segmente: hf_segs } = &hf_plan else { unreachable!() };
            let ton_l = harmonische::ton(&hf_auf.antwort.l, *hf_m, &hf_segs[0], fs as f64, hf_auf.fall.latenz_gemeldet as usize);
            let ton_r = harmonische::ton(&hf_auf.antwort.r, *hf_m, &hf_segs[0], fs as f64, hf_auf.fall.latenz_gemeldet as usize);
            hf_punkte.push(HfTonPunkt {
                abtastrate: fs,
                frequenz_hz: ton_l.frequenz_hz,
                grundton_dbfs: ton_l.grundton_dbfs.min(ton_r.grundton_dbfs),
                thd_db: ton_l.thd_db.max(ton_r.thd_db),
                thd_n_db: ton_l.thd_n_db.max(ton_r.thd_n_db),
                alias_db: ton_l.alias_db.max(ton_r.alias_db),
            });
        }
    }

    // Sweep-Spektrogramm-PNG bei Haupt-Abtastrate (linear 0..Nyquist, zeigt Aliasing-Faltungen)
    {
        let mut k = oeffnen(haupt_fs, 512)?;
        k.neu_starten()?;
        let lat = k.latenz();
        let fplan = farina::FarinaPlan::standard(haupt_fs, 2.0, -6.0);
        let sweep_ein = farina::sweep_erzeugen(haupt_fs, &fplan, lat);
        let sweep_len = sweep_ein.len();
        let sweep_aus = k.rechnen(&Stereo::doppelt(sweep_ein))?;
        pruefe_antwort_laenge("Sweep-Spektrogramm", sweep_len, &sweep_aus)?;
        let spek_opt = spektrogramm::SpektrogrammOptionen { fft_groesse: 2048, sprung: 256, ..spektrogramm::SpektrogrammOptionen::linear() };
        let spek = spektrogramm::berechnen(&sweep_aus.l, haupt_fs, &spek_opt);
        let max_alias = hf_punkte.iter().filter(|p| p.abtastrate == haupt_fs).map(|p| p.alias_db).fold(DB_BODEN, f64::max);
        let untertitel = format!("fs={haupt_fs} Hz | Log-Sweep 20 Hz-22 kHz (-6 dBFS) | Max HF-Alias={max_alias:.1} dB");
        let bytes = png::spektrogramm_png(&spek, &format!("{kandidat_name} · HF-Sweep-Spektrogramm"), &untertitel, &spek_opt)?;
        std::fs::write(opt.aus.join("sweep_spektrogramm.png"), bytes).map_err(|e| format!("sweep_spektrogramm.png: {e}"))?;
        bilder.push("sweep_spektrogramm.png".into());
    }

    // 4. Zipper-Noise-Check bei Haupt-Abtastrate und kleiner Blockgröße (128 Samples = 375 Hz Blockrate)
    {
        let mut k = oeffnen(haupt_fs, 128)?;
        let alle_params = k.parameter()?;
        let ziele = sweep_parameter_waehlen(&opt.kandidat.spec, &alle_params, &opt.sweep_parameter);
        let mut schlimmste_spur: Option<(zipper::ZipperErgebnis, Stereo)> = None;

        for p in &ziele {
            let (von, bis) = sichere_sweep_grenzen(p);
            let zplan = zipper::KnobSweepPlan::standard(p.id, &p.name, von, bis);
            let mut kz = oeffnen(haupt_fs, 128)?;
            let (erg, stereo) = zipper::messen(kz.as_mut(), &zplan)?;
            let ersetzen = schlimmste_spur.as_ref().is_none_or(|(alt, _)| {
                let neu_fail = !erg.bestanden(opt.zipper_grenze_dbfs, opt.zipper_ueberhoehung_db);
                let alt_fail = !alt.bestanden(opt.zipper_grenze_dbfs, opt.zipper_ueberhoehung_db);
                (neu_fail && !alt_fail) || (neu_fail == alt_fail && erg.klick_spitze_dbfs() > alt.klick_spitze_dbfs())
            });
            if ersetzen {
                schlimmste_spur = Some((erg.clone(), stereo));
            }
            zipper_punkte.push(erg);
        }

        if let Some((ref z, ref stereo)) = schlimmste_spur {
            let spek_opt = spektrogramm::SpektrogrammOptionen { fft_groesse: 2048, sprung: 256, ..spektrogramm::SpektrogrammOptionen::logarithmisch() };
            let spek = spektrogramm::berechnen(&stereo.l, haupt_fs, &spek_opt);
            let untertitel = format!(
                "Param '{}' ({:.2}->{:.2}) | Block={} | Klick={:.1} dBFS | Ueberh={:+.1} dB",
                z.param_name,
                z.von_normiert,
                z.bis_normiert,
                z.blockgroesse,
                z.klick_spitze_dbfs(),
                z.max_ueberhoehung_db()
            );
            let bytes = png::spektrogramm_png(&spek, &format!("{kandidat_name} · Parameter-Sweep (Zipper)"), &untertitel, &spek_opt)?;
            std::fs::write(opt.aus.join("zipper_spektrogramm.png"), bytes).map_err(|e| format!("zipper_spektrogramm.png: {e}"))?;
            bilder.push("zipper_spektrogramm.png".into());
        }
    }

    // EDC / RT60 & Impulsantwort-Spektrogramm bei Haupt-Abtastrate (inkl. Stabilitätsprüfung auf der langen IR!)
    let edc_erg: Edc = {
        let mut k = oeffnen(haupt_fs, 512)?;
        let laenge = (opt.edc_laenge_s * haupt_fs as f64).round().max(4096.0) as usize;
        let vorlauf = haupt_fs as usize / 20;
        let plan = crate::aufnahme::Plan::Edc { vorlauf, hoehe: 0.5, laenge };
        let auf = messung::aufnehmen(k.as_mut(), "abnahme_edc", plan, None)?;

        // Auch die lange EDC-Antwort auf späte NaN/Inf/Denormals prüfen!
        let (en, ei, ed, edc_spitze) = zaehle_zahlenfehler(&auf.antwort);
        if let Some(st) = stabilitaet.iter_mut().rev().find(|s| s.abtastrate == haupt_fs) {
            st.nan_anzahl += en;
            st.inf_anzahl += ei;
            st.denormal_anzahl += ed;
            st.max_spitze_dbfs = st.max_spitze_dbfs.max(edc_spitze);
        }

        let lat = auf.fall.latenz_gemeldet as usize;
        let start = (vorlauf + lat).min(auf.antwort.l.len());
        let h: Vec<f64> = auf.antwort.l[start..].iter().map(|&v| v as f64 / 0.5).collect();
        let e = edc::aus_impulsantwort(&h, haupt_fs, auf.fall.latenz_gemeldet, DB_BODEN);

        let edc_bytes = png::edc_png(&e, &format!("{kandidat_name} · Energy Decay Curve (ISO 3382)"))?;
        std::fs::write(opt.aus.join("edc.png"), edc_bytes).map_err(|e| format!("edc.png: {e}"))?;
        bilder.push("edc.png".into());

        let ir_spek_n = (haupt_fs as usize * 2).min(auf.antwort.l.len().saturating_sub(start));
        let spek_opt = spektrogramm::SpektrogrammOptionen { fft_groesse: 2048, sprung: 256, ..spektrogramm::SpektrogrammOptionen::logarithmisch() };
        let spek = spektrogramm::berechnen(&auf.antwort.l[start..start + ir_spek_n], haupt_fs, &spek_opt);
        let spek_bytes = png::spektrogramm_png(
            &spek,
            &format!("{kandidat_name} · Impulsantwort-Spektrogramm"),
            &format!("fs={haupt_fs} Hz | Log 20 Hz-Nyquist | T20={}", e.breit.t20_s.map(|v| format!("{v:.2}s")).unwrap_or_else(|| "-".into())),
            &spek_opt,
        )?;
        std::fs::write(opt.aus.join("impuls_spektrogramm.png"), spek_bytes).map_err(|e| format!("impuls_spektrogramm.png: {e}"))?;
        bilder.push("impuls_spektrogramm.png".into());
        e
    };

    // Gate-Urteile zusammenstellen
    let gesamt_nan: usize = stabilitaet.iter().map(|s| s.nan_anzahl).sum();
    let gesamt_inf: usize = stabilitaet.iter().map(|s| s.inf_anzahl).sum();
    let gesamt_denorm: usize = stabilitaet.iter().map(|s| s.denormal_anzahl).sum();
    let stab_ok = gesamt_nan == 0 && gesamt_inf == 0 && gesamt_denorm == 0;

    let max_dc = dc_punkte.iter().map(|d| d.max_dc_dbfs).fold(DB_BODEN, f64::max);
    let dc_ok = max_dc < opt.dc_grenze_dbfs;

    let max_alias = hf_punkte.iter().map(|p| p.alias_db).fold(DB_BODEN, f64::max);
    let max_thdn = hf_punkte.iter().map(|p| p.thd_n_db).fold(DB_BODEN, f64::max);
    let alias_ok = max_alias <= opt.alias_grenze_db && opt.thdn_grenze_db.is_none_or(|g| max_thdn <= g);

    let zipper_ok = zipper_punkte.iter().all(|z| z.bestanden(opt.zipper_grenze_dbfs, opt.zipper_ueberhoehung_db));
    let max_zip_spitze = zipper_punkte.iter().map(|z| z.klick_spitze_dbfs()).fold(DB_BODEN, f64::max);
    let max_zip_ueberh = zipper_punkte.iter().map(|z| z.max_ueberhoehung_db()).fold(0.0f64, f64::max);

    let max_lat_abw = latenz_punkte.iter().map(|l| l.abweichung_samples).max().unwrap_or(0);
    let mut block_konsistent = true;
    for &fs in &opt.raten {
        let gruppe: Vec<&LatenzPunkt> = latenz_punkte.iter().filter(|l| l.abtastrate == fs).collect();
        if let Some(erste) = gruppe.first()
            && gruppe.iter().any(|g| g.latenz_gemeldet != erste.latenz_gemeldet || g.latenz_gemessen != erste.latenz_gemessen)
        {
            block_konsistent = false;
        }
    }
    let impuls_sichtbar = latenz_punkte.iter().all(|l| l.spitze_dbfs > -120.0);
    let latenz_ok = impuls_sichtbar && block_konsistent && max_lat_abw <= opt.latenz_toleranz_samples;

    let gates = vec![
        GateUrteil {
            id: "stabilitaet".into(),
            name: "Zero NaN / Inf / Denormals".into(),
            bestanden: stab_ok,
            messwert: format!("NaN={gesamt_nan}, Inf={gesamt_inf}, Denorm={gesamt_denorm}"),
            grenze: "0 / 0 / 0".into(),
            details: format!("{} Kombinationen (Raten × Blöcke), inkl. Stille- & EDC-Test", stabilitaet.len()),
        },
        GateUrteil {
            id: "dc_offset".into(),
            name: "DC-Offset".into(),
            bestanden: dc_ok,
            messwert: format!("{max_dc:.1} dBFS"),
            grenze: format!("< {:.1} dBFS", opt.dc_grenze_dbfs),
            details: "Sinus 997 Hz (−3 dBFS) & Rosa Rauschen (−6 dBFS), 1 s Einschwingen".into(),
        },
        GateUrteil {
            id: "aliasing_thdn".into(),
            name: "HF-Aliasing & THD+N (5–15 kHz)".into(),
            bestanden: alias_ok,
            messwert: format!("Alias {max_alias:.1} dB, THD+N {max_thdn:.1} dB"),
            grenze: match opt.thdn_grenze_db {
                Some(g) => format!("Alias <= {:.1} dB, THD+N <= {:.1} dB", opt.alias_grenze_db, g),
                None => format!("Alias <= {:.1} dB", opt.alias_grenze_db),
            },
            details: format!("{} HF-Messpunkte (max L/R) + sweep_spektrogramm.png", hf_punkte.len()),
        },
        GateUrteil {
            id: "zipper_noise".into(),
            name: "Zipper-Noise (Parameterfahrt)".into(),
            bestanden: zipper_ok,
            messwert: if zipper_punkte.is_empty() {
                "keine stetigen Parameter".into()
            } else {
                format!("Klick {max_zip_spitze:.1} dBFS, Überh. {max_zip_ueberh:+.1} dB")
            },
            grenze: format!("<= {:.1} dBFS oder Überh. <= {:.1} dB", opt.zipper_grenze_dbfs, opt.zipper_ueberhoehung_db),
            details: format!("{} Parameter geprüft (Block 128, L & R getrennt)", zipper_punkte.len()),
        },
        GateUrteil {
            id: "latenz_konsistenz".into(),
            name: "Latenz-/Phasen-Konsistenz".into(),
            bestanden: latenz_ok,
            messwert: format!("max Δ = {max_lat_abw} Samples (Block-konsistent: {})", if block_konsistent { "ja" } else { "NEIN" }),
            grenze: format!("<= {} Samples & blockgrößen-invariant", opt.latenz_toleranz_samples),
            details: format!("{} Impuls-Messungen (L & R) über Raten × Blockgrößen", latenz_punkte.len()),
        },
    ];

    let bestanden = gates.iter().all(|g| g.bestanden);
    let bericht = AbnahmeBericht {
        schema: crate::aufnahme::SCHEMA,
        kandidat_name,
        kandidat_spec: opt.kandidat.spec.clone(),
        bestanden,
        raten: opt.raten.clone(),
        bloecke: opt.bloecke.clone(),
        gates,
        stabilitaet,
        dc_offset: dc_punkte,
        hf_aliasing: hf_punkte,
        zipper: zipper_punkte,
        latenz: latenz_punkte,
        edc_t20_s: edc_erg.breit.t20_s,
        edc_t30_s: edc_erg.breit.t30_s,
        bilder,
    };

    let json = crate::ausgabe::json::text(&bericht)?;
    std::fs::write(opt.aus.join("abnahme.json"), json).map_err(|e| format!("abnahme.json: {e}"))?;
    std::fs::write(opt.aus.join("abnahme.md"), abnahme_md(&bericht, opt.zipper_grenze_dbfs, opt.zipper_ueberhoehung_db)).map_err(|e| format!("abnahme.md: {e}"))?;
    Ok(bericht)
}

/// Hilfsfunktion für CLI: lesbare Fehlermeldungen für gerissene Gates.
pub fn fehler_zusammenfassung(b: &AbnahmeBericht) -> Vec<String> {
    b.gates
        .iter()
        .filter(|g| !g.bestanden)
        .map(|g| format!("FAIL [{}] {}: gemessen {}, Grenze {}", g.id, g.name, g.messwert, g.grenze))
        .collect()
}

/// Slug aus einem Kandidaten-Spec für Standard-Ausgabeordner.
pub fn slug(spec: &str) -> String {
    let mut s: String = spec.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect();
    while s.contains("__") {
        s = s.replace("__", "_");
    }
    let s = s.trim_matches('_').to_string();
    if s.is_empty() { "kandidat".into() } else { s }
}

/// Prüft, ob ein Bericht auf Platte existiert und gültig gelesen werden kann.
pub fn lesen(ordner: &Path) -> Result<AbnahmeBericht, String> {
    let text = std::fs::read_to_string(ordner.join("abnahme.json")).map_err(|e| format!("abnahme.json: {e}"))?;
    crate::ausgabe::json::lesen(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abnahme_md_entschaerft_markdown_injektion() {
        let kanal_ok = zipper::ZipperKanal {
            hochpass_rest_rms_dbfs: -95.0,
            hochpass_rest_spitze_dbfs: -90.0,
            hochpass_basis_rms_dbfs: -97.0,
            hochpass_ueberhoehung_db: 2.0,
            block_grenz_rms_dbfs: -98.0,
            block_innen_rms_dbfs: -99.0,
            block_grenz_spitze_dbfs: -95.0,
            block_grenz_ueberhoehung_db: 1.0,
        };
        let bericht = AbnahmeBericht {
            schema: 1,
            kandidat_name: "Evil | Synth\n[click](javascript:alert(1)) <script>x</script>".into(),
            kandidat_spec: "spec` [pwn](javascript:1)\nnext".into(),
            bestanden: false,
            raten: vec![48_000],
            bloecke: vec![512],
            gates: vec![GateUrteil {
                id: "g1".into(),
                name: "Gate | A\nB".into(),
                bestanden: false,
                messwert: "1 | 2".into(),
                grenze: "< -80.0 dBFS".into(),
                details: "foo | bar\n[x](javascript:alert(1))".into(),
            }],
            stabilitaet: vec![],
            dc_offset: vec![],
            hf_aliasing: vec![],
            zipper: vec![zipper::ZipperErgebnis {
                param_id: 7,
                param_name: "Gain | Drive\n](javascript:alert(1))".into(),
                von_normiert: 0.1,
                bis_normiert: 0.9,
                abtastrate: 48_000,
                blockgroesse: 128,
                hochpass_rest_rms_dbfs: -95.0,
                hochpass_rest_spitze_dbfs: -90.0,
                hochpass_basis_rms_dbfs: -97.0,
                hochpass_ueberhoehung_db: 2.0,
                block_grenz_rms_dbfs: -98.0,
                block_innen_rms_dbfs: -99.0,
                block_grenz_spitze_dbfs: -95.0,
                block_grenz_ueberhoehung_db: 1.0,
                links: kanal_ok.clone(),
                rechts: kanal_ok,
                nan_oder_inf: 0,
            }],
            latenz: vec![],
            edc_t20_s: None,
            edc_t30_s: None,
            bilder: vec![
                "edc.png".into(),
                "evil](javascript:alert(1)).png".into(),
                "//evil.example/a.png".into(),
            ],
        };

        let md = abnahme_md(&bericht, -70.0, 10.0);

        // Überschrift und Kandidat-Zeile bleiben einzeilig und sicher eingezäunt.
        let zeilen: Vec<&str> = md.lines().collect();
        assert_eq!(
            zeilen[0],
            "# Abnahme-Gate: Evil \\| Synth \\[click\\](javascript:alert(1)) \\<script>x\\</script> — **NICHT BESTANDEN**"
        );
        assert!(zeilen.iter().any(|l| *l == "- Kandidat: ``spec` [pwn](javascript:1) next``"));

        // Außerhalb der eingezäunten Inline-Code-Zeile darf nirgends rohes `](javascript:`
        // (ohne vorangestelltes `\`) oder rohes `<script>` stehen.
        for zeile in &zeilen {
            if zeile.starts_with("- Kandidat: ``") {
                continue;
            }
            for (pos, _) in zeile.match_indices("](javascript:") {
                assert!(
                    pos > 0 && zeile.as_bytes()[pos - 1] == b'\\',
                    "Unentschärfte javascript:-Link-Injektion in Zeile: {zeile}"
                );
            }
            for (pos, _) in zeile.match_indices("<script>") {
                assert!(
                    pos > 0 && zeile.as_bytes()[pos - 1] == b'\\',
                    "Unentschärftes <script> in Zeile: {zeile}"
                );
            }
        }

        // Normale Grenzwerte und normale PNG-Pfade bleiben lesbar erhalten.
        assert!(md.contains("| < -80.0 dBFS |"));
        assert!(md.contains("![edc.png](edc.png)"));
        assert!(md.contains("![evil\\](javascript:alert(1)).png](evil%5D%28javascript%3Aalert%281%29%29.png)"));
        assert!(md.contains("![//evil.example/a.png](%2F%2Fevil.example/a.png)"));

        // Gate- und Zipper-Tabellenzeilen behalten trotz `|` und `\n` ihre Spaltenzahl.
        let gate_zeile = zeilen.iter().find(|l| l.starts_with("| Gate \\| A B |")).expect("Gate-Zeile fehlt");
        assert!(gate_zeile.contains("| 1 \\| 2 | < -80.0 dBFS | foo \\| bar \\[x\\](javascript:alert(1)) |"));
        let zipper_zeile = zeilen.iter().find(|l| l.starts_with("| Gain \\| Drive \\](javascript:alert(1)) (ID 7) |")).expect("Zipper-Zeile fehlt");
        assert!(zipper_zeile.ends_with("| PASS |"));
    }
}
