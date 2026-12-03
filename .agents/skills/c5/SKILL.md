---
name: c5
description: Read, write, edit, validate, and convert C5 (.cdsl) architecture diagrams and Structurizr C4 (.dsl) workspaces. Use when creating or modifying .cdsl files, translating between .dsl and .cdsl, or working with C5 syntax, views, styles, and deployments.
---

# C5

C5 (`.cdsl`) is a line-oriented, indentation-based syntax for Structurizr C4 architecture models. Read [references/reference.md](references/reference.md) for the complete grammar, every keyword, permitted children, style attributes, and worked examples.

## File structure

A `.cdsl` file starts implicitly in `model` scope. Top-level section headers sit at column 0 and do not indent their body:

- `ws [name] [| description]` or `ws extends <file|url>` is optional at the top of the file.
- `model` returns to model scope after another top-level section.
- `views` starts view definitions, `theme`, `terms`, and view `props`.
- `styles`, `styles light`, and `styles dark` define visual rules for tags.
- `cfg` configures workspace `scope`, `vis`, `users`, and `props`.

Use consistent indentation across the whole file. Two spaces per level is the canonical style emitted by `c5 compact`. Never mix tabs and spaces on the same line or across lines, and align every dedent to an outer indent level.

Comments begin with `//` at the start of a line or after whitespace. URLs like `https://example.com` do not trigger a comment because no whitespace precedes `//`. A `| description` consumes the rest of the line literally, so do not put a `//` comment after `|`.

## Reading `.cdsl` diagrams

Follow these rules to reconstruct the exact C4 model from a `.cdsl` file:

1. **Trace nesting by indentation.** `sys` holds `ct`, `ct` holds `comp`, and `env` holds `dg`, `node`, `infra`, and `inst`. `group` draws a named boundary around siblings without changing their C4 level.
2. **Resolve identifiers.** `id: Display Name` sets an explicit identifier. A single bare identifier word without a colon, such as `p User` or `sys Store`, binds both the identifier and the display name. A multi-word unquoted name or quoted name without `id:` has no identifier and cannot be targeted by relationships or views.
3. **Check identifier scoping.** Identifiers are flat by default. When `!ids hier` appears in the workspace or model, reference child elements with dot paths such as `Store.Web` or `Store.API.auth`.
4. **Read inline slots in order.** Declaration headers follow `<kind> [id:] <name> [[tech]] [(instances)] [#tags] [| description]`. Any slot after the name is optional and may also appear on an indented child line (`[tech]`, `(instances)`, `#tags`, `| description`, `url`, `props`, `persp`).
5. **Expand relationships.** `a,b -> c,d` creates the Cartesian product of relationships from every source to every target. An indented `-> dst` inside an element uses that element as the implicit source. `--arch->` applies a relationship archetype from `arch`. `relId: a -> b` assigns a relationship ID for `!rel` or `dyn` views. Inside `env`, `a -/> b` removes an automatically replicated relationship between deployed instances.
6. **Check views and defaults.** Omitting `views` lets Structurizr generate default views. Inside `views`, `*` includes everything in scope, `*?` uses reluctant include, `+` adds elements or expressions, `-` excludes them, and `tb`, `lr`, `bt`, `rl`, or `auto` enables auto-layout. Defining a `flt` view hides its base view unless you also add an include-all filtered view.

## Writing new `.cdsl` diagrams

Build the file in top-to-bottom order: `ws`, directives, `arch`, elements, static relationships, `env` deployments, `views`, `styles`, `cfg`.

```text
ws Shop | Online storefront
p customer: Customer | Places orders
sys store: Store | Manages products and orders
  ct web: Web App [React] | Storefront UI
  ct api: API [Rust] | Order and catalog API
  ct db: Database [PostgreSQL] #Database | Stores orders
customer -> web [HTTPS] | Uses
web -> api [JSON] | Calls
api -> db [SQL] | Reads and writes

views
ctx store SystemContext * lr
ct store Containers * lr

styles
el Person: shape Person bg #08427b color #fff
el Container: bg #438dd5 color #fff
el Database: shape Cylinder bg #1168bd color #fff
```

Follow these conventions when authoring diagrams:

