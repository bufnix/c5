# C5 language reference

C5 (`.cdsl`) is a line-oriented, indentation-based syntax for C4 architecture models. Files start in `model` scope. Top-level sections (`model`, `views`, `styles`, `cfg`) sit at column 0. Comments start with `//`.

## Model and structure

### `ws`

Top-level workspace header. Equivalent to C4 `workspace`. Optional when the workspace is unnamed and does not extend another workspace.

```text
ws [name] [| description]
  // optional indented props, !ids, !docs, !adrs

ws extends <file|url>
```

Permitted children: `| description`, `props`, `!ids`, `!docs`, `!adrs`.

Example:

```text
ws Shop | Online storefront
p customer: Customer | Places orders
sys store: Store | Manages products and orders
customer -> store [HTTPS] | Uses

views
ctx store SystemContext * lr
```

![Workspace system context diagram](reference/workspace.png)

### `model`

Switches back into model scope. Equivalent to C4 `model`. Files start in model scope implicitly, so this header is only needed after another section.

```text
model
p User
sys System
```

Permitted children: `!ids`, `arch`, `group`, `p`, `sys`, `env`, `el`, `->`, `-/>`.

### `arch`

Defines reusable element or relationship archetypes with default descriptions, technology, tags, properties, and perspectives. Equivalent to C4 `archetypes`.

```text
arch
  <p|sys|ct|comp|node|infra|el|rel> <id>: [name] [[tech]] [#tags] [| description]
    // optional indented | desc, [tech], #tags, url, props, persp
```

```text
arch
  ct database: [PostgreSQL] #Database
  rel https: [HTTPS] #Synchronous
```

### `group`

Groups sibling elements inside a named visual boundary at the same C4 abstraction level. Equivalent to C4 `group`. Groups can nest. Inside `comp`, `group <name>` also assigns the component to a group.

```text
group <name>
  ...

comp Component Name
  group Group Name
```

Example:

```text
ws Enterprise
p user: Customer
group Core
  sys store: Store
  sys billing: Billing
sys mail: Email Service
user -> store | Shops
store -> billing | Charges
store -> mail | Sends receipts

views
land Overview * lr
```

![Grouped system landscape diagram](reference/group.png)

### `p`

Defines a person (user, actor, role, or persona). Equivalent to C4 `person`. Adds default tags `Element` and `Person`.

```text
p [id:] <name> [#tags] [| description]
  ...
```

A single-word name without `id:` binds both the identifier and display name (`p User`).

Permitted children: `| desc`, `#tags`, `url`, `props`, `persp`, `->`.

```text
p customer: Banking Customer #External | A bank user.
```

### `sys`

Defines a software system. Equivalent to C4 `softwareSystem`. Adds default tags `Element` and `Software System`.

```text
sys [id:] <name> [#tags] [| description]
  ...
```

Permitted children: `!docs`, `!adrs`, `group`, `ct`, `| desc`, `#tags`, `url`, `props`, `persp`, `->`.

```text
sys ibs: Internet Banking #Internal | Core banking.
```

### `ct`

Defines a container inside a software system. Equivalent to C4 `container`. Adds default tags `Element` and `Container`.

```text
ct [id:] <name> [[tech]] [#tags] [| description]
  ...
```

Permitted children: `!docs`, `!adrs`, `group`, `comp`, `!comps`, `| desc`, `[tech]`, `#tags`, `url`, `props`, `persp`, `->`.

Example:

```text
ws Shop
p user: Customer
sys store: Store
  ct web: Web App [React] | Storefront UI
  ct api: API [Rust] | Order and catalog API
  ct db: Database [PostgreSQL] #Database | Stores orders
user -> web [HTTPS] | Uses
web -> api [JSON] | Calls
api -> db [SQL] | Reads and writes

views
ct store Containers * lr
```

![Container diagram](reference/containers.png)

### `comp`

