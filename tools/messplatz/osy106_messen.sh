#!/bin/sh
# OSY-106: Clipper (OSY-108), Transient-Shaper (OSY-109) und Dreiband-Kompressor „Überdreht“
# (OSY-110) am Messplatz messen. Offline und stumm, nur eigene Geräte: Kein fremdes Plugin wird
# geladen. Gedrosselt (nice 19, I/O im Leerlauf), eine Messung nach der anderen.
#
#   tools/messplatz/osy106_messen.sh
#
# Voraussetzung: target/release/osynth-messplatz ist gebaut
#   (OSYNTH_THIRD_PARTY=… cargo build --release -p osynth-messplatz).
# Ergebnis: docs/messungen/messplatz/osy-106/<messung>/ (bericht.md, daten.json, Kurven als SVG).
# Die Zusammenfassung steht in docs/messungen/messplatz/osy-106/bericht.md.
set -e
cd "$(dirname "$0")/../.."
D=docs/messungen/messplatz/osy-106
M="nice -n 19 ionice -c3 target/release/osynth-messplatz"
mkdir -p "$D"

# messen <art> <name> <kandidat> [Optionen …]
messen() {
    art=$1
    name=$2
    kandidat=$3
    shift 3
    rm -rf "${D:?}/$name"
    $M messen "$art" --kandidat "$kandidat" --aus "$D/$name" "$@" > /dev/null
    echo "$name"
}

# Alte Ordner mit anderem Namen entfernen (frühere Fassung dieser Reihe)
rm -rf "$D/transient-harm-voll" "$D/aufab-harm" "$D/aufab-harm-zeit-10"

# leistung <name> <kandidat> [Optionen …]
leistung() {
    name=$1
    kandidat=$2
    shift 2
    rm -rf "${D:?}/$name"
    $M leistung --kandidat "$kandidat" --aus "$D/$name" "$@" > /dev/null
    echo "$name"
}

