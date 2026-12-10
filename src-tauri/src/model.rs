//! Types shared with the frontend. `cargo test` regenerates `src/bindings`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DirtyCounts {
    pub staged: u32,
    pub unstaged: u32,
    pub untracked: u32,
    pub conflicted: u32,
    /// Distinct paths. A file that is both staged and unstaged counts once.
    pub files: u32,
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Remote {
    pub name: String,
    pub url: String,
    /// Empty for a remote that is a folder on disk.
    pub host: String,
    pub owner: String,
    pub repo: String,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum RepoStatus {
    InSync,
    NeedsAttention,
    /// Reserved for CI results in v1.1.
    Failed,
    LocalOnly,
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Repo {
    pub id: String,
    pub path: String,
    pub name: String,
    pub branch: Option<String>,
    pub head_sha: Option<String>,
    pub detached: bool,
    pub upstream: Option<String>,
    pub dirty: DirtyCounts,
    pub ahead: Option<u32>,
    pub behind: Option<u32>,
    pub remote: Option<Remote>,
    pub other_remotes: Vec<Remote>,
    pub status: RepoStatus,
    pub last_commit_at: Option<i64>,
    pub scanned_at: i64,
    /// Why git could not read this repo, if it could not.
    pub problem: Option<String>,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum BranchName {
    #[default]
    Main,
    Master,
}

impl BranchName {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Main => "main",
            Self::Master => "master",
        }
    }
}

#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Settings {
    /// Chosen by the user. `None` means find git automatically.
    pub git_path: Option<String>,
    pub default_branch: BranchName,
    pub trailer_patterns: Vec<String>,
    pub live_watch: bool,
    pub start_with_windows: bool,
    pub warn_before_rewrite: bool,
    /// Stops every request to GitHub.
    pub offline: bool,
    /// Look for a newer Warren when it starts. Installing is always asked about.
    pub check_updates: bool,
    /// Read check results and releases for repos that have an account.
    pub ci_status: bool,
    /// Say so when a repo's checks start failing.
    pub ci_notifications: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            git_path: None,
            default_branch: BranchName::Main,
            // Matched against whole lines, so people who share a tool's name are left alone.
            trailer_patterns: [
                "Co-Authored-By: *noreply@anthropic.com*",
                "Co-Authored-By: Claude <*",
                "Co-Authored-By: *Copilot*",
                "Co-Authored-By: *cursoragent@cursor.com*",
                "Co-Authored-By: *noreply@openai.com*",
                "Co-Authored-By: *@aider.chat*",
                "Co-Authored-By: *devin-ai-integration*",
                "Co-Authored-By: *gemini-code-assist*",
                "Generated with [*",
                "*Generated with [Claude Code]*",
                "*https://claude.ai/*",
                "*https://chatgpt.com/*",
                "Claude-Session: *",
            ]
            .map(String::from)
            .to_vec(),
            live_watch: true,
            start_with_windows: false,
            warn_before_rewrite: true,
            offline: false,
            check_updates: true,
            ci_status: true,
            ci_notifications: true,
        }
    }
}

/// A signed-in GitHub account. The token is kept in Windows Credential Manager, never here.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Account {
    /// `host/login`, so the same login on two hosts stays apart.
    pub id: String,
    pub host: String,
    pub login: String,
    pub name: Option<String>,
    pub scopes: Vec<String>,
}

/// What the person needs to approve a sign-in on GitHub.
#[derive(Serialize, TS, Clone, Debug)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SignIn {
    pub user_code: String,
    pub verification_uri: String,
    /// Unix seconds.
    pub expires_at: i64,
}

#[derive(Serialize, TS, Clone, Debug)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GitInfo {
    pub path: Option<String>,
    pub version: Option<String>,
    /// Why git cannot be used, if it cannot.
    pub problem: Option<String>,
}

#[derive(Serialize, TS, Clone, Copy, Debug)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ScanProgress {
    pub found: u32,
    pub done: u32,
}

#[derive(Serialize, TS, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ScanSummary {
    /// Roots that were missing or too slow. Their cached repos are kept.
    pub unreachable: Vec<String>,
}

