use crate::util::*;
use serde_json::{json, Value};
use std::path::PathBuf;

fn sysctl(name: &str) -> String {
    let (_, out) = run("/usr/sbin/sysctl", &["-n", name]);
    out
}

pub fn stats() -> Value {
    let total_mem = sysctl("hw.memsize").trim().parse::<u64>().unwrap_or(0);
    let (_, vm) = run("/usr/bin/vm_stat", &[]);
    let mut page = 4096u64;
    let mut used_pages = 0u64;
    for line in vm.lines() {
        if let Some(rest) = line.split("page size of").nth(1) {
            page = rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse().ok())
                .unwrap_or(4096);
        }
        for key in [
            "Pages active",
            "Pages wired down",
            "Pages occupied by compressor",
        ] {
            if line.starts_with(key) {
                if let Some(num) = line
                    .split(':')
                    .nth(1)
                    .and_then(|v| v.trim().trim_end_matches('.').parse::<u64>().ok())
                {
                    used_pages += num;
                }
            }
        }
    }
    let mem_used = used_pages * page;

    let ncpu = sysctl("hw.ncpu").trim().parse::<f64>().unwrap_or(1.0);
    let (_, ps) = run("/bin/ps", &["-A", "-o", "%cpu="]);
    let cpu: f64 = ps
        .lines()
        .filter_map(|l| l.trim().parse::<f64>().ok())
        .sum::<f64>()
        / (100.0 * ncpu);

    let (_, procs) = run("/bin/ps", &["-A", "-o", "pcpu=,pmem=,comm=", "-r"]);
    let top: Vec<Value> = procs
        .lines()
        .take(8)
        .filter_map(|l| {
            let parts: Vec<&str> = l.split_whitespace().collect();
            let cpu = parts.first()?.parse::<f64>().ok()?;
            let mem = parts.get(1)?.parse::<f64>().ok()?;
            let name = parts.get(2..)?.join(" ");
            let tail = name.rsplit('/').next().unwrap_or("").to_string();
            Some(json!({"cpu": cpu, "mem": mem, "name": tail}))
        })
        .collect();

    let (_, df) = run("/bin/df", &["-k", "/"]);
    let mut disk_total = 0u64;
    let mut disk_free = 0u64;
    if let Some(line) = df.lines().nth(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() >= 4 {
            disk_total = cols[1].parse::<u64>().unwrap_or(0) * 1024;
            disk_free = cols[3].parse::<u64>().unwrap_or(0) * 1024;
        }
    }

    let (_, batt) = run("/usr/bin/pmset", &["-g", "batt"]);
    let mut battery = json!(null);
    if let Some(pct) = batt
        .split('%')
        .next()
        .and_then(|s| s.split_whitespace().last())
        .and_then(|v| v.parse::<u8>().ok())
    {
        battery = json!({
            "percent": pct,
            "charging": batt.contains("AC Power") || (batt.contains("; charging") && !batt.contains("discharging")),
            "time": batt.split(';').map(str::trim).find(|s| s.contains("remaining")).and_then(|s| s.split_whitespace().next()).unwrap_or("")
        });
    }

    let load = sysctl("vm.loadavg")
        .trim()
        .trim_matches(|c| c == '{' || c == '}')
        .split_whitespace()
        .next()
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(0.0);

    let os = run("/usr/bin/sw_vers", &["-productVersion"]).1;
    let chip = sysctl("machdep.cpu.brand_string");
    let model = sysctl("hw.model");

    json!({
        "cpu": (cpu * 100.0).min(100.0).round(),
        "mem": {"used": mem_used, "total": total_mem},
        "disk": {"free": disk_free, "total": disk_total},
        "processes": top,
        "battery": battery,
        "load": load,
        "os": os,
        "chip": chip,
        "model": model,
        "hostname": run("/bin/hostname", &[]).1
    })
}

pub fn tasks() -> Value {
    json!([
        {"id": "dns", "title": "Flush DNS Cache", "desc": "Clear the resolver cache after network changes.", "admin": true},
        {"id": "ram", "title": "Free Up RAM", "desc": "Release inactive memory back to the system.", "admin": true},
        {"id": "snapshots", "title": "Thin Time Machine Snapshots", "desc": "Shrink local snapshots without touching backups.", "admin": true},
        {"id": "spotlight", "title": "Reindex Spotlight", "desc": "Rebuild the search index. Runs in the background.", "admin": true},
        {"id": "verify", "title": "Verify Startup Disk", "desc": "Read-only check of the APFS volume.", "admin": false},
        {"id": "mail", "title": "Speed Up Mail", "desc": "Vacuum the Mail index. Quit Mail first.", "admin": false}
    ])
}

