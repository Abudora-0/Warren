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
  | { screen: "guide" }
  | { screen: "settings" };

interface RouterState {
  route: Route;
  /** Where Settings or the guide was opened from, so Back can return there. */
  from: Route | null;
  lastRepoId: string;
  go: (route: Route) => void;
}

const isSideTrip = ({ screen }: Route) => screen === "settings" || screen === "guide";

export const useRouter = create<RouterState>((set) => ({
  route: { screen: "loading" },
  from: null,
  lastRepoId: "",
  go: (route) =>
    set((state) => {
      // Settings to guide and back still returns to the screen before both.
      const from = !isSideTrip(route) ? null : isSideTrip(state.route) ? state.from : state.route;
      return { route, from, ...("repoId" in route && { lastRepoId: route.repoId }) };
    }),
}));

/** Where Back and Escape lead from each screen. */
export function parentOf(route: Route, from: Route | null): Route | null {
  switch (route.screen) {
    case "commit":
    case "changes":
    case "publish":
      return { screen: "repo", repoId: route.repoId };
    case "initDetails":
      return { screen: "initChoose" };
    case "settings":
    case "guide":
      return from ?? { screen: "map" };
    case "repo":
    case "initChoose":
    case "initDone":
      return { screen: "map" };
    default:
      return null;
  }
}
