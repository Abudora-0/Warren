//! The one place that makes HTTP requests.

use std::env;
use std::time::Duration;

use serde_json::Value;
use ureq::Agent;

use crate::error::{Result, WarrenError};

const TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone, Debug)]
pub struct Urls {
    /// Where people sign in and approve.
    pub web: String,
    pub api: String,
}

impl Urls {
    /// Overridable, so tests are never sent to the real GitHub.
    pub fn from_env() -> Self {
        let read = |name: &str, default: &str| {
            let value = env::var(name).ok().filter(|value| !value.is_empty());
            value
                .unwrap_or_else(|| default.into())
                .trim_end_matches('/')
                .to_string()
        };
        Self {
            web: read("WARREN_GITHUB_WEB", "https://github.com"),
            api: read("WARREN_GITHUB_API", "https://api.github.com"),
        }
    }

    pub fn host(&self) -> &str {
        self.web
            .split_once("://")
            .map_or(&self.web, |(_, rest)| rest)
    }
}

pub struct Reply {
    pub status: u16,
    /// `Null` for a 304, which has no body.
    pub body: Value,
    pub etag: Option<String>,
    pub limit: Limit,
}

/// What GitHub said about its rate limit, from the response headers.
#[derive(Default, Debug, Clone, Copy, PartialEq)]
pub struct Limit {
    pub remaining: Option<u32>,
    /// When the limit resets, in seconds since the epoch.
    pub reset: Option<i64>,
    /// Seconds to wait, sent with secondary limits.
    pub retry_after: Option<i64>,
}

pub struct Http {
    agent: Agent,
}

impl Http {
    pub fn new() -> Self {
        let config = Agent::config_builder()
            .timeout_global(Some(TIMEOUT))
            // GitHub explains its refusals in the body, so a 4xx is an answer, not a failure.
            .http_status_as_error(false)
            .user_agent("Warren")
            .build();
        Self {
            agent: config.into(),
        }
    }

    pub fn post_form(&self, url: &str, form: &[(&str, &str)]) -> Result<Reply> {
        let request = self.agent.post(url).header("Accept", "application/json");
        reply(request.send_form(form.iter().copied()))
    }

    pub fn get(&self, url: &str, token: &str) -> Result<Reply> {
        self.get_if_changed(url, token, None)
    }

    /// With the ETag of an earlier answer, GitHub replies 304 when nothing changed,
    /// and that costs no rate limit.
    pub fn get_if_changed(&self, url: &str, token: &str, etag: Option<&str>) -> Result<Reply> {
        let mut request = self
            .agent
            .get(url)
            .header("Accept", "application/vnd.github+json")
            .header("Authorization", &format!("Bearer {token}"));
        if let Some(etag) = etag {
            request = request.header("If-None-Match", etag);
        }
        reply(request.call())
    }
}

impl Http {
    pub fn post_json(&self, url: &str, token: &str, body: &Value) -> Result<Reply> {
        let request = self
            .agent
            .post(url)
            .header("Accept", "application/vnd.github+json")
            .header("Authorization", &format!("Bearer {token}"));
        reply(request.send_json(body))
    }
}

fn reply(
    result: std::result::Result<ureq::http::Response<ureq::Body>, ureq::Error>,
) -> Result<Reply> {
    let mut response = result.map_err(unreachable)?;
    let status = response.status().as_u16();
    let header = |name: &str| {
        let value = response.headers().get(name)?.to_str().ok()?;
        Some(value.to_string())
    };
    let etag = header("etag");
    let limit = Limit {
        remaining: header("x-ratelimit-remaining").and_then(|value| value.parse().ok()),
        reset: header("x-ratelimit-reset").and_then(|value| value.parse().ok()),
        retry_after: header("retry-after").and_then(|value| value.parse().ok()),
    };
    let body = if status == 304 {
        Value::Null
    } else {
        response.body_mut().read_json::<Value>().map_err(|_| {
            WarrenError::Network("GitHub sent an answer Warren could not read.".into())
        })?
    };
    Ok(Reply {
        status,
        body,
        etag,
        limit,
    })
}

/// Plain words for a failed request. The text never includes headers, so no token can leak.
fn unreachable(error: ureq::Error) -> WarrenError {
    let message = match error {
        ureq::Error::Timeout(_) => {
            "GitHub did not answer in time. Check your connection.".to_string()
        }
        other => format!("Could not reach GitHub. {other}"),
    };
    WarrenError::Network(message)
}
