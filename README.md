# diagrammer

A transpiler between Structurizr DSL for C4 diagrams and CDSL, a compact, token-efficient syntax for the same model.

See `structurizr-compact-dsl-reference.html` for the CDSL v1.0 grammar and `examples/` for paired workspaces in both syntaxes.

## Usage

```sh
cargo run -p diagrammer-cli -- cdsl2dsl examples/02-microservices.compact.cdsl
cargo run -p diagrammer-cli -- dsl2cdsl examples/02-microservices.official.dsl
cargo run -p diagrammer-cli -- check examples/03-big-bank.official.dsl
cargo run -p diagrammer-cli -- verify examples
```

- `cdsl2dsl <file>` transpiles CDSL to Structurizr DSL on stdout.
- `dsl2cdsl <file>` transpiles Structurizr DSL to CDSL on stdout.
- `check <file>` parses a `.cdsl` or `.dsl` file and prints element, relationship, and view counts.
- `verify <dir>` checks each `.compact.cdsl` and `.official.dsl` pair for equivalence and round-trips both ways.

## Rendering

`scripts/render.sh` transpiles a CDSL file, validates it with Structurizr, exports PlantUML and a static site, and renders PNG and SVG images into `build/render/<name>/`. Requires Docker.

```sh
./scripts/render.sh diagrams/render-pipeline.cdsl
```

Leave out `theme default` in rendered workspaces. The Structurizr cloud theme host is retired, so `theme default` breaks export.

## Development

```sh
cargo test --workspace
```

The library is in `packages/diagrammer`, the CLI in `apps/diagrammer-cli`. See `docs/tooling.md` for `mise` tasks and dev tooling.
