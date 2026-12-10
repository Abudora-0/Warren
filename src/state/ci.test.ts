import { beforeEach, expect, test, vi } from "vitest";
import type { CiAnswer, CiReport, Repo } from "../model";
import { useCi } from "./ci";
import { useRepos } from "./repos";
import { useSettings } from "./settings";

const calls = vi.hoisted(() => ({ ids: [] as string[], answer: null as unknown, fail: null as string | null, notified: [] as string[] }));

vi.mock("../lib/ipc", () => ({
  api: {
    refreshCi: async (id: string) => {
      calls.ids.push(id);
      if (calls.fail) throw new Error(calls.fail);
      return calls.answer;
    },
    notifyCiFailure: async (id: string) => void calls.notified.push(id),
  },
  errorKind: () => null,
  errorMessage: (error: unknown) => (error as Error).message,
}));

const report = (summary: string): CiReport => ({
  state: "failing",
  sha: "tip",
  summary,
  failing: [],
  commits: [],
  release: null,
  checkedAt: 1,
});
const answer = (patch: Partial<CiAnswer>): CiAnswer => ({ report: null, limitedUntil: null, ...patch });
const future = () => Math.floor(Date.now() / 1000) + 600;

beforeEach(() => {
  calls.ids = [];
  calls.fail = null;
  calls.notified = [];
  useCi.setState({ reports: {}, errors: {}, limitedUntil: null });
  useSettings.setState({ settings: { ...useSettings.getState().settings, offline: false, ciStatus: true } });
});

test("keeps the report GitHub gave for the repo", async () => {
  calls.answer = answer({ report: report("1 of 2 checks failed") });

  await useCi.getState().refresh("a");

  expect(useCi.getState().reports.a.summary).toBe("1 of 2 checks failed");
});

test("drops the report when the repo has nothing to check any more", async () => {
  useCi.setState({ reports: { a: report("old") } });
  calls.answer = answer({});

  await useCi.getState().refresh("a");

  expect(useCi.getState().reports.a).toBeUndefined();
});

test("when GitHub limits requests it keeps what it knew and stops asking until the time passes", async () => {
  useCi.setState({ reports: { a: report("kept") } });
  const until = future();
  calls.answer = answer({ limitedUntil: until });

  await useCi.getState().refresh("a");
  await useCi.getState().refresh("b");

  expect(useCi.getState().reports.a.summary).toBe("kept");
  expect(useCi.getState().limitedUntil).toBe(until);
  expect(calls.ids).toEqual(["a"]);
});

test("asks again once the limit has passed", async () => {
  useCi.setState({ limitedUntil: Math.floor(Date.now() / 1000) - 5 });
  calls.answer = answer({ report: report("fresh") });

  await useCi.getState().refresh("a");

  expect(useCi.getState().reports.a.summary).toBe("fresh");
  expect(useCi.getState().limitedUntil).toBeNull();
});

test("does not reach GitHub while working offline", async () => {
  useSettings.setState({ settings: { ...useSettings.getState().settings, offline: true } });
  calls.answer = answer({ report: report("x") });

  await useCi.getState().refresh("a");

  expect(calls.ids).toEqual([]);
});

test("a failed request keeps the old report and says why", async () => {
  useCi.setState({ reports: { a: report("kept") } });
  calls.fail = "Could not reach GitHub.";

  await useCi.getState().refresh("a");

  expect(useCi.getState().reports.a.summary).toBe("kept");
  expect(useCi.getState().errors.a).toBe("Could not reach GitHub.");
  calls.fail = null;
  calls.answer = answer({ report: report("new") });
  await useCi.getState().refresh("a");
  expect(useCi.getState().errors.a).toBeUndefined();
});

test("checks only repos that have a remote on a host, one after another", async () => {
  const repos = [
    { id: "x", remote: { host: "github.com" } },
    { id: "y", remote: null },
    { id: "z", remote: { host: "" } },
    { id: "w", remote: { host: "github.com" } },
  ] as unknown as Repo[];
  useRepos.setState({ repos });
  calls.answer = answer({});

  await useCi.getState().refreshAll();

  expect(calls.ids).toEqual(["x", "w"]);
});

test("forgetting clears everything learned", () => {
  useCi.setState({ reports: { a: report("x") }, errors: { a: "e" }, limitedUntil: future() });

  useCi.getState().forget();

  expect(useCi.getState()).toMatchObject({ reports: {}, errors: {}, limitedUntil: null });
});

test("notifies when checks start failing, not for what was failing already", async () => {
  calls.answer = answer({ report: report("failing at start") });
  await useCi.getState().refresh("a");
  await useCi.getState().refresh("a");
  expect(calls.notified).toEqual([]);

  calls.answer = answer({ report: { ...report("running"), state: "running" } });
  await useCi.getState().refresh("a");
  calls.answer = answer({ report: report("failed again") });
  await useCi.getState().refresh("a");

  expect(calls.notified).toEqual(["a"]);
});

test("asks nothing while checks are switched off", async () => {
  useSettings.setState({ settings: { ...useSettings.getState().settings, ciStatus: false } });

  await useCi.getState().refresh("a");

  expect(calls.ids).toEqual([]);
});
