//! Umbau eines Bands am laufenden Kanal-EQ (ge-17, Stevens Antwort vom 1.12.2026): Wechselt
//! die Art, die Flanke oder der Kanal, laufen altes und neues Filter 10 ms parallel und werden
//! überblendet. Das Band wirkt dabei durchgehend: kein Pegeleinbruch, kein Durchbruch dessen,
//! was das Filter sperrt, keine Sprungstelle, und ein dynamisches Band behält seinen Versatz.
//! Fahrten ohne Umbau rechnen Bit für Bit wie vor der Änderung.
mod eq_hilfe;
use eq_hilfe::*;
use osynth_geraete::eq::UEBERBLENDE_S;
use osynth_geraete::{Geteilt, Instanz, messung};
use osynth_modell::{DynQuelle, EigenGeraet, EqBand, EqEinstellung, EqKanal, EqTyp};
use std::sync::Arc;

const FS: f64 = 48_000.0;
/// Samples vor dem Umbau (das Band ist eingeschwungen)
const VORLAUF: usize = 48_000;

/// Signal durch den EQ; vor jedem Block von 64 Samples darf `steuerung(sample, &mut einstellung)`
/// die Einstellung ändern, sie geht wie in der Engine über `Geteilt::abgleichen` ans Gerät.
/// Liefert beide Kanäle und je Block den Versatz des ersten Bands durch die Dynamik.
fn lauf(e: &EqEinstellung, ein_l: &[f32], ein_r: &[f32], mut steuerung: impl FnMut(usize, &mut EqEinstellung) -> bool) -> (Vec<f32>, Vec<f32>, Vec<f64>) {
    let (g, mut inst): (Arc<Geteilt>, Instanz) = instanz(e, FS);
    let mut e = e.clone();
    let (mut l, mut r) = (ein_l.to_vec(), ein_r.to_vec());
    let mut versatz = Vec::new();
    let mut pos = 0;
    while pos < l.len() {
        if steuerung(pos, &mut e) {
            g.abgleichen(&EigenGeraet::KanalEq(e.clone()));
        }
        let bis = (pos + 64).min(l.len());
        inst.prozess(&mut l[pos..bis], &mut r[pos..bis], None);
        versatz.push(g.anzeige.band_dyn_db[0].lesen() as f64);
        pos = bis;
    }
    (l, r, versatz)
}

/// Ein Umbau bei [`VORLAUF`]: von `vorher` nach `nachher`, gleiches Signal auf beiden Kanälen.
fn umbau(vorher: &EqBand, nachher: &EqBand, ein: &[f32]) -> (Vec<f32>, Vec<f32>, Vec<f64>) {
    let nachher = nachher.clone();
    lauf(&eq(std::slice::from_ref(vorher)), ein, ein, move |pos, e| {
        if pos == VORLAUF {
            e.baender[0] = EqBand { platz: 0, ..nachher.clone() };
        }
        pos == VORLAUF
    })
}

/// Hüllkurve eines Tons in dB bezogen auf die Spitze `amp` des Eingangs: Effektivwert über je
/// eine Periode (`periode` Samples), alle vier Samples, im Bereich `von..bis`.
fn huelle_db(x: &[f32], periode: usize, amp: f64, von: usize, bis: usize) -> Vec<f64> {
    (von..bis).step_by(4).map(|a| messung::db(messung::effektivwert(&x[a..a + periode]) * std::f64::consts::SQRT_2 / amp)).collect()
}

fn grenzen(h: &[f64]) -> (f64, f64) {
    (h.iter().copied().fold(f64::INFINITY, f64::min), h.iter().copied().fold(f64::NEG_INFINITY, f64::max))
}

/// Größter Sprung von Sample zu Sample.
fn groesster_sprung(x: &[f32]) -> f64 {
    x.windows(2).map(|w| (w[1] - w[0]).abs() as f64).fold(0.0, f64::max)
}

