#!/usr/bin/env bash
# Legt die Python-Umgebung der Gegenprobe an (tools/messplatz-gegenprobe/.venv) und installiert
# numpy und scipy in den Versionen aus requirements.txt. Darf beliebig oft laufen.
#
# Die Umgebung nimmt das Python 3.14 des Systems, nicht ein von uv verwaltetes: uv würde sonst
# irgendein vorhandenes Python greifen, und die Ergebnisse sollen auf jedem Rechner mit denselben
# Versionen entstehen.
set -euo pipefail
cd "$(dirname "$0")"
python_version=3.14
passt() {
  [ -x .venv/bin/python ] &&
    [ "$(.venv/bin/python -c 'import sys; print("%d.%d" % sys.version_info[:2])')" = "$python_version" ]
}
if ! passt; then
  uv venv --quiet --clear --python "$python_version" --python-preference only-system .venv
fi
uv pip install --quiet --python .venv/bin/python -r requirements.txt
.venv/bin/python - <<'PY'
import sys, numpy, scipy
print(f"Gegenprobe eingerichtet: Python {sys.version.split()[0]}, numpy {numpy.__version__}, scipy {scipy.__version__}")
PY
