import { beforeEach, describe, expect, it } from "vitest";
import { parentOf, useRouter } from "./router";

const back = () => {
  const { route, from, go } = useRouter.getState();
  const to = parentOf(route, from);
  if (to) go(to);
  return useRouter.getState().route;
};

describe("back", () => {
  beforeEach(() => useRouter.setState({ route: { screen: "map" }, from: null }));

  it("goes up from a commit to its repo, then to the list", () => {
    useRouter.getState().go({ screen: "commit", repoId: "a", sha: "1" });
    expect(back()).toEqual({ screen: "repo", repoId: "a" });
    expect(back()).toEqual({ screen: "map" });
  });

  it("returns from Settings to the screen it was opened from", () => {
    const { go } = useRouter.getState();
    go({ screen: "publish", repoId: "a" });
    go({ screen: "settings" });
    go({ screen: "guide" });
    expect(back()).toEqual({ screen: "publish", repoId: "a" });
  });

  it("has nowhere to go from the list", () => {
    expect(parentOf({ screen: "map" }, null)).toBeNull();
  });
});
