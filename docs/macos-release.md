# Plan: signed macOS downloads built by CI

A universal `Talaria.app` and a DMG, signed with a Developer ID and notarised by Apple, attached to a release of
this fork, which installed copies update themselves from. The workflow does all of it; publishing stays switched
off until the owner turns it on.

## The build on GitHub

`.github/workflows/release-macos.yml` runs on a push to `macos` (not for documentation alone), on a `mac-v*` tag and
by hand (Actions › release-macos). It builds for Apple silicon and Intel, signs, notarises and checks the app and the
DMG. The signing key is added only after the build, in a keychain that is removed at the end.

The version is `<version in Cargo.toml>.<number of commits>`, for example `0.15.2.1234`, so each release is newer
than the one before without editing a file.

With the repository variable `MACOS_PUBLISH` set to `true`, the files can be downloaded from the run, and a `mac-v*`
tag or a run by hand makes a release, marked as latest:

| File | For |
| --- | --- |
| `Talaria-<version>-macos.dmg` | people installing it |
| `talaria-<version>-macos.zip` and `.sha256` | installed copies updating themselves |
| `version.json` | the update check: version, date, release page, size. Written by the build, never by hand |
| `SHA256SUMS` | checking a download |

A push to `macos` only builds and checks. Publishing needs `MACOS_PUBLISH`, which is unset.

To release: Actions › release-macos › Run workflow on `macos`. Then check that the release is marked latest and has
the files above, and that an installed older copy finds it (**Settings › About › Check for updates**).

The other workflows are the original project's (Windows and Linux); keep them disabled on the fork.

## Build a signed DMG on your own Mac

```bash
packaging/macos/build-dmg.sh
```

It builds `target/macos/Talaria.app` and a DMG, signed with the keychain's Developer ID Application certificate and
with the ID `io.github.pascalgroner.Talaria`. Set `MACOS_NOTARY_PROFILE` to have Apple notarise both. It builds for
Intel too when `x86_64-apple-darwin` is installed (`rustup target add x86_64-apple-darwin`).

## Clean up build output

```bash
packaging/macos/clean.sh --dry-run
```

Without `--dry-run` it removes the packaging's working files and cargo's incremental data; with `--all` also the
compiled programs and the DMG. Sources, settings and logs stay.

## Naming

The app is **Talaria**, with its own logo and ID, as the original developer asked (2026-12-30): published builds use
their own name and logo, and "based on Arke" with a link back is fine. Trademark registers have not been searched.

## Decisions before anything is published

| Decision | Why |
| --- | --- |
| Apple Developer Program membership | Paid yearly; required for a Developer ID certificate and notarising |
| Publisher name shown by macOS | It is the name on the certificate |

## Prerequisites on Apple's side (once, by the account holder)

1. Join the [Apple Developer Program](https://developer.apple.com/programs/enroll/) with two-factor authentication.
2. Note the Team ID (membership details).
3. Make a certificate request in Keychain Access and create a
   [**Developer ID Application**](https://developer.apple.com/help/account/certificates/create-developer-id-certificates/)
   certificate from it.
4. Export certificate and key as a password-protected `.p12` and keep a copy in a password manager.
5. Create an [app-specific password](https://support.apple.com/en-us/102654) for the notary service.

## GitHub settings

One variable and four secrets, set with `gh secret set NAME`, which asks for the value without showing it.
Never put any of them into the repository.

| Name | Kind | Holds |
| --- | --- | --- |
| `MACOS_SIGN_IDENTITY` | variable | The certificate's full name |
| `MACOS_CERTIFICATE_P12` | secret | The `.p12`, base64 encoded |
| `MACOS_CERTIFICATE_PASSWORD` | secret | Its password |
| `APPLE_ID` | secret | The Apple Account used for notarising |
| `APPLE_APP_PASSWORD` | secret | The app-specific password |

When storing the `.p12`, check first that the file exists (`test -s file && base64 -i file | gh secret set …`):
a missing file would otherwise be stored as an empty secret without an error.

## When a run fails

| Message | Cause and fix |
| --- | --- |
| `HTTP status code: 401. Invalid credentials` in **signing keychain** | Apple no longer accepts the app-specific password, for example after an Apple Account password change. Create a new one at [account.apple.com](https://account.apple.com) (Sign-In and Security › App-Specific Passwords), run `gh secret set APPLE_APP_PASSWORD`, then **Re-run failed jobs** |
| `The job was not acquired by Runner of type hosted` | GitHub had no macOS machine free; nothing was built or tested. **Re-run failed jobs** |

## Still open before the first release

| Step | Size |
| --- | --- |
| Release notes for people (the release now lists the commits) | small |
| Third-party licenses checked for the macOS build | small |

## Rules for the workflow

- Releases come from `mac-v*` tags and runs by hand. The upstream `release.yml` takes `v*` tags, so the two never
  start each other.
- Secrets are only given to push, tag and manual runs, never to pull requests. A tag without the signing settings
  fails, so no unsigned file is released.
- The certificate goes into a keychain made for the run and deleted at its end.
- Only the release job may write to the repository.
- The release is made from the built commit, as the AGPL requires the source to be linked.

## Test before the first release

1. Sign and notarise once on a Mac, then run the workflow by hand.
2. On the downloaded files, `spctl -a -vv Talaria.app` must say `accepted` and `source=Notarized Developer ID`.
3. Try the signed app on a second Mac or user account: opening folders in Desktop, Documents and Downloads, "Open with"
   and "Choose another app", Trash, and settings written outside the bundle. The hardened runtime can break what
   works unsigned.
4. Check the dependencies for known vulnerabilities; advisories are open today.
5. Install the first release, make a second one, and let the first update itself to it.
