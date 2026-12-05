//! Turning a plain folder into a repo: the checks, the plan and the steps.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};
use std::{env, process};

use ignore::WalkBuilder;

use super::runner::{Git, TIMEOUT};
use crate::error::{Result, WarrenError};
use crate::model::{
    InitCheck, InitOptions, InitPlan, InitReport, InitStep, JunkFolder, SizedPath, StepState,
    Template,
};
use crate::platform;

const LARGE_FILE: u64 = 100 * 1024 * 1024;
const MEASURE_LIMIT: Duration = Duration::from_secs(10);
const WRITE_TIMEOUT: Duration = Duration::from_secs(300);
const JUNK: [&str; 8] = [
    "node_modules",
    ".venv",
    "venv",
    "target",
    "dist",
    "build",
    ".next",
    "__pycache__",
];

#[derive(Clone, Copy, PartialEq)]
enum Action {
    Init,
    SaveName,
    SaveEmail,
    WriteIgnore,
    AppendIgnore,
    WriteReadme,
    Add,
    Commit,
}

/// Looks a folder over. `resume` is as for `run`.
pub fn check(git: &Git, folder: &Path, resume: bool) -> Result<InitCheck> {
    let path = resolve(folder)?;
    let root = Path::new(&path);
    let has_git = root.join(".git").exists();
    let leftover = has_git && resume && is_unused(git, root);
    let mut check = InitCheck {
        name: folder_name(root),
        is_repo: has_git && !leftover,
        leftover,
        parent_repo: root
            .ancestors()
            .skip(1)
            .find(|parent| parent.join(".git").exists())
            .map(|parent| parent.to_string_lossy().into_owned()),
        blocked: platform::protected_reason(root).map(String::from),
        files: 0,
        bytes: 0,
        complete: true,
        junk: Vec::new(),
        large: Vec::new(),
        template: detect_template(root),
        has_gitignore: root.join(".gitignore").exists(),
        has_readme: has_readme(root),
        path: path.clone(),
    };
    // A drive or a profile folder is refused without being walked.
    if check.is_repo || check.blocked.is_some() {
        return Ok(check);
    }

    let rules = (!check.has_gitignore).then_some(check.template);
    let included = included(git, root, rules)?;
    let summary = summarise(root, &included);
    check.files = summary.files;
    check.bytes = summary.bytes;
    check.large = summary.large;

    let (junk, complete) = measure_junk(root);
    check.complete = complete;
    check.junk = junk
        .into_iter()
        .map(|(name, bytes)| JunkFolder {
            excluded: !included
                .iter()
                .any(|file| file.split('/').rev().skip(1).any(|part| part == name)),
            name: name.to_string(),
            bytes,
        })
        .collect();
    Ok(check)
}

/// What `run` would do with these options, without changing anything.
pub fn plan(git: &Git, folder: &Path, options: &InitOptions) -> Result<InitPlan> {
    let path = resolve(folder)?;
    let root = Path::new(&path);
    allowed(root)?;
    let actions = actions(root, options)?;

    let writes_rules = actions
        .iter()
        .any(|action| matches!(action, Action::WriteIgnore | Action::AppendIgnore));
    let included = included(git, root, writes_rules.then_some(options.template))?;
    let mut summary = summarise(root, &included);
    if actions.contains(&Action::WriteIgnore) {
        summary.files += 1;
        summary.bytes += rules_for(options.template).len() as u64;
    }
    if actions.contains(&Action::WriteReadme) {
        summary.files += 1;
        summary.bytes += readme(root).len() as u64;
    }

    Ok(InitPlan {
        steps: actions
            .iter()
            .map(|action| describe(*action, options, summary.files))
            .collect(),
        files: summary.files,
        bytes: summary.bytes,
        large: summary.large,
        nested: summary.nested,
    })
}

