//! Viele Bänder zugleich (OSY-59): Der Ausgang bleibt in jedem Phasenmodus beim Soll.
mod eq_hilfe;
use eq_hilfe::*;
use osynth_geraete::eq::soll::{self, Komplex};
use osynth_modell::{EQ_BAENDER, EQ_FLANKEN, EqAufloesung, EqBand, EqEinstellung, EqKanal, EqPhasenmodus, EqTyp};
use std::f64::consts::PI;

const FS: f64 = 48_000.0;
type Matrix = [[Komplex; 2]; 2];

/// Die Aufstellung aus dem Befund (ohne Dynamik): Band `i` von `n`.
fn befund(n: usize, wege: bool) -> Vec<EqBand> {
    (0..n)
        .map(|i| {
            let mut b = band(EqTyp::ALLE[i % EqTyp::ALLE.len()], 40.0 * 1.3f64.powi(i as i32), if i % 2 == 0 { 4.0 } else { -3.0 }, 0.4 + 0.2 * i as f64, EQ_FLANKEN[i % 8]);
            if wege {
                b.kanal = EqKanal::ALLE[i % 5];
            }
            b
        })
        .collect()
}

fn plus(a: Komplex, b: Komplex) -> Komplex {
    Komplex::neu(a.re + b.re, a.im + b.im)
}

/// Soll des ganzen EQ als Matrix (Zeile = Ausgang links/rechts, Spalte = Eingang): Produkt der
/// analogen Vorbilder der Bänder auf ihrem Kanalweg, in der Reihenfolge der Plätze.
fn soll_matrix(e: &EqEinstellung, f: f64) -> Matrix {
    let (eins, null) = (Komplex::EINS, Komplex::neu(0.0, 0.0));
    let mut m = [[eins, null], [null, eins]];
    for b in e.baender.iter().filter(|b| b.an) {
        let mut a = soll::band_antwort(b, soll::band_gain(e, b), f);
        if e.phasenmodus == EqPhasenmodus::Linear {
            // lineare Phase: nur der Betrag jedes Bands; ein Allpass wirkt nicht
            a = Komplex::neu(if b.typ == EqTyp::Allpass { 1.0 } else { a.betrag() }, 0.0);
        }
        let h = Komplex::neu(0.5 * (a.re - 1.0), 0.5 * a.im);
        let band = match b.kanal {
            EqKanal::Stereo => [[a, null], [null, a]],
            EqKanal::Links => [[a, null], [null, eins]],
            EqKanal::Rechts => [[eins, null], [null, a]],
            EqKanal::Mitte => [[plus(eins, h), h], [h, plus(eins, h)]],
            EqKanal::Seite => [[plus(eins, h), Komplex::neu(-h.re, -h.im)], [Komplex::neu(-h.re, -h.im), plus(eins, h)]],
        };
        let mut neu = [[null; 2]; 2];
        for z in 0..2 {
            for s in 0..2 {
                neu[z][s] = plus(band[z][0].mal(m[0][s]), band[z][1].mal(m[1][s]));
            }
        }
        m = neu;
    }
    m
}

/// Gemessene Matrix des Geräts bei den Frequenzen `f` (Latenz herausgerechnet).
fn ist_matrix(e: &EqEinstellung, n: usize, f: &[f64]) -> Vec<Matrix> {
    let lat = e.latenz(FS);
    let spalte = |links: f32, rechts: f32| impulsantwort(e, FS, n + lat, links, rechts);
    let (a, b) = (spalte(1.0, 0.0), spalte(0.0, 1.0));
    let dft = |h: &[f32], f: f64| {
        let w = 2.0 * PI * f / FS;
        let (mut re, mut im) = (0.0, 0.0);
        for (i, v) in h.iter().enumerate() {
            let t = i as f64 - lat as f64;
            re += *v as f64 * (w * t).cos();
            im -= *v as f64 * (w * t).sin();
        }
        Komplex::neu(re, im)
    };
    f.iter().map(|f| [[dft(&a.0, *f), dft(&b.0, *f)], [dft(&a.1, *f), dft(&b.1, *f)]]).collect()
}

