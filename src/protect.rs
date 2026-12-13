use crate::util::*;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

const ADWARE: &[&str] = &[
    "genieo",
    "vsearch",
    "searchprotect",
    "mackeeper",
    "pirrit",
    "bundlore",
    "shlayer",
    "installmac",
    "advanced-mac-cleaner",
    "mac-clean-pro",
    "webhelper",
    "adware",
];

fn launch_dirs() -> Vec<PathBuf> {
    let h = home();
    vec![
        h.join("Library/LaunchAgents"),
        PathBuf::from("/Library/LaunchAgents"),
        PathBuf::from("/Library/LaunchDaemons"),
    ]
}

fn suspicious_program(path: &str) -> Option<String> {
    let p = Path::new(path);
    if !p.exists() {
        return Some("points to a missing file".into());
    }
    let trusted = [
        "/Applications/",
        "/System/",
        "/Library/",
        "/usr/",
        "/bin/",
        "/sbin/",
        "/opt/homebrew/",
    ];
    let s = path;
    let outside = !trusted.iter().any(|t| s.starts_with(t));
    if outside && is_macho(p) {
        let (ok, _) = run("/usr/bin/codesign", &["-v", s]);
        if !ok {
            return Some("unsigned executable outside standard locations".into());
        }
    }
    if outside && s.contains("/.") {
        return Some("hidden executable".into());
    }
    None
}

pub fn scan_malware() -> Value {
    let mut findings = Vec::new();
    let mut scanned = 0u32;

    for dir in launch_dirs() {
        for p in entries(&dir) {
            if p.extension().map(|e| e == "plist").unwrap_or(false) {
                scanned += 1;
                let label = p
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                let info = plist(&p).unwrap_or(Value::Null);
                let program = info["Program"].as_str().map(String::from).or_else(|| {
                    info["ProgramArguments"]
                        .as_array()
                        .and_then(|a| a.first())
                        .and_then(|v| v.as_str())
                        .map(String::from)
                });
                let mut reasons = Vec::new();
                if ADWARE.iter().any(|a| {
                    label.contains(a) || program.as_deref().unwrap_or("").to_lowercase().contains(a)
                }) {
                    reasons.push("matches known adware naming".to_string());
                }
                if let Some(prog) = &program {
                    if let Some(r) = suspicious_program(prog) {
                        reasons.push(r);
                    }
                }
                if info["RunAtLoad"].as_bool().unwrap_or(false)
                    && info["KeepAlive"].as_bool().unwrap_or(false)
                    && program
                        .as_deref()
                        .map(|p| p.contains("/tmp/"))
                        .unwrap_or(false)
                {
                    reasons.push("persists a binary from /tmp".into());
                }
                if !reasons.is_empty() {
                    findings.push(json!({
                        "name": p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
                        "path": p.to_string_lossy(),
                        "kind": "Launch item",
                        "severity": "high",
                        "detail": reasons.join("; ")
                    }));
                }
            }
        }
    }

    let h = home();
    for dir in [h.join("Downloads"), PathBuf::from("/tmp")] {
        for p in entries(&dir) {
            let md = match fs::metadata(&p) {
                Ok(m) => m,
                Err(_) => continue,
            };
            if !md.is_file() || md.len() > 200_000_000 {
                continue;
            }
            if !is_macho(&p) {
                continue;
            }
            scanned += 1;
            let s = p.to_string_lossy().to_string();
            let (ok, _) = run("/usr/bin/codesign", &["-v", &s]);
            if !ok {
                findings.push(json!({
                    "name": p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
                    "path": s,
                    "kind": "Unsigned executable",
                    "severity": "medium",
                    "detail": "Executable in a download or temp folder without a valid signature."
                }));
            }
        }
    }

    for p in entries(&PathBuf::from("/Library/LaunchDaemons")) {
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if ADWARE.iter().any(|a| name.contains(a)) {
            findings.push(json!({
                "name": name, "path": p.to_string_lossy(), "kind": "Launch daemon",
                "severity": "high", "detail": "Known adware identifier."
            }));
        }
    }

    json!({"findings": findings, "scanned": scanned})
}

