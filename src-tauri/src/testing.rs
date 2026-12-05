//! Throwaway repos for tests, always under the system temp folder.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::{env, fs, process};

use crate::platform;

pub struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    pub fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = env::temp_dir().join(format!("warren-test-{}-{number}", process::id()));
        fs::create_dir_all(&root).unwrap();
        let root = PathBuf::from(platform::canonical(&root).unwrap());
        Self { root }
    }

    pub fn root(&self) -> String {
        self.root.to_string_lossy().into_owned()
    }

    /// Created and canonicalised, the same form real roots are saved in.
    pub fn folder(&self, relative: &str) -> String {
        let path = self.root.join(relative);
        fs::create_dir_all(&path).unwrap();
        platform::canonical(&path).unwrap()
    }

    pub fn repo(&self, relative: &str) -> String {
        let path = self.folder(relative);
        git(&path, &["init", "-q", "-b", "main"]);
        // Keep tests independent of the machine's own git identity and signing.
        git(&path, &["config", "user.name", "Test"]);
        git(&path, &["config", "user.email", "test@example.com"]);
        git(&path, &["config", "commit.gpgsign", "false"]);
        path
    }

    pub fn bare(&self, relative: &str) -> String {
        let path = self.folder(relative);
        git(&path, &["init", "-q", "--bare"]);
        path
    }

    pub fn write(&self, folder: &str, name: &str, contents: &str) {
        fs::write(Path::new(folder).join(name), contents).unwrap();
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        // Git marks object files read-only, which blocks deletion on Windows.
        clear_readonly(&self.root);
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[allow(clippy::permissions_set_readonly_false)]
fn clear_readonly(path: &Path) {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return;
    };
    if metadata.is_dir() {
        for entry in fs::read_dir(path).into_iter().flatten().flatten() {
            clear_readonly(&entry.path());
        }
    } else if metadata.permissions().readonly() {
        let mut permissions = metadata.permissions();
        permissions.set_readonly(false);
        let _ = fs::set_permissions(path, permissions);
    }
}

pub fn git(repo: &str, args: &[&str]) {
    let output = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}
