import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Fragment } from "react";
import { Logo } from "../components/Logo";
import type { Repo } from "../model";
import { useInit } from "../state/init";
import { useRepos } from "../state/repos";
import { useRouter, type Route } from "../state/router";
import "./TitleBar.css";

interface Crumb {
  label: string;
  to?: Route;
}

function crumbsFor(route: Route, repos: Repo[], initDone: boolean): Crumb[] {
  const repoName = (id: string) => repos.find((repo) => repo.id === id)?.name ?? "Repo";
  const home: Crumb = { label: "Burrow map", to: { screen: "map" } };

  switch (route.screen) {
    case "loading":
      return [];
    case "firstRun":
      return [{ label: "Welcome" }];
    case "map":
      return [{ label: "Burrow map" }];
    case "repo":
      return [home, { label: repoName(route.repoId) }];
    case "changes":
      return [
        home,
        { label: repoName(route.repoId), to: { screen: "repo", repoId: route.repoId } },
        { label: "changes" },
      ];
    case "commit":
      return [
        home,
        { label: repoName(route.repoId), to: { screen: "repo", repoId: route.repoId } },
        { label: route.sha.slice(0, 7) },
      ];
    case "initChoose":
    case "initDetails":
      return [{ label: "Cancel", to: { screen: "map" } }];
    case "initDone":
      return initDone
        ? [{ label: "Init complete" }]
        : [{ label: "Close", to: { screen: "map" } }];
    case "publish":
      return [
        home,
        { label: repoName(route.repoId), to: { screen: "repo", repoId: route.repoId } },
        { label: "Publish" },
      ];
    case "settings":
      return [{ label: "Settings" }];
  }
}

function WindowControls() {
  if (!isTauri()) return null;
  const appWindow = getCurrentWindow();

  return (
    <div className="window-controls">
      <button aria-label="Minimise" onClick={() => appWindow.minimize()}>
        <svg viewBox="0 0 12 12" aria-hidden="true">
          <path d="M2 6h8" />
        </svg>
      </button>
      <button aria-label="Maximise or restore" onClick={() => appWindow.toggleMaximize()}>
        <svg viewBox="0 0 12 12" aria-hidden="true">
          <rect x="2" y="2" width="8" height="8" rx="1.5" />
        </svg>
      </button>
      <button className="window-controls__close" aria-label="Close" onClick={() => appWindow.close()}>
        <svg viewBox="0 0 12 12" aria-hidden="true">
          <path d="M2.5 2.5l7 7M9.5 2.5l-7 7" />
        </svg>
      </button>
    </div>
  );
}

export function TitleBar() {
  const route = useRouter((s) => s.route);
  const go = useRouter((s) => s.go);
  const repos = useRepos((s) => s.repos);
  const initDone = useInit((s) => Boolean(s.report?.commit));
  const crumbs = crumbsFor(route, repos, initDone);

  return (
    <header className="titlebar" data-tauri-drag-region>
      <div className="titlebar__brand">
        <Logo size={26} />
        <span className="titlebar__wordmark">warren</span>
      </div>
      <nav className="titlebar__crumbs mono" aria-label="Breadcrumb">
        {crumbs.map(({ label, to }, index) => (
          <Fragment key={label}>
            {index > 0 && <span aria-hidden="true">/</span>}
            {to ? (
              <button onClick={() => go(to)}>{label}</button>
            ) : (
              <span className="titlebar__current">{label}</span>
            )}
          </Fragment>
        ))}
      </nav>
      <WindowControls />
    </header>
  );
}
