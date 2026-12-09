//! Rewording commits: the newest by amending, older ones with git's own rebase.
//! Every rewrite leaves a backup ref under `refs/warren` and can be undone.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{env, fs, process};

use super::runner::{Git, TIMEOUT};
use super::{changes, log, status};
use crate::error::{Result, WarrenError};
use crate::model::{Backup, RewritePlan, RewriteRequest, Rewritten};

const WRITE_TIMEOUT: Duration = Duration::from_secs(300);
const KEPT_BACKUPS: usize = 20;
const BACKUPS: &str = "refs/warren/backup/";
/// Where each rewrite left the branch, which is what makes it safe to undo.
const RESULTS: &str = "refs/warren/result/";

/// Settings that would change what a plain rebase does, switched off for the reword.
const PLAIN_REBASE: [&str; 8] = [
    "rebase.autoSquash=false",
    "rebase.autoStash=false",
    "rebase.updateRefs=false",
    "rebase.rebaseMerges=false",
    "rebase.abbreviateCommands=false",
    "rebase.missingCommitsCheck=ignore",
    "rebase.instructionFormat=%s",
    // Lines starting with `#` are part of the message.
    "commit.cleanup=whitespace",
];

/// A commit looked up in its repo, with what is needed to rewrite it.
struct Target {
    sha: String,
    parent: Option<String>,
    plan: RewritePlan,
    /// Name and email to keep as committer, when all the commits share one.
    committer: Option<(String, String)>,
}

pub fn plan(git: &Git, repo: &Path, sha: &str) -> Result<RewritePlan> {
    Ok(examine(git, repo, sha)?.plan)
}

pub fn rewrite(git: &Git, repo: &Path, request: &RewriteRequest) -> Result<Rewritten> {
    let target = examine(git, repo, &request.sha)?;
    let plan = &target.plan;
    let refuse = |reason: &str| Err(WarrenError::Invalid(reason.into()));
    if let Some(reason) = &plan.blocked {
        return refuse(reason);
    }
    if plan.head != request.head {
        return refuse("The branch has moved since you opened this. Look again and retry.");
    }
    if plan.pushed && !(request.confirm_pushed && (!plan.main_branch || request.confirm_main)) {
        return refuse("Confirm that you want to rewrite pushed history.");
    }
    if !plan.committers.is_empty() && !request.accept_committer {
        return refuse("Confirm that you will be recorded as the committer.");
    }
    let message = tidy(&request.message);
    if message.is_empty() {
        return refuse("Write a commit message first.");
    }
    if message == tidy(&plan.message) {
        return refuse("The message has not changed.");
    }

    let branch = plan.branch.as_deref().expect("a detached head is blocked");
    let backup = create_backup(git, repo, branch, &plan.head)?;
    let outcome = if plan.latest {
        amend(git, repo, &target, &message)
    } else {
        reword(git, repo, &target, &message)
    }
    .and_then(|()| confirm(git, repo, &target, &backup));

    match outcome {
        Ok(sha) => {
            let head = rev_parse(git, repo, "HEAD")?;
            run(
                git,
                repo,
                &["update-ref", &format!("{RESULTS}{backup}"), &head],
            )?;
            prune(git, repo)?;
            let saved = read_message(git, repo, &sha)?;
            Ok(Rewritten {
                adjusted: tidy(&saved) != message,
                sha,
            })
        }
        Err(error) => {
            restore(git, repo, &target, &backup)?;
            Err(error)
        }
    }
}

/// The most recent rewrite that can be undone right now, if any.
pub fn undoable(git: &Git, repo: &Path) -> Result<Option<Backup>> {
    let refs = warren_refs(git, repo)?;
    if refs.is_empty() {
        return Ok(None);
    }
    let Some(branch) = current_branch(git, repo)? else {
        return Ok(None);
    };
    let head = rev_parse(git, repo, "HEAD")?;
    let found = backups(&refs).into_iter().find(|(id, _)| {
        let result = format!("{RESULTS}{id}");
        split_id(id).is_some_and(|(of, _)| of == branch)
            && refs
                .iter()
                .any(|(name, sha)| *name == result && *sha == head)
    });
    let Some((id, before)) = found else {
        return Ok(None);
    };
    // Only a change of messages can be taken back without touching files.
    if tree(git, repo, &before)? != tree(git, repo, &head)? {
        return Ok(None);
    }
    let (_, created_at) = split_id(&id).expect("matched above");
    let pushed = is_pushed(git, repo, &head)?;
    Ok(Some(Backup {
        branch,
        created_at,
        before: short(&before),
        after: short(&head),
        pushed,
        force_needed: !pushed && is_pushed(git, repo, &before)?,
        id,
    }))
}

