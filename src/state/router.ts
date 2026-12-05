import { create } from "zustand";

export type Route =
  | { screen: "firstRun" }
  | { screen: "map" }
  | { screen: "repo"; repoId: string }
  | { screen: "commit"; repoId: string; sha: string }
  | { screen: "initChoose" }
  | { screen: "initDetails" }
  | { screen: "initDone" }
  | { screen: "settings" };

interface RouterState {
  route: Route;
  lastRepoId: string;
  go: (route: Route) => void;
}

export const useRouter = create<RouterState>((set) => ({
  route: { screen: "firstRun" },
  lastRepoId: "ledger-app",
  go: (route) => set("repoId" in route ? { route, lastRepoId: route.repoId } : { route }),
}));
