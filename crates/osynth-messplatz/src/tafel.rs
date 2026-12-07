//! Tafeln der neuen Ergebnisarten: aus den Feldern eines Ergebnisses werden Kennzahlen, Sätze
//! und Bilder mit Kurven. Bericht, Bilder und Vergleich ([`crate::ausgabe`]) bauen daraus, ohne
//! die Art zu kennen. Zwei Tafeln derselben Art lassen sich Kennzahl für Kennzahl (gleicher
//! Name) und Kurve für Kurve (gleiches Bild, gleicher Name) vergleichen.
use crate::DB_BODEN;
use crate::ergebnis::{Aliasprofil, Edc, Kennzahl, Kurve, Lautheit, Spitzen, Tafel, TafelBild, Vorecho, Zweiton};

fn zahl(name: impl Into<String>, wert: f64, einheit: &str, bei: impl Into<String>) -> Kennzahl {
    Kennzahl { name: name.into(), wert, einheit: einheit.into(), bei: bei.into() }
}

fn kurve(name: impl Into<String>, x_einheit: &str, y_einheit: &str, x: Vec<f64>, y: Vec<f64>) -> Kurve {
    Kurve { name: name.into(), x_einheit: x_einheit.into(), y_einheit: y_einheit.into(), x, y }
}

fn komma(x: f64, stellen: usize) -> String {
    format!("{x:.stellen$}").replace('.', ",").replace('-', "−")
}

fn hz(f: f64) -> String {
    if f >= 1000.0 { format!("{} kHz", komma(f / 1000.0, 2)) } else { format!("{} Hz", komma(f, 1)) }
}

/// Name einer Schwelle („−60 dB“).
fn schwelle(db: f64) -> String {
    format!("{} dB", komma(db, 0))
}

pub fn vorecho(v: &Vorecho) -> Tafel {
    let mut t = Tafel::default();
    t.kennzahlen.push(zahl("Lage der Hauptspitze", v.spitze as f64, "Samples", ""));
    t.kennzahlen.push(zahl("Gemeldete Latenz", v.latenz_bezug as f64, "Samples", ""));
    t.kennzahlen.push(zahl("Energie vor der Spitze", v.breit.vor_energie_db, "dB", ""));
    t.kennzahlen.push(zahl("Energie nach der Spitze", v.breit.nach_energie_db, "dB", ""));
    t.kennzahlen.push(zahl("Energie vor der gemeldeten Latenz", v.vor_latenz_energie_db, "dB", ""));
    for (i, s) in v.schwellen_db.iter().enumerate() {
        t.kennzahlen.push(zahl(format!("Vorschwingen bis {}", schwelle(*s)), v.breit.vor_s[i] * 1000.0, "ms", ""));
    }
    for (i, s) in v.schwellen_db.iter().enumerate() {
        t.kennzahlen.push(zahl(format!("Nachschwingen bis {}", schwelle(*s)), v.breit.nach_s[i] * 1000.0, "ms", ""));
    }
    for b in &v.baender {
        let name = format!("Band {}", hz(b.mitte_hz));
        for (i, s) in v.schwellen_db.iter().enumerate() {
            t.kennzahlen.push(zahl(format!("{name}: Vorschwingen bis {}", schwelle(*s)), b.schwingen.vor_s[i] * 1000.0, "ms", format!("Bandfilter allein {} ms", komma(b.eigen_s[i] * 1000.0, 1))));
        }
        t.kennzahlen.push(zahl(format!("{name}: Nachschwingen bis {}", schwelle(v.schwellen_db[0])), b.schwingen.nach_s[0] * 1000.0, "ms", ""));
        t.kennzahlen.push(zahl(format!("{name}: Energie vor der Spitze, außerhalb des Bandfilters"), b.schwingen.vor_energie_db, "dB", ""));
        t.kennzahlen.push(zahl(format!("{name}: Lage der Spitze gegen die Hauptspitze"), b.spitze_versatz as f64, "Samples", ""));
    }
    t.saetze.push(
        "Die Zeiten sagen, wie lange vor und nach der Hauptspitze die Hüllkurve noch über der Schwelle liegt. Bei den Bändern ist die Hüllkurve die des Bandfilters; \
         was es allein für einen einzelnen Impuls zeigt, steht daneben. Ein Tiefpass ohne Vor-Echo hat seine Spitze nach dem Anstieg: Was davor liegt, zählt als „vor der Spitze“, \
         ist aber kein Vor-Echo. Dafür steht die Energie vor der gemeldeten Latenz."
            .into(),
    );
    let zeit_ms: Vec<f64> = v.huellkurve.zeit_s.iter().map(|s| s * 1000.0).collect();
    t.bilder.push(TafelBild { datei: "huellkurve".into(), titel: "Hüllkurve der Impulsantwort".into(), x_log: false, stiele: false, kurven: vec![kurve("breitbandig", "ms", "dB", zeit_ms.clone(), v.huellkurve.pegel_db.clone())] });
    if !v.baender.is_empty() {
        t.bilder.push(TafelBild {
            datei: "huellkurve_baender".into(),
            titel: "Hüllkurve je Oktavband".into(),
            x_log: false,
            stiele: false,
            kurven: v.baender.iter().map(|b| kurve(hz(b.mitte_hz), "ms", "dB", zeit_ms.clone(), b.pegel_db.clone())).collect(),
        });
    }
    t
}

