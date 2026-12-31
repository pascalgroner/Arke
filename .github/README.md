<!-- GitHub shows this page instead of ../README.md, which stays as upstream wrote it. -->

<p align="center"><img src="../crates/app/assets/brand/talaria.svg" width="96" alt="Talaria logo"></p>

# Talaria

A file explorer for macOS, written in Rust. Talaria is **based on [Arke](https://github.com/Koimsurai/Arke)**:
a modified version (Copyright © 2026 Koimsurai, AGPL-3.0, changed from 2026-12-29 on by P. Groner). It is not
official and not supported by Koimsurai. Questions about Talaria go to info@pv-groner.ch.

## What's new in 0.15.2.2990

The first public release for macOS: Finder functions (Quick Look, Services, Spotlight, aliases), sharing and AirDrop,
SMB and WebDAV shares, thumbnails for videos and PDFs, and its own updates. All in the
[release notes](../docs/talaria-release-notes.md).

## Download

**macOS:** [**Latest release**](https://github.com/pascalgroner/Talaria/releases/latest): open the DMG and drag
Talaria into Applications. The app is signed and notarised, universal (Apple silicon and Intel), macOS 13 or newer. An
installed copy [updates itself](../docs/macos.md#updates).

**Windows:** always install the original Arke, from
[Koimsurai/Arke releases](https://github.com/Koimsurai/Arke/releases/latest). Windows builds made by this fork are
for testing only; do not install them for daily use. Linux is there too, as a preview.

## Build and start on a Mac

You need [Rust](https://rustup.rs) and Xcode's command line tools. On the `talaria` branch:

```bash
./test-run.sh --build
```

## Documentation

- [Talaria, based on Arke](../docs/macos.md): what the port adds, how it differs from Windows, what is missing compared with Finder
- [Keyboard guide](../docs/keyboard.md#on-macos)
- [The original README](../README.md): what Arke does, on Windows

The port is unfinished. Try it on copies of files you care about first.

## License

[AGPL-3.0](../LICENSE) with the additional terms in [NOTICE](../NOTICE). The Arke name and logo belong to their
owner ([TRADEMARK.md](../TRADEMARK.md)).
