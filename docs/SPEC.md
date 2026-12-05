# Warren: Claude Code handoff

Visual reference: the "Warren design directions" canvas (Direction D, Poppins). Screens are named below as 01 to 07, plus the repo detail board.

---

## 1. What Warren is

A Windows desktop app that finds every git repo on your PC, shows each one's live state and commit history, and makes turning a plain folder into a repo (and committing to it) easy without a terminal.

Tagline: *All your repos, one home.*

**Principles**
- Local-first. No telemetry, no accounts in v1. The only network calls (v1.1) go to GitHub.
- Use the installed `git` CLI for every git operation. Do not use libgit2.
- Nothing destructive runs without explicit confirmation and an automatic backup.
- The app must feel instant: load the repo list from cache, then refresh in the background.

## 2. Scope

**v1 (build now)**
1. Repo inventory: scan chosen root folders, list all repos, with branch, dirty/clean, ahead/behind, remote URL, and remote owner parsed from the URL.
2. Repo detail: commit history, per-commit file list with diffs, and uncommitted changes with diffs.
3. Init a folder: `git init`, `.gitignore` template, README, first commit, default branch.
4. Commit changes: stage and unstage all or selected files, write a message, commit.
5. Live updates: changes made anywhere (terminal, another editor) appear within about 2 seconds.
6. Commit message editing: amend the last commit, reword older unpushed commits, detect and strip AI trailer lines, with a backup ref and undo.

**v1.1 (design for it, do not build)**: GitHub sign-in, publish a folder (create the repo, add the remote, push), push/pull/fetch, CI and release status, multi-account.

**Out of scope**: macOS and Linux (Windows only for now; keep OS-specific code isolated), branch management, merge/rebase UI, submodules UI, bulk history rewriting of pushed commits.

## 3. Stack

- **Tauri v2** (Rust backend) with **React + Vite + TypeScript** frontend.
- Rust crates: `notify` (+ `notify-debouncer-full`) for file watching, `serde`/`serde_json`, `tokio`, `thiserror`, `anyhow`, `walkdir` or `ignore` for scanning, `rusqlite` (bundled) for the cache, `which` for locating git.
- Frontend: Zustand for state, TanStack Query is optional. Plain CSS variables (no Tailwind) so the design tokens map one to one. No component library.
- Tauri IPC: typed commands plus events. Generate TS types from Rust with `specta`/`tauri-specta` or `ts-rs` so the contract stays in sync.
- Windows: spawn git with `CREATE_NO_WINDOW` (`std::os::windows::process::CommandExt::creation_flags(0x08000000)`) so no console flashes.

## 4. Design system (Direction D, "Lilac lantern")

Heavy ink outlines, hard offset shadows, flat colour, playful but confident.

```css
:root {
  /* colour */
  --lilac:      #E6DEF5;  /* app background */
  --orchid:     #D9CEEE;  /* sidebars, secondary surfaces */
  --cream:      #FBF6EA;  /* cards, title bar, inputs focus surface */
  --ink:        #231A4A;  /* text, borders, primary buttons */
  --ink-muted:  #4B4175;  /* secondary text */
  --ink-faint:  #7A6FA0;  /* line numbers, tertiary */
  --pistachio:  #A9D86E;  /* in sync, success, primary CTA */
  --butter:     #F2E3A4;  /* HEAD, last-step highlight */
  --amber:      #F2D56B;  /* warnings */
  --rose:       #D6456B;  /* failed, uncommitted node, destructive */
  --rose-dark:  #9C2449;  /* text on light for failed/modified */
  --green-dark: #2F6B12;  /* text on light for added */
  --white:      #FFFFFF;  /* input fields */
  --diff-add-bg: #DDF0C2; --diff-add-fg: #2F5A0F;
  --diff-del-bg: #F6D3DC; --diff-del-fg: #7A1633;

  /* shape */
  --border: 2px solid var(--ink);
  --radius-sm: 10px; --radius-md: 14px; --radius-lg: 16px; --radius-pill: 999px;
  --shadow-sm: 3px 3px 0 var(--ink);
  --shadow-md: 4px 4px 0 var(--ink);
  --shadow-lg: 6px 6px 0 var(--ink);

  /* type */
  --font-ui:   'Poppins', system-ui, sans-serif;
  --font-mono: 'Azeret Mono', ui-monospace, monospace;
}
```

