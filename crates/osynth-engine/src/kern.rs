//! Der Audio-Kern: ein Block pro Aufruf von [`Kern::prozess`].
//!
//! Denselben Kern benutzen der JACK-Callback, der Leerlauf ohne Audio-Gerät, der Export und
//! die Tests. Er reserviert keinen Speicher, nimmt keine Sperre und macht kein I/O; er spricht
//! nur über lock-freie Ringe (`rtrb`) und Atomics mit der Steuerung.
//!
//! Ablauf eines Blocks:
//! 1. Nachrichten (neuer Graph, Clips, Transport-Werte, Befehle, Parameter, Vorhören)
//! 2. Quellen, in Stücken zwischen Loop-Sprüngen: Audioclips, Noten, Metronom, Aufnahme
//! 3. Live-MIDI an aufnahmebereite Spuren
//! 4. Geräte-Ketten der Spuren (alle Spuren parallel, Stufe für Stufe), dann Fader, Pan, Sends
//! 5. Busse Ebene für Ebene genauso, dann der Master
//! 6. Metronom, Ausgangsschutz, Ausgangspegel mit Einblendung
use crate::clips::midi_ev;
use crate::gemeinsam::*;
use crate::graph::{GeraetArt, Graph, KanalArt, RtAbgriff, RtKanal};
use crate::metronom::Metronom;
use crate::zeit::{Zeitachse, pan_faktoren, rampe_addieren, rampe_anwenden};
use osynth_ipc::{Ev, Transport};
use rtrb::{Consumer, Producer};
use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::Ordering;

/// Zeiger-Hülle für streng disjunkte Kanal-Zugriffe in parallelen DAG-Ebenen.
#[derive(Clone, Copy)]
struct KanalZeiger(*mut RtKanal);
unsafe impl Send for KanalZeiger {}
unsafe impl Sync for KanalZeiger {}

impl KanalZeiger {
    #[inline]
    unsafe fn get(&self, idx: usize) -> &mut RtKanal {
        unsafe { &mut *self.0.add(idx) }
    }
}

/// Schalter nur für Messläufe (Gegenprobe zu OSY-90, [`crate::plugins_vorab_anstossen`]):
/// `false` = wie vor OSY-90, Plugins späterer Ebenen erst in ihrer Ebene anstoßen.
pub(crate) static VORAB: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Wie lange der Kern auf Plugin-Prozesse wartet.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Frist {
    /// Echtzeit: Anteil der Blockdauer (alle Stufen zusammen), danach ohne das Plugin
    Anteil(f64),
    /// Offline: feste Wartezeit je Gerät in ns
    Fest(u64),
}

#[derive(Clone, Debug)]
pub(crate) struct KernOptionen {
    pub frist: Frist,
    pub eingaenge: usize,
    pub ausgang_db: f64,
    pub einblenden: bool,
    pub klick: bool,
    /// Kopfhörer-Modus: fester Deckel am Ausgang (Schutzgrenze separat über `schutz_grenze_db`)
    pub kopfhoerer: bool,
    pub deckel_db: f64,
    /// Grenze des Ausgangsschutzes am Master, dBFS (Standard +18 dBFS)
    pub schutz_grenze_db: f64,
    /// Auto-Input-Monitoring (Logic): R ohne I hört den Eingang nur während der Aufnahme
    pub auto_mithoeren: bool,
}

/// Laufender Recorder-Zustand eines Samplers im Audio-Thread (`Copy`, null Allokationen).
#[derive(Clone, Copy, Debug)]
struct SamplerRecLauf {
    befehl: SamplerAufnahmeBefehl,
    laeuft: bool,
    frames: u64,
}

pub(crate) struct Kern {
    sr: f64,
    opt: KernOptionen,
    graph: Option<Box<Graph>>,
    ein: Consumer<ZuKern>,
    aus: Producer<VonKern>,
    pub(crate) anzeige: Arc<Anzeige>,
    tw: TransportWerte,
    zeit: Box<Zeitachse>,
    pos: i64,
    spielt: bool,
    // Aufnahme
    aufnahme_an: bool,
    aufnahme_ab: i64,
    aufnahme_laeuft: bool,
    einzaehlen_bis: Option<i64>,
    rec_frames: u64,
    rec_daten: Option<Producer<f32>>,
    /// Sampler-Recorder (OSY-99 / OSY-74): schreibt nur während laufender Aufnahme in eigenen Ring
    sampler_rec: Option<SamplerRecLauf>,
    sampler_rec_daten: Option<Producer<f32>>,
    lautheit: Option<Producer<f32>>,
    metronom: Metronom,
    schutz: bool,
    /// aktuelle Grenze des Ausgangsschutzes am Master (linear, aus `schutz_grenze_db`)
    schutz_grenze: f32,
    einblend: f32,
    einblend_schritt: f32,
    /// aktueller Ausgangsfaktor (Konfig-Pegel × Deckel), läuft weich auf `ausgang_ziel`
    ausgang_faktor: f32,
    ausgang_ziel: f32,
    ausgang_basis: f32,
    kopfhoerer: bool,
    /// Spur (Index), die gerade das Live-MIDI bekommt, und die dort gehaltenen Noten
    live_kanal: Option<usize>,
    live_noten: [u128; 16],
    live_pedal: u16,
    noten_aus: Option<u32>,
    /// Latenz der Plugins bis zum Master (aus dem Graphen), Samples
    latenz: usize,
    /// wo die Quellen zuletzt angefangen haben (Start, Sprung, Loop): früher kann das Gehörte nicht liegen
    spiel_start: i64,
    /// Graph, der nach dem Ausblenden kommt, und ob sich Verzögerungen geändert haben
    /// (`true` = neue Verzögerungen erst füllen, `false` = sofort wieder einblenden).
    wartend: Option<(Box<Graph>, bool)>,
    /// −1 = diesen Block ausblenden, +1 = einblenden
    blende: i8,
    /// nach einem Latenz-Tausch still, bis die neuen Verzögerungen gefüllt sind (Samples)
    stumm_rest: usize,
    /// Aufnahme-Latenzausgleich des Audio-Geräts (Audio, MIDI), Samples
    aufnahme_versatz: (i64, i64),
    auto_mithoeren: bool,
    vorhoeren: [(usize, u8, u8, u8); MAX_VORHOEREN],
    n_vorhoeren: usize,
    /// Samples vorhören (OSY-20), hinter dem Master vor dem Ausgangsschutz
    sample_vorhoeren: crate::vorhoeren::KernVorhoeren,
    /// Stücke des laufenden Blocks: (Offset im Block, Sample der Zeitachse, Länge)
    stuecke: [(usize, i64, usize); MAX_STUECKE],
    n_stuecke: usize,
    /// Die Drum-Kits blenden in diesem Block aus: Der Ausgangsschutz hat ausgelöst oder wird
    /// freigegeben. Stop und Springen setzen es seit st-m-04 nicht mehr (One-Shots klingen aus).
    kit_stopp: bool,
    /// welche Stelle der Zeitachse wann aus den Quellen kam (Automation mit Latenzausgleich, OSY-21)
    auto_zeit: crate::automation::Zeitspur,
    /// Varispeed wie eine Bandmaschine (OSY-22); `None` nur, solange `prozess` es ausgeliehen hat
    band: Option<Box<crate::band::Bandlauf>>,
    /// Auslastung je Block (OSY-90)
    lastmesser: crate::last::Lastmesser,
    /// Fester Echtzeit-Worker-Pool für parallele eigene Geräte & Quellen je DAG-Ebene
    pool: crate::pool::DspPool,
}

fn ausgang_ziel(o: &KernOptionen) -> f32 {
    let basis = osynth_modell::db_zu_faktor(o.ausgang_db).min(1.0) as f32;
    if o.kopfhoerer { basis * osynth_modell::db_zu_faktor(o.deckel_db).min(1.0) as f32 } else { basis }
}

/// Weiche Änderung des Ausgangsfaktors: ganz auf/zu in 50 ms
const AUSGANG_RAMPE_S: f64 = 0.05;

fn melden(aus: &mut Producer<VonKern>, m: VonKern) {
    if let Err(rtrb::PushError::Full(m)) = aus.push(m) {
        // Nie im Audio-Thread freigeben. Läuft der Rückweg über, bleibt der Speicher liegen.
        if let VonKern::Muell(x) = m {
            std::mem::forget(x);
        }
    }
}

#[inline]
fn pruefen(l: &[f32], r: &[f32], grenze: f32) -> Option<(SchutzArt, f32)> {
    let mut sp = 0f32;
    for &x in l.iter().chain(r.iter()) {
        if x.is_nan() {
            return Some((SchutzArt::NaN, 0.0));
        }
        if x.is_infinite() {
            return Some((SchutzArt::Inf, 0.0));
        }
        let a = x.abs();
        if a > sp {
            sp = a;
        }
    }
    (sp > grenze).then_some((SchutzArt::Pegel, sp))
}

