import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { CiFailures } from "./CiFailures";

const asked = vi.hoisted(() => [] as string[]);

vi.mock("../lib/ipc", () => ({
  api: {
    ciLog: async (repo: string, job: string) => {
      asked.push(`log ${repo} ${job}`);
      return "##[error] assertion failed";
    },
    ciRerun: async (repo: string, run: string) => void asked.push(`rerun ${repo} ${run}`),
  },
  errorKind: () => "",
  errorMessage: (error: unknown) => String(error),
}));

afterEach(cleanup);

const checks = [
  { name: "tests", url: null, job: "1", run: "9" },
  { name: "lint", url: null, job: "2", run: "9" },
  { name: "deploy preview", url: null, job: null, run: null },
];

test("shows a log on request and offers one rerun for each run", async () => {
  const onRerun = vi.fn();
  render(<CiFailures repoId="r" checks={checks} onRerun={onRerun} />);

  expect(screen.getAllByRole("button", { name: "Show log" })).toHaveLength(2);
  expect(screen.getAllByRole("button", { name: "Re-run failed jobs" })).toHaveLength(1);

  fireEvent.click(screen.getAllByRole("button", { name: "Show log" })[0]);
  await waitFor(() => expect(screen.getByText("##[error] assertion failed")).toBeTruthy());

  fireEvent.click(screen.getByRole("button", { name: "Re-run failed jobs" }));
  await waitFor(() => expect(onRerun).toHaveBeenCalled());

  expect(asked).toEqual(["log r 1", "rerun r 9"]);
});
