use super::*;
use crate::git::log::history;
use crate::testing::{git, Sandbox};

struct Fixture {
    sandbox: Sandbox,
    path: String,
    git: Git,
}

impl Fixture {
    /// A repo with commits "One", "Two" and "Three", each adding a file.
    fn new() -> Self {
        let sandbox = Sandbox::new();
        let path = sandbox.repo("app with space");
        let fixture = Self {
            sandbox,
            path,
            git: Git::open(None).unwrap(),
        };
        for name in ["One", "Two", "Three"] {
            fixture.commit(name);
        }
        fixture
    }

    fn repo(&self) -> &Path {
        Path::new(&self.path)
    }

    fn commit(&self, name: &str) {
        self.sandbox.write(&self.path, name, name);
        git(&self.path, &["add", "."]);
        git(&self.path, &["commit", "-qm", name]);
    }

    fn sha(&self, name: &str) -> String {
        rev_parse(&self.git, self.repo(), name).unwrap()
    }

    fn subjects(&self) -> Vec<String> {
        history(&self.git, self.repo(), 0, 20)
            .unwrap()
            .commits
            .into_iter()
            .map(|commit| commit.subject)
            .collect()
    }

    fn show(&self, format: &str, name: &str) -> String {
        let format = format!("--format={format}");
        text(&self.git, self.repo(), &["log", "-1", &format, name])
            .unwrap()
            .trim_end()
            .to_string()
    }

    fn plan(&self, name: &str) -> RewritePlan {
        plan(&self.git, self.repo(), &self.sha(name)).unwrap()
    }

    fn request(&self, name: &str, message: &str) -> RewriteRequest {
        RewriteRequest {
            sha: self.sha(name),
            head: self.sha("HEAD"),
            message: message.into(),
            confirm_pushed: false,
            confirm_main: false,
            accept_committer: false,
        }
    }

    fn rewrite(&self, name: &str, message: &str) -> Result<Rewritten> {
        rewrite(&self.git, self.repo(), &self.request(name, message))
    }

    fn undoable(&self) -> Option<Backup> {
        undoable(&self.git, self.repo()).unwrap()
    }

    fn undo(&self, id: &str) -> Result<()> {
        undo(&self.git, self.repo(), id)
    }
}

const MESSAGE: &str = "New words\n\n# Not a comment: \"quotes\", $HOME and ü.\n\nLast line.";

#[test]
fn amends_the_newest_commit_and_undoes_it() {
    let fixture = Fixture::new();
    let old = fixture.sha("HEAD");
    // Unstaged edits do not stand in the way, and survive the undo.
    fixture.sandbox.write(&fixture.path, "One", "edited");

    let planned = fixture.plan("HEAD");
    assert!(planned.latest && planned.blocked.is_none() && !planned.pushed);
    assert_eq!(planned.commits, 1);
    let done = fixture.rewrite("HEAD", MESSAGE).unwrap();
    assert!(!done.adjusted);
    assert_eq!(done.sha, fixture.sha("HEAD"));
    assert_eq!(fixture.show("%B", "HEAD"), MESSAGE);

    let backup = fixture.undoable().unwrap();
    assert_eq!(backup.branch, "main");
    assert_eq!(backup.before, short(&old));
    fixture.undo(&backup.id).unwrap();
    assert_eq!(fixture.sha("HEAD"), old);
    assert_eq!(fs::read(fixture.repo().join("One")).unwrap(), b"edited");
    assert!(fixture.undoable().is_none());
}

#[test]
fn rewords_an_older_commit_keeping_authors() {
    let fixture = Fixture::new();
    git(
        &fixture.path,
        &[
            "-c",
            "user.name=Earlier Me",
            "-c",
            "user.email=earlier@example.com",
            "commit",
            "-q",
            "--amend",
            "--no-edit",
            "--reset-author",
            "--date=2020-01-02T03:04:05",
        ],
    );
    let old = fixture.sha("HEAD");
    let author = fixture.show("%an %ae %ad", "HEAD");
    // Untracked files are no obstacle.
    fixture.sandbox.write(&fixture.path, "scratch", "x");

    let planned = fixture.plan("HEAD~1");
    assert!(!planned.latest && planned.blocked.is_none());
    assert_eq!(planned.commits, 2);
    // Two committers cannot both be kept, so that needs a yes.
    assert_eq!(planned.committers.len(), 2);
    assert!(fixture.rewrite("HEAD~1", MESSAGE).is_err());
    let request = RewriteRequest {
        accept_committer: true,
        ..fixture.request("HEAD~1", MESSAGE)
    };
    let done = rewrite(&fixture.git, fixture.repo(), &request).unwrap();

    assert_eq!(done.sha, fixture.sha("HEAD~1"));
    assert_eq!(fixture.show("%B", "HEAD~1"), MESSAGE);
    assert_eq!(fixture.subjects(), ["Three", "New words", "One"]);
    assert_eq!(fixture.show("%an %ae %ad", "HEAD"), author);

    fixture.undo(&fixture.undoable().unwrap().id).unwrap();
    assert_eq!(fixture.sha("HEAD"), old);
}

