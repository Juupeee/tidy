use crate::util::*;
use rayon::prelude::*;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Serialize, Clone)]
pub struct Item {
    pub name: String,
    pub path: String,
    pub size: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sub: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub age_days: Option<u64>,
}

#[derive(Serialize, Clone)]
pub struct Group {
    pub id: String,
    pub title: String,
    pub hint: String,
    pub size: u64,
    pub items: Vec<Item>,
}

fn items_of(paths: Vec<PathBuf>) -> Vec<Item> {
    let mut items: Vec<Item> = paths
        .par_iter()
        .map(|p| Item {
            name: p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default(),
            path: p.to_string_lossy().to_string(),
            size: dir_size(p),
            sub: None,
            age_days: None,
        })
        .filter(|i| i.size > 0)
        .collect();
    items.sort_by_key(|i| std::cmp::Reverse(i.size));
    items.truncate(500);
    items
}

fn group(id: &str, title: &str, hint: &str, dirs: &[PathBuf]) -> Group {
    let mut paths = Vec::new();
    for d in dirs {
        paths.extend(entries(d));
    }
    let items = items_of(paths);
    Group {
        id: id.into(),
        title: title.into(),
        hint: hint.into(),
        size: items.iter().map(|i| i.size).sum(),
        items,
    }
}

pub fn scan_junk() -> Vec<Group> {
    let h = home();
    let mut groups = vec![
        group(
            "user_cache",
            "User Cache Files",
            "Caches your apps rebuild on demand.",
            &[h.join("Library/Caches")],
        ),
        group(
            "system_cache",
            "System Cache Files",
            "Shared caches. Some entries need an admin password to remove.",
            &[PathBuf::from("/Library/Caches")],
        ),
        group(
            "user_logs",
            "User Log Files",
            "Diagnostic output from your apps.",
            &[h.join("Library/Logs")],
        ),
        group(
            "system_logs",
            "System Log Files",
            "Old logs from system services.",
            &[
                PathBuf::from("/Library/Logs"),
                PathBuf::from("/private/var/log"),
            ],
        ),
        group(
            "saved_state",
            "Saved Application State",
            "Window state snapshots kept for the next launch.",
            &[h.join("Library/Saved Application State")],
        ),
        group(
            "xcode",
            "Xcode Junk",
            "Derived data, device support and simulator caches.",
            &[
                h.join("Library/Developer/Xcode/DerivedData"),
                h.join("Library/Developer/Xcode/iOS DeviceSupport"),
                h.join("Library/Developer/CoreSimulator/Caches"),
            ],
        ),
        group(
            "ios_backup",
            "iOS Device Backups",
            "iPhone and iPad backups stored on this Mac.",
            &[h.join("Library/Application Support/MobileSync/Backup")],
        ),
        group(
            "ai_clutter",
            "AI Clutter",
            "Cache folders that AI tools rebuild on demand. Models and logins stay put.",
            &[
                h.join(".cache/lm-studio"),
                h.join(".cache/lm_studio"),
                h.join("Library/Caches/com.anthropic.claudefordesktop"),
                h.join("Library/Application Support/Claude/Cache"),
                h.join("Library/Application Support/Cursor/Cache"),
                h.join("Library/Application Support/Cursor/CachedData"),
            ],
        ),
    ];

    let mut mail = entries(&h.join("Library/Mail"));
    mail.retain(|p| p.is_dir());
    let mut mail_dirs =
        vec![h.join("Library/Containers/com.apple.mail/Data/Library/Mail Downloads")];
    for m in mail {
        mail_dirs.push(m.join("MailData/Attachments"));
    }
    groups.push(group(
        "mail",
        "Mail Attachments",
        "Attachments downloaded by Mail.",
        &mail_dirs,
    ));

    groups.retain(|g| g.size > 0);
    groups
}

pub fn scan_downloads() -> Group {
    group(
        "downloads",
        "Downloads",
        "Files sitting in your Downloads folder.",
        &[home().join("Downloads")],
    )
}

pub fn scan_trash() -> Group {
    let h = home();
    let mut dirs = vec![h.join(".Trash")];
    for v in entries(Path::new("/Volumes")) {
        for t in entries(&v.join(".Trashes")) {
            if t.is_dir() {
                dirs.push(t);
            }
        }
    }
    group(
        "trash",
        "Trash Bins",
        "Everything you deleted but never emptied.",
        &dirs,
    )
}

