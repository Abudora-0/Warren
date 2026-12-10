import { beforeEach, expect, test, vi } from "vitest";
import { useUpdates } from "./updates";

const ipc = vi.hoisted(() => ({
  update: null as null | { version: string; current: string },
  fail: null as string | null,
  installs: 0,
}));

vi.mock("../lib/ipc", () => ({
  api: {
    checkUpdate: async () => {
      if (ipc.fail) throw new Error(ipc.fail);
      return ipc.update;
    },
    installUpdate: async () => {
      ipc.installs++;
      if (ipc.fail) throw new Error(ipc.fail);
    },
  },
  errorMessage: (error: unknown) => (error as Error).message,
}));

const newer = { version: "1.3.0", current: "1.2.0" };

beforeEach(() => {
  ipc.update = null;
  ipc.fail = null;
  ipc.installs = 0;
  useUpdates.setState({ update: null, checking: false, installing: false, latest: false, error: null, dismissed: false });
});

test("offers a newer version and installs only when told", async () => {
  ipc.update = newer;

  await useUpdates.getState().look(false);

  expect(useUpdates.getState().update).toEqual(newer);
  expect(ipc.installs).toBe(0);
  await useUpdates.getState().install();
  expect(ipc.installs).toBe(1);
});

test("says it is up to date only when the person asked", async () => {
  await useUpdates.getState().look(false);
  expect(useUpdates.getState().latest).toBe(false);

  await useUpdates.getState().look(true);
  expect(useUpdates.getState().latest).toBe(true);
});

test("keeps quiet when the look at start fails, and explains when asked", async () => {
  ipc.fail = "no network";

  await useUpdates.getState().look(false);
  expect(useUpdates.getState().error).toBeNull();

  await useUpdates.getState().look(true);
  expect(useUpdates.getState().error).toBe("no network");
});

test("says why an install did not happen and keeps the offer", async () => {
  useUpdates.setState({ update: newer });
  ipc.fail = "Wait for the push to finish.";

  await useUpdates.getState().install();

  expect(useUpdates.getState()).toMatchObject({ installing: false, update: newer, error: ipc.fail });
});
