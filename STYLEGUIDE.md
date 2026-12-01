# Rust style guide

This guide covers open-ended choices that no linter checks. Objective formatting, lint, spelling, and dependency rules live only in tool configs.

## Code organization

- Keep binaries thin. Put parsing, model, and printing logic in `packages/diagrammer` and keep `apps/diagrammer-cli` to argument parsing, file IO, and exit codes.
- Prefer small, pure functions over methods that reach into shared mutable state.
- Match the naming, idioms, and structure of surrounding modules. Parser functions take a `&str` or a cursor and return `Result<_, Error>`.

## Errors and invariants

- Return `Result` for recoverable failures. Reserve `panic!`, `unwrap`, and `expect` for broken invariants and tests.
- Name error variants after the failure condition the caller can act on, not the function that happened to fail. Include the line number and the offending text in parse errors.
- Make illegal states unrepresentable with enums and newtypes when a value crosses module boundaries.

## Comments and docs

- Do not write code comments in any form: no `//`, `///`, `//!`, or `/* */`. If a block needs explanation, extract a named function.
- Public behavior belongs in tests and in `README.md`, not in doc comments.

## Dependencies

- Justify every new crate in the commit or PR description. Prefer the standard library over pulling in a large dependency tree. Parsing here should need no dependency beyond `std`.
- Declare shared dependency versions in `[workspace.dependencies]` in the root `Cargo.toml` and reference them with `dep.workspace = true`.

## Tests

- Write the minimum tests that prove the goal. The project's critical case is the four workspace pairs in `examples/`.
- Keep tests deterministic and offline.
- A new syntax construct earns a test only when a fixture in `examples/` exercises it.

## Enforced by tooling

Formatting, lints, dependencies, spelling, and repo-specific rules are enforced by config files, not prose:

- Formatting: [`rustfmt.toml`](rustfmt.toml)
- Clippy and compiler lints: `[workspace.lints]` in [`Cargo.toml`](Cargo.toml)
- Dependency licenses, advisories, bans, and sources: [`deny.toml`](deny.toml)
- Spelling: [`typos.toml`](typos.toml)
- Custom repository rules: [`.opengrep/`](.opengrep/)
- Tool inventory and task list: [`docs/tooling.md`](docs/tooling.md)
