use imagegrid_core::{commands::*, model::*, selection::*};
use std::sync::Arc;

fn item(s: &str) -> ItemId {
    ItemId::new(s).unwrap()
}
fn ribbon(s: &str) -> RibbonId {
    RibbonId::new(s).unwrap()
}
fn key(s: &str) -> SelectionId {
    SelectionId::new(s).unwrap()
}
fn project() -> ProjectId {
    ProjectId::new("city").unwrap()
}

fn session(revision: u64) -> Session {
    let source = Source {
        id: SourceId::new("interview").unwrap(),
        duration_ms: None,
    };
    let ids = ["02", "06", "09"].map(item);
    let items = ids.iter().map(|id| Item {
        id: id.clone(),
        source: source.id.clone(),
        interval: None,
    });
    let catalog = Catalog::new(project(), [source.clone()], items).unwrap();
    let order = catalog
        .sequence(SequenceId::new("cuts").unwrap(), ids.into())
        .unwrap();
    let layout = ["material", "candidates", "final"].map(|s| Ribbon {
        id: ribbon(s),
        name: s.into(),
    });
    let teaser = Selection::new(
        key("teaser"),
        Arc::new(order),
        layout.into(),
        &ribbon("material"),
    )
    .unwrap();
    let film = teaser.copy_as(key("film")).unwrap();
    Session::new(project(), revision, [teaser, film]).unwrap()
}

fn command(s: &Session, selection: &str, id: &str, operation: Operation) -> Command {
    Command {
        project: project(),
        selection: key(selection),
        id: CommandId::new(id).unwrap(),
        expected_revision: s.revision(),
        operation,
    }
}
fn edit(s: &mut Session, id: &str, op: Operation) -> Outcome {
    s.execute(command(s, "teaser", id, op)).unwrap()
}
fn place(ids: &[&str], target: &str) -> Operation {
    Operation::Move {
        items: ids.iter().map(|s| item(s)).collect(),
        target: ribbon(target),
    }
}
fn snapshot(s: &Session, name: &str) -> (Vec<RibbonId>, RibbonId, Option<Annotation>, ItemId) {
    let t = s.selection(&key(name)).unwrap();
    (
        t.sequence()
            .order()
            .iter()
            .map(|i| t.placement(i).unwrap().clone())
            .collect(),
        t.base().clone(),
        t.annotation(&item("06")).unwrap().cloned(),
        t.focus().unwrap().clone(),
    )
}

#[test]
fn one_hundred_gestures_round_trip_including_base_notes_and_focus() {
    let mut s = session(0);
    let start = snapshot(&s, "teaser");
    for i in 0..100 {
        let target = if (i / 4) % 2 == 0 {
            "final"
        } else {
            "candidates"
        };
        let op = match i % 4 {
            0 => place(&["09", "02"], target),
            1 => Operation::Annotate {
                item: item("06"),
                value: Annotation {
                    tags: [format!("tag-{i}")].into(),
                    bookmarked: target == "final",
                    comment: format!("note {i}"),
                    reference: String::new(),
                },
            },
            2 => Operation::SetBase(ribbon(target)),
            _ => place(&["06"], target),
        };
        let outcome = edit(&mut s, &format!("edit-{i}"), op);
        assert!(!outcome.changes.is_empty());
        if i % 4 == 0 {
            assert_eq!(outcome.receipt.affected, ["09", "02"].map(item));
        }
        s.focus_on(&key("teaser"), &item(["06", "09", "02"][i % 3]))
            .unwrap();
    }
    let end = snapshot(&s, "teaser");
    assert_ne!(start, end);
    assert_eq!(s.revision(), 100);
    for i in 0..100 {
        edit(&mut s, &format!("undo-{i}"), Operation::Undo);
    }
    assert_eq!(snapshot(&s, "teaser"), start);
    assert_eq!(s.revision(), 200);
    for i in 0..100 {
        edit(&mut s, &format!("redo-{i}"), Operation::Redo);
    }
    assert_eq!(snapshot(&s, "teaser"), end);
    assert_eq!(snapshot(&s, "film"), start);
    assert_eq!(s.revision(), 300);
}

