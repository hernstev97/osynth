# Bericht Paket D „Drummer-Kern“ (OSY-27, Teil 1)

Stand 01.12.2026. Branch `feat/osy-27-drummer-kern`, letzter Commit vor diesem Bericht `3bf7d37`; der Bericht selbst ist der Commit danach.

## Was fertig ist

Das neue Crate `crates/osynth-drummer` enthält den Drummer ohne Oberfläche:

- **Erzeuger.** Aus Stil, Feld (laut, komplex), vier Gruppenreglern, Fills, Ghost-Notes und Saat entsteht ein Muster über 1 bis 64 Takte. Gleiche Einstellungen ergeben immer dasselbe Muster.
- **Acht Stile** als Daten: House, Tech House, Techno, Trap, Drum & Bass, UK Garage, Hip-Hop, Electro. Je Stil drei oder vier Grundmuster, vier Fill-Figuren (House drei), Tempobereich, Raster, Swing-Vorschlag und Kit-Vorschlag.
- **Drei Werks-Kits** aus Drum-Synthese („Rund“, „Druck“, „Hart“), je zwölf Klänge, Mono, 48 kHz, `f32`. Im Repo liegt keine Audiodatei.
- **Drei Beispielprogramme.** Kits als WAV schreiben, Muster als Text zeigen, Stile mit ihrem Kit als WAV rendern.
- **82 Tests.**

Das Crate hängt nur an `serde`. Es benutzt kein anderes OSYNTH-Crate und ändert keins. In der Workspace-`Cargo.toml` war keine Zeile nötig, weil dort `members = ["crates/*"]` steht; `Cargo.lock` hat einen Eintrag für das neue Paket bekommen.

Die Entscheidungen 35, 37 und 38 aus der Hauptkopie des Plans habe ich vor dem Bericht gelesen. Die Schnittstelle passt dazu: Feld, vier Gruppen mit Schalter, Fills, Swing, Ghosts, Saat; drei Kits, ein Sample je Zeile.

## Öffentliche Schnittstelle

Alles Wichtige liegt direkt in `osynth_drummer::`.

### Einstellungen (werden im Projekt gespeichert)

```rust
pub struct DrummerEinstellungen {        // Serialize, Deserialize, #[serde(default)]
    pub stil: Stil,                      // House, TechHouse, Techno, Trap, DrumAndBass, UkGarage, HipHop, Electro
    pub grundmuster: Option<u8>,         // None = die Saat wählt
    pub laut: f32,                       // Feld senkrecht, 0…1
    pub komplex: f32,                    // Feld waagrecht, 0…1
    pub kick: GruppenRegler,             // { an: bool, menge: f32 }
    pub snare_clap: GruppenRegler,
    pub hats: GruppenRegler,
    pub percussion: GruppenRegler,
    pub fills: Fills,                    // { haeufigkeit, groesse, phrase: Phrase::Vier | Acht }
    pub swing: f32,                      // 0…1, wird nur durchgereicht
    pub ghosts: f32,                     // 0…1
    pub saat: u64,                       // „Neu würfeln“ = andere Saat
}

DrummerEinstellungen::fuer_stil(stil)    // Vorgaben: Feld in der Mitte, alles an, Swing des Stils
einstellungen.mit_stil(stil)             // Stilwechsel: übernimmt den Swing des Stils, Feld und Regler bleiben
einstellungen.gruppe(Gruppe::Hats)       // und gruppe_mut(…), für die vier Reglerzeilen
einstellungen.grundmuster_index()        // welches Grundmuster gerade spielt
fills.mit_regler(0.5)                    // ein Drehregler „Fills“ → öfter und größer
```

Fehlende Felder bekommen beim Laden ihre Vorgabe, `{}` ist ein gültiger Drummer. Werte außerhalb 0…1 und NaN begrenzt der Erzeuger selbst.

`Stil` gibt Auskunft für die Leiste „Drummer“: `Stil::ALLE`, `name()`, `kennung()`, `beschreibung()`, `tempo()` (von, bis, typisch), `schrittweite()`, `swing()`, `kit()`, `grundmuster_namen()`.

