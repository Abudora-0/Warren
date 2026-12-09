//! Fetch, pull and push. A sign-in is handed to git without touching its command line.

use std::env;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use super::changes;
use super::redact;
use super::rewrite::Lease;
use super::runner::{Git, RemoteCall, TIMEOUT};
use crate::error::{Result, WarrenError};

/// Slow links and big repos need patience. Cancel is there for the rest.
const NETWORK_TIMEOUT: Duration = Duration::from_secs(300);

/// A token for one host. It is never printed, logged or put in a command line.
pub struct Credential {
    pub host: String,
    pub login: String,
    pub token: String,
}

/// What git may use to sign in. `None` leaves it to git's own credentials.
#[derive(Default)]
pub struct Access {
    pub credential: Option<Credential>,
}

pub fn fetch(
    git: &Git,
    repo: &Path,
    remote: &str,
    access: &Access,
    cancel: &AtomicBool,
) -> Result<()> {
    talk(git, repo, &["fetch", "--quiet", remote], access, cancel)
}

/// Fast forwards only. A branch that has diverged is left for the person to sort out.
pub fn pull(git: &Git, repo: &Path, access: &Access, cancel: &AtomicBool) -> Result<()> {
    if let Some(operation) = changes::in_progress(git, repo)? {
        return Err(WarrenError::Invalid(format!(
            "A {operation} is in progress. Finish or abort it in a terminal first."
        )));
    }
    if branch(git, repo)?.is_none() {
        return Err(WarrenError::Invalid(
            "Pulling needs a branch, and this repo is on a single commit.".into(),
        ));
    }
    if upstream(git, repo).is_none() {
        return Err(WarrenError::Invalid(
            "This branch has no upstream yet, so there is nothing to pull.".into(),
        ));
    }
    let args = ["pull", "--ff-only", "--no-rebase", "--no-edit", "--quiet"];
    talk(git, repo, &args, access, cancel)
}

/// Never forces. The first push of a branch also sets its upstream.
pub fn push(
    git: &Git,
    repo: &Path,
    remote: &str,
    access: &Access,
    cancel: &AtomicBool,
) -> Result<()> {
    let Some(branch) = branch(git, repo)? else {
        return Err(WarrenError::Invalid(
            "Pushing needs a branch, and this repo is on a single commit.".into(),
        ));
    };
    if git
        .run(repo, &["rev-parse", "--verify", "--quiet", "HEAD"], TIMEOUT)
        .is_err()
    {
        return Err(WarrenError::Invalid(
            "Make a first commit before pushing.".into(),
        ));
    }
    if upstream(git, repo).is_some() {
        talk(git, repo, &["push", "--quiet"], access, cancel)
    } else {
        let args = ["push", "--quiet", "--set-upstream", remote, &branch];
        talk(git, repo, &args, access, cancel)
    }
}

/// Sends a rewritten branch. A force is only ever a lease: the remote must still hold
/// what Warren last saw, or nothing changes. Never `--force`, never a `+` refspec.
pub fn push_rewritten(
    git: &Git,
    repo: &Path,
    lease: &Lease,
    access: &Access,
    cancel: &AtomicBool,
) -> Result<()> {
    let refspec = format!("refs/heads/{}:{}", lease.branch, lease.merge);
    if !lease.forced {
        let args = ["push", "--quiet", lease.remote.as_str(), refspec.as_str()];
        return talk(git, repo, &args, access, cancel);
    }
    let expect = format!("--force-with-lease={}:{}", lease.merge, lease.expected);
    let args = [
        "push",
        "--quiet",
        expect.as_str(),
        lease.remote.as_str(),
        refspec.as_str(),
    ];
    talk(git, repo, &args, access, cancel)
}

fn branch(git: &Git, repo: &Path) -> Result<Option<String>> {
    let output = git.run(repo, &["branch", "--show-current"], TIMEOUT)?;
    Ok(Some(String::from_utf8_lossy(&output).trim().to_string()).filter(|name| !name.is_empty()))
}

fn upstream(git: &Git, repo: &Path) -> Option<String> {
    let args = ["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"];
    let output = git.run(repo, &args, TIMEOUT).ok()?;
    Some(String::from_utf8_lossy(&output).trim().to_string()).filter(|name| !name.is_empty())
}

