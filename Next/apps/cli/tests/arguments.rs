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

#[test]
fn demo_promotes_06_without_changing_the_other_selection() {
    let output = cli(&["demo"]);
    assert!(output.status.success());
    assert_eq!(output.stdout, cli(&["demo", "06"]).stdout);
    let text = String::from_utf8(output.stdout).unwrap();
    for line in [
        "Interview [26000, 32000) ms",
        "teaser final: [02, 09] -> [02, 06, 09]",
        "film: 06 remains in material",
        "print final: [04, 10] -> [04, 06, 10]",
        "screen: 06 remains in final",
        "source: 05 < 06 > 07",
    ] {
        assert!(text.contains(line), "missing {line}");
    }
}

#[test]
fn invalid_demo_arguments_do_not_start_a_partial_demo() {
    for args in [
        vec!["demo", "00"],
        vec!["demo", "13"],
        vec!["demo", "06", "07"],
        vec!["demo", "🖼"],
    ] {
        let out = cli(&args);
        assert_eq!(out.status.code(), Some(2));
        assert!(out.stdout.is_empty());
    }
}

#[test]
fn review_uses_distinct_navigation_modes_and_per_selection_history() {
    let out = cli(&[
        "review", "up", "next", "prev", "right", "film", "mark", "teaser", "undo", "redo", "film",
    ]);
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    let states: Vec<_> = text.lines().filter(|l| l.contains("revision")).collect();
    assert_eq!(
        states,
        [
            "teaser · revision 0 · focus 06 (candidates)",
            "teaser · revision 1 · focus 06 (final)",
            "teaser · revision 1 · focus 09 (final)",
            "teaser · revision 1 · focus 06 (final)",
            "teaser · revision 1 · focus 07 (material)",
            "film · revision 1 · focus 06 (material)",
            "film · revision 2 · focus 06 (material)",
            "teaser · revision 2 · focus 07 (material)",
            "teaser · revision 3 · focus 06 (candidates)",
            "teaser · revision 4 · focus 07 (material)",
            "film · revision 4 · focus 06 (material)",
        ]
    );
    assert!(text.contains("02 [06] 09"));
    assert!(text.contains("[06]*"));
    assert_eq!(cli(&["review", "unknown"]).status.code(), Some(2));
}
