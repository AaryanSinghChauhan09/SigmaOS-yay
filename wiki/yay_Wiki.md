# SigmaOS-yay Component Wiki

Enhanced AUR helper for SigmaOS with yay/paru-style features

## Overview

SigmaOS-yay is a SigmaOS component. **Kind:** package_manager · **Category:** sigmaos

**Provides:** `aur_helper`, `package_search`, `package_install`

**Depends on:** `sigmaos-pacman` `sigmaos-pkg-solver`

**License:** GPL-3.0-or-later · **Maturity:** Stable

**Test evidence:** Manual testing of search/install/update operations

## Engineering principles

SigmaOS components follow fleet-wide rules: single responsibility,
fail-fast errors, secure defaults, SOLID/GRASP, DRY/KISS/YAGNI,
AAA + FIRST testing, SigmaOS identity only, GPL-3.0-or-later, and
`#![forbid(unsafe_code)]` outside kernel/driver modules.

## Development & verification

Run the build/test/lint gates before committing:

```sh
cargo build
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

See `AGENTS.md` and `COMPONENT.toml` for the full contract and agent rules.

## Roadmap

**Next milestone:** Add voting/dependency resolution features

## See Also

- [Home](Home.md)
- [SigmaOS connector](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet registry and hub

---

*This page summarizes registry metadata; implementation details are established from the component repository's source, CI, and release evidence.*
