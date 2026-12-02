# Eigene Bilder der Vorbilder, ohne dass ein Fenster erscheint

Stand: 02.12.2026, Auftrag 0291, Unterpaket D. Ergänzung zu [aussehen-eq.md](aussehen-eq.md), [aussehen-limiter.md](aussehen-limiter.md) und [aussehen-multiband.md](aussehen-multiband.md).

Eigene Aufnahmen der laufenden Plugins würden die offenen Punkte der drei Beschreibungen klären (Zustand „überfahren“, Farben der Bänder ab Nummer 5, senkrechte Aufteilung des EQ-Displays in anderen Fenstergrößen). Die Plugins zeichnen über X11. Auf diesem Rechner gibt es einen Weg, ein X11-Fenster zu öffnen und abzubilden, ohne dass es auf Stevens Bildschirm erscheint. Ich habe ihn mit einem harmlosen Fenster geprüft. **Die Plugins selbst habe ich nicht geladen.**

## Der Weg

`kwin_wayland --virtual` startet einen zweiten, verschachtelten KWin, der in einen Bildspeicher zeichnet statt auf einen Monitor. Er bekommt

- einen eigenen Laufzeitordner (`XDG_RUNTIME_DIR`), also einen eigenen Wayland-Socket; den Socket der echten Sitzung (`wayland-1`) und deren PipeWire-Socket sieht das Programm nicht,
- ein eigenes X11-Display über sein eigenes Xwayland (im Test `:2`; die echte Sitzung hat `:0` und `:1`),
- einen eigenen D-Bus über `dbus-run-session`,
- eigene Ordner für Konfiguration, Cache und Daten, damit Stevens KWin-Einstellungen unberührt bleiben,
- eine leere Umgebung (`env -i`): weder `WAYLAND_DISPLAY` noch `DISPLAY` noch die D-Bus-Adresse der echten Sitzung werden vererbt.

Abgebildet wird je X11-Fenster mit `import -window` (ImageMagick). `Xvfb` fehlt auf dem Rechner und wird nicht gebraucht, `grim` passt nicht zu KWin.

## Skript

Nicht im Repo als Datei, damit es niemand versehentlich im falschen Zusammenhang startet; hier zum Herauskopieren.

```bash
#!/bin/bash
# Führt ein Programm in einer verschachtelten, unsichtbaren Wayland-Sitzung aus und legt
# Bilder seiner Fenster ab. Auf dem echten Bildschirm erscheint nichts: Das Programm kennt
# nur den eigenen Laufzeitordner, den eigenen Wayland-Socket, das eigene X11-Display und
# den eigenen D-Bus.
#
# Aufruf: unsichtbar.sh AUSGABEORDNER SEKUNDEN PROGRAMM [ARGUMENTE…]
set -u
AUS="$1"; WARTEN="$2"; shift 2
mkdir -p "$AUS"
LAUF="$(mktemp -d "${TMPDIR:-/tmp}/osynth-unsichtbar.XXXXXX")"
chmod 700 "$LAUF"
mkdir -p "$LAUF/config" "$LAUF/cache" "$LAUF/data"

# Innerer Teil: läuft als Sitzung des verschachtelten KWin
cat > "$LAUF/sitzung.sh" <<'INNEN'
#!/bin/bash
AUS="$1"; WARTEN="$2"; BEFEHL="$3"
{
  echo "WAYLAND_DISPLAY=$WAYLAND_DISPLAY"
  echo "DISPLAY=${DISPLAY:-}"
  echo "XDG_RUNTIME_DIR=$XDG_RUNTIME_DIR"
  echo "DBUS_SESSION_BUS_ADDRESS=$DBUS_SESSION_BUS_ADDRESS"
  echo "XAUTHORITY=${XAUTHORITY:-}"
} > "$AUS/umgebung.txt"
bash "$BEFEHL" > "$AUS/programm.log" 2>&1 &
PID=$!
sleep "$WARTEN"
# Fenster des X11-Displays einzeln abbilden (Plugin-Fenster sind X11-Fenster)
n=0
for id in $(xdotool search --onlyvisible --name '.*' 2>/dev/null); do
  n=$((n+1))
  { echo "fenster-$n id=$id"; xdotool getwindowname "$id"; xdotool getwindowgeometry "$id"; } >> "$AUS/fenster.txt" 2>&1
  import -window "$id" "png:$AUS/fenster-$n.png" 2>>"$AUS/aufnahme.log" || true
done
kill "$PID" 2>/dev/null
wait "$PID" 2>/dev/null
# Den verschachtelten KWin beenden. Nur wenn der Elternprozess wirklich der eigene,
# virtuelle KWin ist (nie den der echten Sitzung).
if tr '\0' ' ' < "/proc/$PPID/cmdline" | grep -q -- '--virtual .*--socket osynth-vorlage'; then
  kill -TERM "$PPID"
fi
INNEN
chmod +x "$LAUF/sitzung.sh"
# Befehl mit sauberer Quotierung in eine Datei legen
{ printf 'exec'; printf ' %q' "$@"; printf '\n'; } > "$LAUF/befehl.sh"

# Leere Umgebung: weder WAYLAND_DISPLAY noch DISPLAY noch der D-Bus der echten Sitzung
timeout --signal=TERM --kill-after=5 $((WARTEN + 40)) \
env -i HOME="$HOME" PATH="$PATH" LANG=C.UTF-8 \
    XDG_RUNTIME_DIR="$LAUF" XDG_CONFIG_HOME="$LAUF/config" XDG_CACHE_HOME="$LAUF/cache" XDG_DATA_HOME="$LAUF/data" \
    QT_QPA_PLATFORM=xcb ${UNSICHTBAR_ENV:-} \
  dbus-run-session -- \
  kwin_wayland --virtual --width "${BREITE:-1600}" --height "${HOEHE:-1100}" --socket osynth-vorlage \
      --xwayland --no-lockscreen --no-global-shortcuts --no-kactivities \
      --exit-with-session "$LAUF/sitzung.sh $AUS $WARTEN $LAUF/befehl.sh" > "$AUS/kwin.log" 2>&1
rm -rf "$LAUF"
ls "$AUS"/fenster-*.png > /dev/null 2>&1
```

