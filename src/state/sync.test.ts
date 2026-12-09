import { beforeEach, expect, test, vi } from "vitest";
import { useSync } from "./sync";

const ipc = vi.hoisted(() => ({
  calls: [] as string[],
  fail: null as null | { kind: string; message: string },
  hold: null as null | Promise<void>,
}));

vi.mock("../lib/ipc", () => {
  const call = (name: string) => async (id: string) => {
    ipc.calls.push(`${name} ${id}`);
    await ipc.hold;
    if (ipc.fail) throw ipc.fail;
  };
  return {
    api: {
      fetchRepo: call("fetch"),
      pullRepo: call("pull"),
      pushRepo: call("push"),
      cancelSync: async (id: string | null) => void ipc.calls.push(`cancel ${id}`),
      fetchAll: async () => ({ fetched: 2, skipped: 0, failed: [], stopped: false }),
      listRepoAccounts: async () => ({}),
      setRepoAccount: async () => {},
    },
    errorKind: (error: { kind?: string }) => error.kind ?? "",
    errorMessage: (error: { message?: string }) => error.message ?? String(error),
  };
});

beforeEach(() => {
  ipc.calls = [];
  ipc.fail = null;
  ipc.hold = null;
  useSync.setState({ running: {}, failures: {}, done: {}, repoAccounts: {}, fetchAllResult: null });
});

test("remembers what worked and clears the busy state", async () => {
  await useSync.getState().run("a", "push");

  const state = useSync.getState();
  expect(ipc.calls).toEqual(["push a"]);
  expect(state.running).toEqual({});
  expect(state.done.a.action).toBe("push");
  expect(state.failures).toEqual({});
});

test("shows what went wrong, and a retry clears it", async () => {
  ipc.fail = { kind: "network", message: "Could not reach the remote." };
  await useSync.getState().run("a", "fetch");
  expect(useSync.getState().failures.a).toBe("Could not reach the remote.");
  expect(useSync.getState().running).toEqual({});

  ipc.fail = null;
  await useSync.getState().run("a", "fetch");
  expect(useSync.getState().failures).toEqual({});
});

test("pressing Cancel is not reported as a failure", async () => {
  ipc.fail = { kind: "cancelled", message: "Stopped." };
  await useSync.getState().run("a", "pull");

  expect(useSync.getState().failures).toEqual({});
  expect(useSync.getState().done).toEqual({});
});

test("ignores a second press while the first is still running", async () => {
  let release: () => void = () => {};
  ipc.hold = new Promise((resolve) => (release = resolve));
  const first = useSync.getState().run("a", "pull");
  await useSync.getState().run("a", "push");
  release();
  await first;

  expect(ipc.calls).toEqual(["pull a"]);
});

test("keeps the account choice per repo and can hand it back", async () => {
  await useSync.getState().chooseAccount("a", "github.com/amy");
  await useSync.getState().chooseAccount("b", "github.com/amy");
  expect(useSync.getState().repoAccounts).toEqual({ a: "github.com/amy", b: "github.com/amy" });

  await useSync.getState().chooseAccount("a", null);
  expect(useSync.getState().repoAccounts).toEqual({ b: "github.com/amy" });
});

test("fetch all reports what it did", async () => {
  await useSync.getState().fetchAll();

  expect(useSync.getState().fetchAllResult?.fetched).toBe(2);
  expect(useSync.getState().fetchingAll).toBe(false);
});
