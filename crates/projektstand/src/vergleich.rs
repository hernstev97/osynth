//! Vergleich zweier Projektstände in Klartext.
//!
//! Spuren, Busse, Clips, Sends, Marker und Plugins werden über ihre stabile ID einander
//! zugeordnet, Parameter über ihre Parameter-ID, Makros über ihren Namen, Noten als Menge.
//! Jede Änderung hat eine deutsche Textform (`Display`) und einen [`Bereich`], nach dem die
//! Oberfläche gruppieren kann.
//!
//! Reihenfolge: Projekt (Titel, Tempo, Taktart, Tonart, Loop, Metronom, Marker) → Spuren in
//! der neuen Reihenfolge → gelöschte Spuren → Spur-Reihenfolge → Busse → Master.
//!
//! Vollständig: Unterscheiden sich zwei Stände, ist die Liste nie leer. Was keinen eigenen
//! Text hat (z. B. der Hersteller eines Plugins), erscheint als „Einstellungen geändert“.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::hash::Hash;

use osynth_modell::{
    AudioClip, Ausgang, Bus, Clip, ClipInhalt, Eingang, Kanal, Marker, MidiClip, Note, Parameter,
    Plugin, PluginFormat, Projekt, Send, Spur, SpurArt, Zeitkarte,
};

use crate::text::{db, halbtoene, laengen, pan, takt, takte, vorzeichen, zahl, zahl_kurz};

mod eigen;
mod automation;

/// Wozu eine Änderung gehört.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Bereich {
    Projekt,
    Spur { id: String, name: String },
    Bus { id: String, name: String },
    Master,
}

/// Grobe Art, z. B. für ein Symbol in der Liste.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Art {
    Neu,
    Geloescht,
    Geaendert,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Aenderung {
    pub bereich: Bereich,
    pub art: Art,
    text: String,
}

impl Aenderung {
    pub fn text(&self) -> &str {
        &self.text
    }
}

impl fmt::Display for Aenderung {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

/// Mehrere Änderungen als Textblock („Keine Unterschiede“, wenn leer).
pub fn als_text(aenderungen: &[Aenderung]) -> String {
    if aenderungen.is_empty() {
        return "Keine Unterschiede".into();
    }
    aenderungen.iter().map(|a| format!("• {a}")).collect::<Vec<_>>().join("\n")
}

/// Kanonische Bit-Darstellung für `f64` gemäß `PartialEq` (`-0.0 == +0.0`, `NaN != NaN`).
#[inline]
pub(crate) fn f64_schluessel(x: f64) -> Option<u64> {
    if x.is_nan() {
        None
    } else if x == 0.0 {
        Some(0.0f64.to_bits())
    } else {
        Some(x.to_bits())
    }
}

/// Vergleicht zwei ungeordnete Multisets in O(|alt| + |neu|) mit exakter `PartialEq`-Semantik
/// (inkl. `-0.0 == +0.0` und `NaN != NaN`). Liefert `(dazu, geaendert, weg)`.
pub(crate) fn mengen_unterschied<T: PartialEq, K: Eq + Hash>(
    alt: &[T],
    neu: &[T],
    schluessel: impl Fn(&T) -> Option<K>,
) -> (usize, usize, usize) {
    let min_len = alt.len().min(neu.len());
    let mut p = 0usize;
    while p < min_len && alt[p] == neu[p] {
        p += 1;
    }
    let mut s = 0usize;
    let max_s = min_len - p;
    while s < max_s && alt[alt.len() - 1 - s] == neu[neu.len() - 1 - s] {
        s += 1;
    }
    let a_rest = &alt[p..alt.len() - s];
    let n_rest = &neu[p..neu.len() - s];

    let (dazu, weg) = if a_rest.is_empty() || n_rest.is_empty() {
        (n_rest.len(), a_rest.len())
    } else if a_rest.len() == n_rest.len() {
        // Gleiche Länge: identische Paare am selben Index (garantiert kein NaN) heben sich 1:1
        // auf – bei lokalen Bearbeitungen in großen Clips bleibt die HashMap winzig.
        let mut uebrig: HashMap<K, usize> = HashMap::new();
        let mut weg = 0usize;
        for (a, n) in a_rest.iter().zip(n_rest.iter()) {
            if a == n {
                continue;
            }
            weg += 1;
            if let Some(k) = schluessel(a) {
                *uebrig.entry(k).or_insert(0) += 1;
            }
        }
        let mut dazu = 0usize;
        if weg > 0 {
            for (a, n) in a_rest.iter().zip(n_rest.iter()) {
                if a == n {
                    continue;
                }
                match schluessel(n).and_then(|k| uebrig.get_mut(&k)) {
                    Some(c) if *c > 0 => {
                        *c -= 1;
                        weg -= 1;
                    }
                    _ => dazu += 1,
                }
            }
        }
        (dazu, weg)
    } else {
        let mut uebrig: HashMap<K, usize> = HashMap::with_capacity(a_rest.len());
        for x in a_rest {
            if let Some(k) = schluessel(x) {
                *uebrig.entry(k).or_insert(0) += 1;
            }
        }
        let mut weg = a_rest.len();
        let mut dazu = 0usize;
        for x in n_rest {
            match schluessel(x).and_then(|k| uebrig.get_mut(&k)) {
                Some(c) if *c > 0 => {
                    *c -= 1;
                    weg -= 1;
                }
                _ => dazu += 1,
            }
        }
        (dazu, weg)
    };

    let geaendert = dazu.min(weg);
    (dazu - geaendert, geaendert, weg - geaendert)
}

#[derive(Hash, PartialEq, Eq)]
struct NoteSchluessel {
    tonhoehe: u8,
    start: u64,
    laenge: u64,
    anschlag: u8,
    kanal: u8,
    stumm: bool,
}

impl NoteSchluessel {
    #[inline]
    fn von(n: &Note) -> Option<Self> {
        Some(NoteSchluessel {
            tonhoehe: n.tonhoehe,
            start: f64_schluessel(n.start)?,
            laenge: f64_schluessel(n.laenge)?,
            anschlag: n.anschlag,
            kanal: n.kanal,
            stumm: n.stumm,
        })
    }
}

/// Vergleicht zwei Projektstände. Leere Liste = keine Unterschiede.
pub fn vergleiche(alt: &Projekt, neu: &Projekt) -> Vec<Aenderung> {
    if alt == neu {
        return Vec::new();
    }
    let mut alt_spuren = HashMap::with_capacity(alt.spuren.len());
    for s in &alt.spuren {
        alt_spuren.entry(s.id.as_str()).or_insert(s);
    }
    let mut neu_spuren = HashMap::with_capacity(neu.spuren.len());
    for s in &neu.spuren {
        neu_spuren.entry(s.id.as_str()).or_insert(s);
    }
    let mut alt_busse = HashMap::with_capacity(alt.busse.len());
    for b in &alt.busse {
        alt_busse.entry(b.id.as_str()).or_insert(b);
    }
    let mut neu_busse = HashMap::with_capacity(neu.busse.len());
    for b in &neu.busse {
        neu_busse.entry(b.id.as_str()).or_insert(b);
    }
    let mut s = Sammler {
        alt_p: alt,
        neu_p: neu,
        karte: neu.zeitkarte(),
        alt_spuren,
        neu_spuren,
        alt_busse,
        neu_busse,
        alt_alle_clips: None,
        neu_alle_clips: None,
        liste: Vec::new(),
        bereich: Bereich::Projekt,
    };
    s.projekt();
    s.liste
}

/// Wie ein Kanal in Texten heißt.
struct Ort {
    /// „‚Drums‘“ / „Master“
    kurz: String,
    /// „auf ‚Drums‘“ / „auf dem Master“
    auf: String,
    /// „Spur ‚Drums‘“ / „Bus ‚Hall‘“ / „Master“
    bez: String,
}

impl Ort {
    fn spur(name: &str) -> Self {
        Ort { kurz: format!("‚{name}‘"), auf: format!("auf ‚{name}‘"), bez: format!("Spur ‚{name}‘") }
    }
    fn bus(name: &str) -> Self {
        Ort { kurz: format!("‚{name}‘"), auf: format!("auf ‚{name}‘"), bez: format!("Bus ‚{name}‘") }
    }
    fn master() -> Self {
        Ort { kurz: "Master".into(), auf: "auf dem Master".into(), bez: "Master".into() }
    }
}

struct Sammler<'a> {
    alt_p: &'a Projekt,
    neu_p: &'a Projekt,
    karte: Zeitkarte,
    alt_spuren: HashMap<&'a str, &'a Spur>,
    neu_spuren: HashMap<&'a str, &'a Spur>,
    alt_busse: HashMap<&'a str, &'a Bus>,
    neu_busse: HashMap<&'a str, &'a Bus>,
    alt_alle_clips: Option<HashMap<&'a str, (&'a str, &'a Clip)>>,
    neu_alle_clips: Option<HashSet<&'a str>>,
    liste: Vec<Aenderung>,
    bereich: Bereich,
}