pub fn scan_large_old(min_mb: u64, days: u64) -> Group {
    let h = home();
    let mut files = Vec::new();
    walk_files(&h, 5, &mut files);
    let cutoff = now().saturating_sub(days * 86_400);
    let mut items: Vec<Item> = files
        .into_par_iter()
        .filter(|p| {
            let s = p.to_string_lossy();
            !s.contains("/Library/")
                && !s.contains("/.git/")
                && !s.contains("/node_modules/")
                && !s.contains("/.Trash/")
        })
        .filter_map(|p| {
            let md = fs::metadata(&p).ok()?;
            if file_size(&md) < min_mb * 1_000_000 {
                return None;
            }
            let modified = md
                .modified()
                .ok()?
                .duration_since(std::time::UNIX_EPOCH)
                .ok()?
                .as_secs();
            if modified > cutoff {
                return None;
            }
            Some(Item {
                name: p.file_name()?.to_string_lossy().to_string(),
                path: p.to_string_lossy().to_string(),
                size: file_size(&md),
                sub: None,
                age_days: None,
            })
        })
        .collect();
    items.sort_by_key(|i| std::cmp::Reverse(i.size));
    items.truncate(300);
    Group {
        id: "large_old".into(),
        title: "Large & Old Files".into(),
        hint: format!("Bigger than {min_mb} MB, untouched for {days}+ days."),
        size: items.iter().map(|i| i.size).sum(),
        items,
    }
}

pub fn scan_installers() -> Group {
    let h = home();
    let mut files = Vec::new();
    for root in [h.join("Downloads"), h.join("Desktop"), h.join("Documents")] {
        walk_files(&root, 3, &mut files);
    }
    let exts = ["dmg", "pkg", "iso", "zip"];
    let mut items: Vec<Item> = files
        .into_par_iter()
        .filter(|p| {
            p.extension()
                .map(|e| exts.contains(&e.to_string_lossy().to_lowercase().as_str()))
                .unwrap_or(false)
        })
        .filter_map(|p| {
            let size = fs::metadata(&p).ok().map(|m| file_size(&m))?;
            Some(Item {
                name: p.file_name()?.to_string_lossy().to_string(),
                path: p.to_string_lossy().to_string(),
                size,
                sub: None,
                age_days: None,
            })
        })
        .collect();
    items.sort_by_key(|i| std::cmp::Reverse(i.size));
    Group {
        id: "installers".into(),
        title: "Installers".into(),
        hint: "Disk images, packages and archives you already ran once.".into(),
        size: items.iter().map(|i| i.size).sum(),
        items,
    }
}

pub fn scan_duplicates(roots: &[String], emit: &dyn Fn(Value)) -> Vec<Group> {
    let roots: Vec<PathBuf> = if roots.is_empty() {
        let h = home();
        vec![h.join("Downloads"), h.join("Documents"), h.join("Desktop")]
    } else {
        roots.iter().map(PathBuf::from).collect()
    };
    let mut files = Vec::new();
    for r in &roots {
        walk_files(r, 6, &mut files);
    }
    emit(json!({"phase": "index", "found": files.len()}));
    let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    for f in files {
        if let Ok(md) = fs::metadata(&f) {
            let size = file_size(&md);
            if size >= 1_000_000 {
                by_size.entry(size).or_default().push(f);
            }
        }
    }
    let candidates: Vec<PathBuf> = by_size
        .into_values()
        .filter(|v| v.len() > 1)
        .flatten()
        .collect();
    let total = candidates.len();
    let mut buckets: HashMap<String, Vec<PathBuf>> = HashMap::new();
    for (n, f) in candidates.into_iter().enumerate() {
        if n % 25 == 0 {
            emit(json!({"phase": "hash", "done": n, "total": total}));
        }
        if let Ok(bytes) = fs::read(&f) {
            let hash = blake3::hash(&bytes).to_hex().to_string();
            buckets.entry(hash).or_default().push(f);
        }
    }
    let mut groups: Vec<Group> = Vec::new();
    for (hash, paths) in buckets {
        if paths.len() < 2 {
            continue;
        }
        let size = fs::metadata(&paths[0]).map(|m| file_size(&m)).unwrap_or(0);
        groups.push(Group {
            id: format!("dup_{}", &hash[..8]),
            title: paths[0]
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default(),
            hint: format!("{} identical copies", paths.len()),
            size: size * (paths.len() as u64 - 1),
            items: paths
                .into_iter()
                .map(|p| Item {
                    name: p
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default(),
                    path: p.to_string_lossy().to_string(),
                    size,
                    sub: None,
                    age_days: None,
                })
                .collect(),
        });
    }
    groups.sort_by_key(|g| std::cmp::Reverse(g.size));
    groups
}

