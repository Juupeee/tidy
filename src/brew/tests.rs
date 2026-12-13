use super::*;
use std::os::unix::fs::symlink;

struct Fixture(PathBuf);
impl Fixture {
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
