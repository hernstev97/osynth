//! Eigenes Gerät aus `osynth-geraete` als Kandidat: `eigen:kanal-eq`, `eigen:kompressor`,
//! `eigen:werkzeug`, `eigen:limiter`.
//!
//! ## Was der Kandidat tut
//! Er hält die Einstellungen als [`EigenGeraet`] (wie das Projektmodell) und daneben das
//! rechnende Gerät ([`Geteilt`] und [`Instanz`]), so wie die Engine es anlegt. `rechnen` ruft
//! `Instanz::prozess` Block für Block an Ort und Stelle auf, ohne Sidechain, mit dem
//! Denormal-Schutz je Block wie in der Engine. `blockzeiten_ns` ist die Zeit um `prozess`.
//! Es läuft kein eigener Prozess.
//!
//! ## Parameter und Zustand über einen Neustart
//! Die Einstellungen im [`EigenGeraet`] sind die Wahrheit. `parameter_setzen` und
//! `zustand_setzen` ändern sie und gleichen das laufende Gerät ab; es gleitet dann knackfrei zum
//! neuen Wert. [`Kandidat::neu_starten`] legt Gerät und Anzeige neu an und rastet alle Werte ein
//! (`Instanz::neu`): Filter und Hüllkurven leer, nichts gleitet mehr. Für eine Messung im
//! eingeschwungenen Zustand also erst setzen, dann `neu_starten`.
//!
//! Der Zustand ist das [`EigenGeraet`] als JSON, dasselbe Format wie `Plugin::eigen` im Projekt.
//! Ein neuer Zustand verwirft die Liste der gesetzten Parameter in [`Kandidat::info`].
//!
//! Eine schnelle Betriebsart wie beim Plugin gibt es nicht; das Neuanlegen kostet nichts.
//!
//! ## Parameter
//! IDs, Bereiche und Namen kommen aus `osynth_modell::geraete` (`eq_param`, `komp_param`).
//! [`Kandidat::parameter`] nennt, was [`EigenGeraet::parameter`] nennt: beim Kompressor alles,
//! beim Kanal-EQ die globalen Parameter (IDs 0 bis 8, siehe unten) und die Parameter der
//! angelegten Bänder. Setzen kann man jede belegte ID, auch die eines Bands, das es noch nicht
//! gibt.
//!
//! `stufen` zählt wie bei fremden Plugins die Schritte, also Werte − 1 (Schalter: 1); Stufe `i`
//! liegt bei `i / stufen`.
//!
//! `parameter_setzen_text` nimmt
//! * den natürlichen Wert als Zahl: „1000“ (Hz), „-6.5“ (dB), „250“ (ms), „0,5“ (Anteil 0…1),
//! * dieselbe Zahl mit passender Einheit: „1 kHz“, „+6 dB“, „0,25 s“, „50 %“, „4:1“,
//! * bei Auswahl-Parametern den Namen der Stufe („Glocke“, „24 dB/Okt“) oder ihre Nummer ab 0,
//! * bei Schaltern „An“/„Aus“ oder 1/0.
//!
//! Ein Wert außerhalb des Bereichs ist ein Fehler (das Modell würde ihn still begrenzen).
//!
//! ## Ein Band im Kanal-EQ anlegen
//! Der Kanal-EQ hat 24 Plätze (0…23), in der Werkseinstellung ist keiner belegt. Die ID eines
//! Band-Parameters ist `16 + 16 · platz + k` ([`osynth_modell::eq_param::band`]):
//!
//! | k | Parameter | Bereich | neu angelegt |
//! |---|---|---|---|
//! | 0 | angelegt (`BENUTZT`) | Aus/An | An |
//! | 1 | an (`AN`) | Aus/An | An |
//! | 2 | Art (`TYP`) | Glocke, Tiefen-Shelf, Höhen-Shelf, Hochpass, Tiefpass, Kerbe, Bandpass, Kippe | Glocke |
//! | 3 | Frequenz | 10 Hz … 30 kHz, logarithmisch | 1000 Hz |
//! | 4 | Gain | −30 … +30 dB | 0 dB |
//! | 5 | Q | 0,025 … 40, logarithmisch | 1 |
//! | 6 | Flanke | 6, 12, 18, 24, 36, 48, 72, 96 dB/Okt | 12 dB/Okt |
//! | 7 | Kanal | Stereo, Links, Rechts, Mitte, Seite | Stereo |
//! | 8…13 | Dynamik, Schwelle, Schwelle automatisch, Attack, Release, Dynamik-Quelle | | Dynamik 0 dB = statisch |
//!
//! **Das Setzen irgendeines Band-Parameters legt das Band an** (außer „angelegt“ = Aus, das
//! entfernt es). Ein neues Band ist an, eine Glocke bei 1 kHz mit 0 dB und Q 1. „angelegt“ und
//! „an“ muss man also nicht eigens setzen. Ein Band wirkt, wenn es angelegt und an ist. Für eine
//! Glocke bei 1 kHz mit +6 dB auf Platz 0 reicht:
//!
//! ```text
//! parameter_setzen_text(19, "1000")   // 16 + 3: Band 1 Frequenz
//! parameter_setzen_text(20, "6")      // 16 + 4: Band 1 Gain
//! ```
//!
//! Für ein anderes Filter zusätzlich Art (18), Q (21) und die Flanke (22). Gain wirkt nur bei
//! Glocke, Shelf und den Kippen. Die Gain-Skalierung (ID 1, 0…2, Vorgabe 1) multipliziert die
//! Gains aller Bänder.
//!
//! ## Seit OSY-59: zweiter Block je Band und globale Parameter
//! Je Band liegt ein zweiter Block bei `400 + 16 · platz + k`
//! ([`osynth_modell::eq_param::band_ext`]):
//!
//! | k | Parameter | Bereich | neu angelegt |
//! |---|---|---|---|
//! | 0 | Form (`FORM`) | die acht Arten von oben, dazu Kipp-Shelf, Flache Kippe, Allpass | Glocke |
//! | 1 | Steilwand (`STEILWAND`) | Aus/An; nur Hoch- und Tiefpass (Brickwall statt der Flanke) | Aus |
//! | 2 | Rechenstand (`STAND`) | 0 = wie bis r521, 1 = aktuell; steht nicht in der Liste | 1 |
//!
//! „Art“ (k = 2 im ersten Block) kennt weiter nur die acht alten Arten (so trifft Automation
//! aus alten Projekten dieselbe Art); für die neuen Formen „Form“ setzen. Die Flanke gilt jetzt
//! auch für Glocke, Kerbe und Bandpass (12, 24, 36, 48, 72, 96 dB/Okt; 6 und 18 rechnen wie die
//! nächste Stufe darunter), für Kipp-Shelf und Allpass (alle acht Stufen).
//!
//! Q zählt wie im Projekt (eigene Zählung): Glocke, Kerbe, Bandpass Mittenfrequenz durch
//! Bandbreite; Shelf, Kipp-Shelf, Hoch-, Tiefpass, Allpass 0,7071 = Butterworth. Pro-Q 4 zeigt
//! bei jeder Art das √2-fache: Für dieselbe Kurve also **Q des Vorbilds · 0,7071** setzen.
//!
//! Globale Parameter:
//!
//! | ID | Parameter | Bereich | Vorgabe |
//! |---|---|---|---|
//! | 0 | Ausgang | −36 … +36 dB | 0 dB |
//! | 1 | Gain-Skalierung | 0 … 2 (0 … 200 %) | 1 |
//! | 2 | Phasenmodus | Ohne Latenz, Natürliche Phase, Lineare Phase | Ohne Latenz |
//! | 3 | Auflösung (nur Lineare Phase) | Niedrig, Mittel, Hoch, Sehr hoch, Maximal | Mittel |
//! | 4 | Charakter | Sauber, Dezent, Warm | Sauber |
//! | 5 | Auto Gain | Aus/An | Aus |
//! | 6 | Balance | −1 … +1 | 0 |
//! | 7 | Balance-Art | Links/Rechts, Mitte/Seite | Links/Rechts |
//! | 8 | Phase drehen | Aus/An | Aus |
//!
//! Phasenmodus und Auflösung bestimmen die Latenz (0 / 320 / 3072 … 66 560 Samples bei 48 kHz)
//! und gelten für ein laufendes Gerät nicht mehr: erst setzen, dann `neu_starten` (das legt
//! das Gerät mit dem neuen Modus an; `latenz()` stimmt danach).
//!
//! ## Ein Band in der Multiband-Dynamik anlegen (`eigen:multiband`)
//! Sechs Plätze (0…5), in der Werkseinstellung ist keiner belegt. Die ID eines Band-Parameters
//! ist `16 + 32 · platz + k` ([`osynth_modell::multiband_param::band`]): k = 0 angelegt, 1 an,
//! 2 von (Hz), 3 bis (Hz), 4 Flanke unten, 5 Flanke oben (dB/Okt), 6 Art (Kompression,
//! Expansion), 7 Schwelle, 8 Bereich, 9 Ratio, 10 Knie, 11 Attack, 12 Release (0…1),
//! 13 Lookahead (ms), 14 Pegel, 15 Balance Mitte/Seite, 16 Kopplung (0…2), 17 Kanal, 18 Quelle,
//! 19 Erkennung frei, 20 und 21 ihr Bereich, 22 Solo, 23 Stumm, 24 Abhören. Global: 0 Modus
//! (Dynamisch, Linear, Minimal), 1 Überabtastung (Aus, 2×, 4×), 2 Lookahead, 3 Mix (0…2),
//! 4 Eingang, 5 Ausgang. Wie beim Kanal-EQ legt das Setzen eines Band-Parameters das Band an;
//! ein neues Band ist neutral (Bereich 0 dB). Modus, Überabtastung und Lookahead-Schalter
//! bestimmen die Latenz und gelten ab dem nächsten [`Kandidat::neu_starten`].
//!
//! ## Limiter (`eigen:limiter`)
//! IDs und Bereiche aus [`osynth_modell::limiter_param`]. Die gemeldete Latenz hängt nur an der
//! Abtastrate (48 kHz: 412 Samples), an keiner Einstellung.
//!
//! | ID | Parameter | Bereich | Werkseinstellung |
//! |---|---|---|---|
//! | 0 | Verstärkung | 0 … +30 dB | 0 dB |
//! | 3 | Lookahead | 0 … 5 ms | 1,5 ms |
//! | 6 | Kopplung Transienten | 0 … 1 (auch „50 %“) | 1 |
//! | 7 | Kopplung Release | 0 … 1 | 1 |
//! | 9 | True Peak | Aus/An | An |
//! | 10 | DC-Filter | Aus/An | Aus |
//! | 12 | 1:1 Abhören | Aus/An | Aus |
//! | 13 | Differenz abhören | Aus/An | Aus |
//! | 14 | Rauschformung | 0 Flach, 1 Einfach, 2 Optimiert, 3 Gewichtet | Optimiert |
//! | 15 | Sidechain löst aus | Aus/An (der Messplatz legt keine Sidechain an: ohne Wirkung) | Aus |
//! | 16 | Stil | 0 Klar, 1 Transparent, 2 Druckvoll, 3 Laut, 4 Sanft, 5 Wuchtig, 6 Ausgewogen, 7 Gruppe | Klar |
//! | 17 | Überabtastung | 0 Aus, 1 = 2×, 2 = 4×, 3 = 8×, 4 = 16×, 5 = 32× | Aus |
//! | 18 | Dithering | 0 Aus, 1 = 16 Bit, 2 = 24 Bit, 3 = 18 Bit, 4 = 20 Bit, 5 = 22 Bit | Aus |
//! | 19 | Deckel | −30 … 0 dB (dBTP, wenn True Peak an ist) | −1 dB |
//! | 20 | Attack | 0 … 10 000 ms (Reglerweg 10 s · n⁴) | 250 ms |
//! | 21 | Release | 0 … 10 000 ms (Reglerweg (19 · n)³ ms, Ende 10 s) | 200 ms |
//!
//! Die IDs 1, 2, 4, 5, 8 und 11 (Deckel, Stil, Attack, Release, Überabtastung, Dithering) gibt
//! es weiter, mit Stufenzahl und Bereich von vor OSY-60 (Deckel −12 … 0 dB, fünf Stile,
//! Attack und Release 10 … 1000 ms logarithmisch, Überabtastung bis 8×, Dither 16 und 24 Bit):
//! Automation aus alten Projekten liegt normiert vor und trifft so dieselben Werte wie damals.
//! Messreihen benutzen die IDs 16 bis 21.
//!
//! Die Stile entsprechen denen von Pro-L 2 so: Transparent → Transparent (1), Punchy → Wuchtig
//! (5), Dynamic → Druckvoll (2), Allround → Ausgewogen (6), Aggressive → Laut (3), Modern →
//! Klar (0), Bus → Gruppe (7), Safe → Sanft (4). Dieselbe Fallliste für beide erzeugt
//! `tools/messplatz/reihe_l_limiter.py`; der Abgleich steht in
//! `docs/messungen/messplatz/l-limiter/bericht.md`.
use super::anzeige::{Einheit, gleich_machen, zahl_lesen};
use super::{Kandidat, Parameter};
use crate::aufnahme::{KandidatInfo, ParamStand, Stereo};
use osynth_geraete::bausteine::denormal::Schutz;
use osynth_geraete::{Geteilt, Instanz};
use osynth_modell::{EigenArt, EigenGeraet, ParamBereich, ParamEinheit, param_bereich, param_name};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use std::time::Instant;

