//! Finds repos under the watched folders and reads their state.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{mpsc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use ignore::{WalkBuilder, WalkState};

use crate::git::inspect::{inspect, repo_id};
use crate::git::runner::Git;
use crate::model::{Repo, ScanProgress};
use crate::platform;

const MAX_DEPTH: usize = 6;
const WORKERS: usize = 8;
const WALK_LIMIT: Duration = Duration::from_secs(120);
const SKIPPED: [&str; 10] = [
    "node_modules",
    ".venv",
    "venv",
    "target",
    "dist",
    "build",
    ".next",
    "__pycache__",
    "$RECYCLE.BIN",
    "System Volume Information",
];

#[derive(Debug, Default)]
pub struct Outcome {
    pub found: HashSet<String>,
    pub unreachable: Vec<String>,
}

/// Scans every root, calling `on_repo` from worker threads as results arrive.
pub fn scan(git: &Git, roots: &[String], on_repo: impl Fn(Repo, ScanProgress) + Sync) -> Outcome {
    let mut outcome = Outcome::default();
    let (sender, receiver) = mpsc::channel::<String>();
    let receiver = Mutex::new(receiver);
    let found = AtomicU32::new(0);
    let done = AtomicU32::new(0);

    thread::scope(|scope| {
        for _ in 0..WORKERS {
            scope.spawn(|| loop {
                let next = receiver.lock().expect("scan queue").recv();
                let Ok(path) = next else { break };
                let repo = inspect(git, &path);
                let progress = ScanProgress {
                    done: done.fetch_add(1, Ordering::SeqCst) + 1,
                    found: found.load(Ordering::SeqCst),
                };
                on_repo(repo, progress);
            });
        }

        let seen = Mutex::new(HashSet::new());
        for root in roots {
            let complete = Path::new(root).is_dir()
                && walk(Path::new(root), |path| {
                    // Roots may overlap, so each repo is queued once.
                    if seen.lock().expect("seen repos").insert(repo_id(&path)) {
                        found.fetch_add(1, Ordering::SeqCst);
                        let _ = sender.send(path);
                    }
                });
            if !complete {
                outcome.unreachable.push(root.clone());
            }
        }
        outcome.found = seen.into_inner().expect("seen repos");
        drop(sender);
    });

    outcome
}

/// Calls `on_repo` for each repo under `root`. Returns false if it ran out of time.
fn walk(root: &Path, on_repo: impl Fn(String) + Sync) -> bool {
    let deadline = Instant::now() + WALK_LIMIT;
    let timed_out = AtomicBool::new(false);

    WalkBuilder::new(root)
        .standard_filters(false)
        .follow_links(false)
        .max_depth(Some(MAX_DEPTH))
        .threads(WORKERS)
        .filter_entry(|entry| {
            entry.file_type().is_some_and(|kind| kind.is_dir())
                && (entry.depth() == 0 || !is_skipped(&entry.file_name().to_string_lossy()))
        })
        .build_parallel()
        .run(|| {
            let (timed_out, on_repo) = (&timed_out, &on_repo);
            Box::new(move |entry| {
                if Instant::now() > deadline {
                    timed_out.store(true, Ordering::Relaxed);
                    return WalkState::Quit;
                }
                match entry {
                    // `.git` is a file in worktrees and submodules.
                    Ok(entry) if entry.path().join(".git").exists() => {
                        on_repo(entry.path().to_string_lossy().into_owned());
                        WalkState::Skip
                    }
                    // Unreadable folders are passed over.
                    _ => WalkState::Continue,
                }
            })
        });

    !timed_out.load(Ordering::Relaxed)
}

fn is_skipped(name: &str) -> bool {
    SKIPPED
        .iter()
        .any(|skipped| skipped.eq_ignore_ascii_case(name))
}

