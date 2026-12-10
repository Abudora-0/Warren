//! Reading CI results and the latest release from GitHub. Read only.
//!
//! Every answer is kept with its ETag, so asking again about something that did not change
//! comes back as a 304, which GitHub does not count against the rate limit.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

use serde_json::Value;

use super::client::{Http, Limit, Reply, Urls};
use crate::error::{Result, WarrenError};
use crate::model::{CiCheck, CiReport, CiState, CommitCi, Release};

/// Failed checks listed by name. The summary still counts all of them.
const SHOWN_FAILURES: usize = 5;
const RUNS_SHOWN: usize = 30;
/// Used when GitHub limits Warren without saying for how long.
const DEFAULT_WAIT: i64 = 60;

/// What the repo is asked about.
pub struct Target<'a> {
    pub owner: &'a str,
    pub repo: &'a str,
    /// A branch name, or a commit hash when HEAD is detached.
    pub reference: &'a str,
    /// Set when `reference` is a branch, which is what workflow runs can be listed by.
    pub branch: Option<&'a str>,
}

pub enum Outcome {
    Report(Box<CiReport>),
    /// GitHub's rate limit holds until this time, in seconds since the epoch.
    Limited(i64),
}

/// Answers kept from earlier, and how long Warren has been asked to keep away.
#[derive(Default)]
pub struct Memory {
    answers: Mutex<HashMap<String, (String, Value)>>,
    limited_until: Mutex<i64>,
}

impl Memory {
    /// Until when to stay away from GitHub, if that is still in the future.
    pub fn limited(&self, now: i64) -> Option<i64> {
        let until = *lock(&self.limited_until);
        (until > now).then_some(until)
    }

    /// Forgets everything, as when a sign-in is removed.
    pub fn clear(&self) {
        lock(&self.answers).clear();
        *lock(&self.limited_until) = 0;
    }

    fn limit(&self, until: i64) {
        let mut held = lock(&self.limited_until);
        *held = (*held).max(until);
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Why a request could not be answered.
enum Stop {
    Limited(i64),
    Failed(WarrenError),
}

impl From<WarrenError> for Stop {
    fn from(error: WarrenError) -> Self {
        Self::Failed(error)
    }
}

enum Answer {
    Body(Value),
    /// GitHub answered with a refusal that only means there is nothing to show.
    Missing,
}

struct Asker<'a> {
    http: &'a Http,
    urls: &'a Urls,
    token: &'a str,
    /// Keeps answers apart between sign-ins, since each may be allowed to see different things.
    account: &'a str,
    memory: &'a Memory,
    now: i64,
}

impl Asker<'_> {
    fn get(&self, path: &str) -> std::result::Result<Answer, Stop> {
        let url = format!("{}{path}", self.urls.api);
        let key = format!("{}\n{url}", self.account);
        let known = lock(&self.memory.answers).get(&key).cloned();
        let etag = known.as_ref().map(|(etag, _)| etag.as_str());
        let reply = self.http.get_if_changed(&url, self.token, etag)?;
        if let Some(until) = self.limited_until(&reply) {
            self.memory.limit(until);
            return Err(Stop::Limited(until));
        }
        match reply.status {
            304 => match known {
                Some((_, body)) => Ok(Answer::Body(body)),
                None => Err(unexpected()),
            },
            200..=299 => {
                if let Some(etag) = reply.etag {
                    lock(&self.memory.answers).insert(key, (etag, reply.body.clone()));
                }
                Ok(Answer::Body(reply.body))
            }
            401 => Err(WarrenError::Auth(
                "GitHub no longer accepts this sign-in. Sign in again in Settings.".into(),
            )
            .into()),
            400..=499 => Ok(Answer::Missing),
            _ => Err(WarrenError::Network("GitHub could not answer just now.".into()).into()),
        }
    }

    /// A 403 or 429 that is about the rate limit rather than about permission.
    fn limited_until(&self, reply: &Reply) -> Option<i64> {
        let Limit {
            remaining,
            reset,
            retry_after,
        } = reply.limit;
        let refused = matches!(reply.status, 403 | 429);
        let says_so = reply.body["message"]
            .as_str()
            .is_some_and(|message| message.to_lowercase().contains("rate limit"));
        if !refused || !(remaining == Some(0) || retry_after.is_some() || says_so) {
            return None;
        }
        let wait = retry_after.map(|seconds| self.now + seconds);
        Some(
            wait.or(reset)
                .unwrap_or(self.now + DEFAULT_WAIT)
                .max(self.now + 1),
        )
    }
}

