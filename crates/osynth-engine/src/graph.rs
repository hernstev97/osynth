//! Der Audio-Graph: Kanäle (Spuren, Busse, Master) mit Geräte-Ketten, Sends und Ausgängen.
//!
//! Gebaut wird er außerhalb des Audio-Threads ([`bauen`]) und als `Box<Graph>` über einen
//! Ringpuffer getauscht. Der alte Graph geht über einen zweiten Ring zurück und wird dort
//! freigegeben. Alle Puffer sind beim Bau schon reserviert.
//!
//! Reihenfolge im Graphen: erst alle Spuren, dann die Busse in topologischer Reihenfolge
//! (in „Ebenen“: Busse derselben Ebene speisen einander nicht), zuletzt der Master.
//! Ein Kanal speist so immer nur Kanäle mit größerem Index.
use crate::clips::{ClipListe, MidiZustand};
use crate::gemeinsam::{KanalSteuerung, MAX_BLOCK, MAX_PARAMETER, SendSteuerung};
use osynth_ipc::{Ev, MAX_EVENTS};
use osynth_modell::{Ausgang, Kanal, Projekt, SpurArt};
use osynth_plugin_host::{Anfrage, PluginPlatz};
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KanalArt {
    Audio,
    Midi,
    Bus,
    Master,
}

/// Was ein Gerät in der Kette ist. Platz für eigene (native) Geräte später.
pub(crate) enum GeraetArt {
    /// fremdes Plugin in eigenem Prozess
    Extern(Arc<PluginPlatz>),
    /// noch nicht geladen oder Fehler: Effekt reicht durch, Instrument ist still
    Fehlt,
}

pub(crate) struct RtGeraet {
    pub art: GeraetArt,
    pub instrument: bool,
    /// ausstehende Parameteränderungen (gehen mit dem nächsten Block raus)
    pub parameter: Vec<Ev>,
    pub anfrage: Option<Anfrage>,
    /// Zeitpunkt des Anstoßens (ns), für die Frist
    pub gesendet: u64,
    /// Index desselben Geräts im vorigen Graphen
    pub alt: Option<usize>,
    /// gemeldete Latenz, Samples (beim Bau gelesen)
    pub latenz: usize,
    /// Effekt mit Latenz: Umweg für das trockene Signal, wenn das Plugin in einem Block fehlt
    /// (umgangen, zu spät, Neustart). So verschiebt sich die Zeit nicht.
    pub umweg: Option<Verzoegerung>,
}

pub(crate) struct RtSend {
    pub ziel: usize,
    pub steuer: Arc<SendSteuerung>,
    pub vor_fader: bool,
    /// aktueller Faktor (für die Rampe)
    pub glatt: f32,
    /// Latenzausgleich auf diesem Weg
    pub verz: Option<Verzoegerung>,
}

/// Feste Verzögerung um `d` Samples (Ringpuffer, beim Bau reserviert).
pub(crate) struct Verzoegerung {
    buf: [Box<[f32]>; 2],
    pos: usize,
    pub d: usize,
}

impl Verzoegerung {
    pub fn neu(d: usize) -> Verzoegerung {
        Verzoegerung { buf: [vec![0.0; d.max(1)].into_boxed_slice(), vec![0.0; d.max(1)].into_boxed_slice()], pos: 0, d }
    }

    /// `l`/`r` an Ort und Stelle um `d` Samples verzögern.
    #[inline]
    pub fn durch(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        for i in 0..n {
            let a = self.buf[0][self.pos];
            let b = self.buf[1][self.pos];
            self.buf[0][self.pos] = l[i];
            self.buf[1][self.pos] = r[i];
            l[i] = a;
            r[i] = b;
            self.pos += 1;
            if self.pos == self.d {
                self.pos = 0;
            }
        }
    }
}

fn verz_tauschen(neu: &mut Option<Verzoegerung>, alt: &mut Option<Verzoegerung>) {
    if let (Some(n), Some(a)) = (neu.as_ref(), alt.as_ref()) {
        if n.d == a.d {
            std::mem::swap(neu, alt);
        }
    }
}

fn verz_d(v: &Option<Verzoegerung>) -> usize {
    v.as_ref().map(|v| v.d).unwrap_or(0)
}

