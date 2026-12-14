# Security policy

Tidy asks for admin rights once and then deletes files without further prompts.
That is the design, and it means the interesting bugs here are the ones that make
it delete something it should have refused.

## Reporting

Use GitHub's private vulnerability reporting: **Security → Report a vulnerability**
on this repository. Please do not open a public issue first.

Include the Tidy version, your macOS version, the exact steps, and the path that
was wrongly touched. A macOS log excerpt or a short screen recording helps.

Expect an acknowledgement within 3 days and an assessment within 10. If the issue
is confirmed, a fix and a release usually follow within two weeks.

## What counts

| Issue | Example |
| --- | --- |
| Allowlist bypass | A path outside the allowed roots gets deleted |
| Traversal or symlink escape | `..` segments or a symlink pointing a safe path at a protected one |
| Helper abuse | `/usr/local/libexec/tidy-helper` runs a command or path it should refuse |
| Privilege confusion | Something that turns the passwordless sudo rule into general root |
| Injection through the UI bridge | Content in the webview reaching the CLI with attacker-chosen arguments |

## What is already known

- **The build is ad hoc signed, not notarised.** macOS will warn on first launch.
  That is expected for now and is not a vulnerability.
- **The helper is a shell script with a pattern allowlist.** It is intentionally
  readable, and it is the part most worth attacking. Reports about it are
  welcome, especially where the patterns are wider than they look.
- **Homebrew packages** use the owning installation's `brew` as the current
  user. Browsing reads local receipts. Preview and uninstall can cause Homebrew
  to fetch metadata. Tidy disables Homebrew analytics, automatic updates and
  automatic dependency removal. The dry run checks package scope. Homebrew's
  uninstall scripts control their own file operations. Tidy only removes selected
  user leftovers after verifying removal and does not use its admin helper here.
  Tidy treats literal paths in `zap` and `uninstall` as hints. It checks the app
  name and bundle ID for named support folders, reads extension IDs from the
  bundle and checks macOS creator metadata for team-prefixed widget groups.
  It skips overlapping claims from other casks and checks file metadata inside
  selected folders again before cleanup. Tidy never expands wildcards or runs
  the cask's `zap` steps. A group can still
  be shared with an app that Homebrew does not manage.
- **Uninstalling an ordinary app can remove its login items and privileged helper.**
  The helper therefore deletes direct children of `/Library/LaunchDaemons`,
  `/Library/LaunchAgents` and `/Library/PrivilegedHelperTools`, and boots the job
  out of `launchd` first. Those patterns exist because an uninstall that leaves a
  root agent running is not an uninstall. Any process running as you can invoke
  that rule, so the worst case is removing another app's helper, not a root
  shell.
- **Reading browser history, cookies and saved logins** requires Full Disk
  Access and only ever reads. Reports that this data leaves the machine would be
  critical.
- **Update checks** send a GET request to `api.github.com` for release notes
  when you check manually or opt in to checking at launch. The request includes
  no device identifier, scan results or process data.
- **The optional menu bar monitor** reads local CPU, memory, disk and network
  counters once a second, including when the main window is closed. It keeps up
  to 120 samples in memory. Opening a panel also reads per-process usage, names,
  executable paths and application icons. The Network panel runs `nettop` in
  numeric mode to avoid DNS lookups. Tidy keeps these readings on your Mac.

## Not a vulnerability

- Tidy needs your password once to clean `/Library`. Declining it is supported.
- Tidy can delete files you own. That is the product.
- The app cannot clean root-owned files on a machine where the helper was never
  installed.
