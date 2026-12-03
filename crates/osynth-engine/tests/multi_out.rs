//! OSY-34 Instrumente mit mehreren Ausgängen (Multi-Out, gemeinsame Neben-Busse mit Sidechain):
//!
//! * Multi-Out-Instrument (`osynth.test.multiout`, 1 Hauptausgang + 2 Stereo-Neben-Ausgänge):
//!   Note 36 → Main (Out 1–2), Note 38 → Aux 0 (Out 3–4), Note 42 → Aux 1 (Out 5–6).
//! * `Status::neben_ausgaenge` meldet `[2, 2]`.
//! * Eigene Inserts, Fader, Sends, Ausgänge und Solo je Neben-Ausgang.
//! * Solo auf Out 3–4 spielt nur Out 3–4, während das Eltern-Instrument weiter MIDI rechnet.
//! * Sidechain-Abgriff direkt von Out 3–4 (z. B. Ducker auf anderer Spur).
//! * Keine Speicherreservierung im Audio-Thread (`assert_no_alloc`).
mod hilfe;
use assert_no_alloc::{assert_no_alloc, violation_count};
use hilfe::*;
use osynth_engine::{Engine, Export};
use osynth_modell::*;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

fn testplugin() -> String {
    static PFAD: OnceLock<String> = OnceLock::new();
    PFAD.get_or_init(|| {
        let status = std::process::Command::new(env!("CARGO"))
            .args(["build", "-p", "osynth-testplugin", "-p", "osynth-plugin-worker"])
            .status()
            .expect("cargo build osynth-testplugin");
        assert!(status.success(), "osynth-testplugin bauen fehlgeschlagen");
        assert!(worker_bereit(), "osynth-plugin-worker fehlt");
        let so = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/libosynth_testplugin.so");
        so.canonicalize().expect("libosynth_testplugin.so").to_string_lossy().to_string()
    })
    .clone()
}

fn wav_lesen(pfad: &Path) -> (Vec<f32>, Vec<f32>) {
    let mut r = hound::WavReader::open(pfad).unwrap();
    let s: Vec<f32> = r.samples::<f32>().map(|x| x.unwrap()).collect();
    let mut l = Vec::with_capacity(s.len() / 2);
    let mut rr = Vec::with_capacity(s.len() / 2);
    for c in s.chunks_exact(2) {
        l.push(c[0]);
        rr.push(c[1]);
    }
    (l, rr)
}

fn export_wav(p: &Projekt, dir: &Path, name: &str, ende: f64) -> (Vec<f32>, Vec<f32>) {
    let ziel = dir.join(name);
    Engine::exportieren(
        p,
        &Quelle(dir.to_path_buf()),
        &Export { ziel: ziel.clone(), bereich: Some((0.0, ende)), abtastrate: SR, bits: 32, ausklang_s: 0.0 },
        &mut |_| {},
    )
    .expect("Export");
    wav_lesen(&ziel)
}

fn spitze_im_fenster(s: &[f32], von: usize, bis: usize) -> f32 {
    s[von.min(s.len())..bis.min(s.len())].iter().map(|x| x.abs()).fold(0f32, f32::max)
}