/// What a repo needs and carries before it is published.
#[derive(Serialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PublishPlan {
    /// A repo name taken from the folder, which GitHub accepts.
    pub suggested_name: String,
    pub branch: String,
    pub commits: u32,
    /// Files in the history whose names suggest passwords or keys.
    pub secrets: Vec<String>,
    /// Files in the history over GitHub's 100 MB limit, which would stop the push.
    pub large: Vec<SizedPath>,
    /// Why the name cannot be used, if it cannot.
    pub name_problem: Option<String>,
    /// The API call and git commands, as they will run.
    pub steps: Vec<String>,
}

#[derive(Deserialize, TS, Clone, Debug)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PublishRequest {
    /// The signed-in account that creates the repo. Empty when not chosen yet.
    pub account: String,
    /// An organisation to create it under. `None` is the account itself.
    pub owner: Option<String>,
    pub name: String,
    pub description: String,
    pub private: bool,
}

/// The repo exists on GitHub once this is returned.
#[derive(Serialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PublishReport {
    pub url: String,
    /// False when the push failed. The new remote stays, so the push can be retried.
    pub pushed: bool,
    pub error: Option<String>,
}

/// What a fetch of every repo did.
#[derive(Serialize, TS, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FetchAll {
    pub fetched: u32,
    /// Repos that were already being synced.
    pub skipped: u32,
    pub failed: Vec<SyncFailure>,
    /// Cancel was pressed before every repo was done.
    pub stopped: bool,
}

#[derive(Serialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SyncFailure {
    pub repo_id: String,
    pub name: String,
    pub message: String,
}

/// Serialised as the letter git uses.
#[derive(Serialize, TS, Clone, Copy, Debug, PartialEq)]
#[ts(export)]
pub enum FileStatus {
    #[serde(rename = "M")]
    Modified,
    #[serde(rename = "A")]
    Added,
    #[serde(rename = "D")]
    Deleted,
    #[serde(rename = "R")]
    Renamed,
    #[serde(rename = "U")]
    Conflicted,
    #[serde(rename = "?")]
    Untracked,
}

/// One path in the working tree. A partly staged file has both sides set.
#[derive(Serialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChangedFile {
    pub path: String,
    pub old_path: Option<String>,
    pub staged: Option<FileStatus>,
    pub unstaged: Option<FileStatus>,
}

#[derive(Serialize, TS, Clone, Debug)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Changes {
    pub files: Vec<ChangedFile>,
    /// A merge, rebase or similar that must be finished before committing here.
    pub in_progress: Option<String>,
}

#[derive(Serialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Commit {
    pub sha: String,
    pub short: String,
    pub subject: String,
    pub body: String,
    pub author_name: String,
    pub author_email: String,
    pub authored_at: i64,
    pub parents: Vec<String>,
    /// Already on a remote branch.
    pub pushed: bool,
}

#[derive(Serialize, TS, Clone, Debug)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct History {
    pub commits: Vec<Commit>,
    pub has_more: bool,
}

#[derive(Serialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CommitFile {
    pub path: String,
    pub old_path: Option<String>,
    pub status: FileStatus,
}

#[derive(Serialize, TS, Clone, Debug)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CommitDetails {
    pub commit: Commit,
    /// Compared with the first parent.
    pub files: Vec<CommitFile>,
}

/// Which diff of one file to read.
#[derive(Deserialize, TS, Clone, Debug)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(export)]
pub enum DiffSpec {
    Commit {
        sha: String,
        path: String,
        old_path: Option<String>,
    },
    Staged {
        path: String,
        old_path: Option<String>,
    },
    Unstaged {
        path: String,
    },
    Untracked {
        path: String,
    },
}

#[derive(Serialize, TS, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum LineKind {
    Add,
    Del,
    Ctx,
}

#[derive(Serialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DiffLine {
    pub kind: LineKind,
    pub old_no: Option<u32>,
    pub new_no: Option<u32>,
    pub text: String,
}

#[derive(Serialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Hunk {
    pub header: String,
    pub lines: Vec<DiffLine>,
}