#[test]
fn keeps_a_shared_committer_even_when_it_is_not_you() {
    let fixture = Fixture::new();
    git(&fixture.path, &["config", "user.name", "Someone Else"]);
    fixture.rewrite("HEAD~1", "Reworded").unwrap();
    assert_eq!(fixture.show("%cn", "HEAD"), "Test");
    assert_eq!(fixture.show("%cn", "HEAD~1"), "Test");
    fixture.rewrite("HEAD", "Amended").unwrap();
    assert_eq!(fixture.show("%cn", "HEAD"), "Test");
}

#[test]
fn rewords_the_very_first_commit() {
    let fixture = Fixture::new();
    let done = fixture.rewrite("HEAD~2", "Beginning").unwrap();
    assert_eq!(fixture.subjects(), ["Three", "Two", "Beginning"]);
    assert_eq!(done.sha, fixture.sha("HEAD~2"));
}

#[test]
fn ignores_rebase_settings_that_would_do_more() {
    let fixture = Fixture::new();
    fixture.commit("fixup! Two");
    git(&fixture.path, &["branch", "side", "HEAD~1"]);
    for (key, value) in [
        ("rebase.autoSquash", "true"),
        ("rebase.updateRefs", "true"),
        ("rebase.abbreviateCommands", "true"),
        ("core.abbrev", "20"),
    ] {
        git(&fixture.path, &["config", key, value]);
    }
    let side = fixture.sha("side");
    assert_eq!(fixture.plan("HEAD~2").keeping_old, ["side"]);

    fixture.rewrite("HEAD~2", "Second").unwrap();
    assert_eq!(fixture.subjects(), ["fixup! Two", "Three", "Second", "One"]);
    assert_eq!(fixture.sha("side"), side);
}

#[test]
fn refuses_what_would_lose_or_surprise() {
    let fixture = Fixture::new();
    let blocked = |name: &str| fixture.plan(name).blocked.unwrap_or_default();

    let same = fixture.rewrite("HEAD", "Three").unwrap_err();
    assert!(same.to_string().contains("not changed"));
    assert!(fixture.rewrite("HEAD", "  \n").is_err());
    let stale = RewriteRequest {
        head: fixture.sha("HEAD~1"),
        ..fixture.request("HEAD", "x")
    };
    assert!(rewrite(&fixture.git, fixture.repo(), &stale).is_err());

    fixture.sandbox.write(&fixture.path, "One", "edited");
    assert!(blocked("HEAD~1").contains("clean working tree"));
    git(&fixture.path, &["add", "."]);
    assert!(blocked("HEAD").contains("staged"));
    git(&fixture.path, &["reset", "-q", "--hard"]);

    git(&fixture.path, &["checkout", "-q", "--detach"]);
    assert!(blocked("HEAD").contains("No branch"));
    git(&fixture.path, &["checkout", "-qb", "other", "HEAD~1"]);
    fixture.commit("Elsewhere");
    git(&fixture.path, &["checkout", "-q", "main"]);
    assert!(blocked("other").contains("not on the current branch"));
    git(
        &fixture.path,
        &["merge", "-q", "--no-ff", "-m", "Merge", "other"],
    );
    assert!(blocked("HEAD~1").contains("merge"));
    // The merge itself is the newest commit and can still be reworded.
    fixture.rewrite("HEAD", "Merge, reworded").unwrap();
    assert_eq!(fixture.show("%P", "HEAD").split(' ').count(), 2);
    assert!(fixture.undoable().is_some());
}

