#!/usr/bin/env bash
# Aktiviert (holt nach vorn) das erste Fenster, dessen Titel <muster> enthält, wie ein Klick.
# Aufruf: kwin_aktivieren.sh <muster>
d=$(dirname "$0")
"$d/kwin_js.sh" "for (const w of workspace.windowList()) if (w.caption.indexOf(\"$1\") >= 0) { workspace.activeWindow = w; print(\"OSY: aktiv \" + w.caption); break; }"
