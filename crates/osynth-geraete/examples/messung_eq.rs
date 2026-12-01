//! Messbericht des Kanal-EQ: misst das echte Gerät über `Instanz::prozess` und schreibt die
//! Zahlen als JSON und CSV nach `docs/messungen/geraete/eq/` (oder in den Ordner aus dem ersten
//! Argument). Die Bilder dazu zeichnet `tools/geraete_kurven.py`.
//!
//! ```text
//! cargo run --release -p osynth-geraete --example messung_eq
//! python3 tools/geraete_kurven.py
//! ```
//!
//! Alles rechnet offline; es wird nichts abgespielt.
use osynth_geraete::bausteine::denormal::Schutz;
use osynth_geraete::bausteine::filter::{Art, Entwerfer, Kaskade, Vorgabe};
use osynth_geraete::eq::band::gewicht;
use osynth_geraete::eq::{band::vorgabe, dynamik, soll};
use osynth_geraete::messung::{self, Json};
use osynth_geraete::{Geteilt, Instanz};
use osynth_modell::{DynQuelle, EQ_BAENDER, EQ_FLANKEN, EigenGeraet, EqBand, EqEinstellung, EqKanal, EqTyp};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

const BLOCK: usize = 512;
const RATEN: [f64; 3] = [44_100.0, 48_000.0, 96_000.0];

fn eq(baender: &[EqBand]) -> EqEinstellung {
    let mut e = EqEinstellung::default();
    for (i, b) in baender.iter().enumerate() {
        e.baender.push(EqBand { platz: i as u8, ..b.clone() });
    }
    e
}

fn band(typ: EqTyp, frequenz: f64, gain_db: f64, q: f64, flanke: u32) -> EqBand {
    EqBand { typ, gain_db, q, flanke, ..EqBand::neu(0, frequenz) }
}

fn instanz(e: &EqEinstellung, fs: f64) -> (Arc<Geteilt>, Instanz) {
    let g = Geteilt::neu(&EigenGeraet::KanalEq(e.clone()));
    let i = Instanz::neu(g.clone(), fs, BLOCK);
    (g, i)
}

fn durchlauf(inst: &mut Instanz, l: &mut [f32], r: &mut [f32], sc: Option<&[f32]>, block: usize) {
    let n = l.len();
    let mut pos = 0;
    while pos < n {
        let bis = (pos + block).min(n);
        inst.prozess(&mut l[pos..bis], &mut r[pos..bis], sc.map(|s| [&s[pos..bis], &s[pos..bis]]));
        pos = bis;
    }
}

fn rauschen(n: usize, amplitude: f32, saat: u64) -> Vec<f32> {
    let mut z = saat.wrapping_mul(0x9E3779B97F4A7C15) | 1;
    (0..n)
        .map(|_| {
            z ^= z << 13;
            z ^= z >> 7;
            z ^= z << 17;
            ((z >> 40) as f32 / (1u64 << 23) as f32 - 1.0) * amplitude
        })
        .collect()
}

fn laenge(b: &EqBand, fs: f64) -> usize {
    let perioden = 40.0 * b.q.max(1.0) * (b.ordnung() as f64 / 2.0).max(1.0) * 10f64.powf(b.gain_db.abs() / 40.0);
    ((perioden / b.frequenz.min(fs / 4.0) * fs) as usize).clamp(1 << 14, 1 << 19).next_power_of_two()
}

/// Zahl mit deutschem Komma (für Texte in den Tabellen)
fn de(v: f64) -> String {
    format!("{v}").replace('.', ",")
}

fn rund(v: f64, stellen: i32) -> f64 {
    let f = 10f64.powi(stellen);
    (v * f).round() / f
}

// ---------------------------------------------------------------------------
// Frequenzgang
// ---------------------------------------------------------------------------

struct Gang {
    f: Vec<f64>,
    ist_db: Vec<f64>,
    soll_db: Vec<f64>,
    ist_phase: Vec<f64>,
    soll_phase: Vec<f64>,
}

/// Frequenzgang eines Bands am Gerät (Impuls der Höhe 0,5 auf beiden Kanälen, linker Kanal).
fn gang(b: &EqBand, fs: f64, punkte: usize) -> Gang {
    let e = eq(&[b.clone()]);
    let (_g, mut inst) = instanz(&e, fs);
    let n = laenge(b, fs);
    let mut l = messung::impuls(0.5, n);
    let mut r = l.clone();
    durchlauf(&mut inst, &mut l, &mut r, None, BLOCK);
    let f = messung::frequenzen_log(20.0, 0.499 * fs, punkte);
    let h = messung::frequenzgang(&l, 0.5, &f, fs);
    let s: Vec<_> = f.iter().map(|f| soll::band_antwort(b, b.gain_db, *f)).collect();
    Gang { ist_db: h.iter().map(|h| h.db()).collect(), soll_db: s.iter().map(|s| s.db()).collect(), ist_phase: h.iter().map(|h| h.phase()).collect(), soll_phase: s.iter().map(|s| s.phase()).collect(), f }
}

/// Größte Abweichung in dB bis `bis` Hz, wo das Soll über `boden` liegt: (Abweichung, Frequenz).
fn abweichung(g: &Gang, bis: f64, boden: f64) -> (f64, f64) {
    let mut max = (0.0f64, 0.0);
    for i in 0..g.f.len() {
        if g.f[i] <= bis && g.soll_db[i] > boden {
            let d = (g.ist_db[i] - g.soll_db[i]).abs();
            if d > max.0 {
                max = (d, g.f[i]);
            }
        }
    }
    max
}

fn faelle() -> Vec<(EqTyp, f64, f64, u32, bool)> {
    // (Art, Gain, Q, Flanke, Kurve ins Bild)
    let mut v = vec![
        (EqTyp::Glocke, 6.0, 1.0, 12, true),
        (EqTyp::Glocke, -12.0, 4.0, 12, false),
        (EqTyp::Glocke, 12.0, 0.71, 12, false),
        (EqTyp::Glocke, 18.0, 8.0, 12, false),
        (EqTyp::TiefenRegal, 6.0, 0.71, 12, true),
        (EqTyp::TiefenRegal, -9.0, 0.71, 24, false),
        (EqTyp::TiefenRegal, 6.0, 1.5, 12, false),
        (EqTyp::HoehenRegal, 6.0, 0.71, 12, true),
        (EqTyp::HoehenRegal, -9.0, 0.71, 24, false),
        (EqTyp::HoehenRegal, 12.0, 0.71, 6, false),
        (EqTyp::HoehenRegal, 6.0, 0.71, 96, false),
        (EqTyp::Kerbe, 0.0, 4.0, 12, true),
        (EqTyp::Bandpass, 0.0, 2.0, 12, true),
        (EqTyp::Kippe, 6.0, 1.0, 12, true),
        (EqTyp::Kippe, -6.0, 1.0, 12, false),
        (EqTyp::Hochpass, 0.0, 2.0, 12, false),
        (EqTyp::Tiefpass, 0.0, 2.0, 12, false),
    ];
    for flanke in EQ_FLANKEN {
        v.push((EqTyp::Hochpass, 0.0, 0.71, flanke, flanke == 24));
        v.push((EqTyp::Tiefpass, 0.0, 0.71, flanke, flanke == 24));
    }
    v
}

