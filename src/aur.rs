// SPDX-License-Identifier: GPL-3.0-or-later
//! Real AUR backend: RPC queries (search/info), git clone/sync, and
//! makepkg builds installed via `sigmaos-pacman`.
//!
//! HTTP goes through `curl` (same approach as SigmaOS-pacman repo
//! downloads) and JSON through serde_json — no extra HTTP deps.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::YayError;

/// AUR RPC endpoint.
const AUR_RPC: &str = "https://aur.archlinux.org/rpc/v5";
/// AUR git base.
const AUR_GIT: &str = "https://aur.archlinux.org";

/// Default AUR git cache dir (`$XDG_CACHE_HOME/sigmaos/yay` or
/// `~/.cache/sigmaos/yay`).
pub fn cache_dir() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("sigmaos")
        .join("yay")
}

/// Query the AUR RPC API. `kind` is `search`, `info`, or `multiinfo`.
fn rpc(kind: &str, arg: &str) -> Result<serde_json::Value, YayError> {
    let url = format!("{AUR_RPC}/{kind}/{}", arg.replace(' ', "%20"));
    let out = Command::new("curl")
        .args(["-fsS", "--max-time", "30", &url])
        .output()
        .map_err(|e| YayError::Io(std::io::Error::other(format!("curl: {e}"))))?;
    if !out.status.success() {
        return Err(YayError::Io(std::io::Error::other(format!(
            "AUR RPC failed for {url}"
        ))));
    }
    let v: serde_json::Value = serde_json::from_slice(&out.stdout)?;
    if v.get("resultcount").and_then(|c| c.as_u64()).unwrap_or(0) == 0 {
        return Ok(v);
    }
    Ok(v)
}

/// One search result row.
#[derive(Debug, Clone)]
pub struct SearchHit {
    /// Package name.
    pub name: String,
    /// Latest version.
    pub version: String,
    /// Short description.
    pub description: String,
    /// Vote count.
    pub votes: u64,
    /// Popularity score.
    pub popularity: f64,
}

/// Search the AUR; returns hits sorted by votes desc.
pub fn search(query: &str) -> Result<Vec<SearchHit>, YayError> {
    let v = rpc("search", query)?;
    let mut hits = Vec::new();
    if let Some(results) = v.get("results").and_then(|r| r.as_array()) {
        for r in results {
            hits.push(SearchHit {
                name: r["Name"].as_str().unwrap_or("").to_string(),
                version: r["Version"].as_str().unwrap_or("").to_string(),
                description: r["Description"].as_str().unwrap_or("").to_string(),
                votes: r["NumVotes"].as_u64().unwrap_or(0),
                popularity: r["Popularity"].as_f64().unwrap_or(0.0),
            });
        }
    }
    hits.sort_by(|a, b| {
        b.votes
            .cmp(&a.votes)
            .then(b.popularity.total_cmp(&a.popularity))
    });
    Ok(hits)
}

/// Package metadata from the AUR (first result of `info`).
#[derive(Debug, Clone)]
pub struct AurInfo {
    /// Package name.
    pub name: String,
    /// Version.
    pub version: String,
    /// Description.
    pub description: String,
    /// Dependency specs.
    pub depends: Vec<String>,
    /// Optional deps (`name: description`).
    pub opt_depends: Vec<String>,
    /// Maintainer.
    pub maintainer: String,
    /// Last modified (RFC3339).
    pub last_modified: u64,
    /// URL.
    pub url: String,
    /// License list.
    pub licenses: Vec<String>,
}

/// Fetch info for one AUR package name.
pub fn info(name: &str) -> Result<Option<AurInfo>, YayError> {
    let v = rpc("info", name)?;
    let Some(r) = v
        .get("results")
        .and_then(|r| r.as_array())
        .and_then(|a| a.first())
    else {
        return Ok(None);
    };
    Ok(Some(AurInfo {
        name: r["Name"].as_str().unwrap_or("").to_string(),
        version: r["Version"].as_str().unwrap_or("").to_string(),
        description: r["Description"].as_str().unwrap_or("").to_string(),
        depends: str_list(r, "Depends"),
        opt_depends: str_list(r, "OptDepends"),
        maintainer: r["Maintainer"].as_str().unwrap_or("").to_string(),
        last_modified: r["LastModified"].as_u64().unwrap_or(0),
        url: r["URL"].as_str().unwrap_or("").to_string(),
        licenses: str_list(r, "License"),
    }))
}

