# diagrammer

A Rust workspace that parses Structurizr DSL and Structurizr Compact DSL (CDSL) into one model, then prints either syntax back out. Round-tripping every workspace in `examples/` is the acceptance test.

`structurizr-compact-dsl-reference.html` holds the CDSL v1.0 grammar, the keyword table, the transpilation rules, and the four workspaces used as fixtures.

## Layout

| Path | Contents |
| --- | --- |
| `packages/diagrammer` | Library: model types, CDSL parser and printer, Structurizr DSL parser and printer, canonical comparison. |
| `apps/diagrammer-cli` | Binary `diagrammer` with `cdsl2dsl`, `dsl2cdsl`, and `check` commands. |
| `examples/` | Four workspaces, each as an official DSL file and an equivalent CDSL file. |
| `docs/tooling.md` | Every quality tool, its `mise` task, its config file, and when to run it. |
| `STYLEGUIDE.md` | Open-ended Rust conventions that linters do not check. |

## Usage

```sh
cargo run -p diagrammer-cli -- cdsl2dsl examples/02-microservices.compact.cdsl
cargo run -p diagrammer-cli -- dsl2cdsl examples/02-microservices.official.dsl
cargo run -p diagrammer-cli -- check examples/03-big-bank.official.dsl
cargo test --workspace
```

## Setup

With Nix, enter the dev shell first (`direnv allow` or `nix develop`). It supplies `mise`, `pkg-config`, `openssl`, and `mold` on Linux without installing Rust itself.

```sh
mise install
mise run install
mise run hooks
```

## Tasks

```sh
mise run fmt             # format with rustfmt
mise run lint            # rustfmt check, clippy, cargo-deny, cargo-shear, typos, opengrep
mise run test            # run tests with cargo-nextest
mise run coverage        # line and branch coverage with cargo-llvm-cov
mise run bench           # run benchmarks
mise run mutants         # mutation-test the diff against origin/main
mise run lint:features   # check each crate feature on its own with cargo-hack
mise run miri            # run tests under Miri on latest nightly
mise run build           # build the dist profile
```

Where Nix is installed without direnv, prefix Rust tasks with `nix develop -c`, for example `nix develop -c mise run test`.
