use c5::{canonicalize, parse_cdsl, parse_official, print_cdsl, print_official};

#[test]
fn cdsl_multibyte_utf8_round_trip() {
    let cdsl = "\
// Leading comment — café 🚀 日本語
ws Café — Platform | Architecture overview — résumé 🚀
group Team — Zürich
  p a—b: \"User — café\" #external, café, 🚀 | Primary user — overview
  p a—: Edge — User // inline — 🚀
  sys c: Core — Service #prod—eu, 日本語 | Handles requests — fast
    ct web: Frontend [Next.js — App Router] #ui—é | Serves UI 🚀
env Preview — Staging
  node n: Vercel [Preview — staging branch] (2) #edge—🚀 | Hosts preview
    inst web
a—b -> c [HTTPS — TLS 1.3] #sync—call | Sends — data
a—b->c [gRPC — v2] | Tight arrow — check
a—->c | Adjacent em-dash arrow
a—b -/> c
";

    let ws = parse_cdsl(cdsl).expect("parse_cdsl failed on multi-byte UTF-8 input");
    let canon = canonicalize(&ws);

    let official = print_official(&ws);
    let reparsed_official =
        parse_official(&official).expect("parse_official failed on printed UTF-8 DSL");
    assert_eq!(canonicalize(&reparsed_official), canon);

    let cdsl_back = print_cdsl(&reparsed_official);
    let reparsed_cdsl = parse_cdsl(&cdsl_back).expect("reparse print_cdsl failed on UTF-8");
    assert_eq!(canonicalize(&reparsed_cdsl), canon);

    let env = ws
        .elements
        .iter()
        .find(|el| el.name == "Preview — Staging")
        .expect("deployment environment missing");
    assert_eq!(
        env.children[0].technology.as_deref(),
        Some("Preview — staging branch")
    );
    assert_eq!(ws.relationships.len(), 3);
    assert_eq!(ws.relationships[0].source.as_deref(), Some("a—b"));
    assert_eq!(ws.relationships[1].source.as_deref(), Some("a—b"));
    assert_eq!(ws.relationships[2].source.as_deref(), Some("a—"));
}

#[test]
fn official_dsl_multibyte_utf8_round_trip() {
    let dsl = r#"
/* Block comment — café 🚀 日本語 */
# Hash comment — résumé
workspace "Café — Platform" "Description — 🚀" {
    // Line comment — Zürich
    model {
        u = person "User — café" "Description — 日本語" "café,🚀"
        s = softwareSystem "Core — System" "Handles — work" {
            web = container "Web — App" "UI — layer" "Preview — staging branch"
        }
        u -> s "Calls — API" "HTTPS — TLS"
    }
}
"#;

    let ws = parse_official(dsl).expect("parse_official failed on multi-byte UTF-8 input");
    let canon = canonicalize(&ws);

    let cdsl = print_cdsl(&ws);
    let reparsed_cdsl = parse_cdsl(&cdsl).expect("parse_cdsl failed on printed UTF-8 CDSL");
    assert_eq!(canonicalize(&reparsed_cdsl), canon);

    assert!(parse_cdsl("node n: Vercel [Preview — staging branch\n").is_err());
    assert!(parse_official("workspace \"Café — \n").is_err());
}
