# Warren

All your repos, one home.

A local-first Windows app that finds every git repo on your PC, shows its state and history, and turns a plain folder into a repo without a terminal.

## Status

All six phases of v1 are built. Warren finds the repos in your watched folders, shows their history and diffs, stages and commits, updates as files change, turns plain folders into repos, rewords commit messages with a backup and undo, and can wait in the tray. GitHub sign-in and publishing are planned for v1.1.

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

Build the installer, which lands in `src-tauri/target/release/bundle/nsis`:

```powershell
pnpm tauri build
```

The Rust build folder grows over time. To empty it:

```powershell
pnpm clean:rust
```