fn frequenzgaenge(ziel: &Path) -> Json {
    let mut kurven = Vec::new();
    let mut zeilen = Vec::new();
    let mut tabelle = Vec::new();
    let mut flanken = Vec::new();
    for fs in RATEN {
        let ent = Entwerfer::neu(fs);
        let ohne = Entwerfer::ohne_korrektur(fs);
        for (typ, gain, q, flanke, bild) in faelle() {
            for f0 in [30.0, 1000.0, 10_000.0, 16_000.0, 20_000.0] {
                let b = band(typ, f0, gain, q, flanke);
                let g = gang(&b, fs, 400);
                // Kerbe: nahe der Nullstelle sagt eine Abweichung in dB nichts
                let boden = if typ == EqTyp::Kerbe { -30.0 } else { -80.0 };
                let (a20, wo20) = abweichung(&g, 20_000.0, boden);
                let (any, _) = abweichung(&g, 0.499 * fs, boden);
                // zum Vergleich: derselbe Entwurf ohne Korrekturabschnitt (gerechnet, nicht gemessen)
                let v = vorgabe(&b, gain);
                let (satz, satz_ohne) = (ent.satz(&v), ohne.satz(&v));
                let mut a_ohne: f64 = 0.0;
                for (f, s) in g.f.iter().zip(&g.soll_db) {
                    if *f <= 20_000.0 && *s > boden {
                        a_ohne = a_ohne.max((satz_ohne.antwort(*f, fs).db() - s).abs());
                    }
                }
                tabelle.push(Json::objekt([
                    ("abtastrate", fs.into()),
                    ("art", typ.name().into()),
                    ("frequenz", f0.into()),
                    ("gain_db", gain.into()),
                    ("q", q.into()),
                    ("flanke", (flanke as usize).into()),
                    ("abweichung_bis_20k_db", rund(a20, 5).into()),
                    ("bei_hz", rund(wo20, 0).into()),
                    ("abweichung_bis_nyquist_db", rund(any, 4).into()),
                    ("ohne_korrektur_bis_20k_db", rund(a_ohne, 4).into()),
                    ("abschnitte", satz.abschnitte().into()),
                ]));
                zeilen.push(vec![fs, typ as u8 as f64, f0, gain, q, flanke as f64, a20, wo20, any, a_ohne, satz.abschnitte() as f64]);
                if bild {
                    // jede zweite Stützstelle reicht für das Bild
                    let jede = |x: &[f64], st: i32| -> Vec<f64> { x.iter().step_by(2).map(|v| rund(*v, st)).collect() };
                    kurven.push(Json::objekt([
                        ("abtastrate", fs.into()),
                        ("art", typ.name().into()),
                        ("frequenz", f0.into()),
                        ("gain_db", gain.into()),
                        ("q", q.into()),
                        ("flanke", (flanke as usize).into()),
                        ("f", jede(&g.f, 1).into()),
                        ("ist_db", jede(&g.ist_db, 4).into()),
                        ("soll_db", jede(&g.soll_db, 4).into()),
                        // nur für das Bild „Korrektur“ nötig
                        ("ohne_korrektur_db", if fs == 44_100.0 && matches!(typ, EqTyp::Glocke | EqTyp::HoehenRegal) { g.f.iter().step_by(2).map(|f| rund(satz_ohne.antwort(*f, fs).db(), 4)).collect::<Vec<f64>>().into() } else { Json::Null }),
                    ]));
                }
                if matches!(typ, EqTyp::Tiefpass | EqTyp::Hochpass) && q == 0.71 && f0 == 1000.0 && fs == 48_000.0 {
                    flanken.push(Json::objekt([
                        ("art", typ.name().into()),
                        ("flanke", (flanke as usize).into()),
                        ("f", g.f.iter().step_by(2).map(|v| rund(*v, 1)).collect::<Vec<f64>>().into()),
                        ("ist_db", g.ist_db.iter().step_by(2).map(|v| rund(*v, 3)).collect::<Vec<f64>>().into()),
                        ("soll_db", g.soll_db.iter().step_by(2).map(|v| rund(*v, 3)).collect::<Vec<f64>>().into()),
                    ]));
                }
            }
        }
        eprintln!("Frequenzgänge bei {fs} Hz gemessen");
    }
    messung::csv_schreiben(
        &ziel.join("abweichungen.csv"),
        &["abtastrate", "art", "frequenz", "gain_db", "q", "flanke", "abweichung_bis_20k_db", "bei_hz", "abweichung_bis_nyquist_db", "ohne_korrektur_bis_20k_db", "abschnitte"],
        &zeilen,
    )
    .unwrap();
    // Phase: Abweichung vom Vorbild in Grad
    let mut phase = Vec::new();
    for fs in RATEN {
        for b in [band(EqTyp::Glocke, 1000.0, 6.0, 1.0, 12), band(EqTyp::Glocke, 10_000.0, 6.0, 1.0, 12), band(EqTyp::HoehenRegal, 10_000.0, 6.0, 0.71, 12), band(EqTyp::Hochpass, 80.0, 0.0, 0.71, 24)] {
            let g = gang(&b, fs, 300);
            let abw = |bis: f64| -> f64 {
                let mut m: f64 = 0.0;
                for i in 0..g.f.len() {
                    if g.f[i] <= bis && g.soll_db[i] > -60.0 {
                        let d = (g.ist_phase[i] - g.soll_phase[i]).to_degrees();
                        m = m.max(((d + 180.0).rem_euclid(360.0) - 180.0).abs());
                    }
                }
                m
            };
            phase.push(Json::objekt([("abtastrate", fs.into()), ("art", b.typ.name().into()), ("frequenz", b.frequenz.into()), ("gain_db", b.gain_db.into()), ("q", b.q.into()), ("flanke", (b.flanke as usize).into()), ("bis_5k_grad", rund(abw(5000.0), 3).into()), ("bis_10k_grad", rund(abw(10_000.0), 3).into()), ("bis_20k_grad", rund(abw(20_000.0), 3).into())]));
        }
    }
    Json::objekt([("faelle", Json::Liste(tabelle)), ("kurven", Json::Liste(kurven)), ("flanken", Json::Liste(flanken)), ("phase", Json::Liste(phase))])
}

// ---------------------------------------------------------------------------
// Durchlass, Latenz
// ---------------------------------------------------------------------------

fn durchlass() -> Json {
    let fs = 44_100.0;
    let (roh_l, roh_r) = (rauschen(100_000, 0.9, 1), rauschen(100_000, 0.9, 2));
    let mut liste = Vec::new();
    let mut pruefe = |name: &str, e: &EqEinstellung, l0: &[f32], r0: &[f32]| {
        let (_g, mut inst) = instanz(e, fs);
        let (mut l, mut r) = (l0.to_vec(), r0.to_vec());
        durchlauf(&mut inst, &mut l, &mut r, None, 256);
        let gleich = l.iter().zip(l0).chain(r.iter().zip(r0)).all(|(a, b)| a.to_bits() == b.to_bits());
        let diff = l.iter().zip(l0).chain(r.iter().zip(r0)).map(|(a, b)| (*a as f64 - *b as f64).abs()).fold(0.0, f64::max);
        liste.push(Json::objekt([("fall", name.into()), ("bitgleich", gleich.into()), ("groesste_abweichung_db", if diff > 0.0 { messung::db(diff).into() } else { Json::Null })]));
    };
    pruefe("ohne Bänder, Ausgang 0 dB", &eq(&[]), &roh_l, &roh_r);
    let mut null = eq(&[
        band(EqTyp::Glocke, 1000.0, 0.0, 1.0, 12),
        band(EqTyp::HoehenRegal, 8000.0, 0.0, 0.71, 24),
        band(EqTyp::TiefenRegal, 100.0, 0.0, 0.71, 12),
        band(EqTyp::Kippe, 600.0, 0.0, 1.0, 12),
        band(EqTyp::Glocke, 3000.0, 0.0, 2.0, 12),
        band(EqTyp::Glocke, 300.0, 0.0, 2.0, 12),
    ]);
    null.baender[4].kanal = EqKanal::Mitte;
    null.baender[5].kanal = EqKanal::Links;
    pruefe("sechs Bänder mit 0 dB Gain (Glocke, Shelf, Kippe; Stereo, Mitte, Links)", &null, &roh_l, &roh_r);
    let mut aus = eq(&[band(EqTyp::Glocke, 1000.0, 9.0, 1.0, 12), band(EqTyp::Hochpass, 100.0, 0.0, 0.71, 48)]);
    aus.baender[0].an = false;
    aus.baender[1].an = false;
    pruefe("Bänder angelegt, aber ausgeschaltet", &aus, &roh_l, &roh_r);
    let mut skala = eq(&[band(EqTyp::Glocke, 1000.0, 9.0, 1.0, 12), band(EqTyp::HoehenRegal, 5000.0, -6.0, 0.71, 12)]);
    skala.skalierung = 0.0;
    pruefe("Gain-Skalierung 0 %", &skala, &roh_l, &roh_r);
    // Mitte-Band, Signal nur in der Seite (L = −R): das Band darf nichts ändern
    let gegen: Vec<f32> = roh_l.iter().map(|v| -v).collect();
    let mut mitte = eq(&[band(EqTyp::Glocke, 1000.0, 9.0, 1.0, 12)]);
    mitte.baender[0].kanal = EqKanal::Mitte;
    pruefe("Glocke +9 dB nur auf der Mitte, Signal nur in der Seite", &mitte, &roh_l, &gegen);
    let mut links = eq(&[band(EqTyp::Glocke, 1000.0, 9.0, 1.0, 12)]);
    links.baender[0].kanal = EqKanal::Links;
    let (_g, mut inst) = instanz(&links, fs);
    let (mut l, mut r) = (roh_l.clone(), roh_r.clone());
    durchlauf(&mut inst, &mut l, &mut r, None, 256);
    liste.push(Json::objekt([("fall", "Glocke +9 dB nur links: rechter Kanal".into()), ("bitgleich", (r == roh_r).into()), ("groesste_abweichung_db", Json::Null)]));
    // Latenz
    let e = eq(&[band(EqTyp::Glocke, 1000.0, 6.0, 1.0, 12), band(EqTyp::Tiefpass, 12_000.0, 0.0, 0.71, 96)]);
    let (_g, inst) = instanz(&e, 48_000.0);
    Json::objekt([("faelle", Json::Liste(liste)), ("latenz_samples", inst.latenz().into()), ("latenz_laut_modell", osynth_geraete::latenz(&EigenGeraet::KanalEq(e), 48_000.0).into())])
}

