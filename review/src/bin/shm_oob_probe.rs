//! Nachweis für den behobenen Befund K2 (`osynth-ipc` `Shm::neben_kanal`):
//! Ein manipulierter Plugin-Prozess überschreibt `header.neben_vorrat` im gemeinsamen Speicher
//! auf 4096. Der Host prüft aber gegen seinen unveränderlichen lokalen Mapping-Vorrat
//! (`self.vorrat`) statt gegen den Header und lehnt `neben_kanal(2048)` sauber mit `None` ab.

fn main() {
    let shm = osynth_ipc::Shm::create_mit_vorrat("review-probe", 48_000, 1)
        .expect("Shm::create_mit_vorrat");
    // Simuliert einen fehlerhaften/bösartigen Worker, der den SHM-Header manipuliert:
    unsafe {
        let hdr = shm.header() as *const osynth_ipc::Header as *mut osynth_ipc::Header;
        (*hdr).neben_vorrat = 4096;
    }
    // Host vertraut nicht mehr `header.neben_vorrat`, sondern seinem lokalen `self.vorrat`:
    assert!(
        shm.neben_kanal(2048).is_none(),
        "neben_kanal darf bei manipuliertem neben_vorrat niemals über das Mapping hinausgreifen"
    );
    assert!(
        shm.neben_kanal(0).is_some(),
        "gültiger Kanal 0 im lokalen Vorrat bleibt nutzbar"
    );
}
