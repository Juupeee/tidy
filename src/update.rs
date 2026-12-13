//! The only code in Tidy that talks to the network, and only when asked.
//!
//! A check is one GET to the GitHub releases API with curl, which macOS already
//! ships. Nothing runs at launch unless the user turns that on, no identifier is
//! sent, and the response is used for one thing: telling the window which
//! versions exist and what their release notes say.

use crate::util::run;
use serde_json::{json, Value};

const RELEASES: &str = "https://api.github.com/repos/Juupeee/tidy/releases?per_page=20";

/// A version as numbers, so 0.10.0 sorts above 0.9.0.
fn version_key(version: &str) -> Option<[u64; 3]> {
    let clean = version.trim().trim_start_matches(['v', 'V']);
    let core = clean.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let mut out = [0u64; 3];
    for slot in out.iter_mut() {
        *slot = parts.next()?.parse().ok()?;
    }
    Some(out)
}

fn newer(candidate: &str, current: &str) -> bool {
    match (version_key(candidate), version_key(current)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

pub fn check() -> Value {
    let (ok, out) = run(
        "/usr/bin/curl",
        &[
            "-fsSL",
            "--max-time",
            "8",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            "User-Agent: tidy-update-check",
            RELEASES,
        ],
    );
    if !ok {
        return json!({
            "ok": false,
            "error": "Could not reach GitHub. Nothing else was contacted."
        });
    }
    let releases: Vec<Value> = match serde_json::from_str(&out) {
        Ok(releases) => releases,
        Err(_) => {
            return json!({
                "ok": false,
                "error": "GitHub answered with something Tidy could not read."
            })
        }
    };

    let current = env!("CARGO_PKG_VERSION");
    let mut updates: Vec<Value> = releases
        .into_iter()
        .filter(|release| {
            !release["draft"].as_bool().unwrap_or(false)
                && !release["prerelease"].as_bool().unwrap_or(false)
        })
        .filter_map(|release| {
            let tag = release["tag_name"].as_str().unwrap_or_default();
            if !newer(tag, current) {
                return None;
            }
            Some(json!({
                "version": tag.trim_start_matches(['v', 'V']),
                "name": release["name"].as_str().unwrap_or(tag),
                "notes": release["body"].as_str().unwrap_or(""),
                "url": release["html_url"].as_str().unwrap_or_default(),
                "published": release["published_at"].as_str().unwrap_or_default(),
            }))
        })
        .collect();
    updates
        .sort_by_key(|u| std::cmp::Reverse(version_key(u["version"].as_str().unwrap_or_default())));

    json!({
        "ok": true,
        "current": current,
        "latest": updates.first().map(|u| u["version"].clone()),
        "updates": updates,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_as_numbers_not_strings() {
        assert!(newer("v0.10.0", "0.9.0"));
        assert!(newer("1.0.0", "0.99.99"));
        assert!(!newer("0.1.0", "0.1.0"));
        assert!(!newer("v0.0.9", "0.1.0"));
        assert!(!newer("nightly", "0.1.0"));
    }

    #[test]
    fn a_prerelease_suffix_does_not_confuse_the_comparison() {
        assert!(newer("0.2.0-beta.1", "0.1.0"));
        assert_eq!(version_key("v1.2.3"), Some([1, 2, 3]));
        assert_eq!(version_key("1.2"), None);
    }
}
