import { useEffect } from "react";
import { BurrowMap } from "../screens/BurrowMap";
import { ChangesDetail } from "../screens/ChangesDetail";
import { CommitDetail } from "../screens/CommitDetail";
import { FirstRun } from "../screens/FirstRun";
import { InitChoose } from "../screens/init/InitChoose";
import { InitDetails } from "../screens/init/InitDetails";
import { InitDone } from "../screens/init/InitDone";
import { RepoDetail } from "../screens/RepoDetail";
import { Settings } from "../screens/Settings";
import { useDetail } from "../state/detail";
import { useRepos } from "../state/repos";
import { useRouter, type Route } from "../state/router";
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
      return <CommitDetail key={route.sha} repoId={route.repoId} sha={route.sha} />;
    case "changes":
      return <ChangesDetail key={route.repoId} repoId={route.repoId} path={route.path} />;
    case "initChoose":
      return <InitChoose />;
    case "initDetails":
      return <InitDetails />;
    case "initDone":
      return <InitDone />;
    case "settings":
      return <Settings />;
  }
}

export function App() {
  const route = useRouter((s) => s.route);
  const boot = useRepos((s) => s.boot);

  const open = useDetail((s) => s.open);
  // Moving between the screens of one repo keeps it loaded and watched.
  const openId = ("repoId" in route && route.repoId) || null;

  useEffect(() => {
    void boot();
  }, [boot]);

  useEffect(() => {
    void open(openId);
  }, [open, openId]);

  return (
    <div className="app">
      <TitleBar />
      <main className="app__screen">
        <Screen route={route} />
      </main>
    </div>
  );
}
