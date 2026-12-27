import { expect, test } from "vitest";
import type { CiReport, Repo } from "../model";
import { nextStep } from "./nextStep";

const clean = {
  problem: null,
  headSha: "abc",
  detached: false,
  dirty: { files: 0 },
  ahead: 0,
  behind: 0,
  remote: { name: "origin" },
} as unknown as Repo;

const repo = (change: Partial<Repo>) => ({ ...clean, ...change });

test("says what needs doing, most pressing first", () => {
  const messy = repo({ dirty: { files: 2 } as Repo["dirty"], ahead: 1 });
  expect(nextStep(messy)).toMatchObject({ group: "todo", what: "2 files not committed yet" });
  expect(nextStep(messy, { state: "failing" } as CiReport).action).toBe("See what failed");
  expect(nextStep(repo({ ahead: 1 })).what).toBe("1 commit not pushed yet");
  expect(nextStep(repo({ behind: 3 })).action).toBe("Pull");
  expect(nextStep(repo({ ahead: null })).action).toBe("Push");
});

test("leaves a finished repo alone", () => {
  expect(nextStep(clean).group).toBe("done");
  expect(nextStep(repo({ remote: null, ahead: null }))).toMatchObject({
    group: "local",
    action: "Publish to GitHub",
  });
});
