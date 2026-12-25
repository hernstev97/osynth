//! Der Audio-Graph: Kanäle (Spuren, Busse, Master) mit Geräte-Ketten, Sends und Ausgängen.
//!
//! Gebaut wird er außerhalb des Audio-Threads ([`bauen`]) und als `Box<Graph>` über einen
//! Ringpuffer getauscht. Der alte Graph geht über einen zweiten Ring zurück und wird dort
//! freigegeben. Alle Puffer sind beim Bau schon reserviert.
//!
//! Reihenfolge im Graphen: erst alle Spuren, dann die Busse in topologischer Reihenfolge,
//! zuletzt der Master. Ein Kanal speist (Ausgang, Send) so immer nur Kanäle mit größerem Index.
//!
//! **Rechenplan** (OSY-1): Sidechain-Quellen müssen vor dem Plugin gerechnet sein, das auf sie
//! hört, auch wenn die Quelle ein Bus und das Ziel eine Spur ist. Der Plan teilt die Kanäle in
//! „Ebenen“ (`ebenen` sind Bereiche in `plan`): Kanäle einer Ebene hängen nicht voneinander ab und
//! werden Stufe für Stufe gemeinsam gerechnet. Ebene eines Kanals = längster Weg über Ausgänge,
//! Sends und Sidechains; Spuren beginnen bei 0, Busse bei 1, der Master liegt allein am Ende.
//! Ohne Sidechain ergibt das genau die alte Reihenfolge (alle Spuren, Bus-Ebenen, Master), der
//! Klang bleibt also bitgleich. Eine Sidechain-Quelle, die eine Schleife schließen würde (das Ziel
//! fließt in die Quelle), wird mit Klartext verworfen.
//!
//! **Abgriffe**: Jede benutzte Kombination (Quellkanal, Abgriff) hat einen eigenen Puffer, den der
//! Kern an der passenden Stelle füllt (vor den Effekten, vor dem Fader, nach dem Fader). Das Gerät
//! summiert seine Quellen, verzögert je Quelle für den Latenzausgleich, und gibt die Summe in den
//! ersten Neben-Eingang des Plugins.
use crate::clips::{ClipListe, MidiZustand};
use crate::gemeinsam::{KanalSteuerung, MAX_BLOCK, MAX_PARAMETER, SendSteuerung};
use osynth_ipc::{Ev, MAX_EVENTS};
use osynth_modell::{Abgriff, Ausgang, Kanal, Projekt, SpurArt};
use osynth_plugin_host::{Anfrage, PluginPlatz};
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KanalArt {
    Audio,
    Midi,
    /// Eigener Zeilen-Kanal eines eingebauten Drum-Kits (OSY-91)
    KitZeile,
    /// Zusätzlicher Ausgangskanal eines Multi-Out-Instruments (OSY-34)
    NebenAusgang,
    Bus,
    Master,
}

/// Was ein Gerät in der Kette ist.
pub(crate) enum GeraetArt {
    /// fremdes Plugin in eigenem Prozess
    Extern(Arc<PluginPlatz>),
    /// eigenes Gerät von OSYNTH (OSY-29): rechnet im Audio-Thread an Ort und Stelle
    /// (`crate::eigen`). Blendet beim Umgehen selbst, braucht also keinen `umweg`.
    Eigen(Box<osynth_geraete::Instanz>),
    /// noch nicht geladen oder Fehler: Effekt reicht durch, Instrument ist still
    Fehlt,
}

pub(crate) struct RtGeraet {
    pub art: GeraetArt,
    pub instrument: bool,
    /// ausstehende Parameteränderungen (gehen mit dem nächsten Block raus)
    pub parameter: Vec<Ev>,
    pub anfrage: Option<Anfrage>,
    /// In diesem Block schon vor dem Rechenplan angestoßen (`Kern::vorab_anstossen`, OSY-90):
    /// Die Ebene des Kanals überspringt das Anstoßen und sammelt nur ein
    pub vorab: bool,
    /// Zeitpunkt des Anstoßens (ns), für die Frist
    pub gesendet: u64,
    /// Index desselben Geräts im vorigen Graphen
    pub alt: Option<usize>,
    /// gemeldete Latenz, Samples (beim Bau gelesen)
    pub latenz: usize,
    /// Effekt mit Latenz: Umweg für das trockene Signal, wenn das Plugin in einem Block fehlt
    /// (umgangen, zu spät, Neustart). So verschiebt sich die Zeit nicht.
    pub umweg: Option<Verzoegerung>,
    /// eigenes Gerät: hierhin schreibt der Audio-Thread die Rechenzeit des Blocks (ns)
    pub rechenzeit: Option<Arc<std::sync::atomic::AtomicU32>>,
    /// Sidechain dieses Geräts (nur mit mindestens einer gültigen Quelle)
    pub sc: Option<RtSidechain>,
    /// Latenzausgleich vor dem Gerät: kommt eine Sidechain-Quelle später an als das eigene
    /// Signal, wird das eigene Signal hier um den Unterschied verzögert
    pub vor_verz: Option<Verzoegerung>,
    /// Alter des Signals vor diesem Gerät in Samples (alles, was davor verzögert): An dieser
    /// Stelle der Zeitachse liest die Automation die Parameter des Geräts (OSY-21)
    pub auto_verz: usize,
    /// Multi-Out-Instrument (OSY-34): `(neben_aus_bus_index, ziel_kanal_index_im_graphen)`
    pub neben_aus_ziele: Vec<(usize, usize)>,
}

/// Sidechain eines Geräts: Summe der Quellen, geht in den ersten Neben-Eingang des Plugins.
pub(crate) struct RtSidechain {
    pub quellen: Vec<RtScQuelle>,
    pub buf: [Box<[f32]>; 2],
}

pub(crate) struct RtScQuelle {
    /// Index in `Graph::abgriffe`
    pub abgriff: usize,
    /// Quellkanal (Index in diesem Graphen)
    pub kanal: usize,
    /// Quellkanal im vorigen Graphen (zum Übernehmen der Verzögerung)
    pub kanal_alt: Option<usize>,
    pub art: Abgriff,
    /// Latenzausgleich auf diesem Weg
    pub verz: Option<Verzoegerung>,
}

/// Ein Abgriff (Quellkanal, Stelle), den mindestens eine Sidechain braucht. Der Kanal kennt
/// seine Abgriffe (`RtKanal::abgriff_*`), die Quellen der Geräte zeigen hierher.
pub(crate) struct RtAbgriff {
    /// bei `VorEffekten`: vor diesem Gerät der Kette (hinter den Instrumenten);
    /// `geraete.len()` = hinter der Kette
    pub stufe: usize,
    pub buf: [Box<[f32]>; 2],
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

    /// `l`/`r` verzögern und auf `zl`/`zr` addieren (2-Chunk-Schleife ohne Umbruchzweig je Sample).
    #[inline]
    pub fn durch_addieren(&mut self, l: &[f32], r: &[f32], zl: &mut [f32], zr: &mut [f32]) {
        let n = l.len().min(r.len()).min(zl.len()).min(zr.len());
        if self.d == 0 || n == 0 {
            return;
        }
        let d = self.d;
        let [bl, br] = &mut self.buf;
        let mut pos = self.pos;
        let mut off = 0;
        while off < n {
            let chunk = (n - off).min(d - pos);
            let bl_c = &mut bl[pos..pos + chunk];
            let br_c = &mut br[pos..pos + chunk];
            let l_c = &l[off..off + chunk];
            let r_c = &r[off..off + chunk];
            let zl_c = &mut zl[off..off + chunk];
            let zr_c = &mut zr[off..off + chunk];
            for i in 0..chunk {
                zl_c[i] += bl_c[i];
            }
            bl_c.copy_from_slice(l_c);
            for i in 0..chunk {
                zr_c[i] += br_c[i];
            }
            br_c.copy_from_slice(r_c);
            pos += chunk;
            if pos == d {
                pos = 0;
            }
            off += chunk;
        }
        self.pos = pos;
    }

