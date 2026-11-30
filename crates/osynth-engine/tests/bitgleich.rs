//! Null-Test für den Rechenplan (OSY-1): Ein Projekt ohne Sidechain klingt nach dem Umbau
//! bitgleich wie vorher. Die Prüfsumme unten stammt aus einem Lauf desselben Tests auf dem Stand
//! vor der Sidechain (Commit 7577f2f, Branch-Anfang von `feat/osy-1-sidechain`).
//!
//! Das Projekt deckt die Wege ab, deren Reihenfolge sich hätte ändern können: mehrere Spuren,
//! Busse in zwei Ebenen (Bus → Bus), Sends vor und nach dem Fader, Pan, Stumm, Latenzausgleich
//! über Spuren, Sends und Busse (vorgegebene Latenz an nicht geladenen Geräten).
mod hilfe;
use hilfe::*;
use osynth_engine::Befehl;
use osynth_modell::*;

/// Prüfsumme (FNV-1a über die Bits) des Ausgangs.
fn pruefsumme(l: &[f32], r: &[f32]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for x in l.iter().chain(r.iter()) {
        for b in x.to_bits().to_le_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    h
}

fn rauschen(n: usize, saat: u32, pegel: f32) -> Vec<f32> {
    let mut z = saat;
    (0..n)
        .map(|_| {
            z = z.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((z >> 9) as f32 / (1u32 << 23) as f32 - 1.0) * pegel
        })
        .collect()
}

fn verzoegerer(k: &mut Kanal, name: &str) -> String {
    let p = k.plugin_hinzufuegen(PluginFormat::Clap, "/gibt/es/nicht.clap", "", name);
    p.instrument = false;
    p.id.clone()
}

fn send(ziel: &str, db: f64, vor: bool) -> osynth_modell::Send {
    osynth_modell::Send { id: neue_id("send"), ziel: ziel.into(), pegel_db: db, vor_fader: vor, aus: false }
}

#[test]
fn ohne_sidechain_bitgleich() {
    let d = ordner("bitgleich");
    let n = SR as usize;
    let a = wav(&d, "a.wav", &[rauschen(n, 1, 0.3), rauschen(n, 2, 0.3)], SR);
    let b = wav(&d, "b.wav", &[rauschen(n, 3, 0.2)], SR);
    let c = wav(&d, "c.wav", &[rauschen(n, 4, 0.25), rauschen(n, 5, 0.1)], SR);
    let mut p = Projekt::neu("Bitgleich", 120.0);
    let hall = p.bus_hinzufuegen("Hall").id.clone();
    let drums = p.bus_hinzufuegen("Drums").id.clone();
    let summe = p.bus_hinzufuegen("Summe").id.clone();
    p.busse[0].ist_return = true;
    // Drums → Summe (zweite Bus-Ebene), Hall auf den Master
    p.busse[1].kanal.ausgang = Ausgang::Bus(summe.clone());
    p.busse[1].kanal.lautstaerke_db = -2.5;
    p.busse[1].kanal.sends.push(send(&hall, -9.0, false));
    p.busse[2].kanal.pan = 0.3;
    let lat_hall = verzoegerer(&mut p.busse[0].kanal, "Hall-Verzögerer");
    let lat_summe = verzoegerer(&mut p.busse[2].kanal, "Summe-Verzögerer");
    let t1 = p.spur_hinzufuegen("Kick", SpurArt::Audio);
    audio_clip(t1, a.clone(), 0.0, 2.0);
    t1.kanal.ausgang = Ausgang::Bus(drums.clone());
    t1.kanal.lautstaerke_db = -3.0;
    t1.kanal.sends.push(send(&hall, -12.0, true));
    let lat_kick = verzoegerer(&mut t1.kanal, "Kick-Verzögerer");
    let t2 = p.spur_hinzufuegen("Bass", SpurArt::Audio);
    audio_clip(t2, b.clone(), 0.5, 1.5);
    t2.kanal.pan = -0.6;
    t2.kanal.sends.push(send(&hall, -6.0, false));
    let t3 = p.spur_hinzufuegen("Snare", SpurArt::Audio);
    audio_clip(t3, c.clone(), 0.25, 1.0);
    t3.kanal.ausgang = Ausgang::Bus(drums.clone());
    t3.kanal.lautstaerke_db = 1.5;
    let t4 = p.spur_hinzufuegen("Stumm", SpurArt::Audio);
    audio_clip(t4, a, 0.0, 2.0);
    t4.kanal.stumm = true;
    t4.kanal.sends.push(send(&hall, 0.0, true));
    let t5 = p.spur_hinzufuegen("Pad", SpurArt::Audio);
    audio_clip(t5, c, 1.0, 1.0);
    t5.kanal.ausgang = Ausgang::Bus(summe);
    p.master.lautstaerke_db = -1.0;

    let mut ps = pruefstand(&d);
    ps.projekt(&p);
    ps.warten(std::time::Duration::from_secs(20)).unwrap();
    ps.latenz_vorgeben(&lat_kick, Some(37));
    ps.latenz_vorgeben(&lat_hall, Some(250));
    ps.latenz_vorgeben(&lat_summe, Some(91));
    ps.befehl(Befehl::Abspielen);
    ps.pflegen();
    let [l, r] = ps.rendern(3 * SR as usize, 256);
    assert!(l.iter().any(|x| x.abs() > 0.01), "Projekt ist still");
    let h = pruefsumme(&l, &r);
    eprintln!("Prüfsumme {h:#018x}");
    assert_eq!(h, REFERENZ, "Ohne Sidechain klingt das Projekt anders als vor dem Umbau");
}

/// Prüfsumme des Stands vor der Sidechain (7577f2f)
const REFERENZ: u64 = 0x612910fd4baf9957;
