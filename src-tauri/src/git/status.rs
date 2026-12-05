//! Parser for `git status --porcelain=v2 --branch -z`.

use crate::model::DirtyCounts;

pub const ARGS: [&str; 5] = [
    "status",
    "--porcelain=v2",
    "--branch",
    "-z",
    "--untracked-files=normal",
];

#[derive(Debug, Default, PartialEq)]
pub struct Status {
    pub head_sha: Option<String>,
    pub branch: Option<String>,
    pub detached: bool,
    pub upstream: Option<String>,
    pub ahead: Option<u32>,
    pub behind: Option<u32>,
    pub dirty: DirtyCounts,
}

pub fn parse(output: &[u8]) -> Status {
    let mut status = Status::default();
    let mut records = output.split(|byte| *byte == 0);

    while let Some(record) = records.next() {
        let record = String::from_utf8_lossy(record);
        let Some((kind, rest)) = record.split_once(' ') else {
            continue;
        };
        match kind {
            "#" => parse_header(rest, &mut status),
            "1" | "2" => {
                count_change(rest, &mut status.dirty);
                // A rename carries the old path in a record of its own.
                if kind == "2" {
                    records.next();
                }
            }
            "u" => {
                status.dirty.conflicted += 1;
                status.dirty.files += 1;
            }
            "?" => {
                status.dirty.untracked += 1;
                status.dirty.files += 1;
            }
            _ => {}
        }
    }
    status
}

fn parse_header(header: &str, status: &mut Status) {
    let Some((key, value)) = header.split_once(' ') else {
        return;
    };
    match key {
        "branch.oid" if value != "(initial)" => status.head_sha = Some(value.into()),
        "branch.head" if value == "(detached)" => status.detached = true,
        "branch.head" => status.branch = Some(value.into()),
        "branch.upstream" => status.upstream = Some(value.into()),
        // Missing when the upstream branch no longer exists.
        "branch.ab" => {
            let mut counts = value
                .split(' ')
                .map(|part| part.get(1..).and_then(|n| n.parse().ok()));
            status.ahead = counts.next().flatten();
            status.behind = counts.next().flatten();
        }
        _ => {}
    }
}

/// `entry` starts with the two status letters: index first, working tree second.
fn count_change(entry: &str, dirty: &mut DirtyCounts) {
    let mut letters = entry.chars();
    if letters.next().is_some_and(|index| index != '.') {
        dirty.staged += 1;
    }
    if letters.next().is_some_and(|tree| tree != '.') {
        dirty.unstaged += 1;
    }
    dirty.files += 1;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixed_changes_with_rename_and_awkward_names() {
        let status = parse(include_bytes!("../../fixtures/status_mixed.bin"));
        assert_eq!(status.branch.as_deref(), Some("main"));
        assert_eq!(status.upstream.as_deref(), Some("origin/main"));
        assert_eq!((status.ahead, status.behind), (Some(1), Some(0)));
        assert_eq!(
            status.dirty,
            DirtyCounts {
                staged: 2,
                unstaged: 2,
                untracked: 1,
                conflicted: 0,
                files: 4,
            }
        );
    }

    #[test]
    fn repo_without_commits() {
        let status = parse(include_bytes!("../../fixtures/status_unborn.bin"));
        assert_eq!(status.head_sha, None);
        assert_eq!(status.branch.as_deref(), Some("main"));
        assert_eq!(status.ahead, None);
        assert_eq!(status.dirty.untracked, 1);
    }

    #[test]
    fn detached_head() {
        let status = parse(include_bytes!("../../fixtures/status_detached.bin"));
        assert!(status.detached);
        assert_eq!(status.branch, None);
        assert!(status.head_sha.is_some());
    }

    #[test]
    fn merge_conflict() {
        let status = parse(include_bytes!("../../fixtures/status_conflict.bin"));
        assert_eq!(status.dirty.conflicted, 1);
        assert_eq!(status.dirty.files, 1);
    }

    #[test]
    fn behind_upstream() {
        let status = parse(b"# branch.ab +0 -12\0");
        assert_eq!((status.ahead, status.behind), (Some(0), Some(12)));
    }

    #[test]
    fn rename_source_is_not_read_as_an_entry() {
        let status = parse(b"2 R. N... 1 1 1 a a R100 new\0? looks-untracked\0");
        assert_eq!(status.dirty.files, 1);
        assert_eq!(status.dirty.untracked, 0);
    }
}
