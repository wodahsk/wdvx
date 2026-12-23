<div align="center">
  <img src="assets/wdvx-banner.svg" width="1000" alt="wdvx — Your music, your rhythm">
  <h1>wdvx</h1>
  <p><strong>Offline music for Linux, Windows, and Android, built in Rust.</strong></p>
  <p><a href="https://github.com/wodahsk/wdvx/releases/latest">Download</a> · <a href="rust/README.md">User guide</a> · <a href="LICENSE">License</a></p>
</div>

wdvx plays music from your own folders without an account or Internet connection. It has local search, automatic and custom albums, playlists with covers, a priority queue, embedded and sidecar lyrics, listening history, and Charts.

## Choose an edition

| Edition | Best for |
| --- | --- |
| **Complete** (`wdvx-…`) | The classic desktop layout, glass mini player, full player, equalizer, sleep timer, appearance controls, and player editor. |
| **Lite** (`wdvx-lite-…`) | The local library and playback tools in a simpler interface for low-power machines. |

Both editions are available for **Linux x64**, **Linux ARM64** (including 64-bit Raspberry Pi OS), **Windows x64**, and **Android**. On desktop, extract the archive and run the executable. On Android 8.0 or later, install the APK on a 64-bit ARM or x86 device. See the [user guide](rust/README.md) for installation and storage details.

## Upgrading

Rust is the desktop application from **v0.5.0** onward. In **Settings → Storage → Import wdvx 0.4.2**, you can import your local library, playlists, and listening data without modifying the Java profile. Existing Rust desktop profiles can be opened directly.

## Build

The application source is in [`rust/`](rust/); the Kotlin tree is the historical base kept for reference.

```sh
cd rust
cargo test --locked
cargo build --release --locked
cargo build --release --locked --no-default-features  # Lite
```

wdvx began as a desktop fork of [Convx](https://github.com/cosmictaserdev-creator/Convx), created by [Aryan (Cosmic Taser)](https://github.com/cosmictaserdev-creator) and contributors. See [NOTICE](NOTICE) and [GPL-3.0](LICENSE).
