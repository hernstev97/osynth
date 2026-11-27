#!/usr/bin/env bash
# Schließt das erste Fenster, dessen Titel <muster> enthält, wie der Nutzer (X-Knopf):
# KWin schickt X11-Programmen dabei WM_DELETE_WINDOW.
# Aufruf: kwin_close.sh <muster>
set -euo pipefail
pat="$1"
js=$(mktemp --suffix=.js)
cat > "$js" <<JS
for (const w of workspace.windowList()) {
  if (w.caption.indexOf("$pat") >= 0) { w.closeWindow(); print("closed " + w.caption); break; }
}
JS
id=$(qdbus6 org.kde.KWin /Scripting org.kde.kwin.Scripting.loadScript "$js" "cl$$")
qdbus6 org.kde.KWin "/Scripting/Script$id" org.kde.kwin.Script.run >/dev/null
sleep 0.3
qdbus6 org.kde.KWin "/Scripting/Script$id" org.kde.kwin.Script.stop >/dev/null || true
qdbus6 org.kde.KWin /Scripting org.kde.kwin.Scripting.unloadScript "cl$$" >/dev/null || true
rm -f "$js"