/// Ein eigenes Gerät. Siehe die Doku des Moduls.
pub struct EigenKandidat {
    spec: String,
    geraet: EigenGeraet,
    geteilt: Arc<Geteilt>,
    instanz: Instanz,
    abtastrate: u32,
    blockgroesse: usize,
    zeiten: Vec<u64>,
    /// gesetzte Parameter in der Reihenfolge des letzten Setzens
    gesetzt: Vec<ParamStand>,
    zustand_sha: Option<String>,
}

/// Art aus der Beschreibung: `eigen:kanal-eq`, `eigen:kompressor`, `eigen:werkzeug`, `eigen:limiter`,
/// `eigen:multiband`, `eigen:sampler`, `eigen:clipper`, `eigen:transient`, `eigen:auf-ab`.
pub fn art_lesen(spec: &str) -> Result<EigenArt, String> {
    match spec.strip_prefix("eigen:") {
        Some("kanal-eq") => Ok(EigenArt::KanalEq),
        Some("kompressor") => Ok(EigenArt::Kompressor),
        Some("werkzeug") => Ok(EigenArt::Werkzeug),
        Some("limiter") => Ok(EigenArt::Limiter),
        Some("multiband") => Ok(EigenArt::Multiband),
        Some("sampler") => Ok(EigenArt::Sampler),
        Some("clipper") => Ok(EigenArt::Clipper),
        Some("transient") => Ok(EigenArt::Transient),
        Some("auf-ab") => Ok(EigenArt::AufAb),
        Some("lfo-tool") | Some("l-faux") => Ok(EigenArt::LfoTool),
        Some("raumhall") | Some("reverb") => Ok(EigenArt::Reverb),
        Some("echo") | Some("delay") => Ok(EigenArt::Delay),
        Some("chorus") => Ok(EigenArt::Chorus),
        Some("flanger") => Ok(EigenArt::Flanger),
        Some("phaser") => Ok(EigenArt::Phaser),
        Some("analyse") => Ok(EigenArt::Analyse),
        Some("modular") => Ok(EigenArt::Modular),
        Some("opto-2a") | Some("opto2a") => Ok(EigenArt::Opto2a),
        Some("passiv-eq") | Some("passiv-eq-1a") | Some("passiv-eq1a") => Ok(EigenArt::PassivEq1a),
        _ => Err(format!(
            "„{spec}“: eigene Geräte sind „eigen:kanal-eq“, „eigen:kompressor“, „eigen:werkzeug“, „eigen:limiter“, „eigen:multiband“, „eigen:sampler“, „eigen:clipper“, „eigen:transient“, „eigen:auf-ab“, „eigen:l-faux“, „eigen:raumhall“, „eigen:echo“, „eigen:chorus“, „eigen:flanger“, „eigen:phaser“, „eigen:analyse“, „eigen:modular“, „eigen:opto-2a“ und „eigen:passiv-eq“"
        )),
    }
}