/// Hat sich die Reihenfolge der gemeinsamen Einträge geändert? (O(n))
fn reihenfolge_anders<'a>(alt: impl Iterator<Item = &'a String>, neu: impl Iterator<Item = &'a String>) -> bool {
    let alt: Vec<&str> = alt.map(String::as_str).collect();
    let neu: Vec<&str> = neu.map(String::as_str).collect();
    if alt.len() <= 1 || neu.len() <= 1 {
        return false;
    }
    let neu_set: HashSet<&str> = neu.iter().copied().collect();
    let alt_set: HashSet<&str> = alt.iter().copied().collect();
    let mut alt_gemeinsam = alt.into_iter().filter(|x| neu_set.contains(x));
    let mut neu_gemeinsam = neu.into_iter().filter(|x| alt_set.contains(x));
    loop {
        match (alt_gemeinsam.next(), neu_gemeinsam.next()) {
            (Some(a), Some(b)) if a == b => continue,
            (None, None) => return false,
            _ => return true,
        }
    }
}

/// Indizes einer längsten streng steigenden Teilfolge (O(n²), n = Spuren).
fn laengste_steigende_folge(v: &[usize]) -> Vec<usize> {
    let n = v.len();
    let mut laenge = vec![1usize; n];
    let mut vor = vec![usize::MAX; n];
    for i in 0..n {
        for j in 0..i {
            if v[j] < v[i] && laenge[j] + 1 > laenge[i] {
                laenge[i] = laenge[j] + 1;
                vor[i] = j;
            }
        }
    }
    let Some(mut i) = (0..n).max_by_key(|&i| (laenge[i], std::cmp::Reverse(i))) else {
        return Vec::new();
    };
    let mut folge = vec![i];
    while vor[i] != usize::MAX {
        i = vor[i];
        folge.push(i);
    }
    folge
}

fn schlaege(x: f64) -> String {
    if (x - 1.0).abs() < 1e-9 { "1 Schlag".into() } else { format!("{} Schläge", zahl_kurz(x)) }
}

/// Biegung einer Blende (OSY-88): „gerade“, „bauchig 50 %“, „hohl 25 %“.
fn blendenkurve(biegung: f64) -> String {
    let prozent = (biegung.abs() * 100.0).round();
    if prozent == 0.0 || !biegung.is_finite() {
        "gerade".into()
    } else {
        format!("{} {prozent} %", if biegung > 0.0 { "bauchig" } else { "hohl" })
    }
}

fn format_name(f: PluginFormat) -> &'static str {
    match f {
        PluginFormat::Clap => "CLAP",
        PluginFormat::Vst3 => "VST3",
        PluginFormat::Eigen => "OSYNTH",
    }
}

fn eingang_text(e: &Eingang) -> String {
    match e {
        Eingang::Standard => "Standard".into(),
        Eingang::Audio { erster, stereo: true } => format!("Eingang {}–{}", erster + 1, erster + 2),
        Eingang::Audio { erster, stereo: false } => format!("Eingang {} (mono)", erster + 1),
        Eingang::Midi { port, kanal: Some(k) } => format!("MIDI ‚{port}‘, Kanal {k}"),
        Eingang::Midi { port, kanal: None } => format!("MIDI ‚{port}‘"),
    }
}

