#!/usr/bin/env bash
set -euo pipefail

abi=$1
build=$(realpath -m "$2")
output=$(realpath -m "$3")
ndk=${ANDROID_NDK_HOME:?Set ANDROID_NDK_HOME to the Android NDK directory}
llvm="$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin"
case "$abi" in
    x86_64) triplet=x86_64-linux-android; arch=x86_64 ;;
    arm64-v8a) triplet=aarch64-linux-android; arch=aarch64 ;;
    *) printf 'Unsupported Android ABI: %s\n' "$abi" >&2; exit 1 ;;
esac

mkdir -p "$build/$abi" "$output"
cd "$build"
ffmpeg=ffmpeg-8.1.4.tar.xz
lame=lame_3.100.orig.tar.gz
test -f "$ffmpeg" || curl -fLS --retry 3 "https://ffmpeg.org/releases/$ffmpeg" -o "$ffmpeg"
test -f "$lame" || curl -fLS --retry 3 "https://deb.debian.org/debian/pool/main/l/lame/$lame" -o "$lame"
sha256sum -c <<EOF
8155bdaf6640bfcec206d543a152832d1737a225eb64edf7d9e4f912f0f04bac  $ffmpeg
ddfe36cab873794038ae2c1210557ad34857a4b6bdc515785d1da9e175b1da1e  $lame
EOF

tar xf "$lame" -C "$abi"
tar xf "$ffmpeg" -C "$abi"
cd "$abi"
prefix="$PWD/lame"
cc="$llvm/${triplet}26-clang"
jobs=${JOBS:-4}
(
    cd lame-3.100
    CC="$cc" AR="$llvm/llvm-ar" RANLIB="$llvm/llvm-ranlib" CFLAGS="-O2 -fPIC" \
        ./configure --host="$triplet" --prefix="$prefix" --disable-shared \
        --disable-frontend --disable-decoder
    make -j "$jobs"
    make install
)
(
    cd ffmpeg-8.1.4
    export PKG_CONFIG_LIBDIR="$prefix/lib/pkgconfig"
    ./configure --arch="$arch" --target-os=android --enable-cross-compile \
        --cc="$cc" --ar="$llvm/llvm-ar" --ranlib="$llvm/llvm-ranlib" \
        --nm="$llvm/llvm-nm" --strip="$llvm/llvm-strip" \
        --disable-autodetect --disable-network --disable-x86asm --disable-debug \
        --disable-doc --disable-ffplay --disable-ffprobe --disable-avdevice \
        --disable-everything --enable-protocol=file,pipe \
        --enable-demuxer=aac,ac3,aiff,amr,ape,asf,caf,eac3,flac,matroska,mov,mp3,mpc,mpc8,ogg,rm,tta,wav,wv \
        --enable-decoder='aac,ac3,adpcm*,alac,amrnb,amrwb,ape,cook,eac3,flac,mp2*,mp3*,mpc7,mpc8,opus,pcm*,qdm2,ra_144,ra_288,speex,tta,vorbis,wavpack,wma*' \
        --enable-parsers --enable-filter=aformat,anull,aresample \
        --enable-encoder=libmp3lame,pcm_s24le,flac,aac --enable-muxer=mp3,wav,flac,ipod \
        --extra-cflags="-I$prefix/include" --extra-ldflags="-L$prefix/lib -fPIE -pie" \
        --enable-libmp3lame
    make -j "$jobs" ffmpeg
    "$llvm/llvm-strip" ffmpeg
    # Android extracts executable, read-only code from the APK's lib directory.
    install -m 755 ffmpeg "$output/libwdvx_ffmpeg.so"
)
