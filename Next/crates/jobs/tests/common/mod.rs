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
