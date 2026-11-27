#!/usr/bin/env bash
# Messreihe Plugin-Trennung: Puffer 64/128/256, mit und ohne CPU-Tiefschlaf-Sperre (PM QoS).
# Ergebnisse als JSON nach docs/messungen/plugins/. Aufruf aus dem Repo-Wurzelordner.
set -euo pipefail
bin=./target/release/osynth-engine-probe
out=docs/messungen/plugins
mkdir -p "$out"
secs="${SECS:-15}"
for q in 64 128 256; do
  for qos in aus 20; do
    qarg=(); [ "$qos" != aus ] && qarg=(--pm-qos "$qos")
    for cfg in "serum,dragonfly" "echo" "echo:50,echo:50,echo:50,echo:50,echo:50,echo:50,echo:50,echo:50"; do
      name="$(echo "$cfg" | sed 's/echo:50,.*/8xecho50/; s/,/+/g')"
      PIPEWIRE_LATENCY=$q/48000 pw-jack "$bin" run --plugins "$cfg" --secs "$secs" "${qarg[@]}" \
        --report "$out/q${q}-qos${qos}-${name}.json" > /dev/null 2>&1
      echo "fertig: q=$q qos=$qos $name"
    done
  done
done