fn einzaehler(n: u8) -> String {
    match n {
        0 => "aus".into(),
        1 => "1 Takt".into(),
        n => format!("{n} Takte"),
    }
}

impl<'a> Sammler<'a> {
    fn push(&mut self, art: Art, text: String) {
        self.liste.push(Aenderung { bereich: self.bereich.clone(), art, text });
    }
    fn geaendert(&mut self, text: String) {
        self.push(Art::Geaendert, text);
    }
    fn neu(&mut self, text: String) {
        self.push(Art::Neu, text);
    }
    fn geloescht(&mut self, text: String) {
        self.push(Art::Geloescht, text);
    }
    /// Name eines Busses (für Ausgänge und Sends); gelöschte Busse aus dem alten Stand.
    pub(super) fn busname(&self, id: &str) -> String {
        self.neu_busse
            .get(id)
            .or_else(|| self.alt_busse.get(id))
            .map(|b| format!("‚{}‘", b.name))
            .unwrap_or_else(|| "einen unbekannten Bus".into())
    }

    /// Name einer Spur oder eines Busses (Sidechain-Quellen); Gelöschtes aus dem alten Stand.
    fn kanalname(&self, id: &str) -> String {
        self.neu_spuren
            .get(id)
            .map(|s| s.name.as_str())
            .or_else(|| self.neu_busse.get(id).map(|b| b.name.as_str()))
            .or_else(|| self.alt_spuren.get(id).map(|s| s.name.as_str()))
            .or_else(|| self.alt_busse.get(id).map(|b| b.name.as_str()))
            .map(|n| format!("‚{n}‘"))
            .unwrap_or_else(|| "eine unbekannte Quelle".into())
    }

    fn ausgang_text(&self, a: &Ausgang) -> String {
        match a {
            Ausgang::Master => "Master".into(),
            Ausgang::Bus(id) => self.busname(id),
        }
    }

    fn loop_text(&self, start: f64, ende: f64) -> String {
        takte(start, ende, &self.karte, " bis ")
    }

    fn alt_clip_woanders(&mut self, clip_id: &str) -> Option<(&'a str, &'a Clip)> {
        let alt_p = self.alt_p;
        let karte = self.alt_alle_clips.get_or_insert_with(|| {
            let cap: usize = alt_p.spuren.iter().map(|s| s.clips.len()).sum();
            let mut m = HashMap::with_capacity(cap);
            for s in &alt_p.spuren {
                for c in &s.clips {
                    m.entry(c.id.as_str()).or_insert((s.name.as_str(), c));
                }
            }
            m
        });
        karte.get(clip_id).copied()
    }

    fn neu_clip_vorhanden(&mut self, clip_id: &str) -> bool {
        let neu_p = self.neu_p;
        let menge = self.neu_alle_clips.get_or_insert_with(|| {
            let cap: usize = neu_p.spuren.iter().map(|s| s.clips.len()).sum();
            let mut m = HashSet::with_capacity(cap);
            for s in &neu_p.spuren {
                for c in &s.clips {
                    m.insert(c.id.as_str());
                }
            }
            m
        });
        menge.contains(clip_id)
    }

    // ---------------------------------------------------------------- Projekt

    fn projekt(&mut self) {
        let (alt, neu) = (self.alt_p, self.neu_p);
        if alt.titel != neu.titel {
            self.geaendert(format!("Projekttitel ‚{}‘ → ‚{}‘", alt.titel, neu.titel));
        }
        // mit Tempo- oder Taktartwechseln im Song heißt der erste Wert „am Songanfang“ (OSY-23)
        let wo = |wechsel: bool| if wechsel { " am Songanfang" } else { "" };
        if alt.tempo != neu.tempo {
            let ort = wo(!alt.tempo_punkte.is_empty() || !neu.tempo_punkte.is_empty());
            self.geaendert(format!("Tempo{ort} {} → {}", zahl_kurz(alt.tempo), zahl_kurz(neu.tempo)));
        }
        if alt.taktart != neu.taktart {
            let ort = wo(!alt.taktwechsel.is_empty() || !neu.taktwechsel.is_empty());
            self.geaendert(format!(
                "Taktart{ort} {}/{} → {}/{}",
                alt.taktart.zaehler, alt.taktart.nenner, neu.taktart.zaehler, neu.taktart.nenner
            ));
        }
        for (art, text) in crate::tempo_text::vergleichen(alt, neu) {
            self.push(art, text);
        }
        match (&alt.tonart, &neu.tonart) {
            (Some(a), Some(b)) if a != b => self.geaendert(format!("Tonart {a} → {b}")),
            (None, Some(b)) => self.geaendert(format!("Tonart {b} festgelegt")),
            (Some(_), None) => self.geaendert("Tonart entfernt".into()),
            _ => {}
        }
        let (la, ln) = (alt.loop_bereich, neu.loop_bereich);
        let bereich_anders = la.start != ln.start || la.ende != ln.ende;
        if la.an != ln.an {
            if ln.an {
                self.geaendert(format!("Loop an: {}", self.loop_text(ln.start, ln.ende)));
            } else {
                self.geaendert("Loop aus".into());
            }
        }
        if bereich_anders && !(la.an != ln.an && ln.an) {
            self.geaendert(format!(
                "Loop-Bereich {} → {}",
                self.loop_text(la.start, la.ende),
                self.loop_text(ln.start, ln.ende)
            ));
        }
        let (ma, mn) = (alt.metronom, neu.metronom);
        if ma.an != mn.an {
            self.geaendert(if mn.an { "Metronom an".into() } else { "Metronom aus".into() });
        }
        if ma.pegel_db != mn.pegel_db {
            self.geaendert(format!("Metronom-Lautstärke {} → {}", db(ma.pegel_db), db(mn.pegel_db)));
        }
        if ma.einzaehler_takte != mn.einzaehler_takte {
            self.geaendert(format!(
                "Einzähler {} → {}",
                einzaehler(ma.einzaehler_takte),
                einzaehler(mn.einzaehler_takte)
            ));
        }
        self.marker(&alt.marker, &neu.marker);
        // OSY-26: Muster des Step-Sequencers
        for (art, text) in crate::vergleich_muster::muster(alt, neu) {
            self.push(art, text);
        }

        for spur in &neu.spuren {
            self.bereich = Bereich::Spur { id: spur.id.clone(), name: spur.name.clone() };
            match self.alt_spuren.get(spur.id.as_str()).copied() {
                None => self.neu(format!("Spur ‚{}‘ neu", spur.name)),
                Some(vorher) => self.spur(vorher, spur),
            }
        }
        for spur in &alt.spuren {
            if !self.neu_spuren.contains_key(spur.id.as_str()) {
                self.bereich = Bereich::Spur { id: spur.id.clone(), name: spur.name.clone() };
                self.geloescht(format!("Spur ‚{}‘ gelöscht", spur.name));
            }
        }
        self.spur_reihenfolge();

        for bus in &neu.busse {
            self.bereich = Bereich::Bus { id: bus.id.clone(), name: bus.name.clone() };
            match self.alt_busse.get(bus.id.as_str()).copied() {
                None => self.neu(format!("Bus ‚{}‘ neu", bus.name)),
                Some(vorher) => {
                    if vorher == bus {
                        continue;
                    }
                    let anfang = self.liste.len();
                    if vorher.name != bus.name {
                        self.geaendert(format!("Bus ‚{}‘ umbenannt in ‚{}‘", vorher.name, bus.name));
                    }
                    if vorher.farbe != bus.farbe {
                        self.geaendert(format!("Farbe des Busses ‚{}‘ geändert", bus.name));
                    }
                    self.kanal(&Ort::bus(&bus.name), &vorher.kanal, &bus.kanal, true);
                    if vorher != bus && self.liste.len() == anfang {
                        self.geaendert(format!("Bus ‚{}‘: Einstellungen geändert", bus.name));
                    }
                }
            }
        }
        for bus in &alt.busse {
            if !self.neu_busse.contains_key(bus.id.as_str()) {
                self.bereich = Bereich::Bus { id: bus.id.clone(), name: bus.name.clone() };
                self.geloescht(format!("Bus ‚{}‘ gelöscht", bus.name));
            }
        }
        self.bereich = Bereich::Projekt;
        if reihenfolge_anders(alt.busse.iter().map(|b| &b.id), neu.busse.iter().map(|b| &b.id)) {
            self.geaendert("Reihenfolge der Busse geändert".into());
        }

        self.bereich = Bereich::Master;
        self.kanal(&Ort::master(), &alt.master, &neu.master, false);

        self.bereich = Bereich::Projekt;
        if self.liste.is_empty() && alt != neu {
            // z. B. nur das Format angehoben – kein Unterschied für Musik
            let mut a = alt.clone();
            a.format = neu.format;
            if a != *neu {
                self.geaendert("Projekt: Einstellungen geändert".into());
            }
        }
    }

