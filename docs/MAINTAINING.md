# Maintaining Tidy

Notes for whoever holds the keys. Everything here is a setting on GitHub or a
command, not repository code.

## Who does what

The GitHub account holds the keys: the bank, the release tag, the merge button.
The day-to-day work (triage, first-pass review, patch drafts, release packaging)
is done by the maintainer working with an AI assistant. That is disclosed on
purpose in [AI_POLICY.md](../AI_POLICY.md); contributors get the same courtesy
when they use AI.

Practical rule: an automated review never merges anything. A person reads the
diff, runs the app, and decides.

## Automated review

CodeRabbit skips automatic reviews while Tidy has fewer than 10 stars. Comment
`@coderabbitai review` on the pull request to request a review. Check **Run
configuration** in the bot's reply for the commit and the `ASSERTIVE` profile.

The [CodeRabbit GitHub App](https://github.com/apps/coderabbitai) needs access
to each new repository. [`.coderabbit.yaml`](../.coderabbit.yaml) gives the bot
specific checks for `util.rs`, `helper.rs` and `scan.rs`. Review `docs/`,
`assets/`, images and `Cargo.lock` by hand.

## Sponsors

The [Sponsor button](https://github.com/sponsors/Juupeee) uses `.github/FUNDING.yml`.
If it disappears, check **Settings → General → Sponsorships**.

Sponsorship money here is earmarked for the Apple Developer Program (about
$99/year), which is what would let releases be notarised instead of ad-hoc
signed.

## Repository metadata

Set these once, they do more for discovery than any badge:

- **Description**: `A small macOS cleaner and monitor in Rust. Finds junk, project dependency folders and old files. No Electron, no telemetry.`
- **Topics**: `macos`, `rust`, `disk-cleaner`, `cleanup`, `developer-tools`,
  `node-modules`.
- **Social preview**: Settings → General → Social preview → Edit, and upload
  `docs/social-preview.png` (1280×640). Check the image for personal details first.
- **Website**: leave empty until there is one.

Do not put a trademark in the repository name, the username, or a domain. Refer
to other products by name in comparisons, add the non-affiliation line, and stop
there.

## Repository settings

Turn these on once, right after creating the repo:

- **Settings → General → Pull requests**: allow squash merge only, and set the
  squash title to "Pull request title". Disable merge commits and rebase merges.
  The history stays one commit per change, which is what the release notes read.
- **Settings → Code security**: enable *Private vulnerability reporting*, so
  `SECURITY.md` has somewhere to point. Enable Dependabot alerts.
- **Settings → Branches → Add branch ruleset** for `main`:
  - Require a pull request before merging. Leave required approvals at 0 while
    there is a single maintainer; raise it to 1 the day a second one joins.
  - Require status checks to pass: `build-and-test`.
  - Require branches to be up to date before merging.
  - Block force pushes and deletions.
  - Leave the bypass list empty. Release changes go through a PR too.
- **Settings → Actions → General**: keep default workflow permissions read-only.

Labels worth keeping: `bug`, `feature`, `safety`, `dependencies`, `needs-repro`,
`good first issue`.

## Checks

CI (`.github/workflows/ci.yml`) runs on pull requests and pushes to `main`:

```
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```

The release binary must stay below 3,000,000 bytes. The packaging step can fail
without failing CI, so test the DMG locally before publishing.

## Releasing

On a release branch, update `Cargo.toml` and run `cargo build` to refresh
`Cargo.lock`. Include both files in the release PR. Once it merges and CI
passes on `main`, set `MERGE_SHA` to the full merge commit ID and build from
a clean checkout. Quit the installed copy before opening the new build.

```sh
git fetch origin main &&
  git switch --detach "$MERGE_SHA" &&
  ./scripts/package.sh &&
  open dist/Tidy.app
```

Before tagging, click through all eight pages and check that:

- The DMG mounts and the app inside it launches.
- A machine that never installed the helper still cleans the home folder.
- `~/Library/Application Support/Tidy/history.jsonl` stays empty after a
  cancelled cleanup.

Set `NOTES_FILE` to the changelog path. Tidy shows these notes in the update
dialog. Keep each bullet short and mention any changes to the admin helper or
the allowlist. Replace `0.2.0` below with the version you tested.

```sh
test -s "$NOTES_FILE" &&
  git tag -a v0.2.0 "$MERGE_SHA" -m "Tidy 0.2.0" &&
  git push origin refs/tags/v0.2.0 &&
  gh release create v0.2.0 dist/Tidy-0.2.0.dmg --verify-tag \
    --title "Tidy 0.2.0" --notes-file "$NOTES_FILE"
```

After publishing, open **Settings → Check now** in the previous version and
verify that the dialog shows the full changelog.

## Versioning

`0.x` while the UI and the helper are still settling: breaking changes can land
in a minor bump, and the changelog says so. Once it reaches `1.0`, semver applies
strictly to the CLI commands and the on-disk settings format.

## Dependencies

Dependabot opens PRs weekly. Merge a bump when CI is green and the binary size
in the build log has not grown noticeably. A dependency that pulls in a hundred
transitive crates for one helper function is a reason to decline and write the
twenty lines yourself. That is how this project stays near 2 MB.

## When a safety bug lands

Treat it as a release blocker, not a normal fix:

1. Reproduce it in a sandbox test first, so the regression is covered.
2. Ship a patch release immediately, and say plainly what the previous versions
   could have deleted.
3. Open a GitHub security advisory for the affected versions.