/// Mittlere Leistung des Ausgangs über viele Läufe mit Rauschen, in Fenstern von 0,5 ms, in dB
/// bezogen auf die Leistung des Eingangs: (Hüllkurve von 0 bis 30 ms nach dem Umbau, Pegel
/// vorher, Pegel nachher).
fn rausch_huelle(vorher: &EqBand, nachher: &EqBand, rosa_rauschen: bool) -> (Vec<f64>, f64, f64) {
    let n = VORLAUF + 24_000;
    let fenster = 24;
    let mut h = vec![0.0f64; 1440 / fenster];
    let (mut ein_p, mut vor_p, mut nach_p) = (0.0, 0.0, 0.0);
    let p = |x: &[f32]| x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len() as f64;
    for saat in 0..64 {
        let ein = if rosa_rauschen { rosa(n, 0.5, 300 + saat) } else { rauschen(n, 0.5, 400 + saat) };
        let (l, _, _) = umbau(vorher, nachher, &ein);
        ein_p += p(&ein[VORLAUF - 9600..VORLAUF]);
        vor_p += p(&l[VORLAUF - 9600..VORLAUF]);
        nach_p += p(&l[n - 9600..]);
        for (k, w) in h.iter_mut().enumerate() {
            *w += p(&l[VORLAUF + k * fenster..VORLAUF + (k + 1) * fenster]);
        }
    }
    let db = |x: f64| 10.0 * (x / ein_p).log10();
    (h.into_iter().map(db).collect(), db(vor_p), db(nach_p))
}

#[test]
fn ueberblendung_dauert_zehn_millisekunden() {
    assert_eq!(UEBERBLENDE_S, 0.010);
}

#[test]
fn wechsel_der_art_ohne_pegeleinbruch() {
    // Ton 1 kHz in einer Glocke mit +12 dB; die Art wechselt zum Höhen-Shelf (+6 dB bei 1 kHz).
    // Früher fiel der Pegel dazwischen auf 0 dB (das Band wirkte 10 ms lang nicht).
    let ein = messung::sinus(1000.0, FS, 0.1, VORLAUF + 24_000);
    let (l, r, _) = umbau(&band(EqTyp::Glocke, 1000.0, 12.0, 1.0, 12), &band(EqTyp::HoehenRegal, 1000.0, 12.0, 0.71, 12), &ein);
    assert_eq!(l, r);
    let h = huelle_db(&l, 48, 0.1, VORLAUF - 480, VORLAUF + 2400);
    let (tief, hoch) = grenzen(&h);
    eprintln!("Glocke → Höhen-Shelf am Ton: Hüllkurve {tief:.2} … {hoch:.2} dB (vorher +12, nachher +6)");
    assert!((h[0] - 12.0).abs() < 0.05 && (h[h.len() - 1] - 6.0).abs() < 0.05, "vorher {} dB, nachher {} dB", h[0], h[h.len() - 1]);
    assert!(tief > 6.0 - 0.3, "Pegeleinbruch beim Umbau: bis {tief:.2} dB");
    assert!(hoch < 12.0 + 0.3, "Überhöhung beim Umbau: bis {hoch:.2} dB");
    // nach 20 ms steht der neue Pegel
    let nach = huelle_db(&l, 48, 0.1, VORLAUF + 960, VORLAUF + 1920);
    assert!(nach.iter().all(|v| (v - 6.0).abs() < 0.1), "20 ms nach dem Umbau: {:?}", grenzen(&nach));
    // keine Sprungstelle: nicht steiler als der Ton selbst bei +12 dB
    let steil = 2.0 * std::f64::consts::PI * 1000.0 / FS * 0.1 * 10f64.powf(12.0 / 20.0);
    let s = groesster_sprung(&l[VORLAUF - 480..VORLAUF + 2400]);
    assert!(s < 1.05 * steil, "größter Sprung {s}, der Ton selbst {steil}");
}

