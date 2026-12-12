#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
prepared=${1:?prepared source directory} out=${2:?output directory}
mkdir -p "$out/classes" "$out/dex"
out=$(cd "$out" && pwd)
tools="$ANDROID_HOME/build-tools/35.0.0"
android="$ANDROID_HOME/platforms/android-36/android.jar"
src="$prepared/packaging/android/java/io/github/juanluci/starling"
"$tools/aapt2" link -o "$out/base.apk" -I "$android" --manifest "$here/AndroidManifest.xml"
javac --release 8 -classpath "$android" -d "$out/classes" \
    "$src/GameFolder.java" "$src/GameFolderProvider.java" "$src/PreparedResourcesZip.java" \
    "$here/StarlingActivity.java" "$here/ExportProbeActivity.java"
mapfile -t classes < <(find "$out/classes" -name '*.class' -type f | sort)
"$tools/d8" --release --min-api 26 --lib "$android" --output "$out/dex" "${classes[@]}"
python3 - "$out" <<'PY'
import pathlib, sys, zipfile
out = pathlib.Path(sys.argv[1])
with zipfile.ZipFile(out/'base.apk') as src, zipfile.ZipFile(out/'unsigned.apk','w') as dst:
    for info in src.infolist(): dst.writestr(info, src.read(info.filename))
    dst.write(out/'dex/classes.dex','classes.dex',compress_type=zipfile.ZIP_DEFLATED)
PY
"$tools/zipalign" -f 4 "$out/unsigned.apk" "$out/aligned.apk"
keytool -genkeypair -keystore "$out/key.jks" -storepass android -keypass android -alias test \
    -keyalg RSA -keysize 2048 -validity 30 -dname 'CN=Synthetic Export Probe' >/dev/null 2>&1
"$tools/apksigner" sign --ks "$out/key.jks" --ks-pass pass:android --key-pass pass:android \
    --ks-key-alias test --out "$out/probe.apk" "$out/aligned.apk"
"$tools/apksigner" verify "$out/probe.apk"
