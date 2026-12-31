use imagegrid_providers::{mock::*, *};
struct Limited;
impl GenerationProvider for Limited {
    fn catalog(&self) -> Vec<Model> {
        vec![Model {
            roles: vec![],
            credits: None,
            ..model()
        }]
    }
}
fn exercise(provider: &mut dyn GenerationProvider, supports_refs: bool) {
    let mut req = Request {
        model: MODEL.into(),
        params: Default::default(),
        prompt: "Harbor".into(),
        roles: vec![],
    };
    provider.check(&req).unwrap();
    req.roles.push("основа".into());
    assert_eq!(provider.check(&req).is_ok(), supports_refs);
    req.params.seed = Some(0);
    assert_eq!(provider.check(&req), Err(Error::Invalid));
    assert!(matches!(
        provider.import(),
        Err(Error::Unsupported(Call::Import))
    ));
}
#[test]
fn contracts() {
    let mut mock = MockProvider::default();
    exercise(&mut mock, true);
    assert!(mock.calls.is_empty());
    exercise(&mut Limited, false);
    let a = External {
        scope: scope(),
        id: JobId("same".into()),
    };
    let mut b = a.clone();
    b.scope.workspace = WorkspaceId("another".into());
    assert_ne!(a, b);
    assert_eq!(Call::Submit.effect(), Effect::Spend);
    assert_eq!(Call::Attach.effect(), Effect::Transfer);
    assert_eq!(Call::Download.effect(), Effect::Read);
}