pub fn space_tree(root: &Path, depth: u32) -> Value {
    fn node(p: &Path, depth: u32) -> Value {
        let md = match fs::symlink_metadata(p) {
            Ok(m) => m,
            Err(_) => {
                return json!({"name": p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), "size": 0})
            }
        };
        if md.file_type().is_symlink() {
            return json!({"name": p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), "size": 0, "path": p.to_string_lossy()});
        }
        if md.is_file() {
            return json!({"name": p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), "size": file_size(&md), "path": p.to_string_lossy()});
        }
        let mut children: Vec<Value> = Vec::new();
        let mut total = 0u64;
        if depth > 0 {
            if let Ok(rd) = fs::read_dir(p) {
                for e in rd.flatten() {
                    let md = match fs::symlink_metadata(e.path()) {
                        Ok(m) => m,
                        Err(_) => continue,
                    };
                    if md.file_type().is_symlink() {
                        continue;
                    }
                    if md.is_dir() || file_size(&md) > 0 {
                        let child = node(&e.path(), depth - 1);
                        total += child["size"].as_u64().unwrap_or(0);
                        children.push(child);
                    }
                }
            }
        }
        // The list is capped for the drawing, so the total has to be summed
        // before the cut or deep folders would look smaller than they are.
        children.sort_by_key(|c| std::cmp::Reverse(c["size"].as_u64().unwrap_or(0)));
        children.truncate(60);
        let size = if children.is_empty() {
            dir_size(p)
        } else {
            total
        };
        json!({
            "name": p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| p.to_string_lossy().to_string()),
            "size": size,
            "path": p.to_string_lossy(),
            "children": children
        })
    }
    node(root, depth)
}

#[derive(Serialize, Clone)]
pub struct App {
    pub name: String,
    pub path: String,
    pub bundle_id: String,
    pub version: String,
    pub size: u64,
    pub last_used: String,
}

pub fn list_apps() -> Vec<App> {
    let mut dirs = vec![PathBuf::from("/Applications")];
    dirs.push(home().join("Applications"));
    let mut paths = Vec::new();
    for d in dirs {
        for p in entries(&d) {
            if p.extension().map(|e| e == "app").unwrap_or(false) {
                paths.push(p);
            }
        }
    }
    let mut apps: Vec<App> = paths
        .par_iter()
        .filter_map(|p| {
            let info = plist(&p.join("Contents/Info.plist"))?;
            let name = info["CFBundleDisplayName"]
                .as_str()
                .or(info["CFBundleName"].as_str())
                .map(String::from)
                .unwrap_or_else(|| {
                    p.file_stem()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_default()
                });
            let bundle_id = info["CFBundleIdentifier"]
                .as_str()
                .unwrap_or("")
                .to_string();
            let version = info["CFBundleShortVersionString"]
                .as_str()
                .unwrap_or("")
                .to_string();
            let (_, du) = run("/usr/bin/du", &["-sk", &p.to_string_lossy()]);
            let size = du
                .split_whitespace()
                .next()
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0)
                * 1024;
            let (_, used) = run(
                "/usr/bin/mdls",
                &["-name", "kMDItemLastUsedDate", &p.to_string_lossy()],
            );
            let used = used
                .split('=')
                .nth(1)
                .map(|v| v.trim())
                .filter(|v| !v.starts_with("(null)") && !v.is_empty())
                .unwrap_or("")
                .to_string();
            Some(App {
                name,
                path: p.to_string_lossy().to_string(),
                bundle_id,
                version,
                size,
                last_used: used,
            })
        })
        .collect();
    apps.sort_by_key(|a| std::cmp::Reverse(a.size));
    apps
}

/// Whether a folder name belongs to this app. System folders are shared with
/// every other vendor, so they only match on the bundle identifier and only at
/// a boundary: an app called Notes must not claim com.vendor.notesbackup.
fn leftover_matches(entry: &str, id: &str, name: &str, system: bool) -> bool {
    if id.is_empty() {
        return !system && name.len() >= 4 && entry.contains(name);
    }
    if entry == id {
        return true;
    }
    if let Some(rest) = entry.strip_prefix(id) {
        if rest.starts_with('.') || rest.starts_with('-') || rest.starts_with('_') {
            return true;
        }
    }
    !system && name.len() >= 4 && entry.contains(name)
}

