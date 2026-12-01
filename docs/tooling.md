# Tooling

Every check in this repository runs through a `mise` task, and every rule a tool can check lives in that tool's config file. This page lists which tool checks what, which task runs it, where its config lives, and when to run it. Open the config file to read the rules.

## Setup

Tool versions are pinned in [`mise.toml`](../mise.toml) and `mise.lock`. Crate versions are pinned in `Cargo.lock`.

With Nix, enter the dev shell first via `direnv allow` or `nix develop`. It supplies `mise`, `pkg-config`, `openssl`, and `mold` on Linux. Then run:

```sh
mise install
mise run install
mise run hooks
```

`mise.toml` runs Cargo through `mr-boxington`, or `mbx`, so linked worktrees share compiled dependency artifacts without sharing a `target/` directory. Set `MBX_DISABLE=1` to bypass the cache for one command.

## When to run what

| When | What | How |
| --- | --- | --- |
| While editing | Compiler errors, clippy lints, and tests on save | `bacon`, `bacon clippy`, `bacon nextest` |
| Before each commit | Whitespace, line endings, merge markers, large files, TOML syntax, private keys, typos, rustfmt | `prek`, installed by `mise run hooks` |
| Before each push | Clippy with `-D warnings`, opengrep, and `cargo-deny` when Cargo files changed | `prek` |
| Before a PR | All static checks and workspace tests | `mise run lint`, `mise run test` |
| Rendering diagrams | Transpile a `.cdsl` file, validate with Structurizr, export PlantUML and PNG/SVG | `mise run render -- <file.cdsl>` |
| Now and then | Coverage, mutation testing, Miri, fuzzing, feature matrix, benchmarks | `mise run coverage`, `mutants`, `miri`, `fuzz`, `lint:features`, `bench` |

`mise run fmt` formats the workspace. Skip a hook once with `SKIP=<hook id> git commit` or `git push`. `mise exec -- prek run --all-files` runs every pre-commit hook over the whole tree.

## Rust tools

| Tool | Checks | Task | Config |
| --- | --- | --- | --- |
| rustfmt | Formatting | `fmt`, `lint:rust` | [`rustfmt.toml`](../rustfmt.toml) |
| clippy | Lints, pedantic enabled on workspace crates | `lint:rust` | `[workspace.lints]` in [`Cargo.toml`](../Cargo.toml) |
| cargo-deny | Licenses, advisories, yanked crates, bans, sources | `lint:deps` | [`deny.toml`](../deny.toml) |
| cargo-shear | Unused and misplaced dependencies | `lint:deps` | `[package.metadata.cargo-shear]` per crate for false positives |
| cargo-hack | Each crate feature compiles on its own | `lint:features` | none |
| cargo-nextest | Tests | `test` | [`.config/nextest.toml`](../.config/nextest.toml) |
| cargo-llvm-cov | Line and branch coverage of the nextest run | `coverage` | none |
| cargo-mutants | Tests that miss a mutated line | `mutants` | [`.cargo/mutants.toml`](../.cargo/mutants.toml) |
| Miri | Undefined behavior in unsafe code | `miri` | [`mise.toml`](../mise.toml) |
| cargo-fuzz | Panics and hangs on generated input | `fuzz` | `crates/<crate>/fuzz/` standalone workspace |
| bacon | Rebuild, lint, or test on save | `bacon` | [`bacon.toml`](../bacon.toml) |

Extra arguments pass through to the underlying tool, for example `mise run test -p c5` or `mise run coverage -p c5 --html`.

`mise.toml` tracks the `latest` stable channel by default, and `mise.lock` pins the resolved release for reproducibility. Miri and fuzzing require nightly: `mise run toolchain:nightly` installs the latest `nightly` toolchain via `rustup`, overridable with `RUST_NIGHTLY`.

## Across languages

| Tool | Checks | Task | Config |
| --- | --- | --- | --- |
| typos | Spelling in code, docs, and file names | `lint:typos` | [`typos.toml`](../typos.toml) |
| opengrep | Repository-specific rules | `lint:opengrep` | [`.opengrep/`](../.opengrep/), [`.semgrepignore`](../.semgrepignore) |
| prek | Git hooks | `hooks` | [`prek.toml`](../prek.toml) |
