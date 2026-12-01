//! Messprogramm für den Kompressor (OSY-58): rechnet offline und legt Zahlen als CSV und JSON
//! unter `docs/messungen/geraete/kompressor/` ab. Die Bilder zeichnet
//! `tools/geraete_kurven_kompressor.py`.
//!
//! Aufruf (vom Repo-Wurzelverzeichnis):
//! `cargo run --release -p osynth-geraete --example messung_kompressor`
//!
//! Es wird nichts abgespielt.
#[path = "../tests/kompressor_hilfe/mod.rs"]
mod hilfe;

use hilfe::*;
use osynth_geraete::bausteine::denormal::Schutz;
use osynth_geraete::bausteine::ueberabtastung::laufzeit_rundweg_8x;
use osynth_geraete::kompressor::{Schaltung, auto_gain_db, kennlinie_db, regler_verfuegbar};
use osynth_geraete::messung::{Json, zipper_db};
use osynth_modell::*;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::Instant;

const TYPEN: [&str; 7] = ["digital", "studio_vca", "studio_fet", "klassik_vca", "bus_vca", "vintage_fet", "opto"];

fn kurz(t: KompTyp) -> &'static str {
    TYPEN[t as usize]
}

struct Ablage {
    ordner: PathBuf,
    json: Json,
}

impl Ablage {
    fn csv(&self, name: &str, kopf: &str, zeilen: &[String]) {
        let mut text = String::from(kopf);
        text.push('\n');
        for z in zeilen {
            text.push_str(z);
            text.push('\n');
        }
        std::fs::write(self.ordner.join(name), text).expect("CSV schreiben");
        println!("  {name}: {} Zeilen", zeilen.len());
    }

    fn zahl(&mut self, name: &str, wert: f64) {
        self.json.dazu(name, if wert.is_finite() { Json::Zahl((wert * 1.0e4).round() / 1.0e4) } else { Json::Null });
    }

    fn text(&mut self, name: &str, wert: &str) {
        self.json.dazu(name, wert.into());
    }

    fn json_schreiben(&self) {
        self.json.schreiben(&self.ordner.join("ergebnisse.json")).expect("JSON schreiben");
    }
}

fn main() {
    let ordner = std::env::args().nth(1).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("docs/messungen/geraete/kompressor"));
    std::fs::create_dir_all(&ordner).expect("Ordner anlegen");
    let mut a = Ablage { ordner, json: Json::Objekt(Vec::new()) };
    a.text("abtastrate", "48000");
    println!("Messung Kompressor → {}", a.ordner.display());
    kennlinie(&mut a);
    zeiten(&mut a);
    nulltest(&mut a);
    klirr_je_typ(&mut a);
    aliasing(&mut a);
    auto_gain(&mut a);
    auto_release(&mut a);
    limiter(&mut a);
    verzerrung(&mut a);
    mix(&mut a);
    sidechain(&mut a);
    fahrten(&mut a);
    denormal(&mut a);
    latenz(&mut a);
    leistung(&mut a);
    a.json_schreiben();
    println!("fertig");
}

// --- statische Kennlinie ---------------------------------------------------

fn kennlinie(a: &mut Ablage) {
    println!("Kennlinie");
    let mut zeilen = Vec::new();
    let mut groesste: f64 = 0.0;
    for typ in KompTyp::ALLE {
        for (fall, schwelle, ratio, knee) in [("standard", -30.0, 4.0, 0.3), ("hart", -20.0, 8.0, 0.0), ("weich", -30.0, 2.0, 1.0), ("grenze", -50.0, 30.0, 0.0)] {
            let mut e = einstellung(typ);
            (e.schwelle_db, e.ratio, e.knee, e.attack_ms, e.release_ms) = (schwelle, ratio, knee, 5.0, 200.0);
            let mut pegel = -60.0;
            while pegel <= 0.01 {
                let ist = kennlinie_messen(&e, pegel);
                let soll = pegel - (detektor_pegel(&e, pegel) - kennlinie_db(&e, detektor_pegel(&e, pegel)));
                groesste = groesste.max((ist - soll).abs());
                zeilen.push(format!("{},{fall},{pegel:.1},{soll:.4},{ist:.4}", kurz(typ)));
                pegel += if fall == "standard" { 2.0 } else { 4.0 };
            }
        }
    }
    a.csv("kennlinie.csv", "typ,fall,ein_db,soll_db,ist_db", &zeilen);
    // Reduktionsgrenzen: tiefste Schwelle, 30:1, Eingangspegel +30 dB, Ton −10 dBFS (also
    // 20 dB über Vollaussteuerung am Detektor); beim Studio-VCA zusätzlich 1,3:1
    let mut zeilen = Vec::new();
    for typ in KompTyp::ALLE {
        for ratio in [30.0, 1.3] {
            let mut e = einstellung(typ);
            (e.schwelle_db, e.ratio, e.knee, e.eingang_db, e.release_ms) = (-50.0, ratio, 0.0, 30.0, 200.0);
            let minderung = 20.0 - kennlinie_messen(&e, -10.0);
            zeilen.push(format!("{},{ratio},{:.3},{minderung:.3}", kurz(typ), Schaltung::von(typ).grenze_db(ratio)));
        }
    }
    a.csv("reduktionsgrenze.csv", "typ,ratio,grenze_db,gemessen_db", &zeilen);
    a.zahl("kennlinie_groesste_abweichung_db", groesste);
}

// --- Attack und Release ----------------------------------------------------

