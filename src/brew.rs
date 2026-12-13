use crate::util::{dir_size, entries};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Cask,
    Formula,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Key {
    pub prefix: PathBuf,
    pub kind: Kind,
    pub token: String,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Package {
    pub key: Key,
    pub version: String,
    pub apps: Vec<PathBuf>,
    blocked: Option<String>,
    receipt_hash: String,
}

impl Package {
    fn root(&self) -> PathBuf {
        self.key
            .prefix
            .join(match self.key.kind {
                Kind::Cask => "Caskroom",
                Kind::Formula => "Cellar",
            })
            .join(&self.key.token)
    }
    fn size(&self) -> u64 {
        dir_size(&self.root()) + self.apps.iter().map(|p| dir_size(p)).sum::<u64>()
    }
}

#[derive(Default)]
pub struct Inventory {
    packages: Vec<Package>,
    uncertain: bool,
}

fn valid_token(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"@+._-".contains(&b))
}

fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

impl Inventory {
    pub fn discover() -> Self {
        let mut inv = Self::default();
        let mut prefixes = vec![PathBuf::from("/opt/homebrew"), PathBuf::from("/usr/local")];
        if let Some(prefix) = env::var_os("HOMEBREW_PREFIX") {
            prefixes.push(prefix.into());
        }
        for dir in env::split_paths(&env::var_os("PATH").unwrap_or_default()) {
            if dir.join("brew").is_file() && dir.ends_with("bin") {
                prefixes.push(dir.parent().unwrap_or(&dir).into());
            }
        }
        prefixes.sort();
        prefixes.dedup();
        for prefix in prefixes.into_iter().filter(|p| p.is_absolute()) {
            let supported = matches!(prefix.to_str(), Some("/opt/homebrew" | "/usr/local"));
            inv.scan(&prefix, supported);
        }
        inv
    }

    fn scan(&mut self, prefix: &Path, supported: bool) {
        for (kind, folder) in [(Kind::Cask, "Caskroom"), (Kind::Formula, "Cellar")] {
            let root = prefix.join(folder);
            let dirs = match fs::read_dir(&root) {
                Ok(d) => d,
                Err(e) => {
                    self.uncertain |=
                        kind == Kind::Cask && e.kind() != std::io::ErrorKind::NotFound;
                    continue;
                }
            };
            for entry in dirs {
                let Ok(entry) = entry else {
                    self.uncertain |= kind == Kind::Cask;
                    continue;
                };
                let path = entry.path();
                let token = entry.file_name().to_string_lossy().into_owned();
                if token.starts_with('.') || !path.is_dir() {
                    continue;
                }
                let mut versions: Vec<_> = entries(&path)
                    .into_iter()
                    .filter(|p| {
                        p.is_dir() && !p.file_name().unwrap().to_string_lossy().starts_with('.')
                    })
                    .collect();
                versions.sort();
                let mut ok =
                    valid_token(&token) && path.canonicalize().ok().as_ref() == Some(&path);
                let meta = path.join(".metadata");
                let receipt = match kind {
                    Kind::Cask => meta.join("INSTALL_RECEIPT.json"),
                    Kind::Formula => {
                        ok &= versions.len() == 1;
                        versions
                            .last()
                            .unwrap_or(&path)
                            .join("INSTALL_RECEIPT.json")
                    }
                };
                let data = read_json(&receipt).unwrap_or_default();
                ok &= data["source"].is_object()
                    && receipt.canonicalize().ok().as_ref() == Some(&receipt);
                let mut apps = Vec::new();
                let version = match kind {
                    Kind::Formula => versions
                        .last()
                        .and_then(|v| v.file_name())
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                    Kind::Cask => {
                        let config = read_json(&meta.join("config.json")).unwrap_or_default();
                        let appdir = ["explicit", "env", "default"]
                            .iter()
                            .find_map(|k| config[k]["appdir"].as_str())
                            .unwrap_or("/Applications");
                        let artifacts = data["uninstall_artifacts"].as_array();
                        if artifacts.is_none() {
                            self.uncertain = true;
                            ok = false;
                        }
                        for a in artifacts
                            .into_iter()
                            .flatten()
                            .filter(|a| !a["app"].is_null())
                        {
                            let Some(src) = a["app"][0].as_str() else {
                                self.uncertain = true;
                                ok = false;
                                continue;
                            };
                            let name = a["app"][1]["target"].as_str().unwrap_or(src);
                            let Some(base) = Path::new(name).file_name() else {
                                self.uncertain = true;
                                ok = false;
                                continue;
                            };
                            let mut dest = Path::new(appdir).join(base);
                            let relative = Path::new(src);
                            if !relative
                                .components()
                                .all(|c| matches!(c, std::path::Component::Normal(_)))
                            {
                                ok = false;
                            } else if let Some(link) = versions
                                .iter()
                                .find_map(|v| v.join(src).canonicalize().ok())
                            {
                                if config.is_null() {
                                    dest = link.clone();
                                }
                                ok &= dest == link;
                            }
                            ok &= dest.is_absolute()
                                && dest.extension().is_some_and(|s| s == "app")
                                && dest.canonicalize().ok().as_ref() == Some(&dest)
                                && !dest.starts_with(prefix.join("Caskroom"));
                            apps.push(dest);
                        }
                        // Older receipts may lack artifacts. Preserve ownership via staged links.
                        for v in &versions {
                            for link in entries(v).into_iter().filter(|l| {
                                l.is_symlink() && l.extension().is_some_and(|s| s == "app")
                            }) {
                                if let Ok(target) = link.canonicalize() {
                                    if !apps.contains(&target) {
                                        apps.push(target);
                                        ok = false;
                                    }
                                }
                            }
                        }
                        data["source"]["version"]
                            .as_str()
                            .unwrap_or_default()
                            .to_owned()
                    }
                };
                let blocked = if !supported {
                    Some("Custom Homebrew prefix. Use Terminal to uninstall.".into())
                } else if !ok || version.is_empty() {
                    Some(
                        "Incomplete or ambiguous Homebrew installation. Check it in Terminal."
                            .into(),
                    )
                } else {
                    None
                };
                self.packages.push(Package {
                    key: Key {
                        prefix: prefix.into(),
                        kind,
                        token,
                    },
                    version,
                    apps,
                    blocked,
                    receipt_hash: blake3::hash(data.to_string().as_bytes())
                        .to_hex()
                        .to_string(),
                });
            }
        }
    }