/// Runs the plan, stopping at the first step that fails and leaving things as they are.
/// `resume` allows a `.git` left behind by an earlier attempt.
pub fn run(git: &Git, folder: &Path, options: &InitOptions, resume: bool) -> Result<InitReport> {
    let path = resolve(folder)?;
    let root = Path::new(&path);
    allowed(root)?;
    // A leftover from a failed attempt may be reused, unless someone has committed to it since.
    if root.join(".git").exists() && !(resume && is_unused(git, root)) {
        return Err(WarrenError::Invalid(
            "This folder is already a git repo.".into(),
        ));
    }
    if options.message.trim().is_empty() {
        return Err(WarrenError::Invalid("Write a commit message first.".into()));
    }
    if let Some(identity) = &options.identity {
        if identity.name.trim().is_empty() || identity.email.trim().is_empty() {
            return Err(WarrenError::Invalid(
                "Enter both a name and an email.".into(),
            ));
        }
    }

    let InitPlan { steps, files, .. } = plan(git, root, options)?;
    let actions = actions(root, options)?;
    let mut report = InitReport {
        steps,
        commit: None,
        error: None,
        identity_missing: false,
        removable: false,
        repo_id: None,
    };

    let mut identity_checked = false;
    for (index, action) in actions.iter().enumerate() {
        // Checked as soon as the repo exists, before any file is written, because
        // git's config can differ from one folder to the next.
        let configures = matches!(action, Action::Init | Action::SaveName | Action::SaveEmail);
        if !configures && !identity_checked {
            identity_checked = true;
            let identity = super::changes::identity(git, root)?;
            if identity.name.is_none() || identity.email.is_none() {
                report.identity_missing = true;
                fail(&mut report, actions.len() - 1, WarrenError::IdentityMissing);
                break;
            }
        }
        match perform(*action, git, root, options) {
            Ok(staged) => {
                let template = template_name(options.template);
                let step = &mut report.steps[index];
                step.title = titles(*action, template, staged.unwrap_or(files)).1;
                step.state = StepState::Done;
            }
            Err(error) => {
                fail(&mut report, index, error);
                break;
            }
        }
    }

    if report.error.is_none() {
        let head = git.run(root, &["rev-parse", "--short", "HEAD"], TIMEOUT)?;
        report.commit = Some(String::from_utf8_lossy(&head).trim().to_string());
    } else {
        report.removable = is_unused(git, root);
    }
    Ok(report)
}

/// Deletes a `.git` folder, but only one that holds no commits.
pub fn remove_git(git: &Git, folder: &Path) -> Result<()> {
    if !is_unused(git, folder) {
        return Err(WarrenError::Invalid(
            "Warren only removes a .git folder that has no commits in it.".into(),
        ));
    }
    Ok(fs::remove_dir_all(folder.join(".git"))?)
}

fn is_unused(git: &Git, folder: &Path) -> bool {
    // Naming the git folder stops a broken one from falling through to a parent repo.
    let args = ["--git-dir=.git", "rev-list", "--all", "--max-count=1"];
    folder.join(".git").is_dir()
        && git
            .run(folder, &args, TIMEOUT)
            .is_ok_and(|output| output.is_empty())
}

fn resolve(folder: &Path) -> Result<String> {
    if !folder.is_dir() {
        return Err(WarrenError::Invalid(format!(
            "{} is not a folder.",
            folder.display()
        )));
    }
    Ok(platform::canonical(folder)?)
}

fn allowed(root: &Path) -> Result<()> {
    match platform::protected_reason(root) {
        Some(reason) => Err(WarrenError::Invalid(reason.into())),
        None => Ok(()),
    }
}

fn actions(root: &Path, options: &InitOptions) -> Result<Vec<Action>> {
    let mut actions = vec![Action::Init];
    if options.identity.is_some() {
        actions.extend([Action::SaveName, Action::SaveEmail]);
    }
    let ignore = root.join(".gitignore");
    if !ignore.exists() {
        actions.push(Action::WriteIgnore);
    } else if options.append_gitignore {
        // A second attempt must not add the same rules twice.
        let current = String::from_utf8_lossy(&fs::read(ignore)?).replace('\r', "");
        if !current.contains(rules_for(options.template)) {
            actions.push(Action::AppendIgnore);
        }
    }
    if options.readme && !has_readme(root) {
        actions.push(Action::WriteReadme);
    }
    actions.extend([Action::Add, Action::Commit]);
    Ok(actions)
}