fn talk(git: &Git, repo: &Path, args: &[&str], access: &Access, cancel: &AtomicBool) -> Result<()> {
    let (config, mut env) = access.credential.as_ref().map(sign_in).unwrap_or_default();
    // A prompt would hang with nobody to answer it.
    env.extend(ssh_batch(git, repo));
    let call = RemoteCall {
        repo,
        config: &config,
        args,
        env: &env,
        input: None,
        timeout: NETWORK_TIMEOUT,
    };
    git.run_remote(&call, cancel)
        .map(drop)
        .map_err(|error| match error {
            WarrenError::Git(text) => explain(
                &clean(&text, access),
                access
                    .credential
                    .as_ref()
                    .map(|credential| credential.login.as_str()),
            ),
            other => other,
        })
}

/// Git settings and environment that answer a sign-in request for one host.
/// The token travels in the environment of that one git process, never in its arguments.
pub fn sign_in(credential: &Credential) -> (Vec<String>, Vec<(String, String)>) {
    let helper = r#"!f() { test "$1" = get && echo username="$WARREN_GIT_USER" && echo password="$WARREN_GIT_TOKEN"; }; f"#;
    let config = vec![
        // Drops every helper git would otherwise try, including ones that open a window.
        "credential.helper=".to_string(),
        format!("credential.https://{}.helper={helper}", credential.host),
    ];
    let env = vec![
        ("WARREN_GIT_USER".to_string(), credential.login.clone()),
        ("WARREN_GIT_TOKEN".to_string(), credential.token.clone()),
    ];
    (config, env)
}

/// `ssh` that fails instead of asking for a passphrase or a password.
fn ssh_batch(git: &Git, repo: &Path) -> Option<(String, String)> {
    // A wrapper program named by GIT_SSH is not ours to change.
    if env::var_os("GIT_SSH").is_some() {
        return None;
    }
    let base = env::var("GIT_SSH_COMMAND")
        .ok()
        .filter(|command| !command.trim().is_empty())
        .or_else(|| {
            let output = git
                .query(repo, &["config", "--get", "core.sshCommand"])
                .ok()?;
            Some(String::from_utf8_lossy(&output).trim().to_string())
                .filter(|command| !command.is_empty())
        });
    Some(("GIT_SSH_COMMAND".into(), batch(base.as_deref())))
}

fn batch(base: Option<&str>) -> String {
    format!("{} -o BatchMode=yes", base.unwrap_or("ssh"))
}

/// Git's message without anything that could be a secret.
fn clean(text: &str, access: &Access) -> String {
    let mut text = redact::scrub(text);
    if let Some(credential) = access.credential.as_ref().filter(|c| !c.token.is_empty()) {
        text = text.replace(&credential.token, "***");
    }
    text
}

