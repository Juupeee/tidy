use crate::perf;
use crate::protect;
use crate::scan;
use crate::util::*;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

pub type Emit<'a> = &'a dyn Fn(Value);

const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn settings() -> Value {
    let path = support_dir().join("settings.json");
    let mut value: Value = fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(json!({}));
    if value["permanent_delete"].is_null() {
        value["permanent_delete"] = json!(false);
    }
    if value["system_cleanup"].is_null() {
        value["system_cleanup"] = json!(false);
    }
    if value["check_updates"].is_null() {
        value["check_updates"] = json!(false);
    }
    value
}

fn save_settings(value: &Value) -> Result<(), String> {
    let path = support_dir().join("settings.json");
    fs::write(
        path,
        serde_json::to_string_pretty(value).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}

fn log_cleanup(freed: u64, count: usize) {
    log_event(json!({"at": now(), "freed": freed, "items": count}));
}

pub fn log_brew(key: &Value, result: &Value) {
    log_event(
        json!({"at":now(),"brew":key,"removed":result["removed"],"items":result["cleaned"],"partial":result["errors"]!=json!([]),"freed":0}),
    );
}

fn log_event(event: Value) {
    let line = event.to_string();
    let path = support_dir().join("history.jsonl");
    let mut existing = fs::read_to_string(&path).unwrap_or_default();
    existing.push_str(&line);
    existing.push('\n');
    let _ = fs::write(path, existing);
}

fn history() -> Vec<Value> {
    let path = support_dir().join("history.jsonl");
    let text = fs::read_to_string(path).unwrap_or_default();
    let mut lines: Vec<Value> = text
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    lines.reverse();
    lines.truncate(25);
    lines
}

fn full_disk_access() -> bool {
    let h = home();
    let files = ["Library/Safari/History.db", "Library/Messages/chat.db"];
    let dirs = ["Library/Mail", "Library/Containers/com.apple.mail/Data"];
    files.iter().any(|p| fs::File::open(h.join(p)).is_ok())
        || dirs.iter().any(|p| {
            fs::read_dir(h.join(p))
                .map(|mut d| d.next().is_some())
                .unwrap_or(false)
        })
}

pub fn boot() -> Value {
    json!({
        "version": VERSION,
        "stats": perf::stats(),
        "settings": settings(),
        "history": history(),
        "fullDiskAccess": full_disk_access(),
        "adminHelper": crate::helper::installed(),
        "home": home().to_string_lossy()
    })
}

pub fn dispatch(cmd: &str, args: &Value, emit: Emit) -> Result<Value, String> {
    match cmd {
        "boot" => Ok(boot()),
        "stats" => Ok(perf::stats()),
        "update" => Ok(crate::update::check()),
        "settings" => {
            if args["action"].as_str() == Some("set") {
                save_settings(&args["value"])?;
            }
            Ok(settings())
        }
        "scan" => {
            let kind = args["kind"].as_str().unwrap_or("junk");
            let result = match kind {
                "junk" => {
                    let mut groups = scan::scan_junk();
                    if !settings()["system_cleanup"].as_bool().unwrap_or(false) {
                        groups.retain(|g| g.id != "system_cache" && g.id != "system_logs");
                    }
                    json!({"groups": groups})
                }
                "trash" => json!({"groups": [scan::scan_trash()]}),
                "downloads" => json!({"groups": [scan::scan_downloads()]}),
                "installers" => json!({"groups": [scan::scan_installers()]}),
                "dev" => json!({"groups": scan::scan_dev()}),
                "large" => json!({"groups": [scan::scan_large_old(
                    args["min_mb"].as_u64().unwrap_or(200),
                    args["days"].as_u64().unwrap_or(180)
                )]}),
                "dups" => {
                    let roots: Vec<String> = args["roots"]
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(|v| v.as_str().map(String::from))
                                .collect()
                        })
                        .unwrap_or_default();
                    json!({"groups": scan::scan_duplicates(&roots, emit)})
                }
                "malware" => protect::scan_malware(),
                "privacy" => protect::scan_privacy(),
                "perf" => json!({
                    "tasks": perf::tasks(),
                    "login": perf::login_items(),
                    "agents": perf::background_items(),
                    "snapshots": perf::snapshots()
                }),
                "apps" => crate::brew::Inventory::discover().listing(args["icons"] == true),
                "smart" => {
                    let groups = scan::scan_junk();
                    let total: u64 = groups.iter().map(|g| g.size).sum();
                    let trash = scan::scan_trash();
                    let large = scan::scan_large_old(200, 180);
                    json!({
                        "junk": total + trash.size,
                        "large": large.size,
                        "groups": groups,
                        "trash": trash,
                        "tasks": perf::tasks(),
                        "threats": protect::scan_malware()["findings"]
                    })
                }
                other => return Err(format!("unknown scan: {other}")),
            };
            Ok(result)
        }
        "delete" => {
            let paths: Vec<PathBuf> = args["paths"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(PathBuf::from))
                        .collect()
                })
                .unwrap_or_default();
            let permanent = args["permanent"].as_bool().unwrap_or(false);
            let allow_admin = args["allow_admin"].as_bool().unwrap_or(false);
            let (freed, errors, admin) = if allow_admin {
                delete_admin(&paths, permanent)
            } else {
                let (f, e) = delete(&paths, permanent);
                (f, e, false)
            };
            log_cleanup(freed, paths.len());
            Ok(json!({"freed": freed, "errors": errors, "admin": admin}))
        }
        "shred" => {
            let paths: Vec<PathBuf> = args["paths"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(PathBuf::from))
                        .collect()
                })
                .unwrap_or_default();
            let passes = args["passes"].as_u64().unwrap_or(1).clamp(1, 7);
            let mut errors = Vec::new();
            let count = paths.len();
            let mut freed = 0u64;
            for path in paths {
                if !safe_target(&path) {
                    errors.push(format!("refused: {}", path.display()));
                    continue;
                }
                let size = dir_size(&path);
                if let Ok(bytes) = fs::read(&path) {
                    for _ in 0..passes {
                        let _ = fs::write(&path, vec![0u8; bytes.len()]);
                    }
                }
                match fs::remove_file(&path) {
                    Ok(_) => freed += size,
                    Err(e) => errors.push(format!("{}: {e}", path.display())),
                }
            }
            log_cleanup(freed, count);
            Ok(json!({"freed": freed, "errors": errors}))
        }
        "leftovers" => Ok(json!({
            "items": scan::app_leftovers(
                args["bundle_id"].as_str().unwrap_or(""),
                args["app_name"].as_str().unwrap_or("")
            )
        })),
        "brew_preview" => {
            let key =
                serde_json::from_value(args["key"].clone()).map_err(|_| "Invalid package.")?;
            crate::brew::Inventory::discover().preview(&key)
        }
        "brew_uninstall" => {
            let paths: Vec<String> = serde_json::from_value(args["selected"].clone())
                .map_err(|_| "Invalid selection.")?;
            if args["permanent"] != settings()["permanent_delete"] {
                return Err("Deletion settings changed. Preview again.".into());
            }
            crate::brew::remove(
                &args["plan"],
                &paths,
                args["permanent"].as_bool().unwrap_or(false),
            )
        }
        "history" => Ok(json!(history())),
        "uninstall" => {
            let leftovers: Vec<String> = args["leftovers"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();
            Ok(scan::uninstall(
                args["app_path"].as_str().unwrap_or(""),
                &leftovers,
                args["permanent"].as_bool().unwrap_or(false),
            ))
        }
        "privacy_clear" => Ok(protect::clear_privacy(
            args["browser"].as_str().unwrap_or(""),
            args["category"].as_str().unwrap_or(""),
        )),
        "maint" => Ok(perf::run_task(args["task"].as_str().unwrap_or(""))),
        "login_remove" => Ok(perf::remove_login_item(args["name"].as_str().unwrap_or(""))),
        "background_remove" => Ok(perf::remove_background_item(
            args["path"].as_str().unwrap_or(""),
        )),
        "snapshot_remove" => Ok(perf::remove_snapshot(args["name"].as_str().unwrap_or(""))),
        "space" => {
            let path = args["path"]
                .as_str()
                .map(String::from)
                .unwrap_or_else(|| home().to_string_lossy().to_string());
            Ok(json!({"tree": scan::space_tree(std::path::Path::new(&path), 5)}))
        }
        "reveal" => {
            let path = args["path"].as_str().unwrap_or("");
            let (_, out) = run("/usr/bin/open", &["-R", path]);
            Ok(json!({"ok": out.is_empty(), "message": out}))
        }
        "helper" => {
            match args["action"].as_str().unwrap_or("status") {
                "setup" => crate::helper::setup()?,
                "remove" => crate::helper::remove()?,
                _ => {}
            }
            Ok(json!({"installed": crate::helper::installed()}))
        }
        "pick" => {
            let folder = args["kind"].as_str() == Some("folder");
            let script = if folder {
                "POSIX path of (choose folder with prompt \"Choose a folder to shred\")".to_string()
            } else {
                "set out to \"\"\n\
                 repeat with f in (choose file with prompt \"Choose files to shred\" with multiple selections allowed)\n\
                 set out to out & (POSIX path of f) & linefeed\n\
                 end repeat\n\
                 return out"
                    .to_string()
            };
            let (ok, out) = run("/usr/bin/osascript", &["-e", &script]);
            let paths: Vec<String> = if ok {
                out.lines()
                    .map(str::trim_end)
                    .filter(|l| !l.is_empty())
                    .map(String::from)
                    .collect()
            } else {
                Vec::new()
            };
            Ok(json!({"paths": paths, "cancelled": !ok}))
        }
        "open-url" => {
            let url = args["url"].as_str().unwrap_or("");
            let (_, out) = run("/usr/bin/open", &[url]);
            Ok(json!({"ok": out.is_empty(), "message": out}))
        }
        other => Err(format!("unknown command: {other}")),
    }
}
