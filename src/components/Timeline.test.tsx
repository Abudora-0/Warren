import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { Timeline, type TimelineItem } from "./Timeline";

const ITEMS: TimelineItem[] = [
  { id: "uncommitted", title: "Uncommitted changes", meta: "2 files changed", kind: "uncommitted" },
  { id: "b", title: "Add parser", meta: "bbbbbbb", kind: "head" },
  { id: "a", title: "Start", meta: "aaaaaaa", kind: "commit" },
];

afterEach(cleanup);

const entries = () => screen.getAllByRole("button");

test("names HEAD in words and marks the selected entry", () => {
  render(<Timeline items={ITEMS} selectedId="a" onSelect={() => {}} />);

  expect(entries()[1].textContent).toContain("HEAD");
  expect(entries()[2].textContent).not.toContain("HEAD");
  expect(entries().map((entry) => entry.getAttribute("aria-current"))).toEqual([null, null, "true"]);
});

test("opens the entry that is clicked", () => {
  const onSelect = vi.fn();
  render(<Timeline items={ITEMS} onSelect={onSelect} />);

  fireEvent.click(entries()[1]);

  expect(onSelect).toHaveBeenCalledWith(ITEMS[1]);
});

test("moves focus with the arrow, Home and End keys", () => {
  const onSelect = vi.fn();
  render(<Timeline items={ITEMS} onSelect={onSelect} />);
  const press = (key: string) => fireEvent.keyDown(document.activeElement!, { key });
  const focused = () => entries().indexOf(document.activeElement as HTMLElement);
  entries()[0].focus();

  press("ArrowDown");
  expect(focused()).toBe(1);
  press("End");
  expect(focused()).toBe(2);
  press("ArrowDown");
  expect(focused()).toBe(2);
  press("Home");
  press("ArrowUp");
  expect(focused()).toBe(0);
  // Moving is not choosing.
  expect(onSelect).not.toHaveBeenCalled();
});

test("keeps focus on an entry opened by key when the next screen draws it", () => {
  const first = render(<Timeline items={ITEMS} onSelect={() => {}} />);
  fireEvent.click(entries()[2], { detail: 0 });
  first.unmount();

  render(<Timeline items={ITEMS} selectedId="a" onSelect={() => {}} />);

  expect(document.activeElement).toBe(entries()[2]);
});

test("leaves focus alone after a mouse click", () => {
  const first = render(<Timeline items={ITEMS} onSelect={() => {}} />);
  fireEvent.click(entries()[2], { detail: 1 });
  first.unmount();

  render(<Timeline items={ITEMS} selectedId="a" onSelect={() => {}} />);

  expect(document.activeElement).toBe(document.body);
});

test("says in words what CI found for a commit", () => {
  const items: TimelineItem[] = [
    { id: "b", title: "Add parser", meta: "bbbbbbb", kind: "head", ci: "failing" },
    { id: "a", title: "Start", meta: "aaaaaaa", kind: "commit", ci: "passing" },
    { id: "z", title: "Older", meta: "zzzzzzz", kind: "commit", ci: null },
  ];
  render(<Timeline items={items} onSelect={() => {}} />);

  expect(entries()[0].textContent).toContain("CI failed");
  expect(entries()[1].textContent).toContain("CI passed");
  expect(entries()[2].textContent).not.toContain("CI");
});
