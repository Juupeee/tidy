use super::uninstall::{parse_preview, remove_with};
use super::*;
use std::os::unix::fs::symlink;
use std::os::unix::fs::PermissionsExt;

struct Fixture(PathBuf);
impl Fixture {
    fn fake(&self, body: &str) {
        fs::create_dir_all(self.0.join("bin")).unwrap();
        let exe = self.0.join("bin/brew");
        fs::write(&exe,format!("#!/bin/sh\ncd \"$(dirname \"$0\")/..\" || exit 2\n[ \"$HOMEBREW_NO_AUTOREMOVE$HOMEBREW_NO_AUTO_UPDATE$HOMEBREW_NO_ANALYTICS\" = 111 ] || exit 3\n{body}\n")).unwrap();
        fs::set_permissions(exe, fs::Permissions::from_mode(0o755)).unwrap();
    }
    fn new() -> Self {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let root = std::env::temp_dir().canonicalize().unwrap().join(format!(
            "tidy-brew-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        Self(root)
    }
    fn cask(&self, token: &str, apps: &[&str]) -> PathBuf {
        let dir = self.0.join("Caskroom").join(token);
        fs::create_dir_all(dir.join(".metadata")).unwrap();
        fs::create_dir_all(dir.join("1")).unwrap();
        let artifacts: Vec<_> = apps
            .iter()
            .map(|name| {
                let app = self.0.join(name);
                fs::create_dir_all(&app).unwrap();
                symlink(app, dir.join("1").join(name)).unwrap();
                json!({"app":[name]})
            })
            .collect();
        let receipt = dir.join(".metadata/INSTALL_RECEIPT.json");
        fs::write(
            &receipt,
            json!({"source":{"version":"1"},"uninstall_artifacts":artifacts}).to_string(),
        )
        .unwrap();
        receipt
    }
    fn formula(&self, token: &str) -> PathBuf {
        let keg = self.0.join("Cellar").join(token).join("2");
        fs::create_dir_all(&keg).unwrap();
        fs::write(
            keg.join("INSTALL_RECEIPT.json"),
            r#"{"source":{"tap":"homebrew/core"}}"#,
        )
        .unwrap();
        keg
    }
    fn inventory(&self) -> Inventory {
        let mut inv = Inventory::default();
        inv.scan(&self.0, true);
        inv
    }
}

#[test]
fn installer_artifacts_and_custom_brew_are_detection_only() {
    let f = Fixture::new();
    let receipt = f.cask("installer", &[]);
    fs::write(receipt,json!({"source":{"version":"1"},"uninstall_artifacts":[{"pkg":["Example.pkg"]},{"uninstall":[{"delete":["/Applications/InstallerDemo.app"]}]}]}).to_string()).unwrap();
    let inv = f.inventory();
    assert!(inv
        .owner(Path::new("/Applications/InstallerDemo.app"))
        .unwrap()
        .unwrap()
        .blocked
        .is_some());
    f.fake("exit 5");
    let alias = f.0.join("custom/bin");
    fs::create_dir_all(&alias).unwrap();
    symlink(f.0.join("bin/brew"), alias.join("brew")).unwrap();
    let mut prefixes = Vec::new();
    path_prefixes(&alias, &mut prefixes);
    assert!(prefixes.contains(&f.0));
    let config = f.0.join("etc/homebrew");
    fs::create_dir_all(&config).unwrap();
    fs::write(config.join("brew.env"), "HOMEBREW_NO_AUTOREMOVE=\n").unwrap();
    assert!(uninstall::check_config(&f.0).is_err());
}

#[test]
fn script_only_receipt_cannot_exclude_installer_ownership() {
    let f = Fixture::new();
    let receipt = f.cask("installer", &[]);
    fs::write(receipt, json!({"source":{"version":"1"},"uninstall_artifacts":[{"uninstall":[{"script":{"executable":"remove"}}]}]}).to_string()).unwrap();
    let inv = f.inventory();
    assert!(inv.packages[0].blocked.is_some());
    assert!(inv.owner(Path::new("/Applications/Unknown.app")).is_err());
}

#[test]
fn nested_app_target_keeps_its_explicit_directory() {
    let f = Fixture::new();
    let receipt = f.cask("sample", &[]);
    let dest = f.0.join("Applications/Sample.app");
    fs::create_dir_all(&dest).unwrap();
    let nested = f.0.join("Caskroom/sample/1/Release");
    fs::create_dir_all(&nested).unwrap();
    symlink(&dest, nested.join("Source.app")).unwrap();
    fs::write(
        receipt.with_file_name("config.json"),
        json!({"explicit":{"appdir":f.0}}).to_string(),
    )
    .unwrap();
    fs::write(receipt, json!({"source":{"version":"1"},"uninstall_artifacts":[{"app":["Release/Source.app",{"target":dest}]}]}).to_string()).unwrap();
    let inv = f.inventory();
    assert_eq!(inv.owner(&dest).unwrap().unwrap().key.token, "sample");
}

#[test]
fn only_selected_package_can_be_removed() {
    let f = Fixture::new();
    let keg = f.formula("sample");
    let key = f.inventory().packages[0].key.clone();
    f.fake("echo required-by-another");
    assert!(f
        .inventory()
        .preview(&key)
        .unwrap_err()
        .contains("required-by-another"));
    f.fake("exit 1");
    assert!(f.inventory().preview(&key).is_err());
    f.fake(
        r#"case "$*" in
    'uses --installed --recursive sample') exit 0;;
    'uninstall --dry-run --formula sample') echo 'Would uninstall sample 2';;
    'uninstall --formula sample') mv Cellar/sample/2 removed;;
    *) exit 4;; esac"#,
    );
    let plan = f.inventory().preview(&key).unwrap();
    let link = f.0.join("bin/sample");
    fs::write(keg.join("sample"), "data").unwrap();
    symlink(keg.join("sample"), &link).unwrap();
    assert!(parse_preview(
        &f.inventory().packages[0],
        &format!("Would uninstall sample 2\n{}", link.display())
    )
    .is_ok());
    assert!(parse_preview(
        &f.inventory().packages[0],
        "Would uninstall sample 2\n/etc/passwd"
    )
    .is_err());
    assert!(remove_with(&plan, &["/etc/passwd".into()], true, || f.inventory()).is_err());
    let mut stale = plan.clone();
    stale["package"]["version"] = json!("older");
    assert!(remove_with(&stale, &[], false, || f.inventory()).is_err());
    assert!(keg.exists());
    let result = remove_with(&plan, &[], false, || f.inventory()).unwrap();
    assert!(result["removed"].as_bool().unwrap());
    assert!(!keg.exists());
}