impl EigenKandidat {
    /// Gerät nach Beschreibung mit Werkseinstellungen anlegen.
    pub fn oeffnen(spec: &str, abtastrate: u32, blockgroesse: usize) -> Result<EigenKandidat, String> {
        let art = art_lesen(spec)?;
        if blockgroesse == 0 || abtastrate == 0 {
            return Err(format!("Abtastrate {abtastrate}, Blockgröße {blockgroesse}: beide müssen größer als 0 sein"));
        }
        let geraet = art.standard();
        let geteilt = Geteilt::neu(&geraet);
        let instanz = Instanz::neu(geteilt.clone(), abtastrate as f64, blockgroesse);
        Ok(EigenKandidat { spec: spec.to_string(), geraet, geteilt, instanz, abtastrate, blockgroesse, zeiten: Vec::new(), gesetzt: Vec::new(), zustand_sha: None })
    }

    /// Die Einstellungen, wie sie gerade gelten.
    pub fn geraet(&self) -> &EigenGeraet {
        &self.geraet
    }

    fn art(&self) -> EigenArt {
        self.geraet.art().expect("Messplatz-Kandidat ist immer ein bekanntes eigenes Gerät")
    }

    fn bereich(&self, id: u32) -> Result<ParamBereich, String> {
        param_bereich(self.art(), id).ok_or_else(|| format!("{}: Parameter {id} gibt es nicht", self.art().name()))
    }

