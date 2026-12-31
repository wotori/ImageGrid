use imagegrid_creative::{Notebook, Reference};
use imagegrid_storage::project::*;
pub fn setup() -> (tempfile::TempDir, Project, String) {
    let temp = tempfile::tempdir().unwrap();
    let mut p = Project::create(&temp.path().join("city"), "city", "Порт").unwrap();
    let ids = p
        .import(
            "seed",
            &[
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../tests/fixtures/import"),
            ],
        )
        .unwrap()
        .added;
    p.create_selection(1, "main", "Main").unwrap();
    let mut book = Notebook::default();
    book.working
        .fields
        .insert("task".into(), Some("Порт".into()));
    p.save_book(2, &book).unwrap();
    p.publish_brief(3, None).unwrap();
    let run = reserve(&mut p, &[&ids[0]]);
    (temp, p, run)
}
pub fn reserve(p: &mut Project, refs: &[&str]) -> String {
    let mut state = p.studio().unwrap();
    let d = &mut state.book.drafts[0];
    d.brief = Some(1);
    d.refs = refs
        .iter()
        .enumerate()
        .map(|(i, id)| {
            let a = p.asset(id).unwrap();
            Reference {
                project: a.project,
                item: id.to_string(),
                version: a.version,
                role: ["палитра", "композиция"][i].into(),
                attach: true,
                note: "secret".into(),
            }
        })
        .collect();
    let rev = p.save_book(state.revision, &state.book).unwrap();
    let id = uuid::Uuid::new_v4().to_string();
    let fingerprint = p.prepare_run().unwrap().fingerprint();
    p.reserve_demo(rev, &id, &fingerprint).unwrap();
    p.reserve_demo(rev, &id, &fingerprint).unwrap();
    id
}

#[allow(dead_code)]
pub fn guarded(
    scenario: imagegrid_providers::simulation::Scenario,
    count: u8,
) -> (
    tempfile::TempDir,
    Project,
    imagegrid_providers::simulation::Simulator,
    String,
) {
    use imagegrid_jobs::consent::Gate;
    use imagegrid_providers::simulation::Simulator;
    let (tmp, mut p, _) = setup();
    let mut st = p.studio().unwrap();
    st.book.drafts[0].params.count = count;
    p.save_book(st.revision, &st.book).unwrap();
    let mut s = Simulator {
        scenario,
        ..Default::default()
    };
    let mut g = Gate::default();
    let t = g.review(&p, &s).unwrap().ticket.clone();
    let id = g.estimate(&p, &t, &mut s).unwrap().id.clone();
    g.approve(&mut p, &id, &s).unwrap();
    (tmp, p, s, id)
}
