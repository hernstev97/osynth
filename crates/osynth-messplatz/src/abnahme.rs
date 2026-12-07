//! Zentrales Sammel-Gate `osynth-messplatz abnahme <geraet>`:
//! prüft ein eigenes OSYNTH-Gerät oder externes Plugin über mehrere Abtastraten (44,1 / 48 / 96 kHz)
//! und Blockgrößen (64 / 256 / 512) gegen harte, maschinenlesbare Assertions:
//! 1. **Stabilität:** Zero `NaN` / `Inf` / Denormals (inkl. Stille-Test, Impuls-Abklingen, Rosa Rauschen, 0-dBFS-Burst)
//! 2. **DC-Offset:** `< −80 dBFS` (bei mittelwertfreiem Sinus und Rosa Rauschen)
//! 3. **Aliasing / THD+N:** Hochfrequenz-Sinus (`5–15 kHz`) + Sweep-Spektrogramm-PNG
//! 4. **Zipper-Noise:** Automatisierte Parameterfahrt über Hauptparameter + Spektrogramm-PNG
//! 5. **Latenz-/Phasen-Konsistenz:** gemeldete Latenz vs. gemessene Impuls-Spitze über alle Raten & Blockgrößen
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

/// Wählt sinnvolle stetige Hauptparameter für den Zipper-Noise-Check aus.
fn sweep_parameter_waehlen(spec: &str, alle: &[Parameter], vorgabe: &[String]) -> Vec<Parameter> {
    if !vorgabe.is_empty() {
        let mut gewaehlt = Vec::new();
        for w in vorgabe {
            if let Ok(id) = w.trim().parse::<u32>() {
                if let Some(p) = alle.iter().find(|p| p.id == id) {
                    gewaehlt.push(p.clone());
                    continue;
                }
            }
            let klein = w.trim().to_lowercase();
            if let Some(p) = alle.iter().find(|p| p.name.to_lowercase() == klein || p.name.to_lowercase().contains(&klein)) {
                gewaehlt.push(p.clone());
            }
        }
        return gewaehlt;
    }

    let stetig: Vec<&Parameter> = alle.iter().filter(|p| p.stufen == 0).collect();
    if stetig.is_empty() {
        return Vec::new();
    }

    // Bevorzugte Parameter-Namen je Gerätetyp (robust gegen kleine Schreibvarianten)
    let bevorzugte: &[&str] = if spec.starts_with("eigen:clipper") {
        &["eingang", "ausgang", "weichheit", "decke"]
    } else if spec.starts_with("eigen:raumhall") || spec.starts_with("eigen:reverb") {
        &["mix", "dämpfung", "ausgang", "daempfung"]
    } else if spec.starts_with("eigen:kompressor") {
        &["mix", "ausgang", "schwelle", "eingang"]
    } else if spec.starts_with("eigen:limiter") {
        &["verstärkung", "deckel", "lookahead"]
    } else if spec.starts_with("eigen:kanal-eq") {
        &["ausgang", "gain-skalierung", "balance"]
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
        if let Some(p) = stetig.iter().find(|p| {
            let n = p.name.to_lowercase();
            (n == *schluessel || n.contains(schluessel)) && !gewaehlt.iter().any(|g| g.id == p.id)
        }) {
            gewaehlt.push((*p).clone());
        }
    }
    if gewaehlt.is_empty() {
        for p in stetig.into_iter().take(3) {
            gewaehlt.push(p.clone());
        }
    }
    gewaehlt
}

fn sichere_sweep_grenzen(p: &Parameter) -> (f64, f64) {
    // Bei Mix/Dämpfung/Weichheit 0,15 → 0,85; bei Gain-Reglern mit Standard ~0,5 moderat um den Standard
    let name = p.name.to_lowercase();
    if name.contains("ausgang") || name.contains("eingang") || name.contains("makeup") || name.contains("gain") || name.contains("verstärkung") {
        let lo = (p.standard - 0.25).clamp(0.1, 0.7);
        let hi = (p.standard + 0.25).clamp(lo + 0.2, 0.9);
        (lo, hi)
    } else {
        (0.15, 0.85)
    }
}