**Type scale**: wordmark Poppins 700, letter-spacing -0.04em. Page titles 26 to 34px (600/700, -0.03em). Body 14 to 15px. Meta and labels 12 to 13px. Section labels: 12px, uppercase, letter-spacing 0.1em, `--ink-muted`. Hashes, paths, branch names, diffs: Azeret Mono 12 to 13px. Self-host both fonts as `woff2` in the app bundle (do not load from Google at runtime).

**Components**
- **Primary button**: ink background, cream text, 2px ink border, radius 10, weight 600. **CTA button**: pistachio background, ink text, `--shadow-sm`.
- **Secondary button**: cream background, ink text, 2px border.
- **Card**: cream, 2px border, radius 14, optional `--shadow-md`.
- **Input**: white, 2px ink border, radius 10, 14px text.
- **Pill/chip**: radius pill, 2px ink border, 13px/500. Selected = ink fill with cream text.
- **Status dot**: 12 to 14px circle, 2px ink border. Fill: pistachio = in sync, cream = needs attention (dirty or unpushed), rose = failed, orchid = local only (no remote).
- **Commit timeline**: 3px ink vertical line, 17px circular nodes with 2px ink border. Uncommitted node = rose with a 5px translucent ring. Commit nodes = pistachio. HEAD = butter.
- **Window chrome**: custom 48px title bar (cream, 2px bottom border) with the logo mark, wordmark and breadcrumb. In the mockups the app window has a 16px radius, 2px border and `--shadow-lg`; in the real app use a standard frameless Tauri window with the same title bar and no outer shadow.
- **Logo mark**: 200x200 rounded square (r=40) in ink, containing two lilac tunnel lines from a pistachio circle (r=30) to a rose circle (r=20) and a cream circle (r=14). SVG source is in the canvas files (`Main.dc.html`). Export app icons (.ico) from it.

**Accessibility**: real `<button>`/`<a>`/`<input>` elements, visible 3px focus ring (`outline: 3px solid var(--rose); outline-offset: 2px`), colour never the only status signal (always pair a dot with text).

## 5. Screens

Reference the canvas boards for exact layout.

1. **01 First run**: welcome copy, a "git found" pill, checkbox list of suggested roots (user can add more), buttons "Scan N folders" and "Add another folder". Right side: decorative burrow illustration. If git is not found, show a blocking state with a link to install it and a "Browse for git.exe" button.
2. **02 Burrow map** (home): sidebar (Burrow map, Repo detail, Settings; watched folders list; "Dig in: new repo from folder" CTA). Main area: title, count, search, Map/List toggle, filter chips (All, Needs attention, Failed). Map view groups repos in cards by remote owner ("@handle", other owners, "No remote"). Each repo is a circle on a horizontal tunnel line, size larger for dirty/active repos, fill by status, name and one-line note below. List view is a dense table with the same data. Legend at the bottom.
3. **Repo detail** (`Main.dc.html`): left repo list, header with repo name, path, branch chip and "N uncommitted" chip. Left column: commit timeline with the uncommitted node at the top. Right: Changes card with file list, commit message input, "Commit N files" button.
4. **03 Commit detail**: left timeline with the selected commit highlighted; header with message, author, time, hash; "Copy hash" and "Edit message" buttons; an edit-message panel (textarea, highlighted AI trailer lines, "Strip trailers" and "Save message" buttons, backup/pushed-state note); file list plus unified diff with line numbers.
5. **04 Init: choose folder**: 3-step indicator, drop target ("the arch") plus "Browse folders", and a "Folder check" card with pass/warn rows.
6. **05 Init: details**: first commit message (default "Initial commit"), `.gitignore` template chips (Node, Python, Rust, Java, None; preselect by detecting project files), default branch toggle (main/master), README checkbox, disabled "Publish to GitHub (v1.1)" checkbox, and a live "What Warren will run" command list.
7. **06 Init: done**: step timeline of what ran, with the first commit hash, buttons "Open <repo>", "Back to burrow map", "Init another folder".
8. **07 Settings**: watched folders (add/remove), toggles (live watching, start with Windows to tray, warn before rewriting history), git executable path with version, default branch, AI trailer patterns (editable list), a "GitHub accounts: coming in v1.1" placeholder.

