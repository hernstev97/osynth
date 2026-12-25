//! Neu in M1: Klartext-Vergleich für das ganze Modell, Format 1 → 2, Sperre, Plugin-Zustände
//! auf Bussen und Master.

use std::fs;
use std::process::Command;

use projektstand::modell::{Eingang, Makro, Marker, Note, Send, Taktart, neue_id};
use projektstand::vergleich::Art;
use projektstand::{
    Ausgang, ClipInhalt, Fehler, Inhalt, KanalBearbeiten, MidiClip, PluginBearbeiten, PluginFormat, Projekt,
    ProjektBearbeiten, Projektspeicher, SampleVerweis, Speicherergebnis, SpurArt, SpurBearbeiten, StretchModus,
    vergleiche,
};

fn texte(a: &[projektstand::Aenderung]) -> Vec<String> {
    a.iter().map(|x| x.to_string()).collect()
}

fn sample(datei: &str) -> SampleVerweis {
    SampleVerweis { datei: datei.into(), inhalt: Inhalt::von_bytes(datei.as_bytes()), bytes: 1 }
}

fn note(t: u8, start: f64) -> Note {
    Note { tonhoehe: t, start, laenge: 0.5, anschlag: 100, kanal: 0, stumm: false }
}

/// Ein Projekt mit allem, was M1 kennt.
fn grundprojekt() -> Projekt {
    let mut p = Projekt::neu("Nachtfahrt", 120.0);
    p.marker.push(Marker { id: "marker-drop".into(), name: "Drop".into(), position: 64.0 });
    let hall = p.bus_hinzufuegen("Hall").id.clone();
    p.bus_hinzufuegen("Drum-Bus");
    let drums = p.spur_hinzufuegen("Drums", SpurArt::Audio);
    drums.audioclip_hinzufuegen(sample("loop.wav"), 0.0, 16.0);
    drums.kanal.sends.push(Send { id: "send-1".into(), ziel: hall.clone(), pegel_db: -12.0, vor_fader: false, aus: false });
    let lead = p.spur_hinzufuegen("Lead", SpurArt::Midi);
    let serum = lead.kanal.plugin_hinzufuegen(PluginFormat::Vst3, "~/.vst3/Serum2.vst3", "serum", "Serum 2");
    serum.instrument = true;
    serum.parameter_setzen("Cutoff", 0.4).parameter_setzen("Resonance", 0.2);
    serum.makros.push(Makro { name: "Filter".into(), param_id: 0 });
    serum.makros.push(Makro { name: "Biss".into(), param_id: 1 });
    let noten = (0..8).map(|i| note(60 + i, i as f64 * 0.5)).collect();
    lead.clip_hinzufuegen("Hook", 16.0, 16.0, ClipInhalt::Midi(MidiClip { noten, ..Default::default() }));
    p.spur_hinzufuegen("Pad", SpurArt::Midi);
    p
}

#[test]
fn projekt_einstellungen() {
    let a = grundprojekt();
    let mut b = a.clone();
    b.taktart = Taktart { zaehler: 6, nenner: 8 };
    b.tonart = Some("F-Moll".into());
    b.loop_bereich.an = true;
    b.loop_bereich.start = 6.0;
    b.loop_bereich.ende = 12.0;
    b.metronom.an = true;
    b.metronom.pegel_db = -6.5;
    b.metronom.einzaehler_takte = 2;
    b.marker[0].position = 30.0;
    b.marker[0].name = "Drop 1".into();
    b.marker.push(Marker { id: "m2".into(), name: "Intro".into(), position: 0.0 });
    assert_eq!(
        texte(&vergleiche(&a, &b)),
        [
            "Taktart 4/4 → 6/8",
            "Tonart F-Moll festgelegt",
            "Loop an: Takt 3 bis 5",
            "Metronom an",
            "Metronom-Lautstärke −12,0 dB → −6,5 dB",
            "Einzähler 1 Takt → 2 Takte",
            "Marker ‚Drop‘ umbenannt in ‚Drop 1‘",
            "Marker ‚Drop 1‘ verschoben: Takt 22, Schlag 3 → Takt 11",
            "Marker ‚Intro‘ neu (Takt 1)",
        ]
    );
    let mut c = b.clone();
    c.tonart = Some("G-Moll".into());
    c.loop_bereich.ende = 15.0;
    c.loop_bereich.an = false;
    c.marker.clear();
    c.metronom.einzaehler_takte = 0;
    assert_eq!(
        texte(&vergleiche(&b, &c)),
        [
            "Tonart F-Moll → G-Moll",
            "Loop aus",
            "Loop-Bereich Takt 3 bis 5 → Takt 3 bis 6",
            "Einzähler 2 Takte → aus",
            "Marker ‚Drop 1‘ gelöscht",
            "Marker ‚Intro‘ gelöscht",
        ]
    );
}

