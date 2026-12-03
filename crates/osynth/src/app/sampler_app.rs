//! OSYNTH Sampler in der App (OSY-99): Sample-Import & Analyse („Original“ / „Optimiert“),
//! Zahnrad-Aktionen, Zuschneiden (Crop), Flex-Transienten-Slices, MIDI-Muster erzeugen,
//! Recorder-Steuerung (OSY-74) und Drag & Drop.
use super::{App, Dialog};
use crate::eigen::sampler::{self, EingangsWahl, SamplerAktion, SamplerAnalyse, SamplerKontext};
use eframe::egui::{self, Pos2};
use osynth_engine::Befehl;
use osynth_geraete::sampler::{
    loop_suchen, optimieren, pegel_optimieren, slices_berechnen, stille_abschneiden, tempo_aus_loop_laenge, tonhoehe_erkennen,
};
use osynth_modell::{
    Clip, ClipInhalt, EigenArt, EigenGeraet, ImportArt, MidiClip, Note, SampleVerweis, SamplerEinstellung, SamplerModus, SliceArt, SpurArt,
    neue_id,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn stamm(datei: &str) -> String {
    Path::new(datei)
        .file_stem()
        .map(|n| n.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| datei.to_string())
}

fn sampler_finden_mut<'a>(projekt: &'a mut osynth_modell::Projekt, plugin_id: &str) -> Option<(String, &'a mut SamplerEinstellung)> {
    for s in &mut projekt.spuren {
        for g in &mut s.kanal.geraete {
            if g.id == plugin_id
                && let Some(EigenGeraet::Sampler(e)) = &mut g.eigen
            {
                return Some((s.id.clone(), e));
            }
        }
        if let Some(kit) = &mut s.drumkit {
            for kl in &mut kit.klaenge {
                for g in &mut kl.kanal.geraete {
                    if g.id == plugin_id
                        && let Some(EigenGeraet::Sampler(e)) = &mut g.eigen
                    {
                        return Some((s.id.clone(), e));
                    }
                }
            }
        }
    }
    None
}

fn sampler_eingaenge(ctx: &egui::Context, engine: Option<&osynth_engine::Engine>) -> Vec<EingangsWahl> {
    let mut liste = Vec::new();
    if let Some(e) = engine {
        let g = crate::eingangswahl::geraete(ctx, e);
        let n = g.audio_ein.len();
        let mut i = 0usize;
        while i < n {
            let geraet = g.audio_ein[i].geraet.clone();
            let mut ende = i + 1;
            while ende < n && g.audio_ein[ende].geraet == geraet {
                ende += 1;
            }
            let kurz = crate::eingangswahl::geraet_kurz(&geraet);
            let mut k = i;
            while k + 1 < ende {
                liste.push(EingangsWahl {
                    erster: k as u16,
                    stereo: true,
                    name: format!("Eingang {}–{} ({kurz})", k + 1, k + 2),
                });
                k += 2;
            }
            for m in i..ende {
                liste.push(EingangsWahl {
                    erster: m as u16,
                    stereo: false,
                    name: format!("Eingang {} ({kurz})", m + 1),
                });
            }
            i = ende;
        }
    }
    if liste.is_empty() {
        liste.push(EingangsWahl { erster: 0, stereo: true, name: "Eingang 1–2".into() });
        liste.push(EingangsWahl { erster: 0, stereo: false, name: "Eingang 1".into() });
        liste.push(EingangsWahl { erster: 1, stereo: false, name: "Eingang 2".into() });
    }
    liste
}

fn transienten_fuer_pcm(l: &[f32], r: &[f32], sr: u32) -> Vec<(f64, f32)> {
    let n = l.len().max(r.len());
    if n == 0 {
        return Vec::new();
    }
    let stereo = [l.to_vec(), if r.len() == l.len() { r.to_vec() } else { l.to_vec() }];
    let tr = osynth_stretch::transienten(&stereo, sr.max(1));
    tr.into_iter().map(|t| (t.frame as f64 / n as f64, t.staerke)).collect()
}