fn describe(action: Action, options: &InitOptions, files: u32) -> InitStep {
    let template = template_name(options.template);
    let branch = options.branch.as_str();
    let identity = options.identity.as_ref();
    let scope = match identity {
        Some(identity) if identity.global => "--global ",
        _ => "",
    };
    let (name, email) = identity.map_or(("", ""), |identity| {
        (identity.name.trim(), identity.email.trim())
    });
    let command = match action {
        Action::Init => format!("git init -b {branch}"),
        Action::SaveName => format!("git config {scope}user.name \"{name}\""),
        Action::SaveEmail => format!("git config {scope}user.email \"{email}\""),
        Action::WriteIgnore => format!("write .gitignore ({template})"),
        Action::AppendIgnore => format!("append {template} rules to .gitignore"),
        Action::WriteReadme => "write README.md".into(),
        Action::Add => "git add .".into(),
        Action::Commit => format!("git commit -m \"{}\"", options.message.trim()),
    };
    InitStep {
        title: titles(action, template, files).0,
        command,
        state: StepState::Pending,
    }
}

/// How a step reads before it has run, and after.
fn titles(action: Action, template: &str, files: u32) -> (String, String) {
    let files = format!("{files} {}", if files == 1 { "file" } else { "files" });
    let (before, after) = match action {
        Action::Init => ("Create the repository".into(), "Repository created".into()),
        Action::SaveName => ("Save your name".into(), "Name saved".into()),
        Action::SaveEmail => ("Save your email".into(), "Email saved".into()),
        Action::WriteIgnore => (
            format!("Write .gitignore ({template})"),
            format!(".gitignore written ({template})"),
        ),
        Action::AppendIgnore => (
            format!("Add {template} rules to .gitignore"),
            format!("{template} rules added to .gitignore"),
        ),
        Action::WriteReadme => ("Add a README".into(), "README added".into()),
        Action::Add => (format!("Stage {files}"), format!("{files} staged")),
        Action::Commit => ("Make the first commit".into(), "First commit made".into()),
    };
    (before, after)
}

/// Carries out one step. `git add` returns how many files it staged.
fn perform(action: Action, git: &Git, root: &Path, options: &InitOptions) -> Result<Option<u32>> {
    let run = |args: &[&str]| git.run(root, args, WRITE_TIMEOUT);
    let identity = || options.identity.as_ref().expect("identity steps need one");
    let save = |key: &str, value: &str| {
        let scope = if identity().global {
            "--global"
        } else {
            "--local"
        };
        run(&["config", scope, key, value.trim()])
    };
    match action {
        Action::Init => {
            let reused = root.join(".git").exists();
            run(&["init", "--quiet", "-b", options.branch.as_str()])?;
            // On an existing repo `init` ignores `-b`.
            if reused {
                let branch = format!("refs/heads/{}", options.branch.as_str());
                run(&["symbolic-ref", "HEAD", &branch])?;
            }
        }
        Action::SaveName => {
            save("user.name", &identity().name)?;
        }
        Action::SaveEmail => {
            save("user.email", &identity().email)?;
        }
        Action::WriteIgnore => create(&root.join(".gitignore"), rules_for(options.template))?,
        Action::AppendIgnore => append_rules(&root.join(".gitignore"), options.template)?,
        Action::WriteReadme => create(&root.join("README.md"), &readme(root))?,
        Action::Add => {
            run(&["add", "."])?;
            let staged = run(&["ls-files", "-z", "--cached"])?;
            let count = staged.iter().filter(|byte| **byte == 0).count();
            return Ok(Some(count as u32));
        }
        Action::Commit => {
            // Git reports an empty commit on stdout, which would be lost.
            if run(&["ls-files", "--cached"])?.is_empty() {
                return Err(WarrenError::Invalid(
                    "There is nothing to commit. Add a README or some files first.".into(),
                ));
            }
            run(&["commit", "--quiet", "-m", options.message.trim()])?;
        }
    }
    Ok(None)
}

fn fail(report: &mut InitReport, step: usize, error: WarrenError) {
    report.steps[step].state = StepState::Failed;
    report.error = Some(error.to_string());
}

/// Never overwrites.
fn create(path: &Path, contents: &str) -> Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(contents.as_bytes())?;
    Ok(())
}

fn append_rules(path: &Path, template: Template) -> Result<()> {
    let current = fs::read(path)?;
    let gap = match current.last() {
        None => "",
        Some(b'\n') => "\n",
        Some(_) => "\n\n",
    };
    let mut file = OpenOptions::new().append(true).open(path)?;
    write!(file, "{gap}{}", rules_for(template))?;
    Ok(())
}

