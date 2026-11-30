//! Festwerte: Dieselben Einstellungen müssen auch nach einer Änderung am Code
//! dasselbe Muster ergeben. Projekte speichern die Einstellungen des Drummers; ein
//! Muster, das sich beim nächsten Öffnen anders würfelt, wäre ein Fehler.
//!
//! Schlägt dieser Test an, hat sich der Erzeuger oder ein Stil geändert. Ist das
//! gewollt, die neuen Werte aus der Fehlermeldung übernehmen und im Bericht
//! nennen: Bestehende Drummer-Clips klingen danach anders.

use osynth_drummer::{DrumMuster, DrummerEinstellungen, Stil, Taktart, erzeuge};

/// Prüfsumme über das ganze Muster (FNV-1a, 64 Bit): Raster, Zeilen, Steps, Anschlag.
fn pruefsumme(m: &DrumMuster) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut nimm = |byte: u8| {
        h ^= u64::from(byte);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    };
    for b in (m.takte as u64).to_le_bytes() {
        nimm(b);
    }
    for b in (m.steps_je_takt as u64).to_le_bytes() {
        nimm(b);
    }
    for b in m.swing.to_bits().to_le_bytes() {
        nimm(b);
    }
    for z in &m.zeilen {
        nimm(0xFF);
        nimm(z.rolle as u8);
        for s in &z.steps {
            nimm(u8::from(s.an));
            nimm(s.anschlag);
        }
    }
    h
}

fn mitte(stil: Stil) -> DrummerEinstellungen {
    DrummerEinstellungen::fuer_stil(stil)
}

fn voll(stil: Stil) -> DrummerEinstellungen {
    let mut e = DrummerEinstellungen::fuer_stil(stil);
    e.laut = 0.8;
    e.komplex = 0.7;
    e.saat = 99;
    e.ghosts = 0.6;
    e.fills.haeufigkeit = 1.0;
    e.fills.groesse = 0.7;
    e.percussion.menge = 0.8;
    e
}

const FESTWERTE: [(Stil, u64, u64); 8] = [
    (Stil::House, 0xbe45816d614a562a, 0xca108863492b322a),
    (Stil::TechHouse, 0x6c81764da3a8beb9, 0xcb340e825e5d3e55),
    (Stil::Techno, 0xcb4ebd0e8c88936d, 0xc4aabd612e833148),
    (Stil::Trap, 0x5e2b2992d9fc0dca, 0xd42c68aef20cf4e9),
    (Stil::DrumAndBass, 0x98bbcf5b72409c54, 0x702d421d9c68333d),
    (Stil::UkGarage, 0x5cd348408b8149fc, 0x0fb77ed73fcc343d),
    (Stil::HipHop, 0x29292bc455d14442, 0xc1b701e96c8ab661),
    (Stil::Electro, 0x3f11f22f05cf44ce, 0x4447c1de72b2a35c),
];

#[test]
fn muster_bleiben_ueber_versionen_gleich() {
    let mut ist = Vec::new();
    for (stil, _, _) in FESTWERTE {
        let a = pruefsumme(&erzeuge(&mitte(stil), 4, Taktart::VIER_VIERTEL).unwrap());
        let b = pruefsumme(&erzeuge(&voll(stil), 8, Taktart::VIER_VIERTEL).unwrap());
        ist.push((stil, a, b));
    }
    let tabelle: String = ist
        .iter()
        .map(|(stil, a, b)| format!("    (Stil::{stil:?}, {a:#018x}, {b:#018x}),\n"))
        .collect();
    assert!(
        ist == FESTWERTE,
        "Die Muster haben sich geändert. Neue Festwerte:\n{tabelle}"
    );
}

#[test]
fn pruefsumme_merkt_kleine_unterschiede() {
    let e = mitte(Stil::House);
    let m = erzeuge(&e, 4, Taktart::VIER_VIERTEL).unwrap();
    let mut anders = m.clone();
    anders.zeilen[0].steps[0].anschlag -= 1;
    assert_ne!(pruefsumme(&m), pruefsumme(&anders));
    let mut e2 = e.clone();
    e2.saat += 1;
    assert_ne!(pruefsumme(&m), pruefsumme(&erzeuge(&e2, 4, Taktart::VIER_VIERTEL).unwrap()));
}
