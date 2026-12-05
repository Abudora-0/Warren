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

## Open for phase 2

- The folder picker needs `tauri-plugin-dialog`, which is not in the spec's dependency list.
- v1 has no accounts, so "which remote owner is you" (the `@handle` card) has to be inferred or left without the `@`.
