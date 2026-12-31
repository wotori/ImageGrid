use std::process::{Command, Output};

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_imagegrid-next"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn help_is_the_default_and_version_matches_the_package() {
    let help = cli(&["--help"]);
    assert!(help.status.success());
    assert!(help.stderr.is_empty());
    assert!(String::from_utf8_lossy(&help.stdout).contains("Usage: imagegrid-next"));
    assert_eq!(cli(&[]).stdout, help.stdout);
    assert_eq!(cli(&["-h"]).stdout, help.stdout);

    let version = cli(&["--version"]);
    assert!(version.status.success());
    assert_eq!(
        std::str::from_utf8(&version.stdout).unwrap().trim(),
        format!("imagegrid-next {}", env!("CARGO_PKG_VERSION"))
    );
    assert_eq!(cli(&["-V"]).stdout, version.stdout);
}

#[test]
fn unrecognized_input_never_succeeds_or_echoes_private_arguments() {
    for args in [vec!["private-path"], vec!["--help", "private-path"]] {
        let output = cli(&args);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(!String::from_utf8_lossy(&output.stderr).contains("private-path"));
    }
}