/// Plain words for what git said. `login` is the account Warren's sign-in was offered for.
fn explain(text: &str, login: Option<&str>) -> WarrenError {
    let has = |needles: &[&str]| needles.iter().any(|needle| text.contains(needle));

    if has(&["Permission denied (publickey"]) {
        return WarrenError::Auth(
            "SSH was refused. The key your ssh config uses for this host is not allowed on this repo, so it may belong to another account. Warren does not manage SSH keys: check which key this host or alias uses.".into(),
        );
    }
    // Checked before the network failures, since git words this as "unable to access".
    if has(&["returned error: 403", "denied to"]) {
        return WarrenError::Auth(match login {
            Some(login) => format!(
                "{login} is signed in, but GitHub says it may not do that on this repo. The repo may belong to another account. Choose a different account for it in the bar above."
            ),
            None => "GitHub refused. Git is not signed in as an account that may do that here. Choose an account for this repo in the bar above.".into(),
        });
    }
    if has(&[
        "Authentication failed",
        "could not read Username",
        "could not read Password",
        "terminal prompts disabled",
        "Invalid username or password",
        "Repository not found",
        "returned error: 401",
    ]) {
        return WarrenError::Auth(match login {
            Some(login) => format!(
                "GitHub did not accept the sign-in for {login} on this repo. That account may not have access to it, since GitHub reports a private repo as not found. Choose another account for it in the bar above, or Git's own."
            ),
            None => "Git has no sign-in it can use for this remote. For a GitHub repo, sign in under Settings and choose that account for it here.".into(),
        });
    }
    if has(&["Host key verification failed"]) {
        return WarrenError::Network(
            "This PC does not know the server yet. Connect to it once with ssh in a terminal to approve it.".into(),
        );
    }
    if has(&[
        "Could not resolve host",
        "Failed to connect",
        "Connection timed out",
        "Connection refused",
        "Connection reset",
        "Network is unreachable",
        "unable to access",
        "Could not read from remote repository",
    ]) {
        return WarrenError::Network("Could not reach the remote. Check your connection.".into());
    }
    if has(&["stale info", "force-with-lease"]) {
        return WarrenError::Invalid(
            "The remote changed since Warren last looked, so nothing was replaced. Fetch to see what is new, then decide again.".into(),
        );
    }
    if has(&["GH006", "protected branch"]) {
        return WarrenError::Invalid(
            "The remote does not allow pushing straight to this branch.".into(),
        );
    }
    if has(&[
        "non-fast-forward",
        "fetch first",
        "[rejected]",
        "Updates were rejected",
    ]) {
        return WarrenError::Invalid("The remote has newer commits. Pull first, then push.".into());
    }
    if has(&[
        "Not possible to fast-forward",
        "diverging branches",
        "Need to specify how to reconcile",
    ]) {
        return WarrenError::Invalid(
            "This branch and its upstream have both moved on. Warren only fast forwards, so merge or rebase it in a terminal.".into(),
        );
    }
    if has(&["would be overwritten", "overwritten by merge"]) {
        return WarrenError::Invalid(
            "Uncommitted changes are in the way of what the pull would change. Commit or set them aside first.".into(),
        );
    }
    let short: Vec<&str> = text.lines().take(4).collect();
    WarrenError::Git(short.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{git as run, Sandbox};
    use std::sync::atomic::Ordering;
    use std::thread;
    use std::time::Instant;

    fn runner() -> Git {
        Git::open(None).unwrap()
    }

    fn count(repo: &str, range: &str) -> String {
        let output = runner()
            .run(Path::new(repo), &["rev-list", "--count", range], TIMEOUT)
            .unwrap();
        String::from_utf8_lossy(&output).trim().to_string()
    }

    /// A bare remote with `app` cloned from it and one commit pushed.
    struct Pair {
        sandbox: Sandbox,
        app: String,
        bare: String,
    }

    impl Pair {
        fn new() -> Self {
            let sandbox = Sandbox::new();
            let bare = sandbox.bare("origin.git");
            let app = sandbox.repo("app");
            sandbox.write(&app, "a.txt", "a\n");
            run(&app, &["add", "-A"]);
            run(&app, &["commit", "-qm", "First"]);
            run(&app, &["remote", "add", "origin", &bare]);
            push(
                &runner(),
                Path::new(&app),
                "origin",
                &Access::default(),
                &AtomicBool::new(false),
            )
            .unwrap();
            Self { sandbox, app, bare }
        }

        /// Another person's clone, with `name` committed and pushed.
        fn someone_else_pushes(&self, name: &str) {
            let other = self.sandbox.folder("other");
            run(&other, &["clone", "-q", &self.bare, "."]);
            run(&other, &["config", "user.name", "Other"]);
            run(&other, &["config", "user.email", "other@example.com"]);
            self.sandbox.write(&other, name, "x\n");
            run(&other, &["add", "-A"]);
            run(&other, &["commit", "-qm", name]);
            run(&other, &["push", "-q"]);
        }

        fn commit_here(&self, name: &str) {
            self.sandbox.write(&self.app, name, "y\n");
            run(&self.app, &["add", "-A"]);
            run(&self.app, &["commit", "-qm", name]);
        }
    }

    fn no_cancel() -> AtomicBool {
        AtomicBool::new(false)
    }

    #[test]
    fn a_token_that_a_remote_prints_never_reaches_the_screen() {
        let pair = Pair::new();
        pair.commit_here("b.txt");
        let hook = Path::new(&pair.bare).join("hooks").join("pre-receive");
        std::fs::write(
            &hook,
            "#!/bin/sh
echo 'rejected for ghp_abcdefghijklmnopqrstuvwxyz0123456789 on https://amy:hunter2@example.com/x' >&2
exit 1
",
        )
        .unwrap();

        let error = push(
            &runner(),
            Path::new(&pair.app),
            "origin",
            &Access::default(),
            &no_cancel(),
        )
        .unwrap_err()
        .to_string();

        assert!(error.contains("rejected"), "{error}");
        assert!(
            !error.contains("ghp_abc") && !error.contains("hunter2") && !error.contains("amy:"),
            "{error}"
        );
    }

    #[test]
    fn the_first_push_sets_the_upstream_and_later_ones_just_work() {
        let pair = Pair::new();
        assert_eq!(
            upstream(&runner(), Path::new(&pair.app)).as_deref(),
            Some("origin/main")
        );

        pair.commit_here("b.txt");
        assert_eq!(count(&pair.app, "@{u}..HEAD"), "1");
        push(
            &runner(),
            Path::new(&pair.app),
            "origin",
            &Access::default(),
            &no_cancel(),
        )
        .unwrap();
        assert_eq!(count(&pair.app, "@{u}..HEAD"), "0");
    }

    #[test]
    fn fetch_sees_new_commits_and_pull_fast_forwards_to_them() {
        let pair = Pair::new();
        pair.someone_else_pushes("theirs.txt");
        let app = Path::new(&pair.app);

        fetch(&runner(), app, "origin", &Access::default(), &no_cancel()).unwrap();
        assert_eq!(count(&pair.app, "HEAD..@{u}"), "1");
        assert!(!app.join("theirs.txt").exists());

        pull(&runner(), app, &Access::default(), &no_cancel()).unwrap();
        assert!(app.join("theirs.txt").exists());
        assert_eq!(count(&pair.app, "HEAD..@{u}"), "0");
    }

    #[test]
    fn a_diverged_branch_is_not_merged_for_you() {
        let pair = Pair::new();
        pair.someone_else_pushes("theirs.txt");
        pair.commit_here("mine.txt");
        let app = Path::new(&pair.app);

        let error = pull(&runner(), app, &Access::default(), &no_cancel()).unwrap_err();

        assert!(error.to_string().contains("both moved on"), "{error}");
        // Nothing changed in the working tree or the history.
        assert!(!app.join("theirs.txt").exists());
        assert_eq!(count(&pair.app, "HEAD"), "2");
    }

    #[test]
    fn a_push_the_remote_would_lose_work_for_says_to_pull_first() {
        let pair = Pair::new();
        pair.someone_else_pushes("theirs.txt");
        pair.commit_here("mine.txt");

        let error = push(
            &runner(),
            Path::new(&pair.app),
            "origin",
            &Access::default(),
            &no_cancel(),
        )
        .unwrap_err();

        assert!(error.to_string().contains("Pull first"), "{error}");
        // The remote was not forced.
        assert_eq!(count(&pair.bare, "main"), "2");
    }

    #[test]
    fn refuses_what_cannot_work_before_asking_the_remote() {
        let sandbox = Sandbox::new();
        let app = sandbox.repo("app");
        let path = Path::new(&app);

        let nothing_yet =
            push(&runner(), path, "origin", &Access::default(), &no_cancel()).unwrap_err();
        assert!(
            nothing_yet.to_string().contains("first commit"),
            "{nothing_yet}"
        );

        sandbox.write(&app, "a.txt", "a\n");
        run(&app, &["add", "-A"]);
        run(&app, &["commit", "-qm", "First"]);
        let no_upstream = pull(&runner(), path, &Access::default(), &no_cancel()).unwrap_err();
        assert!(
            no_upstream.to_string().contains("no upstream"),
            "{no_upstream}"
        );

        run(&app, &["checkout", "-q", "--detach"]);
        let detached =
            push(&runner(), path, "origin", &Access::default(), &no_cancel()).unwrap_err();
        assert!(
            detached.to_string().contains("needs a branch"),
            "{detached}"
        );
    }

    #[test]
    fn a_stuck_command_can_be_stopped() {
        let sandbox = Sandbox::new();
        let app = sandbox.repo("app");
        let cancel = AtomicBool::new(false);
        let config = ["alias.nap=!sleep 30".to_string()];
        let call = RemoteCall {
            repo: Path::new(&app),
            config: &config,
            args: &["nap"],
            env: &[],
            input: None,
            timeout: Duration::from_secs(60),
        };

        let started = Instant::now();
        let result = thread::scope(|scope| {
            scope.spawn(|| {
                thread::sleep(Duration::from_millis(400));
                cancel.store(true, Ordering::Relaxed);
            });
            runner().run_remote(&call, &cancel)
        });

        assert!(matches!(result, Err(WarrenError::Cancelled)), "{result:?}");
        assert!(started.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn the_token_answers_only_for_its_own_host_and_is_not_in_the_arguments() {
        let sandbox = Sandbox::new();
        let folder = sandbox.folder("anywhere");
        let credential = Credential {
            host: "github.com".into(),
            login: "amy".into(),
            token: "gho_secret".into(),
        };
        let (config, env) = sign_in(&credential);
        assert!(config.iter().all(|setting| !setting.contains("gho_secret")));

        let ask = |host: &str| {
            let input = format!("protocol=https\nhost={host}\n\n");
            let call = RemoteCall {
                repo: Path::new(&folder),
                config: &config,
                args: &["credential", "fill"],
                env: &env,
                input: Some(input.as_bytes()),
                timeout: Duration::from_secs(30),
            };
            runner().run_remote(&call, &no_cancel())
        };

        let answer = String::from_utf8(ask("github.com").unwrap()).unwrap();
        assert!(
            answer.contains("username=amy") && answer.contains("password=gho_secret"),
            "{answer}"
        );
        // Another host gets nothing, and nobody is asked.
        assert!(ask("example.com").is_err());
    }

    #[test]
    fn the_token_is_in_the_environment_and_never_in_the_arguments() {
        let credential = Credential {
            host: "github.com".into(),
            login: "amy".into(),
            token: "gho_secret".into(),
        };
        let (config, env) = sign_in(&credential);
        assert!(config.iter().all(|setting| !setting.contains("gho_secret")));
        assert!(env.iter().any(|(_, value)| value == "gho_secret"));
    }

    #[test]
    fn says_what_went_wrong_in_plain_words() {
        let kind = |text: &str, warren: bool| match explain(text, warren.then_some("amy")) {
            WarrenError::Auth(_) => "auth",
            WarrenError::Network(_) => "network",
            WarrenError::Invalid(_) => "invalid",
            _ => "git",
        };
        assert_eq!(kind("fatal: could not read Username for 'https://github.com': terminal prompts disabled", false), "auth");
        assert_eq!(kind("remote: Invalid username or password.\nfatal: Authentication failed for 'https://github.com/a/b/'", true), "auth");
        assert_eq!(
            kind("git@github.com: Permission denied (publickey).", false),
            "auth"
        );
        assert_eq!(
            kind(
                "fatal: unable to access 'https://x/': Could not resolve host: x",
                false
            ),
            "network"
        );
        assert_eq!(kind("Host key verification failed.", false), "network");
        assert_eq!(
            kind(" ! [rejected]        main -> main (fetch first)", false),
            "invalid"
        );
        assert_eq!(
            kind(
                "remote: error: GH006: Protected branch update failed",
                false
            ),
            "invalid"
        );
        assert_eq!(
            kind("fatal: Not possible to fast-forward, aborting.", false),
            "invalid"
        );
        assert_eq!(kind("something nobody planned for", false), "git");
        let own = explain("Authentication failed", Some("amy")).to_string();
        let other = explain("Authentication failed", None).to_string();
        assert!(own.contains("for amy") && !other.contains("amy"));
    }

    #[test]
    fn explains_a_wrong_account_by_name() {
        let denied = "remote: Permission to acme/app.git denied to bob.
fatal: unable to access 'https://github.com/acme/app.git/': The requested URL returned error: 403";
        let WarrenError::Auth(message) = explain(denied, Some("bob")) else {
            panic!("a 403 is not a network problem");
        };
        assert!(
            message.contains("bob") && message.contains("another account"),
            "{message}"
        );
        assert!(matches!(explain(denied, None), WarrenError::Auth(_)));

        let hidden = "remote: Repository not found.
fatal: repository 'https://github.com/acme/app/' not found";
        let WarrenError::Auth(message) = explain(hidden, Some("bob")) else {
            panic!("expected an auth error");
        };
        assert!(
            message.contains("bob") && message.contains("private repo"),
            "{message}"
        );

        let key = "git@github-work: Permission denied (publickey).";
        let WarrenError::Auth(message) = explain(key, None) else {
            panic!("expected an auth error");
        };
        assert!(
            message.contains("SSH") && !message.contains("sign in under Settings"),
            "{message}"
        );
    }

    #[test]
    fn hides_logins_and_tokens_from_messages() {
        let text = "fatal: unable to access 'https://amy:gho_secret@github.com/a/b.git/': denied";
        let access = Access {
            credential: Some(Credential {
                host: "github.com".into(),
                login: "amy".into(),
                token: "gho_secret".into(),
            }),
        };
        let shown = clean(text, &access);
        assert!(
            !shown.contains("gho_secret") && !shown.contains("amy:"),
            "{shown}"
        );
        assert!(shown.contains("https://github.com/a/b.git/"), "{shown}");
        assert_eq!(clean("token gho_secret here", &access), "token *** here");
    }

    #[test]
    fn ssh_never_waits_for_a_person() {
        assert_eq!(batch(None), "ssh -o BatchMode=yes");
        assert_eq!(batch(Some("ssh -i key")), "ssh -i key -o BatchMode=yes");
    }
}
