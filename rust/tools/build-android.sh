#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."
sdk=${ANDROID_HOME:-"$HOME/Android/Sdk"}
export ANDROID_NDK_HOME=${ANDROID_NDK_HOME:-"$sdk/ndk/28.2.13676358"}
llvm="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"
tools="$sdk/build-tools/36.0.0"
platform="$sdk/platforms/android-36/android.jar"
cache=${WDVX_ANDROID_BUILD_DIR:-"$HOME/.cache/wdvx-android-build"}
edition=${1:-complete}
if [[ $# -gt 0 ]]; then shift; fi
if [[ $# -eq 0 ]]; then set -- x86_64 arm64-v8a; fi

features=()
case "$edition" in
    complete) name=wdvx; package=com.wdvx.player; label=wdvx ;;
    lite)
        name=wdvx-lite; package=com.wdvx.player.lite; label='wdvx Lite'
        features=(--no-default-features)
        ;;
    *) printf 'Choose complete or lite\n' >&2; exit 1 ;;
esac
version=$(sed -n '/^version = "/{s/^version = "\(.*\)"$/\1/p;q;}' Cargo.toml)
IFS=. read -r major minor patch <<< "$version"
version_code=$((major * 10000 + minor * 100 + patch))
target_dir=$(realpath -m "${CARGO_TARGET_DIR:-target}")
export CARGO_TARGET_DIR="$target_dir"
output="$target_dir/android"
mkdir -p "$output"
work=$(mktemp -d "$output/build.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
mkdir -p "$work"/{classes,dex,res/drawable-nodpi,res/values,assets,lib}

for abi in "$@"; do
    case "$abi" in
        x86_64) target=x86_64-linux-android ;;
        arm64-v8a) target=aarch64-linux-android ;;
        *) printf 'Unsupported Android ABI: %s\n' "$abi" >&2; exit 1 ;;
    esac
    compiler="${target//-/_}"
    ffmpeg="$cache/native/$abi/libwdvx_ffmpeg.so"
    if [[ ! -f "$ffmpeg" ]]; then
        bash tools/build-android-ffmpeg.sh "$abi" "$cache/ffmpeg" "$cache/native/$abi"
    fi
    env "CC_$compiler=$llvm/${target}26-clang" "AR_$compiler=$llvm/llvm-ar" \
        "CARGO_TARGET_${compiler^^}_LINKER=$llvm/${target}26-clang" \
        cargo rustc --release --locked --lib --target "$target" "${features[@]}" --crate-type cdylib
    mkdir "$work/lib/$abi"
    "$llvm/llvm-strip" -o "$work/lib/$abi/libwdvx_rust.so" "$target_dir/$target/release/libwdvx_rust.so"
    cp "$ffmpeg" "$work/lib/$abi/"
done

cp assets/wdvx.png "$work/res/drawable-nodpi/wdvx.png"
printf '<resources><string name="app_name">%s</string></resources>\n' "$label" > "$work/res/values/strings.xml"
cp LICENSE NOTICE "$work/assets/"
if [[ "$edition" == complete ]]; then
    cp assets/INTER-LICENSE.txt assets/LUCIDE-LICENSE.txt "$work/assets/"
fi
tar xOf "$cache/ffmpeg/ffmpeg-8.1.4.tar.xz" ffmpeg-8.1.4/COPYING.LGPLv2.1 > "$work/assets/COPYING.FFmpeg"
tar xOf "$cache/ffmpeg/lame_3.100.orig.tar.gz" lame-3.100/COPYING > "$work/assets/COPYING.LAME"
javac -source 11 -target 11 -classpath "$platform" -d "$work/classes" android/java/com/wdvx/player/*.java
mapfile -t classes < <(find "$work/classes" -name '*.class')
"$tools/d8" --min-api 26 --lib "$platform" --output "$work/dex" "${classes[@]}"
"$tools/aapt2" compile --dir "$work/res" -o "$work/res.zip"
"$tools/aapt2" link -I "$platform" --manifest android/AndroidManifest.xml \
    --rename-manifest-package "$package" --min-sdk-version 26 --target-sdk-version 36 \
    --version-code "$version_code" --version-name "$version" -A "$work/assets" \
    -o "$work/app.apk" "$work/res.zip"
python3 - "$work" <<'PY'
from pathlib import Path
import sys
from zipfile import ZIP_DEFLATED, ZIP_STORED, ZipFile

root = Path(sys.argv[1])
with ZipFile(root / "app.apk", "a") as apk:
    apk.write(root / "dex/classes.dex", "classes.dex", compress_type=ZIP_DEFLATED)
    for library in sorted((root / "lib").glob("*/*.so")):
        apk.write(library, library.relative_to(root), compress_type=ZIP_STORED)
PY

signing=${WDVX_ANDROID_SIGNING_DIR:-"$HOME/.config/wdvx-android-signing"}
install -d -m 700 "$signing"
keystore="$signing/wdvx.p12"
password="$signing/password"
if [[ ! -f "$keystore" ]]; then
    if [[ ! -f "$password" ]]; then
        (umask 077; openssl rand -base64 32 > "$password")
    fi
    keytool -genkeypair -keystore "$work/wdvx.p12" -alias wdvx -keyalg RSA -keysize 3072 \
        -validity 10000 -dname "CN=wdvx" -storepass:file "$password"
    install -m 600 "$work/wdvx.p12" "$keystore"
fi
"$tools/zipalign" -P 16 -f 4 "$work/app.apk" "$work/aligned.apk"
"$tools/apksigner" sign --ks "$keystore" --ks-key-alias wdvx --ks-pass "file:$password" \
    --v4-signing-enabled false --out "$work/signed.apk" "$work/aligned.apk"
"$tools/apksigner" verify "$work/signed.apk"
apk="$output/$name-android.apk"
mv -f -- "$work/signed.apk" "$apk"
printf '%s\n' "$apk"
