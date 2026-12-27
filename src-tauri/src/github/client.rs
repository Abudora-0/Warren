//! The one place that makes HTTP requests.

use std::env;
use std::io::Read;
use std::time::Duration;

use serde_json::Value;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use ureq::Agent;

use crate::error::{Result, WarrenError};

const TIMEOUT: Duration = Duration::from_secs(10);
const LOG_TIMEOUT: Duration = Duration::from_secs(60);
const LOG_LIMIT: u64 = 100 * 1024 * 1024;
const LOG_KEPT: usize = 256 * 1024;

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
        Self::with_timeout(TIMEOUT)
    }

    fn with_timeout(timeout: Duration) -> Self {
        // Windows does the TLS and decides which certificates to trust. ureq never picks this
        // up by itself, and panics on the first https address without it.
        let tls = TlsConfig::builder()
            .provider(TlsProvider::NativeTls)
            .root_certs(RootCerts::PlatformVerifier)
            .build();
        let config = Agent::config_builder()
            .tls_config(tls)
            .timeout_global(Some(timeout))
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
    /// For logs, which are plain text, large and slow to arrive. Only the end is kept.
    /// GitHub answers with a redirect to its storage, which is followed without the token.
    pub fn get_text(&self, url: &str, token: &str) -> Result<(u16, String)> {
        let request = self
            .agent
            .get(url)
            .header("Authorization", &format!("Bearer {token}"))
            .config()
            .timeout_global(Some(LOG_TIMEOUT))
            .build();
        let mut response = request.call().map_err(unreachable)?;
        let status = response.status().as_u16();
        let reader = response.body_mut().with_config().limit(LOG_LIMIT).reader();
        let text = tail(reader, LOG_KEPT)
            .map_err(|_| WarrenError::Network("The log stopped arriving.".into()))?;
        Ok((status, text))
    }

    pub fn post_json(&self, url: &str, token: &str, body: &Value) -> Result<Reply> {
        let request = self
            .agent
            .post(url)
            .header("Accept", "application/vnd.github+json")
            .header("Authorization", &format!("Bearer {token}"));
        reply(request.send_json(body))
    }
}

/// The last `keep` bytes of a stream, without holding the rest.
fn tail(mut reader: impl Read, keep: usize) -> std::io::Result<String> {
    let mut kept = Vec::new();
    let mut chunk = [0; 16 * 1024];
    loop {
        let read = reader.read(&mut chunk)?;
        if read == 0 {
            break;
        }
        kept.extend_from_slice(&chunk[..read]);
        if kept.len() > keep * 2 {
            kept.drain(..kept.len() - keep);
        }
    }
    let from = kept.len().saturating_sub(keep);
    Ok(String::from_utf8_lossy(&kept[from..]).into_owned())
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

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    use super::*;

    fn message(result: Result<Reply>) -> String {
        match result {
            Err(WarrenError::Network(message)) => message,
            Err(other) => panic!("expected a network error, got {other}"),
            Ok(reply) => panic!("expected a network error, got status {}", reply.status),
        }
    }

    // `cargo test real_github -- --ignored` before a release. The other tests never leave the PC.
    #[test]
    #[ignore = "reaches the real GitHub"]
    fn real_github_answers_over_https() {
        let reply = Http::new().get_if_changed("https://api.github.com/meta", "", None);
        // No token is given, so any answer from GitHub proves the connection and certificates.
        let status = reply.expect("could not reach GitHub").status;
        assert!(matches!(status, 200 | 401 | 403), "{status}");
    }

    #[test]
    fn keeps_only_the_end_of_a_long_answer() {
        let long = "a".repeat(100_000) + "the end";
        assert_eq!(tail(long.as_bytes(), 7).unwrap(), "the end");
        assert_eq!(tail(&b"short"[..], 100).unwrap(), "short");
    }

    // Real GitHub is https. Setting up the secure connection is what has to work here, so the
    // other end only needs to hang up on it.
    #[test]
    fn an_https_address_is_answered_with_an_error_not_a_crash() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                drop(stream);
            }
        });

        let said =
            message(Http::new().get(&format!("https://127.0.0.1:{port}/user"), "gho_secret"));

        assert!(said.starts_with("Could not reach GitHub."), "{said}");
    }

    #[test]
    fn a_closed_port_says_it_could_not_reach_github() {
        // Bind and drop, so the port is known to be free and nothing listens on it.
        let port = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();

        let said = message(Http::new().get(&format!("http://127.0.0.1:{port}/user"), "gho_secret"));

        assert!(said.starts_with("Could not reach GitHub."), "{said}");
        assert!(!said.contains("gho_secret"), "{said}");
    }

    #[test]
    fn a_server_that_never_answers_ends_within_the_timeout() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        thread::spawn(move || {
            // Takes the request and then says nothing.
            for stream in listener.incoming().flatten() {
                let mut stream = stream;
                let _ = stream.read(&mut [0; 1024]);
                thread::sleep(Duration::from_secs(3));
            }
        });
        let started = std::time::Instant::now();

        let http = Http::with_timeout(Duration::from_millis(400));
        let said = message(http.get(&format!("http://127.0.0.1:{port}/user"), "gho_secret"));

        assert!(started.elapsed() < Duration::from_secs(2));
        assert!(said.contains("did not answer in time"), "{said}");
    }

    #[test]
    fn an_answer_that_is_not_json_is_reported_not_trusted() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let _ = stream.read(&mut [0; 1024]);
                let body = "<html>captive portal</html>";
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK
Content-Type: text/html
Content-Length: {}
Connection: close

{body}",
                    body.len()
                );
            }
        });

        let said = message(Http::new().get(&format!("http://127.0.0.1:{port}/user"), "gho_secret"));

        assert!(said.contains("could not read"), "{said}");
        assert!(!said.contains("captive"), "{said}");
    }
}
