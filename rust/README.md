# wdvx for Linux in Rust

This is a separate Rust port of the local desktop player in [wdvx v0.4.2](https://github.com/wodahsk/wdvx/releases/tag/v0.4.2). It runs without Java: the release is a single native binary (about 24 MB on ARM64) instead of a bundled JRE plus application JAR, which makes it a lighter alternative for Linux laptops and single-board computers such as the Raspberry Pi 4.

## Status: incomplete, but more optimized

**This Rust port is incomplete.** It is an alternative, work-in-progress implementation, not a full replacement for the Java build yet. It is, however, more optimized for low-power Linux machines: one native binary with no JVM to install or start, built and tested on a Raspberry Pi 4 where the Java package needs heavy software rendering.

Still missing or simplified compared with the Java build:

- Equalizer, custom player editor, network shares, and modules.
- Direct Last.fm login (share playback via MPRIS and let Pano Scrobbler handle Last.fm instead).
- AutoMix is a lighter implementation than the Java smart renderer: analysis-based equal-power transitions without tempo stretching (WSOLA), bass swap, or filter sweeps, degrading to a plain crossfade when analysis is unavailable.
- The interface is new and still evolving; expect rough edges.

For the complete feature set, use the Java desktop build (wdvx v0.4.2). Use this Rust port if you want the lighter native build or want to help develop the port.

## Run on Linux ARM64

Extract `wdvx-rust-linux-arm64.tar.gz` and run `./wdvx-rust/wdvx-rust` from the extraction folder. The binary was built against Debian 12 ARM64's libraries. Use a 64-bit OS and a graphical desktop with OpenGL, ALSA and its system-default output. On PipeWire systems, `pipewire-alsa` provides the ALSA default route. The native chooser uses the desktop portal or Zenity; **Settings → Music folders → Add path** also works without a chooser.

If a Wayland driver cannot open the window, try XWayland from a desktop that provides it:

```sh
env -u WAYLAND_DISPLAY -u WAYLAND_SOCKET ./wdvx-rust/wdvx-rust
```

Install `ffmpeg` to use the audio converter and play formats the native decoder does not support, such as Opus.

## Library and playback

- Add folders or files, drop audio files into the window, or pass audio paths on the command line. Search by title, artist or album.
- Right-click a song, album or playlist for **Add to Queue** or choose it on the album or playlist page. Manual additions play before the rest of the active album or playlist.
- The app supports favourites, custom albums, playlist covers, listening history, and weekly, monthly, yearly and all-time Charts. Open **Lyrics** for embedded lyrics or nearby `.lrc` / `.txt` files.
- Enable **Share playback with the desktop** in Settings for MPRIS controls and external scrobblers, such as Pano Scrobbler.

Close v0.4.2 before using **Settings → Import wdvx 0.4.2**. The default source is `~/.local/share/convx` (or `$XDG_DATA_HOME/convx`). Import copies local library records, playlists, favourites, history and Charts to the Rust index. Entries that only referenced an online stream have no playable local file. Media stays in its existing location, so old paths must be accessible on this machine.

The Rust index is `~/.local/share/wdvx-rust/library.json` (or `$XDG_DATA_HOME/wdvx-rust/library.json`). `WDVX_RUST_DATA_DIR` overrides the Rust data folder. Import does not write to the old profile.

This port uses a new interface. See **Status** above for the current feature gaps compared with the Java build.

## Windows

Extract `wdvx-rust-windows-x64.zip` and run `wdvx-rust.exe` from the extracted folder. The package bundles a static `ffmpeg.exe` (under `ffmpeg/bin/`) for the audio converter and formats without a native decoder, so no system FFmpeg install is needed. **The Windows build is currently tested only under Wine, not on a real Windows installation.** Data lives in `%LOCALAPPDATA%\wdvx-rust` (or `$WDVX_RUST_DATA_DIR`).

Desktop media-session sharing (MPRIS) is not wired up on Windows yet: the Settings toggle will report that it is unavailable on this platform, and external scrobblers should read playback from the Java build's Windows media session instead. Everything else (library, playback, converter, import) works the same.

To cross-build from Linux, install `cargo-xwin` and run `cargo xwin build --release --target x86_64-pc-windows-gnu`; on Windows, a plain `cargo build --release` with a recent stable toolchain works.

## Build from source

Use a recent stable Rust toolchain. On Debian, install `build-essential`, `pkg-config`, and the development libraries for ALSA, Wayland, X11, EGL/GL, GTK 3, and D-Bus (`libasound2-dev`, `libwayland-dev`, `libxkbcommon-dev`, `libegl-dev`, `libglvnd-dev`, `libglx-dev`, `libx11-dev`, `libxext-dev`, `libgtk-3-dev`, `libglib2.0-dev`, `libcairo2-dev`, `libpango1.0-dev`, `libharfbuzz-dev`, `libfontconfig-dev`, `libfreetype-dev`, `libgdk-pixbuf-2.0-dev`, `libatk1.0-dev`, `libdbus-1-dev`). At runtime, `pipewire-alsa` is recommended so the ALSA default output goes through PipeWire; the portable packages also ship a scoped `asoundrc-wdvx` next to the binary, which the app loads automatically to route its default ALSA output to PipeWire.

```sh
cargo test --locked
cargo build --release --locked
./target/release/wdvx-rust
```

Run the same commands on the ARM64 machine for a native build. For a cross-build, install the `aarch64-unknown-linux-gnu` Rust target and configure an ARM64 linker and ARM64 ALSA development libraries.

License: GPL-3.0. See `LICENSE` and `NOTICE`.