#[test]
fn mixer_busse_sends_master() {
    let a = grundprojekt();
    let mut b = a.clone();
    let hall = b.bus_id("Hall").unwrap();
    let drum_bus = b.bus_id("Drum-Bus").unwrap();
    let d = b.spur_nach_name_mut("Drums").unwrap();
    d.kanal.lautstaerke_db = -2.5;
    d.kanal.pan = -0.25;
    d.kanal.solo = true;
    d.kanal.ausgang = Ausgang::Bus(drum_bus.clone());
    d.kanal.sends[0].pegel_db = -6.0;
    d.kanal.sends[0].vor_fader = true;
    d.farbe = 4;
    d.aufnahme = true;
    d.eingang = Eingang::Audio { erster: 2, stereo: false };
    let pad = b.spur_nach_name_mut("Pad").unwrap();
    pad.kanal.sends.push(Send { id: "send-2".into(), ziel: hall.clone(), pegel_db: -18.0, vor_fader: false, aus: true });
    pad.kanal.stumm = true;
    let bus = b.bus_nach_name_mut("Hall").unwrap();
    bus.name = "Raum".into();
    bus.kanal.lautstaerke_db = 1.5;
    bus.kanal.plugin_hinzufuegen(PluginFormat::Clap, "~/.clap/Dragonfly.clap", "dragonfly", "Dragonfly Room");
    b.busse.retain(|x| x.name != "Drum-Bus");
    b.bus_hinzufuegen("Vocal-Bus");
    b.master.lautstaerke_db = -0.5;
    b.master.plugin_hinzufuegen(PluginFormat::Vst3, "", "pro-l", "Pro-L 2");
    b.master.stumm = true;
    assert_eq!(
        texte(&vergleiche(&a, &b)),
        [
            "Farbe der Spur ‚Drums‘ geändert",
            "Spur ‚Drums‘ aufnahmebereit",
            "Eingang der Spur ‚Drums‘: Standard → Eingang 3 (mono)",
            "Lautstärke ‚Drums‘ 0,0 dB → −2,5 dB",
            "Pan ‚Drums‘ Mitte → 25 % links",
            "Spur ‚Drums‘ auf Solo",
            "Ausgang ‚Drums‘: Master → ‚Drum-Bus‘",
            "Send ‚Drums‘ → ‚Raum‘: −12,0 dB → −6,0 dB",
            "Send ‚Drums‘ → ‚Raum‘ jetzt vor dem Fader",
            "Spur ‚Pad‘ stummgeschaltet",
            "Send ‚Pad‘ → ‚Raum‘ neu (−18,0 dB, aus)",
            "Bus ‚Hall‘ umbenannt in ‚Raum‘",
            "Lautstärke ‚Raum‘ 0,0 dB → +1,5 dB",
            "Plugin ‚Dragonfly Room‘ auf ‚Raum‘ hinzugefügt",
            "Bus ‚Vocal-Bus‘ neu",
            "Bus ‚Drum-Bus‘ gelöscht",
            "Lautstärke Master 0,0 dB → −0,5 dB",
            "Master stummgeschaltet",
            "Plugin ‚Pro-L 2‘ auf dem Master hinzugefügt",
        ]
    );
    // Bereiche zum Gruppieren
    let v = vergleiche(&a, &b);
    assert!(matches!(&v[0].bereich, projektstand::Bereich::Spur { name, .. } if name == "Drums"));
    assert!(matches!(&v[11].bereich, projektstand::Bereich::Bus { name, .. } if name == "Raum"));
    assert_eq!(v[16].bereich, projektstand::Bereich::Master);
    assert_eq!(v[14].art, Art::Neu);
    assert_eq!(v[15].art, Art::Geloescht);

    let mut c = b.clone();
    let vocal_bus = c.bus_id("Vocal-Bus").unwrap();
    let d = c.spur_nach_name_mut("Drums").unwrap();
    d.kanal.sends[0].aus = true;
    d.kanal.sends[0].ziel = vocal_bus;
    let d = c.spur_nach_name_mut("Drums").unwrap();
    d.kanal.solo = false;
    d.aufnahme = false;
    c.spur_nach_name_mut("Pad").unwrap().kanal.sends.clear();
    assert_eq!(
        texte(&vergleiche(&b, &c)),
        [
            "Spur ‚Drums‘ nicht mehr aufnahmebereit",
            "Spur ‚Drums‘: Solo aus",
            "Send ‚Drums‘: Ziel ‚Raum‘ → ‚Vocal-Bus‘",
            "Send ‚Drums‘ → ‚Vocal-Bus‘ ausgeschaltet",
            "Send ‚Pad‘ → ‚Raum‘ entfernt",
        ]
    );
}

#[test]
fn clips_noten_stretch() {
    let a = grundprojekt();
    let mut b = a.clone();
    let d = b.spur_nach_name_mut("Drums").unwrap();
    let c = &mut d.clips[0];
    c.position = 4.0;
    c.laenge = 10.0;
    c.name = "Beat".into();
    if let ClipInhalt::Audio(x) = &mut c.inhalt {
        x.modus = StretchModus::Tonal;
        x.halbtoene = -3.0;
        x.quell_tempo = Some(124.0);
        x.folgt_tempo = false;
        x.pegel_db = -4.5;
        x.einblenden = 0.5;
        x.ausblenden = 1.0;
        x.versatz_s = 1.25;
        x.wiederholen = true;
    }
    d.audioclip_hinzufuegen(sample("fill.wav"), 32.0, 4.0);
    let lead = b.spur_nach_name_mut("Lead").unwrap();
    if let ClipInhalt::Midi(m) = &mut lead.clips[0].inhalt {
        for n in m.noten.iter_mut().take(5) {
            n.tonhoehe += 12;
        }
    }
    assert_eq!(
        texte(&vergleiche(&a, &b)),
        [
            "Clip ‚loop‘ auf ‚Drums‘ umbenannt in ‚Beat‘",
            "Clip ‚Beat‘ auf ‚Drums‘ verschoben: Takt 1 → 2",
            "Clip ‚Beat‘ auf ‚Drums‘ gekürzt: 4 → 2,5 Takte",
            "Clip ‚Beat‘ auf ‚Drums‘: Stretch-Modus Rhythmisch → Tonal",
            "Clip ‚Beat‘ auf ‚Drums‘: Tonhöhe 0 → −3 Halbtöne",
            "Clip ‚Beat‘ auf ‚Drums‘: Originaltempo unbekannt → 124",
            "Clip ‚Beat‘ auf ‚Drums‘ folgt dem Projekttempo nicht mehr",
            "Clip ‚Beat‘ auf ‚Drums‘: Pegel 0,0 dB → −4,5 dB",
            "Clip ‚Beat‘ auf ‚Drums‘: Einblenden 0 Schläge → 0,5 Schläge",
            "Clip ‚Beat‘ auf ‚Drums‘: Ausblenden 0 Schläge → 1 Schlag",
            "Clip ‚Beat‘ auf ‚Drums‘: Anfang im Sample 0,00 s → 1,25 s",
            "Clip ‚Beat‘ auf ‚Drums‘ wird jetzt wiederholt",
            "Clip ‚fill‘ auf ‚Drums‘ neu",
            "5 Noten geändert in ‚Hook‘ (Lead)",
        ]
    );

    // Noten neu/gelöscht, Clip auf andere Spur, Clip gelöscht, Clip verlängert
    let mut c = b.clone();
    let hook = c.spur_nach_name_mut("Lead").unwrap().clips.remove(0);
    let mut hook = hook;
    if let ClipInhalt::Midi(m) = &mut hook.inhalt {
        m.noten.truncate(6); // 2 gelöscht
        m.noten.push(note(80, 7.0));
        m.noten.push(note(81, 7.5));
        m.noten.push(note(82, 6.0)); // 3 neu → 2 geändert + 1 neu
        m.noten[0].anschlag = 64; // + 1 geändert
    }
    hook.laenge = 32.0;
    c.spur_nach_name_mut("Pad").unwrap().clips.push(hook);
    c.spur_nach_name_mut("Drums").unwrap().clips.retain(|x| x.name != "fill");
    assert_eq!(
        texte(&vergleiche(&b, &c)),
        [
            "Clip ‚fill‘ auf ‚Drums‘ gelöscht",
            "Clip ‚Hook‘ von ‚Lead‘ nach ‚Pad‘ verschoben",
            "Clip ‚Hook‘ auf ‚Pad‘ verlängert: 4 → 8 Takte",
            "1 Note neu und 3 geändert in ‚Hook‘ (Pad)",
        ]
    );
    let mut e = c.clone();
    if let ClipInhalt::Midi(m) = &mut e.spur_nach_name_mut("Pad").unwrap().clips[0].inhalt {
        m.noten.truncate(1);
    }
    assert_eq!(texte(&vergleiche(&c, &e)), ["8 Noten gelöscht in ‚Hook‘ (Pad)"]);
    assert_eq!(vergleiche(&c, &e)[0].art, Art::Geloescht);
}

