# Klangmaterial

Alle Klänge im Repo sind CC0 oder selbst gemacht. Herstellerbibliotheken (Serum-Factory-Samples, Splice-Dateien) kommen nicht vor.

## Test-Loops für Teil 3 (Time-Stretch)

| Datei | Inhalt | Tempo | Länge | Format |
|---|---|---|---|---|
| `material/drums_120bpm.wav` | Drum-Loop: Bassdrum, Snare mit Ghost-Notes, Clap, Hi-Hat (Achtel + Sechzehntel, offene Hat am Ende), Shaker | 120 BPM, 2 Takte 4/4 | 4,000 s (192 000 Frames) | 48 kHz, Stereo, 24 Bit |
| `material/keys_120bpm.wav` | Melodie-Loop: Klavierakkorde Am9 – Fmaj7 – Cadd9 – G6 mit Nachschlag, Vibraphon-Melodie | 120 BPM, 2 Takte 4/4 | 4,000 s (192 000 Frames) | 48 kHz, Stereo, 24 Bit |

Beide Loops habe ich aus Einzelsamples sequenziert (Code: `crates/stretch-lab/src/loops.rs`). Sie sind selbst gemacht und stehen wie ihr Ausgangsmaterial unter CC0 1.0.

### Quelle der Einzelsamples

- **VCSL – Versilian Community Sample Library** von Versilian Studios / Sam Gossner
- Lizenz: **CC0 1.0 Universal** (Public Domain), siehe `LICENSE` im Repo der Bibliothek
- Repo: <https://github.com/sgossner/VCSL>, fester Stand `c1ea7bcc3c7309650ab0da9d15c9cd1fbc4a4c7e` (14.01.2026)
- Abruf: `tools/fetch-sounds.sh` (lädt nur die 23 benötigten Dateien nach `third_party/vcsl/`, nicht eingecheckt)

Verwendete Dateien (Pfade im VCSL-Repo):

| Instrument | Dateien |
|---|---|
| Bassdrum (Konzert-Bassdrum) | `Membranophones/Struck Membranophones/Bass Drum 1/BDrumNew_hit_v7_rr1_Sum.wav`, `…_v5_rr1_Sum.wav` |
| Snare | `Membranophones/Struck Membranophones/Snare Drum, Modern 1/Snare2_HitSN_v7_rr1_Mid.wav`, `…_v7_rr2_Mid.wav`, `…_v3_rr1_Mid.wav` |
| Hi-Hat | `Idiophones/Struck Idiophones/Hi-Hat Cymbal/HiHat_HitC_v3_rr1_Mid.wav`, `…_v3_rr2_Mid.wav`, `…_v1_rr1_Mid.wav`, `HiHat_HitO_rr1_Mid.wav` |
| Clap | `Idiophones/Struck Idiophones/Claps/Clap_rr1.wav` |
| Shaker | `Idiophones/Struck Idiophones/Shaker, Small/Mid_ShakerDouble_Down_rr1.wav` |
| Klavier (Yamaha Upright) | `Chordophones/Zithers/Upright Piano, Yamaha/Sustains/Upright1_Sus_{C2,G2,C3,G3,C4,G4}_vl2_rr1.wav` |
| Vibraphon (harte Schlägel) | `Idiophones/Struck Idiophones/Vibraphone/Hard Mallets/Vibes_hard_{B3,D4,F4,A4,C5,E5}_v2_rr1_Main.wav` |

### Bearbeitung

1. Verlustfrei in Standard-WAV umverpackt (ffmpeg, `pcm_s24le`, Metadaten entfernt). Grund: einige VCSL-Dateien haben einen fmt-Chunk, den die Rust-Bibliothek `hound` ablehnt.
2. Von 44,1 kHz auf 48 kHz umgerechnet (eigener Kaiser-Sinc-Resampler, `dsp.rs`).
3. Stille am Anfang entfernt (ab 0,5 ms vor dem ersten Ausschlag über 1 % des Spitzenwerts), jedes Sample auf Spitze 0 dBFS normiert.
4. Klavier und Vibraphon sind nur alle paar Halbtöne gesampelt; fehlende Töne entstehen durch Resampling des nächsten Samples (höchstens ±3 Halbtöne).
5. Notenlängen mit Ausblende (Klavier 180 ms, Vibraphon 200 ms, Bassdrum 80 ms, Hi-Hat 30–40 ms), Panorama, Pegel je Event; danach gemischt.
6. Ausklänge über das Loop-Ende hinaus sind an den Anfang gefaltet. Dadurch ist der Loop nahtlos, wie aus einem laufenden Sequencer aufgenommen.
7. Summe auf Spitze −1 dBFS gebracht.

Eine Eigenheit des Materials: Die VCSL-Hi-Hats haben etwa 15 ms vor dem eigentlichen Schlag ein leises Vorgeräusch. Das klingt wie ein kleiner Flam. Ich habe es drin gelassen, weil eng aufeinander folgende Transienten für Stretch-Verfahren eine gute Prüfung sind.

### Ideal-Referenz

Weil die Loops sequenziert sind, kann `stretch-lab` sie auch im neuen Tempo (144 bzw. 96 BPM) oder um ±5 Halbtöne versetzt neu spielen. Diese Fassung nenne ich „Ideal“. Sie entsteht aus denselben Samples, nur neu gespielt (bei Pitch werden die Samples resampelt, die Klangfarbe verschiebt sich also mit). Sie läuft im Blindtest als versteckte Referenz mit und dient als Maßstab für die Messungen. Erzeugt wird sie bei jedem `render`, sie liegt nicht im Repo.
