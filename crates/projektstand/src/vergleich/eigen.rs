//! Klartext für Änderungen an eigenen Geräten (OSY-29 Kanal-EQ, OSY-58 Kompressor).
//!
//! Die Einstellungen eigener Geräte sind lesbare Daten mit Parametertabelle
//! (`osynth_modell::geraete`), also nennt der Vergleich jeden geänderten Wert beim Namen:
//! „Kanal-EQ auf ‚Bass‘: Band 2 Frequenz 200 Hz → 250 Hz“.
use osynth_modell::{EigenGeraet, EqBand, eq_param, param_bereich, param_name};

/// Was sich zwischen zwei Ständen desselben Geräts geändert hat: (neu, geändert, gelöscht),
/// jeweils ohne Vorspann („Band 3 (Glocke, 1,00 kHz) hinzugefügt“).
#[derive(Default, Debug, PartialEq)]
pub(super) struct Texte {
    pub neu: Vec<String>,
    pub geaendert: Vec<String>,
    pub geloescht: Vec<String>,
}

fn band_text(b: &EqBand) -> String {
    let wert = |k: u32, w: f64| param_bereich(osynth_modell::EigenArt::KanalEq, eq_param::band(b.platz, k)).map(|p| p.text(w)).unwrap_or_default();
    let mut t = format!("Band {} ({}, {}", b.platz + 1, b.typ.name(), wert(eq_param::FREQUENZ, b.frequenz));
    if b.typ.hat_gain() {
        t.push_str(&format!(", {}", wert(eq_param::GAIN, b.gain_db)));
    }
    t.push(')');
    t
}

