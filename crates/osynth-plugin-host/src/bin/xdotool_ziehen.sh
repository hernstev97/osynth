# An einem Regler im Plugin-Fenster ziehen (XWayland, xdotool über XTest).
# $1 = Fenstertitel, $2 = Weg nach oben in Pixel (Standard 60), $3/$4 = Stelle in % der Breite/Höhe
t="$1"; dy="${2:-60}"; px="${3:-${OSYNTH_KNOPF_X:-30}}"; py="${4:-${OSYNTH_KNOPF_Y:-55}}"
w=$(xdotool search --name "$t" | head -1)
[ -z "$w" ] && { echo "Fenster '$t' nicht gefunden"; exit 1; }
eval "$(xdotool getwindowgeometry --shell "$w")"
x=$((WIDTH * px / 100)); y=$((HEIGHT * py / 100))
xdotool mousemove --window "$w" "$x" "$y" sleep 0.2 mousedown 1 sleep 0.1
i=0; while [ $i -lt 10 ]; do xdotool mousemove_relative -- 0 "-$((dy / 10))" sleep 0.03; i=$((i+1)); done
xdotool mouseup 1
echo "gezogen in Fenster $w (${WIDTH}x${HEIGHT}) bei $x,$y um $dy px"
