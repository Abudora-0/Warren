import { useEffect } from "react";
import { digIn, useInit } from "../state/init";
import { useRepos } from "../state/repos";
import { useRouter, type Route } from "../state/router";

export const SHORTCUTS = [
  { keys: "Ctrl+1", does: "Burrow map" },
  { keys: "Ctrl+2", does: "Repo detail" },
  { keys: "Ctrl+,", does: "Settings" },
  { keys: "Ctrl+N", does: "New repo from a folder" },
  { keys: "Ctrl+F", does: "Search repos" },
  { keys: "F5", does: "Scan watched folders again" },
  { keys: "Esc", does: "Go back" },
  { keys: "Ctrl+Enter", does: "Commit, or save a message" },
  { keys: "Arrow keys", does: "Move through lists" },
];

/** Where Escape leads from each screen. */
function parentOf(route: Route): Route | null {
  switch (route.screen) {
    case "commit":
    case "changes":
    case "publish":
      return { screen: "repo", repoId: route.repoId };
    case "initDetails":
      return { screen: "initChoose" };
    case "repo":
    case "settings":
    case "initChoose":
    case "initDone":
      return { screen: "map" };
    default:
      return null;
  }
}

function focusSearch() {
  useRouter.getState().go({ screen: "map" });
  // The map may only just be rendering.
  setTimeout(() => document.getElementById("repo-search")?.focus());
}

function rescan() {
  const { scans, scan } = useRepos.getState();
  if (scans === 0) void scan();
}

function actionFor(event: KeyboardEvent): (() => void) | null {
  const { route, lastRepoId, go } = useRouter.getState();
  const ctrl = event.ctrlKey && !event.altKey && !event.metaKey;
  const key = event.key.toLowerCase();
  const reload = key === "f5" || (ctrl && key === "r");

  // Reloading the page would only throw the screen away, so these never reach the webview.
  if (route.screen === "loading" || route.screen === "firstRun") return reload ? () => {} : null;
  if (reload) return rescan;

  // Leaving while a folder is being changed would hide how it went.
  const initBusy = useInit.getState().busy;
  if (key === "escape") {
    const typing = (event.target as Element).closest?.("input, textarea, select");
    const to = parentOf(route);
    return !typing && !initBusy && to ? () => go(to) : null;
  }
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
      return initBusy ? () => {} : digIn;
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
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
}
