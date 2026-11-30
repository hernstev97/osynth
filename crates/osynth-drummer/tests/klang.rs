//! Die Werks-Klänge lassen sich im Test nicht anhören, also werden sie gemessen:
//! Pegel, Gleichanteil, Anfang und Ende, Länge, Schwerpunkt im Spektrum, Grundton
//! und Ausklingzeit je Rolle.

use osynth_drummer::klang::{self, ABTASTRATE, Kit, KitArt, Klang, ziel_pegel_dbfs};
use osynth_drummer::messung::{
    anstieg_s, ausklingzeit_s, band_anteil, db, gleichanteil, grundton_hz, rms_dbfs,
    schwerpunkt_hz, spitze, spitze_dbfs,
};
use osynth_drummer::{Rolle, Stil};

fn kits() -> Vec<Kit> {
    KitArt::ALLE.into_iter().map(klang::kit).collect()
}

fn wo(kit: &Kit, k: &Klang) -> String {
    format!("Kit {} · {}", kit.art.name(), k.rolle.name())
}

/// Für jeden Klang jeder Rolle in jedem Kit.
fn fuer_alle(rolle: Rolle, pruefe: impl Fn(&Klang, &str)) {
    for kit in kits() {
        let k = kit.klang(rolle);
        pruefe(k, &wo(&kit, k));
    }
}

fn schwerpunkt(k: &Klang) -> f64 {
    schwerpunkt_hz(&k.samples, k.abtastrate)
}

fn ausklang(k: &Klang) -> f64 {
    ausklingzeit_s(&k.samples, k.abtastrate, 40.0)
}

fn band(k: &Klang, von: f64, bis: f64) -> f64 {
    band_anteil(&k.samples, k.abtastrate, von, bis)
}

/// Grundton im Ausklang, wenn die Tonhöhe angekommen ist.
fn grundton(k: &Klang) -> f64 {
    grundton_hz(&k.samples, k.abtastrate, 0.12, 0.4, 30.0, 1000.0)
}

// ---------------------------------------------------------------------------
// Für alle Klänge
// ---------------------------------------------------------------------------

#[test]
fn drei_kits_mit_allen_rollen() {
    assert_eq!(KitArt::ALLE.len(), 3);
    for kit in kits() {
        assert_eq!(kit.klaenge.len(), Rolle::ALLE.len());
        for (k, rolle) in kit.klaenge.iter().zip(Rolle::ALLE) {
            assert_eq!(k.rolle, rolle);
            assert_eq!(kit.klang(rolle).rolle, rolle);
            assert_eq!(k.abtastrate, 48_000);
            assert_eq!(k.abtastrate, ABTASTRATE);
            assert!(!k.samples.is_empty());
        }
        assert!(!kit.art.name().is_empty() && !kit.art.beschreibung().is_empty());
    }
    // Jeder Stil schlägt ein Kit vor, und jedes Kit wird von einem Stil gebraucht.
    for art in KitArt::ALLE {
        assert!(Stil::ALLE.iter().any(|s| s.kit() == art), "{} ungenutzt", art.name());
    }
}

#[test]
fn klaenge_sind_bei_jedem_aufruf_gleich() {
    for art in KitArt::ALLE {
        let a = klang::kit(art);
        let b = klang::kit(art);
        for (x, y) in a.klaenge.iter().zip(&b.klaenge) {
            // Bit für Bit, nicht nur ungefähr.
            let gleich = x.samples.len() == y.samples.len()
                && x.samples.iter().zip(&y.samples).all(|(p, q)| p.to_bits() == q.to_bits());
            assert!(gleich, "Kit {} · {}", art.name(), x.rolle);
        }
        for rolle in [Rolle::Kick, Rolle::Becken, Rolle::Perc] {
            assert_eq!(&klang::klang(art, rolle), a.klang(rolle));
        }
    }
}