Defines a component inside a container. Equivalent to C4 `component`. Adds default tags `Element` and `Component`.

```text
comp [id:] <name> [[tech]] [#tags] [| description]
  ...
```

Permitted children: `!docs`, `!adrs`, `| desc`, `[tech]`, `#tags`, `url`, `props`, `persp`, `group`, `->`.

Example:

```text
ws Shop
sys store: Store
  ct web: Web App [React]
  ct api: API [Rust]
    comp auth: Auth [Middleware] | Verifies tokens
    comp orders: Orders [Handler] | Creates orders
    comp repo: Repository [SQLx] | Runs queries
  ct db: Database [PostgreSQL]
web -> auth [HTTPS] | Authenticates
auth -> orders | Forwards request
orders -> repo | Saves order
repo -> db [SQL] | Inserts row

views
comp api Components * lr
```

![Component diagram](reference/components.png)

## Deployment

### `env`

Defines a deployment environment such as Development, Staging, or Live. Equivalent to C4 `deploymentEnvironment`.

```text
env [id:] <name>
  ...
```

Permitted children: `group`, `dg`, `node`, `->`, `-/>`.

### `dg`

Defines a named deployment group to scope automatic relationship replication between deployed instances. Equivalent to C4 `deploymentGroup`.

```text
dg [id:] <name>
```

```text
dg dg1: Primary
```

### `node`

Defines a deployment node (host, cloud region, cluster, VM, or container runtime). Equivalent to C4 `deploymentNode`. Nodes can nest. Adds default tags `Element` and `Deployment Node`.

```text
node [id:] <name> [[tech]] [(instances)] [#tags] [| description]
  ...
```

Permitted children: `group`, `node`, `infra`, `inst`, `->`, `| desc`, `[tech]`, `(instances)`, `#tags`, `url`, `props`, `persp`.

### `infra`

Defines an infrastructure node (load balancer, firewall, DNS, CDN). Equivalent to C4 `infrastructureNode`. Adds default tags `Element` and `Infrastructure Node`.

```text
infra [id:] <name> [[tech]] [#tags] [| description]
  ...
```

Permitted children: `->`, `| desc`, `[tech]`, `#tags`, `url`, `props`, `persp`.

### `inst`

Deploys an instance of a software system or container onto the parent deployment node. Equivalent to C4 `softwareSystemInstance`, `containerInstance`, and `instanceOf`. Multiple deployment groups are comma-separated inside parentheses (`(dg1,dg2)`).

```text
inst [alias:] <identifier> [(deploymentGroups)] [#tags]
  ...
```

Permitted children: `->`, `| desc`, `#tags`, `url`, `props`, `persp`, `hc`.

### `hc`

Defines an HTTP health check on a software system or container instance. Equivalent to C4 `healthCheck`. Defaults: interval 60 seconds, timeout 0 ms.

```text
hc <name> <url> [interval] [timeout]
```

```text
hc HTTP https://shop.example.com/health 30 5000
```

Deployment example combining `env`, `dg`, `node`, `infra`, `inst`, and `dep`:

```text
ws Shop
!ids hier
sys Store
  ct Web [React]
  ct API [Rust]
  ct DB [PostgreSQL]
  Web -> API [HTTPS] | Calls
  API -> DB [SQL] | Queries
env Live
  dg dg1: Primary
  node AWS [AWS Cloud]
    infra ALB [AWS ALB] | Routes traffic
    node AppCluster [AWS ECS] (2..6)
      inst webInst: Store.Web (dg1)
      inst apiInst: Store.API (dg1)
    node RDS [AWS RDS]
      inst Store.DB (dg1)
  ALB -> webInst [HTTPS] | Forwards

views
dep Store Live LiveDeploy * tb
```

![Deployment diagram](reference/deployment.png)

### `el`

Defines a custom element outside the C4 model. Equivalent to C4 custom `element`. Adds default tag `Element`. The `[metadata]` slot holds custom element metadata.

