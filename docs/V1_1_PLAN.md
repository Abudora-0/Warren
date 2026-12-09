# Warren v1.1 plan

Status: proposal. Nothing here is built. It needs the decisions in section 9 before phase 7 starts.

Scope from the spec: GitHub sign-in, publish a folder (create the repo, add the remote, push), push/pull/fetch, CI and release status, multi-account.

## 1. Where v1 leaves us

What already exists and v1.1 plugs into:

- `git/runner.rs` runs every git command with `GIT_TERMINAL_PROMPT=0`, a timeout and no console window. It has `run_with_env`, which is the hook for credentials.
- `git/remote.rs` parses host, owner and repo, including SSH aliases such as `git@github-work:org/repo.git`, and strips credentials from URLs. Repos already carry `upstream`, `ahead`, `behind`, `remote` and `other_remotes`.
- `RepoStatus::Failed` and the rose status colour are reserved for CI, and the burrow map and legend already support them.
- The init details screen has a disabled "Publish to GitHub after (coming in v1.1)" checkbox. Settings has a "GitHub accounts: coming in v1.1" placeholder.
- The rewrite flow records `refs/warren/result/<branch>/<time>`, which is exactly the "expected" value a safe force push needs.
- There is no HTTP client, no secret storage and no network code. Both are new dependencies.

## 2. Principles that must keep holding

- Nothing touches the network until the user signs in or presses a network action. No request at startup for a signed-out user. No telemetry, no update checks.
- A "Work offline" switch in Settings stops every request and every fetch.
- Tokens live only in Windows Credential Manager. Never in SQLite, settings, logs, URLs, command lines or error text.
- No git command ever blocks on a prompt. A network command that needs credentials it does not have fails fast with a plain explanation.
- Nothing destructive without confirmation and an undo path. Warren never deletes a remote repo, even after a failed publish.
- Tests never talk to GitHub or use a real account.

## 3. Architecture

New backend modules, same rule as v1: commands stay thin, one module owns the logic.

```
src-tauri/src/
  github/
    client.rs      // blocking HTTP, 10 s timeout, ETag cache, rate limit headers, base URL override
    auth.rs        // device flow: request code, poll, sign out
    repos.rs       // create repo (user or org), look up a repo
    checks.rs      // check runs, combined status, latest release
    secrets.rs     // Credential Manager read/write (behind platform)
  git/
    network.rs     // fetch, pull --ff-only, push, force-with-lease, with credentials injected
    askpass.rs     // the answer side of GIT_ASKPASS
  commands/
    accounts.rs  network.rs  publish.rs  ci.rs
```

Credentials for git. For a GitHub HTTPS remote, Warren runs git with `credential.helper` cleared and `GIT_ASKPASS` pointing at Warren's own exe in a hidden `--askpass` mode. The token is passed to that one child process through an environment variable and handed to git when it asks. This keeps the token out of the URL, the command line and `.git/config`. For SSH remotes git uses the user's own agent and keys, with `BatchMode=yes` so it can never prompt. For other hosts, Warren sends no token and reports the failure plainly.

Data model additions (exported to TypeScript as before):

```rust
struct Account { id: String, host: String, login: String, name: Option<String>, scopes: Vec<String> }   // no token
struct CiStatus { state: Passing|Failing|Running|None, checked_at: i64, sha: String, url: Option<String> }
struct Release { tag: String, name: Option<String>, published_at: i64, url: String }
// Repo gains: account_id: Option<String>, ci: Option<CiStatus>, release: Option<Release>
// Settings gains: offline: bool, auto_fetch: bool (default off)
```

SQLite gets `accounts` (no secrets), `repo_prefs` (account choice per repo) and `ci_cache`.

Commands: `github_sign_in_start`, `github_sign_in_poll`, `github_sign_in_cancel`, `github_sign_out`, `list_accounts`, `set_repo_account`, `fetch_repo`, `pull_repo`, `push_repo`, `preview_publish`, `publish_repo`, `get_ci`, `get_release`. Events: `net:progress`, `repo:ci`.

## 4. Phases

Each phase ends with a working app, and the next one does not start until its acceptance passes.

### Phase 7: accounts and sign-in
- Device flow: show the one-time code, open the browser, poll with the server's interval and back off on `slow_down`. Cancel at any point.
- Store the token in Credential Manager. Show the account in Settings with sign out. Sign out deletes the token and tells the user how to revoke it on GitHub.
- Offline switch.
- Acceptance: sign in and out against a fake server, token never appears in logs or files, offline mode makes zero requests.

### Phase 8: fetch, pull, push
- Per-repo Fetch, Pull and Push on the detail screen. Pull is `--ff-only` only. If it cannot fast forward, say so and stop. No merge UI (out of scope).
- Push sets the upstream when there is none. Progress and a Cancel button that kills the process.
- "Fetch all" on the burrow map, bounded to a few at a time. Optional auto fetch of the open repo, off by default.
- Ahead and behind refresh after every network action.
- Acceptance: tested against local bare remotes, an unreachable remote fails within the timeout with a clear message, no prompt window ever appears.

