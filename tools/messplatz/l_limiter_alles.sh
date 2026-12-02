#!/bin/sh
# Paket L (OSY-60): eigenen Limiter mit beiden Reihen messen und alle Tabellen neu erzeugen.
# Die Referenz des Originals liegt im Repo und wird nicht neu gemessen (kein Plugin wird geladen).
#   tools/messplatz/l_limiter_alles.sh [--nur-auswerten]
# Voraussetzung: target/release/osynth-messplatz und das Beispiel limiter_anzeige sind gebaut.
set -e
cd "$(dirname "$0")/../.."
Z=target/messplatz/l-limiter
D=docs/messungen/messplatz/l-limiter
mkdir -p "$Z" "$D/eigen" "$D/eigen2"
python3 tools/messplatz/reihe_l_limiter.py --kandidat eigen --aus "$Z/eigen" > "$Z/reihe-eigen.json"
python3 tools/messplatz/reihe_l_limiter2.py --kandidat eigen --aus "$Z/eigen2" > "$Z/reihe-eigen2.json"
if [ "$1" != "--nur-auswerten" ]; then
    rm -rf "$Z/eigen" "$Z/eigen2"
    nice -n 19 target/release/osynth-messplatz reihe "$Z/reihe-eigen.json" > "$Z/eigen.log" 2>&1
    nice -n 19 target/release/osynth-messplatz reihe "$Z/reihe-eigen2.json" > "$Z/eigen2.log" 2>&1
fi
tail -n 1 "$Z/eigen.log"
tail -n 1 "$Z/eigen2.log"
rm -rf "$Z/eigen-kurz"
# erste Reihe
mkdir -p "$Z/eigen-kurz"
python3 tools/messplatz/l_limiter_referenz.py "$Z/eigen" limiter "$Z/eigen-kurz" > /dev/null
cp "$Z/eigen-kurz/zusammenfassung.json" "$D/eigen/"
python3 tools/messplatz/l_limiter_verlaeufe.py "$Z/eigen" limiter > "$D/eigen/verlaeufe.json"
python3 tools/messplatz/l_limiter_bericht.py "$D/referenz" "$D/eigen" > "$D/tabellen.md"
# zweite Reihe
python3 tools/messplatz/l_limiter_bericht2.py zusammenfassen "$Z/eigen2" limiter "$D/eigen2/zusammenfassung.json"
# Anzeige des Limiters zu den Lautheitsfällen (dieselben Testsignale, dieselben Einstellungen)
python3 - "$Z" "$D" <<'PY'
import json, subprocess, sys
z, d = sys.argv[1], sys.argv[2]
reihe = json.load(open(f"{z}/reihe-eigen2.json"))
aus = {}
for fall in reihe["faelle"]:
    if fall["messung"]["art"] != "lautheit":
        continue
    args = [f"{s['p']}={s['text']}" for s in fall["einstellung"]["limiter"]]
    r = subprocess.run(["target/release/examples/limiter_anzeige", f"{z}/eigen2/{fall['name']}/limiter/stimulus.wav"] + args, capture_output=True, text=True, check=True)
    aus[fall["name"]] = json.loads(r.stdout)
json.dump(aus, open(f"{d}/eigen2/anzeige.json", "w"), indent=1)
PY
python3 tools/messplatz/l_limiter_bericht2.py tabellen "$D/referenz2/zusammenfassung.json" "$D/eigen2/zusammenfassung.json" "$D/eigen2/anzeige.json" > "$D/tabellen2.md"
echo fertig
