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


## Phase 4: init

- **Checking changes nothing.** What the first commit would hold is worked out with a throwaway git folder in the temp folder, so nested ignore files count and nothing is written into the chosen folder.
- **Refused folders.** Whole drives, anything holding the user profile, Windows itself, the program and app data folders, and anything inside `.git`.
- **A Continue button** was added to the folder check card. The canvas jumps straight from browsing to details, which would skip past the results.
- **Existing files.** A `.gitignore` is kept by default, or the template is added to the end. A README of any kind is left alone: appending to it is not offered, as there is nothing sensible to add.
- **Templates** all keep `.env` files out except "None", which only lists the files Windows scatters around.
- **Only steps that will run are listed.**
- **Identity** is checked after `git init` and before any file is written. It is saved for the new repo unless "every repo" is ticked.
- **Failures** undo nothing. "Try again" carries on in the same folder. "Remove .git" is offered only for a `.git` that Warren made since it started and that holds no commits.
- **Repos a scan would not reach** (outside the watched folders, too deep, or inside another repo) are added as watched folders, otherwise the next scan would drop them.
- **Dropping** a folder works anywhere on the choose screen.

## Phase 5: message editing

- **Older pushed commits are refused.** Only the newest commit can be reworded once pushed, behind a checkbox, and a second one on main or master. Rewriting more pushed history is out of scope.
- **Undo moves the branch with `reset --soft`**, not the `--hard` in the spec. Warren first checks that both tips hold the same files, so nothing in the working tree or index needs to change.
- **"Nothing newer exists"** is checked with a second ref, `refs/warren/result/<branch>/<time>`, that records where each rewrite left the branch. It survives restarts, and several rewrites unwind newest first. The latest 20 per repo are kept.
- **Rewording older commits** is git's own interactive rebase. Settings that would make it do more (autosquash, update refs, autostash and similar) are switched off for that one command. Merges in the way, shallow roots and uncommitted changes to tracked files are refused. Stashing is not offered.
- **Amending the newest commit** changes only the message (`--amend --only`). It is refused while anything is staged, as the spec asks.
- **Committer.** Kept when all rewritten commits share one, even if it is not you. When they differ, git cannot keep each, so Warren asks first. Authors and author dates always stay.
- **Signatures** are not preserved unless git signs commits automatically. Branches and tags that still point at old commits are listed. Neither blocks.
- **Hooks run** during a rewrite. If one fails, the branch is put back. If one changes the message, Warren says so.
- **Pushing** after a rewrite is left to you.
- **Trailer patterns** match whole lines, ignoring case, with `*` for any text. The subject is never flagged. The defaults lean on tool addresses, so people such as Claude Dupont or Devin Raider are left alone. Patterns already saved in Settings are not replaced.
- **"Warn before rewriting history"** asks once more before rewording unpushed commits. Pushed ones always need the checkboxes.

## Phase 6: polish

- **One switch for the tray.** "Start with Windows" adds the sign-in entry and the tray icon. While it is on, closing the window hides it, and Quit is in the tray menu. While it is off, closing quits as before.
- **Sign-in entry** is a value under the user's `Run` key, written with `reg.exe` so no registry package is needed. It is rewritten at each launch while the switch is on, in case the program moved. `WARREN_RUN_KEY` points it elsewhere for testing, and the unit test uses a temporary key of its own.
- **Watching continues in the tray**, the same as with the window open. "Watch files in real time" turns it off.
- **One instance.** `tauri-plugin-single-instance` was added, agreed beforehand. Opening Warren again brings back the running window.
- **Escape** goes up one level. It does nothing while typing in a field or while an init is running, and it never throws away an edited commit message.
- **Arrow keys only move focus** in lists. Enter opens.
- **F5 and Ctrl+R rescan** instead of reloading the page.
- **Frontend tests** cover StatusDot, Timeline and DiffView with Vitest, Testing Library and jsdom, agreed beforehand.
- **End to end test.** One Playwright test attaches to the debug app through WebView2's debugging port, so no browser is downloaded. `@types/node` was added to type-check it, agreed beforehand.
- **Test isolation.** The test gives Warren its own data folder, git config and webview profile. `WARREN_SUGGESTED_ROOTS` replaces the folders offered on first run, because the usual list would include real project folders.
- **Installer** is NSIS for the current user. It fetches the WebView2 runtime only if the PC does not have it. Uninstalling also removes the sign-in entry. It is not code signed, so Windows SmartScreen will warn.
- **App icons** from the earlier phases already held every size from 16 to 256 px.

