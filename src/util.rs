use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/Users".into()))
}

pub fn support_dir() -> PathBuf {
    let p = home().join("Library/Application Support/Tidy");
    let _ = fs::create_dir_all(&p);
    p
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Space a file really takes on disk, in bytes. `len()` lies for sparse files
/// and compressed files, which is why Finder and Tidy disagree otherwise.
pub fn file_size(md: &fs::Metadata) -> u64 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        md.blocks() * 512
    }
    #[cfg(not(unix))]
    {
        md.len()
    }
}

pub fn dir_size(path: &Path) -> u64 {
    let md = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(_) => return 0,
    };
    if md.file_type().is_symlink() {
        return 0;
    }
    if md.is_file() {
        return file_size(&md);
    }
    let mut total = 0u64;
    let rd = match fs::read_dir(path) {
        Ok(r) => r,
        Err(_) => return 0,
    };
    for entry in rd.flatten() {
        let p = entry.path();
        let m = match fs::symlink_metadata(&p) {
            Ok(m) => m,
            Err(_) => continue,
        };
        if m.file_type().is_symlink() {
            continue;
        }
        if m.is_dir() {
            total += dir_size(&p);
        } else if m.is_file() {
            total += file_size(&m);
        }
    }
    total
}

pub fn entries(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .map(|rd| rd.flatten().map(|e| e.path()).collect())
        .unwrap_or_default()
}

pub fn run(program: &str, args: &[&str]) -> (bool, String) {
    match Command::new(program).args(args).output() {
        Ok(o) => {
            let mut s = String::from_utf8_lossy(&o.stdout).to_string();
            s.push_str(&String::from_utf8_lossy(&o.stderr));
            (o.status.success(), s.trim().to_string())
        }
        Err(e) => (false, e.to_string()),
    }
}

pub fn plist(path: &Path) -> Option<serde_json::Value> {
    let (ok, out) = run(
        "/usr/bin/plutil",
        &["-convert", "json", "-o", "-", &path.to_string_lossy()],
    );
    if !ok {
        return None;
    }
    serde_json::from_str(&out).ok()
}

/// Paths the cleaner is allowed to touch. Everything else is refused before any IO.
pub fn safe_target(p: &Path) -> bool {
    let h = home();
    let s = p.to_string_lossy();
    if s.contains("/../") || s.ends_with("/..") || s == "/" || !p.is_absolute() {
        return false;
    }
    if p == h || h.starts_with(p) {
        return false;
    }
    if let Ok(m) = fs::symlink_metadata(p) {
        if m.file_type().is_symlink() {
            return false;
        }
    }
    if p.starts_with(&h) {
        return true;
    }
    for root in [
        "/Library/Caches",
        "/Library/Logs",
        "/private/var/log",
        "/tmp",
        "/private/tmp",
    ] {
        if p.starts_with(root) {
            return true;
        }
    }
    if p.starts_with("/Volumes") && s.contains("/.Trashes") {
        return true;
    }
    if p.starts_with("/Applications") && p.extension().map(|e| e == "app").unwrap_or(false) {
        return true;
    }
    // Uninstalling an app must take its login items and privileged helper with
    // it, otherwise a root agent outlives the app it belongs to.
    let parent = p.parent();
    if parent == Some(Path::new("/Library/LaunchDaemons"))
        || parent == Some(Path::new("/Library/LaunchAgents"))
    {
        return p.extension().map(|e| e == "plist").unwrap_or(false);
    }
    if parent == Some(Path::new("/Library/PrivilegedHelperTools")) {
        return true;
    }
    false
}

fn rm_rf(p: &Path) -> std::io::Result<()> {
    let md = fs::symlink_metadata(p)?;
    if md.is_dir() {
        fs::remove_dir_all(p)
    } else {
        fs::remove_file(p)
    }
}

pub fn delete(paths: &[PathBuf], permanent: bool) -> (u64, Vec<String>) {
    let (freed, errors, _) = delete_maybe_admin(paths, permanent, false);
    (freed, errors)
}