fn zeiten(a: &mut Ablage) {
    println!("Zeiten");
    let mut zeilen = Vec::new();
    let mut verlauf = Vec::new();
    for typ in KompTyp::ALLE {
        for (ratio, name) in [(4.0, "4"), (20.0, "20")] {
            for sprung in [10.0, 20.0, 30.0] {
                let mut e = einstellung(typ);
                (e.schwelle_db, e.ratio, e.knee, e.attack_ms, e.release_ms) = (-40.0, ratio, 0.0, 10.0, 100.0);
                let s = sprung_messen(&e, -60.0, -40.0 + sprung, 1.5, 3.0);
                zeilen.push(format!(
                    "{},{name},{sprung},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3}",
                    kurz(typ),
                    s.gr_ende,
                    s.attack_63,
                    s.attack_10_90,
                    s.release_63,
                    s.release_90_10,
                    s.gr_max - s.gr_ende
                ));
                if sprung == 20.0 && ratio == 4.0 {
                    a.zahl(&format!("attack63_ms_{}", kurz(typ)), s.attack_63);
                    a.zahl(&format!("release63_ms_{}", kurz(typ)), s.release_63);
                    // Verlauf: Attack fein, Release grob
                    for (i, g) in s.gr.iter().enumerate() {
                        let t = (i as f64 - s.hoch as f64) / SR * 1000.0;
                        let fein = (-5.0..60.0).contains(&t) || (t - 1500.0 > -5.0 && t - 1500.0 < 60.0);
                        if t > -20.0 && t < 2500.0 && (fein && i % 4 == 0 || i % 96 == 0) {
                            verlauf.push(format!("{},{t:.3},{g:.4}", kurz(typ)));
                        }
                    }
                }
            }
        }
    }
    a.csv("zeiten.csv", "typ,ratio,sprung_db,gr_db,attack63_ms,attack1090_ms,release63_ms,release9010_ms,ueberschwingen_db", &zeilen);
    a.csv("sprung.csv", "typ,t_ms,gr_db", &verlauf);

    // Digital: Nennwert gegen Messwert über den Reglerweg
    let mut zeilen = Vec::new();
    for (att, rel) in [(1.0, 20.0), (5.0, 50.0), (10.0, 100.0), (20.0, 200.0), (50.0, 500.0), (100.0, 1000.0), (200.0, 2000.0)] {
        let mut e = einstellung(KompTyp::Digital);
        (e.schwelle_db, e.ratio, e.knee, e.attack_ms, e.release_ms) = (-40.0, 4.0, 0.0, att, rel);
        let s = sprung_messen(&e, -60.0, -20.0, (att * 12.0 / 1000.0f64).max(0.5), (rel * 8.0 / 1000.0f64).max(0.5));
        zeilen.push(format!("{att},{rel},{:.3},{:.3},{:.3},{:.3}", s.attack_63, s.attack_10_90, s.release_63, s.release_90_10));
    }
    a.csv("zeiten_digital.csv", "attack_ms,release_ms,attack63_ms,attack1090_ms,release63_ms,release9010_ms", &zeilen);

    // Klassik-VCA: Zeiten nur aus dem Pegelsprung (Vergleich mit dem Handbuch der Hardware)
    // Beide Pegel liegen über dem Knie (Schwelle −50 dB, unterer Pegel −40 dB RMS), damit die
    // Pegelminderung dem Detektorpegel geradlinig folgt wie beim harten Knie der Hardware.
    let mut e = einstellung(KompTyp::KlassikVca);
    (e.schwelle_db, e.ratio) = (-50.0, 30.0);
    for sprung in [10.0, 20.0, 30.0] {
        let s = sprung_messen(&e, -37.0, -37.0 + sprung, 1.0, 1.5);
        a.zahl(&format!("klassik_attack63_ms_sprung_{sprung}"), s.attack_63);
        // Release gegen Stille (wie im Handbuch der Hardware: Rate in dB/s)
        let s = sprung_messen(&e, -100.0, -37.0 + sprung, 1.0, 1.5);
        // Release-Rate des Detektors aus dem Abfall der Pegelminderung zwischen 80 % und 20 %
        // des Sprungs (geteilt durch die Steigung 1 − 1/R der Kennlinie)
        let unten = s.gr[s.gr.len() - 100];
        let (g1, g2) = (unten + 0.8 * (s.gr_ende - unten), unten + 0.2 * (s.gr_ende - unten));
        let (i1, i2) = (erreicht(&s.gr, s.runter + 96, g1, false).unwrap(), erreicht(&s.gr, s.runter + 96, g2, false).unwrap());
        a.zahl(&format!("klassik_release_db_je_s_sprung_{sprung}"), (g1 - g2) / ((i2 - i1) as f64 / SR) / Schaltung::von(KompTyp::KlassikVca).steigung(30.0));
    }
}

// --- Null-Test -------------------------------------------------------------

fn nulltest(a: &mut Ablage) {
    println!("Null-Test");
    let x = musik(4 * N, -1.0);
    let mut zeilen = Vec::new();
    let mut alle = true;
    for typ in KompTyp::ALLE {
        for fall in ["ratio_1", "ratio_1_mix_50", "ratio_1_limiter_an", "unter_der_schwelle", "ratio_1_rms"] {
            let mut e = einstellung(typ);
            let mut signal = x.clone();
            match fall {
                "ratio_1" => e.ratio = 1.0,
                "ratio_1_mix_50" => (e.ratio, e.mix) = (1.0, 0.5),
                "ratio_1_limiter_an" => {
                    (e.ratio, e.limiter, e.limiter_schwelle_db) = (1.0, true, 0.0);
                    signal.iter_mut().for_each(|v| *v *= 0.8);
                }
                "unter_der_schwelle" => {
                    (e.ratio, e.schwelle_db, e.knee) = (8.0, -10.0, 0.2);
                    signal.iter_mut().for_each(|v| *v *= 0.05);
                }
                _ => (e.ratio, e.messart) = (1.0, Messart::Rms),
            }
            let y = Pruefling::neu(&e).lauf(&signal);
            let rest = rest_db(&signal, &y);
            alle &= rest.is_none();
            zeilen.push(format!("{},{fall},{},{}", kurz(typ), rest.is_none(), rest.map(|r| format!("{r:.1}")).unwrap_or_else(|| "-inf".into())));
        }
    }
    a.csv("nulltest.csv", "typ,fall,bitgleich,rest_dbfs", &zeilen);
    a.text("nulltest_alle_bitgleich", if alle { "ja" } else { "nein" });
}

// --- Klirr und Spektrum je Typ ----------------------------------------------

fn klirr_zeile(typ: KompTyp, fall: &str, hz: f64, gr: f64, k: &Klirr) -> String {
    let h: Vec<String> = (2..=7).map(|o| format!("{:.1}", k.h_db(o).max(-200.0))).collect();
    format!("{},{fall},{hz:.0},{gr:.2},{:.1},{},{:.1}", kurz(typ), k.thd_db().max(-200.0), h.join(","), k.fremd_db().max(-200.0))
}