#[derive(Serialize, TS, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Diff {
    pub hunks: Vec<Hunk>,
    pub binary: bool,
    /// Lines cut from a very long diff.
    pub hidden_lines: u32,
    /// The file is too big to read without being asked.
    pub too_large: bool,
}

#[derive(Serialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Identity {
    pub name: Option<String>,
    pub email: Option<String>,
}

/// A bundled `.gitignore`.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, Default, PartialEq)]
#[ts(export)]
pub enum Template {
    Node,
    Python,
    Rust,
    Java,
    /// Only the files Windows scatters around.
    #[default]
    #[serde(rename = "None")]
    #[ts(rename = "None")]
    Minimal,
}

#[derive(Serialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SizedPath {
    pub path: String,
    pub bytes: u64,
}

/// A dependency or build folder, which rarely belongs in git.
#[derive(Serialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct JunkFolder {
    pub name: String,
    /// All folders of this name together.
    pub bytes: u64,
    /// Whether the suggested ignore rules keep it out of the first commit.
    pub excluded: bool,
}

/// What Warren found in a folder before touching it.
#[derive(Serialize, TS, Clone, Debug)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InitCheck {
    pub path: String,
    pub name: String,
    pub is_repo: bool,
    /// An earlier attempt left an empty `.git`, which Warren will carry on with.
    pub leftover: bool,
    /// The repo this folder sits inside, if any.
    pub parent_repo: Option<String>,
    /// Why Warren will not make a repo here.
    pub blocked: Option<String>,
    pub files: u32,
    pub bytes: u64,
    /// False when the folder was too big to finish counting.
    pub complete: bool,
    pub junk: Vec<JunkFolder>,
    /// Files over 100 MB.
    pub large: Vec<SizedPath>,
    pub template: Template,
    pub has_gitignore: bool,
    pub has_readme: bool,
}

#[derive(Deserialize, TS, Clone, Debug)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NewIdentity {
    pub name: String,
    pub email: String,
    pub global: bool,
}

#[derive(Deserialize, TS, Clone, Debug)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InitOptions {
    pub message: String,
    pub branch: BranchName,
    pub template: Template,
    pub readme: bool,
    /// Add the template to a `.gitignore` that is already there.
    pub append_gitignore: bool,
    pub identity: Option<NewIdentity>,
}

#[derive(Serialize, TS, Clone, Copy, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum StepState {
    #[default]
    Pending,
    Done,
    Failed,
}

#[derive(Serialize, TS, Clone, Debug)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InitStep {
    pub title: String,
    /// Shown to the user before it runs.
    pub command: String,
    pub state: StepState,
}

/// What init would do, without doing it.
#[derive(Serialize, TS, Clone, Debug)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InitPlan {
    pub steps: Vec<InitStep>,
    /// Files and size of the first commit.
    pub files: u32,
    pub bytes: u64,
    pub large: Vec<SizedPath>,
    /// Repos inside the folder, which git would record only as links.
    pub nested: Vec<String>,
}

#[derive(Serialize, TS, Clone, Debug)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InitReport {
    pub steps: Vec<InitStep>,
    /// Short hash of the first commit.
    pub commit: Option<String>,
    pub error: Option<String>,
    /// Git needs a name and email before the commit can be made.
    pub identity_missing: bool,
    /// The failed attempt left a `.git` folder that Warren can remove.
    pub removable: bool,
    pub repo_id: Option<String>,
}

/// Where AI trailer lines sit in a message, and the message without them.
#[derive(Serialize, TS, Clone, Debug)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MessageCheck {
    /// Line numbers, counted from zero.
    pub flagged: Vec<u32>,
    pub stripped: String,
}

/// What rewording a commit would involve.
#[derive(Serialize, TS, Clone, Debug)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RewritePlan {
    /// The tip this plan was made for.
    pub head: String,
    pub branch: Option<String>,
    /// The commit's whole message as it is now.
    pub message: String,
    /// Why Warren will not reword this commit.
    pub blocked: Option<String>,
    /// True for the newest commit, which is amended.
    pub latest: bool,
    pub pushed: bool,
    /// Pushed history of main or master asks twice.
    pub main_branch: bool,
    /// How many commits get a new hash.
    pub commits: u32,
    /// Set when the commits have several committers, who cannot all be kept.
    pub committers: Vec<String>,
    /// Some of them are signed, and the signatures will not survive as they are.
    pub signed: bool,
    /// Branches and tags that will go on pointing at the old commits.
    pub keeping_old: Vec<String>,
}