/// What a push of a rewritten branch needs: where it goes and what the remote may hold.
#[derive(Debug, PartialEq)]
pub struct Lease {
    pub branch: String,
    pub remote: String,
    /// The branch as the remote names it, `refs/heads/<name>`.
    pub merge: String,
    /// What the remote branch held when Warren last looked. The push fails if it holds more.
    pub expected: String,
    /// False when the new tip simply follows the remote's, so no force is needed.
    pub forced: bool,
}

/// Works out the push for the latest rewrite, and refuses any that could lose commits.
/// The remote branch may only hold commits the old tip also had.
pub fn lease(git: &Git, repo: &Path, id: &str) -> Result<Lease> {
    let backup = undoable(git, repo)?
        .filter(|backup| backup.id == id)
        .ok_or_else(|| {
            WarrenError::Invalid(
                "This rewrite can no longer be pushed from here: the branch has changed since."
                    .into(),
            )
        })?;
    let branch = backup.branch;
    let setting = |key: &str| -> Result<Option<String>> {
        let name = format!("branch.{branch}.{key}");
        let output = git.query(repo, &["config", "--get", &name])?;
        Ok(Some(String::from_utf8_lossy(&output).trim().to_string()).filter(|v| !v.is_empty()))
    };
    let (Some(remote), Some(merge)) = (setting("remote")?, setting("merge")?) else {
        return Err(WarrenError::Invalid(
            "This branch has no upstream, so there is nowhere to push it.".into(),
        ));
    };
    let Some(name) = merge.strip_prefix("refs/heads/") else {
        return Err(WarrenError::Invalid(
            "This branch tracks something other than a branch.".into(),
        ));
    };
    // A name that looks like an option must never reach the push command.
    if remote.starts_with('-') || remote == "." {
        return Err(WarrenError::Invalid(
            "Warren cannot push to that remote.".into(),
        ));
    }
    let expected =
        rev_parse(git, repo, &format!("refs/remotes/{remote}/{name}")).map_err(|_| {
            WarrenError::Invalid(format!(
                "Warren has not seen {remote}/{name} yet. Fetch first."
            ))
        })?;
    let head = rev_parse(git, repo, "HEAD")?;
    let before = rev_parse(git, repo, &format!("{BACKUPS}{id}"))?;
    if expected == head {
        return Err(WarrenError::Invalid("The remote already has this.".into()));
    }
    let forced = !is_ancestor(git, repo, &expected, &head)?;
    if forced && !is_ancestor(git, repo, &expected, &before)? {
        return Err(WarrenError::Invalid(format!(
            "{remote}/{name} has commits that your old version did not have. Warren will not overwrite them. Fetch, then merge or rebase in a terminal."
        )));
    }
    Ok(Lease {
        branch,
        remote,
        merge: merge.clone(),
        expected,
        forced,
    })
}

/// Whether everything in `older` is also in `newer`.
fn is_ancestor(git: &Git, repo: &Path, older: &str, newer: &str) -> Result<bool> {
    let range = format!("{newer}..{older}");
    Ok(run(git, repo, &["rev-list", "--max-count=1", &range])?.is_empty())
}

/// Moves the branch back to the backup. Files and staged changes stay as they are.
pub fn undo(git: &Git, repo: &Path, id: &str) -> Result<()> {
    let backup = undoable(git, repo)?.filter(|backup| backup.id == id);
    if backup.is_none() || changes::in_progress(git, repo)?.is_some() {
        return Err(WarrenError::Invalid(
            "This can no longer be undone: the branch has changed since.".into(),
        ));
    }
    let to = rev_parse(git, repo, &format!("{BACKUPS}{id}"))?;
    run(git, repo, &["reset", "--soft", &to])?;
    Ok(())
}

