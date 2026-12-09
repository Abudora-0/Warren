import { create } from "zustand";
import { api, errorKind, errorMessage } from "../lib/ipc";
import type { FetchAll, ResolvedAccount } from "../model";

export type SyncAction = "fetch" | "pull" | "push";

export const DOING: Record<SyncAction, string> = {
  fetch: "Fetching",
  pull: "Pulling",
  push: "Pushing",
};

export const DONE: Record<SyncAction, string> = {
  fetch: "Fetched",
  pull: "Pulled",
  push: "Pushed",
};

interface SyncState {
  /** What is running right now, by repo id. */
  running: Record<string, SyncAction>;
  /** The last thing that failed, by repo id. */
  failures: Record<string, string>;
  /** The last thing that worked, by repo id, with when (seconds). */
  done: Record<string, { action: SyncAction; at: number }>;
  /** What was chosen for each repo: an account id, or "own" for git's own. Others are automatic. */
  repoAccounts: Record<string, string>;
  /** The account that speaks for each repo, and how it was found. Repos not listed have none. */
  resolved: Record<string, ResolvedAccount>;
  fetchingAll: boolean;
  fetchAllResult: FetchAll | null;
  fetchAllError: string | null;
  boot: () => Promise<void>;
  run: (repoId: string, action: SyncAction) => Promise<void>;
  cancel: (repoId: string) => Promise<void>;
  dismiss: (repoId: string) => void;
  /** `null` goes back to automatic. */
  chooseAccount: (repoId: string, choice: string | null) => Promise<void>;
  loadResolved: () => Promise<void>;
  fetchAll: () => Promise<void>;
  cancelAll: () => Promise<void>;
  dismissFetchAll: () => void;
}

const CALLS = {
  fetch: api.fetchRepo,
  pull: api.pullRepo,
  push: api.pushRepo,
} satisfies Record<SyncAction, (id: string) => Promise<void>>;

const without = <T>(record: Record<string, T>, key: string) => {
  const { [key]: _gone, ...rest } = record;
  return rest;
};

export const useSync = create<SyncState>((set, get) => ({
  running: {},
  failures: {},
  done: {},
  repoAccounts: {},
  resolved: {},
  fetchingAll: false,
  fetchAllResult: null,
  fetchAllError: null,

  boot: async () => {
    try {
      set({ repoAccounts: await api.listRepoAccounts() });
    } catch (error) {
      console.error("could not read repo accounts", error);
    }
    await get().loadResolved();
  },

  loadResolved: async () => {
    try {
      set({ resolved: await api.resolveAccounts() });
    } catch (error) {
      console.error("could not work out repo accounts", error);
    }
  },

  run: async (repoId, action) => {
    if (get().running[repoId]) return;
    set((s) => ({ running: { ...s.running, [repoId]: action }, failures: without(s.failures, repoId) }));
    try {
      await CALLS[action](repoId);
      set((s) => ({ done: { ...s.done, [repoId]: { action, at: Math.floor(Date.now() / 1000) } } }));
    } catch (error) {
      // Pressing Cancel is not a failure.
      if (errorKind(error) !== "cancelled") {
        set((s) => ({ failures: { ...s.failures, [repoId]: errorMessage(error) } }));
      }
    } finally {
      set((s) => ({ running: without(s.running, repoId) }));
    }
  },

  cancel: async (repoId) => {
    try {
      await api.cancelSync(repoId);
    } catch (error) {
      set((s) => ({ failures: { ...s.failures, [repoId]: errorMessage(error) } }));
    }
  },

  dismiss: (repoId) => set((s) => ({ failures: without(s.failures, repoId) })),

  chooseAccount: async (repoId, choice) => {
    try {
      await api.setRepoAccount(repoId, choice);
      set((s) => ({
        repoAccounts: choice
          ? { ...s.repoAccounts, [repoId]: choice }
          : without(s.repoAccounts, repoId),
        failures: without(s.failures, repoId),
      }));
      await get().loadResolved();
    } catch (error) {
      set((s) => ({ failures: { ...s.failures, [repoId]: errorMessage(error) } }));
    }
  },

  fetchAll: async () => {
    if (get().fetchingAll) return;
    set({ fetchingAll: true, fetchAllResult: null, fetchAllError: null });
    try {
      set({ fetchAllResult: await api.fetchAll() });
    } catch (error) {
      set({ fetchAllError: errorMessage(error) });
    } finally {
      set({ fetchingAll: false });
    }
  },

  cancelAll: async () => {
    try {
      await api.cancelSync(null);
    } catch (error) {
      set({ fetchAllError: errorMessage(error) });
    }
  },

  dismissFetchAll: () => set({ fetchAllResult: null, fetchAllError: null }),
}));
