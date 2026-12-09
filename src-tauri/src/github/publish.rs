//! Making a GitHub repo for a folder, then sending it there.

use std::path::Path;
use std::sync::atomic::AtomicBool;

use serde_json::{json, Value};

use super::client::{Http, Reply, Urls};
use crate::error::{Result, WarrenError};
use crate::git::network::{self, Access, Credential};
use crate::git::publish::add_remote;
use crate::git::runner::Git;
use crate::model::{PublishReport, PublishRequest};

const REMOTE: &str = "origin";

/// Where the create call goes: the account itself, or an organisation.
pub fn endpoint(urls: &Urls, owner: Option<&str>) -> String {
    match owner {
        Some(org) => format!("{}/orgs/{org}/repos", urls.api),
        None => format!("{}/user/repos", urls.api),
    }
}

pub fn body(request: &PublishRequest) -> Value {
    let mut body = json!({ "name": request.name, "private": request.private });
    if !request.description.trim().is_empty() {
        body["description"] = json!(request.description.trim());
    }
    body
}

/// The address the remote will have, for showing before anything runs.
pub fn expected_url(urls: &Urls, owner: &str, name: &str) -> String {
    format!("{}/{owner}/{name}.git", urls.web)
}

/// GitHub's rules for a repo name, in plain words.
pub fn check_name(name: &str) -> Result<()> {
    let problem = if name.is_empty() {
        Some("Give the repo a name.")
    } else if name.len() > 100 {
        Some("A repo name can be at most 100 characters.")
    } else if name == "." || name == ".." {
        Some("A repo name cannot be just dots.")
    } else if name.ends_with(".git") {
        Some("Leave off the .git at the end, GitHub adds it itself.")
    } else if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        Some("Use only letters, numbers, dashes, underscores and dots.")
    } else {
        None
    };
    problem.map_or(Ok(()), |text| Err(WarrenError::Invalid(text.into())))
}

/// A folder name turned into something GitHub accepts.
pub fn suggest_name(folder: &str) -> String {
    let mut name = String::new();
    for c in folder.chars() {
        let fine = c.is_ascii_alphanumeric() || matches!(c, '_' | '.');
        match (fine, name.ends_with('-')) {
            (true, _) => name.push(c),
            (false, false) => name.push('-'),
            (false, true) => {}
        }
    }
    let name = name.trim_matches(|c| c == '-' || c == '.');
    let name = name.strip_suffix(".git").unwrap_or(name);
    let name: String = name.chars().take(100).collect();
    if name.is_empty() {
        "my-project".into()
    } else {
        name
    }
}

pub struct Created {
    pub clone_url: String,
    pub html_url: String,
}

/// Creates the repo. An error means nothing was created.
pub fn create(http: &Http, urls: &Urls, token: &str, request: &PublishRequest) -> Result<Created> {
    let owner = request.owner.as_deref();
    let reply = http.post_json(&endpoint(urls, owner), token, &body(request))?;
    if reply.status != 201 {
        return Err(refused(&reply, request));
    }
    let text = |field: &str| reply.body[field].as_str().map(str::to_string);
    let (Some(clone_url), Some(html_url)) = (text("clone_url"), text("html_url")) else {
        return Err(WarrenError::Network(
            "GitHub created the repo but sent an answer Warren could not read. Look for it on github.com.".into(),
        ));
    };
    // The remote is added from this address, so it must be on the GitHub that was asked.
    if !clone_url.starts_with(&format!("{}/", urls.web)) {
        return Err(WarrenError::Network(
            "GitHub sent an unexpected repo address, so Warren did not use it. Look for the repo on github.com.".into(),
        ));
    }
    Ok(Created {
        clone_url,
        html_url,
    })
}

