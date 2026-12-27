//! Signing in with GitHub's device flow: the person approves a short code in the browser.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::Value;

use super::client::{Http, Urls};
use super::secrets::Vault;
use crate::error::{Result, WarrenError};
use crate::model::Account;
use crate::store::Store;

/// Needed to create repos and read their checks. See docs/V1_1_PLAN.md.
const SCOPE: &str = "repo";
const GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";
/// Network blips while waiting for the person are forgiven this many times in a row.
const FORGIVEN_FAILURES: u32 = 3;
const EXPIRED: &str = "The code ran out before it was approved. Start again.";

/// The public id of Warren's GitHub app. It is not a secret.
pub fn client_id() -> Option<String> {
    let id = std::env::var("WARREN_GITHUB_CLIENT_ID")
        .ok()
        .or_else(|| option_env!("WARREN_GITHUB_CLIENT_ID").map(String::from))?;
    Some(id.trim().to_string()).filter(|id| !id.is_empty())
}

pub struct DeviceCode {
    device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    pub interval: u64,
}

#[derive(PartialEq)]
pub struct Granted {
    token: String,
    scopes: Vec<String>,
}

// Written by hand so that printing one, in a panic or a failed assert, never shows the secret.
impl std::fmt::Debug for DeviceCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DeviceCode")
            .field("device_code", &"***")
            .field("user_code", &self.user_code)
            .field("verification_uri", &self.verification_uri)
            .finish()
    }
}

impl std::fmt::Debug for Granted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Granted")
            .field("token", &"***")
            .field("scopes", &self.scopes)
            .finish()
    }
}

#[derive(Debug, PartialEq)]
pub enum Poll {
    Pending,
    SlowDown,
    Done(Granted),
    Denied,
    Expired,
}

#[derive(Debug, PartialEq)]
pub enum Outcome {
    SignedIn(Account),
    Failed(String),
    Cancelled,
}

pub fn request_code(http: &Http, urls: &Urls, client_id: &str) -> Result<DeviceCode> {
    let url = format!("{}/login/device/code", urls.web);
    let reply = http.post_form(&url, &[("client_id", client_id), ("scope", SCOPE)])?;
    if let Some(error) = text(&reply.body, "error") {
        return Err(explain(&error));
    }
    let unexpected =
        || WarrenError::Network("GitHub's sign-in answer was not what Warren expected.".into());
    let code = DeviceCode {
        device_code: text(&reply.body, "device_code").ok_or_else(unexpected)?,
        user_code: text(&reply.body, "user_code").ok_or_else(unexpected)?,
        verification_uri: text(&reply.body, "verification_uri").ok_or_else(unexpected)?,
        expires_in: number(&reply.body, "expires_in").unwrap_or(900),
        interval: number(&reply.body, "interval").unwrap_or(5),
    };
    // The page is opened for the person, so it must be on the GitHub that was asked.
    if !code.verification_uri.starts_with(&format!("{}/", urls.web)) {
        return Err(WarrenError::Network(
            "GitHub sent an unexpected sign-in address.".into(),
        ));
    }
    Ok(code)
}

fn poll(http: &Http, urls: &Urls, client_id: &str, code: &DeviceCode) -> Result<Poll> {
    let url = format!("{}/login/oauth/access_token", urls.web);
    let form = [
        ("client_id", client_id),
        ("device_code", code.device_code.as_str()),
        ("grant_type", GRANT),
    ];
    let reply = http.post_form(&url, &form)?;
    if let Some(token) = text(&reply.body, "access_token") {
        let scopes = text(&reply.body, "scope")
            .unwrap_or_default()
            .split(',')
            .filter(|scope| !scope.is_empty())
            .map(String::from)
            .collect();
        return Ok(Poll::Done(Granted { token, scopes }));
    }
    match text(&reply.body, "error").as_deref() {
        Some("authorization_pending") => Ok(Poll::Pending),
        Some("slow_down") => Ok(Poll::SlowDown),
        Some("expired_token") => Ok(Poll::Expired),
        Some("access_denied") => Ok(Poll::Denied),
        Some(other) => Err(explain(other)),
        None => Err(WarrenError::Network(
            "GitHub's sign-in answer was not what Warren expected.".into(),
        )),
    }
}