### Erzeugen

```rust
pub fn erzeuge(e: &DrummerEinstellungen, takte: u32, taktart: Taktart) -> Result<DrumMuster, DrummerFehler>

pub struct DrumMuster {
    pub takte: u32,
    pub taktart: Taktart,
    pub schrittweite: Schrittweite,      // Achtel, Sechzehntel, Zweiunddreissigstel, AchtelTriole, SechzehntelTriole
    pub steps_je_takt: usize,            // 16 bei 1/16 in 4/4, 32 bei Trap
    pub swing: f32,
    pub zeilen: Vec<Zeile>,              // je Rolle eine, Reihenfolge wie Rolle::ALLE
}
pub struct Zeile { pub rolle: Rolle, pub steps: Vec<Step> }   // steps.len() == takte × steps_je_takt
pub struct Step  { pub an: bool, pub anschlag: u8 }           // Anschlag 1…127, aus = 100
```

Die Rollen sind `Kick, Snare, Clap, HatZu, HatOffen, Ride, Becken, Rim, TomTief, TomHoch, Shaker, Perc`. Jede Rolle kennt `name()`, `kennung()`, `gruppe()` und `gm_note()` (General-MIDI-Note, für Spuren, auf denen eine Zeile eine Note an ein Plugin-Instrument schickt).

Ein Muster enthält alle Rollen, die der Stil kennt und deren Gruppe an ist, auch wenn eine Zeile gerade leer ist. So bleiben die Zeilen stehen, während man am Feld zieht. `zeile.ist_leer()` sagt, ob man sie ausblenden kann.

### Anschluss an den Step-Sequencer

```rust
use osynth_drummer::{DrummerEinstellungen, Stil, Taktart, erzeuge, klang};

let mut e = DrummerEinstellungen::fuer_stil(Stil::Techno);   // liegt im Drummer-Clip
e.laut = 0.7;
e.komplex = 0.4;

let muster = erzeuge(&e, 4, Taktart::VIER_VIERTEL)?;
// Raster des Muster-Clips:  muster.schrittweite, muster.steps_je_takt, muster.takte
// Swing des Muster-Clips:   muster.swing (0 = gerade, 1 = triolisch)
for zeile in &muster.zeilen {
    // Zeile des Step-Sequencers für zeile.rolle anlegen oder leeren,
    // Klang: kit.klang(zeile.rolle), Name: zeile.rolle.name()
    for (step, anschlag) in zeile.schlaege() {
        // Step einschalten, Anschlag setzen
    }
}

// Werks-Klänge für das eingebaute Drum-Kit:
let kit = klang::kit(e.stil.kit());                 // 12 Klänge, etwa 55 ms Rechenzeit
let kick = kit.klang(osynth_drummer::Rolle::Kick);  // kick.samples: Vec<f32>, Mono, 48 kHz
let datei: Vec<u8> = kick.wav_bytes();              // WAV 24 Bit, falls die Bibliothek Dateien will
```

Was das nächste Paket wissen muss:

- Jede Bewegung am Feld oder an einem Regler ruft `erzeuge` neu auf. Das kostet etwa 50 µs für acht Takte (Release), man kann es bei jedem Mausschritt tun.
- „Neu würfeln“ setzt `saat` auf einen neuen Wert. Steht `grundmuster` auf `None`, wechselt dabei auch das Grundmuster.
- „Von Hand weiter“ braucht vom Drummer nichts: die geschriebenen Steps bleiben, die Einstellungen fallen weg.
- Ein längeres Muster beginnt mit denselben Takten wie ein kürzeres. Zieht man einen Drummer-Clip länger, ändern sich die vorhandenen Takte nicht.
- Der Swing steht nicht in den Step-Positionen. `muster.swing` meint: 0 = gerade, 1 = triolisch (die zweite Sechzehntel jeder Achtel liegt bei 2/3 statt 1/2 der Achtel). Rechnet der Step-Sequencer anders, muss das nächste Paket umrechnen. `muster.step_in_schlaegen_mit_swing(i)` zeigt die gemeinte Position.
- `muster.auf_schrittweite(Schrittweite::Zweiunddreissigstel)` legt ein Muster auf ein feineres Raster. Auf ein gröberes geht es nur, wenn kein Schlag danebenfällt, sonst kommt `None`.
- Die offene Hat sollte im Drum-Kit von der geschlossenen abgeschnitten werden. Der Erzeuger setzt nie beide auf denselben Step, aber eine offene Hat klingt bis zu 1,1 s und läuft sonst über die nächsten geschlossenen.
- Andere Taktarten: 2/4 bis 7/4 spielt der Drummer vereinfacht (der 4/4-Takt wird abgeschnitten oder von vorn fortgesetzt). Alles andere, etwa 6/8, lehnt `erzeuge` mit `DrummerFehler::TaktartNichtUnterstuetzt` ab; die Meldung ist ein deutscher Satz für die Oberfläche.

