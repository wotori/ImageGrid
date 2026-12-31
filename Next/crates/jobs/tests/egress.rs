mod common;
use imagegrid_jobs::{consent::Gate, dispatch::dispatch, recovery::poll};
use imagegrid_providers::{Call, higgsfield::generation::params, simulation::Simulator};
use std::fs;

fn contains(data: &[u8], marker: &[u8]) -> bool {
    data.windows(marker.len()).any(|b| b == marker)
}
fn clean(data: &[u8]) {
    for marker in [
        "s3-exif",
        "s3-xmp",
        "s3-gps",
        "s3-thumbnail",
        "secret",
        "s3-token",
        "s3-signed-url",
    ] {
        assert!(
            !contains(data, marker.as_bytes()),
            "unexpected private field {marker}"
        );
    }
}
#[test]
fn transfer_and_public_delivery_exclude_source_metadata_and_notes() {
    let (tmp, mut p, _) = common::setup();
    let input = tmp.path().join("metadata.png");
    let source = include_bytes!("../../../tests/security/egress/metadata.png");
    fs::write(&input, source).unwrap();
    let card = p
        .import("metadata", std::slice::from_ref(&input))
        .unwrap()
        .added
        .remove(0);
    common::reserve(&mut p, &[&card]);
    let saved = p.prepare_run().unwrap();
    let file = &saved.draft.refs[0];
    let png = p
        .checked_attachment(file, saved.attachments[0].as_ref().unwrap())
        .unwrap();
    for marker in ["s3-exif", "s3-gps", "s3-thumbnail", "s3-xmp"] {
        assert!(contains(source, marker.as_bytes()));
    }
    clean(&png);
    let mut s = Simulator::default();
    let mut g = Gate::default();
    let view = g.review(&p, &s).unwrap();
    assert_eq!(view.files[0].bytes, png.len());
    clean(&serde_json::to_vec(view).unwrap());
    let ticket = view.ticket.clone();
    assert!(s.calls.is_empty());
    let offer = g.estimate(&p, &ticket, &mut s).unwrap();
    let id = offer.id.clone();
    clean(&serde_json::to_vec(offer).unwrap());
    assert_eq!(s.calls, [Call::Attach, Call::Estimate]);
    assert_eq!(s.uploads, [("палитра".into(), png.len())]);
    g.approve(&mut p, &id, &s).unwrap();
    dispatch(&mut p, &mut s, &id).unwrap();
    poll(&mut p, &mut s, &id).unwrap();
    for (_, _, req) in &s.submitted {
        clean(&serde_json::to_vec(&params(req, &s.media, true).unwrap()).unwrap());
        assert_eq!(req.params.count, 1);
    }
    assert_eq!(
        s.calls,
        [
            Call::Attach,
            Call::Estimate,
            Call::Submit,
            Call::Submit,
            Call::Status,
            Call::Download,
            Call::Status,
            Call::Download
        ]
    );
    clean(format!("{:?}", s.calls).as_bytes());
    clean(&serde_json::to_vec(&p.accounting(&id).unwrap()).unwrap());
    let export = tmp.path().join("public");
    p.export_ribbon("main", "material", &export, false).unwrap();
    for entry in fs::read_dir(export).unwrap() {
        clean(&fs::read(entry.unwrap().path()).unwrap());
    }
    assert_eq!(fs::read(input).unwrap(), source);
    assert_eq!(
        fs::read(tmp.path().join("city/objects").join(&file.version)).unwrap(),
        source
    );
    assert_eq!(p.asset(&card).unwrap().version, file.version);
}