## Phase 7: testing fixes

- **Long paths.** Every git command runs with `core.longpaths=true`. Without it git skips files whose path is over 260 characters, so a changed repo looked clean.
- **Reads arrive in order.** The detail screen numbers each read of changes and history. An answer is used only if nothing newer has been answered, and opening another repo drops anything still in flight. Before this, a watcher refresh could leave the tick boxes out of step with git.
- **Saves are queued.** Settings are written one at a time, each with the latest values, so quick typing in the patterns box ends up saved exactly as shown.
- **First run can recover a bad git path.** The "git is not ready" screen has a "Find automatically" button that clears a saved path.
- **A missing folder** on the new repo screen says it does not exist, instead of an operating system error code.

## GitHub sign-in (phase 7 of docs/V1_1_PLAN.md)

- **Device flow.** The person is shown a code, GitHub opens in the browser, and Warren polls in the background at the pace GitHub asks for (`slow_down` adds five seconds). No local web server and no client secret are needed. The scope is `repo`.
- **The client id is not in the repo.** It comes from `WARREN_GITHUB_CLIENT_ID`, at build time or at run time. Until one is set, Settings says sign-in is not set up. Registering the GitHub app is left to the owner.
- **Tokens live in Windows Credential Manager** under the service name "Warren GitHub". SQLite keeps only the account (login, name, host, scopes). A token is never written to a file, a log, a URL or an error message. If the account row cannot be saved, the token is deleted again.
- **Signing out forgets the token on this PC.** GitHub cannot be told to revoke it without a client secret, so the Settings text says where to do that on github.com.
- **Offline switch.** `Work offline` refuses every network feature up front, and turning it on ends a sign-in that is waiting. A signed-out Warren makes no requests at all.
- **The sign-in page is opened only if it is on the GitHub that was asked.** The address GitHub returns must start with the configured web address, and the page can only be reopened for the sign-in in progress.
- **Events instead of polling from the screen.** The start command returns the code, and `github:signed-in` or `github:sign-in-failed` follows. This differs from the plan's poll command and needs fewer round trips.
- **Dependencies.** `ureq` for HTTP, with the Windows TLS stack (SChannel) rather than rustls, which would have pulled in a bundled C crypto library. `keyring` 3 for Credential Manager, because 4 changed to a store plug-in design. The browser opens with `explorer`, as for the git download page, so `tauri-plugin-opener` was not needed.
- **Tests never reach GitHub.** A fake server on a local port plays GitHub, and the token test uses a Credential Manager service of its own.

## Fetch, pull and push (phase 8 of docs/V1_1_PLAN.md)