    /// Natürlichen Wert setzen, das laufende Gerät abgleichen, für `info` merken.
    fn setzen(&mut self, id: u32, wert: f64) -> Result<(), String> {
        let b = self.bereich(id)?;
        let name = param_name(self.art(), id).unwrap_or_default();
        if !wert.is_finite() || wert < b.min - 1e-9 || wert > b.max + 1e-9 {
            return Err(format!("{} „{name}“: {wert} liegt außerhalb von {} … {}", self.art().name(), b.text(b.min), b.text(b.max)));
        }
        self.geraet.setzen(id, wert);
        self.geteilt.abgleichen(&self.geraet);
        let ist = self.geraet.wert(id).unwrap_or(wert);
        self.gesetzt.retain(|p| p.id != id);
        self.gesetzt.push(ParamStand { id, name, normiert: b.normiert(ist), text: b.text(ist) });
        Ok(())
    }
}

/// Stufen wie bei fremden Plugins: Schritte, also Werte − 1.
fn schritte(b: &ParamBereich) -> u32 {
    b.stufen().saturating_sub(1)
}

/// Text in den natürlichen Wert eines Parameters umrechnen (noch nicht auf den Bereich geprüft).
fn wert_lesen(b: &ParamBereich, text: &str) -> Result<f64, String> {
    let t = gleich_machen(text);
    match b.einheit {
        ParamEinheit::Auswahl(namen) => {
            if let Some(i) = namen.iter().position(|n| gleich_machen(n) == t) {
                return Ok(i as f64);
            }
            // Nummer der Stufe ab 0, nur als reine ganze Zahl
            if let Ok(i) = t.parse::<usize>() {
                return Ok(i as f64);
            }
            Err(format!("„{text}“ ist keine Stufe. Stufen: {}", namen.iter().map(|n| format!("„{n}“")).collect::<Vec<_>>().join(", ")))
        }
        ParamEinheit::Schalter => match t.as_str() {
            "an" | "ein" | "1" | "ja" => Ok(1.0),
            "aus" | "0" | "nein" => Ok(0.0),
            _ => Err(format!("„{text}“: ein Schalter nimmt „An“ oder „Aus“")),
        },
        einheit => {
            let z = zahl_lesen(text).ok_or_else(|| format!("„{text}“ ist keine Zahl"))?;
            let verhaeltnis = Einheit::Andere(":1".into());
            let oktave = [Einheit::Andere("db/okt".into()), Einheit::Andere("db/oct".into())];
            match (&z.einheit, einheit) {
                (Einheit::Keine, _) => Ok(z.wert),
                (Einheit::Hz, ParamEinheit::Hz) | (Einheit::Db, ParamEinheit::Db) | (Einheit::Ms, ParamEinheit::Ms) => Ok(z.wert),
                // natürlicher Wert ist der Anteil 0…1 (bzw. 0…2), die Anzeige Prozent
                (Einheit::Prozent, ParamEinheit::Prozent) => Ok(z.wert / 100.0),
                (Einheit::Andere(u), ParamEinheit::Grad) if u == "°" || u == "grad" || u == "deg" => Ok(z.wert),
                (e, ParamEinheit::Verhaeltnis) if *e == verhaeltnis => Ok(z.wert),
                (e, ParamEinheit::DbProOktave) if oktave.contains(e) => Ok(z.wert),
                _ => Err(format!("Einheit von „{text}“ passt nicht zum Parameter (Anzeige etwa „{}“)", b.text(b.standard))),
            }
        }
    }
}

