//! A terminal front end for the same scanners the window uses.
//!
//! `tidy scan junk` prints what the app would show; `tidy clean` keeps its hands
//! off until you add `--yes`, so a typo never deletes half a home folder.

use crate::{api, brew, helper, scan, util};
use std::path::PathBuf;

pub const HELP: &str = "\
tidy scans a Mac and deletes only what you point it at.

  tidy scan [kind]      what can be reclaimed (junk, dev, large, dups,
                        installers, apps). Default: junk.
        --json          machine-readable output for every kind
        --all           list every item, not the first 20 per group
        --min-mb N      large files must be at least N MB (default 200)
        --days N        ...and untouched for N days (default 180)

  tidy clean PATH...    show the size, then delete with --yes
        --permanent     skip the Trash
        --yes           actually do it

  tidy uninstall NAME   close an app, then remove it and its leftovers
  tidy uninstall --cask TOKEN     preview one Homebrew cask
  tidy uninstall --formula TOKEN  preview one Homebrew formula
        --leftovers     also remove listed user files for a cask
        --permanent     skip the Trash
        --yes           actually do it

  tidy update           check GitHub for a newer release and print its notes
        --json          machine-readable output

  tidy helper           is the one-time admin helper installed?
  tidy helper setup     install it (asks for your password once)
  tidy helper remove    remove the helper and its sudoers rule

  tidy version          print the version
  tidy help             this text

Paths are checked against the same allowlist as the window. Anything outside a
home folder, /Library/Caches, /Library/Logs, the temp folders, a volume's
.Trashes or an /Applications bundle is refused.";

pub fn run(argv: &[String]) -> Option<i32> {
    let cmd = argv.first()?.as_str();
    let rest = &argv[1..];
    match cmd {
        "help" | "--help" | "-h" => {
            println!("{HELP}");
            Some(0)
        }
        "version" | "--version" | "-V" => {
            println!("tidy {} ({})", env!("CARGO_PKG_VERSION"), ARCH);
            Some(0)
        }
        "scan" => Some(scan_cmd(rest)),
        "clean" => Some(clean_cmd(rest)),
        "uninstall" => Some(uninstall_cmd(rest)),
        "update" => Some(update_cmd(rest)),
        "helper" => Some(helper_cmd(rest)),
        _ => None,
    }
}

#[cfg(target_arch = "aarch64")]
const ARCH: &str = "arm64";
#[cfg(not(target_arch = "aarch64"))]
const ARCH: &str = "x86_64";

fn flag(args: &[String], name: &str) -> bool {
    args.iter().any(|a| a == name)
}

fn value(args: &[String], name: &str) -> Option<u64> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
}

fn human(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut size = bytes as f64;
    let mut unit = 0;
    while size >= 1000.0 && unit < UNITS.len() - 1 {
        size /= 1000.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else if size >= 10.0 {
        format!("{size:.0} {}", UNITS[unit])
    } else {
        format!("{size:.1} {}", UNITS[unit])
    }
}

fn short(path: &str) -> String {
    let home = util::home().to_string_lossy().to_string();
    match path.strip_prefix(&home) {
        Some(rest) => format!("~{rest}"),
        None => path.to_string(),
    }
}

fn print_groups(groups: &[scan::Group], show_all: bool) {
    let total: u64 = groups.iter().map(|g| g.size).sum();
    println!("\n{} reclaimable\n", human(total));
    for group in groups {
        if group.items.is_empty() {
            continue;
        }
        println!(
            "{}  {}  ({} items)",
            group.title,
            human(group.size),
            group.items.len()
        );
        let shown = if show_all { group.items.len() } else { 20 };
        for item in group.items.iter().take(shown) {
            let shown_path = short(&item.path);
            let leaf = item.path.rsplit('/').next().unwrap_or("");
            let mut note = String::new();
            if item.name != leaf {
                note.push_str(&item.name);
            }
            if let Some(days) = item.age_days {
                if !note.is_empty() {
                    note.push_str(" · ");
                }
                note.push_str(&format!("idle {days}d"));
            }
            println!("  {:>9}  {:<44}{}", human(item.size), shown_path, note);
        }
        if group.items.len() > shown {
            println!("  ... and {} more, use --all", group.items.len() - shown);
        }
        println!();
    }
}

fn positionals(args: &[String]) -> Vec<&str> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if arg == "--min-mb" || arg == "--days" {
            i += 2;
            continue;
        }
        if !arg.starts_with('-') {
            out.push(arg);
        }
        i += 1;
    }
    out
}