/// Größter Abstand der gemessenen Matrix vom Soll (linear, bezogen auf 1 am Eingang) und die
/// größte Abweichung in dB dort, wo das Soll über −40 dB liegt.
fn abstand(e: &EqEinstellung, n: usize) -> (f64, f64, f64) {
    let f: Vec<f64> = (0..160).map(|i| 20.0 * (22_000.0f64 / 20.0).powf(i as f64 / 159.0)).collect();
    let ist = ist_matrix(e, n, &f);
    let (mut linear, mut db, mut wo) = (0.0f64, 0.0f64, 0.0);
    for (i, f) in f.iter().enumerate() {
        let s = soll_matrix(e, *f);
        for z in 0..2 {
            for sp in 0..2 {
                let bezug = s.iter().flatten().fold(1.0f64, |m, w| m.max(w.betrag()));
                let d = Komplex::neu(ist[i][z][sp].re - s[z][sp].re, ist[i][z][sp].im - s[z][sp].im).betrag() / bezug;
                if d > linear {
                    (linear, wo) = (d, *f);
                }
                if s[z][sp].betrag() > 0.01 {
                    db = db.max((ist[i][z][sp].db() - s[z][sp].db()).abs());
                }
            }
        }
    }
    (linear, wo, db)
}

/// Tiefpass für das Prüfrauschen: gefenstertes sinc (Blackman, 127 Abgriffe), Kante 18 kHz, ab
/// 20 kHz unter −70 dB. Über 0,9 · halbe Abtastrate verlassen die Filter ohne Latenz bekannt
/// die analoge Kurve; der Vergleich mit dem Soll gilt dem Band darunter.
fn rausch_tiefpass() -> Vec<f64> {
    let (n, fc) = (127usize, 18_000.0 / FS);
    let mitte = (n - 1) as f64 / 2.0;
    (0..n)
        .map(|i| {
            let t = i as f64 - mitte;
            let sinc = if t == 0.0 { 2.0 * fc } else { (2.0 * PI * fc * t).sin() / (PI * t) };
            let x = 2.0 * PI * i as f64 / (n - 1) as f64;
            sinc * (0.42 - 0.5 * x.cos() + 0.08 * (2.0 * x).cos())
        })
        .collect()
}

/// Effektivwert beider Kanäle am Ausgang bei Rauschen bis 18 kHz (Spitze rund 0,3, links und
/// rechts unabhängig), dazu die Spitze; und was das Soll dafür hergibt.
fn pegel(e: &EqEinstellung) -> ([f64; 2], f32, [f64; 2]) {
    let (ist, spitze, soll, _) = pegel_mit_schranke(e);
    (ist, spitze, soll)
}

/// Wie [`pegel`], dazu der Effektivwert, den beide Kanäle zusammen bei keiner Phasenlage der
/// Bänder übersteigen können: je Frequenz das Produkt der Normen der Band-Matrizen, also von
/// max(|Antwort des Bands|, 1).
fn pegel_mit_schranke(e: &EqEinstellung) -> ([f64; 2], f32, [f64; 2], f64) {
    const N: usize = 96_000;
    const PUNKTE: usize = 16_384;
    // Rauschen und Betragsquadrat des Tiefpasses einmal für alle Aufrufe
    static VORRAT: std::sync::OnceLock<(Vec<f32>, Vec<f32>, [f64; 2], Vec<f64>)> = std::sync::OnceLock::new();
    let (ein_l, ein_r, ein, band2) = VORRAT.get_or_init(|| {
        let kern = rausch_tiefpass();
        let eff = |x: &[f32]| (x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len() as f64).sqrt();
        let (weiss_l, weiss_r) = (rauschen(N + kern.len(), 0.3, 100), rauschen(N + kern.len(), 0.3, 900));
        let filtern = |x: &[f32]| -> Vec<f32> { (0..N).map(|i| kern.iter().enumerate().map(|(k, c)| c * x[i + k] as f64).sum::<f64>() as f32).collect() };
        let band2 = (0..PUNKTE)
            .map(|i| {
                let w = 2.0 * PI * (i as f64 + 0.5) * 0.5 / PUNKTE as f64;
                let (mut re, mut im) = (0.0, 0.0);
                for (k, c) in kern.iter().enumerate() {
                    re += c * (w * k as f64).cos();
                    im += c * (w * k as f64).sin();
                }
                re * re + im * im
            })
            .collect();
        (filtern(&weiss_l), filtern(&weiss_r), [eff(&weiss_l), eff(&weiss_r)], band2)
    });
    let eff = |x: &[f32]| (x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len() as f64).sqrt();
    let (_g, mut inst) = instanz(e, FS);
    let (mut l, mut r) = (ein_l.clone(), ein_r.clone());
    durchlauf(&mut inst, &mut l, &mut r, None, 512);
    let spitze = l.iter().chain(&r).fold(0.0f32, |m, v| m.max(v.abs()));
    let (mut summe, mut schranke) = ([0.0f64; 2], 0.0f64);
    for (i, b2) in band2.iter().enumerate() {
        let f = (i as f64 + 0.5) * 0.5 * FS / PUNKTE as f64;
        let s = soll_matrix(e, f);
        for z in 0..2 {
            summe[z] += b2 * ((s[z][0].betrag() * ein[0]).powi(2) + (s[z][1].betrag() * ein[1]).powi(2));
        }
        let norm: f64 = e.baender.iter().filter(|b| b.an).map(|b| soll::band_antwort(b, soll::band_gain(e, b), f).betrag().max(1.0)).product();
        schranke += b2 * norm * norm * (ein[0] * ein[0] + ein[1] * ein[1]);
    }
    ([eff(&l[24_000..]), eff(&r[24_000..])], spitze, summe.map(|s| (s / PUNKTE as f64).sqrt()), (schranke / PUNKTE as f64).sqrt())
}