    pub fn find(&self, kind: Kind, token: &str) -> Result<&Package, String> {
        let mut matches = self
            .packages
            .iter()
            .filter(|p| p.key.kind == kind && p.key.token == token);
        let pkg = matches.next().ok_or("No matching Homebrew package.")?;
        if matches.next().is_some() {
            return Err("Multiple Homebrew installations match. Choose a prefix in Apps.".into());
        }
        Ok(pkg)
    }

    pub fn owner(&self, app: &Path) -> Result<Option<&Package>, String> {
        let canonical = app.canonicalize().unwrap_or_else(|_| app.to_owned());
        let mut found = self
            .packages
            .iter()
            .filter(|p| p.apps.iter().any(|a| a == app || a == &canonical));
        let owner = found.next();
        if found.next().is_some()
            || owner.is_none()
                && (self.uncertain
                    || app.is_symlink()
                    || canonical.components().any(|c| c.as_os_str() == "Caskroom"))
        {
            return Err(
                "Cannot verify Homebrew ownership. Check the installation in Terminal.".into(),
            );
        }
        Ok(owner)
    }

    pub fn listing(&self) -> Value {
        let apps = crate::scan::list_apps()
            .into_iter()
            .map(|app| {
                let owner = self.owner(Path::new(&app.path));
                let mut row = json!(app);
                match owner {
                    Ok(Some(p)) => row["key"] = json!(p.key),
                    Err(e) => row["blocked"] = json!(e),
                    _ => {}
                }
                row
            })
            .collect::<Vec<_>>();
        let packages=self.packages.par_iter().map(|p|json!({"key":p.key,"version":p.version,"apps":p.apps,"blocked":p.blocked,"size":p.size()})).collect::<Vec<_>>();
        json!({"apps":apps,"packages":packages})
    }
}

mod uninstall;
pub use uninstall::remove;
#[cfg(test)]
mod tests;
