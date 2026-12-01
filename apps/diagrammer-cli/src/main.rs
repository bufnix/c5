use std::process::ExitCode;

fn main() -> ExitCode {
    eprintln!("diagrammer {}: transpiler not implemented", diagrammer::version());
    ExitCode::from(2)
}
