import { create } from "zustand";
import {
  api,
  errorMessage,
  onRepoRemoved,
  onRepoUpdated,
  onScanProgress,
  onScanRepo,
  pickFolder,
} from "../lib/ipc";
import type { GitInfo, Repo, ScanProgress } from "../model";
import { useDetail } from "./detail";
import { useRouter } from "./router";
import { useSettings } from "./settings";

/** Scan results are applied in batches so hundreds of repos stay smooth. */
const FLUSH_MS = 150;

interface RepoState {
  repos: Repo[];
  roots: string[];
  git: GitInfo | null;
  scans: number;
  progress: ScanProgress | null;
  unreachable: string[];
  error: string | null;
  boot: () => Promise<void>;
  scan: () => Promise<void>;
  addRoot: (path: string) => Promise<void>;
  pickAndWatch: () => Promise<void>;
  removeRoot: (path: string) => Promise<void>;
  reload: () => Promise<void>;
  checkGit: () => Promise<void>;
  clearError: () => void;
}

const byName = (a: Repo, b: Repo) => a.name.localeCompare(b.name) || a.path.localeCompare(b.path);

function merge(repos: Repo[], updates: Repo[]): Repo[] {
  const all = new Map(repos.map((repo) => [repo.id, repo]));
  for (const repo of updates) all.set(repo.id, repo);
  return [...all.values()].sort(byName);
}

export const useRepos = create<RepoState>((set, get) => {
  let queued: Repo[] = [];
  let booted = false;

  const flush = () => {
    const updates = queued;
    queued = [];
    set((s) => ({ repos: merge(s.repos, updates) }));
  };

  const queue = (repo: Repo) => {
    if (queued.push(repo) === 1) setTimeout(flush, FLUSH_MS);
  };

  const attempt = async (work: () => Promise<void>) => {
    try {
      await work();
    } catch (error) {
      set({ error: errorMessage(error) });
    }
  };

  return {
    repos: [],
    roots: [],
    git: null,
    scans: 0,
    progress: null,
    unreachable: [],
    error: null,

    // Shows the cache straight away, then refreshes it in the background.
    boot: async () => {
      if (booted) return;
      booted = true;
      const { go } = useRouter.getState();

      await attempt(async () => {
        await onScanRepo(queue);
        await onRepoUpdated((repo) => {
          queue(repo);
          useDetail.getState().repoChanged(repo);
        });
        await onRepoRemoved((id) => {
          queued = queued.filter((repo) => repo.id !== id);
          set((s) => ({ repos: s.repos.filter((repo) => repo.id !== id) }));
        });
        await onScanProgress((progress) => set({ progress }));
        await useSettings.getState().load();
        const [roots, repos] = await Promise.all([api.listRoots(), api.listRepos()]);
        set({ roots, repos });
        await get().checkGit();
      });

      const { git, roots, error } = get();
      const ready = git !== null && git.problem === null && roots.length > 0;
      go(ready || error ? { screen: "map" } : { screen: "firstRun" });
      if (ready) void get().scan();
    },

    scan: async () => {
      set((s) => ({ scans: s.scans + 1, error: null }));
      await attempt(async () => {
        const { unreachable } = await api.scanRoots();
        const repos = await api.listRepos();
        queued = [];
        set({ repos, unreachable });
      });
      set((s) => ({ scans: s.scans - 1, progress: null }));
    },

    addRoot: async (path) => {
      set({ roots: await api.addRoot(path) });
    },

    pickAndWatch: () =>
      attempt(async () => {
        const path = await pickFolder();
        if (!path) return;
        await get().addRoot(path);
        void get().scan();
      }),

    removeRoot: (path) =>
      attempt(async () => {
        const roots = await api.removeRoot(path);
        set({ roots, repos: await api.listRepos() });
      }),

    reload: () =>
      attempt(async () => {
        const [roots, repos] = await Promise.all([api.listRoots(), api.listRepos()]);
        set({ roots, repos });
      }),

    checkGit: () => attempt(async () => set({ git: await api.detectGit() })),

    clearError: () => set({ error: null }),
  };
});