// ---------------------------------------------------------------------------
// THD+N
// ---------------------------------------------------------------------------

fn typisch() -> EqEinstellung {
    eq(&[
        band(EqTyp::Hochpass, 40.0, 0.0, 0.71, 24),
        band(EqTyp::TiefenRegal, 120.0, 3.0, 0.71, 12),
        band(EqTyp::Glocke, 250.0, -4.0, 1.4, 12),
        band(EqTyp::Glocke, 800.0, 2.5, 1.0, 12),
        band(EqTyp::Glocke, 2400.0, -3.0, 2.0, 12),
        band(EqTyp::Glocke, 5000.0, 4.0, 1.0, 12),
        band(EqTyp::HoehenRegal, 9000.0, 5.0, 0.71, 12),
        band(EqTyp::Tiefpass, 18_000.0, 0.0, 0.71, 12),
    ])
}

fn thd() -> Json {
    let mut liste = Vec::new();
    let mut messe = |name: &str, e: &EqEinstellung, fs: f64, freq: f64, pegel: f64, sekunden: f64| {
        let (_g, mut inst) = instanz(e, fs);
        let n = (sekunden * fs) as usize;
        let ein = messung::sinus(freq, fs, 10f64.powf(pegel / 20.0), n);
        let (mut l, mut r) = (ein.clone(), ein.clone());
        durchlauf(&mut inst, &mut l, &mut r, None, 256);
        let m = (2.0 * fs) as usize;
        liste.push(Json::objekt([
            ("einstellung", name.into()),
            ("abtastrate", fs.into()),
            ("ton_hz", freq.into()),
            ("pegel_dbfs", pegel.into()),
            ("thd_n_db", rund(messung::db(messung::thd_n(&l[n - m..], freq, fs)), 1).into()),
            ("eingang_thd_n_db", rund(messung::db(messung::thd_n(&ein[n - m..], freq, fs)), 1).into()),
        ]));
    };
    for fs in RATEN {
        for freq in [1000.0, 50.0] {
            for pegel in [-1.0, -60.0] {
                messe("typisch (8 Bänder)", &typisch(), fs, freq, pegel, 4.0);
            }
        }
    }
    for (fs, f0, q) in [(96_000.0, 30.0, 10.0), (192_000.0, 20.0, 30.0), (96_000.0, 50.0, 40.0)] {
        let e = eq(&[band(EqTyp::Glocke, f0, 12.0, q, 12), band(EqTyp::Glocke, f0 * 1.5, -9.0, q, 12)]);
        for pegel in [-13.0, -60.0] {
            messe(&format!("Glocke {} Hz +12 dB Q {} und Glocke {} Hz −9 dB Q {}", de(f0), de(q), de(f0 * 1.5), de(q)), &e, fs, f0, pegel, 30.0);
        }
    }
    // Stille hinein: was kommt heraus?
    let (_g, mut inst) = instanz(&typisch(), 48_000.0);
    let (mut l, mut r) = (vec![0.0f32; 96_000], vec![0.0f32; 96_000]);
    durchlauf(&mut inst, &mut l, &mut r, None, 256);
    Json::objekt([("messungen", Json::Liste(liste)), ("rauschen_bei_stille_spitze", messung::spitze(&l).max(messung::spitze(&r)).into())])
}

// ---------------------------------------------------------------------------
// Parameterfahrten
// ---------------------------------------------------------------------------

fn fahren(e: &EqEinstellung, fs: f64, freq: f64, amp: f64, n: usize, block: usize, mut fahrt: impl FnMut(usize, &mut EqEinstellung)) -> Vec<f32> {
    let (g, mut inst) = instanz(e, fs);
    let mut e = e.clone();
    let mut l = messung::sinus(freq, fs, amp, n);
    let mut r = l.clone();
    let (mut pos, mut nr) = (0, 0);
    while pos < n {
        let bis = (pos + block).min(n);
        fahrt(nr, &mut e);
        g.abgleichen(&EigenGeraet::KanalEq(e.clone()));
        inst.prozess(&mut l[pos..bis], &mut r[pos..bis], None);
        pos = bis;
        nr += 1;
    }
    l
}

/// Spektrum in dB für das Bild: Höchstwert je Frequenzschritt (240 Schritte, logarithmisch).
fn spektrum_bild(x: &[f32], fs: f64) -> (Vec<f64>, Vec<f64>) {
    let s = messung::spektrum(x);
    let linie = fs / x.len() as f64;
    let kanten = messung::frequenzen_log(20.0, 0.5 * fs, 241);
    let (mut f, mut d) = (Vec::new(), Vec::new());
    for k in kanten.windows(2) {
        let (a, b) = ((k[0] / linie) as usize, ((k[1] / linie) as usize).min(s.len() - 1));
        if b >= a {
            let m = s[a..=b].iter().fold(0.0f64, |m, v| m.max(*v));
            f.push(rund((k[0] * k[1]).sqrt(), 1));
            d.push(rund(messung::db(m).max(-200.0), 1));
        }
    }
    (f, d)
}

fn fahrten() -> Json {
    let fs = 48_000.0;
    let n = 1 << 16;
    let mut liste = Vec::new();
    let mut bilder = Vec::new();
    for block in [64usize, 512] {
        let bloecke = n / block;
        let mut dazu = |name: &str, ton: f64, aus: Vec<f32>, bild: bool| {
            let z = messung::zipper_db(&aus, ton, fs, 300.0);
            let sprung = aus.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
            liste.push(Json::objekt([("fahrt", name.into()), ("block", block.into()), ("ton_hz", ton.into()), ("zipper_db", rund(z, 1).into()), ("groesster_sprung", rund(sprung as f64, 5).into())]));
            if bild && block == 64 {
                let (f, d) = spektrum_bild(&aus, fs);
                bilder.push(Json::objekt([("fahrt", name.into()), ("f", f.into()), ("db", d.into())]));
            }
        };
        let e = eq(&[band(EqTyp::Glocke, 1000.0, -12.0, 2.0, 12)]);
        dazu(
            "Gain einer Glocke (1 kHz, Q 2) von −12 auf +12 dB und zurück in 1,4 s",
            1000.0,
            fahren(&e, fs, 1000.0, 0.1, n, block, |nr, e| e.baender[0].gain_db = -12.0 + 24.0 * (1.0 - (2.0 * nr as f64 / bloecke as f64 - 1.0).abs())),
            true,
        );
        let e = eq(&[band(EqTyp::Glocke, 250.0, 12.0, 4.0, 12)]);
        dazu("Frequenz einer Glocke (+12 dB, Q 4) von 250 Hz auf 4 kHz in 1,4 s, über den Ton hinweg", 1000.0, fahren(&e, fs, 1000.0, 0.1, n, block, |nr, e| e.baender[0].frequenz = 250.0 * 16f64.powf(nr as f64 / bloecke as f64)), true);
        let e = eq(&[band(EqTyp::Glocke, 1500.0, 12.0, 0.3, 12)]);
        dazu("Q einer Glocke (1,5 kHz, +12 dB) von 0,3 auf 18 in 1,4 s", 1000.0, fahren(&e, fs, 1000.0, 0.1, n, block, |nr, e| e.baender[0].q = 0.3 * 60f64.powf(nr as f64 / bloecke as f64)), false);
        let e = eq(&[band(EqTyp::HoehenRegal, 9000.0, -12.0, 0.71, 12)]);
        dazu("Gain eines Höhen-Shelfs (9 kHz) von −12 auf +12 dB in 1,4 s, Ton 12 kHz", 12_000.0, fahren(&e, fs, 12_000.0, 0.1, n, block, |nr, e| e.baender[0].gain_db = -12.0 + 24.0 * nr as f64 / bloecke as f64), false);
        let e = eq(&[band(EqTyp::Glocke, 1000.0, 9.0, 1.0, 12)]);
        dazu(
            "Ausgang von −18 auf +6 dB und Skalierung von 0 auf 200 % in 1,4 s",
            1000.0,
            fahren(&e, fs, 1000.0, 0.1, n, block, |nr, e| {
                e.ausgang_db = -18.0 + 24.0 * nr as f64 / bloecke as f64;
                e.skalierung = 2.0 * nr as f64 / bloecke as f64;
            }),
            false,
        );
        // Reglersprünge: alle 160 ms springen Gain, Frequenz und Ausgang
        let e = eq(&[band(EqTyp::Glocke, 200.0, 0.0, 1.0, 12)]);
        let je = (0.16 * fs) as usize / block;
        dazu(
            "Sprünge: Gain 0/+18/−18/+6 dB, Frequenz 200/800/100/200 Hz, Ausgang 0/−12/0/+6 dB alle 160 ms, Ton 200 Hz",
            200.0,
            fahren(&e, fs, 200.0, 0.25, n, block, |nr, e| {
                let i = (nr / je.max(1)) % 4;
                e.baender[0].gain_db = [0.0, 18.0, -18.0, 6.0][i];
                e.baender[0].frequenz = [200.0, 800.0, 100.0, 200.0][i];
                e.ausgang_db = [0.0, -12.0, 0.0, 6.0][i];
            }),
            false,
        );
    }
    // Messgrenze: der reine Ton durch einen EQ ohne Fahrt
    let e = eq(&[band(EqTyp::Glocke, 1000.0, 6.0, 2.0, 12)]);
    let ruhe = fahren(&e, fs, 1000.0, 0.1, n, 64, |_, _| {});
    let (f, d) = spektrum_bild(&ruhe, fs);
    bilder.push(Json::objekt([("fahrt", "ohne Fahrt (Messgrenze)".into()), ("f", f.into()), ("db", d.into())]));
    // Umbau
    let mut e = eq(&[band(EqTyp::Glocke, 100.0, 12.0, 1.0, 12)]);
    e.baender[0].an = true;
    let aus = fahren(&e, fs, 100.0, 0.2, 96_000, 128, |nr, e| {
        let b = &mut e.baender[0];
        match (nr / 40) % 9 {
            1 => b.an = false,
            2 => b.an = true,
            3 => b.typ = EqTyp::TiefenRegal,
            4 => b.flanke = 48,
            5 => b.kanal = EqKanal::Mitte,
            6 => b.typ = EqTyp::Hochpass,
            7 => {
                b.typ = EqTyp::Glocke;
                b.kanal = EqKanal::Stereo;
                b.flanke = 12;
            }
            _ => {}
        }
    });
    let sprung = aus.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max) as f64;
    let steil = 2.0 * std::f64::consts::PI * 100.0 / fs * messung::spitze(&aus);
    Json::objekt([
        ("fahrten", Json::Liste(liste)),
        ("ohne_fahrt_zipper_db", rund(messung::zipper_db(&ruhe, 1000.0, fs, 300.0), 1).into()),
        ("spektren", Json::Liste(bilder)),
        (
            "umbau",
            Json::objekt([
                ("beschreibung", "Ton 100 Hz; alle 107 ms: Band aus, an, Art Tiefen-Shelf, Flanke 48 dB/Okt, Kanal Mitte, Art Hochpass, zurück zur Glocke".into()),
                ("groesster_sprung", rund(sprung, 5).into()),
                ("steilste_stelle_des_tons", rund(steil, 5).into()),
                ("energie_ueber_1500_hz_db", rund(messung::zipper_db(&aus, 100.0, fs, 1500.0), 1).into()),
            ]),
        ),
    ])
}

