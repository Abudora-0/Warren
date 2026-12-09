//! What to check in a repo before it goes to GitHub, and how it gets its remote.

use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;

use super::runner::{Git, TIMEOUT};
use crate::error::{Result, WarrenError};
use crate::model::SizedPath;

/// GitHub refuses a push that holds a file bigger than this.
const LIMIT: u64 = 100 * 1024 * 1024;
const SCAN_TIMEOUT: Duration = Duration::from_secs(120);
/// More than this many names is a long list to read, and the point is made.
const MOST_LISTED: usize = 20;

#[derive(Debug)]
pub struct Check {
    pub branch: String,
    pub commits: u32,
    pub secrets: Vec<String>,
    pub large: Vec<SizedPath>,
}

/// Refuses repos that cannot be published, then looks through the whole history.
pub fn check(git: &Git, repo: &Path) -> Result<Check> {
    let text = |args: &[&str]| -> Result<String> {
        Ok(String::from_utf8_lossy(&git.run(repo, args, TIMEOUT)?)
            .trim()
            .to_string())
    };
    if git
        .run(repo, &["rev-parse", "--verify", "--quiet", "HEAD"], TIMEOUT)
        .is_err()
    {
        return Err(WarrenError::Invalid(
            "Make a first commit before publishing.".into(),
        ));
    }
    let branch = text(&["branch", "--show-current"])?;
    if branch.is_empty() {
        return Err(WarrenError::Invalid(
            "Publishing needs a branch, and this repo is on a single commit.".into(),
        ));
    }
    let remotes = text(&["remote"])?;
    if let Some(name) = remotes.lines().next() {
        return Err(WarrenError::Invalid(format!(
            "This repo already has a remote called {name}."
        )));
    }
    Ok(Check {
        branch,
        commits: text(&["rev-list", "--count", "HEAD"])?.parse().unwrap_or(0),
        secrets: secret_files(git, repo)?,
        large: large_files(git, repo)?,
    })
}

pub fn add_remote(git: &Git, repo: &Path, name: &str, url: &str) -> Result<()> {
    git.run(repo, &["remote", "add", name, url], TIMEOUT)
        .map(drop)
}

/// Every file that was ever added, on any branch, because history goes up with the push.
fn secret_files(git: &Git, repo: &Path) -> Result<Vec<String>> {
    let args = [
        "log",
        "--all",
        "--diff-filter=A",
        "--name-only",
        "-z",
        "--pretty=format:",
    ];
    let output = git.run(repo, &args, SCAN_TIMEOUT)?;
    let found: BTreeSet<String> = String::from_utf8_lossy(&output)
        .split('\0')
        .filter(|path| !path.is_empty() && looks_secret(path))
        .map(str::to_string)
        .collect();
    Ok(found.into_iter().take(MOST_LISTED).collect())
}

fn large_files(git: &Git, repo: &Path) -> Result<Vec<SizedPath>> {
    let objects = git.run(repo, &["rev-list", "--objects", "--all"], SCAN_TIMEOUT)?;
    // cat-file echoes the rest of each line, which is the file's path.
    let args = [
        "cat-file",
        "--batch-check=%(objecttype) %(objectsize) %(rest)",
    ];
    let sizes = git.run_with_input(repo, &args, &objects, SCAN_TIMEOUT)?;
    let mut found: Vec<SizedPath> = String::from_utf8_lossy(&sizes)
        .lines()
        .filter_map(|line| {
            let mut parts = line.splitn(3, ' ');
            let (kind, bytes, path) = (parts.next()?, parts.next()?, parts.next()?);
            let bytes: u64 = bytes.parse().ok()?;
            (kind == "blob" && bytes > LIMIT).then(|| SizedPath {
                path: path.to_string(),
                bytes,
            })
        })
        .collect();
    found.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.path.cmp(&b.path)));
    found.dedup();
    found.truncate(MOST_LISTED);
    Ok(found)
}