fn sql(db: &Path, query: &str) -> Option<i64> {
    if !db.exists() {
        return None;
    }
    let (ok, out) = run(
        "/usr/bin/sqlite3",
        &["-readonly", &db.to_string_lossy(), query],
    );
    if ok {
        out.trim().parse::<i64>().ok()
    } else {
        None
    }
}

fn sql_exec(db: &Path, query: &str) -> Result<(), String> {
    let (ok, out) = run("/usr/bin/sqlite3", &[&db.to_string_lossy(), query]);
    if ok {
        Ok(())
    } else {
        Err(if out.is_empty() {
            "database is locked".into()
        } else {
            out
        })
    }
}

fn browser_item(title: &str, db: &Path, query: &str, category: &str) -> Value {
    let count = sql(db, query);
    json!({
        "title": title,
        "category": category,
        "path": db.to_string_lossy(),
        "count": count.unwrap_or(0),
        "detail": count.map(|c| format!("{c} entries")).unwrap_or_else(|| "locked or missing".into()),
        "available": count.is_some(),
        "removable": count.unwrap_or(0) > 0
    })
}

fn size_label(bytes: u64) -> String {
    match bytes {
        b if b >= 1_000_000_000 => format!("{:.1} GB on disk", b as f64 / 1e9),
        b if b >= 1_000_000 => format!("{:.1} MB on disk", b as f64 / 1e6),
        b if b >= 1000 => format!("{} KB on disk", b / 1000),
        _ => format!("{bytes} bytes"),
    }
}

/// A trace that is one file rather than a table: report it by size.
fn file_item(title: &str, path: &Path, category: &str) -> Value {
    let len = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let exists = path.exists();
    json!({
        "title": title,
        "category": category,
        "path": path.to_string_lossy(),
        "count": if exists { 1 } else { 0 },
        "detail": if exists { size_label(len) } else { "missing".to_string() },
        "available": exists,
        "removable": exists
    })
}

/// Chrome and Firefox keep one database per profile. Summing them keeps the
/// list readable: one row per kind of trace, however many profiles exist.
fn merged_browser_items(profiles: &[PathBuf], kinds: &[(&str, &str, &str, &str)]) -> Vec<Value> {
    let mut out = Vec::new();
    for (title, name, query, cat) in kinds {
        let mut total = 0i64;
        let mut seen = 0usize;
        let mut sample = String::new();
        for p in profiles {
            let db = p.join(name);
            if let Some(n) = sql(&db, query) {
                total += n;
                seen += 1;
                if sample.is_empty() {
                    sample = db.to_string_lossy().to_string();
                }
            }
        }
        if seen == 0 {
            continue;
        }
        let detail = if seen > 1 {
            format!("{total} entries across {seen} profiles")
        } else {
            format!("{total} entries")
        };
        out.push(json!({
            "title": title,
            "category": cat,
            "path": sample,
            "count": total,
            "detail": detail,
            "available": true,
            "removable": total > 0
        }));
    }
    out
}

pub fn scan_privacy() -> Value {
    let h = home();
    let mut browsers = Vec::new();

    let safari_dir = h.join("Library/Safari");
    browsers.push(json!({
        "id": "safari", "name": "Safari", "items": [
            browser_item("Browsing history", &safari_dir.join("History.db"), "SELECT count(*) FROM history_visits;", "history"),
            file_item("Downloads history", &safari_dir.join("Downloads.plist"), "downloads"),
            file_item("Cookies", &h.join("Library/Containers/com.apple.Safari/Data/Library/Cookies/Cookies.binarycookies"), "cookies"),
        ]
    }));

    let chrome_root = h.join("Library/Application Support/Google/Chrome");
    let mut profiles = vec![chrome_root.join("Default")];
    for e in entries(&chrome_root) {
        if e.file_name()
            .map(|n| n.to_string_lossy().starts_with("Profile "))
            .unwrap_or(false)
        {
            profiles.push(e);
        }
    }
    let chrome_items = merged_browser_items(
        &profiles,
        &[
            (
                "Browsing history",
                "History",
                "SELECT count(*) FROM urls;",
                "history",
            ),
            (
                "Cookies",
                "Cookies",
                "SELECT count(*) FROM cookies;",
                "cookies",
            ),
            (
                "Saved passwords",
                "Login Data",
                "SELECT count(*) FROM logins;",
                "passwords",
            ),
            (
                "Autofill",
                "Web Data",
                "SELECT count(*) FROM autofill;",
                "autofill",
            ),
        ],
    );
    browsers.push(json!({"id": "chrome", "name": "Google Chrome", "items": chrome_items}));

    let ff_root = h.join("Library/Application Support/Firefox/Profiles");
    let ff_items = merged_browser_items(
        &entries(&ff_root),
        &[
            (
                "Browsing history",
                "places.sqlite",
                "SELECT count(*) FROM moz_places;",
                "history",
            ),
            (
                "Cookies",
                "cookies.sqlite",
                "SELECT count(*) FROM moz_cookies;",
                "cookies",
            ),
        ],
    );
    if !ff_items.is_empty() {
        browsers.push(json!({"id": "firefox", "name": "Firefox", "items": ff_items}));
    }

    let recent = h.join("Library/Preferences/com.apple.recentitems.plist");
    if recent.exists() {
        browsers.push(json!({"id": "system", "name": "Recent items", "items": [{
            "title": "Recent documents and servers", "category": "recent", "path": recent.to_string_lossy(),
            "count": 1, "available": true, "removable": true
        }]}));
    }

    json!({"browsers": browsers})
}