## Aufruf

```bash
# TMPDIR muss kurz sein: Der Pfad des Wayland-Sockets darf höchstens 108 Zeichen haben.
mkdir -p ~/.cache/osynth-vorlagen/lauf
TMPDIR=~/.cache/osynth-vorlagen/lauf BREITE=1600 HOEHE=1100 \
  ./unsichtbar.sh ~/.cache/osynth-vorlagen/eq/eigen 20 PROGRAMM ARGUMENTE…
```

Das Skript wartet die angegebenen Sekunden, bildet dann alle sichtbaren X11-Fenster ab (`fenster-N.png`, dazu Name und Größe in `fenster.txt`), beendet das Programm und den verschachtelten KWin und räumt den Laufzeitordner auf. `umgebung.txt` hält fest, welche Sockets das Programm gesehen hat. Weitere Umgebungsvariablen für das Programm gehen über `UNSICHTBAR_ENV="NAME=wert …"`.

## Was geprüft ist

Testlauf am 02.12.2026 mit `glxgears -geometry 500x300` (ein reines X11-Fenster ohne Ton):

- Das Bild des Fensters kam an (500 × 300 Pixel, Inhalt richtig).
- `umgebung.txt`: `WAYLAND_DISPLAY=osynth-vorlage`, `DISPLAY=:2`, `XDG_RUNTIME_DIR` im eigenen Ordner, eigene D-Bus-Adresse.
- Der Inhalt von `/run/user/1000` war vorher und nachher gleich; in `/tmp/.X11-unix` blieben nach dem Lauf nur `X0` und `X1`.
- Nach dem Lauf lief nur noch der KWin der echten Sitzung; kein Xwayland und kein Testprogramm blieb zurück.
- Laufzeit 5 Sekunden bei 4 Sekunden Wartezeit, Rückgabewert 0.

Das Skript beendet den verschachtelten KWin nur, wenn die Befehlszeile seines Elternprozesses `--virtual` und `--socket osynth-vorlage` enthält. Den KWin der echten Sitzung kann es so nicht treffen.

## Was nicht geprüft ist

- **Wine und yabridge.** Kein Lauf mit einem Windows-Plugin. Wine hält je Präfix einen gemeinsamen `wineserver`. Hat Steven gerade ein Plugin aus demselben Präfix offen, hängt sich ein neuer Lauf an dessen `wineserver`. Die Fenster des neuen Prozesses sollten trotzdem auf dem eigenen Display landen, weil jeder Wine-Prozess sein `DISPLAY` selbst liest; sicher ist das erst nach einem Versuch. Der vorsichtige Weg: die Aufnahmen laufen lassen, wenn in Stevens Sitzung kein yabridge-Plugin geladen ist.
- **Welches Programm das Plugin lädt und sein Fenster öffnet.** Das Skript nimmt ein beliebiges Programm. Für die Vorbilder braucht es einen Aufruf, der den Plugin-Worker startet und das Editorfenster zeigt, ohne die Engine an einen Ausgang zu hängen. Ob `osynth-messplatz` das Editorfenster öffnen kann, habe ich nicht nachgesehen; das gehört zum Paket M oder zum Auftraggeber.
- **Ton.** Im eigenen Laufzeitordner gibt es keinen PipeWire-Socket, ein Programm kann dort nichts hörbar ausgeben. Ein Programm, das einen Audio-Server verlangt, startet dann vielleicht nicht.
- **Maus.** Für die Zustände „überfahren“, „gewählt“ und „gezogen“ muss die Maus im verschachtelten Display bewegt werden (`xdotool mousemove`, `xdotool click` im inneren Teil des Skripts vor dem Abbilden). Ob KWin die künstlichen Eingaben an Xwayland ohne Rückfrage durchlässt, ist nicht geprüft.
- **Doppelte Auflösung.** Der verschachtelte KWin läuft mit Skalierung 1, die Bilder sind also einfach aufgelöst. `kwin_wayland --scale 2` oder die DPI-Einstellung des Wine-Präfixes würden das ändern; beides ist nicht geprüft, und am Präfix soll nichts verstellt werden.
- **Wayland-Fenster.** `import` bildet nur X11-Fenster ab. Für Fenster von OSYNTH selbst (reines Wayland) bräuchte es die Bildschirmfoto-Schnittstelle von KWin; das ist nicht gebaut.

## Wohin mit den Bildern

Nach `~/.cache/osynth-vorlagen/<eq|limiter|multiband>/eigen/`, mit Eintrag in der `quellen.md` des Ordners. Nicht ins Repo.