// ---------------------------------------------------------------------------
// Stille und Denormale
// ---------------------------------------------------------------------------

fn stille() -> Json {
    let fs = 48_000.0;
    let mut e = typisch();
    e.baender.push(EqBand { platz: 8, dynamik_db: -6.0, ..band(EqTyp::Glocke, 3000.0, 2.0, 1.0, 12) });
    e.baender.push(EqBand { platz: 9, ..band(EqTyp::Glocke, 30.0, 12.0, 10.0, 12) });
    let lauf = |mit_schutz: bool| -> (Option<f64>, f64, Vec<f64>) {
        let _schutz = mit_schutz.then(Schutz::an);
        let (_g, mut inst) = instanz(&e, fs);
        let (mut l, mut r) = (rauschen(96_000, 0.5, 3), rauschen(96_000, 0.5, 4));
        let t = Instant::now();
        durchlauf(&mut inst, &mut l, &mut r, None, 256);
        let ns_signal = t.elapsed().as_nanos() as f64 / 96_000.0;
        let mut null_seit = None;
        let mut ns = Vec::new();
        for sekunde in 0..40 {
            let t = Instant::now();
            for block in 0..100 {
                let (mut l, mut r) = ([0.0f32; 480], [0.0f32; 480]);
                inst.prozess(&mut l, &mut r, None);
                let still = l.iter().chain(&r).all(|v| *v == 0.0);
                if still && null_seit.is_none() {
                    null_seit = Some(sekunde as f64 + block as f64 * 0.01);
                } else if !still {
                    null_seit = None;
                }
            }
            ns.push(rund(t.elapsed().as_nanos() as f64 / 48_000.0, 1));
        }
        (null_seit, ns_signal, ns)
    };
    let (null_mit, signal_mit, ns_mit) = lauf(true);
    let (null_ohne, signal_ohne, ns_ohne) = lauf(false);
    Json::objekt([
        ("einstellung", "typisch (8 Bänder), dazu eine dynamische Glocke und eine Glocke 30 Hz +12 dB Q 10; 2 s Rauschen, dann 40 s Stille".into()),
        ("mit_schutz_ausgang_genau_null_nach_s", null_mit.map_or(Json::Null, |v| rund(v, 2).into())),
        ("ohne_schutz_ausgang_genau_null_nach_s", null_ohne.map_or(Json::Null, |v| rund(v, 2).into())),
        ("mit_schutz_ns_je_sample_signal", rund(signal_mit, 1).into()),
        ("ohne_schutz_ns_je_sample_signal", rund(signal_ohne, 1).into()),
        ("mit_schutz_ns_je_sample_stille_je_sekunde", ns_mit.into()),
        ("ohne_schutz_ns_je_sample_stille_je_sekunde", ns_ohne.into()),
    ])
}

// ---------------------------------------------------------------------------
// Dynamische Bänder
// ---------------------------------------------------------------------------

fn dyn_band(typ: EqTyp, f: f64, gain: f64, dynamik_db: f64, schwelle: f64, attack: f64, release: f64) -> EqBand {
    EqBand { dynamik_db, schwelle_db: schwelle, schwelle_auto: false, attack_ms: attack, release_ms: release, ..band(typ, f, gain, 1.0, 12) }
}

fn ton(inst: &mut Instanz, s: &mut messung::Sinus, pegel_db: f64, sekunden: f64, fs: f64, sc: Option<&mut messung::Sinus>) -> (Vec<f32>, Vec<f32>) {
    let n = (sekunden * fs) as usize;
    s.amplitude = 10f64.powf(pegel_db / 20.0);
    let mut ein = vec![0.0; n];
    s.fuellen(&mut ein);
    let (mut l, mut r) = (ein.clone(), ein.clone());
    let seite = sc.map(|s| {
        let mut x = vec![0.0; n];
        s.fuellen(&mut x);
        x
    });
    durchlauf(inst, &mut l, &mut r, seite.as_deref(), 64);
    (ein, l)
}

