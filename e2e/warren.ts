import { chromium, test as base, type Browser, type Page } from "@playwright/test";
import { execFileSync, spawn, type ChildProcess } from "node:child_process";
import { once } from "node:events";
import { mkdirSync, mkdtempSync, realpathSync, writeFileSync } from "node:fs";
import { rm } from "node:fs/promises";
import { createServer, type AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import path from "node:path";
import { setTimeout as delay } from "node:timers/promises";

const EXE = path.resolve("src-tauri/target/debug/warren.exe");
const GIT_CONFIG = "[user]\n\tname = Test\n\temail = test@example.com\n[init]\n\tdefaultBranch = main\n";

export interface Warren {
  page: Page;
  /** The only folder this Warren suggests on first run. */
  projects: string;
  git: (repo: string, ...args: string[]) => string;
}

async function freePort(): Promise<number> {
  const server = createServer().listen(0, "127.0.0.1");
  await once(server, "listening");
  const { port } = server.address() as AddressInfo;
  server.close();
  return port;
}

async function connect(port: number, app: ChildProcess): Promise<Browser> {
  const deadline = Date.now() + 30_000;
  for (;;) {
    try {
      return await chromium.connectOverCDP(`http://127.0.0.1:${port}`);
    } catch (error) {
      // Only one Warren runs at a time, so a second one hands over and leaves.
      if (app.exitCode !== null) {
        throw new Error("Warren exited at once. Quit any running Warren, also from the tray.");
      }
      if (Date.now() > deadline) throw error;
      await delay(500);
    }
  }
}

/** A Warren that sees only throwaway folders, so a test cannot reach real repos or settings. */
export const test = base.extend<{ warren: Warren }>({
  warren: async ({}, use) => {
    // Resolved, because the temp folder can be spelled with short 8.3 names.
    const root = realpathSync.native(mkdtempSync(path.join(tmpdir(), "warren-e2e-")));
    const projects = path.join(root, "projects");
    const gitConfig = path.join(root, "gitconfig");
    mkdirSync(projects);
    writeFileSync(gitConfig, GIT_CONFIG);

    const gitEnv = { ...process.env, GIT_CONFIG_GLOBAL: gitConfig, GIT_CONFIG_NOSYSTEM: "1" };
    const git = (repo: string, ...args: string[]) =>
      execFileSync("git", ["-C", repo, ...args], { env: gitEnv, encoding: "utf8" }).trim();

    const port = await freePort();
    const app = spawn(EXE, {
      stdio: "ignore",
      env: {
        ...gitEnv,
        WARREN_DATA_DIR: path.join(root, "data"),
        WARREN_RUN_KEY: String.raw`HKCU\Software\WarrenE2E`,
        WARREN_SUGGESTED_ROOTS: projects,
        WEBVIEW2_USER_DATA_FOLDER: path.join(root, "webview"),
        WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}`,
      },
    });

    let browser: Browser | undefined;
    try {
      browser = await connect(port, app);
      const context = browser.contexts()[0];
      const page = context.pages()[0] ?? (await context.waitForEvent("page"));
      await use({ page, projects, git });
    } finally {
      await browser?.close();
      if (app.exitCode === null && app.signalCode === null) {
        app.kill();
        await once(app, "exit");
      }
      // The webview processes take a moment to let go of their files.
      await rm(root, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
    }
  },
});
