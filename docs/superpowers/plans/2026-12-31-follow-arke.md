# Follow Arke Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A new Arke release shows up as an issue in the fork by itself, and there is a tested way to merge it.

**Architecture:** The fork's branch `macos` becomes `talaria`. A shell script finds the newest upstream release tag the branch lacks; a daily workflow opens one issue for it. A check workflow without secrets builds pull requests on Windows and macOS.

**Tech Stack:** bash, git, GitHub Actions, `gh`, cargo (toolchain 1.100.0 from `rust-toolchain.toml`).

## Global Constraints

- `main` is an exact copy of `upstream/main`; no fork changes go there.
- Merge release tags `vX.Y.Z` only (no `-rc`, no single commits); merge, never rebase.
- The watch workflow does not push or merge.
- Check builds never get signing secrets; no `secrets.` reference in them.
- Upstream's own workflows stay disabled. Upstream tags are not pushed to the fork.
- Actions are pinned to the commit SHAs already used in this repository.
- Commit messages end with `Co-Authored-By: Claude Sonnet 5.6 <noreply@anthropic.com>`.
- Spec: `docs/superpowers/specs/2026-12-31-talaria-upstream-sync-windows-design.md`.

---

### Task 1: Rename `macos` to `talaria`

**Files:**
- Modify: `.github/workflows/release-macos.yml:2,9`, `.github/README.md:24`, `README.md:3`

**Interfaces:**
- Produces: default branch `talaria`, used by Tasks 2 to 4.

- [ ] **Step 1: Bring the design and plan into `macos`**

```bash
git switch macos && git merge --ff-only docs/talaria-sync-windows
```
Expected: fast-forward.

- [ ] **Step 2: Rename on GitHub and locally**

```bash
gh api -X POST repos/pascalgroner/Talaria/branches/macos/rename -f new_name=talaria
git branch -m macos talaria
git fetch --prune origin
git branch -u origin/talaria talaria
git remote set-head origin -a
```
Expected: `git status -sb` starts with `## talaria...origin/talaria [ahead N]`.

- [ ] **Step 3: Change the three mentions**

In `.github/workflows/release-macos.yml`: `# Runs on a push to the talaria branch ...` in line 2 and `branches: [talaria]` in line 9.
In `.github/README.md` line 24 and `README.md` line 3: `` `macos` branch `` becomes `` `talaria` branch ``.

- [ ] **Step 4: Verify**

```bash
git grep -nE '`macos` branch|branches: \[macos\]' -- . ':!docs/superpowers'
```
Expected: no output.

- [ ] **Step 5: Commit, push, delete the merged branch**

```bash
git commit -am "chore: rename the fork's branch to talaria"
git push origin talaria
git branch -d docs/talaria-sync-windows
```
Expected: a `release-macos` run starts for `talaria`.

---

### Task 2: Find the newest release the fork lacks

**Files:**
- Create: `tools/upstream-watch.sh`
- Test: `tools/upstream-watch.test.sh`

**Interfaces:**
- Produces: `tools/upstream-watch.sh [remote-url-or-path]`, run in a checkout. Prints the newest stable upstream tag not contained in `HEAD`, or nothing. Exit 1 if the remote has no release tag.

- [ ] **Step 1: Write the failing test** (`tools/upstream-watch.test.sh`)

```bash
#!/usr/bin/env bash
set -euo pipefail
script="$(cd "$(dirname "$0")" && pwd)/upstream-watch.sh"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@t.test GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@t.test
commit() { git -C "$tmp/up" commit -q --allow-empty -m "$1"; git -C "$tmp/up" tag "$1"; }
expect() {
  got=$(cd "$tmp/fork" && "$script" "$tmp/up")
  [ "$got" = "$1" ] || { echo "FAIL: $2: expected '$1', got '$got'"; exit 1; }
}

git init -q "$tmp/up"
commit v0.9.0
git clone -q "$tmp/up" "$tmp/fork"
expect "" "up to date"
commit v0.10.0
expect v0.10.0 "a newer release, compared as numbers"
commit v0.11.0-rc.1
expect v0.10.0 "release candidates are skipped"
git -C "$tmp/fork" pull -q --no-rebase origin HEAD
expect "" "merged"
echo ok
```