    /// Welche Spuren sind gewandert? Die längste Folge, deren Reihenfolge gleich blieb,
    /// gilt als „stehen geblieben“, der Rest als verschoben. Bis zu drei verschobene
    /// Spuren werden einzeln genannt („Spur ‚Pad‘ nach oben verschoben“).
    fn spur_reihenfolge(&mut self) {
        let (alt, neu) = (self.alt_p, self.neu_p);
        let gemeinsam: Vec<&Spur> = neu
            .spuren
            .iter()
            .filter(|s| self.alt_spuren.contains_key(s.id.as_str()))
            .collect();
        if gemeinsam.len() <= 1 {
            return;
        }
        let mut alt_rang: HashMap<&str, usize> = HashMap::with_capacity(gemeinsam.len());
        let mut idx = 0usize;
        for a in &alt.spuren {
            if self.neu_spuren.contains_key(a.id.as_str()) {
                alt_rang.entry(a.id.as_str()).or_insert(idx);
                idx += 1;
            }
        }
        // Rang im alten Stand, in neuer Reihenfolge
        let rang: Vec<usize> = gemeinsam
            .iter()
            .map(|s| alt_rang.get(s.id.as_str()).copied().unwrap_or(0))
            .collect();
        // Schnellpfad: unveränderte Reihenfolge
        if rang.windows(2).all(|w| w[0] < w[1]) {
            return;
        }
        let bleibt = laengste_steigende_folge(&rang);
        let mut bleibt_maske = vec![false; rang.len()];
        for i in bleibt {
            bleibt_maske[i] = true;
        }
        let verschoben: Vec<usize> = (0..rang.len()).filter(|&i| !bleibt_maske[i]).collect();
        if verschoben.is_empty() {
            return;
        }
        if verschoben.len() > 3 {
            self.bereich = Bereich::Projekt;
            self.geaendert("Reihenfolge der Spuren geändert".into());
            return;
        }
        for i in verschoben {
            let spur = gemeinsam[i];
            self.bereich = Bereich::Spur { id: spur.id.clone(), name: spur.name.clone() };
            let richtung = if i < rang[i] { "nach oben" } else { "nach unten" };
            self.geaendert(format!("Spur ‚{}‘ {richtung} verschoben", spur.name));
        }
        self.bereich = Bereich::Projekt;
    }

    fn marker(&mut self, alt: &[Marker], neu: &[Marker]) {
        if alt == neu {
            return;
        }
        let mut alt_map: HashMap<&str, &Marker> = HashMap::with_capacity(alt.len());
        for m in alt {
            alt_map.entry(m.id.as_str()).or_insert(m);
        }
        let neu_ids: HashSet<&str> = neu.iter().map(|m| m.id.as_str()).collect();
        for m in neu {
            match alt_map.get(m.id.as_str()).copied() {
                None => self.neu(format!("Marker ‚{}‘ neu ({})", m.name, takt(m.position, &self.karte))),
                Some(v) => {
                    if v.name != m.name {
                        self.geaendert(format!("Marker ‚{}‘ umbenannt in ‚{}‘", v.name, m.name));
                    }
                    if v.position != m.position {
                        self.geaendert(format!(
                            "Marker ‚{}‘ verschoben: {}",
                            m.name,
                            takte(v.position, m.position, &self.karte, " → ")
                        ));
                    }
                }
            }
        }
        for m in alt {
            if !neu_ids.contains(m.id.as_str()) {
                self.geloescht(format!("Marker ‚{}‘ gelöscht", m.name));
            }
        }
    }

