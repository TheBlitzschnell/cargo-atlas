---
name: xref
description: Answers questions about a Rust workspace from rust-analyzer's resolved index instead of grep. It finds who calls a function, what implements a trait, how one function reaches another, which tests reach a function (with the cargo test command that runs only those), and which unsafe code lacks a SAFETY comment. Use it in Cargo projects before changing, deleting or reviewing a Rust function, method or trait, when choosing which tests to run after an edit, and when tracing how code is reached.
license: MIT OR Apache-2.0
compatibility: Rust (Cargo) workspaces. Needs cargo-xref (`cargo install cargo-xref`) and rust-analyzer with the standard library's source (`rustup component add rust-analyzer rust-src`).
---

# cargo-xref

cargo-xref maps the workspace with rust-analyzer, so each link points at the
item the compiler resolves, not every item with the same name. Two types can
both have a `parse()`; grep can't tell which one `r.parse()` calls, and
cargo-xref can.

## Ask through the tools or the command line

If the cargo-xref MCP tools are available (`callers`, `callees`, `impls`,
`path`, `explain`, `search`, `tests`, `unsafe_code`, `refresh`), use them. The
server builds the graph on the first call.

Otherwise run the same questions in the workspace as `cargo xref COMMAND`.
Run `cargo xref build` once first (a few seconds for a small workspace, up to
a minute for a large one), and again when an answer says files changed since
the last build.

| Question | Tool or command |
| --- | --- |
| Who calls this function? | `callers ITEM` |
| What does it call? | `callees ITEM` |
| What implements this trait, or which traits does this type implement? | `impls ITEM` |
| How does A reach B? | `path A B` |
| Everything about one item | `explain ITEM` |
| Items whose name or path contains some text | `search TEXT` (`--kind function`, `trait`, ...) |
| Which tests reach it, and how to run only those | `tests ITEM` |
| Unsafe code, and whether it has its SAFETY comment | `unsafe [ITEM] --missing` (tool: `unsafe_code`) |

## Name an item

- A name, `parse`; a path, `JsonReader::parse`, optionally with its crate
  first; or the location of its name, `src/json_reader.rs:10`. The line must
  be the one with the item's name, not a line inside its body.
- Generic arguments can be left out: `GlobBuilder::build`. A method in a
  trait impl can be written `Square::area` or `<Square as Area>::area`.
- When a name matches several items, the answer lists them. Ask again with
  the full path or the location it shows; don't guess.

## Before changing a function

1. `callers ITEM`: every call site, with `file:line`. Read the ones your
   change affects.
2. For a trait or a method of one: `impls TRAIT`, since every impl may need
   the same change.
3. Make the change.
4. `tests ITEM`, then run the command under "Run them:". The tests under
   "Only through a call on a trait" may run another impl instead; run their
   command too ("Run these too:") when the change is risky or the function
   is reached through `dyn Trait` or a generic.
5. After edits, answers start with a note that files changed. Call `refresh`
   (or run `cargo xref build`) before trusting links in the edited code.

## Reviewing a change

For each function the diff changes, ask `callers` for what it affects and
`tests` for what to run. Then ask `unsafe --missing` (`unsafe_code` with
`missing_only`) for unsafe code that lacks its `// SAFETY:` comment or
`# Safety` section.

## Reading an unfamiliar crate

`explain ITEM` for a summary, `callees ITEM` for what it does, and
`path main ITEM` for how the program gets there.

## Labels

- EXACT: resolved by rust-analyzer or Cargo.
- CANDIDATE: one of the impls a call on `dyn Trait` or a generic may run, or
  a best guess where rust-analyzer gave several items one symbol. Read the
  call site before relying on it.
- SYNTAX: read from the source text and not type-checked, such as derives
  and calls written in a `macro_rules!` body.

## What it can't see

Say so when an answer may be incomplete, and fall back to reading the code or
running more tests:

- Tests written by a `macro_rules!` macro are not listed. When a crate makes
  its tests with macros, run that crate's whole test suite.
- A test that runs the built program as a subprocess reaches nothing in the
  graph.
- Calls Rust makes without naming them, such as `drop`, `from` behind `?`,
  `next` in a `for` loop and `fmt` in `format!`, have no call site. For those
  methods `tests` lists the tests that use the type instead.
- `callers` on a trait method lists calls made through the trait. A call on a
  concrete type is listed under that type's impl, so check the impls too.
- Blanket impls such as `impl<T: Area> Named for T` don't appear in `impls`.
- Code behind a `cfg` that is off, such as another platform or a feature that
  isn't enabled, is not in the graph. `cargo xref build --features a,b` or
  `--all-features` adds features.

For definitions, types and code you are in the middle of editing, the
rust-analyzer language server is better, if it is available.

## If cargo-xref is missing

If the tools are absent and `cargo xref --version` fails, tell the user how
to install it rather than installing it yourself:

```sh
cargo install cargo-xref
rustup component add rust-analyzer rust-src
```
