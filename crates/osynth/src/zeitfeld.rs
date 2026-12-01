//! Tempo und Taktart an einer Stelle ändern (OSY-23): die Rechnung hinter den Feldern der
//! Kopfzeile, ohne Bild. Wie in Logic ändert das Feld den Wert, der an der Abspielposition
//! gilt: den letzten Tempopunkt bzw. Taktartwechsel davor, sonst den Wert am Songanfang.
use osynth_modell::{ClipInhalt, Projekt, Schleife, Taktart, Takte, Varispeed, VarispeedAnzeige, Zeitkarte};

/// Der Tempowert, den das Tempo-Feld an der Stelle `schlag` ändert: der des letzten Punkts bei
/// oder vor `schlag`, sonst das Tempo am Songanfang. (Mitten in einer Rampe zeigt die
/// Kopfzeile das laufende Tempo; geändert wird der Punkt, von dem die Rampe ausgeht.)
pub fn tempo_wert(p: &Projekt, schlag: f64) -> f64 {
    match tempo_punkt(p, schlag) {
        Some(i) => p.tempo_punkte[i].bpm,
        None => osynth_modell::tempo::tempo_gueltig(p.tempo),
    }
}

/// Index des letzten Tempopunkts bei oder vor `schlag`.
pub fn tempo_punkt(p: &Projekt, schlag: f64) -> Option<usize> {
    p.tempo_punkte
        .iter()
        .enumerate()
        .filter(|(_, x)| x.schlag.is_finite() && x.schlag > 0.0 && x.schlag <= schlag + 1e-9)
        .max_by(|a, b| a.1.schlag.total_cmp(&b.1.schlag).then(a.0.cmp(&b.0)))
        .map(|(i, _)| i)
}

/// Tempo setzen, das an der Stelle `schlag` gilt.
pub fn tempo_setzen(p: &mut Projekt, schlag: f64, bpm: f64) {
    match tempo_punkt(p, schlag) {
        Some(i) => p.tempo_punkte[i].bpm = bpm,
        None => p.tempo = bpm,
    }
}

/// Taktart setzen, die an der Stelle `schlag` gilt (der Wechsel davor oder der Songanfang).
pub fn taktart_setzen(p: &mut Projekt, schlag: f64, t: Taktart) {
    let zk = p.zeitkarte();
    let hier = zk.takt_bei(schlag.max(0.0));
    let takt = zk.taktarten().filter(|a| a.nummer <= hier.nummer).last().map(|a| a.nummer).unwrap_or(1);
    p.taktart_setzen(takt.max(1) as u32, t);
}

/// Logic: Ein Audioclip, der dem Tempo **nicht** folgt, behält bei einer Tempoänderung seine
/// Dauer in Sekunden. Sein Anfang bleibt am Takt, seine Länge in Takten ändert sich (er zeigt
/// weiter dasselbe Stück Audio). `false`: Die Länge in Takten bleibt, der Clip zeigt bei
/// langsamerem Tempo mehr vom Sample, bei schnellerem weniger.
/// Clips mit „folgt Tempo“, MIDI-Clips, Marker und der Cycle bleiben immer an ihren Takten.
pub const ECHTZEIT_CLIPS_BEHALTEN_DAUER: bool = true;

