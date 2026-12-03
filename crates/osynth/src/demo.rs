//! Demo-Projekt „Nachtfahrt“ mit denselben Spuren, Clips, Abschnitten und Bussen wie
//! Version F (`osynth --demo`). Die Audio-Samples werden hier synthetisch erzeugt (kein
//! Material von außen), damit Wellenformen echte Daten zeigen.
use crate::sitzung::Sitzung;
use osynth_modell::{
    AufAbEinstellung, AudioClip, Ausgang, ClipEinstellung, ClipInhalt, ClipUeberabtastung, EigenArt, EigenGeraet, EqBand, EqEinstellung, EqTyp,
    KompEinstellung, KompTyp, LimiterEinstellung, Marker, MidiClip, Note, PluginFormat, Projekt, Send, SpurArt, StretchModus, TransientEinstellung,
    WerkzeugEinstellung, neue_id,
};
use std::f32::consts::TAU;
use std::path::{Path, PathBuf};

const SR: u32 = 48000;
const TEMPO: f64 = 128.0;

/// Kleiner deterministischer Zufall (wie `rng` in common.js).
struct Zufall(u32);
impl Zufall {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x6d2b79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        ((t ^ (t >> 14)) as f64 / 4294967296.0) as f32
    }
}

fn schlag_s() -> f32 {
    (60.0 / TEMPO) as f32
}

