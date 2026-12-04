// SPDX-License-Identifier: GPL-3.0-or-later
//! SigmaOS yay — AUR package manager helper.
//!
//! Manages AUR package operations, build environments, and package
//! installation tracking with JSON persistence.

#![forbid(unsafe_code)]

pub mod aur;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum YayError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
    #[error("Package not found: {0}")]
    PackageNotFound(String),
    #[error("{0}")]
    Other(String),
}

/// Build environment type.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum BuildEnv {
    Chroot,
    Container,
    Direct,
}

/// AUR package.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AurPackage {
    /// Package name.
    pub name: String,
    /// Version.
    pub version: String,
    /// Description.
    pub description: String,
    /// Installed.
    pub installed: bool,
    /// Build environment.
    pub build_env: BuildEnv,
    /// Build directory.
    pub build_dir: PathBuf,
    /// Installed at.
    pub installed_at: Option<DateTime<Utc>>,
}

/// Yay manager state.
pub struct YayManager {
    /// AUR packages.
    pub packages: HashMap<String, AurPackage>,
    /// Default build environment.
    pub default_build_env: BuildEnv,
    /// AUR cache directory.
    pub aur_cache: PathBuf,
    /// State file path.
    pub state_path: PathBuf,
}

impl YayManager {
    pub fn new(state_path: PathBuf) -> Result<Self, YayError> {
        let mut packages = HashMap::new();
        let mut default_build_env = BuildEnv::Direct;
        let aur_cache = dirs::cache_dir()
            .map(|p| p.join("yay"))
            .unwrap_or_else(|| PathBuf::from("/var/cache/yay"));

        if state_path.exists() {
            #[derive(Deserialize)]
            struct Persist {
                packages: Vec<AurPackage>,
                default_build_env: BuildEnv,
            }
            let content = fs::read_to_string(&state_path)?;
            if let Ok(p) = serde_json::from_str::<Persist>(&content) {
                for pkg in p.packages {
                    packages.insert(pkg.name.clone(), pkg);
                }
                default_build_env = p.default_build_env;
            }
        }

        Ok(Self {
            packages,
            default_build_env,
            aur_cache,
            state_path,
        })
    }

    pub fn save(&self) -> Result<(), YayError> {
        #[derive(Serialize)]
        struct Persist<'a> {
            packages: Vec<&'a AurPackage>,
            default_build_env: &'a BuildEnv,
        }
        if let Some(parent) = self.state_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let p = Persist {
            packages: self.packages.values().collect(),
            default_build_env: &self.default_build_env,
        };
        fs::write(&self.state_path, serde_json::to_string_pretty(&p)?)?;
        Ok(())
    }

    pub fn add_package(&mut self, package: AurPackage) {
        self.packages.insert(package.name.clone(), package);
    }

    pub fn remove_package(&mut self, name: &str) -> Result<(), YayError> {
        self.packages
            .remove(name)
            .ok_or_else(|| YayError::PackageNotFound(name.to_string()))?;
        Ok(())
    }

    pub fn mark_installed(&mut self, name: &str) -> Result<(), YayError> {
        let pkg = self
            .packages
            .get_mut(name)
            .ok_or_else(|| YayError::PackageNotFound(name.to_string()))?;
        pkg.installed = true;
        pkg.installed_at = Some(Utc::now());
        Ok(())
    }

    pub fn get_package(&self, name: &str) -> Option<&AurPackage> {
        self.packages.get(name)
    }

    pub fn installed_packages(&self) -> Vec<&AurPackage> {
        self.packages.values().filter(|p| p.installed).collect()
    }

    pub fn set_build_env(&mut self, env: BuildEnv) {
        self.default_build_env = env;
    }
}

/// `sigmaos-pacman installed <pkg>` — exact localdb match (exit 0/1).
pub fn pacman_installed(name: &str) -> Result<bool, YayError> {
    let status = std::process::Command::new("sigmaos-pacman")
        .args(["installed", name])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map_err(YayError::Io)?;
    Ok(status.success())
}

/// True when `sigmaos-pacman info` resolves the name to a *repo*
/// package (repo field is not "aur"/"local"). AUR-only names return
/// false so callers fall through to the AUR path.
pub fn repo_has(name: &str) -> Result<bool, YayError> {
    let out = std::process::Command::new("sigmaos-pacman")
        .args(["info", name, "--print", "%r"])
        .output()
        .map_err(YayError::Io)?;
    if !out.status.success() {
        return Ok(false);
    }
    let repo = String::from_utf8_lossy(&out.stdout).trim().to_string();
    Ok(!repo.is_empty() && repo != "aur" && repo != "local")
}

/// Install a repo package through sigmaos-pacman.
pub fn pacman_install(name: &str) -> Result<(), YayError> {
    let status = std::process::Command::new("sigmaos-pacman")
        .args(["install", name])
        .status()
        .map_err(YayError::Io)?;
    if status.success() {
        Ok(())
    } else {
        Err(YayError::Other(format!(
            "sigmaos-pacman install {} failed",
            name
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_manager_creation() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().join("yay.json");
        let mgr = YayManager::new(path).unwrap();
        assert_eq!(mgr.packages.len(), 0);
    }

    #[test]
    fn test_add_package() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().join("yay.json");
        let mut mgr = YayManager::new(path).unwrap();
        let pkg = AurPackage {
            name: "myapp".to_string(),
            version: "1.0.0".to_string(),
            description: "My App".to_string(),
            installed: false,
            build_env: BuildEnv::Direct,
            build_dir: PathBuf::from("/build/myapp"),
            installed_at: None,
        };
        mgr.add_package(pkg);
        assert_eq!(mgr.packages.len(), 1);
    }

    #[test]
    fn test_mark_installed() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().join("yay.json");
        let mut mgr = YayManager::new(path).unwrap();
        mgr.add_package(AurPackage {
            name: "myapp".to_string(),
            version: "1.0.0".to_string(),
            description: "My App".to_string(),
            installed: false,
            build_env: BuildEnv::Direct,
            build_dir: PathBuf::from("/build/myapp"),
            installed_at: None,
        });
        mgr.mark_installed("myapp").unwrap();
        assert!(mgr.get_package("myapp").unwrap().installed);
    }

    #[test]
    fn test_installed_packages() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().join("yay.json");
        let mut mgr = YayManager::new(path).unwrap();
        mgr.add_package(AurPackage {
            name: "myapp".to_string(),
            version: "1.0.0".to_string(),
            description: "My App".to_string(),
            installed: true,
            build_env: BuildEnv::Direct,
            build_dir: PathBuf::from("/build/myapp"),
            installed_at: Some(Utc::now()),
        });
        assert_eq!(mgr.installed_packages().len(), 1);
    }

    #[test]
    fn test_persistence() {
        let temp_dir = tempdir().unwrap();
        let path = temp_dir.path().join("yay.json");
        let mut mgr = YayManager::new(path.clone()).unwrap();
        mgr.add_package(AurPackage {
            name: "myapp".to_string(),
            version: "1.0.0".to_string(),
            description: "My App".to_string(),
            installed: false,
            build_env: BuildEnv::Direct,
            build_dir: PathBuf::from("/build/myapp"),
            installed_at: None,
        });
        mgr.save().unwrap();
        let loaded = YayManager::new(path).unwrap();
        assert_eq!(loaded.packages.len(), 1);
    }
}
