use imagegrid_core::{model::*, navigation::*, selection::*};
use std::sync::Arc;

fn item(s: &str) -> ItemId {
    ItemId::new(s).unwrap()
}
fn ribbon(s: &str) -> RibbonId {
    RibbonId::new(s).unwrap()
}
fn layout(order: Vec<ItemId>) -> Selection {
    let source = Source {
        id: SourceId::new("source").unwrap(),
        duration_ms: None,
    };
    let items = order.iter().map(|id| Item {
        id: id.clone(),
        source: source.id.clone(),
        interval: None,
    });
    let catalog = Catalog::new(ProjectId::new("p").unwrap(), [source.clone()], items).unwrap();
    let seq = catalog
        .sequence(SequenceId::new("order").unwrap(), order)
        .unwrap();
    let ribbons = ["all", "final"].map(|name| Ribbon {
        id: ribbon(name),
        name: name.into(),
    });
    Selection::new(
        SelectionId::new("first").unwrap(),
        Arc::new(seq),
        ribbons.into(),
        &ribbon("all"),
    )
    .unwrap()
}

fn sample() -> Selection {
    let mut s = layout(["A", "B", "C", "D", "E"].map(item).into());
    for id in ["B", "E"] {
        s.move_to(&item(id), &ribbon("final")).unwrap();
    }
    s.focus_on(&item("B")).unwrap();
    s
}

#[test]
fn source_and_ribbon_use_different_neighbors_without_touching_selection() {
    let s = sample();
    let mut nav = Navigator::new(&s, 17);
    nav.isolate(&ribbon("final")).unwrap();
    assert_eq!(nav.source_neighbor(Step::Previous), Some(&item("A")));
    assert_eq!(nav.source_neighbor(Step::Next), Some(&item("C")));
    assert!(!nav.step_ribbon(Step::Previous));
    assert!(nav.step_ribbon(Step::Next));
    assert_eq!(nav.focus(), Some(&item("E")));
    assert!(!nav.step_ribbon(Step::Next));
    assert_eq!(nav.source_neighbor(Step::Next), None);
    assert!(!nav.focus_on(&item("D")));
    assert!(nav.open_source());
    assert!(nav.focus_on(&item("D")));
    assert!(nav.back());
    assert_eq!(nav.focus(), Some(&item("E")));
    assert_eq!(nav.window(60).items, ["B", "E"].map(item));
    assert!(nav.back());
    assert_eq!(nav.focus(), Some(&item("B")));
    assert!(!nav.back());
    assert_eq!(s.focus(), Some(&item("B")));
    assert_eq!(s.placement(&item("D")), Ok(&ribbon("all")));
}

#[test]
fn nested_filters_intersect_and_restore_focus_in_reverse_order() {
    let mut s = sample();
    for (id, tags) in [
        ("A", vec!["red"]),
        ("B", vec!["red", "blue"]),
        ("D", vec!["blue"]),
        ("E", vec!["red"]),
    ] {
        let note = Annotation {
            tags: tags.into_iter().map(String::from).collect(),
            ..Default::default()
        };
        s.set_annotation(&item(id), note).unwrap();
    }
    let mut nav = Navigator::new(&s, 3);
    nav.filter_tag("red");
    assert!(nav.focus_on(&item("E")));
    nav.filter_tag("blue");
    assert_eq!(nav.window(60).items, [item("B")]);
    assert!(!nav.step_ribbon(Step::Next));
    assert!(nav.back());
    assert_eq!(nav.focus(), Some(&item("E")));
    assert_eq!(nav.window(60).items, ["A", "B", "E"].map(item));
    assert!(nav.back());
    assert_eq!(nav.focus(), Some(&item("B")));
    nav.filter_tag("absent");
    assert_eq!(nav.focus(), None);
    assert_eq!(nav.window(60).total, 0);
    assert!(!nav.step_ribbon(Step::Next));
    assert!(!nav.open_source());
    assert!(nav.isolate(&ribbon("bad")).is_err());
    assert!(nav.back());
    assert!(!nav.back());
}

#[test]
fn windows_are_bounded_centered_and_clamped_at_the_edges() {
    let s = layout((0..100_000).map(|i| item(&i.to_string())).collect());
    let mut nav = Navigator::new(&s, 13);
    assert_eq!(nav.window(usize::MAX).items.len(), MAX_WINDOW);
    assert_eq!(nav.window(0).items.len(), 0);
    for (cursor, start) in [(0, 0), (50_000, 49_970), (99_999, 99_940)] {
        let target = item(&cursor.to_string());
        assert!(nav.focus_on(&target));
        let view = nav.window(60);
        assert_eq!(
            (view.revision, view.total, view.offset, view.focus),
            (13, 100_000, start, Some(cursor))
        );
        assert_eq!(view.items.len(), 60);
        assert_eq!(view.items[cursor - start], target);
    }
    nav.isolate(&ribbon("final")).unwrap();
    assert!(nav.window(1).items.is_empty());
    assert_eq!(nav.focus(), None);
}
