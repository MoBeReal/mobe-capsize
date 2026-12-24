#!/usr/bin/env bash
# Builds the Android app: android/MoBeCapsize.apk, for 64-bit ARM phones with Android 8 or
# later. GitHub runs this (.github/workflows/android.yml). It needs Rust with the
# aarch64-linux-android target, Java 17, and the Android SDK (ANDROID_HOME) with an NDK
# (ANDROID_NDK_HOME).
#
# To sign the app, set KEYSTORE (a file) and KEYSTORE_PASSWORD. Without them it gets a
# throwaway key: it runs, but can't update an app signed with another key. Set KEYSTORE_CERT
# too, to stop if the key isn't the one with that SHA-256 fingerprint.
set -euo pipefail
cd "$(dirname "$0")"

MIN_SDK=26
TARGET_SDK=35
latest() { ls -d "$1"/* | sort -V | tail -1; }
TOOLS="${ANDROID_BUILD_TOOLS:-$(latest "$ANDROID_HOME/build-tools")}"
JAR="${ANDROID_JAR:-$ANDROID_HOME/platforms/android-$TARGET_SDK/android.jar}"
test -f "$JAR" || { echo "Missing Android platform $TARGET_SDK: $JAR"; exit 1; }

# 0.4.0 becomes version code 400: every release needs a higher number than the last.
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' ../Cargo.toml | head -1)
IFS=. read -r MAJOR MINOR PATCH <<< "$VERSION"
CODE=$((MAJOR * 10000 + MINOR * 100 + PATCH))
echo "MoBe Capsize $VERSION (code $CODE), with $TOOLS"

rm -rf build && mkdir -p build/classes build/gen build/apk/lib/arm64-v8a

echo "- The game"
BIN="$(ls -d "$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/bin | head -1)"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$BIN/aarch64-linux-android$MIN_SDK-clang"
export CC_aarch64_linux_android="$CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER"
export AR_aarch64_linux_android="$BIN/llvm-ar"
# Newer phones use memory pages of 16 KB.
export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384"
# (Not --locked: the version of the game itself changes with every release.)
cargo build --release --target aarch64-linux-android --target-dir ../target
cp ../target/aarch64-linux-android/release/libcapsize.so build/apk/lib/arm64-v8a/

echo "- The app around it"
"$TOOLS/aapt2" compile --dir res -o build/res.zip
"$TOOLS/aapt2" link -o build/app.apk -I "$JAR" --manifest AndroidManifest.xml --java build/gen \
    --min-sdk-version $MIN_SDK --target-sdk-version $TARGET_SDK \
    --version-code $CODE --version-name "$VERSION" build/res.zip
javac -nowarn -source 8 -target 8 -Xlint:-options -classpath "$JAR" -d build/classes \
    java/*.java $(find build/gen -name '*.java')
"$TOOLS/d8" --release --min-api $MIN_SDK --lib "$JAR" --output build/apk $(find build/classes -name '*.class')
(cd build/apk && zip -q -0 ../app.apk lib/arm64-v8a/libcapsize.so && zip -q ../app.apk classes.dex)
"$TOOLS/zipalign" -f -P 16 4 build/app.apk build/aligned.apk

echo "- Signing"
if [ -z "${KEYSTORE:-}" ]; then
    echo "  No key given: using a throwaway one."
    KEYSTORE=build/throwaway.jks
    KEYSTORE_PASSWORD=throwaway
    keytool -genkeypair -keystore $KEYSTORE -storepass $KEYSTORE_PASSWORD -alias capsize \
        -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=MoBe Capsize test" 2>/dev/null
fi
export KEYSTORE_PASSWORD
"$TOOLS/apksigner" sign --ks "$KEYSTORE" --ks-pass env:KEYSTORE_PASSWORD \
    --out MoBeCapsize.apk build/aligned.apk
"$TOOLS/apksigner" verify --verbose MoBeCapsize.apk
if [ -n "${KEYSTORE_CERT:-}" ]; then
    "$TOOLS/apksigner" verify --print-certs MoBeCapsize.apk | grep -i "certificate SHA-256 digest: $KEYSTORE_CERT" > /dev/null ||
        { echo "error: the app isn't signed with the key that KEYSTORE_CERT names" >&2; exit 1; }
fi
ls -l MoBeCapsize.apk