    /// Verzögerten Send mit linearer Pegel-Rampe `von..nach` in einem Durchgang (ohne `tmp`-Puffer)
    /// auf `zl`/`zr` addieren und den neuen Send-Anteil in den Ringpuffer schreiben.
    #[inline]
    pub fn rampe_durch_addieren(&mut self, ql: &[f32], qr: &[f32], zl: &mut [f32], zr: &mut [f32], von: f32, nach: f32) {
        let n = ql.len().min(qr.len()).min(zl.len()).min(zr.len());
        if self.d == 0 || n == 0 {
            return;
        }
        let d = self.d;
        let [bl, br] = &mut self.buf;
        let mut pos = self.pos;
        let mut off = 0;
        if von == nach {
            if nach == 0.0 {
                while off < n {
                    let chunk = (n - off).min(d - pos);
                    let bl_c = &mut bl[pos..pos + chunk];
                    let br_c = &mut br[pos..pos + chunk];
                    let zl_c = &mut zl[off..off + chunk];
                    let zr_c = &mut zr[off..off + chunk];
                    for i in 0..chunk {
                        zl_c[i] += bl_c[i];
                    }
                    bl_c.fill(0.0);
                    for i in 0..chunk {
                        zr_c[i] += br_c[i];
                    }
                    br_c.fill(0.0);
                    pos += chunk;
                    if pos == d {
                        pos = 0;
                    }
                    off += chunk;
                }
            } else {
                while off < n {
                    let chunk = (n - off).min(d - pos);
                    let bl_c = &mut bl[pos..pos + chunk];
                    let br_c = &mut br[pos..pos + chunk];
                    let ql_c = &ql[off..off + chunk];
                    let qr_c = &qr[off..off + chunk];
                    let zl_c = &mut zl[off..off + chunk];
                    let zr_c = &mut zr[off..off + chunk];
                    for i in 0..chunk {
                        zl_c[i] += bl_c[i];
                        bl_c[i] = ql_c[i] * nach;
                    }
                    for i in 0..chunk {
                        zr_c[i] += br_c[i];
                        br_c[i] = qr_c[i] * nach;
                    }
                    pos += chunk;
                    if pos == d {
                        pos = 0;
                    }
                    off += chunk;
                }
            }
        } else {
            let step = (nach - von) / n as f32;
            while off < n {
                let chunk = (n - off).min(d - pos);
                let bl_c = &mut bl[pos..pos + chunk];
                let br_c = &mut br[pos..pos + chunk];
                let ql_c = &ql[off..off + chunk];
                let qr_c = &qr[off..off + chunk];
                let zl_c = &mut zl[off..off + chunk];
                let zr_c = &mut zr[off..off + chunk];
                for i in 0..chunk {
                    let g = von + step * (off + i + 1) as f32;
                    zl_c[i] += bl_c[i];
                    bl_c[i] = ql_c[i] * g;
                }
                for i in 0..chunk {
                    let g = von + step * (off + i + 1) as f32;
                    zr_c[i] += br_c[i];
                    br_c[i] = qr_c[i] * g;
                }
                pos += chunk;
                if pos == d {
                    pos = 0;
                }
                off += chunk;
            }
        }
        self.pos = pos;
    }

    /// `n` Samples Stille durch die Verzögerung schieben (für stummgeschaltete/defekte Kanäle).
    #[inline]
    pub fn durch_stille(&mut self, n: usize) {
        if self.d == 0 || n == 0 {
            return;
        }
        let d = self.d;
        let [bl, br] = &mut self.buf;
        let mut pos = self.pos;
        if n >= d {
            bl[..d].fill(0.0);
            br[..d].fill(0.0);
            self.pos = (pos + n) % d;
            return;
        }
        let mut off = 0;
        while off < n {
            let chunk = (n - off).min(d - pos);
            bl[pos..pos + chunk].fill(0.0);
            br[pos..pos + chunk].fill(0.0);
            pos += chunk;
            if pos == d {
                pos = 0;
            }
            off += chunk;
        }
        self.pos = pos;
    }

    /// `l`/`r` an Ort und Stelle um `d` Samples verzögern (2-Chunk-`swap_with_slice`).
    #[inline]
    pub fn durch(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        if self.d == 0 || n == 0 {
            return;
        }
        let d = self.d;
        let [bl, br] = &mut self.buf;
        let mut pos = self.pos;
        let mut off = 0;
        while off < n {
            let chunk = (n - off).min(d - pos);
            bl[pos..pos + chunk].swap_with_slice(&mut l[off..off + chunk]);
            br[pos..pos + chunk].swap_with_slice(&mut r[off..off + chunk]);
            pos += chunk;
            if pos == d {
                pos = 0;
            }
            off += chunk;
        }
        self.pos = pos;
    }
}

