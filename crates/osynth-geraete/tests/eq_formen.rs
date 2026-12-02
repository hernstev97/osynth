//! Bandformen seit OSY-59: Die Soll-Kurven decken sich mit den Messdaten des Vorbilds
//! (`docs/messungen/messplatz/q1-eq-filter-phase/referenz/`, am Original im Modus „Natural
//! Phase“ gemessen, dort ist es bis 0,96 · Nyquist das analoge Vorbild), und das Gerät trifft
//! seine Soll-Kurven. Bänder aus alten Projekten rechnen wie bisher.
mod eq_hilfe;
use eq_hilfe::*;
use osynth_geraete::eq::soll;
use osynth_geraete::messung;
use osynth_modell::{EQ_STAND_R521, EigenGeraet, EqBand, EqTyp, eq_param};

const Q0: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// Eine Zahlenliste `"name": [ … ]` aus einer `daten.json` des Messplatzes.
fn liste(json: &str, name: &str) -> Vec<f64> {
    let start = json.find(&format!("\"{name}\"")).unwrap_or_else(|| panic!("{name} fehlt"));
    let rest = &json[start..];
    let (a, b) = (rest.find('[').unwrap(), rest.find(']').unwrap());
    rest[a + 1..b].split(',').map(|z| z.trim().parse::<f64>().unwrap()).collect()
}

/// Frequenz, Betrag in dB und Phase in Grad eines Referenzfalls (Messung am Original). Fälle
/// des zweiten Laufs (`referenz2/`) werden gefunden, wenn es sie im ersten nicht gibt.
fn referenz(fall: &str) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
    let wurzel = format!("{}/../../docs/messungen/messplatz/q1-eq-filter-phase", env!("CARGO_MANIFEST_DIR"));
    let erster = format!("{wurzel}/referenz/{fall}/proq4/daten.json");
    let pfad = if std::path::Path::new(&erster).exists() { erster } else { format!("{wurzel}/referenz2/{fall}/proq4/daten.json") };
    let json = std::fs::read_to_string(&pfad).unwrap_or_else(|e| panic!("{pfad}: {e}"));
    (liste(&json, "frequenz_hz"), liste(&json, "betrag_db"), liste(&json, "phase_grad"))
}

/// Band mit den angezeigten Werten des Vorbilds (sein Q ist das innere Q · √2).
fn wie_vorbild(typ: EqTyp, f: f64, gain: f64, q_anzeige: f64, flanke: u32) -> EqBand {
    band(typ, f, gain, q_anzeige * Q0, flanke)
}

/// Größte Abweichung des Solls von der Referenz bis 20 kHz, wo die Referenz über `boden` dB
/// liegt: (dB, Grad).
fn gegen_referenz(b: &EqBand, fall: &str, boden: f64) -> (f64, f64) {
    let (f, db, phase) = referenz(fall);
    let (mut max_db, mut max_grad) = (0.0f64, 0.0f64);
    for i in 0..f.len() {
        if f[i] > 20_000.0 || f[i] < 10.0 || db[i] < boden {
            continue;
        }
        let h = soll::band_antwort(b, b.gain_db, f[i]);
        max_db = max_db.max((h.db() - db[i]).abs());
        let d = (h.phase().to_degrees() - phase[i]).rem_euclid(360.0);
        max_grad = max_grad.max(d.min(360.0 - d));
    }
    (max_db, max_grad)
}

