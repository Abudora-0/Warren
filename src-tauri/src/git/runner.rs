use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use super::redact;
use crate::error::{Result, WarrenError};
use crate::model::GitInfo;
use crate::platform;

pub const TIMEOUT: Duration = Duration::from_secs(30);
const MINIMUM_VERSION: (u32, u32) = (2, 30);

/// One command that reaches a remote.
pub struct RemoteCall<'a> {
    pub repo: &'a Path,
    /// Extra `-c name=value` settings, placed before the command.
    pub config: &'a [String],
    pub args: &'a [&'a str],
    pub env: &'a [(String, String)],
    pub input: Option<&'a [u8]>,
    pub timeout: Duration,
}

#[derive(Clone, Debug)]
pub struct Git {
    exe: PathBuf,
}

impl Git {
    /// The git to use, checked to be present and recent enough.
    pub fn open(configured: Option<&str>) -> Result<Self> {
        let git = Self {
            exe: locate(configured).ok_or(WarrenError::GitMissing)?,
        };
        let version = git.version()?;
        if !is_supported(&version) {
            return Err(WarrenError::GitTooOld(version));
        }
        Ok(git)
    }

    fn version(&self) -> Result<String> {
        let output = execute(self.command().arg("--version"), None, false, TIMEOUT, None)?;
        let text = String::from_utf8_lossy(&output);
        text.trim()
            .strip_prefix("git version ")
            .map(String::from)
            .ok_or_else(|| WarrenError::Invalid("That file does not look like git.".into()))
    }

    /// Runs `git -C <repo> <args>` and returns stdout.
    pub fn run(&self, repo: &Path, args: &[&str], timeout: Duration) -> Result<Vec<u8>> {
        execute(&mut self.at(repo, args), None, false, timeout, None)
    }

    /// Like `run`, with `input` written to git's stdin.
    pub fn run_with_input(
        &self,
        repo: &Path,
        args: &[&str],
        input: &[u8],
        timeout: Duration,
    ) -> Result<Vec<u8>> {
        execute(&mut self.at(repo, args), Some(input), false, timeout, None)
    }

    /// Like `run_with_input`, with extra environment variables.
    pub fn run_with_env(
        &self,
        repo: &Path,
        args: &[&str],
        input: &[u8],
        env: &[(&str, &str)],
        timeout: Duration,
    ) -> Result<Vec<u8>> {
        let mut command = self.at(repo, args);
        command.envs(env.iter().copied());
        execute(&mut command, Some(input), false, timeout, None)
    }

    /// For commands that talk to a remote. They can be stopped, take extra `-c` settings,
    /// and are never allowed to ask a person anything or open a window.
    pub fn run_remote(&self, call: &RemoteCall, cancel: &AtomicBool) -> Result<Vec<u8>> {
        let mut config = vec!["core.askPass=".to_string()];
        config.extend_from_slice(call.config);
        let args: Vec<&str> = call.args.to_vec();
        let mut command = self.at_configured(call.repo, &config, &args);
        command.envs(
            call.env
                .iter()
                .map(|(name, value)| (name.as_str(), value.as_str())),
        );
        command
            .env_remove("GIT_ASKPASS")
            .env_remove("SSH_ASKPASS")
            .env("GCM_INTERACTIVE", "never");
        silence_tracing(&mut command);
        execute(&mut command, call.input, false, call.timeout, Some(cancel))
    }

    /// For commands such as `config --get`, where exit code 1 is an answer.
    pub fn query(&self, repo: &Path, args: &[&str]) -> Result<Vec<u8>> {
        execute(&mut self.at(repo, args), None, true, TIMEOUT, None)
    }

    fn at(&self, repo: &Path, args: &[&str]) -> Command {
        self.at_configured(repo, &[], args)
    }

    fn at_configured(&self, repo: &Path, config: &[String], args: &[&str]) -> Command {
        let mut command = self.command();
        // A repo's own config must not be able to launch programs just by being scanned.
        command.args(["-c", "core.fsmonitor=false", "-c", "core.quotepath=false"]);
        // Without this git skips deep files, and a changed repo looks clean.
        command.args(["-c", "core.longpaths=true"]);
        for setting in config {
            command.arg("-c").arg(setting);
        }
        command.arg("-C").arg(repo).args(args);
        command
    }

    fn command(&self) -> Command {
        let mut command = Command::new(&self.exe);
        command
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("LC_ALL", "C")
            // Background reads must not take index.lock away from the user.
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE");
        platform::hide_console(&mut command);
        command
    }
}

/// Git's tracing switches can write request headers to a file or to the error text, and
/// those headers carry the sign-in. A person's own shell may have them set.
const TRACING: [&str; 7] = [
    "GIT_TRACE",
    "GIT_TRACE_CURL",
    "GIT_TRACE_CURL_NO_DATA",
    "GIT_TRACE_PACKET",
    "GIT_TRACE_SETUP",
    "GIT_TRACE2",
    "GIT_CURL_VERBOSE",
];

