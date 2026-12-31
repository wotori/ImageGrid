use imagegrid_storage::{
    canvas::{Content, Node},
    project::*,
};
use std::path::Path;
use uuid::Uuid;
fn setup() -> (tempfile::TempDir, Project, Vec<Node>) {
    let tmp = tempfile::tempdir().unwrap();
    let mut p = Project::create(&tmp.path().join("p"), "p", "Порт").unwrap();
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
    let ids = p.import("seed", &[fixtures.join("import")]).unwrap().added;
    p.create_selection(1, "main", "Main").unwrap();
    p.create_selection(2, "print", "Print").unwrap();
    p.focus(3, "main", Some(&ids[0])).unwrap();
    let group = Some(Uuid::new_v4().to_string());
    let nodes = vec![
        Node {
            x: -741,
            y: 206,
            width: 450,
            turns: 1,
            group: group.clone(),
            content: Content::Photo {
                item: ids[1].clone(),
            },
        },
        Node {
            x: 120,
            y: 330,
            width: 150,
            turns: 0,
            group,
            content: Content::Note {
                key: Uuid::new_v4().to_string(),
                text: "Личный замысел".into(),
            },
        },
    ];
    (tmp, p, nodes)
}
#[test]
fn keep_focus_and_originals_across_reopen_copy_and_restore() {
    let (tmp, mut p, nodes) = setup();
    let before = p.canvas("main").unwrap();
    let focus = before.focus.unwrap();
    assert!(before.nodes.is_empty());
    assert_eq!(p.canvas_shelf("main", "material", 0).unwrap().len(), 2);
    assert!(p.canvas_shelf("main", "final", 0).unwrap().is_empty());
    let rev = p.save_canvas("main", before.revision, &nodes).unwrap();
    assert_eq!(rev, 4);
    assert_eq!(p.save_canvas("main", rev, &nodes).unwrap(), rev);
    assert!(p.canvas("print").unwrap().nodes.is_empty());
    let archive = tmp.path().join("history");
    let portable = tmp.path().join("copy");
    let restored = tmp.path().join("restored");
    p.portable(&portable).unwrap();
    p.history_checked(&archive, &focus, &Default::default())
        .unwrap();
    Project::restore_history(&archive, &restored).unwrap();
    let dest = tmp.path().join("png");
    p.export_ribbon("main", "material", &dest, false).unwrap();
    for file in std::fs::read_dir(dest).unwrap() {
        assert!(
            !String::from_utf8_lossy(&std::fs::read(file.unwrap().path()).unwrap())
                .contains("Личный замысел")
        );
    }
    drop(p);
    for root in [tmp.path().join("p"), portable, restored] {
        let mut p = Project::open(&root, Access::ReadWrite).unwrap();
        let data = p.canvas("main").unwrap();
        assert_eq!(data.nodes, nodes);
        assert_eq!(data.focus.as_ref(), Some(&focus));
        assert_eq!(data.photos.len(), 2);
        assert_eq!(p.items().unwrap().len(), 2);
        p.save_canvas("main", rev, &[]).unwrap();
        assert!(p.canvas("main").unwrap().nodes.is_empty());
        assert_eq!(p.verify_originals().unwrap(), 2);
        assert_eq!(p.canvas_shelf("main", "material", 0).unwrap().len(), 2);
    }
}
#[test]
fn reject_invalid_nodes_stale_writes_and_wrong_selection() {
    let (tmp, mut p, nodes) = setup();
    let mut other = Project::open(&tmp.path().join("p"), Access::ReadWrite).unwrap();
    assert!(p.save_canvas("missing", 3, &nodes).is_err());
    for i in 0..8 {
        let mut bad = nodes.clone();
        match i {
            0 => bad[0].width = 0,
            1 => bad[0].x = i32::MIN,
            2 => bad[1].turns = 3,
            3 => bad[1].group = None,
            4 => {
                bad[0].content = Content::Photo {
                    item: "missing".into(),
                }
            }
            5 => bad.push(nodes[0].clone()),
            6 => {
                bad[1].content = Content::Note {
                    key: Uuid::new_v4().to_string(),
                    text: "x".repeat(401),
                }
            }
            _ => bad = vec![nodes[0].clone(); 513],
        }
        assert!(p.save_canvas("main", 3, &bad).is_err());
    }
    p.save_canvas("main", 3, &nodes).unwrap();
    assert!(matches!(
        other.save_canvas("main", 3, &[]),
        Err(Error::Conflict { current: 4 })
    ));
    assert_eq!(other.canvas("main").unwrap().nodes, nodes);
    let mut reader = Project::open(&tmp.path().join("p"), Access::ReadOnly).unwrap();
    assert!(matches!(
        reader.save_canvas("main", 4, &[]),
        Err(Error::ReadOnly)
    ));
}
#[test]
fn transcript_items_are_never_loaded_as_photos() {
    let tmp = tempfile::tempdir().unwrap();
    let mut p = Project::create(&tmp.path().join("p"), "p", "Demo").unwrap();
    let input =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/transcript/demo.json");
    p.import("first", &[input]).unwrap();
    p.create_selection(1, "main", "Main").unwrap();
    let node = Node {
        x: 0,
        y: 0,
        width: 80,
        turns: 0,
        group: None,
        content: Content::Photo {
            item: p.items().unwrap()[0].id.clone(),
        },
    };
    assert!(p.canvas_shelf("main", "all", 0).unwrap().is_empty());
    assert!(p.save_canvas("main", 2, &[node]).is_err());
}