Add real empty, loading and error states for each. They are not in the mockups; follow the same card style and keep copy short and friendly.

## 6. Architecture

```
warren/
  src-tauri/
    src/
      main.rs
      lib.rs                  // tauri builder, command registration
      commands/               // thin IPC layer, one file per area
        repos.rs  history.rs  changes.rs  init.rs  rewrite.rs  settings.rs
      git/                    // everything that touches the git CLI
        runner.rs             // spawn, timeout, env, CREATE_NO_WINDOW, error mapping
        status.rs             // parse `status --porcelain=v2 --branch`
        log.rs                // parse `log` with custom format
        diff.rs               // `show`/`diff` parsing into hunks
        init.rs               // init, templates, first commit
        rewrite.rs            // amend/reword, backup refs, GIT_SEQUENCE_EDITOR
        remote.rs             // parse remote URL -> host/owner/name
      scanner/                // find repos under roots, skip junk dirs
      watcher/                // notify watchers, debounce, event emit
      store/                  // sqlite cache (repos, roots, settings)
      model.rs                // shared serde types (exported to TS)
      error.rs                // WarrenError enum -> serialisable
    tauri.conf.json
  src/
    app/                      // shell, routing, title bar
    screens/                  // FirstRun, BurrowMap, RepoDetail, CommitDetail, InitFlow, Settings
    components/               // Button, Card, Pill, StatusDot, Timeline, DiffView, ...
    state/                    // zustand stores
    lib/ipc.ts                // typed wrappers around invoke/listen
    styles/tokens.css  base.css
```

Rule: **commands are thin, the `git/` module owns all git logic, and every git function takes a repo path and returns typed data.** No git parsing in the frontend.

## 7. Data model

```rust
struct Repo {
  id: String,              // stable hash of canonical path
  path: String,
  name: String,
  branch: Option<String>,  // None if detached
  head_sha: Option<String>,
  detached: bool,
  dirty: DirtyCounts,      // { staged, unstaged, untracked, conflicted }
  ahead: Option<u32>, behind: Option<u32>,  // None if no upstream
  remote: Option<Remote>,  // origin, or the only remote
  status: RepoStatus,      // InSync | NeedsAttention | Failed | LocalOnly
  last_commit_at: Option<i64>,
  scanned_at: i64,
}
struct Remote { name: String, url: String, host: String, owner: String, repo: String }
struct Commit { sha, short, subject, body, author_name, author_email, authored_at, parents: Vec<String>, pushed: bool }
struct FileChange { path, old_path: Option<String>, status: char /* M A D R U ? */ , staged: bool }
struct Hunk { header, lines: Vec<DiffLine> }  // DiffLine { kind: Add|Del|Ctx, old_no, new_no, text }
struct WatchedRoot { path, added_at }
struct Settings { git_path, default_branch, trailer_patterns: Vec<String>, live_watch: bool, start_with_windows: bool, warn_before_rewrite: bool }
```

`RepoStatus` in v1: `Failed` is reserved for v1.1 (CI); in v1 only InSync / NeedsAttention / LocalOnly occur. The UI already supports the rose state.

**Cache**: SQLite at `%APPDATA%\Warren\warren.db` with tables `roots`, `repos`, `settings`. On launch, render from cache immediately, then rescan and refresh in the background.

## 8. Git layer: commands to use

Always pass `-C <repo>` and set `GIT_TERMINAL_PROMPT=0`, `LC_ALL=C`. Use a timeout (30s default, longer for scans). Capture stdout and stderr. Map exit codes to `WarrenError`.

| Need | Command |
|---|---|
| Version | `git --version` |
| Status + branch + ahead/behind | `git status --porcelain=v2 --branch -z --untracked-files=normal` |
| Remote | `git remote -v` then parse; prefer `origin` |
| History | `git log --max-count=200 --format=%H%x1f%P%x1f%an%x1f%ae%x1f%at%x1f%s%x1f%b%x1e` (paginate with `--skip`) |
| Pushed? | `git branch -r --contains <sha>` (or compare against `@{upstream}`: `git rev-list @{u}..HEAD`) |
| Commit files | `git show --name-status --format= <sha>` |
| Diff for a commit | `git show --format= --patch <sha> -- <path>` |
| Working diff | `git diff -- <path>` and `git diff --cached -- <path>`; untracked: `git diff --no-index NUL <path>` |
| Stage / unstage | `git add -- <paths>` / `git restore --staged -- <paths>` |
| Commit | `git commit -m <subject> [-m <body>]` (use stdin or `-F -` for bodies) |
| Init | `git init -b <branch>` then write files, `git add .`, `git commit` |
| Amend last | `git commit --amend -F -` (message via stdin) |
| Reword older | scripted rebase (section 10) |