fn unexpected() -> Stop {
    WarrenError::Network("GitHub sent an answer Warren did not expect.".into()).into()
}

/// Looks up CI for the branch tip and the latest release. A repo GitHub will not show to this
/// sign-in comes back as `Unavailable`, not as an error.
pub fn refresh(
    http: &Http,
    urls: &Urls,
    token: &str,
    account: &str,
    memory: &Memory,
    target: &Target,
    now: i64,
) -> Result<Outcome> {
    let asker = Asker {
        http,
        urls,
        token,
        account,
        memory,
        now,
    };
    match gather(&asker, target) {
        Ok(report) => Ok(Outcome::Report(Box::new(report))),
        Err(Stop::Limited(until)) => Ok(Outcome::Limited(until)),
        Err(Stop::Failed(error)) => Err(error),
    }
}

fn gather(asker: &Asker, target: &Target) -> std::result::Result<CiReport, Stop> {
    let base = format!("/repos/{}/{}", target.owner, target.repo);
    let reference = encode(target.reference);
    let runs = asker.get(&format!(
        "{base}/commits/{reference}/check-runs?per_page=100"
    ))?;
    let Answer::Body(runs) = runs else {
        return Ok(unavailable(asker.now));
    };
    let statuses = match asker.get(&format!("{base}/commits/{reference}/status?per_page=100"))? {
        Answer::Body(body) => body,
        Answer::Missing => Value::Null,
    };

    let mut tally = Tally::default();
    tally.add_runs(&runs);
    tally.add_statuses(&statuses);
    let sha = statuses["sha"]
        .as_str()
        .or_else(|| runs["check_runs"][0]["head_sha"].as_str())
        .map(str::to_string);

    let commits = match target.branch {
        Some(branch) => workflow_results(asker, &base, branch)?,
        None => Vec::new(),
    };
    let release = match asker.get(&format!("{base}/releases/latest"))? {
        Answer::Body(body) => release(&body),
        Answer::Missing => None,
    };
    let (state, summary) = tally.verdict();
    Ok(CiReport {
        state,
        sha,
        summary,
        failing: tally.failing.into_iter().take(SHOWN_FAILURES).collect(),
        commits,
        release,
        checked_at: asker.now,
    })
}

fn unavailable(now: i64) -> CiReport {
    CiReport {
        state: CiState::Unavailable,
        sha: None,
        summary: "GitHub would not show the checks for this repo to this sign-in. \
                  It may be missing, or the sign-in may lack access."
            .into(),
        failing: Vec::new(),
        commits: Vec::new(),
        release: None,
        checked_at: now,
    }
}

/// Counts of finished and unfinished checks on one commit.
#[derive(Default)]
struct Tally {
    passed: u32,
    failed: u32,
    running: u32,
    failing: Vec<CiCheck>,
}

impl Tally {
    fn add_runs(&mut self, body: &Value) {
        for run in body["check_runs"].as_array().into_iter().flatten() {
            let found = match (run["status"].as_str(), run["conclusion"].as_str()) {
                (Some("completed"), conclusion) => finished(conclusion),
                _ => Some(CiState::Running),
            };
            let ids = actions_ids(run);
            self.count(found, &run["name"], &run["html_url"], ids);
        }
    }

    /// Older tools report with commit statuses instead of check runs.
    fn add_statuses(&mut self, body: &Value) {
        for status in body["statuses"].as_array().into_iter().flatten() {
            let found = match status["state"].as_str() {
                Some("success") => Some(CiState::Passing),
                Some("failure" | "error") => Some(CiState::Failing),
                Some("pending") => Some(CiState::Running),
                _ => None,
            };
            self.count(found, &status["context"], &status["target_url"], None);
        }
    }

