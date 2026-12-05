# Warren

All your repos, one home.

A local-first Windows app that finds every git repo on your PC, shows its state and history, and turns a plain folder into a repo without a terminal.

## Status

Phase 1 of 6 (scaffold) is done: every screen renders with static mock data. Nothing reads or changes real repos yet.

- Spec and build order: [docs/SPEC.md](docs/SPEC.md)
- Choices made along the way: [docs/DECISIONS.md](docs/DECISIONS.md)
- Visual reference: [docs/design/warren-design-directions.html](docs/design/warren-design-directions.html) (follow Direction D)

## Develop

Needs Node 20+, pnpm, Rust (MSVC toolchain) and the Visual Studio C++ build tools.

```powershell
pnpm install
pnpm tauri dev
```

`pnpm dev` runs just the web UI at http://localhost:1430.