fn klirr_je_typ(a: &mut Ablage) {
    println!("Klirr");
    let mut zeilen = Vec::new();
    let mut spektren = Vec::new();
    for typ in KompTyp::ALLE {
        // definierte Reduktion: 1 kHz bzw. 100 Hz, statisch 3, 10 und 20 dB
        for gr in [3.0, 10.0, 20.0] {
            for hz in [100.0, 1000.0] {
                let mut e = einstellung(typ);
                (e.schwelle_db, e.ratio, e.knee, e.attack_ms, e.release_ms) = (-36.0, 8.0, 0.2, 10.0, 100.0);
                let pegel = pegel_fuer_minderung(&e, gr);
                let k = klirr_messen(&e, hz, pegel);
                zeilen.push(klirr_zeile(typ, &format!("gr_{gr:.0}_db"), hz, pegel - db(k.grund), &k));
                if gr == 10.0 {
                    a.zahl(&format!("thd_db_{hz:.0}hz_10db_{}", kurz(typ)), k.thd_db().max(-200.0));
                    a.zahl(&format!("h3_db_{hz:.0}hz_10db_{}", kurz(typ)), k.h_db(3).max(-200.0));
                    a.zahl(&format!("fremd_db_{hz:.0}hz_10db_{}", kurz(typ)), k.fremd_db().max(-200.0));
                }
                if gr == 10.0 && hz == 1000.0 {
                    let kk = linie_bei(hz);
                    let x = sinus(linie_hz(kk), pegel, 4 * N);
                    let y = Pruefling::neu(&e).lauf(&x);
                    let s = spektrum(&y[3 * N..]);
                    for (i, v) in s.iter().enumerate() {
                        let d = db(*v / s[kk]);
                        if d > -150.0 && i > 0 {
                            spektren.push(format!("{},{:.2},{d:.2}", kurz(typ), i as f64 * SR / N as f64));
                        }
                    }
                }
            }
        }
        // Bedingungen der veröffentlichten Messung am Vorbild (Hallum): 40 Hz bei −12 dB
        for (fall, schwelle, ratio, att, rel) in [("40hz_leicht_a0_r5", -20.0, 2.0, 0.0, 5.0), ("40hz_leicht_a0_r1000", -20.0, 2.0, 0.0, 1000.0), ("40hz_leicht_a50_r1000", -20.0, 2.0, 50.0, 1000.0), ("40hz_extrem", -50.0, 30.0, 0.0, 5.0)] {
            let mut e = einstellung(typ);
            (e.schwelle_db, e.ratio, e.attack_ms, e.release_ms) = (schwelle, ratio, att, rel);
            let k = klirr_messen(&e, 40.0, -12.0);
            zeilen.push(klirr_zeile(typ, fall, 40.0, -12.0 - db(k.grund), &k));
            a.zahl(&format!("thd_db_{fall}_{}", kurz(typ)), k.thd_db().max(-200.0));
        }
    }
    a.csv("klirr.csv", "typ,fall,hz,gr_db,thd_db,h2_db,h3_db,h4_db,h5_db,h6_db,h7_db,fremd_db", &zeilen);
    a.csv("spektrum.csv", "typ,hz,db", &spektren);
}

// --- Aliasing ----------------------------------------------------------------

fn aliasing(a: &mut Ablage) {
    println!("Aliasing");
    let mut zeilen = Vec::new();
    // Gain-Regelung: hohe Töne, schnelle Zeiten; alles Nichtharmonische ist Aliasing oder
    // Modulation
    for typ in KompTyp::ALLE {
        for hz in [1000.0, 5000.0, 10_000.0, 15_000.0] {
            for (att, rel) in [(0.0, 5.0), (0.0, 50.0), (1.0, 50.0), (10.0, 100.0)] {
                let mut e = einstellung(typ);
                (e.schwelle_db, e.ratio, e.knee, e.attack_ms, e.release_ms) = (-30.0, 8.0, 0.0, att, rel);
                let k = klirr_messen(&e, hz, -6.0);
                zeilen.push(format!("{},{hz:.0},{att},{rel},{:.1},{:.1},{:.1},{:.0}", kurz(typ), k.thd_db().max(-200.0), k.fremd_db().max(-200.0), db(k.fremd_spitze.0).max(-200.0), k.fremd_spitze.1));
                if att == 0.0 && rel == 5.0 {
                    a.zahl(&format!("fremd_db_{hz:.0}hz_a0_r5_{}", kurz(typ)), k.fremd_db().max(-200.0));
                }
                if att == 10.0 {
                    a.zahl(&format!("fremd_db_{hz:.0}hz_a10_r100_{}", kurz(typ)), k.fremd_db().max(-200.0));
                }
            }
        }
    }
    a.csv("aliasing_regelung.csv", "typ,hz,attack_ms,release_ms,thd_db,fremd_db,fremd_spitze_db,fremd_spitze_hz", &zeilen);

    // Verzerrung: Sinus 12 dB über der Decke, Fremdanteile im hörbaren Band bis 20 kHz
    let mut zeilen = Vec::new();
    let bis = (20_000.0 * N as f64 / SR) as usize;
    for v in [Verzerrung::Weich, Verzerrung::Hart, Verzerrung::Clip] {
        for hz in [1000.0, 3000.0, 5000.0, 10_000.0] {
            for ueber in [6.0, 12.0] {
                let mut e = einstellung(KompTyp::Digital);
                (e.ratio, e.verzerrung) = (1.0, v);
                let kk = linie_bei(hz);
                let x = sinus(linie_hz(kk), ueber, 4 * N);
                let y = Pruefling::neu(&e).lauf(&x);
                let k = klirr_bis(&y[3 * N..], kk, bis);
                // Vergleich: naives Abschneiden desselben Signals
                let roh: Vec<f32> = x.iter().map(|s| s.clamp(-1.0, 1.0)).collect();
                let kr = klirr_bis(&roh[3 * N..], kk, bis);
                zeilen.push(format!("{},{hz:.0},{ueber},{:.1},{:.1},{:.1}", Verzerrung::NAMEN[v as usize], k.thd_db(), k.fremd_db(), kr.fremd_db()));
                if ueber == 12.0 {
                    a.zahl(&format!("verzerrung_fremd_db_{}_{hz:.0}hz", Verzerrung::NAMEN[v as usize].to_lowercase()), k.fremd_db());
                    if v == Verzerrung::Clip {
                        a.zahl(&format!("naiv_fremd_db_clip_{hz:.0}hz"), kr.fremd_db());
                    }
                }
            }
        }
    }
    a.csv("aliasing_verzerrung.csv", "stufe,hz,ueber_decke_db,thd_db,fremd_db_bis_20k,fremd_db_naiv", &zeilen);

    // Sweep 20 Hz bis 20 kHz durch den Clipper: Spektrogramm (Betrag in dB je Zeitfenster)
    for (name, typ, v, pegel) in [("clip", KompTyp::Digital, Verzerrung::Clip, 9.0), ("digital_a0", KompTyp::Digital, Verzerrung::Aus, -6.0), ("studio_fet_a0", KompTyp::StudioFet, Verzerrung::Aus, -6.0)] {
        let mut e = einstellung(typ);
        (e.schwelle_db, e.ratio, e.knee, e.attack_ms, e.release_ms, e.verzerrung) = (-30.0, 8.0, 0.0, 0.0, 20.0, v);
        if v != Verzerrung::Aus {
            e.ratio = 1.0;
        }
        let n = (8.0 * SR) as usize;
        let mut phase = 0.0f64;
        let x: Vec<f32> = (0..n)
            .map(|i| {
                let f = 20.0 * (1000.0f64).powf(i as f64 / n as f64);
                phase += std::f64::consts::TAU * f / SR;
                (linear(pegel) * phase.sin()) as f32
            })
            .collect();
        let y = Pruefling::neu(&e).lauf(&x);
        let (fenster, schritt) = (2048usize, 1920usize);
        let mut zeilen = Vec::new();
        let mut pos = 0;
        while pos + fenster <= n {
            let teil: Vec<f32> = (0..fenster).map(|i| y[pos + i] * (0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / fenster as f64).cos()) as f32 * 2.0).collect();
            let s = spektrum(&teil);
            let werte: Vec<String> = s.iter().step_by(4).map(|v| format!("{:.0}", db(*v).max(-160.0))).collect();
            zeilen.push(werte.join(","));
            pos += schritt;
        }
        a.csv(&format!("sweep_{name}.csv"), &format!("# Spektrogramm: Zeile = Zeitfenster ({schritt} Samples), Spalte = Frequenz in Schritten von {:.2} Hz, Wert = dB", SR / fenster as f64 * 4.0), &zeilen);
    }
}

