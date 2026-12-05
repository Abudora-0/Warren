//! Commit history and the files each commit touched.

use std::collections::HashSet;
use std::path::Path;

use super::runner::{Git, TIMEOUT};
use super::status;
use crate::error::{Result, WarrenError};
use crate::model::{Commit, CommitDetails, CommitFile, History};

/// NUL separated, because a message may contain any other byte.
const FORMAT: &str = "--format=%H%x00%P%x00%an%x00%ae%x00%at%x00%s%x00%b";
const FIELDS: usize = 7;

pub fn history(git: &Git, repo: &Path, skip: u32, limit: u32) -> Result<History> {
    if !has_commits(git, repo)? {
        return Ok(History {
            commits: Vec::new(),
            has_more: false,
        });
    }
    let count = format!("--max-count={}", limit.saturating_add(1));
    let skip = format!("--skip={skip}");
    let args = ["log", "-z", "--no-show-signature", &count, &skip, FORMAT];
    let mut commits = parse(&git.run(repo, &args, TIMEOUT)?);
    let has_more = commits.len() > limit as usize;
    commits.truncate(limit as usize);

    if has_remote_branches(git, repo)? {
        let args = ["rev-list", "HEAD", "--not", "--remotes"];
        let output = git.run(repo, &args, TIMEOUT)?;
        let output = String::from_utf8_lossy(&output);
        let unpushed: HashSet<&str> = output.lines().collect();
        for commit in &mut commits {
            commit.pushed = !unpushed.contains(commit.sha.as_str());
        }
    }
    Ok(History { commits, has_more })
}

pub fn details(git: &Git, repo: &Path, sha: &str) -> Result<CommitDetails> {
    check_sha(sha)?;
    let args = [
        "log",
        "-z",
        "--no-show-signature",
        "--max-count=1",
        FORMAT,
        sha,
        "--",
    ];
    let mut commit = parse(&git.run(repo, &args, TIMEOUT)?)
        .pop()
        .ok_or_else(|| WarrenError::Invalid("That commit no longer exists.".into()))?;
    if has_remote_branches(git, repo)? {
        let args = ["rev-list", "--max-count=1", sha, "--not", "--remotes"];
        commit.pushed = git.run(repo, &args, TIMEOUT)?.is_empty();
    }

    let mut args = vec!["diff-tree", "-r", "-M", "-z", "--name-status", "--root"];
    args.push("--no-commit-id");
    // Naming the first parent makes merges show what they brought in.
    args.extend(commit.parents.first().map(String::as_str));
    args.push(sha);
    let files = parse_name_status(&git.run(repo, &args, TIMEOUT)?);
    Ok(CommitDetails { commit, files })
}

/// Anything else could be read by git as an option or a range.
pub fn check_sha(sha: &str) -> Result<()> {
    if (4..=64).contains(&sha.len()) && sha.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(())
    } else {
        Err(WarrenError::Invalid("That is not a commit hash.".into()))
    }
}

pub fn has_commits(git: &Git, repo: &Path) -> Result<bool> {
    let args = ["rev-parse", "--verify", "--quiet", "HEAD"];
    Ok(!git.query(repo, &args)?.is_empty())
}

fn has_remote_branches(git: &Git, repo: &Path) -> Result<bool> {
    let args = ["for-each-ref", "--count=1", "refs/remotes"];
    Ok(!git.run(repo, &args, TIMEOUT)?.is_empty())
}

fn parse(output: &[u8]) -> Vec<Commit> {
    let fields: Vec<String> = output
        .split(|byte| *byte == 0)
        .map(|field| String::from_utf8_lossy(field).into_owned())
        .collect();
    let (records, _) = fields.as_chunks::<FIELDS>();
    records
        .iter()
        .map(|field| Commit {
            sha: field[0].clone(),
            short: field[0].chars().take(7).collect(),
            parents: field[1].split_whitespace().map(String::from).collect(),
            author_name: field[2].clone(),
            author_email: field[3].clone(),
            authored_at: field[4].parse().unwrap_or_default(),
            subject: field[5].clone(),
            body: field[6].trim_end().to_string(),
            pushed: false,
        })
        .collect()
}