- **Fetch, Pull and Push sit on the repo screen**, with counts on Pull and Push. Pull is `--ff-only` and never merges or rebases. A branch that has diverged gets a plain message and nothing changes. Push never forces, and the first push of a branch sets its upstream.
- **Which sign-in git uses.** By default git's own credentials, as before. Warren's GitHub sign-in is used only for a repo whose remote is https on that account's host, and only after the person picks the account for that repo ("Sign in with" on the repo screen). Signing out hands those repos back to git. The choice is kept per repo in SQLite.
- **The token never touches a command line.** It travels in the environment of the one git process, and a one-line credential helper passed with `-c` answers only for that host. `credential.helper` is cleared first so no other helper runs. The plan wanted a hidden `--askpass` mode of Warren's own exe, but a `-c` helper reaches the same result with no second entry point. Error text has logins and the token stripped before it is shown.
- **Nothing ever waits for a person.** `core.askPass` is emptied, `GCM_INTERACTIVE=never` is set, and ssh runs with `BatchMode=yes` on top of any configured ssh command. A remote that needs a prompt fails with a plain message instead of hanging.
- **Cancel kills the git process.** The runner polls a flag and kills the child, and the command reports `cancelled`, which the screen does not treat as a failure. The timeout for network commands is five minutes.
- **One thing per repo at a time.** A second press while one is running is refused. Only a pull takes the global write lock, because only it changes files, so a long fetch or push never blocks commits elsewhere.
- **Fetch all** fetches every repo with a remote, three at a time, and reports fetched, failed (with each reason), skipped and stopped. A repo someone is already fetching by hand is skipped.
- **Offline.** Any remote with a host is refused while Work offline is on. A remote that is a folder on disk is not network and still works.
- **Not built:** auto fetch of the open repo (optional in the plan, off by default anyway). There is no byte progress, since `--quiet` keeps output small and the screen shows "Fetching origin" with Cancel.
- **Tests** use local bare repos as remotes: first push, fetch then pull, a diverged pull, a rejected push, a cancelled process, and the credential helper answering only for its own host.

## Publish a repo (phase 9 of docs/V1_1_PLAN.md)

