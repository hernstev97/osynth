//! OSY-75 (Prüfdurchgang 1.12.2026): Der Sidechain-Abgriff „nach dem Fader“ trägt lückenlos das
//! Signal hinter dem Fader, egal wie viele Sidechains das Projekt hat und ob der Quellkanal
//! Automation fährt.
//!
//! Vorher überdeckte in `kern::mischen` der Index des Abgriffs den Anfang des Stücks im Block:
//! Beim zweiten Abgriff fehlte das erste Sample jedes Blocks, beim dritten fehlten zwei. Mit
//! Automation am Quellkanal und Latenzausgleich kam das Signal verzögert an.
mod hilfe;
use hilfe::*;
use osynth_engine::{Befehl, Engine, Export, PruefOptionen, Pruefstand};
use osynth_geraete::AbgriffOrt;
use osynth_modell::*;
use std::path::Path;
use std::sync::atomic::Ordering;

fn gleich_spur(p: &mut Projekt, d: &Path, name: &str, wert: f32) -> String {
    let s = wav(d, &format!("{name}.wav"), &gleich(wert, wert, 4.0), SR);
    let t = p.spur_hinzufuegen(name, SpurArt::Audio);
    let mut a = AudioClip::neu(s);
    a.ohne_kantenblende = true;
    t.clip_hinzufuegen(name, 0.0, 16.0, ClipInhalt::Audio(a));
    t.id.clone()
}

/// Die letzten `n` Samples, die am Sidechain-Eingang des Geräts ankamen (Mono-Summe).
fn sidechain(ps: &Pruefstand, id: &str, n: usize) -> Vec<f32> {
    let g = ps.geraet(id).unwrap();
    let mut z = vec![0f32; n];
    g.anzeige.abgriff(AbgriffOrt::Sidechain).lesen(&mut z);
    z
}

/// Drei Quellen, drei Geräte, jedes hört nach dem Fader auf eine andere Quelle: An jedem Gerät
/// kommt in jedem Sample genau der Pegel seiner Quelle an.
#[test]
fn jeder_abgriff_nach_dem_fader_ist_lueckenlos() {
    let d = ordner("sc-abgriff");
    let mut p = Projekt::neu("SC", 120.0);
    let werte = [0.2f32, 0.3, 0.4];
    let quellen: Vec<String> = werte.iter().enumerate().map(|(i, w)| gleich_spur(&mut p, &d, &format!("Quelle {i}"), *w)).collect();
    gleich_spur(&mut p, &d, "Ziel", 0.5);
    let ziel = p.spuren.len() - 1;
    let mut ids = Vec::new();
    for q in &quellen {
        let g = p.spuren[ziel].kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
        g.sidechain = vec![SidechainQuelle { kanal: q.clone(), abgriff: Abgriff::NachFader }];
        ids.push(g.id.clone());
    }
    for block in [64usize, 256, 1000] {
        let mut ps = pruefstand(&d);
        starten(&mut ps, &p);
        for id in &ids {
            ps.geraet(id).unwrap().anzeige.analyzer_an.store(true, Ordering::Relaxed);
        }
        ps.rendern(9_000, block);
        for (k, id) in ids.iter().enumerate() {
            let sc = sidechain(&ps, id, 2048);
            let falsch: Vec<(usize, f32)> = sc.iter().copied().enumerate().filter(|(_, x)| (x - werte[k]).abs() > 1e-6).take(6).collect();
            assert!(falsch.is_empty(), "Block {block}, Sidechain {k}: {} statt {} an den Stellen {falsch:?}", falsch[0].1, werte[k]);
        }
    }
}

