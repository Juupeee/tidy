<p align="center">
  <img src="assets/icon.svg" width="92" alt="">
</p>

<h1 align="center">Tidy</h1>

<p align="center">
  A small macOS cleaner and monitor. Under 2 MB, and it only goes online when you ask.
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-57d9a3.svg" alt="MIT licence"></a>
  <img src="https://img.shields.io/badge/macOS-12%2B-a2a8b0.svg" alt="macOS 12 or later">
  <img src="https://img.shields.io/badge/binary-1.9%20MB-ff6b3a.svg" alt="1.9 MB binary">
  <img src="https://img.shields.io/badge/network-on%20request-57d9a3.svg" alt="network only when asked">
  <a href="https://github.com/Juupeee/tidy/actions/workflows/ci.yml"><img src="https://github.com/Juupeee/tidy/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
</p>

Tidy is a disk cleaner for macOS: it finds the caches, logs, leftover app data,
old downloads and duplicate files that pile up, shows you exactly what each one
costs, and deletes only what you tick. One window, a native webview, one 1.9 MB
binary. No Electron, no account, and nothing running in the background unless
you turn on the menu bar monitor.

![Tidy's overview page](docs/overview.png)

## Why another cleaner

- **It is small.** The binary is 1.9 MB and the app bundle 2.3 MB, against 521 MB
  for CleanMyMac 5 on the same disk. It starts instantly and stays out of
  Activity Monitor unless you ask it for a menu bar monitor.
- **It tells you what it will delete.** Every list is a set of real paths with
  real sizes, measured as allocated blocks so they match Finder and `du`. Nothing
  runs until you confirm.
- **It knows your projects.** `node_modules`, Rust `target`, Composer `vendor`,
  virtualenvs and `__pycache__` are the biggest recoverable folders on a
  developer's disk. Tidy walks your home folder, lists each folder with the
  project it belongs to and how long that project has been idle, and clears only
  the ones you tick. Mole does the same job from a terminal (`mo purge`);
  Pearcleaner and CleanMyMac clean package-manager caches, not checkouts.
- **It goes online only when asked.** One request to GitHub when you press
  "Check for updates", and an option to do that once at launch. No telemetry, no
  crash reporting, no identifiers, nothing that runs on its own.

## What it does

| Page | What it finds |
| --- | --- |
| **Overview** | One pass over junk, threat signals and upkeep, with a single total for what you can take back |
| **Junk** | App caches, logs, saved state, Xcode and iOS leftovers, the Trash, AI tool caches, and dependency folders inside your projects |
| **Security** | Startup items, background agents, unsigned binaries, known adware patterns, and what your browsers still remember |
| **Speed** | Live load, plus upkeep jobs: DNS flush, RAM cleanup, snapshot thinning, Spotlight and Mail reindex, disk verification |
| **Big Files** | Large old files, duplicate sets (one copy always kept), installers, downloads |
| **Storage** | A treemap of any folder, so you can see where the space went and step into it |
| **Apps** | Installed apps with version, size and last use, the files each leaves behind, and uninstall for both |
| **Tools** | A shredder that takes files from the native picker, and the same upkeep shortcuts in one place |
| **Menu bar** | Optional live CPU, memory, disk and network after the window closes; off by default |

Press <kbd>⌘K</kbd> anywhere to jump to a page or start a scan, and <kbd>⌘,</kbd>
for settings.

### Command line

The same scanners, for a script or a terminal:

```sh
tidy scan junk --json          # what can be reclaimed, machine-readable
tidy scan dev                  # project dependency and build folders
tidy scan large --min-mb 500   # big files, with --days for the age cutoff
tidy clean ~/Downloads/old.dmg # dry run: prints the size
tidy clean ~/Downloads/old.dmg --yes
tidy uninstall Slack           # dry run, then add --yes
tidy update                    # release notes since this build
```

Everything dry-runs until you add `--yes`, and every path goes through the same
allowlist as the window.

### Updates and the menu bar

Settings has a "Check for updates" button that reads the release notes for every
version newer than the one you have, so the changelog is on screen before you
download anything. The launch check is off by default.

The menu bar monitor is also opt-in. It adds four small items, each with the
caption above the number: CPU, memory and disk as percentages, and upload over
download for the network. Clicking one shows that item's own detail first, such
as the user and system split and load average for CPU, wired and compressed
memory for RAM, free space for the disk, and totals since boot for the network.
Below that sit the same four actions: Open Tidy, Scan junk, Check for updates and
Quit. With the window closed the items stay and the app keeps sampling once a
second, which is enough to retire a second monitor app.

### Project junk

Tidy walks your home folder and reports every dependency or build folder it
recognises, grouped by ecosystem:

| Ecosystem | Folders |
| --- | --- |
| JavaScript | `node_modules`, `.next`, `.nuxt`, `.svelte-kit`, `.turbo`, `.parcel-cache`, `bower_components` |
| Rust | `target` |
| PHP / Composer | `vendor` |
| Go | `vendor` |
| Python | `.venv`, `venv`, `__pycache__` |
| Ruby / Bundler | `vendor` |
| CocoaPods | `Pods` |
| Elixir | `_build`, `deps` |
| Java | Maven `target`, Gradle `.gradle` and `build` |

Each row shows the project name, a `~`-shortened path, its size and how long the
project has been idle. Nothing is selected by default; tick individual projects,
or a group header to take the whole ecosystem at once. Every item is regenerable
with one command, which the row tells you.

### Apps and leftovers

## Install

**DMG.** Download `Tidy-0.1.1.dmg` from the releases page, open it, drag Tidy to
Applications. The build is signed ad hoc rather than notarised, so the first
launch needs right-click → **Open** (or System Settings → Privacy & Security →
Open Anyway). After that it opens normally.

**From source.**

```sh
git clone https://github.com/Juupeee/tidy
cd tidy
cargo build --release
./target/release/tidy
```

Apple Silicon only. macOS 26 was the last release that ran on Intel Macs, and
this project does not carry a second build for hardware Apple has left behind.

## Safety

Tidy deletes files, so this part matters more than the feature list.

- **Nothing is deleted without a confirmation dialog**, and items go to the Trash
  by default. Permanent deletion is a setting you have to turn on.
- **Only named paths are touched.** A path must be inside your home folder,
  `/Library/Caches`, `/Library/Logs`, the system logs, the temp folders, a mounted
  volume's `.Trashes`, or an app bundle. `..` segments, symlinks and your home
  folder itself are refused before any I/O happens, and every refusal is reported
  instead of silently skipped.
- **Root-owned files need a one-time setup.** macOS will not let a normal app
  remove system caches even with Full Disk Access, so the first admin job asks for
  your password once and installs `/usr/local/libexec/tidy-helper` plus a sudoers
  rule that allows exactly that one script. The script checks its own path
  allowlist, because a passwordless sudo rule can be called by any process running
  as you. Both files can be removed again from Settings, and without them Tidy
  still cleans everything you own.

## Command line

Every screen is a command, which is also how the tests run:

```sh
tidy stats
tidy scan '{"kind":"junk"}'
tidy scan '{"kind":"dev"}'
tidy delete '{"paths":["/path/to/cache"],"permanent":false,"allow_admin":false}'
```

`TIDY_VIEW=cleanup` opens the window on a specific page.

## What Tidy does not do

Worth saying plainly, so nobody expects the wrong thing:

- **No malware engine.** The security page is heuristics: launch items, unsigned
  binaries, known adware names. It is not a virus scanner.
- **No notarised builds yet.** There is no Apple Developer ID behind this.
- **No iOS device cleanup, and no scheduled cleaning.** Tidy does not wake up on
  its own: the menu bar monitor samples while Tidy runs, and it keeps running
  only because you turned it on.
- **No protections against deleting work you have not committed.** A build folder
  is regenerable; a `vendor` directory with local patches in it, as far as Tidy
  knows, is not. Read the list before you tick it.

## How it compares

Pearcleaner and Mole are free too, and both have been doing this longer than Tidy.
Start with one of them if you want a cleaner today; this table is here so the
trade-offs are visible.

| | Tidy | Pearcleaner | Mole | CleanMyMac 5 |
| --- | --- | --- | --- | --- |
| Shape | GUI app | GUI app | CLI, plus an app | GUI app |
| Price | free | free | free | subscription |
| Source | MIT | fair-code | GPL-3.0 | closed |
| App removal with leftovers | yes | yes, plus orphan search | yes | yes |
| Per-project `node_modules` / `target` | yes | package caches only | yes (`mo purge`) | no |
| Disk treemap | yes | no | yes (`mo analyze`) | yes |
| Live CPU, memory, disk | yes, opt-in menu bar | no | yes (`mo status`) | yes |
| Cleans on its own | no | when apps hit the Trash | no | scheduled, menu bar |
| Size on disk | 1.9 MB binary, 2.3 MB app | not installed here | 11 MB² | 521 MB¹ |
| Network | GitHub, only on request | not checked | release notes, updates | analytics, updates |

¹ Measured on this Mac while CleanMyMac 5.7.6 was installed.
² The Homebrew install of Mole 1.75.0, including the two Go binaries behind
`mo analyze` and `mo status`. Pearcleaner was not installed here, so it gets no
number rather than a guess.

Mole and Tidy find the same kind of folder and treat it differently. `mo purge`
only offers artifacts older than seven days, skips any folder with an open file
inside, and refuses `target/deploy` because Anchor keys live there. Tidy shows
how long a project has been idle and leaves the decision to you, which also means
it does not know whether a dev server is still using a `node_modules`. That is a
real gap if you clean while something is running.

Pearcleaner's developer section clears toolchain caches such as `~/.npm` and the
nvm store; it does not walk your repositories. Its README says development has
been on hold since early 2026.

CleanMyMac has the most features, the only notarised download, and a subscription
price. Pearcleaner is the closest free replacement if you want a window and a
Trash watcher. Mole is the better choice for scripting, and more careful about
what it deletes. Tidy stays under 2 MB, contacts one host only when you ask, and starts
nothing in the background unless you enable the monitor.

CleanMyMac is a trademark of MacPaw Inc. Tidy is not affiliated with, endorsed
by, or sponsored by MacPaw. Pearcleaner and Mole belong to their own authors.

## Platforms

macOS 12 or later, Apple silicon, today. Windows is not supported, and the code
is not pretending otherwise: launchd paths, the helper script, `statfs`, the
kernel counters, the two line menu bar titles and the trash call are macOS code.
Those live in `src/util.rs`, `src/helper.rs`, `src/metrics.rs`, `src/tray.rs` and
`src/scan.rs`, so a port starts there rather than in the UI. Nothing is promised until it runs.

The window, the scanners and most of the UI are portable already; the cleanup
rules are not.

## Contributing

Bug reports, patches and new cleaner categories are welcome. Read
[CONTRIBUTING.md](CONTRIBUTING.md) first, it is short and mostly about not
deleting the wrong folder. Two things specific to this project:

- **Contributions written with AI must say so** in the pull request. See
  [AI_POLICY.md](AI_POLICY.md).
- **Security issues go through private reporting**, not public issues. See
  [SECURITY.md](SECURITY.md).

## Sponsors

Tidy is free and MIT licensed, and it will stay that way. If it saved you a
subscription, sponsorship pays for the Apple Developer ID that would make the
download notarised.

## Licence

MIT. See [LICENSE](LICENSE).
