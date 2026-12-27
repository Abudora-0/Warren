import { useEffect } from "react";
import { ErrorBoundary } from "../components/ErrorBoundary";
import { UpdateBanner } from "../components/UpdateBanner";
import { BurrowMap } from "../screens/BurrowMap";
import { ChangesDetail } from "../screens/ChangesDetail";
import { CommitDetail } from "../screens/CommitDetail";
import { FirstRun } from "../screens/FirstRun";
import { Guide } from "../screens/Guide";
import { InitChoose } from "../screens/init/InitChoose";
import { InitDetails } from "../screens/init/InitDetails";
import { InitDone } from "../screens/init/InitDone";
import { Publish } from "../screens/Publish";
import { RepoDetail } from "../screens/RepoDetail";
import { Settings } from "../screens/Settings";
import { useAccounts } from "../state/accounts";
import { useCi } from "../state/ci";
import { useSync } from "../state/sync";
import { useUpdates } from "../state/updates";
import { useDetail } from "../state/detail";
import { useRepos } from "../state/repos";
import { useRouter, type Route } from "../state/router";
import { NavRail } from "./NavRail";
import { useShortcuts } from "./shortcuts";
import { TitleBar } from "./TitleBar";
import "./App.css";

function Screen({ route }: { route: Route }) {
  switch (route.screen) {
    case "loading":
      return (
        <p className="app__loading muted" role="status">
          Waking up the burrow
        </p>
      );
    case "firstRun":
      return <FirstRun />;
    case "map":
      return <BurrowMap />;
    case "repo":
      return <RepoDetail key={route.repoId} repoId={route.repoId} />;
    case "commit":
      return <CommitDetail repoId={route.repoId} sha={route.sha} />;
    case "changes":
      return <ChangesDetail key={route.repoId} repoId={route.repoId} path={route.path} />;
    case "initChoose":
      return <InitChoose />;
    case "initDetails":
      return <InitDetails />;
    case "initDone":
      return <InitDone />;
    case "publish":
      return <Publish key={route.repoId} repoId={route.repoId} />;
    case "guide":
      return <Guide />;
    case "settings":
      return <Settings />;
  }
}

export function App() {
  const route = useRouter((s) => s.route);
  const boot = useRepos((s) => s.boot);
  const bootAccounts = useAccounts((s) => s.boot);
  const bootSync = useSync((s) => s.boot);
  const startCi = useCi((s) => s.start);
  const loadResolved = useSync((s) => s.loadResolved);
  const lookForUpdate = useUpdates((s) => s.look);
  // Who speaks for a repo changes with sign-ins, aliases and remotes, not with every scan.
  const accountsKey = useAccounts((s) => s.accounts.map((a) => a.id).join(","));
  const aliasesKey = useAccounts((s) => JSON.stringify(s.aliases));
  const remotesKey = useRepos((s) =>
    s.repos.map((r) => `${r.id}|${r.remote?.host}|${r.remote?.owner}`).join(";"),
  );

  const open = useDetail((s) => s.open);
  // Moving between the screens of one repo keeps it loaded and watched.
  const openId = ("repoId" in route && route.repoId) || null;
  useShortcuts();

  useEffect(() => {
    void boot();
    void bootAccounts();
    void bootSync();
    startCi();
    void lookForUpdate(false);
  }, [boot, bootAccounts, bootSync, startCi, lookForUpdate]);

  useEffect(() => {
    void loadResolved();
  }, [loadResolved, accountsKey, aliasesKey, remotesKey]);

  useEffect(() => {
    void open(openId);
  }, [open, openId]);

  return (
    <div className="app">
      <TitleBar />
      <UpdateBanner />
      <div className="app__body">
        {route.screen !== "loading" && route.screen !== "firstRun" && <NavRail />}
        <main className="app__screen">
          <ErrorBoundary key={route.screen}>
            <Screen route={route} />
          </ErrorBoundary>
        </main>
      </div>
    </div>
  );
}
