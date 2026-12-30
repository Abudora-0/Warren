<p align="center">
  <img src="assets/logo.svg" alt="Warren logo" width="128" height="128">
</p>

<h1 align="center">Warren</h1>

<p align="center">All your repos, one home.</p>

<p align="center">
  <a href="https://warren-git.vercel.app">Website</a> |
  <a href="https://warren-git.vercel.app/download">Download for Windows</a> |
  <a href="https://warren-git.vercel.app/docs">Docs</a>
</p>

<p align="center">
  <a href="https://github.com/Abudora-0/Warren/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/Abudora-0/Warren?color=a9d86e&labelColor=231a4a"></a>
  <img alt="Platform: Windows" src="https://img.shields.io/badge/platform-Windows-e6def5?labelColor=231a4a">
  <img alt="Tauri 2" src="https://img.shields.io/badge/Tauri-2-d6456b?labelColor=231a4a&logo=tauri&logoColor=white">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-backend-f2e3a4?labelColor=231a4a&logo=rust&logoColor=white">
  <img alt="React and TypeScript" src="https://img.shields.io/badge/React-TypeScript-a9d86e?labelColor=231a4a&logo=react&logoColor=white">
  <img alt="Local first" src="https://img.shields.io/badge/local-first-d9ceee?labelColor=231a4a">
  <img alt="PolyForm Noncommercial license" src="https://img.shields.io/badge/license-PolyForm%20Noncommercial-f2e3a4?labelColor=231a4a">
</p>

<p align="center">
  <b>English</b> |
  <a href="docs/i18n/README.ur.md">اردو</a> |
  <a href="docs/i18n/README.hi.md">हिन्दी</a> |
  <a href="docs/i18n/README.es.md">Español</a> |
  <a href="docs/i18n/README.zh-CN.md">简体中文</a> |
  <a href="docs/i18n/README.ar.md">العربية</a> |
  <a href="docs/i18n/README.fr.md">Français</a> |
  <a href="docs/i18n/README.pt-BR.md">Português</a>
</p>

Warren is a Windows app that finds every git repo on your PC and shows where each one stands. Open a repo to read its history, look at what changed and commit. It can also turn a plain folder into a repo, so none of this needs a terminal.

Everything stays on your machine. There is no telemetry. Warren reaches the network when you press Fetch, Pull, Push, Fetch all or Publish, sign in to GitHub, or have a repo with a signed-in account (to read its CI status). It also looks for a newer version once when it starts, which you can switch off in Settings. The Work offline switch stops all of it.

## What it does

Warren scans the folders you pick and lists each repo with its branch, whether it has uncommitted changes, how far it is ahead of or behind its upstream, and who owns the remote. An overview sorts them by what needs doing, and you can switch to a list or to a map with one circle per repo, grouped by owner. The list loads from a cache and refreshes behind it, so it opens fast.

Inside a repo you can read the commit history, see the files in each commit and view diffs. You can tick files, write a message and commit. If you change a file in a terminal or another editor, Warren notices within about two seconds.

For a folder that isn't a repo yet, Warren runs `git init`, adds a `.gitignore` from a template, writes a README and makes the first commit. It shows the commands first.

It can also reword commit messages, and it spots trailer lines that AI tools add so you can strip them. Every rewrite saves a backup ref first, and you can undo it. If the reworded commit was already pushed, Warren can replace it on the remote with a push that only works if the remote still holds what you last fetched. For repos on GitHub that you chose an account for, Warren shows the latest CI result and release, on the map, in the list and next to commits. Warren can sit in the tray while it watches your folders.

Signing in with GitHub lets Warren fetch, pull and push over https, publish a folder as a new repo, and read CI results. Each repo uses the account that matches its owner, an SSH alias you mapped in Settings, or the account you pick. Git's own sign-in stays an option per repo.

When a check fails, Warren can notify you, show the end of the job's log and run the failed jobs again. When a new version is out, it tells you and installs it if you say so.

It uses the git you already have installed. It does not bundle its own.

## How it works

<p align="center">
  <img src="assets/how-it-works.svg" alt="Warren finds git repos in your folders, reads their state with your own git, refreshes when files change, and keeps a backup before rewording a commit.">
</p>

