# OSYNTH Arbeitsfluss: Zwischenstand

Stand 30.11.2026, abends. Wird nachgetragen, sobald ein Paket auf main ist.

## Kurz

Der Meilenstein „Arbeitsfluss“ läuft in sieben Paketen parallel: Routing, Spuren und Zoom, Clips, Pianoroll, Bibliothek, Einstellungen, Raster. Plan und Regeln stehen in `docs/arbeitsfluss-plan.md`. Deine Antworten vom 30.11. zu Einstellungen, Bibliothek und Anschlag-Spur sind dort eingetragen. Die Entwürfe liegen unter `design/arbeitsfluss/`.

Noch ist kein Paket auf main.

## Starten

```sh
cd ~/projects/daw
cargo build --release -p osynth -p osynth-plugin-worker
./target/release/osynth
```

## Stand je Paket

| Paket | Issues | Stand |
|---|---|---|
| Routing | OSY-1, OSY-12, OSY-50 | in Arbeit |
| Spuren und Zoom | OSY-2, OSY-3, OSY-7, OSY-8, OSY-9 | in Arbeit |
| Clips | OSY-10, OSY-11 | in Arbeit |
| Pianoroll | OSY-13, OSY-14, OSY-15 | in Arbeit |
| Bibliothek | OSY-5, OSY-19, OSY-20 | in Arbeit |
| Einstellungen und Projekt | OSY-16, OSY-17, OSY-18 | in Arbeit |
| Raster | OSY-4 | Varianten in Arbeit, dann wählst du |

## Testliste für Steven

Folgt, sobald die Pakete auf main sind.

## Offene Fragen an Steven

- Gibt es schon eine Sample-Sammlung, die die Bibliothek zeigen soll? Ich habe nicht danach gesucht und nichts einsortiert.