#[test]
fn multi_out_getrennte_kanaele_solo_inserts_sidechain_und_zero_alloc() {
    let dir = ordner("osy34-multiout");
    let mut p = Projekt::neu("MultiOut", 120.0);
    let spb = (SR as f64 * 0.5).round() as usize; // 120 BPM → 24000 Samples / Schlag

    let (spur_id, inst_id) = {
        let s = p.spur_hinzufuegen("Kontakt Drums", SpurArt::Midi);
        let g = s.kanal.plugin_hinzufuegen(PluginFormat::Clap, &testplugin(), "osynth.test.multiout", "Multi-Out");
        g.instrument = true;
        let inst_id = g.id.clone();
        // Schlag 0,0: Note 36 (Main), Schlag 0,5: Note 38 (Out 3–4), Schlag 1,0: Note 42 (Out 5–6)
        s.clip_hinzufuegen(
            "Pattern",
            0.0,
            1.5,
            ClipInhalt::Midi(MidiClip {
                noten: vec![
                    Note { tonhoehe: 36, start: 0.0, laenge: 0.25, anschlag: 127, kanal: 0, stumm: false },
                    Note { tonhoehe: 38, start: 0.5, laenge: 0.25, anschlag: 127, kanal: 0, stumm: false },
                    Note { tonhoehe: 42, start: 1.0, laenge: 0.25, anschlag: 127, kanal: 0, stumm: false },
                ],
                skala: None,
                regler: Vec::new(),
            }),
        );
        (s.id.clone(), inst_id)
    };

    // 1. Ohne angelegte Neben-Ausgänge: nur Main (Note 36) klingt; Note 38 & 42 sind still
    let (l0, _) = export_wav(&p, &dir, "nur_main.wav", 1.5);
    assert!(spitze_im_fenster(&l0, 0, spb / 4) > 0.1, "Note 36 (Main) muss klingen");
    assert!(spitze_im_fenster(&l0, spb / 2, spb * 3 / 4) < 1e-6, "Note 38 (Out 3–4) ohne Kanal still");
    assert!(spitze_im_fenster(&l0, spb, spb * 5 / 4) < 1e-6, "Note 42 (Out 5–6) ohne Kanal still");

    // 2. Zwei Neben-Ausgänge anlegen: Out 3–4 (bus 0) und Out 5–6 (bus 1)
    let (out34_id, out56_id) = {
        let s = p.spur_mut(&spur_id).unwrap();
        let a = s.neben_ausgang_hinzufuegen(0).id.clone();
        let b = s.neben_ausgang_hinzufuegen(1).id.clone();
        (a, b)
    };

    // Status::neben_ausgaenge im Prüfstand prüfen + Zero-Alloc-Playback
    let mut pr = pruefstand(&dir);
    starten(&mut pr, &p);
    let st = pr.status();
    let gemeldet = st.neben_ausgaenge.iter().find(|(id, _)| id == &inst_id).map(|(_, v)| v.as_slice());
    assert_eq!(gemeldet, Some(&[2u32, 2u32][..]), "Status::neben_ausgaenge muss [2, 2] melden: {:?}", st.neben_ausgaenge);

    let mut lb = vec![0f32; 256];
    let mut rb = vec![0f32; 256];
    let vorher = violation_count();
    assert_no_alloc(|| {
        for _ in 0..16 {
            pr.block(&mut lb, &mut rb);
        }
    });
    assert_eq!(violation_count(), vorher, "Keine Heap-Allokation bei Multi-Out-Wiedergabe");

    // 3. Alle drei Ausgänge klingen jetzt getrennt in ihren Zeitfenstern
    let (l1, _) = export_wav(&p, &dir, "alle_drei.wav", 1.5);
    let p_kick = spitze_im_fenster(&l1, 0, spb / 4);
    let p_snare = spitze_im_fenster(&l1, spb / 2, spb * 3 / 4);
    let p_hat = spitze_im_fenster(&l1, spb, spb * 5 / 4);
    assert!(p_kick > 0.1, "Main Kick: {p_kick}");
    assert!(p_snare > 0.1, "Out 3–4 Snare: {p_snare}");
    assert!(p_hat > 0.1, "Out 5–6 Hi-Hat: {p_hat}");

    // 4. Eigener Insert (−6 dB Gain via Kanal-Werkzeug) + Solo nur auf Out 3–4:
    //    Main (Kick) und Out 5–6 (Hi-Hat) sind stumm, Out 3–4 (Snare) klingt halb so laut!
    {
        let na = p.neben_ausgang_mut(&spur_id, &out34_id).unwrap();
        let g = na.kanal.eigenes_geraet_hinzufuegen(EigenArt::Werkzeug);
        if let Some(EigenGeraet::Werkzeug(w)) = &mut g.eigen {
            w.gain_db = -6.0;
        }
        na.kanal.solo = true;
    }
    let (l_solo, _) = export_wav(&p, &dir, "solo_out34.wav", 1.5);
    assert!(spitze_im_fenster(&l_solo, 0, spb / 4) < 1e-6, "Main Kick bei Solo auf Out 3–4 muss stumm sein");
    let p_snare_solo = spitze_im_fenster(&l_solo, spb / 2, spb * 3 / 4);
    assert!(
        ((p_snare_solo / p_snare) - 0.5).abs() < 0.02,
        "Out 3–4 mit −6 dB Werkzeug bei Solo: {p_snare_solo} vs {p_snare}"
    );
    assert!(spitze_im_fenster(&l_solo, spb, spb * 5 / 4) < 1e-6, "Out 5–6 bei Solo auf Out 3–4 muss stumm sein");

    // 5. Sidechain direkt von Out 3–4 auf eine zweite Audio-Spur („Pad“ mit Ducker):
    //    Während Note 38 (Out 3–4) bei Schlag 0,5 klingt, duckt das Pad; bei Schlag 0,0 (Main Kick) NICHT!
    p.neben_ausgang_mut(&spur_id, &out34_id).unwrap().kanal.solo = false;
    p.neben_ausgang_mut(&spur_id, &out34_id).unwrap().kanal.geraete.clear();
    p.spur_mut(&spur_id).unwrap().kanal.stumm = true;
    p.neben_ausgang_mut(&spur_id, &out34_id).unwrap().kanal.stumm = true;
    p.neben_ausgang_mut(&spur_id, &out56_id).unwrap().kanal.stumm = true;

    let pad_sample = wav(&dir, "pad.wav", &gleich(0.5, 0.5, 1.0), SR);
    let pad_id = {
        let s = p.spur_hinzufuegen("Pad", SpurArt::Audio);
        audio_clip(s, pad_sample, 0.0, 1.5);
        let d = s.kanal.plugin_hinzufuegen(PluginFormat::Clap, &testplugin(), "osynth.test.ducker", "Ducker");
        d.sidechain.push(SidechainQuelle { kanal: out34_id.clone(), abgriff: Abgriff::VorFader });
        s.id.clone()
    };
    let sc_liste = osynth_engine::sidechain_quellen(&p, &p.spur(&pad_id).unwrap().kanal.geraete[0].id);
    assert!(
        sc_liste.iter().any(|w| w.kanal == out34_id && w.gesperrt.is_none()),
        "Out 3–4 muss als wählbare Sidechain-Quelle erscheinen: {sc_liste:?}"
    );

    let (l_sc, _) = export_wav(&p, &dir, "sidechain_von_out34.wav", 1.5);
    // Bei Schlag 0,1 (Sample 2400..4800): nur Kick (Main), Out 3–4 still → Pad bleibt bei 0,5
    let pad_bei_kick = l_sc[spb / 8];
    // Bei Schlag 0,55..0,70 (Out 3–4 Snare aktiv): Pad wird geduckt (Minimum deutlich < 0,45)
    let pad_min_bei_snare = l_sc[spb / 2 + 512..spb * 3 / 4 - 512].iter().copied().fold(1.0f32, f32::min);
    assert!((pad_bei_kick - 0.5).abs() < 1e-2, "Pad bei Kick ungeduckt erwartet (~0,5), erhalten {pad_bei_kick}");
    assert!(pad_min_bei_snare < 0.42, "Pad muss durch Out 3–4 Sidechain geduckt werden (<0,42), erhalten {pad_min_bei_snare}");
}
