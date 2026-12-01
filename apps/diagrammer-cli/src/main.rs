use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("check") => run_check(&args[1..]),
        Some("cdsl2dsl") => run_cdsl2dsl(&args[1..]),
        Some("dsl2cdsl") => run_dsl2cdsl(&args[1..]),
        Some("verify") => run_verify(&args[1..]),
        _ => {
            eprintln!("usage: diagrammer <check|cdsl2dsl|dsl2cdsl|verify> <path>");
            ExitCode::from(2)
        }
    }
}

fn run_check(args: &[String]) -> ExitCode {
    let [path] = args else {
        eprintln!("usage: diagrammer check <file>");
        return ExitCode::FAILURE;
    };

    let content = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) => {
            eprintln!("{path}: {err}");
            return ExitCode::FAILURE;
        }
    };

    let workspace = match Path::new(path).extension().and_then(|ext| ext.to_str()) {
        Some("cdsl") => match diagrammer::parse_cdsl(&content) {
            Ok(ws) => ws,
            Err(err) => {
                eprintln!("{path}: {err}");
                return ExitCode::FAILURE;
            }
        },
        Some("dsl") => match diagrammer::parse_official(&content) {
            Ok(ws) => ws,
            Err(err) => {
                eprintln!("{path}: {err}");
                return ExitCode::FAILURE;
            }
        },
        _ => {
            eprintln!("{path}: unsupported file extension (expected .cdsl or .dsl)");
            return ExitCode::FAILURE;
        }
    };

    let elements = workspace.element_count();
    let instances = workspace.deployment_instance_count();
    let relationships = workspace.relationship_count();
    let views = workspace.view_count();

    if instances > 0 {
        println!(
            "{path}: {elements} elements ({instances} deployment instances), {relationships} relationships, {views} views"
        );
    } else {
        println!("{path}: {elements} elements, {relationships} relationships, {views} views");
    }

    ExitCode::SUCCESS
}

fn run_cdsl2dsl(args: &[String]) -> ExitCode {
    let [path] = args else {
        eprintln!("usage: diagrammer cdsl2dsl <file>");
        return ExitCode::FAILURE;
    };

    let content = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) => {
            eprintln!("{path}: {err}");
            return ExitCode::FAILURE;
        }
    };

    match diagrammer::parse_cdsl(&content) {
        Ok(ws) => {
            print!("{}", diagrammer::print_official(&ws));
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("{path}: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run_dsl2cdsl(args: &[String]) -> ExitCode {
    let [path] = args else {
        eprintln!("usage: diagrammer dsl2cdsl <file>");
        return ExitCode::FAILURE;
    };

    let content = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) => {
            eprintln!("{path}: {err}");
            return ExitCode::FAILURE;
        }
    };

    match diagrammer::parse_official(&content) {
        Ok(ws) => {
            print!("{}", diagrammer::print_cdsl(&ws));
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("{path}: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run_verify(args: &[String]) -> ExitCode {
    let [dir] = args else {
        eprintln!("usage: diagrammer verify <dir>");
        return ExitCode::FAILURE;
    };

    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(err) => {
            eprintln!("{dir}: {err}");
            return ExitCode::FAILURE;
        }
    };

    let mut stems = BTreeSet::new();
    for entry in entries {
        let Ok(entry) = entry else {
            continue;
        };
        let file_name = entry.file_name();
        let Some(name) = file_name.to_str() else {
            continue;
        };
        if let Some(stem) = name.strip_suffix(".compact.cdsl") {
            stems.insert(stem.to_owned());
        } else if let Some(stem) = name.strip_suffix(".official.dsl") {
            stems.insert(stem.to_owned());
        }
    }

    if stems.is_empty() {
        eprintln!("{dir}: no *.compact.cdsl / *.official.dsl pairs found");
        return ExitCode::FAILURE;
    }

    let dir_path = Path::new(dir);
    let mut failed = false;

    for stem in stems {
        match verify_pair(dir_path, &stem) {
            Ok((elements, relationships, views)) => {
                println!(
                    "PASS {stem}  {elements} elements  {relationships} relationships  {views} views  roundtrip cdsl->dsl->cdsl"
                );
            }
            Err(reason) => {
                eprintln!("FAIL {stem}: {reason}");
                failed = true;
            }
        }
    }

    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn verify_pair(dir: &Path, stem: &str) -> Result<(usize, usize, usize), String> {
    let compact_path = dir.join(format!("{stem}.compact.cdsl"));
    let official_path = dir.join(format!("{stem}.official.dsl"));

    let compact_src = fs::read_to_string(&compact_path)
        .map_err(|err| format!("{}: {err}", compact_path.display()))?;
    let official_src = fs::read_to_string(&official_path)
        .map_err(|err| format!("{}: {err}", official_path.display()))?;

    let compact_ws =
        diagrammer::parse_cdsl(&compact_src).map_err(|err| format!("parse cdsl: {err}"))?;
    let official_ws =
        diagrammer::parse_official(&official_src).map_err(|err| format!("parse dsl: {err}"))?;

    let canon_compact = diagrammer::canonicalize(&compact_ws);
    let canon_official = diagrammer::canonicalize(&official_ws);
    if let Some(diff) = diagrammer::first_diff(&canon_compact, &canon_official) {
        return Err(format!("cdsl vs dsl mismatch at {diff}"));
    }

    let printed_official = diagrammer::print_official(&compact_ws);
    let reparsed_official = diagrammer::parse_official(&printed_official)
        .map_err(|err| format!("reparse cdsl->dsl: {err}"))?;
    let canon_cdsl_to_dsl = diagrammer::canonicalize(&reparsed_official);
    if let Some(diff) = diagrammer::first_diff(&canon_compact, &canon_cdsl_to_dsl) {
        return Err(format!("cdsl->dsl mismatch at {diff}"));
    }

    let printed_cdsl_back = diagrammer::print_cdsl(&reparsed_official);
    let reparsed_cdsl_back = diagrammer::parse_cdsl(&printed_cdsl_back)
        .map_err(|err| format!("reparse cdsl->dsl->cdsl: {err}"))?;
    let canon_cdsl_back = diagrammer::canonicalize(&reparsed_cdsl_back);
    if let Some(diff) = diagrammer::first_diff(&canon_compact, &canon_cdsl_back) {
        return Err(format!("cdsl->dsl->cdsl mismatch at {diff}"));
    }

    let printed_cdsl = diagrammer::print_cdsl(&official_ws);
    let reparsed_cdsl =
        diagrammer::parse_cdsl(&printed_cdsl).map_err(|err| format!("reparse dsl->cdsl: {err}"))?;
    let canon_dsl_to_cdsl = diagrammer::canonicalize(&reparsed_cdsl);
    if let Some(diff) = diagrammer::first_diff(&canon_official, &canon_dsl_to_cdsl) {
        return Err(format!("dsl->cdsl mismatch at {diff}"));
    }

    let printed_official_back = diagrammer::print_official(&reparsed_cdsl);
    let reparsed_official_back = diagrammer::parse_official(&printed_official_back)
        .map_err(|err| format!("reparse dsl->cdsl->dsl: {err}"))?;
    let canon_official_back = diagrammer::canonicalize(&reparsed_official_back);
    if let Some(diff) = diagrammer::first_diff(&canon_official, &canon_official_back) {
        return Err(format!("dsl->cdsl->dsl mismatch at {diff}"));
    }

    Ok((
        compact_ws.element_count(),
        compact_ws.relationship_count(),
        compact_ws.view_count(),
    ))
}
