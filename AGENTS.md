# wdvx

Follow [AGENT_CONTRIBUTION_GUIDE.md](AGENT_CONTRIBUTION_GUIDE.md) when changing shared code.

After implementing and testing a requested change to wdvx, push it to `main` in the `wodahsk/wdvx` fork and publish the latest release with portable Linux and Windows packages. Write public documentation, GitHub metadata, and release notes in English.

Work in the existing checkout and update the installed packages in place. Keep previous versions on GitHub rather than creating duplicate local projects or retaining archived packages.

Use `v0.X.Y` tags during development. For major changes, increment `X` and reset `Y` to zero. For minor updates, increment only `Y`. Use `v1.0.0` when the user declares the app ready. Keep the desktop `packageVersion` aligned with the tag, without the leading `v`.
