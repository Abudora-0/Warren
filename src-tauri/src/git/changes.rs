//! The working tree: listing changes, staging, committing and identity.

use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use super::runner::{Git, TIMEOUT};
use super::status;
use crate::error::{Result, WarrenError};
use crate::model::{Changes, Identity};

const WRITE_TIMEOUT: Duration = Duration::from_secs(120);
/// Hooks run inside `git commit` and can take a while.
const COMMIT_TIMEOUT: Duration = Duration::from_secs(300);
const LOCK_ATTEMPTS: u32 = 4;
const LOCK_PAUSE: Duration = Duration::from_millis(250);

pub fn list(git: &Git, repo: &Path) -> Result<Changes> {
    // Every new file is listed, so what gets committed is never hidden in a folder.
    let args = [
        "status",
        "--porcelain=v2",
        "--branch",
        "-z",
        "--untracked-files=all",
    ];
    let output = git.run(repo, &args, TIMEOUT)?;
    Ok(Changes {
        files: status::parse(&output).files,
        in_progress: in_progress(git, repo)?.map(String::from),
    })
}

pub fn stage(git: &Git, repo: &Path, paths: &[String]) -> Result<()> {
    write_paths(git, repo, &["add", "--all"], paths)
}

pub fn unstage(git: &Git, repo: &Path, paths: &[String]) -> Result<()> {
    // Unlike `restore --staged`, `reset` also works before the first commit.
    write_paths(git, repo, &["reset", "--quiet"], paths)
}

fn write_paths(git: &Git, repo: &Path, command: &[&str], paths: &[String]) -> Result<()> {
    // With no paths at all, `reset` would act on everything.
    if paths.is_empty() {
        return Ok(());
    }
    // Sent on stdin because a long selection overflows the Windows command line.
    let input: Vec<u8> = paths
        .iter()
        .flat_map(|path| path.bytes().chain([0]))
        .collect();
    let mut args = vec!["--literal-pathspecs"];
    args.extend(command);
    args.extend(["--pathspec-from-file=-", "--pathspec-file-nul"]);
    write(git, repo, &args, &input, WRITE_TIMEOUT)
}

/// Commits what is staged, or everything when `stage_all` is set. Returns the new hash.
pub fn commit(
    git: &Git,
    repo: &Path,
    subject: &str,
    body: &str,
    stage_all: bool,
) -> Result<String> {
    let subject = subject.trim();
    if subject.is_empty() {
        return Err(WarrenError::Invalid("Write a commit message first.".into()));
    }
    // Everything that can be refused is checked before the index is touched.
    let changes = list(git, repo)?;
    if let Some(operation) = changes.in_progress {
        return Err(WarrenError::Invalid(format!(
            "A {operation} is in progress. Finish or abort it in a terminal first."
        )));
    }
    let nothing = if stage_all {
        changes.files.is_empty()
    } else {
        changes.files.iter().all(|file| file.staged.is_none())
    };
    if nothing {
        return Err(WarrenError::Invalid("There is nothing to commit.".into()));
    }
    let identity = identity(git, repo)?;
    if identity.name.is_none() || identity.email.is_none() {
        return Err(WarrenError::IdentityMissing);
    }

    if stage_all {
        write(git, repo, &["add", "--all"], &[], WRITE_TIMEOUT)?;
    }
    let message = match body.trim_end() {
        "" => format!("{subject}\n"),
        body => format!("{subject}\n\n{body}\n"),
    };
    let args = ["commit", "--quiet", "--file=-"];
    write(git, repo, &args, message.as_bytes(), COMMIT_TIMEOUT)?;
    let head = git.run(repo, &["rev-parse", "HEAD"], TIMEOUT)?;
    Ok(String::from_utf8_lossy(&head).trim().to_string())
}

pub fn identity(git: &Git, repo: &Path) -> Result<Identity> {
    let read = |key: &str| -> Result<Option<String>> {
        let output = git.query(repo, &["config", "--get", key])?;
        let value = String::from_utf8_lossy(&output).trim().to_string();
        Ok(Some(value).filter(|value| !value.is_empty()))
    };
    Ok(Identity {
        name: read("user.name")?,
        email: read("user.email")?,
    })
}