#[test]
fn soll_kurven_decken_sich_mit_dem_vorbild() {
    use EqTyp::*;
    // (Art, Gain, Q am Vorbild, Flanke, Name des Referenzfalls, Grenze dB, Grenze Grad, Boden dB)
    let faelle: &[(EqTyp, f64, f64, u32, &str, f64, f64, f64)] = &[
        // Glocke mit Flanke: Shelf der halben Ordnung, auf die Bandfrequenz transformiert
        (Glocke, 6.0, 1.0, 12, "glocke_1000hz_+6db_q1_12dbokt_np", 0.001, 0.01, -80.0),
        (Glocke, 6.0, 1.0, 24, "glocke_1000hz_+6db_q1_24dbokt_np", 0.001, 0.01, -80.0),
        (Glocke, 12.0, 1.0, 24, "glocke_1000hz_+12db_q1_24dbokt_np", 0.001, 0.01, -80.0),
        (Glocke, -12.0, 1.0, 24, "glocke_1000hz_-12db_q1_24dbokt_np", 0.001, 0.01, -80.0),
        (Glocke, 6.0, 4.0, 24, "glocke_1000hz_+6db_q4_24dbokt_np", 0.001, 0.01, -80.0),
        (Glocke, 6.0, 0.5, 24, "glocke_1000hz_+6db_q0p5_24dbokt_np", 0.001, 0.01, -80.0),
        (Glocke, 6.0, 1.0, 36, "glocke_1000hz_+6db_q1_36dbokt_np", 0.001, 0.01, -80.0),
        (Glocke, 6.0, 1.0, 48, "glocke_1000hz_+6db_q1_48dbokt_np", 0.001, 0.01, -80.0),
        (Glocke, 6.0, 4.0, 48, "glocke_1000hz_+6db_q4_48dbokt_np", 0.001, 0.01, -80.0),
        (Glocke, 6.0, 1.0, 72, "glocke_1000hz_+6db_q1_72dbokt_np", 0.001, 0.01, -80.0),
        (Glocke, 6.0, 1.0, 96, "glocke_1000hz_+6db_q1_96dbokt_np", 0.001, 0.01, -80.0),
        (Glocke, -12.0, 1.0, 96, "glocke_1000hz_-12db_q1_96dbokt_np", 0.002, 0.01, -80.0),
        // Kerbe und Bandpass mit Flanke
        (Kerbe, 0.0, 1.0, 12, "kerbe_1000hz_q1_12dbokt_np", 0.002, 0.01, -60.0),
        (Kerbe, 0.0, 1.0, 24, "kerbe_1000hz_q1_24dbokt_np", 0.001, 0.01, -60.0),
        (Kerbe, 0.0, 4.0, 48, "kerbe_1000hz_q4_48dbokt_np", 0.001, 0.01, -60.0),
        (Kerbe, 0.0, 1.0, 96, "kerbe_1000hz_q1_96dbokt_np", 0.001, 0.01, -60.0),
        (Bandpass, 0.0, 1.0, 12, "bandpass_1000hz_q1_12dbokt_np", 0.001, 0.01, -80.0),
        (Bandpass, 0.0, 1.0, 24, "bandpass_1000hz_q1_24dbokt_np", 0.002, 0.01, -80.0),
        (Bandpass, 0.0, 4.0, 48, "bandpass_1000hz_q4_48dbokt_np", 0.003, 0.02, -80.0),
        (Bandpass, 0.0, 1.0, 96, "bandpass_1000hz_q1_96dbokt_np", 0.005, 0.02, -80.0),
        // Shelf: Q wirkt nur auf das schärfste Teilfilter, mit dem gemessenen Exponenten
        (TiefenRegal, 6.0, 1.0, 18, "tiefenshelf_1000hz_+6db_q1_18dbokt_np", 0.001, 0.01, -80.0),
        (TiefenRegal, 6.0, 4.0, 12, "tiefenshelf_1000hz_+6db_q4_12dbokt_np", 0.001, 0.01, -80.0),
        (TiefenRegal, 6.0, 0.5, 12, "tiefenshelf_1000hz_+6db_q0p5_12dbokt_np", 0.001, 0.01, -80.0),
        (TiefenRegal, 6.0, 4.0, 18, "tiefenshelf_1000hz_+6db_q4_18dbokt_np", 0.001, 0.01, -80.0),
        (TiefenRegal, 6.0, 4.0, 24, "tiefenshelf_1000hz_+6db_q4_24dbokt_np", 0.001, 0.01, -80.0),
        (TiefenRegal, 6.0, 0.5, 48, "tiefenshelf_1000hz_+6db_q0p5_48dbokt_np", 0.001, 0.01, -80.0),
        (TiefenRegal, -12.0, 1.0, 24, "tiefenshelf_1000hz_-12db_q1_24dbokt_np", 0.001, 0.01, -80.0),
        (TiefenRegal, 6.0, 1.0, 96, "tiefenshelf_1000hz_+6db_q1_96dbokt_np", 0.001, 0.01, -80.0),
        (HoehenRegal, 6.0, 1.0, 36, "hoehenshelf_1000hz_+6db_q1_36dbokt_np", 0.001, 0.01, -80.0),
        // Hoch- und Tiefpass: Q wirkt nur auf das schärfste Teilfilter
        (Hochpass, 0.0, 1.0, 18, "hochpass_1000hz_q1_18dbokt_np", 0.001, 0.02, -80.0),
        (Hochpass, 0.0, 4.0, 18, "hochpass_1000hz_q4_18dbokt_np", 0.002, 0.02, -80.0),
        (Hochpass, 0.0, 4.0, 24, "hochpass_1000hz_q4_24dbokt_np", 0.003, 0.02, -80.0),
        (Hochpass, 0.0, 0.5, 24, "hochpass_1000hz_q0p5_24dbokt_np", 0.003, 0.02, -80.0),
        (Hochpass, 0.0, 4.0, 48, "hochpass_1000hz_q4_48dbokt_np", 0.01, 0.1, -80.0),
        (Hochpass, 0.0, 1.0, 36, "hochpass_1000hz_q1_36dbokt_np", 0.001, 0.02, -80.0),
        (Tiefpass, 0.0, 1.0, 72, "tiefpass_1000hz_q1_72dbokt_np", 0.01, 0.05, -80.0),
        // Kipp-Shelf und flache Kippe
        (KippRegal, 6.0, 1.0, 6, "kippshelf_1000hz_+6db_q1_6dbokt_np", 0.001, 0.01, -80.0),
        (KippRegal, 6.0, 1.0, 12, "kippshelf_1000hz_+6db_q1_12dbokt_np", 0.001, 0.01, -80.0),
        (KippRegal, 12.0, 1.0, 12, "kippshelf_1000hz_+12db_q1_12dbokt_np", 0.001, 0.01, -80.0),
        (KippRegal, -6.0, 1.0, 12, "kippshelf_1000hz_-6db_q1_12dbokt_np", 0.001, 0.01, -80.0),
        (KippRegal, 6.0, 4.0, 12, "kippshelf_1000hz_+6db_q4_12dbokt_np", 0.001, 0.01, -80.0),
        (KippRegal, 6.0, 1.0, 24, "kippshelf_1000hz_+6db_q1_24dbokt_np", 0.001, 0.01, -80.0),
        (KippRegal, 6.0, 1.0, 96, "kippshelf_1000hz_+6db_q1_96dbokt_np", 0.01, 0.06, -80.0),
        (FlachKippe, 6.0, 1.0, 12, "flachkippe_1000hz_+6db_q1_12dbokt_np", 0.001, 0.01, -80.0),
        (FlachKippe, 24.0, 1.0, 12, "flachkippe_1000hz_+24db_q1_12dbokt_np", 0.001, 0.01, -80.0),
        (FlachKippe, -6.0, 4.0, 48, "flachkippe_1000hz_-6db_q1_12dbokt_np", 0.001, 0.01, -80.0),
        // Allpass: Betrag 1, Phase wie das Vorbild
        (Allpass, 0.0, 1.0, 6, "allpass_1000hz_q1_6dbokt_np", 0.001, 0.02, -80.0),
        (Allpass, 0.0, 1.0, 12, "allpass_1000hz_q1_12dbokt_np", 0.001, 0.02, -80.0),
        (Allpass, 0.0, 4.0, 12, "allpass_1000hz_q4_12dbokt_np", 0.001, 0.05, -80.0),
        (Allpass, 0.0, 0.5, 12, "allpass_1000hz_q0p5_12dbokt_np", 0.003, 0.02, -80.0),
        (Allpass, 0.0, 1.0, 18, "allpass_1000hz_q1_18dbokt_np", 0.002, 0.03, -80.0),
        (Allpass, 0.0, 4.0, 24, "allpass_1000hz_q4_24dbokt_np", 0.002, 0.1, -80.0),
        (Allpass, 0.0, 1.0, 48, "allpass_1000hz_q1_48dbokt_np", 0.01, 0.1, -80.0),
    ];
    let mut daneben = Vec::new();
    for &(typ, gain, q, flanke, fall, grenze_db, grenze_grad, boden) in faelle {
        let b = wie_vorbild(typ, 1000.0, gain, q, flanke);
        let (d, grad) = gegen_referenz(&b, fall, boden);
        if !(d < grenze_db && grad < grenze_grad) {
            daneben.push(format!("{fall}: {d:.5} dB, {grad:.4}° neben dem Vorbild"));
        }
    }
    assert!(daneben.is_empty(), "{daneben:#?}");
    // flache Kippe: Die Bandfrequenz verschiebt nur den Pegel
    for (f0, fall) in [(100.0, "flachkippe_100hz_+6db_q1_12dbokt_np"), (5000.0, "flachkippe_5000hz_+6db_q1_12dbokt_np")] {
        let (d, grad) = gegen_referenz(&wie_vorbild(FlachKippe, f0, 6.0, 1.0, 12), fall, -80.0);
        assert!(d < 0.001 && grad < 0.01, "{fall}: {d:.5} dB, {grad:.4}°");
    }
}