    // ---------------------------------------------------------------- Spur

    fn spur(&mut self, alt: &Spur, neu: &Spur) {
        if alt == neu {
            return;
        }
        let anfang = self.liste.len();
        let name = neu.name.as_str();
        if alt.name != neu.name {
            self.geaendert(format!("Spur ‚{}‘ umbenannt in ‚{}‘", alt.name, neu.name));
        }
        if alt.art != neu.art {
            let art = match neu.art {
                SpurArt::Audio => "Audiospur",
                SpurArt::Midi => "MIDI-Spur",
            };
            self.geaendert(format!("Spur ‚{name}‘ ist jetzt eine {art}"));
        }
        if alt.farbe != neu.farbe {
            self.geaendert(format!("Farbe der Spur ‚{name}‘ geändert"));
        }
        if alt.aufnahme != neu.aufnahme {
            self.geaendert(if neu.aufnahme {
                format!("Spur ‚{name}‘ aufnahmebereit")
            } else {
                format!("Spur ‚{name}‘ nicht mehr aufnahmebereit")
            });
        }
        if alt.eingang != neu.eingang {
            self.geaendert(format!(
                "Eingang der Spur ‚{name}‘: {} → {}",
                eingang_text(&alt.eingang),
                eingang_text(&neu.eingang)
            ));
        }
        self.kanal(&Ort::spur(name), &alt.kanal, &neu.kanal, true);
        // OSY-26: eingebautes Drum-Kit
        for (art, text) in crate::vergleich_muster::kit(name, alt.drumkit.as_ref(), neu.drumkit.as_ref()) {
            self.push(art, text);
        }

        // Clips (O(C) über HashMap statt O(C²))
        let mut weggezogen = false;
        if alt.clips != neu.clips {
            let mut alt_clips: HashMap<&str, &Clip> = HashMap::with_capacity(alt.clips.len());
            for c in &alt.clips {
                alt_clips.entry(c.id.as_str()).or_insert(c);
            }
            let neu_clips: HashSet<&str> = neu.clips.iter().map(|c| c.id.as_str()).collect();
            for c in &neu.clips {
                if let Some(v) = alt_clips.get(c.id.as_str()).copied() {
                    self.clip(name, v, c);
                    continue;
                }
                // von einer anderen Spur herübergezogen?
                match self.alt_clip_woanders(c.id.as_str()) {
                    Some((von, v)) => {
                        self.geaendert(format!("Clip ‚{}‘ von ‚{von}‘ nach ‚{name}‘ verschoben", v.name));
                        self.clip(name, v, c);
                    }
                    None => self.neu(format!("Clip ‚{}‘ auf ‚{name}‘ neu", c.name)),
                }
            }
            for c in &alt.clips {
                if neu_clips.contains(c.id.as_str()) {
                    continue;
                }
                if self.neu_clip_vorhanden(c.id.as_str()) {
                    // steht bei der Zielspur
                    weggezogen = true;
                } else {
                    self.geloescht(format!("Clip ‚{}‘ auf ‚{name}‘ gelöscht", c.name));
                }
            }
        }
        if alt != neu && self.liste.len() == anfang && !weggezogen && !crate::vergleich_muster::spur_gleich_ohne_muster_loop(alt, neu) {
            self.geaendert(format!("Spur ‚{name}‘: Einstellungen geändert"));
        }
    }

    // ---------------------------------------------------------------- Kanal

    fn kanal(&mut self, ort: &Ort, alt: &Kanal, neu: &Kanal, mit_ausgang: bool) {
        if mit_ausgang && alt == neu {
            return;
        }
        let anfang = self.liste.len();
        if alt.lautstaerke_db != neu.lautstaerke_db {
            self.geaendert(format!("Lautstärke {} {} → {}", ort.kurz, db(alt.lautstaerke_db), db(neu.lautstaerke_db)));
        }
        if alt.pan != neu.pan {
            self.geaendert(format!("Pan {} {} → {}", ort.kurz, pan(alt.pan), pan(neu.pan)));
        }
        if alt.stumm != neu.stumm {
            self.geaendert(if neu.stumm {
                format!("{} stummgeschaltet", ort.bez)
            } else {
                format!("{} wieder hörbar", ort.bez)
            });
        }
        if alt.solo != neu.solo {
            self.geaendert(if neu.solo { format!("{} auf Solo", ort.bez) } else { format!("{}: Solo aus", ort.bez) });
        }
        if mit_ausgang && alt.ausgang != neu.ausgang {
            self.geaendert(format!(
                "Ausgang {}: {} → {}",
                ort.kurz,
                self.ausgang_text(&alt.ausgang),
                self.ausgang_text(&neu.ausgang)
            ));
        }
        self.sends(ort, &alt.sends, &neu.sends);
        self.geraete(ort, &alt.geraete, &neu.geraete);
        self.automation(ort, alt, neu);
        // beim Master zählt der Ausgang nicht (geht immer auf den Ausgang)
        let anders = if mit_ausgang { alt != neu } else { Kanal { ausgang: neu.ausgang.clone(), ..alt.clone() } != *neu };
        if anders && self.liste.len() == anfang {
            self.geaendert(format!("{}: Einstellungen geändert", ort.bez));
        }
    }

