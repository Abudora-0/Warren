//! Reads one file's diff and turns the unified format into hunks.

use std::fs;
use std::path::{Component, Path};

use super::log::check_sha;
use super::runner::{Git, TIMEOUT};
use crate::error::{Result, WarrenError};
use crate::model::{Diff, DiffLine, DiffSpec, Hunk, LineKind};

const MAX_LINES: usize = 2000;
const MAX_FILE_BYTES: u64 = 5 * 1024 * 1024;
/// Ignore any diff tools or colours the user or repo has configured.
const PLAIN: [&str; 3] = ["--no-color", "--no-ext-diff", "--no-textconv"];

/// `full` lifts the size limits, for "show anyway".
pub fn read(git: &Git, repo: &Path, spec: &DiffSpec, full: bool) -> Result<Diff> {
    let parent;
    let (mut args, path, old_path): (Vec<&str>, &str, Option<&str>) = match spec {
        DiffSpec::Commit {
            sha,
            path,
            old_path,
        } => {
            check_sha(sha)?;
            let first = format!("{sha}^1");
            let output = git.query(repo, &["rev-parse", "--verify", "--quiet", &first])?;
            parent = String::from_utf8_lossy(&output).trim().to_string();
            let mut args = vec!["diff-tree", "-r", "-M", "-p", "--root", "--no-commit-id"];
            args.extend(Some(parent.as_str()).filter(|parent| !parent.is_empty()));
            args.push(sha);
            (args, path, old_path.as_deref())
        }
        DiffSpec::Staged { path, old_path } => {
            (vec!["diff", "--cached", "-M"], path, old_path.as_deref())
        }
        DiffSpec::Unstaged { path } => (vec!["diff"], path, None),
        DiffSpec::Untracked { path } => (vec!["diff", "--no-index"], path, None),
    };
    check_relative(path)?;
    if let Some(old) = old_path {
        check_relative(old)?;
    }

    let in_working_tree = matches!(spec, DiffSpec::Unstaged { .. } | DiffSpec::Untracked { .. });
    if in_working_tree {
        match fs::metadata(repo.join(path)) {
            // A nested repo is listed as a folder and has no diff of its own.
            Ok(file) if file.is_dir() => return Ok(Diff::default()),
            Ok(file) if file.len() > MAX_FILE_BYTES && !full => {
                return Ok(Diff {
                    too_large: true,
                    ..Diff::default()
                });
            }
            _ => {}
        }
    }

    args.extend(PLAIN);
    let output = if let DiffSpec::Untracked { .. } = spec {
        args.extend(["--", "/dev/null", path]);
        // `--no-index` exits with 1 when the files differ.
        git.query(repo, &args)?
    } else {
        args.insert(0, "--literal-pathspecs");
        args.extend(["--", path]);
        args.extend(old_path);
        git.run(repo, &args, TIMEOUT)?
    };
    let limit = if full { usize::MAX } else { MAX_LINES };
    Ok(parse(&output, limit))
}

/// Paths come from git's own listings; anything pointing outside the repo is refused.
pub fn check_relative(path: &str) -> Result<()> {
    let inside = !path.is_empty()
        && Path::new(path)
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
    if inside {
        Ok(())
    } else {
        Err(WarrenError::Invalid(format!(
            "{path} is not inside the repo."
        )))
    }
}

fn parse(output: &[u8], limit: usize) -> Diff {
    let mut diff = Diff::default();
    let (mut old_no, mut new_no, mut shown) = (0, 0, 0);
    let mut in_hunk = false;

    for line in String::from_utf8_lossy(output).split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if let Some((old, new)) = hunk_start(line) {
            (old_no, new_no) = (old, new);
            in_hunk = true;
            if shown < limit {
                diff.hunks.push(Hunk {
                    header: line.to_string(),
                    lines: Vec::new(),
                });
            }
            continue;
        }
        if line.starts_with("diff ") {
            in_hunk = false;
        }
        if !in_hunk {
            diff.binary |= line.starts_with("Binary files ") || line == "GIT binary patch";
            continue;
        }

        let Some(mark) = line.chars().next() else {
            continue;
        };
        let (kind, old, new) = match mark {
            '+' => (LineKind::Add, None, Some(new_no)),
            '-' => (LineKind::Del, Some(old_no), None),
            ' ' => (LineKind::Ctx, Some(old_no), Some(new_no)),
            // "\ No newline at end of file"
            _ => continue,
        };
        old_no += u32::from(old.is_some());
        new_no += u32::from(new.is_some());
        if shown >= limit {
            diff.hidden_lines += 1;
            continue;
        }
        if let Some(hunk) = diff.hunks.last_mut() {
            hunk.lines.push(DiffLine {
                kind,
                old_no: old,
                new_no: new,
                text: line[1..].to_string(),
            });
            shown += 1;
        }
    }
    diff
}

