mod common;
use imagegrid_jobs::process;
use imagegrid_providers::{Call, External, ResultId, mock::*};
use imagegrid_storage::project::*;
#[test]
fn ingest_and_lineage_dag() {
    let (tmp, mut p, a) = common::setup();
    let id = p.items().unwrap()[0].id.clone();
    let b = common::reserve(&mut p, &[&id]);
    let mut provider = MockProvider::default();
    for (run, order) in [(&a, [3, 1, 4, 2]), (&b, [4, 2, 1, 3])] {
        for n in order {
            process(&mut p, &mut provider, run, n).unwrap()
        }
        process(&mut p, &mut provider, run, 2).unwrap();
    }
    let items = p.items().unwrap();
    assert_eq!(
        items[2..]
            .iter()
            .map(|i| i.title.as_str())
            .collect::<Vec<_>>(),
        ["A1", "A2", "A3", "A4", "B1", "B2", "B3", "B4"]
    );
    assert_eq!(p.verify_originals().unwrap(), 6);
    let c = common::reserve(&mut p, &[&items[3].id, &items[8].id]);
    process(&mut p, &mut provider, &c, 1).unwrap();
    let child = p.items().unwrap().pop().unwrap().id;
    let graph = p.lineage(&child, 2, 10).unwrap();
    assert_eq!(graph.links.len(), 4);
    assert_eq!(graph.nodes.len(), 4);
    assert_eq!(graph.links.iter().filter(|e| e.parent == id).count(), 2);
    assert_eq!(graph.links[0].role, "палитра");
    assert_eq!(graph.links[1].role, "композиция");
    assert!(p.lineage(&child, 8, 2).unwrap().more);
    let snapshot = p.run(&c).unwrap().snapshot;
    let mark = tmp
        .path()
        .join("city/objects")
        .join(&snapshot.draft.refs[0].version);
    std::fs::rename(mark, tmp.path().join("offline")).unwrap();
    let graph = p.lineage(&child, 1, 20).unwrap();
    assert!(graph.nodes.iter().any(|a| !a.available));
    assert_eq!(graph.links.len(), 2);
}
#[test]
fn interrupted_and_invalid_downloads_never_cause_a_second_submission() {
    let (tmp, mut p, id) = common::setup();
    let mut m = MockProvider::default();
    m.broken = Some(1);
    assert!(process(&mut p, &mut m, &id, 1).is_err());
    let result = External {
        scope: scope(),
        id: ResultId(job_id(&id, 1)),
    };
    assert!(p.ingest_result(&id, 1, &result, b"broken").is_err());
    assert_eq!(p.items().unwrap().len(), 2);
    drop(p);
    let mut p = Project::open(&tmp.path().join("city"), Access::ReadWrite).unwrap();
    m.broken = None;
    process(&mut p, &mut m, &id, 1).unwrap();
    assert_eq!(
        m.calls.iter().filter(|(c, _)| *c == Call::Submit).count(),
        1
    );
    let item = p.ingest_result(&id, 1, &result, &[]).unwrap();
    assert!(p.asset(&item).unwrap().available);
    assert_eq!(p.items().unwrap().len(), 3);
}
