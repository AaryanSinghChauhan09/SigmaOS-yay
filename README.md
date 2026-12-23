# SigmaOS-yay

Enhanced AUR helper for SigmaOS with yay/paru-style features.

## Purpose

Provides a comprehensive command-line interface for managing Arch User Repository (AUR) packages on SigmaOS systems. Inspired by popular AUR helpers like yay and paru, this component offers:

- Package search with filtering and sorting
- Package information display
- Dependency-aware installation
- Batch operations
- Voting and rating integration
- Clean unneeded dependencies removal

## Features

- **Search**: Search AUR with advanced filtering (votes, popularity, maintainer)
- **Info**: Display detailed package information
- **Install**: Install packages with dependency resolution
- **Update**: Update installed AUR packages
- **Remove**: Remove packages and clean dependencies
- **Vote**: Vote on packages
- **Devel**: Update packages marked as devel

## Usage

```bash
# Search for packages
sigmaos-yay -Ss firefox
sigmaos-yay -Ss --aur --sort votes chrome

# Show package info
sigmaos-yay -Si visual-studio-code-bin

# Install package
sigmaos-yay -S google-chrome
sigmaos-yay -S --needed firefox

# Update packages
sigmaos-yay -Syu
sigmaos-yay -Sua  # Update AUR packages only

# Remove package
sigmaos-yay -Rns visual-studio-code-bin

# Clean unneeded dependencies
sigmaos-yay -Qtd
```

## Architecture

The component follows the SOLID principles:

- **Single Responsibility**: Each module handles a specific AUR operation
- **Open/Closed**: Extensible command system
- **Liskov Substitution**: Consistent command interface
- **Interface Segregation**: Minimal, focused command APIs
- **Dependency Inversion**: Depends on abstractions (pkg-core, pkg-solver)

## What's next

- Declared next milestone: Add voting/dependency resolution features
- Regression-watch: keep parity audits green, respond to fleet issues, and document behavior changes in `wiki/`.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

## See Also

- [SigmaOS-pacman](https://github.com/AaryanSinghChauhan09/SigmaOS-pacman) — Base package manager
- [SigmaOS-pkg-solver](https://github.com/AaryanSinghChauhan09/SigmaOS-pkg-solver) — Dependency solver
- [SigmaOS-pkg-core](https://github.com/AaryanSinghChauhan09/SigmaOS-pkg-core) — Package database
