#!/usr/bin/env python3
"""Eine Messreihe laufen lassen und beim ersten gescheiterten Fall abbrechen.

`osynth-messplatz reihe` verwirft nach einem Fehler den geladen gehaltenen Kandidaten und öffnet
ihn beim nächsten Fall neu. Bei Plugins über yabridge ist jeder Start ein Wine-Prozess und eine
Meldung auf dem Bildschirm. Dieser Aufruf beendet die Reihe deshalb, sobald die erste
Fehlerzeile erscheint, bevor ein zweiter Prozess startet.

    python3 tools/messplatz/reihe_wachhund.py <reihe.json> [--log <datei>]
"""
import os
import signal
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
BIN = ROOT / "target/release/osynth-messplatz"


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    reihe = sys.argv[1]
    log = sys.argv[sys.argv.index("--log") + 1] if "--log" in sys.argv else None
    umgebung = dict(os.environ, DBUS_SESSION_BUS_ADDRESS="unix:path=/nonexistent/x")
    p = subprocess.Popen(["nice", "-n", "19", str(BIN), "reihe", reihe], stderr=subprocess.PIPE, text=True, env=umgebung, start_new_session=True)
    protokoll = open(log, "w") if log else None
    abgebrochen = False
    for zeile in p.stderr:
        sys.stderr.write(zeile)
        if protokoll:
            protokoll.write(zeile)
            protokoll.flush()
        if "Fehler" in zeile:
            # die ganze Prozessgruppe sofort beenden (auch einen gerade startenden Plugin-Prozess)
            os.killpg(p.pid, signal.SIGKILL)
            abgebrochen = True
            break
    p.wait()
    if abgebrochen:
        sys.exit("Abgebrochen nach dem ersten Fehler.")
    sys.exit(p.returncode)


if __name__ == "__main__":
    main()
