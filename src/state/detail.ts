import { create } from "zustand";
import { api, errorKind, errorMessage } from "../lib/ipc";
import type { Changes, Commit, Repo } from "../model";

const PAGE = 200;

export interface Draft {
  subject: string;
  body: string;
}

const NO_DRAFT: Draft = { subject: "", body: "" };

interface DetailState {
  repoId: string | null;
  changes: Changes | null;
  commits: Commit[] | null;
  hasMore: boolean;
  /** Bumped whenever the working tree is read again, so open diffs reload. */
  revision: number;
  busy: boolean;
  error: string | null;
  needsIdentity: boolean;
  /** Unsent commit messages, kept per repo. */
  drafts: Record<string, Draft>;
  open: (repoId: string | null) => Promise<void>;
  repoChanged: (repo: Repo) => void;
  loadMore: () => Promise<void>;
  setStaged: (paths: string[], staged: boolean) => Promise<void>;
  setDraft: (draft: Draft) => void;
  commit: () => Promise<void>;
  saveIdentity: (name: string, email: string, global: boolean) => Promise<void>;
  dismiss: () => void;
}

const EMPTY = {
  changes: null,
  commits: null,
  hasMore: false,
  busy: false,
  error: null,
  needsIdentity: false,
};

/** What has to differ before history is worth reading again. */
const historyKey = (repo: Repo) => [repo.headSha, repo.branch, repo.ahead, repo.behind].join();

export const useDetail = create<DetailState>((set, get) => {
  // Only the newest request of each kind may write its answer.
  let changesTicket = 0;
  let historyTicket = 0;
  let seenHistory = "";

  const fail = (id: string, error: unknown) => {
    if (get().repoId === id) set({ error: errorMessage(error) });
  };

  const loadChanges = async (id: string) => {
    const ticket = ++changesTicket;
    try {
      const changes = await api.getChanges(id);
      if (ticket === changesTicket) set((s) => ({ changes, revision: s.revision + 1 }));
    } catch (error) {
      if (ticket === changesTicket) fail(id, error);
    }
  };

  const loadHistory = async (id: string) => {
    const ticket = ++historyTicket;
    try {
      const limit = Math.max(PAGE, get().commits?.length ?? 0);
      const history = await api.getHistory(id, 0, limit);
      if (ticket === historyTicket) set(history);
    } catch (error) {
      if (ticket === historyTicket) fail(id, error);
    }
  };

  /** Runs one change to the repo, then shows the result. */
  const act = async (work: (id: string) => Promise<unknown>) => {
    const id = get().repoId;
    if (!id || get().busy) return;
    set({ busy: true, error: null });
    try {
      await work(id);
    } catch (error) {
      if (errorKind(error) === "identityMissing") set({ needsIdentity: true });
      else fail(id, error);
    }
    if (get().repoId === id) {
      await loadChanges(id);
      set({ busy: false });
    }
  };

  const commitDraft = async (id: string) => {
    const { changes, drafts } = get();
    const { subject, body } = drafts[id] ?? NO_DRAFT;
    const stageAll = !changes?.files.some((file) => file.staged);
    await api.commit(id, subject, body, stageAll);
    set((s) => ({ drafts: { ...s.drafts, [id]: NO_DRAFT }, needsIdentity: false }));
    await loadHistory(id);
  };

  return {
    ...EMPTY,
    repoId: null,
    revision: 0,
    drafts: {},

    open: async (repoId) => {
      if (repoId === get().repoId) return;
      changesTicket++;
      historyTicket++;
      seenHistory = "";
      set({ ...EMPTY, repoId });
      try {
        await api.watchRepo(repoId);
        // The cache may be older than the folder; this also raises `repo:updated`.
        if (repoId) await api.refreshRepo(repoId);
      } catch (error) {
        if (repoId) fail(repoId, error);
      }
      if (repoId && get().repoId === repoId) {
        await Promise.all([loadChanges(repoId), loadHistory(repoId)]);
      }
    },

    repoChanged: (repo) => {
      if (repo.id !== get().repoId) return;
      void loadChanges(repo.id);
      const key = historyKey(repo);
      if (key !== seenHistory) {
        seenHistory = key;
        void loadHistory(repo.id);
      }
    },

    loadMore: async () => {
      const { repoId, commits } = get();
      if (!repoId || !commits) return;
      const ticket = ++historyTicket;
      try {
        const next = await api.getHistory(repoId, commits.length, PAGE);
        if (ticket === historyTicket) {
          set({ commits: [...commits, ...next.commits], hasMore: next.hasMore });
        }
      } catch (error) {
        if (ticket === historyTicket) fail(repoId, error);
      }
    },

    setStaged: (paths, staged) =>
      act((id) => (staged ? api.stage(id, paths) : api.unstage(id, paths))),

    setDraft: (draft) => {
      const id = get().repoId;
      if (id) set((s) => ({ drafts: { ...s.drafts, [id]: draft } }));
    },

    commit: () => act(commitDraft),

    saveIdentity: (name, email, global) =>
      act(async (id) => {
        await api.setIdentity(id, name, email, global);
        set({ needsIdentity: false });
        await commitDraft(id);
      }),

    dismiss: () => set({ error: null, needsIdentity: false }),
  };
});

export const useDraft = () => useDetail((s) => (s.repoId && s.drafts[s.repoId]) || NO_DRAFT);