### Klänge und Messungen

```rust
klang::kit(KitArt::Rund | Druck | Hart) -> Kit      // kit.klang(rolle) -> &Klang
klang::klang(art, rolle) -> Klang                    // einzeln
klang::ziel_pegel_dbfs(rolle) -> f32                 // Spitzenpegel der Rolle
klang::wav_bytes(&[f32], abtastrate) -> Vec<u8>      // WAV im Speicher, schreibt nichts
```

`messung::` enthält die Messfunktionen der Tests (Spitze, RMS, Gleichanteil, Schwerpunkt, Bandanteil, Grundton, Ausklingzeit, Anstieg).

## Wie das Feld wirkt

Die Stil-Daten geben jedem möglichen Schlag eine Stufe 0 bis 9. Stufe 0 ist das Gerüst und spielt immer. Jeder andere Schlag bekommt eine feste Schwelle zwischen 0 und 1, die um ein Zehntel seiner Stufe liegt; wo genau, bestimmt die Saat. Der Schlag spielt, sobald „komplex“ plus der Regler seiner Gruppe die Schwelle erreicht. Die Schwelle hängt nicht vom Feld ab. Deshalb nimmt mehr „komplex“ nie einen Schlag weg, und eine kleine Bewegung überschreitet nur wenige Schwellen.

„Laut“ hebt den Anschlag jedes Schlags (eine Kick auf der Zählzeit geht von etwa 75 auf 127) und holt Spuren dazu, die erst ab einer Lautstärke spielen: offene Hats, Ride, die Snare unter dem Clap, das Becken am Anfang großer Abschnitte.

Gemessen über alle Stile und Grundmuster, acht Takte, das Feld in Schritten von 0,02 abgefahren: Ein Schritt ändert im Mittel 2,4 Steps von rund 150, im schlimmsten Fall 22.

Der Regler einer Gruppe verschiebt die Dichte nur dieser Gruppe (0,5 folgt genau dem Feld). „Ghosts“ steuert die leisen Zwischenschläge auf der Snare; bei 0 gibt es keine. Fills stehen nur im letzten Takt einer Phrase aus 4 oder 8 Takten, gezählt ab Clip-Anfang. „Häufigkeit“ holt zuerst die Enden von 16 Takten, dann von 8, dann von 4. „Größe“ reicht von einer halben Zählzeit bis zum ganzen Takt.

## Stile und ihre Regeln

Die Daten stehen lesbar in `crates/osynth-drummer/src/stile.rs`, eine Zeile je Instrument, zum Beispiel `h(Kick, "0... 0... 0... 0.7.")`.

**House** (118–128 BPM, 1/16, Swing 12 %, Kit Druck; Grundmuster Klassisch, Deep, Jackin). Kick auf jeder Zählzeit, Clap auf 2 und 4, Hats im Off. Mit mehr „komplex“ füllen sich die Hats zu Sechzehnteln, dazu kommen Shaker, Rim und Ghost-Snares; laut werden die Off-Hats offen und ein Ride kommt dazu.

**Tech House** (122–128 BPM, 1/16, Swing 20 %, Kit Druck; Groove, Rollend, Minimal). Gerüst wie House, früher mit Sechzehntel-Hats auf der letzten Sechzehntel der Zählzeit. Typisch sind die rollenden tiefen Toms und die Rim-Figuren, die das Feld nach rechts dazuholt.