**Parsing**: use `-z` and NUL-separated formats everywhere paths appear. Handle paths with spaces, unicode and `core.quotepath`. Diffs: parse unified diff into hunks in Rust; cap very large diffs (for example 2,000 lines) with a "show anyway" action; detect binary files and show "Binary file".

**Identity**: if `user.name`/`user.email` are unset, block commit and show an inline form to set them for this repo (or globally), then retry.

## 9. Scanner, watcher, live updates

**Scanner**
- Walk each watched root. A directory containing `.git` (dir or file, for worktrees) is a repo; do not descend into it further.
- Skip: `node_modules`, `.venv`, `venv`, `target`, `dist`, `build`, `.next`, `__pycache__`, `$RECYCLE.BIN`, `System Volume Information`, and anything not readable. Max depth 6 by default. Use the `ignore` crate and do not follow symlinks or junctions.
- Scan in parallel (bounded to about 8 workers). Stream results to the UI as events (`scan:progress`, `scan:repo`, `scan:done`).
- Use `git rev-parse --is-inside-work-tree` only to disambiguate edge cases, not for every directory.

**Watcher**
- Watch each repo's working tree (non-recursive on ignored dirs) and its `.git` for `HEAD`, `index`, `refs/`, `packed-refs`, `MERGE_HEAD`.
- Debounce 300 to 500 ms per repo, then re-run status for that repo only and emit `repo:updated`.
- Cap watchers: watch the **open** repo with full detail, others with a cheap `.git`-only watch (HEAD/index/refs); do not watch all trees of hundreds of repos. Fall back to a 30s poll for repos that exceed OS watch limits.
- Acceptance: a commit made from a terminal shows up in the UI in about 2 seconds.

**IPC surface (initial)**
```
commands: scan_roots, list_repos, add_root, remove_root, get_repo, get_status,
          get_history(repo, skip, limit), get_commit(repo, sha), get_diff(repo, spec),
          stage(repo, paths), unstage(repo, paths), commit(repo, subject, body),
          init_check(path), init_repo(path, opts), preview_init(path, opts),
          preview_rewrite(repo, sha), rewrite_message(repo, sha, message), undo_rewrite(repo, backup),
          get_settings, set_settings, detect_git
events:   scan:progress, scan:repo, scan:done, repo:updated, repo:removed
```

## 10. Commit message editing (the key differentiator)

Safety rules, all mandatory:
1. **Refuse if the working tree is dirty** for older-commit rewrites (offer to stash and restore, or tell the user to commit first). Amending the last commit with only a message change is allowed when files are dirty as long as nothing is staged.
2. **Create a backup ref first**: `git update-ref refs/warren/backup/<branch>/<unix-ts> HEAD`. Show an "Undo" action that does `git reset --hard <backup>` only after confirming nothing newer exists, and keep the last 20 backups per repo.
3. **Detect pushed commits** (`pushed: true` in the model). If the target commit is already on the upstream, show a clear warning, require an explicit confirmation checkbox, and on push (v1.1) use `--force-with-lease` only. Block or double-confirm on `main`/`master`.
4. **Never write your own rebase.** Reword older commits with `git rebase -i <parent>` driven by env vars: `GIT_SEQUENCE_EDITOR` rewrites the todo to `reword` for the target sha, and `GIT_EDITOR` writes the new message from a temp file. Abort cleanly (`git rebase --abort`) on any failure and report it.
5. Preserve author, author date and committer identity unless the user asks otherwise.

**AI trailer detection**: scan the message for lines matching configurable patterns (defaults: `^Co-authored-by:` containing a known AI name or noreply address, `^Generated with`, lines linking to AI chat tools). Show them highlighted in the edit panel (screen 03) with "Strip trailers" removing only matching lines and collapsing trailing blank lines. Preview the final message before saving. Patterns are user-editable in Settings.

