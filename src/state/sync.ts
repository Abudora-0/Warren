import { create } from "zustand";
import { api, errorKind, errorMessage } from "../lib/ipc";
import type { FetchAll } from "../model";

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
  /** The account each repo signs in with. Repos not listed use git's own. */
  repoAccounts: Record<string, string>;
  fetchingAll: boolean;
  fetchAllResult: FetchAll | null;
  fetchAllError: string | null;
  boot: () => Promise<void>;
  run: (repoId: string, action: SyncAction) => Promise<void>;
  cancel: (repoId: string) => Promise<void>;
  dismiss: (repoId: string) => void;
  chooseAccount: (repoId: string, account: string | null) => Promise<void>;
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
  fetchingAll: false,
  fetchAllResult: null,
  fetchAllError: null,

  boot: async () => {
    try {
      set({ repoAccounts: await api.listRepoAccounts() });
    } catch (error) {
      console.error("could not read repo accounts", error);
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

  chooseAccount: async (repoId, account) => {
    try {
      await api.setRepoAccount(repoId, account);
      set((s) => ({
        repoAccounts: account
          ? { ...s.repoAccounts, [repoId]: account }
          : without(s.repoAccounts, repoId),
        failures: without(s.failures, repoId),
      }));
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