/// The first old and new line numbers of `@@ -12,3 +12,6 @@`.
fn hunk_start(line: &str) -> Option<(u32, u32)> {
    let ranges = line.strip_prefix("@@ -")?;
    let (old, rest) = ranges.split_once(" +")?;
    let (new, _) = rest.split_once(" @@")?;
    let start = |range: &str| range.split(',').next()?.parse().ok();
    Some((start(old)?, start(new)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{git, Sandbox};

    fn texts(diff: &Diff) -> Vec<(LineKind, &str)> {
        diff.hunks
            .iter()
            .flat_map(|hunk| &hunk.lines)
            .map(|line| (line.kind, line.text.as_str()))
            .collect()
    }

    #[test]
    fn numbers_lines_across_hunks() {
        let diff = parse(
            b"diff --git a/f b/f\n--- a/f\n+++ b/f\n@@ -1,2 +1,2 @@ fn x\n a\n---b\n+++c\r\n@@ -10 +10,0 @@\n-z\n\\ No newline at end of file\n",
            100,
        );
        assert_eq!(diff.hunks.len(), 2);
        assert_eq!(
            texts(&diff),
            [
                (LineKind::Ctx, "a"),
                (LineKind::Del, "--b"),
                (LineKind::Add, "++c"),
                (LineKind::Del, "z")
            ]
        );
        assert_eq!(diff.hunks[1].lines[0].old_no, Some(10));
        assert_eq!(diff.hunks[0].lines[2].new_no, Some(2));
    }

    #[test]
    fn counts_the_lines_it_hides() {
        let diff = parse(b"@@ -0,0 +1,3 @@\n+a\n+b\n+c\n", 2);
        assert_eq!(texts(&diff).len(), 2);
        assert_eq!(diff.hidden_lines, 1);
    }

    #[test]
    fn spots_binary_files() {
        assert!(parse(b"diff --git a/x b/x\nBinary files a/x and b/x differ\n", 10).binary);
        assert!(!parse(b"@@ -1 +1 @@\n+Binary files differ\n", 10).binary);
    }

    #[test]
    fn refuses_paths_outside_the_repo() {
        assert!(check_relative("src/a b.rs").is_ok());
        for path in [
            "",
            "..\\secret",
            "src/../../x",
            r"C:\Windows\win.ini",
            "/etc",
        ] {
            assert!(check_relative(path).is_err(), "{path}");
        }
    }

    #[test]
    fn reads_each_kind_of_diff() {
        let sandbox = Sandbox::new();
        let path = sandbox.repo("app");
        let repo = Path::new(&path);
        let runner = Git::open(None).unwrap();
        let name = "notes [1] ü.txt";
        sandbox.write(&path, name, "one\n");

        let untracked = DiffSpec::Untracked { path: name.into() };
        let diff = read(&runner, repo, &untracked, false).unwrap();
        assert_eq!(texts(&diff), [(LineKind::Add, "one")]);

        git(&path, &["add", "."]);
        let staged = DiffSpec::Staged {
            path: name.into(),
            old_path: None,
        };
        let diff = read(&runner, repo, &staged, false).unwrap();
        assert_eq!(texts(&diff), [(LineKind::Add, "one")]);

        git(&path, &["commit", "-qm", "first"]);
        sandbox.write(&path, name, "two\n");
        let unstaged = DiffSpec::Unstaged { path: name.into() };
        let diff = read(&runner, repo, &unstaged, false).unwrap();
        assert_eq!(
            texts(&diff),
            [(LineKind::Del, "one"), (LineKind::Add, "two")]
        );

        let head = super::super::log::history(&runner, repo, 0, 1).unwrap();
        let committed = DiffSpec::Commit {
            sha: head.commits[0].sha.clone(),
            path: name.into(),
            old_path: None,
        };
        let diff = read(&runner, repo, &committed, false).unwrap();
        assert_eq!(texts(&diff), [(LineKind::Add, "one")]);

        sandbox.write(&path, "blob.bin", "\0\u{1}\u{2}");
        let blob = DiffSpec::Untracked {
            path: "blob.bin".into(),
        };
        assert!(read(&runner, repo, &blob, false).unwrap().binary);
    }
}
