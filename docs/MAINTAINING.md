# Maintaining Tidy

Notes for whoever holds the keys. Everything here is a setting on GitHub or a
command, not repository code.

## Who does what

The GitHub account holds the keys: the bank, the release tag, the merge button.
The day-to-day work — triage, first-pass review, patch drafts, release packaging
— is done by the maintainer working with an AI assistant. That is disclosed on
purpose in [AI_POLICY.md](../AI_POLICY.md); contributors get the same courtesy
when they use AI.

Practical rule: an automated review never merges anything. A person reads the
diff, runs the app, and decides.

## Automated review

CodeRabbit is installed as a GitHub App on the repository and is free for public
repos. `.coderabbit.yaml` tunes it for this codebase: safety-critical paths
(`util.rs`, `helper.rs`, `scan.rs`) get explicit instructions, and `docs/`,
`assets/` and `Cargo.lock` are skipped.

To set it up on a fork or a new repository: install the
[CodeRabbit GitHub App](https://github.com/apps/coderabbitai) on the repo, then
open a pull request. The config in the repository is picked up automatically.

Alternatives, if CodeRabbit ever stops being free for open source: GitHub Copilot
code review (paid), Qodo Merge (free tier for OSS), or a plain
`cargo clippy`-in-CI setup, which catches most of what a reviewer would.

## Sponsors

GitHub Sponsors is available for personal accounts in Indonesia, and payouts run
through Stripe Express. The parts only the account holder can do:

1. Settings → **Sponsor profile** (or github.com/sponsors) → join the programme.
2. Fill in the profile: a short pitch, a photo, and what the money pays for.
3. One tier is enough: "supporter", monthly, whatever amount, no perks promised.
4. Submit bank and tax details to Stripe. Payouts are monthly, and GitHub takes
   no cut; Stripe's fees apply.
5. Enable 2FA on the account — required before the profile goes live.

Then `.github/FUNDING.yml` (already in the repo) puts a Sponsor button on the
repository. Applications are reviewed manually by GitHub, so allow a few days.

Sponsorship money here is earmarked for the Apple Developer Program (about
$99/year), which is what would let releases be notarised instead of ad-hoc
signed.

## Repository metadata

Set these once, they do more for discovery than any badge:

- **Description**: `A 1.5 MB macOS cleaner in Rust. Finds junk, project dependency folders and old files. No Electron, no telemetry.`
- **Topics**: `macos`, `rust`, `disk-cleaner`, `cleanup`, `developer-tools`,
  `node-modules`.
- **Social preview**: Settings → General → Social preview → Edit, and upload
  `docs/social-preview.png` (1280×640, generated from a throwaway HTML page, so it
  shows no real folders).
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
  - Bypass list: repository admin, for release commits.
- **Settings → Actions → General**: allow GitHub Actions, and let it create pull
  requests (Dependabot needs it).

Labels worth keeping: `bug`, `feature`, `safety`, `dependencies`, `needs-repro`,
`good first issue`.

## Checks

CI (`.github/workflows/ci.yml`) runs on every push and pull request:

```
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```

If a check is flaky, fix the check, not the rule. The three local commands in
`CONTRIBUTING.md` are the same three.

## Releasing

Version lives in `Cargo.toml`. Tags are `vX.Y.Z`, releases are GitHub releases
with the DMG attached.

```sh
# 1. bump the version
$EDITOR Cargo.toml
cargo build                       # refreshes Cargo.lock

# 2. negotiate the release locally
./scripts/package.sh
open dist/Tidy.app                # click through the eight pages once

# 3. commit, tag, publish
git commit -am "release: 0.2.0"
git tag v0.2.0
git push origin main --follow-tags
gh release create v0.2.0 dist/Tidy-0.2.0.dmg \
  --title "Tidy 0.2.0" --notes-file /tmp/notes.md
```

Release notes: what changed for a user, not a commit dump. Mention anything that
affects the admin helper or the allowlist explicitly.

Before tagging, also check:

- The DMG mounts and the app inside it launches.
- A machine that never installed the helper still cleans the home folder.
- `~/Library/Application Support/Tidy/history.jsonl` stays empty after a
  cancelled cleanup.

## Versioning

`0.x` while the UI and the helper are still settling: breaking changes can land
in a minor bump, and the changelog says so. Once it reaches `1.0`, semver applies
strictly to the CLI commands and the on-disk settings format.

## Dependencies

Dependabot opens PRs weekly. Merge a bump when CI is green and the binary size
in the build log has not grown noticeably. A dependency that pulls in a hundred
transitive crates for one helper function is a reason to decline and write the
twenty lines yourself — that is how this project stays at 1.5 MB.

## When a safety bug lands

Treat it as a release blocker, not a normal fix:

1. Reproduce it in a sandbox test first, so the regression is covered.
2. Ship a patch release immediately, and say plainly what the previous versions
   could have deleted.
3. Open a GitHub security advisory for the affected versions.