fn wav(pfad: &Path, daten: &[f32]) -> Result<(), String> {
    let spec = hound::WavSpec { channels: 1, sample_rate: SR, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(pfad, spec).map_err(|e| e.to_string())?;
    for &s in daten {
        w.write_sample((s.clamp(-1.0, 1.0) * 32000.0) as i16).map_err(|e| e.to_string())?;
    }
    w.finalize().map_err(|e| e.to_string())
}

fn leer(schlaege: f32) -> Vec<f32> {
    vec![0.0; (schlaege * schlag_s() * SR as f32) as usize]
}

fn kick(buf: &mut [f32], bei: f32, laut: f32) {
    let a = (bei * schlag_s() * SR as f32) as usize;
    let mut phase = 0.0f32;
    for i in 0..(0.35 * SR as f32) as usize {
        let t = i as f32 / SR as f32;
        let f = 45.0 + 90.0 * (-t * 30.0).exp();
        phase += TAU * f / SR as f32;
        if let Some(s) = buf.get_mut(a + i) {
            *s += phase.sin() * (-t * 9.0).exp() * laut;
        }
    }
}

fn rauschen(buf: &mut [f32], bei: f32, dauer_s: f32, abfall: f32, laut: f32, z: &mut Zufall, hell: bool) {
    let a = (bei * schlag_s() * SR as f32) as usize;
    let mut alt = 0.0;
    for i in 0..(dauer_s * SR as f32) as usize {
        let t = i as f32 / SR as f32;
        let n = z.next() * 2.0 - 1.0;
        let v = if hell { n - alt } else { n };
        alt = n;
        if let Some(s) = buf.get_mut(a + i) {
            *s += v * (-t * abfall).exp() * laut;
        }
    }
}

/// Zwei Takte Drums bei 128 BPM (Kick, Clap, Hats) für den Selbsttest.
pub fn drum_loop(pfad: &Path) -> Result<(), String> {
    let mut z = Zufall(5);
    let mut b = leer(8.0);
    for s in 0..8 {
        // leise genug, dass Loop und Instrument zusammen deutlich unter 0 dBFS bleiben
        kick(&mut b, s as f32, 0.4);
        if s % 2 == 1 {
            rauschen(&mut b, s as f32, 0.25, 14.0, 0.25, &mut z, false);
        }
        rauschen(&mut b, s as f32 + 0.5, 0.1, 30.0, 0.15, &mut z, true);
    }
    if let Some(d) = pfad.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    wav(pfad, &b)
}

fn samples(ordner: &Path) -> Result<Vec<(&'static str, PathBuf)>, String> {
    std::fs::create_dir_all(ordner).map_err(|e| e.to_string())?;
    let mut z = Zufall(7);
    let mut out = Vec::new();
    let mut ablegen = |name: &'static str, daten: Vec<f32>| -> Result<(), String> {
        let p = ordner.join(format!("{name}.wav"));
        wav(&p, &daten)?;
        out.push((name, p));
        Ok(())
    };
    // Kick: ein Takt, vier Schläge
    for (name, laut) in [("Kick 128", 0.95), ("Kick_Intro", 0.55)] {
        let mut b = leer(4.0);
        for s in 0..4 {
            kick(&mut b, s as f32, laut);
        }
        ablegen(name, b)?;
    }
    let mut b = leer(4.0);
    for s in [1.0, 3.0] {
        rauschen(&mut b, s, 0.3, 14.0, 0.8, &mut z, false);
    }
    ablegen("Clap_Tight", b)?;
    let mut b = leer(4.0);
    for k in 0..8 {
        rauschen(&mut b, k as f32 * 0.5, 0.12, if k % 2 == 1 { 22.0 } else { 40.0 }, if k % 2 == 1 { 0.62 } else { 0.34 }, &mut z, true);
    }
    ablegen("Hats_Open_16", b)?;
    // Vocal-Silben: Formant-ähnliche Töne mit Hüllkurve
    for (name, schlaege, umkehren) in [("Vox_Chop_F", 16.0, false), ("Vox_Reverse", 12.0, true)] {
        let mut b = leer(schlaege);
        let mut s = 0.0;
        while s < schlaege {
            if z.next() < 0.55 {
                let l = 0.2 + z.next() * 0.55;
                let v = 0.45 + z.next() * 0.45;
                let a = (s * schlag_s() * SR as f32) as usize;
                let n = (l * schlag_s() * SR as f32) as usize;
                let f = 349.2 * if z.next() < 0.5 { 1.0 } else { 1.189 };
                for i in 0..n {
                    let q = i as f32 / n as f32;
                    let env = (std::f32::consts::PI * (q * 1.4).min(1.0)).sin().max(0.0).powf(0.6) * v;
                    let t = i as f32 / SR as f32;
                    let x = (TAU * f * t).sin() * 0.6 + (TAU * 2.0 * f * t).sin() * 0.25 + (TAU * 3.0 * f * t).sin() * 0.15;
                    if let Some(o) = b.get_mut(a + i) {
                        *o += x * env;
                    }
                }
                s += l - 0.25;
            }
            s += 0.5;
        }
        if umkehren {
            b.reverse();
        }
        ablegen(name, b)?;
    }
    // FX: Riser (anschwellendes Rauschen), Impact (abklingend)
    for (name, impact) in [("Riser", false), ("Impact", true)] {
        let mut b = leer(8.0);
        let n = b.len();
        for (i, o) in b.iter_mut().enumerate() {
            let q = i as f32 / n as f32;
            let a = if impact { (-q * 7.2).exp() * 0.95 } else { q.powf(2.2) * 0.92 };
            *o = (z.next() * 2.0 - 1.0) * a;
        }
        ablegen(name, b)?;
    }
    Ok(out)
}

fn noten_bass(schlaege: f64, z: &mut Zufall) -> Vec<Note> {
    // f-Moll: F, F, As, Des (Grundtöne)
    let prog = [29u8, 29, 32, 25];
    let mut v = Vec::new();
    let mut b = 0.0;
    while b < schlaege {
        let takt = (b / 4.0).floor() as usize;
        let g = prog[(takt / 2) % 4];
        v.push(Note { tonhoehe: g, start: b + 0.5, laenge: 0.46, anschlag: 100, kanal: 0, stumm: false });
        if z.next() < 0.35 {
            v.push(Note { tonhoehe: g - 1, start: b, laenge: 0.22, anschlag: 80, kanal: 0, stumm: false });
        }
        if (b as i64) % 4 == 3 && z.next() < 0.6 {
            v.push(Note { tonhoehe: g + 7, start: b + 0.75, laenge: 0.2, anschlag: 90, kanal: 0, stumm: false });
        }
        b += 1.0;
    }
    v
}

