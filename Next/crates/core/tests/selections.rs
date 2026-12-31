use imagegrid_core::{model::*, selection::*};
use std::sync::Arc;

fn item(s: &str) -> ItemId {
    ItemId::new(s).unwrap()
}

fn ribbon(s: &str) -> RibbonId {
    RibbonId::new(s).unwrap()
}

fn ribbons() -> Vec<Ribbon> {
    ["material", "candidates", "final"]
        .map(|s| Ribbon {
            id: ribbon(s),
            name: s.into(),
        })
        .into()
}

fn order(names: &[&str]) -> Arc<Sequence> {
    let source = Source {
        id: SourceId::new("source").unwrap(),
        duration_ms: None,
    };
    let items = names.iter().map(|name| Item {
        id: item(name),
        source: source.id.clone(),
        interval: None,
    });
    let catalog =
        Catalog::new(ProjectId::new("project").unwrap(), [source.clone()], items).unwrap();
    Arc::new(
        catalog
            .sequence(
                SequenceId::new("order").unwrap(),
                names.iter().map(|s| item(s)).collect(),
            )
            .unwrap(),
    )
}

fn selection(names: &[&str]) -> Selection {
    Selection::new(
        SelectionId::new("teaser").unwrap(),
        order(names),
        ribbons(),
        &ribbon("material"),
    )
    .unwrap()
}

fn members<'a>(s: &'a Selection, name: &str) -> Vec<&'a str> {
    s.items(&ribbon(name))
        .unwrap()
        .map(ItemId::as_str)
        .collect()
}

#[test]
fn promoting_out_of_order_preserves_source_order_and_clears_the_previous_ribbon() {
    let mut s = selection(&["A", "B", "C", "D", "E"]);
    for id in ["E", "A"] {
        assert!(s.move_to(&item(id), &ribbon("final")).unwrap());
    }
    assert!(s.step(&item("C"), Direction::Up).unwrap());
    assert_eq!(members(&s, "candidates"), ["C"]);
    assert!(s.step(&item("C"), Direction::Up).unwrap());
    assert_eq!(members(&s, "final"), ["A", "C", "E"]);
    assert_eq!(members(&s, "material"), ["B", "D"]);
    assert!(members(&s, "candidates").is_empty());
    assert!(!s.move_to(&item("C"), &ribbon("final")).unwrap());
    assert!(!s.step(&item("C"), Direction::Up).unwrap());
    assert!(s.step(&item("C"), Direction::Down).unwrap());
    assert!(s.step(&item("C"), Direction::Down).unwrap());
    assert!(!s.step(&item("C"), Direction::Down).unwrap());
    assert_eq!(members(&s, "material"), ["B", "C", "D"]);
    assert_eq!(members(&s, "final"), ["A", "E"]);
}

#[test]
fn copied_selections_have_independent_focus_placement_and_annotations() {
    let mut teaser = selection(&["05", "06", "07"]);
    let mut film = teaser.copy_as(SelectionId::new("film").unwrap()).unwrap();
    assert!(teaser.copy_as(teaser.id().clone()).is_err());
    teaser.focus_on(&item("06")).unwrap();
    film.focus_on(&item("07")).unwrap();
    teaser.move_to(&item("06"), &ribbon("final")).unwrap();
    let mut note = Annotation {
        bookmarked: true,
        comment: "pause".to_owned(),
        ..Default::default()
    };
    note.tags.insert("keep".into());
    teaser.set_annotation(&item("06"), note.clone()).unwrap();
    assert_eq!(teaser.focus(), Some(&item("06")));
    assert_eq!(film.focus(), Some(&item("07")));
    assert_eq!(film.placement(&item("06")), Ok(&ribbon("material")));
    assert_eq!(film.annotation(&item("06")), Ok(None));
    let saved = teaser.copy_as(SelectionId::new("saved").unwrap()).unwrap();
    teaser
        .set_annotation(&item("06"), Annotation::default())
        .unwrap();
    assert_eq!(saved.annotation(&item("06")), Ok(Some(&note)));
    assert_eq!(teaser.annotation(&item("06")), Ok(None));
    assert_eq!(saved.focus(), Some(&item("06")));
    assert!(std::ptr::eq(teaser.sequence(), film.sequence()));
}

#[test]
fn malformed_layouts_and_unknown_ids_cannot_mutate_state() {
    let id = SelectionId::new("test").unwrap();
    let seq = order(&["A"]);
    let mut layout = ribbons();
    layout[0].id = layout[1].id.clone();
    assert!(matches!(
        Selection::new(id.clone(), seq.clone(), layout, &ribbon("final")),
        Err(SelectionError::DuplicateRibbon(_))
    ));
    assert!(matches!(
        Selection::new(id, seq, ribbons(), &ribbon("bad")),
        Err(SelectionError::MissingRibbon(_))
    ));
    let mut s = selection(&["A"]);
    assert!(s.move_to(&item("B"), &ribbon("final")).is_err());
    assert!(s.move_to(&item("A"), &ribbon("bad")).is_err());
    assert!(s.focus_on(&item("B")).is_err());
    assert!(s.set_annotation(&item("B"), Annotation::default()).is_err());
    assert_eq!(s.focus(), Some(&item("A")));
    assert_eq!(members(&s, "material"), ["A"]);
    assert!(members(&s, "final").is_empty());
    assert!(selection(&[]).focus().is_none());
}

#[test]
fn custom_base_can_be_in_the_middle_of_an_imported_layout() {
    let mut layout = ribbons();
    layout.push(Ribbon {
        id: ribbon("print"),
        name: "Печать".to_owned(),
    });
    let mut s = Selection::new(
        SelectionId::new("other").unwrap(),
        order(&["A"]),
        layout,
        &ribbon("candidates"),
    )
    .unwrap();
    assert_eq!(s.base(), &ribbon("candidates"));
    assert_eq!(s.ribbons()[3].name, "Печать");
    assert_eq!(members(&s, "candidates"), ["A"]);
    assert!(s.step(&item("A"), Direction::Down).unwrap());
    assert_eq!(members(&s, "material"), ["A"]);
    assert!(s.move_to(&item("A"), &ribbon("print")).unwrap());
    assert_eq!(members(&s, "print"), ["A"]);
}

#[test]
fn mixed_moves_preserve_the_partition_at_every_step() {
    let ids = ["A", "B", "C", "D", "E", "F", "G"];
    let mut s = selection(&ids);
    let mut expected = [0; 7];
    for n in 0..250 {
        let p = (n * 5 + 2) % ids.len();
        let delta: i32 = if (n / 3) % 4 == 0 { -1 } else { 1 };
        let direction = if delta < 0 {
            Direction::Down
        } else {
            Direction::Up
        };
        let next = (expected[p] + delta).clamp(0, 2);
        assert_eq!(
            s.step(&item(ids[p]), direction).unwrap(),
            next != expected[p]
        );
        expected[p] = next;
        for (index, r) in s.ribbons().iter().enumerate() {
            let from_source: Vec<_> = ids
                .iter()
                .zip(expected)
                .filter(|(_, slot)| *slot == index as i32)
                .map(|(id, _)| *id)
                .collect();
            assert_eq!(members(&s, r.id.as_str()), from_source);
            for id in from_source {
                assert_eq!(s.placement(&item(id)), Ok(&r.id));
            }
        }
    }
}
