# Contributing to Tidy

Tidy deletes files. That single fact sets most of the rules below: a change that
is merely untidy is annoying, a change that deletes the wrong folder is not
recoverable. Everything here exists to keep that from happening.

## Before you start

- **Bugs and small fixes**: open a pull request directly.
- **Anything else**: open an issue first, so we agree on the shape of the change
  before you spend an evening on it.

The maintainer reviews pull requests within about a week. You do not need to ask
permission to start work, but a quick issue saves rework.

## What fits the project

Accepted:

- Bug fixes, including crashes and wrong sizes.
- New cleaner categories, **if** the folder is regenerable and you can name the
  command that rebuilds it.
- UI and copy improvements that keep the current layout and visual language.
- Performance work with a measurement before and after.
- Tests for code that had none.

Not accepted, unless discussed in an issue first:

- Removing or weakening a confirmation dialog, or any "clean everything" path.
- Changes to the admin helper model (`/usr/local/libexec/tidy-helper`,
  `/etc/sudoers.d/tidy`).
- New runtime dependencies. Tidy ships as a 1.9 MB binary and keeps it that way;
  a new crate needs to earn its weight in the issue.
- Telemetry, analytics, crash reporting, or any network call other than the
  update check. That check is one GET to the GitHub releases API, it runs only
  when the user asks or opts in at launch, and it stays that way.
- Code that only compiles on one platform without a `cfg` gate, or a portable
  file growing a macOS path. The cleanup rules are macOS today; the window and
  the scanners are meant to stay portable so a Windows port does not start by
  rewriting them.
- Swapping the shell for Electron, Tauri, a web server, or a framework. The
  point of this project is the small footprint.
- Rebranding, renaming pages, or moving features between pages.

## Ground rules

1. **Safety first.** Every destructive path must go through
   `util::safe_target`, and every bulk action must keep its confirmation step.
   A pull request that deletes more than it did before needs an explicit
   argument for why, plus tests.
2. **One concern per pull request.** A bug fix and a refactor belong in two PRs.
3. **No silent behaviour changes.** If the user-visible behaviour changes, say so
   in the PR description.
4. **Tests come with the change.** Anything touching `delete`, `shred`,
   `safe_target`, `scan_*`, or the allowlists needs a test that fails without
   your patch. See below for how the test suite works.
5. **Nothing personal in the repo.** No real paths, usernames, hostnames,
   screenshots of your own drive, or app inventories.
6. **Say when AI wrote it.** If a model wrote part of the change, note it in the
   PR, as described in [AI_POLICY.md](AI_POLICY.md). The rule is not "no AI", it
   is "nobody merges code its author cannot explain".

## Setup

You need macOS, the Xcode command line tools, and a Rust toolchain. The pinned
version lives in `rust-toolchain.toml`; `rustup` picks it up automatically.

```sh
git clone <your fork>
cd tidy
cargo build            # debug binary at target/debug/tidy
cargo test             # unit + CLI tests
cargo run              # opens the app
```

The UI is plain HTML, CSS and JavaScript in `ui/`, embedded into the binary at
compile time. Editing those files requires a rebuild; there is no live reload.

## The test suite

```sh
cargo test
```

Two layers:

- **Unit tests** in `src/util.rs` cover the path allowlist and the size maths.
- **CLI tests** in `tests/cli.rs` run the real binary with `HOME` pointed at a
  throwaway folder. That means deletion, scanning and settings are exercised
  end to end without touching your machine. Use the `Sandbox` helper in that
  file for new tests.

If you add a cleaner category, add a test that builds a fake project tree in a
sandbox and asserts the scanner finds exactly the folders it should, and, just as
important, ignores source folders.

## Before you open a pull request

```sh
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test
```

CI runs exactly these three, so a green local run means a green pull request.

## Pull request flow

1. Fork, then branch from `main` (`fix/trash-size`, `feat/php-caches`).
2. Keep the diff focused. Revert unrelated formatting churn.
3. Fill in the PR template: what changed, why, and how you tested it. Paste the
   `cargo test` summary.
4. CI must pass, and an automated reviewer (CodeRabbit) posts a first opinion.
   A maintainer then reviews and either approves, asks for changes, or explains
   why the change does not fit. Bot comments are suggestions, not verdicts.
5. Merges are squashed, so the **PR title becomes the commit message**. Write it
   as `area: what changed`, in the imperative, under 72 characters:

   ```
   scan: skip network volumes in project junk
   util: treat hardlinked files once in dir_size
   ui: keep the selection bar above the fold
   ```

6. Stale pull requests without activity for 60 days may be closed. Reopening or
   rebasing is always fine.

`main` is protected: changes land only through pull requests with a green CI run.
The maintainer keeps the right to push release commits directly.

## Reviewing

Reviewers look for, in order: does it delete the right things, is it tested, is
it small, does it read like the code around it. Comments about taste are
suggestions, not orders, except where they touch safety.

## Licence

Tidy is MIT licensed. There is no CLA and no sign-off requirement: by opening a
pull request you agree that your contribution is released under the same MIT
terms.