#[test]
fn no_op_preserves_redo_and_a_real_edit_only_clears_its_own_stack() {
    let mut s = session(0);
    for name in ["teaser", "film"] {
        s.execute(command(
            &s,
            name,
            &format!("move-{name}"),
            place(&["06"], "final"),
        ))
        .unwrap();
        s.execute(command(&s, name, &format!("undo-{name}"), Operation::Undo))
            .unwrap();
    }
    assert!(
        edit(&mut s, "noop", place(&["06"], "material"))
            .changes
            .is_empty()
    );
    assert!(
        edit(&mut s, "empty", place(&[], "final"))
            .changes
            .is_empty()
    );
    assert_eq!(s.revision(), 4);
    assert_eq!(
        edit(&mut s, "retry", Operation::Redo).receipt.affected,
        [item("06")]
    );
    edit(&mut s, "back", Operation::Undo);
    edit(&mut s, "branch", place(&["02"], "final"));
    assert!(edit(&mut s, "skip", Operation::Redo).changes.is_empty());
    let other = s
        .execute(command(&s, "film", "other", Operation::Redo))
        .unwrap();
    assert_eq!(other.receipt.affected, [item("06")]);
    assert_eq!(
        s.selection(&key("teaser")).unwrap().placement(&item("06")),
        Ok(&ribbon("material"))
    );
}

#[test]
fn replay_precedes_version_check_but_never_crosses_context() {
    let mut s = session(17);
    let cmd = command(&s, "teaser", "move-06-001", place(&["06"], "final"));
    let first = s.execute(cmd.clone()).unwrap();
    assert_eq!(first.receipt.revision, 18);
    edit(&mut s, "undo", Operation::Undo);
    let replay = s.execute(cmd.clone()).unwrap();
    assert_eq!(first.receipt, replay.receipt);
    assert!(replay.replayed && replay.changes.is_empty());
    assert_eq!(s.revision(), 19);
    let mut changed = cmd.clone();
    changed.selection = key("film");
    assert_eq!(s.execute(changed), Err(CommandError::CommandIdConflict));
    let mut foreign = cmd.clone();
    foreign.project = ProjectId::new("other").unwrap();
    assert_eq!(s.execute(foreign), Err(CommandError::WrongContext));
    let mut unknown = cmd.clone();
    unknown.selection = key("absent");
    assert_eq!(s.execute(unknown), Err(CommandError::WrongContext));
    let stale = Command {
        id: CommandId::new("fresh").unwrap(),
        ..cmd
    };
    assert_eq!(
        s.execute(stale),
        Err(CommandError::RevisionConflict { current: 19 })
    );
    assert_eq!(edit(&mut s, "redo", Operation::Redo).receipt.revision, 20);
}

#[test]
fn invalid_batches_cannot_partially_commit_or_consume_the_id() {
    let mut s = session(0);
    let start = snapshot(&s, "teaser");
    for op in [
        place(&["02", "absent"], "final"),
        place(&["02", "02"], "final"),
        place(&["02"], "absent"),
    ] {
        assert!(s.execute(command(&s, "teaser", "attempt", op)).is_err());
        assert_eq!(snapshot(&s, "teaser"), start);
        assert_eq!(s.revision(), 0);
    }
    assert_eq!(
        edit(&mut s, "attempt", place(&["02", "09"], "final"))
            .changes
            .len(),
        2
    );
    assert_eq!(edit(&mut s, "undo", Operation::Undo).changes.len(), 2);
    assert_eq!(snapshot(&s, "teaser"), start);
    assert!(
        edit(&mut s, "undo-again", Operation::Undo)
            .changes
            .is_empty()
    );
}

#[test]
fn no_overflow_or_forgotten_receipts_at_the_last_revision() {
    let mut s = session(MAX_REVISION - 1);
    let cmd = command(&s, "teaser", "last", place(&["06"], "final"));
    s.execute(cmd.clone()).unwrap();
    let last = snapshot(&s, "teaser");
    assert_eq!(
        s.execute(command(&s, "teaser", "undo", Operation::Undo)),
        Err(CommandError::RevisionExhausted)
    );
    assert!(s.execute(cmd).unwrap().replayed);
    assert!(
        edit(&mut s, "unchanged", place(&["06"], "final"))
            .changes
            .is_empty()
    );
    assert_eq!(snapshot(&s, "teaser"), last);
    assert_eq!(s.revision(), MAX_REVISION);
}
