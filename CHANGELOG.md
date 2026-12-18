# Changelog

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and versions follow [Semantic Versioning](https://semver.org/).

## 0.2.0 - 2026-12-18

The first release on crates.io: `cargo install cargo-xref`.

### Changed

- Renamed from cargo-atlas to cargo-xref: the crate, the binary, the command
  (`cargo xref`), the graph's folder (`.xref/`) and the environment variables
  (`CARGO_XREF_RUST_ANALYZER`, `CARGO_XREF_SKIP_RA_TESTS`). The name
  cargo-atlas on crates.io belongs to another project. A leftover `.atlas/`
  folder can be deleted.
- `tests` lists the tests that reach an item only through a call on a trait
  apart, with their own command: they may run another impl instead. On
  ripgrep, 73% of the tests in the first list run the function, and 25% of
  those in the second.

### Added

- A Claude Code plugin, installed from this repository as a marketplace. It
  starts `cargo xref serve` and adds a skill that tells Claude when to use
  each tool.
- The skill on its own, in `plugin/skills/xref/`, for other agents that read
  `SKILL.md` files.

### Fixed

- rust-analyzer releases from 2026-10-19 on start every symbol with its Cargo
  target, such as `lib/`. cargo-xref reads both spellings. Before, `tests`
  printed commands that ran no test with those releases.

## 0.1.0

Not published. The prototype, installed from a clone. It gained the MCP
server, `tests`, `unsafe` and the notes about changed files in October 2026
without a version change.