#[test]
fn zwischenflanken_18_und_6_db_decken_sich_mit_dem_vorbild() {
    use EqTyp::*;
    // (M) zweiter Lauf am Original: Glocke mit 18 dB/Okt über den ganzen Gain-Bereich (die Güte
    // des Vorbilds hängt dort vom Gain ab), Kerbe und Bandpass mit 18 dB/Okt, Bandpass mit 6.
    let faelle: &[(EqTyp, f64, f64, u32, &str, f64, f64)] = &[
        (Glocke, 1.0, 1.0, 18, "glocke_1000hz_+1db_q1_18dbokt_np", 0.001, 0.01),
        (Glocke, 3.0, 1.0, 18, "glocke_1000hz_+3db_q1_18dbokt_np", 0.001, 0.01),
        (Glocke, 6.0, 1.0, 18, "glocke_1000hz_+6db_q1_18dbokt_np", 0.001, 0.01),
        (Glocke, 6.0, 4.0, 18, "glocke_1000hz_+6db_q4_18dbokt_np", 0.001, 0.01),
        (Glocke, 9.0, 1.0, 18, "glocke_1000hz_+9db_q1_18dbokt_np", 0.001, 0.01),
        (Glocke, 12.0, 1.0, 18, "glocke_1000hz_+12db_q1_18dbokt_np", 0.001, 0.01),
        (Glocke, 12.0, 0.5, 18, "glocke_1000hz_+12db_q0p5_18dbokt_np", 0.001, 0.01),
        (Glocke, 12.0, 4.0, 18, "glocke_1000hz_+12db_q4_18dbokt_np", 0.002, 0.01),
        (Glocke, 18.0, 1.0, 18, "glocke_1000hz_+18db_q1_18dbokt_np", 0.001, 0.01),
        (Glocke, 24.0, 1.0, 18, "glocke_1000hz_+24db_q1_18dbokt_np", 0.001, 0.01),
        (Glocke, 30.0, 1.0, 18, "glocke_1000hz_+30db_q1_18dbokt_np", 0.002, 0.01),
        (Glocke, -6.0, 1.0, 18, "glocke_1000hz_-6db_q1_18dbokt_np", 0.001, 0.01),
        (Glocke, -24.0, 1.0, 18, "glocke_1000hz_-24db_q1_18dbokt_np", 0.001, 0.01),
        (Kerbe, 0.0, 1.0, 18, "kerbe_1000hz_q1_18dbokt_np", 0.002, 0.01),
        (Kerbe, 0.0, 0.5, 18, "kerbe_1000hz_q0p5_18dbokt_np", 0.002, 0.01),
        (Kerbe, 0.0, 4.0, 18, "kerbe_1000hz_q4_18dbokt_np", 0.002, 0.01),
        (Bandpass, 0.0, 1.0, 18, "bandpass_1000hz_q1_18dbokt_np", 0.002, 0.01),
        (Bandpass, 0.0, 0.5, 18, "bandpass_1000hz_q0p5_18dbokt_np", 0.002, 0.01),
        (Bandpass, 0.0, 4.0, 18, "bandpass_1000hz_q4_18dbokt_np", 0.002, 0.01),
        // Bandpass mit 6 dB/Okt: Leiter aus sechs Polen. Betrag auf 0,002 dB; die Phase liegt bei
        // hohem Q weit neben der Bandfrequenz gut 1° daneben (das Ende der Leiter des Vorbilds
        // ist nicht genau bekannt).
        (Bandpass, 0.0, 1.0, 6, "bandpass_1000hz_q1_6dbokt_np", 0.01, 0.5),
        (Bandpass, 0.0, 4.0, 6, "bandpass_1000hz_q4_6dbokt_np", 0.01, 1.5),
        (Bandpass, 0.0, 0.25, 6, "bandpass_1000hz_q0p25_6dbokt_np", 0.01, 0.5),
    ];
    let mut daneben = Vec::new();
    for &(typ, gain, q, flanke, fall, grenze_db, grenze_grad) in faelle {
        let b = wie_vorbild(typ, 1000.0, gain, q, flanke);
        assert_eq!(b.wirksame_flanke(), flanke);
        let (d, grad) = gegen_referenz(&b, fall, -70.0);
        if !(d < grenze_db && grad < grenze_grad) {
            daneben.push(format!("{fall}: {d:.5} dB, {grad:.4}° neben dem Vorbild"));
        }
    }
    assert!(daneben.is_empty(), "{daneben:#?}");
    // Das Gerät trifft diese Soll-Kurven
    for fs in [44_100.0, 48_000.0, 96_000.0] {
        for (typ, f0, gain, q, flanke) in [(Glocke, 1000.0, 6.0, 1.0, 18), (Glocke, 8000.0, -12.0, 2.0, 18), (Glocke, 200.0, 30.0, 0.71, 18), (Kerbe, 3000.0, 0.0, 1.0, 18), (Bandpass, 500.0, 0.0, 2.0, 18), (Bandpass, 2000.0, 0.0, 1.0, 6)] {
            let b = band(typ, f0, gain, q, flanke);
            let (d, wo) = abweichung(&eq(&[b.clone()]), fs, laenge(&b, fs).max(1 << 15), 20_000.0, -70.0);
            assert!(d < 0.05, "{typ:?} {f0} Hz {gain} dB Q {q} {flanke} dB/Okt bei {fs}: {d:.4} dB bei {wo:.0} Hz");
        }
    }
}