fn slices_aktualisieren(e: &mut SamplerEinstellung, l: &[f32], r: &[f32], sr: u32, projekt_bpm: f64) {
    let n = l.len().max(r.len());
    let dauer_s = n as f64 / sr.max(1) as f64;
    let bpm = e.quell_tempo.unwrap_or(projekt_bpm);
    let tr = if e.slice_art == SliceArt::Transienten { transienten_fuer_pcm(l, r, sr) } else { Vec::new() };
    e.slices = slices_berechnen(
        e.slice_art,
        e.start,
        e.ende,
        dauer_s,
        bpm,
        e.slice_empfindlichkeit,
        e.slice_raster,
        e.slice_anzahl,
        &tr,
        &e.slices,
    );
}

impl App {
    /// Setzt zu Beginn jedes Bildes den Kontext für alle offenen Sampler-Fenster.
    pub(super) fn sampler_kontext_vorbereiten(&self, ctx: &egui::Context) {
        let quelle = self.sitzung.sample_quelle();
        let sample_pfad: Arc<dyn Fn(&SampleVerweis) -> PathBuf + Send + Sync> = Arc::new(move |s| quelle.pfad(s));
        let mut projekt_samples: Vec<SampleVerweis> = Vec::new();
        for (_, s) in self.sitzung.projekt.samples() {
            if !projekt_samples.iter().any(|x| x.inhalt == s.inhalt) {
                projekt_samples.push(s.clone());
            }
        }
        let eingaenge = sampler_eingaenge(ctx, self.engine.as_ref());
        sampler::kontext_setzen(
            ctx,
            SamplerKontext {
                sample_pfad,
                dnd_pos: self.dnd_pos,
                projekt_samples,
                tempo_bpm: self.sitzung.projekt.tempo,
                eingaenge,
            },
        );
    }

    /// Wayland-DnD von außen direkt auf eine offene Sampler-Ablagezone („Original“ / „Optimiert“).
    pub(super) fn sampler_ablegen(&mut self, pfade: &[PathBuf], pos: Pos2, ctx: &egui::Context) -> bool {
        let Some((plugin_id, art)) = sampler::ablage_bei(ctx, pos) else { return false };
        let Some(pfad) = pfade.first() else { return true };
        self.sampler_datei_laden(&plugin_id, pfad, art, ctx);
        true
    }

    /// OSY-74 / OSY-77: Laufende Sampler-Aufnahmen und Mithören stoppen (Projektwechsel, Beenden).
    pub(super) fn sampler_aufnahmen_stoppen(&mut self, ctx: &egui::Context) {
        let ids: Vec<String> = self
            .sitzung
            .projekt
            .spuren
            .iter()
            .flat_map(|s| s.kanal.geraete.iter())
            .filter(|g| g.eigen_art() == Some(EigenArt::Sampler))
            .map(|g| g.id.clone())
            .collect();
        for plugin_id in ids {
            self.befehl(Befehl::SamplerAufnahmeStop { plugin_id: plugin_id.clone() });
            self.befehl(Befehl::SamplerMithoeren { plugin_id, erster: 0, stereo: true, an: false });
        }
        sampler::zuruecksetzen(ctx);
    }

    /// Ergebnis einer fertigen Recorder-Aufnahme aus der Engine ins Projekt übernehmen.
    pub(super) fn sampler_aufnahme_uebernehmen(&mut self, plugin_id: &str, datei: &Path, ctx: &egui::Context) {
        if !datei.exists() {
            self.melden("Sampler-Aufnahme: Datei fehlt", true);
            return;
        }
        self.sampler_datei_laden(plugin_id, datei, ImportArt::Original, ctx);
        let (erster, stereo) = if let Some((_, e)) = sampler_finden_mut(&mut self.sitzung.projekt, plugin_id) {
            e.modus = SamplerModus::Classic;
            (e.rec_eingang_erster, e.rec_eingang_stereo)
        } else {
            (0, true)
        };
        sampler::mithoeren_setzen(ctx, plugin_id, false);
        self.befehl(Befehl::SamplerMithoeren { plugin_id: plugin_id.to_string(), erster, stereo, an: false });
        self.melden("Sampler-Aufnahme übernommen", false);
    }