#[test]
fn wechsel_der_flanke_laesst_nichts_durch() {
    // Weißes Rauschen hinter einem Tiefpass bei 1 kHz; die Flanke wechselt von 24 auf 48 dB/Okt.
    // Früher kam dazwischen das ganze Rauschen durch (+13 dB für einige Millisekunden).
    let (h, vor, nach) = rausch_huelle(&band(EqTyp::Tiefpass, 1000.0, 0.0, 0.71, 24), &band(EqTyp::Tiefpass, 1000.0, 0.0, 0.71, 48), false);
    let (tief, hoch) = grenzen(&h);
    eprintln!("Tiefpass 24 → 48 dB/Okt am Rauschen: {tief:.2} … {hoch:.2} dB (vorher {vor:.2}, nachher {nach:.2})");
    // die Fenster von 0,5 ms streuen auch im Mittel über 64 Läufe um gut 1 dB
    assert!(hoch < vor.max(nach) + 1.5, "Durchbruch beim Umbau: {hoch:.2} dB gegen {vor:.2} dB vorher");
    // Nahe der Eckfrequenz sind die beiden Tiefpässe gegenphasig (24 dB/Okt dreht dort um 180°,
    // 48 dB/Okt um 360°): In der Mitte der Blende fehlt dieser Teil kurz, im Mittel knapp 3 dB.
    assert!(tief > vor.min(nach) - 4.0, "Einbruch beim Umbau: {tief:.2} dB");
}

#[test]
fn wechsel_der_art_am_rauschen_ohne_einbruch() {
    // Rosa Rauschen in einem Tiefen-Shelf mit +12 dB; die Art wechselt zur Glocke. Früher fiel
    // der Pegel dazwischen um 4 dB unter den kleineren der beiden Werte.
    let (h, vor, nach) = rausch_huelle(&band(EqTyp::TiefenRegal, 200.0, 12.0, 0.71, 12), &band(EqTyp::Glocke, 200.0, 12.0, 0.7, 12), true);
    let (tief, hoch) = grenzen(&h);
    eprintln!("Tiefen-Shelf → Glocke am rosa Rauschen: {tief:.2} … {hoch:.2} dB (vorher {vor:.2}, nachher {nach:.2})");
    // die Fenster von 0,5 ms streuen auch im Mittel über 64 Läufe um etwa 1 dB
    assert!(tief > vor.min(nach) - 2.5, "Einbruch beim Umbau: {tief:.2} dB gegen {:.2} dB", vor.min(nach));
    assert!(hoch < vor.max(nach) + 1.5, "Überhöhung beim Umbau: {hoch:.2} dB");
}

#[test]
fn kanalwechsel_ueberblendet_beide_kanaele() {
    // Gleiches Signal auf beiden Kanälen ist reine Mitte: Stereo → Mitte ändert am Klang nichts,
    // der Pegel bleibt also durchgehend bei +12 dB (früher: Einbruch auf 0 dB).
    let ein = messung::sinus(1000.0, FS, 0.1, VORLAUF + 24_000);
    let b = band(EqTyp::Glocke, 1000.0, 12.0, 1.0, 12);
    let (l, r, _) = umbau(&b, &EqBand { kanal: EqKanal::Mitte, ..b.clone() }, &ein);
    assert_eq!(l, r);
    let (tief, hoch) = grenzen(&huelle_db(&l, 48, 0.1, VORLAUF - 480, VORLAUF + 2400));
    eprintln!("Stereo → Mitte: {tief:.3} … {hoch:.3} dB");
    assert!((tief - 12.0).abs() < 0.2 && (hoch - 12.0).abs() < 0.2, "Stereo → Mitte: {tief:.2} … {hoch:.2} dB statt durchgehend +12 dB");
    // Stereo → Links: links bleibt bearbeitet, rechts gleitet ohne Einbruch auf den Eingang
    let (l, r, _) = umbau(&b, &EqBand { kanal: EqKanal::Links, ..b.clone() }, &ein);
    let (tief, hoch) = grenzen(&huelle_db(&l, 48, 0.1, VORLAUF - 480, VORLAUF + 2400));
    assert!((tief - 12.0).abs() < 0.2 && (hoch - 12.0).abs() < 0.2, "links bei Stereo → Links: {tief:.2} … {hoch:.2} dB");
    let hr = huelle_db(&r, 48, 0.1, VORLAUF - 480, VORLAUF + 2400);
    let (tief, hoch) = grenzen(&hr);
    assert!(tief > -0.2 && hoch < 12.2 && hr[hr.len() - 1].abs() < 0.05, "rechts bei Stereo → Links: {tief:.2} … {hoch:.2} dB, am Ende {}", hr[hr.len() - 1]);
    // der Weg rechts ist eine Blende: fällt, ohne wieder zu steigen
    assert!(hr.windows(2).all(|w| w[1] <= w[0] + 0.02), "rechts fällt nicht stetig");
    // Links → Seite, Seite → Rechts, Rechts → Stereo: nie lauter als +12 dB, nie leiser als der Eingang
    for (von, nach) in [(EqKanal::Links, EqKanal::Seite), (EqKanal::Seite, EqKanal::Rechts), (EqKanal::Rechts, EqKanal::Stereo), (EqKanal::Mitte, EqKanal::Stereo)] {
        let (l, r, _) = umbau(&EqBand { kanal: von, ..b.clone() }, &EqBand { kanal: nach, ..b.clone() }, &ein);
        for (name, x) in [("links", &l), ("rechts", &r)] {
            let (tief, hoch) = grenzen(&huelle_db(x, 48, 0.1, VORLAUF - 480, VORLAUF + 2400));
            assert!(tief > -0.2 && hoch < 12.2, "{von:?} → {nach:?}, {name}: {tief:.2} … {hoch:.2} dB");
        }
    }
}