**Techno** (128–140 BPM, 1/16, kein Swing, Kit Hart; Gerade, Treibend, Hypnotisch, Wuchtig). Gerade Kick, Hats im Off und in Sechzehnteln, Clap und Snare bleiben auf 2 und 4 und sind in zwei Grundmustern erst ab etwas „komplex“ da. Ride nur, wenn es laut ist; Rim, tiefe Toms und Percussion setzen die Synkopen.

**Trap** (130–160 BPM, notiert im doppelten Tempo, 1/32, kein Swing, Kit Rund; Klassisch, Dunkel, Hüpfend). Halftime: Clap auf der 3, laut mit Snare darunter, die Kick auf der 1 und versetzt. Die Hats laufen in Achteln; mit „komplex“ kommen Sechzehntel und 32stel-Rolls dazu, ein Roll immer als Ganzes.

**Drum & Bass** (168–178 BPM, typisch 174, 1/16, kein Swing, Kit Hart; Two-Step, Roller, Amen). Snare auf 2 und 4, Kick auf der 1 und auf der „3 und“, nie auf 2, 3 oder 4. Achtel-Hats als Gerüst, dazu Ghost-Snares und weitere versetzte Kicks; laut kommt ein Ride.

**UK Garage** (128–136 BPM, 1/16, Swing 40 %, Kit Druck; 2-Step, Skippy, Dunkel). Kick auf der 1 und versetzt, keine Kick auf 2, 3 und 4, Snare auf 2 und 4. Die Hats liegen im Off und auf der letzten Sechzehntel der Zählzeit, also genau auf den Steps, die der Swing verschiebt.

**Hip-Hop** (84–98 BPM, 1/16, Swing 30 %, Kit Rund; Boom Bap, Staubig, Kopfnicker). Schwere Kick auf der 1 und synkopiert, Snare auf 2 und 4, Achtel-Hats mit Betonung auf der Zählzeit. Die Muster sind zwei Takte lang, damit die Kick im zweiten Takt anders fällt.

**Electro** (120–135 BPM, 1/16, kein Swing, Kit Rund; Electro, Breakbeat, Nu Skool). Gebrochene Kick statt gerader Viertel, Snare auf 2 und 4, Hats in Achteln und Sechzehnteln. Kuhglocke, Rim und Toms holt das Feld dazu.

Jedes dieser Merkmale prüft ein Test über alle Grundmuster, sechs Saaten und 16 Punkte im Feld (`tests/stile.rs`).

## Werks-Klänge

Jede Stimme ist eine kleine Funktion mit einem Parametersatz (`klang/stimmen.rs`), die Kits sind Zahlen (`klang/kits.rs`):

- Kick, Toms, Conga: Sinus, dessen Tonhöhe in zwei Stufen auf den Grundton fällt, mit Sättigung und kurzem Klick.
- Snare: zwei Töne für das Fell, gefiltertes Rauschen für den Teppich.
- Clap: Rauschen hinter einem Bandpass, drei- oder viermal gezündet, dann Nachhall.
- Hats, Ride, Becken: sechs verstimmte Rechtecke (205 bis 800 Hz, mit PolyBLEP gegen Spiegelfrequenzen) und Rauschen hinter Bandpass und Hochpass; das Ride mit Glockenton.
- Rim: zwei oder drei kurze Töne und ein Klick. Shaker: helles Rauschen mit weichem Einsatz.
- Perc: Kuhglocke aus zwei Rechtecken (Rund), Conga (Druck), FM-Blip (Hart).

Am Ende läuft jeder Klang durch denselben Abschluss: Hochpass bei 20 Hz, Stille unter −72 dB abschneiden, Anfang 0,3 ms und Ende 8 ms blenden, Rest-Gleichanteil abziehen, auf den Pegel der Rolle normieren. Die Pegel sind abgestuft, damit ein Kit ohne Nachregeln ausgewogen klingt: Kick −1 dBFS, Snare −3, Clap und tiefes Tom −4, Hats −9 und −10, Shaker −12.