#[test]
fn pegel_unter_vollaussteuerung_und_auf_die_rolle_normiert() {
    for kit in kits() {
        for k in &kit.klaenge {
            let w = wo(&kit, k);
            assert!(k.samples.iter().all(|s| s.is_finite()), "{w}: NaN oder Inf");
            let sp = spitze_dbfs(&k.samples);
            assert!(sp < 0.0, "{w}: Spitze {sp:.2} dBFS");
            let ziel = f64::from(ziel_pegel_dbfs(k.rolle));
            assert!((sp - ziel).abs() < 0.05, "{w}: Spitze {sp:.2} statt {ziel} dBFS");
            // Kein Klang ist nur ein einzelner Ausreißer: Der Effektivwert liegt in
            // einem vernünftigen Abstand zur Spitze.
            let abstand = sp - rms_dbfs(&k.samples);
            assert!((8.0..32.0).contains(&abstand), "{w}: Spitze zu RMS {abstand:.1} dB");
        }
        // Die Kick ist der lauteste Klang des Kits, Hats und Shaker liegen klar darunter.
        let kick = spitze(&kit.klang(Rolle::Kick).samples);
        for k in &kit.klaenge {
            assert!(spitze(&k.samples) <= kick, "{}", wo(&kit, k));
        }
        for rolle in [Rolle::HatZu, Rolle::HatOffen, Rolle::Ride, Rolle::Shaker] {
            assert!(spitze_dbfs(&kit.klang(rolle).samples) <= -8.0);
        }
    }
}

#[test]
fn kein_gleichanteil() {
    for kit in kits() {
        for k in &kit.klaenge {
            let dc = gleichanteil(&k.samples).abs();
            // Unter −100 dBFS.
            assert!(dc < 1e-5, "{}: Gleichanteil {:.0} dBFS", wo(&kit, k), db(dc));
            // Auch kein Rumpeln unter 20 Hz.
            let rumpeln = band(k, 0.0, 15.0);
            assert!(rumpeln < 0.005, "{}: {:.2} % unter 15 Hz", wo(&kit, k), rumpeln * 100.0);
        }
    }
}

#[test]
fn kein_knacken_an_anfang_und_ende() {
    for kit in kits() {
        for k in &kit.klaenge {
            let w = wo(&kit, k);
            let x = &k.samples;
            let sp = spitze(x);
            // Anfang: genau bei 0, und der erste Schritt ist klein gegen die Spitze.
            assert_eq!(x[0], 0.0, "{w}: erstes Sample");
            assert!(x[1].abs() < 0.05 * sp, "{w}: Sprung am Anfang {}", x[1]);
            // Ende: genau bei 0, die letzte Millisekunde liegt unter −60 dBFS und
            // läuft glatt aus.
            assert_eq!(*x.last().unwrap(), 0.0, "{w}: letztes Sample");
            let ende = &x[x.len() - 48..];
            assert!(spitze_dbfs(ende) < -60.0, "{w}: Ende bei {:.0} dBFS", spitze_dbfs(ende));
            // Davor ist der Klang schon ausgeklungen: Die letzten 5 % liegen 40 dB
            // unter der Spitze. Es wird also nichts Hörbares abgeschnitten.
            let schluss = &x[x.len() - x.len() / 20..];
            assert!(
                f64::from(spitze(schluss)) < f64::from(sp) * 0.01,
                "{w}: Schluss nur {:.0} dB unter der Spitze",
                db(f64::from(spitze(schluss) / sp))
            );
        }
    }
}

#[test]
fn laengen_passen_zur_rolle() {
    for kit in kits() {
        for k in &kit.klaenge {
            let (von, bis) = match k.rolle {
                Rolle::Kick => (0.4, 2.0),
                Rolle::Snare | Rolle::Clap => (0.3, 1.5),
                Rolle::HatZu => (0.05, 0.4),
                Rolle::HatOffen => (0.8, 2.5),
                Rolle::Ride => (1.5, 4.5),
                Rolle::Becken => (2.0, 6.0),
                Rolle::Rim => (0.04, 0.3),
                Rolle::TomTief | Rolle::TomHoch => (0.4, 2.0),
                Rolle::Shaker => (0.08, 0.5),
                Rolle::Perc => (0.2, 1.2),
            };
            let dauer = k.dauer_s();
            assert!((von..=bis).contains(&dauer), "{}: {dauer:.2} s", wo(&kit, k));
        }
    }
}