fn verz_tauschen(neu: &mut Option<Verzoegerung>, alt: &mut Option<Verzoegerung>) {
    if let (Some(n), Some(a)) = (neu.as_ref(), alt.as_ref())
        && n.d == a.d {
            std::mem::swap(neu, alt);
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
    /// Abgriffe dieses Kanals für Sidechains (Indizes in `Graph::abgriffe`), je Stelle höchstens einer
    pub abgriff_vor_fx: Option<usize>,
    pub abgriff_vor_fader: Option<usize>,
    pub abgriff_nach_fader: Option<usize>,
    /// Eingebautes Drum-Kit der Spur (OSY-26): spielt die Noten der Spur vor der Geräte-Kette
    pub kit: Option<Box<crate::drumkit::RtKit>>,
    /// Indizes der Zeilen-Kanäle (`KanalArt::KitZeile`) in `Graph::kanaele` in Reihenfolge von
    /// `KitDef::klaenge` (OSY-91). Leer, wenn das Kit keine Zeilen-Kanäle hat.
    pub kit_zeilen: Vec<usize>,
    /// Fließen andere Kanäle (z. B. Drum-Kit-Zeilen oder Summen-Stapel-Kinder) vor der
    /// Geräte-Kette in diesen Kanal? Dann darf `vorab_anstossen` sein erstes Plugin nicht vor
    /// Ebene 0 starten (OSY-90 / OSY-91).
    pub hat_eingaenge: bool,
    /// Automation des Kanals (OSY-21, `automation.rs`); `None` = keine wirksame Kurve
    pub auto: Option<Box<crate::automation::AutoKanal>>,
    /// Alter des Signals am Fader in Samples (Latenz der Kette und der Zuflüsse)
    pub auto_verz: usize,
    /// Kanal-eigener Ereignispuffer (vorallokiert; erlaubt parallele Verarbeitung je DAG-Ebene)
    pub ev: Vec<Ev>,
    /// Schutz-Auslösung aus parallelem Worker (wird nach der Ebenen-Barriere deterministisch gemeldet)
    pub schutz_fund: Option<(Option<usize>, crate::gemeinsam::SchutzArt, f32)>,
}

pub(crate) struct Graph {
    pub generation: u64,
    pub kanaele: Vec<RtKanal>,
    pub n_spuren: usize,
    /// Rechenreihenfolge der Kanäle (Indizes in `kanaele`)
    pub plan: Vec<usize>,
    /// Ebenen des Rechenplans: Bereiche in `plan`, nacheinander zu rechnen
    pub ebenen: Vec<Range<usize>>,
    pub master: usize,
    /// Sidechain-Abgriffe (je Quellkanal und Stelle ein Puffer)
    pub abgriffe: Vec<RtAbgriff>,
    /// Vorallokierte Job-Liste für parallele Kanal-Abarbeitung (Zero-Alloc in RT)
    pub parallel_jobs: Vec<usize>,
    /// erster Graph überhaupt: Fader und Sends starten ohne Rampe auf ihrem Wert
    /// (spätere neue Kanäle blenden über einen Block ein)
    pub ohne_rampe: bool,
    /// Latenz der Plugins bis zum Ausgang (Latenzausgleich), Samples
    pub latenz: usize,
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
            if let (Some(neu), Some(alt)) = (k.kit.as_deref_mut(), a.kit.as_deref_mut()) {
                neu.uebernehmen(alt);
            }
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
                    // eigenes Gerät: die laufende Instanz wandert mit (Filter, Hüllkurven)
                    if let (GeraetArt::Eigen(neu), GeraetArt::Eigen(alt)) = (&mut g.art, &mut x.art) {
                        crate::eigen::instanz_uebernehmen(neu, alt);
                    }
                    verz_tauschen(&mut g.umweg, &mut x.umweg);
                    verz_tauschen(&mut g.vor_verz, &mut x.vor_verz);
                    if let (Some(sc), Some(xsc)) = (g.sc.as_mut(), x.sc.as_mut()) {
                        for q in sc.quellen.iter_mut() {
                            if let Some(o) = xsc.quellen.iter_mut().find(|o| q.kanal_alt == Some(o.kanal) && o.art == q.art) {
                                verz_tauschen(&mut q.verz, &mut o.verz);
                            }
                        }
                    }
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
                    .chain(k.geraete.iter().map(|g| verz_d(&g.vor_verz)))
                    .chain(k.geraete.iter().flat_map(|g| g.sc.iter().flat_map(|sc| sc.quellen.iter().map(|q| verz_d(&q.verz)))))
            })
            .max()
            .unwrap_or(0)
    }

    /// Klingt in `alt` noch ein Drum-Kit, dessen Stimmen dieser Graph nicht übernimmt (die Spur
    /// gibt es nicht mehr, sie hat kein Kit mehr, oder es ist ein anderes Projekt)? Dann blendet
    /// der Kern den Tausch aus und wieder ein wie bei geänderter Latenz, statt den Ausklang hart
    /// abzuschneiden. Ohne Reservierung (Audio-Thread).
    pub fn kit_verwaist(&self, alt: &Graph) -> bool {
        alt.kanaele.iter().enumerate().any(|(j, a)| a.kit.as_deref().is_some_and(|k| k.klingt()) && !self.kanaele.iter().any(|k| k.alt == Some(j) && k.kit.is_some()))
    }

    /// Hat sich der Latenzausgleich gegenüber `alt` geändert? Dann blendet der Kern den Tausch
    /// aus und wieder ein, weil sich die Zeit auf manchen Wegen verschiebt.
    pub fn latenz_anders(&self, alt: &Graph) -> bool {
        if self.latenz != alt.latenz {
            return true;
        }
        for k in &self.kanaele {
            let Some(a) = k.alt.and_then(|j| alt.kanaele.get(j)) else {
                // W8: Ein brandneuer Kanal (z. B. neue leere Spur während laufender Wiedergabe)
                // ändert keinen bestehenden Weg, solange die Gesamtlatenz `self.latenz` gleich
                // bleibt. Seine eigene Verzögerung startet ohnehin mit Stille – kein globales
                // Stummschalten nötig.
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
                let alt_g = g.alt.and_then(|i| a.geraete.get(i));
                let alt_l = alt_g.map(|x| x.latenz).unwrap_or(0);
                if alt_l != g.latenz || sc_verz_anders(g, alt_g) {
                    return true;
                }
            }
        }
        false
    }

    /// Hat sich die Geräte-Kette eines bestehenden Kanals geändert (Gerät umgesortiert,
    /// verschoben, eingefügt, entfernt oder gerade geladen)? Dann blendet der Kern den Tausch
    /// über einen Block aus und wieder ein, damit kein hörbarer Sprung entsteht – auch bei
    /// unveränderter Latenz (OSY-96). Ohne Reservierung (Audio-Thread).
    pub fn kette_anders(&self, alt: &Graph) -> bool {
        for k in &self.kanaele {
            let Some(a) = k.alt.and_then(|j| alt.kanaele.get(j)) else {
                continue;
            };
            if k.geraete.len() != a.geraete.len() {
                return true;
            }
            for (gi, g) in k.geraete.iter().enumerate() {
                if g.alt != Some(gi) {
                    return true;
                }
                if matches!(g.art, GeraetArt::Fehlt) != matches!(a.geraete[gi].art, GeraetArt::Fehlt) {
                    return true;
                }
            }
        }
        false
    }
}

/// Haben sich die Verzögerungen am Sidechain eines Geräts geändert (vor dem Gerät, je Quelle)?
fn sc_verz_anders(g: &RtGeraet, alt: Option<&RtGeraet>) -> bool {
    if verz_d(&g.vor_verz) != alt.map(|a| verz_d(&a.vor_verz)).unwrap_or(0) {
        return true;
    }
    let Some(sc) = &g.sc else { return false };
    sc.quellen.iter().any(|q| {
        let alt_d = alt
            .and_then(|a| a.sc.as_ref())
            .and_then(|x| x.quellen.iter().find(|o| q.kanal_alt == Some(o.kanal) && o.art == q.art))
            .map(|o| verz_d(&o.verz))
            .unwrap_or(0);
        alt_d != verz_d(&q.verz)
    })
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
    /// je Kanal: IDs der Sends in der Reihenfolge von `RtKanal::sends` (für die Automation)
    pub sends: Vec<Vec<String>>,
}

pub(crate) const MASTER_ID: &str = "master";
/// Höchste Latenz eines Geräts, die ausgeglichen wird (2 s bei 48 kHz)
pub(crate) const MAX_LATENZ: usize = 96_000;

/// Aktives Drum-Kit einer Spur in der Engine (nicht bei eingefrorener Spur, OSY-32).
pub(crate) fn drumkit_live(s: &osynth_modell::Spur) -> Option<&osynth_modell::DrumKit> {
    (!s.ist_eingefroren()).then(|| s.drumkit_aktiv()).flatten()
}

