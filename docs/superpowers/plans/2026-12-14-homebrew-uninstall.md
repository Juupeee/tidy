# Homebrew uninstall implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Preview and remove one Homebrew cask or formula from Apps or the CLI without removing its dependents.

**Architecture:** Rust reads local receipts on demand and owns package identity, preview and revalidation. UI and CLI use the same removal path. Homebrew handles package removal; Tidy handles only selected, verified leftovers.

**Tech Stack:** Existing Rust, serde_json, AppKit, wry, vanilla JavaScript and CSS. No new dependencies.

**Spec:** [Approved design](../specs/2026-12-14-homebrew-uninstall-design.md)

## Global constraints

- macOS only. Support `/opt/homebrew` and `/usr/local`. No background scanning, network requests while browsing, helper expansion or direct package deletion.
- No force, zap, dependency overrides, batch removal or automatic dependency removal. No actual Stats uninstall without separate approval. Keep screenshots private.

## Review focus

1. Same token in two prefixes or package types must not select a different installation.
2. Missing or ambiguous receipts must not let a managed app bypass Homebrew.
3. A formula dry run can list linked paths as well as the package. Reject extra packages and unknown output.
4. A changed version, dependency or selected leftover must invalidate confirmation.
5. A successful exit with the app still installed must not trigger leftover cleanup or a success message.

### Task 1: Local inventory and ownership

**Files:** `src/main.rs`, new `src/brew.rs`, `src/api.rs`, `src/scan.rs`. Tests in `src/brew.rs`.

- [ ] Write `inventory_matches_receipts` using temporary Caskroom and Cellar trees. Assert `assert_eq!(stats.apps.len(), 2)` for a two-app cask. Test no prefix, duplicate tokens, conflicting owners, incomplete metadata and custom-prefix symlinks.
- [ ] Run `cargo test brew::` and confirm the inventory tests fail before implementation.
- [ ] Implement `Inventory::discover() -> Inventory` and `Inventory::owner(&self, app: &Path) -> Result<Option<&Package>, String>`. Use prefix, kind and token as a compound key. Derive app destinations from receipts, not display names. Return packages and ownership alongside the existing app scan. Defer size work until requested; avoid counting linked bundles twice.
- [ ] Run `cargo test brew::` and verify browsing never launches a fake brew. Commit the inventory changes.

### Task 2: Preview, confirmation and removal

**Files:** `src/brew.rs`, `src/scan.rs`, `src/api.rs`, `src/cli.rs`, `tests/cli.rs`.

- [ ] Test fake commands and receipt state changes. Assert `assert!(parse_preview(&pkg, "Would uninstall Cask stats\nWould uninstall Cask other").is_err())`. Accept the single Stats line and a single formula header followed by verified package links. Test blocked dependents, command errors, unknown output, stale selection, spoofed leftovers, failed quit, unchanged app and partial cleanup. Assert zero destructive calls on refusal.
- [ ] Run `cargo test brew` and confirm new cases fail first.
- [ ] Implement `preview(key: &Key) -> Result<Preview, String>` and `remove(expected: &Preview, selected: &[String], permanent: bool) -> Result<Outcome, String>`. Resolve trusted executables internally, pass arguments separately, disable analytics, updates and autoremove, close stdin and refuse interaction. Check installed dependents and package-specific dry runs. Serialize confirmations, re-read receipts and repeat checks before removal. Revalidate selected leftovers against exact app identity before and after removal.
- [ ] Route `brew_preview`, `brew_uninstall`, existing app uninstall and `tidy uninstall --cask TOKEN` / `--formula TOKEN` through these checks. CLI previews by default; `--yes` prepares a fresh preview. Preserve ordinary app behavior. Record verified outcomes in History without treating package sizes as freed bytes.
- [ ] Run `cargo test brew` and `cargo test --test cli`; verify simulated removals touch only fixtures. Commit the Rust and CLI changes.

### Task 3: Apps UI and verification

**Files:** `ui/app.js`, `ui/style.css`, `src/api.rs`, `README.md`, `SECURITY.md`.

- [ ] Check current Apps view against the spec: missing filters, ownership and blocked-state feedback. Add a fixture regression for refused managed uninstall via the old API.
- [ ] Add Apps, Casks and Formulae filters, icons, search, version, size and ownership. Show dependents and blocked reasons. Ignore stale async responses, disable repeated confirmations, default leftovers off, explain Homebrew actions separately from Trash, refresh inventory and History after execution.
- [ ] Document CLI examples, limitations and Homebrew privileges. Run `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test -- --include-ignored`, `node --check ui/app.js` and `git diff --check`. Resolve failures before committing.
- [ ] Launch the local macOS build. Inspect screenshots of filters and search, a blocked formula, Stats preview and Cancel. Verify Stats and its receipt remain installed and no cancellation was logged. Commit UI and documentation after verification.

### Task 4: Cask data missed by the live uninstall

**Files:** `src/brew.rs`, `src/brew/uninstall.rs`, `src/brew/tests.rs`, `ui/app.js`, `README.md`, `SECURITY.md`.

- [ ] Reproduce the five missed directories in an isolated home. Check that `cargo test cask_cleanup_rechecks_selected_files` misses them before the fix.
- [ ] Extend `Inventory::preview` for literal receipt entries backed by the app name and identifier, embedded extensions or matching group metadata. Reject globs, aliases, unrelated IDs and conflicting casks. Never execute zap. Keep the existing confirmation and cleanup checks.
- [ ] Verify changed evidence blocks selection, unchecked items survive and only confirmed files are removed. Exercise the UI and CLI with disposable data and run the full suite before committing.