#[test]
fn kits_klingen_verschieden() {
    let kits = kits();
    for rolle in Rolle::ALLE {
        for i in 0..kits.len() {
            for j in i + 1..kits.len() {
                let (a, b) = (kits[i].klang(rolle), kits[j].klang(rolle));
                let verschieden = (schwerpunkt(a) / schwerpunkt(b)).ln().abs() > 0.03
                    || (ausklang(a) / ausklang(b)).ln().abs() > 0.1;
                assert!(
                    verschieden,
                    "{rolle}: {} und {} klingen gleich (Schwerpunkt {:.0}/{:.0} Hz, Ausklang {:.2}/{:.2} s)",
                    kits[i].art.name(),
                    kits[j].art.name(),
                    schwerpunkt(a),
                    schwerpunkt(b),
                    ausklang(a),
                    ausklang(b)
                );
            }
        }
    }
}

#[test]
fn wav_bytes_sind_eine_gueltige_datei() {
    let k = klang::klang(KitArt::Druck, Rolle::Snare);
    let b = k.wav_bytes();
    let u32_bei = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
    let u16_bei = |i: usize| u16::from_le_bytes(b[i..i + 2].try_into().unwrap());
    assert_eq!(&b[0..4], b"RIFF");
    assert_eq!(u32_bei(4) as usize, b.len() - 8);
    assert_eq!(&b[8..16], b"WAVEfmt ");
    assert_eq!(u32_bei(16), 16);
    assert_eq!((u16_bei(20), u16_bei(22)), (1, 1), "PCM, Mono");
    assert_eq!(u32_bei(24), 48_000);
    assert_eq!(u32_bei(28), 144_000);
    assert_eq!((u16_bei(32), u16_bei(34)), (3, 24));
    assert_eq!(&b[36..40], b"data");
    assert_eq!(u32_bei(40) as usize, k.samples.len() * 3);
    assert_eq!(b.len(), 44 + k.samples.len() * 3 + k.samples.len() % 2);
    assert_eq!(b.len() % 2, 0, "RIFF-Dateien haben eine gerade Länge");
    // Die Samples kommen bis auf die Rundung auf 24 Bit zurück.
    for (i, s) in k.samples.iter().enumerate() {
        let p = 44 + i * 3;
        let roh = i32::from_le_bytes([b[p], b[p + 1], b[p + 2], 0]) << 8 >> 8;
        let zurueck = roh as f32 / 8_388_607.0;
        assert!((zurueck - s).abs() < 1.0 / 8_000_000.0, "Sample {i}: {s} → {zurueck}");
    }
    // Übersteuerte Werte werden begrenzt statt umzuklappen.
    let laut = klang::wav_bytes(&[2.0, -2.0], 48_000);
    assert_eq!(&laut[44..], [0xFF, 0xFF, 0x7F, 0x01, 0x00, 0x80]);
    // Ungerade Datenlänge: ein Füllbyte am Ende, das nicht zu den Daten zählt.
    let ungerade = klang::wav_bytes(&[0.5], 48_000);
    assert_eq!(ungerade.len(), 48);
    assert_eq!(u32::from_le_bytes(ungerade[40..44].try_into().unwrap()), 3);
    assert_eq!(u32::from_le_bytes(ungerade[4..8].try_into().unwrap()), 40);
}

// ---------------------------------------------------------------------------
// Je Rolle
// ---------------------------------------------------------------------------

