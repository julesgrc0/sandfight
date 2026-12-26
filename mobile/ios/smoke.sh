#!/usr/bin/env bash
set -euo pipefail

PACKAGE=julesgrc0.sandfight.game
OTHER_PACKAGE=com.apple.Preferences
INVITATION=sf://join/K7Q2PX
READY_LINE=sandfight:ready
LINK_LINE=sandfight:link
WINDOW_PREFIX="sandfight:window "
APPROVAL_DOMAIN=com.apple.launchservices.schemeapproval
APPROVAL_KEY="com.apple.CoreSimulator.CoreSimulatorBridge-->sf"
CRASH_PATTERN="panicked at|SIGSEGV|SIGABRT|Terminating app|Fatal error"
MINIMUM_COLORS=50
READY_SECONDS=${SMOKE_READY_SECONDS:-240}
ALIVE_SECONDS=${SMOKE_ALIVE_SECONDS:-20}
SETTLE_SECONDS=${SMOKE_SETTLE_SECONDS:-5}
LINK_SECONDS=${SMOKE_LINK_SECONDS:-30}
OPEN_ATTEMPTS=3
OPEN_PAUSE_SECONDS=10

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
app=${1:-"target/ios/iphonesimulator/Sand Fight.app"}
output=${2:-target/smoke-ios}
mkdir -p "$output"
log="$output/ios.log"
: >"$log"
cold_log="$output/ios-froid.log"
: >"$cold_log"
udid=""
console=""
game=""

fail() {
    echo "ÉCHEC : $*" >&2
    exit 1
}

step() {
    echo "== $*"
}

capture() {
    xcrun simctl io "$udid" screenshot --type=png "$output/$1.png" || fail "capture $1 impossible"
    [[ -s "$output/$1.png" ]] || fail "capture $1 vide"
}

colourful() {
    python3 -I "$here/../android/screen.py" varied "$output/$1.png" "$MINIMUM_COLORS" ||
        fail "capture $1 noire ou unie"
}

cleanup() {
    local status=$?
    set +e
    if [[ -n "$udid" ]]; then
        if ((status != 0)); then
            (capture echec) 2>/dev/null
            cat "$log" "$cold_log" >&2
        fi
        xcrun simctl terminate "$udid" "$PACKAGE" >/dev/null 2>&1
    fi
    if [[ -n "$console" ]]; then
        kill "$console" 2>/dev/null
        wait "$console" 2>/dev/null
    fi
    exit "$status"
}
trap cleanup EXIT

pick_device() {
    xcrun simctl list devices available -j | python3 -I -c '
import json
import re
import sys

found = []
for runtime, devices in json.load(sys.stdin)["devices"].items():
    version = re.search(r"SimRuntime\.iOS-([0-9-]+)$", runtime)
    if version is None:
        continue
    numbers = tuple(int(part) for part in version.group(1).split("-"))
    found += [(numbers, device["name"], device["udid"]) for device in devices if device["name"].startswith("iPhone")]
if not found:
    sys.exit(1)
print(max(found)[2])
'
}

pid() {
    xcrun simctl spawn "$udid" launchctl list |
        awk -v label="UIKitApplication:${PACKAGE}[" 'index($3, label) == 1 && $1 != "-" { print $1 }'
}

open_invitation() {
    local attempt status
    for ((attempt = 1; ; attempt++)); do
        status=0
        xcrun simctl openurl "$udid" "$INVITATION" || status=$?
        ((status != 0)) || return 0
        ((attempt < OPEN_ATTEMPTS)) || return "$status"
        sleep "$OPEN_PAUSE_SECONDS"
    done
}

alive() {
    local now
    now=$(pid)
    [[ -n "$now" && "$now" == "$game" ]] || fail "le processus du jeu est mort ou a été relancé : $1"
}

logged() {
    grep -qF "$1" "$log"
}

running() {
    [[ -n "$(pid)" ]]
}

cold_logged() {
    xcrun simctl spawn "$udid" log show --last 10m --style compact \
        --predicate "processID == $game" >"$cold_log" 2>&1
    grep -qF "$1" "$cold_log"
}

wait_until() {
    local limit=$((SECONDS + $1)) message=$2
    shift 2
    until "$@"; do
        ((SECONDS < limit)) || fail "$message"
        sleep 1
    done
}

ready() {
    if ! logged "$READY_LINE"; then
        kill -0 "$console" 2>/dev/null || fail "le jeu s'est arrêté avant sa première image"
        return 1
    fi
}

landscape() {
    local size
    size=$(grep -F "$WINDOW_PREFIX" "$log" | head -n 1 | tr -d '\r')
    size=${size##* }
    [[ "$size" =~ ^([0-9]+)x([0-9]+)$ ]] || fail "taille de la fenêtre absente du journal"
    ((BASH_REMATCH[1] > BASH_REMATCH[2])) || fail "le jeu n'est pas en paysage : $size"
}

step "simulateur"
[[ -d "$app" ]] || fail "application absente : $app"
udid=$(pick_device) || fail "aucun simulateur iPhone disponible"
xcrun simctl bootstatus "$udid" -b

step "installation"
xcrun simctl install "$udid" "$app" || fail "installation de $app"

step "démarrage"
SIMCTL_CHILD_RUST_LOG=info xcrun simctl launch --console-pty --terminate-running-process \
    "$udid" "$PACKAGE" >"$log" 2>&1 &
console=$!
wait_until "$READY_SECONDS" "$READY_LINE absent du journal après $READY_SECONDS s" ready
game=$(pid)
[[ -n "$game" ]] || fail "le processus du jeu est mort après sa première image"
landscape
sleep "$ALIVE_SECONDS"
alive "$ALIVE_SECONDS s après le démarrage"
capture 01-menu
colourful 01-menu

step "arrière-plan puis premier plan"
xcrun simctl launch "$udid" "$OTHER_PACKAGE"
sleep "$SETTLE_SECONDS"
alive "en arrière-plan"
xcrun simctl launch "$udid" "$PACKAGE"
sleep "$SETTLE_SECONDS"
alive "au retour au premier plan"
capture 02-reprise
colourful 02-reprise

step "invitation"
xcrun simctl spawn "$udid" defaults write "$APPROVAL_DOMAIN" "$APPROVAL_KEY" -string "$PACKAGE"
open_invitation
wait_until "$LINK_SECONDS" "le jeu n'a pas reçu le lien d'invitation" logged "$LINK_LINE"
sleep "$SETTLE_SECONDS"
alive "après le lien d'invitation"
capture 03-invitation
colourful 03-invitation

step "lien à froid"
xcrun simctl terminate "$udid" "$PACKAGE"
kill "$console" 2>/dev/null || true
wait "$console" 2>/dev/null || true
console=""
open_invitation
wait_until "$READY_SECONDS" "le lien n'a pas ouvert le jeu" running
game=$(pid)
wait_until "$READY_SECONDS" "$READY_LINE absent après l'ouverture par le lien" cold_logged "$READY_LINE"
wait_until "$LINK_SECONDS" "le lien n'a pas été reçu au démarrage" cold_logged "$LINK_LINE"
sleep "$SETTLE_SECONDS"
alive "après le lien à froid"
capture 04-lien-a-froid
colourful 04-lien-a-froid

step "journal"
errors=$(grep -E "$CRASH_PATTERN" "$log" "$cold_log" || true)
[[ -z "$errors" ]] || fail "erreur fatale du jeu dans le journal : $errors"

step "réussite"