pub fn set_identity(git: &Git, repo: &Path, name: &str, email: &str, global: bool) -> Result<()> {
    let (name, email) = (name.trim(), email.trim());
    if name.is_empty() || email.is_empty() {
        return Err(WarrenError::Invalid(
            "Enter both a name and an email.".into(),
        ));
    }
    let scope = if global { "--global" } else { "--local" };
    for (key, value) in [("user.name", name), ("user.email", email)] {
        write(git, repo, &["config", scope, key, value], &[], TIMEOUT)?;
    }
    Ok(())
}

/// The unfinished operation, if committing now would get in its way.
pub fn in_progress(git: &Git, repo: &Path) -> Result<Option<&'static str>> {
    let output = git.run(repo, &["rev-parse", "--absolute-git-dir"], TIMEOUT)?;
    let dir = PathBuf::from(String::from_utf8_lossy(&output).trim());
    let markers = [
        ("rebase-merge", "rebase"),
        ("rebase-apply", "rebase"),
        ("MERGE_HEAD", "merge"),
        ("CHERRY_PICK_HEAD", "cherry-pick"),
        ("REVERT_HEAD", "revert"),
    ];
    Ok(markers
        .iter()
        .find(|(marker, _)| dir.join(marker).exists())
        .map(|(_, operation)| *operation))
}

