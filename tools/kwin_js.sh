#!/usr/bin/env bash
# Führt ein KWin-Skript aus und gibt dessen Zeilen mit print("OSY: …") aus.
# Aufruf: kwin_js.sh '<javascript>'
set -euo pipefail
js=$(mktemp --suffix=.js)
printf '%s\n' "$1" > "$js"
name="js$$"
seit=$(date +"%Y-%m-%d %H:%M:%S")
id=$(qdbus6 org.kde.KWin /Scripting org.kde.kwin.Scripting.loadScript "$js" "$name")
qdbus6 org.kde.KWin "/Scripting/Script$id" org.kde.kwin.Script.run >/dev/null
sleep 0.3
qdbus6 org.kde.KWin "/Scripting/Script$id" org.kde.kwin.Script.stop >/dev/null || true
qdbus6 org.kde.KWin /Scripting org.kde.kwin.Scripting.unloadScript "$name" >/dev/null || true
rm -f "$js"
journalctl --user --since "$seit" --no-pager -o cat 2>/dev/null | grep -o "OSY: .*" || true