- [ ] **Step 2: Run it, expect failure**

```bash
chmod +x tools/upstream-watch.test.sh && tools/upstream-watch.test.sh
```
Expected: non-zero exit, `upstream-watch.sh: No such file or directory`.

- [ ] **Step 3: Write `tools/upstream-watch.sh`**

```bash
#!/usr/bin/env bash
# Prints the newest stable Arke release tag that HEAD does not contain; nothing when up to date.
set -euo pipefail
remote=${1:-https://github.com/Koimsurai/Arke.git}
# Their own namespace: upstream's tags must not be mixed with the fork's or pushed to it.
git fetch --quiet --no-tags "$remote" '+refs/tags/v*:refs/upstream-tags/v*'
newest=$(git for-each-ref --format='%(refname:lstrip=2)' refs/upstream-tags |
  { grep -E '^v[0-9]+\.[0-9]+\.[0-9]+$' || true; } |
  sort -t. -k1.2,1n -k2,2n -k3,3n | tail -1)
[ -n "$newest" ] || { echo "no release tags at $remote" >&2; exit 1; }
git merge-base --is-ancestor "refs/upstream-tags/$newest" HEAD || echo "$newest"
```

- [ ] **Step 4: Run the test and the real check**

```bash
chmod +x tools/upstream-watch.sh && tools/upstream-watch.test.sh && tools/upstream-watch.sh
```
Expected: `ok`, then no output (`v0.15.2` is contained) or a newer tag.

- [ ] **Step 5: Commit**

```bash
git add tools/upstream-watch.sh tools/upstream-watch.test.sh
git commit -m "feat(tools): find the newest Arke release the fork lacks"
```

---

### Task 3: Daily watch that opens an issue

**Files:**
- Create: `.github/workflows/upstream-watch.yml`, `docs/upstream-sync.md`

**Interfaces:**
- Consumes: `tools/upstream-watch.sh` (Task 2).
- Produces: issue titled `Merge Arke vX.Y.Z`.

- [ ] **Step 1: Write the workflow**

```yaml
# Opens one issue when Arke has a release that talaria does not contain. It never pushes or
# merges (docs/upstream-sync.md).
name: upstream-watch

on:
  schedule:
    - cron: "17 6 * * *"
  workflow_dispatch:

permissions:
  contents: read
  issues: write

jobs:
  watch:
    runs-on: ubuntu-24.04
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          ref: talaria
          fetch-depth: 0
          persist-credentials: false
      - name: open an issue for a new release
        env:
          GH_TOKEN: ${{ github.token }}
          GH_REPO: ${{ github.repository }}
        run: |
          tools/upstream-watch.test.sh
          tag=$(tools/upstream-watch.sh)
          [ -n "$tag" ] || { echo "up to date"; exit 0; }
          title="Merge Arke $tag"
          # Closed ones too: a release we decided to skip is not asked about again.
          found=$(gh issue list --state all --limit 200 --json title --jq ".[] | select(.title == \"$title\")")
          [ -z "$found" ] || { echo "already asked"; exit 0; }
          gh issue create --title "$title" \
            --body "Arke released [$tag](https://github.com/Koimsurai/Arke/releases/tag/$tag). Steps: [docs/upstream-sync.md](https://github.com/$GH_REPO/blob/talaria/docs/upstream-sync.md)."
```

- [ ] **Step 2: Write `docs/upstream-sync.md`**

````markdown
# Taking over an Arke release

Replace `vX.Y.Z` with the release in the issue.

```bash
git fetch upstream --tags
git push origin upstream/main:main
git switch talaria && git pull --ff-only
git switch -c sync/vX.Y.Z
git merge vX.Y.Z
```

Resolve conflicts keeping Talaria's name, its own release workflow and its update source.
Likely places: `crates/app/src/update.rs`, `brand.rs`, the menus, `texts.rs`.
A workflow that upstream added is disabled after the merge (`gh workflow disable <name>`).

```bash
git push -u origin sync/vX.Y.Z
gh pr create --repo pascalgroner/Talaria --base talaria --title "Merge Arke vX.Y.Z" --body "Closes #<issue>"
```

