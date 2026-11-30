//! Automation eines Plugin-Parameters über den VST3-Weg (OSY-21), mit Dragonfly Hall Reverb als
//! VST3 in einem echten Plugin-Prozess: Die Kurve stellt „Dry Level“ bei Schlag 2 von voll auf 0.
//! Davor klingt es wie mit vollem Dry, danach wie mit Dry 0 (Vergleich mit zwei Läufen, in denen
//! die Kurve fest auf dem einen bzw. anderen Wert steht). Offline, nicht hörbar; ohne das Plugin
//! wird der Test übersprungen.
mod hilfe;
use hilfe::*;
use osynth_engine::Befehl;
use osynth_modell::*;
use std::time::Duration;

fn rms(v: &[f32]) -> f32 {
    (v.iter().map(|x| x * x).sum::<f32>() / v.len().max(1) as f32).sqrt()
}

#[test]
fn dry_level_per_kurve() {
    let Some(pfad) = plugin("~/.vst3/DragonflyHallReverb.vst3") else {
        eprintln!("Dragonfly Hall (VST3) fehlt, Test übersprungen");
        return;
    };
    if !worker_bereit() {
        eprintln!("osynth-plugin-worker nicht gebaut, Test übersprungen");
        return;
    }
    let d = ordner("auto-vst3");
    let n = 4 * 24000;
    let v: Vec<f32> = (0..n).map(|i| (std::f64::consts::TAU * 440.0 * i as f64 / SR as f64).sin() as f32 * 0.25).collect();
    let s = wav(&d, "sinus.wav", &[v.clone(), v], SR);
    let mut p = Projekt::neu("VST3", 120.0);
    let t = p.spur_hinzufuegen("Ton", SpurArt::Audio);
    audio_clip(t, s, 0.0, 4.0);
    let pl = t.kanal.plugin_hinzufuegen(PluginFormat::Vst3, &pfad, "", "Dragonfly Hall Reverb");
    pl.instrument = false;
    let pid = pl.id.clone();
    let lauf = |p: &Projekt| {
        let mut ps = pruefstand(&d);
        ps.projekt(p);
        ps.warten(Duration::from_secs(30)).unwrap();
        ps.pflegen();
        let params = ps.plugin_parameter(&pid);
        ps.befehl(Befehl::Abspielen);
        ps.pflegen();
        let [l, _] = ps.rendern(n, 256);
        (l, params)
    };
    let (_, params) = lauf(&p);
    let dry = params.iter().find(|q| q.name.to_lowercase().contains("dry")).unwrap_or_else(|| panic!("kein Parameter „Dry“: {:?}", params.iter().map(|q| &q.name).collect::<Vec<_>>()));
    eprintln!("Parameter „{}“ (ID {}), Wert {} ({})", dry.name, dry.id, dry.wert, dry.text);
    let ziel = AutomationsZiel::Parameter { plugin: pid.clone(), param: dry.id };
    let mut mit = |punkte: &[(f64, f64)]| {
        p.spuren[0].kanal.automation.kurve_oder_neu(&ziel).punkte = punkte.iter().map(|&(s, w)| Punkt::neu(s, w)).collect();
        lauf(&p).0
    };
    // Dry voll, Dry 0, und der Sprung von voll auf 0 bei Schlag 2
    let voll = mit(&[(0.0, 1.0)]);
    let null = mit(&[(0.0, 0.0)]);
    let sprung = mit(&[(0.0, 1.0), (2.0, 1.0), (2.0, 0.0)]);
    let diff = |x: &[f32], y: &[f32]| rms(&x.iter().zip(y).map(|(a, b)| a - b).collect::<Vec<_>>());
    // Fenster: Schlag 1…2 (vor dem Sprung) und Schlag 3…4 (danach, der Hall hat sich eingeschwungen)
    let (a, b) = (24000..47000, 72000..96000);
    let unterschied = diff(&voll[b.clone()], &null[b.clone()]);
    let vor = diff(&sprung[a.clone()], &voll[a.clone()]);
    let nach = diff(&sprung[b.clone()], &null[b.clone()]);
    let nach_falsch = diff(&sprung[b.clone()], &voll[b.clone()]);
    eprintln!("Dry voll gegen Dry 0: {unterschied:.4}; Sprung gegen voll vor Schlag 2: {vor:.5}; Sprung gegen 0 nach Schlag 3: {nach:.5} (gegen voll: {nach_falsch:.4})");
    assert!(unterschied > 0.05, "Dry Level wirkt hörbar: {unterschied}");
    assert!(vor < unterschied * 0.05, "bis Schlag 2 klingt es wie mit vollem Dry: {vor}");
    assert!(nach < unterschied * 0.2 && nach < nach_falsch * 0.3, "nach dem Sprung klingt es wie mit Dry 0: {nach} (gegen voll {nach_falsch})");
}
