#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/.." && pwd)
out=${1:?usage: build.sh OUTPUT_DIR}
mkdir -p "$out/classes" "$out/dex" "$out/native"; out=$(cd "$out" && pwd)
build="${ANDROID_HOME:?}/build-tools/35.0.0"
android="$ANDROID_HOME/platforms/android-36/android.jar"
# x86_64 CI emulator only; real-device packaging remains out of scope.
ndk="${ANDROID_NDK_HOME:?}/toolchains/llvm/prebuilt/linux-x86_64/bin"
rustc --edition 2021 --crate-type staticlib -C panic=abort --target x86_64-linux-android \
  "$root/../bedrock-nethernet-core/fixture_ffi.rs" -o "$out/native/libframes.a"
"$ndk/x86_64-linux-android26-clang" -shared -Wl,--no-undefined -Wl,--exclude-libs,ALL \
  "$here/native-frames.c" "$out/native/libframes.a" -llog -ldl -lm -o "$out/native/libnethernet_fixture.so"
"$build/aapt2" link -o "$out/base.apk" -I "$android" --manifest "$here/AndroidManifest.xml"
javac --release 8 -classpath "$android" -d "$out/classes" "$here/SplitProbeActivity.java" "$here/MockRelay.java" "$here/FrameEcho.java" "$here/LoopbackSignaling.java" "$here/SettingsFixture.java" "$here/NativeFrames.java"
mapfile -t classes < <(find "$out/classes" -name '*.class' -type f | sort)
"$build/d8" --release --min-api 26 --lib "$android" --output "$out/dex" "${classes[@]}"
python3 - "$out" "$root" <<'PY'
import pathlib,sys,zipfile
out,root=map(pathlib.Path,sys.argv[1:])
with zipfile.ZipFile(out/'base.apk') as src, zipfile.ZipFile(out/'unsigned.apk','w') as dst:
    for info in src.infolist(): dst.writestr(info,src.read(info.filename))
    dst.write(out/'dex/classes.dex','classes.dex',compress_type=zipfile.ZIP_DEFLATED)
    dst.write(out/'native/libnethernet_fixture.so','lib/x86_64/libnethernet_fixture.so',compress_type=zipfile.ZIP_DEFLATED)
    for source,name in [(root/'framing.js','framing.js'),(root/'cross-process/peer.js','peer.js'),(root/'android-two-peers/peer-control.js','peer-control.js'),(root/'android-two-peers/synthetic-identity.js','synthetic-identity.js'),(root/'android-two-peers/bedrock-settings.js','bedrock-settings.js')]:
        dst.write(source,'assets/'+name,compress_type=zipfile.ZIP_DEFLATED)
PY
"$build/zipalign" -f 4 "$out/unsigned.apk" "$out/aligned.apk"
keytool -genkeypair -keystore "$out/test-key.jks" -storepass android -keypass android -alias test \
  -keyalg RSA -keysize 2048 -validity 30 -dname 'CN=Ephemeral Test' >/dev/null 2>&1
"$build/apksigner" sign --ks "$out/test-key.jks" --ks-pass pass:android --key-pass pass:android \
  --ks-key-alias test --out "$out/two-peers.apk" "$out/aligned.apk"
"$build/apksigner" verify "$out/two-peers.apk"