fn dynamik_messen() -> Json {
    let fs = 48_000.0;
    let versatz = |g: &Arc<Geteilt>| g.anzeige.band_dyn_db[0].lesen() as f64;
    // statische Kennlinie
    let mut kennlinien = Vec::new();
    for (dyn_db, gain) in [(-6.0, 0.0), (9.0, 0.0), (-12.0, 4.0), (-24.0, 0.0)] {
        let b = dyn_band(EqTyp::Glocke, 1000.0, gain, dyn_db, -30.0, 5.0, 50.0);
        let (g, mut inst) = instanz(&eq(&[b]), fs);
        let mut s = messung::Sinus::neu(1000.0, fs, 0.0);
        let (mut pegel, mut gemessen, mut anzeige, mut erwartet) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let mut groesste: f64 = 0.0;
        for i in 0..=30 {
            let p = -60.0 + 2.0 * i as f64;
            let (ein, aus) = ton(&mut inst, &mut s, p, 0.6, fs, None);
            let n = ein.len();
            let h = messung::uebertragung(&ein[n / 2..], &aus[n / 2..], 1000.0, fs).db();
            let soll = dynamik::kennlinie_db(p, -30.0, dyn_db);
            groesste = groesste.max((h - gain - soll).abs());
            pegel.push(p);
            gemessen.push(rund(h - gain, 3));
            anzeige.push(rund(versatz(&g), 3));
            erwartet.push(rund(soll, 3));
        }
        kennlinien.push(Json::objekt([
            ("dynamik_db", dyn_db.into()),
            ("gain_db", gain.into()),
            ("schwelle_db", (-30.0).into()),
            ("pegel_dbfs", pegel.into()),
            ("versatz_gemessen_db", gemessen.into()),
            ("versatz_anzeige_db", anzeige.into()),
            ("versatz_kennlinie_db", erwartet.into()),
            ("groesste_abweichung_db", rund(groesste, 3).into()),
        ]));
    }
    // Attack und Release
    let mut zeiten = Vec::new();
    for (attack, release) in [(5.0, 50.0), (20.0, 150.0), (100.0, 400.0)] {
        let b = dyn_band(EqTyp::Glocke, 1000.0, 0.0, -12.0, -40.0, attack, release);
        let (g, mut inst) = instanz(&eq(&[b]), fs);
        let mut s = messung::Sinus::neu(1000.0, fs, 0.0);
        ton(&mut inst, &mut s, -80.0, 0.3, fs, None);
        let spur = |pegel: f64, sekunden: f64, s: &mut messung::Sinus, inst: &mut Instanz| -> Vec<f64> {
            s.amplitude = 10f64.powf(pegel / 20.0);
            (0..(sekunden * fs / 16.0) as usize)
                .map(|_| {
                    let mut l = [0.0f32; 16];
                    s.fuellen(&mut l);
                    let mut r = l;
                    inst.prozess(&mut l, &mut r, None);
                    versatz(&g)
                })
                .collect()
        };
        let auf = spur(0.0, 1.2, &mut s, &mut inst);
        let ab = spur(-100.0, 2.4, &mut s, &mut inst);
        let ms = |i: usize| (i + 1) as f64 * 16.0 / fs * 1000.0;
        let t_auf = auf.iter().position(|v| *v <= -12.0 * 0.632).map(ms);
        let t_ab = ab.iter().position(|v| *v >= -12.0 * (1.0 - 0.632)).map(ms);
        // für das Bild: jeder sechste Takt (2 ms)
        let mut t = Vec::new();
        let mut v = Vec::new();
        for (i, w) in auf.iter().chain(&ab).enumerate().step_by(6) {
            t.push(rund(i as f64 * 16.0 / fs * 1000.0, 2));
            v.push(rund(*w, 3));
        }
        zeiten.push(Json::objekt([
            ("attack_ms", attack.into()),
            ("release_ms", release.into()),
            ("gemessen_attack_63_ms", t_auf.map_or(Json::Null, |v| rund(v, 2).into())),
            ("gemessen_release_63_ms", t_ab.map_or(Json::Null, |v| rund(v, 2).into())),
            ("t_ms", t.into()),
            ("versatz_db", v.into()),
        ]));
    }
    // Sidechain
    let mut sidechain = Vec::new();
    let mut b = dyn_band(EqTyp::Glocke, 1000.0, 0.0, -9.0, -30.0, 5.0, 50.0);
    b.dyn_quelle = DynQuelle::Sidechain;
    let mut messen = |name: &str, b: &EqBand, sc_freq: Option<f64>, sc_pegel: f64, eigen_pegel: f64| {
        let (g, mut inst) = instanz(&eq(&[b.clone()]), fs);
        let mut s = messung::Sinus::neu(1000.0, fs, 0.0);
        let mut sc = sc_freq.map(|f| messung::Sinus::neu(f, fs, 10f64.powf(sc_pegel / 20.0)));
        let (ein, aus) = ton(&mut inst, &mut s, eigen_pegel, 0.8, fs, sc.as_mut());
        let n = ein.len();
        sidechain.push(Json::objekt([("fall", name.into()), ("gain_bei_1k_db", rund(messung::uebertragung(&ein[n / 2..], &aus[n / 2..], 1000.0, fs).db(), 2).into()), ("versatz_anzeige_db", rund(versatz(&g), 2).into())]));
    };
    messen("Quelle Sidechain: eigenes Signal −50 dBFS, Sidechain 1 kHz −6 dBFS (im Band)", &b, Some(1000.0), -6.0, -50.0);
    messen("Quelle Sidechain: eigenes Signal −50 dBFS, Sidechain 60 Hz −6 dBFS (außerhalb des Bands)", &b, Some(60.0), -6.0, -50.0);
    messen("Quelle Sidechain: eigenes Signal −6 dBFS, Sidechain 1 kHz −60 dBFS", &b, Some(1000.0), -60.0, -6.0);
    messen("Quelle Sidechain, aber keine angeschlossen: eigenes Signal −6 dBFS", &b, None, 0.0, -6.0);
    b.dyn_quelle = DynQuelle::Eigen;
    messen("Quelle eigenes Signal: eigenes Signal −50 dBFS, Sidechain 1 kHz 0 dBFS", &b, Some(1000.0), 0.0, -50.0);
    // Sauberkeit der Regelung
    let mut sauber = Vec::new();
    for (freq, attack, release) in [(1000.0, 20.0, 150.0), (1000.0, 0.1, 5.0), (100.0, 20.0, 150.0), (5000.0, 5.0, 50.0)] {
        let b = dyn_band(EqTyp::Glocke, freq, 0.0, -12.0, -30.0, attack, release);
        let (_g, mut inst) = instanz(&eq(&[b]), fs);
        let mut s = messung::Sinus::neu(freq, fs, 0.0);
        ton(&mut inst, &mut s, -24.0, 1.5, fs, None);
        let (_, aus) = ton(&mut inst, &mut s, -24.0, 1.0, fs, None);
        sauber.push(Json::objekt([("fall", format!("Glocke {} Hz, Dynamik −12 dB, Dauerton −24 dBFS (halber Versatz), Attack {} ms, Release {} ms", de(freq), de(attack), de(release)).into()), ("thd_n_db", rund(messung::db(messung::thd_n(&aus, freq, fs)), 1).into())]));
    }
    // zwei Töne im Band (Schwebung 40 Hz): die Hüllkurve schwankt wirklich, das Band folgt ihr
    for (attack, release) in [(20.0, 150.0), (1.0, 20.0)] {
        let b = dyn_band(EqTyp::Glocke, 1000.0, 0.0, -12.0, -30.0, attack, release);
        let (_g, mut inst) = instanz(&eq(&[b]), fs);
        let n = (3.0 * fs) as usize;
        let mut l: Vec<f32> = (0..n).map(|i| (0.03 * ((2.0 * std::f64::consts::PI * 980.0 * i as f64 / fs).sin() + (2.0 * std::f64::consts::PI * 1020.0 * i as f64 / fs).sin())) as f32).collect();
        let mut r = l.clone();
        durchlauf(&mut inst, &mut l, &mut r, None, 64);
        let s = messung::spektrum(&l[n / 3..]);
        let linie = fs / (n - n / 3) as f64;
        let bei = |f: f64| -> f64 {
            let i = (f / linie).round() as usize;
            s[i - 2..=i + 2].iter().fold(0.0f64, |m, v| m.max(*v))
        };
        sauber.push(Json::objekt([
            ("fall", format!("zwei Töne 980 und 1020 Hz je −30 dBFS (Schwebung 40 Hz) in einer Glocke 1 kHz, Dynamik −12 dB, Attack {} ms, Release {} ms: Seitenband bei 1060 Hz gegenüber dem Ton", de(attack), de(release)).into()),
            ("thd_n_db", rund(messung::db(bei(1060.0) / bei(1020.0)), 1).into()),
        ]));
    }
    Json::objekt([("kennlinien", Json::Liste(kennlinien)), ("zeiten", Json::Liste(zeiten)), ("sidechain", Json::Liste(sidechain)), ("sauberkeit", Json::Liste(sauber))])
}

// ---------------------------------------------------------------------------
// Umbau eines Bands (ge-17): Art, Flanke oder Kanal wechseln im laufenden Signal
// ---------------------------------------------------------------------------

/// Rosa Rauschen (Filter nach Paul Kellett über weißem Rauschen), Effektivwert rund `amplitude`/4.
fn rosa(n: usize, amplitude: f32, saat: u64) -> Vec<f32> {
    let mut b = [0.0f64; 7];
    rauschen(n, 1.0, saat)
        .into_iter()
        .map(|w| {
            let w = w as f64;
            b[0] = 0.99886 * b[0] + w * 0.0555179;
            b[1] = 0.99332 * b[1] + w * 0.0750759;
            b[2] = 0.96900 * b[2] + w * 0.1538520;
            b[3] = 0.86650 * b[3] + w * 0.3104856;
            b[4] = 0.55000 * b[4] + w * 0.5329522;
            b[5] = -0.7616 * b[5] - w * 0.0168980;
            let p = b[0] + b[1] + b[2] + b[3] + b[4] + b[5] + b[6] + w * 0.5362;
            b[6] = w * 0.115926;
            (p * 0.11 * amplitude as f64) as f32
        })
        .collect()
}

#[derive(Clone, Copy)]
enum UmbauSignal {
    /// Sinus: Frequenz, Spitze
    Ton(f64, f64),
    /// Rauschen mit Spitze 0,5 (weiß) bzw. rosa; gemittelt über viele Läufe
    Rauschen { rosa: bool },
}

/// Band `vorher` läuft `vorlauf` Samples ein, dann stellt die Steuerung auf `nachher` um (wie
/// die Oberfläche über das Modell). Liefert den linken Ausgang.
fn umbau_lauf(vorher: &EqBand, nachher: &EqBand, ein: &[f32], vorlauf: usize, fs: f64) -> Vec<f32> {
    let (g, mut inst) = instanz(&eq(std::slice::from_ref(vorher)), fs);
    let (mut l, mut r) = (ein.to_vec(), ein.to_vec());
    let n = l.len();
    let mut pos = 0;
    while pos < n {
        if pos == vorlauf {
            g.abgleichen(&EigenGeraet::KanalEq(eq(std::slice::from_ref(nachher))));
        }
        let bis = (pos + 64).min(n);
        inst.prozess(&mut l[pos..bis], &mut r[pos..bis], None);
        pos = bis;
    }
    l
}