pub(super) fn vergleiche(alt: &EigenGeraet, neu: &EigenGeraet) -> Texte {
    let mut t = Texte::default();
    if let (EigenGeraet::Unbekannt(a), EigenGeraet::Unbekannt(n)) = (alt, neu) {
        if a.art != n.art {
            t.geaendert.push(format!("durch ein anderes Gerät ersetzt („{}“ → „{}“)", a.art, n.art));
        } else if a != n {
            t.geaendert.push(format!("unbekanntes Gerät „{}“ geändert", n.art));
        }
        return t;
    }
    if alt.art() != neu.art() {
        t.geaendert.push("durch ein anderes Gerät ersetzt".into());
        return t;
    }
    let Some(art) = neu.art() else {
        return t;
    };
    // angelegte und gelöschte Bänder des EQ als Ganzes nennen, nicht Wert für Wert
    let mut uebersprungen: Vec<u8> = Vec::new();
    if let (EigenGeraet::KanalEq(a), EigenGeraet::KanalEq(n)) = (alt, neu) {
        for b in &n.baender {
            if a.band(b.platz).is_none() {
                t.neu.push(format!("{} hinzugefügt", band_text(b)));
                uebersprungen.push(b.platz);
            }
        }
        for b in &a.baender {
            if n.band(b.platz).is_none() {
                t.geloescht.push(format!("{} gelöscht", band_text(b)));
                uebersprungen.push(b.platz);
            }
        }
    }
    if let (EigenGeraet::Sampler(a), EigenGeraet::Sampler(n)) = (alt, neu) {
        if a.sample != n.sample {
            match (&a.sample, &n.sample) {
                (None, Some(s)) => t.neu.push(format!("Sample „{}“ geladen", s.datei)),
                (Some(s), None) => t.geloescht.push(format!("Sample „{}“ entfernt", s.datei)),
                (Some(sa), Some(sn)) => t.geaendert.push(format!("Sample „{}“ → „{}“", sa.datei, sn.datei)),
                (None, None) => {}
            }
        }
    }
    if let (EigenGeraet::LfoTool(a), EigenGeraet::LfoTool(n)) = (alt, neu) {
        if a.punkte != n.punkte {
            t.geaendert.push(format!("Kurve geändert ({} → {} Punkte)", a.punkte.len(), n.punkte.len()));
        }
    }
    if let (EigenGeraet::Modular(a), EigenGeraet::Modular(n)) = (alt, neu) {
        if a.module != n.module || a.kabel != n.kabel {
            t.geaendert.push(format!(
                "Patch geändert ({} Module / {} Kabel → {} Module / {} Kabel)",
                a.module.len(),
                a.kabel.len(),
                n.module.len(),
                n.kabel.len()
            ));
        }
    }
    for id in 0..art.param_anzahl() {
        if matches!(neu, EigenGeraet::KanalEq(_)) {
            // beide Parameterblöcke eines Bands (ab ID 16 und ab `EXT_BASIS`)
            if let Some((platz, _)) = eq_param::zerlegen(id).or_else(|| eq_param::zerlegen_ext(id))
                && uebersprungen.contains(&platz)
            {
                continue;
            }
            // „Form“ (alle elf Arten) nennt die Änderung; „Art“ (die acht alten Stufen, für alte
            // Automation) wäre dieselbe Änderung ein zweites Mal
            if let Some((platz, eq_param::TYP)) = eq_param::zerlegen(id) {
                let form_id = eq_param::band_ext(platz, eq_param::FORM);
                if alt.wert(form_id) != neu.wert(form_id) {
                    continue;
                }
            }
        }
        // Limiter: Die alten Parameter (Stufenzahl und Bereich von vor OSY-60, für alte
        // Automation) schreiben dasselbe Feld wie ihre Nachfolger; die Nachfolger nennen die
        // Änderung, sonst stünde sie zweimal da
        if matches!(neu, EigenGeraet::Limiter(_)) && osynth_modell::limiter_param::NACHFOLGER.iter().any(|(alt_id, _)| *alt_id == id) {
            continue;
        }
        let (Some(a), Some(n), Some(b), Some(name)) = (alt.wert(id), neu.wert(id), param_bereich(art, id), param_name(art, id)) else { continue };
        if a != n {
            t.geaendert.push(format!("{name} {} → {}", b.text(a), b.text(n)));
        }
    }
    // was keine Parameter-ID hat (Ansicht: Analyzer, Anzeigebereich, Zeiger/Kurve)
    if alt != neu && t == Texte::default() {
        t.geaendert.push("Ansicht geändert".into());
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    use osynth_modell::{EigenArt, komp_param};

    #[test]
    fn eq_baender_und_werte() {
        let mut alt = EigenArt::KanalEq.standard();
        alt.setzen(eq_param::band(0, eq_param::FREQUENZ), 200.0);
        alt.setzen(eq_param::band(1, eq_param::FREQUENZ), 3000.0);
        let mut neu = alt.clone();
        neu.setzen(eq_param::band(0, eq_param::FREQUENZ), 250.0);
        neu.setzen(eq_param::band(0, eq_param::GAIN), -3.5);
        neu.setzen(eq_param::band(1, eq_param::BENUTZT), 0.0);
        neu.setzen(eq_param::band(2, eq_param::FREQUENZ), 8000.0);
        neu.setzen(eq_param::band(2, eq_param::TYP), 2.0);
        let t = vergleiche(&alt, &neu);
        assert_eq!(t.geaendert, vec!["Band 1 Frequenz 200 Hz → 250 Hz", "Band 1 Gain 0,0 dB → −3,5 dB"]);
        assert_eq!(t.neu, vec!["Band 3 (Höhen-Shelf, 8,00 kHz, 0,0 dB) hinzugefügt"]);
        assert_eq!(t.geloescht, vec!["Band 2 (Glocke, 3,00 kHz, 0,0 dB) gelöscht"]);
        assert_eq!(vergleiche(&alt, &alt), Texte::default());
    }

    /// Der zweite Parameterblock eines Bands (Form, Steilwand; OSY-59) zählt wie der erste:
    /// Ein neues Band wird als Ganzes genannt, eine neue Form genau einmal.
    #[test]
    fn eq_zweiter_block() {
        let mut alt = EigenArt::KanalEq.standard();
        alt.setzen(eq_param::band(0, eq_param::FREQUENZ), 200.0);
        // alte Art: eine Zeile, nicht „Art“ und „Form“
        let mut neu = alt.clone();
        neu.setzen(eq_param::band(0, eq_param::TYP), 2.0);
        assert_eq!(vergleiche(&alt, &neu).geaendert.len(), 1, "{:?}", vergleiche(&alt, &neu).geaendert);
        // neue Form (Allpass): steht im Text
        let mut neu = alt.clone();
        neu.setzen(eq_param::band_ext(0, eq_param::FORM), 10.0);
        let t = vergleiche(&alt, &neu);
        assert!(!t.geaendert.is_empty() && t.geaendert.iter().any(|z| z.contains("Allpass")), "{:?}", t.geaendert);
        // neues Band mit neuer Form: nur „hinzugefügt“
        let mut neu = alt.clone();
        neu.setzen(eq_param::band_ext(3, eq_param::FORM), 10.0);
        let t = vergleiche(&alt, &neu);
        assert_eq!((t.neu.len(), t.geaendert.len()), (1, 0), "{t:?}");
    }

    #[test]
    fn kompressor_und_ansicht() {
        let alt = EigenArt::Kompressor.standard();
        let mut neu = alt.clone();
        neu.setzen(komp_param::RATIO, 4.0);
        neu.setzen(komp_param::TYP, osynth_modell::KompTyp::Opto as u8 as f64);
        let t = vergleiche(&alt, &neu);
        assert_eq!(t.geaendert, vec!["Stil Klar → Opto", "Ratio 2,0:1 → 4,0:1"]);
        let mut ansicht = alt.clone();
        if let EigenGeraet::Kompressor(k) = &mut ansicht {
            k.anzeige = osynth_modell::KompAnzeige::Kurve;
        }
        assert_eq!(vergleiche(&alt, &ansicht).geaendert, vec!["Ansicht geändert"]);
    }

    /// Limiter (OSY-60): Jede Änderung steht einmal da (nicht beim alten und beim neuen
    /// Parameter), auch Werte außerhalb des alten Bereichs; die Ansicht des Fensters und die
    /// Einstellungen der Lautheitsanzeige als „Ansicht geändert“.
    #[test]
    fn limiter_werte_und_ansicht() {
        use osynth_modell::limiter_param as lp;
        let alt = EigenArt::Limiter.standard();
        let mut neu = alt.clone();
        neu.setzen(lp::STIL_VOLL, osynth_modell::LimiterStil::Gruppe as u8 as f64);
        neu.setzen(lp::DECKEL_VOLL, -20.0);
        neu.setzen(lp::ATTACK_VOLL, 2.0);
        neu.setzen(lp::UEBERABTASTUNG_VOLL, 5.0);
        assert_eq!(vergleiche(&alt, &neu).geaendert, vec!["Stil Klar → Gruppe", "Überabtastung Aus → 32×", "Deckel −1,0 dB → −20,0 dB", "Attack 250 ms → 2,0 ms"]);
        // auch über den alten Parameter gesetzt (Automation aus einem alten Projekt): eine Zeile
        let mut ueber_alt = alt.clone();
        ueber_alt.setzen(lp::STIL, 3.0);
        assert_eq!(vergleiche(&alt, &ueber_alt).geaendert, vec!["Stil Klar → Laut"]);
        let mut ansicht = alt.clone();
        if let EigenGeraet::Limiter(l) = &mut ansicht {
            l.ansicht.massstab = osynth_modell::LimiterMassstab::Db32;
            l.ansicht.tp_messen = false;
            l.lautheit.auto_reset = false;
        }
        assert_eq!(vergleiche(&alt, &ansicht).geaendert, vec!["Ansicht geändert"]);
    }

    /// Multiband-Dynamik (OSY-61): Werte beim Namen, stufenlose Flanken mit Nachkommastelle,
    /// die Ansicht des Fensters (Anzeigebereich, Expertenteil, Zoom) als „Ansicht geändert“.
    #[test]
    fn multiband_werte_und_ansicht() {
        use osynth_modell::multiband_param as mp;
        let mut alt = EigenArt::Multiband.standard();
        alt.setzen(mp::band(0, mp::BENUTZT), 1.0);
        let mut neu = alt.clone();
        neu.setzen(mp::band(0, mp::FLANKE_UNTEN), 19.5);
        assert_eq!(vergleiche(&alt, &neu).geaendert, vec!["Band 1 Flanke unten 24 dB/Okt → 19,5 dB/Okt"]);
        let mut ansicht = alt.clone();
        if let EigenGeraet::Multiband(m) = &mut ansicht {
            m.ansicht.bereich_db = 30.0;
            m.ansicht.experte = true;
            m.ansicht.zoom = Some((200.0, 2000.0));
        }
        assert_eq!(vergleiche(&alt, &ansicht).geaendert, vec!["Ansicht geändert"]);
    }
    /// Clipper, Transient-Shaper und Dreiband-Kompressor (OSY-108 bis OSY-110): jeder geänderte
    /// Wert beim Namen, mit Einheit.
    #[test]
    fn kleine_geraete_werte() {
        use osynth_modell::{aufab_param as ap, clip_param as cp, transient_param as tp};
        let alt = EigenArt::Clipper.standard();
        let mut neu = alt.clone();
        neu.setzen(cp::EINGANG, 6.0);
        neu.setzen(cp::DECKE, -1.0);
        neu.setzen(cp::WEICHHEIT, 0.4);
        neu.setzen(cp::UEBERABTASTUNG, 0.0);
        neu.setzen(cp::ANGLEICHEN, 1.0);
        assert_eq!(vergleiche(&alt, &neu).geaendert, vec!["Eingang 0,0 dB → 6,0 dB", "Decke 0,0 dB → −1,0 dB", "Weichheit 0 % → 40 %", "Überabtastung 4× → Aus", "Pegel angleichen Aus → An"]);
        let alt = EigenArt::Transient.standard();
        let mut neu = alt.clone();
        neu.setzen(tp::ATTACK, 0.5);
        neu.setzen(tp::SUSTAIN, -0.25);
        assert_eq!(vergleiche(&alt, &neu).geaendert, vec!["Anschlag 0 % → 50 %", "Ausklang 0 % → −25 %"]);
        let alt = EigenArt::AufAb.standard();
        let mut neu = alt.clone();
        neu.setzen(ap::TIEFE, 1.0);
        neu.setzen(ap::ZEIT, 2.0);
        neu.setzen(ap::band(2, ap::PEGEL), -3.0);
        neu.setzen(ap::band(0, ap::AUF), 0.5);
        assert_eq!(vergleiche(&alt, &neu).geaendert, vec!["Tiefe 50 % → 100 %", "Zeit 100 % → 200 %", "Tiefen Aufwärts 100 % → 50 %", "Höhen Pegel 0,0 dB → −3,0 dB"]);
        assert_eq!(vergleiche(&alt, &alt), Texte::default());
    }

    /// OSY-124 Raumhall und OSY-125 Echo: Änderungen erscheinen lesbar beim Namen.
    #[test]
    fn reverb_und_delay_klartext_vergleich() {
        use osynth_modell::{DelayCharakter, DelayStereoModus, ReverbAera, ReverbModus, delay_param as dp, reverb_param as rp};
        let alt_r = EigenArt::Reverb.standard();
        let mut neu_r = alt_r.clone();
        neu_r.setzen(rp::MODUS, ReverbModus::Plattenhall as u8 as f64);
        neu_r.setzen(rp::AERA, ReverbAera::Era1970s as u8 as f64);
        neu_r.setzen(rp::DECAY, 4500.0);
        neu_r.setzen(rp::NUR_WET, 1.0);
        neu_r.setzen(rp::FRUEH_PEGEL, 0.85);
        neu_r.setzen(rp::FRUEH_SEND, 0.60);
        neu_r.setzen(rp::SPAET_PEGEL, 0.0);
        let tr = vergleiche(&alt_r, &neu_r);
        assert!(tr.geaendert.iter().any(|z| z.contains("Plattenhall")), "{:?}", tr.geaendert);
        assert!(tr.geaendert.iter().any(|z| z.contains("1970s")), "{:?}", tr.geaendert);
        assert!(tr.geaendert.iter().any(|z| z.contains("Nur Wet")), "{:?}", tr.geaendert);
        assert!(tr.geaendert.iter().any(|z| z.contains("Early Level") && z.contains("85")), "{:?}", tr.geaendert);
        assert!(tr.geaendert.iter().any(|z| z.contains("Early Send") && z.contains("60")), "{:?}", tr.geaendert);
        assert!(tr.geaendert.iter().any(|z| z.contains("Late Level") && z.contains("0 %")), "{:?}", tr.geaendert);
        assert_eq!(vergleiche(&alt_r, &alt_r), Texte::default());

        let alt_d = EigenArt::Delay.standard();
        let mut neu_d = alt_d.clone();
        neu_d.setzen(dp::CHARAKTER, DelayCharakter::FreqShift as u8 as f64);
        neu_d.setzen(dp::STEREO_MODUS, DelayStereoModus::PingPong as u8 as f64);
        neu_d.setzen(dp::FEEDBACK, 0.95);
        neu_d.setzen(dp::FREQ_SHIFT_HZ, 50.0);
        let td = vergleiche(&alt_d, &neu_d);
        assert!(td.geaendert.iter().any(|z| z.contains("Freq-Shift")), "{:?}", td.geaendert);
        assert!(td.geaendert.iter().any(|z| z.contains("Ping-Pong")), "{:?}", td.geaendert);
        assert!(td.geaendert.iter().any(|z| z.contains("Frequenz-Shift") && z.contains("50")), "{:?}", td.geaendert);
        assert_eq!(vergleiche(&alt_d, &alt_d), Texte::default());
    }

    /// OSY-139 Chorus, Flanger & Phaser: Klartext-Vergleich inkl. Grad-Anzeige und Rückwärtskompatibilität.
    #[test]
    fn modulation_fx_klartext_vergleich() {
        use osynth_modell::{
            ChorusCharakter, ChorusModus, FlangerModus, PhaserCharakter, PhaserModus,
            chorus_param as cp, flanger_param as fp, phaser_param as pp,
        };
        let alt_c = EigenArt::Chorus.standard();
        let mut neu_c = alt_c.clone();
        neu_c.setzen(cp::MODUS, ChorusModus::Ensemble as u8 as f64);
        neu_c.setzen(cp::CHARAKTER, ChorusCharakter::AnalogBbd as u8 as f64);
        neu_c.setzen(cp::STEREO_PHASE, 180.0);
        let tc = vergleiche(&alt_c, &neu_c);
        assert!(tc.geaendert.iter().any(|z| z.contains("Ensemble")), "{:?}", tc.geaendert);
        assert!(tc.geaendert.iter().any(|z| z.contains("Analog-BBD")), "{:?}", tc.geaendert);
        assert!(tc.geaendert.iter().any(|z| z.contains("90° → 180°")), "{:?}", tc.geaendert);

        let alt_f = EigenArt::Flanger.standard();
        let mut neu_f = alt_f.clone();
        neu_f.setzen(fp::MODUS, FlangerModus::ThroughZero as u8 as f64);
        neu_f.setzen(fp::FEEDBACK, -0.75);
        let tf = vergleiche(&alt_f, &neu_f);
        assert!(tf.geaendert.iter().any(|z| z.contains("Through-Zero")), "{:?}", tf.geaendert);
        assert!(tf.geaendert.iter().any(|z| z.contains("−75 %")), "{:?}", tf.geaendert);

        let alt_p = EigenArt::Phaser.standard();
        let mut neu_p = alt_p.clone();
        neu_p.setzen(pp::MODUS, PhaserModus::BarberpoleAuf as u8 as f64);
        neu_p.setzen(pp::CHARAKTER, PhaserCharakter::OptoWarm as u8 as f64);
        let tp = vergleiche(&alt_p, &neu_p);
        assert!(tp.geaendert.iter().any(|z| z.contains("Barberpole ↑")), "{:?}", tp.geaendert);
        assert!(tp.geaendert.iter().any(|z| z.contains("Opto-Warm")), "{:?}", tp.geaendert);
    }

    /// OSY-111 OSYNTH Analyse: Änderungen erscheinen lesbar beim Namen (Abhören, Layout, Neigung, Ziel).
    #[test]
    fn analyse_klartext_vergleich() {
        use osynth_modell::{
            AnalyseAbhoeren, AnalyseLayout, LautheitZiel, SpektrumNeigung, analyse_param as ap,
        };
        let alt = EigenArt::Analyse.standard();
        let mut neu = alt.clone();
        neu.setzen(ap::ABHOEREN, AnalyseAbhoeren::Side as u8 as f64);
        neu.setzen(ap::LAYOUT, AnalyseLayout::Vierer as u8 as f64);
        neu.setzen(ap::SPEKTRUM_NEIGUNG, SpektrumNeigung::Db3 as u8 as f64);
        neu.setzen(ap::LAUTHEIT_ZIEL, LautheitZiel::Edm6 as u8 as f64);
        let t = vergleiche(&alt, &neu);
        assert!(t.geaendert.iter().any(|z| z.contains("Abhören Stereo → Side")), "{:?}", t.geaendert);
        assert!(t.geaendert.iter().any(|z| z.contains("Layout 1+2 → 2×2")), "{:?}", t.geaendert);
        assert!(t.geaendert.iter().any(|z| z.contains("3 dB/Okt")), "{:?}", t.geaendert);
        assert!(t.geaendert.iter().any(|z| z.contains("−6 LUFS")), "{:?}", t.geaendert);
        assert_eq!(vergleiche(&alt, &alt), Texte::default());
    }

    /// OSY-231 Opto-2A und OSY-232 Passiv-EQ 1A: Änderungen erscheinen lesbar beim Namen.
    #[test]
    fn opto2a_und_passiv_eq1a_klartext_vergleich() {
        use osynth_modell::{
            Opto2aModus, Opto2aStereoModus, PassivHighFreq, PassivKanalModus, PassivLowFreq,
            PassivRoehreModus, opto2a_param as op, passiv_eq1a_param as pp,
        };
        let alt_o = EigenArt::Opto2a.standard();
        let mut neu_o = alt_o.clone();
        neu_o.setzen(op::PEAK_REDUCTION, 62.0);
        neu_o.setzen(op::MODUS, Opto2aModus::Limit as u8 as f64);
        neu_o.setzen(op::STEREO_MODUS, Opto2aStereoModus::DualMono as u8 as f64);
        let to = vergleiche(&alt_o, &neu_o);
        assert!(to.geaendert.iter().any(|z| z.contains("Peak Reduction") && z.contains("62,00")), "{:?}", to.geaendert);
        assert!(to.geaendert.iter().any(|z| z.contains("Komp → Limit")), "{:?}", to.geaendert);
        assert!(to.geaendert.iter().any(|z| z.contains("Stereo-Link → Dual-Mono")), "{:?}", to.geaendert);
        assert_eq!(vergleiche(&alt_o, &alt_o), Texte::default());

        let alt_p = EigenArt::PassivEq1a.standard();
        let mut neu_p = alt_p.clone();
        neu_p.setzen(pp::LOW_FREQ, PassivLowFreq::Hz30 as u8 as f64);
        neu_p.setzen(pp::LOW_BOOST, 6.0);
        neu_p.setzen(pp::LOW_ATTEN, 5.0);
        neu_p.setzen(pp::HIGH_FREQ, PassivHighFreq::Khz16 as u8 as f64);
        neu_p.setzen(pp::ROEHRE, PassivRoehreModus::Heiss as u8 as f64);
        neu_p.setzen(pp::KANAL, PassivKanalModus::Seite as u8 as f64);
        let tp = vergleiche(&alt_p, &neu_p);
        assert!(tp.geaendert.iter().any(|z| z.contains("60 Hz → 30 Hz")), "{:?}", tp.geaendert);
        assert!(tp.geaendert.iter().any(|z| z.contains("16 kHz")), "{:?}", tp.geaendert);
        assert!(tp.geaendert.iter().any(|z| z.contains("Warm → Heiß")), "{:?}", tp.geaendert);
        assert!(tp.geaendert.iter().any(|z| z.contains("Stereo → Seite (S)")), "{:?}", tp.geaendert);
        assert_eq!(vergleiche(&alt_p, &alt_p), Texte::default());
    }
}
