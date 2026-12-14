# Homebrew uninstall in Tidy

Help people remove apps and command-line packages through the Homebrew installation that owns them. Start with Stats as the live preview case. Keep Homebrew optional and add no background work or runtime dependencies.

## Approaches

Supporting only casks would cover Stats and keep the current app list simple. The maintainer chose casks and formulae so people can also inspect and remove CLI packages. Formulae need their own dependency checks. Deleting bundles or package directories directly would leave Homebrew's records out of sync.

## Apps

Keep the existing Apps page. Add a Homebrew filter with Casks and Formulae. Show package name, version, installed size and type. Mark matching app rows as Homebrew, using their actual icons where available. Show a matched app only once per list. Read local installation receipts on demand, including standard Apple silicon and Intel prefixes. No Homebrew means the normal Apps view still works.

For a cask, list all apps it owns and any related files Tidy can safely identify. Keep optional leftovers unchecked. Show the difference between Homebrew removing the package and Tidy moving selected files to Trash or permanently removing them under the current settings. Never promise the package goes to Trash. For a formula, show installed packages that depend on it. Block removal if any remain or the dependency check fails. Keep configuration and user data.

## Removal rules

- Use one Rust path for the UI and CLI. Route existing app uninstall requests through the same ownership check. Offer explicit package type and token in the CLI, with preview by default. `--yes` runs and validates a fresh preview in the same invocation. The UI compares the confirmed selection with the preview it displayed. Neither needs a persistent token.
- Derive the executable, package identity and associated app paths from trusted local installation locations and receipts. Support `/opt/homebrew` and `/usr/local`. Use other prefixes visible through `HOMEBREW_PREFIX`, a `brew` on `PATH` or an app symlink into a Caskroom for detection only. Do not search the whole disk or execute an unfamiliar `brew`. An unadvertised custom prefix may be undetectable. For ambiguous matches, missing receipts with signs of ownership, or unsupported installs, explain the problem and stop. Never fall back to deleting a managed app directly in either uninstall flow. General cleanup and shredding are separate operations outside this change.
- The dry run must identify exactly the selected package and type, with no other planned removals. Reject unknown output. This checks package scope, not every filesystem action in Homebrew's own uninstall scripts. Explain that distinction before confirmation. Tidy must separately validate every optional leftover it removes.
- Preview one package at a time. Check installed dependents and Homebrew's dry run, then revalidate ownership, version, removal scope and dependencies at confirmation. Reject additional removals or changes. Use Homebrew as the current user, with analytics, automatic updates and dependency autoremove disabled. Keep browsing local. If an operation needs interactive privileges or cannot run safely, stop and explain how to continue in Terminal. No new admin helper permissions.
- Ask running apps to quit only after confirmation. Stop if they remain open. Use the package-specific Homebrew uninstall command without force, zap or dependency overrides. Never delete files in the Homebrew prefix directly. Homebrew can run its own uninstall steps. Only after verified removal may Tidy clean explicitly selected, revalidated leftover targets under its normal safety checks.
- Refresh the list, check package and app presence, record the actual outcome in History and report partial failures separately. Do not claim an estimated package size as measured disk space freed.

## Verification

Use isolated fixtures and a fake Homebrew executable for success, refusals, stale selections, multiple apps, failed commands and leftover handling. Verify a Mac without Homebrew still works. Exercise both filters, search, disabled removal, preview and cancel through the macOS UI. Inspect screenshots privately. Preview the installed Stats cask without quitting or deleting it. A real Stats uninstall requires separate confirmation; verify the app and cask are gone and unrelated packages remain afterward. Use disposable fixtures for formula removal.

Leave layout details, caching and internal data structures to the implementer. Package installation, upgrades, bulk removal and general dependency cleanup are out of scope.