### Messwerte

Ich kann nichts anhören. Die Werte stammen aus `cargo run --release -p osynth-drummer --example kits_schreiben`; mit `genau` dahinter kommen je Klang vier Frequenzbänder, die Hüllkurve und die ersten Samples dazu. Der Gleichanteil liegt bei allen Klängen unter −200 dBFS, jeder Klang beginnt und endet bei genau 0. „Grundton“ steht nur bei Rollen mit Tonhöhe (Kick und Toms im Ausklang, Snare der Körper).

**Kit „Rund“** – analog und weich: lange Kick, dünne Snare, Kuhglocke.

| Rolle | Länge | Spitze | RMS | Schwerpunkt | Grundton | −40 dB nach |
|---|---|---|---|---|---|---|
| Kick | 1,70 s | −1,0 dBFS | −16,1 dBFS | 59 Hz | 48 Hz | 1,000 s |
| Snare | 0,90 s | −3,0 dBFS | −24,4 dBFS | 2221 Hz | 180 Hz | 0,468 s |
| Clap | 0,69 s | −4,0 dBFS | −28,8 dBFS | 2037 Hz | – | 0,340 s |
| Hat zu | 0,24 s | −9,0 dBFS | −30,1 dBFS | 9052 Hz | – | 0,122 s |
| Hat offen | 2,00 s | −10,0 dBFS | −34,3 dBFS | 9214 Hz | – | 1,084 s |
| Ride | 3,50 s | −11,0 dBFS | −35,5 dBFS | 5571 Hz | – | 1,852 s |
| Becken | 4,00 s | −8,0 dBFS | −31,1 dBFS | 8014 Hz | – | 2,514 s |
| Rim | 0,10 s | −6,0 dBFS | −23,2 dBFS | 939 Hz | – | 0,054 s |
| Tom tief | 1,60 s | −4,0 dBFS | −19,6 dBFS | 110 Hz | 95 Hz | 0,904 s |
| Tom hoch | 1,24 s | −5,0 dBFS | −20,6 dBFS | 210 Hz | 176 Hz | 0,680 s |
| Shaker | 0,19 s | −12,0 dBFS | −32,1 dBFS | 9612 Hz | – | 0,098 s |
| Perc | 0,68 s | −8,0 dBFS | −34,7 dBFS | 1980 Hz | 540 und 800 Hz | 0,328 s |

**Kit „Druck“** – kurz und kräftig: Kick mit Schub, kräftige Snare, helle Becken.

| Rolle | Länge | Spitze | RMS | Schwerpunkt | Grundton | −40 dB nach |
|---|---|---|---|---|---|---|
| Kick | 1,10 s | −1,0 dBFS | −14,8 dBFS | 99 Hz | 52 Hz | 0,628 s |
| Snare | 0,97 s | −3,0 dBFS | −23,2 dBFS | 4362 Hz | 196 Hz | 0,518 s |
| Clap | 0,91 s | −4,0 dBFS | −26,1 dBFS | 2359 Hz | – | 0,486 s |
| Hat zu | 0,30 s | −9,0 dBFS | −28,6 dBFS | 11725 Hz | – | 0,158 s |
| Hat offen | 1,80 s | −10,0 dBFS | −31,2 dBFS | 11689 Hz | – | 1,004 s |
| Ride | 3,92 s | −11,0 dBFS | −36,1 dBFS | 6744 Hz | – | 1,892 s |
| Becken | 4,50 s | −8,0 dBFS | −30,2 dBFS | 9510 Hz | – | 2,726 s |
| Rim | 0,10 s | −6,0 dBFS | −23,1 dBFS | 722 Hz | – | 0,048 s |
| Tom tief | 1,08 s | −4,0 dBFS | −18,8 dBFS | 133 Hz | 101 Hz | 0,600 s |
| Tom hoch | 0,84 s | −5,0 dBFS | −19,6 dBFS | 276 Hz | 202 Hz | 0,464 s |
| Shaker | 0,31 s | −12,0 dBFS | −32,2 dBFS | 8816 Hz | – | 0,158 s |
| Perc | 0,74 s | −8,0 dBFS | −24,1 dBFS | 351 Hz | 310 Hz | 0,402 s |

