import { expect, test } from "vitest";
import type { Account, Repo } from "../model";
import { accountNote, AUTO, OWN, usableAccounts } from "./accounts";

const account = (login: string, host = "github.com"): Account => ({
  id: `${host}/${login}`,
  host,
  login,
  name: null,
  scopes: [],
});
const repo = (url: string, host: string): Repo =>
  ({ remote: { name: "origin", url, host, owner: "amy", repo: "app" } }) as Repo;

const amy = account("amy");
const bob = account("bob");
const https = repo("https://github.com/amy/app.git", "github.com");
const ssh = repo("git@github-work:acme/app.git", "github-work");

test("offers the accounts on the repo's host, or every account for a mapped alias", () => {
  expect(usableAccounts(https, [amy, bob], {})).toEqual([amy, bob]);
  expect(usableAccounts(https, [account("amy", "gitlab.com")], {})).toEqual([]);
  expect(usableAccounts(ssh, [amy, bob], {})).toEqual([]);
  expect(usableAccounts(ssh, [amy, bob], { "github-work": bob.id })).toEqual([amy, bob]);
  expect(usableAccounts({ remote: null } as Repo, [amy], {})).toEqual([]);
});

test("says which account is used, why, and for what", () => {
  expect(accountNote(https, amy, "owner", AUTO)).toBe(
    "amy matches the repo's owner. Used for fetch, pull, push and checks.",
  );
  expect(accountNote(https, bob, "chosen", bob.id)).toContain("bob was chosen for this repo");
  const note = accountNote(ssh, bob, "alias", AUTO);
  expect(note).toContain("bob is mapped to the SSH alias github-work");
  expect(note).toContain("Git uses your SSH keys");
});

test("explains when git's own sign-in is used and why", () => {
  expect(accountNote(https, undefined, undefined, AUTO)).toContain("No signed-in account matches");
  expect(accountNote(https, undefined, undefined, OWN)).toContain("Git uses its own sign-in");
});