fn rules_for(template: Template) -> &'static str {
    match template {
        Template::Node => include_str!("templates/node.gitignore"),
        Template::Python => include_str!("templates/python.gitignore"),
        Template::Rust => include_str!("templates/rust.gitignore"),
        Template::Java => include_str!("templates/java.gitignore"),
        Template::Minimal => include_str!("templates/minimal.gitignore"),
    }
}

fn template_name(template: Template) -> &'static str {
    match template {
        Template::Node => "Node",
        Template::Python => "Python",
        Template::Rust => "Rust",
        Template::Java => "Java",
        Template::Minimal => "None",
    }
}

fn detect_template(root: &Path) -> Template {
    let markers = [
        ("package.json", Template::Node),
        ("pyproject.toml", Template::Python),
        ("requirements.txt", Template::Python),
        ("Cargo.toml", Template::Rust),
        ("pom.xml", Template::Java),
        ("build.gradle", Template::Java),
        ("build.gradle.kts", Template::Java),
    ];
    markers
        .iter()
        .find(|(marker, _)| root.join(marker).is_file())
        .map_or(Template::Minimal, |(_, template)| *template)
}

fn has_readme(root: &Path) -> bool {
    fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .any(|entry| {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            name == "readme" || name.starts_with("readme.")
        })
}

fn readme(root: &Path) -> String {
    format!("# {}\n", folder_name(root))
}

fn folder_name(root: &Path) -> String {
    root.file_name()
        .unwrap_or(root.as_os_str())
        .to_string_lossy()
        .into_owned()
}

/// The paths `git add .` would pick up, relative to the folder. A throwaway git
/// folder answers this, so nothing is written into the user's own.
fn included(git: &Git, folder: &Path, rules: Option<Template>) -> Result<Vec<String>> {
    let probe = Probe::new(git)?;
    let git_dir = format!("--git-dir={}", probe.0.join(".git").display());
    let mut args = vec![
        git_dir.as_str(),
        "--work-tree=.",
        "ls-files",
        "--others",
        "--exclude-standard",
        "-z",
    ];
    let extra;
    if let Some(template) = rules {
        let file = probe.0.join("rules");
        fs::write(&file, rules_for(template))?;
        extra = format!("--exclude-from={}", file.display());
        args.push(&extra);
    }
    let output = git.run(folder, &args, WRITE_TIMEOUT)?;
    Ok(output
        .split(|byte| *byte == 0)
        .filter(|path| !path.is_empty())
        .map(|path| String::from_utf8_lossy(path).into_owned())
        .collect())
}

/// An empty repo in the temp folder, deleted when dropped.
struct Probe(PathBuf);

