//! A failed GitHub Actions job: the end of its log, and running it again.

use serde_json::json;

use super::client::{Http, Urls};
use crate::error::{Result, WarrenError};
use crate::git::redact;

/// Enough to see what broke without filling the screen.
const LINES_BEFORE: usize = 30;
const LINES_AFTER: usize = 5;

pub fn log(
    http: &Http,
    urls: &Urls,
    token: &str,
    owner: &str,
    repo: &str,
    job: &str,
) -> Result<String> {
    let url = format!("{}/repos/{owner}/{repo}/actions/jobs/{job}/logs", urls.api);
    let (status, text) = http.get_text(&url, token)?;
    match status {
        200..=299 => Ok(excerpt(&text)),
        401 => Err(signed_out()),
        404 | 410 => Err(WarrenError::Invalid(
            "GitHub has no log for this check any more.".into(),
        )),
        _ => Err(WarrenError::Invalid(
            "GitHub would not show this log to this sign-in.".into(),
        )),
    }
}

/// Runs the failed jobs of a workflow run again, along with the jobs that wait for them.
pub fn rerun(
    http: &Http,
    urls: &Urls,
    token: &str,
    owner: &str,
    repo: &str,
    run: &str,
) -> Result<()> {
    let url = format!(
        "{}/repos/{owner}/{repo}/actions/runs/{run}/rerun-failed-jobs",
        urls.api
    );
    let reply = http.post_json(&url, token, &json!({}))?;
    match reply.status {
        200..=299 => Ok(()),
        401 => Err(signed_out()),
        _ => {
            let why = reply.body["message"]
                .as_str()
                .unwrap_or("It gave no reason.");
            Err(WarrenError::Invalid(format!(
                "GitHub would not run it again. {why}"
            )))
        }
    }
}

fn signed_out() -> WarrenError {
    WarrenError::Auth("GitHub no longer accepts this sign-in. Sign in again in Settings.".into())
}

/// The lines around the last error, or the last lines when nothing is marked as one. The end
/// of a log is mostly cleanup, so the tail alone would often miss what went wrong.
fn excerpt(log: &str) -> String {
    let lines: Vec<String> = log.lines().map(plain).collect();
    let (from, to) = match lines.iter().rposition(|line| line.contains("##[error]")) {
        Some(at) => (
            at.saturating_sub(LINES_BEFORE),
            lines.len().min(at + 1 + LINES_AFTER),
        ),
        None => (
            lines.len().saturating_sub(LINES_BEFORE + LINES_AFTER),
            lines.len(),
        ),
    };
    redact::scrub(&lines[from..to].join("\n"))
}

/// A log line without its timestamp, colour codes or byte order mark.
fn plain(line: &str) -> String {
    let line = line.trim_start_matches('\u{feff}');
    let line = match line.split_once(' ') {
        Some((stamp, rest)) if is_stamp(stamp) => rest,
        _ => line,
    };
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars();
    while let Some(next) = chars.next() {
        if next != '\u{1b}' {
            if !next.is_control() || next == '\t' {
                out.push(next);
            }
            continue;
        }
        // An escape sequence runs up to its first letter.
        for part in chars.by_ref() {
            if part.is_ascii_alphabetic() {
                break;
            }
        }
    }
    out
}

fn is_stamp(text: &str) -> bool {
    text.len() >= 20 && text.ends_with('Z') && text.as_bytes()[4] == b'-' && text.contains('T')
}

#[cfg(test)]
mod tests;