fn isolated_home(test: &str) -> Option<PathBuf> {
    // Keep HOME private without racing other tests in this process.
    if env::var_os("TIDY_BREW_FIXTURE").is_none() {
        let home = Fixture::new();
        let status = std::process::Command::new(env::current_exe().unwrap())
            .args(["--exact", test])
            .env("HOME", &home.0)
            .env("TIDY_BREW_FIXTURE", &home.0)
            .status()
            .unwrap();
        assert!(status.success());
        return None;
    }
    let home = crate::util::home();
    assert!(
        home.starts_with(env::temp_dir().canonicalize().unwrap())
            && home
                .file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("tidy-brew-")
    );
    Some(home)
}

#[test]
fn unmanaged_app_cleanup_preserves_unselected_files() {
    let Some(home) = isolated_home("brew::tests::unmanaged_app_cleanup_preserves_unselected_files")
    else {
        return;
    };
    let app = home.join("Applications/NoSuchTidyTest.app");
    let leftover = home.join("Library/Caches/com.example.notes");
    let keep = home.join("Library/Caches/com.example.other");
    for dir in [&app, &leftover, &keep] {
        fs::create_dir_all(dir).unwrap();
    }
    fs::write(leftover.join("cache.db"), [b'x'; 8192]).unwrap();
    let out = crate::scan::uninstall_with(
        &Inventory::default(),
        app.to_str().unwrap(),
        &[leftover.to_string_lossy().into_owned()],
        true,
    );
    assert_eq!(out["errors"], json!([]), "{out}");
    assert!(out["freed"].as_u64().unwrap() >= 8192, "{out}");
    assert!(!app.exists() && !leftover.exists() && keep.exists());
}

