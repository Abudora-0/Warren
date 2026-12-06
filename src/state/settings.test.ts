import { expect, test, vi } from "vitest";
import { useSettings } from "./settings";

/** Saves wait here until a test lets them finish, in whatever order it likes. */
const saves = vi.hoisted(() => [] as { branch: string; finish: () => void }[]);
const stored = vi.hoisted(() => ({ branch: "" }));

vi.mock("../lib/ipc", () => ({
  api: {
    setSettings: ({ defaultBranch }: { defaultBranch: string }) =>
      new Promise<void>((resolve) =>
        saves.push({
          branch: defaultBranch,
          finish: () => {
            stored.branch = defaultBranch;
            resolve();
          },
        }),
      ),
  },
  errorMessage: String,
}));

const settle = () => new Promise((resolve) => setTimeout(resolve));

test("keeps the last change when saves would finish out of order", async () => {
  const first = useSettings.getState().update({ defaultBranch: "master" });
  const second = useSettings.getState().update({ defaultBranch: "main" });
  await settle();

  // Finish whatever is waiting, newest first, until nothing is left.
  while (saves.length) {
    saves.pop()!.finish();
    await settle();
  }
  await Promise.all([first, second]);

  expect(stored.branch).toBe("main");
});