#[test]
fn asks_before_touching_pushed_history() {
    let fixture = Fixture::new();
    git(
        &fixture.path,
        &["update-ref", "refs/remotes/origin/main", "HEAD"],
    );
    assert!(fixture.plan("HEAD~1").blocked.unwrap().contains("pushed"));
    let planned = fixture.plan("HEAD");
    assert!(planned.pushed && planned.main_branch && planned.blocked.is_none());

    assert!(fixture.rewrite("HEAD", "x").is_err());
    let once = RewriteRequest {
        confirm_pushed: true,
        ..fixture.request("HEAD", "x")
    };
    assert!(rewrite(&fixture.git, fixture.repo(), &once).is_err());
    let twice = RewriteRequest {
        confirm_main: true,
        ..once
    };
    rewrite(&fixture.git, fixture.repo(), &twice).unwrap();
    assert!(!fixture.undoable().unwrap().pushed);
}

#[test]
fn puts_the_branch_back_when_a_hook_objects() {
    let fixture = Fixture::new();
    let old = fixture.sha("HEAD");
    fixture.sandbox.write(
        &fixture.path,
        ".git/hooks/commit-msg",
        "#!/bin/sh\necho no thanks >&2\nexit 1\n",
    );
    for name in ["HEAD", "HEAD~1"] {
        let error = fixture.rewrite(name, "Refused").unwrap_err().to_string();
        assert!(error.contains("no thanks"), "{name}: {error}");
        assert_eq!(fixture.sha("HEAD"), old);
        let operation = changes::in_progress(&fixture.git, fixture.repo()).unwrap();
        assert_eq!(operation, None);
    }
    assert!(warren_refs(&fixture.git, fixture.repo())
        .unwrap()
        .is_empty());
}

#[test]
fn says_when_a_hook_changed_the_message() {
    let fixture = Fixture::new();
    fixture.sandbox.write(
        &fixture.path,
        ".git/hooks/commit-msg",
        "#!/bin/sh\necho 'Added-by: hook' >> \"$1\"\n",
    );
    assert!(fixture.rewrite("HEAD~1", "Mine").unwrap().adjusted);
}

#[test]
fn only_offers_undo_while_nothing_newer_exists() {
    let fixture = Fixture::new();
    fixture.rewrite("HEAD", "First go").unwrap();
    let first = fixture.undoable().unwrap();
    fixture.rewrite("HEAD", "Second go").unwrap();
    let second = fixture.undoable().unwrap();
    assert_ne!(first.id, second.id);
    assert!(fixture.undo(&first.id).is_err());

    fixture.commit("Later work");
    assert!(fixture.undoable().is_none());
    assert!(fixture.undo(&second.id).is_err());

    // Back at that point, the two rewrites unwind one after the other.
    git(&fixture.path, &["reset", "-q", "--hard", "HEAD~1"]);
    fixture.undo(&second.id).unwrap();
    fixture.undo(&first.id).unwrap();
    assert_eq!(fixture.subjects()[0], "Three");
}

#[test]
fn keeps_only_the_latest_backups() {
    let fixture = Fixture::new();
    for number in 0..KEPT_BACKUPS + 2 {
        fixture.rewrite("HEAD", &format!("Take {number}")).unwrap();
    }
    let refs = warren_refs(&fixture.git, fixture.repo()).unwrap();
    assert_eq!(backups(&refs).len(), KEPT_BACKUPS);
    assert_eq!(refs.len(), KEPT_BACKUPS * 2);
}

#[test]
fn tidies_like_git() {
    assert_eq!(tidy("\n\nA  \n\n\n\nB\n\n"), "A\n\nB");
    assert_eq!(tidy("  \n"), "");
}

/// A fixture whose three commits are on a bare remote called origin.
struct Pushed {
    fixture: Fixture,
    bare: String,
}

impl Pushed {
    fn new() -> Self {
        let fixture = Fixture::new();
        let bare = fixture.sandbox.bare("origin.git");
        git(&fixture.path, &["remote", "add", "origin", &bare]);
        git(&fixture.path, &["push", "-q", "-u", "origin", "main"]);
        Self { fixture, bare }
    }

    /// Rewords the newest commit, which the remote already has.
    fn reword(&self) -> Backup {
        let request = RewriteRequest {
            confirm_pushed: true,
            confirm_main: true,
            ..self.fixture.request("HEAD", "Better words")
        };
        rewrite(&self.fixture.git, self.fixture.repo(), &request).unwrap();
        self.fixture.undoable().unwrap()
    }