// --- Auto Gain ---------------------------------------------------------------

fn auto_gain(a: &mut Ablage) {
    println!("Auto Gain");
    let mut zeilen = Vec::new();
    for (typ, modus, schwelle, ratio) in [
        (KompTyp::Digital, AutoGain::NullDb, -10.0, 2.0),
        (KompTyp::Digital, AutoGain::Minus12Db, -15.0, 3.0),
        (KompTyp::Digital, AutoGain::NullDb, -24.0, 4.0),
        (KompTyp::Digital, AutoGain::Minus12Db, -6.0, 4.0),
        (KompTyp::StudioVca, AutoGain::NullDb, -30.0, 8.0),
        (KompTyp::VintageFet, AutoGain::NullDb, -50.0, 30.0),
        (KompTyp::Opto, AutoGain::Minus12Db, -30.0, 4.0),
    ] {
        let mut e = einstellung(typ);
        (e.schwelle_db, e.ratio, e.auto_gain, e.knee, e.release_ms) = (schwelle, ratio, modus, 0.0, 200.0);
        let formel = (if modus == AutoGain::NullDb { 0.0 } else { -12.0 } - schwelle).max(0.0) * (1.0 - 1.0 / ratio);
        // gemessen: Pegel eines leisen Tons (unter der Schwelle) mit und ohne Auto Gain
        let leise = kennlinie_messen(&e, -70.0) + 70.0;
        // und: Pegel eines Tons am Bezugspegel am Ausgang
        let bezug = if modus == AutoGain::NullDb { 0.0 } else { -12.0 };
        let am_bezug = kennlinie_messen(&e, bezug);
        zeilen.push(format!("{},{},{schwelle},{ratio},{formel:.3},{:.3},{leise:.3},{am_bezug:.3}", kurz(typ), AutoGain::NAMEN[modus as usize], auto_gain_db(&e)));
    }
    a.csv("autogain.csv", "typ,bezug,schwelle_db,ratio,formel_db,gebaut_db,gemessen_db,ausgang_am_bezug_dbfs", &zeilen);
}

// --- Auto-Release --------------------------------------------------------------

fn auto_release(a: &mut Ablage) {
    println!("Auto-Release");
    let mut zeilen = Vec::new();
    let mut verlauf = Vec::new();
    for typ in [KompTyp::Digital, KompTyp::StudioVca, KompTyp::BusVca, KompTyp::Opto] {
        for auto in [false, true] {
            for dauer in [0.02, 0.2, 2.0] {
                let mut e = einstellung(typ);
                (e.schwelle_db, e.ratio, e.knee, e.attack_ms, e.release_ms, e.auto_release) = (-40.0, 4.0, 0.0, 1.0, 100.0, auto);
                let s = sprung_messen(&e, -60.0, -20.0, dauer, 4.0);
                zeilen.push(format!("{},{},{dauer},{:.2},{:.2}", kurz(typ), auto, s.release_63, s.release_90_10));
                a.zahl(&format!("release63_ms_{}_auto_{}_dauer_{dauer}", kurz(typ), auto), s.release_63);
                if typ == KompTyp::Digital || typ == KompTyp::Opto {
                    for (i, g) in s.gr.iter().enumerate().skip(s.runter - 480) {
                        let t = (i as f64 - s.runter as f64) / SR * 1000.0;
                        if t < 1500.0 && i % 48 == 0 {
                            verlauf.push(format!("{},{},{dauer},{t:.2},{g:.4}", kurz(typ), auto));
                        }
                    }
                }
            }
        }
    }
    a.csv("autorelease.csv", "typ,auto,dauer_s,release63_ms,release9010_ms", &zeilen);
    a.csv("autorelease_verlauf.csv", "typ,auto,dauer_s,t_ms,gr_db", &verlauf);
}

// --- Limiter -----------------------------------------------------------------

/// größter Betrag des 8-fach überabgetasteten Signals (Schätzung der wahren Spitze)
fn wahre_spitze(x: &[f32]) -> f64 {
    let mut hoch = osynth_geraete::bausteine::ueberabtastung::Hoch8::neu();
    x.iter().fold(0.0f64, |m, v| hoch.schritt(*v as f64).iter().fold(m, |m, u| m.max(u.abs())))
}

fn limiter(a: &mut Ablage) {
    println!("Limiter");
    let mut zeilen = Vec::new();
    let mut groesster_ueberschwinger = f64::MIN;
    for schwelle in [0.0, -3.0, -10.0] {
        for (name, signal) in [
            ("musik_+12", musik(4 * N, schwelle + 12.0)),
            ("sinus_1k_+6", sinus(linie_hz(linie_bei(1000.0)), schwelle + 6.0, 4 * N)),
            ("sinus_100_+6", sinus(linie_hz(linie_bei(100.0)), schwelle + 6.0, 4 * N)),
            ("sinus_50_+6", sinus(linie_hz(linie_bei(50.0)), schwelle + 6.0, 4 * N)),
            ("sinus_11k_+6", sinus(linie_hz(linie_bei(11_025.0)), schwelle + 6.0, 4 * N)),
            ("rauschen_+12", {
                let mut z = Zufall(3);
                (0..4 * N).map(|_| (linear(schwelle + 12.0) * z.naechster()) as f32).collect()
            }),
        ] {
            let mut e = einstellung(KompTyp::Digital);
            (e.ratio, e.limiter, e.limiter_schwelle_db) = (1.0, true, schwelle);
            let mut p = Pruefling::neu(&e);
            let y = p.lauf(&signal);
            let ueber = db(spitze(&y)) - schwelle;
            groesster_ueberschwinger = groesster_ueberschwinger.max(ueber);
            let wahr = db(wahre_spitze(&y)) - schwelle;
            let thd = if name.starts_with("sinus") {
                let hz: f64 = if name.contains("_1k_") { 1000.0 } else if name.contains("_100_") { 100.0 } else if name.contains("_50_") { 50.0 } else { 11_025.0 };
                let k = klirr(&y[3 * N..], linie_bei(hz));
                format!("{:.1},{:.1}", k.thd_db().max(-200.0), k.fremd_db().max(-200.0))
            } else {
                ",".to_string()
            };
            zeilen.push(format!("{schwelle},{name},{:.2},{ueber:.4},{wahr:.3},{thd},{}", db(spitze(&signal)), p.geteilt.anzeige.limiter_aktiv.load(Ordering::Relaxed)));
        }
    }
    a.csv("limiter.csv", "schwelle_db,signal,eingang_spitze_dbfs,sample_spitze_ueber_schwelle_db,wahre_spitze_ueber_schwelle_db,thd_db,fremd_db,limiter_aktiv", &zeilen);
    a.zahl("limiter_groesster_ueberschwinger_db", groesster_ueberschwinger);

    // Verlauf: ein Ausbruch 9 dB über der Schwelle für 100 ms in einem 200-Hz-Ton
    let hz = 200.0;
    let n = (1.2 * SR) as usize;
    let x: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f64 / SR;
            let amp = if (0.2..0.3).contains(&t) { linear(9.0) } else { linear(-6.0) };
            (amp * (std::f64::consts::TAU * hz * t).sin()) as f32
        })
        .collect();
    let mut e = einstellung(KompTyp::Digital);
    (e.ratio, e.limiter, e.limiter_schwelle_db) = (1.0, true, 0.0);
    let y = Pruefling::neu(&e).lauf(&x);
    let zeilen: Vec<String> = (0..n).filter(|i| (8000..24_000).contains(i) && i % 2 == 0).map(|i| format!("{:.3},{:.5},{:.5}", i as f64 / SR * 1000.0, x[i], y[i])).collect();
    a.csv("limiter_verlauf.csv", "t_ms,eingang,ausgang", &zeilen);
}