/// Alle aktuell in der Engine laufenden Plugins (Spuren, aktive Drum-Kit-Zeilen, Multi-Out-Kanäle,
/// Busse, Master); eingefrorene Geräte (OSY-32) werden ausgelassen, damit weder Worker gestartet
/// noch CPU verbraucht wird.
pub(crate) fn aktive_plugins(p: &Projekt) -> impl Iterator<Item = (&str, &osynth_modell::Plugin)> {
    let spuren = p.spuren.iter().flat_map(|s| {
        s.kanal
            .geraete
            .iter()
            .filter(move |g| !s.geraet_eingefroren(g))
            .map(move |g| (s.id.as_str(), g))
    });
    let kit_zeilen = p
        .spuren
        .iter()
        .filter_map(drumkit_live)
        .flat_map(|kit| crate::drumkit::aktive_klaenge(kit).into_iter().flat_map(|kl| kl.kanal.geraete.iter().map(move |g| (kl.id.as_str(), g))));
    let neben = p
        .spuren
        .iter()
        .filter(|s| !s.ist_eingefroren())
        .flat_map(|s| s.neben_ausgaenge.iter().flat_map(|na| na.kanal.geraete.iter().map(move |g| (na.id.as_str(), g))));
    let busse = p.busse.iter().flat_map(|b| b.kanal.geraete.iter().map(move |g| (b.id.as_str(), g)));
    let master = p.master.geraete.iter().map(|g| (MASTER_ID, g));
    spuren.chain(kit_zeilen).chain(neben).chain(busse).chain(master)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Kante {
    Ausgang,
    Send(usize),
}

/// Bus-Reihenfolge und verworfene Verbindungen (Schleifen).
pub(crate) struct Routing {
    /// Bus-Indizes (im Modell) in Rechenreihenfolge
    pub reihenfolge: Vec<usize>,
    /// Bus-Ebenen (der Rechenplan entsteht in `bauen`; hier für Tests und Diagnose)
    #[allow(dead_code)]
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

/// Eine mögliche Sidechain-Quelle für ein Plugin (für das Auswahlfeld der Oberfläche).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SidechainWahl {
    /// ID der Spur bzw. des Busses
    pub kanal: String,
    pub name: String,
    pub bus: bool,
    /// Warum diese Quelle nicht geht; `None` = wählbar
    pub gesperrt: Option<String>,
}

/// Mögliche Sidechain-Quellen für das Plugin `plugin_id`: alle Spuren, dann alle Busse (der
/// Master ist keine Quelle). Quellen, die eine Schleife bilden würden (das Signal des Plugins
/// fließt über Ausgänge, Sends oder andere Sidechains in die Quelle), und der eigene Kanal sind
/// mit Grund gesperrt. Leer, wenn es das Plugin nicht gibt.
pub fn sidechain_quellen(p: &Projekt, plugin_id: &str) -> Vec<SidechainWahl> {
    let Some((ziel, _)) = p.plugins().find(|(_, g)| g.id == plugin_id) else { return Vec::new() };
    let ziel = ziel.to_string();
    // Kanten zwischen Kanälen (IDs): Ausgang (oder Summen-Stapel), Drum-Kit-Zeilen → Spur, Sends, Sidechains
    let mut kanten: HashMap<&str, Vec<&str>> = HashMap::new();
    for s in &p.spuren {
        let v = kanten.entry(s.id.as_str()).or_default();
        if let Some(eltern) = p.summen_eltern(s) {
            v.push(eltern.id.as_str());
        } else if !s.ist_ordner_stapel()
            && let Ausgang::Bus(z) = &s.kanal.ausgang
        {
            v.push(z.as_str());
        }
        v.extend(s.kanal.sends.iter().map(|x| x.ziel.as_str()));
        for g in s.kanal.geraete.iter().filter(|g| !s.geraet_eingefroren(g)) {
            for q in &g.sidechain {
                kanten.entry(q.kanal.as_str()).or_default().push(s.id.as_str());
            }
        }
        if let Some(kit) = drumkit_live(s) {
            for kl in crate::drumkit::aktive_klaenge(kit) {
                let kv = kanten.entry(kl.id.as_str()).or_default();
                kv.push(s.id.as_str());
                kv.extend(kl.kanal.sends.iter().map(|x| x.ziel.as_str()));
                for g in &kl.kanal.geraete {
                    for q in &g.sidechain {
                        kanten.entry(q.kanal.as_str()).or_default().push(kl.id.as_str());
                    }
                }
            }
        }
        if !s.ist_eingefroren() {
            for na in &s.neben_ausgaenge {
                kanten.entry(s.id.as_str()).or_default().push(na.id.as_str());
                let nv = kanten.entry(na.id.as_str()).or_default();
                if let Ausgang::Bus(z) = &na.kanal.ausgang {
                    nv.push(z.as_str());
                }
                nv.extend(na.kanal.sends.iter().map(|x| x.ziel.as_str()));
                for g in &na.kanal.geraete {
                    for q in &g.sidechain {
                        kanten.entry(q.kanal.as_str()).or_default().push(na.id.as_str());
                    }
                }
            }
        }
    }
    for b in &p.busse {
        let v = kanten.entry(b.id.as_str()).or_default();
        if let Ausgang::Bus(z) = &b.kanal.ausgang {
            v.push(z.as_str());
        }
        v.extend(b.kanal.sends.iter().map(|x| x.ziel.as_str()));
        for g in &b.kanal.geraete {
            for q in &g.sidechain {
                kanten.entry(q.kanal.as_str()).or_default().push(b.id.as_str());
            }
        }
    }
    for g in &p.master.geraete {
        for q in &g.sidechain {
            kanten.entry(q.kanal.as_str()).or_default().push(MASTER_ID);
        }
    }
    let erreicht = |von: &str, nach: &str| {
        let mut offen = vec![von];
        let mut gesehen = HashSet::new();
        while let Some(x) = offen.pop() {
            if x == nach {
                return true;
            }
            if gesehen.insert(x)
                && let Some(z) = kanten.get(x)
            {
                offen.extend(z.iter().copied());
            }
        }
        false
    };
    let zielname = p
        .spur(&ziel)
        .map(|s| s.name.clone())
        .or_else(|| p.bus(&ziel).map(|b| b.name.clone()))
        .or_else(|| {
            p.spuren
                .iter()
                .filter_map(|s| s.drumkit_aktiv().map(|kit| (s, kit)))
                .find_map(|(s, kit)| kit.klaenge.iter().find(|kl| kl.id == ziel).map(|kl| format!("{} · {}", s.name, kl.name)))
        })
        .or_else(|| {
            p.spuren
                .iter()
                .find_map(|s| s.neben_ausgaenge.iter().find(|na| na.id == ziel).map(|na| format!("{} · {}", s.name, na.name)))
        })
        .unwrap_or_else(|| "Master".into());
    let mut eintraege: Vec<(String, String, bool)> = Vec::new();
    for s in &p.spuren {
        if !s.ist_ordner_stapel() {
            eintraege.push((s.id.clone(), s.name.clone(), false));
        }
        if let Some(kit) = drumkit_live(s) {
            for kl in crate::drumkit::aktive_klaenge(kit) {
                eintraege.push((kl.id.clone(), format!("{} · {}", s.name, kl.name), false));
            }
        }
        if !s.ist_eingefroren() {
            for na in &s.neben_ausgaenge {
                eintraege.push((na.id.clone(), format!("{} · {}", s.name, na.name), false));
            }
        }
    }
    for b in &p.busse {
        eintraege.push((b.id.clone(), b.name.clone(), true));
    }
    eintraege
        .into_iter()
        .map(|(id, name, bus)| {
            let gesperrt = if id == ziel {
                Some("Das Plugin liegt auf diesem Kanal".to_string())
            } else if erreicht(&ziel, &id) {
                Some(format!("Würde eine Schleife bilden: „{zielname}“ fließt in „{name}“"))
            } else {
                None
            };
            SidechainWahl { kanal: id, name, bus, gesperrt }
        })
        .collect()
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
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) struct Stummschaltung {
    pub haupt: HashMap<String, bool>,
    /// Schlüssel: `send_schluessel(kanal_id, send_id)`
    pub sends: HashMap<String, bool>,
}

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn send_schluessel(kanal: &str, send: &str) -> String {
    format!("{kanal}/{send}")
}

impl Stummschaltung {
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn neu(p: &Projekt) -> Stummschaltung {
        Stummschaltung::neu_mit(p, &|_, k| k.stumm)
    }

    /// Wie [`Stummschaltung::neu`], die Stumm-Taste je Kanal kommt aus `stumm` (Kanal-ID, Kanal).
    /// Die Automation (OSY-21) nimmt damit Kanäle heraus, deren Stumm eine Kurve bestimmt.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn neu_mit(p: &Projekt, stumm: &dyn Fn(&str, &Kanal) -> bool) -> Stummschaltung {
        let mut haupt = HashMap::new();
        let mut sends = HashMap::new();
        Self::anwenden(
            p,
            stumm,
            |id, st| {
                haupt.insert(id.to_string(), st);
            },
            |kid, sid, st| {
                sends.insert(send_schluessel(kid, sid), st);
            },
        );
        Stummschaltung { haupt, sends }
    }

    /// Berechnet Stumm/Solo-Zustände für alle Kanäle und Sends in O(T) (ohne `format!`-Schlüssel
    /// und ohne `HashMap`-/`HashSet`-Allokationen, wenn kein Solo aktiv ist) und übergibt sie
    /// direkt an die Callbacks.
    pub fn anwenden(
        p: &Projekt,
        stumm: &dyn Fn(&str, &Kanal) -> bool,
        mut auf_haupt: impl FnMut(&str, bool),
        mut auf_send: impl FnMut(&str, &str, bool),
    ) {
        // (id, kanal, ziel_override, eltern_stumm_kanaele, ist_summe)
        struct K<'a> {
            id: &'a str,
            kanal: &'a Kanal,
            ziel_override: Option<&'a str>,
            eltern: [Option<(&'a str, &'a Kanal)>; 2],
            ist_summe: bool,
        }
        impl<'a> K<'a> {
            #[inline]
            fn ziel(&self) -> Option<&'a str> {
                self.ziel_override.or_else(|| match &self.kanal.ausgang {
                    Ausgang::Bus(z) => Some(z.as_str()),
                    Ausgang::Master => None,
                })
            }
            #[inline]
            fn stumm(&self, f: &dyn Fn(&str, &Kanal) -> bool) -> bool {
                f(self.id, self.kanal) || self.eltern.into_iter().flatten().any(|(pid, pk)| f(pid, pk))
            }
        }

        // O(T)-Eltern-Nachschlag statt O(T²) `p.ordner_eltern(s)` in der Schleife
        let hat_ordner = p.spuren.iter().any(|s| s.eltern_id.is_some());
        let spur_idx: HashMap<&str, usize> = if hat_ordner {
            p.spuren.iter().enumerate().map(|(i, s)| (s.id.as_str(), i)).collect()
        } else {
            HashMap::new()
        };
        let ordner_eltern = |s: &osynth_modell::Spur| -> Option<&osynth_modell::Spur> {
            let eid = s.eltern_id.as_deref()?;
            if eid == s.id {
                return None;
            }
            let &idx = spur_idx.get(eid)?;
            let e = &p.spuren[idx];
            e.ist_ordner().then_some(e)
        };

        let mut hat_solo = false;
        let mut alle: Vec<K> = Vec::with_capacity(p.spuren.len() + p.busse.len());
        for s in &p.spuren {
            let kit = drumkit_live(s);
            let mut hat_zeilen = false;
            let oe = ordner_eltern(s);
            let summen_eltern = oe.filter(|e| e.ist_summen_stapel());
            let eltern_ref = oe.map(|e| (e.id.as_str(), &e.kanal));
            let sp_idx = alle.len();
            hat_solo |= s.kanal.solo;
            alle.push(K {
                id: s.id.as_str(),
                kanal: &s.kanal,
                ziel_override: summen_eltern.map(|e| e.id.as_str()),
                eltern: [eltern_ref, None],
                ist_summe: s.ist_summen_stapel(),
            });
            if let Some(kit) = kit {
                for kl in crate::drumkit::aktive_klaenge_iter(kit) {
                    hat_zeilen = true;
                    hat_solo |= kl.kanal.solo;
                    alle.push(K {
                        id: kl.id.as_str(),
                        kanal: &kl.kanal,
                        ziel_override: Some(s.id.as_str()),
                        eltern: [Some((s.id.as_str(), &s.kanal)), eltern_ref],
                        ist_summe: false,
                    });
                }
            }
            if hat_zeilen {
                alle[sp_idx].ist_summe = true;
            }
            if !s.ist_eingefroren() {
                for na in &s.neben_ausgaenge {
                    hat_solo |= na.kanal.solo;
                    alle.push(K {
                        id: na.id.as_str(),
                        kanal: &na.kanal,
                        ziel_override: None,
                        eltern: [None, None],
                        ist_summe: false,
                    });
                }
            }
        }
        for b in &p.busse {
            hat_solo |= b.kanal.solo;
            alle.push(K { id: b.id.as_str(), kanal: &b.kanal, ziel_override: None, eltern: [None, None], ist_summe: true });
        }

        if !hat_solo {
            for k in &alle {
                let st = k.stumm(stumm);
                auf_haupt(k.id, st);
                for s in &k.kanal.sends {
                    auf_send(k.id, &s.id, st || s.aus);
                }
            }
        } else {
            let mut solo: HashSet<&str> = alle.iter().filter(|k| k.kanal.solo).map(|k| k.id).collect();
            // OSY-31 Ordner-Stapel: Solo auf dem Ordner schaltet alle Kinder gemeinsam auf Solo (O(T))
            let solo_ordner: HashSet<&str> = p
                .spuren
                .iter()
                .filter(|s| s.ist_ordner_stapel() && s.kanal.solo)
                .map(|s| s.id.as_str())
                .collect();
            if !solo_ordner.is_empty() {
                for kind in &p.spuren {
                    if let Some(eid) = kind.eltern_id.as_deref()
                        && solo_ordner.contains(eid)
                    {
                        solo.insert(kind.id.as_str());
                    }
                }
            }
            let summen_ids: HashSet<&str> = alle.iter().filter(|k| k.ist_summe).map(|k| k.id).collect();
            // aufwärts: was über den Ausgang in einen Solo-Summenkanal (Bus, Drum-Kit) läuft
            let mut solo_summen: HashSet<&str> = solo.iter().copied().filter(|id| summen_ids.contains(id)).collect();
            let mut hoerbar: HashSet<&str> = solo.clone();
            loop {
                let mut neu = false;
                for k in &alle {
                    if let Some(z) = k.ziel()
                        && solo_summen.contains(z)
                        && hoerbar.insert(k.id)
                    {
                        if summen_ids.contains(k.id) {
                            solo_summen.insert(k.id);
                        }
                        neu = true;
                    }
                }
                if !neu {
                    break;
                }
            }
            // abwärts: Summenkanäle/Busse hinter hörbaren Kanälen
            loop {
                let mut neu = false;
                for k in &alle {
                    let selbst = hoerbar.contains(k.id);
                    if selbst
                        && let Some(z) = k.ziel()
                        && let Some(&z) = summen_ids.get(z)
                    {
                        neu |= hoerbar.insert(z);
                    }
                    for s in &k.kanal.sends {
                        if (selbst || solo_summen.contains(s.ziel.as_str()))
                            && let Some(&z) = summen_ids.get(s.ziel.as_str())
                        {
                            neu |= hoerbar.insert(z);
                        }
                    }
                }
                if !neu {
                    break;
                }
            }
            for k in &alle {
                let selbst = hoerbar.contains(k.id);
                let st = k.stumm(stumm);
                auf_haupt(k.id, st || !selbst);
                for s in &k.kanal.sends {
                    let aktiv = selbst || solo_summen.contains(s.ziel.as_str());
                    auf_send(k.id, &s.id, st || s.aus || !aktiv);
                }
            }
        }
        auf_haupt(MASTER_ID, stumm(MASTER_ID, &p.master));
        for s in &p.master.sends {
            auf_send(MASTER_ID, &s.id, true);
        }
    }
}