fn silence_tracing(command: &mut Command) {
    for name in TRACING {
        command.env_remove(name);
    }
}

fn locate(configured: Option<&str>) -> Option<PathBuf> {
    if let Some(path) = configured.filter(|path| !path.trim().is_empty()) {
        return Some(PathBuf::from(path)).filter(|path| path.is_file());
    }
    which::which("git").ok().or_else(|| {
        platform::git_fallbacks()
            .into_iter()
            .find(|path| path.is_file())
    })
}

/// Describes the git Warren would use, including why it cannot be used.
pub fn detect(configured: Option<&str>) -> GitInfo {
    let path = locate(configured);
    let shown = path
        .as_ref()
        .map(|path| path.to_string_lossy().into_owned())
        .or_else(|| configured.map(String::from));

    let version = path.map(|exe| Git { exe }.version());
    let (version, problem) = match version {
        None => (None, Some(WarrenError::GitMissing.to_string())),
        Some(Err(error)) => (None, Some(error.to_string())),
        Some(Ok(version)) if !is_supported(&version) => {
            let problem = WarrenError::GitTooOld(version.clone()).to_string();
            (Some(version), Some(problem))
        }
        Some(Ok(version)) => (Some(version), None),
    };

    GitInfo {
        path: shown,
        version,
        problem,
    }
}

fn is_supported(version: &str) -> bool {
    let mut parts = version.split('.').map(|part| part.parse::<u32>().ok());
    match (parts.next().flatten(), parts.next().flatten()) {
        (Some(major), Some(minor)) => (major, minor) >= MINIMUM_VERSION,
        _ => false,
    }
}

fn execute(
    command: &mut Command,
    input: Option<&[u8]>,
    allow_one: bool,
    timeout: Duration,
    cancel: Option<&AtomicBool>,
) -> Result<Vec<u8>> {
    let stdin = match input {
        Some(_) => Stdio::piped(),
        None => Stdio::null(),
    };
    let mut child = command
        .stdin(stdin)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    if let (Some(input), Some(mut pipe)) = (input, child.stdin.take()) {
        let input = input.to_vec();
        thread::spawn(move || {
            // Git may exit without reading everything; its exit code reports that.
            let _ = pipe.write_all(&input);
        });
    }
    // Pipes are drained on their own threads so a chatty command cannot block.
    let stdout = drain(child.stdout.take());
    let stderr = drain(child.stderr.take());

    let deadline = Instant::now() + timeout;
    let mut pause = Duration::from_millis(1);
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(WarrenError::Cancelled);
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(WarrenError::Timeout);
        }
        thread::sleep(pause);
        pause = (pause * 2).min(Duration::from_millis(20));
    };

    let read = |pipe: Receiver<Vec<u8>>| {
        pipe.recv_timeout(Duration::from_secs(5))
            .map_err(|_| WarrenError::Timeout)
    };
    if status.success() || (allow_one && status.code() == Some(1)) {
        read(stdout)
    } else {
        let message = String::from_utf8_lossy(&read(stderr)?).trim().to_string();
        // Whatever git printed may hold a login or token, so it is cleaned at the source.
        Err(WarrenError::Git(if message.is_empty() {
            format!("Git failed ({status}).")
        } else {
            redact::scrub(&message)
        }))
    }
}

fn drain(pipe: Option<impl Read + Send + 'static>) -> Receiver<Vec<u8>> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut buffer = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut buffer);
        }
        let _ = sender.send(buffer);
    });
    receiver
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_calls_drop_git_tracing_from_the_environment() {
        let mut command = Command::new("git");
        silence_tracing(&mut command);
        let removed: Vec<_> = command
            .get_envs()
            .filter(|(_, value)| value.is_none())
            .map(|(name, _)| name.to_string_lossy().into_owned())
            .collect();
        for name in TRACING {
            assert!(removed.iter().any(|item| item == name), "{name}");
        }
    }

    #[test]
    fn requires_git_2_30() {
        assert!(is_supported("2.30.0"));
        assert!(is_supported("2.52.0.windows.1"));
        assert!(is_supported("3.0.0"));
        assert!(!is_supported("2.29.9"));
        assert!(!is_supported("garbage"));
    }

    #[test]
    fn reports_a_missing_configured_git() {
        let info = detect(Some(r"C:\nowhere\git.exe"));
        assert_eq!(info.path.as_deref(), Some(r"C:\nowhere\git.exe"));
        assert!(info.version.is_none());
        assert!(info.problem.is_some());
    }

    #[test]
    fn reads_the_installed_version() {
        let info = detect(None);
        assert_eq!(info.problem, None);
        assert!(info.version.is_some());
    }
}