pub fn remove_user_target(p: &Path, permanent: bool) -> Result<(), String> {
    if !safe_target(p) {
        return Err(format!("refused: {}", p.display()));
    }
    if permanent {
        rm_rf(p).map_err(|e| e.to_string())
    } else {
        trash::delete(p).map_err(|e| e.to_string())
    }
}

/// Removes what the user owns; asks for the admin password once for the rest.
/// System caches and logs are deleted outright: root-owned files cannot go to
/// the user's Trash, and everything here is rebuilt by macOS on demand.
pub fn delete_admin(paths: &[PathBuf], permanent: bool) -> (u64, Vec<String>, bool) {
    delete_maybe_admin(paths, permanent, true)
}

fn delete_maybe_admin(
    paths: &[PathBuf],
    permanent: bool,
    allow_admin: bool,
) -> (u64, Vec<String>, bool) {
    let mut freed = 0;
    let mut errors = Vec::new();
    let mut blocked: Vec<(PathBuf, u64)> = Vec::new();
    for p in paths {
        if !p.exists() {
            continue;
        }
        if !safe_target(p) {
            errors.push(format!("refused: {}", p.display()));
            continue;
        }
        let size = dir_size(p);
        if allow_admin && !p.starts_with(home()) && !writable_dir(p) {
            blocked.push((p.clone(), size));
            continue;
        }
        match remove_user_target(p, permanent) {
            Ok(_) => freed += size,
            Err(e) => {
                if allow_admin && is_permission(&e) {
                    blocked.push((p.clone(), size));
                } else {
                    errors.push(format!("{}: {e}", p.display()));
                }
            }
        }
    }
    if blocked.is_empty() {
        return (freed, errors, false);
    }
    match root_rm(&blocked.iter().map(|(p, _)| p.clone()).collect::<Vec<_>>()) {
        Ok(n) => {
            freed += blocked.iter().take(n).map(|(_, s)| s).sum::<u64>();
            if n < blocked.len() {
                errors.push(format!(
                    "{} items still needed root access",
                    blocked.len() - n
                ));
            }
        }
        Err(e) => errors.push(e),
    }
    (freed, errors, true)
}

