#!/usr/bin/env bash
# Test-only JNI library, never linked into Starling or a player APK.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
out=${1:?usage: build-native.sh OUTPUT_DIR ABI}
abi=${2:?usage: build-native.sh OUTPUT_DIR ABI}
case "$abi" in
  x86_64) rust=x86_64-linux-android; cc=x86_64-linux-android26-clang; machine='Advanced Micro Devices X86-64' ;;
  arm64-v8a) rust=aarch64-linux-android; cc=aarch64-linux-android26-clang; machine='AArch64' ;;
  *) echo 'Unsupported test ABI' >&2; exit 2 ;;
esac
mkdir -p "$out"; out=$(cd "$out" && pwd)
ndk="${ANDROID_NDK_HOME:?}/toolchains/llvm/prebuilt/linux-x86_64/bin"
# The compression graph is independently gated; this does not clear the
# unrelated, blocked WebRTC/RakNet/auth graphs or permit player builds.
compression="$here/../../bedrock-nethernet-compression"
(cd "$compression" && cargo metadata --locked --format-version 1 --filter-platform "$rust" > "$out/compression-metadata.json")
python3 "$here/../../bedrock-transport/check-licenses.py" < "$out/compression-metadata.json"
(cd "$compression" && CARGO_TARGET_DIR="$out/cargo" cargo build --locked --release --target "$rust" --features fixture-compression)
"$ndk/$cc" -shared -Wl,--no-undefined -Wl,--exclude-libs,ALL \
  "$here/native-frames.c" "$out/cargo/$rust/release/libstarling_bedrock_compression_experiment.a" -llog -ldl -lm -o "$out/libnethernet_fixture.so"
"$ndk/llvm-readelf" -h "$out/libnethernet_fixture.so" | grep -F "$machine"
"$ndk/llvm-readelf" -Ws "$out/libnethernet_fixture.so" > "$out/symbols.txt"
grep -q 'Java_io_github_juanluci_starling_splitprobe_NativeFrames_encode' "$out/symbols.txt"
grep -q 'Java_io_github_juanluci_starling_splitprobe_NativeFrames_settings' "$out/symbols.txt"
grep -q 'Java_io_github_juanluci_starling_splitprobe_NativeSession_open' "$out/symbols.txt"
grep -q 'Java_io_github_juanluci_starling_splitprobe_NativeSession_receive' "$out/symbols.txt"
grep -q 'Java_io_github_juanluci_starling_splitprobe_NativeSession_plainReceive' "$out/symbols.txt"