#[test]
fn dynamisches_band_behaelt_seinen_versatz() {
    // Dynamische Glocke, voll angesprochen (−12 dB). Früher setzte der Umbau die Dynamik zurück:
    // Das Band sprang für die Attack-Zeit auf 0 dB zurück (+12 dB am Ausgang).
    let ein = messung::sinus(1000.0, FS, 0.1, VORLAUF + 24_000);
    // (Dynamik im Modus „Klassisch“, um die es bei ge-17 ging; der Modus „Band“ steht in
    // `eq_dynamik_band.rs`)
    let d = EqBand { dyn_modus: osynth_modell::DynModus::Klassisch, dynamik_db: -12.0, schwelle_db: -40.0, schwelle_auto: false, attack_ms: 20.0, release_ms: 150.0, ..band(EqTyp::Glocke, 1000.0, 0.0, 1.0, 12) };
    let faelle: [(&str, EqBand, f64); 3] = [
        ("Kanal Stereo → Mitte", EqBand { kanal: EqKanal::Mitte, ..d.clone() }, -12.0),
        // der Detektor des Shelfs (Hochpass bei 1 kHz) hört den Ton 3 dB leiser, immer noch weit
        // über der Schwelle; das Shelf selbst hat bei seiner Eckfrequenz den halben Gain
        ("Art Glocke → Höhen-Shelf", EqBand { typ: EqTyp::HoehenRegal, q: 0.71, ..d.clone() }, -6.0),
        ("Kanal Stereo → Links", EqBand { kanal: EqKanal::Links, ..d.clone() }, -12.0),
    ];
    for (name, nachher, pegel_nachher) in faelle {
        let (l, _, versatz) = umbau(&d, &nachher, &ein);
        let ab = VORLAUF / 64;
        assert!((versatz[ab - 1] + 12.0).abs() < 0.05, "{name}: vor dem Umbau {} dB", versatz[ab - 1]);
        let kleinster = versatz[ab..].iter().copied().fold(f64::NEG_INFINITY, f64::max);
        eprintln!("{name}: Versatz nach dem Umbau höchstens {kleinster:.2} dB (voll: −12)");
        assert!(kleinster < -11.5, "{name}: die Dynamik fällt beim Umbau zurück, Versatz bis {kleinster:.2} dB");
        let (tief, hoch) = grenzen(&huelle_db(&l, 48, 0.1, VORLAUF - 480, VORLAUF + 4800));
        assert!(hoch < pegel_nachher.max(-12.0) + 0.3 && tief > pegel_nachher.min(-12.0) - 0.3, "{name}: Pegel {tief:.2} … {hoch:.2} dB");
    }
    // Sidechain als Quelle: derselbe Weg
    let mut s = d.clone();
    s.dyn_quelle = DynQuelle::Sidechain;
    let (g, mut inst) = instanz(&eq(std::slice::from_ref(&s)), FS);
    let leise = messung::sinus(1000.0, FS, 0.001, VORLAUF + 9600);
    let sc = messung::sinus(1000.0, FS, 0.5, VORLAUF + 9600);
    let (mut l, mut r) = (leise.clone(), leise.clone());
    let mut hoechster = f64::NEG_INFINITY;
    for pos in (0..l.len()).step_by(64) {
        if pos == VORLAUF {
            g.abgleichen(&EigenGeraet::KanalEq(eq(&[EqBand { typ: EqTyp::TiefenRegal, q: 0.71, ..s.clone() }])));
        }
        inst.prozess(&mut l[pos..pos + 64], &mut r[pos..pos + 64], Some([&sc[pos..pos + 64], &sc[pos..pos + 64]]));
        if pos >= VORLAUF {
            hoechster = hoechster.max(g.anzeige.band_dyn_db[0].lesen() as f64);
        }
    }
    assert!(hoechster < -11.5, "Sidechain: die Dynamik fällt beim Umbau zurück, Versatz bis {hoechster:.2} dB");
}