/// Nach einer Änderung an der Tempo-Karte aufrufen (`vorher` = Karte davor): führt die Clips
/// nach, die in Echtzeit laufen (siehe [`ECHTZEIT_CLIPS_BEHALTEN_DAUER`]). Länge, Blenden,
/// Überblendungen und Loop-Durchgang behalten ihre Dauer in Sekunden.
pub fn clips_nachfuehren(p: &mut Projekt, vorher: &Zeitkarte) {
    if !ECHTZEIT_CLIPS_BEHALTEN_DAUER {
        return;
    }
    let nachher = p.zeitkarte();
    if nachher.stuecke() == vorher.stuecke() {
        return;
    }
    // Schläge ab `von`, die jetzt so lange dauern wie vorher `laenge` Schläge ab `von`
    let vorwaerts = |von: f64, laenge: f64| nachher.schlaege_ab(von, vorher.dauer(von, von + laenge));
    for c in p.spuren.iter_mut().flat_map(|s| s.clips.iter_mut()) {
        let ClipInhalt::Audio(a) = &mut c.inhalt else { continue };
        if a.folgt().is_some() || !(c.laenge > 0.0) || !c.position.is_finite() {
            continue;
        }
        let (pos, alt_ende) = (c.position, c.position + c.laenge);
        let laenge = vorwaerts(pos, c.laenge).max(crate::bearbeiten::MIN_CLIP);
        let ende = pos + laenge;
        // Schläge vor dem neuen Ende, die so lange dauern wie vorher `l` Schläge vor dem alten
        let rueckwaerts = |l: f64| ende - nachher.schlag(nachher.sekunde(ende) - vorher.dauer(alt_ende - l, alt_ende));
        a.einblenden = vorwaerts(pos, a.einblenden.max(0.0));
        a.ausblenden = rueckwaerts(a.ausblenden.max(0.0));
        a.ueber_ende = vorwaerts(alt_ende, a.ueber_ende.max(0.0));
        a.ueber_anfang = pos - nachher.schlag(nachher.sekunde(pos) - vorher.dauer(pos - a.ueber_anfang.max(0.0), pos));
        if let Some(s) = c.loop_werte() {
            // Durchgang und Stelle im Durchgang behalten ihre Dauer
            let anker = pos - s.versatz;
            let versatz = pos - nachher.schlag(nachher.sekunde(pos) - vorher.dauer(anker, pos));
            let durchgang = vorwaerts(anker, s.laenge).max(osynth_modell::MIN_DURCHGANG);
            c.schleife = Some(Schleife { laenge: durchgang, versatz: versatz.clamp(0.0, durchgang) });
        }
        c.laenge = laenge;
    }
}

// ---------------------------------------------------------------------------------------
// Varispeed (OSY-22): das Feld der Kopfzeile
// ---------------------------------------------------------------------------------------

fn mit_vorzeichen(v: f64, stellen: usize) -> String {
    let s = crate::theme::zahl(v, stellen);
    if v > 0.0 && s.chars().any(|c| c.is_ascii_digit() && c != '0') { format!("+{s}") } else { s }
}

/// Wert des Varispeed-Felds in der gewählten Anzeige: „+6,00 %“, „127,20“ (resultierendes
/// Tempo bei `tempo` BPM an der Abspielposition) oder „+1,02 HT“.
pub fn varispeed_text(v: &Varispeed, tempo: f64) -> String {
    match v.anzeige {
        VarispeedAnzeige::Prozent => format!("{} %", mit_vorzeichen(v.faktor_eingestellt() * 100.0 - 100.0, 2)),
        VarispeedAnzeige::Tempo => crate::theme::zahl(tempo * v.faktor_eingestellt(), 2),
        VarispeedAnzeige::Verstimmung => format!("{} HT", mit_vorzeichen(v.halbtoene(), 2)),
    }
}

/// Varispeed-Wert für Hinweistexte, ohne überflüssige Nachkommastellen: „+6 %“, „−12,5 %“,
/// in der Anzeige „Verstimmung“ wie im Feld in Halbtönen („−1 HT“, „+1,01 HT“). Die Anzeige
/// „Resultierendes Tempo“ hängt an der Abspielposition, dort steht deshalb die Prozentangabe.
pub fn varispeed_kurz(v: &Varispeed) -> String {
    let (wert, einheit) = match v.anzeige {
        VarispeedAnzeige::Verstimmung => (v.halbtoene(), "HT"),
        VarispeedAnzeige::Prozent | VarispeedAnzeige::Tempo => (v.faktor_eingestellt() * 100.0 - 100.0, "%"),
    };
    let hundertstel = (wert * 100.0).round() as i64;
    let stellen = if hundertstel % 100 == 0 { 0 } else if hundertstel % 10 == 0 { 1 } else { 2 };
    format!("{} {einheit}", mit_vorzeichen(wert, stellen))
}

