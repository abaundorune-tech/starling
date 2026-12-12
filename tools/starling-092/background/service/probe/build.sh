#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
service=$(cd "$here/.." && pwd)
out=${1:?usage: build.sh OUTPUT_DIR}
mkdir -p "$out/classes" "$out/dex" "$out/compiled"
out=$(cd "$out" && pwd)
build="${ANDROID_HOME:?}/build-tools/35.0.0"
android="$ANDROID_HOME/platforms/android-36/android.jar"
"$build/aapt2" compile --dir "$service/res" -o "$out/compiled"
"$build/aapt2" link -o "$out/base.apk" -I "$android" --manifest "$here/AndroidManifest.xml" "$out"/compiled/*.flat
javac --release 8 -classpath "$android" -d "$out/classes" "$service/GameBackgroundService.java" "$service/VisibleServiceGate.java" "$here/ServiceProbeActivity.java"
mapfile -t classes < <(find "$out/classes" -type f -name '*.class' | sort)
"$build/d8" --release --min-api 26 --lib "$android" --output "$out/dex" "${classes[@]}"
python3 - "$out" <<'PY'
import pathlib,sys,zipfile
out=pathlib.Path(sys.argv[1])
with zipfile.ZipFile(out/'base.apk') as src, zipfile.ZipFile(out/'unsigned.apk','w') as dst:
    for info in src.infolist(): dst.writestr(info,src.read(info.filename))
    dst.write(out/'dex/classes.dex','classes.dex',compress_type=zipfile.ZIP_DEFLATED)
PY
"$build/zipalign" -f 4 "$out/unsigned.apk" "$out/aligned.apk"
keytool -genkeypair -keystore "$out/test-key.jks" -storepass android -keypass android -alias diagnostic \
  -keyalg RSA -keysize 2048 -validity 30 -dname 'CN=Ephemeral Service Test' >/dev/null 2>&1
"$build/apksigner" sign --ks "$out/test-key.jks" --ks-pass pass:android --key-pass pass:android \
  --ks-key-alias diagnostic --out "$out/service-probe.apk" "$out/aligned.apk"
"$build/apksigner" verify --verbose "$out/service-probe.apk"