impl Kandidat for EigenKandidat {
    fn info(&self) -> KandidatInfo {
        KandidatInfo { name: format!("OSYNTH {}", self.art().name()), spec: self.spec.clone(), parameter: self.gesetzt.clone(), zustand_sha256: self.zustand_sha.clone() }
    }

    fn abtastrate(&self) -> u32 {
        self.abtastrate
    }

    fn blockgroesse(&self) -> usize {
        self.blockgroesse
    }

    fn latenz(&mut self) -> u32 {
        self.instanz.latenz() as u32
    }

    fn neu_starten(&mut self) -> Result<(), String> {
        self.geteilt = Geteilt::neu(&self.geraet);
        self.instanz = Instanz::neu(self.geteilt.clone(), self.abtastrate as f64, self.blockgroesse);
        Ok(())
    }

    fn rechnen(&mut self, ein: &Stereo) -> Result<Stereo, String> {
        self.rechnen_mit(ein, None)
    }

    fn hat_sidechain(&mut self) -> bool {
        true
    }

    /// Das Sidechain-Signal geht je Block an `Instanz::prozess`, so wie die Engine es übergibt.
    /// Ob das Gerät darauf hört, entscheidet seine Einstellung (z. B. die Dynamik-Quelle).
    fn rechnen_mit(&mut self, ein: &Stereo, sidechain: Option<&Stereo>) -> Result<Stereo, String> {
        if ein.l.len() != ein.r.len() {
            return Err(format!("Eingang: links {} Samples, rechts {}", ein.l.len(), ein.r.len()));
        }
        if let Some(sc) = sidechain
            && (sc.l.len() != ein.len() || sc.r.len() != ein.len())
        {
            return Err(format!("Sidechain: {} / {} Samples, das Hauptsignal hat {}", sc.l.len(), sc.r.len(), ein.len()));
        }
        let mut aus = ein.clone();
        self.zeiten.clear();
        let b = self.blockgroesse;
        for (i, (l, r)) in aus.l.chunks_mut(b).zip(aus.r.chunks_mut(b)).enumerate() {
            // wie `Kern::prozess` der Engine: FTZ/DAZ für die Dauer des Blocks
            let _schutz = Schutz::an();
            let von = i * b;
            let neben = sidechain.map(|sc| [&sc.l[von..von + l.len()], &sc.r[von..von + l.len()]]);
            let t0 = Instant::now();
            self.instanz.prozess(l, r, neben);
            self.zeiten.push(t0.elapsed().as_nanos() as u64);
        }
        Ok(aus)
    }