pub(crate) struct RtKanal {
    pub steuer: Arc<KanalSteuerung>,
    pub art: KanalArt,
    pub geraete: Vec<RtGeraet>,
    pub sends: Vec<RtSend>,
    /// Ziel des Hauptausgangs (Bus oder Master). `None` beim Master oder verworfenem Routing.
    pub ziel: Option<usize>,
    pub buf: [Box<[f32]>; 2],
    /// Latenzausgleich auf dem Hauptausgang
    pub aus_verz: Option<Verzoegerung>,
    /// aktuelle Faktoren des Hauptausgangs (für die Rampe)
    pub glatt: [f32; 2],
    pub clips: Option<Box<ClipListe>>,
    /// vorige Clip-Liste: wird im nächsten Block in die neue übergeblendet, dann freigegeben
    pub alt_clips: Option<Box<ClipListe>>,
    /// Arbeitsspeicher für die Überblendung (nur Spuren)
    pub xbuf: [Box<[f32]>; 2],
    pub midi: MidiZustand,
    /// hat NaN/Inf oder Unsinn geliefert: stumm bis `SchutzZuruecksetzen`
    pub defekt: bool,
    /// Index desselben Kanals im vorigen Graphen
    pub alt: Option<usize>,
}

pub(crate) struct Graph {
    pub generation: u64,
    pub kanaele: Vec<RtKanal>,
    pub n_spuren: usize,
    /// Bereiche der Bus-Ebenen in `kanaele`
    pub ebenen: Vec<Range<usize>>,
    pub master: usize,
    /// Arbeitsspeicher für die Ereignisse eines Geräts
    pub ev: Vec<Ev>,
    /// erster Graph überhaupt: Fader und Sends starten ohne Rampe auf ihrem Wert
    /// (spätere neue Kanäle blenden über einen Block ein)
    pub ohne_rampe: bool,
    /// Latenz der Plugins bis zum Ausgang (Latenzausgleich), Samples
    pub latenz: usize,
    /// Arbeitsspeicher für verzögerte Sends
    pub tmp: [Box<[f32]>; 2],
}

// `Anfrage` enthält einen Zeiger auf den gemeinsamen Speicher. Sie lebt nur innerhalb eines
// `prozess`-Aufrufs im Audio-Thread; zwischen den Threads wandert der Graph ohne offene Anfrage.
unsafe impl Send for Graph {}

impl Graph {
    /// Zustand aus dem vorigen Graphen übernehmen (im Audio-Thread, ohne Reservierung):
    /// klingende Noten, Rampen, Defekt-Markierung, ausstehende Parameter.
    pub fn uebernehmen(&mut self, alt: &mut Graph) {
        for k in self.kanaele.iter_mut() {
            let Some(j) = k.alt else { continue };
            let Some(a) = alt.kanaele.get_mut(j) else { continue };
            std::mem::swap(&mut k.midi, &mut a.midi);
            k.glatt = a.glatt;
            k.defekt = a.defekt;
            verz_tauschen(&mut k.aus_verz, &mut a.aus_verz);
            for s in k.sends.iter_mut() {
                if let Some(x) = a.sends.iter_mut().find(|x| Arc::ptr_eq(&x.steuer, &s.steuer)) {
                    s.glatt = x.glatt;
                    verz_tauschen(&mut s.verz, &mut x.verz);
                }
            }
            for g in k.geraete.iter_mut() {
                if let Some(x) = g.alt.and_then(|i| a.geraete.get_mut(i)) {
                    std::mem::swap(&mut g.parameter, &mut x.parameter);
                    verz_tauschen(&mut g.umweg, &mut x.umweg);
                }
            }
        }
    }

    /// Längste Verzögerung im Graphen (Ausgleich und Umwege), Samples.
    pub fn max_verz(&self) -> usize {
        self.kanaele
            .iter()
            .flat_map(|k| {
                std::iter::once(verz_d(&k.aus_verz))
                    .chain(k.sends.iter().map(|s| verz_d(&s.verz)))
                    .chain(k.geraete.iter().map(|g| verz_d(&g.umweg)))
            })
            .max()
            .unwrap_or(0)
    }