fn examine(git: &Git, repo: &Path, sha: &str) -> Result<Target> {
    log::check_sha(sha)?;
    let sha = rev_parse(git, repo, sha)?;
    let head = rev_parse(git, repo, "HEAD")?;
    let line = text(git, repo, &["rev-list", "--parents", "--max-count=1", &sha])?;
    let parent = line.split_whitespace().nth(1).map(String::from);
    let latest = sha == head;
    let branch = current_branch(git, repo)?;
    let mut target = Target {
        plan: RewritePlan {
            head: head.clone(),
            main_branch: matches!(branch.as_deref(), Some("main" | "master")),
            branch,
            message: read_message(git, repo, &sha)?,
            blocked: None,
            latest,
            pushed: is_pushed(git, repo, &sha)?,
            commits: 1,
            committers: Vec::new(),
            signed: false,
            keeping_old: Vec::new(),
        },
        sha,
        parent,
        committer: None,
    };

    let on_branch = git
        .run(
            repo,
            &["merge-base", "--is-ancestor", &target.sha, &head],
            TIMEOUT,
        )
        .is_ok();
    target.plan.blocked = if target.plan.branch.is_none() {
        Some("No branch is checked out. Switch to one first.".into())
    } else if let Some(operation) = changes::in_progress(git, repo)? {
        Some(format!(
            "A {operation} is in progress. Finish or abort it first."
        ))
    } else if !on_branch {
        Some("This commit is not on the current branch.".into())
    } else {
        None
    };
    if target.plan.blocked.is_none() {
        survey(git, repo, &mut target)?;
    }
    Ok(target)
}

/// Fills in what rewriting a commit of the current branch would affect.
fn survey(git: &Git, repo: &Path, target: &mut Target) -> Result<()> {
    // Everything from the commit up to the tip gets a new hash.
    let head = target.plan.head.clone();
    let range = match &target.parent {
        _ if target.plan.latest => vec!["--max-count=1".to_string(), head],
        Some(parent) => vec![head, format!("^{parent}")],
        None => vec![head],
    };
    let list = |first: &[&str]| -> Result<String> {
        let args: Vec<&str> = first
            .iter()
            .copied()
            .chain(range.iter().map(String::as_str))
            .collect();
        text(git, repo, &args)
    };

    target.plan.commits = list(&["rev-list"])?.lines().count() as u32;
    // `raw` indents the message, so only a real header starts a line like this.
    target.plan.signed = list(&["log", "--no-show-signature", "--format=raw"])?
        .lines()
        .any(|line| line.starts_with("gpgsig"));

    let mut committers: Vec<(String, String)> = Vec::new();
    for line in list(&["log", "--no-show-signature", "--format=%cn%x09%ce"])?.lines() {
        if let Some((name, email)) = line.split_once('\t') {
            let committer = (name.to_string(), email.to_string());
            if !committers.contains(&committer) {
                committers.push(committer);
            }
        }
    }
    if committers.len() == 1 {
        target.committer = committers.pop();
    } else {
        target.plan.committers = committers
            .iter()
            .map(|(name, email)| format!("{name} <{email}>"))
            .collect();
    }

    target.plan.blocked = if target.plan.latest {
        blocked_amend(git, repo)?
    } else if target.plan.pushed {
        Some(
            "This older commit is already pushed. Warren only rewords older commits that are not."
                .into(),
        )
    } else if !list(&["rev-list", "--merges"])?.is_empty() {
        Some(
            "There is a merge between this commit and the newest one. Rewording it would flatten the merge."
                .into(),
        )
    } else {
        blocked_reword(git, repo, target.parent.is_none())?
    };

    let args = [
        "for-each-ref",
        "--contains",
        &target.sha,
        "--format=%(refname)",
        "refs/heads",
        "refs/tags",
    ];
    let own = format!(
        "refs/heads/{}",
        target.plan.branch.as_deref().unwrap_or_default()
    );
    target.plan.keeping_old = text(git, repo, &args)?
        .lines()
        .filter(|name| *name != own)
        .map(|name| {
            let name = name.strip_prefix("refs/heads/").unwrap_or(name);
            name.strip_prefix("refs/").unwrap_or(name).to_string()
        })
        .collect();
    Ok(())
}

fn blocked_amend(git: &Git, repo: &Path) -> Result<Option<String>> {
    let files = changes::list(git, repo)?.files;
    Ok(files
        .iter()
        .any(|file| file.staged.is_some())
        .then(|| "You have staged changes. Commit or unstage them first.".into()))
}

fn blocked_reword(git: &Git, repo: &Path, is_root: bool) -> Result<Option<String>> {
    if is_root && text(git, repo, &["rev-parse", "--is-shallow-repository"])?.trim() == "true" {
        return Ok(Some(
            "This shallow clone does not have the commit's history.".into(),
        ));
    }
    // Untracked files are left alone by a reword, so they do not count.
    let args = [
        "status",
        "--porcelain=v2",
        "--branch",
        "-z",
        "--untracked-files=no",
    ];
    let changed = !status::parse(&run(git, repo, &args)?).files.is_empty();
    Ok(changed.then(|| {
        "Commit or stash your changes first. Rewording an older commit needs a clean working tree."
            .into()
    }))
}