### Phase 9: publish a folder
- Enable the init checkbox. After the first commit: create the repo (name, private by default, description, personal account or an org), add `origin`, push with upstream. The "What Warren will run" list shows the API call too.
- Also a "Publish" button for existing local-only repos.
- Pre-flight checks: files over 100 MB (already detected), obvious secret files such as `.env` and key files, and a louder warning when the repo will be public.
- Failure handling: name taken, no rights for the org, repo created but push failed. The last case keeps the new remote and offers "Retry push". Never auto-delete anything.
- Acceptance: full path from plain folder to a repo on the fake server, each failure above reproduced in a test.

### Phase 10: push after a rewrite
- After rewording a pushed commit, offer "Push with force-with-lease". It uses `--force-with-lease=<ref>:<sha it had before the rewrite>`, never plain `--force`.
- Same confirmations as the spec: explicit checkbox, and double confirmation on `main` and `master`.
- If the remote moved since, the lease fails and Warren explains it and changes nothing.
- Acceptance: rewrite, push, undo from the backup ref, and the remote-moved case.

### Phase 11: CI and release status
- Repos whose remote is on a signed-in host: latest check runs and commit status for HEAD (or the default branch), plus the latest release.
- Map to the status dot: any failing run turns the repo `Failed` (rose), running shows as needs attention, passing leaves it in sync. Always paired with text, never colour alone.
- Per-commit badges in the timeline, and a release chip in the header.
- Budget: only the open repo refreshes often. Others refresh on demand or slowly, using ETag conditional requests so unchanged answers are free. Back off when rate limited, pause when offline.
- Needs the checks and statuses read permissions.
- Acceptance: states for passing, failing, running, none and rate limited, driven by recorded fixtures.

### Phase 12: multi-account
- Several accounts, one token each. Each repo resolves its account from the remote host and owner, with a manual override per repo. SSH aliases such as `github-work` can be mapped to an account in Settings.
- Account picker in publish and push.
- Acceptance: two accounts, correct token chosen per repo, wrong-account errors explained.

### Phase 13: hardening and release
- Review pass for token handling: redaction in every error path, no token in process listings, crash and log files clean.
- Offline and bad network behaviour across every screen, empty and error states in the existing card style.
- Update README, DECISIONS and the installer. Bump to 1.1.0.

## 5. Testing

- A fake GitHub server in the test code (local port, `WARREN_GITHUB_API` and `WARREN_GITHUB_WEB` override the base URLs). It serves device flow, repo creation, check runs and releases from fixtures.
- Git operations run against local bare remotes, like the current fixtures.
- Playwright end to end: sign in, publish a folder, push a change, see a failing check, all against the fake server.
- Throwaway profile and credential target name per test, so the real Credential Manager is never touched.
- Parsers (checks, status, release, error bodies) get Rust unit tests from captured JSON.

## 6. Acceptance criteria for v1.1

1. A beginner goes from a plain folder to a repo on GitHub in under two minutes, with no terminal.
2. A signed-out user triggers no network traffic at all.
3. The token is never found in files, logs, command lines or error messages.
4. No prompt window appears and no network command hangs. Everything ends within its timeout or on Cancel.
5. A failing CI run shows as a rose repo with the reason in text.
6. A rewritten pushed commit can be pushed only with force-with-lease, and still undone from the backup ref.
7. Going offline turns every network feature off cleanly.
8. The UI keeps matching Direction D.

## 7. Dependencies (each needs your approval)

| Need | Proposal | Why |
|---|---|---|
| HTTP client | `ureq` with rustls | Small, blocking, fits the thread-per-task style already used. `reqwest` pulls in a lot more. |
| Secret storage | `keyring` (Windows native store) | Credential Manager without hand-written FFI. |
| Open the browser | `tauri-plugin-opener` | Official, needed for the sign-in page. |

Cost: TLS adds roughly 1 to 2 MB to the exe and some hundreds of MB to `target/`. The D drive is tight, so the release build would be cleaned after each installer build as now.

## 8. Risks

- **Scope breadth.** OAuth app tokens with the `repo` scope can read and write all of the user's repos. A GitHub App has fine-grained permissions but only reaches repos it is installed on, which is awkward for a tool that creates repos. See decision 1.
- **GitHub's own advice.** GitHub recommends the device flow only for constrained clients and suggests the web flow with PKCE for desktop apps. I could not confirm that PKCE works without a client secret for OAuth apps. A one hour spike settles it before phase 7.
- **Rate limits.** 5,000 requests an hour signed in, 60 unauthenticated. Hundreds of repos need the ETag and budget rules above.
- **Existing credential setups.** Users with Git Credential Manager or SSH keys already work in a terminal. Warren must not break that, so the sign-in token is used only where the user chooses it or Warren created the remote.
- **Force pushes** are the riskiest action in the plan. Phase 10 comes after fetch and push are proven, and uses lease checks only.

## 9. Decisions needed from you

1. **How to sign in.** Recommended: an OAuth app with the device flow and the `repo` scope. Simple for beginners, but broad access. The alternative is a GitHub App with narrower permissions and an install step. You must also register the app on GitHub yourself (Settings, Developer settings), and I embed its public client id.
2. **Dependencies.** Approve `ureq`, `keyring` and `tauri-plugin-opener`, or tell me which to drop.
3. **Credentials for existing repos.** Recommended: use the Warren sign-in only for repos Warren publishes, and let other repos keep using git's own credentials (with prompts disabled) unless you switch a repo over in its settings.
4. **Hosts.** GitHub only, as in the spec. GitLab and Bitbucket stay list-only.
5. **Auto fetch.** Recommended: off by default, optional for the open repo only.
