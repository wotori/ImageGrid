mod common;
use imagegrid_jobs::process;
use imagegrid_providers::mock::MockProvider;
use imagegrid_storage::{project::*, queue::Event};
#[test]
fn one_claim_and_no_revival() {
    let (temp, mut p, id) = common::setup();
    let before = p.run(&id).unwrap();
    assert!(p.transition(&id, 1, Event::Running).is_err());
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let workers = (0..2)
        .map(|_| {
            let mut other = Project::open(&temp.path().join("city"), Access::ReadWrite).unwrap();
            let id = id.clone();
            let barrier = barrier.clone();
            std::thread::spawn(move || {
                barrier.wait();
                other.transition(&id, 1, Event::ClaimDemo).unwrap()
            })
        })
        .collect::<Vec<_>>();
    assert_eq!(
        workers
            .into_iter()
            .map(|h| h.join().unwrap())
            .filter(|v| *v)
            .count(),
        1
    );
    let after = p.run(&id).unwrap();
    assert_eq!(before.snapshot, after.snapshot);
    assert_eq!(after.slots[0].attempt, 1);
    let mut m = MockProvider::default();
    m.lost = Some(2);
    m.failed = Some(3);
    for n in [2, 3, 4, 2] {
        process(&mut p, &mut m, &id, n).unwrap()
    }
    assert_eq!(m.accepted(), 3);
    assert!(!p.transition(&id, 4, Event::Running).unwrap());
    let copy = temp.path().join("copy");
    p.portable(&copy).unwrap();
    let archive = temp.path().join("archive");
    p.history_checked(
        &archive,
        &p.items().unwrap().last().unwrap().id,
        &Default::default(),
    )
    .unwrap();
    let history = temp.path().join("restored");
    Project::restore_history(&archive, &history).unwrap();
    for copy in [copy, history] {
        for _ in 0..2 {
            let mut restored = Project::open(&copy, Access::ReadWrite).unwrap();
            let r = restored.run(&id).unwrap();
            assert!(r.historical);
            assert_eq!(
                r.slots.iter().map(|s| s.state.as_str()).collect::<Vec<_>>(),
                ["sending", "unknown", "failed", "ready"]
            );
            let mut agent = MockProvider::default();
            for n in 1..=4 {
                assert!(process(&mut restored, &mut agent, &id, n).is_err())
            }
            assert!(agent.calls.is_empty());
        }
    }
}