fn committer_env(target: &Target) -> Vec<(&str, &str)> {
    match &target.committer {
        Some((name, email)) => vec![
            ("GIT_COMMITTER_NAME", name.as_str()),
            ("GIT_COMMITTER_EMAIL", email.as_str()),
        ],
        None => Vec::new(),
    }
}

fn amend(git: &Git, repo: &Path, target: &Target, message: &str) -> Result<()> {
    let args = [
        "commit",
        "--amend",
        // The message only: anything staged stays staged.
        "--only",
        "--allow-empty",
        "--cleanup=whitespace",
        "--quiet",
        "--file=-",
    ];
    let env = committer_env(target);
    git.run_with_env(repo, &args, message.as_bytes(), &env, WRITE_TIMEOUT)?;
    Ok(())
}

fn reword(git: &Git, repo: &Path, target: &Target, message: &str) -> Result<()> {
    let file = MessageFile::new(message)?;
    // The commit to reword is the first line of the list git proposes.
    let sequence = format!(
        r#"sed -i -e "1s/^pick \({}[0-9a-f]*\) /reword \1 /""#,
        &target.sha[..4]
    );
    let path = file.0.to_string_lossy().into_owned();
    let mut env = committer_env(target);
    env.extend([
        ("GIT_SEQUENCE_EDITOR", sequence.as_str()),
        // Passed as a variable so no character in the path reaches the shell.
        ("GIT_EDITOR", r#"cp "$WARREN_MESSAGE""#),
        ("WARREN_MESSAGE", path.as_str()),
    ]);
    let mut args: Vec<&str> = PLAIN_REBASE
        .iter()
        .flat_map(|setting| ["-c", setting])
        .collect();
    args.extend(["rebase", "--interactive", "--keep-empty"]);
    args.push(target.parent.as_deref().unwrap_or("--root"));
    git.run_with_env(repo, &args, &[], &env, WRITE_TIMEOUT)?;
    Ok(())
}

/// Checks that only messages changed, and returns the reworded commit's new hash.
fn confirm(git: &Git, repo: &Path, target: &Target, backup: &str) -> Result<String> {
    if changes::in_progress(git, repo)?.is_some() {
        return Err(WarrenError::Git(
            "Git stopped partway through the rewrite.".into(),
        ));
    }
    if tree(git, repo, &format!("{BACKUPS}{backup}"))? != tree(git, repo, "HEAD")? {
        return Err(WarrenError::Git(
            "A git hook changed files during the rewrite, so Warren put the branch back.".into(),
        ));
    }
    let sha = rev_parse(git, repo, &format!("HEAD~{}", target.plan.commits - 1))?;
    if sha == target.sha {
        return Err(WarrenError::Git("Git did not reword the commit.".into()));
    }
    Ok(sha)
}

/// Puts the branch back where it was after a failed rewrite.
fn restore(git: &Git, repo: &Path, target: &Target, backup: &str) -> Result<()> {
    if !target.plan.latest && changes::in_progress(git, repo)? == Some("rebase") {
        run(git, repo, &["rebase", "--abort"])?;
    }
    if rev_parse(git, repo, "HEAD")? != target.plan.head {
        // A reword needs a clean tree, so `--keep` is safe there. An amend may not have one.
        let mode = if target.plan.latest {
            "--soft"
        } else {
            "--keep"
        };
        run(git, repo, &["reset", mode, &target.plan.head])?;
    }
    run(
        git,
        repo,
        &["update-ref", "-d", &format!("{BACKUPS}{backup}")],
    )?;
    Ok(())
}

/// Saves the tip under a new backup ref and returns its id, `<branch>/<time>`.
fn create_backup(git: &Git, repo: &Path, branch: &str, head: &str) -> Result<String> {
    let mut time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64);
    // Rewrites within one second still get their own backups, in order.
    let latest = backups(&warren_refs(git, repo)?)
        .first()
        .and_then(|(id, _)| split_id(id).map(|(_, time)| time));
    if let Some(latest) = latest {
        time = time.max(latest + 1);
    }
    let id = format!("{branch}/{time}");
    // The empty old value makes git refuse to replace an existing ref.
    run(
        git,
        repo,
        &["update-ref", &format!("{BACKUPS}{id}"), head, ""],
    )?;
    Ok(id)
}

