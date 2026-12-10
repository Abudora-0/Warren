# Warren 1.1.0

Warren can now talk to GitHub. Everything from 0.1.0 still works the same. Apart from looking for a new version at start, Warren sends nothing until you sign in and act.

## What's new

**Sign in with GitHub.** Sign in from Settings with a code you approve in your browser. Your token is kept in Windows Credential Manager and nowhere else. Signing out forgets it on this PC.

**Fetch, pull and push.** Each repo gets Fetch, Pull and Push buttons, plus Fetch all on the map. Pull only fast-forwards, and push never forces. Every operation can be stopped, and none of them opens a prompt window or hangs.

**Publish a folder.** Turn a plain folder into a GitHub repo without a terminal. Warren shows what it will do first and warns about files over 100 MB and files whose names look like secrets, such as `.env`, before anything is sent.

**Push a reworded commit safely.** After you reword a commit that was already pushed, Warren can replace it on the remote with `--force-with-lease`. It refuses if the remote moved since you last fetched, or if it holds commits you don't have. It takes a ticked box, and a second confirmation on `main`, `master` and your default branch. Undo from the backup ref still works.

**CI and release status.** For repos on GitHub, the map, the list and the timeline show whether checks are passing, failing or running, and the latest release. A failing repo turns rose, with the names of the failed checks in text. Warren uses conditional requests so unchanged answers are free, and backs off when GitHub rate limits it.

**Several accounts.** Each repo uses the account that matches its owner, an SSH alias you mapped in Settings (such as `github-work`), or the account you pick. "Git's own" stays an option per repo. When an account is wrong for a repo, the error names it and says what to try.

**When a check fails.** Warren can send a Windows notification, show the end of the job's log with the error, and run the failed jobs again. Settings has a switch to turn checks off altogether.

**Updates.** Warren looks for a newer version when it starts and asks before installing it. Only releases signed by the project are accepted. You can switch the look off.

**A new installer.** It now carries Warren's own art.

**Work offline.** One switch turns every network feature off. Fetch, Pull, Push, Fetch all, Publish, sign-in, status checks, the update check and the force push are all disabled while it is on.

## Security

- Tokens reach git in the environment of one process, never in command lines, files, logs or the cache.
- Logins in URLs and GitHub tokens are removed from every git error message.
- Git's tracing switches are turned off for network calls, so request headers can't be written out.
- Warren writes no log files.

## Things to know

- **A repo you own now uses its matching account automatically** for fetch, pull and push over https. In earlier 1.1 builds, a token was used only where you picked the account. Organisation repos and other people's repos stay with git until you choose. Pick "Git's own" on a repo to turn it off.
- **SSH remotes use your SSH keys.** Warren does not manage keys. For SSH and alias remotes, the account is used only to read CI status.
- **Tested against a stand-in GitHub and local remotes.** Please report anything that behaves differently on the real thing.
- **From 0.1.0, install this one by hand.** Later versions can update themselves.
- **The installer is not code signed yet.** Windows SmartScreen may warn you. Choose More info, then Run anyway.
- Git 2.30 or newer must already be installed.

## Not in this release

Logs from CI services other than GitHub Actions, opening a repo from its notification, SSH key management, and code signing.

## Download

`Warren_1.1.0_x64-setup.exe`, about 4.2 MB, Windows only.
