import { useEffect } from "react";
import { digIn, useInit } from "../state/init";
import { useRepos } from "../state/repos";
import { parentOf, useRouter } from "../state/router";

export const SHORTCUTS = [
  { keys: "Ctrl+1", does: "All repos" },
  { keys: "Ctrl+2", does: "Repo detail" },
  { keys: "Ctrl+,", does: "Settings" },
  { keys: "Ctrl+N", does: "New repo from a folder" },
  { keys: "Ctrl+F", does: "Search repos" },
  { keys: "F5", does: "Scan watched folders again" },
  { keys: "F1", does: "Guide" },
  { keys: "Esc", does: "Go back" },
  { keys: "Alt+Left", does: "Go back" },
  { keys: "Ctrl+Enter", does: "Commit, or save a message" },
  { keys: "Arrow keys", does: "Move through lists" },
];

function focusSearch() {
  useRouter.getState().go({ screen: "map" });
  // The map may only just be rendering.
  setTimeout(() => document.getElementById("repo-search")?.focus());
}

function rescan() {
  const { scans, scan } = useRepos.getState();
  if (scans === 0) void scan();
}

function backAction(): (() => void) | null {
  const { route, from, go } = useRouter.getState();
  const to = parentOf(route, from);
  return to && !useInit.getState().busy ? () => go(to) : null;
}

function actionFor(event: KeyboardEvent): (() => void) | null {
  const { route, lastRepoId, go } = useRouter.getState();
  const ctrl = event.ctrlKey && !event.altKey && !event.metaKey;
  const key = event.key.toLowerCase();
  const reload = key === "f5" || (ctrl && key === "r");

  // Reloading the page would only throw the screen away, so these never reach the webview.
  if (route.screen === "loading" || route.screen === "firstRun") return reload ? () => {} : null;
  if (reload) return rescan;

  if (key === "escape") {
    const typing = (event.target as Element).closest?.("input, textarea, select");
    return typing ? null : backAction();
  }
  if (event.altKey && key === "arrowleft") return backAction();
  if (key === "f1") return () => go({ screen: "guide" });
  if (!ctrl) return null;
  switch (key) {
    case "1":
      return () => go({ screen: "map" });
    case "2": {
      const repoId = lastRepoId || (useRepos.getState().repos[0]?.id ?? "");
      return () => go({ screen: "repo", repoId });
    }
    case ",":
      return () => go({ screen: "settings" });
    case "n":
      return useInit.getState().busy ? () => {} : digIn;
    case "f":
      return focusSearch;
    default:
      return null;
  }
}

export function useShortcuts() {
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      // Something nearer the key has already used it.
      if (event.defaultPrevented) return;
      const action = actionFor(event);
      if (!action) return;
      event.preventDefault();
      action();
    };
    // The back button on the side of a mouse.
    const onMouse = (event: MouseEvent) => {
      if (event.button !== 3) return;
      event.preventDefault();
      backAction()?.();
    };
    window.addEventListener("keydown", onKey);
    window.addEventListener("mouseup", onMouse);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("mouseup", onMouse);
    };
  }, []);
}
