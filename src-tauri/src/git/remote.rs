//! Parsing of `git remote -v` and remote URLs.

use crate::model::Remote;

/// One entry per remote, taken from its fetch line.
pub fn parse_list(output: &str) -> Vec<Remote> {
    output
        .lines()
        .filter_map(|line| {
            let (name, rest) = line.split_once('\t')?;
            let end = rest.rfind(" (fetch)")?;
            Some(parse_url(name, &rest[..end]))
        })
        .collect()
}

/// Splits off the remote Warren shows: `origin`, or else the first one.
pub fn pick(mut remotes: Vec<Remote>) -> (Option<Remote>, Vec<Remote>) {
    if remotes.is_empty() {
        return (None, remotes);
    }
    let index = remotes
        .iter()
        .position(|remote| remote.name == "origin")
        .unwrap_or(0);
    let main = remotes.remove(index);
    (Some(main), remotes)
}

pub fn parse_url(name: &str, url: &str) -> Remote {
    let (url, host, path) = if let Some((scheme, rest)) = url.split_once("://") {
        if scheme == "file" {
            (url.to_string(), String::new(), rest.to_string())
        } else {
            let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
            let (user, address) = match authority.rsplit_once('@') {
                Some((user, address)) => (Some(user), address),
                None => (None, authority),
            };
            // Tokens and passwords must never reach the cache or the screen.
            let user = user
                .filter(|_| !scheme.starts_with("http"))
                .map(|user| format!("{}@", user.split(':').next().unwrap_or(user)))
                .unwrap_or_default();
            let host = address.split(':').next().unwrap_or(address);
            (
                format!("{scheme}://{user}{address}/{path}"),
                host.to_string(),
                path.to_string(),
            )
        }
    } else if let Some((host, path)) = split_scp(url) {
        (url.to_string(), host.to_string(), path.to_string())
    } else {
        (url.to_string(), String::new(), url.replace('\\', "/"))
    };

    let mut segments: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    let last = segments.pop().unwrap_or_default();
    let repo = last.strip_suffix(".git").unwrap_or(last).to_string();
    // A folder on disk has no owner.
    let owner = if host.is_empty() {
        String::new()
    } else {
        segments.join("/")
    };

    Remote {
        name: name.to_string(),
        url,
        host,
        owner,
        repo,
    }
}

/// `[user@]host:path`. The host may be an SSH alias and is kept as written.
fn split_scp(url: &str) -> Option<(&str, &str)> {
    let (address, path) = url.split_once(':')?;
    let host = address.rsplit('@').next()?;
    // A single letter before the colon is a drive, not a host.
    let looks_like_host = host.len() > 1 && !address.contains(['/', '\\']);
    looks_like_host.then_some((host, path))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(url: &str) -> (String, String, String) {
        let remote = parse_url("origin", url);
        (remote.host, remote.owner, remote.repo)
    }

    fn expect(url: &str, host: &str, owner: &str, repo: &str) {
        assert_eq!(
            parts(url),
            (host.into(), owner.into(), repo.into()),
            "{url}"
        );
    }

    #[test]
    fn hosted_urls() {
        expect(
            "https://github.com/octo/ledger.git",
            "github.com",
            "octo",
            "ledger",
        );
        expect(
            "https://github.com/octo/ledger",
            "github.com",
            "octo",
            "ledger",
        );
        expect(
            "git@github.com:octo/ledger.git",
            "github.com",
            "octo",
            "ledger",
        );
        expect(
            "ssh://git@example.com:2222/octo/ledger.git",
            "example.com",
            "octo",
            "ledger",
        );
        expect(
            "https://gitlab.com/group/sub/tool.git/",
            "gitlab.com",
            "group/sub",
            "tool",
        );
    }

    #[test]
    fn ssh_alias_is_shown_as_written() {
        expect("git@github-work:org/repo.git", "github-work", "org", "repo");
        expect("work:org/repo", "work", "org", "repo");
    }

    #[test]
    fn folders_on_disk_have_no_host() {
        expect(r"D:\backups\ledger.git", "", "", "ledger");
        expect("../origin.git", "", "", "origin");
        expect("file:///C:/mirrors/tool.git", "", "", "tool");
    }

    #[test]
    fn credentials_are_removed() {
        let https = parse_url("origin", "https://user:token123@github.com/octo/ledger.git");
        assert_eq!(https.url, "https://github.com/octo/ledger.git");
        let ssh = parse_url("origin", "ssh://git:secret@example.com/octo/ledger.git");
        assert_eq!(ssh.url, "ssh://git@example.com/octo/ledger.git");
    }

    #[test]
    fn reads_fetch_lines() {
        let remotes = parse_list(include_str!("../../fixtures/remote_verbose.txt"));
        assert_eq!(remotes.len(), 1);
        assert_eq!(remotes[0].url, "../origin.git");

        let partial =
            "up\thttps://github.com/a/b (fetch) [blob:none]\nup\thttps://github.com/a/b (push)";
        assert_eq!(parse_list(partial).len(), 1);
    }

    #[test]
    fn origin_wins_over_other_remotes() {
        let list = vec![
            parse_url("fork", "git@github.com:me/x.git"),
            parse_url("origin", "git@github.com:them/x.git"),
        ];
        let (main, others) = pick(list);
        assert_eq!(main.unwrap().name, "origin");
        assert_eq!(others[0].name, "fork");
    }
}
