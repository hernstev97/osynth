//! Reproduzierbarer Release-Benchmark für `projektstand::vergleiche` und `Projektspeicher::speichern`
//! (offline, stumm, deterministisch).
//!
//! Aufruf:
//! `cargo run --release -p projektstand --example diff_bench`

use std::hint::black_box;
use std::time::{Duration, Instant};

use projektstand::modell::{MidiClip, Note, ReglerArt, ReglerPunkt, ReglerSpur};
use projektstand::{
    ClipInhalt, PluginBearbeiten, PluginFormat, Projekt, Projektspeicher, SpurArt, vergleiche,
};

struct Rng(u64);
impl Rng {
    fn neu(saat: u64) -> Self {
        Self(saat)
    }
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
}

fn baue_projekt(
    spuren_n: usize,
    clips_gesamt: usize,
    noten_gesamt: usize,
    cc_gesamt: usize,
    haupt_anteil_prozent: usize,
) -> Projekt {
    let mut rng = Rng::neu(0x5EED_10B0_2026);
    let mut p = Projekt::neu("Bench-Projekt", 124.0);

    let haupt_noten = noten_gesamt * haupt_anteil_prozent / 100;
    let rest_noten = noten_gesamt - haupt_noten;
    let haupt_cc = cc_gesamt * haupt_anteil_prozent / 100;
    let rest_cc = cc_gesamt - haupt_cc;

    let mut verbleibende_clips = clips_gesamt;
    let mut rest_midi_clips = 0usize;
    let mut clips_pro_spur = Vec::with_capacity(spuren_n);
    for i in 0..spuren_n {
        let spuren_rest = spuren_n - i;
        let c = verbleibende_clips / spuren_rest;
        clips_pro_spur.push(c);
        verbleibende_clips -= c;
        if i > 0 && i % 2 == 0 {
            rest_midi_clips += c;
        }
    }
    if clips_pro_spur[0] > 1 {
        rest_midi_clips += clips_pro_spur[0] - 1;
    }

    let mut zu_verteilen_noten = rest_noten;
    let mut zu_verteilen_cc = rest_cc;
    let mut midi_clips_uebrig = rest_midi_clips.max(1);

    for s_idx in 0..spuren_n {
        let ist_midi = s_idx == 0 || s_idx % 2 == 0;
        let art = if ist_midi { SpurArt::Midi } else { SpurArt::Audio };
        let spur = p.spur_hinzufuegen(&format!("Spur {:02}", s_idx + 1), art);
        spur.kanal.lautstaerke_db = -3.0 + (s_idx % 7) as f64 * 0.5;
        let plugin = spur.kanal.plugin_hinzufuegen(
            PluginFormat::Clap,
            "",
            &format!("bench.fx.{s_idx}"),
            &format!("FX {:02}", s_idx + 1),
        );
        for k in 0..8 {
            plugin.parameter_setzen(&format!("Param {k}"), (k as f64) * 0.1);
        }

        for c_idx in 0..clips_pro_spur[s_idx] {
            let pos = c_idx as f64 * 16.0;
            if ist_midi {
                let (n_count, cc_count) = if s_idx == 0 && c_idx == 0 {
                    (haupt_noten, haupt_cc)
                } else {
                    let nc = zu_verteilen_noten / midi_clips_uebrig;
                    let cc = zu_verteilen_cc / midi_clips_uebrig;
                    zu_verteilen_noten -= nc;
                    zu_verteilen_cc -= cc;
                    midi_clips_uebrig = (midi_clips_uebrig - 1).max(1);
                    (nc, cc)
                };
                let mut noten = Vec::with_capacity(n_count);
                for j in 0..n_count {
                    let r = rng.next_u64();
                    noten.push(Note {
                        tonhoehe: 36 + (r % 48) as u8,
                        start: (j as f64) * 0.125,
                        laenge: 0.25 + ((r >> 8) % 4) as f64 * 0.125,
                        anschlag: 64 + ((r >> 16) % 60) as u8,
                        kanal: 0,
                        stumm: false,
                    });
                }
                let mut regler = Vec::new();
                if cc_count > 0 {
                    let mut punkte = Vec::with_capacity(cc_count);
                    for j in 0..cc_count {
                        let r = rng.next_u64();
                        punkte.push(ReglerPunkt {
                            zeit: (j as f64) * 0.25,
                            wert: (r % 128) as u16,
                        });
                    }
                    regler.push(ReglerSpur {
                        art: ReglerArt::MODULATION,
                        kanal: 0,
                        punkte,
                    });
                }
                spur.clip_hinzufuegen(
                    &format!("MIDI {s_idx}-{c_idx}"),
                    pos,
                    16.0,
                    ClipInhalt::Midi(MidiClip {
                        noten,
                        regler,
                        skala: None,
                    }),
                );
            } else {
                spur.clip_hinzufuegen(
                    &format!("Clip {s_idx}-{c_idx}"),
                    pos,
                    16.0,
                    ClipInhalt::Midi(MidiClip::default()),
                );
            }
        }
    }
    p
}

