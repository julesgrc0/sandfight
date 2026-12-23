#!/usr/bin/env bash
set -euo pipefail

IMAGE="system-images;android-34;default;x86_64"
NAME=sandfight

output=${1:-target/smoke}
sdk=${ANDROID_HOME:?ANDROID_HOME est requis}
tools="$sdk/cmdline-tools/latest/bin"
export ANDROID_AVD_HOME="${ANDROID_AVD_HOME:-$HOME/.android/avd}"
mkdir -p "$output" "$ANDROID_AVD_HOME"

"$tools/sdkmanager" --licenses < <(yes) >/dev/null
"$tools/sdkmanager" "platform-tools" "emulator" "$IMAGE" >/dev/null
echo no | "$tools/avdmanager" create avd --force --name "$NAME" --package "$IMAGE"

config="$ANDROID_AVD_HOME/$NAME.avd/config.ini"
kept=$(grep -v -E '^(hw\.(lcd\.|keyboard=|ramSize=)|disk\.dataPartition\.size=)' "$config")
printf '%s\n' "$kept" \
    "hw.lcd.width=720" \
    "hw.lcd.height=1520" \
    "hw.lcd.density=320" \
    "hw.keyboard=no" \
    "hw.ramSize=3072" \
    "disk.dataPartition.size=2G" >"$config"

df -h

nohup "$sdk/emulator/emulator" -avd "$NAME" \
    -gpu swiftshader_indirect -no-window -no-audio -no-snapshot -no-boot-anim \
    >"$output/emulator.log" 2>&1 &
emulator=$!

adb="$sdk/platform-tools/adb"
limit=$((SECONDS + 600))
until [[ "$("$adb" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" == 1 ]]; do
    if ! kill -0 "$emulator" 2>/dev/null; then
        cat "$output/emulator.log" >&2
        echo "ÉCHEC : l'émulateur s'est arrêté" >&2
        exit 1
    fi
    if ((SECONDS >= limit)); then
        echo "ÉCHEC : l'émulateur n'a pas démarré en 600 s" >&2
        exit 1
    fi
    sleep 5
done
sleep 30
