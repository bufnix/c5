# Tooling

Tool versions are pinned in [`mise.toml`](../mise.toml) and `mise.lock`. Crate versions are pinned in `Cargo.lock`.

## Setup

With Nix, enter the dev shell first via `direnv allow` or `nix develop`. Then run:

```sh
mise install
mise run install
mise run hooks
```

`mise.toml` routes Cargo through `mbx` to share build caches across worktrees. Set `MBX_DISABLE=1` to bypass it.

## Tasks

| Task | Tool | Config |
| --- | --- | --- |
| `fmt` | rustfmt | [`rustfmt.toml`](../rustfmt.toml) |
| `lint:rust` | rustfmt, clippy | `[workspace.lints]` in [`Cargo.toml`](../Cargo.toml) |
| `lint:deps` | cargo-deny, cargo-shear | [`deny.toml`](../deny.toml) |
| `lint:features` | cargo-hack | |
| `lint:typos` | typos | [`typos.toml`](../typos.toml) |
| `lint:opengrep` | opengrep | [`.opengrep/`](../.opengrep/), [`.semgrepignore`](../.semgrepignore) |
| `lint` | all of the above | |
| `test` | cargo-nextest | [`.config/nextest.toml`](../.config/nextest.toml) |
| `coverage` | cargo-llvm-cov | |
| `mutants` | cargo-mutants | [`.cargo/mutants.toml`](../.cargo/mutants.toml) |
| `miri`, `fuzz` | Miri, cargo-fuzz on nightly | [`mise.toml`](../mise.toml) |
| `render` | `scripts/render.sh`, Docker | |
| `hooks` | prek | [`prek.toml`](../prek.toml) |

Pass extra arguments through to the tool, for example `mise run test -p c5`. Use `bacon` for watch mode, configured in [`bacon.toml`](../bacon.toml).
