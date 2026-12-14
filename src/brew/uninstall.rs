use super::*;
use crate::{scan, util};
use std::os::unix::{fs::MetadataExt, process::CommandExt};
use std::process::{Command, Stdio};

const CHANGED: &str = "Installation or selection changed. Refresh Apps and preview again.";

pub(super) fn check_config(prefix: &Path) -> Result<(), String> {
    // brew loads these after the caller's environment, including SUDO_ASKPASS.
    for path in [
        PathBuf::from("/etc/homebrew/brew.env"),
        prefix.join("etc/homebrew/brew.env"),
        util::home().join(".homebrew/brew.env"),
    ] {
        let text = match fs::read_to_string(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => return Err("Cannot verify brew.env. Use Terminal.".into()),
            Ok(text) => text,
        };
        for line in text.lines().map(str::trim) {
            let key = line.split('=').next().unwrap_or_default();
            if matches!(
                key,
                "SUDO_ASKPASS"
                    | "HOMEBREW_XDG_CONFIG_HOME"
                    | "HOMEBREW_CASK_OPTS"
                    | "HOMEBREW_SUDO_ASKPASS"
            ) || matches!(
                key,
                "HOMEBREW_NO_AUTOREMOVE"
                    | "HOMEBREW_NO_INSTALL_CLEANUP"
                    | "HOMEBREW_NO_AUTO_UPDATE"
                    | "HOMEBREW_NO_ANALYTICS"
            ) && !line.ends_with("=1")
            {
                return Err(format!(
                    "Check {key} in brew.env before using Tidy, or uninstall from Terminal."
                ));
            }
        }
    }
    Ok(())
}

impl Package {
    fn flag(&self) -> &str {
        match self.key.kind {
            Kind::Cask => "--cask",
            Kind::Formula => "--formula",
        }
    }
    fn brew(&self, args: &[&str]) -> Result<String, String> {
        check_config(&self.key.prefix)?;
        let bin = self.key.prefix.join("bin");
        let exe = bin.join("brew");
        let real = exe
            .canonicalize()
            .map_err(|_| "Homebrew is unavailable. Check it in Terminal.")?;
        if real != exe && real != self.key.prefix.join("Homebrew/bin/brew") {
            return Err("Unexpected Homebrew executable.".into());
        }
        let mut cmd = Command::new(exe);
        cmd.env_clear()
            .env("HOME", util::home())
            .env("USER", env::var_os("USER").unwrap_or_default())
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin:/usr/sbin:/sbin", bin.display()),
            )
            .env("HOMEBREW_NO_AUTO_UPDATE", "1")
            .env("HOMEBREW_NO_ANALYTICS", "1")
            .env("HOMEBREW_NO_AUTOREMOVE", "1")
            .env("HOMEBREW_NO_INSTALL_CLEANUP", "1")
            .env("HOMEBREW_NO_COLOR", "1")
            .env("NONINTERACTIVE", "1")
            .current_dir("/")
            .stdin(Stdio::null())
            .args(args);
        // Detach from the CLI's controlling terminal so sudo cannot prompt there.
        unsafe {
            cmd.pre_exec(|| {
                if libc::setsid() < 0 {
                    Err(std::io::Error::last_os_error())
                } else {
                    Ok(())
                }
            });
        }
        let out = cmd.output().map_err(|e| e.to_string())?;
        if !out.status.success() || !out.stderr.is_empty() {
            let err = String::from_utf8_lossy(&out.stderr);
            return Err(format!(
                "Homebrew could not complete the operation. Check in Terminal. {}",
                err.lines().next().unwrap_or_default()
            ));
        }
        String::from_utf8(out.stdout).map_err(|_| "Unreadable Homebrew output.".into())
    }
}

pub(super) fn parse_preview(pkg: &Package, text: &str) -> Result<(), String> {
    let token = &pkg.key.token;
    let header = match pkg.key.kind {
        Kind::Cask => format!("Would uninstall Cask {token}"),
        Kind::Formula => format!("Would uninstall {token} {}", pkg.version),
    };
    let mut lines = text.trim().lines();
    let keg = pkg.root().join(&pkg.version);
    if lines.next() != Some(header.as_str())
        || !lines.all(|line| {
            let p = Path::new(line);
            pkg.key.kind == Kind::Formula
                && p.starts_with(&pkg.key.prefix)
                && p.is_symlink()
                && p.canonicalize()
                    .is_ok_and(|target| target.starts_with(&keg))
        })
    {
        return Err(
            "Could not confirm a single-package uninstall. Check the dry run in Terminal.".into(),
        );
    }
    Ok(())
}

// A directory's own timestamps do not change when a nested file is edited.
// Measure and fingerprint the same tree without reading files or following links.
fn measure(path: &Path, hash: &mut blake3::Hasher) -> std::io::Result<u64> {
    let md = path.symlink_metadata()?;
    hash.update(path.as_os_str().as_encoded_bytes())
        .update(&[0]);
    for field in [
        md.dev(),
        md.ino(),
        md.len(),
        md.ctime() as u64,
        md.ctime_nsec() as u64,
    ] {
        hash.update(&field.to_le_bytes());
    }
    if !md.is_dir() {
        return Ok(if md.is_file() {
            util::file_size(&md)
        } else {
            0
        });
    }
    let mut children = fs::read_dir(path)?
        .map(|e| e.map(|e| e.path()))
        .collect::<std::io::Result<Vec<_>>>()?;
    children.sort_unstable();
    children.iter().map(|p| measure(p, hash)).sum()
}