/// Eingabe ins Varispeed-Feld in der gewählten Anzeige lesen (Einheit darf dabeistehen).
pub fn varispeed_lesen(v: &mut Varispeed, text: &str, tempo: f64) -> bool {
    let zahl: String = text.trim().replace('−', "-").replace(',', ".").chars().filter(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+')).collect();
    let Ok(x) = zahl.trim_start_matches('+').parse::<f64>() else { return false };
    match v.anzeige {
        VarispeedAnzeige::Prozent => v.prozent = x,
        VarispeedAnzeige::Tempo if tempo > 0.0 => v.prozent = (x / tempo - 1.0) * 100.0,
        VarispeedAnzeige::Tempo => return false,
        VarispeedAnzeige::Verstimmung => v.halbtoene_setzen(x),
    }
    v.prozent = v.prozent.clamp(osynth_modell::varispeed::VARISPEED_MIN, osynth_modell::varispeed::VARISPEED_MAX);
    v.an = true;
    true
}

/// Ein Schritt beim Ziehen am Varispeed-Feld: 1 % (fein 0,1 %), in der Anzeige „Verstimmung“
/// ein Halbton (fein 10 Cent). Schaltet Varispeed ein.
pub fn varispeed_schritt(v: &mut Varispeed, schritt: i32, fein: bool) {
    use osynth_modell::varispeed::{VARISPEED_MAX, VARISPEED_MIN};
    match v.anzeige {
        VarispeedAnzeige::Verstimmung => {
            let d = if fein { 0.1 } else { 1.0 };
            let ht = ((v.halbtoene() / d).round() + schritt as f64) * d;
            v.halbtoene_setzen(ht);
        }
        _ => {
            let d = if fein { 0.1 } else { 1.0 };
            v.prozent = (((v.faktor_eingestellt() * 100.0 - 100.0) / d).round() + schritt as f64) * d;
        }
    }
    v.prozent = v.prozent.clamp(VARISPEED_MIN, VARISPEED_MAX);
    v.an = true;
}

/// Nenner, durch die das Taktart-Feld beim Ziehen läuft.
pub const NENNER: [u8; 5] = [2, 4, 8, 16, 32];

/// Ein Schritt am Taktart-Feld: Zähler ±1 (1 bis 32) oder der nächste Nenner.
pub fn taktart_schritt(t: Taktart, nenner: bool, schritt: i32) -> Taktart {
    if nenner {
        let i = NENNER.iter().position(|&n| n >= t.nenner).unwrap_or(NENNER.len() - 1) as i32;
        Taktart { zaehler: t.zaehler, nenner: NENNER[(i + schritt).clamp(0, NENNER.len() as i32 - 1) as usize] }
    } else {
        Taktart { zaehler: (t.zaehler as i32 + schritt).clamp(1, 32) as u8, nenner: t.nenner }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use osynth_modell::{Taktwechsel, TempoPunkt};

    #[test]
    fn tempo_an_der_stelle() {
        let mut p = Projekt::neu("T", 120.0);
        p.tempo_punkte = vec![TempoPunkt { schlag: 8.0, bpm: 90.0, rampe: false }, TempoPunkt { schlag: 16.0, bpm: 140.0, rampe: true }];
        assert_eq!(tempo_wert(&p, 4.0), 120.0);
        assert_eq!(tempo_wert(&p, 8.0), 90.0);
        assert_eq!(tempo_wert(&p, 12.0), 90.0, "in der Rampe: der Punkt, von dem sie ausgeht");
        tempo_setzen(&mut p, 12.0, 100.0);
        assert_eq!((p.tempo, p.tempo_punkte[0].bpm, p.tempo_punkte[1].bpm), (120.0, 100.0, 140.0));
        tempo_setzen(&mut p, 0.0, 111.0);
        assert_eq!(p.tempo, 111.0);
        tempo_setzen(&mut p, 99.0, 150.0);
        assert_eq!(p.tempo_punkte[1].bpm, 150.0);
    }

    #[test]
    fn taktart_an_der_stelle() {
        let mut p = Projekt::neu("T", 120.0);
        p.taktwechsel = vec![Taktwechsel { takt: 3, zaehler: 3, nenner: 4 }];
        // Schlag 9 liegt in Takt 3 (ab Schlag 8): der Wechsel dort wird geändert
        taktart_setzen(&mut p, 9.0, Taktart { zaehler: 7, nenner: 8 });
        assert_eq!(p.taktwechsel, vec![Taktwechsel { takt: 3, zaehler: 7, nenner: 8 }]);
        assert_eq!(p.taktart, Taktart::default());
        // davor: die Taktart am Songanfang
        taktart_setzen(&mut p, 2.0, Taktart { zaehler: 6, nenner: 8 });
        assert_eq!(p.taktart, Taktart { zaehler: 6, nenner: 8 });
        assert_eq!(p.taktwechsel.len(), 1);
    }

    /// Logic: Clips ohne „folgt Tempo“ behalten bei einer Tempoänderung ihre Dauer.
    #[test]
    fn echtzeit_clips_behalten_ihre_dauer() {
        use osynth_modell::{AudioClip, Inhalt, SampleVerweis, SpurArt};
        let sample = || SampleVerweis { datei: "x.wav".into(), inhalt: Inhalt::von_bytes(b"x"), bytes: 1 };
        let mut p = Projekt::neu("T", 120.0);
        let s = p.spur_hinzufuegen("A", SpurArt::Audio);
        // 1: läuft in Echtzeit, 8 Schläge = 4 s, mit Blenden
        let mut a = AudioClip::neu(sample());
        a.einblenden = 1.0;
        a.ausblenden = 2.0;
        s.clip_hinzufuegen("frei", 4.0, 8.0, ClipInhalt::Audio(a));
        // 2: folgt dem Tempo
        let mut b = AudioClip::neu(sample());
        b.quell_tempo = Some(120.0);
        s.clip_hinzufuegen("folgt", 16.0, 8.0, ClipInhalt::Audio(b));
        // 3: Echtzeit mit Loop (Durchgang 2 Schläge = 1 s)
        s.clip_hinzufuegen("loop", 32.0, 8.0, ClipInhalt::Audio(AudioClip::neu(sample()))).schleife = Some(Schleife { laenge: 2.0, versatz: 0.5 });
        let vorher = p.zeitkarte();
        tempo_setzen(&mut p, 0.0, 60.0);
        clips_nachfuehren(&mut p, &vorher);
        let c = &p.spuren[0].clips;
        assert_eq!((c[0].position, c[0].laenge), (4.0, 4.0), "4 s sind bei 60 BPM 4 Schläge");
        let ClipInhalt::Audio(a) = &c[0].inhalt else { unreachable!() };
        assert_eq!((a.einblenden, a.ausblenden), (0.5, 1.0));
        assert_eq!((c[1].position, c[1].laenge), (16.0, 8.0), "wer dem Tempo folgt, bleibt an seinen Takten");
        assert_eq!(c[2].laenge, 4.0);
        assert_eq!(c[2].schleife, Some(Schleife { laenge: 1.0, versatz: 0.25 }));
        // zurück auf 120: alles wie am Anfang
        let vorher = p.zeitkarte();
        tempo_setzen(&mut p, 0.0, 120.0);
        clips_nachfuehren(&mut p, &vorher);
        assert_eq!(p.spuren[0].clips[0].laenge, 8.0);
        assert_eq!(p.spuren[0].clips[2].schleife, Some(Schleife { laenge: 2.0, versatz: 0.5 }));
        // ein Tempopunkt mitten im Clip: die Dauer bleibt 4 s
        let vorher = p.zeitkarte();
        p.tempo_punkte.push(osynth_modell::TempoPunkt { schlag: 8.0, bpm: 240.0, rampe: false });
        clips_nachfuehren(&mut p, &vorher);
        let c = &p.spuren[0].clips[0];
        assert!((p.zeitkarte().dauer(c.position, c.position + c.laenge) - 4.0).abs() < 1e-9);
        assert_eq!(c.laenge, 4.0 + 8.0, "2 s bis Schlag 8, dann 2 s bei 240 BPM = 8 Schläge");
        // nur die Taktart ändern: nichts passiert
        let vorher = p.zeitkarte();
        p.taktart = Taktart { zaehler: 3, nenner: 4 };
        let davor = p.clone();
        clips_nachfuehren(&mut p, &vorher);
        assert_eq!(p, davor);
    }

    #[test]
    fn varispeed_feld() {
        use osynth_modell::VarispeedModus;
        let mut v = Varispeed { an: true, modus: VarispeedModus::Band, prozent: 6.0, anzeige: VarispeedAnzeige::Prozent };
        assert_eq!(varispeed_text(&v, 120.0), "+6,00 %");
        v.anzeige = VarispeedAnzeige::Tempo;
        assert_eq!(varispeed_text(&v, 120.0), "127,20");
        v.anzeige = VarispeedAnzeige::Verstimmung;
        assert_eq!(varispeed_text(&v, 120.0), "+1,01 HT");
        v.prozent = -50.0;
        assert_eq!(varispeed_text(&v, 120.0), "−12,00 HT");
        assert_eq!(varispeed_kurz(&v), "−12 HT");
        v.anzeige = VarispeedAnzeige::Prozent;
        assert_eq!(varispeed_text(&v, 120.0), "−50,00 %");
        assert_eq!(varispeed_kurz(&v), "−50 %");
        v.anzeige = VarispeedAnzeige::Tempo;
        assert_eq!(varispeed_kurz(&v), "−50 %");
        assert_eq!(varispeed_kurz(&Varispeed { prozent: 6.25, ..v }), "+6,25 %");
        assert_eq!(varispeed_kurz(&Varispeed { prozent: 0.5, ..v }), "+0,5 %");
        v.anzeige = VarispeedAnzeige::Prozent;
        v.prozent = 0.0;
        assert_eq!(varispeed_text(&v, 120.0), "0,00 %");
        // Eingaben in der jeweiligen Anzeige
        assert!(varispeed_lesen(&mut v, "+12,5 %", 120.0));
        assert_eq!(v.prozent, 12.5);
        assert!(varispeed_lesen(&mut v, "−6", 120.0));
        assert_eq!(v.prozent, -6.0);
        v.anzeige = VarispeedAnzeige::Tempo;
        assert!(varispeed_lesen(&mut v, "150", 120.0));
        assert_eq!(v.prozent, 25.0);
        v.anzeige = VarispeedAnzeige::Verstimmung;
        assert!(varispeed_lesen(&mut v, "−12 HT", 120.0));
        assert!((v.prozent + 50.0).abs() < 1e-9);
        assert!(!varispeed_lesen(&mut v, "abc", 120.0));
        // Ziehen: 1 %, fein 0,1 %, schaltet ein; Grenzen −50 % und +100 %
        let mut v = Varispeed::default();
        varispeed_schritt(&mut v, 3, false);
        assert_eq!((v.an, v.prozent), (true, 3.0));
        varispeed_schritt(&mut v, -1, true);
        assert!((v.prozent - 2.9).abs() < 1e-9);
        varispeed_schritt(&mut v, 500, false);
        assert_eq!(v.prozent, 100.0);
        varispeed_schritt(&mut v, -500, false);
        assert_eq!(v.prozent, -50.0);
        v.anzeige = VarispeedAnzeige::Verstimmung;
        varispeed_schritt(&mut v, 2, false);
        assert!((v.halbtoene() + 10.0).abs() < 1e-9, "ganze Halbtöne: {}", v.halbtoene());
    }

    /// Der gemeldete Fehler: Am Taktart-Feld ließ sich nur der Zähler ändern.
    #[test]
    fn zaehler_und_nenner() {
        let t = Taktart { zaehler: 4, nenner: 4 };
        assert_eq!(taktart_schritt(t, false, 1), Taktart { zaehler: 5, nenner: 4 });
        assert_eq!(taktart_schritt(t, true, 1), Taktart { zaehler: 4, nenner: 8 });
        assert_eq!(taktart_schritt(t, true, -1), Taktart { zaehler: 4, nenner: 2 });
        assert_eq!(taktart_schritt(Taktart { zaehler: 4, nenner: 32 }, true, 1).nenner, 32);
        assert_eq!(taktart_schritt(Taktart { zaehler: 4, nenner: 2 }, true, -1).nenner, 2);
        assert_eq!(taktart_schritt(Taktart { zaehler: 32, nenner: 4 }, false, 1).zaehler, 32);
        assert_eq!(taktart_schritt(Taktart { zaehler: 1, nenner: 4 }, false, -1).zaehler, 1);
    }
}
