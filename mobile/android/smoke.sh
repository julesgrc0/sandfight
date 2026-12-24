#!/usr/bin/env bash
set -euo pipefail

SCREEN_SIZE=720x1520
SCREEN_DENSITY=320
READY_LINE=sandfight:ready
LINK_LINE=sandfight:link
TITLE_BOX="360 88 800 112"
PLAY_BUTTON="760 272"
ONLINE_BUTTON="760 336"
JOIN_BUTTON="760 400"
CODE_FIELD="760 168"
FIELD_BOX="372 112 266 136"
OUTSIDE_FIELDS="40 40"

PACKAGE=julesgrc0.sandfight.game
ACTIVITY="$PACKAGE/.GameActivity"
INVITATION=sf://join/K7Q2PX
MINIMUM_COLORS=50
CHANGED_PERMILLE=20
SAME_PERMILLE=10
TYPED_PERMILLE=3

if [[ -n "${ANDROID_HOME:-}" ]]; then
    PATH="$ANDROID_HOME/platform-tools:$PATH"
fi

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
apk=${1:-target/dist/sandfight-android.apk}
output=${2:-target/smoke}
mkdir -p "$output"
work=$(mktemp -d)
game=""

fail() {
    echo "ÉCHEC : $*" >&2
    exit 1
}

step() {
    echo "== $*"
}

screen() {
    python3 -I "$here/screen.py" "$@"
}

capture() {
    adb exec-out screencap >"$work/$1.raw" || fail "capture $1 impossible"
    [[ -s "$work/$1.raw" ]] || fail "capture $1 vide"
    screen png "$work/$1.raw" "$output/$1.png"
}

cleanup() {
    local status=$?
    set +e
    if ((status != 0)); then
        (capture echec) 2>/dev/null
    fi
    adb logcat -b main,system,crash -d >"$output/logcat.txt" 2>&1
    adb shell wm size reset
    adb shell wm density reset
    rm -rf "$work"
    exit "$status"
}
command -v adb >/dev/null || {
    echo "ÉCHEC : adb introuvable, définissez ANDROID_HOME ou ajoutez platform-tools au PATH" >&2
    exit 1
}
trap cleanup EXIT

colourful() {
    screen colors "$work/$1.raw" "$MINIMUM_COLORS" ||
        fail "capture $1 noire, unie ou pas en paysage"
}

difference() {
    local -a box
    read -r -a box <<<"$3"
    screen differ "$work/$1.raw" "$work/$2.raw" "${box[@]}"
}

title_difference() {
    difference "$1" "$2" "$TITLE_BOX"
}

changed() {
    local share
    share=$(title_difference "$1" "$2")
    ((share >= CHANGED_PERMILLE)) || fail "l'écran n'a pas changé entre $1 et $2 ($share pour mille)"
}

same() {
    local share
    share=$(title_difference "$1" "$2")
    ((share <= SAME_PERMILLE)) || fail "$2 n'est pas revenu à $1 ($share pour mille)"
}

pid() {
    adb shell pidof "$PACKAGE" | tr -d '\r' || true
}

alive() {
    [[ "$(pid)" == "$game" ]] || fail "le processus du jeu est mort ou a été relancé : $1"
}

wait_until() {
    local limit=$((SECONDS + $1)) message=$2
    shift 2
    until "$@"; do
        ((SECONDS < limit)) || fail "$message"
        sleep 1
    done
}

logged() {
    [[ "$(adb logcat -d -s sandfight:I)" == *"$1"* ]]
}

ready() {
    logged "$READY_LINE"
}

linked() {
    logged "$LINK_LINE"
}

keyboard_shown() {
    [[ "$(adb shell dumpsys input_method)" == *mInputShown=true* ]]
}

keyboard_hidden() {
    ! keyboard_shown
}

gone() {
    [[ -z "$(pid)" ]]
}

game_errors() {
    grep -F "ANR in $PACKAGE" <<<"$1" || true
    grep -A2 -F "FATAL EXCEPTION" <<<"$1" | grep -F "Process: $PACKAGE," || true
    grep -E " F (libc|DEBUG) *:" <<<"$1" | grep -E "$PACKAGE|pid $game |pid: $game," || true
}

check_log() {
    local journal errors
    journal=$(adb logcat -b main,system,crash -d)
    errors=$(game_errors "$journal")
    [[ -z "$errors" ]] || fail "erreur fatale ou ANR du jeu dans le journal : $errors"
}