    fn sends(&mut self, ort: &Ort, alt: &[Send], neu: &[Send]) {
        if alt == neu {
            return;
        }
        let mut alt_map: HashMap<&str, &Send> = HashMap::with_capacity(alt.len());
        for s in alt {
            alt_map.entry(s.id.as_str()).or_insert(s);
        }
        let neu_ids: HashSet<&str> = neu.iter().map(|s| s.id.as_str()).collect();
        for s in neu {
            let ziel = self.busname(&s.ziel);
            match alt_map.get(s.id.as_str()).copied() {
                None => {
                    let vor = if s.vor_fader { ", vor dem Fader" } else { "" };
                    let aus = if s.aus { ", aus" } else { "" };
                    self.neu(format!("Send {} → {ziel} neu ({}{vor}{aus})", ort.kurz, db(s.pegel_db)));
                }
                Some(v) => {
                    if v.ziel != s.ziel {
                        self.geaendert(format!("Send {}: Ziel {} → {ziel}", ort.kurz, self.busname(&v.ziel)));
                    }
                    if v.pegel_db != s.pegel_db {
                        self.geaendert(format!("Send {} → {ziel}: {} → {}", ort.kurz, db(v.pegel_db), db(s.pegel_db)));
                    }
                    if v.vor_fader != s.vor_fader {
                        let wo = if s.vor_fader { "vor" } else { "nach" };
                        self.geaendert(format!("Send {} → {ziel} jetzt {wo} dem Fader", ort.kurz));
                    }
                    if v.aus != s.aus {
                        let was = if s.aus { "ausgeschaltet" } else { "wieder eingeschaltet" };
                        self.geaendert(format!("Send {} → {ziel} {was}", ort.kurz));
                    }
                }
            }
        }
        for s in alt {
            if !neu_ids.contains(s.id.as_str()) {
                self.geloescht(format!("Send {} → {} entfernt", ort.kurz, self.busname(&s.ziel)));
            }
        }
    }

    // ---------------------------------------------------------------- Plugins

    fn geraete(&mut self, ort: &Ort, alt: &[Plugin], neu: &[Plugin]) {
        if alt == neu {
            return;
        }
        let mut alt_map: HashMap<&str, &Plugin> = HashMap::with_capacity(alt.len());
        for p in alt {
            alt_map.entry(p.id.as_str()).or_insert(p);
        }
        let neu_ids: HashSet<&str> = neu.iter().map(|p| p.id.as_str()).collect();
        for p in neu {
            match alt_map.get(p.id.as_str()).copied() {
                None => self.neu(format!("Plugin ‚{}‘ {} hinzugefügt", p.name, ort.auf)),
                Some(v) => self.plugin(ort, v, p),
            }
        }
        for p in alt {
            if !neu_ids.contains(p.id.as_str()) {
                self.geloescht(format!("Plugin ‚{}‘ {} entfernt", p.name, ort.auf));
            }
        }
        if reihenfolge_anders(alt.iter().map(|p| &p.id), neu.iter().map(|p| &p.id)) {
            self.geaendert(format!("Reihenfolge der Plugins {} geändert", ort.auf));
        }
    }

    fn plugin(&mut self, ort: &Ort, alt: &Plugin, neu: &Plugin) {
        if alt == neu {
            return;
        }
        let anfang = self.liste.len();
        let auf = &ort.auf;
        let plugin = neu.name.as_str();
        if alt.name != neu.name {
            self.geaendert(format!("Plugin ‚{}‘ {auf} umbenannt in ‚{plugin}‘", alt.name));
        }
        if alt.plugin_id != neu.plugin_id {
            self.geaendert(format!("Plugin ‚{plugin}‘ {auf} durch ein anderes ersetzt"));
        } else if alt.format != neu.format {
            self.geaendert(format!(
                "Plugin ‚{plugin}‘ {auf}: jetzt als {} statt {}",
                format_name(neu.format),
                format_name(alt.format)
            ));
        }
        if alt.pfad != neu.pfad && alt.plugin_id == neu.plugin_id {
            self.geaendert(format!("Plugin ‚{plugin}‘ {auf}: Pfad ‚{}‘ → ‚{}‘", alt.pfad, neu.pfad));
        }
        if alt.umgangen != neu.umgangen {
            self.geaendert(if neu.umgangen {
                format!("Plugin ‚{plugin}‘ {auf} umgangen (Bypass)")
            } else {
                format!("Plugin ‚{plugin}‘ {auf} wieder eingeschaltet")
            });
        }
        // Sidechain-Quellen (OSY-1), zugeordnet über die Quelle
        for q in &neu.sidechain {
            let name = self.kanalname(&q.kanal);
            match alt.sidechain.iter().find(|x| x.kanal == q.kanal) {
                None => self.neu(format!("Plugin ‚{plugin}‘ {auf}: Sidechain von {name} ({}) hinzugefügt", q.abgriff.text())),
                Some(v) if v.abgriff != q.abgriff => {
                    self.geaendert(format!("Plugin ‚{plugin}‘ {auf}: Sidechain von {name} jetzt {}", q.abgriff.text()))
                }
                Some(_) => {}
            }
        }
        for q in &alt.sidechain {
            if !neu.sidechain.iter().any(|x| x.kanal == q.kanal) {
                let name = self.kanalname(&q.kanal);
                self.geloescht(format!("Plugin ‚{plugin}‘ {auf}: Sidechain von {name} entfernt"));
            }
        }
        if alt.parameter != neu.parameter {
            let mut alt_param: HashMap<u32, &Parameter> = HashMap::with_capacity(alt.parameter.len());
            for p in &alt.parameter {
                alt_param.entry(p.id).or_insert(p);
            }
            let neu_param: HashSet<u32> = neu.parameter.iter().map(|p| p.id).collect();
            for p in &neu.parameter {
                match alt_param.get(&p.id).copied() {
                    None => self.neu(format!("{plugin} {auf}: Parameter ‚{}‘ neu ({})", p.name, zahl(p.wert, 2))),
                    Some(v) if v.wert != p.wert => self.geaendert(format!(
                        "{plugin} {auf}: Parameter ‚{}‘ {} → {}",
                        p.name,
                        zahl(v.wert, 2),
                        zahl(p.wert, 2)
                    )),
                    Some(_) => {}
                }
            }
            for p in &alt.parameter {
                if !neu_param.contains(&p.id) {
                    self.geloescht(format!("{plugin} {auf}: Parameter ‚{}‘ entfällt", p.name));
                }
            }
        }
        self.makros(&format!("{plugin} {auf}"), alt, neu);
        if alt.zustand != neu.zustand {
            self.geaendert(format!("{plugin} {auf}: interner Zustand geändert (Preset, Wavetable o. Ä.)"));
        }
        // eigene Geräte (OSY-29): jeder Wert beim Namen
        if let (Some(a), Some(n)) = (&alt.eigen, &neu.eigen)
            && a != n
        {
            let t = eigen::vergleiche(a, n);
            for x in t.neu {
                self.neu(format!("{plugin} {auf}: {x}"));
            }
            for x in t.geaendert {
                self.geaendert(format!("{plugin} {auf}: {x}"));
            }
            for x in t.geloescht {
                self.geloescht(format!("{plugin} {auf}: {x}"));
            }
        }
        if alt != neu && self.liste.len() == anfang {
            self.geaendert(format!("Plugin ‚{plugin}‘ {auf}: Einstellungen geändert"));
        }
    }

