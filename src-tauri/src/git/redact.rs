//! Takes anything that could be a secret out of text before a person can see it.

/// Logins in URLs and GitHub tokens, wherever they appear.
pub fn scrub(text: &str) -> String {
    tokens(&logins(text))
}

/// Turns `https://name:secret@host/path` into `https://host/path`.
pub fn logins(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("://") {
        let (head, tail) = rest.split_at(at + 3);
        out.push_str(head);
        let end = tail
            .find(|c: char| c == '/' || c.is_whitespace())
            .unwrap_or(tail.len());
        let authority = &tail[..end];
        out.push_str(
            authority
                .rsplit_once('@')
                .map_or(authority, |(_, host)| host),
        );
        rest = &tail[end..];
    }
    out.push_str(rest);
    out
}

/// GitHub tokens have a known shape: a prefix and a long run of letters and digits.
const PREFIXES: [&str; 6] = ["github_pat_", "ghp_", "gho_", "ghu_", "ghs_", "ghr_"];
const LONGEST_SHORT: usize = 20;

pub fn tokens(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    'scan: while !rest.is_empty() {
        // A token inside a longer word is not one, so only look at word starts.
        let at_start = out
            .chars()
            .last()
            .is_none_or(|last| !(last.is_ascii_alphanumeric() || last == '_'));
        if at_start {
            for prefix in PREFIXES {
                let Some(after) = rest.strip_prefix(prefix) else {
                    continue;
                };
                let run = after
                    .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                    .unwrap_or(after.len());
                if run >= LONGEST_SHORT {
                    out.push_str("***");
                    rest = &after[run..];
                    continue 'scan;
                }
            }
        }
        let mut chars = rest.chars();
        if let Some(next) = chars.next() {
            out.push(next);
        }
        rest = chars.as_str();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drops_the_login_from_a_url() {
        assert_eq!(
            logins("fatal: unable to access 'https://amy:secret@github.com/a/b.git/': no"),
            "fatal: unable to access 'https://github.com/a/b.git/': no"
        );
        assert_eq!(
            logins("see https://github.com/a/b"),
            "see https://github.com/a/b"
        );
    }

    #[test]
    fn masks_every_kind_of_github_token() {
        let body = "x".repeat(36);
        for prefix in PREFIXES {
            let shown = scrub(&format!("remote said {prefix}{body} twice {prefix}{body}."));
            assert_eq!(shown, "remote said *** twice ***.", "{prefix}");
        }
        let fine = format!("github_pat_{}_{}", "A1".repeat(11), "b2".repeat(30));
        assert_eq!(scrub(&fine), "***");
    }

    #[test]
    fn leaves_ordinary_text_alone() {
        for text in [
            "ghp_short",
            "the word ghost_town_of_the_old_west_that_is_long_enough",
            "xghp_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "branch gho",
            "",
            "ünïcödé text with ghp_ in it",
        ] {
            assert_eq!(scrub(text), text);
        }
    }

    #[test]
    fn finds_a_token_inside_a_url_login_and_a_message() {
        let text = "https://amy:ghp_aaaaaaaaaaaaaaaaaaaaaaaaaaaa@github.com/a/b and gho_bbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        assert_eq!(scrub(text), "https://github.com/a/b and ***");
    }
}