/// Names that usually hold passwords, tokens or private keys. A hint, not a scan of contents.
fn looks_secret(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    let example = ["example", "sample", "template", "dist"];
    if name == ".env" || name.starts_with(".env.") {
        return !example.iter().any(|word| name.ends_with(word));
    }
    let keys = [".pem", ".key", ".p12", ".pfx", ".jks", ".keystore", ".ppk"];
    let exact = [
        "id_rsa",
        "id_dsa",
        "id_ecdsa",
        "id_ed25519",
        "credentials.json",
        ".netrc",
        ".pypirc",
        ".git-credentials",
        "secrets.json",
        "secrets.yml",
        "secrets.yaml",
    ];
    keys.iter().any(|end| name.ends_with(end))
        || exact.contains(&name.as_str())
        || (name.starts_with("service-account") && name.ends_with(".json"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{git as run, Sandbox};

    fn runner() -> Git {
        Git::open(None).unwrap()
    }

    #[test]
    fn spots_files_that_usually_hold_secrets() {
        for secret in [
            ".env",
            "app/.env.production",
            "keys/server.pem",
            "id_ed25519",
            "deploy/Credentials.json",
            "service-account-prod.json",
            "a/b/cert.p12",
        ] {
            assert!(looks_secret(secret), "{secret}");
        }
        for fine in [
            ".env.example",
            ".env.sample",
            "src/environment.ts",
            "keyboard.rs",
            "README.md",
        ] {
            assert!(!looks_secret(fine), "{fine}");
        }
    }

    #[test]
    fn finds_a_secret_that_was_committed_and_then_deleted() {
        let sandbox = Sandbox::new();
        let repo = sandbox.repo("app");
        sandbox.write(&repo, "a.txt", "a\n");
        sandbox.write(&repo, ".env", "TOKEN=1\n");
        run(&repo, &["add", "-A"]);
        run(&repo, &["commit", "-qm", "First"]);
        run(&repo, &["rm", "-q", ".env"]);
        run(&repo, &["commit", "-qm", "Remove it"]);

        let found = check(&runner(), Path::new(&repo)).unwrap();

        // Deleting it did not take it out of the history that would be published.
        assert_eq!(found.secrets, [".env"]);
        assert_eq!((found.branch.as_str(), found.commits), ("main", 2));
    }

    #[test]
    fn finds_a_file_over_the_limit_anywhere_in_the_history() {
        let sandbox = Sandbox::new();
        let repo = sandbox.repo("app");
        let big = std::fs::File::create(Path::new(&repo).join("big.bin")).unwrap();
        big.set_len(LIMIT + 1).unwrap();
        sandbox.write(&repo, "small.txt", "x\n");
        run(&repo, &["add", "-A"]);
        run(&repo, &["commit", "-qm", "First"]);

        let found = check(&runner(), Path::new(&repo)).unwrap();

        assert_eq!(found.large.len(), 1);
        assert_eq!(found.large[0].path, "big.bin");
    }

    #[test]
    fn refuses_what_cannot_be_published() {
        let sandbox = Sandbox::new();
        let repo = sandbox.repo("app");
        let path = Path::new(&repo);

        let empty = check(&runner(), path).unwrap_err();
        assert!(empty.to_string().contains("first commit"), "{empty}");

        sandbox.write(&repo, "a.txt", "a\n");
        run(&repo, &["add", "-A"]);
        run(&repo, &["commit", "-qm", "First"]);
        run(&repo, &["remote", "add", "backup", "somewhere"]);
        let has_remote = check(&runner(), path).unwrap_err();
        assert!(
            has_remote.to_string().contains("remote called backup"),
            "{has_remote}"
        );

        run(&repo, &["remote", "remove", "backup"]);
        run(&repo, &["checkout", "-q", "--detach"]);
        let detached = check(&runner(), path).unwrap_err();
        assert!(
            detached.to_string().contains("needs a branch"),
            "{detached}"
        );
    }
}
