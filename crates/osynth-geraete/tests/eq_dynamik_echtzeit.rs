//! Echtzeit und Robustheit der neuen Dynamik des Kanal-EQ (OSY-59, Paket Q2): Modus „Band“
//! (`eq::bandregler`) und spektrale Dynamik (`eq::spektral`) reservieren im Audio-Weg keinen
//! Speicher, rechnen bei jeder Blockgröße dasselbe, melden ihre Latenz und fangen NaN und Inf ab.
mod eq_hilfe;
use assert_no_alloc::assert_no_alloc;
use eq_hilfe::*;
use osynth_geraete::bausteine::denormal::Schutz;
use osynth_geraete::{Geteilt, Instanz, messung};
use osynth_modell::{DynAusloeser, DynModus, DynQuelle, EQ_BAENDER, EQ_FLANKEN, EigenArt, EigenGeraet, EqAufloesung, EqBand, EqEinstellung, EqKanal, EqPhasenmodus, EqTyp, eq_param, param_bereich};

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

/// 24 Bänder: alle Arten und Kanalwege, alle drei Dynamik-Modi, Auslöser Band und frei.
fn volle_besetzung() -> EqEinstellung {
    let mut baender = Vec::new();
    for i in 0..EQ_BAENDER {
        let typ = [EqTyp::Glocke, EqTyp::TiefenRegal, EqTyp::HoehenRegal, EqTyp::Glocke, EqTyp::Hochpass, EqTyp::Glocke][i % 6];
        let mut b = band(typ, 40.0 * 1.3f64.powi(i as i32), if i % 2 == 0 { 4.0 } else { -3.0 }, 0.4 + 0.2 * i as f64, EQ_FLANKEN[i % 8]);
        b.kanal = EqKanal::ALLE[i % 5];
        b.dynamik_db = if i % 2 == 0 { -8.0 } else { 6.0 };
        b.dyn_modus = DynModus::ALLE[i % 3];
        b.schwelle_auto = i % 4 == 0;
        b.schwelle_db = -45.0;
        b.dyn_attack = (i % 5) as f64 / 4.0;
        b.dyn_release = (i % 7) as f64 / 6.0;
        b.dyn_quelle = if i % 5 == 0 { DynQuelle::Sidechain } else { DynQuelle::Eigen };
        if i % 4 == 1 {
            b.dyn_ausloeser = DynAusloeser::Frei;
            b.ausloeser_tief = 200.0;
            b.ausloeser_hoch = 3000.0;
        }
        b.spektral_dichte = (i % 3) as f64 / 2.0;
        b.spektral_neigung = i % 2 == 0;
        baender.push(b);
    }
    eq(&baender)
}