fn snapshot(path: &Path) -> Option<(Value, u64)> {
    if !util::safe_target(path) || path.canonicalize().ok()? != path {
        return None;
    }
    let mut hash = blake3::Hasher::new();
    let size = measure(path, &mut hash).ok()?;
    Some((json!(hash.finalize().to_hex().to_string()), size))
}

fn identity(path: &Path) -> Option<Value> {
    snapshot(path).map(|(stamp, _)| stamp)
}

fn extension_ids(app: &Path, id: &str) -> Vec<String> {
    let plugins = app.join("Contents/PlugIns");
    if plugins.canonicalize().as_ref().ok() != Some(&plugins) {
        return Vec::new();
    }
    entries(&plugins)
        .into_iter()
        .filter_map(|plugin| {
            let path = plugin.join("Contents/Info.plist");
            if plugin.extension()? != "appex"
                || path.canonicalize().ok()? != path
                || !path.is_file()
            {
                return None;
            }
            let info = util::plist(&path)?;
            let child = info["CFBundleIdentifier"].as_str()?;
            let suffix = child.strip_prefix(id)?.strip_prefix('.')?;
            valid_token(suffix).then(|| child.to_owned())
        })
        .collect()
}

// Only accept a team-prefixed group for an embedded extension when macOS
// identifies this app as its creator. A name in a cask alone is not ownership.
fn group_metadata(group: &str) -> PathBuf {
    util::home()
        .join("Library/Group Containers")
        .join(group)
        .join(".com.apple.containermanagerd.metadata.plist")
}

fn group_proof(group: &str, id: &str, extensions: &[String]) -> Option<Value> {
    let (team, child) = group.split_once('.')?;
    if team.len() != 10
        || !team
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        || !extensions.iter().any(|ext| ext.eq_ignore_ascii_case(child))
    {
        return None;
    }
    let path = group_metadata(group);
    let stamp = identity(&path)?;
    if !path.is_file() {
        return None;
    }
    let meta = util::plist(&path)?;
    (meta["MCMMetadataIdentifier"] == group && meta["MCMMetadataCreator"] == id).then_some(stamp)
}

impl Inventory {
    fn app_data(&self, pkg: &Package, app: &Path, id: &str, leftovers: &mut Vec<Value>) {
        let library = util::home().join("Library");
        let extensions = extension_ids(app, id);
        let matches = |name: &str| name == id || extensions.iter().any(|ext| ext == name);
        let mut candidates = std::collections::BTreeMap::new();
        // Generate literal paths before measuring anything. Never expand a zap pattern.
        for root in [
            "Application Support",
            "Caches",
            "Logs",
            "Preferences",
            "Containers",
            "Group Containers",
            "Saved Application State",
            "WebKit",
            "HTTPStorages",
            "Cookies",
            "LaunchAgents",
            "Application Scripts",
        ] {
            candidates.insert(format!("{root}/{id}"), None);
        }
        for (root, suffix) in [
            ("Preferences", "plist"),
            ("LaunchAgents", "plist"),
            ("Saved Application State", "savedState"),
            ("Cookies", "binarycookies"),
            ("HTTPStorages", "binarycookies"),
        ] {
            candidates.insert(format!("{root}/{id}.{suffix}"), None);
        }
        for hint in &pkg.user_hints {
            let Some((root, name)) = hint.split_once('/') else {
                continue;
            };
            if !valid_token(name) {
                continue;
            }
            let proof = match root {
                "Application Support"
                    if app.file_stem().is_some_and(|stem| stem == name)
                        && id
                            .rsplit('.')
                            .next()
                            .is_some_and(|part| part.eq_ignore_ascii_case(name)) =>
                {
                    None
                }
                "Containers" | "Application Scripts" if matches(name) => None,
                "Application Scripts" | "Group Containers" => {
                    let Some(proof) = group_proof(name, id, &extensions) else {
                        continue;
                    };
                    Some(proof)
                }
                _ => continue,
            };
            if library
                .join(hint)
                .symlink_metadata()
                .is_ok_and(|m| m.is_dir())
            {
                candidates.insert(hint.clone(), proof);
            }
        }
        for (relative, proof) in candidates {
            let candidate = relative.to_lowercase();
            if self.packages.iter().any(|other| {
                other.key != pkg.key
                    && other.user_hints.iter().any(|s| {
                        let claim = s.to_lowercase();
                        Path::new(&claim).starts_with(&candidate)
                            || Path::new(&candidate).starts_with(&claim)
                    })
            }) {
                continue;
            }
            let path = library.join(relative);
            if let Some((stamp, size)) = snapshot(&path) {
                leftovers.push(json!({"path":path,"stamp":stamp,"size":size,"group_stamp":proof}));
            }
        }
    }

