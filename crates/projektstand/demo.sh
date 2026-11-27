#!/usr/bin/env bash
# Führt das Versionierungs-Szenario vor. Alles landet in target/projektstand-demo
# (wird bei jedem Lauf neu angelegt), sonst wird nichts verändert.
set -euo pipefail
cd "$(dirname "$0")/../.."

cargo build -q -p projektstand
ps=target/debug/projektstand
demo=target/projektstand-demo

"$ps" demo "$demo"

zeige() {
    echo
    echo "\$ projektstand $*"
    "$ps" "$@" || echo "(Rückgabewert $?)"
}

echo
echo "━━━ 10. Dasselbe Projekt über die Kommandozeile ━━━"
zeige status "$demo/Nachtfahrt"
zeige verlauf "$demo/Nachtfahrt"
zeige vergleichen "$demo/Nachtfahrt" 1 4
zeige spur-suchen "$demo/Nachtfahrt" Pad
zeige pruefen "$demo/Nachtfahrt"
zeige sichern "$demo/Nachtfahrt" "$demo/Sicherungsplatte"
zeige sichern "$demo/Nachtfahrt" /run/media/nicht-angeschlossen