// --- Verzerrung ----------------------------------------------------------------

fn verzerrung(a: &mut Ablage) {
    println!("Verzerrung");
    let mut kennlinie = Vec::new();
    let mut klirr_z = Vec::new();
    for v in [Verzerrung::Weich, Verzerrung::Hart, Verzerrung::Clip] {
        let name = Verzerrung::NAMEN[v as usize];
        let mut e = einstellung(KompTyp::Digital);
        (e.ratio, e.verzerrung) = (1.0, v);
        // Kennlinie: Spitze eines 100-Hz-Sinus am Ausgang über der Spitze am Eingang
        let mut pegel = -30.0;
        while pegel <= 18.01 {
            let x = sinus(linie_hz(linie_bei(100.0)), pegel, N);
            let y = Pruefling::neu(&e).lauf(&x);
            kennlinie.push(format!("{name},{pegel:.1},{:.3}", db(spitze(&y[N / 2..]))));
            pegel += 1.0;
        }
        for pegel in [-20.0, -10.0, -6.0, -3.0, 0.0, 3.0, 6.0, 12.0] {
            let k = klirr_messen(&e, 1000.0, pegel);
            klirr_z.push(format!("{name},{pegel},{:.3},{:.1},{:.1},{:.1}", db(k.grund), k.thd_db().max(-200.0), k.h_db(3).max(-200.0), k.h_db(5).max(-200.0)));
        }
        // Kleinsignalverstärkung und Frequenzgang (weit unter der Decke)
        let mut schlecht: f64 = 0.0;
        let bezug = kennlinie_messen(&e, -40.0) + 40.0;
        for hz in [20.0, 100.0, 1000.0, 5000.0, 10_000.0, 15_000.0, 20_000.0] {
            let k = klirr_messen(&e, hz, -40.0);
            schlecht = schlecht.max((db(k.grund) + 40.0 - bezug).abs());
        }
        a.zahl(&format!("verzerrung_{}_kleinsignal_db", name.to_lowercase()), bezug);
        a.zahl(&format!("verzerrung_{}_frequenzgang_abweichung_db", name.to_lowercase()), schlecht);
        // größte Sample-Spitze bei starker Übersteuerung (Überschwingen der Bandbegrenzung)
        let x = musik(2 * N, 12.0);
        let y = Pruefling::neu(&e).lauf(&x);
        a.zahl(&format!("verzerrung_{}_groesste_spitze_dbfs", name.to_lowercase()), db(spitze(&y)));
    }
    a.csv("verzerrung_kennlinie.csv", "stufe,eingang_spitze_dbfs,ausgang_spitze_dbfs", &kennlinie);
    a.csv("verzerrung_klirr.csv", "stufe,eingang_spitze_dbfs,grundwelle_dbfs,thd_db,h3_db,h5_db", &klirr_z);
}

// --- Mix -----------------------------------------------------------------------

fn mix(a: &mut Ablage) {
    println!("Mix");
    let mut zeilen = Vec::new();
    let x = musik(4 * N, -3.0);
    for typ in KompTyp::ALLE {
        for v in [Verzerrung::Aus, Verzerrung::Hart] {
            // Parallelkompression: Mix 50 % gegen die Hälfte aus trockenem und nassem Lauf
            let mut e = einstellung(typ);
            (e.schwelle_db, e.ratio, e.makeup_db, e.verzerrung) = (-30.0, 6.0, 6.0, v);
            e.mix = 1.0;
            let nass = Pruefling::neu(&e).lauf(&x);
            e.mix = 0.0;
            let trocken = Pruefling::neu(&e).lauf(&x);
            e.mix = 0.5;
            let halb = Pruefling::neu(&e).lauf(&x);
            let soll: Vec<f32> = nass.iter().zip(&trocken).map(|(n, t)| (0.5 * *n as f64 + 0.5 * *t as f64) as f32).collect();
            let rest = rest_db(&halb, &soll).unwrap_or(-400.0);
            // Mix 0 %: Ausgang gegen Eingang
            let rest_trocken = rest_db(&trocken, &x).unwrap_or(-400.0);
            // Kammfilter-Probe: Ratio 1 (nass = trocken bis auf die Stufen), Mix 50 %,
            // Frequenzgang mit Sinustönen
            let mut e1 = einstellung(typ);
            (e1.ratio, e1.mix, e1.verzerrung) = (1.0, 0.5, v);
            let mut schlecht: f64 = 0.0;
            for hz in [50.0, 500.0, 2000.0, 6000.0, 10_000.0, 14_000.0, 18_000.0, 20_000.0] {
                let k = klirr_messen(&e1, hz, -24.0);
                let erwartet = -24.0 + if v == Verzerrung::Hart { db(0.5 + 0.5 * linear(1.5)) } else { 0.0 };
                schlecht = schlecht.max((db(k.grund) - erwartet).abs());
            }
            zeilen.push(format!("{},{},{rest:.1},{rest_trocken:.1},{schlecht:.4}", kurz(typ), Verzerrung::NAMEN[v as usize]));
            if typ == KompTyp::Digital {
                a.zahl(&format!("mix_rest_dbfs_verzerrung_{}", Verzerrung::NAMEN[v as usize].to_lowercase()), rest);
                a.zahl(&format!("mix_frequenzgang_abweichung_db_verzerrung_{}", Verzerrung::NAMEN[v as usize].to_lowercase()), schlecht);
            }
        }
    }
    a.csv("mix.csv", "typ,verzerrung,rest_mix50_gegen_summe_dbfs,rest_mix0_gegen_eingang_dbfs,frequenzgang_abweichung_mix50_db", &zeilen);
}

// --- Sidechain -------------------------------------------------------------------

