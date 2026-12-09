//! Everything that is specific to Windows lives here.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, io};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const GIT_DOWNLOAD_URL: &str = "https://git-scm.com/download/win";
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
/// The installer removes the value of this name when Warren is uninstalled.
const RUN_VALUE: &str = "Warren";
/// Passed when Windows starts Warren at sign-in.
pub const HIDDEN_FLAG: &str = "--hidden";

pub fn hide_console(command: &mut Command) {
    command.creation_flags(CREATE_NO_WINDOW);
}

/// `%APPDATA%\Warren`. `WARREN_DATA_DIR` overrides it, so tests can stay isolated.
pub fn data_dir() -> Option<PathBuf> {
    if let Some(dir) = env::var_os("WARREN_DATA_DIR") {
        return Some(dir.into());
    }
    env::var_os("APPDATA").map(|dir| PathBuf::from(dir).join("Warren"))
}

/// Canonical path without the `\\?\` prefix that Windows adds.
pub fn canonical(path: &Path) -> std::io::Result<String> {
    let full = path.canonicalize()?;
    Ok(strip_verbatim(&full.to_string_lossy()))
}

fn strip_verbatim(path: &str) -> String {
    if let Some(share) = path.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{share}")
    } else {
        path.strip_prefix(r"\\?\").unwrap_or(path).to_string()
    }
}

/// Whether `path` is `root` or sits inside it. Windows paths ignore case.
pub fn is_within(path: &str, root: &str) -> bool {
    let path = path.to_lowercase();
    let root = root.trim_end_matches('\\').to_lowercase();
    path.strip_prefix(&root)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('\\'))
}

/// Why a folder is too important to turn into a repo, if it is.
pub fn protected_reason(folder: &Path) -> Option<&'static str> {
    let path = folder.to_string_lossy();
    let variable = |name: &str| env::var(name).ok().filter(|value| !value.is_empty());
    let is = |name: &str| {
        variable(name).is_some_and(|value| value.trim_end_matches('\\').eq_ignore_ascii_case(&path))
    };

    if folder.parent().is_none() {
        Some("A whole drive is too much for one repo. Pick a project folder.")
    } else if variable("USERPROFILE").is_some_and(|home| is_within(&home, &path)) {
        Some("This holds your whole user profile. Pick a project folder inside it.")
    } else if variable("SystemRoot").is_some_and(|windows| is_within(&path, &windows)) {
        Some("This folder is part of Windows.")
    } else if [
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramData",
        "APPDATA",
        "LOCALAPPDATA",
    ]
    .into_iter()
    .any(is)
    {
        Some("Programs keep their own files here. Pick a project folder.")
    } else if folder.components().any(|part| part.as_os_str() == ".git") {
        Some("This is inside git's own folder.")
    } else {
        None
    }
}

/// Usual install locations, for when git is not on PATH.
pub fn git_fallbacks() -> Vec<PathBuf> {
    let installs = [
        ("ProgramFiles", r"Git\cmd\git.exe"),
        ("ProgramFiles(x86)", r"Git\cmd\git.exe"),
        ("LOCALAPPDATA", r"Programs\Git\cmd\git.exe"),
    ];
    installs
        .iter()
        .filter_map(|(variable, tail)| Some(PathBuf::from(env::var_os(variable)?).join(tail)))
        .collect()
}

/// Folders people commonly keep projects in, limited to those that exist.
pub fn suggested_roots() -> Vec<String> {
    // Overridable so the end to end test is never offered the real folders.
    let candidates = match env::var_os("WARREN_SUGGESTED_ROOTS") {
        Some(list) => env::split_paths(&list).collect(),
        None => usual_project_folders(),
    };

    let mut found: Vec<String> = Vec::new();
    for path in candidates.iter().filter(|path| path.is_dir()) {
        let Ok(path) = canonical(path) else { continue };
        if !found.iter().any(|other| other.eq_ignore_ascii_case(&path)) {
            found.push(path);
        }
    }
    found
}

fn usual_project_folders() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(home) = env::var_os("USERPROFILE").map(PathBuf::from) {
        for name in [
            "source",
            "Projects",
            "repos",
            "code",
            "dev",
            r"Documents\GitHub",
        ] {
            candidates.push(home.join(name));
        }
    }
    // Only local-looking drive letters: probing a dead network drive can stall.
    for drive in ["C", "D", "E"] {
        for name in ["Projects", "Code", "dev", "repos"] {
            candidates.push(PathBuf::from(format!(r"{drive}:\{name}")));
        }
    }
    candidates
}

/// Adds or removes Warren among the programs Windows starts at sign-in.
pub fn set_start_with_windows(enabled: bool) -> io::Result<()> {
    // Overridable so tests never touch the real startup list.
    let key = env::var("WARREN_RUN_KEY").unwrap_or_else(|_| RUN_KEY.into());
    set_run_entry(&key, enabled)
}

fn set_run_entry(key: &str, enabled: bool) -> io::Result<()> {
    if enabled {
        let command = format!("\"{}\" {HIDDEN_FLAG}", env::current_exe()?.display());
        reg(&[
            "add", key, "/v", RUN_VALUE, "/t", "REG_SZ", "/d", &command, "/f",
        ])?;
    } else if reg(&["query", key, "/v", RUN_VALUE]).is_ok() {
        reg(&["delete", key, "/v", RUN_VALUE, "/f"])?;
    }
    Ok(())
}

fn reg(args: &[&str]) -> io::Result<String> {
    // The full path, so nothing else called reg.exe can run instead.
    let windows = env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let mut command = Command::new(PathBuf::from(windows).join(r"System32\reg.exe"));
    command.args(args);
    hide_console(&mut command);
    let output = command.output()?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        let reason = String::from_utf8_lossy(&output.stderr);
        Err(io::Error::other(format!(
            "Windows did not change the sign-in programs. {}",
            reason.trim()
        )))
    }
}

pub fn open_git_download() -> std::io::Result<()> {
    open_url(GIT_DOWNLOAD_URL)
}

/// Opens a web address in the default browser. Callers pass only addresses they trust.
pub fn open_url(url: &str) -> std::io::Result<()> {
    Command::new("explorer").arg(url).spawn()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_verbatim_prefixes() {
        assert_eq!(strip_verbatim(r"\\?\D:\Code"), r"D:\Code");
        assert_eq!(strip_verbatim(r"\\?\UNC\nas\work"), r"\\nas\work");
        assert_eq!(strip_verbatim(r"D:\Code"), r"D:\Code");
    }

    #[test]
    fn adds_and_removes_the_sign_in_entry() {
        // A key of its own: the real startup list is never touched.
        let key = format!(r"HKCU\Software\WarrenTest-{}", std::process::id());
        set_run_entry(&key, true).unwrap();
        let entry = reg(&["query", &key, "/v", RUN_VALUE]).unwrap();
        assert!(entry.contains(".exe\" --hidden"), "{entry}");
        set_run_entry(&key, false).unwrap();
        assert!(reg(&["query", &key, "/v", RUN_VALUE]).is_err());
        // Removing what is not there is fine.
        set_run_entry(&key, false).unwrap();
        reg(&["delete", &key, "/f"]).unwrap();
    }

    #[test]
    fn matches_whole_path_segments_only() {
        assert!(is_within(r"D:\Code\app", r"d:\code"));
        assert!(is_within(r"D:\Code", r"D:\Code"));
        assert!(is_within(r"D:\Code", r"D:\"));
        assert!(!is_within(r"D:\Codex\app", r"D:\Code"));
    }
}
