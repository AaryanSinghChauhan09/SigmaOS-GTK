---
name: sigmaos-debian-mint-parity
description: Debian trixie and Linux Mint parity rules for SigmaOS-GTK (system, Rust).
---

# SigmaOS-GTK — Debian & Linux Mint Parity Skill

Apply this skill when aligning `SigmaOS-GTK` (`Desktop Environment, Wayland, Display & Theming`) with Debian `trixie` and Linux Mint (`LMDE`/`Wilma`) engineering quality while preserving strict SigmaOS identity.

## 1. Domain Parity Benchmarks (Internal Reference Only)

- **Debian Benchmark:** Debian Desktop Tasks (`tasksel`), XDG Base Directory compliance, and PipeWire + WirePlumber audio
- **Linux Mint Benchmark:** Mint Cinnamon/XApp, Pop!_OS `COSMIC`/`pop-shell`/`hidpi-daemon`, elementary Pantheon HIG, and Bodhi `Moksha`/low-RAM ergonomics
- **Contract:** `provides`: none · `depends_on`: none

## 2. Packaging, FHS & Identity Rules

- Keep themes/keybindings declarative and swappable; bundle assets offline without external CDNs.
- Follow Debian Policy / `usrmerge` FHS paths (`/usr/bin`, `/usr/lib`, `/etc/sigmaos`) and support `SOURCE_DATE_EPOCH` for reproducible builds.
- Use `deb822` `.sources` with `signed-by=` keyrings (never `apt-key`) and pin `trixie` (never floating `stable`).
- **SigmaOS Identity Only:** Never emit external distro or upstream project names in shipped code, CLI `--help`/`--version`, UI, `README.md`, `STATUS.md`, or `wiki/Home.md`.
- Keep `COMPONENT.toml` and `tools-sigmaos.sh` synchronized with `SigmaOS/COMPONENTS.toml`.
