//! One-time admin setup.
//!
//! macOS will not let a normal app touch root-owned files, Full Disk Access or
//! not. The usual answer is an installer that asks for the password once and
//! leaves a small privileged helper behind. That is what this does: the first
//! admin action installs `/usr/local/libexec/tidy-helper` plus a sudoers rule
//! that allows exactly that one script. After that, cleaning runs without a
//! single prompt.
//!
//! The helper checks every path against its own allowlist, because a passwordless
//! sudo rule can be called by any process running as the same user.

use crate::util::run;
use std::fs;
use std::path::PathBuf;

pub const HELPER: &str = "/usr/local/libexec/tidy-helper";
const RULE: &str = "/etc/sudoers.d/tidy";

const SCRIPT: &str = r#"#!/bin/sh
# Tidy helper. Installed once; limited to regenerable system files, app bundles
# and the leftovers an uninstall has to take with it.
set -u
cmd=${1:-}
[ $# -gt 0 ] && shift
case "$cmd" in
  ping) echo ok ;;
  rm)
    rc=0
    for p in "$@"; do
      # No path traversal: every allowed pattern is anchored in a real folder.
      case "$p" in
        */../*|*/..) echo "refused $p" >&2; rc=1; continue ;;
      esac
      case "$p" in
        /Library/LaunchDaemons/*.plist|/Library/LaunchAgents/*.plist)
          d=${p%/*}
          if [ "$d" != /Library/LaunchDaemons ] && [ "$d" != /Library/LaunchAgents ]; then
            echo "refused $p" >&2; rc=1; continue
          fi
          l=$(/usr/libexec/PlistBuddy -c 'Print :Label' "$p" 2>/dev/null)
          if [ -n "$l" ]; then
            case "$d" in
              /Library/LaunchDaemons) /bin/launchctl bootout "system/$l" 2>/dev/null || true ;;
              *) [ -n "${SUDO_UID:-}" ] && /bin/launchctl bootout "gui/$SUDO_UID/$l" 2>/dev/null || true ;;
            esac
          fi
          /bin/rm -rf -- "$p" 2>/dev/null || exit 1 ;;
        /Library/PrivilegedHelperTools/*)
          n=${p##*/}
          if [ -z "$n" ] || [ "$n" = "." ] || [ "${p%/*}" != /Library/PrivilegedHelperTools ]; then
            echo "refused $p" >&2; rc=1; continue
          fi
          /bin/rm -rf -- "$p" 2>/dev/null || exit 1 ;;
        /Library/Caches/?*|/Library/Logs/?*|/private/var/log/?*|/private/tmp/?*|/tmp/?*|/Volumes/*/.Trashes/?*|/Applications/?*.app)
          /bin/rm -rf -- "$p" 2>/dev/null || exit 1 ;;
        *) echo "refused $p" >&2; rc=1 ;;
      esac
    done
    exit "$rc" ;;
  dns) /usr/bin/dscacheutil -flushcache; /usr/bin/killall -HUP mDNSResponder 2>/dev/null || true ;;
  purge) /usr/sbin/purge ;;
  snapshots) /usr/bin/tmutil thinlocalsnapshots / 1000000000 4 ;;
  spotlight) /usr/bin/mdutil -E / ;;
  *) echo "unknown task $cmd" >&2; exit 2 ;;
esac
"#;

fn temp_script(name: &str, body: &str) -> Result<PathBuf, String> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let unique = NEXT.fetch_add(1, Ordering::Relaxed);
    let p = std::env::temp_dir().join(format!("tidy-{}-{unique}-{name}", std::process::id()));
    fs::write(&p, body).map_err(|e| e.to_string())?;
    Ok(p)
}

fn applescript(cmd: &str) -> (bool, String) {
    let escaped = cmd.replace('\\', "\\\\").replace('"', "\\\"");
    run(
        "/usr/bin/osascript",
        &[
            "-e",
            &format!("do shell script \"{escaped}\" with administrator privileges"),
        ],
    )
}

pub fn installed() -> bool {
    // A helper left behind by an older version keeps its old allowlist, so an
    // upgrade has to count as "not installed" and ask once more.
    let current = fs::read_to_string(HELPER)
        .map(|s| s == SCRIPT)
        .unwrap_or(false);
    current && {
        let (ok, out) = run("/usr/bin/sudo", &["-n", HELPER, "ping"]);
        ok && out.contains("ok")
    }
}

pub fn setup() -> Result<(), String> {
    if installed() {
        return Ok(());
    }
    let helper = temp_script("helper", SCRIPT)?;
    let user = std::env::var("USER").unwrap_or_else(|_| "root".into());
    let install = format!(
        "set -e\n\
         /usr/bin/install -d -m 755 /usr/local/libexec\n\
         /usr/bin/install -m 755 -o root -g wheel '{h}' {H}\n\
         /bin/echo '{u} ALL=(root) NOPASSWD: {H}' > {R}\n\
         /usr/sbin/chown root:wheel {R}\n\
         /bin/chmod 440 {R}\n\
         /usr/sbin/visudo -c > /dev/null",
        h = helper.display(),
        u = user,
        H = HELPER,
        R = RULE
    );
    let setup = temp_script("setup", &install)?;
    let (ok, out) = applescript(&format!("/bin/sh {}", setup.display()));
    let _ = fs::remove_file(&helper);
    let _ = fs::remove_file(&setup);
    if !ok {
        return Err(
            if out.to_lowercase().contains("cancel") || out.contains("-128") {
                "setup cancelled".into()
            } else {
                format!("setup failed: {out}")
            },
        );
    }
    if !installed() {
        return Err("helper installed but not answering".into());
    }
    Ok(())
}

pub fn remove() -> Result<(), String> {
    let (ok, out) = applescript(&format!("/bin/rm -f {HELPER} {RULE}", RULE = RULE));
    if ok {
        Ok(())
    } else {
        Err(out)
    }
}

/// True when a task ran through the helper, false when it fell back to a prompt.
pub fn call(args: &[&str]) -> (bool, String) {
    let (ok, out) = run("/usr/bin/sudo", &[&["-n", HELPER], args].concat());
    (ok, out)
}

/// Runs a helper command, installing the helper first if this is the first time.
pub fn call_ready(args: &[&str]) -> (bool, String) {
    if !installed() {
        if let Err(e) = setup() {
            return (false, e);
        }
    }
    call(args)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::process::Command;

    fn script() -> PathBuf {
        super::temp_script("helper-test", super::SCRIPT).expect("write helper")
    }

    /// Runs the real embedded script, without sudo, against throwaway paths.
    fn helper(args: &[&str]) -> (bool, String) {
        let out = Command::new("/bin/sh")
            .arg(script())
            .args(args)
            .output()
            .expect("run helper");
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stderr).trim().to_string(),
        )
    }

    fn tmp(name: &str) -> PathBuf {
        PathBuf::from(format!("/tmp/tidy-helper-{name}-{}", std::process::id()))
    }

    #[test]
    fn the_helper_script_parses() {
        let out = Command::new("/bin/sh")
            .arg("-n")
            .arg(script())
            .output()
            .expect("check script");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    #[test]
    fn the_helper_deletes_inside_an_allowed_root() {
        let dir = tmp("allowed");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create dir");
        let junk = dir.join("junk.bin");
        fs::write(&junk, b"x").expect("write junk");

        let (ok, err) = helper(&["rm", junk.to_str().unwrap()]);
        assert!(ok, "{err}");
        assert!(!junk.exists(), "allowed file should be gone");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_helper_refuses_to_remove_the_folder_itself() {
        let root = tmp("pht-root");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create root");
        let body = super::SCRIPT.replace("/Library/PrivilegedHelperTools", root.to_str().unwrap());
        let path = super::temp_script("pht-test", &body).expect("write helper");

        for operand in [
            format!("{}/", root.display()),
            format!("{}/.", root.display()),
        ] {
            let out = Command::new("/bin/sh")
                .arg(&path)
                .args(["rm", &operand])
                .output()
                .expect("run helper");
            assert!(!out.status.success(), "{operand} must fail");
            assert!(
                String::from_utf8_lossy(&out.stderr).contains("refused"),
                "{operand}"
            );
            assert!(root.exists(), "{operand} must leave the folder alone");
        }
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn the_helper_refuses_traversal_and_foreign_paths() {
        let dir = tmp("escape");
        let keep = tmp("keep");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create dir");
        fs::write(&keep, b"x").expect("write keeper");

        let escaping = format!(
            "{}/../tidy-helper-keep-{}",
            dir.display(),
            std::process::id()
        );
        let (ok, err) = helper(&["rm", &escaping]);
        assert!(!ok, "traversal must fail");
        assert!(err.contains("refused"), "{err}");
        assert!(keep.exists(), "the file behind the traversal survived");

        let (ok, err) = helper(&["rm", "/etc/hosts"]);
        assert!(!ok, "a path outside the allowlist must fail");
        assert!(err.contains("refused"), "{err}");
        assert!(std::path::Path::new("/etc/hosts").exists());

        let _ = fs::remove_file(&keep);
        let _ = fs::remove_dir_all(&dir);
    }
}