    pub(super) fn sampler_aktion(&mut self, a: SamplerAktion, ctx: &egui::Context) {
        match a {
            SamplerAktion::DateiLaden { plugin_id, pfad, art } => self.sampler_datei_laden(&plugin_id, &pfad, art, ctx),
            SamplerAktion::SampleLaden { plugin_id, sample, art } => self.sampler_sample_laden(&plugin_id, sample, art, ctx),
            SamplerAktion::Dateidialog { plugin_id, art } => {
                self.dialog_starten(
                    move || {
                        rfd::FileDialog::new()
                            .set_title(match art {
                                ImportArt::Original => "Sample laden (Original)",
                                ImportArt::Optimiert => "Sample laden (Optimiert)",
                            })
                            .add_filter("Audio", &["wav", "wave", "aif", "aiff", "flac", "mp3", "ogg"])
                            .pick_file()
                            .map(|pfad| Dialog::SamplerAudio { plugin_id, pfad, art })
                    },
                    ctx,
                );
            }
            SamplerAktion::SampleEntfernen { plugin_id } => {
                if let Some((_, e)) = sampler_finden_mut(&mut self.sitzung.projekt, &plugin_id) {
                    e.sample = None;
                    e.sample_frames = 0;
                    e.quell_tempo = None;
                    e.slices.clear();
                    e.start = 0.0;
                    e.ende = 1.0;
                    e.sample_gain_db = 0.0;
                }
            }
            SamplerAktion::Analyse { plugin_id, art } => self.sampler_analyse(&plugin_id, art, ctx),
            SamplerAktion::MidiMusterErzeugen { plugin_id } => self.sampler_midi_muster(&plugin_id),
            SamplerAktion::AufnahmeStart { plugin_id } => {
                let Some((_, e)) = sampler_finden_mut(&mut self.sitzung.projekt, &plugin_id) else { return };
                let erster = e.rec_eingang_erster;
                let stereo = e.rec_eingang_stereo;
                let schwelle_db = (e.rec_start == osynth_modell::AufnahmeStart::Schwellwert).then_some(e.rec_schwelle_db);
                let mithoeren = sampler::mithoeren_aktiv(ctx, &plugin_id);
                self.befehl(Befehl::SamplerAufnahmeStart { plugin_id, erster, stereo, mithoeren, schwelle_db });
            }
            SamplerAktion::AufnahmeStop { plugin_id } => {
                self.befehl(Befehl::SamplerAufnahmeStop { plugin_id });
            }
            SamplerAktion::Mithoeren { plugin_id, an } => {
                let (erster, stereo) = sampler_finden_mut(&mut self.sitzung.projekt, &plugin_id)
                    .map(|(_, e)| (e.rec_eingang_erster, e.rec_eingang_stereo))
                    .unwrap_or((0, true));
                self.befehl(Befehl::SamplerMithoeren { plugin_id, erster, stereo, an });
            }
            SamplerAktion::Vorhoeren { plugin_id, note } => {
                if let Some((spur_id, _)) = sampler_finden_mut(&mut self.sitzung.projekt, &plugin_id) {
                    self.befehl(Befehl::NoteVorhoeren { spur_id: spur_id.clone(), tonhoehe: note, anschlag: 105, an: true });
                }
            }
            SamplerAktion::NeueSpurLeer => {
                let plugin_id = self.sampler_spur_anlegen("OSYNTH Sampler");
                self.eigen_in_geraeten_zeigen(ctx, &plugin_id);
            }
            SamplerAktion::NeueSpurMitSample { sample, art } => {
                let name = stamm(&sample.datei);
                let plugin_id = self.sampler_spur_anlegen(&name);
                self.sampler_sample_laden(&plugin_id, sample, art, ctx);
                self.eigen_in_geraeten_zeigen(ctx, &plugin_id);
            }
            SamplerAktion::NeueSpurMitDatei { pfad, art } => {
                let name = pfad
                    .file_stem()
                    .map(|n| n.to_string_lossy().to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "OSYNTH Sampler".into());
                let plugin_id = self.sampler_spur_anlegen(&name);
                self.sampler_datei_laden(&plugin_id, &pfad, art, ctx);
                self.eigen_in_geraeten_zeigen(ctx, &plugin_id);
            }
        }
    }