## 11. Init flow rules

- `init_check` returns: already a repo (then offer "Open in Warren" instead), inside another repo (warn), file count and size, large folders/files (warn above 100 MB or folders like `node_modules`), detected project type, and whether `.gitignore`/README exist.
- Never overwrite an existing `.gitignore` or README; if present, offer to append or skip.
- Bundle `.gitignore` templates for Node, Python, Rust, Java, plus a minimal "None". Preselect from detected files (`package.json`, `pyproject.toml`/`requirements.txt`, `Cargo.toml`, `pom.xml`/`build.gradle`).
- Show the exact command list before running (screen 05). Run steps sequentially; on failure, stop, show which step failed, and leave the folder in a recoverable state (do not delete `.git` automatically; offer a "Remove .git" button with confirmation).
- On success, add the repo to the cache immediately and open it.

## 12. Edge cases to handle

No git installed, or git too old (require 2.30+); repo with no commits yet; detached HEAD; no upstream branch (ahead/behind shown as "no upstream"); multiple remotes (prefer `origin`, show others in detail); SSH host aliases in remote URLs (`git@github-work:org/repo.git`: parse host as an alias and show it as-is); non-GitHub remotes (GitLab, Bitbucket: still list, show host); worktrees and submodules (list the repo, do not recurse into submodules); network drives and OneDrive-synced folders (slow, scan with timeouts); very large repos (paginate history, lazy-load diffs); long Windows paths (use `\\?\` handling); locked `index.lock` files (retry briefly, then show a clear message); merge/rebase in progress (show a banner and disable commit actions that would corrupt state); CRLF warnings (do not treat as errors).

## 13. Build order (do one phase at a time, ship each)

1. **Scaffold**: Tauri v2 + React/Vite/TS, tokens.css, self-hosted fonts, custom title bar, routing for the screens with static mock data. Match the canvas visually.
2. **v0.1 Inventory**: git runner, status parser, remote parser, scanner, SQLite cache, burrow map (map and list), settings for roots, first-run flow. Tests for parsers.
3. **v0.2 Detail + commit**: repo detail, history with pagination, commit detail with diffs, stage/unstage/commit, file watcher and live updates.
4. **v0.3 Init**: init check, templates, details screen with command preview, done screen.
5. **v0.4 Message editing**: amend last, reword older with backup refs and undo, trailer detection and stripping, pushed-state warnings.
6. **Polish**: empty/loading/error states, keyboard navigation, installer (NSIS via Tauri), app icon, tray option.

Each phase ends with a working app. Do not start the next phase until the current phase's acceptance criteria pass.

## 14. Testing

- **Rust unit tests** for every parser (status, log, diff, remote URL) using captured fixture output, including awkward paths (spaces, unicode, renames).
- **Integration tests** that create temporary repos with the real git CLI and exercise scan, status, commit, init, amend, reword and undo. Never run tests against the user's real repos.
- **Frontend**: component tests for StatusDot, Timeline, DiffView; one end-to-end happy path (first run, scan, open repo, commit) with Playwright against the Tauri dev build if feasible.

## 15. Acceptance criteria (v1)

1. A beginner goes from a plain folder to a first commit in under a minute without a terminal.
2. A change made in the terminal appears in Warren within about 2 seconds.
3. Reopening the app shows the full repo list immediately from cache.
4. Scanning 300 repos does not freeze the UI and finishes in a reasonable time on an SSD.
5. A reworded commit can always be undone from the backup ref.
6. No console windows flash, and no git command ever blocks on an interactive prompt.
7. Every destructive action has a confirmation and a backup or undo path.
8. UI matches Direction D: tokens, Poppins and Azeret Mono, 2px ink borders, hard shadows. No stock component-library look.

## 16. Working agreement for Claude Code

- Work in the phases above, and tell me what you are about to do before each phase.
- Keep commits small, with clear messages. Do not add AI trailers to commit messages in this repo (the point of the app is to remove them).
- Prefer simple, well-tested code over clever code. Ask before adding a new dependency that is not listed here.
- When the spec and the canvas disagree, ask. When something is not covered, choose the safest option and note it in `docs/DECISIONS.md`.
- Keep OS-specific code (process flags, paths, startup registration) behind a small `platform` module so macOS and Linux can follow later.