/// Die Quelle fährt Lautstärke-Automation (der Mischer rechnet dann in Stücken), und ein anderer
/// Kanal hat Latenz, die der Ausgang der Quelle ausgleicht. Der Abgriff liegt vor diesem
/// Ausgleich: Am Gerät kommt die Rampe der Quelle ohne Sprünge an.
#[test]
fn abgriff_mit_automation_und_latenzausgleich_ohne_spruenge() {
    let d = ordner("sc-abgriff-auto");
    let mut p = Projekt::neu("SC", 120.0);
    // Quelle: gleichmäßig steigende Rampe (Steigung 1e-5 je Sample)
    let n = 4 * SR as usize;
    let rampe: Vec<f32> = (0..n).map(|i| i as f32 * 1e-5).collect();
    let s = wav(&d, "rampe.wav", &[rampe.clone(), rampe], SR);
    let t = p.spur_hinzufuegen("Quelle", SpurArt::Audio);
    let mut a = AudioClip::neu(s);
    a.ohne_kantenblende = true;
    t.clip_hinzufuegen("Rampe", 0.0, 16.0, ClipInhalt::Audio(a));
    let quelle = t.id.clone();
    // Kurve bei 0 dB: ändert den Pegel nicht, lässt den Mischer aber in Stücken rechnen
    let null_db = Skala::Pegel.normiert(0.0);
    t.kanal.automation.kurve_oder_neu(&AutomationsZiel::Lautstaerke).punkte = vec![Punkt::neu(0.0, null_db), Punkt::neu(16.0, null_db)];
    // ein Kanal mit 300 Samples Latenz: der Ausgang der Quelle wird um 300 Samples verzögert
    let l = p.spur_hinzufuegen("Latenz", SpurArt::Audio);
    let traege = l.kanal.plugin_hinzufuegen(PluginFormat::Clap, "/nicht/vorhanden.clap", "x", "Träge").id.clone();
    gleich_spur(&mut p, &d, "Ziel", 0.5);
    let ziel = p.spuren.len() - 1;
    let g = p.spuren[ziel].kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
    g.sidechain = vec![SidechainQuelle { kanal: quelle, abgriff: Abgriff::NachFader }];
    let id = g.id.clone();
    let mut ps = Pruefstand::mit(SR, Box::new(Quelle(d.clone())), PruefOptionen { metronom: false, ..Default::default() });
    ps.latenz_vorgeben(&traege, Some(300));
    ps.projekt(&p);
    let _ = ps.warten(std::time::Duration::from_secs(5));
    ps.befehl(Befehl::Abspielen);
    ps.pflegen();
    ps.geraet(&id).unwrap().anzeige.analyzer_an.store(true, Ordering::Relaxed);
    ps.rendern(9_000, 256);
    let sc = sidechain(&ps, &id, 2048);
    let schritte: Vec<(usize, f32)> = sc.windows(2).map(|w| w[1] - w[0]).enumerate().filter(|(_, s)| (s - 1e-5).abs() > 2e-6).take(6).collect();
    assert!(schritte.is_empty(), "die Rampe kommt mit Sprüngen an (Stelle, Schritt): {schritte:?}");
}

/// Was der Fehler anrichtet: Zwei Geräte mit Sidechain auf einem Kanal, eines davon nach dem
/// Fader. Die Wiedergabe darf nicht an der Blockgröße hängen und gleicht dem Export.
#[test]
fn zwei_sidechains_wiedergabe_gleich_export() {
    let d = ordner("sc-abgriff-export");
    let mut p = Projekt::neu("SC", 120.0);
    let sinus = |hz: f64, amp: f64| -> Vec<f32> { (0..4 * SR as usize).map(|i| ((std::f64::consts::TAU * hz * i as f64 / SR as f64).sin() * amp) as f32).collect() };
    let kick = sinus(60.0, 0.8);
    let bass = sinus(110.0, 0.4);
    let bus = p.bus_hinzufuegen("Drums").id.clone();
    let k = p.spur_hinzufuegen("Kick", SpurArt::Audio);
    k.kanal.ausgang = Ausgang::Bus(bus.clone());
    let kick_id = k.id.clone();
    k.clip_hinzufuegen("Kick", 0.0, 8.0, ClipInhalt::Audio(AudioClip::neu(wav(&d, "kick.wav", &[kick.clone(), kick], SR))));
    let b = p.spur_hinzufuegen("Bass", SpurArt::Audio);
    b.clip_hinzufuegen("Bass", 0.0, 8.0, ClipInhalt::Audio(AudioClip::neu(wav(&d, "bass.wav", &[bass.clone(), bass], SR))));
    let g = b.kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor);
    g.sidechain = vec![SidechainQuelle { kanal: kick_id, abgriff: Abgriff::VorFader }];
    let e = g.eigen.as_mut().unwrap();
    assert!(e.setzen(komp_param::SCHWELLE, -30.0) && e.setzen(komp_param::RATIO, 6.0));
    let g = b.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
    g.sidechain = vec![SidechainQuelle { kanal: bus, abgriff: Abgriff::NachFader }];
    let e = g.eigen.as_mut().unwrap();
    assert!(e.setzen(eq_param::band(0, eq_param::BENUTZT), 1.0) && e.setzen(eq_param::band(0, eq_param::FREQUENZ), 110.0) && e.setzen(eq_param::band(0, eq_param::GAIN), -6.0));
    assert!(e.setzen(eq_param::band(0, eq_param::DYNAMIK), -9.0) && e.setzen(eq_param::band(0, eq_param::DYN_QUELLE), 1.0));

    let ziel = d.join("export.wav");
    let ex = Export { ziel: ziel.clone(), bereich: Some((0.0, 8.0)), abtastrate: SR, bits: 32, ausklang_s: 0.0 };
    Engine::exportieren(&p, &Quelle(d.clone()), &ex, &mut |_| {}).unwrap();
    let v: Vec<f32> = hound::WavReader::open(&ziel).unwrap().samples::<f32>().map(|s| s.unwrap()).collect();
    let n = v.len() / 2;
    for block in [64usize, 256, 1000] {
        let mut ps = pruefstand(&d);
        starten(&mut ps, &p);
        let [l, r] = ps.rendern(n, block);
        let abweichung = (0..n).map(|i| (v[2 * i] - l[i]).abs().max((v[2 * i + 1] - r[i]).abs())).fold(0f32, f32::max);
        assert!(abweichung < 1e-6, "Block {block}: Wiedergabe weicht um {abweichung:e} vom Export ab");
    }
}