/// Zufall mit festem Startwert (0 … 1).
struct Zufall(u64);

impl Zufall {
    fn zahl(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn aus<T: Copy>(&mut self, liste: &[T]) -> T {
        liste[((self.zahl() * liste.len() as f64) as usize).min(liste.len() - 1)]
    }
}

/// Eine zufällige Aufstellung: `n` Bänder aller Formen, Flanken und Kanalwege, Steilwand,
/// Güte 0,2 … 8, Gain ±18 dB, Frequenz 20 Hz … 22 kHz (jedes vierte Band ganz unten oder nahe
/// der halben Abtastrate).
fn zufall(z: &mut Zufall, n: usize) -> Vec<EqBand> {
    (0..n)
        .map(|_| {
            let typ = z.aus(&EqTyp::ALLE);
            let f = match (z.zahl() * 8.0) as usize {
                0 => 20.0 + 30.0 * z.zahl(),
                1 => 16_000.0 + 6000.0 * z.zahl(),
                _ => 20.0 * 1100f64.powf(z.zahl()),
            };
            let flanken = typ.flanken();
            let flanke = if flanken.is_empty() { 12 } else { z.aus(flanken) };
            let mut b = band(typ, f, 36.0 * z.zahl() - 18.0, 0.2 * 40f64.powf(z.zahl()), flanke);
            b.steilwand = typ.hat_steilwand() && z.zahl() < 0.25;
            b.kanal = z.aus(&EqKanal::ALLE);
            b
        })
        .collect()
}

/// Zufällige Aufstellung Nummer `nr`: gemischte Kanalwege, nur Links/Rechts oder nur Mitte/Seite.
fn zufall_nr(z: &mut Zufall, nr: usize) -> (Vec<EqBand>, bool) {
    let mut b = zufall(z, [8, 12, 24, 5][nr % 4]);
    let familie = nr % 3;
    for band in &mut b {
        band.kanal = match (familie, band.kanal) {
            (1, EqKanal::Mitte) => EqKanal::Links,
            (1, EqKanal::Seite) => EqKanal::Rechts,
            (2, EqKanal::Links) => EqKanal::Mitte,
            (2, EqKanal::Rechts) => EqKanal::Seite,
            (_, k) => k,
        };
    }
    let gemischt = b.iter().any(|x| matches!(x.kanal, EqKanal::Links | EqKanal::Rechts)) && b.iter().any(|x| matches!(x.kanal, EqKanal::Mitte | EqKanal::Seite));
    (b, gemischt)
}

/// Eine feste Aufstellung mit bis zu 24 Bändern: alle elf Formen, alle Flanken, Steilwand, hohe
/// und tiefe Güte, Eckfrequenzen ganz unten und nahe der halben Abtastrate, alle Kanalwege.
fn aufstellung(n: usize, stereo: bool) -> Vec<EqBand> {
    use EqKanal::*;
    use EqTyp::*;
    let q0 = std::f64::consts::FRAC_1_SQRT_2;
    // (Form, Hz, Gain, Güte, Flanke, Steilwand, Kanalweg)
    let liste = [
        (Hochpass, 25.0, 0.0, q0, 48, false, Stereo),
        (Glocke, 60.0, 9.0, 4.0, 12, false, Mitte),
        (TiefenRegal, 120.0, -6.0, q0, 24, false, Links),
        (Kerbe, 250.0, 0.0, 6.0, 48, false, Rechts),
        (Glocke, 21_500.0, 10.0, 3.0, 12, false, Seite),
        (KippRegal, 800.0, 5.0, 1.0, 12, false, Stereo),
        (Allpass, 1200.0, 0.0, 2.0, 24, false, Links),
        (Tiefpass, 22_000.0, 0.0, 2.0, 24, false, Stereo),
        (Bandpass, 1000.0, 0.0, 0.2, 6, false, Seite),
        (FlachKippe, 2000.0, 4.0, q0, 12, false, Mitte),
        (Kippe, 3000.0, -3.0, q0, 12, false, Rechts),
        (HoehenRegal, 18_000.0, 7.0, 2.0, 48, false, Stereo),
        (Glocke, 400.0, -8.0, 0.3, 96, false, Links),
        (Hochpass, 40.0, 0.0, q0, 12, true, Seite),
        (Glocke, 10_000.0, -12.0, 8.0, 24, false, Rechts),
        (Kerbe, 15_000.0, 0.0, 1.0, 96, false, Mitte),
        (TiefenRegal, 30.0, 12.0, 0.4, 96, false, Stereo),
        (HoehenRegal, 6000.0, -9.0, q0, 12, false, Seite),
        (Tiefpass, 8000.0, 0.0, q0, 12, true, Links),
        (Glocke, 5000.0, 3.0, 1.0, 36, false, Stereo),
        (Allpass, 100.0, 0.0, 0.5, 12, false, Mitte),
        (Bandpass, 300.0, 0.0, 0.25, 12, false, Links),
        (KippRegal, 9000.0, -4.0, 3.0, 24, false, Rechts),
        (Glocke, 150.0, 6.0, 10.0, 72, false, Stereo),
    ];
    liste[..n]
        .iter()
        .map(|(typ, f, gain, q, flanke, steil, kanal)| {
            let mut b = band(*typ, *f, *gain, *q, *flanke);
            b.steilwand = *steil;
            b.kanal = if stereo { Stereo } else { *kanal };
            b
        })
        .collect()
}

/// Antwort links → links bei den Frequenzen `f` (Latenz herausgerechnet).
fn ist_antwort(e: &EqEinstellung, n: usize, f: &[f64]) -> Vec<Komplex> {
    let lat = e.latenz(FS);
    let (h, _) = impulsantwort(e, FS, n + lat, 1.0, 1.0);
    f.iter()
        .map(|f| {
            let w = 2.0 * PI * f / FS;
            let (mut re, mut im) = (0.0, 0.0);
            for (i, v) in h.iter().enumerate() {
                let t = i as f64 - lat as f64;
                re += *v as f64 * (w * t).cos();
                im -= *v as f64 * (w * t).sin();
            }
            Komplex::neu(re, im)
        })
        .collect()
}

/// Größte Abweichung von `soll::gesamt_antwort` (alle Bänder auf Stereo), wo das Soll über
/// `boden` dB liegt: (dB, Hz, Grad).
fn gegen_gesamt(e: &EqEinstellung, n: usize, boden: f64, ab_hz: f64) -> (f64, f64, f64) {
    let f: Vec<f64> = (0..140).map(|i| 20.0 * 1000f64.powf(i as f64 / 139.0)).filter(|f| *f >= ab_hz).collect();
    let ist = ist_antwort(e, n, &f);
    let (mut db, mut grad, mut wo) = (0.0f64, 0.0f64, 0.0);
    for (i, f) in f.iter().enumerate() {
        let s = soll_matrix(e, *f)[0][0];
        if s.db() < boden {
            continue;
        }
        let d = (ist[i].db() - s.db()).abs();
        if d > db {
            (db, wo) = (d, *f);
        }
        let w = (ist[i].phase() - s.phase()).to_degrees().rem_euclid(360.0);
        grad = grad.max(w.min(360.0 - w));
    }
    (db, wo, grad)
}

fn db(a: f64, b: f64) -> f64 {
    20.0 * (a / b.max(1e-12)).log10()
}

/// Effektivwert, unter dem ein Ausgang als still gilt: 40 dB unter dem Prüfrauschen (0,17).
/// Was dann noch bleibt, sind einzelne schmale Überhöhungen im Bass, die weder das Raster des
/// Solls noch anderthalb Sekunden Rauschen genau treffen.
const STILL: f64 = 0.0017;

/// Um wie viele dB liegt ein Kanal über dem Soll? Ein Kanal, der nach dem Soll fast still ist,
/// zählt ab 3 % (−30 dB) des Pegels beider Kanäle zusammen und ab [`STILL`].
fn ueber(ist: [f64; 2], soll: [f64; 2]) -> f64 {
    let boden = (0.03 * soll[0].hypot(soll[1])).max(STILL);
    (0..2).map(|k| db(ist[k], soll[k].max(boden))).fold(f64::MIN, f64::max)
}

fn mit_modus(baender: &[EqBand], modus: EqPhasenmodus, aufloesung: EqAufloesung) -> EqEinstellung {
    let mut e = eq(baender);
    e.phasenmodus = modus;
    e.aufloesung = aufloesung;
    e
}

#[test]
fn der_befund_aus_q2_wird_nicht_mehr_laut() {
    // Befund: 12 und 24 Bänder aller Formen auf wechselnden Kanalwegen, weißes Rauschen mit
    // Spitze 0,3: Ohne Latenz kam am Ausgang die Spitze 0,45 bzw. 0,09 heraus, in der
    // natürlichen Phase 323 bzw. 264 000 (statisch nachgestellt, ohne Dynamik). Ursache: Die
    // „genaue“ Korrektur für Bänder, die nicht vertauschen, nimmt die Dämpfung jedes Bands als
    // Verstärkung zurück (`phase::NATUERLICH_NIE_LAUTER`).
    for n in [8, 12, 16, 20, EQ_BAENDER] {
        let ohne = pegel(&mit_modus(&befund(n, true), EqPhasenmodus::OhneLatenz, EqAufloesung::Mittel));
        let natuerlich = pegel(&mit_modus(&befund(n, true), EqPhasenmodus::Natuerlich, EqAufloesung::Mittel));
        let linear = pegel(&mit_modus(&befund(n, true), EqPhasenmodus::Linear, EqAufloesung::Mittel));
        assert!(natuerlich.1 < 1.2 * ohne.1 + 0.02, "{n} Bänder: Spitze natürlich {} gegen ohne Latenz {}", natuerlich.1, ohne.1);
        // die Leistung beider Kanäle zusammen kann nicht über die ohne Latenz steigen
        let gesamt = db(natuerlich.0[0].hypot(natuerlich.0[1]), ohne.0[0].hypot(ohne.0[1]));
        assert!(gesamt < 0.2, "{n} Bänder: natürlich {gesamt:+.2} dB über ohne Latenz");
        println!("{n} Bänder (Befund): Spitze ohne Latenz {:.3}, natürlich {:.3}, linear {:.3}; natürlich {gesamt:+.2} dB zu ohne Latenz", ohne.1, natuerlich.1, linear.1);
        for (name, p) in [("ohne Latenz", &ohne), ("natürlich", &natuerlich), ("linear", &linear)] {
            let u = ueber(p.0, p.2);
            assert!(u < 1.5, "{n} Bänder, {name}: {u:+.2} dB über dem Soll ({:?} gegen {:?})", p.0, p.2);
        }
    }
}

#[test]
fn viele_baender_auf_stereo_treffen_das_soll() {
    // Alle Bänder auf Stereo: Dann ist `soll::gesamt_antwort` (sie kennt keine Kanalwege) das
    // Soll. Betrag und Phase, wo das Soll über −40 dB liegt, bis 20 kHz.
    for (n, zl_db, np_db, np_grad) in [(8, 0.02, 0.01, 0.05), (12, 0.02, 0.01, 0.05), (24, 3.5, 0.15, 3.0)] {
        let b = aufstellung(n, true);
        // ohne Latenz: nur der Betrag (die Phase ist die des digitalen Filters); bei 24 Bändern
        // mit der Steilwand bei 8 kHz, deren Flanke ohne Latenz wie beim Vorbild bilinear ist
        let e = mit_modus(&b, EqPhasenmodus::OhneLatenz, EqAufloesung::Mittel);
        let (d, wo, _) = gegen_gesamt(&e, 1 << 17, -40.0, 0.0);
        assert!(d < zl_db, "{n} Bänder ohne Latenz: {d:.3} dB bei {wo:.0} Hz");
        let e = mit_modus(&b, EqPhasenmodus::Natuerlich, EqAufloesung::Mittel);
        let (d, wo, grad) = gegen_gesamt(&e, 1 << 17, -40.0, 0.0);
        assert!(d < np_db && grad < np_grad, "{n} Bänder natürliche Phase: {d:.3} dB bei {wo:.0} Hz, {grad:.2}°");
        println!("{n} Bänder auf Stereo, natürliche Phase: {d:.4} dB bei {wo:.0} Hz, {grad:.3}°");
        for modus in EqPhasenmodus::ALLE {
            let (ist, _, soll) = pegel(&mit_modus(&b, modus, EqAufloesung::Mittel));
            let u = db(ist[0], soll[0]);
            assert!(u.abs() < 0.3, "{n} Bänder {modus:?}: Pegel mit Rauschen {u:+.2} dB zum Soll");
        }
    }
}

#[test]
fn viele_baender_auf_gemischten_kanalwegen_bleiben_beim_soll() {
    // Bänder auf Stereo, Links, Rechts, Mitte und Seite durcheinander: Das Soll ist das Produkt
    // der Matrizen der analogen Vorbilder. Bänder auf Links/Rechts und auf Mitte/Seite
    // vertauschen nicht; dort nähert die natürliche Phase nur noch (sie darf nie verstärken,
    // `phase::NATUERLICH_NIE_LAUTER`), liegt aber nie weiter vom Soll als ohne Latenz.
    for (n, grenze) in [(8, 0.01), (12, 0.3), (24, 1.0)] {
        let b = aufstellung(n, false);
        let (ohne, _, _) = abstand(&mit_modus(&b, EqPhasenmodus::OhneLatenz, EqAufloesung::Mittel), 1 << 16);
        let (natuerlich, wo, _) = abstand(&mit_modus(&b, EqPhasenmodus::Natuerlich, EqAufloesung::Mittel), 1 << 16);
        assert!(natuerlich < grenze && natuerlich < ohne, "{n} Bänder: Abstand vom Soll {natuerlich:.4} bei {wo:.0} Hz (ohne Latenz {ohne:.4})");
        println!("{n} Bänder: Abstand der Matrix vom Soll, natürlich {natuerlich:.4} bei {wo:.0} Hz, ohne Latenz {ohne:.4}");
        let spitze_ohne = pegel(&mit_modus(&b, EqPhasenmodus::OhneLatenz, EqAufloesung::Mittel)).1;
        for modus in EqPhasenmodus::ALLE {
            let (ist, spitze, soll) = pegel(&mit_modus(&b, modus, EqAufloesung::Mittel));
            let u = ueber(ist, soll);
            assert!(u < 1.0, "{n} Bänder {modus:?}: {u:+.2} dB über dem Soll");
            println!("{n} Bänder {modus:?}: {u:+.2} dB über dem Soll, Spitze {spitze:.2}");
            assert!(spitze < 1.3 * spitze_ohne, "{n} Bänder {modus:?}: Spitze {spitze} gegen {spitze_ohne} ohne Latenz");
        }
    }
}

#[test]
fn zufall_der_pegel_bleibt_in_jedem_phasenmodus_beim_soll() {
    // 60 zufällige Aufstellungen (fester Startwert) mit 5 bis 24 Bändern; ein Drittel mit
    // gemischten Kanalwegen, je ein Drittel nur Links/Rechts und nur Mitte/Seite. Weißes
    // Rauschen, Effektivwert je Kanal gegen das, was die Soll-Matrix dafür hergibt.
    //
    // Grenzen:
    // * Eine Familie von Kanalwegen (die Bänder vertauschen): jeder Modus höchstens 1,5 dB über
    //   dem Soll. Gemessen sind bis 0,7 dB; so viel machen schmale Überhöhungen im Bass aus,
    //   die eine Sekunde Rauschen nicht gleichmäßig trifft.
    // * Gemischte Kanalwege, natürliche Phase: beide Kanäle zusammen nie lauter als ohne Latenz
    //   (das garantiert der Bau; 0,2 dB für das Fenster des Kerns), je Kanal höchstens 1 dB.
    // * Gemischte Kanalwege, lineare Phase: höchstens 1,5 dB über dem Soll (dort zählt nur der
    //   Betrag jedes Bands, die Matrizen sind reell).
    // * Gemischte Kanalwege ohne Latenz: Dort kann das analoge Soll nicht die Grenze sein. Wo
    //   sich zwei Wege im Soll auslöschen, hängt das Ergebnis an der Phase, und die ist ohne
    //   Latenz in den Höhen die des digitalen Filters (Aufstellung 18: Hochpass 20,5 kHz und
    //   zwei Kippen mit +15 dB, beide Kanäle 8,5 dB über dem analogen Soll; die lineare Phase
    //   liegt dort genauso hoch, die natürliche 1,4 dB unter dem Soll). Grenze ist, was die
    //   Kurven der Bänder bei keiner Phasenlage übersteigen können (`pegel_mit_schranke`).
    // * Ein Ausgang unter −40 dB zum Prüfrauschen gilt als still (`STILL`).
    let mut z = Zufall(59);
    let mut groesste = [f64::MIN; 7];
    for nr in 0..60 {
        let (b, gemischt) = zufall_nr(&mut z, nr);
        let je: Vec<_> = EqPhasenmodus::ALLE.iter().map(|modus| pegel_mit_schranke(&mit_modus(&b, *modus, EqAufloesung::Niedrig))).collect();
        let gesamt = |p: [f64; 2]| p[0].hypot(p[1]);
        for (modus, p) in EqPhasenmodus::ALLE.iter().zip(&je) {
            assert!(p.0.iter().all(|v| v.is_finite()) && p.1.is_finite(), "{nr} {modus:?}");
        }
        let w = if !gemischt {
            [ueber(je[0].0, je[0].2), ueber(je[1].0, je[1].2), ueber(je[2].0, je[2].2), f64::MIN, f64::MIN, f64::MIN, f64::MIN]
        } else {
            [f64::MIN, f64::MIN, f64::MIN, db(gesamt(je[1].0), gesamt(je[0].0)), ueber(je[1].0, je[0].0), ueber(je[2].0, je[2].2), db(gesamt(je[0].0), je[0].3.max(STILL))]
        };
        let grenzen = [1.5, 1.5, 1.5, 0.2, 1.0, 1.5, 0.5];
        let namen = ["eine Familie, ohne Latenz über Soll", "eine Familie, natürlich über Soll", "eine Familie, linear über Soll", "gemischt, natürlich über ohne Latenz (beide Kanäle)", "gemischt, natürlich über ohne Latenz (je Kanal)", "gemischt, linear über Soll", "gemischt, ohne Latenz über der Schranke aller Phasenlagen (beide Kanäle)"];
        for k in 0..7 {
            assert!(w[k] < grenzen[k], "Aufstellung {nr} ({} Bänder), {}: {:+.2} dB (Grenze {})\n{:#?}", b.len(), namen[k], w[k], grenzen[k], b.iter().map(|x| (x.typ, x.frequenz as i64, x.gain_db as i64, x.q, x.flanke, x.steilwand, x.kanal)).collect::<Vec<_>>());
            groesste[k] = groesste[k].max(w[k]);
        }
    }
    println!("größte Werte: {groesste:.2?}");
}

#[test]
fn lineare_phase_mit_24_baendern_je_aufloesung() {
    // 24 Bänder auf Stereo gegen den Betrag des Solls, wo es über −40 dB liegt. Die Auflösung
    // begrenzt, was der Kern im Bass und an schmalen Bändern darstellt (hier eine Kerbe bei
    // 250 Hz mit Güte 6 und eine Glocke bei 150 Hz mit Güte 10); über 1 kHz stimmt jede.
    use EqAufloesung::*;
    for (aufl, grenze, grenze_oben) in [(Niedrig, 12.5, 0.3), (Mittel, 7.0, 0.3), (Hoch, 4.0, 0.3), (SehrHoch, 1.7, 0.3), (Maximal, 0.15, 0.3)] {
        let e = mit_modus(&aufstellung(24, true), EqPhasenmodus::Linear, aufl);
        let n = 2 * aufl.halbe_laenge() + 8192;
        let (d, wo, grad) = gegen_gesamt(&e, n, -40.0, 0.0);
        let (oben, wo_oben, _) = gegen_gesamt(&e, n, -40.0, 1000.0);
        println!("{aufl:?}: {d:.3} dB bei {wo:.0} Hz, über 1 kHz {oben:.3} dB bei {wo_oben:.0} Hz");
        assert!(d < grenze && grad < 0.01, "{aufl:?}: {d:.3} dB bei {wo:.0} Hz, {grad:.3}°");
        assert!(oben < grenze_oben, "{aufl:?} über 1 kHz: {oben:.3} dB bei {wo_oben:.0} Hz");
    }
}