# ---------------------------------------------------------------- Clipper (OSY-108)
C=eigen:clipper
# Kennlinie: Decke −12 dB, damit ein Ton bis 0 dBFS weit in die Decke reicht
for form in "hart:0 %" "weich50:50 %" "weich100:100 %"; do
    n=${form%%:*}
    w=${form#*:}
    messen kennlinie "clipper-kennlinie-$n" $C --setze 'Überabtastung=Aus' --setze 'Decke=-12 dB' --setze "Weichheit=$w" \
        --von -40 --bis 0 --schritt 1 --einschwingen 0.2
done
messen kennlinie clipper-kennlinie-hart-4x $C --setze 'Überabtastung=4×' --setze 'Decke=-12 dB' --von -40 --bis 0 --schritt 1 --einschwingen 0.2
# Obertöne und Aliasing: 12 dB in die Decke geschoben, je Stufe der Überabtastung
for u in Aus 2× 4× 8× 16× 32×; do
    n=$(echo "$u" | sed 's/×/x/; s/Aus/aus/')
    messen harmonische "clipper-harm-$n" $C --setze "Überabtastung=$u" --setze 'Eingang=12 dB' --frequenzen 100,1000,5000 --pegel 0
done
messen harmonische clipper-harm-4x-weich $C --setze 'Überabtastung=4×' --setze 'Eingang=12 dB' --setze 'Weichheit=100 %' --frequenzen 100,1000,5000 --pegel 0
# Aliasing über die Frequenz
for u in Aus 4× 16×; do
    n=$(echo "$u" | sed 's/×/x/; s/Aus/aus/')
    messen aliasprofil "clipper-alias-$n" $C --setze "Überabtastung=$u" --setze 'Eingang=12 dB' --pegel 0
done
# Latenz und Neutralität unter der Decke, je Stufe
for u in Aus 2× 4× 8× 16× 32×; do
    n=$(echo "$u" | sed 's/×/x/; s/Aus/aus/')
    messen frequenzgang "clipper-neutral-$n" $C --setze "Überabtastung=$u" --neutral --laenge 1
done
# Decke und wahre Spitze an Programm-Material: 12 dB in die Decke bei −1 dBFS
messen spitzen clipper-spitzen-aus $C --setze 'Überabtastung=Aus' --setze 'Eingang=12 dB' --setze 'Decke=-1 dB' --quelle programm --dauer 20 --deckel -1
messen spitzen clipper-spitzen-4x $C --setze 'Überabtastung=4×' --setze 'Eingang=12 dB' --setze 'Decke=-1 dB' --quelle programm --dauer 20 --deckel -1
# Lautheit desselben Materials: Was kostet die Wachstufe (mit Überabtastung) an Pegel?
messen lautheit clipper-lautheit-aus $C --setze 'Überabtastung=Aus' --setze 'Eingang=12 dB' --setze 'Decke=-1 dB' --quelle programm --dauer 20
messen lautheit clipper-lautheit-4x $C --setze 'Überabtastung=4×' --setze 'Eingang=12 dB' --setze 'Decke=-1 dB' --quelle programm --dauer 20
for u in Aus 4× 32×; do
    n=$(echo "$u" | sed 's/×/x/; s/Aus/aus/')
    leistung "clipper-cpu-$n" $C --setze "Überabtastung=$u" --setze 'Eingang=12 dB'
done

# ---------------------------------------------------------------- Transient-Shaper (OSY-109)
T=eigen:transient
# Zeitverhalten: Ton springt von −40 auf −6 dBFS und zurück
messen sprung transient-sprung-anschlag-plus $T --setze 'Anschlag=100 %' --pegel -40,-6,-40 --dauer 0.5,0.5,1.5
messen sprung transient-sprung-anschlag-minus $T --setze 'Anschlag=-100 %' --pegel -40,-6,-40 --dauer 0.5,0.5,1.5
messen sprung transient-sprung-ausklang-plus $T --setze 'Ausklang=100 %' --pegel -40,-6,-40 --dauer 0.5,0.5,1.5
messen sprung transient-sprung-ausklang-minus $T --setze 'Ausklang=-100 %' --pegel -40,-6,-40 --dauer 0.5,0.5,1.5
# Verzerrung stehender Töne bei vollen Reglern, und der Zweiton 18 + 19 kHz
# (je Pegel ein eigener Lauf: Nach einem Pegelwechsel regelt das Gerät, das wäre keine Verzerrung)
messen harmonische transient-harm-voll-6 $T --setze 'Anschlag=100 %' --setze 'Ausklang=100 %' --frequenzen 50,100,1000,5000 --pegel -6
messen harmonische transient-harm-voll-20 $T --setze 'Anschlag=100 %' --setze 'Ausklang=100 %' --frequenzen 50,100,1000,5000 --pegel -20
messen zweiton transient-zweiton-voll $T --setze 'Anschlag=100 %' --setze 'Ausklang=100 %' --f-a 18000 --f-b 19000 --pegel -6
# Latenz und Neutralität
messen frequenzgang transient-neutral $T --neutral --laenge 1
leistung transient-cpu $T --setze 'Anschlag=100 %' --setze 'Ausklang=-100 %'

# ---------------------------------------------------------------- Überdreht (OSY-110)
A=eigen:auf-ab
# Summe der Bänder bei Tiefe 0
messen frequenzgang aufab-summe-tiefe-0 $A --setze 'Tiefe=0 %' --neutral --laenge 2
# Kennlinie je Band bei voller Tiefe: 40 Hz (Periode 1200), 500 Hz (96), 6 kHz (8)
messen kennlinie aufab-kennlinie-tiefen $A --setze 'Tiefe=100 %' --von -70 --bis 0 --schritt 2 --einschwingen 2.0 --periode 1200
messen kennlinie aufab-kennlinie-mitten $A --setze 'Tiefe=100 %' --von -70 --bis 0 --schritt 2 --einschwingen 2.0 --periode 96
messen kennlinie aufab-kennlinie-hoehen $A --setze 'Tiefe=100 %' --von -70 --bis 0 --schritt 2 --einschwingen 2.0 --periode 8
messen kennlinie aufab-kennlinie-mitten-tiefe-50 $A --von -70 --bis 0 --schritt 2 --einschwingen 2.0 --periode 96
# Zeitverhalten der Mitten bei Zeit 100 %
messen sprung aufab-sprung-mitten $A --setze 'Tiefe=100 %' --pegel -36,-6,-36 --dauer 1,1,2 --periode 96
# Verzerrung stehender Töne, auch bei der kürzesten Zeit
for pegel in 12 40; do
    messen harmonische "aufab-harm-$pegel" $A --setze 'Tiefe=100 %' --frequenzen 100,500,6000 --pegel "-$pegel"
    messen harmonische "aufab-harm-zeit-10-$pegel" $A --setze 'Tiefe=100 %' --setze 'Zeit=10 %' --frequenzen 100,500,6000 --pegel "-$pegel"
done
leistung aufab-cpu $A --setze 'Tiefe=100 %'
echo fertig