fn umbau() -> Json {
    let fs = 48_000.0;
    let vorlauf = 48_000usize;
    let n = vorlauf + 48_000;
    // Fenster des Bilds: 10 ms vor bis 40 ms nach dem Umbau
    let (von, bis) = (vorlauf - 480, vorlauf + 1920);
    let mut dyn_glocke = dyn_band(EqTyp::Glocke, 1000.0, 0.0, -12.0, -40.0, 20.0, 150.0);
    dyn_glocke.q = 1.0;
    let faelle: Vec<(&str, &str, EqBand, EqBand, UmbauSignal)> = vec![
        (
            "art_ton",
            "Art: Glocke 1 kHz, +12 dB, Q 1 → Höhen-Shelf 1 kHz, +12 dB; Ton 1 kHz, −20 dBFS",
            band(EqTyp::Glocke, 1000.0, 12.0, 1.0, 12),
            band(EqTyp::HoehenRegal, 1000.0, 12.0, 0.71, 12),
            UmbauSignal::Ton(1000.0, 0.1),
        ),
        (
            "flanke_rauschen",
            "Flanke: Tiefpass 1 kHz, 24 → 48 dB/Okt; weißes Rauschen",
            band(EqTyp::Tiefpass, 1000.0, 0.0, 0.71, 24),
            band(EqTyp::Tiefpass, 1000.0, 0.0, 0.71, 48),
            UmbauSignal::Rauschen { rosa: false },
        ),
        (
            "art_rauschen",
            "Art: Tiefen-Shelf 200 Hz, +12 dB → Glocke 200 Hz, +12 dB, Q 0,7; rosa Rauschen",
            band(EqTyp::TiefenRegal, 200.0, 12.0, 0.71, 12),
            band(EqTyp::Glocke, 200.0, 12.0, 0.7, 12),
            UmbauSignal::Rauschen { rosa: true },
        ),
        (
            "dynamik_kanal",
            "Dynamische Glocke 1 kHz, Dynamik −12 dB (voll angesprochen), Kanal Stereo → Mitte; Ton 1 kHz, −20 dBFS",
            dyn_glocke.clone(),
            EqBand { kanal: EqKanal::Mitte, ..dyn_glocke.clone() },
            UmbauSignal::Ton(1000.0, 0.1),
        ),
        (
            "flanke_gegenphase",
            "Ungünstigster Fall, Flanke: Tiefpass 1 kHz, 24 → 48 dB/Okt; Ton 1 kHz, −20 dBFS (genau auf der Eckfrequenz, dort sind beide Filter gegenphasig)",
            band(EqTyp::Tiefpass, 1000.0, 0.0, 0.71, 24),
            band(EqTyp::Tiefpass, 1000.0, 0.0, 0.71, 48),
            UmbauSignal::Ton(1000.0, 0.1),
        ),
        (
            "flanke_tiefton",
            "Flanke: Hochpass 40 Hz, 48 → 96 dB/Okt; Ton 20 Hz, −6 dBFS (unter der Eckfrequenz), Umbau im Scheitel",
            band(EqTyp::Hochpass, 40.0, 0.0, 0.71, 48),
            band(EqTyp::Hochpass, 40.0, 0.0, 0.71, 96),
            UmbauSignal::Ton(20.0, 0.5),
        ),
    ];
    let mut liste = Vec::new();
    for (kurz, name, vorher, nachher, signal) in faelle {
        // Hüllkurve in dB bezogen auf den Eingang, alle `hop` Samples über `fenster` Samples
        let (fenster, hop) = match signal {
            UmbauSignal::Ton(f, _) if f >= 200.0 => ((fs / f).round() as usize, 6),
            UmbauSignal::Ton(..) => (1, 4),
            UmbauSignal::Rauschen { .. } => (24, 12),
        };
        let laeufe = if matches!(signal, UmbauSignal::Rauschen { .. }) { 96 } else { 1 };
        let punkte = (bis - von) / hop;
        let mut leistung = vec![0.0f64; punkte];
        let (mut l_vor, mut l_nach, mut l_ein) = (0.0f64, 0.0f64, 0.0f64);
        let mut welle = Vec::new();
        let mut sprung = 0.0f64;
        let mut sprung_ruhe = 0.0f64;
        for lauf in 0..laeufe {
            let ein: Vec<f32> = match signal {
                // Phase so, dass der Umbau bei tiefen Tönen im Scheitel liegt (ungünstigster Fall)
                UmbauSignal::Ton(f, a) => (0..n).map(|i| (a * (2.0 * std::f64::consts::PI * f * (i as f64 - vorlauf as f64) / fs + std::f64::consts::FRAC_PI_2).sin()) as f32).collect(),
                UmbauSignal::Rauschen { rosa: false } => rauschen(n, 0.5, 100 + lauf as u64),
                UmbauSignal::Rauschen { rosa: true } => rosa(n, 0.5, 200 + lauf as u64),
            };
            let aus = umbau_lauf(&vorher, &nachher, &ein, vorlauf, fs);
            let p = |x: &[f32]| x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len() as f64;
            l_ein += p(&ein[vorlauf - 9600..vorlauf]);
            l_vor += p(&aus[vorlauf - 9600..vorlauf]);
            l_nach += p(&aus[n - 9600..]);
            for (k, w) in leistung.iter_mut().enumerate() {
                let a = von + k * hop;
                *w += p(&aus[a..a + fenster]);
            }
            let d = |x: &[f32]| x.windows(2).map(|w| (w[1] - w[0]).abs() as f64).fold(0.0, f64::max);
            sprung = sprung.max(d(&aus[von..bis]));
            sprung_ruhe = sprung_ruhe.max(d(&aus[vorlauf - 9600..vorlauf])).max(d(&aus[n - 9600..]));
            if fenster == 1 {
                let a = match signal {
                    UmbauSignal::Ton(_, a) => a,
                    _ => 1.0,
                };
                welle = (0..punkte).map(|k| rund(aus[von + k * hop] as f64 / a, 5)).collect();
            }
        }
        let db = |p: f64| 10.0 * (p / l_ein).max(1e-30).log10();
        let (vor_db, nach_db) = (db(l_vor), db(l_nach));
        let huelle: Vec<f64> = leistung.iter().map(|p| rund(db(*p), 3)).collect();
        let t: Vec<f64> = (0..punkte).map(|k| rund((von + k * hop + fenster / 2) as f64 / fs * 1000.0 - vorlauf as f64 / fs * 1000.0, 3)).collect();
        // nur die Zeit des Umbaus zählt für Einbruch und Überhöhung (0 … 30 ms)
        let im_umbau = |k: usize| t[k] >= 0.0 && t[k] <= 30.0;
        let tief = huelle.iter().enumerate().filter(|(k, _)| im_umbau(*k)).map(|(_, v)| *v).fold(f64::INFINITY, f64::min);
        let hoch = huelle.iter().enumerate().filter(|(k, _)| im_umbau(*k)).map(|(_, v)| *v).fold(f64::NEG_INFINITY, f64::max);
        let mut o = Json::objekt([
            ("kurz", kurz.into()),
            ("fall", name.into()),
            ("pegel_vorher_db", rund(vor_db, 2).into()),
            ("pegel_nachher_db", rund(nach_db, 2).into()),
            ("einbruch_db", rund((tief - vor_db.min(nach_db)).min(0.0), 2).into()),
            ("ueberhoehung_db", rund((hoch - vor_db.max(nach_db)).max(0.0), 2).into()),
            ("sprung_gegen_ruhe", rund(sprung / sprung_ruhe.max(1e-12), 3).into()),
            ("t_ms", t.clone().into()),
        ]);
        if fenster == 1 {
            let spitze = welle.iter().enumerate().filter(|(k, _)| im_umbau(*k)).map(|(_, w)| w.abs()).fold(0.0, f64::max);
            o.dazu("spitze_im_umbau_db", rund(messung::db(spitze), 2).into());
            o.dazu("welle", welle.into());
        } else {
            o.dazu("huelle_db", huelle.into());
        }
        liste.push(o);
    }
    Json::objekt([("abtastrate", fs.into()), ("faelle", Json::Liste(liste))])
}

