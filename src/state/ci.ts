import { create } from "zustand";
import { api, errorMessage } from "../lib/ipc";
import { nowSeconds } from "../lib/format";
import type { CiReport } from "../model";
import { useRepos } from "./repos";
import { useSettings } from "./settings";

/** Repos other than the open one are looked at slowly. The open one refreshes more often. */
const SLOW_MS = 10 * 60 * 1000;
export const OPEN_MS = 60 * 1000;

interface CiStore {
  /** The latest answer for each repo that has one, by repo id. */
  reports: Record<string, CiReport>;
  /** The last request that failed, by repo id. */
  errors: Record<string, string>;
  /** While set, GitHub's rate limit holds Warren back until then (seconds). */
  limitedUntil: number | null;
  start: () => void;
  refresh: (repoId: string) => Promise<void>;
  refreshAll: () => Promise<void>;
  /** Drops what was learned with a sign-in that is gone. */
  forget: () => void;
}

const without = <T>(record: Record<string, T>, key: string) => {
  const { [key]: _gone, ...rest } = record;
  return rest;
};

export const useCi = create<CiStore>((set, get) => {
  let started = false;
  const asking = new Set<string>();

  const holding = () => {
    const until = get().limitedUntil;
    return until !== null && until > nowSeconds();
  };

  return {
    reports: {},
    errors: {},
    limitedUntil: null,

    start: () => {
      if (started) return;
      started = true;
      // Once the repos are known, then slowly.
      const first = useRepos.subscribe((state, before) => {
        if (before.repos.length === 0 && state.repos.length > 0) {
          first();
          void get().refreshAll();
        }
      });
      setInterval(() => void get().refreshAll(), SLOW_MS);
    },

    refresh: async (repoId) => {
      const { offline, ciStatus } = useSettings.getState().settings;
      if (offline || !ciStatus || holding() || asking.has(repoId)) return;
      asking.add(repoId);
      try {
        const answer = await api.refreshCi(repoId);
        if (answer.limitedUntil !== null) {
          set({ limitedUntil: answer.limitedUntil });
          return;
        }
        // The switch may have been turned off while GitHub was answering.
        if (!useSettings.getState().settings.ciStatus) return;
        // Only a change seen while running is news. What was already failing at start is not.
        const before = get().reports[repoId]?.state;
        if (before && before !== "failing" && answer.report?.state === "failing") {
          api.notifyCiFailure(repoId).catch((error) => console.error("could not notify", error));
        }
        set((s) => ({
          limitedUntil: null,
          errors: without(s.errors, repoId),
          reports: answer.report
            ? { ...s.reports, [repoId]: answer.report }
            : without(s.reports, repoId),
        }));
      } catch (error) {
        set((s) => ({ errors: { ...s.errors, [repoId]: errorMessage(error) } }));
      } finally {
        asking.delete(repoId);
      }
    },

    refreshAll: async () => {
      for (const repo of useRepos.getState().repos) {
        if (!repo.remote?.host) continue;
        if (holding()) break;
        await get().refresh(repo.id);
      }
    },

    forget: () => set({ reports: {}, errors: {}, limitedUntil: null }),
  };
});