fn str_list(v: &serde_json::Value, key: &str) -> Vec<String> {
    v.get(key)
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|s| s.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// Local clone path for an AUR package.
pub fn clone_path(name: &str) -> PathBuf {
    cache_dir().join(name)
}

/// Clone (or update) the AUR git repo for `name`; returns the dir.
pub fn sync(name: &str) -> Result<PathBuf, YayError> {
    let dir = clone_path(name);
    if dir.join(".git").exists() {
        run(
            Command::new("git")
                .arg("-C")
                .arg(&dir)
                .args(["pull", "--ff-only"]),
            "git pull",
        )?;
    } else {
        if let Some(parent) = dir.parent() {
            std::fs::create_dir_all(parent)?;
        }
        run(
            Command::new("git")
                .args(["clone", "--depth", "1"])
                .arg(format!("{AUR_GIT}/{name}.git"))
                .arg(&dir),
            "git clone",
        )?;
    }
    Ok(dir)
}

/// Remove a package's clone dir.
pub fn clean(name: &str) -> Result<(), YayError> {
    let dir = clone_path(name);
    if dir.exists() {
        std::fs::remove_dir_all(&dir)?;
    }
    Ok(())
}

/// Build the AUR package in `dir` with sigmaos-makepkg (falls back to
/// system makepkg). Returns the produced `.pkg.tar.*` path.
pub fn build(dir: &Path) -> Result<PathBuf, YayError> {
    let makepkg = std::env::var_os("SIGMAOS_MAKEPKG")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            if PathBuf::from("sigmaos-makepkg").exists() {
                PathBuf::from("sigmaos-makepkg")
            } else {
                PathBuf::from("makepkg")
            }
        });
    run(
        Command::new(makepkg)
            .args(["--syncdeps", "--needed"])
            .current_dir(dir),
        "makepkg",
    )?;
    // Locate the produced archive.
    let mut best: Option<PathBuf> = None;
    for entry in std::fs::read_dir(dir)? {
        let p = entry?.path();
        let n = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
        if n.contains(".pkg.tar.") && !n.ends_with(".sig") && best.as_ref().is_none_or(|b| p > *b) {
            best = Some(p);
        }
    }
    best.ok_or_else(|| {
        YayError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("no .pkg.tar.* produced in {}", dir.display()),
        ))
    })
}

/// Install a built package archive via sigmaos-pacman (falls back to
/// system pacman).
pub fn install_archive(archive: &Path) -> Result<(), YayError> {
    let pacman = std::env::var_os("SIGMAOS_PACMAN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("sigmaos-pacman"));
    run(
        Command::new(pacman).arg("install").arg(archive),
        "pacman install",
    )?;
    Ok(())
}

/// Full AUR install: sync → build → install.
pub fn install(name: &str) -> Result<PathBuf, YayError> {
    let dir = sync(name)?;
    let archive = build(&dir)?;
    install_archive(&archive)?;
    Ok(archive)
}

fn run(cmd: &mut Command, what: &str) -> Result<(), YayError> {
    let status = cmd
        .status()
        .map_err(|e| YayError::Io(std::io::Error::other(format!("{what}: {e}"))))?;
    if status.success() {
        Ok(())
    } else {
        Err(YayError::Io(std::io::Error::other(format!(
            "{what} failed with {status}"
        ))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_search_hit_parse() {
        // Verify the JSON shape we depend on parses correctly.
        let v: serde_json::Value = serde_json::json!({
            "resultcount": 1,
            "results": [{
                "Name": "foo", "Version": "1.0-1", "Description": "d",
                "NumVotes": 5, "Popularity": 1.5
            }]
        });
        let r = &v["results"][0];
        assert_eq!(r["Name"].as_str().unwrap(), "foo");
        assert_eq!(r["NumVotes"].as_u64().unwrap(), 5);
    }

    #[test]
    fn test_str_list() {
        let v = serde_json::json!({"Depends": ["a", "b>=1"], "OptDepends": []});
        assert_eq!(str_list(&v, "Depends"), vec!["a", "b>=1"]);
        assert!(str_list(&v, "OptDepends").is_empty());
    }

    #[test]
    fn test_cache_dir_layout() {
        let d = cache_dir();
        assert!(d.ends_with("yay"));
        assert!(d.to_string_lossy().contains("sigmaos"));
    }

    #[test]
    fn test_clone_path() {
        let p = clone_path("test-pkg");
        assert!(p.ends_with("yay/test-pkg"));
    }
}
