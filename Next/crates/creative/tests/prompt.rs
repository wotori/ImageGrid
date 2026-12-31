use imagegrid_creative::*;
#[test]
fn exact_utf8_and_branch() {
    let s: serde_json::Value =
        serde_json::from_str(include_str!("../../../tests/scenarios/S2.json")).unwrap();
    for run in s["runs"].as_array().unwrap() {
        let b = &run["promptBlocks"];
        let mut brief = Brief::default();
        brief
            .fields
            .insert("task".into(), Some(b[0].as_str().unwrap().into()));
        let mut draft = Draft::default();
        for (i, key) in [(1, "style"), (2, "change")] {
            draft
                .blocks
                .insert(key.into(), Some(b[i].as_str().unwrap().into()));
        }
        assert_eq!(
            draft.compose(&brief).prompt.as_bytes(),
            run["prompt"].as_str().unwrap().as_bytes()
        );
        let mut other = draft.branch("new".into());
        for field in [None, Some("".into()), Some("Я <&>\r\n / % ".into())] {
            other.blocks.insert("light".into(), field);
            assert_eq!(draft.differences(&other), ["light"]);
        }
        assert!(other.compose(&brief).prompt.contains("Я <&>\n / % "));
        other.exclude.insert("light".into());
        assert_eq!(other.compose(&brief), draft.compose(&brief));
    }
}