fn noten_pad(schlaege: f64) -> Vec<Note> {
    let akkorde: [[u8; 4]; 4] = [[53, 56, 60, 63], [49, 53, 56, 60], [56, 60, 63, 67], [51, 55, 58, 62]];
    let mut v = Vec::new();
    let mut b = 0.0;
    let mut k = 0;
    while b < schlaege {
        for t in akkorde[k % 4] {
            v.push(Note { tonhoehe: t, start: b, laenge: 7.8, anschlag: 80, kanal: 0, stumm: false });
        }
        b += 8.0;
        k += 1;
    }
    v
}

fn noten_lead(schlaege: f64, z: &mut Zufall) -> Vec<Note> {
    let skala = [65u8, 67, 68, 70, 72, 73, 75, 77, 79, 80];
    let motiv: Vec<(f64, bool, f64, i32)> = (0..16).map(|i| (i as f64 * 0.5, z.next() < 0.7, if z.next() < 0.3 { 0.9 } else { 0.4 }, ((z.next() - 0.5) * 4.0).round() as i32)).collect();
    let mut v = Vec::new();
    let mut b = 0.0;
    while b < schlaege {
        let mut stufe: i32 = 5;
        for (s, an, l, d) in &motiv {
            stufe = (stufe + d).clamp(0, skala.len() as i32 - 1);
            if *an {
                v.push(Note { tonhoehe: skala[stufe as usize], start: b + s, laenge: *l, anschlag: 96, kanal: 0, stumm: false });
            }
        }
        b += 8.0;
    }
    v
}

