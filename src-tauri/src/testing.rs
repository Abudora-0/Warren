//! Throwaway repos for tests, always under the system temp folder.

use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::{env, fs, process, thread};

use crate::platform;

pub struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    pub fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = env::temp_dir().join(format!("warren-test-{}-{number}", process::id()));
        fs::create_dir_all(&root).unwrap();
        let root = PathBuf::from(platform::canonical(&root).unwrap());
        Self { root }
    }

    pub fn root(&self) -> String {
        self.root.to_string_lossy().into_owned()
    }

    /// Created and canonicalised, the same form real roots are saved in.
    pub fn folder(&self, relative: &str) -> String {
        let path = self.root.join(relative);
        fs::create_dir_all(&path).unwrap();
        platform::canonical(&path).unwrap()
    }

    pub fn repo(&self, relative: &str) -> String {
        let path = self.folder(relative);
        git(&path, &["init", "-q", "-b", "main"]);
        // Keep tests independent of the machine's own git identity and signing.
        git(&path, &["config", "user.name", "Test"]);
        git(&path, &["config", "user.email", "test@example.com"]);
        git(&path, &["config", "commit.gpgsign", "false"]);
        path
    }

    pub fn bare(&self, relative: &str) -> String {
        let path = self.folder(relative);
        git(&path, &["init", "-q", "--bare", "-b", "main"]);
        path
    }

    pub fn write(&self, folder: &str, name: &str, contents: &str) {
        fs::write(Path::new(folder).join(name), contents).unwrap();
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        // Git marks object files read-only, which blocks deletion on Windows.
        clear_readonly(&self.root);
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[allow(clippy::permissions_set_readonly_false)]
fn clear_readonly(path: &Path) {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return;
    };
    if metadata.is_dir() {
        for entry in fs::read_dir(path).into_iter().flatten().flatten() {
            clear_readonly(&entry.path());
        }
    } else if metadata.permissions().readonly() {
        let mut permissions = metadata.permissions();
        permissions.set_readonly(false);
        let _ = fs::set_permissions(path, permissions);
    }
}

pub fn git(repo: &str, args: &[&str]) {
    let output = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// A stand-in for GitHub on a local port, so tests never reach the real one.
/// Each path answers from its list in order and repeats the last answer.
/// `{url}` in a body becomes the server's own address.
pub struct FakeServer {
    address: SocketAddr,
    seen: Arc<Mutex<Vec<String>>>,
    stop: Arc<AtomicBool>,
}

impl FakeServer {
    pub fn start(routes: &[(&str, &[(u16, &str)])]) -> Self {
        Self::start_with_headers(routes, &[])
    }

    /// Like `start`, with answers that also carry response headers.
    pub fn start_with_headers(
        routes: &[(&str, &[(u16, &str)])],
        headed: &[(&str, &[HeadedAnswer])],
    ) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let base = format!("http://{address}");
        let mut table: HashMap<String, VecDeque<Answer>> = routes
            .iter()
            .map(|(path, answers)| {
                let answers = answers.iter().map(|(status, body)| Answer {
                    status: *status,
                    headers: String::new(),
                    body: body.to_string(),
                });
                (path.to_string(), answers.collect())
            })
            .collect();
        for (path, answers) in headed {
            table.insert(
                path.to_string(),
                answers
                    .iter()
                    .map(|(status, headers, body)| Answer {
                        status: *status,
                        headers: headers
                            .iter()
                            .map(|(name, value)| format!("{name}: {value}\r\n"))
                            .collect(),
                        body: body.to_string(),
                    })
                    .collect(),
            );
        }
        let seen = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));

        let (log, halt) = (seen.clone(), stop.clone());
        thread::spawn(move || {
            for stream in listener.incoming() {
                if halt.load(Ordering::Relaxed) {
                    break;
                }
                let Ok(mut stream) = stream else { continue };
                let request = read_request(&mut stream);
                let path = request.split_whitespace().nth(1).unwrap_or("");
                let path = path.split('?').next().unwrap_or("").to_string();
                log.lock().unwrap().push(request);
                let answer = match table.get_mut(&path) {
                    Some(queue) if queue.len() > 1 => queue.pop_front().unwrap(),
                    Some(queue) => queue.front().cloned().unwrap(),
                    None => Answer {
                        status: 404,
                        headers: String::new(),
                        body: "{}".into(),
                    },
                };
                let body = answer.body.replace("{url}", &base);
                let _ = write!(
                    stream,
                    "HTTP/1.1 {} Answer\r\nContent-Type: application/json\r\n{}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    answer.status,
                    answer.headers,
                    body.len()
                );
            }
        });
        Self {
            address,
            seen,
            stop,
        }
    }

    pub fn url(&self) -> String {
        format!("http://{}", self.address)
    }

    /// Every request received so far, headers and body, in lower case.
    pub fn requests(&self) -> Vec<String> {
        self.seen.lock().unwrap().clone()
    }

    pub fn requests_to(&self, path: &str) -> Vec<String> {
        let line = format!(" {path} ");
        let all = self.requests();
        all.into_iter()
            .filter(|request| {
                request
                    .lines()
                    .next()
                    .is_some_and(|first| first.contains(&line))
            })
            .collect()
    }
}

/// A status, response headers and a body.
pub type HeadedAnswer<'a> = (u16, &'a [(&'a str, &'a str)], &'a str);

#[derive(Clone)]
struct Answer {
    status: u16,
    headers: String,
    body: String,
}

impl Drop for FakeServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // Wakes the thread, which is waiting for a connection.
        let _ = TcpStream::connect(self.address);
    }
}

fn read_request(stream: &mut TcpStream) -> String {
    let mut data = Vec::new();
    let mut chunk = [0u8; 1024];
    let (mut head_end, mut length) = (None, 0);
    while let Ok(count) = stream.read(&mut chunk) {
        if count == 0 {
            break;
        }
        data.extend_from_slice(&chunk[..count]);
        if head_end.is_none() {
            if let Some(at) = data.windows(4).position(|window| window == b"\r\n\r\n") {
                head_end = Some(at + 4);
                let head = String::from_utf8_lossy(&data[..at]).to_lowercase();
                length = head
                    .lines()
                    .find_map(|line| line.strip_prefix("content-length:"))
                    .and_then(|value| value.trim().parse().ok())
                    .unwrap_or(0);
            }
        }
        if head_end.is_some_and(|end| data.len() >= end + length) {
            break;
        }
    }
    String::from_utf8_lossy(&data).to_lowercase()
}