    fn blockzeiten_ns(&self) -> &[u64] {
        &self.zeiten
    }

    fn parameter(&mut self) -> Result<Vec<Parameter>, String> {
        Ok(self
            .geraet
            .parameter()
            .into_iter()
            .map(|p| {
                let wert = self.geraet.wert(p.id).unwrap_or(p.bereich.standard);
                Parameter { id: p.id, name: p.name, wert: p.bereich.normiert(wert), standard: p.bereich.normiert(p.bereich.standard), text: p.bereich.text(wert), stufen: schritte(&p.bereich) }
            })
            .collect())
    }

    fn parameter_setzen(&mut self, id: u32, normiert: f64) -> Result<(), String> {
        if !(0.0..=1.0).contains(&normiert) {
            return Err(format!("Parameter {id}: normierter Wert {normiert} liegt nicht in 0…1"));
        }
        let b = self.bereich(id)?;
        self.setzen(id, b.wert(normiert))
    }

    fn parameter_setzen_text(&mut self, id: u32, text: &str) -> Result<(), String> {
        let b = self.bereich(id)?;
        let wert = wert_lesen(&b, text).map_err(|e| format!("{} „{}“: {e}", self.art().name(), param_name(self.art(), id).unwrap_or_default()))?;
        self.setzen(id, wert)
    }

