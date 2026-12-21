# Contributing to wdvx

The offline Linux and Windows app is in [`rust/`](../rust/). See the [desktop guide](../rust/README.md) for dependencies and build instructions. Follow the [Code of Conduct](../CODE_OF_CONDUCT.md).

Before submitting a change, run `cargo fmt --check`, `cargo test --locked`, and `cargo test --locked --no-default-features` from `rust/`. Verify UI or playback changes in the app, and mention the platforms and editions you tested in the pull request.

The [Rust packages workflow](workflows/rust-packages.yml) builds the six portable archives. Release notes and public documentation are written in English. The Kotlin desktop app is available at the [v0.4.2 tag](https://github.com/wodahsk/wdvx/tree/v0.4.2).