pub fn app_leftovers(bundle_id: &str, app_name: &str) -> Vec<Item> {
    let h = home();
    let roots = [
        h.join("Library/Application Support"),
        h.join("Library/Caches"),
        h.join("Library/Logs"),
        h.join("Library/Preferences"),
        h.join("Library/Containers"),
        h.join("Library/Group Containers"),
        h.join("Library/Saved Application State"),
        h.join("Library/WebKit"),
        h.join("Library/HTTPStorages"),
        h.join("Library/Cookies"),
        h.join("Library/LaunchAgents"),
        PathBuf::from("/Library/Application Support"),
        PathBuf::from("/Library/Caches"),
        PathBuf::from("/Library/Logs"),
        PathBuf::from("/Library/Preferences"),
        PathBuf::from("/Library/LaunchAgents"),
        PathBuf::from("/Library/LaunchDaemons"),
        PathBuf::from("/Library/PrivilegedHelperTools"),
    ];
    let id = bundle_id.to_lowercase();
    let name = app_name.to_lowercase();
    let mut found = Vec::new();
    for root in roots {
        let system = root.starts_with("/Library");
        for p in entries(&root) {
            let entry = p
                .file_name()
                .map(|n| n.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if leftover_matches(&entry, &id, &name, system) {
                found.push(Item {
                    name: p
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default(),
                    path: p.to_string_lossy().to_string(),
                    size: dir_size(&p),
                    sub: None,
                    age_days: None,
                });
            }
        }
    }
    found.sort_by_key(|f| std::cmp::Reverse(f.size));
    found
}

/// Apps keep running from the trashed bundle and recreate the folders just
/// removed, so close them first: ask politely, then make sure it is gone.
/// An app bundle, not a bare folder and never `/`. The path is used as a
/// process pattern, so a loose value here would signal unrelated processes.
fn app_bundle(path: &Path) -> bool {
    path.is_absolute()
        && path.extension().map(|e| e == "app").unwrap_or(false)
        && path.parent().map(|p| p != Path::new("/")).unwrap_or(false)
        && path.is_dir()
}

/// Anchors the bundle path so pgrep and pkill match it literally. Without this,
/// "Foo (Beta).app" is a regex group and "Foo.app" also matches "Fooxapp".
fn bundle_pattern(app: &Path) -> String {
    let mut pattern = String::from("^");
    for c in app.to_string_lossy().chars() {
        if "\\.^$|?*+()[]{}".contains(c) {
            pattern.push('\\');
        }
        pattern.push(c);
    }
    pattern.push_str("(/|$)");
    pattern
}

fn process_running(pattern: &str) -> bool {
    run("/usr/bin/pgrep", &["-f", pattern]).0
}

/// Apps keep running from the trashed bundle and recreate the folders just
/// removed, so close them first and refuse to delete while one survives.
pub fn quit_app(app_path: &Path, allow_terminate: bool) -> Result<(), String> {
    if !app_bundle(app_path) {
        return Err(format!("not an app bundle: {}", app_path.display()));
    }
    let pattern = bundle_pattern(app_path);
    let id = {
        let (ok, out) = run(
            "/usr/libexec/PlistBuddy",
            &[
                "-c",
                "Print :CFBundleIdentifier",
                &app_path.join("Contents/Info.plist").to_string_lossy(),
            ],
        );
        if ok {
            out.trim().replace('"', "")
        } else {
            String::new()
        }
    };
    if !process_running(&pattern) {
        return Ok(());
    }
    if !id.is_empty() {
        let _ = run(
            "/usr/bin/osascript",
            &["-e", &format!("tell application id \"{id}\" to quit")],
        );
        std::thread::sleep(std::time::Duration::from_millis(600));
    }
    if !process_running(&pattern) {
        return Ok(());
    }
    if allow_terminate {
        let _ = run("/usr/bin/pkill", &["-f", &pattern]);
    }
    for _ in 0..15 {
        if !process_running(&pattern) {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    Err(format!(
        "{} is still running, so nothing was removed",
        app_path.file_stem().unwrap_or_default().to_string_lossy()
    ))
}

pub fn uninstall(app_path: &str, leftovers: &[String], permanent: bool) -> Value {
    uninstall_with(
        &crate::brew::Inventory::discover(),
        app_path,
        leftovers,
        permanent,
    )
}

pub(crate) fn uninstall_with(
    inventory: &crate::brew::Inventory,
    app_path: &str,
    leftovers: &[String],
    permanent: bool,
) -> Value {
    let app = PathBuf::from(app_path);
    let check = || -> Result<(), String> {
        if inventory.owner(&app)?.is_some() {
            return Err("Managed by Homebrew. Preview this cask first.".into());
        }
        if leftovers.iter().map(Path::new).any(|p| {
            !p.starts_with(home().join("Library")) && !p.starts_with("/Library")
                || p.extension().is_some_and(|s| s == "app")
        }) {
            return Err("Invalid related file. Refresh Apps.".into());
        }
        Ok(())
    };
    if let Err(error) = check().and_then(|_| quit_app(&app, true)) {
        return json!({"freed": 0, "errors": [error], "admin": false});
    }
    let mut targets: Vec<PathBuf> = leftovers.iter().map(PathBuf::from).collect();
    targets.push(app);
    let (freed, errors, admin) = delete_admin(&targets, permanent);
    json!({"freed": freed, "errors": errors, "admin": admin})
}

/// Dependency and build folders a project can regenerate. Finding them means
/// walking the home folder, so the walk prunes anything that cannot hold a
/// project and never descends into an artifact it already recorded.
#[derive(Clone, Copy, PartialEq)]
enum DevKind {
    Node,
    Php,
    Go,
    Rust,
    Java,
    Python,
    Bytecode,
    Ruby,
    Pods,
    Elixir,
    Web,
}

impl DevKind {
    fn key(self) -> &'static str {
        match self {
            DevKind::Node => "dev_node",
            DevKind::Php => "dev_php",
            DevKind::Go => "dev_go",
            DevKind::Rust => "dev_rust",
            DevKind::Java => "dev_java",
            DevKind::Python => "dev_py",
            DevKind::Bytecode => "dev_pyc",
            DevKind::Ruby => "dev_ruby",
            DevKind::Pods => "dev_pods",
            DevKind::Elixir => "dev_elixir",
            DevKind::Web => "dev_web",
        }
    }
}

const DEV_GROUPS: [(&str, &str, &str); 11] = [
    (
        "dev_node",
        "JavaScript dependencies",
        "node_modules folders. npm install (or pnpm/yarn) brings each copy back.",
    ),
    (
        "dev_php",
        "PHP dependencies",
        "vendor folders from Composer. composer install restores each one.",
    ),
    (
        "dev_go",
        "Go dependencies",
        "vendor folders. go mod vendor restores them from the module cache.",
    ),
    (
        "dev_rust",
        "Rust build output",
        "target folders. cargo build recreates them from source.",
    ),
    (
        "dev_java",
        "Java build output",
        "target and .gradle folders. Maven or Gradle rebuild them.",
    ),
    (
        "dev_py",
        "Python environments",
        "Virtual envs. Install the project's requirements to recreate one.",
    ),
    (
        "dev_ruby",
        "Ruby dependencies",
        "vendor folders from Bundler. bundle install restores them.",
    ),
    (
        "dev_pods",
        "CocoaPods",
        "Pods folders. pod install restores them from the Podfile.",
    ),
    (
        "dev_elixir",
        "Elixir build output",
        "_build and deps folders. mix deps.get and mix compile restore them.",
    ),
    (
        "dev_web",
        "Front-end build caches",
        "Build output such as .next and .nuxt. Your next build writes it again.",
    ),
    (
        "dev_pyc",
        "Python bytecode",
        "__pycache__ folders. Python writes them again on the next import.",
    ),
];

/// Folders that never contain a project of their own, or that we already handle.
const DEV_SKIP: &[&str] = &[
    "Library",
    "Applications",
    "Movies",
    "Music",
    "Pictures",
    "Public",
    ".Trash",
    ".npm",
    ".cargo",
    ".rustup",
    ".cache",
    ".local",
    ".nvm",
    ".pyenv",
    ".conda",
    ".docker",
    ".ollama",
    ".git",
    ".hg",
    ".svn",
    "node_modules",
    "target",
    "vendor",
    ".venv",
    "venv",
    "__pycache__",
    ".gradle",
    "build",
    "Pods",
    "_build",
    "deps",
];

struct DevHit {
    kind: DevKind,
    dir: PathBuf,
    project: PathBuf,
    age_days: u64,
}

fn has_file(dir: &Path, names: &[&str]) -> bool {
    names.iter().any(|n| dir.join(n).exists())
}

fn dev_kind(name: &str, parent: &Path) -> Option<DevKind> {
    match name {
        "node_modules" => Some(DevKind::Node),
        "vendor" if has_file(parent, &["composer.json"]) => Some(DevKind::Php),
        "vendor" if has_file(parent, &["go.mod"]) => Some(DevKind::Go),
        "vendor" if has_file(parent, &["Gemfile"]) => Some(DevKind::Ruby),
        "target" if has_file(parent, &["Cargo.toml"]) => Some(DevKind::Rust),
        "target" if has_file(parent, &["pom.xml"]) => Some(DevKind::Java),
        ".gradle" | "build"
            if has_file(
                parent,
                &[
                    "build.gradle",
                    "build.gradle.kts",
                    "settings.gradle",
                    "settings.gradle.kts",
                ],
            ) =>
        {
            Some(DevKind::Java)
        }
        "Pods" if has_file(parent, &["Podfile"]) => Some(DevKind::Pods),
        "_build" | "deps" if has_file(parent, &["mix.exs"]) => Some(DevKind::Elixir),
        ".venv" => Some(DevKind::Python),
        "venv"
            if has_file(
                parent,
                &[
                    "pyproject.toml",
                    "requirements.txt",
                    "setup.py",
                    "Pipfile",
                    "uv.lock",
                    "poetry.lock",
                    "environment.yml",
                ],
            ) =>
        {
            Some(DevKind::Python)
        }
        "__pycache__" => Some(DevKind::Bytecode),
        ".next" | ".nuxt" | ".svelte-kit" | ".turbo" | ".parcel-cache" | "bower_components"
            if has_file(parent, &["package.json"]) =>
        {
            Some(DevKind::Web)
        }
        _ => None,
    }
}

fn idle_days(dir: &Path) -> u64 {
    fs::metadata(dir)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| std::time::SystemTime::now().duration_since(t).ok())
        .map(|d| d.as_secs() / 86_400)
        .unwrap_or(0)
}

/// Bytecode sits deep inside a package, so walk up to the folder that marks the
/// project. Bounded, because a stray __pycache__ above a checkout is rare.
fn project_of(dir: &Path) -> PathBuf {
    let mut cur = dir.to_path_buf();
    for _ in 0..4 {
        if has_file(
            &cur,
            &["pyproject.toml", "setup.py", "requirements.txt", "Pipfile"],
        ) {
            return cur;
        }
        match cur.parent() {
            Some(p) if p.parent().is_some() => cur = p.to_path_buf(),
            _ => break,
        }
    }
    dir.to_path_buf()
}

fn tilde(p: &Path, h: &Path) -> String {
    let s = p.to_string_lossy();
    match s.strip_prefix(&*h.to_string_lossy()) {
        Some(rest) => format!("~{rest}"),
        None => s.to_string(),
    }
}

fn walk_dev(h: &Path) -> Vec<DevHit> {
    let mut hits = Vec::new();
    let mut stack = vec![(h.to_path_buf(), 0u32)];
    while let Some((dir, depth)) = stack.pop() {
        let rd = match fs::read_dir(&dir) {
            Ok(r) => r,
            Err(_) => continue,
        };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let ft = match e.file_type() {
                Ok(t) => t,
                Err(_) => continue,
            };
            if !ft.is_dir() || ft.is_symlink() {
                continue;
            }
            if let Some(kind) = dev_kind(&name, &dir) {
                let project = if kind == DevKind::Bytecode {
                    project_of(&dir)
                } else {
                    dir.clone()
                };
                hits.push(DevHit {
                    kind,
                    dir: e.path(),
                    age_days: idle_days(&project),
                    project,
                });
                continue;
            }
            if depth >= 8 || name.starts_with('.') || DEV_SKIP.contains(&name.as_str()) {
                continue;
            }
            // ~/go is the Go toolchain's workspace, not a folder of projects.
            // Its module cache is full of downloaded packages with their own
            // vendor and build folders.
            if depth == 0 && name == "go" {
                continue;
            }
            stack.push((e.path(), depth + 1));
        }
    }
    hits
}

