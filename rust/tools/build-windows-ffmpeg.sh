#!/usr/bin/env bash
set -euo pipefail

# Run on Linux with MinGW-w64 (GCC or llvm-mingw), pkg-config, and Make.
script=$(realpath "${BASH_SOURCE[0]}")
build=$(realpath -m "$1")
output=$(realpath -m "$2")
mkdir -p "$build" "$output/bin" "$output/source"
cd "$build"

ffmpeg=ffmpeg-8.1.4.tar.xz
lame=lame_3.100.orig.tar.gz
test -f "$ffmpeg" || curl -fLS --retry 3 "https://ffmpeg.org/releases/$ffmpeg" -o "$ffmpeg"
test -f "$lame" || curl -fLS --retry 3 "https://deb.debian.org/debian/pool/main/l/lame/$lame" -o "$lame"
sha256sum -c <<EOF
8155bdaf6640bfcec206d543a152832d1737a225eb64edf7d9e4f912f0f04bac  $ffmpeg
ddfe36cab873794038ae2c1210557ad34857a4b6bdc515785d1da9e175b1da1e  $lame
EOF

triplet=x86_64-w64-mingw32
prefix="$build/lame"
tar xf "$lame"
tar xf "$ffmpeg"
(
  cd lame-3.100
  ./configure --host="$triplet" --prefix="$prefix" --disable-shared --disable-frontend --disable-decoder
  make -j "${JOBS:-4}"
  make install
)
(
  cd ffmpeg-8.1.4
  export PKG_CONFIG_LIBDIR="$prefix/lib/pkgconfig"
  ./configure --arch=x86_64 --target-os=mingw32 --cross-prefix="$triplet-" \
    --enable-cross-compile --disable-autodetect --disable-network --disable-x86asm \
    --disable-debug --disable-doc --disable-ffplay --disable-ffprobe --disable-avdevice \
    --disable-encoders --enable-encoder=libmp3lame,pcm_s24le,flac,aac \
    --disable-muxers --enable-muxer=mp3,wav,flac,ipod \
    --extra-cflags="-I$prefix/include" --extra-ldflags="-L$prefix/lib" --enable-libmp3lame
  make -j "${JOBS:-4}" ffmpeg.exe
  "$triplet-strip" ffmpeg.exe
  install -m 755 ffmpeg.exe "$output/bin/ffmpeg.exe"
)

cp ffmpeg-8.1.4/COPYING.LGPLv2.1 "$output/COPYING.FFmpeg"
cp lame-3.100/COPYING "$output/COPYING.LAME"
cp "$ffmpeg" "$lame" "$output/source/"
cp "$script" "$output/source/build-windows-ffmpeg.sh"
printf '%s\n' \
  'FFmpeg 8.1.4 (https://ffmpeg.org/) with LAME 3.100 (https://lame.sourceforge.io/).' \
  'See COPYING.FFmpeg and COPYING.LAME. Source archives and build script are in source/.' \
  > "$output/NOTICE.txt"
