//! Everything that is specific to Windows lives here.

use std::env;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const GIT_DOWNLOAD_URL: &str = "https://git-scm.com/download/win";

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

    let mut found: Vec<String> = Vec::new();
    for path in candidates.iter().filter(|path| path.is_dir()) {
        let Ok(path) = canonical(path) else { continue };
        if !found.iter().any(|other| other.eq_ignore_ascii_case(&path)) {
            found.push(path);
        }
    }
    found
}

pub fn open_git_download() -> std::io::Result<()> {
    Command::new("explorer").arg(GIT_DOWNLOAD_URL).spawn()?;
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
    fn matches_whole_path_segments_only() {
        assert!(is_within(r"D:\Code\app", r"d:\code"));
        assert!(is_within(r"D:\Code", r"D:\Code"));
        assert!(is_within(r"D:\Code", r"D:\"));
        assert!(!is_within(r"D:\Codex\app", r"D:\Code"));
    }
}
