#!/usr/bin/env bash
set -euo pipefail
apk=${1:?probe APK}
export PATH="$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator:$ANDROID_HOME/cmdline-tools/latest/bin:$PATH"
export ANDROID_USER_HOME="$RUNNER_TEMP/android-user" ANDROID_AVD_HOME="$RUNNER_TEMP/avd"
mkdir -p "$ANDROID_USER_HOME" "$ANDROID_AVD_HOME"
test -c /dev/kvm
sudo chmod 666 /dev/kvm
printf 'no\n' | avdmanager create avd --force --name resource_probe \
  --package 'system-images;android-35;google_apis;x86_64' --path "$ANDROID_AVD_HOME/resource_probe.avd"
emulator -avd resource_probe -no-window -no-audio -no-boot-anim -no-snapshot -gpu swiftshader_indirect > "$RUNNER_TEMP/emulator.log" 2>&1 &
pid=$!
trap 'adb emu kill >/dev/null 2>&1 || true; kill "$pid" >/dev/null 2>&1 || true' EXIT
export EMULATOR_PID=$pid
if ! timeout 240 bash -c 'until adb shell getprop sys.boot_completed 2>/dev/null | tr -d "\r" | grep -qx 1; do kill -0 "$EMULATOR_PID" || exit 1; sleep 3; done'; then
  tail -80 "$RUNNER_TEMP/emulator.log"; exit 1
fi
adb shell input keyevent 82
adb install -r "$apk"
adb logcat -c
adb shell am start -W -n io.github.juanluci.starling.exportprobe/io.github.juanluci.starling.ExportProbeActivity >/dev/null
if ! timeout 30 bash -c 'until adb logcat -d -s ResourceExportProbe:I "*:S" | grep -q "PASS private resources"; do sleep 1; done'; then
  adb logcat -d -s ResourceExportProbe:I AndroidRuntime:E '*:S'
  exit 1
fi
adb logcat -d -s ResourceExportProbe:I '*:S'
