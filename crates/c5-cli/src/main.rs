use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{self, ExitCode};
use std::thread;
use std::time::Duration;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("check") => run_check(&args[1..]),
        Some("compact") => run_compact(&args[1..]),
        Some("expand") => run_expand(&args[1..]),
        Some("verify") => run_verify(&args[1..]),
        Some("watch") => run_watch(&args[1..]),
        _ => {
            eprintln!("usage: c5 <check|compact|expand|verify|watch> <path>");
            ExitCode::from(2)
        }
    }
}

fn run_check(args: &[String]) -> ExitCode {
    let [path] = args else {
        eprintln!("usage: c5 check <file>");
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
        Some("cdsl") => match c5::parse_cdsl(&content) {
            Ok(ws) => ws,
            Err(err) => {
                eprintln!("{path}: {err}");
                return ExitCode::FAILURE;
            }
        },
        Some("dsl") => match c5::parse_official(&content) {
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

fn read_input(path: &str) -> Result<String, io::Error> {
    if path == "-" {
        let mut buf = String::new();
        io::stdin().read_to_string(&mut buf)?;
        Ok(buf)
    } else {
        fs::read_to_string(path)
    }
}

fn run_expand(args: &[String]) -> ExitCode {
    let [path] = args else {
        eprintln!("usage: c5 expand <file|->");
        return ExitCode::FAILURE;
    };

    let content = match read_input(path) {
        Ok(text) => text,
        Err(err) => {
            eprintln!("{path}: {err}");
            return ExitCode::FAILURE;
        }
    };

    match c5::parse_cdsl(&content) {
        Ok(ws) => {
            print!("{}", c5::print_official(&ws));
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("{path}: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run_compact(args: &[String]) -> ExitCode {
    let [path] = args else {
        eprintln!("usage: c5 compact <file|->");
        return ExitCode::FAILURE;
    };

    let content = match read_input(path) {
        Ok(text) => text,
        Err(err) => {
            eprintln!("{path}: {err}");
            return ExitCode::FAILURE;
        }
    };

    match c5::parse_official(&content) {
        Ok(ws) => {
            print!("{}", c5::print_cdsl(&ws));
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("{path}: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run_watch(args: &[String]) -> ExitCode {
    let (input, output) = match args {
        [input] => {
            let out = default_watch_output(Path::new(input));
            (PathBuf::from(input), out)
        }
        [input, flag, output] if flag == "-o" || flag == "--output" => {
            (PathBuf::from(input), PathBuf::from(output))
        }
        _ => {
            eprintln!("usage: c5 watch <file.cdsl> [-o <output.dsl>]");
            return ExitCode::from(2);
        }
    };

    let mut last_content = match fs::read_to_string(&input) {
        Ok(text) => text,
        Err(err) => {
            eprintln!("{}: {err}", input.display());
            return ExitCode::FAILURE;
        }
    };

    if let Err(err) = expand_to_file(&last_content, &output) {
        eprintln!("{}: {err}", input.display());
        return ExitCode::FAILURE;
    }
    eprintln!("c5 watch: {} -> {}", input.display(), output.display());

    loop {
        thread::sleep(Duration::from_millis(500));
        let Ok(content) = fs::read_to_string(&input) else {
            continue;
        };
        if content == last_content {
            continue;
        }
        last_content = content;
        match expand_to_file(&last_content, &output) {
            Ok(()) => eprintln!("c5 watch: updated {}", output.display()),
            Err(err) => eprintln!("{}: {err}", input.display()),
        }
    }
}

fn default_watch_output(input: &Path) -> PathBuf {
    match input.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join("workspace.dsl"),
        _ => PathBuf::from("workspace.dsl"),
    }
}

fn expand_to_file(content: &str, output: &Path) -> Result<(), String> {
    let workspace = c5::parse_cdsl(content).map_err(|err| err.to_string())?;
    let dsl = c5::print_official(&workspace);
    let file_name = output
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("workspace.dsl");
    let tmp_name = format!(".{file_name}.c5-tmp-{}", process::id());
    let tmp_path = output.with_file_name(tmp_name);
    fs::write(&tmp_path, dsl).map_err(|err| format!("{}: {err}", tmp_path.display()))?;
    fs::rename(&tmp_path, output).map_err(|err| {
        let _ = fs::remove_file(&tmp_path);
        format!("{}: {err}", output.display())
    })
}

fn run_verify(args: &[String]) -> ExitCode {
    let [dir] = args else {
        eprintln!("usage: c5 verify <dir>");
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
        if let Some(stem) = name.strip_suffix(".cdsl") {
            stems.insert(stem.to_owned());
        } else if let Some(stem) = name.strip_suffix(".dsl") {
            stems.insert(stem.to_owned());
        }
    }

    if stems.is_empty() {
        eprintln!("{dir}: no *.cdsl / *.dsl pairs found");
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
    let compact_path = dir.join(format!("{stem}.cdsl"));
    let official_path = dir.join(format!("{stem}.dsl"));

    let compact_src = fs::read_to_string(&compact_path)
        .map_err(|err| format!("{}: {err}", compact_path.display()))?;
    let official_src = fs::read_to_string(&official_path)
        .map_err(|err| format!("{}: {err}", official_path.display()))?;

    let compact_ws = c5::parse_cdsl(&compact_src).map_err(|err| format!("parse cdsl: {err}"))?;
    let official_ws =
        c5::parse_official(&official_src).map_err(|err| format!("parse dsl: {err}"))?;

    let canon_compact = c5::canonicalize(&compact_ws);
    let canon_official = c5::canonicalize(&official_ws);
    if let Some(diff) = c5::first_diff(&canon_compact, &canon_official) {
        return Err(format!("cdsl vs dsl mismatch at {diff}"));
    }

    let printed_official = c5::print_official(&compact_ws);
    let reparsed_official =
        c5::parse_official(&printed_official).map_err(|err| format!("reparse cdsl->dsl: {err}"))?;
    let canon_cdsl_to_dsl = c5::canonicalize(&reparsed_official);
    if let Some(diff) = c5::first_diff(&canon_compact, &canon_cdsl_to_dsl) {
        return Err(format!("cdsl->dsl mismatch at {diff}"));
    }

    let printed_cdsl_back = c5::print_cdsl(&reparsed_official);
    let reparsed_cdsl_back = c5::parse_cdsl(&printed_cdsl_back)
        .map_err(|err| format!("reparse cdsl->dsl->cdsl: {err}"))?;
    let canon_cdsl_back = c5::canonicalize(&reparsed_cdsl_back);
    if let Some(diff) = c5::first_diff(&canon_compact, &canon_cdsl_back) {
        return Err(format!("cdsl->dsl->cdsl mismatch at {diff}"));
    }

    let printed_cdsl = c5::print_cdsl(&official_ws);
    let reparsed_cdsl =
        c5::parse_cdsl(&printed_cdsl).map_err(|err| format!("reparse dsl->cdsl: {err}"))?;
    let canon_dsl_to_cdsl = c5::canonicalize(&reparsed_cdsl);
    if let Some(diff) = c5::first_diff(&canon_official, &canon_dsl_to_cdsl) {
        return Err(format!("dsl->cdsl mismatch at {diff}"));
    }

    let printed_official_back = c5::print_official(&reparsed_cdsl);
    let reparsed_official_back = c5::parse_official(&printed_official_back)
        .map_err(|err| format!("reparse dsl->cdsl->dsl: {err}"))?;
    let canon_official_back = c5::canonicalize(&reparsed_official_back);
    if let Some(diff) = c5::first_diff(&canon_official, &canon_official_back) {
        return Err(format!("dsl->cdsl->dsl mismatch at {diff}"));
    }

    Ok((
        compact_ws.element_count(),
        compact_ws.relationship_count(),
        compact_ws.view_count(),
    ))
}