fn explain(error: &str) -> WarrenError {
    let message = match error {
        "device_flow_disabled" => {
            "Device sign-in is switched off for Warren's GitHub app. Turn on device flow in the app's settings on GitHub."
                .to_string()
        }
        "incorrect_client_credentials" => "GitHub does not recognise this build of Warren. Its client id is wrong.".to_string(),
        other => format!("GitHub refused the sign-in ({other})."),
    };
    WarrenError::Invalid(message)
}

/// Waits for the person to approve, then keeps the token and the account.
/// `pause` is how long to wait, replaceable so tests need not.
pub fn wait_for_approval(
    http: &Http,
    urls: &Urls,
    client_id: &str,
    code: &DeviceCode,
    cancel: &AtomicBool,
    keep: (&Vault, &Store),
    pause: impl Fn(Duration),
) -> Outcome {
    let deadline = Instant::now() + Duration::from_secs(code.expires_in);
    let mut interval = code.interval;
    let mut failures = 0;
    loop {
        pause(Duration::from_secs(interval));
        if cancel.load(Ordering::Relaxed) {
            return Outcome::Cancelled;
        }
        if Instant::now() >= deadline {
            return Outcome::Failed(EXPIRED.into());
        }
        match poll(http, urls, client_id, code) {
            Ok(Poll::Pending) => failures = 0,
            Ok(Poll::SlowDown) => interval += 5,
            Ok(Poll::Expired) => return Outcome::Failed(EXPIRED.into()),
            Ok(Poll::Denied) => {
                return Outcome::Failed("You declined the request on GitHub.".into())
            }
            Ok(Poll::Done(granted)) => return finish(http, urls, granted, keep),
            Err(WarrenError::Network(_)) if failures < FORGIVEN_FAILURES => failures += 1,
            Err(error) => return Outcome::Failed(error.to_string()),
        }
    }
}

fn finish(http: &Http, urls: &Urls, granted: Granted, (vault, store): (&Vault, &Store)) -> Outcome {
    let account = match who(http, urls, &granted) {
        Ok(account) => account,
        Err(error) => return Outcome::Failed(error.to_string()),
    };
    if let Err(error) = vault.save(&account.id, &granted.token) {
        return Outcome::Failed(error.to_string());
    }
    if let Err(error) = store.save_account(&account) {
        // Better no token than one nothing points at.
        let _ = vault.delete(&account.id);
        return Outcome::Failed(error.to_string());
    }
    Outcome::SignedIn(account)
}

fn who(http: &Http, urls: &Urls, granted: &Granted) -> Result<Account> {
    let reply = http.get(&format!("{}/user", urls.api), &granted.token)?;
    if reply.status != 200 {
        return Err(WarrenError::Invalid(
            "GitHub did not accept the new sign-in.".into(),
        ));
    }
    let login = text(&reply.body, "login")
        .ok_or_else(|| WarrenError::Network("GitHub did not say who signed in.".into()))?;
    Ok(Account {
        id: format!("{}/{login}", urls.host()),
        host: urls.host().to_string(),
        login,
        name: text(&reply.body, "name"),
        scopes: granted.scopes.clone(),
    })
}

fn text(body: &Value, key: &str) -> Option<String> {
    body.get(key)?
        .as_str()
        .map(String::from)
        .filter(|text| !text.is_empty())
}

