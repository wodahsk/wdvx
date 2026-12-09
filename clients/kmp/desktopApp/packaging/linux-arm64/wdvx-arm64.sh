#!/bin/sh
# Runs the wdvx uber JAR on ARM64 Linux (Debian / Raspberry Pi OS).
#
# Expected layout next to this script (portable package root):
#   lib/app/convx.jar          uber JAR built for Linux (any arch)
#   lib-arm64/*.jar            ARM64 Skiko and FFmpeg platform JARs
#                              (skiko-awt-runtime-linux-arm64,
#                               ffmpeg-<version>-linux-arm64) with versions
#                              matching the JAR's Compose/FFmpeg versions
#   jre-aarch64/bin/java       JRE 21 for ARM64 (or set JAVA_BIN / PATH java)
#   asoundrc-wdvx              scoped ALSA config (ALSA default -> PipeWire)
#
# Debian prerequisite for the audio fix: pipewire-alsa must be installed
# so the ALSA PipeWire plugin (libasound_module_pcm_pipewire.so) exists:
#   sudo apt install pipewire-alsa
# If the plugin was extracted from the package instead, place its modules
# in ./alsa-plugins/ and uncomment the ALSA_PLUGIN_DIR line below.
DIR="$(dirname "$(readlink -f "$0")")"
export DISPLAY="${DISPLAY:-:0}"
export WAYLAND_DISPLAY="${WAYLAND_DISPLAY:-wayland-0}"
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
# Route the ALSA default PCM to PipeWire for this process only.
export ALSA_CONFIG_PATH="/usr/share/alsa/alsa.conf:$DIR/asoundrc-wdvx"
# Uncomment when using an extracted pipewire-alsa plugin directory:
# export ALSA_PLUGIN_DIR="$DIR/alsa-plugins"
# The native Wayland EGL path can fail on Raspberry Pi vc4 hardware.
# Fall back to the X11 renderer with software Mesa (llvmpipe). Override
# these variables to try hardware rendering first.
export NUCLEUS_TAO_LINUX_RENDERER="${NUCLEUS_TAO_LINUX_RENDERER:-x11}"
export LIBGL_ALWAYS_SOFTWARE="${LIBGL_ALWAYS_SOFTWARE:-1}"
export MESA_LOADER_DRIVER_OVERRIDE="${MESA_LOADER_DRIVER_OVERRIDE:-llvmpipe}"
export GALLIUM_DRIVER="${GALLIUM_DRIVER:-llvmpipe}"
JAVA_BIN="${JAVA_BIN:-$DIR/jre-aarch64/bin/java}"
[ -x "$JAVA_BIN" ] || JAVA_BIN="java"
CP="$DIR/lib/app/convx.jar"
for jar in "$DIR"/lib-arm64/*.jar; do
    [ -e "$jar" ] && CP="$jar:$CP"
done
exec "$JAVA_BIN" -cp "$CP" \
  -Djpackage.app-version="${WDVX_VERSION:-0.4.2}" \
  com.convx.music.client.desktop.MainKt "$@"