pub fn scan_dev() -> Vec<Group> {
    let h = home();
    let mut items: Vec<(DevKind, Item)> = walk_dev(&h)
        .into_par_iter()
        .filter_map(|hit| {
            let size = dir_size(&hit.dir);
            if size == 0 {
                return None;
            }
            let name = hit
                .project
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "project".into());
            Some((
                hit.kind,
                Item {
                    name,
                    path: hit.dir.to_string_lossy().to_string(),
                    size,
                    sub: Some(tilde(&hit.dir, &h)),
                    age_days: Some(hit.age_days),
                },
            ))
        })
        .collect();
    items.sort_by_key(|i| std::cmp::Reverse(i.1.size));

    let mut buckets: HashMap<&'static str, Vec<Item>> = HashMap::new();
    for (kind, item) in items {
        buckets.entry(kind.key()).or_default().push(item);
    }
    DEV_GROUPS
        .iter()
        .filter_map(|(id, title, hint)| {
            let mut items = buckets.remove(id)?;
            if *id == "dev_pyc" {
                items.truncate(200);
            }
            let size = items.iter().map(|i| i.size).sum();
            Some(Group {
                id: (*id).into(),
                title: (*title).into(),
                hint: (*hint).into(),
                size,
                items,
            })
        })
        .collect()
}

