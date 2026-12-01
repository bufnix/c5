# Style guide

Open-ended Rust conventions that no linter checks.

- Keep `crates/c5-cli` thin. Parsing, model, and printing belong in `crates/c5`; the CLI handles argument parsing, file IO, and exit codes.
- Prefer small, pure functions. Parser functions take a `&str` or cursor and return `Result<_, Error>`.
- Return `Result` for recoverable failures, and include the line number and offending text in parse errors. Reserve `panic!`, `unwrap`, and `expect` for broken invariants and tests.
- Use enums and newtypes to make invalid states unrepresentable across module boundaries.
- Write no code comments: no `//`, `///`, `//!`, or `/* */`. Extract a named function instead.
- Prefer `std` over new crates. Declare shared dependencies in `[workspace.dependencies]` in root [`Cargo.toml`](../Cargo.toml).
- Keep tests deterministic, offline, and minimal. The four workspace pairs in `examples/` are the main test suite.

Objective rules live in config files: [`rustfmt.toml`](../rustfmt.toml), `[workspace.lints]` in [`Cargo.toml`](../Cargo.toml), [`deny.toml`](../deny.toml), [`typos.toml`](../typos.toml), [`.opengrep/`](../.opengrep/), and [`tooling.md`](tooling.md).
