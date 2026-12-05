//! Finding the lines AI tools add to commit messages.

/// Lines of `message` that match a pattern, counted from zero. The subject is never one.
pub fn find(message: &str, patterns: &[String]) -> Vec<usize> {
    message
        .lines()
        .enumerate()
        .skip(1)
        .filter(|(_, line)| patterns.iter().any(|pattern| matches(pattern, line)))
        .map(|(number, _)| number)
        .collect()
}

/// The message without its matching lines, or the blank lines they leave at the end.
pub fn strip(message: &str, patterns: &[String]) -> String {
    let found = find(message, patterns);
    let mut lines: Vec<&str> = message
        .lines()
        .enumerate()
        .filter(|(number, _)| !found.contains(number))
        .map(|(_, line)| line)
        .collect();
    while lines.last().is_some_and(|line| line.trim().is_empty()) {
        lines.pop();
    }
    lines.join("\n")
}

/// Whole-line match ignoring case, where `*` stands for any run of characters.
fn matches(pattern: &str, line: &str) -> bool {
    let pattern = pattern.trim().to_lowercase();
    if pattern.is_empty() {
        return false;
    }
    let line = line.trim().to_lowercase();
    let mut parts = pattern.split('*');
    let first = parts.next().unwrap_or_default();
    let Some(mut rest) = line.strip_prefix(first) else {
        return false;
    };
    let mut parts: Vec<&str> = parts.collect();
    let Some(last) = parts.pop() else {
        return rest.is_empty();
    };
    for part in parts {
        match rest.find(part) {
            Some(at) => rest = &rest[at + part.len()..],
            None => return false,
        }
    }
    rest.ends_with(last)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Settings;

    fn defaults() -> Vec<String> {
        Settings::default().trailer_patterns
    }

    #[test]
    fn matches_whole_lines_with_wildcards() {
        assert!(matches("generated with *", "  Generated with Foo"));
        assert!(matches("*a*b*", "xxaxxbxx"));
        assert!(matches("exact", "EXACT"));
        assert!(!matches("exact", "exactly"));
        assert!(!matches("a*a", "a"));
        assert!(!matches("", ""));
    }

    #[test]
    fn flags_what_ai_tools_add() {
        let message = [
            "Add scanner",
            "",
            "Walks the folders.",
            "",
            "\u{1F916} Generated with [Claude Code](https://claude.com/claude-code)",
            "",
            "Co-Authored-By: Claude <noreply@anthropic.com>",
            "Co-authored-by: Copilot <1+Copilot@users.noreply.github.com>",
            "Claude-Session: https://claude.ai/code/session_1",
        ]
        .join("\n");
        assert_eq!(find(&message, &defaults()), [4, 6, 7, 8]);
        assert_eq!(
            strip(&message, &defaults()),
            "Add scanner\n\nWalks the folders."
        );
    }

    #[test]
    fn leaves_people_alone() {
        let message = "Generated with care\n\nCo-Authored-By: Claude Dupont <claude@example.com>\n\
                       Co-Authored-By: Devin Raider <devin@example.com>\nSigned-off-by: A <a@b.c>";
        assert!(find(message, &defaults()).is_empty());
        assert_eq!(strip(message, &defaults()), message);
    }
}