/// The classification rules decide what Tidy offers to delete, so they are
/// tested against throwaway trees rather than the real disk.
#[cfg(test)]
mod tests {
    use super::*;

    struct Sandbox {
        root: PathBuf,
    }

    impl Sandbox {
        fn new(name: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("tidy-scan-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(&root).expect("create sandbox");
            Sandbox { root }
        }

        fn dir(&self, rel: &str) -> PathBuf {
            let path = self.root.join(rel);
            fs::create_dir_all(&path).expect("create dir");
            path
        }

        fn file(&self, rel: &str) -> PathBuf {
            let path = self.root.join(rel);
            fs::create_dir_all(path.parent().unwrap()).expect("create parent");
            fs::write(&path, b"x").expect("write file");
            path
        }
    }

    impl Drop for Sandbox {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn kind(name: &str, parent: &Path) -> Option<&'static str> {
        dev_kind(name, parent).map(|k| k.key())
    }

    #[test]
    fn a_dependency_folder_needs_the_file_that_names_its_tool() {
        let boxed = Sandbox::new("markers");
        boxed.file("php/composer.json");
        boxed.file("go-app/go.mod");
        boxed.file("ruby-app/Gemfile");
        boxed.file("node-app/package.json");
        boxed.file("rust/Cargo.toml");
        boxed.file("java/pom.xml");
        boxed.file("gradle/settings.gradle.kts");
        boxed.file("apple/Podfile");
        boxed.file("elixir/mix.exs");
        boxed.dir("bare");

        assert_eq!(kind("vendor", &boxed.root.join("php")), Some("dev_php"));
        assert_eq!(kind("vendor", &boxed.root.join("go-app")), Some("dev_go"));
        assert_eq!(
            kind("vendor", &boxed.root.join("ruby-app")),
            Some("dev_ruby")
        );
        assert_eq!(kind("vendor", &boxed.root.join("bare")), None);
        assert_eq!(kind("target", &boxed.root.join("rust")), Some("dev_rust"));
        assert_eq!(kind("target", &boxed.root.join("java")), Some("dev_java"));
        assert_eq!(kind("target", &boxed.root.join("bare")), None);
        assert_eq!(
            kind(".gradle", &boxed.root.join("gradle")),
            Some("dev_java")
        );
        assert_eq!(kind("build", &boxed.root.join("bare")), None);
        assert_eq!(kind("Pods", &boxed.root.join("apple")), Some("dev_pods"));
        assert_eq!(kind("Pods", &boxed.root.join("bare")), None);
        assert_eq!(kind("deps", &boxed.root.join("elixir")), Some("dev_elixir"));
        assert_eq!(kind("_build", &boxed.root.join("bare")), None);
        assert_eq!(kind(".next", &boxed.root.join("node-app")), Some("dev_web"));
        assert_eq!(kind(".next", &boxed.root.join("bare")), None);
    }

