<!-- GitHub shows this page instead of ../README.md, which stays as upstream wrote it. -->

# Arke for macOS (unofficial fork)

A macOS port of [Arke](https://github.com/Koimsurai/Arke), the file explorer by Koimsurai, written in Rust.
This is a modified version (Copyright © 2026 Koimsurai, AGPL-3.0, changed from 2026-12-29 on). It is not
official and not supported by Koimsurai.

## Download

**macOS:** [**Latest release**](https://github.com/pascalgroner/Arke/releases/latest): open the DMG and drag
Arke into Applications. The app is signed and notarised, universal (Apple silicon and Intel), macOS 13 or newer. An
installed copy [updates itself](../docs/macos.md#updates). If the release page is empty, nothing is published yet:
build from source as below.

**Windows:** use the original, from
[Koimsurai/Arke releases](https://github.com/Koimsurai/Arke/releases/latest). This fork makes no Windows builds.
Linux is there too, as a preview.

## Build and start on a Mac

You need [Rust](https://rustup.rs) and Xcode's command line tools. On the `macos` branch:

```bash
./test-run.sh --build
```

## Documentation

- [Arke on macOS](../docs/macos.md): what the port adds, how it differs from Windows, what is missing compared with Finder
- [Keyboard guide](../docs/keyboard.md#on-macos)
- [The original README](../README.md): what Arke does, on Windows

The port is unfinished. Try it on copies of files you care about first.

## License

[AGPL-3.0](../LICENSE) with the additional terms in [NOTICE](../NOTICE). The Arke name and logo belong to their
owner ([TRADEMARK.md](../TRADEMARK.md)).
