// SPDX-License-Identifier: GPL-3.0-or-later
use sigmaos_yay::{AurPackage, BuildEnv, YayManager};
use std::path::PathBuf;
use std::process;

fn state_path() -> PathBuf {
    dirs::state_dir()
        .map(|p| p.join("sigmaos/yay.json"))
        .unwrap_or_else(|| PathBuf::from("/var/lib/sigmaos/yay.json"))
}

fn parse_env(s: &str) -> BuildEnv {
    match s {
        "chroot" => BuildEnv::Chroot,
        "container" => BuildEnv::Container,
        _ => BuildEnv::Direct,
    }
}

/// Installed version of a package via `sigmaos-pacman info --print %v`
/// (localdb first). None when the package manager is unavailable.
fn installed_version(name: &str) -> Option<String> {
    let out = std::process::Command::new("sigmaos-pacman")
        .args(["info", name, "--print", "%v"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let v = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if v.is_empty() {
        None
    } else {
        Some(v)
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: {} <command> [args]", args[0]);
        eprintln!("Commands: add, remove, list, install, build-env, path");
        eprintln!("  search <query>   Search the AUR");
        eprintln!("  info <pkg>       Show AUR package info");
        eprintln!("  sync <pkg>       Clone/update the AUR git repo");
        eprintln!("  fetch <pkg>      Clone + build + install an AUR package");
        eprintln!("  upgrade          Rebuild all installed AUR packages");
        eprintln!("  clean [pkg]      Remove AUR clones (all when no pkg)");
        process::exit(1);
    }

    let mut mgr = YayManager::new(state_path())?;

    match args[1].as_str() {
        "add" => {
            if args.len() < 5 {
                eprintln!("Usage: {} add <name> <version> <description>", args[0]);
                process::exit(1);
            }
            let pkg = AurPackage {
                name: args[2].clone(),
                version: args[3].clone(),
                description: args[4].clone(),
                installed: false,
                build_env: mgr.default_build_env.clone(),
                build_dir: PathBuf::from("/build").join(&args[2]),
                installed_at: None,
            };
            mgr.add_package(pkg);
            mgr.save()?;
            println!("Package added");
        }
        "remove" => {
            if args.len() < 3 {
                eprintln!("Usage: {} remove <name>", args[0]);
                process::exit(1);
            }
            mgr.remove_package(&args[2])?;
            mgr.save()?;
            println!("Package removed");
        }
        "list" => {
            for p in mgr.packages.values() {
                println!("{} {} - installed: {}", p.name, p.version, p.installed);
            }
        }
        "install" => {
            // yay -S <pkg>: repo packages go through sigmaos-pacman;
            // anything else is treated as an AUR package.
            if args.len() < 3 {
                eprintln!("Usage: {} install <name>", args[0]);
                process::exit(1);
            }
            let name = &args[2];
            let in_repo = sigmaos_yay::pacman_installed(name).unwrap_or(false)
                || sigmaos_yay::repo_has(name).unwrap_or(false);
            if in_repo {
                match sigmaos_yay::pacman_install(name) {
                    Ok(()) => println!("installed {} via sigmaos-pacman", name),
                    Err(e) => {
                        eprintln!("install failed: {e}");
                        process::exit(1);
                    }
                }
            } else {
                match sigmaos_yay::aur::install(name) {
                    Ok(archive) => {
                        println!("installed {} → {}", name, archive.display());
                        if mgr.get_package(name).is_none() {
                            if let Ok(Some(info)) = sigmaos_yay::aur::info(name) {
                                mgr.add_package(AurPackage {
                                    name: name.clone(),
                                    version: info.version,
                                    description: info.description,
                                    installed: false,
                                    build_env: mgr.default_build_env.clone(),
                                    build_dir: PathBuf::from("/build").join(name),
                                    installed_at: None,
                                });
                            }
                        }
                        let _ = mgr.mark_installed(name);
                        let _ = mgr.save();
                    }
                    Err(e) => {
                        eprintln!("install failed: {e}");
                        process::exit(1);
                    }
                }
            }
        }
        "build-env" => {
            if args.len() < 3 {
                eprintln!("Usage: {} build-env <env>", args[0]);
                process::exit(1);
            }
            mgr.set_build_env(parse_env(&args[2]));
            mgr.save()?;
            println!("Build environment set");
        }
        "path" => println!("{}", state_path().display()),
        "search" => {
            if args.len() < 3 {
                eprintln!("Usage: {} search <query>", args[0]);
                process::exit(1);
            }
            match sigmaos_yay::aur::search(&args[2]) {
                Ok(hits) => {
                    if hits.is_empty() {
                        println!("no results");
                    }
                    for h in hits {
                        println!(
                            "{} {} - {} (votes: {})",
                            h.name, h.version, h.description, h.votes
                        );
                    }
                }
                Err(e) => {
                    eprintln!("search failed: {e}");
                    process::exit(1);
                }
            }
        }
        "info" => {
            if args.len() < 3 {
                eprintln!("Usage: {} info <pkg>", args[0]);
                process::exit(1);
            }
            match sigmaos_yay::aur::info(&args[2]) {
                Ok(Some(i)) => {
                    println!("Name        : {}", i.name);
                    println!("Version     : {}", i.version);
                    println!("Description : {}", i.description);
                    println!("URL         : {}", i.url);
                    println!("Maintainer  : {}", i.maintainer);
                    if !i.depends.is_empty() {
                        println!("Depends On  : {}", i.depends.join(" "));
                    }
                    if !i.opt_depends.is_empty() {
                        println!("OptDepends  : {}", i.opt_depends.join(" "));
                    }
                }
                Ok(None) => println!("{}: package not found in AUR", args[2]),
                Err(e) => {
                    eprintln!("info failed: {e}");
                    process::exit(1);
                }
            }
        }
        "sync" => {
            if args.len() < 3 {
                eprintln!("Usage: {} sync <pkg>", args[0]);
                process::exit(1);
            }
            match sigmaos_yay::aur::sync(&args[2]) {
                Ok(dir) => println!("synced {} → {}", args[2], dir.display()),
                Err(e) => {
                    eprintln!("sync failed: {e}");
                    process::exit(1);
                }
            }
        }
        "fetch" => {
            if args.len() < 3 {
                eprintln!("Usage: {} fetch <pkg>", args[0]);
                process::exit(1);
            }
            match sigmaos_yay::aur::install(&args[2]) {
                Ok(archive) => {
                    println!("installed {} → {}", args[2], archive.display());
                    // Record in yay state so `upgrade` tracks it.
                    if mgr.get_package(&args[2]).is_none() {
                        if let Ok(Some(info)) = sigmaos_yay::aur::info(&args[2]) {
                            mgr.add_package(AurPackage {
                                name: args[2].clone(),
                                version: info.version,
                                description: info.description,
                                installed: false,
                                build_env: mgr.default_build_env.clone(),
                                build_dir: PathBuf::from("/build").join(&args[2]),
                                installed_at: None,
                            });
                        }
                    }
                    let _ = mgr.mark_installed(&args[2]);
                    let _ = mgr.save();
                }
                Err(e) => {
                    eprintln!("fetch failed: {e}");
                    process::exit(1);
                }
            }
        }
        "upgrade" => {
            // yay -Syu for AUR packages: rebuild every package this
            // helper installed whose AUR version moved ahead.
            let names: Vec<String> = mgr
                .packages
                .values()
                .filter(|p| p.installed)
                .map(|p| p.name.clone())
                .collect();
            if names.is_empty() {
                println!("no AUR packages installed");
            } else {
                let mut upgraded = 0usize;
                for name in names {
                    let aur = match sigmaos_yay::aur::info(&name) {
                        Ok(Some(i)) => i,
                        _ => continue,
                    };
                    let installed_ver = installed_version(&name).unwrap_or_default();
                    if installed_ver == aur.version {
                        continue;
                    }
                    println!("upgrading {} {} -> {}", name, installed_ver, aur.version);
                    match sigmaos_yay::aur::install(&name) {
                        Ok(_) => {
                            upgraded += 1;
                            if let Some(p) = mgr.packages.get_mut(&name) {
                                p.version = aur.version.clone();
                            }
                        }
                        Err(e) => eprintln!("{}: upgrade failed: {e}", name),
                    }
                }
                let _ = mgr.save();
                println!("{} package(s) upgraded", upgraded);
            }
        }
        "clean" => {
            let dir = sigmaos_yay::aur::cache_dir();
            if args.len() >= 3 {
                match sigmaos_yay::aur::clean(&args[2]) {
                    Ok(()) => println!("removed clone for {}", args[2]),
                    Err(e) => {
                        eprintln!("clean failed: {e}");
                        process::exit(1);
                    }
                }
            } else if dir.exists() {
                std::fs::remove_dir_all(&dir)?;
                println!("removed {}", dir.display());
            } else {
                println!("nothing to clean");
            }
        }
        _ => {
            eprintln!("Unknown command: {}", args[1]);
            process::exit(1);
        }
    }
    Ok(())
}