    #[test]
    fn some_folders_are_artifacts_by_name_alone() {
        let boxed = Sandbox::new("names");
        let plain = boxed.dir("plain");
        assert_eq!(kind("node_modules", &plain), Some("dev_node"));
        assert_eq!(kind(".venv", &plain), Some("dev_py"));
        assert_eq!(kind("__pycache__", &plain), Some("dev_pyc"));
        assert_eq!(kind("venv", &plain), None);
        assert_eq!(kind("src", &plain), None);
        assert_eq!(kind("build", &plain), None);
    }

    #[test]
    fn the_walk_finds_projects_and_prunes_what_cannot_hold_one() {
        let boxed = Sandbox::new("walk");
        boxed.file("work/app/node_modules/left-pad/index.js");
        boxed.file("work/app/src/main.js");
        boxed.file("work/rust-thing/Cargo.toml");
        boxed.file("work/rust-thing/target/debug/tidy");
        boxed.file("work/deep/node_modules/index.js");
        boxed.file("Library/Caches/node_modules/pkg/index.js");
        boxed.file(".hidden/proj/node_modules/pkg/index.js");
        boxed.file("go/pkg/mod/cache/node_modules/index.js");

        let hits = walk_dev(&boxed.root);
        let dirs: Vec<PathBuf> = hits.iter().map(|h| h.dir.clone()).collect();
        let node = boxed.root.join("work/app/node_modules");

        assert!(dirs.contains(&node), "nested project found: {dirs:?}");
        assert!(dirs.contains(&boxed.root.join("work/deep/node_modules")));
        assert!(!dirs
            .iter()
            .any(|d| d.starts_with(boxed.root.join("Library"))));
        assert!(!dirs
            .iter()
            .any(|d| d.starts_with(boxed.root.join(".hidden"))));
        assert!(!dirs.iter().any(|d| d.starts_with(boxed.root.join("go"))));

        let rust = hits
            .iter()
            .find(|h| h.dir.ends_with("target"))
            .expect("rust target");
        assert_eq!(rust.kind.key(), "dev_rust");
        assert_eq!(rust.project, boxed.root.join("work/rust-thing"));
    }

