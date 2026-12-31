use std::path::Path;
use std::process::{Command, Output};

fn cli(verb: &str, root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_imagegrid-next"))
        .args(["project", verb])
        .arg(root)
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn separate_processes_observe_metadata_and_fail_closed_on_stale_edits() {
    let workspace = std::env::temp_dir().join(format!("ig-next-cli-{}", std::process::id()));
    std::fs::create_dir(&workspace).unwrap();
    let root = workspace.join("Фото # 1");
    assert!(!cli("info", &root, &[]).status.success());
    assert!(!root.exists());
    let created = cli("create", &root, &["city", "Город"]);
    assert!(created.status.success());
    assert_eq!(cli("info", &root, &[]).stdout, created.stdout);
    assert!(!cli("create", &root, &["another", "New"]).status.success());
    assert_eq!(cli("rename", &root, &["-1", "bad"]).status.code(), Some(2));
    let changed = cli("rename", &root, &["0", "Город на плёнке"]);
    assert!(changed.status.success());
    assert_eq!(
        String::from_utf8_lossy(&changed.stdout).trim(),
        format!(
            "id=\"city\" title=\"Город на плёнке\" revision=1 schema={}",
            imagegrid_storage::project::SCHEMA
        )
    );
    let stale = cli("rename", &root, &["0", "discard"]);
    assert_eq!(stale.status.code(), Some(3));
    assert!(stale.stdout.is_empty());
    assert_eq!(cli("info", &root, &[]).stdout, changed.stdout);
    std::fs::remove_dir_all(&workspace).unwrap();
}
