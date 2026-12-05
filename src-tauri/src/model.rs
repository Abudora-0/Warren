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
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            git_path: None,
            default_branch: BranchName::Main,
            trailer_patterns: [
                "Co-Authored-By: *Claude*",
                "Co-Authored-By: *Copilot*",
                "Co-Authored-By: *noreply@anthropic.com*",
                "Generated with *",
            ]
            .map(String::from)
            .to_vec(),
            live_watch: true,
            start_with_windows: false,
            warn_before_rewrite: true,
        }
    }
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