fn refused(reply: &Reply, request: &PublishRequest) -> WarrenError {
    let who = request.owner.as_deref();
    let said = reply.body["message"].as_str().unwrap_or("").to_string();
    match reply.status {
        401 => WarrenError::Auth(
            "GitHub did not accept Warren's sign-in. Sign in again in Settings.".into(),
        ),
        403 => WarrenError::Invalid(match who {
            Some(org) => format!(
                "You cannot create repos in {org}, or {org} has not allowed Warren. An owner may need to approve Warren in the organisation's settings. GitHub said: {said}"
            ),
            None => format!("GitHub refused to create the repo. It said: {said}"),
        }),
        404 => WarrenError::Invalid(match who {
            Some(org) => format!(
                "GitHub does not know an organisation called {org}, or Warren is not allowed to use it."
            ),
            None => "GitHub could not find that account.".into(),
        }),
        422 => {
            let detail = |item: &Value| item["message"].as_str().map(str::to_string);
            let first = reply.body["errors"].as_array().and_then(|e| e.iter().find_map(detail));
            let taken = first.as_deref().is_some_and(|m| m.contains("already exists"));
            WarrenError::Invalid(if taken {
                format!(
                    "{} already has a repo called {}. Pick another name.",
                    who.unwrap_or("Your account"),
                    request.name
                )
            } else {
                format!("GitHub would not take that: {}", first.unwrap_or(said))
            })
        }
        _ => WarrenError::Network(format!(
            "GitHub could not create the repo ({}). {said}",
            reply.status
        )),
    }
}

/// The organisations the account belongs to. Creating in one can still be refused.
pub fn organizations(http: &Http, urls: &Urls, token: &str) -> Result<Vec<String>> {
    let reply = http.get(&format!("{}/user/orgs", urls.api), token)?;
    match (reply.status, reply.body.as_array()) {
        (200, Some(list)) => Ok(list
            .iter()
            .filter_map(|org| org["login"].as_str().map(str::to_string))
            .collect()),
        (401, _) => Err(WarrenError::Auth(
            "GitHub did not accept Warren's sign-in. Sign in again in Settings.".into(),
        )),
        _ => Err(WarrenError::Network(
            "Could not read your organisations from GitHub.".into(),
        )),
    }
}

