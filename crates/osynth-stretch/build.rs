//! Baut die C-Schicht für Signalsmith Stretch (header-only, MIT) und bindet Rubber Band
//! (System, GPL, ≥ 4.0 mit R3-Engine) über pkg-config an.
//!
//! Fremdquellen: `OSYNTH_THIRD_PARTY` (Ordner mit `signalsmith-stretch/` und
//! `signalsmith-linear/`), sonst `<workspace>/third_party` (holt `tools/fetch-third-party.sh`).
use std::env;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-env-changed=OSYNTH_THIRD_PARTY");
    println!("cargo:rerun-if-changed=cpp/signalsmith.cpp");
    println!("cargo:rerun-if-changed=build.rs");

    let tp = match env::var_os("OSYNTH_THIRD_PARTY") {
        Some(p) => PathBuf::from(p),
        None => PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../third_party"),
    };
    for noetig in ["signalsmith-stretch/signalsmith-stretch.h", "signalsmith-linear/stft.h"] {
        let p = tp.join(noetig);
        if !p.exists() {
            panic!(
                "\n\nosynth-stretch: {} fehlt.\n\
                 Bitte `tools/fetch-third-party.sh` ausführen oder OSYNTH_THIRD_PARTY auf den Ordner \
                 mit signalsmith-stretch/ und signalsmith-linear/ setzen.\n\n",
                p.display()
            );
        }
    }

    match pkg_config::Config::new().atleast_version("4.0").probe("rubberband") {
        Ok(rb) => println!("cargo:rustc-env=OSYNTH_RUBBERBAND_VERSION={}", rb.version),
        Err(e) => panic!(
            "\n\nosynth-stretch: Rubber Band ≥ 4.0 (R3-Engine) nicht gefunden.\n\
             Der Modus „Tonal“ braucht die Systembibliothek librubberband mit pkg-config-Datei \
             (Arch/CachyOS: Paket `rubberband`, Debian/Ubuntu: `librubberband-dev`).\n\
             pkg-config meldet: {e}\n\n"
        ),
    }

    // Auch im Debug-Build optimiert: ungebremstes C++ wäre für Tests zehnmal langsamer.
    cc::Build::new()
        .cpp(true)
        .std("c++17")
        .opt_level(3)
        .file("cpp/signalsmith.cpp")
        .include(&tp)
        .include(tp.join("signalsmith-stretch"))
        .warnings(false)
        .compile("osynth_signalsmith");
}