- **Give every referenced element an ID.** Use bare names for single words (`p Shopper`, `sys Store`) and `id: Name` for multi-word names (`ct api: Order API [Go]`). Add `!ids hier` when multiple systems reuse short container names like `Web`, `API`, or `DB`.
- **Keep relationships compact.** Group relationships after the elements they connect, or indent `-> dst` under the source when each element owns a small set of outgoing calls. Collapse shared edges with comma lists like `web,mobile -> api [HTTPS] | Calls`.
- **Put static relationships before `env` blocks.** Structurizr replicates static relationships onto deployed instances (`inst`) only when you declare static relationships before the deployment environment.
- **Quote text containing syntax characters.** Wrap a name or value in double quotes when it contains `:`, `[`, `]`, `(`, `)`, `#`, `,`, `|`, or `->`. Quote view expressions (`+"element.tag==Core"`, `-"* -> audit"`), inline `cust` titles, and multi-word `dep` environment names.
- **Match views to the questions the diagram answers.** Pair `ctx` for system context, `ct` for containers, `comp` for components, `dyn` for runtime flows, and `dep` for infrastructure. Include a layout direction (`lr` or `tb`) on static and dynamic views. Do not put `autoLayout` (`lr`, `tb`, `bt`, `rl`, `auto`) on a base view referenced by `flt`, because Structurizr rejects auto-layout on filtered base views.
- **Avoid `theme default`.** The Structurizr cloud theme host is retired, so `theme default` breaks export. Style default C4 tags (`Person`, `Software System`, `Container`, `Component`, `Database`, `Relationship`) directly in `styles` instead.

## Editing existing `.cdsl` diagrams

1. **Preserve local conventions.** Keep the file's existing indentation width, `!ids hier` vs flat identifier style, and relationship placement.
2. **Update every reference on renames.** When changing an element ID, update all `->` and `-/>` endpoints, `inst` targets, `!el` and `!rel` selectors, view scopes (`ctx`, `ct`, `comp`, `dyn`, `dep`), `+` and `-` view filters, and `anim` steps.
3. **Check view coverage after structural edits.** Views using `*` pick up new elements in scope automatically. Views using explicit `+` lists or `dyn` steps require manual updates when adding or removing elements.
4. **Reuse built-in tags before adding custom ones.** Every element already carries `Element` plus its C4 kind tag (`Person`, `Software System`, `Container`, `Component`, `Deployment Node`, `Infrastructure Node`). Every relationship carries `Relationship`. Add `#Tag` only for roles or styles those built-in tags do not express, such as `#Database`, `#Queue`, `#External`, or `#Async`.
5. **Start from `c5 compact` when migrating `.dsl`.** Run `c5 compact <file.dsl>` to produce canonical `.cdsl`, then edit the result instead of translating by hand.

## Validating, converting, and rendering

Run `c5` after every edit to catch syntax and structural errors early:

```sh
c5 check path/to/diagram.cdsl
c5 expand path/to/diagram.cdsl
c5 compact path/to/workspace.dsl
c5 verify examples
c5 watch path/to/diagram.cdsl -o workspace.dsl
```

- `c5 check <file>` parses `.cdsl` or `.dsl` and prints element, deployment instance, relationship, and view counts.
- `c5 expand <file|->` prints official Structurizr `.dsl` to stdout. Use `-` to read from stdin.
- `c5 compact <file|->` prints `.cdsl` to stdout. Use `-` to read from stdin.
- `c5 verify <dir>` checks every `.cdsl` and `.dsl` pair in a directory for semantic equivalence and round-trip fidelity both ways.
- `c5 watch <file.cdsl> [-o <output.dsl>]` re-expands on save for live preview.

`c5 check` validates C5 syntax. To validate Structurizr semantics such as unresolved identifiers, deployment replication, and view rules, validate the expanded `.dsl` with Structurizr or render through Docker:

```sh
docker run --rm -v "$PWD:/usr/local/structurizr" c5 validate -w path/to/diagram.cdsl
./scripts/render.sh path/to/diagram.cdsl
```

## Reference

Consult [references/reference.md](references/reference.md) whenever you need exact syntax for archetypes (`arch`), selectors (`!el`, `!els`, `!rel`, `!rels`), perspectives (`persp`), health checks (`hc`), dynamic ordering (`dyn`), filtered views (`flt`), custom or image views (`cust`, `img`), style attributes (`el <tag>:`, `rel <tag>:`), terminology (`terms`), configuration (`cfg`), or directives (`!inc`, `!ids`, `!imp`, `!docs`, `!adrs`, `!comps`, `!script`, `!plugin`).
