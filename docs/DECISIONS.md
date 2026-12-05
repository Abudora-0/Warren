# Decisions

Choices made where the spec and the design canvas leave a gap or differ.

## Phase 1: scaffold

- **Design direction.** Only Direction D is implemented. The "Moss and bone" board is a discarded alternate.
- **HEAD node colour.** The spec says butter, the canvas boards draw it pistachio. The spec wins for now, and the entry also says "HEAD" so colour is not the only signal.
- **Circle size on the map.** Larger for repos that are dirty or committed to in the last 24 hours, per the spec. The canvas sizes are not fully consistent with that rule.
- **Routing.** A small Zustand store, so no router dependency.
- **Window controls.** The mockups have none. Minimise, maximise and close sit at the right end of the title bar.
- **Dev server port.** 1430 instead of the Tauri default 1420, to avoid clashing with other local projects.
- **Fonts.** The Latin subsets shipped inside the design canvas. Other scripts fall back to the system font.
- **Controls without behaviour yet.** "Add folder", "Browse for a folder", commit and "Save message" are drawn but arrive with their own phases.

## Phase 2: inventory

- **Folder picker.** `tauri-plugin-dialog`, approved as an addition to the dependency list.
- **Disk space.** Debug info and incremental compilation are off, the library builds as a plain rlib, and tests live in one binary. `pnpm clean:rust` empties the build folder.
- **Repo config and programs.** Every git call on a repo sets `core.fsmonitor=false`, and reads set `GIT_OPTIONAL_LOCKS=0`. Content filters named in a repo's own config can still run, as they would for `git status` in a terminal.
- **Credentials in remote URLs** are removed before the URL is cached or shown.
- **Status rules.** Behind upstream, or commits on a branch with no upstream, count as "needs attention" along with dirty and unpushed. Uncommitted work outranks "local only".
- **File count.** `DirtyCounts.files` was added so a file that is both staged and unstaged is counted once.
- **Unreadable repos** stay in the list with the reason, for example when git reports dubious ownership.
- **Missing roots.** Cached repos under a root that is offline or too slow are kept. Removing a watched folder only forgets cache rows.
- **Owner groups.** Without accounts Warren cannot know which owner is you, so owners are shown by name, largest group first, with no "@". v1.1 sign-in can add it.
- **Trailer patterns** are stored as wildcard lines for now. Their syntax is settled with message rewriting.
- **Not wired yet.** Commit history, diffs, committing and live updates (phase 3), init (phase 4). Repo detail shows real status only, and the init screens are labelled as a preview.

## Phase 3: detail and commit

- **Ticks are the git index.** Ticking a file stages it. With nothing ticked the button reads "Commit all N files" and stages everything first.
- **Every new file is listed** on the open repo (`--untracked-files=all`). Scanning keeps `normal`, so the map can count a new folder as one change.
- **When committing is refused.** During a merge, rebase, cherry-pick or revert, and while files are conflicted. Conflicted files cannot be ticked.
- **Hooks run** on commit, because the user asked for a commit. Their output is shown if they stop it.
- **Identity** is saved for the one repo unless "every repo" is ticked.
- **Unstage** uses `git reset`, because `git restore --staged` fails before the first commit.
- **History** is read with NUL separators instead of the control characters in the spec, since a message can contain those.
- **Pushed** means reachable from any remote-tracking branch. Merge commits are compared with their first parent.
- **Diffs** ignore external diff tools and textconv, are cut at 2,000 lines, and working tree files over 5 MB are only read when asked.
- **Watching.** Only the open repo is watched with `notify`, debounced by Warren itself: 400 ms of quiet, or every 2 seconds under constant change. `notify-debouncer-full` is not used.
- **Other repos** have their git files checked every 2 seconds instead of a `.git` watch, because a watch there stops Windows from renaming the project folder. With hundreds of repos the check spaces itself out to stay under about 5% of one core.
- **What updates live.** The open repo follows every file. Others follow commits, staging and branch changes; plain edits show when the repo is opened or rescanned.
- **A folder above the open repo** cannot be renamed while that repo is on screen.
- **Repo detail** follows the canvas: history and a changes card. Upstream and remotes sit in the header. Diffs of uncommitted work have their own view, opened from a file or the timeline.
- **Edit message** is shown disabled until message editing arrives.

