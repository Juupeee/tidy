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
    let result = remove_with(&plan, &[], false, || f.inventory()).unwrap();
    assert_eq!(result["removed"], false);
    assert!(app.exists());
    f.fake("if [ \"$2\" = --dry-run ]; then echo 'Would uninstall Cask stats'; else exit 1; fi");
    assert_eq!(
        remove_with(&plan, &[], false, || f.inventory()).unwrap()["removed"],
        false
    );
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
