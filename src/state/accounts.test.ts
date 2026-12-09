import { beforeAll, beforeEach, expect, test, vi } from "vitest";
import type { Account, SignIn } from "../model";
import { useAccounts } from "./accounts";

const ipc = vi.hoisted(() => ({
  signedIn: null as null | ((account: unknown) => void),
  failed: null as null | ((message: string) => void),
  start: null as null | (() => Promise<unknown>),
  accounts: [] as unknown[],
  aliases: {} as Record<string, string>,
  aliasFail: null as string | null,
}));

vi.mock("../lib/ipc", () => ({
  api: {
    listAccounts: async () => ipc.accounts,
    githubSignInStart: () => ipc.start!(),
    githubSignInCancel: async () => {},
    githubOpenSignInPage: async () => {},
    githubSignOut: async () => {
      // The backend drops the aliases that pointed at the account.
      ipc.aliases = {};
      return [];
    },
    listSshAliases: async () => ipc.aliases,
    setSshAlias: async (alias: string, account: string | null) => {
      if (ipc.aliasFail) throw new Error(ipc.aliasFail);
      if (account) ipc.aliases = { ...ipc.aliases, [alias]: account };
      else delete ipc.aliases[alias];
      return ipc.aliases;
    },
  },
  onSignedIn: async (handler: (account: unknown) => void) => void (ipc.signedIn = handler),
  onSignInFailed: async (handler: (message: string) => void) => void (ipc.failed = handler),
  errorMessage: (error: unknown) => (error instanceof Error ? error.message : String(error)),
}));

const code: SignIn = { userCode: "ABCD-1234", verificationUri: "https://github.com/login/device", expiresAt: 0 };
const amy: Account = { id: "github.com/amy", host: "github.com", login: "amy", name: null, scopes: ["repo"] };

beforeAll(async () => {
  await useAccounts.getState().boot();
});

beforeEach(() => {
  ipc.start = async () => code;
  ipc.aliases = {};
  ipc.aliasFail = null;
  useAccounts.setState({ accounts: [], aliases: {}, signIn: null, starting: false, error: null });
});

test("shows the code, then the account once it is approved", async () => {
  await useAccounts.getState().start();
  expect(useAccounts.getState().signIn).toEqual(code);

  ipc.signedIn!(amy);

  expect(useAccounts.getState().signIn).toBeNull();
  expect(useAccounts.getState().accounts).toEqual([amy]);
});

test("does not bring back a code that was already used", async () => {
  // GitHub is quick: approval can land before the start call has answered.
  let answer: (value: SignIn) => void = () => {};
  ipc.start = () => new Promise((resolve) => (answer = resolve));
  const starting = useAccounts.getState().start();

  ipc.signedIn!(amy);
  answer(code);
  await starting;

  expect(useAccounts.getState().signIn).toBeNull();
  expect(useAccounts.getState().accounts).toEqual([amy]);
});

test("says why a sign-in failed and clears the code", async () => {
  await useAccounts.getState().start();

  ipc.failed!("You declined the request on GitHub.");

  expect(useAccounts.getState().signIn).toBeNull();
  expect(useAccounts.getState().error).toBe("You declined the request on GitHub.");
});

test("signing in to the same account twice keeps one row", () => {
  ipc.signedIn!(amy);
  ipc.signedIn!({ ...amy, name: "Amy A" });

  expect(useAccounts.getState().accounts).toEqual([{ ...amy, name: "Amy A" }]);
});

test("shows a refusal from the start call", async () => {
  ipc.start = async () => {
    throw new Error("Warren is working offline.");
  };

  await useAccounts.getState().start();

  expect(useAccounts.getState().error).toBe("Warren is working offline.");
  expect(useAccounts.getState().starting).toBe(false);
});

test("maps an ssh alias to an account and removes it again", async () => {
  await useAccounts.getState().setAlias("github-work", "github.com/amy");
  expect(useAccounts.getState().aliases).toEqual({ "github-work": "github.com/amy" });

  await useAccounts.getState().setAlias("github-work", null);
  expect(useAccounts.getState().aliases).toEqual({});
});

test("says why an alias was refused and keeps the ones it had", async () => {
  await useAccounts.getState().setAlias("github-work", "github.com/amy");
  ipc.aliasFail = "An alias is a host name from your ssh config.";

  await useAccounts.getState().setAlias("bad alias", "github.com/amy");

  expect(useAccounts.getState().error).toContain("host name");
  expect(useAccounts.getState().aliases).toEqual({ "github-work": "github.com/amy" });
});

test("signing out drops the aliases the backend dropped", async () => {
  await useAccounts.getState().setAlias("github-work", "github.com/amy");

  await useAccounts.getState().signOut("github.com/amy");

  expect(useAccounts.getState().aliases).toEqual({});
});
