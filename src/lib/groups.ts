import type { Repo } from "../model";

export interface OwnerGroup {
  key: string;
  title: string;
  /** Shown for hosts other than GitHub. */
  host: string | null;
  members: Repo[];
}

const NO_REMOTE = "none";
const ON_DISK = "disk";

function describe(repo: Repo): Omit<OwnerGroup, "members"> {
  const { remote } = repo;
  if (!remote) return { key: NO_REMOTE, title: "No remote", host: null };
  if (!remote.host) return { key: ON_DISK, title: "Folders on this PC", host: null };
  return {
    key: `${remote.host}/${remote.owner}`.toLowerCase(),
    title: remote.owner || remote.host,
    host: remote.host === "github.com" ? null : remote.host,
  };
}

/** Owners with the most repos first, then local remotes, then no remote. */
export function groupByOwner(repos: Repo[]): OwnerGroup[] {
  const groups = new Map<string, OwnerGroup>();
  for (const repo of repos) {
    const found = describe(repo);
    const group = groups.get(found.key) ?? { ...found, members: [] };
    group.members.push(repo);
    groups.set(found.key, group);
  }
  const rank = (key: string) => (key === NO_REMOTE ? 2 : key === ON_DISK ? 1 : 0);
  return [...groups.values()].sort(
    (a, b) =>
      rank(a.key) - rank(b.key) ||
      b.members.length - a.members.length ||
      a.title.localeCompare(b.title),
  );
}