fn admin(script: &str) -> (bool, String) {
    let escaped = script.replace('\\', "\\\\").replace('"', "\\\"");
    let applescript = format!("do shell script \"{escaped}\" with administrator privileges");
    run("/usr/bin/osascript", &["-e", &applescript])
}

fn privileged(script: &str) -> (bool, String) {
    let (ok, out) = run("/bin/sh", &["-c", script]);
    if ok {
        return (true, out);
    }
    admin(script)
}

pub fn run_task(id: &str) -> Value {
    let h = home();
    let (ok, message) = match id {
        "dns" => crate::helper::call_ready(&["dns"]),
        "ram" => crate::helper::call_ready(&["purge"]),
        "snapshots" => crate::helper::call_ready(&["snapshots"]),
        "spotlight" => crate::helper::call_ready(&["spotlight"]),
        "verify" => run("/usr/sbin/diskutil", &["verifyVolume", "/"]),
        "mail" => {
            let mut ok = true;
            let mut out = String::new();
            let mail_root = h.join("Library/Mail");
            for v in entries(&mail_root) {
                let db = v.join("MailData/Envelope Index");
                if db.exists() {
                    let (o, m) = run("/usr/bin/sqlite3", &[&db.to_string_lossy(), "VACUUM;"]);
                    ok = ok && o;
                    out.push_str(&m);
                }
            }
            (
                ok,
                if out.is_empty() {
                    "No Mail index found".into()
                } else {
                    out
                },
            )
        }
        _ => (false, "Unknown task".into()),
    };
    json!({"ok": ok, "message": message})
}

pub fn login_items() -> Vec<Value> {
    let (ok, out) = run(
        "/usr/bin/osascript",
        &[
            "-e",
            "tell application \"System Events\" to get the name of every login item",
        ],
    );
    if !ok {
        return vec![];
    }
    out.split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(|name| json!({"name": name, "kind": "login"}))
        .collect()
}

pub fn remove_login_item(name: &str) -> Value {
    if !login_items()
        .iter()
        .any(|i| i["name"].as_str() == Some(name))
    {
        return json!({"ok": false, "message": format!("{name} is not a login item")});
    }
    let script = format!("tell application \"System Events\" to delete login item \"{name}\"");
    let (ok, out) = run("/usr/bin/osascript", &["-e", &script]);
    json!({"ok": ok, "message": out})
}

pub fn background_items() -> Vec<Value> {
    let mut items = Vec::new();
    for dir in [
        home().join("Library/LaunchAgents"),
        PathBuf::from("/Library/LaunchAgents"),
        PathBuf::from("/Library/LaunchDaemons"),
    ] {
        for p in entries(&dir) {
            if p.extension().map(|e| e == "plist").unwrap_or(false) {
                let info = plist(&p).unwrap_or(Value::Null);
                items.push(json!({
                    "name": info["Label"].as_str().map(String::from).unwrap_or_else(|| p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()),
                    "path": p.to_string_lossy(),
                    "program": info["Program"].as_str().or_else(|| info["ProgramArguments"].as_array().and_then(|a| a.first()).and_then(|v| v.as_str())).unwrap_or("").to_string(),
                    "kind": if dir.starts_with("/Library/LaunchDaemons") { "daemon" } else { "agent" }
                }));
            }
        }
    }
    items
}

pub fn remove_background_item(path: &str) -> Value {
    let info = plist(std::path::Path::new(path)).unwrap_or(Value::Null);
    if let Some(label) = info["Label"].as_str() {
        let _ = run("/bin/launchctl", &["remove", label]);
    }
    let (_, errors) = delete(&[PathBuf::from(path)], false);
    json!({"ok": errors.is_empty(), "message": errors.join(", ")})
}

pub fn snapshots() -> Vec<Value> {
    let (ok, out) = run("/usr/bin/tmutil", &["listlocalsnapshots", "/"]);
    if !ok {
        return vec![];
    }
    out.lines()
        .filter(|l| l.contains("com.apple.TimeMachine"))
        .map(|l| {
            let name = l.trim().trim_end_matches('.').to_string();
            json!({"name": name, "kind": "snapshot"})
        })
        .collect()
}

pub fn remove_snapshot(name: &str) -> Value {
    let date = name.rsplit('.').next().unwrap_or(name);
    let (ok, out) = privileged(&format!("tmutil deletelocalsnapshots {date}"));
    json!({"ok": ok, "message": out})
}
