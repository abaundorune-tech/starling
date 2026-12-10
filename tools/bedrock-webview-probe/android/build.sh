#!/usr/bin/env bash
# Build an isolated debug-key APK using only the installed Android SDK and JDK.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/.." && pwd)
out=${1:?usage: build.sh OUTPUT_DIR}
mkdir -p "$out/classes" "$out/dex"
out=$(cd "$out" && pwd)
sdk=${ANDROID_HOME:?ANDROID_HOME must point to the Android SDK}
build="$sdk/build-tools/35.0.0"
android="$sdk/platforms/android-36/android.jar"
"$build/aapt2" link -o "$out/base.apk" -I "$android" --manifest "$here/AndroidManifest.xml"
javac --release 8 -classpath "$android" -d "$out/classes" "$here/ProbeActivity.java" "$here/ProbePayload.java"
mapfile -t classes < <(find "$out/classes" -type f -name '*.class' | sort)
"$build/d8" --release --min-api 26 --lib "$android" --output "$out/dex" "${classes[@]}"
python3 - "$out" "$root" <<'PY'
import pathlib,sys,zipfile
out,root=map(pathlib.Path,sys.argv[1:])
with zipfile.ZipFile(out/'base.apk') as src, zipfile.ZipFile(out/'unsigned.apk','w') as dst:
    for info in src.infolist(): dst.writestr(info,src.read(info.filename))
    dst.write(out/'dex/classes.dex','classes.dex',compress_type=zipfile.ZIP_DEFLATED)
    for name in ('index.html','framing.js','probe.js'):
        dst.write(root/name,'assets/'+name,compress_type=zipfile.ZIP_DEFLATED)
PY
"$build/zipalign" -f 4 "$out/unsigned.apk" "$out/aligned.apk"
keytool -genkeypair -keystore "$out/test-key.jks" -storepass android -keypass android -alias diagnostic \
    -keyalg RSA -keysize 2048 -validity 30 -dname 'CN=Ephemeral Starling Diagnostic' >/dev/null 2>&1
"$build/apksigner" sign --ks "$out/test-key.jks" --ks-pass pass:android --key-pass pass:android \
    --ks-key-alias diagnostic --out "$out/starling-webrtc-test.apk" "$out/aligned.apk"
"$build/apksigner" verify --verbose "$out/starling-webrtc-test.apk"
unzip -t "$out/starling-webrtc-test.apk" | tail -1
sha256sum "$out/starling-webrtc-test.apk"
# The temporary signing key remains on the CI runner and is not uploaded.