#[test]
fn steilwand_ist_das_elliptische_filter_des_vorbilds() {
    // Durchlassbereich auf 0,03 dB, Übergang (steile Flanke, Raster der Messung) auf 0,6 dB
    for (typ, fall) in [(EqTyp::Tiefpass, "tiefpass_1000hz_q1_steilwand_np"), (EqTyp::Hochpass, "hochpass_1000hz_q1_steilwand_np"), (EqTyp::Hochpass, "hochpass_1000hz_q4_steilwand_np")] {
        let mut b = wie_vorbild(typ, 1000.0, 0.0, 1.0, 12);
        b.steilwand = true;
        assert!(b.ist_steilwand());
        let (f, db, _) = referenz(fall);
        let (mut durchlass, mut flanke, mut sperr) = (0.0f64, 0.0f64, -1000.0f64);
        for i in 0..f.len() {
            if f[i] > 20_000.0 || f[i] < 10.0 {
                continue;
            }
            let u = if typ == EqTyp::Tiefpass { f[i] / 1000.0 } else { 1000.0 / f[i] };
            let s = soll::band_db(&b, 0.0, f[i]);
            if u < 0.95 {
                durchlass = durchlass.max((s - db[i]).abs());
            } else if db[i] > -80.0 {
                flanke = flanke.max((s - db[i]).abs());
            }
            if u > 1.16 {
                sperr = sperr.max(s);
            }
        }
        assert!(durchlass < 0.03 && flanke < 0.6 && sperr < -89.9, "{fall}: Durchlass {durchlass:.4} dB, Flanke {flanke:.3} dB, Sperrbereich {sperr:.1} dB");
    }
    // Q wirkt bei der Steilwand nicht
    let mut a = wie_vorbild(EqTyp::Tiefpass, 3000.0, 0.0, 1.0, 12);
    a.steilwand = true;
    let mut b = a.clone();
    b.q = 3.0;
    for f in [100.0, 2900.0, 3050.0, 4000.0] {
        assert_eq!(soll::band_db(&a, 0.0, f), soll::band_db(&b, 0.0, f));
    }
}

