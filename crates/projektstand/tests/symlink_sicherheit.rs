//! Regressionstests für Symlink-Schutz in `projektstand` (SECH-3):
//! - `verlauf/sperre -> victim.txt` (existierend oder hängend) darf `victim.txt` beim
//!   Öffnen/Sperren/Prüfen weder überschreiben noch leeren.
//! - Auch wenn `verlauf/sperre` erst *nach* `Projektspeicher::oeffnen` durch einen Symlink
//!   ersetzt wird, weisen `sperren`, `gesperrt_von` und schreibende Operationen ihn per
//!   `O_NOFOLLOW` ab und lassen das Ziel unversehrt.
//! - Symlinks für `verlauf`, `verlauf/tmp`, `verlauf/objekte`, `verlauf/objekte/<ab>`,
//!   `verlauf/versionen`, `verlauf/sperre`, `verlauf/varianten.json`, `verlauf/arbeitszeit.json`
//!   und `projekt.json` werden sauber abgewiesen.
//! - Ein Projekt in einem über einen Symlink erreichten Elternordner (oder über einen Symlink auf
//!   den Projektordner selbst) lässt sich weiterhin normal öffnen, sperren und speichern.

#[cfg(unix)]
mod unix_tests {
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::path::{Path, PathBuf};

    use osynth_modell::Projekt;
    use projektstand::Projektspeicher;

    fn neues_projekt(ordner: &Path) {
        let p = Projekt::neu("SymlinkTest", 120.0);
        let sp = Projektspeicher::anlegen(ordner, &p).unwrap();
        sp.speichern(&p, Some("v1")).unwrap();
    }

    #[test]
    fn sperre_symlink_ueberschreibt_zieldatei_nicht() {
        let dir = tempfile::tempdir().unwrap();
        let proj = dir.path().join("projekt");
        neues_projekt(&proj);

        let sperre = proj.join("verlauf").join("sperre");
        if sperre.exists() {
            fs::remove_file(&sperre).unwrap();
        }

        let opfer = dir.path().join("victim.txt");
        fs::write(&opfer, "geheim-inhalt").unwrap();
        symlink(&opfer, &sperre).unwrap();

        let err = Projektspeicher::oeffnen(&proj)
            .expect_err("oeffnen muss Symlink bei verlauf/sperre abweisen");
        assert!(
            err.to_string().contains("Symlink"),
            "unerwartete Fehlermeldung: {err}"
        );
        assert_eq!(
            fs::read_to_string(&opfer).unwrap(),
            "geheim-inhalt",
            "victim.txt darf nicht verändert oder geleert werden"
        );
    }

    #[test]
    fn sperre_symlink_nach_oeffnen_wird_von_sperren_und_gesperrt_von_abgewiesen() {
        let dir = tempfile::tempdir().unwrap();
        let proj = dir.path().join("projekt");
        neues_projekt(&proj);

        let sp = Projektspeicher::oeffnen(&proj).unwrap();
        let sperre = proj.join("verlauf").join("sperre");
        if sperre.exists() {
            fs::remove_file(&sperre).unwrap();
        }

        let opfer = dir.path().join("victim.txt");
        fs::write(&opfer, "geheim-inhalt").unwrap();
        symlink(&opfer, &sperre).unwrap();

        assert!(sp.gesperrt_von().is_none());
        assert!(sp.sperren("test").is_err());
        let mut p = Projekt::neu("Geaendert", 128.0);
        assert!(sp.arbeitsstand_schreiben(&p).is_err());
        p.tempo = 130.0;
        assert!(sp.speichern(&p, Some("v2")).is_err());
        sp.freigeben();

        assert_eq!(
            fs::read_to_string(&opfer).unwrap(),
            "geheim-inhalt",
            "victim.txt muss trotz nachträglichem Symlink unversehrt bleiben"
        );
    }