pub fn spitzen(s: &Spitzen) -> Tafel {
    let mut t = Tafel::default();
    for (wer, w) in [("Eingang", &s.ein_gesamt), ("Ausgang", &s.aus_gesamt)] {
        t.kennzahlen.push(zahl(format!("{wer}: Sample-Spitze"), w.sample_dbfs, "dBFS", ""));
        t.kennzahlen.push(zahl(format!("{wer}: True Peak nach BS.1770"), w.true_peak_dbtp, "dBTP", ""));
        t.kennzahlen.push(zahl(format!("{wer}: True Peak genau"), w.genau_dbtp, "dBTP", ""));
    }
    if s.aus_gesamt.sample_dbfs > DB_BODEN {
        t.kennzahlen.push(zahl("Ausgang: genauer True Peak über der Sample-Spitze", s.aus_gesamt.genau_dbtp - s.aus_gesamt.sample_dbfs, "dB", ""));
    }
    for (wer, kanaele) in [("Eingang", &s.ein), ("Ausgang", &s.aus)] {
        for (k, name) in kanaele.iter().zip(["links", "rechts"]) {
            t.kennzahlen.push(zahl(format!("{wer} {name}: Sample-Spitze"), k.sample_dbfs, "dBFS", format!("{} s", komma(k.sample_lage_s, 4))));
            t.kennzahlen.push(zahl(format!("{wer} {name}: True Peak nach BS.1770"), k.true_peak_dbtp, "dBTP", format!("{} s", komma(k.true_peak_lage_s, 4))));
            t.kennzahlen.push(zahl(format!("{wer} {name}: True Peak genau"), k.genau_dbtp, "dBTP", format!("{} s", komma(k.genau_lage_s, 5))));
        }
    }
    if let (Some(deckel), Some(u)) = (s.deckel_dbtp, &s.ueber) {
        t.kennzahlen.push(zahl("Deckel", deckel, "dBTP", ""));
        t.kennzahlen.push(zahl("Ausgang über dem Deckel (BS.1770)", u.ueberschreitung_db, "dB", ""));
        t.kennzahlen.push(zahl("Ausgang über dem Deckel (genau)", u.ueberschreitung_genau_db, "dB", ""));
        t.kennzahlen.push(zahl("Stellen über dem Deckel", u.anzahl as f64, "Stellen", ""));
        t.kennzahlen.push(zahl("Dauer über dem Deckel", u.dauer_s * 1000.0, "ms", ""));
        if u.anzahl == 0 && u.ueberschreitung_genau_db <= 0.0 {
            t.saetze.push(format!("Der Deckel von {} dBTP ist eingehalten: Der Ausgang bleibt {} dB darunter (genauer Wert).", komma(deckel, 2), komma(-u.ueberschreitung_genau_db, 3)));
        } else if u.anzahl == 0 {
            t.saetze.push(format!(
                "Nach BS.1770 ist der Deckel von {} dBTP eingehalten, der genaue Wert liegt aber {} dB darüber: Die 4-fache Überabtastung sieht diese Spitze nicht ganz.",
                komma(deckel, 2),
                komma(u.ueberschreitung_genau_db, 3)
            ));
        } else {
            t.saetze.push(format!(
                "Der Deckel von {} dBTP ist überschritten: an {} Stellen, zusammen {} ms, höchstens um {} dB (BS.1770) bzw. {} dB (genau).",
                komma(deckel, 2),
                u.anzahl,
                komma(u.dauer_s * 1000.0, 2),
                komma(u.ueberschreitung_db, 3),
                komma(u.ueberschreitung_genau_db, 3)
            ));
            let liste: Vec<String> = u.stellen.iter().take(8).map(|st| format!("{} s ({}, {} dBTP)", komma(st.zeit_s, 4), if st.kanal == 0 { "links" } else { "rechts" }, komma(st.spitze_dbtp, 2))).collect();
            t.saetze.push(format!("Erste Stellen: {}.", liste.join("; ")));
        }
    }
    if s.ein.iter().chain(&s.aus).any(|k| k.begrenzt) {
        t.saetze.push(
            "Das Signal hat mehr hohe Spitzen, als für den genauen Wert verfeinert werden. Verfeinert sind die höchsten der groben Suche; der genaue Wert kann dann um bis zu 0,12 dB zu niedrig sein (siehe Verfahren)."
                .into(),
        );
    }
    t.bilder.push(TafelBild {
        datei: "spitzen".into(),
        titel: "True Peak nach BS.1770 je 20 ms".into(),
        x_log: false,
        stiele: false,
        kurven: vec![kurve("Eingang", "s", "dBTP", s.verlauf.zeit_s.clone(), s.verlauf.ein_dbtp.clone()), kurve("Ausgang", "s", "dBTP", s.verlauf.zeit_s.clone(), s.verlauf.aus_dbtp.clone())],
    });
    t
}

