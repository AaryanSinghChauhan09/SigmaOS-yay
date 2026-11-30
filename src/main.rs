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
        _ => {
            eprintln!("Unknown command: {}", args[1]);
            process::exit(1);
        }
    }
    Ok(())
}