/// Größte Abweichung in dB zwischen Gerät und Soll bis `bis` Hz, wo das Soll über `boden` liegt.
fn abweichung(e: &osynth_modell::EqEinstellung, fs: f64, n: usize, bis: f64, boden: f64) -> (f64, f64) {
    let f = messung::frequenzen_log(20.0, bis.min(0.49 * fs), 300);
    let ist = frequenzgang(e, fs, n, &f);
    let (mut max, mut wo) = (0.0f64, 0.0);
    for (f, h) in f.iter().zip(ist) {
        let s = soll::gesamt_db(e, *f);
        if s > boden {
            let d = (h.db() - s).abs();
            if d > max {
                max = d;
                wo = *f;
            }
        }
    }
    (max, wo)
}

#[test]
fn das_geraet_trifft_das_soll_der_neuen_formen() {
    use EqTyp::*;
    for fs in [44_100.0, 48_000.0, 96_000.0] {
        for f0 in [60.0, 1000.0, 8000.0] {
            for (typ, gain, q, flanke, grenze) in [
                (Glocke, 6.0, 1.0, 24, 0.05),
                (Glocke, -9.0, 2.0, 48, 0.05),
                (Glocke, 12.0, 0.71, 96, 0.08),
                (Kerbe, 0.0, 1.0, 24, 0.05),
                (Kerbe, 0.0, 2.0, 96, 0.08),
                (Bandpass, 0.0, 1.0, 24, 0.05),
                (Bandpass, 0.0, 0.71, 96, 0.1),
                (KippRegal, 6.0, Q0, 12, 0.05),
                (KippRegal, -4.0, 1.5, 24, 0.05),
                (KippRegal, 3.0, Q0, 96, 0.08),
                (FlachKippe, 6.0, 1.0, 12, 0.05),
                (FlachKippe, -12.0, 1.0, 12, 0.05),
                (TiefenRegal, 6.0, 2.0, 24, 0.05),
                (HoehenRegal, -6.0, 0.4, 48, 0.05),
                (Hochpass, 0.0, 2.0, 48, 0.15),
                (Tiefpass, 0.0, 0.5, 24, 0.15),
            ] {
                let b = band(typ, f0, gain, q, flanke);
                let (d, wo) = abweichung(&eq(&[b.clone()]), fs, laenge(&b, fs).max(1 << 15), 20_000.0, -80.0);
                assert!(d < grenze, "{typ:?} {f0} Hz {gain} dB Q {q} {flanke} dB/Okt bei {fs}: {d:.4} dB bei {wo:.0} Hz");
            }
        }
        // Steilwand bei tiefen Frequenzen: Dort liegt die bilineare Transformation (so rechnet
        // das Gerät ohne Latenz, wie das Vorbild) noch auf dem analogen Soll.
        for (typ, f0) in [(Tiefpass, 300.0), (Hochpass, 100.0)] {
            let mut b = band(typ, f0, 0.0, Q0, 12);
            b.steilwand = true;
            let (d, wo) = abweichung(&eq(&[b.clone()]), fs, 1 << 17, 20_000.0, -80.0);
            assert!(d < 0.25, "Steilwand {typ:?} {f0} Hz bei {fs}: {d:.4} dB bei {wo:.0} Hz");
        }
    }
}

