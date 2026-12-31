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
