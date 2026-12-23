# wdvx guide

wdvx is a Rust music player for local files. It needs no account, network connection, or Java runtime.

| | Complete | Lite |
| --- | --- | --- |
| Local library, search, albums, playlists, lyrics, History, and Charts | Yes | Yes |
| Priority queue, gapless playback, crossfade, and AutoMix | Yes | Yes |
| System media controls and audio conversion | Yes | Yes |
| Classic sidebar, glass mini player, and artwork-driven expanded player | Yes | No |
| Ten-band equalizer, sleep timer, appearance settings, and player editor | Yes | No |
| Player preset import/export and Windows file associations | Yes | No |

Choose **Complete** for the classic wdvx interface. **Lite** keeps the simpler interface and skips glass rendering, the equalizer, and the editor. Both editions use the same library format.

## Install

Get a portable archive from [GitHub Releases](https://github.com/wodahsk/wdvx/releases/latest). Choose the regular `wdvx-…` package for Complete or `wdvx-lite-…` for Lite.

- **Windows 10/11 x64:** Extract the ZIP and run `wdvx.exe` or `wdvx-lite.exe`. Complete includes an offline FFmpeg build for the converter and formats without a native decoder. With Lite, put your own `ffmpeg.exe` next to the app or on `PATH`.
- **Linux x64 / ARM64:** Extract the `.tar.gz` and run `./wdvx/wdvx` or `./wdvx-lite/wdvx-lite`. Use a 64-bit graphical desktop with OpenGL and ALSA. On PipeWire systems, install the ALSA PipeWire plugin (`pipewire-alsa` on Debian/Raspberry Pi OS). The system FFmpeg is needed for conversion and formats such as Opus.
- The Linux file chooser uses the desktop portal or Zenity. **Settings → Storage → Add path** works without a chooser. On Raspberry Pi OS, you can use XWayland if Wayland window creation fails: `env -u WAYLAND_DISPLAY -u WAYLAND_SOCKET ./wdvx/wdvx`.
- **Android 8.0+ (64-bit ARM or x86):** Install `wdvx-android.apk` for Complete or `wdvx-lite-android.apk` for Lite. The editions have separate libraries and can be installed side by side. For an emulator, use `adb install -r wdvx-android.apk`.

### On Android

Open **Local Music** and choose **Add music folder** or **Add files**. wdvx keeps a private copy so it can play your music offline. **Rescan** refreshes registered folders, including local lyrics beside a song. Removing a folder from the library leaves the original files on the device. Audio conversion saves to a folder you choose in Android's file picker.

Use the top-left menu to browse the library. In Complete, tap the mini player's title or cover to expand it. Android replaces desktop window and file controls with touch navigation and the system file picker. **Share playback with Android** enables system media controls and background playback. The app has no Internet permission.

## Library

Add a folder from **Local Music**, drop audio files into the window, or open the executable with file paths. After adding files to a registered folder, use **Rescan**. Removing a folder from the library leaves its files on disk.

Open **Albums** for albums built from file tags, or create your own with **New album**. The playlist and album menus can append an entire selection to a playlist or to the queue. Manually queued tracks come before the rest of the current album or playlist. Playlist covers use up to four distinct track covers unless you choose a custom image.

**History** shows the most recent play time for each track. **Charts** shows minutes, plays, and counts of songs, artists, and albums, with calendar-week (Monday start), month, year, and all-time views.

## Playback and customization

- Click the track title in Complete's floating player to expand it. The player controls open the queue and lyrics. Lyrics come from embedded tags or `.lrc` and `.txt` files beside the audio file.
- Use **Settings → Playback** for crossfade, adaptive AutoMix, and the equalizer. The expanded player's **Playback options** menu includes the sleep timer. Use **Settings → Lyrics** for text size and timing offset.
- **Settings → Appearance** controls theme, accent, colors, fonts, sidebar size, and glass. Glass needs OpenGL 3; a tinted surface is used on older drivers. Under **Player**, reorder or hide sections, choose a wide or stacked layout, place stickers, replace media-control icons, or import/export a `.convxpreset`.
- **Settings → Desktop** can share playback with the system (MPRIS on Linux and SMTC on Windows). External scrobblers are separate applications. On Windows, you can also register wdvx as a candidate for the default audio player.
- **Settings → Audio Converter** converts files to MP3, WAV, FLAC, or M4A. It leaves the source in place and avoids overwriting output files.

## Move a desktop library from v0.4.2

Close the Java app and use **Settings → Storage → Import wdvx 0.4.2**. The source is usually `~/.local/share/convx` on Linux or `%APPDATA%\Convx` on Windows. Import reads the original profile and retains music paths, playlists, custom albums, favourites, History, and Charts. An empty Rust profile also imports playback and appearance settings. Entries with no local file are skipped; no audio is downloaded.

Back up `library.json` along with `artwork`, `player-assets`, and `fonts` if present. Data lives at `$XDG_DATA_HOME/wdvx-rust` (default `~/.local/share/wdvx-rust`) or `%LOCALAPPDATA%\wdvx-rust`. Set `WDVX_RUST_DATA_DIR` to use a separate folder. Close one edition before opening the other with the same profile.

## Build

Use a recent stable Rust toolchain. On Debian, install `build-essential`, `pkg-config`, and `libasound2-dev`.

```sh
cargo test --locked
cargo build --release --locked
cargo build --release --locked --no-default-features  # Lite
```

The executable is `target/release/wdvx-rust` (or `wdvx-rust.exe` on Windows). The Linux release binaries are linked against a Debian 12 sysroot. A cross-build requires the matching Rust target, linker, and system libraries.

The [Rust packages workflow](https://github.com/wodahsk/wdvx/actions/workflows/rust-packages.yml) builds all six portable archives. Windows Complete includes FFmpeg and LAME notices, source archives, and the build script in its `ffmpeg` directory.

See [LICENSE](LICENSE) and [NOTICE](NOTICE) for licensing and credits.

### Build the Android APKs

On an x86-64 Linux build machine, install JDK 17 or newer, the Android command-line tools, Make, a C toolchain, Python 3, `pkg-config`, and OpenSSL. Set `ANDROID_HOME` to the SDK location, then run:

```sh
sdkmanager 'platforms;android-36' 'build-tools;36.0.0' 'ndk;28.2.13676358'
rustup target add aarch64-linux-android x86_64-linux-android
bash tools/build-android.sh complete
bash tools/build-android.sh lite
```

Find the signed APKs in `target/android/`. By default the build creates a private signing key in `~/.config/wdvx-android-signing/`. Back it up to sign later updates with the same key. Each APK includes an offline FFmpeg build for audio decoding and conversion; the release provides its source archives, and [`tools/build-android-ffmpeg.sh`](tools/build-android-ffmpeg.sh) builds them with the NDK.