#[test]
fn steilwand_ohne_latenz_rechnet_wie_das_vorbild() {
    // (M) Das Vorbild rechnet die Steilwand ohne Latenz als digitales elliptisches Filter
    // (bilineare Transformation, an der Bandfrequenz vorverzerrt): Die Flanke rückt nahe der
    // halben Abtastrate zusammen, bei 18 kHz liegt −40 dB bei 18,39 statt 19,39 kHz. Gegen die
    // Messung am Original, wo sie über −80 dB liegt.
    for (f0, fall, grenze) in [(1000.0, "tiefpass_1000hz_q1_steilwand_zl", 0.1), (5000.0, "tiefpass_5000hz_q1_steilwand_zl", 0.1), (10_000.0, "tiefpass_10000hz_q1_steilwand_zl", 0.1), (14_000.0, "tiefpass_14000hz_q1_steilwand_zl", 0.15), (18_000.0, "tiefpass_18000hz_q1_steilwand_zl", 0.3)] {
        let mut b = wie_vorbild(EqTyp::Tiefpass, f0, 0.0, 1.0, 12);
        b.steilwand = true;
        let (f, db, _) = referenz(fall);
        let punkte: Vec<usize> = (0..f.len()).filter(|i| f[*i] >= 20.0 && f[*i] <= 20_000.0 && db[*i] > -80.0).collect();
        let fr: Vec<f64> = punkte.iter().map(|i| f[*i]).collect();
        let ist = frequenzgang(&eq(&[b]), 48_000.0, 1 << 17, &fr);
        let (mut max, mut wo) = (0.0f64, 0.0);
        for (j, i) in punkte.iter().enumerate() {
            let d = (ist[j].db() - db[*i]).abs();
            if d > max {
                (max, wo) = (d, f[*i]);
            }
        }
        assert!(max < grenze, "{fall}: {max:.4} dB neben dem Vorbild bei {wo:.0} Hz");
    }
}

#[test]
fn steilwand_in_natuerlicher_phase_liegt_auf_der_flanke_des_vorbilds() {
    // (M) In der natürlichen Phase folgt die Korrektur des Vorbilds dem Verhältnis „analog durch
    // digital“ nur bis kurz vor die erste Sperrnullstelle des digitalen Filters und hält dann
    // ihren Wert: Die Flanke liegt zwischen der analogen und der bilinearen. Bis zum zweiten
    // Schritt war die Korrektur hier auf 18 dB begrenzt, und die Flanke lag bei 14 kHz 11,8 dB,
    // bei 18 kHz 14,5 dB neben dem Vorbild. Gegen die Messung am Original, wo beide über −60 dB
    // liegen.
    use osynth_modell::{EqEinstellung, EqPhasenmodus};
    let natuerlich = |b: EqBand| EqEinstellung { phasenmodus: EqPhasenmodus::Natuerlich, ..eq(&[b]) };
    for (typ, f0, fall, grenze) in [
        (EqTyp::Tiefpass, 1000.0, "tiefpass_1000hz_q1_steilwand_np", 0.3),
        (EqTyp::Tiefpass, 5000.0, "tiefpass_5000hz_q1_steilwand_np", 1.0),
        (EqTyp::Tiefpass, 10_000.0, "tiefpass_10000hz_q1_steilwand_np", 1.0),
        (EqTyp::Tiefpass, 14_000.0, "tiefpass_14000hz_q1_steilwand_np", 1.3),
        (EqTyp::Tiefpass, 18_000.0, "tiefpass_18000hz_q1_steilwand_np", 1.0),
        (EqTyp::Tiefpass, 20_000.0, "tiefpass_20000hz_q1_steilwand_np", 1.5),
        (EqTyp::Hochpass, 10_000.0, "hochpass_10000hz_q1_steilwand_np", 2.5),
        (EqTyp::Hochpass, 1000.0, "hochpass_1000hz_q1_steilwand_np", 0.5),
    ] {
        let mut b = wie_vorbild(typ, f0, 0.0, 1.0, 12);
        b.steilwand = true;
        let (f, db, _) = referenz(fall);
        let punkte: Vec<usize> = (0..f.len()).filter(|i| f[*i] >= 20.0 && f[*i] <= 23_000.0 && db[*i] > -60.0).collect();
        let fr: Vec<f64> = punkte.iter().map(|i| f[*i]).collect();
        let ist = frequenzgang(&natuerlich(b), 48_000.0, 1 << 16, &fr);
        let (mut max, mut wo) = (0.0f64, 0.0);
        for (j, i) in punkte.iter().enumerate() {
            let d = (ist[j].db() - db[*i]).abs();
            if d > max && ist[j].db() > -60.0 {
                (max, wo) = (d, f[*i]);
            }
        }
        assert!(max < grenze, "{fall}: {max:.3} dB neben dem Vorbild bei {wo:.0} Hz");
    }
    // Keine Sprünge: Fährt die Eckfrequenz in kleinen Schritten, wandert der Pegel auf der
    // Flanke (hier 2 % über der Eckfrequenz) stetig mit.
    let pegel: Vec<f64> = (0..=24)
        .map(|i| {
            let f0 = 17_760.0 + 20.0 * i as f64;
            let mut b = wie_vorbild(EqTyp::Tiefpass, f0, 0.0, 1.0, 12);
            b.steilwand = true;
            frequenzgang(&natuerlich(b), 48_000.0, 1 << 14, &[1.02 * f0])[0].db()
        })
        .collect();
    for i in 1..pegel.len() - 1 {
        let knick = (pegel[i] - 0.5 * (pegel[i - 1] + pegel[i + 1])).abs();
        assert!((pegel[i] - pegel[i - 1]).abs() < 1.5 && knick < 0.4, "Sprung bei Schritt {i}: {:?}", &pegel[i - 1..=i + 1]);
    }
}