/// Wie soll das neue Filter bei einem Umbau starten? Vergleich an den Bausteinen: Das neue
/// Filter beginnt mitten im Signal (a) mit leerem Zustand oder (b) vorgewärmt auf den
/// Augenblickswert des Signals ([`Kaskade::vorwaermen`]) und wird eingeblendet wie im Gerät.
/// Fehler = Abstand zum Ergebnis mit einem neuen Filter, das schon immer mitgelaufen ist,
/// größter Wert, bezogen auf die Spitze des Eingangs.
fn umbau_start() -> Json {
    let fs = 48_000.0;
    let e = Entwerfer::neu(fs);
    let (n0, n1) = (96_000usize, 9_600usize);
    let blende = (osynth_geraete::eq::UEBERBLENDE_S * fs).round() as usize;
    // Der Fehler hängt nur vom neuen Filter ab (das alte ist eingeschwungen und läuft aus).
    let filter: Vec<(&str, Vorgabe)> = vec![
        ("Hochpass 40 Hz, 96 dB/Okt", Vorgabe::hochpass(40.0, 16)),
        ("Hochpass 100 Hz, 24 dB/Okt", Vorgabe::hochpass(100.0, 4)),
        ("Tiefen-Shelf 80 Hz, +12 dB", Vorgabe::neu(Art::TiefenShelf, 80.0, 12.0, 0.71, 2)),
        ("Tiefen-Shelf 200 Hz, +12 dB, 48 dB/Okt", Vorgabe::neu(Art::TiefenShelf, 200.0, 12.0, 0.71, 8)),
        ("Höhen-Shelf 1 kHz, +12 dB", Vorgabe::neu(Art::HoehenShelf, 1000.0, 12.0, 0.71, 2)),
        ("Tiefpass 1 kHz, 48 dB/Okt", Vorgabe::tiefpass(1000.0, 8)),
    ];
    let ton = |f: f64| -> Vec<f64> { (0..n0 + n1).map(|i| 0.5 * (2.0 * std::f64::consts::PI * f * (i as f64 - n0 as f64) / fs + std::f64::consts::FRAC_PI_2).sin()).collect() };
    let als_f64 = |x: Vec<f32>| -> Vec<f64> { x.into_iter().map(|v| v as f64).collect() };
    let signale: Vec<(&str, Vec<f64>)> = vec![
        ("Ton 20 Hz, Umbau im Scheitel", ton(20.0)),
        ("Ton 100 Hz, Umbau im Scheitel", ton(100.0)),
        ("Ton 1 kHz, Umbau im Scheitel", ton(1000.0)),
        ("rosa Rauschen", als_f64(rosa(n0 + n1, 0.5, 5))),
        ("weißes Rauschen", als_f64(rauschen(n0 + n1, 0.5, 6))),
    ];
    let mut liste = Vec::new();
    for (fname, neu) in &filter {
        for (sname, x) in &signale {
            let spitze = x[n0 - 4800..].iter().fold(0.0f64, |m, v| m.max(v.abs()));
            let durch = |v: &Vorgabe, x: &[f64], warm: Option<f64>| -> Vec<f64> {
                let mut k = Kaskade::neu();
                k.setzen(&e.satz(v));
                if let Some(w) = warm {
                    k.vorwaermen([w, w]);
                }
                let mut y = x.to_vec();
                k.prozess_mono(&mut y);
                y
            };
            let ideal = durch(neu, x, None);
            let fehler = |warm: Option<f64>, linear: bool| -> f64 {
                let y = durch(neu, &x[n0..], warm);
                let mut f = 0.0f64;
                for i in 0..n1 {
                    let u = ((i + 1) as f64 / blende as f64).min(1.0);
                    let w = if linear { u } else { gewicht(u) };
                    f = f.max(((y[i] - ideal[n0 + i]) * w).abs());
                }
                messung::db(f / spitze)
            };
            liste.push(Json::objekt([
                ("filter", (*fname).into()),
                ("signal", (*sname).into()),
                ("von_null_db", rund(fehler(None, false), 1).into()),
                ("vorgewaermt_db", rund(fehler(Some(x[n0]), false), 1).into()),
                ("von_null_gerade_blende_db", rund(fehler(None, true), 1).into()),
            ]));
        }
    }
    Json::Liste(liste)
}

// ---------------------------------------------------------------------------
// Automatische Schwelle (ge-16): wie viel Dynamik bekommt gleichmäßiges Material?
// ---------------------------------------------------------------------------

/// Anteil der Dynamik (0 … 1) über die Zeit, wenn die Schwelle `abstand` dB unter dem
/// Durchschnittspegel liegt. Rechnet mit dem Detektor des Geräts ([`dynamik::Dynamik`]); der
/// Abstand ist hier frei wählbar, im Gerät ist er [`dynamik::AUTO_SCHWELLE_ABSTAND_DB`].
/// Die ersten 4 s (Lernen der Schwelle) zählen nicht.
fn anteile(typ: EqTyp, frequenz: f64, q: f64, dynamik_db: f64, abstand: f64, x: &[f32], fs: f64) -> Vec<f64> {
    let ent = Entwerfer::ohne_korrektur(fs);
    let takt_rate = fs / 16.0;
    let mut d = dynamik::Dynamik::neu();
    d.filter_anpassen(&ent, typ, frequenz, q, 16, takt_rate, true);
    let mut aus = Vec::new();
    for (nr, c) in x.chunks_exact(16).enumerate() {
        let mut y = [0.0f64; 16];
        for (a, b) in y.iter_mut().zip(c) {
            *a = *b as f64;
        }
        d.hoeren(&y, &y, EqKanal::Stereo);
        let schwelle = d.mittel_db().map_or(f64::INFINITY, |m| m - abstand);
        let e = dynamik::DynEinstellung { dynamik_db, schwelle_db: schwelle, schwelle_auto: false, attack_ms: 20.0, release_ms: 150.0 };
        d.takt(&e, takt_rate);
        if nr as f64 >= 4.0 * takt_rate {
            aus.push(d.anteil());
        }
    }
    aus
}

fn auto_schwelle() -> Json {
    let fs = 48_000.0;
    let n = (16.0 * fs) as usize;
    let abstaende = [0.0, 1.5, 3.0, 4.5, 6.0, 7.5, 9.0, 10.5, 12.0];
    // Material: gleichmäßig (Ton, Rauschen) und zum Vergleich bewegt (Rauschen, das zweimal je
    // Sekunde um ±6 dB an- und abschwillt)
    let bewegt: Vec<f32> = rosa(n, 0.5, 9).into_iter().enumerate().map(|(i, v)| v * 10f32.powf(0.3 * (2.0 * std::f32::consts::PI * 2.0 * i as f32 / fs as f32).sin())).collect();
    let material: Vec<(&str, &str, Vec<f32>)> = vec![
        ("ton", "ausgehaltener Ton auf der Bandfrequenz", Vec::new()),
        ("rosa", "rosa Rauschen", rosa(n, 0.5, 7)),
        ("weiss", "weißes Rauschen", rauschen(n, 0.5, 8)),
        ("bewegt", "rosa Rauschen, schwillt mit 2 Hz um ±6 dB", bewegt),
    ];
    let baender: Vec<(&str, EqTyp, f64, f64)> = vec![
        ("Glocke 1 kHz, Q 1", EqTyp::Glocke, 1000.0, 1.0),
        ("Glocke 100 Hz, Q 1", EqTyp::Glocke, 100.0, 1.0),
        ("Glocke 4 kHz, Q 4", EqTyp::Glocke, 4000.0, 4.0),
        ("Tiefen-Shelf 150 Hz", EqTyp::TiefenRegal, 150.0, 0.71),
        ("Höhen-Shelf 4 kHz", EqTyp::HoehenRegal, 4000.0, 0.71),
    ];
    let mut reihen = Vec::new();
    for (bname, typ, f, q) in &baender {
        for (kurz, mname, x) in &material {
            let ton;
            let x: &[f32] = if x.is_empty() {
                // Shelf: Ton eine Oktave im Shelf, damit der Detektor ihn voll hört
                let ft = match typ {
                    EqTyp::TiefenRegal => f / 4.0,
                    EqTyp::HoehenRegal => f * 4.0,
                    _ => *f,
                };
                ton = messung::sinus(ft, fs, 0.1, n);
                &ton
            } else {
                x
            };
            for dyn_db in [-6.0, -18.0] {
                let (mut mittel, mut p10, mut p90, mut voll, mut nichts) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
                for a in abstaende {
                    let mut w = anteile(*typ, *f, *q, dyn_db, a, x, fs);
                    let m = w.iter().sum::<f64>() / w.len() as f64;
                    w.sort_by(f64::total_cmp);
                    mittel.push(rund(100.0 * m, 1));
                    p10.push(rund(100.0 * w[w.len() / 10], 1));
                    p90.push(rund(100.0 * w[w.len() * 9 / 10], 1));
                    voll.push(rund(100.0 * w.iter().filter(|v| **v > 0.9).count() as f64 / w.len() as f64, 1));
                    nichts.push(rund(100.0 * w.iter().filter(|v| **v < 0.1).count() as f64 / w.len() as f64, 1));
                }
                reihen.push(Json::objekt([
                    ("band", (*bname).into()),
                    ("material_kurz", (*kurz).into()),
                    ("material", (*mname).into()),
                    ("dynamik_db", dyn_db.into()),
                    ("anteil_mittel_prozent", mittel.into()),
                    ("anteil_p10_prozent", p10.into()),
                    ("anteil_p90_prozent", p90.into()),
                    ("zeit_voll_prozent", voll.into()),
                    ("zeit_fast_nichts_prozent", nichts.into()),
                ]));
            }
        }
    }
    // Gegenprobe am Gerät mit dem eingebauten Abstand
    let mut geraet = Vec::new();
    for (mname, x) in [("ausgehaltener Ton 1 kHz, −20 dBFS", messung::sinus(1000.0, fs, 0.1, n)), ("rosa Rauschen", rosa(n, 0.5, 7))] {
        let mut b = dyn_band(EqTyp::Glocke, 1000.0, 0.0, -6.0, 0.0, 20.0, 150.0);
        b.schwelle_auto = true;
        let (g, mut inst) = instanz(&eq(&[b]), fs);
        let (mut l, mut r) = (x.clone(), x.clone());
        let mut w = Vec::new();
        for pos in (0..n).step_by(64) {
            inst.prozess(&mut l[pos..pos + 64], &mut r[pos..pos + 64], None);
            if pos as f64 >= 4.0 * fs {
                w.push(g.anzeige.band_dyn_db[0].lesen() as f64 / -6.0);
            }
        }
        let p = |x: &[f32]| x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len() as f64;
        geraet.push(Json::objekt([
            ("material", mname.into()),
            ("anteil_mittel_prozent", rund(100.0 * w.iter().sum::<f64>() / w.len() as f64, 1).into()),
            ("pegel_am_ausgang_db", rund(10.0 * (p(&l[n / 2..]) / p(&x[n / 2..])).log10(), 2).into()),
        ]));
    }
    Json::objekt([
        ("abstand_im_geraet_db", dynamik::AUTO_SCHWELLE_ABSTAND_DB.into()),
        ("spanne_db", dynamik::SPANNE_MIN_DB.into()),
        ("abstaende_db", abstaende.to_vec().into()),
        ("kennlinie_prozent", abstaende.iter().map(|a| rund(100.0 * dynamik::anteil(0.0, -a, -6.0), 2)).collect::<Vec<f64>>().into()),
        ("reihen", Json::Liste(reihen)),
        ("am_geraet", Json::Liste(geraet)),
    ])
}

