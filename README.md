<div align="center">
  <img src="assets/wdvx-banner.svg" width="1000" alt="wdvx — Your music, your rhythm">
  <h1>wdvx</h1>
  <p><strong>Offline music for Linux and Windows, built in Rust.</strong></p>
  <p><a href="https://github.com/wodahsk/wdvx/releases/latest">Download</a> · <a href="rust/README.md">Desktop guide</a> · <a href="LICENSE">License</a></p>
</div>

wdvx plays music from your own folders without an account or Internet connection. It has local search, automatic and custom albums, playlists with covers, a priority queue, embedded and sidecar lyrics, listening history, and Charts.

## Choose an edition

| Edition | Best for |
| --- | --- |
| **Complete** (`wdvx-…`) | The classic desktop layout, glass mini player, full player, equalizer, sleep timer, appearance controls, and player editor. |
| **Lite** (`wdvx-lite-…`) | The local library and playback tools in a simpler interface for low-power machines. |

Both editions are available for **Linux x64**, **Linux ARM64** (including 64-bit Raspberry Pi OS), and **Windows x64**. Extract the archive and run the executable. See the [desktop guide](rust/README.md) for Linux audio dependencies and details of the converter, media controls, and data storage.

## Upgrading

Rust is the desktop application from **v0.5.0** onward. In **Settings → Storage → Import wdvx 0.4.2**, you can import your local library, playlists, and listening data without modifying the Java profile. Existing Rust profiles can be opened directly. The last Java packages and their source are still available at [v0.4.2](https://github.com/wodahsk/wdvx/releases/tag/v0.4.2).

## Build

```sh
cd rust
cargo test --locked
cargo build --release --locked
cargo build --release --locked --no-default-features  # Lite
```

wdvx began as a desktop fork of [Convx](https://github.com/cosmictaserdev-creator/Convx), created by [Aryan (Cosmic Taser)](https://github.com/cosmictaserdev-creator) and contributors. See [NOTICE](NOTICE) and [GPL-3.0](LICENSE).