pub fn lautheit(l: &Lautheit) -> Tafel {
    let mut t = Tafel::default();
    for (wer, w) in [("Eingang", &l.ein), ("Ausgang", &l.aus)] {
        if let Some(x) = w.integriert_lufs {
            t.kennzahlen.push(zahl(format!("{wer}: integrierte Lautheit"), x, "LUFS", ""));
        }
        if let Some(x) = w.momentan_max_lufs {
            t.kennzahlen.push(zahl(format!("{wer}: Momentan-Lautheit, Höchstwert"), x, "LUFS", ""));
        }
        if let Some(x) = w.kurzzeit_max_lufs {
            t.kennzahlen.push(zahl(format!("{wer}: Kurzzeit-Lautheit, Höchstwert"), x, "LUFS", ""));
        }
        if let Some(x) = w.lra_lu {
            t.kennzahlen.push(zahl(format!("{wer}: Lautheitsbereich (LRA)"), x, "LU", ""));
        }
        t.kennzahlen.push(zahl(format!("{wer}: True Peak nach BS.1770"), w.true_peak_dbtp, "dBTP", ""));
        t.kennzahlen.push(zahl(format!("{wer}: Blöcke von 400 ms im Tor"), w.bloecke_im_tor as f64, "Blöcke", format!("von {}", w.bloecke)));
    }
    if let (Some(a), Some(b)) = (l.ein.integriert_lufs, l.aus.integriert_lufs) {
        t.kennzahlen.push(zahl("Änderung der integrierten Lautheit (Ausgang − Eingang)", b - a, "LU", ""));
    }
    if let (Some(a), Some(b)) = (l.ein.lra_lu, l.aus.lra_lu) {
        t.kennzahlen.push(zahl("Änderung des Lautheitsbereichs (Ausgang − Eingang)", b - a, "LU", ""));
    }
    if let (Some(z), Some(u)) = (&l.ziel, &l.urteil) {
        t.kennzahlen.push(zahl("Abstand zum Lautheitsziel", u.lautheit_abstand_lu, "LU", format!("Ziel {} LUFS ± {} LU", komma(z.lufs, 1), komma(z.toleranz_lu, 1))));
        t.kennzahlen.push(zahl("Abstand zum Deckel", u.true_peak_abstand_db, "dB", format!("Deckel {} dBTP", komma(z.deckel_dbtp, 1))));
        let lautheit = match l.aus.integriert_lufs {
            Some(x) => format!("Lautheit {} LUFS, {} LU {} dem Ziel ({})", komma(x, 2), komma(u.lautheit_abstand_lu.abs(), 2), if u.lautheit_abstand_lu >= 0.0 { "über" } else { "unter" }, if u.lautheit_ok { "in der Toleranz" } else { "außerhalb der Toleranz" }),
            None => "Lautheit nicht messbar (kein Block über dem Tor)".to_string(),
        };
        let spitze = format!("True Peak {} dBTP, {} dB {} dem Deckel", komma(l.aus.true_peak_dbtp, 2), komma(u.true_peak_abstand_db.abs(), 2), if u.true_peak_abstand_db > 0.0 { "über" } else { "unter" });
        t.saetze.push(format!(
            "Ziel {} LUFS ± {} LU, höchstens {} dBTP: **{}**. {lautheit}. {spitze}.",
            komma(z.lufs, 1),
            komma(z.toleranz_lu, 1),
            komma(z.deckel_dbtp, 1),
            if u.eingehalten { "eingehalten" } else { "nicht eingehalten" }
        ));
    }
    let v = &l.verlauf;
    t.bilder.push(TafelBild {
        datei: "momentan".into(),
        titel: "Momentan-Lautheit (400 ms)".into(),
        x_log: false,
        stiele: false,
        kurven: vec![kurve("Eingang", "s", "LUFS", v.momentan_zeit_s.clone(), v.ein_momentan_lufs.clone()), kurve("Ausgang", "s", "LUFS", v.momentan_zeit_s.clone(), v.aus_momentan_lufs.clone())],
    });
    if !v.kurzzeit_zeit_s.is_empty() {
        t.bilder.push(TafelBild {
            datei: "kurzzeit".into(),
            titel: "Kurzzeit-Lautheit (3 s)".into(),
            x_log: false,
            stiele: false,
            kurven: vec![kurve("Eingang", "s", "LUFS", v.kurzzeit_zeit_s.clone(), v.ein_kurzzeit_lufs.clone()), kurve("Ausgang", "s", "LUFS", v.kurzzeit_zeit_s.clone(), v.aus_kurzzeit_lufs.clone())],
        });
    }
    t
}