/// Was der Bau von außen braucht.
pub(crate) struct BauUmgebung<'a> {
    pub generation: u64,
    pub kanal_steuer: &'a mut HashMap<String, Arc<KanalSteuerung>>,
    pub send_steuer: &'a mut HashMap<String, HashMap<String, Arc<SendSteuerung>>>,
    /// Plugin-Instanz-ID → geladener Platz
    pub plaetze: &'a dyn Fn(&str) -> Option<Arc<PluginPlatz>>,
    /// Plugin-Instanz-ID → gemeldete Latenz in Samples
    pub latenz: &'a dyn Fn(&str) -> usize,
    /// Plugin-Instanz-ID → hat das geladene Plugin einen Neben-Eingang (Sidechain)?
    pub neben: &'a dyn Fn(&str) -> bool,
    /// Plugin-Instanz-ID → Platz eines eigenen Geräts (geteilter Zustand, Rechenzeit)
    pub eigene: &'a dyn Fn(&str) -> Option<crate::eigen::EigenPlatz>,
    /// Abtastrate, mit der der Graph rechnet (eigene Geräte werden damit angelegt)
    pub abtastrate: f64,
    /// Clips einer Spur übersetzen
    pub clips: &'a mut dyn FnMut(&osynth_modell::Spur) -> ClipListe,
    /// Drum-Kit einer Spur bauen (OSY-26), `None` = die Spur hat keins
    pub kit: &'a mut dyn FnMut(&osynth_modell::Spur) -> Option<Box<crate::drumkit::RtKit>>,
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
    let spur_pos: HashMap<&str, usize> = p.spuren.iter().enumerate().map(|(i, s)| (s.id.as_str(), i)).collect();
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
        aktive_geraete: Vec<&'b osynth_modell::Plugin>,
        art: KanalArt,
        bus: Option<usize>,
        spur: Option<&'b osynth_modell::Spur>,
        eltern_spur: Option<usize>,
        /// OSY-34: `(eltern_spur_index, neben_aus_bus_index)` bei `KanalArt::NebenAusgang`
        neben_eltern: Option<(usize, usize)>,
    }
    let mut eintraege: Vec<Eintrag> = Vec::with_capacity(master + 1);
    for s in &p.spuren {
        let art = if s.art == SpurArt::Midi { KanalArt::Midi } else { KanalArt::Audio };
        let aktive_geraete = s.kanal.geraete.iter().filter(|g| !s.geraet_eingefroren(g)).collect();
        eintraege.push(Eintrag { id: &s.id, name: &s.name, kanal: &s.kanal, aktive_geraete, art, bus: None, spur: Some(s), eltern_spur: None, neben_eltern: None });
    }
    for &b in &routing.reihenfolge {
        let bus = &p.busse[b];
        let aktive_geraete = bus.kanal.geraete.iter().collect();
        eintraege.push(Eintrag { id: &bus.id, name: &bus.name, kanal: &bus.kanal, aktive_geraete, art: KanalArt::Bus, bus: Some(b), spur: None, eltern_spur: None, neben_eltern: None });
    }
    eintraege.push(Eintrag {
        id: MASTER_ID,
        name: "Master",
        kanal: &p.master,
        aktive_geraete: p.master.geraete.iter().collect(),
        art: KanalArt::Master,
        bus: None,
        spur: None,
        eltern_spur: None,
        neben_eltern: None,
    });
    // OSY-91: Zeilen-Kanäle aktiver Drum-Kits hinter dem Master anhängen. Indizes `0..ns`
    // bleiben unverändert die Spuren, der topologische Rechenplan ordnet die Zeilen automatisch
    // in Ebene 0 vor ihrer Drum-Kit-Summenspur ein.
    for (si, s) in p.spuren.iter().enumerate() {
        if let Some(kit) = drumkit_live(s) {
            for kl in crate::drumkit::aktive_klaenge(kit) {
                eintraege.push(Eintrag {
                    id: &kl.id,
                    name: &kl.name,
                    kanal: &kl.kanal,
                    aktive_geraete: kl.kanal.geraete.iter().collect(),
                    art: KanalArt::KitZeile,
                    bus: None,
                    spur: None,
                    eltern_spur: Some(si),
                    neben_eltern: None,
                });
            }
        }
    }
    // OSY-34: Zusätzliche Ausgangskanäle von Multi-Out-Instrumenten hinter dem Master anhängen.
    // Das Eltern-Instrument füllt ihre Puffer in `Kern::ketten` via `abholen_mit_neben`; danach
    // laufen sie im Rechenplan in Ebene >= Eltern + 1 mit eigenen Inserts, Sends, Fader & PDC.
    for (si, s) in p.spuren.iter().enumerate() {
        if !s.ist_eingefroren() {
            for na in &s.neben_ausgaenge {
                eintraege.push(Eintrag {
                    id: &na.id,
                    name: &na.name,
                    kanal: &na.kanal,
                    aktive_geraete: na.kanal.geraete.iter().collect(),
                    art: KanalArt::NebenAusgang,
                    bus: None,
                    spur: None,
                    eltern_spur: None,
                    neben_eltern: Some((si, na.bus)),
                });
            }
        }
    }

    let mut kanaele = Vec::with_capacity(eintraege.len());
    for (i, e) in eintraege.iter().enumerate() {
        let steuer = u.kanal_steuer.entry(e.id.to_string()).or_insert_with(|| Arc::new(KanalSteuerung::neu())).clone();
        let alt_idx = u.alt.and_then(|l| l.index.get(e.id).copied());
        let alt_geraete = alt_idx.and_then(|j| u.alt.map(|l| &l.geraete[j]));
        let mut geraete = Vec::with_capacity(e.aktive_geraete.len());
        let mut namen = Vec::new();
        for (gi, g) in e.aktive_geraete.iter().copied().enumerate() {
            // eigenes Gerät (OSY-29): Instanz hier anlegen, außerhalb des Audio-Threads
            let eigen = g.eigen.as_ref().and_then(|e| (u.eigene)(&g.id).map(|pl| (e, pl)));
            let ist_eigen = eigen.is_some();
            let (art, latenz, rechenzeit) = match eigen {
                Some((e, pl)) => (
                    GeraetArt::Eigen(Box::new(osynth_geraete::Instanz::neu(pl.geteilt, u.abtastrate, MAX_BLOCK))),
                    osynth_geraete::latenz(e, u.abtastrate),
                    Some(pl.rechenzeit_ns),
                ),
                None => {
                    let art = match (u.plaetze)(&g.id) {
                        Some(pl) => GeraetArt::Extern(pl),
                        None => GeraetArt::Fehlt,
                    };
                    (art, (u.latenz)(&g.id), None)
                }
            };
            let alt = alt_geraete.and_then(|v| v.iter().position(|(id, _)| id == &g.id));
            let latenz = latenz.min(MAX_LATENZ);
            geraete.push(RtGeraet {
                art,
                instrument: g.instrument,
                parameter: Vec::with_capacity(MAX_PARAMETER),
                anfrage: None,
                vorab: false,
                gesendet: 0,
                alt,
                latenz,
                umweg: (latenz > 0 && !g.instrument && !ist_eigen).then(|| Verzoegerung::neu(latenz)),
                rechenzeit,
                sc: None,
                vor_verz: None,
                auto_verz: 0,
                neben_aus_ziele: Vec::new(),
            });
            layout.plugin_ort.insert(g.id.clone(), (i, gi));
            namen.push((g.id.clone(), g.name.clone()));
        }
        // Ausgang und Sends
        let ziel = match e.art {
            KanalArt::Master => None,
            KanalArt::KitZeile => e.eltern_spur,
            KanalArt::NebenAusgang => Some(ziel_von(&e.kanal.ausgang)),
            _ if e.spur.is_some_and(|s| s.ist_ordner_stapel()) => None,
            _ => {
                // OSY-31: Kinder eines Summen-Stapels summieren direkt in die Ordner-Spur
                if let Some(s) = e.spur
                    && let Some(eltern) = p.summen_eltern(s)
                    && let Some(&ei) = spur_pos.get(eltern.id.as_str())
                    && ei != i
                {
                    Some(ei)
                } else {
                    let z = ziel_von(&e.kanal.ausgang);
                    let ok = e.bus.map(|b| routing.ausgang_ok(b)).unwrap_or(true);
                    (ok && z > i).then_some(z)
                }
            }
        };
        let mut sends = Vec::new();
        let mut send_ids = Vec::new();
        if e.art != KanalArt::Master {
            for (si, s) in e.kanal.sends.iter().enumerate() {
                let Some(&z) = bus_pos.get(s.ziel.as_str()) else { continue };
                if e.bus.map(|b| !routing.send_ok(b, si)).unwrap_or(false)
                    || (!matches!(e.art, KanalArt::KitZeile | KanalArt::NebenAusgang) && z <= i)
                {
                    continue;
                }
                let st = u
                    .send_steuer
                    .entry(e.id.to_string())
                    .or_default()
                    .entry(s.id.clone())
                    .or_insert_with(|| Arc::new(SendSteuerung::neu()))
                    .clone();
                sends.push(RtSend { ziel: z, steuer: st, vor_fader: s.vor_fader, glatt: 0.0, verz: None });
                send_ids.push(s.id.clone());
            }
        }
        layout.sends.push(send_ids);
        let clips = e.spur.map(|s| Box::new((u.clips)(s)));
        let kit = e.spur.and_then(|s| (u.kit)(s));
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
            abgriff_vor_fx: None,
            abgriff_vor_fader: None,
            abgriff_nach_fader: None,
            kit,
            kit_zeilen: Vec::new(),
            hat_eingaenge: e.art == KanalArt::NebenAusgang,
            auto: None,
            auto_verz: 0,
            ev: Vec::with_capacity(MAX_EVENTS),
            schutz_fund: None,
        });
        if let Some(eltern) = e.eltern_spur {
            kanaele[eltern].kit_zeilen.push(i);
            kanaele[eltern].hat_eingaenge = true;
        }
        if let Some((eltern, bus)) = e.neben_eltern
            && let Some(inst) = kanaele[eltern].geraete.iter_mut().find(|d| d.instrument)
        {
            inst.neben_aus_ziele.push((bus, i));
        }
        layout.kanal_ids.push(e.id.to_string());
        layout.kanal_namen.push(e.name.to_string());
        layout.geraete.push(namen);
        layout.index.insert(e.id.to_string(), i);
    }
    // OSY-31 / OSY-91: Alle Spuren, in die andere Kanäle summieren (Summen-Stapel, Drum-Kits),
    // als `hat_eingaenge` markieren, damit `vorab_anstossen` ihre Plugins nicht vor Ebene 0 startet.
    for i in 0..kanaele.len() {
        if let Some(z) = kanaele[i].ziel
            && z < ns
        {
            kanaele[z].hat_eingaenge = true;
        }
    }
    // Sidechain-Kanten (Quelle → Kanal des Geräts). Zuerst Summen-Stapel-Schleifen zwischen
    // Spuren aufbrechen (aus kaputten Projekten), damit der Graph streng azyklisch bleibt und
    // alle Ebenen unabhängig voneinander gerechnet werden können.
    let n = kanaele.len();
    let mut meldungen = routing.meldungen.clone();
    let mut nach: Vec<Vec<usize>> = vec![Vec::new(); n];
    for i in 0..n {
        if let Some(z) = kanaele[i].ziel {
            if z == i || erreicht_index(&nach, z, i) {
                meldungen.push(format!(
                    "Ausgang von „{}“ nach „{}“ ignoriert: würde eine Schleife bilden",
                    eintraege[i].name, eintraege[z].name
                ));
                kanaele[i].ziel = Some(master);
                if i != master {
                    nach[i].push(master);
                }
            } else {
                nach[i].push(z);
            }
        }
        for s in &kanaele[i].sends {
            if s.ziel != i && !erreicht_index(&nach, s.ziel, i) {
                nach[i].push(s.ziel);
            }
        }
    }
    // OSY-34: Multi-Out-Kanäle hängen direkt vom Eltern-Instrument ab (laufen in Ebene >= Eltern + 1)
    for (i, e) in eintraege.iter().enumerate() {
        if let Some((eltern, _)) = e.neben_eltern
            && eltern != i
            && !erreicht_index(&nach, i, eltern)
        {
            nach[eltern].push(i);
        }
    }
    // (Ziel-Kanal, Gerät, Quellkanal, Abgriff)
    let mut sc_kanten: Vec<(usize, usize, usize, Abgriff)> = Vec::new();
    for (i, e) in eintraege.iter().enumerate() {
        for (gi, g) in e.aktive_geraete.iter().copied().enumerate() {
            for q in &g.sidechain {
                let Some(&j) = layout.index.get(q.kanal.as_str()) else { continue };
                if j == master || sc_kanten.iter().any(|&(a, b, c, _)| (a, b, c) == (i, gi, j)) {
                    continue;
                }
                if j == i || erreicht_index(&nach, i, j) {
                    meldungen.push(format!(
                        "Sidechain von „{}“ für „{}“ auf „{}“ ignoriert: würde eine Schleife bilden",
                        eintraege[j].name, g.name, e.name
                    ));
                    continue;
                }
                nach[j].push(i);
                sc_kanten.push((i, gi, j, q.abgriff));
            }
        }
    }
    // Ebenen: längster Weg; Spuren ab 0, Busse ab 1, Master allein am Ende
    let mut ebene: Vec<usize> = kanaele.iter().map(|k| if k.art == KanalArt::Bus { 1 } else { 0 }).collect();
    let mut ein = vec![0usize; n];
    for v in &nach {
        for &z in v {
            ein[z] += 1;
        }
    }
    let mut offen: Vec<usize> = (0..n).filter(|&i| ein[i] == 0).collect();
    let mut k = 0;
    while k < offen.len() {
        let i = offen[k];
        k += 1;
        for &z in &nach[i] {
            ebene[z] = ebene[z].max(ebene[i] + 1);
            ein[z] -= 1;
            if ein[z] == 0 {
                offen.push(z);
            }
        }
    }
    ebene[master] = (0..n).filter(|&i| i != master).map(|i| ebene[i] + 1).max().unwrap_or(0);
    let mut plan: Vec<usize> = (0..n).collect();
    plan.sort_by_key(|&i| (ebene[i], i));
    let mut ebenen: Vec<Range<usize>> = Vec::new();
    let mut a = 0;
    while a < n {
        let mut b = a;
        while b < n && ebene[plan[b]] == ebene[plan[a]] {
            b += 1;
        }
        ebenen.push(a..b);
        a = b;
    }
    // Abgriffe und Sidechains der Geräte
    let mut abgriffe: Vec<RtAbgriff> = Vec::new();
    for &(i, gi, j, art) in &sc_kanten {
        // nur Plugins mit Neben-Eingang bekommen das Signal (die Kante zählt trotzdem für den Plan,
        // damit sich die Reihenfolge nicht ändert, sobald das Plugin geladen ist)
        // (eigene Geräte haben immer einen Neben-Eingang)
        if !matches!(kanaele[i].geraete[gi].art, GeraetArt::Eigen(_)) && !(u.neben)(&eintraege[i].aktive_geraete[gi].id) {
            continue;
        }
        let fx_start = kanaele[j].geraete.iter().take_while(|g| g.instrument).count();
        let platz = match art {
            Abgriff::VorEffekten => &mut kanaele[j].abgriff_vor_fx,
            Abgriff::VorFader => &mut kanaele[j].abgriff_vor_fader,
            Abgriff::NachFader => &mut kanaele[j].abgriff_nach_fader,
        };
        let ai = *platz.get_or_insert_with(|| {
            abgriffe.push(RtAbgriff { stufe: fx_start, buf: puffer() });
            abgriffe.len() - 1
        });
        let kanal_alt = kanaele[j].alt;
        let sc = kanaele[i].geraete[gi].sc.get_or_insert_with(|| RtSidechain { quellen: Vec::new(), buf: puffer() });
        sc.quellen.push(RtScQuelle { abgriff: ai, kanal: j, kanal_alt, art, verz: None });
    }
    // Latenzausgleich: Ankunft je Kanal = späteste Ankunft seiner Eingänge + Latenz seiner Kette.
    // Jeder Weg in einen Kanal wird auf dessen späteste Ankunft verzögert. In Planreihenfolge
    // sind alle Eingänge und Sidechain-Quellen eines Kanals vorher fertig, also reicht ein
    // Durchgang. Am Gerät mit Sidechain: kommt eine Quelle später als das eigene Signal, wird das
    // eigene Signal vor dem Gerät verzögert (`vor_verz`), jede frühere Quelle auf die gemeinsame Zeit.
    let mut ankunft = vec![0usize; n];
    let mut ab = vec![0usize; n];
    // Zeit je Abgriff
    let mut abgriff_zeit = vec![0usize; abgriffe.len()];
    for &i in &plan {
        let mut t = ankunft[i];
        let fx_start = kanaele[i].geraete.iter().take_while(|g| g.instrument).count();
        for gi in 0..kanaele[i].geraete.len() {
            if gi == fx_start
                && let Some(a) = kanaele[i].abgriff_vor_fx
            {
                abgriff_zeit[a] = t;
            }
            if let Some(sc) = kanaele[i].geraete[gi].sc.as_ref() {
                let spaeteste = sc.quellen.iter().map(|q| abgriff_zeit[q.abgriff]).max().unwrap_or(0);
                let g = &mut kanaele[i].geraete[gi];
                // Ein Instrument bekommt Noten ohne Verzögerung; sein Signal lässt sich nicht
                // nach hinten schieben. Dann nur die früheren Quellen angleichen.
                if spaeteste > t && !g.instrument {
                    g.vor_verz = Some(Verzoegerung::neu((spaeteste - t).min(MAX_LATENZ)));
                    t += (spaeteste - t).min(MAX_LATENZ);
                }
                if let Some(sc) = g.sc.as_mut() {
                    for q in sc.quellen.iter_mut() {
                        let d = t.saturating_sub(abgriff_zeit[q.abgriff]).min(MAX_LATENZ);
                        q.verz = (d > 0).then(|| Verzoegerung::neu(d));
                    }
                }
            }
            kanaele[i].geraete[gi].auto_verz = t;
            t += kanaele[i].geraete[gi].latenz;
            // OSY-34: Neben-Ausgänge verlassen das Instrument zeitgleich mit dem Hauptausgang
            // (vor den Nach-Instrument-Effekten der Eltern-Spur)
            for &(_, zi) in &kanaele[i].geraete[gi].neben_aus_ziele {
                ankunft[zi] = ankunft[zi].max(t);
            }
        }
        kanaele[i].auto_verz = t;
        let k = &kanaele[i];
        if fx_start >= k.geraete.len()
            && let Some(a) = k.abgriff_vor_fx
        {
            abgriff_zeit[a] = t;
        }
        for a in [k.abgriff_vor_fader, k.abgriff_nach_fader].into_iter().flatten() {
            abgriff_zeit[a] = t;
        }
        ab[i] = t;
        if let Some(z) = k.ziel {
            ankunft[z] = ankunft[z].max(ab[i]);
        }
        for s in &k.sends {
            ankunft[s.ziel] = ankunft[s.ziel].max(ab[i]);
        }
    }
    for (i, k) in kanaele.iter_mut().enumerate() {
        if let Some(z) = k.ziel {
            let d = ankunft[z].saturating_sub(ab[i]).min(MAX_LATENZ);
            k.aus_verz = (d > 0).then(|| Verzoegerung::neu(d));
        }
        for s in k.sends.iter_mut() {
            let d = ankunft[s.ziel].saturating_sub(ab[i]).min(MAX_LATENZ);
            s.verz = (d > 0).then(|| Verzoegerung::neu(d));
        }
    }
    let latenz = ab[master];
    #[cfg(debug_assertions)]
    {
        let mut gesehen = vec![false; kanaele.len()];
        for &i in &plan {
            debug_assert!(!std::mem::replace(&mut gesehen[i], true), "Doppelter Kanalindex {i} im Rechenplan");
        }
    }
    let n_kanaele = kanaele.len();
    let g = Graph {
        generation: u.generation,
        kanaele,
        n_spuren: ns,
        plan,
        ebenen,
        master,
        abgriffe,
        parallel_jobs: Vec::with_capacity(n_kanaele),
        ohne_rampe: false,
        latenz,
    };
    (Box::new(g), layout, meldungen)
}