#[test]
fn neue_dynamik_reserviert_im_audio_weg_nichts() {
    let fs = 48_000.0;
    let mut e = volle_besetzung();
    assert!(e.spektral());
    let (g, mut inst) = instanz(&e, fs);
    assert_eq!(inst.latenz(), 4096);
    let ein_l = rauschen(BLOCK, 0.3, 21);
    let ein_r = rauschen(BLOCK, 0.3, 22);
    let sc = rauschen(BLOCK, 0.5, 23);
    let mut l = vec![0.0f32; BLOCK];
    let mut r = vec![0.0f32; BLOCK];
    let bereich = |k| param_bereich(EigenArt::KanalEq, eq_param::band_ext(0, k)).unwrap();
    for nr in 0..3000usize {
        // Steuerung (darf reservieren): Einstellungen der Dynamik ändern
        if nr % 4 == 0 {
            let i = (nr / 4) % EQ_BAENDER;
            let b = &mut e.baender[i];
            b.dynamik_db = 10.0 * ((nr as f64) * 0.011).sin();
            b.schwelle_db = -50.0 + 20.0 * ((nr as f64) * 0.004).cos();
            b.dyn_attack = 0.5 + 0.5 * ((nr as f64) * 0.02).sin();
            b.dyn_release = 0.5 + 0.5 * ((nr as f64) * 0.03).cos();
            b.frequenz = 50.0 * 300f64.powf(0.5 + 0.5 * ((nr as f64) * 0.006 + i as f64).sin());
            b.q = 0.2 + 4.0 * (0.5 + 0.5 * ((nr as f64) * 0.01).cos());
            if nr % 120 == 0 {
                b.dyn_modus = DynModus::ALLE[(nr / 120) % 3];
                b.typ = [EqTyp::Glocke, EqTyp::HoehenRegal, EqTyp::TiefenRegal][(nr / 120) % 3];
                b.kanal = EqKanal::ALLE[(nr / 120) % 5];
                b.flanke = EQ_FLANKEN[(nr / 120) % 8];
                b.dyn_ausloeser = if (nr / 120) % 2 == 0 { DynAusloeser::Band } else { DynAusloeser::Frei };
            }
            if nr % 200 == 0 {
                b.an = !b.an;
            }
            e.skalierung = 1.0 + 0.5 * ((nr as f64) * 0.003).sin();
            // Platz 2 bleibt spektral und an, damit die Stufe immer zu tun hat
            e.baender[2].dyn_modus = DynModus::Spektral;
            e.baender[2].an = true;
            e.baender[2].typ = EqTyp::Glocke;
            g.abgleichen(&EigenGeraet::KanalEq(e.clone()));
        }
        let n = [BLOCK, 64, 1, 333, 128, 17][nr % 6];
        l[..n].copy_from_slice(&ein_l[..n]);
        r[..n].copy_from_slice(&ein_r[..n]);
        assert_no_alloc(|| {
            let _schutz = Schutz::an();
            // Automation der neuen Parameter, zeitgenau über normierte Werte
            let platz = (nr % EQ_BAENDER) as u8;
            inst.parameter_normiert(eq_param::band_ext(platz, eq_param::DYN_ATTACK), bereich(eq_param::DYN_ATTACK).normiert(0.5 + 0.4 * ((nr as f64) * 0.05).sin()));
            inst.parameter_normiert(eq_param::band_ext(platz, eq_param::SPEKTRAL_DICHTE), (nr % 11) as f64 / 10.0);
            inst.parameter_normiert(eq_param::band_ext(platz, eq_param::AUSLOESER_TIEF), (nr % 13) as f64 / 12.0);
            if nr % 50 == 0 {
                inst.parameter_normiert(eq_param::band_ext(platz, eq_param::DYN_MODUS), (nr / 50 % 3) as f64 / 2.0);
            }
            let seite = (nr % 7 != 0).then(|| [&sc[..n], &sc[..n]]);
            inst.prozess(&mut l[..n], &mut r[..n], seite);
        });
        assert!(l[..n].iter().chain(&r[..n]).all(|v| v.is_finite() && v.abs() < 1.0e4), "Block {nr}: Ausgang entgleist");
    }
    assert_no_alloc(|| inst.zuruecksetzen());
}

/// Signal durch ein frisches Gerät, in Blöcken der Größe `block`.
fn rechnen(e: &EqEinstellung, l: &[f32], r: &[f32], sc: &[f32], block: usize) -> (Vec<f32>, Vec<f32>, usize) {
    let (_g, mut inst) = instanz(e, 48_000.0);
    let (mut a, mut b) = (l.to_vec(), r.to_vec());
    durchlauf(&mut inst, &mut a, &mut b, Some((sc, sc)), block);
    (a, b, inst.latenz())
}

