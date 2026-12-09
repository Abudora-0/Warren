import { create } from "zustand";
import { api, errorMessage } from "../lib/ipc";
import type { PublishPlan, PublishReport, PublishRequest } from "../model";
import { useAccounts } from "./accounts";
import { useSync } from "./sync";

interface PublishState {
  repoId: string | null;
  request: PublishRequest;
  plan: PublishPlan | null;
  planError: string | null;
  /** Organisations of the chosen account. */
  orgs: string[];
  orgsError: boolean;
  /** The person has read the warning about secrets or a public repo. */
  acknowledged: boolean;
  busy: boolean;
  error: string | null;
  report: PublishReport | null;
  open: (repoId: string) => void;
  update: (patch: Partial<PublishRequest>) => void;
  setAcknowledged: (value: boolean) => void;
  loadPlan: () => Promise<void>;
  loadOrgs: () => Promise<void>;
  publish: () => Promise<void>;
  retryPush: () => Promise<void>;
}

const blank = (account: string): PublishRequest => ({
  account,
  owner: null,
  name: "",
  description: "",
  private: true,
});

export const usePublish = create<PublishState>((set, get) => {
  // Only the answer to the latest question is kept.
  let plans = 0;
  let orgLists = 0;

  return {
    repoId: null,
    request: blank(""),
    plan: null,
    planError: null,
    orgs: [],
    orgsError: false,
    acknowledged: false,
    busy: false,
    error: null,
    report: null,

    open: (repoId) => {
      plans++;
      orgLists++;
      const account = useAccounts.getState().accounts[0]?.id ?? "";
      set({
        repoId,
        request: blank(account),
        plan: null,
        planError: null,
        orgs: [],
        orgsError: false,
        acknowledged: false,
        busy: false,
        error: null,
        report: null,
      });
    },

    update: (patch) => {
      const before = get().request.account;
      set((s) => ({ request: { ...s.request, ...patch }, error: null }));
      // Another account has other organisations, and the old choice may not exist there.
      if (patch.account !== undefined && patch.account !== before) {
        set((s) => ({ request: { ...s.request, owner: null }, orgs: [] }));
        void get().loadOrgs();
      }
    },

    setAcknowledged: (acknowledged) => set({ acknowledged }),

    loadPlan: async () => {
      const { repoId, request } = get();
      if (!repoId) return;
      const ticket = ++plans;
      try {
        const plan = await api.previewPublish(repoId, request);
        if (ticket !== plans) return;
        set({ plan, planError: null });
        // The first answer suggests a name from the folder.
        if (get().request.name === "") set((s) => ({ request: { ...s.request, name: plan.suggestedName } }));
      } catch (error) {
        if (ticket === plans) set({ plan: null, planError: errorMessage(error) });
      }
    },

    loadOrgs: async () => {
      const { account } = get().request;
      const ticket = ++orgLists;
      if (!account) return set({ orgs: [], orgsError: false });
      try {
        const orgs = await api.listOrgs(account);
        if (ticket === orgLists) set({ orgs, orgsError: false });
      } catch {
        if (ticket === orgLists) set({ orgs: [], orgsError: true });
      }
    },

    publish: async () => {
      const { repoId, request, busy } = get();
      if (!repoId || busy) return;
      set({ busy: true, error: null });
      try {
        set({ report: await api.publishRepo(repoId, request) });
      } catch (error) {
        set({ error: errorMessage(error) });
      }
      set({ busy: false });
    },

    retryPush: async () => {
      const { repoId, report } = get();
      if (!repoId || !report) return;
      await useSync.getState().run(repoId, "push");
      const failure = useSync.getState().failures[repoId];
      set({ report: { ...report, pushed: !failure, error: failure ?? null } });
    },
  };
});
