use std::env;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("check") => run_check(&args[1..]),
        Some(cmd @ ("cdsl2dsl" | "dsl2cdsl")) => {
            eprintln!(
                "diagrammer {}: {cmd} not implemented",
                diagrammer::version()
            );
            ExitCode::from(2)
        }
        _ => {
            eprintln!("usage: diagrammer <check|cdsl2dsl|dsl2cdsl> <file>");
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