    fn makros(&mut self, wo: &str, alt: &Plugin, neu: &Plugin) {
        let param = |p: &Plugin, id: u32| -> String {
            p.parameter
                .iter()
                .find(|x| x.id == id)
                .map(|x| format!("‚{}‘", x.name))
                .unwrap_or_else(|| format!("Parameter {id}"))
        };
        let mut alte_benutzt = vec![false; alt.makros.len()];
        for m in &neu.makros {
            if let Some(i) = alt.makros.iter().position(|x| x.name == m.name) {
                alte_benutzt[i] = true;
                if alt.makros[i].param_id != m.param_id {
                    self.geaendert(format!("{wo}: Makro ‚{}‘ jetzt auf {}", m.name, param(neu, m.param_id)));
                }
                continue;
            }
            // gleicher Parameter, anderer Name, alter Name nicht mehr da → umbenannt
            let umbenannt = alt.makros.iter().enumerate().position(|(i, x)| {
                !alte_benutzt[i] && x.param_id == m.param_id && !neu.makros.iter().any(|y| y.name == x.name)
            });
            match umbenannt {
                Some(i) => {
                    alte_benutzt[i] = true;
                    self.geaendert(format!("{wo}: Makro ‚{}‘ umbenannt in ‚{}‘", alt.makros[i].name, m.name));
                }
                None => self.neu(format!("{wo}: Makro ‚{}‘ neu (auf {})", m.name, param(neu, m.param_id))),
            }
        }
        for (i, m) in alt.makros.iter().enumerate() {
            if !alte_benutzt[i] {
                self.geloescht(format!("{wo}: Makro ‚{}‘ entfernt", m.name));
            }
        }
    }

    // ---------------------------------------------------------------- Clips

    fn clip(&mut self, spur: &str, alt: &Clip, neu: &Clip) {
        if alt == neu {
            return;
        }
        let anfang = self.liste.len();
        // Längen in der Taktart an der Stelle des Clips
        let tk = self.karte.taktart_bei(neu.position.max(0.0));
        let name = neu.name.as_str();
        if alt.name != neu.name {
            self.geaendert(format!("Clip ‚{}‘ auf ‚{spur}‘ umbenannt in ‚{name}‘", alt.name));
        }
        if alt.position != neu.position {
            self.geaendert(format!(
                "Clip ‚{name}‘ auf ‚{spur}‘ verschoben: {}",
                takte(alt.position, neu.position, &self.karte, " → ")
            ));
        }
        if alt.laenge != neu.laenge {
            let wie = if neu.laenge > alt.laenge { "verlängert" } else { "gekürzt" };
            self.geaendert(format!("Clip ‚{name}‘ auf ‚{spur}‘ {wie}: {}", laengen(alt.laenge, neu.laenge, tk)));
        }
        if alt.stumm != neu.stumm {
            let was = if neu.stumm { "stummgeschaltet" } else { "wieder hörbar" };
            self.geaendert(format!("Clip ‚{name}‘ auf ‚{spur}‘ {was}"));
        }
        if alt.farbe != neu.farbe {
            self.geaendert(format!("Farbe von Clip ‚{name}‘ auf ‚{spur}‘ geändert"));
        }
        // OSY-26: Muster-Clips wiederholen ihr Muster immer; ihr Loop-Feld folgt dem Muster und
        // ist keine eigene Änderung (Länge und Position stehen oben)
        if alt.schleife != neu.schleife && !matches!(neu.inhalt, ClipInhalt::Muster(_)) {
            self.geaendert(match (alt.schleife, neu.schleife) {
                (None, Some(s)) => format!("Clip ‚{name}‘ auf ‚{spur}‘ wird wiederholt (Loop {})", crate::text::laenge(s.laenge, tk)),
                (Some(_), None) => format!("Clip ‚{name}‘ auf ‚{spur}‘ wird nicht mehr wiederholt"),
                (Some(a), Some(b)) if a.laenge != b.laenge => {
                    format!("Clip ‚{name}‘ auf ‚{spur}‘: Loop {}", laengen(a.laenge, b.laenge, tk))
                }
                _ => format!("Clip ‚{name}‘ auf ‚{spur}‘: Loop verschoben"),
            });
        }
        match (&alt.inhalt, &neu.inhalt) {
            (ClipInhalt::Audio(a), ClipInhalt::Audio(b)) => self.audio(spur, name, a, b),
            (ClipInhalt::Midi(a), ClipInhalt::Midi(b)) => {
                self.noten(spur, name, a, b);
                // Regler (OSY-24): CC, Pitchbend, Aftertouch
                for (art, text) in crate::vergleich_regler::aenderungen(spur, name, a, b) {
                    self.push(art, text);
                }
            }
            (ClipInhalt::Muster(a), ClipInhalt::Muster(b)) => {
                for (art, text) in crate::vergleich_muster::clip(spur, name, a, b, self.neu_p) {
                    self.push(art, text);
                }
            }
            _ => self.geaendert(format!("Clip ‚{name}‘ auf ‚{spur}‘: Inhalt ersetzt")),
        }
        // (bei Muster-Clips kann sich allein das Loop-Feld mit dem Muster ändern: steht beim Muster)
        if alt != neu && self.liste.len() == anfang && !matches!(neu.inhalt, ClipInhalt::Muster(_)) {
            self.geaendert(format!("Clip ‚{name}‘ auf ‚{spur}‘: Einstellungen geändert"));
        }
    }

