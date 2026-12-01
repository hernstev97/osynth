//! Isolierter Teilprozess-Nachweis für Befund K2 (`osynth-ipc` `Shm::neben_kanal`):
//! Ein fehlerhafter oder kompromittierter Plugin-Prozess überschreibt `header.neben_vorrat`
//! im gemeinsamen Speicher. Der Host-Prozess vertraut diesem Feld statt seiner eigenen
//! Mapping-Größe `self.groesse` und schreibt beim Zugriff hinter das `mmap` → `SIGSEGV`.

fn main() {
    // Host legt kleinen SHM mit Vorrat für 1 Neben-Kanal an (block_groesse(1)).
    let shm = osynth_ipc::Shm::create_mit_vorrat("review-probe", 48_000, 1)
        .expect("Shm::create_mit_vorrat");
    // Simuliert den nicht vertrauenswürdigen Plugin-Prozess, der im gemeinsamen Speicher
    // `neben_vorrat` auf einen viel zu großen Wert überschreibt:
    shm.header_mut().neben_vorrat = 4096;
    // Host (wie `osynth-plugin-host/src/rt.rs`) ruft `neben_kanal` mit einem Index auf,
    // der weit hinter `shm.groesse` liegt, aber < `header.neben_vorrat` ist:
    let kanal = shm
        .neben_kanal(2048)
        .expect("neben_kanal akzeptiert manipuliertes neben_vorrat");
    // Schreibzugriff des Host-Audio-Threads hinter das mmap → SIGSEGV.
    kanal[0] = 1.0;
    std::hint::black_box(kanal[0]);
}