impl Kern {
    #[allow(clippy::too_many_arguments, dead_code)]
    pub fn neu(
        sr: u32,
        opt: KernOptionen,
        ein: Consumer<ZuKern>,
        aus: Producer<VonKern>,
        anzeige: Arc<Anzeige>,
        rec_daten: Option<Producer<f32>>,
        sampler_rec_daten: Option<Producer<f32>>,
        lautheit: Option<Producer<f32>>,
    ) -> Kern {
        Kern::neu_mit_pool(sr, opt, ein, aus, anzeige, rec_daten, sampler_rec_daten, lautheit, true)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn neu_mit_pool(
        sr: u32,
        opt: KernOptionen,
        ein: Consumer<ZuKern>,
        aus: Producer<VonKern>,
        anzeige: Arc<Anzeige>,
        rec_daten: Option<Producer<f32>>,
        sampler_rec_daten: Option<Producer<f32>>,
        lautheit: Option<Producer<f32>>,
        mit_pool: bool,
    ) -> Kern {
        let srf = sr as f64;
        let tw = TransportWerte::default();
        let einblend_schritt = (1.0 / (srf * EINBLENDEN_S)) as f32;
        let auto = opt.auto_mithoeren;
        let schutz_grenze = schutz_grenze_faktor(opt.schutz_grenze_db);
        Kern {
            sr: srf,
            ausgang_faktor: ausgang_ziel(&opt),
            ausgang_ziel: ausgang_ziel(&opt),
            ausgang_basis: osynth_modell::db_zu_faktor(opt.ausgang_db).min(1.0) as f32,
            kopfhoerer: opt.kopfhoerer,
            live_kanal: None,
            live_noten: [0; 16],
            live_pedal: 0,
            einblend: if opt.einblenden { 0.0 } else { 1.0 },
            opt,
            graph: None,
            ein,
            aus,
            anzeige,
            zeit: Box::new(Zeitachse::neu(srf, tw.tempo)),
            tw,
            pos: 0,
            spielt: false,
            aufnahme_an: false,
            aufnahme_ab: 0,
            aufnahme_laeuft: false,
            einzaehlen_bis: None,
            rec_frames: 0,
            rec_daten,
            sampler_rec: None,
            sampler_rec_daten,
            lautheit,
            metronom: Metronom::neu(srf),
            schutz: false,
            schutz_grenze,
            einblend_schritt,
            noten_aus: None,
            latenz: 0,
            spiel_start: 0,
            wartend: None,
            blende: 0,
            stumm_rest: 0,
            aufnahme_versatz: (0, 0),
            auto_mithoeren: auto,
            vorhoeren: [(0, 0, 0, 0); MAX_VORHOEREN],
            n_vorhoeren: 0,
            sample_vorhoeren: crate::vorhoeren::KernVorhoeren::neu(),
            stuecke: [(0, 0, 0); MAX_STUECKE],
            n_stuecke: 0,
            kit_stopp: false,
            auto_zeit: crate::automation::Zeitspur::neu(),
            band: Some(Box::new(crate::band::Bandlauf::neu())),
            lastmesser: crate::last::Lastmesser::default(),
            pool: if mit_pool { crate::pool::DspPool::neu() } else { crate::pool::DspPool::ohne_worker() },
        }
    }

    /// Einen Block rechnen. `eingang` = Audio-Eingänge (für die Aufnahme), `midi` = MIDI-Eingang
    /// dieses Blocks, `aus_l`/`aus_r` = Ausgang. Höchstens [`MAX_BLOCK`] Samples.
    ///
    /// Mit Varispeed als Bandmaschine (OSY-22) rechnet der Kern intern mehr oder weniger Samples
    /// und der Ausgang wird umgerechnet (`band.rs`); sonst geht es direkt in den Ausgang.
    pub fn prozess(&mut self, n: usize, eingang: &[&[f32]], midi: &[MidiEin], aus_l: &mut [f32], aus_r: &mut [f32]) {
        // Denormal-Schutz (FTZ/DAZ) für den ganzen Block: Filter und Hüllkurven der eigenen
        // Geräte laufen bei Stille sonst in denormale Zahlen. Gilt für JACK, Leerlauf, Export
        // und Prüfstand; am Ende des Blocks ist der Thread wieder wie vorher.
        let _schutz = osynth_geraete::bausteine::denormal::Schutz::an();
        let t0 = jetzt_ns();
        let n = n.min(MAX_BLOCK).min(aus_l.len()).min(aus_r.len());
        // Frist und CPU-Messung gelten einmal für den echten Audio-Block `n` (W3b), nicht pro
        // internem Teilblock der Bandmaschine.
        let frist_ende = match self.opt.frist {
            Frist::Anteil(a) => Some(t0 + (n as f64 / self.sr * 1e9 * a) as u64),
            Frist::Fest(_) => None,
        };
        // Nachrichten zuerst: Eine neue Geschwindigkeit gilt schon für diesen Block
        self.nachrichten();
        let Some(mut band) = self.band.take() else {
            self.prozess_innen(n, eingang, midi, aus_l, aus_r, frist_ende, false);
            self.ausgang_abschluss(n, aus_l, aus_r, true);
            self.anzeige_setzen(n, t0);
            return;
        };
        if band.aus() {
            self.band = Some(band);
            self.prozess_innen(n, eingang, midi, aus_l, aus_r, frist_ende, false);
            self.ausgang_abschluss(n, aus_l, aus_r, true);
            self.anzeige_setzen(n, t0);
            return;
        }
        let bedarf = band.bedarf(n);
        band.eingang_umrechnen(n, bedarf, eingang, midi);
        let mut fertig = 0;
        // W3c: Bei `bedarf == 0` keinen 0-Frame-Block rechnen (sonst gehen Clip-Überblendungen verloren)
        while fertig < bedarf {
            let m = (bedarf - fertig).min(MAX_BLOCK);
            let (l, r, eingaenge, alle_noten) = band.teile(m);
            let mut ein: [&[f32]; MAX_EINGAENGE] = [&[]; MAX_EINGAENGE];
            let k = eingang.len().min(MAX_EINGAENGE);
            for (z, q) in ein.iter_mut().zip(eingaenge.iter()).take(k) {
                *z = &q[fertig..fertig + m];
            }
            // MIDI dieses Teils (Offsets ab Teilanfang) ohne Reservierung auf den Stapel
            let mut noten = [MidiEin::default(); 64];
            let mut n_noten = 0;
            for e in alle_noten.iter() {
                let o = e.offset as usize;
                if o >= fertig && o < fertig + m && n_noten < noten.len() {
                    noten[n_noten] = MidiEin { offset: (o - fertig) as u32, ..*e };
                    n_noten += 1;
                }
            }
            self.prozess_innen(m, &ein[..k], &noten[..n_noten], l, r, frist_ende, true);
            // NaN/Inf darf den FIR-Verlauf der Bandmaschine nie vergiften
            if let Some((art, wert)) = pruefen(&l[..m], &r[..m], KANAL_GRENZE) {
                if !self.schutz {
                    let (generation, master) = self.graph.as_deref().map(|g| (g.generation, g.master)).unwrap_or((0, 0));
                    let msg = SchutzMeldung { generation, kanal: master, geraet: None, art, wert };
                    melden(&mut self.aus, VonKern::Schutz(msg));
                }
                self.schutz_ausloesen();
            }
            if self.schutz {
                l[..m].fill(0.0);
                r[..m].fill(0.0);
            }
            band.angehaengt(m);
            fertig += m;
        }
        band.ausgeben(&mut aus_l[..n], &mut aus_r[..n]);
        self.band = Some(band);
        // W3a: Ausgangsschutz, Kopfhörer-Deckel, Blenden und Lautheit laufen hinter der
        // Bandmaschine auf dem echten Ausgangsblock `n`, damit auch Gibbs-Überschwinger des
        // Sinc-Resamplers niemals Schutz oder Deckel umgehen können.
        self.ausgang_abschluss(n, aus_l, aus_r, false);
        self.anzeige_setzen(n, t0);
    }

    /// Ein Block des Kerns (bis zum Master-Puffer; Abschluss in [`Self::ausgang_abschluss`]).
    #[allow(clippy::too_many_arguments)]
    fn prozess_innen(
        &mut self,
        n: usize,
        eingang: &[&[f32]],
        midi: &[MidiEin],
        aus_l: &mut [f32],
        aus_r: &mut [f32],
        frist_ende: Option<u64>,
        klick_innen: bool,
    ) {
        let n = n.min(MAX_BLOCK).min(aus_l.len()).min(aus_r.len());
        if n == 0 {
            return;
        }
        let Some(mut g) = self.graph.take() else {
            aus_l[..n].fill(0.0);
            aus_r[..n].fill(0.0);
            if self.spielt {
                self.pos += n as i64;
            }
            return;
        };
        for k in g.kanaele.iter_mut() {
            k.buf[0][..n].fill(0.0);
            k.buf[1][..n].fill(0.0);
            k.midi.ev.clear();
        }
        for a in g.abgriffe.iter_mut() {
            a.buf[0][..n].fill(0.0);
            a.buf[1][..n].fill(0.0);
        }
        if let Some(o) = self.noten_aus.take() {
            for k in g.kanaele[..g.n_spuren].iter_mut() {
                k.midi.alle_aus(o);
            }
        }
        for i in 0..self.n_vorhoeren {
            let (kanal, st, d1, d2) = self.vorhoeren[i];
            if kanal < g.n_spuren {
                let _ = schieben(&mut g.kanaele[kanal].midi.ev, midi_ev(0, st, d1, d2));
            }
        }
        self.n_vorhoeren = 0;
        let transport = self.transport_info();
        for k in g.kanaele[..g.n_spuren].iter_mut() {
            if k.alt_clips.is_some() {
                k.xbuf[0][..n].fill(0.0);
                k.xbuf[1][..n].fill(0.0);
            }
        }
        self.quellen(&mut g, n, eingang);
        self.auto_zeit.block(n, &self.stuecke[..self.n_stuecke], self.pos);
        // getauschte Clip-Listen über diesen Block überblenden (kein Knacken), alte freigeben
        let ohne_rampe = g.ohne_rampe;
        for k in g.kanaele[..g.n_spuren].iter_mut() {
            let Some(alt) = k.alt_clips.take() else { continue };
            // vor dem ersten gerechneten Block gibt es nichts, wovon überzublenden wäre
            if !ohne_rampe && (!alt.audio.is_empty() || k.clips.as_ref().is_some_and(|c| !c.audio.is_empty())) {
                let d = 1.0 / n as f32;
                for c in 0..2 {
                    for i in 0..n {
                        let w = (i + 1) as f32 * d;
                        k.buf[c][i] = k.xbuf[c][i] * (1.0 - w) + k.buf[c][i] * w;
                    }
                }
            }
            melden(&mut self.aus, VonKern::Muell(Muell::Clips(alt)));
        }
        self.mithoeren(&mut g, n, eingang);
        self.sampler_aufnahme(&mut g, n, eingang);
        self.midi_eingang(&mut g, n, midi);
        let kit_stopp = std::mem::take(&mut self.kit_stopp);
        for si in 0..g.n_spuren {
            g.kanaele[si].midi.sortieren();
            // OSY-26 / OSY-91: das eingebaute Drum-Kit spielt die Noten der Spur.
            // Mit Zeilen-Kanälen schreibt jeder Klang in seinen eigenen Kanalzug (ab `g.master + 1`),
            // der danach im Rechenplan in die Drum-Kit-Summenspur gemischt wird.
            if let Some(mut kit) = g.kanaele[si].kit.take() {
                let aus = &mut self.aus;
                if g.kanaele[si].kit_zeilen.is_empty() {
                    let k = &mut g.kanaele[si];
                    let [l, r] = &mut k.buf;
                    kit.rendern(&k.midi.ev, &mut l[..n], &mut r[..n], kit_stopp, &mut |d| melden(aus, VonKern::Muell(Muell::Kit(d))));
                } else {
                    let basis = g.master + 1;
                    let (haupt, neben) = g.kanaele.split_at_mut(basis);
                    let spur = &mut haupt[si];
                    let [fl, fr] = &mut spur.buf;
                    kit.rendern_getrennt(
                        &spur.midi.ev,
                        &spur.kit_zeilen,
                        basis,
                        neben,
                        &mut fl[..n],
                        &mut fr[..n],
                        kit_stopp,
                        &mut |d| melden(aus, VonKern::Muell(Muell::Kit(d))),
                    );
                }
                g.kanaele[si].kit = Some(kit);
            }
        }
        // Plugins späterer Ebenen, die von keinem anderen Kanal abhängen, schon jetzt anstoßen
        if VORAB.load(Ordering::Relaxed) {
            self.vorab_anstossen(&mut g, n, &transport, frist_ende);
        }
        // Rechenplan: Ebene für Ebene (ohne Sidechain: alle Spuren, Bus-Ebenen, Master)
        for e in 0..g.ebenen.len() {
            let b = g.ebenen[e].clone();
            // Kaputte Quellen/Eingänge (NaN/Inf/+60 dBFS) abfangen, bevor sie ein Gerät erreichen
            for j in b.clone() {
                let i = g.plan[j];
                self.kanal_pruefen(&mut g, i, n);
            }
            self.ketten(&mut g, b.clone(), n, &transport, frist_ende);
            let mut sampler_mithoert_kanal = None;
            if let Some(sr) = self.sampler_rec
                && sr.befehl.mithoeren
                && g.generation == sr.befehl.generation
                && b.clone().any(|j| g.plan[j] == sr.befehl.kanal)
                && let Some(k) = g.kanaele.get_mut(sr.befehl.kanal)
            {
                let e = sr.befehl.erster as usize;
                let ch = sr.befehl.anzahl.clamp(1, 2) as usize;
                let q0 = eingang.get(e).map(|x| &x[..n.min(x.len())]);
                let q1 = if ch == 2 { eingang.get(e + 1).map(|x| &x[..n.min(x.len())]) } else { q0 };
                for (c, q) in [q0, q1].into_iter().enumerate() {
                    if let Some(q) = q {
                        for (z, x) in k.buf[c][..q.len()].iter_mut().zip(q) {
                            *z += *x;
                        }
                    }
                }
                sampler_mithoert_kanal = Some(sr.befehl.kanal);
            }
            for j in b {
                let i = g.plan[j];
                // Nur prüfen, wenn Sampler-Mithören frische Eingangsdaten auf diesen Kanal gelegt hat;
                // Quellen und Geräteausgänge wurden vor bzw. in `ketten` bereits geprüft.
                if sampler_mithoert_kanal == Some(i) {
                    self.kanal_pruefen(&mut g, i, n);
                }
                let a = g.kanaele[i].abgriff_vor_fader;
                abgriff_fuellen(&mut g, i, n, a);
                // mit Automation (OSY-21) in Stücken, sonst wie bisher in einem
                crate::automation::kanal_mischen(&mut g, i, n, &self.auto_zeit, &self.zeit);
            }
        }
        let m = &g.kanaele[g.master];
        aus_l[..n].copy_from_slice(&m.buf[0][..n]);
        aus_r[..n].copy_from_slice(&m.buf[1][..n]);
        if klick_innen && self.opt.klick {
            self.metronom.rendern(&mut aus_l[..n], &mut aus_r[..n], self.tw.klick_faktor);
        }
        g.ohne_rampe = false;
        self.graph = Some(g);
    }

    /// Test: Vorhör-Puffer direkt einlegen (an Dekodieren und Steuerung vorbei).
    #[cfg(test)]
    pub(crate) fn vorhoeren_einlegen(&mut self, p: Box<crate::vorhoeren::VorhoerPuffer>) {
        let aus = &mut self.aus;
        self.sample_vorhoeren.setzen(Some(p), &self.anzeige, &mut |m| melden(aus, m));
    }

    fn graph_tauschen(&mut self, mut neu: Box<Graph>) {
        if let Some(mut alt) = self.graph.take() {
                        neu.uebernehmen(&mut alt);
                        // voriger Graph nie gerechnet: auch dieser startet ohne Rampe
                        neu.ohne_rampe = alt.ohne_rampe;
                        melden(&mut self.aus, VonKern::Muell(Muell::Graph(alt)));
                    } else {
                        neu.ohne_rampe = true;
                    }
                    self.live_kanal = self.live_kanal.and_then(|j| neu.kanaele.iter().position(|k| k.alt == Some(j)));
                    if self.live_kanal.is_none() {
                        self.live_noten = [0; 16];
                        self.live_pedal = 0;
                    }
        self.latenz = neu.latenz;
        self.anzeige.latenz.store(neu.latenz as u32, Ordering::Relaxed);
        self.anzeige.generation.store(neu.generation, Ordering::Release);
        self.graph = Some(neu);
    }

    fn nachrichten(&mut self) {
        // ein wartender Graph kommt nach dem Ausblend-Block, dann einblenden
        let mut gerade_ausgeblendet = false;
        if let Some((neu, warte_verz)) = self.wartend.take() {
            // neue Verzögerungen sind leer: so lange still, dann einblenden
            self.stumm_rest = if warte_verz { neu.max_verz() } else { 0 };
            self.graph_tauschen(neu);
            self.blende = if self.stumm_rest == 0 { 1 } else { 0 };
            gerade_ausgeblendet = true;
        }
        while let Ok(m) = self.ein.pop() {
            match m {
                ZuKern::Graph(neu) => {
                    // … ebenso, wenn im alten Graphen noch ein Drum-Kit klingt, das der neue nicht
                    // übernimmt (Spur gelöscht, Kit weg, anderes Projekt), oder sich eine
                    // Geräte-Kette geändert hat (OSY-96: Umsortieren/Verschieben ohne Knacken).
                    let latenz_anders = self.graph.as_deref().is_some_and(|alt| !alt.ohne_rampe && neu.latenz_anders(alt));
                    let blenden = latenz_anders
                        || self.graph.as_deref().is_some_and(|alt| !alt.ohne_rampe && (neu.kit_verwaist(alt) || neu.kette_anders(alt)));
                    if blenden {
                        if gerade_ausgeblendet || self.stumm_rest > 0 {
                            // Ausgang ist bereits auf 0 (eben ausgeblendet oder in Latenz-Stille):
                            // direkt tauschen, statt erneut von 1 auf 0 auszublenden.
                            if latenz_anders {
                                self.stumm_rest = self.stumm_rest.max(neu.max_verz());
                            }
                            self.graph_tauschen(neu);
                            self.blende = if self.stumm_rest == 0 { 1 } else { 0 };
                            continue;
                        }
                        // Wege verschieben sich in der Zeit oder Geräte-Ketten wurden umgebaut:
                        // diesen Block mit dem alten Graphen ausblenden, nächsten Block mit dem neuen
                        // einblenden (kein Knacken). Weitere Nachrichten erst danach, sie gehören zum neuen Graphen.
                        self.wartend = Some((neu, latenz_anders));
                        self.blende = -1;
                        break;
                    }
                    self.graph_tauschen(neu);
                }
                ZuKern::Clips { generation, kanal, liste } => match self.graph.as_deref_mut() {
                    Some(g) if g.generation == generation && kanal < g.kanaele.len() => {
                        let k = &mut g.kanaele[kanal];
                        if let Some(alt) = k.clips.replace(liste) {
                            // Überblenden statt hart umschalten; eine ältere wartende Liste geht weg
                            if let Some(aelter) = k.alt_clips.replace(alt) {
                                melden(&mut self.aus, VonKern::Muell(Muell::Clips(aelter)));
                            }
                        }
                    }
                    _ => melden(&mut self.aus, VonKern::Muell(Muell::Clips(liste))),
                },
                ZuKern::Transport(tw) => self.tw = tw,
                ZuKern::Zeit(mut neu) => {
                    // neue Tempo-Karte: die Position bleibt am selben Schlag
                    neu.anschliessen(&self.zeit, self.pos);
                    let alt = std::mem::replace(&mut self.zeit, neu);
                    melden(&mut self.aus, VonKern::Muell(Muell::Zeit(alt)));
                }
                ZuKern::Band(v) => {
                    if let Some(b) = self.band.as_mut() {
                        b.faktor_setzen(v);
                    }
                }
                ZuKern::Befehl(b) => self.befehl(b),
                ZuKern::AufnahmeLatenz { audio, midi } => self.aufnahme_versatz = (audio, midi),
                ZuKern::AutoMithoeren(an) => self.auto_mithoeren = an,
                ZuKern::Vorhoeren(v) => {
                    let aus = &mut self.aus;
                    self.sample_vorhoeren.setzen(v, &self.anzeige, &mut |m| melden(aus, m));
                }
                ZuKern::VorhoerLoop(an) => self.sample_vorhoeren.loop_setzen(an),
                ZuKern::VorhoerPegel(f) => self.sample_vorhoeren.pegel_setzen(f),
                ZuKern::Kit { generation, kanal, kit } => {
                    let ziel = self.graph.as_deref_mut().filter(|g| g.generation == generation).and_then(|g| g.kanaele.get_mut(kanal)).and_then(|k| k.kit.as_deref_mut());
                    match ziel {
                        Some(k) => {
                            for alt in k.setzen(kit).into_iter().flatten() {
                                melden(&mut self.aus, VonKern::Muell(Muell::Kit(alt)));
                            }
                        }
                        None => melden(&mut self.aus, VonKern::Muell(Muell::Kit(kit))),
                    }
                }
                ZuKern::Automation { generation, kanal, liste } => {
                    let alt = match self.graph.as_deref_mut() {
                        Some(g) if g.generation == generation && kanal < g.kanaele.len() => std::mem::replace(&mut g.kanaele[kanal].auto, liste),
                        _ => liste,
                    };
                    if let Some(a) = alt {
                        melden(&mut self.aus, VonKern::Muell(Muell::Automation(a)));
                    }
                }
                ZuKern::Kopfhoerer { an, deckel } => {
                    self.kopfhoerer = an;
                    self.ausgang_ziel = self.ausgang_basis * if an { deckel.clamp(0.0, 1.0) } else { 1.0 };
                }
                ZuKern::SchutzGrenze(g) => {
                    if g.is_finite() && g > 0.0 {
                        self.schutz_grenze = g;
                    }
                }
                ZuKern::Parameter { generation, kanal, geraet, param_id, wert } => {
                    if let Some(g) = self.graph.as_deref_mut()
                        && g.generation == generation
                            && let Some(d) = g.kanaele.get_mut(kanal).and_then(|k| k.geraete.get_mut(geraet)) {
                                let ev = Ev { offset: 0, kind: 1, param_id, value: wert, ..Default::default() };
                                if let Some(x) = d.parameter.iter_mut().find(|e| e.param_id == param_id) {
                                    *x = ev;
                                } else {
                                    let _ = schieben(&mut d.parameter, ev);
                                }
                            }
                }
                ZuKern::Note { generation, kanal, status, d1, d2 } => {
                    let gen_ok = self.graph.as_ref().map(|g| g.generation == generation).unwrap_or(false);
                    if gen_ok && self.n_vorhoeren < MAX_VORHOEREN {
                        self.vorhoeren[self.n_vorhoeren] = (kanal, status, d1, d2);
                        self.n_vorhoeren += 1;
                    }
                }
                ZuKern::SamplerAufnahme(neu) => {
                    // Vorher laufende Aufnahme sauber beenden
                    if let Some(alt) = self.sampler_rec.take() {
                        if let Some(g) = self.graph.as_deref()
                            && g.generation == alt.befehl.generation
                            && let Some(GeraetArt::Eigen(inst)) = g.kanaele.get(alt.befehl.kanal).and_then(|k| k.geraete.get(alt.befehl.geraet)).map(|d| &d.art)
                        {
                            let s = &inst.geteilt().anzeige.sampler;
                            s.rec_zustand.store(0, Ordering::Relaxed);
                            s.rec_pegel[0].setzen(0.0);
                            s.rec_pegel[1].setzen(0.0);
                        }
                        if alt.befehl.aufnahme {
                            melden(&mut self.aus, VonKern::SamplerAufnahmeStop { frames: alt.frames });
                        }
                    }
                    if let Some(b) = neu {
                        let sofort = b.aufnahme && b.schwelle_lin.is_none();
                        self.sampler_rec = Some(SamplerRecLauf { befehl: b, laeuft: sofort, frames: 0 });
                    }
                }
            }
        }
    }

    fn aufnahme_stoppen(&mut self, ende: bool) {
        if self.aufnahme_laeuft {
            self.aufnahme_laeuft = false;
            let schlag = self.zeit.schlag(self.pos);
            melden(&mut self.aus, VonKern::AufnahmeStop { schlag, frame: self.rec_frames, ende });
        } else if ende && self.aufnahme_an {
            let schlag = self.zeit.schlag(self.pos);
            melden(&mut self.aus, VonKern::AufnahmeStop { schlag, frame: self.rec_frames, ende });
        }
    }

    fn befehl(&mut self, b: KernBefehl) {
        match b {
            KernBefehl::Abspielen => {
                if !self.spielt {
                    self.spielt = true;
                    self.spiel_start = self.pos;
                    self.anzeige.starts.fetch_add(1, Ordering::Relaxed);
                }
            }
            KernBefehl::Stop => {
                if self.spielt {
                    self.pos = self.gehoert();
                    self.spielt = false;
                    // Plugins bekommen Note-Aus; die One-Shots der Drum-Kits klingen aus
                    // (Stevens Antwort st-m-04, wie Ableton): eine lange 808 läuft zu Ende
                    self.noten_aus = Some(0);
                    self.aufnahme_stoppen(true);
                    self.aufnahme_an = false;
                    self.einzaehlen_bis = None;
                    self.metronom.stumm();
                } else {
                    let b = if self.tw.loop_an { self.tw.loop_start } else { 0.0 };
                    self.pos = self.zeit.sample(b);
                }
            }
            KernBefehl::Aufnahme => {
                if self.spielt {
                    if !self.aufnahme_an {
                        self.aufnahme_an = true;
                        self.aufnahme_ab = self.pos;
                    }
                } else {
                    self.aufnahme_an = true;
                    self.aufnahme_ab = self.pos;
                    let takte = self.tw.einzaehler_takte as f64;
                    if takte > 0.0 {
                        // Einzähler in der Taktart, die an der Aufnahmestelle gilt
                        let hier = self.zeit.schlag(self.pos);
                        let b = hier - takte * self.zeit.takt_bei(hier).laenge();
                        self.pos = self.zeit.sample(b);
                        self.einzaehlen_bis = Some(self.aufnahme_ab);
                    }
                    self.spielt = true;
                    self.spiel_start = self.pos;
                    self.anzeige.starts.fetch_add(1, Ordering::Relaxed);
                }
            }
            KernBefehl::Springen(b) => {
                // Auf sinnvolle Obergrenze klemmen (1e9 Schläge > 15 Jahre bei 120 BPM),
                // damit i64-Sample-Arithmetik niemals überläuft.
                let b = if b.is_finite() { b.clamp(0.0, 1e9) } else { 0.0 };
                self.pos = self.zeit.sample(b);
                self.spiel_start = self.pos;
                if self.spielt {
                    // auch beim Springen klingen die One-Shots der Drum-Kits aus (st-m-04)
                    self.noten_aus = Some(0);
                    if self.aufnahme_laeuft {
                        self.aufnahme_stoppen(false);
                        self.aufnahme_ab = self.pos;
                    }
                    self.einzaehlen_bis = None;
                }
            }
            KernBefehl::SchutzZuruecksetzen => {
                self.schutz = false;
                // was unter dem stummen Ausgang noch angeschlagen wurde, kommt nicht mit zurück
                self.kit_stopp = true;
                self.anzeige.schutz.store(false, Ordering::Release);
                self.einblend = if self.opt.einblenden { 0.0 } else { 1.0 };
                if let Some(g) = self.graph.as_deref_mut() {
                    for k in g.kanaele.iter_mut() {
                        k.defekt = false;
                    }
                    // NaN oder Inf kann in Filtern und Hüllkurven eigener Geräte hängen
                    crate::eigen::alle_zuruecksetzen(g);
                }
                if let Some(b) = self.band.as_mut() {
                    b.zuruecksetzen();
                }
            }
        }
    }

    /// Position, die gerade zu hören ist (Quellen laufen um die Latenz voraus).
    fn gehoert(&self) -> i64 {
        (self.pos - self.latenz as i64).max(self.spiel_start)
    }

    fn transport_info(&self) -> Transport {
        let b = self.zeit.schlag(self.pos);
        // Tempo und Taktart an der Abspielposition (OSY-23); ohne Wechsel wie bisher
        let (tempo, zaehler, nenner, taktanfang) = if self.zeit.fest() {
            let spt = self.tw.schlaege_pro_takt();
            // das Tempo der Achse: mit Varispeed „Nur Geschwindigkeit“ das schnellere (OSY-22)
            (self.zeit.tempo_bei(0.0), self.tw.zaehler, self.tw.nenner, (b / spt).floor() * spt)
        } else {
            let t = self.zeit.takt_bei(b);
            (self.zeit.tempo_bei(b), t.taktart.zaehler, t.taktart.nenner, t.anfang)
        };
        Transport {
            playing: self.spielt as u32,
            recording: self.aufnahme_laeuft as u32,
            looping: self.tw.loop_an as u32,
            ts_num: zaehler as u32,
            ts_den: nenner as u32,
            _pad: 0,
            tempo,
            song_pos_beats: b,
            bar_start_beats: taktanfang,
            loop_start_beats: self.tw.loop_start,
            loop_end_beats: self.tw.loop_ende,
            song_pos_samples: self.pos,
        }
    }

    /// Quellen des Blocks, in Stücken zwischen Loop-Sprüngen.
    fn quellen(&mut self, g: &mut Graph, n: usize, eingang: &[&[f32]]) {
        self.n_stuecke = 0;
        if !self.spielt {
            // Stillstand: Pitchbend, Modulation, Pedale aus Clips zurück in Ruhe (OSY-24)
            for k in g.kanaele[..g.n_spuren].iter_mut() {
                k.midi.regler.ruhe(&mut k.midi.ev);
            }
            return;
        }
        // Loop-Grenzen einmal je Block berechnen (nicht je Teiliteration); bei extrem kurzen
        // entarteten Loops (z. B. 1 Sample) Sprünge je Block auf MAX_STUECKE begrenzen, damit
        // keine 4096-fache Echtzeit-CPU-Vervielfachung entsteht.
        let loop_grenzen = if self.tw.loop_an {
            let ls = self.zeit.sample(self.tw.loop_start);
            let le = self.zeit.sample(self.tw.loop_ende);
            (le > ls).then_some((ls, le))
        } else {
            None
        };
        let mut off = 0usize;
        let mut spruenge = 0usize;
        const MAX_LOOP_SPRUENGE: usize = 64;
        while off < n {
            let mut len = n - off;
            let s0 = self.pos;
            let mut sprung = None;
            if let Some((ls, le)) = loop_grenzen
                && s0 < le
                && s0.saturating_add(len as i64) >= le
            {
                if spruenge < MAX_LOOP_SPRUENGE {
                    len = (le - s0) as usize;
                    sprung = Some(ls);
                } else {
                    // Entarteter Mikro-Loop (> 64 Sprünge in einem Block): Position exakt im Loop
                    // halten ohne 4096-fache CPU-Vervielfachung.
                    let loop_len = (le - ls).max(1);
                    let rest = (n - off) as i64;
                    self.pos = ls + (s0.saturating_sub(ls).saturating_add(rest)).rem_euclid(loop_len);
                    self.spiel_start = ls;
                    break;
                }
            }
            if len > 0 {
                self.stueck(g, off, s0, len, eingang);
            }
            off += len;
            self.pos = self.pos.saturating_add(len as i64);
            if let Some(ls) = sprung {
                spruenge += 1;
                self.pos = ls;
                self.spiel_start = ls;
                if off < n {
                    for k in g.kanaele[..g.n_spuren].iter_mut() {
                        k.midi.alle_aus(off as u32);
                    }
                } else {
                    self.noten_aus = Some(0);
                }
                if self.aufnahme_laeuft {
                    self.aufnahme_stoppen(false);
                }
                if self.aufnahme_an {
                    // Cycle-Aufnahme: nächster Durchgang ab Loop-Anfang
                    self.aufnahme_ab = ls;
                }
            }
        }
    }

    fn stueck(&mut self, g: &mut Graph, off: usize, s0: i64, len: usize, eingang: &[&[f32]]) {
        if self.n_stuecke < MAX_STUECKE {
            self.stuecke[self.n_stuecke] = (off, s0, len);
            self.n_stuecke += 1;
        }
        let spuren_n = g.n_spuren;
        let zeit = &*self.zeit;
        let parallel_quellen = spuren_n >= 8 && self.pool.verfuegbar();
        if parallel_quellen {
            let basis = KanalZeiger(g.kanaele.as_mut_ptr());
            // SAFETY: jeder Index `si` in `0..spuren_n` wird im Pool exakt einmal bearbeitet
            // und greift nur auf `kanaele[si]` (exklusiv) sowie das unveränderliche `zeit` zu.
            self.pool.ausfuehren(spuren_n, |si| {
                let k = unsafe { basis.get(si) };
                if let Some(c) = k.alt_clips.as_deref()
                    && !c.audio.is_empty()
                {
                    let [l, r] = &mut k.xbuf;
                    c.audio_rendern(zeit, s0, &mut l[off..off + len], &mut r[off..off + len]);
                }
                if let Some(c) = k.clips.as_deref() {
                    if !c.audio.is_empty() {
                        let [l, r] = &mut k.buf;
                        c.audio_rendern(zeit, s0, &mut l[off..off + len], &mut r[off..off + len]);
                    }
                    if !c.noten.is_empty() || !k.midi.aktiv.is_empty() {
                        k.midi.noten(c, zeit, s0, len, off);
                    }
                    crate::regler::stueck(&mut k.midi, c, zeit, s0, len, off);
                }
            });
        } else {
            for k in g.kanaele[..spuren_n].iter_mut() {
                if let Some(c) = k.alt_clips.as_deref()
                    && !c.audio.is_empty()
                {
                    let [l, r] = &mut k.xbuf;
                    c.audio_rendern(zeit, s0, &mut l[off..off + len], &mut r[off..off + len]);
                }
                if let Some(c) = k.clips.as_deref() {
                    if !c.audio.is_empty() {
                        let [l, r] = &mut k.buf;
                        c.audio_rendern(zeit, s0, &mut l[off..off + len], &mut r[off..off + len]);
                    }
                    if !c.noten.is_empty() || !k.midi.aktiv.is_empty() {
                        k.midi.noten(c, zeit, s0, len, off);
                    }
                    crate::regler::stueck(&mut k.midi, c, zeit, s0, len, off);
                }
            }
        }
        let einzaehlen = self.einzaehlen_bis.map(|e| s0 < e).unwrap_or(false);
        if self.opt.klick && (self.tw.klick_an || einzaehlen) {
            self.metronom.stueck_karte(&self.zeit, s0, len, off);
        }
        if self.aufnahme_an {
            let a = s0.max(self.aufnahme_ab);
            let e = s0 + len as i64;
            if a < e {
                if !self.aufnahme_laeuft {
                    self.aufnahme_laeuft = true;
                    self.einzaehlen_bis = None;
                    // was man jetzt hört, liegt um die Plugin-Latenz zurück: dorthin gehört die Aufnahme
                    // dazu Ein- und Ausgangslatenz des Audio-Geräts (Logic „Recording Delay“, automatisch)
                    let schlag = self.zeit.schlag(a - self.latenz as i64 - self.aufnahme_versatz.0);
                    let midi_schlag = self.zeit.schlag(a - self.latenz as i64 - self.aufnahme_versatz.1);
                    melden(&mut self.aus, VonKern::AufnahmeStart { schlag, midi_schlag, frame: self.rec_frames });
                }
                if let Some(rd) = self.rec_daten.as_mut() {
                    let k = self.opt.eingaenge;
                    let von = off + (a - s0) as usize;
                    let bis = off + len;
                    let anzahl = (bis - von) * k;
                    if k > 0 && rd.slots() >= anzahl {
                        for i in von..bis {
                            for kanal in 0..k {
                                let x = eingang.get(kanal).and_then(|e| e.get(i)).copied().unwrap_or(0.0);
                                let _ = rd.push(x);
                            }
                        }
                        self.rec_frames += (bis - von) as u64;
                    } else if k > 0 {
                        self.anzeige.aufnahme_verloren.fetch_add(anzahl as u64, Ordering::Relaxed);
                    }
                }
            }
        }
    }

    /// Live-MIDI: spielt auf der ausgewählten MIDI-Spur (wie Logic, auch ohne R). Wechselt die
    /// Auswahl, enden die dort gehaltenen Noten (und das Haltepedal).
    fn midi_eingang(&mut self, g: &mut Graph, n: usize, midi: &[MidiEin]) {
        let ns = g.n_spuren;
        let wahl = g.kanaele[..ns]
            .iter()
            .position(|k| k.art == KanalArt::Midi && k.steuer.ausgewaehlt.load(Ordering::Relaxed));
        if wahl != self.live_kanal {
            if let Some(alt) = self.live_kanal.and_then(|j| g.kanaele.get_mut(j)) {
                for (kanal, noten) in self.live_noten.iter().enumerate() {
                    let mut b = *noten;
                    while b != 0 {
                        let t = b.trailing_zeros() as u8;
                        b &= b - 1;
                        let _ = schieben(&mut alt.midi.ev, midi_ev(0, 0x80 | kanal as u8, t, 0));
                    }
                    if self.live_pedal & (1 << kanal) != 0 {
                        let _ = schieben(&mut alt.midi.ev, midi_ev(0, 0xB0 | kanal as u8, 64, 0));
                    }
                }
            }
            self.live_noten = [0; 16];
            self.live_pedal = 0;
            self.live_kanal = wahl;
        }
        for e in midi {
            let st = e.daten[0];
            if !(0x80..0xF0).contains(&st) {
                continue;
            }
            let kanal = (st & 0x0F) as u32;
            let off = (e.offset as usize).min(n.saturating_sub(1)) as u32;
            if let Some(k) = wahl.map(|j| &mut g.kanaele[j]) {
                let f = k.steuer.midi_kanal.load(Ordering::Relaxed);
                let q = k.steuer.midi_quelle.load(Ordering::Relaxed);
                if (f == 0 || f == kanal + 1) && crate::gemeinsam::quelle_passt(q, e.quelle) && schieben(&mut k.midi.ev, midi_ev(off, st, e.daten[1], e.daten[2])) {
                    let c = kanal as usize;
                    let t = e.daten[1] & 0x7F;
                    match st & 0xF0 {
                        0x90 if e.daten[2] > 0 => self.live_noten[c] |= 1u128 << t,
                        0x80 | 0x90 => self.live_noten[c] &= !(1u128 << t),
                        0xB0 if t == 64 => {
                            if e.daten[2] >= 64 {
                                self.live_pedal |= 1 << c;
                            } else {
                                self.live_pedal &= !(1 << c);
                            }
                        }
                        _ => {}
                    }
                }
            }
            if self.aufnahme_an {
                for &(o, s0, len) in &self.stuecke[..self.n_stuecke] {
                    let o = o as u32;
                    if off >= o && off < o + len as u32 {
                        let s = s0 + (off - o) as i64;
                        if s >= self.aufnahme_ab {
                            let schlag = self.zeit.schlag(s - self.latenz as i64 - self.aufnahme_versatz.1);
                            melden(&mut self.aus, VonKern::MidiEin { schlag, daten: e.daten, quelle: e.quelle });
                        }
                        break;
                    }
                }
            }
        }
    }

    /// Kanal nach seiner Kette prüfen: NaN, Inf oder Unsinn (über +60 dBFS) schaltet ihn stumm,
    /// damit nichts in Busse und Hall-Fahnen läuft, und löst den Ausgangsschutz aus.
    fn kanal_pruefen(&mut self, g: &mut Graph, i: usize, n: usize) {
        let generation = g.generation;
        let k = &mut g.kanaele[i];
        if k.defekt {
            return;
        }
        if let Some((art, wert)) = pruefen(&k.buf[0][..n], &k.buf[1][..n], KANAL_GRENZE) {
            k.defekt = true;
            k.buf[0][..n].fill(0.0);
            k.buf[1][..n].fill(0.0);
            if !self.schutz {
                let m = SchutzMeldung { generation, kanal: i, geraet: None, art, wert };
                melden(&mut self.aus, VonKern::Schutz(m));
            }
            self.schutz_ausloesen();
        }
    }

    /// Nur für Tests: Graph des Kerns.
    #[cfg(test)]
    pub(crate) fn graph_mut(&mut self) -> Option<&mut Graph> {
        self.graph.as_deref_mut()
    }

    /// Mithören: der Eingang einer Audiospur läuft im selben Block durch ihre Kette
    /// (keine Latenz außer der von JACK und den Plugins), unabhängig vom Transport.
    fn mithoeren(&mut self, g: &mut Graph, n: usize, eingang: &[&[f32]]) {
        for k in g.kanaele[..g.n_spuren].iter_mut() {
            // „I“ hört immer mit; R ohne I mit Auto-Input-Monitoring nur während der Aufnahme
            // (samt Einzähler), ohne Auto-Input-Monitoring immer (wie Logic)
            let i = k.steuer.mithoeren.load(Ordering::Relaxed);
            let r = k.steuer.scharf.load(Ordering::Relaxed) && (!self.auto_mithoeren || self.aufnahme_an);
            if k.art != KanalArt::Audio || !(i || r) {
                continue;
            }
            let e = k.steuer.ein_erster.load(Ordering::Relaxed) as usize;
            let a = k.steuer.ein_anzahl.load(Ordering::Relaxed) as usize;
            let quelle = |c: usize| eingang.get(c).map(|x| &x[..n.min(x.len())]);
            let (l, r) = match a {
                1 => (quelle(e), quelle(e)),
                2 => (quelle(e), quelle(e + 1)),
                _ => (None, None),
            };
            for (c, q) in [l, r].into_iter().enumerate() {
                if let Some(q) = q {
                    for (z, x) in k.buf[c][..q.len()].iter_mut().zip(q) {
                        *z += *x;
                    }
                }
            }
        }
    }

    /// Sampler-Recorder (OSY-99 / OSY-74): liest die gewählten Eingänge nur, solange Aufnahme
    /// oder Mithören aktiv ist. Prüft ggf. die Auslöseschwelle und schiebt Frames in den Ring.
    fn sampler_aufnahme(&mut self, g: &mut Graph, n: usize, eingang: &[&[f32]]) {
        let Some(mut sr) = self.sampler_rec else { return };
        if g.generation != sr.befehl.generation {
            return;
        }
        let e = sr.befehl.erster as usize;
        let ch = sr.befehl.anzahl.clamp(1, 2) as usize;
        let q0 = eingang.get(e).map(|x| &x[..n.min(x.len())]);
        let q1 = if ch == 2 { eingang.get(e + 1).map(|x| &x[..n.min(x.len())]) } else { q0 };
        let mut sp0 = 0.0f32;
        let mut sp1 = 0.0f32;
        if let Some(s) = q0 {
            for &x in s {
                let a = if x.is_finite() { x.abs() } else { 0.0 };
                if a > sp0 {
                    sp0 = a;
                }
            }
        }
        if let Some(s) = q1 {
            for &x in s {
                let a = if x.is_finite() { x.abs() } else { 0.0 };
                if a > sp1 {
                    sp1 = a;
                }
            }
        }
        if sr.befehl.aufnahme && !sr.laeuft {
            let schw = sr.befehl.schwelle_lin.unwrap_or(0.0);
            if sp0.max(sp1) >= schw {
                sr.laeuft = true;
            }
        }
        // Sicherheitsgrenze: 120 s je Sampler-Take
        let max_frames = (self.sr * 120.0) as u64;
        if sr.befehl.aufnahme && sr.laeuft && sr.frames < max_frames {
            if let Some(rd) = self.sampler_rec_daten.as_mut() {
                let m = q0.map(|s| s.len()).unwrap_or(0);
                let rest = (max_frames - sr.frames) as usize;
                let m = m.min(rest);
                if m > 0 && rd.slots() >= m * ch {
                    for i in 0..m {
                        let a = q0.and_then(|s| s.get(i)).copied().unwrap_or(0.0);
                        let a = if a.is_finite() { a } else { 0.0 };
                        let _ = rd.push(a);
                        if ch == 2 {
                            let b = q1.and_then(|s| s.get(i)).copied().unwrap_or(a);
                            let b = if b.is_finite() { b } else { 0.0 };
                            let _ = rd.push(b);
                        }
                    }
                    sr.frames += m as u64;
                }
            }
        }
        // Anzeige aktualisieren
        if let Some(GeraetArt::Eigen(inst)) = g.kanaele.get(sr.befehl.kanal).and_then(|k| k.geraete.get(sr.befehl.geraet)).map(|d| &d.art) {
            let az = &inst.geteilt().anzeige.sampler;
            az.rec_pegel[0].setzen(sp0);
            az.rec_pegel[1].setzen(sp1);
            let zustand = if !sr.befehl.aufnahme { 0 } else if sr.laeuft { 2 } else { 1 };
            az.rec_zustand.store(zustand, Ordering::Relaxed);
            az.rec_frames.store(sr.frames.min(u32::MAX as u64) as u32, Ordering::Relaxed);
        }
        // Bei Erreichen der Sicherheitsgrenze automatisch beenden
        if sr.befehl.aufnahme && sr.frames >= max_frames {
            self.sampler_rec = None;
            melden(&mut self.aus, VonKern::SamplerAufnahmeStop { frames: sr.frames });
            return;
        }
        self.sampler_rec = Some(sr);
    }

    fn schutz_ausloesen(&mut self) {
        if !self.schutz {
            self.anzeige.ausloesungen.fetch_add(1, Ordering::Relaxed);
        }
        self.schutz = true;
        self.anzeige.schutz.store(true, Ordering::Release);
        self.einblend = 0.0;
        // Die Drum-Kits verstummen mit (st-m-04): Seit ihre One-Shots nach Stop ausklingen,
        // liefe ein Klang sonst unter dem stummen Ausgang weiter und wäre nach dem Freigeben
        // des Schutzes wieder da.
        self.kit_stopp = true;
    }

    /// Stufe `stufe` des Kanals `i` für ein fremdes Plugin (oder in `vorab_anstossen`) beginnen:
    /// Abgriff, Latenzausgleich und Sidechain vor dem Gerät, dann fremdes Plugin anstoßen
    /// (`RtGeraet::anfrage`; eingesammelt wird in [`Self::ketten`]).
    fn stufe_beginnen(&mut self, g: &mut Graph, i: usize, stufe: usize, n: usize, tr: &Transport, frist_ende: Option<u64>) {
        // Abgriff „vor den Effekten“ an dieser Stelle (hinter den Instrumenten)
        if let Some(a) = g.kanaele[i].abgriff_vor_fx
            && g.abgriffe[a].stufe == stufe
        {
            abgriff_fuellen(g, i, n, Some(a));
        }
        let Graph { kanaele, abgriffe, .. } = &mut *g;
        let k = &mut kanaele[i];
        let d = &mut k.geraete[stufe];
        d.anfrage = None;
        // Latenzausgleich vor dem Gerät (eine Sidechain-Quelle kommt später an)
        if let Some(v) = d.vor_verz.as_mut() {
            let [l, r] = &mut k.buf;
            v.durch(&mut l[..n], &mut r[..n]);
        }
        // Sidechain: Quellen summieren, je Quelle auf die gemeinsame Zeit verzögert
        if let Some(sc) = d.sc.as_mut() {
            let [zl, zr] = &mut sc.buf;
            zl[..n].fill(0.0);
            zr[..n].fill(0.0);
            for q in sc.quellen.iter_mut() {
                let [ql, qr] = &abgriffe[q.abgriff].buf;
                match q.verz.as_mut() {
                    Some(v) => v.durch_addieren(&ql[..n], &qr[..n], &mut zl[..n], &mut zr[..n]),
                    None => {
                        for idx in 0..n {
                            zl[idx] += ql[idx];
                            zr[idx] += qr[idx];
                        }
                    }
                }
            }
        }
        let t = jetzt_ns();
        let GeraetArt::Extern(pl) = &d.art else {
            if let Some(u) = d.umweg.as_mut() {
                let [l, r] = &mut k.buf;
                u.durch(&mut l[..n], &mut r[..n]);
            }
            return;
        };
        if frist_ende.map(|f| t >= f).unwrap_or(false) {
            if let Some(u) = d.umweg.as_mut() {
                let [l, r] = &mut k.buf;
                u.durch(&mut l[..n], &mut r[..n]);
            }
            return;
        }
        let ev = &mut k.ev;
        ev.clear();
        for e in &d.parameter {
            let _ = schieben(ev, *e);
        }
        if d.instrument {
            for e in &k.midi.ev {
                let _ = schieben(ev, *e);
            }
        }
        // Automation (OSY-21): Parameter dieses Geräts, zeitgenau im Block
        if let Some(a) = k.auto.as_deref_mut() {
            a.parameter(stufe, d.auto_verz, n, &self.auto_zeit, &self.zeit, ev);
        }
        d.anfrage = match d.sc.as_ref() {
            Some(sc) => pl.anstossen_neben([&k.buf[0][..n], &k.buf[1][..n]], &[[&sc.buf[0][..n], &sc.buf[1][..n]]], ev, tr, n),
            None => pl.anstossen([&k.buf[0][..n], &k.buf[1][..n]], ev, tr, n),
        };
        if d.anfrage.is_some() {
            d.parameter.clear();
            d.gesendet = t;
        } else if let Some(a) = k.auto.as_deref_mut() {
            a.parameter_verworfen(stufe);
        }
        // Umweg immer mitführen (das Plugin hat den Eingang schon kopiert): fehlt das Plugin in
        // diesem Block, steht im Puffer das um seine Latenz verzögerte trockene Signal
        if let Some(u) = d.umweg.as_mut() {
            let [l, r] = &mut k.buf;
            u.durch(&mut l[..n], &mut r[..n]);
        }
    }

    /// Nach einer parallelen Phase deterministisch in `plan`-Reihenfolge Schutz-Funde und
    /// Müll eigener Geräte abholen.
    fn eigen_nachbereitung(&mut self, g: &mut Graph, bereich: Range<usize>, generation: u64, stufe_filter: Option<usize>) {
        for j in bereich {
            let i = g.plan[j];
            let k = &mut g.kanaele[i];
            if let Some((geraet, art, wert)) = k.schutz_fund.take() {
                if !self.schutz {
                    let m = SchutzMeldung { generation, kanal: i, geraet, art, wert };
                    melden(&mut self.aus, VonKern::Schutz(m));
                }
                self.schutz_ausloesen();
            }
            match stufe_filter {
                Some(stufe) => {
                    if let Some(d) = k.geraete.get_mut(stufe)
                        && let GeraetArt::Eigen(instanz) = &mut d.art
                    {
                        while let Some(m) = instanz.muell_abholen() {
                            melden(&mut self.aus, VonKern::Muell(Muell::Any(m)));
                        }
                    }
                }
                None => {
                    for d in k.geraete.iter_mut() {
                        if let GeraetArt::Eigen(instanz) = &mut d.art {
                            while let Some(m) = instanz.muell_abholen() {
                                melden(&mut self.aus, VonKern::Muell(Muell::Any(m)));
                            }
                        }
                    }
                }
            }
        }
    }

    /// Fremde Plugins, deren Eingang schon feststeht, **vor** dem Rechenplan anstoßen (OSY-90):
    /// das erste Gerät jeder Spur in einer späteren Ebene, wenn es ein fremdes Plugin ohne
    /// Sidechain ist. Der Puffer einer Spur hängt vor ihrem ersten Gerät von keinem anderen
    /// Kanal ab (Quellen, Mithören, MIDI und Drum-Kit sind gerechnet; Ausgänge und Sends gehen
    /// nur in Busse und den Master).
    ///
    /// Ohne das liefen z. B. zwei Instrumente nacheinander, sobald eine der beiden Spuren per
    /// Sidechain auf eine andere hört und deshalb in einer späteren Ebene liegt: Die Rechenzeiten
    /// addierten sich, statt dass die Plugin-Prozesse gleichzeitig auf verschiedenen Kernen rechnen.
    ///
    /// Am Klang ändert das nichts: Es ist derselbe Schritt ([`Self::stufe_beginnen`]) mit
    /// demselben Eingang, nur früher. [`Self::ketten`] überspringt ihn dann (`RtGeraet::vorab`)
    /// und sammelt das Ergebnis an der gewohnten Stelle ein.
    fn vorab_anstossen(&mut self, g: &mut Graph, n: usize, tr: &Transport, frist_ende: Option<u64>) {
        for e in 1..g.ebenen.len() {
            for j in g.ebenen[e].clone() {
                let i = g.plan[j];
                if i >= g.n_spuren {
                    continue;
                }
                let k = &g.kanaele[i];
                if k.hat_eingaenge {
                    continue;
                }
                let Some(d) = k.geraete.first() else { continue };
                if !matches!(d.art, GeraetArt::Extern(_)) || d.sc.is_some() {
                    continue;
                }
                // wie vor jeder Ebene: kaputte Quellen abfangen, bevor sie ein Gerät erreichen
                self.kanal_pruefen(g, i, n);
                if g.kanaele[i].defekt {
                    continue;
                }
                self.stufe_beginnen(g, i, 0, n, tr, frist_ende);
                g.kanaele[i].geraete[0].vorab = true;
            }
        }
    }

    /// Geräte-Ketten der Kanäle `plan[bereich]`:
    /// * Enthält die Ebene keine fremden Plugins und keinen Mitten-Abgriff, rechnen alle Kanäle
    ///   ihre komplette Eigen-Geräte-Kette parallel mit genau einer Barriere im [`DspPool`].
    /// * Enthält sie fremde Plugins, werden je Stufe zuerst alle fremden Plugins angestoßen
    ///   (AGENTS.md §8), währenddessen alle eigenen Geräte der Stufe parallel im [`DspPool`]
    ///   gerechnet und danach alle Ergebnisse eingesammelt.
    fn ketten(&mut self, g: &mut Graph, bereich: Range<usize>, n: usize, tr: &Transport, frist_ende: Option<u64>) {
        let generation = g.generation;
        let mut stufen = 0usize;
        let mut hat_extern = false;
        let mut hat_mid_abgriff = false;
        for j in bereich.clone() {
            let k = &g.kanaele[g.plan[j]];
            let len = k.geraete.len();
            if len > stufen {
                stufen = len;
            }
            if k.geraete.iter().any(|d| matches!(d.art, GeraetArt::Extern(_))) {
                hat_extern = true;
            }
            if let Some(a) = k.abgriff_vor_fx {
                let s = g.abgriffe[a].stufe;
                if s > 0 && s < len {
                    hat_mid_abgriff = true;
                }
            }
        }
        // Schneller Gesamt-Ketten-Pfad für reine Eigen-DSP-Ebenen (nur eine Barriere je Ebene!)
        if !hat_extern && !hat_mid_abgriff && stufen > 0 {
            for j in bereich.clone() {
                let i = g.plan[j];
                if let Some(a) = g.kanaele[i].abgriff_vor_fx
                    && g.abgriffe[a].stufe == 0
                {
                    abgriff_fuellen(g, i, n, Some(a));
                }
            }
            g.parallel_jobs.clear();
            for j in bereich.clone() {
                let i = g.plan[j];
                let k = &g.kanaele[i];
                if !k.defekt && !k.geraete.is_empty() {
                    g.parallel_jobs.push(i);
                }
            }
            let n_jobs = g.parallel_jobs.len();
            let geraete_summe: usize = g.parallel_jobs.iter().map(|&i| g.kanaele[i].geraete.len()).sum();
            if n_jobs >= 4 && geraete_summe >= 8 && self.pool.verfuegbar() {
                let basis = KanalZeiger(g.kanaele.as_mut_ptr());
                let jobs = g.parallel_jobs.as_slice();
                let abgriffe = g.abgriffe.as_slice();
                let auto_zeit = &self.auto_zeit;
                let zeit = &*self.zeit;
                // SAFETY: `jobs` ist eine Teilmenge von `g.plan[bereich]`; alle Kanalindizes in
                // `g.plan` sind paarweise verschieden, daher erhält jeder Job exklusiven Zugriff
                // auf `kanaele[jobs[job_i]]`, während `abgriffe`, `tr`, `auto_zeit`, `zeit` rein
                // lesend sind.
                self.pool.ausfuehren(n_jobs, |job_i| {
                    let k = unsafe { basis.get(jobs[job_i]) };
                    for stufe in 0..k.geraete.len() {
                        eigen_stufe_ausfuehren(k, stufe, abgriffe, n, tr, auto_zeit, zeit);
                        if k.defekt {
                            break;
                        }
                    }
                });
            } else {
                let abgriffe = g.abgriffe.as_slice();
                let auto_zeit = &self.auto_zeit;
                let zeit = &*self.zeit;
                for &i in g.parallel_jobs.iter() {
                    let k = &mut g.kanaele[i];
                    for stufe in 0..k.geraete.len() {
                        eigen_stufe_ausfuehren(k, stufe, abgriffe, n, tr, auto_zeit, zeit);
                        if k.defekt {
                            break;
                        }
                    }
                }
            }
            self.eigen_nachbereitung(g, bereich.clone(), generation, None);
            for j in bereich {
                let i = g.plan[j];
                if let Some(a) = g.kanaele[i].abgriff_vor_fx
                    && g.abgriffe[a].stufe >= g.kanaele[i].geraete.len()
                    && !g.kanaele[i].defekt
                {
                    abgriff_fuellen(g, i, n, Some(a));
                }
            }
            return;
        }

        for stufe in 0..stufen {
            // 1. Erst ALLE fremden Plugins dieser Stufe anstoßen (AGENTS.md §8), bevor eigene
            //    Geräte rechnen oder der Audio-Thread wartet.
            for j in bereich.clone() {
                let i = g.plan[j];
                let k = &mut g.kanaele[i];
                if stufe >= k.geraete.len() || !matches!(k.geraete[stufe].art, GeraetArt::Extern(_)) {
                    continue;
                }
                let vorab = std::mem::take(&mut k.geraete[stufe].vorab);
                if k.defekt || vorab {
                    continue;
                }
                self.stufe_beginnen(g, i, stufe, n, tr, frist_ende);
            }
            // 2. Abgriffe „vor den Effekten“ für Kanäle ohne fremdes Plugin auf dieser Stufe füllen
            //    und die eigenen Geräte dieser Stufe sammeln (Zero-Alloc in `parallel_jobs`).
            g.parallel_jobs.clear();
            for j in bereich.clone() {
                let i = g.plan[j];
                let k = &mut g.kanaele[i];
                if stufe >= k.geraete.len() || matches!(k.geraete[stufe].art, GeraetArt::Extern(_)) {
                    continue;
                }
                let vorab = std::mem::take(&mut k.geraete[stufe].vorab);
                if k.defekt || vorab {
                    continue;
                }
                if let Some(a) = k.abgriff_vor_fx
                    && g.abgriffe[a].stufe == stufe
                {
                    abgriff_fuellen(g, i, n, Some(a));
                }
                g.parallel_jobs.push(i);
            }
            // 3. Eigene Geräte dieser Stufe rechnen (erst ab >= 8 Kanälen parallel im Pool; kleinere
            //    Stufen laufen komplett überlappt während der Audio-Thread ohnehin auf die fremden
            //    Plugins wartet – null Futex-Wecken und null RT-Konkurrenz zu VST3/CLAP-Workern).
            let n_jobs = g.parallel_jobs.len();
            if n_jobs >= 8 && self.pool.verfuegbar() {
                let basis = KanalZeiger(g.kanaele.as_mut_ptr());
                let jobs = g.parallel_jobs.as_slice();
                let abgriffe = g.abgriffe.as_slice();
                let auto_zeit = &self.auto_zeit;
                let zeit = &*self.zeit;
                self.pool.ausfuehren(n_jobs, |job_i| {
                    let k = unsafe { basis.get(jobs[job_i]) };
                    eigen_stufe_ausfuehren(k, stufe, abgriffe, n, tr, auto_zeit, zeit);
                });
            } else {
                let abgriffe = g.abgriffe.as_slice();
                let auto_zeit = &self.auto_zeit;
                let zeit = &*self.zeit;
                for &i in g.parallel_jobs.iter() {
                    let k = &mut g.kanaele[i];
                    eigen_stufe_ausfuehren(k, stufe, abgriffe, n, tr, auto_zeit, zeit);
                }
            }
            self.eigen_nachbereitung(g, bereich.clone(), generation, Some(stufe));
            // 4. Ergebnisse der fremden Plugins dieser Stufe einsammeln
            for j in bereich.clone() {
                let i = g.plan[j];
                if stufe >= g.kanaele[i].geraete.len() || !matches!(g.kanaele[i].geraete[stufe].art, GeraetArt::Extern(_)) {
                    continue;
                }
                let basis = g.master + 1;
                let hat_neben = i < basis && !g.kanaele[i].geraete[stufe].neben_aus_ziele.is_empty();
                if g.kanaele[i].defekt {
                    // Vertrag Plugin-Host: jede Anfrage wird abgeholt oder losgelassen
                    let d = &mut g.kanaele[i].geraete[stufe];
                    if let (Some(a), GeraetArt::Extern(pl)) = (d.anfrage.take(), &d.art) {
                        pl.loslassen(a);
                    }
                    continue;
                }
                let ok = if hat_neben {
                    // OSY-34: Hauptausgang und alle verbundenen Multi-Out-Neben-Ausgänge
                    // ohne Reservierung in disjunkte Kanal-Puffer abholen
                    let (haupt, neben) = g.kanaele.split_at_mut(basis);
                    let k = &mut haupt[i];
                    let d = &mut k.geraete[stufe];
                    for &(_, zi) in &d.neben_aus_ziele {
                        if zi >= basis
                            && let Some(sub) = neben.get_mut(zi - basis)
                        {
                            sub.buf[0][..n].fill(0.0);
                            sub.buf[1][..n].fill(0.0);
                        }
                    }
                    match (d.anfrage.take(), &d.art) {
                        (Some(a), GeraetArt::Extern(pl)) => {
                            let frist = match (self.opt.frist, frist_ende) {
                                (Frist::Fest(f), _) => f,
                                (_, Some(fe)) => fe.saturating_sub(d.gesendet),
                                _ => 0,
                            };
                            let [l, r] = &mut k.buf;
                            let ziele = &d.neben_aus_ziele;
                            pl.abholen_mit_neben(
                                a,
                                [&mut l[..n], &mut r[..n]],
                                |bus, nl, nr| {
                                    for &(b, zi) in ziele {
                                        if b == bus
                                            && zi >= basis
                                            && let Some(sub) = neben.get_mut(zi - basis)
                                        {
                                            sub.buf[0][..n].copy_from_slice(nl);
                                            sub.buf[1][..n].copy_from_slice(nr);
                                        }
                                    }
                                },
                                frist,
                            )
                        }
                        (None, GeraetArt::Extern(pl)) => {
                            if pl.lebt() && !pl.umgangen.load(Ordering::Relaxed) {
                                pl.verpasst_zaehlen();
                            }
                            false
                        }
                        _ => false,
                    }
                } else {
                    let k = &mut g.kanaele[i];
                    let d = &mut k.geraete[stufe];
                    match (d.anfrage.take(), &d.art) {
                        (Some(a), GeraetArt::Extern(pl)) => {
                            let frist = match (self.opt.frist, frist_ende) {
                                (Frist::Fest(f), _) => f,
                                (_, Some(fe)) => fe.saturating_sub(d.gesendet),
                                _ => 0,
                            };
                            let [l, r] = &mut k.buf;
                            pl.abholen(a, [&mut l[..n], &mut r[..n]], frist)
                        }
                        (None, GeraetArt::Extern(pl)) => {
                            if pl.lebt() && !pl.umgangen.load(Ordering::Relaxed) {
                                pl.verpasst_zaehlen();
                            }
                            false
                        }
                        _ => false,
                    }
                };
                let k = &mut g.kanaele[i];
                let d = &mut k.geraete[stufe];
                if !ok {
                    // OSY-90: Das Plugin läuft und ist nicht umgangen, hat für diesen Block aber
                    // nichts geliefert (Frist, oder es hing noch am vorigen Block): zählen.
                    if let GeraetArt::Extern(pl) = &d.art
                        && pl.lebt()
                        && !pl.umgangen.load(Ordering::Relaxed)
                    {
                        self.anzeige.last.plugin_verpasst.fetch_add(1, Ordering::Relaxed);
                    }
                    if d.instrument {
                        k.buf[0][..n].fill(0.0);
                        k.buf[1][..n].fill(0.0);
                    }
                    continue;
                }
                if let Some((art, wert)) = pruefen(&k.buf[0][..n], &k.buf[1][..n], KANAL_GRENZE) {
                    k.defekt = true;
                    k.buf[0][..n].fill(0.0);
                    k.buf[1][..n].fill(0.0);
                    if !self.schutz {
                        let m = SchutzMeldung { generation, kanal: i, geraet: Some(stufe), art, wert };
                        melden(&mut self.aus, VonKern::Schutz(m));
                    }
                    self.schutz_ausloesen();
                }
            }
        }
        // Abgriffe „vor den Effekten“ hinter der Kette (nur Instrumente oder gar keine Geräte)
        for j in bereich {
            let i = g.plan[j];
            if let Some(a) = g.kanaele[i].abgriff_vor_fx
                && g.abgriffe[a].stufe >= g.kanaele[i].geraete.len()
                && !g.kanaele[i].defekt
            {
                abgriff_fuellen(g, i, n, Some(a));
            }
        }
    }

    fn ausgang_abschluss(&mut self, n: usize, aus_l: &mut [f32], aus_r: &mut [f32], klick_aussen: bool) {
        if n == 0 {
            return;
        }
        if let Some(p) = self.lautheit.as_mut()
            && p.slots() >= 2 * n
        {
            for i in 0..n {
                let _ = p.push(aus_l[i]);
                let _ = p.push(aus_r[i]);
            }
        }
        if klick_aussen && self.opt.klick {
            self.metronom.rendern(&mut aus_l[..n], &mut aus_r[..n], self.tw.klick_faktor);
        }
        // Vorhören (OSY-20 / 0289): nach dem Master, vor dem Schutz – Schutz und Deckel gelten mit
        let raster = crate::vorhoeren::VorhoerRaster {
            spielt: self.spielt,
            zeit: &self.zeit,
            stuecke: &self.stuecke[..self.n_stuecke],
            latenz: self.latenz as i64,
            spiel_start: self.spiel_start,
        };
        let aus = &mut self.aus;
        self.sample_vorhoeren.mischen(n, aus_l, aus_r, Some(raster), &self.anzeige, &mut |m| melden(aus, m));
        // Ausgangsschutz im Mix (Standard +18 dBFS, einstellbar in den Einstellungen;
        // Entscheidung 1.12.2026). NaN/Inf, Einblendung und Kopfhörer-Deckel bleiben unverändert.
        let grenze = self.schutz_grenze;
        if let Some((art, wert)) = pruefen(&aus_l[..n], &aus_r[..n], grenze) {
            if !self.schutz {
                let (generation, master) = self.graph.as_deref().map(|g| (g.generation, g.master)).unwrap_or((0, 0));
                let m = SchutzMeldung { generation, kanal: master, geraet: None, art, wert };
                melden(&mut self.aus, VonKern::Schutz(m));
            }
            self.schutz_ausloesen();
        }
        if self.schutz {
            aus_l[..n].fill(0.0);
            aus_r[..n].fill(0.0);
            self.blende = 0;
            return;
        }
        if self.stumm_rest > 0 {
            aus_l[..n].fill(0.0);
            aus_r[..n].fill(0.0);
            self.stumm_rest = self.stumm_rest.saturating_sub(n);
            if self.stumm_rest == 0 {
                self.blende = 1;
            }
            return;
        }
        if self.blende != 0 {
            let d = 1.0 / n as f32;
            for i in 0..n {
                let w = (i + 1) as f32 * d;
                let f = if self.blende < 0 { 1.0 - w } else { w };
                aus_l[i] *= f;
                aus_r[i] *= f;
            }
            self.blende = 0;
        }
        if self.einblend >= 1.0 && self.ausgang_faktor == 1.0 && self.ausgang_ziel == 1.0 {
            return;
        }
        let schritt = (1.0 / (self.sr * AUSGANG_RAMPE_S)) as f32;
        for i in 0..n {
            if self.ausgang_faktor != self.ausgang_ziel {
                let d = self.ausgang_ziel - self.ausgang_faktor;
                self.ausgang_faktor += d.clamp(-schritt, schritt);
            }
            let f = self.ausgang_faktor * self.einblend;
            aus_l[i] *= f;
            aus_r[i] *= f;
            if self.einblend < 1.0 {
                self.einblend = (self.einblend + self.einblend_schritt).min(1.0);
            }
        }
    }

    fn anzeige_setzen(&mut self, n: usize, t0: u64) {
        let a = &self.anzeige;
        // Anzeige: was gerade zu hören ist (Quellen laufen um die Latenz voraus)
        let hoeren = if self.spielt { self.gehoert() } else { self.pos };
        a.position.setzen(self.zeit.schlag(hoeren));
        a.spielt.store(self.spielt, Ordering::Relaxed);
        a.nimmt_auf.store(self.aufnahme_an, Ordering::Relaxed);
        a.puffer.store(n as u32, Ordering::Relaxed);
        a.bloecke.fetch_add(1, Ordering::Relaxed);
        self.lastmesser.block(&a.last, self.sr, n, t0, jetzt_ns().saturating_sub(t0));
    }
}

/// Führt eine einzelne eigene Geräte-Stufe (oder `Fehlt`) isoliert auf Kanal `k` aus.
/// Darf parallel auf paarweise disjunkten Kanälen derselben DAG-Ebene laufen:
/// `abgriffe`, `tr`, `auto_zeit` und `zeit` sind strikt unveränderlich; `schutz_fund` und
/// `muell` werden nach der Ebenen-Barriere deterministisch im Audio-Thread abgeholt.
#[inline]
fn eigen_stufe_ausfuehren(
    k: &mut RtKanal,
    stufe: usize,
    abgriffe: &[RtAbgriff],
    n: usize,
    tr: &Transport,
    auto_zeit: &crate::automation::Zeitspur,
    zeit: &Zeitachse,
) {
    let d = &mut k.geraete[stufe];
    d.anfrage = None;
    if let Some(v) = d.vor_verz.as_mut() {
        let [l, r] = &mut k.buf;
        v.durch(&mut l[..n], &mut r[..n]);
    }
    if let Some(sc) = d.sc.as_mut() {
        let [zl, zr] = &mut sc.buf;
        zl[..n].fill(0.0);
        zr[..n].fill(0.0);
        for q in sc.quellen.iter_mut() {
            let [ql, qr] = &abgriffe[q.abgriff].buf;
            match q.verz.as_mut() {
                Some(v) => v.durch_addieren(&ql[..n], &qr[..n], &mut zl[..n], &mut zr[..n]),
                None => {
                    for idx in 0..n {
                        zl[idx] += ql[idx];
                        zr[idx] += qr[idx];
                    }
                }
            }
        }
    }
    let t = jetzt_ns();
    match &mut d.art {
        GeraetArt::Eigen(instanz) => {
            let ev = &mut k.ev;
            ev.clear();
            for e in &d.parameter {
                let _ = schieben(ev, *e);
            }
            d.parameter.clear();
            if d.instrument || instanz.geteilt().art.empfaengt_midi() {
                for e in &k.midi.ev {
                    let _ = schieben(ev, *e);
                }
            }
            if let Some(a) = k.auto.as_deref_mut() {
                a.parameter(stufe, d.auto_verz, n, auto_zeit, zeit, ev);
            }
            crate::eigen::stufe_rechnen(instanz, ev, tr, &mut k.buf, d.sc.as_ref(), n);
            if let Some(z) = &d.rechenzeit {
                z.store(jetzt_ns().saturating_sub(t).min(u32::MAX as u64) as u32, Ordering::Relaxed);
            }
            if let Some((art, wert)) = pruefen(&k.buf[0][..n], &k.buf[1][..n], KANAL_GRENZE) {
                k.defekt = true;
                k.buf[0][..n].fill(0.0);
                k.buf[1][..n].fill(0.0);
                if k.schutz_fund.is_none() {
                    k.schutz_fund = Some((Some(stufe), art, wert));
                }
            }
        }
        GeraetArt::Fehlt => {
            if let Some(u) = d.umweg.as_mut() {
                let [l, r] = &mut k.buf;
                u.durch(&mut l[..n], &mut r[..n]);
            }
            if d.instrument {
                k.buf[0][..n].fill(0.0);
                k.buf[1][..n].fill(0.0);
            }
        }
        GeraetArt::Extern(_) => {}
    }
}

/// Puffer des Kanals `i` in den Abgriff `a` kopieren (Sidechain-Quelle).
#[inline]
fn abgriff_fuellen(g: &mut Graph, i: usize, n: usize, a: Option<usize>) {
    let Some(a) = a else { return };
    let Graph { kanaele, abgriffe, .. } = g;
    let k = &kanaele[i];
    if k.defekt {
        return;
    }
    let z = &mut abgriffe[a].buf;
    z[0][..n].copy_from_slice(&k.buf[0][..n]);
    z[1][..n].copy_from_slice(&k.buf[1][..n]);
}

/// Fader, Pan, Sends und Hauptausgang eines Kanals für die Samples `a..b` des Blocks; schreibt in
/// Busse/Master mit größerem Index. `schlag`: Stelle, an der die Automation des Kanals gelesen
/// wird (`automation::kanal_mischen`); `None` = ohne Automation, dann ist `a..b` der ganze Block.
pub(crate) fn mischen(g: &mut Graph, i: usize, a: usize, b: usize, schlag: Option<f64>) {
    let ohne_rampe = g.ohne_rampe;
    let Graph { kanaele, tmp, abgriffe, .. } = g;
    let (vor, ab_i) = kanaele.split_at_mut(i);
    let (k, nach) = ab_i.split_first_mut().expect("gültiger Kanalindex");
    if k.defekt {
        k.buf[0][a..b].fill(0.0);
        k.buf[1][a..b].fill(0.0);
        k.glatt = [0.0; 2];
        // Verzögerungen mit Stille füllen, damit nach dem Zurücksetzen nichts Altes nachkommt
        if let Some(v) = k.aus_verz.as_mut() {
            let [l, r] = &mut k.buf;
            v.durch(&mut l[a..b], &mut r[a..b]);
            l[a..b].fill(0.0);
            r[a..b].fill(0.0);
        }
        for s in k.sends.iter_mut() {
            s.glatt = 0.0;
            if let Some(v) = s.verz.as_mut() {
                let [l, r] = tmp;
                l[a..b].fill(0.0);
                r[a..b].fill(0.0);
                v.durch(&mut l[a..b], &mut r[a..b]);
            }
        }
        return;
    }
    let st = &k.steuer;
    // Automation (OSY-21): Kurvenwert statt des festen Werts, wo eine Kurve wirkt
    let auto = schlag.and_then(|s| k.auto.as_deref().map(|x| (x, s)));
    let fader = auto.and_then(|(x, s)| x.fader(s)).unwrap_or_else(|| st.faktor.lesen());
    let pan = auto.and_then(|(x, s)| x.pan(s)).unwrap_or_else(|| st.pan.lesen());
    let auto_stumm = auto.is_some_and(|(x, s)| x.stumm(s));
    let (pl, pr) = pan_faktoren(pan, st.mono.load(Ordering::Relaxed));
    let stumm = st.stumm_haupt.load(Ordering::Relaxed) || auto_stumm;
    for (si, s) in k.sends.iter_mut().enumerate() {
        let ziel = if s.steuer.stumm.load(Ordering::Relaxed) || auto_stumm {
            0.0
        } else {
            auto.and_then(|(x, t)| x.send(si, t)).unwrap_or_else(|| s.steuer.faktor.lesen()) * if s.vor_fader { 1.0 } else { fader }
        };
        if ohne_rampe {
            s.glatt = ziel;
        }
        let z = if s.ziel < i { &mut vor[s.ziel] } else { &mut nach[s.ziel - i - 1] };
        if let Some(v) = s.verz.as_mut() {
            // Latenzausgleich: Send-Anteil verzögert in den Bus
            let [tl, tr] = tmp;
            tl[a..b].fill(0.0);
            tr[a..b].fill(0.0);
            rampe_addieren(&k.buf[0][a..b], &mut tl[a..b], s.glatt, ziel);
            rampe_addieren(&k.buf[1][a..b], &mut tr[a..b], s.glatt, ziel);
            v.durch(&mut tl[a..b], &mut tr[a..b]);
            for c in 0..2 {
                let t = if c == 0 { &tl[a..b] } else { &tr[a..b] };
                for (a, b) in z.buf[c][a..b].iter_mut().zip(t) {
                    *a += *b;
                }
            }
        } else {
            rampe_addieren(&k.buf[0][a..b], &mut z.buf[0][a..b], s.glatt, ziel);
            rampe_addieren(&k.buf[1][a..b], &mut z.buf[1][a..b], s.glatt, ziel);
        }
        s.glatt = ziel;
    }
    let ziel = if stumm { [0.0, 0.0] } else { [fader * pl, fader * pr] };
    if ohne_rampe {
        k.glatt = ziel;
    }
    rampe_anwenden(&mut k.buf[0][a..b], k.glatt[0], ziel[0]);
    rampe_anwenden(&mut k.buf[1][a..b], k.glatt[1], ziel[1]);
    k.glatt = ziel;
    k.steuer.messen(&k.buf[0][a..b], &k.buf[1][a..b]);
    // Sidechain-Abgriff „nach dem Fader“ (hinter Fader, Pan und Stumm, vor dem Latenzausgleich)
    // (OSY-75: Der Index des Abgriffs hieß hier wie der Anfang `a` des Stücks und überdeckte ihn.)
    if let Some(ai) = k.abgriff_nach_fader {
        let z = &mut abgriffe[ai].buf;
        z[0][a..b].copy_from_slice(&k.buf[0][a..b]);
        z[1][a..b].copy_from_slice(&k.buf[1][a..b]);
    }
    if let Some(v) = k.aus_verz.as_mut() {
        let [l, r] = &mut k.buf;
        v.durch(&mut l[a..b], &mut r[a..b]);
    }
    if let Some(zi) = k.ziel {
        let z = if zi < i { &mut vor[zi] } else { &mut nach[zi - i - 1] };
        for c in 0..2 {
            for (a, b) in z.buf[c][a..b].iter_mut().zip(&k.buf[c][a..b]) {
                *a += *b;
            }
        }
    }
}