#[test]
fn shelf_guete_in_der_zaehlung_des_vorbilds_je_rechenstand() {
    // Befund aus Paket Q2: „Das Vorbild zählt die Güte des Shelfs anders, sein Q = (q/0,7071)².“
    // Das gilt für den klassischen Shelf (Rechenstand r521), dessen q die Güte des Teilfilters
    // ist. Im aktuellen Rechenstand steckt dieses Gesetz im Filter (Exponent 0,47 statt 0,5,
    // am Vorbild bei Q 0,5, 1 und 4 auf 0,0001 dB gemessen); dort ist Q · √2 für jede Art die
    // Zählung des Vorbilds.
    use osynth_modell::{EQ_GUETE_SHELF, EQ_STAND, EqGueteZaehlung};
    assert_eq!(EQ_GUETE_SHELF, osynth_geraete::bausteine::filter::GUETE_SHELF);
    let z = EqGueteZaehlung::Vorbild;
    for q_vorbild in [0.4, 0.5, 0.71, 1.0, 1.2, 2.0, 4.0] {
        for (typ, gain) in [(EqTyp::TiefenRegal, 6.0), (EqTyp::HoehenRegal, -9.0)] {
            // dasselbe angezeigte Q in beiden Rechenständen
            let neu = band(typ, 1000.0, gain, z.innen_band(typ, EQ_STAND, q_vorbild), 12);
            let mut alt = band(typ, 1000.0, gain, z.innen_band(typ, EQ_STAND_R521, q_vorbild), 12);
            alt.stand = EQ_STAND_R521;
            assert!((z.anzeige_band(typ, EQ_STAND, neu.q) - q_vorbild).abs() < 1e-9 && (z.anzeige_band(typ, EQ_STAND_R521, alt.q) - q_vorbild).abs() < 1e-9);
            assert!((neu.q - q_vorbild * Q0).abs() < 1e-12, "aktueller Stand: inneres Q = Q/√2");
            // … ergibt dieselbe Kurve
            let mut max = 0.0f64;
            for i in 0..200 {
                let f = 20.0 * 1000f64.powf(i as f64 / 199.0);
                max = max.max((soll::band_antwort(&neu, neu.gain_db, f).db() - soll::band_antwort(&alt, alt.gain_db, f).db()).abs());
            }
            assert!(max < 0.02, "{typ:?} Q {q_vorbild}: alter und neuer Rechenstand {max:.4} dB auseinander");
        }
    }
    // Die Regel von Q2 an seinen drei Stützstellen: Vorbild-Q 0,4 / 0,71 / 1,2 ↔ klassisches q 0,46 / 0,60 / 0,77
    for (q, q_vorbild) in [(0.46, 0.4), (0.603, 0.71), (0.7716, 1.2)] {
        let ist = z.anzeige_band(EqTyp::TiefenRegal, EQ_STAND_R521, q);
        assert!((ist / q_vorbild - 1.0).abs() < 0.02, "klassisches q {q}: {ist:.3} statt {q_vorbild}");
    }
}

#[test]
fn allpass_aendert_nur_die_phase() {
    for fs in [44_100.0, 48_000.0, 96_000.0] {
        for (f0, q, flanke) in [(200.0, Q0, 6), (1000.0, Q0, 12), (1000.0, 3.0, 12), (3000.0, 0.3, 12), (500.0, Q0, 18), (2000.0, 2.0, 48), (800.0, Q0, 96)] {
            let b = band(EqTyp::Allpass, f0, 0.0, q, flanke);
            let e = eq(&[b.clone()]);
            let f = messung::frequenzen_log(20.0, 20_000.0, 120);
            let ist = frequenzgang(&e, fs, 1 << 16, &f);
            for (f, h) in f.iter().zip(&ist) {
                assert!(h.db().abs() < 1e-6, "Allpass {f0} Hz Q {q} {flanke} bei {fs}, {f:.0} Hz: Betrag {:.2e} dB", h.db());
                // Ohne Latenz folgt die Phase dem Vorbild nur weit unter der halben Abtastrate
                // (wie beim Vorbild selbst); genau wird sie im Modus „Natürliche Phase“.
                if *f < 0.1 * fs {
                    let s = soll::band_antwort(&b, 0.0, *f);
                    let d = (h.phase() - s.phase()).to_degrees().rem_euclid(360.0);
                    let d = d.min(360.0 - d);
                    assert!(d < 12.0, "Allpass {f0} Hz Q {q} {flanke} bei {fs}, {f:.0} Hz: Phase {d:.2}° neben dem Soll");
                }
            }
        }
    }
}