#[test]
fn zweiter_umbau_waehrend_der_ueberblendung_bleibt_sauber() {
    let ein = messung::sinus(1000.0, FS, 0.1, VORLAUF + 24_000);
    let a = band(EqTyp::Glocke, 1000.0, 12.0, 1.0, 12);
    let b = band(EqTyp::HoehenRegal, 1000.0, 12.0, 0.71, 12);
    let c = band(EqTyp::Glocke, 1000.0, 9.0, 3.0, 12);
    let steil = 2.0 * std::f64::consts::PI * 1000.0 / FS * 0.1 * 10f64.powf(12.0 / 20.0);
    // A → B, 3 ms später (mitten in der Überblendung) B → C bzw. zurück nach A
    for (name, zweites, pegel_ende) in [("A → B → C", c.clone(), 9.0), ("A → B → A", a.clone(), 12.0)] {
        let (erstes, zweites) = (b.clone(), zweites);
        let (l, r, _) = lauf(&eq(std::slice::from_ref(&a)), &ein, &ein, |pos, e| {
            if pos == VORLAUF {
                e.baender[0] = EqBand { platz: 0, ..erstes.clone() };
            } else if pos == VORLAUF + 128 {
                e.baender[0] = EqBand { platz: 0, ..zweites.clone() };
            }
            pos == VORLAUF || pos == VORLAUF + 128
        });
        assert_eq!(l, r);
        let h = huelle_db(&l, 48, 0.1, VORLAUF - 480, VORLAUF + 4800);
        let (tief, hoch) = grenzen(&h);
        let s = groesster_sprung(&l[VORLAUF - 480..VORLAUF + 4800]);
        eprintln!("{name}: Hüllkurve {tief:.2} … {hoch:.2} dB, größter Sprung {:.3} des Tons", s / steil);
        // alle drei Filter heben den Ton um +6 bis +12 dB mit ähnlicher Phase: dazwischen bleibt es
        // (0,3 dB darunter: die schmale Glocke C schwingt in ihrer ersten Millisekunde erst ein)
        assert!(tief > 6.0 - 0.5 && hoch < 12.0 + 0.3, "{name}: Hüllkurve {tief:.2} … {hoch:.2} dB");
        assert!(s < 1.05 * steil, "{name}: Sprungstelle, {s} gegen {steil}");
        assert!((h[h.len() - 1] - pegel_ende).abs() < 0.05, "{name}: am Ende {} statt {pegel_ende} dB", h[h.len() - 1]);
        // spätestens 2 · 10 ms nach dem zweiten Umbau steht das letzte Filter
        let fertig = huelle_db(&l, 48, 0.1, VORLAUF + 128 + 960 + 96, VORLAUF + 4800);
        assert!(fertig.iter().all(|v| (v - pegel_ende).abs() < 0.1), "{name}: 20 ms nach dem zweiten Umbau noch nicht am Ziel: {:?}", grenzen(&fertig));
    }
    // Dauerfeuer: alle 2 ms ein anderer Aufbau (Art, Flanke, Kanal), 200 ms lang
    // (Filter, die den Ton alle anheben und seine Phase ähnlich lassen; sonst senkt die Blende
    // zwischen zwei gegenphasigen Filtern den Ton kurz ab, siehe Messbericht)
    let folge = [
        band(EqTyp::HoehenRegal, 1000.0, 12.0, 0.71, 12),
        band(EqTyp::HoehenRegal, 500.0, 12.0, 0.71, 24),
        EqBand { kanal: EqKanal::Mitte, ..band(EqTyp::Glocke, 1000.0, 12.0, 1.0, 12) },
        band(EqTyp::HoehenRegal, 500.0, 12.0, 0.71, 48),
        band(EqTyp::Glocke, 1000.0, 12.0, 1.0, 12),
    ];
    let (l, r, _) = lauf(&eq(std::slice::from_ref(&a)), &ein, &ein, |pos, e| {
        let dran = pos >= VORLAUF && pos < VORLAUF + 9600 && (pos - VORLAUF) % 128 == 0;
        if dran {
            e.baender[0] = EqBand { platz: 0, ..folge[((pos - VORLAUF) / 128) % folge.len()].clone() };
        }
        dran
    });
    assert_eq!(l, r);
    let h = huelle_db(&l, 48, 0.1, VORLAUF - 480, VORLAUF + 14_400);
    let (tief, hoch) = grenzen(&h);
    let s = groesster_sprung(&l[VORLAUF - 480..VORLAUF + 14_400]);
    eprintln!("Dauerfeuer: Hüllkurve {tief:.2} … {hoch:.2} dB, größter Sprung {:.3} des Tons", s / steil);
    assert!(tief > 6.0 - 0.5 && hoch < 12.0 + 0.3, "Dauerfeuer: Hüllkurve {tief:.2} … {hoch:.2} dB");
    assert!(s < 1.05 * steil, "Dauerfeuer: Sprungstelle, {s} gegen {steil}");
    // das letzte der Folge ist die Glocke mit +12 dB
    assert!((h[h.len() - 1] - 12.0).abs() < 0.05, "Dauerfeuer: am Ende {} dB", h[h.len() - 1]);
    // oberhalb des Tons bleibt es still (kein Knacken): Energie abseits von 1 kHz
    let z = messung::zipper_db(&l[VORLAUF - 4800..VORLAUF + 14_400], 1000.0, FS, 2500.0);
    eprintln!("Dauerfeuer: Energie abseits des Tons (±2,5 kHz) {z:.1} dB");
    assert!(z < -60.0, "Dauerfeuer: Energie abseits des Tons {z:.1} dB");
}