fn phase_bei_1k(h: &[f64], fs: f64, latenz: usize) -> f64 {
    let n = h.len().next_power_of_two().max(1024);
    let mut buf: Vec<rustfft::num_complex::Complex<f64>> = h.iter().map(|&v| rustfft::num_complex::Complex::new(v, 0.0)).collect();
    buf.resize(n, rustfft::num_complex::Complex::new(0.0, 0.0));
    rustfft::FftPlanner::<f64>::new().plan_fft_forward(n).process(&mut buf);
    let k = ((1000.0 * n as f64 / fs).round() as usize).clamp(1, n / 2 - 1);
    let rest = (k as u64 * latenz as u64) % n as u64;
    let winkel = 2.0 * PI * rest as f64 / n as f64;
    let gedreht = buf[k] * rustfft::num_complex::Complex::new(winkel.cos(), winkel.sin());
    crate::wickeln(gedreht.im.atan2(gedreht.re).to_degrees())
}

fn abnahme_md(b: &AbnahmeBericht) -> String {
    let mut s = String::new();
    let status = if b.bestanden { "BESTANDEN" } else { "NICHT BESTANDEN" };
    let _ = writeln!(s, "# Abnahme-Gate: {} — **{status}**\n", b.kandidat_name);
    let _ = writeln!(s, "- Kandidat: `{}`", b.kandidat_spec);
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
        let _ = writeln!(s, "| {} | {} | {} | {} | {} |", g.name, u, g.messwert, g.grenze, g.details);
    }

    s.push_str("\n## Stabilität & Latenz je Abtastrate und Blockgröße\n\n| Abtastrate | Block | NaN/Inf/Denorm | Stille-Spitze | Latenz gemeldet | Latenz gemessen | Abweichung |\n|---:|---:|---:|---:|---:|---:|---:|\n");
    for (st, la) in b.stabilitaet.iter().zip(&b.latenz) {
        let _ = writeln!(
            s,
            "| {} Hz | {} | {}/{}/{} | {:.1} dBFS | {} | {} | {} Samples |",
            st.abtastrate, st.blockgroesse, st.nan_anzahl, st.inf_anzahl, st.denormal_anzahl, st.stille_spitze_dbfs, la.latenz_gemeldet, la.latenz_gemessen, la.abweichung_samples
        );
    }

    s.push_str("\n## DC-Offset\n\n| Abtastrate | Sinus 997 Hz | Rosa Rauschen | Maximum |\n|---:|---:|---:|---:|\n");
    for d in &b.dc_offset {
        let _ = writeln!(s, "| {} Hz | {:.1} dBFS | {:.1} dBFS | {:.1} dBFS |", d.abtastrate, d.sinus_dc_dbfs, d.rosa_dc_dbfs, d.max_dc_dbfs);
    }

    s.push_str("\n## Hochfrequenz-Aliasing & THD+N (5–15 kHz, −6 dBFS)\n\n| Abtastrate | Frequenz | Grundton | THD | THD+N | Alias-Summe |\n|---:|---:|---:|---:|---:|---:|\n");
    for t in &b.hf_aliasing {
        let _ = writeln!(s, "| {} Hz | {:.0} Hz | {:.2} dBFS | {:.1} dB | {:.1} dB | {:.1} dB |", t.abtastrate, t.frequenz_hz, t.grundton_dbfs, t.thd_db, t.thd_n_db, t.alias_db);
    }

    if !b.zipper.is_empty() {
        s.push_str("\n## Zipper-Noise (Parameterfahrten)\n\n| Parameter | Bereich | Block | HP-Rest RMS | Blockgrenze Spitze | Überhöhung | Urteil |\n|---|---|---:|---:|---:|---:|---|\n");
        for z in &b.zipper {
            let _ = writeln!(
                s,
                "| {} (ID {}) | {:.2} → {:.2} | {} | {:.1} dBFS | {:.1} dBFS | {:+.1} dB | {} |",
                z.param_name,
                z.param_id,
                z.von_normiert,
                z.bis_normiert,
                z.blockgroesse,
                z.hochpass_rest_rms_dbfs,
                z.block_grenz_spitze_dbfs,
                z.block_grenz_ueberhoehung_db,
                if z.nan_oder_inf == 0 { "OK" } else { "NaN/Inf" }
            );
        }
    }

    if !b.bilder.is_empty() {
        s.push_str("\n## Visuelle Diagnostik (PNG)\n\n");
        for bild in &b.bilder {
            let _ = writeln!(s, "![{bild}]({bild})\n");
        }
    }
    s
}

/// Führt alle Abnahme-Gates aus und schreibt JSON, Markdown und PNGs nach `opt.aus`.
pub fn laufen(opt: &AbnahmeOptionen) -> Result<AbnahmeBericht, String> {
    let angabe = opt.kandidat.clone();
    laufen_mit_fabrik(opt, move |fs, block| messreihe::kandidat_oeffnen(&angabe, fs, block))
}

