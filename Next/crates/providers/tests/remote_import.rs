use imagegrid_providers::higgsfield::import::{Catalog, Example};
#[test]
fn paginate_group_keep_both_placements_and_preserve_missing_prompt() {
    let mut r = Example::open().unwrap();
    let c = Catalog::read(&mut r).unwrap();
    assert_eq!(r.reads.len(), 2);
    assert_eq!(c.rows.len(), 23);
    let all = c
        .rows
        .iter()
        .map(|p| p.placement.clone())
        .collect::<Vec<_>>();
    let works = c.choose(&all).unwrap();
    assert_eq!(works.len(), 22);
    assert_eq!(works[2].placements.len(), 2);
    assert_ne!(works[2].placements[0].folder, works[2].placements[1].folder);
    let restricted = works[3].details(&mut r).unwrap();
    assert!(restricted.prompt.is_none());
    assert_eq!(restricted.source.as_deref(), Some("study-07"));
    assert_eq!(restricted.model.as_deref(), Some("poster-test-v1"));
    assert!(works[2].details(&mut r).unwrap().prompt.is_some());
    let one = c.choose(&["p23".into()]).unwrap();
    assert_eq!(one[0].result, "r03");
    assert_eq!(one[0].placements.len(), 1);
    assert!(c.choose(&["p01".into(), "p01".into()]).is_err());
    assert!(c.choose(&["x".into()]).is_err());
    assert_eq!(r.reads.len(), 8);
    assert!(
        r.reads
            .iter()
            .all(|(name, _)| name.starts_with("list_") || name.starts_with("get_"))
    );
}
#[test]
fn cycles_and_ambiguous_ids_stop_before_transfer() {
    let raw = include_str!("../../../tests/fixtures/generation/import/pages.json");
    for data in [
        raw.replace("\"p23\"", "\"p01\""),
        raw.replace("\"next\": null", "\"next\": \"second\""),
    ] {
        let mut r = Example::parse(&data).unwrap();
        assert!(Catalog::read(&mut r).is_err());
        assert_eq!(r.reads.len(), 2);
    }
}
