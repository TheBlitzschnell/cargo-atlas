# cargo-xref plugin for Claude Code

Gives Claude the cargo-xref MCP tools (`callers`, `callees`, `impls`, `path`,
`explain`, `search`, `tests`, `unsafe_code`, `refresh`) and a skill that says
when to use them in a Rust workspace: before changing a function, when picking
the tests to run, and when reviewing a change.

The plugin starts `cargo-xref serve`, so install the tool and rust-analyzer
first:

```sh
cargo install cargo-xref
rustup component add rust-analyzer rust-src
```

Then add this repository as a marketplace and install the plugin:

```sh
claude plugin marketplace add TheBlitzschnell/cargo-xref
claude plugin install cargo-xref@cargo-xref
```

In a folder that isn't a Cargo workspace, the tools say so and do nothing
else, so the plugin can stay enabled everywhere. To use the skill without the
plugin, or in another agent that reads `SKILL.md` files, copy
`skills/xref/` into that agent's skills folder.

More: [the main README](https://github.com/TheBlitzschnell/cargo-xref#readme).