fn scan_cmd(args: &[String]) -> i32 {
    let json = flag(args, "--json");
    let show_all = flag(args, "--all");
    let kind = positionals(args).first().copied().unwrap_or("junk");

    let groups: Vec<scan::Group> = match kind {
        "junk" => {
            let mut groups = scan::scan_junk();
            if !api::settings()["system_cleanup"].as_bool().unwrap_or(false) {
                groups.retain(|g| g.id != "system_cache" && g.id != "system_logs");
            }
            groups.push(scan::scan_downloads());
            groups.push(scan::scan_trash());
            groups
        }
        "dev" => scan::scan_dev(),
        "large" => vec![scan::scan_large_old(
            value(args, "--min-mb").unwrap_or(200),
            value(args, "--days").unwrap_or(180),
        )],
        "dups" => {
            let roots = vec![util::home().to_string_lossy().to_string()];
            scan::scan_duplicates(&roots, &|_| {})
        }
        "installers" => vec![scan::scan_installers()],
        "apps" => return scan_apps(json),
        _ => {
            eprintln!("unknown kind: {kind}. Try junk, dev, large, dups, installers or apps.");
            return 2;
        }
    };

    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&groups).unwrap_or_default()
        );
    } else {
        print_groups(&groups, show_all);
    }
    0
}

fn scan_apps(json: bool) -> i32 {
    let apps = scan::list_apps();
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&apps).unwrap_or_default()
        );
        return 0;
    }
    println!("{} apps\n", apps.len());
    for app in &apps {
        println!(
            "{:>9}  {:<32} {:<12} {}",
            human(app.size),
            app.name,
            app.version,
            app.last_used
        );
    }
    0
}

fn clean_cmd(args: &[String]) -> i32 {
    let paths: Vec<PathBuf> = positionals(args).into_iter().map(PathBuf::from).collect();
    if paths.is_empty() {
        eprintln!("Nothing to clean. Pass one or more paths.");
        return 2;
    }
    let existing: Vec<PathBuf> = paths.into_iter().filter(|p| p.exists()).collect();
    if existing.is_empty() {
        eprintln!("None of those paths exist.");
        return 1;
    }
    for p in &existing {
        let state = if util::safe_target(p) {
            ""
        } else {
            "  refused"
        };
        println!("{:>9}  {}{}", human(util::dir_size(p)), p.display(), state);
    }
    if !flag(args, "--yes") {
        println!("\nDry run. Add --yes to delete.");
        return 0;
    }
    let permanent = flag(args, "--permanent");
    let (freed, errors) = util::delete(&existing, permanent);
    println!("\n{} freed", human(freed));
    for error in &errors {
        eprintln!("{error}");
    }
    if errors.is_empty() {
        0
    } else {
        1
    }
}