    #[test]
    fn haengender_sperre_symlink_erzeugt_keine_zieldatei() {
        let dir = tempfile::tempdir().unwrap();
        let proj = dir.path().join("projekt");
        neues_projekt(&proj);

        let sperre = proj.join("verlauf").join("sperre");
        if sperre.exists() {
            fs::remove_file(&sperre).unwrap();
        }

        let opfer = dir.path().join("neu-angelegt.txt");
        symlink(&opfer, &sperre).unwrap();

        assert!(Projektspeicher::oeffnen(&proj).is_err());
        assert!(!opfer.exists(), "hängender Symlink darf keine Zieldatei erzeugen");
    }

    #[test]
    fn interne_ordner_und_datei_symlinks_werden_beim_oeffnen_abgewiesen() {
        let faelle: &[(&str, bool)] = &[
            ("verlauf", true),
            ("verlauf/versionen", true),
            ("verlauf/tmp", true),
            ("verlauf/objekte", true),
            ("projekt.json", false),
            ("verlauf/varianten.json", false),
            ("verlauf/arbeitszeit.json", false),
        ];

        for (idx, (rel, ist_ordner)) in faelle.iter().enumerate() {
            let dir = tempfile::tempdir().unwrap();
            let proj = dir.path().join(format!("proj-{idx}"));
            neues_projekt(&proj);

            let ziel: PathBuf = if *ist_ordner {
                let aussen = dir.path().join("outside");
                fs::create_dir_all(&aussen).unwrap();
                aussen
            } else {
                let opfer = dir.path().join("victim.txt");
                fs::write(&opfer, "geheim-inhalt").unwrap();
                opfer
            };

            let eintrag = proj.join(rel);
            if eintrag.is_dir() {
                fs::remove_dir_all(&eintrag).unwrap();
            } else if eintrag.exists() {
                fs::remove_file(&eintrag).unwrap();
            }
            symlink(&ziel, &eintrag).unwrap();

            assert!(
                Projektspeicher::oeffnen(&proj).is_err(),
                "Symlink bei {rel} muss beim Öffnen abgewiesen werden"
            );
            if !*ist_ordner {
                assert_eq!(
                    fs::read_to_string(&ziel).unwrap(),
                    "geheim-inhalt",
                    "Zieldatei von {rel} darf nicht verändert werden"
                );
            }
        }
    }

    #[test]
    fn symlink_unterordner_in_objekte_wird_abgewiesen() {
        let dir = tempfile::tempdir().unwrap();
        let proj = dir.path().join("proj");
        neues_projekt(&proj);

        let aussen = dir.path().join("outside");
        fs::create_dir_all(&aussen).unwrap();
        let bucket = proj.join("verlauf").join("objekte").join("ff");
        if bucket.exists() {
            fs::remove_dir_all(&bucket).unwrap();
        }
        symlink(&aussen, &bucket).unwrap();

        assert!(
            Projektspeicher::oeffnen(&proj).is_err(),
            "Symlink-Unterordner in verlauf/objekte muss abgewiesen werden"
        );
    }

    #[test]
    fn projekt_ueber_symlink_elternordner_und_projektlink_bleibt_oeffnungsfaehig() {
        let dir = tempfile::tempdir().unwrap();
        let echt_eltern = dir.path().join("echt");
        fs::create_dir_all(&echt_eltern).unwrap();
        let proj_echt = echt_eltern.join("song");
        neues_projekt(&proj_echt);

        // 1. Über einen Symlink auf den Elternordner öffnen
        let link_eltern = dir.path().join("eltern-link");
        symlink(&echt_eltern, &link_eltern).unwrap();
        let sp1 = Projektspeicher::oeffnen(&link_eltern.join("song")).unwrap();
        sp1.sperren("test").unwrap();
        let mut p = sp1.arbeitsstand().unwrap();
        p.tempo = 126.0;
        sp1.speichern(&p, Some("v2")).unwrap();
        sp1.freigeben();

        // 2. Über einen Symlink direkt auf den Projektordner öffnen
        let link_proj = dir.path().join("song-link");
        symlink(&proj_echt, &link_proj).unwrap();
        let sp2 = Projektspeicher::oeffnen(&link_proj).unwrap();
        assert_eq!(sp2.arbeitsstand().unwrap().tempo, 126.0);
        sp2.sperren("test").unwrap();
        sp2.freigeben();
    }
}