fn number(body: &Value, key: &str) -> Option<u64> {
    body.get(key)?.as_u64()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{FakeServer, Sandbox};
    use std::cell::RefCell;
    use std::path::Path;

    const TOKEN: &str = "gho_secrettoken";
    const CODE: (u16, &str) = (
        200,
        r#"{"device_code":"dc","user_code":"ABCD-1234","verification_uri":"{url}/login/device","expires_in":900,"interval":0}"#,
    );
    const TOKEN_REPLY: (u16, &str) = (
        200,
        r#"{"access_token":"gho_secrettoken","scope":"repo","token_type":"bearer"}"#,
    );
    const USER: (u16, &str) = (200, r#"{"login":"amy","name":"Amy A"}"#);

    fn pending() -> (u16, &'static str) {
        (200, r#"{"error":"authorization_pending"}"#)
    }

    fn urls(server: &FakeServer) -> Urls {
        Urls {
            web: server.url(),
            api: server.url(),
        }
    }

    fn start(server: &FakeServer) -> (Urls, DeviceCode) {
        let urls = urls(server);
        let code = request_code(&Http::new(), &urls, "client").unwrap();
        (urls, code)
    }

    fn wait(server: &FakeServer, cancel: bool) -> (Outcome, Vault, Store, Vec<u64>, Sandbox) {
        let sandbox = Sandbox::new();
        let vault = Vault::named(&format!("WarrenTest-{}-auth", std::process::id()));
        let store = Store::open(Path::new(&sandbox.folder("data"))).unwrap();
        let (urls, code) = start(server);
        let pauses = RefCell::new(Vec::new());
        let outcome = wait_for_approval(
            &Http::new(),
            &urls,
            "client",
            &code,
            &AtomicBool::new(cancel),
            (&vault, &store),
            |wait| pauses.borrow_mut().push(wait.as_secs()),
        );
        (outcome, vault, store, pauses.into_inner(), sandbox)
    }

    // `cargo test real_github -- --ignored` with the client id set. It only asks for a code,
    // which runs out by itself when nobody approves it.
    #[test]
    #[ignore = "reaches the real GitHub"]
    fn real_github_hands_out_a_sign_in_code() {
        let client_id = client_id().expect("set WARREN_GITHUB_CLIENT_ID");
        let urls = Urls {
            web: "https://github.com".into(),
            api: "https://api.github.com".into(),
        };
        let code = request_code(&Http::new(), &urls, &client_id).expect("no code from GitHub");
        assert!(!code.user_code.is_empty());
    }

    #[test]
    fn printing_a_grant_or_a_code_hides_the_secret() {
        let granted = Granted {
            token: "gho_sekrit".into(),
            scopes: vec!["repo".into()],
        };
        let code = DeviceCode {
            device_code: "device_sekrit".into(),
            user_code: "ABCD-1234".into(),
            verification_uri: "https://github.com/login/device".into(),
            expires_in: 900,
            interval: 5,
        };
        let shown = format!(
            "{granted:?} {:?} {code:?}",
            Poll::Done(Granted {
                token: "gho_sekrit".into(),
                scopes: vec![]
            })
        );
        assert!(!shown.contains("sekrit"), "{shown}");
        assert!(shown.contains("ABCD-1234"));
    }

    #[test]
    fn asks_for_a_code_and_reads_it() {
        let server = FakeServer::start(&[("/login/device/code", &[CODE])]);
        let (_, code) = start(&server);

        assert_eq!(code.user_code, "ABCD-1234");
        assert_eq!(code.expires_in, 900);
        let asked = server.requests_to("/login/device/code");
        assert!(asked[0].contains("client_id=client"), "{}", asked[0]);
        assert!(asked[0].contains("scope=repo"), "{}", asked[0]);
    }

    #[test]
    fn refuses_a_sign_in_page_on_another_site() {
        let page = (
            200,
            r#"{"device_code":"dc","user_code":"X","verification_uri":"https://evil.example/login/device"}"#,
        );
        let server = FakeServer::start(&[("/login/device/code", &[page])]);

        let error = request_code(&Http::new(), &urls(&server), "client").unwrap_err();

        assert!(
            error.to_string().contains("unexpected sign-in address"),
            "{error}"
        );
    }

    #[test]
    fn says_why_a_code_was_refused() {
        let refused = (200, r#"{"error":"device_flow_disabled"}"#);
        let server = FakeServer::start(&[("/login/device/code", &[refused])]);

        let error = request_code(&Http::new(), &urls(&server), "client").unwrap_err();

        assert!(error.to_string().contains("device flow"), "{error}");
    }

    #[test]
    fn signs_in_after_a_wait_and_keeps_the_token_safe() {
        let slow = (200, r#"{"error":"slow_down"}"#);
        let server = FakeServer::start(&[
            ("/login/device/code", &[CODE]),
            ("/login/oauth/access_token", &[pending(), slow, TOKEN_REPLY]),
            ("/user", &[USER]),
        ]);

        let (outcome, vault, store, pauses, _sandbox) = wait(&server, false);

        let Outcome::SignedIn(account) = outcome else {
            panic!("did not sign in: {outcome:?}");
        };
        assert_eq!(account.login, "amy");
        assert_eq!(account.name.as_deref(), Some("Amy A"));
        assert_eq!(account.scopes, ["repo"]);
        assert_eq!(
            account.id,
            format!("{}/amy", server.url().trim_start_matches("http://"))
        );
        // The server's pace is obeyed: slow_down adds five seconds.
        assert_eq!(pauses, [0, 0, 5]);
        assert_eq!(vault.load(&account.id).unwrap().as_deref(), Some(TOKEN));
        assert_eq!(store.accounts().unwrap(), std::slice::from_ref(&account));
        let asked = server.requests_to("/user");
        assert!(
            asked[0].contains(&format!("authorization: bearer {TOKEN}")),
            "{}",
            asked[0]
        );
        vault.delete(&account.id).unwrap();
    }

    #[test]
    fn stops_when_declined_expired_or_cancelled() {
        let declined = (200, r#"{"error":"access_denied"}"#);
        let server = FakeServer::start(&[
            ("/login/device/code", &[CODE]),
            ("/login/oauth/access_token", &[declined]),
        ]);
        let (outcome, ..) = wait(&server, false);
        assert_eq!(
            outcome,
            Outcome::Failed("You declined the request on GitHub.".into())
        );

        let expired = (200, r#"{"error":"expired_token"}"#);
        let server = FakeServer::start(&[
            ("/login/device/code", &[CODE]),
            ("/login/oauth/access_token", &[expired]),
        ]);
        let (outcome, ..) = wait(&server, false);
        assert_eq!(outcome, Outcome::Failed(EXPIRED.into()));

        let server = FakeServer::start(&[("/login/device/code", &[CODE])]);
        let (outcome, ..) = wait(&server, true);
        assert_eq!(outcome, Outcome::Cancelled);
        assert!(server.requests_to("/login/oauth/access_token").is_empty());
    }

    #[test]
    fn a_refused_token_is_not_kept_or_shown() {
        let rejected = (401, r#"{"message":"Bad credentials"}"#);
        let server = FakeServer::start(&[
            ("/login/device/code", &[CODE]),
            ("/login/oauth/access_token", &[TOKEN_REPLY]),
            ("/user", &[rejected]),
        ]);

        let (outcome, _, store, _, _sandbox) = wait(&server, false);

        let Outcome::Failed(message) = outcome else {
            panic!("should have failed: {outcome:?}");
        };
        assert!(!message.contains(TOKEN), "{message}");
        assert!(store.accounts().unwrap().is_empty());
    }

    #[test]
    fn gives_up_after_a_few_unreadable_answers() {
        // The poll path is unknown to the server, so every answer is a 404 with no meaning.
        let server = FakeServer::start(&[("/login/device/code", &[CODE])]);

        let (outcome, ..) = wait(&server, false);

        assert!(matches!(outcome, Outcome::Failed(_)), "{outcome:?}");
        assert_eq!(server.requests_to("/login/oauth/access_token").len(), 4);
    }
}
