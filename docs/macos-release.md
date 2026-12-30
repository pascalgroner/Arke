# Plan: signed macOS downloads built by CI

Goal: a tag builds a universal `Arke.app` and a DMG, signed with a Developer ID, notarised by Apple
and attached to a release of this fork. The build workflow exists on the `installer` branch; releases are not made yet.

## The build on GitHub

`.github/workflows/release-macos.yml` runs on a push to `installer`, on a `mac-v*` tag and by hand (Actions ›
release-macos). It builds for Apple silicon and Intel, signs, notarises and checks the app and the DMG. The signing
key is added only after the build, in a keychain that is removed at the end.

The files can be downloaded from the run only when the repository variable `MACOS_PUBLISH` is `true`. Leave it unset
until the name is settled. Attaching them to a release is still to be written.

The other workflows are the original project's (Windows and Linux); keep them disabled on the fork.

## Build a signed DMG on your own Mac

```bash
packaging/macos/build-dmg.sh
```

It builds `target/macos/Arke.app` and a DMG, signed with the keychain's Developer ID Application certificate and
with a placeholder ID (`local.arke.macos`). Set `MACOS_NOTARY_PROFILE` to have Apple notarise both. It builds for
Intel too when `x86_64-apple-darwin` is installed (`rustup target add x86_64-apple-darwin`). Keep such builds to
yourself until the name is settled.

## Clean up build output

```bash
packaging/macos/clean.sh --dry-run
```

Without `--dry-run` it removes the packaging's working files and cargo's incremental data; with `--all` also the
compiled programs and the DMG. Sources, settings and logs stay.

## Decisions before anything is published

| Decision | Why |
| --- | --- |
| Name, logo and bundle ID of the fork | [TRADEMARK.md](../TRADEMARK.md): a published modified build may not use Arke's name or logo, update or support links, or app IDs |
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

## Work in the repository

| Step | Contents | Size |
| --- | --- | --- |
| 1. Rebrand | Name, icon, bundle ID, links in About; update check off or pointing to this fork | medium |
| 2. Bundle | `Info.plist` (version from `Cargo.toml`, folder access texts), `.icns`, packaging script; `arke` launcher included | medium |
| 3. Universal build | `aarch64-apple-darwin` and `x86_64-apple-darwin`, joined with `lipo` | small |
| 4. Sign and notarise | Hardened runtime and timestamp; notarise and staple the app, then pack the DMG, sign, notarise and staple it | medium |
| 5. Workflow | `release-macos.yml`: temporary keychain, checks, build, sign, release with checksums | medium |
| 6. Documents | Download section of the README, third-party licences, release notes | small |

## Rules for the workflow

- It runs on tags `mac-v*` and by hand. The upstream `release.yml` takes `v*` tags, so the two never start each other.
- Secrets are only given to tag and manual runs, never to pull requests. A tag without the signing settings fails,
  so no unsigned file is released.
- The certificate goes into a keychain made for the run and deleted at its end.
- The release links the tagged source, as the AGPL requires.

## Test before the first release

1. Sign and notarise once on a Mac, then run the workflow by hand.
2. On the downloaded files, `spctl -a -vv Arke.app` must say `accepted` and `source=Notarized Developer ID`.
3. Try the signed app on a second Mac or user account: opening folders in Desktop, Documents and Downloads, "Open with"
   and "Choose another app", Trash, and settings written outside the bundle. The hardened runtime can break what
   works unsigned.
4. Check the dependencies for known vulnerabilities; advisories are open today.