// ---------------------------------------------------------------------------
// Leistung
// ---------------------------------------------------------------------------

fn leistung() -> Json {
    let mut liste = Vec::new();
    let mut messe = |name: &str, e: &EqEinstellung, fs: f64, fahrt: bool| {
        let abschnitte: usize = e.baender.iter().filter(|b| b.an).map(|b| Entwerfer::neu(fs).satz(&vorgabe(b, b.gain_db)).abschnitte()).sum();
        let (g, mut inst) = instanz(e, fs);
        let mut e = e.clone();
        let (ein_l, ein_r) = (rauschen(256, 0.3, 21), rauschen(256, 0.3, 22));
        let bloecke = (4.0 * fs) as usize / 256;
        let mut beste = f64::INFINITY;
        let _schutz = Schutz::an();
        for _ in 0..5 {
            let mut dauer = std::time::Duration::ZERO;
            for nr in 0..bloecke {
                if fahrt {
                    for (i, b) in e.baender.iter_mut().enumerate() {
                        b.gain_db = 6.0 * ((nr as f64) * 0.01 + i as f64).sin();
                        b.frequenz = 100.0 * 100f64.powf(0.5 + 0.5 * ((nr as f64) * 0.003 + i as f64).sin());
                    }
                    g.abgleichen(&EigenGeraet::KanalEq(e.clone()));
                }
                let (mut l, mut r) = ([0.0f32; 256], [0.0f32; 256]);
                l.copy_from_slice(&ein_l);
                r.copy_from_slice(&ein_r);
                let t = Instant::now();
                inst.prozess(&mut l, &mut r, None);
                dauer += t.elapsed();
                std::hint::black_box((&l, &r));
            }
            beste = beste.min(dauer.as_nanos() as f64 / (bloecke * 256) as f64);
        }
        liste.push(Json::objekt([
            ("fall", name.into()),
            ("abtastrate", fs.into()),
            ("baender", e.baender.len().into()),
            ("abschnitte_zweiter_ordnung", abschnitte.into()),
            ("ns_je_sample", rund(beste, 1).into()),
            ("anteil_eines_kerns_prozent", rund(beste * 1e-9 * fs * 100.0, 3).into()),
        ]));
        eprintln!("{name} bei {fs}: {beste:.1} ns je Sample");
    };
    let glocken8 = eq(&[60.0, 150.0, 400.0, 900.0, 2000.0, 4500.0, 8000.0, 12_000.0].map(|f| band(EqTyp::Glocke, f, if f < 1000.0 { -4.0 } else { 5.0 }, 1.4, 12)));
    let steil24 = eq(&(0..EQ_BAENDER).map(|i| band([EqTyp::Hochpass, EqTyp::Tiefpass, EqTyp::TiefenRegal, EqTyp::HoehenRegal][i % 4], 25.0 * 1.34f64.powi(i as i32), 6.0, 0.71, 96)).collect::<Vec<_>>());
    let dyn24 = eq(&(0..EQ_BAENDER).map(|i| EqBand { dynamik_db: -6.0, schwelle_db: -50.0, schwelle_auto: false, ..band(EqTyp::Glocke, 40.0 * 1.3f64.powi(i as i32), 3.0, 2.0, 12) }).collect::<Vec<_>>());
    let mut aus24 = steil24.clone();
    for b in &mut aus24.baender {
        b.an = false;
    }
    for fs in [48_000.0, 96_000.0] {
        messe("ohne Bänder", &eq(&[]), fs, false);
        messe("24 Bänder angelegt, alle ausgeschaltet", &aus24, fs, false);
        messe("8 Glocken (60 Hz … 12 kHz), ruhend", &glocken8, fs, false);
        messe("8 Glocken, Gain und Frequenz aller Bänder fahren in jedem Block", &glocken8, fs, true);
        messe("typisch (Hochpass, Shelves, 4 Glocken, Tiefpass)", &typisch(), fs, false);
        messe("24 Bänder mit 96 dB/Okt (Hoch-, Tiefpass, Shelves)", &steil24, fs, false);
        messe("24 dynamische Glocken auf Rauschen", &dyn24, fs, false);
    }
    // Entwurf: Zeit je Neuberechnung
    let mut entwurf = Vec::new();
    for (name, b) in [
        ("Glocke 200 Hz (ein Abschnitt)", band(EqTyp::Glocke, 200.0, 6.0, 1.0, 12)),
        ("Glocke 8 kHz (mit Korrektur)", band(EqTyp::Glocke, 8000.0, 6.0, 1.0, 12)),
        ("Höhen-Shelf 8 kHz 96 dB/Okt (16 Abschnitte)", band(EqTyp::HoehenRegal, 8000.0, 6.0, 0.71, 96)),
    ] {
        let e = Entwerfer::neu(48_000.0);
        let mut satz = Default::default();
        let n = 50_000;
        let t = Instant::now();
        for i in 0..n {
            e.entwerfen(std::hint::black_box(&vorgabe(&b, 6.0 + (i % 9) as f64 * 1e-3)), &mut satz);
        }
        entwurf.push(Json::objekt([("fall", name.into()), ("ns_je_entwurf", rund(t.elapsed().as_nanos() as f64 / n as f64, 0).into())]));
    }
    Json::objekt([("lauf", Json::Liste(liste)), ("entwurf", Json::Liste(entwurf))])
}

fn main() {
    let ziel = std::env::args().nth(1).map(PathBuf::from).unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/messungen/geraete/eq"));
    std::fs::create_dir_all(&ziel).unwrap();
    let nur = std::env::args().nth(2);
    let will = |name: &str| nur.as_deref().is_none_or(|n| n == name);
    let schreibe = |name: &str, f: &dyn Fn() -> Json| {
        if will(name) {
            let t = Instant::now();
            f().schreiben(&ziel.join(format!("{name}.json"))).unwrap();
            eprintln!("{name}.json geschrieben ({:.1} s)", t.elapsed().as_secs_f64());
        }
    };
    schreibe("frequenzgang", &|| frequenzgaenge(&ziel));
    schreibe("durchlass", &durchlass);
    schreibe("thd", &thd);
    schreibe("fahrten", &fahrten);
    schreibe("stille", &stille);
    schreibe("dynamik", &dynamik_messen);
    schreibe("umbau", &umbau);
    schreibe("umbau_start", &umbau_start);
    schreibe("auto_schwelle", &auto_schwelle);
    schreibe("leistung", &leistung);
    eprintln!("fertig: {}", ziel.display());
}
