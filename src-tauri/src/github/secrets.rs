//! Tokens live in Windows Credential Manager and nowhere else.

use std::env;

use keyring::Entry;

use crate::error::{Result, WarrenError};

const SERVICE: &str = "Warren GitHub";

pub struct Vault {
    service: String,
}

impl Vault {
    /// `WARREN_SECRET_SERVICE` gives a test run a name of its own, apart from the real tokens.
    pub fn new() -> Self {
        let service = env::var("WARREN_SECRET_SERVICE").unwrap_or_else(|_| SERVICE.into());
        Self { service }
    }

    #[cfg(test)]
    pub fn named(service: &str) -> Self {
        Self {
            service: service.into(),
        }
    }

    fn entry(&self, account: &str) -> Result<Entry> {
        Entry::new(&self.service, account).map_err(refused)
    }

    pub fn save(&self, account: &str, token: &str) -> Result<()> {
        self.entry(account)?.set_password(token).map_err(refused)
    }

    // Read by the git network commands in the next phase.
    #[allow(dead_code)]
    pub fn load(&self, account: &str) -> Result<Option<String>> {
        match self.entry(account)?.get_password() {
            Ok(token) => Ok(Some(token)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(refused(error)),
        }
    }

    /// Forgetting a token that is not there is fine.
    pub fn delete(&self, account: &str) -> Result<()> {
        match self.entry(account)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(refused(error)),
        }
    }
}

fn refused(error: keyring::Error) -> WarrenError {
    WarrenError::Invalid(format!("Windows would not keep the sign-in safe. {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_replaces_and_forgets_a_token() {
        // A service of its own: the real tokens are never touched.
        let vault = Vault::named(&format!("WarrenTest-{}", std::process::id()));
        assert_eq!(vault.load("github.com/amy").unwrap(), None);
        vault.save("github.com/amy", "first").unwrap();
        vault.save("github.com/amy", "second").unwrap();
        assert_eq!(
            vault.load("github.com/amy").unwrap().as_deref(),
            Some("second")
        );
        vault.delete("github.com/amy").unwrap();
        assert_eq!(vault.load("github.com/amy").unwrap(), None);
        // Removing what is not there is fine.
        vault.delete("github.com/amy").unwrap();
    }
}
