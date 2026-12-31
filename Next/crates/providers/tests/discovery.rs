use imagegrid_providers::{
    Call, Error,
    higgsfield::{auth::*, discovery::Tools},
};
use oauth2::{PkceCodeChallenge, PkceCodeVerifier};
use serde_json::{Value, json};
use std::cell::RefCell;
use url::Url;

#[derive(Default)]
struct Memory(Vec<u8>);
impl Vault for Memory {
    fn save(&mut self, a: &[u8]) -> Result<(), Error> {
        self.0 = a.to_vec();
        Ok(())
    }
    fn load(&self) -> Result<Vec<u8>, Error> {
        Ok(self.0.clone())
    }
    fn clear(&mut self) -> Result<(), Error> {
        self.0.clear();
        Ok(())
    }
}
#[derive(Default)]
struct Agent(RefCell<String>);
impl Browser for Agent {
    fn launch(&self, u: &str) -> Result<(), Error> {
        self.0.replace(u.to_string());
        Ok(())
    }
}
const DOC: &str = "https://example.org/next/client.json";
const SAMPLE: &[u8] = b"fixture-access";
#[derive(Default)]
struct Endpoint {
    calls: Vec<&'static str>,
    challenge: String,
    revoked: bool,
}
fn tool(s: &str) -> Value {
    json!({"name":s,"inputSchema":{"type":"object","properties":{
 "project_id":{"type":"string"},"folder_id":{"type":"string"},"cursor":{"type":"string"},
 "placement_ids":{"type":"array","items":{"type":"string"}}}}})
}
impl Server for Endpoint {
    fn exchange(&mut self, endpoint: &str, form: &str) -> Result<Grant, Error> {
        self.calls.push("exchange");
        assert_eq!(endpoint, TOKEN);
        let fields = url::form_urlencoded::parse(form.as_bytes())
            .into_owned()
            .collect::<std::collections::BTreeMap<_, _>>();
        assert_eq!(fields["code"], "value +");
        assert_eq!(fields["resource"], RESOURCE);
        assert_eq!(fields["client_id"], DOC);
        assert_eq!(fields["redirect_uri"], CALLBACK);
        let v = PkceCodeVerifier::new(fields["code_verifier"].clone());
        assert_eq!(
            PkceCodeChallenge::from_code_verifier_sha256(&v).as_str(),
            self.challenge
        );
        Ok(Grant {
            access: SAMPLE.to_owned(),
            expires_at: 50,
        })
    }
    fn tools(&mut self, r: &str, a: &[u8]) -> Result<Vec<Value>, Error> {
        self.calls.push("tools/list");
        assert_eq!(r, RESOURCE);
        assert_eq!(a, SAMPLE);
        if self.revoked {
            return Err(Error::Rejected);
        }
        Ok([
            "list_workspaces",
            "list_projects",
            "list_folders",
            "list_project_assets",
            "get_project_asset_source",
            "get_project_asset_details",
            "delete_project",
            "generate",
        ]
        .map(tool)
        .into())
    }
    fn selected_workspace(&mut self, a: &[u8]) -> Result<String, Error> {
        self.calls.push("list_workspaces");
        assert_eq!(a, SAMPLE);
        Ok("example".into())
    }
}
fn start(s: &mut Endpoint) -> (Pending, String) {
    let b = Agent::default();
    let p = Pending::begin(Some(DOC), true, 1, &b).unwrap();
    let u = Url::parse(&b.0.borrow()).unwrap();
    let args = u
        .query_pairs()
        .into_owned()
        .collect::<std::collections::BTreeMap<_, _>>();
    assert_eq!(args["code_challenge_method"], "S256");
    assert_eq!(args["resource"], RESOURCE);
    assert!(!args.contains_key("code_verifier"));
    s.challenge = args["code_challenge"].clone();
    (p, format!("{CALLBACK}?state={}", args["state"]))
}
#[test]
fn no_client_no_consent_or_invalid_configuration_cannot_open_browser() {
    let b = Agent::default();
    for (doc, grant) in [
        (None, true),
        (Some(DOC), false),
        (Some("http://example.org/client"), true),
        (Some("https://a@b/client"), true),
    ] {
        assert!(Pending::begin(doc, grant, 0, &b).is_err());
    }
    assert!(b.0.borrow().is_empty())
}
#[test]
fn state_error_denial_timeout_and_wrong_origin_do_not_exchange() {
    let (mut s, mut v) = (Endpoint::default(), Memory::default());
    for i in 0..7 {
        let (p, u) = start(&mut s);
        let callback = match i {
            0 => format!("{u}&error=access_denied"),
            1 => format!("{u}x&code=z"),
            2 => format!("{u}&code=z&state=second"),
            3 => format!("{u}&code=z&iss=other"),
            4 => format!("{u}&code=z").replace("49197", "50000"),
            5 => format!("{u}&code=z&code=z"),
            _ => format!("{u}&code=z"),
        };
        assert!(
            p.finish(&callback, if i == 6 { 301 } else { 2 }, &mut s, &mut v)
                .is_err()
        )
    }
    assert!(s.calls.is_empty());
    assert!(v.0.is_empty())
}
#[test]
fn redacted_read_only_discovery_and_expiry_or_explicit_logout() {
    for expire in [true, false] {
        let (mut s, mut v) = (Endpoint::default(), Memory::default());
        let (p, u) = start(&mut s);
        let mut login = p
            .finish(&format!("{u}&code=value%20%2B"), 2, &mut s, &mut v)
            .unwrap();
        let status = login.inspect(3, &mut s, &mut v).unwrap();
        assert!(
            status.can_import
                && !status.tools.prompt
                && status.tools.source
                && status.tools.details
        );
        assert!(!status.tools.supports(Call::Submit) && !status.tools.supports(Call::Attach));
        assert!(
            !serde_json::to_string(&status)
                .unwrap()
                .contains("fixture-access")
        );
        if expire {
            assert_eq!(
                login.inspect(50, &mut s, &mut v).unwrap_err(),
                Error::Expired
            )
        } else {
            login.logout(&mut v).unwrap()
        }
        assert!(v.0.is_empty());
        assert!(
            login
                .inspect(51, &mut s, &mut v)
                .unwrap()
                .workspace
                .is_none()
        );
        assert_eq!(s.calls, ["exchange", "tools/list", "list_workspaces"]);
    }
}
#[test]
fn reject_ambiguous_or_incompatible_inputs() {
    let t = tool("get_project_asset_prompt");
    assert!(Tools::discover(std::slice::from_ref(&t)).prompt);
    assert!(!Tools::discover(&[t.clone(), t.clone()]).prompt);
    for (path, value) in [
        ("required", json!(["upload"])),
        ("properties", json!({})),
        ("oneOf", json!([])),
    ] {
        let mut bad = t.clone();
        bad["inputSchema"][path] = value;
        assert!(!Tools::discover(&[bad]).prompt);
    }
}

#[test]
fn server_revocation_clears_the_vault_before_local_expiry() {
    let (mut s, mut v) = (Endpoint::default(), Memory::default());
    let (p, u) = start(&mut s);
    let mut login = p
        .finish(&format!("{u}&code=value%20%2B"), 2, &mut s, &mut v)
        .unwrap();
    s.revoked = true;
    assert_eq!(
        login.inspect(3, &mut s, &mut v).unwrap_err(),
        Error::Rejected
    );
    assert!(v.0.is_empty());
    assert!(
        login
            .inspect(4, &mut s, &mut v)
            .unwrap()
            .workspace
            .is_none()
    );
    assert_eq!(s.calls, ["exchange", "tools/list"]);
}