    /// Hat sich der Latenzausgleich gegenüber `alt` geändert? Dann blendet der Kern den Tausch
    /// aus und wieder ein, weil sich die Zeit auf manchen Wegen verschiebt.
    pub fn latenz_anders(&self, alt: &Graph) -> bool {
        if self.latenz != alt.latenz {
            return true;
        }
        for k in &self.kanaele {
            let Some(a) = k.alt.and_then(|j| alt.kanaele.get(j)) else {
                if verz_d(&k.aus_verz) > 0 || k.sends.iter().any(|s| verz_d(&s.verz) > 0) {
                    return true;
                }
                continue;
            };
            if verz_d(&k.aus_verz) != verz_d(&a.aus_verz) {
                return true;
            }
            for s in &k.sends {
                let alt_d = a.sends.iter().find(|x| Arc::ptr_eq(&x.steuer, &s.steuer)).map(|x| verz_d(&x.verz));
                if alt_d.unwrap_or(0) != verz_d(&s.verz) {
                    return true;
                }
            }
            for g in &k.geraete {
                let alt_l = g.alt.and_then(|i| a.geraete.get(i)).map(|x| x.latenz).unwrap_or(0);
                if alt_l != g.latenz {
                    return true;
                }
            }
        }
        false
    }
}

/// Wo was im Graphen einer Generation liegt (für Meldungen und Befehle). Nur Steuerung.
#[derive(Debug, Default)]
pub(crate) struct Layout {
    pub generation: u64,
    pub kanal_ids: Vec<String>,
    pub kanal_namen: Vec<String>,
    /// je Kanal: (Plugin-ID, Name)
    pub geraete: Vec<Vec<(String, String)>>,
    pub index: HashMap<String, usize>,
    pub plugin_ort: HashMap<String, (usize, usize)>,
}

pub(crate) const MASTER_ID: &str = "master";
/// Höchste Latenz eines Geräts, die ausgeglichen wird (2 s bei 48 kHz)
pub(crate) const MAX_LATENZ: usize = 96_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Kante {
    Ausgang,
    Send(usize),
}

/// Bus-Reihenfolge und verworfene Verbindungen (Schleifen).
pub(crate) struct Routing {
    /// Bus-Indizes (im Modell) in Rechenreihenfolge
    pub reihenfolge: Vec<usize>,
    pub ebene: Vec<usize>,
    /// (Bus-Index im Modell, Kante), die eine Schleife schließen würde
    verworfen: HashSet<(usize, Kante)>,
    pub meldungen: Vec<String>,
}

impl Routing {
    pub fn neu(p: &Projekt) -> Routing {
        let nb = p.busse.len();
        let idx: HashMap<&str, usize> = p.busse.iter().enumerate().map(|(i, b)| (b.id.as_str(), i)).collect();
        // Kanten zwischen Bussen
        let mut kanten: Vec<Vec<(usize, Kante)>> = vec![Vec::new(); nb];
        for (i, b) in p.busse.iter().enumerate() {
            if let Ausgang::Bus(z) = &b.kanal.ausgang
                && let Some(&j) = idx.get(z.as_str()) {
                    kanten[i].push((j, Kante::Ausgang));
                }
            for (k, s) in b.kanal.sends.iter().enumerate() {
                if let Some(&j) = idx.get(s.ziel.as_str()) {
                    kanten[i].push((j, Kante::Send(k)));
                }
            }
        }
        // Schleifen finden (Tiefensuche, Rückwärtskanten verwerfen)
        let mut verworfen = HashSet::new();
        let mut meldungen = Vec::new();
        let mut zustand = vec![0u8; nb];
        fn tief(
            b: usize,
            kanten: &[Vec<(usize, Kante)>],
            zustand: &mut [u8],
            verworfen: &mut HashSet<(usize, Kante)>,
            meldungen: &mut Vec<String>,
            p: &Projekt,
        ) {
            zustand[b] = 1;
            for &(c, k) in &kanten[b] {
                if zustand[c] == 1 {
                    verworfen.insert((b, k));
                    let art = match k {
                        Kante::Ausgang => "Ausgang",
                        Kante::Send(_) => "Send",
                    };
                    meldungen.push(format!(
                        "Routing-Schleife: {} von „{}“ auf „{}“ ignoriert",
                        art, p.busse[b].name, p.busse[c].name
                    ));
                } else if zustand[c] == 0 {
                    tief(c, kanten, zustand, verworfen, meldungen, p);
                }
            }
            zustand[b] = 2;
        }
        for b in 0..nb {
            if zustand[b] == 0 {
                tief(b, &kanten, &mut zustand, &mut verworfen, &mut meldungen, p);
            }
        }
        // Ebenen: längster Weg von einer Quelle (Kahn auf dem schleifenfreien Rest)
        let mut ein = vec![0usize; nb];
        for (b, ks) in kanten.iter().enumerate() {
            for &(c, k) in ks {
                if !verworfen.contains(&(b, k)) {
                    ein[c] += 1;
                }
            }
        }
        let mut ebene = vec![0usize; nb];
        let mut offen: Vec<usize> = (0..nb).filter(|&b| ein[b] == 0).collect();
        let mut i = 0;
        while i < offen.len() {
            let b = offen[i];
            i += 1;
            for &(c, k) in &kanten[b] {
                if verworfen.contains(&(b, k)) {
                    continue;
                }
                ebene[c] = ebene[c].max(ebene[b] + 1);
                ein[c] -= 1;
                if ein[c] == 0 {
                    offen.push(c);
                }
            }
        }
        let mut reihenfolge: Vec<usize> = (0..nb).collect();
        reihenfolge.sort_by_key(|&b| (ebene[b], b));
        Routing { reihenfolge, ebene, verworfen, meldungen }
    }