fn lokale_aenderung(alt: &Projekt) -> Projekt {
    let mut neu = alt.clone();
    neu.tempo = 126.5;
    neu.spuren[0].kanal.lautstaerke_db = -1.5;
    if let ClipInhalt::Midi(m) = &mut neu.spuren[0].clips[0].inhalt {
        let len = m.noten.len();
        for i in 0..5.min(len) {
            let idx = (i * len) / 5;
            m.noten[idx].tonhoehe = m.noten[idx].tonhoehe.saturating_add(1).min(120);
        }
        if let Some(r) = m.regler.first_mut() {
            let rlen = r.punkte.len();
            for i in 0..10.min(rlen) {
                let idx = (i * rlen) / 10;
                r.punkte[idx].wert = (r.punkte[idx].wert + 7) % 128;
            }
        }
    }
    neu
}

fn schwerfall_aenderung(alt: &Projekt) -> Projekt {
    let mut neu = alt.clone();
    if let ClipInhalt::Midi(m) = &mut neu.spuren[0].clips[0].inhalt {
        // Reihenfolge umkehren + 100 Noten ändern + 100 CC-Punkte umkehren/ändern
        m.noten.reverse();
        let len = m.noten.len();
        for i in 0..100.min(len) {
            m.noten[i].anschlag = (m.noten[i].anschlag % 100) + 20;
        }
        if let Some(r) = m.regler.first_mut() {
            r.punkte.reverse();
            let rlen = r.punkte.len();
            for i in 0..100.min(rlen) {
                r.punkte[i].wert = (r.punkte[i].wert + 13) % 128;
            }
        }
    }
    neu
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

#[allow(clippy::too_many_arguments)]
fn fall_messen(
    name: &str,
    spuren_n: usize,
    clips_n: usize,
    noten_n: usize,
    cc_n: usize,
    haupt_anteil_prozent: usize,
    wiederholungen_diff: usize,
    wiederholungen_save: usize,
) {
    println!("=== {name} ({spuren_n} Spuren, {clips_n} Clips, {noten_n} Noten, {cc_n} CC-Punkte) ===");
    let alt = baue_projekt(spuren_n, clips_n, noten_n, cc_n, haupt_anteil_prozent);
    let neu_lokal = lokale_aenderung(&alt);
    let neu_schwer = schwerfall_aenderung(&alt);

    let mut lokal_sum = Duration::ZERO;
    let mut lokal_len = 0usize;
    for _ in 0..wiederholungen_diff {
        let t0 = Instant::now();
        let d = vergleiche(&alt, &neu_lokal);
        lokal_sum += t0.elapsed();
        lokal_len = d.len();
        black_box(&d);
    }
    let lokal_avg = lokal_sum / wiederholungen_diff as u32;
    println!(
        "  vergleiche() [lokal, {wiederholungen_diff}x]:               {:>9.2} ms/Lauf (Änderungen: {lokal_len})",
        ms(lokal_avg)
    );

    let mut schwer_sum = Duration::ZERO;
    let mut schwer_len = 0usize;
    for _ in 0..wiederholungen_diff {
        let t0 = Instant::now();
        let d = vergleiche(&alt, &neu_schwer);
        schwer_sum += t0.elapsed();
        schwer_len = d.len();
        black_box(&d);
    }
    let schwer_avg = schwer_sum / wiederholungen_diff as u32;
    println!(
        "  vergleiche() [schwer/umsortiert, {wiederholungen_diff}x]:   {:>9.2} ms/Lauf (Änderungen: {schwer_len})",
        ms(schwer_avg)
    );

    let tmp = tempfile::tempdir().expect("tempdir");
    let ordner = tmp.path().join("P");
    let sp = Projektspeicher::anlegen(&ordner, &alt).expect("anlegen");
    sp.speichern(&alt, Some("v1")).expect("v1");
    let mut aktuell = alt.clone();
    let mut save_sum = Duration::ZERO;
    for i in 0..wiederholungen_save {
        aktuell.tempo = 124.0 + (i + 1) as f64 * 0.25;
        let t0 = Instant::now();
        let erg = sp.speichern(&aktuell, None).expect("speichern");
        save_sum += t0.elapsed();
        black_box(erg);
    }
    let save_avg = save_sum / wiederholungen_save as u32;
    println!(
        "  Projektspeicher::speichern() [{wiederholungen_save}x]:       {:>9.2} ms/Lauf",
        ms(save_avg)
    );
}

fn main() {
    fall_messen("Case 1 (Realistic)", 30, 200, 10_000, 2_000, 50, 3, 5);
    fall_messen("Case 2 (Bad Condition — Large Scale)", 30, 200, 50_000, 10_000, 100, 1, 3);
}