#[derive(Deserialize, TS, Clone, Debug)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RewriteRequest {
    pub sha: String,
    /// From the plan, so nothing is rewritten if the branch has moved since.
    pub head: String,
    pub message: String,
    pub confirm_pushed: bool,
    pub confirm_main: bool,
    pub accept_committer: bool,
}

/// A rewrite that can still be taken back.
#[derive(Serialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Backup {
    /// Branch and time, which name the backup ref.
    pub id: String,
    pub branch: String,
    /// Short hashes of the tip before and after.
    pub before: String,
    pub after: String,
    pub created_at: i64,
    /// The rewritten commits have been pushed since.
    pub pushed: bool,
    /// The old commits are on a remote and the new ones are not, so pushing needs a force.
    pub force_needed: bool,
}

/// How a repo's account was found.
#[derive(Serialize, TS, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum How {
    /// The person picked it for this repo.
    Chosen,
    /// It is the account mapped to the remote's SSH alias in Settings.
    Alias,
    /// Its login is the remote's owner.
    Owner,
}

/// The account that speaks for one repo.
#[derive(Serialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ResolvedAccount {
    /// An account id, `host/login`.
    pub account: String,
    pub how: How,
}

/// Permission to replace the commits on a remote with the rewritten ones.
#[derive(Deserialize, TS, Clone, Debug)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PushRewritten {
    /// The backup the rewrite left, which names what is being pushed.
    pub backup: String,
    pub understood: bool,
    /// The second confirmation, needed on main and master.
    pub confirmed_main: bool,
}

#[derive(Serialize, TS, Clone, Debug)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Rewritten {
    /// The reworded commit's new hash.
    pub sha: String,
    /// A git hook saved something other than what was typed.
    pub adjusted: bool,
}

/// What the checks on a commit add up to.
#[derive(Serialize, TS, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CiState {
    Passing,
    Failing,
    Running,
    /// Nothing has run on the commit.
    None,
    /// GitHub would not show the checks to this sign-in.
    Unavailable,
}

#[derive(Serialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CiCheck {
    pub name: String,
    pub url: Option<String>,
    /// Set for GitHub Actions checks, which have a log and can be run again. Kept as text
    /// because the numbers are too big for the screen's number type to be trusted with.
    pub job: Option<String>,
    pub run: Option<String>,
}

/// A newer Warren that can be installed.
#[derive(Serialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpdateInfo {
    pub version: String,
    pub current: String,
}

/// The result for one commit that has had a workflow run.
#[derive(Serialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CommitCi {
    pub sha: String,
    pub state: CiState,
}

#[derive(Serialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Release {
    pub tag: String,
    pub name: Option<String>,
    pub url: Option<String>,
    pub published_at: Option<String>,
    pub prerelease: bool,
}

/// CI for the tip of a repo's branch on GitHub, plus its latest release.
#[derive(Serialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CiReport {
    pub state: CiState,
    /// The commit the checks belong to.
    pub sha: Option<String>,
    /// One plain sentence, such as "2 of 12 checks failed".
    pub summary: String,
    /// The checks that failed, as many as fit on screen.
    pub failing: Vec<CiCheck>,
    /// Recent workflow results by commit, for badges on the timeline.
    pub commits: Vec<CommitCi>,
    pub release: Option<Release>,
    pub checked_at: i64,
}

/// What a refresh found. Both parts are empty when the repo has nothing to check, and only
/// `limited_until` is set while GitHub's rate limit holds Warren back.
#[derive(Serialize, TS, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CiAnswer {
    pub report: Option<CiReport>,
    /// When GitHub lets Warren ask again, in seconds since the epoch.
    pub limited_until: Option<i64>,
}
