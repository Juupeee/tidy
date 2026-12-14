//! End-to-end tests for the headless CLI.
//!
//! Every test runs the real binary with `HOME` pointed at a throwaway folder, so
//! the deletion and scanning code is exercised without touching the machine.

use std::path::{Path, PathBuf};
use std::process::Command;

struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("tidy-test-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("create sandbox");
        Sandbox { root }
    }

    fn file(&self, rel: &str, bytes: usize) -> PathBuf {
        let path = self.root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, vec![b'x'; bytes]).unwrap();
        path
    }

    fn dir(&self, rel: &str) -> PathBuf {
        let path = self.root.join(rel);
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    fn output(&self, args: &[&str]) -> (bool, String) {
        let out = Command::new(env!("CARGO_BIN_EXE_tidy"))
            .args(args)
            .env("HOME", &self.root)
            .output()
            .expect("run tidy");
        let mut text = String::from_utf8_lossy(&out.stdout).to_string();
        text.push_str(&String::from_utf8_lossy(&out.stderr));
        (out.status.success(), text)
    }

    fn json(&self, args: &[&str]) -> serde_json::Value {
        let (ok, text) = self.output(args);
        assert!(ok, "command failed: {text}");
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("bad json: {e}\n{text}"))
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[test]
fn brew_rejects_ambiguous_or_invalid_cli_selection() {
    let sandbox = Sandbox::new("brew");
    for args in [
        vec!["uninstall", "--formula", "--cask", "example"],
        vec!["uninstall", "--cask", "one", "two"],
        vec!["uninstall", "--formula", "--force"],
    ] {
        let (ok, text) = sandbox.output(&args);
        assert!(!ok && text.contains("Usage:"), "{text}");
    }
}

fn path_arg(path: &Path) -> String {
    path.to_string_lossy().to_string()
}

#[test]
fn deletes_a_file_it_is_allowed_to_touch() {
    let boxed = Sandbox::new("delete-file");
    let file = boxed.file("Library/Caches/com.example/cache.bin", 64 * 1024);

    let out = boxed.json(&[
        "delete",
        &format!(
            r#"{{"paths":["{}"],"permanent":true,"allow_admin":false}}"#,
            path_arg(&file)
        ),
    ]);

    assert_eq!(out["errors"].as_array().unwrap().len(), 0, "{out}");
    assert!(out["freed"].as_u64().unwrap() > 0);
    assert!(!file.exists(), "file should be gone");
}

#[test]
fn deletes_a_directory_tree() {
    let boxed = Sandbox::new("delete-dir");
    let dir = boxed.dir("projects/app/node_modules");
    boxed.file("projects/app/node_modules/left-pad/index.js", 32 * 1024);
    boxed.file("projects/app/node_modules/left-pad/package.json", 1024);

    let out = boxed.json(&[
        "delete",
        &format!(
            r#"{{"paths":["{}"],"permanent":true,"allow_admin":false}}"#,
            path_arg(&dir)
        ),
    ]);

    assert_eq!(out["errors"].as_array().unwrap().len(), 0, "{out}");
    assert!(!dir.exists());
}

#[test]
fn refuses_paths_outside_the_allowlist() {
    let boxed = Sandbox::new("refuse-system");

    let out = boxed.json(&[
        "delete",
        r#"{"paths":["/etc/hosts","/System/Library/CoreServices"],"permanent":true,"allow_admin":false}"#,
    ]);

    let errors = out["errors"].as_array().unwrap();
    assert_eq!(errors.len(), 2, "{out}");
    assert!(errors
        .iter()
        .all(|e| e.as_str().unwrap().starts_with("refused")));
    assert!(Path::new("/etc/hosts").exists(), "system file must survive");
}

#[test]
fn refuses_traversal_and_the_home_folder_itself() {
    let boxed = Sandbox::new("refuse-traversal");
    let inside = boxed.file("secret.txt", 16);
    boxed.dir("Library/Caches");
    // Same file, reached through a `..` hop: the raw path must be refused even
    // though it resolves inside the home folder.
    let escape = boxed.root.join("Library/Caches/../../secret.txt");

    let out = boxed.json(&[
        "delete",
        &format!(
            r#"{{"paths":["{}","{}"],"permanent":true,"allow_admin":false}}"#,
            path_arg(&escape),
            path_arg(&boxed.root)
        ),
    ]);

    let errors = out["errors"].as_array().unwrap();
    assert_eq!(errors.len(), 2, "{out}");
    assert!(inside.exists());
    assert!(boxed.root.exists());
}

#[test]
fn unknown_command_exits_non_zero() {
    let boxed = Sandbox::new("unknown");
    let (ok, text) = boxed.output(&["definitely-not-a-command"]);
    assert!(!ok, "{text}");
    assert!(!text.is_empty());
}

#[test]
fn dev_scan_finds_project_artifacts() {
    let boxed = Sandbox::new("dev-scan");
    boxed.file("work/site/package.json", 256);
    boxed.file("work/site/node_modules/left-pad/index.js", 48 * 1024);
    boxed.file("work/api/Cargo.toml", 128);
    boxed.file("work/api/target/debug/api", 96 * 1024);

    let out = boxed.json(&["scan", r#"{"kind":"dev"}"#]);
    let groups = out["groups"].as_array().unwrap();

    let paths: Vec<String> = groups
        .iter()
        .flat_map(|g| g["items"].as_array().unwrap())
        .map(|i| i["path"].as_str().unwrap().to_string())
        .collect();

    assert!(
        paths.iter().any(|p| p.ends_with("work/site/node_modules")),
        "node_modules missing: {paths:?}"
    );
    assert!(
        paths.iter().any(|p| p.ends_with("work/api/target")),
        "rust target missing: {paths:?}"
    );
}

#[test]
fn dev_scan_ignores_plain_folders() {
    let boxed = Sandbox::new("dev-scan-source");
    boxed.file("work/site/package.json", 256);
    boxed.file("work/site/src/index.js", 48 * 1024);

    let out = boxed.json(&["scan", r#"{"kind":"dev"}"#]);
    let items = out["groups"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|g| g["items"].as_array().unwrap())
        .count();

    assert_eq!(items, 0, "source folders are not junk: {out}");
}

#[test]
fn settings_are_stored_inside_the_home_folder() {
    let boxed = Sandbox::new("settings");

    let before = boxed.json(&["settings"]);
    assert_eq!(before["permanent_delete"], serde_json::json!(false));

    boxed.json(&[
        "settings",
        r#"{"action":"set","value":{"permanent_delete":true}}"#,
    ]);
    let after = boxed.json(&["settings"]);
    assert_eq!(after["permanent_delete"], serde_json::json!(true));

    assert!(boxed
        .root
        .join("Library/Application Support/Tidy/settings.json")
        .exists());
}

#[test]
fn shred_refuses_paths_outside_the_allowlist() {
    let boxed = Sandbox::new("shred");
    let out = boxed.json(&["shred", r#"{"paths":["/etc/hosts"],"passes":1}"#]);
    assert_eq!(out["errors"].as_array().unwrap().len(), 1, "{out}");
    assert!(Path::new("/etc/hosts").exists());
}

#[test]
fn boot_reports_the_sandbox_home() {
    let boxed = Sandbox::new("boot");
    let out = boxed.json(&["boot"]);
    assert_eq!(out["home"].as_str().unwrap(), path_arg(&boxed.root));
}

#[test]
fn leftovers_belong_to_the_bundle_that_owns_them() {
    let boxed = Sandbox::new("leftovers");
    boxed.file("Library/Caches/com.example.notes/cache.db", 8192);
    boxed.file("Library/Application Support/Notes/store.db", 4096);
    boxed.file("Library/Caches/com.example.other/cache.db", 1024);

    let out = boxed.json(&[
        "leftovers",
        r#"{"bundle_id":"com.example.notes","app_name":"Notes"}"#,
    ]);
    let paths: Vec<String> = out["items"]
        .as_array()
        .expect("items")
        .iter()
        .filter_map(|i| i["path"].as_str().map(String::from))
        .collect();

    assert!(
        paths.iter().any(|p| p.ends_with("com.example.notes")),
        "{out}"
    );
    assert!(paths
        .iter()
        .any(|p| p.ends_with("Application Support/Notes")));
    assert!(
        !paths.iter().any(|p| p.ends_with("com.example.other")),
        "{out}"
    );
}

#[test]
fn old_uninstall_cannot_delete_a_managed_bundle() {
    let s = Sandbox::new("managed");
    let app = s.dir("Applications/Sample.app");
    let stage = s.dir("Caskroom/sample/1");
    std::os::unix::fs::symlink(&app, stage.join("Sample.app")).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tidy"))
        .arg("uninstall")
        .arg(serde_json::json!({"app_path":app,"permanent":true}).to_string())
        .env("HOME", &s.root)
        .env("HOMEBREW_PREFIX", &s.root)
        .output()
        .unwrap();
    assert!(app.exists());
    assert!(String::from_utf8_lossy(&out.stdout).contains("Homebrew"));
}

#[test]
fn incomplete_receipts_protect_unidentified_apps_and_their_files() {
    let boxed = Sandbox::new("uninstall");
    boxed.dir("Caskroom/unknown/1");
    let leftover = boxed.dir("Library/Caches/com.example.notes");
    boxed.file("Library/Caches/com.example.notes/cache.db", 8192);
    let keep = boxed.dir("Library/Caches/com.example.other");
    let app = boxed.dir("Applications/NoSuchTidyTest.app");

    let out = Command::new(env!("CARGO_BIN_EXE_tidy"))
        .arg("uninstall")
        .arg(
            serde_json::json!({"app_path":app,"leftovers":[leftover],"permanent":true}).to_string(),
        )
        .env("HOME", &boxed.root)
        .env("HOMEBREW_PREFIX", &boxed.root)
        .output()
        .unwrap();
    let result: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(result["errors"][0].as_str().unwrap().contains("Homebrew"));
    assert_eq!(result["freed"], 0);
    assert!(app.exists() && leftover.join("cache.db").exists() && keep.exists());
}
