#!/usr/bin/env python3
"""Bilder für den Rundgang und die offenen Bedienfragen (docs/rundgang/bilder/).

Rendert die Szenen ohne Fenster mit den Beispielen `ansicht`, `eq_bild` und `komp_bild`
(echte App, Engine ohne Audio-Gerät, nie hörbar) und legt sie als WebP mit höchstens 300 KB ab:

- Rundgang: jede Szene in den Maßen von DP-2 (2259 × 1271 Punkte, Skalierung 1,7) und von
  HDMI-A-1 (1920 × 1080, Skalierung 1,0); Geräte-Fenster allein in ihrer Grundgröße mit 1,7 und 1,0.
- Fragen: Ausschnitte aus dem Layout von HDMI-A-1 in doppelter Auflösung (Skalierung 2,0),
  damit sie auf dem Handy lesbar sind.

Vorher bauen (im Worktree mit OSYNTH_THIRD_PARTY, siehe docs):
  cargo build --release -p osynth -p osynth-plugin-worker -p osynth-testplugin --examples

Aufruf: tools/rundgang_bilder.py [--nur-ablegen] [arbeitsordner]
  arbeitsordner: Zwischenablage der PNGs (Vorgabe: $XDG_RUNTIME_DIR/osynth-rundgang)
  --nur-ablegen: nicht neu rendern, nur zuschneiden und umwandeln
"""
import io
import os
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from PIL import Image

WURZEL = Path(__file__).resolve().parent.parent
BEISPIELE = WURZEL / "target/release/examples"
ZIEL = WURZEL / "docs/rundgang/bilder"
GRENZE = 300_000

DP2 = ("2259", "1271", "1.7")
HDMI = ("1920", "1080", "1")
SCHARF = ("1920", "1080", "2")
N, D = False, True  # D: mit OSYNTH_BILD_DEMO=1 (Demo „Nachtfahrt“ statt eines fast leeren Projekts)

# Rundgang: id -> (Demo?, Werkzeug, Szene, Fenstergröße oder None für den ganzen Bildschirm)
RUNDGANG = {
    "sidechain": (N, "ansicht", "sidechain-offen", None),
    "bibliothek": (D, "ansicht", "bibliothek", None),
    "bibliothek-ziehen": (D, "ansicht", "bibliothek-ziehen", None),
    "plugin-ordner": (D, "ansicht", "bibliothek-plugins", None),
    "plugin-ablegen": (N, "ansicht", "ablage-neu", None),
    "raster": (D, "ansicht", "raster-demo", None),
    "werkzeugmenue": (N, "ansicht", "werkzeugmenue", None),
    "marquee": (N, "ansicht", "marquee", None),
    "flex": (N, "ansicht", "flex", None),
    "blenden": (N, "ansicht", "blende", None),
    "clips": (N, "ansicht", "clips", None),
    "anschlag": (N, "ansicht", "pianoroll-demo", None),
    "quantisieren": (N, "ansicht", "pianoroll-quantisieren", None),
    "einstellungen-audio": (D, "ansicht", "einstellungen-audio", None),
    "einstellungen-kuerzel": (D, "ansicht", "einstellungen-kuerzel", None),
    "einstellungen-maus": (D, "ansicht", "einstellungen-rechte-maus", None),
    "automation": (N, "ansicht", "automation", None),
    "automation-parameter": (N, "ansicht", "automation-parameter", None),
    "automation-modus": (N, "ansicht", "automation-modus", None),
    "tempo": (N, "ansicht", "tempo", None),
    "tempo-taktart": (N, "ansicht", "tempo-taktart", None),
    "varispeed": (N, "ansicht", "varispeed", None),
    "pitchbend": (D, "ansicht", "regler-demo", None),
    "regler-menue": (N, "ansicht", "regler-menue", None),
    "sustain": (N, "ansicht", "regler-sustain", None),
    "steps": (N, "ansicht", "steps", None),
    "steps-anschlag": (N, "ansicht", "steps-anschlag", None),
    "steps-menue": (N, "ansicht", "steps-menue", None),
    "drummer": (N, "ansicht", "drummer", None),
    "drummer-spielt": (N, "ansicht", "drummer-spielt", None),
    "drummer-kits": (N, "ansicht", "drummer-kitmenue", None),
    "eq-fenster": (D, "eq_bild", "app-fenster", None),
    "eq-dynamik": (N, "eq_bild", "fenster-dynamik", ("980", "604")),
    "eq-kette": (D, "eq_bild", "kette", None),
    "eq-mixer": (D, "eq_bild", "mixer", None),
    "kompressor-zeiger": (D, "komp_bild", "app-fenster", None),
    "kompressor-kurve": (D, "komp_bild", "app-kurve", None),
    "kompressor-sidechain": (D, "komp_bild", "app-sidechain", None),
    "kompressor-nah": (N, "komp_bild", "ausgang", ("960", "628")),
}