#[test]
fn kick_ist_tief_mit_grundton_um_50_hz() {
    fuer_alle(Rolle::Kick, |k, w| {
        let f = grundton(k);
        assert!((42.0..=60.0).contains(&f), "{w}: Grundton {f:.1} Hz");
        let s = schwerpunkt(k);
        assert!(s < 200.0, "{w}: Schwerpunkt {s:.0} Hz");
        assert!(band(k, 0.0, 200.0) > 0.8, "{w}: zu wenig unter 200 Hz");
        assert!(band(k, 5000.0, 24_000.0) < 0.01, "{w}: zu viel über 5 kHz");
        let aus = ausklang(k);
        assert!((0.3..=1.2).contains(&aus), "{w}: Ausklang {aus:.2} s");
        // Die Tonhöhe fällt: Am Anfang liegt der stärkste Ton höher als im Ausklang.
        let anfang = grundton_hz(&k.samples, k.abtastrate, 0.0, 0.03, 30.0, 1000.0);
        assert!(anfang > f * 1.15, "{w}: Tonhöhe fällt nicht ({anfang:.0} → {f:.0} Hz)");
        // Voller Pegel innerhalb der ersten 100 ms (Druck am Anfang, kein Anschwellen).
        assert!(anstieg_s(&k.samples, k.abtastrate) < 0.1, "{w}: später Höchstpegel");
    });
}

#[test]
fn kick_charakter_der_kits() {
    let kick = |art| klang::klang(art, Rolle::Kick);
    let (rund, druck, hart) = (kick(KitArt::Rund), kick(KitArt::Druck), kick(KitArt::Hart));
    // Rund klingt am längsten aus und ist am reinsten.
    assert!(ausklang(&rund) > ausklang(&druck) * 1.3);
    assert!(ausklang(&rund) > ausklang(&hart) * 1.3);
    assert!(band(&rund, 200.0, 24_000.0) < 0.02);
    // Hart hat durch die Sättigung am meisten Obertöne und den dichtesten Pegel.
    let obertoene = |k: &Klang| band(k, 120.0, 2000.0);
    assert!(obertoene(&hart) > obertoene(&druck));
    assert!(obertoene(&druck) > obertoene(&rund));
    assert!(rms_dbfs(&hart.samples) > rms_dbfs(&rund.samples) + 1.5);
}

#[test]
fn snare_hat_koerper_und_teppich() {
    fuer_alle(Rolle::Snare, |k, w| {
        let s = schwerpunkt(k);
        assert!((1000.0..=8000.0).contains(&s), "{w}: Schwerpunkt {s:.0} Hz");
        // Körper: ein Ton um 180–210 Hz.
        let f = grundton_hz(&k.samples, k.abtastrate, 0.02, 0.12, 100.0, 500.0);
        assert!((170.0..=240.0).contains(&f), "{w}: Körper bei {f:.0} Hz");
        assert!(band(k, 120.0, 500.0) > 0.08, "{w}: zu wenig Körper");
        // Teppich: Rauschen oberhalb von 2 kHz.
        assert!(band(k, 2000.0, 24_000.0) > 0.2, "{w}: zu wenig Teppich");
        let aus = ausklang(k);
        assert!((0.2..=0.8).contains(&aus), "{w}: Ausklang {aus:.2} s");
        assert!(anstieg_s(&k.samples, k.abtastrate) < 0.03, "{w}: träger Anschlag");
    });
}

#[test]
fn clap_zuendet_mehrfach_im_mittenband() {
    fuer_alle(Rolle::Clap, |k, w| {
        let s = schwerpunkt(k);
        assert!((1200.0..=5000.0).contains(&s), "{w}: Schwerpunkt {s:.0} Hz");
        assert!(band(k, 500.0, 6000.0) > 0.8, "{w}: Energie außerhalb des Mittenbands");
        assert!(band(k, 0.0, 250.0) < 0.01, "{w}: Bass im Clap");
        let aus = ausklang(k);
        assert!((0.2..=0.8).contains(&aus), "{w}: Ausklang {aus:.2} s");
        // Mehrfach gezündet: In den ersten 40 ms fällt die Hüllkurve mindestens
        // zweimal deutlich ab und steigt wieder an.
        let fenster = 48; // 1 ms
        let huelle: Vec<f32> = k.samples[..48 * 40].chunks(fenster).map(spitze).collect();
        let mut einbrueche = 0;
        let mut hoch = huelle[0];
        let mut tief = huelle[0];
        for h in &huelle[1..] {
            if *h < tief {
                tief = *h;
            }
            if tief < hoch * 0.5 && *h > tief * 1.8 {
                einbrueche += 1;
                hoch = *h;
                tief = *h;
            }
            if *h > hoch {
                hoch = *h;
                tief = *h;
            }
        }
        assert!(einbrueche >= 2, "{w}: nur {einbrueche} neue Zündungen: {huelle:?}");
    });
}

