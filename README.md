<p align="center">
  <img src="assets/icon.svg" width="92" alt="">
</p>

<h1 align="center">Tidy</h1>

<p align="center">
  A macOS cleaner that fits in 1.5 MB and never phones home.
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-57d9a3.svg" alt="MIT licence"></a>
  <img src="https://img.shields.io/badge/macOS-12%2B-a2a8b0.svg" alt="macOS 12 or later">
  <img src="https://img.shields.io/badge/app-1.5%20MB-ff6b3a.svg" alt="1.5 MB">
  <img src="https://img.shields.io/badge/network%20calls-none-57d9a3.svg" alt="no network calls">
  <a href="https://github.com/Juupeee/tidy/actions/workflows/ci.yml"><img src="https://github.com/Juupeee/tidy/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
</p>

Tidy is a disk cleaner for macOS: it finds the caches, logs, leftover app data,
old downloads and duplicate files that pile up, shows you exactly what each one
costs, and deletes only what you tick. One window, native webview, one 1.5 MB
binary — no Electron, no background daemon, no account, no telemetry.

![Tidy's overview page](docs/overview.png)

## Why another cleaner

- **It is small.** The whole app is 1.5 MB, against 521 MB for CleanMyMac 5 on
  the same disk. A ~1.6 MB binary starts instantly and shows up nowhere in
  Activity Monitor.
- **It tells you what it will delete.** Every list is a set of real paths with
  real sizes, measured as allocated blocks so they match Finder and `du`. Nothing
  runs until you confirm.
- **It cleans code, not just caches.** `node_modules`, Rust `target`, Composer
  `vendor`, virtualenvs and `__pycache__` are the biggest recoverable folders on
  a developer's disk, and most cleaners ignore them. Tidy finds them per project,
  shows how long each project has been idle, and lets you pick one at a time.
- **It has no network code.** No telemetry, no crash reporting, no update pings,
  nothing to opt out of.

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
| **Tools** | The shredder and the same upkeep shortcuts in one place |

Press <kbd>⌘K</kbd> anywhere to jump to a page or start a scan.

### Project junk

The tab that earns its place on a developer's machine. Tidy walks your home
folder and reports every dependency or build folder it recognises, grouped by
ecosystem:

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

**DMG.** Download `Tidy-0.1.0.dmg` from the releases page, open it, drag Tidy to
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
- **No iOS device cleanup, no menu bar monitor, no scheduled background cleaning.**
  Tidy runs when you open it and stops when you close it.
- **No protections against deleting work you have not committed.** A build folder
  is regenerable; a `vendor` directory with local patches in it, as far as Tidy
  knows, is not. Read the list before you tick it.

## Compared to CleanMyMac

| | Tidy | CleanMyMac 5 |
| --- | --- | --- |
| App size on disk | 1.5 MB | 521 MB |
| Background processes | none | menu bar monitor, updater |
| Network calls | none | analytics, update checks |
| Project dependency cleanup | yes | no |
| Treemap storage view | yes | yes |
| App uninstall with leftovers | yes | yes |
| Source available | MIT | closed |
| Price | free | subscription |
| Notarised build | not yet | yes |

CleanMyMac is a trademark of MacPaw Inc. Tidy is not affiliated with, endorsed
by, or sponsored by MacPaw. The numbers above are things anyone can check on
their own disk.

## Contributing

Bug reports, patches and new cleaner categories are welcome — read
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