    fn ausgang_ok(&self, bus: usize) -> bool {
        !self.verworfen.contains(&(bus, Kante::Ausgang))
    }

    fn send_ok(&self, bus: usize, send: usize) -> bool {
        !self.verworfen.contains(&(bus, Kante::Send(send)))
    }
}

/// Prüft das Routing eines Projekts. `Err` nennt jede Schleife (Bus → … → derselbe Bus).
pub fn routing_pruefen(p: &Projekt) -> Result<(), String> {
    let r = Routing::neu(p);
    if r.meldungen.is_empty() { Ok(()) } else { Err(r.meldungen.join("; ")) }
}

/// Stumm-Zustände aus Stumm und Solo, wie in Logic:
/// * Solo auf einer Spur: nur Spuren mit Solo spielen; die Busse, auf die sie gehen
///   (Ausgang oder Send, auch über weitere Busse), bleiben hörbar.
/// * Solo auf einem Bus: der Bus und alles, was über den **Ausgang** in ihn läuft, spielt.
///   Spuren, die ihn nur über einen Send speisen, bleiben trocken stumm, ihr Send läuft weiter.
/// * Stumm schaltet Hauptausgang und alle Sends eines Kanals.
pub(crate) struct Stummschaltung {
    pub haupt: HashMap<String, bool>,
    /// Schlüssel: `send_schluessel(kanal_id, send_id)`
    pub sends: HashMap<String, bool>,
}

pub(crate) fn send_schluessel(kanal: &str, send: &str) -> String {
    format!("{kanal}/{send}")
}

impl Stummschaltung {
    pub fn neu(p: &Projekt) -> Stummschaltung {
        let alle: Vec<(&str, &Kanal, bool)> = p
            .spuren
            .iter()
            .map(|s| (s.id.as_str(), &s.kanal, false))
            .chain(p.busse.iter().map(|b| (b.id.as_str(), &b.kanal, true)))
            .collect();
        let solo: HashSet<&str> = alle.iter().filter(|(_, k, _)| k.solo).map(|(id, _, _)| *id).collect();
        let mut haupt = HashMap::new();
        let mut sends = HashMap::new();
        if solo.is_empty() {
            for (id, k, _) in &alle {
                haupt.insert(id.to_string(), k.stumm);
                for s in &k.sends {
                    sends.insert(send_schluessel(id, &s.id), k.stumm || s.aus);
                }
            }
        } else {
            let bus_ids: HashSet<&str> = p.busse.iter().map(|b| b.id.as_str()).collect();
            // aufwärts: was über den Ausgang in einen Solo-Bus läuft
            let mut solo_busse: HashSet<&str> = solo.iter().copied().filter(|id| bus_ids.contains(id)).collect();
            let mut hoerbar: HashSet<&str> = solo.clone();
            loop {
                let mut neu = false;
                for (id, k, _) in &alle {
                    if let Ausgang::Bus(z) = &k.ausgang
                        && solo_busse.contains(z.as_str()) && hoerbar.insert(id) {
                            if bus_ids.contains(id) {
                                solo_busse.insert(id);
                            }
                            neu = true;
                        }
                }
                if !neu {
                    break;
                }
            }
            // abwärts: Busse hinter hörbaren Kanälen
            loop {
                let mut neu = false;
                for (id, k, _) in &alle {
                    let selbst = hoerbar.contains(id);
                    if selbst
                        && let Ausgang::Bus(z) = &k.ausgang
                            && let Some(z) = bus_ids.get(z.as_str()) {
                                neu |= hoerbar.insert(z);
                            }
                    for s in &k.sends {
                        if (selbst || solo_busse.contains(s.ziel.as_str()))
                            && let Some(z) = bus_ids.get(s.ziel.as_str()) {
                                neu |= hoerbar.insert(z);
                            }
                    }
                }
                if !neu {
                    break;
                }
            }
            for (id, k, _) in &alle {
                let selbst = hoerbar.contains(id);
                haupt.insert(id.to_string(), k.stumm || !selbst);
                for s in &k.sends {
                    let aktiv = selbst || solo_busse.contains(s.ziel.as_str());
                    sends.insert(send_schluessel(id, &s.id), k.stumm || s.aus || !aktiv);
                }
            }
        }
        haupt.insert(MASTER_ID.to_string(), p.master.stumm);
        for s in &p.master.sends {
            sends.insert(send_schluessel(MASTER_ID, &s.id), true);
        }
        Stummschaltung { haupt, sends }
    }
}

