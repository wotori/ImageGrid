use imagegrid_providers::{mock::*, *};
fn request() -> Request {
    Request {
        model: MODEL.into(),
        params: Default::default(),
        roles: vec![],
        prompt: "Город".into(),
    }
}
#[test]
fn deterministic() {
    let simulate = || {
        let mut m = MockProvider::default();
        let req = request();
        let q = m.estimate(&req).unwrap();
        let jobs = (1..=4)
            .map(|i| m.submit(&req, &q, "A", i).unwrap())
            .collect::<Vec<_>>();
        let mut out = vec![];
        for n in [3, 1, 4, 2] {
            let j = &jobs[n as usize - 1];
            assert_eq!(m.status(j), Ok(Status::Running));
            m.complete(j).unwrap();
            let Ok(Status::Ready(id)) = m.status(j) else {
                panic!()
            };
            out.push(m.download(&id).unwrap());
        }
        (jobs, out, m.calls)
    };
    assert_eq!(simulate(), simulate());
}
#[test]
fn no_implicit_retries() {
    let mut m = MockProvider::default();
    let req = request();
    let mut bad = req.clone();
    bad.params.aspect = "0:1".into();
    assert_eq!(m.estimate(&bad), Err(Error::Invalid));
    let q = m.estimate(&req).unwrap();
    m.now = 60;
    assert_eq!(m.submit(&req, &q, "A", 1), Err(Error::Expired));
    assert_eq!(m.accepted(), 0);
    let q = m.estimate(&req).unwrap();
    m.lost = Some(1);
    m.failed = Some(2);
    m.broken = Some(3);
    let lost = m.submit(&req, &q, "A", 1).unwrap_err();
    assert!(!lost.definitely_not_submitted());
    assert_eq!(m.accepted(), 1);
    let job = m.submit(&req, &q, "A", 2).unwrap();
    assert_eq!(m.status(&job), Ok(Status::Failed));
    let job = m.submit(&req, &q, "A", 3).unwrap();
    m.complete(&job).unwrap();
    let Ok(Status::Ready(id)) = m.status(&job) else {
        panic!()
    };
    assert_eq!(m.download(&id), Err(Error::Unavailable));
    m.broken = None;
    assert!(m.download(&id).is_ok());
    assert_eq!(m.accepted(), 3);
}

#[test]
fn same_slot_number_in_other_runs_is_still_pending() {
    let mut m = MockProvider::default();
    let req = request();
    let q = m.estimate(&req).unwrap();
    let first = m.submit(&req, &q, "A", 1).unwrap();
    let second = m.submit(&req, &q, "B", 1).unwrap();
    m.complete(&first).unwrap();
    assert!(matches!(m.status(&first), Ok(Status::Ready(_))));
    assert_eq!(m.status(&second), Ok(Status::Running));
    assert!(
        m.download(&External {
            scope: scope(),
            id: ResultId(second.id.0.clone())
        })
        .is_err()
    );
    let mut foreign = second.clone();
    foreign.scope.workspace = WorkspaceId("other".into());
    assert_eq!(m.complete(&foreign), Err(Error::Invalid));
    assert_eq!(m.status(&second), Ok(Status::Running));
}
