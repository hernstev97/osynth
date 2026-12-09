//! Prüfdurchgang 1.12.2026 (Auftrag 0280): alle neuen Funktionen zugleich im Audio-Kern,
//! mit zufälligen Bedienschritten bei laufendem Ton.
//!
//! Jedes Paket hat seine eigenen Tests; hier laufen Automation, Tempo-Spur, Taktartwechsel,
//! Varispeed, Muster-Clips mit Drum-Kit, CC und Pitchbend, Kanal-EQ und Kompressor mit Sidechain
//! in einem Projekt, und ein Zufallsgenerator mit festem Startwert bedient daran herum: Regler
//! der Geräte, Geräte umgehen, entfernen und wieder einfügen, die Spur löschen, die
//! Sidechain-Quelle ist, den Bus löschen, auf den Sends zeigen, Tempo an die Grenzen, Sprünge.
//!
//! Geprüft wird, was immer gelten muss: kein Absturz, kein Speicher im Audio-Thread, nur
//! endliche Zahlen am Ausgang, der Ausgangsschutz löst nicht aus, und am Ende klingt der
//! WAV-Export des entstandenen Projekts wie seine Wiedergabe.
//!
//! Vier Startwerte laufen immer. Ein einzelner: `OSYNTH_PRUEF_SAAT=17 cargo test … durcheinander`,
//! eine längere Suche: `OSYNTH_PRUEF_SAAT=13-60`.
mod hilfe;
use assert_no_alloc::{assert_no_alloc, violation_count};
use hilfe::*;
use osynth_engine::{Befehl, Engine, Export, Schutz};
use osynth_modell::tempo::{NENNER, TEMPO_MAX, TEMPO_MIN};
use osynth_modell::varispeed::{VARISPEED_MAX, VARISPEED_MIN};
use osynth_modell::*;
use std::path::Path;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

struct Zufall(u64);