/// Was der Bau von außen braucht.
pub(crate) struct BauUmgebung<'a> {
    pub generation: u64,
    pub kanal_steuer: &'a mut HashMap<String, Arc<KanalSteuerung>>,
    pub send_steuer: &'a mut HashMap<String, Arc<SendSteuerung>>,
    /// Plugin-Instanz-ID → geladener Platz
    pub plaetze: &'a dyn Fn(&str) -> Option<Arc<PluginPlatz>>,
    /// Plugin-Instanz-ID → gemeldete Latenz in Samples
    pub latenz: &'a dyn Fn(&str) -> usize,
    /// Clips einer Spur übersetzen
    pub clips: &'a mut dyn FnMut(&osynth_modell::Spur) -> ClipListe,
    pub alt: Option<&'a Layout>,
}

fn puffer() -> [Box<[f32]>; 2] {
    [vec![0.0; MAX_BLOCK].into_boxed_slice(), vec![0.0; MAX_BLOCK].into_boxed_slice()]
}

/// Graphen für ein Projekt bauen. Liefert Graph, Layout und Meldungen (Routing-Schleifen).
pub(crate) fn bauen(p: &Projekt, u: &mut BauUmgebung) -> (Box<Graph>, Layout, Vec<String>) {
    let routing = Routing::neu(p);
    let mut layout = Layout { generation: u.generation, ..Default::default() };
    // Reihenfolge der Kanäle festlegen: Spuren, Busse (topologisch), Master
    let ns = p.spuren.len();
    let mut bus_pos: HashMap<&str, usize> = HashMap::new();
    for (k, &b) in routing.reihenfolge.iter().enumerate() {
        bus_pos.insert(p.busse[b].id.as_str(), ns + k);
    }
    let master = ns + p.busse.len();
    let ziel_von = |a: &Ausgang| -> usize {
        match a {
            Ausgang::Master => master,
            Ausgang::Bus(id) => bus_pos.get(id.as_str()).copied().unwrap_or(master),
        }
    };

    struct Eintrag<'b> {
        id: &'b str,
        name: &'b str,
        kanal: &'b Kanal,
        art: KanalArt,
        bus: Option<usize>,
        spur: Option<&'b osynth_modell::Spur>,
    }
    let mut eintraege: Vec<Eintrag> = Vec::with_capacity(master + 1);
    for s in &p.spuren {
        let art = if s.art == SpurArt::Midi { KanalArt::Midi } else { KanalArt::Audio };
        eintraege.push(Eintrag { id: &s.id, name: &s.name, kanal: &s.kanal, art, bus: None, spur: Some(s) });
    }
    for &b in &routing.reihenfolge {
        let bus = &p.busse[b];
        eintraege.push(Eintrag { id: &bus.id, name: &bus.name, kanal: &bus.kanal, art: KanalArt::Bus, bus: Some(b), spur: None });
    }
    eintraege.push(Eintrag { id: MASTER_ID, name: "Master", kanal: &p.master, art: KanalArt::Master, bus: None, spur: None });

    let mut kanaele = Vec::with_capacity(eintraege.len());
    for (i, e) in eintraege.iter().enumerate() {
        let steuer = u.kanal_steuer.entry(e.id.to_string()).or_insert_with(|| Arc::new(KanalSteuerung::neu())).clone();
        let alt_idx = u.alt.and_then(|l| l.index.get(e.id).copied());
        let alt_geraete = alt_idx.and_then(|j| u.alt.map(|l| &l.geraete[j]));
        let mut geraete = Vec::with_capacity(e.kanal.geraete.len());
        let mut namen = Vec::new();
        for (gi, g) in e.kanal.geraete.iter().enumerate() {
            let art = match (u.plaetze)(&g.id) {
                Some(pl) => GeraetArt::Extern(pl),
                None => GeraetArt::Fehlt,
            };
            let alt = alt_geraete.and_then(|v| v.iter().position(|(id, _)| id == &g.id));
            let latenz = (u.latenz)(&g.id).min(MAX_LATENZ);
            geraete.push(RtGeraet {
                art,
                instrument: g.instrument,
                parameter: Vec::with_capacity(MAX_PARAMETER),
                anfrage: None,
                gesendet: 0,
                alt,
                latenz,
                umweg: (latenz > 0 && !g.instrument).then(|| Verzoegerung::neu(latenz)),
            });
            layout.plugin_ort.insert(g.id.clone(), (i, gi));
            namen.push((g.id.clone(), g.name.clone()));
        }
        // Ausgang und Sends
        let ziel = match e.art {
            KanalArt::Master => None,
            _ => {
                let z = ziel_von(&e.kanal.ausgang);
                let ok = e.bus.map(|b| routing.ausgang_ok(b)).unwrap_or(true);
                (ok && z > i).then_some(z)
            }
        };
        let mut sends = Vec::new();
        if e.art != KanalArt::Master {
            for (si, s) in e.kanal.sends.iter().enumerate() {
                let Some(&z) = bus_pos.get(s.ziel.as_str()) else { continue };
                if e.bus.map(|b| !routing.send_ok(b, si)).unwrap_or(false) || z <= i {
                    continue;
                }
                let st = u
                    .send_steuer
                    .entry(send_schluessel(e.id, &s.id))
                    .or_insert_with(|| Arc::new(SendSteuerung::neu()))
                    .clone();
                sends.push(RtSend { ziel: z, steuer: st, vor_fader: s.vor_fader, glatt: 0.0, verz: None });
            }
        }
        let clips = e.spur.map(|s| Box::new((u.clips)(s)));
        kanaele.push(RtKanal {
            steuer,
            art: e.art,
            geraete,
            sends,
            ziel,
            buf: puffer(),
            aus_verz: None,
            glatt: [0.0; 2],
            xbuf: if e.spur.is_some() { puffer() } else { [Box::default(), Box::default()] },
            clips,
            alt_clips: None,
            midi: MidiZustand::neu(),
            defekt: false,
            alt: alt_idx,
        });
        layout.kanal_ids.push(e.id.to_string());
        layout.kanal_namen.push(e.name.to_string());
        layout.geraete.push(namen);
        layout.index.insert(e.id.to_string(), i);
    }
    // Ebenen
    let mut ebenen: Vec<Range<usize>> = Vec::new();
    let mut i = ns;
    while i < master {
        let e = routing.ebene[routing.reihenfolge[i - ns]];
        let a = i;
        while i < master && routing.ebene[routing.reihenfolge[i - ns]] == e {
            i += 1;
        }
        ebenen.push(a..i);
    }
    // Latenzausgleich: Ankunft je Kanal = späteste Ankunft seiner Eingänge + Latenz seiner Kette.
    // Jeder Weg in einen Kanal wird auf dessen späteste Ankunft verzögert. Kanäle speisen nur
    // Kanäle mit größerem Index, also reicht ein Durchgang.
    let mut ankunft = vec![0usize; kanaele.len()];
    let mut ab = vec![0usize; kanaele.len()];
    for (i, k) in kanaele.iter().enumerate() {
        ab[i] = ankunft[i] + k.geraete.iter().map(|g| g.latenz).sum::<usize>();
        if let Some(z) = k.ziel {
            ankunft[z] = ankunft[z].max(ab[i]);
        }
        for s in &k.sends {
            ankunft[s.ziel] = ankunft[s.ziel].max(ab[i]);
        }
    }
    for (i, k) in kanaele.iter_mut().enumerate() {
        if let Some(z) = k.ziel {
            let d = ankunft[z] - ab[i];
            k.aus_verz = (d > 0).then(|| Verzoegerung::neu(d));
        }
        for s in k.sends.iter_mut() {
            let d = ankunft[s.ziel] - ab[i];
            s.verz = (d > 0).then(|| Verzoegerung::neu(d));
        }
    }
    let latenz = ab[master];
    let g = Graph {
        generation: u.generation,
        kanaele,
        n_spuren: ns,
        ebenen,
        master,
        ev: Vec::with_capacity(MAX_EVENTS),
        ohne_rampe: false,
        latenz,
        tmp: puffer(),
    };
    (Box::new(g), layout, routing.meldungen)
}

