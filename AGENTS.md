# wdvx

Build the offline desktop application from `rust/`. Complete is the default Cargo feature set; Lite uses `--no-default-features`. Keep common library and playback behavior shared. Follow [AGENT_CONTRIBUTION_GUIDE.md](AGENT_CONTRIBUTION_GUIDE.md) when changing historical Kotlin or Android code.

Run `cargo fmt --check` and test both editions. Push tested releases to `main` in `wodahsk/wdvx` and publish portable packages for Linux x64, Linux ARM64, and Windows x64. Write public documentation, GitHub metadata, and release notes in English.

Work in the existing checkout and update the installed packages in place. Keep previous versions on GitHub rather than creating duplicate local projects or retaining archived packages.

Use `v0.X.Y` tags during development. For major changes, increment `X` and reset `Y` to zero. For minor updates, increment only `Y`. Use `v1.0.0` when the user declares the app ready. Match the version in `rust/Cargo.toml` to the tag, without the leading `v`.