#[test]
fn blockgroesse_aendert_das_ergebnis_nicht() {
    // Bandregler und spektrale Stufe rechnen in ihrem eigenen Takt: von Blockgröße 1 bis
    // max_block kommt Bit für Bit dasselbe heraus.
    let n = 40_000;
    let l: Vec<f32> = rosa(n, 0.8, 5).iter().enumerate().map(|(i, v)| v * if (i / 7000) % 2 == 0 { 1.0 } else { 0.1 }).collect();
    let r = rosa(n, 0.8, 6);
    let sc = rosa(n, 0.5, 7);
    let e = volle_besetzung();
    let (bl, br, latenz) = rechnen(&e, &l, &r, &sc, BLOCK);
    assert_eq!(latenz, 4096);
    assert!(bl.iter().zip(&l).any(|(a, b)| a != b), "die Geräte tun etwas");
    // (17 und 33 teilen den Takt des EQ an immer anderen Stellen: Daran fiel auf, dass der
    // klassische Detektor seine Summe je Teilstück bildete und in der letzten Stelle von den
    // Blockgrenzen abhing; hinter der spektralen Stufe wurde das in einem Sample sichtbar.)
    for block in [1, 2, 15, 16, 17, 33, 64, 100, 511] {
        let (a, b, _) = rechnen(&e, &l, &r, &sc, block);
        assert!(a == bl && b == br, "Blockgröße {block}: anderes Ergebnis als bei {BLOCK}");
    }
}

#[test]
fn latenz_gemeldet_und_gemessen() {
    let fs = 48_000.0;
    let spektral = |aufloesung| {
        let mut b = EqBand { dyn_modus: DynModus::Spektral, dynamik_db: -12.0, schwelle_auto: false, schwelle_db: -40.0, ..band(EqTyp::Glocke, 1000.0, 0.0, 0.7, 12) };
        b.spektral_neigung = false;
        let mut e = eq(&[b, band(EqTyp::HoehenRegal, 8000.0, 3.0, 0.7, 12)]);
        e.aufloesung = aufloesung;
        e
    };
    for (aufloesung, soll) in [(EqAufloesung::Niedrig, 2048), (EqAufloesung::Mittel, 4096), (EqAufloesung::Hoch, 8192), (EqAufloesung::Maximal, 8192)] {
        let e = spektral(aufloesung);
        // die Engine fragt das Modell, das Gerät meldet dasselbe
        assert_eq!(osynth_geraete::latenz(&EigenGeraet::KanalEq(e.clone()), fs), soll);
        let (_g, mut inst) = instanz(&e, fs);
        assert_eq!(inst.latenz(), soll);
        // leiser Impuls (unter der Schwelle): kommt genau um die Latenz verzögert an, das
        // statische Shelf dahinter wirkt
        let mut l = messung::impuls(0.001, 3 * soll);
        let mut r = l.clone();
        durchlauf(&mut inst, &mut l, &mut r, None, 256);
        let spitze = l.iter().enumerate().max_by(|a, b| a.1.abs().total_cmp(&b.1.abs())).unwrap().0;
        assert_eq!(spitze, soll, "{aufloesung:?}: Spitze der Impulsantwort");
        assert!(l[..soll].iter().all(|v| *v == 0.0));
    }
    // 96 kHz: doppeltes Fenster, gleiche Dauer
    assert_eq!(osynth_geraete::latenz(&EigenGeraet::KanalEq(spektral(EqAufloesung::Mittel)), 96_000.0), 8192);
    // mit den Phasenmodi von Q1 addiert sich die Latenz: natürliche Phase 320, lineare Phase
    // (Mittel) 5120, dazu das Fenster der spektralen Stufe; die Spitze eines leisen Impulses
    // liegt genau dort
    for (modus, soll) in [(EqPhasenmodus::Natuerlich, 320 + 4096), (EqPhasenmodus::Linear, 5120 + 4096)] {
        let mut e = spektral(EqAufloesung::Mittel);
        e.phasenmodus = modus;
        assert_eq!(osynth_geraete::latenz(&EigenGeraet::KanalEq(e.clone()), fs), soll);
        let (_g, mut inst) = instanz(&e, fs);
        assert_eq!(inst.latenz(), soll, "{modus:?}");
        let mut l = messung::impuls(0.001, 3 * soll);
        let mut r = l.clone();
        durchlauf(&mut inst, &mut l, &mut r, None, 256);
        let spitze = l.iter().enumerate().max_by(|a, b| a.1.abs().total_cmp(&b.1.abs())).unwrap().0;
        assert_eq!(spitze, soll, "{modus:?}: Spitze der Impulsantwort");
    }
    // ohne spektrales Band keine Latenz (auch nicht mit dynamischen Bändern im Modus „Band“)
    let mut ohne = spektral(EqAufloesung::Mittel);
    ohne.baender[0].dyn_modus = DynModus::Band;
    assert_eq!(osynth_geraete::latenz(&EigenGeraet::KanalEq(ohne.clone()), fs), 0);
    assert_eq!(instanz(&ohne, fs).1.latenz(), 0);
    // Umgehen bleibt bei spektralem Band zeitgleich: der trockene Weg ist ebenso verzögert
    let e = spektral(EqAufloesung::Mittel);
    let g = Geteilt::neu(&EigenGeraet::KanalEq(e));
    g.umgangen.store(true, std::sync::atomic::Ordering::Relaxed);
    let mut inst = Instanz::neu(g, fs, BLOCK);
    let mut l = messung::impuls(0.5, 3 * 4096);
    let mut r = l.clone();
    durchlauf(&mut inst, &mut l, &mut r, None, 256);
    assert_eq!(l.iter().position(|v| *v != 0.0), Some(4096));
    assert_eq!(l[4096], 0.5);
}