/// True when the parent folder accepts a new file, which is what decides
/// whether an unlink will work without root.
fn writable_dir(p: &Path) -> bool {
    let parent = match p.parent() {
        Some(d) => d,
        None => return false,
    };
    let probe = parent.join(format!(".tidy-probe-{}", std::process::id()));
    match fs::File::create(&probe) {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

fn is_permission(e: &str) -> bool {
    e.contains("Permission denied")
        || e.contains("os error 13")
        || e.contains("Operation not permitted")
}

/// Root-owned paths go through the one-time helper. No prompt after setup.
fn root_rm(paths: &[PathBuf]) -> Result<usize, String> {
    let list: Vec<String> = paths.iter().map(|p| p.display().to_string()).collect();
    let mut args: Vec<&str> = vec!["rm"];
    args.extend(list.iter().map(|s| s.as_str()));
    let (ok, out) = crate::helper::call_ready(&args);
    if ok {
        Ok(paths.len())
    } else if out.to_lowercase().contains("cancel") || out.contains("-128") {
        Err("admin access cancelled, system items were kept".into())
    } else {
        Err(format!("admin cleanup failed: {out}"))
    }
}

pub fn walk_files(root: &Path, max_depth: u32, out: &mut Vec<PathBuf>) {
    fn rec(dir: &Path, depth: u32, max: u32, out: &mut Vec<PathBuf>) {
        if depth > max {
            return;
        }
        let rd = match fs::read_dir(dir) {
            Ok(r) => r,
            Err(_) => return,
        };
        for e in rd.flatten() {
            let p = e.path();
            let md = match e.metadata() {
                Ok(m) => m,
                Err(_) => continue,
            };
            if md.is_dir() {
                rec(&p, depth + 1, max, out);
            } else if md.is_file() {
                out.push(p);
            }
        }
    }
    rec(root, 0, max_depth, out);
}

pub fn is_macho(path: &Path) -> bool {
    use std::io::Read;
    let mut f = match fs::File::open(path) {
        Ok(f) => f,
        Err(_) => return false,
    };
    let mut b = [0u8; 4];
    if f.read_exact(&mut b).is_err() {
        return false;
    }
    matches!(
        u32::from_be_bytes(b),
        0xFEEDFACE | 0xFEEDFACF | 0xCEFAEDFE | 0xCFFAEDFE | 0xCAFEBABE
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_roots_and_relative_paths() {
        assert!(!safe_target(Path::new("/")));
        assert!(!safe_target(Path::new("relative/path")));
        assert!(!safe_target(Path::new("/etc/hosts")));
        assert!(!safe_target(Path::new("/System/Library/CoreServices")));
        assert!(!safe_target(Path::new("/Users/x/../../etc")));
    }

    #[test]
    fn refuses_the_home_folder_and_its_parents() {
        let h = home();
        assert!(!safe_target(&h));
        if let Some(parent) = h.parent() {
            assert!(!safe_target(parent));
            assert!(!safe_target(&parent.join("someone-else")));
        }
    }

    #[test]
    fn allows_user_files_and_system_cache_roots() {
        let h = home();
        assert!(safe_target(&h.join("Library/Caches/com.example.app")));
        assert!(safe_target(&h.join("Downloads/old.dmg")));
        assert!(safe_target(Path::new("/Library/Caches/com.example.app")));
        assert!(safe_target(Path::new(
            "/Library/Logs/DiagnosticReports/x.ips"
        )));
        assert!(safe_target(Path::new("/private/var/log/install.log")));
        assert!(safe_target(Path::new("/Volumes/Backup/.Trashes/501/x")));
        assert!(safe_target(Path::new("/Applications/Slack.app")));
        assert!(!safe_target(Path::new("/Applications/notes.txt")));
    }

    #[test]
    fn allows_app_leftovers_in_root_owned_folders() {
        assert!(safe_target(Path::new(
            "/Library/LaunchDaemons/com.example.agent.plist"
        )));
        assert!(safe_target(Path::new(
            "/Library/LaunchAgents/com.example.agent.plist"
        )));
        assert!(safe_target(Path::new(
            "/Library/PrivilegedHelperTools/com.example.agent"
        )));

        // Direct children only, plists only: nothing that could walk out again.
        assert!(!safe_target(Path::new(
            "/Library/LaunchDaemons/com.example.agent"
        )));
        assert!(!safe_target(Path::new(
            "/Library/LaunchDaemons/sub/com.example.plist"
        )));
        assert!(!safe_target(Path::new(
            "/Library/PrivilegedHelperTools/sub/agent"
        )));
        assert!(!safe_target(Path::new(
            "/Library/LaunchDaemons/../Caches/x"
        )));
    }

    #[test]
    fn measures_allocated_space_not_apparent_size() {
        let root = std::env::temp_dir().join(format!("tidy-size-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("nested")).unwrap();
        fs::write(root.join("a.bin"), vec![0u8; 64 * 1024]).unwrap();
        fs::write(root.join("nested/b.bin"), vec![0u8; 32 * 1024]).unwrap();

        let size = dir_size(&root);
        assert!(
            size >= 96 * 1024,
            "allocated blocks should cover both files: {size}"
        );

        // Sparse files prove the difference: `len()` counts holes, blocks do not.
        let sparse = root.join("sparse.bin");
        let f = fs::File::create(&sparse).unwrap();
        f.set_len(8 * 1024 * 1024).unwrap();
        drop(f);
        let md = fs::metadata(&sparse).unwrap();
        assert_eq!(md.len(), 8 * 1024 * 1024);
        assert!(
            file_size(&md) < md.len() / 4,
            "sparse file should not count its holes"
        );

        fs::remove_dir_all(&root).unwrap();
    }
}
