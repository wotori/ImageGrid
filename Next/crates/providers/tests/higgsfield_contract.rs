use imagegrid_providers::{higgsfield::generation::*, simulation::*, *};

#[test]
fn narrow_replay_rejects_schema_drift_and_unverified_prices() {
    let r = Replay::parse(RECORD).unwrap();
    assert!(r.supports(Call::Submit));
    assert!(!r.supports(Call::Cancel));
    assert!(!r.supports(Call::Import));
    assert_eq!(r.model().credits, Some(10));
    for (from, to) in [
        ("s3-fixture-v1", "s3-fixture-v2"),
        ("demo-studio", "foreign"),
        ("poster-test-v1", "auto"),
        ("jobs_wait", "gpu_job_status"),
        ("generate_image", "generate_image_batch"),
        ("media_confirm", "media_delete"),
        ("image/png", "image/jpeg"),
        ("local-poster", "https://invalid.test"),
        ("\"capped\": true", "\"capped\": false"),
        ("\"credits_exact\": 10", "\"credits_exact\": 10.1"),
        (
            "\"retry_after\": 30",
            "\"token\": \"marker\", \"retry_after\": 30",
        ),
    ] {
        assert_ne!(RECORD.replace(from, to), RECORD);
        assert!(Replay::parse(&RECORD.replace(from, to)).is_err(), "{from}");
    }
}
#[test]
fn quote_and_per_slot_wire_params_reuse_the_same_confirmed_file() {
    let req = Request {
        model: mock::MODEL.into(),
        prompt: "Harbor".into(),
        params: Default::default(),
        roles: vec!["стиль".into()],
    };
    let mut s = Simulator::default();
    s.media.push("a".repeat(64));
    let quote = s.estimate(&req).unwrap();
    assert_eq!(quote.credits, Some(40));
    let mut approved = params(&req, &s.media, false).unwrap();
    approved["params"]["count"] = 1.into();
    assert_eq!(params(&req, &s.media, true).unwrap(), approved);
    assert!(params(&req, &["https://invalid.test/?token=marker".into()], true).is_err());
    for op in [
        Call::Attach,
        Call::Estimate,
        Call::Submit,
        Call::Status,
        Call::Download,
    ] {
        s.missing = Some(op);
        assert!(s.submit(&req, &quote, "sample", 1).is_err());
    }
    assert!(s.submitted.is_empty());
    s.missing = None;
    assert_eq!(
        s.submit(&req, &quote, "sample", 1).unwrap(),
        job("sample", 1)
    );
    assert_eq!(s.submitted[0].2.params.count, 1);
    assert_eq!(
        params(&s.submitted[0].2, &s.media, false).unwrap(),
        approved
    );
    let Reply::Complete {
        model,
        output,
        cost,
    } = s.poll("sample", 1, true).unwrap()
    else {
        panic!()
    };
    assert_eq!(model, req.model);
    assert_eq!(cost, 10);
    assert_eq!(output, result("sample", 1));
    assert!(s.fetch(1, true).unwrap().starts_with(b"\x89PNG"));
}
