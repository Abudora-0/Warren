import { cleanup, render } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";
import { StatusDot } from "./StatusDot";

afterEach(cleanup);

test("is coloured by status and hidden from screen readers", () => {
  const { container } = render(<StatusDot status="needsAttention" size={12} />);
  const dot = container.firstElementChild as HTMLElement;

  expect(dot.classList.contains("status-fill--needsAttention")).toBe(true);
  expect(dot.getAttribute("aria-hidden")).toBe("true");
  expect(dot.style.width).toBe("12px");
  expect(dot.textContent).toBe("");
});
