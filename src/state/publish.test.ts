import { beforeEach, expect, test, vi } from "vitest";
import type { PublishPlan, PublishReport } from "../model";
import { useAccounts } from "./accounts";
import { usePublish } from "./publish";
import { useSync } from "./sync";

const ipc = vi.hoisted(() => ({
  orgs: {} as Record<string, string[]>,
  report: null as null | PublishReport,
  failure: null as null | string,
  pushFails: false,
}));

vi.mock("../lib/ipc", () => ({
  api: {
    previewPublish: async () => plan,
    listOrgs: async (account: string) => ipc.orgs[account] ?? [],
    publishRepo: async () => {
      if (ipc.failure) throw { kind: "invalid", message: ipc.failure };
      return ipc.report;
    },
    pushRepo: async () => {
      if (ipc.pushFails) throw { kind: "network", message: "Could not reach the remote." };
    },
    fetchRepo: async () => {},
    pullRepo: async () => {},
    listRepoAccounts: async () => ({}),
    resolveAccounts: async () => ({}),
    listSshAliases: async () => ({}),
  },
  errorKind: (error: { kind?: string }) => error.kind ?? "",
  errorMessage: (error: { message?: string }) => error.message ?? String(error),
  onSignedIn: async () => {},
  onSignInFailed: async () => {},
}));

const plan: PublishPlan = {
  suggestedName: "my-app",
  branch: "main",
  commits: 3,
  secrets: [],
  large: [],
  nameProblem: null,
  steps: [],
};

const amy = { id: "github.com/amy", host: "github.com", login: "amy", name: null, scopes: [] };
const zed = { id: "github.com/zed", host: "github.com", login: "zed", name: null, scopes: [] };

beforeEach(() => {
  ipc.orgs = { "github.com/amy": ["burrow"], "github.com/zed": [] };
  ipc.report = { url: "https://github.com/amy/my-app", pushed: true, error: null };
  ipc.failure = null;
  ipc.pushFails = false;
  useAccounts.setState({ accounts: [amy, zed] });
  useSync.setState({ running: {}, failures: {} });
  usePublish.getState().open("repo-1");
});

test("starts private, with the first account, and suggests a name from the folder", async () => {
  expect(usePublish.getState().request).toMatchObject({ account: amy.id, private: true, owner: null });

  await usePublish.getState().loadPlan();

  expect(usePublish.getState().request.name).toBe("my-app");
});

test("keeps a name the person already typed", async () => {
  usePublish.getState().update({ name: "mine" });
  await usePublish.getState().loadPlan();

  expect(usePublish.getState().request.name).toBe("mine");
});

test("another account drops the chosen organisation and brings its own", async () => {
  await usePublish.getState().loadOrgs();
  usePublish.getState().update({ owner: "burrow" });
  expect(usePublish.getState().orgs).toEqual(["burrow"]);

  usePublish.getState().update({ account: zed.id });
  await vi.waitFor(() => expect(usePublish.getState().orgs).toEqual([]));

  expect(usePublish.getState().request.owner).toBeNull();
});

test("shows why creating failed and stays on the form", async () => {
  ipc.failure = "Your account already has a repo called app. Pick another name.";

  await usePublish.getState().publish();

  const state = usePublish.getState();
  expect(state.error).toContain("Pick another name");
  expect(state.report).toBeNull();
  expect(state.busy).toBe(false);
});

test("keeps the report when only the push failed, and a retry can finish it", async () => {
  ipc.report = { url: "https://github.com/amy/my-app", pushed: false, error: "denied" };
  await usePublish.getState().publish();
  expect(usePublish.getState().report?.pushed).toBe(false);

  ipc.pushFails = true;
  await usePublish.getState().retryPush();
  expect(usePublish.getState().report).toMatchObject({ pushed: false, error: "Could not reach the remote." });

  ipc.pushFails = false;
  await usePublish.getState().retryPush();
  expect(usePublish.getState().report).toMatchObject({ pushed: true, error: null });
});