#[test]
fn plugins_und_makros() {
    let a = grundprojekt();
    let mut b = a.clone();
    let lead = b.spur_nach_name_mut("Lead").unwrap();
    let serum = lead.kanal.plugin_nach_name_mut("Serum 2").unwrap();
    serum.name = "Serum Bass".into();
    serum.format = PluginFormat::Clap;
    serum.pfad = "~/.clap/Serum2.clap".into();
    serum.makros[0].param_id = 1; // Filter jetzt auf Resonance
    serum.makros[1].name = "Druck".into(); // umbenannt
    serum.makros.push(Makro { name: "Neu".into(), param_id: 7 });
    serum.parameter_setzen("Cutoff", 0.55);
    lead.kanal.plugin_hinzufuegen(PluginFormat::Vst3, "", "proq", "Pro-Q 4").umgangen = true;
    assert_eq!(
        texte(&vergleiche(&a, &b)),
        [
            "Plugin ‚Serum 2‘ auf ‚Lead‘ umbenannt in ‚Serum Bass‘",
            "Plugin ‚Serum Bass‘ auf ‚Lead‘: jetzt als CLAP statt VST3",
            "Plugin ‚Serum Bass‘ auf ‚Lead‘: Pfad ‚~/.vst3/Serum2.vst3‘ → ‚~/.clap/Serum2.clap‘",
            "Serum Bass auf ‚Lead‘: Parameter ‚Cutoff‘ 0,40 → 0,55",
            "Serum Bass auf ‚Lead‘: Makro ‚Filter‘ jetzt auf ‚Resonance‘",
            "Serum Bass auf ‚Lead‘: Makro ‚Biss‘ umbenannt in ‚Druck‘",
            "Serum Bass auf ‚Lead‘: Makro ‚Neu‘ neu (auf Parameter 7)",
            "Plugin ‚Pro-Q 4‘ auf ‚Lead‘ hinzugefügt",
        ]
    );
    let mut c = b.clone();
    let serum = c.spur_nach_name_mut("Lead").unwrap().kanal.plugin_nach_name_mut("Serum Bass").unwrap();
    serum.makros.retain(|m| m.name != "Druck");
    serum.plugin_id = "anderes".into();
    assert_eq!(
        texte(&vergleiche(&b, &c)),
        [
            "Plugin ‚Serum Bass‘ auf ‚Lead‘ durch ein anderes ersetzt",
            "Serum Bass auf ‚Lead‘: Makro ‚Druck‘ entfernt",
        ]
    );
}

#[test]
fn vergleich_ist_vollstaendig() {
    let a = grundprojekt();
    assert!(vergleiche(&a, &a).is_empty());
    // Felder ohne eigenen Text erscheinen trotzdem
    let mut b = a.clone();
    b.spur_nach_name_mut("Lead").unwrap().kanal.geraete[0].hersteller = "Xfer Records".into();
    assert_eq!(texte(&vergleiche(&a, &b)), ["Plugin ‚Serum 2‘ auf ‚Lead‘: Einstellungen geändert"]);
    let mut c = a.clone();
    c.spur_nach_name_mut("Lead").unwrap().clips[0].farbe = Some(3);
    assert_eq!(texte(&vergleiche(&a, &c)), ["Farbe von Clip ‚Hook‘ auf ‚Lead‘ geändert"]);
    let mut d = a.clone();
    d.master.ausgang = Ausgang::Bus("egal".into()); // beim Master ohne Wirkung
    assert!(vergleiche(&a, &d).is_empty() || texte(&vergleiche(&a, &d)) == ["Projekt: Einstellungen geändert"]);
}

#[test]
fn spuren_verschoben() {
    let mut a = Projekt::neu("P", 120.0);
    for n in ["A", "B", "C", "D", "E", "F"] {
        a.spur_hinzufuegen(n, SpurArt::Audio);
    }
    let reihe = |p: &Projekt, namen: &[&str]| -> Projekt {
        let mut q = p.clone();
        q.spuren = namen.iter().map(|n| p.spur_nach_name(n).unwrap().clone()).collect();
        q
    };
    assert_eq!(texte(&vergleiche(&a, &reihe(&a, &["E", "A", "B", "C", "D", "F"]))), ["Spur ‚E‘ nach oben verschoben"]);
    assert_eq!(texte(&vergleiche(&a, &reihe(&a, &["B", "C", "A", "D", "E", "F"]))), ["Spur ‚A‘ nach unten verschoben"]);
    assert_eq!(
        texte(&vergleiche(&a, &reihe(&a, &["F", "A", "B", "C", "E", "D"]))),
        ["Spur ‚F‘ nach oben verschoben", "Spur ‚D‘ nach unten verschoben"]
    );
    assert_eq!(texte(&vergleiche(&a, &reihe(&a, &["F", "E", "D", "C", "B", "A"]))), ["Reihenfolge der Spuren geändert"]);
    // gelöscht + neu ist keine Verschiebung
    let mut b = reihe(&a, &["A", "C", "D", "E", "F"]);
    b.spur_hinzufuegen("G", SpurArt::Midi);
    assert_eq!(texte(&vergleiche(&a, &b)), ["Spur ‚G‘ neu", "Spur ‚B‘ gelöscht"]);
}

// ---------------------------------------------------------------------------
// Format 1 → 2
// ---------------------------------------------------------------------------

const FORMAT1: &str = r#"{
  "format": 1,
  "titel": "Alt",
  "tempo": 95.0,
  "spuren": [
    {
      "id": "spur-aaaaaaaaaa",
      "name": "Drums",
      "art": "Audio",
      "lautstaerke_db": -6.0,
      "pan": 0.25,
      "stumm": true,
      "clips": [
        { "id": "clip-bbbbbbbbbb", "position_takt": 3.0, "laenge_takte": 2.0,
          "sample": { "datei": "kick.wav", "inhalt": "INHALT", "bytes": 4 } }
      ],
      "geraete": []
    },
    {
      "id": "spur-cccccccccc",
      "name": "Synth",
      "art": "Midi",
      "lautstaerke_db": 0.0,
      "pan": 0.0,
      "stumm": false,
      "geraete": [
        { "id": "plugin-dddddddddd", "format": "VST3", "plugin_id": "serum", "name": "Serum 2",
          "umgangen": false, "parameter": [ { "id": 0, "name": "Cutoff", "wert": 0.4 } ], "zustand": null },
        { "id": "plugin-eeeeeeeeee", "format": "CLAP", "plugin_id": "eq", "name": "EQ", "umgangen": true }
      ]
    }
  ]
}
"#;

/// Legt ein Projekt so an, wie es die Skizze (Format 1) hinterlassen hätte:
/// projekt.json und eine Version im alten Format.
fn altes_projekt(ordner: &std::path::Path) -> Projektspeicher {
    let s = Projektspeicher::anlegen(ordner, &Projekt::neu("Alt", 95.0)).unwrap();
    let kick = s.lager().ablegen_bytes(b"kick").unwrap().0;
    let json = FORMAT1.replace("INHALT", kick.hex());
    let (inhalt, _) = s.lager().ablegen_bytes(json.as_bytes()).unwrap();
    let eintrag = format!(
        r#"{{ "nummer": 1, "zeit": "2026-11-20T18:00:00+01:00", "variante": "Original", "vorgaenger": null,
             "name": null, "notiz": null, "projekt": "{}" }}"#,
        inhalt.hex()
    );
    fs::write(ordner.join("verlauf/versionen/000001.json"), eintrag).unwrap();
    let mut v: serde_json::Value = serde_json::from_slice(&fs::read(ordner.join("verlauf/varianten.json")).unwrap()).unwrap();
    v["varianten"][0]["spitze"] = 1.into();
    fs::write(ordner.join("verlauf/varianten.json"), serde_json::to_vec_pretty(&v).unwrap()).unwrap();
    fs::write(ordner.join("projekt.json"), &json).unwrap();
    s
}

