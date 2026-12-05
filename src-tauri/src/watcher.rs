//! Keeps the repo list live. The open repo's folder is watched for every change,
//! and every repo has its git files checked every couple of seconds. The check
//! holds nothing open: a watch inside `.git` would stop Windows from renaming the
//! project folder.

use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use notify::{RecommendedWatcher, RecursiveMode, Watcher as _};

use crate::platform;

const QUIET: Duration = Duration::from_millis(400);
/// A running build never goes quiet, so changes are also reported this often.
const MAX_WAIT: Duration = Duration::from_secs(2);
const CHECK: Duration = Duration::from_secs(2);
/// What in a git folder changes what Warren shows, besides `refs`.
const STATE_FILES: [&str; 9] = [
    "HEAD",
    "index",
    "config",
    "packed-refs",
    "MERGE_HEAD",
    "CHERRY_PICK_HEAD",
    "REVERT_HEAD",
    "rebase-merge",
    "rebase-apply",
];

enum Message {
    Repos(Vec<String>),
    Open(Option<String>),
    Changed(Vec<PathBuf>),
    Stop,
}

pub struct Watcher {
    sender: Sender<Message>,
}

impl Watcher {
    /// `on_change` receives the path of each repo that changed, on the watcher thread.
    pub fn start(on_change: impl Fn(&str) + Send + 'static) -> notify::Result<Self> {
        Self::checking_every(CHECK, on_change)
    }

    fn checking_every(
        interval: Duration,
        on_change: impl Fn(&str) + Send + 'static,
    ) -> notify::Result<Self> {
        let (sender, receiver) = mpsc::channel();
        let events = sender.clone();
        let backend = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
            if let Ok(event) = event {
                if !event.kind.is_access() {
                    let _ = events.send(Message::Changed(event.paths));
                }
            }
        })?;
        thread::spawn(move || State::new(backend).run(receiver, interval, on_change));
        Ok(Self { sender })
    }

    /// The repos to keep an eye on. An empty list stops all watching.
    pub fn follow(&self, repos: Vec<String>) {
        let _ = self.sender.send(Message::Repos(repos));
    }

    pub fn set_open(&self, repo: Option<String>) {
        let _ = self.sender.send(Message::Open(repo));
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        let _ = self.sender.send(Message::Stop);
    }
}

struct State {
    backend: RecommendedWatcher,
    repos: Vec<String>,
    open: Option<String>,
    /// The folder being watched: the open repo, if it is followed.
    watched: Option<String>,
    /// Each repo's git files as last seen.
    seen: HashMap<String, u64>,
    /// When each changed repo was first and last touched.
    pending: HashMap<String, (Instant, Instant)>,
}

impl State {
    fn new(backend: RecommendedWatcher) -> Self {
        Self {
            backend,
            repos: Vec::new(),
            open: None,
            watched: None,
            seen: HashMap::new(),
            pending: HashMap::new(),
        }
    }

    fn run(mut self, receiver: Receiver<Message>, interval: Duration, on_change: impl Fn(&str)) {
        let mut next_check = Instant::now() + interval;
        loop {
            let wake = self
                .pending
                .values()
                .map(due)
                .fold(next_check, Instant::min);
            match receiver.recv_timeout(wake.saturating_duration_since(Instant::now())) {
                Ok(Message::Repos(repos)) => self.follow(repos),
                Ok(Message::Open(open)) => {
                    self.open = open;
                    self.rewatch();
                }
                Ok(Message::Changed(paths)) => self.changed(&paths),
                Ok(Message::Stop) | Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {}
            }

            if Instant::now() >= next_check {
                let started = Instant::now();
                self.check();
                // Stretched for very large collections, to keep idle CPU low.
                next_check = Instant::now() + interval.max(started.elapsed() * 20);
            }
            let now = Instant::now();
            let ready: Vec<String> = self
                .pending
                .iter()
                .filter(|(_, times)| due(times) <= now)
                .map(|(repo, _)| repo.clone())
                .collect();
            for repo in ready {
                self.pending.remove(&repo);
                // Taken before reading, so a change made meanwhile is still noticed.
                if let Some(seen) = self.seen.get_mut(&repo) {
                    *seen = fingerprint(Path::new(&repo));
                }
                on_change(&repo);
            }
        }
    }