tap() {
    local x y
    read -r x y <<<"$1"
    adb shell input motionevent DOWN "$x" "$y"
    sleep 0.2
    adb shell input motionevent UP "$x" "$y"
    sleep 3
}

back() {
    adb shell input keyevent KEYCODE_BACK
    sleep 3
}

step "préparation de l'appareil"
adb wait-for-device
adb shell wm size "$SCREEN_SIZE"
adb shell wm density "$SCREEN_DENSITY"
adb shell settings put secure immersive_mode_confirmations confirmed
adb shell settings put secure show_ime_with_hard_keyboard 1
adb shell settings put global hide_error_dialogs 1
adb shell svc power stayon true
adb shell input keyevent KEYCODE_WAKEUP
adb shell wm dismiss-keyguard

step "installation"
adb install -r "$apk" || fail "installation de $apk"
adb shell am force-stop "$PACKAGE"

step "démarrage"
adb logcat -c
started=$SECONDS
adb shell am start -n "$ACTIVITY"
wait_until 120 "$READY_LINE absent du journal après 120 s" ready
game=$(pid)
[[ -n "$game" ]] || fail "le processus du jeu est mort après sa première image"
while ((SECONDS < started + 20)); do
    sleep 1
done
alive "20 s après le démarrage"
capture 01-menu
colourful 01-menu

step "Jouer"
tap "$PLAY_BUTTON"
alive "après Jouer"
capture 02-jouer
changed 01-menu 02-jouer

step "En ligne"
tap "$ONLINE_BUTTON"
alive "après En ligne"
capture 03-en-ligne
changed 02-jouer 03-en-ligne

step "Rejoindre"
tap "$JOIN_BUTTON"
alive "après Rejoindre"
capture 04-rejoindre
changed 03-en-ligne 04-rejoindre

step "clavier"
tap "$CODE_FIELD"
wait_until 20 "le clavier ne s'est pas affiché" keyboard_shown
adb shell input text "${INVITATION##*/}"
sleep 3
alive "pendant la saisie"
capture 05-saisie
colourful 05-saisie

step "Retour ferme le clavier"
back
wait_until 10 "Retour n'a pas fermé le clavier" keyboard_hidden
alive "après Retour sous le clavier"
capture 06-clavier-ferme
colourful 06-clavier-ferme

step "le texte saisi arrive au jeu"
tap "$OUTSIDE_FIELDS"
alive "après un toucher hors des champs"
capture 06b-saisi
typed=$(difference 04-rejoindre 06b-saisi "$FIELD_BOX")
((typed >= TYPED_PERMILLE)) || fail "le texte saisi n'est pas dans le champ du jeu ($typed pour mille)"

step "arrière-plan puis premier plan"
adb shell input keyevent KEYCODE_HOME
sleep 5
alive "en arrière-plan"
adb shell am start -n "$ACTIVITY"
sleep 5
alive "au retour au premier plan"
capture 07-reprise
colourful 07-reprise

step "invitation"
adb shell am start -a android.intent.action.VIEW -d "$INVITATION" "$PACKAGE"
wait_until 30 "le jeu n'a pas reçu le lien d'invitation" linked
sleep 8
alive "après le lien d'invitation"
capture 08-invitation
colourful 08-invitation
changed 07-reprise 08-invitation

step "Retour jusqu'au menu"
for screen_name in "En ligne" "Jouer" "le menu"; do
    back
    alive "en revenant vers $screen_name"
done
capture 09-menu
same 01-menu 09-menu

step "Retour quitte l'application"
back
wait_until 20 "Retour au menu n'a pas fermé l'application" gone
sleep 5
gone || fail "l'application a été relancée après avoir été quittée"

step "lien à froid"
check_log
adb logcat -c
adb shell am start -a android.intent.action.VIEW -d "$INVITATION" "$PACKAGE"
wait_until 120 "$READY_LINE absent du journal après l'ouverture par le lien" ready
wait_until 30 "le lien n'a pas été reçu au démarrage" linked
game=$(pid)
[[ -n "$game" ]] || fail "le processus du jeu est mort après le lien à froid"
sleep 8
alive "après le lien à froid"
capture 10-lien-a-froid
colourful 10-lien-a-froid
changed 01-menu 10-lien-a-froid

step "journal"
check_log

step "réussite"