    fn parameter_text(&mut self, id: u32, normiert: f64) -> Result<String, String> {
        let b = self.bereich(id)?;
        Ok(b.text(b.wert(normiert)))
    }

    fn zustand_holen(&mut self) -> Result<Vec<u8>, String> {
        serde_json::to_vec(&self.geraet).map_err(|e| e.to_string())
    }

    fn zustand_setzen(&mut self, daten: &[u8]) -> Result<(), String> {
        let neu: EigenGeraet = serde_json::from_slice(daten).map_err(|e| format!("Zustand ist kein eigenes Gerät als JSON: {e}"))?;
        let Some(neu_art) = neu.art() else {
            let art = neu.unbekannt().map(|u| u.art.as_str()).unwrap_or("unbekannt");
            return Err(format!("Zustand gehört zu einem unbekannten Gerät („{art}“), geöffnet ist „{}“", self.art().name()));
        };
        if neu_art != self.art() {
            return Err(format!("Zustand gehört zu „{}“, geöffnet ist „{}“", neu_art.name(), self.art().name()));
        }
        self.geraet = neu;
        self.geteilt.abgleichen(&self.geraet);
        self.zustand_sha = Some(Sha256::digest(daten).iter().map(|b| format!("{b:02x}")).collect());
        self.gesetzt.clear();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use osynth_modell::{eq_param, komp_param};

    #[test]
    fn texte_in_werte() {
        let frequenz = param_bereich(EigenArt::KanalEq, eq_param::band(0, eq_param::FREQUENZ)).unwrap();
        assert_eq!(wert_lesen(&frequenz, "1000"), Ok(1000.0));
        assert_eq!(wert_lesen(&frequenz, "1,8 kHz"), Ok(1800.0));
        assert!(wert_lesen(&frequenz, "6 dB").is_err());
        let gain = param_bereich(EigenArt::KanalEq, eq_param::band(0, eq_param::GAIN)).unwrap();
        assert_eq!(wert_lesen(&gain, "-6.5"), Ok(-6.5));
        assert_eq!(wert_lesen(&gain, "−6,5 dB"), Ok(-6.5));
        let art = param_bereich(EigenArt::KanalEq, eq_param::band(0, eq_param::TYP)).unwrap();
        assert_eq!(wert_lesen(&art, "höhen-shelf"), Ok(2.0));
        assert_eq!(wert_lesen(&art, "3"), Ok(3.0));
        assert!(wert_lesen(&art, "Glöckchen").unwrap_err().contains("„Glocke“"));
        let flanke = param_bereich(EigenArt::KanalEq, eq_param::band(0, eq_param::FLANKE)).unwrap();
        assert_eq!(wert_lesen(&flanke, "24 dB/Okt"), Ok(3.0));
        let an = param_bereich(EigenArt::KanalEq, eq_param::band(0, eq_param::AN)).unwrap();
        assert_eq!(wert_lesen(&an, "Aus"), Ok(0.0));
        let ratio = param_bereich(EigenArt::Kompressor, komp_param::RATIO).unwrap();
        assert_eq!(wert_lesen(&ratio, "4:1"), Ok(4.0));
        let attack = param_bereich(EigenArt::Kompressor, komp_param::ATTACK).unwrap();
        assert_eq!(wert_lesen(&attack, "0,1 s"), Ok(100.0));
        let mix = param_bereich(EigenArt::Kompressor, komp_param::MIX).unwrap();
        assert_eq!(wert_lesen(&mix, "50 %"), Ok(0.5));
        assert_eq!(wert_lesen(&mix, "0.5"), Ok(0.5));
    }
}
