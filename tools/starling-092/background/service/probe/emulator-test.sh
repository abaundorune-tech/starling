#!/usr/bin/env bash
# CI-only, clean emulator and synthetic app; no game, account or internet required.
set -euo pipefail
apk=${1:?usage: emulator-test.sh APK}
export PATH="$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator:$ANDROID_HOME/cmdline-tools/latest/bin:$PATH"
export ANDROID_USER_HOME="$RUNNER_TEMP/android-user"
export ANDROID_AVD_HOME="$RUNNER_TEMP/avd"
mkdir -p "$ANDROID_USER_HOME" "$ANDROID_AVD_HOME"
test -c /dev/kvm
sudo chmod 666 /dev/kvm
printf 'no\n' | avdmanager create avd --force --name starling_service_probe \
  --package 'system-images;android-35;google_apis;x86_64' --path "$ANDROID_AVD_HOME/starling_service_probe.avd"
emulator -avd starling_service_probe -no-window -no-audio -no-boot-anim -no-snapshot -gpu swiftshader_indirect > "$RUNNER_TEMP/emulator.log" 2>&1 &
pid=$!
trap 'adb emu kill >/dev/null 2>&1 || true; kill "$pid" >/dev/null 2>&1 || true' EXIT
export EMULATOR_PID=$pid
if ! timeout 240 bash -c 'until adb shell getprop sys.boot_completed 2>/dev/null | tr -d "\r" | grep -qx 1; do kill -0 "$EMULATOR_PID" || exit 1; sleep 3; done'; then
  tail -80 "$RUNNER_TEMP/emulator.log"; exit 1
fi
adb shell input keyevent 82
adb install -r "$apk"
pkg=io.github.juanluci.starling.serviceprobe
activity="$pkg/io.github.juanluci.starling.ServiceProbeActivity"
adb shell pm grant "$pkg" android.permission.POST_NOTIFICATIONS
check() {
  mode=$1 expected=$2
  echo "Checking $mode expects $expected"
  adb logcat -c
  adb shell am start -W -n "$activity" --es mode "$mode" >/dev/null
  if ! timeout 20 bash -c 'until adb logcat -d -s StarlingServiceProbe:I "*:S" | grep -Fq "$1"; do sleep 1; done' _ "result mode=$mode ready=$expected"; then
    adb logcat -d -s StarlingServiceProbe:I StarlingBgExperiment:W AndroidRuntime:E '*:S'
    adb shell dumpsys activity services "$pkg" || true
    echo "Service probe failed: $mode expected ready=$expected" >&2; exit 1
  fi
}
check start true
adb shell input keyevent HOME
adb shell dumpsys activity services "$pkg" | grep -q 'isForeground=true'
check check true
check stop false
check same false
check new true
check block-channel false
adb logcat -d -s StarlingServiceProbe:I '*:S' | grep -q 'channel importance=0'
check release false
# Restore a fresh app so the user-blocked test channel is not reused.
adb shell pm clear "$pkg" >/dev/null
adb shell pm grant "$pkg" android.permission.POST_NOTIFICATIONS
check check false # launch and resume before exercising a pending request
check gate-cancel false
adb logcat -d -s StarlingServiceProbe:I '*:S' | grep -q 'gate-cancel pending=true'
adb logcat -d -s StarlingServiceProbe:I '*:S' | grep -q 'gate-cancel after=false'
check gate-release false
adb logcat -d -s StarlingServiceProbe:I '*:S' | grep -q 'gate-release pending=true'
adb logcat -d -s StarlingServiceProbe:I '*:S' | grep -q 'gate-release after=false'
check gate-start true
adb shell input keyevent HOME
check gate-check true
check gate-stop false
# Fresh synthetic process for an in-flight turn across service STOP/restart.
adb shell pm clear "$pkg" >/dev/null
adb shell pm grant "$pkg" android.permission.POST_NOTIFICATIONS
check start true
check lease-begin true
adb logcat -d -s StarlingServiceProbe:I '*:S' | grep -q 'lease-begin acquired=true'
check lease-stop false
adb logcat -d -s StarlingServiceProbe:I '*:S' | grep -q 'lease-stop drained=false'
check lease-new true
adb logcat -d -s StarlingServiceProbe:I '*:S' | grep -q 'lease-new denied=true'
check lease-finish true
adb logcat -d -s StarlingServiceProbe:I '*:S' | grep -q 'lease-finish admitted=true'
adb shell am force-stop "$pkg"
adb shell pm revoke "$pkg" android.permission.POST_NOTIFICATIONS
check denied false
if adb shell dumpsys activity services "$pkg" | grep -q 'isForeground=true'; then
  echo 'Service unexpectedly active with notifications denied' >&2; exit 1
fi
echo 'Service lifecycle: foreground, Home, stop, same-session block, channel blocked while running, notification permission denied on start, lifecycle cancellation, release and in-flight turn admission passed.'