    fn audio(&mut self, spur: &str, clip: &str, alt: &AudioClip, neu: &AudioClip) {
        let c = format!("Clip ‚{clip}‘ auf ‚{spur}‘");
        if alt.sample.inhalt != neu.sample.inhalt {
            if alt.sample.datei == neu.sample.datei {
                self.geaendert(format!("Sample ‚{}‘ auf ‚{spur}‘ ersetzt", alt.sample.datei));
            } else {
                self.geaendert(format!(
                    "Sample ‚{}‘ auf ‚{spur}‘ ersetzt durch ‚{}‘",
                    alt.sample.datei, neu.sample.datei
                ));
            }
        }
        if alt.modus != neu.modus {
            self.geaendert(format!("{c}: Stretch-Modus {:?} → {:?}", alt.modus, neu.modus));
        }
        if alt.halbtoene != neu.halbtoene {
            self.geaendert(format!("{c}: Tonhöhe {} → {}", vorzeichen(alt.halbtoene), halbtoene(neu.halbtoene)));
        }
        if alt.quell_tempo != neu.quell_tempo {
            let t = |x: Option<f64>| x.map(zahl_kurz).unwrap_or_else(|| "unbekannt".into());
            self.geaendert(format!("{c}: Originaltempo {} → {}", t(alt.quell_tempo), t(neu.quell_tempo)));
        }
        if alt.folgt_tempo != neu.folgt_tempo {
            self.geaendert(if neu.folgt_tempo {
                format!("{c} folgt wieder dem Projekttempo")
            } else {
                format!("{c} folgt dem Projekttempo nicht mehr")
            });
        }
        if alt.pegel_db != neu.pegel_db {
            self.geaendert(format!("{c}: Pegel {} → {}", db(alt.pegel_db), db(neu.pegel_db)));
        }
        if alt.einblenden != neu.einblenden {
            self.geaendert(format!("{c}: Einblenden {} → {}", schlaege(alt.einblenden), schlaege(neu.einblenden)));
        }
        if alt.ausblenden != neu.ausblenden {
            self.geaendert(format!("{c}: Ausblenden {} → {}", schlaege(alt.ausblenden), schlaege(neu.ausblenden)));
        }
        // OSY-88: Biegung der Blendenkurven
        if alt.einblenden_biegung != neu.einblenden_biegung {
            self.geaendert(format!("{c}: Kurve der Einblende {} → {}", blendenkurve(alt.einblenden_biegung), blendenkurve(neu.einblenden_biegung)));
        }
        if alt.ausblenden_biegung != neu.ausblenden_biegung {
            self.geaendert(format!("{c}: Kurve der Ausblende {} → {}", blendenkurve(alt.ausblenden_biegung), blendenkurve(neu.ausblenden_biegung)));
        }
        if alt.versatz_s != neu.versatz_s {
            self.geaendert(format!(
                "{c}: Anfang im Sample {} s → {} s",
                zahl(alt.versatz_s, 2),
                zahl(neu.versatz_s, 2)
            ));
        }
        if alt.wiederholen != neu.wiederholen {
            self.geaendert(if neu.wiederholen {
                format!("{c} wird jetzt wiederholt")
            } else {
                format!("{c} wird nicht mehr wiederholt")
            });
        }
        self.flex(&c, alt, neu);
    }

    /// Flex Time (OSY-55): an/aus und Marker im Klartext. Marker haben keine IDs; derselbe
    /// Punkt im Original mit anderem Ziel gilt als verschoben.
    fn flex(&mut self, c: &str, alt: &AudioClip, neu: &AudioClip) {
        if alt.flex != neu.flex {
            self.geaendert(if neu.flex { format!("{c}: Flex an") } else { format!("{c}: Flex aus") });
        }
        if alt.flex_marker == neu.flex_marker {
            return;
        }
        let gleich = |a: f64, b: f64| (a - b).abs() < 1e-9;
        let mut verschoben = 0usize;
        let mut neue = 0usize;
        for m in &neu.flex_marker {
            match alt.flex_marker.iter().find(|x| gleich(x.quelle_s, m.quelle_s)) {
                Some(x) if !gleich(x.ziel_s, m.ziel_s) => verschoben += 1,
                Some(_) => {}
                None => neue += 1,
            }
        }
        let weg = alt.flex_marker.iter().filter(|x| !neu.flex_marker.iter().any(|m| gleich(x.quelle_s, m.quelle_s))).count();
        let marker = |n: usize| if n == 1 { "1 Flex-Marker".to_string() } else { format!("{n} Flex-Marker") };
        if neue > 0 {
            self.neu(format!("{c}: {} gesetzt", marker(neue)));
        }
        if verschoben > 0 {
            self.geaendert(format!("{c}: {} verschoben", marker(verschoben)));
        }
        if weg > 0 {
            self.geloescht(format!("{c}: {} entfernt", marker(weg)));
        }
    }

    /// Noten haben keine IDs: Vergleich als Menge in O(M). Eine verschobene oder umgestimmte Note
    /// zählt als „geändert“ (je eine weggefallene und eine neue Note ergeben ein Paar).
    fn noten(&mut self, spur: &str, clip: &str, alt: &MidiClip, neu: &MidiClip) {
        let (dazu, geaendert, weg) = mengen_unterschied(&alt.noten, &neu.noten, NoteSchluessel::von);
        if dazu + weg + geaendert == 0 {
            return;
        }
        let mut teile: Vec<(usize, &str)> = Vec::new();
        if dazu > 0 {
            teile.push((dazu, "neu"));
        }
        if geaendert > 0 {
            teile.push((geaendert, "geändert"));
        }
        if weg > 0 {
            teile.push((weg, "gelöscht"));
        }
        let mut text = String::new();
        for (i, (n, was)) in teile.iter().enumerate() {
            if i > 0 {
                text.push_str(if i + 1 == teile.len() { " und " } else { ", " });
            }
            if i == 0 {
                let note = if *n == 1 { "Note" } else { "Noten" };
                text.push_str(&format!("{n} {note} {was}"));
            } else {
                text.push_str(&format!("{n} {was}"));
            }
        }
        let art = match (dazu > 0, geaendert > 0, weg > 0) {
            (true, false, false) => Art::Neu,
            (false, false, true) => Art::Geloescht,
            _ => Art::Geaendert,
        };
        self.push(art, format!("{text} in ‚{clip}‘ ({spur})"));
    }
}