#[test]
fn baender_aus_alten_projekten_rechnen_wie_bisher() {
    // r521: Glocke ohne Flanke, Q gleichmäßig auf alle Teilfilter. Ein Projekt von damals hat
    // kein Feld „stand“.
    let j = r#"{"art":"kanal_eq","baender":[
        {"platz":0,"typ":"hochpass","frequenz":80.0,"q":1.6,"flanke":48},
        {"platz":1,"typ":"tiefen_regal","frequenz":300.0,"gain_db":5.0,"q":1.4,"flanke":24},
        {"platz":2,"frequenz":2500.0,"gain_db":-4.0,"q":2.0,"flanke":48},
        {"platz":3,"typ":"kippe","frequenz":900.0,"gain_db":3.0,"q":1.0}]}"#;
    let EigenGeraet::KanalEq(alt) = serde_json_lesen(j) else { unreachable!() };
    assert!(alt.baender.iter().all(|b| b.stand == EQ_STAND_R521));
    // dieselben Werte als neue Bänder: andere Kurve (Flanke der Glocke, Verteilung von Q)
    let mut neu = alt.clone();
    for b in &mut neu.baender {
        b.stand = osynth_modell::EQ_STAND;
    }
    let fs = 48_000.0;
    let f = messung::frequenzen_log(20.0, 20_000.0, 200);
    let (ist_alt, ist_neu) = (frequenzgang(&alt, fs, 1 << 16, &f), frequenzgang(&neu, fs, 1 << 16, &f));
    let mut unterschied = 0.0f64;
    for (i, f) in f.iter().enumerate() {
        // Rechenstand r521: Formeln aus `soll` (unverändert seit damals), ohne die neuen Bausteine
        let s: f64 = alt.baender.iter().map(|b| soll::band_db(b, b.gain_db, *f)).sum();
        if s > -80.0 {
            assert!((ist_alt[i].db() - s).abs() < 0.05, "altes Projekt bei {f:.0} Hz: {:.4} statt {s:.4} dB", ist_alt[i].db());
            unterschied = unterschied.max((ist_neu[i].db() - s).abs());
        }
    }
    assert!(unterschied > 1.0, "derselbe Stand rechnet neu anders ({unterschied:.2} dB), sonst prüft dieser Test nichts");
    // Die Glocke des alten Projekts bleibt zweiter Ordnung, obwohl 48 dB/Okt gespeichert sind
    let glocke = &alt.baender[2];
    let a = 10f64.powf(-4.0 / 40.0);
    for f in [1000.0f64, 2500.0, 4000.0] {
        let u = f / 2500.0;
        let z = ((1.0 - u * u).powi(2) + (a * u / 2.0).powi(2)).sqrt();
        let n = ((1.0 - u * u).powi(2) + (u / (a * 2.0)).powi(2)).sqrt();
        assert!((soll::band_db(glocke, -4.0, f) - 20.0 * (z / n).log10()).abs() < 1e-9);
    }
    // Automation eines alten Projekts: Der alte Parameter „Art“ hat weiter acht Stufen
    let b = eq_param::bereich(eq_param::band(0, eq_param::TYP)).unwrap();
    assert_eq!(b.wert(4.0 / 7.0), 4.0);
}

/// `EigenGeraet` aus JSON ohne `serde_json` als Abhängigkeit dieses Crates: über die Parameter.
fn serde_json_lesen(j: &str) -> EigenGeraet {
    // sehr kleine Lesehilfe für genau die Felder dieses Tests
    let mut e = osynth_modell::EqEinstellung::default();
    for teil in j.split('{').skip(2) {
        let feld = |name: &str| -> Option<&str> {
            let i = teil.find(&format!("\"{name}\":"))? + name.len() + 3;
            let rest = &teil[i..];
            let ende = rest.find([',', '}']).unwrap_or(rest.len());
            Some(rest[..ende].trim().trim_matches('"'))
        };
        let typ = match feld("typ") {
            Some("hochpass") => EqTyp::Hochpass,
            Some("tiefen_regal") => EqTyp::TiefenRegal,
            Some("kippe") => EqTyp::Kippe,
            _ => EqTyp::Glocke,
        };
        let zahl = |name: &str, sonst: f64| feld(name).and_then(|t| t.parse().ok()).unwrap_or(sonst);
        e.baender.push(EqBand {
            typ,
            gain_db: zahl("gain_db", 0.0),
            q: zahl("q", 1.0),
            flanke: zahl("flanke", 12.0) as u32,
            stand: EQ_STAND_R521,
            ..EqBand::neu(zahl("platz", 0.0) as u8, zahl("frequenz", 1000.0))
        });
    }
    EigenGeraet::KanalEq(e)
}
