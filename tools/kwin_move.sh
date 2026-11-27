#!/usr/bin/env bash
# Verschiebt das erste Fenster, dessen Titel <muster> enthält, auf Monitor <ausgabe>
# und setzt es dort an Position (x,y) relativ zur Monitorecke (logische Pixel).
# Aufruf: [FULLSCREEN=1] kwin_move.sh <muster> <ausgabe> [x] [y]
set -euo pipefail
pat="$1"; out="$2"; dx="${3:-40}"; dy="${4:-40}"; fs="${FULLSCREEN:-0}"
js=$(mktemp --suffix=.js)
cat > "$js" <<JS
const outs = workspace.screens;
let target = null;
for (const o of outs) { if (o.name === "$out") target = o; }
for (const w of workspace.windowList()) {
  if (target && w.caption.indexOf("$pat") >= 0) {
    const g = target.geometry;
    const f = w.frameGeometry;
    if ($fs) { w.fullScreen = false; }
    workspace.sendClientToScreen(w, target);
    w.frameGeometry = {x: g.x + $dx, y: g.y + $dy, width: f.width, height: f.height};
    if ($fs) { w.fullScreen = true; }
    workspace.activeWindow = w;
    print("moved " + w.caption + " to " + target.name + " " + JSON.stringify(w.frameGeometry) + " x11=" + (w.x11DesktopIds !== undefined) + " fullscreen=" + w.fullScreen + " output=" + w.output.name);
    break;
  }
}
JS
id=$(qdbus6 org.kde.KWin /Scripting org.kde.kwin.Scripting.loadScript "$js" "mv$$")
qdbus6 org.kde.KWin "/Scripting/Script$id" org.kde.kwin.Script.run >/dev/null
sleep 0.3
qdbus6 org.kde.KWin "/Scripting/Script$id" org.kde.kwin.Script.stop >/dev/null || true
qdbus6 org.kde.KWin /Scripting org.kde.kwin.Scripting.unloadScript "mv$$" >/dev/null || true
rm -f "$js"
journalctl --user -n 20 --no-pager -o cat 2>/dev/null | grep -E "^(js: )?moved" | tail -1 || true