#[test]
fn format1_wird_angehoben() {
    let tmp = tempfile::tempdir().unwrap();
    let s = altes_projekt(&tmp.path().join("Alt"));
    let p = s.arbeitsstand().unwrap();
    assert_eq!(p.format, 2);
    assert_eq!(p.tempo, 95.0);
    let d = p.spur_nach_name("Drums").unwrap();
    assert_eq!(d.id, "spur-aaaaaaaaaa");
    assert_eq!((d.kanal.lautstaerke_db, d.kanal.pan, d.kanal.stumm), (-6.0, 0.25, true));
    let c = &d.clips[0];
    assert_eq!((c.id.as_str(), c.name.as_str(), c.position, c.laenge), ("clip-bbbbbbbbbb", "kick", 8.0, 8.0));
    assert!(matches!(&c.inhalt, ClipInhalt::Audio(a) if a.sample.datei == "kick.wav" && a.quell_tempo.is_none()));
    let synth = p.spur_nach_name("Synth").unwrap();
    assert_eq!(synth.kanal.geraete.len(), 2);
    assert!(synth.kanal.geraete[0].instrument, "erstes Plugin einer MIDI-Spur ist das Instrument");
    assert!(!synth.kanal.geraete[1].instrument);
    assert!(synth.kanal.geraete[1].umgangen);
    assert_eq!(synth.kanal.geraete[0].parameter_wert("Cutoff"), Some(0.4));
    assert_eq!(s.version_laden(1).unwrap(), p);

    // nichts geändert → keine neue Version, obwohl das Format anders ist
    assert_eq!(s.ungesicherte_aenderungen().unwrap(), []);
    assert_eq!(s.speichern(&p, None).unwrap(), Speicherergebnis::Unveraendert(Some(1)));
    assert!(fs::read_to_string(s.projektdatei()).unwrap().contains("\"format\": 2"));
    assert!(s.pruefen(true).unwrap().alles_gesichert());

    // eine Änderung → Version 2 im neuen Format, Vergleich über die Formate hinweg
    let mut q = p.clone();
    q.spur_nach_name_mut("Drums").unwrap().kanal.lautstaerke_db = -3.0;
    assert_eq!(s.speichern(&q, None).unwrap(), Speicherergebnis::NeueVersion(2));
    assert_eq!(texte(&s.vergleichen(1, 2).unwrap()), ["Lautstärke ‚Drums‘ −6,0 dB → −3,0 dB"]);
}

#[test]
fn neueres_format_wird_nicht_geoeffnet() {
    let tmp = tempfile::tempdir().unwrap();
    let s = Projektspeicher::anlegen(&tmp.path().join("P"), &Projekt::neu("P", 120.0)).unwrap();
    let json = fs::read_to_string(s.projektdatei()).unwrap().replace("\"format\": 2", "\"format\": 3");
    fs::write(s.projektdatei(), json).unwrap();
    let f = s.arbeitsstand().unwrap_err();
    assert!(matches!(f, Fehler::FormatZuNeu(3)));
    assert!(f.to_string().contains("neueren OSYNTH-Version"), "{f}");
}

// ---------------------------------------------------------------------------
// Sperre
// ---------------------------------------------------------------------------

#[test]
fn sperre_gegen_zwei_programme() {
    let tmp = tempfile::tempdir().unwrap();
    let ordner = tmp.path().join("P");
    let mut p = Projekt::neu("P", 120.0);
    let daw = Projektspeicher::anlegen(&ordner, &p).unwrap();
    daw.sperren("OSYNTH").unwrap();
    // die DAW selbst darf weiter speichern (verschachtelt, ohne sich selbst auszusperren)
    p.spur_hinzufuegen("Drums", SpurArt::Audio);
    assert_eq!(daw.speichern(&p, None).unwrap(), Speicherergebnis::NeueVersion(1));
    assert!(daw.gesperrt_von().is_none(), "eigene Sperre zählt nicht");

    // ein zweites Programm (eigene Sperr-Datei-Beschreibung) wird abgewiesen
    let andere = Projektspeicher::oeffnen(&ordner).unwrap();
    let info = andere.gesperrt_von().expect("gesperrt");
    assert_eq!(info.programm, "OSYNTH");
    assert_eq!(info.prozess, std::process::id());
    p.tempo = 90.0;
    let f = andere.speichern(&p, None).unwrap_err();
    assert!(matches!(&f, Fehler::Gesperrt(Some(i)) if i.programm == "OSYNTH"));
    assert!(f.to_string().starts_with("Das Projekt ist gerade in „OSYNTH“ geöffnet (Prozess "), "{f}");
    assert!(andere.arbeitsstand_schreiben(&p).is_err());
    assert!(andere.variante_anlegen("X", None).is_err());
    assert!(andere.wiederherstellen(1).is_err());
    // Lesen geht
    assert_eq!(andere.letzte_version().unwrap().unwrap().nummer, 1);
    assert!(andere.pruefen(true).unwrap().alles_gesichert());

    // auch aus einem anderen Prozess (Kommandozeile)
    let aus = Command::new(env!("CARGO_BIN_EXE_projektstand")).arg("speichern").arg(&ordner).output().unwrap();
    assert_eq!(aus.status.code(), Some(1));
    let fehler = String::from_utf8_lossy(&aus.stderr);
    assert!(fehler.contains("gerade in „OSYNTH“ geöffnet"), "{fehler}");
    let status = Command::new(env!("CARGO_BIN_EXE_projektstand")).arg("status").arg(&ordner).output().unwrap();
    assert!(String::from_utf8_lossy(&status.stdout).contains("Gerade geöffnet in „OSYNTH“"));

    // freigeben → das andere Programm darf
    daw.freigeben();
    assert!(andere.gesperrt_von().is_none());
    assert_eq!(andere.speichern(&p, None).unwrap(), Speicherergebnis::NeueVersion(2));
    // und gibt die Sperre nach dem Speichern wieder ab
    assert!(daw.sperren("OSYNTH").is_ok());
}

