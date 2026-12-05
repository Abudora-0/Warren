import { BurrowMap } from "../screens/BurrowMap";
import { CommitDetail } from "../screens/CommitDetail";
import { FirstRun } from "../screens/FirstRun";
import { InitChoose } from "../screens/init/InitChoose";
import { InitDetails } from "../screens/init/InitDetails";
import { InitDone } from "../screens/init/InitDone";
import { RepoDetail } from "../screens/RepoDetail";
import { Settings } from "../screens/Settings";
import { useRouter, type Route } from "../state/router";
import { TitleBar } from "./TitleBar";
import "./App.css";

function Screen({ route }: { route: Route }) {
  switch (route.screen) {
    case "firstRun":
      return <FirstRun />;
    case "map":
      return <BurrowMap />;
    case "repo":
      return <RepoDetail key={route.repoId} repoId={route.repoId} />;
    case "commit":
      return <CommitDetail key={route.sha} repoId={route.repoId} sha={route.sha} />;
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

  return (
    <div className="app">
      <TitleBar />
      <main className="app__screen">
        <Screen route={route} />
      </main>
    </div>
  );
}