#[test]
fn cask_cleanup_rechecks_selected_files() {
    let Some(home) = isolated_home("brew::tests::cask_cleanup_rechecks_selected_files") else {
        return;
    };
    let f = Fixture::new();
    let receipt = f.cask("sample", &["Sample.app"]);
    let contents = f.0.join("Sample.app/Contents");
    fs::create_dir(&contents).unwrap();
    fs::write(contents.join("Info.plist"),r#"<plist version="1.0"><dict><key>CFBundleIdentifier</key><string>test.tidy.Sample</string></dict></plist>"#).unwrap();
    let plugin = contents.join("PlugIns/WidgetsExtension.appex/Contents");
    fs::create_dir_all(&plugin).unwrap();
    fs::write(plugin.join("Info.plist"),r#"<plist version="1.0"><dict><key>CFBundleIdentifier</key><string>test.tidy.Sample.Widgets</string></dict></plist>"#).unwrap();
    let dirs = [
        "Application Support/Sample",
        "Application Scripts/test.tidy.Sample.Widgets",
        "Containers/test.tidy.Sample.Widgets",
        "Application Scripts/ABCDEFG123.test.tidy.Sample.widgets",
        "Group Containers/ABCDEFG123.test.tidy.Sample.widgets",
    ];
    let unrelated = [
        "Group Containers/test.tidy.Sample.Widgets",
        "Application Support/SampleBackup",
        "Application Support/Other",
        "Containers/test.tidy.Sample.Fake",
        "Group Containers/OTHER12345.test.tidy.Sample.widgets",
        "Application Scripts/test.tidy.Sample.WidgetsBackup",
    ];
    let library = home.join("Library");
    let mut hints = Vec::new();
    for name in dirs.iter().chain(&unrelated) {
        fs::create_dir_all(library.join(name)).unwrap();
        hints.push(format!("~/Library/{name}"));
    }
    hints.extend(
        [
            "~/Library/Application Support/*",
            "~/Library/Containers/../Application Support/Other",
            "/Library/LaunchAgents/test.tidy.Sample.plist",
        ]
        .map(String::from),
    );
    let mut data = read_json(&receipt).unwrap();
    data["uninstall_artifacts"]
        .as_array_mut()
        .unwrap()
        .push(json!({"zap":[{"trash":hints}]}));
    fs::write(&receipt, data.to_string()).unwrap();
    let group_meta = library
        .join(dirs[4])
        .join(".com.apple.containermanagerd.metadata.plist");
    let meta = r#"<plist version="1.0"><dict><key>MCMMetadataCreator</key><string>test.tidy.Sample</string><key>MCMMetadataIdentifier</key><string>ABCDEFG123.test.tidy.Sample.widgets</string></dict></plist>"#;
    fs::write(&group_meta, meta).unwrap();
    let files = [
        "Caches/test.tidy.Sample",
        "Preferences/test.tidy.Sample.plist",
        "Logs/test.tidy.Sample",
    ]
    .map(|name| home.join("Library").join(name));
    for file in &files {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "data").unwrap();
    }
    f.fake(
        r#"if [ "$2" = --dry-run ]; then echo 'Would uninstall Cask sample'; else
        mv Sample.app removed-app
        mv Caskroom/sample removed-receipt
        echo changed >> "$HOME/Library/Preferences/test.tidy.Sample.plist"
        echo changed >> "$HOME/Library/Group Containers/ABCDEFG123.test.tidy.Sample.widgets/.com.apple.containermanagerd.metadata.plist"
    fi"#,
    );
    let inv = f.inventory();
    let plan = inv.preview(&inv.packages[0].key).unwrap();
    let paths = plan["leftovers"].as_array().unwrap();
    assert_eq!(paths.len(), 8);
    for dir in dirs {
        assert!(
            paths.iter().any(|p| p["path"] == json!(library.join(dir))),
            "{dir}"
        );
    }
    let scripts = library.join("Application Scripts");
    let moved = home.join("outside");
    fs::rename(&scripts, &moved).unwrap();
    symlink(&moved, &scripts).unwrap();
    let linked = inv.preview(&inv.packages[0].key).unwrap();
    assert_eq!(linked["leftovers"].as_array().unwrap().len(), 6);
    fs::remove_file(&scripts).unwrap();
    fs::rename(&moved, &scripts).unwrap();
    let saved = f.0.join("plugin");
    fs::rename(&plugin, &saved).unwrap();
    symlink(&saved, &plugin).unwrap();
    let linked = inv.preview(&inv.packages[0].key).unwrap();
    assert_eq!(linked["leftovers"].as_array().unwrap().len(), 4);
    fs::remove_file(&plugin).unwrap();
    fs::rename(&saved, &plugin).unwrap();
    let group_script = library.join(dirs[3]).to_string_lossy().into_owned();
    fs::write(
        &group_meta,
        meta.replace("test.tidy.Sample</", "test.tidy.Other</"),
    )
    .unwrap();
    assert!(remove_with(&plan, &[group_script], true, || f.inventory()).is_err());
    fs::write(&group_meta, meta).unwrap();
    let other = f.cask("other", &[]);
    fs::write(&other, json!({"source":{"version":"1"},"uninstall_artifacts":[{"zap":[{"trash":"~/Library/Application Support/Sample"}]}]}).to_string()).unwrap();
    let support = library.join(dirs[0]);
    let collision = f.inventory().preview(&inv.packages[0].key).unwrap();
    assert!(!collision["leftovers"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["path"] == json!(support)));
    for claim in [
        "~/Library/Application Support/Sample",
        "~/Library/Application Support/sample/Profile",
        "~/Library/Application Support/",
    ] {
        fs::write(
            &other,
            json!({"source":{"version":"1"},"uninstall_artifacts":[{"zap":[{"delete":claim}]}]})
                .to_string(),
        )
        .unwrap();
        assert!(
            remove_with(
                &plan,
                &[support.to_string_lossy().into_owned()],
                true,
                || f.inventory()
            )
            .is_err(),
            "{claim}"
        );
    }
    fs::write(
        &other,
        r#"{"source":{"version":"1"},"uninstall_artifacts":[]}"#,
    )
    .unwrap();
    let group = library.join(dirs[4]);
    let profile = support.join("profile");
    fs::write(&profile, "old").unwrap();
    let before = f.inventory().preview(&inv.packages[0].key).unwrap();
    fs::write(&profile, "new").unwrap();
    assert!(remove_with(
        &before,
        &[support.to_string_lossy().into_owned()],
        true,
        || f.inventory()
    )
    .is_err());
    assert!(receipt.exists());
    // Restoring the original metadata also changed its stamp. Preview it again.
    let plan = f.inventory().preview(&inv.packages[0].key).unwrap();
    let selected = files[..2]
        .iter()
        .chain([&support, &group])
        .map(|p| p.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    let mut stale = plan.clone();
    stale["leftovers"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|p| p["path"] == selected[0])
        .unwrap()["stamp"] = json!([]);
    assert!(remove_with(&stale, &selected, true, || f.inventory()).is_err());
    let result = remove_with(&plan, &selected, true, || f.inventory()).unwrap();
    assert_eq!(result["removed"], true);
    assert_eq!(result["cleaned"], 2);
    assert!(!support.exists());
    assert!(dirs[1..]
        .iter()
        .chain(&unrelated)
        .all(|dir| library.join(dir).is_dir()));
    assert_eq!(result["errors"].as_array().unwrap().len(), 2);
    assert!(!files[0].exists() && files[1].exists() && files[2].exists());
}

#[test]
fn cask_must_be_gone_before_cleanup() {
    let f = Fixture::new();
    f.cask("stats", &["Stats.app"]);
    let app = f.0.join("Stats.app");
    fs::create_dir_all(app.join("Contents")).unwrap();
    fs::write(app.join("Contents/Info.plist"),r#"<plist version="1.0"><dict><key>CFBundleIdentifier</key><string>test.tidy.FixtureOnly</string></dict></plist>"#).unwrap();
    let pkg = f.inventory().packages.remove(0);
    for out in [
        "unknown",
        "Would uninstall Cask stats\nWould uninstall Cask other",
        "Would uninstall Cask stats2",
    ] {
        assert!(parse_preview(&pkg, out).is_err());
    }
    f.fake("echo 'Would uninstall Cask stats'");
    let plan = f.inventory().preview(&pkg.key).unwrap();
    let mut unchecked = plan.clone();
    unchecked["leftovers"] = json!([{"path":"/no/longer/there","stamp":[1,2]}]);
    assert!(
        remove_with(&unchecked, &["/no/longer/there".into()], false, || f
            .inventory())
        .is_err()
    );
    assert!(remove_with(&unchecked, &[], false, || f.inventory()).is_ok());
    let result = remove_with(&plan, &[], false, || f.inventory()).unwrap();
    assert_eq!(result["removed"], false);
    assert!(app.exists());
    f.fake("if [ \"$2\" = --dry-run ]; then echo 'Would uninstall Cask stats'; else exit 1; fi");
    assert_eq!(
        remove_with(&plan, &[], false, || f.inventory()).unwrap()["removed"],
        false
    );
    fs::write(app.join("Contents/Info.plist"),r#"<plist version="1.0"><dict><key>CFBundleIdentifier</key><string>test.tidy.FixtureOnly</string><key>CFBundleShortVersionString</key><string>2</string></dict></plist>"#).unwrap();
    assert!(remove_with(&plan, &[], false, || f.inventory()).is_err());
    fs::rename(&app, f.0.join("old")).unwrap();
    assert!(remove_with(&plan, &[], false, || f.inventory()).is_err());
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn inventory_matches_receipts() {
    let f = Fixture::new();
    let app = f.0.join("Stats.app");
    assert!(f.inventory().owner(&app).unwrap().is_none());
    let receipt = f.cask("stats", &["Stats.app", "Other.app"]);
    f.formula("stats");
    let mut inv = f.inventory();
    assert_eq!(inv.packages.len(), 2);
    let stats = inv.owner(&app).unwrap().unwrap();
    assert_eq!(stats.apps.len(), 2);
    assert_eq!(stats.key.kind, Kind::Cask);
    let other = Fixture::new();
    other.formula("stats");
    inv.scan(&other.0, true);
    assert!(inv.find(Kind::Formula, "stats").is_err());
    f.cask("second", &["Stats.app"]);
    assert!(f.inventory().owner(&app).is_err());
    fs::remove_file(receipt).unwrap();
    assert!(f.inventory().owner(&app).is_err());
    let custom = f.0.join("Custom.app");
    symlink(f.0.join("Caskroom/custom/1/Custom.app"), &custom).unwrap();
    assert!(Inventory::default().owner(&custom).is_err());
}
