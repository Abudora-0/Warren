//! SQLite cache of watched folders, repos and settings.

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use rusqlite::{params, Connection, OptionalExtension};

use crate::error::{Result, WarrenError};
use crate::model::{Account, Repo, Settings};

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS roots (path TEXT PRIMARY KEY COLLATE NOCASE, added_at INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS repos (id TEXT PRIMARY KEY, data TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS settings (id INTEGER PRIMARY KEY CHECK (id = 0), data TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS accounts (id TEXT PRIMARY KEY, data TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS repo_accounts (repo_id TEXT PRIMARY KEY, account_id TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS ssh_aliases (alias TEXT PRIMARY KEY, account_id TEXT NOT NULL);
";

pub struct Store {
    connection: Mutex<Connection>,
}

impl Store {
    pub fn open(folder: &Path) -> Result<Self> {
        fs::create_dir_all(folder)?;
        let connection = Connection::open(folder.join("warren.db"))?;
        connection.execute_batch(SCHEMA)?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Connection> {
        // A panic elsewhere leaves SQLite itself consistent.
        self.connection
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn roots(&self) -> Result<Vec<String>> {
        let connection = self.lock();
        let mut query = connection.prepare("SELECT path FROM roots ORDER BY added_at, rowid")?;
        let rows = query.query_map([], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn add_root(&self, path: &str) -> Result<()> {
        self.lock().execute(
            "INSERT OR IGNORE INTO roots (path, added_at) VALUES (?1, unixepoch())",
            params![path],
        )?;
        Ok(())
    }

    pub fn remove_root(&self, path: &str) -> Result<()> {
        self.lock()
            .execute("DELETE FROM roots WHERE path = ?1", params![path])?;
        Ok(())
    }

    pub fn repos(&self) -> Result<Vec<Repo>> {
        let connection = self.lock();
        let mut query = connection.prepare("SELECT data FROM repos")?;
        let rows = query.query_map([], |row| row.get::<_, String>(0))?;
        let mut repos: Vec<Repo> = rows
            .collect::<rusqlite::Result<Vec<_>>>()?
            .iter()
            // Rows from an older version are dropped; the next scan restores them.
            .filter_map(|data| serde_json::from_str(data).ok())
            .collect();
        repos.sort_by_cached_key(|repo| (repo.name.to_lowercase(), repo.path.to_lowercase()));
        Ok(repos)
    }

    pub fn repo(&self, id: &str) -> Result<Option<Repo>> {
        let data: Option<String> = self
            .lock()
            .query_row("SELECT data FROM repos WHERE id = ?1", params![id], |row| {
                row.get(0)
            })
            .optional()?;
        Ok(data.and_then(|data| serde_json::from_str(&data).ok()))
    }

    pub fn save_repo(&self, repo: &Repo) -> Result<()> {
        self.lock().execute(
            "INSERT OR REPLACE INTO repos (id, data) VALUES (?1, ?2)",
            params![repo.id, to_json(repo)?],
        )?;
        Ok(())
    }

    pub fn remove_repos(&self, ids: &[&str]) -> Result<()> {
        let mut connection = self.lock();
        let transaction = connection.transaction()?;
        for id in ids {
            transaction.execute("DELETE FROM repos WHERE id = ?1", params![id])?;
            transaction.execute("DELETE FROM repo_accounts WHERE repo_id = ?1", params![id])?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn accounts(&self) -> Result<Vec<Account>> {
        let connection = self.lock();
        let mut query = connection.prepare("SELECT data FROM accounts ORDER BY rowid")?;
        let rows = query.query_map([], |row| row.get::<_, String>(0))?;
        Ok(rows
            .collect::<rusqlite::Result<Vec<_>>>()?
            .iter()
            .filter_map(|data| serde_json::from_str(data).ok())
            .collect())
    }

    pub fn save_account(&self, account: &Account) -> Result<()> {
        // An update keeps the account's place in the list.
        self.lock().execute(
            "INSERT INTO accounts (id, data) VALUES (?1, ?2)
             ON CONFLICT(id) DO UPDATE SET data = excluded.data",
            params![account.id, to_json(account)?],
        )?;
        Ok(())
    }

    pub fn remove_account(&self, id: &str) -> Result<()> {
        let mut connection = self.lock();
        let transaction = connection.transaction()?;
        transaction.execute("DELETE FROM accounts WHERE id = ?1", params![id])?;
        // Repos that used this sign-in go back to git's own.
        transaction.execute(
            "DELETE FROM repo_accounts WHERE account_id = ?1",
            params![id],
        )?;
        transaction.execute("DELETE FROM ssh_aliases WHERE account_id = ?1", params![id])?;
        transaction.commit()?;
        Ok(())
    }

    /// SSH aliases mapped to an account id, by alias in lower case.
    pub fn ssh_aliases(&self) -> Result<HashMap<String, String>> {
        let connection = self.lock();
        let mut query = connection.prepare("SELECT alias, account_id FROM ssh_aliases")?;
        let rows = query.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn set_ssh_alias(&self, alias: &str, account_id: Option<&str>) -> Result<()> {
        let connection = self.lock();
        match account_id {
            Some(account_id) => connection.execute(
                "INSERT OR REPLACE INTO ssh_aliases (alias, account_id) VALUES (?1, ?2)",
                params![alias, account_id],
            )?,
            None => {
                connection.execute("DELETE FROM ssh_aliases WHERE alias = ?1", params![alias])?
            }
        };
        Ok(())
    }

    /// What was chosen for each repo, by repo id: an account id, or `own` for git's own
    /// sign-in. Repos not listed follow the automatic rules.
    pub fn repo_accounts(&self) -> Result<HashMap<String, String>> {
        let connection = self.lock();
        let mut query = connection.prepare("SELECT repo_id, account_id FROM repo_accounts")?;
        let rows = query.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// `None` goes back to the automatic rules.
    pub fn set_repo_account(&self, repo_id: &str, account_id: Option<&str>) -> Result<()> {
        let connection = self.lock();
        match account_id {
            Some(account_id) => connection.execute(
                "INSERT OR REPLACE INTO repo_accounts (repo_id, account_id) VALUES (?1, ?2)",
                params![repo_id, account_id],
            )?,
            None => connection.execute(
                "DELETE FROM repo_accounts WHERE repo_id = ?1",
                params![repo_id],
            )?,
        };
        Ok(())
    }

    pub fn settings(&self) -> Result<Settings> {
        let data: Option<String> = self
            .lock()
            .query_row("SELECT data FROM settings WHERE id = 0", [], |row| {
                row.get(0)
            })
            .optional()?;
        Ok(data
            .and_then(|data| serde_json::from_str(&data).ok())
            .unwrap_or_default())
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<()> {
        self.lock().execute(
            "INSERT OR REPLACE INTO settings (id, data) VALUES (0, ?1)",
            params![to_json(settings)?],
        )?;
        Ok(())
    }
}

fn to_json(value: &impl serde::Serialize) -> Result<String> {
    serde_json::to_string(value).map_err(|error| WarrenError::Invalid(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::inspect::inspect;
    use crate::git::runner::Git;
    use crate::model::BranchName;
    use crate::testing::Sandbox;

    #[test]
    fn survives_a_restart() {
        let sandbox = Sandbox::new();
        let data = sandbox.folder("data");
        let repo = inspect(&Git::open(None).unwrap(), &sandbox.repo("app"));
        {
            let store = Store::open(Path::new(&data)).unwrap();
            store.add_root(r"D:\Code").unwrap();
            store.add_root(r"d:\code").unwrap();
            store.save_repo(&repo).unwrap();
            let settings = Settings {
                default_branch: BranchName::Master,
                ..Settings::default()
            };
            store.save_settings(&settings).unwrap();
        }

        let store = Store::open(Path::new(&data)).unwrap();
        assert_eq!(store.roots().unwrap(), [r"D:\Code"]);
        assert_eq!(store.repos().unwrap(), std::slice::from_ref(&repo));
        assert_eq!(store.settings().unwrap().default_branch, BranchName::Master);

        store.remove_repos(&[&repo.id]).unwrap();
        store.remove_root(r"D:\CODE").unwrap();
        assert!(store.repos().unwrap().is_empty());
        assert!(store.roots().unwrap().is_empty());
    }

    #[test]
    fn keeps_accounts_in_the_order_they_signed_in() {
        let sandbox = Sandbox::new();
        let store = Store::open(Path::new(&sandbox.folder("data"))).unwrap();
        let account = |login: &str| Account {
            id: format!("github.com/{login}"),
            host: "github.com".into(),
            login: login.into(),
            name: None,
            scopes: vec!["repo".into()],
        };
        store.save_account(&account("zed")).unwrap();
        store.save_account(&account("amy")).unwrap();
        let renamed = Account {
            name: Some("Zed Z".into()),
            ..account("zed")
        };
        store.save_account(&renamed).unwrap();

        let logins: Vec<_> = store
            .accounts()
            .unwrap()
            .into_iter()
            .map(|a| a.login)
            .collect();
        assert_eq!(logins, ["zed", "amy"]);
        assert_eq!(store.accounts().unwrap()[0].name.as_deref(), Some("Zed Z"));
        store.remove_account("github.com/zed").unwrap();
        assert_eq!(store.accounts().unwrap().len(), 1);
    }

    #[test]
    fn remembers_which_account_a_repo_uses() {
        let sandbox = Sandbox::new();
        let store = Store::open(Path::new(&sandbox.folder("data"))).unwrap();
        store
            .set_repo_account("repo-a", Some("github.com/amy"))
            .unwrap();
        store
            .set_repo_account("repo-b", Some("github.com/amy"))
            .unwrap();
        store
            .set_repo_account("repo-a", Some("github.com/zed"))
            .unwrap();
        assert_eq!(store.repo_accounts().unwrap()["repo-a"], "github.com/zed");

        store.set_repo_account("repo-a", None).unwrap();
        assert!(!store.repo_accounts().unwrap().contains_key("repo-a"));

        // Signing out sends the repos that used the account back to git's own sign-in.
        store.remove_account("github.com/amy").unwrap();
        assert!(store.repo_accounts().unwrap().is_empty());
    }

    #[test]
    fn remembers_handing_a_repo_to_gits_own_sign_in_and_ssh_aliases() {
        let sandbox = Sandbox::new();
        let store = Store::open(Path::new(&sandbox.folder("data"))).unwrap();
        // "own" is a choice of its own, not the same as having no choice.
        store.set_repo_account("repo-a", Some("own")).unwrap();
        assert_eq!(store.repo_accounts().unwrap()["repo-a"], "own");

        store
            .set_ssh_alias("github-work", Some("github.com/bob"))
            .unwrap();
        store
            .set_ssh_alias("github-home", Some("github.com/amy"))
            .unwrap();
        store
            .set_ssh_alias("github-work", Some("github.com/amy"))
            .unwrap();
        assert_eq!(
            store.ssh_aliases().unwrap()["github-work"],
            "github.com/amy"
        );
        store.set_ssh_alias("github-home", None).unwrap();
        assert_eq!(store.ssh_aliases().unwrap().len(), 1);

        // Signing out drops the aliases that pointed at the account, and keeps "own".
        store.remove_account("github.com/amy").unwrap();
        assert!(store.ssh_aliases().unwrap().is_empty());
        assert_eq!(store.repo_accounts().unwrap()["repo-a"], "own");
    }

    #[test]
    fn settings_saved_before_offline_existed_still_load() {
        let old = r#"{"gitPath":null,"defaultBranch":"main","liveWatch":false}"#;
        let settings: Settings = serde_json::from_str(old).unwrap();
        assert!(!settings.live_watch);
        assert!(!settings.offline);
    }
}