    fn count(
        &mut self,
        state: Option<CiState>,
        name: &Value,
        url: &Value,
        actions: Option<(String, String)>,
    ) {
        match state {
            Some(CiState::Passing) => self.passed += 1,
            Some(CiState::Running) => self.running += 1,
            Some(CiState::Failing) => {
                self.failed += 1;
                let (run, job) = actions.unzip();
                self.failing.push(CiCheck {
                    name: name.as_str().unwrap_or("A check").to_string(),
                    url: url.as_str().map(str::to_string),
                    job,
                    run,
                });
            }
            _ => {}
        }
    }

    /// Any failure outweighs anything still running, which outweighs the passes.
    fn verdict(&self) -> (CiState, String) {
        let total = self.passed + self.failed + self.running;
        let checks = |count: u32| format!("{count} of {total} check{}", plural(total));
        if self.failed > 0 {
            (CiState::Failing, format!("{} failed", checks(self.failed)))
        } else if self.running > 0 {
            (
                CiState::Running,
                format!("{} still running", checks(self.running)),
            )
        } else if self.passed > 0 {
            let all = if total == 1 {
                "The check"
            } else {
                "All checks"
            };
            (CiState::Passing, format!("{all} passed ({total})"))
        } else {
            (CiState::None, "No checks have run on this commit.".into())
        }
    }
}

/// The workflow run and job behind a check, when GitHub Actions made it. Its address ends
/// in `/actions/runs/<run>/job/<job>`.
fn actions_ids(check: &Value) -> Option<(String, String)> {
    if check["app"]["slug"].as_str() != Some("github-actions") {
        return None;
    }
    let (_, tail) = check["details_url"]
        .as_str()?
        .split_once("/actions/runs/")?;
    let (run, job) = tail.split_once("/job/")?;
    let job = job.split(['?', '#', '/']).next()?;
    (is_id(run) && is_id(job)).then(|| (run.to_string(), job.to_string()))
}

/// Ids are plain numbers, so nothing else is ever put into an address.
pub fn is_id(text: &str) -> bool {
    !text.is_empty() && text.len() <= 20 && text.bytes().all(|byte| byte.is_ascii_digit())
}

fn plural(count: u32) -> &'static str {
    if count == 1 {
        ""
    } else {
        "s"
    }
}

/// Cancelled, skipped, neutral and stale runs say nothing about whether the code works.
fn finished(conclusion: Option<&str>) -> Option<CiState> {
    match conclusion {
        Some("success") => Some(CiState::Passing),
        Some("failure" | "timed_out" | "startup_failure") => Some(CiState::Failing),
        _ => None,
    }
}

/// The latest workflow runs on the branch, one result per commit.
fn workflow_results(
    asker: &Asker,
    base: &str,
    branch: &str,
) -> std::result::Result<Vec<CommitCi>, Stop> {
    let path = format!(
        "{base}/actions/runs?branch={}&per_page={RUNS_SHOWN}",
        encode(branch)
    );
    let Answer::Body(body) = asker.get(&path)? else {
        return Ok(Vec::new());
    };
    let mut found: Vec<CommitCi> = Vec::new();
    for run in body["workflow_runs"].as_array().into_iter().flatten() {
        let Some(sha) = run["head_sha"].as_str() else {
            continue;
        };
        let state = match run["status"].as_str() {
            Some("completed") => finished(run["conclusion"].as_str()),
            _ => Some(CiState::Running),
        };
        let Some(state) = state else { continue };
        match found.iter_mut().find(|commit| commit.sha == sha) {
            Some(commit) => commit.state = worse(commit.state, state),
            None => found.push(CommitCi {
                sha: sha.to_string(),
                state,
            }),
        }
    }
    Ok(found)
}

fn worse(a: CiState, b: CiState) -> CiState {
    let rank = |state| match state {
        CiState::Failing => 2,
        CiState::Running => 1,
        _ => 0,
    };
    if rank(b) > rank(a) {
        b
    } else {
        a
    }
}

fn release(body: &Value) -> Option<Release> {
    let text = |name: &str| body[name].as_str().map(str::to_string);
    Some(Release {
        tag: text("tag_name")?,
        name: text("name").filter(|name| !name.is_empty()),
        url: text("html_url"),
        published_at: text("published_at"),
        prerelease: body["prerelease"].as_bool().unwrap_or(false),
    })
}

/// Escapes a branch name for a URL, keeping the slashes.
fn encode(name: &str) -> String {
    let mut out = String::new();
    for byte in name.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                out.push(byte as char)
            }
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests;
