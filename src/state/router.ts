import { create } from "zustand";

export type Route =
  | { screen: "loading" }
  | { screen: "firstRun" }
  | { screen: "map" }
  | { screen: "repo"; repoId: string }
  | { screen: "commit"; repoId: string; sha: string }
  | { screen: "changes"; repoId: string; path?: string }
  | { screen: "initChoose" }
  | { screen: "initDetails" }
  | { screen: "initDone" }
  | { screen: "publish"; repoId: string }
  | { screen: "settings" };

interface RouterState {
  route: Route;
  lastRepoId: string;
  go: (route: Route) => void;
}

export const useRouter = create<RouterState>((set) => ({
  route: { screen: "loading" },
  lastRepoId: "",
  go: (route) => set("repoId" in route ? { route, lastRepoId: route.repoId } : { route }),
}));