pub fn aliasprofil(a: &Aliasprofil) -> Tafel {
    let mut t = Tafel::default();
    let groesster = |w: &[f64]| (0..w.len()).fold(None::<usize>, |m, i| if m.is_none_or(|j| w[i] > w[j]) { Some(i) } else { m });
    let (mut summe, mut linie, mut thd) = (Vec::new(), Vec::new(), Vec::new());
    for p in &a.pegel {
        let name = format!("{} dBFS", komma(p.pegel_ein_dbfs, 1));
        if let Some(i) = groesster(&p.alias_db) {
            t.kennzahlen.push(zahl(format!("{name}: größte Alias-Summe"), p.alias_db[i], "dB", hz(p.frequenz_hz[i])));
        }
        if let Some(i) = groesster(&p.staerkste_dbc) {
            t.kennzahlen.push(zahl(format!("{name}: stärkste Alias-Linie"), p.staerkste_dbc[i], "dBc", format!("Ton {}, Linie bei {}", hz(p.frequenz_hz[i]), hz(p.staerkste_hz[i]))));
        }
        if let Some(i) = groesster(&p.thd_db) {
            t.kennzahlen.push(zahl(format!("{name}: höchster THD"), p.thd_db[i], "dB", hz(p.frequenz_hz[i])));
        }
        summe.push(kurve(name.clone(), "Hz", "dB", p.frequenz_hz.clone(), p.alias_db.clone()));
        linie.push(kurve(name.clone(), "Hz", "dBc", p.frequenz_hz.clone(), p.staerkste_dbc.clone()));
        thd.push(kurve(name, "Hz", "dB", p.frequenz_hz.clone(), p.thd_db.clone()));
    }
    t.kennzahlen.push(zahl("Unterschied links/rechts", a.rechts_abweichung_dbfs, "dBFS", ""));
    t.saetze.push("Alias-Summe: alle Obertöne über der halben Abtastrate, die zurückfalten, zusammen und bezogen auf den Grundton. THD zählt nur die Obertöne unter der halben Abtastrate.".into());
    t.bilder.push(TafelBild { datei: "alias_summe".into(), titel: "Alias-Summe relativ zum Grundton".into(), x_log: true, stiele: false, kurven: summe });
    t.bilder.push(TafelBild { datei: "alias_linie".into(), titel: "Stärkste Alias-Linie relativ zum Grundton".into(), x_log: true, stiele: false, kurven: linie });
    t.bilder.push(TafelBild { datei: "thd".into(), titel: "THD".into(), x_log: true, stiele: false, kurven: thd });
    t
}

