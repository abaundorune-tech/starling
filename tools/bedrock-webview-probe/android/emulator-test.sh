#!/usr/bin/env bash
# Runs inside a GitHub Actions VM with Android SDK, hardware KVM, and a built APK.
set -euxo pipefail
apk=${1:?usage: emulator-test.sh APK}
export PATH="$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator:$ANDROID_HOME/cmdline-tools/latest/bin:$PATH"
export ANDROID_USER_HOME="$RUNNER_TEMP/android-user"
export ANDROID_AVD_HOME="$RUNNER_TEMP/avd"
mkdir -p "$ANDROID_USER_HOME" "$ANDROID_AVD_HOME"
test -c /dev/kvm
sudo chmod 666 /dev/kvm
printf 'no\n' | avdmanager create avd --force --name starling_webrtc_probe \
  --package 'system-images;android-35;google_apis;x86_64' --path "$ANDROID_AVD_HOME/starling_webrtc_probe.avd"
ls -la "$ANDROID_AVD_HOME"
test -f "$ANDROID_AVD_HOME/starling_webrtc_probe.ini"
emulator -avd starling_webrtc_probe -no-window -no-audio -no-boot-anim -no-snapshot -gpu swiftshader_indirect > "$RUNNER_TEMP/emulator.log" 2>&1 &
pid=$!
trap 'adb emu kill >/dev/null 2>&1 || true; kill "$pid" >/dev/null 2>&1 || true' EXIT
export EMULATOR_PID=$pid
if ! timeout 240 bash -c 'until adb shell getprop sys.boot_completed 2>/dev/null | tr -d "\r" | grep -qx 1; do kill -0 "$EMULATOR_PID" || exit 1; sleep 3; done'; then
  tail -80 "$RUNNER_TEMP/emulator.log"
  exit 1
fi
adb shell input keyevent 82
adb install -r "$apk"
adb shell am start -W -n io.github.juanluci.starling.webviewprobe/.ProbeActivity
# UI hierarchy, not a JavaScript/native interface: exercise the visible user flow.
dump() { adb shell uiautomator dump /sdcard/probe-window.xml >/dev/null; adb exec-out cat /sdcard/probe-window.xml > "$RUNNER_TEMP/probe-window.xml"; }
found=0
for i in $(seq 1 20); do
  dump
  if coords=$(python3 - "$RUNNER_TEMP/probe-window.xml" <<'PY'
import sys, xml.etree.ElementTree as ET, re
root=ET.parse(sys.argv[1]).getroot()
for node in root.iter('node'):
    if node.get('text') == 'Проверить' or node.get('content-desc') == 'Проверить':
        nums=list(map(int,re.findall(r'\d+',node.get('bounds',''))))
        if len(nums)==4 and nums[2]>nums[0] and nums[3]>nums[1]:
            print((nums[0]+nums[2])//2,(nums[1]+nums[3])//2);sys.exit(0)
sys.exit(1)
PY
); then found=1; break; fi
  sleep 2
done
if [ "$found" -ne 1 ]; then echo 'Test button not found'; cat "$RUNNER_TEMP/probe-window.xml"; exit 1; fi
# Android 35 is edge-to-edge: the provider label must not start at y=0.
python3 - "$RUNNER_TEMP/probe-window.xml" <<'PYTEST'
import sys, xml.etree.ElementTree as ET, re
root = ET.parse(sys.argv[1]).getroot()
labels = [n for n in root.iter('node') if n.get('text','').startswith('WebView: ')]
assert len(labels) == 1, 'WebView provider label not visible'
bounds = list(map(int, re.findall(r'\d+', labels[0].get('bounds',''))))
assert len(bounds) == 4 and bounds[1] > 0, 'WebView provider label overlaps status bar'
PYTEST
adb shell input tap $coords
success=0
for i in $(seq 1 20); do
  dump
  if grep -q 'Успешно: 2 сообщения, 9 байт' "$RUNNER_TEMP/probe-window.xml"; then success=1; break; fi
  if grep -q 'Не удалось:' "$RUNNER_TEMP/probe-window.xml"; then break; fi
  sleep 2
done
if [ "$success" -ne 1 ]; then echo 'Basic WebRTC test failed'; cat "$RUNNER_TEMP/probe-window.xml"; exit 1; fi
# The second button may be below the fold on the small emulator screen.
found=0
for i in $(seq 1 5); do
  dump
  if coords=$(python3 - "$RUNNER_TEMP/probe-window.xml" <<'PYTEST'
import sys, xml.etree.ElementTree as ET, re
root=ET.parse(sys.argv[1]).getroot()
for node in root.iter('node'):
    if node.get('text') == 'Проверить кадры' or node.get('content-desc') == 'Проверить кадры':
        nums=list(map(int,re.findall(r'\d+',node.get('bounds',''))))
        if len(nums)==4 and nums[2]>nums[0] and nums[3]>nums[1]:
            print((nums[0]+nums[2])//2,(nums[1]+nums[3])//2);sys.exit(0)
sys.exit(1)
PYTEST
); then found=1; break; fi
  adb shell input swipe 160 570 160 220 400
  sleep 1
done
if [ "$found" -ne 1 ]; then echo 'Framing button not found'; cat "$RUNNER_TEMP/probe-window.xml"; exit 1; fi
adb shell input tap $coords
success=0
for i in $(seq 1 20); do
  dump
  if grep -q 'Успешно: 2 канала, 4 фрагмента, 400 байт' "$RUNNER_TEMP/probe-window.xml"; then success=1; break; fi
  if grep -q 'Не удалось:' "$RUNNER_TEMP/probe-window.xml"; then break; fi
  sleep 2
done
if [ "$success" -ne 1 ]; then echo 'Android WebView framing test failed'; cat "$RUNNER_TEMP/probe-window.xml"; exit 1; fi
# The Android-only message-port check is farther down the page.
found=0
for i in $(seq 1 8); do
  dump
  if coords=$(python3 - "$RUNNER_TEMP/probe-window.xml" <<'PYTEST'
import sys, xml.etree.ElementTree as ET, re
root=ET.parse(sys.argv[1]).getroot()
for node in root.iter('node'):
    if (node.get('text') == 'Проверить мост' or node.get('content-desc') == 'Проверить мост') and node.get('enabled') == 'true':
        nums=list(map(int,re.findall(r'\d+',node.get('bounds',''))))
        if len(nums)==4 and nums[2]>nums[0] and nums[3]>nums[1]:
            print((nums[0]+nums[2])//2,(nums[1]+nums[3])//2);sys.exit(0)
sys.exit(1)
PYTEST
); then found=1; break; fi
  adb shell input swipe 160 570 160 220 400
  sleep 1
done
if [ "$found" -ne 1 ]; then echo 'Android message-port button not available'; cat "$RUNNER_TEMP/probe-window.xml"; exit 1; fi
adb shell input tap $coords
for i in $(seq 1 20); do
  dump
  if grep -q 'Успешно: 512 байт через WebRTC и Android' "$RUNNER_TEMP/probe-window.xml"; then
    echo 'Android WebView: basic, framed, and WebRTC-native round-trip probes passed'
    exit 0
  fi
  if grep -q 'Не удалось:' "$RUNNER_TEMP/probe-window.xml"; then break; fi
  sleep 2
done
echo 'Android WebView native-port test did not pass:'
cat "$RUNNER_TEMP/probe-window.xml"
exit 1
