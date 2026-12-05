import { cleanup, render } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import type { Hunk } from "../model";
import { DiffView } from "./DiffView";

const HUNK: Hunk = {
  header: "@@ -4,2 +4,2 @@",
  lines: [
    { kind: "ctx", oldNo: 4, newNo: 4, text: "fn main() {" },
    { kind: "del", oldNo: 5, newNo: null, text: "    old();" },
    { kind: "add", oldNo: null, newNo: 5, text: "    <new>();" },
  ],
};

afterEach(cleanup);

test("shows each line with its number, mark and kind", () => {
  const { container } = render(<DiffView hunks={[HUNK]} />);
  const lines = [...container.querySelectorAll(".diff__line")];

  expect(container.querySelector(".diff__header")?.textContent).toBe(HUNK.header);
  expect(lines.map((line) => line.querySelector(".diff__no")?.textContent)).toEqual(["4", "5", "5"]);
  expect(lines.map((line) => line.querySelector(".diff__text")?.textContent)).toEqual([
    "  fn main() {",
    "-     old();",
    "+     <new>();",
  ]);
  expect(lines[2].className).toContain("diff__line--add");
});
