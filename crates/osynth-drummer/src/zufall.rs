//! Kleine deterministische Zufallsquelle.
//!
//! Der Erzeuger zieht keine Zahlenfolge, sondern fragt für jede Stelle („Saat,
//! Zweck, Takt, Step“) einen festen Wert ab. Dadurch hängt der Wert einer Stelle
//! nicht davon ab, was vorher gewürfelt wurde: Ein Regler ändert nur, was er
//! ändern soll, und das Muster bleibt bei kleinen Änderungen stetig.
//!
//! Nur Ganzzahl-Rechnung, also auf jedem Rechner dasselbe Ergebnis.

/// Mischfunktion von SplitMix64.
fn misch(z: u64) -> u64 {
    let mut z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Fester Wert für eine Stelle, beschrieben durch Saat und beliebig viele Teile.
pub(crate) fn stelle(saat: u64, teile: &[u64]) -> u64 {
    let mut h = misch(saat ^ 0x0D2A_66E5_5C4F_1B37);
    for &t in teile {
        h = misch(h ^ t.wrapping_mul(0x2545_F491_4F6C_DD1D));
    }
    h
}

/// Wert einer Stelle als Zahl in [0, 1).
pub(crate) fn einheit(saat: u64, teile: &[u64]) -> f32 {
    (stelle(saat, teile) >> 40) as f32 / (1u64 << 24) as f32
}

/// Wert einer Stelle als Index in 0..anzahl.
pub(crate) fn wahl(saat: u64, teile: &[u64], anzahl: usize) -> usize {
    if anzahl == 0 {
        return 0;
    }
    (stelle(saat, teile) % anzahl as u64) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gleiche_stelle_gleicher_wert() {
        assert_eq!(stelle(7, &[1, 2, 3]), stelle(7, &[1, 2, 3]));
        assert_ne!(stelle(7, &[1, 2, 3]), stelle(8, &[1, 2, 3]));
        assert_ne!(stelle(7, &[1, 2, 3]), stelle(7, &[1, 3, 2]));
    }

    #[test]
    fn einheit_ist_gleichmaessig_verteilt() {
        let n = 20_000;
        let mut summe = 0.0f64;
        let mut faecher = [0u32; 10];
        for i in 0..n {
            let u = einheit(42, &[i]);
            assert!((0.0..1.0).contains(&u));
            summe += f64::from(u);
            faecher[(u * 10.0) as usize] += 1;
        }
        let mittel = summe / n as f64;
        assert!((mittel - 0.5).abs() < 0.01, "Mittel {mittel}");
        for f in faecher {
            assert!((1800..2200).contains(&f), "Fach mit {f} Treffern");
        }
    }
}
