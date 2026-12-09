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
    pub body: Value,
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
        let request = self
            .agent
            .get(url)
            .header("Accept", "application/vnd.github+json")
            .header("Authorization", &format!("Bearer {token}"));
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
    let body = response
        .body_mut()
        .read_json::<Value>()
        .map_err(|_| WarrenError::Network("GitHub sent an answer Warren could not read.".into()))?;
    Ok(Reply { status, body })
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