/// Runs a command that changes the repo, waiting briefly if another git holds the index.
fn write(git: &Git, repo: &Path, args: &[&str], input: &[u8], timeout: Duration) -> Result<()> {
    for attempt in 1.. {
        match git.run_with_input(repo, args, input, timeout) {
            Err(WarrenError::Git(message)) if message.contains("index.lock") => {
                if attempt == LOCK_ATTEMPTS {
                    return Err(WarrenError::Git(
                        "Another git process is using this repo (index.lock exists). Close it and try again."
                            .into(),
                    ));
                }
                thread::sleep(LOCK_PAUSE);
            }
            result => return result.map(drop),
        }
    }
    unreachable!("the loop returns on success or on the last attempt")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::log::history;
    use crate::model::FileStatus;
    use crate::testing::{git, Sandbox};

    fn staged(git: &Git, repo: &Path) -> Vec<String> {
        list(git, repo)
            .unwrap()
            .files
            .into_iter()
            .filter(|file| file.staged.is_some())
            .map(|file| file.path)
            .collect()
    }

    #[test]
    fn stages_unstages_and_commits_a_selection() {
        let sandbox = Sandbox::new();
        let path = sandbox.repo("app");
        let repo = Path::new(&path);
        let runner = Git::open(None).unwrap();
        sandbox.folder("app/new folder");
        sandbox.write(&path, "new folder/a [1].txt", "a\n");
        sandbox.write(&path, "-dash.txt", "b\n");
        sandbox.write(&path, "ü.txt", "c\n");
        assert_eq!(list(&runner, repo).unwrap().files.len(), 3);

        let picked = vec!["new folder/a [1].txt".to_string(), "-dash.txt".to_string()];
        stage(&runner, repo, &picked).unwrap();
        assert_eq!(staged(&runner, repo).len(), 2);
        // Before the first commit.
        unstage(&runner, repo, &picked[1..]).unwrap();
        assert_eq!(staged(&runner, repo), ["new folder/a [1].txt"]);
        unstage(&runner, repo, &[]).unwrap();
        assert_eq!(staged(&runner, repo).len(), 1);

        let sha = commit(&runner, repo, " First ", "Body # not a comment\n", false).unwrap();
        let log = history(&runner, repo, 0, 5).unwrap().commits;
        assert_eq!(log[0].sha, sha);
        assert_eq!(log[0].subject, "First");
        assert_eq!(log[0].body, "Body # not a comment");
        assert_eq!(list(&runner, repo).unwrap().files.len(), 2);

        assert!(commit(&runner, repo, "Nothing staged", "", false).is_err());
        commit(&runner, repo, "Everything else", "", true).unwrap();
        assert!(list(&runner, repo).unwrap().files.is_empty());
    }

    #[test]
    fn sees_changes_to_files_past_the_windows_path_limit() {
        let sandbox = Sandbox::new();
        let path = sandbox.repo("app");
        let repo = Path::new(&path);
        let folder = "a-rather-long-folder-name/".repeat(11);
        let deep = sandbox.folder(&format!("app/{folder}"));
        sandbox.write(&deep, "file.txt", "one\n");
        git(&path, &["-c", "core.longpaths=true", "add", "-A"]);
        git(
            &path,
            &["-c", "core.longpaths=true", "commit", "-qm", "Deep"],
        );
        sandbox.write(&deep, "file.txt", "two\n");

        let files = list(&Git::open(None).unwrap(), repo).unwrap().files;

        assert_eq!(files.len(), 1);
        assert_eq!(files[0].unstaged, Some(FileStatus::Modified));
    }

    #[test]
    fn stages_a_deletion() {
        let sandbox = Sandbox::new();
        let path = sandbox.repo("app");
        let repo = Path::new(&path);
        let runner = Git::open(None).unwrap();
        sandbox.write(&path, "gone.txt", "x\n");
        commit(&runner, repo, "Add", "", true).unwrap();
        std::fs::remove_file(repo.join("gone.txt")).unwrap();

        stage(&runner, repo, &["gone.txt".to_string()]).unwrap();
        let files = list(&runner, repo).unwrap().files;
        assert_eq!(files[0].staged, Some(FileStatus::Deleted));
    }

    #[test]
    fn refuses_to_commit_without_an_identity_or_during_a_merge() {
        let sandbox = Sandbox::new();
        let path = sandbox.repo("app");
        let repo = Path::new(&path);
        let runner = Git::open(None).unwrap();
        sandbox.write(&path, "f.txt", "base\n");
        git(&path, &["config", "user.name", ""]);
        let refused = commit(&runner, repo, "First", "", true);
        assert!(matches!(refused, Err(WarrenError::IdentityMissing)));
        // A refused commit leaves the index alone.
        assert!(staged(&runner, repo).is_empty());

        set_identity(&runner, repo, "Test", "test@example.com", false).unwrap();
        commit(&runner, repo, "First", "", true).unwrap();
        git(&path, &["checkout", "-qb", "side"]);
        sandbox.write(&path, "f.txt", "side\n");
        commit(&runner, repo, "Side", "", true).unwrap();
        git(&path, &["checkout", "-q", "main"]);
        sandbox.write(&path, "f.txt", "main\n");
        commit(&runner, repo, "Main", "", true).unwrap();
        let merge = runner.run(repo, &["merge", "side"], TIMEOUT);
        assert!(merge.is_err());

        let changes = list(&runner, repo).unwrap();
        assert_eq!(changes.in_progress.as_deref(), Some("merge"));
        assert!(commit(&runner, repo, "Too soon", "", true).is_err());
    }

    #[test]
    fn explains_a_stuck_index_lock() {
        let sandbox = Sandbox::new();
        let path = sandbox.repo("app");
        sandbox.write(&path, "f.txt", "x\n");
        sandbox.write(&path, ".git/index.lock", "");
        let error = stage(
            &Git::open(None).unwrap(),
            Path::new(&path),
            &["f.txt".into()],
        );
        assert!(error.unwrap_err().to_string().contains("index.lock"));
    }

    #[test]
    fn a_failing_hook_stops_the_commit_and_says_why() {
        let sandbox = Sandbox::new();
        let path = sandbox.repo("app");
        sandbox.write(&path, "f.txt", "x\n");
        sandbox.write(
            &path,
            ".git/hooks/pre-commit",
            "#!/bin/sh\necho tests failed\nexit 1\n",
        );
        let error = commit(&Git::open(None).unwrap(), Path::new(&path), "x", "", true);
        assert!(error.unwrap_err().to_string().contains("tests failed"));
    }
}