- **Publish works on a repo that exists.** It needs at least one commit, a branch and no remote. Two ways in: a "Publish to GitHub" button on the screen of any local-only repo, and the init screen's "Publish to GitHub after" box, which turns the finished screen's main button into Publish. The plan folded it into init's own run, but a separate step keeps init's undo story simple and gives both entries one screen.
- **The screen shows every step first.** Account, owner (the account itself or one of its organisations), name, description, private by default. "What Warren will run" lists the API call with its body, `git remote add origin` and `git push --set-upstream`, as they will run.
- **Pre-flight looks at the whole history, not just the folder,** because the whole history is what goes up. It lists files ever added whose names suggest secrets (`.env` but not `.env.example`, key and certificate files, `id_rsa` and friends, `credentials.json`, service account files), and any file over 100 MB. A secret deleted in a later commit is still found. Secrets need a ticked box. Public needs one too, with its own louder notice. A file over GitHub's limit blocks Publish, since the push would fail after the repo was made. The name hint is a guess, not a scan of contents, and the screen says so by wording it as "look like".
- **Order of work.** Create the repo, add the remote, remember the account for the repo, push. An error before the repo exists leaves nothing changed. Name taken, no rights in the organisation (including OAuth app restrictions, with GitHub's own words shown), and a refused sign-in each get a plain message and the form stays open.
- **Repo created but the push failed** keeps the new remote and the account choice and shows "Retry push", which is the ordinary push. Nothing is ever deleted, on GitHub or on disk.
- **The address GitHub returns is checked.** The remote is added only if its address starts with the configured GitHub address, as with the sign-in page, so a strange answer cannot point `origin` somewhere else.
- **The token is used the same way as in phase 8:** in the environment of the one git process, never on a command line or in the remote's address.
- **Not built:** choosing a template repo, adding a licence or README on GitHub's side (the repo is created empty so the push cannot clash), teams and topics.
- **Tests.** The create call is tried against the fake GitHub for a personal account and an organisation, name taken, no rights, refused sign-in, an address on another site and a server error. A full run from a plain repo goes through a local bare repo standing in for GitHub's git side, and the push-failed case uses the fake alone. Pre-flight tests cover secrets deleted from history, a large file in history, and every reason a repo cannot be published.

## Push after a rewrite (phase 10 of docs/V1_1_PLAN.md)

- **Where it lives.** After a reword, the notice that offers Undo also offers "Push with force-with-lease" when the old commits are on a remote and the new ones are not. The backend works it out from the same backup and result refs that decide whether Undo is allowed, so the push is only offered for the latest rewrite, and only while the branch is still where that rewrite left it.
- **Never plain `--force`.** The push is `git push --force-with-lease=<ref>:<sha> <remote> refs/heads/<branch>:<ref>`, with the sha being the remote branch as Warren last saw it. If the remote moved since the last fetch, git refuses, Warren says so in plain words and nothing changes. The refspec has no `+`.
- **Warren refuses before git does in one more case.** If the remote branch holds commits the old version of the branch did not have (fetched, but not yours), Warren will not overwrite them even though the lease would hold. It tells you to fetch and merge or rebase in a terminal. Warren only ever replaces commits that were in your own old tip.
- **No force when none is needed.** If only unpushed commits were reworded, the new tip follows the remote's, and the notice offers nothing special: a normal push works and the lease code sends a plain push.
- **Confirmations.** A ticked box ("I understand this replaces commits on the remote") first, then a second confirmation on `main`, `master` and the repo's default branch, as the spec asks. The command checks both again, so a caller cannot skip them.
- **Same rules as every network action.** The offline switch, the account chosen for the repo, one operation per repo at a time, Stop, and the global write lock (nothing can change the branch between working out the push and making it).
- **Undo after a push** still works. It moves the local branch back and says the remote will keep the new commits. Warren does not undo a push on the remote.
- **Tests.** A successful lease push, the remote moving after the lease was read (remote left alone), fetched commits that are not yours (refused), a rewrite of unpushed commits only (plain push), a rewrite that is no longer the latest, and a branch with no upstream. The detail store has tests for sending the confirmations and showing a refusal.

## CI and release status (phase 11 of docs/V1_1_PLAN.md)

- **Read only, and only for a repo with an account.** Warren asks GitHub about a repo only if an account resolves for it (see the multi-account section below; phase 11 first required a manual pick). A repo with a signed-in host but no matching account shows "Choose an account above" and sends nothing. Signing out clears everything it learned.
- **What is asked.** Per repo, four GET requests: check runs and commit statuses for the branch tip as the remote names it (the commit itself when HEAD is detached), the latest release, and the last 30 workflow runs on the branch. A branch that was never pushed is not asked about. The existing `repo` scope already covers reading checks on private repos, so no new permission is requested.
- **How it adds up.** A failed, timed out or startup-failed run or status makes the repo Failing. Otherwise anything queued or in progress is Running, otherwise anything passed is Passing, otherwise None. Cancelled, skipped, neutral and stale runs say nothing about the code and are not counted. An old commit status that is "pending" with no statuses at all is ignored, because GitHub reports that for a commit nothing has run on. A repo GitHub will not show to this sign-in is Unavailable, with a sentence saying so, not an error.
- **On the map and in the list.** CI can only make a repo look worse: failing shows as Failed (rose), running shows as Needs attention when nothing else already does. Local-only repos and repos git cannot read are never changed. Every state has words next to it ("CI failing", "CI running"), never colour alone. `RepoStatus::Failed` stays unused by Rust; the screens combine it with the local status, so the local scan stays free of network results.
- **Timeline badges and chips.** The open repo's header gets a release chip, and a row with the CI result, the names of up to five failed checks, "Check again", "Actions on GitHub" and "Releases". Commits get a "CI passed", "CI failed" or "CI running" badge. The branch tip uses the full answer; older commits use their workflow run, which means checks reported by tools other than GitHub Actions only show on the tip.
- **Budget.** The open repo refreshes every minute while the window is visible and when its head or ahead count changes. Every other repo is looked at on start and then every 10 minutes, one after another. Each answer is kept in memory with its ETag, and the next request carries `If-None-Match`, so an unchanged answer comes back as a 304, which GitHub does not count against the rate limit. Answers are kept per account, so one sign-in never reuses what another was shown, and they are not written to disk.
- **Rate limits.** A 403 or 429 that carries `x-ratelimit-remaining: 0`, a `Retry-After`, or says "rate limit" stops all CI requests until the reset time (or the wait GitHub asked for, or a minute if it said nothing). The screens keep the last results and say when Warren will ask again. A 403 without those signs means the sign-in cannot see the repo, so it is Unavailable.
- **Offline.** Nothing is asked while Work offline is on, and "Check again" is disabled. A request that cannot reach GitHub keeps the old result and says it could not check.
- **Opening GitHub pages.** "Actions on GitHub" and "Releases" open `<web>/<owner>/<repo>/actions` or `/releases` in the browser. The address is built in Rust from the repo's own remote, from two fixed page names, so the screen cannot ask for another address.
- **Not built:** failing check log excerpts, re-running a workflow, notifications when a repo starts failing, checks beyond the first 100 per commit, and a setting to turn CI status off (it is already off for a repo until you choose an account).
- **Also fixed:** a selected filter pill went blank while the mouse was over it, because the hover rule beat the pressed rule.
- **Tests.** Recorded answers for passing, failing, running, no checks, older commit statuses, unavailable (403 and 404), a refused sign-in, rate limits (primary with a reset time, secondary with Retry-After), ETag reuse and its 304, and answers kept apart per account. The command checks which branch is asked about and which pages can be opened. Screens are tested for failing outranking local state, running only upgrading in-sync repos, CI never changing local-only repos, badges in words, and the store's limit, offline and error handling.

## Multi-account (phase 12 of docs/V1_1_PLAN.md)

- **Resolution order.** For each repo Warren picks one account: the choice stored for the repo, else the account an SSH alias is mapped to in Settings, else the single account on the remote's host whose login equals the remote's owner (case-insensitive). Otherwise git uses its own sign-in. The decision lives in `github/resolve.rs` and is shown on screen in words ("test-amy matches the repo's owner").
- **Automatic is not the same as Git's own.** The picker has Automatic, Git's own and each usable account. Git's own is stored as `own` and means never use a Warren sign-in for this repo, even if the owner matches. Automatic stores nothing. A stored account that was signed out falls back to the rules above.
- **This changes a phase 8 rule.** Phase 8 used Warren's token only where the user picked an account. Now an owner match applies a token to fetch, pull and push over https without a pick. It is limited to https, to the host the account belongs to, and to repos whose owner is that very login. Organisation repos and anyone else's repos stay with git until the user chooses. Choosing Git's own turns it off per repo.
- **Tokens still travel narrowly.** A token goes to git only over https to the host it belongs to (`may_carry_token`). SSH remotes use git's own keys. Warren does not manage SSH keys.
- **SSH aliases.** Settings has an editor that maps a host name from the person's ssh config (such as `github-work`) to an account. The alias is trimmed, lowercased and limited to letters, digits, dots, dashes and underscores. It is stored in a small table, and signing out an account removes the aliases that pointed at it. An alias remote cannot carry a token, so its account is used to read CI status only.
- **CI for ssh remotes.** CI and release status now work for ssh remotes and mapped aliases, because reading them goes to the GitHub API and needs no git login. The CI row says which account it read as.
- **Wrong-account errors.** A 403 ("denied to") is no longer reported as a network problem. With a signed-in account the message names it and says the repo may belong to another account. "Repository not found" says GitHub hides private repos from accounts without access. An SSH "Permission denied (publickey" says the key may belong to another account and that Warren does not manage keys.
- **Not built:** per-account SSH key management, rewriting the user's ssh config, and choosing an account per remote when a repo has several.
- **Tests.** Resolver cases (owner, org, choice over owner, stale choice, alias, alias with no account, folder remote, custom port, alias names), the token rule, the alias table (including cleanup on sign-out and `own`), and the error wording. The frontend tests cover the alias actions, re-resolving after each choice and the notes shown. Checked in the real debug app with a fake GitHub and two accounts: the owner picked each account, a wrong manual pick showed Unavailable and named the account, an org repo kept git's own sign-in, and an aliased ssh repo read CI as the mapped account.

## Hardening and the 1.1.0 release (phase 13 of docs/V1_1_PLAN.md)

- **Token review.** The token is read from Credential Manager only when a request needs it. It reaches git in the environment of that one process, through a credential helper scoped to the account's host, and never in the arguments (a test checks the arguments). It never goes to the frontend, the cache or the settings file. The sign-in types print `***` for their secrets even in a panic or a failed assert, because their `Debug` is written by hand.
- **Scrubbing moved to the source.** Git's error text is cleaned where it is made (`git/redact.rs`, called from the runner), so every command is covered, not only the network ones. It removes `user:secret@` from URLs and masks GitHub tokens by shape (`ghp_`, `gho_`, `ghu_`, `ghs_`, `ghr_` and `github_pat_`). Network calls also remove the exact token. A test pushes to a remote whose hook prints a token and a login, and checks the message.
- **Git tracing is off for network calls.** `GIT_TRACE`, `GIT_TRACE_CURL`, `GIT_TRACE_PACKET`, `GIT_TRACE_SETUP`, `GIT_TRACE2` and `GIT_CURL_VERBOSE` are removed from the environment of those calls, since a person's shell may have them set and they can write request headers out.
- **Known limits.** A process running as the same Windows user can read another process's environment, so the token is visible to that user's own programs during a network call, and to hooks the repo runs on push. It is never in a process listing or a file. Windows crash dumps can contain memory, and Warren cannot prevent that. Warren writes no log files; the few messages it prints to stderr go through the same scrubbing.
- **Bad networks.** The HTTP client has tests for a closed port, a server that never answers (ends at the timeout) and an answer that is not JSON (a captive portal page). None of them can show the token, and each ends in a plain sentence.
- **Offline.** Every network command in the backend checks the switch first. On screen, Fetch, Pull, Push, Fetch all, Publish, sign-in, Check again and the force-with-lease push are all disabled with "Working offline". The lease push was the one that was not.
- **Version.** 1.1.0 (unchanged by the work below, since 1.1.0 was not released yet) in `package.json`, `tauri.conf.json` and `Cargo.toml`.
- **Not done.** Code signing, an updater, and a check against real GitHub (the sign-in needs a registered OAuth app, which only the owner can create). The installer must be built with `WARREN_GITHUB_CLIENT_ID` set, or sign-in will say it is not set up.

## Installer, updates and the last extras

- **Branded installer.** The side and header pictures are drawn from the logo, the theme colours and Poppins by `scripts/installer-art.mjs`, and checked in as bitmaps because NSIS takes nothing else. The installer also carries publisher, homepage and copyright.
- **Updates ask first.** The owner chose a look at start with a question before installing. The look can be switched off, does nothing offline, and is quiet when it fails. This is the one request Warren makes without being asked, and it changes the earlier rule that a signed-out Warren sends nothing.
- **Only signed releases install.** Tauri's updater checks the download against a public key built into the app. The private key stays with the owner, outside the repo. A build made without a key does not look for updates at all. The release script puts the public key into the build from `warren.key.pub`.
- **Updating waits.** Installing closes Warren, so it is refused while a fetch, pull, push or commit is under way.
- **Copies from 0.1.0 cannot update themselves.** They have no updater. Their owners install 1.1.0 by hand once.
- **Notifications on a change only.** A Windows notification is sent when a repo's checks go from something else to failing while Warren runs, never for what was already failing at start. Checks are read every 10 minutes in the background, so a notification can be that late.
- **Logs.** "Show log" is for GitHub Actions checks. GitHub redirects the log to its storage, and the token is not sent there (a test checks it). Only the end of the stream is kept, and the excerpt is the lines around the last `##[error]`, scrubbed like git's text.
- **Re-run.** "Re-run failed jobs" calls GitHub's endpoint for the whole workflow run. It is the only thing in the CI section that changes anything on GitHub.
- **Off switch.** "Show checks and releases" off means no check requests at all, and clears what was learned.
- **Space.** The release script keeps only the newest installer and runs `cargo clean` afterwards. The next build is slower for it.
- **Still not done.** Code signing of the installer, clicking a notification to open the repo, logs for checks from other CI services, and a run against real GitHub.