**Kit „Hart“** – modern: verzerrte Kick, breite Snare, scharfe Hats.

| Rolle | Länge | Spitze | RMS | Schwerpunkt | Grundton | −40 dB nach |
|---|---|---|---|---|---|---|
| Kick | 1,09 s | −1,0 dBFS | −13,5 dBFS | 135 Hz | 51 Hz | 0,564 s |
| Snare | 0,90 s | −3,0 dBFS | −21,8 dBFS | 4585 Hz | 205 Hz | 0,484 s |
| Clap | 0,95 s | −4,0 dBFS | −24,2 dBFS | 3230 Hz | – | 0,518 s |
| Hat zu | 0,16 s | −9,0 dBFS | −29,1 dBFS | 12659 Hz | – | 0,082 s |
| Hat offen | 1,60 s | −10,0 dBFS | −30,7 dBFS | 12619 Hz | – | 0,908 s |
| Ride | 3,50 s | −11,0 dBFS | −34,5 dBFS | 8847 Hz | – | 1,878 s |
| Becken | 4,50 s | −8,0 dBFS | −29,5 dBFS | 10491 Hz | – | 2,664 s |
| Rim | 0,08 s | −6,0 dBFS | −23,8 dBFS | 1976 Hz | – | 0,038 s |
| Tom tief | 1,60 s | −4,0 dBFS | −18,2 dBFS | 130 Hz | 83 Hz | 0,896 s |
| Tom hoch | 1,19 s | −5,0 dBFS | −18,3 dBFS | 264 Hz | 159 Hz | 0,662 s |
| Shaker | 0,22 s | −12,0 dBFS | −30,9 dBFS | 11153 Hz | – | 0,118 s |
| Perc | 0,75 s | −8,0 dBFS | −23,4 dBFS | 992 Hz | 620 Hz | 0,412 s |

Beim Nachstimmen aufgefallen und behoben: Die Sättigung wirkte anfangs auf das Rohsignal mit beliebigem Pegel, dadurch stand die Snare von „Hart“ nach 100 ms noch auf −1 dB (jetzt −7 dB) und das Becken klang 5 s nach. Die tiefen Toms von „Druck“ und „Hart“ maßen sich zuerst fast gleich, jetzt klingt „Druck“ kürzer (0,60 gegen 0,90 s) und liegt höher.

## Tests

```
cargo test -p osynth-drummer
```

Ergebnis: 82 Tests bestanden, 0 fehlgeschlagen (11 im Crate, 35 Erzeuger, 2 Festwerte, 19 Klang, 13 Stile, 2 Doc-Tests). `cargo clippy -p osynth-drummer --all-targets` ist ohne Meldung.

Was sie prüfen:

- **Determinismus.** Gleiche Einstellungen und Saat ergeben dasselbe Muster, auch nach Speichern und Laden über JSON. Zwei Festwerte je Stil schlagen an, wenn eine Änderung am Code bestehende Muster verändert.
- **Stile.** Die Merkmale aus dem Abschnitt oben, dazu ein Test, der die Stil-Daten auf Schreibfehler prüft.
- **Feld.** Mehr „komplex“ nimmt in 21 Schritten nie einen Schlag weg und bringt Synkopen und Ghost-Notes; mehr „laut“ macht keinen Schlag leiser und holt offene Hats und Becken dazu.
- **Stetigkeit.** In Schritten von 0,02 über Feld und Regler ändert sich je Schritt höchstens ein Sechstel der Schläge, der Anschlag um höchstens 3.
- **Gruppen.** Ausgeschaltete Gruppen fehlen, die anderen Zeilen bleiben unverändert.
- **Fills.** Nur in den Takten 4, 8, 12, 16 (bzw. 8, 16), nie in kurzen Clips, Größe und Häufigkeit wie beschrieben.
- **Klänge.** Bit für Bit gleich bei jedem Aufruf, Spitze auf dem Pegel der Rolle und unter 0 dBFS, Gleichanteil unter −100 dBFS, erstes und letztes Sample 0, Längen, Schwerpunkt, Grundton und Ausklingzeit je Rolle, die Kits unterscheiden sich messbar.

