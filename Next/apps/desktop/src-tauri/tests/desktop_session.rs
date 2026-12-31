use imagegrid_desktop::session::*;
use imagegrid_storage::project::Project;
use serde_json::{Value, json};
use std::path::Path;

fn init(path: &Path) {
    let mut p = Project::create(path, "same", "Example").unwrap();
    let data =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures/transcript/demo.json");
    p.import("first", &[data]).unwrap();
    p.create_selection(1, "teaser", "Teaser").unwrap();
}
fn send(ws: &Workspace, key: &str, action: Value) -> Result<Reply, String> {
    ws.request(
        serde_json::from_value(
            json!({"session":key,"selection":"teaser","offset":0,"action":action}),
        )
        .unwrap(),
    )
}
fn movement(id: &str, revision: u64, target: &str) -> Value {
    json!({"op":"edit","id":id,"revision":revision,"edit":{"op":"move","item":"06","target":target}})
}

#[test]
fn delayed_read_cannot_cross_a_b_a_or_a_quick_reopen() {
    let temp = tempfile::tempdir().unwrap();
    let a = temp.path().join("a");
    let b = temp.path().join("b");
    init(&a);
    init(&b);
    let ws = Workspace::default();
    let first = ws.open(&a, false).unwrap();
    let session = ws.get(&first.session).unwrap();
    let (release, wait) = std::sync::mpsc::channel();
    let (ready, entered) = std::sync::mpsc::channel();
    let late = std::thread::spawn(move || {
        session.with_project(|p| {
            let view = p.window(None, 0)?;
            ready.send(()).unwrap();
            wait.recv().unwrap();
            Ok(view)
        })
    });
    entered.recv().unwrap();
    let second = ws.open(&b, false).unwrap();
    assert!(send(&ws, &first.session, json!({"op":"window"})).is_err());
    let latest = ws.open(&a, false).unwrap();
    assert_ne!(first.session, latest.session);
    ws.close(&first.session);
    release.send(()).unwrap();
    assert_eq!(late.join().unwrap().unwrap_err(), CLOSED);
    assert!(ws.get(&second.session).is_err());
    assert!(ws.get(&latest.session).is_ok());
}

#[test]
fn two_clients_and_shared_contract() {
    let temp = tempfile::tempdir().unwrap();
    let a = temp.path().join("a");
    init(&a);
    let ws = Workspace::default();
    let other = Workspace::default();
    let key = ws.open(&a, false).unwrap().session;
    let stale = other.open(&a, false).unwrap().session;
    send(&ws, &key, movement("setup", 2, "candidates")).unwrap();
    let conflict = send(&other, &stale, movement("stale", 2, "final")).unwrap();
    assert!(conflict.conflict && conflict.changed.is_empty());
    assert_eq!(conflict.view.cards[5].ribbon, "candidates");
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../contracts/v1/desktop/session.json"
    ))
    .unwrap();
    let mut revision = 3;
    for (i, step) in fixture["steps"].as_array().unwrap().iter().enumerate() {
        let mut edit = json!({"op":step["op"]});
        if step["op"] == "move" {
            edit["target"] = step["target"].clone();
            edit["item"] = fixture["item"].clone();
        }
        let action = json!({"op":"edit","revision":revision,"id":format!("s{i}"),"edit":edit});
        let reply = send(&ws, &key, action.clone()).unwrap();
        assert!(!reply.conflict);
        assert_eq!(reply.view.cards[5].ribbon, step["ribbon"]);
        revision = reply.view.revision;
        assert_eq!(revision, 3 + step["delta"].as_u64().unwrap());
        let again = send(&ws, &key, action).unwrap();
        assert!(again.replayed && again.changed.is_empty());
    }
}

#[test]
fn rejects_extra_fields_and_arbitrary_paths() {
    assert!(
        serde_json::from_value::<Request>(
            json!({"session":"a","offset":0,"action":{"op":"state"},"path":"/"})
        )
        .is_err()
    );
    assert!(
        serde_json::from_value::<Request>(
            json!({"session":"a","offset":0,"action":{"op":"shell"}})
        )
        .is_err()
    );
}

#[test]
fn active_selection_name_and_focus_survive_reopening() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("new");
    init(&path);
    let ws = Workspace::default();
    let key = ws.open(&path, false).unwrap().session;
    let created = send(
        &ws,
        &key,
        json!({"op":"create_selection","revision":2,"id":"b","name":"Beta"}),
    )
    .unwrap();
    assert_eq!(created.view.selection.as_deref(), Some("b"));
    let update = |action| {
        ws.request(
            serde_json::from_value(
                json!({"session":key,"offset":0,"selection":"b","action":action}),
            )
            .unwrap(),
        )
        .unwrap()
    };
    update(json!({"op":"focus","revision":3,"item":"06"}));
    update(json!({"op":"rename_selection","revision":3,"name":"Screen"}));
    update(movement("take", 4, "final"));
    ws.close(&key);
    let v = ws.open(&path, false).unwrap().view;
    assert_eq!(v.selection.as_deref(), Some("b"));
    assert_eq!(v.focus.as_deref(), Some("06"));
    assert_eq!(v.cards[5].ribbon, "final");
    assert!(v.selections.iter().any(|s| s.name == "Screen"));
}

#[test]
fn filtered_board_preserves_focus_order_and_source_neighbors() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("notes");
    init(&path);
    let ws = Workspace::default();
    let key = ws.open(&path, false).unwrap().session;
    send(&ws, &key, json!({"op":"focus","revision":2,"item":"06"})).unwrap();
    for (i, id) in ["02", "06", "09"].iter().enumerate() {
        let mut cmd = movement(id, 2 + i as u64, "final");
        cmd["edit"]["item"] = json!(id);
        send(&ws, &key, cmd).unwrap();
    }
    send(&ws,&key,json!({"op":"edit","id":"order","revision":5,"edit":{"op":"reposition","item":"09","index":0}})).unwrap();
    send(&ws,&key,json!({"op":"edit","id":"note","revision":6,"edit":{"op":"annotate","item":"06","value":{"tags":["rain"]}}})).unwrap();
    ws.close(&key);
    let key = ws.open(&path, false).unwrap().session;
    let read = |tag: &str| {
        ws.request(serde_json::from_value(json!({"session":key,"offset":0,"selection":"teaser","action":{"op":"state"},"options":{"tag":tag,"presentation":true}})).unwrap()).unwrap().view
    };
    assert_eq!(read("snow").focus, None);
    let subset = read("rain");
    assert_eq!(subset.cards.len(), 1);
    assert!(subset.cards[0].note.as_ref().unwrap().tags.contains("rain"));
    let full = read("");
    assert_eq!(full.focus.as_deref(), Some("06"));
    let b = full.board.unwrap();
    assert_eq!(b.source, [Some("05".into()), Some("07".into())]);
    assert_eq!(b.lanes[2].ids, ["09", "02", "06"]);
}