```text
el [id:] <name> [[metadata]] [#tags] [| description]
  ...
```

Permitted children: `| desc`, `#tags`, `url`, `props`, `persp`, `->`.

Example:

```text
ws Messaging
el producer: Order Service [Producer] | Emits order events
el queue: Order Queue [RabbitMQ] | Buffers messages
el consumer: Billing Worker [Consumer] | Processes charges
producer -> queue [AMQP] | Publishes
queue -> consumer [AMQP] | Delivers

views
cust QueueFlow "Event Pipeline" * lr
```

![Custom element diagram](reference/custom.png)

## Relationships and properties

### `->`

Defines uni-directional relationships between elements. Equivalent to C4 `->`. Supports explicit relationship IDs (`relId: a -> b`), archetype arrows (`--arch->`), implicit source inside an element block (`-> dst`), and comma-separated Cartesian fan-out / fan-in (`a,b -> c,d`).

```text
[relId:] <src[,src...]> -> <dst[,dst...]> [[tech]] [#tags] [| description]
  ...
<src> --<arch>-> <dst> [[tech]] [#tags] [| description]
-> <dst[,dst...]> [[tech]] [#tags] [| description]
```

Permitted children: `#tags`, `url`, `props`, `persp`.

Example:

```text
ws Auth
sys Platform
  ct spa: Web SPA [TypeScript]
  ct mobile: Mobile App [Swift]
  ct signin: Sign-In API [Go]
  ct accounts: Accounts API [Go]
spa,mobile -> signin,accounts [JSON/HTTPS] | Calls

views
ct Platform Containers * lr
```

![Cartesian fan-out relationships diagram](reference/relationships.png)

### `-/>`

Removes an automatically replicated relationship between instances inside a deployment environment. Equivalent to C4 `-/>`. Supports comma-separated lists.

```text
<src[,src...]> -/> <dst[,dst...]>
```

### `#Tag`

Adds one or more tags to an element or relationship. Equivalent to C4 `tag` and `tags`. Usable inline on a declaration or on an indented child line. Commas separate multiple tags.

```text
#Database
#Internal, Synchronous
```

### `| text`

Sets the description on an element, workspace, or view. Equivalent to C4 `description`. Usable inline at the end of a header or on an indented child line. Text runs to the end of the line without quotes.

```text
| Delivers static content and SPA.
```

### `[tech]`

Sets the technology on a container, component, deployment node, infrastructure node, or relationship. Equivalent to C4 `technology`. Usable inline in the header or on an indented child line.

```text
[Java and Spring MVC]
```

### `(n..m)`

Sets the static instance count or cardinality range (`0..1`, `1..N`, `4`) on a deployment node. Equivalent to C4 `instances`. Usable inline on `node` or on an indented child line.

```text
(4)
(1..N)
```

### `url`

Attaches a reference URL to an element or relationship. Equivalent to C4 `url`.

```text
url https://example.com
```

### `props`

Defines arbitrary name/value metadata pairs on workspaces, elements, relationships, views, styles, or configuration. Equivalent to C4 `properties`. The first token is the key (quote it if it contains spaces); the rest of the line is the value.

```text
props
  owner Platform Team
  tier 1
```

### `persp`

Defines named architectural perspectives (Security, Cost, Availability) on an element or relationship. Equivalent to C4 `perspectives`.

```text
persp
  Security High | Encrypted with TLS 1.3
  Availability
    | Multi-AZ active-active deployment
    val 99.99%
    url https://status.example.com
```

## Selection and extension

### `!el`

Locates a previously defined element (or canonical name from an extended workspace) to append children, tags, or properties. Equivalent to C4 `!element`.

```text
!el <identifier>
  ...

!el <id>: <canonical name>
  ...
```

### `!els`

Selects multiple elements via an element expression for bulk updates. Equivalent to C4 `!elements`.

