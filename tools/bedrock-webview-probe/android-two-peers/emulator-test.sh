#!/usr/bin/env bash
# Isolated emulator test: no player data, real SDP, accounts, or server.
set -euo pipefail
apk=${1:?usage: emulator-test.sh APK}
export PATH="$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator:$ANDROID_HOME/cmdline-tools/latest/bin:$PATH"
export ANDROID_USER_HOME="$RUNNER_TEMP/android-user" ANDROID_AVD_HOME="$RUNNER_TEMP/avd"
mkdir -p "$ANDROID_USER_HOME" "$ANDROID_AVD_HOME"
test -c /dev/kvm
sudo chmod 666 /dev/kvm
printf 'no\n' | avdmanager create avd --force --name split_probe \
  --package 'system-images;android-35;google_apis;x86_64' --path "$ANDROID_AVD_HOME/split_probe.avd"
emulator -avd split_probe -no-window -no-audio -no-boot-anim -no-snapshot -gpu swiftshader_indirect > "$RUNNER_TEMP/emulator.log" 2>&1 &
pid=$!
trap 'adb emu kill >/dev/null 2>&1 || true; kill "$pid" >/dev/null 2>&1 || true' EXIT
export EMULATOR_PID=$pid
if ! timeout 240 bash -c 'until adb shell getprop sys.boot_completed 2>/dev/null | tr -d "\r" | grep -qx 1; do kill -0 "$EMULATOR_PID" || exit 1; sleep 3; done'; then
  tail -80 "$RUNNER_TEMP/emulator.log"; exit 1
fi
# Android can report boot completion before the emulator network route exists.
# Wait for the emulator's own host alias, never for an external address.
if ! timeout 90 bash -c 'until adb shell ip -4 route get 10.0.2.2 >/dev/null 2>&1; do sleep 2; done'; then
  echo 'Emulator network route was not ready' >&2
  adb shell ip -4 route || true
  exit 1
fi
adb shell input keyevent 82
adb install -r "$apk"
pkg=io.github.juanluci.starling.splitprobe
for round in 1 2 3; do
  echo "Starting full synthetic session $round"
  adb shell am force-stop "$pkg"
  adb logcat -c
  adb shell am start -W -n "$pkg/.SplitProbeActivity" >/dev/null
  if ! timeout 80 bash -c 'until adb logcat -d -s SplitPeerProbe:I "*:S" | grep -q "SplitPeerProbe: PASS"; do if adb logcat -d -s SplitPeerProbe:I "*:S" | grep -q "SplitPeerProbe: FAIL"; then exit 1; fi; sleep 1; done'; then
    adb logcat -d -s SplitPeerProbe:I AndroidRuntime:E '*:S'
    echo 'Synthetic emulator network state:'
    adb shell ip -4 route || true
    adb shell ip -4 addr show || true
    echo "Synthetic two-WebView test failed in session $round" >&2; exit 1
  fi
  adb logcat -d -s SplitPeerProbe:I '*:S' > "$RUNNER_TEMP/session-$round.log"
  cat "$RUNNER_TEMP/session-$round.log"
  grep -q 'SplitPeerProbe: native-settings' "$RUNNER_TEMP/session-$round.log"
  grep -q 'SplitPeerProbe: native-compressed-fragment' "$RUNNER_TEMP/session-$round.log"
  grep -q 'SplitPeerProbe: native-compressed$' "$RUNNER_TEMP/session-$round.log"
done
# Foreground-only: force the activity away while the asynchronous connection is starting.
adb shell am force-stop "$pkg"
adb logcat -c
adb shell am start -W -n "$pkg/.SplitProbeActivity" >/dev/null
adb shell input keyevent HOME
if ! timeout 15 bash -c 'until adb logcat -d -s SplitPeerProbe:I "*:S" | grep -q "SplitPeerProbe: FAIL paused"; do sleep 1; done'; then
  adb logcat -d -s SplitPeerProbe:I AndroidRuntime:E '*:S'
  echo 'Pause did not close the synthetic session' >&2; exit 1
fi
if adb logcat -d -s SplitPeerProbe:I '*:S' | grep -q 'SplitPeerProbe: PASS'; then
  echo 'Session completed unexpectedly after pause' >&2; exit 1
fi
echo 'Three sessions: one-shot localhost HTTP, signed synthetic identity, 2 channels, native 5-frame echo, protocol 2225 settings and compressed batch through Rust session; pause cleanup passed.'