    fn sampler_spur_anlegen(&mut self, titel: &str) -> String {
        let p = &mut self.sitzung.projekt;
        let name = if p.spuren.iter().any(|s| s.name == titel) {
            crate::spuren::kopie_name(p, titel)
        } else {
            titel.to_string()
        };
        let s = p.spur_hinzufuegen(&name, SpurArt::Midi);
        let spur_id = s.id.clone();
        let plugin_id = s.kanal.eigenes_geraet_hinzufuegen(EigenArt::Sampler).id.clone();
        self.auswahl.spur_setzen(spur_id);
        self.auswahl.clips.clear();
        plugin_id
    }

    pub(super) fn sampler_datei_laden(&mut self, plugin_id: &str, pfad: &Path, art: ImportArt, ctx: &egui::Context) {
        let info = match self.sitzung.sample_importieren(pfad) {
            Ok(i) => i,
            Err(e) => return self.melden(format!("Sampler-Import: {e}"), true),
        };
        self.sampler_sample_laden(plugin_id, info.sample, art, ctx);
    }

    fn sampler_sample_laden(&mut self, plugin_id: &str, sample: SampleVerweis, art: ImportArt, ctx: &egui::Context) {
        let pfad = self.sitzung.sample_pfad(&sample);
        let (rate, l, r) = match sampler::datei_zu_pcm(&pfad) {
            Ok(v) => v,
            Err(e) => return self.melden(format!("Sampler laden: {e}"), true),
        };
        sampler::uebersicht_eintragen(ctx, sample.inhalt.clone(), &l, &r, rate);
        let frames = l.len() as u64;
        let projekt_bpm = self.sitzung.projekt.tempo;
        let Some((_, e)) = sampler_finden_mut(&mut self.sitzung.projekt, plugin_id) else { return };
        e.sample = Some(sample);
        e.import_art = art;
        e.sample_frames = frames;
        e.sample_rate = rate;
        e.start = 0.0;
        e.ende = 1.0;
        e.fade_in = 0.0;
        e.fade_out = 0.0;
        e.sample_gain_db = 0.0;
        e.root_key = 60;
        e.root_tune_cent = 0.0;
        e.loop_modus = osynth_modell::LoopModus::Aus;
        e.loop_start = 0.25;
        e.loop_ende = 0.75;
        e.quell_tempo = None;
        e.slices.clear();

        if art == ImportArt::Optimiert {
            let erg = optimieren(&l, &r, rate);
            e.start = erg.start;
            e.ende = erg.ende;
            e.sample_gain_db = erg.sample_gain_db;
            if let Some((note, cent)) = erg.stimmung {
                e.root_key = note;
                e.root_tune_cent = cent;
            }
            if let Some((modus, ls, le, xf)) = erg.schleife {
                e.loop_modus = modus;
                e.loop_start = ls;
                e.loop_ende = le;
                e.loop_xfade = xf;
            }
        }
        if e.modus == SamplerModus::Slice {
            slices_aktualisieren(e, &l, &r, rate, projekt_bpm);
        }
        if e.modus == SamplerModus::Recorder {
            e.modus = SamplerModus::Classic;
        }
    }