fn sidechain(a: &mut Ablage) {
    println!("Sidechain");
    let mut zeilen = Vec::new();
    let n = 2 * N;
    let ton = sinus(linie_hz(linie_bei(1000.0)), -30.0, n);
    let still = vec![0.0f32; n];
    let laut = sinus(linie_hz(linie_bei(300.0)), -6.0, n);
    let mut e = einstellung(KompTyp::Digital);
    (e.schwelle_db, e.ratio, e.knee, e.release_ms) = (-20.0, 4.0, 0.0, 200.0);
    // extern: stille Sidechain → keine Minderung; laute Sidechain → Minderung nach der Kennlinie
    let pegel = |y: &[f32]| db(klirr(&y[N..], linie_bei(1000.0)).grund);
    let (y_ohne, _) = Pruefling::neu(&e).lauf_stereo(&ton, &ton, None);
    let (y_still, _) = Pruefling::neu(&e).lauf_stereo(&ton, &ton, Some((&still, &still)));
    let (y_laut, _) = Pruefling::neu(&e).lauf_stereo(&ton, &ton, Some((&laut, &laut)));
    zeilen.push(format!("extern,ohne Sidechain,{:.3},0", pegel(&y_ohne) + 30.0));
    zeilen.push(format!("extern,stille Sidechain,{:.3},0", pegel(&y_still) + 30.0));
    zeilen.push(format!("extern,Sidechain −6 dBFS,{:.3},{:.3}", pegel(&y_laut) + 30.0, -(14.0 * 0.75)));
    a.zahl("sidechain_extern_minderung_db", -(pegel(&y_laut) + 30.0));
    a.zahl("sidechain_extern_soll_db", 10.5);

    // Filter: Bass (60 Hz, −6 dB) und Mitten (1 kHz, −26 dB); Hochpass nimmt den Bass aus der
    // Detektion
    let bass = sinus(linie_hz(linie_bei(60.0)), -6.0, n);
    let gemisch: Vec<f32> = bass.iter().zip(&sinus(linie_hz(linie_bei(1000.0)), -26.0, n)).map(|(p, q)| p + q).collect();
    for (name, an, typ, hz, q, gain) in [
        ("aus", false, ScFilterTyp::Hochpass, 300.0, 0.71, 0.0),
        ("Hochpass 300 Hz", true, ScFilterTyp::Hochpass, 300.0, 0.71, 0.0),
        ("Tiefpass 300 Hz", true, ScFilterTyp::Tiefpass, 300.0, 0.71, 0.0),
        ("Bandpass 1 kHz", true, ScFilterTyp::Bandpass, 1000.0, 2.0, 0.0),
        ("Glocke 1 kHz +12 dB", true, ScFilterTyp::Glocke, 1000.0, 1.0, 12.0),
        ("Höhen-Shelf 500 Hz +12 dB", true, ScFilterTyp::HoehenRegal, 500.0, 0.71, 12.0),
    ] {
        let mut f = e.clone();
        (f.sc_filter, f.sc_filter_typ, f.sc_frequenz, f.sc_q, f.sc_gain_db) = (an, typ, hz, q, gain);
        let y = Pruefling::neu(&f).lauf(&gemisch);
        let minderung = -26.0 - pegel(&y);
        zeilen.push(format!("filter,{name},{minderung:.3},"));
        // Abhören: am Ausgang liegt das gefilterte Signal
        f.abhoeren = true;
        let y = Pruefling::neu(&f).lauf(&gemisch);
        let (p60, p1k) = (db(klirr(&y[N..], linie_bei(60.0)).grund), pegel(&y));
        zeilen.push(format!("abhoeren,{name},{:.3},{:.3}", p60 + 6.0, p1k + 26.0));
    }
    a.csv("sidechain.csv", "art,fall,wert_a_db,wert_b_db", &zeilen);

    // Bassgewichtung der Typen: Pegelminderung über der Frequenz bei gleichem Pegel
    let mut zeilen = Vec::new();
    for typ in KompTyp::ALLE {
        let mut e = einstellung(typ);
        (e.schwelle_db, e.ratio, e.knee, e.attack_ms, e.release_ms) = (-30.0, 4.0, 0.0, 10.0, 300.0);
        let pegel_ein = pegel_fuer_minderung(&e, 10.0);
        for hz in [30.0, 50.0, 80.0, 120.0, 200.0, 400.0, 1000.0, 3000.0, 10_000.0] {
            let k = klirr_messen(&e, hz, pegel_ein);
            zeilen.push(format!("{},{hz},{:.3}", kurz(typ), pegel_ein - db(k.grund)));
        }
    }
    a.csv("bassgewichtung.csv", "typ,hz,gr_db", &zeilen);

    // Max und Summe: gegenphasiges Signal
    let mut zeilen = Vec::new();
    let x = sinus(linie_hz(linie_bei(1000.0)), -6.0, n);
    let gegen: Vec<f32> = x.iter().map(|v| -v).collect();
    for (name, erk) in [("Max", Erkennung::Max), ("Summe", Erkennung::Summe)] {
        let mut f = e.clone();
        f.erkennung = erk;
        let (gleich, _) = Pruefling::neu(&f).lauf_stereo(&x, &x, None);
        let (anti, _) = Pruefling::neu(&f).lauf_stereo(&x, &gegen, None);
        let (einer, _) = Pruefling::neu(&f).lauf_stereo(&x, &still, None);
        zeilen.push(format!("{name},{:.3},{:.3},{:.3}", -6.0 - pegel(&gleich), -6.0 - pegel(&anti), -6.0 - pegel(&einer)));
    }
    a.csv("erkennung.csv", "erkennung,gr_mono_db,gr_gegenphasig_db,gr_nur_links_db", &zeilen);
}

// --- Parameterfahrten --------------------------------------------------------------

/// Fährt einen Parameter in `dauer_s` über seinen ganzen Bereich (neuer Wert je Block von 64
/// Samples), Eingang ist ein Gleichsignal. Liefert den größten Sprung des Faktors zwischen
/// zwei Samples in dB und den Sprung, den eine ungeglättete Fahrt je Block hätte.
pub fn fahrt(id: u32, e: &KompEinstellung, dauer_s: f64) -> (f64, f64, Vec<f64>) {
    let b = komp_param::bereich(id).unwrap();
    let mut p = Pruefling::neu(e);
    p.block = 64;
    let bloecke = (dauer_s * SR / 64.0) as usize;
    let x = vec![linear(-12.0) as f32; 64];
    let mut faktor = Vec::new();
    // erst am Startwert einschwingen
    p.setzen(id, b.wert(0.0));
    for _ in 0..750 {
        p.lauf(&x);
    }
    for i in 0..bloecke + 64 {
        let n = (i as f64 / bloecke as f64).min(1.0);
        p.setzen(id, b.wert(n));
        let y = p.lauf(&x);
        faktor.extend(y.iter().map(|v| db((*v as f64 / x[0] as f64).abs())));
    }
    let groesster = faktor.windows(2).fold(0.0f64, |m, w| m.max((w[1] - w[0]).abs()));
    let gesamt = (faktor[faktor.len() - 1] - faktor[0]).abs();
    (groesster, gesamt / bloecke as f64, faktor)
}