Ob die Tests etwas merken, habe ich mit neun absichtlichen Fehlern geprüft (Kick auf der 4 gelöscht, Schwellenvergleich umgedreht, Fills alle zwei Takte, „laut“ wirkt verkehrt herum, Hat-Bereinigung entfernt, Blenden entfernt, Kick auf 75 Hz, Hochpass entfernt, D&B-Kick auf die 3). Acht fielen sofort auf. Den fehlenden Hochpass erkannte kein Test; dafür gibt es jetzt zwei, danach fiel auch er auf.

Bedientests durch das echte Programm sowie Neustart- und Exportvergleich gehören zu diesem Paket nicht, weil es weder Oberfläche noch Engine berührt. Sie fallen im nächsten Paket an: Drummer-Clip sichern, neu öffnen, exportieren, Steps und Klang vergleichen.

## Beispielprogramme

```
cargo run --release -p osynth-drummer --example kits_schreiben -- <ordner> [genau]
cargo run -p osynth-drummer --example muster_zeigen -- [stil] [laut] [komplex] [saat] [takte] [grundmuster]
cargo run --release -p osynth-drummer --example muster_rendern -- <ordner> [takte] [laut] [komplex] [saat]
```

`kits_schreiben` legt `<ordner>/<kit>/<rolle>.wav` an (Mono, 48 kHz, 24 Bit). `muster_rendern` schreibt je Stil eine WAV im typischen Tempo mit dem Kit des Stils, Spitze −12 dBFS. Keins der Programme spielt etwas ab. Die Dateien habe ich mit Pythons `wave`-Modul gegengelesen.

## Was offen ist

- **Niemand hat die Klänge gehört.** Die Messwerte passen zu den Rollen, aber ob eine Snare gut klingt, sagt keine Zahl. Steven muss die Kits anhören; Nachstimmen heißt Zahlen in `klang/kits.rs` ändern.
- **Klänge sind Mono.** Das hält die Schnittstelle einfach und passt zu „Pan je Zeile“. Clap und Becken gewännen durch Stereobreite.
- **Bitgleichheit der Klänge gilt je Programm-Build.** Sinus und Exponentialfunktion kommen aus der Systembibliothek und können auf einem anderen Rechner im letzten Bit abweichen. Die Muster rechnen nur mit Ganzzahlen und Grundrechenarten und sind überall gleich.
- **Trap-Rolls nur in 32steln.** Triolische Rolls gehen auf einem festen 1/32-Raster nicht.
- **Swing bei Trap.** Der Swing ist auf Sechzehntel bezogen. Ein Step-Sequencer, der jeden zweiten Step verschiebt, würde bei 1/32 die 32stel swingen. Trap schlägt deshalb Swing 0 vor.
- **Andere Taktarten** sind nur vereinfacht da, 6/8 und 12/8 gar nicht.
- **Stil-Varianten fehlen**, die das Gerüst des Stils verlassen: Halftime-D&B, 4×4-Garage, Trap mit Snare-Wechsel im zweiten Takt.
- **`SOUNDS.md`** liegt außerhalb meines Pakets und hat noch keinen Eintrag. Vorschlag für den Hauptagenten: „Werks-Kits ‚Rund‘, ‚Druck‘ und ‚Hart‘: zur Laufzeit aus Drum-Synthese erzeugt (`crates/osynth-drummer/src/klang/`), selbst gemacht, keine Samples, CC0.“
- **Festwerte binden die Stil-Daten.** Wer einen Stil ändert, ändert bestehende Drummer-Clips, sofern das nächste Paket die Steps beim Öffnen neu erzeugt. Legt es die geschriebenen Steps im Clip ab und erzeugt nur bei einer Bewegung neu, bleibt Altes unberührt. Das würde ich so bauen.

## Vertragsänderungen

Keine. Das Crate ist neu, kein bestehendes Crate ist geändert.

## Fragen an Steven

