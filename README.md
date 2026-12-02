# C5

A transpiler between Structurizr DSL for C4 diagrams and C5, the Compact Context Container Component Code model. Write architecture models in a compact, token-efficient `.cdsl` syntax, or convert existing `.dsl` workspaces back and forth.

See [`docs/reference.md`](docs/reference.md) for the C5 language reference, [`docs/reference.html`](docs/reference.html) for the side-by-side C4 comparison, and [`examples/`](examples/) for paired `.dsl` and `.cdsl` workspaces.

<table>
<tr>
<th>C4 <code>.dsl</code></th>
<th>C5 <code>.cdsl</code></th>
</tr>
<tr>
<td valign="top">

```dsl
workspace "Shop" {
    model {
        User = person "User"
        Store = softwareSystem "Store" {
            web = container "Web App" "" "React"
            api = container "API" "" "Rust"
            db = container "Database" "" "PostgreSQL" "Database"
        }
        User -> web "Uses" "HTTPS"
        web -> api "Calls" "JSON"
        api -> db "Reads/writes" "SQL"
    }
    views {
        container Store "Containers" {
            include *
            autoLayout lr
        }
        styles {
            element "Person" {
                shape Person
                background #08427b
                color #ffffff
            }
            element "Container" {
                background #438dd5
                color #ffffff
            }
            element "Database" {
                shape Cylinder
                background #1168bd
                color #ffffff
            }
        }
    }
}
```

</td>
<td valign="top">

```text
ws Shop
p User
sys Store
  ct web: Web App [React]
  ct api: API [Rust]
  ct db: Database [PostgreSQL] #Database
User -> web [HTTPS] | Uses
web -> api [JSON] | Calls
api -> db [SQL] | Reads/writes

views
ct Store Containers * lr

styles
el Person: shape Person bg #08427b color #fff
el Container: bg #438dd5 color #fff
el Database: shape Cylinder bg #1168bd color #fff
```

</td>
</tr>
</table>

![Rendered Store container diagram](docs/example.png)

## Building and installing from source

```sh
cargo install --path crates/c5-cli
```

To build without installing, run `cargo build --release -p c5-cli`, which writes `target/release/c5`.

## Usage

```sh
c5 expand examples/02-microservices.cdsl
c5 compact examples/02-microservices.dsl
c5 check examples/03-big-bank.dsl
c5 verify examples
```

- `expand <file|->` transpiles `.cdsl` to Structurizr `.dsl` on stdout.
- `compact <file|->` transpiles Structurizr `.dsl` to `.cdsl` on stdout.
- `check <file>` parses a `.cdsl` or `.dsl` file and prints element, relationship, and view counts.
- `verify <dir>` checks each `.cdsl` and `.dsl` pair for equivalence and round-trips both ways.
- `watch <file.cdsl> [-o <output.dsl>]` expands a `.cdsl` file to `workspace.dsl` (or the `-o` path) and re-expands on save.

## Docker CLI

`Dockerfile` packages `c5` with Structurizr built from its Apache-2.0 source repository. Passing `-w <file.cdsl>` or `-w -` to any Structurizr command expands the input to `.dsl` first. `local` expands and watches one or more `.cdsl` files into a temporary directory cleaned up on exit (enabling multi-workspace mode automatically when 2+ `.cdsl` files are present) and enables browser auto-refresh.

```sh
docker build -t c5 .
docker run --rm -it -p 8080:8080 -v "$PWD:/usr/local/structurizr:ro" c5 local
docker run --rm -it -p 8080:8080 -v "$PWD:/usr/local/structurizr:ro" c5 local smm.cdsl
docker run --rm -v "$PWD:/usr/local/structurizr" c5 validate -w diagrams/render-pipeline.cdsl
docker run --rm -v "$PWD:/usr/local/structurizr" c5 export -w diagrams/render-pipeline.cdsl -f plantuml -o build/puml
docker run --rm -i c5 validate -w - < diagrams/render-pipeline.cdsl
docker run --rm -i c5 compact - < examples/01-getting-started.dsl
```

## Rendering

`scripts/render.sh` expands a `.cdsl` file, validates it with Structurizr, exports PlantUML and a static site, and renders PNG and SVG images into `build/render/<name>/`. Requires Docker.

```sh
./scripts/render.sh diagrams/render-pipeline.cdsl
```

Leave out `theme default` in rendered workspaces. The Structurizr cloud theme host is retired, so `theme default` breaks export.