#[test]
fn hats_sind_hoch_die_geschlossene_kurz_die_offene_lang() {
    for kit in kits() {
        let zu = kit.klang(Rolle::HatZu);
        let offen = kit.klang(Rolle::HatOffen);
        for k in [zu, offen] {
            let w = wo(&kit, k);
            let s = schwerpunkt(k);
            assert!(s > 7000.0, "{w}: Schwerpunkt {s:.0} Hz");
            assert!(band(k, 5000.0, 24_000.0) > 0.9, "{w}: zu wenig über 5 kHz");
            assert!(band(k, 0.0, 1000.0) < 0.005, "{w}: Tiefen in der Hat");
        }
        let (kurz, lang) = (ausklang(zu), ausklang(offen));
        assert!(kurz < 0.2, "Kit {}: geschlossene Hat {kurz:.2} s", kit.art.name());
        assert!((0.5..=1.5).contains(&lang), "Kit {}: offene Hat {lang:.2} s", kit.art.name());
        assert!(lang > 4.0 * kurz);
        // Beide stammen aus demselben Metall: ähnlicher Schwerpunkt.
        assert!((schwerpunkt(zu) / schwerpunkt(offen)).ln().abs() < 0.15);
    }
}

#[test]
fn ride_und_becken_klingen_lang_und_hell() {
    for kit in kits() {
        let ride = kit.klang(Rolle::Ride);
        let becken = kit.klang(Rolle::Becken);
        let offen = kit.klang(Rolle::HatOffen);
        assert!(schwerpunkt(ride) > 4000.0, "{}", wo(&kit, ride));
        assert!(schwerpunkt(becken) > 6000.0, "{}", wo(&kit, becken));
        let (tr, tb) = (ausklang(ride), ausklang(becken));
        assert!((1.0..=3.0).contains(&tr), "{}: {tr:.2} s", wo(&kit, ride));
        assert!((1.5..=4.0).contains(&tb), "{}: {tb:.2} s", wo(&kit, becken));
        assert!(tb > tr, "Becken klingt länger als Ride");
        assert!(tr > ausklang(offen), "Ride klingt länger als die offene Hat");
        // Das Becken ist breiter als das Ride (mehr Rauschen, weniger Ton).
        assert!(band(becken, 8000.0, 24_000.0) > band(ride, 8000.0, 24_000.0));
    }
}

#[test]
fn rim_ist_kurz_und_mittig() {
    fuer_alle(Rolle::Rim, |k, w| {
        let s = schwerpunkt(k);
        assert!((500.0..=3000.0).contains(&s), "{w}: Schwerpunkt {s:.0} Hz");
        let aus = ausklang(k);
        assert!(aus < 0.1, "{w}: Ausklang {aus:.3} s");
        assert!(anstieg_s(&k.samples, k.abtastrate) < 0.006, "{w}: träger Anschlag");
        assert!(band(k, 0.0, 150.0) < 0.05, "{w}: Bass im Rim");
    });
}