/// Demo-Sitzung im Ordner anlegen (Samples werden dort erzeugt und importiert).
pub fn sitzung(ordner: &Path) -> Result<Sitzung, String> {
    let _ = std::fs::remove_dir_all(ordner);
    std::fs::create_dir_all(ordner).map_err(|e| e.to_string())?;
    let quellen = samples(&ordner.join("quellen"))?;
    // Projekt in einem Unterordner, die erzeugten Quelldateien daneben
    let mut s = Sitzung::neu(&ordner.join("Nachtfahrt"), "Nachtfahrt")?;
    let mut infos = std::collections::HashMap::new();
    for (name, pfad) in &quellen {
        let i = s.sample_importieren(pfad)?;
        infos.insert(*name, i);
    }
    let p = &mut s.projekt;
    p.tempo = TEMPO;
    p.tonart = Some("F-Moll".into());
    for (name, takt) in [("Intro", 1.0), ("Aufbau", 9.0), ("Drop", 17.0), ("Break", 25.0), ("Drop 2", 29.0)] {
        p.marker.push(Marker { id: neue_id("marker"), name: name.into(), position: (takt - 1.0) * 4.0 });
    }
    s.speichern(Some("Skizze")).ok();

    let p = &mut s.projekt;
    let drums = p.bus_hinzufuegen("Drums Bus").id.clone();
    let music = p.bus_hinzufuegen("Music Bus").id.clone();
    let hall = p.bus_hinzufuegen("Hall Return").id.clone();
    let delay = p.bus_hinzufuegen("Delay Return").id.clone();
    for (i, (f, db)) in [(8u8, -1.5), (9, -2.0), (10, -8.0), (10, -10.0)].into_iter().enumerate() {
        p.busse[i].farbe = f;
        p.busse[i].kanal.lautstaerke_db = db;
    }
    s.speichern(Some("Busse")).ok();
    let mut z = Zufall(11);
    struct Def {
        name: &'static str,
        art: SpurArt,
        farbe: u8,
        db: f64,
        pan: f64,
        bus: usize,
        plugin: Option<&'static str>,
        clips: &'static [(&'static str, f64, f64)],
    }
    let spuren = [
        Def { name: "Kick", art: SpurArt::Audio, farbe: 0, db: -3.2, pan: 0.0, bus: 0, plugin: None, clips: &[("Kick_Intro", 1.0, 9.0), ("Kick 128", 9.0, 25.0), ("Kick 128", 29.0, 33.0)] },
        Def { name: "Snare & Clap", art: SpurArt::Audio, farbe: 1, db: -6.0, pan: 0.0, bus: 0, plugin: None, clips: &[("Clap_Tight", 9.0, 25.0), ("Clap_Tight", 29.0, 33.0)] },
        Def { name: "Hats", art: SpurArt::Audio, farbe: 2, db: -11.5, pan: 0.18, bus: 0, plugin: None, clips: &[("Hats_Open_16", 5.0, 25.0), ("Hats_Open_16", 29.0, 33.0)] },
        Def { name: "Bass", art: SpurArt::Midi, farbe: 3, db: -4.8, pan: 0.0, bus: 1, plugin: Some("Serum 2"), clips: &[("Bass A", 9.0, 17.0), ("Bass Drop", 17.0, 25.0), ("Bass Drop", 29.0, 33.0)] },
        Def { name: "Pad", art: SpurArt::Midi, farbe: 4, db: -9.0, pan: -0.1, bus: 1, plugin: Some("Vital"), clips: &[("Pad Akkorde", 1.0, 17.0), ("Pad Break", 25.0, 33.0)] },
        Def { name: "Lead", art: SpurArt::Midi, farbe: 5, db: -7.4, pan: 0.05, bus: 1, plugin: Some("Serum 2"), clips: &[("Lead Hook", 17.0, 25.0), ("Lead Hook", 29.0, 33.0)] },
        Def { name: "Vocal Chop", art: SpurArt::Audio, farbe: 6, db: -8.1, pan: -0.22, bus: 1, plugin: None, clips: &[("Vox_Chop_F", 13.0, 17.0), ("Vox_Chop_F", 21.0, 25.0), ("Vox_Reverse", 26.0, 29.0)] },
        Def { name: "FX", art: SpurArt::Audio, farbe: 7, db: -12.0, pan: 0.0, bus: 1, plugin: None, clips: &[("Riser", 7.0, 9.0), ("Riser Long", 15.0, 17.0), ("Impact", 17.0, 19.0), ("Sweep", 27.0, 29.0)] },
    ];
    for d in spuren {
        let p = &mut s.projekt;
        let busid = [&drums, &music][d.bus].clone();
        let sp = p.spur_hinzufuegen(d.name, d.art);
        sp.farbe = d.farbe;
        sp.kanal.lautstaerke_db = d.db;
        sp.kanal.pan = d.pan;
        sp.kanal.ausgang = Ausgang::Bus(busid);
        sp.kanal.solo = d.name == "Vocal Chop";
        sp.kanal.sends.push(Send { id: neue_id("send"), ziel: hall.clone(), pegel_db: -18.0, vor_fader: false, aus: false });
        sp.kanal.sends.push(Send { id: neue_id("send"), ziel: delay.clone(), pegel_db: -24.0, vor_fader: false, aus: false });
        // Plugins nur, wenn sie auf dem Rechner liegen (sonst meldet die Engine zu Recht
        // einen Ladefehler); Vital ist hier nicht installiert
        let vorhanden = |pfad: &str| !pfad.is_empty() && osynth_engine::heim_aufloesen(pfad).exists();
        if let Some(name) = d.plugin.filter(|n| vorhanden(if *n == "Serum 2" { "~/.vst3/Serum2.vst3" } else { "" })) {
            let (pfad, id) = ("~/.vst3/Serum2.vst3", "");
            let g = sp.kanal.plugin_hinzufuegen(PluginFormat::Vst3, pfad, id, name);
            g.instrument = true;
            g.hersteller = if name == "Serum 2" { "Xfer Records".into() } else { "Matt Tytel".into() };
        }
        for (name, von, bis) in d.clips {
            let pos = (von - 1.0) * 4.0;
            let laenge = (bis - von) * 4.0;
            let inhalt = match d.art {
                SpurArt::Midi => ClipInhalt::Midi(MidiClip {
                    noten: match d.name {
                        "Bass" => noten_bass(laenge, &mut z),
                        "Pad" => noten_pad(laenge),
                        _ => noten_lead(laenge, &mut z),
                    },
                    ..Default::default()
                }),
                SpurArt::Audio => {
                    let quelle = match *name {
                        "Riser Long" | "Sweep" => "Riser",
                        n => n,
                    };
                    let info = &infos[quelle];
                    let mut a = AudioClip::neu(info.sample.clone());
                    a.quell_tempo = Some(TEMPO);
                    a.modus = if d.name == "Vocal Chop" { StretchModus::Tonal } else { StretchModus::Rhythmisch };
                    a.wiederholen = laenge > info.dauer_s * TEMPO / 60.0 + 0.01;
                    ClipInhalt::Audio(a)
                }
            };
            sp.clip_hinzufuegen(name, pos, laenge, inhalt);
        }
        s.speichern(Some(d.name)).ok();
    }
    let p = &mut s.projekt;
    p.loop_bereich = osynth_modell::LoopBereich { an: true, start: 64.0, ende: 96.0 };
    s.speichern(Some("Cycle auf den Drop")).ok();
    s.projekt.master.lautstaerke_db = -0.5;
    s.speichern(Some("Mix-Skizze")).ok();
    s.projekt.master.lautstaerke_db = 0.0;
    if let Some(sp) = s.projekt.spuren.iter_mut().find(|x| x.name == "Bass") {
        sp.kanal.lautstaerke_db = -4.8;
        if let Some(c) = sp.clips.get_mut(1) {
            c.name = "Bass Drop".into();
        }
        // Gemischtes A+B-Signal-Rack direkt im Demo-Projekt erlebbar
        let mut eq = EqEinstellung::default();
        let mut b0 = EqBand::neu(0, 38.0);
        b0.typ = EqTyp::Hochpass;
        b0.flanke = 24;
        let mut b1 = EqBand::neu(1, 110.0);
        b1.gain_db = 3.2;
        b1.q = 1.4;
        let mut b2 = EqBand::neu(2, 420.0);
        b2.gain_db = -2.4;
        b2.q = 1.8;
        let mut b3 = EqBand::neu(3, 3200.0);
        b3.typ = EqTyp::HoehenRegal;
        b3.gain_db = 2.8;
        eq.baender = vec![b0, b1, b2, b3];
        sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq).eigen = Some(EigenGeraet::KanalEq(eq));

        sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor).eigen = Some(EigenGeraet::Kompressor(KompEinstellung {
            typ: KompTyp::StudioVca,
            schwelle_db: -18.5,
            ratio: 4.0,
            attack_ms: 4.2,
            release_ms: 180.0,
            makeup_db: 3.5,
            mix: 0.85,
            ..Default::default()
        }));
        sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Clipper).eigen = Some(EigenGeraet::Clipper(ClipEinstellung {
            eingang_db: 4.5,
            decke_db: -0.4,
            weichheit: 0.22,
            ueberabtastung: ClipUeberabtastung::X4,
            ..Default::default()
        }));
        sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Transient).eigen = Some(EigenGeraet::Transient(TransientEinstellung {
            attack: 0.38,
            sustain: -0.16,
            mix: 0.90,
            ..Default::default()
        }));
        sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::AufAb).eigen = Some(EigenGeraet::AufAb(AufAbEinstellung {
            tiefe: 0.44,
            ..Default::default()
        }));
        sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Werkzeug).eigen = Some(EigenGeraet::Werkzeug(WerkzeugEinstellung {
            breite: 1.18,
            bass_mono: true,
            bass_mono_hz: 120.0,
            dc_filter: true,
            ..Default::default()
        }));
    }
    if let Some(sp) = s.projekt.spuren.iter_mut().find(|x| x.name == "Kick") {
        sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Transient).eigen = Some(EigenGeraet::Transient(TransientEinstellung {
            attack: 0.42,
            sustain: -0.12,
            ..Default::default()
        }));
        sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Clipper).eigen = Some(EigenGeraet::Clipper(ClipEinstellung {
            eingang_db: 3.5,
            decke_db: -0.6,
            weichheit: 0.15,
            ..Default::default()
        }));
    }
    if let Some(b) = s.projekt.busse.iter_mut().find(|x| x.name == "Drums Bus") {
        b.kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor).eigen = Some(EigenGeraet::Kompressor(KompEinstellung {
            typ: KompTyp::BusVca,
            schwelle_db: -14.0,
            ratio: 3.0,
            attack_ms: 10.0,
            release_ms: 120.0,
            makeup_db: 2.0,
            mix: 0.75,
            ..Default::default()
        }));
    }
    if let Some(b) = s.projekt.busse.iter_mut().find(|x| x.name == "Music Bus") {
        b.kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor).eigen = Some(EigenGeraet::Kompressor(KompEinstellung {
            typ: KompTyp::Opto,
            schwelle_db: -16.0,
            ratio: 3.5,
            attack_ms: 8.0,
            release_ms: 220.0,
            makeup_db: 2.5,
            mix: 0.85,
            ..Default::default()
        }));
        b.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
    }
    {
        let mut meq = EqEinstellung::default();
        let mut m0 = EqBand::neu(0, 28.0);
        m0.typ = EqTyp::Hochpass;
        m0.flanke = 24;
        let mut m1 = EqBand::neu(1, 12000.0);
        m1.typ = EqTyp::HoehenRegal;
        m1.gain_db = 1.4;
        meq.baender = vec![m0, m1];
        s.projekt.master.eigenes_geraet_hinzufuegen(EigenArt::KanalEq).eigen = Some(EigenGeraet::KanalEq(meq));
        s.projekt.master.eigenes_geraet_hinzufuegen(EigenArt::Limiter).eigen = Some(EigenGeraet::Limiter(LimiterEinstellung {
            verstaerkung_db: 4.5,
            deckel_db: -0.8,
            true_peak: true,
            ..Default::default()
        }));
    }
    s.projekt.tempo = 127.0;
    s.speichern(Some("Tempo-Versuch")).ok();
    s.projekt.tempo = TEMPO;
    s.speichern(Some("Drop überarbeitet")).ok();
    Ok(s)
}

