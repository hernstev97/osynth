//! Baut die C++-Teile für stretch-lab:
//! - Signalsmith Stretch (header-only, MIT) und SoundTouch (System, LGPL) über eine kleine C-Schicht
//! - Bungee (MPL-2.0) aus den Quellen in third_party/bungee
//! - Rubber Band (System, GPL) wird nur über pkg-config gelinkt, die C-API wird direkt aus Rust benutzt.
use std::path::PathBuf;

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let tp = root.join("third_party");
    let need = [
        tp.join("signalsmith-stretch/signalsmith-stretch.h"),
        tp.join("signalsmith-linear/stft.h"),
        tp.join("bungee/bungee/Bungee.h"),
        tp.join("bungee/submodules/eigen/Eigen/Core"),
        tp.join("bungee/submodules/pffft/pffft.c"),
    ];
    for p in &need {
        if !p.exists() {
            panic!(
                "{} fehlt. Bitte zuerst tools/fetch-third-party.sh ausführen.",
                p.display()
            );
        }
    }

    let rb = pkg_config::Config::new()
        .atleast_version("4.0")
        .probe("rubberband")
        .expect("Rubber Band >= 4 per pkg-config nicht gefunden");
    let st = pkg_config::Config::new()
        .probe("soundtouch")
        .expect("SoundTouch per pkg-config nicht gefunden");
    println!("cargo:rustc-env=RUBBERBAND_VERSION={}", rb.version);
    println!("cargo:rustc-env=SOUNDTOUCH_PKG_VERSION={}", st.version);

    // C-Schicht für Signalsmith + SoundTouch
    let mut shim = cc::Build::new();
    shim.cpp(true)
        .std("c++17")
        .file("cpp/shims.cpp")
        .include(&tp)
        .include(tp.join("signalsmith-stretch"))
        .warnings(false);
    for inc in &st.include_paths {
        shim.include(inc);
    }
    shim.compile("stretchlab_shims");

    // Bungee
    let bungee = tp.join("bungee");
    let mut pffft = cc::Build::new();
    pffft
        .file(bungee.join("submodules/pffft/pffft.c"))
        .file(bungee.join("submodules/pffft/fftpack.c"))
        .flag("-ffast-math")
        .flag("-fno-finite-math-only")
        .warnings(false);
    pffft.compile("bungee_pffft");

    let mut b = cc::Build::new();
    b.cpp(true)
        .std("c++20")
        .include(bungee.join("submodules/eigen"))
        .include(bungee.join("submodules/pffft"))
        .include(&bungee)
        .define("BUNGEE_VISIBILITY", Some(""))
        .define("BUNGEE_SELF_TEST", Some("0"))
        .define("eigen_assert", Some("BUNGEE_ASSERT1"))
        .define("EIGEN_DONT_PARALLELIZE", Some("1"))
        .define("BUNGEE_VERSION", Some("\"2.4.39\""))
        .flag("-fwrapv")
        .warnings(false);
    for e in std::fs::read_dir(bungee.join("src")).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "cpp") {
            b.file(p);
        }
    }
    b.compile("bungee");

    println!("cargo:rerun-if-changed=cpp/shims.cpp");
    println!("cargo:rerun-if-changed=build.rs");
}
