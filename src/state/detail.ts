import { create } from "zustand";
import { api, errorKind, errorMessage } from "../lib/ipc";
import type { Backup, Changes, Commit, Repo, RewriteRequest, Rewritten } from "../model";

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
  /** A change that failed. */
  error: string | null;
  /** Why the working tree or the history could not be read. */
  changesError: string | null;
  historyError: string | null;
  needsIdentity: boolean;
  /** Unsent commit messages, kept per repo. */
  drafts: Record<string, Draft>;
  /** The last rewrite, while it can still be taken back. */
  undo: Backup | null;
  /** A git hook saved the last reworded message differently. */
  hookAdjusted: boolean;
  /** Undo notices closed since Warren started. */
  dismissedUndos: string[];
  open: (repoId: string | null) => Promise<void>;
  repoChanged: (repo: Repo) => void;
  loadMore: () => Promise<void>;
  /** Reads the open repo again. */
  reload: () => Promise<void>;
  setStaged: (paths: string[], staged: boolean) => Promise<void>;
  setDraft: (draft: Draft) => void;
  commit: () => Promise<void>;
  saveIdentity: (name: string, email: string, global: boolean) => Promise<void>;
  dismiss: () => void;
  /** Unlike the other changes, failures are thrown for the editor to show. */
  rewrite: (request: RewriteRequest) => Promise<Rewritten | null>;
  /** Resolves to whether the rewrite was taken back. */
  undoRewrite: () => Promise<boolean>;
  /** Sends the rewrite to its remote. Failures show in the repo's error notice. */
  pushRewritten: (confirmedMain: boolean) => Promise<void>;
  dismissUndo: (key: string) => void;
}

const EMPTY = {
  changes: null,
  commits: null,
  hasMore: false,
  busy: false,
  error: null,
  changesError: null,
  historyError: null,
  needsIdentity: false,
  undo: null,
  hookAdjusted: false,
};

/**
 * Hands each question a check that passes unless a later question has been answered first.
 * A read overtaken before it answers still counts, so whoever waits for it sees its result.
 */
function inOrder() {
  let asked = 0;
  let answered = 0;
  return {
    ask() {
      const mine = ++asked;
      return () => {
        if (mine <= answered) return false;
        answered = mine;
        return true;
      };
    },
    /** Drops every answer still on its way. */
    forget() {
      answered = asked;
    },
  };
}

/** What has to differ before history is worth reading again. */
const historyKey = (repo: Repo) => [repo.headSha, repo.branch, repo.ahead, repo.behind].join();

export const useDetail = create<DetailState>((set, get) => {
  const changesReads = inOrder();
  const historyReads = inOrder();
  let seenHistory = "";

  const fail = (id: string, error: unknown) => {
    if (get().repoId === id) set({ error: errorMessage(error) });
  };

  const loadChanges = async (id: string) => {
    const isNews = changesReads.ask();
    try {
      const changes = await api.getChanges(id);
      if (isNews()) set((s) => ({ changes, changesError: null, revision: s.revision + 1 }));
    } catch (error) {
      if (isNews()) set({ changesError: errorMessage(error) });
    }
  };

  const loadHistory = async (id: string) => {
    const isNews = historyReads.ask();
    try {
      const limit = Math.max(PAGE, get().commits?.length ?? 0);
      const [history, undo] = await Promise.all([api.getHistory(id, 0, limit), api.getUndo(id)]);
      if (isNews()) set({ ...history, undo, historyError: null });
    } catch (error) {
      if (isNews()) set({ historyError: errorMessage(error) });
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
    dismissedUndos: [],

    open: async (repoId) => {
      if (repoId === get().repoId) return;
      changesReads.forget();
      historyReads.forget();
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
      try {
        const next = await api.getHistory(repoId, commits.length, PAGE);
        // History read again in the meantime would not line up with this page.
        if (get().commits === commits) {
          set({ commits: [...commits, ...next.commits], hasMore: next.hasMore });
        }
      } catch (error) {
        fail(repoId, error);
      }
    },

    reload: async () => {
      const id = get().repoId;
      if (!id) return;
      set({ error: null, changesError: null, historyError: null });
      await Promise.all([loadChanges(id), loadHistory(id)]);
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

    rewrite: async (request) => {
      const id = get().repoId;
      if (!id || get().busy) return null;
      set({ busy: true, error: null, hookAdjusted: false });
      try {
        const done = await api.rewriteMessage(id, request);
        if (get().repoId === id) {
          set({ hookAdjusted: done.adjusted });
          // The watcher may have read the branch before the backup was finished.
          await loadHistory(id);
        }
        return done;
      } finally {
        if (get().repoId === id) set({ busy: false });
      }
    },

    undoRewrite: async () => {
      const backup = get().undo;
      let undone = false;
      if (backup) {
        await act(async (id) => {
          await api.undoRewrite(id, backup.id);
          undone = true;
          set({ hookAdjusted: false });
          await loadHistory(id);
        });
      }
      return undone;
    },

    pushRewritten: async (confirmedMain) => {
      const backup = get().undo;
      if (!backup) return;
      await act(async (id) => {
        await api.pushRewritten(id, { backup: backup.id, understood: true, confirmedMain });
        await loadHistory(id);
      });
    },

    dismissUndo: (key) => set((s) => ({ dismissedUndos: [...s.dismissedUndos, key] })),
  };
});

export const useDraft = () => useDetail((s) => (s.repoId && s.drafts[s.repoId]) || NO_DRAFT);