1. Warren walks the folders you picked and looks for git repos. The results are cached in a SQLite database, which is why the list opens before the scan is done.
2. Everything it knows about a repo comes from running your own `git`, so what you see matches what the terminal would say.
3. A file watcher notices changes made in other programs and refreshes the repo.
4. Before it rewords a commit, Warren saves the old position as a backup ref under `refs/warren`. Undo goes back to it.
5. To sign in to GitHub you approve a short code in your browser. The token is stored in Windows Credential Manager and is never put on git's command line.

## Install

[Download the installer](https://warren-git.vercel.app/download) and run it. Git has to be installed already.

The installer isn't code signed yet, so Windows SmartScreen may warn you. Choose More info, then Run anyway.

## Getting started

The same steps are in the app under Guide (press F1).

1. Start Warren and pick the folder that holds your projects.
2. Open Settings and choose Sign in with GitHub. Your browser opens: type the code Warren shows and approve it.
3. Open a repo that is only on your PC and choose Publish to GitHub. For a plain folder, choose New repo first.
4. From then on, commit your work and press Push. Press Pull first when you move to another PC.

## Status

Version 1.2.0 is the current one. It has GitHub sign-in, fetch, pull and push, publishing a folder to GitHub, pushing a reworded commit with force-with-lease, CI and release status, and several GitHub accounts, each picked per repo from its owner, an SSH alias or your choice. Tokens live in Windows Credential Manager only and are scrubbed from every error. Syncing and publishing have been tested against a stand-in GitHub and local remotes, so please report anything that behaves differently on the real one.

- Spec and build order: [docs/SPEC.md](docs/SPEC.md)
- Choices made along the way: [docs/DECISIONS.md](docs/DECISIONS.md)
- Visual reference: [docs/design/warren-design-directions.html](docs/design/warren-design-directions.html) (follow Direction D)

## Develop

Needs Node 20+, pnpm, Rust (MSVC toolchain) and the Visual Studio C++ build tools.

```powershell
pnpm install
pnpm tauri dev
```

Run the Rust tests:

```powershell
pnpm test:rust
```

Tests use throwaway repos in the system temp folder. They also regenerate the TypeScript types in `src/bindings`.

Run the frontend tests:

```powershell
pnpm test
```

Run the end to end test, which builds the debug app and drives it through first run, scan, opening a repo and committing. It only sees throwaway folders. Quit Warren first, also from the tray, as only one can run.

```powershell
pnpm test:e2e
```

Signing in with GitHub needs the public client id of a GitHub OAuth app, which this repo does not ship. Register one under GitHub Settings, Developer settings, OAuth Apps, tick Enable Device Flow (the callback address is unused, any value works), then build or run with its id:

```powershell
$env:WARREN_GITHUB_CLIENT_ID = "your client id"
pnpm tauri dev
```

Without an id, Settings says sign-in is not set up in this build. For tests, `WARREN_GITHUB_WEB` and `WARREN_GITHUB_API` point Warren at a stand-in server, and `WARREN_SECRET_SERVICE` gives the stored tokens a name of their own.

## Release

Updates are signed, so make a key once, choose a password, and keep both safe. Without the key, installed copies cannot be updated.

```powershell
pnpm tauri signer generate -w "$env:USERPROFILE\.tauri\warren.key"
```

Then set the client id and run the release script. It builds the signed installer and `latest.json` into `release`, removes the older installer, deletes the build output and prints the command that publishes the release:

```powershell
$env:WARREN_GITHUB_CLIENT_ID = "your client id"
```

```powershell
.\scripts\release.ps1
```

`-Unsigned` builds an installer that never looks for updates, and `-KeepBuild` leaves the Rust build in place. The installer's pictures are drawn by `node scripts/installer-art.mjs`.

The Rust build folder grows over time. To empty it:

```powershell
pnpm clean:rust
```

## Landing page

The site in [site](site) is plain HTML, CSS and a little JavaScript, with no build step. To look at it locally:

```powershell
npx serve site
```

## Contributing

Bug reports, ideas and pull requests are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) explains how to send one, and the [code of conduct](CODE_OF_CONDUCT.md) applies to everyone taking part. Please report security problems the way [SECURITY.md](SECURITY.md) describes.

## License

Warren is released under the [PolyForm Noncommercial License 1.0.0](LICENSE). You can use, change and share it for free for noncommercial purposes. Selling it or using it commercially is not allowed.
