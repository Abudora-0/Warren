import { expect } from "@playwright/test";
import { mkdirSync, writeFileSync } from "node:fs";
import path from "node:path";
import { test } from "./warren";

test("first run, scan, open a repo and commit", async ({ warren }) => {
  const { page, projects, git } = warren;
  const repo = path.join(projects, "garden");
  mkdirSync(repo);
  writeFileSync(path.join(repo, "README.md"), "Garden\n");
  git(repo, "init", "-q");
  git(repo, "add", "-A");
  git(repo, "commit", "-q", "-m", "Start garden");
  writeFileSync(path.join(repo, "seeds.txt"), "Carrots\n");

  await expect(page.getByRole("heading", { name: "Let's find your repos." })).toBeVisible();
  // Anything else offered here would be a real folder, and would get scanned.
  await expect(page.getByRole("checkbox")).toHaveCount(1);
  await expect(page.getByRole("checkbox", { name: projects })).toBeChecked();
  await page.getByRole("button", { name: "Scan 1 folder" }).click();

  const card = page.getByRole("button", { name: /^garden/ });
  await expect(card).toContainText("1 file not committed yet");
  await card.click();

  await expect(page.getByRole("button", { name: /^Start garden/ })).toContainText("HEAD");
  await page.getByRole("textbox", { name: "Commit message" }).fill("Plant seeds");
  await page.getByRole("button", { name: "Commit all 1 file" }).click();

  await expect(page.getByRole("button", { name: /^Plant seeds/ })).toContainText("HEAD");
  await expect(page.getByText("Everything is saved in git.")).toBeVisible();
  expect(git(repo, "log", "-1", "--format=%s")).toBe("Plant seeds");
  expect(git(repo, "status", "--porcelain")).toBe("");

  // Back sits on the screen itself, and leads where the person came from.
  await page.getByRole("button", { name: "All repos" }).click();
  await expect(page.getByRole("heading", { name: "Your repos" })).toBeVisible();
  await page.getByRole("button", { name: "Guide", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Getting started" })).toBeVisible();
});