/// Führt ein Weg von Kanal `von` zu Kanal `nach` (Indizes, Kanten `kanten[i]` = Ziele von `i`)?
fn erreicht_index(kanten: &[Vec<usize>], von: usize, nach: usize) -> bool {
    let mut offen = vec![von];
    let mut gesehen = vec![false; kanten.len()];
    while let Some(i) = offen.pop() {
        if i == nach {
            return true;
        }
        if !std::mem::replace(&mut gesehen[i], true) {
            offen.extend(kanten[i].iter().copied());
        }
    }
    false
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

    #[test]
    fn verzoegerung_chunked_und_rampe_durch_addieren_exakt() {
        for d in [1usize, 7, 16, 256, 513] {
            for n in [1usize, 5, 16, 17, 128, 300] {
                let mut v_durch = Verzoegerung::neu(d);
                let mut v_add = Verzoegerung::neu(d);
                let mut v_rampe = Verzoegerung::neu(d);
                let mut ref_buf = [vec![0.0f32; d], vec![0.0f32; d]];
                let mut ref_pos = 0usize;
                let mut ref_r_buf = [vec![0.0f32; d], vec![0.0f32; d]];
                let mut ref_r_pos = 0usize;

                for blk in 0..8usize {
                    let ql: Vec<f32> = (0..n).map(|i| ((blk * n + i) as f32 * 0.13).sin()).collect();
                    let qr: Vec<f32> = (0..n).map(|i| ((blk * n + i) as f32 * 0.17).cos()).collect();

                    // 1. durch + durch_addieren gegen Einzel-Sample-Referenz
                    let mut dl = ql.clone();
                    let mut dr = qr.clone();
                    v_durch.durch(&mut dl, &mut dr);
                    let mut zl = vec![0.5f32; n];
                    let mut zr = vec![-0.25f32; n];
                    v_add.durch_addieren(&ql, &qr, &mut zl, &mut zr);
                    let mut r_dl = vec![0.0f32; n];
                    let mut r_dr = vec![0.0f32; n];
                    let mut r_zl = vec![0.5f32; n];
                    let mut r_zr = vec![-0.25f32; n];
                    for i in 0..n {
                        let a = ref_buf[0][ref_pos];
                        let b = ref_buf[1][ref_pos];
                        ref_buf[0][ref_pos] = ql[i];
                        ref_buf[1][ref_pos] = qr[i];
                        ref_pos = (ref_pos + 1) % d;
                        r_dl[i] = a;
                        r_dr[i] = b;
                        r_zl[i] += a;
                        r_zr[i] += b;
                    }
                    assert_eq!(dl, r_dl, "durch L d={d} n={n} blk={blk}");
                    assert_eq!(dr, r_dr, "durch R d={d} n={n} blk={blk}");
                    assert_eq!(zl, r_zl, "durch_addieren L d={d} n={n} blk={blk}");
                    assert_eq!(zr, r_zr, "durch_addieren R d={d} n={n} blk={blk}");

                    // 2. rampe_durch_addieren (konstant 0, konstant 0.5, Rampe) gegen 4-Pass-Referenz
                    let (von, nach) = match blk % 3 {
                        0 => (0.0f32, 0.0f32),
                        1 => (0.5f32, 0.5f32),
                        _ => (0.2f32, 0.8f32),
                    };
                    let mut rzl = vec![0.1f32; n];
                    let mut rzr = vec![-0.1f32; n];
                    v_rampe.rampe_durch_addieren(&ql, &qr, &mut rzl, &mut rzr, von, nach);
                    let mut exp_l = vec![0.1f32; n];
                    let mut exp_r = vec![-0.1f32; n];
                    let step = (nach - von) / n as f32;
                    for i in 0..n {
                        let g = if von == nach { nach } else { von + step * (i + 1) as f32 };
                        exp_l[i] += ref_r_buf[0][ref_r_pos];
                        exp_r[i] += ref_r_buf[1][ref_r_pos];
                        ref_r_buf[0][ref_r_pos] = if von == 0.0 && nach == 0.0 { 0.0 } else { ql[i] * g };
                        ref_r_buf[1][ref_r_pos] = if von == 0.0 && nach == 0.0 { 0.0 } else { qr[i] * g };
                        ref_r_pos = (ref_r_pos + 1) % d;
                    }
                    assert_eq!(rzl, exp_l, "rampe_durch_addieren L d={d} n={n} blk={blk}");
                    assert_eq!(rzr, exp_r, "rampe_durch_addieren R d={d} n={n} blk={blk}");
                }
            }
        }
    }
}