pub fn zweiton(z: &Zweiton) -> Tafel {
    let mut t = Tafel::default();
    t.kennzahlen.push(zahl("Ton A am Ausgang", z.ton_a_dbfs, "dBFS", format!("{}, Eingang {} dBFS", hz(z.frequenz_a_hz), komma(z.ein_a_dbfs, 1))));
    t.kennzahlen.push(zahl("Ton B am Ausgang", z.ton_b_dbfs, "dBFS", format!("{}, Eingang {} dBFS", hz(z.frequenz_b_hz), komma(z.ein_b_dbfs, 1))));
    t.kennzahlen.push(zahl("Differenzton f_B − f_A", z.differenz_dbc, "dBc", hz((z.frequenz_b_hz - z.frequenz_a_hz).abs())));
    t.kennzahlen.push(zahl("Produkte 3. Ordnung neben den Tönen (2f_A − f_B, 2f_B − f_A), das stärkere", z.imd3_dbc, "dBc", ""));
    t.kennzahlen.push(zahl("Summe der Produkte unter der halben Abtastrate", z.produkt_summe_dbc, "dBc", ""));
    t.kennzahlen.push(zahl("Summe der Faltprodukte (Aliasing)", z.falt_summe_dbc, "dBc", ""));
    let mut staerkstes: Option<&crate::ergebnis::Produkt> = None;
    for p in z.produkte.iter().filter(|p| p.gefaltet) {
        if staerkstes.is_none_or(|b| p.pegel_dbfs > b.pegel_dbfs) {
            staerkstes = Some(p);
        }
    }
    if let Some(p) = staerkstes {
        t.kennzahlen.push(zahl("Stärkstes Faltprodukt", p.pegel_dbc, "dBc", format!("{}·f_A {} {}·f_B bei {}", p.p, if p.q < 0 { "−" } else { "+" }, p.q.abs(), hz(p.frequenz_hz))));
    }
    t.kennzahlen.push(zahl("Rest (weder Ton noch Produkt)", z.rest_dbc, "dBc", ""));
    t.kennzahlen.push(zahl("Unterschied links/rechts", z.rechts_abweichung_dbfs, "dBFS", ""));
    t.saetze.push("dBc heißt: bezogen auf den stärkeren der beiden Töne am Ausgang. Faltprodukte liegen rechnerisch über der halben Abtastrate und erscheinen gespiegelt darunter.".into());
    let reihe = |gefaltet: bool, name: &str| {
        let mut punkte: Vec<(f64, f64)> = z.produkte.iter().filter(|p| p.gefaltet == gefaltet).map(|p| (p.frequenz_hz, p.pegel_dbfs)).collect();
        punkte.sort_by(|a, b| a.0.total_cmp(&b.0));
        kurve(name, "Hz", "dBFS", punkte.iter().map(|p| p.0).collect(), punkte.iter().map(|p| p.1).collect())
    };
    t.bilder.push(TafelBild {
        datei: "produkte".into(),
        titel: "Töne und Mischprodukte".into(),
        x_log: true,
        stiele: true,
        kurven: vec![kurve("Töne", "Hz", "dBFS", vec![z.frequenz_a_hz, z.frequenz_b_hz], vec![z.ton_a_dbfs, z.ton_b_dbfs]), reihe(false, "Produkte unter fs/2"), reihe(true, "Faltprodukte")],
    });
    t
}