M = ("1920", "1080")
EQ = ("980", "604")
KO = ("960", "628")
# Fragen: Name -> (Demo?, Werkzeug, Szene, Größe in Punkten, Ausschnitt (x0, y0, x1, y1) in Punkten oder None)
AUSSCHNITTE = {
    # Arbeitsfluss
    "bib": (D, "ansicht", "bibliothek", M, (60, 90, 960, 720)),
    "bib-ganz": (D, "ansicht", "bibliothek", M, (60, 90, 440, 1075)),
    "bib-ziehen": (D, "ansicht", "bibliothek-ziehen", M, (60, 90, 960, 720)),
    "bib-plugins": (D, "ansicht", "bibliothek-plugins", M, (60, 90, 960, 620)),
    "quant": (N, "ansicht", "pianoroll-quantisieren", M, (900, 725, 1920, 1080)),
    "anschlag-re": (N, "ansicht", "pianoroll", M, (960, 725, 1920, 1080)),
    "anschlag-li": (N, "ansicht", "pianoroll", M, (60, 725, 1020, 1080)),
    "pianoroll": (N, "ansicht", "pianoroll", M, (60, 725, 1920, 1080)),
    "bildlauf": (N, "ansicht", "bildlauf", M, (860, 400, 1920, 670)),
    "leiste-arr": (N, "ansicht", "arrangement", M, (60, 55, 1000, 260)),
    "ablage-neu": (N, "ansicht", "ablage-neu", M, (60, 150, 1400, 600)),
    "spurmenue": (N, "ansicht", "spurmenue", M, (60, 150, 900, 460)),
    "ablage-mixer": (N, "ansicht", "ablage-mixer", M, (60, 680, 1920, 1080)),
    "arr-oben": (N, "ansicht", "arrangement", M, (60, 55, 1920, 690)),
    "arr-cycle": (N, "ansicht", "arrangement", M, (440, 55, 1920, 420)),
    "arr-koepfe": (N, "ansicht", "arrangement", M, (60, 55, 1000, 460)),
    "raster-editor": (D, "ansicht", "raster-demo", M, (60, 725, 1060, 1080)),
    "clips": (N, "ansicht", "clips", M, (440, 120, 1340, 330)),
    "clips-editor": (N, "ansicht", "clips", M, (60, 715, 1920, 1080)),
    "projektmenue": (D, "ansicht", "demo-projekt", M, (60, 40, 960, 520)),
    "eingang-audio": (N, "ansicht", "eingang-audio", M, (60, 440, 700, 1080)),
    "eingang-midi": (N, "ansicht", "eingang-midi", M, (60, 580, 700, 1080)),
    "einst-kuerzel": (D, "ansicht", "einstellungen-kuerzel", M, (620, 280, 1300, 800)),
    "einst-audio": (D, "ansicht", "einstellungen-audio", M, (620, 280, 1300, 800)),
    "einst-maus": (D, "ansicht", "einstellungen-rechte-maus", M, (620, 280, 1300, 800)),
    "sidechain-zu": (N, "ansicht", "sidechain-zu", M, (60, 740, 1100, 960)),
    "sidechain-offen": (N, "ansicht", "sidechain-offen", M, (440, 420, 1100, 920)),
    "mixer-demo": (N, "ansicht", "mixer-demo", M, (60, 680, 1920, 1080)),
    "marquee": (N, "ansicht", "marquee", M, (60, 120, 1500, 400)),
    "werkzeugmenue": (N, "ansicht", "werkzeugmenue", M, (60, 55, 1000, 470)),
    "werkzeugmenue-t": (N, "ansicht", "werkzeugmenue-t", M, (700, 60, 1500, 620)),
    "blende": (N, "ansicht", "blende", M, (440, 130, 1900, 640)),
    "flex-editor": (N, "ansicht", "flex", M, (60, 725, 1920, 1080)),
    "flex-links": (N, "ansicht", "flex-ziehen", M, (60, 725, 1000, 1080)),
    "flex-arr": (N, "ansicht", "flex", M, (440, 120, 1340, 330)),
    # Automation
    "auto": (N, "ansicht", "automation", M, (60, 130, 1100, 640)),
    "auto-alt": (N, "ansicht", "automation-plus-alternative", M, (60, 130, 1100, 640)),
    "auto-breit": (N, "ansicht", "automation", M, (60, 340, 1920, 640)),
    "auto-parameter": (N, "ansicht", "automation-parameter", M, (60, 400, 800, 1080)),
    "auto-modus": (N, "ansicht", "automation-modus", M, (60, 130, 1000, 480)),
    "auto-mixer": (N, "ansicht", "automation-mixer", M, (60, 680, 1500, 1080)),
    "auto-leiste": (N, "ansicht", "automation", M, (60, 55, 1000, 260)),
    # Drummer
    "drummer-links": (N, "ansicht", "drummer", M, (350, 720, 1150, 1000)),
    "drummer-zwei": (N, "ansicht", "drummer-zwei-fills", M, (350, 720, 1150, 1000)),
    "drummer-editor": (N, "ansicht", "drummer", M, (350, 720, 1920, 1000)),
    "drummer-grund": (N, "ansicht", "drummer-grundmuster", M, (60, 100, 700, 560)),
    "drummer-rechts": (N, "ansicht", "drummer", M, (750, 720, 1920, 1000)),
    "drummer-kit": (N, "ansicht", "drummer-kitmenue", M, (350, 110, 1100, 400)),
    "drummer-oben": (N, "ansicht", "drummer", M, (350, 110, 1500, 330)),
    "drummer-spielt": (N, "ansicht", "drummer-spielt", M, (350, 720, 1920, 1080)),
    "drummer-trap": (N, "ansicht", "drummer-trap", M, (350, 720, 1150, 1000)),
    "drummer-leiste": (N, "ansicht", "drummer", M, (60, 100, 700, 560)),
    "drummer-kopf": (N, "ansicht", "drummer-kopfmenue", M, (350, 110, 1100, 470)),
    "drummer-zeile": (N, "ansicht", "drummer-zeilenmenue", M, (350, 400, 1200, 960)),
    # Tempo, Taktart, Varispeed
    "varispeed": (N, "ansicht", "varispeed", M, (1100, 0, 1920, 420)),
    "varispeed-an": (N, "ansicht", "varispeed-an", M, (960, 0, 1920, 300)),
    "tempo": (N, "ansicht", "tempo", M, (60, 55, 1500, 400)),
    "tempo-kopf": (N, "ansicht", "tempo", M, (760, 0, 1920, 330)),
    "tempo-links": (N, "ansicht", "tempo", M, (60, 55, 1100, 330)),
    "tempo-taktart": (N, "ansicht", "tempo-taktart", M, (760, 55, 1500, 400)),
    "tempo-menue": (N, "ansicht", "tempo-menue", M, (760, 55, 1500, 400)),
    "export": (D, "ansicht", "demo-export", M, (700, 380, 1220, 700)),
    # Step-Sequencer
    "steps-editor": (N, "ansicht", "steps", M, (350, 720, 1150, 960)),
    "steps-drei": (N, "ansicht", "steps-drei-regler", M, (350, 720, 1150, 960)),
    "steps-oben": (N, "ansicht", "steps", M, (60, 90, 1400, 330)),
    "steps-menue": (N, "ansicht", "steps-menue", M, (350, 320, 1150, 960)),
    "steps-ziehen": (N, "ansicht", "steps-ziehen", M, (350, 720, 1400, 1080)),
    "steps-lang": (N, "ansicht", "steps-lang", M, (350, 720, 1920, 960)),
    # CC, Pitchbend, Sustain
    "regler-menue": (N, "ansicht", "regler-menue", M, (1000, 720, 1920, 1080)),
    "regler-demo": (D, "ansicht", "regler-demo", M, (60, 725, 1000, 1080)),
    "regler-ende": (N, "ansicht", "regler-pitchbend", M, (800, 725, 1920, 1080)),
    "regler-mod": (N, "ansicht", "regler-modulation", M, (60, 725, 1920, 1080)),
    "regler-skala": (D, "ansicht", "regler-demo", M, (60, 880, 900, 1080)),
    "regler-arr": (D, "ansicht", "regler-demo", M, (700, 300, 1700, 520)),
    "regler-sustain": (N, "ansicht", "regler-sustain", M, (60, 725, 1920, 1080)),
    # Kanal-EQ und Kompressor
    "komp": (N, "komp_bild", "ausgang", KO, None),
    "komp-alt": (N, "komp_bild", "alternative", KO, None),
    "komp-oben": (N, "komp_bild", "ausgang", KO, (0, 0, 960, 330)),
    "komp-sc-rechts": (N, "komp_bild", "sidechain", KO, (620, 60, 960, 628)),
    "komp-rechts": (N, "komp_bild", "ausgang", KO, (540, 60, 960, 628)),
    "komp-wert": (N, "komp_bild", "wert", KO, (0, 270, 640, 628)),
    "komp-meter": (N, "komp_bild", "ausgang", KO, (0, 60, 560, 400)),
    "komp-kurve": (N, "komp_bild", "kurve", KO, None),
    "komp-kurz": (N, "komp_bild", "kurz", ("310", "330"), None),
    "komp-aufdruck": (N, "komp_bild", "ausgang", KO, (0, 0, 480, 200)),
    "eq-mixer": (D, "eq_bild", "mixer", M, (60, 685, 1300, 1080)),
    "eq-inserts": (D, "eq_bild", "mixer", M, (60, 685, 1000, 900)),
    "eq-kette": (D, "eq_bild", "kette", M, (60, 760, 1320, 1080)),
    "eq-band": (N, "eq_bild", "fenster-band", EQ, None),
    "eq-fenster": (N, "eq_bild", "fenster", EQ, None),
    "eq-leer": (N, "eq_bild", "fenster-leer", EQ, None),
    "eq-dynamik": (N, "eq_bild", "fenster-dynamik", EQ, None),
    "eq-app": (D, "eq_bild", "app-fenster", M, (450, 225, 1470, 850)),
}
# Messkurven, die eine Frage belegen (unverändert übernommen, nur umgewandelt)
MESSBILDER = {"eq-dynamik-kennlinie": WURZEL / "docs/messungen/geraete/eq/dynamik_kennlinie.png"}