impl Zufall {
    fn roh(&mut self) -> u64 {
        // SplitMix64
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn n(&mut self, m: usize) -> usize {
        (self.roh() % m.max(1) as u64) as usize
    }
    fn f(&mut self) -> f64 {
        (self.roh() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn ja(&mut self) -> bool {
        self.roh() & 1 == 1
    }
}

fn sinus(d: &Path, name: &str, hz: f64, amp: f64, sek: f64) -> SampleVerweis {
    let n = (SR as f64 * sek) as usize;
    let x: Vec<f32> = (0..n).map(|i| ((std::f64::consts::TAU * hz * i as f64 / SR as f64).sin() * amp) as f32).collect();
    wav(d, name, &[x.clone(), x], SR)
}

fn schlag(d: &Path, name: &str, a: f32) -> SampleVerweis {
    let x: Vec<f32> = (0..2400).map(|i| a * (-(i as f32) / 300.0).exp() * (i as f32 * 0.05).sin()).collect();
    wav(d, name, &[x.clone(), x], SR)
}

fn pegel(db: f64) -> f64 {
    Skala::Pegel.normiert(db)
}

struct Teile {
    kick: SampleVerweis,
    hat: SampleVerweis,
    bass: SampleVerweis,
    ton: SampleVerweis,
}

fn teile(d: &Path) -> Teile {
    Teile { kick: schlag(d, "kick.wav", 0.35), hat: schlag(d, "hat.wav", 0.15), bass: sinus(d, "bass.wav", 110.0, 0.2, 2.0), ton: sinus(d, "ton.wav", 660.0, 0.1, 3.0) }
}

fn drums_spur(p: &mut Projekt, t: &Teile, drums: &str) {
    let s = p.spur_hinzufuegen("Drums", SpurArt::Midi);
    s.id = "spur-drums".into();
    s.kanal.ausgang = Ausgang::Bus(drums.into());
    let kit = s.drumkit_mut().unwrap();
    kit.klang_setzen(Klang::neu("Kick", 36, t.kick.clone()));
    let mut hat = Klang::neu("Hat", 42, t.hat.clone());
    hat.choke = 1;
    hat.pan = 0.3;
    hat.halbtoene = 2.0;
    kit.klang_setzen(hat);
}

/// Alles, was neu ist, in einem Projekt.
fn basis(t: &Teile) -> Projekt {
    let mut p = Projekt::neu("Durcheinander", 120.0);
    let hall = p.bus_hinzufuegen("Hall").id.clone();
    let drums = p.bus_hinzufuegen("Drums").id.clone();
    p.busse[0].kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
    p.busse[0].kanal.automation.kurve_oder_neu(&AutomationsZiel::Lautstaerke).punkte = vec![Punkt::neu(0.0, pegel(-6.0)), Punkt::neu(16.0, pegel(0.0))];

    // Drums: Drum-Kit mit Muster-Clip
    drums_spur(&mut p, t, &drums);
    let mut m = Muster::neu("Beat");
    m.id = "muster-beat".into();
    m.swing = 0.4;
    let z = m.zeile_hinzufuegen("Kick", 36, 0);
    for nr in [0u16, 4, 8, 12] {
        m.zeile_mut(&z).unwrap().setzen(nr, Some(120));
    }
    let h = m.zeile_hinzufuegen("Hat", 42, 1);
    for nr in (0u16..16).step_by(2) {
        m.zeile_mut(&h).unwrap().setzen(nr, Some(60 + nr as u8 * 4));
    }
    p.muster_setzen(m);
    p.muster_clip_anlegen(0, "muster-beat", 0.0, 16.0).unwrap();

    // Bass: Loop, folgt dem Tempo, Kompressor mit Sidechain von den Drums, EQ mit dynamischem
    // Band auf die Sidechain, Send auf den Hall
    let s = p.spur_hinzufuegen("Bass", SpurArt::Audio);
    s.id = "spur-bass".into();
    let mut a = AudioClip::neu(t.bass.clone());
    a.quell_tempo = Some(120.0);
    a.wiederholen = true;
    s.clip_hinzufuegen("Bass", 0.0, 16.0, ClipInhalt::Audio(a));
    s.kanal.sends.push(Send { id: "send-hall".into(), ziel: hall.clone(), pegel_db: -9.0, vor_fader: false, aus: false });
    let k = s.kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor);
    k.id = "komp".into();
    k.sidechain = vec![SidechainQuelle { kanal: "spur-drums".into(), abgriff: Abgriff::VorFader }];
    let e = k.eigen.as_mut().unwrap();
    assert!(e.setzen(komp_param::SCHWELLE, -30.0) && e.setzen(komp_param::RATIO, 6.0));
    let q = s.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
    q.id = "eq".into();
    q.sidechain = vec![SidechainQuelle { kanal: drums.clone(), abgriff: Abgriff::NachFader }];
    let e = q.eigen.as_mut().unwrap();
    for (band, hz) in [(0u8, 110.0), (1, 2000.0)] {
        assert!(e.setzen(eq_param::band(band, eq_param::BENUTZT), 1.0), "Band {band} anlegen");
        assert!(e.setzen(eq_param::band(band, eq_param::FREQUENZ), hz) && e.setzen(eq_param::band(band, eq_param::GAIN), -6.0));
    }
    assert!(e.setzen(eq_param::band(0, eq_param::DYNAMIK), -9.0) && e.setzen(eq_param::band(0, eq_param::DYN_QUELLE), 1.0));
    let au = &mut s.kanal.automation;
    au.kurve_oder_neu(&AutomationsZiel::Lautstaerke).punkte = vec![Punkt::neu(0.0, pegel(0.0)), Punkt { schlag: 4.0, wert: pegel(-12.0), form: Kurvenform::Bogen { biegung: 0.5 } }, Punkt::neu(8.0, pegel(-3.0))];
    au.kurve_oder_neu(&AutomationsZiel::Pan).punkte = vec![Punkt::neu(0.0, 0.2), Punkt { schlag: 6.0, wert: 0.8, form: Kurvenform::Sprung }, Punkt::neu(10.0, 0.5)];
    au.kurve_oder_neu(&AutomationsZiel::Stumm).punkte = vec![Punkt::neu(0.0, 0.0), Punkt::neu(9.0, 0.0), Punkt::neu(9.0, 1.0), Punkt::neu(9.5, 1.0), Punkt::neu(9.5, 0.0)];
    au.kurve_oder_neu(&AutomationsZiel::Send { send: "send-hall".into() }).punkte = vec![Punkt::neu(0.0, pegel(-30.0)), Punkt::neu(12.0, pegel(0.0))];
    au.kurve_oder_neu(&AutomationsZiel::Parameter { plugin: "komp".into(), param: komp_param::SCHWELLE }).punkte = vec![Punkt::neu(0.0, 0.8), Punkt::neu(8.0, 0.3)];
    au.kurve_oder_neu(&AutomationsZiel::Parameter { plugin: "eq".into(), param: eq_param::band(1, eq_param::FREQUENZ) }).punkte =
        vec![Punkt::neu(0.0, 0.2), Punkt { schlag: 8.0, wert: 0.9, form: Kurvenform::SBogen { biegung: 0.3 } }, Punkt::neu(12.0, 0.4)];

    // Keys: MIDI-Clip mit Noten, Pitchbend, Sustain und Modulation auf einem zweiten Drum-Kit
    let s = p.spur_hinzufuegen("Keys", SpurArt::Midi);
    s.id = "spur-keys".into();
    s.drumkit_mut().unwrap().klang_setzen(Klang::neu("Ton", 60, t.ton.clone()));
    let noten: Vec<Note> = (0..16).map(|i| Note { tonhoehe: 60, start: i as f64, laenge: 0.5, anschlag: 80 + i as u8, kanal: 0, stumm: false }).collect();
    let mut clip = MidiClip { noten, ..Default::default() };
    clip.regler_spur_mut(ReglerArt::Pitchbend).punkte = vec![ReglerPunkt { zeit: 0.0, wert: 8192 }, ReglerPunkt { zeit: 2.0, wert: 16383 }, ReglerPunkt { zeit: 4.0, wert: 0 }];
    clip.regler_spur_mut(ReglerArt::SUSTAIN).punkte = vec![ReglerPunkt { zeit: 1.0, wert: 127 }, ReglerPunkt { zeit: 3.0, wert: 0 }];
    clip.regler_spur_mut(ReglerArt::MODULATION).punkte = vec![ReglerPunkt { zeit: 0.0, wert: 0 }, ReglerPunkt { zeit: 8.0, wert: 127 }];
    s.clip_hinzufuegen("Keys", 0.0, 16.0, ClipInhalt::Midi(clip));

    // Tempo-Spur mit Sprung und Rampe, Taktartwechsel, Master-Automation
    p.tempo_punkte = vec![TempoPunkt { schlag: 4.0, bpm: 90.0, rampe: false }, TempoPunkt { schlag: 8.0, bpm: 150.0, rampe: true }, TempoPunkt { schlag: 12.0, bpm: 120.0, rampe: false }];
    p.taktart_setzen(2, Taktart { zaehler: 7, nenner: 8 });
    p.taktart_setzen(4, Taktart { zaehler: 3, nenner: 4 });
    p.master.eigenes_geraet_hinzufuegen(EigenArt::Kompressor).id = "komp-master".into();
    p.master.automation.kurve_oder_neu(&AutomationsZiel::Lautstaerke).punkte = vec![Punkt::neu(14.0, pegel(0.0)), Punkt::neu(16.0, pegel(-20.0))];
    p
}

fn geraete_mut(p: &mut Projekt) -> Vec<&mut Plugin> {
    p.spuren.iter_mut().map(|s| &mut s.kanal).chain(p.busse.iter_mut().map(|b| &mut b.kanal)).chain(std::iter::once(&mut p.master)).flat_map(|k| k.geraete.iter_mut()).collect()
}

/// Ein zufälliger Bedienschritt. Liefert, was getan wurde (für die Fehlermeldung).
/// Strenger Lauf: Regler, die anheben können (Gain, Güte, Make-up, Ein- und Ausgang, Auto Gain,
/// Verzerrung, Abhören), bleiben bei höchstens 0 dB bzw. aus. Dann ist jeder Pegel über der
/// Schutzgrenze ein Fehler des Geräts und nicht die Einstellung.
fn ohne_anhebung(art: EigenArt, id: u32, n: f64) -> f64 {
    match art {
        EigenArt::KanalEq => match eq_param::zerlegen(id) {
            // Gain −6 … 0 dB (auch die Kippe hebt dann höchstens 3 dB an), Güte höchstens 0,71
            Some((_, eq_param::GAIN)) => 0.4 + n * 0.1,
            Some((_, eq_param::Q)) => n * 0.45,
            Some((_, eq_param::DYNAMIK)) => n * 0.5,
            None if id == eq_param::AUSGANG => n * 0.5,
            None if id == eq_param::SKALIERUNG => n * 0.5,
            _ => n,
        },
        EigenArt::Kompressor => match id {
            komp_param::MAKEUP | komp_param::AUTO_GAIN | komp_param::VERZERRUNG | komp_param::ABHOEREN | komp_param::SC_GAIN => 0.0,
            komp_param::EINGANG | komp_param::AUSGANG => n * 0.5,
            _ => n,
        },
        EigenArt::Werkzeug => match id {
            osynth_modell::werkzeug_param::GAIN => n * 0.5,
            osynth_modell::werkzeug_param::BREITE => n * 0.5,
            _ => n,
        },
        EigenArt::Limiter => match id {
            osynth_modell::limiter_param::VERSTAERKUNG => 0.0,
            _ => n,
        },
        // Pegel und Bereich nur absenkend, damit die Summe nicht übersteuert
        EigenArt::Multiband => match osynth_modell::multiband_param::zerlegen(id) {
            Some((_, osynth_modell::multiband_param::PEGEL | osynth_modell::multiband_param::BEREICH)) => n * 0.5,
            None if id == osynth_modell::multiband_param::EINGANG || id == osynth_modell::multiband_param::AUSGANG => n * 0.5,
            _ => n,
        },
        // Der Sampler (OSY-99) ist ein Instrument und steht in diesem Lauf auf keinem Kanal
        EigenArt::Sampler => n,
        // OSY-106: Ein- und Ausgang höchstens 0 dB; der Dreiband-Kompressor hebt mit Tiefe an
        EigenArt::Clipper => match id {
            osynth_modell::clip_param::EINGANG | osynth_modell::clip_param::AUSGANG => n * 0.5,
            _ => n,
        },
        EigenArt::Transient => match id {
            osynth_modell::transient_param::ATTACK | osynth_modell::transient_param::SUSTAIN | osynth_modell::transient_param::AUSGANG => n * 0.5,
            _ => n,
        },
        EigenArt::AufAb => match (id, osynth_modell::aufab_param::zerlegen(id)) {
            (osynth_modell::aufab_param::TIEFE, _) => 0.0,
            (osynth_modell::aufab_param::EINGANG | osynth_modell::aufab_param::AUSGANG, _) => n * 0.5,
            (_, Some((_, osynth_modell::aufab_param::PEGEL))) => n * 0.5,
            _ => n,
        },
        EigenArt::LfoTool => match id {
            osynth_modell::lfo_param::FILTER_RESO => n * 0.45,
            _ => n,
        },
        EigenArt::Reverb => match id {
            osynth_modell::reverb_param::AUSGANG_DB => n * 0.5,
            osynth_modell::reverb_param::FREEZE => 0.0,
            osynth_modell::reverb_param::BASS_MULT => n * 0.4,
            osynth_modell::reverb_param::SHIMMER_ANTEIL => n * 0.35,
            _ => n,
        },
        EigenArt::Delay => match id {
            osynth_modell::delay_param::AUSGANG_DB => n * 0.5,
            osynth_modell::delay_param::FEEDBACK => n * 0.55,
            osynth_modell::delay_param::FILTER_RESO => n * 0.4,
            osynth_modell::delay_param::FREEZE => 0.0,
            _ => n,
        },
        EigenArt::Chorus => match id {
            osynth_modell::chorus_param::AUSGANG_DB => n * 0.5,
            osynth_modell::chorus_param::FEEDBACK => n * 0.55,
            _ => n,
        },
        EigenArt::Flanger => match id {
            osynth_modell::flanger_param::AUSGANG_DB => n * 0.5,
            osynth_modell::flanger_param::FEEDBACK => 0.25 + n * 0.5,
            _ => n,
        },
        EigenArt::Phaser => match id {
            osynth_modell::phaser_param::AUSGANG_DB => n * 0.5,
            osynth_modell::phaser_param::FEEDBACK => 0.25 + n * 0.5,
            _ => n,
        },
        EigenArt::Analyse => n,
        // OSY-233: Instrument, Master-Pegel im strengen Lauf höchstens 0 dB
        EigenArt::Modular => match id {
            osynth_modell::modular_param::MASTER_DB => n * 0.5,
            _ => n,
        },
        EigenArt::Opto2a => match id {
            osynth_modell::opto2a_param::GAIN_DB => 0.25 + n * 0.35,
            osynth_modell::opto2a_param::AUSGANG_DB => n * 0.5,
            _ => n,
        },
        EigenArt::PassivEq1a => match id {
            osynth_modell::passiv_eq1a_param::LOW_BOOST => n * 0.6,
            osynth_modell::passiv_eq1a_param::HIGH_BOOST => n * 0.6,
            osynth_modell::passiv_eq1a_param::AUSGANG_DB => n * 0.5,
            _ => n,
        },
    }
}

fn schritt(z: &mut Zufall, p: &mut Projekt, t: &Teile, befehle: &mut Vec<Befehl>, streng: bool) -> String {
    match z.n(22) {
        // Regler eines eigenen Geräts
        0..=4 => {
            let mut g = geraete_mut(p);
            if g.is_empty() {
                return "kein Gerät".into();
            }
            let i = z.n(g.len());
            let Some(e) = g[i].eigen.as_mut() else { return "fremdes Gerät".into() };
            let Some(art) = e.art() else { return "unbekanntes Gerät".into() };
            let anzahl = art.param_anzahl();
            let (id, n) = (z.n(anzahl as usize) as u32, z.f());
            let mut n = match z.n(6) {
                0 => 0.0,
                1 => 1.0,
                _ => n,
            };
            if streng {
                n = ohne_anhebung(art, id, n);
            }
            e.setzen_normiert(id, n);
            format!("Gerät {i}: Parameter {id} auf {n:.3}")
        }
        5 => {
            let mut g = geraete_mut(p);
            if g.is_empty() {
                return "kein Gerät".into();
            }
            let i = z.n(g.len());
            g[i].umgangen = !g[i].umgangen;
            format!("Gerät {i} umgangen: {}", g[i].umgangen)
        }
        // Gerät entfernen oder ein neues einfügen
        6 => {
            let kanaele = p.spuren.len() + p.busse.len() + 1;
            let i = z.n(kanaele);
            let nb = p.spuren.len();
            let k = if i < nb {
                &mut p.spuren[i].kanal
            } else if i < kanaele - 1 {
                &mut p.busse[i - nb].kanal
            } else {
                &mut p.master
            };
            if !k.geraete.is_empty() && z.ja() {
                let j = z.n(k.geraete.len());
                let g = k.geraete.remove(j);
                format!("Gerät ‚{}‘ aus Kanal {i} entfernt", g.name)
            } else if k.geraete.len() < 4 {
                let art = if z.ja() { EigenArt::KanalEq } else { EigenArt::Kompressor };
                let quelle = if z.ja() { "spur-drums" } else { "spur-bass" };
                let g = k.eigenes_geraet_hinzufuegen(art);
                g.sidechain = vec![SidechainQuelle { kanal: quelle.into(), abgriff: Abgriff::ALLE[z.n(3)] }];
                format!("{} in Kanal {i} eingefügt, Sidechain von {quelle}", art.name())
            } else {
                "Kette voll".into()
            }
        }
        // Spur löschen, die Sidechain-Quelle ist, oder wieder anlegen
        7 => {
            if let Some(i) = p.spuren.iter().position(|s| s.id == "spur-drums") {
                p.spuren.remove(i);
                "Spur ‚Drums‘ (Sidechain-Quelle) gelöscht".into()
            } else {
                let drums = p.busse.iter().find(|b| b.name == "Drums").map(|b| b.id.clone()).unwrap_or_default();
                drums_spur(p, t, &drums);
                if drums.is_empty() {
                    p.spuren.last_mut().unwrap().kanal.ausgang = Ausgang::Master;
                }
                let n = p.spuren.len() - 1;
                p.muster_clip_anlegen(n, "muster-beat", 0.0, 16.0);
                "Spur ‚Drums‘ wieder angelegt".into()
            }
        }
        // Bus löschen, auf den Sends und Ausgänge zeigen, oder neu anlegen
        8 => {
            if p.busse.len() > 1 || (p.busse.len() == 1 && z.ja()) {
                let id = p.busse[z.n(p.busse.len())].id.clone();
                let b = p.bus_entfernen(&id).unwrap();
                format!("Bus ‚{}‘ gelöscht", b.name)
            } else {
                let id = p.bus_hinzufuegen("Hall").id.clone();
                if let Some(s) = p.spuren.iter_mut().find(|s| s.id == "spur-bass") {
                    s.kanal.sends.push(Send { id: neue_id("send"), ziel: id, pegel_db: -6.0, vor_fader: z.ja(), aus: false });
                }
                "Bus ‚Hall‘ neu mit Send".into()
            }
        }
        // Muster: Steps, Swing, Länge, Schrittweite
        9 | 10 => {
            let Some(m) = p.muster_mut("muster-beat") else { return "kein Muster".into() };
            match z.n(4) {
                0 => m.swing = z.f(),
                1 => m.laenge = [1u16, 3, 16, 32, 256][z.n(5)],
                2 => m.schritt = Schrittweite::ALLE[z.n(5)],
                _ => {
                    let i = z.n(m.zeilen.len());
                    let nr = z.n(40) as u16;
                    let an = if z.ja() { Some(1 + z.n(127) as u8) } else { None };
                    m.zeilen[i].setzen(nr, an);
                }
            }
            "Muster geändert".into()
        }
        // Tempo-Spur
        11 | 12 => {
            match z.n(5) {
                0 => p.tempo_punkte.clear(),
                1 => p.tempo = [TEMPO_MIN, 20.0, 120.0, 400.0, TEMPO_MAX][z.n(5)],
                2 if !p.tempo_punkte.is_empty() => {
                    let i = z.n(p.tempo_punkte.len());
                    p.tempo_punkte.remove(i);
                }
                _ => {
                    let bpm = if z.n(4) == 0 { [TEMPO_MIN, TEMPO_MAX, 20.0, 400.0][z.n(4)] } else { 40.0 + z.f() * 200.0 };
                    p.tempo_punkte.push(TempoPunkt { schlag: (z.f() * 16.0 * 4.0).round() / 4.0 + 0.25, bpm, rampe: z.ja() });
                    p.tempo_punkte_ordnen();
                }
            }
            format!("Tempo {} mit {} Punkten", p.tempo, p.tempo_punkte.len())
        }
        13 => {
            let t = Taktart { zaehler: 1 + z.n(12) as u8, nenner: NENNER[z.n(5)] };
            let takt = 1 + z.n(6) as u32;
            p.taktart_setzen(takt, t);
            format!("Taktart {}/{} ab Takt {takt}", t.zaehler, t.nenner)
        }
        // Varispeed
        14 | 15 => {
            p.varispeed.an = z.n(4) != 0;
            p.varispeed.modus = VarispeedModus::ALLE[z.n(3)];
            p.varispeed.prozent = [VARISPEED_MIN, -12.0, 0.0, 6.0, 12.2462, 50.0, VARISPEED_MAX][z.n(7)];
            format!("Varispeed {:?}", p.varispeed)
        }
        // Automation: Punkte, Modus
        16 | 17 => {
            let Some(s) = p.spuren.iter_mut().find(|s| s.id == "spur-bass") else { return "kein Bass".into() };
            let au = &mut s.kanal.automation;
            if z.n(5) == 0 {
                au.modus = AutomationsModus::ALLE[z.n(5)];
                return format!("Automationsmodus {:?}", au.modus);
            }
            if au.kurven.is_empty() {
                return "keine Kurve".into();
            }
            let i = z.n(au.kurven.len());
            let k = &mut au.kurven[i];
            if z.n(4) == 0 {
                k.punkte.clear();
            } else {
                let form = [Kurvenform::Linear, Kurvenform::Sprung, Kurvenform::Bogen { biegung: z.f() * 2.0 - 1.0 }, Kurvenform::SBogen { biegung: z.f() * 2.0 - 1.0 }][z.n(4)];
                k.einfuegen(Punkt { schlag: (z.f() * 64.0).round() / 4.0, wert: z.f(), form });
            }
            format!("Kurve {i}: {} Punkte", k.punkte.len())
        }
        // Transport
        18 | 19 => {
            let b = match z.n(6) {
                0 => Befehl::Stop,
                1 | 2 => Befehl::Abspielen,
                _ => Befehl::Springen((z.f() * 20.0 * 4.0).round() / 4.0),
            };
            let text = format!("{b:?}");
            befehle.push(b);
            text
        }
        20 => {
            p.loop_bereich = LoopBereich { an: z.ja(), start: z.n(8) as f64, ende: 8.0 + z.n(8) as f64 + 0.5 };
            format!("Cycle {:?}", p.loop_bereich)
        }
        // Clips verschieben, stummschalten, löschen
        _ => {
            if p.spuren.is_empty() {
                return "keine Spur".into();
            }
            let i = z.n(p.spuren.len());
            let s = &mut p.spuren[i];
            if s.clips.is_empty() {
                return "kein Clip".into();
            }
            let j = z.n(s.clips.len());
            match z.n(3) {
                0 => s.clips[j].position = z.n(8) as f64 * 0.5,
                1 => s.clips[j].stumm = !s.clips[j].stumm,
                _ => s.clips[j].laenge = 1.0 + z.n(32) as f64 * 0.5,
            }
            format!("Clip {j} auf Spur {i} geändert")
        }
    }
}

fn saaten() -> Vec<u64> {
    // „17“ oder ein Bereich „13-60“ für eine längere Suche
    let Ok(text) = std::env::var("OSYNTH_PRUEF_SAAT") else { return (1..=4).collect() };
    match text.split_once('-') {
        Some((a, b)) => (a.parse().expect("Saat")..=b.parse().expect("Saat")).collect(),
        None => vec![text.parse().expect("Saat")],
    }
}

/// Das Grundprojekt klingt, und zwar in Wiedergabe und Export gleich.
#[test]
fn grundprojekt_wiedergabe_gleich_export() {
    let d = ordner("durcheinander-basis");
    let p = basis(&teile(&d));
    let (abweichung, spitze) = wiedergabe_gegen_export(&d, &p, "basis", true).unwrap();
    assert!(spitze > 0.1, "das Grundprojekt klingt (Spitze {spitze})");
    assert!(abweichung < 1e-5, "Export weicht von der Wiedergabe ab: {abweichung}");
}

/// Wiedergabe (Blöcke zu 256) gegen den WAV-Export desselben Projekts: größte Abweichung.
/// Dazu die Spitze des Exports. `None`: Der Export bricht mit dem Ausgangsschutz ab (nur im freien
/// Lauf geduldet).
fn wiedergabe_gegen_export(d: &Path, p: &Projekt, name: &str, streng: bool) -> Option<(f32, f32)> {
    let mut q = p.clone();
    q.loop_bereich.an = false;
    let ziel = d.join(format!("{name}.wav"));
    // höchstens 16 Schläge und höchstens 12 Sekunden (bei 5 BPM wären 16 Schläge über drei Minuten)
    let bis = q.zeitkarte().schlag(12.0).min(16.0);
    let e = Export { ziel: ziel.clone(), bereich: Some((0.0, bis)), abtastrate: SR, bits: 32, ausklang_s: 0.0 };
    match Engine::exportieren(&q, &Quelle(d.to_path_buf()), &e, &mut |_| {}) {
        Ok(_) => {}
        Err(f) if !streng && f.contains("Pegel") => return None,
        Err(f) => panic!("{name}: Export scheitert: {f}\nProjekt: {}", q.als_json()),
    }
    let v: Vec<f32> = hound::WavReader::open(&ziel).unwrap().samples::<f32>().map(|s| s.unwrap()).collect();
    let n = v.len() / 2;
    let mut ps = pruefstand(d);
    starten(&mut ps, &q);
    let [l, r] = ps.rendern(n, 256);
    assert!(v.iter().all(|x| x.is_finite()), "{name}: Export enthält NaN oder unendlich");
    let mut groesste = 0f32;
    // Der erste Block nach dem Aufbau des Graphen rechnet ohne Rampen (Fader und Automation
    // springen dort je Stück von 16 Samples, statt zu gleiten). Der Export rechnet mit Blöcken zu
    // 1024, die Wiedergabe hier mit 256: Bis dahin dürfen beide um den Weg eines Stücks
    // auseinanderliegen, verglichen wird ab dem zweiten Block des Exports.
    for i in 1040.min(n)..n {
        groesste = groesste.max((v[2 * i] - l[i]).abs()).max((v[2 * i + 1] - r[i]).abs());
    }
    Some((groesste, v.iter().fold(0f32, |m, x| m.max(x.abs()))))
}

#[test]
fn durcheinander_bei_laufendem_ton() {
    let d = ordner("durcheinander");
    let t = teile(&d);
    let mut hoerbar = 0;
    for saat in saaten() {
        let mut staende: Vec<(usize, Projekt)> = Vec::new();
        let mut z = Zufall(saat);
        // gerade Saat: strenger Lauf ohne Anhebungen, jeder Auslöser des Ausgangsschutzes zählt.
        // Ungerade Saat: alle Regler frei; laut werden darf es dann, nur nicht unendlich.
        let streng = saat % 2 == 0;
        let mut p = basis(&t);
        let mut ps = pruefstand(&d);
        starten(&mut ps, &p);
        let mut l = vec![0f32; 4096];
        let mut r = vec![0f32; 4096];
        let vorher = violation_count();
        let mut protokoll: Vec<String> = Vec::new();
        for runde in 0..400 {
            let mut befehle = Vec::new();
            if runde == 40 || runde == 150 {
                staende.push((runde, p.clone()));
            }
            let was = schritt(&mut z, &mut p, &t, &mut befehle, streng);
            protokoll.push(format!("{runde}: {was}"));
            // das Projekt muss sich immer schreiben und wieder lesen lassen
            let json = p.als_json();
            let zurueck = Projekt::aus_json(&json).unwrap_or_else(|e| panic!("Saat {saat}, Runde {runde} ({was}): Projekt nicht lesbar: {e}"));
            assert!(zurueck == p, "Saat {saat}, Runde {runde} ({was}): Projekt kommt verändert zurück");
            ps.projekt(&p);
            for b in befehle {
                ps.befehl(b);
            }
            ps.pflegen();
            for _ in 0..1 + z.n(4) {
                let n = [1usize, 16, 64, 128, 256, 1024, 4096][z.n(7)];
                assert_no_alloc(|| ps.block(&mut l[..n], &mut r[..n]));
                if let Some(i) = l[..n].iter().zip(&r[..n]).position(|(a, b)| !a.is_finite() || !b.is_finite()) {
                    panic!("Saat {saat}, Runde {runde}: Ausgang nicht endlich bei Sample {i}\n{}", protokoll[protokoll.len().saturating_sub(12)..].join("\n"));
                }
            }
            ps.pflegen();
            let st = ps.status();
            if let Schutz::Ausgeloest { grund } = &st.schutz {
                if streng || !grund.starts_with("Pegel") {
                    panic!("Saat {saat}, Runde {runde}: Ausgangsschutz ausgelöst ({grund})\n{}\nProjekt: {}", protokoll[protokoll.len().saturating_sub(12)..].join("\n"), p.als_json());
                }
                ps.befehl(Befehl::SchutzZuruecksetzen);
                ps.befehl(Befehl::Abspielen);
            }
        }
        let reserviert = violation_count() - vorher;
        assert_eq!(reserviert, 0, "Saat {saat}: Reservierungen im Audio-Thread");
        drop(ps);
        staende.push((400, p.clone()));

        // Was dabei entstanden ist, klingt im Export wie in der Wiedergabe (drei Zwischenstände)
        for (runde, q) in &staende {
            let Some((abweichung, spitze)) = wiedergabe_gegen_export(&d, q, &format!("saat-{saat}"), streng) else {
                eprintln!("Saat {saat}, Stand {runde}: Export bricht mit dem Ausgangsschutz ab (freier Lauf, zu laut eingestellt)");
                continue;
            };
            // Als Bandmaschine hängt die Stückelung an der Blockgröße (bekannt aus dem Bericht zu
            // OSY-22). An Anschlägen der Drums sind das bis 1,5 % der Spitze; geduldet werden 3 %.
            let band = q.varispeed.wirksam() && q.varispeed.modus != VarispeedModus::NurGeschwindigkeit;
            let grenze = if band { 0.03 * spitze.max(0.2) } else { 1e-4 * spitze.max(1.0) };
            eprintln!("Saat {saat}, Stand {runde}: Spitze {spitze:.3}, Export gegen Wiedergabe {abweichung:e} (Grenze {grenze:e}){}", if band { ", Bandmaschine" } else { "" });
            if spitze > 1e-3 {
                hoerbar += 1;
            }
            assert!(abweichung < grenze, "Saat {saat}, Stand {runde}: Export weicht von der Wiedergabe ab: {abweichung} (Grenze {grenze})\nProjekt: {}", q.als_json());
        }
    }
    assert!(hoerbar >= saaten().len(), "nur {hoerbar} der verglichenen Stände klingen: der Vergleich prüft zu wenig");
}