#[cfg(test)]
mod tests {
    use super::*;
    use osynth_modell::Send as MSend;

    fn send(ziel: &str) -> MSend {
        MSend { id: osynth_modell::neue_id("send"), ziel: ziel.into(), pegel_db: 0.0, vor_fader: false, aus: false }
    }

    #[test]
    fn schleife_wird_erkannt() {
        let mut p = Projekt::neu("t", 120.0);
        let a = p.bus_hinzufuegen("A").id.clone();
        let b = p.bus_hinzufuegen("B").id.clone();
        p.busse[0].kanal.ausgang = Ausgang::Bus(b.clone());
        p.busse[1].kanal.sends.push(send(&a));
        assert!(routing_pruefen(&p).is_err());
        p.busse[1].kanal.sends.clear();
        assert!(routing_pruefen(&p).is_ok());
        let r = Routing::neu(&p);
        assert_eq!(r.reihenfolge, vec![0, 1]);
        assert_eq!(r.ebene, vec![0, 1]);
        // Selbstbezug
        p.busse[0].kanal.ausgang = Ausgang::Bus(a.clone());
        assert!(routing_pruefen(&p).is_err());
    }

    #[test]
    fn solo_wie_logic() {
        let mut p = Projekt::neu("t", 120.0);
        let hall = p.bus_hinzufuegen("Hall").id.clone();
        let drums = p.bus_hinzufuegen("Drums").id.clone();
        let lead = {
            let s = p.spur_hinzufuegen("Lead", SpurArt::Midi);
            s.kanal.sends.push(send(&hall));
            s.id.clone()
        };
        let kick = {
            let s = p.spur_hinzufuegen("Kick", SpurArt::Audio);
            s.kanal.ausgang = Ausgang::Bus(drums.clone());
            s.kanal.sends.push(send(&hall));
            s.id.clone()
        };
        // Solo auf Lead: Lead und Hall hörbar, Kick und Drums stumm, Kicks Send stumm
        p.spur_mut(&lead).unwrap().kanal.solo = true;
        let st = Stummschaltung::neu(&p);
        assert!(!st.haupt[&lead]);
        assert!(!st.haupt[&hall]);
        assert!(st.haupt[&kick]);
        assert!(st.haupt[&drums]);
        let ks = &p.spur(&kick).unwrap().kanal.sends[0].id.clone();
        assert!(st.sends[&send_schluessel(&kick, ks)]);
        let ls = &p.spur(&lead).unwrap().kanal.sends[0].id.clone();
        assert!(!st.sends[&send_schluessel(&lead, ls)]);
        // Solo auf dem Drums-Bus: Kick (geht über Ausgang hinein) wird hörbar
        p.spur_mut(&lead).unwrap().kanal.solo = false;
        p.busse[1].kanal.solo = true;
        let st = Stummschaltung::neu(&p);
        assert!(!st.haupt[&kick]);
        assert!(!st.haupt[&drums]);
        assert!(st.haupt[&lead]);
        // Solo auf dem Hall-Bus: Sends laufen, Spuren selbst trocken stumm
        p.busse[1].kanal.solo = false;
        p.busse[0].kanal.solo = true;
        let st = Stummschaltung::neu(&p);
        assert!(st.haupt[&kick] && st.haupt[&lead]);
        assert!(!st.haupt[&hall]);
        assert!(!st.sends[&send_schluessel(&kick, ks)]);
        assert!(!st.sends[&send_schluessel(&lead, ls)]);
    }
}
