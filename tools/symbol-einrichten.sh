#!/usr/bin/env bash
# Richtet das OSYNTH-Symbol für den Start aus dem Repo ein (target/release/osynth), damit
# Plasma das Fenster (Wayland app_id „osynth“) dem Symbol zuordnet und es in der Taskleiste
# zeigt. Legt nur zwei Dateien im eigenen Home an:
#   ~/.local/share/applications/osynth.desktop
#   ~/.local/share/icons/hicolor/scalable/apps/osynth-logo.svg
# und lässt Plasma seinen Menü-Zwischenspeicher neu lesen (kbuildsycoca6, nur Benutzerdaten).
set -euo pipefail
repo="$(cd "$(dirname "$0")/.." && pwd)"
apps="$HOME/.local/share/applications"
icons="$HOME/.local/share/icons/hicolor/scalable/apps"
mkdir -p "$apps" "$icons"
# Symbolname „osynth-logo“: KWin hält einmal geladene Symbole für die Laufzeit fest; ein
# früher eingerichtetes „osynth“ (alte Fassung des Logos) bliebe sonst bis zum nächsten
# Anmelden in der Titelleiste stehen.
install -m644 "$repo/packaging/arch/osynth.svg" "$icons/osynth-logo.svg"
# alte Fassung aus einem früheren Lauf dieses Skripts entfernen
rm -f "$icons/osynth.svg"
# Desktop-Datei heißt wie die app_id (osynth), sonst ordnet Plasma das Fenster nicht zu.
cat > "$apps/osynth.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=OSYNTH
GenericName=Digital Audio Workstation
Comment=Eigene DAW (Entwicklungsstand aus $repo)
Exec=$repo/target/release/osynth %F
Icon=osynth-logo
Terminal=false
Categories=AudioVideo;Audio;Midi;Sequencer;
StartupWMClass=osynth
Keywords=DAW;Audio;MIDI;Musik;
DESKTOP
command -v update-desktop-database >/dev/null && update-desktop-database "$apps" 2>/dev/null || true
command -v kbuildsycoca6 >/dev/null && kbuildsycoca6 --noincremental >/dev/null 2>&1 || true
echo "eingerichtet: $apps/osynth.desktop, $icons/osynth-logo.svg"