    fn sampler_analyse(&mut self, plugin_id: &str, art: SamplerAnalyse, ctx: &egui::Context) {
        if art == SamplerAnalyse::Standardwerte {
            if let Some((_, e)) = sampler_finden_mut(&mut self.sitzung.projekt, plugin_id) {
                let sample = e.sample.clone();
                let frames = e.sample_frames;
                let rate = e.sample_rate;
                let tempo = e.quell_tempo;
                *e = SamplerEinstellung { sample, sample_frames: frames, sample_rate: rate, quell_tempo: tempo, ..SamplerEinstellung::default() };
            }
            return;
        }
        if art == SamplerAnalyse::StartEndeZuruecksetzen {
            if let Some((_, e)) = sampler_finden_mut(&mut self.sitzung.projekt, plugin_id) {
                e.start = 0.0;
                e.ende = 1.0;
                e.fade_in = 0.0;
                e.fade_out = 0.0;
            }
            return;
        }

        let sample = match sampler_finden_mut(&mut self.sitzung.projekt, plugin_id).and_then(|(_, e)| e.sample.clone()) {
            Some(s) => s,
            None => return,
        };
        let pfad = self.sitzung.sample_pfad(&sample);
        let (rate, l, r) = match sampler::datei_zu_pcm(&pfad) {
            Ok(v) => v,
            Err(e) => return self.melden(format!("Sampler-Analyse: {e}"), true),
        };
        let projekt_bpm = self.sitzung.projekt.tempo;

        if art == SamplerAnalyse::Zuschneiden {
            let (start, ende) = match sampler_finden_mut(&mut self.sitzung.projekt, plugin_id) {
                Some((_, e)) => (e.start, e.ende),
                None => return,
            };
            let n = l.len();
            let a = ((start.clamp(0.0, 1.0) * n as f64).floor() as usize).min(n);
            let b = ((ende.clamp(0.0, 1.0) * n as f64).ceil() as usize).min(n);
            if b <= a + 8 {
                return self.melden("Zuschneiden: Bereich ist zu kurz", true);
            }
            let tmp = self.sitzung.ordner().join(format!(".crop-{}.wav", neue_id("smp")));
            let spec = hound::WavSpec { channels: 2, sample_rate: rate, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
            let res = (|| -> Result<(), String> {
                let mut w = hound::WavWriter::create(&tmp, spec).map_err(|e| e.to_string())?;
                for i in a..b {
                    w.write_sample(l[i]).map_err(|e| e.to_string())?;
                    w.write_sample(r.get(i).copied().unwrap_or(l[i])).map_err(|e| e.to_string())?;
                }
                w.finalize().map_err(|e| e.to_string())
            })();
            if let Err(e) = res {
                let _ = std::fs::remove_file(&tmp);
                return self.melden(format!("Zuschneiden fehlgeschlagen: {e}"), true);
            }
            let neu_sample = match self.sitzung.sample_importieren(&tmp) {
                Ok(mut info) => {
                    let _ = std::fs::remove_file(&tmp);
                    info.sample.datei = format!("{} (beschnitten).wav", stamm(&sample.datei));
                    info.sample
                }
                Err(e) => {
                    let _ = std::fs::remove_file(&tmp);
                    return self.melden(format!("Zuschneiden Import: {e}"), true);
                }
            };
            let neu_l = &l[a..b];
            let neu_r = &r[a.min(r.len())..b.min(r.len())];
            sampler::uebersicht_eintragen(ctx, neu_sample.inhalt.clone(), neu_l, neu_r, rate);
            if let Some((_, e)) = sampler_finden_mut(&mut self.sitzung.projekt, plugin_id) {
                e.sample = Some(neu_sample);
                e.sample_frames = (b - a) as u64;
                e.sample_rate = rate;
                e.start = 0.0;
                e.ende = 1.0;
                e.fade_in = 0.0;
                e.fade_out = 0.0;
                e.slices.clear();
                if e.modus == SamplerModus::Slice {
                    slices_aktualisieren(e, neu_l, neu_r, rate, projekt_bpm);
                }
            }
            self.melden("Sample auf Start–Ende zugeschnitten", false);
            return;
        }

        let Some((_, e)) = sampler_finden_mut(&mut self.sitzung.projekt, plugin_id) else { return };
        match art {
            SamplerAnalyse::Optimieren => {
                let erg = optimieren(&l, &r, rate);
                e.start = erg.start;
                e.ende = erg.ende;
                e.sample_gain_db = erg.sample_gain_db;
                if let Some((note, cent)) = erg.stimmung {
                    e.root_key = note;
                    e.root_tune_cent = cent;
                }
                if let Some((modus, ls, le, xf)) = erg.schleife {
                    e.loop_modus = modus;
                    e.loop_start = ls;
                    e.loop_ende = le;
                    e.loop_xfade = xf;
                }
                self.melden("Sample optimiert", false);
            }
            SamplerAnalyse::StilleAbschneiden => {
                let (a, b) = stille_abschneiden(&l, &r, rate);
                e.start = a;
                e.ende = b;
            }
            SamplerAnalyse::PegelOptimieren => {
                e.sample_gain_db = pegel_optimieren(&l, &r);
            }
            SamplerAnalyse::TonhoeheErkennen => {
                if let Some((note, cent)) = tonhoehe_erkennen(&l, &r, rate, e.start, e.ende) {
                    e.root_key = note;
                    e.root_tune_cent = cent;
                    let name = osynth_modell::notenname(note);
                    self.melden(format!("Grundton erkannt: {name} ({:+} ct)", cent.round() as i32), false);
                } else {
                    self.melden("Kein eindeutiger Grundton erkannt (z. B. Schlagzeug/Geräusch)", false);
                }
            }
            SamplerAnalyse::LoopSuchen => {
                if let Some((ls, le, xf)) = loop_suchen(&l, &r, rate, e.start, e.ende) {
                    e.loop_modus = osynth_modell::LoopModus::Vorwaerts;
                    e.loop_start = ls;
                    e.loop_ende = le;
                    e.loop_xfade = xf;
                } else {
                    self.melden("Kein geeigneter Loop gefunden (Sample zu kurz oder perkussiv)", false);
                }
            }
            SamplerAnalyse::TempoAbleiten => {
                let dauer_s = ((e.ende - e.start).max(0.01) * l.len() as f64) / rate.max(1) as f64;
                let bpm = tempo_aus_loop_laenge(dauer_s, projekt_bpm);
                e.quell_tempo = Some(bpm);
                self.melden(format!("Loop-Tempo abgeleitet: {:.1} BPM", bpm), false);
            }
            SamplerAnalyse::SlicesNeuBerechnen => {
                slices_aktualisieren(e, &l, &r, rate, projekt_bpm);
            }
            SamplerAnalyse::Zuschneiden | SamplerAnalyse::StartEndeZuruecksetzen | SamplerAnalyse::Standardwerte => {}
        }
    }

    fn sampler_midi_muster(&mut self, plugin_id: &str) {
        let Some((spur_id, slices, start_taste, dauer_s, sample_name)) = sampler_finden_mut(&mut self.sitzung.projekt, plugin_id).map(|(sid, e)| {
            let sl = if e.slices.is_empty() { vec![e.start] } else { e.slices.clone() };
            let dauer_s = e.sample_frames as f64 / e.sample_rate.max(1) as f64;
            let name = e.sample.as_ref().map(|s| stamm(&s.datei)).unwrap_or_else(|| "Slices".into());
            (sid, sl, e.slice_start_taste, dauer_s, name)
        }) else {
            return;
        };
        let bpm = self.sitzung.projekt.tempo.max(20.0);
        let gesamt_schlaege = if dauer_s > 0.05 { (dauer_s * bpm / 60.0).max(0.5) } else { (slices.len() as f64) * 0.5 };
        let mut noten = Vec::with_capacity(slices.len());
        let basis = slices.first().copied().unwrap_or(0.0);
        for (i, &s) in slices.iter().enumerate() {
            let naechster = slices.get(i + 1).copied().unwrap_or(1.0);
            let start = ((s - basis).max(0.0) * gesamt_schlaege).max(0.0);
            let laenge = ((naechster - s).max(0.01) * gesamt_schlaege).max(0.125);
            noten.push(Note {
                tonhoehe: start_taste.saturating_add(i as u8).min(127),
                start,
                laenge,
                anschlag: 100,
                kanal: 0,
                stumm: false,
            });
        }
        let clip_laenge = noten
            .iter()
            .map(|n| n.start + n.laenge)
            .fold(1.0f64, f64::max)
            .ceil()
            .max(1.0);
        let clip_id = neue_id("clip");
        let clip = Clip {
            id: clip_id.clone(),
            name: format!("{sample_name} (Slices)"),
            position: self.startmarker.max(0.0),
            laenge: clip_laenge,
            inhalt: ClipInhalt::Midi(MidiClip { noten, regler: Vec::new(), skala: None }),
            schleife: None,
            stumm: false,
            farbe: None,
        };
        if let Some(spur) = self.sitzung.projekt.spur_mut(&spur_id) {
            spur.clips.push(clip);
            self.auswahl.spur_setzen(spur_id);
            self.auswahl.clips = vec![clip_id];
            self.melden(format!("MIDI-Muster mit {} Slices erzeugt", slices.len()), false);
        }
    }
}
