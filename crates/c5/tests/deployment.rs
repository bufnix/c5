use c5::{canonicalize, parse_cdsl, parse_official, print_cdsl, print_official};

#[test]
fn static_relationships_precede_deployment_environments() {
    let cdsl = "\
ws DeployOrder
p user: User
sys app: App
  ct web: Web
    comp api: API
  ct db: DB
sys ext: External
user -> api [HTTPS] | Uses
rStatic: api -> db [SQL] | Queries
app -> ext [HTTPS] | Calls
user -/> ext
!el web
  -> db | Direct
!rel rStatic
  #critical
env Prod
  node appHost: App Host
    infra lb: Load Balancer
    inst webInst: web
    inst dbInst: db
  node extHost: External Host
    inst extInst: ext
rDep: lb -> webInst [HTTPS] | Routes
appHost -> extHost [VPN] | Connects
webInst -> extInst [HTTPS] | Reaches
webInst -/> dbInst
!el lb
  #edge
!rel rDep
  #ingress
!els element.type==Container
  #runtime
views
dep app Prod ProdDeploy * lr
";

    let ws = parse_cdsl(cdsl).expect("parse_cdsl failed");
    let canon = canonicalize(&ws);

    let dsl = print_official(&ws);
    let env_pos = dsl
        .find("deploymentEnvironment \"Prod\"")
        .expect("deploymentEnvironment missing");

    for static_stmt in [
        "user -> api",
        "rStatic = api -> db",
        "app -> ext",
        "user -/> ext",
        "!element web",
        "!relationship rStatic",
    ] {
        let pos = dsl
            .find(static_stmt)
            .unwrap_or_else(|| panic!("missing static statement `{static_stmt}` in:\n{dsl}"));
        assert!(
            pos < env_pos,
            "expected `{static_stmt}` before deploymentEnvironment in:\n{dsl}"
        );
    }

    for deployment_stmt in [
        "rDep = lb -> webInst",
        "appHost -> extHost",
        "webInst -> extInst",
        "webInst -/> dbInst",
        "!element lb",
        "!relationship rDep",
        "!elements \"element.type==Container\"",
    ] {
        let pos = dsl.find(deployment_stmt).unwrap_or_else(|| {
            panic!("missing deployment statement `{deployment_stmt}` in:\n{dsl}")
        });
        assert!(
            pos > env_pos,
            "expected `{deployment_stmt}` after deploymentEnvironment in:\n{dsl}"
        );
    }

    let reparsed_dsl = parse_official(&dsl).expect("parse_official failed");
    assert_eq!(canonicalize(&reparsed_dsl), canon);

    let cdsl_back = print_cdsl(&reparsed_dsl);
    let reparsed_cdsl = parse_cdsl(&cdsl_back).expect("reparse print_cdsl failed");
    assert_eq!(canonicalize(&reparsed_cdsl), canon);
}

#[test]
fn hierarchical_deployment_relationships_stay_after_environment() {
    let cdsl = "\
ws HierDeploy
!ids hier
sys app: App
  ct web: Web
  ct db: DB
app.web -> app.db [SQL] | Reads
env Live
  node web: Web Node
    infra lb: LB
    inst webInst: app.web
  node db: DB Node
    inst dbInst: app.db
Live.web.lb -> Live.web.webInst [HTTPS] | Routes
Live.web -> Live.db [TCP] | Links
Live.web.webInst -/> Live.db.dbInst
";

    let ws = parse_cdsl(cdsl).expect("parse_cdsl failed");
    let canon = canonicalize(&ws);

    let dsl = print_official(&ws);
    let env_pos = dsl
        .find("deploymentEnvironment \"Live\"")
        .expect("deploymentEnvironment missing");

    let static_pos = dsl
        .find("app.web -> app.db")
        .expect("missing static relationship");
    assert!(static_pos < env_pos, "static rel after env in:\n{dsl}");

    for deployment_stmt in [
        "Live.web.lb -> Live.web.webInst",
        "Live.web -> Live.db",
        "Live.web.webInst -/> Live.db.dbInst",
    ] {
        let pos = dsl
            .find(deployment_stmt)
            .unwrap_or_else(|| panic!("missing `{deployment_stmt}` in:\n{dsl}"));
        assert!(
            pos > env_pos,
            "expected `{deployment_stmt}` after deploymentEnvironment in:\n{dsl}"
        );
    }

    let reparsed_dsl = parse_official(&dsl).expect("parse_official failed");
    assert_eq!(canonicalize(&reparsed_dsl), canon);

    let cdsl_back = print_cdsl(&reparsed_dsl);
    let reparsed_cdsl = parse_cdsl(&cdsl_back).expect("reparse print_cdsl failed");
    assert_eq!(canonicalize(&reparsed_cdsl), canon);
}
