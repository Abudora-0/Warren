import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: "e2e",
  // Only one Warren can run at a time.
  workers: 1,
  timeout: 90_000,
  expect: { timeout: 15_000 },
  reporter: "list",
});