/// Creates the repo, adds it as `origin` and pushes. An `Err` means nothing was created.
/// Once it exists, any later failure is in the report and the new remote stays,
/// so the push can be tried again. Nothing is ever deleted.
pub fn publish(
    git: &Git,
    (http, urls): (&Http, &Urls),
    credential: Credential,
    folder: &Path,
    request: &PublishRequest,
    remember: impl FnOnce() -> Result<()>,
    cancel: &AtomicBool,
) -> Result<PublishReport> {
    let created = create(http, urls, &credential.token, request)?;
    let steps = || -> Result<()> {
        add_remote(git, folder, REMOTE, &created.clone_url)?;
        remember()?;
        let access = Access {
            credential: Some(credential),
        };
        network::push(git, folder, REMOTE, &access, cancel)
    };
    let result = steps();
    Ok(PublishReport {
        url: created.html_url,
        pushed: result.is_ok(),
        error: result.err().map(|error| error.to_string()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{git as run, FakeServer, Sandbox};

    const MADE: (u16, &str) = (
        201,
        r#"{"clone_url":"{url}/amy/app.git","html_url":"{url}/amy/app"}"#,
    );

    fn urls(server: &FakeServer) -> Urls {
        Urls {
            web: server.url(),
            api: server.url(),
        }
    }

    fn request(owner: Option<&str>) -> PublishRequest {
        PublishRequest {
            account: "github.com/amy".into(),
            owner: owner.map(str::to_string),
            name: "app".into(),
            description: "  A small app  ".into(),
            private: true,
        }
    }

    fn credential() -> Credential {
        Credential {
            host: "github.com".into(),
            login: "amy".into(),
            token: "gho_secret".into(),
        }
    }

    fn make(server: &FakeServer, owner: Option<&str>) -> Result<Created> {
        create(&Http::new(), &urls(server), "gho_secret", &request(owner))
    }

    fn refusal(path: &str, answer: (u16, &str), owner: Option<&str>) -> String {
        let server = FakeServer::start(&[(path, &[answer])]);
        make(&server, owner).err().unwrap().to_string()
    }

    /// A repo with one commit on main, ready to publish.
    fn folder(sandbox: &Sandbox) -> String {
        let repo = sandbox.repo("app");
        sandbox.write(&repo, "a.txt", "a\n");
        run(&repo, &["add", "-A"]);
        run(&repo, &["commit", "-qm", "First"]);
        repo
    }

    fn remote_url(repo: &str) -> Option<String> {
        let output = Git::open(None)
            .unwrap()
            .run(
                Path::new(repo),
                &["config", "remote.origin.url"],
                crate::git::runner::TIMEOUT,
            )
            .ok()?;
        Some(String::from_utf8_lossy(&output).trim().to_string())
    }

    fn go(
        server: &FakeServer,
        repo: &str,
        owner: Option<&str>,
        remembered: &mut bool,
    ) -> Result<PublishReport> {
        publish(
            &Git::open(None).unwrap(),
            (&Http::new(), &urls(server)),
            credential(),
            Path::new(repo),
            &request(owner),
            || {
                *remembered = true;
                Ok(())
            },
            &AtomicBool::new(false),
        )
    }

    #[test]
    fn creates_a_private_repo_for_the_account_with_the_token() {
        let server = FakeServer::start(&[("/user/repos", &[MADE])]);

        let created = make(&server, None).unwrap();

        assert!(created.clone_url.ends_with("/amy/app.git"));
        let sent = &server.requests_to("/user/repos")[0];
        assert!(sent.starts_with("post "), "{sent}");
        assert!(sent.contains("authorization: bearer gho_secret"), "{sent}");
        // The fake server lower-cases what it records, which is fine for these values.
        let (_, json) = sent.split_once("\r\n\r\n").unwrap();
        let sent_body: Value = serde_json::from_str(json).unwrap();
        assert_eq!(sent_body["name"], "app");
        assert_eq!(sent_body["private"], true);
        assert_eq!(sent_body["description"], "a small app");
    }

    #[test]
    fn creates_in_an_organisation_when_asked() {
        let server = FakeServer::start(&[("/orgs/burrow/repos", &[MADE])]);

        make(&server, Some("burrow")).unwrap();

        assert_eq!(server.requests_to("/orgs/burrow/repos").len(), 1);
        assert!(server.requests_to("/user/repos").is_empty());
    }

    #[test]
    fn leaves_out_an_empty_description() {
        let mut empty = request(None);
        empty.description = "   ".into();
        assert!(body(&empty).get("description").is_none());
    }

    #[test]
    fn says_what_went_wrong_in_plain_words() {
        let taken = (
            422,
            r#"{"message":"Repository creation failed.","errors":[{"message":"name already exists on this account"}]}"#,
        );
        let said = refusal("/user/repos", taken, None);
        assert!(
            said.contains("Your account already has a repo called app"),
            "{said}"
        );

        let said = refusal(
            "/orgs/burrow/repos",
            (404, r#"{"message":"Not Found"}"#),
            Some("burrow"),
        );
        assert!(said.contains("organisation called burrow"), "{said}");

        let restricted = (403, r#"{"message":"OAuth App access restrictions"}"#);
        let said = refusal("/orgs/burrow/repos", restricted, Some("burrow"));
        assert!(
            said.contains("cannot create repos in burrow") && said.contains("OAuth App access"),
            "{said}"
        );

        let said = refusal(
            "/user/repos",
            (401, r#"{"message":"Bad credentials"}"#),
            None,
        );
        assert!(said.contains("Sign in again"), "{said}");

        let said = refusal("/user/repos", (500, r#"{"message":"Server Error"}"#), None);
        assert!(said.contains("could not create the repo (500)"), "{said}");
    }

    #[test]
    fn does_not_trust_a_repo_address_on_another_site() {
        let elsewhere = (
            201,
            r#"{"clone_url":"https://evil.example/amy/app.git","html_url":"https://evil.example/amy/app"}"#,
        );
        let said = refusal("/user/repos", elsewhere, None);
        assert!(said.contains("unexpected repo address"), "{said}");
    }

    #[test]
    fn lists_the_organisations() {
        let server = FakeServer::start(&[(
            "/user/orgs",
            &[(200, r#"[{"login":"burrow"},{"login":"warren-labs"}]"#)],
        )]);
        let orgs = organizations(&Http::new(), &urls(&server), "gho_secret").unwrap();
        assert_eq!(orgs, ["burrow", "warren-labs"]);

        let server =
            FakeServer::start(&[("/user/orgs", &[(401, r#"{"message":"Bad credentials"}"#)])]);
        let error = organizations(&Http::new(), &urls(&server), "gho_secret").unwrap_err();
        assert!(matches!(error, WarrenError::Auth(_)), "{error}");
    }

    #[test]
    fn checks_names_the_way_github_does() {
        for fine in ["app", "my-app_2.0", "A.b"] {
            assert!(check_name(fine).is_ok(), "{fine}");
        }
        for bad in ["", "..", "my app", "app.git", "näme", &"x".repeat(101)] {
            assert!(check_name(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn turns_a_folder_name_into_a_repo_name() {
        assert_eq!(suggest_name("My Cool App"), "My-Cool-App");
        assert_eq!(suggest_name("  weird  --  name!! "), "weird-name");
        assert_eq!(suggest_name("old.git"), "old");
        assert_eq!(suggest_name("日本語"), "my-project");
        assert!(check_name(&suggest_name("Projects (final) v2")).is_ok());
    }

    #[test]
    fn takes_a_folder_all_the_way_to_a_repo_on_the_server() {
        let sandbox = Sandbox::new();
        let repo = folder(&sandbox);
        let bare = sandbox.bare("hosted.git");
        let server = FakeServer::start(&[("/user/repos", &[MADE])]);
        // Stands in for GitHub's git side, which the fake server does not speak.
        let address = format!("{}/amy/app.git", server.url());
        run(
            &repo,
            &["config", &format!("url.{bare}.insteadOf"), &address],
        );
        let mut remembered = false;

        let report = go(&server, &repo, None, &mut remembered).unwrap();

        assert!(report.pushed, "{report:?}");
        assert_eq!(report.error, None);
        assert!(report.url.ends_with("/amy/app"));
        assert!(remembered);
        assert_eq!(remote_url(&repo).as_deref(), Some(address.as_str()));
        let hosted = Git::open(None).unwrap().run(
            Path::new(&bare),
            &["rev-parse", "main"],
            crate::git::runner::TIMEOUT,
        );
        assert!(hosted.is_ok());
        // The branch now tracks the new remote.
        let tracking = Git::open(None)
            .unwrap()
            .run(
                Path::new(&repo),
                &["rev-parse", "--abbrev-ref", "@{u}"],
                crate::git::runner::TIMEOUT,
            )
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&tracking).trim(), "origin/main");
    }

    #[test]
    fn keeps_the_new_remote_when_the_push_fails_so_it_can_be_retried() {
        let sandbox = Sandbox::new();
        let repo = folder(&sandbox);
        // The fake has no git side, so the push is refused after the repo was made.
        let server = FakeServer::start(&[("/user/repos", &[MADE])]);
        let mut remembered = false;

        let report = go(&server, &repo, None, &mut remembered).unwrap();

        assert!(!report.pushed);
        assert!(report.error.as_deref().is_some_and(|text| !text.is_empty()));
        assert!(!report.error.unwrap().contains("gho_secret"));
        // The repo exists on GitHub, so the remote and the account choice are kept.
        assert!(remote_url(&repo).is_some_and(|url| url.ends_with("/amy/app.git")));
        assert!(remembered);
    }

    #[test]
    fn adds_nothing_locally_when_the_name_is_taken() {
        let sandbox = Sandbox::new();
        let repo = folder(&sandbox);
        let taken = (
            422,
            r#"{"errors":[{"message":"name already exists on this account"}]}"#,
        );
        let server = FakeServer::start(&[("/user/repos", &[taken])]);
        let mut remembered = false;

        let error = go(&server, &repo, None, &mut remembered).unwrap_err();

        assert!(error.to_string().contains("Pick another name"), "{error}");
        assert_eq!(remote_url(&repo), None);
        assert!(!remembered);
    }
}