    fn follow(&mut self, repos: Vec<String>) {
        self.seen.retain(|repo, _| repos.contains(repo));
        self.pending.retain(|repo, _| repos.contains(repo));
        for repo in &repos {
            self.seen
                .entry(repo.clone())
                .or_insert_with(|| fingerprint(Path::new(repo)));
        }
        self.repos = repos;
        self.rewatch();
    }

    fn rewatch(&mut self) {
        let wanted = self.open.clone().filter(|open| self.repos.contains(open));
        if wanted == self.watched {
            return;
        }
        if let Some(old) = self.watched.take() {
            // Fails harmlessly if the folder is already gone.
            let _ = self.backend.unwatch(Path::new(&old));
        }
        // Without a watch the regular check still covers the repo's git state.
        self.watched = wanted.filter(|repo| {
            self.backend
                .watch(Path::new(repo), RecursiveMode::Recursive)
                .is_ok()
        });
    }

    fn changed(&mut self, paths: &[PathBuf]) {
        let Some(repo) = &self.watched else { return };
        if paths.iter().any(|path| concerns(Path::new(repo), path)) {
            let now = Instant::now();
            self.pending.entry(repo.clone()).or_insert((now, now)).1 = now;
        }
    }

    fn check(&mut self) {
        for repo in &self.repos {
            let current = fingerprint(Path::new(repo));
            if self
                .seen
                .insert(repo.clone(), current)
                .is_some_and(|previous| previous != current)
            {
                let now = Instant::now();
                self.pending.entry(repo.clone()).or_insert((now, now));
            }
        }
    }
}

fn due((first, last): &(Instant, Instant)) -> Instant {
    (*last + QUIET).min(*first + MAX_WAIT)
}

/// A summary of the names, sizes and times of a repo's git state.
/// It also changes when the repo is moved or deleted.
fn fingerprint(repo: &Path) -> u64 {
    let mut hasher = DefaultHasher::new();
    for dir in git_dirs(repo) {
        for name in STATE_FILES {
            if let Ok(metadata) = fs::metadata(dir.join(name)) {
                (name, metadata.len(), metadata.modified().ok()).hash(&mut hasher);
            }
        }
        hash_tree(&dir.join("refs"), &mut hasher);
    }
    hasher.finish()
}

fn hash_tree(folder: &Path, hasher: &mut DefaultHasher) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        // On Windows the listing already carries this, so nothing is opened.
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        entry.file_name().hash(hasher);
        if metadata.is_dir() {
            hash_tree(&entry.path(), hasher);
        } else {
            (metadata.len(), metadata.modified().ok()).hash(hasher);
        }
    }
}

/// The repo's git folder, plus the shared one when it is a linked worktree.
fn git_dirs(repo: &Path) -> Vec<PathBuf> {
    let dot_git = repo.join(".git");
    if dot_git.is_dir() {
        return vec![dot_git];
    }
    let resolve = |base: &Path, relative: &str| {
        platform::canonical(&base.join(relative.trim()))
            .ok()
            .map(PathBuf::from)
    };
    let Some(dir) = fs::read_to_string(&dot_git)
        .ok()
        .and_then(|text| resolve(repo, text.strip_prefix("gitdir:")?))
    else {
        return Vec::new();
    };
    let common = fs::read_to_string(dir.join("commondir"))
        .ok()
        .and_then(|text| resolve(&dir, &text));
    std::iter::once(dir).chain(common).collect()
}

/// Whether a change at `path` can alter what Warren shows for the open repo.
fn concerns(repo: &Path, path: &Path) -> bool {
    let Ok(inside) = path.strip_prefix(repo) else {
        return false;
    };
    match inside.strip_prefix(".git") {
        Ok(in_git) => is_state_file(in_git),
        Err(_) => !inside
            .components()
            .any(|part| part.as_os_str() == "node_modules"),
    }
}