```text
!els <expression>
  ...
```

Permitted children: `->`, `#tags`, `url`, `props`, `persp`.

### `!rel`

Locates a previously defined relationship by identifier or canonical name to attach tags, URL, properties, or perspectives. Equivalent to C4 `!relationship`.

```text
!rel <identifier>
  ...

!rel <id>: <canonical name>
  ...
```

### `!rels`

Selects multiple relationships via a relationship expression for bulk updates. Equivalent to C4 `!relationships`.

```text
!rels <expression>
  ...
```

Permitted children: `#tags`, `url`, `props`, `persp`.

## Views

### `views`

Switches into view-definition mode at column 0. Equivalent to C4 `views`. Omitting `views` generates default views automatically.

```text
views
ctx ibs SystemContext * lr
ct ibs Containers * lr
```

Permitted statements: `land`, `ctx`, `ct`, `comp`, `flt`, `dyn`, `dep`, `cust`, `img`, `theme`, `terms`, `props`.

### `land`

Defines a System Landscape view across people and software systems. Equivalent to C4 `systemLandscape`.

```text
land [key] [view_ops...] [| description]
  ...
```

```text
land Overview * lr | All enterprise systems
```

See the [`group`](#group) example above for a rendered `land` view.

### `ctx`

Defines a System Context view scoped to a software system. Equivalent to C4 `systemContext`.

```text
ctx <sysId> [key] [view_ops...] [| description]
  ...
```

```text
ctx store SystemContext * lr
```

See the [`ws`](#ws) example above for a rendered `ctx` view.

### `ct` (view)

Defines a Container view for a software system. Equivalent to C4 `container` view.

```text
ct <sysId> [key] [view_ops...] [| description]
  ...
```

```text
ct store Containers * lr
```

See the [`ct`](#ct) example above for a rendered container view.

### `comp` (view)

Defines a Component view for a container. Equivalent to C4 `component` view.

```text
comp <ctId> [key] [view_ops...] [| description]
  ...
```

```text
comp api Components * lr
```

See the [`comp`](#comp) example above for a rendered component view.

### `flt`

Defines a tag-filtered projection on top of a base static view. Equivalent to C4 `filtered` view. Use `+#tags` to include or `-#tags` to exclude. Defining a filtered view hides the base view unless you also add an include-all filtered view. The base view must not enable `autoLayout`.

```text
flt <baseKey> [key] (+|-)#tags [| description]
  ...
```

Permitted children: `def`, `title`, `| desc`, `props`.

Example:

```text
ws Shop
p user: Customer
sys store: Store
  ct web: Web App [React]
  ct api: API [Rust]
  ct db: Database [PostgreSQL] #Database
user -> web [HTTPS] | Uses
web -> api [JSON] | Calls
api -> db [SQL] | Queries

views
ct store AllContainers *
flt AllContainers NoDB -#Database | Without database
```

### `dyn`

Defines a runtime interaction sequence scoped to `*`, a software system, or a container. Equivalent to C4 `dynamic` view. Steps support optional explicit ordering (`1:`, `1.1:`) and relationship ID references.

```text
dyn <*|sysId|ctId> [key] [layout] [def] [| description]
  [order:] <src> -> <dst> [[tech]] [| description]
  [order:] <relId> [| description]
```

Example:

```text
ws Shop
p user: Customer
sys store: Store
  ct web: Web App [React]
  ct api: API [Rust]
  ct db: Database [PostgreSQL]
user -> web [HTTPS] | Uses
web -> api [JSON] | Calls
api -> db [SQL] | Queries

views
dyn store Checkout lr | Order checkout flow
  user -> web [HTTPS] | Submits cart
  web -> api [JSON] | Creates order
  api -> db [SQL] | Inserts row
```

![Dynamic checkout sequence diagram](reference/dynamic.png)

### `dep`

Defines a Deployment view for a scope (`*` or a software system) and deployment environment. Equivalent to C4 `deployment` view. Quote the environment name only if it contains spaces.

```text
dep <*|sysId> <environment> [key] [view_ops...] [| description]
  ...
```

```text
dep Store Live LiveDeploy * tb
```

See the [Deployment](#deployment) example above for a rendered `dep` view.

### `cust`

Defines a Custom view containing custom elements (`el`). Equivalent to C4 `custom` view. Quote the title when inline, or set it via an indented `title` line.

```text
cust [key] ["title"] [view_ops...] [| description]
  ...
```

```text
cust QueueFlow "Event Pipeline" * lr
```

See the [`el`](#el) example above for a rendered `cust` view.

### `img`

Embeds an external or rendered diagram (PlantUML, Mermaid, Kroki, or static image) scoped to `*` or an element. Equivalent to C4 `image` view.

```text
img <*|elementId> [key] <puml|mmd|img> <src> [| description]
img <*|elementId> [key] kroki <fmt> <src> [| description]
  title Sequence
```

### `*`, `*?`, `+`

Includes elements, wildcards (`*` or reluctant `*?`), or expressions in a view. Equivalent to C4 `include`. Valid inline on the view header or as indented child lines.

```text
*
*?
+user system
+"element.tag==Core"
+"->system->"
```

### `-`

Excludes elements or relationships from a view. Equivalent to C4 `exclude`. Valid inline on the view header (`ctx ibs * -legacy lr`) or on indented child lines.

```text
-legacy admin
-"element.tag==Deprecated"
-"* -> audit"
-"source -> destination"
```

### `tb`, `lr`, `bt`, `rl`, `auto`

Enables automatic layout with optional direction (`tb`, `bt`, `lr`, `rl`; `auto` uses Structurizr's default), rank separation (default 300), and node separation (default 300). Equivalent to C4 `autoLayout`. Valid inline on the view header or as a child line.

```text
auto
lr
tb 250 150
```

### `def`

Marks the enclosing view as the default view shown when opening the workspace. Equivalent to C4 `default`. Usable inline on the view header or as a child line.

```text
ctx store Main * lr def
```

### `anim`

Defines progressive reveal steps for a view, one step per indented line. Equivalent to C4 `animation`.

```text
anim
  customer ibs
  mf email
```

### `title`

Overrides the rendered title of a view. Equivalent to C4 `title`. Unquoted to the end of the line.

```text
title Internet Banking Context
```

## Styles, themes, and terminology

### `styles`

Flat top-level section at column 0 for element and relationship visual styles. Equivalent to C4 `styles`.

```text
styles
el Person: shape Person bg #08427b color #fff
rel Async: style dashed
```

### `styles light` and `styles dark`

Scopes style rules to light mode or dark mode. Equivalent to C4 `light` and `dark` inside `styles`. Also accepted as indented `light` / `dark` blocks inside `styles`.

```text
styles light
el Person: bg #08427b color #fff

styles dark
el Person: bg #1e3a5f color #f8fafc
```

### `el <tag>:`

Visual style rule for elements matching a tag. Equivalent to C4 `element` style. All attributes are optional space-separated `key value` pairs. Three-digit hex colors (`#fff`) expand to six-digit hex.

```text
el <tag>: [shape <S>] [icon <ref>] [width <n>] [height <n>]
  [bg <#hex|name>] [color <#hex|name>] [stroke <#hex|name>]
  [sw <1-10>] [fs <n>] [border <solid|dashed|dotted>]
  [opacity <0-100>] [metadata <t|f>] [description <t|f>]
  props
    name value
```

Shorthand keys: `bg` (background), `sw` (strokeWidth), `fs` (fontSize), `t`/`f` (true/false).

### `rel <tag>:`

Visual style rule for relationships matching a tag. Equivalent to C4 `relationship` style. All attributes are optional.

```text
rel <tag>: [thickness <n>] [color <#hex|name>]
  [style <solid|dashed|dotted>] [routing <Direct|Orthogonal|Curved>]
  [jump <t|f>] [fs <n>] [width <n>] [position <0-100>] [opacity <0-100>]
  props
    name value
```

Styles example combining `styles`, `el <tag>:`, and `rel <tag>:`:

```text
ws Shop
p user: Customer
sys store: Store
  ct web: Web App [React]
  ct api: API [Rust]
  ct db: Database [PostgreSQL] #Database
user -> web [HTTPS] | Uses
web -> api [JSON] | Calls
api -> db [SQL] #Async | Replicates

views
ct store Containers * lr

styles
el Person: shape Person bg #08427b color #fff
el Container: bg #438dd5 color #fff
el Database: shape Cylinder bg #1168bd color #fff
rel Async: style dashed thickness 2 color #707070
```

![Styled container diagram](reference/styles.png)

### `theme`

Applies one or more installed, URL-hosted, or local-file themes in order. Equivalent to C4 `theme` and `themes`. Placed inside `views`.

```text
theme <name|url|file> ...
```

### `terms`

Overrides default C4 terminology labels shown on diagrams. Equivalent to C4 `terminology`. Placed inside `views`. Supports both inline and multi-line forms.

```text
terms [p <t>] [sys <t>] [ct <t>] [comp <t>] [node <t>] [infra <t>] [rel <t>] [metadata <style>]
```

Example:

```text
ws Platform
p ops: Operator
sys core: Core Engine
ops -> core | Manages

views
ctx core SystemContext * lr
terms
  p Actor
  sys Platform
```

![Custom terminology diagram](reference/terminology.png)

## Configuration

### `cfg`

Flat top-level section at column 0 for workspace scope, visibility, user permissions, and configuration properties. Equivalent to C4 `configuration`.

```text
cfg
scope sys
vis priv
users
  alice@example.com w
  bob@example.com r
```

Permitted statements: `scope`, `vis`, `users`, `props`.

### `scope`

Sets the workspace scope. Equivalent to C4 `scope`.

```text
scope <land|sys|none>
```

### `vis`

Sets workspace visibility (`priv` for private, `pub` for public). Equivalent to C4 `visibility`.

```text
vis <priv|pub>
```

### `users`

Grants read-only (`r`) or read-write (`w`) access per username or email. Equivalent to C4 `users`.

```text
users
  <username> <r|w>
```

## Directives and extensions

### `!inc`

Includes DSL fragments from another file, directory, or URL. Equivalent to C4 `!include`.

```text
!inc <file|directory|url>
```

### `!ids`

Configures identifier scoping (`hier` for hierarchical, `flat` for flat). Equivalent to C4 `!identifiers`.

```text
!ids <hier|flat>
```

### `!imp`

Configures automatic creation of implied higher-level relationships. Equivalent to C4 `!impliedRelationships`.

```text
!imp <true|false|fqcn>
```

### `!docs`

Attaches Markdown or AsciiDoc documentation to the workspace, a software system, or a container. Equivalent to C4 `!docs`.

```text
!docs <path> [fqcn]
```

### `!adrs`

Attaches architecture decision records to the workspace, a software system, or a container. Equivalent to C4 `!adrs`.

```text
!adrs <path> [type|fqn]
```

### `!comps`

Invokes the Structurizr Java component finder inside a container. Equivalent to C4 `!components`.

```text
!comps
  ...
```

### `!script`

Runs an inline JVM script (`groovy`, `kotlin`, `ruby`, `javascript`) or an external script file. Equivalent to C4 `!script`.

```text
!script <groovy|kotlin|ruby|javascript>
  ...
!script <file>
```

### `!plugin`

Executes a Structurizr Java plugin class, with optional indented `key value` parameters. Equivalent to C4 `!plugin`.

```text
!plugin <fqcn>
  ...
```