    #[test]
    fn the_walk_does_not_reenter_an_artifact_it_already_found() {
        let boxed = Sandbox::new("nested-artifact");
        boxed.file("proj/node_modules/a/node_modules/b/index.js");

        let hits = walk_dev(&boxed.root);
        assert_eq!(hits.len(), 1, "{:?}", hits[0].dir);
        assert!(hits[0].dir.ends_with("proj/node_modules"));
    }

    #[test]
    fn the_walk_stops_eight_folders_down() {
        let boxed = Sandbox::new("depth");
        boxed.file("a/b/c/d/e/f/g/node_modules/inner/index.js");
        boxed.file("a/b/c/d/e/f/g/h/i/node_modules/inner/index.js");

        let dirs: Vec<PathBuf> = walk_dev(&boxed.root).into_iter().map(|h| h.dir).collect();
        assert_eq!(dirs.len(), 1, "only the shallow one: {dirs:?}");
        assert!(dirs[0].starts_with(boxed.root.join("a/b/c/d/e/f/g")));
    }

    #[test]
    fn python_bytecode_reports_the_project_it_belongs_to() {
        let boxed = Sandbox::new("bytecode");
        boxed.file("work/pyapp/pyproject.toml");
        boxed.file("work/pyapp/pkg/mod/__pycache__/mod.cpython-313.pyc");

        let hits = walk_dev(&boxed.root);
        let hit = hits
            .iter()
            .find(|h| h.dir.ends_with("__pycache__"))
            .expect("bytecode folder");
        assert_eq!(hit.kind.key(), "dev_pyc");
        assert_eq!(hit.project, boxed.root.join("work/pyapp"));
    }

    #[test]
    fn a_project_file_is_found_at_most_four_levels_up() {
        let boxed = Sandbox::new("project-of");
        boxed.file("near/requirements.txt");
        boxed.file("near/a/b/__pycache__/x.pyc");
        boxed.file("far/a/b/c/d/requirements.txt");

        assert_eq!(
            project_of(&boxed.root.join("near/a/b")),
            boxed.root.join("near")
        );
        // Five levels up is out of range, so the folder itself is reported.
        let far = boxed.root.join("far/a/b/c/d");
        assert_eq!(project_of(&far), far);
    }

    #[test]
    fn the_tilde_shorthand_only_touches_home() {
        let boxed = Sandbox::new("tilde");
        assert_eq!(
            tilde(&boxed.root.join("work/app"), &boxed.root),
            "~/work/app"
        );
        assert_eq!(
            tilde(Path::new("/opt/homebrew"), &boxed.root),
            "/opt/homebrew"
        );
    }

    #[test]
    fn every_kind_has_a_group_to_land_in() {
        for k in [
            DevKind::Node,
            DevKind::Php,
            DevKind::Go,
            DevKind::Rust,
            DevKind::Java,
            DevKind::Python,
            DevKind::Bytecode,
            DevKind::Ruby,
            DevKind::Pods,
            DevKind::Elixir,
            DevKind::Web,
        ] {
            assert!(
                DEV_GROUPS.iter().any(|(id, _, _)| *id == k.key()),
                "{} has no group",
                k.key()
            );
        }
    }

    #[test]
    fn a_folder_modified_just_now_is_zero_days_idle() {
        let boxed = Sandbox::new("idle");
        assert_eq!(idle_days(&boxed.dir("fresh")), 0);
    }

    #[test]
    fn a_shared_folder_only_matches_on_the_bundle_identifier() {
        let id = "com.macpaw.cleanmymac5";
        assert!(leftover_matches(id, id, "cleanmymac_5", true));
        assert!(leftover_matches(
            "com.macpaw.cleanmymac5.agent",
            id,
            "cleanmymac_5",
            true
        ));
        assert!(!leftover_matches(
            "com.vendor.notesbackup",
            "com.vendor.notes",
            "notes",
            true
        ));
        assert!(leftover_matches(
            "com.vendor.notesbackup",
            "com.vendor.notes",
            "notes",
            false
        ));
    }

    #[test]
    fn only_a_real_bundle_can_be_closed() {
        let boxed = Sandbox::new("bundle");
        let app = boxed.dir("Example.app");
        assert!(app_bundle(&app));
        assert!(!app_bundle(Path::new("/")));
        assert!(!app_bundle(Path::new("/Applications")));
        assert!(!app_bundle(&boxed.dir("Example")));
    }

    #[test]
    fn the_process_pattern_matches_the_path_literally() {
        let pattern = bundle_pattern(Path::new("/Applications/Foo (Beta).app"));
        assert_eq!(pattern, "^/Applications/Foo \\(Beta\\)\\.app(/|$)");
        assert_ne!(pattern, "/Applications/Foo (Beta).app");
    }
}