fn prune(git: &Git, repo: &Path) -> Result<()> {
    let refs = warren_refs(git, repo)?;
    for (id, _) in backups(&refs).into_iter().skip(KEPT_BACKUPS) {
        for name in [format!("{BACKUPS}{id}"), format!("{RESULTS}{id}")] {
            if refs.iter().any(|(existing, _)| *existing == name) {
                run(git, repo, &["update-ref", "-d", &name])?;
            }
        }
    }
    Ok(())
}

/// Every ref Warren has made, as name and hash.
fn warren_refs(git: &Git, repo: &Path) -> Result<Vec<(String, String)>> {
    let args = [
        "for-each-ref",
        "--format=%(refname) %(objectname)",
        "refs/warren",
    ];
    Ok(text(git, repo, &args)?
        .lines()
        .filter_map(|line| line.split_once(' '))
        .map(|(name, sha)| (name.to_string(), sha.to_string()))
        .collect())
}

/// Backup ids and the tips they saved, newest first.
fn backups(refs: &[(String, String)]) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = refs
        .iter()
        .filter_map(|(name, sha)| Some((name.strip_prefix(BACKUPS)?.to_string(), sha.clone())))
        .collect();
    found.sort_by_key(|(id, _)| std::cmp::Reverse(split_id(id).map(|(_, time)| time)));
    found
}

fn split_id(id: &str) -> Option<(&str, i64)> {
    let (branch, time) = id.rsplit_once('/')?;
    Some((branch, time.parse().ok()?))
}

/// The message as git will save it: no trailing spaces, outer or repeated blank lines.
fn tidy(message: &str) -> String {
    let mut lines: Vec<&str> = Vec::new();
    for line in message.lines().map(str::trim_end) {
        if !line.is_empty() || lines.last().is_some_and(|last| !last.is_empty()) {
            lines.push(line);
        }
    }
    if lines.last() == Some(&"") {
        lines.pop();
    }
    lines.join("\n")
}

fn read_message(git: &Git, repo: &Path, sha: &str) -> Result<String> {
    let args = [
        "log",
        "--no-show-signature",
        "--max-count=1",
        "--format=%B",
        sha,
    ];
    Ok(text(git, repo, &args)?.trim_end().to_string())
}

fn current_branch(git: &Git, repo: &Path) -> Result<Option<String>> {
    let output = git.query(repo, &["symbolic-ref", "--quiet", "--short", "HEAD"])?;
    let name = String::from_utf8_lossy(&output).trim().to_string();
    Ok(Some(name).filter(|name| !name.is_empty()))
}

/// Whether any remote branch already holds the commit.
fn is_pushed(git: &Git, repo: &Path, sha: &str) -> Result<bool> {
    let args = [
        "for-each-ref",
        "--count=1",
        "--contains",
        sha,
        "refs/remotes",
    ];
    Ok(!run(git, repo, &args)?.is_empty())
}

fn rev_parse(git: &Git, repo: &Path, name: &str) -> Result<String> {
    resolve(git, repo, &format!("{name}^{{commit}}"))
}

fn tree(git: &Git, repo: &Path, name: &str) -> Result<String> {
    resolve(git, repo, &format!("{name}^{{tree}}"))
}

fn resolve(git: &Git, repo: &Path, object: &str) -> Result<String> {
    let args = ["rev-parse", "--verify", "--end-of-options", object];
    Ok(text(git, repo, &args)?.trim().to_string())
}

fn short(sha: &str) -> String {
    sha.chars().take(7).collect()
}

fn run(git: &Git, repo: &Path, args: &[&str]) -> Result<Vec<u8>> {
    git.run(repo, args, TIMEOUT)
}

fn text(git: &Git, repo: &Path, args: &[&str]) -> Result<String> {
    Ok(String::from_utf8_lossy(&run(git, repo, args)?).into_owned())
}

/// The new message, in a temp file git's editor step can copy from.
struct MessageFile(PathBuf);

impl MessageFile {
    fn new(message: &str) -> Result<Self> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("warren-message-{}-{number}", process::id());
        let file = Self(env::temp_dir().join(name));
        fs::write(&file.0, format!("{message}\n"))?;
        Ok(file)
    }
}

impl Drop for MessageFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[cfg(test)]
mod tests;