/// Dieselbe Fahrt mit einem 1-kHz-Sinus: Zipper-Maß des Messhelfers (Energie weiter als
/// 300 Hz vom Ton entfernt, bezogen auf die ganze Energie, in dB).
fn fahrt_zipper(id: u32, e: &KompEinstellung, dauer_s: f64) -> f64 {
    let b = komp_param::bereich(id).unwrap();
    let mut p = Pruefling::neu(e);
    p.block = 64;
    let bloecke = (dauer_s * SR / 64.0) as usize;
    let x = sinus(1000.0, -12.0, (bloecke + 1500) * 64);
    p.setzen(id, b.wert(0.0));
    let mut y = Vec::with_capacity(x.len());
    for (i, block) in x.chunks(64).enumerate() {
        if i >= 750 {
            p.setzen(id, b.wert(((i - 750) as f64 / bloecke as f64).min(1.0)));
        }
        y.extend(p.lauf(block));
    }
    zipper_db(&y[700 * 64..], 1000.0, SR, 300.0)
}

fn fahrten(a: &mut Ablage) {
    println!("Parameterfahrten");
    let mut zeilen = Vec::new();
    let mut verlauf = Vec::new();
    for (name, id) in [
        ("Schwelle", komp_param::SCHWELLE),
        ("Ratio", komp_param::RATIO),
        ("Knie", komp_param::KNEE),
        ("Make-up", komp_param::MAKEUP),
        ("Mix", komp_param::MIX),
        ("Eingang", komp_param::EINGANG),
        ("Ausgang", komp_param::AUSGANG),
    ] {
        for dauer in [0.05, 0.5, 2.0] {
            let mut e = einstellung(KompTyp::Digital);
            (e.schwelle_db, e.ratio, e.attack_ms, e.release_ms) = (-30.0, 4.0, 1.0, 20.0);
            if id == komp_param::MIX {
                e.makeup_db = 12.0;
            }
            if id == komp_param::KNEE {
                // Pegel mitten ins Knie legen, sonst wirkt der Regler nicht
                e.schwelle_db = -12.0;
            }
            let (groesster, je_block, faktor) = fahrt(id, &e, dauer);
            zeilen.push(format!("{name},{dauer},{groesster:.5},{je_block:.5},{:.1}", fahrt_zipper(id, &e, dauer)));
            if dauer == 0.5 {
                a.zahl(&format!("fahrt_groesster_sprung_db_{}", name.to_lowercase().replace('-', "")), groesster);
                for (i, f) in faktor.iter().enumerate().step_by(16) {
                    verlauf.push(format!("{name},{:.2},{f:.4}", i as f64 / SR * 1000.0));
                }
            }
        }
    }
    a.csv("fahrten.csv", "parameter,dauer_s,groesster_sprung_je_sample_db,sprung_je_block_ohne_glaettung_db,zipper_db", &zeilen);
    // Messgrenze des Zipper-Maßes: derselbe Ton ohne Fahrt
    let mut e = einstellung(KompTyp::Digital);
    (e.schwelle_db, e.ratio) = (-30.0, 4.0);
    let y = Pruefling::neu(&e).lauf(&sinus(1000.0, -12.0, 96_000));
    a.zahl("zipper_messgrenze_db", zipper_db(&y[48_000..], 1000.0, SR, 300.0));
    a.csv("fahrten_verlauf.csv", "parameter,t_ms,faktor_db", &verlauf);

    // Typwechsel und Schalter während laufender Kompression. Knack-Maß: die größte Änderung
    // des Ausgangs von einem Sample zum nächsten in den 100 ms nach dem Umschalten, bezogen
    // auf die größte Änderung, die das eingeschwungene Signal vorher und nachher ohnehin hat
    // (0 dB = nichts zu hören; ein hartes Umschalten läge je nach Stelle bei +20 dB und mehr).
    let mut zeilen = Vec::new();
    let mut e = einstellung(KompTyp::Digital);
    (e.schwelle_db, e.ratio, e.attack_ms, e.release_ms) = (-30.0, 4.0, 5.0, 100.0);
    let mut p = Pruefling::neu(&e);
    p.block = 64;
    let x = sinus(100.0, -6.0, 2 * 4800);
    let steilheit = |y: &[f32]| y.windows(2).fold(0.0f64, |m, w| m.max((w[1] as f64 - w[0] as f64).abs()));
    let knack = |p: &mut Pruefling, id: u32, wert: f64| {
        let vorher = steilheit(&p.lauf(&x)[4800..]);
        p.setzen(id, wert);
        let y = p.lauf(&x);
        let nachher = steilheit(&p.lauf(&x)[4800..]);
        db(steilheit(&y[..4800]) / vorher.max(nachher).max(1.0e-9))
    };
    let mut groesster = f64::MIN;
    for runde in 0..3 {
        for typ in KompTyp::ALLE {
            let k = knack(&mut p, komp_param::TYP, typ as u8 as f64);
            groesster = groesster.max(k);
            if runde == 0 {
                zeilen.push(format!("Typ → {},{k:.2}", kurz(typ)));
            }
        }
    }
    a.zahl("typwechsel_knack_db", groesster);
    let mut groesster = f64::MIN;
    for (name, id, wert) in [
        ("Limiter an", komp_param::LIMITER, 1.0),
        ("Limiter aus", komp_param::LIMITER, 0.0),
        ("Verzerrung Weich", komp_param::VERZERRUNG, 1.0),
        ("Verzerrung Hart", komp_param::VERZERRUNG, 2.0),
        ("Verzerrung Clip", komp_param::VERZERRUNG, 3.0),
        ("Verzerrung aus", komp_param::VERZERRUNG, 0.0),
        ("Messart RMS", komp_param::MESSART, 1.0),
        ("Messart Peak", komp_param::MESSART, 0.0),
        ("Auto Gain 0 dB", komp_param::AUTO_GAIN, 1.0),
        ("Auto Gain aus", komp_param::AUTO_GAIN, 0.0),
        ("Release automatisch an", komp_param::AUTO_RELEASE, 1.0),
        ("Erkennung Summe", komp_param::ERKENNUNG, 1.0),
        ("Sidechain-Filter an", komp_param::SC_FILTER, 1.0),
        ("Sidechain-Filter Tiefpass", komp_param::SC_FILTER_TYP, 0.0),
        ("Abhören an", komp_param::ABHOEREN, 1.0),
        ("Abhören aus", komp_param::ABHOEREN, 0.0),
        ("Sidechain-Filter aus", komp_param::SC_FILTER, 0.0),
    ] {
        if runde_null(&mut p) {
            p.setzen(komp_param::TYP, 0.0);
        }
        let k = knack(&mut p, id, wert);
        groesster = groesster.max(k);
        zeilen.push(format!("{name},{k:.2}"));
    }
    a.zahl("schalter_knack_db", groesster);
    a.csv("schalter.csv", "schalter,knack_db", &zeilen);
}

