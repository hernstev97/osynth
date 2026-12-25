//! Suche: ein Bundle laden und die enthaltenen Plugins auslesen, ohne sie zu aktivieren.
//! Läuft in einem eigenen Prozess (`osynth-plugin-worker scan <format> <pfad>`).
//! Ausgabe: eine Zeile `OSYNTH-SCAN {"plugins":[…]}` auf stdout (Plugins schreiben beim Laden
//! gern selbst etwas auf stdout, daher die Kennung).
use clack_host::prelude::*;
use std::ffi::{CStr, c_char, c_void};
use std::io::Write;
use vst3::ComPtr;
use vst3::Steinberg::*;

fn cstr_arr(s: &[c_char]) -> String {
    let b: Vec<u8> = s.iter().take_while(|c| **c != 0).map(|c| *c as u8).collect();
    String::from_utf8_lossy(&b).into_owned()
}

pub fn main(format: &str, path: &str) -> ! {
    let r = match format {
        "vst3" => scan_vst3(path),
        "clap" => scan_clap(path),
        _ => Err(format!("unbekanntes Format {format}")),
    };
    let out = match r {
        Ok(p) => serde_json::json!({ "plugins": p }),
        Err(e) => serde_json::json!({ "fehler": e }),
    };
    let mut so = std::io::stdout().lock();
    let _ = writeln!(so, "OSYNTH-SCAN {}", out);
    let _ = so.flush();
    // Nicht aufräumen: manche Plugins stürzen in ihren Destruktoren ab. Das Ergebnis ist raus.
    unsafe { libc::_exit(0) }
}

fn scan_vst3(bundle: &str) -> Result<Vec<serde_json::Value>, String> {
    let so = crate::vst3_host::so_path(bundle)?;
    let cso = std::ffi::CString::new(so.clone()).map_err(|e| format!("Ungültiger Bibliothekspfad: {e}"))?;
    let handle = unsafe { libc::dlopen(cso.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
    if handle.is_null() {
        return Err(format!("dlopen {so}: {}", unsafe { CStr::from_ptr(libc::dlerror()) }.to_string_lossy()));
    }
    let mut out = Vec::new();
    unsafe {
        let entry = libc::dlsym(handle, c"ModuleEntry".as_ptr());
        if !entry.is_null() {
            let f: extern "C" fn(*mut c_void) -> bool = std::mem::transmute(entry);
            if !f(handle) {
                return Err("ModuleEntry fehlgeschlagen".into());
            }
        }
        let gpf = libc::dlsym(handle, c"GetPluginFactory".as_ptr());
        if gpf.is_null() {
            return Err("GetPluginFactory fehlt".into());
        }
        let gpf: extern "C" fn() -> *mut IPluginFactory = std::mem::transmute(gpf);
        let factory = ComPtr::from_raw(gpf()).ok_or("keine Factory")?;
        let mut fi: PFactoryInfo = std::mem::zeroed();
        factory.getFactoryInfo(&mut fi);
        let fvendor = cstr_arr(&fi.vendor);
        let f2 = factory.cast::<IPluginFactory2>();
        for i in 0..factory.countClasses() {
            let mut info: PClassInfo = std::mem::zeroed();
            factory.getClassInfo(i, &mut info);
            if cstr_arr(&info.category) != "Audio Module Class" {
                continue;
            }
            let cid: String = info.cid.iter().map(|b| format!("{:02X}", *b as u8)).collect();
            let mut vendor = fvendor.clone();
            let mut sub = String::new();
            if let Some(f2) = &f2 {
                let mut i2: PClassInfo2 = std::mem::zeroed();
                if f2.getClassInfo2(i, &mut i2) == kResultOk {
                    sub = cstr_arr(&i2.subCategories);
                    let v = cstr_arr(&i2.vendor);
                    if !v.is_empty() {
                        vendor = v;
                    }
                }
            }
            out.push(serde_json::json!({
                "name": cstr_arr(&info.name), "hersteller": vendor, "plugin_id": cid,
                "kategorien": sub, "instrument": sub.split('|').any(|s| s == "Instrument"),
            }));
        }
        let exit = libc::dlsym(handle, c"ModuleExit".as_ptr());
        if !exit.is_null() {
            let f: extern "C" fn() -> bool = std::mem::transmute(exit);
            f();
        }
    }
    Ok(out)
}

fn scan_clap(path: &str) -> Result<Vec<serde_json::Value>, String> {
    let entry = unsafe { PluginEntry::load(path) }.map_err(|e| format!("Laden: {e:?}"))?;
    let factory = entry.get_plugin_factory().ok_or("keine Plugin-Factory")?;
    let mut out = Vec::new();
    for d in factory.plugin_descriptors() {
        let s = |c: Option<&CStr>| c.map(|c| c.to_string_lossy().to_string()).unwrap_or_default();
        let features: Vec<String> = d.features().map(|f| f.to_string_lossy().to_string()).collect();
        out.push(serde_json::json!({
            "name": s(d.name()), "hersteller": s(d.vendor()), "plugin_id": s(d.id()),
            "kategorien": features.join("|"), "instrument": features.iter().any(|f| f == "instrument"),
        }));
    }
    Ok(out)
}