/// Wie [`laufen`], mit eigener Kandidaten-Fabrik (z. B. für synthetische Fehlertests).
pub fn laufen_mit_fabrik<F>(opt: &AbnahmeOptionen, mut oeffnen: F) -> Result<AbnahmeBericht, String>
where
    F: FnMut(u32, usize) -> Result<Box<dyn Kandidat>, String>,
{
    if opt.raten.is_empty() || opt.bloecke.is_empty() {
        return Err("abnahme: mindestens eine Abtastrate und eine Blockgröße erforderlich".into());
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
        let mut gemeldet_je_block = Vec::new();
        let mut gemessen_je_block = Vec::new();

        for &block in &opt.bloecke {
            let mut k: Box<dyn Kandidat> = oeffnen(fs, block)?;
            if kandidat_name.is_empty() {
                kandidat_name = k.info().name;
            }

            // (a) Stille-Test
            k.neu_starten()?;
            let stille_n = (fs as usize / 5).max(block * 2);
            let aus_stille = k.rechnen(&Stereo::stille(stille_n))?;
            let (n1, i1, d1, stille_spitze) = zaehle_zahlenfehler(&aus_stille);

            // (b) Impuls + Abklingen (deckt Denormals in Filtern/Hall und Latenz in einem ab)
            k.neu_starten()?;
            let lat_gemeldet = k.latenz();
            let vorlauf = 256usize.max(block);
            let ir_laenge = (fs as usize / 4).max(2048);
            let mut imp = vec![0.0f32; vorlauf + ir_laenge + lat_gemeldet as usize];
            imp[vorlauf] = 0.5;
            let aus_imp = k.rechnen(&Stereo::doppelt(imp))?;
            let (n2, i2, d2, imp_spitze_max) = zaehle_zahlenfehler(&aus_imp);

            // Gemessene Impuls-Spitze ab `vorlauf`
            let such = &aus_imp.l[vorlauf..];
            let (mut sp_idx, mut sp_amp) = (0usize, 0.0f64);
            for (idx, &v) in such.iter().enumerate() {
                let a = if v.is_finite() { (v as f64).abs() } else { 0.0 };
                if a > sp_amp {
                    sp_amp = a;
                    sp_idx = idx;
                }
            }
            let h_lat: Vec<f64> = such.iter().take(ir_laenge.min(8192)).map(|&v| v as f64 / 0.5).collect();
            let ph_1k = if sp_amp > 0.0 { phase_bei_1k(&h_lat, fs as f64, lat_gemeldet as usize) } else { 0.0 };
            let abw = (sp_idx as i64 - lat_gemeldet as i64).unsigned_abs() as u32;
            gemeldet_je_block.push(lat_gemeldet);
            gemessen_je_block.push(sp_idx as u32);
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
            let rosa = signal::rosa_rauschen_stereo(fs, (fs as usize / 4).max(block * 4), -6.0, 13);
            let aus_rosa = k.rechnen(&rosa)?;
            let (n3, i3, d3, rosa_spitze) = zaehle_zahlenfehler(&aus_rosa);

            let burst_n = (fs as usize / 8).max(block * 2);
            let mut burst: Vec<f32> = (0..burst_n).map(|n| (2.0 * PI * 997.0 * n as f64 / fs as f64).sin() as f32).collect();
            burst.resize(burst_n * 2, 0.0);
            let aus_burst = k.rechnen(&Stereo::doppelt(burst))?;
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

        // DC-Offset am kohärenten 997-Hz-Sinus (−3 dBFS) und am mittelwertfreien Rosa Rauschen (−6 dBFS)
        let dc_plan = messung::plan_ton_frei(fs, &[997.0], &[-3.0], 16_384, 16_384.0 / fs as f64);
        let dc_auf = messung::aufnehmen(k.as_mut(), "dc_sinus", dc_plan.clone(), None)?;
        let crate::aufnahme::Plan::Ton { fenster, segmente } = &dc_plan else { unreachable!() };
        let t_l = harmonische::ton(&dc_auf.antwort.l, *fenster, &segmente[0], fs as f64, dc_auf.fall.latenz_gemeldet as usize);
        let t_r = harmonische::ton(&dc_auf.antwort.r, *fenster, &segmente[0], fs as f64, dc_auf.fall.latenz_gemeldet as usize);
        let sinus_dc = t_l.dc_dbfs.max(t_r.dc_dbfs);

        k.neu_starten()?;
        let lat = k.latenz() as usize;
        // Antisymmetrisches Rosa Rauschen `[+r, −r]` mit sanfter Ein-/Ausblendung und Nachlauf:
        // * Für jedes lineare System gilt exakt Σ y = H(0)·Σ x = 0.
        // * Für jede punktsymmetrische Nichtlinearität f(−x) = −f(x) (Clipper, symmetrisches tanh)
        //   heben sich die beiden Hälften statistisch exakt auf (kein falsch-positiver DC durch
        //   endliche Stichproben-Schiefe!).
        // * Jede asymmetrische Stufe (z. B. x + a·x² ohne DC-Blocker) behält ihren vollen echten DC-Offset.
        let halb_n = (fs as usize / 4).max(8_192);
        let blende = (fs as usize / 100).min(halb_n / 8);
        let nachlauf = (fs as usize / 4).max(4096) + lat;
        let aktiv_n = 2 * halb_n;
        let fenstern_antisym = |roh: Vec<f32>| -> Vec<f32> {
            let mut h: Vec<f64> = roh.into_iter().map(|s| s as f64).collect();
            for i in 0..blende {
                let w = 0.5 * (1.0 - (PI * i as f64 / blende as f64).cos());
                h[i] *= w;
                let j = h.len() - 1 - i;
                h[j] *= w;
            }
            let mittel = h.iter().sum::<f64>() / h.len() as f64;
            for s in &mut h {
                *s -= mittel;
            }
            let mut out = Vec::with_capacity(aktiv_n + nachlauf);
            out.extend(h.iter().map(|&s| s as f32));
            out.extend(h.iter().map(|&s| (-s) as f32));
            out.resize(aktiv_n + nachlauf, 0.0);
            out
        };
        let rosa_roh = signal::rosa_rauschen_stereo(fs, halb_n, -6.0, 29);
        let rosa_dc_ein = Stereo { l: fenstern_antisym(rosa_roh.l), r: fenstern_antisym(rosa_roh.r) };
        let rosa_dc_aus = k.rechnen(&rosa_dc_ein)?;
        let dc_ueber_aktiv = |s: &[f32]| -> f64 {
            let summe: f64 = s.iter().map(|v| if v.is_finite() { *v as f64 } else { 0.0 }).sum();
            let mittel = (summe / aktiv_n as f64).abs();
            if mittel > 0.0 { db(mittel) } else { DB_BODEN }
        };
        let rosa_dc = dc_ueber_aktiv(&rosa_dc_aus.l).max(dc_ueber_aktiv(&rosa_dc_aus.r));
        dc_punkte.push(DcPunkt { abtastrate: fs, sinus_dc_dbfs: sinus_dc, rosa_dc_dbfs: rosa_dc, max_dc_dbfs: sinus_dc.max(rosa_dc) });

        // HF-Aliasing / THD+N bei 5 kHz, 10 kHz, 15 kHz (−6 dBFS)
        let hf_freqs: Vec<f64> = [5000.0, 10_000.0, 15_000.0].into_iter().filter(|&f| f < 0.45 * fs as f64).collect();
        let hf_plan = messung::plan_ton_frei(fs, &hf_freqs, &[-6.0], 16_384, 16_384.0 / fs as f64);
        let hf_auf = messung::aufnehmen(k.as_mut(), "hf_alias", hf_plan.clone(), None)?;
        let crate::aufnahme::Plan::Ton { fenster: hf_m, segmente: hf_segs } = &hf_plan else { unreachable!() };
        for seg in hf_segs {
            let ton = harmonische::ton(&hf_auf.antwort.l, *hf_m, seg, fs as f64, hf_auf.fall.latenz_gemeldet as usize);
            hf_punkte.push(HfTonPunkt {
                abtastrate: fs,
                frequenz_hz: ton.frequenz_hz,
                grundton_dbfs: ton.grundton_dbfs,
                thd_db: ton.thd_db,
                thd_n_db: ton.thd_n_db,
                alias_db: ton.alias_db,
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
        let sweep_aus = k.rechnen(&Stereo::doppelt(sweep_ein))?;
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
            // Frische Instanz mit Grundeinstellung für jeden Parameter-Sweep
            let mut kz = oeffnen(haupt_fs, 128)?;
            let (erg, stereo) = zipper::messen(kz.as_mut(), &zplan)?;
            let ersetzen = schlimmste_spur.as_ref().is_none_or(|(alt, _)| erg.block_grenz_spitze_dbfs > alt.block_grenz_spitze_dbfs);
            if ersetzen {
                schlimmste_spur = Some((erg.clone(), stereo));
            }
            zipper_punkte.push(erg);
        }

        if let Some((ref z, ref stereo)) = schlimmste_spur {
            let spek_opt = spektrogramm::SpektrogrammOptionen { fft_groesse: 1024, sprung: 128, ..spektrogramm::SpektrogrammOptionen::logarithmisch() };
            let spek = spektrogramm::berechnen(&stereo.l, haupt_fs, &spek_opt);
            let untertitel = format!(
                "Param '{}' ({:.2}->{:.2}) | Block={} | Grenz-Spitze={:.1} dBFS | Ueberh={:+.1} dB",
                z.param_name, z.von_normiert, z.bis_normiert, z.blockgroesse, z.block_grenz_spitze_dbfs, z.block_grenz_ueberhoehung_db
            );
            let bytes = png::spektrogramm_png(&spek, &format!("{kandidat_name} · Parameter-Sweep (Zipper)"), &untertitel, &spek_opt)?;
            std::fs::write(opt.aus.join("zipper_spektrogramm.png"), bytes).map_err(|e| format!("zipper_spektrogramm.png: {e}"))?;
            bilder.push("zipper_spektrogramm.png".into());
        }
    }

    // EDC / RT60 & Impulsantwort-Spektrogramm bei Haupt-Abtastrate
    let edc_erg: Edc = {
        let mut k = oeffnen(haupt_fs, 512)?;
        let laenge = (opt.edc_laenge_s * haupt_fs as f64).round().max(4096.0) as usize;
        let vorlauf = haupt_fs as usize / 20;
        let plan = crate::aufnahme::Plan::Edc { vorlauf, hoehe: 0.5, laenge };
        let auf = messung::aufnehmen(k.as_mut(), "abnahme_edc", plan, None)?;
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
    let max_zip_spitze = zipper_punkte.iter().map(|z| z.block_grenz_spitze_dbfs).fold(DB_BODEN, f64::max);
    let max_zip_ueberh = zipper_punkte.iter().map(|z| z.block_grenz_ueberhoehung_db).fold(0.0f64, f64::max);

    let max_lat_abw = latenz_punkte.iter().map(|l| l.abweichung_samples).max().unwrap_or(0);
    let mut block_konsistent = true;
    for &fs in &opt.raten {
        let gruppe: Vec<&LatenzPunkt> = latenz_punkte.iter().filter(|l| l.abtastrate == fs).collect();
        if let Some(erste) = gruppe.first() {
            if gruppe.iter().any(|g| g.latenz_gemeldet != erste.latenz_gemeldet || g.latenz_gemessen != erste.latenz_gemessen) {
                block_konsistent = false;
            }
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
            details: format!("{} Kombinationen (Raten × Blöcke), inkl. Stille-Test", stabilitaet.len()),
        },
        GateUrteil {
            id: "dc_offset".into(),
            name: "DC-Offset".into(),
            bestanden: dc_ok,
            messwert: format!("{max_dc:.1} dBFS"),
            grenze: format!("< {:.1} dBFS", opt.dc_grenze_dbfs),
            details: "Sinus 997 Hz (−3 dBFS) & Rosa Rauschen (−6 dBFS)".into(),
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
            details: format!("{} HF-Messpunkte + sweep_spektrogramm.png", hf_punkte.len()),
        },
        GateUrteil {
            id: "zipper_noise".into(),
            name: "Zipper-Noise (Parameterfahrt)".into(),
            bestanden: zipper_ok,
            messwert: if zipper_punkte.is_empty() {
                "keine stetigen Parameter".into()
            } else {
                format!("Grenz-Spitze {max_zip_spitze:.1} dBFS, Überh. {max_zip_ueberh:+.1} dB")
            },
            grenze: format!("<= {:.1} dBFS oder Überh. <= {:.1} dB", opt.zipper_grenze_dbfs, opt.zipper_ueberhoehung_db),
            details: format!("{} Parameter geprüft (Block 128)", zipper_punkte.len()),
        },
        GateUrteil {
            id: "latenz_konsistenz".into(),
            name: "Latenz-/Phasen-Konsistenz".into(),
            bestanden: latenz_ok,
            messwert: format!("max Δ = {max_lat_abw} Samples (Block-konsistent: {})", if block_konsistent { "ja" } else { "NEIN" }),
            grenze: format!("<= {} Samples & blockgrößen-invariant", opt.latenz_toleranz_samples),
            details: format!("{} Impuls-Messungen über Raten × Blockgrößen", latenz_punkte.len()),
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
    std::fs::write(opt.aus.join("abnahme.md"), abnahme_md(&bericht)).map_err(|e| format!("abnahme.md: {e}"))?;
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