1. **Namen der Kits.** Gebaut: „Rund“, „Druck“, „Hart“, mit je einem Satz Beschreibung. Alternative: „808“, „909“, „Modern“. Das erkennt jeder Produzent sofort, es sind aber die Modellnummern eines anderen Herstellers. Mein Vorschlag bleibt bei den eigenen Namen und nennt den Charakter in der Beschreibung.
2. **Fills in kurzen Clips.** Gebaut: Ein Fill steht nur am Ende von 4 oder 8 Takten ab Clip-Anfang, ein Clip mit zwei Takten bekommt nie eins. Alternative: Der letzte Takt eines Clips zählt immer als Phrasenende. Dann hätte ein geloopter Zweitakter alle zwei Takte ein Fill, das wäre zu viel; ich bleibe bei der gebauten Regel.
3. **Ein Regler für Fills.** Der Entwurf zeigt einen Drehregler „Fills“. Gebaut ist beides: `Fills` mit „wie oft“ und „wie groß“ getrennt, und `mit_regler`, das einen Regler auf beide abbildet. Vorschlag: ein Regler wie im Entwurf, Phrasenlänge fest 4 Takte. In der Mitte steht dann ein Fill am Ende von 8 Takten, ganz rechts alle 4.
4. **Skala des Swings.** Der Drummer-Entwurf zeigt „54 %“ (wie bei der MPC, 50 % = gerade), der Step-Sequencer-Entwurf „0 %“. Vorschlag: überall 0 % = gerade und 100 % = triolisch, so rechnet der Drummer.
5. **Grundmuster.** Gebaut: „Neu würfeln“ wechselt auch das Grundmuster, etwa von „Techno · Gerade“ zu „Techno · Treibend“. Alternative: Das Grundmuster ist eine eigene Auswahl unter dem Stil, und Würfeln ändert nur die Verzierungen. Vorschlag: würfeln lassen und den Namen des Grundmusters im Editor anzeigen, damit man sieht, was gewechselt hat.
6. **Leere Zeilen.** Ein Stil kennt bis zu zwölf Rollen, in der Mitte des Felds spielen meist sechs bis acht. Vorschlag: Der Editor zeigt nur Zeilen mit Schlägen und lässt eine Zeile stehen, solange der Clip offen ist, damit beim Ziehen nichts springt. Alternative: immer alle Zeilen des Stils.
7. **Offene Hat.** Vorschlag wie bei jeder Drum-Machine: Im eingebauten Drum-Kit schneidet „Hat zu“ eine klingende „Hat offen“ ab. Das ist eine Eigenschaft des Kits im Step-Sequencer, nicht des Drummers.
8. **Abgestufte Pegel.** Die Klänge sind nicht alle auf 0 dBFS normiert, sondern je Rolle abgestuft (Tabelle oben). Alternative: alle voll ausgesteuert und die Mischung über die Lautstärke der Zeilen. Ich halte die abgestuften Pegel für richtig, weil ein neues Muster dann sofort brauchbar klingt.

## Testschritte für Steven von Hand

1. `cargo run --release -p osynth-drummer --example muster_rendern -- ~/Musik/drummer-probe` schreibt acht WAVs, eine je Stil, acht Takte mit Fill am Ende.
2. Lautstärke weit herunterdrehen, dann `house.wav` öffnen und langsam aufdrehen. Die Dateien haben ihre Spitze bei −12 dBFS.
3. Der Reihe nach durchhören: Erkennt man den Stil? Wo stört ein Klang (Kick zu lang, Snare zu dünn, Hats zu scharf)?
4. Einzelne Klänge: `cargo run --release -p osynth-drummer --example kits_schreiben -- ~/Musik/drummer-kits`, dann die Ordner `rund`, `druck`, `hart` durchhören.
5. Anderes Feld: dieselbe Zeile wie in Schritt 1 mit `8 0.9 0.9` dahinter (laut und komplex) oder `8 0.2 0.1` (leise und einfach). Eine weitere Zahl am Ende ist die Saat.
6. Muster ohne Ton ansehen: `cargo run -p osynth-drummer --example muster_zeigen -- techno 0.8 0.7`.