impl Probe {
    fn new(git: &Git) -> Result<Self> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let probe = Self(env::temp_dir().join(format!("warren-probe-{}-{number}", process::id())));
        fs::create_dir_all(&probe.0)?;
        git.run(&probe.0, &["init", "--quiet"], TIMEOUT)?;
        Ok(probe)
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Summary {
    files: u32,
    bytes: u64,
    large: Vec<SizedPath>,
    nested: Vec<String>,
}

fn summarise(root: &Path, included: &[String]) -> Summary {
    let mut summary = Summary {
        files: included.len() as u32,
        bytes: 0,
        large: Vec::new(),
        nested: Vec::new(),
    };
    for path in included {
        // Git names a repo inside the folder with a trailing slash.
        if let Some(repo) = path.strip_suffix('/') {
            summary.nested.push(repo.to_string());
            continue;
        }
        let bytes = fs::symlink_metadata(root.join(path)).map_or(0, |file| file.len());
        summary.bytes += bytes;
        if bytes > LARGE_FILE {
            summary.large.push(SizedPath {
                path: path.clone(),
                bytes,
            });
        }
    }
    summary
}

/// The size of each kind of junk folder, and whether there was time to finish.
fn measure_junk(root: &Path) -> (BTreeMap<&'static str, u64>, bool) {
    let deadline = Instant::now() + MEASURE_LIMIT;
    let mut sizes = BTreeMap::new();
    let walk = WalkBuilder::new(root)
        .standard_filters(false)
        .follow_links(false)
        .filter_entry(|entry| entry.file_name() != ".git")
        .build();
    for entry in walk.flatten() {
        if Instant::now() > deadline {
            return (sizes, false);
        }
        if !entry.file_type().is_some_and(|kind| kind.is_file()) {
            continue;
        }
        let Ok(relative) = entry.path().strip_prefix(root) else {
            continue;
        };
        let junk = relative.parent().and_then(|folders| {
            folders
                .components()
                .find_map(|part| JUNK.iter().find(|name| part.as_os_str() == **name))
        });
        if let Some(name) = junk {
            *sizes.entry(*name).or_default() += entry.metadata().map_or(0, |file| file.len());
        }
    }
    (sizes, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::log::history;
    use crate::model::{BranchName, NewIdentity};
    use crate::testing::{git, Sandbox};

    fn options() -> InitOptions {
        InitOptions {
            message: "Initial commit".into(),
            branch: BranchName::Main,
            template: Template::Node,
            readme: true,
            append_gitignore: false,
            identity: Some(NewIdentity {
                name: "Test".into(),
                email: "test@example.com".into(),
                global: false,
            }),
        }
    }

    fn project(sandbox: &Sandbox, name: &str) -> String {
        let path = sandbox.folder(name);
        sandbox.write(&path, "package.json", "{}\n");
        sandbox.folder(&format!("{name}/src"));
        sandbox.write(&path, "src/ü app.js", "1\n");
        sandbox.folder(&format!("{name}/node_modules/dep"));
        sandbox.write(&path, "node_modules/dep/index.js", "module\n");
        path
    }

    fn tracked(runner: &Git, path: &str) -> Vec<String> {
        let output = runner.run(Path::new(path), &["ls-files"], TIMEOUT).unwrap();
        String::from_utf8(output)
            .unwrap()
            .lines()
            .map(String::from)
            .collect()
    }

    #[test]
    fn checks_a_folder_without_touching_it() {
        let sandbox = Sandbox::new();
        let path = project(&sandbox, "app");
        let found = check(&Git::open(None).unwrap(), Path::new(&path), false).unwrap();

        assert_eq!(found.name, "app");
        assert!(!found.is_repo && found.blocked.is_none() && found.parent_repo.is_none());
        assert_eq!(found.template, Template::Node);
        assert_eq!(found.files, 2);
        assert_eq!(
            found.junk,
            [JunkFolder {
                name: "node_modules".into(),
                bytes: 7,
                excluded: true
            }]
        );
        assert!(!found.has_gitignore && !found.has_readme);
        assert!(!Path::new(&path).join(".git").exists());
    }

    #[test]
    fn notices_repos_around_and_inside() {
        let sandbox = Sandbox::new();
        let outer = sandbox.repo("outer");
        let inner = sandbox.folder("outer/inner");
        sandbox.repo("outer/inner/vendored");
        sandbox.write(&inner, "vendored/f.txt", "x\n");
        let runner = Git::open(None).unwrap();

        let found = check(&runner, Path::new(&inner), false).unwrap();
        assert_eq!(found.parent_repo.as_deref(), Some(outer.as_str()));
        let planned = plan(&runner, Path::new(&inner), &options()).unwrap();
        assert_eq!(planned.nested, ["vendored"]);
        assert!(check(&runner, Path::new(&outer), false).unwrap().is_repo);
    }

    #[test]
    fn plans_exactly_what_it_then_runs() {
        let sandbox = Sandbox::new();
        let path = project(&sandbox, "app");
        let folder = Path::new(&path);
        let runner = Git::open(None).unwrap();

        let planned = plan(&runner, folder, &options()).unwrap();
        let commands: Vec<&str> = planned.steps.iter().map(|s| s.command.as_str()).collect();
        assert_eq!(
            commands,
            [
                "git init -b main",
                "git config user.name \"Test\"",
                "git config user.email \"test@example.com\"",
                "write .gitignore (Node)",
                "write README.md",
                "git add .",
                "git commit -m \"Initial commit\"",
            ]
        );
        assert_eq!(planned.files, 4);

        let report = run(&runner, folder, &options(), false).unwrap();
        assert_eq!(report.error, None);
        assert!(report.steps.iter().all(|s| s.state == StepState::Done));
        assert_eq!(report.steps[5].title, "4 files staged");
        let log = history(&runner, folder, 0, 5).unwrap().commits;
        assert_eq!(log.len(), 1);
        assert_eq!(Some(&log[0].short), report.commit.as_ref());
        assert_eq!(tracked(&runner, &path).len(), 4);
        assert!(run(&runner, folder, &options(), false).is_err());
    }

    #[test]
    fn never_overwrites_an_ignore_file_or_readme() {
        let sandbox = Sandbox::new();
        let runner = Git::open(None).unwrap();
        for append in [false, true] {
            let path = project(&sandbox, if append { "append" } else { "keep" });
            sandbox.write(&path, ".gitignore", "secret.txt");
            sandbox.write(&path, "readme.txt", "mine\n");
            sandbox.write(&path, "secret.txt", "s\n");
            let options = InitOptions {
                append_gitignore: append,
                ..options()
            };

            let report = run(&runner, Path::new(&path), &options, false).unwrap();
            assert_eq!(report.error, None);
            let rules = fs::read_to_string(Path::new(&path).join(".gitignore")).unwrap();
            assert!(rules.starts_with("secret.txt"));
            assert_eq!(rules.contains("node_modules/"), append);
            assert!(!Path::new(&path).join("README.md").exists());
            let files = tracked(&runner, &path);
            assert!(!files.contains(&"secret.txt".to_string()));
            // Kept as it was, the user's rules let the dependencies in.
            assert_eq!(files.iter().any(|f| f.starts_with("node_modules")), !append);
        }
    }

    #[test]
    fn stops_at_a_failed_step_and_can_retry_or_remove() {
        let sandbox = Sandbox::new();
        let runner = Git::open(None).unwrap();
        let path = project(&sandbox, "app");
        let folder = Path::new(&path);
        let empty = InitOptions {
            identity: Some(NewIdentity {
                name: "Test".into(),
                email: "test@example.com".into(),
                global: false,
            }),
            readme: false,
            ..options()
        };
        // A hook that refuses the first commit.
        git(&path, &["init", "-q", "-b", "main"]);
        sandbox.write(
            &path,
            ".git/hooks/pre-commit",
            "#!/bin/sh\necho no >&2\nexit 1\n",
        );

        let report = run(&runner, folder, &empty, true).unwrap();
        assert!(report.error.as_deref().unwrap().contains("no"));
        assert_eq!(report.steps.last().unwrap().state, StepState::Failed);
        assert!(report.removable && report.commit.is_none());
        assert_eq!(report.steps.last().unwrap().title, "Make the first commit");
        let again = check(&runner, folder, true).unwrap();
        assert!(again.leftover && !again.is_repo && again.has_gitignore);
        assert!(check(&runner, folder, false).unwrap().is_repo);

        fs::remove_file(folder.join(".git/hooks/pre-commit")).unwrap();
        let renamed = InitOptions {
            branch: BranchName::Master,
            ..empty.clone()
        };
        let retried = run(&runner, folder, &renamed, true).unwrap();
        assert_eq!(retried.error, None);
        let branch = runner
            .run(folder, &["branch", "--show-current"], TIMEOUT)
            .unwrap();
        assert_eq!(branch, b"master\n");
        // With a commit inside, the git folder is no longer disposable.
        assert!(remove_git(&runner, folder).is_err());
        assert!(run(&runner, folder, &renamed, true).is_err());

        let other = project(&sandbox, "other");
        git(&other, &["init", "-q"]);
        git(&other, &["add", "."]);
        remove_git(&runner, Path::new(&other)).unwrap();
        assert!(!Path::new(&other).join(".git").exists());
        assert!(Path::new(&other).join("package.json").exists());
    }

    #[test]
    fn asks_for_an_identity_before_writing_files() {
        let sandbox = Sandbox::new();
        let runner = Git::open(None).unwrap();
        let path = project(&sandbox, "app");
        // Stands in for a PC with no name set, whatever this one has.
        git(&path, &["init", "-q"]);
        git(&path, &["config", "user.name", ""]);
        let nameless = InitOptions {
            identity: None,
            ..options()
        };

        let report = run(&runner, Path::new(&path), &nameless, true).unwrap();
        assert!(report.identity_missing);
        assert!(!Path::new(&path).join(".gitignore").exists());
    }

    #[test]
    fn refuses_important_folders() {
        let runner = Git::open(None).unwrap();
        let home = PathBuf::from(env::var_os("USERPROFILE").unwrap());
        for folder in [home.as_path(), home.ancestors().last().unwrap()] {
            assert!(plan(&runner, folder, &options()).is_err());
            assert!(run(&runner, folder, &options(), false).is_err());
        }
    }
}
