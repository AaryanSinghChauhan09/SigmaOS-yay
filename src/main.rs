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

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: {} <command> [args]", args[0]);
        eprintln!("Commands: add, remove, list, install, build-env, path");
        eprintln!("  search <query>   Search the AUR");
        eprintln!("  info <pkg>       Show AUR package info");
        eprintln!("  sync <pkg>       Clone/update the AUR git repo");
        eprintln!("  fetch <pkg>      Clone + build + install an AUR package");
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
            if args.len() < 3 {
                eprintln!("Usage: {} install <name>", args[0]);
                process::exit(1);
            }
            mgr.mark_installed(&args[2])?;
            mgr.save()?;
            println!("Package marked as installed");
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
                Ok(archive) => println!("installed {} → {}", args[2], archive.display()),
                Err(e) => {
                    eprintln!("fetch failed: {e}");
                    process::exit(1);
                }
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