    fn checked(&self, key: &Key) -> Result<&Package, String> {
        let pkg = self
            .packages
            .iter()
            .find(|p| p.key == *key)
            .ok_or(CHANGED)?;
        if let Some(reason) = &pkg.blocked {
            return Err(reason.clone());
        }
        for app in &pkg.apps {
            if self.owner(app)? != Some(pkg) || !app.is_dir() {
                return Err(CHANGED.into());
            }
        }
        Ok(pkg)
    }

    pub fn preview(&self, key: &Key) -> Result<Value, String> {
        let pkg = self.checked(key)?;
        if key.kind == Kind::Formula {
            let users = pkg.brew(&["uses", "--installed", "--recursive", &key.token])?;
            if !users.trim().is_empty() {
                return Err(format!(
                    "Required by {}. Remove those packages first.",
                    users.split_whitespace().collect::<Vec<_>>().join(", ")
                ));
            }
        }
        let dry = pkg.brew(&["uninstall", "--dry-run", pkg.flag(), &key.token])?;
        parse_preview(pkg, &dry)?;
        let mut leftovers = Vec::new();
        let mut bundles = Vec::new();
        for app in &pkg.apps {
            let info = util::plist(&app.join("Contents/Info.plist")).ok_or(CHANGED)?;
            let id = info["CFBundleIdentifier"]
                .as_str()
                .filter(|id| valid_token(id) && id.contains('.'))
                .ok_or("Cannot verify the app's bundle identifier.")?;
            let md = app.metadata().map_err(|_| CHANGED)?;
            bundles.push(json!([
                id,
                info["CFBundleVersion"],
                info["CFBundleShortVersionString"],
                md.dev(),
                md.ino()
            ]));
            self.app_data(pkg, app, id, &mut leftovers);
        }
        leftovers.sort_by(|a, b| a["path"].as_str().cmp(&b["path"].as_str()));
        leftovers.dedup();
        Ok(json!({"package":pkg,"bundles":bundles,"leftovers":leftovers,"dry":dry.trim()}))
    }
}

pub fn remove(plan: &Value, selected: &[String], permanent: bool) -> Result<Value, String> {
    let _lock = crate::gui_lock(&util::support_dir().join("uninstall.lock"))
        .map_err(|e| e.to_string())?
        .ok_or("Another uninstall is running.")?;
    let result = remove_with(plan, selected, permanent, Inventory::discover)?;
    crate::api::log_brew(&plan["package"]["key"], &result);
    Ok(result)
}

pub(super) fn remove_with(
    plan: &Value,
    selected: &[String],
    permanent: bool,
    discover: impl Fn() -> Inventory,
) -> Result<Value, String> {
    let key: Key = serde_json::from_value(plan["package"]["key"].clone()).map_err(|_| CHANGED)?;
    let inv = discover();
    let pkg = inv.checked(&key)?;
    let fresh = inv.preview(&key)?;
    if ["package", "bundles", "dry"]
        .iter()
        .any(|k| fresh[k] != plan[k])
    {
        return Err(CHANGED.into());
    }
    let items = fresh["leftovers"].as_array().ok_or(CHANGED)?;
    let mut targets = Vec::new();
    for path in selected {
        let item = items.iter().find(|i| i["path"] == *path).ok_or(CHANGED)?;
        if targets.contains(&item)
            || !plan["leftovers"]
                .as_array()
                .is_some_and(|old| old.contains(item))
        {
            return Err(CHANGED.into());
        }
        targets.push(item);
    }
    for app in &pkg.apps {
        scan::quit_app(app, false)?;
    }
    if discover().checked(&key)? != pkg {
        return Err(CHANGED.into());
    }
    let cmd = pkg.brew(&["uninstall", pkg.flag(), &key.token]);
    let root = pkg.root();
    let gone = |path: &Path| {
        path.symlink_metadata()
            .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
    };
    let absent = gone(&root) || fs::read_dir(&root).is_ok_and(|mut d| d.next().is_none());
    let removed = absent && pkg.apps.iter().all(|a| gone(a));
    let mut errors = Vec::new();
    let mut cleaned = 0;
    if let Err(e) = cmd {
        errors.push(e);
    }
    if !removed {
        errors.push("Could not verify removal. Check the package and its apps in Terminal.".into());
    }
    if errors.is_empty() {
        // Check group scripts while their companion container still exists.
        targets.sort_by_key(|item| item["path"].as_str());
        for item in targets {
            let path = PathBuf::from(item["path"].as_str().unwrap());
            let group_changed = !item["group_stamp"].is_null()
                && path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .and_then(|group| identity(&group_metadata(group)))
                    .as_ref()
                    != Some(&item["group_stamp"]);
            if group_changed || identity(&path).as_ref() != Some(&item["stamp"]) {
                errors.push(format!("Skipped changed item: {}", path.display()));
                continue;
            }
            if util::remove_user_target(&path, permanent).is_ok() && gone(&path) {
                cleaned += 1;
            } else {
                errors.push(format!("Could not remove {}", path.display()));
            }
        }
    }
    Ok(json!({"removed":removed,"errors":errors,"cleaned":cleaned}))
}