    fn lease(&self, backup: &Backup) -> Result<Lease> {
        lease(&self.fixture.git, self.fixture.repo(), &backup.id)
    }

    fn push(&self, lease: &Lease) -> Result<()> {
        use crate::git::network::{push_rewritten, Access};
        let access = Access::default();
        let cancel = std::sync::atomic::AtomicBool::new(false);
        push_rewritten(
            &self.fixture.git,
            self.fixture.repo(),
            lease,
            &access,
            &cancel,
        )
    }

    fn remote_tip(&self) -> String {
        rev_parse(&self.fixture.git, Path::new(&self.bare), "main").unwrap()
    }

    /// Someone else adds a commit to the remote.
    fn someone_else_pushes(&self) -> String {
        let other = self.fixture.sandbox.folder("other");
        git(&other, &["clone", "-q", &self.bare, "."]);
        git(&other, &["config", "user.name", "Other"]);
        git(&other, &["config", "user.email", "other@example.com"]);
        self.fixture.sandbox.write(&other, "theirs", "x");
        git(&other, &["add", "-A"]);
        git(&other, &["commit", "-qm", "Theirs"]);
        git(&other, &["push", "-q"]);
        self.remote_tip()
    }
}

#[test]
fn replaces_the_pushed_commit_with_a_lease_and_then_the_remote_matches() {
    let pushed = Pushed::new();
    let backup = pushed.reword();
    assert!(backup.force_needed && !backup.pushed);

    let lease = pushed.lease(&backup).unwrap();
    assert!(lease.forced);
    assert_eq!(
        lease.expected,
        rev_parse(
            &pushed.fixture.git,
            pushed.fixture.repo(),
            &format!("{BACKUPS}{}", backup.id)
        )
        .unwrap()
    );
    pushed.push(&lease).unwrap();

    assert_eq!(pushed.remote_tip(), pushed.fixture.sha("HEAD"));
    let after = pushed.fixture.undoable().unwrap();
    assert!(after.pushed && !after.force_needed);
}

#[test]
fn leaves_the_remote_alone_when_it_moved_since_the_last_fetch() {
    let pushed = Pushed::new();
    let backup = pushed.reword();
    let lease = pushed.lease(&backup).unwrap();
    // Their commit arrived after Warren last looked, so the lease no longer holds.
    let theirs = pushed.someone_else_pushes();

    let error = pushed.push(&lease).unwrap_err();

    assert!(error.to_string().contains("changed since"), "{error}");
    assert_eq!(pushed.remote_tip(), theirs);
}

#[test]
fn refuses_to_overwrite_commits_that_were_fetched_but_are_not_yours() {
    let pushed = Pushed::new();
    let backup = pushed.reword();
    let theirs = pushed.someone_else_pushes();
    git(&pushed.fixture.path, &["fetch", "-q"]);

    let error = pushed.lease(&backup).unwrap_err();

    assert!(error.to_string().contains("will not overwrite"), "{error}");
    assert_eq!(pushed.remote_tip(), theirs);
}

#[test]
fn needs_no_force_when_the_rewrite_only_touched_unpushed_commits() {
    let pushed = Pushed::new();
    pushed.fixture.commit("Four");
    let request = pushed.fixture.request("HEAD", "Four, reworded");
    rewrite(&pushed.fixture.git, pushed.fixture.repo(), &request).unwrap();
    let backup = pushed.fixture.undoable().unwrap();
    assert!(!backup.force_needed);

    let lease = pushed.lease(&backup).unwrap();
    assert!(!lease.forced);
    pushed.push(&lease).unwrap();

    assert_eq!(pushed.remote_tip(), pushed.fixture.sha("HEAD"));
}

#[test]
fn only_the_latest_untouched_rewrite_can_be_pushed() {
    let pushed = Pushed::new();
    let backup = pushed.reword();
    pushed.fixture.commit("Five");

    let error = pushed.lease(&backup).unwrap_err();

    assert!(error.to_string().contains("changed since"), "{error}");
}

#[test]
fn needs_an_upstream_that_warren_has_seen() {
    let fixture = Fixture::new();
    fixture.rewrite("HEAD", "x").unwrap();
    let backup = fixture.undoable().unwrap();

    let error = lease(&fixture.git, fixture.repo(), &backup.id).unwrap_err();

    assert!(error.to_string().contains("no upstream"), "{error}");
}