#[test]
fn nan_und_inf_werden_abgefangen() {
    let fs = 48_000.0;
    let e = volle_besetzung();
    for gift in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        for (links, rechts, seite) in [(true, true, false), (true, false, false), (false, true, false), (false, false, true)] {
            let (_g, mut inst) = instanz(&e, fs);
            let gut = rosa(8192, 0.5, 9);
            let sc = rosa(8192, 0.5, 10);
            let (mut l, mut r) = (gut.clone(), gut.clone());
            durchlauf(&mut inst, &mut l, &mut r, Some((&sc, &sc)), 256);
            // ein Block mit Gift
            let (mut l, mut r, mut s) = (gut[..256].to_vec(), gut[..256].to_vec(), sc[..256].to_vec());
            if links {
                l[100] = gift;
            }
            if rechts {
                r[7] = gift;
            }
            if seite {
                s[30] = gift;
            }
            inst.prozess(&mut l, &mut r, Some([&s, &s]));
            assert!(l.iter().chain(&r).all(|v| v.is_finite()), "{gift}: Ausgang im vergifteten Block");
            // danach erholt sich das Gerät: endlicher Ausgang, und es regelt wieder
            let (mut l, mut r) = (gut.clone(), gut.clone());
            durchlauf(&mut inst, &mut l, &mut r, Some((&sc, &sc)), 256);
            assert!(l.iter().chain(&r).all(|v| v.is_finite() && v.abs() < 100.0), "{gift}: Ausgang danach");
            assert!(l[4096..].iter().any(|v| *v != 0.0), "{gift}: stumm geblieben");
        }
    }
}

#[test]
fn stille_kostet_keine_denormalen_zahlen() {
    // Nach einem lauten Stück Stille: Detektoren, Regelung und Stufe kommen bei genau 0 an.
    let fs = 48_000.0;
    let e = volle_besetzung();
    let (g, mut inst) = instanz(&e, fs);
    let laut = rosa(48_000, 0.8, 3);
    let (mut l, mut r) = (laut.clone(), laut);
    durchlauf(&mut inst, &mut l, &mut r, None, 256);
    let (mut l, mut r) = (vec![0.0f32; 20 * 48_000], vec![0.0f32; 20 * 48_000]);
    {
        let _schutz = Schutz::an();
        durchlauf(&mut inst, &mut l, &mut r, None, 512);
    }
    assert!(l[19 * 48_000..].iter().chain(&r[19 * 48_000..]).all(|v| *v == 0.0), "nach 19 s Stille kommt noch etwas heraus");
    for platz in 0..EQ_BAENDER {
        assert_eq!(g.anzeige.band_dyn_db[platz].lesen(), 0.0, "Band {platz} regelt in der Stille noch");
    }
}