/// Whether scanning `root` would come across the repo at `path`.
pub fn would_find(root: &str, path: &str) -> bool {
    if !platform::is_within(path, root) {
        return false;
    }
    let mut folder = PathBuf::from(root);
    let inside = &path[root.trim_end_matches('\\').len()..];
    let parts: Vec<&str> = inside.split('\\').filter(|part| !part.is_empty()).collect();
    parts.len() <= MAX_DEPTH
        && parts.iter().all(|part| {
            // The walk stops at the first repo it meets.
            let blocked = folder.join(".git").exists() || is_skipped(part);
            folder.push(part);
            !blocked
        })
}

/// Cached repos that a finished scan proves are gone.
pub fn stale<'a>(cached: &'a [Repo], roots: &[String], outcome: &Outcome) -> Vec<&'a str> {
    let under = |repo: &Repo, list: &[String]| {
        list.iter()
            .any(|root| platform::is_within(&repo.path, root))
    };
    cached
        .iter()
        .filter(|repo| {
            !under(repo, roots)
                || (!outcome.found.contains(&repo.id) && !under(repo, &outcome.unreachable))
        })
        .map(|repo| repo.id.as_str())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Sandbox;

    fn names(sandbox: &Sandbox, roots: &[String]) -> Vec<String> {
        let git = Git::open(None).unwrap();
        let repos = Mutex::new(Vec::new());
        scan(&git, roots, |repo, _| repos.lock().unwrap().push(repo));
        let prefix = sandbox.root();
        let mut names: Vec<String> = repos
            .into_inner()
            .unwrap()
            .into_iter()
            .map(|repo| repo.path[prefix.len() + 1..].replace('\\', "/"))
            .collect();
        names.sort();
        names
    }

    #[test]
    fn finds_repos_and_skips_junk() {
        let sandbox = Sandbox::new();
        sandbox.repo("alpha");
        sandbox.repo("group/beta with space");
        // Nested inside a repo, inside a skipped folder, and too deep.
        sandbox.repo("alpha/vendor/inner");
        sandbox.repo("web/node_modules/dependency");
        sandbox.repo("a/b/c/d/e/f/too-deep");
        sandbox.repo("a/b/c/d/e/deep-enough");

        assert_eq!(
            names(&sandbox, &[sandbox.root()]),
            ["a/b/c/d/e/deep-enough", "alpha", "group/beta with space"]
        );
    }

    #[test]
    fn overlapping_roots_report_a_repo_once() {
        let sandbox = Sandbox::new();
        let nested = sandbox.repo("group/beta");
        let roots = [sandbox.root(), nested];
        assert_eq!(names(&sandbox, &roots), ["group/beta"]);
    }

    #[test]
    fn knows_what_a_scan_would_reach() {
        let sandbox = Sandbox::new();
        let root = sandbox.root();
        let found = |relative: &str| would_find(&root, &sandbox.folder(relative));
        assert!(found("a/b"));
        assert!(would_find(&root, &root));
        assert!(!found("a/b/c/d/e/f/g"));
        assert!(!found("web/node_modules/dep"));
        sandbox.repo("outer");
        assert!(!found("outer/inner"));
        assert!(!would_find(&sandbox.folder("elsewhere"), &root));
    }

    #[test]
    fn keeps_cached_repos_of_unreachable_roots() {
        let sandbox = Sandbox::new();
        let git = Git::open(None).unwrap();
        let kept = sandbox.repo("here/kept");
        let gone = r"Q:\offline\project";
        let roots = [sandbox.root(), r"Q:\offline".to_string()];

        let outcome = scan(&git, &roots, |_, _| {});
        assert_eq!(outcome.unreachable, [r"Q:\offline"]);

        let mut cached = vec![
            inspect(&git, &kept),
            inspect(&git, &kept),
            inspect(&git, &kept),
        ];
        cached[1].path = gone.to_string();
        cached[1].id = repo_id(gone);
        cached[2].path = format!(r"{}\deleted", sandbox.root());
        cached[2].id = repo_id(&cached[2].path);

        assert_eq!(stale(&cached, &roots, &outcome), [cached[2].id.as_str()]);
        // Once its root is removed, the offline repo goes too.
        assert_eq!(stale(&cached, &roots[..1], &outcome).len(), 2);
    }
}