fn uninstall_brew(inv: &brew::Inventory, key: &brew::Key, args: &[String]) -> i32 {
    let run = || -> Result<(), String> {
        let plan = inv.preview(key)?;
        println!("Homebrew: {} ({})", key.token, key.prefix.display());
        println!("{}", plan["dry"].as_str().unwrap_or_default());
        for app in plan["package"]["apps"].as_array().unwrap() {
            println!("  {}", app.as_str().unwrap());
        }
        println!("Homebrew runs its own uninstall steps. The package may be deleted permanently.");
        let mut selected = Vec::new();
        if flag(args, "--leftovers") {
            for item in plan["leftovers"].as_array().unwrap() {
                let path = item["path"].as_str().unwrap();
                println!(
                    "  {}: {}",
                    if flag(args, "--permanent") {
                        "Delete"
                    } else {
                        "Trash"
                    },
                    short(path)
                );
                selected.push(path.to_owned());
            }
        } else {
            println!("Tidy will keep related files.");
        }
        if !flag(args, "--yes") {
            println!("Dry run. Add --yes to uninstall.");
            return Ok(());
        }
        let result = brew::remove(&plan, &selected, flag(args, "--permanent"))?;
        if result["removed"] == true {
            println!("Removed {} via Homebrew.", key.token);
        }
        let errors = result["errors"].as_array().unwrap();
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors
                .iter()
                .filter_map(|e| e.as_str())
                .collect::<Vec<_>>()
                .join("\n"))
        }
    };
    match run() {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

fn uninstall_cmd(args: &[String]) -> i32 {
    let cask = flag(args, "--cask");
    let formula = flag(args, "--formula");
    let names = positionals(args);
    if names.len() != 1
        || (cask && formula)
        || args.iter().any(|s| {
            s.starts_with('-')
                && !matches!(
                    s.as_str(),
                    "--yes" | "--cask" | "--formula" | "--leftovers" | "--permanent"
                )
        })
    {
        eprintln!(
            "Usage: tidy uninstall [--cask | --formula] NAME [--leftovers] [--permanent] [--yes]"
        );
        return 2;
    }
    let inv = brew::Inventory::discover();
    if cask || formula {
        return match inv.find(
            if cask {
                brew::Kind::Cask
            } else {
                brew::Kind::Formula
            },
            names[0],
        ) {
            Ok(pkg) => uninstall_brew(&inv, &pkg.key, args),
            Err(e) => {
                eprintln!("{e}");
                1
            }
        };
    }
    let query = positionals(args).first().map(|s| s.to_lowercase());
    let query = match query {
        Some(q) => q,
        None => {
            eprintln!("Name an app to uninstall.");
            return 2;
        }
    };

    let matches: Vec<scan::App> = scan::list_apps()
        .into_iter()
        .filter(|a| a.name.to_lowercase().contains(&query))
        .collect();

    match matches.len() {
        0 => {
            eprintln!("No installed app matches {query}.");
            1
        }
        1 => {
            let app = &matches[0];
            match inv.owner(std::path::Path::new(&app.path)) {
                Ok(Some(pkg)) => return uninstall_brew(&inv, &pkg.key, args),
                Err(e) => {
                    eprintln!("{e}");
                    return 1;
                }
                _ => {}
            }
            let leftovers = scan::app_leftovers(&app.bundle_id, &app.name);
            let freed: u64 = app.size + leftovers.iter().map(|i| i.size).sum::<u64>();
            println!("{}  {}", app.name, human(freed));
            for item in &leftovers {
                println!("  {:>9}  {}", human(item.size), short(&item.path));
            }
            if !flag(args, "--yes") {
                println!("\nDry run. Add --yes to close the app and remove it.");
                return 0;
            }
            let paths: Vec<String> = leftovers.iter().map(|i| i.path.clone()).collect();
            let out = scan::uninstall(&app.path, &paths, flag(args, "--permanent"));
            println!("\n{} freed", human(out["freed"].as_u64().unwrap_or(0)));
            let errors = out["errors"].as_array().cloned().unwrap_or_default();
            for error in &errors {
                eprintln!("{}", error.as_str().unwrap_or_default());
            }
            if errors.is_empty() {
                0
            } else {
                1
            }
        }
        n => {
            eprintln!("{n} apps match {query}. Be more specific:");
            for app in matches.iter().take(10) {
                eprintln!("  {}", app.name);
            }
            1
        }
    }
}

fn update_cmd(args: &[String]) -> i32 {
    let result = crate::update::check();
    if flag(args, "--json") {
        println!(
            "{}",
            serde_json::to_string_pretty(&result).unwrap_or_default()
        );
        return 0;
    }
    if !result["ok"].as_bool().unwrap_or(false) {
        eprintln!("{}", result["error"].as_str().unwrap_or("check failed"));
        return 1;
    }
    let updates = result["updates"].as_array().cloned().unwrap_or_default();
    println!("current {}", result["current"].as_str().unwrap_or("?"));
    if updates.is_empty() {
        println!("up to date");
        return 0;
    }
    for update in &updates {
        println!(
            "\n{}  ({}):\n{}",
            update["version"].as_str().unwrap_or("?"),
            update["published"]
                .as_str()
                .unwrap_or("")
                .split('T')
                .next()
                .unwrap_or(""),
            update["notes"].as_str().unwrap_or("").trim()
        );
    }
    println!(
        "\n{}",
        updates[0]["url"]
            .as_str()
            .unwrap_or("https://github.com/Juupeee/tidy/releases")
    );
    0
}

fn helper_cmd(args: &[String]) -> i32 {
    match args.first().map(|s| s.as_str()).unwrap_or("status") {
        "status" => {
            if helper::installed() {
                println!("helper installed, no password needed");
                0
            } else {
                println!("helper not installed; tidy helper setup installs it once");
                1
            }
        }
        "setup" => match helper::setup() {
            Ok(()) => {
                println!("helper installed");
                0
            }
            Err(e) => {
                eprintln!("{e}");
                1
            }
        },
        "remove" => match helper::remove() {
            Ok(()) => {
                println!("helper removed");
                0
            }
            Err(e) => {
                eprintln!("{e}");
                1
            }
        },
        other => {
            eprintln!("unknown helper action: {other}");
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::human;

    #[test]
    fn sizes_are_rounded_for_a_terminal() {
        assert_eq!(human(0), "0 B");
        assert_eq!(human(999), "999 B");
        assert_eq!(human(1_500), "1.5 KB");
        assert_eq!(human(999_000), "999 KB");
        assert_eq!(human(16_400_000), "16 MB");
        assert_eq!(human(712_482_816_000), "712 GB");
    }
}
