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
- **Repo config cannot run programs.** Every git call on a repo sets `core.fsmonitor=false`, so scanning an unknown folder does not launch what its config names there. Reads also set `GIT_OPTIONAL_LOCKS=0`.
- **Credentials in remote URLs** are removed before the URL is cached or shown.
- **Status rules.** Behind upstream, or commits on a branch with no upstream, count as "needs attention" along with dirty and unpushed. Uncommitted work outranks "local only".
- **File count.** `DirtyCounts.files` was added so a file that is both staged and unstaged is counted once.
- **Unreadable repos** stay in the list with the reason, for example when git reports dubious ownership.
- **Missing roots.** Cached repos under a root that is offline or too slow are kept. Removing a watched folder only forgets cache rows.
- **Owner groups.** Without accounts Warren cannot know which owner is you, so owners are shown by name, largest group first, with no "@". v1.1 sign-in can add it.
- **Trailer patterns** are stored as wildcard lines for now. Their syntax is settled with message rewriting.
- **Not wired yet.** Commit history, diffs, committing and live updates (phase 3), init (phase 4). Repo detail shows real status only, and the init screens are labelled as a preview.
