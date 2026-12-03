//! OSY-76 (Prüfdurchgang 1.12.2026): Jede Kommazahl im Projekt kommt aus der Projektdatei genau
//! so zurück, wie sie hineinging, auch wenn sie niemand gerundet hat (Aufzeichnung, Ziehen ohne
//! Raster, aufgenommene Noten). Ohne `float_roundtrip` liest `serde_json` nur näherungsweise.
use osynth_modell::*;

struct Zufall(u64);

impl Zufall {
    fn f(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
}

#[test]
fn rundreise_ohne_rundung() {
    let mut z = Zufall(1);
    let mut p = Projekt::neu("Rundreise", 120.0 + z.f());
    let bus = p.bus_hinzufuegen("Hall").id.clone();
    for i in 0..4 {
        let s = p.spur_hinzufuegen(&format!("Spur {i}"), SpurArt::Midi);
        s.kanal.lautstaerke_db = -60.0 * z.f();
        s.kanal.pan = z.f() * 2.0 - 1.0;
        s.kanal.sends.push(Send { id: format!("send-{i}"), ziel: bus.clone(), pegel_db: -40.0 * z.f(), vor_fader: false, aus: false });
        let noten: Vec<Note> = (0..200).map(|k| Note { tonhoehe: 60, start: k as f64 + z.f(), laenge: z.f(), anschlag: 100, kanal: 0, stumm: false }).collect();
        let mut clip = MidiClip { noten, ..Default::default() };
        clip.regler_spur_mut(ReglerArt::Pitchbend).punkte = (0..200).map(|k| ReglerPunkt { zeit: k as f64 * z.f(), wert: 8192 }).collect();
        s.clip_hinzufuegen("Clip", 16.0 * z.f(), 200.0 + z.f(), ClipInhalt::Midi(clip));
        let k = &mut s.kanal.automation;
        for ziel in [AutomationsZiel::Lautstaerke, AutomationsZiel::Pan] {
            k.kurve_oder_neu(&ziel).punkte = (0..300).map(|n| Punkt { schlag: n as f64 + z.f(), wert: z.f(), form: Kurvenform::Bogen { biegung: z.f() * 2.0 - 1.0 } }).collect();
        }
    }
    p.tempo_punkte = (1..50).map(|n| TempoPunkt { schlag: n as f64 * 4.0 + z.f(), bpm: 60.0 + 120.0 * z.f(), rampe: n % 2 == 0 }).collect();
    p.varispeed = Varispeed { an: true, prozent: 100.0 * z.f() - 50.0, ..Default::default() };
    // der Wert, an dem es aufgefallen ist
    p.master.automation.kurve_oder_neu(&AutomationsZiel::Lautstaerke).punkte = vec![Punkt::neu(0.0, 0.24190184152167193), Punkt::neu(4.0, 0.40600268007084284)];

    let json = p.als_json();
    let zurueck = Projekt::aus_json(&json).unwrap();
    assert_eq!(zurueck.master.automation, p.master.automation, "Automationspunkte am Master");
    assert!(zurueck == p, "das Projekt kommt verändert aus der Datei zurück");
    assert_eq!(zurueck.als_json(), json, "noch einmal geschrieben ist die Datei bytegleich");
}