/// Skips the object store, logs and lock files, which churn without changing state.
fn is_state_file(inside: &Path) -> bool {
    let Some(Component::Normal(first)) = inside.components().next() else {
        return false;
    };
    if inside
        .extension()
        .is_some_and(|extension| extension == "lock")
    {
        return false;
    }
    first == "refs" || STATE_FILES.iter().any(|name| first == *name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{git, Sandbox};

    /// The acceptance criterion: a change made outside shows up within about 2 seconds.
    const LIMIT: Duration = Duration::from_secs(4);
    const SETTLE: Duration = Duration::from_millis(1500);
    const FAST: Duration = Duration::from_millis(500);

    fn start() -> (Watcher, Receiver<String>) {
        let (sender, changes) = mpsc::channel();
        let watcher = Watcher::checking_every(FAST, move |repo| {
            let _ = sender.send(repo.to_string());
        })
        .unwrap();
        (watcher, changes)
    }

    fn drain(changes: &Receiver<String>) {
        while changes.recv_timeout(SETTLE).is_ok() {}
    }

    #[test]
    fn ignores_git_churn() {
        assert!(is_state_file(Path::new("index")));
        assert!(is_state_file(Path::new(r"refs\heads\main")));
        assert!(!is_state_file(Path::new("index.lock")));
        assert!(!is_state_file(Path::new(r"objects\ab\cdef")));
        assert!(!is_state_file(Path::new(r"logs\HEAD")));
    }

    #[test]
    fn reports_commits_everywhere_and_edits_in_the_open_repo() {
        let sandbox = Sandbox::new();
        let path = sandbox.repo("app");
        let (watcher, changes) = start();
        watcher.follow(vec![path.clone()]);
        thread::sleep(SETTLE);

        git(&path, &["commit", "-qm", "outside", "--allow-empty"]);
        assert_eq!(changes.recv_timeout(LIMIT).unwrap(), path);
        drain(&changes);

        sandbox.write(&path, "quiet.txt", "x");
        assert!(changes.recv_timeout(SETTLE).is_err());

        watcher.set_open(Some(path.clone()));
        thread::sleep(SETTLE);
        sandbox.write(&path, "seen.txt", "x");
        assert_eq!(changes.recv_timeout(LIMIT).unwrap(), path);
        drain(&changes);

        watcher.follow(Vec::new());
        thread::sleep(SETTLE);
        sandbox.write(&path, "after.txt", "x");
        git(&path, &["commit", "-qm", "unfollowed", "--allow-empty"]);
        assert!(changes.recv_timeout(SETTLE).is_err());
    }

    #[test]
    fn follows_a_linked_worktree() {
        let sandbox = Sandbox::new();
        let main = sandbox.repo("main");
        git(&main, &["commit", "-qm", "base", "--allow-empty"]);
        let linked = format!(r"{}\linked", sandbox.root());
        git(&main, &["worktree", "add", "-q", &linked]);
        let (watcher, changes) = start();
        watcher.follow(vec![linked.clone()]);
        thread::sleep(SETTLE);

        git(&linked, &["commit", "-qm", "in worktree", "--allow-empty"]);
        assert_eq!(changes.recv_timeout(LIMIT).unwrap(), linked);
    }

    #[test]
    fn lets_repo_folders_be_renamed_and_notices() {
        for open in [false, true] {
            let sandbox = Sandbox::new();
            let path = sandbox.repo("app");
            git(&path, &["commit", "-qm", "base", "--allow-empty"]);
            let (watcher, changes) = start();
            watcher.follow(vec![path.clone()]);
            watcher.set_open(open.then(|| path.clone()));
            thread::sleep(SETTLE);

            let renamed = fs::rename(&path, format!(r"{}\moved", sandbox.root()));
            assert!(renamed.is_ok(), "open: {open}, {renamed:?}");
            assert_eq!(changes.recv_timeout(LIMIT).unwrap(), path);
        }
    }
}
