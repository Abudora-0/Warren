//! Builds the `Repo` shown in the UI from a folder.

use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::runner::Git;
use super::{remote, status};
use crate::error::WarrenError;
use crate::model::{DirtyCounts, Repo, RepoStatus};

/// Longer than the default: a first status on a big or synced repo is slow.
const SCAN_TIMEOUT: Duration = Duration::from_secs(60);

pub fn inspect(git: &Git, path: &str) -> Repo {
    let folder = Path::new(path);
    let mut repo = blank(path);

    let status = match git.run(folder, &status::ARGS, SCAN_TIMEOUT) {
        Ok(output) => status::parse(&output),
        Err(error) => {
            repo.problem = Some(describe(&error, path));
            repo.status = RepoStatus::NeedsAttention;
            return repo;
        }
    };

    let remotes = git
        .run(folder, &["remote", "-v"], SCAN_TIMEOUT)
        .map(|output| remote::parse_list(&String::from_utf8_lossy(&output)))
        .unwrap_or_default();
    (repo.remote, repo.other_remotes) = remote::pick(remotes);

    if status.head_sha.is_some() {
        repo.last_commit_at = git
            .run(folder, &["log", "-1", "--format=%ct"], SCAN_TIMEOUT)
            .ok()
            .and_then(|output| String::from_utf8_lossy(&output).trim().parse().ok());
    }

    repo.dirty = status.dirty();
    repo.head_sha = status.head_sha;
    repo.branch = status.branch;
    repo.detached = status.detached;
    repo.upstream = status.upstream;
    repo.ahead = status.ahead;
    repo.behind = status.behind;
    repo.status = classify(&repo);
    repo
}

fn classify(repo: &Repo) -> RepoStatus {
    let diverged = repo.ahead.unwrap_or(0) > 0 || repo.behind.unwrap_or(0) > 0;
    // A branch with commits and no upstream has probably never been pushed.
    let unpublished = repo.head_sha.is_some() && !repo.detached && repo.ahead.is_none();

    if repo.dirty.files > 0 || diverged {
        RepoStatus::NeedsAttention
    } else if repo.remote.is_none() {
        RepoStatus::LocalOnly
    } else if unpublished {
        RepoStatus::NeedsAttention
    } else {
        RepoStatus::InSync
    }
}

fn describe(error: &WarrenError, path: &str) -> String {
    let message = error.to_string();
    if message.contains("dubious ownership") {
        let folder = path.replace('\\', "/");
        return format!(
            "Git does not trust this folder's owner. If it is yours, run: git config --global --add safe.directory \"{folder}\""
        );
    }
    message.lines().next().unwrap_or_default().to_string()
}

fn blank(path: &str) -> Repo {
    let name = Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string());
    Repo {
        id: repo_id(path),
        path: path.to_string(),
        name,
        branch: None,
        head_sha: None,
        detached: false,
        upstream: None,
        dirty: DirtyCounts::default(),
        ahead: None,
        behind: None,
        remote: None,
        other_remotes: Vec::new(),
        status: RepoStatus::LocalOnly,
        last_commit_at: None,
        scanned_at: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|time| time.as_secs() as i64)
            .unwrap_or_default(),
        problem: None,
    }
}

/// FNV-1a over the lowercased path. Unlike `DefaultHasher` it never changes between builds.
pub fn repo_id(path: &str) -> String {
    let hash = path
        .to_lowercase()
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{git, Sandbox};

    #[test]
    fn id_ignores_case_and_stays_stable() {
        assert_eq!(repo_id(r"D:\Code\App"), repo_id(r"d:\code\app"));
        assert_eq!(repo_id("a"), "af63dc4c8601ec8c");
    }

    #[test]
    fn follows_a_repo_from_unborn_to_unpushed() {
        let sandbox = Sandbox::new();
        let path = sandbox.repo("my app ü");
        let runner = Git::open(None).unwrap();
        let read = || inspect(&runner, &path);

        let unborn = read();
        assert_eq!(unborn.name, "my app ü");
        assert_eq!(unborn.branch.as_deref(), Some("main"));
        assert_eq!(unborn.head_sha, None);
        assert_eq!(unborn.status, RepoStatus::LocalOnly);

        sandbox.write(&path, "notes.txt", "one");
        assert_eq!(read().dirty.untracked, 1);
        assert_eq!(read().status, RepoStatus::NeedsAttention);

        git(&path, &["add", "."]);
        git(&path, &["commit", "-qm", "first"]);
        let committed = read();
        assert_eq!(committed.status, RepoStatus::LocalOnly);
        assert!(committed.last_commit_at.is_some());

        let origin = sandbox.bare("origin.git");
        git(&path, &["remote", "add", "origin", &origin]);
        assert_eq!(read().status, RepoStatus::NeedsAttention);

        git(&path, &["push", "-qu", "origin", "main"]);
        assert_eq!(read().status, RepoStatus::InSync);

        git(&path, &["commit", "-qm", "second", "--allow-empty"]);
        let ahead = read();
        assert_eq!((ahead.ahead, ahead.behind), (Some(1), Some(0)));
        assert_eq!(ahead.status, RepoStatus::NeedsAttention);
    }

    #[test]
    fn reports_a_broken_repo_instead_of_failing() {
        let sandbox = Sandbox::new();
        let path = sandbox.folder("broken");
        sandbox.write(&path, ".git", "gitdir: nowhere");
        let repo = inspect(&Git::open(None).unwrap(), &path);
        assert!(repo.problem.is_some());
        assert_eq!(repo.status, RepoStatus::NeedsAttention);
    }
}