#[test]
fn umbau_waehrend_das_band_ausblendet_und_wieder_an() {
    // Band aus (blendet 5 ms aus), mittendrin wechselt die Art, dann wieder an: nichts springt,
    // und danach steht das neue Filter.
    let ein = messung::sinus(1000.0, FS, 0.1, VORLAUF + 24_000);
    let a = band(EqTyp::Glocke, 1000.0, 12.0, 1.0, 12);
    let (l, _, _) = lauf(&eq(std::slice::from_ref(&a)), &ein, &ein, |pos, e| {
        match pos.checked_sub(VORLAUF) {
            Some(0) => e.baender[0].an = false,
            Some(128) => e.baender[0].typ = EqTyp::HoehenRegal,
            Some(1920) => e.baender[0].an = true,
            Some(2048) => e.baender[0].flanke = 48,
            _ => return false,
        }
        true
    });
    let steil = 2.0 * std::f64::consts::PI * 1000.0 / FS * 0.1 * 10f64.powf(12.0 / 20.0);
    let s = groesster_sprung(&l[VORLAUF - 480..VORLAUF + 9600]);
    assert!(s < 1.05 * steil, "Sprungstelle: {s} gegen {steil}");
    let h = huelle_db(&l, 48, 0.1, VORLAUF - 480, VORLAUF + 9600);
    let (tief, hoch) = grenzen(&h);
    assert!(tief > -0.3 && hoch < 12.3, "Hüllkurve {tief:.2} … {hoch:.2} dB");
    // aus: 0 dB; am Ende: Höhen-Shelf 48 dB/Okt, +6 dB bei der Eckfrequenz
    let aus = huelle_db(&l, 48, 0.1, VORLAUF + 960, VORLAUF + 1800);
    assert!(aus.iter().all(|v| v.abs() < 0.05), "ausgeschaltet: {:?}", grenzen(&aus));
    assert!((h[h.len() - 1] - 6.0).abs() < 0.05, "am Ende {} dB", h[h.len() - 1]);
}

