import { beforeEach, expect, test, vi } from "vitest";
import type { Backup, Changes, Repo } from "../model";
import { useDetail } from "./detail";

/** Reads of the working tree wait here until a test answers them. */
const reads = vi.hoisted(() => [] as ((changes: unknown) => void)[]);
const pushes = vi.hoisted(() => ({ sent: [] as unknown[], refuse: null as null | string }));

vi.mock("../lib/ipc", () => ({
  api: {
    stage: async () => {},
    getChanges: () => new Promise((resolve) => reads.push(resolve)),
    getHistory: async () => ({ commits: [], hasMore: false }),
    getUndo: async () => null,
    pushRewritten: async (id: string, request: unknown) => {
      pushes.sent.push({ id, request });
      if (pushes.refuse) throw new Error(pushes.refuse);
    },
  },
  errorKind: () => null,
  errorMessage: String,
}));

const changes = (path: string): Changes => ({
  files: [{ path, oldPath: null, staged: "A", unstaged: null }],
  inProgress: null,
});
const repo = { id: "r" } as Repo;
const settle = () => new Promise((resolve) => setTimeout(resolve));

const backup: Backup = {
  id: "main/1",
  branch: "main",
  before: "aaaaaaa",
  after: "bbbbbbb",
  createdAt: 1,
  pushed: false,
  forceNeeded: true,
};

beforeEach(() => {
  reads.length = 0;
  pushes.sent = [];
  pushes.refuse = null;
  useDetail.setState({ repoId: "r", changes: null, busy: false });
});

test("shows its own read when the watcher asks again before it is answered", async () => {
  const staging = useDetail.getState().setStaged(["a"], true);
  await settle();
  useDetail.getState().repoChanged(repo);

  reads[0](changes("after"));
  await staging;

  expect(useDetail.getState().busy).toBe(false);
  expect(useDetail.getState().changes).toEqual(changes("after"));
});

test("ignores an older read that answers after a newer one", async () => {
  useDetail.getState().repoChanged(repo);
  useDetail.getState().repoChanged(repo);

  reads[1](changes("newer"));
  await settle();
  reads[0](changes("older"));
  await settle();

  expect(useDetail.getState().changes).toEqual(changes("newer"));
});

test("sends the backup with the person's confirmations", async () => {
  useDetail.setState({ undo: backup });
  const sending = useDetail.getState().pushRewritten(true);
  await settle();
  reads.forEach((answer) => answer(changes("x")));
  await sending;

  expect(pushes.sent).toEqual([
    { id: "r", request: { backup: "main/1", understood: true, confirmedMain: true } },
  ]);
  expect(useDetail.getState().busy).toBe(false);
  expect(useDetail.getState().error).toBeNull();
});

test("shows why the push was refused and is ready to try again", async () => {
  pushes.refuse = "The remote changed since Warren last looked.";
  useDetail.setState({ undo: backup });
  const sending = useDetail.getState().pushRewritten(false);
  await settle();
  reads.forEach((answer) => answer(changes("x")));
  await sending;

  expect(useDetail.getState().error).toContain("changed since");
  expect(useDetail.getState().busy).toBe(false);
});

test("does nothing when there is no rewrite to push", async () => {
  useDetail.setState({ undo: null });
  await useDetail.getState().pushRewritten(false);

  expect(pushes.sent).toEqual([]);
});
