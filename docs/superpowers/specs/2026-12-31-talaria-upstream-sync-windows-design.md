# Talaria: follow Arke and build for Windows x64

Approved in outline on 2026-12-31. Two parts, done in this order, each with its own plan.

## Part 1: follow Koimsurai/Arke

- `main` is an exact copy of `upstream/main`. No fork changes go there.
- The fork's branch `macos` is renamed to `talaria` (default branch). Every place that names
  `macos` as a branch changes with it: workflow triggers, `docs/macos-release.md`, links.
- Upstream is taken over per release tag `vX.Y.Z` (not release candidates, not single commits):
  branch `sync/vX.Y.Z` from `talaria`, merge the tag (merge, not rebase), pull request, build, merge.
- A scheduled workflow runs daily. When upstream has a newer stable tag than `talaria` contains, it
  opens one issue for that tag with the steps to merge it. GitHub Issues must be enabled for this.
  The merge itself (update `main`, sync branch, pull request) is done by hand or in a Claude session.
- The workflow does not push or merge: GitHub's default token may not push changes to workflow
  files, which upstream releases can contain. A personal access token would allow it; we do without.
- Upstream's own workflows stay disabled. Its `v*` tags are not pushed to the fork.
- A check build for pull requests into `talaria` (macOS and Windows, unsigned, tests) has no access
  to the signing secrets.

Done when: a new upstream release appears as an issue without any action by hand.

## Part 2: Talaria for Windows x64 (for testing only)

The Windows build exists to test the fork. For installing on Windows the documentation always
points to the original, https://github.com/Koimsurai/Arke/releases/latest. The Windows setup is
kept as a workflow artifact and is not attached to public releases.

### Identity
On Windows too, the build is Talaria and can be installed beside Arke without either touching the
other. All of these get Talaria's own value: name and logo, installer AppId, install folder, data
folders, taskbar AppUserModelID, pipe and single-instance names, the COM class for "Open folders
in Arke", the search service, uninstall entry, autostart entry. The plan starts with a complete
inventory of these. Internal crate and binary names stay `arke` where the user does not see them.
Tests keep running as Arke, as they do today. About keeps the Koimsurai copyright, says that this is
a modified version, and links to the fork's source.

Settings and logs stay where Arke keeps them (per user), under Talaria's name. This keeps upstream
merges simple and is an exception to the portable-folder rule for new Rust projects.

### Build and release
- Only `talaria-<version>-x64-setup.exe` (Inno Setup) and its SHA-256. No ARM, no bare exe.
- Version: `<upstream version>.<commit count>`, the same as macOS.
- Releases hold the macOS files only. The Windows version check reads the same `version.json`.
- The setup is not signed: Windows SmartScreen warns when it is run.

### Version check
- Settings > About has **Check for updates**. It reads
  `https://github.com/pascalgroner/Talaria/releases/latest/download/version.json` over HTTPS.
- Shows: up to date; a newer version with a link to its release page; or why the check failed.
- Only links into the fork's own releases are opened. The request carries no user data.
- No check at start-up or on a timer, no download, no self-install on Windows. Settings that only
  make sense for automatic updates are hidden there. macOS behaviour is unchanged.

### Documentation and testing
- `manual/` is started with shared and Windows pages (install, SmartScreen, update check, uninstall).
- `test-run.ps1` starts the newest test build with its own settings folder and follows the log.
- Automated: unit tests for the version file on Windows and for the Windows names; the workflow
  checks that the setup installs silently, the program prints its version, and uninstall works.
- By hand on a Windows PC: install beside Arke, open folders, search, update check, uninstall.

## Part 3: public macOS releases
- Every push to `talaria` builds the DMG and the zipped app, both holding the signed and notarised
  app (the DMG is signed and notarised too).
- The notary login is renewed with an app-specific password for Talaria, entered by the owner as
  the secret `APPLE_APP_PASSWORD`. Keychain and profile names change from `arke` to `talaria`.
- Releases are public: repository variable `MACOS_PUBLISH` = `true`, release by tag `mac-v*` or
  run by hand, never a draft. Verified after publishing without being signed in.

## Out of scope
ARM64, code signing for Windows, self-update on Windows, Linux, changes to the About page beyond
what is listed.
