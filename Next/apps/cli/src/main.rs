use std::process::ExitCode;

const HELP: &str = "ImageGrid Next — local selection tools

Usage: imagegrid-next [--help | --version]

  -h, --help       Show this help
  -V, --version    Show the version";

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let command = args.next();
    match (command.as_deref().and_then(|v| v.to_str()), args.next()) {
        (None, None) if command.is_none() => println!("{HELP}"),
        (Some("--help" | "-h"), None) => println!("{HELP}"),
        (Some("--version" | "-V"), None) => {
            println!("imagegrid-next {}", env!("CARGO_PKG_VERSION"))
        }
        _ => {
            eprintln!("Invalid arguments. Try imagegrid-next --help.");
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}