def quelle(arbeit: Path, demo: bool, werkzeug: str, szene: str, b: str, h: str, ppp: str) -> Path:
    # ein Ordner je Skalierung: Die Szenen legen dort Projekt und Bibliothek ab, benannt nur nach
    # Szene und Größe; zwei Läufe derselben Szene kämen sich sonst in die Quere
    return arbeit / ("demo" if demo else "normal") / werkzeug / f"x{ppp}" / f"{szene}-{b}x{h}@{ppp}.png"


def rendern(arbeit: Path, auftrag) -> str:
    demo, werkzeug, szene, b, h, ppp = auftrag
    ziel = quelle(arbeit, *auftrag)
    ziel.parent.mkdir(parents=True, exist_ok=True)
    # eigener Demo-Ordner je Lauf: sonst teilen sich parallele Läufe Ordner und Sperre
    demo_ordner = arbeit / "demo-ordner" / f"{'d' if demo else 'n'}-{werkzeug}-{szene}-{b}-{ppp}"
    demo_ordner.mkdir(parents=True, exist_ok=True)
    env = dict(os.environ, OSYNTH_DEMO_ORDNER=str(demo_ordner))
    env.pop("OSYNTH_BILD_DEMO", None)
    if demo:
        env["OSYNTH_BILD_DEMO"] = "1"
    r = subprocess.run([str(BEISPIELE / werkzeug), str(ziel.parent), b, h, ppp, szene], cwd=arbeit, env=env, capture_output=True, timeout=300)
    return "" if r.returncode == 0 and ziel.exists() else f"{werkzeug} {szene} {b}x{h}@{ppp}: Fehler {r.returncode}\n{r.stderr.decode(errors='replace')[-600:]}"


