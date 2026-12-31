//! The browser, callback listener and server live on the native side. Never
//! return a URL, callback, server response, credential or raw error over IPC.
use super::discovery::Tools;
use crate::{Call, Error};
use oauth2::{CsrfToken, PkceCodeChallenge, PkceCodeVerifier};
use serde::Serialize;
use serde_json::Value;
use url::Url;

pub const RESOURCE: &str = "https://mcp.higgsfield.ai/mcp";
pub const ISSUER: &str = "https://higgsfield.ai/_clerk";
const AUTHORIZE: &str = "https://higgsfield.ai/_clerk/oauth/authorize";
pub const TOKEN: &str = "https://higgsfield.ai/_clerk/oauth/token";
pub const CALLBACK: &str = "http://127.0.0.1:49197/oauth/callback";

pub trait Vault {
    fn save(&mut self, access: &[u8]) -> Result<(), Error>;
    fn load(&self) -> Result<Vec<u8>, Error>;
    fn clear(&mut self) -> Result<(), Error>;
}
pub trait Browser {
    fn launch(&self, url: &str) -> Result<(), Error>;
}
pub struct Grant {
    pub access: Vec<u8>,
    pub expires_at: u64,
}
pub trait Server {
    fn exchange(&mut self, endpoint: &str, form: &str) -> Result<Grant, Error>;
    /// Complete tools/list including pagination. No arbitrary tools/call entry.
    fn tools(&mut self, resource: &str, access: &[u8]) -> Result<Vec<Value>, Error>;
    fn selected_workspace(&mut self, access: &[u8]) -> Result<String, Error>;
}
#[derive(Serialize, Default, Debug)]
pub struct Status {
    pub workspace: Option<String>,
    pub tools: Tools,
    pub can_import: bool,
}
pub struct Pending {
    state: CsrfToken,
    verifier: PkceCodeVerifier,
    client: Url,
    until: u64,
}
impl Pending {
    /// The caller must own the fixed loopback listener before opening the browser.
    /// The client comes from the approved native configuration, never the webview.
    pub fn begin(
        client: Option<&str>,
        consent: bool,
        now: u64,
        browser: &impl Browser,
    ) -> Result<Self, Error> {
        let Some(client) = client else {
            return Err(Error::Unavailable);
        };
        if !consent {
            return Err(Error::Rejected);
        }
        let client = Url::parse(client).map_err(|_| Error::Invalid)?;
        if client.scheme() != "https"
            || client.path() == "/"
            || client.host_str().is_none()
            || client.password().is_some()
            || !client.username().is_empty()
            || client.fragment().is_some()
            || client.query().is_some()
        {
            return Err(Error::Invalid);
        }
        let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
        let state = CsrfToken::new_random();
        let mut url = Url::parse(AUTHORIZE).map_err(|_| Error::Invalid)?;
        url.query_pairs_mut().extend_pairs([
            ("response_type", "code"),
            ("client_id", client.as_str()),
            ("redirect_uri", CALLBACK),
            ("resource", RESOURCE),
            ("state", state.secret()),
            ("code_challenge", challenge.as_str()),
            ("code_challenge_method", "S256"),
        ]);
        browser.launch(url.as_str())?;
        Ok(Self {
            client,
            state,
            verifier,
            until: now.saturating_add(300),
        })
    }
    // Consuming self makes callback attempts one-shot, including errors.
    pub fn finish(
        self,
        callback: &str,
        now: u64,
        server: &mut impl Server,
        vault: &mut impl Vault,
    ) -> Result<Login, Error> {
        if now >= self.until {
            return Err(Error::Expired);
        }
        let mut u = Url::parse(callback).map_err(|_| Error::Invalid)?;
        let pairs: Vec<_> = u.query_pairs().into_owned().collect();
        u.set_query(None);
        let one = |field: &str| {
            let mut values = pairs
                .iter()
                .filter(|(k, _)| k == field)
                .map(|(_, v)| v.as_str());
            values
                .next()
                .filter(|s| !s.is_empty() && values.next().is_none())
        };
        if u.as_str() != CALLBACK
            || one("state") != Some(self.state.secret())
            || pairs
                .iter()
                .any(|(k, _)| k == "error" || (k == "iss" && one("iss") != Some(ISSUER)))
        {
            return Err(Error::Rejected);
        }
        let code = one("code").ok_or(Error::Rejected)?;
        let form = url::form_urlencoded::Serializer::new(String::new())
            .extend_pairs([
                ("grant_type", "authorization_code"),
                ("code", code),
                ("code_verifier", self.verifier.secret()),
                ("redirect_uri", CALLBACK),
                ("resource", RESOURCE),
                ("client_id", self.client.as_str()),
            ])
            .finish();
        let grant = server.exchange(TOKEN, &form)?;
        if grant.expires_at <= now || grant.access.is_empty() {
            return Err(Error::Expired);
        }
        vault.save(&grant.access)?;
        Ok(Login {
            expires_at: grant.expires_at,
        })
    }
}
#[derive(Default)]
pub struct Login {
    expires_at: u64,
}
impl Login {
    pub fn inspect(
        &mut self,
        now: u64,
        server: &mut impl Server,
        vault: &mut impl Vault,
    ) -> Result<Status, Error> {
        if self.expires_at == 0 {
            return Ok(Status::default());
        }
        if now >= self.expires_at {
            self.logout(vault)?;
            return Err(Error::Expired);
        }
        let token = vault.load()?;
        let inspected = Self::read_status(server, &token);
        if matches!(inspected, Err(Error::Expired | Error::Rejected)) {
            self.logout(vault)?;
        }
        inspected
    }
    fn read_status(server: &mut impl Server, token: &[u8]) -> Result<Status, Error> {
        if token.is_empty() {
            return Err(Error::Expired);
        }
        let tools = Tools::discover(&server.tools(RESOURCE, token)?);
        let workspace = if tools.workspaces {
            Some(server.selected_workspace(token)?).filter(|s| !s.trim().is_empty())
        } else {
            None
        };
        Ok(Status {
            can_import: workspace.is_some() && tools.supports(Call::Import),
            workspace,
            tools,
        })
    }
    pub fn logout(&mut self, vault: &mut impl Vault) -> Result<(), Error> {
        self.expires_at = 0;
        vault.clear()
    }
}
