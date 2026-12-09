//! Which signed-in account speaks for a repo. Pure rules, no network and no secrets.
//!
//! In order: what the person chose for the repo (an account, or git's own), then an SSH alias
//! mapped in Settings, then the account whose login is the remote's owner. Anything else is
//! left to git's own sign-in.

use std::collections::HashMap;

use crate::model::{Account, How, Remote};

/// Stored for a repo the person handed back to git's own sign-in.
pub const OWN: &str = "own";

pub struct Found<'a> {
    pub account: &'a Account,
    pub how: How,
}

/// Remotes are parsed without their port, so an account's host is compared the same way.
pub fn without_port(host: &str) -> &str {
    host.split(':').next().unwrap_or(host)
}

/// Whether the remote's address is a name mapped to an account instead of a real host.
pub fn is_alias(remote: &Remote, aliases: &HashMap<String, String>) -> bool {
    aliases.contains_key(&remote.host.to_lowercase())
}

/// The account for this remote, and how it was found. `choice` is what is stored for the repo.
pub fn resolve<'a>(
    remote: &Remote,
    choice: Option<&str>,
    accounts: &'a [Account],
    aliases: &HashMap<String, String>,
    api_host: &str,
) -> Option<Found<'a>> {
    if remote.host.is_empty() || choice == Some(OWN) {
        return None;
    }
    let alias = aliases
        .get(&remote.host.to_lowercase())
        .and_then(|id| accounts.iter().find(|account| &account.id == id));
    // An alias stands for the configured host, so any account on it can speak for the remote.
    let reaches = |account: &Account| {
        let host = without_port(&account.host);
        host == remote.host || (alias.is_some() && host == without_port(api_host))
    };

    let chosen = choice
        .and_then(|id| accounts.iter().find(|account| account.id == id))
        .filter(|account| reaches(account));
    if let Some(account) = chosen {
        return Some(Found {
            account,
            how: How::Chosen,
        });
    }
    if let Some(account) = alias {
        return Some(Found {
            account,
            how: How::Alias,
        });
    }
    // Someone else's repo, or an organisation's, has no owner to match and stays with git.
    accounts
        .iter()
        .find(|account| reaches(account) && account.login.eq_ignore_ascii_case(&remote.owner))
        .map(|account| Found {
            account,
            how: How::Owner,
        })
}

/// Aliases are host names as `ssh` reads them from its config.
pub fn valid_alias(alias: &str) -> bool {
    !alias.is_empty()
        && alias.len() <= 253
        && alias
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

#[cfg(test)]
mod tests;
