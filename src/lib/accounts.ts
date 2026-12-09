import type { Account, How, Repo } from "../model";

/** What a repo's picker stores for "automatic" and for git's own sign-in. */
export const AUTO = "auto";
export const OWN = "own";

/** Whether an account on this host can speak for the remote, directly or through an alias. */
export function usableAccounts(repo: Repo, accounts: Account[], aliases: Record<string, string>) {
  const host = repo.remote?.host ?? "";
  if (!host) return [];
  const aliased = aliases[host.toLowerCase()] !== undefined;
  return accounts.filter((account) => aliased || account.host.split(":")[0] === host);
}

const REASON: Record<How, (host: string) => string> = {
  chosen: () => "was chosen for this repo",
  owner: () => "matches the repo's owner",
  alias: (host) => `is mapped to the SSH alias ${host}`,
};

/** One sentence on which account is used for the repo, and for what. */
export function accountNote(repo: Repo, using: Account | undefined, how: How | undefined, choice: string): string {
  const https = repo.remote?.url.startsWith("https://") ?? false;
  if (choice === OWN) return "Git uses its own sign-in. Checks and releases are not read for this repo.";
  if (!using || !how) {
    return "No signed-in account matches this repo's owner, so git uses its own sign-in. Pick an account to read its checks.";
  }
  const reason = REASON[how](repo.remote?.host ?? "");
  const use = https
    ? "Used for fetch, pull, push and checks."
    : "Used to read checks. Git uses your SSH keys here.";
  return `${using.login} ${reason}. ${use}`;
}