`gh pr create` needs `--repo`: without it a fork's pull request goes to Arke.
Merge when `talaria-check` is green, with a merge commit (not squash, or the tag is not
contained and the issue's release is offered again). Then delete the sync branch.
````

- [ ] **Step 3: Commit and push, enable Issues and the workflow**

```bash
git add .github/workflows/upstream-watch.yml docs/upstream-sync.md
git commit -m "ci: open an issue when Arke has a new release"
git push origin talaria
gh repo edit pascalgroner/Talaria --enable-issues
gh workflow enable upstream-watch --repo pascalgroner/Talaria
```

- [ ] **Step 4: Run it by hand**

```bash
gh workflow run upstream-watch --repo pascalgroner/Talaria --ref talaria
gh run list --repo pascalgroner/Talaria --workflow upstream-watch -L 1
```
Expected: success. Log says `up to date`, or an issue `Merge Arke vX.Y.Z` exists.

---

### Task 4: Check build for pull requests

**Files:**
- Create: `.github/workflows/talaria-check.yml`

**Interfaces:**
- Produces: workflow `talaria-check`, named in `docs/upstream-sync.md`.

- [ ] **Step 1: Write the workflow**

```yaml
# Builds and tests pull requests into talaria. No signing secrets: pull requests bring code
# that has not been reviewed yet.
name: talaria-check

on:
  pull_request:
    branches: [talaria]
  workflow_dispatch:

permissions:
  contents: read

concurrency:
  group: talaria-check-${{ github.ref }}
  cancel-in-progress: true

jobs:
  windows:
    runs-on: windows-latest
    timeout-minutes: 90
    env:
      CARGO_PROFILE_DEV_DEBUG: line-tables-only
      CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER: rust-lld
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false
      - uses: Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0 # v2.9.3
        with:
          cache-on-failure: true
      - uses: taiki-e/install-action@f3a5dec8ce3745cc672898b7480dc5425573cb87 # v2.91.8
        with:
          tool: cargo-nextest
      - run: cargo clippy --locked --workspace --all-targets -- -D warnings
      - run: cargo nextest run --locked --workspace --profile ci
  macos:
    runs-on: macos-26
    timeout-minutes: 90
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false
          fetch-depth: 0
      - run: |
          brew install librsvg
          rustup target add aarch64-apple-darwin x86_64-apple-darwin
      - uses: Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0 # v2.9.3
        with:
          cache-on-failure: true
      - run: packaging/macos/build-dmg.sh --build-only
```

- [ ] **Step 2: Verify no secrets**

```bash
grep -c "secrets\." .github/workflows/talaria-check.yml
```
Expected: `0`.

- [ ] **Step 3: Commit, push, run**

```bash
git add .github/workflows/talaria-check.yml
git commit -m "ci: check pull requests into talaria on Windows and macOS"
git push origin talaria
gh workflow run talaria-check --repo pascalgroner/Talaria --ref talaria
```

- [ ] **Step 4: Fix what the Windows job finds**

The fork changed shared code and has never been compiled or tested on Windows, so the first run
may fail. For each failure use superpowers:systematic-debugging, fix in the fork's code (keep
upstream's behaviour on Windows), commit as `fix(windows): <what>`, and run again.
Expected at the end: both jobs green.

---

### Task 5: Windows note and Talaria names for signing

**Files:** `.github/README.md`, `README.md`, `packaging/macos/ci-keychain.sh`

- [ ] Front page and README note: for Windows always install the original Arke (link to
  `Koimsurai/Arke/releases/latest`); this fork's Windows builds are for testing only.
- [ ] `ci-keychain.sh`: `arke-signing.keychain-db` -> `talaria-signing.keychain-db`,
  `arke-notary` -> `talaria-notary`. Verify with `bash -n`; commit and push.

### Task 6: Public macOS release (after the owner's yes)

- [ ] Owner creates an app-specific password named Talaria and runs
  `gh secret set APPLE_APP_PASSWORD --repo pascalgroner/Talaria`.
- [ ] Release notes and a "What's new" section on the front page.
- [ ] `gh variable set MACOS_PUBLISH --body true`, `gh workflow run release-macos --ref talaria`.
- [ ] Check without signing in: the release is latest, not a draft, and DMG, zip, checksums and
  `version.json` download.
