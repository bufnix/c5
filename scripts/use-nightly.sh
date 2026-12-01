#!/usr/bin/env bash
set -euo pipefail

root_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)

perl -0pi -e 's/rust = \{ version = "latest", components = "clippy,rustfmt,llvm-tools", mr_boxington = true \}/rust = { version = "nightly", components = "clippy,rustfmt,llvm-tools,miri,rust-src", mr_boxington = true }/' "$root_dir/mise.toml"
perl -0pi -e 's/Latest stable is the default; reproducibility lives in\n# mise\.lock \(`mise lock`\)\. Run `scripts\/use-nightly\.sh` \(or `init\.sh rust <dir>\n# --nightly`\) to switch this one line to nightly\./Latest nightly toolchain; reproducibility lives in mise.lock (`mise lock`)./' "$root_dir/mise.toml"

perl -0pi -e 's/## Toolchain choice\n\n.*?(?=\n## Tasks\n)//s' "$root_dir/README.md"
perl -0pi -e 's/on the pinned nightly/on the workspace nightly toolchain/g' "$root_dir/README.md"
perl -0pi -e 's/Starter Cargo workspace with pinned toolchains/Starter Cargo workspace on the nightly Rust toolchain/g' "$root_dir/README.md"

rm -f "$root_dir/mise.lock"
rm -rf "$root_dir/scripts"