pub fn edc(e: &Edc) -> Tafel {
    let mut t = Tafel::default();
    if let Some(v) = e.breit.t20_s {
        t.kennzahlen.push(zahl("Breitband: T20 (RT60)", v, "s", e.breit.t20_r2.map(|r| format!("R² {}", komma(r, 4))).unwrap_or_default()));
    }
    if let Some(v) = e.breit.t30_s {
        t.kennzahlen.push(zahl("Breitband: T30 (RT60)", v, "s", e.breit.t30_r2.map(|r| format!("R² {}", komma(r, 4))).unwrap_or_default()));
    }
    if let Some(v) = e.breit.edt_s {
        t.kennzahlen.push(zahl("Breitband: EDT", v, "s", ""));
    }
    t.kennzahlen.push(zahl("Breitband: Endpegel der EDC", e.breit.end_pegel_db, "dB", ""));
    for b in &e.baender {
        let name = format!("Oktavband {}", hz(b.mitte_hz));
        if let Some(v) = b.schaetzung.t20_s {
            t.kennzahlen.push(zahl(format!("{name}: T20 (RT60)"), v, "s", b.schaetzung.t20_r2.map(|r| format!("R² {}", komma(r, 4))).unwrap_or_default()));
        }
        if let Some(v) = b.schaetzung.t30_s {
            t.kennzahlen.push(zahl(format!("{name}: T30 (RT60)"), v, "s", b.schaetzung.t30_r2.map(|r| format!("R² {}", komma(r, 4))).unwrap_or_default()));
        }
    }
    t.kennzahlen.push(zahl("Unterschied links/rechts", e.rechts_abweichung_dbfs, "dBFS", ""));
    let summary = match (e.breit.t20_s, e.breit.t30_s) {
        (Some(t20), Some(t30)) => format!("Breitbandige Nachhallzeit nach ISO 3382: **T20 = {} s, T30 = {} s**.", komma(t20, 3), komma(t30, 3)),
        (Some(t20), None) => format!("Breitbandige Nachhallzeit nach ISO 3382: **T20 = {} s** (T30 nicht vollständig abgeklungen).", komma(t20, 3)),
        _ => "Kein messbarer Nachhall (Impulsantwort fällt sofort unter −25 dB oder klingt nicht ausreichend ab).".to_string(),
    };
    t.saetze.push(summary);
    let mut kurven = vec![kurve("Breitband", "s", "dB", e.kurve.zeit_s.clone(), e.kurve.pegel_db.clone())];
    for b in &e.baender {
        if [125.0, 500.0, 1000.0, 4000.0, 8000.0].iter().any(|&f| (b.mitte_hz - f).abs() < 1.0) {
            kurven.push(kurve(hz(b.mitte_hz), "s", "dB", b.kurve.zeit_s.clone(), b.kurve.pegel_db.clone()));
        }
    }
    t.bilder.push(TafelBild { datei: "edc".into(), titel: "Energy Decay Curve (ISO 3382)".into(), x_log: false, stiele: false, kurven });
    t
}