def webp(bild: Image.Image, ziel: Path) -> None:
    """Verlustfrei, wenn es unter die Grenze passt, sonst die beste Qualität, die passt."""
    bild = bild.convert("RGB")
    while True:
        puffer = io.BytesIO()
        bild.save(puffer, "WEBP", lossless=True, method=6)
        if puffer.tell() > GRENZE:
            for q in (95, 92, 88, 84, 80, 75, 70):
                puffer = io.BytesIO()
                bild.save(puffer, "WEBP", quality=q, method=6)
                if puffer.tell() <= GRENZE:
                    break
        if puffer.tell() <= GRENZE:
            break
        bild = bild.resize((int(bild.width * 0.9), int(bild.height * 0.9)), Image.LANCZOS)
    ziel.parent.mkdir(parents=True, exist_ok=True)
    ziel.write_bytes(puffer.getvalue())


def main() -> None:
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    arbeit = Path(args[0]) if args else Path(os.environ.get("XDG_RUNTIME_DIR", "/tmp")) / "osynth-rundgang"
    arbeit.mkdir(parents=True, exist_ok=True)
    auftraege = set()
    for demo, werkzeug, szene, fenster in RUNDGANG.values():
        if fenster:
            auftraege |= {(demo, werkzeug, szene, *fenster, "1.7"), (demo, werkzeug, szene, *fenster, "1")}
        else:
            auftraege |= {(demo, werkzeug, szene, *DP2), (demo, werkzeug, szene, *HDMI)}
    for demo, werkzeug, szene, groesse, _ in AUSSCHNITTE.values():
        auftraege.add((demo, werkzeug, szene, *groesse, "2"))
    if "--nur-ablegen" not in sys.argv:
        with ThreadPoolExecutor(5) as pool:
            fehler = [f for f in pool.map(lambda a: rendern(arbeit, a), sorted(auftraege)) if f]
        if fehler:
            sys.exit("\n".join(fehler))
    for name, (demo, werkzeug, szene, fenster) in RUNDGANG.items():
        for kurz, (b, h, ppp) in (("dp2", (*fenster, "1.7") if fenster else DP2), ("hdmi", (*fenster, "1") if fenster else HDMI)):
            webp(Image.open(quelle(arbeit, demo, werkzeug, szene, b, h, ppp)), ZIEL / "rundgang" / f"{name}-{kurz}.webp")
    for name, (demo, werkzeug, szene, groesse, r) in AUSSCHNITTE.items():
        bild = Image.open(quelle(arbeit, demo, werkzeug, szene, *groesse, "2"))
        if r:
            bild = bild.crop(tuple(v * 2 for v in r))
        webp(bild, ZIEL / "fragen" / f"{name}.webp")
    for name, pfad in MESSBILDER.items():
        webp(Image.open(pfad), ZIEL / "fragen" / f"{name}.webp")
    dateien = sorted(ZIEL.rglob("*.webp"))
    print(f"{len(dateien)} Bilder, größtes {max(d.stat().st_size for d in dateien) // 1000} kB, zusammen {sum(d.stat().st_size for d in dateien) // 1000} kB")


if __name__ == "__main__":
    main()