/// Leistungsprobe: Spuren des Projekts reihum kopieren, bis es `spuren` Spuren sind, und
/// die Clips jeder Spur wiederholen, bis es `clips` je Spur sind.
pub fn vervielfachen(p: &Projekt, spuren: usize, clips: usize) -> Projekt {
    let mut q = p.clone();
    q.spuren.clear();
    for i in 0..spuren {
        let mut s = p.spuren[i % p.spuren.len()].clone();
        s.id = neue_id("spur");
        s.name = format!("{} {}", s.name, i / p.spuren.len() + 1);
        let vorlage = s.clips.clone();
        s.clips.clear();
        let mut runde = 0.0;
        while s.clips.len() < clips && !vorlage.is_empty() {
            for c in &vorlage {
                if s.clips.len() < clips {
                    let mut c = c.clone();
                    c.id = neue_id("clip");
                    c.position += runde;
                    s.clips.push(c);
                }
            }
            runde += 128.0;
        }
        q.spuren.push(s);
    }
    q
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_wie_f() {
        let dir = std::env::temp_dir().join(format!("osynth-demo-test-{}", std::process::id()));
        let s = sitzung(&dir).unwrap();
        let p = &s.projekt;
        assert_eq!(p.spuren.len(), 8);
        assert_eq!(p.busse.len(), 4);
        assert_eq!(p.marker.len(), 5);
        assert_eq!(p.spuren.iter().map(|s| s.clips.len()).sum::<usize>(), 21);
        assert_eq!(s.aktuelle_version().unwrap().name.as_deref(), Some("Drop überarbeitet"));
        assert_eq!(s.aktuelle_version().unwrap().nummer, 14);
        let g = vervielfachen(p, 30, 10);
        assert_eq!(g.spuren.len(), 30);
        assert_eq!(g.spuren.iter().map(|s| s.clips.len()).sum::<usize>(), 300);
        std::fs::remove_dir_all(&dir).ok();
    }
}