#[test]
fn toms_liegen_zwischen_kick_und_snare() {
    for kit in kits() {
        let kick = grundton(kit.klang(Rolle::Kick));
        let tief = kit.klang(Rolle::TomTief);
        let hoch = kit.klang(Rolle::TomHoch);
        let (ft, fh) = (grundton(tief), grundton(hoch));
        assert!((75.0..=115.0).contains(&ft), "{}: {ft:.0} Hz", wo(&kit, tief));
        assert!((150.0..=220.0).contains(&fh), "{}: {fh:.0} Hz", wo(&kit, hoch));
        assert!(ft > kick * 1.4, "tiefes Tom über der Kick");
        assert!(fh > ft * 1.5, "hohes Tom deutlich über dem tiefen");
        for k in [tief, hoch] {
            let aus = ausklang(k);
            assert!((0.3..=1.1).contains(&aus), "{}: Ausklang {aus:.2} s", wo(&kit, k));
            assert!(schwerpunkt(k) < 400.0, "{}", wo(&kit, k));
        }
        assert!(ausklang(hoch) < ausklang(tief), "hohes Tom klingt kürzer");
    }
}

#[test]
fn shaker_ist_hell_und_setzt_weich_ein() {
    fuer_alle(Rolle::Shaker, |k, w| {
        let s = schwerpunkt(k);
        assert!(s > 7000.0, "{w}: Schwerpunkt {s:.0} Hz");
        let aus = ausklang(k);
        assert!(aus < 0.25, "{w}: Ausklang {aus:.2} s");
        // Weicher Einsatz: Der Höchstpegel kommt erst nach einigen Millisekunden,
        // und die erste halbe Millisekunde bleibt sehr leise.
        let an = anstieg_s(&k.samples, k.abtastrate);
        assert!((0.004..0.03).contains(&an), "{w}: Einsatz nach {:.1} ms", an * 1000.0);
        assert!(spitze(&k.samples[..24]) < 0.05 * spitze(&k.samples), "{w}: harter Einsatz");
    });
}

#[test]
fn perc_ist_ein_kurzer_ton_im_mittenband() {
    fuer_alle(Rolle::Perc, |k, w| {
        let s = schwerpunkt(k);
        assert!((250.0..=4000.0).contains(&s), "{w}: Schwerpunkt {s:.0} Hz");
        let aus = ausklang(k);
        assert!((0.15..=0.6).contains(&aus), "{w}: Ausklang {aus:.2} s");
        assert!(band(k, 200.0, 6000.0) > 0.9, "{w}: Energie außerhalb des Mittenbands");
    });
    // Rund hat die Kuhglocke: zwei Töne im Abstand einer Quinte (540 und 800 Hz).
    let glocke = klang::klang(KitArt::Rund, Rolle::Perc);
    let unten = grundton_hz(&glocke.samples, 48_000, 0.02, 0.3, 450.0, 650.0);
    let oben = grundton_hz(&glocke.samples, 48_000, 0.02, 0.3, 700.0, 900.0);
    assert!((unten - 540.0).abs() < 5.0, "Kuhglocke unten {unten:.0} Hz");
    assert!((oben - 800.0).abs() < 5.0, "Kuhglocke oben {oben:.0} Hz");
}

#[test]
fn rollen_ordnen_sich_im_spektrum() {
    // Von unten nach oben: Kick, Toms, Snare, Hats. (Kick und tiefes Tom trennt
    // der Grundton, siehe `toms_liegen_zwischen_kick_und_snare`: Eine verzerrte
    // Kick hat ihren Schwerpunkt nicht unter einem reinen Tom.)
    for kit in kits() {
        let s = |rolle| schwerpunkt(kit.klang(rolle));
        assert!(s(Rolle::Kick) < s(Rolle::TomHoch), "Kit {}", kit.art.name());
        assert!(s(Rolle::TomTief) < s(Rolle::TomHoch));
        assert!(s(Rolle::TomHoch) < s(Rolle::Snare));
        assert!(s(Rolle::Snare) < s(Rolle::HatZu));
        assert!(s(Rolle::Clap) < s(Rolle::HatZu));
        assert!(s(Rolle::Kick) * 20.0 < s(Rolle::HatZu));
    }
}