fn runde_null(p: &mut Pruefling) -> bool {
    p.einstellung().typ != KompTyp::Digital
}

// --- Denormal-Schutz -----------------------------------------------------------------

fn denormal(a: &mut Ablage) {
    println!("Denormal");
    let mut zeilen = Vec::new();
    for typ in KompTyp::ALLE {
        for schutz in [true, false] {
            let mut e = einstellung(typ);
            (e.schwelle_db, e.ratio, e.release_ms, e.limiter, e.verzerrung, e.sc_filter) = (-40.0, 8.0, 50.0, true, Verzerrung::Weich, true);
            let geraet = EigenGeraet::Kompressor(e);
            let geteilt = osynth_geraete::Geteilt::neu(&geraet);
            let mut inst = osynth_geraete::Instanz::neu(geteilt, SR, 512);
            let laut = musik(48_000, 0.0);
            let mut zeit_laut = 0u128;
            let mut zeit_still = Vec::new();
            let mut letzter_ungleich_null = 0usize;
            let mut pos = 0usize;
            let _s = schutz.then(Schutz::an);
            // 1 s laut, dann 20 s Stille
            for block in 0..(21 * 48_000 / 512) {
                let mut l = [0.0f32; 512];
                if block < 48_000 / 512 {
                    l.copy_from_slice(&laut[block * 512..block * 512 + 512]);
                }
                let mut r = l;
                let t = Instant::now();
                inst.prozess(&mut l, &mut r, None);
                let dauer = t.elapsed().as_nanos();
                if block < 48_000 / 512 {
                    zeit_laut += dauer;
                } else {
                    zeit_still.push(dauer);
                    if let Some(i) = l.iter().rposition(|v| *v != 0.0) {
                        letzter_ungleich_null = pos + i - 48_000 / 512 * 512;
                    }
                }
                pos += 512;
            }
            let ns_laut = zeit_laut as f64 / (48_000 / 512 * 512) as f64;
            let ns_still_max = zeit_still.iter().copied().max().unwrap_or(0) as f64 / 512.0;
            let ns_still_mittel = zeit_still.iter().sum::<u128>() as f64 / (zeit_still.len() * 512) as f64;
            zeilen.push(format!("{},{schutz},{ns_laut:.1},{ns_still_mittel:.1},{ns_still_max:.1},{:.1}", kurz(typ), letzter_ungleich_null as f64 / SR * 1000.0));
        }
    }
    a.csv("denormal.csv", "typ,ftz_daz,ns_je_sample_laut,ns_je_sample_stille_mittel,ns_je_sample_stille_groesster_block,ausgang_exakt_null_nach_ms", &zeilen);
}

// --- Latenz ---------------------------------------------------------------------------

fn latenz(a: &mut Ablage) {
    println!("Latenz");
    let mut zeilen = Vec::new();
    for typ in KompTyp::ALLE {
        for v in [Verzerrung::Aus, Verzerrung::Clip] {
            let mut e = einstellung(typ);
            (e.schwelle_db, e.ratio, e.verzerrung) = (-20.0, 4.0, v);
            let geraet = EigenGeraet::Kompressor(e.clone());
            let gemeldet = osynth_geraete::latenz(&geraet, SR);
            let mut p = Pruefling::neu(&e);
            let gemeldet_instanz = p.inst.latenz();
            let mut x = vec![0.0f32; 4096];
            x[0] = 0.05;
            let y = p.lauf(&x);
            let summe: f64 = y.iter().map(|v| *v as f64).sum();
            let schwerpunkt: f64 = y.iter().enumerate().map(|(i, v)| i as f64 * *v as f64).sum::<f64>() / summe;
            let (wo, _) = y.iter().enumerate().fold((0, 0.0f32), |(wi, wv), (i, v)| if v.abs() > wv { (i, v.abs()) } else { (wi, wv) });
            zeilen.push(format!("{},{},{gemeldet},{gemeldet_instanz},{wo},{schwerpunkt:.3}", kurz(typ), Verzerrung::NAMEN[v as usize]));
        }
    }
    a.csv("latenz.csv", "typ,verzerrung,gemeldet_samples,gemeldet_instanz_samples,impuls_spitze_bei_sample,laufzeit_tiefe_frequenzen_samples", &zeilen);
    a.zahl("verzerrung_laufzeit_tief_samples_rechnerisch", laufzeit_rundweg_8x(1.0e-4));
    a.zahl("verzerrung_laufzeit_10khz_samples_rechnerisch", laufzeit_rundweg_8x(10_000.0 / SR));
    a.zahl("verzerrung_laufzeit_20khz_samples_rechnerisch", laufzeit_rundweg_8x(20_000.0 / SR));
}

// --- Rechenzeit --------------------------------------------------------------------------

fn leistung(a: &mut Ablage) {
    println!("Rechenzeit");
    let mut zeilen = Vec::new();
    let x = musik(10 * 48_000, -6.0);
    for typ in KompTyp::ALLE {
        for (fall, v, lim, filter, rms) in [("nur Kompression", Verzerrung::Aus, false, false, false), ("mit Sidechain-Filter", Verzerrung::Aus, false, true, false), ("mit Limiter", Verzerrung::Aus, true, false, false), ("mit Verzerrung und Mix 50 %", Verzerrung::Weich, false, false, false), ("RMS", Verzerrung::Aus, false, false, true)] {
            if rms && !regler_verfuegbar(typ, komp_param::MESSART) {
                continue;
            }
            let mut e = einstellung(typ);
            (e.schwelle_db, e.ratio, e.verzerrung, e.limiter, e.sc_filter) = (-30.0, 4.0, v, lim, filter);
            if rms {
                e.messart = Messart::Rms;
            }
            if v != Verzerrung::Aus {
                e.mix = 0.5;
            }
            let mut beste = f64::MAX;
            for _ in 0..5 {
                let mut p = Pruefling::neu(&e);
                p.block = 512;
                let _s = Schutz::an();
                let (mut l, mut r) = (x.clone(), x.clone());
                let t = Instant::now();
                for (bl, br) in l.chunks_mut(512).zip(r.chunks_mut(512)) {
                    p.inst.prozess(bl, br, None);
                }
                beste = beste.min(t.elapsed().as_nanos() as f64 / x.len() as f64);
            }
            zeilen.push(format!("{},{fall},{beste:.1},{:.2}", kurz(typ), beste * SR / 1.0e9 * 100.0));
            if fall == "nur Kompression" {
                a.zahl(&format!("ns_je_sample_{}", kurz(typ)), beste);
            }
        }
    }
    a.csv("leistung.csv", "typ,fall,ns_je_stereo_sample,prozent_eines_kerns_bei_48k", &zeilen);
    let _ = Schaltung::von(KompTyp::Digital);
}