/// FNV-1a über die Bits beider Kanäle.
fn pruefsumme(l: &[f32], r: &[f32]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for v in l.iter().chain(r) {
        for b in v.to_bits().to_le_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    h
}

#[test]
fn fahrten_ohne_umbau_rechnen_bitgleich_wie_vor_ge17() {
    // Acht Bänder aller Arten und Kanalwege, eines dynamisch an der Sidechain. Gain, Frequenz, Q,
    // Dynamik, Ausgang und Skalierung fahren, Bänder gehen an und aus, eines wird gelöscht und
    // wieder angelegt; Art, Flanke und Kanal bleiben, wie sie sind. Die Prüfsumme stammt vom
    // Stand vor ge-17 (Commit e72f771): Ohne Umbau darf sich kein Bit ändern.
    let n = 96_000;
    let mut baender: Vec<EqBand> = (0..8)
        .map(|i| {
            let mut b = band(EqTyp::ALLE[i], 60.0 * 2.3f64.powi(i as i32), if i % 2 == 0 { 5.0 } else { -7.0 }, 0.6 + 0.4 * i as f64, [12, 24, 48, 96][i % 4]);
            b.kanal = EqKanal::ALLE[i % 5];
            // Rechenstand der Bänder von damals (so lädt ein altes Projekt): Auch nach OSY-59
            // darf sich an ihnen kein Bit ändern.
            b.stand = osynth_modell::EQ_STAND_R521;
            // … und ihre Dynamik rechnet klassisch (Q2: `dyn_modus` fehlt in alten Projekten)
            b.dyn_modus = osynth_modell::DynModus::Klassisch;
            b
        })
        .collect();
    baender[0].dynamik_db = -9.0;
    baender[0].schwelle_auto = false;
    baender[0].schwelle_db = -35.0;
    baender[0].dyn_quelle = DynQuelle::Sidechain;
    let e = eq(&baender);
    let (g, mut inst) = instanz(&e, 44_100.0);
    let mut e = e.clone();
    let (mut l, mut r) = (rauschen(n, 0.4, 31), rauschen(n, 0.4, 32));
    let sc = rauschen(n, 0.6, 33);
    let mut pos = 0;
    let mut nr = 0usize;
    while pos < n {
        if nr % 5 == 0 {
            let t = nr as f64;
            for (i, b) in e.baender.iter_mut().enumerate() {
                b.gain_db = 9.0 * (t * 0.011 + i as f64).sin();
                b.frequenz = 60.0 * 2.3f64.powi(i as i32) * 2f64.powf((t * 0.007 + i as f64).sin());
                b.q = 0.4 + 2.0 * (0.5 + 0.5 * (t * 0.005 + i as f64).cos());
            }
            e.baender[0].dynamik_db = -9.0 + 6.0 * (t * 0.003).sin();
            e.baender[3].an = (nr / 200) % 2 == 0;
            e.ausgang_db = 4.0 * (t * 0.002).sin();
            e.skalierung = 1.0 + 0.6 * (t * 0.0013).sin();
            let mut geraet = EigenGeraet::KanalEq(e.clone());
            if (nr / 350) % 2 == 1 {
                geraet.setzen(osynth_modell::eq_param::band(5, osynth_modell::eq_param::BENUTZT), 0.0);
            }
            g.abgleichen(&geraet);
        }
        let bis = (pos + [64, 256, 17, 128, 333][nr % 5]).min(n);
        let seite = (nr % 11 != 0).then(|| [&sc[pos..bis], &sc[pos..bis]]);
        inst.prozess(&mut l[pos..bis], &mut r[pos..bis], seite);
        pos = bis;
        nr += 1;
    }
    assert!(l.iter().chain(&r).all(|v| v.is_finite()));
    let summe = pruefsumme(&l, &r);
    eprintln!("Prüfsumme der Fahrten ohne Umbau: {summe:#018x}");
    assert_eq!(summe, PRUEFSUMME_VOR_GE17, "Fahrten ohne Umbau rechnen anders als vor ge-17");
}

/// Mit dem Stand vor ge-17 (Commit e72f771) erzeugt, Debug- und Release-Bau gleich.
const PRUEFSUMME_VOR_GE17: u64 = 0x1839_e420_6650_2999;
