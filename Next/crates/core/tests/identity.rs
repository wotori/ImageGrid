use imagegrid_core::model::*;

fn item(id: &str, interval: Option<Interval>) -> Item {
    Item {
        id: ItemId::new(id).unwrap(),
        source: SourceId::new("recording").unwrap(),
        interval,
    }
}

fn source() -> Source {
    Source {
        id: SourceId::new("recording").unwrap(),
        duration_ms: Some(5000),
    }
}

fn project() -> ProjectId {
    ProjectId::new("city").unwrap()
}

#[test]
fn shared_source_allows_overlap_and_the_exact_end() {
    let a = item("a", Some(Interval::new(1000, 4000).unwrap()));
    let b = item("b", Some(Interval::new(3000, 5000).unwrap()));
    let c = item("whole", None);
    let catalog = Catalog::new(project(), [source()], [a.clone(), b.clone(), c.clone()]).unwrap();
    assert_eq!(catalog.item(&a.id), Some(&a));
    assert_eq!(catalog.item(&b.id), Some(&b));
    assert_eq!(catalog.item(&c.id).unwrap().interval, None);
    assert_eq!(catalog.source(&b.source).unwrap().duration_ms, Some(5000));
    assert_eq!(catalog.item(&a.id).unwrap().source, b.source);
    assert_eq!(b.interval.unwrap().bounds(), (3000, 5000));
}

#[test]
fn invalid_times_and_missing_sources_fail_before_construction() {
    for (a, b) in [(-1, 200), (1, 1), (2, 1), (0, 1 << 53)] {
        assert_eq!(
            Interval::new(a, b),
            Err(ModelError::InvalidRange {
                start_ms: a,
                end_ms: b
            })
        );
    }
    let cut = item("over", Some(Interval::new(0, 5001).unwrap()));
    assert_eq!(
        Catalog::new(project(), [], [cut.clone()]).unwrap_err(),
        ModelError::MissingSource(cut.source.clone())
    );
    assert_eq!(
        Catalog::new(project(), [source()], [cut.clone()]).unwrap_err(),
        ModelError::PastSourceEnd(cut.id.clone())
    );
    let mut unbounded = source();
    unbounded.duration_ms = None;
    assert!(Catalog::new(project(), [unbounded], [cut]).is_ok());
    let mut invalid = source();
    invalid.duration_ms = Some(-1);
    assert!(matches!(
        Catalog::new(project(), [invalid], []),
        Err(ModelError::InvalidDuration(_))
    ));
}

#[test]
fn duplicate_keys_and_positions_are_rejected() {
    let a = item("a", None);
    assert_eq!(ItemId::new(""), Err(ModelError::EmptyId));
    assert_eq!(
        Catalog::new(project(), [source(), source()], []).unwrap_err(),
        ModelError::DuplicateSource(a.source.clone())
    );
    assert_eq!(
        Catalog::new(project(), [source()], [a.clone(), a.clone()]).unwrap_err(),
        ModelError::DuplicateItem(a.id.clone())
    );
    let catalog = Catalog::new(project(), [source()], [a.clone()]).unwrap();
    let seq = SequenceId::new("interview").unwrap();
    assert_eq!(
        catalog
            .sequence(seq.clone(), vec![a.id.clone(), a.id.clone()])
            .unwrap_err(),
        ModelError::RepeatedPosition(a.id.clone())
    );
    let unknown = ItemId::new("missing").unwrap();
    assert_eq!(
        catalog
            .sequence(seq.clone(), vec![unknown.clone()])
            .unwrap_err(),
        ModelError::MissingItem(unknown)
    );
    assert_eq!(
        catalog
            .sequence(seq, vec![a.id.clone()])
            .unwrap()
            .position(&a.id),
        Some(0)
    );
}

#[test]
fn model_keys_and_source_order_are_independent_of_external_locators() {
    let a = item("a", None);
    let mut b = item("b", None);
    b.source = SourceId::new("other").unwrap();
    let mut paths = std::collections::HashMap::from([
        (a.source.clone(), "a/01.png"),
        (b.source.clone(), "b/01.png"),
    ]);
    let other = Source {
        id: b.source.clone(),
        duration_ms: None,
    };
    let catalog = Catalog::new(project(), [source(), other], [a.clone(), b.clone()]).unwrap();
    let order = vec![b.id.clone(), a.id.clone()];
    let seq = catalog
        .sequence(SequenceId::new("photos").unwrap(), order.clone())
        .unwrap();
    paths.insert(a.source.clone(), "c/renamed.png");
    assert_eq!(seq.order(), order);
    assert_eq!(seq.project(), &project());
    assert_eq!(seq.id().as_str(), "photos");
    assert_eq!(paths[&catalog.item(&a.id).unwrap().source], "c/renamed.png");
    assert_eq!(paths[&catalog.item(&b.id).unwrap().source], "b/01.png");
}
