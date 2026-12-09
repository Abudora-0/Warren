import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { Backup } from "../model";
import { useDetail } from "../state/detail";
import { useSettings } from "../state/settings";
import { DetailNotices } from "./DetailNotices";

vi.mock("../lib/ipc", () => ({
  api: {},
  errorKind: () => "",
  errorMessage: (error: unknown) => String(error),
}));

const backup: Backup = {
  id: "main/1",
  branch: "feature",
  before: "aaaaaaa",
  after: "bbbbbbb",
  createdAt: 0,
  pushed: false,
  forceNeeded: true,
};

afterEach(cleanup);

function show(offline: boolean) {
  useSettings.setState({ settings: { ...useSettings.getState().settings, offline } });
  useDetail.setState({ repoId: "r", undo: backup, dismissedUndos: [], error: null });
  render(<DetailNotices />);
}

test("offers the lease push while online", () => {
  show(false);

  const button = screen.getByRole("button", { name: "Push with force-with-lease" });

  expect((button as HTMLButtonElement).disabled).toBe(false);
});

test("turns the lease push off while working offline, and Undo still works", () => {
  show(true);

  const push = screen.getByRole("button", { name: "Push with force-with-lease" }) as HTMLButtonElement;
  const undo = screen.getByRole("button", { name: "Undo" }) as HTMLButtonElement;

  expect(push.disabled).toBe(true);
  expect(push.title).toBe("Working offline.");
  expect(undo.disabled).toBe(false);
});