/// Parses `--name-status -z`: a status, then one path, or two for a rename or copy.
fn parse_name_status(output: &[u8]) -> Vec<CommitFile> {
    let mut fields = output
        .split(|byte| *byte == 0)
        .map(|field| String::from_utf8_lossy(field).into_owned());
    let mut files = Vec::new();
    while let Some(code) = fields.next() {
        let Some(kind) = code.chars().next() else {
            continue;
        };
        let Some(status) = status::letter(kind) else {
            continue;
        };
        let Some(first) = fields.next() else { break };
        let (path, old_path) = match kind {
            'R' | 'C' => match fields.next() {
                Some(second) => (second, Some(first)),
                None => break,
            },
            _ => (first, None),
        };
        files.push(CommitFile {
            path,
            old_path,
            status,
        });
    }
    files
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::FileStatus;
    use crate::testing::{git, Sandbox};

    #[test]
    fn parses_a_message_with_a_body() {
        let commits =
            parse(b"abcdef0123\0p1 p2\0Ann\0a@b.c\x00100\0Subject\0Line one\n\nLine two\n\0");
        assert_eq!(commits.len(), 1);
        assert_eq!(commits[0].short, "abcdef0");
        assert_eq!(commits[0].parents, ["p1", "p2"]);
        assert_eq!(commits[0].authored_at, 100);
        assert_eq!(commits[0].body, "Line one\n\nLine two");
    }

    #[test]
    fn parses_renames_between_other_entries() {
        let files = parse_name_status(b"M\0a b.txt\0R087\0old.rs\0new.rs\0D\0gone\0");
        assert_eq!(files.len(), 3);
        assert_eq!(files[1].path, "new.rs");
        assert_eq!(files[1].old_path.as_deref(), Some("old.rs"));
        assert_eq!(files[2].status, FileStatus::Deleted);
    }

    #[test]
    fn rejects_things_that_are_not_hashes() {
        assert!(check_sha("a41f9c2").is_ok());
        assert!(check_sha("--output=x").is_err());
        assert!(check_sha("HEAD~1").is_err());
    }

    #[test]
    fn pages_through_history_and_marks_pushed_commits() {
        let sandbox = Sandbox::new();
        let path = sandbox.repo("app");
        let repo = Path::new(&path);
        let runner = Git::open(None).unwrap();
        assert!(history(&runner, repo, 0, 10).unwrap().commits.is_empty());

        sandbox.write(&path, "sp ace ü.txt", "one\n");
        git(&path, &["add", "."]);
        git(&path, &["commit", "-qm", "first"]);
        let origin = sandbox.bare("origin.git");
        git(&path, &["remote", "add", "origin", &origin]);
        git(&path, &["push", "-qu", "origin", "main"]);
        git(&path, &["mv", "sp ace ü.txt", "renamed.txt"]);
        git(&path, &["commit", "-qm", "second", "-m", "Why it moved."]);

        let page = history(&runner, repo, 0, 1).unwrap();
        assert!(page.has_more);
        assert_eq!(page.commits[0].subject, "second");
        assert_eq!(page.commits[0].body, "Why it moved.");
        assert!(!page.commits[0].pushed);

        let rest = history(&runner, repo, 1, 10).unwrap();
        assert!(!rest.has_more);
        assert!(rest.commits[0].pushed);

        let second = details(&runner, repo, &page.commits[0].sha).unwrap();
        assert_eq!(second.files[0].status, FileStatus::Renamed);
        assert_eq!(second.files[0].old_path.as_deref(), Some("sp ace ü.txt"));
        let first = details(&runner, repo, &rest.commits[0].sha).unwrap();
        assert!(first.commit.pushed);
        assert_eq!(first.files[0].status, FileStatus::Added);
    }

    #[test]
    fn shows_what_a_merge_brought_in() {
        let sandbox = Sandbox::new();
        let path = sandbox.repo("app");
        let repo = Path::new(&path);
        git(&path, &["commit", "-qm", "base", "--allow-empty"]);
        git(&path, &["checkout", "-qb", "side"]);
        sandbox.write(&path, "side.txt", "x\n");
        git(&path, &["add", "."]);
        git(&path, &["commit", "-qm", "side work"]);
        git(&path, &["checkout", "-q", "main"]);
        git(
            &path,
            &["merge", "-q", "--no-ff", "side", "-m", "merge side"],
        );

        let runner = Git::open(None).unwrap();
        let head = history(&runner, repo, 0, 1).unwrap().commits.remove(0);
        assert_eq!(head.parents.len(), 2);
        let merge = details(&runner, repo, &head.sha).unwrap();
        assert_eq!(merge.files[0].path, "side.txt");
    }
}