pub fn clear_privacy(browser: &str, category: &str) -> Value {
    let h = home();
    let mut errors = Vec::new();
    let mut cleared = 0u32;
    let mut targets: Vec<(PathBuf, &str)> = Vec::new();

    if browser == "safari" {
        let history = h.join("Library/Safari/History.db");
        match category {
            "history" => {
                if sql_exec(&history, "DELETE FROM history_visits; DELETE FROM history_items;").is_ok() {
                    cleared += 1;
                } else {
                    errors.push("Safari history needs Full Disk Access".into());
                }
            }
            "cookies" => targets.push((h.join("Library/Containers/com.apple.Safari/Data/Library/Cookies/Cookies.binarycookies"), "file")),
            _ => {}
        }
    } else if browser == "chrome" {
        let root = h.join("Library/Application Support/Google/Chrome");
        let mut profiles = vec![root.join("Default")];
        for e in entries(&root) {
            if e.file_name()
                .map(|n| n.to_string_lossy().starts_with("Profile "))
                .unwrap_or(false)
            {
                profiles.push(e);
            }
        }
        for p in profiles {
            match category {
                "history" => {
                    match sql_exec(&p.join("History"), "DELETE FROM visits; DELETE FROM urls;") {
                        Ok(_) => cleared += 1,
                        Err(e) => errors.push(format!("Chrome history: {e}")),
                    }
                }
                "cookies" => match sql_exec(&p.join("Cookies"), "DELETE FROM cookies;") {
                    Ok(_) => cleared += 1,
                    Err(e) => errors.push(format!("Chrome cookies: {e}")),
                },
                "passwords" => targets.push((p.join("Login Data"), "file")),
                "autofill" => match sql_exec(&p.join("Web Data"), "DELETE FROM autofill;") {
                    Ok(_) => cleared += 1,
                    Err(e) => errors.push(format!("Chrome autofill: {e}")),
                },
                _ => {}
            }
        }
    } else if browser == "firefox" {
        for p in entries(&h.join("Library/Application Support/Firefox/Profiles")) {
            match category {
                "history" => match sql_exec(
                    &p.join("places.sqlite"),
                    "DELETE FROM moz_historyvisits; DELETE FROM moz_places;",
                ) {
                    Ok(_) => cleared += 1,
                    Err(e) => errors.push(format!("Firefox history: {e}")),
                },
                "cookies" => {
                    match sql_exec(&p.join("cookies.sqlite"), "DELETE FROM moz_cookies;") {
                        Ok(_) => cleared += 1,
                        Err(e) => errors.push(format!("Firefox cookies: {e}")),
                    }
                }
                _ => {}
            }
        }
    } else if browser == "system" && category == "recent" {
        targets.push((
            h.join("Library/Preferences/com.apple.recentitems.plist"),
            "file",
        ));
    }

    for (path, _) in targets {
        let (_, errs) = delete(&[path], false);
        if errs.is_empty() {
            cleared += 1;
        } else {
            errors.extend(errs);
        }
    }

    json!({"cleared": cleared, "errors": errors})
}