#[test]
fn verwaiste_sperre_wird_uebernommen() {
    let tmp = tempfile::tempdir().unwrap();
    let ordner = tmp.path().join("P");
    let mut p = Projekt::neu("P", 120.0);
    let s = Projektspeicher::anlegen(&ordner, &p).unwrap();
    // Rest eines abgestürzten Programms: Inhalt steht da, aber niemand hält die Sperre
    fs::write(
        ordner.join("verlauf/sperre"),
        r#"{ "programm": "OSYNTH", "prozess": 4194999, "rechner": "irgendwo", "seit": "2026-11-27T20:00:00+01:00" }"#,
    )
    .unwrap();
    assert!(s.gesperrt_von().is_none());
    p.tempo = 100.0;
    assert_eq!(s.speichern(&p, None).unwrap(), Speicherergebnis::NeueVersion(1));
    s.sperren("OSYNTH").unwrap();
    let inhalt = fs::read_to_string(ordner.join("verlauf/sperre")).unwrap();
    assert!(inhalt.contains(&format!("\"prozess\": {}", std::process::id())), "{inhalt}");
    s.freigeben();
    assert_eq!(fs::read_to_string(ordner.join("verlauf/sperre")).unwrap(), "", "freigegeben = leer");
}

#[test]
fn abgestuerzter_prozess_gibt_die_sperre_frei() {
    let tmp = tempfile::tempdir().unwrap();
    let ordner = tmp.path().join("P");
    let s = Projektspeicher::anlegen(&ordner, &Projekt::neu("P", 120.0)).unwrap();
    // Ein fremder Prozess nimmt die Sperre mit flock und wird dann hart beendet.
    let mut kind = Command::new("flock")
        .arg("--exclusive")
        .arg("--no-fork")
        .arg(ordner.join("verlauf/sperre"))
        .arg("sleep")
        .arg("30")
        .spawn()
        .expect("flock (util-linux) vorhanden");
    let start = std::time::Instant::now();
    while s.gesperrt_von().is_none() && start.elapsed().as_secs() < 5 {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(s.gesperrt_von().is_some(), "fremder Prozess hält die Sperre");
    assert!(matches!(s.sperren("OSYNTH"), Err(Fehler::Gesperrt(_))));
    // hart beenden (wie ein Absturz): der Kernel gibt die Sperre frei
    kind.kill().unwrap();
    kind.wait().unwrap();
    s.sperren("OSYNTH").expect("nach dem Absturz frei");
    assert!(s.gesperrt_von().is_none());
}

// ---------------------------------------------------------------------------
// Plugin-Zustände als Objekte, auch auf Bussen und Master
// ---------------------------------------------------------------------------

#[test]
fn zustaende_auf_bus_und_master() {
    let tmp = tempfile::tempdir().unwrap();
    let mut p = Projekt::neu("P", 120.0);
    let s = Projektspeicher::anlegen(&tmp.path().join("P"), &p).unwrap();
    let z1 = s.zustand_ablegen(&vec![1u8; 300_000]).unwrap(); // großer Zustand (Kontakt o. Ä.)
    let z2 = s.zustand_ablegen(b"limiter").unwrap();
    p.bus_hinzufuegen("Hall").kanal.plugin_hinzufuegen(PluginFormat::Clap, "", "hall", "Hall").zustand = Some(z1.clone());
    p.master.plugin_hinzufuegen(PluginFormat::Vst3, "", "pro-l", "Pro-L 2").zustand = Some(z2.clone());
    s.speichern(&p, None).unwrap();
    let b = s.pruefen(true).unwrap();
    assert!(b.alles_gesichert(), "{b}");
    assert_eq!(b.zustaende, 2);
    assert_eq!(s.zustand_laden(&z1).unwrap().len(), 300_000);
    // ein Zustand, der nicht im Projekt liegt, wird nicht gespeichert
    p.master.geraete[0].zustand = Some(Inhalt::von_bytes(b"fremd"));
    let f = s.speichern(&p, None).unwrap_err();
    assert!(matches!(&f, Fehler::ZustandNichtAbgelegt(n) if n == "Pro-L 2 auf Master"), "{f}");
    // fehlt einer, sagt die Prüfung, welcher
    p.master.geraete[0].zustand = Some(z2.clone());
    let pfad = s.lager().pfad(&z2);
    fs::remove_file(&pfad).unwrap();
    let b = s.pruefen(false).unwrap();
    assert_eq!(
        b.probleme.iter().map(|x| x.to_string()).collect::<Vec<_>>(),
        ["Plugin-Zustand von Pro-L 2 auf ‚Master‘ fehlt – betrifft Version 1 und den aktuellen Stand"]
    );
    let _ = neue_id("x");
}

/// OSY-11: Loop eines Clips im Klartext der Versionen.
#[test]
fn klartext_loop() {
    let mut a = Projekt::neu("Loop", 120.0);
    a.spur_hinzufuegen("Bass", SpurArt::Midi).clip_hinzufuegen("Hook", 0.0, 4.0, ClipInhalt::Midi(MidiClip::default()));
    let mut b = a.clone();
    b.spuren[0].clips[0].laenge = 16.0;
    b.spuren[0].clips[0].schleife = Some(projektstand::modell::Schleife { laenge: 4.0, versatz: 0.0 });
    let t = texte(&vergleiche(&a, &b));
    assert!(t.iter().any(|x| x == "Clip ‚Hook‘ auf ‚Bass‘ wird wiederholt (Loop 1 Takt)"), "{t:?}");
    let mut c = b.clone();
    c.spuren[0].clips[0].schleife = Some(projektstand::modell::Schleife { laenge: 2.0, versatz: 0.0 });
    assert!(texte(&vergleiche(&b, &c)).iter().any(|x| x.contains("Loop") && x.contains("→")), "{:?}", texte(&vergleiche(&b, &c)));
    let mut d = c.clone();
    d.spuren[0].clips[0].schleife = None;
    assert!(texte(&vergleiche(&c, &d)).iter().any(|x| x == "Clip ‚Hook‘ auf ‚Bass‘ wird nicht mehr wiederholt"));
}
#[test]
fn sidechain_im_klartext() {
    use projektstand::modell::{Abgriff, SidechainQuelle};
    let a = grundprojekt();
    let drums = a.spur_nach_name("Drums").unwrap().id.clone();
    let mut b = a.clone();
    let serum = b.spur_nach_name_mut("Lead").unwrap().kanal.plugin_nach_name_mut("Serum 2").unwrap();
    serum.sidechain.push(SidechainQuelle { kanal: drums.clone(), abgriff: Abgriff::VorFader });
    assert_eq!(texte(&vergleiche(&a, &b)), ["Plugin ‚Serum 2‘ auf ‚Lead‘: Sidechain von ‚Drums‘ (vor dem Fader) hinzugefügt"]);
    assert_eq!(vergleiche(&a, &b)[0].art, Art::Neu);
    let mut c = b.clone();
    c.spur_nach_name_mut("Lead").unwrap().kanal.plugin_nach_name_mut("Serum 2").unwrap().sidechain[0].abgriff = Abgriff::NachFader;
    assert_eq!(texte(&vergleiche(&b, &c)), ["Plugin ‚Serum 2‘ auf ‚Lead‘: Sidechain von ‚Drums‘ jetzt nach dem Fader"]);
    assert_eq!(texte(&vergleiche(&c, &a)), ["Plugin ‚Serum 2‘ auf ‚Lead‘: Sidechain von ‚Drums‘ entfernt"]);
    assert_eq!(vergleiche(&c, &a)[0].art, Art::Geloescht);
}

/// OSY-88: Biegung der Blendenkurven im Klartext der Versionen.
#[test]
fn klartext_blendenkurve() {
    use projektstand::modell::AudioClip;
    let mut a = Projekt::neu("Kurve", 120.0);
    let mut x = AudioClip::neu(sample("drums.wav"));
    x.einblenden = 1.0;
    x.ausblenden = 1.0;
    a.spur_hinzufuegen("Drums", SpurArt::Audio).clip_hinzufuegen("Beat", 0.0, 8.0, ClipInhalt::Audio(x));
    let mut b = a.clone();
    if let ClipInhalt::Audio(x) = &mut b.spuren[0].clips[0].inhalt {
        x.einblenden_biegung = 0.5;
        x.ausblenden_biegung = -0.25;
    }
    assert_eq!(
        texte(&vergleiche(&a, &b)),
        ["Clip ‚Beat‘ auf ‚Drums‘: Kurve der Einblende gerade → bauchig 50 %", "Clip ‚Beat‘ auf ‚Drums‘: Kurve der Ausblende gerade → hohl 25 %"]
    );
    assert_eq!(texte(&vergleiche(&b, &a)), ["Clip ‚Beat‘ auf ‚Drums‘: Kurve der Einblende bauchig 50 % → gerade", "Clip ‚Beat‘ auf ‚Drums‘: Kurve der Ausblende hohl 25 % → gerade"]);
}

/// Flex Time (OSY-55) im Klartext: an/aus, Marker gesetzt, verschoben, entfernt.
#[test]
fn klartext_flex() {
    use projektstand::modell::{AudioClip, FlexMarker};
    let mut a = Projekt::neu("Flex", 120.0);
    a.spur_hinzufuegen("Drums", SpurArt::Audio).clip_hinzufuegen("Beat", 0.0, 8.0, ClipInhalt::Audio(AudioClip::neu(sample("drums.wav"))));
    fn audio(p: &mut Projekt) -> &mut AudioClip {
        match &mut p.spuren[0].clips[0].inhalt {
            ClipInhalt::Audio(a) => a,
            _ => unreachable!(),
        }
    }
    let mut b = a.clone();
    audio(&mut b).flex = true;
    assert_eq!(texte(&vergleiche(&a, &b)), ["Clip ‚Beat‘ auf ‚Drums‘: Flex an"]);
    let mut c = b.clone();
    let m = |q: f64, z: f64| FlexMarker { quelle_s: q, ziel_s: z };
    audio(&mut c).flex_marker = vec![m(0.5, 0.5), m(1.0, 1.0), m(1.5, 1.5)];
    assert_eq!(texte(&vergleiche(&b, &c)), ["Clip ‚Beat‘ auf ‚Drums‘: 3 Flex-Marker gesetzt"]);
    assert_eq!(vergleiche(&b, &c)[0].art, Art::Neu);
    let mut d = c.clone();
    audio(&mut d).flex_marker[1].ziel_s = 1.1;
    assert_eq!(texte(&vergleiche(&c, &d)), ["Clip ‚Beat‘ auf ‚Drums‘: 1 Flex-Marker verschoben"]);
    let mut e = d.clone();
    audio(&mut e).flex_marker.remove(0);
    audio(&mut e).flex = false;
    assert_eq!(texte(&vergleiche(&d, &e)), ["Clip ‚Beat‘ auf ‚Drums‘: Flex aus", "Clip ‚Beat‘ auf ‚Drums‘: 1 Flex-Marker entfernt"]);
}

/// MIDI-Regler (OSY-24) im Klartext: Regler neu, Punkte neu, geändert, gelöscht, Regler gelöscht.
#[test]
fn klartext_midi_regler() {
    use projektstand::modell::{MidiClip, ReglerArt, ReglerPunkt, ReglerSpur};
    let mut a = Projekt::neu("Regler", 120.0);
    a.spur_hinzufuegen("Lead", SpurArt::Midi).clip_hinzufuegen("Hook", 0.0, 8.0, ClipInhalt::Midi(MidiClip::default()));
    fn midi(p: &mut Projekt) -> &mut MidiClip {
        match &mut p.spuren[0].clips[0].inhalt {
            ClipInhalt::Midi(m) => m,
            _ => unreachable!(),
        }
    }
    let bahn = |art: ReglerArt, kanal: u8, punkte: &[(f64, u16)]| ReglerSpur { art, kanal, punkte: punkte.iter().map(|&(zeit, wert)| ReglerPunkt { zeit, wert }).collect() };
    let mut b = a.clone();
    midi(&mut b).regler = vec![bahn(ReglerArt::Pitchbend, 0, &[(0.0, 8192), (1.0, 12000), (2.0, 8192)]), bahn(ReglerArt::SUSTAIN, 0, &[(0.5, 127)])];
    assert_eq!(texte(&vergleiche(&a, &b)), ["Pitchbend neu in ‚Hook‘ (Lead): 3 Punkte", "Sustain neu in ‚Hook‘ (Lead): 1 Punkt"]);
    assert_eq!(vergleiche(&a, &b)[0].art, Art::Neu);
    assert!(vergleiche(&b, &b).is_empty());
    // ein Punkt verschoben, zwei dazu
    let mut c = b.clone();
    midi(&mut c).regler[0].punkte[1].wert = 16383;
    midi(&mut c).regler[0].punkte.push(ReglerPunkt { zeit: 3.0, wert: 0 });
    midi(&mut c).regler[0].punkte.push(ReglerPunkt { zeit: 4.0, wert: 8192 });
    assert_eq!(texte(&vergleiche(&b, &c)), ["Pitchbend: 2 Punkte neu und 1 geändert in ‚Hook‘ (Lead)"]);
    // Pedal weg, Modulation auf Kanal 2 und CC 20 dazu, ein Pitchbend-Punkt gelöscht
    let mut d = c.clone();
    midi(&mut d).regler.remove(1);
    midi(&mut d).regler[0].punkte.pop();
    midi(&mut d).regler.push(bahn(ReglerArt::MODULATION, 1, &[(0.0, 64)]));
    midi(&mut d).regler.push(bahn(ReglerArt::Cc(20), 0, &[(0.0, 1), (1.0, 2)]));
    assert_eq!(
        texte(&vergleiche(&c, &d)),
        ["Pitchbend: 1 Punkt gelöscht in ‚Hook‘ (Lead)", "Modulation (Kanal 2) neu in ‚Hook‘ (Lead): 1 Punkt", "CC 20 neu in ‚Hook‘ (Lead): 2 Punkte", "Sustain gelöscht in ‚Hook‘ (Lead)"]
    );
    assert_eq!(vergleiche(&c, &d).last().unwrap().art, Art::Geloescht);
    // rückwärts gelesen: Regler gelöscht
    assert_eq!(texte(&vergleiche(&b, &a)), ["Pitchbend gelöscht in ‚Hook‘ (Lead)", "Sustain gelöscht in ‚Hook‘ (Lead)"]);
}

/// OSY-21: Änderungen an der Automation erscheinen verständlich.
#[test]
fn automation_im_klartext() {
    use projektstand::modell::{AutomationsModus, AutomationsZiel, Kurvenform, Punkt};
    let a = grundprojekt();
    let mut b = a.clone();
    let lead = b.spur_nach_name_mut("Lead").unwrap();
    let serum = lead.kanal.plugin_nach_name_mut("Serum 2").unwrap();
    let serum_id = serum.id.clone();
    let (param_id, param_name) = serum.parameter.first().map(|p| (p.id, p.name.clone())).expect("Serum hat Parameter im Grundprojekt");
    let send = lead.kanal.sends.first().map(|s| (s.id.clone(), s.ziel.clone()));
    let au = &mut lead.kanal.automation;
    au.kurve_oder_neu(&AutomationsZiel::Lautstaerke).punkte = vec![Punkt::neu(0.0, 0.5), Punkt::neu(4.0, 0.8)];
    au.kurve_oder_neu(&AutomationsZiel::Parameter { plugin: serum_id.clone(), param: param_id });
    let t = texte(&vergleiche(&a, &b));
    assert_eq!(t, ["Automation Lautstärke auf ‚Lead‘ neu (2 Punkte)".to_string(), format!("Automation ‚Serum 2‘ › {param_name} auf ‚Lead‘: Unterspur angelegt")]);
    assert!(vergleiche(&a, &b).iter().all(|x| x.art == Art::Neu));
    // Punkte dazu, Form geändert, Modus, Master
    let mut c = b.clone();
    let au = &mut c.spur_nach_name_mut("Lead").unwrap().kanal.automation;
    au.modus = AutomationsModus::Touch;
    au.kurven[0].punkte.push(Punkt::neu(8.0, 0.2));
    au.kurven[1].punkte = vec![Punkt { schlag: 0.0, wert: 0.1, form: Kurvenform::Sprung }];
    c.master.automation.kurve_oder_neu(&AutomationsZiel::Pan).punkte = vec![Punkt::neu(0.0, 0.5)];
    assert_eq!(
        texte(&vergleiche(&b, &c)),
        [
            "Automation auf ‚Lead‘: Modus Read → Touch".to_string(),
            "Automation Lautstärke auf ‚Lead‘ geändert (3 Punkte statt 2)".to_string(),
            format!("Automation ‚Serum 2‘ › {param_name} auf ‚Lead‘ geändert (1 Punkt gezeichnet)"),
            "Automation Pan auf dem Master neu (1 Punkt)".to_string(),
        ]
    );
    // ein Punkt verschoben: gleiche Zahl
    let mut d = c.clone();
    d.spur_nach_name_mut("Lead").unwrap().kanal.automation.kurven[0].punkte[1].wert = 0.4;
    assert_eq!(texte(&vergleiche(&c, &d)), ["Automation Lautstärke auf ‚Lead‘ geändert (3 Punkte)"]);
    // Send-Kurve und Löschen
    if let Some((send_id, ziel)) = send {
        let bus = a.bus(&ziel).unwrap().name.clone();
        let mut e = d.clone();
        e.spur_nach_name_mut("Lead").unwrap().kanal.automation.kurve_oder_neu(&AutomationsZiel::Send { send: send_id }).punkte = vec![Punkt::neu(0.0, 0.3)];
        assert_eq!(texte(&vergleiche(&d, &e)), [format!("Automation Send → ‚{bus}‘ auf ‚Lead‘ neu (1 Punkt)")]);
    }
    let mut f = d.clone();
    f.spur_nach_name_mut("Lead").unwrap().kanal.automation.kurven.remove(0);
    let v = vergleiche(&d, &f);
    assert_eq!(texte(&v), ["Automation Lautstärke auf ‚Lead‘ gelöscht"]);
    assert_eq!(v[0].art, Art::Geloescht);
    // Reihenfolge der Unterspuren
    let mut g = d.clone();
    g.spur_nach_name_mut("Lead").unwrap().kanal.automation.kurven.swap(0, 1);
    assert_eq!(texte(&vergleiche(&d, &g)), ["Automation auf ‚Lead‘: Reihenfolge der Unterspuren geändert"]);
}

/// Tempo- und Taktartwechsel (OSY-23) im Klartext: neu, geändert, verschoben, entfernt,
/// Rampe; Positionen nach einem Taktartwechsel stimmen.
#[test]
fn klartext_tempo_und_taktart() {
    use projektstand::modell::{Taktwechsel, TempoPunkt};
    let tp = |schlag: f64, bpm: f64, rampe: bool| TempoPunkt { schlag, bpm, rampe };
    let a = Projekt::neu("Tempo", 120.0);
    // ohne Wechsel: wie bisher
    let mut b = a.clone();
    b.tempo = 128.0;
    b.taktart = Taktart { zaehler: 3, nenner: 4 };
    assert_eq!(texte(&vergleiche(&a, &b)), ["Tempo 120 → 128", "Taktart 4/4 → 3/4"]);
    // Tempopunkte neu
    let mut b = a.clone();
    b.tempo_punkte = vec![tp(32.0, 140.0, false), tp(48.0, 100.0, true)];
    let v = vergleiche(&a, &b);
    assert_eq!(texte(&v), ["Tempowechsel bei Takt 9 neu: 140 BPM", "Tempo-Rampe bei Takt 13 neu: auf 100 BPM"]);
    assert!(v.iter().all(|x| x.art == Art::Neu));
    // geändert, als Sprung statt Rampe, verschoben, entfernt
    let mut c = b.clone();
    c.tempo = 118.0;
    c.tempo_punkte[0].bpm = 150.5;
    c.tempo_punkte[1].rampe = false;
    assert_eq!(
        texte(&vergleiche(&b, &c)),
        ["Tempo am Songanfang 120 → 118", "Tempowechsel bei Takt 9: 140 → 150,5 BPM", "Tempowechsel bei Takt 13: jetzt als Sprung"]
    );
    let mut d = c.clone();
    d.tempo_punkte[0].schlag = 38.0;
    assert_eq!(texte(&vergleiche(&c, &d)), ["Tempowechsel (150,5 BPM) verschoben: Takt 9 → Takt 10, Schlag 3"]);
    let mut e = d.clone();
    e.tempo_punkte.remove(1);
    let v = vergleiche(&d, &e);
    assert_eq!(texte(&v), ["Tempowechsel bei Takt 13 entfernt (100 BPM)"]);
    assert_eq!(v[0].art, Art::Geloescht);
    // Taktartwechsel: neu, geändert, verschoben, entfernt
    let mut f = a.clone();
    f.taktwechsel = vec![Taktwechsel { takt: 5, zaehler: 7, nenner: 8 }];
    assert_eq!(texte(&vergleiche(&a, &f)), ["Taktart ab Takt 5 neu: 7/8"]);
    let mut g = f.clone();
    g.taktwechsel[0].zaehler = 6;
    g.taktart = Taktart { zaehler: 3, nenner: 4 };
    assert_eq!(texte(&vergleiche(&f, &g)), ["Taktart am Songanfang 4/4 → 3/4", "Taktart ab Takt 5: 7/8 → 6/8"]);
    let mut h = g.clone();
    h.taktwechsel[0].takt = 9;
    assert_eq!(texte(&vergleiche(&g, &h)), ["Taktartwechsel auf 6/8 verschoben: Takt 5 → 9"]);
    let mut i = h.clone();
    i.taktwechsel.clear();
    assert_eq!(texte(&vergleiche(&h, &i)), ["Taktartwechsel bei Takt 9 entfernt (6/8)"]);
    // Positionen rechnen über die Karte: Marker hinter einem 7/8-Takt
    let mut j = f.clone();
    j.marker.push(Marker { id: "m".into(), name: "Break".into(), position: 19.5 });
    assert_eq!(texte(&vergleiche(&f, &j)), ["Marker ‚Break‘ neu (Takt 6)"], "4 Takte 4/4, dann 7/8: Takt 6 beginnt bei Schlag 19,5");
    // gleiche Projekte: nichts
    assert!(vergleiche(&b, &b).is_empty());
}

/// Varispeed (OSY-22) im Klartext: an, Wert, Modus, aus.
#[test]
fn klartext_varispeed() {
    use projektstand::modell::{Varispeed, VarispeedAnzeige, VarispeedModus};
    let a = Projekt::neu("V", 120.0);
    let mut b = a.clone();
    b.varispeed = Varispeed { an: true, modus: VarispeedModus::Band, prozent: -6.0, ..Default::default() };
    assert_eq!(texte(&vergleiche(&a, &b)), ["Varispeed an: −6 % (Varispeed (Geschwindigkeit und Tonhöhe))"]);
    let mut c = b.clone();
    c.varispeed.prozent = 12.5;
    c.varispeed.modus = VarispeedModus::NurGeschwindigkeit;
    assert_eq!(texte(&vergleiche(&b, &c)), ["Varispeed −6 % → +12,5 %", "Varispeed-Modus: Varispeed (Geschwindigkeit und Tonhöhe) → Nur Geschwindigkeit"]);
    let mut d = c.clone();
    d.varispeed.an = false;
    d.varispeed.anzeige = VarispeedAnzeige::Tempo;
    assert_eq!(texte(&vergleiche(&c, &d)), ["Varispeed aus", "Varispeed-Anzeige: Prozent → Tempo"]);
    assert!(vergleiche(&d, &d).is_empty());
}

/// Multiset-Vergleich für Noten und MIDI-Regler: `-0.0 == +0.0`, `NaN != NaN`, Duplikate,
/// reine Umordnung und große Clips mit vielen Spuren/Clips.
#[test]
fn noten_und_regler_multiset_randfaelle() {
    use projektstand::modell::{ReglerArt, ReglerPunkt, ReglerSpur};
    let mut a = Projekt::neu("Rand", 120.0);
    let spur = a.spur_hinzufuegen("Piano", SpurArt::Midi);
    let mut noten = Vec::new();
    for i in 0..200 {
        noten.push(note(48 + (i % 24) as u8, i as f64 * 0.25));
    }
    // Identische Duplikate + +0.0
    noten.push(note(60, 0.0));
    noten.push(note(60, 0.0));
    let mut punkte = Vec::new();
    for i in 0..100 {
        punkte.push(ReglerPunkt { zeit: i as f64 * 0.5, wert: (i % 128) as u16 });
    }
    punkte.push(ReglerPunkt { zeit: 0.0, wert: 64 });
    punkte.push(ReglerPunkt { zeit: 0.0, wert: 64 });
    spur.clip_hinzufuegen(
        "Take",
        0.0,
        64.0,
        ClipInhalt::Midi(MidiClip {
            noten,
            regler: vec![ReglerSpur { art: ReglerArt::MODULATION, kanal: 0, punkte }],
            skala: None,
        }),
    );

    // 1a. `-0.0` statt `+0.0` in gleicher Reihenfolge: semantisch gleich -> keine Änderungen
    let mut b_null = a.clone();
    if let ClipInhalt::Midi(m) = &mut b_null.spuren[0].clips[0].inhalt {
        for n in &mut m.noten {
            if n.start == 0.0 {
                n.start = -0.0;
            }
        }
        for p in &mut m.regler[0].punkte {
            if p.zeit == 0.0 {
                p.zeit = -0.0;
            }
        }
    }
    assert_eq!(texte(&vergleiche(&a, &b_null)), Vec::<String>::new(), "-0.0 ist gleich +0.0");

    // 1b. Reine Umordnung + `-0.0` statt `+0.0`: Noten-/Regler-Menge unverändert
    // (Vollständigkeits-Fallback meldet nur „Einstellungen geändert“, aber 0 Noten-/Regler-Änderungen)
    let mut b = b_null.clone();
    if let ClipInhalt::Midi(m) = &mut b.spuren[0].clips[0].inhalt {
        m.noten.reverse();
        m.regler[0].punkte.reverse();
    }
    assert_eq!(
        texte(&vergleiche(&a, &b)),
        ["Clip ‚Take‘ auf ‚Piano‘: Einstellungen geändert"],
        "reine Umordnung darf keine Noten- oder Regler-Änderung zählen"
    );

    // 2. Duplikate gezählt: eines von zwei Duplikaten ändern + 2 neue + 1 gelöscht
    let mut c = b.clone();
    if let ClipInhalt::Midi(m) = &mut c.spuren[0].clips[0].inhalt {
        // Das letzte Element (vorher erstes Duplikat bei 0.0) auf andere Tonhöhe setzen -> 1 geändert
        m.noten[0].tonhoehe = 77;
        // 2 neue hinzufügen, 1 löschen -> netto +1 neu, +1 geändert (insgesamt 1 neu, 2 geändert)
        m.noten.pop();
        m.noten.push(note(90, 99.0));
        m.noten.push(note(91, 100.0));
        // Regler: 1 Duplikat geändert + 1 gelöscht
        m.regler[0].punkte[0].wert = 127;
        m.regler[0].punkte.pop();
    }
    assert_eq!(
        texte(&vergleiche(&a, &c)),
        [
            "1 Note neu und 2 geändert in ‚Take‘ (Piano)",
            "Modulation: 1 Punkt geändert und 1 gelöscht in ‚Take‘ (Piano)",
        ]
    );

    // 3. NaN-Semantik (gemäß PartialEq: NaN != NaN -> bleibt als geändert sichtbar)
    let mut d1 = Projekt::neu("NaN", 120.0);
    d1.spur_hinzufuegen("S", SpurArt::Midi).clip_hinzufuegen(
        "C",
        0.0,
        4.0,
        ClipInhalt::Midi(MidiClip {
            noten: vec![note(60, f64::NAN)],
            regler: vec![ReglerSpur {
                art: ReglerArt::SUSTAIN,
                kanal: 0,
                punkte: vec![ReglerPunkt { zeit: f64::NAN, wert: 127 }],
            }],
            skala: None,
        }),
    );
    let d2 = d1.clone();
    assert_eq!(
        texte(&vergleiche(&d1, &d2)),
        ["1 Note geändert in ‚C‘ (S)", "Sustain: 1 Punkt geändert in ‚C‘ (S)"]
    );
}
