#!/usr/bin/env bash
# GitHub's runner only: a keychain for this run with the signing certificate and the notary login,
# from the secrets in the environment.
#   packaging/macos/ci-keychain.sh create | delete
set -euo pipefail

keychain=${RUNNER_TEMP:?only for CI}/talaria-signing.keychain-db
profile=talaria-notary

case ${1:-} in
  delete)
    security delete-keychain "$keychain" 2>/dev/null || true
    rm -f "$RUNNER_TEMP/certificate.p12"
    ;;
  create)
    for name in MACOS_SIGN_IDENTITY MACOS_CERTIFICATE_P12 MACOS_CERTIFICATE_PASSWORD APPLE_ID APPLE_APP_PASSWORD; do
      [ -n "${!name:-}" ] || { echo "::error::$name is not set for this repository" >&2; exit 1; }
    done
    team=$(sed -n 's/.*(\([A-Z0-9]*\))$/\1/p' <<<"$MACOS_SIGN_IDENTITY")
    [ -n "$team" ] || { echo "::error::MACOS_SIGN_IDENTITY must end in the team ID in brackets" >&2; exit 1; }
    password=$(openssl rand -hex 24)
    security create-keychain -p "$password" "$keychain"
    security set-keychain-settings -lut 3600 "$keychain"
    security unlock-keychain -p "$password" "$keychain"
    base64 --decode <<<"$MACOS_CERTIFICATE_P12" >"$RUNNER_TEMP/certificate.p12"
    security import "$RUNNER_TEMP/certificate.p12" -k "$keychain" -P "$MACOS_CERTIFICATE_PASSWORD" \
      -T /usr/bin/codesign
    rm -f "$RUNNER_TEMP/certificate.p12"
    security set-key-partition-list -S apple-tool:,apple: -s -k "$password" "$keychain" >/dev/null
    # codesign finds the identity only in a keychain on the search list.
    security list-keychains -d user -s "$keychain" $(security list-keychains -d user | tr -d '"')
    xcrun notarytool store-credentials "$profile" --apple-id "$APPLE_ID" --team-id "$team" \
      --password "$APPLE_APP_PASSWORD" --keychain "$keychain"
    {
      echo "MACOS_NOTARY_PROFILE=$profile"
      echo "MACOS_NOTARY_KEYCHAIN=$keychain"
    } >>"$GITHUB_ENV"
    ;;
  *)
    echo "usage: $0 create | delete" >&2
    exit 2
    ;;
esac
