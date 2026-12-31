//! Live access is compile-time disabled. Never accept a server URL, OAuth
//! parameters or credential from JS. Local fixture selection is independent.
use imagegrid_providers::higgsfield::auth::{Login, Status};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Mutex;

#[derive(Default)]
pub struct Account(Mutex<Option<Login>>);
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    Status {},
    Connect {},
    Logout {},
}
impl Account {
    pub fn handle(&self, action: Action) -> Result<Value, String> {
        let mut active = self.0.lock().map_err(|_| "Подключение недоступно.")?;
        if matches!(action, Action::Logout {})
            && let Some(login) = active.as_mut()
        {
            #[cfg(target_os = "macos")]
            login
                .logout(&mut mac::Keychain)
                .map_err(|_| "Не удалось удалить доступ из связки ключей.")?;
            #[cfg(not(target_os = "macos"))]
            let _ = login;
            *active = None;
        }
        // Deliberately unreachable network branch until the owner publishes CIMD,
        // reviews live discovery and explicitly opts in from this application.
        Ok(
            json!({"status":Status::default(),"reason":"Облачный импорт отключён. Нет документа клиента и подтверждённого доступа. Доступен локальный пример."}),
        )
    }
}
#[cfg(target_os = "macos")]
pub mod mac {
    use imagegrid_providers::{
        Error,
        higgsfield::auth::{Browser, Vault},
    };
    use security_framework::passwords::{
        delete_generic_password, get_generic_password, set_generic_password,
    };
    const SERVICE: &str = "ImageGrid Next · Higgsfield MCP";
    const NAME: &str = "access";
    pub struct Keychain;
    impl Vault for Keychain {
        fn save(&mut self, access: &[u8]) -> Result<(), Error> {
            set_generic_password(SERVICE, NAME, access).map_err(|_| Error::Unavailable)
        }
        fn load(&self) -> Result<Vec<u8>, Error> {
            get_generic_password(SERVICE, NAME).map_err(|_| Error::Unavailable)
        }
        fn clear(&mut self) -> Result<(), Error> {
            match delete_generic_password(SERVICE, NAME) {
                Ok(()) => Ok(()),
                Err(e) if e.code() == -25300 => Ok(()),
                _ => Err(Error::Unavailable),
            }
        }
    }
    pub struct SystemBrowser;
    impl Browser for SystemBrowser {
        fn launch(&self, url: &str) -> Result<(), Error> {
            if !url.starts_with("https://higgsfield.ai/_clerk/oauth/authorize?") {
                return Err(Error::Invalid);
            }
            std::process::Command::new("/usr/bin/open")
                .arg(url)
                .status()
                .ok()
                .filter(|s| s.success())
                .map(|_| ())
                .ok_or(Error::Unavailable)
        }
    }
}
#[test]
fn disabled_account_is_local_and_does_not_accept_credentials() {
    let a = Account::default();
    for action in [Action::Status {}, Action::Connect {}, Action::Logout {}] {
        let state = a.handle(action).unwrap();
        assert_eq!(state["status"]["can_import"], false);
        assert!(state["status"]["workspace"].is_null());
    }
    assert!(serde_json::from_value::<Action>(json!({"op":"connect","token":"invalid"})).is_err());
}
